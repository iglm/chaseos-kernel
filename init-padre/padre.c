/* Padre del proceso estilo Linux (M-629):
 * cuadragesima primera pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras la mascara de creacion de M-622. Es
 * getppid (110): devuelve el pid del padre y
 * nunca da error; los argumentos se ignoran,
 * como el Linux real medido con syscall cruda
 * en esta maquina (raw 110 con argumentos
 * basura devuelve el mismo padre que sin
 * ellos). Aqui todo proceso nace con padre 1,
 * el init del nucleo que lo lanza desde el
 * cargador, declarado: todavia no hay fork que
 * cree hijos de un proceso de usuario ni
 * reparentado que mover, y nada se hereda del
 * hueco reciclado; coincide con el grupo y la
 * sesion 1 con que nace desde M-610. Sin
 * proceso corriente el nucleo devuelve 0, como
 * el init en Linux, declarado.
 * Limites honestos: el padre se guarda por
 * proceso y se relee exacto, pero todavia no
 * hay jerarquia real de procesos, ni wait que
 * recoja hijos, ni senal al morir el padre; el
 * runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena
 * mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 131 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (554-561, la serie
 * siguiente a la de umask 546-553). */
static const char mensaje[] =
    "cargador: padre Linux verificado en anillo 3\n";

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

__attribute__((used)) long verificar(void)
{
    long padre = linux_syscall6(110, 0, 0, 0, 0, 0, 0);
    long propio = linux_syscall6(39, 0, 0, 0, 0, 0, 0);

    /* Nace con padre 1, el init del nucleo. */
    if (padre != 1)
        return 554; /* padre de nacimiento malo */
    /* El propio pid no es el padre ni es 1: este
     * programa no es el init. */
    if (propio <= 1 || propio == padre)
        return 555; /* pid propio malo */
    /* Grupo y sesion de nacimiento tambien son 1
     * (M-610): padre, grupo y sesion coinciden. */
    if (linux_syscall6(111, 0, 0, 0, 0, 0, 0) != padre)
        return 556; /* getpgrp no coincide con padre */
    if (linux_syscall6(124, 0, 0, 0, 0, 0, 0) != padre)
        return 557; /* getsid no coincide con padre */
    /* Argumentos basura ignorados, como Linux. */
    if (linux_syscall6(110, 999, -1, 12345, -7, 42, -99)
        != padre)
        return 558; /* argumentos no ignorados */
    /* Estable entre llamadas y sin error. */
    if (linux_syscall6(110, 0, 0, 0, 0, 0, 0) != padre)
        return 559; /* padre no estable */
    if (linux_syscall6(39, 0, 0, 0, 0, 0, 0) != propio)
        return 560; /* pid propio no estable */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 561; /* write final a stdout malo */
    return 131;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 561 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $561, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
