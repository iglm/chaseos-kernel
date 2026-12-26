# Hoja de ruta honesta

Cada etapa entra solo con prueba automática en QEMU y, cuando
aplique, prueba en hardware real declarada como tal.

1. ✅ Semilla UEFI, terminal, ExitBootServices, asignador, GOP,
   teclado PS/2, serial.
2. ✅ Etapa 4 (2026-12-23): IDT propia probada con int3, PCI,
   RTC, CPUID, tareas cooperativas, Chase init, drivers listados.
3. 🟡 Etapas 5–6 (2026-12-23, M-389/M-390): ✅ GDT propia con
   `lgdt` y recarga CS/segmentos, probada en QEMU
   (`CHASEOS_RUST_GDT_OK`, cs=0x08, ds=ss=0x10), la IDT sigue
   atendiendo `int3` sobre ella y ✅ temporizador local APIC
   periódico por interrupción (vector 32, `sti`,
   `CHASEOS_RUST_APIC_TIMER_OK`, ticks 9665 → 9668 en el
   comando `temporizador`, ~1 kHz sin calibrar en QEMU).
   ✅ Calibración del tick contra PIT/RTC (M-394/M-395) y
   ✅ paginación propia PML4/PDPT/PD identidad 4 GiB + MMIO
   sin caché + GOP en 4 GiB o más (M-398,
   `CHASEOS_RUST_PAGING_OK` en QEMU).
   ✅ Teclado PS/2 por IRQ1 (etapa 8, M-400): PIC 8259A
   remapeado maestro 0x28/esclavo 0x30, solo IRQ1
   desenmascarada, vector 41, LINT0 ExtINT, anillo de
   scancodes, `CHASEOS_RUST_PS2_IRQ_OK` en QEMU con teclas
   inyectadas por monitor (7 interrupciones contadas,
   0 descartadas, 0 espurias).
   ✅ Ratón PS/2 por IRQ12 (etapa 11a, 2026-12-24, M-413):
   PIC esclavo 0x30, vector 52, paquetes clásicos de 3 bytes
   con botones y desplazamiento acumulado, comando `raton`,
   `CHASEOS_RUST_PS2_MOUSE_OK` en QEMU con movimiento y clic
   inyectados por monitor (10 interrupciones contadas,
   3 paquetes completos; evidencia
   `evidencia/prueba-qemu-etapa11a-2026-12-24.log`).
   ✅ Audio AC'97 básico (etapa 11b, 2026-12-24, M-416):
   PCI `8086:2415` clase `0401`, NAM/NABM, codec listo,
   volúmenes leídos de vuelta, DAC/ADC 48000 Hz, DMA BDL
   propio de salida (tono 440 Hz, 4800 cuadros estéreo) y de
   captura de micrófono con RMS medido, comando `audio`,
   `CHASEOS_RUST_AC97_OK` en QEMU (fin de buffer `0x000f` en
   ambos sentidos, captura en silencio sin fuente, declarado;
   evidencia `evidencia/prueba-qemu-etapa11b-2026-12-24.log`).
   ✅ IRQ propia de audio AC'97 (M-442 carril 5, 2026-12-24,
   sobre la etapa 12t): línea IRQ de la config PCI (prueba
   QEMU q35 completa: línea 10, pin 1), puerta IDT vector
   50, ELCR en nivel, desenmascarado en el PIC esclavo
   (`0xEB`), DMA con IOCE/LVBIE/FEIE, conteo de interrupciones de salida
   y de entrada con limpieza R/WC y EOI, marcador
   `CHASEOS_RUST_AC97_IRQ_OK` solo con delta de salida ≥ 1
   y sondeo acotado de respaldo declarado sin marcador si
   la IRQ no llega (evidencia
   `evidencia/prueba-qemu-m442-ac97-irq-2026-12-24.log`).
   Falta: HDA/USB audio chip por chip,
   planificador preemptivo sobre esos ticks y modo
   x2APIC declarado sin encender (IOAPIC llega con disco/red).
   El planificador preemptivo sobre esos ticks ya llegó en las
   etapas 12l a 12n (ver punto 6).
4. 🟡 Disco virtio-blk en QEMU: ✅ etapa 9a (2026-12-23, M-402)
   transporte legacy PCI propio (BAR0 de E/S, negociación,
   virtqueue con descriptores cabecera/datos/estado, DMA y
   sondeo del anillo usado sin IRQ de disco todavía); el
   comando `disco` lee el sector 0 de un disco de 16 MiB y solo
   declara `CHASEOS_RUST_VIRTIO_BLK_OK` si la marca
   `CHASEOS-DISCO-ETAPA9` vuelve por DMA (QEMU: PCI 0:3.0,
   cola 256, 513 bytes usados, estado 0). ✅ Etapa 9b
   (2026-12-23, M-403): FAT12/16 de solo lectura sobre esa
   lectura por sector (comando `fat`,
   `CHASEOS_RUST_FAT_OK`): BPB validado, raíz 8.3 listada y
   `HOLA.TXT` leído completo (1500 bytes) siguiendo clusters
   no contiguos 2 → 5 en una imagen FAT16 determinista de la
   prueba. Falta: escritura FAT con diario, nombres largos,
   subdirectorios e IRQ de disco. NVMe/AHCI de solo lectura
   llegaron en M-442 (ver punto 6b).
5. 🟡 Red: ✅ etapa 10a (2026-12-23, M-404) virtio-net legacy
   propio (PCI `1AF4:1000`, MAC de config, colas RX/TX) con
   ARP real de ida y vuelta contra el gateway 10.0.2.2 de
   QEMU (`CHASEOS_RUST_VIRTIO_NET_OK`, comando `red`).
   ✅ Etapa 10b (2026-12-23, M-405): IPv4/ICMP propio cero
   crates sobre esa MAC aprendida — echo request con checksums
   propios y echo reply verificado en MAC/IP/id/secuencia/
   payload/checksums (`CHASEOS_RUST_ICMP_OK`, respuesta de
   84 bytes en QEMU). ✅ Etapa 10c (2026-12-24, M-406):
   DHCP/UDP propio cero crates con DORA completo
   (Discover/Offer/Request/Ack broadcast, checksums IPv4 y
   UDP con pseudo-encabezado, xid y chaddr verificados,
   `CHASEOS_RUST_DHCP_OK`): en QEMU, IP 10.0.2.15, máscara
   255.255.255.0, puerta/servidor 10.0.2.2, DNS 10.0.2.3,
   arriendo 86400 s. ✅ Etapa 10d (2026-12-24, M-410):
   cliente TCP/IPv4 propio mínimo cero crates (SYN, SYN-ACK
   verificado, ACK+GET HTTP, datos con marca y cierre activo
   confirmado, `CHASEOS_RUST_TCP_OK`) contra 10.0.2.100:80
   reenviado por guestfwd a un servidor local determinista de
   la prueba (102 bytes de respuesta). ✅ Etapa 10e
   (2026-12-24, M-417): cliente DNS propio cero crates,
   consulta A por UDP al DNS del arriendo DHCP con parseo de
   respuestas y punteros de compresión verificados
   (`CHASEOS_RUST_DNS_OK`, example.com -> 93.184.215.14
   TTL 300). El UDP saliente de la VM de prueba está
   bloqueado (medido), así que responde un servidor DNS
   local determinista unido al hub de QEMU por socket, como
   el guestfwd del TCP; en hardware real responderá el DNS
   del DHCP de la red. Caché DNS TTL/AAAA y e1000/e1000e
   ARP/ICMP llegaron en M-442 (ver punto 6b) y la cadena
   CNAME acotada en M-445 (ver punto 6e), su alias cacheado
   con TTL efectivo en M-446 (ver punto 6f) y la re-consulta
   recursiva acotada en M-447 (ver punto 6g). Falta:
   retransmisión/ventana TCP, TLS, IRQ de red, DHCP/TCP sobre
   e1000, r8169 y luego Wi-Fi chip por chip.
6. 🟡 Procesos y llamadas al sistema mínimas; primer programa
   de usuario en Rust. ✅ Etapa 12a (2026-12-24, M-418):
   puerta `int 0x80` con DPL 3 en la IDT propia, ABI
   `rax`=número/`rdi`/`rsi`=argumentos/`rax`=retorno, servicios
   escribir acotado, ticks APIC y versión, errores `-22`/`-38`
   verificados y contador de llamadas, comando `syscall`,
   `CHASEOS_RUST_SYSCALL_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12a-2026-12-24.log`).
   ✅ Etapa 12b (2026-12-24, M-419): primer programa en
   anillo 3 — GDT con código/datos de usuario DPL 3
   (`0x2B`/`0x33`), `TSS.rsp0` con pila de núcleo propia, una
   sola página de 4 KiB USER partida de su página de 2 MiB
   (la vecina sigue supervisor, verificado), programa asm
   mínimo que escribe, verifica versión, pide ticks y sale
   42 por la llamada 4, con CS de la puerta `0x002B`
   verificado, comando `usuario`,
   `CHASEOS_RUST_USER_RING3_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12b-2026-12-24.log`).
   ✅ Etapa 12c (2026-12-24, M-420): validación de punteros
   de usuario en la llamada escribir — rango de la página
   USER registrado al prepararla, buffer entero dentro del
   rango sin desborde cuando llama anillo 3, puntero al
   núcleo y buffer que cruza el borde devuelven `-14` sin
   leer memoria, versión `0x000C0003`, 6 llamadas y salida
   42, `CHASEOS_RUST_USER_PTR_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12c-2026-12-24.log`).
   ✅ Etapa 12d (2026-12-24, M-421): NX/W^X de usuario —
   `EFER.NXE` encendido solo si CPUID anuncia NX, dos páginas
   USER (código RX sin escritura, datos/pila RW+NX), programa
   que ejecuta desde RX, escribe/relee datos RW+NX, versión
   `0x000C0004`, punteros `-14`, salida 42 dos veces seguidas
   en la misma prueba, bits PTE y NXE verificados releyendo,
   `CHASEOS_RUST_USER_NX_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12d-2026-12-24.log`; hallazgo:
   `align(8192)` no lo honra el cargador PE/UEFI, base alineada
   en ejecución dentro de una reserva de 12288 bytes).
   ✅ Etapa 12e (2026-12-24, M-422): recuperación de `#PF`
   de usuario — el manejador de excepciones termina solo el
   programa de anillo 3 que toca memoria prohibida, con
   código 139, y el núcleo sigue vivo; solo se recupera el
   vector 14 con CS de anillo 3 y bit U/S, lo demás sigue
   deteniendo el núcleo con diagnóstico. Programa de prueba
   que escribe en su código RX: error `0x7`, `cr2` en su
   página, CS `0x002B`, versión `0x000C0005` respondida
   después, `CHASEOS_RUST_USER_PF_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12e-2026-12-24.log`).
   ✅ Etapa 12f (2026-12-24, M-423): dormir como llamada —
   la llamada 5 espera ticks del temporizador APIC con
   `hlt` (0..=10000, más devuelve `-22`, sin APIC `-38`),
   devuelve los ticks transcurridos y el programa de anillo
   3 verifica durmiendo 50 ticks que el tiempo avanzó,
   con versión `0x000C0006`, 10 llamadas y salida 42,
   `CHASEOS_RUST_USER_SLEEP_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12f-2026-12-24.log`). Es
   bloqueante: todavía no hay planificador que corra otra
   tarea mientras duerme. ✅ Etapa 12g (2026-12-24, M-424):
   excepciones de usuario recuperables — los fallos propios
   del programa de anillo 3 terminan solo ese programa con
   código 128+señal (`#UD` probado con `ud2`: código 132,
   vector 6, CS `0x002B`, versión `0x000C0007` respondida
   después, `CHASEOS_RUST_USER_UD_OK` en QEMU, evidencia
   `evidencia/prueba-qemu-etapa12g-2026-12-24.log`); NMI,
   doble fallo, chequeo de máquina y excepciones de anillo 0
   siguen deteniendo el núcleo con diagnóstico. ✅ Etapa 12h
   (2026-12-24, M-425): identidad de proceso — cada programa
   de anillo 3 entra con pid creciente sin reusar, registrado
   en tabla del núcleo (estado, salida, llamadas por
   proceso), llamada 6 devuelve el pid propio (0 desde
   anillo 0), tres programas con pids consecutivos y salidas
   42/139/132 verificados, versión `0x000C0008`,
   `CHASEOS_RUST_USER_PID_OK` en QEMU (evidencia
   `evidencia/prueba-qemu-etapa12h-2026-12-24.log`). ✅ Etapa 12i
   (2026-12-24, M-426): estado de proceso como llamada — la
   llamada 7 consulta un pid y devuelve `(estado << 32) |
   salida` (1 corriendo, 2 terminado), `-22` para pid 0 y
   `-3` para pid que no existe o ya se reciclo; el programa
   de anillo 3 se ve corriendo y prueba los errores, y el
   nucleo verifica los tres terminados 42/139/132, version
   `0x000C0009`, `CHASEOS_RUST_USER_STATE_OK` en QEMU
   (evidencia `evidencia/prueba-qemu-etapa12i-2026-12-24.log`).
   Es el precursor de esperar hijos; todavia no bloquea
   esperando. ✅ Etapa 12j (2026-12-24, M-428): esperar
   proceso con plazo — la llamada 8 espera a un pid hasta
   un plazo en ticks (0..=10000) con hlt revisando la tabla
   en cada tick y devuelve su codigo de salida; plazo
   vencido con el proceso corriendo devuelve -110, pid que
   no existe -3, pid 0 o plazo invalido -22. El programa de
   anillo 3 se espera a si mismo 30 ticks y exige -110 sin
   colgarse, sale 42 con 18 llamadas, version 0x000C000A, y
   el nucleo recoge 42/139/132 esperando a los tres
   terminados, CHASEOS_RUST_USER_WAIT_OK en QEMU (evidencia
   evidencia/prueba-qemu-etapa12j-2026-12-24.log). Limite de
   esa etapa: corria uno a la vez. ✅ Etapa 12k (2026-12-24,
   M-429): ceder CPU como llamada 9, con cesiones contadas por
   proceso, `CHASEOS_RUST_USER_YIELD_OK`. ✅ Etapa 12l
   (2026-12-24, M-430): cola de listos con dos procesos
   alternando por ceder, orden ABABAB verificado y cambio de
   contexto real con `iretq`, `CHASEOS_RUST_USER_SCHED_OK`.
   ✅ Etapa 12m (2026-12-24, M-431): preempción por tick APIC
   sin ceder, quantum de 10 ticks, orden CDCDCD,
   `CHASEOS_RUST_USER_PREEMPT_OK`. ✅ Etapa 12n (2026-12-24,
   M-432): ronda de tres procesos con preempción, orden
   CDECDECDE, `CHASEOS_RUST_USER_PREEMPT3_OK`. ✅ Etapa 12o
   (2026-12-24, M-433): prioridades ponderadas en el quantum,
   C acumulando más CPU que D y E, `CHASEOS_RUST_USER_PRIO_OK`.
   ✅ Etapa 12p (2026-12-24, M-434): prioridad propia como
   llamada 10, ajustable entre 1 y 4 solo sobre uno mismo,
   `CHASEOS_RUST_USER_PRIO_SET_OK`. ✅ Etapa 12q (2026-12-24,
   M-435): envejecimiento contra inanición, impulso por espera
   con tope 4, `CHASEOS_RUST_USER_AGING_OK`. ✅ Etapa 12r
   (2026-12-24, M-436): ticks de CPU propios como llamada 11,
   `CHASEOS_RUST_USER_CPU_TICKS_OK`. ✅ Etapa 12s (2026-12-24,
   M-438): mapa propio por proceso con CR3 al cambiar de
   contexto, datos ajenos supervisor en cada mapa,
   `CHASEOS_RUST_USER_MAP_OK`. ✅ Etapa 12t (2026-12-24,
   M-439): código físico propio por proceso en la misma
   dirección virtual RX, código ajeno supervisor,
   `CHASEOS_RUST_USER_CODE_OK`, versión `0x000C0014`,
   evidencia `evidencia/prueba-qemu-etapa12t-2026-12-24.log`.
   Límites de esa etapa, superados en M-442 (punto 6b):
   máximo tres huecos, sin ASLR y sin cargador desde disco.
6b. ✅ Etapa 12u / M-442 (2026-12-24): integración de los 16
   carriles en una sola corrida QEMU verde, 58/58 marcadores
   `CHASEOS_RUST_*_OK` sin negativos
   (`evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`,
   EFI 514.560 bytes): USB xHCI enumeración EP0, SMP MADT
   INIT/SIPI con AP aparcados (`-smp 2`), IRQ AC'97, caché DNS
   TTL/AAAA, escritura FAT acotada con diario, e1000/e1000e
   ARP/ICMP, NVMe y SATA/AHCI de solo lectura, entropía
   virtio-rng/RDRAND/RDSEED con llamada 12, ASLR por proceso
   alimentado por ese RNG, ronda de seis procesos en bases
   ASLR, cargador CHX1 desde FAT, cursor GOP verificado por
   píxel y consola GOP con scroll/ANSI/historial tecleada por
   PS/2 real. Versión syscall única `0x000C0015`. Límites
   honestos vigentes: sin Wi-Fi en el kernel propio (ChaseOS
   Debian sigue siendo el usable), AP aparcados sin
   planificación ni x2APIC, USB sin informes HID/bulk ni hubs,
   FAT escritura acotada sin FAT general, NVMe/AHCI sin
   escritura, e1000 sin DHCP/TCP ni IRQ, cargador sin
   ELF/relocalización/argumentos y fuera de la ronda, ASLR
   solo en la ronda y entropía sin DRBG auditado. Siguiente
   plan: Chase Go init reducido sobre el cargador (primer
   paso hecho en 6c), informes
   USB HID, abstracción de enlace para DHCP/TCP sobre e1000,
   escritura NVMe/AHCI con diario, planificación en AP y
   Wi-Fi chip por chip.
6c. ✅ Etapa 12v / M-443 (2026-12-24): argumentos al cargador
   CHX1 — `cargar PROG.CHX <argumentos>` pasa hasta 128 bytes
   imprimibles y la llamada 13 los copia al bufer del programa
   validando rango (`-14` fuera, `-22` nulo/capacidad fuera de
   1..=256, devuelve longitud total para declarar
   truncamiento); se limpian al salir. En QEMU `PROG.CHX`
   recogió `chase-init` exacto y salió 77,
   `CHASEOS_RUST_LOADER_ARGS_OK`, versión `0x000C0016`,
   evidencia `evidencia/prueba-qemu-etapa12v-2026-12-24.log`,
   EFI 515.072 bytes. Es el paso previo al init reducido:
   un programa cargado ya puede recibir su orden de arranque.
   Sigue sin ELF/relocalización y fuera de la ronda.
6d. 🟡 M-444 WiFi integrado (carril 1 y demas carriles) (2026-12-24): pila 802.11 común en
   `kernel-rust/src/wifi80211.rs` (gestión, RSN, escaneo
   pasivo/activo, estación, apretón WPA2-PSK de 4 vías, CCMP y
   criptografía propia verificada contra vectores), probada en
   host (`pruebas/wifi80211-host/`, 10 pruebas) y en QEMU con AP
   simulado (`CHASEOS_RUST_WIFI80211_OK`, comando `wifi`). Sin
   driver de chipset todavía: no hay WiFi real en el kernel
   propio y WPA3-SAE queda detectado y declarado no
   implementado. Detalle y contrato con drivers en
   `docs/WIFI-PILA-80211-M444.md`.
6e. ✅ M-445 DNS CNAME acotado (2026-12-24): `dns_send` y
   `dns_parse` generalizados por nombre en formato de cable
   sin romper la caché A/AAAA de `example.com` (M-442). El
   parseo sigue la cadena CNAME (tipo 5) dentro de la misma
   respuesta con máximo 4 saltos: destino expandido y
   validado (etiquetas ASCII imprimibles sin punto, punteros
   de compresión con tope de 8 saltos, nombre de hasta 64
   bytes), sin ciclos, sin dos CNAME distintos para el mismo
   dueño y con el A/AAAA final aceptado solo si su dueño es
   el destino final; TTL efectivo el mínimo de la cadena y
   del registro final, devolviendo también saltos y nombre
   final. En QEMU el respondedor determinista contesta
   `alias.example.com` con CNAME a `example.com` más el A
   final y el kernel imprime `dns cname: alias.example.com
   -> example.com (1 salto) resuelto A -> 93.184.215.14`,
   con marcador `CHASEOS_RUST_DNS_CNAME_OK` solo si
   checksums, id, pregunta y cadena verifican; conteo por la
   red A, A tras vencimiento, AAAA y A-CNAME. La suite pasa
   a derivar 66 marcadores del fuente (65 exigibles en QEMU
   y 1 exento ath9k de hardware real). Límites honestos: el
   alias no se cacheaba (superado en 6f), sin DNAME y sin
   WiFi real todavía (virtio-net en QEMU); la re-consulta
   recursiva llegó en 6g.
   Evidencia
   `evidencia/prueba-qemu-m445-dns-cname-2026-12-24.log`.
6f. ✅ M-446 alias CNAME cacheado (2026-12-24): el resultado
   de la cadena se guarda bajo el nombre del alias con el
   TTL efectivo (mínimo de cadena y registro final), la
   segunda consulta del alias sale de caché sin trama UDP
   con el índice TX verificado sin cambio y un `red`
   repetido con entrada vigente no sale a la red; al vencer
   se reconsulta y se re-sigue la cadena. Marcador
   `CHASEOS_RUST_DNS_CNAME_CACHE_OK`; conteo por la red
   intacto (A, A tras vencimiento, AAAA, A-CNAME). Suite:
   67 marcadores derivados, 66 exigibles en QEMU y 1 exento
   ath9k de hardware real. Límites honestos: se cachea el
   resultado bajo el alias, no la cadena ni el nombre
   final; sin DNAME y sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m446-dns-cname-cache-2026-12-24.log`.
6g. ✅ M-447 re-consulta recursiva CNAME acotada
   (2026-12-24): si la respuesta trae solo la cadena CNAME
   sin el registro final, `dns_parse` declara el destino
   pendiente y `dns_query_network` lo re-consulta al mismo
   servidor DNS con id nuevo, repitiendo si llega otro
   CNAME pelado. Topes entre respuestas: máximo 4 saltos
   en total, sin ciclos entre respuestas y TTL efectivo el
   mínimo de todo el camino; el resultado se cachea bajo
   el nombre original. En QEMU, `solo.example.com` recibe
   CNAME pelado a `destino.example.com` (TTL 90) y el A
   93.184.215.15 (TTL 60) solo tras la re-consulta, con
   TTL efectivo 60 impreso y segunda consulta desde caché
   sin trama UDP; marcador
   `CHASEOS_RUST_DNS_CNAME_REQUERY_OK`, conteo por la red
   A, A tras vencimiento, AAAA, A-CNAME, A-SOLO, A-DESTINO.
   Suite: 68 marcadores derivados, 67 exigibles en QEMU y
   1 exento ath9k de hardware real. Límites honestos: sin
   DNAME, sin glue a otros servidores y sin WiFi real
   todavía. Evidencia
   `evidencia/prueba-qemu-m447-dns-cname-reconsulta-2026-12-24.log`.
6h. ✅ M-448 reintento DNS acotado ante respuesta perdida
   (2026-12-24): si ningún intento recibe una respuesta
   que `dns_parse` verifique dentro de ~3 s según ticks
   calibrados, la consulta se reenvía al mismo servidor
   con id nuevo, hasta 3 intentos por nombre (también en
   cada re-consulta CNAME); agotados, se declara sin
   respuesta. En QEMU la primera consulta de
   `perdida.example.com` se deja caer y el reintento
   resuelve A 93.184.215.16 TTL 45, cacheado y servido
   luego sin trama UDP; marcador
   `CHASEOS_RUST_DNS_RETRY_OK`, conteo por la red A, A
   tras vencimiento, AAAA, A-CNAME, A-SOLO, A-DESTINO,
   A-PERDIDA x2. Suite: 69 marcadores derivados, 68
   exigibles en QEMU y 1 exento ath9k de hardware real.
   Límites honestos: mismo servidor, sin DNS de respaldo,
   sin DNAME, sin glue y sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m448-dns-reintento-2026-12-24.log`.
6i. ✅ M-449 informe USB HID por interrupción (2026-12-24):
   tras la enumeración xHCI, el endpoint de interrupción IN
   del teclado boot se configura con Configure Endpoint
   (contexto tipo 7, intervalo a unidades de 125 µs),
   `SET_IDLE 0` y `SET_PROTOCOL boot` por EP0, y un TRB
   normal con IOC recibe el informe boot de 8 bytes. En
   QEMU endpoint `0x81` DCI 3, tecla `h` pulsada por el
   monitor verificada con código `0x0b`; marcador
   `CHASEOS_RUST_USB_HID_OK`. Suite: 70 marcadores
   derivados, 69 exigibles en QEMU y 1 exento ath9k.
   Límites honestos: la tecla aún no entra a la terminal,
   sin hubs, sin ratón HID, sin persistencia ni IRQ.
   Evidencia
   `evidencia/prueba-qemu-m449-usb-hid-2026-12-24.log`.
6j. ✅ M-451 teclado USB HID persistente en la terminal
   (2026-12-24): tras enumerar y verificar el informe boot, el
   xHCI queda corriendo y la arena no se rebobina; la terminal
   `chase>` sondea el anillo de eventos sin bloquearse, decodifica
   cada informe por diferencia contra el anterior (solo teclas
   nuevas; mantener no repite, soltar no escribe) y entrega los
   mismos bytes que el PS/2 (shift, enter, borrado, escape,
   flechas, inicio/fin/suprimir, Ctrl+letra). En QEMU se teclea
   `eco usb-terminal` entero por el teclado USB y se ejecuta en
   la terminal; segundo `usb` informa 17 teclas y 0 errores sin
   re-enumerar; el retiro en caliente se declara y apaga el
   teclado sin tumbar la terminal. Marcador
   `CHASEOS_RUST_USB_HID_TERMINAL_OK`. Suite: 71 marcadores
   derivados, 70 exigibles en QEMU y 1 exento ath9k. Límites
   honestos: sondeo sin IRQ xHCI todavía, un solo informe
   buffered durante comandos largos, sin hubs, sin ratón HID,
   sin caps lock ni repetición automática, memoria DMA retenida
   hasta apagar. Evidencia
   `evidencia/prueba-qemu-m451-usb-hid-terminal-2026-12-24.log`.
6k. ✅ M-452 IRQ xHCI del teclado USB (2026-12-24): MSI-X
   preferida (entrada 0, vector 81 al LAPIC; MSI y luego INTx de
   respaldo), `IMAN.IE` + `USBCMD.INTE`; el manejador cuenta,
   limpia `IMAN.IP`/RW1C de `USBSTS`, apaga IE hasta que la
   terminal consume el evento y avanza ERDP, y manda EOI. La
   INTx de QEMU (línea 11) está compartida con otro PCI en
   tormenta (`USBSTS=0` medido), por eso MSI-X manda. En QEMU
   35 interrupciones, 0 ajenas, 17 teclas, 0 errores. Marcador
   `CHASEOS_RUST_USB_HID_IRQ_OK`. Suite: 72 derivados, 71
   exigibles, 1 exento ath9k. Evidencia
   `evidencia/prueba-qemu-m452-usb-hid-irq-2026-12-24.log`.
6l. ✅ M-453 caps lock del teclado USB (2026-12-24): tecla
   `0x39` alterna estado al pulsar, letras con shift XOR caps,
   dígitos intactos y LED por `SET_REPORT` de salida por el
   EP0 persistente antes de re-encolar el TRB de interrupción
   (sin demultiplexar informes en la espera). En QEMU `ECO
   CAPS` con caps activo y `eco caps-off` ejecutado al
   apagarlo; 39 teclas, 0 errores, 2 alternancias, 2 LED
   código 1, 0 errores LED, 83 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_HID_CAPS_OK`. Suite: 73 derivados, 72
   exigibles, 1 exento ath9k. Límites: solo luz de caps, sin
   hubs, sin ratón HID ni repetición automática. Evidencia
   `evidencia/prueba-qemu-m453-usb-hid-caps-2026-12-24.log`.
6m. ✅ M-454 repetición automática del teclado USB
   (2026-12-24): última tecla nueva como objetivo con sus
   modificadores, retardo 500 ms e intervalo 100 ms escalados
   con los ticks APIC vigentes (100/1000 Hz), emitida por el
   sondeo aunque no llegue informe; soltar detiene, sin
   ráfaga tras comando largo. En QEMU mantener `x` 1600 ms
   produjo ristra de 13 x (12 repeticiones contadas), 53
   teclas, 0 errores, 87 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_HID_REPEAT_OK`. Suite: 74 derivados, 73
   exigibles, 1 exento ath9k. Límites: solo la última tecla,
   sin hubs ni ratón HID. Evidencia
   `evidencia/prueba-qemu-m454-usb-hid-repeat-2026-12-24.log`.
6n. ✅ M-455 num lock y scroll lock del teclado USB
   (2026-12-24): teclas 0x53/0x47 alternan al pulsar y
   comparten el byte de luces del SET_REPORT con caps
   (bits 0/1/2); teclado numérico con dígitos y punto si num
   está activo y navegación (inicio/fin/flechas/suprimir) si
   no, operadores y enter siempre. En QEMU `eco num-78`
   tecleado con kp_7/kp_8 se ejecutó; 63 teclas, 0 errores,
   2 alternancias por luz, 6 LED código 1, 117 IRQ xHCI
   0 ajenas. Marcador `CHASEOS_RUST_USB_HID_LOCKS_OK`.
   Suite: 75 derivados, 74 exigibles, 1 exento ath9k.
   Límites: scroll sin efecto en terminal (resuelto en
   M-456), sin hubs ni ratón HID. Evidencia
   `evidencia/prueba-qemu-m455-usb-hid-locks-2026-12-24.log`.
6o. ✅ M-456 efecto de scroll lock en la terminal
   (2026-12-24): con scroll lock activo la consola GOP no
   desplaza (la fila inferior se reutiliza, el resto queda
   congelado) y el serial recibe todo; el kernel cuenta las
   líneas retenidas y verifica que el contador de
   desplazamientos no se movió entre encender y apagar. En
   QEMU `ayuda` y `eco scroll-congelado` por USB con scroll
   activo: 48 líneas retenidas, congelamiento verificado sí,
   91 teclas, 0 errores, 8 LED código 1, 175 IRQ xHCI
   0 ajenas. Marcador `CHASEOS_RUST_USB_HID_SCROLL_LOCK_OK`.
   Suite: 76 derivados, 75 exigibles, 1 exento ath9k.
   Límites: lo retenido no se repetía en pantalla al apagar
   (resuelto en M-459), sin hubs ni ratón HID. Evidencia
   `evidencia/prueba-qemu-m456-usb-hid-scroll-lock-2026-12-24.log`.
