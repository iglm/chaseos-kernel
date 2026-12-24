# Disco físico NVMe y SATA/AHCI de solo lectura (M-442, carril 8)

Prototipo implementado y probado en QEMU en la rama `m442-disco`, sin tocar
`main`. Comandos nuevos en la terminal Chase: `nvme` y `ahci` (alias `sata`).
Ambos identifican el dispositivo, leen el bloque/sector 0 por DMA real y solo
emiten marcador (`CHASEOS_RUST_NVME_OK` / `CHASEOS_RUST_AHCI_OK`) si la marca
de la imagen de prueba aparece en lo leído. No existe camino de escritura:
ningún opcode de escritura NVMe ni comando ATA de escritura se construye.

## Fuentes y licencias

Escrito desde la especificación pública, sin copiar código de ningún driver
y sin enlazar nada GPL; el kernel sigue con cero crates y licencia MIT.

- NVM Express Base Specification (registros del controlador, colas admin y
  de E/S, Identify, Read): https://nvmexpress.org/developers/nvme-specification/
  y resumen público de registros en https://wiki.osdev.org/index.php?title=NVMe&oldid=30591
- Serial ATA AHCI Revision 1.3.1 (ABAR, registros globales y de puerto,
  estructuras en memoria, FIS, PRDT):
  https://archive.org/stream/SCSISpecificationDocumentsATAATAPI/Serial%20ATA/Serial%20ATA%20Advanced%20Host%20Controller%20Interface%20%28AHCI%29%20Revision%201.3.1_djvu.txt
- ATA/ACS para IDENTIFY DEVICE (0xEC) y READ DMA EXT (0x25) con LBA de 48 bits.
- QEMU 8.2.2 local: `qemu-system-x86_64 -device help` lista `nvme`,
  `nvme-ns`, `nvme-subsys` e `ich9-ahci` (alias `ahci`) e `ide-hd`. La
  documentación de emulación NVMe de QEMU indica el par mínimo
  `-drive file=...,if=none,id=nvm -device nvme,serial=...,drive=nvm` y que
  el controlador emulado implementa NVMe 1.4:
  https://gitlab.telecom-paris.fr/guillaume.duc/qemu/-/commit/a3d9f3a9629bfb22864e83e73f047cd62e9ba283

## Qué se reutilizó de virtio-blk

El patrón de la casa, tal como ya funcionaba en `disco`/`fat`:

1. Escaneo PCI por puertos 0xCF8/0xCFC, pero buscando por **código de clase**
   (NVMe `010802`, AHCI `010601`), no por vendedor: en hardware real el
   vendedor cambia y la clase es el contrato. Se sondean **todos** los
   controladores de la clase (hasta 8) y, en AHCI, todos los puertos con
   disco; en QEMU el disco de arranque ESP vive en el AHCI del chipset
   (0:31.2) y quedarse con el primer disco escondería el resto.
2. Encendido de memoria + bus mastering en el comando PCI (bits 1 y 2;
   virtio-blk legacy usaba E/S + bus mastering).
3. Buffers DMA de la arena con marca y rebobinado; el controlador se apaga
   (NVMe `CC.EN=0`, AHCI `PxCMD.ST=0`) **antes** de rebobinar, para que
   ningún puntero DMA sobreviva a la memoria que lo respalda.
4. Sondeo con tope de 50 millones de vueltas y `pause`, sin IRQ todavía,
   igual que virtio-blk: si el disco no responde, se declara y no se inventa.
5. Marcador solo con contenido verificado: la marca se busca en todo el
   bloque leído y se declara el desplazamiento real donde apareció.

## NVMe: diseño mínimo implementado

Registros en BAR0 (64 bits): `CAP` 0x00, `VS` 0x08, `CC` 0x14, `CSTS` 0x1C,
`AQA` 0x24, `ASQ` 0x28, `ACQ` 0x30; timbres desde 0x1000 con paso
`4 << CAP.DSTRD` (SQ0, CQ0, SQ1, CQ1 en ese orden).

