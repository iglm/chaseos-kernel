/* mlock estilo Linux (M-607): trigesima tercera
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras brk de M-606. Son mlock
 * (149), munlock (150), mlockall (151), munlockall
 * (152) y mlock2 (325) sobre la arena anonima de
 * M-555, verificadas contra el Linux real medido
 * con syscall cruda. Honestidad declarada: aqui no
 * hay swap ni desalojo, una pagina tocada nunca
 * sale de RAM, asi que lo real y observable del
 * bloqueo es la poblacion (mlock sin ONFAULT trae
 * la pagina a RAM y mincore la cuenta residente
 * sin toque; MLOCK_ONFAULT bloquea sin poblar
 * hasta el primer toque), la marca de bloqueada
 * (MADV_DONTNEED y MADV_FREE sobre una bloqueada
 * dan -22 EINVAL sin tocar ninguna del rango,
 * tambien ONFAULT sin poblar, y los consejos de
 * patron valen) y el estado mlockall (CURRENT
 * bloquea y puebla lo ya mapeado con proteccion
 * sin fallar por una reserva PROT_NONE presente,
 * FUTURE hace nacer bloqueado y poblado todo mapeo
 * nuevo y todo crecimiento del monton brk salvo
 * ONFAULT, una reserva PROT_NONE bajo FUTURE se
 * bloquea y puebla al comprometerla con mprotect,
 * llamar mlockall sin FUTURE apaga el FUTURE
 * anterior y munlockall siempre devuelve 0,
 * desbloquea todo y apaga FUTURE, todo medido).
 * Semantica medida: la direccion se redondea hacia
 * abajo a pagina y la longitud hacia arriba con el
 * desplazamiento incluido, con la aritmetica
 * envolvente del Linux real (una longitud que al
 * redondear desborda a 0, como -1, vale como
 * longitud 0: exito tambien sin mapear, sin
 * bloquear nada); rango no mapeado, nulo, enorme o
 * cruzando a liberado -12 ENOMEM validando el
 * rango entero sin parcial; mlock sobre PROT_NONE
 * -12, munlock sobre PROT_NONE mapeada y sobre no
 * bloqueada vale 0; mlock2 solo acepta
 * MLOCK_ONFAULT (1) y otra bandera da -22 mandando
 * sobre la longitud 0; mlockall con banderas 0,
 * ONFAULT solo o bits fuera de 0x7 da -22.
 * mprotect conserva el bloqueo aunque pase por
 * PROT_NONE, munmap de una bloqueada vale y el
 * bloqueo muere con el mapeo (la pagina reusada
 * nace sin bloquear y no residente). Limites
 * honestos: solo paginas de la arena (la imagen da
 * -12 como rango no mapeado, declarado), sin
 * RLIMIT_MEMLOCK aplicado como freno (la capacidad
 * es la arena), sin estado por hilo ni por proceso
 * todavia, la arena sigue acotada tras la imagen y
 * el runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia. Este programa, desde
 * anillo 3 y con la instruccion syscall real,
 * verifica todo eso y sale 123 por exit_group solo
 * si todo verifico, con un codigo de fallo distinto
 * por comprobacion (487-495, la serie siguiente a
 * la de brk 478-486). */
static const char mensaje[] =
    "cargador: mlock Linux verificado en anillo 3\n";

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

#define PROT_NONE 0L
#define PROT_READ 1L
#define PROT_WRITE 2L
#define MAP_PRIVATE 0x02L
#define MAP_ANONYMOUS 0x20L
#define MAP_NORESERVE 0x4000L
#define PAGINA 4096L
#define ENORME ((long)0x4000000000000000L)

static unsigned char vec[16];

static long mmap_anon(long len, long prot)
{
    return linux_syscall6(9, 0, len, prot,
                          MAP_PRIVATE | MAP_ANONYMOUS
                              | MAP_NORESERVE,
                          -1, 0);
}

static long munmap_(long addr, long len)
{
    return linux_syscall6(11, addr, len, 0, 0, 0, 0);
}

static long mincore_(long addr, long len)
{
    vec[0] = 0xAA;
    vec[1] = 0xAA;
    if (linux_syscall6(27, addr, len, (long)vec, 0, 0, 0) != 0)
        return -1;
    if (len <= PAGINA)
        return vec[0];
    return vec[0] | (vec[1] << 8);
}

