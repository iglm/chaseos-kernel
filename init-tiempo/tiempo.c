/* Tiempo estilo Linux (M-635): cuadragesima
 * septima pieza de la capa minima de llamadas
 * Linux, tras identidad guardada de M-634.
 * Ajuste declarado: la corrida buscaba gettid
 * (186), pero ya existia desde M-562 en el
 * despachador (39|186, tid = pid sin hilos) y
 * probado en RELOJ/HILOS, asi que la pieza real
 * siguiente es time (201): segundos desde 1970
 * del mismo RTC que alimenta REALTIME y
 * gettimeofday, resolucion declarada de 1 s.
 * Medido con syscall cruda en el Linux real de
 * desarrollo: devuelve los segundos y escribe
 * el mismo valor si el puntero no es nulo;
 * nulo vale y solo devuelve; puntero malo da
 * -14 EFAULT; argumentos extra se ignoran;
 * destino desalineado vale. Diferencia
 * declarada: sin RTC que verifique devuelve
 * -5 EIO, nunca una fecha inventada (el Linux
 * medido nunca falla asi). Limites honestos:
 * resolucion gruesa de 1 s, sin hilos todavia
 * (tid = pid, clone pendiente), el runtime Go
 * todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 137 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (600-606, la serie
 * siguiente a la de identidad guardada
 * 593-599). */
static const char mensaje[] =
    "cargador: tiempo Linux verificado en anillo 3\n";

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

static long v;
static long reloj[2];
static unsigned char buf[16];

__attribute__((used)) long verificar(void)
{
    /* Normal: devuelve y escribe lo mismo,
     * plausible y coherente con REALTIME. */
    v = -777;
    long r = linux_syscall6(201, (long)&v, 0, 0, 0, 0, 0);
    if (r < 1700000000L || v != r)
        return 600; /* time normal no devolvio/escribio */
    if (linux_syscall6(228, 0, (long)reloj, 0, 0, 0, 0) != 0)
        return 601;
    if (r - reloj[0] > 2 || reloj[0] - r > 2)
        return 601; /* no coincide con REALTIME */
    /* Nulo vale: solo devuelve, cerca del anterior. */
    long r2 = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (r2 < r || r2 - r > 2)
        return 602; /* time nulo no valio o decrecio */
    /* Malo: -14 EFAULT como el Linux real. */
    if (linux_syscall6(201, 0x10, 0, 0, 0, 0, 0) != -14)
        return 603; /* malo no dio -EFAULT */
    if (linux_syscall6(201, 1, 0, 0, 0, 0, 0) != -14)
        return 603; /* 1 no dio -EFAULT */
    /* Extra ignorados y escribe igual. */
    v = -777;
    long r3 = linux_syscall6(201, (long)&v, 999, -1, 12345, 7, 8);
    if (r3 < r2 || v != r3)
        return 604; /* extra no se ignoraron */
    /* Desalineado vale como el Linux real. */
    for (int i = 0; i < 16; i++)
        buf[i] = 0xaa;
    long r4 = linux_syscall6(201, (long)(buf + 1), 0, 0, 0, 0, 0);
    long got = 0;
    for (int i = 0; i < 8; i++)
        got |= ((long)buf[1 + i]) << (8 * i);
    if (r4 < r3 || got != r4)
        return 605; /* desalineado no escribio */
    if (buf[0] != 0xaa || buf[9] != 0xaa)
        return 605; /* desalineado toco fuera de 8 bytes */
    /* Otra lectura no decrece. */
    long r5 = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (r5 < r4 || r5 - r4 > 2)
        return 606; /* el tiempo decrecio */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 606; /* write final a stdout malo */
    return 137;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 606 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $606, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
