# Cosecha M-442 carril 10: pruebas y kernel Rust, novedades concretas

Revisión del 2026-12-24, sobre la etapa 12t (commit base 93745d2).
Complementa `docs/COSECHA-GITHUB.md`: Redox y MOROS (MIT), Hermit y
ArceOS (Apache-2.0), smoltcp (0BSD) y virtio-drivers (MIT) ya
estaban cosechados y no se repiten. Aquí va solo lo nuevo y útil
para lo que ChaseOS tiene entre manos: regresión QEMU que no se
quede atrás, contención de fallos de usuario, ACPI para SMP y
PCIe, FAT con escritura sobre el virtio-blk que ya funciona, y
qué hacer con la oleada de kernels Rust enormes escritos con
agentes de IA. Ningún código se copió en este carril; la puerta
de licencia de la casa manda antes de mezclar cualquier pieza:
verificar el archivo LICENSE en el commit exacto que se adopte,
conservar avisos de copyright y decidir antes si se abandona la
política actual de cero crates, porque casi todo lo de abajo
llega como crate.

## Para pruebas: lo cosechable ya

| Proyecto | Licencia | Qué cosechar, concreto |
|---|---|---|
| phil-opp/blog_os, capítulo Testing: https://os.phil-opp.com/testing/ | Código MIT/Apache-2.0 (el texto del blog es CC BY-NC: se cosecha el código y la idea, no el texto) | Salida de QEMU por el dispositivo `isa-debug-exit`: el kernel escribe en un puerto de E/S y QEMU termina con código de salida, en vez de que el anfitrión mate QEMU y adivine por grep. Para ChaseOS sería un marcador final con código 0/1 real. Su marco de pruebas `custom_test_frameworks` exige nightly: no adoptar eso sin decisión expresa. |
| kest-os/kest: https://github.com/kest-os/kest | MIT/Apache-2.0 | Kernel x86-64 UEFI/QEMU cercano a nuestra etapa, con `cargo xtask test` como única puerta. Su PR de contención de fallos (https://github.com/kest-os/kest/pull/31) trae el patrón que nos falta: escenarios QEMU contados (153 pruebas de anfitrión, 44 escenarios) y una corrida `stress` con semilla que atrapó 24 regresiones deliberadas. Cosecha: semilla de estrés reproducible y conteo de escenarios en el resumen de regresión. También confirma el rumbo: #DE, #UD y halt privilegiado terminan solo el programa, como ya hacen nuestros #PF y #UD de usuario. |
| ktest (crate): https://docs.rs/crate/ktest/0.1.6 | **No verificada en esta revisión** | Marco de pruebas de kernel x86_64 que exporta JSON por el dispositivo `-debugcon` de QEMU. La idea (resultados estructurados en vez de texto libre) es buena para cuando los marcadores pasen de 44 a cientos, pero sin licencia verificada no se toca. |
| rcore-os/tgoskits: https://github.com/rcore-os/tgoskits | Apache-2.0 en conjunto, con archivos de licencia propios por subárbol | Unifica ArceOS, StarryOS y Axvisor tras un solo `cargo xtask` de compilar/correr/probar. Cosecha de método, no de código: una sola puerta de entrada para construir, arrancar y probar, que es lo que `scripts/regresion-qemu.sh` empieza a ser aquí. Ojo con su advertencia: en componentes de subárbol manda el LICENSE del componente. |

## Piezas para las próximas etapas

