# Pruebas en host — WiFi Intel (M-444 carril 4)

Este paquete no es un driver y no toca hardware. Incluye el mismo
archivo `kernel-rust/src/iwlwifi.rs` que el kernel declarará como
módulo, sin copiarlo, y prueba en el host su lógica pura:
clasificación PCI por familia Intel, decodificación de BAR0,
validación del nombre de firmware y del `.pnvm`, recorrido del
contenedor TLV de un `.ucode` sintético y las compuertas de
arranque que impiden declarar el WiFi funcionando antes de
escaneo, asociación y datos.

Cómo correrlo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cd wifi-intel-host
cargo test
```

La evaluación completa, con el veredicto por familia, la licencia
del firmware verificada y la ruta legal de carga bajo demanda sin
redistribuir blobs, vive en `docs/WIFI-INTEL-IWLWIFI-M444.md`.