__attribute__((used)) long verificar(void)
{
    long p, q, inicio;
    volatile unsigned char *b;

    /* Basico: mlock puebla (mincore residente sin
     * toque), repetir vale, direccion no alineada
     * redondea a su pagina, longitud 0 vale tambien
     * sin mapear y munlock desbloquea. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || mincore_(p, 2 * PAGINA) != 0)
        return 487; /* mapeo nuevo ya residente */
    if (linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != 0
        || mincore_(p, 2 * PAGINA) != 1)
        return 487; /* mlock no poblo su pagina */
    if (linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(149, p + PAGINA + 100, 100, 0, 0, 0, 0) != 0
        || mincore_(p, 2 * PAGINA) != 0x101)
        return 487; /* repetir o no alineada malo */
    if (linux_syscall6(149, p, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(149, 0x10000, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(150, 0x10000, 0, 0, 0, 0, 0) != 0)
        return 487; /* longitud 0 mala */
    if (linux_syscall6(150, p, 2 * PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(150, p, PAGINA, 0, 0, 0, 0) != 0
        || munmap_(p, 2 * PAGINA) != 0)
        return 487; /* munlock malo */

    /* Errores: no mapeado, nulo, enorme o cruzando a
     * liberado -12 sin parcial (la pagina buena del
     * cruce no queda poblada); longitud -1 vale como
     * 0 sin bloquear nada, como el Linux real. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || munmap_(p + PAGINA, PAGINA) != 0)
        return 488; /* preparar guarda malo */
    if (linux_syscall6(149, 0x10000, PAGINA, 0, 0, 0, 0) != -12
        || linux_syscall6(149, 0, PAGINA, 0, 0, 0, 0) != -12
        || linux_syscall6(149, p, ENORME, 0, 0, 0, 0) != -12
        || linux_syscall6(149, p, 2 * PAGINA, 0, 0, 0, 0) != -12
        || mincore_(p, PAGINA) != 0)
        return 488; /* cruce con parcial o error malo */
    if (linux_syscall6(150, p, 2 * PAGINA, 0, 0, 0, 0) != -12
        || linux_syscall6(150, 0x10000, PAGINA, 0, 0, 0, 0) != -12
        || linux_syscall6(149, p, -1, 0, 0, 0, 0) != 0
        || linux_syscall6(150, p, -1, 0, 0, 0, 0) != 0
        || mincore_(p, PAGINA) != 0
        || linux_syscall6(149, p, -PAGINA, 0, 0, 0, 0) != -12)
        return 488; /* desborde de longitud malo */
    if (munmap_(p, PAGINA) != 0)
        return 488; /* liberar guarda malo */

    /* mlock2: ONFAULT bloquea sin poblar y aun asi
     * DONTNEED da -22; sin banderas puebla; bandera
     * desconocida -22 mandando sobre longitud 0. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA
        || linux_syscall6(325, p, PAGINA, 1, 0, 0, 0) != 0
        || mincore_(p, 2 * PAGINA) != 0)
        return 489; /* onfault poblo o fallo */
    b = (volatile unsigned char *)p;
    if (linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(325, p + PAGINA, PAGINA, 0, 0, 0, 0) != 0
        || mincore_(p, 2 * PAGINA) != 0x100)
        return 489; /* dontneed onfault o mlock2 plano malo */
    if (linux_syscall6(325, p, PAGINA, 2, 0, 0, 0) != -22
        || linux_syscall6(325, p, PAGINA, -1, 0, 0, 0) != -22
        || linux_syscall6(325, p, 0, 2, 0, 0, 0) != -22
        || linux_syscall6(325, 0x10000, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(325, 0x10000, PAGINA, 0, 0, 0, 0) != -12)
        return 489; /* banderas mlock2 malas */
    if (linux_syscall6(150, p, 2 * PAGINA, 0, 0, 0, 0) != 0
        || munmap_(p, 2 * PAGINA) != 0)
        return 489; /* limpiar mlock2 malo */

    /* PROT_NONE: mlock -12, munlock vale, y el
     * bloqueo sobrevive a mprotect por PROT_NONE
     * con el contenido intacto. */
    p = mmap_anon(PAGINA, PROT_NONE);
    if (p <= PAGINA
        || linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != -12
        || linux_syscall6(150, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(10, p, PAGINA, PROT_READ | PROT_WRITE,
                          0, 0, 0) != 0)
        return 490; /* prot_none malo */
    b = (volatile unsigned char *)p;
    b[0] = 0x5A;
    if (linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(10, p, PAGINA, PROT_NONE, 0, 0, 0) != 0
        || linux_syscall6(10, p, PAGINA, PROT_READ | PROT_WRITE,
                          0, 0, 0) != 0
        || b[0] != 0x5A
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22)
        return 490; /* bloqueo no sobrevivio a mprotect */
    if (linux_syscall6(150, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != 0
        || b[0] != 0 || munmap_(p, PAGINA) != 0)
        return 490; /* dontneed tras munlock malo */

    /* DONTNEED y FREE sobre bloqueada: -22 sin tocar
     * ninguna pagina del rango; munmap de bloqueada
     * vale y la pagina reusada nace sin bloquear. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 491; /* mapeo dontneed malo */
    b = (volatile unsigned char *)p;
    b[0] = 11;
    b[PAGINA] = 22;
    if (linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(28, p, 2 * PAGINA, 4, 0, 0, 0) != -22
        || b[0] != 11 || b[PAGINA] != 22
        || linux_syscall6(28, p, PAGINA, 8, 0, 0, 0) != -22
        || b[0] != 11
        || linux_syscall6(28, p, PAGINA, 0, 0, 0, 0) != 0)
        return 491; /* dontneed bloqueada con parcial */
    if (munmap_(p, 2 * PAGINA) != 0)
        return 491; /* munmap bloqueada malo */
    q = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (q != p || mincore_(q, 2 * PAGINA) != 0
        || linux_syscall6(28, q, PAGINA, 4, 0, 0, 0) != 0
        || munmap_(q, 2 * PAGINA) != 0)
        return 491; /* pagina reusada heredo bloqueo */

    /* mlockall: banderas invalidas -22; CURRENT
     * puebla lo ya mapeado; CURRENT|ONFAULT bloquea
     * sin poblar; munlockall desbloquea todo. */
    if (linux_syscall6(151, 0, 0, 0, 0, 0, 0) != -22
        || linux_syscall6(151, 4, 0, 0, 0, 0, 0) != -22
        || linux_syscall6(151, 8, 0, 0, 0, 0, 0) != -22
        || linux_syscall6(151, 9, 0, 0, 0, 0, 0) != -22)
        return 492; /* banderas mlockall malas */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    q = mmap_anon(PAGINA, PROT_NONE);
    if (p <= PAGINA || q <= PAGINA
        || linux_syscall6(151, 1, 0, 0, 0, 0, 0) != 0
        || mincore_(p, 2 * PAGINA) != 0x101
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(152, 0, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != 0)
        return 492; /* current o munlockall malo */
    if (munmap_(p, 2 * PAGINA) != 0 || munmap_(q, PAGINA) != 0)
        return 492; /* liberar current malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA
        || linux_syscall6(151, 5, 0, 0, 0, 0, 0) != 0
        || mincore_(p, PAGINA) != 0
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(152, 0, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(152, 0, 0, 0, 0, 0, 0) != 0
        || munmap_(p, PAGINA) != 0)
        return 492; /* current onfault malo */

    /* FUTURE: el mapeo nuevo nace bloqueado y
     * poblado, con ONFAULT bloqueado sin poblar, una
     * reserva PROT_NONE se bloquea al comprometerla
     * y mlockall CURRENT apaga el FUTURE anterior. */
    if (linux_syscall6(151, 2, 0, 0, 0, 0, 0) != 0)
        return 493; /* future malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || mincore_(p, PAGINA) != 1
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || munmap_(p, PAGINA) != 0)
        return 493; /* mapeo future no nacio bloqueado */
    if (linux_syscall6(151, 6, 0, 0, 0, 0, 0) != 0)
        return 493; /* future onfault malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || mincore_(p, PAGINA) != 0
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || munmap_(p, PAGINA) != 0)
        return 493; /* future onfault poblo o no bloqueo */
    if (linux_syscall6(151, 2, 0, 0, 0, 0, 0) != 0)
        return 493; /* future de nuevo malo */
    p = mmap_anon(PAGINA, PROT_NONE);
    if (p <= PAGINA
        || linux_syscall6(10, p, PAGINA, PROT_READ | PROT_WRITE,
                          0, 0, 0) != 0
        || mincore_(p, PAGINA) != 1
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != -22
        || munmap_(p, PAGINA) != 0)
        return 493; /* reserva future no se bloqueo al comprometer */
    if (linux_syscall6(151, 1, 0, 0, 0, 0, 0) != 0)
        return 493; /* current tras future malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || mincore_(p, PAGINA) != 0
        || linux_syscall6(152, 0, 0, 0, 0, 0, 0) != 0
        || munmap_(p, PAGINA) != 0)
        return 493; /* current no apago future */

    /* El monton brk: crecer bajo FUTURE nace
     * bloqueado y poblado, y mlock vale sobre el
     * monton como sobre cualquier pagina de arena. */
    inicio = linux_syscall6(12, 0, 0, 0, 0, 0, 0);
    if (inicio <= PAGINA
        || linux_syscall6(151, 2, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(12, inicio + 2 * PAGINA, 0, 0, 0, 0, 0)
               != inicio + 2 * PAGINA
        || mincore_(inicio, 2 * PAGINA) != 0x101
        || linux_syscall6(28, inicio, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(152, 0, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(149, inicio, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(28, inicio, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(12, inicio, 0, 0, 0, 0, 0) != inicio)
        return 494; /* monton future o mlock malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 495; /* write final a stdout malo */

    return 123;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 495 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $495, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
