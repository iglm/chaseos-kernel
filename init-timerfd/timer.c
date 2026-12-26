/* timerfd estilo Linux (M-588): vigesima pieza de la
 * capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572, las senales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberias de M-576, el
 * epoll de M-578, el eventfd de M-581, el poll/ppoll
 * de M-583 y el select/pselect6 de M-586. Son
 * timerfd_create (283), timerfd_settime (286) y
 * timerfd_gettime (287) sobre la tabla de 16 fds de
 * M-575, con 4 instancias declaradas por proceso como
 * descripciones tras las de eventfd. CLOCK_MONOTONIC
 * (1) sale de los ticks APIC con resolucion de 1 ms
 * declarada y CLOCK_REALTIME (0) del RTC con
 * resolucion de 1 s declarada; otro reloj da -22.
 * Solo TFD_CLOEXEC (02000000) y TFD_NONBLOCK (04000)
 * al crear, solo TFD_TIMER_ABSTIME (1) al armar; otra
 * bandera -22 sin crear ni aplicar nada. settime con
 * itimerspec {intervalo, valor}: fd invalido -9, fd
 * que no es timerfd -22 como Linux, punteros malos
 * -14 y rangos sec >= 0 con 0 <= nsec < 1e9 o -22,
 * todo validado antes de tocar nada; el ajuste
 * anterior sale en el puntero viejo si viene (restante
 * e intervalo), valor cero desarma tambien con
 * ABSTIME, absoluto ya pasado vence de inmediato,
 * intervalo no cero repite y al rearmar o desarmar
 * las pendientes se ponen a 0 como Linux. gettime
 * devuelve restante e intervalo en milisegundos
 * exactos de su reloj. read menor de 8 bytes -22, sin
 * expiraciones -11 EAGAIN declarado sin bloqueo real
 * todavia (igual que tuberias, epoll y eventfd), con
 * expiraciones 8 bytes con el conteo acumulado y
 * puntero malo -14 sin consumir. Listo para leer en
 * epoll, poll y select solo con expiraciones
 * pendientes, nunca para escribir; write -22 sin
 * operacion de escritura, fcntl F_GETFL O_RDWR con
 * O_NONBLOCK compartido por descripcion, ioctl -25
 * ENOTTY honesto y F_GETPIPE_SZ -22. Un dup comparte
 * la instancia, cerrar el ultimo descriptor la libera
 * quitando su vigilancia epoll y una reutilizada nace
 * desarmada. Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso,
 * write(1) vivo y sale 110 por exit_group solo si
 * todo verifico, con un codigo de fallo distinto por
 * comprobacion (356-367, la serie siguiente a la de
 * select 344-355). Limite honesto: sin bloqueo real
 * en read (-11 declarado), resolucion de 1 ms en el
 * monotonico y de 1 s en el real declaradas, sin
 * archivos ni sockets todavia y el runtime Go todavia
 * no corre: le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia. */
static const char mensaje[] =
    "cargador: timerfd Linux timerfd_create/"
    "timerfd_settime/timerfd_gettime verificado "
    "en anillo 3\n";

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

#define CLOCK_REALTIME 0L
#define CLOCK_MONOTONIC 1L
#define TFD_NONBLOCK 0x800L
#define TFD_CLOEXEC 0x80000L
#define TFD_TIMER_ABSTIME 1L
#define EPOLLIN 0x1u
#define EPOLL_CTL_ADD 1L
#define POLLIN 0x1

struct timespec_ {
    long sec;
    long nsec;
};

struct itimerspec_ {
    struct timespec_ intervalo;
    struct timespec_ valor;
};

struct pollfd_ {
    int fd;
    short eventos;
    short reventos;
};

static char bufer[64];
static unsigned long long conjunto[16];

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

static long crear(long reloj, long banderas)
{
    return linux_syscall6(283, reloj, banderas, 0, 0, 0, 0);
}

static long armar(long fd, long banderas,
                  struct itimerspec_ *nuevo,
                  struct itimerspec_ *viejo)
{
    return linux_syscall6(286, fd, banderas, (long)nuevo,
                          (long)viejo, 0, 0);
}

static long consultar(long fd, struct itimerspec_ *actual)
{
    return linux_syscall6(287, fd, (long)actual, 0, 0, 0, 0);
}

