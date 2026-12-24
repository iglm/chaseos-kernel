# Arnés de pruebas WiFi 802.11 — M-444 carril 7

Harness para probar escaneo, autenticación, asociación y datos de la
pila 802.11 de ChaseOS **sin hardware WiFi**, con regresión
reproducible y marcadores en el estilo de `scripts/probar-qemu.sh`.

## Por qué existe: QEMU no emula WiFi (verificado en la máquina)

Al iniciar el carril (2026-12-24) se comprobó en esta máquina, no de
memoria: **QEMU 8.2.2** (`qemu-system-x86_64 -device help`) solo
emula Ethernet cableada — `e1000`/`e1000e`/`igb`, familia `i8255x`,
`ne2k_pci`, `pcnet`, `rtl8139`, `tulip`, `usb-net`, `virtio-net-pci`,
`vmxnet3`, `xen-net-device`. No hay ningún dispositivo
wifi/wlan/802.11/wireless, y pedir `ath9k`, `iwlwifi`, `rtl8192cu`,
`virtio-wifi` o `wlan` responde `Device ... not found`. Los backends
`-netdev` (user, tap, hubport, socket, bridge…) mueven tramas
Ethernet, no radio. Captura completa en `evidencia-qemu.txt`;
`probar-wifi.sh` repite la comprobación cuando QEMU está presente y
**falla si algún día QEMU trae un WiFi emulado**, para revisar el
diseño en vez de seguir a ciegas.

Conclusión práctica: la pila WiFi del kernel no se puede probar
contra hardware emulado porque ese hardware no existe en QEMU. Las
tres rutas reales son: (1) este simulador en el anfitrión, (2) el
túnel de tramas crudas desde QEMU hasta este simulador, y (3)
hardware real (passthrough VFIO/USB o el portátil de Lucas). Este
carril entrega 1 y deja el codec de 2 listo y probado.

## Referencia conceptual: mac80211_hwsim

En Linux, `mac80211_hwsim` crea radios 802.11 virtuales dentro del
kernel: cada radio es una interfaz `wlanN` normal, las tramas que
una transmite las reciben las demás según canal, y con `hostapd` en
una y `wpa_supplicant` en otra se prueba la pila completa sin
hardware. `wmediumd` añade pérdida, retardo y SNR por enlace. En
esta máquina el módulo ni siquiera está (`modinfo mac80211_hwsim` →
*not found*, kernel 7.0.0-58-generic), y aunque estuviera, probaría
la pila de Linux, no la del kernel Rust de ChaseOS: nuestro kernel
no tiene mac80211 ni cfg80211 que enchufar.

La correspondencia con este arnés es directa:

| mac80211_hwsim + hostapd | Este arnés |
|---|---|
| Radios virtuales `wlanN` | `Simulador` con N `ConfigAp` + la estación |
| Medio compartido por canal | `Simulador::recibir(canal, timeout)`: lo que se oye en otro canal se pierde |
| `hostapd` (AP) | AP simulado: beacons 100 TU, probe/auth/asoc, ACK, puente al «cable» |
| `wpa_supplicant` (estación) | `Estacion` de referencia (sujeto mínimo de hoy) |
| `wmediumd` (pérdida/SNR) | RSSI por AP, pérdida ‰ con semilla fija, descarte forzado de una respuesta |
| Captura monitor / radiotap | `Simulador::registro()` + tramas crudas con FCS |
| `iw scan` / asociación real | `Estacion::escanear` / `conectar` con los mismos estados |

## Qué hay aquí

Crate Rust **sin dependencias** (como el kernel), tiempo virtual y
semilla fija: cada corrida produce la misma salida byte a byte.

- `src/marco.rs` — codec 802.11 crudo: cabecera MAC (gestión, datos,
  ACK), IEs con validación, cuerpos de beacon/probe/auth/asoc/deauth,
  LLC/SNAP y FCS CRC-32 IEEE verificado al recibir.
- `src/simulador.rs` — medio de radio + APs: beacons periódicos,
  probe response (incluido SSID oculto), autenticación abierta,
  asociación con AID y capacidad, ACK de datos, supresión de
  duplicados por secuencia, puente a red cableada inspeccionable,
  inyección descendente y de tramas crudas, estadísticas y registro.
- `src/estacion.rs` — estación de referencia y contrato del sujeto:
  escaneo activo+pasivo con deduplicación y selección por RSSI,
  autenticación abierta, asociación con reintentos, datos ToDS con
  espera de ACK y reintento con la misma secuencia, recepción FromDS
  con ACK, deauth propio y ajeno, negativa ante RSN sin clave.
- `src/tunel.rs` — codec `CHW1` para llevar tramas 802.11 crudas
  entre el kernel en QEMU y este simulador (EtherType experimental
  `0x88B5` sobre el hub de QEMU, como el respondedor DNS actual de
  `probar-qemu.sh`, o por serie). Es la ruta para probar la pila del
  kernel de verdad dentro de QEMU sin fingir un hardware ausente.
