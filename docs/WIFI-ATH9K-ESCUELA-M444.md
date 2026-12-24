# WiFi ath9k escuela — M-444 carril 2 (2026-12-24)

Primer controlador WiFi propio de ChaseOS, en escuela: la
familia Atheros ath9k por PCI/PCIe. Rama `m444-wifi-ath9k`,
sin tocar `main`.

## Firmware y licencia (verificado en fuente, 2026-12-24)

La familia ath9k PCI/PCIe **no requiere firmware** cargado
desde el sistema operativo ni HAL binario:

- Wiki de Debian, página ath9k: "It does not require a binary
  HAL (hardware abstraction layer) and no firmware is required
  to be loaded from userspace."
  https://wiki.debian.org/ath9k
- Política de firmware de LainOS: "ath9k (PCIe Atheros)
  requires no firmware at all".
  https://git.lainos.net/lainOS/lainOS-layer-03/src/branch/main/nonfree-firmware-policy.md

Por eso este carril **no incluye ningún binario**: no hay nada
que redistribuir ni licencia que adjuntar.

Distinción que no se debe mezclar: la variante USB
`ath9k_htc` (AR9271/AR7010) sí requiere firmware. Su versión
1.4.0 de `open-ath9k-htc-firmware`
(https://github.com/qca/open-ath9k-htc-firmware) es software
libre (código Qualcomm Atheros en BSD-3-Clause-Clear, partes
Tensilica en MIT y eCos en GPL-2+ con excepción de enlace,
según el copyright del paquete en Ubuntu/Debian), mientras
que las imágenes viejas 1.3.1 `htc_9271.fw`/`htc_7010.fw` son
solo redistribuibles bajo `LICENCE.atheros_firmware`. Si un
día ChaseOS soporta USB ath9k_htc, entra solo la 1.4.0, con
su licencia y su fuente al lado. Hoy no entra ninguna.

## Qué quedó construido

- `kernel-rust/src/ath9k.rs` — módulo `no_std`, cero crates,
  el mismo archivo que compila el kernel y que prueba el
  harness host:
  - Detección PCI: vendedor `0x168c` y 13 IDs de chip
    (AR5416/AR5418/AR9160/AR922x/AR9280/AR9285/AR2427/
    AR9287/AR9300/AR9485/AR9580/AR9462), verificados en
    `hw.h` del ath9k y en la lista de la wiki Debian.
  - Registros MMIO con desplazamientos verificados en
    `reg.h` del ath9k (AR_CR `0x0008`, AR_RXDP `0x000c`,
    AR_IER `0x0024`, AR_Q0_TXDP `0x0800`, AR_Q_TXE `0x0840`,
    AR_Q_TXD `0x0880`, AR_EEPROM `0x401c`, AR_SREV `0x4020`
    con su dependencia de chip declarada, AR_STA_ID0/1
    `0x8000/0x8004`, AR_RX_FILTER `0x803c`).
  - DMA: descriptor enlazado escuela (link/data/ctl0/ctl1 +
    estado reservado), validación de dirección bajo 4 GiB,
    alineación y longitud, y anillo circular RX/TX con
    lleno/vacío por contador y vuelta completa probada.
  - Máquina de estados: SinTarjeta → Detectada →
    Reiniciando → Calibrando → ListaEscaneo → Escaneando,
    con rechazos (escanear sin calibrar devuelve error, no
    avance fingido) y aterrizaje seguro en Error/SinTarjeta.
  - Calibración mínima declarada: revisión de silicio
    legible, EEPROM no ausente ni corrupta según AR_EEPROM,
    piso de ruido −95 dBm (ATH_DEFAULT_NOISE_FLOOR) y tabla
    de canales por banda. No es calibración RF.
  - Escaneo: plan de canales 2.4 GHz (1–13) y 5 GHz
    (36/40/44/48/149/153/157/161) con frecuencias, probe
    request 802.11 broadcast con SSID comodín, y parser de
    beacon/probe response (BSSID, SSID, canal DS) que
    rechaza tramas cortas, de datos o truncadas.
  - Arranque escuela sobre registros en orden verificado:
    silenciar interrupciones, detener TX/RX, entregar
    punteros DMA RX/TX, filtro de escaneo, habilitar RX/TX.
- Comando `wifi` (alias `ath9k`) en la terminal: escaneo PCI
  real; sin tarjeta dice "no encontrada" sin marcador OK;
  con tarjeta enciende memoria + bus mastering, lee BAR0
  MMIO, corre la calibración mínima y muestra la MAC.
- `drivers/ath9k-host/` — harness host con MMIO simulado que
  registra cada escritura: 10 pruebas de detección, BAR,
  DMA, anillo, máquina de estados, calibración y sus errores,
  orden de arranque, canales, probe request y parser.

## Evidencia

`evidencia/prueba-ath9k-host-2026-12-24.log`: `cargo test` en
`drivers/ath9k-host` con 10/10 pruebas en verde y
`cargo build --release` del kernel para
`x86_64-unknown-uefi` en verde.

## Límites honestos

- **QEMU no emula ath9k.** Nada de esto se ha ejecutado
  contra silicio real. En QEMU el comando `wifi` debe decir
  "no encontrada"; además, en la VM de este carril ni siquiera
  está OVMF (`/usr/share/OVMF` ausente), así que el arranque
  QEMU de esta rama queda para la máquina que sí lo tenga.
- Sin tablas de inicialización PHY/RF (inivals) por chip, sin
  ANI y sin calibración de ganancia/potencia desde EEPROM:
  una tarjeta real hoy se detecta y se lee, pero aún no
  sintoniza ni escanea en el aire.
- El filtro de recepción de escaneo y el formato de estado
  del descriptor son escuela, nombrados así en el código: se
  cierran contra hardware real, no de memoria.
- Sin asociación, sin WPA, sin cifrado. El techo de esta
  etapa es escaneo, y el escaneo real espera hardware.

## Siguiente ruta legítima

1. Tarjeta ath9k real (AR9285/AR9462 son las comunes en
   portátiles) en un equipo de prueba: validar SREV, MAC y
   EEPROM contra el comando `wifi`.
2. Inivals por chip desde la fuente libre del ath9k, con su
   licencia verificada por archivo antes de copiar nada.
3. Escaneo pasivo real: anillo RX en memoria DMA bajo 4 GiB,
   beacons parseados con el parser ya probado.
4. Recién después: asociación abierta y, mucho después, WPA.