static long dormir_ms(long ms)
{
    struct timespec_ plazo;
    plazo.sec = ms / 1000;
    plazo.nsec = (ms % 1000) * 1000000L;
    return linux_syscall6(35, (long)&plazo, 0, 0, 0, 0, 0);
}

static void poner_ms(struct timespec_ *t, long ms)
{
    t->sec = ms / 1000;
    t->nsec = (ms % 1000) * 1000000L;
}

static long ms_de(struct timespec_ *t)
{
    return t->sec * 1000 + t->nsec / 1000000L;
}

static long poll_listo(long fd)
{
    struct pollfd_ p;
    long n;
    p.fd = (int)fd;
    p.eventos = POLLIN;
    p.reventos = 0;
    n = linux_syscall6(7, (long)&p, 1, 0, 0, 0, 0);
    if (n == 0)
        return 0;
    if (n != 1 || !(p.reventos & POLLIN))
        return -1;
    return 1;
}

__attribute__((used)) long verificar(void)
{
    struct {
        unsigned eventos;
        unsigned long long data;
    } __attribute__((packed)) ev;
    struct itimerspec_ nuevo, viejo, actual;
    struct timespec_ ahora;
    unsigned long long v;
    long i, n;

    /* Crear: reloj o bandera desconocidos -22 sin crear
     * nada; monotonico con TFD_CLOEXEC/TFD_NONBLOCK
     * sale en el menor fd libre, con FD_CLOEXEC y
     * O_NONBLOCK compartido por descripcion via dup. */
    if (crear(2, 0) != -22 || crear(-1, 0) != -22
        || crear(CLOCK_MONOTONIC, 1) != -22
        || crear(CLOCK_MONOTONIC, 0x400) != -22
        || crear(CLOCK_REALTIME, -1) != -22)
        return 356; /* crear malo no dio -EINVAL */
    if (crear(CLOCK_MONOTONIC, TFD_CLOEXEC | TFD_NONBLOCK) != 3)
        return 356; /* timerfd_create no dio el fd 3 */
    if (linux_syscall6(72, 3, 1, 0, 0, 0, 0) != 1)
        return 356; /* F_GETFD sin FD_CLOEXEC */
    if (linux_syscall6(72, 3, 3, 0, 0, 0, 0)
        != (2 | TFD_NONBLOCK))
        return 356; /* F_GETFL no dio O_RDWR|O_NONBLOCK */
    if (linux_syscall6(32, 3, 0, 0, 0, 0, 0) != 4)
        return 356; /* dup no dio el fd 4 */
    if (linux_syscall6(72, 4, 1, 0, 0, 0, 0) != 0)
        return 356; /* dup no limpio FD_CLOEXEC */
    if (linux_syscall6(72, 4, 4, 0, 0, 0, 0) != 0
        || linux_syscall6(72, 3, 3, 0, 0, 0, 0) != 2)
        return 356; /* O_NONBLOCK no compartido por dup */
    if (linux_syscall6(72, 3, 4, TFD_NONBLOCK, 0, 0, 0) != 0
        || linux_syscall6(72, 4, 3, 0, 0, 0, 0)
               != (2 | TFD_NONBLOCK))
        return 356; /* F_SETFL no se vio por el dup */
    if (cerrar(4) != 0)
        return 356; /* cerrar dup malo */

    /* Errores de settime/gettime: fd invalido -9, fd
     * que no es timerfd -22 como Linux, banderas malas
     * -22, punteros malos -14 y rangos imposibles -22,
     * todo sin aplicar nada: sigue desarmado. */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 60000);
    if (armar(15, 0, &nuevo, (struct itimerspec_ *)0) != -9
        || consultar(15, &actual) != -9
        || armar(1, 0, &nuevo, (struct itimerspec_ *)0) != -22
        || consultar(1, &actual) != -22
        || consultar(0, &actual) != -22)
        return 357; /* fd malo o no timerfd mal juzgado */
    if (armar(3, 2, &nuevo, (struct itimerspec_ *)0) != -22
        || armar(3, -1, &nuevo, (struct itimerspec_ *)0) != -22
        || armar(3, 0, (struct itimerspec_ *)0,
                 (struct itimerspec_ *)0) != -14
        || armar(3, 0, &nuevo,
                 (struct itimerspec_ *)0x1000) != -14
        || consultar(3, (struct itimerspec_ *)0) != -14
        || consultar(3, (struct itimerspec_ *)0x1000) != -14)
        return 357; /* bandera o puntero malo mal juzgado */
    nuevo.valor.nsec = 1000000000L;
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != -22)
        return 357; /* nsec fuera no dio -EINVAL */
    nuevo.valor.sec = -1;
    nuevo.valor.nsec = 0;
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != -22)
        return 357; /* sec negativo no dio -EINVAL */
    poner_ms(&nuevo.valor, 60000);
    nuevo.intervalo.nsec = -1;
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != -22)
        return 357; /* intervalo malo no dio -EINVAL */
    poner_ms(&nuevo.intervalo, 0);
    if (consultar(3, &actual) != 0 || ms_de(&actual.valor) != 0
        || ms_de(&actual.intervalo) != 0)
        return 357; /* un error armo el temporizador */
    v = 99;
    if (leer(3, &v, 8) != -11 || v != 99)
        return 357; /* desarmado no dio -EAGAIN limpio */

    /* Armado relativo largo: viejo desarmado en cero,
     * gettime con restante e intervalo exactos en ms,
     * desarmar devuelve el ajuste anterior en viejo. */
    poner_ms(&nuevo.intervalo, 5000);
    poner_ms(&nuevo.valor, 60000);
    viejo.intervalo.sec = 77;
    viejo.valor.sec = 88;
    if (armar(3, 0, &nuevo, &viejo) != 0
        || ms_de(&viejo.valor) != 0
        || ms_de(&viejo.intervalo) != 0)
        return 358; /* viejo desarmado no salio en cero */
    if (consultar(3, &actual) != 0
        || ms_de(&actual.valor) > 60000
        || ms_de(&actual.valor) < 59000
        || ms_de(&actual.intervalo) != 5000
        || actual.valor.nsec % 1000000L != 0)
        return 358; /* gettime armado malo */
    if (poll_listo(3) != 0)
        return 358; /* armado largo salio listo */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 0);
    if (armar(3, 0, &nuevo, &viejo) != 0
        || ms_de(&viejo.valor) > 60000
        || ms_de(&viejo.valor) < 59000
        || ms_de(&viejo.intervalo) != 5000)
        return 358; /* viejo al desarmar malo */
    if (consultar(3, &actual) != 0 || ms_de(&actual.valor) != 0
        || ms_de(&actual.intervalo) != 0)
        return 358; /* desarmado no quedo en cero */

    /* Expiracion unica: no listo antes de vencer ni en
     * poll ni en select, listo despues en ambos, read
     * menor de 8 -22 y puntero malo -14 sin consumir,
     * read de 8 con conteo 1 y de vuelta -11. */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 30);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0)
        return 359; /* armar 30 ms malo */
    if (poll_listo(3) != 0)
        return 359; /* listo antes de vencer */
    for (i = 0; i < 16; i++)
        conjunto[i] = 0;
    conjunto[0] = 1ULL << 3;
    if (linux_syscall6(23, 4, (long)conjunto, 0, 0, 0, 0) != 0
        || conjunto[0] != 0)
        return 359; /* select listo antes de vencer */
    if (dormir_ms(50) != 0)
        return 359; /* nanosleep malo */
    if (poll_listo(3) != 1)
        return 359; /* poll no vio la expiracion */
    for (i = 0; i < 16; i++)
        conjunto[i] = 0;
    conjunto[0] = 1ULL << 3;
    if (linux_syscall6(23, 4, (long)conjunto, 0, 0, 0, 0) != 1
        || conjunto[0] != (1ULL << 3))
        return 359; /* select no vio la expiracion */
    if (leer(3, &v, 7) != -22 || leer(3, &v, 0) != -22
        || leer(3, (void *)0x1000, 8) != -14
        || poll_listo(3) != 1)
        return 359; /* read malo consumio el conteo */
    v = 0;
    if (leer(3, &v, 8) != 8 || v != 1)
        return 359; /* conteo de expiracion no fue 1 */
    if (leer(3, &v, 8) != -11 || poll_listo(3) != 0)
        return 359; /* tras leer siguio listo */
    if (consultar(3, &actual) != 0 || ms_de(&actual.valor) != 0)
        return 359; /* vencido no quedo desarmado */

    /* Periodico: expiraciones acumuladas se cuentan
     * juntas al leer; desarmar despues deja -11. */
    poner_ms(&nuevo.intervalo, 10);
    poner_ms(&nuevo.valor, 10);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || dormir_ms(35) != 0)
        return 360; /* armar periodico o dormir malo */
    v = 0;
    if (leer(3, &v, 8) != 8 || v < 2 || v > 100)
        return 360; /* periodico no acumulo expiraciones */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 0);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || leer(3, &v, 8) != -11)
        return 360; /* desarmar periodico malo */

    /* Absoluto monotonico: vence en la hora pedida del
     * reloj; absoluto ya pasado vence de inmediato. */
    if (linux_syscall6(228, CLOCK_MONOTONIC, (long)&ahora,
                       0, 0, 0, 0) != 0)
        return 361; /* clock_gettime monotonico malo */
    poner_ms(&nuevo.intervalo, 0);
    nuevo.valor.sec = ahora.sec;
    nuevo.valor.nsec = ahora.nsec + 40000000L;
    if (nuevo.valor.nsec >= 1000000000L) {
        nuevo.valor.sec += 1;
        nuevo.valor.nsec -= 1000000000L;
    }
    if (armar(3, TFD_TIMER_ABSTIME, &nuevo,
              (struct itimerspec_ *)0) != 0
        || poll_listo(3) != 0 || dormir_ms(60) != 0)
        return 361; /* armar absoluto futuro malo */
    v = 0;
    if (leer(3, &v, 8) != 8 || v != 1)
        return 361; /* absoluto futuro no vencio una vez */
    nuevo.valor.sec = 0;
    nuevo.valor.nsec = 1000000L;
    if (armar(3, TFD_TIMER_ABSTIME, &nuevo,
              (struct itimerspec_ *)0) != 0
        || poll_listo(3) != 1)
        return 361; /* absoluto pasado no vencio ya */
    v = 0;
    if (leer(3, &v, 8) != 8 || v != 1 || cerrar(3) != 0)
        return 361; /* leer absoluto pasado o cerrar malo */

    /* Reloj real del RTC: armado relativo largo con
     * restante coherente (resolucion de 1 s declarada)
     * y absoluto en 1970 vencido de inmediato. */
    if (crear(CLOCK_REALTIME, 0) != 3)
        return 362; /* timerfd real no dio el fd 3 */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 60000);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || consultar(3, &actual) != 0
        || ms_de(&actual.valor) > 60000
        || ms_de(&actual.valor) < 58000)
        return 362; /* gettime real armado malo */
    nuevo.valor.sec = 1;
    nuevo.valor.nsec = 0;
    if (armar(3, TFD_TIMER_ABSTIME, &nuevo,
              (struct itimerspec_ *)0) != 0
        || poll_listo(3) != 1)
        return 362; /* absoluto real pasado no vencio */
    v = 0;
    if (leer(3, &v, 8) != 8 || v != 1 || cerrar(3) != 0)
        return 362; /* leer real o cerrar malo */

    /* Epoll: listo solo con expiraciones, data exacta;
     * dup comparte la instancia y cerrar el ultimo
     * quita la vigilancia; reutilizada nace desarmada. */
    if (crear(CLOCK_MONOTONIC, 0) != 3
        || linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 4)
        return 363; /* timerfd/epoll no dieron 3/4 */
    ev.eventos = EPOLLIN;
    ev.data = 0x588ULL;
    if (linux_syscall6(233, 4, EPOLL_CTL_ADD, 3, (long)&ev,
                       0, 0) != 0)
        return 363; /* ADD del timerfd malo */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 20);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0)
        return 363; /* armar vigilado malo */
    ev.eventos = 0;
    ev.data = 0;
    if (linux_syscall6(232, 4, (long)&ev, 1, 0, 0, 0) != 0)
        return 363; /* epoll listo antes de vencer */
    if (dormir_ms(40) != 0)
        return 363; /* dormir vigilado malo */
    ev.eventos = 0;
    ev.data = 0;
    if (linux_syscall6(232, 4, (long)&ev, 1, 0, 0, 0) != 1
        || ev.eventos != EPOLLIN || ev.data != 0x588ULL)
        return 363; /* epoll no vio la expiracion exacta */
    if (linux_syscall6(32, 3, 0, 0, 0, 0, 0) != 5
        || cerrar(3) != 0)
        return 363; /* dup o cerrar original malo */
    v = 0;
    if (leer(5, &v, 8) != 8 || v != 1)
        return 363; /* el dup no compartio la instancia */
    if (cerrar(5) != 0)
        return 363; /* cerrar el ultimo malo */
    ev.eventos = 0;
    ev.data = 0;
    if (linux_syscall6(232, 4, (long)&ev, 1, 0, 0, 0) != 0)
        return 363; /* cerrar el ultimo no quito vigilancia */
    if (crear(CLOCK_MONOTONIC, 0) != 3
        || consultar(3, &actual) != 0
        || ms_de(&actual.valor) != 0
        || ms_de(&actual.intervalo) != 0
        || leer(3, &v, 8) != -11)
        return 363; /* reutilizada no nacio desarmada */
    if (cerrar(3) != 0 || cerrar(4) != 0)
        return 363; /* limpieza epoll mala */

    /* Capacidad declarada: 4 instancias por proceso, la
     * quinta -24 EMFILE sin crear; cerrar una libera
     * hueco; tabla de fds llena tambien -24. */
    for (i = 0; i < 4; i++)
        if (crear(CLOCK_MONOTONIC, 0) != 3 + i)
            return 364; /* crear hasta la capacidad malo */
    if (crear(CLOCK_MONOTONIC, 0) != -24
        || crear(CLOCK_REALTIME, 0) != -24)
        return 364; /* quinta instancia no dio -EMFILE */
    if (cerrar(4) != 0 || crear(CLOCK_REALTIME, 0) != 4)
        return 364; /* hueco liberado no se reutilizo */
    for (i = 3; i < 7; i++)
        if (cerrar(i) != 0)
            return 364; /* limpieza de capacidad mala */
    for (i = 3; i < 16; i++)
        if (linux_syscall6(32, 1, 0, 0, 0, 0, 0) != i)
            return 364; /* llenado de tabla malo */
    if (crear(CLOCK_MONOTONIC, 0) != -24)
        return 364; /* tabla llena no dio -EMFILE */
    for (i = 3; i < 16; i++)
        if (cerrar(i) != 0)
            return 364; /* limpieza de tabla mala */

    /* Write/ioctl/fcntl honestos y la instancia viva
     * tras los errores. */
    if (crear(CLOCK_MONOTONIC, 0) != 3)
        return 365; /* timerfd para errores no dio el 3 */
    v = 1;
    if (escribir(3, &v, 8) != -22)
        return 365; /* write no dio -EINVAL */
    if (linux_syscall6(16, 3, 0x541b, (long)bufer, 0, 0, 0)
            != -25
        || linux_syscall6(16, 3, 0x5401, (long)bufer, 0, 0, 0)
               != -25
        || linux_syscall6(72, 3, 1032, 0, 0, 0, 0) != -22)
        return 365; /* ioctl/F_GETPIPE_SZ no honestos */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 10);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || dormir_ms(30) != 0)
        return 365; /* armar tras errores malo */
    v = 0;
    if (leer(3, &v, 8) != 8 || v != 1)
        return 365; /* no vencio tras los errores */

    /* Rearmar o desarmar limpia las pendientes, como
     * Linux cuenta desde la ultima modificacion. */
    poner_ms(&nuevo.intervalo, 0);
    poner_ms(&nuevo.valor, 10);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || dormir_ms(30) != 0 || poll_listo(3) != 1)
        return 366; /* vencimiento para desarmar malo */
    poner_ms(&nuevo.valor, 0);
    if (armar(3, 0, &nuevo, &viejo) != 0
        || ms_de(&viejo.valor) != 0 || leer(3, &v, 8) != -11)
        return 366; /* desarmar no limpio las pendientes */
    poner_ms(&nuevo.valor, 10);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || dormir_ms(30) != 0 || poll_listo(3) != 1)
        return 366; /* vencimiento para rearmar malo */
    poner_ms(&nuevo.valor, 60000);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || leer(3, &v, 8) != -11 || poll_listo(3) != 0
        || consultar(3, &actual) != 0
        || ms_de(&actual.valor) < 59000)
        return 366; /* rearmar no limpio las pendientes */
    poner_ms(&nuevo.valor, 0);
    if (armar(3, 0, &nuevo, (struct itimerspec_ *)0) != 0
        || cerrar(3) != 0)
        return 366; /* limpieza final mala */
    (void)n;

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 367; /* write final a stdout malo */

    return 110;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 372 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $372, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
