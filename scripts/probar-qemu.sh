#!/bin/sh
# Prueba QEMU del nucleo hibrido: arranca OVMF, espera la terminal
# Chase tras ExitBootServices, teclea comandos reales por serial y
# exige respuestas reales. Uso: sh scripts/probar-qemu.sh [esp-dir]
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
ESP=${1:-"$ROOT/kernel-rust/esp"}
# M-442 carril 10: puertos y espera parametrizables. Con puertos
# fijos, dos corridas en la misma maquina (carriles en paralelo o
# matriz de CI) se pisan: el servidor local de una recibe el GET o
# la consulta DNS de la otra, o ni siquiera puede escuchar. La
# suite scripts/regresion-qemu.sh puede fijarlos por estas
# variables; sin ellas valen 0 y el sistema operativo asigna
# puertos efimeros, que el servidor anuncia en su archivo .ready
# y la suite lee antes de lanzar QEMU (M-442 carril 5).
PUERTO_TCP=${CHASEOS_PUERTO_TCP:-0}
PUERTO_DNS=${CHASEOS_PUERTO_DNS:-0}
# Vueltas de 0,2 s esperando la terminal (150 = 30 s de siempre;
# bajo carga paralela OVMF tarda mas y 30 s dio falsos fallos).
ESPERA_TERMINAL=${CHASEOS_ESPERA_TERMINAL:-300}
# Vueltas de 0,2 s esperando el siguiente prompt "chase> " tras
# cada comando (300 = 60 s). Antes se dormia 1 s fijo por comando
# (4 s en calibrar): con la maquina cargada el huesped no alcanza
# a responder, los comandos se encolan/pierden en el FIFO y la
# prueba falla por temporizacion, no por el kernel (medido en
# M-442: 10/44 marcadores con carga 11 y seis QEMU en paralelo).
# Esperar el prompt real sincroniza con el huesped y ademas
# acelera la corrida normal, que ya no duerme de mas.
ESPERA_CMD=${CHASEOS_ESPERA_CMD:-300}
# Siempre recompilar: probar un BOOTX64.EFI viejo daria un OK falso.
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$ROOT/kernel-rust" && cargo build --release)
mkdir -p "$ESP/EFI/BOOT"
cp "$ROOT/kernel-rust/target/x86_64-unknown-uefi/release/chaseos-kernel.efi" \
   "$ESP/EFI/BOOT/BOOTX64.EFI"
CODE=/usr/share/OVMF/OVMF_CODE_4M.fd
[ -f "$CODE" ] || { echo "OVMF no encontrado (paquete ovmf)" >&2; exit 1; }
TMP=$(mktemp -d)
# Puertos locales configurables (M-442): carriles en paralelo en
# la misma maquina no deben pisarse el 18080/19001 por defecto.
TCP_PORT=${CHASEOS_TCP_PORT:-18080}
DNS_PORT=${CHASEOS_DNS_PORT:-19001}
QPID=""; CPID=""; SPID=""; DPID=""
cleanup() {
  [ -n "$QPID" ] && kill "$QPID" 2>/dev/null || true
  [ -n "$CPID" ] && kill "$CPID" 2>/dev/null || true
  [ -n "$SPID" ] && kill "$SPID" 2>/dev/null || true
  [ -n "$DPID" ] && kill "$DPID" 2>/dev/null || true
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM
# M-522: captura GOP sincronizada por condicion, no por reloj.
# fb_flush redibuja la pantalla entera y el cursor al final; un
# screendump suelto puede caer en mitad de ese redibujo (en CI,
# mas lento, usb-cursor-1.ppm salio sin pixeles blancos aunque el
# kernel verificaba el cursor 106/106 por serial). Se repite la
# captura hasta ver los colores exactos esperados o vencer 20 s;
# las aserciones de desplazamiento/resaltado de abajo no cambian.
captura() {
  _archivo=$1; shift
  _i=0
  while [ "$_i" -lt 40 ]; do
    printf 'screendump %s/%s\n' "$TMP" "$_archivo" > "$TMP/mon.in"
    sleep 0.5
    if python3 - "$TMP/$_archivo" "$@" <<'PYCAP'
import sys
try:
    d = open(sys.argv[1], 'rb').read()
    parts = d.split(b'\n', 3)
    assert parts[0] == b'P6'
    w, h = map(int, parts[1].split())
    data = parts[3]
    assert len(data) >= w * h * 3
except Exception:
    sys.exit(1)
for color in sys.argv[2:]:
    pat = bytes(map(int, color.split(',')))
    i = data.find(pat)
    while i != -1 and i % 3 != 0:
        i = data.find(pat, i + 1)
    if i == -1:
        sys.exit(1)
PYCAP
    then
      return 0
    fi
    _i=$((_i + 1))
  done
  echo "FALLO: captura $_archivo sin los pixeles esperados ($*) tras 20 s" >&2
  return 1
}
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$TMP/VARS.fd"
# Puertos locales libres por corrida (M-442): con varios carriles
# probando en paralelo, 18080/19001 fijos chocaban entre si.
TCP_PORT=$(python3 -c "import socket; s=socket.socket(); s.bind(('127.0.0.1',0)); print(s.getsockname()[1])")
DNS_PORT=$(python3 -c "import socket; s=socket.socket(); s.bind(('127.0.0.1',0)); print(s.getsockname()[1])")
while [ "$DNS_PORT" = "$TCP_PORT" ]; do
  DNS_PORT=$(python3 -c "import socket; s=socket.socket(); s.bind(('127.0.0.1',0)); print(s.getsockname()[1])")
done
# Etapas 9a/9b (M-402/M-403): disco FAT16 determinista de 16 MiB
# generado aqui mismo (sin mkfs.fat en la maquina ni en CI): BPB
# real, dos tablas FAT, raiz 8.3 con HOLA.TXT en los clusters
# 2 -> 5 (no contiguos, para probar que se sigue la cadena) y
# LEEME.TXT en el 3. La marca de la etapa 9a vive en el area de
# codigo de arranque (desplazamiento 62). El kernel solo declara
# OK si todo vuelve por DMA real y el contenido verifica.
# Etapa 12u (M-442): la misma imagen lleva el programa CHX1
# PROG.CHX en los clusters 12 -> 15 (no contiguos y cruzando un
# cluster, para probar que el cargador sigue la cadena), un
# MALO.CHX con magic falso y un GRANDE.CHX con codigo
# sobredimensionado: los dos deben rechazarse limpios. Van en
# clusters altos (10/11/12->15) para dejar libres el 4 y el 6
# que la escritura FAT acotada (fatw) crea y reescribe.
# M-533: init reducido compilado de verdad con la cadena real
# (init-elf/init.c) para probar el cargador ELF64 contra la
# forma que emite una herramienta, no solo contra el ELF
# artesanal de M-528. Sin cc no hay prueba honesta: se falla.
command -v cc >/dev/null 2>&1 || { echo "cc no encontrado (gcc) para INITELF.ELF" >&2; exit 1; }
cc -nostdlib -static -Os -fpie -fno-plt -no-pie -Wl,-z,separate-code \
   -o "$TMP/INITELF.ELF" "$ROOT/init-elf/init.c"
# M-534: el mismo ensayo como PIE estatico (init-pie/pie.c):
# ET_DYN con PT_DYNAMIC y relocalizaciones RELATIVE que el
# cargador debe aplicar con la direccion real de carga.
cc -nostdlib -static-pie -Os -fpie -fno-plt -Wl,-z,separate-code \
   -o "$TMP/INITPIE.ELF" "$ROOT/init-pie/pie.c"
# M-547: ensayo con la forma del binario Go PIE
# (init-gopie/gopie.c): -pie con --hash-style=sysv emite
# PT_INTERP y DT_HASH sin DT_NEEDED, y sus 6000 punteros en
# datos generan 6000 relocalizaciones RELATIVE, mas que las
# 5140 medidas en el init Go -buildmode=pie.
cc -nostdlib -pie -Os -fpie -fno-plt -Wl,-z,separate-code \
   -Wl,--hash-style=sysv -o "$TMP/GOPIE.ELF" "$ROOT/init-gopie/gopie.c"
# M-548: pila de entrada estilo Linux (init-auxv/auxv.c):
# _start desnudo que captura rsp y verifica argc/argv/envp/
# auxv contra su propia imagen en anillo 3, salida 91.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/AUXV.ELF" "$ROOT/init-auxv/auxv.c"
# M-549: entrada syscall estilo Linux (init-syscall/syscall.c):
# write/exit_group/-ENOSYS con la instruccion real en anillo 3,
# salida 92.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SYSCALL.ELF" "$ROOT/init-syscall/syscall.c"
# M-552: TLS estilo Linux via arch_prctl (init-tls/tls.c):
# ARCH_SET_FS/ARCH_GET_FS con base FS por proceso, salida 93.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TLS.ELF" "$ROOT/init-tls/tls.c"
# M-555: mmap anonimo estilo Linux (init-mmap/mmap.c):
# mmap/mprotect/munmap sobre la arena de la ventana de
# usuario con seis argumentos, salida 94.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MMAP.ELF" "$ROOT/init-mmap/mmap.c"
# M-557: futex minimo estilo Linux (init-futex/futex.c):
# WAIT/WAKE con despertar espurio legal declarado, salida 95.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/FUTEX.ELF" "$ROOT/init-futex/futex.c"
# M-562: llamadas chicas de arranque estilo Linux
# (init-reloj/reloj.c): clock_gettime/nanosleep/
# sched_yield/getpid/gettid, salida 96.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/RELOJ.ELF" "$ROOT/init-reloj/reloj.c"
# M-567: getrandom estilo Linux (init-aleatorio/aleatorio.c):
# servicio de entropia existente con tope 256 declarado,
# salida 97.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/AZAR.ELF" "$ROOT/init-aleatorio/aleatorio.c"
# M-568: preparacion de clone/hilos estilo Linux
# (init-hilos/hilos.c): set_tid_address/set_robust_list/
# get_robust_list sin hilos de verdad todavia, salida 98.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/HILOS.ELF" "$ROOT/init-hilos/hilos.c"
# M-570: identidad del sistema estilo Linux
# (init-identidad/ident.c): uname/sysinfo/uid/gid/prctl
# sin usuarios todavia, salida 99.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/IDENT.ELF" "$ROOT/init-identidad/ident.c"
# M-571: afinidad de CPU estilo Linux
# (init-afinidad/afinidad.c): sched_getaffinity/
# sched_setaffinity/getcpu con una sola CPU de usuario,
# salida 100.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/AFIN.ELF" "$ROOT/init-afinidad/afinidad.c"
# M-572: limites de recursos estilo Linux
# (init-limites/limites.c): getrlimit/setrlimit/
# prlimit64 guardados sin aplicar como freno, salida 101.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/LIM.ELF" "$ROOT/init-limites/limites.c"
# M-573: senales estilo Linux (init-senales/senales.c):
# rt_sigaction/rt_sigprocmask/sigaltstack guardadas sin
# entrega de senales todavia, salida 102.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SEN.ELF" "$ROOT/init-senales/senales.c"
# M-574: madvise estilo Linux (init-madvise/madvise.c):
# DONTNEED/FREE vuelven a cero de verdad sobre la arena,
# salida 103.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MADV.ELF" "$ROOT/init-madvise/madvise.c"
# M-575: descriptores de consola estilo Linux
# (init-fd/fd.c): close/dup/dup2/dup3/fcntl/ioctl sobre
# la tabla por proceso de 16 huecos, salida 104.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/FD.ELF" "$ROOT/init-fd/fd.c"
# M-576: tuberias en memoria estilo Linux
# (init-tuberia/tuberia.c): pipe/pipe2/read/write con
# bufer circular de 4096 por proceso, salida 105.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TUBO.ELF" "$ROOT/init-tuberia/tuberia.c"
# M-578: epoll estilo Linux (init-epoll/epoll.c):
# epoll_create1/epoll_ctl/epoll_wait/epoll_pwait sobre
# descriptores y tuberias, salida 106.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/EPOLL.ELF" "$ROOT/init-epoll/epoll.c"
# M-581: eventfd estilo Linux (init-eventfd/eventfd.c):
# eventfd2 con contador y semaforo sobre descriptores,
# tuberias y epoll, salida 107.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/EVFD.ELF" "$ROOT/init-eventfd/eventfd.c"
# M-583: poll/ppoll estilo Linux (init-poll/poll.c):
# poll/ppoll sobre consola, tuberias, epoll y eventfd,
# salida 108.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/POLL.ELF" "$ROOT/init-poll/poll.c"
# M-586: select/pselect6 estilo Linux
# (init-select/select.c): select/pselect6 sobre
# consola, tuberias, epoll y eventfd, salida 109.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SELECT.ELF" "$ROOT/init-select/select.c"
# M-588: timerfd estilo Linux
# (init-timerfd/timer.c): timerfd_create/settime/
# gettime sobre descriptores, epoll, poll y select,
# salida 110.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TIMER.ELF" "$ROOT/init-timerfd/timer.c"
# M-590: readv/writev estilo Linux
# (init-iovec/iovec.c): vectores iovec sobre
# consola, tuberias, eventfd, timerfd y fd epoll,
# salida 111.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/VEC.ELF" "$ROOT/init-iovec/iovec.c"
# M-591: memfd estilo Linux
# (init-memfd/memfd.c): memfd_create/lseek/ftruncate
# con sellos sobre descriptores, iovec, epoll, poll
# y select, salida 112.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MEMFD.ELF" "$ROOT/init-memfd/memfd.c"
# M-592: metadatos estilo Linux (init-stat/stat.c):
# fstat/newfstatat/statx sobre consola, tuberia,
# memfd, epoll, eventfd y timerfd, salida 113.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/STAT.ELF" "$ROOT/init-stat/stat.c"
# M-593: pread/pwrite estilo Linux (init-pread/pread.c):
# pread64/pwrite64 sobre el memfd sin mover su posicion,
# salida 114.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PREAD.ELF" "$ROOT/init-pread/pread.c"
# M-594: preadv/pwritev estilo Linux
# (init-preadv/preadv.c): preadv/pwritev sobre el
# memfd con vectores iovec y offset explicito,
# salida 115.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PREADV.ELF" "$ROOT/init-preadv/preadv.c"
# M-595: preadv2/pwritev2 estilo Linux
# (init-preadv2/preadv2.c): preadv2/pwritev2 sobre el
# memfd con offset -1 y banderas RWF, salida 116.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PREADV2.ELF" "$ROOT/init-preadv2/preadv2.c"
# M-596: ftruncate estilo Linux
# (init-ftruncate/ftruncate.c): ftruncate sobre el
# memfd con sellos, capacidad declarada y tiempos,
# salida 117.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/FTRUNC.ELF" "$ROOT/init-ftruncate/ftruncate.c"
# M-598: fallocate estilo Linux
# (init-fallocate/fallocate.c): fallocate sobre el
# memfd con modos, sellos, capacidad declarada y
# tiempos, salida 118.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/FALLOC.ELF" "$ROOT/init-fallocate/fallocate.c"
# M-599: fsync/fdatasync/sync/syncfs estilo Linux
# (init-fsync/fsync.c): sincronizacion sobre el
# memfd y lo no regular, salida 119.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SYNC.ELF" "$ROOT/init-fsync/fsync.c"
# M-601: sync_file_range/readahead/fadvise64 estilo
# Linux (init-aconsejar/aconsejar.c): consejo de E/S
# sobre el memfd y lo no regular, salida 120.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/ACONSE.ELF" "$ROOT/init-aconsejar/aconsejar.c"
# M-604: msync/mincore estilo Linux
# (init-msync/msync.c): sincronizacion y residencia
# sobre la arena mmap, salida 121.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MSYNC.ELF" "$ROOT/init-msync/msync.c"
# M-606: brk estilo Linux (init-brk/brk.c): monton
# al final de la imagen sobre la arena, salida 122.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/BRK.ELF" "$ROOT/init-brk/brk.c"
# M-607: mlock estilo Linux (init-mlock/mlock.c):
# familia mlock sobre la arena, salida 123.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MLOCK.ELF" "$ROOT/init-mlock/mlock.c"
# M-608: mremap estilo Linux (init-mremap/mremap.c):
# encoger, crecer y mover sobre la arena, salida 124.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/MREMAP.ELF" "$ROOT/init-mremap/mremap.c"
# M-609: getrusage/times estilo Linux
# (init-rusage/rusage.c): contabilidad CPU por
# proceso, salida 125.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/RUSAGE.ELF" "$ROOT/init-rusage/rusage.c"
# M-610: grupos/sesiones estilo Linux
# (init-grupo/grupo.c): setpgid/getpgrp/setsid/
# getpgid/getsid, salida 126.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/GRUPO.ELF" "$ROOT/init-grupo/grupo.c"
# M-613: prioridad nice estilo Linux
# (init-prioridad/prioridad.c): getpriority/
# setpriority, salida 127.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PRIO.ELF" "$ROOT/init-prioridad/prioridad.c"
# M-614: politica de planificacion estilo Linux
# (init-planificador/planificador.c):
# sched_setparam/getparam/setscheduler/
# getscheduler/get_priority_max/min/
# rr_get_interval, salida 128.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SCHED.ELF" "$ROOT/init-planificador/planificador.c"
# M-616: nombre de maquina y dominio estilo Linux
# (init-nombre/nombre.c): sethostname/
# setdomainname reflejados en uname, salida 129.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/NOMBRE.ELF" "$ROOT/init-nombre/nombre.c"
# M-622: mascara de creacion estilo Linux
# (init-umask/umask.c): umask por proceso que
# nace 022, devuelve la anterior y recorta a
# 0777, salida 130.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/UMASK.ELF" "$ROOT/init-umask/umask.c"
# M-629: padre estilo Linux (init-padre/padre.c):
# getppid por proceso que nace con padre 1 el
# init del nucleo, salida 131.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PADRE.ELF" "$ROOT/init-padre/padre.c"
# M-630: resolucion de reloj estilo Linux
# (init-resolucion/resol.c): clock_getres con
# resolucion real de la casa, salida 132.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/RESOL.ELF" "$ROOT/init-resolucion/resol.c"
# M-631: dormir por reloj estilo Linux
# (init-dormir-reloj/dormir.c): clock_nanosleep
# relativo y abstime, salida 133.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/DORMIR.ELF" "$ROOT/init-dormir-reloj/dormir.c"
# M-632: hora de pared estilo Linux
# (init-hora-pared/hora.c): gettimeofday del
# RTC resolucion 1 s, salida 134.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/HORA.ELF" "$ROOT/init-hora-pared/hora.c"
# M-633: grupos suplementarios estilo Linux
# (init-grupos-suplementarios/grupos.c):
# getgroups/setgroups por proceso, salida 135.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/GRUPOS.ELF" "$ROOT/init-grupos-suplementarios/grupos.c"
# M-634: identidad guardada estilo Linux
# (init-identidad-guardada/resid.c):
# getresuid/getresgid 0,0,0, salida 136.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/RESID.ELF" "$ROOT/init-identidad-guardada/resid.c"
# M-635: tiempo estilo Linux
# (init-tiempo/tiempo.c): time del RTC
# resolucion 1 s, salida 137.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TIEMPO.ELF" "$ROOT/init-tiempo/tiempo.c"
# M-636: directorio actual estilo Linux
# (init-directorio/cwd.c): getcwd raiz
# declarada sin chdir, salida 138.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CWD.ELF" "$ROOT/init-directorio/cwd.c"
# M-637: cambiar de directorio estilo Linux
# (init-directorio/chdir.c): chdir solo a la
# raiz declarada, salida 139.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CHDIR.ELF" "$ROOT/init-directorio/chdir.c"
# M-639: abrir directorio raiz estilo Linux
# (init-directorio/abrir.c): open/openat/fchdir
# sobre la raiz declarada, salida 140.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/ABRIR.ELF" "$ROOT/init-directorio/abrir.c"
# M-640: listar directorio raiz estilo Linux
# (init-directorio/listar.c): getdents64 de
# la raiz declarada, salida 141.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/LISTA.ELF" "$ROOT/init-directorio/listar.c"
# M-642: acceso a la raiz estilo Linux
# (init-directorio/acceso.c): access y
# faccessat de la raiz declarada, salida 142.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/ACCESO.ELF" "$ROOT/init-directorio/acceso.c"
# M-643: sistema de archivos de la raiz estilo
# Linux (init-directorio/statfs.c): statfs y
# fstatfs de la raiz declarada, salida 143.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/STATFS.ELF" "$ROOT/init-directorio/statfs.c"
# M-645: enlace simbolico de la raiz estilo
# Linux (init-directorio/enlace.c): readlink y
# readlinkat de la raiz declarada, salida 144.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/ENLACE.ELF" "$ROOT/init-directorio/enlace.c"
# M-646: permisos de la raiz estilo Linux
# (init-directorio/permisos.c): chmod, fchmod y
# fchmodat de la raiz declarada, salida 145.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CHMOD.ELF" "$ROOT/init-directorio/permisos.c"
# M-647: dueno de la raiz estilo Linux
# (init-directorio/dueno.c): chown, fchown,
# lchown y fchownat de la raiz declarada,
# salida 146.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CHOWN.ELF" "$ROOT/init-directorio/dueno.c"
# M-653: tiempos de la raiz estilo Linux
# (init-directorio/tiempos.c): utimes,
# futimesat y utimensat de la raiz
# declarada, salida 147.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TIEMPOS.ELF" "$ROOT/init-directorio/tiempos.c"
# M-659: truncar por ruta estilo Linux
# (init-directorio/truncar.c): truncate
# de la raiz declarada, salida 148.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/TRUNCAR.ELF" "$ROOT/init-directorio/truncar.c"
# M-662: borrado de la raiz estilo Linux
# (init-directorio/borrar.c): rmdir,
# unlink y unlinkat de la raiz
# declarada, salida 149.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/BORRAR.ELF" "$ROOT/init-directorio/borrar.c"
# M-663: creacion de directorio estilo
# Linux (init-directorio/crear.c):
# mkdir y mkdirat de la raiz
# declarada, salida 150.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CREAR.ELF" "$ROOT/init-directorio/crear.c"
# M-666: renombrar estilo Linux
# (init-directorio/renombrar.c):
# rename, renameat y renameat2 de la
# raiz declarada, salida 151.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/RENOMBR.ELF" "$ROOT/init-directorio/renombrar.c"
# M-668: enlace simbolico estilo Linux
# (init-directorio/simbolico.c):
# symlink y symlinkat de la raiz
# declarada, salida 152.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/SIMBOL.ELF" "$ROOT/init-directorio/simbolico.c"
# M-669: enlace duro estilo Linux
# (init-directorio/duro.c): link y
# linkat de la raiz declarada,
# salida 153.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/DURO.ELF" "$ROOT/init-directorio/duro.c"
# M-671: nodo especial estilo Linux
# (init-directorio/nodo.c): mknod y
# mknodat de la raiz declarada,
# salida 154.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/NODO.ELF" "$ROOT/init-directorio/nodo.c"
# M-672: creat estilo Linux
# (init-directorio/creat.c): creat de
# la raiz declarada, salida 155.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/CREAT.ELF" "$ROOT/init-directorio/creat.c"
# M-674: stat/lstat estilo Linux
# (init-directorio/statruta.c): stat
# y lstat de la raiz declarada,
# salida 156.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/STATR.ELF" "$ROOT/init-directorio/statruta.c"
# M-675: utime clasico estilo Linux
# (init-directorio/utime.c): utime de
# la raiz declarada, salida 157.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/UTIME.ELF" "$ROOT/init-directorio/utime.c"
# M-676: getdents clasico estilo Linux
# (init-directorio/dents.c): getdents
# de la raiz declarada, salida 158.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/DENTS.ELF" "$ROOT/init-directorio/dents.c"
# M-679: personality estilo Linux
# (init-personalidad/persona.c):
# personality por proceso, salida 159.
cc -nostdlib -pie -Os -fpie -fno-plt -fno-stack-protector \
   -Wl,-z,separate-code -Wl,--hash-style=sysv \
   -o "$TMP/PERSONA.ELF" "$ROOT/init-personalidad/persona.c"
python3 - "$TMP/disco.img" "$TMP/INITELF.ELF" "$TMP/INITPIE.ELF" "$TMP/GOPIE.ELF" "$TMP/AUXV.ELF" "$TMP/SYSCALL.ELF" "$TMP/TLS.ELF" "$TMP/MMAP.ELF" "$TMP/FUTEX.ELF" "$TMP/RELOJ.ELF" "$TMP/AZAR.ELF" "$TMP/HILOS.ELF" "$TMP/IDENT.ELF" "$TMP/AFIN.ELF" "$TMP/LIM.ELF" "$TMP/SEN.ELF" "$TMP/MADV.ELF" "$TMP/FD.ELF" "$TMP/TUBO.ELF" "$TMP/EPOLL.ELF" "$TMP/EVFD.ELF" "$TMP/POLL.ELF" "$TMP/SELECT.ELF" "$TMP/TIMER.ELF" "$TMP/VEC.ELF" "$TMP/MEMFD.ELF" "$TMP/STAT.ELF" "$TMP/PREAD.ELF" "$TMP/PREADV.ELF" "$TMP/PREADV2.ELF" "$TMP/FTRUNC.ELF" "$TMP/FALLOC.ELF" "$TMP/SYNC.ELF" "$TMP/ACONSE.ELF" "$TMP/MSYNC.ELF" "$TMP/BRK.ELF" "$TMP/MLOCK.ELF" "$TMP/MREMAP.ELF" "$TMP/RUSAGE.ELF" "$TMP/GRUPO.ELF" "$TMP/PRIO.ELF" "$TMP/SCHED.ELF" "$TMP/NOMBRE.ELF" "$TMP/UMASK.ELF" "$TMP/PADRE.ELF" "$TMP/RESOL.ELF" "$TMP/DORMIR.ELF" "$TMP/HORA.ELF" "$TMP/GRUPOS.ELF" "$TMP/RESID.ELF" "$TMP/TIEMPO.ELF" "$TMP/CWD.ELF" "$TMP/CHDIR.ELF" "$TMP/ABRIR.ELF" "$TMP/LISTA.ELF" "$TMP/ACCESO.ELF" "$TMP/STATFS.ELF" "$TMP/ENLACE.ELF" "$TMP/CHMOD.ELF" "$TMP/CHOWN.ELF" "$TMP/TIEMPOS.ELF" "$TMP/TRUNCAR.ELF" "$TMP/BORRAR.ELF" "$TMP/CREAR.ELF" "$TMP/RENOMBR.ELF" "$TMP/SIMBOL.ELF" "$TMP/DURO.ELF" "$TMP/NODO.ELF" "$TMP/CREAT.ELF" "$TMP/STATR.ELF" "$TMP/UTIME.ELF" "$TMP/DENTS.ELF" "$TMP/PERSONA.ELF" <<'PY'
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
# Programa CHX1 de la etapa 12u, ensamblado a mano aqui mismo
# (sin nasm en la maquina ni en CI; verificado con objdump al
# crearlo): entrada declarada en 16, con ud2 en el 0 para que
# ignorar la entrada mate el programa con 132. Escribe el
# mensaje de su segmento de datos por int 0x80, verifica la
# version y su pid, comprueba el magic de datos+64, escribe y
# relee datos+72 y sale 77; cualquier fallo sale 99.
msg = b"cargador: programa desde FAT en anillo 3\n"
code = bytearray(b"\x0f\x0b" * 8)
fixups = []
def emit(*bs):
    code.extend(bs)
def jne_fail():
    emit(0x75, 0)
    fixups.append(len(code) - 1)
emit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
emit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096
emit(0x48, 0x8d, 0xb8, 0x00, 0x10, 0, 0)  # lea rdi,[rax+4096] datos
emit(0xbe); code.extend(struct.pack("<I", len(msg)))  # mov esi,len
emit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
emit(0x48, 0x39, 0xf0); jne_fail()        # cmp rax,rsi
emit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
emit(0x3d, 0x85, 0x00, 0x0c, 0x00); jne_fail()  # version 0x000c0085
emit(0xb8, 6, 0, 0, 0, 0xcd, 0x80)        # pid
emit(0x48, 0x85, 0xc0)                    # test rax,rax
emit(0x74, 0); fixups.append(len(code) - 1)  # je fail
# Etapa 12v (M-443): llamada 13 argumentos a datos+128; debe
# devolver 10 y entregar exactamente "chase-init".
emit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
emit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096
emit(0x48, 0x8d, 0xb8, 0x80, 0x10, 0, 0)  # lea rdi,[rax+4224] datos+128
emit(0xbe, 128, 0, 0, 0)                  # mov esi,128 capacidad
emit(0xb8, 13, 0, 0, 0, 0xcd, 0x80)       # argumentos
emit(0x48, 0x83, 0xf8, 10); jne_fail()    # cmp rax,10
emit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
emit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)  # and rcx,-4096
emit(0x48, 0x8b, 0x91, 0x80, 0x10, 0, 0)  # mov rdx,[rcx+4224]
emit(0x49, 0xb8); code.extend(struct.pack("<Q", 0x6e692d6573616863))  # "chase-in"
emit(0x4c, 0x39, 0xc2); jne_fail()        # cmp rdx,r8
emit(0x0f, 0xb7, 0x91, 0x88, 0x10, 0, 0)  # movzx edx,word [rcx+4232]
emit(0x81, 0xfa, 0x69, 0x74, 0, 0); jne_fail()  # cmp edx,"it"
emit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
emit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)  # and rcx,-4096
emit(0x48, 0x8b, 0x91, 0x40, 0x10, 0, 0)  # mov rdx,[rcx+4160]
emit(0x49, 0xb8); code.extend(struct.pack("<Q", 0x43484153454f5332))
emit(0x4c, 0x39, 0xc2); jne_fail()        # cmp rdx,r8
emit(0x4c, 0x89, 0x81, 0x48, 0x10, 0, 0)  # mov [rcx+4168],r8
emit(0x4c, 0x39, 0x81, 0x48, 0x10, 0, 0); jne_fail()
emit(0xb8, 4, 0, 0, 0, 0xbf, 77, 0, 0, 0, 0xcd, 0x80)  # salir 77
fail = len(code)
emit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)  # salir 99
emit(0xeb, (fail - (len(code) + 2)) & 0xff)  # jmp fail
for pos in fixups:
    code[pos] = (fail - (pos + 1)) & 0xff
datos = bytearray(1080)
datos[0:len(msg)] = msg
struct.pack_into("<Q", datos, 64, 0x43484153454f5332)
def chx1(magic, entrada, tam_codigo, tam_datos, cuerpo):
    return struct.pack("<4sIIIIIII", magic, 1, 32, entrada,
                       tam_codigo, tam_datos, 0, 0) + cuerpo
prog = chx1(b"CHX1", 16, len(code), len(datos), bytes(code) + bytes(datos))

# M-490: INIT.CHX, init CHX1 de prueba (ensayo del init Go
# reducido). Recoge argumentos con la llamada 13 (exige
# "chase-init" exacto), lee la RAM usable con la llamada 14
# selector 0 y aplica los umbrales de chase-init-go
# (0 desconocida sale 82, <2048 humilde 78, <4096 pequeno 79,
# <8192 mediano 80, resto grande 81), imprimiendo argumentos
# y sugerencia. Cualquier fallo sale 99. Entrada en 16 con
# ud2 en el 0, igual que PROG.CHX.
init_msgs = {
    0: b"init CHX1: argumentos ",
    192: b"\n",
    256: b"init CHX1: sugerencia equipo humilde: solo herramientas locales o API propia; modelo local no recomendado\n",
    512: b"init CHX1: sugerencia modelo local pequeno (1B-3B cuantizado) desde Hugging Face o API propia\n",
    768: b"init CHX1: sugerencia modelo local mediano (3B-7B cuantizado) desde Hugging Face o API propia\n",
    1024: b"init CHX1: sugerencia modelo local grande (7B+) desde Hugging Face o API propia\n",
    1280: b"init CHX1: sugerencia RAM desconocida: pegar API propia o elegir fuente (Hugging Face u otra)\n",
}
icode = bytearray(b"\x0f\x0b" * 8)
ilabels = {}
ifixups = []
def iemit(*bs):
    icode.extend(bs)
def ilabel(name):
    ilabels[name] = len(icode)
def ijump(opcode, name):
    if opcode == 0xE9:
        iemit(0xE9)
    else:
        iemit(0x0F, opcode)
    ifixups.append((len(icode), name))
    icode.extend(b"\x00\x00\x00\x00")
def iwrite(off, length):
    iemit(0x48, 0x8D, 0x05, 0, 0, 0, 0)
    iemit(0x48, 0x25, 0x00, 0xF0, 0xFF, 0xFF)
    iemit(0x48, 0x8D, 0xB8); icode.extend(struct.pack("<I", 4096 + off))
    iemit(0xBE); icode.extend(struct.pack("<I", length))
    iemit(0xB8, 1, 0, 0, 0, 0xCD, 0x80)
    iemit(0x48, 0x39, 0xF0)
    ijump(0x85, "fail")
def iexit(codigo):
    iemit(0xB8, 4, 0, 0, 0, 0xBF, codigo, 0, 0, 0, 0xCD, 0x80)
iwrite(0, len(init_msgs[0]))
iemit(0x48, 0x8D, 0x05, 0, 0, 0, 0)
iemit(0x48, 0x25, 0x00, 0xF0, 0xFF, 0xFF)
iemit(0x48, 0x8D, 0xB8, 0x40, 0x10, 0, 0)
iemit(0xBE, 128, 0, 0, 0)
iemit(0xB8, 13, 0, 0, 0, 0xCD, 0x80)
iemit(0x48, 0x83, 0xF8, 10)
ijump(0x85, "fail")
iemit(0x48, 0x8D, 0x0D, 0, 0, 0, 0)
iemit(0x48, 0x81, 0xE1, 0x00, 0xF0, 0xFF, 0xFF)
iemit(0x48, 0x8B, 0x91, 0x40, 0x10, 0, 0)
iemit(0x49, 0xB8); icode.extend(struct.pack("<Q", 0x6E692D6573616863))
iemit(0x4C, 0x39, 0xC2)
ijump(0x85, "fail")
iemit(0x0F, 0xB7, 0x91, 0x48, 0x10, 0, 0)
iemit(0x81, 0xFA, 0x69, 0x74, 0, 0)
ijump(0x85, "fail")
iwrite(64, 10)
iwrite(192, 1)
iemit(0xBF, 0, 0, 0, 0)
iemit(0xB8, 14, 0, 0, 0, 0xCD, 0x80)
iemit(0x48, 0x83, 0xF8, 0)
ijump(0x84, "desconocida")
iemit(0x48, 0x3D); icode.extend(struct.pack("<I", 2048))
ijump(0x82, "humilde")
iemit(0x48, 0x3D); icode.extend(struct.pack("<I", 4096))
ijump(0x82, "pequeno")
iemit(0x48, 0x3D); icode.extend(struct.pack("<I", 8192))
ijump(0x82, "mediano")
ijump(0xE9, "grande")
for nombre, off, codigo in (("humilde", 256, 78), ("pequeno", 512, 79),
                            ("mediano", 768, 80), ("grande", 1024, 81),
                            ("desconocida", 1280, 82)):
    ilabel(nombre)
    iwrite(off, len(init_msgs[off]))
    iexit(codigo)
ilabel("fail")
iexit(99)
ijump(0xE9, "fail")
for pos, nombre in ifixups:
    struct.pack_into("<i", icode, pos, ilabels[nombre] - (pos + 4))
idatos = bytearray(1536)
for off, texto in init_msgs.items():
    idatos[off:off + len(texto)] = texto
init = chx1(b"CHX1", 16, len(icode), len(idatos), bytes(icode) + bytes(idatos))
# M-526: AMPLIO.CHX, programa multipagina de verdad: codigo
# de 6000 bytes con la entrada en el desplazamiento 5000
# (segunda pagina RX, ud2 antes) y datos de 21000 bytes con
# el mensaje en datos+20000 y un magic en datos+20064. La
# base de datos es la pagina tras el codigo redondeado
# (codigo 2 paginas): desde la entrada, rip alineado a
# pagina es la segunda pagina de codigo y datos = eso+4096.
# Escribe el mensaje lejano, verifica version 0x000c0085 y el
# magic, escribe y relee datos+20072 y sale 83; fallo sale 99.
amsg = b"cargador: programa amplio multipagina en anillo 3\n"
acode = bytearray(b"\x0f\x0b" * 2500)  # 5000 bytes de ud2
afix = []
def aemit(*bs):
    acode.extend(bs)
def ajne():
    aemit(0x75, 0); afix.append(len(acode) - 1)
aemit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
aemit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096 (2a pagina codigo)
aemit(0x48, 0x8d, 0xb8); acode.extend(struct.pack("<I", 4096 + 20000))  # datos+20000
aemit(0xbe); acode.extend(struct.pack("<I", len(amsg)))
aemit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
aemit(0x48, 0x39, 0xf0); ajne()
aemit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
aemit(0x3d, 0x85, 0x00, 0x0c, 0x00); ajne()  # 0x000c0085
aemit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
aemit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)
aemit(0x48, 0x8b, 0x91); acode.extend(struct.pack("<I", 4096 + 20064))  # magic
aemit(0x49, 0xb8); acode.extend(struct.pack("<Q", 0x43484153454f5333))
aemit(0x4c, 0x39, 0xc2); ajne()
aemit(0x4c, 0x89, 0x81); acode.extend(struct.pack("<I", 4096 + 20072))
aemit(0x4c, 0x39, 0x81); acode.extend(struct.pack("<I", 4096 + 20072)); ajne()
aemit(0xb8, 4, 0, 0, 0, 0xbf, 83, 0, 0, 0, 0xcd, 0x80)  # salir 83
afail = len(acode)
aemit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)
aemit(0xeb, (afail - (len(acode) + 2)) & 0xff)
for pos in afix:
    acode[pos] = (afail - (pos + 1)) & 0xff
acode.extend(b"\x90" * (6000 - len(acode)))  # relleno tras el fail, nunca se ejecuta
assert len(acode) == 6000, len(acode)
adatos = bytearray(21000)
adatos[20000:20000 + len(amsg)] = amsg
struct.pack_into("<Q", adatos, 20064, 0x43484153454f5333)
amplio = chx1(b"CHX1", 5000, len(acode), len(adatos), bytes(acode) + bytes(adatos))

