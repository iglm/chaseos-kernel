//! Firmware del MT7921: archivos, licencia y puerta de huella.
//!
//! Hechos verificados en la fuente (linux-firmware, archivo
//! WHENCE y LICENCE.mediatek, consultados 2026-12-24):
//!
//! - El driver mt7921 pide dos archivos WiFi por chip. Para
//!   MT7921/MT7921K/MT7920: `mediatek/WIFI_MT7961_patch_mcu_1_2_hdr.bin`
//!   (parche de ROM del MCU) y `mediatek/WIFI_RAM_CODE_MT7961_1.bin`
//!   (codigo RAM del MCU WM). Para MT7922:
//!   `mediatek/WIFI_MT7922_patch_mcu_1_1_hdr.bin` y
//!   `mediatek/WIFI_RAM_CODE_MT7922_1.bin`. El Bluetooth lleva
//!   su propio archivo y queda fuera de este carril WiFi.
//! - WHENCE declara: "Licence: Redistributable. See
//!   LICENCE.mediatek for details." con SPDX
//!   `LicenseRef-LICENCE.mediatek`.
//! - LICENCE.mediatek dice, textual: "MediaTek Inc. grants
//!   permission to use and redistribute aforementioned firmware
//!   files for the use with devices containing MediaTek
//!   chipsets, but not as part of the Linux kernel or in any
//!   other form which would require these files themselves to
//!   be covered by the terms of the GNU General Public License
//!   or the GNU Lesser General Public License." Y los entrega
//!   sin garantia alguna.
//!
//! Consecuencia de diseno para ChaseOS, que es MIT: el
//! firmware SI se puede redistribuir con la imagen del
//! sistema, pero como archivos separados, sin modificar, solo
//! para uso con chipsets MediaTek, acompanados de su licencia,
//! y jamas enlazado dentro del binario del kernel (eso lo
//! pondria "como parte de" un kernel y ademas ensuciaria la
//! licencia MIT de lo nuestro). Por eso el cargador lo lee
//! bajo demanda desde la particion de arranque
//! (`\EFI\CHASEOS\FIRMWARE\MEDIATEK\...`), verifica su huella
//! SHA-256 contra el manifiesto fijado al empaquetar, y solo
//! entonces lo entrega al transporte. Este repositorio no
//! contiene los binarios: contiene el manifiesto, la licencia
//! citada y el verificador. Quien empaquete la ISO copia los
//! archivos desde linux-firmware con su LICENCE.mediatek al
//! lado y fija las huellas de esa version exacta.

use crate::sha256::sha256;
use crate::Chip;

/// Papel de cada archivo en la secuencia de carga connac2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Papel {
    /// Parche de ROM: va primero, bajo semaforo de hardware.
    ParcheRom,
    /// Codigo RAM del MCU WM: va despues del parche.
    CodigoRam,
}

/// Una entrada del manifiesto de firmware.
#[derive(Clone, Copy, Debug)]
pub struct ArchivoFirmware {
    pub papel: Papel,
    /// Ruta en linux-firmware (la que pide el driver mt76).
    pub ruta_linux_firmware: &'static str,
    /// Nombre 8.3-seguro dentro de la ESP de ChaseOS.
    pub nombre_esp: &'static str,
    /// Tamano plausible en bytes (minimo, maximo). El parche
    /// MT7961 lleva anos en 92192 bytes exactos y el RAM code
    /// ronda 0,7-0,9 MiB segun version; un archivo fuera de
    /// rango es sospechoso antes de mirar la huella.
    pub tamano_min: u32,
    pub tamano_max: u32,
    /// Huella SHA-256 fijada al empaquetar. Todo ceros =
    /// sin fijar: el cargador de produccion debe rechazarlo.
    pub sha256_fijado: [u8; 32],
}

const SIN_FIJAR: [u8; 32] = [0u8; 32];

