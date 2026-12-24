//! Simulador de medio de radio + puntos de acceso, en el anfitrión.
//!
//! Papel conceptual equivalente a `mac80211_hwsim` + `hostapd` en
//! Linux, pero sin kernel de Linux de por medio: el medio entrega
//! tramas solo en el canal escuchado, los AP emiten beacons cada
//! 100 TU (102,4 ms de tiempo virtual), responden probe/auth/asoc,
//! confirman datos unicast con ACK, suprimen duplicados por número
//! de secuencia y puentean los datos aceptados a una «red cableada»
//! inspeccionable. Pérdidas y descartes forzados son deterministas
//! (semilla fija) para que la regresión sea reproducible.

use crate::marco::*;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct TramaRecibida {
    pub canal: u8,
    pub rssi_dbm: i16,
    /// Bytes tal como viajaron por el aire, con FCS incluido.
    pub en_aire: Vec<u8>,
}

/// Contrato de radio que usa la estación. La pila del kernel, cuando
/// exista, se enchufa a este mismo contrato de tramas crudas (o al
/// túnel de `tunel.rs` si corre dentro de QEMU).
pub trait Radio {
    fn transmitir(&mut self, canal: u8, en_aire: &[u8]);
    /// Espera hasta `timeout_us` de tiempo virtual escuchando `canal`.
    fn recibir(&mut self, canal: u8, timeout_us: u64) -> Option<TramaRecibida>;
    fn ahora_us(&self) -> u64;
}

#[derive(Debug, Clone)]
pub struct ConfigAp {
    pub ssid: String,
    pub bssid: Mac,
    pub canal: u8,
    pub rssi_dbm: i16,
    pub oculto: bool,
    /// Anuncia RSN WPA2-PSK. El arnés no hace 4-way handshake: sirve
    /// para probar que una estación sin clave no se asocia en abierto.
    pub wpa2: bool,
    pub capacidad_max: usize,
    pub encendido: bool,
}

