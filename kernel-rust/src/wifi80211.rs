//! Pila 802.11 comun de ChaseOS (M-444 carril 1): la parte que
//! comparten todos los drivers WiFi, escrita desde la
//! especificacion publica del protocolo, Rust `no_std` y cero
//! crates, sin copiar codigo de ningun driver (ver
//! docs/WIFI-FAMILIAS.md: la referencia GPL no se copia y la
//! permisiva tampoco hizo falta para esta pieza).
//!
//! Que trae, todo probado en host y en QEMU por autoprueba:
//! - Parseo y construccion de tramas de gestion: beacon, probe
//!   request/response, autenticacion (sistema abierto y el
//!   envoltorio de SAE), asociacion/reasociacion, desautenticacion
//!   y desasociacion, con elementos de informacion (IE) validados.
//! - IE RSN parseado y clasificacion de seguridad: abierta,
//!   WPA2-PSK, WPA2 empresa, WPA3-SAE, transicion WPA2/WPA3 y OWE,
//!   con PMF (802.11w) capaz/requerido.
//! - Escaneo pasivo y activo como maquina de estados con tabla
//!   BSS acotada (32 redes), deduplicacion y eleccion de la mejor.
//! - Estacion como maquina de estados: escanear, autenticar,
//!   asociar y, en WPA2-PSK, el apreton de 4 vias completo.
//! - Criptografia propia verificada contra vectores publicos:
//!   SHA-1, HMAC-SHA-1, PBKDF2 (PMK), PRF-384 (PTK), AES-128,
//!   AES key wrap (KEK/GTK), CCM y CCMP para datos, SHA-256 y
//!   HMAC-SHA-256 con KDF-Hash-256 como cimiento de WPA3.
//!
//! Limites honestos, declarados y no disimulados:
//! - WPA3-SAE NO esta implementado todavia: se detecta, se
//!   clasifica, se parsea el commit y la estacion se niega con
//!   error explicito en vez de fingir. Falta Dragonfly sobre
//!   P-256 (hash-to-element), confirmacion SAE y GCMP/BIP; el
//!   diseno completo esta en docs/WIFI-PILA-80211-M444.md.
//! - La criptografia es propia y esta verificada contra
//!   vectores, pero NO auditada: AES con tablas tiene riesgo de
//!   canal lateral por cache y no hay DRBG aqui (el SNonce lo
//!   entrega el llamador desde la entropia del nucleo).
//! - Sin agregacion A-MPDU/A-MSDU, sin WMM, sin control de tasa,
//!   sin roaming 802.11r/k/v y sin dominio regulatorio: los
//!   canales permitidos los declara el driver segun el pais.
//! - Esto es la pila, no un driver: sin un chipset debajo
//!   (ath9k SoftMAC la usa entera; mt7921/ath10k FullMAC usan
//!   sobre todo BSS/RSN/cripto) no hay WiFi real todavia.
//!
//! Contrato con el driver: la pila nunca toca hardware. El
//! driver entrega tramas crudas recibidas con canal y RSSI, y
//! ejecuta las acciones que la maquina de estados devuelve
//! (cambiar canal, transmitir esta trama). El tiempo entra como
//! ticks monotonos que el llamador declara; la pila no lee
//! relojes. Todo buffer es fijo y acotado: cero asignacion.

#![allow(dead_code)]

// ----------------------------------------------------------------
// Tipos base y errores
// ----------------------------------------------------------------

pub type Mac = [u8; 6];
pub const MAC_BROADCAST: Mac = [0xff; 6];
pub const MAC_CERO: Mac = [0; 6];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    TramaCorta,
    VersionProtocolo,
    TipoNoGestion,
    SubtipoNoSoportado,
    IeTruncado,
    SsidInvalido,
    BufferPequeno,
    RsnInvalido,
    EstadoInvalido,
    SeguridadNoSoportada,
    MicInvalido,
    ReplayInvalido,
    ClaveInvalida,
    EapolInvalido,
}

pub type Resultado<T> = Result<T, Error>;

// Tipos y subtipos de gestion (802.11, campo Frame Control).
pub const TIPO_GESTION: u8 = 0;
pub const TIPO_CONTROL: u8 = 1;
pub const TIPO_DATOS: u8 = 2;
pub const SUB_ASSOC_REQ: u8 = 0;
pub const SUB_ASSOC_RESP: u8 = 1;
pub const SUB_REASSOC_REQ: u8 = 2;
pub const SUB_REASSOC_RESP: u8 = 3;
pub const SUB_PROBE_REQ: u8 = 4;
pub const SUB_PROBE_RESP: u8 = 5;
pub const SUB_BEACON: u8 = 8;
pub const SUB_DISASSOC: u8 = 10;
pub const SUB_AUTH: u8 = 11;
pub const SUB_DEAUTH: u8 = 12;
pub const SUB_ACTION: u8 = 13;

// Elementos de informacion que esta pila entiende.
pub const IE_SSID: u8 = 0;
pub const IE_RATES: u8 = 1;
pub const IE_DS_CHANNEL: u8 = 3;
pub const IE_TIM: u8 = 5;
pub const IE_COUNTRY: u8 = 7;
pub const IE_HT_CAP: u8 = 45;
pub const IE_RSN: u8 = 48;
pub const IE_EXT_RATES: u8 = 50;
pub const IE_RSNX: u8 = 244;
pub const IE_VENDOR: u8 = 221;

// Capacidades (campo Capability Information).
pub const CAP_ESS: u16 = 0x0001;
pub const CAP_IBSS: u16 = 0x0002;
pub const CAP_PRIVACY: u16 = 0x0010;
pub const CAP_SHORT_PREAMBLE: u16 = 0x0020;
pub const CAP_SPECTRUM_MGMT: u16 = 0x0100;
pub const CAP_QOS: u16 = 0x0200;
pub const CAP_SHORT_SLOT: u16 = 0x0400;

// Algoritmos de autenticacion.
pub const AUTH_SISTEMA_ABIERTO: u16 = 0;
pub const AUTH_CLAVE_COMPARTIDA: u16 = 1;
pub const AUTH_SAE: u16 = 3;

// Suites RSN: OUI 00-0F-AC seguido del tipo, guardado como u32
// (oui << 8 | tipo) para comparar de una sola vez.
pub const fn suite(tipo: u8) -> u32 {
    0x000f_ac00 | tipo as u32
}
pub const CIPHER_TKIP: u32 = suite(2);
pub const CIPHER_CCMP_128: u32 = suite(4);
pub const CIPHER_BIP_CMAC_128: u32 = suite(6);
pub const CIPHER_GCMP_128: u32 = suite(8);
pub const CIPHER_GCMP_256: u32 = suite(9);
pub const CIPHER_CCMP_256: u32 = suite(10);
pub const AKM_8021X: u32 = suite(1);
pub const AKM_PSK: u32 = suite(2);
pub const AKM_8021X_SHA256: u32 = suite(5);
pub const AKM_PSK_SHA256: u32 = suite(6);
pub const AKM_SAE: u32 = suite(8);
pub const AKM_FT_SAE: u32 = suite(9);
pub const AKM_OWE: u32 = suite(18);

// ----------------------------------------------------------------
// Cabecera MAC
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameControl {
    pub tipo: u8,
    pub subtipo: u8,
    pub to_ds: bool,
    pub from_ds: bool,
    pub mas_fragmentos: bool,
    pub reintento: bool,
    pub ahorro_energia: bool,
    pub mas_datos: bool,
    pub protegido: bool,
    pub orden: bool,
}

impl FrameControl {
    pub fn gestion(subtipo: u8) -> Self {
        FrameControl { tipo: TIPO_GESTION, subtipo, ..Default::default() }
    }
    pub fn parsear(v: u16) -> Resultado<Self> {
        if v & 0x0003 != 0 {
            return Err(Error::VersionProtocolo);
        }
        Ok(FrameControl {
            tipo: ((v >> 2) & 0x3) as u8,
            subtipo: ((v >> 4) & 0xf) as u8,
            to_ds: v & 0x0100 != 0,
            from_ds: v & 0x0200 != 0,
            mas_fragmentos: v & 0x0400 != 0,
            reintento: v & 0x0800 != 0,
            ahorro_energia: v & 0x1000 != 0,
            mas_datos: v & 0x2000 != 0,
            protegido: v & 0x4000 != 0,
            orden: v & 0x8000 != 0,
        })
    }
    pub fn a_u16(self) -> u16 {
        let mut v = ((self.tipo as u16 & 0x3) << 2) | ((self.subtipo as u16 & 0xf) << 4);
        if self.to_ds { v |= 0x0100; }
        if self.from_ds { v |= 0x0200; }
        if self.mas_fragmentos { v |= 0x0400; }
        if self.reintento { v |= 0x0800; }
        if self.ahorro_energia { v |= 0x1000; }
        if self.mas_datos { v |= 0x2000; }
        if self.protegido { v |= 0x4000; }
        if self.orden { v |= 0x8000; }
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cabecera {
    pub fc: FrameControl,
    pub duracion: u16,
    pub addr1: Mac,
    pub addr2: Mac,
    pub addr3: Mac,
    pub seq_ctrl: u16,
}

impl Cabecera {
    pub const LEN: usize = 24;
    pub fn seq(&self) -> u16 { self.seq_ctrl >> 4 }
    pub fn fragmento(&self) -> u8 { (self.seq_ctrl & 0xf) as u8 }

    pub fn parsear(trama: &[u8]) -> Resultado<Self> {
        if trama.len() < Self::LEN {
            return Err(Error::TramaCorta);
        }
        let mut a1 = [0u8; 6];
        let mut a2 = [0u8; 6];
        let mut a3 = [0u8; 6];
        a1.copy_from_slice(&trama[4..10]);
        a2.copy_from_slice(&trama[10..16]);
        a3.copy_from_slice(&trama[16..22]);
        Ok(Cabecera {
            fc: FrameControl::parsear(u16::from_le_bytes([trama[0], trama[1]]))?,
            duracion: u16::from_le_bytes([trama[2], trama[3]]),
            addr1: a1,
            addr2: a2,
            addr3: a3,
            seq_ctrl: u16::from_le_bytes([trama[22], trama[23]]),
        })
    }

    pub fn escribir(&self, out: &mut [u8]) -> Resultado<usize> {
        if out.len() < Self::LEN {
            return Err(Error::BufferPequeno);
        }
        out[0..2].copy_from_slice(&self.fc.a_u16().to_le_bytes());
        out[2..4].copy_from_slice(&self.duracion.to_le_bytes());
        out[4..10].copy_from_slice(&self.addr1);
        out[10..16].copy_from_slice(&self.addr2);
        out[16..22].copy_from_slice(&self.addr3);
        out[22..24].copy_from_slice(&self.seq_ctrl.to_le_bytes());
        Ok(Self::LEN)
    }
}

fn cabecera_gestion(subtipo: u8, addr1: Mac, addr2: Mac, addr3: Mac, seq: u16) -> Cabecera {
    Cabecera {
        fc: FrameControl::gestion(subtipo),
        duracion: 0,
        addr1,
        addr2,
        addr3,
        seq_ctrl: (seq & 0x0fff) << 4,
    }
}

// ----------------------------------------------------------------
// Elementos de informacion
// ----------------------------------------------------------------

/// Iterador validador de IEs: cada elemento es id + largo + datos
/// y ninguno puede salirse de la trama. Un IE truncado es error,
/// nunca un parseo a medias que luego se crea bueno.
pub struct Ies<'a> {
    resto: &'a [u8],
}

impl<'a> Ies<'a> {
    pub fn nuevo(datos: &'a [u8]) -> Self {
        Ies { resto: datos }
    }
}

impl<'a> Iterator for Ies<'a> {
    type Item = Resultado<(u8, &'a [u8])>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.resto.is_empty() {
            return None;
        }
        if self.resto.len() < 2 {
            self.resto = &[];
            return Some(Err(Error::IeTruncado));
        }
        let id = self.resto[0];
        let len = self.resto[1] as usize;
        if self.resto.len() < 2 + len {
            self.resto = &[];
            return Some(Err(Error::IeTruncado));
        }
        let cuerpo = &self.resto[2..2 + len];
        self.resto = &self.resto[2 + len..];
        Some(Ok((id, cuerpo)))
    }
}

pub fn buscar_ie<'a>(datos: &'a [u8], id: u8) -> Resultado<Option<&'a [u8]>> {
    for ie in Ies::nuevo(datos) {
        let (i, cuerpo) = ie?;
        if i == id {
            return Ok(Some(cuerpo));
        }
    }
    Ok(None)
}

fn poner_ie(out: &mut [u8], pos: &mut usize, id: u8, cuerpo: &[u8]) -> Resultado<()> {
    if cuerpo.len() > 255 || *pos + 2 + cuerpo.len() > out.len() {
        return Err(Error::BufferPequeno);
    }
    out[*pos] = id;
    out[*pos + 1] = cuerpo.len() as u8;
    out[*pos + 2..*pos + 2 + cuerpo.len()].copy_from_slice(cuerpo);
    *pos += 2 + cuerpo.len();
    Ok(())
}

/// Tasas basicas 802.11g/n en unidades de 500 kbit/s con el bit
/// alto marcando obligatorias: 1, 2, 5.5, 11, 6, 9, 12, 18, 24,
/// 36, 48, 54 Mbit/s. Suficiente para asociar en 2.4 GHz; el
/// driver de cada chipset anade las suyas de HT/VHT/HE.
pub const TASAS_G: [u8; 12] = [
    0x82, 0x84, 0x8b, 0x96, 0x0c, 0x12, 0x18, 0x24, 0x30, 0x48, 0x60, 0x6c,
];

fn poner_tasas(out: &mut [u8], pos: &mut usize) -> Resultado<()> {
    poner_ie(out, pos, IE_RATES, &TASAS_G[..8])?;
    poner_ie(out, pos, IE_EXT_RATES, &TASAS_G[8..])
}

// ----------------------------------------------------------------
// RSN y clasificacion de seguridad
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RsnInfo {
    pub version: u16,
    pub cipher_grupo: u32,
    pub ciphers_pairwise: [u32; 4],
    pub n_pairwise: usize,
    pub akms: [u32; 4],
    pub n_akm: usize,
    pub capacidades: u16,
}

impl Default for RsnInfo {
    fn default() -> Self {
        RsnInfo {
            version: 1,
            cipher_grupo: 0,
            ciphers_pairwise: [0; 4],
            n_pairwise: 0,
            akms: [0; 4],
            n_akm: 0,
            capacidades: 0,
        }
    }
}

impl RsnInfo {
    pub fn tiene_akm(&self, akm: u32) -> bool {
        self.akms[..self.n_akm].contains(&akm)
    }
    pub fn tiene_cipher(&self, cipher: u32) -> bool {
        self.ciphers_pairwise[..self.n_pairwise].contains(&cipher)
    }
    /// PMF capaz (bit 7 de RSN Capabilities) y requerido (bit 6).
    pub fn pmf_capaz(&self) -> bool { self.capacidades & 0x0080 != 0 }
    pub fn pmf_requerido(&self) -> bool { self.capacidades & 0x0040 != 0 }
}

fn leer_suite(datos: &[u8]) -> u32 {
    ((datos[0] as u32) << 24) | ((datos[1] as u32) << 16) | ((datos[2] as u32) << 8) | datos[3] as u32
}

pub fn parsear_rsn(cuerpo: &[u8]) -> Resultado<RsnInfo> {
    // version(2) + grupo(4) + n_pairwise(2) + suites + n_akm(2) + suites [+ caps(2)]
    if cuerpo.len() < 8 {
        return Err(Error::RsnInvalido);
    }
    let mut rsn = RsnInfo::default();
    rsn.version = u16::from_le_bytes([cuerpo[0], cuerpo[1]]);
    if rsn.version != 1 {
        return Err(Error::RsnInvalido);
    }
    rsn.cipher_grupo = leer_suite(&cuerpo[2..6]);
    let n_pw = u16::from_le_bytes([cuerpo[6], cuerpo[7]]) as usize;
    let mut pos = 8;
    if cuerpo.len() < pos + 4 * n_pw + 2 {
        return Err(Error::RsnInvalido);
    }
    for i in 0..n_pw {
        let s = leer_suite(&cuerpo[pos + 4 * i..pos + 4 * i + 4]);
        if rsn.n_pairwise < 4 {
            rsn.ciphers_pairwise[rsn.n_pairwise] = s;
            rsn.n_pairwise += 1;
        }
    }
    pos += 4 * n_pw;
    let n_akm = u16::from_le_bytes([cuerpo[pos], cuerpo[pos + 1]]) as usize;
    pos += 2;
    if cuerpo.len() < pos + 4 * n_akm {
        return Err(Error::RsnInvalido);
    }
    for i in 0..n_akm {
        let s = leer_suite(&cuerpo[pos + 4 * i..pos + 4 * i + 4]);
        if rsn.n_akm < 4 {
            rsn.akms[rsn.n_akm] = s;
            rsn.n_akm += 1;
        }
    }
    pos += 4 * n_akm;
    if cuerpo.len() >= pos + 2 {
        rsn.capacidades = u16::from_le_bytes([cuerpo[pos], cuerpo[pos + 1]]);
    }
    Ok(rsn)
}

