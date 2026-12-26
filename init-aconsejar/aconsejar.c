/* sync_file_range/readahead/fadvise64 estilo Linux
 * (M-601): trigesima pieza de la capa minima de
 * llamadas Linux que el runtime Go espera, tras
 * fsync de M-599. Es la familia de consejo de E/S:
 * sync_file_range (277), readahead (187) y
 * fadvise64 (221), verificada contra la semantica
 * del Linux real medida con syscall cruda sobre
 * memfd, tuberia, eventfd, epoll, timerfd y consola
 * de caracteres. sync_file_range devuelve 0 sobre
 * el memfd, el unico archivo regular todavia, con
 * banderas 0..7 (WAIT_BEFORE|WRITE|WAIT_AFTER) y
 * desplazamiento y longitud ignorados, tambien
 * negativos o enormes, sin mover la posicion, sin
 * tocar contenido ni tamano y sin actualizar ningun
 * tiempo (acceso, modificacion y cambio quedan como
 * estaban, tambien durmiendo 1,1 s entre medias por
 * la resolucion RTC declarada de 1 s), porque el
 * dato ya vive en memoria y no hay disco detras que
 * vaciar por rangos; banderas con bits fuera de 0x7
 * dan -22 EINVAL mandando sobre el -29 ESPIPE de
 * tuberia en ambas direcciones, eventfd, epoll,
 * timerfd y consola stdin, stdout y stderr, y
 * descriptor malo da -9 EBADF mandando sobre las
 * banderas. readahead devuelve 0 sobre el memfd con
 * desplazamiento y cuenta ignorados, tambien mas
 * alla del fin, sin mover posicion ni tiempos: no
 * hay cache de paginas que precargar porque el
 * memfd ya vive en memoria, declarado sin fingir
 * precarga; descriptores de solo escritura (extremo
 * de escritura de tuberia y consola stdout y
 * stderr) dan -9 EBADF y los legibles no regulares
 * (extremo de lectura, eventfd, epoll, timerfd y
 * stdin) dan -22 EINVAL, como el Linux real.
 * fadvise64 devuelve 0 sobre el memfd y tambien
 * sobre eventfd, epoll, timerfd y consola con
 * consejo 0..5 (NORMAL, RANDOM, SEQUENTIAL,
 * WILLNEED, DONTNEED y NOREUSE) y desplazamiento y
 * longitud ignorados, tambien negativos o enormes;
 * consejo fuera de rango da -22 EINVAL, pero la
 * tuberia en ambas direcciones da -29 ESPIPE
 * mandando sobre el consejo invalido, y descriptor
 * malo da -9 EBADF mandando sobre todo; DONTNEED no
 * descarta el contenido del memfd, como el Linux
 * real. Los sellos del memfd (WRITE, FUTURE_WRITE,
 * GROW, SHRINK y SEAL, solos o combinados) no frenan
 * ninguna de las tres. Limites honestos declarados:
 * sin namespace de archivos ni archivos de disco
 * todavia, la FAT del cargador no se finge como ese
 * namespace; sin cache de paginas que precargar,
 * descartar ni sincronizar por rangos, el consejo
 * se valida y se acepta sin fingir efecto sobre
 * disco; solo el memfd es archivo regular y su
 * contenido ya esta en memoria; sin mmap del memfd
 * todavia, y el runtime Go todavia no corre encima:
 * le falta clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia. Este programa, desde
 * anillo 3 y con la instruccion syscall real,
 * verifica todo eso y sale 120 por exit_group solo
 * si todo verifico, con un codigo de fallo distinto
 * por comprobacion (458-467, la serie siguiente a
 * la de fsync 448-457). */
static const char mensaje[] =
    "cargador: aconsejar Linux "
    "sync_file_range/readahead/fadvise64 "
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

#define ENORME ((long)0x7fffffffffffffffL)

static long sincronizar_rango(long fd, long off, long n,
                              long banderas)
{
    return linux_syscall6(277, fd, off, n, banderas, 0, 0);
}

static long precargar(long fd, long off, long cuenta)
{
    return linux_syscall6(187, fd, off, cuenta, 0, 0, 0);
}

