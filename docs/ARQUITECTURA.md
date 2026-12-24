# Arquitectura de ChaseOS, explicada en español sencillo

Autor: Lucas Mateo Tabares Franco · Estado descrito: etapa 12t
(2026-12-24), verificada en QEMU. Este documento explica cómo está
armado hoy el kernel propio; no promete piezas que todavía no
existen. Lo que falta está declarado al final, sin maquillaje.

## La idea en una frase

ChaseOS es como una finca bien organizada: el kernel en Rust es el
mayordomo que conoce el terreno y las herramientas (el hardware), y
Chase en Go es el administrador que decide qué se hace cada día,
habla con la gente y usa la nube o un modelo local cuando hace
falta pensar en grande. El mayordomo no hace las cuentas del banco
y el administrador no se pone a reparar el tractor: cada uno en lo
suyo, y por eso el sistema puede ser liviano.

## Las capas, de abajo hacia arriba

| Capa | Lenguaje | Qué hace hoy | Ejemplo de finca |
|---|---|---|---|
| Firmware UEFI | — (del equipo) | Enciende la máquina y entrega el control al kernel con `ExitBootServices` | El portón de la finca: se abre una vez y de ahí en adelante manda la casa |
| Kernel | Rust `no_std`, cero crates | Pantalla, teclado, ratón, reloj, memoria, disco, red, audio básico, procesos y llamadas al sistema | El mayordomo: conoce cada lote, cada llave y cada herramienta |
| Programas de usuario | Hoy asm mínimo de prueba; mañana Rust y Go | Corren en anillo 3, separados del kernel, y piden servicios por `int 0x80` | Los trabajadores: cada uno con su tarea y su herramienta, sin entrar a la oficina del mayordomo |
| Chase (init y agente) | Go | Todavía no corre encima del kernel propio; vive hoy en ChaseOS Debian y en el escritorio | El administrador: organiza, conversa, decide y delega lo pesado |
| Nube o modelo local | API o LM según el equipo | Lo pesado: razonar, buscar, generar | El agrónomo consultor que se llama cuando el problema es grande |

## Cómo arranca, paso a paso

1. El firmware UEFI carga `EFI/BOOT/BOOTX64.EFI`, que es el kernel
   compilado como binario EFI (70.656 bytes medidos en el clon de
   la etapa 12t; la evidencia vieja de `evidencia/BOOTX64.EFI` es de
   una etapa anterior y no debe usarse como medida actual).
2. El kernel lee el mapa de memoria y la pantalla GOP que le deja
   UEFI, y llama `ExitBootServices`: desde ese instante ya no hay
   Linux, ni Windows, ni firmware ayudando; todo es código propio.
3. Instala su GDT (quién es kernel y quién es usuario), su IDT
   (qué hacer cuando el hardware interrumpe o algo falla), su
   paginación (el mapa de memoria) y su temporizador APIC (el
   reloj que marca el ritmo, calibrado a unos 1000 ticks por
   segundo).
4. Abre la terminal propia en pantalla y por serial COM1, y espera
   comandos: `ayuda`, `memoria`, `disco`, `fat`, `red`, `audio`,
   `syscall`, `usuario`, entre otros.

Ejemplo sencillo: es como llegar a una casa nueva, recibir las
llaves del constructor y, desde ese momento, poner uno mismo las
cerraduras, el reloj de la pared y las reglas de quién entra a cada
cuarto. Nadie más manda adentro.

## Memoria: cada proceso con su propio mapa (etapas 12s y 12t)

La paginación es el plano de la finca: dice qué pedazo de memoria
puede tocar cada quien. Desde la etapa 12s cada proceso de la ronda
tiene su propio juego de tablas (PML4/PDPT/PD/PT) y su propio CR3,
que es como el número del plano que la CPU está usando en ese
momento. En el mapa de un proceso, solo su página de datos y su
página de código quedan marcadas como de usuario; las páginas de
los demás quedan como de supervisor, es decir, prohibidas.

Desde la etapa 12t, además, cada proceso tiene su página física de
código distinta, aunque todos la ven en la misma dirección virtual.
Es como si tres trabajadores tuvieran cada uno su propio cuaderno
de instrucciones, todos guardados en el mismo cajón numerado de su
propio escritorio: la dirección «cajón 1» es la misma, pero el
cuaderno que aparece es el de cada quien, y nadie puede leer el
cuaderno del vecino.

Lo que todavía no hay, declarado: no hay ASLR (las direcciones no se
mezclan al azar en cada arranque), no hay espacios virtuales
distintos para el resto de la memoria (sigue en identidad) y no hay
cargador de programas desde disco; los programas de prueba vienen
escritos dentro del propio kernel.

## Procesos y planificador: la ronda de turnos

Hoy el kernel sabe correr hasta tres procesos de usuario en ronda,
como tres jornaleros turnándose una sola herramienta:

