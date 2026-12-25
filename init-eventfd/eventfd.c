/* eventfd estilo Linux (M-581): decimoséptima pieza de
 * la capa mínima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anónimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparación de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los límites de recursos de
 * M-572, las señales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberías de M-576 y el
 * epoll de M-578. Es eventfd2 (290), lo que usa el
 * netpoller de Go para despertarse: 4 instancias por
 * proceso como descripciones nuevas en la tabla de 16
 * fds, duplicables y cerrables como cualquier fd (un
 * dup comparte contador y semáforo, cerrar el último
 * descriptor libera la instancia y una nueva nace con
 * su initval). Semántica de Linux declarada, sin
 * fingir: eventfd2 acepta solo EFD_CLOEXEC,
 * EFD_NONBLOCK y EFD_SEMAPHORE (otra bandera -22
 * EINVAL sin crear nada) y tabla llena o sin instancia
 * libre da -24 EMFILE sin crear nada. read con búfer
 * menor de 8 bytes da -22, contador en 0 da -11 EAGAIN
 * declarado sin bloqueo real todavía (igual que
 * tuberías y epoll, corre un solo programa), en modo
 * normal devuelve el contador de 64 bits y lo pone a
 * 0, en modo EFD_SEMAPHORE devuelve 1 y decrementa en
 * 1, y puntero malo da -14 EFAULT sin consumir el
 * contador. write con búfer menor de 8 da -22, el
 * valor 0xFFFFFFFFFFFFFFFF da -22 como Linux, si
 * contador más valor pasaría de UINT64_MAX-1 da -11
 * EAGAIN declarado sin sumar parcial, puntero malo
 * -14 sin efectos y el éxito devuelve 8. Un fd
 * eventfd se puede vigilar con epoll (no es fd epoll,
 * no da ELOOP): EPOLLIN si el contador es mayor que 0
 * y EPOLLOUT si es menor que UINT64_MAX-1, con la
 * data exacta, y cerrar el último descriptor quita la
 * vigilancia como el resto. fcntl F_GETFL dice O_RDWR
 * (más O_NONBLOCK si nació así o se fijó, compartido
 * por descripción), F_GETFD/F_SETFD como el resto,
 * dup limpia FD_CLOEXEC, ioctl da -25 ENOTTY honesto
 * y F_GETPIPE_SZ -22; la instancia sigue funcionando
 * tras los errores. Este programa, desde anillo 3 y
 * con la instrucción syscall real, verifica todo eso,
 * write(1) vivo y sale 107 por exit_group solo si todo
 * verificó, con un código de fallo distinto por
 * comprobación (320-331, la serie siguiente a la de
 * epoll 308-319). Límite honesto: sin bloqueo real en
 * read/write de eventfd (-11 declarado), capacidad
 * fija declarada de 4 instancias por proceso, sin
 * archivos ni sockets todavía y el runtime Go todavía
 * no corre: le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavía. */
static const char mensaje[] =
    "cargador: eventfd Linux eventfd2 verificado en "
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

#define O_RDWR 2L
#define O_NONBLOCK 0x800L
#define FD_CLOEXEC 1L
#define F_GETFD 1L
#define F_SETFD 2L
#define F_GETFL 3L
#define F_SETFL 4L
#define F_GETPIPE_SZ 1032L
#define TCGETS 0x5401L
#define FIONREAD 0x541bL

#define EFD_SEMAPHORE 01L
#define EFD_NONBLOCK 04000L
#define EFD_CLOEXEC 02000000L

#define EPOLLIN 0x1u
#define EPOLLOUT 0x4u
#define EPOLL_CTL_ADD 1L
#define EPOLL_CTL_DEL 2L
#define EPOLL_CTL_MOD 3L

#define TOPE 0xFFFFFFFFFFFFFFFEULL /* UINT64_MAX-1 */

/* epoll_event de x86_64: empaquetado, 12 bytes. */
struct evento {
    unsigned eventos;
    unsigned long long data;
} __attribute__((packed));

static struct evento eventos[8];
static char bufer[64];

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

static long fcntl_(long fd, long comando, long arg)
{
    return linux_syscall6(72, fd, comando, arg, 0, 0, 0);
}

static long ioctl_(long fd, long peticion, long arg)
{
    return linux_syscall6(16, fd, peticion, arg, 0, 0, 0);
}

static long crear(unsigned initval, long banderas)
{
    return linux_syscall6(290, (long)initval, banderas, 0, 0,
                          0, 0);
}

static long epoll_crear(long banderas)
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

/* Escribe un valor de 64 bits en el eventfd; el éxito
 * devuelve 8 como Linux. */
