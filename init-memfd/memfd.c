/* memfd estilo Linux (M-591): vigesima segunda pieza de
 * la capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572, las senales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberias de M-576, el
 * epoll de M-578, el eventfd de M-581, el poll/ppoll
 * de M-583, el select/pselect6 de M-586, el timerfd
 * de M-588 y el iovec de M-590. Son memfd_create
 * (319) con lseek (8) y ftruncate (77): el primer
 * archivo buscable en memoria sobre la tabla de 16
 * fds, con posicion compartida por los duplicados y
 * sellos F_ADD_SEALS/F_GET_SEALS de verdad. Capacidad
 * fija declarada de 4096 bytes y 4 instancias por
 * proceso (Linux crece sin ese tope): escribir mas
 * alla da -28 ENOSPC declarado y ftruncate mayor da
 * -27 EFBIG declarado, sin fingir crecimiento.
 * MFD_CLOEXEC y MFD_ALLOW_SEALING aceptados;
 * MFD_HUGETLB y otro bit -22 declarado, nombre malo
 * -14 sin crear nada. read/write y readv/writev desde
 * la posicion compartida, hueco en cero al escribir
 * mas alla del fin, EOF 0, puntero malo -14 sin mover
 * posicion. lseek SET/CUR/END con negativa o whence
 * malo -22 sin moverla y -29 ESPIPE sobre consola y
 * tuberia; ftruncate acorta y alarga en cero sin
 * mover la posicion y sobre lo que no es memfd -22.
 * Sellos: sin ALLOW_SEALING, F_GET_SEALS dice
 * F_SEAL_SEAL y F_ADD_SEALS -1 EPERM como Linux; con
 * el, WRITE/FUTURE_WRITE frenan la escritura y
 * SHRINK/GROW el ftruncate en su direccion, todo con
 * -1 y sin efectos. Readiness de archivo regular:
 * EPOLLIN y EPOLLOUT siempre en epoll/poll/select.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso, write(1) vivo y
 * sale 112 por exit_group solo si todo verifico, con
 * un codigo de fallo distinto por comprobacion
 * (378-387, la serie siguiente a la de iovec
 * 368-377). Limite honesto: capacidad e instancias
 * fijas declaradas, sin MFD_HUGETLB, sin mmap del
 * memfd todavia, sin archivos de disco ni sockets
 * todavia y el runtime Go todavia no corre: le falta
 * clone/hilos de verdad y una arena mayor; sin WiFi
 * real todavia. */
static const char mensaje[] =
    "cargador: memfd Linux memfd_create/lseek/ftruncate "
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

struct pollfd_ {
    int fd;
    short eventos;
    short reventos;
};

struct evento_epoll {
    unsigned int eventos;
    unsigned long long data;
} __attribute__((packed));

static char bufer[64];
static char patron[4200];
static struct iovec_ vec[4];
static int extremos[2];
static int listos;
static unsigned long long conjunto[16];
static unsigned long long conjunto2[16];

static long leer(long fd, void *d, long n)
{
    return linux_syscall6(0, fd, (long)d, n, 0, 0, 0);
}

