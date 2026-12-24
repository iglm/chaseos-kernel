# Cómo probar el kernel ChaseOS en QEMU, paso a paso

Autor: Lucas Mateo Tabares Franco · Estado descrito: etapa 12t
(2026-12-24). QEMU es un computador de mentiras dentro del
computador de verdad: sirve para probar el kernel sin arriesgar
ningún equipo, como ensayar el riego en un lote de prueba antes de
abrir la llave en todo el cafetal.

## Qué se necesita

- Linux con `qemu-system-x86_64` y el paquete `ovmf` (el firmware
  UEFI de mentiras; el script busca
  `/usr/share/OVMF/OVMF_CODE_4M.fd` y se detiene con un mensaje
  claro si no está).
- Rust con el objetivo UEFI: `rustup target add x86_64-unknown-uefi`.
- Python 3, porque la propia prueba genera el disco FAT16 de
  mentiras y los servidores locales deterministas de TCP y DNS.

No se necesita internet para la prueba: el servidor HTTP y el
respondedor DNS viven en la misma máquina y son deterministas, es
decir, siempre responden lo mismo, para que un fallo sea un fallo
del kernel y no de la red. En hardware real, el DNS vendrá del DHCP
de la red verdadera.

## La prueba automática completa (la recomendada)

```sh
sh scripts/probar-qemu.sh
```

Ese único comando hace todo el trabajo, en este orden:

1. Recompila el kernel siempre, porque probar un `BOOTX64.EFI`
   viejo daría un OK falso.
2. Copia el binario a `kernel-rust/esp/EFI/BOOT/BOOTX64.EFI`.
3. Genera un disco FAT16 de 16 MiB con `HOLA.TXT` y `LEEME.TXT`.
4. Levanta un servidor HTTP local en `127.0.0.1:18080` y un
   respondedor DNS local en `127.0.0.1:19001`.
5. Arranca QEMU con OVMF, disco virtio-blk, red virtio-net y audio
   AC'97, sin ventana gráfica, hablando por serial.
6. Inyecta teclas y ratón PS/2 reales por el monitor de QEMU
   (`sendkey a`, `sendkey backspace`, `sendkey shift`,
   `mouse_move`, `mouse_button`), para probar las IRQ de verdad y
   no de mentiras.
7. Teclea comandos reales en la terminal del kernel: `ayuda`,
   `init`, `memoria`, `asignador`, `cpu`, `pci`, `reloj`,
   `drivers`, `disco`, `fat`, `red`, `tareas`, `gdt`,
   `paginacion`, `teclado`, `raton`, `audio`, `syscall`,
   `usuario` dos veces, `temporizador`, `calibrar` dos veces,
   `excepcion`, `eco hola-chaseos-hibrido`, `version` y `fallo`.
8. Exige, una por una, las respuestas reales: cada marcador
   `CHASEOS_RUST_..._OK` y los textos concretos de cada etapa. Si
   falta una sola, la prueba falla y dice cuál no se vio.

La prueba pasa solo si al final se lee:

```text
PRUEBA QEMU OK: nucleo hibrido etapa 12t
```

Ejemplo de lectura: si usted ve `CHASEOS_RUST_USER_CODE_OK`, eso
significa que en esa corrida cada proceso ejecutó su propia página
física de código en la misma dirección virtual, que es justamente
lo que la etapa 12t tenía que demostrar. Cada marcador es como el
sello en una planilla de campo: sin sello, la labor no se da por
hecha.

## Qué mirar si algo falla

- «OVMF no encontrado»: falta el paquete `ovmf`; instálelo y repita.
- «FALLO: terminal no vista»: el kernel no llegó a la terminal en
  unos 30 segundos; revise el registro serial que el propio script
  imprime antes de salir.
- «FALLO: no se vio: …»: el kernel arrancó, pero esa pieza concreta
  no respondió lo esperado; el nombre que sigue es la pista exacta
  de qué etapa revisar.
- «segunda medición tras calibrar» fuera de 900 a 1100 ticks por
  segundo: la calibración del temporizador APIC no quedó aplicada.

## Probar a mano, para curiosos

La prueba automática ya deja el binario en
`kernel-rust/esp/EFI/BOOT/BOOTX64.EFI`. Quien quiera ver la terminal
con sus propios ojos puede arrancar QEMU con ese directorio como
disco FAT y OVMF como firmware, y teclear `ayuda` para ver la lista
de comandos, `usuario` para ver la ronda de procesos de anillo 3 y
`version` para ver la versión declarada por el propio kernel.

Estado integrado M-442 (etapa 12u, 2026-12-24): el comando
`version` declara «etapa 12u + consola GOP», la llamada de
versión devuelve `0x000C0015` y la suite completa
(`sh scripts/probar-qemu.sh`, regresión con
`sh scripts/regresion-qemu.sh`) verifica 58/58 marcadores con
dispositivos virtio, e1000, NVMe, AHCI, xHCI, virtio-rng y
`-smp 2` en la misma corrida. Nota del arnés: tras enumerar el
teclado USB, la prueba lo retira en caliente
(`device_del usbkbd`) porque el `sendkey` de QEMU iría al HID
USB, que el kernel aún no lee, y las teclas de consola deben
llegar al PS/2 real.

## En USB real

Partición FAT32 con `EFI/BOOT/BOOTX64.EFI` y arranque UEFI,
desactivando el arranque seguro si el equipo lo exige. Ojo con el
límite honesto: en hardware real todavía no hay Wi-Fi ni informes
USB HID en este kernel (NVMe/AHCI solo lectura y e1000 ARP/ICMP
probados en QEMU), así que la prueba seria hoy es QEMU y el
producto usable sigue siendo ChaseOS Debian. Probar en un equipo
real sirve para ver pantalla, teclado PS/2 si lo hay y terminal;
no prometa más de lo que el kernel hoy sabe hacer.
