//! Regresión de comportamiento: escaneo, asociación, datos,
//! reintentos y negativos contra el simulador de radio/AP.

use chaseos_wifi_pruebas::estacion::{ErrorEstacion, Estado, Estacion};
use chaseos_wifi_pruebas::marco::*;
use chaseos_wifi_pruebas::simulador::{ConfigAp, Radio, Simulador};

const STA: Mac = [0x02, 0x43, 0x48, 0x41, 0x53, 0x45];
const STA2: Mac = [0x02, 0x43, 0x48, 0x41, 0x53, 0x46];
const BSSID: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
const BSSID2: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
const PUERTA: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0xfe];

fn sim_casa() -> Simulador {
    let mut sim = Simulador::nuevo();
    sim.agregar_ap(ConfigAp::nueva("ChaseOS-Casa", BSSID, 6));
    sim
}

fn conectada() -> Estacion<Simulador> {
    let mut sta = Estacion::nueva(sim_casa(), STA);
    sta.conectar("ChaseOS-Casa", &[6]).unwrap();
    sta
}

#[test]
fn escaneo_por_canal_y_seleccion_por_rssi() {
    let mut sim = Simulador::nuevo();
    let mut lejos = ConfigAp::nueva("ChaseOS-Casa", BSSID, 1);
    lejos.rssi_dbm = -80;
    sim.agregar_ap(lejos);
    let mut cerca = ConfigAp::nueva("ChaseOS-Casa", BSSID2, 6);
    cerca.rssi_dbm = -40;
    sim.agregar_ap(cerca);
    let mut sta = Estacion::nueva(sim, STA);
    // Solo canal 1: el AP del 6 no se oye.
    let solo1 = sta.escanear(&[1], None, 60_000);
    assert_eq!(solo1.len(), 1);
    assert_eq!(solo1[0].bssid, BSSID);
    // Ambos canales: conecta al de mejor RSSI.
    let elegida = sta.conectar("ChaseOS-Casa", &[1, 6, 11]).unwrap();
    assert_eq!(elegida.bssid, BSSID2);
    assert_eq!(sta.bssid(), Some(BSSID2));
}

#[test]
fn beacons_periodicos_en_escaneo_largo() {
    let mut sta = Estacion::nueva(sim_casa(), STA);
    let halladas = sta.escanear(&[6], None, 350_000);
    assert_eq!(halladas.len(), 1);
    assert!(
        sta.radio.estadisticas().beacons >= 3,
        "beacons={}",
        sta.radio.estadisticas().beacons
    );
}

#[test]
fn datos_ida_vuelta_broadcast_y_payload_grande() {
    let mut sta = conectada();
    sta.enviar_datos(BROADCAST, 0x0806, b"arp quien tiene la puerta").unwrap();
    assert_eq!(sta.radio.cable()[0].destino, BROADCAST);
    assert!(sta.radio.inyectar_datos(&BSSID, BROADCAST, PUERTA, 0x0806, b"arp respuesta"));
    let d = sta.recibir_datos(50_000).unwrap();
    assert_eq!(d.payload, b"arp respuesta");
    // MSDU: 2304 - 8 de LLC/SNAP es el máximo; uno más se rechaza.
    assert!(sta.enviar_datos(PUERTA, 0x0800, &vec![7u8; MSDU_MAX - 8]).is_ok());
    assert!(matches!(
        sta.enviar_datos(PUERTA, 0x0800, &vec![7u8; MSDU_MAX - 7]),
        Err(ErrorEstacion::PayloadDemasiadoGrande { .. })
    ));
}

#[test]
fn duplicado_por_reintento_no_llega_dos_veces_al_cable() {
    let mut sta = conectada();
    let mut marco = Marco {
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
        secuencia: 100,
        fragmento: 0,
        cuerpo: llc_snap(0x0800, b"una sola vez"),
    };
    sta.radio.transmitir(6, &marco.codificar_en_aire());
    marco.reintento = true; // el ACK se perdió y la estación repite
    sta.radio.transmitir(6, &marco.codificar_en_aire());
    assert_eq!(sta.radio.cable().len(), 1);
    assert_eq!(sta.radio.estadisticas().duplicados_suprimidos, 1);
    assert_eq!(sta.radio.estadisticas().acks_ap, 2, "el duplicado también se confirma");
}

#[test]
fn datos_sin_asociar_reciben_deauth_motivo_7() {
    let mut sim = sim_casa();
    let marco = Marco {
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
        secuencia: 1,
        fragmento: 0,
        cuerpo: llc_snap(0x0800, b"sin asociar"),
    };
    sim.transmitir(6, &marco.codificar_en_aire());
    assert!(sim.cable().is_empty());
    // Saltar beacons hasta el deauth dirigido a la estación.
    let mut motivo = None;
    for _ in 0..10 {
        let Some(r) = sim.recibir(6, 200_000) else { break };
        let m = Marco::decodificar_en_aire(&r.en_aire).unwrap();
        if m.subtipo == SUB_DESAUTENTICACION && m.addr1 == STA {
            motivo = Some(leer_motivo(&m.cuerpo));
            break;
        }
    }
    assert_eq!(motivo, Some(7));
}

#[test]
fn asociacion_sin_autenticar_recibe_deauth_motivo_6() {
    let mut sim = sim_casa();
    let mut ies = ie_ssid("ChaseOS-Casa").unwrap();
    ies.extend(ie_tasas());
    let asoc = Marco::gestion(SUB_ASOC_REQ, BSSID, STA, BSSID, cuerpo_asoc_req(1, 10, &ies));
    sim.transmitir(6, &asoc.codificar_en_aire());
    let mut motivo = None;
    for _ in 0..10 {
        let Some(r) = sim.recibir(6, 200_000) else { break };
        let m = Marco::decodificar_en_aire(&r.en_aire).unwrap();
        if m.subtipo == SUB_DESAUTENTICACION && m.addr1 == STA {
            motivo = Some(leer_motivo(&m.cuerpo));
            break;
        }
    }
    assert_eq!(motivo, Some(6));
}

