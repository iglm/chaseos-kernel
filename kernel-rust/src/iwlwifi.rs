// WiFi Intel (iwlwifi): deteccion PCI y esqueleto de arranque.
//
// M-444 carril 4 (2026-12-24). Este modulo es logica pura `core`
// sin asignacion y sin E/S: todavia NO toca el hardware, NO carga
// firmware, NO escanea y NO asocia. Su trabajo es clasificar lo
// que el escaneo PCI existente ya ve, decir que firmware pediria
// cada familia y poner compuertas de estado para que nadie declare
// "WiFi funcionando" antes de escaneo + asociacion + datos.
//
// Integracion prevista (un paso, cuando el integrador lo apruebe):
// en `main.rs` declarar `mod iwlwifi;` y, dentro de `report_pci`,
// llamar `classify(vendor, device, class)` para etiquetar la linea.
// No se toca `main.rs` en este carril para no pisar a los demas
// carriles de M-444 que editan el monolito.
//
// Firmware: ningun blob `.ucode`/`.pnvm` vive en este repo ni se
// incrusta con `include_bytes!`. El plan legal es carga bajo
// demanda desde un archivo que aporta el usuario o el instalador
// (ver docs/WIFI-INTEL-IWLWIFI-M444.md). Aqui solo se valida el
// NOMBRE esperado y el contenedor TLV, nunca se modifica el blob.

/// Vendedor PCI de Intel.
pub const INTEL_VENDOR: u16 = 0x8086;
/// Clase PCI (base 0x02 red, subclase 0x80 "otra red"): asi se
/// anuncian las tarjetas WiFi Intel. Es el valor que `report_pci`
/// ya calcula como `(reg >> 16) & 0xFFFF` del registro 0x08.
pub const PCI_CLASS_NETWORK_OTHER: u16 = 0x0280;

/// Familia de silicio segun el modo de firmware que la gobierna.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// 1000/2000/5000/6000 y parientes: opmode DVM (iwldvm).
    LegacyDvm,
    /// 3160/3165/3168/7260/7265: opmode MVM, firmware congelado.
    Mvm7000,
    /// 8260/8265: opmode MVM, firmware congelado en -36.
    Mvm8000,
    /// 9260 discreta y 946x/9560 CNVi: MVM, firmware -46.
    Mvm9000,
    /// AX200 discreta PCIe: primer objetivo moderno recomendado.
    Ax200,
    /// AX201/AX203/AX101 integradas CNVi: dependen del chipset.
    Ax201Cnvi,
    /// AX210 discreta Wi-Fi 6E: segundo objetivo, exige .pnvm.
    Ax210,
    /// AX211/AX411 integradas CNVi Wi-Fi 6E.
    Ax211Cnvi,
    /// BE200 discreta Wi-Fi 7: opmode MLD, solo detectar por ahora.
    Be200,
    /// BE201/BE202 integradas CNVi Wi-Fi 7.
    Be201Cnvi,
}

/// Veredicto del carril para cada familia (detalle en el documento).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Primera familia a implementar si se compra/elige tarjeta.
    FirstTarget,
    /// Viable si el hardware de Lucas ya es de esta familia.
    Candidate,
    /// Despues de la primera, reutilizando el camino MVM.
    SecondTarget,
    /// Se detecta y se nombra; no se intenta cargar firmware aun.
    DetectOnly,
    /// No se implementa: obsoleta o duplica un opmode entero.
    Reject,
}

/// Lo que se sabe de un dispositivo solo con su identidad PCI.
/// El subsistema y el tipo de radio (RF) afinan el firmware exacto
/// en varias familias; por eso `firmware_prefixes` puede traer mas
/// de un candidato y el cargador futuro debe resolver con el
/// subsistema antes de pedir un archivo concreto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub family: Family,
    pub name: &'static str,
    pub verdict: Verdict,
    /// Integrada CNVi: el MAC vive en el chipset y el modulo M.2
    /// es solo radio; sin el chipset correcto ni siquiera enumera.
    pub cnvi: bool,
    /// Prefijos de archivo `.ucode` aceptables, sin la version API
    /// ni la extension: p. ej. `iwlwifi-cc-a0-` + `77` + `.ucode`.
    pub firmware_prefixes: &'static [&'static str],
    /// Nombre exacto del `.pnvm` (configuracion de plataforma y
    /// regulatoria) cuando la familia lo exige; `None` si no.
    pub pnvm_name: Option<&'static str>,
}

