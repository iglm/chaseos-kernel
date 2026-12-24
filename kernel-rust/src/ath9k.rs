//! Controlador escuela ath9k (M-444 carril 2, 2026-12-24).
//!
//! Primera pieza WiFi propia de ChaseOS: deteccion PCI de la
//! familia Atheros AR5416/AR9160/AR928x/AR9300 (vendedor 0x168c),
//! mapa de registros MMIO, anillos DMA RX/TX por descriptores
//! enlazados, calibracion minima declarada, maquina de estados
//! y escaneo pasivo/activo a nivel de trama 802.11 (constructor
//! de probe request y parser de beacon/probe response).
//!
//! Firmware: la familia ath9k PCI/PCIe NO requiere firmware
//! cargado desde el sistema operativo (verificado en la wiki
//! de Debian ath9k y en la politica de firmware de LainOS el
//! 2026-12-24; detalle en docs/WIFI-ATH9K-ESCUELA-M444.md).
//! Por eso este modulo no incluye ni carga ningun binario.
//! La variante USB ath9k_htc es otra familia: si requiere
//! firmware, y solo su version 1.4.0 de open-ath9k-htc-firmware
//! es software libre; no se incluye aqui porque este carril es
//! PCI/PCIe y porque ningun binario entra sin su licencia y su
//! fuente al lado.
//!
//! Limites honestos de escuela, sin maquillar:
//! - QEMU no emula ath9k: nada de esto se ha probado contra
//!   silicio real. La evidencia es el harness host con MMIO
//!   simulado (kernel-rust/ath9k-host) y el comando `wifi` en
//!   QEMU, que debe decir "no encontrada" sin fingir OK.
//! - No hay tablas de inicializacion PHY/RF (inivals), ni ANI,
//!   ni calibracion de ganancia/potencia desde EEPROM: la
//!   calibracion minima valida presencia de EEPROM, fija el
//!   piso de ruido por defecto y la tabla de canales. Sin
//!   inivals por chip, una tarjeta real aun no sintoniza.
//! - Los descriptores usan la cabecera enlazada clasica
//!   (link/data/ctl0/ctl1) con palabras de estado reservadas;
//!   el formato exacto de estado por revision se cierra con
//!   hardware real en la mano, no de memoria.
//! - Sin asociacion, sin WPA, sin cifrado: escaneo es el techo
//!   de esta etapa, y aun el escaneo real espera hardware.

#![allow(dead_code)]

// ---------------- deteccion PCI ----------------

pub const VENDEDOR_ATHEROS: u16 = 0x168c;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chip {
    pub device: u16,
    pub nombre: &'static str,
    pub banda_5ghz: bool,
}

/// IDs verificados en hw.h del ath9k (drivers/net/wireless/ath/
/// ath9k/hw.h) y en la lista de dispositivos de la wiki Debian.
pub const CHIPS: &[Chip] = &[
    Chip { device: 0x0023, nombre: "AR5416 PCI", banda_5ghz: true },
    Chip { device: 0x0024, nombre: "AR5418 PCIe", banda_5ghz: true },
    Chip { device: 0x0027, nombre: "AR9160 PCI", banda_5ghz: true },
    Chip { device: 0x0029, nombre: "AR922x PCI", banda_5ghz: false },
    Chip { device: 0x002a, nombre: "AR9280 PCIe", banda_5ghz: true },
    Chip { device: 0x002b, nombre: "AR9285 PCIe", banda_5ghz: false },
    Chip { device: 0x002c, nombre: "AR2427 PCIe", banda_5ghz: false },
    Chip { device: 0x002d, nombre: "AR9287 PCI", banda_5ghz: true },
    Chip { device: 0x002e, nombre: "AR9287 PCIe", banda_5ghz: true },
    Chip { device: 0x0030, nombre: "AR9300 PCIe", banda_5ghz: true },
    Chip { device: 0x0032, nombre: "AR9485 PCIe", banda_5ghz: false },
    Chip { device: 0x0033, nombre: "AR9580 PCIe", banda_5ghz: true },
    Chip { device: 0x0034, nombre: "AR9462 PCIe", banda_5ghz: true },
];

pub fn clasificar(vendor: u16, device: u16) -> Option<&'static Chip> {
    if vendor != VENDEDOR_ATHEROS {
        return None;
    }
    CHIPS.iter().find(|c| c.device == device)
}

