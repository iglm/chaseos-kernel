/* preadv/pwritev estilo Linux (M-594): vigesima quinta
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
 * M-591, los metadatos de M-592 y pread/pwrite de
 * M-593. Son preadv (295) y pwritev (296) sobre el
 * memfd, combinando los vectores iovec de M-590 con el
 * offset explicito de M-593: con offset mayor o igual
 * que 0 leen y escriben en ese offset sin mover la
 * posicion compartida; cualquier offset negativo,
 * incluido -1, da -22 EINVAL sin efectos tambien con
 * iovcnt 0, como el Linux real verificado con syscall
 * cruda 295/296: usar la posicion actual es semantica
 * de preadv2/pwritev2 (327/328), todavia sin
 * implementar. El arreglo iovec entero se valida antes
 * de transferir como en M-590 (iovcnt malo, arreglo
 * malo, suma con desbordamiento o mayor que
 * SSIZE_MAX) y solo se mira de cada segmento la parte
 * que de verdad se transfiere: segmento malo dentro
 * da -14 EFAULT sin parcial ni efectos en contenido,
 * longitud, posicion ni tiempos, y mas alla de lo
 * transferido no estorba; iovcnt 0 o suma 0 devuelve
 * 0 sin mirar punteros de segmento. EOF 0 al o pasado
 * el fin, parcial legal al fin y a la capacidad
 * declarada de 4096 con -28 ENOSPC si no cabe nada,
 * hueco en cero al escribir mas alla del fin, sello
 * F_SEAL_WRITE frenando pwritev con -1 EPERM tras la
 * cuenta 0 y antes del puntero, y tiempos de
 * acceso/modificacion actualizados como en M-592 y
 * M-593 solo cuando de verdad se transfiere. Consola
 * y tuberia en su direccion, eventfd y timerfd dan
 * -29 ESPIPE antes que el offset invalido; extremo
 * cruzado y fd epoll dan -9 como read/write; fd malo
 * -9 manda primero. Este programa, desde anillo 3 y
 * con la instruccion syscall real, verifica todo eso
 * y sale 115 por exit_group solo si todo verifico,
 * con un codigo de fallo distinto por comprobacion
 * (408-417, la serie siguiente a la de pread
 * 398-407). Limite honesto: sin preadv2/pwritev2
 * todavia (con ellos llegara usar la posicion
 * actual), solo el memfd es buscable porque todavia
 * no hay namespace de archivos ni archivos de disco,
 * capacidad fija declarada de 4096 bytes; el runtime
 * Go todavia no corre: le falta clone/hilos de verdad
 * y una arena mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: preadv Linux preadv/pwritev "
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

struct iovec_ {
    void *base;
    unsigned long longitud;
};

static char bufer[64];
static char a[32];
static char b[32];
static unsigned char st[144];
static struct iovec_ vec[66];
static int extremos[2];
static long plazo[2];

static long preadv_(long fd, struct iovec_ *v, long n, long off)
{
    return linux_syscall6(295, fd, (long)v, n, off, 0, 0);
}

static long pwritev_(long fd, struct iovec_ *v, long n, long off)
{
    return linux_syscall6(296, fd, (long)v, n, off, 0, 0);
}

static void poner(long i, void *base, unsigned long longitud)
{
    vec[i].base = base;
    vec[i].longitud = longitud;
}

static long posicion(long fd)
{
    return linux_syscall6(8, fd, 0, 1, 0, 0, 0); /* SEEK_CUR */
}

static long campo(long fd, long off)
{
    long i;
    unsigned long long v = 0;
    if (linux_syscall6(5, fd, (long)st, 0, 0, 0, 0) != 0)
        return -1;
    for (i = 7; i >= 0; i--)
        v = (v << 8) | st[off + i];
    return (long)v;
}

static long tamano(long fd)
{
    return campo(fd, 48);
}

