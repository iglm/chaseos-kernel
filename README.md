# ChaseOS Kernel — núcleo híbrido Rust + Go

Autor: Lucas Mateo Tabares Franco · Licencia MIT

Sistema operativo propio, sin depender de Linux ni de Windows,
inspirado en Linux y en Puppy Linux por lo liviano, pero con una
idea distinta: **el kernel solo hace lo básico y pesado no es el
kernel, es Chase**. El núcleo en Rust habla con el hardware; Chase
en Go es el init y el agente, y usa API en la nube o modelo local
con auxiliares según el equipo.

En palabras sencillas: el kernel en Rust es el mayordomo que conoce
el terreno y las herramientas (pantalla, teclado, disco, red), y
Chase en Go será el administrador que decide y conversa. Hoy el
mayordomo ya trabaja y se prueba en QEMU, que es un computador de
mentiras dentro del computador de verdad; el administrador todavía
no vive en esta casa, porque el binario Go de Chase aún no corre
encima de este kernel, y así se declara sin maquillaje. Mientras
tanto, ChaseOS Debian sigue siendo el producto usable en hardware
real completo, y este kernel crece por etapas verificadas hasta
reemplazarlo con evidencia, no con ilusión. La arquitectura
explicada con ejemplos está en `docs/ARQUITECTURA.md`, la guía
paso a paso para probarlo en `docs/PROBAR-EN-QEMU.md` y el plan de
aceleración por carriles en `docs/PLAN-ACELERACION-M442.md`.

## Mapa de etapas: qué ya está probado y qué falta

Cada etapa entró solo con prueba automática en QEMU y su marcador
`CHASEOS_RUST_..._OK` en el registro de `evidencia/`. Sin marcador,
la labor no se da por hecha, como planilla de campo sin sello.

| Etapa | Pieza probada en QEMU | Misión |
|---|---|---|
| 4 | IDT propia, PCI, RTC, CPUID, tareas cooperativas | M-388 y siguientes |
| 5 | GDT propia con TSS y pila IST1 | M-389 |
| 6 | Temporizador APIC por interrupción, calibrado luego contra PIT/RTC | M-390, M-394/M-395 |
| 7 | Paginación propia x86-64, 4 GiB + MMIO/GOP alto | M-398 |
| 8 | Teclado PS/2 por IRQ1 real | M-400 |
| 9a–9b | Disco virtio-blk por DMA y FAT12/16 de solo lectura | M-402, M-403 |
| 10a–10e | Red virtio-net: ARP, ping ICMP, DHCP, TCP mínimo y DNS mínimo | M-404 a M-417 |
| 11a–11b | Ratón PS/2 por IRQ12 y audio AC'97 con micrófono por DMA | M-413, M-416 |
| 12a–12d | Puerta `int 0x80`, primer programa en anillo 3, punteros validados y NX/W^X | M-418 a M-421 |
| 12e–12g | Fallos de usuario recuperables: el programa muere, el kernel sigue | M-422 a M-424 |
| 12h–12k | Pid y tabla, estado, espera con plazo y ceder CPU (llamadas 6 a 9) | M-425 a M-429 |
| 12l–12n | Cola de listos, preempción por tick y ronda de tres procesos | M-430 a M-432 |
| 12o–12r | Prioridades ponderadas, prioridad propia, envejecimiento y ticks de CPU propios (llamadas 10 y 11) | M-433 a M-436 |
| 12s–12t | Mapa propio por proceso con CR3 y código físico propio en la misma dirección virtual | M-438, M-439 |
| 12v / M-443 | Argumentos al cargador CHX1: `cargar PROG.CHX <args>` y llamada 13 acotada con validación de rango, versión `0x000C0016` | M-443 |
| 12u / M-442 | Integración de 16 carriles: USB xHCI, SMP, IRQ AC'97, caché DNS, escritura FAT acotada, e1000/e1000e, NVMe/AHCI lectura, RNG + llamada 12, ASLR, ronda de 6, cargador CHX1, cursor GOP, consola GOP con historial | M-442 |
| M-444 | WiFi integrado: pila 802.11 común, escaneo por familia (ath9k/mt7921/iwlwifi) y red 802.11-Ethernet/DHCP simulada, sin WiFi real todavía | M-444 |
| M-445 | DNS CNAME acotado: cadena de hasta 4 saltos seguida en la respuesta, sin DNAME | M-445 |
| M-446 | Alias CNAME cacheado con TTL efectivo (mínimo de cadena y registro final) y segunda consulta del alias sin trama UDP | M-446 |
| M-447 | Re-consulta recursiva CNAME acotada: si la respuesta trae solo el CNAME sin registro final, nueva consulta por el destino al mismo servidor (tope 4 saltos entre respuestas, sin ciclos, TTL mínimo del camino) | M-447 |
| M-448 | Reintento DNS acotado ante respuesta perdida: hasta 3 intentos por nombre con id nuevo, espera ~3 s por ticks | M-448 |
| M-449 | Informe USB HID real: endpoint de interrupción IN configurado (Configure Endpoint), protocolo boot y tecla verificada en QEMU | M-449 |
| M-451 | Teclado USB HID persistente: tras `usb` el controlador queda vivo y las teclas entran a la terminal `chase>` por sondeo del anillo de eventos | M-451 |
| M-452 | IRQ xHCI por MSI-X (vector 81): el manejador cuenta, limpia IMAN/USBSTS y despierta la terminal; INTx de respaldo declarado | M-452 |
| M-453 | Caps lock en teclado USB HID: alterna estado, letras con shift XOR caps y LED por SET_REPORT de salida por EP0 | M-453 |
| M-454 | Repetición automática de tecla USB HID mantenida: retardo 500 ms e intervalo 100 ms según ticks APIC, soltar detiene | M-454 |
| M-455 | Num lock y scroll lock en teclado USB HID: LED combinados con caps en SET_REPORT y teclado numérico (dígitos con num, navegación sin num) | M-455 |
| M-456 | Efecto de scroll lock en la terminal: congela el desplazamiento de la consola GOP, cuenta las líneas retenidas y el serial sigue completo | M-456 |
| M-459 | Repetición en pantalla de las líneas retenidas al apagar scroll lock: buffer acotado con colores, repetición en orden verificada por el kernel | M-459 |
| M-462 | Ratón HID USB como segundo dispositivo/puerto xHCI: enumeración boot (proto 2), endpoint de interrupción propio e informes persistentes dx/dy/botones demultiplexados del teclado | M-462 |

Lo que falta, declarado: Chase Go corriendo encima, FAT general,
escritura NVMe/AHCI, TLS, USB bulk y hubs, gráfico
liviano, IRQ de disco/red, planificación en los AP y Wi-Fi chip
por chip. El
detalle etapa por etapa, con medidas y límites, sigue abajo y en
`docs/ROADMAP.md`.

## Estado real, verificado en QEMU (2026-12-24)

- Kernel Rust `no_std`, **cero crates**, binario EFI de **514.560
  bytes** medido en la integración M-442 etapa 12u (SHA-256
  `038111086d1b5e654d16a7f821a76583f49dcf5bf4b2bc74035a7a0c4bd2220d`).
  Creció desde los 70.656 bytes de la etapa 12t sobre todo por el
  buffer de celdas de la consola GOP (320×128 celdas) y los 16
  carriles integrados; el archivo `evidencia/BOOTX64.EFI` es de
  una etapa vieja y no debe citarse como medida actual. La suite
  completa verifica **58 de 58 marcadores**
  `CHASEOS_RUST_*_OK` del fuente, sin negativos, con registro en
  `evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`.
- Arranca por UEFI, llama `ExitBootServices` y desde ahí todo es
  propio: pantalla GOP con fuente propia, serial COM1, teclado
  PS/2 **por IRQ1 real** (etapa 8, M-400: PIC 8259A remapeado
  maestro `0x28`/esclavo `0x30`, solo IRQ1 desenmascarada con
  máscaras `0xFD`/`0xFF`, vector 41 en la IDT propia, entrega
  por LINT0 en modo ExtINT y anillo de 64 scancodes que consume
  la terminal; comando `teclado`, marcador
  `CHASEOS_RUST_PS2_IRQ_OK` solo si la IRQ contó teclas, con
  espurias IRQ7/IRQ15 contadas sin EOI y sondeo de respaldo
  declarado si no hay APIC/`sti`), asignador de memoria, **GDT propia** instalada con
  `lgdt` (código `0x08`, datos `0x10`, etapa 5, M-389) con
  **TSS y pila IST1 para #DF** (selector `0x18`), IDT propia
  con **manejadores de excepción 0..31** que cuentan el fallo
  por serial (comando `fallo` dispara #UD y se ve el vector 6,
  sin triple fault silencioso) y **temporizador local APIC
  periódico por interrupción** (vector 32, etapa 6, M-390),
  calibrado contra el PIT al arrancar (~100 Hz) y contra el RTC
  con el comando `calibrar` (etapa 7, M-395: en QEMU la segunda
  medición dio 995 ticks/s tras fijar 1000 Hz). La terminal
  duerme con `hlt` entre ticks en vez de girar sondeando puertos.
- **Disco virtio-blk legacy propio** (etapa 9a, M-402, comando
  `disco`, marcador `CHASEOS_RUST_VIRTIO_BLK_OK`): descubrimiento
  PCI `1AF4:1001`, BAR0 de E/S, negociación legacy y virtqueue
  propia con DMA; en QEMU leyó el sector 0 de un disco de
  16 MiB (PCI 0:3.0, cola 256) y la marca
  `CHASEOS-DISCO-ETAPA9` volvió en memoria con estado 0.
- **FAT12/16 de solo lectura** (etapa 9b, M-403, comando `fat`,
  marcador `CHASEOS_RUST_FAT_OK`): sobre esa lectura por sector
  el kernel parsea el BPB, valida firma y geometría, lista el
  directorio raíz 8.3 y sigue la cadena de clusters de
  `HOLA.TXT` hasta fin de cadena con guarda anticiclos. En
  QEMU, sobre una imagen FAT16 determinista generada por la
  propia prueba (sin `mkfs.fat`), listó la etiqueta de volumen,
  `HOLA.TXT` (cluster 2, 1500 bytes) y `LEEME.TXT`, y leyó
  `HOLA.TXT` completo en 2 clusters no contiguos (2 → 5)
  verificando el prefijo `CHASEOS-FAT-ETAPA9B`. Sin escritura,
  sin nombres largos LFN, sin subdirectorios todavía y sin
  NVMe/AHCI todavía.
- **Red virtio-net legacy con ARP real** (etapa 10a, M-404,
  comando `red`, marcador `CHASEOS_RUST_VIRTIO_NET_OK`):
  descubrimiento PCI `1AF4:1000`, MAC leída de la config
  (`VIRTIO_NET_F_MAC`), colas RX/TX propias y tráfico de ida
  y vuelta por DMA: un ARP broadcast «quién tiene 10.0.2.2,
  dile a 10.0.2.15» y la respuesta del gateway de la red de
  usuario de QEMU verificada en MAC e IP (en QEMU: PCI 0:2.0,
  MAC `52:54:00:12:34:56`, colas 256/256, gateway
  `52:55:0a:00:02:02`, 74 bytes recibidos).
- **Ping IPv4/ICMP propio** (etapa 10b, M-405, mismo comando
  `red`, marcador `CHASEOS_RUST_ICMP_OK`): con la MAC del
  gateway aprendida por ARP, el kernel republica los mismos
  descriptores RX/TX (anillos al índice 2), construye un
  paquete IPv4/ICMP echo request de cero crates con checksums
  IPv4 e ICMP calculados en el propio kernel (id `0x4348`,
  secuencia 1, payload de 32 bytes
  `CHASEOS-ICMP-ETAPA10B-1234567890`) y solo declara OK si el
  echo reply de 10.0.2.2 vuelve verificando MAC origen/destino,
  IP origen/destino, protocolo, identificador, secuencia,
  payload byte a byte y ambos checksums en cero al re-sumar.
  En QEMU: respuesta de 84 bytes por DMA.
- **DHCP/UDP propio con DORA completo** (etapa 10c, M-406,
  mismo comando `red` o `dhcp`, marcador
  `CHASEOS_RUST_DHCP_OK`): Discover y Request broadcast
  (Ethernet `FF:FF:FF:FF:FF:FF`, IPv4 `0.0.0.0` →
  `255.255.255.255`, UDP 68 → 67) con checksums IPv4 y UDP
  calculados en el kernel (el UDP con pseudo-encabezado),
  opciones 53/50/54/55 y cookie mágica; Offer y Ack solo
  valen con `op=2`, el mismo `xid` `0x43484350`, nuestra MAC
  en `chaddr` y opciones coherentes, y el marcador exige que
  el Ack confirme la IP ofertada con máscara, puerta, DNS y
  arriendo. En QEMU: oferta y Ack de `10.0.2.15`, máscara
  `255.255.255.0`, puerta y servidor `10.0.2.2`, DNS
  `10.0.2.3`, arriendo 86400 s.
- **Cliente TCP/IPv4 propio mínimo** (etapa 10d, M-410, mismo
  comando `red` o `tcp`, marcador `CHASEOS_RUST_TCP_OK`): con
  la IP del arriendo DHCP abre una conexión saliente a
  `10.0.2.100:80` por la MAC del gateway aprendida por ARP
  (SYN con seq `0x43485450`, SYN-ACK verificado en ack,
  ACK+GET HTTP en un segmento, datos verificados en
  seq/ack/checksums y cierre activo FIN+ACK confirmado por el
  servidor, o FIN del servidor si llega). En QEMU la prueba
  reenvía ese destino con `guestfwd` a un servidor HTTP local
  determinista en `127.0.0.1:18080`, sin depender de internet:
  el servidor recibió `GET / HTTP/1.0` del kernel y la
  respuesta de 102 bytes trajo la marca
  `CHASEOS-TCP-ETAPA10D`. Sin retransmisión, sin TLS y sin
  Wi-Fi todavía.
- **Cliente DNS propio mínimo** (etapa 10e, M-417, mismo
  comando `red`, marcador `CHASEOS_RUST_DNS_OK`): tras el TCP
  consulta un registro A (`ejemplo.invalid`) por UDP al servidor
  DNS que entregó el arriendo DHCP, con checksums IPv4/UDP
  propios, y solo declara OK si la respuesta vuelve del
  servidor y puerto esperados con el mismo id, QR=1, rcode=0,
  la misma pregunta y un registro A parseado siguiendo
  punteros de compresión con topes acotados. El UDP saliente
  de la VM de prueba está bloqueado (medido: *Operation not
  permitted* al nameserver del anfitrión), así que el proxy
  DNS de QEMU no puede resolver nombres reales allí; igual
  que el TCP con `guestfwd`, la prueba pone un respondedor
  DNS local determinista unido al hub de QEMU por socket, que
  ve la trama Ethernet real de la consulta a `10.0.2.3:53` y
  responde con una trama Ethernet/IP/UDP/DNS real
  (`ejemplo.invalid -> 93.184.215.14`, dato determinista de la
  prueba). En hardware real el DNS vendrá del DHCP de la red
  y responderá un servidor real.
- **Caché DNS con TTL y AAAA** (M-442, mismo comando `red`,
  marcador `CHASEOS_RUST_DNS_CACHE_OK`): caché en memoria
  acotada a 8 entradas (nombre en formato de cable de hasta
  64 bytes, dirección de 4 o 16 bytes) con vencimiento por
  ticks APIC (100 Hz al arrancar, 1000 Hz tras `calibrar`);
  TTL 0 no se guarda, el TTL se topa a un día y al llenarse
  sale la entrada que antes vence. La corrida de `red`
  demuestra el ciclo entero: consulta A por UDP (TTL 2 s en
  la prueba, corto a propósito), segunda consulta A resuelta
  desde caché sin trama UDP, espera del vencimiento por ticks
  con desalojo, reconsulta A por la red, consulta AAAA
  (tipo 28) parseada siguiendo el puntero de compresión
  (`2001:0db8:4344:0000:0000:0000:0000:0001`, TTL 120, dato
  determinista del respondedor local) y su acierto de caché.
  El respondedor de la prueba cuenta las consultas que salen
  por la red y exige exactamente A, A tras vencimiento y
  AAAA: si la caché no sirviera, habría más tramas. Sin
  reintentos y sin concurrencia todavía (la caché solo la
  toca el comando `red` en anillo 0); evidencia en
  `evidencia/prueba-qemu-m442-dns-2026-12-24.log`.
- **DNS CNAME acotado** (M-445, mismo comando `red`, marcador
  `CHASEOS_RUST_DNS_CNAME_OK`): `dns_send`/`dns_parse` se
  generalizaron por nombre en formato de cable sin romper la
  caché A/AAAA de `ejemplo.invalid`. Tras la caché, `red` consulta
  el A de `alias.ejemplo.invalid` y el parseo sigue la cadena
  CNAME (tipo 5) dentro de la misma respuesta: máximo 4
  saltos, cada destino expandido y validado (etiquetas ASCII
  imprimibles, punteros de compresión con tope, nombre de
  hasta 64 bytes), sin ciclos (destino distinto de todos los
  nombres ya vistos), sin dos CNAME distintos para el mismo
  dueño y con el A/AAAA final aceptado solo si su dueño es el
  destino final de la cadena; el TTL devuelto es el mínimo de
  la cadena y del registro final, y se devuelven también los
  saltos y el nombre final para imprimirlos. El respondedor
  determinista responde `alias.ejemplo.invalid` con CNAME a
  `ejemplo.invalid` (destino como puntero dentro de la pregunta)
  más el A final, y el kernel imprime `dns cname:
  alias.ejemplo.invalid -> ejemplo.invalid (1 salto) resuelto A ->
  93.184.215.14` y solo emite el marcador si checksums, id,
  pregunta y cadena verifican enteros. El conteo por la red
  pasa a A, A tras vencimiento, AAAA y A-CNAME. Límites
  honestos de esa etapa (el alias sin cachear) quedaron
  superados en M-446 (ver abajo) y la re-consulta recursiva
  llegó en M-447 (ver abajo); siguen sin DNAME y sin WiFi
  real todavía (esto corre
  sobre virtio-net en QEMU; ChaseOS Debian sigue cubriendo el
  hardware real). Con este marcador la suite deriva 66
  marcadores `CHASEOS_RUST_*_OK` del fuente: 65 exigibles en
  QEMU y 1 exento declarado (`CHASEOS_RUST_ATH9K_DETECT_OK`,
  solo hardware ath9k real). Evidencia en
  `evidencia/prueba-qemu-m445-dns-cname-2026-12-24.log`.
- **Alias CNAME cacheado** (M-446, mismo comando `red`,
  marcador `CHASEOS_RUST_DNS_CNAME_CACHE_OK`): el resultado
  de seguir la cadena se guarda en la caché DNS bajo el
  nombre del alias (`alias.ejemplo.invalid`, tipo A) con el TTL
  efectivo que `dns_parse` ya devuelve, es decir el mínimo
  entre los TTL de la cadena CNAME y el del registro final,
  de modo que si el alias vence antes que el destino la
  entrada vence con él y no se sirve una dirección con un
  alias ya vencido. La segunda consulta del alias sale de
  caché sin trama UDP (índice TX sin cambio, verificado) y
  un `red` repetido con la entrada vigente también resuelve
  el alias sin salir a la red; vencida la entrada, la
  consulta vuelve por UDP y re-sigue la cadena. En QEMU el
  respondedor contesta CNAME y A final con TTL 120, el
  kernel imprime `dns cache: guardado A alias.ejemplo.invalid
  ttl efectivo s 120` y `dns cache: segunda consulta A
  alias.ejemplo.invalid resuelta desde cache -> 93.184.215.14`,
  y el conteo por la red sigue siendo exactamente A, A tras
  vencimiento, AAAA y A-CNAME: la segunda consulta del alias
  no generó trama. Límites honestos: se cachea el resultado
  bajo el alias, no la cadena (no se guarda el nombre final
  ni se revalida el destino por separado), sin DNAME y sin
  WiFi real todavía; la re-consulta recursiva que faltaba
  llegó en M-447. La suite deriva 67 marcadores del
  fuente: 66 exigibles en QEMU y 1 exento ath9k de hardware
  real. Evidencia en
  `evidencia/prueba-qemu-m446-dns-cname-cache-2026-12-24.log`.
- **Re-consulta recursiva CNAME acotada** (M-447, mismo
  comando `red`, marcador
  `CHASEOS_RUST_DNS_CNAME_REQUERY_OK`): cuando la respuesta
  trae la cadena CNAME pero no el registro final,
  `dns_parse` lo declara pendiente con el destino, los
  saltos ya seguidos y el TTL de la cadena, y
  `dns_query_network` hace una nueva consulta por ese
  destino al mismo servidor DNS (el del DHCP), con id
  nuevo, repitiendo si esa respuesta trae otro CNAME
  pelado. Topes duros entre todas las respuestas: máximo
  4 saltos en total, ningún destino puede repetir un
  nombre ya consultado en el camino (sin ciclos entre
  respuestas, por ejemplo a→b en la primera y b→a en la
  re-consulta) y el TTL efectivo devuelto es el mínimo de
  las cadenas y del registro final, así que el resultado
  se cachea bajo el nombre original sin servirlo vencido
  el alias. En QEMU el respondedor contesta
  `solo.ejemplo.invalid` con un CNAME pelado a
  `destino.ejemplo.invalid` (TTL 90, sin A final) y el A de
  `destino.ejemplo.invalid` (93.184.215.15, TTL 60) solo llega
  si el kernel pregunta de nuevo; el kernel imprime `dns
  cname re-consulta: respuesta solo CNAME sin registro
  final -> destino.ejemplo.invalid (1 salto acumulado), nueva
  consulta A al mismo servidor` y `dns cname re-consulta:
  solo.ejemplo.invalid -> destino.ejemplo.invalid (1 salto, 1
  re-consulta) resuelto A -> 93.184.215.15 ttl efectivo s
  60`, guarda el resultado bajo `solo.ejemplo.invalid` y su
  segunda consulta sale de caché sin trama UDP. El conteo
  por la red pasa a A, A tras vencimiento, AAAA, A-CNAME,
  A-SOLO y A-DESTINO, que demuestra la re-consulta y que
  ningún acierto de caché generó trama. Límites honestos:
  sin DNAME, sin seguir referencias a otros servidores
  (sin glue; el destino se pregunta al mismo servidor,
  como un stub resolver contra su recursivo) y sin WiFi
  real todavía; el reintento ante respuesta perdida que
  faltaba llegó en M-448. La suite deriva 68 marcadores
  del fuente: 67 exigibles en QEMU y 1 exento ath9k de
  hardware real. Evidencia en
  `evidencia/prueba-qemu-m447-dns-cname-reconsulta-2026-12-24.log`.
- **Reintento DNS acotado ante respuesta perdida** (M-448,
  mismo comando `red`, marcador
  `CHASEOS_RUST_DNS_RETRY_OK`): si en un intento no llega
  ninguna respuesta que `dns_parse` verifique entera
  (perdida en la red, servidor caído o solo tramas ajenas
  o inválidas) dentro de unos 3 segundos según los ticks
  APIC calibrados (300 ticks a 100 Hz sin calibrar, 3000
  a 1000 Hz ya calibrado; antes la espera DNS era de 3000
  ticks ciegos, unos 30 segundos sin calibrar),
  `dns_query_network` reenvía la misma consulta al mismo
  servidor DNS, hasta 3 intentos por nombre consultado,
  también para cada re-consulta CNAME. Cada envío lleva
  un id DNS nuevo, así una respuesta tardía del intento
  anterior se descarta por id y no se confunde con la del
  intento vigente; agotados los intentos la consulta se
  declara sin respuesta, sin inventar una dirección. En
  QEMU el respondedor deja caer sin responder la primera
  consulta de `perdida.ejemplo.invalid` y contesta la segunda
  con A 93.184.215.16 y TTL 45; el kernel imprime `dns
  reintento: sin respuesta valida a perdida.ejemplo.invalid
  (intento 1 de 3), reenviando consulta A al mismo
  servidor con id nuevo` y `dns reintento:
  perdida.ejemplo.invalid resuelto A -> 93.184.215.16 ttl s
  45 respuestas 1 reintentos 1`, guarda el resultado en
  caché y su segunda consulta sale sin trama UDP. El
  conteo por la red pasa a A, A tras vencimiento, AAAA,
  A-CNAME, A-SOLO, A-DESTINO y A-PERDIDA dos veces (la
  dejada caer y el reintento), que demuestra que hubo
  exactamente un reintento y que ningún acierto de caché
  generó trama. Límites honestos: se reintenta contra el
  mismo servidor, sin segundo servidor DNS de respaldo,
  sin DNAME, sin glue a otros servidores y sin WiFi real
  todavía. La suite deriva 69 marcadores del fuente: 68
  exigibles en QEMU y 1 exento ath9k de hardware real.
  Evidencia en
  `evidencia/prueba-qemu-m448-dns-reintento-2026-12-24.log`.
- **Ratón PS/2 por IRQ12 real** (etapa 11a, M-413, comando
  `raton`, marcador `CHASEOS_RUST_PS2_MOUSE_OK`): PIC esclavo
  `0x30`, vector 52, paquetes clásicos de 3 bytes con botones y
  desplazamiento acumulado. M-442 corrigió un defecto medido
  de esa etapa: un ACK `0xFA` tardío de la inicialización
  llegaba ya con `sti` y la IRQ12 lo tomaba como banderas del
  primer paquete, desalineando el flujo un byte y dejando el
  desplazamiento acumulado siempre en cero; ahora la
  inicialización consume bytes intermedios, drena el búfer y
  el manejador descarta un ACK/BAT en inicio de paquete. En
  QEMU, `mouse_move 12 7` y el clic cuentan 10 interrupciones,
  3 paquetes, `dx=12 dy=-7` y 1 byte ACK descartado, con los
  primeros bytes de inicialización e IRQ impresos por `raton`
  para diagnosticar cualquier desalineación futura.
- **Cursor visible GOP por software** (M-442, comando
  `cursor`, marcador `CHASEOS_RUST_CURSOR_OK`): flecha de
  16×17 con borde negro y relleno blanco (amarillo con botón
  pulsado) sobre el framebuffer GOP, nacida en el centro de
  la pantalla. La IRQ12 solo acumula desplazamiento y
  botones; dibuja el contexto normal (la terminal al
  despertar y `print()` ocultando el cursor mientras escribe
  texto), guardando el fondo exacto del rectángulo y
  restaurándolo píxel a píxel al mover, sin fantasmas ni
  texto borrado. El punto caliente se limita a la pantalla
  con recorte del dibujo en los bordes derecho e inferior.
  En QEMU (1280×800) el movimiento inyectado por el monitor
  lo llevó del centro (640,400) a (652,407) y a (772,487),
  seis movimientos de 250×250 lo limitaron en la esquina
  (1279,799), otros seis en la (0,0) y tres movimientos lo
  devolvieron al centro; el kernel verificó releyendo el GOP
  106/106 píxeles opacos y el fondo restaurado, y la prueba
  verificó además las capturas `screendump` del monitor: los
  65 píxeles blancos del cursor se desplazaron exactamente
  120×80 entre capturas sin dejar blancos en la caja
  anterior. Límite honesto: cursor por software sin
  aceleración del hardware gráfico y sin dibujo si el GOP no
  es framebuffer directo.
- **Audio AC'97 básico propio, salida y micrófono** (etapa 11b,
  M-416, comando `audio`, marcador `CHASEOS_RUST_AC97_OK`):
  descubrimiento PCI del Intel 82801AA (`8086:2415`, clase
  `0401`), BAR NAM/NABM de E/S, reinicio en frío del enlace y
  codec listo verificado (`glob_sta 0x00000100`), volúmenes
  maestro `0x0a0a`, PCM `0x0808` y ganancia de grabación
  `0x0a0a` escritos y leídos de vuelta con fuente micrófono,
  tasas DAC/ADC a 48000 Hz y DMA con anillo de descriptores
  BDL propio en ambos sentidos: salida de 4800 cuadros estéreo
  de 16 bits con tono determinista de 440 Hz y captura de
  micrófono de 4800 cuadros con nivel RMS calculado en el
  kernel, ambos con fin de buffer verificado (estado
  `0x000f`). En QEMU sin fuente real la captura midió silencio
  (RMS 0) y así se declara, sin fingir voz; el registro de
  volumen de micrófono `0x0E` no lo retiene el codec de QEMU
  (lee 0, medido) y por eso no entra en la verificación. La
  prueba usa el backend `none` de QEMU porque el backend
  `wav` graba la salida pero no ofrece entrada y la captura
  nunca avanzaba con él (medido). Sin HDA/USB audio todavía:
  eso llega chip por chip, como el Wi-Fi.
- **Interrupción propia de audio AC'97** (M-442 carril 5,
  sobre la etapa 12t, mismo comando `audio`, marcador
  `CHASEOS_RUST_AC97_IRQ_OK`): la línea IRQ se lee de la
  config PCI (offset `0x3C`, línea y pin; en la prueba
  QEMU q35 completa línea 10, pin 1, PCI 0:4.0), se instala
  puerta en la IDT propia en el vector que el PIC 8259A
  remapeado asigna a esa línea (vector 50 para la IRQ10
  del esclavo), se marca la línea en nivel en el ELCR
  (`0x4D1` bit 2, la INTx PCI es de nivel) y se
  desenmascara solo esa línea en el PIC
  (esclavo `0xEF` → `0xEB`, conviviendo con teclado IRQ1 y
  ratón IRQ12), con el bit *Interrupt Disable* del comando
  PCI en cero. El DMA de salida y de entrada corre con
  `IOCE|LVBIE|FEIE` en el CR del canal y descriptor con
  IOC; el manejador lee los tres canales NABM, guarda el
  SR antes de limpiar los bits R/WC `0x1C` (sin limpiarlos
  la línea en nivel dispararía para siempre), cuenta las
  interrupciones de DMA de salida (BCIS del canal `0x10`)
  aparte de las de entrada y de las ajenas de línea
  compartida, y manda EOI esclavo y maestro. El marcador
  solo sale si el delta de interrupciones de salida de la
  corrida es ≥ 1 con el DMA verificado; el sondeo acotado
  de la etapa 11b queda de respaldo declarado si la IRQ no
  llega (sin PIC remapeado, línea inválida o en conflicto
  con IRQ0/1/2/12, o el chip no la entrega), y en ese caso
  el fin de buffer se verifica igual por SR pero sin
  marcador de IRQ. Sin IOAPIC ni MSI todavía: la ruta es
  INTx → PIC → LINT0 ExtINT, la misma del PS/2. Evidencia:
  `evidencia/prueba-qemu-m442-ac97-irq-2026-12-24.log`
  (corrida completa: línea 10, vector 50, delta de salida
  1 y de entrada 1, ajenas 0, ambos marcadores AC'97; esa
  corrida solo falló la expectativa TCP previa «marca si
  cierre verificado si» bajo carga paralela de carriles,
  con el resto de marcadores presentes) y
  `evidencia/prueba-qemu-m442-ac97-irq-minima-2026-12-24.log`
  (dos corridas `audio` seguidas, delta 1 en cada una).
- **Paginación propia x86-64** (M-398, comando `paginacion`,
  marcador `CHASEOS_RUST_PAGING_OK`): tablas PML4/PDPT/PD con
  páginas de 2 MiB en identidad, 0..3 GiB de RAM cacheable,
  ventana MMIO 3..4 GiB sin caché (`PCD|PWT`, ahí vive el APIC
  en `0xFEE0_0000`) y ventanas altas de 1 GiB sin caché para el
  framebuffer GOP completo si el firmware lo coloca en 4 GiB o
  más (también cubre arena, pila, imagen/tablas, servicios
  runtime y APIC reubicado si caen alto). Si algo crítico
  viviera en 512 GiB o más no se toca CR3 y se declara sin
  marcador, en vez de reiniciar a ciegas. En QEMU el GOP cae en
  `0x8000_0000` (ventanas altas 0); el camino de ventana alta se
  probó con una compilación desechable que forzó 3 ventanas.
  En `controladores-go` la impresora salió de lo básico
  (`BasicClass("printer")` falso, con prueba): red/WiFi, discos,
  pantalla, teclado/ratón y audio/micrófono, sin impresora.
- **Firmware WiFi bajo demanda** (M-444, carril 5,
  `controladores-go/wifi_firmware.go`, tabla en
  `docs/WIFI-FIRMWARE.md`): catálogo por familia con licencia de
  redistribución verificada en la fuente (Intel iwlwifi,
  Qualcomm ath10k/ath11k/ath12k, MediaTek mt76, Realtek
  rtw88/rtw89, Broadcom brcmfmac y ath9k_htc abierto:
  redistribuibles sin modificar y con su licencia; Broadcom b43:
  propietario sin permiso, rechazado siempre). Puerta que impide
  redistribuir propietario o desconocido aunque el manifiesto se
  declare redistribuible, descarga solo para el hardware
  presente, firma Ed25519 del manifiesto completo antes de
  descargar y huella SHA-256 exacta antes de cargar, rechazo en
  español sencillo y pruebas del anfitrión en verde
  (`go test -race ./...`). Sin firmware binario en el repo y sin
  anunciar controlador WiFi en el kernel, que todavía no existe.
- Blindaje de la auditoría Gemini 2026-12-23 (M-394, hallazgos
  C1–C4, A1, A6, M5, M6): stubs de interrupción con alineación
  de 16 bytes y *shadow space* Win64 de 32 bytes, PIC 8259A
  enmascarado antes de `sti`, mapa de memoria UEFI dinámico con
  `AllocatePool` (sin techo de 32 KiB), contadores `AtomicU64`,
  arena con aritmética comprobada y rebobinado, escaneo PCI
  completo (buses 0..=255 y funciones), serial/RTC con esperas
  acotadas y lectura BCD/binario, comprobación CPUID de APIC,
  SSE desactivado en el kernel y CI en GitHub Actions que
  compila, arranca en QEMU y corre las pruebas Go con `-race`.
  En `controladores-go`, la firma Ed25519 cubre ahora **todos**
  los campos de seguridad del manifiesto (JSON canónico v2,
  incluidos `redistributable` y `firmware_blob`): las firmas
  viejas quedan inválidas a propósito y el catálogo debe
  re-firmarse con la clave confiable.
- **Puerta de llamadas al sistema `int 0x80`** (etapa 12a,
  M-418, comando `syscall`, marcador
  `CHASEOS_RUST_SYSCALL_OK`): primera pieza del punto 6 de la
  hoja de ruta. Puerta en la IDT propia con DPL 3 (`0xEE`),
  ABI declarada `rax`=número, `rdi`/`rsi`=argumentos,
  `rax`=retorno (negativo = error). Servicios: `1` escribir
  acotado (1..=256 bytes, puntero nulo o longitud inválida
  devuelve `-22` sin tocar memoria), `2` ticks del
  temporizador APIC, `3` versión `0x000C0001`; un número
  desconocido devuelve `-38`, nunca finge éxito. En QEMU las
  cinco llamadas de la prueba verificaron: 48 de 48 bytes
  escritos, ticks reales, versión exacta, `-38` y `-22`, con
  el contador de llamadas pasando de 0 a 5.
- **Primer programa en anillo 3** (etapa 12b, M-419, comando
  `usuario`, marcador `CHASEOS_RUST_USER_RING3_OK`):
  descriptores de código/datos de usuario DPL 3 en la GDT
  (selectores `0x2B`/`0x33`), pila de núcleo propia en
  `TSS.rsp0` para cruzar de usuario a núcleo, y una sola
  página de 4 KiB marcada USER —la página grande de 2 MiB que
  la contiene se parte en 512 páginas de 4 KiB, todas de
  supervisor menos la del programa—. El programa mínimo, en
  asm plano copiado a esa página, escribe por `int 0x80`,
  verifica la versión `0x000C0002`, pide los ticks y sale con
  código 42 por la llamada nueva `4` (salir); el núcleo
  verifica el código, las 4 llamadas y que el CS guardado en
  la puerta fue `0x002B`, es decir que llamó anillo 3 de
  verdad. Límites honestos de esa etapa: un solo programa, sin
  planificador preemptivo ni procesos separados, y su página
  era escribible y ejecutable porque aún no había NX (la
  etapa 12d lo cerró, ver abajo).
- **Validación de punteros de usuario** (etapa 12c, M-420,
  marcador `CHASEOS_RUST_USER_PTR_OK`): al preparar la página
  de usuario el núcleo registra su rango, y la llamada
  `1` (escribir) exige, cuando el CS que llama es de anillo 3,
  que todo el buffer quede dentro de ese rango sin desborde de
  la suma; un puntero a memoria del núcleo o un buffer que
  cruza el borde de la página devuelve `-14` sin leer un solo
  byte, para que escribir no sirva de lector de memoria del
  núcleo por la consola. El programa de anillo 3 lo prueba en
  la misma corrida: escritura válida, versión `0x000C0003`,
  ticks, los dos punteros malos con `-14` y salida 42, 6
  llamadas contadas. Límite honesto de esa etapa: el rango era
  uno solo, el de la única página de usuario; todavía no había
  mapa por proceso, NX ni planificador.
- **NX y W^X en páginas de usuario** (etapa 12d, M-421,
  marcador `CHASEOS_RUST_USER_NX_OK`): el núcleo enciende
  `EFER.NXE` solo si CPUID anuncia NX (sin NX en la CPU no
  entra a anillo 3 y lo declara, no lo simula) y el programa
  pasa a dos páginas USER: código RX sin bit de escritura y
  datos/pila RW con bit NX. El programa ejecuta desde la
  página RX, escribe y relee un patrón en la página RW+NX con
  su pila allí, verifica la versión `0x000C0004`, los dos
  punteros malos con `-14` y sale 42; el núcleo verifica los
  bits de ambas PTE y `EFER.NXE` releyéndolos. La prueba corre
  `usuario` dos veces seguidas para probar que repreparar con
  la hoja de código ya RX también funciona. Hallazgo medido
  en QEMU: `align(8192)` en un estático no lo honra el
  cargador PE/UEFI y el compilador optimizaba fuera la
  comprobación de alineación, con `#PF` al entrar; se reserva
  12288 bytes y la base útil se alinea a 8192 en ejecución.
  Límites honestos de esa etapa: un solo programa y un solo
  rango, sin mapa por proceso ni planificador (el `#PF` de
  usuario lo cerró la etapa 12e, ver abajo).
- **Recuperación de `#PF` de usuario** (etapa 12e, M-422,
  marcador `CHASEOS_RUST_USER_PF_OK`): si el programa de
  anillo 3 toca memoria que no debe, el manejador de
  excepciones lo termina solo a él con código 139
  (128+11, como un SIGSEGV) y el núcleo sigue vivo en la
  terminal, en vez de detener todo el equipo. Solo se
  recupera el `#PF` (vector 14) que viene de anillo 3 (CS
  con RPL 3 y bit U/S del código de error) con un programa
  corriendo; un `#PF` del propio núcleo y cualquier otra
  excepción siguen deteniendo el núcleo con diagnóstico.
  La prueba corre un segundo programa que escribe en su
  página de código RX a propósito: muere con error `0x7`
  (presente, escritura, usuario), `cr2` en su página de
  código y CS `0x002B`, y después el núcleo responde la
  versión `0x000C0005` por `int 0x80`, vivo. Límites
  honestos: un solo programa y un solo rango, sin mapa por
  proceso ni planificador preemptivo todavía.
- **Dormir como llamada al sistema** (etapa 12f, M-423,
  marcador `CHASEOS_RUST_USER_SLEEP_OK`): la llamada `5`
  espera ticks del temporizador APIC (`rdi` = ticks,
  0..=10000) y devuelve los ticks realmente transcurridos;
  más de 10000 devuelve `-22` sin esperar, para que un
  programa no secuestre el núcleo durmiendo para siempre, y
  sin temporizador APIC devuelve `-38` en vez de fingir el
  sueño. La espera es bloqueante con `hlt`: la CPU descansa
  y las interrupciones siguen entrando (la puerta las apaga,
  así que el manejador hace `sti` antes de dormir y `cli`
  antes de volver), pero todavía no hay planificador que
  corra otra tarea mientras tanto, declarado. El programa de
  anillo 3 lo prueba en la misma corrida: lee los ticks,
  duerme 50, comprueba que el tiempo avanzó al menos 50,
  pide dormir 10001 y recibe `-22`, y sale 42 con 10
  llamadas contadas y versión `0x000C0006`; el comando
  `syscall` también duerme 20 ticks desde anillo 0 y recibe
  `-22` con el límite inválido. Límites honestos: un solo
  programa y un solo rango, sin mapa por proceso ni
  planificador preemptivo todavía; dormir es la pieza que
  ese planificador usará para bloquear tareas.
- **Excepciones de usuario recuperables** (etapa 12g, M-424,
  marcador `CHASEOS_RUST_USER_UD_OK`): los fallos propios del
  programa de anillo 3 terminan solo ese programa con código
  128+señal como en Unix — `#DE`/`#OF`/`#BR`/`#MF`/`#XM` 136,
  `int3` 133, `#UD`/`#NM` 132, `#GP` 139, `#AC` 135, además
  del `#PF` 139 de la etapa 12e — y el núcleo sigue vivo. La
  lista es cerrada a propósito: NMI, doble fallo, chequeo de
  máquina, vectores de segmento/pila y cualquier excepción
  de anillo 0 siguen deteniendo el núcleo con diagnóstico.
  La prueba corre un tercer programa que ejecuta `ud2` a
  propósito: muere con código 132, vector 6 y CS `0x002B`, y
  después el núcleo responde la versión `0x000C0007` por
  `int 0x80`, vivo. Límites honestos: un solo programa y un
  solo rango, sin mapa por proceso ni planificador todavía.
- **Identidad de proceso** (etapa 12h, M-425, marcador
  `CHASEOS_RUST_USER_PID_OK`): cada programa de anillo 3
  entra como proceso con un pid creciente que nunca se reusa
  en la sesión, registrado en una tabla del núcleo de ocho
  huecos con estado (corriendo/terminado), código de salida
  y llamadas contadas por proceso. La llamada `6` devuelve
  el pid propio a quien llama desde anillo 3 y `0` desde
  anillo 0, porque el núcleo mismo no es un proceso de
  usuario. La prueba corre los tres programas del comando
  `usuario` (normal, `#PF`, `#UD`) y exige pids consecutivos
  sin reusar, todos terminados, salidas 42/139/132 y
  llamadas 12/0/0 —los que murieron por excepción no
  alcanzaron a llamar— con versión `0x000C0008`; el programa
  normal además pide su pid dos veces y exige el mismo,
  distinto de cero. Límites honestos: todavía corren de a
  uno, comparten las dos páginas USER y no hay planificador
  ni mapa propio por proceso; esta identidad y este registro
  son la base sobre la que el planificador se apoyará.
- **Estado de proceso como llamada** (etapa 12i, M-426,
  marcador `CHASEOS_RUST_USER_STATE_OK`): la llamada `7`
  consulta un pid y devuelve `(estado << 32) | salida`
  (1 corriendo, 2 terminado); pid `0` devuelve `-22` y un
  pid que no existe o cuyo hueco ya se recicló devuelve
  `-3`, nunca el estado de otro proceso disfrazado. El
  programa de anillo 3 se consulta a sí mismo corriendo
  (`1 << 32`) y prueba los dos errores antes de salir 42
  con 15 llamadas y versión `0x000C0009`; después el núcleo
  verifica por la misma llamada los tres procesos
  terminados con salidas 42/139/132 empaquetadas. Es el
  precursor de esperar hijos —Chase como init podrá
  preguntar cómo terminó cada proceso— pero todavía no
  bloquea esperando a que uno termine, declarado. Límites
  honestos: siguen corriendo de a uno, comparten las dos
  páginas USER y no hay planificador ni mapa propio por
  proceso todavía.
- **Esperar proceso con plazo** (etapa 12j, M-428, marcador
  `CHASEOS_RUST_USER_WAIT_OK`): la llamada `8` espera a un
  pid hasta un plazo en ticks (0..=10000) y devuelve su
  código de salida si ya terminó o termina dentro del
  plazo; si el plazo vence y sigue corriendo devuelve
  `-110`, un pid que no existe devuelve `-3` y pid `0` o
  plazo mayor de 10000 devuelve `-22`. La espera duerme con
  `hlt` revisando la tabla en cada tick, sin quemar CPU.
  El programa de anillo 3 se espera a sí mismo con plazo de
  30 ticks y exige el `-110` sin colgarse, prueba `-3` y
  `-22`, y sale 42 con 18 llamadas y versión `0x000C000A`;
  después el núcleo espera a los tres procesos terminados
  y recoge 42/139/132 por la misma llamada. Límite honesto:
  hoy corre un solo proceso a la vez, así que el único
  corriendo que se puede esperar es uno mismo y vence el
  plazo; cuando haya planificador, esta misma llamada verá
  terminar a otro mientras espera. Sigue sin Wi-Fi en el
  kernel propio; ChaseOS Debian sigue siendo el usable.
- **Ceder CPU** (etapa 12k, M-429, marcador
  `CHASEOS_RUST_USER_YIELD_OK`): la llamada `9` cede la CPU
  hasta el siguiente tick APIC durmiendo con `hlt`, cuenta
  la cesión en la ficha del proceso y devuelve cuántas
  veces ha cedido (1 la primera); desde anillo 0 devuelve
  `0` y sin temporizador APIC devuelve `-38` sin fingir la
  cesión. El programa de anillo 3 cede dos veces exigiendo
  1 y luego 2, sale 42 con 20 llamadas y versión
  `0x000C000B`; el núcleo verifica 2 cesiones en su ficha
  y 0 en los que murieron por excepción. Límite honesto:
  en esa etapa ceder esperaba un tick y volvía al mismo
  proceso; la cola de listos de la etapa 12l ya cambia de
  proceso de verdad cuando hay otro listo. Sigue sin Wi-Fi en el kernel propio; ChaseOS
  Debian sigue siendo el usable.
- **Cola de listos, dos procesos alternando** (etapa 12l,
  M-430, marcador `CHASEOS_RUST_USER_SCHED_OK`): dos programas
  de anillo 3 con página de datos y pila propias cada uno
  (código RX compartido, W^X) y pila de núcleo propia por
  proceso. El segundo nace listo (estado 3) con su marco ya
  armado; cada llamada `9` (ceder) guarda el marco del que
  cede, pasa `TSS.rsp0` a la pila del otro y restaura su
  marco con `iretq`: cambio de contexto real, cooperativo.
  Escriben su letra desde su propia pila alternando y el
  núcleo registra el orden por la llamada escribir: `ABABAB`
  verificado, 5 cambios de contexto, salidas 41 y 43,
  2 cesiones y 6 llamadas por proceso, versión `0x000C000C`.
  La llamada escribir con planificador solo acepta el código
  compartido o la página de datos del propio proceso, no la
  del otro. Límite honesto: cooperativo de dos procesos y sin
  mapa completo por proceso (comparten código y tablas);
  sigue sin Wi-Fi en el kernel propio y ChaseOS Debian sigue
  siendo el usable.
- **Preempción por tick APIC** (etapa 12m, M-431, marcador
  `CHASEOS_RUST_USER_PREEMPT_OK`): sobre la misma cola de
  listos, dos programas de anillo 3 que **nunca ceden**
  escriben su letra y esperan 25 ticks sondeando la llamada
  de ticks. El manejador del temporizador APIC, al vencer un
  quantum de 10 ticks (~10 ms a 1000 Hz) sobre un proceso de
  anillo 3 con otro listo, guarda su marco, pasa `TSS.rsp0`
  y restaura el marco del siguiente con `iretq`: la CPU
  alterna sin cooperación. El núcleo registra el orden
  `CDCDCD`, al menos 4 preempciones, salidas 45 y 47 y
  cesiones 0/0, versión `0x000C000D`. Interrupciones en
  anillo 0 nunca preemptan. Límite honesto: preempción solo
  entre dos procesos, sin prioridades ni colas por nivel y
  sin mapa propio por proceso; sigue sin Wi-Fi en el kernel
  propio y ChaseOS Debian sigue siendo el usable.
- **Ronda de tres procesos** (etapa 12n, M-432, marcador
  `CHASEOS_RUST_USER_PREEMPT3_OK`): la cola de listos deja de
  ser un caso especial de pareja. Tres programas de anillo 3
  (C, D y E) que **nunca ceden**, cada uno con su página de
  datos/pila RW+NX y su pila de núcleo, alternan en ronda por
  el quantum de 10 ticks del temporizador APIC: el núcleo
  elige siempre al siguiente listo tras el corriente,
  saltando huecos vacíos y terminados. El orden registrado
  es `CDECDECDE`, con 6 preempciones, 8 cambios, salidas
  45/47/49 y cesiones 0/0/0, versión `0x000C000E`. Límite
  honesto: máximo tres huecos en la ronda, sin prioridades
  ni mapa propio por proceso (comparten código y tablas);
  sigue sin Wi-Fi en el kernel propio y ChaseOS Debian sigue
  siendo el usable.
- **Prioridades ponderadas** (etapa 12o, M-433, marcador
  `CHASEOS_RUST_USER_PRIO_OK`): cada proceso de la ronda tiene
  prioridad y su quantum es 10 ticks por su prioridad. Con
  prioridades 2/1/1, C corre 20 ticks por turno y D y E corren
  10; el núcleo cuenta los ticks de CPU por proceso y la
  prueba verifica el orden `CDECDECDE` con C acumulando más
  CPU que D y que E (medido en QEMU: C 40, D 25, E 30 ticks),
  salidas 45/47/49 y cesiones 0/0/0, versión `0x000C000F`.
  Límite honesto: ponderación de quantum sin colas por nivel
  ni envejecimiento, máximo tres huecos y sin mapa propio por
  proceso; sigue sin Wi-Fi en el kernel propio y ChaseOS
  Debian sigue siendo el usable.
- **Prioridad propia como llamada** (etapa 12p, M-434,
  marcador `CHASEOS_RUST_USER_PRIO_SET_OK`): la llamada `10`
  consulta la prioridad del proceso que llama (argumento 0)
  o la ajusta entre 1 y 4; más de 4 devuelve `-22` sin tocar
  la ficha, y desde anillo 0 consultar devuelve `0` y ajustar
  `-22`, porque el núcleo no es un proceso. La prioridad vive
  en la ficha del proceso y se sincroniza con su hueco de la
  ronda, así el quantum ponderado de la etapa 12o usa el
  valor nuevo desde el siguiente turno. El programa de
  anillo 3 nace en prioridad 1, se ajusta a 3, se reconsulta
  en 3 y el ajuste inválido a 5 le devuelve `-22` antes de
  salir 42 con 24 llamadas, versión `0x000C0010`; la ronda
  2/1/1 sigue midiendo C 40, D 25 y E 30 ticks de CPU.
  Límite honesto: cada proceso solo puede tocar su propia
  prioridad (nadie ajusta la de otro todavía) y sigue sin
  envejecimiento contra inanición ni mapa propio por
  proceso; sigue sin Wi-Fi en el kernel propio y ChaseOS
  Debian sigue siendo el usable.
- **Envejecimiento contra inanición** (etapa 12q, M-435,
  marcador `CHASEOS_RUST_USER_AGING_OK`): cada tick que un
  proceso listo espera mientras otro corre suma a su espera, y
  al entrar su prioridad efectiva es la base más un punto por
  cada 40 ticks de espera, con tope 4; el quantum usa la
  efectiva y la espera se reinicia al entrar, así quien lleva
  mucho esperando no queda relegado siempre tras una prioridad
  base mayor. La prueba corre la ronda con prioridades 4/1/1:
  D y E esperan el quantum largo de C y entran impulsados de
  1 a 2 (medido en QEMU: espera máxima 60 ticks, 2 impulsos,
  ticks de CPU C 40, D 35 y E 40, orden `CCDECDEDE`, salidas
  45/47/49 y cesiones 0/0/0), versión `0x000C0011`; las rondas
  1/1/1 y 2/1/1 no cambian (orden `CDECDECDE` y C 40, D 25,
  E 30) porque su espera nunca llega a 40. Límite honesto:
  envejecimiento solo sobre el quantum de la ronda de tres
  huecos, sin colas por nivel ni mapa propio por proceso;
  sigue sin Wi-Fi en el kernel propio y ChaseOS Debian sigue
  siendo el usable.
- **Ticks de CPU propios** (etapa 12r, M-436, marcador
  `CHASEOS_RUST_USER_CPU_TICKS_OK`): cada tick del temporizador
  APIC que interrumpe a un proceso en anillo 3 suma a su ficha,
  y la llamada `11` le devuelve su cuenta al propio proceso;
  desde anillo 0 devuelve `0`, porque el núcleo no es un
  proceso. Dormir con `hlt` dentro de una llamada no suma: no
  es CPU del programa. El programa de usuario lee su cuenta,
  quema 30 ticks sondeando sin ceder ni dormir y exige que la
  segunda lectura haya crecido entre 10 y 40 (medido en QEMU:
  31 y 30 ticks en las dos corridas del comando `usuario`),
  versión `0x000C0012`. Límite honesto: cuenta ticks de reloj
  interrumpidos en anillo 3, no ciclos exactos, y solo la
  cuenta propia, sin consultar la de otro proceso todavía;
  sigue sin Wi-Fi en el kernel propio y ChaseOS Debian sigue
  siendo el usable.
- **Mapa propio por proceso** (etapa 12s, M-438, marcador
  `CHASEOS_RUST_USER_MAP_OK`): cada hueco de la ronda tiene su
  propio juego PML4/PDPT/PD/PT; el núcleo se mapea igual en
  identidad en todos, pero en el mapa de cada proceso solo su
  página de datos/pila queda USER y las de los demás quedan
  supervisor, así conocer la dirección de la pila ajena ya no
  basta para tocarla. Cada cambio de contexto carga el CR3 del
  proceso que entra y lo verifica releyendo el registro (medido
  en QEMU: CR3 distintos por hueco, 5 cambios de CR3 en la
  ronda cooperativa ABABAB y CR3 del núcleo restaurado al
  volver), versión `0x000C0013`. Límite honesto: código RX
  compartido y mismo espacio virtual en identidad, sin ASLR ni
  direcciones virtuales distintas por proceso todavía; sigue sin
  Wi-Fi en el kernel propio y ChaseOS Debian sigue siendo el
  usable.
- **Código propio por proceso** (etapa 12t, M-439, marcador
  `CHASEOS_RUST_USER_CODE_OK`): cada hueco de la ronda tiene su
  página física de código RX distinta y el mapa de cada proceso
  la expone en la misma dirección virtual de código; las páginas
  físicas de código ajenas quedan supervisor en ese mapa y en el
  del núcleo, así un proceso ya no ejecuta ni lee el código del
  otro por conocer su dirección física. Medido en QEMU en las
  dos corridas del comando `usuario`: código físico
  `0x...d8a8000` / `0x...d8a9000` para A y B con la misma
  dirección virtual, orden ABABAB, preempción CDCDCD y rondas
  CDECDECDE y CCDECDEDE intactas, versión `0x000C0014`. Límite
  honesto: mismo espacio virtual en identidad para el resto,
  sin ASLR ni cargador de programas todavía; sigue sin Wi-Fi en
  el kernel propio y ChaseOS Debian sigue siendo el usable.
- **USB xHCI: enumeración** (M-442, comando `usb`, marcador
  `CHASEOS_RUST_XHCI_OK`): controlador propio desde la
  especificación pública xHCI, cero crates y por sondeo sin IRQ
  todavía. Descubre el controlador por clase PCI `0C0330`, lee
  los registros de capacidad y operación por MMIO, reclama la
  propiedad legada si el firmware la retiene, para y resetea el
  controlador, monta DCBAA (con scratchpad si lo pide), anillo
  de comandos y anillo de eventos con ERST, resetea el primer
  puerto conectado, habilita ranura (Enable Slot), direcciona
  el dispositivo (Address Device con contextos de entrada y
  EP0) y lo enumera por el endpoint de control:
  GET_DESCRIPTOR de dispositivo y de configuración con la clase
  de la primera interfaz, corrección del paquete EP0 con
  Evaluate Context si difiere y SET_CONFIGURATION, todo con
  código de completado 1 verificado. Medido en QEMU q35 con
  `qemu-xhci` y teclado USB: OVMF deja el BAR0 en
  `0xC000000000` (768 GiB, fuera del mapa identidad), así que el
  driver lo reubica bajo 4 GiB en un hueco PCI libre (evitando
  el ECAM de `0xE0000000`) y solo lo acepta si los registros de
  capacidad responden sanos, restaurando el BAR original si no;
  capacidad versión `0x0100`, 8 puertos, 64 ranuras, contexto
  de 32 bytes, puerto 5 HS, ranura 1, dirección USB 1, teclado
  `0627:0001` clase HID 3/1/1, configuración de 34 bytes. La
  misma enumeración verificó un almacenamiento USB SuperSpeed
  `46f4:0001` clase 8/6/80 en el puerto 1. Límite honesto: un
  solo dispositivo en el puerto raíz sin hubs, sin informes HID
  ni transferencias bulk todavía, y al cerrar el comando se
  detiene el controlador y se devuelve la arena como los demás
  drivers por comando; estado persistente con IRQ es el paso
  siguiente. Sigue sin Wi-Fi en el kernel propio y ChaseOS
  Debian sigue siendo el usable.
- **Informe USB HID por interrupción** (M-449, comando `usb`,
  marcador `CHASEOS_RUST_USB_HID_OK`): tras enumerar, el kernel
  busca el endpoint de interrupción IN del teclado en el
  descriptor de configuración, lo configura con Configure
  Endpoint (contexto de endpoint tipo 7, intervalo convertido a
  unidades xHCI de 125 µs), pone `SET_IDLE 0` y
  `SET_PROTOCOL boot` por EP0 y encola un TRB normal con IOC en
  el anillo del endpoint. En QEMU el endpoint es `0x81` (DCI 3,
  paquete 8, intervalo de descriptor 7 → xHCI 6), la prueba
  pulsa `h` por el monitor al ver el anuncio de espera y el
  kernel verifica el informe boot de 8 bytes con tecla código
  `0x0b` y modificadores `0x00`. Suite: 70 marcadores derivados,
  69 exigibles en QEMU y 1 exento ath9k de hardware real.
  Límites honestos: la tecla todavía no entra a la terminal, sin
  hubs, sin ratón HID, sin estado persistente ni IRQ; el
  controlador se detiene al cerrar el comando como antes.
  Evidencia `evidencia/prueba-qemu-m449-usb-hid-2026-12-24.log`.
- **Teclado USB HID persistente en la terminal** (M-451, comando
  `usb`, marcador `CHASEOS_RUST_USB_HID_TERMINAL_OK`): si la
  enumeración y el informe boot verifican, el controlador ya no
  se detiene ni la arena se rebobina; el estado xHCI queda vivo y
  la terminal `chase>` sondea el anillo de eventos sin bloquearse
  entre tecla y tecla. Cada informe se compara con el anterior y
  solo las teclas nuevas entran a la terminal (mantener no repite,
  soltar no escribe), traducidas a los mismos bytes del PS/2:
  letras con mayúscula por shift, dígitos y símbolos, enter,
  borrado, escape, flechas, inicio/fin/suprimir y Ctrl+letra. En
  QEMU la prueba teclea `eco usb-terminal` entero por el teclado
  USB tras el comando `usb`, el comando se ejecuta en `chase>` y
  un segundo `usb` informa 17 teclas entregadas y 0 errores sin
  re-enumerar; al retirar el dispositivo en caliente el kernel lo
  declara y apaga el teclado USB sin tumbar la terminal. Suite:
  71 marcadores derivados, 70 exigibles en QEMU y 1 exento ath9k
  de hardware real. Límites honestos: sondeo en el bucle de la
  terminal, todavía sin IRQ xHCI; durante un comando largo solo
  queda buffered un informe en el TRB pendiente; sin hubs, sin
  ratón HID, sin caps lock ni repetición automática; la memoria
  DMA del estado persistente queda retenida hasta apagar.
  Evidencia `evidencia/prueba-qemu-m451-usb-hid-terminal-2026-12-24.log`.
- **IRQ xHCI del teclado USB** (M-452, marcador
  `CHASEOS_RUST_USB_HID_IRQ_OK`): al quedar el teclado persistente
  se arma la interrupción del controlador, MSI-X preferida
  (entrada 0 de la tabla, vector 81 al LAPIC; MSI y luego INTx de
  respaldo si no hay MSI-X), con `IMAN.IE` y `USBCMD.INTE`
  encendidos. El manejador solo cuenta, limpia `IMAN.IP` y los
  bits RW1C de `USBSTS`, apaga IE hasta que la terminal consume
  el evento y avanza ERDP, y manda EOI; la terminal sigue
  consumiendo el anillo de eventos al despertar del `hlt`, con el
  sondeo de respaldo si la IRQ no se puede armar. La INTx en QEMU
  (línea 11) resultó compartida con otro PCI que dejaba la línea
  levantada en tormenta, medido con `USBSTS=0`; por eso MSI-X
  manda. En QEMU: vector 81, 35 interrupciones y 0 ajenas tras
  teclear `eco usb-terminal` por USB, 17 teclas y 0 errores.
  Suite: 72 marcadores derivados, 71 exigibles en QEMU y 1 exento
  ath9k. Límites honestos: un solo informe buffered durante
  comandos largos, sin hubs, sin ratón HID, sin caps lock ni
  repetición automática, memoria DMA retenida hasta apagar.
  Evidencia `evidencia/prueba-qemu-m452-usb-hid-irq-2026-12-24.log`.
- **Caps lock del teclado USB** (M-453, marcador
  `CHASEOS_RUST_USB_HID_CAPS_OK`): la tecla `0x39` alterna el
  estado al pulsar (soltar no alterna, por la diferencia contra
  el informe anterior), las letras salen con shift XOR caps y
  los dígitos quedan intactos, y la luz se manda por
  `SET_REPORT` de salida (tipo 2, id 0, bit 1) por el EP0
  persistente antes de re-encolar el TRB de interrupción, así
  el anillo de eventos solo trae el estado de esa transferencia
  y no hay que demultiplexar informes en la espera. En QEMU:
  caps activo teclea `ECO CAPS`, al apagarlo `eco caps-off`
  vuelve a ejecutarse; segundo `usb` informa 39 teclas, 0
  errores, 2 alternancias, 2 LED verificados con código 1, 0
  errores LED y 83 interrupciones xHCI con 0 ajenas. Suite: 73
  marcadores derivados, 72 exigibles en QEMU y 1 exento ath9k.
  Límites honestos: solo luz de caps (sin num/scroll lock), un
  solo informe buffered durante comandos largos, sin hubs, sin
  ratón HID ni repetición automática, memoria DMA retenida
  hasta apagar. Evidencia
  `evidencia/prueba-qemu-m453-usb-hid-caps-2026-12-24.log`.
- **Repetición automática del teclado USB** (M-454, marcador
  `CHASEOS_RUST_USB_HID_REPEAT_OK`): la última tecla nueva que
  traduce a byte queda como objetivo con sus modificadores; si
  sigue mantenida, el sondeo de la terminal la repite tras un
  retardo de 500 ms y luego cada 100 ms, escalados con los
  ticks APIC por segundo vigentes (100 Hz al arrancar, 1000 Hz
  tras `calibrar`), aunque no llegue informe nuevo. Soltarla
  la detiene, soltar shift con la letra mantenida baja la
  repetición, y un comando largo no produce ráfaga de
  recuperación (una repetición vencida, no todas). En QEMU:
  mantener `x` 1600 ms por el monitor produjo una ristra de
  13 x (1 inicial + 12 repeticiones contadas); segundo `usb`
  informa 53 teclas, 0 errores y 87 interrupciones xHCI con
  0 ajenas. Suite: 74 marcadores derivados, 73 exigibles en
  QEMU y 1 exento ath9k. Límites honestos: solo se repite la
  última tecla (sin repetición de combinaciones ni de caps),
  un solo informe buffered durante comandos largos, sin hubs
  ni ratón HID, memoria DMA retenida hasta apagar. Evidencia
  `evidencia/prueba-qemu-m454-usb-hid-repeat-2026-12-24.log`.
- **Num lock y scroll lock del teclado USB** (M-455, marcador
  `CHASEOS_RUST_USB_HID_LOCKS_OK`): las teclas 0x53 y 0x47
  alternan su estado al pulsar igual que caps y comparten el
  byte de luces del `SET_REPORT` por EP0 (bit 0 num, bit 1
  caps, bit 2 scroll), así ninguna luz pisa a las otras. El
  teclado numérico entrega operadores y enter siempre, dígitos
  y punto con num activo, y navegación (inicio, fin, flechas,
  suprimir) sin num; re-pag, av-pag, insertar y centro no
  tienen código interno y no escriben. En QEMU: con num activo
  se tecleó `eco num-78` con las teclas numéricas y se ejecutó;
  segundo `usb` informa 63 teclas, 0 errores, caps, num y
  scroll con 2 alternancias cada uno y apagados al final, 6
  LED verificados código 1, 0 errores LED, 11 repeticiones y
  117 interrupciones xHCI con 0 ajenas. Suite: 75 marcadores
  derivados, 74 exigibles en QEMU y 1 exento ath9k. Límites
  honestos: scroll lock solo alternaba su luz (efecto en la
  terminal desde M-456), un solo informe buffered durante comandos
  largos, sin hubs ni ratón HID, memoria DMA retenida hasta
  apagar. Evidencia
  `evidencia/prueba-qemu-m455-usb-hid-locks-2026-12-24.log`.
- **Efecto de scroll lock en la terminal** (M-456, marcador
  `CHASEOS_RUST_USB_HID_SCROLL_LOCK_OK`): con scroll lock activo
  la consola GOP deja de desplazar, como el scroll lock
  clásico: la línea nueva reutiliza la fila inferior y las
  filas superiores quedan congeladas, mientras el serial sigue
  recibiendo todo el texto porque `print()` escribe serial
  antes que GOP. El kernel cuenta las líneas retenidas y
  verifica él mismo que el contador de desplazamientos no se
  movió entre encender y apagar. En QEMU: con scroll activo se
  ejecutaron `ayuda` (salida larga) y `eco scroll-congelado`
  tecleados por USB; segundo `usb` informa 48 líneas retenidas
  sin desplazar, congelamiento verificado sí, 91 teclas, 0
  errores, 8 LED verificados código 1, 0 errores LED, 12
  repeticiones y 175 interrupciones xHCI con 0 ajenas. Suite:
  76 marcadores derivados, 75 exigibles en QEMU y 1 exento
  ath9k. Límites honestos: las líneas retenidas no se repetían
  en pantalla al apagar (resuelto en M-459), un solo informe
  buffered durante comandos largos, sin hubs ni ratón HID,
  memoria DMA retenida hasta apagar. Evidencia
  `evidencia/prueba-qemu-m456-usb-hid-scroll-lock-2026-12-24.log`.
- **Repetición de lo retenido al apagar scroll lock** (M-459,
  marcador `CHASEOS_RUST_USB_HID_SCROLL_REPLAY_OK`): cada línea
  que scroll lock retiene se guarda con sus colores en un
  buffer acotado (64 líneas de 160 columnas; lo que pase del
  tope se cuenta como no guardado y sigue completo en el
  serial) y al apagar se repiten en la consola GOP en el orden
  en que salieron, desplazando la pantalla como si hubiera
  ocurrido entonces. El kernel se verifica comparando la fila
  inferior resultante contra la última línea guardada. En
  QEMU: 47 líneas repetidas al apagar tras `ayuda` y
  `eco scroll-congelado`, 48 repetidas en total, 0 no guardadas
  por tope, repetición verificada sí, 91 teclas, 0 errores,
  8 LED verificados código 1, 175 interrupciones xHCI con
  0 ajenas. Suite: 77 marcadores derivados, 76 exigibles en
  QEMU y 1 exento ath9k. Límites honestos: tope de 64 líneas
  guardadas por episodio, un solo informe buffered durante
  comandos largos, sin hubs ni ratón HID, memoria DMA retenida
  hasta apagar, sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m459-usb-hid-scroll-replay-2026-12-24.log`.
- **Ratón HID USB persistente** (M-462, marcador
  `CHASEOS_RUST_USB_MOUSE_OK`): tras verificar el teclado, el
  comando `usb` busca un segundo dispositivo en otro puerto
  raíz y, si es ratón boot (clase 3, proto 2), lo enumera
  sobre el mismo controlador con ranura, EP0, contextos y
  endpoint de interrupción propios; si no hay segundo
  dispositivo o no es ratón boot, lo declara y el teclado
  sigue. Los informes boot (botones, dx, dy firmados) se
  demultiplexan por la dirección del TRB pendiente, tanto en
  el sondeo de la terminal como en la espera del SET_REPORT
  de luces, y se acumulan sin tocar todavía el cursor GOP.
  En QEMU: puerto 6, ranura 2, endpoint 0x81 DCI 3, 4
  informes, dx total 30, dy total 30, botones vistos 1,
  0 errores, con el teclado entregando 85 teclas, 0 errores,
  8 LED código 1 y 179 interrupciones xHCI con 0 ajenas.
  Suite: 78 marcadores derivados, 77 exigibles en QEMU y
  1 exento ath9k; la corrida de cierre usó el ensanche
  declarado `CHASEOS_TICKS_MIN=300` por carga del anfitrión
  (mediciones de calibración de 376–689 ticks/s con todos
  los marcadores presentes en los intentos previos).
  Límites honestos: un solo ratón boot en puerto raíz, sin
  hubs, el ratón aún no mueve el cursor GOP, un solo informe
  buffered durante comandos largos, memoria DMA retenida
  hasta apagar, sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m462-usb-mouse-2026-12-24.log`.
- **Ratón USB mueve el cursor GOP visible** (M-464, marcador
  `CHASEOS_RUST_USB_MOUSE_CURSOR_OK`): los informes del ratón
  HID USB persistente se suman en `pointer_poll`, la misma ruta
  que dibuja el cursor del ratón PS/2, con el signo de dy
  propio de cada uno (PS/2 positivo hacia arriba se resta;
  HID positivo hacia abajo se suma, como la y de pantalla) y
  los botones de ambos combinados para el relleno amarillo.
  El segundo `usb` aplica lo pendiente, relee los píxeles del
  cursor en el framebuffer y solo emite el marcador si el
  desplazamiento USB completo quedó aplicado. En QEMU: 4
  informes, dx 30 y dy 30 aplicados 30 de 30, 2 movimientos
  USB aplicados, posición x=670 y=430 (centro 640,400 más el
  neto 30,30), píxeles 106/106, y la verificación externa por
  captura PPM vio los 65 blancos del cursor desplazados
  exactamente 30,30 (caja 641,402 a 671,432) sin blancos
  residuales en la caja anterior; teclado con 90 teclas,
  0 errores y 178 interrupciones xHCI con 0 ajenas. Suite:
  79 marcadores derivados, 78 exigibles en QEMU y 1 exento
  ath9k; cierre con el ensanche declarado
  `CHASEOS_TICKS_MIN=300` por carga del anfitrión (segunda
  medición 516 ticks/s). Límites honestos: un solo ratón boot
  en puerto raíz, sin hubs, cursor por software sin
  aceleración, un solo informe buffered durante comandos
  largos, memoria DMA retenida hasta apagar, sin WiFi real
  todavía. Evidencia
  `evidencia/prueba-qemu-m464-usb-mouse-cursor-2026-12-24.log`.
- **Desconexión en caliente del ratón USB** (M-465, marcador
  `CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK`): el evento de cambio
  de puerto xHCI (tipo 34) se distingue por puerto —antes
  cualquier cambio apagaba el teclado—; si es el puerto del
  ratón y su PORTSC ya no tiene CCS, se apaga solo el ratón
  (botones a cero para que el cursor no quede en amarillo),
  se limpian los bits de cambio del PORTSC y teclado, IRQ y
  cursor siguen vivos. Lo mismo si el TRB de informe del
  ratón falla con su puerto ya vacío: es desconexión, no
  error contado. Un puerto ajeno a ambos también se atiende
  sin apagar nada; solo el puerto del teclado lo apaga. El
  tercer `usb` emite el marcador solo con teclas USB nuevas
  entregadas tras la desconexión y píxeles del cursor
  releyendo el framebuffer. En QEMU (`device_del usbmouse`
  con el teclado vivo): anuncio en el puerto 6, `eco
  tras-raton-fuera` tecleado entero por el teclado USB tras
  retirar el ratón (teclas 91 a 112, 21 tras la desconexión,
  0 errores), cursor x=670 y=430 píxeles 106/106, captura PPM
  externa con los mismos 65 blancos en la caja 671,432 que
  antes de retirarlo, 222 interrupciones xHCI con 0 ajenas.
  Suite: 80 marcadores derivados, 79 exigibles en QEMU y
  1 exento ath9k, sin ensanche de calibración (segunda
  medición 963 ticks/s). Límites honestos: sin hubs, sin
  re-conexión en caliente del ratón todavía (repetir `usb`
  con el teclado vivo informa estado, no re-enumera el
  ratón), memoria DMA retenida hasta apagar, sin WiFi real
  todavía. Evidencia
  `evidencia/prueba-qemu-m465-usb-mouse-hotunplug-2026-12-24.log`.
- **Reconexión en caliente del ratón USB** (M-466, marcador
  `CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK`): con el ratón retirado,
  un puerto raíz nuevo con CCS (el mismo u otro: en QEMU salió
  del puerto 6 y volvió por el 7) marca la reconexión pendiente
  y el sondeo de la terminal re-enumera solo el ratón sobre el
  estado persistente, sin detener el controlador ni
  re-enumerar el teclado. La ranura vieja se libera con
  Disable Slot, los DMA propios del ratón se re-inicializan,
  los contadores quedan acumulativos y un informe del teclado
  que complete durante la espera se difiere y se procesa al
  salir, sin perder la tecla. La re-enumeración verifica que
  el dispositivo sea ratón boot (clase 3, proto 2); si no
  verifica, el ratón queda apagado declarado sin reintento
  automático. El cuarto `usb` emite el marcador solo con
  informes y teclas nuevos tras la reconexión, ranura vieja
  liberada y desplazamiento total aplicado al cursor. En QEMU
  (`device_add usb-mouse` con el teclado vivo): puerto 7,
  ranura vieja 2 liberada con código 1 y reusada, 4 informes
  tras reconectar (8 acumulados, dx/dy 40/40 aplicados de
  40/40), `eco tras-raton-vuelto` por teclado USB (teclas 111
  a 133, 22 tras la reconexión, 0 errores), cursor x=680
  y=440 píxeles 106/106, captura PPM externa con los 65
  blancos desplazados neto 10,10 (caja 671,432 a 681,442),
  272 interrupciones xHCI con 0 ajenas. Suite: 81 marcadores
  derivados, 80 exigibles en QEMU y 1 exento ath9k, sin
  ensanche de calibración (segunda medición 993 ticks/s).
  Límites honestos: sin hubs, un solo ratón boot, sin
  reintento automático si la re-enumeración no verifica,
  memoria DMA retenida hasta apagar, sin WiFi real todavía.
  Evidencia
  `evidencia/prueba-qemu-m466-usb-mouse-hotplug-2026-12-24.log`.
- **Clic del ratón USB sobre botones de la consola** (M-467,
  marcador `CHASEOS_RUST_USB_MOUSE_CLICK_OK`, comando
  `botones`): el panel dibuja `[ayuda] [version] [reloj]
  [limpiar]` con fondo amarillo en el buffer de celdas y
  declara la celda y el pixel objetivo del botón `version`
  junto a la posición del cursor. El flanco izquierdo del
  ratón HID USB se detecta en `pointer_poll` (contexto
  normal, nunca en IRQ; el PS/2 no encola) y solo encola si
  el punto caliente cae sobre una palabra entre corchetes de
  la lista permitida cerrada: el texto plano de la salida no
  ejecuta nada. La terminal en reposo, con la línea vacía,
  resalta el botón en verde, verifica el pixel releyendo el
  GOP y ejecuta su comando; con texto tecleado sin ejecutar
  el clic se declara ignorado y no se pisa la línea. En QEMU
  el arnés movió el ratón USB reconectado desde x=680 y=440
  hasta el objetivo x=150 y=747 (celda col 8 fila 41) y
  pulsó: `clic consola: boton [version] celda col 12 fila 41
  activado por raton USB, resaltado verificado si`, la
  salida de `version` apareció una vez más, la captura PPM
  externa contó 1377 píxeles verdes de resaltado y el quinto
  `usb` informó encolados 1, activados 1, ignorados 0, con
  133 teclas USB, 0 errores y 285 interrupciones xHCI con
  0 ajenas. Suite: 82 marcadores derivados, 81 exigibles en
  QEMU y 1 exento ath9k, sin ensanche de calibración
  (segunda medición 996 ticks/s). Límites honestos: solo
  botones del panel y lista permitida cerrada, un clic
  encolado a la vez, sin doble clic ni arrastre, sin hubs,
  sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m467-usb-mouse-click-2026-12-24.log`.
- **Desconexión en caliente del teclado USB** (M-468,
  marcador `CHASEOS_RUST_USB_HID_HOTUNPLUG_OK`): retirar el
  teclado ya no tumba el ratón USB ni el cursor GOP. El
  cambio de puerto se distingue por puerto: el del teclado
  sin CCS lo apaga solo a él (sin repetición ni TRB nuevo,
  también si el TRB o el SET_REPORT de luces fallan con el
  puerto ya vacío), pero el anillo de eventos y la IRQ xHCI
  siguen vivos y el sondeo continúa solo para el ratón. Con
  el puerto aún vacío, repetir `usb` informa el estado con
  los informes del ratón tras el retiro en vez de re-enumerar
  encima; si el teclado vuelve con CCS se declara y repetir
  `usb` re-enumera completo como antes. En QEMU
  `device_del usbkbd`: puerto 5 anunciado, 3 informes del
  ratón tras retirar el teclado, cursor 106/106 releyendo el
  framebuffer, 133 teclas USB con 0 errores y 289
  interrupciones xHCI con 0 ajenas. Suite: 83 marcadores
  derivados, 82 exigibles en QEMU y 1 exento ath9k, sin
  ensanche de calibración (segunda medición 1006 ticks/s).
  Límites honestos: sin re-enumeración en caliente del
  teclado todavía (eso es el siguiente paso), sin hubs, sin
  WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m468-usb-hid-hotunplug-2026-12-24.log`.
- **Reconexión en caliente del teclado USB** (M-473/M-480,
  marcador `CHASEOS_RUST_USB_HID_HOTPLUG_OK`): si el teclado
  retirado vuelve con CCS en un puerto raíz, el sondeo lo
  re-enumera solo a él (libera su ranura vieja con Disable
  Slot y reusa sus DMA) sin re-enumerar el ratón USB, que
  sigue vivo con su cursor GOP; simétrico a la reconexión
  del ratón de M-466. En QEMU `device_add usb-kbd` tras el
  retiro: puerto 8 re-enumerado sin re-enumerar el ratón,
  24 teclas tras la reconexión (eco `tras-teclado-vuelto`
  tecleado con el teclado reconectado), 3 informes del
  ratón tras la reconexión, ratón vivo sí, cursor 106/106
  releyendo el framebuffer y 157 teclas USB entregadas en
  total. Suite: 84 marcadores derivados, 83 exigibles en
  QEMU y 1 exento ath9k, sin ensanche de calibración
  (segunda medición 978 ticks/s). Límites honestos: sin
  hubs, un solo teclado boot en puerto raíz, sin WiFi real
  todavía. Evidencia
  `evidencia/prueba-qemu-m480-usb-hid-hotplug-2026-12-24.log`.
- **Doble clic del ratón USB sobre botones de la consola**
  (M-481, marcador `CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK`):
  el primer clic izquierdo sobre un botón del panel espera
  una ventana de 700 ticks APIC (unos 700 ms a 1000 Hz, la
  ventana clásica de doble clic); si en esa ventana llega el
  segundo clic sobre el mismo botón (misma palabra, misma
  celda y misma fila), la activación es una sola y queda
  marcada doble, con resaltado cian (80,200,255) distinto
  del verde del clic simple, verificado por píxel releyendo
  el GOP y por captura PPM externa. Si la ventana vence sin
  segundo clic, se activa como simple: el precio honesto es
  que el clic simple tarda esa ventana en ejecutarse, como
  en cualquier interfaz que desambigua; sin APIC se activa
  de una como simple. En QEMU el arnés hizo primero el clic
  simple de M-467 y luego dos pulsaciones seguidas sobre
  `[version]`: `doble clic consola: boton [version] celda
  col 12 fila 41 activado por raton USB, resaltado
  verificado si, activados 2, doble clic intervalo ticks
  320 de ventana 700, dobles activados 1`, `version`
  ejecutada una sola vez por el doble clic, 1377 píxeles
  cian en la captura y contadores encolados 2, activados 2,
  ignorados 0, dobles encolados 1, dobles activados 1.
  Suite: 85 marcadores derivados, 84 exigibles en QEMU y
  1 exento ath9k, sin ensanche de calibración (segunda
  medición 1016 ticks/s). Límites honestos: solo botones
  del panel y lista permitida cerrada, un clic encolado a
  la vez, sin arrastre todavía, sin hubs, sin WiFi real
  todavía. Evidencia
  `evidencia/prueba-qemu-m481-usb-mouse-double-click-2026-12-24.log`.
- **Arrastre del ratón USB con el botón izquierdo mantenido**
  (M-482, marcador `CHASEOS_RUST_USB_MOUSE_DRAG_OK`): al
  pulsar se guarda el punto de arranque y, si con el botón
  aún pulsado el cursor se aleja al menos 24 píxeles, el
  gesto deja de ser clic: el clic encolado de esa pulsación
  se cancela (arrastrar desde un botón no lo ejecuta) y al
  soltar queda un arrastre completado con distancia (raíz
  entera, sin flotantes), movimientos con botón y las
  celdas del segmento recorrido resaltadas en naranja
  (255,140,0) en el buffer de celdas, verificadas por
  píxel releyendo el GOP y por captura PPM externa. Un
  movimiento corto con botón (< 24 px) sigue siendo clic.
  En QEMU el arnés pulsó sobre `[version]`, arrastró
  100 px a la derecha y 60 hacia abajo (52 efectivos: el
  borde inferior de 800 px recortó el resto) y soltó:
  `arrastre consola: desde x=150 y=747 hasta x=250 y=799
  dx 100 dy 52 distancia px 112, movimientos con boton 2,
  umbral px 24, celdas resaltadas verificadas si,
  arrastres completados 1, clics cancelados por arrastre
  1`, `version` no ejecutada por el arrastre y 1620
  píxeles naranjas en la captura. Suite: 86 marcadores
  derivados, 85 exigibles en QEMU y 1 exento ath9k, sin
  ensanche de calibración (segunda medición 924 ticks/s).
  Límites honestos: el arrastre resalta celdas pero aún no
  mueve ventanas ni selecciona texto para copiar, sin
  hubs, sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m482-usb-mouse-drag-2026-12-24.log`.
- **Selección de texto con el arrastre y portapapeles**
  (M-483, marcador `CHASEOS_RUST_USB_MOUSE_SELECT_OK`): al
  completar un arrastre, el texto de las celdas entre el
  punto de arranque y el de fin, en orden de lectura fila
  por fila (saltos de fila como ` | `, espacios de cola
  recortados), se copia a un portapapeles acotado del
  kernel de 512 bytes; el comando `portapapeles` lo muestra
  y `usb` informa copias y bytes. En QEMU el arrastre desde
  dentro de `[version]` copió 113 bytes: `seleccion
  consola: texto copiado al portapapeles bytes 113, copias
  1, texto "sion] [reloj] [limpiar] | boton version en
  celda col 8 fila 41, objetivo x=150 y=747, cursor x=150
  y=747 | chase>"` (arranca en `sion]` porque el punto de
  pulsación cae dentro de la palabra: la selección es
  honesta desde el punto, no desde la palabra), y
  `portapapeles` mostró el mismo texto. Suite: 87
  marcadores derivados, 86 exigibles en QEMU y 1 exento
  ath9k, sin ensanche de calibración (segunda medición
  1039 ticks/s). Límites honestos: copiar sí, pegar en la
  línea todavía no; sin hubs, sin WiFi real todavía.
  Evidencia
  `evidencia/prueba-qemu-m483-usb-mouse-select-2026-12-24.log`.
- **Pegar el portapapeles en la línea con Ctrl-V** (M-485,
  marcador `CHASEOS_RUST_USB_MOUSE_PASTE_OK`): Ctrl-V en la
  terminal (también desde el teclado USB HID, que traduce
  Ctrl+V a 0x16) inserta el portapapeles del kernel en el
  cursor, solo imprimibles, acotado al tope de la línea de
  128 bytes y declarando si truncó; pegar no ejecuta nada
  (no es Enter) y `usb` informa pegados y último tamaño.
  En QEMU, tras copiar 113 bytes con el arrastre, Ctrl-V
  insertó `113 de 113, truncado no, pegados 1, linea bytes
  113` y la línea pegada se vio tras el prompt; luego
  Ctrl-U la limpió. Suite: 88 marcadores derivados, 87
  exigibles en QEMU y 1 exento ath9k, sin ensanche de
  calibración (segunda medición 1007 ticks/s). Límites
  honestos: la línea sigue topada a 128 bytes (un
  portapapeles de 512 se trunca declarado), sin hubs, sin
  WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m485-usb-mouse-paste-2026-12-24.log`.
- **Cortar la línea al portapapeles con Ctrl-X** (M-488,
  marcador `CHASEOS_RUST_TERMINAL_CUT_OK`): Lucas autorizó
  seguir procesando el clon pese a la alerta de seguridad que
  bloqueó M-487. Ctrl-X copia la línea completa al
  portapapeles acotado de 512 bytes y la limpia sin
  ejecutarla; como la línea topa en 128 bytes, el corte
  nunca trunca. En QEMU, tras pegar 113 bytes con Ctrl-V,
  Ctrl-X cortó `113, cortes 1, bytes en portapapeles 113,
  linea bytes 0` y `portapapeles` releyó el mismo texto.
  Suite: 89 marcadores derivados, 88 exigibles en QEMU y 1
  exento ath9k, segunda medición 1000 ticks/s. Límites
  honestos: sin hubs, sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m488-terminal-cut-2026-12-24.log`.
- **Llamada 14 sistema para el init de Chase Go** (M-489,
  marcador `CHASEOS_RUST_INIT_SYSINFO_OK`, versión de la
  ventanilla `0x000C0017`): el siguiente paso declarado era
  el init reducido de Chase Go en espacio de usuario, y su
  primera necesidad real es saber la RAM del equipo para
  sugerir modelo local o API propia sin precargar nada,
  como ordenó Lucas. En el anfitrión de desarrollo
  `chase-init-go` lee `/proc/meminfo`; encima de este kernel
  no hay `/proc`, así que la llamada 14 entrega por
  selector la RAM usable en MiB (0), la región mayor en MiB
  (1), la arena del núcleo en MiB (2), la arena usada en
  KiB (3) y las regiones del mapa UEFI (4); otro selector
  devuelve `-22` sin inventar datos y ningún selector
  escribe ni reserva nada. En QEMU: `syscall sistema RAM
  usable MiB 198 region mayor MiB 163 arena MiB 64 arena
  usada KiB 14 regiones 125 selector invalido devolvio
  -22`, y el programa de anillo 3 verificó la misma
  coherencia (RAM positiva, región mayor positiva y no
  mayor que la RAM, selector 99 en `-22`) antes de salir
  42. Con 198 MiB la sugerencia del init es equipo humilde:
  solo herramientas locales o API propia, sin modelo local.
  `chase-init-go` documenta el contrato y su prueba de
  anfitrión (`go test ./...`) fija los umbrales de
  sugerencia por RAM. Suite: 90 marcadores derivados, 89
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 998 ticks/s, EFI 614912 bytes. Límites
  honestos: el binario Go todavía no corre encima (falta
  compilarlo para este espacio de usuario; sin ELF ni
  relocalización todavía), sin hubs, sin WiFi real todavía.
  Evidencia
  `evidencia/prueba-qemu-m489-init-sysinfo-2026-12-24.log`.
- **Init CHX1 de prueba** (M-490, marcador
  `CHASEOS_RUST_INIT_CHX_OK`): el siguiente paso declarado
  tras la llamada 14 era juntar las dos ventanillas que el
  init reducido necesita, y eso hace `INIT.CHX` (2153 bytes,
  código 585, datos 1536, clusters FAT 16→17→18), un
  programa CHX1 de anillo 3 ensamblado en el arnés como
  ensayo del init Go reducido antes de compilar Go para
  este espacio de usuario. Recoge sus argumentos con la
  llamada 13 exigiendo `chase-init` exacto, lee la RAM
  usable con la llamada 14 selector 0 y aplica los mismos
  umbrales de sugerencia de `chase-init-go` (0 desconocida
  sale 82, menos de 2048 MiB humilde 78, menos de 4096
  pequeño 79, menos de 8192 mediano 80, resto grande 81),
  imprimiendo argumentos y sugerencia en terminal. El
  núcleo calcula el tramo esperado desde su propia cuenta
  de RAM y solo emite el marcador si la salida coincide.
  En QEMU (256 MiB): `init CHX1: argumentos chase-init`,
  `init CHX1: sugerencia equipo humilde: solo herramientas
  locales o API propia; modelo local no recomendado`,
  salida 78 con 7 llamadas y CS `0x002b`, RAM usable
  198 MiB. Suite: 91 marcadores derivados, 90 exigibles
  en QEMU y 1 exento ath9k de hardware real, segunda
  medición 996 ticks/s, EFI 615424 bytes. Límites
  honestos: es un ensayo CHX1, el binario Go todavía no
  corre encima (sin ELF ni relocalización todavía), sin
  hubs, sin WiFi real todavía. Evidencia
  `evidencia/prueba-qemu-m490-init-chx-2026-12-24.log`.
- **Red cableada Intel e1000/e1000e** (M-442 carril 11, marcador
  `CHASEOS_RUST_E1000_OK`, comando `e1000`): controlador mínimo
  propio, cero crates, para el 82540EM (PCI `8086:100e`, el
  `e1000` de QEMU) y el 82574L (`8086:10d3`, el `e1000e`), por
  BAR0 MMIO con MAC leída de la EEPROM (82540EM, contrastada con
  RAL/RAH) o de RAL/RAH (82574L), anillos RX/TX de 32
  descriptores legacy con DMA y buffers de 2048 bytes, enlace
  negociado y sondeo acotado por ticks APIC sin IRQ de red.
  Tráfico real contra la red de usuario de QEMU reusando el
  checksum de la pila IPv4 existente: ARP broadcast por
  10.0.2.2 y ping ICMP al gateway con la MAC aprendida, ambos
  TX con DD y ambas respuestas verificadas por el anillo RX.
  Medido en QEMU en los dos chips, sin virtio-net presente:
  MAC `52:54:00:12:34:57`, enlace a 1000 Mb/s, ARP respuesta
  64 bytes e ICMP respuesta 74 bytes. Límite honesto: sin IRQ
  de red y sin DHCP/TCP/DNS sobre e1000 todavía (eso vive hoy
  sobre virtio-net); la pila no está abstraída tras una
  interfaz de enlace común, así que el siguiente paso es esa
  abstracción o replicar DORA sobre este controlador. Prueba:
  `sh scripts/probar-qemu-e1000.sh`, registro en
  `evidencia/prueba-qemu-e1000-2026-12-24.log`.
- **Pila 802.11 común WiFi** (M-444 carril 1, marcador
  `CHASEOS_RUST_WIFI80211_OK`, comando `wifi`): la parte del WiFi
  que no depende del chipset, en `kernel-rust/src/wifi80211.rs`,
  Rust `no_std` y cero crates: tramas de gestión
  (beacon/probe/auth/asociación), IE RSN con clasificación
  abierta/WPA2/WPA3/transición/OWE, escaneo pasivo/activo y
  estación como máquinas de estados, apretón WPA2-PSK de 4 vías
  completo y criptografía propia verificada contra vectores
  públicos (SHA-1/256, HMAC, PBKDF2/PMK, PRF/PTK, AES-128, key
  wrap, CCMP). Pruebas: `cargo test` en `pruebas/wifi80211-host/`
  y autoprueba con AP simulado en QEMU. Límite honesto: sin
  driver de chipset todavía no hay WiFi real en el kernel propio
  y WPA3-SAE está detectado y declarado no implementado (la
  estación se niega ante SAE puro); diseño y contrato con los
  drivers en `docs/WIFI-PILA-80211-M444.md`.
- **WiFi M-444 integrado** (comando `wifi` unificado, marcador
  `CHASEOS_RUST_WIFI_M444_OK`): los carriles de la misión quedaron
  integrados en una sola corrida QEMU sobre la base de la etapa 12u:
  la pila 802.11/WPA2/CCMP de arriba, detección PCI ath9k escuela
  (`kernel-rust/src/ath9k.rs`, sin firmware; en QEMU no encontrada),
  detección MT7921/MT7922/MT7920 con crate de firmware verificado
  por huella (`wifi-mt7921/`, marcador
  `CHASEOS_RUST_WIFI_MT7921_SCAN_OK` solo por el escaneo PCI),
  clasificación Intel iwlwifi por familia
  (`kernel-rust/src/iwlwifi.rs`, marcador
  `CHASEOS_RUST_WIFI_INTEL_SCAN_OK` solo por clasificación),
  firmware bajo demanda con puerta de licencias por familia en
  `controladores-go/` (sin ningún blob en el repo), arnés de
  pruebas sin hardware en `pruebas/wifi-harness/` y la integración
  mínima de red del carril bloqueado: traducción 802.11↔Ethernet
  con DHCP DORA simulado (`kernel-rust/src/wifi_red.rs`, marcador
  `CHASEOS_RUST_WIFI_RED_OK`, IP de laboratorio 192.168.50.15).
  **Límite honesto: esto no es WiFi real funcionando.** QEMU no
  emula ninguna tarjeta WiFi, así que no hay escaneo, asociación
  ni datos reales probados; ath9k espera inivals PHY/RF y hardware,
  MT7921 e Intel esperan firmware cargado y hardware, y la
  siguiente prueba es en hardware real según `docs/WIFI.md`
  (inventario `lspci` del equipo, red de laboratorio temporal,
  primero abierta y después WPA2). ChaseOS Debian sigue cubriendo
  el WiFi real mientras tanto.
- **Escritura FAT acotada con diario simple** (M-442, marcador
  `CHASEOS_RUST_FAT_WRITE_OK`, comando `fatw`): primera escritura
  sobre virtio-blk legacy, deliberadamente mínima — un archivo
  fijo `PRUEBA.TXT` de 77 bytes en la raíz FAT12/16, un solo
  clúster, sin nombres largos ni subdirectorios — con diario por
  copia-al-escribir: datos completos en un clúster libre nuevo,
  marca de fin de cadena en todas las copias de la FAT y entrada
  de directorio como punto de compromiso, con `flush` virtio
  (`VIRTIO_BLK_F_FLUSH` negociado) y relectura entre fases; el
  clúster viejo se libera solo después del compromiso y la
  verificación final relee directorio, FAT y datos y comprueba
  que `HOLA.TXT` sigue intacto. La prueba lo crea (clúster 4) y
  lo reescribe (clúster 6, liberando el 4) y el anfitrión vuelve
  a verificar el contenido en la imagen del disco tras apagar
  QEMU. Límites honestos: no es FAT general (nombre y contenido
  fijos, sin borrar/truncar, clúster ≤ 4 KiB, 1–2 FAT), no hay
  diario en disco ni recuperación tras un corte — un corte en
  mitad del sector de directorio puede dañar ese sector y uno
  antes de liberar el clúster viejo solo lo filtra — y sin
  `flush` del dispositivo la durabilidad física no se promete.
- Prueba automática: `sh scripts/probar-qemu.sh` teclea comandos
  reales por serial y exige respuestas reales. Registro en
  `evidencia/prueba-qemu-etapa12t-m442-usb-2026-12-24.log` (la
  prueba inyecta teclas y ratón PS/2 reales por el monitor de
  QEMU: `sendkey a`, `sendkey backspace`, `sendkey shift`,
  `mouse_move`, `mouse_button`, y adjunta `qemu-xhci` con
  teclado USB para el comando `usb`).
- **SMP, núcleos secundarios** (M-442, marcador
  `CHASEOS_RUST_SMP_OK`, comando `smp`): el RSDP se captura de
  las tablas de configuración UEFI antes de
  `ExitBootServices`, el MADT se parsea con firma y checksum
  verificados (RSDP, XSDT/RSDT y MADT) y cada AP se despierta
  con INIT/SIPI por el ICR del LAPIC hacia un trampolín en
  memoria baja (`0x8000`, vector 8, solo si el mapa UEFI
  declara esa página convencional) que lo lleva de modo real
  a protegido y a largo con el CR3, la GDT y la IDT del
  núcleo y pila propia por AP. Cada AP enciende su LAPIC, lee
  su APIC ID de su propio registro, lo reporta él mismo por
  serial bajo cerrojo y queda aparcado en `cli`+`hlt` seguro;
  el marcador solo sale si todos los AP del MADT reportaron
  con identidad correcta. Medido en QEMU: con `-smp 2`,
  MADT de 2 núcleos, AP `apic_id 1` en línea y marcador; con
  `-smp 4`, los 3 AP (1, 2 y 3) en línea; con `-smp 1`, un
  solo núcleo declarado sin marcador. Límite honesto: hasta
  8 núcleos en modo xAPIC con tablas ACPI bajo 4 GiB, y los
  AP quedan aparcados: todavía no planifican trabajo ni hay
  x2APIC; sigue sin Wi-Fi en el kernel propio y ChaseOS
  Debian sigue siendo el usable.
- Prueba automática: `sh scripts/probar-qemu.sh` arranca QEMU
  con `-smp 2`, teclea comandos reales por serial y exige
  respuestas reales, incluido el reporte del AP y el marcador
  SMP. Registro en
  `evidencia/prueba-qemu-etapa12t-smp-2026-12-24.log` y en la
  corrida integrada M-442 con 58/58 marcadores.
- **Entropía del kernel** (etapa 12u, M-442, comando `rng`,
  marcador `CHASEOS_RUST_RNG_OK`): servicio interno de
  aleatorio para ASLR y uso general con tres fuentes fuertes
  —virtio-rng legacy PCI `1AF4:1005` por DMA (cola 0, un
  descriptor de escritura, sondeo acotado), RDSEED y RDRAND
  solo si CPUID los anuncia (hoja 7 EBX bit 18, hoja 1 ECX
  bit 30, reintentos acotados con CF verificado)— más mezcla
  débil siempre presente de ticks APIC, TSC y RTC crudo. El
  estado xoshiro256** de 256 bits se re-siembra absorbiendo
  material fresco en **cada** entrega, así dos llamadas
  seguidas difieren mientras una fuente fuerte responda. La
  llamada `12` llena 1..=256 bytes con la misma validación de
  rango de anillo 3 que escribir (`-22` longitud/nulo, `-14`
  fuera de rango) y el servicio interno ofrece `rng_u64`,
  `rng_below` sin sesgo de modulo y `rng_aslr_offset` alineado
  a página, que la integración M-442 ya usa para sortear las
  bases ASLR de la ronda. En
  QEMU la prueba presenta virtio-rng alimentado de
  `/dev/urandom` del anfitrión y CPU con `+rdrand,+rdseed`:
  dos llamadas de 32 bytes distintas, límites `-22`
  verificados y contadores de bytes DMA y éxitos de CPU en el
  registro, versión `0x000C0015`. Límites honestos de calidad:
  xoshiro256** no es un DRBG auditado tipo NIST, no hay
  estimación formal de entropía ni resiembra por teclado/ratón
  todavía, y sin fuente fuerte (hardware sin virtio-rng ni
  RDRAND/RDSEED) la mezcla ticks/RTC es predecible: el servicio
  sigue para uso general pero el marcador no se declara. Para
  claves de larga vida hará falta un DRBG auditado sobre esta
  misma siembra; sigue sin Wi-Fi en el kernel propio y ChaseOS
  Debian sigue siendo el usable.
- Prueba automática integrada: `sh scripts/probar-qemu.sh` y
  `sh scripts/regresion-qemu.sh` (58/58 marcadores), registro en
  `evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`.
- **ASLR básico por proceso** (etapa 12u, M-442, marcador
  `CHASEOS_RUST_ASLR_OK`): en el mapa de cada hueco de la ronda,
  su código RX y su página de datos/pila RW+NX viven en
  direcciones virtuales sorteadas de una región alta libre
  (`PML4[1]`, índices PDPT/PD/PT aleatorios, ~27 bits de diseño
  entre ambas páginas) y el alias en identidad queda supervisor,
  así conocer la dirección física ya no basta para tocarlas. La
  validación de punteros de `escribir` exige el rango virtual
  sorteado del proceso que llama y W^X se reverifica releyendo
  las hojas ASLR. En la integración M-442 el sorteo se alimenta
  del servicio RNG del núcleo (virtio-rng/RDRAND/RDSEED cuando
  hay fuente fuerte) mezclado con RDTSC, RTC CMOS y ticks APIC,
  y la salida lo declara (`entropia rng del nucleo +
  rdtsc+rtc+ticks fuerte` o `debil sin fuente fuerte`); en QEMU
  las bases cambian entre procesos y entre corridas. Sigue sin
  ser un DRBG auditado.
  Límite honesto: solo código/datos/pila de la ronda (el
  programa suelto de `usuario` sigue en identidad, la pila
  comparte página con los datos y no hay ASLR del núcleo ni
  cargador de programas todavía); sigue sin Wi-Fi en el kernel
  propio y ChaseOS Debian sigue siendo el usable.
- Prueba automática integrada: `sh scripts/probar-qemu.sh` y
  `sh scripts/regresion-qemu.sh` (58/58 marcadores), registro en
  `evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`.
- **Ronda de seis procesos** (etapa 12u, M-442, marcador
  `CHASEOS_RUST_USER_SCHED6_OK`): la ronda pasa de tres a seis
  huecos. Seis programas de anillo 3 (C, D, E, F, G y H) que
  **nunca ceden**, cada uno con su mapa propio (CR3 cargado en
  cada cambio de contexto), su página física de código RX
  distinta expuesta en la misma dirección virtual de código,
  su página de datos/pila RW+NX (las ajenas supervisor en su
  mapa) y su pila de núcleo, alternan por el quantum del
  temporizador APIC con prioridades ponderadas y
  envejecimiento por espera intactos (las rondas 2/1/1 y
  4/1/1 de las etapas 12o/12q siguen verificando en la misma
  corrida). El orden registrado por la llamada escribir es
  `CDEFGHCDEFGHCDEFGH` (medido en QEMU en las dos corridas
  del comando `usuario`: 12 preempciones, 17 cambios de
  contexto y 13 impulsos de envejecimiento por corrida),
  con salidas 45/47/49/51/53/55 y cesiones 0/0/0/0/0/0,
  versión `0x000C0015`. Límite honesto:
  máximo seis huecos en la ronda, sin colas por nivel y mismo
  espacio virtual en identidad para el resto; en la integración
  M-442 cada hueco además vive en bases ASLR propias (ver ASLR)
  y el cargador CHX1 existe fuera de la ronda. Sigue sin Wi-Fi
  en el kernel
  propio y ChaseOS Debian sigue siendo el usable.
- Prueba automática integrada: `sh scripts/probar-qemu.sh` y
  `sh scripts/regresion-qemu.sh` (58/58 marcadores), registro en
  `evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`.
- **Cargador mínimo de programas desde disco FAT** (etapa 12u,
  M-442, comandos `cargador` y `cargar <archivo>`, marcador
  `CHASEOS_RUST_LOADER_OK`): un binario plano propio **CHX1**
  de la raíz FAT12/16 —cabecera de 32 bytes little-endian con
  magic `CHX1`, versión, tamaño de cabecera, entrada y tamaños
  de código y datos, y reservados en cero— se valida entero
  antes de tocar páginas: el archivo debe medir exactamente
  32 + código + datos, el código va en páginas RX de
  usuario (1 a 32768 bytes desde M-526), los datos en las
  páginas RW+NX siguientes dejando 512 bytes de pila
  (0 a 32256 bytes, máximo 16 páginas en total) y la entrada debe
  caer dentro del código. Si algo no cuadra se rechaza limpio
  con el motivo y no se ejecuta ni un byte; si cuadra, entra
  en anillo 3 por la entrada declarada como proceso con pid y
  solo conoce la ABI `int 0x80`. Etapa 12v (M-443):
  `cargar PROG.CHX <argumentos>` pasa hasta 128 bytes
  imprimibles que el programa recoge con la llamada 13
  (bufer y capacidad validados contra su rango, `-14` fuera,
  `-22` nulo o capacidad fuera de 1..=256, devuelve la
  longitud total para declarar truncamiento; los argumentos
  se limpian al salir y ningún programa hereda los de otro),
  versión `0x000C0016`, marcador
  `CHASEOS_RUST_LOADER_ARGS_OK`. En QEMU, `PROG.CHX` (1358
  bytes en clusters no contiguos 12 → 15, código 246, datos
  1080, entrada 16 con `ud2` en el 0 para cazar a quien ignore
  la entrada) escribió desde su segmento de datos, verificó
  versión y pid, recogió por la llamada 13 los argumentos
  `chase-init` exactos, comprobó y reescribió su magic de datos y
  salió 77; `MALO.CHX` (magic falso) y `GRANDE.CHX` (código de
  8192 bytes declarado) se rechazaron limpios sin ejecutar y
  el núcleo siguió vivo. Límite honesto: un programa cargado a
  la vez reutilizando el par de páginas de usuario (todavía no
  entra a la ronda del planificador), solo raíz 8.3 FAT12/16
  de solo lectura sobre virtio-blk, sin ELF, sin
  relocalización: el binario debe ser
  independiente de posición.
- Prueba automática: `sh scripts/probar-qemu.sh` teclea comandos
  reales por serial y exige respuestas reales. Registro en
  `evidencia/prueba-qemu-etapa12u-cargador-2026-12-24.log` y en
  la corrida integrada M-442 con 58/58 marcadores.
- **Consola GOP completa** (M-442 carril 13, marcador
  `CHASEOS_RUST_CONSOLE_OK`): la pantalla GOP ya no se borra
  entera al llenarse; desplaza el framebuffer una fila de texto
  (scroll real con memmove ancho), interpreta colores ANSI
  básicos SGR (frente 30–37/90–97, fondo 40–47/100–107,
  negrita y reinicio, además de CSI J/K/H/A/B/C/D/G), borra con
  retroceso y `ESC[K` verificado releyendo el píxel, y la
  terminal `chase>` guarda historial de 16 comandos navegable
  con flechas arriba/abajo (PS/2 extendido `0xE0` y ANSI
  `ESC[A`/`ESC[B` por serial), con edición de línea: flechas
  izquierda/derecha, Inicio/Fin, Suprimir, inserción en medio y
  Ctrl-A/E/K/U/L/C/P/N. El prompt va en cian y el comando
  `consola` autoprueba scroll, colores y borrado por contador y
  por píxel; el marcador solo sale cuando además el historial
  se recorrió con ambas flechas y el comando recuperado se
  ejecutó. La prueba lo teclea todo por el monitor de QEMU
  (PS/2 real) y exige los 6 colores ANSI visibles en la captura
  de pantalla GOP (`evidencia/consola-gop-m442-2026-12-24.png`).
  El texto vive en un buffer de celdas en RAM y el GOP se
  redibuja al mostrar el prompt o en reposo: dibujar cada
  línea en el framebuffer retrasaba reponer el buffer RX de
  virtio-net y se perdía la respuesta TCP (medido). De paso se
  corrigió el orden R/B de `fb_color`, que estaba invertido
  para el formato GOP. Límite honesto: fuente 3×5 propia sin
  acentos ni Unicode todavía, sin cursor parpadeante ni
  selección con ratón; el historial vive en RAM y no persiste.
- Prueba automática: `sh scripts/probar-qemu.sh` teclea comandos
  reales por serial y exige respuestas reales. Registro en
  `evidencia/prueba-qemu-etapa12t-2026-12-24.log` y la consola
  en `evidencia/prueba-qemu-consola-m442-2026-12-24.log` (la prueba
  inyecta teclas y ratón PS/2 reales por el monitor de QEMU:
  `sendkey a`, `sendkey backspace`, `sendkey shift`,
  `mouse_move`, `mouse_button`).

## Arquitectura híbrida

| Capa | Lenguaje | Trabajo |
|---|---|---|
| Kernel | Rust `no_std` | Hardware, memoria, interrupciones, drivers básicos, llamadas al sistema |
| Init y agente | Go | Chase: servicios, goroutines, API/modelo local, herramientas, memoria del usuario |
| Interfaz | Go/Rust, luego Kotlin en Android | Terminal hoy; gráfico liviano después |

Go no va en el kernel porque su runtime espera un sistema debajo;
ese sistema es este kernel. Rust no va en el agente porque Chase ya
es Go y sus goroutines gestionan modelos incluso sin capacidades
agénticas.

## Construir y probar

```sh
rustup target add x86_64-unknown-uefi
sh scripts/probar-qemu.sh   # compila, arranca OVMF/QEMU y verifica
```

La prueba pasa solo si al final se lee
`PRUEBA QEMU OK: nucleo hibrido etapa 12u M-442 (...)` y la
regresión `REGRESION QEMU OK: 58/58 marcadores`. La guía completa, con
requisitos, qué hace el script paso a paso y qué mirar si algo
falla, está en `docs/PROBAR-EN-QEMU.md`. Ejemplo de lectura: si
usted ve `CHASEOS_RUST_USER_CODE_OK`, en esa corrida cada proceso
ejecutó su propia página física de código en la misma dirección
virtual, que es lo que la etapa 12t tenía que demostrar.

En USB real: partición FAT32 con `EFI/BOOT/BOOTX64.EFI` y arranque
UEFI (desactivar arranque seguro si el equipo lo exige). Ojo con el
límite honesto: en hardware real todavía no hay Wi-Fi ni informes
USB HID en este kernel (NVMe/AHCI y e1000 están probados en QEMU,
de solo lectura y ARP/ICMP respectivamente), así que la prueba
seria hoy es QEMU.

## Límites honestos

Paginación identidad del núcleo con mapa propio por proceso
en la ronda y ASLR básico de código/datos/pila por proceso
(etapa 12u: bases virtuales sorteadas en región alta libre,
alias identidad supervisor, entropía del servicio RNG del
núcleo —virtio-rng/RDRAND/RDSEED si hay fuente fuerte— más
mezcla RDTSC+RTC+ticks; sin ASLR del núcleo ni del programa
suelto), disco
virtio-blk legacy en QEMU con FAT12/16 de lectura y una
escritura acotada con diario simple (M-442: `PRUEBA.TXT` fijo
de un clúster en la raíz; sin FAT general) más NVMe y
SATA/AHCI de solo lectura, red
virtio-net legacy con ARP, IPv4/ICMP, DHCP/UDP, cliente TCP
mínimo de una conexión y cliente DNS A/AAAA con caché TTL
acotada y cadena CNAME de hasta 4 saltos sin DNAME, con el
alias cacheado por su TTL efectivo (M-445/M-446), más Intel
e1000/e1000e mínimo con ARP e ICMP por
sondeo sin IRQ (sin DHCP/TCP sobre e1000, sin TLS ni Wi-Fi
todavía), cursor GOP por software sin aceleración gráfica,
audio solo AC'97 en QEMU con IRQ PCI por el PIC 8259A y
sondeo acotado de respaldo (sin IOAPIC/MSI ni HDA/USB audio
todavía), USB solo enumeración xHCI de un dispositivo en
el puerto raíz por comando (sin hubs, informes HID, bulk ni
estado persistente todavía), puerta syscall `int 0x80` con un primer
programa en anillo 3 con punteros validados contra su rango,
páginas W^X, identidad de proceso con pid y tabla,
consulta de estado por la llamada 7, espera con plazo por
la llamada 8, cesión de CPU por la llamada 9 y cola de
listos en ronda de hasta seis procesos con preempción por
quantum ponderado por prioridad efectiva con envejecimiento
por espera, ajustable por el propio proceso con la llamada
10, con ticks de CPU propios consultables por la llamada 11 y
mapa propio por proceso con CR3 al cambiar de contexto
(etapas 12l a 12u), pero sin colas por nivel todavía; SMP
(M-442) arranca los AP por MADT e INIT/SIPI y los deja
aparcados en `hlt` (hasta 8 núcleos xAPIC, sin x2APIC ni
planificación en los AP todavía), y cargador CHX1 de un
programa a la vez desde la raíz FAT (etapa 12u y M-526:
código hasta 32768 bytes, datos hasta 32256 bytes en
máximo 16 páginas, sin ELF, sin
relocalización, con argumentos acotados por la llamada 13
(etapa 12v) y todavía fuera de la
ronda del planificador): el
binario Go de Chase aún no corre
encima. ChaseOS Debian sigue siendo el producto
usable hoy; este kernel crece por etapas verificadas hasta
reemplazarlo con evidencia, no con ilusión.

Documentos: `docs/FILOSOFIA.md` (la filosofía canónica),
`docs/ARQUITECTURA.md` (cómo está armado, en español sencillo),
`docs/PROBAR-EN-QEMU.md` (guía paso a paso),
`docs/PLAN-ACELERACION-M442.md` (carriles y criterios de
aceptación), `docs/ROADMAP.md` (hoja de ruta honesta),
`docs/DISENO-HIBRIDO.md`, `docs/COSECHA-GITHUB.md` y
`docs/ANDROID-KOTLIN.md`.
- **Llamada 15 reloj para el init** (M-491, marcador
  `CHASEOS_RUST_INIT_CLOCK_OK`, versión de la ventanilla
  `0x000C0018`): la primera ventanilla que le faltaba al
  init reducido era reloj y fecha legibles para fechar
  registros sin `/proc` ni reloj de anfitrión. La llamada
  15 entrega por selector la fecha RTC en formato AAAAMMDD
  (0), la hora RTC en formato HHMMSS de 24 horas según el
  CMOS (1) y los segundos desde el arranque contados con
  los ticks APIC a 1000 Hz (2); otro selector devuelve
  `-22` y un RTC con valores fuera de rango devuelve `-5`
  sin inventar una fecha. La lectura del RTC ahora es una
  sola función consistente (`rtc_now`) compartida con el
  comando `reloj`: espera el fin de actualización, respeta
  BCD/binario y 12/24 horas, lee dos veces y solo acepta
  lecturas coincidentes para no entregar una fecha a medio
  cambiar de segundo. En QEMU: `syscall reloj fecha
  AAAAMMDD 20261225 hora HHMMSS 31735 segundos desde
  arranque 3 selector invalido devolvio -22`, y el
  programa de anillo 3 verificó fecha entre 20200101 y
  20991231, hora no mayor que 235959, arranque menor que
  un día y selector 99 en `-22` antes de salir 42 (la
  fecha es UTC según el CMOS de QEMU; en Bogotá todavía
  era 2026-12-24 en la noche). `chase-init-go` documenta
  el contrato. Suite: 92 marcadores derivados, 91
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1000 ticks/s, EFI 616960 bytes.
  Límites honestos: fecha y hora son dos lecturas y a
  medianoche pueden caer en días distintos, el RTC se lee
  pero no se ajusta, sin zona horaria todavía (UTC según
  CMOS), el binario Go todavía no corre encima (sin ELF
  ni relocalización), sin hubs, sin WiFi real todavía.
  Evidencia
  `evidencia/prueba-qemu-m491-init-clock-2026-12-24.log`.
- **Llamada 16 registro fechado para el init** (M-493,
  marcador `CHASEOS_RUST_INIT_LOG_OK`, versión de la
  ventanilla `0x000C0019`): el init ya podía leer RAM
  (llamada 14) y reloj (llamada 15); ahora puede dejar
  constancia fechada sin archivo escribible todavía. La
  llamada 16 anexa una línea imprimible de 1 a 128 bytes
  a un registro acotado de 4096 bytes en memoria del
  núcleo, con prefijo puesto por el núcleo (fecha y hora
  RTC, segundos desde el arranque y pid de quien llama)
  y devuelve los bytes anexados con prefijo y salto
  final. Texto no imprimible (incluido un salto de línea
  inyectado) o longitud fuera de rango devuelve `-22`,
  un búfer fuera del rango del proceso `-14`, y si la
  línea no cabe entera `-28` sin escribir nada a medias;
  el comando `registro` relee lo anexado. En QEMU:
  `syscall registro anexado bytes 62 lineas 1 longitud
  invalida devolvio -22 no imprimible devolvio -22`, el
  programa de anillo 3 anexó `init anillo 3 listo
  (llamada 16)` con su pid y rechazó el salto inyectado
  y el puntero al núcleo antes de salir 42, y `registro`
  mostró 3 líneas y 185 bytes (la de anillo 0 y las dos
  corridas de `usuario`). `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 93
  marcadores derivados, 92 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 1001 ticks/s,
  EFI 621568 bytes. Límites honestos: el registro vive
  solo en memoria (se pierde al apagar), sin rotación
  (lleno devuelve `-28`), sin persistencia en disco
  todavía, el binario Go todavía no corre encima (sin
  ELF ni relocalización), sin hubs, sin WiFi real
  todavía. Evidencia
  `evidencia/prueba-qemu-m493-init-log-2026-12-24.log`.
- **Llamada 17 leer registro para el init** (M-495,
  marcador `CHASEOS_RUST_INIT_LOG_READ_OK`, versión de la
  ventanilla `0x000C001A`): el init ya podía anexar su
  constancia fechada (llamada 16); ahora también puede
  releerla sin depender del comando de consola. La llamada
  17 copia la cola final más reciente del registro
  (capacidad de 1 a 256 bytes) al búfer del proceso y
  devuelve el total guardado: si devuelve más que la
  capacidad, el principio quedó truncado y eso queda
  declarado, igual que en argumentos. Capacidad fuera de
  rango o puntero nulo devuelve `-22` y un búfer fuera
  del rango del proceso `-14`, sin copiar un solo byte en
  los rechazos. En QEMU: `syscall leer registro total
  bytes 62 copiados 62 capacidad invalida devolvio -22`,
  el programa de anillo 3 releyó la cola de 256 (total en
  rango, primer byte `[`, último el salto de su propia
  línea) y rechazó capacidad 257 y puntero al núcleo
  antes de salir 42, y el núcleo exigió la cola corta de
  16 exacta con truncamiento declarado (`usuario leer
  registro total bytes 185 cola corta 16`). `chase-init-go`
  documenta el contrato (`go vet` y `go test` verdes).
  Suite: 94 marcadores derivados, 93 exigibles en QEMU y
  1 exento ath9k de hardware real, segunda medición 1000
  ticks/s, EFI 622080 bytes. Límites honestos: solo la
  cola final acotada (sin paginar el registro completo),
  el registro sigue solo en memoria sin rotación ni
  persistencia en disco, el binario Go todavía no corre
  encima (sin ELF ni relocalización), sin hubs, sin WiFi
  real todavía. Evidencia
  `evidencia/prueba-qemu-m495-init-log-read-2026-12-24.log`.
- **Rotación del registro fechado del init** (M-498,
  marcador `CHASEOS_RUST_INIT_LOG_ROTATE_OK`, versión de la
  ventanilla `0x000C001B`): cuando una línea nueva no cabe
  entera en el registro acotado de 4096 bytes, el núcleo ya
  no devuelve `-28` perdiendo lo nuevo; descarta las líneas
  completas más viejas hasta que quepa, nunca una línea
  cortada a medias, y cuenta cada descartada para que la
  pérdida quede declarada. El comando `registro` muestra
  cuántas rotaron fuera. En QEMU se anexaron 80 líneas
  numeradas largas por la llamada 16 sin ningún rechazo:
  `usuario rotacion registro lineas guardadas 31 bytes 3999
  rotadas fuera 51`, la última línea (079) quedó entera, la
  primera (000) ya no está, el registro empieza en `[` y
  termina en salto, y `registro` mostró `lineas 32 bytes
  4061 de 4096 rotadas fuera 51`. `chase-init-go` documenta
  el contrato (`go vet` y `go test` verdes). Suite: 95
  marcadores derivados, 94 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 961 ticks/s.
  Límites honestos: el registro sigue solo en memoria (se
  pierde al apagar, sin persistencia en disco todavía), el
  binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía.
  Evidencia
  `evidencia/prueba-qemu-m498-init-log-rotate-2026-12-24.log`.
- **Llamada 18 red para el init** (M-499, marcador
  `CHASEOS_RUST_INIT_NET_OK`, versión de la ventanilla
  `0x000C001C`): primera ventanilla de red del init, de solo
  lectura. El selector 0 dice si hay una tarjeta virtio-net
  legacy en PCI (1) o no (0), buscada sin inicializarla ni
  tocar sus registros; el 1 cuenta las entradas guardadas en
  la caché DNS del núcleo, el 2 sus desalojos y el 3 su
  capacidad (8); otro selector devuelve `-22`. Así el init
  sabe si puede pedir red antes de intentarlo, sin que el
  núcleo finja enlace ni IP: el DHCP de hoy vive dentro del
  comando `red` y todavía no deja estado persistente que
  entregar. En QEMU: `syscall red virtio-net presente 1
  cache dns entradas 5 desalojos 1 capacidad 8 selector
  invalido devolvio -22`, el programa de anillo 3 exigió lo
  mismo (presencia 0/1, entradas dentro de la capacidad,
  capacidad exacta 8, selector 99 en `-22`) antes de salir
  42, y el núcleo releyó los selectores con la misma
  coherencia (`usuario red virtio-net presente 1 cache dns
  entradas 5 desalojos 1 capacidad 8`). `chase-init-go`
  documenta el contrato (`go vet` y `go test` verdes).
  Suite: 96 marcadores derivados, 95 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 994
  ticks/s, EFI 624640 bytes. Límites honestos: solo
  presencia y contadores (sin resolución DNS ni conexión
  desde el init todavía, sin estado DHCP persistente), el
  binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía (chip
  por chip espera hardware; ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m499-init-net-2026-12-24.log`.
- **Estado DHCP persistente para el init** (M-500,
  marcador `CHASEOS_RUST_INIT_DHCP_OK`, versión de la
  ventanilla `0x000C001D`): el Ack DHCP confirmado dentro
  del comando `red` ya no se pierde al terminar el comando;
  el núcleo guarda el arriendo completo (IP, máscara,
  puerta, DNS, servidor y segundos de arriendo) con el tick
  APIC de adquisición, y la misma llamada 18 lo entrega al
  init de solo lectura: selector 4 = 1 si hay arriendo
  vigente o 0 si no, 5 a 9 = IP, máscara, puerta, DNS y
  servidor empaquetados `(a<<24)|(b<<16)|(c<<8)|d`, 10 =
  arriendo total en segundos y 11 = segundos restantes
  según los ticks desde la adquisición. Sin arriendo
  vigente los selectores 5 a 11 devuelven 0: nunca se
  inventa una IP ni se entrega un arriendo vencido como si
  viviera. En QEMU: `dhcp arriendo guardado para el init:
  ip 10.0.2.15 puerta 10.0.2.2 dns 10.0.2.3 arriendo s
  86400`, `syscall dhcp arriendo vigente 1 ip 10.0.2.15
  mascara 255.255.255.0 puerta 10.0.2.2 dns 10.0.2.3
  servidor 10.0.2.2 arriendo s 86400 restante s 86400`, el
  programa de anillo 3 exigió vigencia, IP no cero y
  restante positivo sin pasar del total antes de salir 42,
  y el núcleo releyó los selectores con la misma
  coherencia (`usuario dhcp arriendo vigente 1 ip
  10.0.2.15`). `chase-init-go` documenta el contrato
  (`go vet` y `go test` verdes). Suite: 97 marcadores
  derivados, 96 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 991 ticks/s, EFI 626688
  bytes. Límites honestos: todavía no hay renovación
  automática del arriendo (al vencer, el init debe pedir
  red de nuevo), sin resolución DNS ni conexión desde el
  init todavía, el binario Go todavía no corre encima (sin
  ELF ni relocalización), sin hubs, sin WiFi real todavía
  (chip por chip espera hardware; ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m500-init-dhcp-2026-12-24.log`.
- **Resolución DNS desde caché para el init** (M-501,
  marcador `CHASEOS_RUST_INIT_DNS_CACHE_OK`, versión de la
  ventanilla `0x000C001E`): la llamada 19 recibe el nombre
  de texto (1 a 62 bytes, sin punto final), lo valida
  entero (etiquetas de 1 a 63, sin guion al borde, solo
  letras, dígitos, guion y punto), normaliza mayúsculas y
  lo convierte a formato de cable antes de tocar la caché
  DNS del núcleo. Devuelve la IPv4 del registro A
  empaquetada `(a<<24)|(b<<16)|(c<<8)|d` si está cacheada y
  su TTL sigue vigente, o 0 si no está o ya venció: nunca
  una dirección inventada. Nombre inválido devuelve -22 y
  desde anillo 3 un búfer fuera de su rango -14, sin leer
  un byte. Todavía no consulta la red desde el init: eso
  exige iniciar la tarjeta desde usuario, límite declarado.
  En QEMU: `syscall dns cache alias.ejemplo.invalid ->
  93.184.215.14 noexiste.ejemplo.invalid -> 0.0.0.0 nombre
  invalido devolvio -22`, el programa de anillo 3 exigió la
  misma coherencia (alias cacheado o 0 honesto si vencía,
  desconocido 0, inválido -22, puntero al núcleo -14) antes
  de salir 42, y el núcleo releyó los mismos nombres
  (`usuario dns cache alias.ejemplo.invalid -> 93.184.215.14`).
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 98 marcadores derivados, 97
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1001 ticks/s, EFI 628224 bytes. Límites
  honestos: sin consulta DNS por la red desde el init
  todavía (solo caché), sin renovación automática del
  arriendo DHCP, sin conexión desde el init, el binario Go
  todavía no corre encima (sin ELF ni relocalización), sin
  hubs, sin WiFi real todavía (chip por chip espera
  hardware; ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m501-init-dns-cache-2026-12-25.log`.
- **Resolución DNS por la red para el init** (M-502,
  marcador `CHASEOS_RUST_INIT_DNS_NET_OK`, versión de la
  ventanilla `0x000C001F`): el comando `red`, cuando ARP
  verifica, ya no reinicia la tarjeta virtio-net ni
  devuelve sus colas a la arena: deja persistentes en el
  núcleo io, colas RX/TX, MAC propia y de la puerta e
  índices de anillo. La llamada 20 recibe el mismo nombre
  de texto que la 19; primero mira la caché y si no está
  consulta por UDP al servidor DNS del arriendo DHCP
  guardado (M-500), con la verificación entera, la cadena
  CNAME y el reintento acotado de siempre, guardando la
  respuesta en la caché con su TTL. Devuelve la IPv4 A
  empaquetada, o 0 honesto si no hay tarjeta persistente,
  no hay arriendo vigente o el servidor no responde:
  nunca una dirección inventada. Inválido -22 y búfer
  fuera de rango en anillo 3 -14. En QEMU:
  `syscall dns red init.ejemplo.invalid -> 93.184.215.17
  segunda -> 93.184.215.17` (la segunda desde caché) y el
  programa de anillo 3 resolvió `init3.ejemplo.invalid ->
  93.184.215.18` por la red antes de salir 42; el conteo
  del servidor DNS de prueba exigió exactamente una
  trama A-INIT y una A-INIT3, así que los aciertos de
  caché no salieron a la red. `chase-init-go` documenta
  el contrato (`go vet` y `go test` verdes). Suite: 99
  marcadores derivados, 98 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 999 ticks/s,
  EFI 630784 bytes. Límites honestos: la tarjeta se
  inicia en el comando `red`, todavía no desde el init;
  sin renovación automática del arriendo DHCP, sin
  conexión TCP desde el init todavía, el binario Go
  todavía no corre encima (sin ELF ni relocalización),
  sin hubs, sin WiFi real todavía (chip por chip espera
  hardware; ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m502-init-dns-red-2026-12-25.log`.
- **Conexión TCP para el init** (M-503, marcador
  `CHASEOS_RUST_INIT_TCP_OK`, versión de la ventanilla
  `0x000C0020`): la llamada 21 recibe la IPv4 destino
  empaquetada `(a<<24)|(b<<16)|(c<<8)|d` y el puerto
  destino (1..=65535) y, sobre la tarjeta virtio-net
  persistente (M-502) con el arriendo DHCP guardado
  vigente (M-500), abre una conexión TCP de verdad: SYN
  con puerto origen e ISN distintos por llamada, SYN-ACK
  verificado (ack = nuestro seq+1, checksums IPv4/TCP e
  IP/puerto del par exactos; el cliente TCP del comando
  `red` quedó generalizado a destino y puertos por
  argumento) y cierre ordenado FIN+ACK con el ACK del
  par también verificado. Devuelve 1 si conectó y cerró
  verificado, o 0 honesto si no hay tarjeta persistente,
  no hay arriendo vigente o el par no responde; IP cero
  o puerto fuera de rango devuelve -22 sin enviar una
  trama. En QEMU: `syscall tcp conectar 10.0.2.100:80
  devolvio 1` en anillo 0 y el programa de anillo 3
  conectó igual antes de salir 42. Medido: las conexiones
  vacías sin datos no se reenvían al servidor del
  anfitrión (el conteo local quedó en 1, solo el HTTP
  del comando `red`); quien responde es el par TCP de la
  red de usuario de QEMU y eso verifica el kernel.
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 100 marcadores derivados, 99
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 990 ticks/s, EFI 632832 bytes.
  Límites honestos: todavía no manda ni recibe datos de
  aplicación, la tarjeta se inicia en el comando `red`
  y no desde el init, sin renovación automática del
  arriendo DHCP, el binario Go todavía no corre encima
  (sin ELF ni relocalización), sin hubs, sin WiFi real
  todavía (chip por chip espera hardware; ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m503-init-tcp-2026-12-25.log`.
- **Intercambio TCP para el init** (M-505 cerrando M-504,
  marcador `CHASEOS_RUST_INIT_TCP_DATA_OK`, versión de la
  ventanilla `0x000C0021`): la llamada 22 recibe un búfer
  fijo de 536 bytes del proceso (cabecera de tres u64:
  destino IPv4 empaquetada | puerto << 32, longitud de la
  petición 1..=256 y capacidad de respuesta 1..=256; luego
  256 bytes de petición y 256 de respuesta). Sobre la
  tarjeta persistente y el arriendo vigente envía la
  petición tras el apretón verificado, copia la respuesta
  en orden de seq hasta la capacidad y cierra verificado;
  devuelve los bytes copiados, o 0 honesto sin tarjeta,
  sin arriendo, sin respuesta o sin cierre verificado.
  Destino o longitudes inválidos devuelven -22 y un búfer
  fuera del rango del proceso -14. Una petición acotada
  por llamada, sin retransmisión todavía. En QEMU:
  `syscall tcp datos 10.0.2.101:8080 recibidos 102 marca
  si` en anillo 0 y el programa de anillo 3 intercambió
  igual (repetición del núcleo en 8082, 102 bytes con la
  marca); el servidor local del anfitrión contó 4
  conexiones con datos por ruta (`/`, `/init0`, `/init3`,
  `/init3k`), porque con datos guestfwd sí reenvía (las
  vacías de la llamada 21 siguen sin reenviarse, M-503).
  Medido: la segunda corrida de `usuario` sale 99 por
  verificaciones de una sola vez (ya en la evidencia
  M-503) y no repite el intercambio, así que el conteo
  honesto es 4 y no 6. `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 101
  marcadores derivados, 100 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 996 ticks/s,
  EFI 638464 bytes. Límites honestos: petición y respuesta
  acotadas a 256 bytes por llamada sin retransmisión ni
  conexión persistente entre llamadas, la tarjeta se
  inicia en el comando `red` y no desde el init, sin
  renovación automática del arriendo DHCP, el binario Go
  todavía no corre encima (sin ELF ni relocalización),
  sin hubs, sin WiFi real todavía (chip por chip espera
  hardware; ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m505-init-tcp-datos-2026-12-25.log`.
- **Renovación del arriendo DHCP para el init** (M-506,
  marcador `CHASEOS_RUST_INIT_DHCP_RENEW_OK`, versión de la
  ventanilla `0x000C0022`): la llamada 23, sin argumentos
  (otro valor devuelve -22 sin enviar una trama), manda un
  Request broadcast pidiendo la IP guardada al servidor
  guardado sobre la tarjeta persistente, con xid distinto
  por llamada, y solo un Ack verificado (xid, MAC, cookie,
  checksums y opciones coherentes) actualiza
  ip/máscara/puerta/dns/servidor/arriendo y el tick de
  adquisición, devolviendo los segundos restantes. Un NAK
  verificado invalida el arriendo guardado y devuelve 0,
  igual que sin tarjeta persistente, sin arriendo guardado
  o sin respuesta: nunca se finge una renovación. Funciona
  también con el arriendo ya vencido mientras quede
  guardado, así el init recupera la red sin depender del
  comando `red`. En QEMU: `syscall dhcp renovar devolvio
  86400 restante s 86400` en anillo 0 y el programa de
  anillo 3 renovó igual antes de salir 42, con la
  repetición del núcleo devolviendo también 86400.
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 102 marcadores derivados, 101
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 989 ticks/s, EFI 640000 bytes. Límites
  honestos: sin temporizador automático (el init decide
  cuándo renovar mirando el selector 11 de la llamada 18),
  la tarjeta se inicia en el comando `red` y no desde el
  init, el binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía (chip
  por chip espera hardware; ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m506-init-dhcp-renovar-2026-12-25.log`.
- **Inicio de la tarjeta desde el init** (M-507, marcador
  `CHASEOS_RUST_INIT_NET_START_OK`, versión de la ventanilla
  `0x000C0023`): la llamada 24, sin argumentos (otro valor
  devuelve -22 sin tocar la tarjeta), busca la virtio-net
  legacy en PCI, la reinicia, negocia la MAC, monta las
  colas RX/TX, hace el DORA DHCP completo (Discover/Offer/
  Request/Ack verificados, xid distinto por llamada) y
  aprende la MAC de la puerta del arriendo con ARP
  verificado a esa puerta desde la IP arrendada, sin
  suponer la red de la prueba. La tarjeta y el arriendo
  quedan persistentes para las llamadas 18 a 23 y devuelve
  los segundos restantes: así el init levanta la red al
  arrancar sin depender del comando de consola `red`. Si ya
  estaba viva, la reinicia y reemplaza el estado (las colas
  anteriores quedan en la arena sin reutilizar, declarado).
  Sin tarjeta, sin MAC negociada o sin respuesta DHCP/ARP
  devuelve 0 honesto y la tarjeta no queda viva. En QEMU:
  `syscall red iniciar devolvio 86400 restante s 86400` en
  anillo 0 y el programa de anillo 3 inició la tarjeta antes
  de pedir DNS, TCP y renovación, que corrieron sobre la
  tarjeta que ella dejó, con la repetición del núcleo
  devolviendo también 86400. `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 103
  marcadores derivados, 102 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 978 ticks/s,
  EFI 643584 bytes. Límites honestos: solo virtio-net legacy
  (e1000 y WiFi chip por chip siguen esperando su turno y
  hardware), sin temporizador automático de renovación, el
  binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m507-init-red-iniciar-2026-12-25.log`.
- **Detención de la tarjeta desde el init** (M-508, marcador
  `CHASEOS_RUST_INIT_NET_STOP_OK`, versión de la ventanilla
  `0x000C0024`): la llamada 25, sin argumentos (otro valor
  devuelve -22 sin tocar la tarjeta), reinicia el dispositivo
  virtio-net (estado 0) y limpia todo el estado persistente
  —tarjeta, colas, MAC propia y de la puerta, índices y el
  arriendo DHCP guardado—, de modo que las llamadas 18 a 23
  vuelven a responder 0 honesto hasta un nuevo inicio con la
  llamada 24. Devuelve 1 si la tarjeta estaba viva y quedó
  detenida, o 0 si ya estaba detenida: nunca se finge una
  detención que no ocurrió. Es el cierre del ciclo de vida
  del controlador bajo demanda (iniciar/detener) que el init
  necesita para apagar o recargar la red sin reiniciar el
  sistema. En QEMU: `syscall red detener devolvio 1 segunda
  devolvio 0 arriendo tras detener 0 reinicio devolvio
  86400` en anillo 0, y el programa de anillo 3 detuvo,
  comprobó el estado limpio y reinició igual antes de salir
  42, con la repetición del núcleo en los mismos valores.
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 104 marcadores derivados, 103
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 990 ticks/s, EFI 645632 bytes. Límites
  honestos: no manda DHCP Release (el arriendo vence solo en
  el servidor), las colas quedan en la arena sin reutilizar
  en cada ciclo iniciar/detener, solo virtio-net legacy, sin
  temporizador automático de renovación, el binario Go
  todavía no corre encima (sin ELF ni relocalización), sin
  hubs, sin WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m508-init-red-detener-2026-12-25.log`.
- **Liberación del arriendo DHCP desde el init** (M-509,
  marcador `CHASEOS_RUST_INIT_DHCP_RELEASE_OK`, versión de la
  ventanilla `0x000C0025`): la llamada 26, sin argumentos
  (otro valor devuelve -22 sin enviar una trama ni tocar el
  arriendo), manda un DHCP Release (tipo 7) unicast al
  servidor guardado, desde la IP arrendada (ciaddr) y con la
  opción 54 de ese servidor, por la MAC de la puerta
  aprendida, con xid distinto por llamada y checksums
  IPv4/UDP propios. El Release no tiene respuesta en el
  protocolo: devuelve 1 solo si la trama salió de verdad
  (anillo TX usado) y entonces limpia el arriendo guardado
  sin detener la tarjeta, de modo que los selectores 4/5/11
  de la llamada 18 y renovar (23) vuelven a 0 honesto y un
  nuevo inicio (24) readquiere. Sin tarjeta, sin arriendo
  guardado o sin envío devuelve 0 honesto y el estado queda
  intacto. Así el init apaga la red avisando al servidor
  antes de detener la tarjeta con la llamada 25, en vez de
  dejar vencer el arriendo en silencio, cerrando el límite
  declarado de M-508. En QEMU: `syscall dhcp liberar devolvio
  1 segunda devolvio 0 arriendo tras liberar 0 reinicio
  devolvio 86400` en anillo 0, y el programa de anillo 3
  liberó, comprobó el estado limpio y readquirió igual antes
  de salir 42, con la repetición del núcleo en los mismos
  valores. `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 105 marcadores derivados, 104
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1004 ticks/s, EFI 647680 bytes. Límites
  honestos: que el servidor procese el Release no se puede
  verificar sin respuesta, las colas quedan en la arena sin
  reutilizar en cada ciclo iniciar/detener, solo virtio-net
  legacy, sin temporizador automático de renovación, el
  binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m509-init-dhcp-liberar-2026-12-25.log`.
- **Reloj de renovación DHCP para el init** (M-510,
  marcador `CHASEOS_RUST_INIT_DHCP_RENEW_DUE_OK`, versión de
  la ventanilla `0x000C0026`): la llamada 18 entrega con el
  selector 12 los segundos hasta que toque renovar, con el
  T1 clásico de DHCP (la mitad del arriendo desde la
  adquisición), y con el selector 13 si la renovación ya
  toca (1 pasado el T1, incluido un arriendo vencido pero
  guardado que la llamada 23 todavía renueva; 0 si no). Sin
  arriendo guardado ambos devuelven 0, y el selector 13
  distingue «toca ya» (12 en 0 y 13 en 1) de «no hay
  arriendo» (ambos en 0). Así el init duerme hasta el T1 en
  vez de sondear los segundos restantes del selector 11,
  paso previo al temporizador automático. En QEMU:
  `syscall dhcp renovacion toca en s 43200 debida 0 restante
  s 86400` en anillo 0, y el programa de anillo 3 comprobó
  los mismos selectores sobre el arriendo recién
  readquirido antes de salir 42, con la repetición del
  núcleo en los mismos valores. `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 106
  marcadores derivados, 105 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 997 ticks/s,
  EFI 648704 bytes. Límites honestos: todavía no hay
  temporizador automático en el núcleo que renueve solo al
  llegar el T1 (el init decide con la llamada 23), las
  colas quedan en la arena sin reutilizar en cada ciclo
  iniciar/detener, solo virtio-net legacy, el binario Go
  todavía no corre encima (sin ELF ni relocalización), sin
  hubs, sin WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m510-init-dhcp-renovacion-debida-2026-12-25.log`.
- **Temporizador automático de renovación DHCP para el
  init** (M-511, marcador
  `CHASEOS_RUST_INIT_DHCP_AUTO_RENEW_OK`, versión de la
  ventanilla `0x000C0027`): la llamada 27 arma un disparo
  único para cuando llegue el T1 (la mitad del arriendo):
  selector 1 arma y devuelve los segundos hasta el disparo
  (0 si ya toca, o sin tarjeta/arriendo sin armar nada),
  0 desarma (1 si estaba armado), 2 consulta si está
  armado y 3 cuenta los disparos que renovaron de verdad;
  selector desconocido o segundo argumento distinto de
  cero devuelve -22 sin cambiar nada. Al llegar el T1 el
  reposo de la terminal renueva solo con el mismo Request
  verificado de la llamada 23, cuenta el disparo y se
  desarma (el init lo rearma tras cada renovación, como
  una alarma de un solo disparo, y así nunca gira
  renovando en bucle); sin respuesta queda armado y
  reintenta como mucho cada 60 s, un NAK verificado lo
  desarma, y detener la tarjeta (25) o liberar el
  arriendo (26) también. En QEMU el disparo real se probó
  encogiendo el arriendo guardado a 2 s para simular la
  llegada del T1 sin esperar 12 horas:
  `dhcp renovacion automatica: arriendo renovado restante
  s 86400 disparos 1` y `syscall dhcp temporizador armado
  1 disparos 1 toca en s 43200 restante s 86400` en anillo
  0, y el programa de anillo 3 armó y consultó el
  temporizador antes de salir 42, con la repetición del
  núcleo en los mismos valores. La prueba destapó y se
  corrigió un defecto real: armar con menos de 60 s de
  arranque saturaba el último intento a cero y la puerta
  de reintento bloqueaba el primer disparo hasta el
  minuto de encendido; ahora la resta es envolvente.
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 107 marcadores derivados, 106
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1021 ticks/s, EFI 651264 bytes.
  Límites honestos: el disparo ocurre en el reposo de la
  terminal, no en una IRQ, así que un comando largo lo
  retrasa hasta volver al prompt; las colas quedan en la
  arena sin reutilizar en cada ciclo iniciar/detener,
  solo virtio-net legacy, el binario Go todavía no corre
  encima (sin ELF ni relocalización), sin hubs, sin WiFi
  real todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m511-init-dhcp-temporizador-2026-12-25.log`.
- **Persistencia del registro fechado en disco para el
  init** (M-512, marcador
  `CHASEOS_RUST_INIT_LOG_PERSIST_OK`, versión de la
  ventanilla `0x000C0028`): la llamada 28 sin argumentos
  escribe el registro fechado entero (hasta 4096 bytes)
  en `REGISTRO.TXT` de la raíz FAT12/16 acotada sobre
  virtio-blk y devuelve los bytes persistidos y
  verificados; argumento distinto de cero devuelve -22
  sin tocar el disco y sin disco, fuera del cerco o con
  el registro vacío devuelve 0 honesto. La escritura FAT
  acotada se generalizó de un archivo fijo de un cluster
  a nombre y contenido variables en cadena de hasta 8
  clusters, con el mismo diario copia-al-escribir (datos
  en clusters libres nuevos, cadena en todas las copias
  de la FAT, compromiso en el directorio, liberación de
  la cadena vieja validada sin ciclos y relectura final
  byte a byte siguiendo la cadena desde el directorio),
  así que antes del compromiso el `REGISTRO.TXT`
  anterior sigue intacto. En QEMU: anillo 0 persistió 62
  bytes dos veces, el programa de anillo 3 persistió
  desde su programa antes de salir 42 y la repetición
  del núcleo, con el registro rotado casi lleno,
  persistió 4030 bytes dos veces en cadena de 4
  clusters (`usuario registro persistido bytes 4030
  segunda 4030 argumento invalido devolvio -22`); el
  anfitrión verificó además sobre la imagen del disco
  `REGISTRO.TXT 4030 bytes en cadena [4, 14, 19, 20]`
  con ambas FAT coherentes y HOLA.TXT intacto, y la
  aserción vieja de «cluster 4 libre» se reemplazó por
  esta verificación porque el registro reusa ese
  cluster liberado. `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 108
  marcadores derivados, 107 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 1003
  ticks/s, EFI 654336 bytes. Límites honestos: solo
  raíz 8.3 FAT12/16 sobre virtio-blk (NVMe/AHCI siguen
  de solo lectura), sin diario en disco ni fsck, sin
  `VIRTIO_BLK_F_FLUSH` la durabilidad física tras un
  corte no se promete, el binario Go todavía no corre
  encima (sin ELF ni relocalización), sin hubs, sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m512-init-registro-persistido-2026-12-25.log`.
- **Recuperación del registro persistido para el init**
  (M-513, marcador `CHASEOS_RUST_INIT_LOG_RECOVER_OK`,
  versión de la ventanilla `0x000C0029`): la llamada 29
  recibe un búfer de 1 a 256 bytes y, empaquetado en el
  mismo argumento, el desplazamiento (0 a 4096) desde el
  que copiar; lee `REGISTRO.TXT` de la raíz FAT12/16
  acotada sobre virtio-blk siguiendo su cadena de
  clusters validada entera antes de entregar (en rango,
  sin repetidos ni ciclos, tamaño 1 a 4096 y fin de
  cadena tras el último cluster necesario), copia el
  pedazo pedido y devuelve el tamaño total del archivo,
  así que el init recupera la constancia del arranque
  anterior por pedazos acotados antes de anexar la suya.
  Capacidad o desplazamiento fuera de rango devuelve -22
  y un búfer fuera del rango del proceso -14, sin leer
  el disco; sin disco, sin archivo o con cadena inválida
  devuelve 0 honesto sin copiar un byte, porque media
  constancia engañaría más que ninguna. En QEMU: anillo
  0 recuperó los 62 bytes recién persistidos
  (`syscall registro recuperado total bytes 62 primero
  [ argumento invalido devolvio -22`), el programa de
  anillo 3 rechazó capacidad cero y puntero al núcleo y
  recuperó el primer pedazo antes de salir 42, y la
  repetición del núcleo recuperó el registro rotado de
  4030 bytes por pedazos (el primero, uno del medio en
  el desplazamiento 1024 y la cola final) byte a byte
  iguales al registro en memoria (`usuario registro
  recuperado total bytes 4030 pedazos verificados si
  argumento invalido devolvio -22`), con la cadena de 4
  clusters validada en cada lectura. La primera
  regresión falló porque el programa de anillo 3 usaba
  como búfer la pila ya liberada tras el intercambio TCP
  y el búfer cruzaba el fin de su rango; se reservaron
  256 bytes en la pila y la segunda regresión cerró en
  verde. `chase-init-go` documenta el contrato (`go vet`
  y `go test` verdes). Suite: 109 marcadores derivados,
  108 exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 988 ticks/s, EFI 657920 bytes.
  Límites honestos: solo raíz 8.3 FAT12/16 sobre
  virtio-blk (NVMe/AHCI siguen de solo lectura), sin
  fsck, el contenido se entrega tal cual e
  interpretarlo es del init, el binario Go todavía no
  corre encima (sin ELF ni relocalización), sin hubs,
  sin WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m513-init-registro-recuperado-2026-12-25.log`.
- **Importación del registro recuperado para el init**
  (M-517, marcador `CHASEOS_RUST_INIT_LOG_IMPORT_OK`,
  versión de la ventanilla `0x000C0030`): la llamada 30
  con `rsi` en 0 (otro valor o selector desconocido
  devuelve -22 sin leer el disco) importa con el
  selector 0, una sola vez por arranque, el
  `REGISTRO.TXT` recuperado en memoria: lee la raíz
  FAT12/16 acotada sobre virtio-blk con la misma lectura
  validada de la llamada 29, exige ASCII imprimible con
  saltos de línea y salto final (si no, 0 honesto sin
  cambiar el registro y sin marcar importado, para poder
  reintentar) y lo fusiona antes del registro actual,
  porque el arranque anterior va primero en la
  cronología, rotando líneas completas más viejas
  contadas si el conjunto pasa de 4096 bytes y
  recuenta las líneas; devuelve los bytes del registro
  anterior que quedaron en memoria tras la fusión y la
  rotación. Repetir devuelve 0 sin duplicar, sin disco,
  sin archivo o con cadena inválida devuelve 0 honesto
  sin cambiar nada, y el selector 1 consulta los bytes
  importados en este arranque. En QEMU: anillo 0
  importó los 62 bytes recién persistidos fusionándolos
  byte a byte antes del registro actual intacto
  (`syscall registro importado bytes 62 segunda 0
  consulta 62 argumento invalido devolvio -22`), el
  programa de anillo 3 rechazó selector inventado y
  `rsi` distinto de cero, importar de nuevo le devolvió
  0 sin duplicar y la consulta le devolvió 62 antes de
  salir 42, y la repetición del núcleo exigió lo mismo
  con el registro rotado de 4030 bytes intacto
  (`usuario registro importado bytes 62 segunda 0
  argumento invalido devolvio -22`); las expectativas
  de 62 y 4030 bytes de M-512/M-513 no cambiaron porque
  la rotación posterior expulsa la línea duplicada.
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 110 marcadores derivados,
  109 exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 994 ticks/s, EFI 659968 bytes.
  Límites honestos: solo raíz 8.3 FAT12/16 sobre
  virtio-blk (NVMe/AHCI siguen de solo lectura), sin
  fsck, el binario Go todavía no corre encima (sin ELF
  ni relocalización), sin hubs, sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m517-init-registro-importado-2026-12-25.log`.
- **Estadísticas del registro para el init** (M-518,
  marcador `CHASEOS_RUST_INIT_LOG_STATS_OK`, versión de
  la ventanilla `0x000C0031`): la llamada 31 con `rsi`
  en 0 (otro valor o selector desconocido devuelve -22
  sin cambiar nada) entrega de solo lectura el estado
  del registro fechado en memoria: selector 0 bytes
  guardados, 1 líneas guardadas, 2 líneas rotadas
  fuera desde el arranque (la pérdida contada de la
  rotación, incluida la de importar con la llamada
  30), 3 bytes importados en este arranque, 4
  capacidad total (4096) y 5 bytes libres. Así el init
  sabe cuánta constancia guarda, cuánta perdió por
  rotación y cuánto espacio queda antes de persistir
  con la llamada 28 o de anexar con la 16, sin depender
  del comando de consola `registro` ni de contar la
  cola de la llamada 17; no toca el disco, lo
  persistido se consulta con la llamada 29. En QEMU:
  anillo 0 leyó el estado real tras importar
  (`syscall registro estadisticas bytes 124 lineas 2
  rotadas 0 importados 62 capacidad 4096 libres 3972
  argumento invalido devolvio -22`), el programa de
  anillo 3 rechazó selector inventado y `rsi` distinto
  de cero y exigió capacidad 4096 con guardados más
  libres sumando la capacidad antes de salir 42, y la
  repetición del núcleo exigió cada selector contra el
  registro ya rotado y casi lleno (`usuario registro
  estadisticas bytes 4030 lineas 31 rotadas 52
  importados 62 capacidad 4096 libres 66 argumento
  invalido devolvio -22`). `chase-init-go` documenta el
  contrato (`go vet` y `go test` verdes). Suite: 111
  marcadores derivados, 110 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 1000
  ticks/s, EFI 661504 bytes. Límites honestos: solo
  memoria (el disco se consulta con la llamada 29), el
  binario Go todavía no corre encima (sin ELF ni
  relocalización), sin hubs, sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m518-init-registro-estadisticas-2026-12-25.log`.
- **Estado de persistencia del registro para el init**
  (M-519, marcador `CHASEOS_RUST_INIT_LOG_DIRTY_OK`,
  versión de la ventanilla `0x000C0032`): la llamada 32
  con `rsi` en 0 (otro valor o selector desconocido
  devuelve -22 sin cambiar nada) entrega de solo
  lectura si la memoria ya no es la última foto
  persistida: selector 0 bytes sin persistir (todo el
  registro si está sucio, 0 si limpio, porque persistir
  reescribe el archivo entero), 1 necesita persistir
  (0/1), 2 veces persistido con éxito en este arranque,
  3 bytes de la última persistencia exitosa y 4 bytes
  anexados desde ella. Anexar con la llamada 16
  ensucia; importar con la 30 ensucia si ya había
  registro actual que fusionar y no ensucia si estaba
  vacío, porque la memoria queda igual al archivo; solo
  persistir con éxito con la 28 limpia y reinicia el
  contador de anexados, y un fallo no cambia nada. Así
  el init guarda antes de cerrar solo si hace falta. En
  QEMU: anillo 0 leyó sucio tras importar
  (`syscall registro sin persistir bytes 124 necesita 1
  persistencias 2 ultima 62 anexados 0 limpio tras
  persistir 1 argumento invalido devolvio -22`), el
  programa de anillo 3 rechazó selector inventado y
  `rsi` distinto de cero y exigió limpio tras su
  persistencia antes de salir 42, y la repetición del
  núcleo exigió el estado exacto tras persistir el
  registro rotado (`usuario registro sin persistir
  bytes 0 necesita 0 persistencias 6 ultima 4030
  anexados 0 argumento invalido devolvio -22`).
  `chase-init-go` documenta el contrato (`go vet` y
  `go test` verdes). Suite: 112 marcadores derivados,
  111 exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 1002 ticks/s, EFI 663040
  bytes. Límites honestos: el estado vive en memoria
  del arranque (tras reiniciar, importar sobre vacío
  nace limpio contra el archivo), el binario Go
  todavía no corre encima (sin ELF ni relocalización),
  sin hubs, sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m519-init-registro-persistencia-2026-12-25.log`.

- **Cargador CHX multipágina** (M-526, marcador
  `CHASEOS_RUST_LOADER_MULTIPAGE_OK`, versión de la
  ventanilla `0x000C0033`): el techo de una página de
  código (4096 bytes) y 3584 bytes de datos murió. Ahora
  un CHX1 puede traer hasta 32768 bytes de código en
  páginas RX y hasta 32256 bytes de datos en páginas
  RW+NX, con un máximo de 16 páginas de usuario en total
  y 512 bytes de pila garantizados tras los datos; la
  base de datos es la primera página tras el código
  redondeado a página. La ventana completa de 16 hojas
  se verifica releyendo PTE: código USER RX, datos USER
  RW+NX, el resto de la ventana y la vecina inmediata de
  supervisor, para que ningún programa herede páginas de
  otro ni del planificador (que también cierra las hojas
  13 a 15 al preparar su ronda). En QEMU, `AMPLIO.CHX`
  (27032 bytes en clusters 100 a 126, código 6000 con la
  entrada en el desplazamiento 5000 —segunda página de
  código, con `ud2` antes—, datos 21000 con mensaje en
  datos+20000 y magic en datos+20064) escribió desde sus
  datos lejanos, verificó la versión nueva, escribió y
  releyó datos+20072 y salió 83 con 3 llamadas;
  `GRANDE.CHX` ahora declara 36864 bytes de código para
  seguir probando el rechazo limpio por sobredimensión.
  Suite: 113 marcadores derivados, 112 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda medición
  988 ticks/s, EFI 663552 bytes. Límites honestos: sin
  ELF ni relocalización todavía y un binario Go completo
  aún pasa de estos techos, sin hubs, sin WiFi real
  todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m526-cargador-multipagina-2026-12-25.log`.

- **Cargador ELF64 mínimo** (M-528, marcador
  `CHASEOS_RUST_LOADER_ELF_OK`, versión de la ventanilla
  `0x000C0034`): además del CHX1, el cargador acepta un
  ELF64 `ET_EXEC` x86-64 little-endian con exactamente un
  segmento `PT_LOAD` RX (flags 5) y uno RW (flags 6), sin
  W+X, con `filesz <= memsz` y el BSS (`memsz - filesz`) en
  cero, bajo los techos M-526 (código hasta 32768 bytes,
  datos hasta 32256, máximo 16 páginas de usuario con 512
  bytes de pila). La validación es estricta y previa a
  tocar páginas o registrar proceso: clase, datos, máquina,
  tipo, program headers acotados, alineación vaddr/offset,
  solapes en memoria y en archivo, y entrada dentro del
  segmento RX; cualquier campo malo se rechaza limpio con
  motivo exacto. Los segmentos se mapean en la ventana de
  usuario en orden RX y después RW, así que el programa se
  direcciona con `rip` (sin relocalizaciones todavía; las
  vaddr ELF validan entrada, solapes y alineación). En
  QEMU, `MALOELF.ELF` (segmento RW con flags W+X) se
  rechazó limpio y `PROGELF.ELF` (8320 bytes en clusters
  130 a 138, RX memsz 512, RW filesz 128 y memsz 256)
  escribió desde su segmento RW, verificó la versión
  nueva, el magic de datos y que el BSS nació en cero,
  escribió/releyó en el BSS y salió 84. Suite: 114
  marcadores derivados, 113 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 913 ticks/s,
  EFI 667136 bytes. Límites honestos: sin relocalizaciones
  ni enlazado dinámico, el binario Go completo todavía no
  corre encima (pasa de los techos), sin hubs, sin WiFi
  real todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m528-cargador-elf64-2026-12-25.log`.

- **Cargador ELF64 de herramienta real e init compilado**
  (M-533, marcador `CHASEOS_RUST_LOADER_ELF_TOOLCHAIN_OK`,
  versión de la ventanilla `0x000C0035`): el cargador ya
  acepta la forma que emite una herramienta real
  (`gcc -z separate-code`): hasta 8 `PT_LOAD` R/RX/RW sin
  W+X —ni por segmento ni por página mezclada— más
  segmentos no cargables de solo lectura (`PT_NOTE`,
  `PT_GNU_PROPERTY`, `PT_GNU_EH_FRAME`, `PT_GNU_RELRO` y
  `PT_GNU_STACK` sin X); `PT_DYNAMIC`/`PT_INTERP` se
  rechazan limpios porque no hay enlazado dinámico
  todavía. La imagen conserva la distribución relativa de
  sus segmentos en la ventana de usuario, con clase W^X
  por página (R/RX en páginas RX, RW en RW+NX, huecos en
  cero) y una página de pila RW+NX al final, bajo los
  techos M-526; el programa se direcciona con `rip`
  (`-fpie`), sin relocalizaciones todavía. La prueba ya no
  es solo el ELF artesanal de M-528: `init-elf/init.c` es
  un init reducido compilado en cada corrida con
  `cc -nostdlib -static -Os -fpie -fno-plt -no-pie
  -Wl,-z,separate-code` (13528 bytes, clusters 150 a 163,
  código+rodata 977, datos 168) que verifica BSS en cero,
  `.data`, mensaje en `.rodata`, versión nueva, argumentos
  `chase-init` y RAM usable, y salió 85 en anillo 3.
  Suite: 115 marcadores derivados, 114 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda medición
  990 ticks/s, EFI 668672 bytes. Límites honestos: sin
  relocalizaciones ni enlazado dinámico, el binario Go
  completo todavía no corre encima (pasa de los techos),
  sin hubs, sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m533-elf-herramienta-real-2026-12-25.log`.

- **Cargador ELF64 ET_DYN estático con relocalizaciones**
  (M-534, marcador `CHASEOS_RUST_LOADER_ELF_PIE_OK`, versión
  de la ventanilla `0x000C0036`): el cargador ya acepta un
  PIE estático (`gcc -static-pie`), es decir un ELF64
  `ET_DYN` con su `PT_DYNAMIC` dentro de un `PT_LOAD` RW,
  validado etiqueta por etiqueta: `DT_NEEDED` y `DT_JMPREL`
  se rechazan limpios porque eso ya sería enlazado
  dinámico de verdad, igual que `PT_INTERP`, cualquier
  etiqueta desconocida, un `DT_RELACOUNT` que no coincida
  o más de 64 relocalizaciones. Las únicas
  relocalizaciones aceptadas son `R_X86_64_RELATIVE` sin
  símbolo, con destino alineado a 8 dentro de un segmento
  RW, valor dentro de la imagen y sin destinos repetidos;
  se aplican con la dirección real de carga mientras las
  páginas aún son escribibles de supervisor, antes de
  fijar los permisos W^X definitivos. La prueba es
  `init-pie/pie.c`, el mismo ensayo del init compilado en
  cada corrida con `cc -nostdlib -static-pie -Os -fpie
  -fno-plt -Wl,-z,separate-code` (14192 bytes, clusters
  170 a 183, código+rodata 1410, datos 440, entrada en el
  desplazamiento 4106, 2 relocalizaciones): verifica en
  anillo 3 que su puntero a `.rodata` y su puntero a
  función guardados en datos quedaron relocalizados
  —comparados contra la dirección que da el
  direccionamiento con `rip`, así que sin relocalizar
  valdrían su vaddr del archivo y fallaría—, además de
  BSS en cero, `.data`, versión nueva, argumentos
  `chase-init` y RAM usable, y salió 86. Suite: 116
  marcadores derivados, 115 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 1001 ticks/s,
  EFI 671744 bytes. Límites honestos: sin enlazado
  dinámico ni símbolos (solo RELATIVE), el binario Go
  completo todavía no corre encima (pasa de los techos),
  sin hubs, sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m534-elf-pie-relocalizaciones-2026-12-25.log`.

- **Ventana de usuario de 32 páginas y techos doblados**
  (M-535, marcador `CHASEOS_RUST_LOADER_WIDE_OK`, versión de
  la ventanilla `0x000C0037`): la ventana de páginas de
  usuario pasa de 16 a 32 páginas (128 KiB, reserva de
  139264 bytes para alinear la base a 8192 en ejecución) y
  los techos del cargador CHX1/ELF64 se doblan: código
  hasta 65536 bytes, datos hasta 65024, imagen más pila
  hasta 32 páginas y búfer de lectura de 262144 bytes. El
  planificador cierra ahora las 32 hojas de la ventana a
  supervisor antes de su ronda, para que ningún proceso
  herede páginas USER de un programa amplio anterior. La
  prueba es `ANCHO.CHX` (80032 bytes, clusters 200 a 278):
  código y datos de 40000 bytes cada uno —imposibles con
  los techos viejos de 32768 y 32256—, entrada en el
  desplazamiento 39000, mensaje y magic pasados los 39000
  bytes de datos, escritura y relectura lejanas y salida
  87 en anillo 3; `GRANDE.CHX` ahora declara 73728 bytes
  de código y sigue rechazándose limpio por sobredimensión.
  Suite: 117 marcadores derivados, 116 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda medición
  1001 ticks/s, EFI 672768 bytes. Límites honestos: el
  binario Go completo medido el 2026-12-25 ocupa 1355928
  bytes y su imagen en memoria ronda 1,76 MiB, así que
  todavía no cabe; el siguiente salto es una ventana de
  MiB con mapas por proceso, no otro doblado a ciegas.
  Sin WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m535-ventana-32-paginas-2026-12-25.log`.

- **Ventana de usuario de 1 MiB y techos del cargador**
  (M-537, marcador `CHASEOS_RUST_LOADER_MIB_OK`, versión de
  la ventanilla `0x000C0038`): la ventana de páginas de
  usuario salta de 32 a 256 páginas (1 MiB). La base útil
  se alinea ahora a 2 MiB dentro de una reserva BSS de
  3145728 bytes, para que las 256 hojas caigan siempre en
  la primera mitad de la tabla partida de la página de
  2 MiB y la hoja vecina siga dentro de la tabla; solo se
  tocan las páginas del programa cargado. Los techos del
  cargador CHX1/ELF64 suben a código hasta 524288 bytes,
  datos hasta 523776, imagen más pila hasta 256 páginas y
  búfer de lectura de 2097152 bytes, y el planificador
  cierra las 256 hojas a supervisor antes de su ronda. La
  prueba es `MEGA.CHX` (600032 bytes, clusters 300 a 885):
  código y datos de 300000 bytes cada uno —imposibles con
  los techos de M-535—, entrada en el desplazamiento
  290000, mensaje y magic pasados los 290000 bytes de
  datos, escritura y relectura lejanas y salida 88 en
  anillo 3; `GRANDE.CHX` ahora declara 589824 bytes de
  código y sigue rechazándose limpio por sobredimensión.
  Suite: 118 marcadores derivados, 117 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda medición
  999 ticks/s, EFI 672768 bytes (la reserva es BSS y no
  engorda el archivo). Límites honestos: el binario Go
  completo medido ocupa 1355928 bytes y su imagen ronda
  1,76 MiB, así que todavía no cabe entero; falta un mapa
  por proceso con varias páginas grandes o compilar un
  init Go reducido contra esta ventana de 1 MiB. Sin WiFi
  real todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m537-ventana-mib-2026-12-25.log`.

- **Ventana de usuario de casi 2 MiB y techos del cargador**
  (M-538, marcador `CHASEOS_RUST_LOADER_2MIB_OK`, versión de
  la ventanilla `0x000C0039`): la ventana de páginas de
  usuario salta de 256 a 511 páginas (2093056 bytes), casi
  toda la tabla partida de la página de 2 MiB, dejando la
  hoja 511 como vecina de supervisor verificable; la
  reserva BSS crece a 4194304 bytes (hasta 2 MiB de holgura
  de alineación más casi 2 MiB útiles) y solo se tocan las
  páginas del programa cargado. Los techos del cargador
  CHX1/ELF64 suben a código hasta 1048576 bytes, datos
  hasta 1048064, imagen más pila hasta 511 páginas y búfer
  de lectura de 3145728 bytes, y el planificador cierra
  las 511 hojas a supervisor antes de su ronda. La prueba
  es `GIGA.CHX` (1400032 bytes, clusters 1000 a 2367):
  código y datos de 700000 bytes cada uno —imposibles con
  los techos de M-537—, entrada en el desplazamiento
  690000, mensaje y magic pasados los 690000 bytes de
  datos, escritura y relectura lejanas y salida 89 en
  anillo 3; `GRANDE.CHX` ahora declara 1179648 bytes de
  código y sigue rechazándose limpio por sobredimensión.
  Suite: 119 marcadores derivados, 118 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda medición
  1003 ticks/s, EFI 672768 bytes (la reserva es BSS y no
  engorda el archivo). Límites honestos: la imagen Go
  completa (~1,76 MiB medidos) ya tiene sitio entero en la
  ventana, pero todavía no corre encima: falta compilarla
  para este espacio de usuario y su ABI. Sin WiFi real
  todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m538-ventana-2mib-2026-12-25.log`.

- **Cargador con la forma del binario Go PIE** (M-547,
  marcador `CHASEOS_RUST_LOADER_GO_PIE_OK`, versión de la
  ventanilla `0x000C003A`): medido compilando
  `chase-init-go` con `go build -buildmode=pie` (1487169
  bytes): trae `PT_INTERP` y `PT_PHDR`, `DT_HASH`, ningún
  `DT_NEEDED` y 5140 relocalizaciones `R_X86_64_RELATIVE`,
  tres cosas que el cargador rechazaba (intérprete, etiqueta
  desconocida y tope de 64). Ahora `PT_INTERP` solo se
  acepta en `ET_DYN` y sigue exigiendo que no haya
  `DT_NEEDED` —sin dependencias no hay enlazado dinámico
  que hacer: el kernel aplica él mismo las RELATIVE con la
  dirección real de carga e ignora el intérprete, que no
  existe en ChaseOS—, `DT_HASH` y `PT_PHDR` se aceptan como
  metadatos de solo lectura y el tope sube a 8192
  relocalizaciones guardadas en una tabla BSS del kernel
  (128 KiB, no en la pila). La prueba es `init-gopie/gopie.c`
  compilado en cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: 205456 bytes, clusters 2400 a 2600,
  código+rodata 145263, datos 48280, 6000 punteros absolutos
  en datos que verifica uno a uno contra la dirección `rip`
  del mensaje en anillo 3, y salió 90. Suite: 120
  marcadores derivados, 119 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 997 ticks/s, EFI
  672768 bytes. Límites honestos: la forma ELF del binario
  Go ya carga y se relocaliza, pero el runtime Go todavía
  no corre encima porque pide llamadas Linux (`syscall`,
  `mmap`, `futex`, TLS, auxv) que el kernel aún no ofrece;
  sin WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m547-forma-go-pie-2026-12-25.log`.

- **Pila de entrada estilo Linux para ELF cargados** (M-548,
  marcador `CHASEOS_RUST_LOADER_AUXV_OK`, versión de la
  ventanilla `0x000C003B`): primera pieza de la capa mínima
  de llamadas Linux que el runtime Go espera al arrancar.
  Para todo ELF cargado (el CHX1 entra como siempre), el
  cargador construye en la página de pila del programa la
  forma que Linux entrega en `rsp`: `argc`, `argv[]` con
  NULL (nombre 8.3 y, si lo hay, el resto de argumentos tal
  cual; la llamada 13 sigue entregando lo mismo), `envp[]`
  con NULL y una variable declarada `CHASEOS=1`, y `auxv[]`
  terminado en `AT_NULL` con `AT_PHDR` (solo si los program
  headers quedaron mapeados en la imagen; en el ELF
  artesanal de M-528 se omite sin fingir), `AT_PHENT` 56,
  `AT_PHNUM`, `AT_PAGESZ` 4096, `AT_ENTRY` con la dirección
  real de entrada y `AT_RANDOM` con 16 bytes del servicio
  de entropía del kernel, con `rsp` alineado a 16. La
  prueba es `init-auxv/auxv.c` compilado en cada corrida
  con `cc -nostdlib -pie --hash-style=sysv`: 13888 bytes,
  clusters 2700 a 2713, entra por un `_start` desnudo que
  captura `rsp` tal cual y verifica en anillo 3 argc 2,
  argv `AUXV.ELF`/`chase-init`, envp y que el auxv describe
  su propia imagen (el `PT_PHDR` fija el sesgo de carga y un
  `PT_LOAD` RX contiene la entrada), y salió 91, con
  INITELF/INITPIE/GOPIE intactos saliendo 85/86/90 con la
  pila nueva. Suite: 121 marcadores derivados, 120
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 990 ticks/s, EFI 674816 bytes. Límites
  honestos: la pila de entrada ya es la de Linux, pero el
  runtime Go todavía no corre encima porque pide
  `syscall`/`mmap`/`futex`/TLS que el kernel aún no ofrece;
  sin WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m548-pila-linux-auxv-2026-12-25.log`.

- **Entrada `syscall` estilo Linux** (M-549, marcador
  `CHASEOS_RUST_LINUX_SYSCALL_OK`, versión de la ventanilla
  `0x000C003C`): segunda pieza de la capa mínima de llamadas
  Linux que el runtime Go espera, tras la pila de entrada de
  M-548. La instrucción `syscall` real entra por los MSR
  STAR (núcleo `0x08`/`0x10`, usuario base `0x30` para que
  `sysret` entregue SS `0x3B` y CS `0x43` de un par nuevo de
  la GDT, datos antes que código como exige `sysret`, sin
  mover el par `0x2B`/`0x33` de `iretq` e `int 0x80`), LSTAR
  al tronco del kernel y SFMASK apagando TF/IF/DF/IOPL/AC al
  entrar, con EFER.SCE encendido y cada MSR verificado por
  relectura; si la CPU no anuncia `syscall`, queda sin armar
  y declarado. Como la instrucción no cambia de pila, el
  tronco hace `swapgs` a una estructura por CPU
  (`IA32_KERNEL_GS_BASE`) que guarda el tope de la pila de
  kernel de entrada y el `rsp` de usuario, guarda y restaura
  todo lo que Linux preserva (rbx, rbp, r12-r15, rdi, rsi,
  rdx, r8, r9, r10 y rsp) y vuelve por `sysretq` con rcx y
  r11 tal como los dejó la instrucción. Servicios:
  `write` (1) a fd 1/2 en la consola serial+GOP existente
  con el búfer validado entero en el rango de usuario
  (fuera: -14 EFAULT sin leer un byte; fd malo: -9 EBADF;
  máximo 8192 bytes por llamada con escritura corta legal),
  `exit` (60) y `exit_group` (231) terminando el programa
  cargado igual que la llamada 4 de `int 0x80`, y cualquier
  número desconocido devolviendo -38 ENOSYS sin tumbar el
  programa; un `syscall` ejecutado en anillo 0 sin programa
  corriendo devuelve -38 y vuelve por `iretq`, nunca por
  `sysret`. La prueba es `init-syscall/syscall.c` compilado
  en cada corrida con `cc -nostdlib -pie --hash-style=sysv`:
  13936 bytes, clusters 2800 a 2813, código 1713, datos 224,
  entrada 4587; desde anillo 3 verifica el retorno exacto de
  `write(1)` con centinelas en los registros preservados,
  rsp intacto y DF puesto antes de la llamada, `write(2)`,
  -EBADF y -EFAULT exactos, -ENOSYS exacto en el número 9999
  y en `open` (2, aún sin implementar), y sale 92 por
  `exit_group` con 7 llamadas y cs puerta `0x0043`, con
  INITELF/INITPIE/GOPIE/AUXV intactos saliendo 85/86/90/91
  en la misma corrida. Suite: 122 marcadores derivados, 121
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 997 ticks/s, EFI 675840 bytes. Límites
  honestos: `mmap`, `futex` y TLS siguen pendientes y el
  runtime Go todavía no corre encima; un solo CPU de usuario
  (los AP no ejecutan programas); sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m549-syscall-2026-12-25.log`.

- **TLS estilo Linux vía `arch_prctl`** (M-552, marcador
  `CHASEOS_RUST_LINUX_TLS_OK`, versión de la ventanilla
  `0x000C003D`): tercera pieza de la capa mínima de llamadas
  Linux que el runtime Go espera, tras la pila de entrada de
  M-548 y la entrada `syscall` de M-549. El runtime Go guarda
  su bloque TLS por hilo en el segmento FS y lo instala con
  `arch_prctl(ARCH_SET_FS, ptr)` (llamada Linux 158); el
  kernel ahora la atiende: `ARCH_SET_FS` (`0x1002`) instala
  la base FS solo si es 0 o cae entera en el rango de
  usuario registrado (fuera: -22 EINVAL exacto sin mover la
  base, verificado releyendo el MSR `IA32_FS_BASE`), y
  `ARCH_GET_FS` (`0x1003`) escribe la base en el puntero
  validado (fuera: -14 EFAULT exacto). `ARCH_SET_GS`,
  `ARCH_GET_GS` y todo código desconocido devuelven -22:
  GS queda reservado al `swapgs` del tronco `syscall`,
  declarado. La base es por proceso (`PROC_FS_BASE`): el
  planificador la guarda y restaura en cada cambio (cesión,
  salida y preempción por tick pasan por el mismo camino) y
  al registrar o terminar un proceso vuelve a 0, para que
  ningún programa herede el bloque TLS de otro. La prueba es
  `init-tls/tls.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: 13960 bytes,
  clusters 2900 a 2913, código 1722, datos 288, entrada
  4656; desde anillo 3 verifica que la base nace en 0,
  instala su búfer, escribe y relee por `%fs:0` y `%fs:-8`
  contra el mismo búfer, confirma `ARCH_GET_FS`, -EINVAL
  exacto bajo y alto sin mover la base, -EFAULT con puntero
  malo, -EINVAL en código desconocido y `ARCH_SET_GS`,
  `write(1)` vivo, limpieza de la base a 0 y sale 93 por
  `exit_group` con 13 llamadas y cs puerta `0x0043`, con
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos saliendo
  92/91/85/86/90 en la misma corrida. Suite: 123 marcadores
  derivados, 122 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 987 ticks/s, EFI 676352
  bytes. Límites honestos: TLS del hilo principal; `mmap` y
  `futex` siguen pendientes y el runtime Go todavía no corre
  encima; un solo CPU de usuario; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m552-tls-2026-12-25.log`.

- **`mmap` anónimo estilo Linux** (M-555, marcador
  `CHASEOS_RUST_LINUX_MMAP_OK`, versión de la ventanilla
  `0x000C003E`): cuarta pieza de la capa mínima de llamadas
  Linux que el runtime Go espera, tras la pila de M-548, la
  entrada `syscall` de M-549 y el TLS de M-552. El tronco
  `syscall` se extendió a los seis argumentos de Linux
  (`rdi`/`rsi`/`rdx`/`r10`/`r8`/`r9`, los tres últimos por
  la pila Win64 del manejador) y el kernel atiende
  `mmap` (9), `mprotect` (10) y `munmap` (11) sobre una
  arena acotada: las páginas libres de la ventana de
  usuario de 511 que quedan tras la imagen y la pila del
  programa cargado, sin pisar ninguna de las dos, con
  estado por página (asignada y protección) y hoja real
  escrita y releída en cada cambio. `PROT_NONE` queda
  supervisor (anillo 3 no la toca), `PROT_READ` queda
  USER+NX sin escritura y `PROT_WRITE` USER+WRITABLE+NX
  (en x86 escribir implica leer, declarado); `PROT_EXEC`
  se rechaza -22 EINVAL porque la arena nunca ejecuta
  (W^X). Asignación first-fit contigua declarada, páginas
  siempre en cero al entregarlas también al reusar una
  liberada, y los búferes de `write` pueden vivir en la
  arena si cada página tocada está asignada y legible.
  Errores exactos: longitud 0, sin `MAP_ANONYMOUS`,
  dirección pista no nula o desplazamiento no cero dan
  -22; `fd` distinto de -1 da -9 EBADF (sin respaldo en
  archivo); pedir más que la arena da -12 ENOMEM;
  `mprotect` sobre rango liberado da -12 y `munmap` sobre
  liberado o desalineado da -22, más estrictos que Linux
  y declarado. Al preparar el siguiente programa o las
  páginas del planificador la arena se reinicia y sus
  hojas vuelven a supervisor: nadie hereda páginas
  ajenas. La prueba es `init-mmap/mmap.c` compilado en
  cada corrida con `cc -nostdlib -pie --hash-style=sysv`:
  13896 bytes, clusters 3000 a 3013, código 2345, datos
  224, entrada 5191; desde anillo 3 verifica mmap RW de
  2 páginas en cero con escritura y relectura y `write(1)`
  desde la arena, reserva `PROT_NONE` comprometida con
  `mprotect` a RW en cero, página `PROT_READ` en cero,
  los 7 casos malos con su -errno exacto, `munmap`
  parcial, reuso first-fit de la página liberada en cero
  pese a traer patrón, liberación total y sale 94 por
  `exit_group` con 23 llamadas y cs puerta `0x0043`, con
  TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 93/92/91/85/86/90 en la misma corrida. Suite:
  124 marcadores derivados, 123 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 994
  ticks/s, EFI 678400 bytes. Límites honestos: arena
  acotada a lo que sobre de la ventana de 511 páginas
  tras la imagen (la imagen Go completa dejaría poca
  arena: agrandarla es trabajo futuro declarado), sin
  `MAP_FIXED` ni respaldo en archivo, `futex` sigue
  pendiente y el runtime Go todavía no corre encima; un
  solo CPU de usuario; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m555-mmap-2026-12-25.log`.

- **`futex` mínimo estilo Linux** (M-557, marcador
  `CHASEOS_RUST_LINUX_FUTEX_OK`, versión de la ventanilla
  `0x000C003F`): quinta pieza de la capa mínima de llamadas
  Linux que el runtime Go espera, tras la pila de M-548, la
  entrada `syscall` de M-549, el TLS de M-552 y el `mmap`
  anónimo de M-555. El kernel atiende `futex` (202)
  `FUTEX_WAIT`/`FUTEX_WAKE` con `FUTEX_PRIVATE_FLAG`
  tolerado sobre palabras de 32 bits en la imagen cargada o
  en la arena `mmap`. Como todavía no hay hilos (`clone`) ni
  cola de esperantes —corre un solo programa a la vez—, la
  semántica honesta es la que Linux permite: `WAIT` con el
  valor distinto del esperado devuelve -11 EAGAIN sin
  dormir; con el valor igual y plazo cero devuelve -110
  ETIMEDOUT; con el valor igual y plazo vivo o ausente
  devuelve 0 de inmediato como despertar espurio legal,
  declarado, sin bloquear de verdad; y `WAKE` devuelve 0
  porque nadie espera todavía. Lo que sí se verifica sin
  fingir: dirección desalineada a 4 devuelve -22 EINVAL,
  fuera del rango de usuario -14 EFAULT, el plazo se valida
  entero (16 bytes en rango, `sec >= 0`, `0 <= nsec < 1e9`;
  fuera: -14/-22), una operación desconocida devuelve -38
  ENOSYS y cualquier bit fuera de comando/PRIVATE (incluido
  `CLOCK_REALTIME` en `WAIT`) devuelve -22, declarado; sin
  `WAIT_BITSET`/`WAKE_BITSET`/`REQUEUE` todavía. La prueba
  es `init-futex/futex.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: 14240 bytes,
  clusters 3100 a 3113, código 1868, datos 304, entrada
  4802; desde anillo 3 verifica EAGAIN, despertar espurio,
  ETIMEDOUT, plazo de 1 s sin esperarlo, los casos malos
  con su -errno exacto, WAKE 0 sin esperantes, la misma
  semántica sobre una palabra en la arena `mmap` y sale 95
  por `exit_group` con 23 llamadas y cs puerta `0x0043`,
  con MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 94/93/92/91/85/86/90 en la misma corrida. Suite:
  125 marcadores derivados, 124 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 980
  ticks/s. Límites honestos: `WAIT` nunca bloquea de verdad
  hasta que haya hilos que cambien el valor y llamen
  `WAKE` —un programa que espere un cambio que nadie puede
  hacer girará en despertares espurios en vez de dormir,
  correcto pero gasta CPU, declarado—, la arena `mmap`
  sigue acotada a lo que sobre de la ventana de 511 páginas
  tras la imagen, el runtime Go todavía no corre encima;
  un solo CPU de usuario; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m557-futex-2026-12-25.log`.

- **Llamadas chicas de arranque estilo Linux** (M-562,
  marcador `CHASEOS_RUST_LINUX_RELOJ_OK`, versión de la
  ventanilla `0x000C0040`): sexta pieza de la capa mínima
  de llamadas Linux que el runtime Go espera, tras la pila
  de M-548, la entrada `syscall` de M-549, el TLS de
  M-552, el `mmap` anónimo de M-555 y el `futex` de M-557.
  El kernel atiende `clock_gettime` (228)
  `CLOCK_REALTIME` desde el RTC CMOS convertido a
  segundos desde 1970 con `nsec` 0 (resolución de 1 s del
  RTC, declarado; si el RTC no verifica devuelve -5 EIO,
  nunca una fecha inventada) y `CLOCK_MONOTONIC`,
  `CLOCK_MONOTONIC_RAW` y `CLOCK_BOOTTIME` desde los
  ticks APIC a 1000 Hz con resolución de 1 ms declarada
  (`nsec` múltiplo de 1e6; sin temporizador devuelve -38
  en vez de una hora congelada); reloj desconocido -22
  EINVAL y destino fuera del rango -14 EFAULT sin
  escribir un byte. `nanosleep` (35) valida el plazo y el
  resto enteros antes de dormir (-14/-22 exactos),
  duerme de verdad con `sti`/`hlt` hasta el tick que
  cubre el plazo y deja el resto en cero, acotado a 60 s
  por llamada declarado y sin señales que lo interrumpan
  todavía. `sched_yield` (24) cuenta la cesión en la
  ficha del proceso, espera al siguiente tick y devuelve
  0; `getpid` (39) y `gettid` (186) devuelven el mismo
  pid porque todavía no hay hilos, declarado. La prueba
  es `init-reloj/reloj.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: 14328 bytes,
  clusters 3200 a 3213, código 2018, datos 352, entrada
  4932; desde anillo 3 verifica pid/tid, cesión,
  monotónico que no retrocede, tiempo real del RTC, los
  casos malos con su -errno exacto, un `nanosleep` de
  50 ms medido con el propio monotónico y sale 96 por
  `exit_group` con 19 llamadas y cs puerta `0x0043`, con
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 126 marcadores derivados, 125
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1004 ticks/s. Límites honestos:
  resoluciones de 1 ms y 1 s declaradas, sin
  `CLOCK_PROCESS_CPUTIME_ID` ni familia, `nanosleep`
  acotado a 60 s sin interrupción por señales, la arena
  `mmap` sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta `clone`/hilos
  de verdad; un solo CPU de usuario; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia `evidencia/prueba-qemu-m562-reloj-2026-12-25.log`.

- **getrandom estilo Linux** (M-567, marcador
  `CHASEOS_RUST_LINUX_ALEATORIO_OK`, versión de la
  ventanilla `0x000C0041`): séptima pieza de la capa mínima
  de llamadas Linux que el runtime Go espera, tras la pila
  de M-548, la entrada `syscall` de M-549, el TLS de M-552,
  el `mmap` anónimo de M-555, el `futex` de M-557 y las
  llamadas chicas de arranque de M-562. El kernel atiende
  `getrandom` (318) con el servicio de entropía que ya
  tenía (el mismo de la llamada 12 de int 0x80): cada
  entrega re-siembra mezclando virtio-rng si el dispositivo
  responde, RDSEED y RDRAND si la CPU los ofrece, y siempre
  la mezcla débil declarada de ticks APIC, TSC y RTC crudo.
  Longitud 0 devuelve 0 sin escribir; las banderas
  `GRND_NONBLOCK`, `GRND_RANDOM` y `GRND_INSECURE` se
  toleran declaradas porque el servicio no distingue pozos
  ni bloquea por entropía insuficiente, y cualquier otro
  bit devuelve -22 EINVAL sin escribir; el búfer que se va
  a escribir se valida entero y fuera del rango propio
  devuelve -14 EFAULT sin escribir un byte; el tope es de
  256 bytes por llamada, heredado del servicio, y pedir más
  devuelve 256 escritos de verdad como lectura parcial
  legal estilo Linux, declarada, nunca fingiendo el resto.
  La prueba es `init-aleatorio/aleatorio.c` compilado en
  cada corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `AZAR.ELF` de 14032 bytes, clusters 3300 a 3313, código
  1659, datos 800, entrada 4601; desde anillo 3 verifica 32
  bytes devueltos y no todo ceros, una segunda lectura de
  32 distinta de la primera, las banderas conocidas
  toleradas, pedir 512 devuelve el tope 256 sin tocar del
  byte 256 en adelante, longitud 0 devuelve 0, puntero
  fuera de rango -14, bandera desconocida -22 y sale 97
  por `exit_group` con 10 llamadas y cs puerta `0x0043`,
  con RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 96/95/94/93/92/91/85/86/90 en la
  misma corrida. Suite: 127 marcadores derivados, 126
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 1030 ticks/s. Límites honestos: la
  calidad es la de las fuentes reales presentes y en QEMU
  sin virtio-rng ni RDRAND/RDSEED queda solo la mezcla
  débil declarada, sin promesa de criptografía; tope de
  256 bytes por llamada y sin pozos separados ni bloqueo;
  la arena `mmap` sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; un solo CPU
  de usuario; sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m567-aleatorio-2026-12-25.log`.

- **Preparación de clone/hilos estilo Linux** (M-568,
  marcador `CHASEOS_RUST_LINUX_HILOS_OK`, versión de la
  ventanilla `0x000C0042`): octava pieza de la capa mínima
  de llamadas Linux que el runtime Go espera, tras la pila
  de M-548, la entrada `syscall` de M-549, el TLS de M-552,
  el `mmap` anónimo de M-555, el `futex` de M-557, las
  llamadas chicas de arranque de M-562 y el `getrandom` de
  M-567. Son las tres llamadas que glibc y el runtime Go
  hacen antes de crear hilos: `set_tid_address` (218)
  guarda el puntero `clear_child_tid` por proceso (0
  limpia; no nulo se valida entero, 4 bytes, o devuelve
  -14 EFAULT sin guardar) y devuelve el tid, que es el pid
  mientras no haya hilos, declarado; al salir por
  `exit`/`exit_group` o por el cierre equivalente, el
  núcleo escribe 0 en ese puntero si sigue válido, como
  hace Linux, antes de desmontar la ventana del que sale,
  y lo anuncia en el registro porque el programa que sale
  no puede verlo. `set_robust_list` (273) exige `len`
  exactamente 24, el tamaño de `robust_list_head` en Linux
  x86-64, o devuelve -22 EINVAL; `head` 0 limpia y `head`
  no nulo se valida entero (24 bytes) o devuelve -14
  EFAULT sin guardar; guarda cabeza y longitud por
  proceso. `get_robust_list` (274) acepta pid 0 o el
  propio y devuelve lo guardado exacto (0/0 si nunca se
  fijó lista, como espera glibc en la práctica); otro pid
  devuelve -3 ESRCH porque no hay otros hilos ni procesos
  de usuario visibles por esta vía, declarado; valida los
  dos punteros de salida enteros antes de escribir ninguno,
  así que uno malo da -14 sin tocar el bueno. La prueba es
  `init-hilos/hilos.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `HILOS.ELF` de
  14064 bytes, clusters 3400 a 3413, código 2136, datos
  272, entrada 5014; desde anillo 3 verifica tid igual al
  pid, lectura inicial 0/0, puntero malo -14 sin pisar el
  bueno, `len` mala -22 y cabeza fuera -14 sin guardar
  nada, cabeza buena con `len` 24 leída exacta con pid 0 y
  con el pid propio, pid ajeno -3, puntero de salida malo
  -14 con centinela intacto en los dos sentidos, limpieza
  con cabeza 0 re-leída 0/0, `write(1)` vivo y sale 98 por
  `exit_group` con 20 llamadas y cs puerta `0x0043`, con
  AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 97/96/95/94/93/92/91/85/86/90 en
  la misma corrida. Suite: 128 marcadores derivados, 127
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 987 ticks/s. Límites honestos: todavía
  no hay `clone` ni hilos de verdad, así que el futex wake
  de join no tiene esperantes que despertar y la lista
  robusta se guarda sin recorrerse ni desbloquear futex
  robustos al salir, porque no hay dueños que mueran,
  todo declarado y sin fingir; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de verdad y una
  arena mayor; un solo CPU de usuario; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m568-hilos-2026-12-25.log`.

- **Identidad del sistema estilo Linux** (M-570,
  marcador `CHASEOS_RUST_LINUX_IDENTIDAD_OK`, versión de
  la ventanilla `0x000C0043`): novena pieza de la capa
  mínima de llamadas Linux que el runtime Go espera, tras
  la pila de M-548, la entrada `syscall` de M-549, el TLS
  de M-552, el `mmap` anónimo de M-555, el `futex` de
  M-557, las llamadas chicas de arranque de M-562, el
  `getrandom` de M-567 y la preparación de hilos de
  M-568. Son las llamadas de identidad que glibc y el
  runtime Go hacen al arrancar: `uname` (63) devuelve la
  identidad honesta del kernel propio, `sysname` ChaseOS
  sin fingir Linux, `nodename` chaseos, `release` 12.61 y
  `version` derivadas de la versión ABI de la ventanilla,
  `machine` x86_64 y `domainname` (none) porque no hay
  dominio de red configurado; el búfer entero de 390
  bytes (6 campos de 65) se valida o devuelve -14 EFAULT
  sin escribir parcial. `sysinfo` (99) devuelve `uptime`
  real de los ticks APIC, `totalram` real de las páginas
  usables del mapa UEFI y `freeram` como esa memoria
  usable menos la arena del núcleo ya consumida, `procs`
  real contando los procesos corriendo o listos y
  `mem_unit` 1; carga promedio, memoria compartida,
  búferes, swap y memoria alta quedan en ceros declarados
  porque no se miden ni existen todavía, y un puntero
  malo da -14 sin tocar el centinela. `getuid` (102),
  `geteuid` (107), `getgid` (104) y `getegid` (108)
  devuelven 0 fijos declarados: todavía no hay sistema de
  usuarios ni permisos, un solo usuario dueño de la
  máquina, sin fingir una cuenta. `prctl` (157) atiende
  `PR_SET_NAME` (15) y `PR_GET_NAME` (16) con el nombre
  por proceso de 16 bytes con NUL, corte a 15 caracteres
  como el `comm` de Linux y nacimiento vacío; puntero
  malo da -14 sin cambiar el nombre y una opción
  desconocida da -22 EINVAL declarado. La prueba es
  `init-identidad/ident.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `IDENT.ELF` de
  14048 bytes, clusters 3500 a 3513, código 2598, datos
  776, entrada 5320; desde anillo 3 verifica los seis
  campos exactos de `uname` con relleno en cero, puntero
  malo -14 sin tocar lo bueno, `sysinfo` con cifras
  reales y ceros declarados con centinela intacto, uid y
  gid en 0, nombre `prctl` vacío al nacer, exacto tras
  fijarlo y cortado a 15 caracteres con nombre largo,
  punteros malos -14 sin cambiar el nombre, opción
  desconocida -22, `write(1)` vivo y sale 99 por
  `exit_group` con 19 llamadas y cs puerta `0x0043`, con
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite: 129 marcadores
  derivados, 128 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 1007 ticks/s. Límites
  honestos: todavía no hay usuarios ni permisos, ni
  dominio de red, ni carga promedio ni swap medidos; la
  arena `mmap` sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; un solo CPU
  de usuario; sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m570-identidad-2026-12-25.log`.

- **Afinidad de CPU estilo Linux** (M-571, marcador
  `CHASEOS_RUST_LINUX_AFINIDAD_OK`, versión de la
  ventanilla `0x000C0044`): décima pieza de la capa
  mínima de llamadas Linux que el runtime Go espera, tras
  la pila de M-548, la entrada `syscall` de M-549, el TLS
  de M-552, el `mmap` anónimo de M-555, el `futex` de
  M-557, las llamadas chicas de arranque de M-562, el
  `getrandom` de M-567, la preparación de hilos de M-568
  y la identidad del sistema de M-570. Es la consulta con
  la que el runtime Go decide cuántas CPU puede usar.
  Hay una sola CPU de usuario, la CPU 0; los AP arrancan
  pero todavía no ejecutan programas de usuario, así que
  no se finge SMP de usuario. `sched_getaffinity` (204)
  devuelve la máscara honesta inicial de solo el bit 0 y
  el tamaño de máscara escrito, 8 bytes (un `u64`), como
  Linux; acepta longitudes mayores escribiendo solo esos
  8 bytes sin tocar el resto del búfer, rechaza
  longitudes menores con -22 EINVAL, pid ajeno con -3
  ESRCH y puntero fuera del rango propio con -14 EFAULT
  sin escribir parcial. `sched_setaffinity` (203) guarda
  la máscara por proceso y acepta solo máscaras que
  incluyan la CPU 0; máscara vacía o sin CPU 0 da -22
  EINVAL sin cambiar nada, y pid ajeno, longitud corta y
  puntero malo también se rechazan sin efectos. Los bits
  extra pedidos se guardan y `sched_getaffinity` los
  relee exactos como preferencia registrada del proceso,
  declarado que no significan ejecución en los AP
  todavía. `getcpu` (309) escribe cpu 0, la única de
  usuario, y nodo 0 porque no hay NUMA, declarado;
  valida cada puntero entero antes de escribir ninguno
  (puntero malo -14 sin tocar el bueno, en ambos
  sentidos), tolera punteros nulos como Linux e ignora
  el tercer argumento `tcache` como Linux moderno. La
  prueba es `init-afinidad/afinidad.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `AFIN.ELF` de 14032 bytes, clusters 3600 a 3613, código
  2706, datos 256, entrada 5592; desde anillo 3 verifica
  la máscara inicial de una CPU con pid 0 y propio,
  longitud mayor sin tocar el resto, pid ajeno -3,
  longitud corta -22 y puntero malo -14 con centinela
  intacto, fijar bits extra declarados y releerlos
  exactos, rechazos sin cambiar la máscara guardada,
  vuelta a una CPU, `getcpu` con nulos, con uno solo, con
  puntero malo en cada sentido y con `tcache` ignorado,
  `write(1)` vivo y sale 100 por `exit_group` con 32
  llamadas y cs puerta `0x0043`, con IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 99/98/97/96/95/94/93/92/91/
  85/86/90 en la misma corrida. Suite: 130 marcadores
  derivados, 129 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 1003 ticks/s. Límites
  honestos: una sola CPU de usuario, los AP sin programas
  de usuario, sin NUMA; la arena `mmap` sigue acotada
  tras la imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m571-afinidad-2026-12-25.log`.

- **Límites de recursos estilo Linux** (M-572, marcador
  `CHASEOS_RUST_LINUX_LIMITES_OK`, versión de la
  ventanilla `0x000C0045`): undécima pieza de la capa
  mínima de llamadas Linux que el runtime Go espera, tras
  la pila de M-548, la entrada `syscall` de M-549, el TLS
  de M-552, el `mmap` anónimo de M-555, el `futex` de
  M-557, las llamadas chicas de arranque de M-562, el
  `getrandom` de M-567, la preparación de hilos de M-568,
  la identidad del sistema de M-570 y la afinidad de CPU
  de M-571. Es la consulta con la que glibc y el runtime
  Go miran pila y descriptores al arrancar:
  `getrlimit` (97), `setrlimit` (160) y `prlimit64`
  (302), con el `struct rlimit` de Linux x86-64 de dos
  `u64` (blando y duro, 16 bytes). Los valores de
  nacimiento dicen la verdad de hoy y no se finge
  capacidad que no existe: DATA, RSS y AS la ventana de
  usuario de 511 páginas (2093056 bytes); STACK la página
  de pila inicial (4096); NOFILE los tres descriptores de
  consola (0/1/2); NPROC los 8 huecos de proceso; cero en
  CORE, MEMLOCK, LOCKS, SIGPENDING, MSGQUEUE, NICE,
  RTPRIO y RTTIME porque esa capacidad no existe todavía;
  e infinito (`RLIM_INFINITY`) en CPU y FSIZE porque
  nadie los frena todavía. Se guardan por proceso y se
  releen exactos, pero todavía no se aplican como freno
  en `mmap`/`write`/`clone`, declarado: bajar STACK no
  encoge la pila ni subir NOFILE crea descriptores.
  Recurso mayor que 15 da -22 EINVAL, puntero fuera del
  rango propio da -14 EFAULT validando los 16 bytes
  enteros sin parciales y blando mayor que duro da -22
  sin cambiar nada, como Linux; como uid es 0 declarado,
  subir el duro se permite como a root y queda guardado.
  `prlimit64` acepta pid 0 o el propio, otro pid da -3
  ESRCH declarado, nuevo nulo solo consulta, viejo nulo
  solo fija, ambos nulos devuelven 0 y el viejo entregado
  es el de antes del cambio, como Linux. La prueba es
  `init-limites/limites.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `LIM.ELF` de
  14024 bytes, clusters 3700 a 3713, código
  3447, datos 256, entrada 6077; desde anillo 3
  verifica los 16 valores de nacimiento exactos, recurso
  malo y puntero malo con centinela intacto, fijar NOFILE
  y STACK y releerlos exactos, blando mayor que duro
  rechazado sin cambiar nada, `prlimit64` con pid 0 y
  propio entregando el viejo de antes, pid ajeno -3,
  recurso malo -22, punteros malos en cada sentido sin
  tocar el bueno ni fijar, nulos, infinito fijado y
  releído, vuelta a los valores honestos, `write(1)` vivo
  y sale 101 por `exit_group` con 50
  llamadas y cs puerta `0x0043`, con AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 100/99/98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite: 131 marcadores
  derivados, 130 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 992 ticks/s. Límites honestos: límites guardados sin
  aplicar como freno todavía; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m572-limites-2026-12-25.log`.


- **Señales estilo Linux** (M-573, marcador
  `CHASEOS_RUST_LINUX_SENALES_OK`, versión de la
  ventanilla `0x000C0046`): duodécima pieza de la capa
  mínima de llamadas Linux que el runtime Go espera, tras
  la pila de M-548, la entrada `syscall` de M-549, el TLS
  de M-552, el `mmap` anónimo de M-555, el `futex` de
  M-557, las llamadas chicas de arranque de M-562, el
  `getrandom` de M-567, la preparación de hilos de M-568,
  la identidad del sistema de M-570, la afinidad de CPU
  de M-571 y los límites de recursos de M-572. Es el
  registro con el que el runtime Go instala sus
  manejadores al arrancar: `rt_sigaction` (13),
  `rt_sigprocmask` (14) y `sigaltstack` (131), con el
  `struct sigaction` del núcleo x86-64 de cuatro `u64`
  (handler, flags, restorer y máscara, 32 bytes) y
  `sigsetsize` 8 exacto. Las disposiciones de las 64
  señales, la máscara de bloqueo y la pila alternativa se
  guardan por proceso y se releen exactas, pero todavía
  no hay entrega de señales: nadie envía SIGSEGV/SIGURG
  ni invoca el handler guardado, declarado, sin fingir.
  Señal fuera de 1..64 da -22 EINVAL; SIGKILL (9) y
  SIGSTOP (19) no se atrapan ni se ignoran (-22 al
  fijarlas, consultar sí devuelve SIG_DFL); handler
  distinto de SIG_DFL (0) y SIG_IGN (1) exige
  SA_RESTORER y restorer no nulo en x86-64 o -22, como
  Linux; puntero fuera del rango propio da -14 EFAULT
  validando el struct entero sin parciales y el viejo
  entregado es el de antes del cambio. La máscara nace
  vacía, bloquea/desbloquea/fija con how 0/1/2 (otro how
  con set no nulo -22, set nulo solo consulta con el how
  ignorado como Linux) y quita los bits de SIGKILL y
  SIGSTOP en silencio, como Linux. La pila alternativa
  nace deshabilitada (SS_DISABLE, sp 0, size 0); fijarla
  exige size >= 2048 (MINSIGSTKSZ) o -12 ENOMEM, pila
  entera dentro del rango propio o -14 declarado y
  banderas desconocidas -22. La prueba es
  `init-senales/senales.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `SEN.ELF` de
  14224 bytes, clusters 3800 a 3813, código 3802, datos
  8576, entrada 6632; desde anillo 3 verifica todo lo
  anterior con centinelas, rechazos sin cambiar lo
  guardado, vuelta a SIG_DFL/máscara vacía/pila
  deshabilitada, `write(1)` vivo y sale 102 por
  `exit_group` con 46 llamadas y cs puerta `0x0043`, con
  LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos saliendo
  101/100/99/98/97/96/95/94/93/92/91/85/86/90 en la
  misma corrida. Suite: 132 marcadores derivados, 131
  exigibles en QEMU y 1 exento ath9k de hardware real,
  segunda medición 999 ticks/s. Límites honestos:
  registro guardado sin entrega de señales todavía; la
  arena `mmap` sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m573-senales-2026-12-25.log`.


- **madvise estilo Linux** (M-574, marcador
  `CHASEOS_RUST_LINUX_MADVISE_OK`, versión de la
  ventanilla `0x000C0047`): decimotercera pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572 y las señales de
  M-573. Es la llamada con la que el runtime Go
  devuelve memoria del montón al sistema: `madvise`
  (28) con `MADV_DONTNEED` (4) y `MADV_FREE` (8).
  Orden de validación de Linux declarado: dirección
  no alineada a página da -22 EINVAL primero;
  longitud que desborda al redondear a página o el
  fin del rango da -22; longitud 0 devuelve 0 antes
  de mirar el consejo, como Linux; consejo
  desconocido da -22. La longitud se redondea hacia
  arriba a páginas enteras, como Linux. Los consejos
  de patrón `MADV_NORMAL` (0), `MADV_RANDOM` (1),
  `MADV_SEQUENTIAL` (2) y `MADV_WILLNEED` (3) se
  aceptan sin efecto declarado (no hay readahead que
  ajustar) y el contenido queda intacto.
  `MADV_DONTNEED` tiene efecto real: las páginas
  vuelven a cero sin desmapear, como Linux, y siguen
  escribibles si su protección lo permite.
  `MADV_FREE` se comporta como `DONTNEED` inmediato
  declarado: Linux permite que el contenido se
  pierda y aquí se pierde de una vez, sin fingir
  pereza que no existe. Solo sobre páginas asignadas
  de la arena `mmap` propia: rango fuera de la arena
  (código, datos o pila de la imagen incluidos), no
  asignado o cruzando a páginas no asignadas da -12
  ENOMEM como Linux ante un rango no mapeado,
  validando el rango entero antes de tocar un byte,
  sin efectos parciales y sin corromper la imagen,
  declarado. Otros consejos de Linux dan -22
  declarados, no implementados todavía. La prueba es
  `init-madvise/madvise.c` compilado en cada corrida
  con `cc -nostdlib -pie --hash-style=sysv`:
  `MADV.ELF` de 13968 bytes, clusters 3900 a 3913,
  código 2750, datos 224, entrada 5584; desde anillo
  3 verifica todo lo anterior escribiendo patrones y
  releyéndolos (patrón intacto tras consejos de
  patrón y tras cada error, ceros tras
  `DONTNEED`/`FREE` con la otra página intacta y la
  página escribible, redondeo de longitud parcial,
  `DONTNEED` sobre `PROT_NONE` y `FREE` sobre
  `PROT_READ`), `write(1)` vivo y sale 103 por
  `exit_group` con 33 llamadas y cs puerta `0x0043`,
  con SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
  MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 102/101/100/99/98/97/96/95/94/
  93/92/91/85/86/90 en la misma corrida. Suite: 133
  marcadores derivados, 132 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  991 ticks/s. Límites honestos: solo la arena
  `mmap` acepta `madvise` (la imagen se rechaza -12
  declarado), consejos de patrón sin efecto y otros
  consejos -22; la arena sigue acotada tras la
  imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m574-madvise-2026-12-25.log`.

- **descriptores de consola estilo Linux** (M-575,
  marcador `CHASEOS_RUST_LINUX_FD_OK`, versión de la
  ventanilla `0x000C0048`): decimocuarta pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573
  y `madvise` de M-574. Son las llamadas con las que
  glibc y el runtime Go manejan descriptores al
  arrancar: `close` (3), `dup` (32), `dup2` (33),
  `dup3` (292), `fcntl` (72) e `ioctl` (16), sobre
  una tabla de descriptores por proceso honesta de 16
  huecos (fd 0..15, y el `NOFILE` de M-572 pasa a
  decir esa tabla real: 16) sobre las tres
  descripciones de consola de nacimiento, fd 0 solo
  lectura (`O_RDONLY`), fd 1 y 2 solo escritura
  (`O_WRONLY`), sin `FD_CLOEXEC` ni `O_NONBLOCK`.
  Semántica de Linux declarada, sin fingir: `dup` y
  `F_DUPFD` asignan el menor fd libre (desde el
  mínimo pedido en `F_DUPFD`) y limpian
  `FD_CLOEXEC`; `dup3` y `F_DUPFD_CLOEXEC` lo ponen
  si se pide `O_CLOEXEC`; `dup2`/`dup3` sobre un fd
  abierto lo reemplazan, `dup2` a sí mismo devuelve
  el fd si es válido y `dup3` con old==new da -22
  EINVAL, igual que banderas de `dup3` distintas de
  `O_CLOEXEC` (miradas antes que el origen, como
  Linux); fd inválido, cerrado o fuera de la tabla
  da -9 EBADF en todas, también como destino de
  `dup2`/`dup3`, y un origen malo no crea ni toca el
  destino; tabla llena da -24 EMFILE, pero `dup2`
  sobre un abierto sigue funcionando con la tabla
  llena. `fcntl` atiende `F_GETFD`/`F_SETFD`
  (`FD_CLOEXEC` por descriptor), `F_GETFL`/`F_SETFL`
  (modo de acceso honesto de la consola y
  `O_NONBLOCK` guardado en la descripción
  compartida: puesto por un duplicado se ve por el
  original, como Linux, declarado sin efecto sobre
  la consola, que nunca bloquea; el resto de
  banderas de `F_SETFL` se ignora sin fingirlas en
  `F_GETFL`), `F_DUPFD` y `F_DUPFD_CLOEXEC`; comando
  desconocido da -22 y fd malo -9 primero. `ioctl`
  sobre la consola da -25 ENOTTY honesto para
  `TCGETS`, `TIOCGWINSZ` y cualquier petición:
  todavía no es un tty con termios, declarado, sin
  tocar el búfer. `write` respeta la tabla: un
  duplicado de stdout/stderr escribe, un fd cerrado
  o un duplicado de stdin da -9 EBADF como Linux, y
  al cerrarse el último descriptor de una
  descripción su `O_NONBLOCK` vuelve a 0. La prueba
  es `init-fd/fd.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `FD.ELF` de
  13944 bytes, clusters 4000 a 4013, código 3921,
  datos 224, entrada 6679; desde anillo 3 verifica
  todo lo anterior (nacimiento sin banderas, errores
  exactos sin efectos, menor libre y reutilización
  tras `close`, reemplazo de descripción con
  `dup2`, `FD_CLOEXEC` por descriptor con `dup`
  limpiándolo, `O_NONBLOCK` compartido, centinela
  intacto tras `ioctl`, tabla llena -24, cerrar
  stdout y recuperarlo como duplicado de stderr y
  cerrar stdin para que el fd 0 escriba) y sale 104
  por `exit_group` con 103 llamadas y cs puerta
  `0x0043`, con MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 103/102/101/100/99/98/97/
  96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 134 marcadores derivados, 133 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 966 ticks/s. Límites honestos: solo hay
  consola detrás de los descriptores, sin archivos,
  tuberías ni sockets todavía, sin `read` de consola
  todavía (sigue -38 declarado), sin `exec` que haga
  valer `FD_CLOEXEC` todavía; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m575-fd-2026-12-25.log`.

- **tuberías en memoria estilo Linux** (M-576,
  marcador `CHASEOS_RUST_LINUX_TUBERIA_OK`, versión de
  la ventanilla `0x000C0049`): decimoquinta pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574 y los descriptores de M-575. Son
  `pipe` (22), `pipe2` (293), `read` (0) y `write` (1)
  sobre tuberías reales en memoria por proceso: 4 por
  proceso con búfer circular de 4096 bytes declarado,
  extremos de solo lectura y solo escritura en la
  tabla de descriptores de M-575, duplicables y
  cerrables como cualquier fd. Semántica de Linux
  declarada, sin fingir: `pipe2` acepta solo
  `O_CLOEXEC` y `O_NONBLOCK` (otra bandera -22 EINVAL
  sin crear nada), puntero malo -14 EFAULT sin crear
  nada y menos de dos huecos libres o sin tubería
  libre -24 EMFILE sin crear nada; los extremos salen
  como los menores fd libres y `O_NONBLOCK` nace
  puesto en ambos, compartido por descripción vía
  `fcntl` como en Linux. `write` copia de verdad al
  búfer y devuelve lo copiado, con parcial legal si
  no cabe todo; sin ningún extremo de lectura abierto
  da -32 EPIPE declarado, sin entrega de SIGPIPE
  todavía porque las señales se guardan sin entregarse
  (M-573); búfer lleno da -11 EAGAIN con `O_NONBLOCK`
  y también sin él si no copió nada, porque corre un
  solo programa y nadie drenaría el búfer: bloquear
  sería colgarlo. `read` devuelve los bytes en orden
  y los consume; vacía con escritores abiertos da -11
  EAGAIN declarado por la misma razón y vacía sin
  escritores da 0, el EOF de Linux; leer del extremo
  de escritura o escribir al de lectura da -9 EBADF y
  count 0 da 0 tras validar el fd. El EOF y el EPIPE
  salen de contar descriptores de cada extremo en la
  tabla, duplicados incluidos, y al cerrarse ambos
  extremos la tubería se libera y una nueva nace
  vacía. `ioctl` `FIONREAD` dice los bytes listos de
  verdad y `F_GETPIPE_SZ`/`F_SETPIPE_SZ` declaran la
  capacidad fija de 4096 sin fingir agrandarla. La
  prueba es `init-tuberia/tuberia.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `TUBO.ELF` de 14088 bytes, clusters 4100 a 4113,
  código 3819, datos 12576, entrada 6593; desde
  anillo 3 verifica todo lo anterior (errores de
  creación sin crear nada, extremos cruzados -9,
  `read` de consola -38 declarado, orden y consumo,
  `FIONREAD` y capacidad honesta, `O_CLOEXEC` y
  `O_NONBLOCK` de nacimiento con `dup` limpiando el
  primero y compartiendo el segundo, llenado completo
  de 4096 con -11 llena, parcial de 100 y envoltura
  circular verificada byte a byte, `dup` del escritor
  manteniendo vivo el EOF y EOF 0 al cerrar el último
  escritor, -32 EPIPE sin lectores, reutilización
  naciendo vacía y tabla llena -24 sin crear) y sale
  105 por `exit_group` con 81 llamadas y cs puerta
  `0x0043`, con FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 135 marcadores derivados, 134 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 993 ticks/s. Límites honestos: `read` de
  consola sigue -38 ENOSYS declarado sin entrada de
  consola todavía, sin archivos ni sockets detrás de
  los descriptores, sin SIGPIPE entregada, sin bloqueo
  real hasta que haya hilos o procesos que compartan
  la tubería, capacidad fija de 4096; la arena `mmap`
  sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m576-tuberia-2026-12-25.log`.

- **epoll estilo Linux** (M-578, marcador
  `CHASEOS_RUST_LINUX_EPOLL_OK`, versión de la
  ventanilla `0x000C004A`): decimosexta pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574, los descriptores de M-575 y las
  tuberías de M-576. Son `epoll_create1` (291),
  `epoll_ctl` (233), `epoll_wait` (232) y
  `epoll_pwait` (281), lo que usa el netpoller de Go:
  4 instancias por proceso como descripciones nuevas
  en la tabla de 16 fds, duplicables y cerrables como
  cualquier fd (un `dup` comparte la instancia y
  cerrar el último descriptor la libera con sus
  vigilancias), cada una con 8 vigilancias declaradas
  que guardan la descripción vigilada, los eventos
  pedidos y la `data` de 64 bits exacta. Semántica de
  Linux declarada, sin fingir: `epoll_create1` acepta
  solo `EPOLL_CLOEXEC` (otra bandera -22 EINVAL sin
  crear nada) y tabla llena o sin instancia libre da
  -24 EMFILE sin crear nada; `epoll_ctl` ADD/MOD/DEL
  reales con ADD duplicado -17 EEXIST, MOD/DEL
  inexistente -2 ENOENT, op mala -22, `epfd` que no es
  epoll o fd vigilado malo -9 EBADF, vigilar un fd
  epoll -40 ELOOP declarado sin epoll anidado
  todavía, puntero de evento malo -14 EFAULT sin
  efectos, DEL con puntero nulo aceptado como el
  Linux moderno, vigilancias llenas -28 ENOSPC
  declarado y bit de evento desconocido -22;
  `EPOLLET` y `EPOLLONESHOT` se aceptan y se guardan
  pero la entrega es siempre por nivel
  (level-triggered) declarado, sin fingir
  edge-triggered ni oneshot. `epoll_wait` devuelve
  los listos reales de tubería y consola (lectura con
  datos `EPOLLIN`, vacía sin escritores `EPOLLHUP`
  siempre reportado como Linux y `EPOLLRDHUP` si se
  pidió, escritura con espacio `EPOLLOUT`, sin
  lectores `EPOLLERR` siempre reportado, consola de
  salida `EPOLLOUT` y consola de entrada sin datos
  nunca lista) con la `data` exacta en el
  `epoll_event` empaquetado de x86_64 de 12 bytes;
  `maxevents <= 0` da -22, puntero malo con listos
  -14 sin escribir parcial, y sin listos devuelve 0
  con timeout 0, mayor o -1 porque no hay bloqueo
  real todavía, declarado igual que las tuberías de
  M-576. `epoll_pwait` valida la máscara
  (`sigsetsize` 8 exacto o -22, puntero malo -14) y
  la ignora declarado porque las señales se guardan
  sin entregarse todavía. Cerrar el último descriptor
  de una descripción vigilada quita su vigilancia de
  todas las instancias y un `dup` la mantiene.
  `read`/`write` sobre un fd epoll dan -9 EBADF,
  `ioctl` da -25 ENOTTY sin fingir bytes y `fcntl`
  `F_GETFL` dice `O_RDWR` como Linux. La prueba es
  `init-epoll/epoll.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `EPOLL.ELF`
  de 18176 bytes, clusters 4200 a 4217, código 5812,
  datos 384, entrada 8582; desde anillo 3 verifica
  todo lo anterior y sale 106 por `exit_group` con
  163 llamadas y cs puerta `0x0043`, con
  TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 105/104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 136 marcadores derivados, 135 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 994 ticks/s. Límites honestos: sin bloqueo
  real en `epoll_wait`, sin edge-triggered ni oneshot
  de verdad, sin epoll anidado, capacidad fija
  declarada de 4 instancias y 8 vigilancias por
  proceso, sin archivos ni sockets que vigilar
  todavía (consola y tuberías), `read` de consola
  sigue -38 declarado; la arena `mmap` sigue acotada
  tras la imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de verdad y
  una arena mayor; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m578-epoll-2026-12-25.log`.

- **eventfd estilo Linux** (M-581, marcador
  `CHASEOS_RUST_LINUX_EVENTFD_OK`, versión de la
  ventanilla `0x000C004B`): decimoséptima pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574, los descriptores de M-575, las
  tuberías de M-576 y el epoll de M-578. Es
  `eventfd2` (290), lo que usa el netpoller de Go
  para despertarse: 4 instancias por proceso como
  descripciones nuevas en la tabla de 16 fds tras las
  de epoll, duplicables y cerrables como cualquier fd
  (un `dup` comparte contador y semáforo y cerrar el
  último descriptor libera la instancia, y una nueva
  nace con su `initval`). Semántica de Linux
  declarada, sin fingir: `eventfd2` acepta solo
  `EFD_CLOEXEC`, `EFD_NONBLOCK` y `EFD_SEMAPHORE`
  (otra bandera -22 EINVAL sin crear nada) y tabla
  llena o sin instancia libre da -24 EMFILE sin crear
  nada. `read` con búfer menor de 8 bytes da -22,
  contador en 0 da -11 EAGAIN declarado sin bloqueo
  real todavía (igual que tuberías y epoll, corre un
  solo programa), en modo normal devuelve el contador
  de 64 bits y lo pone a 0, en modo `EFD_SEMAPHORE`
  devuelve 1 y decrementa en 1, y puntero malo da -14
  EFAULT sin consumir el contador. `write` con búfer
  menor de 8 da -22, el valor
  `0xFFFFFFFFFFFFFFFF` da -22 como Linux, si contador
  más valor pasaría de `UINT64_MAX-1` da -11 EAGAIN
  declarado sin sumar parcial, puntero malo -14 sin
  efectos y el éxito devuelve 8. Un fd eventfd se
  puede vigilar con epoll (no es fd epoll, no da
  ELOOP): `EPOLLIN` si el contador es mayor que 0 y
  `EPOLLOUT` si es menor que `UINT64_MAX-1`, con la
  `data` exacta, y cerrar el último descriptor quita
  la vigilancia como el resto. `fcntl` `F_GETFL` dice
  `O_RDWR` (más `O_NONBLOCK` si nació así o se fijó,
  compartido por descripción), `F_GETFD`/`F_SETFD`
  como el resto, `dup` limpia `FD_CLOEXEC`, `ioctl`
  da -25 ENOTTY honesto y `F_GETPIPE_SZ` -22; la
  instancia sigue funcionando tras los errores. La
  prueba es `init-eventfd/eventfd.c` compilado en
  cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `EVFD.ELF` de 18160 bytes,
  clusters 4300 a 4317, código 5523, datos 384,
  entrada 8377; desde anillo 3 verifica todo lo
  anterior (incluido vigilarlo con epoll viendo
  `EPOLLIN` solo con el contador mayor que 0, el
  semáforo decrementando de a 1, el desborde -11, la
  reutilización tras cerrar el último y el `dup`
  compartiendo el contador) y sale 107 por
  `exit_group` con 163 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 320 a 331, y con
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 106/105/104/103/102/101/
  100/99/98/97/96/95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 137 marcadores derivados, 136
  exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 997 ticks/s. Límites
  honestos: sin bloqueo real en `read`/`write` de
  eventfd (-11 declarado), capacidad fija declarada
  de 4 instancias por proceso, sin archivos ni
  sockets todavía; la arena `mmap` sigue acotada tras
  la imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m581-eventfd-2026-12-25.log`.

- **poll/ppoll estilo Linux** (M-583, marcador
  `CHASEOS_RUST_LINUX_POLL_OK`, versión de la
  ventanilla `0x000C004C`): decimoctava pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574, los descriptores de M-575, las
  tuberías de M-576, el epoll de M-578 y el eventfd
  de M-581. Son `poll` (7) y `ppoll` (271) sobre la
  tabla de 16 fds, reutilizando la readiness real de
  epoll: consola de entrada sin datos nunca lista
  (`read` sigue -38 declarado), consola de salida
  `POLLOUT`, tubería de lectura con datos `POLLIN`,
  vacía sin escritores `POLLHUP` siempre reportado
  como Linux y `POLLRDHUP` si se pidió, tubería de
  escritura con espacio `POLLOUT` y sin lectores
  `POLLERR` siempre reportado sin `POLLOUT`, eventfd
  `POLLIN` con contador mayor que 0 y `POLLOUT` fuera
  del tope, y un fd epoll `POLLIN` solo si alguna de
  sus vigilancias está lista. Semántica de Linux
  declarada, sin fingir: fd negativo se ignora con
  `revents` 0, fd inválido o cerrado da `POLLNVAL` y
  cuenta como listo, solo se reporta lo pedido más
  `POLLERR`/`POLLHUP`, `revents` se sobrescribe
  entero en cada entrada y el retorno cuenta las
  entradas listas con duplicados incluidos. `nfds` 0
  devuelve 0 con puntero nulo aceptado, más de 64
  entradas declaradas da -22 EINVAL y puntero malo
  con `nfds` mayor que 0 da -14 EFAULT sin escribir
  parcial. `ppoll` valida el plazo si viene (sec >= 0
  y 0 <= nsec < 1e9, fuera -22; puntero malo -14) y
  la máscara si viene (`sigsetsize` 8 exacto o -22,
  puntero malo -14) y la ignora declarado, porque las
  señales se guardan sin entregarse todavía. Sin
  listos devuelve 0 con cualquier timeout, también
  -1: no hay bloqueo real todavía, declarado igual
  que tuberías, epoll y eventfd. La prueba es
  `init-poll/poll.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `POLL.ELF`
  de 14048 bytes, clusters 4400 a 4413, código 3891,
  datos 384, entrada 6741; desde anillo 3 verifica
  todo lo anterior y sale 108 por `exit_group` con
  53 llamadas y cs puerta `0x0043`, con códigos de
  fallo distintos 332 a 343, y con
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/
  AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 107/106/105/104/
  103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 138 marcadores
  derivados, 137 exigibles en QEMU y 1 exento ath9k
  de hardware real, segunda medición 997 ticks/s.
  Límites honestos: sin bloqueo real en
  `poll`/`ppoll` (0 declarado sin listos), capacidad
  fija declarada de 64 entradas por llamada, sin
  archivos ni sockets todavía; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m583-poll-2026-12-25.log`.

- **select/pselect6 estilo Linux** (M-586, marcador
  `CHASEOS_RUST_LINUX_SELECT_OK`, versión de la
  ventanilla `0x000C004D`): decimonovena pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574, los descriptores de M-575, las
  tuberías de M-576, el epoll de M-578, el eventfd
  de M-581 y el poll/ppoll de M-583. Son `select` (23)
  y `pselect6` (270) sobre la tabla de 16 fds,
  reutilizando la readiness real de poll. Mapeo
  exacto declarado: lectura lista es tubería con
  datos o sin escritores (EOF, el HUP de poll),
  eventfd con contador mayor que 0 y fd epoll con
  alguna vigilancia lista, con la consola de entrada
  nunca lista (`read` sigue -38 declarado); escritura
  lista es consola de salida, tubería con espacio y
  eventfd fuera del tope; excepción lista es tubería
  de escritura sin lectores (el ERR de poll) y nada
  más todavía, y el EOF de lectura no es excepción.
  Cada `fd_set` es de 128 bytes (1024 bits), los
  conjuntos nulos se permiten y al volver cada
  conjunto no nulo queda sobrescrito entero solo con
  los fds listos de ese tipo, con los bits por encima
  de `nfds` ignorados y limpiados; el retorno es el
  total de bits listos en los tres conjuntos. `nfds`
  menor que 0 o mayor que 1024 (FD_SETSIZE) da -22
  EINVAL; `nfds` 0 con conjuntos nulos devuelve 0 y
  con conjuntos no nulos los ignora sin tocarlos, como
  Linux copia 0 bytes. Puntero malo de conjunto con
  `nfds` mayor que 0 da -14 EFAULT sin escribir
  parcial, porque todo se valida antes de tocar un
  byte (orden: nfds, punteros, rangos de plazo y
  máscara, y recién después EBADF). Un fd inválido o
  cerrado dentro de `nfds` y puesto en algún conjunto
  da -9 EBADF como Linux (a diferencia del POLLNVAL
  de poll), también sin escribir parcial. `select`
  valida el `timeval` si viene (sec >= 0 y 0 <= usec
  < 1e6 o -22; puntero malo -14) y no lo reescribe
  declarado; `pselect6` valida el `timespec` (nsec
  < 1e9) y la máscara como puntero a struct
  `{ sigset_t *ss; size_t ss_len; }` de x86_64:
  struct mala -14, `ss_len` 8 exacto o -22, `ss` no
  nulo malo -14 y máscara ignorada declarada, porque
  las señales se guardan sin entregarse todavía. Sin
  listos devuelve 0 con cualquier timeout: no hay
  bloqueo real todavía, declarado igual que tuberías,
  epoll, eventfd y poll. La prueba es
  `init-select/select.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `SELECT.ELF`
  de 14256 bytes, clusters 4500 a 4513, código 4909,
  datos 704, entrada 7639; desde anillo 3 verifica
  todo lo anterior y sale 109 por `exit_group` con
  63 llamadas y cs puerta `0x0043`, con códigos de
  fallo distintos 344 a 355, y con
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 108/107/
  106/105/104/103/102/101/100/99/98/97/96/95/94/93/
  92/91/85/86/90 en la misma corrida. Suite: 139
  marcadores derivados, 138 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  980 ticks/s. Límites honestos: sin bloqueo real en
  `select`/`pselect6` (0 declarado sin listos), sin
  archivos ni sockets todavía; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m586-select-2026-12-25.log`.

- **timerfd estilo Linux** (M-588, marcador
  `CHASEOS_RUST_LINUX_TIMERFD_OK`, versión de la
  ventanilla `0x000C004E`): vigésima pieza de la capa
  mínima de llamadas Linux que el runtime Go espera,
  tras la pila de M-548, la entrada `syscall` de
  M-549, el TLS de M-552, el `mmap` anónimo de M-555,
  el `futex` de M-557, las llamadas chicas de arranque
  de M-562, el `getrandom` de M-567, la preparación de
  hilos de M-568, la identidad del sistema de M-570,
  la afinidad de CPU de M-571, los límites de recursos
  de M-572, las señales de M-573, `madvise` de M-574,
  los descriptores de M-575, las tuberías de M-576, el
  epoll de M-578, el eventfd de M-581, el poll/ppoll
  de M-583 y el select/pselect6 de M-586. Son
  `timerfd_create` (283), `timerfd_settime` (286) y
  `timerfd_gettime` (287) sobre la tabla de 16 fds,
  con 4 instancias declaradas por proceso tras las de
  eventfd. Relojes declarados sin fingir:
  `CLOCK_MONOTONIC` de los ticks APIC con resolución
  de 1 ms (plazos en milisegundos redondeando hacia
  arriba el sub-milisegundo) y `CLOCK_REALTIME` del
  RTC con resolución de 1 s declarada, así que un plazo
  relativo real puede vencer hasta casi 1 s tarde y
  nunca antes de tiempo; otro reloj da -22 como Linux
  solo ofrece esos dos a timerfd, y si el RTC no
  verifica las operaciones que necesitan la hora dan
  -5 EIO sin efectos. Solo `TFD_CLOEXEC` y
  `TFD_NONBLOCK` al crear y solo `TFD_TIMER_ABSTIME`
  al armar; otra bandera -22 sin crear ni aplicar
  nada, tabla llena o sin instancia libre -24 EMFILE
  declarado. `settime` con `itimerspec` {intervalo,
  valor}: fd inválido -9, fd que no es timerfd -22
  como Linux, punteros malos -14 y rangos sec >= 0 con
  0 <= nsec < 1e9 o -22, todo validado antes de tocar
  nada sin efectos parciales; el ajuste anterior sale
  en el puntero viejo si viene (restante e intervalo),
  valor cero desarma también con ABSTIME, absoluto ya
  pasado vence de inmediato, intervalo no cero repite
  acumulando expiraciones y al rearmar o desarmar las
  pendientes se ponen a 0 como Linux. `gettime`
  devuelve restante e intervalo en milisegundos
  exactos de su reloj. `read` menor de 8 bytes -22,
  sin expiraciones -11 EAGAIN declarado sin bloqueo
  real todavía, con expiraciones 8 bytes con el conteo
  acumulado y puntero malo -14 sin consumir; las
  expiraciones se evalúan contra el reloj al leer, al
  vigilar y al consultar, no con interrupción propia
  todavía, declarado. Listo para leer en epoll, poll
  y select solo con expiraciones pendientes, nunca
  para escribir; `write` -22 sin operación de
  escritura, `fcntl` F_GETFL O_RDWR con O_NONBLOCK
  compartido por descripción, `ioctl` -25 ENOTTY
  honesto y F_GETPIPE_SZ -22. Un dup comparte la
  instancia, cerrar el último descriptor la libera
  quitando su vigilancia epoll y una reutilizada nace
  desarmada. La prueba es `init-timerfd/timer.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `TIMER.ELF`
  de 18224 bytes, clusters 4600 a 4617, código 5993,
  datos 416, entrada 8751; desde anillo 3 verifica
  todo lo anterior y sale 110 por `exit_group` con 151
  llamadas y cs puerta `0x0043`, con códigos de fallo
  distintos 356 a 367, y con SELECT/POLL/EVFD/EPOLL/
  TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 109/108/107/106/105/104/103/102/
  101/100/99/98/97/96/95/94/93/92/91/85/86/90 en la
  misma corrida. Suite: 140 marcadores derivados, 139
  exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 998 ticks/s. Límites
  honestos: sin bloqueo real en `read` (-11
  declarado), resolución de 1 ms en el monotónico y
  de 1 s en el real declaradas, capacidad fija de 4
  instancias, sin archivos ni sockets todavía; la
  arena `mmap` sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m588-timerfd-2026-12-25.log`.

- **readv/writev estilo Linux** (M-590, marcador
  `CHASEOS_RUST_LINUX_IOVEC_OK`, versión de la
  ventanilla `0x000C004F`): vigésima primera pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras la pila de M-548, la entrada `syscall`
  de M-549, el TLS de M-552, el `mmap` anónimo de
  M-555, el `futex` de M-557, las llamadas chicas de
  arranque de M-562, el `getrandom` de M-567, la
  preparación de hilos de M-568, la identidad del
  sistema de M-570, la afinidad de CPU de M-571, los
  límites de recursos de M-572, las señales de M-573,
  `madvise` de M-574, los descriptores de M-575, las
  tuberías de M-576, el epoll de M-578, el eventfd de
  M-581, el poll/ppoll de M-583, el select/pselect6
  de M-586 y el timerfd de M-588. Son `readv` (19) y
  `writev` (20) con vectores iovec {base, longitud}
  de 16 bytes sobre la tabla de 16 fds: consola,
  tuberías, eventfd, timerfd y fd epoll. IOV_MAX
  declarado de 64 vectores por llamada y no los 1024
  de Linux: iovcnt negativo o mayor de 64 da -22,
  arreglo malo -14, suma de longitudes con
  desbordamiento o mayor que SSIZE_MAX -22, todo
  validado antes de tocar nada y sin efectos
  parciales, con el fd malo mandando primero con -9.
  Solo se valida de cada segmento la parte que se
  transfiere: un segmento malo más allá de lo
  transferido no estorba y uno malo dentro da -14 sin
  consumir ni copiar nada; segmentos de longitud 0 se
  saltan también con base nula. Tubería: `readv`
  reparte en orden y devuelve lo leido, vacía sin
  escritores 0 EOF y con escritores -11 EAGAIN
  declarado sin bloqueo real todavía; `writev` junta
  en orden, parcial si no cabe, llena -11 sin copiar
  y sin lectores -32 EPIPE declarado sin SIGPIPE
  entregada todavía, también con total 0. eventfd y
  timerfd: total menor de 8 da -22 como `read`, sin
  valor -11 declarado y con valor los 8 bytes se
  reparten o se juntan entre segmentos consumiendo o
  sumando una sola vez, con desborde de eventfd -11
  sin sumar parcial y `writev` a timerfd -22 también
  con total 0. Consola: `writev` a stdout/stderr con
  el tope declarado de 8192 bytes por llamada que
  `write`, `readv` a stdin -38 ENOSYS declarado con
  total mayor que 0 y 0 con total 0, extremos
  cruzados y fd epoll -9 como `read`/`write`. La
  prueba es `init-iovec/iovec.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `VEC.ELF` de 18272 bytes, clusters 4700 a 4717,
  código 6941, datos 18112, entrada 9611; desde
  anillo 3 verifica todo lo anterior, el cruce del
  búfer circular, un dup compartiendo la descripción
  y 64 segmentos reales de 1 byte en ambas
  direcciones, y sale 111 por `exit_group` con 108
  llamadas y cs puerta `0x0043`, con códigos de fallo
  distintos 368 a 377, y con TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/
  86/90 en la misma corrida. Suite: 141 marcadores
  derivados, 140 exigibles en QEMU y 1 exento ath9k
  de hardware real, segunda medición 1002 ticks/s.
  Límites honestos: IOV_MAX declarado de 64, sin
  bloqueo real (-11 declarado), sin SIGPIPE
  entregada, sin archivos ni sockets todavía; la
  arena `mmap` sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m590-iovec-2026-12-25.log`.

- **memfd estilo Linux** (M-591, marcador
  `CHASEOS_RUST_LINUX_MEMFD_OK`, versión de la
  ventanilla `0x000C0050`): vigésima segunda pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras el iovec de M-590. Son
  `memfd_create` (319) con `lseek` (8) y `ftruncate`
  (77): el primer archivo buscable en memoria sobre
  la tabla de 16 fds, con posición compartida por los
  duplicados y sellos `F_ADD_SEALS`/`F_GET_SEALS` de
  verdad. Capacidad fija declarada de 4096 bytes y 4
  instancias por proceso (Linux crece sin ese tope):
  escribir más allá da -28 ENOSPC declarado y
  `ftruncate` mayor da -27 EFBIG declarado, sin
  fingir crecimiento. `MFD_CLOEXEC` y
  `MFD_ALLOW_SEALING` aceptados; `MFD_HUGETLB` y otro
  bit -22 declarado, nombre malo -14 sin crear nada,
  tabla llena o sin instancia libre -24. `read`/
  `write` y `readv`/`writev` desde la posición
  compartida, hueco en cero al escribir más allá del
  fin, EOF 0 y puntero malo -14 sin mover la
  posición. `lseek` SET/CUR/END con negativa o
  whence malo -22 sin moverla y -29 ESPIPE sobre
  consola y tubería; `ftruncate` acorta y alarga en
  cero sin mover la posición y sobre lo que no es
  memfd -22. Sellos: sin `MFD_ALLOW_SEALING`,
  `F_GET_SEALS` dice `F_SEAL_SEAL` y `F_ADD_SEALS`
  -1 EPERM como Linux; con él, WRITE/FUTURE_WRITE
  frenan la escritura y SHRINK/GROW el `ftruncate`
  en su dirección, todo con -1 y sin efectos.
  Readiness de archivo regular: EPOLLIN y EPOLLOUT
  siempre en epoll/poll/select; `FIONREAD` dice los
  bytes desde la posición al fin. La prueba es
  `init-memfd/memfd.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `MEMFD.ELF` de 14208 bytes, clusters 4800 a 4813,
  código 5314, datos 4864, entrada 8056; desde
  anillo 3 verifica todo lo anterior, el llenado
  entero de la capacidad con parcial al borde, las
  instancias declaradas y la tabla llena, y sale 112
  por `exit_group` con 141 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 378 a
  387, y con VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
  FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
  MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 111/110/109/108/107/106/105/104/
  103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/
  90 en la misma corrida. Suite: 142 marcadores
  derivados, 141 exigibles en QEMU y 1 exento ath9k
  de hardware real, segunda medición 1003 ticks/s.
  Límites honestos: capacidad e instancias fijas
  declaradas, sin `MFD_HUGETLB`, sin `mmap` del
  memfd todavía, sin archivos de disco ni sockets
  todavía; la arena `mmap` sigue acotada tras la
  imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m591-memfd-2026-12-25.log`.

- **metadatos estilo Linux** (M-592, marcador
  `CHASEOS_RUST_LINUX_STAT_OK`, versión de la
  ventanilla `0x000C0051`): vigésima tercera pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras el memfd de M-591. Son `fstat` (5),
  `newfstatat` (262) y `statx` (332): struct stat
  x86-64 de 144 bytes y struct statx de 256 bytes
  sobre consola, tubería, epoll, eventfd, timerfd y
  memfd, escritos enteros con el búfer validado o
  -14 EFAULT sin parcial. Consola carácter 020600 con
  rdev y dev 5:1 declarados e ino compartido entre
  0/1/2; tubería FIFO 010600 con ino compartido entre
  extremos y tamaño 0 aunque haya bytes, como Linux;
  epoll/eventfd/timerfd anónimos 000600 con dev 0:17
  declarado; memfd regular 0100777 con nlink 0,
  tamaño real y bloques de su página fija. Tiempos
  RTC con resolución declarada de 1 s: nacimiento por
  descripción y acceso/modificación/cambio del memfd
  actualizados al leer, escribir, truncar y sellar.
  `AT_EMPTY_PATH` describe el descriptor; `/` y
  `.`/`..` describen la raíz declarada como
  directorio 040755 con ino 1; cualquier otra ruta
  -2 ENOENT declarado porque todavía no hay namespace
  de archivos Linux montado, relativa a no directorio
  -20 ENOTDIR, dirfd malo -9, banderas y máscara
  malas -22 y ruta larga -36 ENAMETOOLONG declarado.
  La prueba es `init-stat/stat.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `STAT.ELF` de 18296 bytes, clusters 4900 a 4917,
  código 5591, datos 1520, entrada 8305; desde
  anillo 3 verifica todo lo anterior por offsets
  exactos y sale 113 por `exit_group` con 69 llamadas
  y cs puerta `0x0043`, con códigos de fallo
  distintos 388 a 397, y con MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 112/111/
  110/109/108/107/106/105/104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 143 marcadores derivados, 142 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 1000 ticks/s. Límites honestos: sin
  namespace de archivos ni `openat` todavía, uid/gid
  0 fijos sin usuarios, tiempos de 1 s y solo el
  memfd los mueve tras nacer; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m592-stat-2026-12-25.log`.

- **pread/pwrite estilo Linux** (M-593, marcador
  `CHASEOS_RUST_LINUX_PREAD_OK`, versión de la
  ventanilla `0x000C0052`): vigésima cuarta pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras los metadatos de M-592. Son
  `pread64` (17) y `pwrite64` (18) sobre el memfd de
  M-591: lectura y escritura en offset explícito sin
  mover la posición compartida de la descripción,
  verificado con `lseek` SEEK_CUR antes y después y
  con un dup que comparte la posición. Leer al o
  pasado el fin da 0 EOF, parcial legal al llegar al
  fin y, escribiendo, a la capacidad declarada de
  4096 con -28 ENOSPC declarado si no cabe nada;
  hueco en cero al escribir más allá del fin y
  longitud extendida. Orden de validación declarado:
  fd malo -9 EBADF manda primero; extremo cruzado y
  fd epoll -9 como `read`/`write` ya existentes;
  consola y tubería en su dirección, eventfd y
  timerfd -29 ESPIPE como Linux y como `lseek`;
  offset negativo -22 EINVAL sin efectos también con
  cuenta 0; cuenta 0 devuelve 0 sin mirar el
  puntero; sello `F_SEAL_WRITE` frena `pwrite64` con
  -1 EPERM sin copiar, tras la cuenta 0 y antes del
  puntero; puntero malo -14 EFAULT sin parcial ni
  efectos. Tiempos de acceso y modificación
  actualizados como `read`/`write` de M-592 cuando
  de verdad se transfiere. La prueba es
  `init-pread/pread.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `PREAD.ELF` de 14232 bytes, clusters 5000 a 5013,
  código 4984, datos 480, entrada 7642; desde
  anillo 3 verifica todo lo anterior y sale 114 por
  `exit_group` con 113 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 398 a
  407, y con STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 113/112/111/110/109/108/
  107/106/105/104/103/102/101/100/99/98/97/96/95/
  94/93/92/91/85/86/90 en la misma corrida.
  Suite: 144 marcadores derivados, 143 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 993 ticks/s. Límites honestos: sin
  `preadv`/`pwritev` todavía, solo el memfd es
  buscable porque todavía no hay namespace de
  archivos ni archivos de disco, capacidad fija
  declarada de 4096 bytes, sin `mmap` del memfd
  todavía; la arena `mmap` sigue acotada tras la
  imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m593-pread-2026-12-25.log`.

- **preadv/pwritev estilo Linux** (M-594, marcador
  `CHASEOS_RUST_LINUX_PREADV_OK`, versión de la
  ventanilla `0x000C0053`): vigésima quinta pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras pread/pwrite de M-593. Son `preadv`
  (295) y `pwritev` (296) sobre el memfd de M-591,
  combinando los vectores iovec de M-590 con el
  offset explícito de M-593: con offset mayor o
  igual que 0 leen y escriben en ese offset sin
  mover la posición compartida, verificado con
  `lseek` SEEK_CUR antes y después y con un dup que
  comparte la posición; cualquier offset negativo,
  incluido -1, da -22 EINVAL sin efectos también con
  iovcnt 0 o suma 0, como el Linux real verificado
  con syscall cruda 295/296: usar la posición actual
  es semántica de `preadv2`/`pwritev2` (327/328),
  todavía sin implementar. El arreglo iovec
  entero se valida antes de transferir como en
  M-590 (iovcnt negativo o mayor que el IOV_MAX
  declarado de 64 -22, arreglo malo -14, suma con
  desbordamiento o mayor que SSIZE_MAX -22) y solo
  se mira de cada segmento la parte que de verdad se
  transfiere: segmento malo dentro da -14 EFAULT sin
  parcial ni efectos en contenido, longitud,
  posición ni tiempos, y más allá de lo transferido
  no estorba; iovcnt 0 o suma 0 devuelve 0 sin mirar
  punteros de segmento. Leer al o pasado el fin da 0
  EOF, parcial legal al llegar al fin y,
  escribiendo, a la capacidad declarada de 4096 con
  -28 ENOSPC declarado si no cabe nada; hueco en
  cero al escribir más allá del fin y longitud
  extendida. Orden de validación declarado: fd malo
  -9 EBADF manda primero; extremo cruzado y fd epoll
  -9 como `read`/`write` ya existentes; consola y
  tubería en su dirección, eventfd y timerfd -29
  ESPIPE antes que el offset inválido, como
  `pread64`; sello `F_SEAL_WRITE` frena `pwritev`
  con -1 EPERM sin copiar, tras la cuenta 0 y antes
  del puntero. Tiempos de acceso y modificación
  actualizados como en M-592/M-593 solo cuando de
  verdad se transfiere; cuenta 0, EOF y errores no
  los mueven. La prueba es `init-preadv/preadv.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `PREADV.ELF` de 18400 bytes, clusters 5100 a 5117,
  código 6558, datos 1600, entrada 9216; desde
  anillo 3 verifica todo lo anterior y sale 115 por
  `exit_group` con 141 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 408 a
  417, y con PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/
  AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 114/113/112/111/
  110/109/108/107/106/105/104/103/102/101/100/99/
  98/97/96/95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 145 marcadores derivados, 144
  exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 995 ticks/s. Límites
  honestos: sin `preadv2`/`pwritev2` todavía (con
  ellos llegará usar la posición actual), solo
  el memfd es buscable porque todavía no hay
  namespace de archivos ni archivos de disco,
  capacidad fija declarada de 4096 bytes, IOV_MAX
  declarado de 64, sin `mmap` del memfd todavía; la
  arena `mmap` sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m594-preadv-2026-12-25.log`.

- **preadv2/pwritev2 estilo Linux** (M-595, marcador
  `CHASEOS_RUST_LINUX_PREADV2_OK`, versión de la
  ventanilla `0x000C0054`): vigésima sexta pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras preadv/pwritev de M-594. Son `preadv2`
  (327) y `pwritev2` (328) sobre el memfd de M-591,
  con las banderas RWF en el sexto argumento (en
  x86_64 el offset va entero en el cuarto y el quinto
  es la mitad alta que el Linux real ignora),
  semántica verificada con syscall cruda en el Linux
  real sobre memfd y tubería: offset -1 usa la
  posición actual y la avanza por lo transferido,
  también sobre no buscables como `readv`/`writev`
  (tubería y eventfd de verdad); offset mayor o igual
  que 0 no mueve la posición y sobre no buscable da
  -29 ESPIPE; offset menor que -1 da -22 EINVAL sin
  efectos también con iovcnt 0 y sobre tubería.
  Banderas: `RWF_HIPRI`/`DSYNC`/`SYNC`/`NOAPPEND` y el
  bit 0x100 aceptadas sin efecto sobre el memfd en
  memoria como en el Linux real, `RWF_APPEND`
  escribiendo al final sin importar el offset y
  moviendo la posición solo si el offset es -1,
  `APPEND|NOAPPEND` juntos -22 EINVAL,
  `RWF_NOWAIT`/`ATOMIC`/`DONTCACHE` y bits
  desconocidos -95 EOPNOTSUPP sobre el memfd, en el
  orden del Linux real verificado (bit desconocido
  primero, luego el conflicto, al final las no
  soportadas por el memfd); con iovcnt 0 o suma 0
  devuelve 0 sin mirar las banderas, como el Linux
  real, pero el offset menor que -1 sigue dando
  EINVAL antes. El resto hereda de M-590/M-593/M-594:
  iovec validado entero antes de transferir, segmento
  malo dentro -14 EFAULT sin parcial ni efectos ni
  avance de posición, EOF 0, parcial legal al fin y a
  la capacidad declarada de 4096 con -28 ENOSPC si no
  cabe nada, hueco en cero, sello `F_SEAL_WRITE`
  frenando con -1 EPERM tras la cuenta 0 y las
  banderas y antes del puntero, y tiempos de acceso y
  modificación actualizados solo con transferencia
  real. La prueba es `init-preadv2/preadv2.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `PREADV2.ELF` de 18376 bytes, clusters 5200 a 5217,
  código 6199, datos 1568, entrada 8885; desde anillo
  3 verifica todo lo anterior y sale 116 por
  `exit_group` con 138 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 418 a 427, y con
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 115/114/113/112/111/110/
  109/108/107/106/105/104/103/102/101/100/99/98/97/
  96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 146 marcadores derivados, 145 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 1001 ticks/s. Límites honestos: solo el
  memfd es buscable porque todavía no hay namespace
  de archivos ni archivos de disco, capacidad fija
  declarada de 4096 bytes, IOV_MAX declarado de 64,
  banderas ignoradas declarado en el camino no
  buscable salvo el conflicto `APPEND|NOAPPEND`, sin
  `mmap` del memfd todavía; la arena `mmap` sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m595-preadv2-2026-12-25.log`.

- **ftruncate estilo Linux** (M-596, marcador
  `CHASEOS_RUST_LINUX_FTRUNCATE_OK`, versión de la
  ventanilla `0x000C0055`): vigésima séptima pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras preadv2/pwritev2 de M-595. Es
  `ftruncate` (77) sobre el memfd de M-591, donde ya
  vivía desde M-591 sin verificación dedicada, ahora
  completado y verificado contra la semántica del
  Linux real medida con syscall cruda sobre memfd,
  tubería, eventfd, epoll, timerfd y consola: encoger
  descarta de verdad (al realargar lo descartado
  vuelve en cero, no el dato viejo), crecer rellena
  en cero, longitud 0 vacía y la posición no se mueve
  jamás, ni quedando más allá del nuevo fin, y
  escribir ahí deja hueco en cero. Longitud negativa
  da -22 EINVAL sin efectos y manda incluso sobre un
  fd malo y sobre los sellos, como el Linux real; fd
  malo con longitud válida da -9 EBADF; lo que no es
  archivo regular (consola, tubería en ambos
  extremos, epoll, eventfd, timerfd) da -22 EINVAL,
  no -29 ESPIPE. Sellos como el Linux real:
  `F_SEAL_WRITE` y `F_SEAL_FUTURE_WRITE` no frenan en
  ninguna dirección, `F_SEAL_GROW` frena crecer con
  -1 EPERM dejando encoger y el mismo tamaño,
  `F_SEAL_SHRINK` frena encoger dejando crecer y el
  mismo tamaño, y los sellos mandan antes que la
  capacidad. Tiempos como el Linux real: todo éxito
  actualiza modificación y cambio incluso al mismo
  tamaño sin tocar el acceso, y los errores no mueven
  ningún tiempo. La prueba es
  `init-ftruncate/ftruncate.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `FTRUNC.ELF` de 14272 bytes, clusters 5300 a
  5313, código 5272, datos 480,
  entrada 7878; desde anillo 3 verifica todo
  lo anterior y sale 117 por `exit_group` con
  132 llamadas y cs puerta `0x0043`, con
  códigos de fallo distintos 428 a 437, y con
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 116/115/
  114/113/112/111/110/109/108/107/106/105/104/103/
  102/101/100/99/98/97/96/95/94/93/92/91/85/86/90 en
  la misma corrida. Suite: 147 marcadores derivados,
  146 exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 994 ticks/s. Límites
  honestos: capacidad fija declarada de 4096 bytes,
  pedir más da -27 EFBIG sin cambiar nada (el Linux
  real crece disperso hasta longitudes enormes; aquí
  no se finge), solo el memfd es archivo regular
  porque todavía no hay namespace de archivos ni
  archivos de disco, sin `mmap` del memfd todavía; la
  arena `mmap` sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m596-ftruncate-2026-12-25.log`.

- **fallocate estilo Linux** (M-598, marcador
  `CHASEOS_RUST_LINUX_FALLOCATE_OK`, versión de la
  ventanilla `0x000C0056`): vigésima octava pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras ftruncate de M-596. Es `fallocate`
  (285) sobre el memfd de M-591, verificado contra
  la semántica del Linux real medida con syscall
  cruda sobre memfd, tubería, eventfd, epoll,
  timerfd y consola de caracteres. Solo tres modos
  tienen éxito sobre un memfd, como en el Linux
  real, cuyo shmem no ofrece los demás: modo 0
  asigna y crece el tamaño si el fin del rango pasa
  el fin del archivo, sin encoger jamás y con el
  hueco en cero; `FALLOC_FL_KEEP_SIZE` (0x01) asigna
  sin cambiar el tamaño;
  `FALLOC_FL_PUNCH_HOLE|KEEP_SIZE` (0x03) pone en
  cero el rango dentro del archivo sin cambiar el
  tamaño, también pasando el fin o naciendo más
  allá de él. La posición no se mueve jamás y el
  contenido fuera del rango queda intacto.
  `ZERO_RANGE` (0x10 con o sin `KEEP_SIZE`),
  `COLLAPSE_RANGE` (0x08), `INSERT_RANGE` (0x20),
  `UNSHARE_RANGE` (0x40 con o sin `KEEP_SIZE`) y
  `WRITE_ZEROES` (0x80) dan -95 EOPNOTSUPP como el
  memfd real, sin fingirlos aunque el búfer en
  memoria podría desplazar bytes. Orden de
  validación como el Linux real: fd malo -9 EBADF
  mandando sobre todo, desplazamiento negativo o
  longitud cero o negativa -22 EINVAL, modo
  inválido en general -95 (PUNCH_HOLE sin
  KEEP_SIZE, COLLAPSE o INSERT combinados, UNSHARE
  con bits que no sean KEEP_SIZE, NO_HIDE_STALE
  0x04 en cualquier combinación, WRITE_ZEROES
  combinado y bits desconocidos, medido modo por
  modo de 0 a 255), lo abierto solo para lectura
  (stdin, extremo de lectura de tubería) -9 EBADF,
  tubería de escritura -29 ESPIPE, y consola de
  salida, epoll, eventfd y timerfd -19 ENODEV; el
  fin del rango pasando el máximo con signo da -27
  EFBIG mandando incluso sobre los modos no
  ofrecidos y sobre los sellos. Sellos como el
  Linux real: `F_SEAL_WRITE` y
  `F_SEAL_FUTURE_WRITE` frenan PUNCH_HOLE con -1
  EPERM pero dejan asignar y crecer,
  `F_SEAL_GROW` frena con -1 asignar con el fin
  pasando el tamaño también con KEEP_SIZE, dejando
  el fin justo en el tamaño y PUNCH_HOLE, y
  `F_SEAL_SHRINK` y `F_SEAL_SEAL` no frenan ningún
  modo; los sellos mandan antes que la capacidad.
  Tiempos como el Linux real: todo éxito actualiza
  modificación y cambio sin tocar el acceso, y los
  errores no mueven ningún tiempo. La prueba es
  `init-fallocate/fallocate.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `FALLOC.ELF` de 18360 bytes, clusters 5400 a
  5417, código 6648, datos 480,
  entrada 9154; desde anillo 3 verifica todo
  lo anterior y sale 118 por `exit_group` con
  209 llamadas y cs puerta `0x0043`, con
  códigos de fallo distintos 438 a 447, y con
  FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
  SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
  AUXV/INITELF/INITPIE/GOPIE intactos saliendo 117/
  116/115/114/113/112/111/110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/91/
  85/86/90 en la misma corrida. Suite: 148
  marcadores derivados, 147 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  1005 ticks/s. Límites honestos: capacidad fija
  declarada de 4096 bytes, asignar en modo 0 o
  KEEP_SIZE pasando la capacidad da -27 EFBIG sin
  cambiar nada (el Linux real asigna páginas de
  verdad hasta rangos enormes; aquí no se finge),
  mientras punchar más allá de la capacidad sí vale
  porque no hay que guardar nada; sin extents
  todavía, los bloques de fstat siguen el modelo de
  página por longitud y fallocate no los mueve;
  solo el memfd es archivo regular porque todavía
  no hay namespace de archivos ni archivos de
  disco, sin `mmap` del memfd todavía; la arena
  `mmap` sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m598-fallocate-2026-12-25.log`.

- **fsync/fdatasync/sync/syncfs estilo Linux**
  (M-599, marcador `CHASEOS_RUST_LINUX_FSYNC_OK`,
  versión de la ventanilla `0x000C0057`): vigésima
  novena pieza de la capa mínima de llamadas Linux
  que el runtime Go espera, tras fallocate de
  M-598. Es la familia de sincronización a disco:
  `fsync` (74), `fdatasync` (75), `sync` (162) y
  `syncfs` (306), verificada contra la semántica
  del Linux real medida con syscall cruda sobre
  memfd, tubería, eventfd, epoll, timerfd y
  consola de caracteres. Sobre el memfd, el único
  archivo regular todavía, fsync y fdatasync
  devuelven 0 sin mover la posición, sin tocar
  contenido ni tamaño y sin actualizar ningún
  tiempo (acceso, modificación y cambio quedan
  como estaban, también durmiendo 1,1 s entre
  medias por la resolución RTC declarada de 1 s),
  porque el dato ya vive en memoria y no hay disco
  detrás que vaciar: no se finge una escritura a
  disco que no existe. Sobre todo lo que no es
  archivo regular (ambos extremos de tubería,
  eventfd, epoll, timerfd y consola stdin, stdout
  y stderr) fsync y fdatasync dan -22 EINVAL como
  el Linux real. `syncfs` devuelve 0 sobre
  cualquier descriptor válido, también tubería,
  epoll, eventfd, timerfd y consola, como el
  Linux real, porque sincroniza el sistema de
  archivos entero del descriptor y aquí no hay
  ninguno sucio que vaciar; `sync` devuelve 0
  siempre, sin argumentos. Descriptor malo o ya
  cerrado da -9 EBADF en las tres llamadas con
  descriptor, mandando sobre todo, y los sellos
  del memfd (WRITE, FUTURE_WRITE, GROW, SHRINK y
  SEAL, solos o combinados) no frenan ninguna de
  las cuatro, como el Linux real. La prueba es
  `init-fsync/fsync.c` compilado en cada corrida
  con `cc -nostdlib -pie --hash-style=sysv`:
  `SYNC.ELF` de 14320 bytes, clusters 5500 a
  5513, código 4504, datos 480, entrada 7014;
  desde anillo 3 verifica todo lo anterior y sale
  119 por `exit_group` con 162 llamadas y cs
  puerta `0x0043`, con códigos de fallo distintos
  448 a 457, y con FALLOC/FTRUNC/PREADV2/PREADV/
  PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/
  AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 118/117/116/
  115/114/113/112/111/110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite: 149
  marcadores derivados, 148 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  1002 ticks/s. Límites honestos: sin namespace
  de archivos ni archivos de disco todavía, la
  FAT del cargador no se finge como ese namespace,
  así que no hay datos sucios de disco que
  sincronizar ni errores de E/S de disco que
  devolver; solo el memfd es archivo regular y su
  contenido ya está en memoria, sin `mmap` del
  memfd todavía; la arena `mmap` sigue acotada
  tras la imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de verdad y
  una arena mayor; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m599-fsync-2026-12-25.log`.

- **sync_file_range/readahead/fadvise64 estilo
  Linux** (M-601, marcador
  `CHASEOS_RUST_LINUX_ACONSEJAR_OK`, versión de la
  ventanilla `0x000C0058`): trigésima pieza de la
  capa mínima de llamadas Linux que el runtime Go
  espera, tras fsync de M-599. Es la familia de
  consejo de E/S: `sync_file_range` (277),
  `readahead` (187) y `fadvise64` (221), verificada
  contra la semántica del Linux real medida con
  syscall cruda sobre memfd, tubería, eventfd,
  epoll, timerfd y consola de caracteres.
  `sync_file_range` devuelve 0 sobre el memfd, el
  único archivo regular todavía, con banderas 0..7
  (WAIT_BEFORE|WRITE|WAIT_AFTER) y desplazamiento y
  longitud ignorados, también negativos o enormes,
  sin mover la posición, sin tocar contenido ni
  tamaño y sin actualizar ningún tiempo (acceso,
  modificación y cambio quedan como estaban,
  también durmiendo 1,1 s entre medias por la
  resolución RTC declarada de 1 s), porque el dato
  ya vive en memoria y no hay disco detrás que
  vaciar por rangos; banderas con bits fuera de 0x7
  dan -22 EINVAL mandando sobre el -29 ESPIPE de
  tubería en ambas direcciones, eventfd, epoll,
  timerfd y consola stdin, stdout y stderr, y
  descriptor malo da -9 EBADF mandando sobre las
  banderas. `readahead` devuelve 0 sobre el memfd
  con desplazamiento y cuenta ignorados, también
  más allá del fin, sin mover posición ni tiempos:
  no hay caché de páginas que precargar porque el
  memfd ya vive en memoria, declarado sin fingir
  precarga; descriptores de solo escritura (extremo
  de escritura de tubería y consola stdout y
  stderr) dan -9 EBADF y los legibles no regulares
  (extremo de lectura, eventfd, epoll, timerfd y
  stdin) dan -22 EINVAL, como el Linux real.
  `fadvise64` devuelve 0 sobre el memfd y también
  sobre eventfd, epoll, timerfd y consola con
  consejo 0..5 (NORMAL, RANDOM, SEQUENTIAL,
  WILLNEED, DONTNEED y NOREUSE) y desplazamiento y
  longitud ignorados; consejo fuera de rango da -22
  EINVAL, pero la tubería en ambas direcciones da
  -29 ESPIPE mandando sobre el consejo inválido, y
  descriptor malo da -9 EBADF mandando sobre todo;
  DONTNEED no descarta el contenido del memfd, como
  el Linux real. Los sellos del memfd (WRITE,
  FUTURE_WRITE, GROW, SHRINK y SEAL, solos o
  combinados) no frenan ninguna de las tres. La
  prueba es `init-aconsejar/aconsejar.c` compilado
  en cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `ACONSE.ELF` de 18264 bytes,
  clusters 5600 a 5617, código 5817, datos 480,
  entrada 8407; desde anillo 3 verifica todo lo
  anterior y sale 120 por `exit_group` con 225
  llamadas y cs puerta `0x0043`, con códigos de
  fallo distintos 458 a 467, y con SYNC/FALLOC/
  FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
  SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
  AUXV/INITELF/INITPIE/GOPIE intactos saliendo 119/
  118/117/116/115/114/113/112/111/110/109/108/107/
  106/105/104/103/102/101/100/99/98/97/96/95/94/93/
  92/91/85/86/90 en la misma corrida. Suite: 150
  marcadores derivados, 149 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  1001 ticks/s. Límites honestos: sin namespace de
  archivos ni archivos de disco todavía, la FAT del
  cargador no se finge como ese namespace; sin caché
  de páginas que precargar, descartar ni sincronizar
  por rangos, el consejo se valida y se acepta sin
  fingir efecto sobre disco; solo el memfd es
  archivo regular y su contenido ya está en memoria,
  sin `mmap` del memfd todavía; la arena `mmap`
  sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m601-aconsejar-2026-12-25.log`.

- **msync/mincore estilo Linux** (M-604, marcador
  `CHASEOS_RUST_LINUX_MSYNC_OK`, versión de la
  ventanilla `0x000C0059`): trigésima primera pieza
  de la capa mínima de llamadas Linux que el runtime
  Go espera, tras el consejo de E/S de M-601. Son
  `msync` (26) y `mincore` (27) sobre la arena
  `mmap` anónima de M-555, verificadas contra la
  semántica del Linux real medida con syscall cruda
  sobre mapeos anónimos. `msync` devuelve 0 sobre
  páginas asignadas con banderas 0, MS_ASYNC (1),
  MS_INVALIDATE (2), MS_ASYNC|MS_INVALIDATE (3),
  MS_SYNC (4) y MS_SYNC|MS_INVALIDATE (6), con la
  longitud redondeada hacia arriba a páginas y sin
  tocar contenido, protección ni residencia, porque
  el mapeo anónimo ya vive en memoria y no hay
  archivo ni disco detrás que sincronizar, sin
  fingir; banderas con bits fuera de 0x7 o
  MS_ASYNC|MS_SYNC juntos dan -22 EINVAL mandando
  sobre la longitud 0 y sobre el rango no mapeado,
  la dirección no alineada da -22 primero y la
  longitud 0 con banderas válidas devuelve 0
  también sobre dirección no mapeada, como el Linux
  real; rango nulo, no mapeado, cruzando a página
  liberada o enorme da -12 ENOMEM. `mincore`
  escribe un byte por página: 0 si nadie tocó la
  página desde que nació, se liberó o se descartó
  con MADV_DONTNEED, 1 tras escribirla o leerla,
  como la residencia del anónimo real, leída del
  bit de acceso que el CPU pone en la hoja;
  `mprotect` preserva la residencia y una reserva
  PROT_NONE sin tocar cuenta 0 también tras
  comprometerla con `mprotect` hasta el primer
  toque. Dirección no alineada da -22 también con
  longitud 0, la longitud 0 devuelve 0 sin mirar el
  vector, el vector malo da -14 EFAULT mandando
  sobre el rango no mapeado y el rango malo da -12;
  el vector entero se valida antes de escribir un
  byte, sin parcial, más estricto que Linux y
  declarado, y en la arena exige páginas asignadas
  y escribibles. La prueba es
  `init-msync/msync.c` compilado en cada corrida
  con `cc -nostdlib -pie --hash-style=sysv`:
  `MSYNC.ELF` de 14024 bytes, clusters 5700 a 5713,
  código 3780, datos 240, entrada 6570; desde anillo
  3 verifica todo lo anterior y sale 121 por
  `exit_group` con 87 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 468 a
  477, y con ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/
  AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 120/119/118/117/
  116/115/114/113/112/111/110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/91/
  85/86/90 en la misma corrida. Suite: 151
  marcadores derivados, 150 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  917 ticks/s. Límites honestos: sin mapeo de
  archivo ni de memfd todavía, sin swap ni desalojo
  (una página tocada nunca sale de RAM), la arena
  `mmap` sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m604-msync-2026-12-26.log`.

- **brk estilo Linux** (M-606, marcador
  `CHASEOS_RUST_LINUX_BRK_OK`, versión de la
  ventanilla `0x000C0060`): trigésima segunda pieza
  de la capa mínima de llamadas Linux que el runtime
  Go espera, tras msync/mincore de M-604, y la que
  un malloc C (musl/glibc) usa junto a `mmap`. Es
  `brk` (12) sobre la arena anónima de M-555: el
  montón nace al final de la imagen, donde empieza
  la arena, y crece sobre páginas reales de esa
  arena marcadas como del montón, sin fingir
  memoria que no exista; la capacidad declarada es
  la arena entera tras la imagen, compartida con
  `mmap`. Semántica verificada contra el Linux real
  medida con syscall cruda: `brk(0)` devuelve el
  break actual, que nace alineado a página; crecer
  y encoger aceptan direcciones exactas al byte, no
  solo páginas; las páginas nuevas nacen en cero y
  escribibles; encoger libera las páginas enteras
  sobrantes (al recrecer vuelven en cero) y la cola
  de la página parcial se conserva, como el Linux
  real; pedir por debajo del inicio del montón,
  una dirección enorme, negativa o que no cabe en
  la arena no mueve nada y devuelve el break
  actual, nunca un errno, como Linux; crecer hasta
  tocar un mapeo `mmap` pegado también falla
  devolviendo el break actual, incluida la página
  de guarda que el Linux real exige entre el fin de
  página del montón y el mapeo siguiente (medido:
  crecer hasta el inicio del obstáculo o hasta una
  página antes de él en dirección exacta falla, y
  hasta el borde de página anterior sí vale). Como
  el montón y `mmap` comparten arena y `mmap` es
  first-fit, un mapeo pegado al montón frena su
  crecimiento hasta liberarlo, declarado: en el
  Linux real `mmap` cae lejos del montón. Las
  páginas del montón son páginas de la arena:
  `mincore` cuenta su residencia por toque, `msync`
  vale sobre ellas, MADV_DONTNEED las vuelve a cero
  y a no residente, `mprotect` les cambia la
  protección sin perder el montón y `munmap` puede
  abrir un hueco en el montón como en Linux;
  encoger sobre el hueco y recrecer lo entrega en
  cero. La prueba es `init-brk/brk.c` compilado en
  cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `BRK.ELF` de 13984 bytes,
  clusters 5800 a 5813, código 2801, datos 240,
  entrada 5699; desde anillo 3 verifica todo lo
  anterior, incluido un patrón de malloc de 64 KiB
  llenado y verificado por suma, y sale 122 por
  `exit_group` con 54 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 478 a
  486, y con MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 121/120/
  119/118/117/116/115/114/113/112/111/110/109/108/
  107/106/105/104/103/102/101/100/99/98/97/96/95/
  94/93/92/91/85/86/90 en la misma corrida. Suite:
  152 marcadores derivados, 151 exigibles en QEMU y
  1 exento ath9k de hardware real, segunda medición
  990 ticks/s. Límites honestos: sin RLIMIT_DATA
  aplicado como freno (la capacidad es la arena),
  sin montón por hilo ni por proceso todavía porque
  la arena es una sola como el `mmap` de M-555, con
  planificador no hay arena y `brk` devuelve 0
  declarado, la arena sigue acotada tras la imagen
  y el runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m606-brk-2026-12-26.log`.

- **mlock estilo Linux** (M-607, marcador
  `CHASEOS_RUST_LINUX_MLOCK_OK`, versión de la
  ventanilla `0x000C0061`): trigésima tercera pieza
  de la capa mínima de llamadas Linux que el runtime
  Go espera, tras brk de M-606. Son `mlock` (149),
  `munlock` (150), `mlockall` (151), `munlockall`
  (152) y `mlock2` (325) sobre la arena anónima de
  M-555, verificadas contra el Linux real medido con
  syscall cruda. Honestidad declarada: aquí no hay
  swap ni desalojo, una página tocada nunca sale de
  RAM, así que lo real y observable del bloqueo es
  la población (`mlock` sin ONFAULT trae la página
  a RAM y `mincore` la cuenta residente sin toque;
  `MLOCK_ONFAULT` bloquea sin poblar hasta el
  primer toque), la marca de bloqueada
  (MADV_DONTNEED y MADV_FREE sobre una bloqueada dan
  -22 EINVAL sin tocar ninguna del rango, también
  ONFAULT sin poblar, y los consejos de patrón
  valen) y el estado `mlockall`. Semántica medida:
  la dirección se redondea hacia abajo a página y
  la longitud hacia arriba con el desplazamiento
  incluido, con la aritmética envolvente del Linux
  real (una longitud que al redondear desborda a 0,
  como -1, vale como longitud 0: éxito también sin
  mapear, sin bloquear nada); rango no mapeado,
  nulo, enorme o cruzando a liberado -12 ENOMEM
  validando el rango entero sin parcial; `mlock`
  sobre PROT_NONE -12, `munlock` sobre PROT_NONE
  mapeada y sobre no bloqueada vale 0; `mlock2`
  solo acepta `MLOCK_ONFAULT` (1) y otra bandera da
  -22 mandando sobre la longitud 0; `mlockall` con
  banderas 0, ONFAULT solo o bits fuera de 0x7 da
  -22, CURRENT bloquea y puebla lo ya mapeado con
  protección sin fallar por una reserva PROT_NONE
  presente, FUTURE hace nacer bloqueado y poblado
  todo mapeo nuevo y todo crecimiento del montón
  `brk` salvo ONFAULT, una reserva PROT_NONE bajo
  FUTURE se bloquea y puebla al comprometerla con
  `mprotect`, llamar `mlockall` sin FUTURE apaga el
  FUTURE anterior y `munlockall` siempre devuelve
  0, desbloquea todo y apaga FUTURE. `mprotect`
  conserva el bloqueo aunque pase por PROT_NONE,
  `munmap` de una bloqueada vale y el bloqueo muere
  con el mapeo (la página reusada nace sin bloquear
  y no residente) y encoger el montón libera el
  bloqueo de sus páginas. La prueba es
  `init-mlock/mlock.c` compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `MLOCK.ELF` de 13984 bytes, clusters 5900 a 5913,
  código 4487, datos 240, entrada 7373; desde anillo
  3 verifica todo lo anterior y sale 123 por
  `exit_group` con 113 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 487 a
  495, y con BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 122/121/
  120/119/118/117/116/115/114/113/112/111/110/109/
  108/107/106/105/104/103/102/101/100/99/98/97/96/
  95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 153 marcadores derivados, 152 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 973 ticks/s. Límites honestos: solo
  páginas de la arena (la imagen da -12 como rango
  no mapeado, declarado, y CURRENT no la bloquea),
  sin RLIMIT_MEMLOCK aplicado como freno (la
  capacidad es la arena), sin estado por hilo ni
  por proceso todavía porque la arena es una sola,
  con planificador no hay arena y todo rango da -12
  declarado, la arena sigue acotada tras la imagen
  y el runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m607-mlock-2026-12-26.log`.

- **mremap estilo Linux** (M-608, marcador
  `CHASEOS_RUST_LINUX_MREMAP_OK`, versión de la
  ventanilla `0x000C0062`): trigésima cuarta pieza
  de la capa mínima de llamadas Linux que el runtime
  Go espera, tras mlock de M-607. Es `mremap` (25)
  sobre la arena anónima de M-555, verificada contra
  el Linux real medido con syscall cruda: banderas
  fuera de MAYMOVE(1)|FIXED(2)|DONTUNMAP(4) o
  FIXED/DONTUNMAP sin MAYMOVE dan -22 EINVAL;
  dirección vieja no alineada -22; tamaño viejo o
  nuevo 0 -22; los tamaños se redondean hacia arriba
  a páginas; tamaño enorme -22; rango viejo no
  mapeado o nulo -14 EFAULT; encoger queda en el
  sitio y lo liberado al recrecer vuelve en cero;
  crecer en el sitio si las páginas siguientes están
  libres, también sin MAYMOVE, con páginas nuevas en
  cero; crecer pegado a otro mapeo sin MAYMOVE da
  -12 ENOMEM y con MAYMOVE mueve copiando contenido,
  protección por página, bloqueo mlock y residencia
  mincore; mismo tamaño devuelve la misma dirección;
  MREMAP_FIXED mueve a la dirección pedida
  reemplazando lo que hubiera allí, dirección nueva
  no alineada -22, nula -1 EPERM y sobre sí mismo
  -22; MREMAP_DONTUNMAP solo vale con el mismo
  tamaño (otro -22 medido) y deja el origen reservado
  PROT_NONE. La prueba es `init-mremap/mremap.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `MREMAP.ELF` de 13952 bytes, clusters 6000 a 6013,
  código 3531, datos 240, entrada 6457; desde anillo
  3 verifica todo lo anterior y sale 124 por
  `exit_group` con 70 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 496 a 504, y con
  MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 123/122/
  121/120/119/118/117/116/115/114/113/112/111/110/
  109/108/107/106/105/104/103/102/101/100/99/98/97/
  96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 154 marcadores derivados, 153 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 1006 ticks/s. Límites honestos: sin
  fronteras de VMA todavía, el rango viejo entero
  debe estar asignado en la arena y sin marca de
  montón `brk` (cruzar a liberado -14 y montón -22,
  declarados), el destino FIXED debe caber en la
  arena sin solapar el origen ni tocar el montón
  (-22 declarado), las páginas extra heredan la
  protección de la última vieja y el bloqueo
  mlockall FUTURE, con planificador no hay arena y
  todo rango da -14 declarado, la arena sigue
  acotada tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m608-mremap-2026-12-26.log`.

- **getrusage y times estilo Linux** (M-609, marcador
  `CHASEOS_RUST_LINUX_GETRUSAGE_OK`, versión de la
  ventanilla `0x000C0063`): trigésima quinta pieza de
  la capa mínima de llamadas Linux que el runtime Go
  espera, tras mremap de M-608. Son `getrusage` (98)
  y `times` (100) sobre la contabilidad de CPU por
  proceso que ya existía (ticks APIC a 1000 Hz que
  interrumpieron anillo 3, la misma cuenta de la
  llamada 11), verificadas contra el Linux real
  medido con syscall cruda: `who` se trunca a int de
  32 bits (2^32 vale como RUSAGE_SELF), válidos
  RUSAGE_SELF (0), RUSAGE_CHILDREN (-1) y
  RUSAGE_THREAD (1), otro `who` -22 EINVAL mandando
  sobre el puntero (who inválido con destino nulo da
  -22); destino nulo o fuera del rango de usuario
  -14 EFAULT sin escribir un byte, desalineado vale;
  struct rusage x86-64 de 144 bytes con `ru_utime` y
  `ru_stime` timeval y 14 long después, utime
  monótono avanzando de verdad al quemar CPU;
  `times` con destino nulo es válido y solo devuelve
  el reloj, destino inválido -14, struct tms de 32
  bytes y retorno en ticks de 100 Hz desde el
  arranque (CLK_TCK medido 100), coherente con
  CLOCK_MONOTONIC del mismo origen. La prueba es
  `init-rusage/rusage.c` compilado en cada corrida
  con `cc -nostdlib -pie --hash-style=sysv`:
  `RUSAGE.ELF` de 14088 bytes, clusters 6100 a 6113,
  código 2794, datos 736, entrada 5592; desde anillo
  3 verifica todo lo anterior y sale 125 por
  `exit_group` con 31 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 505 a 513, y con
  MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 124/123/
  122/121/120/119/118/117/116/115/114/113/112/111/
  110/109/108/107/106/105/104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 155 marcadores derivados, 154 exigibles en
  QEMU y 1 exento ath9k de hardware real, segunda
  medición 986 ticks/s. Límites honestos: sin
  distinción usuario/sistema todavía, todo el tiempo
  de anillo 3 va a utime con resolución de 1 ms y
  stime queda en 0 declarado (el tiempo dentro de
  syscalls no se cuenta todavía); sin hijos reales,
  RUSAGE_CHILDREN y cutime/cstime salen en cero como
  un proceso fresco de Linux; RUSAGE_THREAD es la
  misma cuenta que RUSAGE_SELF con un hilo por
  proceso; los 14 long restantes de rusage en cero
  declarado porque no se miden todavía maxrss,
  fallos de página, E/S ni cambios de contexto por
  proceso; sin proceso corriente la cuenta propia
  sale en cero, coherente con la llamada 11 desde
  anillo 0; la arena sigue acotada tras la imagen y
  el runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m609-rusage-2026-12-26.log`.

- **grupos de procesos y sesiones estilo Linux**
  (M-610, marcador `CHASEOS_RUST_LINUX_SETPGID_OK`,
  versión de la ventanilla `0x000C0064`): trigésima
  sexta pieza de la capa mínima de llamadas Linux
  que el runtime Go espera, tras getrusage/times de
  M-609. Son `setpgid` (109), `getpgrp` (111),
  `setsid` (112), `getpgid` (121) y `getsid` (124)
  sobre la tabla de procesos, con grupo y sesión
  guardados por hueco, verificadas contra el Linux
  real medido con syscall cruda: pid y pgid se
  truncan a int de 32 bits (2^32+pid vale como pid
  y 2^32 como 0); `getpgid`/`getsid` de un pid
  inexistente o negativo dan -3 ESRCH; `setpgid`
  con pid o pgid negativo da -22 EINVAL, sobre un
  pid inexistente -3 ESRCH y uniendo a un grupo
  inexistente o de otra sesión -1 EPERM; el líder
  de sesión no puede `setpgid`, ni siquiera a su
  propio grupo, y el líder de grupo no puede
  `setsid`, ambos -1 EPERM medidos; `setsid` bueno
  devuelve el pid y deja grupo y sesión en el pid.
  Todo proceso nace en el grupo y la sesión 1 del
  init del núcleo y puede crear su grupo, volver
  al grupo 1 de la misma sesión y luego crear su
  sesión. La prueba es `init-grupo/grupo.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `GRUPO.ELF` de 13856 bytes, clusters 6200 a
  6213, código 2013, datos 224, entrada
  4923; desde anillo 3 verifica todo lo
  anterior y sale 126 por `exit_group` con
  39 llamadas y cs puerta `0x0043`, con
  códigos de fallo distintos 514 a 521, y con
  RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
  FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
  VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
  SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
  TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 125/124/123/122/121/120/119/118/117/
  116/115/114/113/112/111/110/109/108/107/106/
  105/104/103/102/101/100/99/98/97/96/95/94/93/
  92/91/85/86/90 en la misma corrida. Suite: 156
  marcadores derivados, 155 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  994 ticks/s. Límites honestos: no hay proceso
  1 en la tabla de usuario, así que
  `getpgid(1)`/`getsid(1)` dan -3 ESRCH aunque la
  sesión 1 exista como origen y el grupo 1 cuente
  como grupo existente de esa sesión; todavía no
  hay hijos (sin `clone`/`fork`), así que
  `setpgid` solo mueve al proceso corriente y
  sobre otro proceso existente da -1 EPERM
  declarado; sin terminal de control todavía,
  `setsid` no adquiere ninguna ni hay señales de
  grupo; sin proceso corriente las cinco dan -3
  ESRCH; la arena sigue acotada tras la imagen y
  el runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m610-grupo-2026-12-26.log`.

- **prioridad nice estilo Linux** (M-613, marcador
  `CHASEOS_RUST_LINUX_GETPRIORITY_OK`, versión de la
  ventanilla `0x000C0065`): trigésima séptima pieza
  de la capa mínima de llamadas Linux que el runtime
  Go espera, tras grupos/sesiones de M-610. Son
  `getpriority` (140) y `setpriority` (141) con
  `PRIO_PROCESS` (0), `PRIO_PGRP` (1) y `PRIO_USER`
  (2) sobre la tabla de procesos, verificadas contra
  el Linux real medido con syscall cruda: el valor
  devuelto es 20 - nice (nice 0 devuelve 20, nice 19
  devuelve 1); which, who y prio se truncan a int de
  32 bits (2^32 vale como 0); which fuera de 0..2 da
  -22 EINVAL y manda sobre who; who inexistente o
  negativo da -3 ESRCH en las tres clases;
  `setpriority` recorta prio a -20..19 (100 deja
  nice 19) y bajar el número nice por debajo del
  actual sin CAP_SYS_NICE da -13 EACCES sin cambiar
  nada, mientras subirlo o dejarlo igual vale;
  `getpriority` de grupo o usuario devuelve la
  prioridad más alta entre los procesos vivos que
  coinciden. Todo proceso nace con nice 0. La prueba
  es `init-prioridad/prioridad.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `PRIO.ELF` de 13864 bytes, clusters 6300 a 6313,
  código 2324, datos 224, entrada 5242; desde anillo
  3 verifica todo lo anterior y sale 127 por
  `exit_group` con 49 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 522 a 529, y con
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
  FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
  VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
  SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
  TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 126/125/124/123/122/121/120/119/118/117/
  116/115/114/113/112/111/110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/91/
  85/86/90 en la misma corrida. Suite: 157
  marcadores derivados, 156 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  982 ticks/s. Límites honestos: uid 0 fijo sin
  sistema de usuarios todavía, así que `PRIO_USER`
  con who distinto de 0 no encuentra procesos y da
  -3 ESRCH; el nice se guarda por hueco y nada se
  hereda del hueco reciclado, pero todavía no
  pondera el quantum del planificador (eso sigue
  con la prioridad 1..4 de la llamada 10 de la
  casa, declarado); si un `setpriority` de grupo o
  usuario bajaría el nice de algún coincidente, da
  -13 sin cambiar ninguno; sin proceso corriente
  las dos dan -3 ESRCH; la arena sigue acotada tras
  la imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m613-prioridad-2026-12-26.log`.

- **política de planificación estilo Linux** (M-614,
  marcador `CHASEOS_RUST_LINUX_SCHED_GETSCHEDULER_OK`,
  versión de la ventanilla `0x000C0066`): trigésima
  octava pieza de la capa mínima de llamadas Linux que
  el runtime Go espera, tras prioridad nice de M-613.
  Son `sched_setparam` (142), `sched_getparam` (143),
  `sched_setscheduler` (144), `sched_getscheduler`
  (145), `sched_get_priority_max` (146),
  `sched_get_priority_min` (147) y
  `sched_rr_get_interval` (148) sobre la tabla de
  procesos, verificadas contra el Linux real medido
  con syscall cruda en procesos frescos: todo proceso
  nace `SCHED_OTHER` (0) con prioridad 0; max/min son
  99/1 en FIFO (1) y RR (2), 0/0 en OTHER, BATCH (3),
  IDLE (5), DEADLINE (6) y EXT (7), y -22 EINVAL en
  4, 8 o negativos; pid y policy se truncan a int de
  32 bits; pid negativo da -22 EINVAL y pid
  inexistente -3 ESRCH; `param` nulo da -22 mandando
  sobre pid inexistente y dirección mala no nula -14
  EFAULT, mientras en `sched_rr_get_interval` manda
  el pid y el destino nulo da -14; `sched_getparam`
  escribe solo el int de prioridad y deja el resto
  del buffer intacto; OTHER/BATCH/IDLE/EXT exigen
  prioridad 0, DEADLINE con `sched_param` pelado da
  -22, FIFO/RR fuera de 1..99 dan -22 y con prioridad
  válida -1 EPERM sin privilegio; la bandera
  `SCHED_RESET_ON_FORK` (0x40000000) se guarda y
  `sched_getscheduler` la devuelve; desde IDLE salir
  a otra política da -1 EPERM sin cambio y quedarse
  vale. La prueba es
  `init-planificador/planificador.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `SCHED.ELF` de 13864 bytes, clusters 6400 a 6413,
  código 3278, datos 224, entrada 6188; desde anillo
  3 verifica todo lo anterior y sale 128 por
  `exit_group` con 79 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 530 a 537, y con
  PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
  VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/
  LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 127/126/125/124/123/122/121/120/119/118/
  117/116/115/114/113/112/111/110/109/108/107/106/
  105/104/103/102/101/100/99/98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite: 158
  marcadores derivados, 157 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición
  1000 ticks/s. Límites honestos: la política se
  guarda por hueco y nada se hereda del hueco
  reciclado, pero todavía no pondera el quantum ni el
  orden del planificador (eso sigue con la prioridad
  1..4 de la llamada 10 de la casa, declarado);
  FIFO/RR/DEADLINE reales no se fingen, dan el error
  medido sin privilegio o sin parámetros de deadline;
  solo el proceso corriente puede cambiarse a sí
  mismo y otro existente da -1 EPERM declarado sin
  modelo de usuarios todavía;
  `sched_rr_get_interval` devuelve el quantum real de
  la casa, 10 ms, no los 2 ms medidos en el Linux de
  desarrollo, porque aquí el quantum real es ese; sin
  proceso corriente las de pid dan -3 ESRCH; la arena
  sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin WiFi
  real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m614-planificador-2026-12-26.log`.

- **nombre de máquina y dominio estilo Linux** (M-616,
  marcador `CHASEOS_RUST_LINUX_SETHOSTNAME_OK`,
  versión de la ventanilla `0x000C0067`): trigésima
  novena pieza de la capa mínima de llamadas Linux que
  el runtime Go espera, tras política de planificación
  de M-614. Son `sethostname` (170) y `setdomainname`
  (171), reflejadas en los campos `nodename` y
  `domainname` de `uname` (63), verificadas contra el
  Linux real medido con syscall cruda en un espacio de
  nombres UTS aislado: nace `chaseos` y `(none)`; la
  longitud se trunca a int de 32 bits y vale de 0 a 64
  (64 exactos valen, 2^32+2 vale como 2), más de 64 o
  negativa da -22 EINVAL mandando sobre el puntero;
  puntero nulo o malo con longitud positiva da -14
  EFAULT sin cambiar el nombre, y puntero nulo con
  longitud 0 vale y deja el campo vacío; un NUL
  incrustado se guarda tal cual y `uname` devuelve los
  bytes tras el NUL en el campo crudo de 65 bytes, con
  el resto del campo en cero tras cada fijada. La
  prueba es `init-nombre/nombre.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `NOMBRE.ELF` de 14088 bytes, clusters 6500 a 6513,
  código 2946, datos 616, entrada 5528; desde anillo 3
  verifica todo lo anterior, restaura `chaseos` y
  `(none)` y sale 129 por `exit_group` con 32 llamadas
  y cs puerta `0x0043`, con códigos de fallo distintos
  538 a 545, y con SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
  MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 128/127/126/125/124/123/122/
  121/120/119/118/117/116/115/114/113/112/111/110/109/
  108/107/106/105/104/103/102/101/100/99/98/97/96/95/
  94/93/92/91/85/86/90 en la misma corrida. Suite: 159
  marcadores derivados, 158 exigibles en QEMU y 1
  exento ath9k de hardware real, segunda medición 980
  ticks/s. Límites honestos: un solo espacio UTS
  global de la máquina, sin namespaces por proceso
  todavía; uid 0 fijo sin modelo de CAP_SYS_ADMIN, así
  que el proceso corriente cambia el nombre como dueño
  único declarado; el nombre no persiste entre
  arranques ni se anuncia por red todavía; la arena
  sigue acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m616-nombre-2026-12-26.log`.

- **máscara de creación de archivos estilo Linux**
  (M-622, marcador `CHASEOS_RUST_LINUX_UMASK_OK`,
  versión de la ventanilla `0x000C0068`):
  cuadragésima pieza de la capa mínima de llamadas
  Linux que el runtime Go espera, tras nombre de
  máquina y dominio de M-616. Es `umask` (95) por
  proceso, verificada contra el Linux real medido
  con syscall cruda: devuelve siempre la máscara
  anterior y guarda la nueva recortada a los bits
  de permisos 0777 (fijar 012345 deja 0345 y fijar
  -1 deja 0777, medido); el argumento se trunca a
  32 bits (2^32+027 vale como 027, medido) y nunca
  da error. Aquí todo proceso nace con 022, el
  valor clásico de un init, declarado: en Linux se
  hereda del padre y todavía no hay fork que
  herede, y nada se hereda del hueco reciclado. La
  prueba es `init-umask/umask.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `UMASK.ELF` de 13856 bytes, clusters 6600 a 6613,
  código 1393, datos 224, entrada 4343; desde
  anillo 3 verifica todo lo anterior, restaura 022
  y sale 130 por `exit_group` con 9 llamadas y cs
  puerta `0x0043`, con códigos de fallo distintos
  546 a 553, y con NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/
  MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
  FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/
  TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/
  LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 129/128/127/126/125/124/123/122/121/
  120/119/118/117/116/115/114/113/112/111/110/109/
  108/107/106/105/104/103/102/101/100/99/98/97/96/
  95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 160 marcadores derivados, 159 exigibles
  en QEMU y 1 exento ath9k de hardware real,
  segunda medición 958 ticks/s. Límites honestos:
  la máscara se guarda y se relee exacta por
  proceso, pero todavía no recorta la creación de
  archivos porque el único archivo regular es el
  memfd y no hay namespace de archivos ni
  `openat` todavía; la arena sigue acotada tras la
  imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m622-umask-2026-12-26.log`.

- **padre del proceso estilo Linux**
  (M-629, marcador `CHASEOS_RUST_LINUX_GETPPID_OK`,
  versión de la ventanilla `0x000C0069`):
  cuadragésima primera pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras la
  máscara de creación de M-622. Es `getppid` (110)
  por proceso, verificada contra el Linux real
  medido con syscall cruda: devuelve el pid del
  padre, nunca da error y los argumentos se
  ignoran (argumentos basura devuelven el mismo
  padre, medido). Aquí todo proceso nace con padre
  1, el init del núcleo que lo lanza desde el
  cargador, declarado: todavía no hay fork que cree
  hijos de un proceso de usuario ni reparentado que
  mover, nada se hereda del hueco reciclado y
  coincide con el grupo y la sesión 1 de M-610; sin
  proceso corriente el núcleo devuelve 0, como el
  init en Linux. La prueba es `init-padre/padre.c`
  compilado en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`: `PADRE.ELF`
  de 13856 bytes, clusters 6700 a 6713, código
  1452, datos 224, entrada 4386; desde anillo 3
  verifica padre 1, pid propio distinto de 1 y del
  padre, grupo y sesión coincidiendo, argumentos
  ignorados y estabilidad, y sale 131 por
  `exit_group` con 9 llamadas y cs puerta `0x0043`,
  con códigos de fallo distintos 554 a 561, y con
  UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
  MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
  SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
  AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 130/129/128/127/126/125/124/123/122/
  121/120/119/118/117/116/115/114/113/112/111/110/
  109/108/107/106/105/104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 161 marcadores derivados, 160
  exigibles en QEMU y 1 exento ath9k de hardware
  real, segunda medición 999 ticks/s. Límites
  honestos: el padre se guarda por proceso y se
  relee exacto, pero todavía no hay jerarquía real
  de procesos, ni wait que recoja hijos, ni señal
  al morir el padre; la arena sigue acotada tras la
  imagen y el runtime Go todavía no corre encima
  porque le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía (ChaseOS
  Debian sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m629-padre-2026-12-26.log`.

- **resolución de reloj estilo Linux**
  (M-630, marcador `CHASEOS_RUST_LINUX_CLOCK_GETRES_OK`,
  versión de la ventanilla `0x000C006A`):
  cuadragésima segunda pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras el
  padre del proceso de M-629. Es `clock_getres`
  (229) para los relojes que `clock_gettime`
  (228) ofrece desde M-562: REALTIME (0),
  MONOTONIC (1), MONOTONIC_RAW (4) y BOOTTIME
  (7). La resolución declarada es la real de la
  casa, no la de 1 ns del Linux de la máquina de
  desarrollo medida con syscall cruda: REALTIME
  sale del RTC en segundos (1 s, 0 ns) y la
  familia monotónica de los ticks APIC a 1000 Hz
  (0 s, 1000000 ns), coherente con lo que
  `clock_gettime` entrega. Como el Linux real
  medido: puntero nulo es válido y devuelve 0 sin
  escribir, reloj inválido devuelve -22 EINVAL
  mandando sobre el puntero (nulo o malo),
  puntero malo con reloj bueno devuelve -14
  EFAULT sin tocar el destino, y el id de reloj
  se trunca a int de 32 bits. Relojes de CPU
  (2, 3, 5, 6) no se ofrecen todavía y dan -22
  declarado, igual que en `clock_gettime`. La
  prueba es `init-resolucion/resol.c` compilado
  en cada corrida con
  `cc -nostdlib -pie --hash-style=sysv`:
  `RESOL.ELF` de 13984 bytes, clusters 6800 a
  6813, código 1909, datos 256, entrada 4851;
  desde anillo 3 verifica todo eso y la
  coherencia con `clock_gettime`, y sale 132 por
  `exit_group` con 20 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 562 a
  569, y con PADRE/UMASK/NOMBRE/SCHED/PRIO/
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
  FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 131/130/129/128/127/
  126/125/124/123/122/121/120/119/118/117/116/
  115/114/113/112/111/110/109/108/107/106/105/
  104/103/102/101/100/99/98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite: 162
  marcadores derivados, 161 exigibles en QEMU y
  1 exento ath9k de hardware real, segunda
  medición 969 ticks/s. Límites honestos:
  resolución gruesa real (1 s pared, 1 ms
  monotónico) sin relojes de CPU ni
  `clock_nanosleep` todavía; la arena sigue
  acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos
  de verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m630-resolucion-2026-12-26.log`.

- **dormir por reloj estilo Linux**
  (M-631, marcador `CHASEOS_RUST_LINUX_CLOCK_NANOSLEEP_OK`,
  versión de la ventanilla `0x000C006B`):
  cuadragésima tercera pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras la
  resolución de reloj de M-630. Es
  `clock_nanosleep` (230): duerme de verdad
  relativo o hasta un instante absoluto
  (`TIMER_ABSTIME=1`) en REALTIME (0, del RTC con
  resolución declarada de 1 s), MONOTONIC (1) y
  BOOTTIME (7), estos de los ticks APIC a 1000 Hz
  con resolución declarada de 1 ms, coherente con
  `clock_gettime` y `clock_getres`. Medido con
  syscall cruda en el Linux real de desarrollo:
  solo importa el bit 0 de flags (bits
  desconocidos se ignoran: flags=2 duerme relativo
  y flags=3 o -1 vale como absoluto), reloj y
  flags se truncan a int de 32 bits, el reloj
  manda sobre el puntero (desconocido -22 EINVAL y
  MONOTONIC_RAW (4) -95 EOPNOTSUPP porque ese
  Linux no duerme en RAW), req nulo o malo -14
  EFAULT, sec negativo o nsec fuera de 0..1e9
  -22, abstime pasado vuelve ya y el relativo
  corto duerme de verdad. Diferencias declaradas
  de la casa, sin fingir: relojes de CPU (2, 3, 5,
  6) no se ofrecen todavía y dan -22 igual que en
  `clock_gettime`/`clock_getres` (el Linux medido
  ofrece el 2 y da -95 en 3, 5 y 6); tope de 60 s
  por llamada como `nanosleep` (más, relativo o
  abstime lejano, -22 sin dormir); rem no nulo se
  valida antes (-14 si malo) y queda en cero al
  completar como el `nanosleep` de la casa (el
  Linux medido no lo toca al completar ni valida
  un rem malo en éxito); sin señales que
  interrumpan nunca devuelve -4. La prueba es
  `init-dormir-reloj/dormir.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `DORMIR.ELF` de 14080 bytes, clusters 6900 a
  6913, código 2930, datos 288, entrada 5820;
  desde anillo 3 verifica relativo monotónico,
  REALTIME y BOOTTIME durmiendo de verdad medidos
  con `clock_gettime`, abstime pasado volviendo ya
  y futuro corto durmiendo, errores en el orden
  medido, tope, flags y truncados, y sale 133 por
  `exit_group` con 43 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 570 a
  577, y con RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
  MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
  MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 132/131/130/129/128/127/126/
  125/124/123/122/121/120/119/118/117/116/115/
  114/113/112/111/110/109/108/107/106/105/104/
  103/102/101/100/99/98/97/96/95/94/93/92/91/85/
  86/90 en la misma corrida. Suite: 163
  marcadores derivados, 162 exigibles en QEMU y
  1 exento ath9k de hardware real, segunda
  medición 993 ticks/s. Límites honestos:
  resolución gruesa real (1 s pared, 1 ms
  monotónico) sin relojes de CPU; la arena sigue
  acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos
  de verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m631-dormir-reloj-2026-12-26.log`.

- **hora de pared estilo Linux**
  (M-632, marcador `CHASEOS_RUST_LINUX_GETTIMEOFDAY_OK`,
  versión de la ventanilla `0x000C006C`):
  cuadragésima cuarta pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras
  dormir por reloj de M-631. Es `gettimeofday`
  (96): la hora de pared clásica en `timeval`
  (sec, usec) más la zona horaria obsoleta
  (tz_minuteswest, tz_dsttime) de 8 bytes,
  servida del mismo RTC que alimenta REALTIME en
  `clock_gettime`, con resolución declarada de
  1 s. Medido con syscall cruda en el Linux real
  de desarrollo: tv y tz buenos devuelve 0 y
  escribe ambos (tz 0,0); tz nulo vale; tv nulo
  con tz bueno devuelve 0 y no toca tz; ambos
  nulos devuelve 0; tz malo da -14 EFAULT sin
  tocar tv, también con tv nulo (la zona se
  valida antes que todo); tv malo con tz bueno
  da -14 pero tz ya quedó escrito 0,0 (la zona
  se escribe antes que tv); ambos malos -14;
  sec coincide con `clock_gettime` REALTIME y
  usec queda en 0..999999. Diferencias
  declaradas de la casa, sin fingir: usec
  siempre 0 por la resolución real de 1 s del
  RTC (el Linux medido entrega microsegundos de
  verdad) y sin RTC que verifique devuelve -5
  EIO, nunca una fecha inventada (el Linux
  medido nunca falla así); en ese fallo la zona
  ya quedó escrita si era buena, como en el
  orden medido de tv malo. La prueba es
  `init-hora-pared/hora.c` compilado en cada
  corrida con `cc -nostdlib -pie --hash-style=sysv`:
  `HORA.ELF` de 14008 bytes, clusters 7000 a
  7013, código 1833, datos 272, entrada 4775;
  desde anillo 3 verifica la hora coherente con
  REALTIME, usec 0 declarado, zona 0,0, nulos y
  punteros malos en el orden medido y dos
  lecturas que no decrecen, y sale 134 por
  `exit_group` con 13 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 578 a
  584, y con DORMIR/RESOL/PADRE/UMASK/NOMBRE/
  SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
  MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo
  133/132/131/130/129/128/127/126/125/124/123/
  122/121/120/119/118/117/116/115/114/113/112/
  111/110/109/108/107/106/105/104/103/102/101/
  100/99/98/97/96/95/94/93/92/91/85/86/90 en la
  misma corrida. Suite: 164 marcadores
  derivados, 163 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición 952
  ticks/s. Límites honestos: resolución gruesa
  real de 1 s sin microsegundos; la arena sigue
  acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos
  de verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m632-hora-pared-2026-12-26.log`.

- **grupos suplementarios estilo Linux**
  (M-633, marcador `CHASEOS_RUST_LINUX_GETGROUPS_OK`,
  versión de la ventanilla `0x000C006D`):
  cuadragésima quinta pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras
  hora de pared de M-632. Son `getgroups` (115) y
  `setgroups` (116): la lista de grupos
  suplementarios del proceso, que completa la
  identidad uid/gid 0 de M-570. Todo proceso nace
  sin grupos suplementarios, declarado: en Linux
  se heredan del padre y todavía no hay fork que
  herede. Capacidad de la casa: 32 grupos por
  proceso; pedir más da -22 EINVAL declarado (el
  Linux medido acepta hasta 65536). Medido con
  syscall cruda en el Linux real de desarrollo,
  donde el proceso nació con 0 grupos: getgroups
  con tamaño 0 devuelve la cuenta sin tocar el
  puntero, ni nulo ni malo; tamaño menor que la
  cuenta da -22 sin tocar el destino; tamaño
  negativo da -22; puntero malo con sitio de
  sobra da -14 EFAULT; el tamaño se trunca a int
  de 32 bits. setgroups guarda la lista tal cual,
  duplicados y orden incluidos; tamaño 0 limpia
  sin mirar el puntero, ni malo; tamaño negativo
  o mayor que 65536 da -22; puntero malo da -14;
  un gid -1 en la lista da -22 y no cambia nada.
  Diferencias declaradas de la casa, sin fingir:
  más de 32 grupos da -22 antes de mirar el
  puntero y sin proceso corriente getgroups
  devuelve 0 y setgroups -1 EPERM. La prueba es
  `init-grupos-suplementarios/grupos.c` compilado
  en cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `GRUPOS.ELF` de 13992 bytes,
  clusters 7100 a 7113, código 2077, datos 544,
  entrada 4987; desde anillo 3 verifica nacer sin
  grupos, la lista tal cual con duplicados, sitio
  corto y punteros malos como el Linux real, la
  capacidad 32 de la casa y la limpieza sin mirar,
  y sale 135 por `exit_group` con 24 llamadas y cs
  puerta `0x0043`, con códigos de fallo distintos
  585 a 592, y con HORA/DORMIR/RESOL/PADRE/UMASK/
  NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/
  BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 134/
  133/132/131/130/129/128/127/126/125/124/123/
  122/121/120/119/118/117/116/115/114/113/112/
  111/110/109/108/107/106/105/104/103/102/101/
  100/99/98/97/96/95/94/93/92/91/85/86/90 en la
  misma corrida. Suite: 165 marcadores derivados,
  164 exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 991 ticks/s.
  Límites honestos: sin sistema de usuarios
  todavía ningún permiso consulta la lista; la
  arena sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo
  el usable). Evidencia
  `evidencia/prueba-qemu-m633-grupos-suplementarios-2026-12-26.log`.

- **identidad guardada estilo Linux**
  (M-634, marcador `CHASEOS_RUST_LINUX_GETRESUID_OK`,
  versión de la ventanilla `0x000C006E`):
  cuadragésima sexta pieza de la capa mínima de
  llamadas Linux que el runtime Go espera, tras
  grupos suplementarios de M-633. Son `getresuid`
  (118) y `getresgid` (120): identidad real,
  efectiva y guardada del proceso. Sin sistema de
  usuarios todavía las tres son 0, coherentes con
  getuid/geteuid/getgid/getegid 0 de M-570,
  declarado sin fingir usuarios ni setuid. Medido
  con syscall cruda en el Linux real de desarrollo
  (uid/gid 0): devuelve 0 y escribe 0,0,0; puntero
  nulo o malo da -14 EFAULT; escribe en orden, así
  que si el segundo o el tercero es malo los
  anteriores ya quedaron escritos y los siguientes
  no se tocan; el mismo puntero tres veces vale;
  argumentos extra se ignoran. La prueba es
  `init-identidad-guardada/resid.c` compilado en
  cada corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `RESID.ELF` de 14000 bytes,
  clusters 7200 a 7213, código 1911, datos 240,
  entrada 4829; desde anillo 3 verifica 0,0,0 en
  uid y gid, nulos y malos -14 con escrituras
  previas en orden como el Linux real, alias y
  extra ignorados, y sale 136 por `exit_group` con
  11 llamadas y cs puerta `0x0043`, con códigos de
  fallo distintos 593 a 599, y con GRUPOS/HORA/
  DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
  MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
  MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 135/134/133/132/131/130/129/
  128/127/126/125/124/123/122/121/120/119/118/
  117/116/115/114/113/112/111/110/109/108/107/
  106/105/104/103/102/101/100/99/98/97/96/95/94/
  93/92/91/85/86/90 en la misma corrida. Suite:
  166 marcadores derivados, 165 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda
  medición 993 ticks/s. Límites honestos: no hay
  usuarios ni setuid/setgid todavía y ningún
  permiso consulta esta identidad; la arena sigue
  acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m634-identidad-guardada-2026-12-26.log`.

- **tiempo estilo Linux**
  (M-635, marcador `CHASEOS_RUST_LINUX_TIME_OK`,
  versión de la ventanilla `0x000C006F`):
  cuadragésima séptima pieza de la capa mínima de
  llamadas Linux, tras identidad guardada de
  M-634. Ajuste declarado: la corrida buscaba
  `gettid` (186), pero ya existía desde M-562 en
  el despachador (`39|186`, tid = pid sin hilos
  todavía) y probado en RELOJ/HILOS, así que la
  pieza real siguiente es `time` (201): segundos
  desde 1970 del mismo RTC que alimenta REALTIME
  y `gettimeofday`, con resolución declarada de
  1 s. Medido con syscall cruda en el Linux real
  de desarrollo: devuelve los segundos y escribe
  el mismo valor si el puntero no es nulo; nulo
  vale y solo devuelve; puntero malo da -14
  EFAULT; argumentos extra se ignoran; destino
  desalineado vale. Diferencia declarada: sin
  RTC que verifique devuelve -5 EIO, nunca una
  fecha inventada. La prueba es
  `init-tiempo/tiempo.c` compilado en cada
  corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `TIEMPO.ELF` de 14008
  bytes, clusters 7300 a 7313, código 1718,
  datos 264, entrada 4636; desde anillo 3
  verifica coherencia con REALTIME, nulo, malos
  -14, extra ignorados y desalineado como el
  Linux real, y sale 137 por `exit_group` con
  10 llamadas y cs puerta `0x0043`, con códigos
  de fallo distintos 600 a 606, y con RESID/
  GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/
  SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
  MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 136/135/134/133/132/131/130/129/128/
  127/126/125/124/123/122/121/120/119/118/117/
  116/115/114/113/112/111/110/109/108/107/106/
  105/104/103/102/101/100/99/98/97/96/95/94/93/
  92/91/85/86/90 en la misma corrida. Suite:
  167 marcadores derivados, 166 exigibles en
  QEMU y 1 exento ath9k de hardware real,
  segunda medición 973 ticks/s. Límites
  honestos: resolución gruesa de 1 s, sin hilos
  todavía (tid = pid, `clone` pendiente), la
  arena sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m635-tiempo-2026-12-26.log`.

- **directorio actual estilo Linux**
  (M-636, marcador `CHASEOS_RUST_LINUX_GETCWD_OK`,
  versión de la ventanilla `0x000C0070`):
  cuadragésima octava pieza de la capa mínima de
  llamadas Linux, tras tiempo de M-635.
  `getcwd` (79) devuelve la raíz `/` declarada,
  porque todavía no hay `chdir` ni namespace de
  archivos Linux montado; el directorio de
  trabajo de todo proceso es la raíz, coherente
  con `newfstatat`/`statx` que ya describen `/`
  y `.` como esa raíz (M-592). Medido con
  syscall cruda en el Linux real de desarrollo
  (cwd `/` y `/tmp`): devuelve la longitud con
  el NUL incluido (2 para `/`) y escribe la
  ruta con su NUL; tamaño menor que lo
  necesario da -34 ERANGE sin tocar el destino
  y manda sobre el puntero (nulo o malo con
  tamaño corto da -34, no -14); con tamaño
  suficiente puntero nulo o malo da -14
  EFAULT; el tamaño es de 64 bits sin truncar
  (negativo vale como enorme) y los argumentos
  extra se ignoran. La prueba es
  `init-directorio/cwd.c` compilado en cada
  corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `CWD.ELF` de 13952 bytes,
  clusters 7400 a 7413, código 1809, datos 240,
  entrada 4727; desde anillo 3 verifica normal,
  exacto, corto -34 intacto mandando sobre el
  puntero, nulo/malo -14, tamaño sin truncar,
  extra ignorados y desalineado como el Linux
  real, y sale 138 por `exit_group` con 13
  llamadas y cs puerta `0x0043`, con códigos de
  fallo distintos 607 a 613, y con TIEMPO/
  RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/
  NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/
  BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 137/136/135/134/133/132/131/130/129/
  128/127/126/125/124/123/122/121/120/119/118/
  117/116/115/114/113/112/111/110/109/108/107/
  106/105/104/103/102/101/100/99/98/97/96/95/
  94/93/92/91/85/86/90 en la misma corrida.
  Suite: 168 marcadores derivados, 167
  exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 1003
  ticks/s. Límites honestos: sin `chdir`/
  `fchdir` todavía la ruta siempre es `/`, la
  arena sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m636-directorio-2026-12-26.log`.

- **cambiar de directorio estilo Linux**
  (M-637, marcador `CHASEOS_RUST_LINUX_CHDIR_OK`,
  versión de la ventanilla `0x000C0071`):
  cuadragésima novena pieza de la capa mínima de
  llamadas Linux, tras directorio actual de
  M-636. `chdir` (80) acepta solo las rutas que
  resuelven a la raíz `/` declarada (componentes
  `.` y `..` y barras en cualquier combinación:
  `/`, `.`, `..`, `//`, `/.`, `/..`, `./`, `../`
  y mezclas), porque todavía no hay namespace de
  archivos Linux montado ni directorios reales
  salvo esa raíz, coherente con `getcwd` (79) de
  M-636 y con `newfstatat`/`statx` que ya
  describen `/` y `.` como esa raíz (M-592). Sin
  fingir directorios que no existen: cualquier
  otro nombre da -2 ENOENT. Medido con syscall
  cruda en el Linux real de desarrollo (cwd `/`
  y `/tmp`): las rutas a la raíz dan 0 y el cwd
  queda en `/`; cadena vacía -2 ENOENT; nombre
  que no existe -2 ENOENT; ruta a archivo
  regular (`/etc/hosts`) -20 ENOTDIR en el Linux
  real, aquí -2 declarado porque no hay archivos
  en el namespace; puntero nulo o malo -14
  EFAULT; componente de más de 255 bytes -36
  ENAMETOOLONG y ruta total de 4096 bytes o más
  -36, con 4095 válida si resuelve; el primer
  componente que falla decide entre -2 y -36; los
  argumentos extra se ignoran. La prueba es
  `init-directorio/chdir.c` compilado en cada
  corrida con `cc -nostdlib -pie
  --hash-style=sysv`: `CHDIR.ELF` de 14328 bytes,
  clusters 7500 a 7513, código 2383, datos 4648,
  entrada 4858; desde anillo 3 verifica rutas a
  la raíz con `getcwd` siguiendo en `/`, vacía y
  ausentes -2, nulo/malo -14, componente y ruta
  larga -36 con 4095 válida, extra ignorados
  como el Linux real, y sale 139 por
  `exit_group` con 30 llamadas y cs puerta
  `0x0043`, con códigos de fallo distintos 614 a
  620, y con CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
  RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
  RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
  FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
  VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
  SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
  TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 138/137/136/135/134/133/132/131/130/
  129/128/127/126/125/124/123/122/121/120/119/
  118/117/116/115/114/113/112/111/110/109/108/
  107/106/105/104/103/102/101/100/99/98/97/96/
  95/94/93/92/91/85/86/90 en la misma corrida.
  Suite: 169 marcadores derivados, 168
  exigibles en QEMU y 1 exento ath9k de
  hardware real, segunda medición 988
  ticks/s. Límites honestos: sin `fchdir`
  todavía el cwd siempre es la raíz, sin
  permisos ni usuarios, la arena sigue acotada
  tras la imagen y el runtime Go todavía no
  corre encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m637-chdir-2026-12-26.log`.

- **abrir directorio raíz estilo Linux**
  (M-639, marcador `CHASEOS_RUST_LINUX_OPENAT_OK`,
  versión de la ventanilla `0x000C0072`):
  quincuagésima pieza de la capa mínima de
  llamadas Linux, tras cambiar de directorio de
  M-637. `open` (2), `openat` (257) y `fchdir`
  (81) sobre la única raíz `/` declarada, sin
  namespace de archivos montado todavía,
  coherente con `getcwd`/`chdir` (M-636/M-637) y
  `newfstatat`/`statx` (M-592): el descriptor
  nuevo es una de 12 instancias por proceso
  (descripciones 4 a 15 de la tabla de M-575)
  con sus banderas de apertura y su posición.
  Medido con syscall cruda en el Linux real:
  `open("/")` y `openat(AT_FDCWD,".")` dan fd
  de directorio con `fstat` 040755, `read` -21
  EISDIR, `write` -9 EBADF, `lseek`
  SEEK_SET/CUR vale y SEEK_END -22, `fchdir` 0;
  O_WRONLY, O_RDWR, O_CREAT y O_TRUNC sobre
  directorio -21, O_CREAT|O_EXCL -17 EEXIST,
  O_DIRECT -22 EINVAL; ausente o vacía -2
  ENOENT, nula -14 EFAULT; `openat` relativo
  con dirfd malo -9 EBADF, con dirfd que no es
  directorio -20 ENOTDIR, absoluto ignora el
  dirfd; `fchdir` sobre consola -20 y sobre fd
  malo -9; O_PATH abre sin acceso (`read`,
  `write` y `lseek` -9) pero `fchdir` vale;
  F_GETFL trae O_LARGEFILE más las banderas
  guardadas sin O_CLOEXEC, que vive en
  FD_CLOEXEC. La prueba es
  `init-directorio/abrir.c`: `ABRIR.ELF` de
  14208 bytes, clusters 7600 a 7613, código
  2309, datos 480, entrada 5195; desde anillo 3
  verifica todo eso y sale 140 por
  `exit_group` con 40 llamadas y cs puerta
  `0x0043`, códigos de fallo 621 a 628, con
  CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
  RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
  RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
  FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
  FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 139/138/137/136/135/
  134/133/132/131/130/129/128/127/126/125/124/
  123/122/121/120/119/118/117/116/115/114/113/
  112/111/110/109/108/107/106/105/104/103/102/
  101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida; la prueba SYSCALL de
  M-549 se actualizó porque `open` ya existe
  (nulo da -14, no -38). Suite: 170 marcadores
  derivados, 169 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición
  1001 ticks/s. Límites honestos: solo la raíz
  existe y ningún nombre más resuelve, sin
  `getdents` todavía, sin permisos ni usuarios,
  la arena sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m639-abrir-2026-12-26.log`.

- **listar directorio raíz estilo Linux**
  (M-640, marcador `CHASEOS_RUST_LINUX_GETDENTS_CLASICO_OK`,
  versión de la ventanilla `0x000C0073`):
  quincuagésima primera pieza de la capa mínima
  de llamadas Linux, tras abrir directorio de
  M-639. `getdents64` (217) sobre el descriptor
  de la única raíz `/` declarada, sin namespace
  de archivos montado todavía: la raíz solo
  contiene `.` y `..`, ambas tipo directorio
  (4) con inodo 1, porque la raíz es su propio
  padre, sin fingir archivos. Medido con syscall
  cruda en el Linux real sobre directorio vacío:
  dos entradas `linux_dirent64` de 24 bytes
  cada una (48 en total), `d_off` 1 tras `.` y
  2147483647 tras `..`, la siguiente llamada da
  0, `lseek` a 0 rebobina, un buffer de 24 a 47
  da solo la primera y deja la posición en 1,
  buffer menor de 24 o cuenta negativa -22
  EINVAL sin mover la posición, fd malo -9
  EBADF, fd que no es directorio -20 ENOTDIR,
  O_PATH -9 y buffer nulo -14 EFAULT sin mover
  la posición; el descriptor duplicado comparte
  la posición. La prueba es
  `init-directorio/listar.c`: `LISTA.ELF` de
  14248 bytes, clusters 7700 a 7713; desde
  anillo 3 verifica todo eso y sale 141 por
  `exit_group`, códigos de fallo 629 a 636, con
  ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/
  DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
  FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
  FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
  GOPIE intactos saliendo 140/139/138/137/136/
  135/134/133/132/131/130/129/128/127/126/125/
  124/123/122/121/120/119/118/117/116/115/114/
  113/112/111/110/109/108/107/106/105/104/103/
  102/101/100/99/98/97/96/95/94/93/92/91/85/
  86/90 en la misma corrida. Suite: 171
  marcadores derivados, 170 exigibles en QEMU
  y 1 exento ath9k de hardware real, segunda
  medición 922 ticks/s. Límites honestos: solo
  la raíz y sus dos entradas, sin permisos ni
  usuarios, la arena sigue acotada tras la
  imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m640-listar-2026-12-26.log`.

- **acceso a la raíz estilo Linux**
  (M-642, marcador `CHASEOS_RUST_LINUX_ACCESS_OK`,
  versión de la ventanilla `0x000C0074`):
  quincuagésima segunda pieza de la capa mínima
  de llamadas Linux, tras listar directorio de
  M-640. `access` (21) y `faccessat` (269)
  sobre la única raíz `/` declarada, sin
  namespace de archivos montado todavía y sin
  fingir archivos: la raíz existe con modo
  040755 y dueño 0, así que F_OK, R_OK, W_OK y
  X_OK dan 0. Medido con syscall cruda en el
  Linux real: modo con bits fuera de 7 (8, -1)
  -22 EINVAL antes de mirar la ruta o el
  dirfd, truncado a int de 32 bits; ruta vacía
  o ausente -2 ENOENT, nula o mala -14 EFAULT;
  `faccessat` relativo con dirfd malo -9
  EBADF, con consola -20 ENOTDIR, absoluto
  ignora el dirfd, vacía da -2 antes que el
  dirfd y las banderas se ignoran (0x100,
  0x200, 0x400 y -1 dan 0 sobre la raíz). La
  prueba es `init-directorio/acceso.c`:
  `ACCESO.ELF` de 13856 bytes, clusters 7800 a
  7813; desde anillo 3 verifica todo eso y
  sale 142 por `exit_group`, códigos de fallo
  637 a 644, con LISTA/ABRIR/CHDIR/CWD/TIEMPO/
  RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/
  NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/
  BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 141/140/139/138/137/136/135/134/
  133/132/131/130/129/128/127/126/125/124/123/
  122/121/120/119/118/117/116/115/114/113/112/
  111/110/109/108/107/106/105/104/103/102/101/
  100/99/98/97/96/95/94/93/92/91/85/86/90 en
  la misma corrida. Suite: 172 marcadores
  derivados, 171 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición
  977 ticks/s. Límites honestos: solo la raíz
  resuelve, sin permisos ni usuarios todavía,
  la arena sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque le
  falta `clone`/hilos de verdad y una arena
  mayor; sin WiFi real todavía (ChaseOS Debian
  sigue siendo el usable). Evidencia
  `evidencia/prueba-qemu-m642-acceso-2026-12-26.log`.

- **sistema de archivos de la raíz estilo Linux**
  (M-643, marcador `CHASEOS_RUST_LINUX_STATFS_OK`,
  versión de la ventanilla `0x000C0075`):
  quincuagésima tercera pieza de la capa mínima
  de llamadas Linux, tras acceso de M-642.
  `statfs` (137) y `fstatfs` (138) sobre la
  única raíz `/` declarada, sin namespace de
  archivos montado todavía: se declara un
  sistema pseudo en memoria tipo ramfs (tipo
  0x858458f6), bloque y fragmento de 4096,
  conteos de bloques e inodos en 0 como el
  proc medido (sin fingir capacidad), fsid
  1,0, nombre máximo 255 (el límite de
  componente del resolvedor de M-637),
  banderas y reserva en 0. Medido con syscall
  cruda en el Linux real: ruta vacía o ausente
  -2 ENOENT, nula o mala -14 EFAULT, destino
  nulo o malo -14, ausente con destino malo
  da -2 (la ruta manda), descriptor malo -9
  EBADF y manda sobre el destino, descriptor
  O_PATH y consola valen, el descriptor se
  trunca a int de 32 bits, los argumentos
  extra se ignoran y un error no toca el
  destino. La prueba es
  `init-directorio/statfs.c`: `STATFS.ELF` de
  13896 bytes, clusters 7900 a 7913; desde
  anillo 3 verifica todo eso y sale 143 por
  `exit_group`, códigos de fallo 645 a 652,
  con ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/
  RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/
  NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/
  BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
  POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
  IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 142/141/140/139/138/137/136/135/
  134/133/132/131/130/129/128/127/126/125/124/
  123/122/121/120/119/118/117/116/115/114/113/
  112/111/110/109/108/107/106/105/104/103/102/
  101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 173 marcadores
  derivados, 172 exigibles en QEMU y 1 exento
  ath9k de hardware real, segunda medición
  978 ticks/s. Límites honestos: solo la
  raíz resuelve y todo descriptor válido
  describe ese mismo sistema declarado, sin
  permisos ni usuarios todavía, la arena sigue
  acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m643-statfs-2026-12-26.log`.

- **enlace simbólico de la raíz estilo Linux**
  (M-645, marcador `CHASEOS_RUST_LINUX_READLINK_OK`,
  versión de la ventanilla `0x000C0076`):
  quincuagésima cuarta pieza de la capa mínima
  de llamadas Linux, tras statfs de M-643.
  `readlink` (89) y `readlinkat` (267) sobre la
  única raíz `/` declarada, sin namespace de
  archivos montado todavía: la raíz es un
  directorio, no un enlace simbólico, así que
  preguntar su destino da -22 EINVAL sin fingir
  ningún destino. Medido con syscall cruda en
  el Linux real: `/`, `.`, `..` y `//` dan -22
  con búfer válido, nulo o malo y tamaño 0 o
  negativo (el no-enlace manda sobre el búfer),
  vacía o ausente -2 ENOENT, nula o mala -14
  EFAULT, ausente con búfer malo da -2, dirfd
  malo relativo -9 EBADF incluso con ruta
  vacía, absoluto ignora el dirfd, consola
  relativa -20 ENOTDIR pero con vacía -2,
  dirfd de directorio y O_PATH valen, el dirfd
  se trunca a int de 32 bits, los argumentos
  extra se ignoran y un error no toca el búfer.
  La prueba es `init-directorio/enlace.c`:
  `ENLACE.ELF` de 13856 bytes, clusters 8000 a
  8013; desde anillo 3 verifica todo eso y sale
  144 por `exit_group`, códigos de fallo 653 a
  660, con STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/
  TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/
  UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
  MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
  SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
  AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
  SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 143/142/141/140/139/138/137/136/135/
  134/133/132/131/130/129/128/127/126/125/124/
  123/122/121/120/119/118/117/116/115/114/113/
  112/111/110/109/108/107/106/105/104/103/102/
  101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 174 marcadores
  derivados, 173 exigibles en QEMU y 1 exento
  ath9k de hardware real, medición 1007
  ticks/s. Límites honestos: solo la raíz
  resuelve y no hay enlaces todavía, sin
  permisos ni usuarios todavía, la arena sigue
  acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m645-enlace-2026-12-26.log`.

- **permisos de la raíz estilo Linux**
  (M-646, marcador `CHASEOS_RUST_LINUX_CHMOD_OK`,
  versión de la ventanilla `0x000C0077`):
  quincuagésima quinta pieza de la capa mínima
  de llamadas Linux, tras enlace de M-645.
  `chmod` (90), `fchmod` (91) y `fchmodat`
  (268) sobre la única raíz `/` declarada, sin
  namespace de archivos montado todavía: el
  modo vive en estado del kernel (nace 0755),
  `stat`/`statx` lo describen como
  040000|modo y `access` da 0 para R/W/X
  incluso con modo 0000, como el Linux medido
  con uid 0, sin fingir un modelo de permisos
  ni usuarios. Medido con syscall cruda en el
  Linux real sobre directorio temporal propio:
  el modo se trunca a `mode_t` de 32 bits y se
  enmascara a 07777 sin error jamás (010000 da
  0000, -1 y 0777777 dan 07777, el tipo
  incluido se descarta y setuid/setgid/sticky
  se guardan), ruta vacía o ausente -2 ENOENT,
  nula o mala -14 EFAULT; `fchmod` sobre
  directorio cambia la raíz y sobre consola
  cambia su modo visible en `fstat`, descriptor
  malo u O_PATH -9 EBADF, el descriptor se
  trunca a int y otro descriptor válido da -95
  EOPNOTSUPP declarado; `fchmodat` ignora las
  banderas enteras en la llamada cruda (0x100
  AT_SYMLINK_NOFOLLOW, 0x200, 0x400, 1, 0x1000
  y -1 dan 0, y vacía con 0x1000 sigue -2),
  dirfd malo relativo -9 pero vacía -2 antes
  que el dirfd, consola relativa -20 ENOTDIR
  pero vacía -2, absoluto ignora el dirfd,
  dirfd de directorio y O_PATH valen, el dirfd
  se trunca a int y los argumentos extra se
  ignoran. La prueba es
  `init-directorio/permisos.c`: `CHMOD.ELF` de
  14040 bytes, clusters 8100 a 8113; corre el
  último, desde anillo 3 verifica todo eso,
  restaura 040755 y consola 020600 y sale 145
  por `exit_group`, códigos de fallo 661 a
  668, con ENLACE/STATFS/ACCESO/LISTA/ABRIR/
  CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
  RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
  RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
  FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
  MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/
  TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
  RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
  INITPIE/GOPIE intactos saliendo 144/143/
  142/141/140/139/138/137/136/135/134/133/
  132/131/130/129/128/127/126/125/124/123/
  122/121/120/119/118/117/116/115/114/113/
  112/111/110/109/108/107/106/105/104/103/
  102/101/100/99/98/97/96/95/94/93/92/91/
  85/86/90 en la misma corrida. Suite: 175
  marcadores derivados, 174 exigibles en QEMU
  y 1 exento ath9k de hardware real, medición
  1004 ticks/s. Límites honestos: solo la
  raíz y la consola guardan modo, sin usuarios
  ni persistencia entre arranques, la arena
  sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m646-chmod-2026-12-26.log`.

- **dueño de la raíz estilo Linux**
  (M-647, marcador `CHASEOS_RUST_LINUX_CHOWN_OK`,
  versión de la ventanilla `0x000C0078`):
  quincuagésima sexta pieza de la capa mínima
  de llamadas Linux, tras permisos de M-646.
  `chown` (92), `fchown` (93), `lchown` (94) y
  `fchownat` (260) sobre la única raíz `/`
  declarada, sin namespace de archivos montado
  todavía: el dueño vive en estado del kernel
  (nace 0/0), `stat`/`statx` lo describen y la
  consola declarada guarda el suyo (nace 0/0,
  visible en `fstat`), sin fingir usuarios (la
  identidad del proceso sigue 0). Medido con
  syscall cruda en el Linux real sobre
  directorio temporal propio: uid/gid se
  truncan a 32 bits, -1 no cambia ese lado, -2
  da -22 EINVAL sin cambio parcial y manda
  después de resolver ruta o descriptor
  (ausente o vacía con -2 da -2, nula -14,
  descriptor malo u O_PATH con -2 da -9),
  vacía o ausente -2 ENOENT, nula o mala -14
  EFAULT; `chown` con modo 047777 no limpia
  setuid/setgid/sticky en el Linux medido con
  uid 0; `lchown` sobre la raíz, que no es
  enlace, actúa igual que `chown`; `fchown`
  sobre directorio cambia la raíz y sobre
  consola cambia su dueño, descriptor malo u
  O_PATH -9 EBADF, el descriptor se trunca a
  int y otro descriptor válido da -95
  EOPNOTSUPP declarado; `fchownat` valida las
  banderas primero (solo 0x100
  AT_SYMLINK_NOFOLLOW y 0x1000 AT_EMPTY_PATH,
  truncadas a int; otra da -22 incluso con
  ruta nula, ausente o dirfd malo), vacía con
  0x1000 actúa sobre el propio dirfd
  (AT_FDCWD es la raíz, directorio y O_PATH
  valen, consola cambia su dueño, malo -9),
  vacía sin 0x1000 da -2 incluso con dirfd
  malo, dirfd malo relativo -9, consola
  relativa -20 ENOTDIR pero vacía -2, absoluto
  ignora el dirfd, el dirfd se trunca a int y
  los argumentos extra se ignoran. La prueba
  es `init-directorio/dueno.c`: `CHOWN.ELF` de
  14040 bytes, clusters 8200 a 8213; corre el
  último, desde anillo 3 verifica todo eso,
  restaura 0/0 en raíz y consola y sale 146
  por `exit_group`, códigos de fallo 669 a
  677, con CHMOD/ENLACE/STATFS/ACCESO/LISTA/
  ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/
  DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
  GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
  SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/
  STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
  EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
  AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 145/144/143/142/141/140/139/138/
  137/136/135/134/133/132/131/130/129/128/
  127/126/125/124/123/122/121/120/119/118/
  117/116/115/114/113/112/111/110/109/108/
  107/106/105/104/103/102/101/100/99/98/97/
  96/95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 176 marcadores derivados,
  175 exigibles en QEMU y 1 exento ath9k de
  hardware real, medición 995 ticks/s. Límites
  honestos: solo la raíz y la consola guardan
  dueño, sin usuarios ni persistencia entre
  arranques, la arena sigue acotada tras la
  imagen y el runtime Go todavía no corre
  encima porque le falta `clone`/hilos de
  verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m647-chown-2026-12-26.log`.

- **tiempos de la raíz estilo Linux**
  (M-653, marcador `CHASEOS_RUST_LINUX_UTIMENS_OK`,
  versión de la ventanilla `0x000C0079`):
  quincuagésima séptima pieza de la capa mínima
  de llamadas Linux, tras dueño de M-647.
  `utimes` (235), `futimesat` (261) y
  `utimensat` (280) sobre la única raíz `/`
  declarada, sin namespace de archivos montado
  todavía: atime/mtime viven en estado del
  kernel, `stat`/`statx` los describen con
  sec+nsec y la consola declarada guarda los
  suyos (visible en `fstat`); antes de fijarlos
  `stat` sigue describiendo el nacimiento como
  hasta ahora, fijar sec 0 explícito se ve 0 y
  ctime queda nacimiento, declarado. Medido con
  syscall cruda en el Linux real sobre
  directorio temporal propio: `utimensat`
  guarda sec+nsec exactos, UTIME_OMIT no toca
  ese lado e ignora su sec, UTIME_NOW y times
  nulo ponen ahora (aquí segundos RTC con
  resolución declarada de 1 s, nsec 0), nsec
  1000000000, -1 u OMIT+2 dan -22 EINVAL sin
  cambio parcial y se validan después de
  resolver ruta o dirfd, sec negativo se
  guarda, vacía sin EMPTY_PATH -2 ENOENT
  incluso con dirfd malo, vacía con 0x1000
  actúa sobre el propio dirfd (AT_FDCWD es la
  raíz, directorio y O_PATH valen, consola
  guarda sus tiempos, malo -9), ausente -2,
  nula o mala -14 EFAULT, puntero de tiempos
  malo -14 y manda antes que ruta ausente,
  nula o dirfd malo, banderas solo 0x100
  AT_SYMLINK_NOFOLLOW y 0x1000 AT_EMPTY_PATH
  truncadas a int y otra -22 manda primero
  incluso con ruta nula o ausente, dirfd malo
  relativo -9, consola relativa -20 ENOTDIR,
  absoluto ignora el dirfd, dirfd truncado a
  int y argumentos extra ignorados, otro
  descriptor válido -95 EOPNOTSUPP declarado;
  `utimes` lleva timeval[2] y usec se guarda
  como nsec=usec*1000, nulo es ahora, usec
  1000000 o -1 da -22 sin parcial y manda antes
  que la ruta, puntero malo -14 también antes,
  vacía o ausente -2 y nula -14 con tiempos
  válidos; `futimesat` igual con dirfd pero la
  vacía siempre da -2 sin EMPTY_PATH, usec
  malo -22 manda antes que dirfd y ruta, nulo
  es ahora, relativo a directorio vale,
  consola relativa -20 y absoluto ignora el
  dirfd. La prueba es
  `init-directorio/tiempos.c`: `TIEMPOS.ELF` de
  18120 bytes, clusters 8214 a 8231; corre el
  último, desde anillo 3 verifica todo eso,
  restaura raíz y consola a 0/0 fijo y sale 147
  por `exit_group`, códigos de fallo 678 a
  687, con CHOWN/CHMOD/ENLACE/STATFS/ACCESO/
  LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/
  HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/
  PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
  ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/
  PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
  AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 146/145/144/143/142/141/140/139/
  138/137/136/135/134/133/132/131/130/129/
  128/127/126/125/124/123/122/121/120/119/
  118/117/116/115/114/113/112/111/110/109/
  108/107/106/105/104/103/102/101/100/99/98/
  97/96/95/94/93/92/91/85/86/90 en la misma
  corrida. Suite: 177 marcadores derivados,
  176 exigibles en QEMU y 1 exento ath9k de
  hardware real, medición 992 ticks/s.
  Límites honestos: solo la raíz y la consola
  guardan tiempos, ahora con resolución RTC de
  1 s y nsec 0, ctime nacimiento, sin
  persistencia entre arranques, la arena sigue
  acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m653-tiempos-2026-12-26.log`.

- **truncar por ruta estilo Linux**
  (M-659, marcador `CHASEOS_RUST_LINUX_TRUNCATE_OK`,
  versión de la ventanilla `0x000C007A`):
  quincuagésima octava pieza de la capa mínima
  de llamadas Linux, tras tiempos de M-653.
  `truncate` (76) por ruta, complemento de
  `ftruncate` (77) ya existente sobre el
  memfd, sobre la única raíz `/` declarada,
  sin namespace de archivos montado todavía.
  La raíz es un directorio, así que no hay
  éxito que fingir: todo lo que resuelve a la
  raíz da -21 EISDIR, como el Linux real.
  Medido con syscall cruda en el Linux real
  sobre directorio temporal propio (uid 0):
  directorio con longitud 0, 5 o enorme
  (2^62) da -21 EISDIR, también `.`, `..`,
  enlace a directorio y directorio con barra
  final; archivo regular de contraste acepta
  5, 0, 100, 2^62 y 2^63-1 con éxito y tamaño
  exacto (aquí no hay archivo regular por
  ruta todavía, declarado); longitud negativa
  da -22 EINVAL y manda primero, antes de
  resolver la ruta (directorio, vacía,
  ausente, nula, mala y no-directorio con -1
  dan todos -22); vacía o ausente -2 ENOENT,
  nula o mala -14 EFAULT, fifo y /dev/null
  -22, componente de más de 255 -36
  ENAMETOOLONG, archivo con barra final o
  como componente -20 ENOTDIR (aquí sin
  archivo por ruta, lo ausente sigue -2
  declarado) y argumentos extra ignorados.
  La prueba es `init-directorio/truncar.c`:
  `TRUNCAR.ELF` de 13984 bytes, clusters 8254
  a 8267; corre el último, desde anillo 3
  verifica todo eso sin mover estado y sale
  148 por `exit_group`, códigos de fallo 688
  a 694, con TIEMPOS/CHOWN/CHMOD/ENLACE/
  STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/
  RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/
  NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
  MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
  PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
  SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/
  LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
  TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 147/146/145/144/143/142/
  141/140/139/138/137/136/135/134/133/132/
  131/130/129/128/127/126/125/124/123/122/
  121/120/119/118/117/116/115/114/113/112/
  111/110/109/108/107/106/105/104/103/102/
  101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 178 marcadores
  derivados, 177 exigibles en QEMU y 1 exento
  ath9k de hardware real, medición 997
  ticks/s. Límites honestos: solo la raíz
  resuelve y es directorio, así que
  `truncate` nunca tiene éxito por ruta
  todavía; el único archivo regular sigue
  siendo el memfd por `ftruncate`, sin
  persistencia entre arranques, la arena
  sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m659-truncar-2026-12-26.log`.

- **borrado de la raíz estilo Linux**
  (M-662, marcador `CHASEOS_RUST_LINUX_UNLINK_OK`,
  versión de la ventanilla `0x000C007B`):
  quincuagésima novena pieza de la capa mínima
  de llamadas Linux, tras truncar de M-659.
  `rmdir` (84), `unlink` (87) y `unlinkat`
  (263) sobre la única raíz `/` declarada,
  sin namespace de archivos montado todavía:
  la raíz es el único directorio y no hay
  nada que borrar sin fingir, así que ninguna
  de las tres tiene éxito todavía. Medido con
  syscall cruda en el Linux real sobre
  directorio temporal propio (uid 0): `unlink`
  de directorio da -21 EISDIR por `/`, `.`,
  `..`, `//`, `/./`, `/../` y barra final, y
  un enlace a directorio sí se borra (aquí no
  hay enlaces todavía, declarado); `rmdir`
  distingue la forma del último componente:
  solo barras (`/`, `//`) da -16 EBUSY, `.`
  al final (`.`, `/.`, `./`, `./.`) da -22
  EINVAL y `..` al final (`..`, `/..`, `../`,
  `./..`) da -39 ENOTEMPTY, también con dirfd
  de directorio en `unlinkat` con
  AT_REMOVEDIR; directorio vacío real sí se
  borra y archivo regular sí se borra con
  `unlink` (aquí no hay ninguno por ruta,
  declarado); vacía o ausente -2 ENOENT, nula
  o mala -14 EFAULT, componente de más de 255
  -36 ENAMETOOLONG, archivo como componente o
  con barra final -20 ENOTDIR (aquí lo ausente
  sigue -2 declarado) y argumentos extra
  ignorados. `unlinkat`: banderas truncadas a
  int, solo 0x200 AT_REMOVEDIR vale y otra da
  -22 mandando primero incluso con ruta nula
  o ausente; dirfd malo relativo -9 EBADF
  pero vacía -2 antes que el dirfd, absoluto
  ignora el dirfd, nula -14 antes que el
  dirfd, consola relativa -20 ENOTDIR, dirfd
  de directorio y O_PATH valen y el dirfd se
  trunca a int. La prueba es
  `init-directorio/borrar.c`: `BORRAR.ELF` de
  13984 bytes, clusters 8294 a 8307; corre el
  último, desde anillo 3 verifica todo eso sin
  mover estado y sale 149 por `exit_group`,
  códigos de fallo 695 a 703, con TRUNCAR/
  TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/
  LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/
  HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/
  PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
  ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/
  PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
  AUXV/INITELF/INITPIE/GOPIE intactos
  saliendo 148/147/146/145/144/143/142/141/
  140/139/138/137/136/135/134/133/132/131/
  130/129/128/127/126/125/124/123/122/121/
  120/119/118/117/116/115/114/113/112/111/
  110/109/108/107/106/105/104/103/102/101/
  100/99/98/97/96/95/94/93/92/91/85/86/90 en
  la misma corrida. Suite: 179 marcadores
  derivados, 178 exigibles en QEMU y 1 exento
  ath9k de hardware real, medición 995
  ticks/s. Límites honestos: solo la raíz
  resuelve y es directorio, así que el
  borrado nunca tiene éxito por ruta todavía,
  sin persistencia entre arranques, la arena
  sigue acotada tras la imagen y el runtime
  Go todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor;
  sin WiFi real todavía (ChaseOS Debian sigue
  siendo el usable). Evidencia
  `evidencia/prueba-qemu-m662-borrar-2026-12-26.log`.
- **creación de directorio de la raíz estilo Linux**
  (M-663, marcador `CHASEOS_RUST_LINUX_MKDIR_OK`,
  versión de la ventanilla `0x000C007C`):
  sexagésima pieza de la capa mínima de
  llamadas Linux, tras el borrado de M-662.
  `mkdir` (83) y `mkdirat` (258) sobre la
  única raíz `/` declarada, sin namespace de
  archivos montado todavía: todo lo que
  resuelve a la raíz ya existe y da -17
  EEXIST, y no hay directorio nuevo que
  crear sin fingir. Medido con syscall cruda
  en el Linux real sobre directorio temporal
  propio (uid 0): `mkdir` de existente da
  -17 EEXIST por `/`, `.`, `..`, `//`,
  `/./`, `/../`, `./`, `../` y barra final,
  también sobre archivo regular y enlace a
  directorio, y el modo se ignora si ya
  existe (0, 0777, 0107777, -1 y enorme dan
  todos -17); directorio nuevo real sí se
  crea con modo & ~umask (0777 con umask 022
  queda 0755, con umask 077 queda 0700, modo
  0 queda 0, -1 y 0107777 quedan 01755 con
  umask 022: el sticky se guarda y
  setuid/setgid se quitan), aquí sin
  namespace no hay éxito que fingir,
  declarado; vacía o ausente -2 ENOENT, nula
  o mala -14 EFAULT, componente de más de
  255 -36 ENAMETOOLONG (255 exactos sí se
  crea en el real), archivo como componente
  -20 ENOTDIR y archivo con barra final -17
  (aquí lo ausente sigue -2 declarado) y
  argumentos extra ignorados. `mkdirat`:
  dirfd malo relativo -9 EBADF (también con
  componente largo: el dirfd manda sobre el
  -36), pero vacía -2 antes que el dirfd,
  absoluto ignora el dirfd, nula o mala -14
  antes, consola relativa -20 ENOTDIR,
  dirfd de directorio y O_PATH valen y el
  dirfd se trunca a int. La prueba es
  `init-directorio/crear.c`: `CREAR.ELF` de
  13984 bytes, clusters 8334 a 8347; corre
  el último, desde anillo 3 verifica todo
  eso sin mover estado y sale 150 por
  `exit_group`, códigos de fallo 704 a 710,
  con BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/
  ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/
  CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/
  PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/
  MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
  FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/
  TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
  SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
  MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo 149/148/147/146/145/144/
  143/142/141/140/139/138/137/136/135/134/
  133/132/131/130/129/128/127/126/125/124/
  123/122/121/120/119/118/117/116/115/114/
  113/112/111/110/109/108/107/106/105/104/
  103/102/101/100/99/98/97/96/95/94/93/92/
  91/85/86/90 en la misma corrida. Suite:
  180 marcadores derivados, 179 exigibles en
  QEMU y 1 exento ath9k de hardware real,
  medición 1001 ticks/s. Límites honestos:
  solo la raíz resuelve y ya existe, así que
  la creación nunca tiene éxito por ruta
  todavía, sin persistencia entre arranques,
  la arena sigue acotada tras la imagen y el
  runtime Go todavía no corre encima porque
  le falta `clone`/hilos de verdad y una
  arena mayor; sin WiFi real todavía
  (ChaseOS Debian sigue siendo el usable).
  Evidencia
  `evidencia/prueba-qemu-m663-crear-2026-12-26.log`.
- **renombrar la raíz estilo Linux**
  (M-666, marcador `CHASEOS_RUST_LINUX_RENAME_OK`,
  versión de la ventanilla `0x000C007D`):
  sexagésima primera pieza de la capa mínima de
  llamadas Linux, tras la creación de directorio
  de M-663. `rename` (82), `renameat` (264) y
  `renameat2` (316) sobre la única raíz `/`
  declarada, sin namespace de archivos montado
  todavía: la raíz no se puede mover ni ser
  destino y da -16 EBUSY, y no hay nombre nuevo
  que crear sin fingir. Medido con syscall cruda
  en el Linux real sobre directorio temporal
  propio (uid 0): renombrar `.` o `..` a
  cualquier cosa da -16 EBUSY y también cualquier
  cosa a `.` o `..`; `/` a `/` da -16 y `/` a
  otro nombre -18 EXDEV en el real (cruce de
  montaje; aquí una sola raíz sin otro montaje,
  se declara -16 para todo lo que resuelve a la
  raíz); directorio o archivo real sí se
  renombra, sobre directorio vacío o archivo se
  reemplaza, directorio sobre archivo -20
  ENOTDIR, archivo sobre directorio -21 EISDIR y
  el enlace se mueve como enlace, aquí sin
  namespace no hay éxito que fingir, declarado;
  vacía o ausente -2 ENOENT, nula o mala -14
  EFAULT mandando sobre el ocupado, componente
  de más de 255 -36 ENAMETOOLONG (255 exactos sí
  vale en el real), archivo como componente -20
  ENOTDIR (aquí lo ausente sigue -2 declarado) y
  argumentos extra ignorados. Orden medido:
  banderas de `renameat2` primero, luego ruta
  vieja (vacía -2 y nula -14 antes que su
  dirfd), su dirfd, ruta nueva y su dirfd; si
  cualquiera de las dos resuelve a la raíz, -16
  manda sobre el error de la otra, y entre
  ausente y largo manda la vieja. `renameat`:
  dirfd malo relativo -9 EBADF (también con
  componente largo), absoluto ignora el dirfd,
  consola relativa -20 ENOTDIR, dirfd de
  directorio y O_PATH valen y el dirfd se trunca
  a int. `renameat2`: banderas truncadas a u32,
  válidas 0, 1 NOREPLACE, 2 EXCHANGE, 4 WHITEOUT
  y 5 NOREPLACE+WHITEOUT; 3, 6, 7, 8 y -1 dan
  -22 EINVAL mandando primero incluso con ruta
  nula, vacía o dirfd malo, y con banderas
  válidas la raíz sigue -16. La prueba es
  `init-directorio/renombrar.c`: `RENOMBR.ELF`
  de 13992 bytes, clusters 8374 a 8387; corre el
  último, desde anillo 3 verifica todo eso sin
  mover estado y sale 151 por `exit_group`,
  códigos de fallo 711 a 717, con CREAR/BORRAR/
  TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/
  ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/
  GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/
  SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
  MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
  PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
  EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
  HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
  INITELF/INITPIE/GOPIE intactos saliendo 150/
  149/148/147/146/145/144/143/142/141/140/139/
  138/137/136/135/134/133/132/131/130/129/128/
  127/126/125/124/123/122/121/120/119/118/117/
  116/115/114/113/112/111/110/109/108/107/106/
  105/104/103/102/101/100/99/98/97/96/95/94/93/
  92/91/85/86/90 en la misma corrida. Suite: 181
  marcadores derivados, 180 exigibles en QEMU y
  1 exento ath9k de hardware real, medición 998
  ticks/s. Límites honestos: solo la raíz
  resuelve y no se mueve, así que renombrar
  nunca tiene éxito por ruta todavía, sin
  persistencia entre arranques, la arena sigue
  acotada tras la imagen y el runtime Go todavía
  no corre encima porque le falta `clone`/hilos
  de verdad y una arena mayor; sin WiFi real
  todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m666-renombrar-2026-12-26.log`.
- **enlace simbólico de la raíz estilo Linux**
  (M-668, marcador `CHASEOS_RUST_LINUX_SYMLINK_OK`,
  versión de la ventanilla `0x000C007E`): sexagésima
  segunda pieza de la capa mínima de llamadas Linux,
  tras renombrar de M-666. `symlink` (88) y
  `symlinkat` (266) sobre la única raíz `/`
  declarada, sin namespace de archivos montado
  todavía: crear el enlace donde la ruta ya existe
  da -17 EEXIST y no hay nombre nuevo que crear sin
  fingir. Medido con syscall cruda en el Linux real
  sobre directorio temporal propio (uid 0): linkpath
  existente da -17 por `/`, `.`, `..`, doble barra,
  barra final, directorio, archivo, enlace y enlace
  colgante; nombre nuevo real sí se crea (también
  colgante, aquí sin namespace sin éxito declarado,
  ausente sigue -2), barra final sobre nombre nuevo
  -2, archivo como componente -20 ENOTDIR (aquí lo
  ausente sigue -2 declarado), vacía o ausente -2
  ENOENT, nula o mala -14 EFAULT, componente de más
  de 255 -36 ENAMETOOLONG (255 exactos sí se crea en
  el real) y argumentos extra ignorados. El objetivo
  se valida primero y entero: vacío -2, nulo o malo
  -14 y más de 4095 bytes -36 (4095 exactos y
  componente de 300 valen, destino colgante vale),
  mandando sobre linkpath existente, vacío, nulo o
  largo y sobre el dirfd. `symlinkat`: tras el
  objetivo, linkpath vacía -2 y nula -14 antes que
  el dirfd, dirfd malo relativo -9 EBADF (también
  con componente largo), absoluto ignora el dirfd,
  consola relativa -20 ENOTDIR, dirfd de directorio
  y O_PATH valen y el dirfd se trunca a int. La
  prueba es `init-directorio/simbolico.c`:
  `SIMBOL.ELF` de 14024 bytes, clusters 8414 a 8427;
  corre el último, desde anillo 3 verifica todo eso
  sin mover estado y sale 152 por `exit_group`,
  códigos de fallo 718 a 724, con
  RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo
  151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 182 marcadores
  derivados, 181 exigibles en QEMU y 1 exento ath9k
  de hardware real, medición 985 ticks/s. Límites
  honestos: solo la raíz resuelve y ya existe, así
  que crear el enlace nunca tiene éxito por ruta
  todavía, sin persistencia entre arranques, la
  arena sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m668-simbolico-2026-12-26.log`.
- **enlace duro de la raíz estilo Linux**
  (M-669, marcador `CHASEOS_RUST_LINUX_LINK_OK`,
  versión de la ventanilla `0x000C007F`): sexagésima
  tercera pieza de la capa mínima de llamadas Linux,
  tras el enlace simbólico de M-668. `link` (86) y
  `linkat` (265) sobre la única raíz `/` declarada,
  sin namespace de archivos montado todavía: la raíz
  es un directorio y enlazarla duro da -1 EPERM, el
  destino que ya existe da -17 EEXIST y no hay
  archivo que enlazar sin fingir. Medido con syscall
  cruda en el Linux real sobre directorio temporal
  propio (uid 0): archivo a nombre nuevo sí se crea
  (255 exactos también) y a existente -17, enlace
  simbólico sin seguir se copia como enlace y con
  AT_SYMLINK_FOLLOW se sigue (aquí sin archivos ni
  enlaces por ruta, sin éxito declarado); directorio
  a nombre nuevo -1 EPERM por `.`, `..`, doble barra
  y barra final (`/` a nombre nuevo dio -18 EXDEV en
  el real por cruce de montaje, aquí una sola raíz
  sin otro montaje declarado -1 para todo lo que
  resuelve a la raíz), destino existente -17
  mandando sobre el -1, destino ausente con barra
  final o componente después -2, vacía o ausente -2
  ENOENT, nula o mala -14 EFAULT, componente de más
  de 255 -36 ENAMETOOLONG y argumentos extra
  ignorados; la ruta vieja se resuelve antes que la
  nueva (vieja ausente o larga manda sobre nueva
  vacía, nula o larga). `linkat`: banderas truncadas
  a u32, solo 0 y 0x400 AT_SYMLINK_FOLLOW valen y
  otra da -22 EINVAL mandando primero incluso con
  ruta nula o vacía; dirfd malo relativo -9 EBADF en
  cualquiera de las dos rutas (también con
  componente largo), ruta vacía -2 y nula -14 antes
  que su dirfd, absoluto ignora el dirfd, consola
  relativa -20 ENOTDIR, dirfd de directorio y
  O_PATH valen y el dirfd se trunca a int. La
  prueba es `init-directorio/duro.c`: `DURO.ELF` de
  13984 bytes, clusters 8454 a 8467; corre el
  último, desde anillo 3 verifica todo eso sin mover
  estado y sale 153 por `exit_group`, códigos de
  fallo 725 a 731, con
  SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo
  152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 183 marcadores
  derivados, 182 exigibles en QEMU y 1 exento ath9k
  de hardware real, medición 993 ticks/s. Límites
  honestos: solo la raíz resuelve y es directorio,
  así que crear el enlace nunca tiene éxito por ruta
  todavía, sin persistencia entre arranques, la
  arena sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m669-duro-2026-12-26.log`.

- **nodo especial de la raíz estilo Linux**
  (M-671, marcador `CHASEOS_RUST_LINUX_MKNOD_OK`,
  versión de la ventanilla `0x000C0080`): sexagésima
  cuarta pieza de la capa mínima de llamadas Linux,
  tras el enlace duro de M-669. `mknod` (133) y
  `mknodat` (259) sobre la única raíz `/` declarada,
  sin namespace de archivos montado todavía: todo lo
  que resuelve a la raíz ya existe y da -17 EEXIST, y
  no hay nodo nuevo que crear sin fingir. Medido con
  syscall cruda en el Linux real sobre directorio
  temporal propio (uid 0): el modo se valida primero
  y entero, truncado a u32, tipo válido 0, 010000
  fifo, 020000 carácter, 060000 bloque, 0100000
  regular y 0140000 socket; tipo 040000 directorio
  da -1 EPERM mandando incluso sobre ruta nula, vacía
  o larga y sobre el dirfd, y cualquier otro tipo da
  -22 EINVAL también mandando primero. Con modo
  válido: existente -17 por `/`, `.`, `..`, doble
  barra y barra final, también archivo, enlace y
  colgante; nombre nuevo real sí se crea fifo,
  regular, sin tipo, socket y 255 exactos con modo y
  no-umask (aquí sin namespace sin éxito declarado,
  ausente sigue -2; carácter y bloque a nombre nuevo
  dieron -1 EPERM en el contenedor medido sin
  capacidad de crear dispositivos, aquí lo ausente
  sigue -2 declarado), barra final sobre nombre
  nuevo -2, archivo como componente -20 ENOTDIR
  (aquí lo ausente sigue -2 declarado), vacía o
  ausente -2 ENOENT, nula o mala -14 EFAULT,
  componente de más de 255 -36 ENAMETOOLONG y dev y
  argumentos extra ignorados. `mknodat`: tras el
  modo, ruta vacía -2 y nula -14 antes que el dirfd,
  dirfd malo relativo -9 EBADF (también con
  componente largo), absoluto ignora el dirfd, consola
  relativa -20 ENOTDIR, dirfd de directorio y O_PATH
  valen y el dirfd se trunca a int. La prueba es
  `init-directorio/nodo.c`: `NODO.ELF` de 13984 bytes,
  clusters 8494 a 8507; corre el último, desde anillo
  3 verifica todo eso sin mover estado y sale 154 por
  `exit_group`, códigos de fallo 732 a 738, con
  DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo
  153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 184 marcadores
  derivados, 183 exigibles en QEMU y 1 exento ath9k
  de hardware real, medición 1003 ticks/s. Límites
  honestos: solo la raíz resuelve y ya existe, así
  que crear el nodo nunca tiene éxito por ruta
  todavía, sin persistencia entre arranques, la
  arena sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m671-nodo-2026-12-26.log`.

- **creat de la raíz estilo Linux**
  (M-672, marcador `CHASEOS_RUST_LINUX_CREAT_OK`,
  versión de la ventanilla `0x000C0081`): sexagésima
  quinta pieza de la capa mínima de llamadas Linux,
  tras el nodo especial de M-671. `creat` (85) sobre
  la única raíz `/` declarada, sin namespace de
  archivos montado todavía: la raíz es directorio y
  todo lo que resuelve a ella da -21 EISDIR, y no hay
  archivo nuevo que crear ni truncar sin fingir.
  Medido con syscall cruda en el Linux real sobre
  directorio temporal propio (uid 0): directorio -21
  por `/`, `.`, `..`, doble barra y barra final, con
  cualquier modo (0, 0644, -1 y enorme: el modo no se
  valida, solo manda al crear, tampoco manda sobre
  ruta vacía, nula o larga); archivo existente real
  se trunca a 0 y se abre de escritura, nombre nuevo
  real sí se crea con modo y umask (0640 queda 0640,
  0777 con umask 077 queda 0700, modo 0 queda 0, -1
  y enorme guardan los bits bajos con
  setuid/setgid/sticky), enlace se sigue y trunca el
  destino, colgante crea el destino y 255 exactos sí
  se crea (aquí sin namespace sin éxito declarado,
  ausente sigue -2), barra final sobre nombre nuevo
  -21 en el real (aquí lo ausente sigue -2 declarado),
  archivo como componente -20 ENOTDIR (aquí lo
  ausente sigue -2 declarado), vacía o ausente -2
  ENOENT, nula o mala -14 EFAULT, componente de más
  de 255 -36 ENAMETOOLONG y argumentos extra
  ignorados. La prueba es `init-directorio/creat.c`:
  `CREAT.ELF` de 13984 bytes, clusters 8534 a 8547;
  corre el último, desde anillo 3 verifica todo eso
  sin mover estado y sale 155 por `exit_group`,
  códigos de fallo 739 a 743, con
  NODO/DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
  intactos saliendo
  154/153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90
  en la misma corrida. Suite: 185 marcadores
  derivados, 184 exigibles en QEMU y 1 exento ath9k
  de hardware real, medición 984 ticks/s. Límites
  honestos: solo la raíz resuelve y es directorio,
  así que crear o truncar por ruta nunca tiene éxito
  todavía, sin persistencia entre arranques, la
  arena sigue acotada tras la imagen y el runtime Go
  todavía no corre encima porque le falta
  `clone`/hilos de verdad y una arena mayor; sin
  WiFi real todavía (ChaseOS Debian sigue siendo el
  usable). Evidencia
  `evidencia/prueba-qemu-m672-creat-2026-12-26.log`.

- **stat/lstat de la raíz estilo Linux**
  (M-674, marcador `CHASEOS_RUST_LINUX_STAT_RUTA_OK`,
  versión de la ventanilla `0x000C0082`): sexagésima
  sexta pieza de la capa mínima de llamadas Linux,
  tras creat de M-672. `stat` (4) y `lstat` (6) sobre
  la única raíz `/` declarada, sin namespace de
  archivos montado todavía: la raíz no es enlace
  simbólico, así que ambas describen lo mismo, el
  directorio raíz ya descrito por newfstatat/statx
  (040755 salvo chmod guardado, ino 1, nlink 2,
  tamaño 4096). Medido con syscall cruda en el Linux
  real sobre directorio temporal propio (uid 0):
  directorio 0 por `/`, `.`, `..`, doble barra,
  barra final, `/.` y `/..`, idéntico en stat y
  lstat; archivo real 0 con su modo y tamaño, enlace
  stat lo sigue y lstat describe el enlace 0120777,
  colgante stat -2 ENOENT y lstat 0 (aquí sin
  namespace ni enlaces por ruta, ausente sigue -2 en
  ambas declarado), archivo con barra final o como
  componente -20 ENOTDIR en el real (aquí lo ausente
  sigue -2 declarado), vacía o ausente -2, nula o
  mala -14 EFAULT, componente de más de 255 -36
  ENAMETOOLONG, 255 exactos ausente -2, destino nulo
  o malo -14 pero solo tras resolver la ruta: ruta
  ausente, vacía o larga con destino malo da su
  propio error primero, y argumentos extra
  ignorados. STATR.ELF verifica todo eso desde
  anillo 3 y sale 156 sin mover estado. Límites
  honestos: solo la raíz resuelve, sin persistencia
  entre arranques; el runtime Go todavía no corre
  encima, le faltan clone/hilos de verdad y una
  arena mayor; sin WiFi real todavía.

- **utime clásico de la raíz estilo Linux**
  (M-675, marcador `CHASEOS_RUST_LINUX_UTIME_OK`,
  versión de la ventanilla `0x000C0083`): sexagésima
  séptima pieza de la capa mínima de llamadas Linux,
  tras stat/lstat de M-674. `utime` (132) sobre la
  única raíz `/` declarada, sin namespace de archivos
  montado todavía, complemento clásico de
  utimes/futimesat/utimensat de M-653 con el mismo
  estado de tiempos de la raíz. Medido con syscall
  cruda en el Linux real sobre directorio temporal
  propio (uid 0): struct utimbuf de dos time_t
  (actime, modtime) en segundos exactos con nsec 0,
  puntero nulo pone ahora en ambos, sec negativo se
  guarda, 0 por `/`, `.`, `..`, doble barra, barra
  final, `/.` y `/..`, archivo real 0, enlace se
  sigue y cambia el destino, colgante -2 ENOENT
  (aquí sin namespace ni enlaces por ruta, ausente
  sigue -2 declarado), archivo con barra final o
  como componente -20 ENOTDIR en el real (aquí lo
  ausente sigue -2 declarado), vacía o ausente -2,
  nula o mala -14 EFAULT, componente de más de 255
  -36 ENAMETOOLONG, 255 exactos ausente -2, búfer
  malo -14 y manda antes que la ruta (ausente, vacía,
  nula o larga con búfer malo dan -14 primero, se
  copia primero como utimes), extra ignorados y un
  error no mueve los tiempos. UTIME.ELF verifica todo
  eso desde anillo 3, sale 157 y restaura la raíz a
  0/0 fijo conocido. Límites honestos: solo la raíz
  guarda tiempos por esta vía, ctime queda nacimiento,
  sin persistencia entre arranques; el runtime Go
  todavía no corre encima, le faltan clone/hilos de
  verdad y una arena mayor; sin WiFi real todavía.

- **getdents clásico de la raíz estilo Linux**
  (M-676, marcador `CHASEOS_RUST_LINUX_GETDENTS_CLASICO_OK`,
  versión de la ventanilla `0x000C0084`): sexagésima
  octava pieza de la capa mínima de llamadas Linux,
  tras utime de M-675. `getdents` (78) sobre el
  descriptor de la única raíz `/` declarada, sin
  namespace de archivos montado todavía, complemento
  clásico de getdents64 (217) de M-640 con la misma
  posición del descriptor: la raíz solo contiene `.`
  y `..`, tipo directorio (4) e inodo 1, sin fingir
  archivos. Medido con syscall cruda en el Linux real
  sobre directorio vacío: dos entradas linux_dirent
  de 24 bytes (48 en total), nombre en el byte 18 y
  tipo en el último byte del registro (23), d_off 1
  tras `.` y 2147483647 tras `..`, siguiente llamada
  0 y al final 0 antes de mirar el búfer, búfer de
  24 a 47 da solo la primera y deja la posición en
  1, menor de 24 o cuenta negativa -22 EINVAL sin
  mover la posición, fd malo -9 EBADF, no directorio
  -20 ENOTDIR, O_PATH -9, búfer nulo o malo -14
  EFAULT sin mover, posición compartida con
  getdents64 y con lseek (rebobina), duplicado
  comparte posición y extra ignorados. DENTS.ELF
  verifica todo eso desde anillo 3 y sale 158.
  Límites honestos: solo la raíz y sus dos entradas,
  sin permisos ni usuarios, sin persistencia entre
  arranques; el runtime Go todavía no corre encima,
  le faltan clone/hilos de verdad y una arena mayor;
  sin WiFi real todavía.

- **personality estilo Linux**
  (M-679, marcador `CHASEOS_RUST_LINUX_PERSONALITY_OK`,
  versión de la ventanilla `0x000C0085`): sexagésima
  novena pieza de la capa mínima de llamadas Linux,
  tras getdents clásico de M-676. `personality`
  (135) por proceso: nace en 0 (PER_LINUX),
  consultar con 0xffffffff devuelve el valor
  vigente sin cambiarlo, fijar otro valor devuelve
  el anterior y guarda el nuevo tal cual, el
  argumento se trunca a 32 bits y los extra se
  ignoran. Medido con syscall cruda en el Linux
  real: 1, 8, 0x40000, 0x8000000 y 0x7fffffff se
  guardan enteros, 2^32 vale como 0, 2^32+5 vale
  como 5 y -1 en 64 bits vale como la consulta.
  PERSONA.ELF verifica todo eso desde anillo 3,
  sale 159 y restaura 0. Límites honestos: el
  valor se guarda y se devuelve fiel, pero todavía
  no cambia el comportamiento de ninguna otra
  llamada (sin compatibilidad de otro sistema que
  aplicar ni fingir), sin persistencia entre
  arranques; el runtime Go todavía no corre
  encima, le faltan clone/hilos de verdad y una
  arena mayor; sin WiFi real todavía.
