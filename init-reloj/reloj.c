/* Llamadas chicas de arranque estilo Linux (M-562): sexta
 * pieza de la capa minima de llamadas Linux que el runtime
 * Go espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555 y el
 * futex de M-557. El runtime Go pide al arrancar y en su
 * planificador: clock_gettime (228) CLOCK_MONOTONIC para
 * sus plazos y CLOCK_REALTIME para la hora, nanosleep (35)
 * para dormir, sched_yield (24) para ceder y getpid (39) /
 * gettid (186) para conocerse.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: getpid mayor que cero y gettid
 * igual al pid (todavia no hay hilos: un solo hilo por
 * proceso, declarado); sched_yield devuelve 0;
 * CLOCK_MONOTONIC devuelve segundos desde el arranque con
 * resolucion de milisegundo (ticks APIC a 1000 Hz,
 * declarado: nsec multiplo de 1e6), nunca retrocede entre
 * dos lecturas y CLOCK_MONOTONIC_RAW da la misma clase de
 * valor; CLOCK_REALTIME devuelve segundos desde 1970 segun
 * el RTC CMOS con nsec 0 (resolucion de 1 s del RTC,
 * declarado); un reloj desconocido devuelve -22 EINVAL y
 * un puntero fuera del rango -14 EFAULT; nanosleep de
 * 50 ms duerme de verdad (el reloj monotonico avanza al
 * menos 40 ms y menos de 5 s) y deja el resto en cero;
 * nanosleep cero vuelve de una; plazo con nsec >= 1e9 o
 * sec negativo devuelve -22, puntero de plazo o de resto
 * fuera del rango devuelve -14; y tras todo write(1)
 * sigue vivo y sale 96 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (180-193).
 * Limite honesto: monotonico con resolucion de 1 ms y
 * tiempo real con resolucion de 1 s, sin
 * CLOCK_PROCESS_CPUTIME_ID ni familia todavia, nanosleep
 * acotado a 60 s por llamada (declarado) y sin senales que
 * lo interrumpan todavia; el runtime Go todavia no corre:
 * le falta clone/hilos de verdad. */
static const char mensaje[] =
    "cargador: reloj Linux clock_gettime/nanosleep verificado en anillo 3\n";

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
#define CLOCK_MONOTONIC_RAW 4L

static long ts_a[2];
static long ts_b[2];
static long ts_c[2];
static long plazo_50ms[2] = {0, 50000000L};
static long plazo_cero[2] = {0, 0};
static long plazo_nsec_malo[2] = {0, 1000000000L};
static long plazo_sec_malo[2] = {-1, 0};
static long resto[2] = {7, 7};

static long reloj(long cual, long donde)
{
    return linux_syscall6(228, cual, donde, 0, 0, 0, 0);
}

static long dormir(long plazo, long donde_resto)
{
    return linux_syscall6(35, plazo, donde_resto, 0, 0, 0, 0);
}

void _start(void);

__attribute__((used)) long verificar(void)
{
    long pid;
    long antes_ms;
    long despues_ms;

    /* Identidad: pid propio mayor que cero y tid igual al
     * pid mientras no haya hilos (declarado). */
    pid = linux_syscall6(39, 0, 0, 0, 0, 0, 0);
    if (pid <= 0)
        return 180; /* getpid no dio un pid propio */
    if (linux_syscall6(186, 0, 0, 0, 0, 0, 0) != pid)
        return 181; /* gettid distinto del pid sin hilos */

    /* Ceder la CPU: 0, como Linux. */
    if (linux_syscall6(24, 0, 0, 0, 0, 0, 0) != 0)
        return 182; /* sched_yield no dio 0 */

    /* Monotonico: desde el arranque, resolucion de 1 ms
     * declarada, y nunca retrocede. */
    if (reloj(CLOCK_MONOTONIC, (long)ts_a) != 0)
        return 183; /* clock_gettime MONOTONIC fallo */
    if (ts_a[0] < 0 || ts_a[0] >= 86400)
        return 183; /* monotonico fuera de lo creible */
    if (ts_a[1] < 0 || ts_a[1] >= 1000000000L
        || ts_a[1] % 1000000L != 0)
        return 184; /* nsec monotonico no es de milisegundo */
    if (reloj(CLOCK_MONOTONIC, (long)ts_b) != 0)
        return 183; /* segunda lectura monotonica fallo */
    if (ts_b[0] * 1000 + ts_b[1] / 1000000L
        < ts_a[0] * 1000 + ts_a[1] / 1000000L)
        return 185; /* el monotonico retrocedio */
    if (reloj(CLOCK_MONOTONIC_RAW, (long)ts_b) != 0)
        return 186; /* clock_gettime MONOTONIC_RAW fallo */
    if (ts_b[0] < 0 || ts_b[0] >= 86400
        || ts_b[1] < 0 || ts_b[1] >= 1000000000L)
        return 186; /* MONOTONIC_RAW fuera de lo creible */

    /* Tiempo real: segundos desde 1970 segun el RTC, con
     * nsec 0 por la resolucion de 1 s declarada. */
    if (reloj(CLOCK_REALTIME, (long)ts_b) != 0)
        return 187; /* clock_gettime REALTIME fallo */
    if (ts_b[0] < 1735689600L || ts_b[0] >= 4102444800L)
        return 187; /* REALTIME fuera de 2025..2100 */
    if (ts_b[1] != 0)
        return 188; /* REALTIME con nsec no cero sin declarar */

    /* Casos malos del reloj, -errno exacto. */
    if (reloj(99, (long)ts_b) != -22)
        return 189; /* reloj desconocido no dio -EINVAL */
    if (reloj(CLOCK_MONOTONIC, 0x10) != -14)
        return 190; /* puntero fuera de rango no dio -EFAULT */

    /* nanosleep de 50 ms duerme de verdad: el monotonico
     * avanza al menos 40 ms y el resto queda en cero. */
    if (reloj(CLOCK_MONOTONIC, (long)ts_a) != 0)
        return 183; /* monotonico antes de dormir fallo */
    antes_ms = ts_a[0] * 1000 + ts_a[1] / 1000000L;
    if (dormir((long)plazo_50ms, (long)resto) != 0)
        return 191; /* nanosleep 50 ms no dio 0 */
    if (resto[0] != 0 || resto[1] != 0)
        return 191; /* el resto no quedo en cero */
    if (reloj(CLOCK_MONOTONIC, (long)ts_c) != 0)
        return 183; /* monotonico despues de dormir fallo */
    despues_ms = ts_c[0] * 1000 + ts_c[1] / 1000000L;
    if (despues_ms - antes_ms < 40
        || despues_ms - antes_ms >= 5000)
        return 192; /* nanosleep no durmio lo pedido */

    /* Cero vuelve de una; casos malos con -errno exacto. */
    if (dormir((long)plazo_cero, 0) != 0)
        return 191; /* nanosleep cero no dio 0 */
    if (dormir((long)plazo_nsec_malo, 0) != -22)
        return 193; /* nsec >= 1e9 no dio -EINVAL */
    if (dormir((long)plazo_sec_malo, 0) != -22)
        return 193; /* sec negativo no dio -EINVAL */
    if (dormir(0x10, 0) != -14)
        return 193; /* plazo fuera de rango no dio -EFAULT */
    if (dormir((long)plazo_cero, 0x10) != -14)
        return 193; /* resto fuera de rango no dio -EFAULT */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 193; /* write(1) tras el reloj */

    return 96;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 194 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $194, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