/// Archivos que exige cada chip, en orden de carga.
pub fn manifiesto(chip: Chip) -> [ArchivoFirmware; 2] {
    match chip {
        Chip::Mt7922 => [
            ArchivoFirmware {
                papel: Papel::ParcheRom,
                ruta_linux_firmware: "mediatek/WIFI_MT7922_patch_mcu_1_1_hdr.bin",
                nombre_esp: "MT7922P.BIN",
                tamano_min: 32 * 1024,
                tamano_max: 512 * 1024,
                sha256_fijado: SIN_FIJAR,
            },
            ArchivoFirmware {
                papel: Papel::CodigoRam,
                ruta_linux_firmware: "mediatek/WIFI_RAM_CODE_MT7922_1.bin",
                nombre_esp: "MT7922R.BIN",
                tamano_min: 256 * 1024,
                tamano_max: 2 * 1024 * 1024,
                sha256_fijado: SIN_FIJAR,
            },
        ],
        // MT7921, MT7921K y MT7920 comparten el firmware MT7961.
        _ => [
            ArchivoFirmware {
                papel: Papel::ParcheRom,
                ruta_linux_firmware: "mediatek/WIFI_MT7961_patch_mcu_1_2_hdr.bin",
                nombre_esp: "MT7961P.BIN",
                tamano_min: 32 * 1024,
                tamano_max: 512 * 1024,
                sha256_fijado: SIN_FIJAR,
            },
            ArchivoFirmware {
                papel: Papel::CodigoRam,
                ruta_linux_firmware: "mediatek/WIFI_RAM_CODE_MT7961_1.bin",
                nombre_esp: "MT7961R.BIN",
                tamano_min: 256 * 1024,
                tamano_max: 2 * 1024 * 1024,
                sha256_fijado: SIN_FIJAR,
            },
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorFirmware {
    /// El archivo no esta en la ESP (carga bajo demanda: el
    /// usuario o el empaquetador deben ponerlo ahi).
    Ausente,
    /// Tamano fuera del rango plausible para su papel.
    TamanoSospechoso,
    /// Manifiesto sin huella fijada: en produccion no se carga
    /// firmware sin huella, aunque el tamano parezca bueno.
    HuellaSinFijar,
    /// La huella calculada no coincide con la fijada.
    HuellaNoCoincide,
}

/// Puerta de verificacion previa a tocar el chip. `datos` es
/// el contenido leido de la ESP; `exigir_huella` es verdadero
/// en produccion y solo puede apagarse en banco de pruebas
/// declarado, nunca en silencio.
pub fn verificar(
    archivo: &ArchivoFirmware,
    datos: Option<&[u8]>,
    exigir_huella: bool,
) -> Result<(), ErrorFirmware> {
    let datos = datos.ok_or(ErrorFirmware::Ausente)?;
    let n = datos.len() as u64;
    if n < archivo.tamano_min as u64 || n > archivo.tamano_max as u64 {
        return Err(ErrorFirmware::TamanoSospechoso);
    }
    if archivo.sha256_fijado == SIN_FIJAR {
        if exigir_huella {
            return Err(ErrorFirmware::HuellaSinFijar);
        }
        return Ok(());
    }
    if sha256(datos) != archivo.sha256_fijado {
        return Err(ErrorFirmware::HuellaNoCoincide);
    }
    Ok(())
}

/// Plan de troceo para descargar un archivo al MCU: el
/// protocolo connac2 mueve el firmware en bloques con
/// cabecera de comando MCU; el transporte (WFDMA en PCIe,
/// bulk en USB) consume este plan bloque a bloque y espera el
/// acuse de cada uno antes de seguir. Aqui solo vive la
/// aritmetica: cuantos bloques y de que tamano, sin inventar
/// cabeceras de registro que no se pueden probar sin hardware.
pub fn bloques_descarga(total: u32, tamano_bloque: u32) -> u32 {
    if tamano_bloque == 0 {
        return 0;
    }
    total.div_ceil(tamano_bloque)
}

/// Tamano del bloque `indice` (el ultimo puede ser corto).
pub fn tamano_bloque(total: u32, tamano_bloque: u32, indice: u32) -> u32 {
    if tamano_bloque == 0 {
        return 0;
    }
    let inicio = indice.saturating_mul(tamano_bloque);
    if inicio >= total {
        return 0;
    }
    core::cmp::min(tamano_bloque, total - inicio)
}
