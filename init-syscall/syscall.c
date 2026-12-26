/* Entrada syscall estilo Linux (M-549): segunda pieza de la
 * capa minima de llamadas Linux que el runtime Go espera,
 * tras la pila de entrada de M-548. Este programa usa la
 * instruccion `syscall` real desde anillo 3, sin pasar por
 * int 0x80 salvo si exit_group volviera (lo que seria un
 * fallo y sale 120): write(1) de un texto conocido
 * verificando el retorno exacto, con centinelas en los
 * registros que Linux preserva (rbx, r12-r15, r8, r9, r10),
 * rsp intacto y DF puesto antes de la llamada para probar
 * que r11 restaura las banderas del usuario; write(2);
 * write a un fd que no existe (-9 EBADF exacto); write con
 * bufer fuera del rango de usuario (-14 EFAULT exacto);
 * numero desconocido 9999 (-38 ENOSYS exacto, sin morir);
 * y exit_group(92) solo si todo lo anterior verifico, con
 * un codigo de fallo distinto por comprobacion (113-119).
 * Limite honesto: prueba write/exit_group/-ENOSYS, no el
 * runtime Go, que aun pide mmap/futex/TLS. */
static const char mensaje[] =
    "cargador: syscall Linux write verificado en anillo 3\n";
static const char mensaje2[] =
    "cargador: syscall Linux write fd 2 verificado\n";

/* syscall Linux cruda: rax=numero, rdi/rsi/rdx argumentos,
 * retorno en rax; rcx y r11 los destruye la instruccion. */
static inline long linux_syscall(long numero, long a, long b, long c)
{
    long r;
    __asm__ volatile("syscall"
                     : "=a"(r)
                     : "a"(numero), "D"(a), "S"(b), "d"(c)
                     : "rcx", "r11", "memory");
    return r;
}

void _start(void);

/* write(1) con centinelas: devuelve 0 si el retorno, los
 * registros preservados, rsp y DF salieron como entraron;
 * 1 si fallo el retorno y 2 si fallo algun centinela/DF. */
__attribute__((used)) long write_con_centinelas(void)
{
    long retorno;
    long mascara = (long)mensaje;
    __asm__ volatile(
        "push %%rbx\n"
        "push %%r12\n"
        "push %%r13\n"
        "push %%r14\n"
        "push %%r15\n"
        "mov %%rsp, %%r10\n"
        "mov $0x1111111111111111, %%rbx\n"
        "mov $0x2222222222222222, %%r12\n"
        "mov $0x3333333333333333, %%r13\n"
        "mov $0x4444444444444444, %%r14\n"
        "mov $0x5555555555555555, %%r15\n"
        "mov $0x6666666666666666, %%r8\n"
        "mov $0x7777777777777777, %%r9\n"
        "std\n"
        "syscall\n"
        "pushfq\n"
        "pop %%rcx\n"
        "cld\n"
        "xor %%esi, %%esi\n"
        "test $0x400, %%rcx\n"
        "jnz 1f\n"
        "or $1, %%esi\n"
        "1:\n"
        "mov $0x1111111111111111, %%rcx\n"
        "cmp %%rcx, %%rbx\n"
        "je 2f\n"
        "or $2, %%esi\n"
        "2:\n"
        "mov $0x2222222222222222, %%rcx\n"
        "cmp %%rcx, %%r12\n"
        "je 3f\n"
        "or $4, %%esi\n"
        "3:\n"
        "mov $0x3333333333333333, %%rcx\n"
        "cmp %%rcx, %%r13\n"
        "je 4f\n"
        "or $8, %%esi\n"
        "4:\n"
        "mov $0x4444444444444444, %%rcx\n"
        "cmp %%rcx, %%r14\n"
        "je 5f\n"
        "or $16, %%esi\n"
        "5:\n"
        "mov $0x5555555555555555, %%rcx\n"
        "cmp %%rcx, %%r15\n"
        "je 6f\n"
        "or $32, %%esi\n"
        "6:\n"
        "mov $0x6666666666666666, %%rcx\n"
        "cmp %%rcx, %%r8\n"
        "je 7f\n"
        "or $64, %%esi\n"
        "7:\n"
        "mov $0x7777777777777777, %%rcx\n"
        "cmp %%rcx, %%r9\n"
        "je 8f\n"
        "or $128, %%esi\n"
        "8:\n"
        "cmp %%r10, %%rsp\n"
        "je 9f\n"
        "or $256, %%esi\n"
        "9:\n"
        "pop %%r15\n"
        "pop %%r14\n"
        "pop %%r13\n"
        "pop %%r12\n"
        "pop %%rbx\n"
        : "=a"(retorno), "+S"(mascara)
        : "a"(1L), "D"(1L),
          "d"((long)sizeof(mensaje) - 1)
        : "rcx", "r11", "r8", "r9", "r10", "memory");
    if (retorno != (long)sizeof(mensaje) - 1)
        return 1;
    if (mascara != 0)
        return 2;
    return 0;
}

__attribute__((used)) long verificar(void)
{
    long r = write_con_centinelas();
    if (r == 1)
        return 113; /* write(1) no devolvio la cuenta exacta */
    if (r == 2)
        return 114; /* centinela, rsp o DF no preservado */
    if (linux_syscall(1, 2, (long)mensaje2,
                      (long)sizeof(mensaje2) - 1)
        != (long)sizeof(mensaje2) - 1)
        return 115; /* write(2) */
    if (linux_syscall(1, 9, (long)mensaje, 4) != -9)
        return 116; /* fd malo no dio -EBADF exacto */
    if (linux_syscall(1, 1, 1, 4) != -14)
        return 117; /* bufer malo no dio -EFAULT exacto */
    if (linux_syscall(9999, 0, 0, 0) != -38)
        return 118; /* desconocida no dio -ENOSYS exacto */
    if (linux_syscall(2, 0, 0, 0) != -14)
        return 119; /* open existe desde M-639: nulo -EFAULT */
    return 92;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 120 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $120, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