const fn info(
    family: Family,
    name: &'static str,
    verdict: Verdict,
    cnvi: bool,
    firmware_prefixes: &'static [&'static str],
    pnvm_name: Option<&'static str>,
) -> DeviceInfo {
    DeviceInfo {
        family,
        name,
        verdict,
        cnvi,
        firmware_prefixes,
        pnvm_name,
    }
}

/// Clasifica un dispositivo PCI. Devuelve `None` si no es Intel o
/// si su clase no es la de red "otra" (una Ethernet Intel 0x0200
/// no debe colarse como WiFi). Un Intel 0x0280 desconocido tambien
/// devuelve `None`: sin tabla verificada contra la configuracion
/// de Linux (drv.c / cfg) no se inventa familia ni firmware.
pub fn classify(vendor: u16, device: u16, class_code: u16) -> Option<DeviceInfo> {
    if vendor != INTEL_VENDOR || class_code != PCI_CLASS_NETWORK_OTHER {
        return None;
    }
    Some(match device {
        // DVM heredado (ejemplo verificado: 6205). Se nombra para
        // decir "no" con conocimiento, no para soportarlo.
        0x0082 => info(
            Family::LegacyDvm,
            "Centrino Advanced-N 6205 (DVM)",
            Verdict::Reject,
            false,
            &["iwlwifi-6000g2a-"],
            None,
        ),
        0x08b1 | 0x08b2 => info(
            Family::Mvm7000,
            "Wireless 7260",
            Verdict::Candidate,
            false,
            &["iwlwifi-7260-"],
            None,
        ),
        0x08b3 | 0x08b4 => info(
            Family::Mvm7000,
            "Wireless 3160",
            Verdict::Candidate,
            false,
            &["iwlwifi-3160-"],
            None,
        ),
        // 7265 contra 7265D se distingue por la revision PCI
        // (0x210 = D) y cambia el firmware: -17 contra -29.
        0x095a | 0x095b => info(
            Family::Mvm7000,
            "Wireless 7265/7265D (revisar revision)",
            Verdict::Candidate,
            false,
            &["iwlwifi-7265-", "iwlwifi-7265D-"],
            None,
        ),
        0x24f3 | 0x24f4 => info(
            Family::Mvm8000,
            "Wireless-AC 8260",
            Verdict::Candidate,
            false,
            &["iwlwifi-8000C-"],
            None,
        ),
        0x24fd => info(
            Family::Mvm8000,
            "Wireless-AC 8265",
            Verdict::Candidate,
            false,
            &["iwlwifi-8265-"],
            None,
        ),
        // 2526 cubre 9260 discreta y variantes 9000; el subsistema
        // y la radio deciden entre los dos prefijos.
        0x2526 => info(
            Family::Mvm9000,
            "Wireless-AC 9260/9000",
            Verdict::Candidate,
            false,
            &["iwlwifi-9260-th-b0-jf-b0-", "iwlwifi-9000-pu-b0-jf-b0-"],
            None,
        ),
        0x2723 => info(
            Family::Ax200,
            "Wi-Fi 6 AX200",
            Verdict::FirstTarget,
            false,
            &["iwlwifi-cc-a0-"],
            None,
        ),
        // AX201 CNVi: el prefijo exacto (Qu/QuZ, hr/jf) depende de
        // la radio compañera; se listan los candidatos conocidos.
        0x02f0 => info(
            Family::Ax201Cnvi,
            "Wi-Fi 6 AX201 (CNVi)",
            Verdict::DetectOnly,
            true,
            &[
                "iwlwifi-Qu-b0-hr-b0-",
                "iwlwifi-Qu-b0-jf-b0-",
                "iwlwifi-Qu-c0-hr-b0-",
                "iwlwifi-QuZ-a0-hr-b0-",
                "iwlwifi-QuZ-a0-jf-b0-",
            ],
            None,
        ),
        0x2725 => info(
            Family::Ax210,
            "Wi-Fi 6E AX210",
            Verdict::SecondTarget,
            false,
            &["iwlwifi-ty-a0-gf-a0-"],
            Some("iwlwifi-ty-a0-gf-a0.pnvm"),
        ),
        0x51f0 | 0x51f1 | 0x54f0 | 0x7a70 | 0x7af0 => info(
            Family::Ax211Cnvi,
            "Wi-Fi 6E AX211 (CNVi)",
            Verdict::DetectOnly,
            true,
            &[
                "iwlwifi-so-a0-gf-a0-",
                "iwlwifi-so-a0-gf4-a0-",
                "iwlwifi-so-a0-hr-b0-",
                "iwlwifi-so-a0-jf-b0-",
            ],
            Some("iwlwifi-so-a0-gf-a0.pnvm"),
        ),
        0x272b => info(
            Family::Be200,
            "Wi-Fi 7 BE200",
            Verdict::DetectOnly,
            false,
            &["iwlwifi-gl-c0-fm-c0-"],
            Some("iwlwifi-gl-c0-fm-c0.pnvm"),
        ),
        0xa840 | 0x7740 | 0x4d40 => info(
            Family::Be201Cnvi,
            "Wi-Fi 7 BE201 (CNVi)",
            Verdict::DetectOnly,
            true,
            &["iwlwifi-bz-b0-fm-c0-"],
            Some("iwlwifi-bz-b0-fm-c0.pnvm"),
        ),
        _ => return None,
    })
}