6p. ✅ M-459 repetición de lo retenido al apagar scroll lock
   (2026-12-24): las líneas retenidas se guardan con colores en
   un buffer acotado (64×160, exceso contado como no guardado)
   y al apagar se repiten en la consola GOP en orden; el kernel
   verifica la fila inferior contra la última línea guardada.
   En QEMU: 47 líneas repetidas tras `ayuda`, 48 en total,
   0 no guardadas, verificada sí, 91 teclas, 0 errores, 8 LED
   código 1, 175 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_HID_SCROLL_REPLAY_OK`. Suite: 77
   derivados, 76 exigibles, 1 exento ath9k. Límites: tope de
   64 líneas por episodio, sin hubs ni ratón HID. Evidencia
   `evidencia/prueba-qemu-m459-usb-hid-scroll-replay-2026-12-24.log`.
6q. ✅ M-462 ratón HID USB segundo dispositivo/puerto
   (2026-12-24): enumeración boot proto 2 sobre el mismo
   xHCI (ranura/EP0/contextos/endpoint propios), informes
   persistentes demultiplexados por TRB en sondeo y en la
   espera del SET_REPORT; sin segundo dispositivo se declara
   y el teclado sigue. En QEMU: puerto 6, ranura 2, 4
   informes, dx 30, dy 30, botones vistos 1, 0 errores,
   85 teclas, 179 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_MOUSE_OK`. Suite: 78 derivados, 77
   exigibles, 1 exento ath9k (cierre con ensanche declarado
   de calibración por carga). Límites: sin hubs, el ratón
   aún no mueve el cursor GOP. Evidencia
   `evidencia/prueba-qemu-m462-usb-mouse-2026-12-24.log`.
6r. ✅ M-464 ratón USB mueve el cursor GOP visible
   (2026-12-24): informes HID sumados en `pointer_poll`, la
   misma ruta del PS/2, con dy HID positivo hacia abajo y
   botones combinados; el segundo `usb` verifica píxeles y
   desplazamiento completo aplicado antes del marcador
   `CHASEOS_RUST_USB_MOUSE_CURSOR_OK`. En QEMU: 4 informes,
   dx/dy 30/30 aplicados 30 de 30, 2 movimientos, posición
   x=670 y=430, píxeles 106/106, captura PPM externa con los
   65 blancos desplazados 30,30 y fondo anterior restaurado,
   90 teclas, 178 IRQ xHCI 0 ajenas. Suite: 79 derivados, 78
   exigibles, 1 exento ath9k (cierre con ensanche declarado
   de calibración por carga, 516 ticks/s). Límites: sin hubs,
   cursor por software. Evidencia
   `evidencia/prueba-qemu-m464-usb-mouse-cursor-2026-12-24.log`.
6s. ✅ M-465 desconexión en caliente del ratón USB
   (2026-12-24): evento de cambio de puerto xHCI distinguido
   por puerto (teclado/ratón/ajeno); ratón retirado (CCS=0)
   apaga solo el ratón, limpia PORTSC y deja vivos teclado,
   IRQ y cursor; TRB del ratón fallado con puerto vacío
   cuenta como desconexión, no como error. En QEMU
   `device_del usbmouse`: puerto 6 anunciado, `eco
   tras-raton-fuera` por teclado USB tras retirarlo (teclas
   91 a 112, 21 tras la desconexión, 0 errores), cursor
   106/106 y PPM con los mismos 65 blancos en 671,432,
   222 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK`. Suite: 80 derivados,
   79 exigibles, 1 exento ath9k, sin ensanche (963 ticks/s).
   Límites: sin hubs, sin re-conexión en caliente del ratón.
   Evidencia
   `evidencia/prueba-qemu-m465-usb-mouse-hotunplug-2026-12-24.log`.
6t. ✅ M-466 reconexión en caliente del ratón USB
   (2026-12-24): con el ratón retirado, un puerto raíz nuevo
   con CCS marca pendiente y el sondeo re-enumera solo el
   ratón sobre el estado persistente (Disable Slot de la
   ranura vieja, DMA propios re-inicializados, contadores
   acumulativos, informe del teclado diferido durante la
   espera), sin detener el controlador ni re-enumerar el
   teclado. En QEMU `device_add usb-mouse`: volvió por el
   puerto 7 (salió del 6), ranura 2 liberada y reusada,
   4 informes tras reconectar (dx/dy 40/40 aplicados),
   `eco tras-raton-vuelto` por teclado USB (teclas 111 a
   133, 22 tras la reconexión, 0 errores), cursor 106/106
   y PPM con 65 blancos desplazados neto 10,10 (671,432 a
   681,442), 272 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK`. Suite: 81 derivados,
   80 exigibles, 1 exento ath9k, sin ensanche (993 ticks/s).
   Límites: sin hubs, sin reintento automático si no
   verifica. Evidencia
   `evidencia/prueba-qemu-m466-usb-mouse-hotplug-2026-12-24.log`.
6u. ✅ M-467 clic del ratón USB sobre botones de la consola
   (2026-12-24): comando `botones` con panel `[ayuda]
   [version] [reloj] [limpiar]` en celdas amarillas; el
   flanco izquierdo USB encola solo sobre botón entre
   corchetes de la lista permitida (texto plano no ejecuta,
   PS/2 no encola) y la terminal en reposo con línea vacía
   resalta en verde, verifica el pixel GOP y ejecuta el
   comando; con texto sin ejecutar se declara ignorado. En
   QEMU: objetivo x=150 y=747 (celda col 8 fila 41) desde
   x=680 y=440, clic en col 12 fila 41, resaltado verificado
   sí, `version` ejecutada una vez más, PPM externa con
   1377 píxeles verdes, encolados 1 activados 1 ignorados 0,
   133 teclas USB 0 errores, 285 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_MOUSE_CLICK_OK`. Suite: 82 derivados,
   81 exigibles, 1 exento ath9k, sin ensanche (996 ticks/s).
   Límites: solo panel y lista cerrada, un clic encolado,
   sin doble clic ni arrastre, sin hubs. Evidencia
   `evidencia/prueba-qemu-m467-usb-mouse-click-2026-12-24.log`.
6v. ✅ M-468 desconexión en caliente del teclado USB
   (2026-12-24): el cambio de puerto del teclado sin CCS lo
   apaga solo a él (sin repetición ni TRB nuevo; TRB o
   SET_REPORT fallados con el puerto vacío cuentan como
   retiro, no error), pero el anillo de eventos, la IRQ xHCI
   y el sondeo siguen vivos solo para el ratón USB y el
   cursor GOP. Con el puerto vacío, `usb` informa estado con
   informes del ratón tras el retiro; con CCS de vuelta se
   declara y `usb` re-enumera completo. En QEMU
   `device_del usbkbd`: puerto 5, 3 informes del ratón tras
   retirar el teclado, cursor 106/106, 133 teclas USB
   0 errores, 289 IRQ xHCI 0 ajenas. Marcador
   `CHASEOS_RUST_USB_HID_HOTUNPLUG_OK`. Suite: 83 derivados,
   82 exigibles, 1 exento ath9k, sin ensanche (1006 ticks/s).
   Límites: sin re-enumeración en caliente del teclado
   todavía, sin hubs. Evidencia
   `evidencia/prueba-qemu-m468-usb-hid-hotunplug-2026-12-24.log`.
6w. ✅ M-473/M-480 reconexión en caliente del teclado USB
   (2026-12-24): al volver con CCS en un puerto raíz, el
   sondeo re-enumera solo el teclado (Disable Slot de la
   ranura vieja, DMA reusados) sin re-enumerar el ratón
   USB ni perder el cursor GOP; simétrico a M-466. En
   QEMU `device_add usb-kbd`: puerto 8, 24 teclas tras la
   reconexión con eco tecleado por el teclado reconectado,
   3 informes del ratón tras la reconexión, cursor 106/106,
   157 teclas USB en total. Marcador
   `CHASEOS_RUST_USB_HID_HOTPLUG_OK`. Suite: 84 derivados,
   83 exigibles, 1 exento ath9k, sin ensanche (978 ticks/s).
   Límites: sin hubs, un teclado boot en puerto raíz, sin
   WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m480-usb-hid-hotplug-2026-12-24.log`.
6x. ✅ M-481 doble clic del ratón USB sobre botones de la
   consola (2026-12-24): el primer clic espera una ventana
   de 700 ticks APIC; el segundo clic sobre el mismo botón
   en esa ventana activa una sola vez marcado doble, con
   resaltado cian verificado por píxel y PPM; sin segundo
   clic se activa simple al vencer la ventana. En QEMU:
   intervalo 320 de 700 ticks, activados 2 (1 simple y
   1 doble), ignorados 0, 1377 píxeles cian. Marcador
   `CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK`. Suite: 85
   derivados, 84 exigibles, 1 exento ath9k, sin ensanche
   (1016 ticks/s). Límites: sin arrastre todavía, sin
   hubs, sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m481-usb-mouse-double-click-2026-12-24.log`.
6y. ✅ M-482 arrastre del ratón USB con el botón izquierdo
   mantenido (2026-12-24): alejarse 24 px o más con el
   botón pulsado convierte el gesto en arrastre, cancela
   el clic de arranque (arrastrar desde un botón no lo
   ejecuta) y al soltar resalta en naranja las celdas
   recorridas, verificadas por píxel y PPM. En QEMU:
   desde (150,747) hasta (250,799), dx 100 dy 52 (borde
   inferior recortó), distancia 112 px, 2 movimientos con
   botón, 1 clic cancelado, `version` no ejecutada, 1620
   píxeles naranjas. Marcador
   `CHASEOS_RUST_USB_MOUSE_DRAG_OK`. Suite: 86 derivados,
   85 exigibles, 1 exento ath9k, sin ensanche
   (924 ticks/s). Límites: resalta celdas, aún no mueve
   ventanas ni selecciona texto, sin hubs, sin WiFi real
   todavía. Evidencia
   `evidencia/prueba-qemu-m482-usb-mouse-drag-2026-12-24.log`.
6z. ✅ M-483 selección de texto con el arrastre USB copiada
   al portapapeles del kernel (2026-12-24): al soltar, las
   celdas entre arranque y fin se copian en orden de
   lectura a un portapapeles de 512 bytes (filas unidas
   con ` | `); comando `portapapeles` y contadores en
   `usb`. En QEMU: 113 bytes copiados desde dentro de
   `[version]` (`sion] [reloj] [limpiar] | boton version
   en celda col 8 fila 41... | chase>`), 1 copia, mismo
   texto leído con `portapapeles`. Marcador
   `CHASEOS_RUST_USB_MOUSE_SELECT_OK`. Suite: 87 derivados,
   86 exigibles, 1 exento ath9k, sin ensanche
   (1039 ticks/s). Límites: copiar sí, pegar todavía no,
   sin hubs, sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m483-usb-mouse-select-2026-12-24.log`.
6aa. ✅ M-485 pegar el portapapeles en la línea con Ctrl-V
   (2026-12-24): inserción en el cursor, solo imprimibles,
   tope de línea 128 bytes con truncado declarado, pegar
   no ejecuta; contadores en `usb`. En QEMU: 113 de 113
   bytes insertados, truncado no, 1 pegado, línea visible
   tras el prompt y limpia con Ctrl-U. Marcador
   `CHASEOS_RUST_USB_MOUSE_PASTE_OK`. Suite: 88 derivados,
   87 exigibles, 1 exento ath9k, sin ensanche
   (1007 ticks/s). Límites: línea topada a 128 bytes, sin
   hubs, sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m485-usb-mouse-paste-2026-12-24.log`.
6ab. ✅ M-488 cortar la línea al portapapeles con Ctrl-X
   (2026-12-24): Lucas autorizó seguir el clon pese a la
   alerta que bloqueó M-487. Ctrl-X copia la línea completa
   (tope 128) al portapapeles de 512 y la limpia sin
   ejecutar. En QEMU: 113 bytes cortados, 1 corte, línea en
   0 y texto releído con `portapapeles`. Marcador
   `CHASEOS_RUST_TERMINAL_CUT_OK`. Suite: 89 derivados, 88
   exigibles, 1 exento ath9k, 1000 ticks/s. Límites: sin
   hubs, sin WiFi real todavía. Evidencia
   `evidencia/prueba-qemu-m488-terminal-cut-2026-12-24.log`.
   Siguiente paso: init reducido de Chase Go en espacio de
   usuario; WiFi chip por chip sigue esperando hardware real.
6ac. ✅ M-489 llamada 14 sistema para el init de Chase Go
   (2026-12-24): selector 0 RAM usable MiB, 1 región mayor
   MiB, 2 arena MiB, 3 arena usada KiB, 4 regiones del
   mapa UEFI; otro selector `-22`. Es lo que el init
   reducido necesita para sugerir modelo local o API según
   el equipo (en el anfitrión lee `/proc/meminfo`; aquí no
   hay `/proc`). Versión de la ventanilla `0x000C0017`.
   En QEMU: RAM 198 MiB, región mayor 163 MiB, arena
   64 MiB usada 14 KiB, 125 regiones, selector inválido
   `-22`, verificado también desde anillo 3 antes de salir
   42; `chase-init-go` documenta el contrato y prueba sus
   umbrales de sugerencia en el anfitrión. Marcador
   `CHASEOS_RUST_INIT_SYSINFO_OK`. Suite: 90 derivados, 89
   exigibles, 1 exento ath9k, 998 ticks/s, EFI 614912
   bytes. Límites: el binario Go aún no corre encima (sin
   ELF ni relocalización), sin hubs, sin WiFi real todavía.
   Evidencia
   `evidencia/prueba-qemu-m489-init-sysinfo-2026-12-24.log`.
   Siguiente paso: un init CHX1 de prueba que junte
   argumentos (llamada 13), RAM (llamada 14) y la
   sugerencia impresa en terminal, como ensayo del init
   Go reducido; WiFi chip por chip sigue esperando
   hardware real.
6ad. ✅ M-490 init CHX1 de prueba (2026-12-24): INIT.CHX
   (2153 bytes, codigo 585, datos 1536, clusters FAT
   16→17→18) junta argumentos (llamada 13, exige
   "chase-init" exacto), RAM usable (llamada 14 selector
   0) y la sugerencia impresa con los umbrales de
   chase-init-go (0 desconocida sale 82, <2048 humilde
   78, <4096 pequeno 79, <8192 mediano 80, resto grande
   81); el nucleo calcula el tramo esperado desde su
   cuenta de RAM y solo emite el marcador si coincide.
   En QEMU: argumentos chase-init, sugerencia equipo
   humilde, salida 78, 7 llamadas, RAM 198 MiB. Marcador
   `CHASEOS_RUST_INIT_CHX_OK`. Suite: 91 derivados, 90
   exigibles, 1 exento ath9k, 996 ticks/s, EFI 615424
   bytes. Limites: ensayo CHX1, el binario Go aun no
   corre encima (sin ELF ni relocalizacion), sin hubs,
   sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m490-init-chx-2026-12-24.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado) o la primera ventanilla que le falte
   (reloj/fecha legible); WiFi chip por chip sigue
   esperando hardware real.
6ae. ✅ M-491 llamada 15 reloj para el init (2026-12-24):
   selector 0 fecha RTC AAAAMMDD, 1 hora RTC HHMMSS en
   24 horas segun CMOS, 2 segundos desde el arranque
   (ticks APIC a 1000 Hz); otro selector `-22`, RTC fuera
   de rango `-5` sin inventar fecha. Lectura consistente
   `rtc_now` compartida con el comando `reloj` (doble
   lectura coincidente, BCD/binario y 12/24 horas).
   Version de la ventanilla `0x000C0018`. En QEMU: fecha
   20261225, hora 31735, arranque 3 s, selector invalido
   `-22`, verificado tambien desde anillo 3 antes de
   salir 42; `chase-init-go` documenta el contrato.
   Marcador `CHASEOS_RUST_INIT_CLOCK_OK`. Suite: 92
   derivados, 91 exigibles, 1 exento ath9k, 1000 ticks/s,
   EFI 616960 bytes. Limites: fecha y hora son dos
   lecturas (a medianoche pueden diferir de dia), RTC de
   solo lectura, sin zona horaria (UTC segun CMOS), el
   binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m491-init-clock-2026-12-24.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado) o la siguiente ventanilla que le falte
   (escritura de archivos o red para el init); WiFi chip
   por chip sigue esperando hardware real.
6af. ✅ M-493 llamada 16 registro fechado para el init
   (2026-12-24): linea imprimible de 1 a 128 bytes anexada
   a un registro acotado de 4096 bytes en memoria, con
   prefijo del nucleo (fecha/hora RTC, segundos desde el
   arranque y pid); no imprimible o longitud fuera de
   rango `-22`, bufer fuera del rango del proceso `-14`,
   sin caber entera `-28` sin escritura parcial, comando
   `registro` relee. Version de la ventanilla
   `0x000C0019`. En QEMU: anexado 62 bytes desde anillo 0,
   rechazos `-22`, linea del init desde anillo 3 con su
   pid antes de salir 42, `registro` mostro 3 lineas y
   185 bytes; `chase-init-go` documenta el contrato.
   Marcador `CHASEOS_RUST_INIT_LOG_OK`. Suite: 93
   derivados, 92 exigibles, 1 exento ath9k, 1001 ticks/s,
   EFI 621568 bytes. Limites: solo memoria (se pierde al
   apagar), sin rotacion ni persistencia en disco todavia,
   el binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m493-init-log-2026-12-24.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), persistir el registro en disco acotado o la
   ventanilla de red para el init; WiFi chip por chip
   sigue esperando hardware real.
6ag. ✅ M-495 llamada 17 leer registro para el init
   (2026-12-24): copia la cola final mas reciente del
   registro fechado (capacidad 1..=256) al bufer del
   proceso y devuelve el total guardado, con truncamiento
   del principio declarado si el total supera la
   capacidad; capacidad fuera de rango `-22`, bufer fuera
   del rango del proceso `-14`, sin copiar nada en los
   rechazos. Version de la ventanilla `0x000C001A`. En
   QEMU: total 62 copiados 62 desde anillo 0, el programa
   de anillo 3 releyo la cola de 256 (primer byte `[`,
   ultimo salto) y rechazo capacidad 257 y puntero al
   nucleo, y el nucleo exigio la cola corta de 16 exacta
   con total 185; `chase-init-go` documenta el contrato.
   Marcador `CHASEOS_RUST_INIT_LOG_READ_OK`. Suite: 94
   derivados, 93 exigibles, 1 exento ath9k, 1000 ticks/s,
   EFI 622080 bytes. Limites: solo cola final acotada sin
   paginar, registro solo en memoria sin rotacion ni
   disco, el binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m495-init-log-read-2026-12-24.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), rotacion o persistencia del registro en
   disco acotado, o la ventanilla de red para el init;
   WiFi chip por chip sigue esperando hardware real.
6ah. ✅ M-498 rotacion del registro fechado del init
   (2026-12-24): si una linea nueva no cabe entera en los
   4096 bytes, el nucleo descarta lineas completas mas
   viejas hasta que quepa (nunca una cortada a medias) y
   cuenta las descartadas, en vez de devolver `-28`
   perdiendo lo nuevo; `registro` muestra las rotadas
   fuera. Version de la ventanilla `0x000C001B`. En QEMU:
   80 lineas numeradas largas por la llamada 16 sin
   rechazos, guardadas 31, bytes 3999, rotadas fuera 51,
   ultima (079) entera y primera (000) fuera, empieza en
   `[` y termina en salto; `registro`: lineas 32, bytes
   4061 de 4096, rotadas fuera 51. Marcador
   `CHASEOS_RUST_INIT_LOG_ROTATE_OK`. Suite: 95 derivados,
   94 exigibles, 1 exento ath9k, 961 ticks/s. Limites:
   registro solo en memoria sin disco todavia, el binario
   Go aun no corre encima (sin ELF ni relocalizacion),
   sin hubs, sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m498-init-log-rotate-2026-12-24.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), persistencia del registro en disco acotado,
   o la ventanilla de red para el init; WiFi chip por chip
   sigue esperando hardware real.

6ai. ✅ M-499 llamada 18 red para el init (2026-12-24):
   primera ventanilla de red del init, de solo lectura:
   selector 0 = 1 si hay virtio-net legacy en PCI o 0 si
   no, buscada sin inicializarla ni tocar sus registros;
   1 = entradas guardadas en la cache DNS, 2 = desalojos,
   3 = capacidad (8); otro selector `-22`. Sin fingir
   enlace ni IP: el DHCP de hoy vive dentro del comando
   `red` y todavia no deja estado persistente. Version de
   la ventanilla `0x000C001C`. En QEMU: presente 1, cache
   dns entradas 5, desalojos 1, capacidad 8, selector
   invalido `-22`, verificado tambien desde anillo 3 antes
   de salir 42; `chase-init-go` documenta el contrato.
   Marcador `CHASEOS_RUST_INIT_NET_OK`. Suite: 96
   derivados, 95 exigibles, 1 exento ath9k, 994 ticks/s,
   EFI 624640 bytes. Limites: solo presencia y contadores,
   sin resolucion ni conexion desde el init todavia, el
   binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m499-init-net-2026-12-24.log`.
   Siguiente paso: resolucion DNS o estado DHCP persistente
   para el init, compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado) o persistencia del registro en disco acotado;
   WiFi chip por chip sigue esperando hardware real.

6aj. ✅ M-500 estado DHCP persistente para el init
   (2026-12-24): el Ack DHCP confirmado guarda en el
   nucleo el arriendo completo (ip, mascara, puerta, dns,
   servidor, segundos) con el tick APIC de adquisicion, y
   la llamada 18 lo entrega de solo lectura: 4 = vigente
   1/0, 5..9 = ip/mascara/puerta/dns/servidor
   empaquetados, 10 = arriendo total s, 11 = restante s
   por ticks. Sin arriendo vigente todo 0: ni IP inventada
   ni vencido como vivo. Version de la ventanilla
   `0x000C001D`. En QEMU: arriendo guardado ip 10.0.2.15
   puerta 10.0.2.2 dns 10.0.2.3 arriendo s 86400,
   vigente 1 con restante 86400 verificado en anillo 0 y
   anillo 3 antes de salir 42; `chase-init-go` documenta
   el contrato. Marcador `CHASEOS_RUST_INIT_DHCP_OK`.
   Suite: 97 derivados, 96 exigibles, 1 exento ath9k,
   991 ticks/s, EFI 626688 bytes. Limites: sin renovacion
   automatica todavia, sin resolucion ni conexion desde el
   init todavia, el binario Go aun no corre encima (sin
   ELF ni relocalizacion), sin hubs, sin WiFi real
   todavia. Evidencia
   `evidencia/prueba-qemu-m500-init-dhcp-2026-12-24.log`.
   Siguiente paso: resolucion DNS para el init sobre el
   arriendo guardado, renovacion del arriendo, compilar el
   init Go reducido para este espacio de usuario
   (ELF/relocalizacion o formato CHX ampliado) o
   persistencia del registro en disco acotado; WiFi chip
   por chip sigue esperando hardware real.

6ak. ✅ M-501 resolucion DNS desde cache para el init
   (2026-12-25): la llamada 19 recibe el nombre de texto
   (1..=62 bytes, sin punto final), lo valida entero,
   normaliza mayusculas y lo convierte a formato de cable
   antes de tocar la cache DNS; devuelve la IPv4 A
   empaquetada si esta cacheada y vigente, o 0 si no esta
   o vencio, sin inventar direccion. Invalido -22, bufer
   fuera de rango anillo 3 -14. Todavia no consulta la red
   desde el init. Version de la ventanilla `0x000C001E`.
   En QEMU: alias.example.com -> 93.184.215.14 desde cache
   en anillo 0 y anillo 3 antes de salir 42,
   noexiste.example.com -> 0.0.0.0, invalido -22;
   `chase-init-go` documenta el contrato. Marcador
   `CHASEOS_RUST_INIT_DNS_CACHE_OK`. Suite: 98 derivados,
   97 exigibles, 1 exento ath9k, 1001 ticks/s, EFI 628224
   bytes. Limites: solo cache, sin consulta por la red
   desde el init, sin renovacion DHCP automatica, sin
   conexion desde el init, el binario Go aun no corre
   encima (sin ELF ni relocalizacion), sin hubs, sin WiFi
   real todavia. Evidencia
   `evidencia/prueba-qemu-m501-init-dns-cache-2026-12-25.log`.
   Siguiente paso: consulta DNS por la red desde el init
   sobre el arriendo guardado, renovacion del arriendo,
   compilar el init Go reducido para este espacio de
   usuario (ELF/relocalizacion o formato CHX ampliado) o
   persistencia del registro en disco acotado; WiFi chip
   por chip sigue esperando hardware real.

6al. ✅ M-502 resolucion DNS por la red para el init
   (2026-12-25): el comando `red`, con ARP verificado,
   deja la tarjeta virtio-net persistente (io, colas,
   MAC propia y de la puerta, indices) y la llamada 20
   resuelve el nombre de texto mirando primero la cache
   y, si no esta, consultando por UDP al DNS del
   arriendo guardado con verificacion entera, CNAME y
   reintento acotado, guardando la respuesta con su TTL.
   Cero honesto sin tarjeta/arriendo/respuesta, invalido
   -22, bufer fuera de rango anillo 3 -14. Version de la
   ventanilla `0x000C001F`. En QEMU: init.example.com ->
   93.184.215.17 en anillo 0 (segunda desde cache) e
   init3.example.com -> 93.184.215.18 en anillo 3 antes
   de salir 42, con exactamente una trama por nombre en
   el conteo DNS de la prueba; `chase-init-go` documenta
   el contrato. Marcador `CHASEOS_RUST_INIT_DNS_NET_OK`.
   Suite: 99 derivados, 98 exigibles, 1 exento ath9k,
   999 ticks/s, EFI 630784 bytes. Limites: la tarjeta se
   inicia en el comando `red`, no desde el init todavia;
   sin renovacion DHCP automatica, sin conexion TCP
   desde el init, el binario Go aun no corre encima (sin
   ELF ni relocalizacion), sin hubs, sin WiFi real
   todavia. Evidencia
   `evidencia/prueba-qemu-m502-init-dns-red-2026-12-25.log`.
   Siguiente paso: conexion TCP desde el init sobre la
   tarjeta persistente (o renovacion del arriendo),
   compilar el init Go reducido para este espacio de
   usuario (ELF/relocalizacion o formato CHX ampliado) o
   persistencia del registro en disco acotado; WiFi chip
   por chip sigue esperando hardware real.


6am. ✅ M-503 conexion TCP para el init (2026-12-25): la
   llamada 21 recibe IPv4 empaquetada y puerto destino y,
   sobre la tarjeta persistente (M-502) con arriendo
   vigente (M-500), abre TCP de verdad: SYN con puerto
   origen e ISN distintos por llamada, SYN-ACK verificado
   (ack = seq+1, checksums, IP/puerto exactos; cliente
   TCP generalizado a destino/puertos por argumento) y
   cierre FIN+ACK con ACK del par verificado. Devuelve 1
   si conecto y cerro, 0 honesto sin tarjeta/arriendo/
   respuesta, -22 IP cero o puerto fuera de rango sin
   trama. Version de la ventanilla `0x000C0020`. En QEMU:
   10.0.2.100:80 devolvio 1 en anillo 0 y anillo 3 antes
   de salir 42; medido, las conexiones vacias no llegan
   al servidor del anfitrion (conteo local 1, solo el
   HTTP de `red`), responde el par de la red de usuario.
   Marcador `CHASEOS_RUST_INIT_TCP_OK`. Suite: 100
   derivados, 99 exigibles, 1 exento ath9k, 990 ticks/s,
   EFI 632832 bytes. Limites: sin datos de aplicacion
   todavia, tarjeta iniciada en `red` y no desde el init,
   sin renovacion DHCP automatica, el binario Go aun no
   corre encima (sin ELF ni relocalizacion), sin hubs,
   sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m503-init-tcp-2026-12-25.log`.
   Siguiente paso: enviar/recibir datos sobre esta
   conexion (peticion acotada del init y respuesta en su
   bufer), renovacion del arriendo, compilar el init Go
   reducido para este espacio de usuario
   (ELF/relocalizacion o formato CHX ampliado) o
   persistencia del registro en disco acotado; WiFi chip
   por chip sigue esperando hardware real.

6an. ✅ M-505 intercambio TCP para el init (2026-12-25,
   cerrando M-504 bloqueada por timeout con el trabajo sin
   publicar): la llamada 22 recibe bufer fijo de 536 bytes
   (cabecera destino IPv4|puerto, longitud peticion
   1..=256, capacidad respuesta 1..=256; 256+256 datos),
   envia la peticion tras apreton verificado sobre tarjeta
   persistente y arriendo vigente, copia la respuesta en
   orden de seq hasta la capacidad y cierra verificado.
   Devuelve bytes copiados, 0 honesto sin tarjeta/
   arriendo/respuesta/cierre, -22 destino o longitudes
   invalidos, -14 bufer fuera de rango. Version de la
   ventanilla `0x000C0021` (corregido el byte de version
   de la prueba, que comparaba 0x20). En QEMU: anillo 0
   10.0.2.101:8080 recibidos 102 marca si, anillo 3 igual
   con repeticion del nucleo en 8082; servidor local
   conto 4 conexiones con datos por ruta /, /init0,
   /init3, /init3k (guestfwd reenvia con datos; las vacias
   de la llamada 21 no). Medido: la segunda corrida de
   `usuario` sale 99 por verificaciones de una sola vez
   (ya en M-503) y no repite el intercambio: conteo
   honesto 4, no 6. Marcador
   `CHASEOS_RUST_INIT_TCP_DATA_OK`. Suite: 101 derivados,
   100 exigibles, 1 exento ath9k, 996 ticks/s, EFI 638464
   bytes. Limites: 256 bytes por llamada sin
   retransmision ni conexion persistente entre llamadas,
   tarjeta iniciada en `red` y no desde el init, sin
   renovacion DHCP automatica, el binario Go aun no corre
   encima (sin ELF ni relocalizacion), sin hubs, sin WiFi
   real todavia. Evidencia
   `evidencia/prueba-qemu-m505-init-tcp-datos-2026-12-25.log`.
   Siguiente paso: renovacion del arriendo DHCP, iniciar
   la tarjeta desde el init, compilar el init Go reducido
   para este espacio de usuario (ELF/relocalizacion o
   formato CHX ampliado) o persistencia del registro en
   disco acotado; WiFi chip por chip sigue esperando
   hardware real.

6ao. ✅ M-506 renovacion del arriendo DHCP para el init
   (2026-12-25): la llamada 23, sin argumentos (otro valor
   -22 sin trama), manda Request broadcast con la IP y el
   servidor guardados sobre la tarjeta persistente, xid
   distinto por llamada; solo un Ack verificado actualiza
   el arriendo y el tick de adquisicion y devuelve los
   segundos restantes. Un NAK verificado invalida el
   arriendo y devuelve 0, igual que sin tarjeta, sin
   arriendo guardado o sin respuesta. Funciona con el
   arriendo vencido mientras quede guardado. Version de la
   ventanilla `0x000C0022`. En QEMU: devolvio 86400
   restante s 86400 en anillo 0, anillo 3 y repeticion del
   nucleo. Marcador `CHASEOS_RUST_INIT_DHCP_RENEW_OK`.
   Suite: 102 derivados, 101 exigibles, 1 exento ath9k,
   989 ticks/s, EFI 640000 bytes. Limites: sin temporizador
   automatico (el init mira el selector 11 de la llamada
   18), tarjeta iniciada en `red` y no desde el init, el
   binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m506-init-dhcp-renovar-2026-12-25.log`.
   Siguiente paso: iniciar la tarjeta desde el init,
   compilar el init Go reducido para este espacio de
   usuario (ELF/relocalizacion o formato CHX ampliado) o
   persistencia del registro en disco acotado; WiFi chip
   por chip sigue esperando hardware real.

6ap. ✅ M-507 inicio de la tarjeta desde el init
   (2026-12-25): la llamada 24, sin argumentos (otro valor
   -22 sin tocar la tarjeta), busca la virtio-net legacy en
   PCI, la reinicia, negocia la MAC, monta colas RX/TX,
   hace el DORA DHCP completo verificado con xid distinto
   por llamada y aprende la MAC de la puerta del arriendo
   con ARP verificado a esa puerta desde la IP arrendada,
   sin suponer la red de la prueba. Tarjeta y arriendo
   quedan persistentes para las llamadas 18 a 23 y devuelve
   los segundos restantes; si ya estaba viva la reinicia y
   reemplaza el estado (colas anteriores en la arena sin
   reutilizar, declarado). Sin tarjeta o sin respuesta
   DHCP/ARP devuelve 0 honesto y la tarjeta no queda viva.
   Version de la ventanilla `0x000C0023`. En QEMU: devolvio
   86400 restante s 86400 en anillo 0, anillo 3 (con DNS,
   TCP y renovacion corriendo sobre la tarjeta que ella
   dejo) y repeticion del nucleo. Marcador
   `CHASEOS_RUST_INIT_NET_START_OK`. Suite: 103 derivados,
   102 exigibles, 1 exento ath9k, 978 ticks/s, EFI 643584
   bytes. Limites: solo virtio-net legacy, sin temporizador
   automatico de renovacion, el binario Go aun no corre
   encima (sin ELF ni relocalizacion), sin hubs, sin WiFi
   real todavia. Evidencia
   `evidencia/prueba-qemu-m507-init-red-iniciar-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), persistencia del registro en disco acotado, o
   temporizador de renovacion DHCP en el nucleo; WiFi chip
   por chip sigue esperando hardware real.

6aq. ✅ M-508 detencion de la tarjeta desde el init
   (2026-12-25): la llamada 25, sin argumentos (otro valor
   -22 sin tocar la tarjeta), reinicia el dispositivo
   virtio-net (estado 0) y limpia todo el estado
   persistente (tarjeta, colas, MAC propia y de la puerta,
   indices y arriendo DHCP guardado); las llamadas 18 a 23
   vuelven a responder 0 honesto hasta un nuevo inicio con
   la llamada 24. Devuelve 1 si estaba viva y quedo
   detenida, o 0 si ya estaba detenida. Cierre del ciclo
   de vida del controlador bajo demanda (iniciar/detener).
   Version de la ventanilla `0x000C0024` (actualizados
   kernel, programa de anillo 3 y programa CHX de la
   prueba). En QEMU: devolvio 1, segunda 0, arriendo tras
   detener 0 y reinicio 86400 en anillo 0, anillo 3 y
   repeticion del nucleo. Marcador
   `CHASEOS_RUST_INIT_NET_STOP_OK`. Suite: 104 derivados,
   103 exigibles, 1 exento ath9k, 990 ticks/s, EFI
   645632 bytes. Limites: sin DHCP Release (el arriendo
   vence solo en el servidor), colas en la arena sin
   reutilizar por ciclo, solo virtio-net legacy, sin
   temporizador automatico de renovacion, el binario Go
   aun no corre encima (sin ELF ni relocalizacion), sin
   hubs, sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m508-init-red-detener-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), persistencia del registro en disco acotado, o
   temporizador de renovacion DHCP en el nucleo; WiFi chip
   por chip sigue esperando hardware real.


6ar. ✅ M-509 liberacion del arriendo DHCP desde el init
   (2026-12-25): la llamada 26, sin argumentos (otro valor
   -22 sin trama ni tocar el arriendo), manda un DHCP
   Release (tipo 7) unicast al servidor guardado desde la
   IP arrendada (ciaddr, opcion 54) por la MAC de la
   puerta aprendida, con xid distinto por llamada; solo
   si la trama salio de verdad (anillo TX usado) limpia
   el arriendo guardado sin detener la tarjeta y devuelve
   1, o 0 honesto sin tarjeta, sin arriendo o sin envio.
   Tras liberar, los selectores 4/5/11 y renovar vuelven
   a 0 y un nuevo inicio readquiere. Cierra el limite
   declarado de M-508 (detener sin avisar al servidor).
   Version de la ventanilla `0x000C0025` (actualizados
   kernel, programa de anillo 3 y programa CHX de la
   prueba). En QEMU: devolvio 1, segunda 0, arriendo tras
   liberar 0 y reinicio 86400 en anillo 0, anillo 3 y
   repeticion del nucleo. Marcador
   `CHASEOS_RUST_INIT_DHCP_RELEASE_OK`. Suite: 105
   derivados, 104 exigibles, 1 exento ath9k, 1004 ticks/s,
   EFI 647680 bytes. Limites: el Release no tiene
   respuesta, asi que el procesamiento del servidor no
   se verifica; colas en la arena sin reutilizar por
   ciclo, solo virtio-net legacy, sin temporizador
   automatico de renovacion, el binario Go aun no corre
   encima (sin ELF ni relocalizacion), sin hubs, sin WiFi
   real todavia. Evidencia
   `evidencia/prueba-qemu-m509-init-dhcp-liberar-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado), persistencia del registro en disco acotado, o
   temporizador de renovacion DHCP en el nucleo; WiFi chip
   por chip sigue esperando hardware real.