impl ConfigAp {
    pub fn nueva(ssid: &str, bssid: Mac, canal: u8) -> Self {
        ConfigAp {
            ssid: ssid.to_string(),
            bssid,
            canal,
            rssi_dbm: -50,
            oculto: false,
            wpa2: false,
            capacidad_max: 8,
            encendido: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estadisticas {
    pub tx_estacion: u64,
    pub tx_ap: u64,
    pub beacons: u64,
    pub acks_ap: u64,
    pub descartadas_perdida: u64,
    pub descartadas_forzadas: u64,
    pub fuera_de_canal: u64,
    pub fcs_invalidos: u64,
    pub datos_a_cable: u64,
    pub duplicados_suprimidos: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TramaCable {
    pub origen: Mac,
    pub destino: Mac,
    pub ethertype: u16,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Registro {
    pub t_us: u64,
    pub canal: u8,
    pub direccion: &'static str,
    pub resumen: String,
}

struct Ap {
    cfg: ConfigAp,
    autenticadas: HashSet<Mac>,
    asociadas: HashMap<Mac, u16>,
    siguiente_aid: u16,
    ultimo_seq_datos: HashMap<Mac, u16>,
    seq_tx: u16,
    proximo_beacon_us: u64,
}

struct Pendiente {
    entrega_us: u64,
    canal: u8,
    rssi_dbm: i16,
    en_aire: Vec<u8>,
}

pub struct Simulador {
    aps: Vec<Ap>,
    ahora_us: u64,
    pendientes: Vec<Pendiente>,
    stats: Estadisticas,
    cable: Vec<TramaCable>,
    registro: Vec<Registro>,
    estado_azar: u64,
    perdida_permille: u32,
    descartar_proxima: Option<u8>, // subtipo de gestión a descartar una vez
}

const INTERVALO_BEACON_US: u64 = 102_400; // 100 TU

impl Simulador {
    pub fn nuevo() -> Self {
        Simulador {
            aps: Vec::new(),
            ahora_us: 0,
            pendientes: Vec::new(),
            stats: Estadisticas::default(),
            cable: Vec::new(),
            registro: Vec::new(),
            estado_azar: 0x4444_2026_1224, // semilla fija M-444: reproducible
            perdida_permille: 0,
            descartar_proxima: None,
        }
    }

    pub fn agregar_ap(&mut self, cfg: ConfigAp) {
        let desfase = 20_000 + (self.aps.len() as u64) * 17_000;
        self.aps.push(Ap {
            cfg,
            autenticadas: HashSet::new(),
            asociadas: HashMap::new(),
            siguiente_aid: 1,
            ultimo_seq_datos: HashMap::new(),
            seq_tx: 0,
            proximo_beacon_us: desfase,
        });
    }

    pub fn estadisticas(&self) -> &Estadisticas {
        &self.stats
    }
    pub fn cable(&self) -> &[TramaCable] {
        &self.cable
    }
    pub fn registro(&self) -> &[Registro] {
        &self.registro
    }

    /// Pérdida aleatoria determinista de tramas AP -> estación.
    pub fn fijar_perdida_permille(&mut self, permille: u32) {
        self.perdida_permille = permille.min(1000);
    }

    /// Descarta una sola vez la próxima respuesta de gestión de ese
    /// subtipo (p. ej. la primera respuesta de asociación), para
    /// probar el reintento de la estación sin depender del azar.
    pub fn descartar_proxima_respuesta(&mut self, subtipo_gestion: u8) {
        self.descartar_proxima = Some(subtipo_gestion);
    }

    pub fn apagar_ap(&mut self, bssid: &Mac) {
        if let Some(ap) = self.aps.iter_mut().find(|a| &a.cfg.bssid == bssid) {
            ap.cfg.encendido = false;
            ap.autenticadas.clear();
            ap.asociadas.clear();
        }
    }

    pub fn encender_ap(&mut self, bssid: &Mac) {
        if let Some(ap) = self.aps.iter_mut().find(|a| &a.cfg.bssid == bssid) {
            ap.cfg.encendido = true;
            ap.proximo_beacon_us = self.ahora_us + 20_000;
        }
    }

    /// El AP desautentica a una estación (p. ej. reinicio o expulsión).
    pub fn desautenticar(&mut self, bssid: &Mac, estacion: Mac, motivo: u16) {
        let mut salida = None;
        if let Some(ap) = self.aps.iter_mut().find(|a| &a.cfg.bssid == bssid) {
            ap.autenticadas.remove(&estacion);
            ap.asociadas.remove(&estacion);
            let mut m = Marco::gestion(
                SUB_DESAUTENTICACION,
                estacion,
                ap.cfg.bssid,
                ap.cfg.bssid,
                cuerpo_motivo(motivo),
            );
            m.secuencia = ap.seq_tx;
            ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
            salida = Some((ap.cfg.canal, ap.cfg.rssi_dbm, m));
        }
        if let Some((canal, rssi, m)) = salida {
            self.encolar_desde_ap(canal, rssi, &m, 200);
        }
    }

    /// Inyecta datos descendentes como si llegaran de la red cableada.
    /// Devuelve false si el destino unicast no está asociado: un AP
    /// real tampoco entrega a quien no está asociado.
    pub fn inyectar_datos(
        &mut self,
        bssid: &Mac,
        destino: Mac,
        origen_cable: Mac,
        ethertype: u16,
        payload: &[u8],
    ) -> bool {
        let mut salida = None;
        if let Some(ap) = self.aps.iter_mut().find(|a| &a.cfg.bssid == bssid) {
            if !ap.cfg.encendido {
                return false;
            }
            if destino != BROADCAST && !ap.asociadas.contains_key(&destino) {
                return false;
            }
            let mut m = Marco {
                tipo: TIPO_DATOS,
                subtipo: 0,
                hacia_ds: false,
                desde_ds: true,
                reintento: false,
                protegido: false,
                duracion_us: 0,
                addr1: destino,
                addr2: Some(ap.cfg.bssid),
                addr3: Some(origen_cable),
                secuencia: ap.seq_tx,
                fragmento: 0,
                cuerpo: llc_snap(ethertype, payload),
            };
            m.secuencia = ap.seq_tx;
            ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
            salida = Some((ap.cfg.canal, ap.cfg.rssi_dbm, m));
        }
        match salida {
            Some((canal, rssi, m)) => {
                self.encolar_desde_ap(canal, rssi, &m, 200);
                true
            }
            None => false,
        }
    }

    /// Encola bytes crudos hacia la estación (negativos: FCS malo,
    /// tramas truncadas, basura de otro BSS).
    pub fn inyectar_crudo(&mut self, canal: u8, rssi_dbm: i16, en_aire: Vec<u8>) {
        self.pendientes.push(Pendiente {
            entrega_us: self.ahora_us + 100,
            canal,
            rssi_dbm,
            en_aire,
        });
    }

    fn azar(&mut self) -> u64 {
        // LCG de Knuth: suficiente para pérdidas reproducibles.
        self.estado_azar = self
            .estado_azar
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.estado_azar >> 33
    }

    fn encolar_desde_ap(&mut self, canal: u8, rssi: i16, marco: &Marco, retardo_us: u64) {
        if marco.tipo == TIPO_GESTION && self.descartar_proxima == Some(marco.subtipo) {
            self.descartar_proxima = None;
            self.stats.descartadas_forzadas += 1;
            self.anotar(canal, "ap->aire", format!("{} DESCARTADA(forzada)", resumen(marco)));
            return;
        }
        if self.perdida_permille > 0 && (self.azar() % 1000) < self.perdida_permille as u64 {
            self.stats.descartadas_perdida += 1;
            self.anotar(canal, "ap->aire", format!("{} PERDIDA", resumen(marco)));
            return;
        }
        self.stats.tx_ap += 1;
        if marco.tipo == TIPO_GESTION && marco.subtipo == SUB_BEACON {
            self.stats.beacons += 1;
        }
        if marco.tipo == TIPO_CONTROL && marco.subtipo == SUB_ACK {
            self.stats.acks_ap += 1;
        }
        self.anotar(canal, "ap->aire", resumen(marco));
        self.pendientes.push(Pendiente {
            entrega_us: self.ahora_us + retardo_us,
            canal,
            rssi_dbm: rssi,
            en_aire: marco.codificar_en_aire(),
        });
    }

    fn anotar(&mut self, canal: u8, direccion: &'static str, resumen: String) {
        self.registro.push(Registro {
            t_us: self.ahora_us,
            canal,
            direccion,
            resumen,
        });
    }

    fn generar_beacons_hasta(&mut self, hasta_us: u64) {
        loop {
            // Buscar el beacon más próximo sin pelear con el borrow.
            let mut proximo: Option<(usize, u64)> = None;
            for (i, ap) in self.aps.iter().enumerate() {
                if ap.cfg.encendido && ap.proximo_beacon_us <= hasta_us {
                    if proximo.map(|(_, t)| ap.proximo_beacon_us < t).unwrap_or(true) {
                        proximo = Some((i, ap.proximo_beacon_us));
                    }
                }
            }
            let Some((i, t_beacon)) = proximo else { break };
            let (canal, rssi, marco) = {
                let ap = &mut self.aps[i];
                ap.proximo_beacon_us += INTERVALO_BEACON_US;
                let ssid_ie = if ap.cfg.oculto {
                    ie(IE_SSID, &[])
                } else {
                    ie_ssid(&ap.cfg.ssid).unwrap_or_else(|_| ie(IE_SSID, &[]))
                };
                let mut ies = ssid_ie;
                ies.extend(ie_tasas());
                ies.extend(ie_canal(ap.cfg.canal));
                if ap.cfg.wpa2 {
                    ies.extend(ie_rsn_wpa2_psk());
                }
                let mut m = Marco::gestion(
                    SUB_BEACON,
                    BROADCAST,
                    ap.cfg.bssid,
                    ap.cfg.bssid,
                    cuerpo_beacon(100, capacidades_ap(ap.cfg.wpa2), &ies),
                );
                m.secuencia = ap.seq_tx;
                ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                (ap.cfg.canal, ap.cfg.rssi_dbm, m)
            };
            let ahora_guardado = self.ahora_us;
            self.ahora_us = t_beacon;
            // Los beacons no se someten a descarte forzado ni a pérdida
            // configurada: el escaneo pasivo debe ser determinista.
            self.stats.tx_ap += 1;
            self.stats.beacons += 1;
            self.anotar(canal, "ap->aire", resumen(&marco));
            self.pendientes.push(Pendiente {
                entrega_us: t_beacon,
                canal,
                rssi_dbm: rssi,
                en_aire: marco.codificar_en_aire(),
            });
            self.ahora_us = ahora_guardado;
        }
    }
}

fn capacidades_ap(wpa2: bool) -> u16 {
    // ESS (bit0) + privacidad (bit4) si anuncia WPA2.
    if wpa2 {
        0x0011
    } else {
        0x0001
    }
}

pub fn resumen(m: &Marco) -> String {
    let nombre = match (m.tipo, m.subtipo) {
        (TIPO_GESTION, SUB_BEACON) => "beacon",
        (TIPO_GESTION, SUB_PROBE_REQ) => "probe-req",
        (TIPO_GESTION, SUB_PROBE_RESP) => "probe-resp",
        (TIPO_GESTION, SUB_AUTENTICACION) => "auth",
        (TIPO_GESTION, SUB_ASOC_REQ) => "asoc-req",
        (TIPO_GESTION, SUB_ASOC_RESP) => "asoc-resp",
        (TIPO_GESTION, SUB_DESAUTENTICACION) => "deauth",
        (TIPO_GESTION, SUB_DESASOC) => "disassoc",
        (TIPO_CONTROL, SUB_ACK) => "ack",
        (TIPO_DATOS, _) => "datos",
        _ => "otro",
    };
    format!(
        "{nombre} addr1={} seq={}{}",
        mac_texto(&m.addr1),
        m.secuencia,
        if m.reintento { " reintento" } else { "" }
    )
}

impl Radio for Simulador {
    fn ahora_us(&self) -> u64 {
        self.ahora_us
    }

    fn transmitir(&mut self, canal: u8, en_aire: &[u8]) {
        self.stats.tx_estacion += 1;
        let marco = match Marco::decodificar_en_aire(en_aire) {
            Ok(m) => m,
            Err(_) => {
                self.stats.fcs_invalidos += 1;
                self.anotar(canal, "sta->aire", "trama corrupta ignorada por el medio".into());
                return;
            }
        };
        self.anotar(canal, "sta->aire", resumen(&marco));
        // Recoger respuestas primero: el AP muta y el medio encola.
        let mut respuestas: Vec<(u8, i16, Marco, u64)> = Vec::new();
        let mut a_cable: Vec<TramaCable> = Vec::new();
        for ap in self.aps.iter_mut() {
            if !ap.cfg.encendido {
                continue;
            }
            if canal != ap.cfg.canal {
                self.stats.fuera_de_canal += 1;
                continue;
            }
            let sta = marco.addr2.unwrap_or(BROADCAST);
            match (marco.tipo, marco.subtipo) {
                (TIPO_GESTION, SUB_PROBE_REQ) => {
                    let ies = analizar_ies(&marco.cuerpo).unwrap_or_default();
                    let pedido = buscar_ie(&ies, IE_SSID).unwrap_or(&[]);
                    let coincide = pedido == ap.cfg.ssid.as_bytes();
                    let broadcast = pedido.is_empty();
                    if coincide || (broadcast && !ap.cfg.oculto) {
                        let mut ies_resp = ie_ssid(&ap.cfg.ssid).unwrap_or_default();
                        ies_resp.extend(ie_tasas());
                        ies_resp.extend(ie_canal(ap.cfg.canal));
                        if ap.cfg.wpa2 {
                            ies_resp.extend(ie_rsn_wpa2_psk());
                        }
                        let mut m = Marco::gestion(
                            SUB_PROBE_RESP,
                            sta,
                            ap.cfg.bssid,
                            ap.cfg.bssid,
                            cuerpo_beacon(100, capacidades_ap(ap.cfg.wpa2), &ies_resp),
                        );
                        m.secuencia = ap.seq_tx;
                        ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                        respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, m, 200));
                    }
                }
                (TIPO_GESTION, SUB_AUTENTICACION) if marco.addr1 == ap.cfg.bssid => {
                    let (algoritmo, _seq, _estado) =
                        leer_autenticacion(&marco.cuerpo).unwrap_or((0xffff, 0, 0));
                    let estado = if algoritmo == 0 {
                        ap.autenticadas.insert(sta);
                        0
                    } else {
                        13 // algoritmo de autenticación no soportado
                    };
                    let mut m = Marco::gestion(
                        SUB_AUTENTICACION,
                        sta,
                        ap.cfg.bssid,
                        ap.cfg.bssid,
                        cuerpo_autenticacion(algoritmo, 2, estado),
                    );
                    m.secuencia = ap.seq_tx;
                    ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                    respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, m, 200));
                }
                (TIPO_GESTION, SUB_ASOC_REQ) if marco.addr1 == ap.cfg.bssid => {
                    if !ap.autenticadas.contains(&sta) {
                        // Clase 2 recibida sin autenticar: deauth motivo 6.
                        let mut m = Marco::gestion(
                            SUB_DESAUTENTICACION,
                            sta,
                            ap.cfg.bssid,
                            ap.cfg.bssid,
                            cuerpo_motivo(6),
                        );
                        m.secuencia = ap.seq_tx;
                        ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                        respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, m, 200));
                        continue;
                    }
                    let ies = if marco.cuerpo.len() >= 4 {
                        analizar_ies(&marco.cuerpo[4..]).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    let ssid_pedido = buscar_ie(&ies, IE_SSID).unwrap_or(&[]);
                    if ssid_pedido != ap.cfg.ssid.as_bytes() {
                        // SSID que no es el suyo: un AP real lo ignora.
                        continue;
                    }
                    let (estado, aid) = if ap.cfg.wpa2 && buscar_ie(&ies, IE_RSN).is_none() {
                        (40, 0) // IE inválido/ausente para esta red
                    } else if !ap.asociadas.contains_key(&sta)
                        && ap.asociadas.len() >= ap.cfg.capacidad_max
                    {
                        (17, 0) // AP no puede atender más estaciones
                    } else {
                        let aid = *ap.asociadas.entry(sta).or_insert_with(|| {
                            let a = ap.siguiente_aid;
                            ap.siguiente_aid += 1;
                            a
                        });
                        (0, aid | 0xc000)
                    };
                    let mut ies_resp = ie_tasas();
                    let mut m = Marco::gestion(
                        SUB_ASOC_RESP,
                        sta,
                        ap.cfg.bssid,
                        ap.cfg.bssid,
                        cuerpo_asoc_resp(capacidades_ap(ap.cfg.wpa2), estado, aid, &ies_resp),
                    );
                    ies_resp.clear();
                    m.secuencia = ap.seq_tx;
                    ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                    respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, m, 200));
                }
                (TIPO_GESTION, SUB_DESAUTENTICACION) | (TIPO_GESTION, SUB_DESASOC)
                    if marco.addr1 == ap.cfg.bssid =>
                {
                    ap.autenticadas.remove(&sta);
                    ap.asociadas.remove(&sta);
                }
                (TIPO_DATOS, _) if marco.hacia_ds && marco.addr1 == ap.cfg.bssid => {
                    if !ap.asociadas.contains_key(&sta) {
                        // Clase 3 sin asociar: deauth motivo 7, sin ACK
                        // de datos aceptados ni puente al cable.
                        let mut m = Marco::gestion(
                            SUB_DESAUTENTICACION,
                            sta,
                            ap.cfg.bssid,
                            ap.cfg.bssid,
                            cuerpo_motivo(7),
                        );
                        m.secuencia = ap.seq_tx;
                        ap.seq_tx = (ap.seq_tx + 1) & 0x0fff;
                        respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, m, 200));
                        continue;
                    }
                    respuestas.push((ap.cfg.canal, ap.cfg.rssi_dbm, Marco::ack(sta), 50));
                    let duplicado = marco.reintento
                        && ap.ultimo_seq_datos.get(&sta) == Some(&marco.secuencia);
                    if duplicado {
                        self.stats.duplicados_suprimidos += 1;
                    } else {
                        ap.ultimo_seq_datos.insert(sta, marco.secuencia);
                        if let Some((ethertype, payload)) = leer_llc_snap(&marco.cuerpo) {
                            a_cable.push(TramaCable {
                                origen: sta,
                                destino: marco.addr3.unwrap_or(BROADCAST),
                                ethertype,
                                payload: payload.to_vec(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        for trama in a_cable {
            self.stats.datos_a_cable += 1;
            self.anotar(
                canal,
                "ap->cable",
                format!(
                    "ethertype {:#06x} {} bytes {} -> {}",
                    trama.ethertype,
                    trama.payload.len(),
                    mac_texto(&trama.origen),
                    mac_texto(&trama.destino)
                ),
            );
            self.cable.push(trama);
        }
        for (canal_r, rssi, m, retardo) in respuestas {
            self.encolar_desde_ap(canal_r, rssi, &m, retardo);
        }
    }

    fn recibir(&mut self, canal: u8, timeout_us: u64) -> Option<TramaRecibida> {
        let limite = self.ahora_us + timeout_us;
        loop {
            self.generar_beacons_hasta(limite);
            let indice = self
                .pendientes
                .iter()
                .enumerate()
                .filter(|(_, p)| p.entrega_us <= limite)
                .min_by_key(|(_, p)| p.entrega_us)
                .map(|(i, _)| i);
            let Some(i) = indice else {
                self.ahora_us = limite;
                return None;
            };
            let p = self.pendientes.remove(i);
            if p.entrega_us > self.ahora_us {
                self.ahora_us = p.entrega_us;
            }
            if p.canal != canal {
                // Aired mientras la estación escuchaba otro canal: se pierde.
                self.stats.fuera_de_canal += 1;
                continue;
            }
            return Some(TramaRecibida {
                canal: p.canal,
                rssi_dbm: p.rssi_dbm,
                en_aire: p.en_aire,
            });
        }
    }
}

impl Default for Simulador {
    fn default() -> Self {
        Self::nuevo()
    }
}
