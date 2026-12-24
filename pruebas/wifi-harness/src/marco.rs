//! Codec de tramas IEEE 802.11 crudas: cabecera MAC, elementos de
//! información (IE) y FCS (CRC-32 IEEE, el mismo polinomio de Ethernet).
//!
//! Alcance deliberado: gestión (beacon, probe, autenticación abierta,
//! asociación, desautenticación), datos con LLC/SNAP y control ACK.
//! Sin QoS, sin HT/VHT/HE, sin cifrado: eso se declara en el README
//! como no probado sin hardware, no se finge aquí.

use std::fmt;

pub type Mac = [u8; 6];
pub const BROADCAST: Mac = [0xff; 6];

pub const TIPO_GESTION: u8 = 0;
pub const TIPO_CONTROL: u8 = 1;
pub const TIPO_DATOS: u8 = 2;

pub const SUB_ASOC_REQ: u8 = 0;
pub const SUB_ASOC_RESP: u8 = 1;
pub const SUB_PROBE_REQ: u8 = 4;
pub const SUB_PROBE_RESP: u8 = 5;
pub const SUB_BEACON: u8 = 8;
pub const SUB_DESASOC: u8 = 10;
pub const SUB_AUTENTICACION: u8 = 11;
pub const SUB_DESAUTENTICACION: u8 = 12;
pub const SUB_ACK: u8 = 13; // tipo control

pub const IE_SSID: u8 = 0;
pub const IE_TASAS: u8 = 1;
pub const IE_CANAL_DS: u8 = 3;
pub const IE_RSN: u8 = 48;

/// MSDU máximo clásico 802.11 (antes de fragmentar): 2304 bytes.
pub const MSDU_MAX: usize = 2304;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorMarco {
    Truncado { necesita: usize, tiene: usize },
    FcsInvalido { esperado: u32, calculado: u32 },
    IeTruncado { id: u8 },
    SsidDemasiadoLargo { len: usize },
    CuerpoCorto { contexto: &'static str },
    TipoNoSoportado { tipo: u8, subtipo: u8 },
}

impl fmt::Display for ErrorMarco {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorMarco::Truncado { necesita, tiene } => {
                write!(f, "trama truncada: necesita {necesita} bytes, tiene {tiene}")
            }
            ErrorMarco::FcsInvalido { esperado, calculado } => write!(
                f,
                "FCS invalido: en la trama {esperado:#010x}, calculado {calculado:#010x}"
            ),
            ErrorMarco::IeTruncado { id } => write!(f, "IE {id} truncado o con longitud que desborda"),
            ErrorMarco::SsidDemasiadoLargo { len } => {
                write!(f, "SSID de {len} bytes supera el maximo de 32")
            }
            ErrorMarco::CuerpoCorto { contexto } => write!(f, "cuerpo demasiado corto en {contexto}"),
            ErrorMarco::TipoNoSoportado { tipo, subtipo } => {
                write!(f, "tipo {tipo} subtipo {subtipo} no soportado por el arnes")
            }
        }
    }
}
impl std::error::Error for ErrorMarco {}

/// CRC-32 IEEE 802.3/802.11 (polinomio reflejado 0xEDB88320).
/// Valor de comprobación conocido: crc32(b"123456789") = 0xCBF43926.
pub fn crc32(datos: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in datos {
        crc ^= b as u32;
        for _ in 0..8 {
            let mascara = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mascara);
        }
    }
    !crc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marco {
    pub tipo: u8,
    pub subtipo: u8,
    pub hacia_ds: bool, // ToDS: estación -> AP
    pub desde_ds: bool, // FromDS: AP -> estación
    pub reintento: bool,
    pub protegido: bool,
    pub duracion_us: u16,
    pub addr1: Mac,          // receptor / BSSID según DS
    pub addr2: Option<Mac>,  // transmisor (ausente en ACK)
    pub addr3: Option<Mac>,  // BSSID o destino final según DS
    pub secuencia: u16,      // 12 bits
    pub fragmento: u8,       // 4 bits
    pub cuerpo: Vec<u8>,
}