/// BAR0 de ath9k es memoria (MMIO), no puertos. Devuelve la
/// base fisica si el BAR es de memoria y no nulo; el bit 0 en
/// 1 indicaria E/S y aqui se rechaza en vez de adivinar.
pub fn base_mmio_desde_bar0(bar0: u32) -> Option<u64> {
    if bar0 & 0x1 != 0 {
        return None;
    }
    let base = (bar0 & !0xF) as u64;
    if base == 0 {
        None
    } else {
        Some(base)
    }
}

// ---------------- registros MMIO ----------------
// Desplazamientos verificados en reg.h del ath9k el 2026-12-24.

pub mod reg {
    pub const AR_CR: u32 = 0x0008; // comando
    pub const AR_CR_RXE: u32 = 0x0000_0004; // habilitar RX (pre-AR9300)
    pub const AR_CR_RXD: u32 = 0x0000_0020; // deshabilitar RX
    pub const AR_RXDP: u32 = 0x000c; // puntero descriptor RX
    pub const AR_CFG: u32 = 0x0014;
    pub const AR_IER: u32 = 0x0024; // habilitar interrupciones
    pub const AR_TXCFG: u32 = 0x0030;
    pub const AR_RXCFG: u32 = 0x0034;
    pub const AR_Q0_TXDP: u32 = 0x0800; // puntero descriptor TX cola 0
    pub const AR_Q_TXE: u32 = 0x0840; // habilitar colas TX
    pub const AR_Q_TXD: u32 = 0x0880; // deshabilitar colas TX
    pub const AR_EEPROM: u32 = 0x401c;
    pub const AR_EEPROM_ABSENT: u32 = 0x0000_0100;
    pub const AR_EEPROM_CORRUPT: u32 = 0x0000_0200;
    /// Revision de silicio; el desplazamiento depende del chip
    /// (AR9100: 0x0600, AR9340: 0x400c, resto escuela: 0x4020).
    pub const AR_SREV: u32 = 0x4020;
    pub const AR_STA_ID0: u32 = 0x8000; // MAC propia, palabra baja
    pub const AR_STA_ID1: u32 = 0x8004; // MAC propia, palabra alta
    pub const AR_BSS_ID0: u32 = 0x8008;
    pub const AR_BSS_ID1: u32 = 0x800c;
    pub const AR_RX_FILTER: u32 = 0x803c;
    pub const AR_TSF_L32: u32 = 0x804c;
    pub const AR_TSF_U32: u32 = 0x8050;
}

/// Filtro de recepcion escuela para escaneo: bits por cerrar
/// contra hardware real (unicast/broadcast/beacon/probe). Se
/// nombra escuela a proposito: no se afirma como valor final.
pub const FILTRO_ESCANEO_ESCUELA: u32 = 0x0000_00ff;

/// Acceso a registros abstraido para poder probar la logica en
/// el host con un MMIO simulado, sin tarjeta y sin QEMU.
pub trait Mmio {
    fn leer32(&mut self, offset: u32) -> u32;
    fn escribir32(&mut self, offset: u32, valor: u32);
}

/// MMIO real sobre la base fisica del BAR0. Solo se construye
/// cuando el escaneo PCI encontro una tarjeta ath9k de verdad.
pub struct MmioReal {
    pub base: u64,
}

impl Mmio for MmioReal {
    fn leer32(&mut self, offset: u32) -> u32 {
        unsafe { core::ptr::read_volatile((self.base + offset as u64) as *const u32) }
    }
    fn escribir32(&mut self, offset: u32, valor: u32) {
        unsafe { core::ptr::write_volatile((self.base + offset as u64) as *mut u32, valor) }
    }
}

// ---------------- DMA: descriptores y anillos ----------------

/// Descriptor enlazado escuela: cabecera clasica de 16 bytes
/// (siguiente, buffer, control) y palabras de estado que el
/// hardware rellena al completar. Direcciones fisicas de 32
/// bits: ath9k escuela exige DMA bajo 4 GiB y lo verifica.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Descriptor {
    pub link: u32,
    pub data: u32,
    pub ctl0: u32,
    pub ctl1: u32,
    pub estado: [u32; 4],
}

