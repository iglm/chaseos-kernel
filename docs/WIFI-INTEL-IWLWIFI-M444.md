# WiFi Intel (iwlwifi) en el kernel Rust de ChaseOS — M-444 carril 4

Fecha: 2026-12-24. Base: `iglm/chaseos-kernel` (la orden citaba
`81ae0e1`; el clon local de trabajo estaba en `93745d2`, etapa 12t,
y sobre ese se hizo esta rama `m444-wifi-intel`).

## Veredicto en una frase

Intel es viable como primera familia WiFi de ChaseOS **solo** si se
elige una tarjeta discreta MVM concreta —recomendada la **AX200**,
candidatas la 8265 y la 9260 si ya están en el equipo de Lucas— y
se acepta que el trabajo grande no es «el driver» sino la pila
802.11 completa que hoy no existe en el kernel. Hoy, con lo
entregado en esta rama, **el WiFi no funciona**: hay detección PCI
clasificada, validación de nombre/contenedor de firmware y
compuertas de estado probadas en host. No hay escaneo, no hay
asociación y no hay datos, y nada de eso se declara.

## Qué existe hoy en ChaseOS y qué falta

El kernel ya escanea todo el bus PCI por puertos `0xCF8/0xCFC`
(`report_pci` en `kernel-rust/src/main.rs`, buses 0–255 con
funciones múltiples) y ya tiene red cableada virtual: virtio-net
legacy con ARP, IPv4/ICMP, DHCP, DNS y TCP probados en QEMU. Eso
significa que la mitad «IP» del problema tiene base reutilizable
cuando exista una interfaz WiFi que entregue tramas Ethernet.

Lo que no existe, y es la mayor parte del trabajo:

1. **Transporte PCIe real para iwlwifi**: mapear BAR0 MMIO,
   registros CSR, encendido del MAC, RF-kill, DMA con colas de
   comandos, RX y TX (en familias nuevas, multicolal), interrupción
   MSI/MSI-X o sondeo disciplinado, y recuperación cuando el
   firmware afirma (assert) y hay que reiniciarlo.
2. **Carga de firmware**: leer el archivo `.ucode` que aporte el
   usuario, validar su contenedor TLV, cargar imagen INIT, esperar
   la notificación ALIVE, cargar imagen runtime (con paginación en
   familias nuevas), aplicar el `.pnvm` cuando la familia lo exige
   y leer la NVM/OTP para saber MAC, antenas y canales.
3. **Comandos de host versionados**: la API entre driver y firmware
   cambia con la versión del firmware (el número final del nombre,
   p. ej. `-77`, `-86`). Cada comando (contexto PHY, contexto MAC,
   estación, escaneo, claves) tiene formato propio por generación.
4. **Pila 802.11**: escaneo activo/pasivo, autenticación abierta,
   asociación, RSN/WPA2-PSK con el apretón de 4 vías y CCMP,
   agregación de bloques (Block Ack), control de tasa, ahorro de
   energía, coexistencia con Bluetooth y dominio regulatorio
   (LAR/pnvm decide qué canales y potencias son legales).
5. **Integración**: conectar esa interfaz con el ARP/IP/DHCP que
   ya existe, suspender/reanudar y el interruptor físico de radio.

Como medida honesta de complejidad: en Linux esto lo hacen entre
`iwlwifi` + `iwlmvm`/`iwlmld` + `mac80211` + `cfg80211`, y ni
siquiera así hay AP en 5 GHz (la documentación de kernel.org lo
declara limitado a 2.4 GHz por LAR). OpenBSD, con un driver
mucho más recortado (`iwm` para 7000/8000/9000 e `iwx` para
AX200/201/210/211), declara que `iwx` no usa ninguna capacidad
802.11ax de la tarjeta, y FreeBSD declara que su `iwm` solo
soporta 802.11a/b/g. Es decir: un primer WiFi usable en ChaseOS
—estación WPA2-PSK en 2.4/5 GHz, una sola cola, sin roaming, sin
AP, sin monitor, sin WPA3, sin HE/EHT— ya es un proyecto grande,
y prometer más que eso al inicio sería inventar.

## Veredicto por familia

