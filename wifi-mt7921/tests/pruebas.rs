//! Pruebas del anfitrion para la crate MT7921 (M-444 carril 3).
//! Corren con `cargo test` en la maquina de desarrollo; la
//! crate es no_std y el mismo codigo entra al kernel.

use chaseos_wifi_mt7921::escaneo::{parsear_beacon, plan, probe_request, Seguridad};
use chaseos_wifi_mt7921::firmware::{bloques_descarga, manifiesto, tamano_bloque, verificar, ErrorFirmware, Papel};
use chaseos_wifi_mt7921::identidad::{buscar_pci, buscar_usb};
use chaseos_wifi_mt7921::sha256::sha256;
use chaseos_wifi_mt7921::{Anillo, Arranque, Chip, ErrorArranque, Etapa};

fn hex(datos: &[u8]) -> String {
    datos.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sha256_vectores_oficiales() {
    assert_eq!(
        hex(&sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // 56 bytes: el borde donde el relleno exige segundo bloque.
    assert_eq!(
        hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    let millon = vec![b'a'; 1_000_000];
    assert_eq!(
        hex(&sha256(&millon)),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn identidad_pci_y_usb_no_se_confunden() {
    let pci = buscar_pci(0x14c3, 0x7961).unwrap();
    assert_eq!(pci.chip, Chip::Mt7921);
    assert_eq!(buscar_pci(0x14c3, 0x0608).unwrap().chip, Chip::Mt7921k);
    assert_eq!(buscar_pci(0x14c3, 0x7922).unwrap().chip, Chip::Mt7922);
    assert_eq!(buscar_pci(0x0b48, 0x7922).unwrap().chip, Chip::Mt7922);
    assert_eq!(buscar_pci(0x14c3, 0x7920).unwrap().chip, Chip::Mt7920);
    // 7961 en USB es otro bus y otro vendedor.
    assert!(buscar_pci(0x0e8d, 0x7961).is_none());
    assert_eq!(buscar_usb(0x0e8d, 0x7961).unwrap().chip, Chip::Mt7921);
    assert!(buscar_usb(0x14c3, 0x7961).is_none());
    assert!(buscar_pci(0x8086, 0x2723).is_none());
}

#[test]
fn manifiesto_por_chip_y_orden_de_carga() {
    let m = manifiesto(Chip::Mt7921);
    assert_eq!(m[0].papel, Papel::ParcheRom);
    assert_eq!(m[0].ruta_linux_firmware, "mediatek/WIFI_MT7961_patch_mcu_1_2_hdr.bin");
    assert_eq!(m[1].papel, Papel::CodigoRam);
    assert_eq!(m[1].ruta_linux_firmware, "mediatek/WIFI_RAM_CODE_MT7961_1.bin");
    let m22 = manifiesto(Chip::Mt7922);
    assert_eq!(m22[0].ruta_linux_firmware, "mediatek/WIFI_MT7922_patch_mcu_1_1_hdr.bin");
    assert_eq!(m22[1].ruta_linux_firmware, "mediatek/WIFI_RAM_CODE_MT7922_1.bin");
    // MT7920 comparte firmware MT7961.
    assert_eq!(manifiesto(Chip::Mt7920)[1].nombre_esp, "MT7961R.BIN");
}

#[test]
fn puerta_de_firmware_rechaza_lo_que_debe() {
    let mut archivo = manifiesto(Chip::Mt7921)[0];
    assert_eq!(verificar(&archivo, None, true), Err(ErrorFirmware::Ausente));
    let corto = vec![0u8; 100];
    assert_eq!(verificar(&archivo, Some(&corto), true), Err(ErrorFirmware::TamanoSospechoso));
    let plausible = vec![0xA5u8; 92192];
    // Sin huella fijada, produccion no carga.
    assert_eq!(verificar(&archivo, Some(&plausible), true), Err(ErrorFirmware::HuellaSinFijar));
    // Banco de pruebas declarado: pasa sin huella.
    assert_eq!(verificar(&archivo, Some(&plausible), false), Ok(()));
    // Con huella fijada correcta pasa; alterado un byte, no.
    archivo.sha256_fijado = sha256(&plausible);
    assert_eq!(verificar(&archivo, Some(&plausible), true), Ok(()));
    let mut alterado = plausible.clone();
    alterado[50000] ^= 1;
    assert_eq!(verificar(&archivo, Some(&alterado), true), Err(ErrorFirmware::HuellaNoCoincide));
}

#[test]
fn troceo_de_descarga() {
    assert_eq!(bloques_descarga(92192, 4096), 23);
    assert_eq!(tamano_bloque(92192, 4096, 22), 2080);
    assert_eq!(tamano_bloque(92192, 4096, 23), 0);
    assert_eq!(bloques_descarga(0, 4096), 0);
    assert_eq!(bloques_descarga(100, 0), 0);
}

#[test]
fn arranque_solo_avanza_con_evidencia_y_sin_saltos() {
    let mut a = Arranque::nuevo();
    assert_eq!(a.avanzar(Etapa::ParcheRomCargado, true), Err(ErrorArranque::SaltoDeEtapa));
    assert_eq!(a.avanzar(Etapa::FirmwareVerificado, false), Err(ErrorArranque::EvidenciaInsuficiente));
    assert_eq!(a.etapa(), Etapa::Detectada);
    for etapa in [
        Etapa::FirmwareVerificado,
        Etapa::ParcheRomCargado,
        Etapa::CodigoRamCargado,
        Etapa::FirmwareListo,
        Etapa::AnillosListos,
        Etapa::EscaneoPosible,
    ] {
        assert_eq!(a.avanzar(etapa, true), Ok(()));
    }
    a.reiniciar();
    assert_eq!(a.etapa(), Etapa::Detectada);
}

#[test]
fn anillo_lleno_vacio_y_vuelta() {
    assert!(Anillo::nuevo(3).is_none());
    assert!(Anillo::nuevo(0).is_none());
    let mut anillo = Anillo::nuevo(4).unwrap();
    assert!(anillo.vacio());
    assert_eq!(anillo.consumir(), None);
    assert_eq!(anillo.producir(), Some(0));
    assert_eq!(anillo.producir(), Some(1));
    assert_eq!(anillo.producir(), Some(2));
    assert!(anillo.lleno()); // un hueco libre distingue lleno
    assert_eq!(anillo.producir(), None);
    assert_eq!(anillo.consumir(), Some(0));
    assert_eq!(anillo.producir(), Some(3));
    assert_eq!(anillo.consumir(), Some(1));
    assert_eq!(anillo.consumir(), Some(2));
    assert_eq!(anillo.consumir(), Some(3));
    assert!(anillo.vacio());
    assert_eq!(anillo.libres(), 3);
}

#[test]
fn probe_request_bien_formado() {
    let mut buf = [0u8; 128];
    let n = probe_request(&mut buf, [0x02, 0x11, 0x22, 0x33, 0x44, 0x55], b"Finca", 7);
    assert_eq!(n, 24 + 2 + 5 + 2 + 8);
    assert_eq!(buf[0], 0x40);
    assert_eq!(&buf[4..10], &[0xFF; 6]);
    assert_eq!(&buf[10..16], &[0x02, 0x11, 0x22, 0x33, 0x44, 0x55]);
    assert_eq!(buf[24], 0);
    assert_eq!(buf[25], 5);
    assert_eq!(&buf[26..31], b"Finca");
    // SSID broadcast y rechazos.
    let n = probe_request(&mut buf, [0; 6], b"", 0);
    assert_eq!(n, 24 + 2 + 2 + 8);
    assert_eq!(probe_request(&mut buf, [0; 6], &[b'x'; 33], 0), 0);
    let mut chico = [0u8; 10];
    assert_eq!(probe_request(&mut chico, [0; 6], b"", 0), 0);
}

fn beacon(ssid: &[u8], canal: u8, capacidad: u16, extra: &[u8]) -> Vec<u8> {
    let mut t = vec![0u8; 36];
    t[0] = 0x80; // gestion, subtipo beacon
    t[16..22].copy_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01]);
    t[32..34].copy_from_slice(&100u16.to_le_bytes());
    t[34..36].copy_from_slice(&capacidad.to_le_bytes());
    t.push(0);
    t.push(ssid.len() as u8);
    t.extend_from_slice(ssid);
    t.extend_from_slice(&[3, 1, canal]);
    t.extend_from_slice(extra);
    t
}

#[test]
fn beacon_parseado_con_seguridad() {
    let abierta = beacon(b"RedLibre", 6, 0x0001, &[]);
    let red = parsear_beacon(&abierta).unwrap();
    assert_eq!(red.ssid_bytes(), b"RedLibre");
    assert_eq!(red.canal_ds, 6);
    assert_eq!(red.seguridad, Seguridad::Abierta);
    assert_eq!(red.intervalo_tu, 100);

    let rsn = beacon(b"Casa", 11, 0x0011, &[48, 4, 1, 0, 0, 0]);
    assert_eq!(parsear_beacon(&rsn).unwrap().seguridad, Seguridad::Rsn);

    let wpa = beacon(b"Vieja", 1, 0x0011, &[221, 6, 0x00, 0x50, 0xF2, 0x01, 1, 0]);
    assert_eq!(parsear_beacon(&wpa).unwrap().seguridad, Seguridad::Wpa);

    let privada = beacon(b"Oculta", 3, 0x0011, &[]);
    assert_eq!(parsear_beacon(&privada).unwrap().seguridad, Seguridad::PrivadaSinRsn);

    // Trama truncada o que no es beacon: se descarta.
    assert!(parsear_beacon(&abierta[..20]).is_none());
    let mut rota = beacon(b"X", 6, 0, &[48, 40, 1, 2]);
    assert!(parsear_beacon(&rota).is_none());
    rota[0] = 0x40; // probe request, no beacon
    assert!(parsear_beacon(&rota).is_none());
}

#[test]
fn plan_de_escaneo_por_chip() {
    let p21 = plan(Chip::Mt7921);
    assert!(p21.canales_6.is_empty());
    assert_eq!(p21.canales_24.len(), 11);
    let p22 = plan(Chip::Mt7922);
    assert_eq!(p22.canales_6.len(), 15);
    assert!(p22.canales_5.contains(&36));
}
