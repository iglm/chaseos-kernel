# Diseño: kernel solo básico, pesado Chase

Orden de Lucas (2026-12-23): crear un sistema operativo puramente
en Go o Rust, inspirado en Linux pero superándolo, ultraliviano
como Puppy, sin depender de Linux ni de Windows. Corrección del
mismo día: **kernel solo básico; lo pesado lo hace Chase con API,
modelo local y auxiliares**.

## La frontera

- **Kernel Rust `no_std`, cero crates.** Solo lo que nadie más
  puede hacer: arranque, memoria, interrupciones, drivers
  básicos (serial, pantalla, teclado, PCI, reloj; luego
  virtio-net/blk, USB HID, FAT), procesos y llamadas al sistema
  mínimas. Presupuesto: binario en decenas de KB, RAM propia en
  pocos MB.
- **Chase Go como init (PID 1) y agente.** Servicios, goroutines,
  herramientas, memoria editable, elección API en la nube o
  modelo local según el equipo (fuente Hugging Face u otra que la
  persona indique, o automático), auxiliares locales en Go/WASM.
  Chase trabaja con modelos sin capacidades agénticas porque la
  gestión la hacen sus goroutines y scripts.
- **Contrato kernel↔Chase:** llamadas al sistema estilo Linux pero
  mínimas y en español en la documentación: abrir, leer, escribir,
  asignar memoria, crear tarea, esperar, red, reloj, apagar.
  Nada de compatibilidad binaria Linux al principio; primero
  nuestro propio espacio de usuario, luego se evalúa compatibilidad.

## Por qué híbrido y no puro Go ni puro Rust

- Go puro en metal desnudo existe (TamaGo, eggshell, gopher-os,
  Biscuit) pero es experimental y sin drivers Wi-Fi/impresora.
- Rust puro para todo obligaría a reescribir Chase y perder Go.
- Híbrido: Rust donde manda el hardware, Go donde manda el agente.
  Es lo que hacen, en espíritu, Redox (Rust) con su userland y
  gVisor (Go) como kernel de aplicaciones.

## Superar a Linux, en qué sentido concreto

No en drivers (Linux lleva décadas y millones de líneas; prometer
superarlo ahí hoy sería humo). Sí en: tamaño (KB contra MB),
arranque, superficie de ataque, agente como init de primera clase,
español latinoamericano por defecto, modelo sugerido según equipo,
y cero gasto obligatorio. Puppy es la inspiración de ligereza:
todo en RAM, USB en vivo, persistencia simple, instalar si se quiere.

## Estado al 2026-12-24 (etapa 12t)

El diseño ya no es solo papel: el kernel Rust arranca por UEFI sin
Linux ni Windows debajo, habla con pantalla, teclado y ratón PS/2
por IRQ, disco virtio-blk con FAT de solo lectura, red virtio-net
con ARP, ping, DHCP, TCP y DNS mínimos, audio AC'97 por DMA, y corre
hasta tres procesos de anillo 3 en ronda con preempción, prioridades
con envejecimiento y mapa y código físico propios por proceso, todo
probado en QEMU con marcadores en `evidencia/`. Lo que todavía no
existe, declarado: el binario Go de Chase corriendo encima, cargador
de programas desde disco, escritura FAT, Wi-Fi, USB HID y gráfico
liviano. El mapa completo está en el README, la arquitectura en
`docs/ARQUITECTURA.md` y el plan por carriles en
`docs/PLAN-ACELERACION-M442.md`.
