//! ChaseOS WiFi MT7921 (MediaTek) — carril 3 de M-444.
//!
//! Alcance honesto de esta crate: todo lo que se puede probar
//! sin el hardware real. QEMU no emula un MT7921, asi que aqui
//! vive la logica pura `no_std` (cero crates) que el kernel
//! usara tal cual sobre hardware real:
//!
//! - Tabla de identidad PCI/USB de la familia MT7921/MT7922/
//!   MT7920 tal como la declara el driver mt76 de Linux
//!   (hechos publicos de identificacion, sin copiar codigo
//!   GPL: esta crate es implementacion propia MIT).
//! - Manifiesto de firmware: que archivos exige cada chip,
//!   de donde salen (linux-firmware), bajo que licencia se
//!   redistribuyen y la puerta de huella SHA-256 que debe
//!   pasar antes de tocar el chip.
//! - Maquina de estados de arranque (bring-up) con compuertas:
//!   ningun paso de hardware se marca hecho sin su evidencia.
//! - Modelo de anillos DMA (indices, propiedad, lleno/vacio)
//!   generico para las colas WFDMA del transporte PCIe y las
//!   colas bulk del transporte USB.
//! - Escaneo 802.11: constructor de probe request y lector de
//!   beacon/probe-response (SSID, canal, seguridad RSN/WPA),
//!   que es lo que un escaneo activo/pasivo necesita del lado
//!   del anfitrion una vez el firmware corre.
//!
//! Lo que esta crate NO hace, declarado sin maquillaje: no
//! escribe registros MMIO del MT7921, no descarga firmware al
//! MCU, no asocia ni autentica. Esos pasos exigen la tarjeta
//! real (o su manual de registros, que MediaTek no publica)
//! y quedan como siguientes etapas con sus compuertas ya
//! puestas en la maquina de estados. Fingirlos en QEMU seria
//! un OK falso, y en esta casa eso esta prohibido.

#![no_std]

pub mod escaneo;
pub mod firmware;
pub mod identidad;
pub mod sha256;

/// Bus por el que aparece la tarjeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    Pcie,
    Usb,
}

/// Variante de silicio de la familia. Decide firmware y bandas:
/// MT7921 es Wi-Fi 6 (2,4/5 GHz), MT7921K y MT7922 son Wi-Fi 6E
/// (suman 6 GHz), MT7920 es Wi-Fi 6 de gama de entrada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Mt7921,
    Mt7921k,
    Mt7922,
    Mt7920,
}

impl Chip {
    pub fn nombre(self) -> &'static str {
        match self {
            Chip::Mt7921 => "MT7921",
            Chip::Mt7921k => "MT7921K (RZ608)",
            Chip::Mt7922 => "MT7922 (RZ616)",
            Chip::Mt7920 => "MT7920",
        }
    }

    /// Solo las variantes 6E pueden escanear la banda de 6 GHz,
    /// y aun asi el escaneo activo alli esta restringido por
    /// regulacion: en 6 GHz se escucha pasivo salvo canales
    /// PSC y con dominio regulatorio conocido.
    pub fn banda_6ghz(self) -> bool {
        matches!(self, Chip::Mt7921k | Chip::Mt7922)
    }
}

/// Etapas del arranque de la tarjeta, en el orden que exige el
/// protocolo connac2 de MediaTek segun lo documenta el driver
/// mt76: primero el parche de ROM bajo semaforo de hardware,
/// luego el codigo RAM del MCU WM, esperar a que el firmware
/// declare listo (N9 ready), inicializar anillos y recien
/// ahi pedir escaneo por comandos MCU. Cada etapa es una
/// compuerta: no se avanza sin la evidencia de la anterior.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Etapa {
    Detectada = 0,
    FirmwareVerificado = 1,
    ParcheRomCargado = 2,
    CodigoRamCargado = 3,
    FirmwareListo = 4,
    AnillosListos = 5,
    EscaneoPosible = 6,
}

