# Familias WiFi para el kernel ChaseOS: firmware, licencias y dificultad real

Investigación del carril 9 de M-442, 2026-12-24. Alcance: qué familias
WiFi (Intel, Atheros/Qualcomm ath9k y ath10k, Realtek, MediaTek) tienen
firmware redistribuible y documentación pública suficiente para escribir
un driver propio en un kernel propio (Rust, licencia MIT), cuál es la
licencia del firmware y del código de referencia de cada una, qué tan
difícil es de verdad, y en qué orden conviene atacarlas.

Regla de la casa aplicada en todo el documento: **no se copia código GPL
al kernel**. Donde el código de referencia es permisivo (ISC/BSD) se puede
estudiar y, con atribución, reutilizar; donde es GPL, solo se lee como
documentación de comportamiento y se reescribe desde cero (y aun así con
cuidado: leer GPL y reescribir lo mismo de memoria es terreno gris; lo
limpio es apoyarse en las partes permisivas y en especificaciones del
protocolo 802.11, que son públicas).

## La distinción que manda: redistribuible no es libre

Casi todo el firmware WiFi moderno es **propietario pero redistribuible**:
el fabricante permite repartir el binario sin modificar, solo para usarlo
con su chipset, prohibiendo ingeniería inversa y sin entregar código
fuente. Eso basta para poder enviar ChaseOS con el firmware incluido como
archivo separado, que es lo que hacen todas las distribuciones Linux y
FreeBSD. No basta para auditarlo, corregirlo ni adaptarlo. La única
excepción real de la lista es ath9k, que no necesita firmware cargado
desde el sistema operativo.

El registro oficial de qué firmware se puede redistribuir y bajo qué texto
exacto es el repositorio `linux-firmware` y su archivo `WHENCE`, que
documenta origen y licencia archivo por archivo. La documentación de
Linux Wireless exige, para aceptar un driver nuevo, que las imágenes de
firmware se envíen a linux-firmware «con una licencia aceptable que
permita la redistribución», lo que confirma que ese es el canal y el
estándar de facto.

## Resumen comparativo

| Familia | Firmware | Licencia del firmware | Código de referencia | Tipo de MAC | Dificultad |
|---|---|---|---|---|---|
| Atheros ath9k (AR9280/9380/9462) | **No necesita** (PCIe) | No aplica | ISC (permisivo) | SoftMAC: el host hace casi todo | Alta en pila 802.11, baja en hardware |
| Qualcomm ath10k (QCA6174/9377/988x) | Sí, `firmware-*.bin` + `board.bin` | Redistribuible sin modificar, sin ingeniería inversa | ISC en su mayor parte | FullMAC vía WMI/HTT | Muy alta |
| MediaTek mt76/mt7921 (MT7921/7922) | Sí, patch MCU + RAM code | Redistribuible para dispositivos MediaTek, no como parte del kernel Linux ni bajo GPL | ISC, migrando a BSD-3-Clause-Clear (salvo mt76x0, GPL) | FullMAC-ish (Connac MCU) | Muy alta |
| Intel iwlwifi (AX200/AX201/BE200) | Sí, `.ucode` + `.pnvm` | Redistribuible, sin modificación permitida | Dual GPL/BSD en gran parte (verificar archivo por archivo) | FullMAC (MVM/MLD) | La más alta |
| Realtek rtw88/rtw89 (8822CE, 8852) | Sí, `rtw88/`/`rtw89/` | Redistribuible sin modificar, sin ingeniería inversa, patente solo con SO de licencia OSI | Dual BSD/GPL por política de Realtek | SoftMAC-ish con firmware de ayuda | Alta |

## Familia por familia

### 1. Atheros ath9k — la única sin firmware

