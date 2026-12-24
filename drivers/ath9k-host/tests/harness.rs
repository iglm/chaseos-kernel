use ath9k_host::ath9k::*;
use std::collections::HashMap;

/// MMIO simulado: guarda registros y el orden de escrituras.
struct MmioSimulado {
    regs: HashMap<u32, u32>,
    escrituras: Vec<(u32, u32)>,
}

impl MmioSimulado {
    fn nuevo() -> Self {
        MmioSimulado { regs: HashMap::new(), escrituras: Vec::new() }
    }
    fn tarjeta_sana() -> Self {
        let mut m = Self::nuevo();
        m.regs.insert(reg::AR_SREV, 0x0000_00a1);
        m.regs.insert(reg::AR_EEPROM, 0);
        m.regs.insert(reg::AR_STA_ID0, 0x001a_2b3c);
        m.regs.insert(reg::AR_STA_ID1, 0x0000_4d5e);
        m
    }
}

impl Mmio for MmioSimulado {
    fn leer32(&mut self, offset: u32) -> u32 {
        *self.regs.get(&offset).unwrap_or(&0)
    }
    fn escribir32(&mut self, offset: u32, valor: u32) {
        self.regs.insert(offset, valor);
        self.escrituras.push((offset, valor));
    }
}

#[test]
fn deteccion_pci_solo_atheros_conocidos() {
    assert_eq!(clasificar(0x168c, 0x002a).unwrap().nombre, "AR9280 PCIe");
    assert!(clasificar(0x168c, 0x002b).unwrap().banda_5ghz == false);
    assert!(clasificar(0x8086, 0x002a).is_none());
    assert!(clasificar(0x168c, 0xffff).is_none());
    assert_eq!(CHIPS.len(), 13);
}

#[test]
fn bar0_memoria_si_io_no() {
    assert_eq!(base_mmio_desde_bar0(0xf7c0_0000), Some(0xf7c0_0000));
    assert_eq!(base_mmio_desde_bar0(0xf7c0_0001), None); // E/S
    assert_eq!(base_mmio_desde_bar0(0), None);
}

#[test]
fn dma_rechaza_alta_desalineada_y_larga() {
    assert_eq!(validar_dma(0x0010_0000, 16, 2048), Ok(0x0010_0000));
    assert_eq!(validar_dma(0x1_0000_0000, 16, 16), Err(ErrorDma::DireccionAlta));
    assert_eq!(validar_dma(0x0010_0004, 16, 16), Err(ErrorDma::Desalineada));
    assert_eq!(validar_dma(0x0010_0000, 16, 0), Err(ErrorDma::LongitudInvalida));
    assert_eq!(validar_dma(0x0010_0000, 16, 0x1000), Err(ErrorDma::LongitudInvalida));
}

#[test]
fn anillo_enlaza_circulo_y_respeta_lleno_vacio() {
    let mut anillo: Anillo<4> = Anillo::nuevo();
    let primera = anillo.enlazar(0x0020_0000).unwrap();
    assert_eq!(primera, 0x0020_0000);
    let paso = core::mem::size_of::<Descriptor>() as u32;
    for i in 0..4 {
        let esperado = 0x0020_0000 + ((i + 1) % 4) as u32 * paso;
        assert_eq!(anillo.descriptores[i].link, esperado);
    }
    assert!(anillo.vacio());
    for i in 0..4 {
        assert!(anillo.producir(0x0030_0000 + i * 0x800, 2048));
    }
    assert!(anillo.lleno());
    assert!(!anillo.producir(0x0030_9000, 2048)); // lleno: no pisa
    let d = anillo.consumir().unwrap();
    assert_eq!(d.data, 0x0030_0000);
    assert_eq!(d.longitud(), 2048);
    assert_eq!(anillo.ocupados(), 3);
    // La vuelta completa reutiliza el hueco liberado.
    assert!(anillo.producir(0x0030_9000, 512));
    let mut datos = Vec::new();
    while let Some(d) = anillo.consumir() {
        datos.push(d.data);
    }
    assert_eq!(datos, vec![0x0030_0800, 0x0030_1000, 0x0030_1800, 0x0030_9000]);
    assert!(anillo.vacio());
    assert!(anillo.consumir().is_none());
}

#[test]
fn maquina_de_estados_camino_feliz_y_rechazos() {
    let mut e = Estado::SinTarjeta;
    for (evento, esperado) in [
        (Evento::TarjetaEncontrada, Estado::Detectada),
        (Evento::ReinicioPedido, Estado::Reiniciando),
        (Evento::ReinicioOk, Estado::Calibrando),
        (Evento::CalibracionOk, Estado::ListaEscaneo),
        (Evento::EscaneoPedido, Estado::Escaneando),
        (Evento::EscaneoTerminado, Estado::ListaEscaneo),
    ] {
        e = transicion(e, evento).unwrap();
        assert_eq!(e, esperado);
    }
    // Escanear sin calibrar y calibrar sin reiniciar: rechazado.
    assert_eq!(transicion(Estado::Detectada, Evento::EscaneoPedido), None);
    assert_eq!(transicion(Estado::Detectada, Evento::CalibracionOk), None);
    assert_eq!(transicion(Estado::SinTarjeta, Evento::EscaneoPedido), None);
    // Fallo y retirada siempre aterrizan en estado seguro.
    assert_eq!(transicion(Estado::Escaneando, Evento::Fallo), Some(Estado::Error));
    assert_eq!(transicion(Estado::Error, Evento::ReinicioPedido), Some(Estado::Reiniciando));
    assert_eq!(transicion(Estado::Escaneando, Evento::TarjetaRetirada), Some(Estado::SinTarjeta));
}