| Proyecto | Licencia | Qué cosechar, concreto |
|---|---|---|
| rust-osdev/acpi: https://github.com/rust-osdev/acpi (documentación: https://docs.rs/acpi/5.1.0/acpi/) | MIT/Apache-2.0 | Parseo de tablas ACPI estáticas sin asignador: MADT para enumerar APIC y procesadores (la puerta a SMP), MCFG para el espacio de configuración PCIe ECAM, FADT para apagado. Es exactamente lo que sigue tras el APIC local de un solo núcleo. Alternativa cero-crates: escribir el parseo MADT/MCFG propio, que es acotado; la crate ahorra semanas cuando llegue AML. |
| rust-osdev/x86_64 y uart_16550 | MIT/Apache-2.0 | Tipos seguros para registros, tablas de páginas y UART 16550. Su prueba en hardware real de uart_16550 trae una idea fina: descubrir la consola serial por la tabla SPCR de ACPI en máquinas sin puertos COM clásicos. Para ChaseOS hoy sería cambiar código propio que ya funciona: cosechar solo si se abandona cero-crates. |
| embedded-sdmmc: https://docs.rs/crate/embedded-sdmmc/latest | MIT/Apache-2.0 | FAT16/FAT32 con lectura **y escritura**, `no_std` y sin `alloc`, sobre un rasgo `BlockDevice` de bloques de 512 bytes. Nuestro FAT16 propio es solo lectura; envolver el virtio-blk existente en ese rasgo daría escritura, directorios y nombres largos sin escribir un sistema de archivos entero. Es la candidata más directa de esta cosecha. |
| lamfat: https://crates.io/crates/lamfat | MIT | Fork mantenido de rust-fatfs para contextos embebidos y de cargador UEFI, FAT12/16/32 con nombres largos. Muy joven (publicado 2026-12-24): su patrón `PROVENANCE.md` con el commit exacto del que deriva es cosechable como método, el código espera a que madure. |
| Limine y su protocolo: https://docs.rs/limine-protocol/0.3.1/limine_protocol/ | Cargador BSD-2-Clause, protocolo 0BSD | Protocolo de arranque moderno (mapa de memoria, framebuffer, SMP) usado por kest y muffin. ChaseOS arranca hoy como aplicación UEFI propia y funciona; Limine sería un cambio de arquitectura, no una pieza. Queda anotado como ruta si el arranque propio se vuelve el cuello de botella en hardware real. |
| rust-osdev/uefi-rs: https://github.com/rust-osdev/uefi-rs | MIT/Apache-2.0 | Envolturas seguras de UEFI y su `uefi-test-runner`. Igual que x86_64: solo si se abandona cero-crates. Su patrón xtask de pruebas sí es cosechable sin la crate. |
| Embassy (embassy-rs) | MIT/Apache-2.0 | Ejecutor async sin asignación para controladores, con red sobre smoltcp. Patrón para cuando los controladores de ChaseOS necesiten concurrencia cooperativa sin hilos del kernel; no es un kernel x86-64, es método. |
| muffin-os/muffin: https://github.com/muffin-os/muffin | MIT/Apache-2.0 | Kernel x86-64 con meta POSIX.1-2024 y construcción modular. Referencia de estructura y de cómo documentar alcance honesto; nada que copiar hoy. |

## Idea sí, código no: copyleft débil

Asterinas (https://asterinas.github.io/book/) y Hubris de Oxide
son MPL-2.0: copyleft débil por archivo, **no** licencia
permisiva. En un kernel MIT como el nuestro, copiar un archivo
MPL obliga a mantener ese archivo bajo MPL y a publicar sus
modificaciones; no es incompatible, pero es una decisión de
licencia que no se toma de pasada. Lo cosechable sin tocar
código es la idea de Asterinas de confinar todo el `unsafe` en
un marco privilegiado pequeño y escribir los servicios en Rust
seguro, y la de Hubris de IPC síncrono apoyado en el sistema de
préstamos. Ambas encajan con la dirección de ChaseOS y ninguna
exige copiar una línea.

## Alerta de cosecha: kernels enormes escritos con agentes

En diciembre de 2026 aparecieron kernels Rust gigantes con
licencia MIT y afirmaciones extraordinarias: AstryxOS
(https://github.com/me1iissa/AstryxOS, declara Firefox real sobre
X11 dentro del kernel, escrito en su mayoría por agentes),
ferrite (https://github.com/lxe/ferrite, declara escritorio
Wayland, Chromium y CUDA sobre una RTX 5090) y hk
(https://github.com/jgarzik/hk, kernel compatible con Linux en
Rust estable). La licencia permitiría cosechar, pero el riesgo
no es legal: es de procedencia y de verdad. Código generado en
masa sin revisión humana profunda puede traer fallos sutiles,
licencias de terceros sin declarar y afirmaciones que no se
sostienen al compilar. Veredicto de este carril: no copiar código
de ninguno sin auditoría independiente pieza por pieza y
compilación propia verificada; como mucho, mirar la estructura
de sus suites de prueba como idea. Esto vale también para
cualquier cosecha futura que presuma tamaño: en kernel, lo
verificado en QEMU por nosotros manda sobre lo declarado en un
README ajeno.

## Veredicto priorizado

1. **Ya, en este carril**: regresión derivada del fuente con
   marcadores negativos exigidos ausentes, sincronización por
   prompt en vez de pausas fijas, puertos locales libres por
   corrida y puerta de CI con artefacto de registro. Es la
   cosecha de método de blog_os y kest aplicada sin crates.
2. **Próxima etapa candidata**: `isa-debug-exit` para que el
   kernel cierre QEMU con código de salida real, y estrés con
   semilla estilo kest sobre la suite de regresión.
3. **Cuando toque la etapa**: embedded-sdmmc para FAT con
   escritura sobre virtio-blk, y parseo ACPI (propio o crate
   rust-osdev) para MADT/SMP y MCFG/PCIe, decidiendo antes la
   política de cero crates.
4. **Solo idea**: confinamiento de `unsafe` de Asterinas, IPC
   de Hubris, ejecutor async de Embassy, protocolo Limine.
5. **No tocar sin auditoría**: kernels masivos de agentes
   (AstryxOS, ferrite, hk) y cualquier pieza sin licencia
   verificada en su archivo LICENSE, como ktest hoy.