| Familia | Ejemplos | Firmware | Veredicto |
|---|---|---|---|
| Heredada DVM | 1000, 2000, 5000, 6000, 6205, 6300 | `iwlwifi-6000g2a-6.ucode` y parientes | **Rechazar.** Es otro opmode entero (`iwldvm`), con gestión de energía desactivada en Linux desde 3.17 y coexistencia Bluetooth floja según la propia documentación. Duplica el trabajo para hardware en retirada. |
| 3945/4965 e ipw2100/2200 | PRO/Wireless viejas | otros drivers (`iwlegacy`, `ipw*`) | **Rechazar.** Ni siquiera son iwlwifi. |
| MVM 7000 | 3160, 3165, 3168, 7260, 7265/7265D | `-17` (3160/7260/7265) y `-29` (7265D/3165/3168), congelado | **Candidata** si el equipo de Lucas ya la trae. Firmware congelado = API quieta, y OpenBSD `iwm` sirve de referencia legible. Contra: hardware viejo y la trampa 7265 contra 7265D (revisión PCI `0x210` = D, cambia el archivo). |
| MVM 8000 | 8260, 8265 | `iwlwifi-8000C-36.ucode`, `iwlwifi-8265-36.ucode`, congelado | **Candidata** en las mismas condiciones. La 8265 discreta es de las tarjetas más comunes en portátiles de su época. |
| MVM 9000 | 9260 discreta; 9461/9462/9560 CNVi | `iwlwifi-9260-th-b0-jf-b0-46.ucode`, `iwlwifi-9000-pu-b0-jf-b0-46.ucode`, congelado en `-46` | **Candidata la 9260 discreta.** Las CNVi (9560 y parientes) solo detectar: el MAC vive en el chipset y el módulo es solo radio, así que dependen de la plataforma. |
| **AX200 discreta** | Wi-Fi 6, PCIe `8086:2723` | `iwlwifi-cc-a0-<api>.ucode`, sin `.pnvm` en las listas revisadas | **Primer objetivo recomendado** si se elige tarjeta de banco: discreta (no depende del chipset), común, sin la regulatoria 6 GHz del pnvm, y con referencia OpenBSD `iwx` que ya la hace funcionar sin usar 802.11ax. Se puede aspirar a WPA2/VHT primero y dejar HE para después. |
| AX201/AX203/AX101 CNVi | integradas Wi-Fi 6 | variantes `Qu`/`QuZ` con radio `hr`/`jf` | **Solo detectar.** El prefijo exacto depende de la radio compañera y del chipset; es el peor sitio para estrenar el camino. |
| AX210 discreta | Wi-Fi 6E, PCIe `8086:2725` | `iwlwifi-ty-a0-gf-a0-<api>.ucode` **+** `iwlwifi-ty-a0-gf-a0.pnvm` | **Segundo objetivo**, reutilizando el camino AX200. Añade pnvm y regulatoria 6 GHz (LAR): sin eso, la banda de 6 GHz simplemente no debe encenderse. |
| AX211/AX411 CNVi | integradas Wi-Fi 6E | variantes `so-a0-*` + pnvm | **Solo detectar**, por CNVi y por pnvm a la vez. |
| BE200 discreta / BE201-BE202 CNVi | Wi-Fi 7, `8086:272b` la BE200 | `iwlwifi-gl-c0-fm-c0-<api>.ucode` + pnvm; `bz-b0-fm-c0` en BE201 | **Solo detectar.** En Linux ya es otro opmode (`iwlmld`, MLO/EHT) con API todavía moviéndose. Estrenar WiFi con Wi-Fi 7 sería empezar por el tejado. |

Regla práctica que sale de la tabla: **una sola familia discreta
primero, y las CNVi nunca como estreno**. El identificador PCI
solo tampoco basta en varias familias: el subsistema y el tipo de
radio afinan el archivo exacto (9260 contra 9000, variantes `Qu`,
Killer con el mismo silicio y otra marca). La tabla definitiva
debe importarse y contrastarse contra la configuración de Linux
(`drv.c` y los `cfg` por familia), no copiarse de memoria ni de
esta página, que solo trae los identificadores verificados en
esta sesión.

## Firmware propietario: licencia verificada y ruta legal

El firmware es software propietario de Intel, distribuido
separado del driver. La licencia que acompaña a los archivos en
linux-firmware (`LICENCE.iwlwifi_firmware`, verificada en la
fuente el 2026-12-24) dice, en resumen fiel:

- Se permite redistribuir y usar **en forma binaria, sin
  modificación**, cumpliendo condiciones: reproducir el aviso de
  copyright y la exención en la documentación o materiales de la
  distribución, no usar el nombre de Intel ni de sus proveedores
  para avalar productos derivados sin permiso escrito, y **no**
  hacer ingeniería inversa, descompilación ni desensamblado.