La documentación oficial de Linux Wireless describe ath9k como «un driver
completamente FOSS para todos los chipsets Atheros IEEE 802.11n
PCI/PCI-Express y AHB», y Debian lo resume sin rodeos: no requiere HAL
binario y **no se requiere cargar firmware desde el espacio de usuario**.
La FSF celebró en su día exactamente eso: el driver ath9k no requiere
blobs propietarios. El código de referencia está bajo licencia ISC,
permisiva, así que se puede estudiar y reutilizar con atribución sin
contaminar la licencia MIT del kernel.

El precio es otro: ath9k es SoftMAC, es decir, la tarjeta es «tonta» y el
host implementa la MAC 802.11 casi entera: colas de transmisión con
agregación A-MPDU, control de tasa (Minstrel), calibración de RF con
tablas de inicialización por chipset (initvals), lectura de EEPROM,
gestión de energía, escaneo, asociación y cifrado por hardware o por
software. En Linux eso lo reparten mac80211 (decenas de miles de líneas)
y el driver. En ChaseOS habría que construir una pila 802.11 propia
mínima: modo estación, WPA2-PSK, escaneo, asociación, DHCP encima. Es
trabajo grande pero **entendible y depurable**: todo el comportamiento
está en código abierto que se puede leer, sin una caja negra que responda
con asserts indescifrables.

Limitación práctica seria: es hardware de la era 802.11n (AR9280, AR9380,
AR9462, AR9485). Se consigue barato en formato mini-PCIe para pruebas,
pero ningún portátil moderno lo trae de fábrica, y en equipos con lista
blanca de BIOS (varios HP/Lenovo de la época) puede ni arrancar. Sirve
para aprender y prototipar la pila; no resuelve el WiFi del equipo
principal de Lucas si ese equipo trae Intel o Realtek soldado o en M.2.

Nota: ath9k_htc (USB, AR9271) sí carga firmware, pero ese firmware es de
los pocos genuinamente libres (BSD/GPL-2+/MIT según el inventario de
firmware libre de Gentoo) y el chip USB es fácil de conseguir para
pruebas sin abrir el equipo. Es un candidato serio como primer objetivo
si se prefiere USB sobre PCIe, a costa de necesitar primero una pila USB
madura (enumeración, bulk endpoints, URB equivalentes).

### 2. Qualcomm Atheros ath10k — FullMAC con WMI

ath10k (QCA6174, QCA9377, QCA988x, QCA4019) ya es la generación moderna:
firmware propietario redistribuible bajo `LICENSE.QualcommAtheros_ath10k`,
que permite reproducir y redistribuir en forma binaria, sin modificación,
solo para usarlo con un chipset Qualcomm Atheros, reproduciendo el aviso
de copyright, sin usar el nombre para promocionar y **sin ingeniería
inversa, descompilación ni desensamblado**. Incluye una licencia de
patentes limitada y gratuita sobre el propio firmware. El archivo
`WHENCE` lo registra como «Licence: Redistributable» para cada
`firmware-*.bin` y `board.bin` (este último lleva datos de calibración
por placa, y elegir el board file equivocado degrada o rompe la radio).

El código del driver en Linux es en su mayor parte ISC, heredado de la
época Atheros, lo cual es una ventaja legal real frente a otros. Pero la
arquitectura es FullMAC: el host habla con el firmware por dos canales,
WMI (comandos de gestión: escanear, conectar, claves) y HTT (datos), sobre
anillos DMA CE (Copy Engine) por PCIe. Hay que implementar el transporte,
el protocolo WMI con sus TLV, la carga de firmware y board data, la
negociación de capacidades y el manejo de eventos asíncronos del
firmware. La documentación pública es, en la práctica, el propio código
del driver: no hay datasheet público del chipset ni especificación WMI
publicada por Qualcomm. FreeBSD, que reutiliza drivers Linux de licencia
permisiva vía LinuxKPI, reporta ath10k «casi resuelto» para modo estación
pero ath11k/ath12k aún pendientes, lo que da una medida honesta del
esfuerzo incluso reutilizando el driver entero.

### 3. MediaTek mt76 / MT7921 — moderno, barato, código permisivo