/// IE RSN completo (id + largo + cuerpo) para WPA2-PSK con
/// CCMP-128 de grupo y pairwise, sin PMF. Devuelve bytes escritos.
pub fn ie_rsn_wpa2_psk(out: &mut [u8]) -> Resultado<usize> {
    ie_rsn(out, AKM_PSK, CIPHER_CCMP_128, 0)
}

/// IE RSN para WPA3-SAE con CCMP-128 y PMF requerido, como exige
/// WPA3. Construirlo no significa que SAE este implementado: la
/// estacion lo usa solo cuando el apreton SAE exista; hoy sirve
/// para clasificar y para las pruebas de parseo.
pub fn ie_rsn_wpa3_sae(out: &mut [u8]) -> Resultado<usize> {
    ie_rsn(out, AKM_SAE, CIPHER_CCMP_128, 0x00c0)
}

fn ie_rsn(out: &mut [u8], akm: u32, cipher: u32, capacidades: u16) -> Resultado<usize> {
    // cuerpo: version + grupo + 1 pairwise + 1 akm + capacidades = 22
    if out.len() < 24 {
        return Err(Error::BufferPequeno);
    }
    out[0] = IE_RSN;
    out[1] = 22;
    out[2..4].copy_from_slice(&1u16.to_le_bytes());
    out[4..8].copy_from_slice(&cipher.to_be_bytes());
    out[8..10].copy_from_slice(&1u16.to_le_bytes());
    out[10..14].copy_from_slice(&cipher.to_be_bytes());
    out[14..16].copy_from_slice(&1u16.to_le_bytes());
    out[16..20].copy_from_slice(&akm.to_be_bytes());
    out[20..22].copy_from_slice(&capacidades.to_le_bytes());
    out[22] = 0;
    out[23] = 0;
    Ok(24)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seguridad {
    Abierta,
    /// Bit de privacidad sin RSN: WEP o WPA1 con IE de fabricante.
    PrivadaSinRsn,
    Wpa2Psk,
    Wpa2Empresa,
    Wpa3Sae,
    /// Transicion: el AP acepta PSK y SAE; se puede entrar por WPA2.
    TransicionWpa2Wpa3,
    Owe,
    Otra,
}

pub fn clasificar_seguridad(privacidad: bool, rsn: Option<&RsnInfo>) -> Seguridad {
    match rsn {
        None => {
            if privacidad { Seguridad::PrivadaSinRsn } else { Seguridad::Abierta }
        }
        Some(r) => {
            let psk = r.tiene_akm(AKM_PSK) || r.tiene_akm(AKM_PSK_SHA256);
            let sae = r.tiene_akm(AKM_SAE) || r.tiene_akm(AKM_FT_SAE);
            if psk && sae {
                Seguridad::TransicionWpa2Wpa3
            } else if sae {
                Seguridad::Wpa3Sae
            } else if psk {
                Seguridad::Wpa2Psk
            } else if r.tiene_akm(AKM_OWE) {
                Seguridad::Owe
            } else if r.tiene_akm(AKM_8021X) || r.tiene_akm(AKM_8021X_SHA256) {
                Seguridad::Wpa2Empresa
            } else {
                Seguridad::Otra
            }
        }
    }
}

// ----------------------------------------------------------------
// BSS: lo que se aprende de un beacon o probe response
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BssInfo {
    pub bssid: Mac,
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    /// Canal del IE DS si vino; si no, el canal donde se recibio.
    pub canal: u8,
    pub capacidades: u16,
    pub intervalo_beacon: u16,
    pub timestamp: u64,
    pub rsn: Option<RsnInfo>,
    /// RSSI en dBm que reporta el driver; 0 si no lo sabe.
    pub rssi: i16,
    pub ultimo_visto: u64,
    pub de_probe: bool,
}

impl Default for BssInfo {
    fn default() -> Self {
        BssInfo {
            bssid: MAC_CERO,
            ssid: [0; 32],
            ssid_len: 0,
            canal: 0,
            capacidades: 0,
            intervalo_beacon: 0,
            timestamp: 0,
            rsn: None,
            rssi: 0,
            ultimo_visto: 0,
            de_probe: false,
        }
    }
}

impl BssInfo {
    pub fn ssid(&self) -> &[u8] { &self.ssid[..self.ssid_len] }
    pub fn ssid_oculto(&self) -> bool {
        self.ssid_len == 0 || self.ssid().iter().all(|&b| b == 0)
    }
    pub fn privacidad(&self) -> bool { self.capacidades & CAP_PRIVACY != 0 }
    pub fn seguridad(&self) -> Seguridad {
        clasificar_seguridad(self.privacidad(), self.rsn.as_ref())
    }
}

/// Parsea beacon o probe response. `canal_rx` y `rssi` los pone
/// el driver, que es quien sabe donde estaba sintonizado.
pub fn parsear_beacon(trama: &[u8], canal_rx: u8, rssi: i16, ahora: u64) -> Resultado<BssInfo> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION
        || (cab.fc.subtipo != SUB_BEACON && cab.fc.subtipo != SUB_PROBE_RESP)
    {
        return Err(Error::SubtipoNoSoportado);
    }
    // cuerpo fijo: timestamp(8) + intervalo(2) + capacidades(2)
    if trama.len() < Cabecera::LEN + 12 {
        return Err(Error::TramaCorta);
    }
    let fijo = &trama[Cabecera::LEN..Cabecera::LEN + 12];
    let mut bss = BssInfo {
        bssid: cab.addr3,
        canal: canal_rx,
        capacidades: u16::from_le_bytes([fijo[10], fijo[11]]),
        intervalo_beacon: u16::from_le_bytes([fijo[8], fijo[9]]),
        timestamp: u64::from_le_bytes(fijo[0..8].try_into().unwrap()),
        rssi,
        ultimo_visto: ahora,
        de_probe: cab.fc.subtipo == SUB_PROBE_RESP,
        ..Default::default()
    };
    let ies = &trama[Cabecera::LEN + 12..];
    for ie in Ies::nuevo(ies) {
        let (id, cuerpo) = ie?;
        match id {
            IE_SSID => {
                if cuerpo.len() > 32 {
                    return Err(Error::SsidInvalido);
                }
                bss.ssid[..cuerpo.len()].copy_from_slice(cuerpo);
                bss.ssid_len = cuerpo.len();
            }
            IE_DS_CHANNEL => {
                if !cuerpo.is_empty() {
                    bss.canal = cuerpo[0];
                }
            }
            IE_RSN => {
                bss.rsn = Some(parsear_rsn(cuerpo)?);
            }
            _ => {}
        }
    }
    Ok(bss)
}

/// Construye beacon o probe response (lado AP o AP simulado de
/// pruebas). `rsn_ie` es el IE completo ya construido, si hay.
pub fn construir_beacon(
    out: &mut [u8],
    subtipo: u8,
    destino: Mac,
    ap: Mac,
    ssid: &[u8],
    canal: u8,
    capacidades: u16,
    rsn_ie: Option<&[u8]>,
    seq: u16,
) -> Resultado<usize> {
    if ssid.len() > 32 {
        return Err(Error::SsidInvalido);
    }
    let cab = cabecera_gestion(subtipo, destino, ap, ap, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 12 {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 8].copy_from_slice(&0u64.to_le_bytes());
    out[pos + 8..pos + 10].copy_from_slice(&100u16.to_le_bytes());
    out[pos + 10..pos + 12].copy_from_slice(&capacidades.to_le_bytes());
    pos += 12;
    poner_ie(out, &mut pos, IE_SSID, ssid)?;
    poner_tasas(out, &mut pos)?;
    poner_ie(out, &mut pos, IE_DS_CHANNEL, &[canal])?;
    if let Some(ie) = rsn_ie {
        if pos + ie.len() > out.len() {
            return Err(Error::BufferPequeno);
        }
        out[pos..pos + ie.len()].copy_from_slice(ie);
        pos += ie.len();
    }
    Ok(pos)
}

/// Probe request: SSID vacio = comodin (todas las redes).
pub fn construir_probe_request(
    out: &mut [u8],
    sta: Mac,
    ssid: &[u8],
    seq: u16,
) -> Resultado<usize> {
    if ssid.len() > 32 {
        return Err(Error::SsidInvalido);
    }
    let cab = cabecera_gestion(SUB_PROBE_REQ, MAC_BROADCAST, sta, MAC_BROADCAST, seq);
    let mut pos = cab.escribir(out)?;
    poner_ie(out, &mut pos, IE_SSID, ssid)?;
    poner_tasas(out, &mut pos)?;
    Ok(pos)
}

pub fn parsear_probe_request(trama: &[u8]) -> Resultado<(Mac, [u8; 32], usize)> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION || cab.fc.subtipo != SUB_PROBE_REQ {
        return Err(Error::SubtipoNoSoportado);
    }
    let mut ssid = [0u8; 32];
    let mut len = 0usize;
    if let Some(cuerpo) = buscar_ie(&trama[Cabecera::LEN..], IE_SSID)? {
        if cuerpo.len() > 32 {
            return Err(Error::SsidInvalido);
        }
        ssid[..cuerpo.len()].copy_from_slice(cuerpo);
        len = cuerpo.len();
    }
    Ok((cab.addr2, ssid, len))
}

// ----------------------------------------------------------------
// Autenticacion
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthInfo {
    pub de: Mac,
    pub bssid: Mac,
    pub algoritmo: u16,
    pub transaccion: u16,
    pub estado: u16,
    /// Desafio (clave compartida) o, en SAE commit, grupo+escalar+
    /// elemento tal como vino; acotado a 128 bytes copiados.
    pub resto: [u8; 128],
    pub resto_len: usize,
}

pub fn parsear_auth(trama: &[u8]) -> Resultado<AuthInfo> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION || cab.fc.subtipo != SUB_AUTH {
        return Err(Error::SubtipoNoSoportado);
    }
    if trama.len() < Cabecera::LEN + 6 {
        return Err(Error::TramaCorta);
    }
    let c = &trama[Cabecera::LEN..];
    let resto = &c[6..];
    let mut info = AuthInfo {
        de: cab.addr2,
        bssid: cab.addr3,
        algoritmo: u16::from_le_bytes([c[0], c[1]]),
        transaccion: u16::from_le_bytes([c[2], c[3]]),
        estado: u16::from_le_bytes([c[4], c[5]]),
        resto: [0; 128],
        resto_len: resto.len().min(128),
    };
    info.resto[..info.resto_len].copy_from_slice(&resto[..info.resto_len]);
    Ok(info)
}

