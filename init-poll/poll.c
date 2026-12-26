/* poll/ppoll estilo Linux (M-583): decimoctava pieza de
 * la capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572, las senales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberias de M-576, el
 * epoll de M-578 y el eventfd de M-581. Son poll (7) y
 * ppoll (271) sobre la tabla de 16 fds de M-575,
 * reutilizando la misma readiness real de epoll:
 * consola de entrada sin datos nunca lista (read sigue
 * -38 declarado), consola de salida POLLOUT, tuberia
 * de lectura con datos POLLIN, vacia sin escritores
 * POLLHUP siempre reportado como Linux y POLLRDHUP si
 * se pidio, tuberia de escritura con espacio POLLOUT
 * y sin lectores POLLERR siempre reportado sin
 * POLLOUT como Linux, eventfd POLLIN con contador
 * mayor que 0 y POLLOUT fuera del tope, y un fd epoll
 * POLLIN solo si alguna de sus vigilancias esta lista.
 * fd negativo se ignora con revents 0, fd invalido o
 * cerrado da POLLNVAL y cuenta como listo, solo se
 * reporta lo pedido mas POLLERR/POLLHUP/POLLNVAL, y
 * revents se sobrescribe entero en cada entrada.
 * nfds 0 devuelve 0 con puntero nulo aceptado, mas de
 * 64 entradas declaradas da -22 EINVAL y puntero malo
 * con nfds mayor que 0 da -14 EFAULT sin escribir
 * parcial. ppoll valida el plazo si viene (sec >= 0 y
 * 0 <= nsec < 1e9, fuera -22; puntero malo -14) y la
 * mascara si viene (sigsetsize 8 exacto o -22, puntero
 * malo -14) y la ignora declarado, porque las senales
 * se guardan sin entregarse todavia (M-573). Sin
 * listos devuelve 0 con cualquier timeout, tambien
 * -1: no hay bloqueo real todavia, declarado igual
 * que tuberias, epoll y eventfd, porque corre un solo
 * programa y nadie produciria el evento mientras
 * espera. Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso,
 * write(1) vivo y sale 108 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (332-343, la serie siguiente a la de
 * eventfd 320-331). Limite honesto: sin bloqueo real
 * en poll/ppoll (0 declarado sin listos), capacidad
 * fija declarada de 64 entradas por llamada, sin
 * archivos ni sockets todavia y el runtime Go todavia
 * no corre: le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: poll Linux poll/ppoll verificado en "
    "anillo 3\n";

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

#define POLLIN 0x1
#define POLLPRI 0x2
#define POLLOUT 0x4
#define POLLERR 0x8
#define POLLHUP 0x10
#define POLLNVAL 0x20
#define POLLRDHUP 0x2000

#define EPOLLIN 0x1u
#define EPOLL_CTL_ADD 1L

/* pollfd de Linux: int fd, short events, short revents. */
struct pollfd {
    int fd;
    short eventos;
    short listos;
};

/* epoll_event de x86_64: empaquetado, 12 bytes. */
struct evento {
    unsigned eventos;
    unsigned long long data;
} __attribute__((packed));

struct plazo {
    long sec;
    long nsec;
};

static struct pollfd fds[8];
static char bufer[64];
static unsigned long long mascara;

static long leer(long fd, void *destino, long n)
{
    return linux_syscall6(0, fd, (long)destino, n, 0, 0, 0);
}

static long escribir(long fd, const void *texto, long n)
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

static long poll_(struct pollfd *p, long nfds, long timeout)
{
    return linux_syscall6(7, (long)p, nfds, timeout, 0, 0, 0);
}

static long ppoll_(struct pollfd *p, long nfds,
                   struct plazo *plazo, void *masc, long tamano)
{
    return linux_syscall6(271, (long)p, nfds, (long)plazo,
                          (long)masc, tamano, 0);
}

static void poner(long i, int fd, short eventos)
{
    fds[i].fd = fd;
    fds[i].eventos = eventos;
    fds[i].listos = 0x7777; /* basura: debe sobrescribirse */
}