MediaTek es hoy el WiFi 6 más común en portátiles económicos y en placas
M.2 de repuesto (MT7921/MT7922, y MT7925 para WiFi 7). El firmware
(`WIFI_MT7961_patch_mcu_1_2_hdr.bin`, `WIFI_RAM_CODE_MT7961_1.bin` y
equivalentes) está en linux-firmware como redistribuible bajo
`LICENCE.mediatek`. El texto de esa licencia concede permiso para usar y
redistribuir los archivos de firmware para dispositivos con chipsets
MediaTek, **pero no como parte del kernel Linux ni en ninguna forma que
obligue a cubrirlos con la GPL/LGPL**: en la práctica, se envían como
archivos separados, no enlazados dentro del binario del kernel. Para
ChaseOS eso significa diseñar el cargador de firmware para leer archivos
desde el sistema de archivos o una partición de firmware, no embeberlos
con `include_bytes!` en el kernel, hasta tener una lectura legal más
fina. El firmware antiguo de Ralink/MediaTek (mt7662 y familia) va bajo
`LICENCE.ralink_a_mediatek_company_firmware`, redistribuible sin
modificar, sin ingeniería inversa y con licencia de patentes limitada a
combinaciones con un sistema operativo de licencia aprobada por la OSI.

El código mt76 en Linux nació bajo ISC y MediaTek pidió migrarlo a
BSD-3-Clause-Clear para mayor claridad legal; quedan fuera mt76x0 (GPL
2.0) y dos archivos de mt7615 por aclarar. Es decir, la referencia para
MT7921 es permisiva y reutilizable con atribución. La dificultad técnica,
sin embargo, es alta: arquitectura Connac con MCU, comandos por buzón
con TLV, carga de patch y RAM code con semáforos, anillos DMA con
descriptores propios, calibración, coexistencia Bluetooth y una cantidad
grande de registros de inicialización cuyo significado solo consta en el
código. FreeBSD lo tiene «en curso» (MT7921/7922 y MT7925 como objetivos
principales), todavía no como driver entregado, señal de que ni
reutilizando el código Linux es trivial.

### 4. Intel iwlwifi — el más común y el más duro

Intel (AX200, AX201, AX210, BE200) es probablemente lo que trae el equipo
principal de Lucas y la mayoría de portátiles. El firmware
(`iwlwifi-*.ucode` más `.pnvm` en generaciones recientes) se distribuye
desde linux-firmware bajo `LICENCE.iwlwifi_firmware`, clasificado por las
distribuciones como «Redistributable, no modification permitted». La
documentación oficial de iwlwifi confirma que el firmware se distribuye
por separado bajo su licencia y se carga con la infraestructura
firmware_class; también deja ver la complejidad de versionado: cada
generación tiene su API de firmware, hay versiones finales por chipset
(por ejemplo, 3160/7260/7265 quedaron en `-17.ucode`, 3168/7265D en
`-29.ucode`) y emparejar driver y firmware equivocados es una fuente
clásica de fallos.

El código iwlwifi es en gran parte dual GPL/BSD, lo que en teoría permite
tomar la vía BSD con atribución, pero hay que verificar el SPDX archivo
por archivo antes de reutilizar nada, porque no todo el árbol comparte
licencia. Aun así, es la familia más difícil de las cinco: interfaz de
comandos de host enorme y cambiante entre generaciones (DVM, MVM, MLD),
firmware firmado, paging de firmware en memoria del host, calibraciones,
LAR (restricciones regulatorias por ubicación que limitan incluso el modo
AP a 2.4 GHz), coexistencia Bluetooth y asserts de firmware sin
decodificación pública. No hay datasheet público: los diseños de comandos
viven solo en el código del driver Linux. Quien ha escrito un iwlwifi
desde cero para otro sistema lo describe como trabajar contra una caja
negra donde el único método fiable acaba siendo capturar lo que hace el
driver que funciona y comparar. FreeBSD lo entrega reutilizando el driver
Linux casi sin modificar vía LinuxKPI, que es exactamente la vía que un
kernel propio en Rust no tiene.

