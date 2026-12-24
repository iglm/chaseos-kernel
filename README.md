# ChaseOS Kernel — núcleo híbrido Rust + Go

Autor: Lucas Mateo Tabares Franco · Licencia MIT

Sistema operativo propio, sin depender de Linux ni de Windows,
inspirado en Linux y en Puppy Linux por lo liviano, pero con una
idea distinta: **el kernel solo hace lo básico y pesado no es el
kernel, es Chase**. El núcleo en Rust habla con el hardware; Chase
en Go es el init y el agente, y usa API en la nube o modelo local
con auxiliares según el equipo.

## Estado real, verificado en QEMU (2026-12-23)

- Kernel Rust `no_std`, **cero crates**, binario EFI de **15.360
  bytes** (SHA-256 en `evidencia/`).
- Arranca por UEFI, llama `ExitBootServices` y desde ahí todo es
  propio: pantalla GOP con fuente propia, serial COM1, teclado
  PS/2, asignador de memoria, **GDT propia** instalada con
  `lgdt` (código `0x08`, datos `0x10`, etapa 5, M-389), IDT
  propia probada con `int3` sobre esa GDT y **temporizador
  local APIC periódico por interrupción** (vector 32, `sti`,
  etapa 6, M-390: en QEMU los ticks subieron 9665 → 9668
  durante el comando `temporizador`, ~1 kHz sin calibrar),
  reloj RTC, escaneo PCI, CPUID, tareas cooperativas y terminal
  `chase>` con Chase como init.
- Prueba automática: `sh scripts/probar-qemu.sh` teclea comandos
  reales por serial y exige respuestas reales. Registro en
  `evidencia/prueba-qemu-etapa6-2026-12-23.log`.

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

En USB real: partición FAT32 con `EFI/BOOT/BOOTX64.EFI` y arranque
UEFI (desactivar arranque seguro si el equipo lo exige).

## Límites honestos

Sin paginación propia (la de UEFI sigue activa tras la GDT
propia), sin disco/red/Wi-Fi, sin sistema de
archivos, sin procesos de usuario todavía: el binario Go de Chase
aún no corre encima. ChaseOS Debian sigue siendo el producto
usable hoy; este kernel crece por etapas verificadas hasta
reemplazarlo con evidencia, no con ilusión.

Documentos: `docs/DISENO-HIBRIDO.md`, `docs/COSECHA-GITHUB.md`,
`docs/ANDROID-KOTLIN.md`, `docs/ROADMAP.md`.