impl Marco {
    pub fn gestion(subtipo: u8, addr1: Mac, addr2: Mac, addr3: Mac, cuerpo: Vec<u8>) -> Self {
        Marco {
            tipo: TIPO_GESTION,
            subtipo,
            hacia_ds: false,
            desde_ds: false,
            reintento: false,
            protegido: false,
            duracion_us: 0,
            addr1,
            addr2: Some(addr2),
            addr3: Some(addr3),
            secuencia: 0,
            fragmento: 0,
            cuerpo,
        }
    }

    pub fn ack(receptor: Mac) -> Self {
        Marco {
            tipo: TIPO_CONTROL,
            subtipo: SUB_ACK,
            hacia_ds: false,
            desde_ds: false,
            reintento: false,
            protegido: false,
            duracion_us: 0,
            addr1: receptor,
            addr2: None,
            addr3: None,
            secuencia: 0,
            fragmento: 0,
            cuerpo: Vec::new(),
        }
    }

    pub fn es_broadcast_o_multicast(&self) -> bool {
        self.addr1[0] & 1 == 1
    }

    /// Codifica sin FCS (así entregan la trama la mayoría de drivers).
    pub fn codificar(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(24 + self.cuerpo.len());
        let fc0 = (self.subtipo << 4) | (self.tipo << 2); // versión protocolo 0
        let mut fc1 = 0u8;
        if self.hacia_ds {
            fc1 |= 0x01;
        }
        if self.desde_ds {
            fc1 |= 0x02;
        }
        if self.reintento {
            fc1 |= 0x08;
        }
        if self.protegido {
            fc1 |= 0x40;
        }
        v.push(fc0);
        v.push(fc1);
        v.extend_from_slice(&self.duracion_us.to_le_bytes());
        v.extend_from_slice(&self.addr1);
        if let Some(a2) = self.addr2 {
            v.extend_from_slice(&a2);
            if let Some(a3) = self.addr3 {
                v.extend_from_slice(&a3);
                let seq_ctl = ((self.secuencia & 0x0fff) << 4) | (self.fragmento as u16 & 0x0f);
                v.extend_from_slice(&seq_ctl.to_le_bytes());
            }
        }
        v.extend_from_slice(&self.cuerpo);
        v
    }

    /// Codifica tal como viaja por el aire: con FCS de 4 bytes al final
    /// (orden en el aire: byte menos significativo primero).
    pub fn codificar_en_aire(&self) -> Vec<u8> {
        let mut v = self.codificar();
        let fcs = crc32(&v);
        v.extend_from_slice(&fcs.to_le_bytes());
        v
    }

    pub fn decodificar(datos: &[u8]) -> Result<Marco, ErrorMarco> {
        if datos.len() < 10 {
            return Err(ErrorMarco::Truncado { necesita: 10, tiene: datos.len() });
        }
        let fc0 = datos[0];
        let fc1 = datos[1];
        let tipo = (fc0 >> 2) & 0x03;
        let subtipo = fc0 >> 4;
        let duracion_us = u16::from_le_bytes([datos[2], datos[3]]);
        let mut addr1 = [0u8; 6];
        addr1.copy_from_slice(&datos[4..10]);
        // ACK (control) lleva solo addr1: cabecera de 10 bytes.
        if tipo == TIPO_CONTROL {
            if subtipo != SUB_ACK {
                return Err(ErrorMarco::TipoNoSoportado { tipo, subtipo });
            }
            return Ok(Marco {
                tipo,
                subtipo,
                hacia_ds: fc1 & 0x01 != 0,
                desde_ds: fc1 & 0x02 != 0,
                reintento: fc1 & 0x08 != 0,
                protegido: fc1 & 0x40 != 0,
                duracion_us,
                addr1,
                addr2: None,
                addr3: None,
                secuencia: 0,
                fragmento: 0,
                cuerpo: datos[10..].to_vec(),
            });
        }
        if datos.len() < 24 {
            return Err(ErrorMarco::Truncado { necesita: 24, tiene: datos.len() });
        }
        let mut addr2 = [0u8; 6];
        addr2.copy_from_slice(&datos[10..16]);
        let mut addr3 = [0u8; 6];
        addr3.copy_from_slice(&datos[16..22]);
        let seq_ctl = u16::from_le_bytes([datos[22], datos[23]]);
        Ok(Marco {
            tipo,
            subtipo,
            hacia_ds: fc1 & 0x01 != 0,
            desde_ds: fc1 & 0x02 != 0,
            reintento: fc1 & 0x08 != 0,
            protegido: fc1 & 0x40 != 0,
            duracion_us,
            addr1,
            addr2: Some(addr2),
            addr3: Some(addr3),
            secuencia: seq_ctl >> 4,
            fragmento: (seq_ctl & 0x0f) as u8,
            cuerpo: datos[24..].to_vec(),
        })
    }