### 5. Realtek rtw88/rtw89 — común y con doble licencia declarada

Realtek (RTL8822CE/8821CE en rtw88, RTL8852 en rtw89) es el otro WiFi
habitual en portátiles HP y económicos. Su firmware (`rtlwifi/`, `rtw88/`,
`rtw89/`) va bajo `LICENCE.rtlwifi_firmware.txt`: redistribución y uso en
forma binaria, sin modificación, reproduciendo el aviso, sin ingeniería
inversa, y con licencia de patentes mundial y gratuita **solo en la
medida en que la patente sea necesaria para usar el software solo o en
combinación con un sistema operativo licenciado bajo una licencia de
código abierto aprobada por la OSI**. ChaseOS es MIT, que es licencia
aprobada por la OSI, así que en principio encaja, pero es un punto a
confirmar con lectura legal antes de distribuir, no a dar por hecho.

En el código, Realtek mantiene una política declarada de doble licencia
BSD/GPL para rtw88 (confirmada en la lista linux-wireless en diciembre de
2026 a propósito de archivos nuevos: «esta es la política que Realtek
quiere»), lo que abre la vía BSD con atribución. Técnicamente rtw88 es
más SoftMAC que Intel o ath10k: el firmware ayuda (descarga de código,
coexistencia, ahorro de energía) pero el host hace más trabajo de MAC,
con tablas de registros de inicialización y calibración muy extensas por
chip. Esas tablas son el corazón del problema: miles de escrituras de
registros cuyo porqué no está documentado fuera del código. FreeBSD
entrega rtw88 y rtw89 reutilizando el código Linux vía LinuxKPI.

## La dificultad que no es del chipset: la pila 802.11

Sea cual sea la familia, el driver es solo la mitad. Un kernel propio
necesita además:

- **Pila 802.11**: escaneo, autenticación, asociación, reasociación,
  gestión de claves, agregación, colas por categoría de acceso (WMM),
  control de tasa en SoftMAC, dominio regulatorio (canales y potencias
  legales en Colombia, no copiar tablas de otro país sin pensar).
- **WPA2/WPA3**: supplicant con 4-way handshake, PBKDF2/PMK, CCMP/GCMP;
  WPA3-SAE añade Dragonfly. Es criptografía estándar y documentada, pero
  hay que implementarla o portarla con licencia compatible.
- **Transporte**: PCIe con DMA coherente, MSI/MSI-X, IOMMU si el equipo
  lo activa, gestión de energía PCIe (ASPM suele romper WiFi si se
  configura mal), y en USB, una pila USB completa.
- **Carga de firmware**: leer archivos separados en tiempo de ejecución
  (también por la licencia MediaTek), verificar tamaños y versiones,
  manejar el reinicio del firmware cuando se cuelga.
- **Depuración sin red**: el WiFi es justo lo que no funciona cuando más
  se necesita; hacen falta logs por serial o a disco y un equipo de
  pruebas dedicado, porque QEMU no emula ninguno de estos chipsets.

Estimación honesta, para una persona con ayuda de agentes y hardware de
prueba en mano: pila 802.11 mínima en modo estación con WPA2-PSK, de 2 a
4 meses de trabajo sostenido; primer driver SoftMAC (ath9k) funcional
encima, de 2 a 3 meses más; primer driver FullMAC (mt7921 o ath10k), de
4 a 8 meses más por familia, con mucha incertidumbre por los cuelgues de
firmware sin decodificar. Intel, más. Esto no es un fin de semana ni una
etapa del roadmap actual: es un proyecto dentro del proyecto, y conviene
tratarlo como tal, después de tener red cableada (Ethernet e1000/e1000e o
virtio-net) funcionando, que es órdenes de magnitud más fácil y da la
base de red (IP, DHCP, DNS, TCP) que el WiFi reutilizará.

## Orden recomendado y plan por etapas