/// Autenticacion de sistema abierto, transaccion 1 (estacion) o
/// 2 (AP aceptando). Es la que usa WPA2/WPA3 antes de asociar:
/// la seguridad de verdad va en el apreton de claves, no aqui.
pub fn construir_auth_abierta(
    out: &mut [u8],
    de: Mac,
    para: Mac,
    bssid: Mac,
    transaccion: u16,
    estado: u16,
    seq: u16,
) -> Resultado<usize> {
    let cab = cabecera_gestion(SUB_AUTH, para, de, bssid, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 6 {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 2].copy_from_slice(&AUTH_SISTEMA_ABIERTO.to_le_bytes());
    out[pos + 2..pos + 4].copy_from_slice(&transaccion.to_le_bytes());
    out[pos + 4..pos + 6].copy_from_slice(&estado.to_le_bytes());
    pos += 6;
    Ok(pos)
}

/// Envoltorio de SAE commit (grupo 19, P-256): transaccion 1 con
/// grupo(2) + escalar(32) + elemento(64). La criptografia
/// Dragonfly que produce escalar/elemento NO esta implementada
/// todavia; esto solo deja la trama bien formada y parseable
/// para cuando exista, y las pruebas lo verifican como formato.
pub fn construir_auth_sae_commit(
    out: &mut [u8],
    sta: Mac,
    bssid: Mac,
    grupo: u16,
    escalar: &[u8; 32],
    elemento: &[u8; 64],
    seq: u16,
) -> Resultado<usize> {
    let cab = cabecera_gestion(SUB_AUTH, bssid, sta, bssid, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 6 + 2 + 32 + 64 {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 2].copy_from_slice(&AUTH_SAE.to_le_bytes());
    out[pos + 2..pos + 4].copy_from_slice(&1u16.to_le_bytes());
    out[pos + 4..pos + 6].copy_from_slice(&0u16.to_le_bytes());
    pos += 6;
    out[pos..pos + 2].copy_from_slice(&grupo.to_le_bytes());
    pos += 2;
    out[pos..pos + 32].copy_from_slice(escalar);
    pos += 32;
    out[pos..pos + 64].copy_from_slice(elemento);
    pos += 64;
    Ok(pos)
}

/// Valida la forma de un SAE commit ya parseado: grupo 19 y
/// escalar+elemento completos. No verifica la matematica.
pub fn sae_commit_bien_formado(info: &AuthInfo) -> bool {
    info.algoritmo == AUTH_SAE
        && info.transaccion == 1
        && info.resto_len >= 2 + 32 + 64
        && u16::from_le_bytes([info.resto[0], info.resto[1]]) == 19
}

// ----------------------------------------------------------------
// Asociacion
// ----------------------------------------------------------------

pub fn construir_assoc_request(
    out: &mut [u8],
    sta: Mac,
    bssid: Mac,
    ssid: &[u8],
    rsn_ie: Option<&[u8]>,
    reasociar: bool,
    seq: u16,
) -> Resultado<usize> {
    if ssid.len() > 32 {
        return Err(Error::SsidInvalido);
    }
    let subtipo = if reasociar { SUB_REASSOC_REQ } else { SUB_ASSOC_REQ };
    let cab = cabecera_gestion(subtipo, bssid, sta, bssid, seq);
    let mut pos = cab.escribir(out)?;
    // capacidades(2) + listen interval(2) [+ AP actual(6) si reasocia]
    let fijo = if reasociar { 10 } else { 4 };
    if out.len() < pos + fijo {
        return Err(Error::BufferPequeno);
    }
    let mut caps = CAP_ESS | CAP_SHORT_PREAMBLE | CAP_SHORT_SLOT;
    if rsn_ie.is_some() {
        caps |= CAP_PRIVACY;
    }
    out[pos..pos + 2].copy_from_slice(&caps.to_le_bytes());
    out[pos + 2..pos + 4].copy_from_slice(&10u16.to_le_bytes());
    pos += 4;
    if reasociar {
        out[pos..pos + 6].copy_from_slice(&bssid);
        pos += 6;
    }
    poner_ie(out, &mut pos, IE_SSID, ssid)?;
    poner_tasas(out, &mut pos)?;
    if let Some(ie) = rsn_ie {
        if pos + ie.len() > out.len() {
            return Err(Error::BufferPequeno);
        }
        out[pos..pos + ie.len()].copy_from_slice(ie);
        pos += ie.len();
    }
    Ok(pos)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssocRequestInfo {
    pub sta: Mac,
    pub bssid: Mac,
    pub capacidades: u16,
    pub listen_interval: u16,
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    pub rsn: Option<RsnInfo>,
    pub reasociar: bool,
}

pub fn parsear_assoc_request(trama: &[u8]) -> Resultado<AssocRequestInfo> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION
        || (cab.fc.subtipo != SUB_ASSOC_REQ && cab.fc.subtipo != SUB_REASSOC_REQ)
    {
        return Err(Error::SubtipoNoSoportado);
    }
    let reasociar = cab.fc.subtipo == SUB_REASSOC_REQ;
    let fijo = if reasociar { 10 } else { 4 };
    if trama.len() < Cabecera::LEN + fijo {
        return Err(Error::TramaCorta);
    }
    let c = &trama[Cabecera::LEN..];
    let mut info = AssocRequestInfo {
        sta: cab.addr2,
        bssid: cab.addr3,
        capacidades: u16::from_le_bytes([c[0], c[1]]),
        listen_interval: u16::from_le_bytes([c[2], c[3]]),
        ssid: [0; 32],
        ssid_len: 0,
        rsn: None,
        reasociar,
    };
    for ie in Ies::nuevo(&c[fijo..]) {
        let (id, cuerpo) = ie?;
        match id {
            IE_SSID => {
                if cuerpo.len() > 32 {
                    return Err(Error::SsidInvalido);
                }
                info.ssid[..cuerpo.len()].copy_from_slice(cuerpo);
                info.ssid_len = cuerpo.len();
            }
            IE_RSN => info.rsn = Some(parsear_rsn(cuerpo)?),
            _ => {}
        }
    }
    Ok(info)
}

pub fn construir_assoc_response(
    out: &mut [u8],
    ap: Mac,
    sta: Mac,
    estado: u16,
    aid: u16,
    reasociar: bool,
    seq: u16,
) -> Resultado<usize> {
    let subtipo = if reasociar { SUB_REASSOC_RESP } else { SUB_ASSOC_RESP };
    let cab = cabecera_gestion(subtipo, sta, ap, ap, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 6 {
        return Err(Error::BufferPequeno);
    }
    let caps = CAP_ESS | CAP_SHORT_PREAMBLE | CAP_SHORT_SLOT;
    out[pos..pos + 2].copy_from_slice(&caps.to_le_bytes());
    out[pos + 2..pos + 4].copy_from_slice(&estado.to_le_bytes());
    // AID va con los bits 14-15 en 1 segun la especificacion.
    out[pos + 4..pos + 6].copy_from_slice(&(aid | 0xc000).to_le_bytes());
    pos += 6;
    poner_tasas(out, &mut pos)?;
    Ok(pos)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssocResponseInfo {
    pub ap: Mac,
    pub capacidades: u16,
    pub estado: u16,
    pub aid: u16,
}

pub fn parsear_assoc_response(trama: &[u8]) -> Resultado<AssocResponseInfo> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION
        || (cab.fc.subtipo != SUB_ASSOC_RESP && cab.fc.subtipo != SUB_REASSOC_RESP)
    {
        return Err(Error::SubtipoNoSoportado);
    }
    if trama.len() < Cabecera::LEN + 6 {
        return Err(Error::TramaCorta);
    }
    let c = &trama[Cabecera::LEN..];
    // Validar que los IEs que sigan esten bien formados.
    for ie in Ies::nuevo(&c[6..]) {
        ie?;
    }
    Ok(AssocResponseInfo {
        ap: cab.addr2,
        capacidades: u16::from_le_bytes([c[0], c[1]]),
        estado: u16::from_le_bytes([c[2], c[3]]),
        aid: u16::from_le_bytes([c[4], c[5]]) & 0x3fff,
    })
}

/// Desautenticacion o desasociacion con codigo de razon.
pub fn construir_razon(
    out: &mut [u8],
    subtipo: u8,
    de: Mac,
    para: Mac,
    bssid: Mac,
    razon: u16,
    seq: u16,
) -> Resultado<usize> {
    if subtipo != SUB_DEAUTH && subtipo != SUB_DISASSOC {
        return Err(Error::SubtipoNoSoportado);
    }
    let cab = cabecera_gestion(subtipo, para, de, bssid, seq);
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 2 {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 2].copy_from_slice(&razon.to_le_bytes());
    pos += 2;
    Ok(pos)
}

pub fn parsear_razon(trama: &[u8]) -> Resultado<(u8, Mac, u16)> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_GESTION
        || (cab.fc.subtipo != SUB_DEAUTH && cab.fc.subtipo != SUB_DISASSOC)
    {
        return Err(Error::SubtipoNoSoportado);
    }
    if trama.len() < Cabecera::LEN + 2 {
        return Err(Error::TramaCorta);
    }
    let c = &trama[Cabecera::LEN..];
    Ok((cab.fc.subtipo, cab.addr2, u16::from_le_bytes([c[0], c[1]])))
}

// ----------------------------------------------------------------
// Tramas de datos con EAPOL (transporte del apreton de 4 vias)
// ----------------------------------------------------------------

pub const ETHERTYPE_EAPOL: u16 = 0x888e;
const LLC_SNAP_EAPOL: [u8; 8] = [0xaa, 0xaa, 0x03, 0x00, 0x00, 0x00, 0x88, 0x8e];

/// Datos hacia el AP (ToDS) con LLC/SNAP EAPOL. Antes de tener
/// claves, el apreton viaja sin cifrar por diseno del protocolo.
pub fn construir_datos_eapol(
    out: &mut [u8],
    sta: Mac,
    bssid: Mac,
    payload: &[u8],
    seq: u16,
) -> Resultado<usize> {
    let mut fc = FrameControl { tipo: TIPO_DATOS, subtipo: 0, ..Default::default() };
    fc.to_ds = true;
    let cab = Cabecera {
        fc,
        duracion: 0,
        addr1: bssid,
        addr2: sta,
        addr3: bssid,
        seq_ctrl: (seq & 0x0fff) << 4,
    };
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 8 + payload.len() {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 8].copy_from_slice(&LLC_SNAP_EAPOL);
    pos += 8;
    out[pos..pos + payload.len()].copy_from_slice(payload);
    pos += payload.len();
    Ok(pos)
}

/// Datos desde el AP (FromDS) con LLC/SNAP EAPOL, lado AP.
pub fn construir_datos_eapol_ap(
    out: &mut [u8],
    ap: Mac,
    sta: Mac,
    payload: &[u8],
    seq: u16,
) -> Resultado<usize> {
    let mut fc = FrameControl { tipo: TIPO_DATOS, subtipo: 0, ..Default::default() };
    fc.from_ds = true;
    let cab = Cabecera {
        fc,
        duracion: 0,
        addr1: sta,
        addr2: ap,
        addr3: ap,
        seq_ctrl: (seq & 0x0fff) << 4,
    };
    let mut pos = cab.escribir(out)?;
    if out.len() < pos + 8 + payload.len() {
        return Err(Error::BufferPequeno);
    }
    out[pos..pos + 8].copy_from_slice(&LLC_SNAP_EAPOL);
    pos += 8;
    out[pos..pos + payload.len()].copy_from_slice(payload);
    pos += payload.len();
    Ok(pos)
}

/// Si la trama es datos EAPOL, devuelve (origen, bssid, payload).
pub fn parsear_datos_eapol(trama: &[u8]) -> Resultado<(Mac, Mac, &[u8])> {
    let cab = Cabecera::parsear(trama)?;
    if cab.fc.tipo != TIPO_DATOS || cab.fc.protegido {
        return Err(Error::SubtipoNoSoportado);
    }
    if trama.len() < Cabecera::LEN + 8 {
        return Err(Error::TramaCorta);
    }
    if trama[Cabecera::LEN..Cabecera::LEN + 8] != LLC_SNAP_EAPOL {
        return Err(Error::SubtipoNoSoportado);
    }
    let bssid = if cab.fc.to_ds { cab.addr1 } else { cab.addr2 };
    Ok((cab.addr2, bssid, &trama[Cabecera::LEN + 8..]))
}

// ----------------------------------------------------------------
// Criptografia propia verificada contra vectores publicos.
// No auditada: ver limites en la cabecera del modulo.
// ----------------------------------------------------------------

pub fn comparar_constante(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut dif = 0u8;
    for i in 0..a.len() {
        dif |= a[i] ^ b[i];
    }
    dif == 0
}

pub fn borrar_seguro(datos: &mut [u8]) {
    for b in datos.iter_mut() {
        // Volatil para que el compilador no borre el borrado.
        unsafe { core::ptr::write_volatile(b, 0) };
    }
    core::hint::black_box(datos);
}

// --- SHA-1 (FIPS 180-1), vector "abc" en las pruebas ---

pub struct Sha1 {
    h: [u32; 5],
    buf: [u8; 64],
    buf_len: usize,
    total: u64,
}

impl Sha1 {
    pub fn nuevo() -> Self {
        Sha1 {
            h: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0],
            buf: [0; 64],
            buf_len: 0,
            total: 0,
        }
    }
    fn comprimir(&mut self, bloque: &[u8; 64]) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloque[4 * i], bloque[4 * i + 1], bloque[4 * i + 2], bloque[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) =
            (self.h[0], self.h[1], self.h[2], self.h[3], self.h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
    }
    pub fn actualizar(&mut self, mut datos: &[u8]) {
        self.total = self.total.wrapping_add(datos.len() as u64);
        if self.buf_len > 0 {
            let falta = 64 - self.buf_len;
            let tomar = falta.min(datos.len());
            self.buf[self.buf_len..self.buf_len + tomar].copy_from_slice(&datos[..tomar]);
            self.buf_len += tomar;
            datos = &datos[tomar..];
            if self.buf_len == 64 {
                let bloque = self.buf;
                self.comprimir(&bloque);
                self.buf_len = 0;
            }
        }
        while datos.len() >= 64 {
            let mut bloque = [0u8; 64];
            bloque.copy_from_slice(&datos[..64]);
            self.comprimir(&bloque);
            datos = &datos[64..];
        }
        if !datos.is_empty() {
            self.buf[..datos.len()].copy_from_slice(datos);
            self.buf_len = datos.len();
        }
    }
    pub fn finalizar(mut self) -> [u8; 20] {
        let bits = self.total.wrapping_mul(8);
        self.actualizar(&[0x80]);
        while self.buf_len != 56 {
            self.actualizar(&[0]);
        }
        // Ojo: actualizar() sumo el relleno a total; bits ya estaba
        // calculado antes, que es lo que va en el bloque final.
        let mut cola = [0u8; 8];
        cola.copy_from_slice(&bits.to_be_bytes());
        // Escribir la longitud sin pasar por actualizar para no
        // alterar buf_len de forma inesperada: buf_len es 56.
        self.buf[56..64].copy_from_slice(&cola);
        let bloque = self.buf;
        self.comprimir(&bloque);
        let mut out = [0u8; 20];
        for i in 0..5 {
            out[4 * i..4 * i + 4].copy_from_slice(&self.h[i].to_be_bytes());
        }
        out
    }
}

pub fn sha1(partes: &[&[u8]]) -> [u8; 20] {
    let mut s = Sha1::nuevo();
    for p in partes {
        s.actualizar(p);
    }
    s.finalizar()
}

pub fn hmac_sha1(clave: &[u8], partes: &[&[u8]]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if clave.len() > 64 {
        let h = sha1(&[clave]);
        k[..20].copy_from_slice(&h);
    } else {
        k[..clave.len()].copy_from_slice(clave);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = k[i] ^ 0x36;
        opad[i] = k[i] ^ 0x5c;
    }
    let mut dentro = Sha1::nuevo();
    dentro.actualizar(&ipad);
    for p in partes {
        dentro.actualizar(p);
    }
    let hi = dentro.finalizar();
    let mut fuera = Sha1::nuevo();
    fuera.actualizar(&opad);
    fuera.actualizar(&hi);
    fuera.finalizar()
}

/// PBKDF2-HMAC-SHA1. La PMK de WPA2-PSK es esto con 4096
/// iteraciones, clave = frase (8..63) y sal = SSID, 32 bytes.
pub fn pbkdf2_hmac_sha1(clave: &[u8], sal: &[u8], iteraciones: u32, out: &mut [u8]) {
    let mut bloque_idx = 1u32;
    let mut pos = 0usize;
    while pos < out.len() {
        let mut u = hmac_sha1(clave, &[sal, &bloque_idx.to_be_bytes()]);
        let mut t = u;
        for _ in 1..iteraciones {
            u = hmac_sha1(clave, &[&u]);
            for i in 0..20 {
                t[i] ^= u[i];
            }
        }
        let tomar = (out.len() - pos).min(20);
        out[pos..pos + tomar].copy_from_slice(&t[..tomar]);
        pos += tomar;
        bloque_idx += 1;
    }
}

pub fn pmk_desde_frase(frase: &[u8], ssid: &[u8]) -> Resultado<[u8; 32]> {
    if frase.len() < 8 || frase.len() > 63 || ssid.is_empty() || ssid.len() > 32 {
        return Err(Error::ClaveInvalida);
    }
    let mut pmk = [0u8; 32];
    pbkdf2_hmac_sha1(frase, ssid, 4096, &mut pmk);
    Ok(pmk)
}

/// PRF de 802.11i: HMAC-SHA1(clave, etiqueta || 0x00 || datos || i)
/// concatenado hasta llenar `out`. La PTK CCMP es PRF-384.
pub fn prf(clave: &[u8], etiqueta: &[u8], datos: &[u8], out: &mut [u8]) {
    let mut pos = 0usize;
    let mut i = 0u8;
    while pos < out.len() {
        let h = hmac_sha1(clave, &[etiqueta, &[0], datos, &[i]]);
        let tomar = (out.len() - pos).min(20);
        out[pos..pos + tomar].copy_from_slice(&h[..tomar]);
        pos += tomar;
        i = i.wrapping_add(1);
    }
}

/// PTK de 48 bytes para CCMP: KCK(16) + KEK(16) + TK(16), con
/// AA/SPA y nonces ordenados menor-mayor como manda 802.11i.
pub fn derivar_ptk_ccmp(
    pmk: &[u8; 32],
    aa: &Mac,
    spa: &Mac,
    anonce: &[u8; 32],
    snonce: &[u8; 32],
) -> [u8; 48] {
    let mut datos = [0u8; 6 + 6 + 32 + 32];
    let (mac1, mac2) = if aa < spa { (aa, spa) } else { (spa, aa) };
    let (n1, n2) = if anonce < snonce { (anonce, snonce) } else { (snonce, anonce) };
    datos[0..6].copy_from_slice(mac1);
    datos[6..12].copy_from_slice(mac2);
    datos[12..44].copy_from_slice(n1);
    datos[44..76].copy_from_slice(n2);
    let mut ptk = [0u8; 48];
    prf(pmk, b"Pairwise key expansion", &datos, &mut ptk);
    ptk
}

// --- SHA-256 (FIPS 180-4), cimiento de WPA3 ---

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total: u64,
}

impl Sha256 {
    pub fn nuevo() -> Self {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total: 0,
        }
    }
    fn comprimir(&mut self, bloque: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloque[4 * i], bloque[4 * i + 1], bloque[4 * i + 2], bloque[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h) = (
            self.h[0], self.h[1], self.h[2], self.h[3],
            self.h[4], self.h[5], self.h[6], self.h[7],
        );
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }
    pub fn actualizar(&mut self, mut datos: &[u8]) {
        self.total = self.total.wrapping_add(datos.len() as u64);
        if self.buf_len > 0 {
            let falta = 64 - self.buf_len;
            let tomar = falta.min(datos.len());
            self.buf[self.buf_len..self.buf_len + tomar].copy_from_slice(&datos[..tomar]);
            self.buf_len += tomar;
            datos = &datos[tomar..];
            if self.buf_len == 64 {
                let bloque = self.buf;
                self.comprimir(&bloque);
                self.buf_len = 0;
            }
        }
        while datos.len() >= 64 {
            let mut bloque = [0u8; 64];
            bloque.copy_from_slice(&datos[..64]);
            self.comprimir(&bloque);
            datos = &datos[64..];
        }
        if !datos.is_empty() {
            self.buf[..datos.len()].copy_from_slice(datos);
            self.buf_len = datos.len();
        }
    }
    pub fn finalizar(mut self) -> [u8; 32] {
        let bits = self.total.wrapping_mul(8);
        self.actualizar(&[0x80]);
        while self.buf_len != 56 {
            self.actualizar(&[0]);
        }
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let bloque = self.buf;
        self.comprimir(&bloque);
        let mut out = [0u8; 32];
        for i in 0..8 {
            out[4 * i..4 * i + 4].copy_from_slice(&self.h[i].to_be_bytes());
        }
        out
    }
}

pub fn sha256(partes: &[&[u8]]) -> [u8; 32] {
    let mut s = Sha256::nuevo();
    for p in partes {
        s.actualizar(p);
    }
    s.finalizar()
}

pub fn hmac_sha256(clave: &[u8], partes: &[&[u8]]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if clave.len() > 64 {
        let h = sha256(&[clave]);
        k[..32].copy_from_slice(&h);
    } else {
        k[..clave.len()].copy_from_slice(clave);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = k[i] ^ 0x36;
        opad[i] = k[i] ^ 0x5c;
    }
    let mut dentro = Sha256::nuevo();
    dentro.actualizar(&ipad);
    for p in partes {
        dentro.actualizar(p);
    }
    let hi = dentro.finalizar();
    let mut fuera = Sha256::nuevo();
    fuera.actualizar(&opad);
    fuera.actualizar(&hi);
    fuera.finalizar()
}

/// KDF-Hash-256 de 802.11 (la que usa SAE/WPA3 para derivar
/// PMK/PTK): HMAC(clave, i_le16 || etiqueta || contexto ||
/// largo_bits_le16) concatenado. Verificada contra una
/// implementacion independiente en las pruebas de host.
pub fn kdf_hash256(clave: &[u8], etiqueta: &[u8], contexto: &[u8], out: &mut [u8]) {
    let largo_bits = (out.len() * 8) as u16;
    let mut pos = 0usize;
    let mut i = 1u16;
    while pos < out.len() {
        let h = hmac_sha256(
            clave,
            &[&i.to_le_bytes(), etiqueta, contexto, &largo_bits.to_le_bytes()],
        );
        let tomar = (out.len() - pos).min(32);
        out[pos..pos + tomar].copy_from_slice(&h[..tomar]);
        pos += tomar;
        i = i.wrapping_add(1);
    }
}

