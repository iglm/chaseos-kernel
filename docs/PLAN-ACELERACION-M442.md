# Plan de aceleración M-442: carriles y criterios de aceptación

Autor: Lucas Mateo Tabares Franco · Escrito el 2026-12-24 desde el
carril 16 (documentación y filosofía), sobre el estado real de la
etapa 12t verificada en QEMU.

Advertencia de honestidad, antes que todo: este documento nació
como plan, no como parte de avances. Estado al cierre de la
integración (2026-12-24): los 16 carriles se integraron en la
etapa 12u con la suite completa verde en QEMU, 58/58 marcadores
`CHASEOS_RUST_*_OK` sin negativos y versión de llamada al sistema
única `0x000C0015` (registro
`evidencia/prueba-qemu-etapa12u-m442-integracion-2026-12-24.log`).
Sigue sin Wi-Fi en el kernel propio y ChaseOS Debian sigue siendo
el producto usable; el siguiente plan está en `docs/ROADMAP.md`
punto 6b.

## Por qué acelerar con carriles

Hasta la etapa 12t el kernel creció de a una pieza por misión, en
fila india, como una sola cuadrilla abriendo trocha. Eso dio orden
y evidencia, pero es lento cuando las piezas ya no dependen todas
de la misma. La aceleración M-442 reparte el trabajo en carriles
paralelos, cada uno en su propio clon y su propia rama, sin empujar
directo a `main`, para que varias cuadrillas trabajen a la vez sin
pisarse el lote. Ejemplo de finca: una cuadrilla desyerba, otra
fertiliza y otra revisa el riego; al final del día el mayordomo
revisa cada labor por separado antes de darla por buena.

## Reglas comunes a todos los carriles

1. Cada carril trabaja en su clon propio y su rama propia; nadie
   empuja a `main` sin revisión. Quien produce no se aprueba a sí
   mismo: otro carril o el agente principal verifica.
2. Toda pieza nueva trae su prueba automática en
   `scripts/probar-qemu.sh` con marcador propio
   `CHASEOS_RUST_..._OK`, y el marcador solo se declara si la
   respuesta real vuelve verificada, nunca por fe.
3. Cero crates en el kernel y licencia MIT: lo que se coseche de
   fuera pasa primero por la puerta de licencias de
   `docs/FILOSOFIA.md`.
4. Sin inventar avances: si algo no se pudo probar, se declara el
   límite en el README y en la hoja de ruta el mismo día.
5. Presupuesto de ligereza intacto: kernel en decenas de KB y RAM
   propia en pocos MB; una pieza que infle el binario sin necesidad
   se devuelve, como se devuelve un bulto que no cabe en la mula.

## Carriles propuestos y su criterio de aceptación

Los carriles siguientes son la propuesta de reparto de este plan.
El carril 16 es el de esta documentación; los demás se nombran por
su labor para que Lucas o el agente principal asignen responsables
sin que este documento finja asignaciones ya hechas.

### Carril de procesos: del juguete a programas de verdad

Siguiente paso natural tras la etapa 12t: cargar un programa desde
el disco FAT en vez de traerlo escrito dentro del kernel, y luego
crear procesos hijos. Criterio de aceptación: un programa leído del
disco corre en anillo 3 con su mapa propio, sale con su código y el
kernel lo registra en la tabla; marcador nuevo en QEMU y evidencia
guardada. Sin cargador verificado, no se anuncia «programas de
verdad».

### Carril de memoria: espacios virtuales propios

Hoy el resto de la memoria sigue en identidad y sin ASLR. Criterio
de aceptación: cada proceso ve su código y sus datos en direcciones
virtuales propias, un puntero ajeno sigue devolviendo `-14` y las
rondas ABABAB, CDCDCD y CDECDECDE siguen pasando intactas en la
misma corrida.

### Carril de disco: escritura FAT y luego hardware real

Hoy FAT12/16 es de solo lectura sobre virtio-blk. Criterio de
aceptación de la escritura: crear y releer un archivo en la imagen
de prueba, verificar su contenido byte a byte tras reiniciar QEMU y
declarar qué pasa si se corta la luz a mitad de escritura, sin
prometer diario si no lo hay. NVMe/AHCI entran después, chip por
chip, con su propio marcador cada uno.

### Carril de red: de cliente mínimo a red útil

Hoy hay ARP, ping, DHCP, TCP de una conexión y DNS A mínimo, sin
TLS ni retransmisión. Criterio de aceptación por pieza:
retransmisión TCP probada contra el servidor local determinista
perdiendo un paquete a propósito; caché DNS y AAAA/CNAME con
respuestas verificadas; TLS solo cuando haya criptografía revisada
y licencia limpia, nunca casera sin revisión.

### Carril de entrada y pantalla: USB HID y gráfico liviano

Hoy teclado y ratón son PS/2 por IRQ. Criterio de aceptación: USB
HID enumerando teclado en QEMU con teclas inyectadas contadas por
IRQ, como se probó el PS/2, y gráfico liviano solo si el reposo
sigue en cientos de MB como máximo, según la ley de ligereza.

### Carril de audio: IRQ y chips siguientes

Hoy AC'97 por sondeo acotado, sin IRQ. Criterio de aceptación: fin
de buffer atendido por interrupción contada, captura y salida
verificadas como en la etapa 11b, y HDA solo con su marcador propio
y su límite declarado.

### Carril Chase Go encima: el administrador entra a la casa

La meta de fondo: primero un init reducido en Go compilado para
nuestro espacio de usuario, luego el agente completo con API o
modelo local. Criterio de aceptación: Chase arranca como proceso de
anillo 3 sobre este kernel, pide servicios solo por la ventanilla
`int 0x80`, responde un comando real en terminal y sobrevive a que
un proceso hijo muera por excepción. Hasta que eso pase en QEMU, se
sigue diciendo con todas las letras que el binario Go de Chase aún
no corre encima.

### Carril 16, documentación y filosofía (este carril)

Labor: que cualquier persona entienda qué hay, qué falta y cómo
probarlo, en español sencillo con ejemplos, sin inventar avances.
Criterio de aceptación: README y `docs/` al día con la etapa
vigente, mapa de etapas completo, arquitectura explicada, guía de
QEMU reproducible por un tercero y límites honestos declarados;
commit local en su rama, sin empujar a `main`, con hash reportado.

## Orden sugerido, sin prometer fechas

Primero lo que desbloquea lo demás: cargador de programas y Chase
Go reducido, porque sin programas de verdad el kernel es una casa
bien construida todavía sin familia adentro. En paralelo, disco con
escritura y red con retransmisión, porque Chase necesita guardar y
conversar. USB HID, gráfico y audio por IRQ avanzan cuando su
carril tenga manos, sin frenar a los demás. Wi-Fi sigue chip por
chip y sin promesa falsa: es el controlador más duro y el que más
firmware privativo exige; mientras tanto ChaseOS Debian cubre el
hardware real completo.

## Cómo se cierra cada carril

Un carril se cierra con evidencia, no con entusiasmo: prueba
automática verde en QEMU, registro en `evidencia/`, README y hoja
de ruta actualizados el mismo día, límites nuevos declarados y
verificación de otra persona o agente distinto del que produjo. Si
la prueba no pasa, el carril reporta el freno exacto y la siguiente
ruta legítima, y nadie anuncia como listo lo que no está listo.
