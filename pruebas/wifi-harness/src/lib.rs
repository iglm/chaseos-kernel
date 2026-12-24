//! Arnés de pruebas WiFi (IEEE 802.11) de ChaseOS, carril 7 de M-444.
//!
//! QEMU 8.2.2 en esta máquina no emula ningún dispositivo WiFi (solo
//! Ethernet cableada: e1000, rtl8139, virtio-net, etc.), así que la pila
//! 802.11 no se puede probar contra hardware emulado. Este crate es el
//! sustituto en el anfitrión, con el mismo papel conceptual que
//! `mac80211_hwsim` en Linux: radios virtuales, un medio de radio
//! simulado y puntos de acceso simulados contra los que una estación
//! escanea, se autentica, se asocia y mueve datos con tramas 802.11
//! crudas, con FCS, canales, RSSI, pérdidas y reintentos.
//!
//! La estación de referencia (`estacion::Estacion`) es el sujeto de
//! prueba mínimo de hoy: cuando la pila 802.11 del kernel exista, se
//! enchufa al mismo contrato de tramas (directo en el anfitrión o por el
//! túnel de `tunel` sobre virtio-net/serie desde QEMU) y debe pasar la
//! misma suite con los mismos marcadores. Cero dependencias, tiempo
//! virtual y semilla fija: cada corrida es reproducible byte a byte.

pub mod estacion;
pub mod marco;
pub mod simulador;
pub mod tunel;

pub use estacion::{ErrorEstacion, Estado, Estacion, ResultadoEscaneo};
pub use marco::{ErrorMarco, Mac, Marco, BROADCAST};
pub use simulador::{ConfigAp, Estadisticas, Simulador};
