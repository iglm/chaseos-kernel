/* epoll estilo Linux (M-578): decimosexta pieza de la
 * capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572, las senales de M-573, madvise de M-574, los
 * descriptores de M-575 y las tuberias de M-576. Son
 * epoll_create1 (291), epoll_ctl (233), epoll_wait
 * (232) y epoll_pwait (281), lo que usa el netpoller
 * de Go: 4 instancias por proceso como descripciones
 * nuevas en la tabla de 16 fds, duplicables y
 * cerrables como cualquier fd, cada una con 8
 * vigilancias declaradas que guardan la descripcion
 * vigilada, los eventos pedidos y la data de 64 bits
 * exacta. Semantica de Linux declarada, sin fingir:
 * epoll_create1 solo EPOLL_CLOEXEC (otra bandera -22
 * sin crear), tabla llena o sin instancia libre -24
 * EMFILE sin crear; epoll_ctl ADD/MOD/DEL reales con
 * ADD duplicado -17, MOD/DEL inexistente -2, op mala
 * -22, epfd no epoll o fd malo -9, vigilar un fd
 * epoll -40 ELOOP declarado sin anidado todavia,
 * puntero malo -14 sin efectos, DEL con nulo aceptado
 * como el Linux moderno, vigilancias llenas -28
 * ENOSPC declarado y bit de evento desconocido -22;
 * EPOLLET/EPOLLONESHOT se aceptan y se guardan pero
 * la entrega es siempre por nivel declarado, sin
 * fingir edge-triggered ni oneshot. epoll_wait
 * devuelve listos reales de tuberia y consola con
 * EPOLLHUP/EPOLLERR siempre reportados como Linux,
 * EPOLLRDHUP si se pidio y data exacta en el
 * epoll_event empaquetado de x86_64 de 12 bytes;
 * maxevents <= 0 -22, puntero malo con listos -14 sin
 * parcial, y sin listos devuelve 0 con cualquier
 * timeout porque no hay bloqueo real todavia,
 * declarado igual que las tuberias de M-576.
 * epoll_pwait valida la mascara e la ignora declarado
 * porque las senales no se entregan todavia. Cerrar
 * el ultimo descriptor de lo vigilado quita la
 * vigilancia; un dup la mantiene. read/write sobre
 * el fd epoll -9, ioctl -25 sin fingir bytes y
 * F_GETFL O_RDWR como Linux. Este programa, desde
 * anillo 3 y con la instruccion syscall real, verifica
 * todo eso, write(1) vivo y sale 106 por exit_group
 * solo si todo verifico, con un codigo de fallo
 * distinto por comprobacion (308-319). Limite honesto:
 * sin bloqueo real, sin edge-triggered ni oneshot de
 * verdad, sin epoll anidado, capacidad fija declarada
 * de 4 instancias y 8 vigilancias, sin archivos ni
 * sockets que vigilar todavia y el runtime Go todavia
 * no corre: le falta clone/hilos de verdad y una
 * arena mayor. */
static const char mensaje[] =
    "cargador: epoll Linux epoll_create1/epoll_ctl/"
    "epoll_wait verificado en anillo 3\n";

static char bufer[64];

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

#define O_RDWR 2L
#define O_NONBLOCK 0x800L
#define EPOLL_CLOEXEC 0x80000L
#define FD_CLOEXEC 1L
#define F_GETFD 1L
#define F_GETFL 3L
#define F_SETFL 4L
#define F_GETPIPE_SZ 1032L
#define TCGETS 0x5401L
#define FIONREAD 0x541bL

#define EPOLLIN 0x1u
#define EPOLLOUT 0x4u
#define EPOLLERR 0x8u
#define EPOLLHUP 0x10u
#define EPOLLRDHUP 0x2000u
#define EPOLLONESHOT 0x40000000u
#define EPOLLET 0x80000000u

#define EPOLL_CTL_ADD 1L
#define EPOLL_CTL_DEL 2L
#define EPOLL_CTL_MOD 3L

/* epoll_event de x86_64: empaquetado, 12 bytes. */
struct evento {
    unsigned eventos;
    unsigned long long data;
} __attribute__((packed));

static struct evento eventos[8];

static long leer(long fd, char *destino, long n)
{
    return linux_syscall6(0, fd, (long)destino, n, 0, 0, 0);
}