static long escribir(long fd, const void *t, long n)
{
    return linux_syscall6(1, fd, (long)t, n, 0, 0, 0);
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long crear_memfd(const char *nombre, long banderas)
{
    return linux_syscall6(319, (long)nombre, banderas, 0, 0, 0, 0);
}

static long buscar(long fd, long desplazamiento, long desde)
{
    return linux_syscall6(8, fd, desplazamiento, desde, 0, 0, 0);
}

static long truncar(long fd, long longitud)
{
    return linux_syscall6(77, fd, longitud, 0, 0, 0, 0);
}

static long fcntl_(long fd, long comando, long arg)
{
    return linux_syscall6(72, fd, comando, arg, 0, 0, 0);
}

static int igual(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

__attribute__((used)) long verificar(void)
{
    struct evento_epoll evento;
    struct pollfd_ p;
    long i, fd, otro;

    /* Creacion: banderas malas y nombre malo sin crear
     * nada; el bueno nace vacio, O_RDWR, con FD_CLOEXEC
     * pedido y sin sellos. */
    if (crear_memfd("x", 4) != -22 || crear_memfd("x", 8) != -22
        || crear_memfd((const char *)1, 0) != -14
        || crear_memfd((const char *)0, 0) != -14)
        return 378; /* errores de creacion sin su errno */
    fd = crear_memfd("prueba", 1 | 2);
    if (fd != 3 || fcntl_(fd, 1, 0) != 1 || fcntl_(fd, 3, 0) != 2
        || fcntl_(fd, 1034, 0) != 0 || leer(fd, bufer, 4) != 0
        || buscar(fd, 0, 1) != 0)
        return 378; /* memfd recien nacido malo */

    /* Escritura, lectura y posicion compartida con
     * lseek SET/CUR/END; errores sin mover la posicion;
     * ESPIPE sobre consola y tuberia. */
    if (escribir(fd, "hola mundo", 10) != 10
        || buscar(fd, 0, 1) != 10 || leer(fd, bufer, 4) != 0
        || buscar(fd, 0, 0) != 0 || leer(fd, bufer, 4) != 4
        || !igual(bufer, "hola", 4) || leer(fd, bufer, 9) != 6
        || !igual(bufer, " mundo", 6)
        || buscar(fd, -5, 2) != 5 || leer(fd, bufer, 5) != 5
        || !igual(bufer, "mundo", 5))
        return 379; /* write/read/lseek basicos malos */
    if (buscar(fd, -1, 0) != -22 || buscar(fd, 0, 1) != 10
        || buscar(fd, 0, 3) != -22 || buscar(15, 0, 0) != -9
        || buscar(1, 0, 0) != -29 || buscar(0, 0, 0) != -29)
        return 379; /* lseek malo sin su errno */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 4 || extremos[1] != 5
        || buscar(4, 0, 0) != -29 || buscar(5, 0, 0) != -29
        || truncar(4, 0) != -22 || truncar(5, 0) != -22
        || cerrar(4) != 0 || cerrar(5) != 0)
        return 379; /* tuberia buscable o truncable fingida */

    /* Hueco en cero al escribir mas alla del fin y
     * ftruncate que acorta y alarga en cero sin mover
     * la posicion; errores exactos. */
    if (buscar(fd, 13, 0) != 13 || escribir(fd, "!", 1) != 1
        || buscar(fd, 10, 0) != 10 || leer(fd, bufer, 4) != 4
        || bufer[0] != 0 || bufer[1] != 0 || bufer[2] != 0
        || bufer[3] != '!')
        return 380; /* hueco tras el fin no nacio en cero */
    if (truncar(fd, 5) != 0 || buscar(fd, 0, 1) != 14
        || buscar(fd, 0, 0) != 0 || leer(fd, bufer, 10) != 5
        || !igual(bufer, "hola ", 5) || truncar(fd, 8) != 0
        || buscar(fd, 5, 0) != 5 || leer(fd, bufer, 3) != 3
        || bufer[0] != 0 || bufer[1] != 0 || bufer[2] != 0)
        return 380; /* ftruncate acortar/alargar malo */
    if (truncar(fd, -1) != -22 || truncar(fd, 4097) != -27
        || truncar(15, 0) != -9 || truncar(1, 0) != -22
        || buscar(fd, 0, 2) != 8)
        return 380; /* ftruncate malo sin su errno o con efecto */

    /* Dup comparte posicion y contenido; FIONREAD dice
     * lo que queda; ioctl y fcntl honestos. */
    otro = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (otro != 4 || buscar(fd, 0, 0) != 0
        || escribir(otro, "HOLA", 4) != 4
        || buscar(fd, 0, 1) != 4 || leer(fd, bufer, 4) != 4
        || bufer[0] != ' ' || bufer[1] != 0 || bufer[3] != 0)
        return 381; /* dup no compartio posicion/contenido */
    if (buscar(fd, 0, 0) != 0)
        return 381; /* vuelta al inicio mala */
    listos = -1;
    if (linux_syscall6(16, fd, 0x541b, (long)&listos, 0, 0, 0) != 0
        || listos != 8
        || linux_syscall6(16, fd, 0x541b, 1, 0, 0, 0) != -14
        || linux_syscall6(16, fd, 0x5401, (long)bufer, 0, 0, 0)
               != -25
        || fcntl_(fd, 1032, 0) != -22)
        return 381; /* FIONREAD/ioctl/fcntl deshonestos */

    /* readv/writev desde la posicion compartida y
     * segmento malo sin moverla. */
    vec[0].base = (void *)"abc";
    vec[0].longitud = 3;
    vec[1].base = (void *)"defg";
    vec[1].longitud = 4;
    if (buscar(fd, 0, 0) != 0
        || linux_syscall6(20, fd, (long)vec, 2, 0, 0, 0) != 7
        || buscar(fd, 0, 1) != 7 || buscar(fd, 0, 0) != 0)
        return 382; /* writev a memfd malo */
    vec[0].base = bufer;
    vec[0].longitud = 2;
    vec[1].base = bufer + 10;
    vec[1].longitud = 9;
    if (linux_syscall6(19, fd, (long)vec, 2, 0, 0, 0) != 8
        || !igual(bufer, "ab", 2)
        || !igual(bufer + 10, "cdefg", 5) || bufer[15] != 0
        || buscar(fd, 0, 1) != 8)
        return 382; /* readv de memfd malo */
    vec[0].base = (void *)1;
    vec[0].longitud = 4;
    if (buscar(fd, 0, 0) != 0
        || linux_syscall6(19, fd, (long)vec, 1, 0, 0, 0) != -14
        || buscar(fd, 0, 1) != 0
        || linux_syscall6(20, fd, (long)vec, 1, 0, 0, 0) != -14
        || buscar(fd, 0, 1) != 0)
        return 382; /* segmento malo movio la posicion */

    /* Readiness de archivo regular en epoll, poll y
     * select: listo para leer y escribir siempre. */
    otro = linux_syscall6(291, 0x80000, 0, 0, 0, 0, 0);
    if (otro != 5)
        return 383; /* epoll_create1 no dio el fd 5 */
    evento.eventos = 0x1 | 0x4;
    evento.data = 0x1122334455667788ULL;
    if (linux_syscall6(233, otro, 1, fd, (long)&evento, 0, 0) != 0)
        return 383; /* epoll_ctl ADD de memfd malo */
    evento.eventos = 0;
    evento.data = 0;
    if (linux_syscall6(232, otro, (long)&evento, 1, 0, 0, 0) != 1
        || evento.eventos != (0x1 | 0x4)
        || evento.data != 0x1122334455667788ULL)
        return 383; /* epoll no vio el memfd listo */
    p.fd = (int)fd;
    p.eventos = 0x1 | 0x4;
    p.reventos = 0;
    if (linux_syscall6(7, (long)&p, 1, 0, 0, 0, 0) != 1
        || p.reventos != (0x1 | 0x4))
        return 383; /* poll no vio el memfd listo */
    for (i = 0; i < 16; i++)
        conjunto[i] = conjunto2[i] = 0;
    conjunto[0] = 1ULL << fd;
    conjunto2[0] = 1ULL << fd;
    if (linux_syscall6(23, fd + 1, (long)conjunto,
                       (long)conjunto2, 0, 0, 0) != 2
        || conjunto[0] != (1ULL << fd)
        || conjunto2[0] != (1ULL << fd))
        return 383; /* select no vio el memfd listo */
    if (cerrar(otro) != 0)
        return 383; /* cierre epoll malo */

    /* Sellos: WRITE frena la escritura, SEAL frena
     * anadir mas; sin ALLOW_SEALING todo -1 con
     * F_SEAL_SEAL; SHRINK/GROW frenan su direccion. */
    if (fcntl_(fd, 1033, 0x20) != -22
        || fcntl_(fd, 1033, 0x8) != 0
        || fcntl_(fd, 1034, 0) != 0x8
        || escribir(fd, "x", 1) != -1
        || linux_syscall6(20, fd, (long)vec, 1, 0, 0, 0) != -1
        || buscar(fd, 0, 0) != 0 || leer(fd, bufer, 2) != 2
        || fcntl_(fd, 1033, 0x1) != 0
        || fcntl_(fd, 1033, 0x2) != -1
        || fcntl_(fd, 1034, 0) != (0x8 | 0x1))
        return 384; /* sellos WRITE/SEAL malos */
    otro = crear_memfd("sin-sellos", 0);
    if (otro != 5 || fcntl_(otro, 1034, 0) != 0x1
        || fcntl_(otro, 1033, 0x8) != -1
        || escribir(otro, "ok", 2) != 2 || cerrar(otro) != 0)
        return 384; /* sin ALLOW_SEALING no dio F_SEAL_SEAL */
    otro = crear_memfd("sellos", 2);
    if (otro != 5 || escribir(otro, "abcd", 4) != 4
        || fcntl_(otro, 1033, 0x2 | 0x4) != 0
        || truncar(otro, 2) != -1 || truncar(otro, 8) != -1
        || truncar(otro, 4) != 0 || cerrar(otro) != 0)
        return 384; /* sellos SHRINK/GROW malos */
    if (fcntl_(1, 1034, 0) != -22 || fcntl_(1, 1033, 0x8) != -22)
        return 384; /* sellos sobre consola fingidos */

    /* Capacidad declarada de 4096: llenado entero,
     * parcial al borde y ENOSPC sin fingir crecimiento. */
    otro = crear_memfd("capacidad", 0);
    if (otro != 5)
        return 385; /* memfd de capacidad no dio el fd 5 */
    for (i = 0; i < 4200; i++)
        patron[i] = (char)(i % 251);
    if (escribir(otro, patron, 4096) != 4096
        || escribir(otro, "x", 1) != -28
        || buscar(otro, 4090, 0) != 4090
        || escribir(otro, patron, 10) != 6
        || buscar(otro, 0, 0) != 0
        || leer(otro, patron + 4096, 4) != 4
        || patron[4096] != 0 || patron[4099] != 3
        || buscar(otro, 4090, 0) != 4090
        || leer(otro, bufer, 6) != 6 || bufer[0] != 0
        || bufer[5] != 5 || truncar(otro, 4096) != 0
        || cerrar(otro) != 0)
        return 385; /* capacidad declarada mala */

    /* Instancias declaradas y tabla llena: 4 vivas y
     * la quinta -24; reutilizada nace vacia; con la
     * tabla llena crear da -24 sin crear nada. */
    if (crear_memfd("a", 0) != 5 || crear_memfd("b", 0) != 6
        || crear_memfd("c", 0) != 7 || crear_memfd("d", 0) != -24
        || cerrar(7) != 0 || crear_memfd("d", 0) != 7
        || leer(7, bufer, 4) != 0 || fcntl_(7, 1034, 0) != 0x1)
        return 386; /* instancias declaradas malas */
    for (i = 8; i < 16; i++)
        if (linux_syscall6(32, fd, 0, 0, 0, 0, 0) != i)
            return 386; /* llenado de tabla malo */
    if (crear_memfd("llena", 0) != -24)
        return 386; /* tabla llena no dio EMFILE */
    for (i = 15; i >= 3; i--)
        if (cerrar(i) != 0)
            return 386; /* limpieza mala */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 387; /* write final a stdout malo */

    return 112;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 388 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $388, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
