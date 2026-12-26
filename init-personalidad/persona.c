/* Personality estilo Linux (M-679):
 * sexagesima novena pieza de la capa minima
 * de llamadas Linux, tras getdents clasico
 * de M-676. personality (135) por proceso:
 * nace en 0 (PER_LINUX), consultar con
 * 0xffffffff devuelve el valor vigente sin
 * cambiarlo, fijar otro valor devuelve el
 * anterior y guarda el nuevo tal cual, el
 * argumento se trunca a 32 bits y los extra
 * se ignoran. Medido con syscall cruda en
 * el Linux real: 1, 8, 0x40000, 0x8000000
 * y 0x7fffffff se guardan enteros, 2^32
 * vale como 0 y -1 en 64 bits vale como la
 * consulta. Limite honesto: el valor se
 * guarda fiel pero todavia no cambia el
 * comportamiento de ninguna otra llamada;
 * sin WiFi real todavia.
 * Corre el ultimo, tras DENTS.ELF. Sale 159
 * por exit_group solo si todo verifico, con
 * codigo de fallo distinto por comprobacion
 * (759-763, la serie siguiente a la de
 * dents 754-758), y restaura 0 al final. */
static const char mensaje[] =
    "cargador: personality Linux verificado en anillo 3\n";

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
    /* Nace en 0 y la consulta no cambia. */
    if (linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(135, -1, 9, 9, 9, 9, 9) != 0)
        return 759; /* no nacio en PER_LINUX */
    /* Fijar devuelve el anterior, extra
     * ignorados, y la consulta lo confirma. */
    if (linux_syscall6(135, 1, 9, 9, 0, 0, 0) != 0
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 1
        || linux_syscall6(135, 8, 0, 0, 0, 0, 0) != 1
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 8)
        return 760; /* anterior o consulta malos */
    /* Valores grandes se guardan enteros. */
    if (linux_syscall6(135, 0x40000, 0, 0, 0, 0, 0) != 8
        || linux_syscall6(135, 0x8000000, 0, 0, 0, 0, 0) != 0x40000
        || linux_syscall6(135, 0x7fffffffL, 0, 0, 0, 0, 0)
               != 0x8000000
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0)
               != 0x7fffffffL)
        return 761; /* valor grande no guardado entero */
    /* Truncado a 32 bits: 2^32 vale 0 y
     * 2^32+5 vale 5. */
    if (linux_syscall6(135, 0x100000000L, 0, 0, 0, 0, 0)
            != 0x7fffffffL
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(135, 0x100000005L, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 5)
        return 762; /* truncado a 32 bits malo */
    /* Restaurar 0 fijo conocido. */
    if (linux_syscall6(135, 0, 0, 0, 0, 0, 0) != 5
        || linux_syscall6(135, 0xffffffffL, 0, 0, 0, 0, 0) != 0)
        return 763; /* no restauro PER_LINUX */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 763; /* write final a stdout malo */
    return 159;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $763, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
