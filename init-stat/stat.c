/* metadatos estilo Linux (M-592): vigesima tercera
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras la pila de M-548, la entrada
 * syscall de M-549, el TLS de M-552, el mmap de M-555,
 * el futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad de M-570, la afinidad de M-571,
 * los limites de M-572, las senales de M-573, madvise
 * de M-574, los descriptores de M-575, las tuberias de
 * M-576, el epoll de M-578, el eventfd de M-581, el
 * poll/ppoll de M-583, el select/pselect6 de M-586, el
 * timerfd de M-588, el iovec de M-590 y el memfd de
 * M-591. Son fstat (5), newfstatat (262) y statx
 * (332): struct stat x86-64 de 144 bytes y struct
 * statx de 256 bytes sobre consola, tuberia, epoll,
 * eventfd, timerfd y memfd, con modo, ino, dev, nlink,
 * tamano, bloques y tiempos reales de nacimiento y del
 * memfd. AT_EMPTY_PATH describe el descriptor; "/" y
 * "."/".." describen la raiz declarada; cualquier otra
 * ruta -2 ENOENT declarado porque todavia no hay
 * namespace de archivos Linux montado. Este programa,
 * desde anillo 3 y con la instruccion syscall real,
 * verifica todo eso por offsets exactos, write(1) vivo
 * y sale 113 por exit_group solo si todo verifico, con
 * un codigo de fallo distinto por comprobacion
 * (388-397, la serie siguiente a la de memfd
 * 378-387). Limite honesto: sin namespace de archivos
 * ni openat todavia, uid/gid 0 fijos, tiempos RTC de
 * 1 s y solo el memfd los mueve tras nacer; el runtime
 * Go todavia no corre: le falta clone/hilos de verdad
 * y una arena mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: metadatos Linux fstat/newfstatat/statx "
    "verificado en anillo 3\n";

static inline long linux_syscall6(long numero, long a, long b,
                                  long c, long d, long e, long f)
{
    register long r10 __asm__("r10") = d;
    register long r8 __asm__("r8") = e;
    register long r9 __asm__("r9") = f;
    long r;
    __asm__ volatile("syscall"
                     : "=a"(r)
                     : "a"(numero), "D"(a), "S"(b), "d"(c),
                       "r"(r10), "r"(r8), "r"(r9)
                     : "rcx", "r11", "memory");
    return r;
}

static unsigned char st[144];
static unsigned char st2[144];
static unsigned char sx[256];
static int extremos[2];
static char larga[700];

static unsigned long long leer64(const unsigned char *b, long off)
{
    unsigned long long v = 0;
    long i;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | b[off + i];
    return v;
}

static unsigned int leer32(const unsigned char *b, long off)
{
    return (unsigned int)b[off]
        | ((unsigned int)b[off + 1] << 8)
        | ((unsigned int)b[off + 2] << 16)
        | ((unsigned int)b[off + 3] << 24);
}

static unsigned int leer16(const unsigned char *b, long off)
{
    return (unsigned int)b[off]
        | ((unsigned int)b[off + 1] << 8);
}

static void centinela(unsigned char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        b[i] = 0x5a;
}

static long fstat_(long fd, void *destino)
{
    return linux_syscall6(5, fd, (long)destino, 0, 0, 0, 0);
}

static long fstatat_(long dirfd, const char *ruta, void *destino,
                     long banderas)
{
    return linux_syscall6(262, dirfd, (long)ruta, (long)destino,
                          banderas, 0, 0);
}

static long statx_(long dirfd, const char *ruta, long banderas,
                   long mascara, void *destino)
{
    return linux_syscall6(332, dirfd, (long)ruta, banderas,
                          mascara, (long)destino, 0);
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    long i, fd, otro, ino_consola, ino_memfd;

    /* Consola: 0/1/2 mismo ino, caracter 020600, rdev
     * y dev 5:1 declarados, nlink 1, tamano 0, tiempos
     * RTC reales; errores sin tocar el centinela. */
    if (fstat_(0, st) != 0 || leer64(st, 0) != ((5ULL << 8) | 1)
        || leer64(st, 16) != 1 || leer32(st, 24) != 0020600
        || leer32(st, 28) != 0 || leer32(st, 32) != 0
        || leer64(st, 40) != ((5ULL << 8) | 1)
        || leer64(st, 48) != 0 || leer64(st, 56) != 4096
        || leer64(st, 64) != 0 || leer64(st, 72) == 0
        || leer64(st, 80) != 0 || leer64(st, 88) == 0
        || leer64(st, 104) == 0)
        return 388; /* fstat de consola malo */
    ino_consola = (long)leer64(st, 8);
    if (ino_consola == 0 || fstat_(1, st2) != 0
        || (long)leer64(st2, 8) != ino_consola
        || fstat_(2, st2) != 0
        || (long)leer64(st2, 8) != ino_consola)
        return 388; /* consola sin ino compartido */
    centinela(st, 144);
    if (fstat_(15, st) != -9 || fstat_(-1, st) != -9
        || st[0] != 0x5a || st[143] != 0x5a
        || fstat_(0, (void *)1) != -14
        || fstat_(0, (void *)0) != -14)
        return 388; /* fstat malo sin su errno o con parcial */

    /* Tuberia: extremos y dup comparten ino FIFO, dev
     * anonimo declarado, tamano 0 aunque haya bytes. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(1, 4, (long)"hola", 5, 0, 0, 0) != 5)
        return 389; /* tuberia de prueba mala */
    if (fstat_(3, st) != 0 || leer64(st, 0) != 16
        || leer64(st, 16) != 1 || leer32(st, 24) != 0010600
        || leer64(st, 48) != 0 || leer64(st, 64) != 0
        || fstat_(4, st2) != 0
        || leer64(st2, 8) != leer64(st, 8)
        || leer64(st, 8) == (unsigned long long)ino_consola)
        return 389; /* fstat de tuberia malo */
    otro = linux_syscall6(32, 3, 0, 0, 0, 0, 0);
    if (otro != 5 || fstat_(5, st2) != 0
        || leer64(st2, 8) != leer64(st, 8)
        || cerrar(5) != 0 || cerrar(4) != 0 || cerrar(3) != 0)
        return 389; /* dup de tuberia sin mismo ino */

    /* Memfd: regular 0100777, nlink 0, tamano y bloques
     * reales al escribir y truncar, ino propio por
     * instancia y compartido por dup, tiempos reales. */
    fd = linux_syscall6(319, (long)"meta", 0, 0, 0, 0, 0);
    if (fd != 3 || fstat_(fd, st) != 0 || leer64(st, 0) != 1
        || leer64(st, 16) != 0 || leer32(st, 24) != 0100777
        || leer64(st, 48) != 0 || leer64(st, 64) != 0
        || leer64(st, 72) == 0 || leer64(st, 88) == 0)
        return 390; /* memfd recien nacido malo */
    ino_memfd = (long)leer64(st, 8);
    if (linux_syscall6(1, fd, (long)"hola!", 5, 0, 0, 0) != 5
        || fstat_(fd, st) != 0 || leer64(st, 48) != 5
        || leer64(st, 64) != 8
        || linux_syscall6(77, fd, 3, 0, 0, 0, 0) != 0
        || fstat_(fd, st) != 0 || leer64(st, 48) != 3
        || leer64(st, 64) != 8)
        return 390; /* tamano/bloques memfd malos */
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (otro != 4 || fstat_(4, st2) != 0
        || (long)leer64(st2, 8) != ino_memfd || cerrar(4) != 0)
        return 390; /* dup memfd sin mismo ino */
    otro = linux_syscall6(319, (long)"otra", 0, 0, 0, 0, 0);
    if (otro != 4 || fstat_(4, st2) != 0
        || (long)leer64(st2, 8) == ino_memfd || cerrar(4) != 0)
        return 390; /* instancias memfd con mismo ino */

    /* Anonimos epoll/eventfd/timerfd: modo 000600, dev
     * 0:17 declarado, ino propio, tamano 0. */
    if (linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 4
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 6)
        return 391; /* anonimos de prueba malos */
    for (i = 4; i <= 6; i++) {
        if (fstat_(i, st2) != 0 || leer64(st2, 0) != 17
            || leer64(st2, 16) != 1
            || leer32(st2, 24) != 0000600
            || leer64(st2, 48) != 0
            || (long)leer64(st2, 8) == ino_memfd
            || (long)leer64(st2, 8) == ino_consola)
            return 391; /* fstat anonimo malo */
    }
    if (fstat_(4, st) != 0 || fstat_(5, st2) != 0
        || leer64(st, 8) == leer64(st2, 8)
        || cerrar(6) != 0 || cerrar(5) != 0 || cerrar(4) != 0)
        return 391; /* anonimos con ino repetido o cierre malo */

    /* newfstatat: AT_EMPTY_PATH describe el descriptor,
     * vacia sin bandera ENOENT, banderas y ruta malas
     * exactas, inexistente ENOENT declarado, relativa a
     * no directorio ENOTDIR y dirfd malo EBADF. */
    if (fstatat_(fd, "", st, 0x1000) != 0
        || (long)leer64(st, 8) != ino_memfd
        || leer64(st, 48) != 3
        || fstatat_(0, "", st, 0x1000) != 0
        || (long)leer64(st, 8) != ino_consola)
        return 392; /* AT_EMPTY_PATH malo */
    centinela(st, 144);
    if (fstatat_(fd, "", st, 0) != -2
        || fstatat_(fd, "", st, 0x2000) != -22
        || fstatat_(fd, (const char *)1, st, 0x1000) != -14
        || fstatat_(-100, "no-existe", st, 0) != -2
        || fstatat_(-100, "/no/existe", st, 0) != -2
        || fstatat_(fd, "hijo", st, 0) != -20
        || fstatat_(15, "hijo", st, 0) != -9
        || fstatat_(15, "", st, 0x1000) != -9
        || st[0] != 0x5a || st[143] != 0x5a)
        return 392; /* newfstatat malo sin errno o con parcial */

    /* Raiz declarada: "/" absoluta ignora dirfd malo,
     * "." y ".." desde AT_FDCWD, directorio 040755. */
    if (fstatat_(15, "/", st, 0) != 0 || leer64(st, 8) != 1
        || leer64(st, 16) != 2 || leer32(st, 24) != 0040755
        || leer64(st, 48) != 4096 || leer64(st, 64) != 8
        || fstatat_(-100, ".", st2, 0) != 0
        || leer64(st2, 8) != 1
        || fstatat_(-100, "..", st2, 0) != 0
        || leer64(st2, 8) != 1
        || fstatat_(fd, ".", st2, 0) != -20)
        return 393; /* raiz declarada mala */

    /* statx memfd: mascara ofrecida, campos por offset
     * exacto, btime y tiempos reales, dev 0:1, mnt_id
     * declarado; mascara/banderas/puntero malos. */
    centinela(sx, 256);
    if (statx_(fd, "", 0x1000, 0x7ff, sx) != 0
        || leer32(sx, 0) != 0x1fff || leer32(sx, 4) != 4096
        || leer64(sx, 8) != 0 || leer32(sx, 16) != 0
        || leer32(sx, 20) != 0 || leer32(sx, 24) != 0
        || leer16(sx, 28) != 0100777
        || (long)leer64(sx, 32) != ino_memfd
        || leer64(sx, 40) != 3 || leer64(sx, 48) != 8
        || leer64(sx, 56) != 0 || leer64(sx, 64) == 0
        || leer64(sx, 80) == 0 || leer64(sx, 96) == 0
        || leer64(sx, 112) == 0
        || leer32(sx, 128) != 0 || leer32(sx, 132) != 0
        || leer32(sx, 136) != 0 || leer32(sx, 140) != 1
        || leer64(sx, 144) != 1 || sx[255] != 0)
        return 394; /* statx memfd malo */
    centinela(sx, 256);
    if (statx_(fd, "", 0x1000, 0x4000, sx) != -22
        || statx_(fd, "", 0x8000, 0x7ff, sx) != -22
        || statx_(fd, "", 0, 0x7ff, sx) != -2
        || statx_(fd, "", 0x1000, 0x7ff, (void *)1) != -14
        || sx[0] != 0x5a || sx[255] != 0x5a)
        return 394; /* statx malo sin errno o con parcial */

    /* statx consola, tuberia y raiz: dev/rdev mayor y
     * menor exactos y modo por offset. */
    if (statx_(0, "", 0x1000, 0xfff, sx) != 0
        || leer16(sx, 28) != 0020600
        || leer32(sx, 128) != 5 || leer32(sx, 132) != 1
        || leer32(sx, 136) != 5 || leer32(sx, 140) != 1
        || statx_(-100, "/", 0, 0xfff, sx) != 0
        || leer16(sx, 28) != 0040755 || leer64(sx, 32) != 1
        || leer32(sx, 16) != 2)
        return 395; /* statx consola/raiz malo */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 4 || extremos[1] != 5
        || statx_(4, "", 0x1000, 0xfff, sx) != 0
        || leer16(sx, 28) != 0010600
        || leer32(sx, 136) != 0 || leer32(sx, 140) != 16
        || cerrar(5) != 0 || cerrar(4) != 0)
        return 395; /* statx tuberia malo */

    /* Ruta larga sin NUL en 512: ENAMETOOLONG declarado
     * sin tocar el destino. */
    for (i = 0; i < 699; i++)
        larga[i] = 'a';
    larga[699] = 0;
    centinela(st, 144);
    if (fstatat_(-100, larga, st, 0) != -36
        || statx_(-100, larga, 0, 0x7ff, sx) != -36
        || st[0] != 0x5a || st[143] != 0x5a)
        return 396; /* ruta larga sin ENAMETOOLONG */

    if (cerrar(fd) != 0)
        return 397; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 397; /* write final a stdout malo */

    return 113;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 398 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $398, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
