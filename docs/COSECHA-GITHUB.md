# Cosecha GitHub: ¿alguien ya hizo un SO ultraliviano Rust/Go tipo Puppy?

Revisión por API de GitHub, 2026-12-23. Respuesta corta: sistemas
en Rust y en Go existen y son serios, pero **ninguno es un Puppy
listo para usuario normal con agente init en español**; lo
cosechable son piezas y patrones con licencia permisiva.

## Rust

| Proyecto | Estrellas | Licencia | Qué cosechar |
|---|---:|---|---|
| redox-os/redox | 16.847 | MIT | Microkernel, drivers en userland, imagen <512 MB RAM declarada; Wi-Fi/USB aún no listos según su doc |
| vinc/moros | 1.109 | MIT | SO terminal x86, simple, cercano a nuestra etapa |
| theseus-os/Theseus | 3.239 | MIT | Diseño intralingüístico, gestión de estado |
| hermit-os/kernel | 1.529 | Apache-2.0 | Unikernel liviano |
| tock/tock | 6.535 | MIT/Apache (NOASSERTION en API) | Embebido seguro, cápsulas |
| nuta/kerla | 3.474 | MIT/Apache (NOASSERTION) | Compatibilidad binaria Linux en Rust |
| arceos-org/arceos | 794 | Apache-2.0 | OS modular por componentes |
| Adhishtanaka/thir | 24 | MIT | Kernel Linux + userland todo Rust, UEFI |
| RaCzKoViC/RacOS | 16 | Apache-2.0 | no_std UEFI, init y shell propios |
| justapps-it/justOS | 66 | GPL-3.0 | Solo idea: corre Firefox; código GPL no se mezcla |
| rust-osdev/bootloader, uefi-rs | 1.716 / 1.685 | Apache-2.0 | Arranque UEFI en Rust |
| smoltcp-rs/smoltcp | 4.750 | 0BSD | Pila TCP/IP para cuando haya red |
| rcore-os/virtio-drivers | 322 | MIT | Drivers virtio en Rust para QEMU |

## Go

| Proyecto | Estrellas | Licencia | Qué cosechar |
|---|---:|---|---|
| gvisor/gvisor | 20.394 | Apache-2.0 | Kernel de aplicaciones en Go, pila de red |
| usbarmory/tamago | 2.164 | BSD (NOASSERTION en API) | Go en metal desnudo, runtime completo |
| usbarmory/eggshell | 138 | BSD (NOASSERTION) | ABI Linux en Go sobre TamaGo, experimental |
| gopher-os/gopher-os | 2.627 | MIT | Kernel Go de prueba de concepto, parado desde 2020 |

## Puppy y livianos

puppylinux-woof-CE/woof-CE (462 estrellas, GPL-2.0): el constructor
de Puppy; se cosecha la idea (RAM, USB en vivo, persistencia), no
el código GPL en nuestro kernel MIT. Tiny Core y SliTaz confirman
el presupuesto: sistema gráfico útil en decenas/cientos de MB.

## Veredicto

No hay que copiar un SO entero: hay que cosechar smoltcp para red,
virtio-drivers para QEMU, patrones de Redox/MOROS para drivers en
userland, TamaGo como ruta futura para correr Go más cerca del
metal, y Puppy como presupuesto de ligereza. Todo con crédito y
licencia verificada antes de mezclar código.
