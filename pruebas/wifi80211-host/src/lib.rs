//! Incluye el modulo real del kernel tal cual, para que las
//! pruebas de host prueben el codigo que va en el binario y no
//! una copia que se desincroniza.
#[path = "../../../kernel-rust/src/wifi80211.rs"]
pub mod wifi80211;

#[path = "../../../kernel-rust/src/wifi_red.rs"]
pub mod wifi_red;

#[cfg(test)]
mod pruebas_red {
    #[test]
    fn dhcp_dora_sobre_80211_simulado() {
        let r = crate::wifi_red::autoprueba_red();
        assert!(r.ok(), "pasadas {}/{} mascara {:#x}", r.pasadas, r.total, r.mascara_fallos);
        assert_eq!(r.ip, [192, 168, 50, 15]);
    }
}