__attribute__((used)) long verificar(void)
{
    struct evento ev;
    struct plazo plazo;
    unsigned long long v;
    int tuberia[2];
    long n;

    /* Consola: entrada sin datos nunca lista, salida
     * POLLOUT solo si se pide, conteo exacto. */
    poner(0, 0, POLLIN);
    poner(1, 1, POLLOUT);
    poner(2, 2, POLLIN | POLLOUT);
    poner(3, 1, 0);
    if (poll_(fds, 4, 0) != 2 || fds[0].listos != 0
        || fds[1].listos != POLLOUT
        || fds[2].listos != POLLOUT || fds[3].listos != 0)
        return 332; /* poll de consola malo */

    /* fd negativo ignorado con revents 0; fd invalido
     * o cerrado POLLNVAL y cuenta como listo. */
    poner(0, -1, POLLIN);
    poner(1, 15, POLLIN);
    poner(2, 99, POLLOUT);
    if (poll_(fds, 3, 0) != 2 || fds[0].listos != 0
        || fds[1].listos != POLLNVAL
        || fds[2].listos != POLLNVAL)
        return 333; /* negativo/NVAL malo */

    /* ppoll: plazo y mascara validados e ignorados
     * declarados; errores exactos sin tocar revents. */
    poner(0, 1, POLLOUT);
    plazo.sec = 0;
    plazo.nsec = 0;
    if (ppoll_(fds, 1, &plazo, (void *)0, 0) != 1
        || fds[0].listos != POLLOUT)
        return 334; /* ppoll con plazo cero malo */
    poner(0, 1, POLLOUT);
    if (ppoll_(fds, 1, (struct plazo *)0, &mascara, 8) != 1
        || fds[0].listos != POLLOUT)
        return 334; /* ppoll con mascara buena malo */
    poner(0, 1, POLLOUT);
    if (ppoll_(fds, 1, (struct plazo *)0, &mascara, 7) != -22
        || fds[0].listos != 0x7777)
        return 334; /* sigsetsize malo no dio -EINVAL */
    if (ppoll_(fds, 1, (struct plazo *)0, (void *)0x1000, 8)
        != -14)
        return 334; /* mascara mala no dio -EFAULT */
    plazo.sec = 0;
    plazo.nsec = 1000000000L;
    if (ppoll_(fds, 1, &plazo, (void *)0, 0) != -22)
        return 334; /* nsec fuera no dio -EINVAL */
    plazo.sec = -1;
    plazo.nsec = 0;
    if (ppoll_(fds, 1, &plazo, (void *)0, 0) != -22)
        return 334; /* sec negativo no dio -EINVAL */
    if (ppoll_(fds, 1, (struct plazo *)0x1000, (void *)0, 0)
        != -14)
        return 334; /* plazo malo no dio -EFAULT */

    /* nfds 0 con nulo devuelve 0; mas de 64 declaradas
     * -22; puntero malo con nfds mayor que 0 -14. */
    if (poll_((struct pollfd *)0, 0, -1) != 0
        || poll_(fds, 65, 0) != -22
        || poll_((struct pollfd *)0, 1, 0) != -14
        || poll_((struct pollfd *)0x1000, 2, 0) != -14)
        return 335; /* nfds/puntero malo sin error exacto */

    /* Tuberia: vacia con escritores no lista para leer
     * ni con timeout largo o -1 (sin bloqueo real
     * declarado), escritura con espacio POLLOUT, con
     * datos POLLIN y POLLPRI solo no reporta nada. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4)
        return 336; /* pipe no dio 3/4 */
    poner(0, 3, POLLIN);
    poner(1, 4, POLLOUT);
    if (poll_(fds, 2, 5000) != 1 || fds[0].listos != 0
        || fds[1].listos != POLLOUT)
        return 336; /* tuberia vacia lista mal */
    poner(0, 3, POLLIN);
    if (poll_(fds, 1, -1) != 0 || fds[0].listos != 0)
        return 336; /* timeout -1 bloqueo o listo falso */
    if (escribir(4, "hola", 4) != 4)
        return 336; /* write a tuberia malo */
    poner(0, 3, POLLIN);
    poner(1, 3, POLLPRI);
    if (poll_(fds, 2, 0) != 1 || fds[0].listos != POLLIN
        || fds[1].listos != 0)
        return 336; /* POLLIN/POLLPRI de tuberia malos */
    if (leer(3, bufer, 4) != 4 || bufer[0] != 'h'
        || bufer[3] != 'a')
        return 336; /* drenado de tuberia malo */

    /* HUP siempre reportado aunque no se pida, y
     * RDHUP solo si se pidio, al cerrar el escritor. */
    if (cerrar(4) != 0)
        return 337; /* cerrar escritor malo */
    poner(0, 3, 0);
    poner(1, 3, POLLRDHUP);
    poner(2, 3, POLLIN);
    if (poll_(fds, 3, 0) != 3 || fds[0].listos != POLLHUP
        || fds[1].listos != (POLLHUP | POLLRDHUP)
        || fds[2].listos != POLLHUP)
        return 337; /* HUP/RDHUP malos */
    if (cerrar(3) != 0)
        return 337; /* cerrar lector malo */

    /* ERR siempre reportado sin POLLOUT al cerrar el
     * lector, tambien con eventos 0. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4
        || cerrar(3) != 0)
        return 338; /* segunda tuberia mala */
    poner(0, 4, POLLOUT);
    poner(1, 4, 0);
    if (poll_(fds, 2, 0) != 2 || fds[0].listos != POLLERR
        || fds[1].listos != POLLERR)
        return 338; /* ERR sin lectores malo */
    if (cerrar(4) != 0)
        return 338; /* cerrar escritor huerfano malo */

    /* eventfd: POLLOUT con contador 0, POLLIN mas
     * POLLOUT con contador mayor que 0, y de vuelta
     * tras drenar. */
    if (linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 3)
        return 339; /* eventfd2 no dio el fd 3 */
    poner(0, 3, POLLIN | POLLOUT);
    if (poll_(fds, 1, 0) != 1 || fds[0].listos != POLLOUT)
        return 339; /* eventfd en 0 listo mal */
    v = 3;
    if (escribir(3, &v, 8) != 8)
        return 339; /* sumar a eventfd malo */
    poner(0, 3, POLLIN | POLLOUT);
    if (poll_(fds, 1, 0) != 1
        || fds[0].listos != (POLLIN | POLLOUT))
        return 339; /* eventfd con contador listo mal */
    if (leer(3, &v, 8) != 8 || v != 3)
        return 339; /* drenar eventfd malo */
    poner(0, 3, POLLIN);
    if (poll_(fds, 1, 0) != 0 || fds[0].listos != 0)
        return 339; /* eventfd drenado listo mal */

    /* Un fd epoll es POLLIN solo si alguna vigilancia
     * esta lista; POLLOUT nunca. */
    if (linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 4)
        return 340; /* epoll_create1 no dio el fd 4 */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 5 || tuberia[1] != 6)
        return 340; /* tuberia vigilada no dio 5/6 */
    ev.eventos = EPOLLIN;
    ev.data = 0x583ULL;
    if (linux_syscall6(233, 4, EPOLL_CTL_ADD, 5, (long)&ev,
                       0, 0) != 0)
        return 340; /* ADD de la tuberia malo */
    poner(0, 4, POLLIN);
    poner(1, 4, POLLOUT);
    if (poll_(fds, 2, 0) != 0 || fds[0].listos != 0
        || fds[1].listos != 0)
        return 340; /* epoll sin listos dio listo */
    if (escribir(6, "x", 1) != 1)
        return 340; /* write a tuberia vigilada malo */
    poner(0, 4, POLLIN);
    if (poll_(fds, 1, 0) != 1 || fds[0].listos != POLLIN)
        return 340; /* epoll con listo no dio POLLIN */
    if (leer(5, bufer, 1) != 1 || bufer[0] != 'x')
        return 340; /* drenado vigilado malo */
    poner(0, 4, POLLIN);
    if (poll_(fds, 1, 0) != 0 || fds[0].listos != 0)
        return 340; /* epoll drenado siguio listo */
    if (cerrar(5) != 0 || cerrar(6) != 0 || cerrar(4) != 0
        || cerrar(3) != 0)
        return 340; /* limpieza epoll/eventfd mala */

    /* Conteo exacto con duplicados: dos descriptores
     * de stdout cuentan dos, el invalido cuenta y el
     * negativo y la tuberia vacia no. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4
        || dup_(1) != 5)
        return 341; /* tuberia/dup para conteo malos */
    poner(0, 1, POLLOUT);
    poner(1, 5, POLLOUT);
    poner(2, 3, POLLIN);
    poner(3, -7, POLLIN);
    poner(4, 15, POLLIN);
    n = poll_(fds, 5, 0);
    if (n != 3 || fds[0].listos != POLLOUT
        || fds[1].listos != POLLOUT || fds[2].listos != 0
        || fds[3].listos != 0 || fds[4].listos != POLLNVAL)
        return 341; /* conteo con duplicados malo */
    if (cerrar(3) != 0 || cerrar(4) != 0 || cerrar(5) != 0)
        return 341; /* limpieza final mala */

    /* Tras los errores el poll sigue vivo. */
    poner(0, 1, POLLOUT);
    if (poll_(fds, 1, 0) != 1 || fds[0].listos != POLLOUT)
        return 342; /* poll no sobrevivio a los errores */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 343; /* write final a stdout malo */

    return 108;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 348 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $348, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
