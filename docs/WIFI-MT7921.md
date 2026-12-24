# WiFi MT7921 (MediaTek) en ChaseOS — carril 3 de M-444

Fecha: 2026-12-24. Rama `m444-wifi-mt7921`, base `main` 93745d2.
Estado honesto en una frase: **detección, manifiesto de firmware con
licencia verificada, puerta de huella, anillos y escaneo 802.11 están
implementados y probados en el anfitrión y en QEMU hasta donde QEMU
llega; la descarga de firmware al chip y la asociación esperan una
tarjeta real**, porque QEMU no emula un MT7921 y MediaTek no publica
el manual de registros. Nada de esto finge WiFi funcionando.

## Identidad: qué tarjetas son

La familia que cubre el driver mt76 de Linux bajo el nombre mt7921
(hechos públicos de identificación, tabla `mt7921_pci_device_table`
y pci.ids; no se copió código GPL, la implementación es propia MIT):

| Bus | Vendedor:dispositivo | Chip | Bandas |
|---|---|---|---|
| PCIe | 14c3:7961 | MT7921 | Wi-Fi 6, 2,4/5 GHz |
| PCIe | 14c3:0608 | MT7921K (AMD RZ608) | Wi-Fi 6E, +6 GHz |
| PCIe | 14c3:7922, 0b48:7922, 14c3:0616 | MT7922 (AMD RZ616) | Wi-Fi 6E, +6 GHz |
| PCIe | 14c3:7920 | MT7920 | Wi-Fi 6 |
| USB | 0e8d:7961 y adaptadores (p. ej. 0846:9060, 3574:6211) | MT7921AU | Wi-Fi 6 |

Trampa clásica: el número 7961 existe en los dos buses con
vendedores distintos (PCI 14c3, USB 0e8d). En USB además la
interfaz debe ser clase/subclase/protocolo ff/ff/ff antes de
reclamar el dispositivo, y la lista de adaptadores es extensible:
un USB desconocido no se reclama a ciegas.

El kernel ya detecta la variante PCIe: comando `wifi` en la
terminal, escaneo completo de configuración PCI, con clase y BAR0,
sin escribir ningún registro del chip. Marcador serial
`CHASEOS_RUST_WIFI_MT7921_SCAN_OK`, que declara solo que el escaneo
de identidad corrió completo. La detección USB espera el anfitrión
USB (xHCI) de otro carril; la tabla de identidad USB ya vive en la
crate `wifi-mt7921`.

## Firmware: archivos y licencia exacta

Archivos que pide el driver por chip (linux-firmware):

- MT7921 / MT7921K / MT7920: `mediatek/WIFI_MT7961_patch_mcu_1_2_hdr.bin`
  (parche de ROM del MCU, 92192 bytes en las versiones recientes) y
  `mediatek/WIFI_RAM_CODE_MT7961_1.bin` (código RAM del MCU WM,
  ~0,7–0,9 MiB según versión; la de 2026-12-07 declara versión
  20261207090802 y 888788 bytes).
- MT7922: `mediatek/WIFI_MT7922_patch_mcu_1_1_hdr.bin` y
  `mediatek/WIFI_RAM_CODE_MT7922_1.bin`.
- El Bluetooth de la misma tarjeta lleva su propio archivo
  (`BT_RAM_CODE_MT7961_1_2_hdr.bin`) y queda fuera de este carril.

Licencia verificada en la fuente el 2026-12-24: el archivo WHENCE
de linux-firmware declara para estos archivos «Licence:
Redistributable. See LICENCE.mediatek for details.» con SPDX
`LicenseRef-LICENCE.mediatek`, y LICENCE.mediatek dice textualmente:

> MediaTek Inc. grants permission to use and redistribute
> aforementioned firmware files for the use with devices containing
> MediaTek chipsets, but not as part of the Linux kernel or in any
> other form which would require these files themselves to be
> covered by the terms of the GNU General Public License or the GNU
> Lesser General Public License. These firmware files are
> distributed in the hope that they will be useful, but are
> provided WITHOUT ANY WARRANTY, INCLUDING BUT NOT LIMITED TO
> IMPLIED WARRANTY OF MERCHANTABILITY OR FITNESS FOR A PARTICULAR
> PURPOSE.

