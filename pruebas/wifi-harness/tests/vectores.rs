//! Vectores dorados: bytes construidos a mano según IEEE 802.11 y
//! FCS calculado con una implementación CRC independiente (Python
//! binascii). Si el códec cambia un bit, estas pruebas lo cazan
//! aunque el simulador y la estación sigan entendiéndose entre sí.

use chaseos_wifi_pruebas::marco::*;
use chaseos_wifi_pruebas::tunel;

const STA: Mac = [0x02, 0x43, 0x48, 0x41, 0x53, 0x45];
const BSSID: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
const PUERTA: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0xfe];

fn desde_hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn crc32_valor_conocido() {
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(crc32(b""), 0);
}

#[test]
fn beacon_dorado() {
    let esperado = desde_hex("80000000ffffffffffff0200000000010200000000011000000000000000000064000100000c43686173654f532d43617361010882848b960c121824030106");
    let mut ies = ie_ssid("ChaseOS-Casa").unwrap();
    ies.extend(ie_tasas());
    ies.extend(ie_canal(6));
    let mut m = Marco::gestion(SUB_BEACON, BROADCAST, BSSID, BSSID, cuerpo_beacon(100, 0x0001, &ies));
    m.secuencia = 1;
    assert_eq!(m.codificar(), esperado);
    let leido = Marco::decodificar(&esperado).unwrap();
    assert_eq!(leido.subtipo, SUB_BEACON);
    assert_eq!(leido.addr2, Some(BSSID));
    let ies = ies_de_beacon(&leido.cuerpo).unwrap();
    assert_eq!(buscar_ie(&ies, IE_SSID), Some(b"ChaseOS-Casa".as_slice()));
    assert_eq!(buscar_ie(&ies, IE_CANAL_DS), Some([6u8].as_slice()));
}

#[test]
fn beacon_con_fcs_dorado_y_corrupcion_rechazada() {
    let en_aire = desde_hex("80000000ffffffffffff0200000000010200000000011000000000000000000064000100000c43686173654f532d43617361010882848b960c121824030106cc70867d");
    let m = Marco::decodificar_en_aire(&en_aire).unwrap();
    assert_eq!(m.subtipo, SUB_BEACON);
    assert_eq!(m.codificar_en_aire(), en_aire);
    let mut corrupta = en_aire.clone();
    corrupta[30] ^= 0x01;
    assert!(matches!(
        Marco::decodificar_en_aire(&corrupta),
        Err(ErrorMarco::FcsInvalido { .. })
    ));
}

#[test]
fn probe_auth_asoc_dorados() {
    let mut ies = ie_ssid("").unwrap();
    ies.extend(ie_tasas());
    let mut probe = Marco::gestion(SUB_PROBE_REQ, BROADCAST, STA, BROADCAST, ies);
    probe.secuencia = 2;
    assert_eq!(
        probe.codificar(),
        desde_hex("40000000ffffffffffff024348415345ffffffffffff20000000010882848b960c121824")
    );

    let mut auth = Marco::gestion(
        SUB_AUTENTICACION,
        BSSID,
        STA,
        BSSID,
        cuerpo_autenticacion(0, 1, 0),
    );
    auth.secuencia = 3;
    assert_eq!(
        auth.codificar(),
        desde_hex("b00000000200000000010243484153450200000000013000000001000000")
    );

    let mut ies = ie_ssid("ChaseOS-Casa").unwrap();
    ies.extend(ie_tasas());
    let mut asoc = Marco::gestion(SUB_ASOC_REQ, BSSID, STA, BSSID, cuerpo_asoc_req(1, 10, &ies));
    asoc.secuencia = 4;
    assert_eq!(
        asoc.codificar(),
        desde_hex("00000000020000000001024348415345020000000001400001000a00000c43686173654f532d43617361010882848b960c121824")
    );
}

#[test]
fn datos_tods_y_ack_dorados() {
    let mut datos = Marco {
        tipo: TIPO_DATOS,
        subtipo: 0,
        hacia_ds: true,
        desde_ds: false,
        reintento: false,
        protegido: false,
        duracion_us: 0,
        addr1: BSSID,
        addr2: Some(STA),
        addr3: Some(PUERTA),
        secuencia: 5,
        fragmento: 0,
        cuerpo: llc_snap(0x0800, b"hola"),
    };
    datos.secuencia = 5;
    assert_eq!(
        datos.codificar(),
        desde_hex("080100000200000000010243484153450200000000fe5000aaaa030000000800686f6c61")
    );
    assert_eq!(
        datos.codificar_en_aire(),
        desde_hex("080100000200000000010243484153450200000000fe5000aaaa030000000800686f6c616371ded1")
    );
    let leido = Marco::decodificar(&datos.codificar()).unwrap();
    assert!(leido.hacia_ds && !leido.desde_ds);
    assert_eq!(leer_llc_snap(&leido.cuerpo), Some((0x0800, b"hola".as_slice())));

    let ack = Marco::ack(STA);
    assert_eq!(ack.codificar(), desde_hex("d4000000024348415345"));
    let ack_leido = Marco::decodificar(&ack.codificar()).unwrap();
    assert_eq!(ack_leido.addr1, STA);
    assert_eq!(ack_leido.addr2, None);
}

#[test]
fn negativos_de_codec() {
    // Truncadas
    assert!(matches!(Marco::decodificar(&[0x80, 0x00]), Err(ErrorMarco::Truncado { .. })));
    assert!(matches!(
        Marco::decodificar_en_aire(&[0x80; 10]),
        Err(ErrorMarco::Truncado { .. })
    ));
    // IE con longitud que desborda
    assert!(matches!(analizar_ies(&[0, 10, b'a']), Err(ErrorMarco::IeTruncado { id: 0 })));
    assert!(matches!(analizar_ies(&[0]), Err(ErrorMarco::IeTruncado { id: 0 })));
    // SSID de 33 bytes
    assert!(matches!(
        ie_ssid(&"x".repeat(33)),
        Err(ErrorMarco::SsidDemasiadoLargo { len: 33 })
    ));
    assert!(ie_ssid(&"x".repeat(32)).is_ok());
    // Cuerpo de beacon corto
    assert!(ies_de_beacon(&[0u8; 5]).is_err());
    // LLC/SNAP que no es LLC/SNAP
    assert_eq!(leer_llc_snap(&[0u8; 8]), None);
}

#[test]
fn tunel_ida_y_vuelta_y_negativos() {
    let trama = tunel::TramaTunel {
        canal: 6,
        rssi_dbm: -45,
        en_aire: Marco::ack(STA).codificar_en_aire(),
    };
    let bytes = tunel::codificar(&trama);
    assert_eq!(&bytes[0..4], b"CHW1");
    assert_eq!(tunel::decodificar(&bytes).unwrap(), trama);

    assert_eq!(tunel::decodificar(&bytes[..5]), Err(tunel::ErrorTunel::Truncado));
    let mut mala_magia = bytes.clone();
    mala_magia[0] = b'X';
    assert_eq!(tunel::decodificar(&mala_magia), Err(tunel::ErrorTunel::MagiaInvalida));
    let mut cortada = bytes.clone();
    cortada.pop();
    assert!(matches!(
        tunel::decodificar(&cortada),
        Err(tunel::ErrorTunel::LongitudNoCoincide { .. })
    ));
}
