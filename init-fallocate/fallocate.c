/* fallocate estilo Linux (M-598): vigesima octava
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras ftruncate de M-596. Es
 * fallocate (285) sobre el memfd de M-591,
 * verificado contra la semantica del Linux real
 * medida con syscall cruda sobre memfd, tuberia,
 * eventfd, epoll, timerfd y consola de caracteres.
 * Solo tres modos tienen exito sobre un memfd, como
 * en el Linux real, cuyo shmem no ofrece los demas:
 * modo 0 asigna y crece el tamano si el fin del
 * rango pasa el fin del archivo, sin encoger jamas
 * y con el hueco en cero; FALLOC_FL_KEEP_SIZE
 * (0x01) asigna sin cambiar el tamano;
 * FALLOC_FL_PUNCH_HOLE|KEEP_SIZE (0x03) pone en
 * cero el rango dentro del archivo sin cambiar el
 * tamano, tambien pasando el fin o naciendo mas
 * alla de el. La posicion no se mueve jamas y el
 * contenido fuera del rango queda intacto.
 * ZERO_RANGE (0x10 con o sin KEEP_SIZE),
 * COLLAPSE_RANGE (0x08), INSERT_RANGE (0x20),
 * UNSHARE_RANGE (0x40 con o sin KEEP_SIZE) y
 * WRITE_ZEROES (0x80) dan -95 EOPNOTSUPP como el
 * memfd real, sin fingirlos. Orden de validacion
 * como el Linux real: fd malo -9 EBADF mandando
 * sobre todo, desplazamiento negativo o longitud
 * cero o negativa -22 EINVAL, modo invalido en
 * general -95 (PUNCH_HOLE sin KEEP_SIZE, COLLAPSE
 * o INSERT combinados, UNSHARE con bits que no
 * sean KEEP_SIZE, NO_HIDE_STALE 0x04 en cualquier
 * combinacion, WRITE_ZEROES combinado y bits
 * desconocidos), lo abierto solo para lectura
 * (stdin, extremo de lectura de tuberia) -9
 * EBADF, tuberia de escritura -29 ESPIPE, y
 * consola de salida, epoll, eventfd y timerfd -19
 * ENODEV; el fin del rango pasando el maximo con
 * signo da -27 EFBIG mandando incluso sobre los
 * modos no ofrecidos y sobre los sellos. Sellos
 * como el Linux real: F_SEAL_WRITE y
 * F_SEAL_FUTURE_WRITE frenan PUNCH_HOLE con -1
 * EPERM pero dejan asignar y crecer, F_SEAL_GROW
 * frena con -1 asignar con el fin pasando el
 * tamano tambien con KEEP_SIZE, dejando el fin
 * justo en el tamano y PUNCH_HOLE, y F_SEAL_SHRINK
 * y F_SEAL_SEAL no frenan ningun modo; los sellos
 * mandan antes que la capacidad. Tiempos como el
 * Linux real: todo exito actualiza modificacion y
 * cambio sin tocar el acceso, y los errores no
 * mueven ningun tiempo. Limite honesto declarado:
 * la capacidad fija del memfd es 4096 bytes, asi
 * que asignar en modo 0 o KEEP_SIZE pasando la
 * capacidad da -27 EFBIG sin cambiar nada (el
 * Linux real asigna paginas de verdad hasta rangos
 * enormes; aqui no se finge), mientras punchar
 * mas alla de la capacidad si vale porque no hay
 * que guardar nada; sin extents todavia, los
 * bloques de fstat siguen el modelo de pagina por
 * longitud y fallocate no los mueve; solo el
 * memfd es archivo regular porque todavia no hay
 * namespace de archivos ni archivos de disco, sin
 * mmap del memfd todavia, y el runtime Go todavia
 * no corre encima: le falta clone/hilos de verdad
 * y una arena mayor; sin WiFi real todavia. Este
 * programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 118 por
 * exit_group solo si todo verifico, con un codigo
 * de fallo distinto por comprobacion (438-447, la
 * serie siguiente a la de ftruncate 428-437). */
static const char mensaje[] =
    "cargador: fallocate Linux fallocate "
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

