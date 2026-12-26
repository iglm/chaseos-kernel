/* preadv2/pwritev2 estilo Linux (M-595): vigesima sexta
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras preadv/pwritev de M-594. Son
 * preadv2 (327) y pwritev2 (328) sobre el memfd de
 * M-591, con las banderas RWF en el sexto argumento (en
 * x86_64 el offset va entero en el cuarto y el quinto
 * es la mitad alta que el Linux real ignora), semantica
 * verificada con syscall cruda en el Linux real sobre
 * memfd y tuberia: offset -1 usa la posicion actual y
 * la avanza por lo transferido, tambien sobre no
 * buscables como readv/writev (tuberia, eventfd);
 * offset mayor o igual que 0 no mueve la posicion y
 * sobre no buscable da -29 ESPIPE; offset menor que
 * -1 da -22 EINVAL sin efectos tambien con iovcnt 0 y
 * sobre tuberia. Banderas: RWF_HIPRI/DSYNC/SYNC/
 * NOAPPEND y el bit 0x100 aceptadas sin efecto sobre
 * el memfd en memoria como en el Linux real,
 * RWF_APPEND escribiendo al final sin importar el
 * offset y moviendo la posicion solo si el offset es
 * -1, APPEND|NOAPPEND juntos -22 EINVAL,
 * RWF_NOWAIT/ATOMIC/DONTCACHE y bits desconocidos
 * -95 EOPNOTSUPP sobre el memfd; con iovcnt 0 o suma
 * 0 devuelve 0 sin mirar las banderas, como el Linux
 * real, pero el offset menor que -1 sigue dando
 * EINVAL antes. El resto hereda de M-590/M-593/M-594:
 * iovec validado entero antes de transferir, segmento
 * malo dentro -14 sin parcial ni efectos, EOF 0,
 * parcial legal al fin y a la capacidad declarada de
 * 4096 con -28 ENOSPC si no cabe nada, hueco en cero,
 * sello F_SEAL_WRITE frenando con -1 EPERM tras la
 * cuenta 0 y las banderas y antes del puntero, y
 * tiempos actualizados solo con transferencia real.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 116 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (418-427, la serie
 * siguiente a la de preadv 408-417). Limite honesto:
 * solo el memfd es buscable porque todavia no hay
 * namespace de archivos ni archivos de disco,
 * capacidad fija declarada de 4096 bytes, banderas
 * ignoradas declarado en el camino no buscable salvo
 * el conflicto APPEND|NOAPPEND; el runtime Go todavia
 * no corre: le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: preadv2 Linux preadv2/pwritev2 "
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
static unsigned long long contador;

static long preadv2_(long fd, struct iovec_ *v, long n, long off,
                     long banderas)
{
    return linux_syscall6(327, fd, (long)v, n, off, 0, banderas);
}

static long pwritev2_(long fd, struct iovec_ *v, long n, long off,
                      long banderas)
{
    return linux_syscall6(328, fd, (long)v, n, off, 0, banderas);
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

    /* Basico: offset -1 usa la posicion actual y la
     * avanza en lectura y escritura, tambien con dup
     * compartiendo la posicion; offset explicito no la
     * mueve. */
    fd = linux_syscall6(319, (long)"preadv2", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"0123456789", 10, 0, 0, 0)
               != 10
        || linux_syscall6(8, fd, 3, 0, 0, 0, 0) != 3)
        return 418; /* memfd basico malo */
    poner(0, a, 2);
    poner(1, (void *)0, 0);
    poner(2, b, 2);
    if (preadv2_(fd, vec, 3, -1, 0) != 4 || !texto_es(a, "34", 2)
        || !texto_es(b, "56", 2) || posicion(fd) != 7)
        return 418; /* preadv2 -1 no usa/avanza posicion */
    poner(0, "XY", 2);
    if (pwritev2_(fd, vec, 1, -1, 0) != 2 || posicion(fd) != 9)
        return 418; /* pwritev2 -1 no usa/avanza posicion */
    poner(0, a, 10);
    if (preadv2_(fd, vec, 1, 0, 0) != 10
        || !texto_es(a, "0123456XY9", 10) || posicion(fd) != 9)
        return 418; /* offset explicito movio posicion */
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    poner(0, a, 1);
    if (otro != 4 || preadv2_(otro, vec, 1, -1, 0) != 1
        || a[0] != '9' || posicion(fd) != 10 || cerrar(otro) != 0)
        return 418; /* dup sin posicion compartida */

    /* Offset menor que -1: -22 sin efectos tambien con
     * iovcnt 0; EOF y parcial al fin con -1 sin mover
     * la posicion mas alla de lo transferido. */
    a[0] = 'Q';
    poner(0, a, 2);
    if (preadv2_(fd, vec, 1, -2, 0) != -22 || a[0] != 'Q'
        || pwritev2_(fd, vec, 1, -5, 0) != -22
        || preadv2_(fd, vec, 0, -2, 0) != -22
        || pwritev2_(fd, vec, 0, -2, 0) != -22
        || posicion(fd) != 10 || tamano(fd) != 10)
        return 419; /* offset menor que -1 malo */
    if (preadv2_(fd, vec, 1, -1, 0) != 0 || posicion(fd) != 10
        || linux_syscall6(8, fd, 8, 0, 0, 0, 0) != 8
        || preadv2_(fd, vec, 1, -1, 0) != 2
        || !texto_es(a, "Y9", 2) || posicion(fd) != 10)
        return 419; /* EOF/parcial con -1 malo */

    /* Banderas: aceptadas sin efecto sobre el memfd,
     * NOWAIT/ATOMIC/DONTCACHE y desconocidas -95 sin
     * efectos, APPEND|NOAPPEND -22, iovcnt 0 devuelve
     * 0 sin mirar banderas pero no el offset. */
    poner(0, a, 4);
    if (preadv2_(fd, vec, 1, 0, 0x1) != 4
        || preadv2_(fd, vec, 1, 0, 0x2) != 4
        || preadv2_(fd, vec, 1, 0, 0x4) != 4
        || preadv2_(fd, vec, 1, 0, 0x20) != 4
        || preadv2_(fd, vec, 1, 0, 0x100) != 4
        || posicion(fd) != 10)
        return 420; /* banderas aceptadas malas */
    a[0] = 'Q';
    if (preadv2_(fd, vec, 1, 0, 0x8) != -95 || a[0] != 'Q'
        || preadv2_(fd, vec, 1, 0, 0x40) != -95
        || preadv2_(fd, vec, 1, 0, 0x80) != -95
        || preadv2_(fd, vec, 1, 0, 0x200) != -95
        || preadv2_(fd, vec, 1, 0, -1) != -95
        || preadv2_(fd, vec, 1, 0, 0x30) != -22
        || preadv2_(fd, vec, 1, -2, 0x8) != -22
        || posicion(fd) != 10)
        return 420; /* banderas rechazadas malas */
    poner(0, "q", 1);
    if (pwritev2_(fd, vec, 1, 0, 0x8) != -95
        || pwritev2_(fd, vec, 1, 0, 0x30) != -22
        || pwritev2_(fd, vec, 0, 0, 0x8) != 0
        || pwritev2_(fd, vec, 0, 0, 0x30) != 0
        || preadv2_(fd, vec, 0, -2, 0x8) != -22
        || posicion(fd) != 10 || tamano(fd) != 10)
        return 420; /* banderas en escritura malas */

    /* RWF_APPEND: escribe al final sin importar el
     * offset, mueve la posicion solo si el offset es
     * -1; en lectura se ignora. */
    poner(0, "ab", 2);
    if (linux_syscall6(8, fd, 3, 0, 0, 0, 0) != 3
        || pwritev2_(fd, vec, 1, 0, 0x10) != 2
        || posicion(fd) != 3 || tamano(fd) != 12)
        return 421; /* APPEND explicito malo */
    poner(0, "cd", 2);
    if (pwritev2_(fd, vec, 1, -1, 0x10) != 2
        || posicion(fd) != 14 || tamano(fd) != 14)
        return 421; /* APPEND con -1 malo */
    poner(0, a, 14);
    if (preadv2_(fd, vec, 1, 0, 0x10) != 14
        || !texto_es(a, "0123456XY9abcd", 14) || posicion(fd) != 14)
        return 421; /* APPEND en lectura malo */

    /* Iovec validado entero antes de transferir como
     * M-590: segmento malo dentro -14 sin parcial ni
     * avance de posicion con -1; suma 0 devuelve 0. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0)
        return 422; /* preparacion iovec mala */
    a[0] = 'Q';
    poner(0, a, 2);
    poner(1, (void *)1, 2);
    if (preadv2_(fd, vec, 2, -1, 0) != -14 || a[0] != 'Q'
        || posicion(fd) != 0)
        return 422; /* EFAULT con parcial o avance */
    poner(0, (void *)1, 0);
    poner(1, (void *)0, 0);
    if (preadv2_(fd, vec, 2, -1, 0x8) != 0
        || pwritev2_(fd, vec, 2, -1, 0) != 0 || posicion(fd) != 0)
        return 422; /* suma 0 mala */
    poner(0, a, 4);
    if (preadv2_(fd, vec, -1, -1, 0) != -22
        || preadv2_(fd, vec, 65, -1, 0) != -22
        || preadv2_(fd, (struct iovec_ *)1, 1, -1, 0) != -14
        || posicion(fd) != 0)
        return 422; /* iovcnt/arreglo malo */

    /* Capacidad declarada 4096: parcial legal al borde
     * avanzando la posicion con -1, -28 ENOSPC si no
     * cabe nada sin moverla, APPEND al borde igual. */
    poner(0, "ab", 2);
    poner(1, (void *)1, 4);
    if (linux_syscall6(8, fd, 4094, 0, 0, 0, 0) != 4094
        || pwritev2_(fd, vec, 2, -1, 0) != 2
        || posicion(fd) != 4096 || tamano(fd) != 4096)
        return 423; /* parcial a la capacidad malo */
    poner(0, "x", 1);
    if (pwritev2_(fd, vec, 1, -1, 0) != -28 || posicion(fd) != 4096
        || pwritev2_(fd, vec, 1, -1, 0x10) != -28
        || pwritev2_(fd, vec, 0, -1, 0) != 0
        || linux_syscall6(77, fd, 14, 0, 0, 0, 0) != 0
        || tamano(fd) != 14
        || linux_syscall6(8, fd, 14, 0, 0, 0, 0) != 14)
        return 423; /* ENOSPC malo */

    /* Sello F_SEAL_WRITE: pwritev2 -1 con -1 EPERM sin
     * copiar ni avanzar, tras la cuenta 0 y las
     * banderas y antes del puntero; preadv2 sigue. */
    poner(0, "QQ", 2);
    if (linux_syscall6(72, fd, 1033, 0x8, 0, 0, 0) != 0
        || pwritev2_(fd, vec, 1, -1, 0) != -1
        || pwritev2_(fd, vec, 0, -1, 0) != 0
        || pwritev2_(fd, vec, 1, -1, 0x8) != -95
        || posicion(fd) != 14 || tamano(fd) != 14)
        return 424; /* sello de escritura malo */
    poner(0, (void *)1, 2);
    if (pwritev2_(fd, vec, 1, -1, 0) != -1)
        return 424; /* sello antes que puntero malo */
    poner(0, a, 4);
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || preadv2_(fd, vec, 1, -1, 0) != 4
        || !texto_es(a, "0123", 4) || posicion(fd) != 4)
        return 424; /* lectura sellada mala */

    /* No buscables: con offset -1 como readv/writev
     * (tuberia y eventfd de verdad), con offset
     * explicito -29 ESPIPE, menor que -1 -22, extremo
     * cruzado y fd epoll -9, fd malo -9 manda primero. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 4 || extremos[1] != 5
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(290, 5, 0, 0, 0, 0, 0) != 7
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 8)
        return 425; /* descriptores de prueba malos */
    poner(0, "hola", 4);
    if (pwritev2_(5, vec, 1, -1, 0) != 4)
        return 425; /* tuberia escritura -1 mala */
    poner(0, a, 4);
    if (preadv2_(4, vec, 1, -1, 0) != 4 || !texto_es(a, "hola", 4)
        || preadv2_(4, vec, 1, 0, 0) != -29
        || preadv2_(4, vec, 1, -2, 0) != -22
        || preadv2_(5, vec, 1, -1, 0) != -9
        || preadv2_(6, vec, 1, -1, 0) != -9
        || preadv2_(15, vec, 1, -1, 0) != -9)
        return 425; /* tuberia lectura mala */
    poner(0, "x", 1);
    if (pwritev2_(5, vec, 1, 0, 0) != -29
        || pwritev2_(4, vec, 1, -1, 0) != -9
        || pwritev2_(1, vec, 1, 0, 0) != -29
        || preadv2_(0, vec, 1, 0, 0) != -29)
        return 425; /* no buscable explicito malo */
    contador = 0;
    poner(0, &contador, 8);
    if (preadv2_(7, vec, 1, -1, 0) != 8 || contador != 5
        || preadv2_(7, vec, 1, 0, 0) != -29)
        return 425; /* eventfd -1 malo */
    contador = 3;
    if (pwritev2_(7, vec, 1, -1, 0) != 8
        || preadv2_(7, vec, 1, -1, 0) != 8 || contador != 3
        || pwritev2_(7, vec, 1, 0, 0) != -29
        || cerrar(8) != 0 || cerrar(7) != 0 || cerrar(6) != 0
        || cerrar(5) != 0 || cerrar(4) != 0 || cerrar(fd) != 0)
        return 425; /* eventfd escritura mala */

    /* Tiempos como read/write de M-592: preadv2 -1 que
     * transfiere mueve el acceso sin tocar la
     * modificacion y pwritev2 -1 mueve la modificacion
     * sin tocar el acceso; EOF, cuenta 0 y errores no
     * los mueven (resolucion RTC de 1 s: se duerme
     * 1,1 s entre medias para verlo de verdad). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4
        || linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0)
        return 426; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    plazo[0] = 1;
    plazo[1] = 100000000;
    poner(0, a, 2);
    if (acceso0 <= 0 || modificacion0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || preadv2_(fd, vec, 1, 100, 0) != 0
        || preadv2_(fd, vec, 0, -1, 0) != 0
        || campo(fd, 72) != acceso0
        || preadv2_(fd, vec, 1, -1, 0) != 2 || posicion(fd) != 2
        || campo(fd, 72) <= acceso0 || campo(fd, 88) != modificacion0)
        return 426; /* atime de preadv2 malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    poner(0, (void *)1, 1);
    if (linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || pwritev2_(fd, vec, 1, -1, 0) != -14
        || pwritev2_(fd, vec, 0, -1, 0) != 0
        || posicion(fd) != 2 || campo(fd, 88) != modificacion0)
        return 426; /* mtime de pwritev2 malo */
    poner(0, "!", 1);
    if (pwritev2_(fd, vec, 1, -1, 0x10) != 1 || posicion(fd) != 5
        || campo(fd, 88) <= modificacion0 || campo(fd, 72) != acceso0)
        return 426; /* mtime de pwritev2 malo */

    if (cerrar(fd) != 0)
        return 427; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 427; /* write final a stdout malo */

    return 116;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 427 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $427, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
