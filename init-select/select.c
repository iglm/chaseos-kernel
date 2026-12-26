/* select/pselect6 estilo Linux (M-586): decimonovena
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras la pila de M-548, la entrada
 * syscall de M-549, el TLS de M-552, el mmap anonimo de
 * M-555, el futex de M-557, las llamadas chicas de
 * M-562, getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572, las senales de M-573, madvise de M-574, los
 * descriptores de M-575, las tuberias de M-576, el
 * epoll de M-578, el eventfd de M-581 y el poll/ppoll
 * de M-583. Son select (23) y pselect6 (270) sobre la
 * tabla de 16 fds de M-575, reutilizando la misma
 * readiness real de epoll/poll: lectura lista es
 * tuberia con datos o sin escritores (EOF), eventfd
 * con contador mayor que 0 y fd epoll con alguna
 * vigilancia lista, con la consola de entrada nunca
 * lista (read sigue -38 declarado); escritura lista es
 * consola de salida, tuberia con espacio y eventfd
 * fuera del tope; excepcion lista es tuberia de
 * escritura sin lectores (el ERR de poll), y nada mas
 * da excepcion todavia. Cada fd_set es de 128 bytes
 * (1024 bits), los conjuntos nulos se permiten y al
 * volver cada conjunto no nulo queda sobrescrito solo
 * con los fds listos de ese tipo, con los bits por
 * encima de nfds ignorados y limpiados; el retorno es
 * el total de bits listos en los tres conjuntos.
 * nfds menor que 0 o mayor que 1024 (FD_SETSIZE) da
 * -22 EINVAL; nfds 0 con conjuntos nulos devuelve 0 y
 * con conjuntos no nulos los ignora sin tocarlos, como
 * Linux copia 0 bytes. Puntero malo de conjunto con
 * nfds mayor que 0 da -14 EFAULT sin escribir parcial,
 * porque todo se valida antes de tocar un byte. Un fd
 * invalido o cerrado dentro de nfds y puesto en algun
 * conjunto da -9 EBADF como Linux (a diferencia del
 * POLLNVAL de poll), tambien sin escribir parcial.
 * select valida el timeval si viene (16 bytes, sec
 * >= 0 y 0 <= usec < 1e6 o -22; puntero malo -14) y
 * no lo reescribe declarado; pselect6 valida el
 * timespec (nsec < 1e9) y la mascara como puntero a
 * struct { sigset_t *ss; size_t ss_len; } de x86_64:
 * ss_len 8 exacto o -22, punteros malos -14 y mascara
 * ignorada declarada, porque las senales se guardan
 * sin entregarse todavia (M-573). Sin listos devuelve
 * 0 con cualquier timeout: no hay bloqueo real
 * todavia, declarado igual que tuberias, epoll,
 * eventfd y poll, porque corre un solo programa y
 * nadie produciria el evento mientras espera. Este
 * programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso, write(1) vivo y
 * sale 109 por exit_group solo si todo verifico, con
 * un codigo de fallo distinto por comprobacion
 * (344-355, la serie siguiente a la de poll 332-343).
 * Limite honesto: sin bloqueo real en select/pselect6
 * (0 declarado sin listos), sin archivos ni sockets
 * todavia y el runtime Go todavia no corre: le falta
 * clone/hilos de verdad y una arena mayor; sin WiFi
 * real todavia. */
static const char mensaje[] =
    "cargador: select Linux select/pselect6 verificado "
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

#define EPOLLIN 0x1u
#define EPOLL_CTL_ADD 1L

/* fd_set de Linux: 1024 bits en 16 palabras de 64. */
typedef unsigned long long conjunto[16];

struct plazo {
    long sec;
    long sub; /* usec en select, nsec en pselect6 */
};

/* Mascara de pselect6 en x86_64: puntero a esta
 * struct, no la mascara suelta con tamano de ppoll. */
struct mascara_pselect {
    void *ss;
    unsigned long ss_len;
};

static conjunto lectura, escritura, excepcion;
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