# M-535: ANCHO.CHX supera los techos viejos en las dos
# clases: codigo de 40000 bytes (antes maximo 32768) con la
# entrada en el desplazamiento 39000 (decima pagina RX, ud2
# antes) y datos de 40000 bytes (antes maximo 32256) con el
# mensaje en datos+39000 y un magic en datos+39064. La base
# de datos es la pagina tras el codigo redondeado (codigo 10
# paginas): desde la entrada, rip alineado a pagina es la
# decima pagina de codigo y datos = eso+4096. Escribe el
# mensaje lejano, verifica version 0x000c0085 y el magic,
# escribe y relee datos+39072 y sale 87; fallo sale 99.
wmsg = b"cargador: programa ancho ventana 32 paginas en anillo 3\n"
wcode = bytearray(b"\x0f\x0b" * 19500)  # 39000 bytes de ud2
wfix = []
def wemit(*bs):
    wcode.extend(bs)
def wjne():
    wemit(0x75, 0); wfix.append(len(wcode) - 1)
wemit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
wemit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096 (10a pagina codigo)
wemit(0x48, 0x8d, 0xb8); wcode.extend(struct.pack("<I", 4096 + 39000))  # datos+39000
wemit(0xbe); wcode.extend(struct.pack("<I", len(wmsg)))
wemit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
wemit(0x48, 0x39, 0xf0); wjne()
wemit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
wemit(0x3d, 0x85, 0x00, 0x0c, 0x00); wjne()  # 0x000c0085
wemit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
wemit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)
wemit(0x48, 0x8b, 0x91); wcode.extend(struct.pack("<I", 4096 + 39064))  # magic
wemit(0x49, 0xb8); wcode.extend(struct.pack("<Q", 0x43484153454f5335))
wemit(0x4c, 0x39, 0xc2); wjne()
wemit(0x4c, 0x89, 0x81); wcode.extend(struct.pack("<I", 4096 + 39072))
wemit(0x4c, 0x39, 0x81); wcode.extend(struct.pack("<I", 4096 + 39072)); wjne()
wemit(0xb8, 4, 0, 0, 0, 0xbf, 87, 0, 0, 0, 0xcd, 0x80)  # salir 87
wfail = len(wcode)
wemit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)
wemit(0xeb, (wfail - (len(wcode) + 2)) & 0xff)
for pos in wfix:
    wcode[pos] = (wfail - (pos + 1)) & 0xff
wcode.extend(b"\x90" * (40000 - len(wcode)))  # relleno tras el fail, nunca se ejecuta
assert len(wcode) == 40000, len(wcode)
wdatos = bytearray(40000)
wdatos[39000:39000 + len(wmsg)] = wmsg
struct.pack_into("<Q", wdatos, 39064, 0x43484153454f5335)
ancho = chx1(b"CHX1", 39000, len(wcode), len(wdatos), bytes(wcode) + bytes(wdatos))
ancho_clusters = (len(ancho) + 1023) // 1024
assert ancho_clusters == 79, len(ancho)

# M-537: MEGA.CHX supera los techos de M-535 en las dos
# clases: codigo de 300000 bytes (antes maximo 65536) con la
# entrada en el desplazamiento 290000 (pagina RX 70, ud2
# antes) y datos de 300000 bytes (antes maximo 65024) con el
# mensaje en datos+290000 y un magic en datos+290064. La base
# de datos es la pagina tras el codigo redondeado (codigo 74
# paginas): desde la entrada, rip alineado a pagina es la
# pagina 70 de codigo y datos = eso + 4*4096. Escribe el
# mensaje lejano, verifica version 0x000c0085 y el magic,
# escribe y relee datos+290072 y sale 88; fallo sale 99.
mmsg = b"cargador: programa mega ventana 256 paginas en anillo 3\n"
mcode = bytearray(b"\x0f\x0b" * 145000)  # 290000 bytes de ud2
mfix = []
def memit(*bs):
    mcode.extend(bs)
def mjne():
    memit(0x75, 0); mfix.append(len(mcode) - 1)
memit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
memit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096 (pagina 70 codigo)
memit(0x48, 0x8d, 0xb8); mcode.extend(struct.pack("<I", 4 * 4096 + 290000))  # datos+290000
memit(0xbe); mcode.extend(struct.pack("<I", len(mmsg)))
memit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
memit(0x48, 0x39, 0xf0); mjne()
memit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
memit(0x3d, 0x85, 0x00, 0x0c, 0x00); mjne()  # 0x000c0085
memit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
memit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)
memit(0x48, 0x8b, 0x91); mcode.extend(struct.pack("<I", 4 * 4096 + 290064))  # magic
memit(0x49, 0xb8); mcode.extend(struct.pack("<Q", 0x43484153454f5336))
memit(0x4c, 0x39, 0xc2); mjne()
memit(0x4c, 0x89, 0x81); mcode.extend(struct.pack("<I", 4 * 4096 + 290072))
memit(0x4c, 0x39, 0x81); mcode.extend(struct.pack("<I", 4 * 4096 + 290072)); mjne()
memit(0xb8, 4, 0, 0, 0, 0xbf, 88, 0, 0, 0, 0xcd, 0x80)  # salir 88
mfail = len(mcode)
memit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)
memit(0xeb, (mfail - (len(mcode) + 2)) & 0xff)
for pos in mfix:
    mcode[pos] = (mfail - (pos + 1)) & 0xff
mcode.extend(b"\x90" * (300000 - len(mcode)))  # relleno tras el fail, nunca se ejecuta
assert len(mcode) == 300000, len(mcode)
mdatos = bytearray(300000)
mdatos[290000:290000 + len(mmsg)] = mmsg
struct.pack_into("<Q", mdatos, 290064, 0x43484153454f5336)
mega = chx1(b"CHX1", 290000, len(mcode), len(mdatos), bytes(mcode) + bytes(mdatos))
mega_clusters = (len(mega) + 1023) // 1024
assert mega_clusters == 586, len(mega)

# M-538: GIGA.CHX supera los techos de M-537 en las dos
# clases: codigo de 700000 bytes (antes maximo 524288) con
# la entrada en el desplazamiento 690000 (pagina RX 168,
# ud2 antes) y datos de 700000 bytes (antes maximo 523776)
# con el mensaje en datos+690000 y un magic en
# datos+690064. La base de datos es la pagina tras el
# codigo redondeado (codigo 171 paginas): desde la entrada,
# rip alineado a pagina es la pagina 168 y datos = eso +
# 3*4096. Escribe el mensaje lejano, verifica version
# 0x000c0085 y el magic, escribe y relee datos+690072 y
# sale 89; fallo sale 99. Es el sitio de la imagen Go.
gmsg = b"cargador: programa giga ventana 511 paginas en anillo 3\n"
gcode = bytearray(b"\x0f\x0b" * 345000)  # 690000 bytes de ud2
gfix = []
def gemit(*bs):
    gcode.extend(bs)
def gjne():
    gemit(0x75, 0); gfix.append(len(gcode) - 1)
gemit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
gemit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096 (pagina 168 codigo)
gemit(0x48, 0x8d, 0xb8); gcode.extend(struct.pack("<I", 3 * 4096 + 690000))  # datos+690000
gemit(0xbe); gcode.extend(struct.pack("<I", len(gmsg)))
gemit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
gemit(0x48, 0x39, 0xf0); gjne()
gemit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
gemit(0x3d, 0x85, 0x00, 0x0c, 0x00); gjne()  # 0x000c0085
gemit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
gemit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)
gemit(0x48, 0x8b, 0x91); gcode.extend(struct.pack("<I", 3 * 4096 + 690064))  # magic
gemit(0x49, 0xb8); gcode.extend(struct.pack("<Q", 0x43484153454f5337))
gemit(0x4c, 0x39, 0xc2); gjne()
gemit(0x4c, 0x89, 0x81); gcode.extend(struct.pack("<I", 3 * 4096 + 690072))
gemit(0x4c, 0x39, 0x81); gcode.extend(struct.pack("<I", 3 * 4096 + 690072)); gjne()
gemit(0xb8, 4, 0, 0, 0, 0xbf, 89, 0, 0, 0, 0xcd, 0x80)  # salir 89
gfail = len(gcode)
gemit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)
gemit(0xeb, (gfail - (len(gcode) + 2)) & 0xff)
for pos in gfix:
    gcode[pos] = (gfail - (pos + 1)) & 0xff
gcode.extend(b"\x90" * (700000 - len(gcode)))  # relleno tras el fail, nunca se ejecuta
assert len(gcode) == 700000, len(gcode)
gdatos = bytearray(700000)
gdatos[690000:690000 + len(gmsg)] = gmsg
struct.pack_into("<Q", gdatos, 690064, 0x43484153454f5337)
giga = chx1(b"CHX1", 690000, len(gcode), len(gdatos), bytes(gcode) + bytes(gdatos))
giga_clusters = (len(giga) + 1023) // 1024
assert giga_clusters == 1368, len(giga)

# M-528: PROGELF.ELF, ELF64 ET_EXEC x86-64 de verdad con un
# segmento PT_LOAD RX (offset 4096, vaddr 0x400000, memsz 512)
# y uno RW (offset 8192, vaddr 0x401000, filesz 128, memsz
# 256: el BSS de 128 bytes debe nacer en cero). Entrada en
# 0x400010 con ud2 antes. Escribe el mensaje de su segmento
# RW, verifica version 0x000c0085 y el magic de datos+64,
# exige datos+128 (primer qword del BSS) en cero, escribe y
# relee datos+136 y sale 84; cualquier fallo sale 99.
# MALOELF.ELF es el mismo ELF con el segmento RW en flags 7
# (W+X): debe rechazarse limpio con motivo exacto.
emsg = b"cargador: programa ELF desde FAT en anillo 3\n"
ecode = bytearray(b"\x0f\x0b" * 8)
efix = []
def eemit(*bs):
    ecode.extend(bs)
def ejne():
    eemit(0x75, 0); efix.append(len(ecode) - 1)
eemit(0x48, 0x8d, 0x05, 0, 0, 0, 0)        # lea rax,[rip]
eemit(0x48, 0x25, 0x00, 0xf0, 0xff, 0xff)  # and rax,-4096
eemit(0x48, 0x8d, 0xb8, 0x00, 0x10, 0, 0)  # lea rdi,[rax+4096] datos RW
eemit(0xbe); ecode.extend(struct.pack("<I", len(emsg)))
eemit(0xb8, 1, 0, 0, 0, 0xcd, 0x80)        # escribir
eemit(0x48, 0x39, 0xf0); ejne()
eemit(0xb8, 3, 0, 0, 0, 0xcd, 0x80)        # version
eemit(0x3d, 0x85, 0x00, 0x0c, 0x00); ejne()  # 0x000c0085
eemit(0x48, 0x8d, 0x0d, 0, 0, 0, 0)        # lea rcx,[rip]
eemit(0x48, 0x81, 0xe1, 0x00, 0xf0, 0xff, 0xff)
eemit(0x48, 0x8b, 0x91); ecode.extend(struct.pack("<I", 4096 + 64))  # magic
eemit(0x49, 0xb8); ecode.extend(struct.pack("<Q", 0x43484153454f5334))
eemit(0x4c, 0x39, 0xc2); ejne()
eemit(0x48, 0x8b, 0x91); ecode.extend(struct.pack("<I", 4096 + 128))  # BSS
eemit(0x48, 0x85, 0xd2); ejne()            # test rdx,rdx: BSS en cero
eemit(0x4c, 0x89, 0x81); ecode.extend(struct.pack("<I", 4096 + 136))
eemit(0x4c, 0x39, 0x81); ecode.extend(struct.pack("<I", 4096 + 136)); ejne()
eemit(0xb8, 4, 0, 0, 0, 0xbf, 84, 0, 0, 0, 0xcd, 0x80)  # salir 84
efail = len(ecode)
eemit(0xb8, 4, 0, 0, 0, 0xbf, 99, 0, 0, 0, 0xcd, 0x80)
eemit(0xeb, (efail - (len(ecode) + 2)) & 0xff)
for pos in efix:
    ecode[pos] = (efail - (pos + 1)) & 0xff
edatos = bytearray(128)
edatos[0:len(emsg)] = emsg
struct.pack_into("<Q", edatos, 64, 0x43484153454f5334)
def elf64(rw_flags):
    ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\x00" * 8
    ehdr = ident + struct.pack("<HHIQQQIHHHHHH", 2, 62, 1,
                               0x400010, 64, 0, 0, 64, 56, 2, 0, 0, 0)
    phdr_rx = struct.pack("<IIQQQQQQ", 1, 5, 4096, 0x400000,
                          0x400000, len(ecode), 512, 4096)
    phdr_rw = struct.pack("<IIQQQQQQ", 1, rw_flags, 8192, 0x401000,
                          0x401000, len(edatos), 256, 4096)
    img_elf = bytearray(8192 + len(edatos))
    img_elf[0:64] = ehdr
    img_elf[64:120] = phdr_rx
    img_elf[120:176] = phdr_rw
    img_elf[4096:4096 + len(ecode)] = ecode
    img_elf[8192:8192 + len(edatos)] = edatos
    return bytes(img_elf)
progelf = elf64(6)
maloelf = elf64(7)
# M-533: INITELF.ELF compilado con cc en el paso anterior;
# clusters contiguos desde el 150 segun su tamano real.
initelf = open(sys.argv[2], "rb").read()
initelf_clusters = (len(initelf) + 1023) // 1024
assert 0 < initelf_clusters <= 40, len(initelf)
# M-534: INITPIE.ELF compilado con cc en el paso anterior;
# clusters contiguos desde el 170 segun su tamano real.
initpie = open(sys.argv[3], "rb").read()
initpie_clusters = (len(initpie) + 1023) // 1024
assert 0 < initpie_clusters <= 40, len(initpie)
# M-547: GOPIE.ELF en clusters contiguos desde el 2400,
# despues de GIGA.CHX (1000 a 2367).
gopie = open(sys.argv[4], "rb").read()
gopie_clusters = (len(gopie) + 1023) // 1024
assert 0 < gopie_clusters <= 300, len(gopie)
# M-548: AUXV.ELF en clusters contiguos desde el 2700,
# despues de GOPIE.ELF (2400 a 2600).
auxv = open(sys.argv[5], "rb").read()
auxv_clusters = (len(auxv) + 1023) // 1024
assert 0 < auxv_clusters <= 40, len(auxv)
# M-549: SYSCALL.ELF en clusters contiguos desde el 2800,
# despues de AUXV.ELF (2700 a 2740 como maximo).
syscall_elf = open(sys.argv[6], "rb").read()
syscall_clusters = (len(syscall_elf) + 1023) // 1024
assert 0 < syscall_clusters <= 40, len(syscall_elf)
# M-552: TLS.ELF en clusters contiguos desde el 2900,
# despues de SYSCALL.ELF (2800 a 2840 como maximo).
tls_elf = open(sys.argv[7], "rb").read()
tls_clusters = (len(tls_elf) + 1023) // 1024
assert 0 < tls_clusters <= 40, len(tls_elf)
# M-555: MMAP.ELF en clusters contiguos desde el 3000,
# despues de TLS.ELF (2900 a 2940 como maximo).
mmap_elf = open(sys.argv[8], "rb").read()
mmap_clusters = (len(mmap_elf) + 1023) // 1024
assert 0 < mmap_clusters <= 40, len(mmap_elf)
# M-557: FUTEX.ELF en clusters contiguos desde el 3100,
# despues de MMAP.ELF (3000 a 3040 como maximo).
futex_elf = open(sys.argv[9], "rb").read()
futex_clusters = (len(futex_elf) + 1023) // 1024
assert 0 < futex_clusters <= 40, len(futex_elf)
# M-562: RELOJ.ELF en clusters contiguos desde el 3200,
# despues de FUTEX.ELF (3100 a 3140 como maximo).
reloj_elf = open(sys.argv[10], "rb").read()
reloj_clusters = (len(reloj_elf) + 1023) // 1024
assert 0 < reloj_clusters <= 40, len(reloj_elf)
# M-567: AZAR.ELF en clusters contiguos desde el 3300,
# despues de RELOJ.ELF (3200 a 3240 como maximo).
aleatorio_elf = open(sys.argv[11], "rb").read()
aleatorio_clusters = (len(aleatorio_elf) + 1023) // 1024
assert 0 < aleatorio_clusters <= 40, len(aleatorio_elf)
# M-568: HILOS.ELF en clusters contiguos desde el 3400,
# despues de AZAR.ELF (3300 a 3340 como maximo).
hilos_elf = open(sys.argv[12], "rb").read()
hilos_clusters = (len(hilos_elf) + 1023) // 1024
assert 0 < hilos_clusters <= 40, len(hilos_elf)
# M-570: IDENT.ELF en clusters contiguos desde el 3500,
# despues de HILOS.ELF (3400 a 3440 como maximo).
ident_elf = open(sys.argv[13], "rb").read()
ident_clusters = (len(ident_elf) + 1023) // 1024
assert 0 < ident_clusters <= 40, len(ident_elf)
# M-571: AFIN.ELF en clusters contiguos desde el 3600,
# despues de IDENT.ELF (3500 a 3540 como maximo).
afin_elf = open(sys.argv[14], "rb").read()
afin_clusters = (len(afin_elf) + 1023) // 1024
assert 0 < afin_clusters <= 40, len(afin_elf)
# M-572: LIM.ELF en clusters contiguos desde el 3700,
# despues de AFIN.ELF (3600 a 3640 como maximo).
lim_elf = open(sys.argv[15], "rb").read()
lim_clusters = (len(lim_elf) + 1023) // 1024
assert 0 < lim_clusters <= 40, len(lim_elf)
# M-573: SEN.ELF en clusters contiguos desde el 3800,
# despues de LIM.ELF (3700 a 3740 como maximo).
sen_elf = open(sys.argv[16], "rb").read()
sen_clusters = (len(sen_elf) + 1023) // 1024
assert 0 < sen_clusters <= 40, len(sen_elf)
# M-574: MADV.ELF en clusters contiguos desde el 3900,
# despues de SEN.ELF (3800 a 3840 como maximo).
madv_elf = open(sys.argv[17], "rb").read()
madv_clusters = (len(madv_elf) + 1023) // 1024
assert 0 < madv_clusters <= 40, len(madv_elf)
# M-575: FD.ELF en clusters contiguos desde el 4000,
# despues de MADV.ELF (3900 a 3940 como maximo).
fd_elf = open(sys.argv[18], "rb").read()
fd_clusters = (len(fd_elf) + 1023) // 1024
assert 0 < fd_clusters <= 40, len(fd_elf)
# M-576: TUBO.ELF en clusters contiguos desde el 4100,
# despues de FD.ELF (4000 a 4040 como maximo).
tubo_elf = open(sys.argv[19], "rb").read()
tubo_clusters = (len(tubo_elf) + 1023) // 1024
assert 0 < tubo_clusters <= 40, len(tubo_elf)
# M-578: EPOLL.ELF en clusters contiguos desde el 4200,
# despues de TUBO.ELF (4100 a 4140 como maximo).
epoll_elf = open(sys.argv[20], "rb").read()
epoll_clusters = (len(epoll_elf) + 1023) // 1024
assert 0 < epoll_clusters <= 40, len(epoll_elf)
# M-581: EVFD.ELF en clusters contiguos desde el 4300,
# despues de EPOLL.ELF (4200 a 4240 como maximo).
evfd_elf = open(sys.argv[21], "rb").read()
evfd_clusters = (len(evfd_elf) + 1023) // 1024
assert 0 < evfd_clusters <= 40, len(evfd_elf)
# M-583: POLL.ELF en clusters contiguos desde el 4400,
# despues de EVFD.ELF (4300 a 4340 como maximo).
poll_elf = open(sys.argv[22], "rb").read()
poll_clusters = (len(poll_elf) + 1023) // 1024
assert 0 < poll_clusters <= 40, len(poll_elf)
# M-586: SELECT.ELF en clusters contiguos desde el 4500,
# despues de POLL.ELF (4400 a 4440 como maximo).
select_elf = open(sys.argv[23], "rb").read()
select_clusters = (len(select_elf) + 1023) // 1024
assert 0 < select_clusters <= 40, len(select_elf)
# M-588: TIMER.ELF en clusters contiguos desde el 4600,
# despues de SELECT.ELF (4500 a 4540 como maximo).
timer_elf = open(sys.argv[24], "rb").read()
timer_clusters = (len(timer_elf) + 1023) // 1024
assert 0 < timer_clusters <= 40, len(timer_elf)
# M-590: VEC.ELF en clusters contiguos desde el 4700,
# despues de TIMER.ELF (4600 a 4640 como maximo).
vec_elf = open(sys.argv[25], "rb").read()
vec_clusters = (len(vec_elf) + 1023) // 1024
assert 0 < vec_clusters <= 40, len(vec_elf)
# M-591: MEMFD.ELF en clusters contiguos desde el 4800,
# despues de VEC.ELF (4700 a 4740 como maximo).
memfd_elf = open(sys.argv[26], "rb").read()
memfd_clusters = (len(memfd_elf) + 1023) // 1024
assert 0 < memfd_clusters <= 40, len(memfd_elf)
# M-592: STAT.ELF en clusters contiguos desde el 4900,
# despues de MEMFD.ELF (4800 a 4840 como maximo).
stat_elf = open(sys.argv[27], "rb").read()
stat_clusters = (len(stat_elf) + 1023) // 1024
assert 0 < stat_clusters <= 40, len(stat_elf)
# M-593: PREAD.ELF en clusters contiguos desde el 5000,
# despues de STAT.ELF (4900 a 4940 como maximo).
pread_elf = open(sys.argv[28], "rb").read()
pread_clusters = (len(pread_elf) + 1023) // 1024
assert 0 < pread_clusters <= 40, len(pread_elf)
# M-594: PREADV.ELF en clusters contiguos desde el 5100,
# despues de PREAD.ELF (5000 a 5040 como maximo).
preadv_elf = open(sys.argv[29], "rb").read()
preadv_clusters = (len(preadv_elf) + 1023) // 1024
assert 0 < preadv_clusters <= 40, len(preadv_elf)
# M-595: PREADV2.ELF en clusters contiguos desde el 5200,
# despues de PREADV.ELF (5100 a 5140 como maximo).
preadv2_elf = open(sys.argv[30], "rb").read()
preadv2_clusters = (len(preadv2_elf) + 1023) // 1024
assert 0 < preadv2_clusters <= 40, len(preadv2_elf)
# M-596: FTRUNC.ELF en clusters contiguos desde el 5300,
# despues de PREADV2.ELF (5200 a 5240 como maximo).
ftrunc_elf = open(sys.argv[31], "rb").read()
ftrunc_clusters = (len(ftrunc_elf) + 1023) // 1024
assert 0 < ftrunc_clusters <= 40, len(ftrunc_elf)
# M-598: FALLOC.ELF en clusters contiguos desde el 5400,
# despues de FTRUNC.ELF (5300 a 5340 como maximo).
falloc_elf = open(sys.argv[32], "rb").read()
falloc_clusters = (len(falloc_elf) + 1023) // 1024
assert 0 < falloc_clusters <= 40, len(falloc_elf)
# M-599: SYNC.ELF en clusters contiguos desde el 5500,
# despues de FALLOC.ELF (5400 a 5440 como maximo).
sync_elf = open(sys.argv[33], "rb").read()
sync_clusters = (len(sync_elf) + 1023) // 1024
assert 0 < sync_clusters <= 40, len(sync_elf)
# M-601: ACONSE.ELF en clusters contiguos desde el 5600,
# despues de SYNC.ELF (5500 a 5540 como maximo).
aconse_elf = open(sys.argv[34], "rb").read()
aconse_clusters = (len(aconse_elf) + 1023) // 1024
assert 0 < aconse_clusters <= 40, len(aconse_elf)
# M-604: MSYNC.ELF en clusters contiguos desde el 5700,
# despues de ACONSE.ELF (5600 a 5640 como maximo).
msync_elf = open(sys.argv[35], "rb").read()
msync_clusters = (len(msync_elf) + 1023) // 1024
assert 0 < msync_clusters <= 40, len(msync_elf)
# M-606: BRK.ELF en clusters contiguos desde el 5800,
# despues de MSYNC.ELF (5700 a 5740 como maximo).
brk_elf = open(sys.argv[36], "rb").read()
brk_clusters = (len(brk_elf) + 1023) // 1024
assert 0 < brk_clusters <= 40, len(brk_elf)
# M-607: MLOCK.ELF en clusters contiguos desde el 5900,
# despues de BRK.ELF (5800 a 5840 como maximo).
mlock_elf = open(sys.argv[37], "rb").read()
mlock_clusters = (len(mlock_elf) + 1023) // 1024
assert 0 < mlock_clusters <= 40, len(mlock_elf)
# M-608: MREMAP.ELF en clusters contiguos desde el 6000,
# despues de MLOCK.ELF (5900 a 5940 como maximo).
mremap_elf = open(sys.argv[38], "rb").read()
mremap_clusters = (len(mremap_elf) + 1023) // 1024
assert 0 < mremap_clusters <= 40, len(mremap_elf)
# M-609: RUSAGE.ELF en clusters contiguos desde el 6100,
# despues de MREMAP.ELF (6000 a 6040 como maximo).
rusage_elf = open(sys.argv[39], "rb").read()
rusage_clusters = (len(rusage_elf) + 1023) // 1024
assert 0 < rusage_clusters <= 40, len(rusage_elf)
# M-610: GRUPO.ELF en clusters contiguos desde el 6200,
# despues de RUSAGE.ELF (6100 a 6140 como maximo).
grupo_elf = open(sys.argv[40], "rb").read()
grupo_clusters = (len(grupo_elf) + 1023) // 1024
assert 0 < grupo_clusters <= 40, len(grupo_elf)
# M-613: PRIO.ELF en clusters contiguos desde el 6300,
# despues de GRUPO.ELF (6200 a 6240 como maximo).
prio_elf = open(sys.argv[41], "rb").read()
prio_clusters = (len(prio_elf) + 1023) // 1024
assert 0 < prio_clusters <= 40, len(prio_elf)
# M-614: SCHED.ELF en clusters contiguos desde el 6400,
# despues de PRIO.ELF (6300 a 6340 como maximo).
sched_elf = open(sys.argv[42], "rb").read()
sched_clusters = (len(sched_elf) + 1023) // 1024
assert 0 < sched_clusters <= 40, len(sched_elf)
# M-616: NOMBRE.ELF en clusters contiguos desde el 6500,
# despues de SCHED.ELF (6400 a 6440 como maximo).
nombre_elf = open(sys.argv[43], "rb").read()
nombre_clusters = (len(nombre_elf) + 1023) // 1024
assert 0 < nombre_clusters <= 40, len(nombre_elf)
# M-622: UMASK.ELF en clusters contiguos desde el 6600,
# despues de NOMBRE.ELF (6500 a 6540 como maximo).
umask_elf = open(sys.argv[44], "rb").read()
umask_clusters = (len(umask_elf) + 1023) // 1024
assert 0 < umask_clusters <= 40, len(umask_elf)
# M-629: PADRE.ELF en clusters contiguos desde el 6700,
# despues de UMASK.ELF (6600 a 6640 como maximo).
padre_elf = open(sys.argv[45], "rb").read()
padre_clusters = (len(padre_elf) + 1023) // 1024
assert 0 < padre_clusters <= 40, len(padre_elf)
# M-630: RESOL.ELF en clusters contiguos desde el 6800,
# despues de PADRE.ELF (6700 a 6740 como maximo).
resol_elf = open(sys.argv[46], "rb").read()
resol_clusters = (len(resol_elf) + 1023) // 1024
assert 0 < resol_clusters <= 40, len(resol_elf)
# M-631: DORMIR.ELF en clusters contiguos desde el 6900,
# despues de RESOL.ELF (6800 a 6840 como maximo).
dormir_elf = open(sys.argv[47], "rb").read()
dormir_clusters = (len(dormir_elf) + 1023) // 1024
assert 0 < dormir_clusters <= 40, len(dormir_elf)
# M-632: HORA.ELF en clusters contiguos desde el 7000,
# despues de DORMIR.ELF (6900 a 6940 como maximo).
hora_elf = open(sys.argv[48], "rb").read()
hora_clusters = (len(hora_elf) + 1023) // 1024
assert 0 < hora_clusters <= 40, len(hora_elf)
# M-633: GRUPOS.ELF en clusters contiguos desde el 7100,
# despues de HORA.ELF (7000 a 7040 como maximo).
grupos_elf = open(sys.argv[49], "rb").read()
grupos_clusters = (len(grupos_elf) + 1023) // 1024
assert 0 < grupos_clusters <= 40, len(grupos_elf)
# M-634: RESID.ELF en clusters contiguos desde el 7200,
# despues de GRUPOS.ELF (7100 a 7140 como maximo).
resid_elf = open(sys.argv[50], "rb").read()
resid_clusters = (len(resid_elf) + 1023) // 1024
assert 0 < resid_clusters <= 40, len(resid_elf)
# M-635: TIEMPO.ELF en clusters contiguos desde el 7300,
# despues de RESID.ELF (7200 a 7240 como maximo).
tiempo_elf = open(sys.argv[51], "rb").read()
tiempo_clusters = (len(tiempo_elf) + 1023) // 1024
assert 0 < tiempo_clusters <= 40, len(tiempo_elf)
# M-636: CWD.ELF en clusters contiguos desde el 7400,
# despues de TIEMPO.ELF (7300 a 7340 como maximo).
cwd_elf = open(sys.argv[52], "rb").read()
cwd_clusters = (len(cwd_elf) + 1023) // 1024
assert 0 < cwd_clusters <= 40, len(cwd_elf)
# M-637: CHDIR.ELF en clusters contiguos desde el 7500,
# despues de CWD.ELF (7400 a 7440 como maximo).
chdir_elf = open(sys.argv[53], "rb").read()
chdir_clusters = (len(chdir_elf) + 1023) // 1024
assert 0 < chdir_clusters <= 40, len(chdir_elf)
# M-639: ABRIR.ELF en clusters contiguos desde el 7600,
# despues de CHDIR.ELF (7500 a 7540 como maximo).
abrir_elf = open(sys.argv[54], "rb").read()
abrir_clusters = (len(abrir_elf) + 1023) // 1024
assert 0 < abrir_clusters <= 40, len(abrir_elf)
# M-640: LISTA.ELF en clusters contiguos desde el 7700,
# despues de ABRIR.ELF (7600 a 7640 como maximo).
lista_elf = open(sys.argv[55], "rb").read()
lista_clusters = (len(lista_elf) + 1023) // 1024
assert 0 < lista_clusters <= 40, len(lista_elf)
# M-642: ACCESO.ELF en clusters contiguos desde el 7800,
# despues de LISTA.ELF (7700 a 7740 como maximo).
acceso_elf = open(sys.argv[56], "rb").read()
acceso_clusters = (len(acceso_elf) + 1023) // 1024
assert 0 < acceso_clusters <= 40, len(acceso_elf)
# M-643: STATFS.ELF en clusters contiguos desde el 7900,
# despues de ACCESO.ELF (7800 a 7840 como maximo).
statfs_elf = open(sys.argv[57], "rb").read()
statfs_clusters = (len(statfs_elf) + 1023) // 1024
assert 0 < statfs_clusters <= 40, len(statfs_elf)
# M-645: ENLACE.ELF en clusters contiguos desde el 8000,
# despues de STATFS.ELF (7900 a 7940 como maximo).
enlace_elf = open(sys.argv[58], "rb").read()
enlace_clusters = (len(enlace_elf) + 1023) // 1024
assert 0 < enlace_clusters <= 40, len(enlace_elf)
# M-646: CHMOD.ELF en clusters contiguos desde el 8100,
# despues de ENLACE.ELF (8000 a 8040 como maximo).
chmod_elf = open(sys.argv[59], "rb").read()
chmod_clusters = (len(chmod_elf) + 1023) // 1024
assert 0 < chmod_clusters <= 40, len(chmod_elf)
# M-647: CHOWN.ELF en clusters contiguos desde el 8200,
# despues de CHMOD.ELF (8100 a 8140 como maximo).
chown_elf = open(sys.argv[60], "rb").read()
chown_clusters = (len(chown_elf) + 1023) // 1024
assert 0 < chown_clusters <= 14, len(chown_elf)
# M-653: TIEMPOS.ELF en clusters contiguos desde el 8214,
# despues de CHOWN.ELF (8200 a 8213).
tiempos_elf = open(sys.argv[61], "rb").read()
tiempos_clusters = (len(tiempos_elf) + 1023) // 1024
assert 0 < tiempos_clusters <= 40, len(tiempos_elf)
# M-659: TRUNCAR.ELF en clusters contiguos desde el 8254,
# despues de TIEMPOS.ELF (8214 a 8253 como maximo).
truncar_elf = open(sys.argv[62], "rb").read()
truncar_clusters = (len(truncar_elf) + 1023) // 1024
assert 0 < truncar_clusters <= 40, len(truncar_elf)
# M-662: BORRAR.ELF en clusters contiguos desde el 8294,
# despues de TRUNCAR.ELF (8254 a 8293 como maximo).
borrar_elf = open(sys.argv[63], "rb").read()
borrar_clusters = (len(borrar_elf) + 1023) // 1024
assert 0 < borrar_clusters <= 40, len(borrar_elf)
# M-663: CREAR.ELF en clusters contiguos desde el 8334,
# despues de BORRAR.ELF (8294 a 8333 como maximo).
crear_elf = open(sys.argv[64], "rb").read()
crear_clusters = (len(crear_elf) + 1023) // 1024
assert 0 < crear_clusters <= 40, len(crear_elf)
# M-666: RENOMBR.ELF en clusters contiguos desde el 8374,
# despues de CREAR.ELF (8334 a 8373 como maximo).
renombr_elf = open(sys.argv[65], "rb").read()
renombr_clusters = (len(renombr_elf) + 1023) // 1024
assert 0 < renombr_clusters <= 40, len(renombr_elf)
# M-668: SIMBOL.ELF en clusters contiguos desde el 8414,
# despues de RENOMBR.ELF (8374 a 8413 como maximo).
simbol_elf = open(sys.argv[66], "rb").read()
simbol_clusters = (len(simbol_elf) + 1023) // 1024
assert 0 < simbol_clusters <= 40, len(simbol_elf)
# M-669: DURO.ELF en clusters contiguos desde el 8454,
# despues de SIMBOL.ELF (8414 a 8453 como maximo).
duro_elf = open(sys.argv[67], "rb").read()
duro_clusters = (len(duro_elf) + 1023) // 1024
assert 0 < duro_clusters <= 40, len(duro_elf)
# M-671: NODO.ELF en clusters contiguos desde el 8494,
# despues de DURO.ELF (8454 a 8493 como maximo).
nodo_elf = open(sys.argv[68], "rb").read()
nodo_clusters = (len(nodo_elf) + 1023) // 1024
assert 0 < nodo_clusters <= 40, len(nodo_elf)
# M-672: CREAT.ELF en clusters contiguos desde el 8534,
# despues de NODO.ELF (8494 a 8533 como maximo).
creat_elf = open(sys.argv[69], "rb").read()
creat_clusters = (len(creat_elf) + 1023) // 1024
assert 0 < creat_clusters <= 40, len(creat_elf)
# M-674: STATR.ELF en clusters contiguos desde el 8574,
# despues de CREAT.ELF (8534 a 8573 como maximo).
statr_elf = open(sys.argv[70], "rb").read()
statr_clusters = (len(statr_elf) + 1023) // 1024
assert 0 < statr_clusters <= 40, len(statr_elf)
# M-675: UTIME.ELF en clusters contiguos desde el 8614,
# despues de STATR.ELF (8574 a 8613 como maximo).
utime_elf = open(sys.argv[71], "rb").read()
utime_clusters = (len(utime_elf) + 1023) // 1024
assert 0 < utime_clusters <= 40, len(utime_elf)
# M-676: DENTS.ELF en clusters contiguos desde el 8654,
# despues de UTIME.ELF (8614 a 8653 como maximo).
dents_elf = open(sys.argv[72], "rb").read()
dents_clusters = (len(dents_elf) + 1023) // 1024
assert 0 < dents_clusters <= 40, len(dents_elf)
# M-679: PERSONA.ELF en clusters contiguos desde el 8694,
# despues de DENTS.ELF (8654 a 8693 como maximo).
persona_elf = open(sys.argv[73], "rb").read()
persona_clusters = (len(persona_elf) + 1023) // 1024
assert 0 < persona_clusters <= 40, len(persona_elf)
malo = chx1(b"XXXX", 0, 16, 0, b"\x0f\x0b" * 8)
grande = chx1(b"CHX1", 0, 1179648, 0, b"\x0f\x0b" * 8)  # M-538: 589824 ya cabe; sobredimensionado es >1048576
for f in range(nfats):
    base = (reservados + f * spf) * bps
    for cluster, valor in ((0, 0xFFF8), (1, 0xFFFF), (2, 5), (3, 0xFFFF),
                           (5, 0xFFFF), (10, 0xFFFF), (12, 15), (15, 0xFFFF),
                           (11, 0xFFFF), (16, 17), (17, 18), (18, 0xFFFF),
                           *[(100 + i, 101 + i) for i in range(26)],
                           (126, 0xFFFF),
                           *[(130 + i, 131 + i) for i in range(8)],
                           (138, 0xFFFF),
                           *[(140 + i, 141 + i) for i in range(8)],
                           (148, 0xFFFF),
                           *[(150 + i, 151 + i)
                             for i in range(initelf_clusters - 1)],
                           (150 + initelf_clusters - 1, 0xFFFF),
                           *[(170 + i, 171 + i)
                             for i in range(initpie_clusters - 1)],
                           (170 + initpie_clusters - 1, 0xFFFF),
                           *[(200 + i, 201 + i)
                             for i in range(ancho_clusters - 1)],
                           (200 + ancho_clusters - 1, 0xFFFF),
                           *[(300 + i, 301 + i)
                             for i in range(mega_clusters - 1)],
                           (300 + mega_clusters - 1, 0xFFFF),
                           *[(1000 + i, 1001 + i)
                             for i in range(giga_clusters - 1)],
                           (1000 + giga_clusters - 1, 0xFFFF),
                           *[(2400 + i, 2401 + i)
                             for i in range(gopie_clusters - 1)],
                           (2400 + gopie_clusters - 1, 0xFFFF),
                           *[(2700 + i, 2701 + i)
                             for i in range(auxv_clusters - 1)],
                           (2700 + auxv_clusters - 1, 0xFFFF),
                           *[(2800 + i, 2801 + i)
                             for i in range(syscall_clusters - 1)],
                           (2800 + syscall_clusters - 1, 0xFFFF),
                           *[(2900 + i, 2901 + i)
                             for i in range(tls_clusters - 1)],
                           (2900 + tls_clusters - 1, 0xFFFF),
                           *[(3000 + i, 3001 + i)
                             for i in range(mmap_clusters - 1)],
                           (3000 + mmap_clusters - 1, 0xFFFF),
                           *[(3100 + i, 3101 + i)
                             for i in range(futex_clusters - 1)],
                           (3100 + futex_clusters - 1, 0xFFFF),
                           *[(3200 + i, 3201 + i)
                             for i in range(reloj_clusters - 1)],
                           (3200 + reloj_clusters - 1, 0xFFFF),
                           *[(3300 + i, 3301 + i)
                             for i in range(aleatorio_clusters - 1)],
                           (3300 + aleatorio_clusters - 1, 0xFFFF),
                           *[(3400 + i, 3401 + i)
                             for i in range(hilos_clusters - 1)],
                           (3400 + hilos_clusters - 1, 0xFFFF),
                           *[(3500 + i, 3501 + i)
                             for i in range(ident_clusters - 1)],
                           (3500 + ident_clusters - 1, 0xFFFF),
                           *[(3600 + i, 3601 + i)
                             for i in range(afin_clusters - 1)],
                           (3600 + afin_clusters - 1, 0xFFFF),
                           *[(3700 + i, 3701 + i)
                             for i in range(lim_clusters - 1)],
                           (3700 + lim_clusters - 1, 0xFFFF),
                           *[(3800 + i, 3801 + i)
                             for i in range(sen_clusters - 1)],
                           (3800 + sen_clusters - 1, 0xFFFF),
                           *[(3900 + i, 3901 + i)
                             for i in range(madv_clusters - 1)],
                           (3900 + madv_clusters - 1, 0xFFFF),
                           *[(4000 + i, 4001 + i)
                             for i in range(fd_clusters - 1)],
                           (4000 + fd_clusters - 1, 0xFFFF),
                           *[(4100 + i, 4101 + i)
                             for i in range(tubo_clusters - 1)],
                           (4100 + tubo_clusters - 1, 0xFFFF),
                           *[(4200 + i, 4201 + i)
                             for i in range(epoll_clusters - 1)],
                           (4200 + epoll_clusters - 1, 0xFFFF),
                           *[(4300 + i, 4301 + i)
                             for i in range(evfd_clusters - 1)],
                           (4300 + evfd_clusters - 1, 0xFFFF),
                           *[(4400 + i, 4401 + i)
                             for i in range(poll_clusters - 1)],
                           (4400 + poll_clusters - 1, 0xFFFF),
                           *[(4500 + i, 4501 + i)
                             for i in range(select_clusters - 1)],
                           (4500 + select_clusters - 1, 0xFFFF),
                           *[(4600 + i, 4601 + i)
                             for i in range(timer_clusters - 1)],
                           (4600 + timer_clusters - 1, 0xFFFF),
                           *[(4700 + i, 4701 + i)
                             for i in range(vec_clusters - 1)],
                           (4700 + vec_clusters - 1, 0xFFFF),
                           *[(4800 + i, 4801 + i)
                             for i in range(memfd_clusters - 1)],
                           (4800 + memfd_clusters - 1, 0xFFFF),
                           *[(4900 + i, 4901 + i)
                             for i in range(stat_clusters - 1)],
                           (4900 + stat_clusters - 1, 0xFFFF),
                           *[(5000 + i, 5001 + i)
                             for i in range(pread_clusters - 1)],
                           (5000 + pread_clusters - 1, 0xFFFF),
                           *[(5100 + i, 5101 + i)
                             for i in range(preadv_clusters - 1)],
                           (5100 + preadv_clusters - 1, 0xFFFF),
                           *[(5200 + i, 5201 + i)
                             for i in range(preadv2_clusters - 1)],
                           (5200 + preadv2_clusters - 1, 0xFFFF),
                           *[(5300 + i, 5301 + i)
                             for i in range(ftrunc_clusters - 1)],
                           (5300 + ftrunc_clusters - 1, 0xFFFF),
                           *[(5400 + i, 5401 + i)
                             for i in range(falloc_clusters - 1)],
                           (5400 + falloc_clusters - 1, 0xFFFF),
                           *[(5500 + i, 5501 + i)
                             for i in range(sync_clusters - 1)],
                           (5500 + sync_clusters - 1, 0xFFFF),
                           *[(5600 + i, 5601 + i)
                             for i in range(aconse_clusters - 1)],
                           (5600 + aconse_clusters - 1, 0xFFFF),
                           *[(5700 + i, 5701 + i)
                             for i in range(msync_clusters - 1)],
                           (5700 + msync_clusters - 1, 0xFFFF),
                           *[(5800 + i, 5801 + i)
                             for i in range(brk_clusters - 1)],
                           (5800 + brk_clusters - 1, 0xFFFF),
                           *[(5900 + i, 5901 + i)
                             for i in range(mlock_clusters - 1)],
                           (5900 + mlock_clusters - 1, 0xFFFF),
                           *[(6000 + i, 6001 + i)
                             for i in range(mremap_clusters - 1)],
                           (6000 + mremap_clusters - 1, 0xFFFF),
                           *[(6100 + i, 6101 + i)
                             for i in range(rusage_clusters - 1)],
                           (6100 + rusage_clusters - 1, 0xFFFF),
                           *[(6200 + i, 6201 + i)
                             for i in range(grupo_clusters - 1)],
                           (6200 + grupo_clusters - 1, 0xFFFF),
                           *[(6300 + i, 6301 + i)
                             for i in range(prio_clusters - 1)],
                           (6300 + prio_clusters - 1, 0xFFFF),
                           *[(6400 + i, 6401 + i)
                             for i in range(sched_clusters - 1)],
                           (6400 + sched_clusters - 1, 0xFFFF),
                           *[(6500 + i, 6501 + i)
                             for i in range(nombre_clusters - 1)],
                           (6500 + nombre_clusters - 1, 0xFFFF),
                           *[(6600 + i, 6601 + i)
                             for i in range(umask_clusters - 1)],
                           (6600 + umask_clusters - 1, 0xFFFF),
                           *[(6700 + i, 6701 + i)
                             for i in range(padre_clusters - 1)],
                           (6700 + padre_clusters - 1, 0xFFFF),
                           *[(6800 + i, 6801 + i)
                             for i in range(resol_clusters - 1)],
                           (6800 + resol_clusters - 1, 0xFFFF),
                           *[(6900 + i, 6901 + i)
                             for i in range(dormir_clusters - 1)],
                           (6900 + dormir_clusters - 1, 0xFFFF),
                           *[(7000 + i, 7001 + i)
                             for i in range(hora_clusters - 1)],
                           (7000 + hora_clusters - 1, 0xFFFF),
                           *[(7100 + i, 7101 + i)
                             for i in range(grupos_clusters - 1)],
                           (7100 + grupos_clusters - 1, 0xFFFF),
                           *[(7200 + i, 7201 + i)
                             for i in range(resid_clusters - 1)],
                           (7200 + resid_clusters - 1, 0xFFFF),
                           *[(7300 + i, 7301 + i)
                             for i in range(tiempo_clusters - 1)],
                           (7300 + tiempo_clusters - 1, 0xFFFF),
                           *[(7400 + i, 7401 + i)
                             for i in range(cwd_clusters - 1)],
                           (7400 + cwd_clusters - 1, 0xFFFF),
                           *[(7500 + i, 7501 + i)
                             for i in range(chdir_clusters - 1)],
                           (7500 + chdir_clusters - 1, 0xFFFF),
                           *[(7600 + i, 7601 + i)
                             for i in range(abrir_clusters - 1)],
                           (7600 + abrir_clusters - 1, 0xFFFF),
                           *[(7700 + i, 7701 + i)
                             for i in range(lista_clusters - 1)],
                           (7700 + lista_clusters - 1, 0xFFFF),
                           *[(7800 + i, 7801 + i)
                             for i in range(acceso_clusters - 1)],
                           (7800 + acceso_clusters - 1, 0xFFFF),
                           *[(7900 + i, 7901 + i)
                             for i in range(statfs_clusters - 1)],
                           (7900 + statfs_clusters - 1, 0xFFFF),
                           *[(8000 + i, 8001 + i)
                             for i in range(enlace_clusters - 1)],
                           (8000 + enlace_clusters - 1, 0xFFFF),
                           *[(8100 + i, 8101 + i)
                             for i in range(chmod_clusters - 1)],
                           (8100 + chmod_clusters - 1, 0xFFFF),
                           *[(8200 + i, 8201 + i)
                             for i in range(chown_clusters - 1)],
                           (8200 + chown_clusters - 1, 0xFFFF),
                           *[(8214 + i, 8215 + i)
                             for i in range(tiempos_clusters - 1)],
                           (8214 + tiempos_clusters - 1, 0xFFFF),
                           *[(8254 + i, 8255 + i)
                             for i in range(truncar_clusters - 1)],
                           (8254 + truncar_clusters - 1, 0xFFFF),
                           *[(8294 + i, 8295 + i)
                             for i in range(borrar_clusters - 1)],
                           (8294 + borrar_clusters - 1, 0xFFFF),
                           *[(8334 + i, 8335 + i)
                             for i in range(crear_clusters - 1)],
                           (8334 + crear_clusters - 1, 0xFFFF),
                           *[(8374 + i, 8375 + i)
                             for i in range(renombr_clusters - 1)],
                           (8374 + renombr_clusters - 1, 0xFFFF),
                           *[(8414 + i, 8415 + i)
                             for i in range(simbol_clusters - 1)],
                           (8414 + simbol_clusters - 1, 0xFFFF),
                           *[(8454 + i, 8455 + i)
                             for i in range(duro_clusters - 1)],
                           (8454 + duro_clusters - 1, 0xFFFF),
                           *[(8494 + i, 8495 + i)
                             for i in range(nodo_clusters - 1)],
                           (8494 + nodo_clusters - 1, 0xFFFF),
                           *[(8534 + i, 8535 + i)
                             for i in range(creat_clusters - 1)],
                           (8534 + creat_clusters - 1, 0xFFFF),
                           *[(8574 + i, 8575 + i)
                             for i in range(statr_clusters - 1)],
                           (8574 + statr_clusters - 1, 0xFFFF),
                           *[(8614 + i, 8615 + i)
                             for i in range(utime_clusters - 1)],
                           (8614 + utime_clusters - 1, 0xFFFF),
                           *[(8654 + i, 8655 + i)
                             for i in range(dents_clusters - 1)],
                           (8654 + dents_clusters - 1, 0xFFFF),
                           *[(8694 + i, 8695 + i)
                             for i in range(persona_clusters - 1)],
                           (8694 + persona_clusters - 1, 0xFFFF)):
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
entrada(raiz + 96, b"PROG    CHX", 0x20, 12, len(prog))
entrada(raiz + 128, b"MALO    CHX", 0x20, 10, len(malo))
entrada(raiz + 160, b"GRANDE  CHX", 0x20, 11, len(grande))
entrada(raiz + 192, b"INIT    CHX", 0x20, 16, len(init))
entrada(raiz + 224, b"AMPLIO  CHX", 0x20, 100, len(amplio))
entrada(raiz + 256, b"PROGELF ELF", 0x20, 130, len(progelf))
entrada(raiz + 288, b"MALOELF ELF", 0x20, 140, len(maloelf))
entrada(raiz + 320, b"INITELF ELF", 0x20, 150, len(initelf))
entrada(raiz + 352, b"INITPIE ELF", 0x20, 170, len(initpie))
entrada(raiz + 384, b"ANCHO   CHX", 0x20, 200, len(ancho))
entrada(raiz + 416, b"MEGA    CHX", 0x20, 300, len(mega))
entrada(raiz + 448, b"GIGA    CHX", 0x20, 1000, len(giga))
entrada(raiz + 480, b"GOPIE   ELF", 0x20, 2400, len(gopie))
entrada(raiz + 512, b"AUXV    ELF", 0x20, 2700, len(auxv))
entrada(raiz + 544, b"SYSCALL ELF", 0x20, 2800, len(syscall_elf))
entrada(raiz + 576, b"TLS     ELF", 0x20, 2900, len(tls_elf))
entrada(raiz + 608, b"MMAP    ELF", 0x20, 3000, len(mmap_elf))
entrada(raiz + 640, b"FUTEX   ELF", 0x20, 3100, len(futex_elf))
entrada(raiz + 672, b"RELOJ   ELF", 0x20, 3200, len(reloj_elf))
entrada(raiz + 704, b"AZAR    ELF", 0x20, 3300, len(aleatorio_elf))
entrada(raiz + 736, b"HILOS   ELF", 0x20, 3400, len(hilos_elf))
entrada(raiz + 768, b"IDENT   ELF", 0x20, 3500, len(ident_elf))
entrada(raiz + 800, b"AFIN    ELF", 0x20, 3600, len(afin_elf))
entrada(raiz + 832, b"LIM     ELF", 0x20, 3700, len(lim_elf))
entrada(raiz + 864, b"SEN     ELF", 0x20, 3800, len(sen_elf))
entrada(raiz + 896, b"MADV    ELF", 0x20, 3900, len(madv_elf))
entrada(raiz + 928, b"FD      ELF", 0x20, 4000, len(fd_elf))
entrada(raiz + 960, b"TUBO    ELF", 0x20, 4100, len(tubo_elf))
entrada(raiz + 992, b"EPOLL   ELF", 0x20, 4200, len(epoll_elf))
entrada(raiz + 1024, b"EVFD    ELF", 0x20, 4300, len(evfd_elf))
entrada(raiz + 1056, b"POLL    ELF", 0x20, 4400, len(poll_elf))
entrada(raiz + 1088, b"SELECT  ELF", 0x20, 4500, len(select_elf))
entrada(raiz + 1120, b"TIMER   ELF", 0x20, 4600, len(timer_elf))
entrada(raiz + 1152, b"VEC     ELF", 0x20, 4700, len(vec_elf))
entrada(raiz + 1184, b"MEMFD   ELF", 0x20, 4800, len(memfd_elf))
entrada(raiz + 1216, b"STAT    ELF", 0x20, 4900, len(stat_elf))
entrada(raiz + 1248, b"PREAD   ELF", 0x20, 5000, len(pread_elf))
entrada(raiz + 1280, b"PREADV  ELF", 0x20, 5100, len(preadv_elf))
entrada(raiz + 1312, b"PREADV2 ELF", 0x20, 5200, len(preadv2_elf))
entrada(raiz + 1344, b"FTRUNC  ELF", 0x20, 5300, len(ftrunc_elf))
entrada(raiz + 1376, b"FALLOC  ELF", 0x20, 5400, len(falloc_elf))
entrada(raiz + 1408, b"SYNC    ELF", 0x20, 5500, len(sync_elf))
entrada(raiz + 1440, b"ACONSE  ELF", 0x20, 5600, len(aconse_elf))
entrada(raiz + 1472, b"MSYNC   ELF", 0x20, 5700, len(msync_elf))
entrada(raiz + 1504, b"BRK     ELF", 0x20, 5800, len(brk_elf))
entrada(raiz + 1536, b"MLOCK   ELF", 0x20, 5900, len(mlock_elf))
entrada(raiz + 1568, b"MREMAP  ELF", 0x20, 6000, len(mremap_elf))
entrada(raiz + 1600, b"RUSAGE  ELF", 0x20, 6100, len(rusage_elf))
entrada(raiz + 1632, b"GRUPO   ELF", 0x20, 6200, len(grupo_elf))
entrada(raiz + 1664, b"PRIO    ELF", 0x20, 6300, len(prio_elf))
entrada(raiz + 1696, b"SCHED   ELF", 0x20, 6400, len(sched_elf))
entrada(raiz + 1728, b"NOMBRE  ELF", 0x20, 6500, len(nombre_elf))
entrada(raiz + 1760, b"UMASK   ELF", 0x20, 6600, len(umask_elf))
entrada(raiz + 1792, b"PADRE   ELF", 0x20, 6700, len(padre_elf))
entrada(raiz + 1824, b"RESOL   ELF", 0x20, 6800, len(resol_elf))
entrada(raiz + 1856, b"DORMIR  ELF", 0x20, 6900, len(dormir_elf))
entrada(raiz + 1888, b"HORA    ELF", 0x20, 7000, len(hora_elf))
entrada(raiz + 1920, b"GRUPOS  ELF", 0x20, 7100, len(grupos_elf))
entrada(raiz + 1952, b"RESID   ELF", 0x20, 7200, len(resid_elf))
entrada(raiz + 1984, b"TIEMPO  ELF", 0x20, 7300, len(tiempo_elf))
entrada(raiz + 2016, b"CWD     ELF", 0x20, 7400, len(cwd_elf))
entrada(raiz + 2048, b"CHDIR   ELF", 0x20, 7500, len(chdir_elf))
entrada(raiz + 2080, b"ABRIR   ELF", 0x20, 7600, len(abrir_elf))
entrada(raiz + 2112, b"LISTA   ELF", 0x20, 7700, len(lista_elf))
entrada(raiz + 2144, b"ACCESO  ELF", 0x20, 7800, len(acceso_elf))
entrada(raiz + 2176, b"STATFS  ELF", 0x20, 7900, len(statfs_elf))
entrada(raiz + 2208, b"ENLACE  ELF", 0x20, 8000, len(enlace_elf))
entrada(raiz + 2240, b"CHMOD   ELF", 0x20, 8100, len(chmod_elf))
entrada(raiz + 2272, b"CHOWN   ELF", 0x20, 8200, len(chown_elf))
entrada(raiz + 2304, b"TIEMPOS ELF", 0x20, 8214, len(tiempos_elf))
entrada(raiz + 2336, b"TRUNCAR ELF", 0x20, 8254, len(truncar_elf))
entrada(raiz + 2368, b"BORRAR  ELF", 0x20, 8294, len(borrar_elf))
entrada(raiz + 2400, b"CREAR   ELF", 0x20, 8334, len(crear_elf))
entrada(raiz + 2432, b"RENOMBR ELF", 0x20, 8374, len(renombr_elf))
entrada(raiz + 2464, b"SIMBOL  ELF", 0x20, 8414, len(simbol_elf))
entrada(raiz + 2496, b"DURO    ELF", 0x20, 8454, len(duro_elf))
entrada(raiz + 2528, b"NODO    ELF", 0x20, 8494, len(nodo_elf))
entrada(raiz + 2560, b"CREAT   ELF", 0x20, 8534, len(creat_elf))
entrada(raiz + 2592, b"STATR   ELF", 0x20, 8574, len(statr_elf))
entrada(raiz + 2624, b"UTIME   ELF", 0x20, 8614, len(utime_elf))
entrada(raiz + 2656, b"DENTS   ELF", 0x20, 8654, len(dents_elf))
entrada(raiz + 2688, b"PERSONA ELF", 0x20, 8694, len(persona_elf))
def sector_cluster(c):
    return (datos_start + (c - 2) * spc) * bps
