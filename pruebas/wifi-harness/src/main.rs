//! Suite de regresión ejecutable del arnés WiFi: corre los escenarios
//! completos contra el simulador e imprime marcadores estables
//! `CHASEOS_WIFI_*_OK`, en el mismo estilo que los marcadores de
//! `scripts/probar-qemu.sh`. Sale con código 1 si algo no verifica;
//! ningún marcador se imprime sin la comprobación detrás.

use chaseos_wifi_pruebas::estacion::{ErrorEstacion, Estado, Estacion};
use chaseos_wifi_pruebas::marco::*;
use chaseos_wifi_pruebas::simulador::{ConfigAp, Simulador};

const STA: Mac = [0x02, 0x43, 0x48, 0x41, 0x53, 0x45]; // localmente administrada
const BSSID_CASA: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
const BSSID_VECINO: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
const PUERTA: Mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0xfe];

fn escenario_base() -> Simulador {
    let mut sim = Simulador::nuevo();
    let mut casa = ConfigAp::nueva("ChaseOS-Casa", BSSID_CASA, 6);
    casa.rssi_dbm = -45;
    sim.agregar_ap(casa);
    let mut vecino = ConfigAp::nueva("Vecino", BSSID_VECINO, 1);
    vecino.rssi_dbm = -78;
    sim.agregar_ap(vecino);
    sim
}

