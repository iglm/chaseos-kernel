/* Politica de planificacion estilo Linux (M-614):
 * trigesima octava pieza de la capa minima de
 * llamadas Linux que el runtime Go espera, tras
 * prioridad nice de M-613. Son sched_setparam
 * (142), sched_getparam (143), sched_setscheduler
 * (144), sched_getscheduler (145),
 * sched_get_priority_max (146),
 * sched_get_priority_min (147) y
 * sched_rr_get_interval (148) sobre la tabla de
 * procesos. Semantica calcada del Linux real medido
 * con syscall cruda en procesos frescos: nace
 * SCHED_OTHER (0) con prioridad 0; max/min son
 * 99/1 en FIFO (1) y RR (2), 0/0 en OTHER, BATCH
 * (3), IDLE (5), DEADLINE (6) y EXT (7), y -22
 * EINVAL en 4, 8 o negativos; pid y policy se
 * truncan a int de 32 bits; pid negativo da -22 en
 * getscheduler/getparam/setparam/setscheduler/
 * rr_get_interval y pid inexistente -3 ESRCH;
 * param nulo da -22 mandando sobre pid inexistente
 * (medido) y direccion mala no nula -14 EFAULT;
 * rr_get_interval con destino nulo da -14 pero el
 * pid manda (inexistente con nulo da -3, medido);
 * getparam escribe solo el int de prioridad y deja
 * el resto del buffer intacto (medido con
 * centinela); OTHER/BATCH/IDLE/EXT exigen
 * prioridad 0 y otra da -22; DEADLINE con
 * sched_param pelado da -22; FIFO/RR con prioridad
 * fuera de 1..99 dan -22 y con prioridad valida
 * -1 EPERM sin privilegio (medido); la bandera
 * SCHED_RESET_ON_FORK (0x40000000) se guarda y
 * getscheduler la devuelve (medido); desde IDLE
 * salir a otra politica da -1 EPERM sin cambio
 * (medido 5->0 y 5->3) y quedarse en IDLE vale.
 * Limites honestos: la politica se guarda por
 * hueco y nada se hereda del hueco reciclado, pero
 * todavia no pondera el quantum ni el orden del
 * planificador (eso sigue con PROC_PRIO 1..4,
 * declarado); FIFO/RR/DEADLINE reales no se
 * fingen, dan el error medido sin privilegio o
 * sin parametros de deadline; solo el proceso
 * corriente puede cambiarse a si mismo, otro
 * existente da -1 EPERM declarado sin modelo de
 * usuarios todavia; rr_get_interval devuelve el
 * quantum real de la casa, 10 ms (10 ticks a
 * 1000 Hz), no los 2 ms medidos en el Linux de
 * desarrollo, porque aqui el quantum real es ese;
 * sin proceso corriente las de pid dan -3 ESRCH;
 * el runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 128 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (530-537, la serie
 * siguiente a la de prioridad 522-529). */
static const char mensaje[] =
    "cargador: politica planificacion Linux verificada en anillo 3\n";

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

static long llamada(long numero, long a, long b)
{
    return linux_syscall6(numero, a, b, 0, 0, 0, 0);
}