img[sector_cluster(2):sector_cluster(2) + 1024] = hola[:1024]
img[sector_cluster(5):sector_cluster(5) + 476] = hola[1024:]
img[sector_cluster(3):sector_cluster(3) + len(leeme)] = leeme
img[sector_cluster(12):sector_cluster(12) + 1024] = prog[:1024]
img[sector_cluster(15):sector_cluster(15) + len(prog) - 1024] = prog[1024:]
img[sector_cluster(10):sector_cluster(10) + len(malo)] = malo
img[sector_cluster(11):sector_cluster(11) + len(grande)] = grande
for i, cluster in enumerate((16, 17, 18)):
    trozo = init[i * 1024:(i + 1) * 1024]
    img[sector_cluster(cluster):sector_cluster(cluster) + len(trozo)] = trozo
for i in range(27):
    trozo = amplio[i * 1024:(i + 1) * 1024]
    img[sector_cluster(100 + i):sector_cluster(100 + i) + len(trozo)] = trozo
for i in range(9):
    trozo = progelf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(130 + i):sector_cluster(130 + i) + len(trozo)] = trozo
    trozo = maloelf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(140 + i):sector_cluster(140 + i) + len(trozo)] = trozo
for i in range(initelf_clusters):
    trozo = initelf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(150 + i):sector_cluster(150 + i) + len(trozo)] = trozo
for i in range(initpie_clusters):
    trozo = initpie[i * 1024:(i + 1) * 1024]
    img[sector_cluster(170 + i):sector_cluster(170 + i) + len(trozo)] = trozo
for i in range(ancho_clusters):
    trozo = ancho[i * 1024:(i + 1) * 1024]
    img[sector_cluster(200 + i):sector_cluster(200 + i) + len(trozo)] = trozo
for i in range(mega_clusters):
    trozo = mega[i * 1024:(i + 1) * 1024]
    img[sector_cluster(300 + i):sector_cluster(300 + i) + len(trozo)] = trozo
for i in range(giga_clusters):
    trozo = giga[i * 1024:(i + 1) * 1024]
    img[sector_cluster(1000 + i):sector_cluster(1000 + i) + len(trozo)] = trozo
for i in range(gopie_clusters):
    trozo = gopie[i * 1024:(i + 1) * 1024]
    img[sector_cluster(2400 + i):sector_cluster(2400 + i) + len(trozo)] = trozo
for i in range(auxv_clusters):
    trozo = auxv[i * 1024:(i + 1) * 1024]
    img[sector_cluster(2700 + i):sector_cluster(2700 + i) + len(trozo)] = trozo
for i in range(syscall_clusters):
    trozo = syscall_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(2800 + i):sector_cluster(2800 + i) + len(trozo)] = trozo
for i in range(tls_clusters):
    trozo = tls_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(2900 + i):sector_cluster(2900 + i) + len(trozo)] = trozo
for i in range(mmap_clusters):
    trozo = mmap_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3000 + i):sector_cluster(3000 + i) + len(trozo)] = trozo
for i in range(futex_clusters):
    trozo = futex_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3100 + i):sector_cluster(3100 + i) + len(trozo)] = trozo
for i in range(reloj_clusters):
    trozo = reloj_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3200 + i):sector_cluster(3200 + i) + len(trozo)] = trozo
for i in range(aleatorio_clusters):
    trozo = aleatorio_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3300 + i):sector_cluster(3300 + i) + len(trozo)] = trozo
for i in range(hilos_clusters):
    trozo = hilos_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3400 + i):sector_cluster(3400 + i) + len(trozo)] = trozo
for i in range(ident_clusters):
    trozo = ident_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3500 + i):sector_cluster(3500 + i) + len(trozo)] = trozo
for i in range(afin_clusters):
    trozo = afin_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3600 + i):sector_cluster(3600 + i) + len(trozo)] = trozo
for i in range(lim_clusters):
    trozo = lim_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3700 + i):sector_cluster(3700 + i) + len(trozo)] = trozo
for i in range(sen_clusters):
    trozo = sen_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3800 + i):sector_cluster(3800 + i) + len(trozo)] = trozo
for i in range(madv_clusters):
    trozo = madv_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(3900 + i):sector_cluster(3900 + i) + len(trozo)] = trozo
for i in range(fd_clusters):
    trozo = fd_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4000 + i):sector_cluster(4000 + i) + len(trozo)] = trozo
for i in range(tubo_clusters):
    trozo = tubo_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4100 + i):sector_cluster(4100 + i) + len(trozo)] = trozo
for i in range(epoll_clusters):
    trozo = epoll_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4200 + i):sector_cluster(4200 + i) + len(trozo)] = trozo
for i in range(evfd_clusters):
    trozo = evfd_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4300 + i):sector_cluster(4300 + i) + len(trozo)] = trozo
for i in range(poll_clusters):
    trozo = poll_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4400 + i):sector_cluster(4400 + i) + len(trozo)] = trozo
for i in range(select_clusters):
    trozo = select_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4500 + i):sector_cluster(4500 + i) + len(trozo)] = trozo
for i in range(timer_clusters):
    trozo = timer_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4600 + i):sector_cluster(4600 + i) + len(trozo)] = trozo
for i in range(vec_clusters):
    trozo = vec_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4700 + i):sector_cluster(4700 + i) + len(trozo)] = trozo
for i in range(memfd_clusters):
    trozo = memfd_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4800 + i):sector_cluster(4800 + i) + len(trozo)] = trozo
for i in range(stat_clusters):
    trozo = stat_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(4900 + i):sector_cluster(4900 + i) + len(trozo)] = trozo
for i in range(pread_clusters):
    trozo = pread_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5000 + i):sector_cluster(5000 + i) + len(trozo)] = trozo
for i in range(preadv_clusters):
    trozo = preadv_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5100 + i):sector_cluster(5100 + i) + len(trozo)] = trozo
for i in range(preadv2_clusters):
    trozo = preadv2_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5200 + i):sector_cluster(5200 + i) + len(trozo)] = trozo
for i in range(ftrunc_clusters):
    trozo = ftrunc_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5300 + i):sector_cluster(5300 + i) + len(trozo)] = trozo
for i in range(falloc_clusters):
    trozo = falloc_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5400 + i):sector_cluster(5400 + i) + len(trozo)] = trozo
for i in range(sync_clusters):
    trozo = sync_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5500 + i):sector_cluster(5500 + i) + len(trozo)] = trozo
for i in range(aconse_clusters):
    trozo = aconse_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5600 + i):sector_cluster(5600 + i) + len(trozo)] = trozo
for i in range(msync_clusters):
    trozo = msync_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5700 + i):sector_cluster(5700 + i) + len(trozo)] = trozo
for i in range(brk_clusters):
    trozo = brk_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5800 + i):sector_cluster(5800 + i) + len(trozo)] = trozo
for i in range(mlock_clusters):
    trozo = mlock_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(5900 + i):sector_cluster(5900 + i) + len(trozo)] = trozo
for i in range(mremap_clusters):
    trozo = mremap_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6000 + i):sector_cluster(6000 + i) + len(trozo)] = trozo
for i in range(rusage_clusters):
    trozo = rusage_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6100 + i):sector_cluster(6100 + i) + len(trozo)] = trozo
for i in range(grupo_clusters):
    trozo = grupo_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6200 + i):sector_cluster(6200 + i) + len(trozo)] = trozo
for i in range(prio_clusters):
    trozo = prio_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6300 + i):sector_cluster(6300 + i) + len(trozo)] = trozo
for i in range(sched_clusters):
    trozo = sched_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6400 + i):sector_cluster(6400 + i) + len(trozo)] = trozo
for i in range(nombre_clusters):
    trozo = nombre_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6500 + i):sector_cluster(6500 + i) + len(trozo)] = trozo
for i in range(umask_clusters):
    trozo = umask_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6600 + i):sector_cluster(6600 + i) + len(trozo)] = trozo
for i in range(padre_clusters):
    trozo = padre_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6700 + i):sector_cluster(6700 + i) + len(trozo)] = trozo
for i in range(resol_clusters):
    trozo = resol_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6800 + i):sector_cluster(6800 + i) + len(trozo)] = trozo
for i in range(dormir_clusters):
    trozo = dormir_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(6900 + i):sector_cluster(6900 + i) + len(trozo)] = trozo
for i in range(hora_clusters):
    trozo = hora_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7000 + i):sector_cluster(7000 + i) + len(trozo)] = trozo
for i in range(grupos_clusters):
    trozo = grupos_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7100 + i):sector_cluster(7100 + i) + len(trozo)] = trozo
for i in range(resid_clusters):
    trozo = resid_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7200 + i):sector_cluster(7200 + i) + len(trozo)] = trozo
for i in range(tiempo_clusters):
    trozo = tiempo_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7300 + i):sector_cluster(7300 + i) + len(trozo)] = trozo
for i in range(cwd_clusters):
    trozo = cwd_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7400 + i):sector_cluster(7400 + i) + len(trozo)] = trozo
for i in range(chdir_clusters):
    trozo = chdir_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7500 + i):sector_cluster(7500 + i) + len(trozo)] = trozo
for i in range(abrir_clusters):
    trozo = abrir_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7600 + i):sector_cluster(7600 + i) + len(trozo)] = trozo
for i in range(lista_clusters):
    trozo = lista_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7700 + i):sector_cluster(7700 + i) + len(trozo)] = trozo
for i in range(acceso_clusters):
    trozo = acceso_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7800 + i):sector_cluster(7800 + i) + len(trozo)] = trozo
for i in range(statfs_clusters):
    trozo = statfs_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(7900 + i):sector_cluster(7900 + i) + len(trozo)] = trozo
for i in range(enlace_clusters):
    trozo = enlace_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8000 + i):sector_cluster(8000 + i) + len(trozo)] = trozo
for i in range(chmod_clusters):
    trozo = chmod_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8100 + i):sector_cluster(8100 + i) + len(trozo)] = trozo
for i in range(chown_clusters):
    trozo = chown_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8200 + i):sector_cluster(8200 + i) + len(trozo)] = trozo
for i in range(tiempos_clusters):
    trozo = tiempos_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8214 + i):sector_cluster(8214 + i) + len(trozo)] = trozo
for i in range(truncar_clusters):
    trozo = truncar_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8254 + i):sector_cluster(8254 + i) + len(trozo)] = trozo
for i in range(borrar_clusters):
    trozo = borrar_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8294 + i):sector_cluster(8294 + i) + len(trozo)] = trozo
for i in range(crear_clusters):
    trozo = crear_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8334 + i):sector_cluster(8334 + i) + len(trozo)] = trozo
for i in range(renombr_clusters):
    trozo = renombr_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8374 + i):sector_cluster(8374 + i) + len(trozo)] = trozo
for i in range(simbol_clusters):
    trozo = simbol_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8414 + i):sector_cluster(8414 + i) + len(trozo)] = trozo
for i in range(duro_clusters):
    trozo = duro_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8454 + i):sector_cluster(8454 + i) + len(trozo)] = trozo
for i in range(nodo_clusters):
    trozo = nodo_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8494 + i):sector_cluster(8494 + i) + len(trozo)] = trozo
for i in range(creat_clusters):
    trozo = creat_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8534 + i):sector_cluster(8534 + i) + len(trozo)] = trozo
for i in range(statr_clusters):
    trozo = statr_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8574 + i):sector_cluster(8574 + i) + len(trozo)] = trozo
for i in range(utime_clusters):
    trozo = utime_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8614 + i):sector_cluster(8614 + i) + len(trozo)] = trozo
for i in range(dents_clusters):
    trozo = dents_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8654 + i):sector_cluster(8654 + i) + len(trozo)] = trozo
for i in range(persona_clusters):
    trozo = persona_elf[i * 1024:(i + 1) * 1024]
    img[sector_cluster(8694 + i):sector_cluster(8694 + i) + len(trozo)] = trozo
open(sys.argv[1], "wb").write(img)
print("imagen FAT16 de prueba: datos en sector", datos_start, "HOLA.TXT", len(hola), "bytes clusters 2->5, PROG.CHX", len(prog), "bytes clusters 12->15, INIT.CHX", len(init), "bytes clusters 16->17->18, AMPLIO.CHX", len(amplio), "bytes clusters 100->126, PROGELF.ELF", len(progelf), "bytes clusters 130->138, MALOELF.ELF", len(maloelf), "bytes clusters 140->148, INITELF.ELF", len(initelf), "bytes clusters 150->", 150 + initelf_clusters - 1, "INITPIE.ELF", len(initpie), "bytes clusters 170->", 170 + initpie_clusters - 1, "ANCHO.CHX", len(ancho), "bytes clusters 200->", 200 + ancho_clusters - 1, "MEGA.CHX", len(mega), "bytes clusters 300->", 300 + mega_clusters - 1, "GIGA.CHX", len(giga), "bytes clusters 1000->", 1000 + giga_clusters - 1, "GOPIE.ELF", len(gopie), "bytes clusters 2400->", 2400 + gopie_clusters - 1, "AUXV.ELF", len(auxv), "bytes clusters 2700->", 2700 + auxv_clusters - 1, "SYSCALL.ELF", len(syscall_elf), "bytes clusters 2800->", 2800 + syscall_clusters - 1, "TLS.ELF", len(tls_elf), "bytes clusters 2900->", 2900 + tls_clusters - 1, "MMAP.ELF", len(mmap_elf), "bytes clusters 3000->", 3000 + mmap_clusters - 1, "FUTEX.ELF", len(futex_elf), "bytes clusters 3100->", 3100 + futex_clusters - 1, "RELOJ.ELF", len(reloj_elf), "bytes clusters 3200->", 3200 + reloj_clusters - 1, "AZAR.ELF", len(aleatorio_elf), "bytes clusters 3300->", 3300 + aleatorio_clusters - 1, "HILOS.ELF", len(hilos_elf), "bytes clusters 3400->", 3400 + hilos_clusters - 1, "IDENT.ELF", len(ident_elf), "bytes clusters 3500->", 3500 + ident_clusters - 1, "AFIN.ELF", len(afin_elf), "bytes clusters 3600->", 3600 + afin_clusters - 1, "LIM.ELF", len(lim_elf), "bytes clusters 3700->", 3700 + lim_clusters - 1, "SEN.ELF", len(sen_elf), "bytes clusters 3800->", 3800 + sen_clusters - 1, "MADV.ELF", len(madv_elf), "bytes clusters 3900->", 3900 + madv_clusters - 1, "FD.ELF", len(fd_elf), "bytes clusters 4000->", 4000 + fd_clusters - 1, "TUBO.ELF", len(tubo_elf), "bytes clusters 4100->", 4100 + tubo_clusters - 1, "EPOLL.ELF", len(epoll_elf), "bytes clusters 4200->", 4200 + epoll_clusters - 1, "EVFD.ELF", len(evfd_elf), "bytes clusters 4300->", 4300 + evfd_clusters - 1, "POLL.ELF", len(poll_elf), "bytes clusters 4400->", 4400 + poll_clusters - 1, "SELECT.ELF", len(select_elf), "bytes clusters 4500->", 4500 + select_clusters - 1, "TIMER.ELF", len(timer_elf), "bytes clusters 4600->", 4600 + timer_clusters - 1, "VEC.ELF", len(vec_elf), "bytes clusters 4700->", 4700 + vec_clusters - 1, "MEMFD.ELF", len(memfd_elf), "bytes clusters 4800->", 4800 + memfd_clusters - 1, "STAT.ELF", len(stat_elf), "bytes clusters 4900->", 4900 + stat_clusters - 1, "PREAD.ELF", len(pread_elf), "bytes clusters 5000->", 5000 + pread_clusters - 1, "PREADV.ELF", len(preadv_elf), "bytes clusters 5100->", 5100 + preadv_clusters - 1, "PREADV2.ELF", len(preadv2_elf), "bytes clusters 5200->", 5200 + preadv2_clusters - 1, "FTRUNC.ELF", len(ftrunc_elf), "bytes clusters 5300->", 5300 + ftrunc_clusters - 1, "FALLOC.ELF", len(falloc_elf), "bytes clusters 5400->", 5400 + falloc_clusters - 1, "SYNC.ELF", len(sync_elf), "bytes clusters 5500->", 5500 + sync_clusters - 1, "ACONSE.ELF", len(aconse_elf), "bytes clusters 5600->", 5600 + aconse_clusters - 1, "MSYNC.ELF", len(msync_elf), "bytes clusters 5700->", 5700 + msync_clusters - 1, "BRK.ELF", len(brk_elf), "bytes clusters 5800->", 5800 + brk_clusters - 1, "MLOCK.ELF", len(mlock_elf), "bytes clusters 5900->", 5900 + mlock_clusters - 1, "MREMAP.ELF", len(mremap_elf), "bytes clusters 6000->", 6000 + mremap_clusters - 1, "RUSAGE.ELF", len(rusage_elf), "bytes clusters 6100->", 6100 + rusage_clusters - 1, "PADRE.ELF", len(padre_elf), "bytes clusters 6700->", 6700 + padre_clusters - 1, "RESOL.ELF", len(resol_elf), "bytes clusters 6800->", 6800 + resol_clusters - 1, "DORMIR.ELF", len(dormir_elf), "bytes clusters 6900->", 6900 + dormir_clusters - 1, "HORA.ELF", len(hora_elf), "bytes clusters 7000->", 7000 + hora_clusters - 1)
PY
# M-442: los servidores locales de la prueba esperan 900 s;
# con varias pruebas QEMU en paralelo el arranque y los
# comandos previos a red tardaron mas de los 180 s originales
# y el servidor HTTP moria por timeout antes del GET (medido:
# ACK puro sin datos y FALLO de marca TCP con el cursor ya
# verificado).
# M-442 disco fisico: imagenes crudas de 16 MiB para NVMe y
# SATA/AHCI con marca distinta por bus en el sector 0, igual
# que scripts/probar-disco-fisico.sh, para exigir ambos en la
# suite completa y no solo en su prueba aparte.
python3 - "$TMP" <<'PYDISCO'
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
PYDISCO
# Etapa 10d (M-410): servidor HTTP local determinista para el
# cliente TCP del kernel. QEMU reenvia con guestfwd el destino
# 10.0.2.100:80 del huesped a 127.0.0.1 de esta maquina, en
# puerto configurable o efimero si vale 0 (M-442: carriles en
# paralelo no chocan): sin internet, sin DNS y con la
# peticion guardada como prueba.
python3 - "$TMP" "$PUERTO_TCP" <<'PYTCP' &
import socket, sys
tmp = sys.argv[1]
srv = socket.socket()
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", int(sys.argv[2])))
srv.listen(5)
srv.settimeout(900) # M-442: plazo amplio bajo carga paralela
open(tmp + "/tcp.ready", "w").write(str(srv.getsockname()[1]) + "\n")
# M-504/M-505: conexiones con datos que llegan al
# anfitrion: el HTTP del comando `red`, el intercambio de
# la llamada 22 en anillo 0 (`syscall`, GET /init0), el
# intercambio de anillo 3 de la primera corrida de
# `usuario` (GET /init3) y su repeticion del nucleo
# (GET /init3k): 4 en total, cada una respondida y contada
# por ruta. Medido M-505: la segunda corrida de `usuario`
# sale 99 por verificaciones de una sola vez (ya en la
# evidencia M-503) y no repite el intercambio. Las
# conexiones vacias de la llamada 21 no se reenvian
# (medido M-503) y no entran en este conteo.
# Servidor por hilos (M-504): una conexion vacia de la
# llamada 21 que guestfwd reenvie no puede bloquear la
# cola de las conexiones con datos de la llamada 22; solo
# cuentan las que traen peticion, por ruta.
import threading
conexiones = 0
candado = threading.Lock()
def atender(conn):
    global conexiones
    try:
        conn.settimeout(900) # guestfwd conecta al arrancar: sin plazo corto
        data = b""
        while b"\r\n\r\n" not in data:
            chunk = conn.recv(4096)
            if not chunk:
                break
            data += chunk
        if not data:
            return
        with candado:
            if conexiones == 0:
                open(tmp + "/tcp-request.log", "wb").write(data)
            with open(tmp + "/tcp-requests.log", "ab") as f:
                f.write(data.split(b"\r\n")[0] + b"\n")
            conexiones += 1
            open(tmp + "/tcp-count.log", "w").write(str(conexiones) + "\n")
        body = b"CHASEOS-TCP-ETAPA10D hola desde el servidor local de la prueba\n"
        conn.sendall(b"HTTP/1.0 200 OK\r\nContent-Length: " + str(len(body)).encode()
                     + b"\r\n\r\n" + body)
    except OSError:
        pass
    finally:
        conn.close()