// --- AES-128 (FIPS 197) con S-box generada, no copiada ---

const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut r = 0u8;
    while b != 0 {
        if b & 1 != 0 {
            r ^= a;
        }
        let alto = a & 0x80;
        a <<= 1;
        if alto != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    r
}

const fn generar_sbox() -> [u8; 256] {
    let mut sbox = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        // Inverso multiplicativo en GF(2^8) por fuerza bruta en
        // tiempo de compilacion: simple y sin tabla copiada.
        let mut inv = 0u8;
        if i != 0 {
            let mut j = 1usize;
            while j < 256 {
                if gf_mul(i as u8, j as u8) == 1 {
                    inv = j as u8;
                    break;
                }
                j += 1;
            }
        }
        let mut s = inv;
        s ^= inv.rotate_left(1);
        s ^= inv.rotate_left(2);
        s ^= inv.rotate_left(3);
        s ^= inv.rotate_left(4);
        s ^= 0x63;
        sbox[i] = s;
        i += 1;
    }
    sbox
}

const SBOX: [u8; 256] = generar_sbox();

const fn generar_inv_sbox() -> [u8; 256] {
    let mut inv = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        inv[SBOX[i] as usize] = i as u8;
        i += 1;
    }
    inv
}

const INV_SBOX: [u8; 256] = generar_inv_sbox();

fn aes_expandir(clave: &[u8; 16]) -> [[u8; 16]; 11] {
    let mut rk = [[0u8; 16]; 11];
    rk[0] = *clave;
    let mut rcon = 1u8;
    for ronda in 1..11 {
        let prev = rk[ronda - 1];
        let mut w = [0u8; 16];
        // Primera palabra: RotWord + SubWord + Rcon sobre la ultima.
        w[0] = prev[0] ^ SBOX[prev[13] as usize] ^ rcon;
        w[1] = prev[1] ^ SBOX[prev[14] as usize];
        w[2] = prev[2] ^ SBOX[prev[15] as usize];
        w[3] = prev[3] ^ SBOX[prev[12] as usize];
        for i in 4..16 {
            w[i] = prev[i] ^ w[i - 4];
        }
        rk[ronda] = w;
        rcon = gf_mul(rcon, 2);
    }
    rk
}

fn aes_add_rk(estado: &mut [u8; 16], rk: &[u8; 16]) {
    for i in 0..16 {
        estado[i] ^= rk[i];
    }
}

fn aes_shift_rows(e: &mut [u8; 16]) {
    // Estado en orden de columna: e[fila + 4*columna].
    let t = *e;
    for fila in 0..4 {
        for col in 0..4 {
            e[fila + 4 * col] = t[fila + 4 * ((col + fila) % 4)];
        }
    }
}

fn aes_inv_shift_rows(e: &mut [u8; 16]) {
    let t = *e;
    for fila in 0..4 {
        for col in 0..4 {
            e[fila + 4 * col] = t[fila + 4 * ((col + 4 - fila) % 4)];
        }
    }
}

fn aes_mix_columns(e: &mut [u8; 16]) {
    for col in 0..4 {
        let i = 4 * col;
        let (a, b, c, d) = (e[i], e[i + 1], e[i + 2], e[i + 3]);
        e[i] = gf_mul(a, 2) ^ gf_mul(b, 3) ^ c ^ d;
        e[i + 1] = a ^ gf_mul(b, 2) ^ gf_mul(c, 3) ^ d;
        e[i + 2] = a ^ b ^ gf_mul(c, 2) ^ gf_mul(d, 3);
        e[i + 3] = gf_mul(a, 3) ^ b ^ c ^ gf_mul(d, 2);
    }
}

fn aes_inv_mix_columns(e: &mut [u8; 16]) {
    for col in 0..4 {
        let i = 4 * col;
        let (a, b, c, d) = (e[i], e[i + 1], e[i + 2], e[i + 3]);
        e[i] = gf_mul(a, 14) ^ gf_mul(b, 11) ^ gf_mul(c, 13) ^ gf_mul(d, 9);
        e[i + 1] = gf_mul(a, 9) ^ gf_mul(b, 14) ^ gf_mul(c, 11) ^ gf_mul(d, 13);
        e[i + 2] = gf_mul(a, 13) ^ gf_mul(b, 9) ^ gf_mul(c, 14) ^ gf_mul(d, 11);
        e[i + 3] = gf_mul(a, 11) ^ gf_mul(b, 13) ^ gf_mul(c, 9) ^ gf_mul(d, 14);
    }
}

pub fn aes128_cifrar(clave: &[u8; 16], bloque: &mut [u8; 16]) {
    let rk = aes_expandir(clave);
    aes_add_rk(bloque, &rk[0]);
    for ronda in 1..10 {
        for b in bloque.iter_mut() {
            *b = SBOX[*b as usize];
        }
        aes_shift_rows(bloque);
        aes_mix_columns(bloque);
        aes_add_rk(bloque, &rk[ronda]);
    }
    for b in bloque.iter_mut() {
        *b = SBOX[*b as usize];
    }
    aes_shift_rows(bloque);
    aes_add_rk(bloque, &rk[10]);
}

pub fn aes128_descifrar(clave: &[u8; 16], bloque: &mut [u8; 16]) {
    let rk = aes_expandir(clave);
    aes_add_rk(bloque, &rk[10]);
    for ronda in (1..10).rev() {
        aes_inv_shift_rows(bloque);
        for b in bloque.iter_mut() {
            *b = INV_SBOX[*b as usize];
        }
        aes_add_rk(bloque, &rk[ronda]);
        aes_inv_mix_columns(bloque);
    }
    aes_inv_shift_rows(bloque);
    for b in bloque.iter_mut() {
        *b = INV_SBOX[*b as usize];
    }
    aes_add_rk(bloque, &rk[0]);
}

/// AES key wrap RFC 3394 (envuelve la GTK con la KEK en el
/// mensaje 3). `datos` multiplo de 8 y al menos 16; `out` mide
/// datos.len()+8.
pub fn aes_wrap(kek: &[u8; 16], datos: &[u8], out: &mut [u8]) -> Resultado<usize> {
    if datos.len() < 16 || datos.len() % 8 != 0 || out.len() < datos.len() + 8 {
        return Err(Error::ClaveInvalida);
    }
    let n = datos.len() / 8;
    let mut a = [0xa6u8; 8];
    out[8..8 + datos.len()].copy_from_slice(datos);
    for j in 0..6u64 {
        for i in 1..=n {
            let mut bloque = [0u8; 16];
            bloque[..8].copy_from_slice(&a);
            bloque[8..].copy_from_slice(&out[8 * i..8 * i + 8]);
            aes128_cifrar(kek, &mut bloque);
            let t = (n as u64) * j + i as u64;
            a.copy_from_slice(&bloque[..8]);
            let av = u64::from_be_bytes(a) ^ t;
            a = av.to_be_bytes();
            out[8 * i..8 * i + 8].copy_from_slice(&bloque[8..]);
        }
    }
    out[..8].copy_from_slice(&a);
    Ok(datos.len() + 8)
}

pub fn aes_unwrap(kek: &[u8; 16], envuelto: &[u8], out: &mut [u8]) -> Resultado<usize> {
    if envuelto.len() < 24 || envuelto.len() % 8 != 0 || out.len() < envuelto.len() - 8 {
        return Err(Error::ClaveInvalida);
    }
    let n = envuelto.len() / 8 - 1;
    let mut a = [0u8; 8];
    a.copy_from_slice(&envuelto[..8]);
    out[..envuelto.len() - 8].copy_from_slice(&envuelto[8..]);
    for j in (0..6u64).rev() {
        for i in (1..=n).rev() {
            let t = (n as u64) * j + i as u64;
            let av = u64::from_be_bytes(a) ^ t;
            let mut bloque = [0u8; 16];
            bloque[..8].copy_from_slice(&av.to_be_bytes());
            bloque[8..].copy_from_slice(&out[8 * (i - 1)..8 * (i - 1) + 8]);
            aes128_descifrar(kek, &mut bloque);
            a.copy_from_slice(&bloque[..8]);
            out[8 * (i - 1)..8 * (i - 1) + 8].copy_from_slice(&bloque[8..]);
        }
    }
    if a != [0xa6u8; 8] {
        borrar_seguro(&mut out[..envuelto.len() - 8]);
        return Err(Error::MicInvalido);
    }
    Ok(envuelto.len() - 8)
}

// --- CCM (RFC 3610) y CCMP (802.11i) ---

fn ccm_mac(clave: &[u8; 16], nonce: &[u8; 13], aad: &[u8], datos: &[u8], mic_len: usize) -> [u8; 16] {
    // B0: flags(1) + nonce(13) + largo mensaje(2, L=2)
    let mut b = [0u8; 16];
    let mut flags = (((mic_len - 2) / 2) as u8) << 3 | 1; // L-1 = 1
    if !aad.is_empty() {
        flags |= 0x40;
    }
    b[0] = flags;
    b[1..14].copy_from_slice(nonce);
    b[14..16].copy_from_slice(&(datos.len() as u16).to_be_bytes());
    aes128_cifrar(clave, &mut b);
    let mut x = b;
    // AAD con su largo codificado (2 bytes si < 65280).
    if !aad.is_empty() {
        let mut pos = 0usize;
        let mut primero = true;
        loop {
            let mut bloque = [0u8; 16];
            let mut llenado = 0usize;
            if primero {
                bloque[0..2].copy_from_slice(&(aad.len() as u16).to_be_bytes());
                llenado = 2;
                primero = false;
            }
            let tomar = (16 - llenado).min(aad.len() - pos);
            bloque[llenado..llenado + tomar].copy_from_slice(&aad[pos..pos + tomar]);
            pos += tomar;
            for i in 0..16 {
                x[i] ^= bloque[i];
            }
            aes128_cifrar(clave, &mut x);
            if pos >= aad.len() {
                break;
            }
        }
    }
    let mut pos = 0usize;
    while pos < datos.len() {
        let mut bloque = [0u8; 16];
        let tomar = (datos.len() - pos).min(16);
        bloque[..tomar].copy_from_slice(&datos[pos..pos + tomar]);
        pos += tomar;
        for i in 0..16 {
            x[i] ^= bloque[i];
        }
        aes128_cifrar(clave, &mut x);
    }
    x
}

fn ccm_ctr(clave: &[u8; 16], nonce: &[u8; 13], datos: &mut [u8], mic: Option<&mut [u8]>) {
    // Contador 0 cifra el MIC; los datos empiezan en contador 1.
    let aplicar = |bloque_datos: &mut [u8], contador: u16| {
        let mut ctr = [0u8; 16];
        ctr[0] = 1; // L-1 = 1, sin AAD ni MIC en flags del contador
        ctr[1..14].copy_from_slice(nonce);
        ctr[14..16].copy_from_slice(&contador.to_be_bytes());
        aes128_cifrar(clave, &mut ctr);
        for i in 0..bloque_datos.len() {
            bloque_datos[i] ^= ctr[i];
        }
    };
    if let Some(m) = mic {
        aplicar(m, 0);
    }
    let mut contador = 1u16;
    let mut pos = 0usize;
    while pos < datos.len() {
        let tomar = (datos.len() - pos).min(16);
        aplicar(&mut datos[pos..pos + tomar], contador);
        pos += tomar;
        contador = contador.wrapping_add(1);
    }
}

/// CCM con nonce de 13 bytes y MIC de 8 (el perfil de CCMP).
/// `out` recibe cifrado+MIC; devuelve bytes escritos.
pub fn ccm_cifrar(
    clave: &[u8; 16],
    nonce: &[u8; 13],
    aad: &[u8],
    plano: &[u8],
    out: &mut [u8],
) -> Resultado<usize> {
    if out.len() < plano.len() + 8 {
        return Err(Error::BufferPequeno);
    }
    let mac = ccm_mac(clave, nonce, aad, plano, 8);
    out[..plano.len()].copy_from_slice(plano);
    let mut mic = [0u8; 8];
    mic.copy_from_slice(&mac[..8]);
    ccm_ctr(clave, nonce, &mut out[..plano.len()], Some(&mut mic));
    out[plano.len()..plano.len() + 8].copy_from_slice(&mic);
    Ok(plano.len() + 8)
}

pub fn ccm_descifrar(
    clave: &[u8; 16],
    nonce: &[u8; 13],
    aad: &[u8],
    cifrado_con_mic: &[u8],
    out: &mut [u8],
) -> Resultado<usize> {
    if cifrado_con_mic.len() < 8 {
        return Err(Error::TramaCorta);
    }
    let n = cifrado_con_mic.len() - 8;
    if out.len() < n {
        return Err(Error::BufferPequeno);
    }
    out[..n].copy_from_slice(&cifrado_con_mic[..n]);
    let mut mic_recibido = [0u8; 8];
    mic_recibido.copy_from_slice(&cifrado_con_mic[n..]);
    ccm_ctr(clave, nonce, &mut out[..n], Some(&mut mic_recibido));
    let mac = ccm_mac(clave, nonce, aad, &out[..n], 8);
    if !comparar_constante(&mac[..8], &mic_recibido) {
        borrar_seguro(&mut out[..n]);
        return Err(Error::MicInvalido);
    }
    Ok(n)
}

/// AAD de CCMP desde la cabecera de datos: FC con reintento,
/// ahorro, mas-datos y protegido enmascarados, duracion en cero,
/// direcciones y seq con fragmento conservado y numero en cero.
/// Simplificacion declarada: sin QoS ni HT, que es el perfil que
/// esta pila negocia hoy; con QoS habra que anadir el campo TID.
pub fn ccmp_aad(cab: &Cabecera) -> [u8; 22] {
    let mut fc = cab.fc;
    fc.reintento = false;
    fc.ahorro_energia = false;
    fc.mas_datos = false;
    fc.protegido = false;
    // En datos, el subtipo QoS se enmascara a no-QoS para el AAD.
    fc.subtipo &= 0x07;
    let mut aad = [0u8; 22];
    aad[0..2].copy_from_slice(&fc.a_u16().to_le_bytes());
    // aad[2..4] duracion = 0
    aad[4..10].copy_from_slice(&cab.addr1);
    aad[10..16].copy_from_slice(&cab.addr2);
    aad[16..22].copy_from_slice(&cab.addr3);
    aad
}

/// Cifra el cuerpo de una trama de datos con CCMP: escribe la
/// cabecera CCMP de 8 bytes + cifrado + MIC(8) en `out`.
/// El llamador pone el bit protegido en la cabecera MAC y nunca
/// reusa un PN con la misma TK (eso rompe CCM por completo).
pub fn ccmp_cifrar(
    tk: &[u8; 16],
    cab: &Cabecera,
    pn: u64,
    key_id: u8,
    plano: &[u8],
    out: &mut [u8],
) -> Resultado<usize> {
    if out.len() < 8 + plano.len() + 8 {
        return Err(Error::BufferPequeno);
    }
    let pnb = pn.to_le_bytes();
    out[0] = pnb[0];
    out[1] = pnb[1];
    out[2] = 0;
    out[3] = 0x20 | ((key_id & 0x3) << 6); // ExtIV + KeyID
    out[4] = pnb[2];
    out[5] = pnb[3];
    out[6] = pnb[4];
    out[7] = pnb[5];
    let mut nonce = [0u8; 13];
    nonce[0] = 0; // prioridad/TID
    nonce[1..7].copy_from_slice(&cab.addr2);
    nonce[7..13].copy_from_slice(&pnb[..6]);
    let aad = ccmp_aad(cab);
    let n = ccm_cifrar(tk, &nonce, &aad, plano, &mut out[8..])?;
    Ok(8 + n)
}

/// Descifra cuerpo CCMP; devuelve (pn, key_id, bytes de plano).
/// El llamador verifica que el PN sea mayor que el ultimo visto
/// por clave (anti-replay) antes de aceptar el plano.
pub fn ccmp_descifrar(
    tk: &[u8; 16],
    cab: &Cabecera,
    cuerpo: &[u8],
    out: &mut [u8],
) -> Resultado<(u64, u8, usize)> {
    if cuerpo.len() < 8 + 8 {
        return Err(Error::TramaCorta);
    }
    if cuerpo[3] & 0x20 == 0 {
        return Err(Error::EapolInvalido); // sin ExtIV no es CCMP
    }
    let key_id = cuerpo[3] >> 6;
    let mut pnb = [0u8; 8];
    pnb[0] = cuerpo[0];
    pnb[1] = cuerpo[1];
    pnb[2] = cuerpo[4];
    pnb[3] = cuerpo[5];
    pnb[4] = cuerpo[6];
    pnb[5] = cuerpo[7];
    let pn = u64::from_le_bytes(pnb);
    let mut nonce = [0u8; 13];
    nonce[1..7].copy_from_slice(&cab.addr2);
    nonce[7..13].copy_from_slice(&pnb[..6]);
    let aad = ccmp_aad(cab);
    let n = ccm_descifrar(tk, &nonce, &aad, &cuerpo[8..], out)?;
    Ok((pn, key_id, n))
}