    /// Decodifica una trama tal como llegó por el aire: verifica y
    /// retira el FCS. Una trama corrupta se rechaza aquí, nunca sube.
    pub fn decodificar_en_aire(datos: &[u8]) -> Result<Marco, ErrorMarco> {
        if datos.len() < 14 {
            return Err(ErrorMarco::Truncado { necesita: 14, tiene: datos.len() });
        }
        let (sin_fcs, fcs_bytes) = datos.split_at(datos.len() - 4);
        let esperado = u32::from_le_bytes([fcs_bytes[0], fcs_bytes[1], fcs_bytes[2], fcs_bytes[3]]);
        let calculado = crc32(sin_fcs);
        if esperado != calculado {
            return Err(ErrorMarco::FcsInvalido { esperado, calculado });
        }
        Marco::decodificar(sin_fcs)
    }
}

// ---------- Elementos de información ----------

pub fn ie(id: u8, valor: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(2 + valor.len());
    v.push(id);
    v.push(valor.len() as u8);
    v.extend_from_slice(valor);
    v
}

pub fn ie_ssid(ssid: &str) -> Result<Vec<u8>, ErrorMarco> {
    if ssid.len() > 32 {
        return Err(ErrorMarco::SsidDemasiadoLargo { len: ssid.len() });
    }
    Ok(ie(IE_SSID, ssid.as_bytes()))
}

/// Tasas básicas 1/2/5.5/11 Mb/s (bit alto = básica), como un AP 802.11b/g.
pub fn ie_tasas() -> Vec<u8> {
    ie(IE_TASAS, &[0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24])
}

pub fn ie_canal(canal: u8) -> Vec<u8> {
    ie(IE_CANAL_DS, &[canal])
}

/// RSN mínimo WPA2-PSK/CCMP, solo para que el escaneo lo detecte y la
/// estación sin clave se niegue a asociarse en abierto. No hay 4-way
/// handshake en el arnés: declararlo sería fingir seguridad probada.
pub fn ie_rsn_wpa2_psk() -> Vec<u8> {
    ie(
        IE_RSN,
        &[
            0x01, 0x00, // versión 1
            0x00, 0x0f, 0xac, 0x04, // grupo CCMP
            0x01, 0x00, 0x00, 0x0f, 0xac, 0x04, // pairwise: CCMP
            0x01, 0x00, 0x00, 0x0f, 0xac, 0x02, // AKM: PSK
            0x00, 0x00, // capacidades RSN
        ],
    )
}

pub fn analizar_ies(datos: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, ErrorMarco> {
    let mut salida = Vec::new();
    let mut i = 0;
    while i < datos.len() {
        if i + 2 > datos.len() {
            return Err(ErrorMarco::IeTruncado { id: datos[i] });
        }
        let id = datos[i];
        let len = datos[i + 1] as usize;
        if i + 2 + len > datos.len() {
            return Err(ErrorMarco::IeTruncado { id });
        }
        salida.push((id, datos[i + 2..i + 2 + len].to_vec()));
        i += 2 + len;
    }
    Ok(salida)
}

pub fn buscar_ie<'a>(ies: &'a [(u8, Vec<u8>)], id: u8) -> Option<&'a [u8]> {
    ies.iter().find(|(i, _)| *i == id).map(|(_, v)| v.as_slice())
}

// ---------- Cuerpos de gestión ----------

/// Beacon / probe response: timestamp 8 + intervalo 2 + capacidades 2 + IEs.
pub fn cuerpo_beacon(intervalo_tu: u16, capacidades: u16, ies: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(12 + ies.len());
    v.extend_from_slice(&[0u8; 8]);
    v.extend_from_slice(&intervalo_tu.to_le_bytes());
    v.extend_from_slice(&capacidades.to_le_bytes());
    v.extend_from_slice(ies);
    v
}

