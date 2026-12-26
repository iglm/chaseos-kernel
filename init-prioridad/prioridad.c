/* Prioridad nice estilo Linux (M-613): trigesima
 * septima pieza de la capa minima de llamadas Linux
 * que el runtime Go espera, tras grupos/sesiones de
 * M-610. Son getpriority (140) y setpriority (141)
 * con PRIO_PROCESS (0), PRIO_PGRP (1) y PRIO_USER
 * (2) sobre la tabla de procesos. Semantica calcada
 * del Linux real medido con syscall cruda: el valor
 * devuelto es 20 - nice (nice 0 devuelve 20, nice
 * 19 devuelve 1); which, who y prio se truncan a
 * int de 32 bits (2^32 vale como 0, medido); which
 * fuera de 0..2 da -22 EINVAL y manda sobre who;
 * who inexistente o negativo da -3 ESRCH en las
 * tres clases; setpriority recorta prio a -20..19
 * (100 deja nice 19, medido) y bajar el numero
 * nice por debajo del actual sin CAP_SYS_NICE da
 * -13 EACCES sin cambiar nada (medido en esta
 * maquina, donde el proceso nace con nice 9 y
 * setpriority a 5, 0 o -5 dio -13); subirlo o
 * dejarlo igual vale. getpriority de grupo o
 * usuario devuelve la prioridad mas alta (el nice
 * menor) entre los procesos vivos que coinciden.
 * Limites honestos: todo proceso nace con nice 0 y
 * uid 0 fijo (sin sistema de usuarios todavia,
 * declarado), asi que PRIO_USER con who distinto
 * de 0 no encuentra procesos y da -3; el nice se
 * guarda por hueco y nada se hereda del hueco
 * reciclado, pero todavia no pondera el quantum
 * del planificador (eso sigue con la prioridad
 * 1..4 de la llamada 10 de la casa, declarado);
 * sin proceso corriente las dos dan -3 ESRCH; el
 * runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 127 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (522-529, la serie
 * siguiente a la de grupo 514-521). */
static const char mensaje[] =
    "cargador: prioridad nice Linux verificada en anillo 3\n";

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

static long fijar(long which, long who, long prio)
{
    return linux_syscall6(141, which, who, prio, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    long pid = llamada(39, 0, 0);   /* getpid */
    long pgid = llamada(111, 0, 0); /* getpgrp */

    /* Nacimiento declarado: nice 0 en las tres
     * clases, o sea 20 devuelto. */
    if (pid <= 1 || pgid != 1
        || llamada(140, 0, 0) != 20
        || llamada(140, 0, pid) != 20
        || llamada(140, 1, 0) != 20
        || llamada(140, 1, pgid) != 20
        || llamada(140, 2, 0) != 20)
        return 522; /* nacimiento malo */

    /* which/who truncados a int de 32 bits. */
    if (llamada(140, 0x100000000L, 0) != 20
        || llamada(140, 0, 0x100000000L) != 20
        || llamada(140, 0, 0x100000000L + pid) != 20)
        return 523; /* truncamiento malo */

    /* which invalido -22 mandando sobre who, y who
     * inexistente o negativo -3 en las tres clases. */
    if (llamada(140, 3, 0) != -22
        || llamada(140, -1, 0) != -22
        || llamada(140, 3, 999999) != -22
        || llamada(140, 0, 999999) != -3
        || llamada(140, 1, 999999) != -3
        || llamada(140, 2, 999999) != -3
        || llamada(140, 0, -1) != -3
        || llamada(140, 1, -1) != -3
        || llamada(140, 2, -1) != -3
        || fijar(3, 0, 5) != -22
        || fijar(0, 999999, 5) != -3
        || fijar(1, 999999, 5) != -3
        || fijar(2, 999999, 5) != -3
        || llamada(140, 0, 0) != 20)
        return 524; /* errores malos */

    /* Bajar el numero nice sin privilegio: -13 y
     * sin cambio, como el Linux real medido. */
    if (fijar(0, 0, -1) != -13
        || fijar(0, 0, -20) != -13
        || fijar(0, 0, -100) != -13
        || llamada(140, 0, 0) != 20)
        return 525; /* EACCES malo */

    /* Subir nice por proceso: 5 devuelve 15 en las
     * tres clases (grupo y usuario ven al unico
     * proceso vivo que coincide) y repetir el mismo
     * valor vale. */
    if (fijar(0, 0, 5) != 0
        || llamada(140, 0, 0) != 15
        || llamada(140, 0, pid) != 15
        || llamada(140, 1, 0) != 15
        || llamada(140, 2, 0) != 15
        || fijar(0, pid, 5) != 0
        || fijar(0, 0, 4) != -13
        || llamada(140, 0, 0) != 15)
        return 526; /* proceso malo */

    /* Por grupo y por usuario, con prio truncado. */
    if (fijar(1, 0, 10) != 0
        || llamada(140, 0, 0) != 10
        || fijar(2, 0, 0x100000000L + 12) != 0
        || llamada(140, 0, 0) != 8
        || llamada(140, 1, pgid) != 8
        || llamada(140, 2, 0) != 8)
        return 527; /* grupo/usuario malo */

    /* Recorte a 19 y ya no se puede bajar. */
    if (fijar(0, 0, 100) != 0
        || llamada(140, 0, 0) != 1
        || fijar(0, 0, 19) != 0
        || fijar(0, 0, 18) != -13
        || llamada(140, 0, 0) != 1)
        return 528; /* recorte malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 529; /* write final a stdout malo */

    return 127;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 529 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $529, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
