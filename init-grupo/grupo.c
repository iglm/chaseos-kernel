/* Grupos de procesos y sesiones estilo Linux
 * (M-610): trigesima sexta pieza de la capa minima
 * de llamadas Linux que el runtime Go espera, tras
 * getrusage/times de M-609. Son setpgid (109),
 * getpgrp (111), setsid (112), getpgid (121) y
 * getsid (124) sobre la tabla de procesos, con
 * grupo y sesion guardados por hueco. Semantica
 * calcada del Linux real medido con syscall cruda:
 * pid y pgid se truncan a int de 32 bits (2^32+pid
 * vale como pid y 2^32 como 0, medido); getpgid y
 * getsid de un pid inexistente o negativo dan -3
 * ESRCH; setpgid con pid o pgid negativo da -22
 * EINVAL, sobre un pid inexistente -3 ESRCH y
 * uniendo a un grupo inexistente o de otra sesion
 * -1 EPERM; el lider de sesion no puede setpgid
 * (-1 EPERM, medido) y el lider de grupo no puede
 * setsid (-1 EPERM, medido); setsid bueno devuelve
 * el pid y deja grupo y sesion en el pid.
 * Limites honestos: todo proceso nace en el grupo y
 * la sesion 1 del init del nucleo (no hay proceso
 * 1 en la tabla de usuario, declarado); todavia no
 * hay hijos (sin clone/fork), asi que setpgid solo
 * mueve al proceso corriente y sobre otro proceso
 * existente da -1 EPERM declarado; sin terminal de
 * control todavia, setsid no adquiere ninguna; el
 * runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 126 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (514-521, la serie
 * siguiente a la de rusage 505-513). */
static const char mensaje[] =
    "cargador: grupos/sesiones Linux verificados en anillo 3\n";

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

__attribute__((used)) long verificar(void)
{
    long pid = llamada(39, 0, 0); /* getpid */

    /* Nacimiento declarado: grupo y sesion 1 del
     * init del nucleo, pid propio mayor que 1. */
    if (pid <= 1
        || llamada(111, 0, 0) != 1       /* getpgrp */
        || llamada(121, 0, 0) != 1       /* getpgid(0) */
        || llamada(121, pid, 0) != 1
        || llamada(124, 0, 0) != 1       /* getsid(0) */
        || llamada(124, pid, 0) != 1)
        return 514; /* nacimiento malo */

    /* pid truncado a int de 32 bits, como Linux. */
    if (llamada(121, 0x100000000L + pid, 0) != 1
        || llamada(124, 0x100000000L + pid, 0) != 1)
        return 515; /* truncamiento malo */

    /* Inexistentes y negativos: -3 ESRCH. */
    if (llamada(121, 999999, 0) != -3
        || llamada(121, -1, 0) != -3
        || llamada(124, 999999, 0) != -3
        || llamada(124, -2, 0) != -3)
        return 516; /* ESRCH malo */

    /* setpgid con errores y sin cambiar el grupo:
     * negativos -22, inexistente -3, grupo que no
     * existe -1. */
    if (llamada(109, 0, -5) != -22
        || llamada(109, -1, 0) != -22
        || llamada(109, 999999, 0) != -3
        || llamada(109, 1, 0) != -3
        || llamada(109, 0, 999999) != -1
        || llamada(111, 0, 0) != 1)
        return 517; /* errores setpgid malos */

    /* Grupo propio: setpgid(0,0) deja pgid = pid,
     * setsid falla por lider de grupo (-1) y volver
     * al grupo 1 de la misma sesion vale. */
    if (llamada(109, 0, 1) != 0
        || llamada(109, 0, 0) != 0
        || llamada(111, 0, 0) != pid
        || llamada(121, 0, 0) != pid
        || llamada(124, 0, 0) != 1
        || llamada(112, 0, 0) != -1      /* setsid */
        || llamada(109, 0, 1) != 0
        || llamada(111, 0, 0) != 1)
        return 518; /* grupo propio malo */

    /* setsid bueno: devuelve el pid y deja grupo y
     * sesion en el pid. */
    if (llamada(112, 0, 0) != pid
        || llamada(111, 0, 0) != pid
        || llamada(121, pid, 0) != pid
        || llamada(124, 0, 0) != pid
        || llamada(124, pid, 0) != pid)
        return 519; /* setsid malo */

    /* Lider de sesion: ni setsid otra vez ni
     * setpgid, ni siquiera a su propio grupo. */
    if (llamada(112, 0, 0) != -1
        || llamada(109, 0, 0) != -1
        || llamada(109, 0, pid) != -1
        || llamada(109, 0, 1) != -1
        || llamada(111, 0, 0) != pid
        || llamada(124, 0, 0) != pid)
        return 520; /* lider de sesion malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 521; /* write final a stdout malo */

    return 126;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 521 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $521, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
