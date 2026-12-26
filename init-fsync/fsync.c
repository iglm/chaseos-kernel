/* fsync/fdatasync/sync/syncfs estilo Linux (M-599):
 * vigesima novena pieza de la capa minima de
 * llamadas Linux que el runtime Go espera, tras
 * fallocate de M-598. Es la familia de
 * sincronizacion a disco: fsync (74), fdatasync
 * (75), sync (162) y syncfs (306), verificada
 * contra la semantica del Linux real medida con
 * syscall cruda sobre memfd, tuberia, eventfd,
 * epoll, timerfd y consola de caracteres. Sobre el
 * memfd, el unico archivo regular todavia, fsync y
 * fdatasync devuelven 0 sin mover la posicion, sin
 * tocar contenido ni tamano y sin actualizar
 * ningun tiempo (acceso, modificacion y cambio
 * quedan como estaban, tambien durmiendo 1,1 s
 * entre medias por la resolucion RTC declarada de
 * 1 s), porque el dato ya vive en memoria y no hay
 * disco detras que vaciar: no se finge una
 * escritura a disco que no existe. Sobre todo lo
 * que no es archivo regular (extremos de tuberia,
 * eventfd, epoll, timerfd y consola stdin, stdout
 * y stderr) fsync y fdatasync dan -22 EINVAL como
 * el Linux real, sin importar la direccion del
 * extremo. syncfs devuelve 0 sobre cualquier
 * descriptor valido, tambien tuberia, epoll,
 * eventfd, timerfd y consola, como el Linux real,
 * porque sincroniza el sistema de archivos entero
 * del descriptor y aqui no hay ninguno sucio que
 * vaciar; sync devuelve 0 siempre, sin argumentos.
 * Descriptor malo o ya cerrado da -9 EBADF en las
 * tres llamadas con descriptor, mandando sobre
 * todo. Los sellos del memfd (WRITE, FUTURE_WRITE,
 * GROW, SHRINK y SEAL, solos o combinados) no
 * frenan ninguna de las cuatro, como el Linux
 * real. Limites honestos declarados: sin namespace
 * de archivos ni archivos de disco todavia, la FAT
 * del cargador no se finge como ese namespace, asi
 * que no hay datos sucios de disco que sincronizar
 * ni errores de E/S de disco que devolver; solo el
 * memfd es archivo regular y su contenido ya esta
 * en memoria; sin mmap del memfd todavia, y el
 * runtime Go todavia no corre encima: le falta
 * clone/hilos de verdad y una arena mayor; sin
 * WiFi real todavia. Este programa, desde anillo 3
 * y con la instruccion syscall real, verifica todo
 * eso y sale 119 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (448-457, la serie siguiente a la
 * de fallocate 438-447). */
static const char mensaje[] =
    "cargador: fsync Linux fsync/fdatasync/sync/syncfs "
    "verificados en anillo 3\n";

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

static long sincronizar(long fd)
{
    return linux_syscall6(74, fd, 0, 0, 0, 0, 0); /* fsync */
}

static long sincronizar_datos(long fd)
{
    return linux_syscall6(75, fd, 0, 0, 0, 0, 0); /* fdatasync */
}

static long sincronizar_fs(long fd)
{
    return linux_syscall6(306, fd, 0, 0, 0, 0, 0); /* syncfs */
}