El orden depende de la meta, y hay que decirlo claro: si la meta es
**aprender y prototipar**, manda ath9k; si la meta es **que funcione en
el equipo de Lucas**, manda el chipset que ese equipo traiga, sea cual
sea, y el primer paso es inventariarlo. El plan siguiente combina ambas:
prototipo donde se puede depurar, producción donde está el hardware.

- **Etapa 0 — Inventario (antes de escribir una línea).** Identificar el
  WiFi exacto del HP de Lucas y de cualquier equipo de prueba: PCI ID,
  formato (M.2/mini-PCIe/soldado), lista blanca de BIOS. Comprar o
  conseguir la tarjeta de prototipo (AR9280/AR9462 mini-PCIe o AR9271
  USB) y, si el equipo principal es Intel o Realtek, una tarjeta M.2
  MT7921 de repuesto como objetivo moderno, porque es barata, común y su
  código de referencia es permisivo.
- **Etapa 1 — Red cableada y pila IP.** virtio-net en QEMU y e1000/e1000e
  en hardware real, con DHCP, ARP, IP, UDP/TCP mínimos. Sin esto, el
  WiFi no tiene a qué conectarse ni cómo probarse.
- **Etapa 2 — Pila 802.11 mínima + WPA2-PSK** contra un punto de acceso
  de laboratorio, probada primero con un driver simulado o con ath9k.
  Criterio de salida: asociarse a una red WPA2, obtener IP por DHCP y
  hacer ping al router, con logs reproducibles.
- **Etapa 3 — ath9k (o ath9k_htc USB) como primer hardware real.** Sin
  firmware, código ISC de referencia, todo depurable. Criterio: escaneo
  con lista de redes, asociación WPA2, tráfico sostenido y reconexión.
- **Etapa 4 — MediaTek MT7921** como primera familia moderna FullMAC:
  firmware redistribuible como archivos separados, código ISC/BSD-3-Clear
  de referencia. Aquí se construye el cargador de firmware genérico que
  luego sirve para las demás.
- **Etapa 5 — La familia del equipo principal** (Intel AX200/201 o
  Realtek 8822CE/8852, según inventario), reutilizando pila, supplicant
  y cargador. Intel al final por dificultad, salvo que el inventario
  obligue a adelantarlo, en cuyo caso se asume el costo con los ojos
  abiertos.
- **ath10k** queda como alternativa a la etapa 4 si aparece hardware
  QCA6174/9377 a mano: misma clase de dificultad que mt7921, código ISC,
  pero hardware menos común en equipos nuevos.

## Veredicto honesto

Firmware redistribuible hay en las cinco familias, y en las cinco se
puede enviar ChaseOS con el firmware como archivos separados incluyendo
sus avisos de licencia, sin modificarlo y sin ingeniería inversa. Eso no
es el freno. El freno es que **ninguna familia moderna publica
documentación de hardware suficiente**: no hay datasheets públicos ni
especificaciones de la interfaz host-firmware; la única documentación
real es el código del driver de Linux (y, vía LinuxKPI, el de FreeBSD).
Por eso la licencia de ese código importa tanto como la del firmware: en
ath9k, ath10k, mt76 y rtw88/rtw89 hay vía permisiva (ISC/BSD) para
estudiar y reutilizar con atribución; en iwlwifi hay que verificar
archivo por archivo. Y por eso la recomendación no es «empezar por Intel
porque es lo que hay», sino prototipar donde el comportamiento es
observable (ath9k, sin firmware) y llegar a Intel o Realtek con la pila
ya probada. Quien prometa WiFi moderno en un kernel propio en semanas
está vendiendo humo; con el plan por etapas es un objetivo de meses,
alcanzable y con cada etapa verificable en hardware real.