impl Descriptor {
    pub const VACIO: Descriptor = Descriptor {
        link: 0,
        data: 0,
        ctl0: 0,
        ctl1: 0,
        estado: [0; 4],
    };
    /// ctl0 escuela: longitud del buffer en los 12 bits bajos.
    pub fn con_buffer(link: u32, data: u32, longitud: u16) -> Descriptor {
        Descriptor {
            link,
            data,
            ctl0: (longitud as u32) & 0x0fff,
            ctl1: 0,
            estado: [0; 4],
        }
    }
    pub fn longitud(&self) -> u16 {
        (self.ctl0 & 0x0fff) as u16
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorDma {
    DireccionAlta,    // >= 4 GiB: no cabe en el descriptor
    Desalineada,      // descriptor o buffer sin alinear
    LongitudInvalida, // 0 o mayor que el maximo escuela
}

pub const LONGITUD_MAXIMA: u16 = 0x0fff;

pub fn validar_dma(fisica: u64, alineacion: u64, longitud: u16) -> Result<u32, ErrorDma> {
    if fisica >= 0x1_0000_0000 {
        return Err(ErrorDma::DireccionAlta);
    }
    if alineacion == 0 || fisica % alineacion != 0 {
        return Err(ErrorDma::Desalineada);
    }
    if longitud == 0 || longitud > LONGITUD_MAXIMA {
        return Err(ErrorDma::LongitudInvalida);
    }
    Ok(fisica as u32)
}

/// Anillo circular de descriptores con cabeza/cola propias.
/// El hardware recorre `link`; el anfitrion produce en la cola
/// y consume en la cabeza. Lleno y vacio se distinguen por el
/// contador, no sacrificando un hueco.
pub struct Anillo<const N: usize> {
    pub descriptores: [Descriptor; N],
    cabeza: usize,
    cola: usize,
    ocupados: usize,
}

impl<const N: usize> Anillo<N> {
    pub fn nuevo() -> Self {
        Anillo {
            descriptores: [Descriptor::VACIO; N],
            cabeza: 0,
            cola: 0,
            ocupados: 0,
        }
    }

    /// Enlaza cada descriptor con la direccion fisica del
    /// siguiente, cerrando el circulo. `base` es la fisica del
    /// descriptor 0; el paso es el tamano del descriptor.
    pub fn enlazar(&mut self, base: u64) -> Result<u32, ErrorDma> {
        let paso = core::mem::size_of::<Descriptor>() as u64;
        let primera = validar_dma(base, 16, 1)?;
        for i in 0..N {
            let siguiente = base + ((i + 1) % N) as u64 * paso;
            self.descriptores[i].link = validar_dma(siguiente, 16, 1)?;
        }
        Ok(primera)
    }

    pub fn producir(&mut self, data: u32, longitud: u16) -> bool {
        if self.ocupados >= N {
            return false;
        }
        let link = self.descriptores[self.cola].link;
        self.descriptores[self.cola] = Descriptor::con_buffer(link, data, longitud);
        self.cola = (self.cola + 1) % N;
        self.ocupados += 1;
        true
    }

    pub fn consumir(&mut self) -> Option<Descriptor> {
        if self.ocupados == 0 {
            return None;
        }
        let d = self.descriptores[self.cabeza];
        self.cabeza = (self.cabeza + 1) % N;
        self.ocupados -= 1;
        Some(d)
    }

    pub fn ocupados(&self) -> usize {
        self.ocupados
    }
    pub fn lleno(&self) -> bool {
        self.ocupados >= N
    }
    pub fn vacio(&self) -> bool {
        self.ocupados == 0
    }
}

// ---------------- maquina de estados ----------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estado {
    SinTarjeta,
    Detectada,
    Reiniciando,
    Calibrando,
    ListaEscaneo,
    Escaneando,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Evento {
    TarjetaEncontrada,
    ReinicioPedido,
    ReinicioOk,
    CalibracionOk,
    EscaneoPedido,
    EscaneoTerminado,
    Fallo,
    TarjetaRetirada,
}

/// Transiciones validas y solo esas: escanear sin calibrar o
/// calibrar sin reiniciar se rechaza devolviendo None, para
/// que el llamador declare el error en vez de fingir avance.
pub fn transicion(estado: Estado, evento: Evento) -> Option<Estado> {
    use Estado::*;
    use Evento::*;
    match (estado, evento) {
        (_, Fallo) => Some(Error),
        (_, TarjetaRetirada) => Some(SinTarjeta),
        (SinTarjeta, TarjetaEncontrada) => Some(Detectada),
        (Detectada, ReinicioPedido) => Some(Reiniciando),
        (Reiniciando, ReinicioOk) => Some(Calibrando),
        (Calibrando, CalibracionOk) => Some(ListaEscaneo),
        (ListaEscaneo, EscaneoPedido) => Some(Escaneando),
        (Escaneando, EscaneoTerminado) => Some(ListaEscaneo),
        (Error, ReinicioPedido) => Some(Reiniciando),
        _ => None,
    }
}

// ---------------- calibracion minima ----------------

/// Piso de ruido por defecto del ath9k (ATH_DEFAULT_NOISE_FLOOR).
pub const PISO_RUIDO_DBM: i16 = -95;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Calibracion {
    pub eeprom_presente: bool,
    pub piso_ruido_dbm: i16,
    pub canales_2ghz: u8,
    pub canales_5ghz: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorCalibracion {
    EepromAusente,
    EepromCorrupta,
    RevisionIlegible, // SREV en 0 o en todo unos: no respondio
}

/// Calibracion minima escuela: comprueba que el silicio
/// responde (SREV legible), que la EEPROM no esta ausente ni
/// corrupta segun AR_EEPROM, y fija piso de ruido y canales
/// segun la banda del chip. NO es calibracion RF: sin inivals
/// ni tablas de ganancia/potencia de EEPROM todavia.
pub fn calibrar_minima<M: Mmio>(mmio: &mut M, chip: &Chip) -> Result<Calibracion, ErrorCalibracion> {
    let srev = mmio.leer32(reg::AR_SREV);
    if srev == 0 || srev == 0xffff_ffff {
        return Err(ErrorCalibracion::RevisionIlegible);
    }
    let eeprom = mmio.leer32(reg::AR_EEPROM);
    if eeprom & reg::AR_EEPROM_ABSENT != 0 {
        return Err(ErrorCalibracion::EepromAusente);
    }
    if eeprom & reg::AR_EEPROM_CORRUPT != 0 {
        return Err(ErrorCalibracion::EepromCorrupta);
    }
    Ok(Calibracion {
        eeprom_presente: true,
        piso_ruido_dbm: PISO_RUIDO_DBM,
        canales_2ghz: 13,
        canales_5ghz: if chip.banda_5ghz { 8 } else { 0 },
    })
}

/// Secuencia de arranque escuela sobre registros: silencia
/// interrupciones, detiene RX/TX, entrega los punteros DMA de
/// los anillos, fija el filtro de escaneo y habilita RX.
/// El orden importa y el harness lo verifica escritura a
/// escritura; contra silicio real aun no se ha ejecutado.
pub fn arrancar<M: Mmio>(mmio: &mut M, rx_primero: u32, tx_primero: u32) {
    mmio.escribir32(reg::AR_IER, 0);
    mmio.escribir32(reg::AR_Q_TXD, 0x0000_03ff);
    mmio.escribir32(reg::AR_CR, reg::AR_CR_RXD);
    mmio.escribir32(reg::AR_RXDP, rx_primero);
    mmio.escribir32(reg::AR_Q0_TXDP, tx_primero);
    mmio.escribir32(reg::AR_RX_FILTER, FILTRO_ESCANEO_ESCUELA);
    mmio.escribir32(reg::AR_CR, reg::AR_CR_RXE);
    mmio.escribir32(reg::AR_Q_TXE, 0x0000_0001);
}

/// MAC propia desde AR_STA_ID0/1, en orden de red.
pub fn leer_mac<M: Mmio>(mmio: &mut M) -> [u8; 6] {
    let baja = mmio.leer32(reg::AR_STA_ID0);
    let alta = mmio.leer32(reg::AR_STA_ID1);
    [
        (baja >> 24) as u8,
        (baja >> 16) as u8,
        (baja >> 8) as u8,
        baja as u8,
        (alta >> 8) as u8,
        alta as u8,
    ]
}

// ---------------- canales y escaneo 802.11 ----------------

pub fn frecuencia_mhz(canal: u8) -> Option<u16> {
    match canal {
        1..=13 => Some(2412 + 5 * (canal as u16 - 1)),
        14 => Some(2484),
        36 => Some(5180),
        40 => Some(5200),
        44 => Some(5220),
        48 => Some(5240),
        149 => Some(5745),
        153 => Some(5765),
        157 => Some(5785),
        161 => Some(5805),
        _ => None,
    }
}

pub const CANALES_2GHZ: [u8; 13] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
pub const CANALES_5GHZ: [u8; 8] = [36, 40, 44, 48, 149, 153, 157, 161];

/// Plan de escaneo: recorre canales con permanencia en ticks.
/// La maquina no toca registros de sintonia todavia (eso es
/// inivals/PHY); ordena el recorrido y recoge resultados.
pub struct PlanEscaneo {
    pub indice: usize,
    pub total: usize,
    pub doble_banda: bool,
}

impl PlanEscaneo {
    pub fn nuevo(doble_banda: bool) -> Self {
        PlanEscaneo {
            indice: 0,
            total: CANALES_2GHZ.len() + if doble_banda { CANALES_5GHZ.len() } else { 0 },
            doble_banda,
        }
    }
    pub fn canal_actual(&self) -> Option<u8> {
        if self.indice < CANALES_2GHZ.len() {
            Some(CANALES_2GHZ[self.indice])
        } else if self.doble_banda && self.indice < self.total {
            Some(CANALES_5GHZ[self.indice - CANALES_2GHZ.len()])
        } else {
            None
        }
    }
    pub fn avanzar(&mut self) -> Option<u8> {
        self.indice += 1;
        self.canal_actual()
    }
    pub fn terminado(&self) -> bool {
        self.indice >= self.total
    }
}

/// Probe request 802.11 de escaneo activo: broadcast, SSID
/// comodin (longitud 0) y tasas soportadas basicas. Devuelve
/// los bytes escritos en `buf`.
pub fn construir_probe_request(mac: [u8; 6], secuencia: u16, buf: &mut [u8]) -> Option<usize> {
    // Cabecera gestion 24 + SSID 2 + tasas 2+4.
    let total = 24 + 2 + 6;
    if buf.len() < total {
        return None;
    }
    for b in buf.iter_mut().take(total) {
        *b = 0;
    }
    buf[0] = 0x40; // tipo gestion, subtipo probe request
    buf[1] = 0x00;
    buf[2] = 0x00;
    buf[3] = 0x00; // duracion
    buf[4..10].copy_from_slice(&[0xff; 6]); // destino broadcast
    buf[10..16].copy_from_slice(&mac); // origen
    buf[16..22].copy_from_slice(&[0xff; 6]); // BSSID comodin
    let seq = (secuencia & 0x0fff) << 4;
    buf[22] = (seq & 0xff) as u8;
    buf[23] = (seq >> 8) as u8;
    buf[24] = 0; // elemento SSID
    buf[25] = 0; // longitud 0: comodin
    buf[26] = 1; // elemento tasas soportadas
    buf[27] = 4;
    buf[28] = 0x82; // 1 Mbps basica
    buf[29] = 0x84; // 2 Mbps basica
    buf[30] = 0x8b; // 5.5 Mbps basica
    buf[31] = 0x96; // 11 Mbps basica
    Some(total)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RedVista {
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: u8,
    pub canal: u8,
}

/// Parser de beacon (subtipo 8) y probe response (subtipo 5):
/// extrae BSSID, SSID y canal del elemento DS. Tramas cortas,
/// de otro tipo o con elementos truncados devuelven None.
pub fn analizar_beacon(trama: &[u8]) -> Option<RedVista> {
    if trama.len() < 24 + 12 {
        return None;
    }
    let fc = trama[0];
    if fc & 0x0c != 0x00 {
        return None; // no es gestion
    }
    let subtipo = fc >> 4;
    if subtipo != 8 && subtipo != 5 {
        return None;
    }
    let mut red = RedVista {
        bssid: [0; 6],
        ssid: [0; 32],
        ssid_len: 0,
        canal: 0,
    };
    red.bssid.copy_from_slice(&trama[16..22]);
    // Cuerpo fijo beacon: timestamp 8 + intervalo 2 + capacidad 2.
    let mut i = 24 + 12;
    while i + 2 <= trama.len() {
        let id = trama[i];
        let len = trama[i + 1] as usize;
        if i + 2 + len > trama.len() {
            return None;
        }
        let datos = &trama[i + 2..i + 2 + len];
        match id {
            0 => {
                let n = core::cmp::min(len, 32);
                red.ssid[..n].copy_from_slice(&datos[..n]);
                red.ssid_len = n as u8;
            }
            3 => {
                if len >= 1 {
                    red.canal = datos[0];
                }
            }
            _ => {}
        }
        i += 2 + len;
    }
    Some(red)
}
