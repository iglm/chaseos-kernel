//! Arnes de host: incluye el mismo archivo que el kernel
//! declarara como `mod iwlwifi;`, sin copiarlo. Si la logica
//! pasa aqui, es la misma logica que entrara al kernel; lo que
//! aqui NO se prueba es el hardware, y asi se declara.

#![allow(dead_code)]

include!("../../kernel-rust/src/iwlwifi.rs");