Secuencia: leer CAP/VS → si `CC.EN=1` (el firmware lo dejó encendido) apagar
y esperar `CSTS.RDY=0` → programar AQA/ASQ/ACQ con colas admin de 8 entradas
→ `CC` con `EN=1`, `MPS=CAP.MPSMIN`, `IOSQES=6` (64 B), `IOCQES=4` (16 B) →
esperar `RDY=1` vigilando `CFS` → Identify Controller (opcode admin 0x06,
CNS=1; modelo en bytes 24..64, serie 4..24, NN en 516) → Identify Namespace 1
(CNS=0; NSZE en 0, FLBAS en 26, formato LBA desde 128 con LBADS en bits
31:16; se aceptan bloques de 512 a 4096 bytes) → Create I/O CQ 1 (0x05) y
Create I/O SQ 1 (0x01), físicamente contiguas (PC=1), sin interrupciones
(IEN=0) → Read (opcode de E/S 0x02, NSID=1, SLBA=0, NLB=0, PRP1=buffer) →
verificar marca → apagar el controlador y rebobinar la arena.

Cada envío escribe el comando de 64 bytes con CID propio, toca el timbre de
cola de envío y sondea la fase (bit 16 del dword 3 del completado); el estado
SC/SCT (bits 31:17) debe ser cero y el CID debe coincidir.

Hallazgo de la corrida: QEMU en q35 coloca el BAR64 del NVMe en **768 GiB**
(`0x000000c000000000`), fuera de PML4[0] (512 GiB). Por eso se añadió
`mmio_ensure_mapped`: mapea la ventana alta de 1 GiB del BAR sin caché
(PCD|PWT) bajo demanda, creando la PDPT del índice PML4 que falte con una
tabla de la arena que no se rebobina, reutilizando el fondo `PD_HIGH` (8
ventanas) y vaciando la TLB recargando CR3. Sin tablas o fuera de rango, se
declara y no se toca.

## SATA/AHCI: diseño mínimo implementado

ABAR en BAR5 (PCI 0x24). Globales: `CAP` 0x00, `GHC` 0x04 (AE bit 31),
`PI` 0x0C. Por puerto, bloque de 0x80 desde 0x100: `PxCLB` 0x00, `PxFB`
0x08, `PxIS` 0x10, `PxIE` 0x14, `PxCMD` 0x18, `PxTFD` 0x20, `PxSIG` 0x24,
`PxSSTS` 0x28, `PxSERR` 0x30, `PxCI` 0x38.

Secuencia por controlador: `GHC.AE=1` → por cada puerto en PI con enlace
(`PxSSTS.DET=3`) y firma de disco SATA (`PxSIG=0x00000101`; ATAPI
`0xEB140101` se salta): parar el puerto (`ST=0` esperar `CR=0`, `FRE=0`
esperar `FR=0`) → programar lista de comandos (1 KiB, alineada a 1 KiB) y
área FIS recibida (256 B) → `PxIE=0`, limpiar `PxSERR`/`PxIS` → `FRE=1`,
`ST=1`, esperar BSY/DRQ limpios en `PxTFD` → IDENTIFY DEVICE (0xEC) y luego
READ DMA EXT (0x25, LBA48=0, cuenta=1, bit LBA 0x40), cada uno con FIS
Register H2D (tipo 0x27, C=1), cabecera de slot 0 (CFL=5, W=0, PRDTL=1) y
un PRDT con DBC=bytes−1 → sondear `PxCI` vigilando `PxIS.TFES` y `PxTFD.ERR`
→ modelo/serie desde IDENTIFY (bytes intercambiados por palabra), capacidad
LBA48 (palabras 100..104) y tamaño de sector lógico (palabra 106 bit 12 y
palabras 117/118; sin eso, 512) → verificar marca y parar el puerto.

Un solo slot, sin NCQ (`PxSACT` no se toca): suficiente para identificar y
leer, y es el paso previo honesto antes de colas de verdad.

## Prueba QEMU y evidencia