static long aconsejar(long fd, long off, long n, long consejo)
{
    return linux_syscall6(221, fd, off, n, consejo, 0, 0);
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

    /* Basico: las tres devuelven 0 sobre el memfd
     * con todo el rango valido de banderas y consejo
     * y con desplazamiento y longitud ignorados,
     * tambien negativos, enormes y mas alla del fin,
     * sin mover posicion, contenido ni tamano. */
    fd = nuevo("aconsejar");
    if (fd < 0)
        return 458; /* memfd basico malo */
    for (i = 0; i <= 7; i++) {
        if (sincronizar_rango(fd, 0, 20, i) != 0)
            return 458; /* banderas validas malas */
    }
    for (i = 0; i <= 5; i++) {
        if (aconsejar(fd, 0, 20, i) != 0)
            return 458; /* consejo valido malo */
    }
    if (sincronizar_rango(fd, -1, -4096, 7) != 0
        || sincronizar_rango(fd, ENORME, ENORME, 0) != 0
        || sincronizar_rango(fd, 100000, 0, 2) != 0
        || precargar(fd, 0, 20) != 0
        || precargar(fd, -1, 0) != 0
        || precargar(fd, ENORME, ENORME) != 0
        || precargar(fd, 100000, 4096) != 0
        || aconsejar(fd, -1, -1, 4) != 0
        || aconsejar(fd, ENORME, ENORME, 3) != 0
        || aconsejar(fd, 100000, 0, 0) != 0
        || tamano(fd) != 20 || posicion(fd) != 3
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || cerrar(fd) != 0)
        return 458; /* rangos ignorados malos */

    /* Descriptor malo: -9 EBADF en las tres,
     * mandando sobre banderas y consejo invalidos,
     * como el Linux real. */
    if (sincronizar_rango(15, 0, 1, 0) != -9
        || sincronizar_rango(15, 0, 1, 8) != -9
        || sincronizar_rango(-1, 0, 1, -1) != -9
        || precargar(15, 0, 1) != -9
        || precargar(-3, 0, 1) != -9
        || aconsejar(15, 0, 1, 0) != -9
        || aconsejar(15, 0, 1, 9) != -9
        || aconsejar(9999, 0, 1, -1) != -9)
        return 459; /* fd malo malo */

    /* No regulares: sync_file_range da -29 ESPIPE
     * sobre tuberia en ambas direcciones, epoll,
     * eventfd, timerfd y consola, pero banderas
     * invalidas dan -22 EINVAL antes que ESPIPE;
     * fadvise64 da -29 sobre la tuberia mandando
     * sobre el consejo invalido y 0 o -22 segun el
     * consejo en el resto; readahead da -9 de solo
     * escritura y -22 legible no regular. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 7)
        return 460; /* descriptores de prueba malos */
    for (i = 0; i <= 7; i++) {
        if (sincronizar_rango(i, 0, 1, 0) != -29
            || sincronizar_rango(i, 0, 1, 8) != -22
            || sincronizar_rango(i, -1, -1, -1) != -22)
            return 460; /* sync_file_range no regular malo */
    }
    if (aconsejar(3, 0, 1, 0) != -29
        || aconsejar(4, 0, 1, 5) != -29
        || aconsejar(3, 0, 1, 9) != -29
        || aconsejar(4, 0, 1, -1) != -29)
        return 460; /* fadvise64 tuberia malo */
    for (i = 0; i <= 2; i++) {
        if (aconsejar(i, 0, 1, 0) != 0
            || aconsejar(i, 0, 1, 6) != -22)
            return 460; /* fadvise64 consola malo */
    }
    for (i = 5; i <= 7; i++) {
        if (aconsejar(i, 0, 1, 3) != 0
            || aconsejar(i, 0, 1, 9) != -22
            || aconsejar(i, -1, ENORME, 4) != 0)
            return 460; /* fadvise64 anonimo malo */
    }
    if (precargar(4, 0, 1) != -9 || precargar(1, 0, 1) != -9
        || precargar(2, 0, 1) != -9
        || precargar(3, 0, 1) != -22 || precargar(0, 0, 1) != -22
        || precargar(5, 0, 1) != -22 || precargar(6, 0, 1) != -22
        || precargar(7, 0, 1) != -22)
        return 460; /* readahead no regular malo */
    if (cerrar(7) != 0 || cerrar(6) != 0 || cerrar(5) != 0
        || cerrar(4) != 0 || cerrar(3) != 0)
        return 460; /* cierre no regular malo */

    /* Banderas y consejo invalidos sobre el memfd:
     * -22 EINVAL, sin tocar nada. */
    fd = nuevo("invalidos");
    if (fd < 0 || sincronizar_rango(fd, 0, 1, 8) != -22
        || sincronizar_rango(fd, 0, 1, 16) != -22
        || sincronizar_rango(fd, 0, 1, -1) != -22
        || aconsejar(fd, 0, 1, 6) != -22
        || aconsejar(fd, 0, 1, -1) != -22
        || aconsejar(fd, 0, 1, ENORME) != -22
        || tamano(fd) != 20 || posicion(fd) != 3
        || cerrar(fd) != 0)
        return 461; /* invalidos sobre memfd malos */

    /* Sellos: ninguno frena el consejo, ni solos ni
     * combinados, como el Linux real. */
    fd = nuevo("selloescritura");
    if (fd < 0 || sellar(fd, 0x8) != 0
        || sincronizar_rango(fd, 0, 20, 7) != 0
        || precargar(fd, 0, 20) != 0
        || aconsejar(fd, 0, 20, 4) != 0 || cerrar(fd) != 0)
        return 462; /* F_SEAL_WRITE malo */
    fd = nuevo("sellofuturo");
    if (fd < 0 || sellar(fd, 0x10) != 0
        || aconsejar(fd, 0, 20, 3) != 0 || cerrar(fd) != 0)
        return 462; /* F_SEAL_FUTURE_WRITE malo */
    fd = nuevo("sellocrecer");
    if (fd < 0 || sellar(fd, 0x4) != 0
        || precargar(fd, 0, 20) != 0 || cerrar(fd) != 0)
        return 462; /* F_SEAL_GROW malo */
    fd = nuevo("selloencoger");
    if (fd < 0 || sellar(fd, 0x2) != 0
        || sincronizar_rango(fd, 0, 20, 1) != 0
        || cerrar(fd) != 0)
        return 462; /* F_SEAL_SHRINK malo */
    fd = nuevo("sellotodos");
    if (fd < 0 || sellar(fd, 0x1e) != 0
        || sellar(fd, 0x1) != 0
        || sincronizar_rango(fd, 0, 20, 7) != 0
        || precargar(fd, 0, 20) != 0
        || aconsejar(fd, 0, 20, 4) != 0
        || tamano(fd) != 20 || posicion(fd) != 3
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || cerrar(fd) != 0)
        return 462; /* sellos combinados malos */

    /* Dup: aconsejar por el duplicado vale y no
     * mueve la posicion compartida; cerrar el
     * original no rompe el duplicado. */
    fd = nuevo("dup");
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (fd < 0 || otro != 4
        || sincronizar_rango(otro, 0, 20, 7) != 0
        || precargar(otro, 0, 20) != 0
        || aconsejar(otro, 0, 20, 2) != 0
        || posicion(fd) != 3 || posicion(otro) != 3
        || cerrar(fd) != 0
        || aconsejar(otro, 0, 20, 4) != 0
        || tamano(otro) != 20 || cerrar(otro) != 0)
        return 463; /* dup malo */

    /* Tiempos como el Linux real: el consejo no
     * actualiza acceso, modificacion ni cambio
     * (resolucion RTC de 1 s: se duerme 1,1 s entre
     * medias para verlo). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 464; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    cambio0 = campo(fd, 104);
    plazo[0] = 1;
    plazo[1] = 100000000;
    if (acceso0 <= 0 || modificacion0 <= 0 || cambio0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || sincronizar_rango(fd, 0, 4, 7) != 0
        || precargar(fd, 0, 4) != 0
        || aconsejar(fd, 0, 4, 4) != 0
        || aconsejar(fd, 0, 4, 3) != 0
        || campo(fd, 72) != acceso0
        || campo(fd, 88) != modificacion0
        || campo(fd, 104) != cambio0
        || cerrar(fd) != 0)
        return 464; /* tiempos malos */

    /* DONTNEED no descarta el contenido del memfd y
     * el dato sigue ahi tras todo el consejo,
     * tambien tras punchar con fallocate. */
    fd = nuevo("dato");
    if (fd < 0 || aconsejar(fd, 0, 20, 4) != 0
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || linux_syscall6(285, fd, 0x03, 5, 10, 0, 0) != 0
        || aconsejar(fd, 0, 20, 4) != 0
        || precargar(fd, 0, 20) != 0
        || sincronizar_rango(fd, 0, 20, 7) != 0
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "01234", 5)
        || !texto_es(a + 15, "FGHIJ", 5)
        || posicion(fd) != 3 || cerrar(fd) != 0)
        return 465; /* dato tras aconsejar malo */

    /* Memfd vacio y consejo repetido: 0 siempre. */
    fd = linux_syscall6(319, (long)"vacio", 0, 0, 0, 0, 0);
    if (fd != 3 || sincronizar_rango(fd, 0, 0, 7) != 0
        || precargar(fd, 0, 4096) != 0
        || aconsejar(fd, 0, 0, 4) != 0 || tamano(fd) != 0
        || cerrar(fd) != 0)
        return 466; /* memfd vacio malo */
    fd = nuevo("repetido");
    if (fd < 0)
        return 466; /* memfd repetido malo */
    for (i = 0; i < 5; i++) {
        if (sincronizar_rango(fd, 0, 20, 7) != 0
            || precargar(fd, 0, 20) != 0
            || aconsejar(fd, 0, 20, i) != 0)
            return 466; /* consejo repetido malo */
    }
    /* Descriptor cerrado: -9 en las tres, y el
     * numero reutilizado por un memfd nuevo vuelve
     * a aconsejar bien. */
    if (cerrar(fd) != 0
        || sincronizar_rango(fd, 0, 1, 0) != -9
        || precargar(fd, 0, 1) != -9
        || aconsejar(fd, 0, 1, 0) != -9)
        return 466; /* cerrado malo */
    fd = nuevo("reusado");
    if (fd < 0 || sincronizar_rango(fd, 0, 20, 7) != 0
        || precargar(fd, 0, 20) != 0
        || aconsejar(fd, 0, 20, 4) != 0 || cerrar(fd) != 0)
        return 466; /* reusado malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 467; /* write final a stdout malo */

    return 120;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 467 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $467, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