/// Tipo de BAR0. iwlwifi expone sus registros CSR por MMIO en
/// BAR0; un BAR de E/S o una base en cero no es una tarjeta lista.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    Io,
    Mem32,
    Mem64,
}

/// Decodifica BAR0 (y BAR1 como mitad alta si es de 64 bits).
/// Devuelve la base fisica sin los bits de banderas.
pub fn decode_bar0(bar0: u32, bar1: u32) -> Option<(u64, BarKind)> {
    if bar0 & 1 != 0 {
        let base = (bar0 & !0b11) as u64;
        return if base == 0 {
            None
        } else {
            Some((base, BarKind::Io))
        };
    }
    match (bar0 >> 1) & 0b11 {
        0b00 => {
            let base = (bar0 & !0xF) as u64;
            if base == 0 {
                None
            } else {
                Some((base, BarKind::Mem32))
            }
        }
        0b10 => {
            let base = (((bar1 as u64) << 32) | ((bar0 & !0xF) as u64)) as u64;
            if base == 0 {
                None
            } else {
                Some((base, BarKind::Mem64))
            }
        }
        _ => None,
    }
}

/// Valida que un nombre de archivo sea exactamente el firmware que
/// esta familia puede pedir: un prefijo conocido, la version API
/// en digitos y la extension `.ucode`, sin rutas ni trucos. Si
/// valida, devuelve la version API para compararla con el rango
/// que el controlador futuro declare compatible (minimo/maximo,
/// como hace Linux al bajar de version en version).
pub fn firmware_api_version(info: &DeviceInfo, file_name: &str) -> Option<u32> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return None;
    }
    let stem = file_name.strip_suffix(".ucode")?;
    for prefix in info.firmware_prefixes {
        if let Some(api) = stem.strip_prefix(prefix) {
            if api.is_empty() || !api.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            return api.parse::<u32>().ok();
        }
    }
    None
}

/// El `.pnvm` no lleva version en el nombre: o es el exacto de la
/// familia o no se carga. Cargar el pnvm de otra plataforma es
/// pedirle a la radio una regulacion que no es la suya.
pub fn pnvm_name_ok(info: &DeviceInfo, file_name: &str) -> bool {
    match info.pnvm_name {
        Some(expected) => file_name == expected,
        None => false,
    }
}

// ---------------- contenedor TLV del archivo .ucode ----------------
//
// Formato documentado por el encabezado de Linux `iwl-fw-file.h`
// (dual BSD/GPLv2; aqui se reimplementa la lectura, no se copia
// codigo): 88 bytes de encabezado (cero, magia, nombre legible de
// 64 bytes, version, build, alternativas) y despues TLVs de
// tipo u16 + alternativa u16 + longitud u32, cada uno rellenado
// a multiplo de 4. Esto valida el contenedor; no interpreta las
// secciones ni dice que el firmware sea el correcto para la radio.

/// Magia del contenedor TLV (`IWL_TLV_UCODE_MAGIC`).
pub const UCODE_TLV_MAGIC: u32 = 0x0a4c_5749;
/// Tamano del encabezado TLV antes del primer TLV.
pub const UCODE_HEADER_LEN: usize = 88;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirmwareError {
    TooShort,
    BadMagic,
    TruncatedTlv,
    LengthOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UcodeHeader {
    /// Version cruda tal como viene en el archivo; su codificacion
    /// mayor/menor/API/serial no se decodifica hasta contrastarla
    /// con un archivo real aportado por el usuario.
    pub version_raw: u32,
    pub build: u32,
    pub alternatives: u64,
}

fn le32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn parse_ucode_header(bytes: &[u8]) -> Result<UcodeHeader, FirmwareError> {
    if bytes.len() < UCODE_HEADER_LEN {
        return Err(FirmwareError::TooShort);
    }
    if le32(bytes, 0) != Some(0) || le32(bytes, 4) != Some(UCODE_TLV_MAGIC) {
        return Err(FirmwareError::BadMagic);
    }
    let version_raw = le32(bytes, 72).ok_or(FirmwareError::TooShort)?;
    let build = le32(bytes, 76).ok_or(FirmwareError::TooShort)?;
    let low = le32(bytes, 80).ok_or(FirmwareError::TooShort)? as u64;
    let high = le32(bytes, 84).ok_or(FirmwareError::TooShort)? as u64;
    Ok(UcodeHeader {
        version_raw,
        build,
        alternatives: low | (high << 32),
    })
}

/// Un TLV ya delimitado dentro del archivo, sin copiar sus datos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tlv<'a> {
    pub kind: u16,
    pub alternative: u16,
    pub data: &'a [u8],
}

