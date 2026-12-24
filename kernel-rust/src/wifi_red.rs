// Integracion minima 802.11 -> Ethernet/DHCP (M-444, carril red).
//
// El carril de red original quedo bloqueado sin codigo; esta es la
// integracion minima que si encaja con lo ya probado: traduce
// tramas Ethernet II a datos 802.11 (ToDS/FromDS con LLC/SNAP) y
// de vuelta, y corre un intercambio DHCP DORA completo sobre esa
// traduccion contra un servidor simulado en memoria, pasando por
// el puente que haria un AP (802.11 -> Ethernet -> servidor ->
// Ethernet -> 802.11). Es SIMULADO: sin chipset no hay radio, ni
// escaneo, ni asociacion, ni datos reales; lo probado es que la
// pila IP/DHCP existente puede viajar sobre la traduccion el dia
// que un driver entregue tramas 802.11 de verdad. Cifrado CCMP de
// datos queda fuera de esta pieza (la pila lo prueba aparte).
use crate::wifi80211::{Cabecera, Error, FrameControl, Mac, Resultado, MAC_BROADCAST, TIPO_DATOS};

pub const ETHERTYPE_IPV4: u16 = 0x0800;
pub const ETHERTYPE_ARP: u16 = 0x0806;
const LLC_SNAP: [u8; 6] = [0xaa, 0xaa, 0x03, 0x00, 0x00, 0x00];

fn cabecera_datos(to_ds: bool, from_ds: bool, a1: Mac, a2: Mac, a3: Mac, seq: u16) -> Cabecera {
    let mut fc = FrameControl { tipo: TIPO_DATOS, subtipo: 0, ..Default::default() };
    fc.to_ds = to_ds;
    fc.from_ds = from_ds;
    Cabecera { fc, duracion: 0, addr1: a1, addr2: a2, addr3: a3, seq_ctrl: (seq & 0x0fff) << 4 }
}