static long escribir(long fd, const char *texto, long n)
{
    return linux_syscall6(1, fd, (long)texto, n, 0, 0, 0);
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long dup_(long fd)
{
    return linux_syscall6(32, fd, 0, 0, 0, 0, 0);
}

static long fcntl_(long fd, long comando, long arg)
{
    return linux_syscall6(72, fd, comando, arg, 0, 0, 0);
}

static long ioctl_(long fd, long peticion, long arg)
{
    return linux_syscall6(16, fd, peticion, arg, 0, 0, 0);
}

static long tuberia(int *fds)
{
    return linux_syscall6(22, (long)fds, 0, 0, 0, 0, 0);
}

static long crear(long banderas)
{
    return linux_syscall6(291, banderas, 0, 0, 0, 0, 0);
}

static long ctl(long epfd, long op, long fd, struct evento *ev)
{
    return linux_syscall6(233, epfd, op, fd, (long)ev, 0, 0);
}

static long esperar(long epfd, struct evento *evs, long maximo,
                    long timeout)
{
    return linux_syscall6(232, epfd, (long)evs, maximo, timeout,
                          0, 0);
}

static long esperar_p(long epfd, struct evento *evs, long maximo,
                      long timeout, unsigned long *mascara,
                      long tamano)
{
    return linux_syscall6(281, epfd, (long)evs, maximo, timeout,
                          (long)mascara, tamano);
}

/* Busca un evento por su data exacta entre los n
 * devueltos; devuelve sus eventos o 0 si no esta. */
static unsigned buscar(long n, unsigned long long data)
{
    long i;
    for (i = 0; i < n; i++)
        if (eventos[i].data == data)
            return eventos[i].eventos;
    return 0;
}

__attribute__((used)) long verificar(void)
{
    int fds[2];
    struct evento ev;
    unsigned long mascara;
    long i;
    long n;

    if (sizeof(struct evento) != 12)
        return 308; /* epoll_event no es el de x86_64 */

    /* Creacion: bandera mala -22 sin crear nada; luego
     * el menor libre 3, sin FD_CLOEXEC y O_RDWR. */
    if (crear(0x1) != -22 || crear(EPOLL_CLOEXEC | 0x2) != -22)
        return 308; /* bandera mala no dio -EINVAL */
    if (crear(0) != 3)
        return 308; /* epoll_create1 no dio el fd 3 */
    if (fcntl_(3, F_GETFD, 0) != 0
        || fcntl_(3, F_GETFL, 0) != O_RDWR)
        return 308; /* fd epoll no nacio como Linux */
    if (dup_(3) != 4 || fcntl_(4, F_GETFD, 0) != 0
        || cerrar(4) != 0)
        return 308; /* dup de epoll malo */
    if (crear(EPOLL_CLOEXEC) != 4
        || fcntl_(4, F_GETFD, 0) != FD_CLOEXEC
        || cerrar(4) != 0)
        return 308; /* EPOLL_CLOEXEC no puesto o no libera */

    /* ctl: tuberia 4/5, ADD real y errores exactos. */
    if (tuberia(fds) != 0 || fds[0] != 4 || fds[1] != 5)
        return 309; /* tuberia no dio 4 y 5 */
    ev.eventos = EPOLLIN;
    ev.data = 0x1122334455667788ULL;
    if (ctl(3, EPOLL_CTL_ADD, 4, &ev) != 0)
        return 309; /* ADD del extremo de lectura malo */
    if (ctl(3, EPOLL_CTL_ADD, 4, &ev) != -17)
        return 309; /* ADD duplicado no dio -EEXIST */
    if (ctl(3, EPOLL_CTL_MOD, 5, &ev) != -2
        || ctl(3, EPOLL_CTL_DEL, 5, 0) != -2)
        return 309; /* MOD/DEL inexistente no dio -ENOENT */
    if (ctl(3, 99, 4, &ev) != -22)
        return 309; /* op mala no dio -EINVAL */
    if (ctl(1, EPOLL_CTL_ADD, 4, &ev) != -9
        || ctl(3, EPOLL_CTL_ADD, 9, &ev) != -9
        || ctl(9, EPOLL_CTL_ADD, 4, &ev) != -9)
        return 309; /* epfd/fd malo no dio -EBADF */
    if (ctl(3, EPOLL_CTL_ADD, 3, &ev) != -40)
        return 309; /* vigilar el propio epfd no dio -ELOOP */
    if (crear(0) != 6 || ctl(3, EPOLL_CTL_ADD, 6, &ev) != -40
        || cerrar(6) != 0)
        return 309; /* vigilar otro epoll no dio -ELOOP */
    if (ctl(3, EPOLL_CTL_MOD, 4, (struct evento *)0) != -14
        || ctl(3, EPOLL_CTL_ADD, 5, (struct evento *)0) != -14)
        return 309; /* puntero malo no dio -EFAULT */
    ev.eventos = 0x1000u; /* bit desconocido declarado */
    ev.data = 0xdeadULL;
    if (ctl(3, EPOLL_CTL_ADD, 5, &ev) != -22)
        return 309; /* bit desconocido no dio -EINVAL */
    ev.eventos = EPOLLOUT | EPOLLET | EPOLLONESHOT;
    ev.data = 0xaabbccddeeff0011ULL;
    if (ctl(3, EPOLL_CTL_ADD, 5, &ev) != 0)
        return 309; /* ADD del extremo de escritura malo */

    /* wait: vacia solo escritura lista; con datos los
     * dos, data exacta y maxevents acotando. */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xaabbccddeeff0011ULL) != EPOLLOUT
        || buscar(n, 0x1122334455667788ULL) != 0)
        return 310; /* vacia no dio solo EPOLLOUT exacto */
    if (escribir(5, "hola", 4) != 4)
        return 310; /* write a la tuberia vigilada malo */
    n = esperar(3, eventos, 8, -1);
    if (n != 2 || buscar(n, 0x1122334455667788ULL) != EPOLLIN
        || buscar(n, 0xaabbccddeeff0011ULL) != EPOLLOUT)
        return 310; /* con datos no dio IN y OUT exactos */
    n = esperar(3, eventos, 1, 0);
    if (n != 1)
        return 310; /* maxevents 1 no acoto a un evento */

    /* MOD cambia lo pedido y la data: lectura pidiendo
     * solo OUT no sale; vuelta a IN|RDHUP con data
     * nueva, y al drenar, sin listos devuelve 0 con
     * timeout 0, mayor y -1, sin bloqueo declarado. */
    ev.eventos = EPOLLOUT;
    ev.data = 0x5555ULL;
    if (ctl(3, EPOLL_CTL_MOD, 4, &ev) != 0)
        return 310; /* MOD de la lectura malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0x5555ULL) != 0)
        return 310; /* MOD no cambio lo pedido */
    ev.eventos = EPOLLIN | EPOLLRDHUP;
    ev.data = 0x6666777788889999ULL;
    if (ctl(3, EPOLL_CTL_MOD, 4, &ev) != 0
        || leer(4, bufer, 4) != 4)
        return 310; /* MOD de vuelta o drenado malo */
    ev.eventos = EPOLLIN;
    ev.data = 0xaabbccddeeff0011ULL;
    if (ctl(3, EPOLL_CTL_MOD, 5, &ev) != 0)
        return 310; /* MOD de la escritura malo */
    if (esperar(3, eventos, 8, 0) != 0
        || esperar(3, eventos, 8, 5000) != 0
        || esperar(3, eventos, 8, -1) != 0)
        return 310; /* sin listos no devolvio 0 declarado */
    ev.eventos = EPOLLOUT;
    if (ctl(3, EPOLL_CTL_MOD, 5, &ev) != 0)
        return 310; /* MOD de escritura de vuelta malo */

    /* HUP siempre reportado con RDHUP pedido, por nivel
     * otra vez; ERR sin lectores en otra tuberia. */
    if (cerrar(5) != 0)
        return 311; /* cierre del escritor malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1
        || buscar(n, 0x6666777788889999ULL)
               != (EPOLLHUP | EPOLLRDHUP))
        return 311; /* sin escritores no dio HUP|RDHUP */
    n = esperar(3, eventos, 8, 0);
    if (n != 1
        || buscar(n, 0x6666777788889999ULL)
               != (EPOLLHUP | EPOLLRDHUP))
        return 311; /* no es por nivel declarado */
    if (tuberia(fds) != 0 || fds[0] != 5 || fds[1] != 6)
        return 311; /* segunda tuberia no dio 5 y 6 */
    ev.eventos = EPOLLOUT;
    ev.data = 0x7777ULL;
    if (ctl(3, EPOLL_CTL_ADD, 6, &ev) != 0 || cerrar(5) != 0)
        return 311; /* ADD escritura o cierre lector malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 2 || buscar(n, 0x7777ULL) != EPOLLERR
        || buscar(n, 0x6666777788889999ULL)
               != (EPOLLHUP | EPOLLRDHUP))
        return 311; /* sin lectores no dio EPOLLERR exacto */
    if (ctl(3, EPOLL_CTL_DEL, 4, 0) != 0
        || ctl(3, EPOLL_CTL_DEL, 6, 0) != 0
        || cerrar(4) != 0 || cerrar(6) != 0
        || esperar(3, eventos, 8, 0) != 0)
        return 311; /* DEL con nulo o limpieza mala */

    /* Consola: salida escribible EPOLLOUT, entrada sin
     * datos nunca lista. */
    ev.eventos = EPOLLIN;
    ev.data = 0x1000ULL;
    if (ctl(3, EPOLL_CTL_ADD, 0, &ev) != 0)
        return 312; /* ADD stdin malo */
    ev.eventos = EPOLLOUT;
    ev.data = 0x1001ULL;
    if (ctl(3, EPOLL_CTL_ADD, 1, &ev) != 0)
        return 312; /* ADD stdout malo */
    ev.data = 0x1002ULL;
    if (ctl(3, EPOLL_CTL_ADD, 2, &ev) != 0)
        return 312; /* ADD stderr malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 2 || buscar(n, 0x1000ULL) != 0
        || buscar(n, 0x1001ULL) != EPOLLOUT
        || buscar(n, 0x1002ULL) != EPOLLOUT)
        return 312; /* consola no dio OUT sin stdin */
    if (ctl(3, EPOLL_CTL_DEL, 0, 0) != 0
        || ctl(3, EPOLL_CTL_DEL, 1, 0) != 0
        || ctl(3, EPOLL_CTL_DEL, 2, 0) != 0)
        return 312; /* DEL de consola malo */

    /* Sobre el fd epoll: read/write -9, ioctl -25 sin
     * fingir bytes, fcntl honesto, y sigue funcionando. */
    if (leer(3, bufer, 4) != -9 || escribir(3, "x", 1) != -9)
        return 313; /* read/write epoll no dio -EBADF */
    if (ioctl_(3, FIONREAD, (long)bufer) != -25
        || ioctl_(3, TCGETS, (long)bufer) != -25
        || fcntl_(3, F_GETPIPE_SZ, 0) != -22)
        return 313; /* ioctl/fcntl epoll no honesto */
    if (fcntl_(3, F_SETFL, O_NONBLOCK) != 0
        || fcntl_(3, F_GETFL, 0) != (O_RDWR | O_NONBLOCK)
        || fcntl_(3, F_SETFL, 0) != 0
        || fcntl_(3, F_GETFL, 0) != O_RDWR)
        return 313; /* O_NONBLOCK del epoll no guardado */
    if (tuberia(fds) != 0 || fds[0] != 4 || fds[1] != 5)
        return 313; /* tuberia tras errores no dio 4 y 5 */
    ev.eventos = EPOLLIN;
    ev.data = 0x8888ULL;
    if (ctl(3, EPOLL_CTL_ADD, 4, &ev) != 0
        || escribir(5, "x", 1) != 1)
        return 313; /* la instancia no siguio viva */

    /* wait/pwait: errores exactos y mascara validada. */
    if (esperar(3, eventos, 0, 0) != -22
        || esperar(3, eventos, -1, 0) != -22
        || esperar(1, eventos, 8, 0) != -9
        || esperar(9, eventos, 8, 0) != -9
        || esperar(3, (struct evento *)0, 8, 0) != -14)
        return 314; /* errores de wait no exactos */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0x8888ULL) != EPOLLIN)
        return 314; /* tras puntero malo no siguio listo */
    mascara = 0;
    n = esperar_p(3, eventos, 8, 0, &mascara, 8);
    if (n != 1 || buscar(n, 0x8888ULL) != EPOLLIN)
        return 314; /* epoll_pwait con mascara malo */
    if (esperar_p(3, eventos, 8, 0, 0, 0) != 1
        || esperar_p(3, eventos, 8, 0, &mascara, 7) != -22
        || esperar_p(3, eventos, 8, 0,
                     (unsigned long *)1, 8) != -14)
        return 314; /* mascara de pwait no validada */

    /* Cerrar lo vigilado: un dup mantiene la vigilancia,
     * el ultimo descriptor la quita. */
    if (dup_(4) != 6 || cerrar(4) != 0)
        return 315; /* dup/cierre de lo vigilado malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0x8888ULL) != EPOLLIN)
        return 315; /* el dup no mantuvo la vigilancia */
    if (leer(6, bufer, 1) != 1)
        return 315; /* drenado por el dup malo */
    ev.eventos = EPOLLOUT;
    ev.data = 0x9999ULL;
    if (ctl(3, EPOLL_CTL_ADD, 5, &ev) != 0 || cerrar(6) != 0)
        return 315; /* ADD escritura o ultimo cierre malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0x9999ULL) != EPOLLERR
        || buscar(n, 0x8888ULL) != 0)
        return 315; /* ultimo cierre no quito la vigilancia */
    if (cerrar(5) != 0 || esperar(3, eventos, 8, 0) != 0
        || ctl(3, EPOLL_CTL_DEL, 5, 0) != -9)
        return 315; /* cierre del escritor no limpio todo */

    /* Instancias: 4 declaradas, la quinta -24; dup
     * comparte la instancia y cerrar el ultimo la
     * libera naciendo vacia la nueva. */
    if (crear(0) != 4 || crear(0) != 5 || crear(0) != 6
        || crear(0) != -24)
        return 316; /* capacidad de instancias no declarada */
    if (dup_(3) != 7 || tuberia(fds) != 0 || fds[0] != 8
        || fds[1] != 9)
        return 316; /* dup de instancia o tuberia malo */
    ev.eventos = EPOLLIN;
    ev.data = 0xaaaaULL;
    if (ctl(7, EPOLL_CTL_ADD, 8, &ev) != 0
        || escribir(9, "y", 1) != 1)
        return 316; /* ADD por el dup malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xaaaaULL) != EPOLLIN)
        return 316; /* el dup no comparte la instancia */
    if (cerrar(3) != 0)
        return 316; /* cierre del original malo */
    n = esperar(7, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xaaaaULL) != EPOLLIN)
        return 316; /* cerrar el original mato la instancia */
    if (cerrar(7) != 0 || crear(0) != 3
        || esperar(3, eventos, 8, 0) != 0)
        return 316; /* la instancia liberada no nacio vacia */
    if (cerrar(8) != 0 || cerrar(9) != 0 || cerrar(4) != 0
        || cerrar(5) != 0 || cerrar(6) != 0)
        return 316; /* limpieza de instancias mala */

    /* Vigilancias: 8 declaradas, la novena -28 ENOSPC;
     * DEL libera sitio para otra. */
    if (tuberia(fds) != 0 || fds[0] != 4 || fds[1] != 5
        || tuberia(fds) != 0 || fds[0] != 6 || fds[1] != 7
        || tuberia(fds) != 0 || fds[0] != 8 || fds[1] != 9)
        return 317; /* tuberias para capacidad malas */
    ev.eventos = EPOLLIN | EPOLLOUT;
    for (i = 0; i < 8; i++) {
        long fd = i < 3 ? i : i + 1; /* 0,1,2,4,5,6,7,8 */
        ev.data = 0xb000ULL + (unsigned long long)i;
        if (ctl(3, EPOLL_CTL_ADD, fd, &ev) != 0)
            return 317; /* llenado de vigilancias malo */
    }
    ev.data = 0xb009ULL;
    if (ctl(3, EPOLL_CTL_ADD, 9, &ev) != -28)
        return 317; /* novena vigilancia no dio -ENOSPC */
    if (ctl(3, EPOLL_CTL_DEL, 2, 0) != 0
        || ctl(3, EPOLL_CTL_ADD, 9, &ev) != 0)
        return 317; /* DEL no libero sitio de vigilancia */
    for (i = 4; i < 10; i++)
        if (cerrar(i) != 0)
            return 317; /* cierre de tuberias malo */
    n = esperar(3, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xb001ULL) != EPOLLOUT)
        return 317; /* cerrar no quito vigilancias de tuberia */
    if (ctl(3, EPOLL_CTL_DEL, 0, 0) != 0
        || ctl(3, EPOLL_CTL_DEL, 1, 0) != 0)
        return 317; /* DEL final de consola malo */

    /* Tabla llena: crear da -24 sin crear; con un hueco
     * crea en el. Abiertos 0..3, se llenan 4..15. */
    for (i = 4; i < 16; i++)
        if (dup_(1) != i)
            return 318; /* llenado de tabla malo */
    if (crear(0) != -24)
        return 318; /* tabla llena no dio -EMFILE */
    if (cerrar(15) != 0 || crear(0) != 15 || cerrar(15) != 0)
        return 318; /* con un hueco no creo en el */
    for (i = 4; i < 15; i++)
        if (cerrar(i) != 0)
            return 318; /* limpieza de tabla mala */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 319; /* write final a stdout malo */

    return 106;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 324 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $324, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
