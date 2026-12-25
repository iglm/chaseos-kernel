/* Limites de recursos estilo Linux (M-572): undecima
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras la pila de M-548, la entrada
 * syscall de M-549, el TLS de M-552, el mmap anonimo de
 * M-555, el futex de M-557, las llamadas chicas de
 * M-562, getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570 y la
 * afinidad de CPU de M-571. Es la consulta con la que
 * glibc y el runtime Go miran pila y descriptores al
 * arrancar: getrlimit (97), setrlimit (160) y
 * prlimit64 (302). struct rlimit: dos unsigned long,
 * blando (rlim_cur) y duro (rlim_max), 16 bytes.
 * Honestidad declarada: los valores de nacimiento dicen
 * la verdad de hoy y no se finge capacidad que no
 * existe: DATA (2), RSS (5) y AS (9) la ventana de
 * usuario de 511 paginas (2093056 bytes); STACK (3) la
 * pagina de pila inicial (4096); NOFILE (7) la tabla
 * de 16 descriptores de consola (fd 0..15, M-575);
 * NPROC (6) los 8
 * huecos de proceso; cero en CORE (4), MEMLOCK (8),
 * LOCKS (10), SIGPENDING (11), MSGQUEUE (12), NICE
 * (13), RTPRIO (14) y RTTIME (15) porque esa capacidad
 * no existe todavia; infinito (RLIM_INFINITY, todos
 * los bits en 1) en CPU (0) y FSIZE (1) porque nadie
 * los frena todavia. Los limites se guardan por
 * proceso y se releen exactos, pero todavia no se
 * aplican como freno en mmap/write/clone, declarado:
 * bajar STACK no encoge la pila ni subir NOFILE crea
 * descriptores. Recurso mayor que 15 da -22 EINVAL,
 * puntero fuera del rango propio da -14 EFAULT sin
 * parciales y blando mayor que duro da -22 sin cambiar
 * nada, como Linux; como uid es 0 declarado, subir el
 * duro se permite como a root y queda guardado.
 * prlimit64 acepta pid 0 o el propio, otro pid da -3
 * ESRCH declarado, nuevo nulo solo consulta, viejo
 * nulo solo fija, ambos nulos devuelven 0 y el viejo
 * entregado es el de antes del cambio, como Linux.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: los 16 valores de nacimiento
 * exactos, recurso malo y puntero malo con centinela,
 * fijar NOFILE y STACK y releerlos exactos, blando
 * mayor que duro rechazado sin cambiar nada, prlimit64
 * con pid 0 y propio entregando el viejo de antes,
 * pid ajeno -3, recurso malo -22, punteros malos en
 * cada sentido sin tocar el bueno ni fijar, nulos,
 * vuelta a los valores honestos, write(1) vivo y sale
 * 101 por exit_group solo si todo verifico, con un
 * codigo de fallo distinto por comprobacion (220-241).
 * Limite honesto: limites guardados sin aplicar como
 * freno todavia; el runtime Go todavia no corre: le
 * falta clone/hilos de verdad y una arena mayor. */
static const char mensaje[] =
    "cargador: limites Linux getrlimit/setrlimit/"
    "prlimit64 verificado en anillo 3\n";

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

#define INF (~0UL)
#define VENTANA 2093056UL /* 511 paginas de usuario */

static unsigned long limite[2];
static unsigned long otro[2];

/* Valores de nacimiento honestos, blando y duro. */
static const unsigned long nacimiento[16][2] = {
    {INF, INF},         /* 0 CPU: nadie lo frena todavia */
    {INF, INF},         /* 1 FSIZE: nadie lo frena todavia */
    {VENTANA, VENTANA}, /* 2 DATA: la ventana entera */
    {4096, 4096},       /* 3 STACK: una pagina de pila */
    {0, 0},             /* 4 CORE: sin volcados todavia */
    {VENTANA, VENTANA}, /* 5 RSS: la ventana entera */
    {8, 8},             /* 6 NPROC: ocho huecos */
    {16, 16},           /* 7 NOFILE: tabla fd 0..15 */
    {0, 0},             /* 8 MEMLOCK: sin bloqueo todavia */
    {VENTANA, VENTANA}, /* 9 AS: la ventana entera */
    {0, 0},             /* 10 LOCKS: sin bloqueos todavia */
    {0, 0},             /* 11 SIGPENDING: sin senales todavia */
    {0, 0},             /* 12 MSGQUEUE: sin colas todavia */
    {0, 0},             /* 13 NICE: sin prioridades todavia */
    {0, 0},             /* 14 RTPRIO: sin tiempo real todavia */
    {0, 0},             /* 15 RTTIME: sin tiempo real todavia */
};