static long select_(long nfds, conjunto *r, conjunto *w,
                    conjunto *e, struct plazo *plazo)
{
    return linux_syscall6(23, nfds, (long)r, (long)w, (long)e,
                          (long)plazo, 0);
}

static long pselect6_(long nfds, conjunto *r, conjunto *w,
                      conjunto *e, struct plazo *plazo,
                      struct mascara_pselect *masc)
{
    return linux_syscall6(270, nfds, (long)r, (long)w, (long)e,
                          (long)plazo, (long)masc);
}

static void limpiar(conjunto *c)
{
    long i;
    for (i = 0; i < 16; i++)
        (*c)[i] = 0;
}

static void llenar_basura(conjunto *c)
{
    long i;
    for (i = 0; i < 16; i++)
        (*c)[i] = 0xA5A5A5A5A5A5A5A5ULL;
}

static void poner(conjunto *c, long fd)
{
    (*c)[fd / 64] |= 1ULL << (fd % 64);
}

static long tiene(conjunto *c, long fd)
{
    return ((*c)[fd / 64] >> (fd % 64)) & 1ULL;
}

static long bits(conjunto *c)
{
    long i, n = 0;
    for (i = 0; i < 16; i++) {
        unsigned long long w = (*c)[i];
        while (w) {
            n += (long)(w & 1ULL);
            w >>= 1;
        }
    }
    return n;
}

static long intacto_basura(conjunto *c)
{
    long i;
    for (i = 0; i < 16; i++)
        if ((*c)[i] != 0xA5A5A5A5A5A5A5A5ULL)
            return 0;
    return 1;
}

