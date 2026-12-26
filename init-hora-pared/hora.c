/* Hora de pared estilo Linux (M-632):
 * cuadragesima cuarta pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras dormir por reloj de M-631. Es
 * gettimeofday (96): la hora de pared clasica
 * en timeval (sec, usec) mas la zona horaria
 * obsoleta (tz_minuteswest, tz_dsttime) de
 * 8 bytes. La casa la sirve del mismo RTC que
 * alimenta REALTIME en clock_gettime, con
 * resolucion declarada de 1 s: usec sale
 * siempre 0, sin fingir microsegundos que el
 * RTC no mide, y la zona sale 0,0 como en el
 * Linux medido. Semantica medida con syscall
 * cruda en el Linux real de desarrollo: tv y
 * tz buenos devuelve 0 y escribe ambos (tz
 * 0,0); tz nulo vale; tv nulo con tz bueno
 * devuelve 0 y NO toca tz; ambos nulos
 * devuelve 0; tz malo da -14 EFAULT sin tocar
 * tv, tambien con tv nulo (la zona se valida
 * antes que todo); tv malo con tz bueno da
 * -14 pero tz ya quedo escrito 0,0 (la zona
 * se escribe antes que tv); ambos malos -14;
 * sec coincide con clock_gettime REALTIME y
 * usec queda en 0..999999. Diferencias
 * declaradas de la casa, sin fingir: usec
 * siempre 0 por la resolucion real de 1 s del
 * RTC (el Linux medido entrega microsegundos
 * de verdad) y sin RTC que verifique devuelve
 * -5 EIO, nunca una fecha inventada (el Linux
 * medido nunca falla asi). Limites honestos:
 * resolucion gruesa real de 1 s; el runtime
 * Go todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 134 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (578-584, la serie
 * siguiente a la de dormir 570-577). */
static const char mensaje[] =
    "cargador: hora pared Linux verificada en anillo 3\n";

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

static long tv[2];
static int tz[2];
static long reloj[2];

static long hora(long donde, long zona)
{
    return linux_syscall6(96, donde, zona, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    /* Normal: tv y tz buenos, zona 0,0. */
    tv[0] = -777; tv[1] = -777;
    tz[0] = -888; tz[1] = -888;
    if (hora((long)tv, (long)tz) != 0)
        return 578; /* gettimeofday normal fallo */
    if (tz[0] != 0 || tz[1] != 0)
        return 578; /* zona no salio 0,0 */
    /* Coherencia con clock_gettime REALTIME y
     * resolucion declarada: usec siempre 0 y
     * sec plausible, nunca inventado. */
    if (linux_syscall6(228, 0, (long)reloj, 0, 0, 0, 0) != 0)
        return 579;
    if (tv[1] != 0)
        return 579; /* usec no es el 0 declarado del RTC */
    if (tv[0] < 1700000000L)
        return 579; /* sec no plausible */
    if (tv[0] - reloj[0] > 2 || reloj[0] - tv[0] > 2)
        return 579; /* no coincide con REALTIME */
    /* Nulos como el Linux medido: tz nulo vale,
     * tv nulo con tz bueno vale y no toca tz,
     * ambos nulos vale. */
    tv[0] = -777; tv[1] = -777;
    if (hora((long)tv, 0) != 0 || tv[0] < 1700000000L)
        return 580; /* tz nulo no valio */
    tz[0] = -888; tz[1] = -888;
    if (hora(0, (long)tz) != 0)
        return 580; /* tv nulo no valio */
    if (tz[0] != -888 || tz[1] != -888)
        return 580; /* tv nulo toco tz y Linux no lo toca */
    if (hora(0, 0) != 0)
        return 580; /* ambos nulos no valio */
    /* Tz malo manda: -14 sin tocar tv, tambien
     * con tv nulo. */
    tv[0] = -777; tv[1] = -777;
    if (hora((long)tv, 0x10) != -14)
        return 581; /* tz malo no dio -EFAULT */
    if (tv[0] != -777 || tv[1] != -777)
        return 581; /* tz malo toco tv y Linux no lo toca */
    if (hora(0, 0x10) != -14)
        return 581; /* tv nulo tz malo no dio -EFAULT */
    /* Tv malo con tz bueno: -14 pero la zona ya
     * quedo escrita 0,0, como el Linux medido. */
    tz[0] = -888; tz[1] = -888;
    if (hora(0x10, (long)tz) != -14)
        return 582; /* tv malo no dio -EFAULT */
    if (tz[0] != 0 || tz[1] != 0)
        return 582; /* zona no quedo escrita antes que tv */
    if (hora(0x10, 0x10) != -14)
        return 582; /* ambos malos no dio -EFAULT */
    /* Dos lecturas seguidas no decrecen. */
    if (hora((long)tv, (long)tz) != 0)
        return 583;
    reloj[0] = tv[0];
    if (hora((long)tv, 0) != 0 || tv[0] < reloj[0])
        return 583; /* la hora de pared decrecio */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 584; /* write final a stdout malo */
    return 134;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 584 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $584, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