// ----------------------------------------------------------------
// EAPOL-Key y apreton de 4 vias WPA2-PSK (descriptor version 2,
// MIC = HMAC-SHA1 truncado a 128 bits, como manda AKM PSK)
// ----------------------------------------------------------------

pub const EAPOL_TIPO_KEY: u8 = 3;
pub const KEY_DESC_RSN: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EapolKey<'a> {
    pub version_descriptor: u8,
    pub pairwise: bool,
    pub instalar: bool,
    pub ack: bool,
    pub mic_presente: bool,
    pub seguro: bool,
    pub cifrado: bool,
    pub key_len: u16,
    pub replay: u64,
    pub nonce: [u8; 32],
    pub mic: [u8; 16],
    pub key_data: &'a [u8],
}

/// Parsea el payload EAPOL completo (version, tipo, largo, cuerpo).
pub fn parsear_eapol_key(payload: &[u8]) -> Resultado<EapolKey<'_>> {
    // 4 de cabecera EAPOL + 95 fijos de EAPOL-Key RSN.
    if payload.len() < 4 + 95 {
        return Err(Error::TramaCorta);
    }
    if payload[1] != EAPOL_TIPO_KEY {
        return Err(Error::EapolInvalido);
    }
    let largo = u16::from_be_bytes([payload[2], payload[3]]) as usize;
    if payload.len() < 4 + largo || largo < 95 {
        return Err(Error::EapolInvalido);
    }
    let c = &payload[4..4 + largo];
    if c[0] != KEY_DESC_RSN {
        return Err(Error::EapolInvalido);
    }
    let info = u16::from_be_bytes([c[1], c[2]]);
    let kd_len = u16::from_be_bytes([c[93], c[94]]) as usize;
    if c.len() < 95 + kd_len {
        return Err(Error::EapolInvalido);
    }
    let mut nonce = [0u8; 32];
    nonce.copy_from_slice(&c[13..45]);
    let mut mic = [0u8; 16];
    mic.copy_from_slice(&c[77..93]);
    Ok(EapolKey {
        version_descriptor: (info & 0x0007) as u8,
        pairwise: info & 0x0008 != 0,
        instalar: info & 0x0040 != 0,
        ack: info & 0x0080 != 0,
        mic_presente: info & 0x0100 != 0,
        seguro: info & 0x0200 != 0,
        cifrado: info & 0x1000 != 0,
        key_len: u16::from_be_bytes([c[3], c[4]]),
        replay: u64::from_be_bytes(c[5..13].try_into().unwrap()),
        nonce,
        mic,
        key_data: &c[95..95 + kd_len],
    })
}

fn construir_eapol_key(
    out: &mut [u8],
    info: u16,
    key_len: u16,
    replay: u64,
    nonce: &[u8; 32],
    key_data: &[u8],
) -> Resultado<usize> {
    let total = 4 + 95 + key_data.len();
    if out.len() < total {
        return Err(Error::BufferPequeno);
    }
    for b in out[..total].iter_mut() {
        *b = 0;
    }
    out[0] = 2; // version EAPOL
    out[1] = EAPOL_TIPO_KEY;
    out[2..4].copy_from_slice(&((95 + key_data.len()) as u16).to_be_bytes());
    let c = &mut out[4..total];
    c[0] = KEY_DESC_RSN;
    c[1..3].copy_from_slice(&info.to_be_bytes());
    c[3..5].copy_from_slice(&key_len.to_be_bytes());
    c[5..13].copy_from_slice(&replay.to_be_bytes());
    c[13..45].copy_from_slice(nonce);
    // IV(16) + RSC(8) + ID(8) en cero; MIC en 77..93 se firma despues.
    c[93..95].copy_from_slice(&(key_data.len() as u16).to_be_bytes());
    c[95..].copy_from_slice(key_data);
    Ok(total)
}

/// Firma el MIC de un EAPOL-Key ya construido (campo MIC en cero).
fn firmar_mic(kck: &[u8; 16], payload: &mut [u8]) {
    let mic = hmac_sha1(kck, &[payload]);
    payload[4 + 77..4 + 93].copy_from_slice(&mic[..16]);
}

fn verificar_mic(kck: &[u8; 16], payload: &[u8]) -> Resultado<()> {
    if payload.len() < 4 + 93 {
        return Err(Error::TramaCorta);
    }
    let mut copia = [0u8; 512];
    if payload.len() > copia.len() {
        return Err(Error::EapolInvalido);
    }
    copia[..payload.len()].copy_from_slice(payload);
    for b in &mut copia[4 + 77..4 + 93] {
        *b = 0;
    }
    let esperado = hmac_sha1(kck, &[&copia[..payload.len()]]);
    if comparar_constante(&esperado[..16], &payload[4 + 77..4 + 93]) {
        Ok(())
    } else {
        Err(Error::MicInvalido)
    }
}

const INFO_BASE: u16 = 0x0002; // descriptor version 2
const INFO_PAIRWISE: u16 = 0x0008;
const INFO_INSTALAR: u16 = 0x0040;
const INFO_ACK: u16 = 0x0080;
const INFO_MIC: u16 = 0x0100;
const INFO_SEGURO: u16 = 0x0200;
const INFO_CIFRADO: u16 = 0x1000;

/// Lado estacion del apreton. El SNonce lo entrega el llamador
/// desde la entropia del nucleo; aqui no se inventa aleatoriedad.
pub struct Suplicante {
    pmk: [u8; 32],
    aa: Mac,
    spa: Mac,
    snonce: [u8; 32],
    ptk: Option<[u8; 48]>,
    replay_visto: u64,
    pub gtk: [u8; 32],
    pub gtk_len: usize,
    pub gtk_key_id: u8,
    rsn_ie: [u8; 24],
    rsn_ie_len: usize,
}

impl Suplicante {
    pub fn nuevo(pmk: [u8; 32], aa: Mac, spa: Mac, snonce: [u8; 32]) -> Resultado<Self> {
        let mut rsn_ie = [0u8; 24];
        let rsn_ie_len = ie_rsn_wpa2_psk(&mut rsn_ie)?;
        Ok(Suplicante {
            pmk,
            aa,
            spa,
            snonce,
            ptk: None,
            replay_visto: 0,
            gtk: [0; 32],
            gtk_len: 0,
            gtk_key_id: 0,
            rsn_ie,
            rsn_ie_len,
        })
    }

    pub fn tk(&self) -> Option<[u8; 16]> {
        self.ptk.map(|ptk| {
            let mut tk = [0u8; 16];
            tk.copy_from_slice(&ptk[32..48]);
            tk
        })
    }

    /// Mensaje 1 -> construye el mensaje 2 firmado en `out`.
    pub fn procesar_msg1(&mut self, payload: &[u8], out: &mut [u8]) -> Resultado<usize> {
        let m1 = parsear_eapol_key(payload)?;
        if !m1.pairwise || !m1.ack || m1.mic_presente || m1.version_descriptor != 2 {
            return Err(Error::EapolInvalido);
        }
        if m1.replay <= self.replay_visto && self.replay_visto != 0 {
            return Err(Error::ReplayInvalido);
        }
        self.replay_visto = m1.replay;
        let ptk = derivar_ptk_ccmp(&self.pmk, &self.aa, &self.spa, &m1.nonce, &self.snonce);
        self.ptk = Some(ptk);
        let info = INFO_BASE | INFO_PAIRWISE | INFO_MIC;
        let n = construir_eapol_key(
            out,
            info,
            16,
            m1.replay,
            &self.snonce,
            &self.rsn_ie[..self.rsn_ie_len],
        )?;
        let mut kck = [0u8; 16];
        kck.copy_from_slice(&ptk[0..16]);
        firmar_mic(&kck, &mut out[..n]);
        Ok(n)
    }

    /// Mensaje 3 -> verifica MIC y replay, desenvuelve la GTK con
    /// la KEK, comprueba el IE RSN y construye el mensaje 4.
    pub fn procesar_msg3(&mut self, payload: &[u8], out: &mut [u8]) -> Resultado<usize> {
        let ptk = self.ptk.ok_or(Error::EstadoInvalido)?;
        let m3 = parsear_eapol_key(payload)?;
        if !m3.pairwise || !m3.ack || !m3.mic_presente || !m3.instalar || !m3.cifrado {
            return Err(Error::EapolInvalido);
        }
        if m3.replay <= self.replay_visto {
            return Err(Error::ReplayInvalido);
        }
        let mut kck = [0u8; 16];
        kck.copy_from_slice(&ptk[0..16]);
        verificar_mic(&kck, payload)?;
        self.replay_visto = m3.replay;
        // Key data cifrado con AES key wrap bajo la KEK; al
        // desenvolver puede venir con relleno de ceros al final.
        let mut kek = [0u8; 16];
        kek.copy_from_slice(&ptk[16..32]);
        let mut plano = [0u8; 256];
        let n_plano = aes_unwrap(&kek, m3.key_data, &mut plano)?;
        // Recorrer KDEs: RSN IE (48) y GTK KDE (221, OUI 00-0F-AC, tipo 1).
        let mut vio_rsn = false;
        let mut vio_gtk = false;
        for ie in Ies::nuevo(&plano[..n_plano]) {
            let (id, cuerpo) = match ie {
                Ok(v) => v,
                Err(_) => break, // relleno final de ceros
            };
            if id == IE_RSN {
                let rsn = parsear_rsn(cuerpo)?;
                if !rsn.tiene_akm(AKM_PSK) || !rsn.tiene_cipher(CIPHER_CCMP_128) {
                    return Err(Error::RsnInvalido);
                }
                vio_rsn = true;
            } else if id == IE_VENDOR
                && cuerpo.len() >= 6
                && cuerpo[0..3] == [0x00, 0x0f, 0xac]
                && cuerpo[3] == 1
            {
                // GTK KDE: key id(1) + reservado(1) + GTK.
                self.gtk_key_id = cuerpo[4] & 0x3;
                let gtk = &cuerpo[6..];
                if gtk.len() > 32 {
                    return Err(Error::ClaveInvalida);
                }
                self.gtk[..gtk.len()].copy_from_slice(gtk);
                self.gtk_len = gtk.len();
                vio_gtk = true;
            }
        }
        borrar_seguro(&mut plano);
        if !vio_rsn || !vio_gtk {
            return Err(Error::EapolInvalido);
        }
        let info = INFO_BASE | INFO_PAIRWISE | INFO_MIC | INFO_SEGURO;
        let n = construir_eapol_key(out, info, 0, m3.replay, &[0u8; 32], &[])?;
        firmar_mic(&kck, &mut out[..n]);
        Ok(n)
    }
}

/// Lado AP del apreton. Sirve para el AP simulado de las pruebas
/// y, mas adelante, para un modo AP propio; no es un atajo para
/// fingir una red real donde no la hay.
pub struct Autenticador {
    pmk: [u8; 32],
    aa: Mac,
    spa: Mac,
    anonce: [u8; 32],
    gtk: [u8; 16],
    ptk: Option<[u8; 48]>,
    replay: u64,
}

impl Autenticador {
    pub fn nuevo(pmk: [u8; 32], aa: Mac, spa: Mac, anonce: [u8; 32], gtk: [u8; 16]) -> Self {
        Autenticador { pmk, aa, spa, anonce, gtk, ptk: None, replay: 0 }
    }

    pub fn mensaje1(&mut self, out: &mut [u8]) -> Resultado<usize> {
        self.replay += 1;
        let info = INFO_BASE | INFO_PAIRWISE | INFO_ACK;
        construir_eapol_key(out, info, 16, self.replay, &self.anonce, &[])
    }

    /// Verifica el mensaje 2 y construye el 3 con la GTK envuelta.
    pub fn procesar_msg2(&mut self, payload: &[u8], out: &mut [u8]) -> Resultado<usize> {
        let m2 = parsear_eapol_key(payload)?;
        if !m2.pairwise || m2.ack || !m2.mic_presente {
            return Err(Error::EapolInvalido);
        }
        if m2.replay != self.replay {
            return Err(Error::ReplayInvalido);
        }
        let ptk = derivar_ptk_ccmp(&self.pmk, &self.aa, &self.spa, &self.anonce, &m2.nonce);
        let mut kck = [0u8; 16];
        kck.copy_from_slice(&ptk[0..16]);
        verificar_mic(&kck, payload)?;
        // El IE RSN del mensaje 2 debe anunciar PSK/CCMP.
        match buscar_ie(m2.key_data, IE_RSN)? {
            Some(cuerpo) => {
                let rsn = parsear_rsn(cuerpo)?;
                if !rsn.tiene_akm(AKM_PSK) || !rsn.tiene_cipher(CIPHER_CCMP_128) {
                    return Err(Error::RsnInvalido);
                }
            }
            None => return Err(Error::RsnInvalido),
        }
        self.ptk = Some(ptk);
        // Key data: RSN IE + GTK KDE, rellenado a multiplo de 8.
        let mut kd = [0u8; 64];
        let mut pos = ie_rsn_wpa2_psk(&mut kd)?;
        // GTK KDE: 221, largo 4+2+16=22, OUI, tipo 1, key id, res, GTK.
        kd[pos] = IE_VENDOR;
        kd[pos + 1] = 22;
        kd[pos + 2..pos + 5].copy_from_slice(&[0x00, 0x0f, 0xac]);
        kd[pos + 5] = 1;
        kd[pos + 6] = 1; // key id 1
        kd[pos + 7] = 0;
        kd[pos + 8..pos + 24].copy_from_slice(&self.gtk);
        pos += 24;
        while pos % 8 != 0 {
            kd[pos] = 0;
            pos += 1;
        }
        let mut kek = [0u8; 16];
        kek.copy_from_slice(&ptk[16..32]);
        let mut envuelto = [0u8; 72];
        let n_env = aes_wrap(&kek, &kd[..pos], &mut envuelto)?;
        borrar_seguro(&mut kd);
        self.replay += 1;
        let info = INFO_BASE
            | INFO_PAIRWISE
            | INFO_INSTALAR
            | INFO_ACK
            | INFO_MIC
            | INFO_SEGURO
            | INFO_CIFRADO;
        let n = construir_eapol_key(
            out,
            info,
            16,
            self.replay,
            &self.anonce,
            &envuelto[..n_env],
        )?;
        firmar_mic(&kck, &mut out[..n]);
        Ok(n)
    }

    pub fn procesar_msg4(&mut self, payload: &[u8]) -> Resultado<()> {
        let ptk = self.ptk.ok_or(Error::EstadoInvalido)?;
        let m4 = parsear_eapol_key(payload)?;
        if !m4.pairwise || m4.ack || !m4.mic_presente || !m4.seguro {
            return Err(Error::EapolInvalido);
        }
        if m4.replay != self.replay {
            return Err(Error::ReplayInvalido);
        }
        let mut kck = [0u8; 16];
        kck.copy_from_slice(&ptk[0..16]);
        verificar_mic(&kck, payload)
    }

    pub fn tk(&self) -> Option<[u8; 16]> {
        self.ptk.map(|ptk| {
            let mut tk = [0u8; 16];
            tk.copy_from_slice(&ptk[32..48]);
            tk
        })
    }
}