6as. ✅ M-510 reloj de renovacion DHCP para el init
   (2026-12-25): la llamada 18 entrega con el selector 12
   los segundos hasta que toque renovar, con el T1 clasico
   de DHCP (la mitad del arriendo desde la adquisicion), y
   con el selector 13 si la renovacion ya toca (1 pasado
   el T1, incluido un arriendo vencido pero guardado que
   la llamada 23 todavia renueva; 0 si no). Sin arriendo
   guardado ambos devuelven 0, y el selector 13 distingue
   toca ya (12 en 0 y 13 en 1) de no hay arriendo (ambos
   en 0). El init puede dormir hasta el T1 en vez de
   sondear el selector 11; paso previo al temporizador
   automatico. Version de la ventanilla `0x000C0026`
   (actualizados kernel, programa de anillo 3 y programa
   CHX de la prueba). En QEMU: toca en s 43200, debida 0 y
   restante s 86400 en anillo 0, anillo 3 y repeticion del
   nucleo. Marcador
   `CHASEOS_RUST_INIT_DHCP_RENEW_DUE_OK`. Suite: 106
   derivados, 105 exigibles, 1 exento ath9k, 997 ticks/s,
   EFI 648704 bytes. Limites: sin temporizador automatico
   en el nucleo todavia (el init renueva con la llamada
   23), colas en la arena sin reutilizar por ciclo, solo
   virtio-net legacy, el binario Go aun no corre encima
   (sin ELF ni relocalizacion), sin hubs, sin WiFi real
   todavia. Evidencia
   `evidencia/prueba-qemu-m510-init-dhcp-renovacion-debida-2026-12-25.log`.
   Siguiente paso: temporizador de renovacion DHCP en el
   nucleo usando este reloj, compilar el init Go reducido
   para este espacio de usuario (ELF/relocalizacion o
   formato CHX ampliado), o persistencia del registro en
   disco acotado; WiFi chip por chip sigue esperando
   hardware real.

6at. ✅ M-511 temporizador automatico de renovacion DHCP
   (2026-12-25): la llamada 27 arma un disparo unico para
   el T1 (selector 1 devuelve los segundos hasta el
   disparo, 0 desarma, 2 consulta, 3 cuenta disparos;
   selector o argumento invalido -22 sin cambiar nada).
   Al llegar el T1 el reposo de la terminal renueva solo
   con el Request verificado de la llamada 23, cuenta el
   disparo y se desarma; el init rearma tras cada
   renovacion. Sin respuesta reintenta cada 60 s; NAK,
   detener (25) o liberar (26) lo desarma. Version de la
   ventanilla `0x000C0027`. En QEMU el disparo real se
   probo encogiendo el arriendo guardado a 2 s para
   simular el T1: renovo contra el servidor, disparos 1,
   armado de nuevo con toca en s 43200, en anillo 0,
   anillo 3 y repeticion del nucleo. La prueba destapo un
   defecto real corregido: armar con menos de 60 s de
   arranque bloqueaba el primer disparo hasta el minuto
   de encendido por saturacion a cero; resta envolvente.
   Marcador `CHASEOS_RUST_INIT_DHCP_AUTO_RENEW_OK`.
   Suite: 107 derivados, 106 exigibles, 1 exento ath9k,
   1021 ticks/s, EFI 651264 bytes. Limites: disparo en el
   reposo de la terminal y no en IRQ (un comando largo
   lo retrasa), colas en la arena sin reutilizar por
   ciclo, solo virtio-net legacy, el binario Go aun no
   corre encima (sin ELF ni relocalizacion), sin hubs,
   sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m511-init-dhcp-temporizador-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado) o persistencia del registro en disco
   acotado; WiFi chip por chip sigue esperando hardware
   real.

6au. ✅ M-512 persistencia del registro en disco
   (2026-12-25): la llamada 28 sin argumentos escribe el
   registro fechado entero (hasta 4096 bytes) en
   REGISTRO.TXT de la raiz FAT12/16 acotada sobre
   virtio-blk y devuelve los bytes persistidos y
   verificados; argumento invalido -22 sin tocar el
   disco, 0 honesto sin disco/fuera del cerco/vacio. La
   escritura FAT acotada se generalizo a nombre y
   contenido variables en cadena de hasta 8 clusters
   con el mismo diario copia-al-escribir y cadena vieja
   validada sin ciclos. Version de la ventanilla
   `0x000C0028`. En QEMU anillo 0 persistio 62 bytes dos
   veces, anillo 3 persistio desde su programa y la
   repeticion del nucleo persistio el registro rotado
   de 4030 bytes dos veces en 4 clusters; el anfitrion
   verifico REGISTRO.TXT en cadena [4, 14, 19, 20] sobre
   la imagen con ambas FAT coherentes. Marcador
   `CHASEOS_RUST_INIT_LOG_PERSIST_OK`. Suite: 108
   derivados, 107 exigibles, 1 exento ath9k, 1003
   ticks/s, EFI 654336 bytes. Limites: solo raiz 8.3
   FAT12/16 sobre virtio-blk (NVMe/AHCI solo lectura),
   sin diario en disco ni fsck, el binario Go aun no
   corre encima (sin ELF ni relocalizacion), sin hubs,
   sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m512-init-registro-persistido-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para
   este espacio de usuario (ELF/relocalizacion o formato
   CHX ampliado) o leer REGISTRO.TXT al arrancar para
   recuperar la constancia anterior; WiFi chip por chip
   sigue esperando hardware real.

6av. ✅ M-513 recuperacion del registro persistido
   (2026-12-25): la llamada 29 recibe un bufer de 1 a 256
   bytes y el desplazamiento (0 a 4096) empaquetado en el
   mismo argumento, lee REGISTRO.TXT de la raiz FAT12/16
   acotada siguiendo su cadena validada entera (en rango,
   sin repetidos ni ciclos, tamano 1 a 4096 y fin de
   cadena tras el ultimo cluster necesario), copia el
   pedazo pedido y devuelve el tamano total: el init
   recupera la constancia del arranque anterior por
   pedazos acotados. Capacidad o desplazamiento invalido
   -22 y bufer fuera de rango -14 sin leer el disco; sin
   disco, sin archivo o con cadena invalida 0 honesto sin
   copiar nada. Version de la ventanilla `0x000C0029`. En
   QEMU anillo 0 recupero los 62 bytes recien persistidos,
   anillo 3 recupero el primer pedazo antes de salir 42 y
   la repeticion del nucleo recupero el registro rotado
   de 4030 bytes por pedazos (primero, medio en 1024 y
   cola final) byte a byte iguales al de memoria, cadena
   de 4 clusters validada. La primera regresion fallo por
   usar como bufer la pila ya liberada tras el TCP; 256
   bytes reservados en la pila y segunda en verde.
   Marcador `CHASEOS_RUST_INIT_LOG_RECOVER_OK`. Suite:
   109 derivados, 108 exigibles, 1 exento ath9k, 988
   ticks/s, EFI 657920 bytes. Limites: solo raiz 8.3
   FAT12/16 sobre virtio-blk (NVMe/AHCI solo lectura), sin
   fsck, el binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m513-init-registro-recuperado-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario (ELF/relocalizacion o formato CHX
   ampliado) o cargar el registro recuperado en memoria
   al arrancar; WiFi chip por chip sigue esperando
   hardware real.

