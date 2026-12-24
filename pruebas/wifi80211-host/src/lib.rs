//! Incluye el modulo real del kernel tal cual, para que las
//! pruebas de host prueben el codigo que va en el binario y no
//! una copia que se desincroniza.
#[path = "../../../kernel-rust/src/wifi80211.rs"]
pub mod wifi80211;