fn main() {
    let mut fallos = 0;
    let mut comprobar = |nombre: &str, ok: bool, marcador: &str| {
        if ok {
            println!("{marcador} ({nombre})");
        } else {
            println!("FALLO {nombre}: no se imprime {marcador}");
            fallos += 1;
        }
    };

    // 1) Escaneo: dos redes, canales y RSSI correctos, orden por señal.
    let mut sta = Estacion::nueva(escenario_base(), STA);
    let halladas = sta.escanear(&[1, 6, 11], None, 60_000);
    comprobar(
        "escaneo encuentra ChaseOS-Casa canal 6 y Vecino canal 1",
        halladas.len() == 2
            && halladas[0].ssid == "ChaseOS-Casa"
            && halladas[0].canal == 6
            && halladas[0].rssi_dbm == -45
            && halladas[1].ssid == "Vecino",
        "CHASEOS_WIFI_ESCANEO_OK",
    );

    // 2) Asociación completa con AID, y datos en ambos sentidos.
    let mut sta = Estacion::nueva(escenario_base(), STA);
    let conexion = sta.conectar("ChaseOS-Casa", &[1, 6, 11]);
    comprobar(
        "autenticacion abierta + asociacion con AID 1",
        conexion.is_ok() && sta.estado() == Estado::Asociada && sta.aid() == 1,
        "CHASEOS_WIFI_ASOCIACION_OK",
    );
    let envio = sta.enviar_datos(PUERTA, 0x0800, b"hola desde la estacion ChaseOS");
    let en_cable = sta.radio.cable().len() == 1
        && sta.radio.cable()[0].payload == b"hola desde la estacion ChaseOS"
        && sta.radio.cable()[0].destino == PUERTA;
    let inyectado = sta
        .radio
        .inyectar_datos(&BSSID_CASA, STA, PUERTA, 0x0806, b"respuesta de la puerta");
    let recibido = sta.recibir_datos(50_000);
    comprobar(
        "datos ToDS con ACK al cable y FromDS de vuelta",
        envio.is_ok()
            && en_cable
            && inyectado
            && matches!(&recibido, Ok(d) if d.payload == b"respuesta de la puerta" && d.origen == PUERTA),
        "CHASEOS_WIFI_DATOS_OK",
    );

    // 3) Reintento: se pierde la primera respuesta de asociación.
    let mut sim = escenario_base();
    sim.descartar_proxima_respuesta(SUB_ASOC_RESP);
    let mut sta = Estacion::nueva(sim, STA);
    let conexion = sta.conectar("ChaseOS-Casa", &[6]);
    comprobar(
        "reintento tras perder la respuesta de asociacion",
        conexion.is_ok()
            && sta.estado() == Estado::Asociada
            && sta.radio.estadisticas().descartadas_forzadas == 1,
        "CHASEOS_WIFI_REINTENTO_OK",
    );

    // 4) Negativos: sin asociar no hay datos; red inexistente; WPA2 sin clave.
    let mut sta = Estacion::nueva(escenario_base(), STA);
    let sin_asociar = sta.enviar_datos(PUERTA, 0x0800, b"no debe salir");
    let inexistente = sta.conectar("NoExiste", &[1, 6, 11]);
    let mut sim = Simulador::nuevo();
    let mut segura = ConfigAp::nueva("Segura", BSSID_CASA, 6);
    segura.wpa2 = true;
    sim.agregar_ap(segura);
    let mut sta2 = Estacion::nueva(sim, STA);
    let wpa2 = sta2.conectar("Segura", &[6]);
    comprobar(
        "negativos: datos sin asociar, SSID inexistente, WPA2 sin clave",
        matches!(sin_asociar, Err(ErrorEstacion::NoAsociada))
            && matches!(inexistente, Err(ErrorEstacion::NoEncontrada { .. }))
            && matches!(wpa2, Err(ErrorEstacion::RequiereClave { .. }))
            && sta2.estado() == Estado::Desconectada,
        "CHASEOS_WIFI_NEGATIVOS_OK",
    );

    // 5) AP oculto: no se nombra en escaneo abierto, sí con SSID dirigido.
    let mut sim = Simulador::nuevo();
    let mut oculto = ConfigAp::nueva("Oculta", BSSID_CASA, 11);
    oculto.oculto = true;
    sim.agregar_ap(oculto);
    let mut sta = Estacion::nueva(sim, STA);
    let abierto = sta.escanear(&[11], None, 120_000);
    let dirigido = sta.escanear(&[11], Some("Oculta"), 60_000);
    comprobar(
        "SSID oculto solo aparece con probe dirigido",
        abierto.iter().all(|h| h.ssid.is_empty())
            && dirigido.iter().any(|h| h.ssid == "Oculta"),
        "CHASEOS_WIFI_OCULTO_OK",
    );

    // 6) Deauth del AP: la estación se entera y deja de enviar.
    let mut sta = Estacion::nueva(escenario_base(), STA);
    let _ = sta.conectar("ChaseOS-Casa", &[6]);
    sta.radio.desautenticar(&BSSID_CASA, STA, 7);
    let tras_deauth = sta.recibir_datos(50_000);
    comprobar(
        "deauth del AP desconecta y bloquea datos",
        matches!(tras_deauth, Err(ErrorEstacion::Desautenticada { motivo: 7 }))
            && sta.estado() == Estado::Desconectada
            && matches!(sta.enviar_datos(PUERTA, 0x0800, b"x"), Err(ErrorEstacion::NoAsociada)),
        "CHASEOS_WIFI_DEAUTH_OK",
    );

    // 7) Timeout limpio: AP apagado a mitad de camino y reintento al volver.
    let mut sta = Estacion::nueva(escenario_base(), STA);
    let halladas = sta.escanear(&[6], Some("ChaseOS-Casa"), 60_000);
    sta.radio.apagar_ap(&BSSID_CASA);
    let timeout = sta.conectar_a(&halladas[0]);
    sta.radio.encender_ap(&BSSID_CASA);
    let reintento = sta.conectar_a(&halladas[0]);
    comprobar(
        "timeout con AP apagado deja estado limpio y al volver conecta",
        matches!(timeout, Err(ErrorEstacion::Timeout { .. }))
            && reintento.is_ok()
            && sta.estado() == Estado::Asociada,
        "CHASEOS_WIFI_TIMEOUT_OK",
    );

    if fallos > 0 {
        println!("CHASEOS_WIFI_PRUEBAS_FALLO fallos={fallos}");
        std::process::exit(1);
    }
    println!("CHASEOS_WIFI_PRUEBAS_OK");
}