/// Recorre los TLVs con guardas de limites: cualquier longitud que
/// se salga del archivo es error, nunca una lectura fuera de rango.
pub struct TlvIter<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> TlvIter<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, FirmwareError> {
        parse_ucode_header(bytes)?;
        Ok(Self {
            bytes,
            offset: UCODE_HEADER_LEN,
        })
    }
}

impl<'a> Iterator for TlvIter<'a> {
    type Item = Result<Tlv<'a>, FirmwareError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.bytes.len() {
            return None;
        }
        let header = match self.bytes.get(self.offset..self.offset + 8) {
            Some(h) => h,
            None => {
                self.offset = self.bytes.len();
                return Some(Err(FirmwareError::TruncatedTlv));
            }
        };
        let kind = u16::from_le_bytes([header[0], header[1]]);
        let alternative = u16::from_le_bytes([header[2], header[3]]);
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let data_start = self.offset + 8;
        let data_end = match data_start.checked_add(length) {
            Some(end) => end,
            None => {
                self.offset = self.bytes.len();
                return Some(Err(FirmwareError::LengthOverflow));
            }
        };
        let data = match self.bytes.get(data_start..data_end) {
            Some(d) => d,
            None => {
                self.offset = self.bytes.len();
                return Some(Err(FirmwareError::TruncatedTlv));
            }
        };
        // Relleno a multiplo de 4 despues de cada TLV.
        let padded = (length + 3) & !3;
        self.offset = data_start.saturating_add(padded);
        Some(Ok(Tlv {
            kind,
            alternative,
            data,
        }))
    }
}

// ---------------- compuertas de arranque ----------------
//
// La escalera que el controlador futuro debe subir en orden. Cada
// peldaño exige evidencia en hardware real; saltarse uno es error
// de programacion, y `wifi_working` solo es verdad en el ultimo.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Identidad PCI clasificada. Esto es lo unico probado hoy.
    Detected,
    /// BAR0 MMIO mapeado y CSR leido sin colgar el bus.
    BarMapped,
    /// Archivo de firmware validado (nombre, contenedor, rango API).
    FirmwareVerified,
    /// Imagen INIT cargada y notificacion ALIVE recibida.
    InitAlive,
    /// Imagen runtime cargada y ALIVE de runtime recibido.
    RuntimeAlive,
    /// NVM/OTP leido, pnvm aplicado si aplica, canales conocidos.
    NvmReady,
    /// Escaneo real: redes vistas con SSID/BSSID/canal.
    Scanning,
    /// Autenticacion + asociacion + WPA2 completadas.
    Associated,
    /// Datos de ida y vuelta (DHCP/ping) sobre la interfaz.
    DataPath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BringUp {
    stage: Stage,
}

impl BringUp {
    pub fn new() -> Self {
        Self {
            stage: Stage::Detected,
        }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// Sube exactamente un peldaño. Cualquier salto devuelve error
    /// y deja el estado como estaba.
    pub fn advance(&mut self, next: Stage) -> Result<(), Stage> {
        let expected = match self.stage {
            Stage::Detected => Stage::BarMapped,
            Stage::BarMapped => Stage::FirmwareVerified,
            Stage::FirmwareVerified => Stage::InitAlive,
            Stage::InitAlive => Stage::RuntimeAlive,
            Stage::RuntimeAlive => Stage::NvmReady,
            Stage::NvmReady => Stage::Scanning,
            Stage::Scanning => Stage::Associated,
            Stage::Associated => Stage::DataPath,
            Stage::DataPath => return Err(self.stage),
        };
        if next != expected {
            return Err(self.stage);
        }
        self.stage = next;
        Ok(())
    }

    pub fn can_scan(&self) -> bool {
        self.stage >= Stage::NvmReady
    }

    /// La unica frase que autoriza decir "WiFi funcionando".
    pub fn wifi_working(&self) -> bool {
        self.stage == Stage::DataPath
    }
}

impl Default for BringUp {
    fn default() -> Self {
        Self::new()
    }
}
