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
# Etapas 9a/9b (M-402/M-403): disco FAT16 determinista de 16 MiB
# generado aqui mismo (sin mkfs.fat en la maquina ni en CI): BPB
# real, dos tablas FAT, raiz 8.3 con HOLA.TXT en los clusters
# 2 -> 5 (no contiguos, para probar que se sigue la cadena) y
# LEEME.TXT en el 3. La marca de la etapa 9a vive en el area de
# codigo de arranque (desplazamiento 62). El kernel solo declara
# OK si todo vuelve por DMA real y el contenido verifica.
python3 - "$TMP/disco.img" <<'PY'
import struct, sys
img = bytearray(16 * 1024 * 1024)
bps, spc, reservados, nfats, raiz_ent = 512, 2, 1, 2, 512
total, spf = 32768, 64
raiz_start = reservados + nfats * spf
datos_start = raiz_start + raiz_ent * 32 // bps
boot = bytearray(bps)
boot[0:3] = b"\xeb\x3c\x90"
boot[3:11] = b"CHASEOS "
struct.pack_into("<H", boot, 11, bps)
boot[13] = spc
struct.pack_into("<H", boot, 14, reservados)
boot[16] = nfats
struct.pack_into("<H", boot, 17, raiz_ent)
struct.pack_into("<H", boot, 19, total)
boot[21] = 0xF8
struct.pack_into("<H", boot, 22, spf)
struct.pack_into("<H", boot, 24, 63)
struct.pack_into("<H", boot, 26, 255)
boot[36] = 0x80
boot[38] = 0x29
struct.pack_into("<I", boot, 39, 0x20261223)
boot[43:54] = b"CHASEOS    "
boot[54:62] = b"FAT16   "
boot[62:82] = b"CHASEOS-DISCO-ETAPA9"
boot[510:512] = b"\x55\xaa"
img[0:bps] = boot
hola = bytearray()
hola += b"CHASEOS-FAT-ETAPA9B hola desde el kernel propio de ChaseOS. "
while len(hola) < 1024:
    hola += b"primer cluster del archivo, leido por DMA virtio-blk. "
hola = hola[:1024]
hola += b"segundo cluster no contiguo: la cadena FAT se siguio de verdad. "
while len(hola) < 1500:
    hola += b"fin del archivo de prueba etapa 9b. "
hola = bytes(hola[:1500])
leeme = b"ChaseOS kernel etapa 9b: FAT16 solo lectura sobre virtio-blk.\n"
for f in range(nfats):
    base = (reservados + f * spf) * bps
    for cluster, valor in ((0, 0xFFF8), (1, 0xFFFF), (2, 5), (3, 0xFFFF), (5, 0xFFFF)):
        struct.pack_into("<H", img, base + cluster * 2, valor)
raiz = raiz_start * bps
def entrada(off, nombre, attr, cluster, size):
    img[off:off + 11] = nombre
    img[off + 11] = attr
    struct.pack_into("<H", img, off + 26, cluster)
    struct.pack_into("<I", img, off + 28, size)
entrada(raiz, b"CHASEOS    ", 0x08, 0, 0)
entrada(raiz + 32, b"HOLA    TXT", 0x20, 2, len(hola))
entrada(raiz + 64, b"LEEME   TXT", 0x20, 3, len(leeme))
def sector_cluster(c):
    return (datos_start + (c - 2) * spc) * bps
img[sector_cluster(2):sector_cluster(2) + 1024] = hola[:1024]
img[sector_cluster(5):sector_cluster(5) + 476] = hola[1024:]
img[sector_cluster(3):sector_cluster(3) + len(leeme)] = leeme
open(sys.argv[1], "wb").write(img)
print("imagen FAT16 de prueba: datos en sector", datos_start, "HOLA.TXT", len(hola), "bytes clusters 2->5")
PY
mkfifo "$TMP/ser.in" "$TMP/ser.out" "$TMP/mon.in" "$TMP/mon.out"
qemu-system-x86_64 -machine q35 -m 256M \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file="$TMP/VARS.fd" \
  -drive file=fat:rw:"$ESP",format=raw,if=ide \
  -netdev user,id=n0 -device virtio-net-pci,netdev=n0,disable-modern=on \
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
for cmd in ayuda init memoria asignador cpu pci reloj drivers disco fat red tareas gdt paginacion teclado temporizador calibrar calibrar excepcion "eco hola-chaseos-hibrido" version fallo; do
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
    "CPU fabricante" "reloj RTC" "int3 atendida" "gdtr limite 39" "selectores cs=0x0008" "paginacion propia instalada" "paginacion x86-64 propia" "3-4 GiB MMIO PCD|PWT" "disco virtio-blk legacy pci" "capacidad MiB 16" "sector 0 leido por DMA" "CHASEOS-DISCO-ETAPA9" CHASEOS_RUST_VIRTIO_BLK_OK "fat16 solo lectura" "HOLA.TXT cluster 2 bytes 1500" "LEEME.TXT cluster 3" "contenido HOLA.TXT" "CHASEOS-FAT-ETAPA9B" "fat: HOLA.TXT leido 1500 de 1500 bytes en 2 clusters" CHASEOS_RUST_FAT_OK "red virtio-net legacy pci" "mac 52:54:00:12:34:56" "arp enviado broadcast: quien tiene 10.0.2.2" "arp respuesta: 10.0.2.2 esta en" CHASEOS_RUST_VIRTIO_NET_OK "icmp echo enviado a 10.0.2.2" "icmp echo respuesta de 10.0.2.2" CHASEOS_RUST_ICMP_OK "dhcp discover broadcast udp 68->67" "dhcp oferta: ip 10.0.2.15" "dhcp request broadcast" "dhcp ack: ip 10.0.2.15 confirmada" CHASEOS_RUST_DHCP_OK "teclado PS/2 por IRQ1 vector 41" "interrupciones de teclado contadas:" "ticks APIC" "vector 32 periodico" "ticks APIC por segundo RTC" "cuenta inicial calibrada para 1000 Hz" CHASEOS_RUST_EXCEPTION_OK "EXCEPCION CPU vector 6"; do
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
echo "PRUEBA QEMU OK: nucleo hibrido etapa 10c"
