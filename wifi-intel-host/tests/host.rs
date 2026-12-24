use wifi_intel_host::*;

const NET: u16 = PCI_CLASS_NETWORK_OTHER;

#[test]
fn ax200_is_first_target_without_pnvm() {
    let d = classify(INTEL_VENDOR, 0x2723, NET).expect("AX200 conocida");
    assert_eq!(d.family, Family::Ax200);
    assert_eq!(d.verdict, Verdict::FirstTarget);
    assert!(!d.cnvi);
    assert_eq!(d.pnvm_name, None);
    assert_eq!(firmware_api_version(&d, "iwlwifi-cc-a0-77.ucode"), Some(77));
}

#[test]
fn ax210_needs_exact_pnvm() {
    let d = classify(INTEL_VENDOR, 0x2725, NET).expect("AX210 conocida");
    assert_eq!(d.verdict, Verdict::SecondTarget);
    assert!(pnvm_name_ok(&d, "iwlwifi-ty-a0-gf-a0.pnvm"));
    assert!(!pnvm_name_ok(&d, "iwlwifi-so-a0-gf-a0.pnvm"));
    assert_eq!(
        firmware_api_version(&d, "iwlwifi-ty-a0-gf-a0-86.ucode"),
        Some(86)
    );
}

#[test]
fn families_7000_8000_9000_are_candidates() {
    for (device, family) in [
        (0x08b1, Family::Mvm7000),
        (0x095a, Family::Mvm7000),
        (0x24fd, Family::Mvm8000),
        (0x2526, Family::Mvm9000),
    ] {
        let d = classify(INTEL_VENDOR, device, NET).expect("familia conocida");
        assert_eq!(d.family, family);
        assert_eq!(d.verdict, Verdict::Candidate);
    }
    // 7265D pide otro archivo que 7265: ambos nombres validan.
    let d = classify(INTEL_VENDOR, 0x095a, NET).unwrap();
    assert_eq!(firmware_api_version(&d, "iwlwifi-7265-17.ucode"), Some(17));
    assert_eq!(firmware_api_version(&d, "iwlwifi-7265D-29.ucode"), Some(29));
}

#[test]
fn cnvi_and_wifi7_are_detect_only() {
    for device in [0x02f0, 0x51f0, 0x7af0, 0x272b, 0xa840] {
        let d = classify(INTEL_VENDOR, device, NET).expect("conocida");
        assert_eq!(d.verdict, Verdict::DetectOnly, "device {device:#06x}");
    }
    assert!(classify(INTEL_VENDOR, 0x51f0, NET).unwrap().cnvi);
    assert!(!classify(INTEL_VENDOR, 0x272b, NET).unwrap().cnvi);
}

#[test]
fn legacy_dvm_is_rejected_not_supported() {
    let d = classify(INTEL_VENDOR, 0x0082, NET).expect("6205 conocida");
    assert_eq!(d.family, Family::LegacyDvm);
    assert_eq!(d.verdict, Verdict::Reject);
}

#[test]
fn non_wifi_and_unknown_devices_do_not_classify() {
    // Ethernet Intel (clase 0x0200) no es WiFi aunque sea Intel.
    assert_eq!(classify(INTEL_VENDOR, 0x2723, 0x0200), None);
    // Otro vendedor con el mismo numero de dispositivo, tampoco.
    assert_eq!(classify(0x14e4, 0x2723, NET), None);
    // Intel de red desconocido: no se inventa familia.
    assert_eq!(classify(INTEL_VENDOR, 0xffff, NET), None);
}

#[test]
fn firmware_names_reject_paths_and_wrong_family() {
    let ax200 = classify(INTEL_VENDOR, 0x2723, NET).unwrap();
    assert_eq!(firmware_api_version(&ax200, "../iwlwifi-cc-a0-77.ucode"), None);
    assert_eq!(firmware_api_version(&ax200, "iwlwifi-ty-a0-gf-a0-77.ucode"), None);
    assert_eq!(firmware_api_version(&ax200, "iwlwifi-cc-a0-.ucode"), None);
    assert_eq!(firmware_api_version(&ax200, "iwlwifi-cc-a0-77.bin"), None);
    assert_eq!(firmware_api_version(&ax200, "iwlwifi-cc-a0-7a.ucode"), None);
    // Una familia sin pnvm no acepta ningun pnvm.
    assert!(!pnvm_name_ok(&ax200, "iwlwifi-cc-a0.pnvm"));
}