__attribute__((used)) long verificar(void)
{
    long pid = linux_syscall6(39, 0, 0, 0, 0, 0, 0);
    if (pid <= 0)
        return 220; /* getpid no dio un pid propio */

    /* Los 16 valores de nacimiento, exactos. */
    for (long recurso = 0; recurso < 16; recurso++) {
        limite[0] = 0xAAAAAAAAAAAAAAAAUL;
        limite[1] = 0xAAAAAAAAAAAAAAAAUL;
        if (linux_syscall6(97, recurso, (long)&limite[0],
                           0, 0, 0, 0) != 0)
            return 221; /* getrlimit no dio 0 */
        if (limite[0] != nacimiento[recurso][0]
            || limite[1] != nacimiento[recurso][1])
            return 221; /* valor de nacimiento no honesto */
    }

    /* Errores de getrlimit con centinela intacto. */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 16, (long)&limite[0],
                       0, 0, 0, 0) != -22)
        return 222; /* recurso 16 no dio -EINVAL */
    if (linux_syscall6(97, -1, (long)&limite[0],
                       0, 0, 0, 0) != -22)
        return 222; /* recurso -1 no dio -EINVAL */
    if (limite[0] != 0xAAAAAAAAAAAAAAAAUL
        || limite[1] != 0xAAAAAAAAAAAAAAAAUL)
        return 222; /* recurso malo toco el bufer */
    if (linux_syscall6(97, 7, 0x10, 0, 0, 0, 0) != -14)
        return 223; /* puntero malo no dio -EFAULT */
    if (linux_syscall6(97, 7, 0, 0, 0, 0, 0) != -14)
        return 223; /* puntero nulo no dio -EFAULT */
    if (limite[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 223; /* puntero malo toco el bufer bueno */

    /* Fijar NOFILE y STACK y releerlos exactos. */
    limite[0] = 64;
    limite[1] = 128;
    if (linux_syscall6(160, 7, (long)&limite[0],
                       0, 0, 0, 0) != 0)
        return 224; /* setrlimit NOFILE no dio 0 */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 64 || limite[1] != 128)
        return 224; /* NOFILE fijado no se releyo exacto */
    limite[0] = 2048;
    limite[1] = 4096;
    if (linux_syscall6(160, 3, (long)&limite[0],
                       0, 0, 0, 0) != 0)
        return 225; /* setrlimit STACK no dio 0 */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 3, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 2048 || limite[1] != 4096)
        return 225; /* STACK fijado no se releyo exacto */

    /* Rechazos de setrlimit sin cambiar lo guardado. */
    limite[0] = 129;
    limite[1] = 128;
    if (linux_syscall6(160, 7, (long)&limite[0],
                       0, 0, 0, 0) != -22)
        return 226; /* blando mayor que duro no dio -EINVAL */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 64 || limite[1] != 128)
        return 226; /* blando mayor cambio lo guardado */
    limite[0] = 1;
    limite[1] = 1;
    if (linux_syscall6(160, 16, (long)&limite[0],
                       0, 0, 0, 0) != -22)
        return 227; /* set recurso 16 no dio -EINVAL */
    if (linux_syscall6(160, 7, 0x10, 0, 0, 0, 0) != -14)
        return 228; /* set puntero malo no dio -EFAULT */
    if (linux_syscall6(160, 7, 0, 0, 0, 0, 0) != -14)
        return 228; /* set puntero nulo no dio -EFAULT */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 64 || limite[1] != 128)
        return 228; /* rechazo de set cambio lo guardado */

    /* prlimit64 pid 0: viejo de antes y cambio aplicado. */
    limite[0] = 32;
    limite[1] = 64;
    otro[0] = 0xAAAAAAAAAAAAAAAAUL;
    otro[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(302, 0, 7, (long)&limite[0],
                       (long)&otro[0], 0, 0) != 0)
        return 229; /* prlimit64 pid 0 no dio 0 */
    if (otro[0] != 64 || otro[1] != 128)
        return 229; /* viejo no es el de antes del cambio */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 32 || limite[1] != 64)
        return 229; /* prlimit64 no aplico el cambio */

    /* prlimit64 pid propio, solo consulta con nuevo nulo. */
    otro[0] = 0xAAAAAAAAAAAAAAAAUL;
    otro[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(302, pid, 7, 0, (long)&otro[0],
                       0, 0) != 0)
        return 230; /* prlimit64 consulta no dio 0 */
    if (otro[0] != 32 || otro[1] != 64)
        return 230; /* consulta no entrego lo guardado */

    /* prlimit64 solo fija con viejo nulo; ambos nulos 0. */
    limite[0] = 16;
    limite[1] = 32;
    if (linux_syscall6(302, pid, 7, (long)&limite[0],
                       0, 0, 0) != 0)
        return 231; /* prlimit64 solo fija no dio 0 */
    if (linux_syscall6(302, 0, 7, 0, 0, 0, 0) != 0)
        return 231; /* prlimit64 ambos nulos no dio 0 */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 16 || limite[1] != 32)
        return 231; /* solo fija no dejo 16/32 guardado */

    /* Errores de prlimit64 sin efectos. */
    limite[0] = 1;
    limite[1] = 1;
    otro[0] = 0xAAAAAAAAAAAAAAAAUL;
    otro[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(302, pid + 1000, 7, (long)&limite[0],
                       (long)&otro[0], 0, 0) != -3)
        return 232; /* pid ajeno no dio -ESRCH */
    if (otro[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 232; /* pid ajeno toco el viejo */
    if (linux_syscall6(302, 0, 16, (long)&limite[0],
                       (long)&otro[0], 0, 0) != -22)
        return 233; /* recurso 16 no dio -EINVAL */
    if (otro[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 233; /* recurso malo toco el viejo */
    limite[0] = 33;
    limite[1] = 32;
    if (linux_syscall6(302, 0, 7, (long)&limite[0],
                       (long)&otro[0], 0, 0) != -22)
        return 234; /* blando mayor no dio -EINVAL */
    if (otro[0] != 0xAAAAAAAAAAAAAAAAUL
        || otro[1] != 0xAAAAAAAAAAAAAAAAUL)
        return 234; /* blando mayor escribio el viejo */
    otro[0] = 0xAAAAAAAAAAAAAAAAUL;
    otro[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(302, 0, 7, 0x10, (long)&otro[0],
                       0, 0) != -14)
        return 235; /* nuevo malo no dio -EFAULT */
    if (otro[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 235; /* nuevo malo toco el viejo */
    limite[0] = 1;
    limite[1] = 1;
    if (linux_syscall6(302, 0, 7, (long)&limite[0],
                       0x10, 0, 0) != -14)
        return 236; /* viejo malo no dio -EFAULT */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 16 || limite[1] != 32)
        return 236; /* error de prlimit64 cambio lo guardado */

    /* Infinito fijado y releido, y vuelta a lo honesto. */
    limite[0] = INF;
    limite[1] = INF;
    if (linux_syscall6(160, 7, (long)&limite[0],
                       0, 0, 0, 0) != 0)
        return 237; /* setrlimit infinito no dio 0 */
    limite[0] = 0;
    limite[1] = 0;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != INF || limite[1] != INF)
        return 237; /* infinito no se releyo exacto */
    limite[0] = 16;
    limite[1] = 16;
    if (linux_syscall6(160, 7, (long)&limite[0],
                       0, 0, 0, 0) != 0)
        return 238; /* vuelta NOFILE honesto no dio 0 */
    limite[0] = 4096;
    limite[1] = 4096;
    if (linux_syscall6(160, 3, (long)&limite[0],
                       0, 0, 0, 0) != 0)
        return 239; /* vuelta STACK honesto no dio 0 */
    limite[0] = 0xAAAAAAAAAAAAAAAAUL;
    limite[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(97, 7, (long)&limite[0], 0, 0, 0, 0) != 0
        || limite[0] != 16 || limite[1] != 16)
        return 240; /* NOFILE de vuelta no es 16/16 */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 241; /* write(1) tras limites */

    return 101;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 243 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $243, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
