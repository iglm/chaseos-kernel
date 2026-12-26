/* Directorio actual estilo Linux (M-636):
 * cuadragesima octava pieza de la capa minima
 * de llamadas Linux, tras tiempo de M-635.
 * getcwd (79) devuelve la raiz "/" declarada:
 * todavia no hay chdir ni namespace de
 * archivos Linux montado, asi que el
 * directorio de trabajo de todo proceso es la
 * raiz, coherente con newfstatat/statx que ya
 * describen "/" y "." como esa raiz (M-592).
 * Medido con syscall cruda en el Linux real
 * de desarrollo (cwd "/" y "/tmp"): devuelve
 * la longitud con el NUL incluido y escribe
 * la ruta con su NUL; tamano menor que lo
 * necesario da -34 ERANGE sin tocar el
 * destino y manda sobre el puntero (nulo o
 * malo con tamano corto da -34, no -14);
 * con tamano suficiente puntero nulo o malo
 * da -14 EFAULT; el tamano es de 64 bits
 * sin truncar (negativo vale como enorme) y
 * los argumentos extra se ignoran.
 * Limites honestos: sin chdir/fchdir todavia
 * la ruta siempre es "/", el runtime Go
 * todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo
 * eso y sale 138 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (607-613, la serie
 * siguiente a la de tiempo 600-606). */
static const char mensaje[] =
    "cargador: directorio actual Linux verificado en anillo 3\n";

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

static unsigned char buf[16];

__attribute__((used)) long verificar(void)
{
    /* Normal: devuelve 2 ("/" con NUL) y escribe
     * solo esos 2 bytes. */
    for (int i = 0; i < 16; i++)
        buf[i] = 0xaa;
    long r = linux_syscall6(79, (long)buf, 16, 0, 0, 0, 0);
    if (r != 2 || buf[0] != '/' || buf[1] != 0
        || buf[2] != 0xaa)
        return 607; /* getcwd normal malo */
    /* Tamano exacto 2 vale. */
    buf[0] = buf[1] = 0xaa;
    if (linux_syscall6(79, (long)buf, 2, 0, 0, 0, 0) != 2
        || buf[0] != '/' || buf[1] != 0)
        return 608; /* tamano exacto no valio */
    /* Corto: -34 ERANGE sin tocar el destino. */
    buf[0] = buf[1] = 0xaa;
    if (linux_syscall6(79, (long)buf, 1, 0, 0, 0, 0) != -34
        || buf[0] != 0xaa || buf[1] != 0xaa)
        return 609; /* corto no dio -ERANGE intacto */
    if (linux_syscall6(79, (long)buf, 0, 0, 0, 0, 0) != -34
        || buf[0] != 0xaa)
        return 609; /* cero no dio -ERANGE intacto */
    /* Tamano manda sobre el puntero, como el
     * Linux medido: corto con nulo/malo es -34. */
    if (linux_syscall6(79, 0, 1, 0, 0, 0, 0) != -34)
        return 610; /* nulo corto no dio -ERANGE */
    if (linux_syscall6(79, 0x10, 0, 0, 0, 0, 0) != -34)
        return 610; /* malo corto no dio -ERANGE */
    /* Con sitio, nulo o malo es -14 EFAULT. */
    if (linux_syscall6(79, 0, 16, 0, 0, 0, 0) != -14)
        return 611; /* nulo no dio -EFAULT */
    if (linux_syscall6(79, 0x10, 16, 0, 0, 0, 0) != -14)
        return 611; /* malo no dio -EFAULT */
    /* Tamano de 64 bits sin truncar: negativo
     * vale como enorme y 2^32+1 tambien. */
    buf[0] = buf[1] = 0xaa;
    if (linux_syscall6(79, (long)buf, -1, 0, 0, 0, 0) != 2
        || buf[0] != '/' || buf[1] != 0)
        return 612; /* negativo no valio como enorme */
    buf[0] = buf[1] = 0xaa;
    if (linux_syscall6(79, (long)buf, (1L << 32) + 1,
                       0, 0, 0, 0) != 2
        || buf[0] != '/' || buf[1] != 0)
        return 612; /* 2^32+1 se trunco a 1 */
    /* Extra ignorados y desalineado vale. */
    for (int i = 0; i < 16; i++)
        buf[i] = 0xaa;
    if (linux_syscall6(79, (long)(buf + 1), 15,
                       999, -1, 12345, 7) != 2
        || buf[1] != '/' || buf[2] != 0
        || buf[0] != 0xaa || buf[3] != 0xaa)
        return 613; /* extra o desalineado malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 613; /* write final a stdout malo */
    return 138;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 613 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $613, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