/// Maquina de estados del bring-up. Solo avanza de a una etapa
/// y solo si el llamador presenta la evidencia que la etapa
/// exige; cualquier intento de saltar devuelve error y deja el
/// estado intacto, para que un fallo a mitad de camino (por
/// ejemplo el semaforo de parche quedado tomado tras un
/// reinicio tibio, fallo conocido de esta familia) se pueda
/// diagnosticar en vez de colgar el arranque.
#[derive(Clone, Copy, Debug)]
pub struct Arranque {
    etapa: Etapa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorArranque {
    /// Se intento avanzar mas de una etapa de una vez.
    SaltoDeEtapa,
    /// La evidencia presentada no corresponde a la etapa.
    EvidenciaInsuficiente,
}

impl Arranque {
    pub fn nuevo() -> Self {
        Arranque {
            etapa: Etapa::Detectada,
        }
    }

    pub fn etapa(&self) -> Etapa {
        self.etapa
    }

    /// Avanza a `destino` si es exactamente la siguiente etapa
    /// y `evidencia` es verdadera. La evidencia la produce el
    /// transporte real (huella verificada, semaforo liberado,
    /// bit de firmware listo leido del chip); esta crate nunca
    /// la fabrica.
    pub fn avanzar(&mut self, destino: Etapa, evidencia: bool) -> Result<(), ErrorArranque> {
        if destino as u8 != self.etapa as u8 + 1 {
            return Err(ErrorArranque::SaltoDeEtapa);
        }
        if !evidencia {
            return Err(ErrorArranque::EvidenciaInsuficiente);
        }
        self.etapa = destino;
        Ok(())
    }

    /// Vuelve al inicio tras un fallo de carga. El llamador es
    /// responsable de liberar el semaforo de parche y reiniciar
    /// el MCU antes de reintentar, como exige el protocolo.
    pub fn reiniciar(&mut self) {
        self.etapa = Etapa::Detectada;
    }
}

impl Default for Arranque {
    fn default() -> Self {
        Self::nuevo()
    }
}

/// Anillo de descriptores DMA: el modelo de indices que usan
/// las colas WFDMA (PCIe) y que sirve igual para las colas
/// bulk USB. Capacidad potencia de dos, un hueco siempre libre
/// para distinguir lleno de vacio sin contador compartido con
/// el hardware. El descriptor en si (direccion fisica, largo,
/// banderas) lo define el transporte; aqui solo vive la
/// aritmetica de propiedad productor/consumidor, que es donde
/// los drivers se cuelgan cuando se hace mal.
#[derive(Clone, Copy, Debug)]
pub struct Anillo {
    capacidad: u32,
    productor: u32,
    consumidor: u32,
}

impl Anillo {
    /// `capacidad` debe ser potencia de dos entre 2 y 4096.
    pub fn nuevo(capacidad: u32) -> Option<Self> {
        if !(2..=4096).contains(&capacidad) || !capacidad.is_power_of_two() {
            return None;
        }
        Some(Anillo {
            capacidad,
            productor: 0,
            consumidor: 0,
        })
    }

    fn mascara(&self) -> u32 {
        self.capacidad - 1
    }

    pub fn ocupados(&self) -> u32 {
        self.productor.wrapping_sub(self.consumidor) & self.mascara()
    }

    pub fn libres(&self) -> u32 {
        self.capacidad - 1 - self.ocupados()
    }

    pub fn vacio(&self) -> bool {
        self.productor == self.consumidor
    }

    pub fn lleno(&self) -> bool {
        self.libres() == 0
    }

    /// Reserva el siguiente hueco para el productor (anfitrion
    /// en TX/comandos, hardware en RX). Devuelve el indice del
    /// descriptor o `None` si el anillo esta lleno: nunca pisa
    /// un descriptor que el consumidor aun no proceso.
    pub fn producir(&mut self) -> Option<u32> {
        if self.lleno() {
            return None;
        }
        let indice = self.productor & self.mascara();
        self.productor = self.productor.wrapping_add(1) & self.mascara();
        Some(indice)
    }

    /// Entrega el descriptor mas viejo al consumidor, o `None`
    /// si el anillo esta vacio.
    pub fn consumir(&mut self) -> Option<u32> {
        if self.vacio() {
            return None;
        }
        let indice = self.consumidor & self.mascara();
        self.consumidor = self.consumidor.wrapping_add(1) & self.mascara();
        Some(indice)
    }
}