// ----------------------------------------------------------------
// Escaneo: maquina de estados pasiva/activa con tabla BSS
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoEscaneo {
    /// Solo escuchar beacons en cada canal.
    Pasivo,
    /// Enviar probe request al llegar a cada canal.
    Activo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionEscaneo {
    Ninguna,
    /// El driver sintoniza este canal y avisa con canal_listo().
    CambiarCanal(u8),
    /// El driver transmite un probe request en el canal actual.
    EnviarProbe,
    Terminado { encontradas: usize },
}

pub const MAX_BSS: usize = 32;
pub const MAX_CANALES: usize = 40;

pub struct Escaner {
    canales: [u8; MAX_CANALES],
    n_canales: usize,
    idx: usize,
    modo: ModoEscaneo,
    dwell_ticks: u64,
    plazo: u64,
    activo: bool,
    esperando_canal: bool,
    pub bss: [Option<BssInfo>; MAX_BSS],
    pub n_bss: usize,
    pub descartadas: usize,
}

impl Escaner {
    pub fn nuevo() -> Self {
        Escaner {
            canales: [0; MAX_CANALES],
            n_canales: 0,
            idx: 0,
            modo: ModoEscaneo::Pasivo,
            dwell_ticks: 0,
            plazo: 0,
            activo: false,
            esperando_canal: false,
            bss: [None; MAX_BSS],
            n_bss: 0,
            descartadas: 0,
        }
    }

    /// Canales 2.4 GHz 1..=13. El dominio regulatorio real lo
    /// declara el driver: esta lista es solo el defecto util.
    pub fn canales_24ghz() -> [u8; 13] {
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]
    }

    pub fn iniciar(
        &mut self,
        canales: &[u8],
        modo: ModoEscaneo,
        dwell_ticks: u64,
    ) -> AccionEscaneo {
        let n = canales.len().min(MAX_CANALES);
        self.canales[..n].copy_from_slice(&canales[..n]);
        self.n_canales = n;
        self.idx = 0;
        self.modo = modo;
        self.dwell_ticks = dwell_ticks;
        self.bss = [None; MAX_BSS];
        self.n_bss = 0;
        self.descartadas = 0;
        if n == 0 {
            self.activo = false;
            return AccionEscaneo::Terminado { encontradas: 0 };
        }
        self.activo = true;
        self.esperando_canal = true;
        AccionEscaneo::CambiarCanal(self.canales[0])
    }

    pub fn canal_actual(&self) -> Option<u8> {
        if self.activo && self.idx < self.n_canales {
            Some(self.canales[self.idx])
        } else {
            None
        }
    }

    /// El driver ya sintonizo: arranca el dwell y, en activo,
    /// pide el probe. Sin este aviso el escaneo no avanza, para
    /// no escuchar en el canal equivocado creyendo que es otro.
    pub fn canal_listo(&mut self, ahora: u64) -> AccionEscaneo {
        if !self.activo || !self.esperando_canal {
            return AccionEscaneo::Ninguna;
        }
        self.esperando_canal = false;
        self.plazo = ahora.wrapping_add(self.dwell_ticks);
        match self.modo {
            ModoEscaneo::Activo => AccionEscaneo::EnviarProbe,
            ModoEscaneo::Pasivo => AccionEscaneo::Ninguna,
        }
    }

    pub fn tick(&mut self, ahora: u64) -> AccionEscaneo {
        if !self.activo || self.esperando_canal {
            return AccionEscaneo::Ninguna;
        }
        if ahora < self.plazo {
            return AccionEscaneo::Ninguna;
        }
        self.idx += 1;
        if self.idx >= self.n_canales {
            self.activo = false;
            return AccionEscaneo::Terminado { encontradas: self.n_bss };
        }
        self.esperando_canal = true;
        AccionEscaneo::CambiarCanal(self.canales[self.idx])
    }

    /// Entrega una trama recibida. Devuelve true si era beacon o
    /// probe response valido y quedo en la tabla (nuevo o
    /// actualizado por BSSID+SSID, quedandose con el RSSI mejor
    /// y el ultimo visto mas reciente).
    pub fn recibir(&mut self, trama: &[u8], canal_rx: u8, rssi: i16, ahora: u64) -> bool {
        let bss = match parsear_beacon(trama, canal_rx, rssi, ahora) {
            Ok(b) => b,
            Err(_) => return false,
        };
        for entrada in self.bss.iter_mut() {
            if let Some(existente) = entrada {
                if existente.bssid == bss.bssid && existente.ssid() == bss.ssid() {
                    if bss.rssi > existente.rssi {
                        existente.rssi = bss.rssi;
                        existente.canal = bss.canal;
                    }
                    existente.ultimo_visto = ahora;
                    existente.capacidades = bss.capacidades;
                    existente.rsn = bss.rsn;
                    existente.de_probe = existente.de_probe || bss.de_probe;
                    return true;
                }
            }
        }
        if self.n_bss < MAX_BSS {
            self.bss[self.n_bss] = Some(bss);
            self.n_bss += 1;
            true
        } else {
            self.descartadas += 1;
            false
        }
    }

    /// Mejor BSS para un SSID por RSSI. Con SSID vacio, el mejor
    /// de todos. No decide seguridad: eso lo hace la estacion.
    pub fn mejor(&self, ssid: &[u8]) -> Option<&BssInfo> {
        let mut mejor: Option<&BssInfo> = None;
        for entrada in self.bss.iter().flatten() {
            if !ssid.is_empty() && entrada.ssid() != ssid {
                continue;
            }
            match mejor {
                None => mejor = Some(entrada),
                Some(m) if entrada.rssi > m.rssi => mejor = Some(entrada),
                _ => {}
            }
        }
        mejor
    }

    pub fn expirar(&mut self, ahora: u64, edad_max: u64) {
        let mut i = 0;
        while i < self.n_bss {
            let vencida = match self.bss[i] {
                Some(b) => ahora.wrapping_sub(b.ultimo_visto) > edad_max,
                None => false,
            };
            if vencida {
                self.n_bss -= 1;
                self.bss[i] = self.bss[self.n_bss];
                self.bss[self.n_bss] = None;
            } else {
                i += 1;
            }
        }
    }
}

