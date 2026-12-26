/* pread/pwrite estilo Linux (M-593): vigesima cuarta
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
 * timerfd de M-588, el iovec de M-590, el memfd de
 * M-591 y los metadatos de M-592. Son pread64 (17) y
 * pwrite64 (18) sobre el memfd: lectura y escritura en
 * offset explicito sin mover la posicion compartida,
 * EOF 0 al o pasado el fin, parcial legal al fin y a
 * la capacidad declarada de 4096 con -28 ENOSPC si no
 * cabe nada, hueco en cero al escribir mas alla del
 * fin, offset negativo -22 sin efectos tambien con
 * cuenta 0, cuenta 0 devuelve 0 sin mirar el puntero,
 * puntero malo -14 sin parcial ni efectos, sello
 * F_SEAL_WRITE frenando pwrite64 con -1 sin copiar y
 * tiempos de acceso/modificacion actualizados como
 * read/write de M-592. Consola en su direccion,
 * tuberia en su direccion, eventfd y timerfd dan -29
 * ESPIPE como lseek; extremo cruzado y fd epoll dan
 * -9 como read/write; fd malo -9 manda primero. Este
 * programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 114 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (398-407, la serie
 * siguiente a la de metadatos 388-397). Limite
 * honesto: sin preadv/pwritev todavia, solo el memfd
 * es buscable porque todavia no hay namespace de
 * archivos ni archivos de disco, capacidad fija
 * declarada de 4096 bytes; el runtime Go todavia no
 * corre: le falta clone/hilos de verdad y una arena
 * mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: pread Linux pread64/pwrite64 "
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

static char bufer[64];
static unsigned char st[144];
static int extremos[2];
static long plazo[2];

static long pread_(long fd, void *destino, long cuenta, long off)
{
    return linux_syscall6(17, fd, (long)destino, cuenta, off, 0, 0);
}

static long pwrite_(long fd, const void *origen, long cuenta,
                    long off)
{
    return linux_syscall6(18, fd, (long)origen, cuenta, off, 0, 0);
}

static long posicion(long fd)
{
    return linux_syscall6(8, fd, 0, 1, 0, 0, 0); /* SEEK_CUR */
}

static long tamano(long fd)
{
    long i;
    unsigned long long v = 0;
    if (linux_syscall6(5, fd, (long)st, 0, 0, 0, 0) != 0)
        return -1;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | st[48 + i];
    return (long)v;
}

static long tiempo(long fd, long off)
{
    long i;
    unsigned long long v = 0;
    if (linux_syscall6(5, fd, (long)st, 0, 0, 0, 0) != 0)
        return -1;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | st[off + i];
    return (long)v;
}