`sh scripts/probar-disco-fisico.sh` compila, genera dos imágenes crudas de
16 MiB con marcas distintas en el desplazamiento 62 (`CHASEOS-NVME-M442` y
`CHASEOS-AHCI-M442`, para que un OK cruzado no pase), arranca OVMF en q35 con
`-device nvme,drive=nvme0,serial=CHASEM442` y `-device ahci,id=ahci0` +
`ide-hd` en `ahci0.0`, teclea `pci`, `nvme`, `ahci` dos veces por serial y
exige identificación, capacidad y marca en ambos, con cada marcador
exactamente dos veces (reinicio limpio y repetibilidad).

Resultado de la corrida (evidencia en
`evidencia/prueba-qemu-disco-fisico-m442-2026-12-24.log`):

- NVMe 0:2.0, BAR0 en 768 GiB mapeado bajo demanda, versión 1.4.0,
  modelo «QEMU NVMe Ctrl», serie «CHASEM442», namespace 1 con 32768 bloques
  de 512 bytes (16 MiB), bloque 0 leído con marca en desplazamiento 62.
- AHCI 0:3.0 (el añadido) puerto 0 con el disco de marca verificado, y AHCI
  0:31.2 (chipset) puerto 0 con el disco ESP de arranque identificado
  (504 MiB) y leído sin marca, declarado sin OK propio: 2 controladores,
  2 discos, 1 verificado.

Nota de arranque: con varios discos OVMF tarda en recorrer el orden de
arranque (intenta NVMe y SATA sin ESP antes del disco de arranque); la
prueba espera hasta 80 s la terminal y usa `-nic none -boot order=c` para
no sumar PXE a la espera.

## Límites honestos y riesgos

- Solo lectura, un bloque/sector por comando, sondeo sin interrupciones
  (sin MSI/MSI-X ni IRQ de AHCI), sin NCQ, sin múltiples namespaces NVMe
  (solo el 1), sin ATAPI, sin multiplicadores de puerto, sin hotplug.
- NVMe: PRP1 de un solo bloque (sin lista PRP ni SGL); bloques mayores de
  4096 bytes se rechazan declarados. Sin Set Features (número de colas),
  sin gestión de energía (APST), sin reintentos ni recuperación de errores
  más allá de declarar el fallo y apagar el controlador.
- AHCI: sin recuperación de enlace (COMRESET vía `PxSCTL`), sin
  `PxCMD.SUD`/spin-up escalonado, sin TRIM ni flush (no hay escritura).
- Ventanas MMIO altas: fondo de 8 tablas `PD_HIGH` compartido con el
  arranque; cada BAR nuevo en una ventana de 1 GiB distinta consume una.
  Las tablas PDPT creadas bajo demanda viven en la arena sin rebobinar
  (fuga deliberada de 4 KiB por índice PML4 nuevo, declarada aquí).
  Los mapas por proceso (etapa 12s/12t) no heredan ventanas creadas después
  de su creación: los drivers corren en anillo 0 con el CR3 del núcleo.
- Hardware real no probado: portátiles con VMD/RAID pueden esconder el NVMe
  tras un controlador propietario (clase distinta) y algunos AHCI llegan en
  modo IDE heredado (clase 0101) hasta que el firmware los pasa a AHCI.
  IOMMU (VT-d) activo con remapeo puede bloquear el DMA si el firmware lo
  deja encendido sin tablas para nosotros: hay que medirlo en el HP real.
- La marca de prueba solo existe en las imágenes de la prueba; en un disco
  real el comando identifica y lee el sector 0, pero no emite marcador
  hasta que exista una verificación de contenido real (p. ej. GPT/FAT).

## Siguiente paso sugerido

1. Lectura por rangos con la misma interfaz que `VirtioBlk::read_sector`
   (bloque de 512 bytes, con traducción si el LBA nativo es 4096) y montar
   FAT12/16 y luego GPT sobre NVMe/AHCI reutilizando `report_fat`.
2. Interrupciones MSI-X en NVMe y IRQ en AHCI cuando el planificador pueda
   dormir esperando E/S; hasta entonces el sondeo es el contrato.
3. Escritura solo con diario y verificación, en una etapa propia: nunca
   encender el opcode de escritura sin ese diseño cerrado.
4. Probar en el HP real con el disco de arranque intacto: primero solo
   `pci`, `nvme` y `ahci` de lectura, sin tocar particiones.
