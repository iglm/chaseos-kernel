/* Identidad guardada estilo Linux (M-634):
 * cuadragesima sexta pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras grupos suplementarios de M-633. Son
 * getresuid (118) y getresgid (120): identidad
 * real, efectiva y guardada del proceso. Sin
 * sistema de usuarios todavia las tres son 0,
 * coherentes con getuid/geteuid/getgid/getegid
 * 0 de M-570, declarado sin fingir usuarios ni
 * setuid. Semantica medida con syscall cruda
 * en el Linux real de desarrollo (uid/gid 0):
 * devuelve 0 y escribe 0,0,0; puntero nulo o
 * malo da -14 EFAULT; escribe en orden, asi
 * que si el segundo o el tercero es malo los
 * anteriores ya quedaron escritos y los
 * siguientes no se tocan; el mismo puntero
 * tres veces vale; argumentos extra se
 * ignoran. Limites honestos: no hay usuarios,
 * ni setuid/setgid todavia, y ningun permiso
 * consulta esta identidad; el runtime Go
 * todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 136 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (593-599, la serie
 * siguiente a la de grupos 585-592). */
static const char mensaje[] =
    "cargador: identidad guardada Linux verificada en anillo 3\n";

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

static unsigned int r, e, s;

__attribute__((used)) long verificar(void)
{
    /* getresuid: 0,0,0 declarado sin usuarios. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(118, (long)&r, (long)&e, (long)&s, 0, 0, 0) != 0)
        return 593; /* getresuid fallo */
    if (r != 0 || e != 0 || s != 0)
        return 593; /* getresuid no dio 0,0,0 */
    /* getresgid: 0,0,0 declarado sin usuarios. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(120, (long)&r, (long)&e, (long)&s, 0, 0, 0) != 0)
        return 594; /* getresgid fallo */
    if (r != 0 || e != 0 || s != 0)
        return 594; /* getresgid no dio 0,0,0 */
    /* Nulos: -14 EFAULT, sin tocar los demas. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(118, 0, (long)&e, (long)&s, 0, 0, 0) != -14)
        return 595; /* nulo primero no dio -EFAULT */
    if (e != 0xdead0000u || s != 0xdead0000u)
        return 595; /* nulo primero toco los demas */
    if (linux_syscall6(118, 0, 0, 0, 0, 0, 0) != -14)
        return 595; /* todos nulos no dio -EFAULT */
    /* Malo en el medio: -14, el primero ya
     * escrito y el tercero intacto, en orden
     * como el Linux real medido. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(118, (long)&r, 0x10, (long)&s, 0, 0, 0) != -14)
        return 596; /* malo segundo no dio -EFAULT */
    if (r != 0 || s != 0xdead0000u)
        return 596; /* orden de escritura distinto */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(120, (long)&r, 0x10, (long)&s, 0, 0, 0) != -14)
        return 596; /* gid malo segundo no dio -EFAULT */
    if (r != 0 || s != 0xdead0000u)
        return 596; /* gid orden de escritura distinto */
    /* Malo al final: -14, los dos primeros ya
     * escritos como el Linux real medido. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(118, (long)&r, (long)&e, 0x10, 0, 0, 0) != -14)
        return 597; /* malo tercero no dio -EFAULT */
    if (r != 0 || e != 0)
        return 597; /* los primeros no quedaron escritos */
    /* El mismo puntero tres veces vale. */
    r = 0xdead0000u;
    if (linux_syscall6(118, (long)&r, (long)&r, (long)&r, 0, 0, 0) != 0)
        return 598; /* alias fallo */
    if (r != 0)
        return 598; /* alias no dio 0 */
    /* Argumentos extra se ignoran. */
    r = e = s = 0xdead0000u;
    if (linux_syscall6(120, (long)&r, (long)&e, (long)&s, 999, 888, 777) != 0)
        return 599; /* extra no se ignoraron */
    if (r != 0 || e != 0 || s != 0)
        return 599; /* con extra no dio 0,0,0 */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 599; /* write final a stdout malo */
    return 136;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 599 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $599, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