- La licencia de patentes es limitada: cubre usar el software solo
  o **en combinación con un sistema operativo con licencia aprobada
  por la OSI**. ChaseOS es MIT, que es una licencia aprobada por
  la OSI, así que ese uso encaja en el texto.
- No se licencia hardware alguno y el software va «tal cual», sin
  garantías.

Con ese texto, redistribuir el blob intacto con su aviso sería
defendible. Aun así, **la ruta elegida para ChaseOS es no
redistribuir**, por tres razones que no son miedo sino diseño:
el repositorio y la ISO se declaran MIT y un blob propietario
dentro ensucia esa declaración; cada familia pide su archivo y
meterlos todos infla la imagen con firmware que la mayoría de
equipos no usará; y proyectos como OpenBSD leen las condiciones
como obligaciones contractuales y por política no incluyen el
firmware, dejando que el usuario lo descargue —precedente
respetable de la misma cautela—.

La carga bajo demanda, entonces, se diseña así:

1. **En el repo y en la ISO no va ningún `.ucode` ni `.pnvm`**,
   ni incrustado con `include_bytes!` ni «temporalmente».
2. El instalador o Chase, ya con red por cable o desde Debian,
   obtiene el archivo exacto que la tarjeta detectada pide, desde
   linux-firmware o del paquete de firmware de la distribución, y
   lo deja en una ruta conocida de la partición de arranque, p. ej.
   `EFI/chaseos/firmware/intel/`, **junto con el texto de la
   licencia de Intel**. El usuario también puede copiarlo a mano;
   el sistema debe decirle el nombre exacto que busca.
3. El kernel, al detectar la tarjeta, pide ese nombre concreto,
   valida prefijo, versión API dentro del rango que el driver
   declare compatible (mínimo/máximo, bajando de versión como hace
   Linux), contenedor TLV y tamaño, y lo carga **solo en el
   dispositivo**. Nunca lo modifica: ni un byte, ni renombrar una
   versión por otra para «que encaje», porque eso ya es tocar el
   binario fuera de lo permitido y además miente sobre la API.
4. Si el archivo no está, el sistema lo dice en claro —tarjeta
   detectada, firmware ausente, nombre esperado— y sigue sin
   WiFi. Nada de fallos silenciosos ni de «casi conectado».
5. Si algún día Lucas quiere un paquete opcional separado
   `chaseos-firmware-intel` que redistribuya los blobs intactos
   con su aviso, la licencia lo permite en los términos de
   arriba, pero sería una decisión suya por pieza, fuera del repo
   principal y marcado como no-MIT. No se hace en este carril.

Sobre el código del driver: muchos archivos de iwlwifi en Linux
son duales BSD/GPLv2 y otros son solo GPL. Para un kernel MIT, la
referencia segura de estudio es OpenBSD `iwm`/`iwx` (licencia
permisiva tipo ISC, con atribución) y la documentación pública;
lo que se escriba en ChaseOS debe ser código propio informado por
esas interfaces, sin copiar código GPL al kernel MIT y sin
desensamblar el firmware, que la licencia prohíbe expresamente.

## Lo entregado en esta rama

- `kernel-rust/src/iwlwifi.rs`: lógica pura `core`, sin asignación
  y sin E/S, lista para declararse `mod iwlwifi;` cuando el
  integrador lo apruebe (no se tocó `main.rs` para no pisar a los
  otros carriles de M-444). Trae:
  - `classify(vendor, device, class)`: clasifica por familia con
    veredicto, marca CNVi, prefijos de firmware y pnvm exigido.
    Exige vendedor Intel y clase `0x0280`; una Ethernet Intel o un
    Intel desconocido devuelven `None` en vez de inventar familia.
  - `decode_bar0`: decodifica BAR0 MMIO de 32/64 bits y rechaza
    bases en cero.
  - `firmware_api_version` y `pnvm_name_ok`: validan el nombre
    exacto esperado por familia, sin rutas ni `..`, y devuelven la
    versión API para el rango de compatibilidad futuro.
  - `parse_ucode_header` y `TlvIter`: validan el contenedor TLV
    del `.ucode` (magia `0x0a4c5749`, encabezado de 88 bytes, TLVs
    tipo/alternativa/longitud con relleno a múltiplo de 4 y guardas
    de límites). No interpretan secciones ni certifican que el
    firmware sea el de esa radio.
  - `BringUp`: la escalera de compuertas
    detectado → BAR → firmware verificado → INIT vivo → runtime
    vivo → NVM listo → escaneo → asociado → datos, sin saltos.
    `wifi_working()` solo es verdad en el último peldaño.
