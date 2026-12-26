/* readv/writev estilo Linux (M-590): vigesima primera
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras la pila de M-548, la entrada
 * syscall de M-549, el TLS de M-552, el mmap anonimo de
 * M-555, el futex de M-557, las llamadas chicas de
 * M-562, getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la afinidad
 * de CPU de M-571, los limites de recursos de M-572,
 * las senales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberias de M-576, el
 * epoll de M-578, el eventfd de M-581, el poll/ppoll
 * de M-583, el select/pselect6 de M-586 y el timerfd
 * de M-588. Son readv (19) y writev (20) con vectores
 * iovec {base, longitud} de 16 bytes sobre la tabla de
 * 16 fds de M-575: consola, tuberias, eventfd, timerfd
 * y fd epoll. IOV_MAX declarado de 64 vectores por
 * llamada (Linux admite 1024): iovcnt negativo o mayor
 * de 64 da -22, arreglo malo -14, suma de longitudes
 * con desbordamiento o mayor que SSIZE_MAX -22, todo
 * validado antes de tocar nada y sin efectos parciales;
 * el fd malo manda primero con -9. Solo se valida de
 * cada segmento la parte que se transfiere: un segmento
 * malo mas alla de lo transferido no estorba y uno malo
 * dentro da -14 sin consumir ni copiar nada; segmentos
 * de longitud 0 se saltan tambien con base nula.
 * Tuberia: readv reparte en orden y devuelve lo leido,
 * vacia sin escritores 0 EOF y con escritores -11
 * EAGAIN declarado sin bloqueo real todavia; writev
 * junta en orden, parcial si no cabe, llena -11 sin
 * copiar y sin lectores -32 EPIPE declarado sin
 * SIGPIPE entregada todavia, tambien con total 0.
 * eventfd/timerfd: total menor de 8 da -22 como read,
 * sin valor -11 declarado y con valor los 8 bytes se
 * reparten o se juntan entre segmentos consumiendo o
 * sumando una sola vez; writev a timerfd -22 tambien
 * con total 0. Consola: writev a stdout/stderr con el
 * tope declarado de 8192 bytes por llamada que write,
 * readv a stdin -38 ENOSYS declarado con total mayor
 * que 0 y 0 con total 0, extremos cruzados y fd epoll
 * -9 como read/write. Este programa, desde anillo 3 y
 * con la instruccion syscall real, verifica todo eso,
 * writev(1) vivo y sale 111 por exit_group solo si
 * todo verifico, con un codigo de fallo distinto por
 * comprobacion (368-377, la serie siguiente a la de
 * timerfd 356-367). Limite honesto: IOV_MAX declarado
 * de 64 y no los 1024 de Linux, sin bloqueo real (-11
 * declarado), sin SIGPIPE entregada, sin archivos ni
 * sockets todavia y el runtime Go todavia no corre: le
 * falta clone/hilos de verdad y una arena mayor; sin
 * WiFi real todavia. */
static const char mensaje[] =
    "cargador: iovec Linux readv/writev verificado "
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

struct iovec_ {
    void *base;
    unsigned long longitud;
};

struct timespec_ {
    long sec;
    long nsec;
};

struct itimerspec_ {
    struct timespec_ intervalo;
    struct timespec_ valor;
};

static char bufer[64];
static char destino[4200];
static char patron[4200];
static char grande[8300];
static struct iovec_ vec[64];
static int extremos[2];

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

static long readv_(long fd, struct iovec_ *v, long n)
{
    return linux_syscall6(19, fd, (long)v, n, 0, 0, 0);
}

static long writev_(long fd, struct iovec_ *v, long n)
{
    return linux_syscall6(20, fd, (long)v, n, 0, 0, 0);
}