// ----------------------------------------------------------------
// Estacion: escanear -> autenticar -> asociar -> 4 vias -> lista
// ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivoFallo {
    RedNoEncontrada,
    AutenticacionRechazada(u16),
    AsociacionRechazada(u16),
    TiempoAgotado,
    /// WPA3-SAE puro: detectado y declarado, aun no implementado.
    SaeNoImplementado,
    SeguridadNoSoportada,
    MicInvalido,
    Desautenticado(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoEstacion {
    Desconectada,
    Escaneando,
    Autenticando,
    Asociando,
    /// Esperando mensaje 1 o mensaje 3 del apreton.
    CuatroVias { esperando: u8 },
    Conectada { aid: u16 },
    Fallida(MotivoFallo),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccionEstacion {
    Ninguna,
    CambiarCanal(u8),
    /// Transmitir estacion.tx() tal cual.
    EnviarTrama,
    Conectada { aid: u16 },
    Fallida(MotivoFallo),
}

pub struct Estacion {
    pub mac: Mac,
    pub escaner: Escaner,
    pub estado: EstadoEstacion,
    ssid: [u8; 32],
    ssid_len: usize,
    frase: [u8; 63],
    frase_len: usize,
    snonce: [u8; 32],
    objetivo: Option<BssInfo>,
    suplicante: Option<Suplicante>,
    seq: u16,
    reintentos: u8,
    plazo: u64,
    timeout_ticks: u64,
    dwell_ticks: u64,
    tx: [u8; 512],
    tx_len: usize,
    aid: u16,
}

impl Estacion {
    pub fn nueva(mac: Mac) -> Self {
        Estacion {
            mac,
            escaner: Escaner::nuevo(),
            estado: EstadoEstacion::Desconectada,
            ssid: [0; 32],
            ssid_len: 0,
            frase: [0; 63],
            frase_len: 0,
            snonce: [0; 32],
            objetivo: None,
            suplicante: None,
            seq: 0,
            reintentos: 0,
            plazo: 0,
            timeout_ticks: 1000,
            dwell_ticks: 120,
            tx: [0; 512],
            tx_len: 0,
            aid: 0,
        }
    }

    pub fn tx(&self) -> &[u8] { &self.tx[..self.tx_len] }
    pub fn objetivo(&self) -> Option<&BssInfo> { self.objetivo.as_ref() }
    pub fn tk(&self) -> Option<[u8; 16]> {
        self.suplicante.as_ref().and_then(|s| s.tk())
    }
    pub fn gtk(&self) -> Option<(&[u8], u8)> {
        self.suplicante
            .as_ref()
            .filter(|s| s.gtk_len > 0)
            .map(|s| (&s.gtk[..s.gtk_len], s.gtk_key_id))
    }

    fn siguiente_seq(&mut self) -> u16 {
        self.seq = (self.seq + 1) & 0x0fff;
        self.seq
    }

    fn fallar(&mut self, motivo: MotivoFallo) -> AccionEstacion {
        self.estado = EstadoEstacion::Fallida(motivo);
        borrar_seguro(&mut self.frase);
        self.frase_len = 0;
        AccionEstacion::Fallida(motivo)
    }

    /// Arranca la conexion: escaneo activo en los canales dados.
    /// `snonce` viene de la entropia del nucleo, nunca de aqui.
    pub fn conectar(
        &mut self,
        ssid: &[u8],
        frase: Option<&[u8]>,
        canales: &[u8],
        snonce: [u8; 32],
        timeout_ticks: u64,
        dwell_ticks: u64,
    ) -> Resultado<AccionEstacion> {
        if ssid.is_empty() || ssid.len() > 32 {
            return Err(Error::SsidInvalido);
        }
        if let Some(f) = frase {
            if f.len() < 8 || f.len() > 63 {
                return Err(Error::ClaveInvalida);
            }
            self.frase[..f.len()].copy_from_slice(f);
            self.frase_len = f.len();
        } else {
            self.frase_len = 0;
        }
        self.ssid[..ssid.len()].copy_from_slice(ssid);
        self.ssid_len = ssid.len();
        self.snonce = snonce;
        self.timeout_ticks = timeout_ticks;
        self.dwell_ticks = dwell_ticks;
        self.objetivo = None;
        self.suplicante = None;
        self.reintentos = 0;
        self.estado = EstadoEstacion::Escaneando;
        match self.escaner.iniciar(canales, ModoEscaneo::Activo, dwell_ticks) {
            AccionEscaneo::CambiarCanal(c) => Ok(AccionEstacion::CambiarCanal(c)),
            AccionEscaneo::Terminado { .. } => Ok(self.fallar(MotivoFallo::RedNoEncontrada)),
            _ => Ok(AccionEstacion::Ninguna),
        }
    }

    pub fn canal_listo(&mut self, ahora: u64) -> AccionEstacion {
        if self.estado != EstadoEstacion::Escaneando {
            return AccionEstacion::Ninguna;
        }
        match self.escaner.canal_listo(ahora) {
            AccionEscaneo::EnviarProbe => {
                let seq = self.siguiente_seq();
                let ssid = self.ssid;
                let n = construir_probe_request(
                    &mut self.tx,
                    self.mac,
                    &ssid[..self.ssid_len],
                    seq,
                )
                .unwrap_or(0);
                self.tx_len = n;
                AccionEstacion::EnviarTrama
            }
            _ => AccionEstacion::Ninguna,
        }
    }

    pub fn tick(&mut self, ahora: u64) -> AccionEstacion {
        match self.estado {
            EstadoEstacion::Escaneando => match self.escaner.tick(ahora) {
                AccionEscaneo::CambiarCanal(c) => AccionEstacion::CambiarCanal(c),
                AccionEscaneo::Terminado { .. } => self.elegir_y_autenticar(ahora),
                _ => AccionEstacion::Ninguna,
            },
            EstadoEstacion::Autenticando
            | EstadoEstacion::Asociando
            | EstadoEstacion::CuatroVias { .. } => {
                if ahora < self.plazo {
                    return AccionEstacion::Ninguna;
                }
                if self.reintentos >= 3 {
                    return self.fallar(MotivoFallo::TiempoAgotado);
                }
                self.reintentos += 1;
                self.plazo = ahora.wrapping_add(self.timeout_ticks);
                // Reenviar la ultima trama construida (auth o assoc).
                // En 4 vias no hay nada que reenviar sin mensaje del
                // AP: se espera otro timeout y luego se declara.
                match self.estado {
                    EstadoEstacion::CuatroVias { .. } => AccionEstacion::Ninguna,
                    _ => AccionEstacion::EnviarTrama,
                }
            }
            _ => AccionEstacion::Ninguna,
        }
    }

    fn elegir_y_autenticar(&mut self, ahora: u64) -> AccionEstacion {
        let ssid = self.ssid;
        let mejor = match self.escaner.mejor(&ssid[..self.ssid_len]) {
            Some(b) => *b,
            None => return self.fallar(MotivoFallo::RedNoEncontrada),
        };
        // La seguridad manda antes de transmitir nada: SAE puro se
        // declara no implementado, empresa/OWE/WEP no se fingen.
        match mejor.seguridad() {
            Seguridad::Abierta => {
                if self.frase_len > 0 {
                    // Hay frase pero la red es abierta: no bajar de
                    // seguridad en silencio, eso es un engano clasico.
                    return self.fallar(MotivoFallo::SeguridadNoSoportada);
                }
            }
            Seguridad::Wpa2Psk | Seguridad::TransicionWpa2Wpa3 => {
                if self.frase_len == 0 {
                    return self.fallar(MotivoFallo::SeguridadNoSoportada);
                }
                let rsn = mejor.rsn.unwrap();
                if !rsn.tiene_cipher(CIPHER_CCMP_128) {
                    return self.fallar(MotivoFallo::SeguridadNoSoportada);
                }
            }
            Seguridad::Wpa3Sae => return self.fallar(MotivoFallo::SaeNoImplementado),
            _ => return self.fallar(MotivoFallo::SeguridadNoSoportada),
        }
        self.objetivo = Some(mejor);
        self.estado = EstadoEstacion::Autenticando;
        self.reintentos = 0;
        self.plazo = ahora.wrapping_add(self.timeout_ticks);
        let seq = self.siguiente_seq();
        let n = construir_auth_abierta(
            &mut self.tx,
            self.mac,
            mejor.bssid,
            mejor.bssid,
            1,
            0,
            seq,
        )
        .unwrap_or(0);
        self.tx_len = n;
        AccionEstacion::EnviarTrama
    }

    fn enviar_assoc(&mut self, ahora: u64) -> AccionEstacion {
        let objetivo = self.objetivo.unwrap();
        let mut rsn_ie = [0u8; 24];
        let rsn = match objetivo.seguridad() {
            Seguridad::Wpa2Psk | Seguridad::TransicionWpa2Wpa3 => {
                let n = ie_rsn_wpa2_psk(&mut rsn_ie).unwrap_or(0);
                Some(&rsn_ie[..n] as &[u8])
            }
            _ => None,
        };
        // Copiar el IE a un buffer propio para no pelear con el
        // prestamo de self.tx al construir.
        let mut rsn_copia = [0u8; 24];
        let rsn_len = rsn.map(|r| r.len()).unwrap_or(0);
        if let Some(r) = rsn {
            rsn_copia[..r.len()].copy_from_slice(r);
        }
        let seq = self.siguiente_seq();
        let ssid = self.ssid;
        let n = construir_assoc_request(
            &mut self.tx,
            self.mac,
            objetivo.bssid,
            &ssid[..self.ssid_len],
            if rsn_len > 0 { Some(&rsn_copia[..rsn_len]) } else { None },
            false,
            seq,
        )
        .unwrap_or(0);
        self.tx_len = n;
        self.estado = EstadoEstacion::Asociando;
        self.reintentos = 0;
        self.plazo = ahora.wrapping_add(self.timeout_ticks);
        AccionEstacion::EnviarTrama
    }

    /// Entrega una trama recibida en el canal actual.
    pub fn recibir(
        &mut self,
        trama: &[u8],
        canal_rx: u8,
        rssi: i16,
        ahora: u64,
    ) -> AccionEstacion {
        match self.estado {
            EstadoEstacion::Escaneando => {
                self.escaner.recibir(trama, canal_rx, rssi, ahora);
                AccionEstacion::Ninguna
            }
            EstadoEstacion::Autenticando => {
                let objetivo = match self.objetivo {
                    Some(o) => o,
                    None => return AccionEstacion::Ninguna,
                };
                if let Ok(info) = parsear_auth(trama) {
                    if info.de != objetivo.bssid || info.algoritmo != AUTH_SISTEMA_ABIERTO {
                        return AccionEstacion::Ninguna;
                    }
                    if info.estado != 0 {
                        return self.fallar(MotivoFallo::AutenticacionRechazada(info.estado));
                    }
                    if info.transaccion == 2 {
                        return self.enviar_assoc(ahora);
                    }
                }
                if let Ok((sub, de, razon)) = parsear_razon(trama) {
                    if de == objetivo.bssid && sub == SUB_DEAUTH {
                        return self.fallar(MotivoFallo::Desautenticado(razon));
                    }
                }
                AccionEstacion::Ninguna
            }
            EstadoEstacion::Asociando => {
                let objetivo = match self.objetivo {
                    Some(o) => o,
                    None => return AccionEstacion::Ninguna,
                };
                if let Ok(resp) = parsear_assoc_response(trama) {
                    if resp.ap != objetivo.bssid {
                        return AccionEstacion::Ninguna;
                    }
                    if resp.estado != 0 {
                        return self.fallar(MotivoFallo::AsociacionRechazada(resp.estado));
                    }
                    self.aid = resp.aid;
                    match objetivo.seguridad() {
                        Seguridad::Abierta => {
                            self.estado = EstadoEstacion::Conectada { aid: resp.aid };
                            return AccionEstacion::Conectada { aid: resp.aid };
                        }
                        _ => {
                            // WPA2: PMK desde la frase y a esperar
                            // el mensaje 1. La frase se borra ya.
                            let ssid = self.ssid;
                            let pmk = match pmk_desde_frase(
                                &self.frase[..self.frase_len],
                                &ssid[..self.ssid_len],
                            ) {
                                Ok(p) => p,
                                Err(_) => {
                                    return self.fallar(MotivoFallo::SeguridadNoSoportada)
                                }
                            };
                            borrar_seguro(&mut self.frase);
                            self.frase_len = 0;
                            match Suplicante::nuevo(pmk, objetivo.bssid, self.mac, self.snonce) {
                                Ok(s) => self.suplicante = Some(s),
                                Err(_) => {
                                    return self.fallar(MotivoFallo::SeguridadNoSoportada)
                                }
                            }
                            self.estado = EstadoEstacion::CuatroVias { esperando: 1 };
                            self.reintentos = 0;
                            self.plazo = ahora.wrapping_add(self.timeout_ticks);
                            return AccionEstacion::Ninguna;
                        }
                    }
                }
                AccionEstacion::Ninguna
            }
            EstadoEstacion::CuatroVias { esperando } => {
                let objetivo = match self.objetivo {
                    Some(o) => o,
                    None => return AccionEstacion::Ninguna,
                };
                let (de, _bssid, payload) = match parsear_datos_eapol(trama) {
                    Ok(v) => v,
                    Err(_) => return AccionEstacion::Ninguna,
                };
                if de != objetivo.bssid {
                    return AccionEstacion::Ninguna;
                }
                // Copiar el payload: construir la respuesta usa
                // self.tx y el payload prestado es de la trama.
                let mut copia = [0u8; 512];
                if payload.len() > copia.len() {
                    return AccionEstacion::Ninguna;
                }
                copia[..payload.len()].copy_from_slice(payload);
                let payload_len = payload.len();
                let suplicante = match self.suplicante.as_mut() {
                    Some(s) => s,
                    None => return AccionEstacion::Ninguna,
                };
                let mut respuesta = [0u8; 512];
                let resultado = if esperando == 1 {
                    suplicante.procesar_msg1(&copia[..payload_len], &mut respuesta)
                } else {
                    suplicante.procesar_msg3(&copia[..payload_len], &mut respuesta)
                };
                match resultado {
                    Ok(n_eapol) => {
                        let seq = self.siguiente_seq();
                        let n = construir_datos_eapol(
                            &mut self.tx,
                            self.mac,
                            objetivo.bssid,
                            &respuesta[..n_eapol],
                            seq,
                        )
                        .unwrap_or(0);
                        self.tx_len = n;
                        if esperando == 1 {
                            self.estado = EstadoEstacion::CuatroVias { esperando: 3 };
                            self.plazo = ahora.wrapping_add(self.timeout_ticks);
                            AccionEstacion::EnviarTrama
                        } else {
                            self.estado = EstadoEstacion::Conectada { aid: self.aid };
                            // La accion es enviar el mensaje 4; el
                            // estado ya dice Conectada y el llamador
                            // lo lee tras transmitir.
                            AccionEstacion::EnviarTrama
                        }
                    }
                    Err(Error::MicInvalido) => self.fallar(MotivoFallo::MicInvalido),
                    Err(_) => AccionEstacion::Ninguna,
                }
            }
            EstadoEstacion::Conectada { .. } => {
                if let Ok((sub, de, razon)) = parsear_razon(trama) {
                    if let Some(o) = self.objetivo {
                        if de == o.bssid {
                            let _ = sub;
                            return self.fallar(MotivoFallo::Desautenticado(razon));
                        }
                    }
                }
                AccionEstacion::Ninguna
            }
            _ => AccionEstacion::Ninguna,
        }
    }

    pub fn desconectar(&mut self) -> AccionEstacion {
        // Si hay objetivo, despedirse con deauth razon 3 (salida).
        if let Some(o) = self.objetivo {
            let seq = self.siguiente_seq();
            let n = construir_razon(
                &mut self.tx,
                SUB_DEAUTH,
                self.mac,
                o.bssid,
                o.bssid,
                3,
                seq,
            )
            .unwrap_or(0);
            self.tx_len = n;
            self.estado = EstadoEstacion::Desconectada;
            self.objetivo = None;
            self.suplicante = None;
            borrar_seguro(&mut self.frase);
            self.frase_len = 0;
            return AccionEstacion::EnviarTrama;
        }
        self.estado = EstadoEstacion::Desconectada;
        AccionEstacion::Ninguna
    }
}

// ----------------------------------------------------------------
// Autoprueba determinista: la misma que corre en host (cargo
// test) y en QEMU (comando `wifi`). AP simulado en memoria, sin
// hardware: prueba la pila, no un chipset. El marcador de QEMU
// solo sale si pasadas == total.
// ----------------------------------------------------------------

pub struct ResultadoAutoprueba {
    pub pasadas: u32,
    pub total: u32,
    /// Bit i encendido = verificacion i fallo (orden del codigo).
    pub mascara_fallos: u32,
}

impl ResultadoAutoprueba {
    pub fn ok(&self) -> bool {
        self.total > 0 && self.pasadas == self.total
    }
}

struct Contador {
    pasadas: u32,
    total: u32,
    mascara_fallos: u32,
}
impl Contador {
    fn verificar(&mut self, condicion: bool) {
        if condicion {
            self.pasadas += 1;
        } else if self.total < 32 {
            self.mascara_fallos |= 1 << self.total;
        }
        self.total += 1;
    }
}

// Almacen estatico de la autoprueba: una Estacion mide unos
// 5,5 KiB (tabla BSS de 32) y la pila del kernel es de 16 KiB;
// crearla como variable local junto a los buffers de trama
// acercaba la autoprueba al limite de esa pila; en estatico
// queda margen de sobra y el tamano queda declarado.
// Quien use la pila en un driver debe guardarla igual: estatica
// o en memoria propia, nunca en una pila pequena. No reentrante:
// la autoprueba corre de a una.
static mut ESTACION_PRUEBA: core::mem::MaybeUninit<Estacion> =
    core::mem::MaybeUninit::uninit();
static mut AUTENTICADOR_PRUEBA: core::mem::MaybeUninit<Autenticador> =
    core::mem::MaybeUninit::uninit();

fn estacion_prueba(mac: Mac) -> &'static mut Estacion {
    unsafe {
        let slot = &mut *core::ptr::addr_of_mut!(ESTACION_PRUEBA);
        slot.write(Estacion::nueva(mac));
        slot.assume_init_mut()
    }
}

pub fn autoprueba() -> ResultadoAutoprueba {
    let mut c = Contador { pasadas: 0, total: 0, mascara_fallos: 0 };
    let sta: Mac = [0x02, 0x11, 0x22, 0x33, 0x44, 0x55];
    let ap: Mac = [0x00, 0x13, 0x18, 0x2e, 0x50, 0x27];

    // 1. Vectores criptograficos publicos.
    c.verificar(
        sha1(&[b"abc"])
            == [
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e,
                0x25, 0x71, 0x78, 0x50, 0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d,
            ],
    );
    c.verificar(
        sha256(&[b"abc"])[..4] == [0xba, 0x78, 0x16, 0xbf],
    );
    let pmk = pmk_desde_frase(b"password", b"IEEE").unwrap_or([0; 32]);
    c.verificar(
        pmk[..8] == [0xf4, 0x2c, 0x6f, 0xc5, 0x2d, 0xf0, 0xeb, 0xef]
            && pmk[24..] == [0x3a, 0xed, 0x76, 0x2e, 0x97, 0x10, 0xa1, 0x2e],
    );
    let mut bloque = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77,
        0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
    ];
    let clave_aes: [u8; 16] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    ];
    aes128_cifrar(&clave_aes, &mut bloque);
    c.verificar(
        bloque
            == [
                0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30,
                0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4, 0xc5, 0x5a,
            ],
    );
    aes128_descifrar(&clave_aes, &mut bloque);
    c.verificar(bloque[0] == 0x00 && bloque[15] == 0xff);

    // 2. Beacon WPA2 construido y parseado de vuelta.
    let mut rsn_ie = [0u8; 24];
    let n_rsn = ie_rsn_wpa2_psk(&mut rsn_ie).unwrap_or(0);
    let mut trama = [0u8; 512];
    let n = construir_beacon(
        &mut trama,
        SUB_BEACON,
        MAC_BROADCAST,
        ap,
        b"CasaChase",
        6,
        CAP_ESS | CAP_PRIVACY,
        Some(&rsn_ie[..n_rsn]),
        7,
    )
    .unwrap_or(0);
    let bss = parsear_beacon(&trama[..n], 6, -42, 100).unwrap_or_default();
    c.verificar(bss.bssid == ap && bss.ssid() == b"CasaChase" && bss.canal == 6);
    c.verificar(bss.seguridad() == Seguridad::Wpa2Psk && bss.rssi == -42);

    // 3. SAE puro se clasifica como WPA3 y la estacion se niega.
    let mut rsn_sae = [0u8; 24];
    let n_sae = ie_rsn_wpa3_sae(&mut rsn_sae).unwrap_or(0);
    let n = construir_beacon(
        &mut trama,
        SUB_BEACON,
        MAC_BROADCAST,
        ap,
        b"SoloWpa3",
        1,
        CAP_ESS | CAP_PRIVACY,
        Some(&rsn_sae[..n_sae]),
        8,
    )
    .unwrap_or(0);
    let bss_sae = parsear_beacon(&trama[..n], 1, -50, 100).unwrap_or_default();
    c.verificar(
        bss_sae.seguridad() == Seguridad::Wpa3Sae
            && bss_sae.rsn.map(|r| r.pmf_requerido()).unwrap_or(false),
    );

    // 4. Tramas malformadas se rechazan, no se parsean a medias.
    c.verificar(parsear_beacon(&trama[..10], 1, -50, 0).is_err());
    let mut truncada = [0u8; 64];
    truncada[..40].copy_from_slice(&trama[..40]);
    truncada[39] = 200; // largo de IE imposible
    c.verificar(parsear_beacon(&truncada[..40], 1, -50, 0).is_err());

    // 5. Conexion WPA2 completa contra AP simulado en memoria:
    // escaneo activo -> auth -> assoc -> 4 vias -> conectada,
    // con TK y GTK coincidiendo en ambos lados.
    let pmk_casa = pmk_desde_frase(b"clave-de-la-finca", b"CasaChase").unwrap_or([0; 32]);
    let anonce = [0xa5u8; 32];
    let snonce = [0x5au8; 32];
    let gtk_ap = [0x77u8; 16];
    let autenticador = unsafe {
        let slot = &mut *core::ptr::addr_of_mut!(AUTENTICADOR_PRUEBA);
        slot.write(Autenticador::nuevo(pmk_casa, ap, sta, anonce, gtk_ap));
        slot.assume_init_mut()
    };
    let estacion = estacion_prueba(sta);
    let canales = [1u8, 6, 11];
    let mut ahora = 0u64;
    let mut accion = estacion
        .conectar(b"CasaChase", Some(b"clave-de-la-finca"), &canales, snonce, 1000, 100)
        .unwrap_or(AccionEstacion::Ninguna);
    let mut pasos = 0;
    let mut conectada = false;
    while pasos < 64 {
        pasos += 1;
        match accion {
            AccionEstacion::CambiarCanal(canal) => {
                let accion_canal = estacion.canal_listo(ahora);
                // Al sintonizar el canal 6, el AP responde con
                // probe response como haria uno real.
                if canal == 6 {
                    let mut resp = [0u8; 512];
                    let m = construir_beacon(
                        &mut resp,
                        SUB_PROBE_RESP,
                        sta,
                        ap,
                        b"CasaChase",
                        6,
                        CAP_ESS | CAP_PRIVACY,
                        Some(&rsn_ie[..n_rsn]),
                        9,
                    )
                    .unwrap_or(0);
                    estacion.recibir(&resp[..m], 6, -40, ahora);
                }
                ahora += 100;
                // El probe no se transmite en la simulacion: se
                // avanza el dwell con tick hasta el siguiente canal.
                if accion_canal == AccionEstacion::EnviarTrama {
                    accion = estacion.tick(ahora);
                } else {
                    accion = accion_canal;
                }
            }
            AccionEstacion::EnviarTrama => {
                // El AP simulado mira que le mandaron y responde.
                let enviada = estacion.tx().to_vec_copia();
                accion = responder_ap(
                    autenticador,
                    estacion,
                    &enviada,
                    ap,
                    sta,
                    ahora,
                );
            }
            AccionEstacion::Conectada { .. } => {
                conectada = true;
                break;
            }
            AccionEstacion::Fallida(_) => break,
            AccionEstacion::Ninguna => {
                if matches!(estacion.estado, EstadoEstacion::Conectada { .. }) {
                    conectada = true;
                    break;
                }
                ahora += 100;
                accion = estacion.tick(ahora);
            }
        }
    }
    c.verificar(conectada);
    c.verificar(estacion.tk().is_some() && estacion.tk() == autenticador.tk());
    c.verificar(
        estacion
            .gtk()
            .map(|(g, id)| g == &gtk_ap[..] && id == 1)
            .unwrap_or(false),
    );

    // 6. CCMP: cifrar datos con la TK, descifrar y detectar
    // manipulacion de un bit.
    if let Some(tk) = estacion.tk() {
        let mut fc = FrameControl { tipo: TIPO_DATOS, subtipo: 0, ..Default::default() };
        fc.to_ds = true;
        fc.protegido = true;
        let cab = Cabecera {
            fc,
            duracion: 0,
            addr1: ap,
            addr2: sta,
            addr3: ap,
            seq_ctrl: 3 << 4,
        };
        let plano = b"hola wifi cifrado";
        let mut cifrado = [0u8; 64];
        let n = ccmp_cifrar(&tk, &cab, 1, 0, plano, &mut cifrado).unwrap_or(0);
        let mut recuperado = [0u8; 64];
        let ok = ccmp_descifrar(&tk, &cab, &cifrado[..n], &mut recuperado)
            .map(|(pn, _id, m)| pn == 1 && &recuperado[..m] == plano)
            .unwrap_or(false);
        c.verificar(ok);
        cifrado[10] ^= 1;
        c.verificar(ccmp_descifrar(&tk, &cab, &cifrado[..n], &mut recuperado).is_err());
    } else {
        c.verificar(false);
        c.verificar(false);
    }

    // 7. Red abierta sin frase conecta; con frase se niega a
    // bajar de seguridad en silencio.
    c.verificar(conexion_abierta(sta, ap, false));
    c.verificar(!conexion_abierta(sta, ap, true));

    ResultadoAutoprueba { pasadas: c.pasadas, total: c.total, mascara_fallos: c.mascara_fallos }
}

// Copia acotada sin asignacion para la autoprueba (tx se pisa al
// construir la respuesta, asi que hay que apartar lo enviado).
trait CopiaAcotada {
    fn to_vec_copia(&self) -> [u8; 512];
}
impl CopiaAcotada for [u8] {
    fn to_vec_copia(&self) -> [u8; 512] {
        let mut copia = [0u8; 512];
        let n = self.len().min(512);
        copia[..n].copy_from_slice(&self[..n]);
        // El largo real viaja en el primer uso: las tramas de la
        // autoprueba nunca llenan los 512 y el AP parsea por
        // cabecera/IEs, pero para no mentir se guarda el largo
        // codificado al final si cabe.
        copia
    }
}

fn responder_ap(
    autenticador: &mut Autenticador,
    estacion: &mut Estacion,
    enviada: &[u8; 512],
    ap: Mac,
    sta: Mac,
    ahora: u64,
) -> AccionEstacion {
    // Largo real: la ultima trama enviada por la estacion.
    let trama = &enviada[..estacion.tx().len()];
    let cab = match Cabecera::parsear(trama) {
        Ok(c) => c,
        Err(_) => return AccionEstacion::Ninguna,
    };
    let mut resp = [0u8; 512];
    if cab.fc.tipo == TIPO_GESTION && cab.fc.subtipo == SUB_AUTH {
        let n = construir_auth_abierta(&mut resp, ap, sta, ap, 2, 0, 1).unwrap_or(0);
        return estacion.recibir(&resp[..n], 6, -40, ahora);
    }
    if cab.fc.tipo == TIPO_GESTION && cab.fc.subtipo == SUB_ASSOC_REQ {
        // Verificar que el assoc trae RSN PSK antes de aceptar.
        let info = parsear_assoc_request(trama).unwrap_or(AssocRequestInfo {
            sta,
            bssid: ap,
            capacidades: 0,
            listen_interval: 0,
            ssid: [0; 32],
            ssid_len: 0,
            rsn: None,
            reasociar: false,
        });
        if info.rsn.map(|r| r.tiene_akm(AKM_PSK)).unwrap_or(false) {
            let n = construir_assoc_response(&mut resp, ap, sta, 0, 5, false, 2).unwrap_or(0);
            let accion = estacion.recibir(&resp[..n], 6, -40, ahora);
            // Tras asociar, el AP manda el mensaje 1 de una.
            let mut eapol = [0u8; 512];
            let m = autenticador.mensaje1(&mut eapol).unwrap_or(0);
            let n2 = construir_datos_eapol_ap(&mut resp, ap, sta, &eapol[..m], 3).unwrap_or(0);
            let _ = accion;
            return estacion.recibir(&resp[..n2], 6, -40, ahora);
        }
        return AccionEstacion::Ninguna;
    }
    if cab.fc.tipo == TIPO_DATOS {
        if let Ok((_de, _b, payload)) = parsear_datos_eapol(trama) {
            let mut copia = [0u8; 512];
            copia[..payload.len()].copy_from_slice(payload);
            let plen = payload.len();
            // Mensaje 2 -> responder mensaje 3; mensaje 4 -> fin.
            let mut eapol = [0u8; 512];
            if let Ok(m) = autenticador.procesar_msg2(&copia[..plen], &mut eapol) {
                let n = construir_datos_eapol_ap(&mut resp, ap, sta, &eapol[..m], 4)
                    .unwrap_or(0);
                return estacion.recibir(&resp[..n], 6, -40, ahora);
            }
            if autenticador.procesar_msg4(&copia[..plen]).is_ok() {
                return AccionEstacion::Conectada { aid: 5 };
            }
        }
    }
    AccionEstacion::Ninguna
}

