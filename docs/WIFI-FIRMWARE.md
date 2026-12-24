# Firmware WiFi bajo demanda — catálogo, licencias y puerta segura (M-444)

Autor: Lucas Mateo Tabares Franco · Carril 5 de M-444, 2026-12-24.

Casi ninguna tarjeta WiFi funciona sin un archivo de arranque
(firmware) del fabricante. Ese archivo no es código de Chase ni
del kernel: es un binario cerrado que se carga en la tarjeta. La
pregunta que manda no es técnica sino legal: **¿el fabricante dio
permiso escrito para repartir ese archivo?** Si sí, Chase lo puede
descargar bajo demanda para la tarjeta presente, sin modificar y
entregando la licencia junto al archivo. Si no, Chase no lo
descarga, no lo mete en la ISO y no lo reparte, aunque técnicamente
pudiera copiarlo.

Este documento es la tabla verificada en la fuente. El código que
la hace cumplir vive en `controladores-go/wifi_firmware.go` y
reusa el diseño existente de controladores bajo demanda
(`Device`, `Entry`, `LicenseGate`, `BasicClass`, huella SHA-256 y
firma Ed25519). Las pruebas del anfitrión están en
`controladores-go/wifi_firmware_test.go`.

## Tabla de licencias por familia (verificada el 2026-12-24)

