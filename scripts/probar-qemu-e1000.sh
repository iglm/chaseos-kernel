#!/bin/sh
# Prueba QEMU de la red cableada Intel e1000/e1000e (M-442
# carril 11): arranca OVMF con una tarjeta Intel en la red de
# usuario de QEMU, teclea `e1000` por serial y exige MAC,
# enlace, anillos RX/TX, ARP e ICMP reales contra el gateway
# 10.0.2.2, con el marcador CHASEOS_RUST_E1000_OK al final.
# Se prueban los dos chips: e1000 (82540EM, PCI 8086:100e) y
# e1000e (82574L, PCI 8086:10d3), cada uno en su arranque y
# sin virtio-net presente, para que el trafico sea solo Intel.
# La MAC 52:54:00:12:34:57 se fija distinta de la de virtio
# (…:56) para probar que el kernel la lee del dispositivo.
# Uso: sh scripts/probar-qemu-e1000.sh [esp-dir]
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
ESP=${1:-"$ROOT/kernel-rust/esp"}
# Siempre recompilar: probar un BOOTX64.EFI viejo daria un OK falso.
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$ROOT/kernel-rust" && cargo build --release)
mkdir -p "$ESP/EFI/BOOT"
cp "$ROOT/kernel-rust/target/x86_64-unknown-uefi/release/chaseos-kernel.efi" \
   "$ESP/EFI/BOOT/BOOTX64.EFI"
CODE=/usr/share/OVMF/OVMF_CODE_4M.fd
[ -f "$CODE" ] || { echo "OVMF no encontrado (paquete ovmf)" >&2; exit 1; }

probar_chip() {
  chip=$1
  esperado=$2
  TMP=$(mktemp -d)
  QPID=""; CPID=""
  cp /usr/share/OVMF/OVMF_VARS_4M.fd "$TMP/VARS.fd"
  mkfifo "$TMP/ser.in" "$TMP/ser.out"
  # rombar=0 y -boot order=c: OVMF tiene driver SNP para la
  # e1000 y sin orden de arranque intenta PXE primero y se
  # queda en el timeout de DHCP (medido: serial vacio 25 s);
  # el arranque debe ser el disco FAT con BOOTX64.EFI.
  qemu-system-x86_64 -machine q35 -m 256M -boot order=c,menu=off \
    -drive if=pflash,format=raw,readonly=on,file="$CODE" \
    -drive if=pflash,format=raw,file="$TMP/VARS.fd" \
    -drive file=fat:rw:"$ESP",format=raw,if=ide \
    -netdev user,id=n0 \
    -device "$chip",netdev=n0,mac=52:54:00:12:34:57,rombar=0 \
    -display none \
    -chardev pipe,id=ser0,path="$TMP/ser" -serial chardev:ser0 &
  QPID=$!
  i=0
  while [ ! -p "$TMP/ser.out" ] && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done
  cat "$TMP/ser.out" > "$TMP/serial.log" &
  CPID=$!
  i=0
  while ! grep -q 'CHASEOS_RUST_TERMINAL_OK' "$TMP/serial.log" 2>/dev/null; do
    i=$((i+1))
    if [ $i -ge 450 ]; then
      cat "$TMP/serial.log"
      echo "FALLO ($chip): terminal no vista" >&2
      kill "$QPID" "$CPID" 2>/dev/null || true
      rm -rf "$TMP"
      exit 1
    fi
    sleep 0.2
  done
  printf 'e1000\r' > "$TMP/ser.in"
  i=0
  while ! grep -q 'CHASEOS_RUST_E1000_OK' "$TMP/serial.log" 2>/dev/null; do
    i=$((i+1))
    if [ $i -ge 450 ]; then
      cat "$TMP/serial.log"
      echo "FALLO ($chip): marcador CHASEOS_RUST_E1000_OK no visto" >&2
      kill "$QPID" "$CPID" 2>/dev/null || true
      rm -rf "$TMP"
      exit 1
    fi
    sleep 0.2
  done
  sleep 0.5
  kill "$QPID" 2>/dev/null || true
  sleep 0.5
  kill "$CPID" 2>/dev/null || true
  echo "=== chip $chip (PCI 8086:$esperado) ==="
  cat "$TMP/serial.log"
  for expected in \
      "red intel e1000 pci" "dispositivo 0x$esperado" \
      "mac 52:54:00:12:34:57" "enlace si" "anillos rx 32 tx 32" \
      "e1000 arp enviado broadcast: quien tiene 10.0.2.2" "dd si" \
      "e1000 arp respuesta: 10.0.2.2 esta en" \
      "e1000 icmp echo enviado a 10.0.2.2" \
      "e1000 icmp echo respuesta de 10.0.2.2" \
      CHASEOS_RUST_E1000_OK; do
    grep -q "$expected" "$TMP/serial.log" || {
      echo "FALLO ($chip): no se vio: $expected" >&2
      rm -rf "$TMP"
      exit 1
    }
  done
  rm -rf "$TMP"
  echo "chip $chip OK"
}

probar_chip e1000 100e
probar_chip e1000e 10d3
echo "PRUEBA QEMU E1000 OK: intel e1000 8086:100e y e1000e 8086:10d3 con ARP+ICMP reales"
