/* Resolucion de reloj estilo Linux (M-630):
 * cuadragesima segunda pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras el padre del proceso de M-629. Es
 * clock_getres (229): dice la resolucion de
 * cada reloj ofrecido, los mismos de
 * clock_gettime (228) desde M-562: REALTIME
 * (0), MONOTONIC (1), MONOTONIC_RAW (4) y
 * BOOTTIME (7). La resolucion declarada es la
 * real de la casa, no la de 1 ns del Linux de
 * la maquina de desarrollo medida con syscall
 * cruda: REALTIME sale del RTC en segundos
 * (1 s, 0 ns) y la familia monotonica de los
 * ticks APIC a 1000 Hz (0 s, 1000000 ns),
 * coherente con lo que clock_gettime entrega.
 * Como el Linux real medido: puntero nulo es
 * valido y devuelve 0 sin escribir, reloj
 * invalido devuelve -22 EINVAL mandando sobre
 * el puntero (nulo o malo), puntero malo con
 * reloj bueno devuelve -14 EFAULT sin tocar
 * el destino, y el id de reloj se trunca a
 * int de 32 bits. Relojes de CPU (2, 3, 5, 6)
 * no se ofrecen todavia y dan -22 declarado,
 * igual que en clock_gettime.
 * Limites honestos: resolucion gruesa real
 * (1 s pared, 1 ms monotonico) sin relojes de
 * CPU ni clock_nanosleep todavia; el runtime
 * Go todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 132 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (562-569, la serie
 * siguiente a la de padre 554-561). */
static const char mensaje[] =
    "cargador: resolucion reloj Linux verificado en anillo 3\n";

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

static long res[2];
static long hora[2];

static long resolucion(long reloj, long donde)
{
    return linux_syscall6(229, reloj, donde, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    /* REALTIME: resolucion real del RTC, 1 s. */
    res[0] = 77; res[1] = 88;
    if (resolucion(0, (long)res) != 0)
        return 562; /* clock_getres REALTIME fallo */
    if (res[0] != 1 || res[1] != 0)
        return 562; /* resolucion REALTIME no es 1 s */
    /* MONOTONIC: resolucion real APIC, 1 ms. */
    res[0] = 77; res[1] = 88;
    if (resolucion(1, (long)res) != 0)
        return 563; /* clock_getres MONOTONIC fallo */
    if (res[0] != 0 || res[1] != 1000000L)
        return 563; /* resolucion MONOTONIC no es 1 ms */
    /* RAW y BOOTTIME: misma familia APIC. */
    if (resolucion(4, (long)res) != 0
        || res[0] != 0 || res[1] != 1000000L)
        return 564; /* MONOTONIC_RAW no es 1 ms */
    if (resolucion(7, (long)res) != 0
        || res[0] != 0 || res[1] != 1000000L)
        return 564; /* BOOTTIME no es 1 ms */
    /* Nulo valido con reloj bueno; invalido
     * manda sobre el puntero, como Linux. */
    if (resolucion(0, 0) != 0 || resolucion(1, 0) != 0)
        return 565; /* puntero nulo no valio */
    if (resolucion(99, 0) != -22
        || resolucion(-1, 0) != -22
        || resolucion(99, 0x10) != -22)
        return 565; /* invalido no mando con -EINVAL */
    /* Puntero malo con reloj bueno: -14 y el
     * destino centinela intacto en errores. */
    if (resolucion(1, 0x10) != -14)
        return 566; /* puntero malo no dio -EFAULT */
    res[0] = 77; res[1] = 88;
    if (resolucion(2, (long)res) != -22
        || resolucion(3, (long)res) != -22
        || resolucion(5, (long)res) != -22
        || resolucion(6, (long)res) != -22)
        return 566; /* reloj de CPU no ofrecido no dio -22 */
    if (res[0] != 77 || res[1] != 88)
        return 566; /* error toco el destino */
    /* Id truncado a int de 32 bits, como Linux. */
    if (resolucion((1L << 32) | 1, (long)res) != 0
        || res[0] != 0 || res[1] != 1000000L)
        return 567; /* truncado a MONOTONIC malo */
    if (resolucion(1L << 32, (long)res) != 0
        || res[0] != 1 || res[1] != 0)
        return 567; /* truncado a REALTIME malo */
    /* Coherencia con clock_gettime: lo que
     * entrega cae en multiplos de lo declarado. */
    if (linux_syscall6(228, 1, (long)hora, 0, 0, 0, 0) != 0
        || hora[1] % 1000000L != 0)
        return 568; /* monotonico fuera de su resolucion */
    if (linux_syscall6(228, 0, (long)hora, 0, 0, 0, 0) != 0
        || hora[1] != 0)
        return 568; /* REALTIME fuera de su resolucion */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 569; /* write final a stdout malo */
    return 132;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 569 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $569, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