La fuente general es el repositorio `linux-firmware`: su regla de
admisión dice que todo firmware aceptado debe ser redistribuible
para cualquiera, sin regalías, y que cada archivo se registra en
`WHENCE` con su licencia y el archivo `LICENCE.*` que la contiene
(repositorio oficial: https://gitlab.com/kernel-firmware/linux-firmware.git).
Para cada familia se leyó además el texto de su licencia, no solo
el título.

| Familia | Archivo de licencia | ¿Se puede repartir? | Condiciones que Chase cumple | Fuente leída |
|---|---|---|---|---|
| Intel `iwlwifi` | `LICENCE.iwlwifi_firmware` | Sí, binario sin modificar | Conservar aviso de derechos de autor y entregar la licencia; prohibido desarmar o cambiar el archivo | https://kernel.googlesource.com/pub/scm/linux/kernel/git/hansg/linux-firmware/+/refs/tags/20201218/LICENCE.iwlwifi_firmware |
| Qualcomm Atheros `ath10k`/`ath11k`/`ath12k` | `LICENSE.QualcommAtheros_ath10k` | Sí, binario sin modificar | Solo para usarlo con un chip Qualcomm Atheros; conservar aviso y licencia; prohibido desarmar o cambiar | https://kernel.googlesource.com/pub/scm/linux/kernel/git/kyle/linux-firmware/+/aa23d3665d9f0272f911d8203246f24f2ac56448/LICENSE.QualcommAtheros_ath10k |
| MediaTek `mt76` (mt7921/mt7922/mt7925 y anteriores) | `LICENCE.mediatek` | Sí, para aparatos con chips MediaTek | Archivo separado, nunca dentro del kernel ni bajo GPL; Chase lo reparte sin modificar y con su licencia. Algunos archivos viejos usan `LICENCE.ralink_a_mediatek_company_firmware`: el manifiesto debe nombrar la licencia exacta de cada archivo o se rechaza | https://github.com/kismetwireless/kismet/blob/master/capture_userspace_usb_wifi/userspace-wifi/firmware/mediatek/LICENCE.mediatek |
| Realtek `rtw88`/`rtw89`/`rtlwifi` | `LICENCE.rtlwifi_firmware.txt` | Sí, binario sin modificar | Conservar aviso de derechos de autor y entregar la licencia; prohibido desarmar o cambiar | https://github.com/kismetwireless/kismet/blob/master/capture_userspace_usb_wifi/userspace-wifi/firmware/rtw89/LICENCE.rtlwifi_firmware.txt |
| Broadcom `brcmfmac` | `LICENCE.broadcom_bcm43xx` | Sí, completo y sin modificar | Solo para el chip Broadcom para el que fue hecho; entregar copia del acuerdo; prohibido cambiar o desarmar. Algunos archivos `cyfmac` son de Cypress con `LICENCE.cypress`: el manifiesto debe nombrar la licencia exacta de cada archivo o se rechaza | https://chromium.googlesource.com/chromiumos/third_party/linux-firmware/+/1504f6418d1a2ba7a9b69f92740b03ce7b21a28b/LICENCE.broadcom_bcm43xx |
| Qualcomm Atheros `ath9k_htc` abierto 1.4.0 | `LICENCE.open-ath9k-htc-firmware` | Sí, con código fuente público | Conservar avisos y licencia; Chase igual lo carga sin modificar para que la huella firmada valga | https://git.ceph.com/?p=linux-firmware.git;a=blob;f=LICENCE.open-ath9k-htc-firmware;h=36655b72b57b8f8e2284487bda497a4efbef996f;hb=9dba680579f4071b06b659242cdaf7ab9a959fc4 |
| Broadcom `b43`/`b43legacy` | — (sin permiso) | **No** | Broadcom no publicó este firmware ni permitió repartirlo; hay que sacarlo del controlador propietario y las distribuciones no pueden redistribuir lo extraído. Chase no lo descarga ni lo empaqueta; la persona tendría que obtenerlo por su cuenta desde la fuente oficial o usar otra tarjeta | https://wireless.docs.kernel.org/en/latest/en/users/drivers/b43/firmware.html |
| Familia desconocida | — | **No** | Sin licencia verificada no hay permiso: no se inventa archivo, no se baja uno parecido y se explica en español sencillo | Regla de la casa (puerta de licencias, `docs/FILOSOFIA.md`) |

Identificadores en el código: cada familia redistribuible lleva un
`LicenseRef-*` propio (`LicenseRef-LICENCE-iwlwifi-firmware`,
`LicenseRef-LICENSE-QualcommAtheros-ath10k`,
`LicenseRef-LICENCE-mediatek`,
`LicenseRef-LICENCE-rtlwifi-firmware`,
`LicenseRef-LICENCE-broadcom-bcm43xx`,
`LicenseRef-LICENCE-open-ath9k-htc-firmware`) y el nombre exacto
del archivo de licencia que debe viajar junto al firmware.

## Cómo funciona la puerta

1. **Solo hardware presente.** `SeleccionarDescargasWifi` recibe
   las tarjetas detectadas y los manifiestos firmados, y solo
   considera manifiestos del dispositivo exacto presente
   (bus + vendedor + dispositivo). El firmware de una tarjeta
   ausente ni se mira: nada de descargar el catálogo completo.
2. **Puerta de redistribución antes de descargar.**
   `PuertaRedistribucionWifi` exige familia catalogada y
   redistribuible, licencia declarada **idéntica** a la verificada
   en la fuente y archivo de licencia nombrado. Un manifiesto que
   se declare `redistributable=true` con una licencia inventada o
   de otra familia se rechaza igual, aunque venga firmado. La
   familia `broadcom-b43` está catalogada como no redistribuible a
   propósito, para que el rechazo sea explícito y explicado.
3. **Firma antes de descargar.** La firma Ed25519 cubre el
   manifiesto completo (familia, nombre de archivo, versión,
   archivo de licencia y el `Entry` canónico con huella, licencia
   y dispositivo). Cambiar cualquier campo tras firmar rompe la
   firma, igual que en el manifiesto v2 de controladores.
4. **Huella después de descargar.** `VerificarYPlanificarWifi`
   revalida todo y exige que el SHA-256 de los bytes recibidos sea
   exactamente el firmado. Archivo alterado, vacío o de otra
   tarjeta: rechazo en español sencillo y no se carga.
5. **Carga como blob separado.** El plan carga el archivo sin
   tocar un byte, nunca enlazado dentro del kernel MIT, con la
   licencia entregada junto al archivo, caché firmada y reversión
   a la foto previa si la tarjeta no responde.
6. **Puerta de empaquetado.** `ValidarPaqueteWifi` impide que un
   firmware propietario, desconocido o sin su licencia entre en
   una ISO, un paquete o un espejo de Chase.

Nombres de archivo: solo rutas relativas limpias dentro de la
carpeta de firmware y con el prefijo de su familia
(`iwlwifi-`, `ath11k/`, `mediatek/`, `rtw89/`, `brcm/brcmfmac`,
`ath9k_htc/`). Rutas absolutas, `..` o barras invertidas se
rechazan antes de descargar.

## Rechazo en español sencillo

Cada rechazo empieza con «No puedo usar este WiFi todavía:» y
explica la causa y la salida en palabras simples. Ejemplos reales
de las pruebas:

- Propietario: «el fabricante de esta tarjeta (Broadcom, familia
  b43/b43legacy) no dio permiso escrito para repartir su archivo
  de arranque, así que Chase no lo puede descargar ni meter en la
  ISO…»
- Alterado: «el archivo que llegó no es el mismo que firmó Chase:
  su huella de seguridad cambió… así que no lo cargo.»
- Desconocido: «no tengo catalogado un archivo firmado para tu
  tarjeta WiFi… No voy a inventar uno ni bajar uno parecido.»

## Pruebas del anfitrión

`cd controladores-go && go test -race ./... && go vet ./...`

Las pruebas nuevas (`wifi_firmware_test.go`) comprueban: catálogo
con fuente, fecha y licencia nombrada por familia; aceptación de
una familia redistribuible solo para el hardware presente;
rechazo del propietario b43 aunque el manifiesto firmado mienta;
rechazo de licencia ajena a la familia; rechazo de archivo
alterado, manifiesto alterado, clave no confiable y ruta que
escapa; rechazo de desconocido y de hardware ausente en español
sencillo; y paquete válido solo con redistribuibles con su
licencia. Los bytes de las pruebas son de juguete: en el repo no
vive ningún firmware binario real.

## Límites honestos

- Esto es la puerta legal y segura de selección, descarga y
  carga, probada en el anfitrión. **No es un controlador WiFi**:
  el kernel Rust todavía no habla con ninguna tarjeta WiFi, y
  este documento no anuncia WiFi funcionando.
- El descargador de red y el catálogo firmado real (manifiestos
  por dispositivo exacto, firmados con la clave confiable de
  Chase y con la huella de cada archivo publicado) son el
  siguiente paso; sin manifiesto firmado para el modelo exacto,
  la puerta rechaza, como debe ser.
- La licencia se verifica por familia y por archivo: si un
  archivo concreto de una familia trae otra licencia (casos
  MediaTek/Ralink y Broadcom/Cypress anotados en la tabla), el
  manifiesto se rechaza hasta catalogar esa licencia aparte. Es
  un rechazo seguro a propósito, no un hueco.
- Los identificadores de vendedor del catálogo son pista de
  emparejamiento, no autorización: sin manifiesto firmado para el
  dispositivo exacto no se descarga nada.