#[test]
fn calibracion_minima_sana_y_errores() {
    let chip = clasificar(0x168c, 0x002a).unwrap();
    let mut m = MmioSimulado::tarjeta_sana();
    let c = calibrar_minima(&mut m, chip).unwrap();
    assert!(c.eeprom_presente);
    assert_eq!(c.piso_ruido_dbm, -95);
    assert_eq!(c.canales_2ghz, 13);
    assert_eq!(c.canales_5ghz, 8);

    let chip24 = clasificar(0x168c, 0x002b).unwrap();
    let mut m = MmioSimulado::tarjeta_sana();
    assert_eq!(calibrar_minima(&mut m, chip24).unwrap().canales_5ghz, 0);

    let mut m = MmioSimulado::tarjeta_sana();
    m.regs.insert(reg::AR_SREV, 0xffff_ffff);
    assert_eq!(calibrar_minima(&mut m, chip), Err(ErrorCalibracion::RevisionIlegible));

    let mut m = MmioSimulado::tarjeta_sana();
    m.regs.insert(reg::AR_EEPROM, reg::AR_EEPROM_ABSENT);
    assert_eq!(calibrar_minima(&mut m, chip), Err(ErrorCalibracion::EepromAusente));

    let mut m = MmioSimulado::tarjeta_sana();
    m.regs.insert(reg::AR_EEPROM, reg::AR_EEPROM_CORRUPT);
    assert_eq!(calibrar_minima(&mut m, chip), Err(ErrorCalibracion::EepromCorrupta));
}

#[test]
fn arranque_escribe_registros_en_orden() {
    let mut m = MmioSimulado::tarjeta_sana();
    arrancar(&mut m, 0x0020_0000, 0x0021_0000);
    assert_eq!(
        m.escrituras,
        vec![
            (reg::AR_IER, 0),
            (reg::AR_Q_TXD, 0x0000_03ff),
            (reg::AR_CR, reg::AR_CR_RXD),
            (reg::AR_RXDP, 0x0020_0000),
            (reg::AR_Q0_TXDP, 0x0021_0000),
            (reg::AR_RX_FILTER, FILTRO_ESCANEO_ESCUELA),
            (reg::AR_CR, reg::AR_CR_RXE),
            (reg::AR_Q_TXE, 0x0000_0001),
        ]
    );
    assert_eq!(leer_mac(&mut m), [0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e]);
}

#[test]
fn canales_y_frecuencias() {
    assert_eq!(frecuencia_mhz(1), Some(2412));
    assert_eq!(frecuencia_mhz(6), Some(2437));
    assert_eq!(frecuencia_mhz(13), Some(2472));
    assert_eq!(frecuencia_mhz(14), Some(2484));
    assert_eq!(frecuencia_mhz(36), Some(5180));
    assert_eq!(frecuencia_mhz(161), Some(5805));
    assert_eq!(frecuencia_mhz(15), None);
    let mut plan = PlanEscaneo::nuevo(true);
    let mut vistos = vec![plan.canal_actual().unwrap()];
    while let Some(c) = plan.avanzar() {
        vistos.push(c);
    }
    assert!(plan.terminado());
    assert_eq!(vistos.len(), 21);
    assert_eq!(vistos[0], 1);
    assert_eq!(vistos[13], 36);
    assert_eq!(vistos[20], 161);
    assert_eq!(PlanEscaneo::nuevo(false).total, 13);
}

#[test]
fn probe_request_bien_formado() {
    let mut buf = [0u8; 64];
    let n = construir_probe_request([0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e], 7, &mut buf).unwrap();
    assert_eq!(n, 32);
    assert_eq!(buf[0], 0x40);
    assert_eq!(&buf[4..10], &[0xff; 6]);
    assert_eq!(&buf[10..16], &[0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e]);
    assert_eq!(&buf[16..22], &[0xff; 6]);
    assert_eq!(buf[22], 7 << 4);
    assert_eq!((buf[24], buf[25]), (0, 0)); // SSID comodin
    assert_eq!((buf[26], buf[27]), (1, 4)); // tasas
    assert!(construir_probe_request([0; 6], 0, &mut [0u8; 10]).is_none());
}

fn beacon_sintetico() -> Vec<u8> {
    let mut t = vec![0u8; 24 + 12];
    t[0] = 0x80; // gestion, beacon
    t[4..10].copy_from_slice(&[0xff; 6]);
    t[10..16].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0x01]);
    t[16..22].copy_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0x01]);
    let ssid = b"FincaWifi";
    t.push(0);
    t.push(ssid.len() as u8);
    t.extend_from_slice(ssid);
    t.push(3); // DS: canal
    t.push(1);
    t.push(6);
    t
}

#[test]
fn parser_beacon_y_rechazos() {
    let red = analizar_beacon(&beacon_sintetico()).unwrap();
    assert_eq!(red.bssid, [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0x01]);
    assert_eq!(&red.ssid[..red.ssid_len as usize], b"FincaWifi");
    assert_eq!(red.canal, 6);

    assert!(analizar_beacon(&[0u8; 10]).is_none()); // corta
    let mut datos = beacon_sintetico();
    datos[0] = 0x08; // trama de datos, no gestion
    assert!(analizar_beacon(&datos).is_none());
    let mut truncada = beacon_sintetico();
    truncada.truncate(24 + 12 + 4); // SSID anuncia mas de lo que hay
    assert!(analizar_beacon(&truncada).is_none());
}