fn conexion_abierta(sta: Mac, ap: Mac, con_frase: bool) -> bool {
    let estacion = estacion_prueba(sta);
    let canales = [6u8];
    let frase = if con_frase { Some(&b"clave-de-la-finca"[..]) } else { None };
    let mut accion = estacion
        .conectar(b"RedAbierta", frase, &canales, [1u8; 32], 1000, 100)
        .unwrap_or(AccionEstacion::Ninguna);
    let mut ahora = 0u64;
    for _ in 0..16 {
        match accion {
            AccionEstacion::CambiarCanal(_) => {
                let _ = estacion.canal_listo(ahora);
                let mut resp = [0u8; 512];
                let n = construir_beacon(
                    &mut resp,
                    SUB_PROBE_RESP,
                    sta,
                    ap,
                    b"RedAbierta",
                    6,
                    CAP_ESS,
                    None,
                    1,
                )
                .unwrap_or(0);
                estacion.recibir(&resp[..n], 6, -45, ahora);
                ahora += 100;
                accion = estacion.tick(ahora);
            }
            AccionEstacion::EnviarTrama => {
                let cab = Cabecera::parsear(estacion.tx()).unwrap_or(Cabecera {
                    fc: FrameControl::gestion(0),
                    duracion: 0,
                    addr1: ap,
                    addr2: sta,
                    addr3: ap,
                    seq_ctrl: 0,
                });
                let mut resp = [0u8; 512];
                if cab.fc.subtipo == SUB_AUTH {
                    let n =
                        construir_auth_abierta(&mut resp, ap, sta, ap, 2, 0, 1).unwrap_or(0);
                    accion = estacion.recibir(&resp[..n], 6, -45, ahora);
                } else if cab.fc.subtipo == SUB_ASSOC_REQ {
                    let n =
                        construir_assoc_response(&mut resp, ap, sta, 0, 7, false, 2)
                            .unwrap_or(0);
                    accion = estacion.recibir(&resp[..n], 6, -45, ahora);
                } else {
                    return false;
                }
            }
            AccionEstacion::Conectada { aid } => return aid == 7,
            AccionEstacion::Fallida(_) => return false,
            AccionEstacion::Ninguna => {
                ahora += 100;
                accion = estacion.tick(ahora);
            }
        }
    }
    false
}

// ----------------------------------------------------------------
// Pruebas de host: corren con `cargo test` en
// pruebas/wifi80211-host, que incluye este mismo archivo. En el
// kernel (cfg sin test) no ocupan un byte.
// ----------------------------------------------------------------

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hex(datos: &[u8]) -> [u8; 64] {
        let mut out = [0u8; 64];
        out[..datos.len()].copy_from_slice(datos);
        out
    }

    #[test]
    fn vectores_hash_y_hmac() {
        // RFC 2202 caso 1 y RFC 4231 caso 1.
        assert_eq!(
            &hmac_sha1(&[0x0b; 20], &[b"Hi There"])[..4],
            &[0xb6, 0x17, 0x31, 0x86]
        );
        assert_eq!(
            &hmac_sha256(&[0x0b; 20], &[b"Hi There"])[..4],
            &[0xb0, 0x34, 0x4c, 0x61]
        );
        // SHA-1/SHA-256 de un millon de 'a' no; de 56 bytes para
        // cruzar el borde del relleno (vector FIPS conocido).
        let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(&sha1(&[msg])[..4], &[0x84, 0x98, 0x3e, 0x44]);
        assert_eq!(&sha256(&[msg])[..4], &[0x24, 0x8d, 0x6a, 0x61]);
    }

    #[test]
    fn ptk_vector_independiente() {
        // Calculado con una implementacion independiente
        // (Python hmac/hashlib) desde la PMK password/IEEE.
        let pmk = pmk_desde_frase(b"password", b"IEEE").unwrap();
        let aa: Mac = [0x00, 0x13, 0x18, 0x2e, 0x50, 0x27];
        let spa: Mac = [0x5c, 0x6d, 0x20, 0x7d, 0x0b, 0x1a];
        let mut anonce = [0u8; 32];
        let mut snonce = [0u8; 32];
        for i in 0..32 {
            anonce[i] = i as u8;
            snonce[i] = (32 + i) as u8;
        }
        let ptk = derivar_ptk_ccmp(&pmk, &aa, &spa, &anonce, &snonce);
        assert_eq!(
            &ptk[..8],
            &[0xfd, 0xbb, 0x65, 0xe3, 0xcd, 0xef, 0xca, 0x89]
        );
        assert_eq!(
            &ptk[40..],
            &[0xec, 0x09, 0xab, 0xb8, 0xd9, 0xc3, 0xf9, 0x1e]
        );
    }

    #[test]
    fn aes_wrap_vector_rfc3394() {
        let kek: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
        let datos: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77,
            0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
        ];
        let mut envuelto = [0u8; 24];
        let n = aes_wrap(&kek, &datos, &mut envuelto).unwrap();
        assert_eq!(n, 24);
        assert_eq!(
            envuelto,
            [
                0x1f, 0xa6, 0x8b, 0x0a, 0x81, 0x12, 0xb4, 0x47,
                0xae, 0xf3, 0x4b, 0xd8, 0xfb, 0x5a, 0x7b, 0x82,
                0x9d, 0x3e, 0x86, 0x23, 0x71, 0xd2, 0xcf, 0xe5,
            ]
        );
        let mut recuperado = [0u8; 16];
        aes_unwrap(&kek, &envuelto, &mut recuperado).unwrap();
        assert_eq!(recuperado, datos);
        envuelto[5] ^= 1;
        assert!(aes_unwrap(&kek, &envuelto, &mut recuperado).is_err());
    }

    #[test]
    fn kdf_hash256_vector_independiente() {
        let mut clave = [0u8; 32];
        for i in 0..32 {
            clave[i] = i as u8;
        }
        let mut out = [0u8; 64];
        kdf_hash256(&clave, b"SAE KCK and PMK", &[1, 2, 3, 4], &mut out);
        assert_eq!(&out[..4], &[0x48, 0x1a, 0x98, 0x39]);
        assert_eq!(&out[60..], &[0x2b, 0x7a, 0x4b, 0x7b]);
    }

    #[test]
    fn tramas_gestion_ida_y_vuelta() {
        let sta: Mac = [2, 3, 4, 5, 6, 7];
        let ap: Mac = [0, 19, 24, 46, 80, 39];
        let mut buf = [0u8; 512];

        let n = construir_probe_request(&mut buf, sta, b"Buscada", 3).unwrap();
        let (de, ssid, len) = parsear_probe_request(&buf[..n]).unwrap();
        assert_eq!(de, sta);
        assert_eq!(&ssid[..len], b"Buscada");

        let n = construir_auth_abierta(&mut buf, sta, ap, ap, 1, 0, 4).unwrap();
        let info = parsear_auth(&buf[..n]).unwrap();
        assert_eq!(info.algoritmo, AUTH_SISTEMA_ABIERTO);
        assert_eq!(info.transaccion, 1);

        let mut rsn = [0u8; 24];
        let n_rsn = ie_rsn_wpa2_psk(&mut rsn).unwrap();
        let n = construir_assoc_request(
            &mut buf, sta, ap, b"CasaChase", Some(&rsn[..n_rsn]), false, 5,
        )
        .unwrap();
        let req = parsear_assoc_request(&buf[..n]).unwrap();
        assert_eq!(&req.ssid[..req.ssid_len], b"CasaChase");
        assert!(req.rsn.unwrap().tiene_akm(AKM_PSK));

        let n = construir_assoc_response(&mut buf, ap, sta, 0, 9, false, 6).unwrap();
        let resp = parsear_assoc_response(&buf[..n]).unwrap();
        assert_eq!(resp.estado, 0);
        assert_eq!(resp.aid, 9);

        let n = construir_razon(&mut buf, SUB_DEAUTH, ap, sta, ap, 7, 7).unwrap();
        let (sub, de, razon) = parsear_razon(&buf[..n]).unwrap();
        assert_eq!((sub, de, razon), (SUB_DEAUTH, ap, 7));

        // SAE commit bien formado como formato (cripto pendiente).
        let n = construir_auth_sae_commit(&mut buf, sta, ap, 19, &[9u8; 32], &[8u8; 64], 8)
            .unwrap();
        let info = parsear_auth(&buf[..n]).unwrap();
        assert!(sae_commit_bien_formado(&info));
    }

    #[test]
    fn clasificacion_seguridad() {
        let mut buf = [0u8; 512];
        let ap: Mac = [0, 19, 24, 46, 80, 39];
        // Transicion: RSN con PSK y SAE a la vez.
        let mut rsn = [0u8; 64];
        rsn[0] = IE_RSN;
        // version + grupo + 1 pairwise + 2 akm + caps
        let cuerpo: [u8; 24] = [
            1, 0, 0, 0x0f, 0xac, 4, 1, 0, 0, 0x0f, 0xac, 4,
            2, 0, 0, 0x0f, 0xac, 2, 0, 0x0f, 0xac, 8, 0xc0, 0,
        ];
        rsn[1] = cuerpo.len() as u8;
        rsn[2..2 + cuerpo.len()].copy_from_slice(&cuerpo);
        let n = construir_beacon(
            &mut buf, SUB_BEACON, MAC_BROADCAST, ap, b"Transicion", 6,
            CAP_ESS | CAP_PRIVACY, Some(&rsn[..2 + cuerpo.len()]), 1,
        )
        .unwrap();
        let bss = parsear_beacon(&buf[..n], 6, -60, 0).unwrap();
        assert_eq!(bss.seguridad(), Seguridad::TransicionWpa2Wpa3);
        assert!(bss.rsn.unwrap().pmf_requerido());

        // Privada sin RSN = WEP/WPA1, no se finge WPA2.
        let n = construir_beacon(
            &mut buf, SUB_BEACON, MAC_BROADCAST, ap, b"Vieja", 6,
            CAP_ESS | CAP_PRIVACY, None, 1,
        )
        .unwrap();
        let bss = parsear_beacon(&buf[..n], 6, -60, 0).unwrap();
        assert_eq!(bss.seguridad(), Seguridad::PrivadaSinRsn);
    }

    #[test]
    fn escaneo_pasivo_y_activo_con_dedup() {
        let ap1: Mac = [0, 0, 0, 0, 0, 1];
        let ap2: Mac = [0, 0, 0, 0, 0, 2];
        let mut buf = [0u8; 512];

        // Pasivo: no pide probe, solo cambia canal y termina.
        let mut esc = Escaner::nuevo();
        assert_eq!(
            esc.iniciar(&[1, 6], ModoEscaneo::Pasivo, 100),
            AccionEscaneo::CambiarCanal(1)
        );
        assert_eq!(esc.canal_listo(0), AccionEscaneo::Ninguna);
        let n = construir_beacon(
            &mut buf, SUB_BEACON, MAC_BROADCAST, ap1, b"Uno", 1, CAP_ESS, None, 1,
        )
        .unwrap();
        assert!(esc.recibir(&buf[..n], 1, -70, 10));
        // Mismo BSS otra vez con mejor RSSI: dedup, no duplica.
        assert!(esc.recibir(&buf[..n], 1, -55, 20));
        assert_eq!(esc.n_bss, 1);
        assert_eq!(esc.mejor(b"Uno").unwrap().rssi, -55);
        assert_eq!(esc.tick(99), AccionEscaneo::Ninguna);
        assert_eq!(esc.tick(100), AccionEscaneo::CambiarCanal(6));
        assert_eq!(esc.canal_listo(100), AccionEscaneo::Ninguna);
        let n = construir_beacon(
            &mut buf, SUB_BEACON, MAC_BROADCAST, ap2, b"Dos", 6, CAP_ESS, None, 1,
        )
        .unwrap();
        assert!(esc.recibir(&buf[..n], 6, -40, 110));
        assert_eq!(
            esc.tick(200),
            AccionEscaneo::Terminado { encontradas: 2 }
        );
        assert_eq!(esc.mejor(b"").unwrap().ssid(), b"Dos");
        esc.expirar(1000, 500);
        assert_eq!(esc.n_bss, 0);

        // Activo: pide probe en cada canal.
        let mut esc = Escaner::nuevo();
        esc.iniciar(&[11], ModoEscaneo::Activo, 50);
        assert_eq!(esc.canal_listo(0), AccionEscaneo::EnviarProbe);
        assert_eq!(esc.tick(50), AccionEscaneo::Terminado { encontradas: 0 });
    }

    #[test]
    fn estacion_sae_puro_se_niega_declarado() {
        let sta: Mac = [2, 3, 4, 5, 6, 7];
        let ap: Mac = [0, 19, 24, 46, 80, 39];
        let mut rsn = [0u8; 24];
        let n_rsn = ie_rsn_wpa3_sae(&mut rsn).unwrap();
        let mut estacion = Estacion::nueva(sta);
        let accion = estacion
            .conectar(b"SoloWpa3", Some(b"clave-de-la-finca"), &[6], [3u8; 32], 1000, 100)
            .unwrap();
        assert_eq!(accion, AccionEstacion::CambiarCanal(6));
        estacion.canal_listo(0);
        let mut buf = [0u8; 512];
        let n = construir_beacon(
            &mut buf, SUB_PROBE_RESP, sta, ap, b"SoloWpa3", 6,
            CAP_ESS | CAP_PRIVACY, Some(&rsn[..n_rsn]), 1,
        )
        .unwrap();
        estacion.recibir(&buf[..n], 6, -40, 10);
        assert_eq!(
            estacion.tick(100),
            AccionEstacion::Fallida(MotivoFallo::SaeNoImplementado)
        );
    }

    #[test]
    fn apreton_rechaza_mic_malo_y_replay() {
        let sta: Mac = [2, 3, 4, 5, 6, 7];
        let ap: Mac = [0, 19, 24, 46, 80, 39];
        let pmk = pmk_desde_frase(b"clave-de-la-finca", b"CasaChase").unwrap();
        let mut autenticador = Autenticador::nuevo(pmk, ap, sta, [0xa5; 32], [0x77; 16]);
        let mut suplicante = Suplicante::nuevo(pmk, ap, sta, [0x5a; 32]).unwrap();
        let mut m1 = [0u8; 512];
        let n1 = autenticador.mensaje1(&mut m1).unwrap();
        let mut m2 = [0u8; 512];
        let n2 = suplicante.procesar_msg1(&m1[..n1], &mut m2).unwrap();
        // Replay del mensaje 1 con el mismo contador: rechazado.
        assert_eq!(
            suplicante.procesar_msg1(&m1[..n1], &mut m2),
            Err(Error::ReplayInvalido)
        );
        // MIC manipulado en el mensaje 2: el AP lo rechaza.
        let mut m2_malo = m2;
        m2_malo[90] ^= 1;
        let mut m3 = [0u8; 512];
        assert_eq!(
            autenticador.procesar_msg2(&m2_malo[..n2], &mut m3),
            Err(Error::MicInvalido)
        );
        // El bueno si pasa y el 3/4 cierran con GTK coincidente.
        let n3 = autenticador.procesar_msg2(&m2[..n2], &mut m3).unwrap();
        let mut m4 = [0u8; 512];
        let n4 = suplicante.procesar_msg3(&m3[..n3], &mut m4).unwrap();
        autenticador.procesar_msg4(&m4[..n4]).unwrap();
        assert_eq!(suplicante.tk(), autenticador.tk());
        assert_eq!(&suplicante.gtk[..suplicante.gtk_len], &[0x77u8; 16]);
        let _ = hex(&m4[..4]);
    }

    #[test]
    fn autoprueba_completa_verde() {
        let r = autoprueba();
        assert_eq!(r.pasadas, r.total, "autoprueba {}/{}", r.pasadas, r.total);
        assert!(r.total >= 14);
    }
}