Consecuencia para ChaseOS (MIT): **el firmware sí se puede
redistribuir con la imagen**, pero como archivos separados, sin
modificar, solo para uso con chipsets MediaTek, acompañados de su
licencia, y jamás enlazado dentro del binario del kernel. Por eso
este repositorio no contiene los binarios: contiene el manifiesto,
esta cita y el verificador. Quien empaquete la ISO copia los
archivos desde linux-firmware a `\EFI\CHASEOS\FIRMWARE\MEDIATEK\`
(con nombres 8.3 `MT7961P.BIN`/`MT7961R.BIN` o `MT7922P.BIN`/
`MT7922R.BIN`), deja `LICENCE.mediatek` al lado y fija en el
manifiesto la huella SHA-256 de esa versión exacta. El cargador lee
bajo demanda desde la ESP, verifica tamaño plausible y huella, y
solo entonces entrega el firmware al transporte. En producción, sin
huella fijada no se carga: esa puerta ya está implementada y probada
(`wifi-mt7921/src/firmware.rs`, SHA-256 propio contra vectores
FIPS 180-4).

## Protocolo de carga y anillos (lo que sigue, con compuertas)

El orden que exige el protocolo connac2, documentado por el driver
mt76, ya está codificado como máquina de estados en la crate
(`Etapa`/`Arranque`): detectada → firmware verificado → parche de
ROM cargado bajo semáforo de hardware → código RAM cargado →
firmware listo (el chip declara N9 ready) → anillos listos →
escaneo posible. Ninguna etapa avanza sin su evidencia y no hay
saltos; si la carga falla a mitad de camino hay que liberar el
semaforo de parche y reiniciar el MCU antes de reintentar, porque
un semáforo quedado tomado tras reinicio tibio es un fallo
conocido y documentado de esta familia.

El transporte PCIe usa colas DMA WFDMA (comandos MCU, TX, RX) y el
USB colas bulk; el modelo de anillo productor/consumidor (capacidad
potencia de dos, un hueco libre para distinguir lleno de vacío,
nunca pisar un descriptor sin procesar) está implementado y probado
en `wifi-mt7921/src/lib.rs` (`Anillo`). La descarga de firmware se
trocea en bloques con acuse por bloque; la aritmética del plan vive
en `firmware.rs`. Las cabeceras MCU y los registros concretos se
escribirán contra la tarjeta real: inventarlos aquí sin hardware
sería exactamente el OK falso que esta casa prohíbe.

## Escaneo

Una vez el firmware corre, el escaneo lo ejecuta el chip tras un
comando MCU y los resultados vuelven como tramas de gestión. La
parte del anfitrión ya está hecha y probada
(`wifi-mt7921/src/escaneo.rs`): constructor de probe request
(broadcast o dirigido), lector de beacon/probe-response (SSID,
canal DS, seguridad abierta/WEP/WPA/RSN, intervalo), y plan de
canales conservador sin dominio regulatorio conocido (1–11 en
2,4 GHz, UNII-1/3 en 5 GHz, 6 GHz solo pasivo en canales PSC y
solo en variantes 6E). Colombia permite más; se habilita cuando el
sistema sepa el país, no a ciegas.

## Pruebas y evidencia

- Anfitrión: `cd wifi-mt7921 && cargo test` — 10 pruebas: SHA-256
  contra vectores oficiales (incluido el borde de 56 bytes y un
  millón de bytes), identidad PCI/USB sin confusión de bus,
  manifiesto por chip y orden de carga, puerta de firmware
  (ausente/tamaño/huella sin fijar/huella alterada), troceo,
  máquina de estados sin saltos ni avances sin evidencia, anillo
  lleno/vacío/vuelta, probe request, beacon con seguridad y plan
  de escaneo por chip.
- QEMU: `scripts/probar-qemu.sh` ya teclea también `wifi` y exige
  el marcador de escaneo y la línea de tarjetas encontradas (0 en
  QEMU, declarado). En la VM de este carril no hay paquete OVMF
  (`/usr/share/OVMF/OVMF_CODE_4M.fd` ausente y sin paquete apt
  disponible, verificado 2026-12-24), así que la corrida de
  arranque quedó pendiente de una máquina con OVMF; lo que sí se
  probó aquí es la compilación release UEFI completa del kernel
  con el comando nuevo. Evidencia en
  `evidencia/prueba-wifi-mt7921-2026-12-24.log`.

## Límites declarados

1. Sin tarjeta real no hay descarga de firmware, ni escaneo real,
   ni asociación/autenticación (WPA2/WPA3 es otra etapa grande).
2. La detección USB espera el anfitrión xHCI; hoy solo PCIe en el
   kernel, con la tabla USB lista en la crate.
3. Las huellas del manifiesto nacen sin fijar a propósito: se fijan
   al empaquetar, contra la versión exacta de linux-firmware que
   se copie, y la puerta de producción rechaza cargar sin ellas.
4. El dominio regulatorio colombiano aún no se aplica; el plan de
   escaneo es el conservador internacional.
