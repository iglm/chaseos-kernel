#!/bin/sh
# Regresion WiFi M-444 carril 7: evidencia QEMU + vectores dorados +
# suite del simulador, dos corridas identicas (determinismo).
# Uso: sh probar-wifi.sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"

# 1) Que emula QEMU de verdad en esta maquina: Ethernet cableada si,
#    WiFi no. Si algun dia QEMU trae un dispositivo WiFi, esta
#    comprobacion lo caza y toca revisar el diseno del arnes.
if command -v qemu-system-x86_64 >/dev/null 2>&1; then
  qemu-system-x86_64 --version | head -n 1
  DISPOSITIVOS=$(qemu-system-x86_64 -device help 2>&1)
  echo "$DISPOSITIVOS" | sed -n '/Network devices:/,/^$/p'
  if echo "$DISPOSITIVOS" | grep -qiE 'wifi|wlan|802\.11|wireless|ath9k|iwlwifi'; then
    echo "FALLO: QEMU ahora si emula WiFi; revisar el arnes" >&2
    exit 1
  fi
  echo "$DISPOSITIVOS" | grep -q 'virtio-net-pci' || {
    echo "FALLO: ni virtio-net aparece; QEMU inesperado" >&2; exit 1; }
  echo "CHASEOS_WIFI_QEMU_SIN_WIFI_OK (solo Ethernet cableada: e1000/rtl8139/virtio-net)"
else
  echo "AVISO: qemu-system-x86_64 no esta; se omite la evidencia QEMU"
fi

# 2) Vectores dorados + regresion de comportamiento.
cargo test --release 2>&1 | tail -n 20

# 3) Suite ejecutable con marcadores, dos veces: salida identica.
cargo run --release --quiet > /tmp/chaseos-wifi-corrida1.log
cargo run --release --quiet > /tmp/chaseos-wifi-corrida2.log
cat /tmp/chaseos-wifi-corrida1.log
cmp /tmp/chaseos-wifi-corrida1.log /tmp/chaseos-wifi-corrida2.log
echo "determinismo: dos corridas identicas byte a byte"
for marcador in CHASEOS_WIFI_ESCANEO_OK CHASEOS_WIFI_ASOCIACION_OK \
    CHASEOS_WIFI_DATOS_OK CHASEOS_WIFI_REINTENTO_OK \
    CHASEOS_WIFI_NEGATIVOS_OK CHASEOS_WIFI_OCULTO_OK \
    CHASEOS_WIFI_DEAUTH_OK CHASEOS_WIFI_TIMEOUT_OK \
    CHASEOS_WIFI_PRUEBAS_OK; do
  grep -q "$marcador" /tmp/chaseos-wifi-corrida1.log || {
    echo "FALLO: falta marcador $marcador" >&2; exit 1; }
done
if grep -q 'FALLO' /tmp/chaseos-wifi-corrida1.log; then
  echo "FALLO: la suite reporto fallos" >&2; exit 1
fi
echo "PRUEBA WIFI OK: arnes M-444 carril 7"