while conexiones < 4:
    conn, _ = srv.accept()
    threading.Thread(target=atender, args=(conn,), daemon=True).start()
srv.close()
PYTCP
SPID=$!
# Etapa 10e (M-417) + M-442 (cache TTL y AAAA) + M-445
# (cadena CNAME acotada): respondedor DNS determinista en el hub
# de QEMU. Ojo (M-522, causa raiz del CI en rojo): en la VM de
# la casa el UDP saliente esta bloqueado y el proxy DNS de la
# red de usuario no resuelve, pero en CI si resuelve nombres
# reales y su respuesta compite con este respondedor en el hub:
# ejemplo.com volvia 172.66.147.243 ttl 241 en vez del dato
# determinista y la prueba fallaba por temporizacion. Por eso
# la autoprueba consulta nombres bajo ejemplo.invalid (TLD
# reservado RFC 2606 que nunca resuelve en internet): el proxy
# solo puede contestar NXDOMAIN, que dns_parse rechaza por
# rcode y sigue esperando la respuesta determinista de aqui.
# (restrict=on no sirve aqui: medido en M-522, slirp deja de
# ofrecer puerta y DNS por DHCP y la autoprueba de red muere.)
# Igual que el TCP con guestfwd, la
# prueba pone un servidor DNS local: un proceso Python unido
# al hub de QEMU por socket que ve la trama Ethernet
# real de la consulta (10.0.2.3:53) y responde con una trama
# Ethernet/IP/UDP/DNS real y checksums correctos. El kernel
# consulta y parsea de verdad; en hardware real el DNS
# vendra del DHCP de la red y respondera un servidor real.
python3 - "$TMP" "$PUERTO_DNS" <<'PYDNS' &
import socket, struct, sys
tmp = sys.argv[1]
srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", int(sys.argv[2])))
srv.listen(1)
srv.settimeout(900) # M-442: plazo amplio bajo carga paralela
open(tmp + "/dns.ready", "w").write(str(srv.getsockname()[1]) + "\n")
def csum(data):
    if len(data) % 2:
        data += b"\x00"
    s = sum(struct.unpack(">%dH" % (len(data) // 2), data))
    while s >> 16:
        s = (s & 0xFFFF) + (s >> 16)
    return (~s) & 0xFFFF
conn, _ = srv.accept()
conn.settimeout(900)
perdidas_vistas = 0  # M-448: la primera de perdida.ejemplo.invalid se deja caer
def recv_exact(n):
    data = b""
    while len(data) < n:
        chunk = conn.recv(n - len(data))
        if not chunk:
            raise EOFError
        data += chunk
    return data
while True:
    # Socket de QEMU: cada trama va precedida por su longitud
    # en 4 bytes big-endian.
    flen = struct.unpack(">I", recv_exact(4))[0]
    frame = recv_exact(flen)
    if len(frame) < 14 + 20 + 8 + 12 or frame[12:14] != b"\x08\x00":
        continue
    ip = frame[14:]
    ihl = (ip[0] & 0x0F) * 4
    if ip[9] != 17 or ip[16:20] != bytes([10, 0, 2, 3]):
        continue
    udp = ip[ihl:]
    sport, dport, ulen = struct.unpack(">HHH", udp[:6])
    if dport != 53:
        continue
    dns = udp[8:ulen]
    open(tmp + "/dns-request.log", "wb").write(dns)
    guest_mac, guest_ip = frame[6:12], ip[12:16]
    # QTYPE tras el nombre de la pregunta (etiquetas hasta 0).
    qoff = 12
    while dns[qoff] != 0:
        qoff += 1 + dns[qoff]
    qname = dns[12:qoff + 1]
    qtype = struct.unpack(">H", dns[qoff + 1:qoff + 3])[0]
    es_alias = qname == b"\x05alias\x07ejemplo\x07invalid\x00"
    es_solo = qname == b"\x04solo\x07ejemplo\x07invalid\x00"
    es_destino = qname == b"\x07destino\x07ejemplo\x07invalid\x00"
    es_perdida = qname == b"\x07perdida\x07ejemplo\x07invalid\x00"
    # M-502: nombres nunca consultados por el comando red,
    # para que la llamada 20 los resuelva por la red de
    # verdad: init desde anillo 0 e init3 desde anillo 3.
    es_init = qname == b"\x04init\x07ejemplo\x07invalid\x00"
    es_init3 = qname == b"\x05init3\x07ejemplo\x07invalid\x00"
    # Conteo por tipo: la prueba exige A, A tras vencimiento,
    # AAAA, la consulta A del alias CNAME (M-445), la de
    # solo.ejemplo.invalid con CNAME pelado y su re-consulta por
    # destino.ejemplo.invalid (M-447) por la red, y ninguna trama
    # para los aciertos de cache (si la cache no sirviera,
    # habria mas consultas; desde M-446 el alias tambien se
    # cachea y su segunda consulta no sale, igual que la de
    # solo.ejemplo.invalid desde M-447). Desde M-448 tambien van
    # dos A-PERDIDA: la primera consulta de
    # perdida.ejemplo.invalid se deja caer sin respuesta para
    # obligar el reintento acotado del kernel y la segunda
    # se contesta; si el kernel no reintentara, no habria
    # segunda, y si reintentara de mas, habria tercera.
    with open(tmp + "/dns-count.log", "a") as fh:
        fh.write(("A-CNAME" if es_alias else
                  "A-SOLO" if es_solo else
                  "A-DESTINO" if es_destino else
                  "A-PERDIDA" if es_perdida else
                  "A-INIT" if es_init else
                  "A-INIT3" if es_init3 else
                  {1: "A", 28: "AAAA"}.get(qtype, str(qtype))) + "\n")
    # Respuesta DNS: QR+RD+RA, qd=1, nombre comprimido.
    # A 93.184.215.14 con TTL 2 s (corto a proposito: el kernel
    # demuestra el vencimiento por ticks y reconsulta) y AAAA
    # 2001:db8:4344::1 con TTL 120 s; datos deterministas de la
    # prueba, no resolucion real. Para alias.ejemplo.invalid
    # (M-445) an=2: CNAME alias -> ejemplo.invalid (destino como
    # puntero al "ejemplo.invalid" dentro de la pregunta, offset
    # 18) con TTL 120 y el A final de ejemplo.invalid (dueno como
    # el mismo puntero) con TTL 120; el kernel solo declara
    # OK si sigue la cadena y el A final es de ese destino.
    # Para solo.ejemplo.invalid (M-447) an=1: solo el CNAME a
    # destino.ejemplo.invalid con TTL 90 y ningun A final, para
    # obligar la re-consulta recursiva acotada; el A de
    # destino.ejemplo.invalid (93.184.215.15, TTL 60) solo llega
    # si el kernel pregunta de nuevo por el destino, y el TTL
    # efectivo que debe imprimir es el minimo, 60.
    if es_perdida and qtype == 1:
        perdidas_vistas += 1
        if perdidas_vistas == 1:
            continue  # respuesta perdida a proposito (M-448)
    if es_solo and qtype == 1:
        destino = b"\x07destino\x07ejemplo\x07invalid\x00"
        resp_dns = dns[0:2] + struct.pack(">HHHHH", 0x8180, 1, 1, 0, 0)
        resp_dns += dns[12:]
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 5, 1, 90, len(destino))
        resp_dns += destino
    elif es_alias and qtype == 1:
        resp_dns = dns[0:2] + struct.pack(">HHHHH", 0x8180, 1, 2, 0, 0)
        resp_dns += dns[12:]
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 5, 1, 120, 2)
        resp_dns += b"\xc0\x12"
        resp_dns += b"\xc0\x12" + struct.pack(">HHIH", 1, 1, 120, 4)
        resp_dns += bytes([93, 184, 215, 14])
    else:
        resp_dns = dns[0:2] + struct.pack(">HHHHH", 0x8180, 1, 1, 0, 0)
        resp_dns += dns[12:]
    if (es_alias or es_solo) and qtype == 1:
        pass
    elif es_destino and qtype == 1:
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 60, 4)
        resp_dns += bytes([93, 184, 215, 15])
    elif es_perdida and qtype == 1:
        # Solo el reintento llega aqui (M-448): A con TTL 45.
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 45, 4)
        resp_dns += bytes([93, 184, 215, 16])
    elif es_init and qtype == 1:
        # M-502 llamada 20 desde anillo 0: A con TTL 120.
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 120, 4)
        resp_dns += bytes([93, 184, 215, 17])
    elif es_init3 and qtype == 1:
        # M-502 llamada 20 desde anillo 3: A con TTL 120.
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 120, 4)
        resp_dns += bytes([93, 184, 215, 18])
    elif qtype == 28:
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 28, 1, 120, 16)
        resp_dns += bytes([0x20, 0x01, 0x0d, 0xb8, 0x43, 0x44] + [0] * 9 + [1])
    else:
        resp_dns += b"\xc0\x0c" + struct.pack(">HHIH", 1, 1, 2, 4)
        resp_dns += bytes([93, 184, 215, 14])
    resp_udp_len = 8 + len(resp_dns)
    resp_ip = struct.pack(">BBHHHBBH", 0x45, 0, 20 + resp_udp_len,
                          0x4344, 0x4000, 64, 17, 0)
    resp_ip += bytes([10, 0, 2, 3]) + guest_ip
    resp_ip = resp_ip[:10] + struct.pack(">H", csum(resp_ip)) + resp_ip[12:]
    pseudo = bytes([10, 0, 2, 3]) + guest_ip + struct.pack(">BBH", 0, 17, resp_udp_len)
    resp_udp = struct.pack(">HHHH", 53, sport, resp_udp_len, 0) + resp_dns
    ucs = csum(pseudo + resp_udp) or 0xFFFF
    resp_udp = resp_udp[:6] + struct.pack(">H", ucs) + resp_udp[8:]
    resp_frame = guest_mac + bytes([0x52, 0x55, 0x0A, 0, 2, 3]) + b"\x08\x00"
    resp_frame += resp_ip + resp_udp
    conn.sendall(struct.pack(">I", len(resp_frame)) + resp_frame)
    # Sin break (M-442): siguen la reconsulta A tras el
    # vencimiento, la consulta AAAA, la del alias CNAME
    # (M-445), solo/destino (M-447) y perdida x2 (M-448); el
    # proceso muere con la limpieza de la prueba.
srv.close()
PYDNS
DPID=$!
i=0
while { [ ! -f "$TMP/dns.ready" ] || [ ! -f "$TMP/tcp.ready" ]; } && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done
[ -f "$TMP/dns.ready" ] && [ -f "$TMP/tcp.ready" ] || { echo "FALLO: servidor TCP o respondedor DNS local no arranco" >&2; exit 1; }
TCP_PORT=$(cat "$TMP/tcp.ready")
DNS_PORT=$(cat "$TMP/dns.ready")
mkfifo "$TMP/ser.in" "$TMP/ser.out" "$TMP/mon.in" "$TMP/mon.out"
# M-442: -smp 2 de verdad; el AP debe reportar por serial
# tras INIT/SIPI y el marcador SMP se exige abajo.
# Etapa 12u (M-442): virtio-rng legacy del urandom del
# anfitrion y CPU con RDRAND/RDSEED anunciados.
# -boot order=c: con e1000 presente OVMF intentaria PXE primero
# (driver SNP) y se quedaria en el timeout de DHCP (M-442).
qemu-system-x86_64 -machine q35 -m 256M -smp 2 -cpu qemu64,+rdrand,+rdseed -boot order=c,menu=off \
  -object rng-random,id=rng0,filename=/dev/urandom \
  -device virtio-rng-pci,rng=rng0,disable-modern=on \
  -drive if=pflash,format=raw,readonly=on,file="$CODE" \
  -drive if=pflash,format=raw,file="$TMP/VARS.fd" \
  -drive file=fat:rw:"$ESP",format=raw,if=ide \
  -netdev user,id=n0,guestfwd=tcp:10.0.2.100:80-tcp:127.0.0.1:$TCP_PORT,guestfwd=tcp:10.0.2.101:8080-tcp:127.0.0.1:$TCP_PORT,guestfwd=tcp:10.0.2.101:8081-tcp:127.0.0.1:$TCP_PORT,guestfwd=tcp:10.0.2.101:8082-tcp:127.0.0.1:$TCP_PORT,guestfwd=tcp:10.0.2.101:8083-tcp:127.0.0.1:$TCP_PORT,guestfwd=tcp:10.0.2.101:8085-tcp:127.0.0.1:$TCP_PORT \
  -netdev hubport,id=hub0,hubid=0,netdev=n0 \
  -netdev socket,id=sock0,connect=127.0.0.1:$DNS_PORT \
  -netdev hubport,id=hub1,hubid=0,netdev=sock0 \
  -netdev hubport,id=hubg,hubid=0 \
  -device virtio-net-pci,netdev=hubg,disable-modern=on \
  -drive file="$TMP/disco.img",format=raw,if=none,id=disco0 \
  -device virtio-blk-pci,drive=disco0,disable-modern=on \
  -audiodev none,id=snd0 -device AC97,audiodev=snd0 \
  -device qemu-xhci,id=xhci0 \
  -device usb-kbd,bus=xhci0.0,id=usbkbd \
  -device usb-mouse,bus=xhci0.0,id=usbmouse \
  -drive file="$TMP/nvme.img",format=raw,if=none,id=nvme0 \
  -device nvme,drive=nvme0,serial=CHASEM442 \
  -device ahci,id=ahci0 \
  -drive file="$TMP/ahci.img",format=raw,if=none,id=sata0 \
  -device ide-hd,drive=sata0,bus=ahci0.0 \
  -netdev user,id=n1 \
  -device e1000,netdev=n1,mac=52:54:00:12:34:57,rombar=0 \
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
# M-442: espera amplia (120 s) porque con carriles de prueba
# en paralelo el arranque OVMF se estrella contra la CPU
# compartida; la asercion es la misma, solo cambia el plazo.
while ! grep -q 'CHASEOS_RUST_TERMINAL_OK' "$TMP/serial.log" 2>/dev/null; do
  i=$((i+1))
  # Con xHCI + teclado USB OVMF a veces tarda mas de 30 s en
  # entregar la terminal (medido en M-442): plazo por defecto 60 s.
  [ $i -lt "$ESPERA_TERMINAL" ] || { cat "$TMP/serial.log"; echo "FALLO: terminal no vista" >&2; exit 1; }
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
# Etapa 11a (M-413): movimiento y clic PS/2 reales por el
# monitor; entran por IRQ12 y el comando raton exige paquetes.
printf 'mouse_move 12 7\n' > "$TMP/mon.in"
sleep 1
printf 'mouse_button 1\n' > "$TMP/mon.in"
sleep 1
printf 'mouse_button 0\n' > "$TMP/mon.in"
sleep 1
# M-442: cursor visible GOP. Captura con el cursor tras el
# primer movimiento (centro+12+7), segundo movimiento de
# 120x80 y captura nueva: el analisis PPM de abajo exige que
# los pixeles blancos del cursor se desplacen exactamente eso
# y que en la caja anterior no quede ningun blanco (fondo
# restaurado). Despues, limites reales: seis movimientos de
# 250x250 llevan el punto caliente a la esquina inferior
# derecha con recorte, otros seis a la esquina superior
# izquierda, y tres movimientos lo devuelven al centro. El
# comando cursor verifica en el kernel posicion, pixeles
# releyendo el GOP, fondo restaurado y limites, y solo
# entonces emite CHASEOS_RUST_CURSOR_OK.
printf 'cursor\r' > "$TMP/ser.in"
sleep 1
captura cursor-1.ppm 255,255,255
printf 'mouse_move 120 80\n' > "$TMP/mon.in"
sleep 1
printf 'cursor\r' > "$TMP/ser.in"
sleep 1
captura cursor-2.ppm 255,255,255
for n in 1 2 3 4 5 6; do printf 'mouse_move 250 250\n' > "$TMP/mon.in"; sleep 0.5; done
printf 'cursor\r' > "$TMP/ser.in"
sleep 1
for n in 1 2 3 4 5 6; do printf 'mouse_move -250 -250\n' > "$TMP/mon.in"; sleep 0.5; done
printf 'cursor\r' > "$TMP/ser.in"
sleep 1
printf 'mouse_move 250 200\n' > "$TMP/mon.in"; sleep 0.5
printf 'mouse_move 250 200\n' > "$TMP/mon.in"; sleep 0.5
printf 'mouse_move 140 0\n' > "$TMP/mon.in"; sleep 1
printf 'cursor\r' > "$TMP/ser.in"
sleep 1
for cmd in ayuda init memoria asignador cpu smp pci reloj drivers disco fat fatw fatw nvme ahci e1000 wifi red tareas gdt paginacion teclado raton cursor audio usb syscall rng usuario usuario registro cargador "cargar PROG.CHX" temporizador calibrar calibrar excepcion "eco hola-chaseos-hibrido" version; do
  antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
  printf '%s\r' "$cmd" > "$TMP/ser.in"
  # M-449: el comando usb espera una tecla real por el
  # endpoint de interrupcion HID; al ver su anuncio por
  # serial, el monitor pulsa 'h' en el teclado USB (y la
  # repite si el prompt tarda, por si la primera llego
  # antes de que el TRB quedara encolado).
  if [ "$cmd" = usb ]; then
    i=0
    while ! grep -q 'usb hid: esperando tecla' "$TMP/serial.log" 2>/dev/null; do
      i=$((i+1))
      [ $i -lt 300 ] || { cat "$TMP/serial.log"; echo "FALLO: usb no anuncio espera HID" >&2; exit 1; }
      sleep 0.2
    done
    printf 'sendkey h\n' > "$TMP/mon.in"
  fi
  # fallo detiene el nucleo con diagnostico: no vuelve el prompt.
  if [ "$cmd" != fallo ]; then
    i=0
    while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
      i=$((i+1))
      # M-451: solo repetir la 'h' si aun no verifico; una 'h'
      # extra tras el prompt ya entraria a la terminal por el
      # HID persistente y ensuciaria el siguiente comando.
      if [ "$cmd" = usb ] && [ $((i % 25)) -eq 0 ] && ! grep -q 'usb hid tecla verificada' "$TMP/serial.log" 2>/dev/null; then
        printf 'sendkey h\n' > "$TMP/mon.in"
      fi
      if [ $i -ge "$ESPERA_CMD" ]; then
        cat "$TMP/serial.log"
        echo "FALLO: sin prompt tras el comando: $cmd" >&2; exit 1
      fi
      sleep 0.2
    done
  fi
done
sleep 1
# M-451: el teclado USB quedo persistente tras el comando usb.
# Con el HID presente, el sendkey del monitor va al teclado USB:
# teclear "eco usb-terminal" entero por esa via y exigir el
# marcador de terminal mas la salida del comando. Si las teclas
# no entraran a chase>, no habria marcador ni eco ejecutado.
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYUSB'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
KEY = {' ': 'spc', '-': 'minus'}
with open(path, 'w') as f:
    for ch in 'eco usb-terminal':
        f.write("sendkey %s\n" % KEY.get(ch, ch)); f.flush(); time.sleep(0.3)
    f.write("sendkey ret\n"); f.flush()
t0 = time.time()
while b'CHASEOS_RUST_USB_HID_TERMINAL_OK' not in log() or log().count(b'usb-terminal') < 2:
    if time.time() - t0 > 60:
        raise SystemExit("FALLO: el teclado USB no tecleo en la terminal")
    time.sleep(0.5)
print("comando tecleado por teclado USB HID ejecutado en chase>")
PYUSB
# M-453: caps lock por el mismo teclado USB. Pulsar caps_lock
# debe alternar el estado y encender la luz por SET_REPORT
# (codigo 1 en el registro); teclear "eco caps" con caps activo
# entra como "ECO CAPS" en la terminal; pulsar otra vez apaga
# estado y luz, y "eco caps-off" vuelve a ejecutarse normal.
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYCAPS'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
def wait_for(needle, timeout=60):
    t0 = time.time()
    while needle not in log():
        if time.time() - t0 > timeout:
            raise SystemExit("FALLO caps: no aparecio %r" % needle)
        time.sleep(0.4)
def wait_prompts(prev, timeout=60):
    t0 = time.time()
    while log().count(b'chase> ') <= prev:
        if time.time() - t0 > timeout:
            raise SystemExit("FALLO caps: sin prompt")
        time.sleep(0.4)
KEY = {' ': 'spc', '-': 'minus'}
with open(path, 'w') as f:
    def send(key, delay=0.35):
        f.write("sendkey %s\n" % key); f.flush(); time.sleep(delay)
    def typ(text):
        for ch in text:
            send(KEY.get(ch, ch), 0.3)
    send('caps_lock', 0.8)
    wait_for(b'usb hid caps lock si, num lock no, scroll lock no, LED por SET_REPORT codigo 1')
    prev = log().count(b'chase> ')
    typ('eco caps'); send('ret', 0.8)
    wait_for(b'ECO CAPS')
    wait_prompts(prev)
    send('caps_lock', 0.8)
    wait_for(b'usb hid caps lock no, num lock no, scroll lock no, LED por SET_REPORT codigo 1')
    prev = log().count(b'chase> ')
    typ('eco caps-off'); send('ret', 0.8)
    wait_prompts(prev)
    if log().count(b'caps-off') < 2:
        raise SystemExit("FALLO caps: eco caps-off no se ejecuto tras apagar caps")
print("caps lock USB: mayusculas, LED SET_REPORT y vuelta a minusculas verificados")
PYCAPS
# M-455: num lock y scroll lock por el mismo teclado USB.
# Num activo: el teclado numerico entrega digitos (eco num-78
# tecleado con kp_7/kp_8); cada alternancia manda el byte de
# luces combinado por SET_REPORT codigo 1. Al final ambos
# quedan apagados para el marcador del segundo usb.
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYLOCKS'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
def wait_count(needle, prev, timeout=60):
    t0 = time.time()
    while log().count(needle) <= prev:
        if time.time() - t0 > timeout:
            raise SystemExit("FALLO locks: no aparecio %r" % needle)
        time.sleep(0.4)
def wait_prompts(prev, timeout=60):
    t0 = time.time()
    while log().count(b'chase> ') <= prev:
        if time.time() - t0 > timeout:
            raise SystemExit("FALLO locks: sin prompt")
        time.sleep(0.4)
KEY = {' ': 'spc', '-': 'minus'}
with open(path, 'w') as f:
    def send(key, delay=0.35):
        f.write("sendkey %s\n" % key); f.flush(); time.sleep(delay)
    def typ(text):
        for ch in text:
            send(KEY.get(ch, ch), 0.3)
    needle = b'num lock si, scroll lock no, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('num_lock', 0.8)
    wait_count(needle, prev)
    prev = log().count(b'chase> ')
    typ('eco num-'); send('kp_7', 0.3); send('kp_8', 0.3); send('ret', 0.8)
    wait_prompts(prev)
    if log().count(b'num-78') < 2:
        raise SystemExit("FALLO locks: eco num-78 no se ejecuto con teclado numerico")
    needle = b'num lock no, scroll lock no, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('num_lock', 0.8)
    wait_count(needle, prev)
    needle = b'num lock no, scroll lock si, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('scroll_lock', 0.8)
    wait_count(needle, prev)
    # M-456: con scroll lock activo, una salida larga (ayuda)
    # debe ejecutarse igual y el serial la recibe completa,
    # pero la consola GOP no desplaza: el kernel cuenta las
    # lineas retenidas y lo verifica al apagar (marcador en el
    # segundo usb). Sin este tramo, scroll lock seria solo luz.
    prev = log().count(b'chase> ')
    typ('ayuda'); send('ret', 0.8)
    wait_prompts(prev)
    prev = log().count(b'chase> ')
    typ('eco scroll-congelado'); send('ret', 0.8)
    wait_prompts(prev)
    if log().count(b'scroll-congelado') < 2:
        raise SystemExit("FALLO locks: eco scroll-congelado no se ejecuto con scroll lock activo")
    needle = b'num lock no, scroll lock no, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('scroll_lock', 0.8)
    wait_count(needle, prev)
    # M-459: al apagar, lo retenido se repite en pantalla y el
    # kernel declara cuantas lineas repitio (antes del aviso LED).
    if b'lineas retenidas repetidas en pantalla al apagar' not in log():
        raise SystemExit("FALLO locks: no se repitieron las lineas retenidas al apagar scroll lock")
    # Segunda alternancia completa para el marcador de luces:
    # encender y apagar otra vez sin salida larga en el medio.
    needle = b'num lock no, scroll lock si, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('scroll_lock', 0.8)
    wait_count(needle, prev)
    needle = b'num lock no, scroll lock no, LED por SET_REPORT codigo 1'
    prev = log().count(needle)
    send('scroll_lock', 0.8)
    wait_count(needle, prev)
print("num/scroll lock USB: digitos numericos, LED combinados y salida larga con scroll congelado verificados")
PYLOCKS
# M-454: repeticion automatica. Mantener 'x' 1600 ms por el
# monitor (sendkey con hold-time) debe entregar la x inicial
# mas repeticiones tras el retardo de 500 ms cada 100 ms; al
# soltar y pulsar Enter, la linea ejecutada trae una ristra
# de x que una sola pulsacion jamas produciria.
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYREPEAT'
import re, sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
prev = log().count(b'chase> ')
with open(path, 'w') as f:
    f.write("sendkey x 1600\n"); f.flush(); time.sleep(2.4)
    f.write("sendkey ret\n"); f.flush()
t0 = time.time()
while log().count(b'chase> ') <= prev:
    if time.time() - t0 > 60:
        raise SystemExit("FALLO repeticion: sin prompt tras mantener x")
    time.sleep(0.4)
runs = [len(m) for m in re.findall(rb'x+', log())]
if not runs or max(runs) < 5:
    raise SystemExit("FALLO repeticion: ristra de x insuficiente %r" % runs)
