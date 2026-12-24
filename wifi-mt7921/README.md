# chaseos-wifi-mt7921

Lógica WiFi MediaTek MT7921/MT7922/MT7920 de ChaseOS en Rust
`no_std`, cero crates, MIT: identidad PCI/USB, manifiesto de
firmware con puerta de huella SHA-256, máquina de estados de
arranque connac2 con compuertas, modelo de anillos DMA y escaneo
802.11 (probe request y lector de beacon).

El firmware en sí no vive en este repositorio: es redistribuible
según `LICENCE.mediatek` de linux-firmware solo como archivos
separados para uso con chipsets MediaTek, nunca enlazado en el
kernel. Se carga bajo demanda desde la ESP tras verificar su
huella. Detalle completo, licencia textual y límites declarados en
[`../docs/WIFI-MT7921.md`](../docs/WIFI-MT7921.md).

Pruebas del anfitrión: `cargo test` (10 pruebas). El kernel expone
la detección PCIe con el comando `wifi` en su terminal.