__attribute__((used)) long verificar(void)
{
    struct {
        unsigned eventos;
        unsigned long long data;
    } __attribute__((packed)) ev;
    struct plazo plazo;
    struct mascara_pselect masc;
    unsigned long long v;
    int tuberia[2];
    long n;

    /* Consola: entrada nunca lista para leer, salida y
     * error listos para escribir y no para leer,
     * excepcion de nadie, conteo total de bits. Bits
     * por encima de nfds se ignoran y se limpian,
     * tambien en palabras altas del conjunto. */
    limpiar(&lectura);
    limpiar(&escritura);
    limpiar(&excepcion);
    poner(&lectura, 0);
    poner(&lectura, 1);
    poner(&lectura, 2);
    poner(&lectura, 10); /* por encima de nfds: ignorado */
    lectura[15] = ~0ULL; /* basura alta: debe limpiarse */
    poner(&escritura, 0);
    poner(&escritura, 1);
    poner(&escritura, 2);
    poner(&excepcion, 1);
    n = select_(3, &lectura, &escritura, &excepcion,
                (struct plazo *)0);
    if (n != 2 || bits(&lectura) != 0 || bits(&excepcion) != 0
        || bits(&escritura) != 2 || !tiene(&escritura, 1)
        || !tiene(&escritura, 2) || tiene(&escritura, 0))
        return 344; /* select de consola malo */

    /* fd invalido o cerrado dentro de nfds y puesto en
     * algun conjunto da -9 EBADF como Linux, sin
     * escribir parcial en ningun conjunto. */
    limpiar(&escritura);
    poner(&escritura, 15); /* cerrado: tabla de 16 fds */
    llenar_basura(&excepcion);
    if (select_(16, (conjunto *)0, &escritura, &excepcion,
                (struct plazo *)0) != -9
        || !intacto_basura(&excepcion))
        return 345; /* EBADF de fd cerrado malo */
    limpiar(&lectura);
    poner(&lectura, 100);
    llenar_basura(&excepcion);
    if (select_(101, &lectura, (conjunto *)0, &excepcion,
                (struct plazo *)0) != -9
        || !intacto_basura(&excepcion))
        return 345; /* EBADF de fd lejano malo */

    /* nfds fuera de rango -22; nfds 0 con nulos 0;
     * timeval validado (rango o -22, puntero o -14) y
     * no reescrito; conjunto malo con nfds mayor que 0
     * -14 sin tocar el conjunto bueno. */
    if (select_(-1, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, (struct plazo *)0) != -22
        || select_(1025, (conjunto *)0, (conjunto *)0,
                   (conjunto *)0, (struct plazo *)0) != -22
        || select_(0, (conjunto *)0, (conjunto *)0,
                   (conjunto *)0, (struct plazo *)0) != 0)
        return 346; /* nfds fuera o cero malo */
    plazo.sec = 0;
    plazo.sub = 0;
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, &plazo) != 0
        || plazo.sec != 0 || plazo.sub != 0)
        return 346; /* nfds 0 con timeval cero malo */
    plazo.sec = 5;
    plazo.sub = 999999;
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, &plazo) != 0
        || plazo.sec != 5 || plazo.sub != 999999)
        return 346; /* timeval reescrito o rechazado */
    plazo.sec = 0;
    plazo.sub = 1000000;
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, &plazo) != -22)
        return 346; /* usec fuera no dio -EINVAL */
    plazo.sec = -1;
    plazo.sub = 0;
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, &plazo) != -22)
        return 346; /* sec negativo no dio -EINVAL */
    plazo.sec = 0;
    plazo.sub = -1;
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, &plazo) != -22)
        return 346; /* usec negativo no dio -EINVAL */
    if (select_(0, (conjunto *)0, (conjunto *)0,
                (conjunto *)0, (struct plazo *)0x1000) != -14)
        return 346; /* timeval malo no dio -EFAULT */
    llenar_basura(&escritura);
    if (select_(3, (conjunto *)0x1000, &escritura,
                (conjunto *)0, (struct plazo *)0) != -14
        || !intacto_basura(&escritura))
        return 346; /* conjunto malo sin -EFAULT limpio */
    if (select_(3, (conjunto *)0, (conjunto *)0,
                (conjunto *)0x1000, (struct plazo *)0) != -14)
        return 346; /* excepcion mala no dio -EFAULT */

    /* Tuberia: vacia con escritores no lista para leer
     * ni con timeout largo (sin bloqueo real
     * declarado), escritura con espacio lista, con
     * datos lectura lista y excepcion no. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4)
        return 347; /* pipe no dio 3/4 */
    limpiar(&lectura);
    limpiar(&escritura);
    poner(&lectura, 3);
    poner(&escritura, 4);
    plazo.sec = 5;
    plazo.sub = 0;
    n = select_(5, &lectura, &escritura, (conjunto *)0, &plazo);
    if (n != 1 || bits(&lectura) != 0 || !tiene(&escritura, 4))
        return 347; /* tuberia vacia lista mal */
    limpiar(&lectura);
    poner(&lectura, 3);
    if (select_(4, &lectura, (conjunto *)0, (conjunto *)0,
                (struct plazo *)0) != 0
        || bits(&lectura) != 0)
        return 347; /* sin plazo bloqueo o listo falso */
    if (escribir(4, "hola", 4) != 4)
        return 347; /* write a tuberia malo */
    limpiar(&lectura);
    limpiar(&excepcion);
    poner(&lectura, 3);
    poner(&excepcion, 3);
    n = select_(4, &lectura, (conjunto *)0, &excepcion,
                (struct plazo *)0);
    if (n != 1 || !tiene(&lectura, 3) || bits(&excepcion) != 0)
        return 347; /* lectura con datos mala */
    if (leer(3, bufer, 4) != 4 || bufer[0] != 'h'
        || bufer[3] != 'a')
        return 347; /* drenado de tuberia malo */

    /* EOF: sin escritores la lectura sale lista (el
     * HUP de poll) y la excepcion no. */
    if (cerrar(4) != 0)
        return 348; /* cerrar escritor malo */
    limpiar(&lectura);
    limpiar(&excepcion);
    poner(&lectura, 3);
    poner(&excepcion, 3);
    n = select_(4, &lectura, (conjunto *)0, &excepcion,
                (struct plazo *)0);
    if (n != 1 || !tiene(&lectura, 3) || bits(&excepcion) != 0)
        return 348; /* EOF no salio listo para leer */
    if (cerrar(3) != 0)
        return 348; /* cerrar lector malo */

    /* Excepcion: escritura sin lectores sale en
     * excepcion (el ERR de poll) y no en escritura. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4
        || cerrar(3) != 0)
        return 349; /* segunda tuberia mala */
    limpiar(&escritura);
    limpiar(&excepcion);
    poner(&escritura, 4);
    poner(&excepcion, 4);
    n = select_(5, (conjunto *)0, &escritura, &excepcion,
                (struct plazo *)0);
    if (n != 1 || bits(&escritura) != 0 || !tiene(&excepcion, 4))
        return 349; /* excepcion sin lectores mala */
    if (cerrar(4) != 0)
        return 349; /* cerrar escritor huerfano malo */

    /* eventfd: escritura lista con contador 0, lectura
     * mas escritura con contador mayor que 0, y de
     * vuelta tras drenar. */
    if (linux_syscall6(290, 0, 0, 0, 0, 0, 0) != 3)
        return 350; /* eventfd2 no dio el fd 3 */
    limpiar(&lectura);
    limpiar(&escritura);
    poner(&lectura, 3);
    poner(&escritura, 3);
    n = select_(4, &lectura, &escritura, (conjunto *)0,
                (struct plazo *)0);
    if (n != 1 || bits(&lectura) != 0 || !tiene(&escritura, 3))
        return 350; /* eventfd en 0 listo mal */
    v = 3;
    if (escribir(3, &v, 8) != 8)
        return 350; /* sumar a eventfd malo */
    limpiar(&lectura);
    limpiar(&escritura);
    poner(&lectura, 3);
    poner(&escritura, 3);
    n = select_(4, &lectura, &escritura, (conjunto *)0,
                (struct plazo *)0);
    if (n != 2 || !tiene(&lectura, 3) || !tiene(&escritura, 3))
        return 350; /* eventfd con contador listo mal */
    if (leer(3, &v, 8) != 8 || v != 3)
        return 350; /* drenar eventfd malo */
    limpiar(&lectura);
    poner(&lectura, 3);
    if (select_(4, &lectura, (conjunto *)0, (conjunto *)0,
                (struct plazo *)0) != 0
        || bits(&lectura) != 0)
        return 350; /* eventfd drenado listo mal */

    /* Un fd epoll es lectura lista solo si alguna
     * vigilancia esta lista; escritura nunca. */
    if (linux_syscall6(291, 0, 0, 0, 0, 0, 0) != 4)
        return 351; /* epoll_create1 no dio el fd 4 */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 5 || tuberia[1] != 6)
        return 351; /* tuberia vigilada no dio 5/6 */
    ev.eventos = EPOLLIN;
    ev.data = 0x586ULL;
    if (linux_syscall6(233, 4, EPOLL_CTL_ADD, 5, (long)&ev,
                       0, 0) != 0)
        return 351; /* ADD de la tuberia malo */
    limpiar(&lectura);
    limpiar(&escritura);
    poner(&lectura, 4);
    poner(&escritura, 4);
    n = select_(5, &lectura, &escritura, (conjunto *)0,
                (struct plazo *)0);
    if (n != 0 || bits(&lectura) != 0 || bits(&escritura) != 0)
        return 351; /* epoll sin listos dio listo */
    if (escribir(6, "x", 1) != 1)
        return 351; /* write a tuberia vigilada malo */
    limpiar(&lectura);
    poner(&lectura, 4);
    n = select_(5, &lectura, (conjunto *)0, (conjunto *)0,
                (struct plazo *)0);
    if (n != 1 || !tiene(&lectura, 4))
        return 351; /* epoll con listo no dio lectura */
    if (leer(5, bufer, 1) != 1 || bufer[0] != 'x')
        return 351; /* drenado vigilado malo */
    limpiar(&lectura);
    poner(&lectura, 4);
    if (select_(5, &lectura, (conjunto *)0, (conjunto *)0,
                (struct plazo *)0) != 0
        || bits(&lectura) != 0)
        return 351; /* epoll drenado siguio listo */
    if (cerrar(5) != 0 || cerrar(6) != 0 || cerrar(4) != 0
        || cerrar(3) != 0)
        return 351; /* limpieza epoll/eventfd mala */

    /* pselect6: timespec y mascara struct {ss, ss_len}
     * validados e ignorados declarados; errores
     * exactos sin tocar los conjuntos. */
    limpiar(&escritura);
    poner(&escritura, 1);
    plazo.sec = 0;
    plazo.sub = 0;
    masc.ss = &mascara;
    masc.ss_len = 8;
    n = pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, &plazo, &masc);
    if (n != 1 || !tiene(&escritura, 1))
        return 352; /* pselect6 con mascara buena malo */
    limpiar(&escritura);
    poner(&escritura, 1);
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0,
                  (struct mascara_pselect *)0) != 1
        || !tiene(&escritura, 1))
        return 352; /* pselect6 sin mascara malo */
    masc.ss = (void *)0;
    masc.ss_len = 8;
    limpiar(&escritura);
    poner(&escritura, 1);
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0, &masc) != 1
        || !tiene(&escritura, 1))
        return 352; /* pselect6 con ss nulo malo */
    masc.ss = &mascara;
    masc.ss_len = 7;
    llenar_basura(&escritura);
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0, &masc) != -22
        || !intacto_basura(&escritura))
        return 352; /* ss_len malo no dio -EINVAL limpio */
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0,
                  (struct mascara_pselect *)0x1000) != -14)
        return 352; /* struct mascara mala no dio -EFAULT */
    masc.ss = (void *)0x1000;
    masc.ss_len = 8;
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0, &masc) != -14)
        return 352; /* ss malo no dio -EFAULT */
    plazo.sec = 0;
    plazo.sub = 1000000000L;
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, &plazo,
                  (struct mascara_pselect *)0) != -22)
        return 352; /* nsec fuera no dio -EINVAL */
    plazo.sec = -1;
    plazo.sub = 0;
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, &plazo,
                  (struct mascara_pselect *)0) != -22)
        return 352; /* sec negativo no dio -EINVAL */
    if (pselect6_(2, (conjunto *)0, &escritura,
                  (conjunto *)0, (struct plazo *)0x1000,
                  (struct mascara_pselect *)0) != -14)
        return 352; /* timespec malo no dio -EFAULT */

    /* Conteo total entre los tres conjuntos: lectura
     * de tuberia con datos, escritura de consola y de
     * tuberia, excepcion de nadie. */
    if (linux_syscall6(22, (long)tuberia, 0, 0, 0, 0, 0) != 0
        || tuberia[0] != 3 || tuberia[1] != 4
        || escribir(4, "y", 1) != 1)
        return 353; /* tuberia para conteo mala */
    limpiar(&lectura);
    limpiar(&escritura);
    limpiar(&excepcion);
    poner(&lectura, 3);
    poner(&escritura, 1);
    poner(&escritura, 4);
    poner(&excepcion, 1);
    poner(&excepcion, 3);
    n = select_(5, &lectura, &escritura, &excepcion,
                (struct plazo *)0);
    if (n != 3 || !tiene(&lectura, 3) || !tiene(&escritura, 1)
        || !tiene(&escritura, 4) || bits(&excepcion) != 0)
        return 353; /* conteo entre conjuntos malo */
    if (cerrar(3) != 0 || cerrar(4) != 0)
        return 353; /* limpieza de conteo mala */

    /* nfds 0 ignora los conjuntos sin tocarlos, como
     * Linux copia 0 bytes; tras los errores el select
     * sigue vivo. */
    llenar_basura(&lectura);
    if (select_(0, &lectura, (conjunto *)0x1000,
                (conjunto *)0, (struct plazo *)0) != 0
        || !intacto_basura(&lectura))
        return 354; /* nfds 0 toco o fallo en conjuntos */
    limpiar(&escritura);
    poner(&escritura, 1);
    if (select_(2, (conjunto *)0, &escritura, (conjunto *)0,
                (struct plazo *)0) != 1
        || !tiene(&escritura, 1))
        return 354; /* select no sobrevivio a los errores */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 355; /* write final a stdout malo */

    return 109;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 360 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $360, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
