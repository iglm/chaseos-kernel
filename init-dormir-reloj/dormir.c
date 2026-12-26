/* Dormir por reloj estilo Linux (M-631):
 * cuadragesima tercera pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras la resolucion de reloj de M-630. Es
 * clock_nanosleep (230): duerme de verdad
 * relativo o hasta un instante absoluto
 * (TIMER_ABSTIME=1) en REALTIME (0, del RTC
 * con resolucion declarada de 1 s), MONOTONIC
 * (1) y BOOTTIME (7), estos de los ticks APIC
 * a 1000 Hz con resolucion declarada de 1 ms,
 * coherente con clock_gettime y clock_getres.
 * Semantica medida con syscall cruda en el
 * Linux real de desarrollo: solo importa el
 * bit 0 de flags (bits desconocidos se
 * ignoran, flags=2 duerme relativo y flags=3
 * o -1 vale como absoluto), reloj y flags se
 * truncan a int de 32 bits, el reloj manda
 * sobre el puntero (desconocido -22 EINVAL,
 * MONOTONIC_RAW 4 -95 EOPNOTSUPP porque ese
 * Linux no duerme en RAW), req nulo o malo
 * -14 EFAULT, sec negativo o nsec fuera de
 * 0..1e9 -22, abstime pasado vuelve ya y el
 * relativo corto duerme de verdad. Diferencias
 * declaradas de la casa, sin fingir: relojes
 * de CPU (2, 3, 5, 6) no se ofrecen todavia y
 * dan -22 igual que en clock_gettime/getres
 * (el Linux medido ofrece el 2 y da -95 en
 * 3, 5 y 6), tope de 60 s por llamada como
 * nanosleep (mas, relativo o abstime lejano,
 * -22 sin dormir), rem no nulo se valida
 * antes (-14 si malo) y queda en cero al
 * completar como el nanosleep de la casa (el
 * Linux medido no lo toca al completar ni
 * valida un rem malo en exito) y sin senales
 * que interrumpan nunca devuelve -4.
 * Limites honestos: resolucion gruesa real
 * (1 s pared, 1 ms monotonico) sin relojes de
 * CPU; el runtime Go todavia no corre encima
 * porque le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 133 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (570-577, la serie
 * siguiente a la de resolucion 562-569). */
static const char mensaje[] =
    "cargador: dormir reloj Linux verificado en anillo 3\n";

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

static long req[2];
static long rem[2];
static long antes[2];
static long despues[2];

static long dormir(long reloj, long flags, long donde, long resto)
{
    return linux_syscall6(230, reloj, flags, donde, resto, 0, 0);
}

static long hora(long reloj, long donde)
{
    return linux_syscall6(228, reloj, donde, 0, 0, 0, 0);
}

/* Diferencia en ms entre dos lecturas monotonicas. */
static long diff_ms(void)
{
    return (despues[0] - antes[0]) * 1000
        + (despues[1] - antes[1]) / 1000000L;
}

