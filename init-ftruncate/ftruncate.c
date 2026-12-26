/* ftruncate estilo Linux (M-596): vigesima septima
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras preadv2/pwritev2 de M-595.
 * Es ftruncate (77) sobre el memfd de M-591, donde ya
 * vivia desde M-591 sin verificacion dedicada, ahora
 * completado y verificado contra la semantica del
 * Linux real medida con syscall cruda sobre memfd,
 * tuberia, eventfd, epoll, timerfd y consola:
 * encoger descarta de verdad (al realargar lo
 * descartado vuelve en cero, no el dato viejo),
 * crecer rellena en cero, longitud 0 vacia, la
 * posicion no se mueve jamas (ni quedando mas alla
 * del nuevo fin, y escribir ahi deja hueco en cero),
 * longitud negativa da -22 EINVAL sin efectos y manda
 * incluso sobre un fd malo, fd malo con longitud
 * valida da -9 EBADF, y lo que no es archivo regular
 * (consola, tuberia en ambos extremos, eventfd,
 * epoll, timerfd) da -22 EINVAL, no -29 ESPIPE.
 * Sellos como el Linux real: F_SEAL_WRITE y
 * F_SEAL_FUTURE_WRITE no frenan ftruncate en ninguna
 * direccion, F_SEAL_GROW frena crecer con -1 EPERM
 * pero deja encoger y el mismo tamano, F_SEAL_SHRINK
 * frena encoger pero deja crecer y el mismo tamano,
 * y la longitud negativa manda sobre los sellos.
 * Tiempos como el Linux real: todo ftruncate con
 * exito actualiza modificacion y cambio, incluso al
 * mismo tamano, sin tocar el acceso; los errores no
 * mueven ningun tiempo. Limite honesto declarado:
 * la capacidad fija del memfd es 4096 bytes, asi que
 * pedir mas da -27 EFBIG sin cambiar nada (el Linux
 * real crece disperso hasta longitudes enormes; aqui
 * no se finge), con los sellos mandando antes que la
 * capacidad como en el Linux real verificado; solo
 * el memfd es archivo regular porque todavia no hay
 * namespace de archivos ni archivos de disco, sin
 * mmap del memfd todavia, y el runtime Go todavia no
 * corre encima: le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia. Este programa,
 * desde anillo 3 y con la instruccion syscall real,
 * verifica todo eso y sale 117 por exit_group solo
 * si todo verifico, con un codigo de fallo distinto
 * por comprobacion (428-437, la serie siguiente a la
 * de preadv2 418-427). */
static const char mensaje[] =
    "cargador: ftruncate Linux ftruncate "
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

static char a[64];
static unsigned char st[144];
static int extremos[2];
static long plazo[2];