- `wifi-intel-host/`: arnés de host que incluye **el mismo
  archivo** del kernel (sin copia) y lo prueba con `cargo test`.
  Resultado en esta sesión: **11 pruebas, 11 pasan**, incluyendo
  que saltar de «detectado» a «escaneando» es error y que ni
  escanear ni asociar cuentan como WiFi funcionando. El archivo
  también compiló suelto con `rustc --crate-type rlib`.
- Este documento.

Lo que esto **no** prueba: ningún hardware real. QEMU no emula
una tarjeta iwlwifi, así que la siguiente evidencia tiene que
venir de una tarjeta física, y hasta entonces cada peldaño nuevo
se declara con su prueba o no se declara.

## Ruta siguiente, por peldaños con evidencia

1. **Identificar la tarjeta real de Lucas** (su HP y cualquier
   equipo de banco): `lspci -nn` desde Debian y anotar
   vendedor:dispositivo, subsistema y revisión. Si es 7265, 8265 o
   9260 discreta, esa manda como primera familia aunque la
   recomendación de compra sea AX200; si es CNVi o BE200, se
   detecta y se busca una discreta para el banco.
2. **Tabla de dispositivos verificada**: importar la
   configuración por familia de Linux (identificadores,
   subsistemas, radios, prefijos y rango API) a una tabla propia
   contrastada, sustituyendo la tabla corta de este esqueleto.
3. **BAR0 y CSR en solo lectura en hardware real**: mapear,
   leer registros de identidad y RF-kill sin cargar firmware ni
   encender la radio, con marcador serial propio. Recién ahí se
   declara `BarMapped`.
4. **Carga INIT y ALIVE** con el archivo aportado por el usuario
   según la ruta legal de arriba, en la familia elegida y solo en
   ella. Después runtime, NVM y pnvm si aplica.
5. **Escaneo** con lista real de redes (SSID/BSSID/canal) como
   evidencia; luego **asociación WPA2-PSK**; luego **datos**
   (DHCP y ping) reutilizando la pila IP existente. Solo el
   último peldaño autoriza decir «WiFi funcionando», y con la
   familia y la tarjeta nombradas, no en general.

Riesgos que hay que mirar de frente desde el peldaño 3: el
interruptor de radio y ACPI pueden dejar la tarjeta apagada sin
error visible; el firmware puede afirmar y exigir reinicio
completo; la versión API del archivo disponible puede no encajar
con los comandos implementados; y en CNVi la plataforma manda
tanto como la tarjeta. Ninguno se resuelve declarando éxito antes
de tiempo.

## Fuentes consultadas en esta sesión

- Documentación iwlwifi de kernel.org (dispositivos soportados,
  firmware congelado de 7000, dependencia de firmware_class,
  límites de AP y de iwldvm):
  https://wireless.docs.kernel.org/en/latest/en/users/drivers/iwlwifi.html
- Licencia del firmware en linux-firmware:
  https://kernel.googlesource.com/pub/scm/linux/kernel/git/hansg/linux-firmware/+/refs/tags/20201218/LICENCE.iwlwifi_firmware
- OpenBSD `iwx(4)` (AX200/201/210/211, firmware que el usuario
  descarga, sin capacidades 802.11ax):
  https://man.openbsd.org/OpenBSD-7.2/iwx.4
- OpenBSD `iwm(4)` (7000/8000/9000, firmware no incluido):
  https://man.freebsd.org/cgi/man.cgi?query=iwm&sektion=4&apropos=0&manpath=OpenBSD+7.1
- Debian, lista de identificadores PCI iwlwifi:
  https://wiki.debian.org/iwlwifi
- Intel Wireless (identificadores AX210 `0x2725` y BE200
  `0x272b`, componentes `.ucode`/`.pnvm`):
  https://intel.github.io/Intel-wireless/build/
- Formato del contenedor TLV (`iwl-fw-file.h`):
  https://git.zx2c4.com/wireguard-linux/tree/drivers/net/wireless/intel/iwlwifi/iwl-fw-file.h?id=27090cbdc345cd5fd6f6e57a8986c504c27e4d23
