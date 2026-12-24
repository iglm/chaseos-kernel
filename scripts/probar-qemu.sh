#!/bin/sh
# Prueba QEMU del nucleo hibrido: arranca OVMF, espera la terminal
# Chase tras ExitBootServices, teclea comandos reales por serial y
# exige respuestas reales. Uso: sh scripts/probar-qemu.sh [esp-dir]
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
TMP=$(mktemp -d)
QPID=""; CPID=""
cleanup() {
  [ -n "$QPID" ] && kill "$QPID" 2>/dev/null || true
  [ -n "$CPID" ] && kill "$CPID" 2>/dev/null || true
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$TMP/VARS.fd"
# Etapa 9a (M-402): disco raw de 16 MiB con marca conocida en el
# sector 0; el kernel solo declara OK si la lee por DMA real.
dd if=/dev/zero of="$TMP/disco.img" bs=1M count=16 2>/dev/null
printf 'CHASEOS-DISCO-ETAPA9' | dd of="$TMP/disco.img" bs=1 conv=notrunc 2>/dev/null
mkfifo "$TMP/ser.in" "$TMP/ser.out" "$TMP/mon.in" "$TMP/mon.out"
qemu-system-x86_64 -machine q35 -m 256M \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file="$TMP/VARS.fd" \
  -drive file=fat:rw:"$ESP",format=raw,if=ide \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
  -drive file="$TMP/disco.img",format=raw,if=none,id=disco0 \
  -device virtio-blk-pci,drive=disco0,disable-modern=on \
  -display none \
  -chardev pipe,id=mon0,path="$TMP/mon" -monitor chardev:mon0 \
  -chardev pipe,id=ser0,path="$TMP/ser" -serial chardev:ser0 &
QPID=$!
i=0
while [ ! -p "$TMP/ser.out" ] && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done
cat "$TMP/ser.out" > "$TMP/serial.log" &
CPID=$!
cat "$TMP/mon.out" > "$TMP/monitor.log" &
i=0
while ! grep -q 'CHASEOS_RUST_TERMINAL_OK' "$TMP/serial.log" 2>/dev/null; do
  i=$((i+1))
  [ $i -lt 150 ] || { cat "$TMP/serial.log"; echo "FALLO: terminal no vista" >&2; exit 1; }
  sleep 0.2
done
# Etapa 8 (M-400): teclas PS/2 reales por el monitor de QEMU.
# La 'a' entra por IRQ1 al anillo y la terminal la decodifica;
# backspace la borra para no ensuciar el primer comando, y
# shift suma make+break. Si la IRQ1 no llegara, el contador del
# comando teclado quedaria en cero y la prueba fallaria.
printf 'sendkey a\n' > "$TMP/mon.in"
sleep 1
printf 'sendkey backspace\n' > "$TMP/mon.in"
sleep 1
printf 'sendkey shift\n' > "$TMP/mon.in"
sleep 1
for cmd in ayuda init memoria asignador cpu pci reloj drivers disco tareas gdt paginacion teclado temporizador calibrar calibrar excepcion "eco hola-chaseos-hibrido" version fallo; do
  printf '%s\r' "$cmd" > "$TMP/ser.in"
  # calibrar espera dos cambios de segundo del RTC: darle aire
  # para que los comandos siguientes no se pierdan en el FIFO.
  if [ "$cmd" = calibrar ]; then sleep 4; else sleep 1; fi
done
sleep 1
kill "$QPID" 2>/dev/null || true
QPID=""
sleep 0.5
cat "$TMP/serial.log"
for expected in CHASEOS_RUST_EXIT_BOOT_OK CHASEOS_RUST_BOOT_OK \
    CHASEOS_RUST_TERMINAL_OK CHASEOS_RUST_INIT_OK CHASEOS_RUST_ALLOC_OK \
    CHASEOS_RUST_PCI_OK CHASEOS_RUST_RTC_OK CHASEOS_RUST_TASKS_OK \
    CHASEOS_RUST_GDT_OK CHASEOS_RUST_PAGING_OK CHASEOS_RUST_PS2_IRQ_OK CHASEOS_RUST_APIC_TIMER_OK CHASEOS_RUST_APIC_CALIB_OK CHASEOS_RUST_IDT_OK hola-chaseos-hibrido "dispositivos PCI" \
    "CPU fabricante" "reloj RTC" "int3 atendida" "gdtr limite 39" "selectores cs=0x0008" "paginacion propia instalada" "paginacion x86-64 propia" "3-4 GiB MMIO PCD|PWT" "disco virtio-blk legacy pci" "capacidad MiB 16" "sector 0 leido por DMA" "CHASEOS-DISCO-ETAPA9" CHASEOS_RUST_VIRTIO_BLK_OK "teclado PS/2 por IRQ1 vector 41" "interrupciones de teclado contadas:" "ticks APIC" "vector 32 periodico" "ticks APIC por segundo RTC" "cuenta inicial calibrada para 1000 Hz" CHASEOS_RUST_EXCEPTION_OK "EXCEPCION CPU vector 6"; do
  grep -q "$expected" "$TMP/serial.log" || {
    echo "FALLO: no se vio: $expected" >&2; exit 1; }
done
# Segunda medicion: tras aplicar la cuenta calibrada, un segundo
# RTC debe dar ~1000 ticks; si no, la calibracion no se aplico.
awk '/ticks APIC por segundo RTC:/{n++; v=$6} END{
  if (n < 2 || v < 900 || v > 1100) {
    print "FALLO: segunda medicion tras calibrar: " v " ticks/s" > "/dev/stderr"; exit 1
  }
  print "segunda medicion tras calibrar: " v " ticks/s (meta 1000)"
}' "$TMP/serial.log"
echo "PRUEBA QEMU OK: nucleo hibrido etapa 9a"