static long truncar(long fd, long longitud)
{
    return linux_syscall6(77, fd, longitud, 0, 0, 0, 0);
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

static int ceros(const char *x, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (x[i] != 0)
            return 0;
    return 1;
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long sellar(long fd, long sellos)
{
    return linux_syscall6(72, fd, 1033, sellos, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    long fd, otro, acceso0, modificacion0, cambio0;

    /* Basico: encoger descarta, crecer rellena en
     * cero, longitud 0 vacia y la posicion no se
     * mueve en ningun caso. */
    fd = linux_syscall6(319, (long)"ftruncate", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"0123456789", 10, 0, 0, 0)
               != 10
        || linux_syscall6(8, fd, 3, 0, 0, 0, 0) != 3)
        return 428; /* memfd basico malo */
    if (truncar(fd, 4) != 0 || tamano(fd) != 4
        || posicion(fd) != 3
        || linux_syscall6(17, fd, (long)a, 10, 0, 0, 0) != 4
        || !texto_es(a, "0123", 4) || posicion(fd) != 3)
        return 428; /* encoger malo */
    if (truncar(fd, 12) != 0 || tamano(fd) != 12
        || posicion(fd) != 3
        || linux_syscall6(17, fd, (long)a, 12, 0, 0, 0) != 12
        || !texto_es(a, "0123", 4) || !ceros(a + 4, 8))
        return 428; /* crecer con ceros malo */
    if (truncar(fd, 0) != 0 || tamano(fd) != 0
        || posicion(fd) != 3
        || linux_syscall6(17, fd, (long)a, 4, 0, 0, 0) != 0)
        return 428; /* vaciar malo */

    /* Longitud negativa: -22 sin efectos y manda
     * incluso sobre un fd malo, como el Linux real;
     * fd malo con longitud valida -9. */
    if (truncar(fd, 10) != 0 || truncar(fd, -1) != -22
        || truncar(fd, -4096) != -22 || tamano(fd) != 10
        || posicion(fd) != 3 || truncar(15, 0) != -9
        || truncar(15, -1) != -22 || truncar(-3, 0) != -9
        || truncar(-3, -1) != -22)
        return 429; /* negativa/orden malo */

    /* Capacidad declarada 4096: justo al borde vale
     * con ceros hasta el fin, pasarse da -27 EFBIG
     * declarado sin cambiar tamano ni posicion, tambien
     * con longitud enorme que el Linux real aceptaria
     * dispersa y aqui no se finge. */
    if (truncar(fd, 4096) != 0 || tamano(fd) != 4096
        || posicion(fd) != 3
        || linux_syscall6(17, fd, (long)a, 8, 4088, 0, 0) != 8
        || !ceros(a, 8) || truncar(fd, 4097) != -27
        || truncar(fd, (long)1 << 62) != -27
        || tamano(fd) != 4096 || posicion(fd) != 3
        || truncar(fd, 10) != 0 || tamano(fd) != 10)
        return 430; /* capacidad declarada mala */

    /* Sellos de escritura: F_SEAL_WRITE y
     * F_SEAL_FUTURE_WRITE no frenan ftruncate en
     * ninguna direccion, como el Linux real. */
    if (sellar(fd, 0x8) != 0 || truncar(fd, 20) != 0
        || truncar(fd, 5) != 0 || truncar(fd, 5) != 0
        || tamano(fd) != 5 || cerrar(fd) != 0)
        return 431; /* F_SEAL_WRITE frenando */
    fd = linux_syscall6(319, (long)"futuro", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"abc", 3, 0, 0, 0) != 3
        || sellar(fd, 0x10) != 0 || truncar(fd, 9) != 0
        || truncar(fd, 1) != 0 || tamano(fd) != 1
        || cerrar(fd) != 0)
        return 431; /* F_SEAL_FUTURE_WRITE frenando */

    /* Sellos de tamano: GROW frena crecer con -1 y
     * deja encoger y el mismo tamano, mandando antes
     * que la capacidad; SHRINK frena encoger y deja
     * crecer y el mismo tamano; la negativa manda
     * sobre ambos sellos con -22. */
    fd = linux_syscall6(319, (long)"crecer", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"abc", 3, 0, 0, 0) != 3
        || sellar(fd, 0x4) != 0 || truncar(fd, 10) != -1
        || truncar(fd, 5000) != -1 || truncar(fd, -5) != -22
        || tamano(fd) != 3 || truncar(fd, 1) != 0
        || truncar(fd, 1) != 0 || tamano(fd) != 1
        || cerrar(fd) != 0)
        return 432; /* F_SEAL_GROW malo */
    fd = linux_syscall6(319, (long)"encoger", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"abc", 3, 0, 0, 0) != 3
        || sellar(fd, 0x2) != 0 || truncar(fd, 1) != -1
        || truncar(fd, -5) != -22 || tamano(fd) != 3
        || truncar(fd, 10) != 0 || truncar(fd, 10) != 0
        || tamano(fd) != 10 || cerrar(fd) != 0)
        return 432; /* F_SEAL_SHRINK malo */

    /* No regulares: consola, tuberia en ambos
     * extremos, epoll, eventfd y timerfd dan -22
     * EINVAL, no -29 ESPIPE, como el Linux real. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 7)
        return 433; /* descriptores de prueba malos */
    if (truncar(0, 0) != -22 || truncar(1, 0) != -22
        || truncar(2, 0) != -22 || truncar(3, 0) != -22
        || truncar(4, 0) != -22 || truncar(3, -1) != -22
        || truncar(5, 0) != -22 || truncar(6, 0) != -22
        || truncar(7, 0) != -22 || cerrar(7) != 0
        || cerrar(6) != 0 || cerrar(5) != 0 || cerrar(4) != 0
        || cerrar(3) != 0)
        return 433; /* no regular malo */

    /* Posicion y dup: truncar por el duplicado se ve
     * en el original compartiendo tamano y posicion,
     * la posicion mas alla del fin no se mueve y
     * escribir ahi deja hueco en cero. */
    fd = linux_syscall6(319, (long)"posicion", 2, 0, 0, 0, 0);
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (fd != 3 || otro != 4
        || linux_syscall6(1, fd, (long)"abcd", 4, 0, 0, 0) != 4
        || linux_syscall6(8, fd, 10, 0, 0, 0, 0) != 10
        || truncar(otro, 2) != 0 || tamano(fd) != 2
        || posicion(fd) != 10 || posicion(otro) != 10
        || linux_syscall6(1, fd, (long)"Z", 1, 0, 0, 0) != 1
        || tamano(fd) != 11 || posicion(fd) != 11
        || linux_syscall6(17, fd, (long)a, 11, 0, 0, 0) != 11
        || !texto_es(a, "ab", 2) || !ceros(a + 2, 8)
        || a[10] != 'Z' || cerrar(otro) != 0 || cerrar(fd) != 0)
        return 434; /* posicion/dup malo */

    /* Realargar no resucita lo descartado: encoger y
     * volver a crecer rellena en cero, y truncar al
     * mismo tamano deja el contenido intacto. */
    fd = linux_syscall6(319, (long)"resucitar", 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"abcdefgh", 8, 0, 0, 0)
               != 8
        || truncar(fd, 2) != 0 || truncar(fd, 8) != 0
        || linux_syscall6(17, fd, (long)a, 8, 0, 0, 0) != 8
        || !texto_es(a, "ab", 2) || !ceros(a + 2, 6)
        || truncar(fd, 8) != 0
        || linux_syscall6(17, fd, (long)a, 8, 0, 0, 0) != 8
        || !texto_es(a, "ab", 2) || !ceros(a + 2, 6)
        || cerrar(fd) != 0)
        return 435; /* realargar/mismo tamano malo */

    /* Tiempos como el Linux real: truncar con exito
     * actualiza modificacion y cambio incluso al
     * mismo tamano sin tocar el acceso, y los errores
     * no mueven ningun tiempo (resolucion RTC de 1 s:
     * se duerme 1,1 s entre medias para verlo). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 436; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    cambio0 = campo(fd, 104);
    plazo[0] = 1;
    plazo[1] = 100000000;
    if (acceso0 <= 0 || modificacion0 <= 0 || cambio0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || truncar(fd, -1) != -22 || truncar(fd, 4097) != -27
        || campo(fd, 88) != modificacion0
        || campo(fd, 104) != cambio0
        || truncar(fd, 4) != 0 || campo(fd, 72) != acceso0
        || campo(fd, 88) <= modificacion0
        || campo(fd, 104) <= cambio0)
        return 436; /* tiempos de ftruncate malos */
    modificacion0 = campo(fd, 88);
    if (linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || truncar(fd, 2) != 0 || tamano(fd) != 2
        || campo(fd, 88) <= modificacion0
        || campo(fd, 72) != acceso0)
        return 436; /* tiempos al encoger malos */
    if (cerrar(fd) != 0)
        return 437; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 437; /* write final a stdout malo */

    return 117;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 437 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $437, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
