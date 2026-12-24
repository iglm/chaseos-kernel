//! Estación 802.11 de referencia: el sujeto mínimo que la suite
//! prueba hoy y el contrato que la pila del kernel debe cumplir
//! mañana con los mismos marcadores.
//!
//! Máquina de estados: Desconectada -> Autenticada -> Asociada.
//! Escaneo activo (probe) + pasivo (beacons) por canales, selección
//! por RSSI, autenticación abierta, asociación con reintentos ante
//! timeout, datos ToDS con espera de ACK y reintento con el mismo
//! número de secuencia, recepción FromDS con ACK, desautenticación
//! propia y ajena. Red con RSN y sin clave: se niega, no se asocia
//! en abierto fingiendo que no vio el candado.

use crate::marco::*;
use crate::simulador::Radio;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Desconectada,
    Autenticada,
    Asociada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorEstacion {
    NoEncontrada { ssid: String },
    RequiereClave { ssid: String },
    Timeout { esperando: &'static str },
    Rechazada { etapa: &'static str, estado: u16 },
    Desautenticada { motivo: u16 },
    NoAsociada,
    PayloadDemasiadoGrande { len: usize },
    Marco(ErrorMarco),
}

impl fmt::Display for ErrorEstacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorEstacion::NoEncontrada { ssid } => write!(f, "red {ssid:?} no encontrada en el escaneo"),
            ErrorEstacion::RequiereClave { ssid } => {
                write!(f, "red {ssid:?} anuncia RSN/WPA2 y no hay clave: no se asocia en abierto")
            }
            ErrorEstacion::Timeout { esperando } => write!(f, "timeout esperando {esperando}"),
            ErrorEstacion::Rechazada { etapa, estado } => {
                write!(f, "rechazada en {etapa} con estado {estado}")
            }
            ErrorEstacion::Desautenticada { motivo } => write!(f, "desautenticada por el AP, motivo {motivo}"),
            ErrorEstacion::NoAsociada => write!(f, "no asociada: los datos no salen"),
            ErrorEstacion::PayloadDemasiadoGrande { len } => {
                write!(f, "payload de {len} bytes supera el MSDU de {MSDU_MAX}")
            }
            ErrorEstacion::Marco(e) => write!(f, "trama invalida: {e}"),
        }
    }
}
impl std::error::Error for ErrorEstacion {}
impl From<ErrorMarco> for ErrorEstacion {
    fn from(e: ErrorMarco) -> Self {
        ErrorEstacion::Marco(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoEscaneo {
    pub ssid: String, // vacío si el AP lo oculta en beacons
    pub bssid: Mac,
    pub canal: u8,
    pub rssi_dbm: i16,
    pub requiere_clave: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosRecibidos {
    pub origen: Mac,
    pub ethertype: u16,
    pub payload: Vec<u8>,
}

pub struct Estacion<R: Radio> {
    pub radio: R,
    pub mac: Mac,
    estado: Estado,
    bssid: Option<Mac>,
    ssid: Option<String>,
    canal: u8,
    aid: u16,
    seq_tx: u16,
    /// Tramas corruptas o ajenas descartadas al recibir (negativos).
    pub descartadas_rx: u64,
}

const TIMEOUT_GESTION_US: u64 = 100_000;
const TIMEOUT_ACK_US: u64 = 20_000;
const INTENTOS: usize = 3;

impl<R: Radio> Estacion<R> {
    pub fn nueva(radio: R, mac: Mac) -> Self {
        Estacion {
            radio,
            mac,
            estado: Estado::Desconectada,
            bssid: None,
            ssid: None,
            canal: 1,
            aid: 0,
            seq_tx: 0,
            descartadas_rx: 0,
        }
    }

    pub fn estado(&self) -> Estado {
        self.estado
    }
    pub fn aid(&self) -> u16 {
        self.aid
    }
    pub fn bssid(&self) -> Option<Mac> {
        self.bssid
    }

    fn siguiente_seq(&mut self) -> u16 {
        let s = self.seq_tx;
        self.seq_tx = (self.seq_tx + 1) & 0x0fff;
        s
    }

    fn transmitir(&mut self, marco: &Marco) {
        self.radio.transmitir(self.canal, &marco.codificar_en_aire());
    }

    /// Escaneo activo + pasivo: probe broadcast en cada canal y
    /// escucha durante `dwell_us`, deduplicando por BSSID y quedándose
    /// con el mejor RSSI. Un SSID dirigido revela AP ocultos.
    pub fn escanear(
        &mut self,
        canales: &[u8],
        ssid_dirigido: Option<&str>,
        dwell_us: u64,
    ) -> Vec<ResultadoEscaneo> {
        let mut halladas: Vec<ResultadoEscaneo> = Vec::new();
        for &canal in canales {
            self.canal = canal;
            let mut ies = ie_ssid(ssid_dirigido.unwrap_or("")).unwrap_or_default();
            ies.extend(ie_tasas());
            let mut probe = Marco::gestion(SUB_PROBE_REQ, BROADCAST, self.mac, BROADCAST, ies);
            probe.secuencia = self.siguiente_seq();
            self.transmitir(&probe);
            let limite = self.radio.ahora_us() + dwell_us;
            while self.radio.ahora_us() < limite {
                let restante = limite - self.radio.ahora_us();
                let Some(recibida) = self.radio.recibir(canal, restante) else {
                    break;
                };
                let Ok(marco) = Marco::decodificar_en_aire(&recibida.en_aire) else {
                    self.descartadas_rx += 1;
                    continue;
                };
                if marco.tipo != TIPO_GESTION
                    || (marco.subtipo != SUB_BEACON && marco.subtipo != SUB_PROBE_RESP)
                {
                    continue;
                }
                let Some(bssid) = marco.addr2 else { continue };
                let Ok(ies) = ies_de_beacon(&marco.cuerpo) else {
                    self.descartadas_rx += 1;
                    continue;
                };
                let ssid = buscar_ie(&ies, IE_SSID)
                    .map(|v| String::from_utf8_lossy(v).into_owned())
                    .unwrap_or_default();
                let canal_ap = buscar_ie(&ies, IE_CANAL_DS)
                    .and_then(|v| v.first().copied())
                    .unwrap_or(canal);
                let entrada = ResultadoEscaneo {
                    ssid,
                    bssid,
                    canal: canal_ap,
                    rssi_dbm: recibida.rssi_dbm,
                    requiere_clave: buscar_ie(&ies, IE_RSN).is_some(),
                };
                match halladas.iter_mut().find(|h| h.bssid == bssid) {
                    Some(previa) => {
                        if entrada.rssi_dbm > previa.rssi_dbm {
                            previa.rssi_dbm = entrada.rssi_dbm;
                        }
                        if previa.ssid.is_empty() && !entrada.ssid.is_empty() {
                            previa.ssid = entrada.ssid;
                        }
                        previa.requiere_clave |= entrada.requiere_clave;
                    }
                    None => halladas.push(entrada),
                }
            }
        }
        halladas.sort_by(|a, b| b.rssi_dbm.cmp(&a.rssi_dbm));
        halladas
    }

    /// Conecta a la red `ssid` eligiendo el BSS de mejor RSSI.
    pub fn conectar(&mut self, ssid: &str, canales: &[u8]) -> Result<ResultadoEscaneo, ErrorEstacion> {
        let halladas = self.escanear(canales, Some(ssid), 60_000);
        let elegida = halladas
            .into_iter()
            .filter(|h| h.ssid == ssid)
            .max_by_key(|h| h.rssi_dbm)
            .ok_or_else(|| ErrorEstacion::NoEncontrada { ssid: ssid.to_string() })?;
        if elegida.requiere_clave {
            return Err(ErrorEstacion::RequiereClave { ssid: ssid.to_string() });
        }
        self.conectar_a(&elegida)?;
        Ok(elegida)
    }

    /// Autenticación abierta + asociación contra un BSS ya escaneado,
    /// con reintentos ante timeout (misma secuencia, bit de reintento).
    pub fn conectar_a(&mut self, bss: &ResultadoEscaneo) -> Result<(), ErrorEstacion> {
        if bss.requiere_clave {
            return Err(ErrorEstacion::RequiereClave { ssid: bss.ssid.clone() });
        }
        self.canal = bss.canal;
        self.bssid = Some(bss.bssid);
        self.ssid = Some(bss.ssid.clone());

        // --- Autenticación abierta (algoritmo 0, secuencia 1 -> 2) ---
        let mut auth = Marco::gestion(
            SUB_AUTENTICACION,
            bss.bssid,
            self.mac,
            bss.bssid,
            cuerpo_autenticacion(0, 1, 0),
        );
        auth.secuencia = self.siguiente_seq();
        let mut autenticada = false;
        for intento in 0..INTENTOS {
            auth.reintento = intento > 0;
            self.transmitir(&auth);
            match self.esperar_gestion(SUB_AUTENTICACION, bss.bssid, TIMEOUT_GESTION_US) {
                Ok(resp) => {
                    let (_alg, seq, estado) = leer_autenticacion(&resp.cuerpo)?;
                    if estado != 0 {
                        self.limpiar();
                        return Err(ErrorEstacion::Rechazada { etapa: "autenticacion", estado });
                    }
                    if seq != 2 {
                        continue;
                    }
                    autenticada = true;
                    break;
                }
                Err(ErrorEstacion::Timeout { .. }) => continue,
                Err(e) => {
                    self.limpiar();
                    return Err(e);
                }
            }
        }
        if !autenticada {
            self.limpiar();
            return Err(ErrorEstacion::Timeout { esperando: "respuesta de autenticacion" });
        }
        self.estado = Estado::Autenticada;

        // --- Asociación ---
        let mut ies = ie_ssid(&bss.ssid)?;
        ies.extend(ie_tasas());
        let mut asoc = Marco::gestion(
            SUB_ASOC_REQ,
            bss.bssid,
            self.mac,
            bss.bssid,
            cuerpo_asoc_req(0x0001, 10, &ies),
        );
        asoc.secuencia = self.siguiente_seq();
        for intento in 0..INTENTOS {
            asoc.reintento = intento > 0;
            self.transmitir(&asoc);
            match self.esperar_gestion(SUB_ASOC_RESP, bss.bssid, TIMEOUT_GESTION_US) {
                Ok(resp) => {
                    let (estado, aid, _ies) = leer_asoc_resp(&resp.cuerpo)?;
                    if estado != 0 {
                        self.limpiar();
                        return Err(ErrorEstacion::Rechazada { etapa: "asociacion", estado });
                    }
                    self.aid = aid;
                    self.estado = Estado::Asociada;
                    return Ok(());
                }
                Err(ErrorEstacion::Timeout { .. }) => continue,
                Err(e) => {
                    self.limpiar();
                    return Err(e);
                }
            }
        }
        self.limpiar();
        Err(ErrorEstacion::Timeout { esperando: "respuesta de asociacion" })
    }

    /// Espera una trama de gestión concreta del BSSID, descartando
    /// beacons, tramas corruptas y de otros BSS. Una desautenticación
    /// dirigida a nosotros corta la espera con su motivo.
    fn esperar_gestion(
        &mut self,
        subtipo: u8,
        bssid: Mac,
        timeout_us: u64,
    ) -> Result<Marco, ErrorEstacion> {
        let limite = self.radio.ahora_us() + timeout_us;
        while self.radio.ahora_us() < limite {
            let restante = limite - self.radio.ahora_us();
            let Some(recibida) = self.radio.recibir(self.canal, restante) else {
                break;
            };
            let Ok(marco) = Marco::decodificar_en_aire(&recibida.en_aire) else {
                self.descartadas_rx += 1;
                continue;
            };
            if marco.addr1 != self.mac {
                continue; // broadcast/beacon o para otra estación
            }
            if marco.tipo == TIPO_GESTION && marco.subtipo == SUB_DESAUTENTICACION {
                let motivo = leer_motivo(&marco.cuerpo);
                self.limpiar();
                return Err(ErrorEstacion::Desautenticada { motivo });
            }
            if marco.tipo == TIPO_GESTION
                && marco.subtipo == subtipo
                && marco.addr2 == Some(bssid)
            {
                return Ok(marco);
            }
            self.descartadas_rx += 1;
        }
        Err(ErrorEstacion::Timeout { esperando: "gestion" })
    }

    /// Envía datos ToDS (addr1=BSSID, addr2=nosotros, addr3=destino
    /// final) y espera el ACK del AP, reintentando con la misma
    /// secuencia. Sin asociación no sale ni un byte.
    pub fn enviar_datos(
        &mut self,
        destino: Mac,
        ethertype: u16,
        payload: &[u8],
    ) -> Result<(), ErrorEstacion> {
        if self.estado != Estado::Asociada {
            return Err(ErrorEstacion::NoAsociada);
        }
        if payload.len() + 8 > MSDU_MAX {
            return Err(ErrorEstacion::PayloadDemasiadoGrande { len: payload.len() });
        }
        let bssid = self.bssid.unwrap();
        let mut marco = Marco {
            tipo: TIPO_DATOS,
            subtipo: 0,
            hacia_ds: true,
            desde_ds: false,
            reintento: false,
            protegido: false,
            duracion_us: 0,
            addr1: bssid,
            addr2: Some(self.mac),
            addr3: Some(destino),
            secuencia: self.siguiente_seq(),
            fragmento: 0,
            cuerpo: llc_snap(ethertype, payload),
        };
        for intento in 0..INTENTOS {
            marco.reintento = intento > 0;
            self.transmitir(&marco);
            if self.esperar_ack(TIMEOUT_ACK_US) {
                return Ok(());
            }
            // Puede haber llegado un deauth en vez del ACK: el estado
            // ya lo refleja esperar_ack a través de procesar_entrante.
            if self.estado != Estado::Asociada {
                return Err(ErrorEstacion::Desautenticada { motivo: 0 });
            }
        }
        Err(ErrorEstacion::Timeout { esperando: "ACK de datos" })
    }

    fn esperar_ack(&mut self, timeout_us: u64) -> bool {
        let limite = self.radio.ahora_us() + timeout_us;
        while self.radio.ahora_us() < limite {
            let restante = limite - self.radio.ahora_us();
            let Some(recibida) = self.radio.recibir(self.canal, restante) else {
                break;
            };
            let Ok(marco) = Marco::decodificar_en_aire(&recibida.en_aire) else {
                self.descartadas_rx += 1;
                continue;
            };
            if marco.tipo == TIPO_CONTROL && marco.subtipo == SUB_ACK && marco.addr1 == self.mac {
                return true;
            }
            self.procesar_entrante(&marco);
        }
        false
    }

    /// Atiende tramas entrantes fuera de una espera concreta:
    /// deauth/disassoc del AP nos desconecta; el resto se descarta
    /// contando. Devuelve true si la trama era para nosotros.
    fn procesar_entrante(&mut self, marco: &Marco) -> bool {
        if marco.addr1 != self.mac && !marco.es_broadcast_o_multicast() {
            return false;
        }
        if marco.tipo == TIPO_GESTION
            && (marco.subtipo == SUB_DESAUTENTICACION || marco.subtipo == SUB_DESASOC)
            && marco.addr2 == self.bssid
        {
            self.limpiar();
            return true;
        }
        false
    }

    /// Recibe datos FromDS (addr1=nosotros, addr2=BSSID, addr3=origen)
    /// y confirma con ACK si era unicast. También detecta el deauth
    /// del AP mientras espera.
    pub fn recibir_datos(&mut self, timeout_us: u64) -> Result<DatosRecibidos, ErrorEstacion> {
        if self.estado != Estado::Asociada {
            return Err(ErrorEstacion::NoAsociada);
        }
        let limite = self.radio.ahora_us() + timeout_us;
        while self.radio.ahora_us() < limite {
            let restante = limite - self.radio.ahora_us();
            let Some(recibida) = self.radio.recibir(self.canal, restante) else {
                break;
            };
            let Ok(marco) = Marco::decodificar_en_aire(&recibida.en_aire) else {
                self.descartadas_rx += 1;
                continue;
            };
            if marco.tipo == TIPO_GESTION
                && marco.subtipo == SUB_DESAUTENTICACION
                && marco.addr1 == self.mac
            {
                let motivo = leer_motivo(&marco.cuerpo);
                self.limpiar();
                return Err(ErrorEstacion::Desautenticada { motivo });
            }
            if marco.tipo != TIPO_DATOS || !marco.desde_ds {
                continue;
            }
            if marco.addr2 != self.bssid {
                self.descartadas_rx += 1; // datos de otro BSS
                continue;
            }
            if marco.addr1 != self.mac && !marco.es_broadcast_o_multicast() {
                continue;
            }
            let Some((ethertype, payload)) = leer_llc_snap(&marco.cuerpo) else {
                self.descartadas_rx += 1;
                continue;
            };
            let datos = DatosRecibidos {
                origen: marco.addr3.unwrap_or(BROADCAST),
                ethertype,
                payload: payload.to_vec(),
            };
            if marco.addr1 == self.mac {
                let ack = Marco::ack(self.bssid.unwrap());
                self.transmitir(&ack);
            }
            return Ok(datos);
        }
        Err(ErrorEstacion::Timeout { esperando: "datos descendentes" })
    }

    /// Desautenticación propia y vuelta a Desconectada.
    pub fn desconectar(&mut self, motivo: u16) {
        if let Some(bssid) = self.bssid {
            let mut m = Marco::gestion(
                SUB_DESAUTENTICACION,
                bssid,
                self.mac,
                bssid,
                cuerpo_motivo(motivo),
            );
            m.secuencia = self.siguiente_seq();
            self.transmitir(&m);
        }
        self.limpiar();
    }

    fn limpiar(&mut self) {
        self.estado = Estado::Desconectada;
        self.bssid = None;
        self.ssid = None;
        self.aid = 0;
    }
}