static long sincronizar_todo(void)
{
    return linux_syscall6(162, 0, 0, 0, 0, 0, 0); /* sync */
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

static long leer(long fd, long n, long off)
{
    return linux_syscall6(17, fd, (long)a, n, off, 0, 0);
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long sellar(long fd, long sellos)
{
    return linux_syscall6(72, fd, 1033, sellos, 0, 0, 0);
}

static long nuevo(const char *nombre)
{
    long fd = linux_syscall6(319, (long)nombre, 2, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"0123456789ABCDEFGHIJ",
                          20, 0, 0, 0) != 20
        || linux_syscall6(8, fd, 3, 0, 0, 0, 0) != 3)
        return -1;
    return fd;
}

__attribute__((used)) long verificar(void)
{
    long fd, otro, acceso0, modificacion0, cambio0;
    long i;

    /* Basico: fsync, fdatasync, syncfs y sync sobre
     * el memfd devuelven 0 repetidos, sin mover la
     * posicion ni tocar contenido o tamano, tambien
     * tras escribir, truncar y asignar. */
    fd = nuevo("fsync");
    if (fd < 0 || sincronizar(fd) != 0
        || sincronizar_datos(fd) != 0
        || sincronizar_fs(fd) != 0
        || sincronizar_todo() != 0
        || sincronizar(fd) != 0 || tamano(fd) != 20
        || posicion(fd) != 3 || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20))
        return 448; /* basico malo */
    if (linux_syscall6(1, fd, (long)"XYZ", 3, 0, 0, 0) != 3
        || sincronizar_datos(fd) != 0
        || linux_syscall6(77, fd, 10, 0, 0, 0, 0) != 0
        || sincronizar(fd) != 0 || tamano(fd) != 10
        || linux_syscall6(285, fd, 0, 30, 5, 0, 0) != 0
        || sincronizar(fd) != 0 || tamano(fd) != 35
        || posicion(fd) != 6 || leer(fd, 10, 0) != 10
        || !texto_es(a, "012XYZ6789", 10)
        || cerrar(fd) != 0)
        return 448; /* tras mutar malo */
    fd = linux_syscall6(319, (long)"vacio", 0, 0, 0, 0, 0);
    if (fd != 3 || sincronizar(fd) != 0
        || sincronizar_datos(fd) != 0 || tamano(fd) != 0
        || cerrar(fd) != 0)
        return 448; /* memfd vacio malo */

    /* Descriptor malo: -9 EBADF en fsync, fdatasync
     * y syncfs, como el Linux real. */
    if (sincronizar(15) != -9 || sincronizar_datos(15) != -9
        || sincronizar_fs(15) != -9
        || sincronizar(-1) != -9 || sincronizar_datos(-3) != -9
        || sincronizar_fs(9999) != -9)
        return 449; /* fd malo malo */

    /* No regulares: fsync y fdatasync dan -22 EINVAL
     * sobre tuberia en ambas direcciones, epoll,
     * eventfd, timerfd y consola, mientras syncfs
     * da 0 sobre todos ellos, como el Linux real. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 7)
        return 450; /* descriptores de prueba malos */
    for (i = 0; i <= 7; i++) {
        if (sincronizar(i) != -22
            || sincronizar_datos(i) != -22
            || sincronizar_fs(i) != 0)
            return 450; /* no regular malo */
    }
    if (sincronizar_todo() != 0
        || cerrar(7) != 0 || cerrar(6) != 0
        || cerrar(5) != 0 || cerrar(4) != 0
        || cerrar(3) != 0)
        return 450; /* cierre no regular malo */

    /* Sellos: ninguno frena la sincronizacion, ni
     * solos ni combinados, como el Linux real. */
    fd = nuevo("selloescritura");
    if (fd < 0 || sellar(fd, 0x8) != 0
        || sincronizar(fd) != 0 || sincronizar_datos(fd) != 0
        || sincronizar_fs(fd) != 0 || cerrar(fd) != 0)
        return 451; /* F_SEAL_WRITE malo */
    fd = nuevo("sellofuturo");
    if (fd < 0 || sellar(fd, 0x10) != 0
        || sincronizar(fd) != 0 || cerrar(fd) != 0)
        return 451; /* F_SEAL_FUTURE_WRITE malo */
    fd = nuevo("sellocrecer");
    if (fd < 0 || sellar(fd, 0x4) != 0
        || sincronizar(fd) != 0 || cerrar(fd) != 0)
        return 451; /* F_SEAL_GROW malo */
    fd = nuevo("selloencoger");
    if (fd < 0 || sellar(fd, 0x2) != 0
        || sincronizar(fd) != 0 || cerrar(fd) != 0)
        return 451; /* F_SEAL_SHRINK malo */
    fd = nuevo("sellotodos");
    if (fd < 0 || sellar(fd, 0x1e) != 0
        || sellar(fd, 0x1) != 0
        || sincronizar(fd) != 0 || sincronizar_datos(fd) != 0
        || sincronizar_fs(fd) != 0 || sincronizar_todo() != 0
        || tamano(fd) != 20 || posicion(fd) != 3
        || cerrar(fd) != 0)
        return 451; /* sellos combinados malos */

    /* Dup: sincronizar por el duplicado vale y no
     * mueve la posicion compartida; cerrar el
     * original no rompe el duplicado. */
    fd = nuevo("dup");
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (fd < 0 || otro != 4 || sincronizar(otro) != 0
        || sincronizar_datos(otro) != 0
        || posicion(fd) != 3 || posicion(otro) != 3
        || cerrar(fd) != 0 || sincronizar(otro) != 0
        || sincronizar_fs(otro) != 0 || tamano(otro) != 20
        || cerrar(otro) != 0)
        return 452; /* dup malo */

    /* Tiempos como el Linux real: sincronizar no
     * actualiza acceso, modificacion ni cambio,
     * tampoco syncfs ni sync (resolucion RTC de 1 s:
     * se duerme 1,1 s entre medias para verlo). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 453; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    cambio0 = campo(fd, 104);
    plazo[0] = 1;
    plazo[1] = 100000000;
    if (acceso0 <= 0 || modificacion0 <= 0 || cambio0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || sincronizar(fd) != 0 || sincronizar_datos(fd) != 0
        || sincronizar_fs(fd) != 0 || sincronizar_todo() != 0
        || campo(fd, 72) != acceso0
        || campo(fd, 88) != modificacion0
        || campo(fd, 104) != cambio0
        || cerrar(fd) != 0)
        return 453; /* tiempos malos */

    /* sync repetido y con argumentos basura: el
     * Linux real lo ignora todo y devuelve 0. */
    for (i = 0; i < 5; i++) {
        if (sincronizar_todo() != 0)
            return 454; /* sync repetido malo */
    }
    if (linux_syscall6(162, 12345, -7, 999, 0, 0, 0) != 0)
        return 454; /* sync con basura malo */

    /* El dato sigue ahi tras sincronizar: escribir,
     * punchar y releer tras cada sincronizacion. */
    fd = nuevo("dato");
    if (fd < 0
        || linux_syscall6(285, fd, 0x03, 5, 10, 0, 0) != 0
        || sincronizar_datos(fd) != 0
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "01234", 5) || !ceros(a + 5, 10)
        || !texto_es(a + 15, "FGHIJ", 5)
        || sincronizar(fd) != 0 || posicion(fd) != 3
        || cerrar(fd) != 0)
        return 455; /* dato tras sincronizar malo */

    /* Descriptor cerrado: -9 en las tres, y el
     * numero reutilizado por un memfd nuevo vuelve
     * a sincronizar bien. */
    fd = nuevo("cerrado");
    if (fd < 0 || cerrar(fd) != 0
        || sincronizar(fd) != -9
        || sincronizar_datos(fd) != -9
        || sincronizar_fs(fd) != -9)
        return 456; /* cerrado malo */
    fd = nuevo("reusado");
    if (fd < 0 || sincronizar(fd) != 0
        || sincronizar_datos(fd) != 0 || cerrar(fd) != 0)
        return 456; /* reusado malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 457; /* write final a stdout malo */

    return 119;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 457 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $457, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