static long fijar(long pid, long policy, int prio)
{
    return linux_syscall6(144, pid, policy, (long)&prio, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    long pid = llamada(39, 0, 0); /* getpid */
    int param[2];
    long intervalo[2];

    /* Nacimiento declarado: OTHER prioridad 0,
     * max/min por politica e intervalo RR real. */
    param[0] = 77; param[1] = 0x12345678;
    intervalo[0] = 77; intervalo[1] = 77;
    if (pid <= 1
        || llamada(145, 0, 0) != 0
        || llamada(145, pid, 0) != 0
        || llamada(143, 0, (long)param) != 0
        || param[0] != 0 || param[1] != 0x12345678
        || llamada(146, 0, 0) != 0 || llamada(147, 0, 0) != 0
        || llamada(146, 1, 0) != 99 || llamada(147, 1, 0) != 1
        || llamada(146, 2, 0) != 99 || llamada(147, 2, 0) != 1
        || llamada(146, 3, 0) != 0 || llamada(147, 3, 0) != 0
        || llamada(146, 5, 0) != 0 || llamada(147, 5, 0) != 0
        || llamada(146, 6, 0) != 0 || llamada(147, 6, 0) != 0
        || llamada(146, 7, 0) != 0 || llamada(147, 7, 0) != 0
        || llamada(148, 0, (long)intervalo) != 0
        || intervalo[0] != 0 || intervalo[1] != 10000000)
        return 530; /* nacimiento malo */

    /* pid y policy truncados a int de 32 bits. */
    if (llamada(145, 0x100000000L, 0) != 0
        || llamada(145, 0x100000000L + pid, 0) != 0
        || llamada(146, 0x100000000L, 0) != 0
        || llamada(146, 0x100000000L + 1, 0) != 99
        || fijar(0x100000000L, 0x100000000L, 0) != 0
        || llamada(145, 0, 0) != 0)
        return 531; /* truncamiento malo */

    /* Errores de pid, puntero y politica en lectura. */
    if (llamada(145, -1, 0) != -22
        || llamada(145, 999999, 0) != -3
        || llamada(143, 0, 0) != -22
        || llamada(143, 999999, 0) != -22
        || llamada(143, 0, 1) != -14
        || llamada(143, 999999, (long)param) != -3
        || llamada(143, -1, (long)param) != -22
        || llamada(148, 0, 0) != -14
        || llamada(148, 999999, 0) != -3
        || llamada(148, -1, (long)intervalo) != -22
        || llamada(148, 999999, (long)intervalo) != -3
        || llamada(146, 4, 0) != -22 || llamada(147, 4, 0) != -22
        || llamada(146, 8, 0) != -22 || llamada(147, -1, 0) != -22)
        return 532; /* errores lectura malos */

    /* Errores al fijar: sin cambio de politica. */
    if (llamada(144, 0, 0) != -22
        || linux_syscall6(144, 0, 0, 1, 0, 0, 0) != -14
        || fijar(999999, 0, 0) != -3
        || fijar(-1, 0, 0) != -22
        || fijar(0, 4, 0) != -22
        || fijar(0, 8, 0) != -22
        || fijar(0, -1, 0) != -22
        || fijar(0, (long)0x80000000L, 0) != -22
        || fijar(0, 6, 0) != -22
        || fijar(0, 0, 1) != -22
        || fijar(0, 0, -1) != -22
        || fijar(0, 1, 0) != -22
        || fijar(0, 1, 100) != -22
        || fijar(0, 1, 1) != -1
        || fijar(0, 2, 99) != -1
        || llamada(145, 0, 0) != 0)
        return 533; /* errores fijar malos */

    /* BATCH, setparam y RESET_ON_FORK guardada. */
    param[0] = 0;
    if (fijar(0, 3, 0) != 0
        || llamada(145, 0, 0) != 3
        || llamada(142, 0, (long)param) != 0
        || llamada(142, 0, 0) != -22
        || linux_syscall6(142, 0, 1, 0, 0, 0, 0) != -14)
        return 534; /* batch malo */
    param[0] = 1;
    if (llamada(142, 0, (long)param) != -22
        || fijar(0, 0x40000003L, 0) != 0
        || llamada(145, 0, 0) != 0x40000003L
        || fijar(0, 0, 0) != 0
        || llamada(145, 0, 0) != 0)
        return 534; /* reset_on_fork malo */

    /* EXT (7) vale como en el Linux medido y se
     * puede volver a OTHER. */
    if (fijar(0, 7, 0) != 0
        || llamada(145, 0, 0) != 7
        || fijar(0, 0, 0) != 0
        || llamada(145, 0, 0) != 0)
        return 535; /* ext malo */

    /* IDLE: entrar vale, salir a otra politica da
     * -1 sin cambio y quedarse vale. Va al final
     * porque ya no se puede salir. */
    param[0] = 77; param[1] = 0x12345678;
    if (fijar(0, 5, 0) != 0
        || llamada(145, 0, 0) != 5
        || fijar(0, 0, 0) != -1
        || fijar(0, 3, 0) != -1
        || fijar(0, 5, 0) != 0
        || llamada(145, 0, 0) != 5
        || llamada(143, 0, (long)param) != 0
        || param[0] != 0 || param[1] != 0x12345678)
        return 536; /* idle malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 537; /* write final a stdout malo */

    return 128;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 537 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $537, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