/// Ethernet (de la estacion) -> datos 802.11 ToDS hacia el AP.
/// addr1=BSSID (receptor radio), addr2=estacion, addr3=destino
/// Ethernet final (puede ser broadcast, p. ej. DHCP Discover).
pub fn ethernet_a_80211(eth: &[u8], sta: Mac, bssid: Mac, seq: u16, out: &mut [u8]) -> Resultado<usize> {
    if eth.len() < 14 { return Err(Error::TramaCorta); }
    let mut dst = [0u8; 6]; dst.copy_from_slice(&eth[0..6]);
    let ethertype = u16::from_be_bytes([eth[12], eth[13]]);
    if ethertype < 0x0600 { return Err(Error::SubtipoNoSoportado); }
    let cab = cabecera_datos(true, false, bssid, sta, dst, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 8 + (eth.len() - 14) { return Err(Error::BufferPequeno); }
    out[pos..pos + 6].copy_from_slice(&LLC_SNAP);
    out[pos + 6..pos + 8].copy_from_slice(&ethertype.to_be_bytes());
    pos += 8;
    out[pos..pos + eth.len() - 14].copy_from_slice(&eth[14..]);
    Ok(pos + eth.len() - 14)
}

/// Ethernet (del lado cableado del AP) -> datos 802.11 FromDS.
/// addr1=destino Ethernet, addr2=BSSID, addr3=origen Ethernet.
pub fn ethernet_ap_a_80211(eth: &[u8], bssid: Mac, seq: u16, out: &mut [u8]) -> Resultado<usize> {
    if eth.len() < 14 { return Err(Error::TramaCorta); }
    let mut dst = [0u8; 6]; dst.copy_from_slice(&eth[0..6]);
    let mut src = [0u8; 6]; src.copy_from_slice(&eth[6..12]);
    let ethertype = u16::from_be_bytes([eth[12], eth[13]]);
    if ethertype < 0x0600 { return Err(Error::SubtipoNoSoportado); }
    let cab = cabecera_datos(false, true, dst, bssid, src, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 8 + (eth.len() - 14) { return Err(Error::BufferPequeno); }
    out[pos..pos + 6].copy_from_slice(&LLC_SNAP);
    out[pos + 6..pos + 8].copy_from_slice(&ethertype.to_be_bytes());
    pos += 8;
    out[pos..pos + eth.len() - 14].copy_from_slice(&eth[14..]);
    Ok(pos + eth.len() - 14)
}

/// Datos 802.11 -> Ethernet II. ToDS: destino=addr3, origen=addr2.
/// FromDS: destino=addr1, origen=addr3. Rechaza protegido (CCMP
/// se descifra antes, en la pila) y LLC que no sea SNAP.
pub fn wifi_a_ethernet(trama: &[u8], out: &mut [u8]) -> Resultado<usize> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_DATOS || cab.fc.protegido || cab.fc.to_ds == cab.fc.from_ds {
        return Err(Error::SubtipoNoSoportado);
    }
    if trama.len() < Cabecera::LEN + 8 { return Err(Error::TramaCorta); }
    if trama[Cabecera::LEN..Cabecera::LEN + 6] != LLC_SNAP {
        return Err(Error::SubtipoNoSoportado);
    }
    let ethertype = [trama[Cabecera::LEN + 6], trama[Cabecera::LEN + 7]];
    let (dst, src) = if cab.fc.to_ds { (cab.addr3, cab.addr2) } else { (cab.addr1, cab.addr3) };
    let payload = &trama[Cabecera::LEN + 8..];
    if out.len() < 14 + payload.len() { return Err(Error::BufferPequeno); }
    out[0..6].copy_from_slice(&dst);
    out[6..12].copy_from_slice(&src);
    out[12..14].copy_from_slice(&ethertype);
    out[14..14 + payload.len()].copy_from_slice(payload);
    Ok(14 + payload.len())
}

fn suma16(datos: &[u8]) -> u16 {
    let mut suma: u32 = 0;
    let mut i = 0;
    while i + 1 < datos.len() {
        suma += u16::from_be_bytes([datos[i], datos[i + 1]]) as u32;
        i += 2;
    }
    if i < datos.len() { suma += (datos[i] as u32) << 8; }
    while suma >> 16 != 0 { suma = (suma & 0xffff) + (suma >> 16); }
    !(suma as u16)
}

/// Trama Ethernet/IPv4/UDP/DHCP de cliente (Discover=1, Request=3).
pub fn dhcp_cliente_ethernet(mac: Mac, xid: u32, tipo: u8, pedida: Option<[u8; 4]>, out: &mut [u8]) -> Resultado<usize> {
    // BOOTP 236 + cookie 4 + opciones: 53, 55, [50], 255 (+pad)
    let mut bootp = [0u8; 300];
    bootp[0] = 1; bootp[1] = 1; bootp[2] = 6;
    bootp[4..8].copy_from_slice(&xid.to_be_bytes());
    bootp[10] = 0x80; // broadcast: aun sin IP propia
    bootp[28..34].copy_from_slice(&mac);
    bootp[236..240].copy_from_slice(&[99, 130, 83, 99]);
    let mut o = 240;
    bootp[o..o + 3].copy_from_slice(&[53, 1, tipo]); o += 3;
    if let Some(ip) = pedida {
        bootp[o] = 50; bootp[o + 1] = 4; bootp[o + 2..o + 6].copy_from_slice(&ip); o += 6;
    }
    bootp[o..o + 6].copy_from_slice(&[55, 4, 1, 3, 6, 51]); o += 6;
    bootp[o] = 255; o += 1;
    while o % 4 != 0 { o += 1; }
    let udp_len = 8 + o;
    let ip_len = 20 + udp_len;
    if out.len() < 14 + ip_len { return Err(Error::BufferPequeno); }
    out[0..6].copy_from_slice(&MAC_BROADCAST);
    out[6..12].copy_from_slice(&mac);
    out[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    let ip = &mut out[14..14 + ip_len];
    for b in ip.iter_mut() { *b = 0; }
    ip[0] = 0x45; ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
    ip[8] = 64; ip[9] = 17;
    ip[16..20].copy_from_slice(&[255, 255, 255, 255]);
    let c = suma16(&ip[..20]); ip[10..12].copy_from_slice(&c.to_be_bytes());
    let udp = &mut ip[20..];
    udp[0..2].copy_from_slice(&68u16.to_be_bytes());
    udp[2..4].copy_from_slice(&67u16.to_be_bytes());
    udp[4..6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    udp[8..8 + o].copy_from_slice(&bootp[..o]);
    // Suma UDP con pseudo-cabecera.
    let mut pseudo = [0u8; 12 + 8 + 300];
    pseudo[4..8].copy_from_slice(&[255, 255, 255, 255]);
    pseudo[9] = 17;
    pseudo[10..12].copy_from_slice(&(udp_len as u16).to_be_bytes());
    pseudo[12..12 + udp_len].copy_from_slice(&udp[..udp_len]);
    let c = suma16(&pseudo[..12 + udp_len]);
    udp[6..8].copy_from_slice(&(if c == 0 { 0xffff } else { c }).to_be_bytes());
    Ok(14 + ip_len)
}

pub struct DhcpRespuesta {
    pub tipo: u8,
    pub yiaddr: [u8; 4],
    pub mascara: [u8; 4],
    pub puerta: [u8; 4],
    pub dns: [u8; 4],
    pub arriendo_s: u32,
}

/// Valida y lee una respuesta DHCP (Offer=2, Ack=5) en Ethernet.
pub fn dhcp_parsear_respuesta(eth: &[u8], mac: Mac, xid: u32) -> Option<DhcpRespuesta> {
    if eth.len() < 14 + 20 + 8 + 240 { return None; }
    if eth[12..14] != ETHERTYPE_IPV4.to_be_bytes() { return None; }
    let ip = &eth[14..];
    if ip[0] != 0x45 || ip[9] != 17 || suma16(&ip[..20]) != 0 { return None; }
    let ip_len = u16::from_be_bytes([ip[2], ip[3]]) as usize;
    if ip_len > ip.len() || ip_len < 20 + 8 + 240 { return None; }
    let udp = &ip[20..ip_len];
    if udp[0..2] != 67u16.to_be_bytes() || udp[2..4] != 68u16.to_be_bytes() { return None; }
    let bootp = &udp[8..];
    if bootp[0] != 2 || bootp[4..8] != xid.to_be_bytes() { return None; }
    if bootp[28..34] != mac || bootp[236..240] != [99, 130, 83, 99] { return None; }
    let mut r = DhcpRespuesta { tipo: 0, yiaddr: [0; 4], mascara: [0; 4], puerta: [0; 4], dns: [0; 4], arriendo_s: 0 };
    r.yiaddr.copy_from_slice(&bootp[16..20]);
    let mut o = 240;
    while o + 1 < bootp.len() {
        match bootp[o] {
            255 => break,
            0 => o += 1,
            id => {
                let len = bootp[o + 1] as usize;
                if o + 2 + len > bootp.len() { return None; }
                let v = &bootp[o + 2..o + 2 + len];
                match (id, len) {
                    (53, 1) => r.tipo = v[0],
                    (1, 4) => r.mascara.copy_from_slice(v),
                    (3, 4) => r.puerta.copy_from_slice(v),
                    (6, 4) => r.dns.copy_from_slice(v),
                    (51, 4) => r.arriendo_s = u32::from_be_bytes([v[0], v[1], v[2], v[3]]),
                    _ => {}
                }
                o += 2 + len;
            }
        }
    }
    if r.tipo == 0 || r.yiaddr == [0; 4] { None } else { Some(r) }
}

/// Servidor DHCP SIMULADO del lado cableado del AP: recibe la
/// trama Ethernet ya traducida desde 802.11 y responde Offer/Ack
/// en Ethernet. Direccion fija de laboratorio 192.168.50.15/24.
pub fn dhcp_servidor_simulado(eth: &[u8], out: &mut [u8]) -> Resultado<usize> {
    if eth.len() < 14 + 20 + 8 + 240 || eth[12..14] != ETHERTYPE_IPV4.to_be_bytes() {
        return Err(Error::TramaCorta);
    }
    let ip = &eth[14..];
    if ip[0] != 0x45 || ip[9] != 17 || suma16(&ip[..20]) != 0 { return Err(Error::SubtipoNoSoportado); }
    let udp = &ip[20..];
    if udp[0..2] != 68u16.to_be_bytes() || udp[2..4] != 67u16.to_be_bytes() {
        return Err(Error::SubtipoNoSoportado);
    }
    let bootp = &udp[8..];
    if bootp[0] != 1 || bootp[236..240] != [99, 130, 83, 99] { return Err(Error::SubtipoNoSoportado); }
    let xid = u32::from_be_bytes([bootp[4], bootp[5], bootp[6], bootp[7]]);
    let mut mac = [0u8; 6]; mac.copy_from_slice(&bootp[28..34]);
    let mut tipo_cliente = 0u8;
    let mut o = 240;
    while o + 1 < bootp.len() && bootp[o] != 255 {
        if bootp[o] == 0 { o += 1; continue; }
        let len = bootp[o + 1] as usize;
        if o + 2 + len > bootp.len() { return Err(Error::TramaCorta); }
        if bootp[o] == 53 && len == 1 { tipo_cliente = bootp[o + 2]; }
        o += 2 + len;
    }
    let tipo_resp = match tipo_cliente { 1 => 2u8, 3 => 5u8, _ => return Err(Error::SubtipoNoSoportado) };
    let servidor_mac: Mac = [0x00, 0x13, 0x18, 0x2e, 0x50, 0x01];
    let yiaddr = [192, 168, 50, 15];
    let mut resp = [0u8; 300];
    resp[0] = 2; resp[1] = 1; resp[2] = 6;
    resp[4..8].copy_from_slice(&xid.to_be_bytes());
    resp[10] = 0x80;
    resp[16..20].copy_from_slice(&yiaddr);
    resp[20..24].copy_from_slice(&[192, 168, 50, 1]);
    resp[28..34].copy_from_slice(&mac);
    resp[236..240].copy_from_slice(&[99, 130, 83, 99]);
    let mut o = 240;
    resp[o..o + 3].copy_from_slice(&[53, 1, tipo_resp]); o += 3;
    resp[o..o + 6].copy_from_slice(&[54, 4, 192, 168, 50, 1]); o += 6;
    resp[o..o + 6].copy_from_slice(&[1, 4, 255, 255, 255, 0]); o += 6;
    resp[o..o + 6].copy_from_slice(&[3, 4, 192, 168, 50, 1]); o += 6;
    resp[o..o + 6].copy_from_slice(&[6, 4, 192, 168, 50, 1]); o += 6;
    resp[o] = 51; resp[o + 1] = 4; resp[o + 2..o + 6].copy_from_slice(&86400u32.to_be_bytes()); o += 6;
    resp[o] = 255; o += 1;
    while o % 4 != 0 { o += 1; }
    let udp_len = 8 + o;
    let ip_len = 20 + udp_len;
    if out.len() < 14 + ip_len { return Err(Error::BufferPequeno); }
    out[0..6].copy_from_slice(&MAC_BROADCAST);
    out[6..12].copy_from_slice(&servidor_mac);
    out[12..14].copy_from_slice(&ETHERTYPE_IPV4.to_be_bytes());
    let ip = &mut out[14..14 + ip_len];
    for b in ip.iter_mut() { *b = 0; }
    ip[0] = 0x45; ip[2..4].copy_from_slice(&(ip_len as u16).to_be_bytes());
    ip[8] = 64; ip[9] = 17;
    ip[12..16].copy_from_slice(&[192, 168, 50, 1]);
    ip[16..20].copy_from_slice(&[255, 255, 255, 255]);
    let c = suma16(&ip[..20]); ip[10..12].copy_from_slice(&c.to_be_bytes());
    let udp = &mut ip[20..];
    udp[0..2].copy_from_slice(&67u16.to_be_bytes());
    udp[2..4].copy_from_slice(&68u16.to_be_bytes());
    udp[4..6].copy_from_slice(&(udp_len as u16).to_be_bytes());
    udp[8..8 + o].copy_from_slice(&resp[..o]);
    let mut pseudo = [0u8; 12 + 8 + 300];
    pseudo[0..4].copy_from_slice(&[192, 168, 50, 1]);
    pseudo[4..8].copy_from_slice(&[255, 255, 255, 255]);
    pseudo[9] = 17;
    pseudo[10..12].copy_from_slice(&(udp_len as u16).to_be_bytes());
    pseudo[12..12 + udp_len].copy_from_slice(&udp[..udp_len]);
    let c = suma16(&pseudo[..12 + udp_len]);
    udp[6..8].copy_from_slice(&(if c == 0 { 0xffff } else { c }).to_be_bytes());
    Ok(14 + ip_len)
}

pub struct ResultadoRed {
    pub pasadas: u32,
    pub total: u32,
    pub mascara_fallos: u32,
    pub ip: [u8; 4],
    pub puerta: [u8; 4],
    pub dns: [u8; 4],
    pub arriendo_s: u32,
}
impl ResultadoRed {
    pub fn ok(&self) -> bool { self.total > 0 && self.pasadas == self.total }
}

/// DORA completo cruzando la traduccion 802.11<->Ethernet en los
/// dos sentidos, con AP puente y servidor simulados en memoria.
pub fn autoprueba_red() -> ResultadoRed {
    let mut r = ResultadoRed { pasadas: 0, total: 0, mascara_fallos: 0, ip: [0; 4], puerta: [0; 4], dns: [0; 4], arriendo_s: 0 };
    let mut verificar = |cond: bool, r: &mut ResultadoRed| {
        if cond { r.pasadas += 1; } else if r.total < 32 { r.mascara_fallos |= 1 << r.total; }
        r.total += 1;
    };
    let sta: Mac = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
    let bssid: Mac = [0x00, 0x13, 0x18, 0x2e, 0x50, 0x27];
    let xid = 0x4348_5750u32; // "CHWP"
    let mut eth = [0u8; 512];
    let mut wifi = [0u8; 512];
    let mut eth2 = [0u8; 512];
    let mut resp_eth = [0u8; 512];
    let mut resp_wifi = [0u8; 512];
    let mut resp_eth2 = [0u8; 512];

    // Ida y vuelta ARP broadcast: destino y ethertype intactos.
    let mut arp = [0u8; 42];
    arp[0..6].copy_from_slice(&MAC_BROADCAST);
    arp[6..12].copy_from_slice(&sta);
    arp[12..14].copy_from_slice(&ETHERTYPE_ARP.to_be_bytes());
    arp[14..16].copy_from_slice(&1u16.to_be_bytes());
    arp[20..22].copy_from_slice(&1u16.to_be_bytes());
    arp[22..28].copy_from_slice(&sta);
    let n = ethernet_a_80211(&arp, sta, bssid, 1, &mut wifi).unwrap_or(0);
    verificar(n == 24 + 8 + 28, &mut r);
    let m = wifi_a_ethernet(&wifi[..n], &mut eth2).unwrap_or(0);
    verificar(m == 42 && eth2[..42] == arp[..], &mut r);
    // Protegido o LLC ajeno se rechaza, no se traduce a medias.
    wifi[1] |= 0x40;
    verificar(wifi_a_ethernet(&wifi[..n], &mut eth2).is_err(), &mut r);

    // DORA: Discover -> Offer -> Request -> Ack, todo por 802.11.
    let mut oferta: Option<DhcpRespuesta> = None;
    for (paso, tipo_cli, tipo_esp) in [(0u16, 1u8, 2u8), (1, 3, 5)] {
        let pedida = if paso == 1 { oferta.as_ref().map(|o| o.yiaddr) } else { None };
        let n_eth = dhcp_cliente_ethernet(sta, xid, tipo_cli, pedida, &mut eth).unwrap_or(0);
        verificar(n_eth > 14 + 20 + 8 + 240, &mut r);
        let n_wifi = ethernet_a_80211(&eth[..n_eth], sta, bssid, 10 + paso, &mut wifi).unwrap_or(0);
        verificar(n_wifi == n_eth - 14 + 24 + 8, &mut r);
        // Puente del AP: 802.11 -> Ethernet cableada.
        let n_cable = wifi_a_ethernet(&wifi[..n_wifi], &mut eth2).unwrap_or(0);
        verificar(n_cable == n_eth && eth2[..n_cable] == eth[..n_eth], &mut r);
        let n_resp = dhcp_servidor_simulado(&eth2[..n_cable], &mut resp_eth).unwrap_or(0);
        verificar(n_resp > 0, &mut r);
        // Vuelta: Ethernet -> 802.11 FromDS -> Ethernet estacion.
        let n_rw = ethernet_ap_a_80211(&resp_eth[..n_resp], bssid, 20 + paso, &mut resp_wifi).unwrap_or(0);
        verificar(n_rw == n_resp - 14 + 24 + 8, &mut r);
        let n_re = wifi_a_ethernet(&resp_wifi[..n_rw], &mut resp_eth2).unwrap_or(0);
        verificar(n_re == n_resp && resp_eth2[..n_re] == resp_eth[..n_resp], &mut r);
        let parsed = dhcp_parsear_respuesta(&resp_eth2[..n_re], sta, xid);
        verificar(parsed.as_ref().map(|p| p.tipo).unwrap_or(0) == tipo_esp, &mut r);
        if paso == 0 { oferta = parsed; } else if let Some(ack) = parsed {
            r.ip = ack.yiaddr; r.puerta = ack.puerta; r.dns = ack.dns; r.arriendo_s = ack.arriendo_s;
            verificar(ack.yiaddr == [192, 168, 50, 15] && ack.mascara == [255, 255, 255, 0], &mut r);
            verificar(ack.puerta == [192, 168, 50, 1] && ack.dns == [192, 168, 50, 1] && ack.arriendo_s == 86400, &mut r);
        } else {
            verificar(false, &mut r);
            verificar(false, &mut r);
        }
    }
    // XID ajeno no se acepta como respuesta propia.
    verificar(dhcp_parsear_respuesta(&resp_eth2[..], sta, xid ^ 1).is_none(), &mut r);
    r
}