- `src/main.rs` — suite ejecutable con marcadores `CHASEOS_WIFI_*_OK`.
- `tests/vectores.rs` — vectores dorados construidos a mano según
  802.11, con FCS de una implementación CRC independiente (Python
  `binascii`): cazan un bit cambiado aunque simulador y estación
  siguieran entendiéndose entre sí.
- `tests/regresion.rs` — comportamiento y negativos.
- `probar-wifi.sh` — evidencia QEMU + `cargo test` + suite dos veces
  con comparación de determinismo y exigencia de marcadores.

## Cómo se corre

```sh
sh probar-wifi.sh
```

Marcadores exigidos: `CHASEOS_WIFI_ESCANEO_OK`,
`CHASEOS_WIFI_ASOCIACION_OK`, `CHASEOS_WIFI_DATOS_OK`,
`CHASEOS_WIFI_REINTENTO_OK`, `CHASEOS_WIFI_NEGATIVOS_OK`,
`CHASEOS_WIFI_OCULTO_OK`, `CHASEOS_WIFI_DEAUTH_OK`,
`CHASEOS_WIFI_TIMEOUT_OK`, `CHASEOS_WIFI_PRUEBAS_OK` y, con QEMU
presente, `CHASEOS_WIFI_QEMU_SIN_WIFI_OK`. Ningún marcador se
imprime sin su comprobación detrás; un fallo sale con código 1.

## Negativos cubiertos

Datos sin asociar (la estación ni los emite; en crudo el AP responde
deauth motivo 7), asociación sin autenticar (deauth motivo 6),
algoritmo de autenticación no soportado (estado 13), AP lleno
(estado 17), SSID inexistente, red WPA2/RSN sin clave (la estación
se niega, no se asocia en abierto), SSID oculto (solo con probe
dirigido), canal equivocado, pérdida total (timeout con estado
limpio), AP apagado a mitad de camino y reintento al volver, deauth
del AP, trama con FCS corrupto, datos de otro BSS, IE truncado,
SSID de 33 bytes, payload sobre el MSDU de 2304, túnel con magia o
longitud inválidas y duplicado por reintento que no llega dos veces
al cable aunque sí se confirma con ACK.

## Qué NO se puede probar sin hardware (declarado, no fingido)

- **Radio real**: RF, antenas, sensibilidad, ruido e interferencia,
  coexistencia Bluetooth, canales DFS/reguladores por país, potencia
  de transmisión y calibración por tarjeta.
- **Firmware y driver por chipset**: iwlwifi/ath10k/rtw88 y familia
  exigen blobs de firmware, colas DMA, IRQ y registros propios; nada
  de eso existe en QEMU ni en este simulador.
- **Seguridad real**: WPA2/WPA3 (4-way handshake, PMK/PTK, CCMP/GCMP,
  SAE, PMF 802.11w). Aquí solo se detecta el IE RSN y se rechaza
  asociarse sin clave; no hay cifrado probado.
- **PHY/MAC modernos**: HT/VHT/HE (802.11n/ac/ax), agregación
  A-MPDU, Block Ack, QoS/WMM, MU-MIMO, beamforming, 5/6 GHz reales.
- **Tiempos duros**: SIFS y ACK en microsegundos por hardware, NAV,
  ahorro de energía (PS-Poll/U-APSD), TIM/DTIM con estaciones
  dormidas, roaming 802.11r/k/v entre AP reales.
- **El AP del mundo real**: routers con quirks, portal cautivo,
  DHCP tras la asociación (eso ya lo prueba virtio-net en QEMU, pero
  sobre cable, no sobre radio).

Lo que sí queda probado y reutilizable tal cual por la pila del
kernel: formato de tramas y FCS, escaneo y selección, máquina de
estados de autenticación/asociación, reintentos y duplicados,
semántica ToDS/FromDS y LLC/SNAP, y el comportamiento ante los
negativos de arriba. Cuando exista driver real, esta suite sigue
siendo la regresión rápida y el hardware pone la verdad de radio.

## Integración propuesta con el resto de M-444

1. La pila 802.11 del kernel implementa el mismo contrato de tramas
   crudas (`Radio`: transmitir/recibir por canal) y debe pasar esta
   suite con los mismos marcadores, primero en el anfitrión.
2. En QEMU, el kernel encapsula con `tunel.rs` sobre virtio-net o
   serie y el anfitrión corre este simulador como AP: escaneo y
   asociación del kernel probados de extremo a extremo en la VM.
3. Con hardware real (USB WiFi por passthrough o el portátil), la
   misma suite de marcadores se exige contra un AP real, y lo no
   probado de la lista anterior se va cerrando por pieza.
