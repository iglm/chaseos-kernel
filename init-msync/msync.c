/* msync/mincore estilo Linux (M-604): trigesima
 * primera pieza de la capa minima de llamadas Linux
 * que el runtime Go espera, tras el consejo de E/S
 * de M-601. Son msync (26) y mincore (27) sobre la
 * arena mmap anonima de M-555, verificadas contra
 * la semantica del Linux real medida con syscall
 * cruda sobre mapeos anonimos. msync devuelve 0
 * sobre paginas asignadas con banderas 0, MS_ASYNC
 * (1), MS_INVALIDATE (2), MS_ASYNC|MS_INVALIDATE
 * (3), MS_SYNC (4) y MS_SYNC|MS_INVALIDATE (6), con
 * la longitud redondeada hacia arriba a paginas y
 * sin tocar contenido, proteccion ni residencia,
 * porque el mapeo anonimo ya vive en memoria y no
 * hay archivo ni disco detras que sincronizar, sin
 * fingir; banderas con bits fuera de 0x7 o
 * MS_ASYNC|MS_SYNC juntos dan -22 EINVAL mandando
 * sobre la longitud 0 y sobre el rango no mapeado,
 * direccion no alineada da -22 primero y longitud
 * 0 con banderas validas devuelve 0 tambien sobre
 * direccion no mapeada, como el Linux real; rango
 * nulo, no mapeado, cruzando a pagina liberada o
 * enorme da -12 ENOMEM. mincore escribe un byte
 * por pagina: 0 si nadie toco la pagina desde que
 * nacio, se libero o se descarto con
 * MADV_DONTNEED, 1 tras escribirla o leerla, como
 * la residencia del anonimo real, leida del bit de
 * acceso que el CPU pone en la hoja; mprotect
 * preserva la residencia y una reserva PROT_NONE
 * sin tocar cuenta 0 tambien tras comprometerla
 * con mprotect hasta el primer toque. Direccion no
 * alineada da -22 tambien con longitud 0, longitud
 * 0 devuelve 0 sin mirar el vector, vector malo
 * da -14 EFAULT mandando sobre el rango no
 * mapeado y rango nulo, no mapeado, cruzando a
 * liberado o enorme da -12; el vector entero se
 * valida antes de escribir un byte, sin parcial,
 * mas estricto que Linux y declarado, y en la
 * arena exige paginas asignadas y escribibles.
 * Limites honestos declarados: sin mapeo de archivo
 * ni de memfd todavia, sin swap ni desalojo (una
 * pagina tocada nunca sale de RAM), la arena sigue
 * acotada tras la imagen y el runtime Go todavia
 * no corre encima porque le falta clone/hilos de
 * verdad y una arena mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso y
 * sale 121 por exit_group solo si todo verifico,
 * con un codigo de fallo distinto por comprobacion
 * (468-477, la serie siguiente a la de aconsejar
 * 458-467). */
static const char mensaje[] =
    "cargador: msync Linux msync/mincore "
    "verificados en anillo 3\n";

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

static long msync_(long addr, long len, long banderas)
{
    return linux_syscall6(26, addr, len, banderas, 0, 0, 0);
}

static long mincore_(long addr, long len, long vector)
{
    return linux_syscall6(27, addr, len, vector, 0, 0, 0);
}

static void vec_centinela(void)
{
    long i;
    for (i = 0; i < 16; i++)
        vec[i] = 0xAA;
}