#[test]
fn bar0_decode_mmio_io_and_zero() {
    assert_eq!(
        decode_bar0(0xf7c0_0004, 0),
        Some((0xf7c0_0000, BarKind::Mem64))
    );
    assert_eq!(decode_bar0(0x0000_0001, 0), None);
    assert_eq!(decode_bar0(0xe000_0001, 0), Some((0xe000_0000, BarKind::Io)));
    assert_eq!(decode_bar0(0, 0), None);
    assert_eq!(decode_bar0(0x0000_0004, 0), None);
}

fn fake_ucode() -> Vec<u8> {
    // Archivo sintetico: encabezado valido + dos TLVs, uno con
    // longitud no multiplo de 4 para probar el relleno. No es
    // firmware de Intel ni pretende serlo.
    let mut v = vec![0u8; UCODE_HEADER_LEN];
    v[4..8].copy_from_slice(&UCODE_TLV_MAGIC.to_le_bytes());
    v[72..76].copy_from_slice(&0x004d_0001u32.to_le_bytes());
    v[76..80].copy_from_slice(&12345u32.to_le_bytes());
    // TLV tipo 19, alternativa 0, 5 bytes de datos + 3 de relleno.
    v.extend_from_slice(&19u16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&5u32.to_le_bytes());
    v.extend_from_slice(&[1, 2, 3, 4, 5, 0, 0, 0]);
    // TLV tipo 20, alternativa 1, 4 bytes.
    v.extend_from_slice(&20u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&4u32.to_le_bytes());
    v.extend_from_slice(&[9, 9, 9, 9]);
    v
}

#[test]
fn ucode_header_and_tlv_walk() {
    let bytes = fake_ucode();
    let header = parse_ucode_header(&bytes).expect("encabezado valido");
    assert_eq!(header.build, 12345);
    let tlvs: Vec<_> = TlvIter::new(&bytes)
        .unwrap()
        .collect::<Result<_, _>>()
        .expect("TLVs validos");
    assert_eq!(tlvs.len(), 2);
    assert_eq!(tlvs[0].kind, 19);
    assert_eq!(tlvs[0].data, &[1, 2, 3, 4, 5]);
    assert_eq!(tlvs[1].kind, 20);
    assert_eq!(tlvs[1].alternative, 1);
}

#[test]
fn ucode_rejects_short_bad_magic_and_truncated_tlv() {
    assert_eq!(parse_ucode_header(&[0u8; 10]), Err(FirmwareError::TooShort));
    let mut bad = fake_ucode();
    bad[4] ^= 0xff;
    assert_eq!(parse_ucode_header(&bad), Err(FirmwareError::BadMagic));
    let mut truncated = fake_ucode();
    truncated.truncate(UCODE_HEADER_LEN + 8 + 2);
    let mut iter = TlvIter::new(&truncated).unwrap();
    assert_eq!(iter.next(), Some(Err(FirmwareError::TruncatedTlv)));
}

#[test]
fn bringup_gates_refuse_skips_and_false_wifi_claims() {
    let mut up = BringUp::new();
    assert!(!up.can_scan());
    assert!(!up.wifi_working());
    // Saltar de detectado a escaneo es exactamente la mentira que
    // esta compuerta existe para impedir.
    assert!(up.advance(Stage::Scanning).is_err());
    assert_eq!(up.stage(), Stage::Detected);
    for next in [
        Stage::BarMapped,
        Stage::FirmwareVerified,
        Stage::InitAlive,
        Stage::RuntimeAlive,
        Stage::NvmReady,
    ] {
        up.advance(next).expect("peldaño en orden");
        assert!(!up.wifi_working());
    }
    assert!(up.can_scan());
    up.advance(Stage::Scanning).unwrap();
    assert!(!up.wifi_working(), "escanear no es estar conectado");
    up.advance(Stage::Associated).unwrap();
    assert!(!up.wifi_working(), "asociar no es pasar datos");
    up.advance(Stage::DataPath).unwrap();
    assert!(up.wifi_working());
    assert!(up.advance(Stage::DataPath).is_err());
}
