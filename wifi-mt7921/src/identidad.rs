//! Identidad de la familia MT7921 en PCI y USB.
//!
//! Los pares vendedor/dispositivo son hechos publicos de
//! identificacion de hardware: los declara la tabla
//! `mt7921_pci_device_table` del driver mt76 de Linux y los
//! confirma pci.ids. No se copia codigo del driver (GPL); la
//! tabla de hechos se reescribe aqui en implementacion propia.
//!
//! Ojo con la trampa clasica de esta familia: el numero 7961
//! aparece en los dos buses con vendedores distintos. En PCI
//! es 14c3:7961 y en USB es 0e8d:7961; confundirlos lleva a
//! aplicar el transporte equivocado a la tarjeta.

use crate::{Bus, Chip};

/// Una identidad conocida: bus, vendedor, dispositivo, chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identidad {
    pub bus: Bus,
    pub vendedor: u16,
    pub dispositivo: u16,
    pub chip: Chip,
}

/// Tabla PCI de la familia (vendedor MediaTek 0x14c3, mas el
/// vendedor 0x0b48 que aparece en algunos MT7922).
pub const PCI: &[Identidad] = &[
    Identidad { bus: Bus::Pcie, vendedor: 0x14c3, dispositivo: 0x7961, chip: Chip::Mt7921 },
    Identidad { bus: Bus::Pcie, vendedor: 0x14c3, dispositivo: 0x0608, chip: Chip::Mt7921k },
    Identidad { bus: Bus::Pcie, vendedor: 0x14c3, dispositivo: 0x7922, chip: Chip::Mt7922 },
    Identidad { bus: Bus::Pcie, vendedor: 0x0b48, dispositivo: 0x7922, chip: Chip::Mt7922 },
    Identidad { bus: Bus::Pcie, vendedor: 0x14c3, dispositivo: 0x0616, chip: Chip::Mt7922 },
    Identidad { bus: Bus::Pcie, vendedor: 0x14c3, dispositivo: 0x7920, chip: Chip::Mt7920 },
];

/// Tabla USB de la familia (vendedor MediaTek 0x0e8d mas los
/// vendedores de adaptadores conocidos; la interfaz debe ser
/// clase/subclase/protocolo ff/ff/ff, como exige mt7921u).
/// La lista de adaptadores USB crece con cada fabricante, asi
/// que el kernel debe tratarla como extensible: un USB
/// desconocido con interfaz ff/ff/ff no se reclama a ciegas.
pub const USB: &[Identidad] = &[
    Identidad { bus: Bus::Usb, vendedor: 0x0e8d, dispositivo: 0x7961, chip: Chip::Mt7921 },
    Identidad { bus: Bus::Usb, vendedor: 0x0846, dispositivo: 0x9060, chip: Chip::Mt7921 },
    Identidad { bus: Bus::Usb, vendedor: 0x3574, dispositivo: 0x6211, chip: Chip::Mt7921 },
];

/// Clase PCI esperada: red (0x02), subclase otro (0x80) en
/// estas tarjetas. Se usa como cordura, no como identidad: la
/// identidad manda por vendedor/dispositivo.
pub const CLASE_PCI_RED: u16 = 0x0280;

/// Busca una identidad PCI por vendedor y dispositivo.
pub fn buscar_pci(vendedor: u16, dispositivo: u16) -> Option<Identidad> {
    PCI.iter()
        .copied()
        .find(|i| i.vendedor == vendedor && i.dispositivo == dispositivo)
}

/// Busca una identidad USB por vendedor y producto. El
/// llamador debe verificar aparte que la interfaz sea
/// ff/ff/ff antes de reclamar el dispositivo.
pub fn buscar_usb(vendedor: u16, producto: u16) -> Option<Identidad> {
    USB.iter()
        .copied()
        .find(|i| i.vendedor == vendedor && i.dispositivo == producto)
}