static int texto_es(const char *x, const char *y, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (x[i] != y[i])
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

    /* Basico: pwritev/preadv en offset explicito con
     * varios segmentos (uno de longitud 0 con base
     * nula se salta) sin mover la posicion, tambien
     * con dup compartiendo la posicion. */
    fd = linux_syscall6(319, (long)"preadv", 2, 0, 0, 0, 0);
    poner(0, "XY", 2);
    poner(1, "Z", 1);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"0123456789", 10, 0, 0, 0)
               != 10
        || posicion(fd) != 10 || pwritev_(fd, vec, 2, 4) != 3
        || posicion(fd) != 10)
        return 408; /* pwritev basico malo */
    poner(0, a, 2);
    poner(1, (void *)0, 0);
    poner(2, b, 3);
    if (preadv_(fd, vec, 3, 2) != 5 || !texto_es(a, "23", 2)
        || !texto_es(b, "XYZ", 3) || posicion(fd) != 10)
        return 408; /* preadv basico malo */
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    poner(0, a, 2);
    if (otro != 4 || linux_syscall6(8, otro, 3, 0, 0, 0, 0) != 3
        || posicion(fd) != 3 || preadv_(otro, vec, 1, 0) != 2
        || !texto_es(a, "01", 2) || posicion(fd) != 3)
        return 408; /* dup sin posicion intacta */
    poner(0, "z", 1);
    if (pwritev_(otro, vec, 1, 9) != 1 || posicion(fd) != 3
        || linux_syscall6(0, fd, (long)bufer, 2, 0, 0, 0) != 2
        || !texto_es(bufer, "3X", 2) || posicion(otro) != 5
        || cerrar(otro) != 0)
        return 408; /* dup sin posicion compartida */

    /* Offset -1: -22 EINVAL sin efectos en lectura y
     * escritura, como el Linux real (295/296); usar la
     * posicion actual es de preadv2/pwritev2 (327/328),
     * todavia sin implementar. Ni posicion ni contenido
     * se mueven; despues se deja el estado que esperan
     * las comprobaciones siguientes con offset
     * explicito y lseek. */
    a[0] = 'Q';
    poner(0, a, 2);
    poner(1, b, 2);
    if (preadv_(fd, vec, 2, -1) != -22 || a[0] != 'Q'
        || posicion(fd) != 5 || tamano(fd) != 10)
        return 409; /* preadv -1 sin EINVAL o con efectos */
    poner(0, "q", 1);
    if (pwritev_(fd, vec, 1, -1) != -22 || posicion(fd) != 5
        || tamano(fd) != 10)
        return 409; /* pwritev -1 sin EINVAL o con efectos */
    poner(0, a, 10);
    if (preadv_(fd, vec, 1, 0) != 10
        || !texto_es(a, "0123XYZ78z", 10) || posicion(fd) != 5)
        return 409; /* offset -1 movio el contenido */
    poner(0, "q", 1);
    if (pwritev_(fd, vec, 1, 9) != 1 || posicion(fd) != 5
        || linux_syscall6(8, fd, 10, 0, 0, 0, 0) != 10)
        return 409; /* preparacion tras offset -1 mala */

    /* EOF al y pasado el fin, parcial al fin y hueco
     * en cero al escribir mas alla, sin mover posicion. */
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, 10) != 0 || preadv_(fd, vec, 1, 100) != 0
        || preadv_(fd, vec, 1, 8) != 2 || !texto_es(a, "8q", 2)
        || posicion(fd) != 10)
        return 410; /* EOF/parcial malo */
    poner(0, "a", 1);
    poner(1, "b", 1);
    if (pwritev_(fd, vec, 2, 12) != 2 || tamano(fd) != 14)
        return 410; /* hueco en cero malo */
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, 10) != 4 || a[0] != 0 || a[1] != 0
        || !texto_es(a + 2, "ab", 2) || posicion(fd) != 10)
        return 410; /* hueco en cero malo */

    /* Offset negativo -22 sin efectos tambien con
     * iovcnt 0 o suma 0; iovcnt 0 o suma 0 devuelve 0
     * sin mirar punteros; iovec validado entero antes
     * de transferir como M-590. */
    a[0] = 'Q';
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, -2) != -22 || a[0] != 'Q'
        || pwritev_(fd, vec, 1, -5) != -22
        || preadv_(fd, vec, 0, -2) != -22
        || pwritev_(fd, vec, 0, -2) != -22
        || preadv_(fd, (struct iovec_ *)1, 0, 0) != 0
        || pwritev_(fd, (struct iovec_ *)1, 0, -1) != -22
        || preadv_(fd, (struct iovec_ *)1, 0, -1) != -22)
        return 411; /* offset/iovcnt 0 malo */
    poner(0, (void *)1, 0);
    poner(1, (void *)0, 0);
    if (preadv_(fd, vec, 2, 0) != 0 || pwritev_(fd, vec, 2, 0) != 0
        || preadv_(fd, vec, 2, -2) != -22)
        return 411; /* suma 0 mala */
    poner(0, a, 4);
    if (preadv_(fd, vec, -1, 0) != -22 || preadv_(fd, vec, 65, 0) != -22
        || pwritev_(fd, vec, -1, 0) != -22
        || preadv_(fd, (struct iovec_ *)1, 1, 0) != -14
        || pwritev_(fd, (struct iovec_ *)1, 1, 0) != -14)
        return 411; /* iovcnt/arreglo malo */
    poner(0, a, ~0UL);
    poner(1, b, 2);
    if (preadv_(fd, vec, 2, 0) != -22)
        return 411; /* desbordamiento de suma malo */
    poner(0, a, 0x8000000000000000UL);
    if (pwritev_(fd, vec, 1, 0) != -22 || tamano(fd) != 14
        || posicion(fd) != 10)
        return 411; /* suma mayor que SSIZE_MAX mala */

    /* Segmento malo dentro de lo transferido -14 sin
     * parcial ni efectos; mas alla de lo transferido
     * no estorba (parcial legal, tambien en EOF). */
    a[0] = 'Q';
    poner(0, a, 2);
    poner(1, (void *)1, 2);
    if (preadv_(fd, vec, 2, 0) != -14 || a[0] != 'Q')
        return 412; /* preadv EFAULT con parcial */
    poner(0, "QQ", 2);
    poner(1, (void *)1, 2);
    if (pwritev_(fd, vec, 2, 0) != -14 || tamano(fd) != 14
        || posicion(fd) != 10)
        return 412; /* pwritev EFAULT con efectos */
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, 0) != 4
        || !texto_es(a, "0123", 4))
        return 412; /* pwritev EFAULT con efectos */
    poner(0, a, 2);
    poner(1, (void *)1, 4);
    if (preadv_(fd, vec, 2, 12) != 2 || !texto_es(a, "ab", 2)
        || preadv_(fd, vec, 2, 100) != 0 || posicion(fd) != 10)
        return 412; /* segmento malo mas alla estorba */

    /* Capacidad declarada 4096: parcial legal al borde
     * aunque el segmento siguiente sea malo, -28
     * ENOSPC si no cabe nada antes que el puntero y
     * cuenta 0 al borde devuelve 0 antes que ENOSPC. */
    poner(0, "ab", 2);
    poner(1, (void *)1, 4);
    if (pwritev_(fd, vec, 2, 4094) != 2 || tamano(fd) != 4096)
        return 413; /* parcial a la capacidad malo */
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, 4094) != 2 || !texto_es(a, "ab", 2))
        return 413; /* parcial a la capacidad malo */
    poner(0, (void *)1, 1);
    if (pwritev_(fd, vec, 1, 4096) != -28
        || pwritev_(fd, vec, 1, 5000) != -28
        || pwritev_(fd, vec, 0, 4096) != 0 || posicion(fd) != 10
        || linux_syscall6(77, fd, 14, 0, 0, 0, 0) != 0
        || tamano(fd) != 14)
        return 413; /* ENOSPC malo */

    /* Sello F_SEAL_WRITE: pwritev -1 sin copiar, tras
     * la cuenta 0 y antes del puntero; preadv sigue. */
    poner(0, "QQ", 2);
    if (linux_syscall6(72, fd, 1033, 0x8, 0, 0, 0) != 0
        || pwritev_(fd, vec, 1, 0) != -1
        || pwritev_(fd, vec, 0, 0) != 0
        || pwritev_(fd, vec, 1, -1) != -22 || posicion(fd) != 10)
        return 414; /* sello de escritura malo */
    poner(0, (void *)1, 2);
    if (pwritev_(fd, vec, 1, 0) != -1)
        return 414; /* sello antes que puntero malo */
    poner(0, a, 4);
    if (preadv_(fd, vec, 1, 0) != 4
        || !texto_es(a, "0123", 4) || tamano(fd) != 14
        || posicion(fd) != 10)
        return 414; /* sello antes que puntero malo */

    /* No buscables: consola/tuberia en su direccion,
     * eventfd y timerfd -29 ESPIPE antes que el offset
     * invalido; extremo cruzado y fd epoll -9 como
     * read/write; fd malo -9 manda primero. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 4 || extremos[1] != 5
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 7
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 8)
        return 415; /* descriptores de prueba malos */
    poner(0, a, 1);
    if (preadv_(0, vec, 1, 0) != -29 || preadv_(1, vec, 1, 0) != -9
        || preadv_(2, vec, 1, 0) != -9 || preadv_(4, vec, 1, 0) != -29
        || preadv_(4, vec, 1, -1) != -29 || preadv_(5, vec, 1, 0) != -9
        || preadv_(6, vec, 1, 0) != -9 || preadv_(7, vec, 1, 0) != -29
        || preadv_(8, vec, 1, 0) != -29 || preadv_(15, vec, 1, 0) != -9
        || preadv_(-1, vec, 1, 0) != -9 || preadv_(15, vec, 1, -2) != -9
        || preadv_(0, vec, 1, -2) != -29 || preadv_(1, vec, 1, -2) != -9)
        return 415; /* preadv no buscable/cruzado malo */
    poner(0, "x", 1);
    if (pwritev_(0, vec, 1, 0) != -9 || pwritev_(1, vec, 1, 0) != -29
        || pwritev_(2, vec, 1, 0) != -29 || pwritev_(4, vec, 1, 0) != -9
        || pwritev_(5, vec, 1, 0) != -29 || pwritev_(5, vec, 1, -1) != -29
        || pwritev_(6, vec, 1, 0) != -9 || pwritev_(7, vec, 1, 0) != -29
        || pwritev_(8, vec, 1, 0) != -29 || pwritev_(15, vec, 1, 0) != -9
        || pwritev_(15, vec, 1, -2) != -9
        || pwritev_(1, vec, 1, -2) != -29
        || cerrar(8) != 0 || cerrar(7) != 0 || cerrar(6) != 0
        || cerrar(5) != 0 || cerrar(4) != 0 || cerrar(fd) != 0)
        return 415; /* pwritev no buscable/cruzado malo */

    /* Tiempos como read/write de M-592: preadv que
     * transfiere mueve el acceso sin tocar la
     * modificacion y pwritev mueve la modificacion sin
     * tocar el acceso; EOF, cuenta 0 y errores no los
     * mueven (resolucion RTC de 1 s: se duerme 1,1 s
     * entre medias para verlo de verdad). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 416; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    plazo[0] = 1;
    plazo[1] = 100000000;
    poner(0, a, 2);
    if (acceso0 <= 0 || modificacion0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || preadv_(fd, vec, 1, 100) != 0 || preadv_(fd, vec, 0, 0) != 0
        || campo(fd, 72) != acceso0 || preadv_(fd, vec, 1, 0) != 2
        || campo(fd, 72) <= acceso0 || campo(fd, 88) != modificacion0)
        return 416; /* atime de preadv malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    poner(0, (void *)1, 1);
    if (linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || pwritev_(fd, vec, 1, 0) != -14 || pwritev_(fd, vec, 0, 0) != 0
        || campo(fd, 88) != modificacion0)
        return 416; /* mtime de pwritev malo */
    poner(0, "!", 1);
    if (pwritev_(fd, vec, 1, 4) != 1 || posicion(fd) != 4
        || campo(fd, 88) <= modificacion0 || campo(fd, 72) != acceso0)
        return 416; /* mtime de pwritev malo */

    if (cerrar(fd) != 0)
        return 417; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 417; /* write final a stdout malo */

    return 115;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 417 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $417, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