static long asignar(long fd, long modo, long off, long len)
{
    return linux_syscall6(285, fd, modo, off, len, 0, 0);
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
    const long maximo = (long)0x7fffffffffffffffULL;

    /* Basico: modo 0 dentro no encoge ni toca el
     * contenido, modo 0 pasando el fin crece con el
     * hueco en cero, KEEP_SIZE no cambia el tamano y
     * PUNCH_HOLE|KEEP_SIZE pone ceros en el rango,
     * todo sin mover la posicion. */
    fd = nuevo("fallocate");
    if (fd < 0 || asignar(fd, 0, 5, 10) != 0
        || tamano(fd) != 20 || posicion(fd) != 3
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || asignar(fd, 0, 0, 5) != 0 || tamano(fd) != 20)
        return 438; /* modo 0 dentro malo */
    if (asignar(fd, 0, 30, 5) != 0 || tamano(fd) != 35
        || posicion(fd) != 3 || leer(fd, 35, 0) != 35
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || !ceros(a + 20, 15))
        return 438; /* modo 0 crecer malo */
    if (asignar(fd, 0x01, 30, 20) != 0 || tamano(fd) != 35
        || posicion(fd) != 3
        || asignar(fd, 0, 0, 50) != 0 || tamano(fd) != 50
        || leer(fd, 50, 0) != 50 || !ceros(a + 20, 30))
        return 438; /* KEEP_SIZE malo */
    if (asignar(fd, 0x03, 5, 10) != 0 || tamano(fd) != 50
        || posicion(fd) != 3 || leer(fd, 20, 0) != 20
        || !texto_es(a, "01234", 5) || !ceros(a + 5, 10)
        || !texto_es(a + 15, "FGHIJ", 5)
        || asignar(fd, 0x03, 45, 100) != 0
        || asignar(fd, 0x03, 500, 10) != 0
        || tamano(fd) != 50 || cerrar(fd) != 0)
        return 438; /* PUNCH_HOLE malo */

    /* Modos validos en general pero no ofrecidos por
     * el memfd real: -95 sin efectos, como Linux. */
    fd = nuevo("noofrecidos");
    if (fd < 0 || asignar(fd, 0x10, 5, 5) != -95
        || asignar(fd, 0x11, 5, 5) != -95
        || asignar(fd, 0x08, 5, 5) != -95
        || asignar(fd, 0x20, 5, 5) != -95
        || asignar(fd, 0x40, 0, 10) != -95
        || asignar(fd, 0x41, 15, 10) != -95
        || asignar(fd, 0x80, 5, 5) != -95
        || tamano(fd) != 20 || posicion(fd) != 3
        || leer(fd, 20, 0) != 20
        || !texto_es(a, "0123456789ABCDEFGHIJ", 20)
        || cerrar(fd) != 0)
        return 439; /* modos no ofrecidos malos */

    /* Combinaciones invalidas en general: -95 sin
     * efectos, como el Linux real modo por modo. */
    fd = nuevo("invalidos");
    if (fd < 0 || asignar(fd, 0x02, 5, 5) != -95
        || asignar(fd, 0x09, 5, 5) != -95
        || asignar(fd, 0x21, 5, 5) != -95
        || asignar(fd, 0x42, 5, 5) != -95
        || asignar(fd, 0x13, 5, 5) != -95
        || asignar(fd, 0x04, 5, 5) != -95
        || asignar(fd, 0x05, 5, 5) != -95
        || asignar(fd, 0x07, 5, 5) != -95
        || asignar(fd, 0x81, 5, 5) != -95
        || asignar(fd, 0x100, 5, 5) != -95
        || asignar(fd, -1, 5, 5) != -95
        || tamano(fd) != 20 || posicion(fd) != 3
        || cerrar(fd) != 0)
        return 440; /* combinaciones invalidas malas */

    /* Rango invalido y orden: fd malo -9 manda sobre
     * todo, el rango -22 manda sobre el modo -95 y
     * sobre los sellos, como el Linux real. */
    fd = nuevo("orden");
    if (fd < 0 || asignar(fd, 0, -1, 5) != -22
        || asignar(fd, 0, 0, 0) != -22
        || asignar(fd, 0, 0, -5) != -22
        || asignar(15, 0, 0, 5) != -9
        || asignar(15, 0, -1, 5) != -9
        || asignar(15, 0x100, 0, 5) != -9
        || asignar(-3, 0, 0, 5) != -9
        || asignar(fd, 0x100, -1, 5) != -22
        || asignar(fd, 0x02, 0, 0) != -22
        || tamano(fd) != 20 || posicion(fd) != 3
        || cerrar(fd) != 0)
        return 441; /* rango/orden malo */

    /* Capacidad declarada 4096 y desbordamiento:
     * asignar justo al borde vale, pasarse da -27
     * EFBIG sin cambiar nada en modo 0 y KEEP_SIZE,
     * punchar mas alla vale, y el fin pasando el
     * maximo da -27 incluso en modos no ofrecidos. */
    fd = nuevo("capacidad");
    if (fd < 0 || asignar(fd, 0, 0, 4096) != 0
        || tamano(fd) != 4096 || posicion(fd) != 3
        || leer(fd, 8, 4088) != 8 || !ceros(a, 8)
        || asignar(fd, 0, 4096, 1) != -27
        || asignar(fd, 0x01, 4090, 10) != -27
        || asignar(fd, 0x01, 0, 4096) != 0
        || tamano(fd) != 4096
        || asignar(fd, 0x03, 5000, 100) != 0
        || asignar(fd, 0x03, (long)1 << 62, 10) != 0
        || tamano(fd) != 4096 || posicion(fd) != 3)
        return 442; /* capacidad declarada mala */
    if (asignar(fd, 0, maximo - 5, 10) != -27
        || asignar(fd, 0x01, maximo - 5, 10) != -27
        || asignar(fd, 0x03, maximo - 5, 10) != -27
        || asignar(fd, 0x10, maximo - 5, 10) != -27
        || asignar(fd, 0x08, maximo - 5, 10) != -27
        || asignar(fd, 0x100, maximo - 5, 10) != -95
        || tamano(fd) != 4096 || cerrar(fd) != 0)
        return 442; /* desbordamiento malo */

    /* Sellos de escritura: WRITE y FUTURE_WRITE
     * frenan punchar con -1 y dejan asignar y crecer
     * en modo 0 y KEEP_SIZE, como el Linux real. */
    fd = nuevo("sellosescritura");
    if (fd < 0 || sellar(fd, 0x8) != 0
        || asignar(fd, 0x03, 5, 5) != -1
        || asignar(fd, 0x03, 500, 10) != -1
        || asignar(fd, 0, 15, 10) != 0 || tamano(fd) != 25
        || asignar(fd, 0x01, 30, 10) != 0
        || tamano(fd) != 25 || cerrar(fd) != 0)
        return 443; /* F_SEAL_WRITE malo */
    fd = nuevo("sellosfuturo");
    if (fd < 0 || sellar(fd, 0x10) != 0
        || asignar(fd, 0x03, 5, 5) != -1
        || asignar(fd, 0, 15, 10) != 0 || tamano(fd) != 25
        || cerrar(fd) != 0)
        return 443; /* F_SEAL_FUTURE_WRITE malo */

    /* Sello de crecimiento: GROW frena asignar con el
     * fin pasando el tamano en modo 0 y KEEP_SIZE,
     * deja el fin justo en el tamano y punchar, y
     * manda antes que la capacidad; SHRINK y SEAL no
     * frenan ningun modo, como el Linux real. */
    fd = nuevo("sellocrecer");
    if (fd < 0 || sellar(fd, 0x4) != 0
        || asignar(fd, 0, 15, 6) != -1
        || asignar(fd, 0x01, 15, 6) != -1
        || asignar(fd, 0, 0, 5000) != -1
        || asignar(fd, 0x10, 15, 10) != -95
        || asignar(fd, 0, -1, 10) != -22
        || asignar(fd, 0, maximo - 5, 10) != -27
        || tamano(fd) != 20 || asignar(fd, 0, 15, 5) != 0
        || asignar(fd, 0x01, 0, 20) != 0
        || asignar(fd, 0x03, 5, 5) != 0
        || asignar(fd, 0x03, 500, 10) != 0
        || tamano(fd) != 20 || cerrar(fd) != 0)
        return 444; /* F_SEAL_GROW malo */
    fd = nuevo("selloencoger");
    if (fd < 0 || sellar(fd, 0x2) != 0
        || asignar(fd, 0x03, 5, 5) != 0
        || asignar(fd, 0, 15, 10) != 0 || tamano(fd) != 25
        || asignar(fd, 0x01, 30, 10) != 0
        || cerrar(fd) != 0)
        return 444; /* F_SEAL_SHRINK malo */
    fd = nuevo("sellosello");
    if (fd < 0 || sellar(fd, 0x1) != 0
        || asignar(fd, 0x03, 5, 5) != 0
        || asignar(fd, 0, 15, 10) != 0 || tamano(fd) != 25
        || cerrar(fd) != 0)
        return 444; /* F_SEAL_SEAL malo */

    /* No regulares segun el caso, como el Linux real:
     * stdin y lectura de tuberia -9, escritura de
     * tuberia -29, consola de salida, epoll, eventfd
     * y timerfd -19, con el rango y el modo mandando
     * antes que el tipo. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 6
        || linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 7)
        return 445; /* descriptores de prueba malos */
    if (asignar(0, 0, 0, 5) != -9
        || asignar(1, 0, 0, 5) != -19
        || asignar(2, 0, 0, 5) != -19
        || asignar(3, 0, 0, 5) != -9
        || asignar(4, 0, 0, 5) != -29
        || asignar(5, 0, 0, 5) != -19
        || asignar(6, 0, 0, 5) != -19
        || asignar(7, 0, 0, 5) != -19
        || asignar(3, 0x100, 0, 5) != -95
        || asignar(3, 0, -1, 5) != -22
        || asignar(4, 0x10, 0, 5) != -29
        || asignar(4, 0, maximo - 5, 10) != -29
        || asignar(6, 0x100, 0, 5) != -95
        || asignar(6, 0, maximo - 5, 10) != -19
        || cerrar(7) != 0 || cerrar(6) != 0
        || cerrar(5) != 0 || cerrar(4) != 0
        || cerrar(3) != 0)
        return 445; /* no regular malo */

    /* Posicion y dup: asignar por el duplicado se ve
     * en el original compartiendo tamano y posicion,
     * y la posicion mas alla del fin no se mueve. */
    fd = nuevo("posicion");
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (fd < 0 || otro != 4
        || linux_syscall6(8, fd, 30, 0, 0, 0, 0) != 30
        || asignar(otro, 0, 15, 10) != 0
        || tamano(fd) != 25 || posicion(fd) != 30
        || posicion(otro) != 30
        || asignar(otro, 0x03, 0, 5) != 0
        || leer(fd, 5, 0) != 5 || !ceros(a, 5)
        || posicion(fd) != 30 || cerrar(otro) != 0
        || cerrar(fd) != 0)
        return 446; /* posicion/dup malo */

    /* Tiempos como el Linux real: el exito actualiza
     * modificacion y cambio sin tocar el acceso,
     * tambien punchar mas alla del fin, y los errores
     * no mueven ningun tiempo (resolucion RTC de 1 s:
     * se duerme 1,1 s entre medias para verlo). */
    fd = linux_syscall6(319, (long)"tiempos", 0, 0, 0, 0, 0);
    if (fd != 3
        || linux_syscall6(1, fd, (long)"hola", 4, 0, 0, 0) != 4)
        return 447; /* memfd de tiempos malo */
    acceso0 = campo(fd, 72);
    modificacion0 = campo(fd, 88);
    cambio0 = campo(fd, 104);
    plazo[0] = 1;
    plazo[1] = 100000000;
    if (acceso0 <= 0 || modificacion0 <= 0 || cambio0 <= 0
        || linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || asignar(fd, 0x10, 0, 4) != -95
        || asignar(fd, 0, 0, 4097) != -27
        || campo(fd, 88) != modificacion0
        || campo(fd, 104) != cambio0
        || asignar(fd, 0x01, 0, 4) != 0
        || campo(fd, 72) != acceso0
        || campo(fd, 88) <= modificacion0
        || campo(fd, 104) <= cambio0)
        return 447; /* tiempos de fallocate malos */
    modificacion0 = campo(fd, 88);
    if (linux_syscall6(35, (long)plazo, 0, 0, 0, 0, 0) != 0
        || asignar(fd, 0x03, 500, 10) != 0
        || tamano(fd) != 4 || campo(fd, 88) <= modificacion0
        || campo(fd, 72) != acceso0)
        return 447; /* tiempos al punchar malos */
    if (cerrar(fd) != 0)
        return 447; /* cierre memfd malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 447; /* write final a stdout malo */

    return 118;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 447 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $447, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
