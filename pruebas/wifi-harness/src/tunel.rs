//! Túnel de tramas 802.11 crudas para probar la pila del kernel
//! dentro de QEMU, donde no hay dispositivo WiFi emulado.
//!
//! Idea: el kernel ya sabe hablar virtio-net/Ethernet y serie. La
//! pila WiFi del kernel encapsula cada trama 802.11 en este formato
//! y la manda al anfitrión (EtherType experimental 0x88B5 sobre el
//! hub de QEMU, como ya hace el respondedor DNS de probar-qemu.sh,
//! o por serie); el simulador de este crate responde con las tramas
//! del AP simulado. Así escaneo/asociación/datos del kernel se
//! prueban de verdad en QEMU sin fingir un hardware que QEMU no
//! emula. Este módulo es solo el codec del túnel, con sus negativos.

/// EtherType experimental (IEEE 802 local experimental) propuesto.
pub const ETHERTYPE_TUNEL: u16 = 0x88b5;
const MAGIA: &[u8; 4] = b"CHW1"; // ChaseOS WiFi tunel v1
const CABECERA: usize = 4 + 1 + 1 + 2 + 2; // magia, canal, rssi, reservado, longitud

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TramaTunel {
    pub canal: u8,
    pub rssi_dbm: i16,
    /// Trama 802.11 tal como viaja por el aire, con FCS.
    pub en_aire: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorTunel {
    Truncado,
    MagiaInvalida,
    LongitudNoCoincide { declarada: usize, real: usize },
}

pub fn codificar(trama: &TramaTunel) -> Vec<u8> {
    let mut v = Vec::with_capacity(CABECERA + trama.en_aire.len());
    v.extend_from_slice(MAGIA);
    v.push(trama.canal);
    v.push(trama.rssi_dbm as i8 as u8);
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&(trama.en_aire.len() as u16).to_le_bytes());
    v.extend_from_slice(&trama.en_aire);
    v
}

pub fn decodificar(datos: &[u8]) -> Result<TramaTunel, ErrorTunel> {
    if datos.len() < CABECERA {
        return Err(ErrorTunel::Truncado);
    }
    if &datos[0..4] != MAGIA {
        return Err(ErrorTunel::MagiaInvalida);
    }
    let declarada = u16::from_le_bytes([datos[8], datos[9]]) as usize;
    let real = datos.len() - CABECERA;
    if declarada != real {
        return Err(ErrorTunel::LongitudNoCoincide { declarada, real });
    }
    Ok(TramaTunel {
        canal: datos[4],
        rssi_dbm: datos[5] as i8 as i16,
        en_aire: datos[CABECERA..].to_vec(),
    })
}