static int texto_es(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    long fd, otro, acceso0, modificacion0;

    /* Basico: pread/pwrite en offset explicito sin
     * mover la posicion, tambien con dup compartiendo
     * la posicion de la descripcion. */
    fd = linux_syscall6(319, (long)"pread", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"0123456789", 10, 0, 0, 0)
               != 10
        || posicion(fd) != 10 || pread_(fd, bufer, 4, 2) != 4
        || !texto_es(bufer, "2345", 4) || posicion(fd) != 10
        || pwrite_(fd, "XY", 2, 4) != 2 || posicion(fd) != 10
        || pread_(fd, bufer, 10, 0) != 10
        || !texto_es(bufer, "0123XY6789", 10)
        || posicion(fd) != 10)
        return 398; /* pread/pwrite basico malo */
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (otro != 4 || linux_syscall6(8, otro, 3, 0, 0, 0, 0) != 3
        || posicion(fd) != 3 || pread_(otro, bufer, 2, 0) != 2
        || !texto_es(bufer, "01", 2) || posicion(fd) != 3
        || pwrite_(otro, "z", 1, 9) != 1 || posicion(fd) != 3
        || linux_syscall6(0, fd, (long)bufer, 2, 0, 0, 0) != 2
        || !texto_es(bufer, "3X", 2) || posicion(otro) != 5
        || cerrar(otro) != 0)
        return 398; /* dup sin posicion compartida intacta */

    /* EOF al y pasado el fin, parcial al fin y hueco
     * en cero al escribir mas alla, sin mover posicion. */
    if (pread_(fd, bufer, 4, 10) != 0 || pread_(fd, bufer, 4, 100) != 0
        || pread_(fd, bufer, 10, 8) != 2
        || !texto_es(bufer, "8z", 2) || posicion(fd) != 5
        || pwrite_(fd, "ab", 2, 12) != 2 || tamano(fd) != 14
        || pread_(fd, bufer, 4, 10) != 4 || bufer[0] != 0
        || bufer[1] != 0 || !texto_es(bufer + 2, "ab", 2)
        || posicion(fd) != 5)
        return 399; /* EOF/parcial/hueco malo */

    /* Offset negativo -22 sin efectos tambien con
     * cuenta 0; cuenta 0 devuelve 0 sin mirar el
     * puntero; puntero malo -14 sin parcial ni efectos
     * en contenido, longitud ni posicion. */
    bufer[0] = 'Q';
    if (pread_(fd, bufer, 4, -1) != -22 || bufer[0] != 'Q'
        || pwrite_(fd, "QQ", 2, -5) != -22
        || pread_(fd, (void *)1, 0, 0) != 0
        || pwrite_(fd, (void *)1, 0, 0) != 0
        || pread_(fd, bufer, 0, -1) != -22
        || pwrite_(fd, bufer, 0, -1) != -22
        || pread_(fd, (void *)1, 4, 0) != -14
        || pwrite_(fd, (void *)1, 4, 0) != -14
        || tamano(fd) != 14 || posicion(fd) != 5
        || pread_(fd, bufer, 4, 0) != 4
        || !texto_es(bufer, "0123", 4))
        return 400; /* negativo/cuenta0/puntero malo */

    /* Capacidad declarada 4096: parcial legal al borde
     * y -28 ENOSPC si no cabe nada; cuenta 0 al borde
     * devuelve 0 antes que ENOSPC. */
    if (pwrite_(fd, "abcd", 4, 4094) != 2 || tamano(fd) != 4096
        || pread_(fd, bufer, 4, 4094) != 2
        || !texto_es(bufer, "ab", 2)
        || pwrite_(fd, "x", 1, 4096) != -28
        || pwrite_(fd, "x", 1, 5000) != -28
        || pwrite_(fd, "x", 0, 4096) != 0
        || posicion(fd) != 5
        || linux_syscall6(77, fd, 14, 0, 0, 0, 0) != 0
        || tamano(fd) != 14)
        return 401; /* capacidad/ENOSPC malo */

    /* Sello F_SEAL_WRITE: pwrite64 -1 sin copiar, tras
     * la cuenta 0 y antes del puntero; pread sigue. */
    if (linux_syscall6(72, fd, 1033, 0x8, 0, 0, 0) != 0
        || pwrite_(fd, "QQ", 2, 0) != -1
        || pwrite_(fd, "QQ", 0, 0) != 0
        || pwrite_(fd, (void *)1, 2, 0) != -1
        || pread_(fd, bufer, 4, 0) != 4
        || !texto_es(bufer, "0123", 4) || tamano(fd) != 14
        || posicion(fd) != 5)
        return 402; /* sello de escritura malo */

    /* No buscables: consola/tuberia en su direccion,
     * eventfd y timerfd -29 ESPIPE como lseek; extremo
     * cruzado y fd epoll -9 como read/write; fd malo
     * -9 manda primero tambien con offset negativo. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 4 || extremos[1] != 5
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 7
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 8)
        return 403; /* descriptores de prueba malos */
    if (pread_(0, bufer, 1, 0) != -29 || pread_(1, bufer, 1, 0) != -9
        || pread_(2, bufer, 1, 0) != -9 || pread_(4, bufer, 1, 0) != -29
        || pread_(5, bufer, 1, 0) != -9 || pread_(6, bufer, 1, 0) != -9
        || pread_(7, bufer, 1, 0) != -29 || pread_(8, bufer, 1, 0) != -29
        || pread_(15, bufer, 1, 0) != -9 || pread_(-1, bufer, 1, 0) != -9
        || pread_(15, bufer, 1, -1) != -9
        || pread_(0, bufer, 1, -1) != -29)
        return 403; /* pread no buscable/cruzado malo */
    if (pwrite_(0, "x", 1, 0) != -9 || pwrite_(1, "x", 1, 0) != -29
        || pwrite_(2, "x", 1, 0) != -29 || pwrite_(4, "x", 1, 0) != -9
        || pwrite_(5, "x", 1, 0) != -29 || pwrite_(6, "x", 1, 0) != -9
        || pwrite_(7, "x", 1, 0) != -29 || pwrite_(8, "x", 1, 0) != -29
        || pwrite_(15, "x", 1, 0) != -9
        || pwrite_(15, "x", 1, -1) != -9
        || cerrar(8) != 0 || cerrar(7) != 0 || cerrar(6) != 0
        || cerrar(5) != 0 || cerrar(4) != 0 || cerrar(fd) != 0)
        return 403; /* pwrite no buscable/cruzado malo */

    /* Tiempos como read/write de M-592: pread que
     * transfiere mueve el acceso sin tocar la
     * modificacion y pwrite mueve la modificacion sin
     * tocar el acceso (resolucion RTC de 1 s: se duerme
     * 1,1 s entre medias para verlo de verdad). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 404; /* memfd de tiempos malo */
    acceso0 = tiempo(fd, 72);
    modificacion0 = tiempo(fd, 88);
    plazo[0] = 1;
    plazo[1] = 100000000;
    if (acceso0 <= 0 || modificacion0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || pread_(fd, bufer, 2, 0) != 2
        || tiempo(fd, 72) <= acceso0
        || tiempo(fd, 88) != modificacion0)
        return 404; /* atime de pread malo */
    acceso0 = tiempo(fd, 72);
    modificacion0 = tiempo(fd, 88);
    if (linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || pwrite_(fd, "H", 1, 0) != 1
        || tiempo(fd, 88) <= modificacion0
        || tiempo(fd, 72) != acceso0
        || posicion(fd) != 4)
        return 404; /* mtime de pwrite malo */

    /* Instancia independiente y EOF tras truncar: lo
     * escrito en una no aparece en la otra y pread
     * pasado el nuevo fin da 0 sin mover posicion. */
    otro = linux_syscall6(319, (long)"otra", 0, 0, 0, 0, 0);
    if (otro != 4 || pread_(otro, bufer, 4, 0) != 0
        || pwrite_(otro, "xy", 2, 0) != 2
        || pread_(fd, bufer, 4, 0) != 4
        || !texto_es(bufer, "Hola", 4)
        || linux_syscall6(77, otro, 1, 0, 0, 0, 0) != 0
        || pread_(otro, bufer, 4, 1) != 0
        || pread_(otro, bufer, 4, 0) != 1 || bufer[0] != 'x'
        || posicion(otro) != 0 || cerrar(otro) != 0)
        return 405; /* independencia/truncado malo */

    if (cerrar(fd) != 0)
        return 406; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 406; /* write final a stdout malo */

    return 114;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 407 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $407, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
