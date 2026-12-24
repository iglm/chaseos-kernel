//! Harness host: incluye el mismo ath9k.rs que compila el
//! kernel (no_std, cero crates) para probarlo con MMIO
//! simulado. QEMU no emula ath9k; esta es la evidencia de
//! registros y maquina de estados de la etapa escuela.

#[path = "../../../kernel-rust/src/ath9k.rs"]
pub mod ath9k;