print("repeticion USB: x mantenida produjo ristra de %d x" % max(runs))
PYREPEAT
# M-464: captura con el cursor GOP antes del movimiento USB;
# la de despues debe mostrar los blancos desplazados el neto
# USB (40-10, 25+5) = (30, 30), verificado abajo por PPM.
captura usb-cursor-1.ppm 255,255,255
# M-462: raton USB persistente. El monitor de QEMU manda el
# movimiento al dispositivo apuntador seleccionado: se lee
# `info mice`, se elige el raton USB por su indice real y se
# mueve/pulsa; los informes boot deben acumularse en el kernel
# y el segundo usb de abajo los informa con su marcador.
python3 - "$TMP/mon.in" "$TMP/monitor.log" <<'PYMOUSE'
import re, sys, time
mon_in, mon_log = sys.argv[1], sys.argv[2]
def mlog():
    try:
        return open(mon_log, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
with open(mon_in, 'w') as f:
    f.write("info mice\n"); f.flush(); time.sleep(1.5)
    idx = None
    for line in mlog().splitlines():
        m = re.search(r'Mouse #(\d+):.*HID Mouse', line)
        if m:
            idx = m.group(1)
    if idx is None:
        raise SystemExit("FALLO raton USB: info mice no lista raton USB: %r" % mlog()[-2000:])
    print("raton USB en indice de monitor", idx)
    f.write("mouse_set %s\n" % idx); f.flush(); time.sleep(0.8)
    for cmd in ("mouse_move 40 25", "mouse_button 1", "mouse_button 0", "mouse_move -10 5"):
        f.write(cmd + "\n"); f.flush(); time.sleep(0.8)
print("movimiento y clic enviados al raton USB por el monitor")
PYMOUSE
sleep 1
captura usb-cursor-2.ppm 255,255,255
# Repetir usb con el teclado vivo informa estado y el conteo de
# teclas entregadas, sin re-enumerar encima del estado persistente.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el segundo usb" >&2; exit 1
  fi
  sleep 0.2
done
# M-465: desconexion en caliente del raton USB. Se retira el
# raton (device_del usbmouse) con el teclado USB vivo: el
# kernel debe distinguir el puerto del evento xHCI, apagar
# solo el raton y seguir tecleando por USB (eco tras-raton-
# fuera tecleado entero por sendkey al teclado USB). Despues
# captura del cursor (debe seguir visible en el mismo sitio)
# y tercer usb por serial, que emite el marcador nuevo solo
# con teclas entregadas tras la desconexion y pixeles ok.
printf 'device_del usbmouse\n' > "$TMP/mon.in"
i=0
while ! grep -q 'usb raton desconectado en caliente' "$TMP/serial.log" 2>/dev/null; do
  i=$((i+1))
  if [ $i -ge 150 ]; then
    cat "$TMP/serial.log"
    echo "FALLO: el kernel no anuncio la desconexion en caliente del raton USB" >&2; exit 1
  fi
  sleep 0.2
done
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYHOTUNPLUG'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
def prompts():
    return log().count(b'chase> ')
KEY = {' ': 'spc', '-': 'minus'}
prev = prompts()
with open(path, 'w') as f:
    for ch in 'eco tras-raton-fuera':
        f.write("sendkey %s\n" % KEY.get(ch, ch)); f.flush(); time.sleep(0.3)
    f.write("sendkey ret\n"); f.flush()
t0 = time.time()
while log().count(b'tras-raton-fuera') < 2 or prompts() <= prev:
    if time.time() - t0 > 60:
        raise SystemExit("FALLO: el teclado USB no tecleo tras retirar el raton USB")
    time.sleep(0.5)
print("teclado USB vivo tras desconexion en caliente del raton: eco tras-raton-fuera ejecutado")
PYHOTUNPLUG
captura usb-cursor-3.ppm 255,255,255
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el tercer usb (desconexion raton)" >&2; exit 1
  fi
  sleep 0.2
done
grep -q 'CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: sin marcador de desconexion en caliente del raton USB" >&2; exit 1; }
# M-466: reconexion en caliente del raton USB. Se vuelve a
# conectar un raton USB (device_add) con el teclado USB vivo:
# el kernel debe ver CCS de nuevo en su puerto, liberar la
# ranura vieja y re-enumerar solo el raton sin re-enumerar el
# teclado. Despues se mueve/pulsa el raton nuevo por el
# monitor (neto +10,+10), se teclea por el teclado USB y el
# cuarto usb emite el marcador nuevo solo con informes y
# teclas posteriores a la reconexion y pixeles del cursor.
printf 'device_add usb-mouse,bus=xhci0.0,id=usbmouse2\n' > "$TMP/mon.in"
i=0
while ! grep -q 're-enumerado sin re-enumerar el teclado (mueve el raton' "$TMP/serial.log" 2>/dev/null; do
  i=$((i+1))
  if [ $i -ge 150 ]; then
    cat "$TMP/serial.log"
    echo "FALLO: el kernel no re-enumero el raton USB reconectado en caliente" >&2; exit 1
  fi
  sleep 0.2
done
python3 - "$TMP/mon.in" "$TMP/monitor.log" <<'PYHOTPLUG'
import re, sys, time
mon_in, mon_log = sys.argv[1], sys.argv[2]
def mlog():
    try:
        return open(mon_log, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
with open(mon_in, 'w') as f:
    f.write("info mice\n"); f.flush(); time.sleep(1.5)
    idx = None
    for line in mlog().splitlines():
        m = re.search(r'Mouse #(\d+):.*HID Mouse', line)
        if m:
            idx = m.group(1)
    if idx is None:
        raise SystemExit("FALLO raton USB reconectado: info mice no lista raton USB: %r" % mlog()[-2000:])
    print("raton USB reconectado en indice de monitor", idx)
    f.write("mouse_set %s\n" % idx); f.flush(); time.sleep(0.8)
    for cmd in ("mouse_move 15 10", "mouse_button 1", "mouse_button 0", "mouse_move -5 0"):
        f.write(cmd + "\n"); f.flush(); time.sleep(0.8)
print("movimiento y clic enviados al raton USB reconectado por el monitor")
PYHOTPLUG
sleep 1
captura usb-cursor-4.ppm 255,255,255
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYHOTPLUGKEYS'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def log():
    try:
        return open(serial, 'rb').read()
    except OSError:
        return b''
def prompts():
    return log().count(b'chase> ')
KEY = {' ': 'spc', '-': 'minus'}
prev = prompts()
with open(path, 'w') as f:
    for ch in 'eco tras-raton-vuelto':
        f.write("sendkey %s\n" % KEY.get(ch, ch)); f.flush(); time.sleep(0.3)
    f.write("sendkey ret\n"); f.flush()
t0 = time.time()
while log().count(b'tras-raton-vuelto') < 2 or prompts() <= prev:
    if time.time() - t0 > 60:
        raise SystemExit("FALLO: el teclado USB no tecleo tras reconectar el raton USB")
    time.sleep(0.5)
print("teclado USB vivo tras reconexion en caliente del raton: eco tras-raton-vuelto ejecutado")
PYHOTPLUGKEYS
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el cuarto usb (reconexion raton)" >&2; exit 1
  fi
  sleep 0.2
done
grep -q 'CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: sin marcador de reconexion en caliente del raton USB" >&2; exit 1; }
# M-467: clic del raton USB sobre un boton de la consola. El
# comando botones dibuja el panel [ayuda] [version] [reloj]
# [limpiar] y declara celda/pixel objetivo de version y la
# posicion del cursor; el arnes mueve el raton USB (indice HID
# real de info mice) en tramos hasta el objetivo, pulsa el
# boton izquierdo y exige que la terminal resalte el boton,
# ejecute version de verdad (una salida mas que antes) y
# emita el marcador. Despues un quinto usb informa contadores.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'botones\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el comando botones" >&2; exit 1
  fi
  sleep 0.2
done
python3 - "$TMP/mon.in" "$TMP/monitor.log" "$TMP/serial.log" <<'PYCLICK'
import re, sys, time
mon_in, mon_log, serial = sys.argv[1], sys.argv[2], sys.argv[3]
def log():
    try:
        return open(serial, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
def mlog():
    try:
        return open(mon_log, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
m = None
for m in re.finditer(r"boton version en celda col (\d+) fila (\d+), objetivo x=(\d+) y=(\d+), cursor x=(\d+) y=(\d+)", log()):
    pass
if m is None:
    raise SystemExit("FALLO clic: botones no declaro objetivo: %r" % log()[-2000:])
col, fila, tx, ty, cx, cy = map(int, m.groups())
print("boton version celda", col, fila, "objetivo", tx, ty, "cursor", cx, cy)
antes_version = log().count("ChaseOS nucleo hibrido")
with open(mon_in, 'w') as f:
    f.write("info mice\n"); f.flush(); time.sleep(1.5)
    idx = None
    for line in mlog().splitlines():
        mm = re.search(r'Mouse #(\d+):.*HID Mouse', line)
        if mm:
            idx = mm.group(1)
    if idx is None:
        raise SystemExit("FALLO clic: info mice no lista raton USB: %r" % mlog()[-2000:])
    f.write("mouse_set %s\n" % idx); f.flush(); time.sleep(0.8)
    dx, dy = tx - cx, ty - cy
    while dx or dy:
        sx = max(-50, min(50, dx)); sy = max(-50, min(50, dy))
        f.write("mouse_move %d %d\n" % (sx, sy)); f.flush(); time.sleep(0.6)
        dx -= sx; dy -= sy
    f.write("mouse_button 1\n"); f.flush(); time.sleep(1.2)
    f.write("mouse_button 0\n"); f.flush(); time.sleep(0.8)
t0 = time.time()
while True:
    texto = log()
    if ("CHASEOS_RUST_USB_MOUSE_CLICK_OK" in texto
            and "clic consola: boton [version]" in texto
            and "resaltado verificado si" in texto
            and texto.count("ChaseOS nucleo hibrido") > antes_version):
        break
    if time.time() - t0 > 60:
        raise SystemExit("FALLO clic: el boton version no se activo: %r" % texto[-3000:])
    time.sleep(0.5)
print("clic USB sobre boton [version]: resaltado y version ejecutada de verdad")
PYCLICK
captura usb-clic.ppm 80,220,80
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el quinto usb (clic consola)" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'usb raton clic consola: encolados [1-9][0-9]*, activados [1-9][0-9]*, ignorados 0' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: contadores de clic USB sobre consola no cuadran" >&2; exit 1; }
# M-481: doble clic del raton USB sobre el mismo boton. Panel
# nuevo con botones, punteria igual que el clic simple y dos
# pulsaciones izquierdas seguidas dentro de la ventana de 700
# ticks APIC: debe activarse UNA sola vez, marcada doble, con
# resaltado cian y marcador propio. Si el intervalo se pasa de
# la ventana habria dos activaciones simples y sin marcador:
# el arnes lo exige tal cual, sin ensanchar la ventana.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'botones\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el segundo botones (doble clic)" >&2; exit 1
  fi
  sleep 0.2
done
python3 - "$TMP/mon.in" "$TMP/monitor.log" "$TMP/serial.log" <<'PYDOUBLE'
import re, sys, time
mon_in, mon_log, serial = sys.argv[1], sys.argv[2], sys.argv[3]
def log():
    try:
        return open(serial, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
def mlog():
    try:
        return open(mon_log, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
m = None
for m in re.finditer(r"boton version en celda col (\d+) fila (\d+), objetivo x=(\d+) y=(\d+), cursor x=(\d+) y=(\d+)", log()):
    pass
if m is None:
    raise SystemExit("FALLO doble clic: botones no declaro objetivo: %r" % log()[-2000:])
col, fila, tx, ty, cx, cy = map(int, m.groups())
print("doble clic: boton version celda", col, fila, "objetivo", tx, ty, "cursor", cx, cy)
antes_version = log().count("ChaseOS nucleo hibrido")
with open(mon_in, 'w') as f:
    f.write("info mice\n"); f.flush(); time.sleep(1.5)
    idx = None
    for line in mlog().splitlines():
        mm = re.search(r'Mouse #(\d+):.*HID Mouse', line)
        if mm:
            idx = mm.group(1)
    if idx is None:
        raise SystemExit("FALLO doble clic: info mice no lista raton USB: %r" % mlog()[-2000:])
    f.write("mouse_set %s\n" % idx); f.flush(); time.sleep(0.8)
    dx, dy = tx - cx, ty - cy
    while dx or dy:
        sx = max(-50, min(50, dx)); sy = max(-50, min(50, dy))
        f.write("mouse_move %d %d\n" % (sx, sy)); f.flush(); time.sleep(0.6)
        dx -= sx; dy -= sy
    # Dos pulsaciones seguidas: el intervalo entre flancos debe
    # caber en la ventana de 700 ticks del kernel.
    f.write("mouse_button 1\n"); f.flush(); time.sleep(0.15)
    f.write("mouse_button 0\n"); f.flush(); time.sleep(0.15)
    f.write("mouse_button 1\n"); f.flush(); time.sleep(0.15)
    f.write("mouse_button 0\n"); f.flush(); time.sleep(0.8)
t0 = time.time()
while True:
    texto = log()
    if ("CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK" in texto
            and "doble clic consola: boton [version]" in texto
            and "doble clic intervalo ticks" in texto
            and texto.count("ChaseOS nucleo hibrido") == antes_version + 1):
        break
    if time.time() - t0 > 60:
        raise SystemExit("FALLO doble clic: no se activo una sola vez como doble: %r" % texto[-3000:])
    time.sleep(0.5)
print("doble clic USB sobre boton [version]: una activacion marcada doble, version ejecutada una vez")
PYDOUBLE
captura usb-doble-clic.ppm 80,200,255
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el usb de doble clic" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'dobles encolados [1-9][0-9]*, dobles activados [1-9][0-9]*, ventana doble ticks 700' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: contadores de doble clic USB no cuadran" >&2; exit 1; }
# M-482: arrastre del raton USB con el boton izquierdo
# mantenido desde el boton [version]: pulsar sobre el boton,
# mover 100,60 con el boton pulsado (sobre el umbral de 24 px)
# y soltar lejos. Debe completar un arrastre con distancia y
# celdas naranjas, cancelar el clic de esa pulsacion y NO
# ejecutar version: arrastrar desde un boton no es hacer clic.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'botones\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el tercer botones (arrastre)" >&2; exit 1
  fi
  sleep 0.2
done
python3 - "$TMP/mon.in" "$TMP/monitor.log" "$TMP/serial.log" <<'PYDRAG'
import re, sys, time
mon_in, mon_log, serial = sys.argv[1], sys.argv[2], sys.argv[3]
def log():
    try:
        return open(serial, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
def mlog():
    try:
        return open(mon_log, 'rb').read().decode('utf-8', 'replace')
    except OSError:
        return ''
m = None
for m in re.finditer(r"boton version en celda col (\d+) fila (\d+), objetivo x=(\d+) y=(\d+), cursor x=(\d+) y=(\d+)", log()):
    pass
if m is None:
    raise SystemExit("FALLO arrastre: botones no declaro objetivo: %r" % log()[-2000:])
col, fila, tx, ty, cx, cy = map(int, m.groups())
print("arrastre: boton version celda", col, fila, "objetivo", tx, ty, "cursor", cx, cy)
antes_version = log().count("ChaseOS nucleo hibrido")
with open(mon_in, 'w') as f:
    f.write("info mice\n"); f.flush(); time.sleep(1.5)
    idx = None
    for line in mlog().splitlines():
        mm = re.search(r'Mouse #(\d+):.*HID Mouse', line)
        if mm:
            idx = mm.group(1)
    if idx is None:
        raise SystemExit("FALLO arrastre: info mice no lista raton USB: %r" % mlog()[-2000:])
    f.write("mouse_set %s\n" % idx); f.flush(); time.sleep(0.8)
    dx, dy = tx - cx, ty - cy
    while dx or dy:
        sx = max(-50, min(50, dx)); sy = max(-50, min(50, dy))
        f.write("mouse_move %d %d\n" % (sx, sy)); f.flush(); time.sleep(0.6)
        dx -= sx; dy -= sy
    # Pulsar sobre el boton y arrastrar 100,60 con el boton
    # mantenido, en dos movimientos, antes de soltar.
    f.write("mouse_button 1\n"); f.flush(); time.sleep(0.6)
    f.write("mouse_move 50 30\n"); f.flush(); time.sleep(0.6)
    f.write("mouse_move 50 30\n"); f.flush(); time.sleep(0.6)
    f.write("mouse_button 0\n"); f.flush(); time.sleep(0.8)
t0 = time.time()
while True:
    texto = log()
    mm = re.search(r"arrastre consola: desde x=(\d+) y=(\d+) hasta x=(\d+) y=(\d+) dx (\d+) dy (\d+) distancia px (\d+), movimientos con boton (\d+), umbral px 24, celdas resaltadas verificadas si, arrastres completados (\d+), clics cancelados por arrastre (\d+)", texto)
    if (mm and "CHASEOS_RUST_USB_MOUSE_DRAG_OK" in texto
            and int(mm.group(7)) >= 100
            and int(mm.group(8)) >= 2
            and int(mm.group(10)) >= 1
            and texto.count("ChaseOS nucleo hibrido") == antes_version):
        print("arrastre USB desde [version]: distancia px", mm.group(7),
              "movimientos con boton", mm.group(8),
              "clics cancelados", mm.group(10),
              "version no ejecutada por el arrastre")
        break
    if time.time() - t0 > 60:
        raise SystemExit("FALLO arrastre: no se completo sin ejecutar version: %r" % texto[-3000:])
    time.sleep(0.5)
PYDRAG
captura usb-arrastre.ppm 255,140,0
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el usb de arrastre" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'usb raton arrastre consola: completados [1-9][0-9]*, clics cancelados por arrastre [1-9][0-9]*, umbral px 24, ultima distancia px [0-9]+' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: contadores de arrastre USB no cuadran" >&2; exit 1; }
# M-483: el arrastre copia el texto seleccionado (arranca sobre
# [version], asi que el texto arranca en "sion]") al
# portapapeles del kernel; el comando
# portapapeles lo muestra y usb informa copias/bytes.
grep -Eq 'seleccion consola: texto copiado al portapapeles bytes [0-9]+, copias [1-9][0-9]*, texto "sion\] \[reloj\] \[limpiar\]' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: seleccion del arrastre no copio desde el punto de arranque" >&2; exit 1; }
grep -Eq 'usb raton seleccion consola: copias [1-9][0-9]*, bytes en portapapeles [0-9]+, tope bytes 512' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: contadores de seleccion USB no cuadran" >&2; exit 1; }
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'portapapeles\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras portapapeles" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'portapapeles consola: bytes [0-9]+, copias [1-9][0-9]*, texto "sion\] \[reloj\] \[limpiar\]' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: portapapeles no muestra el texto copiado" >&2; exit 1; }
grep -q 'CHASEOS_RUST_USB_MOUSE_SELECT_OK' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: sin marcador de seleccion" >&2; exit 1; }
# M-485: Ctrl-V pega el portapapeles en la linea (sin ejecutar:
# pegar no es Enter); M-488: Ctrl-X corta esa linea de vuelta
# al portapapeles y la limpia sin ejecutarla.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf '\026' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras pegar con Ctrl-V" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'pegado portapapeles: bytes insertados [0-9]+ de [0-9]+, truncado (si|no), pegados [1-9][0-9]*, linea bytes [0-9]+' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: Ctrl-V no pego el portapapeles en la linea" >&2; exit 1; }
sleep 1
grep -Eq 'chase> .{0,8}sion] \[reloj\] \[limpiar\]' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: la linea pegada no se ve tras el prompt" >&2; exit 1; }
i=0
while ! grep -q 'CHASEOS_RUST_USB_MOUSE_PASTE_OK' "$TMP/serial.log"; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin marcador de pegado" >&2; exit 1
  fi
  sleep 0.2
done
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf '\030' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras cortar con Ctrl-X" >&2; exit 1
  fi
  sleep 0.2
done
grep -Eq 'corte portapapeles: bytes cortados [0-9]+, cortes [1-9][0-9]*, bytes en portapapeles [0-9]+, linea bytes 0' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: Ctrl-X no corto la linea al portapapeles" >&2; exit 1; }
i=0
while ! grep -q 'CHASEOS_RUST_TERMINAL_CUT_OK' "$TMP/serial.log"; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin marcador de corte" >&2; exit 1
  fi
  sleep 0.2
done
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'portapapeles\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras portapapeles post-corte" >&2; exit 1
  fi
  sleep 0.2
done
[ "$(grep -Ec 'portapapeles consola: bytes [0-9]+, copias [0-9]+, texto "sion\] \[reloj\] \[limpiar\]' "$TMP/serial.log")" -ge 2 ] || {
  cat "$TMP/serial.log"
  echo "FALLO: el texto cortado no quedo en el portapapeles" >&2; exit 1; }
# El teclado USB se retira en caliente antes de teclear la
# consola: con un HID USB presente, el sendkey del monitor de
# QEMU va al teclado USB (que el kernel aun no lee: sin
# informes HID) y nunca llega al PS/2, medido en la integracion
# M-442 (contador IRQ1 clavado en 1, el ACK 0xFA). Enumerado ya
# por el comando usb, se desconecta y las teclas vuelven al
# PS/2 real por IRQ1. Artefacto del arnes, declarado.
printf 'device_del usbkbd\n' > "$TMP/mon.in"
sleep 2
# M-468: retirar el teclado USB no tumba el raton USB: se
# mueve el raton (indice HID ya seleccionado en el clic) y
# un sexto usb por serial debe informar el teclado retirado
# con informes del raton tras la desconexion y el marcador.
for mov in "mouse_move 20 10" "mouse_move -5 0" "mouse_move 0 5"; do
  printf '%s\n' "$mov" > "$TMP/mon.in"; sleep 0.8
done
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el sexto usb (teclado retirado)" >&2; exit 1
  fi
  sleep 0.2
done
grep -q 'CHASEOS_RUST_USB_HID_HOTUNPLUG_OK' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: sin marcador de desconexion en caliente del teclado USB" >&2; exit 1; }
grep -Eq 'usb teclado desconexion en caliente: puerto [0-9]+ retirado, raton USB vivo si, informes raton tras desconexion teclado [2-9][0-9]*, cursor pixeles [0-9]+/[0-9]+' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: el raton USB no siguio vivo tras retirar el teclado" >&2; exit 1; }
# Consola GOP completa (M-442 carril 13): todo tecleado por el
# monitor de QEMU (PS/2 real, IRQ1), no por serial: borrado con
# retroceso, historial con flechas arriba/abajo ejecutado,
# insercion en medio con flecha izquierda y comando consola
# (scroll, colores ANSI y borrado verificados por pixel dentro
# del kernel). Al final captura de pantalla GOP y fallo #UD.
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYKEYS'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def prompts():
    try:
        return open(serial, 'rb').read().count(b'chase> ')
    except OSError:
        return 0
def wait_prompt(prev, timeout=120):
    t0 = time.time()
    while prompts() <= prev:
        if time.time() - t0 > timeout:
            raise SystemExit("FALLO: sin prompt tras teclas de consola")
        time.sleep(0.5)
KEY = {' ': 'spc', '-': 'minus', '>': 'shift-dot'}
def send(f, key, delay=0.3):
    f.write("sendkey %s\n" % key)
    f.flush()
    time.sleep(delay)
def typ(f, text):
    for ch in text:
        send(f, KEY.get(ch, ch), 0.18)
def enter(f):
    prev = prompts()
    send(f, 'ret', 0.5)
    wait_prompt(prev)
with open(path, 'w') as f:
    typ(f, 'ecox'); send(f, 'backspace'); typ(f, ' borrado-ok'); enter(f)
    typ(f, 'eco historial-uno'); enter(f)
    typ(f, 'eco historial-dos'); enter(f)
    send(f, 'up', 0.8); send(f, 'up', 0.8); send(f, 'down', 0.8); enter(f)
    typ(f, 'eco curor'); send(f, 'left', 0.5); send(f, 'left', 0.5)
    typ(f, 's'); enter(f)
    typ(f, 'consola'); enter(f)
print("teclas de consola enviadas por monitor PS/2")
PYKEYS
captura pantalla.ppm 220,50,47 80,220,80 240,220,80 80,120,255 220,80,220 80,220,230
[ -z "${CHASE_SCREENSHOT:-}" ] || cp "$TMP/pantalla.ppm" "$CHASE_SCREENSHOT"
# Teclado otra vez: ahora el contador IRQ1 debe traer las
# teclas PS/2 reales de la consola, no solo el ACK inicial.
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'teclado\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el comando: teclado" >&2; exit 1
  fi
  sleep 0.2
done
# M-473: el teclado USB vuelve en caliente (device_add) con el
# raton vivo: el kernel lo re-enumera solo a el en el sondeo
# (sin repetir usb ni re-enumerar el raton), las teclas nuevas
# entran por el teclado USB reconectado (sendkey va a el) y un
# septimo usb por serial exige teclas e informes del raton tras
# la reconexion con su marcador.
printf 'device_add usb-kbd,bus=xhci0.0,id=usbkbd2\n' > "$TMP/mon.in"
i=0
while ! grep -q 're-enumerado sin re-enumerar el raton' "$TMP/serial.log" 2>/dev/null; do
  i=$((i+1))
  if [ $i -ge 300 ]; then
    cat "$TMP/serial.log"
    echo "FALLO: el teclado USB no se re-enumero en caliente" >&2; exit 1
  fi
  sleep 0.2
done
for mov in "mouse_move 15 5" "mouse_move -5 0" "mouse_move 0 5"; do
  printf '%s\n' "$mov" > "$TMP/mon.in"; sleep 0.8
done
python3 - "$TMP/mon.in" "$TMP/serial.log" <<'PYKBDHOTPLUG'
import sys, time
path, serial = sys.argv[1], sys.argv[2]
def prompts():
    try:
        return open(serial, 'rb').read().count(b'chase> ')
    except OSError:
        return 0
KEY = {' ': 'spc', '-': 'minus'}
prev = prompts()
with open(path, 'w') as f:
    for ch in 'eco tras-teclado-vuelto':
        f.write("sendkey %s\n" % KEY.get(ch, ch)); f.flush(); time.sleep(0.18)
    f.write("sendkey ret\n"); f.flush()
t0 = time.time()
while prompts() <= prev:
    if time.time() - t0 > 60:
        raise SystemExit("FALLO: sin prompt tras teclear con el teclado USB reconectado")
    time.sleep(0.5)
print("teclas enviadas por el teclado USB reconectado en caliente")
PYKBDHOTPLUG
grep -q 'tras-teclado-vuelto' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: no se vio el eco tecleado con el teclado USB reconectado" >&2; exit 1; }
antes=$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)
printf 'usb\r' > "$TMP/ser.in"
i=0
while [ "$(grep -c 'chase> ' "$TMP/serial.log" 2>/dev/null || true)" -le "$antes" ]; do
  i=$((i+1))
  if [ $i -ge "$ESPERA_CMD" ]; then
    cat "$TMP/serial.log"
    echo "FALLO: sin prompt tras el septimo usb (teclado reconectado)" >&2; exit 1
  fi
  sleep 0.2
done
grep -q 'CHASEOS_RUST_USB_HID_HOTPLUG_OK' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: sin marcador de reconexion en caliente del teclado USB" >&2; exit 1; }
grep -Eq 'usb teclado reconexion en caliente: puerto [0-9]+ re-enumerado sin re-enumerar el raton, teclas tras reconexion [2-9][0-9]*, informes raton tras reconexion teclado [2-9][0-9]*, raton USB vivo si, cursor pixeles [0-9]+/[0-9]+' "$TMP/serial.log" || {
  cat "$TMP/serial.log"
  echo "FALLO: la reconexion del teclado no trajo teclas e informes nuevos" >&2; exit 1; }
printf 'fallo\r' > "$TMP/ser.in"
# La ultima orden es fallo, que detiene el nucleo con
# diagnostico: esperar ese marcador (hasta 120 s bajo carga
# paralela) en vez de matar QEMU a ciegas al segundo.
i=0
while ! grep -q 'nucleo detenido con diagnostico' "$TMP/serial.log" 2>/dev/null && [ $i -lt 600 ]; do
  sleep 0.2; i=$((i+1))
done
# Esperar la ultima marca (excepcion) en vez de un sleep fijo:
# bajo carga el kernel procesa la cola serial mas despacio.
i=0
while ! grep -q 'EXCEPCION CPU vector 6' "$TMP/serial.log" 2>/dev/null && [ $i -lt 600 ]; do
  i=$((i+1)); sleep 0.2
done
kill "$QPID" 2>/dev/null || true
QPID=""
# Esperar a que el cat del FIFO serial termine de vaciar al
# registro antes de verificar: verificar con el vaciado a medias
# dio "no se vio" de marcadores que si estaban en camino.
i=0
while [ -n "$CPID" ] && kill -0 "$CPID" 2>/dev/null && [ $i -lt 25 ]; do
  sleep 0.2; i=$((i+1))
done
sleep 0.5
cat "$TMP/serial.log"
# M-442: verificacion externa del cursor (su veredicto va a
# stdout y cualquier assert suyo corta la prueba). No basta el marcador
# del kernel: las capturas PPM del monitor deben mostrar los
# pixeles blancos del cursor desplazados exactamente 120x80
# entre capturas, sin blancos residuales en la caja anterior
# (fondo restaurado de verdad), y las posiciones declaradas
# por serial deben seguir centro+12+7, +120+80, esquina
# inferior derecha, esquina superior izquierda y centro.
python3 - "$TMP" <<'PYCURSOR'
import re, sys
tmp = sys.argv[1]
def load(name):
    d = open(tmp + "/" + name, "rb").read()
    parts = d.split(b"\n", 3)
    assert parts[0] == b"P6", parts[0]
    w, h = map(int, parts[1].split())
    data = parts[3]
    assert len(data) >= w * h * 3, (len(data), w, h)
    return w, h, data
def whites(name):
    w, h, data = load(name)
    pts = {(i % w, i // w) for i in range(w * h)
           if data[i*3:i*3+3] == b"\xff\xff\xff"}
    assert pts, name + " sin pixeles blancos de cursor"
    return pts
def bbox(pts):
    xs = [p[0] for p in pts]; ys = [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)
s1, s2 = whites("cursor-1.ppm"), whites("cursor-2.ppm")
b1, b2 = bbox(s1), bbox(s2)
assert len(s1) == len(s2), (len(s1), len(s2))
assert (b2[0] - b1[0], b2[1] - b1[1]) == (120, 80), (b1, b2)
residual = [p for p in s2 if b1[0] <= p[0] <= b1[2] and b1[1] <= p[1] <= b1[3]]
assert not residual, residual[:5]
log = open(tmp + "/serial.log", errors="replace").read()
pos = [(int(x), int(y), int(w), int(h), int(m), int(c)) for x, y, w, h, m, c in
       re.findall(r"cursor GOP visible 16x17 en x=(\d+) y=(\d+) de (\d+)x(\d+), "
                  r"movimientos aplicados (\d+), veces limitado por borde (\d+)", log)]
assert len(pos) >= 5, pos
w, h = pos[0][2], pos[0][3]
cx, cy = w // 2, h // 2
expected = [(cx + 12, cy + 7), (cx + 132, cy + 87), (w - 1, h - 1), (0, 0), (cx, cy)]
got = [(p[0], p[1]) for p in pos[:5]]
assert got == expected, (got, expected)
assert pos[2][5] > 0 and pos[3][5] > pos[2][5], pos[:5]
# La caja blanca nace en la punta + (1,2) segun el mapa 16x17.
assert (b1[0], b1[1]) == (expected[0][0] + 1, expected[0][1] + 2), (b1, expected[0])
assert (b2[0], b2[1]) == (expected[1][0] + 1, expected[1][1] + 2), (b2, expected[1])
print("cursor GOP screendump verificado: blancos %d caja %d,%d->%d,%d "
      "fondo anterior restaurado si posiciones serial verificadas si"
      % (len(s1), b1[0], b1[1], b2[0], b2[1]))
# M-464: el raton USB mueve el mismo cursor. Neto enviado al
# USB: (40-10, 25+5) = (30, 30) con dy positivo hacia abajo.
u1, u2 = whites("usb-cursor-1.ppm"), whites("usb-cursor-2.ppm")
ub1, ub2 = bbox(u1), bbox(u2)
assert len(u1) == len(u2), (len(u1), len(u2))
assert (ub2[0] - ub1[0], ub2[1] - ub1[1]) == (30, 30), (ub1, ub2)
uresidual = [p for p in u2 if ub1[0] <= p[0] <= ub1[2] and ub1[1] <= p[1] <= ub1[3]]
assert not uresidual, uresidual[:5]
assert "usb raton cursor GOP: movimientos USB aplicados" in log
assert "CHASEOS_RUST_USB_MOUSE_CURSOR_OK" in log
print("cursor GOP por raton USB screendump verificado: blancos %d "
      "caja %d,%d->%d,%d desplazamiento neto 30,30 fondo anterior "
      "restaurado si" % (len(u1), ub1[0], ub1[1], ub2[0], ub2[1]))
# M-465: tras retirar el raton USB el cursor sigue visible en
# el mismo sitio (mismos blancos que usb-cursor-2) y el
# teclado USB tecleo despues de la desconexion.
u3 = whites("usb-cursor-3.ppm")
assert u3 == u2, (bbox(u3), ub2, len(u3), len(u2))
assert "usb raton desconectado en caliente" in log
assert "tras-raton-fuera" in log
assert "CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK" in log
print("desconexion en caliente raton USB screendump verificado: "
      "cursor sigue visible caja %d,%d blancos %d, teclado USB "
      "tecleo tras la desconexion" % (ub2[0], ub2[1], len(u3)))
# M-466: tras reconectar el raton USB y moverlo neto (+10,+10)
# el cursor debe desplazarse exactamente eso desde usb-cursor-3.
u4 = whites("usb-cursor-4.ppm")
ub4 = bbox(u4)
ub3 = bbox(u3)
assert len(u4) == len(u3), (len(u4), len(u3))
assert (ub4[0] - ub3[0], ub4[1] - ub3[1]) == (10, 10), (ub3, ub4)
assert "usb raton reconectado en caliente" in log
assert "tras-raton-vuelto" in log
assert "CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK" in log
print("reconexion en caliente raton USB screendump verificado: "
      "cursor caja %d,%d->%d,%d desplazamiento neto 10,10, teclado "
      "USB tecleo tras la reconexion" % (ub3[0], ub3[1], ub4[0], ub4[1]))
# M-467: la captura tras el clic debe traer el resaltado verde
# (80,220,80) del boton activado y el marcador en el registro.
w5, h5, d5 = load("usb-clic.ppm")
verdes = sum(1 for i in range(w5 * h5) if d5[i*3:i*3+3] == bytes((80, 220, 80)))
assert verdes > 200, verdes
assert "clic consola: boton [version]" in log
assert "resaltado verificado si" in log
assert "CHASEOS_RUST_USB_MOUSE_CLICK_OK" in log
print("clic USB sobre boton de consola screendump verificado: "
      "pixeles verdes de resaltado %d, version ejecutada por clic" % verdes)
# M-481: la captura tras el doble clic debe traer el resaltado
# cian (80,200,255), distinto del verde del clic simple.
w6, h6, d6 = load("usb-doble-clic.ppm")
cianes = sum(1 for i in range(w6 * h6) if d6[i*3:i*3+3] == bytes((80, 200, 255)))
assert cianes > 200, cianes
assert "doble clic consola: boton [version]" in log
assert "CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK" in log
print("doble clic USB sobre boton de consola screendump verificado: "
      "pixeles cian de resaltado %d, una activacion marcada doble" % cianes)
# M-482: la captura tras el arrastre debe traer las celdas
# naranjas (255,140,0) del segmento recorrido.
w7, h7, d7 = load("usb-arrastre.ppm")
naranjas = sum(1 for i in range(w7 * h7) if d7[i*3:i*3+3] == bytes((255, 140, 0)))
assert naranjas > 200, naranjas
assert "arrastre consola: desde x=" in log
assert "CHASEOS_RUST_USB_MOUSE_DRAG_OK" in log
print("arrastre USB sobre consola screendump verificado: "
      "pixeles naranjas de celdas recorridas %d, clic cancelado" % naranjas)
PYCURSOR
for expected in CHASEOS_RUST_EXIT_BOOT_OK CHASEOS_RUST_BOOT_OK \
    "smp: MADT verificado, nucleos 2 bsp apic_id 0" "smp ap en linea: indice 1 apic_id 1" "smp: AP en linea 1 de 1" CHASEOS_RUST_SMP_OK "smp MADT nucleos 2" "smp AP en linea 1 de 1" \
    CHASEOS_RUST_TERMINAL_OK CHASEOS_RUST_INIT_OK CHASEOS_RUST_ALLOC_OK \
    CHASEOS_RUST_PCI_OK CHASEOS_RUST_RTC_OK CHASEOS_RUST_TASKS_OK \
    CHASEOS_RUST_GDT_OK CHASEOS_RUST_PAGING_OK CHASEOS_RUST_PS2_IRQ_OK CHASEOS_RUST_APIC_TIMER_OK CHASEOS_RUST_APIC_CALIB_OK CHASEOS_RUST_IDT_OK hola-chaseos-hibrido "dispositivos PCI" \
    "CPU fabricante" "reloj RTC" "int3 atendida" "gdtr limite 71" "selectores cs=0x0008" "paginacion propia instalada" "paginacion x86-64 propia" "3-4 GiB MMIO PCD|PWT" "disco virtio-blk legacy pci" "capacidad MiB 16" "sector 0 leido por DMA" "CHASEOS-DISCO-ETAPA9" CHASEOS_RUST_VIRTIO_BLK_OK "fat16 solo lectura" "HOLA.TXT cluster 2 bytes 1500" "LEEME.TXT cluster 3" "contenido HOLA.TXT" "CHASEOS-FAT-ETAPA9B" "fat: HOLA.TXT leido 1500 de 1500 bytes en 2 clusters" CHASEOS_RUST_FAT_OK "fatw: escritura acotada fat16 PRUEBA.TXT" "fatw: diario datos->FAT->directorio, cluster nuevo 4, cluster viejo 0" "fatw: fase 1 datos escritos y releidos" "fatw: fase 2 FAT marcadas y releidas" "fatw: fase 3 directorio comprometido" "fatw: PRUEBA.TXT creado cluster 4" "fatw: diario datos->FAT->directorio, cluster nuevo 6, cluster viejo 4" "fatw: fase 4 cluster viejo liberado" "fatw: PRUEBA.TXT reescrito cluster 6" "releido y verificado, HOLA.TXT intacto si" CHASEOS_RUST_FAT_WRITE_OK "nvme pci" "nvme modelo" "nvme namespace 1 bloques 32768" "nvme bloque 0 leido por DMA" "CHASEOS-NVME-M442" "nvme controladores 1 verificados 1" CHASEOS_RUST_NVME_OK "ahci pci" "ahci puerto 0" "ahci modelo" "sectores 32768" "ahci sector 0 leido por DMA" "CHASEOS-AHCI-M442" "ahci controladores 2 discos 2 verificados 1" CHASEOS_RUST_AHCI_OK "red intel e1000 pci" "dispositivo 0x100e" "mac 52:54:00:12:34:57" "enlace si" "anillos rx 32 tx 32" "e1000 arp enviado broadcast: quien tiene 10.0.2.2" "e1000 arp respuesta: 10.0.2.2 esta en" "e1000 icmp echo enviado a 10.0.2.2" "e1000 icmp echo respuesta de 10.0.2.2" CHASEOS_RUST_E1000_OK "wifi pila 802.11 comun" "wifi sin driver de chipset todavia" "wifi WPA3-SAE detectado y declarado no implementado" "wifi autoprueba verificaciones" "wifi pila 802.11 verificada" CHASEOS_RUST_WIFI80211_OK "wifi ath9k escuela: no encontrada en PCI" "wifi mt7921: tarjetas mediatek encontradas 0" CHASEOS_RUST_WIFI_MT7921_SCAN_OK "wifi intel: tarjetas iwlwifi encontradas 0" CHASEOS_RUST_WIFI_INTEL_SCAN_OK "wifi red simulada: traduccion 802.11 a Ethernet y DHCP DORA" "wifi dhcp simulado: ip 192.168.50.15 puerta 192.168.50.1 dns 192.168.50.1 arriendo s 86400" CHASEOS_RUST_WIFI_RED_OK "wifi integracion verificada en QEMU/simulacion, sin WiFi real todavia" CHASEOS_RUST_WIFI_M444_OK "red virtio-net legacy pci" "mac 52:54:00:12:34:56" "arp enviado broadcast: quien tiene 10.0.2.2" "arp respuesta: 10.0.2.2 esta en" CHASEOS_RUST_VIRTIO_NET_OK "icmp echo enviado a 10.0.2.2" "icmp echo respuesta de 10.0.2.2" CHASEOS_RUST_ICMP_OK "dhcp discover broadcast udp 68->67" "dhcp oferta: ip 10.0.2.15" "dhcp request broadcast" "dhcp ack: ip 10.0.2.15 confirmada" CHASEOS_RUST_DHCP_OK "tcp syn a 10.0.2.100:80" "tcp syn-ack verificado" "tcp ack+get http enviado" "tcp respuesta http: bytes datos" "marca si cierre verificado si" CHASEOS_RUST_TCP_OK "dns consulta A ejemplo.invalid a 10.0.2.3" "dns respuesta: ejemplo.invalid -> 93.184.215.14" "ttl s" CHASEOS_RUST_DNS_OK "dns cache: sin entrada vigente A ejemplo.invalid" "dns cache: guardado A ejemplo.invalid ttl s 2" "dns cache: segunda consulta A ejemplo.invalid resuelta desde cache -> 93.184.215.14" "sin trama UDP (tx sin cambio)" "dns cache: esperando vencimiento por ticks APIC" "dns cache: entrada A vencida por ticks" "dns respuesta tras vencimiento: ejemplo.invalid -> 93.184.215.14" "dns consulta AAAA ejemplo.invalid a 10.0.2.3" "dns respuesta AAAA: ejemplo.invalid -> 2001:0db8:4344:0000:0000:0000:0000:0001" "nombre comprimido verificado" "dns cache: segunda consulta AAAA ejemplo.invalid resuelta desde cache" CHASEOS_RUST_DNS_CACHE_OK "dns consulta A alias.ejemplo.invalid a 10.0.2.3" "dns cname: alias.ejemplo.invalid -> ejemplo.invalid (1 salto) resuelto A -> 93.184.215.14" "alias cacheado" "dns cache: guardado A alias.ejemplo.invalid ttl efectivo s 120" "dns cache: segunda consulta A alias.ejemplo.invalid resuelta desde cache -> 93.184.215.14" CHASEOS_RUST_DNS_CNAME_OK CHASEOS_RUST_DNS_CNAME_CACHE_OK "dns consulta A solo.ejemplo.invalid a 10.0.2.3" "dns cname re-consulta: respuesta solo CNAME sin registro final -> destino.ejemplo.invalid (1 salto acumulado), nueva consulta A al mismo servidor" "dns cname re-consulta: solo.ejemplo.invalid -> destino.ejemplo.invalid (1 salto, 1 re-consulta) resuelto A -> 93.184.215.15 ttl efectivo s 60" "dns cache: guardado A solo.ejemplo.invalid ttl efectivo s 60" "dns cache: segunda consulta A solo.ejemplo.invalid resuelta desde cache -> 93.184.215.15" CHASEOS_RUST_DNS_CNAME_REQUERY_OK "dns consulta A perdida.ejemplo.invalid a 10.0.2.3" "dns reintento: sin respuesta valida a perdida.ejemplo.invalid (intento 1 de 3), reenviando consulta A al mismo servidor con id nuevo" "dns reintento: perdida.ejemplo.invalid resuelto A -> 93.184.215.16 ttl s 45" "reintentos 1" "dns cache: guardado A perdida.ejemplo.invalid ttl s 45" "dns cache: segunda consulta A perdida.ejemplo.invalid resuelta desde cache -> 93.184.215.16" CHASEOS_RUST_DNS_RETRY_OK "teclado PS/2 por IRQ1 vector 41" "raton PS/2 por IRQ12 vector 52" "paquetes completos:" CHASEOS_RUST_PS2_MOUSE_OK "cursor GOP visible 16x17" "cursor pixeles verificados releyendo GOP: 106/106 si" "fondo restaurado verificado: si" "limites pantalla verificados: si" CHASEOS_RUST_CURSOR_OK "cursor    cursor GOP visible" "audio AC97 pci" "audio AC97 irq pci linea" "armada si" "codec listo si" "volumen maestro 0x0a0a" "fuente microfono" "tasas dac 48000 adc 48000 Hz" "pcm salida dma: 4800 cuadros" "tono 440 Hz" "fin de buffer si" "pcm salida irq: interrupciones dma salida" "microfono captura dma: 4800 cuadros" "rms" CHASEOS_RUST_AC97_OK "audio AC97 irq: salida" CHASEOS_RUST_AC97_IRQ_OK "usb xhci pci" "clase 0x0c0330" "xhci capacidad: version" "xhci operacion: usbcmd" "habilitado si" "xhci enable slot codigo 1" "xhci address device codigo 1" "usb descriptor dispositivo codigo 1" "usb descriptor configuracion total" "interfaz0 clase 3" "usb enumerado:" "set_configuration 1 codigo 1" "usb hid endpoint interrupcion IN" "xhci configure endpoint hid codigo 1" "usb hid set_protocol boot codigo 1" "usb hid informe boot:" "usb hid tecla verificada:" "usb hid persistente: teclado USB conectado a la terminal" "usb hid irq xhci linea" "armada si (MSI/INTx, despierta la terminal)" CHASEOS_RUST_XHCI_OK CHASEOS_RUST_USB_HID_OK CHASEOS_RUST_USB_HID_TERMINAL_OK CHASEOS_RUST_USB_HID_IRQ_OK CHASEOS_RUST_USB_HID_CAPS_OK CHASEOS_RUST_USB_HID_REPEAT_OK CHASEOS_RUST_USB_HID_LOCKS_OK CHASEOS_RUST_USB_HID_SCROLL_LOCK_OK CHASEOS_RUST_USB_HID_SCROLL_REPLAY_OK CHASEOS_RUST_USB_MOUSE_OK CHASEOS_RUST_USB_MOUSE_CURSOR_OK CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK CHASEOS_RUST_USB_MOUSE_CLICK_OK CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK CHASEOS_RUST_USB_MOUSE_DRAG_OK CHASEOS_RUST_USB_MOUSE_SELECT_OK CHASEOS_RUST_USB_MOUSE_PASTE_OK CHASEOS_RUST_TERMINAL_CUT_OK CHASEOS_RUST_USB_HID_HOTUNPLUG_OK CHASEOS_RUST_USB_HID_HOTPLUG_OK "usb teclado desconectado en caliente" "usb teclado reconectado en caliente" "re-enumerado sin re-enumerar el raton" "teclas tras reconexion" "tras-teclado-vuelto" "informes raton tras desconexion teclado" "botones consola: clic izquierdo del raton USB" "doble clic en 700 ticks" "clic consola: boton \[version\]" "doble clic consola: boton \[version\]" "doble clic intervalo ticks" "de ventana 700" "arrastrar con el boton mantenido 24 px" "arrastre consola: desde x=" "celdas resaltadas verificadas si" "clics cancelados por arrastre" "usb raton arrastre consola: completados" "seleccion consola: texto copiado al portapapeles" "portapapeles consola: bytes" "pegado portapapeles: bytes insertados" "usb raton pegado consola: pegados" "corte portapapeles: bytes cortados" "terminal corte consola: cortes" "usb raton seleccion consola: copias" "resaltado verificado si" "usb raton clic consola: encolados" "dobles activados" "usb raton desconectado en caliente" "usb raton reconectado en caliente" "usb raton reconexion en caliente: puerto" "informes tras reconexion" "tras-raton-vuelto" "usb raton desconexion en caliente: puerto" "teclas tras desconexion" "tras-raton-fuera" "usb raton cursor GOP: movimientos USB aplicados" "usb raton hid persistente: puerto" "usb raton descriptor configuracion total" "interfaz0 clase 3 proto 2" "usb raton endpoint interrupcion IN" "informes " "dx total" "botones vistos" "usb hid repeticion automatica:" "repeticiones de tecla mantenida (retardo 500 ms, intervalo 100 ms)" "usb hid caps lock si, num lock no, scroll lock no, LED por SET_REPORT codigo 1" "usb hid caps lock no, alternancias 2" "LED SET_REPORT verificados 8" "num-78" "usb hid num lock no, alternancias 2" "scroll lock no, alternancias 4" "lineas retenidas sin desplazar la consola GOP (serial intacto), congelamiento verificado si" "lineas retenidas repetidas en pantalla al apagar" "usb hid scroll lock repeticion:" "lineas repetidas en pantalla al apagar, no guardadas por tope 0, verificada si" "scroll-congelado" "ECO CAPS" "caps-off" "usb-terminal" "usb hid teclas entregadas a la terminal:" "interrupciones " "syscall int 0x80 vector 128" "syscall escribir: hola desde la puerta int 0x80" "syscall escribir devolvio bytes" "syscall ticks APIC" "syscall desconocida 999 devolvio -38" "syscall escribir longitud invalida devolvio -22" "syscall dormir 20 ticks devolvio" "syscall dormir invalido devolvio -22" "syscall pid desde anillo 0 devolvio 0" "syscall estado pid 0 devolvio -22" "syscall estado pid inventado devolvio -3" "syscall esperar pid 0 devolvio -22" "syscall esperar pid inventado devolvio -3" "syscall prioridad desde anillo 0 devolvio 0" "syscall prioridad ajustar desde anillo 0 devolvio -22" "syscall ticks cpu desde anillo 0 devolvio 0" "syscall ceder desde anillo 0 devolvio 0" CHASEOS_RUST_SYSCALL_OK "rng llamada 1 (32 bytes):" "rng llamada 2 (32 bytes):" "rng bytes distintos entre llamadas: si" "rng limites: longitud 0 devolvio -22, 257 devolvio -22, nulo devolvio -22" "rng fuente virtio-rng legacy pci" "bytes DMA totales" "rng fuente CPU: RDRAND anunciado" "RDSEED anunciado" "rng calidad: fuente fuerte presente" CHASEOS_RUST_RNG_OK "usuario anillo 3: codigo RX pagina 4 KiB" "datos RW+NX" "usuario NX: EFER.NXE si, W^X verificado releyendo PTE: si" "usuario datos RW+NX escritos y releidos desde anillo 3" CHASEOS_RUST_USER_NX_OK "usuario anillo 3: hola por int 0x80" "usuario proceso pid" "usuario salio codigo 42" "llamadas " "cs puerta 0x002b" CHASEOS_RUST_USER_RING3_OK "usuario punteros fuera de rango devolvieron -14 verificados" CHASEOS_RUST_USER_PTR_OK "usuario dormir 50 ticks verificado desde anillo 3" CHASEOS_RUST_USER_SLEEP_OK "#PF de usuario error" "programa terminado, nucleo sigue" "usuario fallo de pagina recuperado: programa terminado codigo 139" CHASEOS_RUST_USER_PF_OK "#UD de usuario" "usuario instruccion invalida recuperada: programa terminado codigo 132" "vector 6" CHASEOS_RUST_USER_UD_OK "usuario tabla de procesos" "estado 2 salida 42 llamadas " "estado 2 salida 139 llamadas 0" "estado 2 salida 132 llamadas 0" CHASEOS_RUST_USER_PID_OK "usuario estado pid" CHASEOS_RUST_USER_STATE_OK "usuario esperar pid" "devolvio salida 42" "devolvio salida 139" "devolvio salida 132" CHASEOS_RUST_USER_WAIT_OK "usuario ceder pid" "cesiones 2" CHASEOS_RUST_USER_YIELD_OK "usuario prioridad pid" "prioridad 3 (nacio 1, ajustada a 3 por llamada 10)" CHASEOS_RUST_USER_PRIO_SET_OK "usuario ticks cpu pid" "contados en anillo 3, llamada 11" CHASEOS_RUST_USER_CPU_TICKS_OK "usuario planificador orden ABABAB" "cambios 5" "salidas 41/43" CHASEOS_RUST_USER_SCHED_OK "usuario mapa propio cr3" "cambios cr3" CHASEOS_RUST_USER_MAP_OK "usuario codigo propio fisico" "direccion virtual aslr rx" "direccion virtual aslr rx" CHASEOS_RUST_USER_CODE_OK "usuario aslr bases codigo/datos" "entropia rng del nucleo + rdtsc+rtc+ticks" "usuario aslr A codigo" CHASEOS_RUST_ASLR_OK "usuario preempcion orden CDCDCD" "preempciones" "salidas 45/47 cesiones 0/0" CHASEOS_RUST_USER_PREEMPT_OK "usuario preempcion3 orden CDECDECDE" "salidas 45/47/49 cesiones 0/0/0" CHASEOS_RUST_USER_PREEMPT3_OK "usuario ronda ticks cpu C" CHASEOS_RUST_USER_PRIO_OK "usuario envejecimiento 4/1/1 espera maxima" CHASEOS_RUST_USER_AGING_OK "cargador: MALO.CHX rechazado limpio: magic no es CHX1, sin ejecutar" "cargador: GRANDE.CHX rechazado limpio: tamano de codigo fuera de rango, sin ejecutar" "cargador: programa desde FAT en anillo 3" "cargador: PROG.CHX salio codigo 77" CHASEOS_RUST_LOADER_OK "usuario ronda6 orden CDEFGHCDEFGHCDEFGH" "usuario ronda6 salidas 45/47/49/51/53/55 cesiones 0/0/0/0/0/0" CHASEOS_RUST_USER_SCHED6_OK "interrupciones de teclado contadas:" "ticks APIC" "vector 32 periodico" "ticks APIC por segundo RTC" "cuenta inicial calibrada para 1000 Hz" CHASEOS_RUST_EXCEPTION_OK "EXCEPCION CPU vector 6" "PROG.CHX cluster 12 bytes 1358" "syscall version 0x000c0085" "syscall version 0x000c0085" "syscall argumentos desde anillo 0 devolvio 0" "syscall sistema RAM usable MiB" "selector invalido devolvio -22 (llamada 14, para el init de Chase Go)" CHASEOS_RUST_INIT_SYSINFO_OK "syscall reloj fecha AAAAMMDD" "selector invalido devolvio -22 (llamada 15, fecha/hora RTC y arranque)" "usuario reloj fecha AAAAMMDD" "(llamada 15 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_CLOCK_OK "syscall registro anexado bytes" "no imprimible devolvio -22 (llamada 16, registro fechado del init)" "usuario registro lineas" "(llamada 16 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_OK "syscall leer registro total bytes" "capacidad invalida devolvio -22 (llamada 17, cola final del registro del init)" "usuario leer registro total bytes" "(llamada 17 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_READ_OK "usuario rotacion registro lineas guardadas" "rotadas fuera" "(llamada 16 con rotacion, init Chase Go)" CHASEOS_RUST_INIT_LOG_ROTATE_OK "syscall red virtio-net presente 1" "selector invalido devolvio -22 (llamada 18, red para el init)" "usuario red virtio-net presente 1" "(llamada 18 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_NET_OK "dhcp arriendo guardado para el init: ip 10.0.2.15" "syscall dhcp arriendo vigente 1 ip 10.0.2.15" "usuario dhcp arriendo vigente 1 ip 10.0.2.15" "(llamada 18 arriendo dhcp verificado en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DHCP_OK "syscall dns cache alias.ejemplo.invalid ->" "nombre invalido devolvio -22 (llamada 19, resolver DNS desde cache para el init)" "usuario dns cache alias.ejemplo.invalid ->" "(llamada 19 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DNS_CACHE_OK "red virtio-net persistente para el init" "syscall dns red init.ejemplo.invalid -> 93.184.215.17" "segunda -> 93.184.215.17" "(llamada 20, resolver DNS por la red para el init)" "usuario dns red init3.ejemplo.invalid -> 93.184.215.18" "(llamada 20 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DNS_NET_OK "syscall tcp conectar 10.0.2.100:80 devolvio 1" "puerto cero devolvio -22 (llamada 21, conectar TCP para el init)" "usuario tcp conectar 10.0.2.100:80 devolvio 1" "(llamada 21 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_TCP_OK "syscall tcp datos 10.0.2.101:8080 recibidos" "marca si" "peticion vacia devolvio -22 (llamada 22, intercambio TCP para el init)" "usuario tcp datos 10.0.2.101:8082 recibidos" "(llamada 22 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_TCP_DATA_OK "syscall dhcp renovar devolvio" "argumento invalido devolvio -22 (llamada 23, renovar arriendo DHCP para el init)" "usuario dhcp renovar devolvio" "(llamada 23 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DHCP_RENEW_OK "syscall red iniciar devolvio" "argumento invalido devolvio -22 (llamada 24, iniciar la tarjeta desde el init)" "usuario red iniciar devolvio" "(llamada 24 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_NET_START_OK "syscall red detener devolvio" "argumento invalido devolvio -22 (llamada 25, detener la tarjeta desde el init)" "usuario red detener devolvio" "(llamada 25 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_NET_STOP_OK "syscall dhcp liberar devolvio" "argumento invalido devolvio -22 (llamada 26, liberar arriendo DHCP para el init)" "usuario dhcp liberar devolvio" "(llamada 26 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DHCP_RELEASE_OK "syscall dhcp renovacion toca en s" "(llamada 18 selectores 12/13, reloj de renovacion DHCP para el init)" "usuario dhcp renovacion toca en s" "(llamada 18 selectores 12/13 verificados en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DHCP_RENEW_DUE_OK "dhcp renovacion automatica: arriendo renovado restante s" "syscall dhcp temporizador armado" "(llamada 27, temporizador automatico de renovacion DHCP para el init)" "usuario dhcp temporizador armado" "(llamada 27 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_DHCP_AUTO_RENEW_OK "syscall registro persistido bytes" "(llamada 28, persistir registro en disco para el init)" "registro disco: REGISTRO.TXT" "releido y verificado, HOLA.TXT intacto si" "usuario registro persistido bytes" "(llamada 28 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_PERSIST_OK "syscall registro recuperado total bytes" "(llamada 29, recuperar el registro persistido para el init)" "registro disco: REGISTRO.TXT leido" "cadena validada" "usuario registro recuperado total bytes" "pedazos verificados si" "(llamada 29 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_RECOVER_OK "syscall registro importado bytes" "(llamada 30, importar el registro recuperado para el init)" "usuario registro importado bytes" "(llamada 30 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_IMPORT_OK "syscall registro estadisticas bytes" "(llamada 31, estadisticas del registro para el init)" "usuario registro estadisticas bytes" "(llamada 31 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_STATS_OK "syscall registro sin persistir bytes" "limpio tras persistir 1" "(llamada 32, estado de persistencia del registro para el init)" "usuario registro sin persistir bytes" "(llamada 32 verificada en anillo 3, init Chase Go)" CHASEOS_RUST_INIT_LOG_DIRTY_OK "registro fechado: lineas" "rotadas fuera" "] rotacion registro linea 079" "] init anillo 3 listo (llamada 16)" "usuario sistema RAM usable MiB" "(llamada 14 verificada en anillo 3, init Chase Go)" "usuario nucleo vivo tras #PF de usuario: version 0x000c0085" "usuario nucleo vivo tras #PF de usuario: version 0x000c0085" "usuario nucleo vivo tras #UD de usuario: version 0x000c0085" "usuario nucleo vivo tras #UD de usuario: version 0x000c0085" "cargador: PROG.CHX bytes 1358 codigo 246 datos 1080 entrada 16" "cargador: argumentos 10 bytes: chase-init (llamada 13)" "cargador: nucleo vivo tras cargar desde FAT: version 0x000c0085" "init CHX1: argumentos chase-init" "init CHX1: sugerencia equipo humilde: solo herramientas locales o API propia; modelo local no recomendado" "cargador: INIT.CHX salio codigo 78" "cargador: init CHX1 RAM usable MiB" "salida esperada 78" CHASEOS_RUST_INIT_CHX_OK CHASEOS_RUST_LOADER_ARGS_OK "cargador: programa amplio multipagina en anillo 3" "cargador: AMPLIO.CHX bytes 27032 codigo 6000 datos 21000 entrada 5000" "cargador: AMPLIO.CHX salio codigo 83" CHASEOS_RUST_LOADER_MULTIPAGE_OK "cargador: MALOELF.ELF rechazado limpio: segmento ELF W+X no permitido, sin ejecutar" "cargador: programa ELF desde FAT en anillo 3" "cargador: PROGELF.ELF bytes 8320 codigo 512 datos 256 entrada 16 formato ELF64" "cargador: PROGELF.ELF salio codigo 84" CHASEOS_RUST_LOADER_ELF_OK "cargador: init ELF compilado en anillo 3" "cargador: INITELF.ELF salio codigo 85" CHASEOS_RUST_LOADER_ELF_TOOLCHAIN_OK "cargador: init ELF PIE relocalizado en anillo 3" "formato ELF64 ET_DYN relocalizaciones 2" "cargador: INITPIE.ELF salio codigo 86" CHASEOS_RUST_LOADER_ELF_PIE_OK "cargador: programa ancho ventana 32 paginas en anillo 3" "cargador: ANCHO.CHX bytes 80032 codigo 40000 datos 40000 entrada 39000" "cargador: ANCHO.CHX salio codigo 87" CHASEOS_RUST_LOADER_WIDE_OK "cargador: programa mega ventana 256 paginas en anillo 3" "cargador: MEGA.CHX bytes 600032 codigo 300000 datos 300000 entrada 290000" "cargador: MEGA.CHX salio codigo 88" CHASEOS_RUST_LOADER_MIB_OK "cargador: programa giga ventana 511 paginas en anillo 3" "cargador: GIGA.CHX bytes 1400032 codigo 700000 datos 700000 entrada 690000" "cargador: GIGA.CHX salio codigo 89" CHASEOS_RUST_LOADER_2MIB_OK "cargador: ELF forma Go PIE relocalizado en anillo 3" "formato ELF64 ET_DYN relocalizaciones 6000" "cargador: GOPIE.ELF salio codigo 90" CHASEOS_RUST_LOADER_GO_PIE_OK "cargador: AUXV.ELF pila Linux argc 2" "cargador: pila Linux argc argv envp auxv verificada en anillo 3" "cargador: AUXV.ELF salio codigo 91" CHASEOS_RUST_LOADER_AUXV_OK "cargador: syscall Linux write verificado en anillo 3" "cargador: syscall Linux write fd 2 verificado" "cargador: SYSCALL.ELF salio codigo 92 llamadas 7 cs puerta 0x0043" "cargador: entrada syscall Linux STAR/LSTAR/SFMASK EFER.SCE verificada" CHASEOS_RUST_LINUX_SYSCALL_OK "cargador: TLS Linux arch_prctl FS verificado en anillo 3" "cargador: TLS.ELF salio codigo 93 llamadas 13 cs puerta 0x0043" "cargador: TLS Linux arch_prctl ARCH_SET_FS/ARCH_GET_FS verificado" CHASEOS_RUST_LINUX_TLS_OK "cargador: mmap Linux anonimo verificado en anillo 3" "cargador: write desde la arena mmap verificado" "cargador: MMAP.ELF salio codigo 94 llamadas 23 cs puerta 0x0043" "cargador: mmap Linux anonimo mmap/mprotect/munmap verificado" "cargador: futex Linux WAIT/WAKE verificado en anillo 3" "cargador: FUTEX.ELF salio codigo 95 llamadas 23 cs puerta 0x0043" "cargador: futex Linux WAIT/WAKE minimo verificado" CHASEOS_RUST_LINUX_FUTEX_OK "cargador: reloj Linux clock_gettime/nanosleep verificado en anillo 3" "cargador: RELOJ.ELF salio codigo 96 llamadas 19 cs puerta 0x0043" "cargador: reloj Linux clock_gettime/nanosleep/sched_yield/getpid/gettid verificado" CHASEOS_RUST_LINUX_RELOJ_OK "cargador: getrandom Linux verificado en anillo 3" "cargador: AZAR.ELF salio codigo 97 llamadas 10 cs puerta 0x0043" "cargador: getrandom Linux verificado, servicio de entropia con tope 256 declarado" CHASEOS_RUST_LINUX_ALEATORIO_OK "cargador: hilos Linux set_tid_address/set_robust_list/get_robust_list verificado en anillo 3" "cargador: clear_child_tid escrito 0 al salir" "cargador: HILOS.ELF salio codigo 98 llamadas 20 cs puerta 0x0043" "cargador: hilos Linux preparacion clone verificada, sin hilos de verdad todavia" "cargador: identidad Linux uname/sysinfo/uid/gid/prctl verificado en anillo 3" "cargador: IDENT.ELF salio codigo 99" "cargador: identidad Linux uname/sysinfo/uid/gid/prctl verificada, sin usuarios todavia" CHASEOS_RUST_LINUX_IDENTIDAD_OK "cargador: afinidad Linux sched_getaffinity/sched_setaffinity/getcpu verificado en anillo 3" "cargador: AFIN.ELF salio codigo 100 llamadas 32 cs puerta 0x0043" "cargador: afinidad Linux sched_getaffinity/sched_setaffinity/getcpu verificada, una sola CPU de usuario todavia" "cargador: limites Linux getrlimit/setrlimit/prlimit64 verificado en anillo 3" "cargador: limites Linux getrlimit/setrlimit/prlimit64 verificados, guardados sin aplicar como freno todavia" "cargador: senales Linux rt_sigaction/rt_sigprocmask/sigaltstack verificado en anillo 3" "cargador: senales Linux rt_sigaction/rt_sigprocmask/sigaltstack verificadas, guardadas sin entrega de senales todavia" "cargador: madvise Linux verificado en anillo 3" "cargador: madvise Linux verificado, DONTNEED/FREE vuelven a cero sin desmapear" "cargador: descriptores Linux close/dup/dup2/dup3/fcntl/ioctl verificado en anillo 3" "cargador: write por dup de stdout verificado" "cargador: descriptores Linux verificados, tabla de consola por proceso sin tty todavia" "cargador: tuberias Linux pipe/pipe2/read/write verificado en anillo 3" "cargador: tuberias Linux pipe/pipe2/read/write verificadas, bufer en memoria sin SIGPIPE todavia" "EPOLL.ELF cluster 4200" "cargador: epoll Linux epoll_create1/epoll_ctl/epoll_wait verificado en anillo 3" "cargador: EPOLL.ELF salio codigo 106" "cargador: epoll Linux epoll_create1/epoll_ctl/epoll_wait/epoll_pwait verificadas, nivel disparado sin bloqueo real todavia" CHASEOS_RUST_LINUX_AFINIDAD_OK CHASEOS_RUST_LINUX_LIMITES_OK CHASEOS_RUST_LINUX_SENALES_OK CHASEOS_RUST_LINUX_MADVISE_OK CHASEOS_RUST_LINUX_FD_OK CHASEOS_RUST_LINUX_TUBERIA_OK CHASEOS_RUST_LINUX_EPOLL_OK "EVFD.ELF cluster 4300" "cargador: eventfd Linux eventfd2 verificado en anillo 3" "cargador: EVFD.ELF salio codigo 107" "cargador: eventfd Linux eventfd2 verificado, contador y semaforo sin bloqueo real todavia" "POLL.ELF cluster 4400" "cargador: poll Linux poll/ppoll verificado en anillo 3" "cargador: POLL.ELF salio codigo 108" "cargador: poll Linux poll/ppoll verificadas, listos reales sin bloqueo real todavia" CHASEOS_RUST_LINUX_POLL_OK "SELECT.ELF cluster 4500" "TIMER.ELF cluster 4600" "VEC.ELF cluster 4700" "MEMFD.ELF cluster 4800" "cargador: memfd Linux memfd_create/lseek/ftruncate verificado en anillo 3" "cargador: MEMFD.ELF salio codigo 112" "cargador: memfd Linux memfd_create/lseek/ftruncate verificadas, archivo buscable en memoria con sellos" "STAT.ELF cluster 4900" "cargador: metadatos Linux fstat/newfstatat/statx verificado en anillo 3" "cargador: STAT.ELF salio codigo 113" "cargador: metadatos Linux fstat/newfstatat/statx verificados, descriptores y raiz declarada sin namespace de archivos todavia" "PREAD.ELF cluster 5000" "cargador: pread Linux pread64/pwrite64 verificado en anillo 3" "cargador: PREAD.ELF salio codigo 114" "cargador: pread Linux pread64/pwrite64 verificados, offset explicito sobre memfd sin mover la posicion y preadv2/pwritev2 desde M-595" "PREADV.ELF cluster 5100" "cargador: preadv Linux preadv/pwritev verificado en anillo 3" "cargador: PREADV.ELF salio codigo 115" "cargador: preadv Linux preadv/pwritev verificados, vectores iovec con offset explicito sobre memfd y preadv2/pwritev2 desde M-595" "PREADV2.ELF cluster 5200" "cargador: preadv2 Linux preadv2/pwritev2 verificado en anillo 3" "cargador: PREADV2.ELF salio codigo 116" "FTRUNC.ELF cluster 5300" "cargador: ftruncate Linux ftruncate verificado en anillo 3" "cargador: FTRUNC.ELF salio codigo 117" "cargador: ftruncate Linux ftruncate verificado, encoger descarta y crecer rellena en cero sin mover la posicion sobre memfd" "FALLOC.ELF cluster 5400" "cargador: fallocate Linux fallocate verificado en anillo 3" "cargador: FALLOC.ELF salio codigo 118" "cargador: fallocate Linux fallocate verificado, asignar crece o guarda el tamano y punchar pone ceros sin mover la posicion sobre memfd" "cargador: select Linux select/pselect6 verificado en anillo 3" "cargador: SELECT.ELF salio codigo 109" "cargador: TIMER.ELF salio codigo 110" "cargador: VEC.ELF salio codigo 111" "cargador: select Linux select/pselect6 verificadas, listos reales sin bloqueo real todavia" CHASEOS_RUST_LINUX_SELECT_OK CHASEOS_RUST_LINUX_TIMERFD_OK CHASEOS_RUST_LINUX_IOVEC_OK CHASEOS_RUST_LINUX_MEMFD_OK CHASEOS_RUST_LINUX_STAT_OK CHASEOS_RUST_LINUX_PREAD_OK CHASEOS_RUST_LINUX_PREADV_OK CHASEOS_RUST_LINUX_PREADV2_OK CHASEOS_RUST_LINUX_FTRUNCATE_OK CHASEOS_RUST_LINUX_FALLOCATE_OK CHASEOS_RUST_LINUX_FSYNC_OK CHASEOS_RUST_LINUX_ACONSEJAR_OK CHASEOS_RUST_LINUX_MSYNC_OK CHASEOS_RUST_LINUX_BRK_OK CHASEOS_RUST_LINUX_MLOCK_OK CHASEOS_RUST_LINUX_EVENTFD_OK CHASEOS_RUST_LINUX_HILOS_OK CHASEOS_RUST_LINUX_MMAP_OK CHASEOS_RUST_LINUX_GETPPID_OK "padre Linux verificado, getppid 1 el init del nucleo" CHASEOS_RUST_LINUX_CLOCK_GETRES_OK "resolucion reloj Linux verificada, REALTIME 1 s RTC y monotonico 1 ms APIC" CHASEOS_RUST_LINUX_CLOCK_NANOSLEEP_OK "dormir reloj Linux verificado, relativo y abstime REALTIME/MONOTONIC/BOOTTIME duermen de verdad" CHASEOS_RUST_LINUX_GETTIMEOFDAY_OK "hora pared Linux verificada, RTC resolucion 1 s usec 0 y zona 0,0 como el Linux real" ; do
  grep -q "$expected" "$TMP/serial.log" || {
    echo "FALLO: no se vio: $expected" >&2; exit 1; }
done
# Segunda medicion: tras aplicar la cuenta calibrada, un segundo
# RTC debe dar ~1000 ticks; si no, la calibracion no se aplico.
# Rango estricto por defecto (900-1100, el de CI). En un
# anfitrion saturado el tiempo del huesped se dilata y se han
# medido ~530 ticks/s con los 44 marcadores presentes (M-442);
# solo para ese caso declarado se puede ensanchar con
# CHASEOS_TICKS_MIN/CHASEOS_TICKS_MAX, nunca en CI.
awk -v min="${CHASEOS_TICKS_MIN:-900}" -v max="${CHASEOS_TICKS_MAX:-1100}" \
  '/ticks APIC por segundo RTC:/{n++; v=$6} END{
  if (n < 2 || v < min || v > max) {
    print "FALLO: segunda medicion tras calibrar: " v " ticks/s" > "/dev/stderr"; exit 1
  }
  print "segunda medicion tras calibrar: " v " ticks/s (meta 1000)"
}' "$TMP/serial.log"
python3 -c "import sys; d=open(sys.argv[1],'rb').read(); assert b'init3' in d and b'ejemplo' in d and d[2] & 1, d" "$TMP/dns-request.log" || { echo "FALLO: el servidor DNS local no recibio la consulta de anillo 3 del kernel" >&2; exit 1; }
echo "servidor DNS local recibio las consultas del kernel (ultima: A init3.ejemplo.invalid, la llamada 20 desde anillo 3 M-502)"
# M-442 + M-445 + M-446 + M-447 + M-448: exactamente A + A
# tras vencimiento + AAAA + A del alias CNAME + A-SOLO
# (CNAME pelado) + A-DESTINO (la re-consulta) + A-PERDIDA
# x2 (la dejada caer y el reintento) por la red; las
# segundas consultas de ejemplo.invalid, del alias, de
# solo.ejemplo.invalid y de perdida.ejemplo.invalid salieron de
# cache sin trama UDP.
python3 -c "import sys; d=open(sys.argv[1]).read().split(); assert d == ['A', 'A', 'AAAA', 'A-CNAME', 'A-SOLO', 'A-DESTINO', 'A-PERDIDA', 'A-PERDIDA', 'A-INIT', 'A-INIT3'], d" "$TMP/dns-count.log" || { echo "FALLO: conteo DNS por la red no es A,A,AAAA,A-CNAME,A-SOLO,A-DESTINO,A-PERDIDA,A-PERDIDA,A-INIT,A-INIT3 (cache/CNAME/re-consulta/reintento/llamada 20 no demostrados)" >&2; exit 1; }
echo "conteo DNS por la red: A, A tras vencimiento, AAAA, A-CNAME alias, A-SOLO cname pelado, A-DESTINO re-consulta, A-PERDIDA dejada caer + reintento, A-INIT llamada 20 anillo 0, A-INIT3 llamada 20 anillo 3 (aciertos de cache sin trama)"
grep -q "GET / HTTP/1.0" "$TMP/tcp-request.log" || {
  echo "FALLO: el servidor local no recibio el GET del kernel" >&2; exit 1; }
echo "servidor TCP local recibio: $(head -n 1 "$TMP/tcp-request.log")"
# M-504/M-505: con datos, las conexiones del init si
# llegan al servidor del anfitrion por guestfwd: se exigen
# las 4 (red, llamada 22 anillo 0, anillo 3 de la primera
# corrida de `usuario` y repeticion del nucleo) y cada
# ruta por nombre. La segunda corrida de `usuario` sale
# 99 por verificaciones de una sola vez (medido, ya en
# M-503) y no repite el intercambio. Las vacias de la
# llamada 21 siguen sin reenviarse (M-503).
python3 -c "import sys; d=int(open(sys.argv[1]).read().strip()); assert d == 4, d" "$TMP/tcp-count.log" || { echo "FALLO: conteo TCP no es 4 (red + llamada 22 anillo 0 + anillo 3 + repeticion)" >&2; exit 1; }
python3 -c "import sys; d=open(sys.argv[1],'rb').read(); assert d.count(b'GET / HTTP/1.0') == 1 and d.count(b'GET /init0 ') == 1 and d.count(b'GET /init3 ') == 1 and d.count(b'GET /init3k ') == 1, d" "$TMP/tcp-requests.log" || { echo "FALLO: rutas TCP del init no son /, /init0, /init3, /init3k" >&2; exit 1; }
echo "conteo TCP en el servidor local: $(cat "$TMP/tcp-count.log") con rutas /, /init0 (llamada 22 anillo 0), /init3 (anillo 3) y /init3k (repeticion del nucleo); las vacias de la llamada 21 no se reenvian"
# Etapa 11b (M-416): backend none a proposito. El backend wav
# graba la salida pero no ofrece entrada, y con el la captura
# de microfono nunca avanza (medido: estado 0x0000 hasta el
# tope); none entrega silencio de entrada y descarta la
# salida, asi el DMA completa en ambos sentidos y la evidencia
# es el fin de buffer verificado por el kernel en los dos.
python3 - "$TMP/disco.img" <<'PYFATW'
import struct, sys
img = open(sys.argv[1], "rb").read()
bps = struct.unpack_from("<H", img, 11)[0]
spc, reservados, nfats = img[13], struct.unpack_from("<H", img, 14)[0], img[16]
raiz_ent = struct.unpack_from("<H", img, 17)[0]
spf = struct.unpack_from("<H", img, 22)[0]
raiz = (reservados + nfats * spf) * bps
datos = raiz + raiz_ent * 32
entradas = {}
for i in range(raiz_ent):
    e = img[raiz + i * 32: raiz + i * 32 + 32]
    if e[0] == 0x00:
        break
    if e[0] == 0xE5 or e[11] == 0x0F:
        continue
    entradas[e[0:11]] = (struct.unpack_from("<H", e, 26)[0],
                         struct.unpack_from("<I", e, 28)[0])
assert entradas[b"HOLA    TXT"] == (2, 1500), entradas
cluster, size = entradas[b"PRUEBA  TXT"]
esperado = b"CHASEOS-FAT-WRITE-M442 diario: datos, FAT, directorio; relectura verificada.\n"
assert size == len(esperado), size
base = datos + (cluster - 2) * spc * bps
assert img[base:base + size] == esperado
assert img[base + size:base + spc * bps] == bytes(spc * bps - size)
for f in range(nfats):
    fat = (reservados + f * spf) * bps
    assert struct.unpack_from("<H", img, fat + cluster * 2)[0] == 0xFFFF
# M-512: REGISTRO.TXT persistido por la llamada 28. El
# cluster 4, liberado por la reescritura de PRUEBA.TXT, lo
# reusa el registro: ya no se exige libre, se exige la
# cadena completa y coherente en ambas FAT y el contenido
# del registro rotado (empieza en "[", termina en salto y
# trae la ultima linea de rotacion) leido de la imagen.
rcluster, rsize = entradas[b"REGISTROTXT"]
assert 1024 < rsize <= 4096, rsize
cadena = []
c = rcluster
while True:
    assert 2 <= c and c not in cadena, cadena
    cadena.append(c)
    sig = struct.unpack_from("<H", img, reservados * bps + c * 2)[0]
    if sig >= 0xFFF8:
        break
    c = sig
assert len(cadena) == -(-rsize // (spc * bps)), (cadena, rsize)
for f in range(nfats):
    fat = (reservados + f * spf) * bps
    for i, c in enumerate(cadena):
        esperado_sig = cadena[i + 1] if i + 1 < len(cadena) else 0xFFFF
        assert struct.unpack_from("<H", img, fat + c * 2)[0] == esperado_sig
contenido = b"".join(
    img[datos + (c - 2) * spc * bps: datos + (c - 1) * spc * bps]
    for c in cadena)[:rsize]
assert contenido[:1] == b"[" and contenido[-1:] == b"\n", contenido[:40]
assert b"rotacion registro linea 079" in contenido
print("anfitrion: PRUEBA.TXT en cluster", cluster, "y REGISTRO.TXT", rsize,
      "bytes en cadena", cadena, "verificados en la imagen, FAT x%d coherentes, HOLA.TXT intacto" % nfats)
PYFATW
echo "PRUEBA QEMU OK: nucleo hibrido M-679 (personality estilo Linux: personality 135 por proceso nace 0 PER_LINUX consulta 0xffffffff sin cambiar fijar devuelve anterior y guarda tal cual truncado a 32 bits medido con syscall cruda en el Linux real extra ignorados PERSONA.ELF en anillo 3 saliendo 159 y restaurando 0 marcador CHASEOS_RUST_LINUX_PERSONALITY_OK version 0x000C0085) sobre M-676 (getdents clasico raiz estilo Linux: getdents 78 sobre el descriptor de la unica raiz declarada sin namespace todavia, complemento clasico de getdents64 217 de M-640 con la misma posicion del descriptor, medido con syscall cruda en el Linux real sobre directorio vacio: dos entradas linux_dirent de 24 bytes 48 en total nombre en el byte 18 tipo directorio 4 en el ultimo byte 23 inodo 1 d_off 1 tras punto y 2147483647 tras punto-punto siguiente llamada 0 y al final 0 antes de mirar el buffer, buffer de 24 a 47 da solo la primera y deja la posicion en 1, menor de 24 o cuenta negativa -22 sin mover, fd malo -9 no directorio -20 O_PATH -9 buffer nulo o malo -14 sin mover, posicion compartida con getdents64 y lseek rebobina, duplicado comparte posicion, extra ignorados, DENTS.ELF en anillo 3 saliendo 158, marcador CHASEOS_RUST_LINUX_GETDENTS_CLASICO_OK y el previo de getdents64 CHASEOS_RUST_LINUX_GETDENTS_OK intacto, UTIME/STATR/CREAT/NODO/DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 157/156/155/154/153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0084) sobre M-675 (utime clasico raiz estilo Linux: utime 132 sobre la unica raiz declarada sin namespace todavia, complemento clasico de utimes/futimesat/utimensat M-653 con el mismo estado de tiempos, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: utimbuf dos time_t segundos exactos nsec 0 nulo ahora en ambos negativo se guarda 0 por barra punto punto-punto doble barra barra final barra-punto y barra-punto-punto archivo real 0 enlace se sigue y cambia destino colgante -2 aqui sin namespace ni enlaces por ruta ausente sigue -2 declarado archivo con barra final o como componente -20 en el real aqui ausente sigue -2 declarado vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 255 exactos ausente -2 bufer malo -14 manda antes que la ruta ausente vacia nula o larga con bufer malo dan -14 primero extra ignorados error no mueve tiempos, UTIME.ELF en anillo 3 saliendo 157 y restaurando raiz 0/0, marcador CHASEOS_RUST_LINUX_UTIME_OK, STATR/CREAT/NODO/DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 156/155/154/153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0084) sobre M-674 (stat/lstat raiz estilo Linux: stat 4 y lstat 6 sobre la unica raiz declarada sin namespace todavia, la raiz no es enlace simbolico y ambas la describen igual directorio 040755 ino 1 nlink 2 tamano 4096 sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: directorio 0 por barra punto punto-punto doble barra barra final barra-punto y barra-punto-punto identico en stat y lstat, archivo real 0 con su modo y tamano enlace stat lo sigue y lstat describe el enlace 0120777 colgante stat -2 y lstat 0 aqui sin namespace ni enlaces por ruta ausente sigue -2 en ambas declarado, archivo con barra final o como componente -20 en el real aqui ausente sigue -2 declarado, vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 255 exactos ausente -2 destino nulo o malo -14 solo tras resolver la ruta ausente vacia o larga con destino malo da su error primero extra ignorados, STATR.ELF en anillo 3 saliendo 156 sin mover estado, marcador CHASEOS_RUST_LINUX_STAT_RUTA_OK, CREAT/NODO/DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 155/154/153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0084) sobre M-672 (creat raiz estilo Linux: creat 85 sobre la unica raiz declarada sin namespace todavia, la raiz es directorio y todo lo que resuelve a ella da -21 EISDIR sin archivo nuevo que crear ni truncar sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: directorio -21 por barra punto punto-punto doble barra y barra final con cualquier modo 0 0644 -1 y enorme el modo no se valida solo manda al crear tampoco manda sobre ruta vacia nula o larga, archivo existente real se trunca a 0 y se abre de escritura nombre nuevo real si se crea con modo y umask 0640 queda 0640 0777 con umask 077 queda 0700 modo 0 queda 0 -1 y enorme guardan bits bajos con setuid/setgid/sticky enlace se sigue y trunca el destino colgante crea el destino y 255 exactos si se crea aqui sin namespace ausente sigue -2 declarado, barra final sobre nombre nuevo -21 en el real aqui ausente sigue -2 declarado archivo como componente -20 aqui ausente sigue -2 declarado vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 extra ignorados, CREAT.ELF en anillo 3 saliendo 155 sin mover estado marcador CHASEOS_RUST_LINUX_CREAT_OK, NODO/DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 154/153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0081, capa Linux suma creat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-671 (nodo especial raiz estilo Linux: mknod 133 y mknodat 259 sobre la unica raiz declarada sin namespace todavia, todo lo que resuelve a la raiz ya existe y da -17 EEXIST sin nodo nuevo que crear sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: el modo se valida primero y entero truncado a u32 tipo valido 0 010000 fifo 020000 caracter 060000 bloque 0100000 regular 0140000 socket, tipo 040000 directorio -1 EPERM mandando incluso sobre ruta nula vacia o larga y sobre el dirfd y cualquier otro tipo -22 EINVAL tambien mandando primero, con modo valido existente -17 por barra punto punto-punto doble barra y barra final tambien archivo enlace y colgante, nombre nuevo real si se crea fifo regular sin tipo socket y 255 exactos con modo y no-umask aqui sin namespace ausente sigue -2 declarado caracter y bloque a nombre nuevo -1 en el contenedor medido sin capacidad de dispositivos aqui ausente -2 declarado, barra final sobre nombre nuevo -2 archivo como componente -20 aqui ausente -2 declarado vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 dev y extra ignorados, mknodat tras el modo ruta vacia -2 y nula -14 antes que el dirfd dirfd malo relativo -9 tambien con componente largo absoluto ignora dirfd consola relativa -20 dirfd directorio y O_PATH valen dirfd truncado a int, NODO.ELF en anillo 3 saliendo 154 sin mover estado marcador CHASEOS_RUST_LINUX_MKNOD_OK, DURO/SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 153/152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0080, capa Linux suma mknod/mknodat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-669 (enlace duro raiz estilo Linux: link 86 y linkat 265 sobre la unica raiz declarada sin namespace todavia, la raiz es directorio y enlazarla duro da -1 EPERM y el destino que ya existe da -17 EEXIST sin archivo que enlazar sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: archivo a nombre nuevo si se crea 255 exactos tambien y a existente -17 enlace simbolico sin seguir se copia y con AT_SYMLINK_FOLLOW se sigue aqui sin archivos ni enlaces por ruta sin exito declarado, directorio a nombre nuevo -1 por punto punto-punto doble barra y barra final barra a nombre nuevo -18 EXDEV en el real por cruce de montaje aqui una sola raiz declarado -1, destino existente -17 mandando sobre el -1 destino ausente con barra final o componente despues -2 vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 extra ignorados, la ruta vieja se resuelve antes que la nueva vieja ausente o larga manda sobre nueva vacia nula o larga, linkat banderas truncadas a u32 solo 0 y 0x400 AT_SYMLINK_FOLLOW otra -22 EINVAL mandando primero incluso con ruta nula o vacia, dirfd malo relativo -9 en cualquiera de las dos rutas tambien con componente largo ruta vacia -2 y nula -14 antes que su dirfd absoluto ignora dirfd consola relativa -20 dirfd directorio y O_PATH valen dirfd truncado a int, DURO.ELF en anillo 3 saliendo 153 sin mover estado marcador CHASEOS_RUST_LINUX_LINK_OK, SIMBOL/RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 152/151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007F, capa Linux suma link/linkat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-668 (enlace simbolico raiz estilo Linux: symlink 88 y symlinkat 266 sobre la unica raiz declarada sin namespace todavia, crear el enlace donde la ruta ya existe da -17 EEXIST y no hay nombre nuevo que crear sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: linkpath existente -17 por barra punto punto-punto doble barra barra final directorio archivo enlace y colgante, nombre nuevo real si se crea tambien colgante aqui sin namespace sin exito declarado ausente sigue -2, barra final sobre nombre nuevo -2 archivo como componente -20 aqui ausente sigue -2 declarado, vacia/ausente -2 nula/mala -14 componente mayor de 255 -36 255 exactos si se crea en el real extra ignorados, objetivo validado primero y entero vacio -2 nulo/malo -14 mas de 4095 -36 4095 exactos y componente de 300 valen destino colgante vale mandando sobre linkpath existente vacio nulo o largo y sobre el dirfd, symlinkat tras el objetivo linkpath vacia -2 y nula -14 antes que el dirfd dirfd malo relativo -9 tambien con componente largo absoluto ignora dirfd consola relativa -20 dirfd directorio y O_PATH valen dirfd truncado a int, SIMBOL.ELF en anillo 3 saliendo 152 sin mover estado marcador CHASEOS_RUST_LINUX_SYMLINK_OK, RENOMBR/CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 151/150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007E) sobre M-666 (renombrar raiz estilo Linux: rename 82 renameat 264 y renameat2 316 sobre la unica raiz declarada sin namespace todavia, la raiz no se puede mover ni ser destino y da -16 EBUSY y no hay nombre nuevo que crear sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: renombrar punto o punto-punto a cualquier cosa -16 EBUSY y cualquier cosa a punto o punto-punto -16, barra a barra -16 y barra a otro nombre -18 EXDEV en el real cruce de montaje aqui una sola raiz sin otro montaje declarado -16 para todo lo que resuelve a la raiz, directorio o archivo real si se renombra sobre directorio vacio o archivo se reemplaza directorio sobre archivo -20 ENOTDIR archivo sobre directorio -21 EISDIR enlace se mueve el enlace aqui sin namespace sin exito declarado, vacia/ausente -2 ENOENT nula/mala -14 EFAULT mandando sobre el ocupado componente mayor de 255 -36 ENAMETOOLONG 255 exactos si vale en el real archivo como componente -20 aqui ausente sigue -2 declarado extra ignorados, orden banderas renameat2 primero luego ruta vieja vacia -2 y nula -14 antes que su dirfd su dirfd ruta nueva y su dirfd si cualquiera resuelve a la raiz -16 manda sobre el error de la otra y entre ausente y largo manda la vieja, renameat dirfd malo relativo -9 EBADF tambien con componente largo absoluto ignora dirfd consola relativa -20 ENOTDIR dirfd directorio y O_PATH valen dirfd truncado a int, renameat2 banderas truncadas a u32 validas 0 1 NOREPLACE 2 EXCHANGE 4 WHITEOUT y 5 NOREPLACE+WHITEOUT invalidas 3 6 7 8 y -1 dan -22 EINVAL mandando primero incluso con ruta nula vacia o dirfd malo y con validas la raiz sigue -16, RENOMBR.ELF en anillo 3 saliendo 151 sin mover estado, CREAR/BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 150/149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007D, marcador CHASEOS_RUST_LINUX_RENAME_OK, capa Linux suma rename/renameat/renameat2 pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-663 (creacion directorio raiz estilo Linux: mkdir 83 y mkdirat 258 sobre la unica raiz declarada sin namespace todavia, todo lo que resuelve a la raiz ya existe y da -17 EEXIST y no hay directorio nuevo que crear sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: mkdir de existente -17 EEXIST por barra punto punto-punto doble barra y barra final tambien sobre archivo regular y enlace a directorio modo ignorado si ya existe 0 0777 0107777 -1 y enorme todos -17, directorio nuevo real si se crea con modo y no-umask 0777 con umask 022 queda 0755 con umask 077 queda 0700 modo 0 queda 0 -1 y 0107777 quedan 01755 sticky guardado setuid/setgid quitados aqui sin namespace sin exito declarado, vacia/ausente -2 ENOENT nula/mala -14 EFAULT componente mayor de 255 -36 ENAMETOOLONG 255 exactos si se crea en el real archivo como componente -20 ENOTDIR archivo con barra final -17 aqui ausente sigue -2 declarado extra ignorados, mkdirat dirfd malo relativo -9 EBADF tambien con componente largo manda sobre -36 pero vacia -2 antes absoluto ignora dirfd nula/mala -14 antes consola relativa -20 ENOTDIR dirfd directorio y O_PATH valen dirfd truncado a int, CREAR.ELF en anillo 3 saliendo 150 sin mover estado, BORRAR/TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 149/148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007C, marcador CHASEOS_RUST_LINUX_MKDIR_OK, capa Linux suma mkdir/mkdirat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-662 (borrado raiz estilo Linux: rmdir 84 unlink 87 y unlinkat 263 sobre la unica raiz declarada sin namespace todavia, la raiz es el unico directorio y nada se borra sin fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: unlink de directorio -21 EISDIR por barra punto punto-punto y barra final enlace a directorio si se borra aqui sin enlaces declarado, rmdir distingue forma del ultimo componente solo barras -16 EBUSY punto al final -22 EINVAL punto-punto al final -39 ENOTEMPTY tambien con dirfd en unlinkat AT_REMOVEDIR, directorio vacio y archivo regular reales si se borran aqui ninguno por ruta declarado, vacia/ausente -2 ENOENT nula/mala -14 EFAULT componente mayor de 255 -36 ENAMETOOLONG archivo como componente -20 ENOTDIR aqui ausente sigue -2 declarado extra ignorados, unlinkat banderas truncadas a int solo 0x200 AT_REMOVEDIR otra -22 manda primero incluso con ruta nula o ausente dirfd malo relativo -9 EBADF pero vacia -2 antes absoluto ignora dirfd nula -14 antes consola relativa -20 ENOTDIR dirfd directorio y O_PATH valen dirfd truncado a int, BORRAR.ELF en anillo 3 saliendo 149 sin mover estado, TRUNCAR/TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 148/147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007B, marcador CHASEOS_RUST_LINUX_UNLINK_OK, capa Linux suma rmdir/unlink/unlinkat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-659 (truncar raiz estilo Linux: truncate 76 por ruta complemento de ftruncate 77 sobre la unica raiz declarada sin namespace todavia, la raiz es directorio y no hay exito que fingir, medido con syscall cruda en el Linux real sobre directorio temporal propio uid 0: directorio con longitud 0 5 o enorme 2^62 da -21 EISDIR tambien punto punto-punto enlace a directorio y barra final, archivo regular de contraste acepta 5 0 100 2^62 y 2^63-1 con tamano exacto aqui sin archivo regular por ruta declarado, longitud negativa -22 EINVAL manda primero antes de resolver ruta directorio vacia ausente nula mala y no-directorio con -1 dan -22, vacia/ausente -2 ENOENT nula/mala -14 EFAULT fifo y dev-null -22 componente mayor de 255 -36 ENAMETOOLONG archivo con barra final o como componente -20 ENOTDIR aqui ausente sigue -2 declarado extra ignorados, TRUNCAR.ELF en anillo 3 saliendo 148 sin mover estado, TIEMPOS/CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 147/146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C007A, marcador CHASEOS_RUST_LINUX_TRUNCATE_OK, capa Linux suma truncate pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-653 (tiempos raiz estilo Linux: utimes 235 futimesat 261 y utimensat 280 sobre la unica raiz declarada sin namespace todavia, atime/mtime viven en estado del kernel y stat/statx los describen con sec+nsec y la consola guarda los suyos, antes de fijarlos stat describe nacimiento y fijar 0 se ve 0 ctime queda nacimiento, medido con syscall cruda en el Linux real sobre directorio temporal propio: utimensat guarda sec+nsec exactos UTIME_OMIT no toca ese lado e ignora su sec UTIME_NOW y nulo ponen ahora RTC 1 s nsec 0 nsec 1000000000 -1 u OMIT+2 dan -22 sin parcial despues de resolver ruta/dirfd sec negativo se guarda vacia sin EMPTY_PATH -2 incluso con dirfd malo vacia con 0x1000 actua sobre el dirfd AT_FDCWD raiz directorio y O_PATH valen consola guarda malo -9 ausente -2 nula/mala -14 puntero de tiempos malo -14 manda antes que ruta/dirfd banderas solo 0x100 NOFOLLOW y 0x1000 EMPTY_PATH truncadas a int otra -22 manda primero incluso con ruta nula/ausente dirfd malo relativo -9 consola relativa -20 absoluto ignora dirfd dirfd truncado a int extra ignorados otro descriptor -95 declarado, utimes timeval usec como nsec=usec*1000 nulo ahora usec 1000000 o -1 -22 sin parcial y manda antes que la ruta puntero malo -14 tambien antes vacia/ausente -2 nula -14 con tiempos validos, futimesat como utimes con dirfd vacia siempre -2 sin EMPTY_PATH usec malo -22 manda antes que dirfd/ruta nulo ahora relativo a directorio ok consola relativa -20 absoluto ignora dirfd, TIEMPOS.ELF en anillo 3 saliendo 147 y restaurando 0/0 fijo, CHOWN/CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 146/145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0079, marcador CHASEOS_RUST_LINUX_UTIMENS_OK, capa Linux suma utimes/futimesat/utimensat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-647 (dueno raiz estilo Linux: chown 92 fchown 93 lchown 94 y fchownat 260 sobre la unica raiz declarada sin namespace todavia, el dueno vive en estado del kernel nace 0/0 y stat/statx lo describen y la consola guarda el suyo, medido con syscall cruda en el Linux real sobre directorio temporal propio: uid/gid truncados a 32 bits -1 no cambia ese lado -2 da -22 EINVAL sin parcial y despues de resolver ruta o descriptor vacia/ausente -2 nula/mala -14 chown con modo 047777 no limpia setuid/setgid/sticky con uid 0 lchown igual que chown en la raiz que no es enlace, fchown directorio y consola guardan dueno malo/O_PATH -9 fd truncado a int otro descriptor -95 declarado, fchownat banderas validadas primero solo 0x100 NOFOLLOW y 0x1000 EMPTY_PATH truncadas a int otra -22 incluso con ruta nula/ausente/dirfd malo vacia con 0x1000 actua sobre el dirfd AT_FDCWD raiz directorio y O_PATH valen consola cambia su dueno malo -9 vacia sin 0x1000 -2 incluso con dirfd malo dirfd malo relativo -9 consola relativa -20 pero vacia -2 absoluto ignora dirfd dirfd truncado a int extra ignorados, CHOWN.ELF en anillo 3 saliendo 146 y restaurando 0/0, CHMOD/ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 145/144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0078, marcador CHASEOS_RUST_LINUX_CHOWN_OK, capa Linux suma chown/fchown/lchown/fchownat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-646 (permisos raiz estilo Linux: chmod 90 fchmod 91 y fchmodat 268 sobre la unica raiz declarada sin namespace todavia, el modo vive en estado del kernel nace 0755 y stat lo describe 040000|modo y access da 0 incluso con 0000 como el Linux medido con uid 0 sin usuarios todavia, medido con syscall cruda en el Linux real sobre directorio temporal propio: modo truncado a mode_t de 32 bits y enmascarado a 07777 sin error jamas 010000 da 0000 -1 da 07777 tipo incluido descartado setuid/setgid/sticky guardados, vacia/ausente -2 ENOENT nula/mala -14 EFAULT, fchmod directorio y consola guardan modo malo/O_PATH -9 EBADF fd truncado a int otro descriptor -95 EOPNOTSUPP declarado, fchmodat banderas ignoradas enteras en la llamada cruda 0x100 0x200 0x400 1 0x1000 y -1 dan 0 vacia con 0x1000 sigue -2 dirfd malo relativo -9 pero vacia -2 antes que el dirfd consola relativa -20 ENOTDIR pero vacia -2 absoluto ignora dirfd dirfd directorio y O_PATH valen dirfd truncado a int extra ignorados, CHMOD.ELF en anillo 3 saliendo 145 y restaurando 040755, ENLACE/STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 144/143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0077, marcador CHASEOS_RUST_LINUX_CHMOD_OK, capa Linux suma chmod/fchmod/fchmodat pero runtime Go aun pide clone/hilos de verdad y arena mayor, sin WiFi real todavia) sobre M-645 (enlace raiz estilo Linux: readlink 89 y readlinkat 267 sobre la unica raiz declarada sin namespace todavia, la raiz es directorio y no enlace simbolico asi que -22 EINVAL sin fingir destino, medido en Linux real raiz/punto/punto-punto -22 con bufer nulo/malo y tamano 0 o negativo, vacia/ausente -2 nula/mala -14 ausente con bufer malo -2, dirfd malo relativo -9 incluso vacia absoluto ignora dirfd consola relativa -20 pero vacia -2 dirfd directorio y O_PATH valen dirfd truncado a int extra ignorados error no toca bufer, ENLACE.ELF en anillo 3 saliendo 144, STATFS/ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 143/142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0076, marcador CHASEOS_RUST_LINUX_READLINK_OK) sobre M-643 (statfs raiz estilo Linux: statfs 137 y fstatfs 138 sobre la unica raiz declarada sin namespace todavia, sistema pseudo en memoria tipo ramfs 0x858458f6 bloque/fragmento 4096 conteos 0 fsid 1,0 namelen 255 banderas/reserva 0, medido en Linux real vacia/ausente -2 nula/destino malo -14 ruta manda sobre destino, fd malo -9 manda sobre destino O_PATH y consola valen fd truncado a int extra ignorados error no toca destino, STATFS.ELF en anillo 3 saliendo 143, ACCESO/LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 142/141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0075, marcador CHASEOS_RUST_LINUX_STATFS_OK) sobre M-642 (acceso raiz estilo Linux: access 21 y faccessat 269 sobre la unica raiz declarada sin namespace todavia, F_OK/R_OK/W_OK/X_OK 0 con modo 040755 dueno 0, modo invalido -22 antes que ruta y dirfd truncado a int, vacia/ausente -2 nula -14, dirfd malo relativo -9 consola -20 absoluto ignora dirfd banderas ignoradas, ACCESO.ELF en anillo 3 saliendo 142, LISTA/ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 141/140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0074, marcador CHASEOS_RUST_LINUX_ACCESS_OK) sobre M-640 (listar directorio raiz estilo Linux: getdents64 217 sobre el descriptor de la unica raiz declarada sin namespace todavia, solo . y .. tipo directorio inodo 1, medido con syscall cruda en el Linux real sobre directorio vacio: dos entradas de 24 bytes 48 en total d_off 1 y 2147483647, siguiente 0, lseek 0 rebobina, buffer 24-47 solo la primera posicion 1, menor de 24 o cuenta negativa -22 EINVAL sin mover, fd malo -9 EBADF no directorio -20 ENOTDIR O_PATH -9 buffer nulo -14 EFAULT, LISTA.ELF en anillo 3 saliendo 141, ABRIR/CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 140/139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0073, marcador CHASEOS_RUST_LINUX_GETDENTS_OK) sobre M-639 (abrir directorio raiz estilo Linux: open 2 openat 257 y fchdir 81 sobre la unica raiz declarada sin namespace todavia coherente con getcwd/chdir M-636/M-637 y newfstatat/statx M-592, medido con syscall cruda en el Linux real: fd de directorio fstat 040755 read -21 EISDIR write -9 EBADF lseek SEEK_SET/CUR vale SEEK_END -22 fchdir 0, O_WRONLY/O_RDWR/O_CREAT/O_TRUNC -21 EISDIR O_CREAT|O_EXCL -17 EEXIST O_DIRECT -22 EINVAL, ausente/vacia -2 nula -14, openat dirfd malo -9 no directorio -20 absoluto ignora dirfd, fchdir consola -20 fd malo -9, O_PATH sin acceso pero fchdir 0, F_GETFL O_LARGEFILE mas banderas sin O_CLOEXEC, ABRIR.ELF en anillo 3 saliendo 140, CHDIR/CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 139/138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0072, marcador CHASEOS_RUST_LINUX_OPENAT_OK) sobre M-637 (cambiar de directorio estilo Linux: chdir 80 solo rutas que resuelven a la raiz declarada sin namespace ni fchdir todavia coherente con getcwd M-636 y newfstatat/statx M-592, medido con syscall cruda en el Linux real cwd / y /tmp: raiz punto punto-punto y mezclas 0 con cwd en /, vacia y ausente -2 ENOENT, archivo -20 ENOTDIR en el real y -2 declarado aqui sin archivos, nulo/malo -14 EFAULT, componente mayor de 255 o ruta total de 4096 o mas -36 ENAMETOOLONG con 4095 valida y primer componente que falla decidiendo, extra ignorados, CHDIR.ELF en anillo 3 saliendo 139, CWD/TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 138/137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0071, marcador CHASEOS_RUST_LINUX_CHDIR_OK) sobre M-636 (directorio actual estilo Linux: getcwd 79 raiz / declarada sin chdir ni namespace todavia coherente con newfstatat/statx M-592, medido con syscall cruda en el Linux real cwd / y /tmp: devuelve longitud con NUL incluido 2 para /, corto -34 ERANGE sin tocar y mandando sobre el puntero, nulo/malo con sitio -14 EFAULT, tamano 64 bits sin truncar negativo enorme, extra ignorados, desalineado vale, CWD.ELF en anillo 3 saliendo 138, TIEMPO/RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 137/136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0070) sobre M-635 (tiempo estilo Linux: time 201 segundos desde 1970 del mismo RTC que REALTIME/gettimeofday resolucion declarada 1 s, ajuste declarado gettid 186 ya existia desde M-562 tid=pid sin hilos probado en RELOJ/HILOS, medido con syscall cruda en el Linux real: devuelve y escribe lo mismo, nulo vale, malo -14 EFAULT, extra ignorados, desalineado vale, sin RTC -5 EIO declarado nunca fecha inventada, TIEMPO.ELF en anillo 3 saliendo 137, RESID/GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 136/135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006F, marcador CHASEOS_RUST_LINUX_TIME_OK CHASEOS_RUST_LINUX_GETCWD_OK) sobre M-634 (identidad guardada estilo Linux: getresuid 118 y getresgid 120 real efectiva guardada 0 0 0 declarado sin sistema de usuarios coherente con uid/gid 0 de M-570, medido con syscall cruda en el Linux real: nulo o malo -14 EFAULT, escribe en orden con anteriores ya escritos y siguientes intactos, alias vale, extra ignorados, RESID.ELF en anillo 3 saliendo 136, GRUPOS/HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 135/134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006E, marcador CHASEOS_RUST_LINUX_GETRESUID_OK) sobre M-633 (grupos suplementarios estilo Linux: getgroups 115 y setgroups 116 por proceso, nace sin grupos declarado sin fork que herede, lista tal cual con duplicados y orden, capacidad 32 de la casa declarada frente a 65536 del Linux medido, tamano 0 devuelve cuenta sin tocar puntero ni malo, sitio corto y negativo -22 EINVAL sin tocar destino, puntero malo -14 EFAULT, tamano truncado a int de 32 bits, limpiar con 0 sin mirar puntero, gid -1 -22 sin cambiar nada, sin sistema de usuarios ningun permiso los consulta todavia, GRUPOS.ELF en anillo 3 saliendo 135, HORA/DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 134/133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006D, marcador CHASEOS_RUST_LINUX_GETGROUPS_OK) sobre M-632 (hora de pared estilo Linux: gettimeofday 96 del mismo RTC que alimenta REALTIME con resolucion declarada de 1 s y usec siempre 0 sin fingir microsegundos, zona obsoleta 0,0, nulos y punteros malos en el orden medido con syscall cruda en el Linux real (tz malo -14 sin tocar tv tambien con tv nulo, tv malo -14 con la zona ya escrita, tv nulo no toca tz), sin RTC -5 EIO declarado, HORA.ELF en anillo 3 saliendo 134, DORMIR/RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 133/132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006C, marcador CHASEOS_RUST_LINUX_GETTIMEOFDAY_OK) sobre M-631 (dormir por reloj estilo Linux: clock_nanosleep 230 relativo y abstime en REALTIME del RTC resolucion 1 s y MONOTONIC/BOOTTIME ticks APIC resolucion 1 ms coherente con clock_gettime/getres sin fingir, solo bit 0 de flags como el Linux real medido con syscall cruda, reloj manda sobre el puntero desconocido -22 EINVAL y MONOTONIC_RAW -95 EOPNOTSUPP, req nulo/malo -14 EFAULT, sec/nsec invalidos -22, abstime pasado vuelve ya, relojes de CPU no ofrecidos -22 declarado, tope 60 s y rem validado en cero de la casa declarados, reloj y flags truncados a int de 32 bits, DORMIR.ELF en anillo 3 saliendo 133, RESOL/PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 132/131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006B, marcador CHASEOS_RUST_LINUX_CLOCK_NANOSLEEP_OK) sobre M-630 (resolucion de reloj estilo Linux: clock_getres 229 con resolucion real de la casa, REALTIME 1 s del RTC y familia monotonica 1 ms APIC coherente con clock_gettime sin fingir el 1 ns del Linux de desarrollo medido con syscall cruda, puntero nulo valido, reloj invalido -22 EINVAL mandando sobre el puntero, puntero malo -14 EFAULT sin tocar el destino, relojes de CPU no ofrecidos -22 declarado e id truncado a int de 32 bits, RESOL.ELF en anillo 3 saliendo 132, PADRE/UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 131/130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C006A, marcador CHASEOS_RUST_LINUX_CLOCK_GETRES_OK) sobre M-629 (padre estilo Linux: getppid 110 por proceso, nace con padre 1 el init del nucleo declarado sin fork que cree hijos de usuario todavia, nunca da error y los argumentos se ignoran como el Linux real medido con syscall cruda, coincide con grupo y sesion 1 de M-610, PADRE.ELF en anillo 3 saliendo 131, UMASK/NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 130/129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0069, marcador CHASEOS_RUST_LINUX_GETPPID_OK) sobre M-622 (mascara de creacion estilo Linux: umask 95 por proceso, nace 022 declarado sin fork que herede todavia, devuelve siempre la anterior y guarda la nueva recortada a 0777 con argumento truncado a 32 bits como el Linux real medido con syscall cruda, todavia sin recortar creacion de archivos por no haber namespace ni openat, UMASK.ELF en anillo 3 saliendo 130, NOMBRE/SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 129/128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0068, marcador CHASEOS_RUST_LINUX_UMASK_OK) sobre M-616 (nombre de maquina y dominio estilo Linux: sethostname 170 y setdomainname 171 reflejados en uname, nace chaseos/(none), longitud truncada a int de 32 bits con 0..64 valiendo y 64 exactos incluidos, mas de 64 o negativa -22 EINVAL mandando sobre el puntero, puntero nulo o malo con longitud positiva -14 EFAULT sin cambio, longitud 0 con puntero nulo vaciando el campo y NUL incrustado guardado crudo como el Linux real medido con syscall cruda en espacio UTS aislado, un solo espacio UTS global sin namespaces ni persistencia declarados, NOMBRE.ELF en anillo 3 saliendo 129, SCHED/PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 128/127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0067, marcador CHASEOS_RUST_LINUX_SETHOSTNAME_OK) sobre M-614 (politica de planificacion estilo Linux: sched_setparam 142, sched_getparam 143, sched_setscheduler 144, sched_getscheduler 145, sched_get_priority_max 146, sched_get_priority_min 147 y sched_rr_get_interval 148 sobre la tabla de procesos, nace SCHED_OTHER prioridad 0, max/min 99/1 FIFO/RR y 0/0 OTHER/BATCH/IDLE/DEADLINE/EXT, pid/policy truncados a int de 32 bits, pid negativo -22 EINVAL e inexistente -3 ESRCH, param nulo -22 mandando sobre pid y direccion mala -14 EFAULT, FIFO/RR validas -1 EPERM sin privilegio, RESET_ON_FORK guardada, desde IDLE salir -1 EPERM sin cambio como el Linux real medido con syscall cruda en procesos frescos, politica guardada sin ponderar el quantum todavia e intervalo RR real de la casa 10 ms declarados, SCHED.ELF en anillo 3 saliendo 128, PRIO/GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 127/126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0066, marcador CHASEOS_RUST_LINUX_SCHED_GETSCHEDULER_OK) sobre M-613 (prioridad nice estilo Linux: getpriority 140 y setpriority 141 con PRIO_PROCESS/PRIO_PGRP/PRIO_USER sobre la tabla de procesos, nace nice 0 devolviendo 20 en las tres clases, which/who/prio truncados a int de 32 bits, which invalido -22 EINVAL mandando sobre who, who inexistente o negativo -3 ESRCH, bajar el numero nice sin privilegio -13 EACCES sin cambio y recorte a 19 como el Linux real medido con syscall cruda, uid 0 fijo y nice guardado sin ponderar el quantum todavia declarado, PRIO.ELF en anillo 3 saliendo 127, GRUPO/RUSAGE/MREMAP/MLOCK/BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 126/125/124/123/122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0065, marcador CHASEOS_RUST_LINUX_GETPRIORITY_OK) sobre M-610 (grupos/sesiones estilo Linux: setpgid 109, getpgrp 111, setsid 112, getpgid 121 y getsid 124, GRUPO.ELF saliendo 126, marcador CHASEOS_RUST_LINUX_SETPGID_OK, version 0x000C0064) sobre M-609 (getrusage/times estilo Linux: getrusage 98 y times 100 sobre la contabilidad CPU por proceso de M-436, who truncado a int de 32 bits con SELF/CHILDREN/THREAD validos y otro -22 EINVAL mandando sobre el puntero, destino nulo o fuera de rango -14 EFAULT sin escribir y desalineado valido, rusage de 144 bytes con utime de anillo 3 a resolucion de 1 ms avanzando al quemar CPU y stime en cero declarado sin distincion usuario/sistema todavia, CHILDREN y los 14 long restantes en cero declarado sin hijos reales ni mediciones por proceso, THREAD misma cuenta que SELF con un hilo por proceso, times nulo valido devolviendo el reloj, tms de 32 bytes con cutime/cstime en cero y retorno en ticks de 100 Hz desde el arranque coherente con CLOCK_MONOTONIC, verificado contra el Linux real medido con syscall cruda, RUSAGE.ELF en anillo 3 saliendo 125, marcador CHASEOS_RUST_LINUX_GETRUSAGE_OK, version 0x000C0063, sobre M-608 mremap estilo Linux: mremap 25 sobre la arena mmap anonima de M-555, encoger y crecer en el sitio, crecer pegado sin MAYMOVE -12 ENOMEM, mover con MAYMOVE copiando contenido proteccion y bloqueo mlock, MREMAP_FIXED reemplazando destino dentro de la arena, MREMAP_DONTUNMAP solo mismo tamano dejando reserva PROT_NONE, errores -22/-14/-1 como el Linux real medido, sin fronteras de VMA todavia declarado, MREMAP.ELF en anillo 3 saliendo 124, marcador CHASEOS_RUST_LINUX_MREMAP_OK, version 0x000C0062, sobre M-607 mlock estilo Linux: mlock 149/munlock 150/mlockall 151/munlockall 152/mlock2 325 sobre la arena mmap anonima de M-555, sin swap ni desalojo declarado y lo real observable es la poblacion vista por mincore, la marca de bloqueada y el estado mlockall, mlock puebla y mincore cuenta residente sin toque, MLOCK_ONFAULT bloquea sin poblar, MADV_DONTNEED y MADV_FREE sobre bloqueada -22 EINVAL sin tocar ninguna del rango, direccion redondeada hacia abajo y longitud hacia arriba con aritmetica envolvente como el Linux real medido con syscall cruda, longitud 0 y la que desborda a 0 como -1 exito tambien sin mapear, rango no mapeado, nulo, enorme o cruzando a liberado -12 ENOMEM sin parcial, mlock sobre PROT_NONE -12 y munlock sobre PROT_NONE o no bloqueada 0, mlock2 solo MLOCK_ONFAULT y otra bandera -22 mandando sobre longitud 0, mlockall banderas 0, ONFAULT solo o bits fuera de 0x7 -22, CURRENT bloquea y puebla lo mapeado con proteccion sin fallar por reserva PROT_NONE, FUTURE hace nacer bloqueado y poblado el mapeo nuevo y el crecimiento del monton brk salvo ONFAULT, reserva PROT_NONE bajo FUTURE se bloquea al comprometerla con mprotect, mlockall sin FUTURE apaga el FUTURE anterior, munlockall siempre 0 desbloqueando todo, mprotect conserva el bloqueo por PROT_NONE y munmap de bloqueada vale muriendo el bloqueo con el mapeo, sin RLIMIT_MEMLOCK aplicado ni estado por proceso todavia declarado, MLOCK.ELF en anillo 3 saliendo 123, BRK/MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 122/121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0061) sobre M-606 (brk estilo Linux: brk 12 monton al final de la imagen sobre la arena mmap anonima de M-555, brk(0) devuelve el break actual que nace alineado a pagina, crecer y encoger aceptan la direccion exacta al byte, paginas nuevas en cero y escribibles, encoger libera las paginas enteras sobrantes que al recrecer vuelven en cero y la cola de la pagina parcial se conserva, pedir por debajo del inicio, enorme, negativo o mas que la arena no mueve nada y devuelve el break actual nunca un errno, crecer hasta tocar un mapeo mmap pegado falla tambien con la pagina de guarda que el Linux real exige entre el fin de pagina del monton y el mapeo siguiente, monton y mmap comparten arena first-fit declarado, mincore/msync/madvise DONTNEED/mprotect/munmap valen sobre las paginas del monton como paginas de la arena, verificado contra el Linux real con syscall cruda, sin RLIMIT_DATA aplicado ni monton por proceso todavia declarado, BRK.ELF en anillo 3 saliendo 122, MSYNC/ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 121/120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0060) sobre M-604 (msync/mincore estilo Linux: msync 26 devuelve 0 sobre la arena mmap anonima con banderas 0, MS_ASYNC, MS_INVALIDATE, MS_ASYNC|MS_INVALIDATE, MS_SYNC y MS_SYNC|MS_INVALIDATE sin tocar contenido, proteccion ni residencia porque no hay archivo ni disco detras que sincronizar declarado sin fingir, banderas con bits fuera de 0x7 o MS_ASYNC|MS_SYNC juntos -22 EINVAL mandando sobre longitud 0 y rango no mapeado, direccion no alineada -22 primero, longitud 0 valida devuelve 0 tambien sin mapear y rango nulo, no mapeado, cruzando a liberado o enorme -12 ENOMEM, mincore 27 escribe un byte por pagina con la residencia real leida del bit de acceso que el CPU pone en la hoja, 0 sin tocar desde que nacio, se libero o se descarto con MADV_DONTNEED y 1 tras escribir o leer, reserva PROT_NONE sin tocar 0 tambien tras comprometer con mprotect hasta el primer toque y mprotect preservando la residencia, direccion no alineada -22 tambien con longitud 0, longitud 0 sin mirar el vector, vector malo -14 EFAULT mandando sobre rango no mapeado validando el vector entero sin parcial declarado y rango malo -12, verificado contra el Linux real con syscall cruda sobre mapeos anonimos, sin mapeo de archivo ni de memfd todavia y sin swap ni desalojo declarado, MSYNC.ELF en anillo 3 saliendo 121, ACONSE/SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 120/119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0059) sobre M-601 (sync_file_range/readahead/fadvise64 estilo Linux: sync_file_range 277 devuelve 0 sobre el memfd de M-591 con banderas 0..7 y desplazamiento y longitud ignorados sin mover posicion ni tiempos, banderas con bits fuera de 0x7 -22 EINVAL mandando sobre el -29 ESPIPE de tuberia, eventfd, epoll, timerfd y consola, readahead 187 devuelve 0 sobre el memfd sin cache de paginas que precargar, -9 EBADF de solo escritura y -22 EINVAL legible no regular, fadvise64 221 devuelve 0 con consejo 0..5 sobre memfd, eventfd, epoll, timerfd y consola, consejo invalido -22 y tuberia -29 ESPIPE mandando sobre el consejo, descriptor malo o cerrado -9 EBADF mandando sobre todo y sellos sin frenar, DONTNEED sin descartar contenido, verificado contra el Linux real con syscall cruda, ACONSE.ELF en anillo 3 saliendo 120, SYNC/FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 119/118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0058) sobre M-599 (fsync/fdatasync/sync/syncfs estilo Linux: fsync 74 y fdatasync 75 devuelven 0 sobre el memfd de M-591 sin mover posicion ni tiempos y -22 EINVAL sobre tuberia, epoll, eventfd, timerfd y consola, syncfs 306 devuelve 0 sobre todo descriptor valido, sync 162 devuelve 0 siempre, descriptor malo o cerrado -9 EBADF y sellos sin frenar, verificado contra el Linux real con syscall cruda, SYNC.ELF en anillo 3 saliendo 119, FALLOC/FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 118/117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0057) sobre M-598 (fallocate estilo Linux: fallocate 285 sobre el memfd de M-591 verificado contra el Linux real con syscall cruda, modo 0 asigna y crece sin encoger con hueco en cero, KEEP_SIZE asigna sin cambiar el tamano, PUNCH_HOLE|KEEP_SIZE pone ceros en el rango sin cambiar el tamano tambien mas alla del fin, posicion intacta, ZERO_RANGE/COLLAPSE_RANGE/INSERT_RANGE/UNSHARE_RANGE/WRITE_ZEROES -95 EOPNOTSUPP como el memfd real sin fingirlos, combinaciones invalidas y bits desconocidos -95, fd malo -9 mandando sobre todo, desplazamiento negativo o longitud cero o negativa -22, stdin y lectura de tuberia -9, tuberia de escritura -29 ESPIPE, consola de salida/epoll/eventfd/timerfd -19 ENODEV, fin pasando el maximo con signo -27 EFBIG mandando sobre modos no ofrecidos y sellos, F_SEAL_WRITE y F_SEAL_FUTURE_WRITE frenan punchar con -1 EPERM pero dejan asignar y crecer, F_SEAL_GROW frena asignar con el fin pasando el tamano tambien con KEEP_SIZE y manda antes que la capacidad, F_SEAL_SHRINK y F_SEAL_SEAL sin frenar ningun modo, capacidad declarada 4096 con -27 EFBIG asignando mas alla sin cambiar nada y punchar mas alla permitido, tiempos modificacion/cambio actualizados en todo exito sin tocar acceso y errores sin mover tiempos, FALLOC.ELF en anillo 3 saliendo 118, FTRUNC/PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 117/116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0056) sobre M-596 (ftruncate estilo Linux: ftruncate 77 sobre el memfd de M-591 completado y verificado contra el Linux real con syscall cruda, encoger descarta de verdad y al realargar vuelve en cero no el dato viejo, crecer rellena en cero, longitud 0 vacia, posicion intacta incluso mas alla del fin con hueco en cero al escribir, longitud negativa -22 EINVAL mandando incluso sobre fd malo y sobre sellos, fd malo -9, consola/tuberia/epoll/eventfd/timerfd -22 EINVAL no -29 ESPIPE, F_SEAL_WRITE y F_SEAL_FUTURE_WRITE sin frenar en ninguna direccion, F_SEAL_GROW frena crecer y F_SEAL_SHRINK frena encoger con -1 EPERM dejando el mismo tamano y mandando antes que la capacidad, capacidad declarada 4096 con -27 EFBIG sin cambiar nada al pasarla, tiempos modificacion/cambio actualizados incluso al mismo tamano sin tocar acceso y errores sin mover tiempos, FTRUNC.ELF en anillo 3 saliendo 117, PREADV2/PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 116/115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0055) sobre M-595 (preadv2/pwritev2 estilo Linux: preadv2 327/pwritev2 328 sobre el memfd de M-591 con offset -1 usando y avanzando la posicion tambien sobre tuberia y eventfd como readv/writev, offset explicito sin moverla y -29 ESPIPE sobre no buscables, offset menor que -1 -22 EINVAL tambien con iovcnt 0, banderas RWF HIPRI/DSYNC/SYNC/NOAPPEND y bit 0x100 sin efecto declarado, RWF_APPEND escribiendo al final moviendo la posicion solo con offset -1, APPEND|NOAPPEND -22, NOWAIT/ATOMIC/DONTCACHE y desconocidas -95 EOPNOTSUPP sobre el memfd como el Linux real verificado con syscall cruda, iovcnt 0 o suma 0 devuelve 0 sin mirar banderas, iovec validado entero sin parcial ante EFAULT, EOF, parcial a la capacidad declarada 4096 con -28 ENOSPC, sello F_SEAL_WRITE -1 EPERM tras cuenta 0 y banderas, tiempos solo con transferencia real, PREADV2.ELF en anillo 3 saliendo 116, PREADV/PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 115/114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0054) sobre M-594 (preadv/pwritev estilo Linux: preadv 295/pwritev 296 sobre el memfd de M-591 combinando los vectores iovec de M-590 con el offset explicito de M-593, offset mayor o igual que 0 sin mover la posicion compartida verificada con lseek SEEK_CUR y dup, cualquier offset negativo incluido -1 -22 EINVAL sin efectos tambien con iovcnt 0 como el Linux real verificado con syscall cruda 295/296 y usar la posicion actual queda para preadv2/pwritev2 327/328 todavia sin implementar, iovec validado entero antes de transferir como M-590 sin parcial ni efectos ante EFAULT, iovcnt 0 o suma 0 devuelve 0 sin mirar punteros de segmento, EOF 0 al o pasado el fin, parcial legal al fin y a la capacidad declarada 4096 con -28 ENOSPC declarado si no cabe nada, hueco en cero al escribir mas alla del fin, sello F_SEAL_WRITE frena pwritev con -1 EPERM tras la cuenta 0 y antes del puntero, tiempos acceso/modificacion actualizados como M-592/M-593 solo con transferencia real, consola/tuberia en su direccion, eventfd y timerfd -29 ESPIPE antes que el offset invalido, extremo cruzado y fd epoll -9 EBADF como read/write y fd malo -9 manda primero, sin preadv2/pwritev2 todavia, PREADV.ELF en anillo 3 saliendo 115, PREAD/STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 114/113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0053) sobre M-593 (pread/pwrite estilo Linux: pread64 17/pwrite64 18 sobre el memfd de M-591 y los metadatos de M-592 sin mover la posicion compartida verificada con lseek SEEK_CUR y dup, EOF 0 al o pasado el fin, parcial legal al fin y a la capacidad declarada 4096 con -28 ENOSPC declarado si no cabe nada, hueco en cero al escribir mas alla del fin, offset negativo -22 EINVAL sin efectos tambien con cuenta 0, cuenta 0 devuelve 0 sin mirar el puntero, puntero malo -14 EFAULT sin parcial ni efectos, sello F_SEAL_WRITE frena pwrite64 con -1 EPERM sin copiar tras la cuenta 0 y antes del puntero, tiempos acceso/modificacion actualizados como read/write de M-592, consola/tuberia en su direccion, eventfd y timerfd -29 ESPIPE como lseek, extremo cruzado y fd epoll -9 EBADF como read/write y fd malo -9 manda primero, PREAD.ELF en anillo 3 saliendo 114, STAT/MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 113/112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0052) sobre M-592 (metadatos estilo Linux: fstat 5/newfstatat 262/statx 332 sobre consola, tuberia, epoll, eventfd, timerfd y memfd tras memfd, struct stat de 144 bytes y statx de 256 escritos enteros sin parcial ante puntero malo, consola caracter 020600 rdev 5:1 con ino compartido, tuberia FIFO 010600 con ino compartido y tamano 0 aunque haya bytes, anonimos 000600 dev 0:17, memfd regular 0100777 nlink 0 con tamano real y bloques de su pagina, tiempos RTC de 1 s con nacimiento por descripcion y acceso/modificacion/cambio del memfd actualizados al leer/escribir/truncar/sellar, AT_EMPTY_PATH describiendo el descriptor, raiz declarada en / y ./.. como directorio 040755 ino 1, otra ruta -2 ENOENT declarado sin namespace de archivos todavia, relativa a no directorio -20 ENOTDIR, dirfd malo -9, banderas y mascara malas -22, ruta larga -36 ENAMETOOLONG declarado, STAT.ELF en anillo 3 saliendo 113, MEMFD/VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 112/111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0051) sobre M-591 (memfd estilo Linux: memfd_create 319/lseek 8/ftruncate 77 primer archivo buscable en memoria sobre la tabla de descriptores tras iovec, 4 instancias declaradas por proceso con capacidad fija declarada de 4096 bytes, MFD_CLOEXEC/MFD_ALLOW_SEALING exactos con MFD_HUGETLB -22 declarado y nombre malo -14 sin crear, posicion compartida por dup con read/write y readv/writev, hueco en cero, EOF 0, lseek SET/CUR/END con negativa o whence malo -22 sin mover y ESPIPE -29 sobre consola y tuberia, ftruncate acorta y alarga en cero con negativa -22 y mayor que la capacidad -27 EFBIG declarado, sellos de verdad WRITE/FUTURE_WRITE y SHRINK/GROW frenando con -1 EPERM y sin ALLOW_SEALING F_SEAL_SEAL como Linux, readiness de archivo regular EPOLLIN/EPOLLOUT en epoll/poll/select, FIONREAD desde la posicion, llenado entero con parcial al borde y ENOSPC -28 declarado, MEMFD.ELF en anillo 3 saliendo 112, VEC/TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 111/110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0050) sobre M-590 (readv/writev estilo Linux: readv 19/writev 20 con vectores iovec de 16 bytes sobre la tabla de descriptores tras timerfd, IOV_MAX declarado 64 y no los 1024 de Linux con iovcnt negativo o mayor -22, arreglo malo -14 y suma desbordada o mayor que SSIZE_MAX -22 sin efectos parciales con el fd malo mandando primero -9, solo la parte transferida de cada segmento validada con segmento malo lejano sin estorbar y malo dentro -14 sin consumir ni copiar, segmentos de longitud 0 saltados tambien con base nula, tuberia repartiendo y juntando en orden con parciales legales, cruce del bufer circular, llena -11 EAGAIN declarado sin copiar, vacia con escritores -11 y sin escritores 0 EOF, sin lectores -32 EPIPE declarado sin SIGPIPE entregada todavia tambien con total 0, eventfd y timerfd con total menor de 8 -22, sin valor -11 declarado y 8 bytes repartidos o juntados entre segmentos una sola vez con desborde eventfd -11 sin sumar parcial y writev a timerfd -22 tambien con total 0, consola de salida con tope declarado 8192 por llamada, stdin -38 ENOSYS declarado con total mayor que 0 y 0 con total 0, extremos cruzados y fd epoll -9, dup compartiendo la descripcion, 64 segmentos reales de 1 byte en ambas direcciones, VEC.ELF en anillo 3 saliendo 111, TIMER/SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 110/109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004F) sobre M-588 (timerfd estilo Linux: timerfd_create 283/timerfd_settime 286/timerfd_gettime 287 sobre la tabla de descriptores tras eventfd con 4 instancias declaradas, CLOCK_MONOTONIC de ticks APIC resolucion 1 ms y CLOCK_REALTIME del RTC resolucion 1 s declaradas y otro reloj -22, solo TFD_CLOEXEC/TFD_NONBLOCK al crear y TFD_TIMER_ABSTIME al armar con bandera mala -22 sin crear ni aplicar, fd invalido -9 y no timerfd -22 como Linux, punteros malos -14 y rangos imposibles -22 sin efectos parciales, viejo con restante e intervalo anteriores, valor cero desarma tambien con ABSTIME, absoluto pasado vence de inmediato, periodico acumulando expiraciones y rearmar o desarmar limpiando pendientes como Linux, gettime restante e intervalo en ms exactos, read menor de 8 -22, sin expiraciones -11 EAGAIN declarado sin bloqueo real todavia, conteo de 8 bytes sin consumir con puntero malo -14, listo para leer en epoll/poll/select solo con expiraciones y nunca para escribir, write -22, fcntl O_RDWR con O_NONBLOCK compartido, ioctl -25 y F_GETPIPE_SZ -22 honestos, dup compartiendo y cerrar el ultimo liberando quitando vigilancia epoll con reutilizacion desarmada, capacidad de instancias y tabla llena -24 EMFILE declaradas, TIMER.ELF en anillo 3 saliendo 110, SELECT/POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 109/108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004E) sobre M-586 (select/pselect6 estilo Linux: select 23/pselect6 270 sobre consola, tuberias, epoll y eventfd reutilizando la readiness de poll, conjuntos de 1024 bits sobrescritos enteros con bits sobre nfds ignorados y limpiados, lectura con datos o EOF, escritura con espacio y excepcion sin lectores, nfds fuera de 0..1024 -22, nfds 0 con nulos 0, conjunto malo -14 sin parcial, fd invalido dentro de nfds -9 EBADF sin parcial, timeval/timespec y mascara struct de pselect6 validados e ignorados declarados, sin listos 0 con cualquier timeout sin bloqueo real todavia declarado, conteo total entre los tres conjuntos, SELECT.ELF en anillo 3 saliendo 109, POLL/EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 108/107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004D) sobre M-583 (poll/ppoll estilo Linux: poll 7/ppoll 271 sobre consola, tuberias, epoll y eventfd reutilizando la readiness de epoll, fd negativo ignorado con revents 0, invalido POLLNVAL contando como listo, solo lo pedido mas ERR/HUP siempre reportados con RDHUP pedido, fd epoll POLLIN solo con alguna vigilancia lista, nfds 0 con nulo 0, mas de 64 declaradas -22 y puntero malo -14 sin parcial, plazo y mascara de ppoll validados e ignorados declarados, sin listos 0 con cualquier timeout sin bloqueo real todavia declarado, conteo exacto con duplicados, POLL.ELF en anillo 3 saliendo 108, EVFD/EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 107/106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004C) sobre M-581 (eventfd estilo Linux: eventfd2 290 con contador de 64 bits y modo semaforo sobre 4 instancias por proceso en la tabla de descriptores tras epoll, solo EFD_CLOEXEC/EFD_NONBLOCK/EFD_SEMAPHORE con bandera mala -22 sin crear y tabla llena o sin instancia libre -24 EMFILE sin crear, read menor de 8 -22, contador en 0 -11 EAGAIN declarado sin bloqueo real todavia, modo normal devolviendo el contador y poniendolo a 0 y semaforo devolviendo 1 decrementando en 1, puntero malo -14 sin consumir, write menor de 8 -22, valor UINT64_MAX -22 como Linux y desborde sobre UINT64_MAX-1 -11 sin sumar parcial, dup compartiendo contador y semaforo y cerrar el ultimo liberando con reutilizacion naciendo con su initval, vigilancia con epoll EPOLLIN solo con contador mayor que 0 y EPOLLOUT fuera del tope con data exacta y cerrar el ultimo quitando la vigilancia, fcntl F_GETFL O_RDWR con O_NONBLOCK compartido por descripcion, ioctl -25 y F_GETPIPE_SZ -22 honestos, EVFD.ELF en anillo 3 saliendo 107, EPOLL/TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 106/105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004B) sobre M-578 (epoll estilo Linux: epoll_create1 291/epoll_ctl 233/epoll_wait 232/epoll_pwait 281 sobre 4 instancias por proceso con 8 vigilancias declaradas en la tabla de descriptores y las tuberias, solo EPOLL_CLOEXEC con bandera mala -22 sin crear y tabla llena o sin instancia libre -24 EMFILE sin crear, ADD/MOD/DEL reales con duplicado -17, inexistente -2, op mala -22, epfd o fd malo -9, vigilar un epoll -40 ELOOP declarado sin anidado, puntero malo -14 sin efectos, DEL con nulo como Linux moderno y vigilancias llenas -28 ENOSPC declarado, listos reales de tuberia y consola con HUP/ERR siempre reportados y RDHUP pedido, data exacta en epoll_event empaquetado de 12 bytes, EPOLLET/EPOLLONESHOT aceptados con entrega por nivel declarada sin fingir edge-triggered, timeout sin bloqueo real declarado devolviendo 0 sin listos, mascara de pwait validada e ignorada declarada, cerrar el ultimo descriptor quitando la vigilancia y dup compartiendo la instancia liberada al cerrar el ultimo, read/write -9 e ioctl -25 sobre el fd epoll honestos, EPOLL.ELF en anillo 3 saliendo 106, TUBO/FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 105/104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C004A historica) sobre M-576 (tuberias en memoria estilo Linux: pipe 22/pipe2 293/read 0/write 1 reales sobre bufer circular de 4096 bytes por proceso con 4 tuberias en la tabla de descriptores, extremos de solo lectura/escritura con -9 cruzado, pipe2 solo O_CLOEXEC/O_NONBLOCK con bandera mala -22 y puntero malo -14 sin crear nada, menos de dos huecos -24 EMFILE sin crear, write/read en orden consumiendo con parcial legal, FIONREAD y F_GETPIPE_SZ/F_SETPIPE_SZ honestos de capacidad fija, O_NONBLOCK compartido por descripcion, vacia con escritores -11 EAGAIN declarado sin bloqueo real todavia, llenado completo con -11 llena y envoltura circular verificada, dup del escritor manteniendo vivo el EOF y EOF 0 al cerrar el ultimo escritor, -32 EPIPE sin lectores declarado sin SIGPIPE entregada todavia, reutilizacion naciendo vacia, read de consola -38 ENOSYS declarado, TUBO.ELF en anillo 3 saliendo 105, FD/MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 104/103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0049 historica) sobre M-575 (descriptores de consola estilo Linux: close 3/dup 32/dup2 33/dup3 292/fcntl 72/ioctl 16 con tabla por proceso de 16 huecos sobre la consola, nacimiento 0 solo lectura y 1/2 solo escritura sin banderas, dup y F_DUPFD al menor libre limpiando FD_CLOEXEC y dup3/F_DUPFD_CLOEXEC poniendolo con O_CLOEXEC, dup2 a si mismo valido y dup3 old==new o banderas malas -22 EINVAL, fd invalido/cerrado/fuera de tabla -9 EBADF en todas sin crear destino, tabla llena -24 EMFILE con dup2 sobre abierto vivo, fcntl F_GETFD/F_SETFD por descriptor y F_GETFL/F_SETFL con O_NONBLOCK compartido por la descripcion declarado sin efecto en la consola, comando desconocido -22, ioctl TCGETS/TIOCGWINSZ/desconocida -25 ENOTTY honesto sin tty todavia y sin tocar el centinela, write respeta la tabla con dup de stdout escribiendo y dup de stdin o cerrado -9, NOFILE honesto 16, FD.ELF en anillo 3 saliendo 104, MADV/SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 103/102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0048 historica) sobre M-574 (madvise estilo Linux: madvise 28 sobre la arena mmap, consejos de patron MADV_NORMAL/RANDOM/SEQUENTIAL/WILLNEED aceptados sin efecto declarado y contenido intacto, MADV_DONTNEED con efecto real volviendo a cero sin desmapear y pagina escribible, MADV_FREE como DONTNEED inmediato declarado sin fingir pereza, redondeo de longitud a pagina, direccion desalineada y consejo malo -22 EINVAL, rango fuera de la arena o no asignado o cruzando a no asignado -12 ENOMEM sin efectos parciales, imagen rechazada -12 sin corromperla declarado, longitud 0 exito en el orden de validacion de Linux, desborde -22, DONTNEED sobre PROT_NONE y FREE sobre PROT_READ verificados, MADV.ELF en anillo 3 saliendo 103, SEN/LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 102/101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0047 historica) sobre M-573 (senales estilo Linux: rt_sigaction 13/rt_sigprocmask 14/sigaltstack 131 guardadas por proceso sin entrega de senales todavia declarado, SIGKILL/SIGSTOP no se fijan -22, handler sin SA_RESTORER o sin restorer -22, senal/sigsetsize/how/bandera malos -22, punteros malos -14 sin parciales, mascara quitando SIGKILL/SIGSTOP en silencio como Linux, pila alternativa nace deshabilitada y pila chica -12 ENOMEM, SEN.ELF en anillo 3 saliendo 102, LIM/AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 101/100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0046 historica) sobre M-572 (limites de recursos estilo Linux: getrlimit 97/setrlimit 160/prlimit64 302 con valores honestos de nacimiento ventana 2093056 para DATA/RSS/AS, pila 4096, NOFILE 3 de consola historico, NPROC 8, cero donde no hay capacidad e infinito CPU/FSIZE, guardados por proceso sin aplicar como freno todavia declarado, recurso malo -22, puntero malo -14 sin parciales, blando mayor que duro -22 sin cambiar nada, prlimit64 pid ajeno -3 con viejo de antes del cambio y nulos como Linux, LIM.ELF en anillo 3 saliendo 101, AFIN/IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 100/99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0045 historica) sobre M-571 (afinidad de CPU estilo Linux: sched_getaffinity 204 mascara honesta de 1 CPU de usuario de 8 bytes devolviendo el tamano escrito, pid ajeno -3 ESRCH, longitud menor -22 EINVAL y puntero malo -14 EFAULT sin escribir parcial, sched_setaffinity 203 solo mascaras con CPU 0 guardadas por proceso con bits extra declarados sin fingir AP y rechazos sin cambiar nada, getcpu 309 cpu 0 y nodo 0 sin NUMA con nulos tolerados, puntero malo -14 sin tocar el bueno y tcache ignorado, AFIN.ELF en anillo 3 saliendo 100, IDENT/HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 99/98/97/96/95/94/93/92/91/85/86/90, version 0x000C0044 historica) sobre M-570 (identidad del sistema estilo Linux: uname 63 honesto ChaseOS sin fingir Linux con release/version de la ABI y puntero malo -14 EFAULT sin escribir parcial, sysinfo 99 con uptime real de ticks y memoria usable real menos arena con resto ceros declarados y puntero malo -14 sin tocar centinela, getuid 102/geteuid 107/getgid 104/getegid 108 en 0 fijos declarados sin sistema de usuarios todavia, prctl 157 PR_SET_NAME/PR_GET_NAME nombre por proceso de 16 bytes con corte a 15 caracteres y NUL, puntero malo -14 sin cambiar el nombre, opcion desconocida -22 EINVAL, IDENT.ELF en anillo 3 saliendo 99, HILOS/AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 98/97/96/95/94/93/92/91/85/86/90, version 0x000C0043 historica) sobre M-568 (preparacion de clone/hilos estilo Linux: set_tid_address 218 guarda clear_child_tid por proceso y devuelve tid igual al pid sin hilos todavia, puntero fuera de rango -14 EFAULT sin guardar, al salir el nucleo escribe 0 en el puntero bueno anunciado en el registro sin esperantes futex todavia, set_robust_list 273 exige len 24 exacto o -22 EINVAL y head validado entero o -14 sin guardar, get_robust_list 274 pid 0 o propio exacto, pid ajeno -3 ESRCH declarado, puntero malo -14 sin tocar el bueno, limpieza con head 0 re-leida 0/0, lista robusta guardada sin recorrerse ni desbloquear al salir declarado, HILOS.ELF en anillo 3 saliendo 98, AZAR/RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 97/96/95/94/93/92/91/85/86/90, version 0x000C0042 historica) sobre M-567 (getrandom 318 estilo Linux sobre el servicio de entropia existente con re-siembra en cada entrega virtio-rng/RDSEED/RDRAND/mezcla debil declarada, banderas GRND_NONBLOCK/GRND_RANDOM/GRND_INSECURE toleradas declaradas sin pozos ni bloqueo, bandera desconocida -22 EINVAL, bufer fuera de rango -14 EFAULT, longitud 0 devuelve 0, tope 256 por llamada heredado con lectura parcial legal declarada, AZAR.ELF en anillo 3 saliendo 97 tras verificar 32 bytes no cero, dos lecturas distintas y parcial sin tocar el resto, RELOJ/FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 96/95/94/93/92/91/85/86/90, version 0x000C0041 historica) sobre M-562 (llamadas chicas de arranque estilo Linux: clock_gettime 228 REALTIME del RTC con nsec 0 declarado y MONOTONIC/MONOTONIC_RAW/BOOTTIME de ticks APIC con resolucion de 1 ms declarada, nanosleep 35 que duerme de verdad con hlt acotado a 60 s declarado, sched_yield 24 contando la cesion, getpid 39 y gettid 186 iguales sin hilos todavia, -EINVAL/-EFAULT/-EIO exactos en los casos malos, RELOJ.ELF en anillo 3 saliendo 96 tras medir su propio sueno de 50 ms con el monotonico, FUTEX/MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 95/94/93/92/91/85/86/90, version 0x000C0040 historica) sobre M-557 (futex minimo estilo Linux: 202 WAIT/WAKE con PRIVATE tolerado, -EAGAIN con valor distinto, 0 espurio legal declarado con valor igual sin hilos ni cola de esperantes todavia, -ETIMEDOUT con plazo cero, plazo validado entero, -EFAULT/-EINVAL/-ENOSYS exactos en los casos malos, WAKE 0 sin esperantes, misma semantica sobre palabra en la arena mmap, FUTEX.ELF en anillo 3 saliendo 95, MMAP/TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 94/93/92/91/85/86/90, version 0x000C003F historica) sobre M-555 (mmap anonimo estilo Linux: mmap/mprotect/munmap sobre la arena de paginas libres de la ventana de usuario de 511 tras la imagen y la pila, tronco syscall extendido a seis argumentos, PROT_NONE/READ/WRITE honestos por hoja releida y PROT_EXEC rechazado por W^X, -EINVAL/-EBADF/-ENOMEM exactos en los casos malos, MMAP.ELF en anillo 3 saliendo 94, TLS/SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos 93/92/91/85/86/90, version 0x000C003E historica) sobre M-552 (TLS estilo Linux via arch_prctl: ARCH_SET_FS/ARCH_GET_FS con base FS por proceso guardada y restaurada por el planificador y en 0 al registrar/terminar, TLS.ELF en anillo 3 escribiendo y releyendo por %fs:0 y %fs:-8 contra su propio bufer, -EINVAL exacto fuera de rango sin mover la base, -EFAULT con puntero malo, -EINVAL en codigo desconocido y ARCH_SET_GS reservado al swapgs, saliendo 93 por exit_group, SYSCALL/AUXV/INITELF/INITPIE/GOPIE intactos saliendo 92/91/85/86/90, version 0x000c003d, runtime Go todavia sin correr por mmap/futex) sobre M-549 (entrada syscall estilo Linux: MSR STAR/LSTAR/SFMASK con EFER.SCE verificados por relectura, swapgs a pila de kernel por CPU, write fd 1/2 con bufer validado, exit/exit_group y desconocida -ENOSYS exacto, SYSCALL.ELF con la instruccion real en anillo 3 verificando retorno, centinelas, DF, -EBADF y -EFAULT y saliendo 92 por exit_group, AUXV/INITELF/INITPIE/GOPIE intactos saliendo 91/85/86/90, version 0x000c003c historica, runtime Go todavia sin correr por mmap/futex/TLS) sobre M-548 (pila de entrada estilo Linux para ELF cargados: argc/argv/envp/auxv con AT_PHDR/AT_PHENT/AT_PHNUM/AT_PAGESZ/AT_ENTRY/AT_RANDOM construida por el cargador en la pagina de pila, AUXV.ELF verificandola en anillo 3 contra su propia imagen saliendo 91, version 0x000c003b historica) sobre M-547 (cargador con la forma del binario Go PIE: PT_INTERP sin DT_NEEDED ignorado, DT_HASH aceptado, hasta 8192 relocalizaciones RELATIVE en BSS, GOPIE.ELF con 6000 punteros relocalizados saliendo 90, version 0x000c003a historica, runtime Go todavia sin correr por llamadas Linux) sobre M-538 (ventana de usuario de 511 paginas, casi 2 MiB, base alineada a 2 MiB en reserva de 4194304 con vecina supervisor en la hoja 511: codigo hasta 1048576 bytes, datos hasta 1048064, bufer 3145728, GIGA.CHX con codigo y datos de 700000 bytes y entrada en 690000 saliendo 89, GRANDE.CHX de 1179648 rechazado limpio, version 0x000c0039 historica, imagen Go completa de ~1,76 MiB ya con sitio entero en la ventana) sobre M-537 (ventana de usuario de 256 paginas, 1 MiB, MEGA.CHX saliendo 88, version 0x000c0038 historica) sobre M-535 (ventana de usuario de 32 paginas y techos del cargador doblados: codigo hasta 65536 bytes, datos hasta 65024, bufer 262144, ANCHO.CHX con codigo y datos de 40000 bytes y entrada en 39000 saliendo 87, version 0x000c0037 historica) sobre M-534 (cargador ELF64 ET_DYN estatico con PT_DYNAMIC validado sin DT_NEEDED/DT_JMPREL y relocalizaciones R_X86_64_RELATIVE aplicadas con la direccion real de carga, INITPIE.ELF compilado -static-pie verificando punteros relocalizados y saliendo 86, version 0x000c0036, sin enlazado dinamico todavia) sobre M-533 (cargador ELF64 de herramienta real: varios PT_LOAD R/RX/RW y segmentos GNU de solo lectura, distribucion relativa conservada con clase W^X por pagina y pila propia, INITELF.ELF compilado con cc saliendo 85, version 0x000c0036, sin relocalizaciones ni enlazado dinamico todavia) sobre M-528 (cargador ELF64 ET_EXEC RX/RW con BSS en cero y rechazo W+X, sobre M-526 cargador CHX multipagina: codigo hasta 32768 bytes en paginas RX y datos hasta 32256 en paginas RW+NX con maximo 16 paginas de usuario y 512 bytes de pila tras los datos, ventana de 16 hojas cerrada a supervisor fuera del programa y vecina verificada releyendo PTE, AMPLIO.CHX con entrada en la segunda pagina de codigo y mensaje/magic pasados los 20000 bytes de datos saliendo 83, version 0x000c0033 historica, sin ELF ni relocalizacion todavia) sobre M-522 (correccion de CI: autoprueba DNS bajo ejemplo.invalid TLD reservado para que el proxy DNS real de QEMU no compita con el respondedor determinista, capturas GOP sincronizadas por condicion hasta ver los pixeles esperados en vez de screendump suelto que caia en mitad del redibujo) sobre M-519 (llamada 32 estado de persistencia del registro fechado para el init: selector 0 bytes sin persistir, 1 necesita persistir, 2 persistencias del arranque, 3 bytes de la ultima, 4 anexados desde ella, selector o rsi invalido -22 sin cambiar nada, anexar e importar sobre actual ensucian, importar sobre vacio no, solo persistir con exito limpia, verificada anillo 0 sucio tras importar y limpio tras persistir y anillo 3 limpio tras su persistencia) sobre M-518 (llamada 31 estadisticas del registro fechado para el init: selector 0 bytes guardados, 1 lineas, 2 lineas rotadas fuera contadas, 3 bytes importados, 4 capacidad 4096, 5 bytes libres, selector o rsi invalido -22 sin cambiar nada, verificada anillo 0 contra el estado real tras importar y anillo 3 con el registro rotado casi lleno) sobre M-517 (llamada 30 importar el registro recuperado REGISTRO.TXT en memoria para el init: selector 0 importa una sola vez por arranque fusionando el arranque anterior antes del registro actual con rotacion de lineas completas si pasa de 4096 y devuelve los bytes anteriores que quedaron, selector 1 consulta los importados, selector o rsi invalido -22 sin leer el disco, 0 honesto sin disco/archivo/contenido no imprimible sin marcar importado y 0 sin duplicar al repetir, verificada anillo 0 fusionando los 62 bytes persistidos byte a byte y anillo 3 sin duplicar) sobre M-513 (llamada 29 recuperar el registro persistido REGISTRO.TXT para el init: bufer 1..=256 y desplazamiento 0..=4096 empaquetado en rsi, devuelve el total y copia el pedazo, lectura FAT acotada con cadena validada sin ciclos y fin de cadena tras el ultimo cluster, capacidad/desplazamiento invalidos -22 y puntero fuera de rango -14 sin leer el disco, 0 honesto sin disco/archivo, verificada anillo 0 y anillo 3 recuperando por pedazos el registro rotado persistido por la llamada 28 byte a byte) sobre M-512 (llamada 28 persistir el registro fechado en REGISTRO.TXT del disco FAT acotado: cadena de varios clusters con diario copia-al-escribir datos->FAT->directorio, relectura byte a byte, reescritura liberando la cadena vieja, argumento invalido -22 sin tocar el disco, 0 honesto sin disco, verificada anillo 0 y anillo 3 con el registro rotado de 4030 bytes en 4 clusters y verificacion del anfitrion sobre la imagen) sobre M-511 (llamada 27 temporizador automatico de renovacion DHCP de un disparo para el init: armar en el T1 devuelve segundos hasta el disparo, consultar/desarmar/contador de disparos, selector o argumento invalido -22 sin cambiar nada, el reposo de la terminal renueva solo al llegar el T1 con reintento cada 60 s y se desarma tras renovar, disparo real probado encogiendo el arriendo guardado para simular el T1 y renovando contra el servidor, verificada anillo 0 y anillo 3) sobre M-510 (llamada 18 selectores 12/13 reloj de renovacion DHCP para el init: segundos hasta el T1 mitad del arriendo y debida 0/1 distinguiendo toca ya de sin arriendo, verificados anillo 0 y anillo 3 con 43200 s sobre arriendo fresco de 86400) sobre M-509 (llamada 26 liberar el arriendo DHCP desde el init: Release unicast al servidor guardado con ciaddr y opcion 54 por la MAC de la puerta, 1 si la trama salio y limpio el arriendo sin detener la tarjeta, 0 sin arriendo/tarjeta, -22 argumento invalido sin liberar, selectores 4/5/11 y renovar en 0 tras liberar y readquisicion con la llamada 24 verificada, anillo 0 y anillo 3) sobre M-508 (llamada 25 detener la tarjeta virtio-net desde el init: reinicio del dispositivo y limpieza de tarjeta y arriendo persistentes, 1 si estaba viva, 0 si ya estaba detenida, -22 argumento invalido sin tocarla, llamadas 18 a 23 en 0 honesto tras detener y reinicio con la llamada 24 verificado, anillo 0 y anillo 3) sobre M-507 (llamada 24 iniciar la tarjeta virtio-net desde el init: PCI, reinicio, MAC negociada, colas RX/TX, DORA DHCP completo y ARP a la puerta del arriendo verificados, tarjeta y arriendo persistentes para las llamadas 18 a 23, devuelve segundos restantes, 0 honesto sin tarjeta/respuesta, -22 argumento invalido, verificada anillo 0 y anillo 3 con DNS/TCP/renovacion corriendo sobre la tarjeta que ella dejo) sobre M-506 (llamada 23 renovar arriendo DHCP para el init: Request broadcast con IP y servidor guardados sobre tarjeta persistente, xid distinto por llamada, Ack verificado actualiza arriendo y tick y devuelve segundos restantes, NAK verificado invalida, 0 honesto sin tarjeta/arriendo/respuesta, -22 argumento invalido, verificada anillo 0 y anillo 3) sobre M-505 (llamada 22 intercambio TCP para el init cerrando M-504: bufer fijo 536 cabecera destino/longitudes + peticion y respuesta acotadas 256, envia tras apreton verificado, copia respuesta en orden de seq y cierra verificado, devuelve bytes copiados, 0 honesto sin tarjeta/arriendo/respuesta/cierre, -22 destino/longitudes invalidos, -14 bufer fuera de rango, verificada anillo 0 y anillo 3 con servidor local contando 4 rutas /, /init0, /init3, /init3k) sobre M-503 (llamada 21 conectar TCP para el init: IPv4 empaquetada y puerto por argumento, SYN con puerto origen e ISN distintos por llamada sobre tarjeta persistente y arriendo guardado, SYN-ACK y cierre FIN+ACK verificados seq/ack y checksums, devuelve 1 si conecto y cerro, 0 honesto sin tarjeta/arriendo/respuesta, -22 ip/puerto invalidos, sin datos todavia, verificada en anillo 0 y anillo 3) sobre M-502 (llamada 20 resolver DNS por la red para el init: tarjeta virtio-net persistente tras el comando red, cache primero y consulta UDP verificada sobre el arriendo DHCP guardado si no esta, respuesta guardada en cache, cero honesto sin tarjeta/arriendo/respuesta, -22 invalido y -14 fuera de rango, verificada en anillo 0 y anillo 3 con una trama por nombre) sobre M-501 (llamada 19 resolver DNS desde cache para el init: nombre de texto validado y normalizado, IPv4 A empaquetada si cacheada y vigente, cero honesto si no esta o vencio, -22 invalido y -14 fuera de rango, sin consulta de red todavia, verificada en anillo 3) sobre M-500 (estado DHCP persistente para el init: Ack confirmado guarda ip/mascara/puerta/dns/servidor/arriendo con tick de adquisicion, llamada 18 selectores 4..11 de solo lectura con vencimiento honesto y cero sin arriendo vigente, verificada en anillo 3) sobre M-499 (llamada 18 red para el init: virtio-net presente en PCI en solo lectura, entradas/desalojos/capacidad de la cache DNS, selector invalido -22, verificada en anillo 3) sobre M-498 (rotacion del registro fechado del init: descarta lineas completas mas viejas contadas en vez de -28, ultima entera, sin linea cortada, verificada tras anillo 3) sobre M-495 (llamada 17 leer registro para el init: cola final acotada 1..=256, devuelve total con truncamiento declarado, rechazos -22/-14 sin copiar, verificada en anillo 3) sobre M-493 (llamada 16 registro fechado para el init: linea imprimible acotada con prefijo fecha/hora RTC, arranque y pid, rechazos -22/-14 sin anexar, comando registro relee, verificada en anillo 3) sobre M-491 (llamada 15 reloj para el init: fecha RTC AAAAMMDD, hora HHMMSS, segundos desde arranque, selector invalido -22, RTC fuera de rango -5, verificada en anillo 3) sobre M-490 (init CHX1 de prueba: argumentos llamada 13 + RAM llamada 14 + sugerencia segun umbrales de chase-init-go, salida por tramo verificada por el nucleo) sobre M-489 (llamada 14 sistema para el init de Chase Go: RAM usable, region mayor, arena y regiones del mapa UEFI por selector, selector invalido -22, verificada en anillo 3) sobre M-488 (cortar la linea al portapapeles con Ctrl-X, copia completa acotada y limpieza sin ejecutar, texto releido con portapapeles) sobre M-485 (pegar portapapeles en la linea con Ctrl-V, insercion en el cursor acotada a 128 bytes con truncado declarado, sin ejecutar) sobre M-483 (seleccion de texto con el arrastre USB copiada al portapapeles del kernel de 512 bytes, comando portapapeles muestra el texto copiado desde el punto de arranque) sobre M-482 (arrastre del raton HID USB con boton izquierdo mantenido: umbral 24 px, clic de arranque cancelado sin ejecutar el boton, celdas naranjas verificadas por pixel y PPM) sobre M-481 (doble clic del raton HID USB sobre botones de la consola GOP: ventana 700 ticks APIC, una activacion marcada doble, resaltado cian verificado por pixel y PPM) sobre M-473/M-480 (reconexion en caliente del teclado HID USB sin re-enumerar el raton) sobre M-468 (desconexion en caliente del teclado HID USB sin tumbar raton USB ni cursor GOP) sobre M-467 (clic del raton HID USB sobre botones de la consola GOP: panel, resaltado verificado por pixel y comando ejecutado) sobre M-466 (reconexion en caliente del raton HID USB) sobre M-465 (desconexion en caliente del raton HID USB sin tumbar teclado ni cursor) sobre M-464 (raton USB mueve cursor GOP) sobre M-462 (raton HID USB segundo dispositivo/puerto persistente, informes boot dx/dy/botones) sobre M-459 (repeticion en pantalla de lineas retenidas al apagar scroll lock) sobre M-456 (efecto scroll lock: congela desplazamiento GOP, lineas retenidas contadas, serial intacto) sobre M-455 (num/scroll lock USB HID con LED combinados y teclado numerico) sobre M-454 (repeticion automatica tecla USB HID mantenida) sobre M-453 (caps lock USB HID con LED SET_REPORT) sobre M-452 (IRQ xHCI MSI-X del teclado USB HID) sobre M-451 (teclado USB HID persistente a la terminal) sobre M-449 (informe USB HID por interrupcion) sobre M-448 (reintento DNS acotado ante respuesta perdida) sobre M-447 (re-consulta recursiva CNAME acotada) sobre M-446 (alias CNAME cacheado con TTL efectivo) sobre M-445 (DNS CNAME acotado) sobre etapa 12v M-443 (argumentos CHX1 llamada 13) y 12u M-442 (usb xhci, SMP -smp 2, IRQ AC97, cache DNS, fatw, rng, aslr, ronda6, cargador, cursor, consola, nvme/ahci/e1000) y WiFi M-444 integrado sin WiFi real todavia"
for expected in CHASEOS_RUST_CONSOLE_OK "consola ansi colores ok" "consola borrado ok" "consola scroll ok" "consola historial entradas" "arriba si abajo si ejecutado si" "borrado-ok" "historial-uno" "historial-dos" "consola GOP completa verificada"; do
  grep -q "$expected" "$TMP/serial.log" || {
    echo "FALLO: no se vio consola: $expected" >&2; exit 1; }
done
grep -q "cursor" "$TMP/serial.log" || { echo "FALLO: insercion con flecha izquierda no dio cursor" >&2; exit 1; }
python3 - "$TMP/serial.log" "$TMP/pantalla.ppm" <<'PYCON'
import sys
log = open(sys.argv[1], 'rb').read()
for seq in (b'\x1b[31mROJO', b'\x1b[32mVERDE', b'\x1b[36mchase> ', b'\x1b[0m'):
    assert seq in log, ("ANSI ausente en serial", seq)
print("ANSI en serial: rojo, verde, prompt cian y reinicio presentes")
# Captura GOP: P6 PPM; contar pixeles por color ANSI visible.
data = open(sys.argv[2], 'rb').read()
parts = data.split(None, 4)
assert parts[0] == b'P6', parts[0]
w, h, maxv = int(parts[1]), int(parts[2]), int(parts[3])
px = parts[4]
assert len(px) >= w * h * 3, (len(px), w, h)
buckets = {'rojo':0,'verde':0,'amarillo':0,'azul':0,'magenta':0,'cian':0}
for i in range(0, w*h*3, 3):
    r, g, b = px[i], px[i+1], px[i+2]
    if r > 150 and g < 110 and b < 110: buckets['rojo'] += 1
    elif g > 150 and r < 140 and b < 140: buckets['verde'] += 1
    elif r > 180 and g > 160 and b < 140: buckets['amarillo'] += 1
    elif b > 180 and r < 140 and g < 170: buckets['azul'] += 1
    elif r > 150 and b > 150 and g < 140: buckets['magenta'] += 1
    elif g > 150 and b > 150 and r < 140: buckets['cian'] += 1
print("captura GOP %dx%d pixeles por color:" % (w, h), buckets)
for name, n in buckets.items():
    assert n > 30, ("color no visible en GOP", name, n)
print("captura GOP: los 6 colores ANSI visibles en pantalla")
PYCON