6aw. ✅ M-517 importacion del registro recuperado
   (2026-12-25): la llamada 30 con rsi en 0 (otro valor
   o selector desconocido -22 sin leer el disco) importa
   con el selector 0, una sola vez por arranque, el
   REGISTRO.TXT en memoria con la lectura FAT acotada
   validada de la llamada 29, exige ASCII imprimible
   con saltos y salto final (si no, 0 honesto sin
   cambiar nada ni marcar importado) y lo fusiona antes
   del registro actual rotando lineas completas mas
   viejas contadas si pasa de 4096; devuelve los bytes
   anteriores que quedaron en memoria, repetir devuelve
   0 sin duplicar y el selector 1 consulta los
   importados. Version de la ventanilla `0x000C0030`.
   En QEMU anillo 0 importo los 62 bytes persistidos
   byte a byte antes del registro actual, anillo 3 no
   duplico y consulto 62 antes de salir 42, y la
   repeticion del nucleo lo exigio con el registro
   rotado de 4030 bytes intacto. Marcador
   `CHASEOS_RUST_INIT_LOG_IMPORT_OK`. Suite: 110
   derivados, 109 exigibles, 1 exento ath9k, 994
   ticks/s, EFI 659968 bytes. Limites: solo raiz 8.3
   FAT12/16 sobre virtio-blk (NVMe/AHCI solo lectura),
   sin fsck, el binario Go aun no corre encima (sin ELF
   ni relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m517-init-registro-importado-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para
   este espacio de usuario (ELF/relocalizacion o formato
   CHX ampliado) para que importe y persista el registro
   el mismo al arrancar y cerrar; WiFi chip por chip
   sigue esperando hardware real.

6ax. ✅ M-518 estadisticas del registro para el init
   (2026-12-25): la llamada 31 con rsi en 0 (otro valor
   o selector desconocido -22 sin cambiar nada) entrega
   de solo lectura el estado del registro fechado en
   memoria: 0 bytes guardados, 1 lineas guardadas, 2
   lineas rotadas fuera desde el arranque (perdida
   contada, incluida la rotacion al importar), 3 bytes
   importados en este arranque, 4 capacidad 4096 y 5
   bytes libres. El init sabe cuanta constancia guarda,
   cuanta perdio y cuanto espacio queda antes de
   persistir (28) o anexar (16), sin consola ni contar
   la cola de la 17; no toca el disco. Version de la
   ventanilla `0x000C0031`. En QEMU anillo 0 leyo 124
   bytes, 2 lineas, 0 rotadas, 62 importados, 3972
   libres tras importar, anillo 3 exigio capacidad y
   suma guardados+libres antes de salir 42, y la
   repeticion del nucleo exigio cada selector contra el
   registro rotado de 4030 bytes (31 lineas, 52 rotadas,
   66 libres). Marcador
   `CHASEOS_RUST_INIT_LOG_STATS_OK`. Suite: 111
   derivados, 110 exigibles, 1 exento ath9k, 1000
   ticks/s, EFI 661504 bytes. Limites: solo memoria, el
   binario Go aun no corre encima (sin ELF ni
   relocalizacion), sin hubs, sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m518-init-registro-estadisticas-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para
   este espacio de usuario (ELF/relocalizacion o formato
   CHX ampliado) para que importe, estadistique y
   persista el registro el mismo al arrancar y cerrar;
   WiFi chip por chip sigue esperando hardware real.


6ay. ✅ M-519 estado de persistencia del registro
   (2026-12-25): la llamada 32 con rsi en 0 (otro valor
   o selector desconocido -22 sin cambiar nada) entrega
   de solo lectura si la memoria ya no es la ultima foto
   persistida: 0 bytes sin persistir (todo el registro
   si sucio, 0 si limpio), 1 necesita persistir (0/1), 2
   persistencias exitosas del arranque, 3 bytes de la
   ultima y 4 bytes anexados desde ella. Anexar (16)
   ensucia; importar (30) ensucia si habia registro
   actual y no si estaba vacio; solo persistir con
   exito (28) limpia. El init guarda antes de cerrar
   solo si hace falta. Version de la ventanilla
   `0x000C0032`. En QEMU anillo 0 leyo sucio tras
   importar (124 sin persistir, necesita 1, 2
   persistencias, ultima 62, anexados 0) y limpio tras
   persistir, anillo 3 exigio limpio tras su
   persistencia antes de salir 42, y la repeticion del
   nucleo exigio 0/0/6/4030/0 con el registro rotado.
   Marcador `CHASEOS_RUST_INIT_LOG_DIRTY_OK`. Suite: 112
   derivados, 111 exigibles, 1 exento ath9k, 1002
   ticks/s, EFI 663040 bytes. Limites: estado en memoria
   del arranque, el binario Go aun no corre encima (sin
   ELF ni relocalizacion), sin hubs, sin WiFi real
   todavia. Evidencia
   `evidencia/prueba-qemu-m519-init-registro-persistencia-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido para
   este espacio de usuario (ELF/relocalizacion o formato
   CHX ampliado) para que importe, estadistique, revise
   si necesita persistir y persista el mismo al arrancar
   y cerrar; WiFi chip por chip sigue esperando hardware
   real.

6az. ✅ M-522 correccion de la causa raiz del CI en rojo
   (2026-12-25): el CI de GitHub fallaba la regresion QEMU
   casi siempre desde M-503 y cada push mandaba un aviso.
   Bajando el artefacto regresion-qemu-log se vieron dos
   causas de temporizacion, no del kernel: (1) la autoprueba
   DNS consultaba example.com, un nombre real; en la VM de
   la casa el UDP saliente esta bloqueado y solo contestaba
   el respondedor determinista del hub, pero en CI el proxy
   DNS de QEMU si resuelve y su respuesta real competia en
   el hub (example.com -> 172.66.147.243 ttl 241 en vez de
   93.184.215.14 ttl 2). Ahora todos los nombres de la
   autoprueba viven bajo ejemplo.invalid, TLD reservado
   RFC 2606 que nunca resuelve en internet: un DNS real
   solo puede contestar NXDOMAIN, que dns_parse rechaza por
   rcode y sigue esperando la respuesta determinista.
   (2) Las capturas GOP eran un screendump suelto que podia
   caer en mitad del redibujo completo de fb_flush (en CI
   usb-cursor-1.ppm salio sin pixeles blancos con el cursor
   verificado 106/106 por serial); ahora captura() repite
   hasta ver los colores exactos esperados o vencer 20 s,
   sin cambiar las aserciones de desplazamiento/resaltado.
   restrict=on se probo y se retiro: slirp deja de ofrecer
   puerta y DNS por DHCP. Sin cambio de ABI (version
   0x000C0032). Regresion local completa exit 0: 111/112
   marcadores, exento ath9k, 1001 ticks/s, EFI 663552
   bytes. Evidencia
   `evidencia/prueba-qemu-m522-ci-dns-capturas-2026-12-25.log`.
   Limites: la verificacion definitiva es el CI de GitHub
   tras publicar; el binario Go aun no corre encima (sin
   ELF ni relocalizacion), sin hubs, sin WiFi real todavia.
   Siguiente paso: compilar el init Go reducido para este
   espacio de usuario; WiFi chip por chip sigue esperando
   hardware real.

6ba. ✅ M-526 cargador CHX multipagina (2026-12-25): el
   techo de 4096 bytes de codigo y 3584 de datos murio.
   Un CHX1 trae ahora hasta 32768 bytes de codigo en
   paginas RX y hasta 32256 de datos en paginas RW+NX,
   maximo 16 paginas de usuario y 512 bytes de pila tras
   los datos; base de datos = primera pagina tras el
   codigo redondeado. Ventana de 16 hojas verificada
   releyendo PTE (codigo USER RX, datos USER RW+NX, resto
   y vecina supervisor; el planificador cierra las hojas
   13 a 15 al preparar su ronda). Version 0x000C0033. En
   QEMU AMPLIO.CHX (27032 bytes, clusters 100 a 126,
   codigo 6000 con entrada en 5000 en la segunda pagina,
   datos 21000 con mensaje en datos+20000 y magic en
   datos+20064) escribio desde datos lejanos, verifico
   version, escribio/releyo datos+20072 y salio 83.
   Marcador CHASEOS_RUST_LOADER_MULTIPAGE_OK. Suite: 113
   derivados, 112 exigibles, 1 exento ath9k, 988 ticks/s,
   EFI 663552 bytes. Limites: sin ELF ni relocalizacion
   y un Go completo aun pasa de estos techos, sin hubs,
   sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m526-cargador-multipagina-2026-12-25.log`.
   Siguiente paso: ELF64 minimo con segmentos RX/RW o CHX
   con relocalizaciones, y compilar el init Go reducido
   contra estos techos; WiFi chip por chip sigue
   esperando hardware real.


6bb. ✅ M-528 cargador ELF64 minimo (2026-12-25): ademas
   del CHX1, el cargador acepta un ELF64 ET_EXEC x86-64
   little-endian con exactamente un PT_LOAD RX (flags 5)
   y uno RW (flags 6), sin W+X, filesz <= memsz con BSS
   en cero, techos M-526 (codigo <= 32768, datos <=
   32256, <= 16 paginas con 512 bytes de pila) y
   validacion estricta previa (clase, datos, maquina,
   tipo, program headers acotados, alineacion, solapes,
   entrada dentro del RX) con rechazo limpio y motivo
   exacto. Segmentos mapeados RX y despues RW en la
   ventana de usuario: direccionamiento con rip, sin
   relocalizaciones todavia. Version 0x000C0034. En QEMU
   MALOELF.ELF (RW con W+X) rechazado limpio y
   PROGELF.ELF (8320 bytes, clusters 130 a 138, RX
   memsz 512, RW filesz 128/memsz 256) escribio desde
   su RW, verifico version, magic y BSS en cero,
   escribio/releyo en el BSS y salio 84. Marcador
   CHASEOS_RUST_LOADER_ELF_OK. Suite: 114 derivados,
   113 exigibles, 1 exento ath9k, 913 ticks/s, EFI
   667136 bytes. Limites: sin relocalizaciones ni
   enlazado dinamico, el Go completo aun pasa de los
   techos y todavia no corre encima, sin hubs, sin
   WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m528-cargador-elf64-2026-12-25.log`.
   Siguiente paso: compilar el init Go reducido como
   ELF64 contra estos techos (o relocalizaciones si el
   enlazador las exige); WiFi chip por chip sigue
   esperando hardware real.


6bc. ✅ M-533 cargador ELF64 de herramienta real e init
   compilado (2026-12-25): hasta 8 PT_LOAD R/RX/RW sin
   W+X ni por segmento ni por pagina mezclada, segmentos
   GNU de solo lectura (NOTE, GNU_PROPERTY, GNU_EH_FRAME,
   GNU_RELRO, GNU_STACK sin X), PT_DYNAMIC/PT_INTERP
   rechazados limpios, imagen mapeada conservando la
   distribucion relativa con clase W^X por pagina y
   pagina de pila RW+NX, techos M-526, direccionamiento
   rip (-fpie) sin relocalizaciones todavia. Version
   0x000C0035. En QEMU INITELF.ELF compilado en cada
   corrida con cc desde init-elf/init.c (13528 bytes,
   clusters 150 a 163, codigo+rodata 977, datos 168)
   verifico BSS en cero, .data, .rodata, version,
   argumentos y RAM, y salio 85. Marcador
   CHASEOS_RUST_LOADER_ELF_TOOLCHAIN_OK. Suite: 115
   derivados, 114 exigibles, 1 exento ath9k, 990
   ticks/s, EFI 668672 bytes. Limites: sin
   relocalizaciones ni enlazado dinamico, el Go completo
   aun pasa de los techos y todavia no corre encima, sin
   hubs, sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m533-elf-herramienta-real-2026-12-25.log`.
   Siguiente paso: relocalizaciones R_X86_64_RELATIVE con
   ET_DYN estatico, o ampliar techos/ventana para acercar
   el init Go reducido; WiFi chip por chip sigue
   esperando hardware real.

6bd. ✅ M-534 cargador ELF64 ET_DYN estatico con
   relocalizaciones (2026-12-25): PT_DYNAMIC unico dentro
   de un PT_LOAD RW validado etiqueta por etiqueta
   (DT_NEEDED/DT_JMPREL/PT_INTERP y etiquetas desconocidas
   rechazados limpios: sin enlazado dinamico), hasta 64
   R_X86_64_RELATIVE sin simbolo con destino alineado en
   RW, valor dentro de la imagen y sin destinos repetidos,
   aplicadas con la direccion real de carga antes de los
   permisos W^X. Version 0x000C0036. En QEMU INITPIE.ELF
   compilado en cada corrida con cc -static-pie desde
   init-pie/pie.c (14192 bytes, clusters 170 a 183,
   codigo+rodata 1410, datos 440, entrada 4106, 2
   relocalizaciones) verifico punteros a .rodata y a
   funcion relocalizados contra rip, BSS en cero, .data,
   version, argumentos y RAM, y salio 86. Marcador
   CHASEOS_RUST_LOADER_ELF_PIE_OK. Suite: 116 derivados,
   115 exigibles, 1 exento ath9k, 1001 ticks/s, EFI
   671744 bytes. Limites: sin enlazado dinamico ni
   simbolos, el Go completo aun pasa de los techos y
   todavia no corre encima, sin hubs, sin WiFi real
   todavia. Evidencia
   `evidencia/prueba-qemu-m534-elf-pie-relocalizaciones-2026-12-25.log`.
   Siguiente paso: ampliar techos/ventana o compilar el
   init Go reducido contra ellos ahora que RELATIVE ya no
   es el freno; WiFi chip por chip sigue esperando
   hardware real.

6be. ✅ M-535 ventana de usuario de 32 paginas y techos
   doblados (2026-12-25): la ventana pasa de 16 a 32
   paginas (128 KiB, reserva 139264 para alinear a 8192),
   codigo hasta 65536, datos hasta 65024, imagen + pila
   hasta 32 paginas, bufer del cargador 262144 y el
   planificador cierra las 32 hojas a supervisor antes de
   su ronda. Version 0x000C0037. En QEMU ANCHO.CHX (80032
   bytes, clusters 200 a 278, codigo y datos de 40000
   bytes imposibles con los techos viejos, entrada 39000,
   mensaje y magic pasados los 39000 bytes de datos)
   salio 87 y GRANDE.CHX con 73728 declarados se rechazo
   limpio. Marcador CHASEOS_RUST_LOADER_WIDE_OK. Suite:
   117 derivados, 116 exigibles, 1 exento ath9k, 1001
   ticks/s, EFI 672768 bytes. Limites: el Go completo
   medido ocupa 1355928 bytes (imagen ~1,76 MiB) y aun no
   cabe; sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m535-ventana-32-paginas-2026-12-25.log`.
   Siguiente paso: ventana de MiB con mapas por proceso
   para el init Go de verdad, o compilar un init reducido
   contra la ventana actual; WiFi chip por chip sigue
   esperando hardware real.

6bf. ✅ M-537 ventana de usuario de 1 MiB (2026-12-25):
   la ventana pasa de 32 a 256 paginas con base alineada
   a 2 MiB dentro de una reserva BSS de 3145728 bytes,
   para que las 256 hojas caigan siempre en la primera
   mitad de la tabla partida y la vecina siga dentro.
   Techos del cargador: codigo hasta 524288, datos hasta
   523776, imagen + pila hasta 256 paginas, bufer
   2097152, y el planificador cierra las 256 hojas a
   supervisor antes de su ronda. Version 0x000C0038. En
   QEMU MEGA.CHX (600032 bytes, clusters 300 a 885,
   codigo y datos de 300000 bytes imposibles con los
   techos de M-535, entrada 290000, mensaje y magic
   pasados los 290000 bytes de datos) salio 88 y
   GRANDE.CHX con 589824 declarados se rechazo limpio.
   Marcador CHASEOS_RUST_LOADER_MIB_OK. Suite: 118
   derivados, 117 exigibles, 1 exento ath9k, 999 ticks/s,
   EFI 672768 bytes. Limites: el Go completo medido
   ocupa 1355928 bytes (imagen ~1,76 MiB) y aun no cabe
   entero; sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m537-ventana-mib-2026-12-25.log`.
   Siguiente paso: compilar un init Go reducido contra
   la ventana de 1 MiB o mapa por proceso con varias
   paginas grandes para el Go completo; WiFi chip por
   chip sigue esperando hardware real.

6bg. ✅ M-538 ventana de usuario de casi 2 MiB (2026-12-25):
   la ventana pasa de 256 a 511 paginas (2093056 bytes),
   casi toda la tabla partida de 2 MiB con la vecina de
   supervisor en la hoja 511, reserva BSS de 4194304.
   Techos del cargador: codigo hasta 1048576, datos hasta
   1048064, imagen + pila hasta 511 paginas, bufer
   3145728, y el planificador cierra las 511 hojas a
   supervisor antes de su ronda. Version 0x000C0039. En
   QEMU GIGA.CHX (1400032 bytes, clusters 1000 a 2367,
   codigo y datos de 700000 bytes imposibles con los
   techos de M-537, entrada 690000, mensaje y magic
   pasados los 690000 bytes de datos) salio 89 y
   GRANDE.CHX con 1179648 declarados se rechazo limpio.
   Marcador CHASEOS_RUST_LOADER_2MIB_OK. Suite: 119
   derivados, 118 exigibles, 1 exento ath9k, 1003
   ticks/s, EFI 672768 bytes. Limites: la imagen Go
   completa (~1,76 MiB) ya cabe entera en la ventana,
   falta compilarla para esta ABI; sin WiFi real todavia.
   Evidencia
   `evidencia/prueba-qemu-m538-ventana-2mib-2026-12-25.log`.
   Siguiente paso: compilar el init Go para este espacio
   de usuario (o un reducido primero) y cargarlo entero;
   WiFi chip por chip sigue esperando hardware real.

6bh. ✅ M-547 cargador con la forma del binario Go PIE
   (2026-12-25): medido `go build -buildmode=pie` del init
   (1487169 bytes): PT_INTERP y PT_PHDR, DT_HASH, sin
   DT_NEEDED y 5140 RELATIVE. El cargador acepta PT_INTERP
   solo en ET_DYN sin DT_NEEDED (aplica el mismo las
   RELATIVE e ignora el interprete), DT_HASH y PT_PHDR
   como metadatos, y hasta 8192 relocalizaciones en tabla
   BSS. GOPIE.ELF (init-gopie/gopie.c, -pie
   --hash-style=sysv, 205456 bytes, clusters 2400 a 2600,
   6000 punteros verificados en anillo 3) salio 90.
   Marcador CHASEOS_RUST_LOADER_GO_PIE_OK, version
   0x000C003A. Suite: 120 derivados, 119 exigibles, 1
   exento ath9k, 997 ticks/s, EFI 672768 bytes. Limites:
   la forma ELF Go ya carga; el runtime Go aun pide
   llamadas Linux (syscall, mmap, futex, TLS, auxv) sin
   ofrecer; sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m547-forma-go-pie-2026-12-25.log`.
   Siguiente paso: capa de llamadas Linux minima para el
   runtime Go (o Go reducido contra int 0x80); WiFi chip
   por chip sigue esperando hardware real.

6bi. ✅ M-548 pila de entrada estilo Linux para ELF
   cargados (2026-12-25): primera pieza de la capa minima
   Linux para el runtime Go. El cargador construye en la
   pagina de pila de todo ELF (CHX1 intacto) argc, argv[]
   con NULL (nombre 8.3 y argumentos tal cual, llamada 13
   intacta), envp[] con CHASEOS=1 y auxv[] con AT_PHDR
   (omitido sin fingir si los program headers no quedaron
   mapeados), AT_PHENT 56, AT_PHNUM, AT_PAGESZ 4096,
   AT_ENTRY real, AT_RANDOM 16 bytes de la entropia del
   kernel y AT_NULL, rsp alineado a 16. AUXV.ELF
   (init-auxv/auxv.c, -pie, 13888 bytes, clusters 2700 a
   2713, _start desnudo capturando rsp) lo verifica en
   anillo 3 contra su propia imagen y salio 91;
   INITELF/INITPIE/GOPIE intactos 85/86/90. Marcador
   CHASEOS_RUST_LOADER_AUXV_OK, version 0x000C003B. Suite:
   121 derivados, 120 exigibles, 1 exento ath9k, 990
   ticks/s, EFI 674816 bytes. Limites: pila Linux lista;
   el runtime Go aun pide syscall/mmap/futex/TLS sin
   ofrecer; sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m548-pila-linux-auxv-2026-12-25.log`.
   Siguiente paso: entrada syscall (MSR STAR/LSTAR/SFMASK
   con write/exit_group) o mmap sobre la ventana, una
   pieza verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.


6bj. ✅ M-549 entrada syscall estilo Linux (2026-12-25):
   segunda pieza de la capa minima Linux para el runtime Go,
   tras la pila de M-548. MSR STAR (nucleo 0x08/0x10, usuario
   base 0x30: sysret entrega SS 0x3B y CS 0x43 de un par
   nuevo de la GDT, datos antes que codigo, sin mover el par
   0x2B/0x33 de iretq e int 0x80), LSTAR al tronco, SFMASK
   apaga TF/IF/DF/IOPL/AC, EFER.SCE encendido, todo verificado
   por relectura de MSR y sin armar declarado si la CPU no
   anuncia syscall. La instruccion no cambia de pila: swapgs
   a estructura por CPU (KERNEL_GS_BASE) con tope de pila de
   kernel y rsp de usuario guardado; el tronco preserva rbx,
   rbp, r12-r15, rdi, rsi, rdx, r8, r9, r10 y rsp y vuelve
   por sysretq con rcx/r11 de la instruccion. Servicios:
   write (1) fd 1/2 a consola serial+GOP con bufer validado
   en el rango de usuario (-14 fuera, -9 fd malo, maximo
   8192 por llamada con escritura corta legal), exit (60) y
   exit_group (231) como la llamada 4, desconocida -38 ENOSYS
   sin tumbar el programa, y syscall en anillo 0 sin programa
   devuelve -38 volviendo por iretq, nunca por sysret.
   SYSCALL.ELF (init-syscall/syscall.c, -pie, 13936 bytes,
   clusters 2800 a 2813) verifica en anillo 3 retorno exacto
   de write(1) con centinelas, rsp y DF, write(2), -EBADF,
   -EFAULT y -ENOSYS exactos y sale 92 por exit_group, 7
   llamadas, cs puerta 0x0043; INITELF/INITPIE/GOPIE/AUXV
   intactos 85/86/90/91. Marcador
   CHASEOS_RUST_LINUX_SYSCALL_OK, version 0x000C003C. Suite:
   122 derivados, 121 exigibles, 1 exento ath9k, 997
   ticks/s, EFI 675840 bytes. Limites: mmap/futex/TLS aun
   sin ofrecer, el runtime Go todavia no corre, un solo CPU
   de usuario; sin WiFi real todavia. Evidencia
   `evidencia/prueba-qemu-m549-syscall-2026-12-25.log`.
   Siguiente paso: mmap sobre la ventana de usuario (o
   arch_prctl/TLS), una pieza verificable por corrida; WiFi
   chip por chip sigue esperando hardware real.

6bk. ✅ M-552 TLS estilo Linux via arch_prctl (2026-12-25):
   tercera pieza de la capa minima Linux para el runtime Go,
   tras la pila de M-548 y la entrada syscall de M-549.
   arch_prctl (158): ARCH_SET_FS (0x1002) instala la base FS
   solo si es 0 o cae entera en el rango de usuario (fuera:
   -22 EINVAL sin mover la base, verificado releyendo el MSR
   IA32_FS_BASE); ARCH_GET_FS (0x1003) escribe la base en el
   puntero validado (fuera: -14 EFAULT); ARCH_SET_GS/GET_GS
   y codigos desconocidos -22, GS reservado al swapgs del
   tronco. Base por proceso (PROC_FS_BASE): el planificador
   la guarda y restaura en cada cambio y al registrar o
   terminar un proceso vuelve a 0. TLS.ELF (init-tls/tls.c,
   -pie, 13960 bytes, clusters 2900 a 2913) verifica en
   anillo 3 base inicial 0, escritura y relectura por %fs:0
   y %fs:-8 contra su propio bufer, ARCH_GET_FS, -EINVAL
   exacto bajo y alto sin mover la base, -EFAULT con
   puntero malo, -EINVAL en desconocido y ARCH_SET_GS,
   write(1), limpieza a 0 y sale 93 por exit_group, 13
   llamadas, cs puerta 0x0043; SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_TLS_OK, version 0x000C003D. Suite: 123
   derivados, 122 exigibles, 1 exento ath9k, 987 ticks/s,
   EFI 676352 bytes. Limites: mmap/futex aun sin ofrecer, el
   runtime Go todavia no corre, un solo CPU de usuario; sin
   WiFi real todavia. Evidencia
   evidencia/prueba-qemu-m552-tls-2026-12-25.log.
   Siguiente paso: mmap anonimo sobre la ventana de usuario
   (extendiendo el tronco syscall a seis argumentos) o
   futex minimo, una pieza verificable por corrida; WiFi
   chip por chip sigue esperando hardware real.

6bl. ✅ M-555 mmap anonimo estilo Linux (2026-12-25):
   cuarta pieza de la capa minima Linux para el runtime
   Go, tras la pila de M-548, la entrada syscall de
   M-549 y el TLS de M-552. Tronco syscall extendido a
   los seis argumentos de Linux (r10/r8/r9 por la pila
   Win64 del manejador). mmap (9), mprotect (10) y
   munmap (11) sobre la arena de paginas libres de la
   ventana de usuario de 511 tras la imagen y la pila,
   sin pisar ninguna: estado por pagina, hoja escrita y
   releida en cada cambio, PROT_NONE supervisor,
   PROT_READ USER+NX, PROT_WRITE USER+WRITABLE+NX,
   PROT_EXEC -22 por W^X, first-fit contiguo declarado,
   cero al nacer y al reusar, buferes de write validos
   en la arena pagina a pagina. Errores exactos: -22
   longitud 0/sin MAP_ANONYMOUS/pista/desplazamiento,
   -9 fd distinto de -1, -12 mas que la arena o
   mprotect sobre liberado, -22 munmap sobre liberado o
   desalineado (mas estrictos que Linux, declarado).
   Arena reiniciada y hojas a supervisor al preparar el
   siguiente programa o el planificador. MMAP.ELF
   (init-mmap/mmap.c, -pie, 13896 bytes, clusters 3000
   a 3013) verifica en anillo 3 mmap RW 2 paginas en
   cero y write desde la arena, reserva PROT_NONE ->
   mprotect RW en cero, PROT_READ en cero, 7 casos
   malos con -errno exacto, munmap parcial, reuso
   first-fit en cero y sale 94 por exit_group, 23
   llamadas, cs puerta 0x0043; TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_MMAP_OK, version
   0x000C003E. Suite: 124 derivados, 123 exigibles, 1
   exento ath9k, 994 ticks/s, EFI 678400 bytes. Limites:
   arena acotada a lo que sobre tras la imagen (con la
   imagen Go completa quedaria poca: agrandar la
   ventana es futuro declarado), sin MAP_FIXED ni
   archivo, futex aun sin ofrecer, el runtime Go
   todavia no corre, un solo CPU de usuario; sin WiFi
   real todavia. Evidencia
   evidencia/prueba-qemu-m555-mmap-2026-12-25.log.
   Siguiente paso: futex minimo (202 WAIT/WAKE) o
   agrandar la ventana/arena para la imagen Go, una
   pieza verificable por corrida; WiFi chip por chip
   sigue esperando hardware real.

6bm. ✅ M-557 futex minimo estilo Linux (2026-12-25):
   quinta pieza de la capa minima Linux para el runtime
   Go, tras la pila de M-548, la entrada syscall de
   M-549, el TLS de M-552 y el mmap de M-555. futex
   (202) WAIT/WAKE con PRIVATE tolerado sobre palabras
   de 32 bits en la imagen o en la arena mmap. Sin
   hilos (clone) ni cola de esperantes todavia, la
   semantica honesta es la legal en Linux: WAIT valor
   distinto -11 EAGAIN sin dormir, valor igual con
   plazo cero -110 ETIMEDOUT, valor igual con plazo
   vivo o ausente 0 espurio declarado sin bloquear de
   verdad, WAKE 0 porque nadie espera. Verificado sin
   fingir: desalineada -22, fuera de rango -14, plazo
   validado entero (16 bytes, sec >= 0, nsec < 1e9;
   -14/-22), operacion desconocida -38 ENOSYS, bits
   fuera de comando/PRIVATE (CLOCK_REALTIME incluido)
   -22 declarado; sin WAIT_BITSET/WAKE_BITSET/REQUEUE.
   FUTEX.ELF (init-futex/futex.c, -pie, 14240 bytes,
   clusters 3100 a 3113) verifica en anillo 3 EAGAIN,
   espurio, ETIMEDOUT, plazo 1 s sin esperarlo, casos
   malos con -errno exacto, WAKE 0, misma semantica en
   la arena mmap y sale 95 por exit_group, 23 llamadas,
   cs puerta 0x0043; MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_FUTEX_OK, version
   0x000C003F. Suite: 125 derivados, 124 exigibles, 1
   exento ath9k, 980 ticks/s. Limites: WAIT nunca
   bloquea de verdad hasta que haya hilos (girar en
   espurios gasta CPU, declarado), arena mmap acotada
   tras la imagen, el runtime Go todavia no corre, un
   solo CPU de usuario; sin WiFi real todavia.
   Evidencia evidencia/prueba-qemu-m557-futex-2026-12-25.log.
   Siguiente paso: llamadas chicas que el runtime Go
   pide al arrancar (sched_yield 24, nanosleep 35,
   clock_gettime 228, gettid 186) o clone/hilos de
   verdad, una pieza verificable por corrida; WiFi
   chip por chip sigue esperando hardware real.

6bn. ✅ M-562 llamadas chicas de arranque estilo Linux
   (2026-12-25): sexta pieza de la capa minima Linux
   para el runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de M-555 y
   el futex de M-557. clock_gettime (228) REALTIME desde
   el RTC CMOS a segundos desde 1970 con nsec 0
   (resolucion 1 s declarada; RTC que no verifica -5) y
   MONOTONIC/MONOTONIC_RAW/BOOTTIME desde ticks APIC con
   resolucion de 1 ms declarada (sin temporizador -38,
   no hora congelada); reloj desconocido -22 y destino
   fuera de rango -14. nanosleep (35) valida plazo y
   resto enteros (-14/-22), duerme de verdad con
   sti/hlt hasta el tick que cubre el plazo, resto en
   cero, tope 60 s declarado y sin senales todavia.
   sched_yield (24) cuenta la cesion, espera al
   siguiente tick y devuelve 0. getpid (39) y gettid
   (186) iguales porque no hay hilos todavia, declarado.
   RELOJ.ELF (init-reloj/reloj.c, -pie, 14328 bytes,
   clusters 3200 a 3213) verifica en anillo 3 pid/tid,
   cesion, monotonico que no retrocede, REALTIME del
   RTC, casos malos con -errno exacto, sueno de 50 ms
   medido con el propio monotonico y sale 96 por
   exit_group, 19 llamadas, cs puerta 0x0043;
   FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_RELOJ_OK, version 0x000C0040.
   Suite: 126 derivados, 125 exigibles, 1 exento ath9k,
   1004 ticks/s. Limites: resoluciones declaradas, sin
   CLOCK_PROCESS_CPUTIME_ID, nanosleep sin senales,
   arena mmap acotada tras la imagen, el runtime Go
   todavia no corre por clone/hilos, un solo CPU de
   usuario; sin WiFi real todavia. Evidencia
   evidencia/prueba-qemu-m562-reloj-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.


6bo. ✅ M-567 getrandom estilo Linux (2026-12-25): septima
   pieza de la capa minima Linux para el runtime Go, tras
   la pila de M-548, la entrada syscall de M-549, el TLS de
   M-552, el mmap de M-555, el futex de M-557 y las
   llamadas chicas de M-562. getrandom (318) atendido con
   el servicio de entropia existente (el de la llamada 12
   de int 0x80): cada entrega re-siembra mezclando
   virtio-rng si responde, RDSEED/RDRAND si la CPU los
   ofrece y siempre la mezcla debil declarada de ticks
   APIC, TSC y RTC crudo. Longitud 0 devuelve 0; banderas
   GRND_NONBLOCK/GRND_RANDOM/GRND_INSECURE toleradas
   declaradas sin pozos ni bloqueo, otro bit -22 EINVAL;
   bufer validado entero, fuera de rango -14 EFAULT sin
   escribir; tope 256 bytes por llamada heredado del
   servicio con lectura parcial legal declarada. AZAR.ELF
   (init-aleatorio/aleatorio.c, -pie, 14032 bytes, clusters
   3300 a 3313) verifica en anillo 3 32 bytes no cero, dos
   lecturas distintas, banderas toleradas, parcial de 256
   al pedir 512 sin tocar el resto, longitud 0, casos malos
   con -errno exacto y sale 97 por exit_group, 10 llamadas,
   cs puerta 0x0043; RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 96/95/94/93/92/91/85/86/
   90. Marcador CHASEOS_RUST_LINUX_ALEATORIO_OK, version
   0x000C0041. Suite: 127 derivados, 126 exigibles, 1
   exento ath9k, 1030 ticks/s. Limites: calidad segun
   fuentes reales (en QEMU sin virtio-rng ni RDRAND/RDSEED
   solo mezcla debil declarada, sin promesa de
   criptografia), tope 256 y sin pozos ni bloqueo, arena
   mmap acotada tras la imagen, el runtime Go todavia no
   corre por clone/hilos y arena mayor, un solo CPU de
   usuario; sin WiFi real todavia. Evidencia
   evidencia/prueba-qemu-m567-aleatorio-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bp. ✅ M-568 preparación de clone/hilos estilo Linux
   (2026-12-25): octava pieza de la capa mínima Linux para
   el runtime Go, tras la pila de M-548, la entrada syscall
   de M-549, el TLS de M-552, el mmap de M-555, el futex de
   M-557, las llamadas chicas de M-562 y getrandom de
   M-567. set_tid_address (218) guarda clear_child_tid por
   proceso (0 limpia, no nulo validado entero 4 bytes o
   -14 EFAULT sin guardar) y devuelve el tid, igual al pid
   sin hilos todavía, declarado; al salir el núcleo escribe
   0 en el puntero bueno antes de desmontar la ventana y lo
   anuncia en el registro, sin esperantes futex que
   despertar todavía. set_robust_list (273) exige len 24
   exacto (robust_list_head x86-64) o -22 EINVAL, head 0
   limpia, head no nulo validado entero o -14 sin guardar,
   y guarda cabeza y longitud por proceso.
   get_robust_list (274) acepta pid 0 o el propio y
   devuelve lo guardado exacto (0/0 si nunca se fijó),
   pid ajeno -3 ESRCH declarado sin otros visibles, y
   puntero de salida malo -14 sin tocar el bueno.
   HILOS.ELF (init-hilos/hilos.c, -pie, 14064 bytes,
   clusters 3400 a 3413) verifica todo eso en anillo 3 con
   códigos de fallo 205 a 221 y sale 98 por exit_group, 20
   llamadas, cs puerta 0x0043; AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 97/96/95/94/
   93/92/91/85/86/90. Marcador CHASEOS_RUST_LINUX_HILOS_OK,
   versión 0x000C0042. Suite: 128 derivados, 127 exigibles,
   1 exento ath9k, 987 ticks/s. Límites: sin clone ni hilos
   de verdad todavía, sin esperantes futex y sin recorrer
   la lista robusta ni desbloquear futex robustos al salir
   porque no hay dueños que mueran, declarado; arena mmap
   acotada tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor, un solo CPU de usuario;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m568-hilos-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bq. ✅ M-570 identidad del sistema estilo Linux
   (2026-12-25): novena pieza de la capa mínima Linux
   para el runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de M-555,
   el futex de M-557, las llamadas chicas de M-562,
   getrandom de M-567 y la preparación de hilos de
   M-568. uname (63) devuelve la identidad honesta del
   kernel propio (sysname ChaseOS sin fingir Linux,
   nodename chaseos, release 12.61 y version derivadas
   de la ABI 0x000C0043, machine x86_64, domainname
   (none) sin dominio configurado), búfer de 390 bytes
   validado entero o -14 EFAULT sin escribir parcial.
   sysinfo (99) trae uptime real de ticks APIC,
   totalram real del mapa UEFI, freeram como usable
   menos la arena del núcleo, procs real y mem_unit 1,
   con carga, swap y demás en ceros declarados; puntero
   malo -14 sin tocar el centinela. getuid (102),
   geteuid (107), getgid (104) y getegid (108) devuelven
   0 fijos declarados, sin sistema de usuarios todavía.
   prctl (157) PR_SET_NAME/PR_GET_NAME guarda el nombre
   por proceso de 16 bytes con NUL y corte a 15
   caracteres, nace vacío, puntero malo -14 sin cambiar
   el nombre y opción desconocida -22 EINVAL.
   IDENT.ELF (init-identidad/ident.c, -pie, 14048 bytes,
   clusters 3500 a 3513) verifica todo eso en anillo 3
   con códigos de fallo 223 a 240 y sale 99 por
   exit_group, 19 llamadas, cs puerta 0x0043; HILOS/
   AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 98/97/96/95/94/93/92/91/85/86/
   90. Marcador CHASEOS_RUST_LINUX_IDENTIDAD_OK, versión
   0x000C0043. Suite: 129 derivados, 128 exigibles, 1
   exento ath9k, 1007 ticks/s. Límites: sin usuarios ni
   permisos, sin dominio, sin carga promedio ni swap
   medidos, sin clone ni hilos de verdad todavía; arena
   mmap acotada tras la imagen, el runtime Go todavía no
   corre por clone/hilos y arena mayor, un solo CPU de
   usuario; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m570-identidad-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6br. ✅ M-571 afinidad de CPU estilo Linux
   (2026-12-25): décima pieza de la capa mínima Linux
   para el runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de M-555,
   el futex de M-557, las llamadas chicas de M-562,
   getrandom de M-567, la preparación de hilos de M-568
   y la identidad de M-570. Es la consulta con la que el
   runtime Go decide cuántas CPU puede usar. Una sola
   CPU de usuario, la CPU 0; los AP arrancan pero no
   ejecutan programas de usuario todavía, sin fingir
   SMP de usuario. sched_getaffinity (204) devuelve la
   máscara inicial de solo el bit 0 y el tamaño escrito,
   8 bytes, como Linux; longitud mayor escribe solo esos
   8 sin tocar el resto, longitud menor -22 EINVAL, pid
   ajeno -3 ESRCH y puntero malo -14 EFAULT sin parcial.
   sched_setaffinity (203) guarda la máscara por proceso
   y acepta solo máscaras con CPU 0; vacía o sin CPU 0
   -22 sin cambiar nada, y pid ajeno, longitud corta y
   puntero malo sin efectos; bits extra guardados y
   releídos exactos como preferencia registrada,
   declarado que no ejecutan en los AP todavía.
   getcpu (309) escribe cpu 0 y nodo 0 sin NUMA
   declarado, valida ambos punteros antes de escribir
   ninguno, tolera nulos e ignora tcache como Linux
   moderno. AFIN.ELF (init-afinidad/afinidad.c, -pie,
   14032 bytes, clusters 3600 a 3613) verifica todo eso
   en anillo 3 con códigos de fallo 242 a 261 y sale 100
   por exit_group, 32 llamadas, cs puerta 0x0043;
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 99/98/97/96/95/94/93/
   92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_AFINIDAD_OK, versión 0x000C0044.
   Suite: 130 derivados, 129 exigibles, 1 exento ath9k,
   1003 ticks/s. Límites: una sola CPU de usuario, AP
   sin programas de usuario, sin NUMA, sin clone ni
   hilos de verdad todavía; arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m571-afinidad-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bs. ✅ M-572 límites de recursos estilo Linux
   (2026-12-25): undécima pieza de la capa mínima Linux
   para el runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de M-555,
   el futex de M-557, las llamadas chicas de M-562,
   getrandom de M-567, la preparación de hilos de M-568,
   la identidad de M-570 y la afinidad de M-571. Es la
   consulta con la que glibc y el runtime Go miran pila
   y descriptores al arrancar: getrlimit (97),
   setrlimit (160) y prlimit64 (302), struct rlimit de
   dos u64 (blando y duro). Valores de nacimiento
   honestos sin fingir capacidad: DATA/RSS/AS la ventana
   de 511 páginas (2093056 bytes), STACK la página de
   pila inicial (4096), NOFILE los tres descriptores de
   consola, NPROC los 8 huecos, cero en CORE/MEMLOCK/
   LOCKS/SIGPENDING/MSGQUEUE/NICE/RTPRIO/RTTIME porque
   no existe todavía e infinito en CPU/FSIZE porque
   nadie los frena todavía. Guardados por proceso y
   releídos exactos, sin aplicar como freno en
   mmap/write/clone todavía, declarado. Recurso mayor
   que 15 -22 EINVAL, puntero malo -14 EFAULT sin
   parciales, blando mayor que duro -22 sin cambiar
   nada; uid 0 declarado puede subir el duro como root.
   prlimit64 pid 0 o propio, ajeno -3 ESRCH declarado,
   nulos como Linux y viejo de antes del cambio.
   LIM.ELF (init-limites/limites.c, -pie, 14024 bytes,
   clusters 3700 a 3713, código 3447,
   datos 256, entrada 6077) verifica todo eso en anillo
   3 con códigos de fallo 220 a 241 y sale 101 por
   exit_group, 50 llamadas, cs puerta 0x0043; AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   100/99/98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_LIMITES_OK, versión 0x000C0045.
   Suite: 131 derivados, 130 exigibles, 1 exento ath9k,
   992 ticks/s.
   Límites: guardados sin aplicar como freno, sin clone
   ni hilos de verdad todavía; arena mmap acotada tras
   la imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m572-limites-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bt. ✅ M-573 señales estilo Linux
   (2026-12-25): duodécima pieza de la capa mínima Linux
   para el runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de M-555,
   el futex de M-557, las llamadas chicas de M-562,
   getrandom de M-567, la preparación de hilos de M-568,
   la identidad de M-570, la afinidad de M-571 y los
   límites de M-572. Es el registro con el que el
   runtime Go instala sus manejadores al arrancar:
   rt_sigaction (13), rt_sigprocmask (14) y sigaltstack
   (131), struct sigaction del núcleo x86-64 de cuatro
   u64 con sigsetsize 8 exacto. Disposiciones de las 64
   señales, máscara de bloqueo y pila alternativa
   guardadas por proceso y releídas exactas, sin
   entrega de señales todavía, declarado: nadie envía
   SIGSEGV/SIGURG ni invoca el handler guardado. Señal
   fuera de 1..64 -22 EINVAL; SIGKILL/SIGSTOP no se
   fijan -22 pero se consultan en SIG_DFL; handler sin
   SA_RESTORER o sin restorer -22 como Linux; puntero
   malo -14 EFAULT sin parciales y viejo de antes del
   cambio. Máscara que nace vacía, how 0/1/2, set nulo
   solo consulta con how ignorado y bits de
   SIGKILL/SIGSTOP quitados en silencio como Linux.
   Pila alternativa que nace deshabilitada, size menor
   que 2048 -12 ENOMEM, fuera de rango -14 declarado,
   bandera desconocida -22. SEN.ELF
   (init-senales/senales.c, -pie, 14224 bytes, clusters
   3800 a 3813, código 3802, datos 8576, entrada 6632)
   verifica todo eso en anillo 3 con códigos de fallo
   242 a 263 y sale 102 por exit_group, 46 llamadas, cs
   puerta 0x0043; LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   101/100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_SENALES_OK, versión
   0x000C0046. Suite: 132 derivados, 131 exigibles, 1
   exento ath9k, 999 ticks/s.
   Límites: registro sin entrega de señales, sin clone
   ni hilos de verdad todavía; arena mmap acotada tras
   la imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m573-senales-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bu. ✅ M-574 madvise estilo Linux
   (2026-12-25): decimotercera pieza de la capa mínima
   Linux para el runtime Go, tras la pila de M-548, la
   entrada syscall de M-549, el TLS de M-552, el mmap
   de M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572 y las señales de M-573.
   Es la llamada con la que el runtime Go devuelve
   memoria del montón: madvise (28) con MADV_DONTNEED
   (4) y MADV_FREE (8). Orden de validación de Linux
   declarado: dirección desalineada -22 EINVAL
   primero, desborde al redondear o del fin del rango
   -22, longitud 0 devuelve 0 antes de mirar el
   consejo como Linux, consejo desconocido -22;
   longitud redondeada hacia arriba a páginas.
   Consejos de patrón MADV_NORMAL/RANDOM/SEQUENTIAL/
   WILLNEED (0..3) aceptados sin efecto declarado y
   contenido intacto. MADV_DONTNEED con efecto real:
   páginas a cero sin desmapear y escribibles.
   MADV_FREE como DONTNEED inmediato declarado, sin
   fingir pereza. Solo páginas asignadas de la arena
   mmap: fuera de la arena (imagen incluida), no
   asignado o cruzando a no asignado -12 ENOMEM sin
   efectos parciales ni corromper la imagen,
   declarado; otros consejos -22 declarados.
   MADV.ELF (init-madvise/madvise.c, -pie, 13968
   bytes, clusters 3900 a 3913, código 2750, datos
   224, entrada 5584) verifica todo eso en anillo 3
   con patrones releyéndolos, DONTNEED sobre
   PROT_NONE y FREE sobre PROT_READ, códigos de
   fallo 264 a 280 y sale 103 por exit_group, 33
   llamadas, cs puerta 0x0043; SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_MADVISE_OK, versión 0x000C0047.
   Suite: 133 derivados, 132 exigibles, 1 exento
   ath9k, 991 ticks/s.
   Límites: solo la arena acepta madvise, consejos de
   patrón sin efecto, sin clone ni hilos de verdad
   todavía; arena mmap acotada tras la imagen, el
   runtime Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m574-madvise-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bv. ✅ M-575 descriptores de consola estilo Linux
   (2026-12-25): decimocuarta pieza de la capa mínima
   Linux para el runtime Go, tras la pila de M-548, la
   entrada syscall de M-549, el TLS de M-552, el mmap
   de M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573 y
   madvise de M-574. close (3), dup (32), dup2 (33),
   dup3 (292), fcntl (72) e ioctl (16) sobre tabla por
   proceso honesta de 16 huecos (fd 0..15; NOFILE pasa
   a 16) sobre la consola: nacimiento 0 solo lectura y
   1/2 solo escritura sin FD_CLOEXEC ni O_NONBLOCK.
   dup/F_DUPFD al menor libre limpiando FD_CLOEXEC,
   dup3/F_DUPFD_CLOEXEC poniéndolo con O_CLOEXEC;
   dup2 a sí mismo válido, dup3 old==new o banderas
   malas -22 EINVAL; fd inválido/cerrado/fuera de
   tabla -9 EBADF en todas sin crear destino; tabla
   llena -24 EMFILE con dup2 sobre abierto vivo.
   fcntl F_GETFD/F_SETFD por descriptor,
   F_GETFL/F_SETFL con O_NONBLOCK compartido por la
   descripción declarado sin efecto en la consola,
   comando desconocido -22. ioctl TCGETS/TIOCGWINSZ/
   desconocida -25 ENOTTY honesto sin tty todavía y
   sin tocar el centinela. write respeta la tabla:
   dup de stdout escribe, dup de stdin o cerrado -9.
   FD.ELF (init-fd/fd.c, -pie, 13944 bytes, clusters
   4000 a 4013, código 3921, datos 224, entrada 6679)
   verifica todo eso en anillo 3, códigos de fallo
   282 a 295 y sale 104 por exit_group, 103 llamadas,
   cs puerta 0x0043; MADV/SEN/LIM/AFIN/IDENT/HILOS/
   AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 103/102/101/100/99/98/97/
   96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_FD_OK, versión 0x000C0048.
   Suite: 134 derivados, 133 exigibles, 1 exento
   ath9k, 966 ticks/s.
   Límites: solo consola detrás de los descriptores,
   sin archivos/tuberías/sockets ni read de consola
   todavía, sin exec que haga valer FD_CLOEXEC; sin
   clone ni hilos de verdad todavía; arena mmap
   acotada tras la imagen, el runtime Go todavía no
   corre por clone/hilos y arena mayor; sin WiFi real
   todavía.
   Evidencia evidencia/prueba-qemu-m575-fd-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real.

6bw. ✅ M-576 tuberías en memoria estilo Linux
   (2026-12-25): decimoquinta pieza de la capa mínima
   Linux para el runtime Go, tras la pila de M-548, la
   entrada syscall de M-549, el TLS de M-552, el mmap
   de M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574 y los descriptores de M-575. pipe
   (22), pipe2 (293), read (0) y write (1) sobre 4
   tuberías por proceso con búfer circular de 4096
   bytes declarado, extremos de solo lectura/escritura
   en la tabla de M-575 duplicables y cerrables.
   pipe2 solo O_CLOEXEC/O_NONBLOCK (otra bandera -22
   sin crear), puntero malo -14 sin crear, menos de
   dos huecos o sin tubería libre -24 EMFILE sin
   crear; extremos como menores libres y O_NONBLOCK
   de nacimiento en ambos, compartido por descripción.
   write copia de verdad con parcial legal; sin
   lectores -32 EPIPE declarado sin SIGPIPE entregada
   todavía; llena -11 EAGAIN declarado sin bloqueo
   real (un solo programa). read en orden consumiendo;
   vacía con escritores -11 declarado, sin escritores
   EOF 0; extremo cruzado -9, count 0 da 0. EOF/EPIPE
   contando descriptores de cada extremo, duplicados
   incluidos; liberada al cerrar ambos, la nueva nace
   vacía. ioctl FIONREAD real y F_GETPIPE_SZ/
   F_SETPIPE_SZ con capacidad fija honesta de 4096.
   TUBO.ELF (init-tuberia/tuberia.c, -pie, 14088
   bytes, clusters 4100 a 4113, código 3819, datos
   12576, entrada 6593) verifica todo eso en anillo 3,
   códigos de fallo 297 a 307 y sale 105 por
   exit_group, 81 llamadas, cs puerta 0x0043; FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador CHASEOS_RUST_LINUX_TUBERIA_OK,
   versión 0x000C0049.
   Suite: 135 derivados, 134 exigibles, 1 exento
   ath9k, 993 ticks/s.
   Límites: read de consola sigue -38 ENOSYS declarado
   sin entrada todavía, sin archivos/sockets detrás
   de los descriptores, sin SIGPIPE entregada, sin
   bloqueo real hasta hilos/procesos que compartan la
   tubería, capacidad fija 4096; sin clone ni hilos de
   verdad todavía; arena mmap acotada tras la imagen,
   el runtime Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m576-tuberia-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6bx. ✅ M-578 epoll estilo Linux (2026-12-25):
   decimosexta pieza de la capa mínima Linux para el
   runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de
   M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574, los descriptores de M-575 y las
   tuberías de M-576. epoll_create1 (291), epoll_ctl
   (233), epoll_wait (232) y epoll_pwait (281), lo que
   usa el netpoller de Go: 4 instancias por proceso
   como descripciones nuevas en la tabla de 16 fds,
   duplicables y cerrables (dup comparte la instancia,
   cerrar el último descriptor la libera con sus
   vigilancias), 8 vigilancias declaradas por
   instancia con descripción vigilada, eventos
   pedidos y data de 64 bits exacta. Solo
   EPOLL_CLOEXEC (otra bandera -22 sin crear), tabla
   llena o sin instancia libre -24 EMFILE sin crear;
   ADD/MOD/DEL reales con duplicado -17, inexistente
   -2, op mala -22, epfd/fd malo -9, vigilar un epoll
   -40 ELOOP declarado sin anidado, puntero malo -14
   sin efectos, DEL con nulo como Linux moderno,
   vigilancias llenas -28 ENOSPC declarado, bit
   desconocido -22; EPOLLET/EPOLLONESHOT aceptados y
   guardados con entrega siempre por nivel declarada,
   sin fingir edge-triggered ni oneshot. epoll_wait
   con listos reales de tubería y consola, HUP/ERR
   siempre reportados como Linux, RDHUP pedido, data
   exacta en epoll_event empaquetado de 12 bytes,
   maxevents <= 0 -22, puntero malo con listos -14
   sin parcial y sin listos 0 con cualquier timeout,
   sin bloqueo real todavía declarado. epoll_pwait
   valida la máscara y la ignora declarado. Cerrar el
   último descriptor de lo vigilado quita la
   vigilancia; un dup la mantiene. read/write sobre
   el fd epoll -9, ioctl -25 sin fingir bytes, F_GETFL
   O_RDWR como Linux. EPOLL.ELF (init-epoll/epoll.c,
   -pie, 18176 bytes, clusters 4200 a 4217, código
   5812, datos 384, entrada 8582) verifica todo eso en
   anillo 3, códigos de fallo 308 a 319 y sale 106 por
   exit_group, 163 llamadas, cs puerta 0x0043;
   TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
   FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 105/104/103/102/101/100/99/98/97/96/95/
   94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_EPOLL_OK, versión 0x000C004A.
   Suite: 136 derivados, 135 exigibles, 1 exento
   ath9k, 994 ticks/s.
   Límites: sin bloqueo real en epoll_wait, sin
   edge-triggered ni oneshot de verdad, sin epoll
   anidado, capacidad fija declarada de 4 instancias
   y 8 vigilancias, sin archivos/sockets que vigilar
   todavía, read de consola -38 declarado; sin clone
   ni hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m578-epoll-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6by. ✅ M-581 eventfd estilo Linux (2026-12-25):
   decimoséptima pieza de la capa mínima Linux para el
   runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de
   M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574, los descriptores de M-575, las
   tuberías de M-576 y el epoll de M-578. eventfd2
   (290), lo que usa el netpoller de Go para
   despertarse: 4 instancias por proceso como
   descripciones nuevas en la tabla de 16 fds tras las
   de epoll, duplicables y cerrables (dup comparte
   contador y semáforo, cerrar el último descriptor
   libera la instancia y una nueva nace con su
   initval). Solo EFD_CLOEXEC/EFD_NONBLOCK/
   EFD_SEMAPHORE (otra bandera -22 sin crear), tabla
   llena o sin instancia libre -24 EMFILE sin crear;
   read menor de 8 -22, contador en 0 -11 EAGAIN
   declarado sin bloqueo real todavía, modo normal
   devolviendo el contador de 64 bits y poniéndolo a
   0 y semáforo devolviendo 1 decrementando en 1,
   puntero malo -14 sin consumir; write menor de 8
   -22, valor UINT64_MAX -22 como Linux y desborde
   sobre UINT64_MAX-1 -11 sin sumar parcial, puntero
   malo -14 sin efectos, éxito 8. Vigilable con epoll
   sin ELOOP: EPOLLIN solo con contador mayor que 0 y
   EPOLLOUT fuera del tope, data exacta, cerrar el
   último quitando la vigilancia. F_GETFL O_RDWR con
   O_NONBLOCK compartido por descripción, ioctl -25
   y F_GETPIPE_SZ -22 honestos, instancia viva tras
   los errores. EVFD.ELF (init-eventfd/eventfd.c,
   -pie, 18160 bytes, clusters 4300 a 4317, código
   5523, datos 384, entrada 8377) verifica todo eso
   en anillo 3, códigos de fallo 320 a 331 y sale 107
   por exit_group, 163 llamadas, cs puerta 0x0043;
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_EVENTFD_OK, versión 0x000C004B.
   Suite: 137 derivados, 136 exigibles, 1 exento
   ath9k, 997 ticks/s.
   Límites: sin bloqueo real en read/write de eventfd
   (-11 declarado), capacidad fija declarada de 4
   instancias por proceso, sin archivos/sockets
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m581-eventfd-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6bz. ✅ M-583 poll/ppoll estilo Linux (2026-12-25):
   decimoctava pieza de la capa mínima Linux para el
   runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de
   M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574, los descriptores de M-575, las
   tuberías de M-576, el epoll de M-578 y el eventfd
   de M-581. poll (7) y ppoll (271) sobre la tabla de
   16 fds reutilizando la readiness real de epoll:
   consola de entrada nunca lista, consola de salida
   POLLOUT, tubería con datos POLLIN, vacía sin
   escritores POLLHUP siempre y POLLRDHUP pedido,
   escritura con espacio POLLOUT y sin lectores
   POLLERR siempre sin POLLOUT, eventfd POLLIN con
   contador mayor que 0 y POLLOUT fuera del tope, fd
   epoll POLLIN solo con alguna vigilancia lista. fd
   negativo ignorado con revents 0, inválido POLLNVAL
   contando como listo, solo lo pedido más ERR/HUP,
   revents sobrescrito entero y conteo con duplicados
   incluidos. nfds 0 con nulo devuelve 0, más de 64
   declaradas -22, puntero malo -14 sin parcial.
   ppoll valida plazo (sec/nsec o -22, puntero -14) y
   máscara (sigsetsize 8 o -22, puntero -14) y la
   ignora declarado sin entrega de señales todavía.
   Sin listos devuelve 0 con cualquier timeout, sin
   bloqueo real todavía declarado. POLL.ELF
   (init-poll/poll.c, -pie, 14048 bytes, clusters 4400
   a 4413, código 3891, datos 384, entrada 6741)
   verifica todo eso en anillo 3, códigos de fallo
   332 a 343 y sale 108 por exit_group, 53 llamadas,
   cs puerta 0x0043; EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
   AUXV/INITELF/INITPIE/GOPIE intactos 107/106/105/
   104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador CHASEOS_RUST_LINUX_POLL_OK, versión
   0x000C004C. Suite: 138 derivados, 137 exigibles, 1
   exento ath9k, 997 ticks/s.
   Límites: sin bloqueo real en poll/ppoll (0
   declarado sin listos), capacidad fija declarada de
   64 entradas por llamada, sin archivos/sockets
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m583-poll-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.


6ca. ✅ M-586 select/pselect6 estilo Linux (2026-12-25):
   decimonovena pieza de la capa mínima Linux para el
   runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de
   M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574, los descriptores de M-575, las
   tuberías de M-576, el epoll de M-578, el eventfd
   de M-581 y el poll/ppoll de M-583. select (23) y
   pselect6 (270) sobre la tabla de 16 fds
   reutilizando la readiness real de poll. Mapeo
   exacto: lectura lista tubería con datos o sin
   escritores (EOF), eventfd con contador mayor que
   0 y fd epoll con vigilancia lista, consola de
   entrada nunca lista; escritura lista consola de
   salida, tubería con espacio y eventfd fuera del
   tope; excepción lista tubería de escritura sin
   lectores y nada más todavía. Conjuntos de 128
   bytes (1024 bits) sobrescritos enteros solo con
   los listos de cada tipo, bits sobre nfds ignorados
   y limpiados, retorno total de bits entre los tres
   conjuntos. nfds fuera de 0..1024 -22, nfds 0 con
   nulos 0 e ignora conjuntos no nulos sin tocarlos
   como Linux, conjunto malo -14 sin parcial, fd
   inválido dentro de nfds -9 EBADF sin parcial como
   Linux. select valida timeval (usec < 1e6 o -22,
   puntero -14) sin reescribirlo declarado; pselect6
   valida timespec (nsec < 1e9) y máscara struct
   {ss, ss_len} de x86_64 (ss_len 8 exacto o -22,
   punteros malos -14) y la ignora declarado sin
   entrega de señales todavía. Sin listos devuelve 0
   con cualquier timeout, sin bloqueo real todavía
   declarado. SELECT.ELF (init-select/select.c, -pie,
   14256 bytes, clusters 4500 a 4513, código 4909,
   datos 704, entrada 7639) verifica todo eso en
   anillo 3, códigos de fallo 344 a 355 y sale 109
   por exit_group, 63 llamadas, cs puerta 0x0043;
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 108/107/106/105/
   104/103/102/101/100/99/98/97/96/95/94/93/92/91/
   85/86/90. Marcador CHASEOS_RUST_LINUX_SELECT_OK,
   versión 0x000C004D. Suite: 139 derivados, 138
   exigibles, 1 exento ath9k, 980 ticks/s.
   Límites: sin bloqueo real en select/pselect6 (0
   declarado sin listos), sin archivos/sockets
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m586-select-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.


6cb. ✅ M-588 timerfd estilo Linux (2026-12-25):
   vigésima pieza de la capa mínima Linux para el
   runtime Go, tras la pila de M-548, la entrada
   syscall de M-549, el TLS de M-552, el mmap de
   M-555, el futex de M-557, las llamadas chicas de
   M-562, getrandom de M-567, la preparación de hilos
   de M-568, la identidad de M-570, la afinidad de
   M-571, los límites de M-572, las señales de M-573,
   madvise de M-574, los descriptores de M-575, las
   tuberías de M-576, el epoll de M-578, el eventfd
   de M-581, el poll/ppoll de M-583 y el select/
   pselect6 de M-586. timerfd_create (283),
   timerfd_settime (286) y timerfd_gettime (287)
   sobre la tabla de 16 fds, con 4 instancias
   declaradas por proceso tras las de eventfd.
   CLOCK_MONOTONIC de ticks APIC con resolución de
   1 ms declarada y CLOCK_REALTIME del RTC con
   resolución de 1 s declarada (plazo relativo real
   hasta casi 1 s tarde, nunca antes; RTC sin
   verificar -5 EIO sin efectos); otro reloj -22.
   Solo TFD_CLOEXEC/TFD_NONBLOCK al crear y
   TFD_TIMER_ABSTIME al armar, otra bandera -22 sin
   crear ni aplicar, tabla llena o sin instancia
   -24 EMFILE declarado. settime con itimerspec
   {intervalo, valor}: fd inválido -9, no timerfd
   -22 como Linux, punteros malos -14 y rangos
   imposibles -22 sin efectos parciales, viejo con
   restante e intervalo anteriores, valor cero
   desarma también con ABSTIME, absoluto pasado
   vence de inmediato, periódico acumulando
   expiraciones y rearmar o desarmar limpiando
   pendientes como Linux. gettime restante e
   intervalo en ms exactos de su reloj. read menor
   de 8 -22, sin expiraciones -11 EAGAIN declarado
   sin bloqueo real todavía, conteo de 8 bytes sin
   consumir con puntero malo -14, expiraciones
   evaluadas contra el reloj al mirar declarado.
   Listo para leer en epoll/poll/select solo con
   expiraciones, nunca para escribir; write -22,
   fcntl O_RDWR con O_NONBLOCK compartido, ioctl
   -25 y F_GETPIPE_SZ -22 honestos. dup comparte,
   cerrar el último libera quitando vigilancia
   epoll y reutilización nace desarmada. TIMER.ELF
   (init-timerfd/timer.c, -pie, 18224 bytes,
   clusters 4600 a 4617, código 5993, datos 416,
   entrada 8751) verifica todo eso en anillo 3,
   códigos de fallo 356 a 367 y sale 110 por
   exit_group, 151 llamadas, cs puerta 0x0043;
   SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   109/108/107/106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_TIMERFD_OK, versión
   0x000C004E. Suite: 140 derivados, 139
   exigibles, 1 exento ath9k, 998 ticks/s.
   Límites: sin bloqueo real en read (-11
   declarado), resolución 1 ms monotónico y 1 s
   real declaradas, capacidad fija de 4 instancias,
   sin archivos/sockets todavía; sin clone ni hilos
   de verdad todavía; arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real todavía.
   Evidencia evidencia/prueba-qemu-m588-timerfd-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.


6cc. ✅ M-590 readv/writev estilo Linux (2026-12-25):
   vigésima primera pieza de la capa mínima Linux
   para el runtime Go, tras la pila de M-548, la
   entrada syscall de M-549, el TLS de M-552, el
   mmap de M-555, el futex de M-557, las llamadas
   chicas de M-562, getrandom de M-567, la
   preparación de hilos de M-568, la identidad de
   M-570, la afinidad de M-571, los límites de
   M-572, las señales de M-573, madvise de M-574,
   los descriptores de M-575, las tuberías de
   M-576, el epoll de M-578, el eventfd de M-581,
   el poll/ppoll de M-583, el select/pselect6 de
   M-586 y el timerfd de M-588. readv (19) y
   writev (20) con vectores iovec de 16 bytes
   sobre la tabla de 16 fds: consola, tuberías,
   eventfd, timerfd y fd epoll. IOV_MAX declarado
   de 64 y no los 1024 de Linux: iovcnt negativo o
   mayor -22, arreglo malo -14, suma desbordada o
   mayor que SSIZE_MAX -22 sin efectos parciales,
   fd malo mandando primero -9, solo la parte
   transferida de cada segmento validada con
   segmento malo lejano sin estorbar y malo dentro
   -14 sin consumir ni copiar, longitud 0 saltada
   también con base nula. Tubería repartiendo y
   juntando en orden con parciales legales, cruce
   del búfer circular, llena -11 EAGAIN declarado
   sin copiar, vacía con escritores -11 y sin
   escritores 0 EOF, sin lectores -32 EPIPE
   declarado sin SIGPIPE entregada todavía también
   con total 0. eventfd/timerfd con total menor de
   8 -22, sin valor -11 declarado y 8 bytes
   repartidos o juntados entre segmentos una sola
   vez, desborde eventfd -11 sin sumar parcial y
   writev a timerfd -22 también con total 0.
   Consola de salida con tope declarado de 8192
   por llamada, stdin -38 ENOSYS declarado con
   total mayor que 0 y 0 con total 0, extremos
   cruzados y fd epoll -9, dup compartiendo la
   descripción y 64 segmentos reales de 1 byte en
   ambas direcciones. VEC.ELF
   (init-iovec/iovec.c, -pie, 18272 bytes,
   clusters 4700 a 4717, código 6941, datos 18112,
   entrada 9611) verifica todo eso en anillo 3,
   códigos de fallo 368 a 377 y sale 111 por
   exit_group, 108 llamadas, cs puerta 0x0043;
   TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/
   LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   110/109/108/107/106/105/104/103/102/101/100/
   99/98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_IOVEC_OK, versión
   0x000C004F. Suite: 141 derivados, 140
   exigibles, 1 exento ath9k, 1002 ticks/s.
   Límites: IOV_MAX declarado de 64, sin bloqueo
   real (-11 declarado), sin SIGPIPE entregada,
   sin archivos/sockets todavía; sin clone ni
   hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m590-iovec-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cd. ✅ M-591 memfd estilo Linux (2026-12-25):
   vigésima segunda pieza de la capa mínima Linux
   para el runtime Go, tras el iovec de M-590:
   memfd_create (319) con lseek (8) y ftruncate
   (77), primer archivo buscable en memoria sobre
   la tabla de 16 fds, posición compartida por dup
   y sellos F_ADD_SEALS/F_GET_SEALS de verdad.
   Capacidad fija declarada de 4096 bytes y 4
   instancias por proceso: escribir más allá -28
   ENOSPC declarado y ftruncate mayor -27 EFBIG
   declarado, sin fingir crecimiento.
   MFD_CLOEXEC/MFD_ALLOW_SEALING exactos,
   MFD_HUGETLB -22 declarado, nombre malo -14 sin
   crear, tabla llena o sin instancia -24.
   read/write y readv/writev desde la posición,
   hueco en cero, EOF 0, puntero malo -14 sin
   moverla; lseek SET/CUR/END con negativa o
   whence malo -22 sin moverla y ESPIPE -29 sobre
   consola y tubería; ftruncate acorta y alarga
   en cero sin mover la posición, no memfd -22.
   Sellos WRITE/FUTURE_WRITE y SHRINK/GROW
   frenando con -1 EPERM y sin ALLOW_SEALING
   F_SEAL_SEAL como Linux; readiness de archivo
   regular EPOLLIN/EPOLLOUT en epoll/poll/select
   y FIONREAD desde la posición. MEMFD.ELF
   (init-memfd/memfd.c, -pie, 14208 bytes,
   clusters 4800 a 4813, código 5314, datos 4864,
   entrada 8056) verifica todo eso en anillo 3,
   códigos de fallo 378 a 387 y sale 112 por
   exit_group, 141 llamadas, cs puerta 0x0043;
   VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   111/110/109/108/107/106/105/104/103/102/101/
   100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_MEMFD_OK, versión
   0x000C0050. Suite: 142 derivados, 141
   exigibles, 1 exento ath9k, 1003 ticks/s.
   Límites: capacidad e instancias fijas
   declaradas, sin MFD_HUGETLB, sin mmap del
   memfd todavía, sin archivos de disco/sockets
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m591-memfd-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6ce. ✅ M-592 metadatos estilo Linux (2026-12-25):
   vigésima tercera pieza de la capa mínima Linux
   para el runtime Go, tras el memfd de M-591:
   fstat (5), newfstatat (262) y statx (332),
   struct stat de 144 bytes y statx de 256 sobre
   consola, tubería, epoll, eventfd, timerfd y
   memfd, escritos enteros sin parcial ante
   puntero malo. Consola carácter 020600 rdev 5:1
   con ino compartido; tubería FIFO 010600 con
   ino compartido y tamaño 0 aunque haya bytes;
   anónimos 000600 dev 0:17 declarado; memfd
   regular 0100777 nlink 0 con tamaño real y
   bloques de su página. Tiempos RTC de 1 s con
   nacimiento por descripción y acceso/
   modificación/cambio del memfd actualizados al
   leer, escribir, truncar y sellar.
   AT_EMPTY_PATH describe el descriptor; raíz
   declarada en / y ./.. como directorio 040755
   ino 1; otra ruta -2 ENOENT declarado sin
   namespace de archivos todavía, relativa a no
   directorio -20 ENOTDIR, dirfd malo -9,
   banderas y máscara malas -22, ruta larga -36
   ENAMETOOLONG declarado. STAT.ELF
   (init-stat/stat.c, -pie, 18296 bytes, clusters
   4900 a 4917, código 5591, datos 1520, entrada
   8305) verifica todo eso en anillo 3 por
   offsets exactos, códigos de fallo 388 a 397 y
   sale 113 por exit_group, 69 llamadas, cs
   puerta 0x0043; MEMFD/VEC/TIMER/SELECT/POLL/
   EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 112/111/110/
   109/108/107/106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_STAT_OK, versión
   0x000C0051. Suite: 143 derivados, 142
   exigibles, 1 exento ath9k, 1000 ticks/s.
   Límites: sin namespace de archivos ni openat
   todavía, uid/gid 0 fijos, tiempos de 1 s y
   solo el memfd los mueve tras nacer; sin clone
   ni hilos de verdad todavía; arena mmap
   acotada tras la imagen, el runtime Go todavía
   no corre por clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m592-stat-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.


6cf. ✅ M-593 pread/pwrite estilo Linux (2026-12-25):
   vigésima cuarta pieza de la capa mínima Linux
   para el runtime Go, tras los metadatos de
   M-592: pread64 (17) y pwrite64 (18) sobre el
   memfd sin mover su posición compartida,
   verificada con lseek SEEK_CUR y dup. EOF 0 al o
   pasado el fin, parcial legal al fin y a la
   capacidad declarada 4096 con -28 ENOSPC
   declarado si no cabe nada, hueco en cero al
   escribir más allá del fin. Offset negativo
   -22 sin efectos también con cuenta 0, cuenta 0
   devuelve 0 sin mirar el puntero, puntero malo
   -14 sin parcial ni efectos, sello F_SEAL_WRITE
   frena pwrite64 con -1 sin copiar tras la
   cuenta 0 y antes del puntero, tiempos de
   acceso/modificación como read/write de M-592.
   Consola/tubería en su dirección, eventfd y
   timerfd -29 ESPIPE como lseek; extremo cruzado
   y fd epoll -9 como read/write; fd malo -9
   manda primero. PREAD.ELF (init-pread/pread.c,
   -pie, 14232 bytes, clusters 5000 a 5013,
   código 4984, datos 480, entrada 7642) verifica
   todo eso en anillo 3, códigos de fallo 398 a
   407 y sale 114 por exit_group, 113 llamadas,
   cs puerta 0x0043; STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
   AUXV/INITELF/INITPIE/GOPIE intactos 113/112/
   111/110/109/108/107/106/105/104/103/102/101/
   100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_PREAD_OK, versión
   0x000C0052. Suite: 144 derivados, 143
   exigibles, 1 exento ath9k, 993 ticks/s.
   Límites: sin preadv/pwritev todavía, solo el
   memfd es buscable sin namespace de archivos ni
   archivos de disco todavía, capacidad fija
   declarada de 4096 bytes, sin mmap del memfd
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m593-pread-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cg. ✅ M-594 preadv/pwritev estilo Linux (2026-12-25):
   vigésima quinta pieza de la capa mínima Linux
   para el runtime Go, tras pread/pwrite de M-593:
   preadv (295) y pwritev (296) sobre el memfd,
   combinando los vectores iovec de M-590 con el
   offset explícito de M-593. Offset mayor o igual
   que 0 sin mover la posición compartida,
   verificada con lseek SEEK_CUR y dup; cualquier
   offset negativo, incluido -1, da -22 EINVAL sin
   efectos también con iovcnt 0 o suma 0, como el
   Linux real verificado con syscall cruda 295/296:
   usar la posición actual es semántica de
   preadv2/pwritev2 (327/328), todavía sin
   implementar. Iovec
   validado entero antes de transferir como M-590
   sin parcial ni efectos ante EFAULT, iovcnt 0 o
   suma 0 devuelve 0 sin mirar punteros de
   segmento, EOF 0 al o pasado el fin, parcial
   legal al fin y a la capacidad declarada 4096
   con -28 ENOSPC declarado si no cabe nada, hueco
   en cero al escribir más allá del fin. Sello
   F_SEAL_WRITE frena pwritev con -1 sin copiar
   tras la cuenta 0 y antes del puntero, tiempos
   de acceso/modificación como M-592/M-593 solo
   con transferencia real. Consola/tubería en su
   dirección, eventfd y timerfd -29 ESPIPE antes
   que el offset inválido; extremo cruzado y fd
   epoll -9 como read/write; fd malo -9 manda
   primero. PREADV.ELF (init-preadv/preadv.c,
   -pie, 18400 bytes, clusters 5100 a 5117,
   código 6558, datos 1600, entrada 9216) verifica
   todo eso en anillo 3, códigos de fallo 408 a
   417 y sale 115 por exit_group, 141 llamadas,
   cs puerta 0x0043; PREAD/STAT/MEMFD/VEC/TIMER/
   SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   114/113/112/111/110/109/108/107/106/105/104/
   103/102/101/100/99/98/97/96/95/94/93/92/91/
   85/86/90. Marcador CHASEOS_RUST_LINUX_PREADV_OK,
   versión 0x000C0053. Suite: 145 derivados, 144
   exigibles, 1 exento ath9k, 995 ticks/s.
   Límites: sin preadv2/pwritev2 todavía (con ellos
   llegará usar la posición actual), solo el
   memfd es buscable sin namespace de archivos ni
   archivos de disco todavía, capacidad fija
   declarada de 4096 bytes, IOV_MAX declarado de
   64, sin mmap del memfd todavía; sin clone ni
   hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m594-preadv-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6ch. ✅ M-595 preadv2/pwritev2 estilo Linux (2026-12-25):
   vigésima sexta pieza de la capa mínima Linux
   para el runtime Go, tras preadv/pwritev de
   M-594: preadv2 (327) y pwritev2 (328) sobre el
   memfd, con las banderas RWF en el sexto
   argumento (en x86_64 el offset va entero en el
   cuarto y el quinto es la mitad alta que el
   Linux real ignora), semántica verificada con
   syscall cruda en el Linux real sobre memfd y
   tubería. Offset -1 usa la posición actual y la
   avanza por lo transferido, también sobre no
   buscables como readv/writev (tubería y eventfd
   de verdad); offset mayor o igual que 0 no mueve
   la posición y sobre no buscable da -29 ESPIPE;
   offset menor que -1 da -22 EINVAL sin efectos
   también con iovcnt 0 y sobre tubería. Banderas
   RWF_HIPRI/DSYNC/SYNC/NOAPPEND y el bit 0x100
   aceptadas sin efecto sobre el memfd en memoria
   como en el Linux real, RWF_APPEND escribiendo
   al final sin importar el offset y moviendo la
   posición solo si el offset es -1,
   APPEND|NOAPPEND juntos -22 EINVAL,
   RWF_NOWAIT/ATOMIC/DONTCACHE y bits desconocidos
   -95 EOPNOTSUPP sobre el memfd, en el orden del
   Linux real verificado (bit desconocido primero,
   luego el conflicto, al final las no soportadas
   por el memfd); iovcnt 0 o suma 0 devuelve 0 sin
   mirar las banderas, como el Linux real, pero el
   offset menor que -1 sigue dando EINVAL antes.
   Iovec validado entero antes de transferir sin
   parcial ni efectos ni avance ante EFAULT, EOF
   0, parcial legal al fin y a la capacidad
   declarada 4096 con -28 ENOSPC declarado si no
   cabe nada, hueco en cero, sello F_SEAL_WRITE
   frenando con -1 tras la cuenta 0 y las banderas
   y antes del puntero, tiempos como M-592 solo
   con transferencia real. PREADV2.ELF
   (init-preadv2/preadv2.c, -pie, 18376 bytes,
   clusters 5200 a 5217, código 6199, datos 1568,
   entrada 8885) verifica todo eso en anillo 3,
   códigos de fallo 418 a 427 y sale 116 por
   exit_group, 138 llamadas, cs puerta 0x0043;
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
   EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 115/114/113/112/
   111/110/109/108/107/106/105/104/103/102/101/
   100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_PREADV2_OK, versión
   0x000C0054. Suite: 146 derivados, 145 exigibles,
   1 exento ath9k, 1001 ticks/s. Límites: solo el
   memfd es buscable sin namespace de archivos ni
   archivos de disco todavía, capacidad fija
   declarada de 4096 bytes, IOV_MAX declarado de
   64, banderas ignoradas declarado en el camino
   no buscable salvo el conflicto APPEND|NOAPPEND,
   sin mmap del memfd todavía; sin clone ni hilos
   de verdad todavía; arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m595-preadv2-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6ci. ✅ M-596 ftruncate estilo Linux (2026-12-25):
   vigésima séptima pieza de la capa mínima Linux
   para el runtime Go, tras preadv2/pwritev2 de
   M-595: ftruncate (77) sobre el memfd de M-591,
   donde ya vivía sin verificación dedicada,
   completado y verificado contra la semántica del
   Linux real medida con syscall cruda sobre memfd,
   tubería, eventfd, epoll, timerfd y consola.
   Encoger descarta de verdad y al realargar lo
   descartado vuelve en cero, no el dato viejo;
   crecer rellena en cero, longitud 0 vacía y la
   posición no se mueve jamás, ni más allá del
   nuevo fin, con hueco en cero al escribir ahí.
   Longitud negativa -22 EINVAL sin efectos
   mandando incluso sobre un fd malo y sobre los
   sellos, fd malo -9 EBADF, y lo que no es archivo
   regular (consola, tubería, epoll, eventfd,
   timerfd) -22 EINVAL, no -29 ESPIPE. Sellos como
   el Linux real: F_SEAL_WRITE y
   F_SEAL_FUTURE_WRITE no frenan en ninguna
   dirección, F_SEAL_GROW frena crecer y
   F_SEAL_SHRINK frena encoger con -1 EPERM dejando
   el mismo tamaño, mandando antes que la
   capacidad. Tiempos: todo éxito actualiza
   modificación y cambio incluso al mismo tamaño
   sin tocar el acceso, errores sin mover tiempos.
   FTRUNC.ELF (init-ftruncate/ftruncate.c, -pie,
   14272 bytes, clusters 5300 a 5313,
   código 5272, datos 480, entrada
   7878) verifica todo eso en anillo 3,
   códigos de fallo 428 a 437 y sale 117 por
   exit_group, 132 llamadas, cs puerta
   0x0043; PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/
   TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/
   LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   116/115/114/113/112/111/110/109/108/107/106/
   105/104/103/102/101/100/99/98/97/96/95/94/93/
   92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_FTRUNCATE_OK, versión
   0x000C0055. Suite: 147 derivados, 146 exigibles,
   1 exento ath9k, 994 ticks/s. Límites:
   capacidad fija declarada de 4096 bytes con -27
   EFBIG sin cambiar nada al pasarla (el Linux real
   crece disperso; aquí no se finge), solo el memfd
   es archivo regular sin namespace de archivos ni
   archivos de disco todavía, sin mmap del memfd
   todavía; sin clone ni hilos de verdad todavía;
   arena mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m596-ftruncate-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cj. ✅ M-598 fallocate estilo Linux (2026-12-25):
   vigésima octava pieza de la capa mínima Linux
   para el runtime Go, tras ftruncate de M-596:
   fallocate (285) sobre el memfd de M-591,
   verificado contra la semántica del Linux real
   medida con syscall cruda sobre memfd, tubería,
   eventfd, epoll, timerfd y consola de caracteres.
   Solo tres modos tienen éxito sobre un memfd, como
   en el Linux real, cuyo shmem no ofrece los demás:
   modo 0 asigna y crece el tamaño si el fin del
   rango pasa el fin del archivo, sin encoger jamás
   y con el hueco en cero; FALLOC_FL_KEEP_SIZE
   (0x01) asigna sin cambiar el tamaño;
   FALLOC_FL_PUNCH_HOLE|KEEP_SIZE (0x03) pone en
   cero el rango dentro del archivo sin cambiar el
   tamaño, también pasando el fin o naciendo más
   allá de él; la posición no se mueve jamás.
   ZERO_RANGE (0x10 con o sin KEEP_SIZE),
   COLLAPSE_RANGE (0x08), INSERT_RANGE (0x20),
   UNSHARE_RANGE (0x40 con o sin KEEP_SIZE) y
   WRITE_ZEROES (0x80) dan -95 EOPNOTSUPP como el
   memfd real, sin fingirlos. Orden de validación
   como el Linux real: fd malo -9 EBADF mandando
   sobre todo, desplazamiento negativo o longitud
   cero o negativa -22 EINVAL, modo inválido en
   general -95 (PUNCH_HOLE sin KEEP_SIZE, COLLAPSE
   o INSERT combinados, UNSHARE con bits que no
   sean KEEP_SIZE, NO_HIDE_STALE 0x04 en cualquier
   combinación, WRITE_ZEROES combinado y bits
   desconocidos, medido modo por modo de 0 a 255),
   lo abierto solo para lectura -9 EBADF, tubería
   de escritura -29 ESPIPE, y consola de salida,
   epoll, eventfd y timerfd -19 ENODEV; el fin del
   rango pasando el máximo con signo -27 EFBIG
   mandando incluso sobre los modos no ofrecidos y
   sobre los sellos. Sellos como el Linux real:
   F_SEAL_WRITE y F_SEAL_FUTURE_WRITE frenan
   PUNCH_HOLE con -1 EPERM pero dejan asignar y
   crecer, F_SEAL_GROW frena con -1 asignar con el
   fin pasando el tamaño también con KEEP_SIZE,
   dejando el fin justo en el tamaño y PUNCH_HOLE,
   y F_SEAL_SHRINK y F_SEAL_SEAL no frenan ningún
   modo; los sellos mandan antes que la capacidad.
   Tiempos: todo éxito actualiza modificación y
   cambio sin tocar el acceso, errores sin mover
   tiempos. FALLOC.ELF (init-fallocate/fallocate.c,
   -pie, 18360 bytes, clusters 5400 a 5417,
   código 6648, datos 480, entrada
   9154) verifica todo eso en anillo 3,
   códigos de fallo 438 a 447 y sale 118 por
   exit_group, 209 llamadas, cs puerta
   0x0043; FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   117/116/115/114/113/112/111/110/109/108/107/106/
   105/104/103/102/101/100/99/98/97/96/95/94/93/92/
   91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_FALLOCATE_OK, versión
   0x000C0056. Suite: 148 derivados, 147 exigibles,
   1 exento ath9k, 1005 ticks/s. Límites:
   capacidad fija declarada de 4096 bytes, asignar
   en modo 0 o KEEP_SIZE pasando la capacidad da
   -27 EFBIG sin cambiar nada (el Linux real asigna
   páginas de verdad hasta rangos enormes; aquí no
   se finge), punchar más allá de la capacidad sí
   vale porque no hay que guardar nada, sin extents
   todavía (los bloques de fstat siguen el modelo
   de página por longitud y fallocate no los
   mueve), solo el memfd es archivo regular sin
   namespace de archivos ni archivos de disco
   todavía, sin mmap del memfd todavía; sin clone
   ni hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m598-fallocate-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6ck. ✅ M-599 fsync/fdatasync/sync/syncfs estilo
   Linux (2026-12-25): vigésima novena pieza de la
   capa mínima Linux para el runtime Go, tras
   fallocate de M-598: la familia de
   sincronización a disco, fsync (74), fdatasync
   (75), sync (162) y syncfs (306), verificada
   contra la semántica del Linux real medida con
   syscall cruda sobre memfd, tubería, eventfd,
   epoll, timerfd y consola de caracteres. Sobre
   el memfd, el único archivo regular todavía,
   fsync y fdatasync devuelven 0 sin mover la
   posición, sin tocar contenido ni tamaño y sin
   actualizar ningún tiempo, porque el dato ya
   vive en memoria y no hay disco detrás que
   vaciar: no se finge una escritura a disco que
   no existe. Sobre todo lo que no es archivo
   regular (ambos extremos de tubería, eventfd,
   epoll, timerfd y consola stdin, stdout y
   stderr) dan -22 EINVAL como el Linux real.
   syncfs devuelve 0 sobre cualquier descriptor
   válido, también tubería, epoll, eventfd,
   timerfd y consola, como el Linux real, porque
   sincroniza el sistema de archivos entero del
   descriptor y aquí no hay ninguno sucio que
   vaciar; sync devuelve 0 siempre, sin
   argumentos. Descriptor malo o ya cerrado da -9
   EBADF en las tres llamadas con descriptor, y
   los sellos del memfd, solos o combinados, no
   frenan ninguna de las cuatro, como el Linux
   real. SYNC.ELF (init-fsync/fsync.c, -pie, 14320
   bytes, clusters 5500 a 5513, código 4504, datos
   480, entrada 7014) verifica todo eso en anillo
   3, códigos de fallo 448 a 457 y sale 119 por
   exit_group, 162 llamadas, cs puerta 0x0043;
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/
   95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_FSYNC_OK, versión
   0x000C0057. Suite: 149 derivados, 148
   exigibles, 1 exento ath9k, 1002 ticks/s.
   Límites: sin namespace de archivos ni archivos
   de disco todavía, la FAT del cargador no se
   finge como ese namespace, así que no hay datos
   sucios de disco que sincronizar ni errores de
   E/S de disco que devolver; solo el memfd es
   archivo regular y su contenido ya está en
   memoria, sin mmap del memfd todavía; sin clone
   ni hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m599-fsync-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cl. ✅ M-601 sync_file_range/readahead/fadvise64
   estilo Linux (2026-12-25): trigésima pieza de la
   capa mínima Linux para el runtime Go, tras fsync
   de M-599: la familia de consejo de E/S,
   sync_file_range (277), readahead (187) y
   fadvise64 (221), verificada contra la semántica
   del Linux real medida con syscall cruda sobre
   memfd, tubería, eventfd, epoll, timerfd y
   consola de caracteres. sync_file_range devuelve
   0 sobre el memfd, el único archivo regular
   todavía, con banderas 0..7
   (WAIT_BEFORE|WRITE|WAIT_AFTER) y desplazamiento
   y longitud ignorados, también negativos o
   enormes, sin mover posición, contenido, tamaño
   ni tiempos, porque el dato ya vive en memoria y
   no hay disco detrás que vaciar por rangos;
   banderas con bits fuera de 0x7 dan -22 EINVAL
   mandando sobre el -29 ESPIPE de tubería en ambas
   direcciones, eventfd, epoll, timerfd y consola,
   y descriptor malo da -9 EBADF mandando sobre las
   banderas. readahead devuelve 0 sobre el memfd
   con desplazamiento y cuenta ignorados, también
   más allá del fin, sin mover posición ni tiempos:
   no hay caché de páginas que precargar porque el
   memfd ya vive en memoria, declarado sin fingir
   precarga; solo escritura (tubería y consola de
   salida) da -9 EBADF y legible no regular
   (tubería de lectura, stdin, eventfd, epoll y
   timerfd) da -22 EINVAL, como el Linux real.
   fadvise64 devuelve 0 sobre el memfd y también
   sobre eventfd, epoll, timerfd y consola con
   consejo 0..5 (NORMAL, RANDOM, SEQUENTIAL,
   WILLNEED, DONTNEED y NOREUSE) y desplazamiento
   y longitud ignorados; consejo fuera de rango da
   -22 EINVAL, pero la tubería en ambas direcciones
   da -29 ESPIPE mandando sobre el consejo
   inválido, descriptor malo da -9 EBADF mandando
   sobre todo y DONTNEED no descarta el contenido
   del memfd. Los sellos del memfd, solos o
   combinados, no frenan ninguna de las tres.
   ACONSE.ELF (init-aconsejar/aconsejar.c, -pie,
   18264 bytes, clusters 5600 a 5617, código 5817,
   datos 480, entrada 8407) verifica todo eso en
   anillo 3, códigos de fallo 458 a 467 y sale 120
   por exit_group, 225 llamadas, cs puerta 0x0043;
   SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
   MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 119/118/117/116/115/114/113/112/111/
   110/109/108/107/106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_ACONSEJAR_OK, versión
   0x000C0058. Suite: 150 derivados, 149
   exigibles, 1 exento ath9k, 1001 ticks/s.
   Límites: sin namespace de archivos ni archivos
   de disco todavía, la FAT del cargador no se
   finge como ese namespace; sin caché de páginas
   que precargar, descartar ni sincronizar por
   rangos, el consejo se valida y se acepta sin
   fingir efecto sobre disco; solo el memfd es
   archivo regular y su contenido ya está en
   memoria, sin mmap del memfd todavía; sin clone
   ni hilos de verdad todavía; arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m601-aconsejar-2026-12-25.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cm. ✅ M-604 msync/mincore estilo Linux
   (2026-12-26): trigésima primera pieza de la capa
   mínima Linux para el runtime Go, tras el consejo
   de E/S de M-601: msync (26) y mincore (27) sobre
   la arena mmap anónima de M-555, verificadas
   contra la semántica del Linux real medida con
   syscall cruda sobre mapeos anónimos. msync
   devuelve 0 sobre páginas asignadas con banderas
   0, MS_ASYNC, MS_INVALIDATE,
   MS_ASYNC|MS_INVALIDATE, MS_SYNC y
   MS_SYNC|MS_INVALIDATE, longitud redondeada a
   páginas y sin tocar contenido, protección ni
   residencia, porque el anónimo ya vive en memoria
   y no hay archivo ni disco detrás que sincronizar,
   sin fingir; banderas con bits fuera de 0x7 o
   MS_ASYNC|MS_SYNC juntos -22 EINVAL mandando sobre
   longitud 0 y rango no mapeado, dirección no
   alineada -22 primero, longitud 0 válida devuelve
   0 también sin mapear y rango nulo, no mapeado,
   cruzando a liberado o enorme -12 ENOMEM. mincore
   escribe un byte por página: 0 sin tocar desde que
   nació, se liberó o se descartó con MADV_DONTNEED
   y 1 tras escribir o leer, residencia real leída
   del bit de acceso que el CPU pone en la hoja;
   mprotect preserva la residencia y la reserva
   PROT_NONE sin tocar cuenta 0 también tras
   comprometerla hasta el primer toque; dirección
   no alineada -22 también con longitud 0, longitud
   0 sin mirar el vector, vector malo -14 EFAULT
   mandando sobre rango no mapeado validando el
   vector entero sin parcial declarado y en la arena
   exigiendo páginas asignadas y escribibles, rango
   malo -12. MSYNC.ELF (init-msync/msync.c, -pie,
   14024 bytes, clusters 5700 a 5713, código 3780,
   datos 240, entrada 6570) verifica todo eso en
   anillo 3, códigos de fallo 468 a 477 y sale 121
   por exit_group, 87 llamadas, cs puerta 0x0043;
   ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/
   STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
   FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 120/119/118/117/116/115/114/113/112/111/
   110/109/108/107/106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_MSYNC_OK, versión
   0x000C0059. Suite: 151 derivados, 150
   exigibles, 1 exento ath9k, 917 ticks/s.
   Límites: sin mapeo de archivo ni de memfd
   todavía, sin swap ni desalojo, arena mmap acotada
   tras la imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m604-msync-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cn. ✅ M-606 brk estilo Linux
   (2026-12-26): trigésima segunda pieza de la capa
   mínima Linux para el runtime Go, tras
   msync/mincore de M-604, y la que un malloc C
   (musl/glibc) usa junto a mmap: brk (12) sobre la
   arena anónima de M-555, verificado contra la
   semántica del Linux real medida con syscall
   cruda. El montón nace al final de la imagen,
   donde empieza la arena, y crece sobre páginas
   reales de esa arena marcadas como del montón,
   sin fingir memoria que no exista; la capacidad
   declarada es la arena entera tras la imagen,
   compartida con mmap. brk(0) devuelve el break
   actual, que nace alineado a página; crecer y
   encoger aceptan direcciones exactas al byte;
   las páginas nuevas nacen en cero y escribibles;
   encoger libera las páginas enteras sobrantes,
   que al recrecer vuelven en cero, y la cola de
   la página parcial se conserva, como el Linux
   real; pedir por debajo del inicio, enorme,
   negativo o más que la arena no mueve nada y
   devuelve el break actual, nunca un errno, como
   Linux; crecer hasta tocar un mapeo mmap pegado
   falla también con la página de guarda que el
   Linux real exige entre el fin de página del
   montón y el mapeo siguiente (medido: hasta el
   inicio del obstáculo o una página antes en
   dirección exacta falla, hasta el borde de
   página anterior sí vale). Como montón y mmap
   comparten arena first-fit, un mapeo pegado
   frena el crecimiento hasta liberarlo,
   declarado. mincore/msync/MADV_DONTNEED/
   mprotect/munmap valen sobre las páginas del
   montón como páginas de la arena, con hueco
   munmap que encoger y recrecer entrega en cero.
   BRK.ELF (init-brk/brk.c, -pie, 13984 bytes,
   clusters 5800 a 5813, código 2801, datos 240,
   entrada 5699) verifica todo eso en anillo 3,
   incluido patrón de malloc de 64 KiB por suma,
   códigos de fallo 478 a 486 y sale 122 por
   exit_group, 54 llamadas, cs puerta 0x0043;
   MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/
   PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/
   AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 121/120/119/118/117/116/
   115/114/113/112/111/110/109/108/107/106/105/
   104/103/102/101/100/99/98/97/96/95/94/93/92/
   91/85/86/90. Marcador CHASEOS_RUST_LINUX_BRK_OK,
   versión 0x000C0060. Suite: 152 derivados, 151
   exigibles, 1 exento ath9k, 990 ticks/s.
   Límites: sin RLIMIT_DATA aplicado (la capacidad
   es la arena), sin montón por proceso todavía,
   con planificador brk devuelve 0 declarado,
   arena mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m606-brk-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6co. ✅ M-607 mlock estilo Linux
   (2026-12-26): trigésima tercera pieza de la capa
   mínima Linux para el runtime Go, tras brk de
   M-606: mlock (149), munlock (150), mlockall
   (151), munlockall (152) y mlock2 (325) sobre la
   arena anónima de M-555, verificado contra la
   semántica del Linux real medida con syscall
   cruda. Sin swap ni desalojo declarado: lo real
   y observable es la población vista por mincore
   (mlock puebla sin toque, MLOCK_ONFAULT bloquea
   sin poblar), la marca de bloqueada
   (MADV_DONTNEED y MADV_FREE sobre bloqueada -22
   EINVAL sin tocar ninguna del rango) y el estado
   mlockall (CURRENT bloquea y puebla lo mapeado
   con protección sin fallar por reserva
   PROT_NONE, FUTURE hace nacer bloqueado y poblado
   el mapeo nuevo y el crecimiento del montón brk
   salvo ONFAULT, la reserva PROT_NONE bajo FUTURE
   se bloquea al comprometerla con mprotect,
   mlockall sin FUTURE apaga el FUTURE anterior y
   munlockall siempre 0 desbloqueando todo).
   Dirección redondeada hacia abajo y longitud
   hacia arriba con aritmética envolvente como el
   Linux real (la que desborda a 0, como -1, vale
   como longitud 0 con éxito sin mapear); rango no
   mapeado, nulo, enorme o cruzando a liberado -12
   ENOMEM sin parcial; mlock sobre PROT_NONE -12 y
   munlock sobre PROT_NONE o no bloqueada 0;
   mlock2 solo MLOCK_ONFAULT y otra bandera -22
   mandando sobre longitud 0; mlockall banderas 0,
   ONFAULT solo o bits fuera de 0x7 -22. mprotect
   conserva el bloqueo por PROT_NONE, munmap de
   bloqueada vale y el bloqueo muere con el mapeo.
   MLOCK.ELF (init-mlock/mlock.c, -pie, 13984
   bytes, clusters 5900 a 5913, código 4487, datos
   240, entrada 7373) verifica todo eso en anillo
   3, códigos de fallo 487 a 495 y sale 123 por
   exit_group, 113 llamadas, cs puerta 0x0043;
   BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
   EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/95/
   94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_MLOCK_OK, versión 0x000C0061.
   Suite: 153 derivados, 152 exigibles, 1 exento
   ath9k, 973 ticks/s. Límites: solo páginas de la
   arena (la imagen -12 declarado), sin
   RLIMIT_MEMLOCK aplicado (la capacidad es la
   arena), sin estado por proceso todavía, arena
   mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m607-mlock-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cp. ✅ M-608 mremap estilo Linux
   (2026-12-26): trigésima cuarta pieza de la capa
   mínima Linux para el runtime Go, tras mlock de
   M-607: mremap (25) sobre la arena anónima de
   M-555, verificado contra la semántica del Linux
   real medida con syscall cruda. Banderas fuera de
   MAYMOVE(1)|FIXED(2)|DONTUNMAP(4) o
   FIXED/DONTUNMAP sin MAYMOVE -22 EINVAL; dirección
   vieja no alineada -22; tamaño viejo o nuevo 0
   -22; tamaños redondeados hacia arriba a páginas;
   tamaño enorme -22; rango viejo no mapeado o nulo
   -14 EFAULT; encoger queda en el sitio y lo
   liberado al recrecer vuelve en cero; crecer en
   el sitio si lo siguiente está libre, también sin
   MAYMOVE, con páginas nuevas en cero; crecer
   pegado a otro mapeo sin MAYMOVE -12 ENOMEM y con
   MAYMOVE mueve copiando contenido, protección por
   página, bloqueo mlock y residencia mincore;
   mismo tamaño devuelve la misma dirección;
   MREMAP_FIXED mueve al destino reemplazando lo que
   hubiera, nueva no alineada -22, nula -1 EPERM,
   sobre sí mismo -22; MREMAP_DONTUNMAP solo con el
   mismo tamaño (otro -22 medido) dejando el origen
   reservado PROT_NONE. MREMAP.ELF
   (init-mremap/mremap.c, -pie, 13952 bytes,
   clusters 6000 a 6013, código 3531, datos 240,
   entrada 6457) verifica todo eso en anillo 3,
   códigos de fallo 496 a 504 y sale 124 por
   exit_group, 70 llamadas, cs puerta 0x0043;
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 123/122/121/120/
   119/118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/95/
   94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_MREMAP_OK, versión 0x000C0062.
   Suite: 154 derivados, 153 exigibles, 1 exento
   ath9k, 1006 ticks/s. Límites: sin fronteras de
   VMA todavía (rango viejo entero asignado en la
   arena y sin montón brk, destino FIXED dentro de
   la arena sin solapar ni tocar el montón,
   declarados), arena mmap acotada tras la imagen,
   el runtime Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m608-mremap-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cq. ✅ M-609 getrusage y times estilo Linux
   (getrusage 98 y times 100 sobre la contabilidad
   CPU por proceso de M-436, who truncado a int de
   32 bits con SELF/CHILDREN/THREAD válidos y otro
   -22 EINVAL mandando sobre el puntero, destino
   nulo o fuera de rango -14 EFAULT sin escribir y
   desalineado válido, rusage de 144 bytes con
   utime de anillo 3 a resolución de 1 ms avanzando
   al quemar CPU y stime en cero declarado sin
   distinción usuario/sistema todavía, CHILDREN y
   los 14 long restantes en cero declarado sin
   hijos reales ni mediciones por proceso, THREAD
   misma cuenta que SELF con un hilo por proceso,
   times nulo válido devolviendo el reloj, tms de
   32 bytes con cutime/cstime en cero y retorno en
   ticks de 100 Hz desde el arranque coherente con
   CLOCK_MONOTONIC, verificado contra el Linux real
   medido con syscall cruda; RUSAGE.ELF de 14088
   bytes, clusters 6100 a 6113, código 2794, datos
   736, entrada 5592) verifica todo eso en anillo 3,
   códigos de fallo 505 a 513 y sale 125 por
   exit_group, 31 llamadas, cs puerta 0x0043;
   MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 124/123/122/121/
   120/119/118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/98/97/96/
   95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETRUSAGE_OK, versión
   0x000C0063. Suite: 155 derivados, 154 exigibles,
   1 exento ath9k, 986 ticks/s. Límites: sin
   distinción usuario/sistema (stime 0 declarado),
   sin hijos reales (CHILDREN/cutime/cstime en
   cero), 14 long de rusage en cero declarado sin
   medir, arena mmap acotada tras la imagen, el
   runtime Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m609-rusage-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cr. ✅ M-610 grupos y sesiones estilo Linux
   (setpgid 109, getpgrp 111, setsid 112, getpgid
   121 y getsid 124 sobre la tabla de procesos con
   grupo y sesión por hueco, nace en grupo/sesión 1
   del init del núcleo, pid truncado a int de 32
   bits, inexistente o negativo -3 ESRCH, setpgid
   negativo -22 EINVAL, grupo inexistente o de otra
   sesión -1 EPERM, líder de sesión sin setpgid y
   líder de grupo sin setsid como el Linux real
   medido con syscall cruda; GRUPO.ELF de 13856
   bytes, clusters 6200 a 6213, código 2013,
   datos 224, entrada 4923) verifica todo eso
   en anillo 3, códigos de fallo 514 a 521 y sale
   126 por exit_group, 39 llamadas, cs puerta
   0x0043; RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
   SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
   MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 125/124/123/122/121/120/119/118/117/
   116/115/114/113/112/111/110/109/108/107/106/
   105/104/103/102/101/100/99/98/97/96/95/94/93/
   92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_SETPGID_OK, versión
   0x000C0064. Suite: 156 derivados, 155 exigibles,
   1 exento ath9k, 994 ticks/s. Límites: sin
   proceso 1 en la tabla de usuario (getpgid(1) y
   getsid(1) -3 ESRCH declarado), sin hijos todavía
   (setpgid solo mueve al corriente, otro existente
   -1 EPERM declarado), sin terminal de control ni
   señales de grupo, arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m610-grupo-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

7. Chase Go encima: primero init reducido compilado para nuestro
   espacio de usuario; luego el agente completo con API/modelo.
8. Gráfico liviano propio, USB HID, instalador y persistencia
   estilo Puppy.
9. Android: launcher Kotlin + Chase Go (ruta paralela, ver
   ANDROID-KOTLIN.md).
10. Wi-Fi chip por chip, sin promesa falsa y sin impresora en lo básico; mientras
    tanto ChaseOS Debian cubre el hardware real completo.

Presupuesto de RAM como ley: kernel + init en pocos MB, sistema
en reposo en cientos de MB como máximo, nunca GB obligatorios.

6cs. ✅ M-613 prioridad nice estilo Linux
   (getpriority 140 y setpriority 141 con
   PRIO_PROCESS/PRIO_PGRP/PRIO_USER sobre la tabla
   de procesos, nace nice 0 devolviendo 20 en las
   tres clases, which/who/prio truncados a int de
   32 bits, which inválido -22 EINVAL mandando sobre
   who, who inexistente o negativo -3 ESRCH, bajar
   el número nice sin privilegio -13 EACCES sin
   cambio y recorte a 19 como el Linux real medido
   con syscall cruda; PRIO.ELF de 13864 bytes,
   clusters 6300 a 6313, código 2324, datos 224,
   entrada 5242) verifica todo eso en anillo 3,
   códigos de fallo 522 a 529 y sale 127 por
   exit_group, 49 llamadas, cs puerta 0x0043;
   GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
   SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
   MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 126/125/124/123/122/121/120/119/118/
   117/116/115/114/113/112/111/110/109/108/107/
   106/105/104/103/102/101/100/99/98/97/96/95/94/
   93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETPRIORITY_OK, versión
   0x000C0065. Suite: 157 derivados, 156 exigibles,
   1 exento ath9k, 982 ticks/s. Límites: uid 0 fijo
   sin sistema de usuarios (PRIO_USER con who
   distinto de 0 da -3 ESRCH declarado), el nice
   guardado todavía no pondera el quantum del
   planificador (sigue la prioridad 1..4 de la
   llamada 10, declarado), setpriority de grupo o
   usuario sin cambios parciales ante -13, arena
   mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m613-prioridad-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o agrandar
   la ventana/arena para la imagen Go completa, una
   pieza verificable por corrida; WiFi chip por chip
   sigue esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en fallo
   en el paso de regresión QEMU desde M-570 pese a
   que la regresión local pasa completa, cuando se
   pueda leer el artefacto de registro de la
   corrida.

6ct. ✅ M-614 política de planificación estilo Linux
   (sched_setparam 142, sched_getparam 143,
   sched_setscheduler 144, sched_getscheduler 145,
   sched_get_priority_max 146,
   sched_get_priority_min 147 y
   sched_rr_get_interval 148 sobre la tabla de
   procesos, nace SCHED_OTHER prioridad 0, max/min
   99/1 FIFO/RR y 0/0 OTHER/BATCH/IDLE/DEADLINE/EXT,
   pid/policy truncados a int de 32 bits, pid
   negativo -22 EINVAL e inexistente -3 ESRCH, param
   nulo -22 mandando sobre pid y dirección mala -14
   EFAULT, FIFO/RR válidas -1 EPERM sin privilegio,
   RESET_ON_FORK guardada, desde IDLE salir -1
   EPERM sin cambio como el Linux real medido con
   syscall cruda en procesos frescos; SCHED.ELF de
   13864 bytes, clusters 6400 a 6413, código 3278,
   datos 224, entrada 6188) verifica todo eso en
   anillo 3, códigos de fallo 530 a 537 y sale 128
   por exit_group, 79 llamadas, cs puerta 0x0043;
   PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/
   SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/
   MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/95/
   94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_SCHED_GETSCHEDULER_OK, versión
   0x000C0066. Suite: 158 derivados, 157 exigibles,
   1 exento ath9k, 1000 ticks/s. Límites: política
   guardada sin ponderar el quantum ni el orden
   todavía (sigue PROC_PRIO 1..4, declarado),
   FIFO/RR/DEADLINE reales no fingidas, solo el
   corriente se cambia a sí mismo, intervalo RR real
   de la casa 10 ms frente a 2 ms medidos en Linux,
   arena mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena mayor;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m614-planificador-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o agrandar
   la ventana/arena para la imagen Go completa, una
   pieza verificable por corrida; WiFi chip por chip
   sigue esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en fallo
   en el paso de regresión QEMU desde M-570 pese a
   que la regresión local pasa completa, cuando se
   pueda leer el artefacto de registro de la corrida.

6cu. ✅ M-616 nombre de máquina y dominio estilo Linux
   (sethostname 170 y setdomainname 171 reflejadas en
   uname, nace chaseos/(none), longitud truncada a int
   de 32 bits con 0..64 valiendo y 64 exactos
   incluidos, más de 64 o negativa -22 EINVAL mandando
   sobre el puntero, puntero nulo o malo con longitud
   positiva -14 EFAULT sin cambio, longitud 0 con
   puntero nulo vaciando el campo y NUL incrustado
   guardado crudo como el Linux real medido con
   syscall cruda en espacio UTS aislado; NOMBRE.ELF de
   14088 bytes, clusters 6500 a 6513, código 2946,
   datos 616, entrada 5528) verifica todo eso en
   anillo 3, restaura chaseos/(none), códigos de fallo
   538 a 545 y sale 129 por exit_group, 32 llamadas, cs
   puerta 0x0043; SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 128/127/126/125/124/123/122/121/120/
   119/118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/95/94/
   93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_SETHOSTNAME_OK, versión
   0x000C0067. Suite: 159 derivados, 158 exigibles,
   1 exento ath9k, 980 ticks/s. Límites: un solo
   espacio UTS global sin namespaces por proceso, uid
   0 fijo sin modelo de CAP_SYS_ADMIN, sin persistencia
   entre arranques ni anuncio por red, arena mmap
   acotada tras la imagen, el runtime Go todavía no
   corre por clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m616-nombre-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o agrandar la
   ventana/arena para la imagen Go completa, una pieza
   verificable por corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado revisar por
   qué la CI de GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cv. ✅ M-622 máscara de creación de archivos
   estilo Linux (umask 95 por proceso, nace 022
   declarado sin fork que herede todavía,
   devuelve siempre la anterior y guarda la
   nueva recortada a 0777 con argumento truncado
   a 32 bits como el Linux real medido con
   syscall cruda, todavía sin recortar creación
   de archivos por no haber namespace ni openat;
   UMASK.ELF de 13856 bytes, clusters 6600 a
   6613, código 1393, datos 224, entrada 4343)
   verifica todo eso en anillo 3, restaura 022,
   códigos de fallo 546 a 553 y sale 130 por
   exit_group, 9 llamadas, cs puerta 0x0043;
   NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/
   BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   129/128/127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/96/
   95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_UMASK_OK, versión
   0x000C0068. Suite: 160 derivados, 159
   exigibles, 1 exento ath9k, 958 ticks/s.
   Límites: máscara guardada por proceso sin
   recortar creación de archivos todavía (solo
   memfd regular, sin namespace ni openat), sin
   herencia por fork, arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m622-umask-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cw. ✅ M-629 padre del proceso estilo Linux
   (getppid 110 por proceso, nace con padre 1 el
   init del núcleo declarado sin fork que cree
   hijos de usuario todavía, nunca da error y los
   argumentos se ignoran como el Linux real medido
   con syscall cruda, coincide con grupo y sesión
   1 de M-610; PADRE.ELF de 13856 bytes, clusters
   6700 a 6713, código 1452, datos 224, entrada
   4386) verifica todo eso en anillo 3, códigos de
   fallo 554 a 561 y sale 131 por exit_group, 9
   llamadas, cs puerta 0x0043;
   UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
   SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   130/129/128/127/126/125/124/123/122/121/120/
   119/118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/98/97/
   96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETPPID_OK, versión
   0x000C0069. Suite: 161 derivados, 160
   exigibles, 1 exento ath9k, 999 ticks/s.
   Límites: padre guardado por proceso sin
   jerarquía real todavía (sin fork, sin wait que
   recoja hijos, sin señal al morir el padre),
   arena mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m629-padre-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cx. ✅ M-630 resolución de reloj estilo Linux
   (clock_getres 229 con resolución real de la
   casa: REALTIME 1 s del RTC y familia
   monotónica 1 ms APIC coherente con
   clock_gettime sin fingir el 1 ns del Linux
   de desarrollo medido con syscall cruda,
   puntero nulo válido, reloj inválido -22
   EINVAL mandando sobre el puntero, puntero
   malo -14 EFAULT sin tocar el destino,
   relojes de CPU no ofrecidos -22 declarado e
   id truncado a int de 32 bits; RESOL.ELF de
   13984 bytes, clusters 6800 a 6813, código
   1909, datos 256, entrada 4851) verifica todo
   eso y la coherencia con clock_gettime en
   anillo 3, códigos de fallo 562 a 569 y sale
   132 por exit_group, 20 llamadas, cs puerta
   0x0043; PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
   FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
   FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 131/130/129/128/127/126/125/
   124/123/122/121/120/119/118/117/116/115/114/
   113/112/111/110/109/108/107/106/105/104/103/
   102/101/100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador
   CHASEOS_RUST_LINUX_CLOCK_GETRES_OK, versión
   0x000C006A. Suite: 162 derivados, 161
   exigibles, 1 exento ath9k, 969 ticks/s.
   Límites: resolución gruesa real (1 s pared,
   1 ms monotónico) sin relojes de CPU ni
   clock_nanosleep todavía, arena mmap acotada
   tras la imagen, el runtime Go todavía no
   corre por clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m630-resolucion-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cy. ✅ M-631 dormir por reloj estilo Linux
   (clock_nanosleep 230 relativo y abstime en
   REALTIME del RTC resolución 1 s y
   MONOTONIC/BOOTTIME ticks APIC resolución
   1 ms coherente con clock_gettime/getres
   sin fingir, solo bit 0 de flags como el
   Linux real medido con syscall cruda, reloj
   manda sobre el puntero desconocido -22
   EINVAL y MONOTONIC_RAW -95 EOPNOTSUPP, req
   nulo/malo -14 EFAULT, sec/nsec inválidos
   -22, abstime pasado vuelve ya, relojes de
   CPU no ofrecidos -22 declarado, tope 60 s
   y rem validado en cero de la casa
   declarados, reloj y flags truncados a int
   de 32 bits; DORMIR.ELF de 14080 bytes,
   clusters 6900 a 6913, código 2930, datos
   288, entrada 5820) verifica todo eso
   durmiendo de verdad medido con
   clock_gettime en anillo 3, códigos de
   fallo 570 a 577 y sale 133 por exit_group,
   43 llamadas, cs puerta 0x0043; RESOL/
   PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/
   TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 132/131/130/129/
   128/127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_CLOCK_NANOSLEEP_OK,
   versión 0x000C006B. Suite: 163 derivados,
   162 exigibles, 1 exento ath9k, 993
   ticks/s. Límites: resolución gruesa real
   (1 s pared, 1 ms monotónico) sin relojes
   de CPU, arena mmap acotada tras la imagen,
   el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m631-dormir-reloj-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6cz. ✅ M-632 hora de pared estilo Linux
   (gettimeofday 96 del mismo RTC que
   alimenta REALTIME con resolución
   declarada de 1 s y usec siempre 0 sin
   fingir microsegundos, zona obsoleta 0,0,
   nulos y punteros malos en el orden
   medido con syscall cruda en el Linux
   real: tz malo -14 sin tocar tv también
   con tv nulo, tv malo -14 con la zona ya
   escrita, tv nulo no toca tz; sin RTC -5
   EIO declarado; HORA.ELF de 14008 bytes,
   clusters 7000 a 7013, código 1833, datos
   272, entrada 4775) verifica todo eso en
   anillo 3 coherente con clock_gettime
   REALTIME, códigos de fallo 578 a 584 y
   sale 134 por exit_group, 13 llamadas, cs
   puerta 0x0043; DORMIR/RESOL/PADRE/UMASK/
   NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
   FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 133/132/
   131/130/129/128/127/126/125/124/123/
   122/121/120/119/118/117/116/115/114/
   113/112/111/110/109/108/107/106/105/
   104/103/102/101/100/99/98/97/96/95/94/
   93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETTIMEOFDAY_OK,
   versión 0x000C006C. Suite: 164
   derivados, 163 exigibles, 1 exento
   ath9k, 952 ticks/s. Límites: resolución
   gruesa real de 1 s, arena mmap acotada
   tras la imagen, el runtime Go todavía
   no corre por clone/hilos y arena mayor;
   sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m632-hora-pared-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6da. ✅ M-633 grupos suplementarios estilo Linux
   (getgroups 115 y setgroups 116 por proceso,
   nace sin grupos declarado sin fork que
   herede, lista tal cual con duplicados y
   orden, capacidad 32 de la casa declarada
   frente a 65536 del Linux medido, tamaño 0
   devuelve cuenta sin tocar puntero ni malo,
   sitio corto y negativo -22 EINVAL sin tocar
   destino, puntero malo -14 EFAULT, tamaño
   truncado a int de 32 bits, limpiar con 0
   sin mirar puntero, gid -1 -22 sin cambiar
   nada; GRUPOS.ELF de 13992 bytes, clusters
   7100 a 7113, código 2077, datos 544,
   entrada 4987) verifica todo eso en anillo 3,
   códigos de fallo 585 a 592 y sale 135 por
   exit_group, 24 llamadas, cs puerta 0x0043;
   HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/
   PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
   ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/
   PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
   EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/
   AUXV/INITELF/INITPIE/GOPIE intactos 134/
   133/132/131/130/129/128/127/126/125/124/
   123/122/121/120/119/118/117/116/115/114/
   113/112/111/110/109/108/107/106/105/104/
   103/102/101/100/99/98/97/96/95/94/93/92/
   91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETGROUPS_OK, versión
   0x000C006D. Suite: 165 derivados, 164
   exigibles, 1 exento ath9k, 991 ticks/s.
   Límites: sin sistema de usuarios ningún
   permiso consulta la lista, arena mmap
   acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m633-grupos-suplementarios-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6db. ✅ M-634 identidad guardada estilo Linux
   (getresuid 118 y getresgid 120, real efectiva
   guardada 0,0,0 declarado sin sistema de
   usuarios coherente con uid/gid 0 de M-570,
   medido con syscall cruda en el Linux real:
   nulo o malo -14 EFAULT, escribe en orden con
   anteriores ya escritos y siguientes intactos,
   alias vale, extra ignorados; RESID.ELF de
   14000 bytes, clusters 7200 a 7213, código
   1911, datos 240, entrada 4829) verifica todo
   eso en anillo 3, códigos de fallo 593 a 599 y
   sale 136 por exit_group, 11 llamadas, cs
   puerta 0x0043; GRUPOS/HORA/DORMIR/RESOL/
   PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/
   MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/
   TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 135/134/133/132/131/130/129/128/
   127/126/125/124/123/122/121/120/119/118/
   117/116/115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/99/98/97/
   96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_GETRESUID_OK, versión
   0x000C006E. Suite: 166 derivados, 165
   exigibles, 1 exento ath9k, 993 ticks/s.
   Límites: sin usuarios ni setuid/setgid ningún
   permiso consulta la identidad, arena mmap
   acotada tras la imagen, el runtime Go todavía
   no corre por clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m634-identidad-guardada-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen Go
   completa, una pieza verificable por corrida;
   WiFi chip por chip sigue esperando hardware
   real. Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de regresión
   QEMU desde M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer el
   artefacto de registro de la corrida.

6dc. ✅ M-635 tiempo estilo Linux (time 201,
   segundos desde 1970 del mismo RTC que
   REALTIME/gettimeofday, resolución declarada
   1 s; ajuste declarado: gettid 186 ya existía
   desde M-562, tid = pid sin hilos, probado en
   RELOJ/HILOS; medido con syscall cruda en el
   Linux real: devuelve y escribe lo mismo, nulo
   vale, malo -14 EFAULT, extra ignorados,
   desalineado vale, sin RTC -5 EIO declarado
   nunca fecha inventada; TIEMPO.ELF de 14008
   bytes, clusters 7300 a 7313, código 1718,
   datos 264, entrada 4636) verifica todo eso en
   anillo 3, códigos de fallo 600 a 606 y sale
   137 por exit_group, 10 llamadas, cs puerta
   0x0043; RESID/GRUPOS/HORA/DORMIR/RESOL/
   PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/
   MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/
   TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 136/135/134/133/132/131/130/129/
   128/127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_TIME_OK, versión
   0x000C006F. Suite: 167 derivados, 166
   exigibles, 1 exento ath9k, 973 ticks/s.
   Límites: resolución 1 s, sin hilos todavía
   (clone pendiente), arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m635-tiempo-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dd. ✅ M-636 directorio actual estilo Linux
   (getcwd 79, raíz "/" declarada sin chdir ni
   namespace todavía, coherente con
   newfstatat/statx M-592; medido con syscall
   cruda en el Linux real cwd "/" y "/tmp":
   devuelve longitud con NUL incluido 2 para
   "/", corto -34 ERANGE sin tocar y mandando
   sobre el puntero, nulo/malo con sitio -14
   EFAULT, tamaño de 64 bits sin truncar
   negativo enorme, extra ignorados,
   desalineado vale; CWD.ELF de 13952 bytes,
   clusters 7400 a 7413, código 1809, datos
   240, entrada 4727) verifica todo eso en
   anillo 3, códigos de fallo 607 a 613 y sale
   138 por exit_group, 13 llamadas, cs puerta
   0x0043; TIEMPO/RESID/GRUPOS/HORA/DORMIR/
   RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/
   TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 137/136/135/134/133/
   132/131/130/129/128/127/126/125/124/123/
   122/121/120/119/118/117/116/115/114/113/
   112/111/110/109/108/107/106/105/104/103/
   102/101/100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador CHASEOS_RUST_LINUX_GETCWD_OK,
   versión 0x000C0070. Suite: 168 derivados,
   167 exigibles, 1 exento ath9k, 1003
   ticks/s. Límites: sin chdir/fchdir la ruta
   siempre es "/", arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m636-directorio-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6de. ✅ M-637 cambiar de directorio estilo Linux
   (chdir 80, solo rutas que resuelven a la
   raíz "/" declarada sin namespace ni fchdir
   todavía, coherente con getcwd M-636 y
   newfstatat/statx M-592; medido con syscall
   cruda en el Linux real cwd "/" y "/tmp":
   raíz, punto, punto-punto y mezclas 0 con
   cwd en "/", vacía y ausente -2 ENOENT,
   archivo -20 ENOTDIR en el real y -2
   declarado aquí sin archivos, nulo/malo
   -14 EFAULT, componente mayor de 255 o
   ruta total de 4096 o más -36
   ENAMETOOLONG con 4095 válida y primer
   componente que falla decidiendo, extra
   ignorados; CHDIR.ELF de 14328 bytes,
   clusters 7500 a 7513, código 2383, datos
   4648, entrada 4858) verifica todo eso en
   anillo 3, códigos de fallo 614 a 620 y sale
   139 por exit_group, 30 llamadas, cs puerta
   0x0043; CWD/TIEMPO/RESID/GRUPOS/HORA/
   DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
   GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
   ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/
   PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/
   EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   138/137/136/135/134/133/132/131/130/129/
   128/127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_CHDIR_OK, versión
   0x000C0071. Suite: 169 derivados, 168
   exigibles, 1 exento ath9k, 988 ticks/s.
   Límites: sin fchdir el cwd siempre es la
   raíz, sin permisos ni usuarios, arena
   mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m637-chdir-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6df. ✅ M-639 abrir directorio raíz estilo Linux
   (open 2, openat 257 y fchdir 81 sobre la
   única raíz "/" declarada sin namespace
   todavía, coherente con getcwd/chdir
   M-636/M-637 y newfstatat/statx M-592; 12
   instancias por proceso, descripciones 4 a
   15; medido con syscall cruda en el Linux
   real: fd de directorio fstat 040755, read
   -21 EISDIR, write -9 EBADF, lseek
   SEEK_SET/CUR vale y SEEK_END -22, fchdir
   0, O_WRONLY/O_RDWR/O_CREAT/O_TRUNC -21,
   O_CREAT|O_EXCL -17, O_DIRECT -22, ausente
   o vacía -2, nula -14, openat dirfd malo
   -9, no directorio -20, absoluto ignora
   dirfd, fchdir consola -20 y fd malo -9,
   O_PATH sin acceso pero fchdir 0, F_GETFL
   O_LARGEFILE más banderas sin O_CLOEXEC;
   ABRIR.ELF de 14208 bytes, clusters 7600 a
   7613, código 2309, datos 480, entrada
   5195) verifica todo eso en anillo 3,
   códigos de fallo 621 a 628 y sale 140 por
   exit_group, 40 llamadas, cs puerta
   0x0043; CHDIR/CWD/TIEMPO/RESID/GRUPOS/
   HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/
   SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
   MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 139/138/137/136/135/134/133/132/
   131/130/129/128/127/126/125/124/123/122/
   121/120/119/118/117/116/115/114/113/112/
   111/110/109/108/107/106/105/104/103/102/
   101/100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador
   CHASEOS_RUST_LINUX_OPENAT_OK, versión
   0x000C0072. Suite: 170 derivados, 169
   exigibles, 1 exento ath9k, 1001 ticks/s.
   Límites: solo la raíz existe, sin
   getdents todavía, sin permisos ni
   usuarios, arena mmap acotada tras la
   imagen, el runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m639-abrir-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dg. ✅ M-640 listar directorio raíz estilo Linux
   (getdents64 217 sobre el descriptor de la
   única raíz "/" declarada sin namespace
   todavía, solo "." y ".." tipo directorio
   inodo 1; medido con syscall cruda en el
   Linux real sobre directorio vacío: dos
   entradas de 24 bytes, 48 en total, d_off
   1 y 2147483647, siguiente 0, lseek 0
   rebobina, buffer 24 a 47 solo la primera
   con posición 1, menor de 24 o cuenta
   negativa -22 sin mover, fd malo -9, no
   directorio -20, O_PATH -9, buffer nulo
   -14 sin mover, duplicado comparte
   posición; LISTA.ELF de 14248 bytes,
   clusters 7700 a 7713) verifica todo eso
   en anillo 3, códigos de fallo 629 a 636
   y sale 141 por exit_group; ABRIR/CHDIR/
   CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
   RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/
   GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
   ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
   SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/
   SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
   FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 140/139/138/137/
   136/135/134/133/132/131/130/129/128/
   127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/
   109/108/107/106/105/104/103/102/101/
   100/99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador
   CHASEOS_RUST_LINUX_GETDENTS_CLASICO_OK, versión
   0x000C0073. Suite: 171 derivados, 170
   exigibles, 1 exento ath9k, 922 ticks/s.
   Límites: solo la raíz y sus dos
   entradas, sin permisos ni usuarios,
   arena mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m640-listar-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dh. ✅ M-642 acceso a la raíz estilo Linux
   (access 21 y faccessat 269 sobre la única
   raíz "/" declarada sin namespace todavía,
   F_OK/R_OK/W_OK/X_OK 0 con modo 040755 dueño
   0; medido con syscall cruda en el Linux
   real: modo con bits fuera de 7 -22 antes
   que ruta y dirfd, truncado a int, vacía o
   ausente -2, nula -14, dirfd malo relativo
   -9, consola -20, absoluto ignora dirfd,
   banderas ignoradas; ACCESO.ELF de 13856
   bytes, clusters 7800 a 7813) verifica todo
   eso en anillo 3, códigos de fallo 637 a 644
   y sale 142 por exit_group; LISTA/ABRIR/
   CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
   RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
   FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/
   FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 141/140/139/138/137/136/135/
   134/133/132/131/130/129/128/127/126/125/124/
   123/122/121/120/119/118/117/116/115/114/113/
   112/111/110/109/108/107/106/105/104/103/102/
   101/100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_ACCESS_OK,
   versión 0x000C0074. Suite: 172 derivados,
   171 exigibles, 1 exento ath9k, 977 ticks/s.
   Límites: solo la raíz resuelve, sin
   permisos ni usuarios, arena mmap acotada
   tras la imagen, el runtime Go todavía no
   corre por clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m642-acceso-2026-12-26.log.
6di. ✅ M-643 sistema de archivos de la raíz
   estilo Linux (statfs 137 y fstatfs 138 sobre
   la única raíz "/" declarada sin namespace
   todavía, sistema pseudo en memoria tipo
   ramfs 0x858458f6, bloque/fragmento 4096,
   conteos de bloques e inodos 0 sin fingir
   capacidad, fsid 1,0, namelen 255, banderas
   y reserva 0; medido con syscall cruda en el
   Linux real: vacía o ausente -2, nula o
   destino malo -14, la ruta manda sobre el
   destino, fd malo -9 manda sobre el destino,
   O_PATH y consola valen, fd truncado a int,
   extra ignorados, error no toca destino;
   STATFS.ELF de 13896 bytes, clusters 7900 a
   7913) verifica todo eso en anillo 3, códigos
   de fallo 645 a 652 y sale 143 por
   exit_group; ACCESO/LISTA/ABRIR/CHDIR/CWD/
   TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/
   UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/
   SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/
   AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos
   142/141/140/139/138/137/136/135/134/133/132/
   131/130/129/128/127/126/125/124/123/122/121/
   120/119/118/117/116/115/114/113/112/111/110/
   109/108/107/106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_STATFS_OK, versión
   0x000C0075. Suite: 173 derivados, 172
   exigibles, 1 exento ath9k, 978 ticks/s.
   Límites: solo la raíz resuelve, todo
   descriptor válido describe ese sistema
   declarado, sin permisos ni usuarios, arena
   mmap acotada tras la imagen, el runtime Go
   todavía no corre por clone/hilos y arena
   mayor; sin WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m643-statfs-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dj. ✅ M-645 enlace simbólico de la raíz
   estilo Linux (readlink 89 y readlinkat 267
   sobre la única raíz "/" declarada sin
   namespace todavía, la raíz es directorio y
   no enlace así que -22 EINVAL sin fingir
   destino; medido con syscall cruda en el
   Linux real: raíz/punto/punto-punto -22 con
   búfer nulo/malo y tamaño 0 o negativo,
   vacía/ausente -2, nula/mala -14, ausente
   con búfer malo -2, dirfd malo relativo -9
   incluso vacía, absoluto ignora dirfd,
   consola relativa -20 pero vacía -2, dirfd
   directorio y O_PATH valen, dirfd truncado
   a int, extra ignorados, error no toca
   búfer; ENLACE.ELF de 13856 bytes, clusters
   8000 a 8013) verifica todo eso en anillo 3,
   códigos de fallo 653 a 660 y sale 144 por
   exit_group; STATFS/ACCESO/LISTA/ABRIR/
   CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/
   RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/
   TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 143/142/141/140/139/
   138/137/136/135/134/133/132/131/130/129/
   128/127/126/125/124/123/122/121/120/119/
   118/117/116/115/114/113/112/111/110/109/
   108/107/106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_READLINK_OK, versión
   0x000C0076. Suite: 174 derivados, 173
   exigibles, 1 exento ath9k, 1007 ticks/s.
   Límites: solo la raíz resuelve y no hay
   enlaces todavía, sin permisos ni usuarios,
   arena mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi real
   todavía. Evidencia
   evidencia/prueba-qemu-m645-enlace-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dk. ✅ M-646 permisos de la raíz estilo
   Linux (chmod 90, fchmod 91 y fchmodat 268
   sobre la única raíz "/" declarada sin
   namespace todavía, el modo vive en estado
   del kernel nace 0755 y stat lo describe
   040000|modo y access da 0 incluso con
   0000 como el Linux medido con uid 0 sin
   usuarios todavía; medido con syscall cruda
   en el Linux real sobre directorio temporal
   propio: modo truncado a mode_t de 32 bits
   y enmascarado a 07777 sin error jamás
   010000 da 0000 -1 da 07777 tipo incluido
   descartado setuid/setgid/sticky guardados,
   vacía/ausente -2, nula/mala -14, fchmod
   directorio y consola guardan modo
   malo/O_PATH -9 fd truncado a int otro
   descriptor -95 declarado, fchmodat
   banderas ignoradas enteras en la llamada
   cruda 0x100/0x200/0x400/1/0x1000/-1 dan 0
   vacía con 0x1000 sigue -2 dirfd malo
   relativo -9 pero vacía -2 antes que el
   dirfd consola relativa -20 pero vacía -2
   absoluto ignora dirfd dirfd directorio y
   O_PATH valen dirfd truncado a int extra
   ignorados; CHMOD.ELF de 14040 bytes,
   clusters 8100 a 8113) verifica todo eso
   en anillo 3 corriendo el último, restaura
   040755, códigos de fallo 661 a 668 y sale
   145 por exit_group; ENLACE/STATFS/ACCESO/
   LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/
   HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/
   SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
   MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/
   PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/
   POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 144/143/142/141/140/139/138/137/
   136/135/134/133/132/131/130/129/128/127/
   126/125/124/123/122/121/120/119/118/117/
   116/115/114/113/112/111/110/109/108/107/
   106/105/104/103/102/101/100/99/98/97/96/
   95/94/93/92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_CHMOD_OK, versión
   0x000C0077. Suite: 175 derivados, 174
   exigibles, 1 exento ath9k, 1004
   ticks/s. Límites: solo la raíz y la
   consola guardan modo, sin usuarios ni
   persistencia, arena mmap acotada tras la
   imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi
   real todavía. Evidencia
   evidencia/prueba-qemu-m646-chmod-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dl. ✅ M-647 dueño de la raíz estilo
   Linux (chown 92, fchown 93, lchown 94 y
   fchownat 260 sobre la única raíz "/"
   declarada sin namespace todavía, el dueño
   vive en estado del kernel nace 0/0 y
   stat/statx lo describen y la consola
   guarda el suyo, sin usuarios todavía;
   medido con syscall cruda en el Linux real
   sobre directorio temporal propio: uid/gid
   truncados a 32 bits, -1 no cambia ese
   lado, -2 da -22 EINVAL sin parcial y
   después de resolver ruta o descriptor,
   vacía/ausente -2, nula/mala -14, chown
   con modo 047777 no limpia
   setuid/setgid/sticky con uid 0, lchown
   igual que chown en la raíz que no es
   enlace, fchown directorio y consola
   guardan dueño malo/O_PATH -9 fd truncado
   a int otro descriptor -95 declarado,
   fchownat banderas validadas primero solo
   0x100 NOFOLLOW y 0x1000 EMPTY_PATH
   truncadas a int otra -22 incluso con ruta
   nula/ausente/dirfd malo, vacía con 0x1000
   actúa sobre el dirfd AT_FDCWD raíz
   directorio y O_PATH valen consola cambia
   su dueño malo -9, vacía sin 0x1000 -2
   incluso con dirfd malo, dirfd malo
   relativo -9 consola relativa -20 pero
   vacía -2 absoluto ignora dirfd dirfd
   truncado a int extra ignorados;
   CHOWN.ELF de 14040 bytes, clusters 8200 a
   8213) verifica todo eso en anillo 3
   corriendo el último, restaura 0/0,
   códigos de fallo 669 a 677 y sale 146 por
   exit_group; CHMOD/ENLACE/STATFS/ACCESO/
   LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/
   GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/
   NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/
   FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/
   RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/
   INITELF/INITPIE/GOPIE intactos 145/144/
   143/142/141/140/139/138/137/136/135/134/
   133/132/131/130/129/128/127/126/125/124/
   123/122/121/120/119/118/117/116/115/114/
   113/112/111/110/109/108/107/106/105/104/
   103/102/101/100/99/98/97/96/95/94/93/92/
   91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_CHOWN_OK, versión
   0x000C0078. Suite: 176 derivados, 175
   exigibles, 1 exento ath9k, 995
   ticks/s. Límites: solo la raíz y la
   consola guardan dueño, sin usuarios ni
   persistencia, arena mmap acotada tras la
   imagen, el runtime Go todavía no corre
   por clone/hilos y arena mayor; sin WiFi
   real todavía. Evidencia
   evidencia/prueba-qemu-m647-chown-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dm. ✅ M-653 tiempos de la raíz estilo
   Linux (utimes 235, futimesat 261 y
   utimensat 280 sobre la única raíz "/"
   declarada sin namespace todavía,
   atime/mtime viven en estado del kernel
   y stat/statx los describen con
   sec+nsec y la consola guarda los suyos,
   antes de fijarlos stat describe
   nacimiento como hasta ahora y fijar
   sec 0 explícito se ve 0, ctime queda
   nacimiento declarado; medido con
   syscall cruda en el Linux real sobre
   directorio temporal propio: utimensat
   guarda sec+nsec exactos, UTIME_OMIT no
   toca ese lado e ignora su sec,
   UTIME_NOW y times nulo ponen ahora
   (aquí segundos RTC resolución 1 s,
   nsec 0 declarado), nsec 1000000000, -1
   u OMIT+2 dan -22 EINVAL sin parcial y
   se validan después de resolver
   ruta/dirfd, sec negativo se guarda,
   vacía sin EMPTY_PATH -2 incluso con
   dirfd malo, vacía con 0x1000 actúa
   sobre el dirfd AT_FDCWD raíz
   directorio y O_PATH valen consola
   guarda sus tiempos malo -9, ausente
   -2, nula/mala -14, puntero de tiempos
   malo -14 manda antes que ruta
   ausente/nula/dirfd malo, banderas solo
   0x100 NOFOLLOW y 0x1000 EMPTY_PATH
   truncadas a int otra -22 manda primero
   incluso con ruta nula/ausente, dirfd
   malo relativo -9 consola relativa -20
   absoluto ignora dirfd dirfd truncado a
   int extra ignorados otro descriptor
   -95 declarado; utimes timeval usec
   como nsec=usec*1000, nulo ahora, usec
   1000000 o -1 -22 sin parcial y manda
   antes que la ruta, puntero malo -14
   también antes, vacía/ausente -2 nula
   -14 con tiempos válidos; futimesat
   como utimes con dirfd, vacía siempre
   -2 sin EMPTY_PATH, usec malo -22 manda
   antes que dirfd/ruta, nulo ahora,
   relativo a directorio ok, consola
   relativa -20, absoluto ignora dirfd;
   TIEMPOS.ELF de 18120 bytes, clusters
   8214 a 8231) verifica todo eso en
   anillo 3 corriendo el último, restaura
   raíz y consola a 0/0 fijo, códigos de
   fallo 678 a 687 y sale 147 por
   exit_group; CHOWN/CHMOD/ENLACE/STATFS/
   ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/
   RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/
   UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/
   MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/
   FALLOC/FTRUNC/PREADV2/PREADV/PREAD/
   STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/
   HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/
   SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos 146/145/144/143/142/141/140/
   139/138/137/136/135/134/133/132/131/
   130/129/128/127/126/125/124/123/122/
   121/120/119/118/117/116/115/114/113/
   112/111/110/109/108/107/106/105/104/
   103/102/101/100/99/98/97/96/95/94/93/
   92/91/85/86/90. Marcador
   CHASEOS_RUST_LINUX_UTIMENS_OK, versión
   0x000C0079. Suite: 177 derivados, 176
   exigibles, 1 exento ath9k, 992
   ticks/s. Límites: solo la raíz y la
   consola guardan tiempos, ahora con
   resolución RTC de 1 s y nsec 0, ctime
   nacimiento, sin persistencia, arena
   mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi
   real todavía. Evidencia
   evidencia/prueba-qemu-m653-tiempos-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida.
6dn. ✅ M-659 truncar por ruta estilo
   Linux (truncate 76 por ruta,
   complemento de ftruncate 77 ya
   existente sobre el memfd, sobre la
   única raíz "/" declarada sin namespace
   todavía; la raíz es directorio y no
   hay éxito que fingir: todo lo que
   resuelve a la raíz da -21 EISDIR como
   el Linux real, medido con syscall
   cruda en el Linux real sobre
   directorio temporal propio uid 0:
   directorio con longitud 0, 5 o enorme
   2^62 -21 EISDIR también ".", "..",
   enlace a directorio y barra final,
   archivo regular de contraste acepta
   5, 0, 100, 2^62 y 2^63-1 con tamaño
   exacto aquí sin archivo regular por
   ruta declarado, longitud negativa -22
   EINVAL manda primero antes de
   resolver ruta directorio/vacía/
   ausente/nula/mala/no-directorio con
   -1 dan -22, vacía/ausente -2 ENOENT
   nula/mala -14 EFAULT fifo y /dev/null
   -22 componente mayor de 255 -36
   ENAMETOOLONG archivo con barra final
   o como componente -20 ENOTDIR aquí
   ausente sigue -2 declarado extra
   ignorados; TRUNCAR.ELF de 13984
   bytes, clusters 8254 a 8267) verifica
   todo eso en anillo 3 corriendo el
   último sin mover estado, códigos de
   fallo 688 a 694 y sale 148 por
   exit_group; TIEMPOS/CHOWN/CHMOD/
   ENLACE/STATFS/ACCESO/LISTA/ABRIR/
   CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/
   DORMIR/RESOL/PADRE/UMASK/NOMBRE/
   SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 147/146/145/144/143/
   142/141/140/139/138/137/136/135/134/
   133/132/131/130/129/128/127/126/125/
   124/123/122/121/120/119/118/117/116/
   115/114/113/112/111/110/109/108/107/
   106/105/104/103/102/101/100/99/98/
   97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_TRUNCATE_OK,
   versión 0x000C007A. Suite: 178
   derivados, 177 exigibles, 1 exento
   ath9k, 997 ticks/s. Límites: solo
   la raíz resuelve y es directorio, así
   que truncate nunca tiene éxito por
   ruta todavía; el único archivo
   regular sigue siendo el memfd por
   ftruncate, sin persistencia, arena
   mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi
   real todavía. Evidencia
   evidencia/prueba-qemu-m659-truncar-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la imagen
   Go completa, una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda anotado
   revisar por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU desde
   M-570 pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida,
   podar la cola viva, que sigue por encima
   del umbral de 50 completadas, y retirar
   ~/workspace/.qemu-root-m608 cuando el
   sistema vuelva a tener QEMU instalado.
6do. ✅ M-662 borrado de la raíz estilo
   Linux (rmdir 84, unlink 87 y
   unlinkat 263 sobre la única raíz
   "/" declarada sin namespace
   todavía; la raíz es el único
   directorio y nada se borra sin
   fingir, medido con syscall cruda
   en el Linux real sobre directorio
   temporal propio uid 0: unlink de
   directorio -21 EISDIR por "/",
   ".", "..", "//", "/./", "/../" y
   barra final, enlace a directorio
   sí se borra aquí sin enlaces
   declarado; rmdir distingue la
   forma del último componente, solo
   barras -16 EBUSY, "." al final
   -22 EINVAL y ".." al final -39
   ENOTEMPTY también con dirfd en
   unlinkat AT_REMOVEDIR; directorio
   vacío y archivo regular reales sí
   se borran, aquí ninguno por ruta
   declarado; vacía/ausente -2
   ENOENT, nula/mala -14 EFAULT,
   componente mayor de 255 -36
   ENAMETOOLONG, archivo como
   componente -20 ENOTDIR aquí
   ausente sigue -2 declarado, extra
   ignorados; unlinkat banderas
   truncadas a int, solo 0x200
   AT_REMOVEDIR y otra -22 manda
   primero incluso con ruta nula o
   ausente, dirfd malo relativo -9
   EBADF pero vacía -2 antes,
   absoluto ignora dirfd, nula -14
   antes, consola relativa -20
   ENOTDIR, dirfd directorio y
   O_PATH valen, dirfd truncado a
   int; BORRAR.ELF de 13984 bytes,
   clusters 8294 a 8307) verifica
   todo eso en anillo 3 corriendo el
   último sin mover estado, códigos
   de fallo 695 a 703 y sale 149 por
   exit_group; TRUNCAR/TIEMPOS/
   CHOWN/CHMOD/ENLACE/STATFS/ACCESO/
   LISTA/ABRIR/CHDIR/CWD/TIEMPO/
   RESID/GRUPOS/HORA/DORMIR/RESOL/
   PADRE/UMASK/NOMBRE/SCHED/PRIO/
   GRUPO/RUSAGE/MREMAP/MLOCK/BRK/
   MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 148/147/
   146/145/144/143/142/141/140/139/
   138/137/136/135/134/133/132/131/
   130/129/128/127/126/125/124/123/
   122/121/120/119/118/117/116/115/
   114/113/112/111/110/109/108/107/
   106/105/104/103/102/101/100/99/
   98/97/96/95/94/93/92/91/85/86/90.
   Marcador
   CHASEOS_RUST_LINUX_UNLINK_OK,
   versión 0x000C007B. Suite: 179
   derivados, 178 exigibles, 1
   exento ath9k, 995 ticks/s.
   Límites: solo la raíz resuelve y
   es directorio, así que el borrado
   nunca tiene éxito por ruta
   todavía, sin persistencia, arena
   mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m662-borrar-2026-12-26.log.
   Siguiente paso: clone/hilos de
   verdad o agrandar la ventana/
   arena para la imagen Go completa,
   una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda
   anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso
   de regresión QEMU desde M-570
   pese a que la regresión local
   pasa completa, cuando se pueda
   leer el artefacto de registro de
   la corrida, podar la cola viva,
   que sigue por encima del umbral
   de 50 completadas, y retirar
   ~/workspace/.qemu-root-m608
   cuando el sistema vuelva a tener
   QEMU instalado.
6dp. ✅ M-663 creación de directorio de
   la raíz estilo Linux (mkdir 83 y
   mkdirat 258 sobre la única raíz
   "/" declarada sin namespace
   todavía; todo lo que resuelve a
   la raíz ya existe y da -17
   EEXIST y no hay directorio nuevo
   que crear sin fingir, medido con
   syscall cruda en el Linux real
   sobre directorio temporal propio
   uid 0: mkdir de existente -17
   EEXIST por "/", ".", "..", "//",
   "/./", "/../", "./", "../" y
   barra final, también sobre
   archivo regular y enlace a
   directorio, modo ignorado si ya
   existe 0, 0777, 0107777, -1 y
   enorme todos -17; directorio
   nuevo real sí se crea con modo
   & ~umask, 0777 con umask 022
   queda 0755, con umask 077 queda
   0700, modo 0 queda 0, -1 y
   0107777 quedan 01755 sticky
   guardado y setuid/setgid
   quitados, aquí sin namespace sin
   éxito declarado; vacía/ausente
   -2 ENOENT, nula/mala -14 EFAULT,
   componente mayor de 255 -36
   ENAMETOOLONG, 255 exactos sí se
   crea en el real, archivo como
   componente -20 ENOTDIR, archivo
   con barra final -17, aquí
   ausente sigue -2 declarado,
   extra ignorados; mkdirat dirfd
   malo relativo -9 EBADF también
   con componente largo manda sobre
   -36, pero vacía -2 antes,
   absoluto ignora dirfd, nula/mala
   -14 antes, consola relativa -20
   ENOTDIR, dirfd directorio y
   O_PATH valen, dirfd truncado a
   int; CREAR.ELF de 13984 bytes,
   clusters 8334 a 8347) verifica
   todo eso en anillo 3 corriendo
   el último sin mover estado,
   códigos de fallo 704 a 710 y
   sale 150 por exit_group; BORRAR/
   TRUNCAR/TIEMPOS/CHOWN/CHMOD/
   ENLACE/STATFS/ACCESO/LISTA/
   ABRIR/CHDIR/CWD/TIEMPO/RESID/
   GRUPOS/HORA/DORMIR/RESOL/PADRE/
   UMASK/NOMBRE/SCHED/PRIO/GRUPO/
   RUSAGE/MREMAP/MLOCK/BRK/MSYNC/
   ACONSE/SYNC/FALLOC/FTRUNC/
   PREADV2/PREADV/PREAD/STAT/MEMFD/
   VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/
   MMAP/TLS/SYSCALL/AUXV/INITELF/
   INITPIE/GOPIE intactos 149/148/
   147/146/145/144/143/142/141/140/
   139/138/137/136/135/134/133/132/
   131/130/129/128/127/126/125/124/
   123/122/121/120/119/118/117/116/
   115/114/113/112/111/110/109/108/
   107/106/105/104/103/102/101/100/
   99/98/97/96/95/94/93/92/91/85/
   86/90. Marcador
   CHASEOS_RUST_LINUX_MKDIR_OK,
   versión 0x000C007C. Suite: 180
   derivados, 179 exigibles, 1
   exento ath9k, 1001 ticks/s.
   Límites: solo la raíz resuelve y
   ya existe, así que la creación
   nunca tiene éxito por ruta
   todavía, sin persistencia, arena
   mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin
   WiFi real todavía. Evidencia
   evidencia/prueba-qemu-m663-crear-2026-12-26.log.
   Siguiente paso: clone/hilos de
   verdad o agrandar la ventana/
   arena para la imagen Go completa,
   una pieza verificable por
   corrida; WiFi chip por chip sigue
   esperando hardware real. Queda
   anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso
   de regresión QEMU desde M-570
   pese a que la regresión local
   pasa completa, cuando se pueda
   leer el artefacto de registro de
   la corrida, podar la cola viva,
   que sigue por encima del umbral
   de 50 completadas, y retirar
   ~/workspace/.qemu-root-m608
   cuando el sistema vuelva a tener
   QEMU instalado.
6dq. ✅ M-666 renombrar la raíz estilo
   Linux (rename 82, renameat 264 y
   renameat2 316 sobre la única raíz
   declarada sin namespace todavía, la
   raíz no se puede mover ni ser
   destino y da -16 EBUSY y no hay
   nombre nuevo que crear sin fingir,
   medido con syscall cruda en el Linux
   real sobre directorio temporal
   propio uid 0: renombrar punto o
   punto-punto a cualquier cosa -16
   EBUSY y cualquier cosa a punto o
   punto-punto -16, barra a barra -16
   y barra a otro nombre -18 EXDEV en
   el real cruce de montaje aquí una
   sola raíz sin otro montaje declarado
   -16 para todo lo que resuelve a la
   raíz, directorio o archivo real sí
   se renombra sobre directorio vacío o
   archivo se reemplaza directorio
   sobre archivo -20 ENOTDIR archivo
   sobre directorio -21 EISDIR enlace
   se mueve el enlace aquí sin
   namespace sin éxito declarado,
   vacía/ausente -2 ENOENT nula/mala
   -14 EFAULT mandando sobre el ocupado
   componente mayor de 255 -36
   ENAMETOOLONG 255 exactos sí vale en
   el real archivo como componente -20
   aquí ausente sigue -2 declarado
   extra ignorados, orden banderas
   renameat2 primero luego ruta vieja
   vacía -2 y nula -14 antes que su
   dirfd su dirfd ruta nueva y su
   dirfd si cualquiera resuelve a la
   raíz -16 manda sobre el error de la
   otra y entre ausente y largo manda
   la vieja, renameat dirfd malo
   relativo -9 EBADF también con
   componente largo absoluto ignora
   dirfd consola relativa -20 ENOTDIR
   dirfd directorio y O_PATH valen
   dirfd truncado a int, renameat2
   banderas truncadas a u32 válidas 0
   1 NOREPLACE 2 EXCHANGE 4 WHITEOUT y
   5 NOREPLACE+WHITEOUT inválidas 3 6
   7 8 y -1 dan -22 EINVAL mandando
   primero incluso con ruta nula vacía
   o dirfd malo y con válidas la raíz
   sigue -16; RENOMBR.ELF de 13992
   bytes, clusters 8374 a 8387)
   verifica todo eso en anillo 3
   corriendo el último sin mover
   estado, códigos de fallo 711 a 717 y
   sale 151 por exit_group; CREAR/
   BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/
   ENLACE/STATFS/ACCESO/LISTA/ABRIR/
   CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/
   DORMIR/RESOL/PADRE/UMASK/NOMBRE/
   SCHED/PRIO/GRUPO/RUSAGE/MREMAP/
   MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/
   FTRUNC/PREADV2/PREADV/PREAD/STAT/
   MEMFD/VEC/TIMER/SELECT/POLL/EVFD/
   EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/
   IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/
   TLS/SYSCALL/AUXV/INITELF/INITPIE/
   GOPIE intactos 150/149/148/147/146/
   145/144/143/142/141/140/139/138/
   137/136/135/134/133/132/131/130/
   129/128/127/126/125/124/123/122/
   121/120/119/118/117/116/115/114/
   113/112/111/110/109/108/107/106/
   105/104/103/102/101/100/99/98/97/
   96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_RENAME_OK,
   versión 0x000C007D. Suite: 181
   derivados, 180 exigibles, 1 exento
   ath9k, 998 ticks/s. Límites: solo la
   raíz resuelve y no se mueve, así que
   renombrar nunca tiene éxito por ruta
   todavía, sin persistencia, arena
   mmap acotada tras la imagen, el
   runtime Go todavía no corre por
   clone/hilos y arena mayor; sin WiFi
   real todavía. Evidencia
   evidencia/prueba-qemu-m666-renombrar-2026-12-26.log.
   Siguiente paso: clone/hilos de
   verdad o agrandar la ventana/arena
   para la imagen Go completa, una
   pieza verificable por corrida; WiFi
   chip por chip sigue esperando
   hardware real. Queda anotado revisar
   por qué la CI de GitHub cierra en
   fallo en el paso de regresión QEMU
   desde M-570 pese a que la regresión
   local pasa completa, cuando se pueda
   leer el artefacto de registro de la
   corrida, y podar la cola viva, que
   sigue por encima del umbral de 50
   completadas.
6dr. ✅ M-668 enlace simbólico de la raíz
   estilo Linux (symlink 88 y symlinkat
   266 sobre la única raíz declarada sin
   namespace todavía, crear el enlace
   donde la ruta ya existe da -17 EEXIST y
   no hay nombre nuevo que crear sin
   fingir, medido con syscall cruda en el
   Linux real sobre directorio temporal
   propio uid 0: linkpath existente -17
   por barra punto punto-punto doble barra
   barra final directorio archivo enlace y
   colgante, nombre nuevo real sí se crea
   también colgante aquí sin namespace sin
   éxito declarado ausente sigue -2, barra
   final sobre nombre nuevo -2 archivo
   como componente -20 aquí ausente sigue
   -2 declarado, vacía/ausente -2
   nula/mala -14 componente mayor de 255
   -36 255 exactos sí se crea en el real
   extra ignorados, objetivo validado
   primero y entero vacío -2 nulo/malo -14
   más de 4095 -36 4095 exactos y
   componente de 300 valen destino
   colgante vale mandando sobre linkpath
   existente vacío nulo o largo y sobre el
   dirfd, symlinkat tras el objetivo
   linkpath vacía -2 y nula -14 antes que
   el dirfd dirfd malo relativo -9 también
   con componente largo absoluto ignora
   dirfd consola relativa -20 dirfd
   directorio y O_PATH valen dirfd
   truncado a int; SIMBOL.ELF de 14024
   bytes, clusters 8414 a 8427) verifica
   todo eso en anillo 3 corriendo el
   último sin mover estado, códigos de
   fallo 718 a 724 y sale 152 por
   exit_group;
   RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos
   151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_SYMLINK_OK,
   versión 0x000C007E. Suite: 182
   derivados, 181 exigibles, 1 exento
   ath9k, 985 ticks/s. Límites: solo la
   raíz resuelve y ya existe, así que
   crear el enlace nunca tiene éxito por
   ruta todavía, sin persistencia, arena
   mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m668-simbolico-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad o
   agrandar la ventana/arena para la
   imagen Go completa, una pieza
   verificable por corrida; WiFi chip por
   chip sigue esperando hardware real.
   Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que
   la regresión local pasa completa,
   cuando se pueda leer el artefacto de
   registro de la corrida, y podar la cola
   viva, que sigue por encima del umbral
   de 50 completadas.
6ds. ✅ M-669 enlace duro de la raíz
   estilo Linux (link 86 y linkat 265
   sobre la única raíz declarada sin
   namespace todavía, la raíz es
   directorio y enlazarla duro da -1
   EPERM y el destino que ya existe da
   -17 EEXIST sin archivo que enlazar
   sin fingir, medido con syscall cruda
   en el Linux real sobre directorio
   temporal propio uid 0: archivo a
   nombre nuevo sí se crea 255 exactos
   también y a existente -17 enlace
   simbólico sin seguir se copia y con
   AT_SYMLINK_FOLLOW se sigue aquí sin
   archivos ni enlaces por ruta sin
   éxito declarado, directorio a nombre
   nuevo -1 por punto punto-punto doble
   barra y barra final barra a nombre
   nuevo -18 EXDEV en el real por cruce
   de montaje aquí una sola raíz
   declarado -1, destino existente -17
   mandando sobre el -1 destino ausente
   con barra final o componente después
   -2 vacía/ausente -2 nula/mala -14
   componente mayor de 255 -36 extra
   ignorados, la ruta vieja se resuelve
   antes que la nueva vieja ausente o
   larga manda sobre nueva vacía nula o
   larga, linkat banderas truncadas a
   u32 solo 0 y 0x400 AT_SYMLINK_FOLLOW
   otra -22 EINVAL mandando primero
   incluso con ruta nula o vacía, dirfd
   malo relativo -9 en cualquiera de
   las dos rutas también con componente
   largo ruta vacía -2 y nula -14 antes
   que su dirfd absoluto ignora dirfd
   consola relativa -20 dirfd
   directorio y O_PATH valen dirfd
   truncado a int; DURO.ELF de 13984
   bytes, clusters 8454 a 8467) verifica
   todo eso en anillo 3 corriendo el
   último sin mover estado, códigos de
   fallo 725 a 731 y sale 153 por
   exit_group;
   SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos
   152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_LINK_OK,
   versión 0x000C007F. Suite: 183
   derivados, 182 exigibles, 1 exento
   ath9k, 993 ticks/s. Límites: solo la
   raíz resuelve y es directorio, así
   que crear el enlace nunca tiene
   éxito por ruta todavía, sin
   persistencia, arena mmap acotada
   tras la imagen, el runtime Go
   todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m669-duro-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad
   o agrandar la ventana/arena para la
   imagen Go completa, una pieza
   verificable por corrida; WiFi chip
   por chip sigue esperando hardware
   real. Queda anotado revisar por qué
   la CI de GitHub cierra en fallo en el
   paso de regresión QEMU desde M-570
   pese a que la regresión local pasa
   completa, cuando se pueda leer el
   artefacto de registro de la corrida,
   y podar la cola viva, que sigue por
   encima del umbral de 50 completadas.

6dt. ✅ M-671 nodo especial de la raíz
   estilo Linux (mknod 133 y mknodat 259
   sobre la única raíz declarada sin
   namespace todavía, todo lo que
   resuelve a la raíz ya existe y da
   -17 EEXIST sin nodo nuevo que crear
   sin fingir, medido con syscall cruda
   en el Linux real sobre directorio
   temporal propio uid 0: el modo se
   valida primero y entero truncado a
   u32 tipo válido 0 010000 fifo 020000
   carácter 060000 bloque 0100000
   regular 0140000 socket, tipo 040000
   directorio -1 EPERM mandando incluso
   sobre ruta nula vacía o larga y sobre
   el dirfd y cualquier otro tipo -22
   EINVAL también mandando primero, con
   modo válido existente -17 por barra
   punto punto-punto doble barra y barra
   final también archivo enlace y
   colgante, nombre nuevo real sí se
   crea fifo regular sin tipo socket y
   255 exactos con modo y no-umask aquí
   sin namespace ausente sigue -2
   declarado carácter y bloque a nombre
   nuevo -1 en el contenedor medido sin
   capacidad de dispositivos aquí
   ausente -2 declarado, barra final
   sobre nombre nuevo -2 archivo como
   componente -20 aquí ausente -2
   declarado vacía/ausente -2 nula/mala
   -14 componente mayor de 255 -36 dev
   y extra ignorados, mknodat tras el
   modo ruta vacía -2 y nula -14 antes
   que el dirfd dirfd malo relativo -9
   también con componente largo absoluto
   ignora dirfd consola relativa -20
   dirfd directorio y O_PATH valen
   dirfd truncado a int; NODO.ELF de
   13984 bytes, clusters 8494 a 8507)
   verifica todo eso en anillo 3
   corriendo el último sin mover estado,
   códigos de fallo 732 a 738 y sale 154
   por exit_group;
   DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE
   intactos
   153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90.
   Marcador CHASEOS_RUST_LINUX_MKNOD_OK,
   versión 0x000C0080. Suite: 184
   derivados, 183 exigibles, 1 exento
   ath9k, 1003 ticks/s. Límites: solo la
   raíz resuelve y ya existe, así que
   crear el nodo nunca tiene éxito por
   ruta todavía, sin persistencia, arena
   mmap acotada tras la imagen, el runtime
   Go todavía no corre por clone/hilos y
   arena mayor; sin WiFi real todavía.
   Evidencia
   evidencia/prueba-qemu-m671-nodo-2026-12-26.log.
   Siguiente paso: clone/hilos de verdad
   o agrandar la ventana/arena para la
   imagen Go completa, una pieza
   verificable por corrida; WiFi chip por
   chip sigue esperando hardware real.
   Queda anotado revisar por qué la CI de
   GitHub cierra en fallo en el paso de
   regresión QEMU desde M-570 pese a que
   la regresión local pasa completa,
   cuando se pueda leer el artefacto de
   registro de la corrida, y podar la cola
   viva, que sigue por encima del umbral
   de 50 completadas.

6du. ✅ M-672 creat de la raíz estilo
   Linux (creat 85 sobre la única raíz
   declarada sin namespace todavía, la
   raíz es directorio y todo lo que
   resuelve a ella da -21 EISDIR sin
   archivo nuevo que crear ni truncar
   sin fingir, medido con syscall cruda
   en el Linux real sobre directorio
   temporal propio uid 0: directorio
   -21 por barra punto punto-punto
   doble barra y barra final con
   cualquier modo 0 0644 -1 y enorme el
   modo no se valida solo manda al
   crear tampoco manda sobre ruta
   vacía nula o larga, archivo
   existente real se trunca a 0 y se
   abre de escritura nombre nuevo real
   sí se crea con modo y umask 0640
   queda 0640 0777 con umask 077 queda
   0700 modo 0 queda 0 -1 y enorme
   guardan bits bajos con
   setuid/setgid/sticky enlace se sigue
   y trunca el destino colgante crea el
   destino y 255 exactos sí se crea
   aquí sin namespace ausente sigue -2
   declarado, barra final sobre nombre
   nuevo -21 en el real aquí ausente
   sigue -2 declarado archivo como
   componente -20 aquí ausente sigue -2
   declarado vacía/ausente -2 nula/mala
   -14 componente mayor de 255 -36
   extra ignorados, CREAT.ELF de 13984
   bytes clusters 8534 a 8547 en anillo
   3 saliendo 155 sin mover estado
   códigos de fallo 739 a 743 marcador
   CHASEOS_RUST_LINUX_CREAT_OK,
   NODO/DURO y los demás programas
   intactos 154/153 y siguientes en la
   misma corrida, versión 0x000C0081
   revisión 117) regresión 184/185
   marcadores exento ath9k, medición
   984 ticks/s, evidencia
   evidencia/prueba-qemu-m672-creat-2026-12-26.log.
   Siguiente: clone/hilos de verdad o
   agrandar la ventana/arena para la
   imagen Go completa, una pieza
   verificable por corrida; WiFi chip
   por chip sigue esperando hardware
   real. Queda anotado revisar por qué
   la CI de GitHub cierra en fallo en
   el paso de regresión QEMU desde
   M-570 pese a que la regresión local
   pasa completa, cuando se pueda leer
   el artefacto de registro de la
   corrida, y podar la cola viva, que
   sigue por encima del umbral de 50
   completadas.

6dv. ✅ M-674 stat/lstat de la raíz estilo
   Linux (stat 4 y lstat 6 sobre la única
   raíz declarada sin namespace todavía,
   la raíz no es enlace simbólico y ambas
   la describen igual directorio 040755
   ino 1 nlink 2 tamaño 4096 sin fingir,
   medido con syscall cruda en el Linux
   real sobre directorio temporal propio
   uid 0: directorio 0 por barra punto
   punto-punto doble barra barra final
   barra-punto y barra-punto-punto
   idéntico en stat y lstat, archivo real
   0 con su modo y tamaño enlace stat lo
   sigue y lstat describe el enlace
   0120777 colgante stat -2 y lstat 0 aquí
   sin namespace ni enlaces por ruta
   ausente sigue -2 en ambas declarado,
   archivo con barra final o como
   componente -20 en el real aquí ausente
   sigue -2 declarado, vacía/ausente -2
   nula/mala -14 componente mayor de 255
   -36 255 exactos ausente -2 destino
   nulo o malo -14 solo tras resolver la
   ruta ausente vacía o larga con destino
   malo da su error primero extra
   ignorados, STATR.ELF en anillo 3
   saliendo 156 sin mover estado,
   marcador CHASEOS_RUST_LINUX_STAT_RUTA_OK,
   versión 0x000C0082) regresión QEMU
   completa, capa Linux suma stat/lstat
   pero runtime Go aún pide clone/hilos
   de verdad y arena mayor, sin WiFi real
   todavía.
6dw. ✅ M-675 utime clásico de la raíz estilo
   Linux (utime 132 sobre la única raíz
   declarada sin namespace todavía,
   complemento clásico de
   utimes/futimesat/utimensat M-653 con
   el mismo estado de tiempos, medido
   con syscall cruda en el Linux real
   sobre directorio temporal propio uid
   0: utimbuf dos time_t segundos
   exactos nsec 0 nulo ahora en ambos
   negativo se guarda 0 por barra punto
   punto-punto doble barra barra final
   barra-punto y barra-punto-punto
   archivo real 0 enlace se sigue y
   cambia destino colgante -2 aquí sin
   namespace ni enlaces por ruta ausente
   sigue -2 declarado, archivo con barra
   final o como componente -20 en el
   real aquí ausente sigue -2 declarado,
   vacía/ausente -2 nula/mala -14
   componente mayor de 255 -36 255
   exactos ausente -2 búfer malo -14
   manda antes que la ruta ausente vacía
   nula o larga con búfer malo dan -14
   primero extra ignorados error no
   mueve tiempos, UTIME.ELF en anillo 3
   saliendo 157 y restaurando raíz 0/0,
   marcador CHASEOS_RUST_LINUX_UTIME_OK,
   versión 0x000C0083) regresión QEMU
   completa, capa Linux suma utime pero
   runtime Go aún pide clone/hilos de
   verdad y arena mayor, sin WiFi real
   todavía.
6dx. ✅ M-676 getdents clásico de la raíz
   estilo Linux (getdents 78 sobre el
   descriptor de la única raíz declarada
   sin namespace todavía, complemento
   clásico de getdents64 217 de M-640 con
   la misma posición del descriptor,
   medido con syscall cruda en el Linux
   real sobre directorio vacío: dos
   entradas linux_dirent de 24 bytes 48
   en total nombre en el byte 18 tipo
   directorio 4 en el último byte 23
   inodo 1 d_off 1 tras punto y
   2147483647 tras punto-punto siguiente
   llamada 0 y al final 0 antes de mirar
   el búfer, búfer de 24 a 47 da solo la
   primera y deja la posición en 1, menor
   de 24 o cuenta negativa -22 sin mover,
   fd malo -9 no directorio -20 O_PATH
   -9 búfer nulo o malo -14 sin mover,
   posición compartida con getdents64 y
   lseek rebobina, duplicado comparte
   posición, extra ignorados, DENTS.ELF
   en anillo 3 saliendo 158, marcador
   CHASEOS_RUST_LINUX_GETDENTS_CLASICO_OK,
   versión 0x000C0084) regresión QEMU
   completa, capa Linux suma getdents
   pero runtime Go aún pide clone/hilos
   de verdad y arena mayor, sin WiFi real
   todavía.
6dy. ✅ M-679 personality estilo Linux
   (personality 135 por proceso nace 0
   PER_LINUX consulta 0xffffffff sin
   cambiar fijar devuelve el anterior y
   guarda el nuevo tal cual truncado a
   32 bits medido con syscall cruda en
   el Linux real 1 8 0x40000 0x8000000
   y 0x7fffffff enteros 2^32 vale 0
   extra ignorados PERSONA.ELF en
   anillo 3 saliendo 159 y restaurando
   0 marcador
   CHASEOS_RUST_LINUX_PERSONALITY_OK
   versión 0x000C0085) regresión QEMU
   completa, capa Linux suma
   personality pero el valor todavía
   no cambia otra llamada y runtime Go
   aún pide clone/hilos de verdad y
   arena mayor, sin WiFi real todavía.