Límites de esta investigación: se basó en documentación oficial de Linux
Wireless/kernel.org, textos de licencia de linux-firmware reproducidos
por distribuciones y registros de paquetes, el informe de estado de
FreeBSD y la lista linux-wireless; no se leyó código fuente de drivers ni
se verificó el chipset concreto del equipo de Lucas, que es la etapa 0.
Las cláusulas de patentes condicionadas a licencias OSI (Realtek,
Ralink/MediaTek antiguo) y la prohibición MediaTek de distribuir el
firmware como parte del kernel merecen una lectura legal antes de la
primera distribución pública de ChaseOS con firmware incluido.

## Fuentes

- Linux Wireless, documentación de ath9k («completamente FOSS»):
  https://wireless.docs.kernel.org/en/latest/en/users/drivers/ath9k.html
- Debian Wiki, ath9k (sin HAL binario, sin firmware desde usuario):
  https://wiki.debian.org/ath9k
- FSF, anuncio del driver ath9k sin blobs propietarios:
  https://www.fsf.org/news/ath9k/?set_language=ja
- Linux Wireless, documentación de iwlwifi (firmware separado, versiones
  por chipset): https://wireless.docs.kernel.org/en/latest/en/users/drivers/iwlwifi.html
- Linux Wireless, requisitos para drivers nuevos (firmware en
  linux-firmware con licencia que permita redistribución):
  https://wireless.docs.kernel.org/en/latest/en/developers/documentation/submittingpatches.html
- Licencia del firmware ath10k (texto en linux-firmware):
  https://kernel.googlesource.com/pub/scm/linux/kernel/git/matthias.bgg/linux-firmware/+/f1100ddf581f49aa79a54b56fe6ef0815a7ae57e/LICENSE.QualcommAtheros_ath10k
- Registro de la licencia QCA en ScanCode LicenseDB:
  https://scancode-licensedb.aboutcode.org/qca-linux-firmware.html
- Actualización de firmware MT7921 en linux-firmware (WHENCE:
  redistribuible, LICENCE.mediatek):
  https://lists.openwall.net/linux-kernel/2026/12/11/139
- Texto de LICENCE.mediatek (redistribuir para dispositivos MediaTek, no
  como parte del kernel Linux ni bajo GPL):
  https://github.com/derv82/wifit3/blob/master/src/wifit3/chips/mt7601u/assets/LICENCE.mediatek
- Texto de la licencia Ralink/MediaTek antigua (patente solo con SO de
  licencia OSI):
  https://github.com/derv82/wifit3/blob/master/src/wifit3/chips/mt76x2u/assets/LICENCE.ralink_a_mediatek_company_firmware
- Texto de LICENCE.rtlwifi_firmware.txt de Realtek (redistribuible sin
  modificar, patente condicionada a licencia OSI):
  https://github.com/kismetwireless/kismet/blob/master/capture_userspace_usb_wifi/userspace-wifi/firmware/rtw88/LICENCE.rtlwifi_firmware.txt
- Copyright del paquete linux-firmware-realtek en Ubuntu (rtw88/rtw89 bajo
  la licencia Realtek redistribuible):
  https://launchpad.net/ubuntu/tenacious/+source/linux-firmware-realtek/+copyright
- Política de doble licencia BSD/GPL de rtw88, lista linux-wireless,
  2026-12-22: https://lists.openwall.net/linux-kernel/2026/12/22/73
- Relicencia de mt76 de ISC a BSD-3-Clause-Clear (mt76x0 sigue GPL):
  https://git.ti.com/cgit/ti-linux-kernel/ti-linux-kernel/log/drivers/net?ofs=100&showmsg=1
- FreeBSD, informe LinuxKPI 802.11 (iwlwifi/rtw88/rtw89 entregados, mt76
  en curso, ath10k casi, ath11k/ath12k pendientes):
  https://www.freebsd.org/status/report-2026-01-2026-03/lkpi-wireless/
- Inventario de firmware libre frente a redistribuible (ath9k_htc libre,
  ath10k+ propietario): https://git.lainos.net/lainOS/lainOS-layer-03/raw/branch/main/nonfree-firmware-policy.md
