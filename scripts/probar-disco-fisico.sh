#!/bin/sh
# Prueba QEMU del disco fisico (M-442): adjunta un NVMe y un
# SATA/AHCI reales de QEMU (no virtio), cada uno con su marca
# en el sector 0, teclea `nvme` y `ahci` por serial y exige
# identificacion + lectura DMA verificada en ambos.
# Uso: sh scripts/probar-disco-fisico.sh [esp-dir]
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
ESP=${1:-"$ROOT/kernel-rust/esp"}
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$ROOT/kernel-rust" && cargo build --release)
mkdir -p "$ESP/EFI/BOOT"
cp "$ROOT/kernel-rust/target/x86_64-unknown-uefi/release/chaseos-kernel.efi" \
   "$ESP/EFI/BOOT/BOOTX64.EFI"
CODE=/usr/share/OVMF/OVMF_CODE_4M.fd
[ -f "$CODE" ] || { echo "OVMF no encontrado (paquete ovmf)" >&2; exit 1; }
TMP=$(mktemp -d)
QPID=""; CPID=""
cleanup() {
  [ -n "$QPID" ] && kill "$QPID" 2>/dev/null || true
  [ -n "$CPID" ] && kill "$CPID" 2>/dev/null || true
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$TMP/VARS.fd"
# Imagenes crudas deterministas de 16 MiB: marca en el area de
# codigo de arranque (desplazamiento 62) y firma 0x55AA, igual
# que la prueba virtio-blk, pero con marca distinta por bus
# para que un OK cruzado no pueda pasar por error.
python3 - "$TMP" <<'PY'
import sys
tmp = sys.argv[1]
for nombre, marca in (("nvme.img", b"CHASEOS-NVME-M442"),
                      ("ahci.img", b"CHASEOS-AHCI-M442")):
    img = bytearray(16 * 1024 * 1024)
    img[0:3] = b"\xeb\x3c\x90"
    img[3:11] = b"CHASEOS "
    img[62:62 + len(marca)] = marca
    img[510:512] = b"\x55\xaa"
    open(tmp + "/" + nombre, "wb").write(img)
    print(nombre, "16 MiB marca", marca.decode())
PY
mkfifo "$TMP/ser.in" "$TMP/ser.out"
qemu-system-x86_64 -machine q35 -m 256M -boot order=c,menu=off -nic none \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file="$TMP/VARS.fd" \
  -drive file=fat:rw:"$ESP",format=raw,if=ide \
  -drive file="$TMP/nvme.img",format=raw,if=none,id=nvme0 \
  -device nvme,drive=nvme0,serial=CHASEM442 \
  -device ahci,id=ahci0 \
  -drive file="$TMP/ahci.img",format=raw,if=none,id=sata0 \
  -device ide-hd,drive=sata0,bus=ahci0.0 \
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
  [ $i -lt 400 ] || { cat "$TMP/serial.log"; echo "FALLO: terminal no vista" >&2; exit 1; }
  sleep 0.2
done
for cmd in pci nvme ahci nvme ahci; do
  printf '%s\r' "$cmd" > "$TMP/ser.in"
  sleep 2
done
sleep 1
kill "$QPID" 2>/dev/null || true
QPID=""
sleep 0.5
cat "$TMP/serial.log"
for expected in CHASEOS_RUST_TERMINAL_OK \
    "nvme pci" "nvme modelo" "nvme namespace 1 bloques 32768" \
    "bytes por bloque 512" "capacidad MiB 16" \
    "nvme bloque 0 leido por DMA" "CHASEOS-NVME-M442" \
    CHASEOS_RUST_NVME_OK \
    "ahci pci" "ahci puerto 0" "ahci modelo" "sectores 32768" \
    "nvme controladores 1 verificados 1" "ahci controladores 2 discos 2 verificados 1" \
    "bytes por sector 512" "ahci sector 0 leido por DMA" \
    "CHASEOS-AHCI-M442" CHASEOS_RUST_AHCI_OK; do
  grep -q "$expected" "$TMP/serial.log" || {
    echo "FALLO: no se vio: $expected" >&2; exit 1; }
done
# Repetibilidad: nvme y ahci se teclearon dos veces; cada
# marcador debe aparecer dos veces (reinicio limpio del
# controlador y del puerto, arena rebobinada sin fugas).
for marcador in CHASEOS_RUST_NVME_OK CHASEOS_RUST_AHCI_OK; do
  n=$(grep -c "$marcador" "$TMP/serial.log")
  [ "$n" -eq 2 ] || { echo "FALLO: $marcador aparece $n veces, se esperaban 2" >&2; exit 1; }
  echo "$marcador x$n (repetible)"
done
echo "PRUEBA QEMU OK: disco fisico NVMe + SATA/AHCI solo lectura (M-442)"
