//! Escaneo 802.11 del lado del anfitrion: probe request y
//! lectura de beacon/probe-response.
//!
//! En el MT7921 el escaneo lo ejecuta el firmware tras un
//! comando MCU (canales, tiempo por canal, SSID opcional), y
//! los resultados llegan como tramas de gestion recibidas.
//! Esta pieza cubre lo que el anfitrion aporta y consume:
//! construir el probe request de un escaneo activo dirigido y
//! parsear los beacon que vuelven, para presentar redes con
//! SSID, canal y seguridad. Sin dominio regulatorio conocido
//! el plan por defecto es conservador: canales 1-11 en
//! 2,4 GHz, UNII-1/3 en 5 GHz, y 6 GHz solo pasivo en
//! variantes 6E. Colombia (dominio CO) permite mas, pero eso
//! se habilita cuando el sistema sepa el pais, no a ciegas.

/// Plan de canales de un escaneo, en orden de visita.
#[derive(Clone, Copy, Debug)]
pub struct PlanEscaneo {
    pub canales_24: &'static [u8],
    pub canales_5: &'static [u8],
    /// Vacio si el chip no es 6E; pasivo siempre sin dominio.
    pub canales_6: &'static [u8],
    pub activo_24_5: bool,
}

const C24: &[u8] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
const C5: &[u8] = &[36, 40, 44, 48, 149, 153, 157, 161, 165];
/// Canales PSC de 6 GHz (los de escaneo preferido).
const C6_PSC: &[u8] = &[5, 21, 37, 53, 69, 85, 101, 117, 133, 149, 165, 181, 197, 213, 229];

pub fn plan(chip: crate::Chip) -> PlanEscaneo {
    PlanEscaneo {
        canales_24: C24,
        canales_5: C5,
        canales_6: if chip.banda_6ghz() { C6_PSC } else { &[] },
        activo_24_5: true,
    }
}

/// Construye un probe request 802.11 (trama de gestion,
/// subtipo 4) con SSID opcional (vacio = broadcast, todas las
/// redes) y tasas soportadas basicas. Devuelve los bytes
/// escritos en `salida`, o 0 si no cabe o el SSID pasa de 32.
pub fn probe_request(
    salida: &mut [u8],
    mac_origen: [u8; 6],
    ssid: &[u8],
    secuencia: u16,
) -> usize {
    if ssid.len() > 32 {
        return 0;
    }
    // Cabecera MAC 24 + SSID IE (2+n) + tasas IE (2+8).
    let total = 24 + 2 + ssid.len() + 2 + 8;
    if salida.len() < total {
        return 0;
    }
    salida[..total].fill(0);
    // Frame control: gestion (00), subtipo probe request (0100),
    // little-endian en el aire: 0x0040.
    salida[0] = 0x40;
    salida[1] = 0x00;
    // Duracion 0; DA broadcast, SA propia, BSSID broadcast.
    salida[4..10].copy_from_slice(&[0xFF; 6]);
    salida[10..16].copy_from_slice(&mac_origen);
    salida[16..22].copy_from_slice(&[0xFF; 6]);
    let sc = (secuencia & 0x0FFF) << 4;
    salida[22..24].copy_from_slice(&sc.to_le_bytes());
    let mut p = 24;
    salida[p] = 0; // IE SSID
    salida[p + 1] = ssid.len() as u8;
    salida[p + 2..p + 2 + ssid.len()].copy_from_slice(ssid);
    p += 2 + ssid.len();
    salida[p] = 1; // IE tasas soportadas
    salida[p + 1] = 8;
    salida[p + 2..p + 10].copy_from_slice(&[0x82, 0x84, 0x8B, 0x96, 0x0C, 0x12, 0x18, 0x24]);
    total
}

/// Seguridad que anuncia una red en su beacon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seguridad {
    Abierta,
    /// Bit de privacidad sin RSN/WPA: WEP o anuncio pobre.
    PrivadaSinRsn,
    Wpa,
    /// RSN presente: WPA2 o WPA3 (el detalle AKM va en el IE).
    Rsn,
}

/// Lo que un beacon/probe-response dice de una red.
#[derive(Clone, Copy, Debug)]
pub struct RedVista {
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: u8,
    /// Canal del IE DS (2,4 GHz); 0 si no viene (5/6 GHz se
    /// sabe por el canal en que se recibio, dato del radio).
    pub canal_ds: u8,
    pub seguridad: Seguridad,
    /// Intervalo de beacon en TU (1024 us), 0 si truncado.
    pub intervalo_tu: u16,
}

impl RedVista {
    pub fn ssid_bytes(&self) -> &[u8] {
        &self.ssid[..self.ssid_len as usize]
    }
}

/// Parsea un beacon (subtipo 8) o probe-response (subtipo 5).
/// Devuelve `None` si la trama no es eso o viene truncada:
/// una trama rota del aire se descarta, nunca se adivina.
pub fn parsear_beacon(trama: &[u8]) -> Option<RedVista> {
    if trama.len() < 24 + 12 {
        return None;
    }
    let fc = u16::from_le_bytes([trama[0], trama[1]]);
    let tipo = (fc >> 2) & 0x3;
    let subtipo = (fc >> 4) & 0xF;
    if tipo != 0 || (subtipo != 8 && subtipo != 5) {
        return None;
    }
    let mut red = RedVista {
        bssid: trama[16..22].try_into().ok()?,
        ssid: [0u8; 32],
        ssid_len: 0,
        canal_ds: 0,
        seguridad: Seguridad::Abierta,
        intervalo_tu: u16::from_le_bytes([trama[32], trama[33]]),
    };
    let capacidad = u16::from_le_bytes([trama[34], trama[35]]);
    let privada = capacidad & 0x0010 != 0;
    let mut p = 36;
    let mut rsn = false;
    let mut wpa = false;
    while p + 2 <= trama.len() {
        let id = trama[p];
        let largo = trama[p + 1] as usize;
        let inicio = p + 2;
        if inicio + largo > trama.len() {
            return None; // IE truncado: trama no confiable.
        }
        let cuerpo = &trama[inicio..inicio + largo];
        match id {
            0 if largo <= 32 => {
                red.ssid[..largo].copy_from_slice(cuerpo);
                red.ssid_len = largo as u8;
            }
            3 if largo >= 1 => red.canal_ds = cuerpo[0],
            48 => rsn = true,
            // WPA via IE de vendedor 221 con OUI 00:50:f2 tipo 1.
            221 if largo >= 4 && cuerpo[..4] == [0x00, 0x50, 0xF2, 0x01] => wpa = true,
            _ => {}
        }
        p = inicio + largo;
    }
    red.seguridad = if rsn {
        Seguridad::Rsn
    } else if wpa {
        Seguridad::Wpa
    } else if privada {
        Seguridad::PrivadaSinRsn
    } else {
        Seguridad::Abierta
    };
    Some(red)
}