__attribute__((used)) long verificar(void)
{
    long p, q, r, i;
    volatile unsigned char *b;

    /* Basico msync: banderas validas 0,1,2,3,4,6
     * sobre 4 paginas RW, longitud corta redondeada
     * y contenido intacto. */
    p = mmap_anon(4 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || (p & (PAGINA - 1)) != 0)
        return 468; /* mmap basico malo */
    b = (volatile unsigned char *)p;
    b[0] = 0x5A;
    b[3 * PAGINA] = 0xA5;
    {
        static const long validas[6] = {0, 1, 2, 3, 4, 6};
        for (i = 0; i < 6; i++)
            if (msync_(p, 4 * PAGINA, validas[i]) != 0)
                return 468; /* banderas validas malas */
    }
    if (msync_(p, 1, 4) != 0 || msync_(p, PAGINA + 1, 1) != 0
        || b[0] != 0x5A || b[3 * PAGINA] != 0xA5)
        return 468; /* redondeo o contenido malo */

    /* Banderas invalidas y alineacion: -22 EINVAL,
     * mandando sobre longitud 0 y rango no mapeado. */
    if (msync_(p, PAGINA, 5) != -22 || msync_(p, PAGINA, 7) != -22
        || msync_(p, PAGINA, 8) != -22
        || msync_(p, PAGINA, 15) != -22
        || msync_(p, PAGINA, -1) != -22
        || msync_(p, 0, 99) != -22 || msync_(0, PAGINA, 99) != -22
        || msync_(p + 1, PAGINA, 4) != -22
        || msync_(p + 1, PAGINA, 99) != -22
        || msync_(p + 1, 0, 4) != -22)
        return 469; /* invalidos msync malos */
    if (b[0] != 0x5A)
        return 469; /* invalido toco el contenido */

    /* Rango msync: nulo, enorme, no mapeado y
     * cruzando a liberado dan -12 ENOMEM; longitud
     * 0 valida sobre no mapeado devuelve 0. */
    q = mmap_anon(PAGINA, PROT_NONE);
    if (q <= PAGINA || linux_syscall6(11, q, PAGINA, 0, 0, 0, 0) != 0)
        return 470; /* preparar no mapeado malo */
    if (msync_(0, PAGINA, 4) != -12 || msync_(p, ENORME, 4) != -12
        || msync_(q, PAGINA, 4) != -12 || msync_(q, 0, 4) != 0
        || msync_(p, 0, 0) != 0)
        return 470; /* rango msync malo */
    r = mmap_anon(4 * PAGINA, PROT_READ | PROT_WRITE);
    if (r <= PAGINA
        || linux_syscall6(11, r + 3 * PAGINA, PAGINA, 0, 0, 0, 0) != 0
        || msync_(r, 4 * PAGINA, 4) != -12
        || msync_(r, 3 * PAGINA, 4) != 0)
        return 470; /* cruzando a liberado msync malo */

    /* Residencia mincore: recien nacidas sin tocar
     * cuentan 0, escribir una y leer otra las vuelve
     * 1 y la longitud corta escribe un solo byte. */
    p = mmap_anon(4 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 471; /* mmap residencia malo */
    vec_centinela();
    if (mincore_(p, 4 * PAGINA, (long)vec) != 0
        || vec[0] != 0 || vec[1] != 0 || vec[2] != 0 || vec[3] != 0
        || vec[4] != 0xAA)
        return 471; /* sin tocar no conto 0 */
    b = (volatile unsigned char *)p;
    b[0] = 1;
    if (b[2 * PAGINA] != 0)
        return 471; /* pagina nueva no nacio en cero */
    vec_centinela();
    if (mincore_(p, 4 * PAGINA, (long)vec) != 0
        || vec[0] != 1 || vec[1] != 0 || vec[2] != 1 || vec[3] != 0)
        return 471; /* residencia tras tocar mala */
    vec_centinela();
    if (mincore_(p, 1, (long)vec) != 0 || vec[0] != 1
        || vec[1] != 0xAA)
        return 471; /* longitud corta mincore mala */

    /* Errores mincore: alineacion -22 tambien con
     * longitud 0, longitud 0 sin mirar el vector,
     * vector malo -14 mandando sobre no mapeado y
     * rango malo -12. */
    vec_centinela();
    if (mincore_(p + 1, PAGINA, (long)vec) != -22
        || mincore_(p + 1, 0, (long)vec) != -22
        || mincore_(p + 1, PAGINA, 0) != -22
        || mincore_(p, 0, (long)vec) != 0 || vec[0] != 0xAA
        || mincore_(p, 0, 0) != 0
        || mincore_(p, PAGINA, 0) != -14
        || mincore_(q, PAGINA, 0) != -14
        || mincore_(0, PAGINA, (long)vec) != -12
        || mincore_(p, ENORME, (long)vec) != -12)
        return 472; /* errores mincore malos */
    /* Cruzando a liberado, comprobado de una vez
     * antes de que otra asignacion reuse la pagina
     * liberada y el rango vuelva a estar entero. */
    r = mmap_anon(4 * PAGINA, PROT_READ | PROT_WRITE);
    if (r <= PAGINA
        || linux_syscall6(11, r + 3 * PAGINA, PAGINA, 0, 0, 0, 0) != 0
        || mincore_(r, 4 * PAGINA, (long)vec) != -12
        || mincore_(r, 3 * PAGINA, (long)vec) != 0)
        return 472; /* cruzando a liberado mincore malo */
    /* No mapeado, de una vez tras liberar: la
     * asignacion siguiente reusaria la pagina. */
    q = mmap_anon(PAGINA, PROT_NONE);
    if (q <= PAGINA
        || linux_syscall6(11, q, PAGINA, 0, 0, 0, 0) != 0
        || mincore_(q, PAGINA, (long)vec) != -12
        || msync_(q, PAGINA, 4) != -12)
        return 472; /* no mapeado mincore malo */

    /* PROT_NONE sin tocar cuenta 0, msync vale
     * sobre la reserva, mprotect no la vuelve
     * residente y el primer toque si; mprotect a
     * solo lectura preserva la residencia. */
    p = mmap_anon(2 * PAGINA, PROT_NONE);
    if (p <= PAGINA || msync_(p, 2 * PAGINA, 4) != 0)
        return 473; /* reserva PROT_NONE mala */
    vec_centinela();
    if (mincore_(p, 2 * PAGINA, (long)vec) != 0
        || vec[0] != 0 || vec[1] != 0)
        return 473; /* PROT_NONE conto residente */
    if (linux_syscall6(10, p, 2 * PAGINA,
                       PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 473; /* mprotect compromiso malo */
    vec_centinela();
    if (mincore_(p, 2 * PAGINA, (long)vec) != 0
        || vec[0] != 0 || vec[1] != 0)
        return 473; /* comprometer conto residente */
    b = (volatile unsigned char *)p;
    b[PAGINA] = 7;
    vec_centinela();
    if (mincore_(p, 2 * PAGINA, (long)vec) != 0
        || vec[0] != 0 || vec[1] != 1)
        return 473; /* toque tras comprometer malo */
    b[0] = 9;
    if (linux_syscall6(10, p, PAGINA, PROT_READ, 0, 0, 0) != 0)
        return 473; /* mprotect solo lectura malo */
    vec_centinela();
    if (mincore_(p, 2 * PAGINA, (long)vec) != 0
        || vec[0] != 1 || vec[1] != 1 || b[0] != 9)
        return 473; /* mprotect no preservo residencia */

    /* DONTNEED: la pagina tocada vuelve a no
     * residente y en cero, y leerla la vuelve
     * residente otra vez. */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 474; /* mmap dontneed malo */
    b = (volatile unsigned char *)p;
    b[0] = 0x33;
    vec_centinela();
    if (mincore_(p, PAGINA, (long)vec) != 0 || vec[0] != 1
        || linux_syscall6(28, p, PAGINA, 4, 0, 0, 0) != 0)
        return 474; /* dontneed malo */
    vec_centinela();
    if (mincore_(p, PAGINA, (long)vec) != 0 || vec[0] != 0)
        return 474; /* descartada siguio residente */
    if (b[0] != 0)
        return 474; /* descartada no volvio en cero */
    vec_centinela();
    if (mincore_(p, PAGINA, (long)vec) != 0 || vec[0] != 1)
        return 474; /* releer no volvio residente */

    /* msync sin efecto: contenido, residencia y
     * proteccion intactos tras SYNC, INVALIDATE y
     * ASYNC, tambien repetido. */
    b[0] = 0x77;
    for (i = 0; i < 5; i++)
        if (msync_(p, PAGINA, 4) != 0 || msync_(p, PAGINA, 2) != 0
            || msync_(p, PAGINA, 1) != 0)
            return 475; /* msync repetido malo */
    vec_centinela();
    if (b[0] != 0x77 || mincore_(p, PAGINA, (long)vec) != 0
        || vec[0] != 1)
        return 475; /* msync toco contenido o residencia */
    b[1] = 0x11;
    if (b[1] != 0x11)
        return 475; /* msync toco la proteccion */

    /* Vector en la arena: escribible vale y recibe
     * los bytes; en PROT_NONE da -14 sin escribir y
     * cruzando al fin de la pagina asignada da -14
     * sin parcial declarado. */
    q = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (q <= PAGINA)
        return 476; /* mmap vector arena malo */
    b = (volatile unsigned char *)q;
    b[0] = 0xAA;
    b[1] = 0xAA;
    if (mincore_(p, PAGINA, q) != 0 || b[0] != 1 || b[1] != 0xAA)
        return 476; /* vector en arena malo */
    r = mmap_anon(PAGINA, PROT_NONE);
    if (r <= PAGINA || mincore_(p, PAGINA, r) != -14)
        return 476; /* vector PROT_NONE no dio EFAULT */
    b[PAGINA - 1] = 0xAA;
    if (mincore_(p, 2 * PAGINA, q + PAGINA - 1) != -14
        || b[PAGINA - 1] != 0xAA)
        return 476; /* vector cruzando no dio EFAULT sin parcial */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 477; /* write final a stdout malo */

    return 121;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 477 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $477, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