static long sumar(long fd, unsigned long long valor)
{
    return escribir(fd, &valor, 8);
}

/* Busca un evento por su data exacta entre los n
 * devueltos; devuelve sus eventos o 0 si no está. */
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
    struct evento ev;
    unsigned long long v;
    long i;
    long n;

    /* Creación: bandera desconocida -22 sin crear nada;
     * luego el menor libre 3, sin FD_CLOEXEC y O_RDWR,
     * y EFD_CLOEXEC/EFD_NONBLOCK de nacimiento con dup
     * limpiando el primero y compartiendo el segundo. */
    if (crear(0, 0x2) != -22 || crear(0, 0x4) != -22
        || crear(0, EFD_CLOEXEC | 0x10) != -22)
        return 320; /* bandera mala no dio -EINVAL */
    if (crear(0, 0) != 3)
        return 320; /* eventfd2 no dio el fd 3 */
    if (fcntl_(3, F_GETFD, 0) != 0
        || fcntl_(3, F_GETFL, 0) != O_RDWR)
        return 320; /* fd eventfd no nació como Linux */
    if (dup_(3) != 4 || fcntl_(4, F_GETFD, 0) != 0
        || cerrar(4) != 0)
        return 320; /* dup de eventfd malo */
    if (crear(5, EFD_CLOEXEC | EFD_NONBLOCK) != 4
        || fcntl_(4, F_GETFD, 0) != FD_CLOEXEC
        || fcntl_(4, F_GETFL, 0) != (O_RDWR | O_NONBLOCK))
        return 320; /* CLOEXEC/NONBLOCK de nacimiento malos */
    if (dup_(4) != 5 || fcntl_(5, F_GETFD, 0) != 0
        || fcntl_(5, F_GETFL, 0) != (O_RDWR | O_NONBLOCK)
        || cerrar(5) != 0 || cerrar(4) != 0)
        return 320; /* dup no limpió o no compartió banderas */

    /* Modo normal: contador en 0 da -11 declarado sin
     * bloqueo real, write suma y read devuelve el total
     * poniéndolo a 0; escribir 0 no despierta nada. */
    v = 0xdeadULL;
    if (leer(3, &v, 8) != -11)
        return 321; /* contador en 0 no dio -EAGAIN */
    if (sumar(3, 3) != 8 || sumar(3, 4) != 8)
        return 321; /* write de eventfd no devolvió 8 */
    if (leer(3, &v, 16) != 8 || v != 7)
        return 321; /* read no devolvió el total 7 */
    if (leer(3, &v, 8) != -11 || sumar(3, 0) != 8
        || leer(3, &v, 8) != -11)
        return 321; /* el contador no quedó en 0 */

    /* Errores exactos sin efectos: búfer menor de 8
     * -22 en read y write, puntero malo -14 sin sumar
     * ni consumir, y el valor UINT64_MAX -22 como
     * Linux. La instancia sigue funcionando. */
    v = 1;
    if (leer(3, &v, 7) != -22 || leer(3, &v, 0) != -22
        || escribir(3, &v, 7) != -22)
        return 322; /* búfer menor de 8 no dio -EINVAL */
    if (escribir(3, (void *)0, 8) != -14
        || leer(3, &v, 8) != -11)
        return 322; /* puntero malo de write tuvo efecto */
    if (sumar(3, 0xFFFFFFFFFFFFFFFFULL) != -22
        || leer(3, &v, 8) != -11)
        return 322; /* UINT64_MAX no dio -EINVAL sin sumar */
    if (sumar(3, 9) != 8 || leer(3, (void *)0, 8) != -14
        || leer(3, &v, 8) != 8 || v != 9)
        return 322; /* puntero malo de read consumió */

    /* Desborde: el contador llega a UINT64_MAX-1, un
     * write que pasaría de ahí da -11 declarado sin
     * sumar parcial, y escribir 0 en el tope vale. */
    if (sumar(3, TOPE) != 8 || sumar(3, 1) != -11
        || sumar(3, 0) != 8)
        return 323; /* el tope no dio -EAGAIN declarado */
    if (leer(3, &v, 8) != 8 || v != TOPE)
        return 323; /* el desborde sumó parcial */
    if (sumar(3, TOPE - 1) != 8 || sumar(3, 2) != -11
        || leer(3, &v, 8) != 8 || v != TOPE - 1
        || leer(3, &v, 8) != -11)
        return 323; /* pasar del tope no dio -EAGAIN */

    /* Semáforo: initval 3 se lee de a 1 decrementando,
     * y la combinación con CLOEXEC/NONBLOCK nace con
     * sus banderas sin que el semáforo salga en
     * F_GETFL. */
    if (crear(3, EFD_SEMAPHORE) != 4)
        return 324; /* eventfd semáforo no dio el fd 4 */
    if (leer(4, &v, 8) != 8 || v != 1 || leer(4, &v, 8) != 8
        || v != 1 || leer(4, &v, 8) != 8 || v != 1
        || leer(4, &v, 8) != -11)
        return 324; /* el semáforo no decrementó de a 1 */
    if (sumar(4, 2) != 8 || leer(4, &v, 8) != 8 || v != 1
        || leer(4, &v, 8) != 8 || v != 1
        || leer(4, &v, 8) != -11
        || fcntl_(4, F_GETFL, 0) != O_RDWR || cerrar(4) != 0)
        return 324; /* semáforo tras write malo */
    if (crear(1, EFD_SEMAPHORE | EFD_CLOEXEC | EFD_NONBLOCK)
            != 4
        || fcntl_(4, F_GETFD, 0) != FD_CLOEXEC
        || fcntl_(4, F_GETFL, 0) != (O_RDWR | O_NONBLOCK)
        || leer(4, &v, 8) != 8 || v != 1 || cerrar(4) != 0)
        return 324; /* combinación de banderas mala */

    /* dup comparte el contador: se suma por un
     * descriptor y se lee por el otro, cerrar el
     * original no mata la instancia y otra instancia
     * es independiente. */
    if (dup_(3) != 4 || sumar(4, 6) != 8
        || leer(3, &v, 8) != 8 || v != 6)
        return 325; /* el dup no comparte el contador */
    if (sumar(3, 2) != 8 || cerrar(3) != 0
        || leer(4, &v, 8) != 8 || v != 2)
        return 325; /* cerrar el original mató la instancia */
    if (crear(10, 0) != 3 || leer(4, &v, 8) != -11
        || leer(3, &v, 8) != 8 || v != 10
        || cerrar(4) != 0 || cerrar(3) != 0)
        return 325; /* la otra instancia no es independiente */

    /* Reutilización tras cerrar el último: una
     * instancia semáforo liberada no contamina a la
     * nueva, que nace normal con su initval entero. */
    if (crear(2, EFD_SEMAPHORE) != 3 || cerrar(3) != 0)
        return 326; /* semáforo para reutilizar malo */
    if (crear(7, 0) != 3 || leer(3, &v, 8) != 8 || v != 7
        || leer(3, &v, 8) != -11)
        return 326; /* la nueva no nació con su initval */

    /* Integración epoll: vigilar el eventfd no da
     * ELOOP, EPOLLIN solo cuando el contador es mayor
     * que 0 y EPOLLOUT mientras no esté en el tope,
     * con la data exacta. */
    if (epoll_crear(0) != 4)
        return 327; /* epoll_create1 no dio el fd 4 */
    ev.eventos = EPOLLIN | EPOLLOUT;
    ev.data = 0xE17D0001ULL;
    if (ctl(4, EPOLL_CTL_ADD, 3, &ev) != 0)
        return 327; /* vigilar el eventfd dio error */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0001ULL) != EPOLLOUT)
        return 327; /* contador en 0 no dio solo EPOLLOUT */
    if (sumar(3, 1) != 8)
        return 327; /* write vigilado malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1
        || buscar(n, 0xE17D0001ULL) != (EPOLLIN | EPOLLOUT))
        return 327; /* contador mayor que 0 no dio EPOLLIN */
    if (leer(3, &v, 8) != 8 || v != 1)
        return 327; /* drenado vigilado malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0001ULL) != EPOLLOUT)
        return 327; /* drenado no quitó EPOLLIN */
    ev.eventos = EPOLLIN;
    ev.data = 0xE17D0002ULL;
    if (ctl(4, EPOLL_CTL_MOD, 3, &ev) != 0
        || esperar(4, eventos, 8, 0) != 0 || sumar(3, 2) != 8)
        return 327; /* MOD a solo EPOLLIN malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0002ULL) != EPOLLIN
        || leer(3, &v, 8) != 8 || v != 2)
        return 327; /* EPOLLIN pedido no salió exacto */
    ev.eventos = EPOLLIN | EPOLLOUT;
    ev.data = 0xE17D0001ULL;
    if (ctl(4, EPOLL_CTL_MOD, 3, &ev) != 0
        || sumar(3, TOPE) != 8)
        return 327; /* MOD de vuelta o llenado malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0001ULL) != EPOLLIN)
        return 327; /* en el tope no quitó EPOLLOUT */
    if (leer(3, &v, 8) != 8 || v != TOPE)
        return 327; /* drenado del tope malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0001ULL) != EPOLLOUT)
        return 327; /* drenado no devolvió EPOLLOUT */

    /* Cerrar el último descriptor quita la vigilancia
     * y la instancia nueva no nace vigilada; un dup la
     * mantiene mientras quede descriptor. */
    if (dup_(3) != 5 || cerrar(3) != 0)
        return 328; /* dup/cierre de lo vigilado malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0001ULL) != EPOLLOUT)
        return 328; /* el dup no mantuvo la vigilancia */
    if (cerrar(5) != 0 || esperar(4, eventos, 8, 0) != 0)
        return 328; /* el último cierre no quitó la vigilancia */
    if (crear(1, 0) != 3 || esperar(4, eventos, 8, 0) != 0)
        return 328; /* la instancia nueva nació vigilada */
    ev.eventos = EPOLLIN;
    ev.data = 0xE17D0003ULL;
    if (ctl(4, EPOLL_CTL_ADD, 3, &ev) != 0)
        return 328; /* ADD de la instancia nueva malo */
    n = esperar(4, eventos, 8, 0);
    if (n != 1 || buscar(n, 0xE17D0003ULL) != EPOLLIN
        || ctl(4, EPOLL_CTL_DEL, 3, 0) != 0 || cerrar(4) != 0
        || leer(3, &v, 8) != 8 || v != 1)
        return 328; /* vigilancia nueva o limpieza mala */

    /* fcntl/ioctl honestos y la instancia sigue viva
     * tras los errores: O_NONBLOCK compartido por
     * descripción, FD_CLOEXEC por descriptor con dup
     * limpiándolo, ioctl -25 y F_GETPIPE_SZ -22. */
    if (fcntl_(3, F_GETFL, 0) != O_RDWR
        || fcntl_(3, F_SETFL, O_NONBLOCK) != 0
        || fcntl_(3, F_GETFL, 0) != (O_RDWR | O_NONBLOCK))
        return 329; /* O_NONBLOCK fijado malo */
    if (dup_(3) != 4
        || fcntl_(4, F_GETFL, 0) != (O_RDWR | O_NONBLOCK)
        || fcntl_(4, F_SETFL, 0) != 0
        || fcntl_(3, F_GETFL, 0) != O_RDWR || cerrar(4) != 0)
        return 329; /* O_NONBLOCK no compartido por descripción */
    if (fcntl_(3, F_SETFD, FD_CLOEXEC) != 0
        || fcntl_(3, F_GETFD, 0) != FD_CLOEXEC || dup_(3) != 4
        || fcntl_(4, F_GETFD, 0) != 0 || cerrar(4) != 0
        || fcntl_(3, F_SETFD, 0) != 0
        || fcntl_(3, F_GETFD, 0) != 0)
        return 329; /* FD_CLOEXEC por descriptor malo */
    if (ioctl_(3, FIONREAD, (long)bufer) != -25
        || ioctl_(3, TCGETS, (long)bufer) != -25
        || fcntl_(3, F_GETPIPE_SZ, 0) != -22)
        return 329; /* ioctl/fcntl eventfd no honesto */
    if (sumar(3, 5) != 8 || leer(3, &v, 8) != 8 || v != 5)
        return 329; /* la instancia no siguió viva */

    /* Capacidad: 4 instancias declaradas, la quinta
     * -24 EMFILE sin crear; cerrar libera sitio y la
     * nueva nace con su initval. Tabla llena también
     * -24 sin crear, y con un hueco crea en él. */
    if (crear(10, 0) != 4 || crear(20, 0) != 5
        || crear(30, 0) != 6 || crear(40, 0) != -24)
        return 330; /* capacidad de instancias no declarada */
    if (cerrar(5) != 0 || crear(99, 0) != 5
        || leer(5, &v, 8) != 8 || v != 99
        || cerrar(4) != 0 || cerrar(5) != 0 || cerrar(6) != 0)
        return 330; /* cerrar no liberó instancia */
    for (i = 4; i < 16; i++)
        if (dup_(1) != i)
            return 330; /* llenado de tabla malo */
    if (crear(1, 0) != -24)
        return 330; /* tabla llena no dio -EMFILE */
    if (cerrar(15) != 0 || crear(1, 0) != 15
        || leer(15, &v, 8) != 8 || v != 1 || cerrar(15) != 0)
        return 330; /* con un hueco no creó en él */
    for (i = 4; i < 15; i++)
        if (cerrar(i) != 0)
            return 330; /* limpieza de tabla mala */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 331; /* write final a stdout malo */

    return 107;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamás: si
                      * vuelve, salir 336 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $336, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