pub fn ies_de_beacon(cuerpo: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, ErrorMarco> {
    if cuerpo.len() < 12 {
        return Err(ErrorMarco::CuerpoCorto { contexto: "beacon/probe-resp" });
    }
    analizar_ies(&cuerpo[12..])
}

/// Autenticación: algoritmo 2 + secuencia 2 + estado 2.
pub fn cuerpo_autenticacion(algoritmo: u16, secuencia: u16, estado: u16) -> Vec<u8> {
    let mut v = Vec::with_capacity(6);
    v.extend_from_slice(&algoritmo.to_le_bytes());
    v.extend_from_slice(&secuencia.to_le_bytes());
    v.extend_from_slice(&estado.to_le_bytes());
    v
}

pub fn leer_autenticacion(cuerpo: &[u8]) -> Result<(u16, u16, u16), ErrorMarco> {
    if cuerpo.len() < 6 {
        return Err(ErrorMarco::CuerpoCorto { contexto: "autenticacion" });
    }
    Ok((
        u16::from_le_bytes([cuerpo[0], cuerpo[1]]),
        u16::from_le_bytes([cuerpo[2], cuerpo[3]]),
        u16::from_le_bytes([cuerpo[4], cuerpo[5]]),
    ))
}

/// Asociación petición: capacidades 2 + listen interval 2 + IEs.
pub fn cuerpo_asoc_req(capacidades: u16, listen: u16, ies: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(4 + ies.len());
    v.extend_from_slice(&capacidades.to_le_bytes());
    v.extend_from_slice(&listen.to_le_bytes());
    v.extend_from_slice(ies);
    v
}

/// Asociación respuesta: capacidades 2 + estado 2 + AID 2 + IEs.
pub fn cuerpo_asoc_resp(capacidades: u16, estado: u16, aid: u16, ies: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(6 + ies.len());
    v.extend_from_slice(&capacidades.to_le_bytes());
    v.extend_from_slice(&estado.to_le_bytes());
    v.extend_from_slice(&aid.to_le_bytes());
    v.extend_from_slice(ies);
    v
}

pub fn leer_asoc_resp(cuerpo: &[u8]) -> Result<(u16, u16, Vec<(u8, Vec<u8>)>), ErrorMarco> {
    if cuerpo.len() < 6 {
        return Err(ErrorMarco::CuerpoCorto { contexto: "asoc-resp" });
    }
    let estado = u16::from_le_bytes([cuerpo[2], cuerpo[3]]);
    let aid = u16::from_le_bytes([cuerpo[4], cuerpo[5]]) & 0x3fff;
    Ok((estado, aid, analizar_ies(&cuerpo[6..])?))
}

pub fn cuerpo_motivo(motivo: u16) -> Vec<u8> {
    motivo.to_le_bytes().to_vec()
}

pub fn leer_motivo(cuerpo: &[u8]) -> u16 {
    if cuerpo.len() < 2 {
        0
    } else {
        u16::from_le_bytes([cuerpo[0], cuerpo[1]])
    }
}

// ---------- Datos LLC/SNAP ----------

/// Encapsula un payload Ethernet (EtherType + datos) en LLC/SNAP,
/// como hace una estación en modo infraestructura.
pub fn llc_snap(ethertype: u16, payload: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + payload.len());
    v.extend_from_slice(&[0xaa, 0xaa, 0x03, 0x00, 0x00, 0x00]);
    v.extend_from_slice(&ethertype.to_be_bytes());
    v.extend_from_slice(payload);
    v
}

pub fn leer_llc_snap(cuerpo: &[u8]) -> Option<(u16, &[u8])> {
    if cuerpo.len() < 8 || cuerpo[0..6] != [0xaa, 0xaa, 0x03, 0x00, 0x00, 0x00] {
        return None;
    }
    Some((u16::from_be_bytes([cuerpo[6], cuerpo[7]]), &cuerpo[8..]))
}

pub fn mac_texto(mac: &Mac) -> String {
    format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    )
}