#[test]
fn algoritmo_de_autenticacion_no_soportado_estado_13() {
    let mut sim = sim_casa();
    let auth = Marco::gestion(
        SUB_AUTENTICACION,
        BSSID,
        STA,
        BSSID,
        cuerpo_autenticacion(1, 1, 0), // clave compartida: no soportado
    );
    sim.transmitir(6, &auth.codificar_en_aire());
    let mut estado = None;
    for _ in 0..10 {
        let Some(r) = sim.recibir(6, 200_000) else { break };
        let m = Marco::decodificar_en_aire(&r.en_aire).unwrap();
        if m.subtipo == SUB_AUTENTICACION && m.addr1 == STA {
            estado = Some(leer_autenticacion(&m.cuerpo).unwrap().2);
            break;
        }
    }
    assert_eq!(estado, Some(13));
}

#[test]
fn capacidad_llena_estado_17() {
    let mut sim = Simulador::nuevo();
    let mut cfg = ConfigAp::nueva("ChaseOS-Casa", BSSID, 6);
    cfg.capacidad_max = 1;
    sim.agregar_ap(cfg);
    let mut sta = Estacion::nueva(sim, STA);
    sta.conectar("ChaseOS-Casa", &[6]).unwrap();
    // Segunda estación en crudo sobre el mismo medio.
    let auth = Marco::gestion(SUB_AUTENTICACION, BSSID, STA2, BSSID, cuerpo_autenticacion(0, 1, 0));
    sta.radio.transmitir(6, &auth.codificar_en_aire());
    let mut ies = ie_ssid("ChaseOS-Casa").unwrap();
    ies.extend(ie_tasas());
    let asoc = Marco::gestion(SUB_ASOC_REQ, BSSID, STA2, BSSID, cuerpo_asoc_req(1, 10, &ies));
    sta.radio.transmitir(6, &asoc.codificar_en_aire());
    let mut estado = None;
    for _ in 0..20 {
        let Some(r) = sta.radio.recibir(6, 200_000) else { break };
        let m = Marco::decodificar_en_aire(&r.en_aire).unwrap();
        if m.subtipo == SUB_ASOC_RESP && m.addr1 == STA2 {
            estado = Some(leer_asoc_resp(&m.cuerpo).unwrap().0);
            break;
        }
    }
    assert_eq!(estado, Some(17));
}

#[test]
fn perdida_total_timeout_y_estado_limpio() {
    let mut sim = sim_casa();
    sim.fijar_perdida_permille(1000);
    let mut sta = Estacion::nueva(sim, STA);
    // El escaneo oye beacons (no sujetos a pérdida), pero auth nunca vuelve.
    let r = sta.conectar("ChaseOS-Casa", &[6]);
    assert!(matches!(r, Err(ErrorEstacion::Timeout { .. })), "{r:?}");
    assert_eq!(sta.estado(), Estado::Desconectada);
    assert!(sta.radio.estadisticas().descartadas_perdida >= 3);
}

#[test]
fn trama_corrupta_y_de_otro_bss_se_descartan_sin_romper() {
    let mut sta = conectada();
    let mut corrupta = Marco::ack(STA).codificar_en_aire();
    let n = corrupta.len();
    corrupta[n - 1] ^= 0xff;
    sta.radio.inyectar_crudo(6, -60, corrupta);
    // Datos FromDS de otro BSS dirigidos a nosotros.
    let ajena = Marco {
        tipo: TIPO_DATOS,
        subtipo: 0,
        hacia_ds: false,
        desde_ds: true,
        reintento: false,
        protegido: false,
        duracion_us: 0,
        addr1: STA,
        addr2: Some(BSSID2),
        addr3: Some(PUERTA),
        secuencia: 1,
        fragmento: 0,
        cuerpo: llc_snap(0x0800, b"de otro bss"),
    };
    sta.radio.inyectar_crudo(6, -60, ajena.codificar_en_aire());
    assert!(sta.radio.inyectar_datos(&BSSID, STA, PUERTA, 0x0800, b"la buena"));
    let d = sta.recibir_datos(50_000).unwrap();
    assert_eq!(d.payload, b"la buena");
    assert!(sta.descartadas_rx >= 2);
    assert_eq!(sta.estado(), Estado::Asociada);
}

#[test]
fn desconectar_propio_cierra_la_asociacion_en_el_ap() {
    let mut sta = conectada();
    sta.desconectar(3);
    assert_eq!(sta.estado(), Estado::Desconectada);
    assert!(
        !sta.radio.inyectar_datos(&BSSID, STA, PUERTA, 0x0800, b"ya no"),
        "el AP no entrega a una estación desasociada"
    );
}

#[test]
fn canal_equivocado_no_asocia() {
    let mut sta = Estacion::nueva(sim_casa(), STA);
    // BSS inventado en canal 1 cuando el AP vive en el 6.
    let falso = chaseos_wifi_pruebas::ResultadoEscaneo {
        ssid: "ChaseOS-Casa".into(),
        bssid: BSSID,
        canal: 1,
        rssi_dbm: -50,
        requiere_clave: false,
    };
    assert!(matches!(
        sta.conectar_a(&falso),
        Err(ErrorEstacion::Timeout { .. })
    ));
    assert!(sta.radio.estadisticas().fuera_de_canal > 0);
}