- Cada proceso nace con un pid (su número de cédula dentro del
  sistema) que nunca se reusa en la sesión, y queda registrado en
  una tabla con su estado, su código de salida y cuántas llamadas
  ha hecho (etapa 12h).
- Puede ceder la herramienta voluntariamente con la llamada 9
  (etapa 12k), o el reloj se la quita cuando se le acaba el turno:
  eso es la preempción por tick APIC (etapa 12m), con turnos
  (quantum) de 10 ticks.
- El turno se alarga según la prioridad: prioridad 2 significa
  turno doble (etapa 12o), cada proceso puede ajustar su propia
  prioridad entre 1 y 4 con la llamada 10 (etapa 12p), y quien
  lleva mucho esperando recibe un impulso de prioridad para no
  morir de hambre esperando: el envejecimiento contra inanición
  (etapa 12q).
- Cada proceso puede preguntar cuántos ticks de CPU ha consumido
  él mismo con la llamada 11 (etapa 12r), como quien revisa su
  propio jornal acumulado.

Si un programa se porta mal —toca memoria prohibida, ejecuta una
instrucción inválida—, el kernel lo termina solo a él, con código
128 más la señal, como en Unix, y sigue vivo atendiendo la terminal
(etapas 12e y 12g). Ejemplo: si un trabajador rompe su herramienta,
se le manda a la casa a él; la finca no se cierra.

Lo que todavía no hay, declarado: máximo tres huecos en la ronda,
sin colas por nivel de prioridad, sin crear procesos hijos desde un
programa (no hay `fork`/`exec` todavía) y sin que Chase en Go corra
encima. El binario Go de Chase aún no corre sobre este kernel.

## Llamadas al sistema: la ventanilla de atención

Un programa de usuario no toca el hardware directamente: toca la
ventanilla `int 0x80` y pide el servicio por número. Es como la
ventanilla de una alcaldía: uno no entra a la oficina del alcalde,
uno presenta su solicitud en la ventanilla y espera la respuesta.

| Número | Servicio | Desde |
|---|---|---|
| 1 | Escribir texto acotado (con punteros validados) | 12a, validación 12c |
| 2 | Leer los ticks del reloj APIC | 12a |
| 3 | Versión del kernel (`0x000C0014` en la etapa 12t) | 12a |
| 4 | Salir con código | 12b |
| 5 | Dormir una cantidad de ticks (máximo 10000) | 12f |
| 6 | Mi pid | 12h |
| 7 | Estado de un proceso | 12i |
| 8 | Esperar a un proceso con plazo | 12j |
| 9 | Ceder la CPU | 12k |
| 10 | Consultar o ajustar mi prioridad (1 a 4) | 12p |
| 11 | Mis ticks de CPU | 12r |

Un número desconocido devuelve `-38` y un argumento inválido
devuelve `-22`: la ventanilla nunca finge que hizo el trámite.

## Hardware que ya habla el kernel, y el que no

Ya verificado en QEMU: pantalla GOP con fuente propia, serial COM1,
teclado PS/2 por IRQ1, ratón PS/2 por IRQ12, temporizador APIC,
disco virtio-blk con FAT12/16 de solo lectura, red virtio-net con
ARP, ping ICMP, DHCP, cliente TCP mínimo y cliente DNS mínimo, y
audio AC'97 con salida y micrófono por DMA.

Desde la integración M-442 etapa 12u (2026-12-24, 58/58
marcadores en QEMU) ya viven en el kernel: enumeración USB xHCI,
SMP con AP aparcados, IRQ de audio AC'97, caché DNS TTL/AAAA,
escritura FAT acotada con diario, e1000/e1000e ARP/ICMP, NVMe y
SATA/AHCI de solo lectura, entropía virtio-rng/RDRAND/RDSEED con
llamada 12, ASLR por proceso en la ronda de seis, cargador CHX1
desde FAT, cursor GOP y consola GOP con historial. Todavía no,
declarado sin humo: Wi-Fi (llega chip por chip), escritura
NVMe/AHCI, FAT general, TLS, informes USB HID/bulk, HDA/USB
audio, IRQ de disco/red (hoy sondeo acotado), planificación en
los AP e impresora fuera de lo básico por decisión de Lucas.
Mientras tanto, ChaseOS Debian sigue siendo el producto usable en
hardware real completo; este kernel crece por etapas verificadas
hasta reemplazarlo con evidencia, no con ilusión.

## Por qué Rust en el kernel y Go en Chase

Rust porque el kernel toca memoria y hardware directamente y Rust
atrapa en compilación muchos errores que en C serían huecos de
seguridad, sin necesitar un recolector de basura debajo. Go porque
Chase ya es Go, sus goroutines organizan muchas tareas a la vez
como un buen administrador con muchos encargos, y puede trabajar
incluso con modelos sin capacidades agénticas porque la gestión la
hacen sus goroutines y sus scripts. Go no va en el kernel porque su
runtime espera un sistema operativo debajo; ese sistema es,
precisamente, este kernel.