static void poner(long i, void *base, unsigned long longitud)
{
    vec[i].base = base;
    vec[i].longitud = longitud;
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
    struct itimerspec_ nuevo;
    struct timespec_ plazo;
    unsigned long long v;
    long i, n;

    /* Validacion de vectores: fd malo manda primero,
     * iovcnt negativo o sobre IOV_MAX declarado 64 da
     * -22, arreglo malo -14, suma desbordada o mayor
     * que SSIZE_MAX -22, todo sin efectos; iovcnt 0 con
     * nulo y 64 segmentos de longitud 0 dan 0. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4)
        return 368; /* pipe no dio los fd 3 y 4 */
    poner(0, bufer, 4);
    if (readv_(15, vec, 65) != -9 || writev_(15, (struct iovec_ *)1, 1) != -9
        || readv_(3, vec, -1) != -22 || writev_(4, vec, 65) != -22
        || readv_(3, (struct iovec_ *)1, 1) != -14
        || writev_(4, (struct iovec_ *)0, 1) != -14)
        return 368; /* fd/iovcnt/arreglo malos sin su errno */
    if (readv_(3, (struct iovec_ *)0, 0) != 0
        || writev_(4, (struct iovec_ *)0, 0) != 0)
        return 368; /* iovcnt 0 con nulo no dio 0 */
    poner(0, bufer, ~0UL);
    poner(1, bufer, 2);
    if (writev_(4, vec, 2) != -22 || readv_(3, vec, 2) != -22)
        return 368; /* suma desbordada no dio -EINVAL */
    poner(0, bufer, 0x8000000000000000UL);
    if (writev_(4, vec, 1) != -22)
        return 368; /* suma mayor que SSIZE_MAX no dio -EINVAL */
    for (i = 0; i < 64; i++)
        poner(i, (void *)0, 0);
    if (writev_(4, vec, 64) != 0 || readv_(3, vec, 64) != 0)
        return 368; /* 64 segmentos vacios no dieron 0 */
    if (leer(3, bufer, 1) != -11)
        return 368; /* los errores dejaron algo en la tuberia */

    /* Orden y reparto en tuberia, parcial de lectura,
     * segmento malo mas alla de lo transferido sin
     * estorbar y segmento malo dentro con -14 sin
     * consumir ni copiar nada. */
    poner(0, (void *)"hola ", 5);
    poner(1, (void *)"mundo", 5);
    poner(2, (void *)0, 0);
    poner(3, (void *)"!", 1);
    if (writev_(4, vec, 4) != 11)
        return 369; /* writev de 11 bytes malo */
    poner(0, destino, 4);
    poner(1, destino + 10, 1);
    poner(2, destino + 20, 10);
    if (readv_(3, vec, 3) != 11
        || !igual(destino, "hola", 4) || destino[10] != ' '
        || !igual(destino + 20, "mundo!", 6))
        return 369; /* readv no repartio en orden */
    if (escribir(4, "abcdef", 6) != 6)
        return 369; /* write previo al parcial malo */
    poner(0, destino, 2);
    poner(1, destino + 10, 1);
    if (readv_(3, vec, 2) != 3 || !igual(destino, "ab", 2)
        || destino[10] != 'c' || leer(3, bufer, 3) != 3
        || !igual(bufer, "def", 3))
        return 369; /* parcial de lectura malo */
    if (escribir(4, "xyz", 3) != 3)
        return 369; /* write previo al segmento lejano malo */
    poner(0, destino, 3);
    poner(1, (void *)1, 10);
    if (readv_(3, vec, 2) != 3 || !igual(destino, "xyz", 3))
        return 369; /* segmento malo lejano estorbo en readv */
    poner(0, (void *)"AB", 2);
    poner(1, (void *)1, 2);
    if (writev_(4, vec, 2) != -14 || leer(3, bufer, 1) != -11)
        return 369; /* writev malo copio parcial */
    if (escribir(4, "pq", 2) != 2)
        return 369; /* write previo al readv malo malo */
    poner(0, destino, 1);
    poner(1, (void *)1, 1);
    if (readv_(3, vec, 2) != -14 || leer(3, bufer, 2) != 2
        || !igual(bufer, "pq", 2))
        return 369; /* readv malo consumio parcial */
    poner(0, destino, 4);
    if (readv_(3, vec, 1) != -11)
        return 369; /* vacia con escritores no dio -EAGAIN */

    /* Cruce del bufer circular: cabeza movida y un
     * writev/readv que da la vuelta al final. */
    for (i = 0; i < 4000; i++)
        patron[i] = (char)(i % 251);
    poner(0, patron, 2000);
    poner(1, patron + 2000, 2000);
    if (writev_(4, vec, 2) != 4000 || leer(3, destino, 4000) != 4000
        || !igual(destino, patron, 4000))
        return 370; /* llenado para mover la cabeza malo */
    for (i = 0; i < 200; i++)
        patron[i] = (char)(200 - i);
    poner(0, patron, 100);
    poner(1, patron + 100, 100);
    if (writev_(4, vec, 2) != 200)
        return 370; /* writev cruzando el circular malo */
    poner(0, destino, 150);
    poner(1, destino + 1000, 50);
    if (readv_(3, vec, 2) != 200 || !igual(destino, patron, 150)
        || !igual(destino + 1000, patron + 150, 50))
        return 370; /* readv cruzando el circular malo */

    /* Tuberia llena -11 sin copiar, parcial al liberar
     * sitio, EPIPE sin lectores tambien con total 0 y
     * EOF al cerrar el escritor. */
    for (i = 0; i < 4096; i++)
        patron[i] = (char)(i % 253);
    poner(0, patron, 2048);
    poner(1, patron + 2048, 2048);
    if (writev_(4, vec, 2) != 4096)
        return 371; /* llenado completo malo */
    poner(0, (void *)"Z", 1);
    if (writev_(4, vec, 1) != -11)
        return 371; /* llena no dio -EAGAIN */
    if (leer(3, destino, 10) != 10)
        return 371; /* liberar sitio malo */
    poner(0, grande, 20);
    for (i = 0; i < 20; i++)
        grande[i] = 'q';
    if (writev_(4, vec, 1) != 10)
        return 371; /* parcial al llenar no dio 10 */
    n = 0;
    while ((i = leer(3, destino, 4096)) > 0)
        n += i;
    if (n != 4096 || i != -11)
        return 371; /* drenado completo malo */
    if (cerrar(3) != 0)
        return 371; /* cerrar lector malo */
    poner(0, (void *)"sin lector", 10);
    if (writev_(4, vec, 1) != -32)
        return 371; /* sin lectores no dio -EPIPE */
    poner(0, (void *)0, 0);
    if (writev_(4, vec, 1) != -32 || cerrar(4) != 0)
        return 371; /* EPIPE con total 0 o cerrar escritor malo */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || escribir(4, "fin", 3) != 3 || cerrar(4) != 0)
        return 371; /* tuberia para EOF mala */
    poner(0, destino, 2);
    poner(1, destino + 10, 2);
    if (readv_(3, vec, 2) != 3 || !igual(destino, "fi", 2)
        || destino[10] != 'n' || readv_(3, vec, 2) != 0
        || cerrar(3) != 0)
        return 371; /* EOF por readv malo */

    /* Consola: writev a stdout y stderr, extremos
     * cruzados -9, stdin -38 con total mayor que 0 y 0
     * con total 0, segmento malo dentro -14 y tope
     * declarado de 8192 por llamada. */
    poner(0, (void *)"vec-consola ", 12);
    poner(1, (void *)"stdout\n", 7);
    if (writev_(1, vec, 2) != 19)
        return 372; /* writev a stdout malo */
    poner(0, (void *)"vec-consola stderr\n", 19);
    if (writev_(2, vec, 1) != 19)
        return 372; /* writev a stderr malo */
    poner(0, destino, 4);
    if (writev_(0, vec, 1) != -9 || readv_(1, vec, 1) != -9
        || readv_(0, vec, 1) != -38)
        return 372; /* consola cruzada o stdin sin su errno */
    poner(0, (void *)0, 0);
    if (readv_(0, vec, 1) != 0 || writev_(1, vec, 1) != 0)
        return 372; /* total 0 en consola no dio 0 */
    poner(0, (void *)"no debe salir ", 14);
    poner(1, (void *)1, 4);
    if (writev_(1, vec, 2) != -14)
        return 372; /* segmento malo en consola no dio -EFAULT */
    for (i = 0; i < 8300; i++)
        grande[i] = 1; /* no imprimible: no ensucia el registro */
    poner(0, grande, 8300);
    if (writev_(1, vec, 1) != 8192)
        return 372; /* tope de consola no dio 8192 */

    /* eventfd: total menor de 8 da -22 sin sumar, los
     * 8 bytes se juntan y se reparten entre segmentos
     * una sola vez, segmento malo -14 sin sumar, valor
     * UINT64_MAX -22 y desborde -11 sin sumar parcial;
     * semaforo decrementa de a 1 por readv. */
    if (linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 3)
        return 373; /* eventfd2 no dio el fd 3 */
    poner(0, (void *)"abc", 3);
    poner(1, (void *)"defg", 4);
    if (writev_(3, vec, 2) != -22 || readv_(3, vec, 2) != -22)
        return 373; /* total menor de 8 no dio -EINVAL */
    v = 0x1122334455667788ULL;
    poner(0, &v, 3);
    poner(1, (char *)&v + 3, 5);
    poner(2, (void *)"XX", 2);
    if (writev_(3, vec, 3) != 8)
        return 373; /* writev eventfd no devolvio 8 */
    v = 0;
    poner(0, &v, 2);
    poner(1, (void *)0, 0);
    poner(2, (char *)&v + 2, 6);
    if (readv_(3, vec, 3) != 8 || v != 0x1122334455667788ULL)
        return 373; /* readv eventfd no repartio el contador */
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != -11)
        return 373; /* eventfd vacio no dio -EAGAIN */
    poner(0, &v, 4);
    poner(1, (void *)1, 4);
    if (writev_(3, vec, 2) != -14)
        return 373; /* segmento malo eventfd no dio -EFAULT */
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != -11)
        return 373; /* writev malo sumo parcial en eventfd */
    v = ~0ULL;
    poner(0, &v, 8);
    if (writev_(3, vec, 1) != -22)
        return 373; /* valor UINT64_MAX no dio -EINVAL */
    v = ~0ULL - 1;
    if (escribir(3, &v, 8) != 8)
        return 373; /* write al tope eventfd malo */
    v = 1;
    poner(0, &v, 8);
    if (writev_(3, vec, 1) != -11 || leer(3, &v, 8) != 8
        || v != ~0ULL - 1)
        return 373; /* desborde eventfd sumo parcial */
    if (cerrar(3) != 0
        || linux_syscall6(290, 3, 1, 0, 0, 0, 0) != 3)
        return 373; /* eventfd semaforo no dio el fd 3 */
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != 8 || v != 1
        || readv_(3, vec, 1) != 8 || v != 1 || cerrar(3) != 0)
        return 373; /* semaforo por readv malo */

    /* timerfd: writev -22 tambien con total 0, readv
     * menor de 8 -22, sin expiraciones -11, con
     * expiraciones los 8 bytes repartidos y segmento
     * malo -14 sin consumir. */
    if (linux_syscall6(283, 1, 0, 0, 0, 0, 0) != 3)
        return 374; /* timerfd_create no dio el fd 3 */
    poner(0, &v, 8);
    if (writev_(3, vec, 1) != -22)
        return 374; /* writev timerfd no dio -EINVAL */
    poner(0, (void *)0, 0);
    if (writev_(3, vec, 1) != -22)
        return 374; /* writev timerfd total 0 no dio -EINVAL */
    poner(0, &v, 7);
    if (readv_(3, vec, 1) != -22)
        return 374; /* readv timerfd menor de 8 no dio -EINVAL */
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != -11)
        return 374; /* timerfd desarmado no dio -EAGAIN */
    nuevo.intervalo.sec = 0;
    nuevo.intervalo.nsec = 0;
    nuevo.valor.sec = 0;
    nuevo.valor.nsec = 10000000L;
    plazo.sec = 0;
    plazo.nsec = 30000000L;
    if (linux_syscall6(286, 3, 0, (long)&nuevo, 0, 0, 0) != 0
        || linux_syscall6(35, (long)&plazo, 0, 0, 0, 0, 0) != 0)
        return 374; /* armar y dormir malo */
    v = 0;
    poner(0, &v, 5);
    poner(1, (char *)&v + 5, 3);
    if (readv_(3, vec, 2) != 8 || v != 1)
        return 374; /* readv timerfd no repartio expiraciones */
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != -11)
        return 374; /* timerfd consumido no dio -EAGAIN */
    if (linux_syscall6(286, 3, 0, (long)&nuevo, 0, 0, 0) != 0
        || linux_syscall6(35, (long)&plazo, 0, 0, 0, 0, 0) != 0)
        return 374; /* rearmar y dormir malo */
    poner(0, &v, 4);
    poner(1, (void *)1, 4);
    if (readv_(3, vec, 2) != -14)
        return 374; /* segmento malo timerfd no dio -EFAULT */
    v = 0;
    poner(0, &v, 8);
    if (readv_(3, vec, 1) != 8 || v != 1 || cerrar(3) != 0)
        return 374; /* readv malo consumio expiraciones */

    /* fd epoll -9 en ambas, tambien con total 0, y un
     * dup de tuberia comparte la descripcion por
     * writev/readv. */
    if (linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 3)
        return 375; /* epoll_create1 no dio el fd 3 */
    poner(0, destino, 4);
    if (readv_(3, vec, 1) != -9 || writev_(3, vec, 1) != -9)
        return 375; /* fd epoll no dio -EBADF */
    poner(0, (void *)0, 0);
    if (readv_(3, vec, 1) != -9 || writev_(3, vec, 1) != -9
        || cerrar(3) != 0)
        return 375; /* fd epoll total 0 no dio -EBADF */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4
        || linux_syscall6(32, 4, 0, 0, 0, 0, 0) != 5)
        return 375; /* tuberia y dup para compartir malos */
    poner(0, (void *)"por dup", 7);
    if (writev_(5, vec, 1) != 7)
        return 375; /* writev por dup malo */
    poner(0, destino, 7);
    if (readv_(3, vec, 1) != 7 || !igual(destino, "por dup", 7)
        || cerrar(3) != 0 || cerrar(4) != 0 || cerrar(5) != 0)
        return 375; /* readv tras dup o limpieza malos */

    /* 64 segmentos reales de 1 byte en ambas
     * direcciones, el IOV_MAX declarado entero. */
    if (linux_syscall6(22, (long)extremos, 0, 0, 0, 0, 0) != 0
        || extremos[0] != 3 || extremos[1] != 4)
        return 376; /* tuberia para 64 segmentos mala */
    for (i = 0; i < 64; i++) {
        patron[i] = (char)(i + 1);
        poner(i, patron + i, 1);
    }
    if (writev_(4, vec, 64) != 64)
        return 376; /* writev de 64 segmentos malo */
    for (i = 0; i < 64; i++)
        poner(i, destino + i * 2, 1);
    if (readv_(3, vec, 64) != 64)
        return 376; /* readv de 64 segmentos malo */
    for (i = 0; i < 64; i++)
        if (destino[i * 2] != (char)(i + 1))
            return 376; /* contenido de 64 segmentos malo */
    if (cerrar(3) != 0 || cerrar(4) != 0)
        return 376; /* limpieza de 64 segmentos mala */

    /* writev(1) vivo con el mensaje final en dos
     * segmentos. */
    poner(0, (void *)mensaje, 20);
    poner(1, (void *)mensaje + 20,
          (unsigned long)sizeof(mensaje) - 21);
    if (writev_(1, vec, 2) != (long)sizeof(mensaje) - 1)
        return 377; /* writev final a stdout malo */

    return 111;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 382 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $382, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