__attribute__((used)) long verificar(void)
{
    /* Relativo monotonico 60 ms: duerme de
     * verdad y rem queda en cero. */
    if (hora(1, (long)antes) != 0)
        return 570;
    req[0] = 0; req[1] = 60000000L;
    rem[0] = 77; rem[1] = 88;
    if (dormir(1, 0, (long)req, (long)rem) != 0)
        return 570; /* relativo monotonico fallo */
    if (hora(1, (long)despues) != 0 || diff_ms() < 50)
        return 570; /* no durmio de verdad */
    if (rem[0] != 0 || rem[1] != 0)
        return 570; /* rem no quedo en cero */
    /* Abstime pasado vuelve ya, monotonico y
     * REALTIME, con rem en cero. */
    if (hora(1, (long)antes) != 0)
        return 571;
    req[0] = 0; req[1] = 0;
    rem[0] = 77; rem[1] = 88;
    if (dormir(1, 1, (long)req, (long)rem) != 0)
        return 571; /* abstime pasado monotonico fallo */
    if (hora(0, (long)despues) != 0)
        return 571;
    req[0] = despues[0] - 10; req[1] = 0;
    if (dormir(0, 1, (long)req, (long)rem) != 0)
        return 571; /* abstime pasado REALTIME fallo */
    if (hora(1, (long)despues) != 0 || diff_ms() >= 50)
        return 571; /* abstime pasado no volvio ya */
    if (rem[0] != 0 || rem[1] != 0)
        return 571; /* rem no quedo en cero */
    /* Abstime futuro corto monotonico duerme
     * hasta el instante pedido. */
    if (hora(1, (long)antes) != 0)
        return 572;
    req[0] = antes[0];
    req[1] = antes[1] + 60000000L;
    if (req[1] >= 1000000000L) {
        req[0] += 1;
        req[1] -= 1000000000L;
    }
    if (dormir(1, 1, (long)req, 0) != 0)
        return 572; /* abstime futuro fallo */
    if (hora(1, (long)despues) != 0 || diff_ms() < 40)
        return 572; /* abstime futuro no durmio */
    /* Relativo REALTIME y BOOTTIME cortos
     * duermen de verdad (medidos en monotonico). */
    if (hora(1, (long)antes) != 0)
        return 573;
    req[0] = 0; req[1] = 30000000L;
    if (dormir(0, 0, (long)req, 0) != 0)
        return 573; /* relativo REALTIME fallo */
    if (dormir(7, 0, (long)req, 0) != 0)
        return 573; /* relativo BOOTTIME fallo */
    if (hora(1, (long)despues) != 0 || diff_ms() < 50)
        return 573; /* REALTIME/BOOTTIME no durmieron */
    /* Errores de reloj en orden medido: el
     * reloj manda sobre el puntero. */
    req[0] = 0; req[1] = 0;
    if (dormir(99, 0, (long)req, 0) != -22
        || dormir(-1, 0, (long)req, 0) != -22
        || dormir(99, 0, 0x10, 0) != -22)
        return 574; /* reloj desconocido no dio -EINVAL */
    if (dormir(4, 0, (long)req, 0) != -95
        || dormir(4, 0, 0x10, 0) != -95)
        return 574; /* RAW no dio -EOPNOTSUPP como Linux */
    if (dormir(2, 0, (long)req, 0) != -22
        || dormir(3, 0, (long)req, 0) != -22
        || dormir(5, 0, (long)req, 0) != -22
        || dormir(6, 0, (long)req, 0) != -22)
        return 574; /* reloj de CPU no ofrecido no dio -22 */
    /* Punteros y tiempos invalidos, tope 60 s. */
    if (dormir(1, 0, 0, 0) != -14
        || dormir(1, 0, 0x10, 0) != -14)
        return 575; /* req nulo/malo no dio -EFAULT */
    req[0] = 0; req[1] = 1000000L;
    if (dormir(1, 0, (long)req, 0x10) != -14)
        return 575; /* rem malo no dio -EFAULT de la casa */
    req[0] = -1; req[1] = 0;
    if (dormir(1, 0, (long)req, 0) != -22
        || dormir(1, 1, (long)req, 0) != -22)
        return 575; /* sec negativo no dio -EINVAL */
    req[0] = 0; req[1] = 1000000000L;
    if (dormir(1, 0, (long)req, 0) != -22)
        return 575; /* nsec 1e9 no dio -EINVAL */
    req[0] = 61; req[1] = 0;
    if (dormir(1, 0, (long)req, 0) != -22)
        return 575; /* tope 60 s relativo no dio -EINVAL */
    if (hora(1, (long)antes) != 0)
        return 575;
    req[0] = antes[0] + 3600; req[1] = 0;
    if (dormir(1, 1, (long)req, 0) != -22)
        return 575; /* abstime lejano no dio -EINVAL */
    /* Flags: solo importa el bit 0 y reloj y
     * flags se truncan a int de 32 bits. */
    if (hora(1, (long)antes) != 0)
        return 576;
    req[0] = 0; req[1] = 20000000L;
    if (dormir(1, 2, (long)req, 0) != 0)
        return 576; /* flags=2 no durmio relativo */
    if (hora(1, (long)despues) != 0 || diff_ms() < 15)
        return 576; /* flags=2 no durmio de verdad */
    req[0] = 0; req[1] = 0;
    if (dormir(1, 3, (long)req, 0) != 0
        || dormir(1, -1, (long)req, 0) != 0)
        return 576; /* flags con bit 0 no valio abstime */
    req[0] = 0; req[1] = 1000000L;
    if (dormir((1L << 32) | 1, 0, (long)req, 0) != 0)
        return 576; /* reloj truncado no valio MONOTONIC */
    req[0] = 0; req[1] = 0;
    if (dormir(1, (1L << 32) | 1, (long)req, 0) != 0)
        return 576; /* flags truncado no valio abstime */
    req[0] = 0; req[1] = 1000000L;
    if (dormir(1, 1L << 32, (long)req, 0) != 0)
        return 576; /* flags truncado no valio relativo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 577; /* write final a stdout malo */
    return 133;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 577 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $577, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
