/* Sistema de archivos de la raiz estilo
 * Linux (M-643): quincuagesima tercera
 * pieza de la capa minima de llamadas
 * Linux, tras acceso de M-642. statfs
 * (137) y fstatfs (138) sobre la unica
 * raiz "/" declarada, sin namespace de
 * archivos montado todavia: se declara
 * un sistema pseudo en memoria tipo
 * ramfs (tipo 0x858458f6), bloque y
 * fragmento de 4096, conteos de bloques
 * e inodos en 0 como el proc medido (sin
 * fingir capacidad), fsid 1,0, nombre
 * maximo 255 (el limite de componente
 * del resolvedor de M-637), banderas y
 * reserva en 0. Medido con syscall cruda
 * en el Linux real: ruta vacia o ausente
 * -2 ENOENT, nula o mala -14 EFAULT,
 * destino nulo o malo -14, ausente con
 * destino malo da -2 (la ruta manda),
 * descriptor malo -9 EBADF y manda sobre
 * el destino, descriptor O_PATH y
 * consola valen, el descriptor se trunca
 * a int de 32 bits, los argumentos extra
 * se ignoran y un error no toca el
 * destino. Limites honestos: solo la
 * raiz resuelve y todo descriptor valido
 * describe ese mismo sistema declarado,
 * sin permisos ni usuarios todavia; sin
 * WiFi real todavia.
 * Sale 143 por exit_group solo si todo
 * verifico, con codigo de fallo distinto
 * por comprobacion (645-652, la serie
 * siguiente a la de acceso 637-644). */
static const char mensaje[] =
    "cargador: statfs raiz Linux verificado en anillo 3\n";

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

/* struct statfs x86-64: 120 bytes, 15 long;
 * f_fsid son dos int en el long 7. */
static int campos_ok(const long *s)
{
    return s[0] == 0x858458f6L /* ramfs declarado */
        && s[1] == 4096 && s[2] == 0 && s[3] == 0
        && s[4] == 0 && s[5] == 0 && s[6] == 0
        && s[7] == 1 && s[8] == 255 && s[9] == 4096
        && s[10] == 0 && s[11] == 0 && s[12] == 0
        && s[13] == 0 && s[14] == 0;
}

__attribute__((used)) long verificar(void)
{
    long s[15];
    for (int i = 0; i < 15; i++)
        s[i] = -1;
    if (linux_syscall6(137, (long)"/", (long)s, 0, 0, 0, 0) != 0
        || !campos_ok(s)
        || linux_syscall6(137, (long)".", (long)s, 0, 0, 0, 0) != 0
        || !campos_ok(s)
        || linux_syscall6(137, (long)"..", (long)s, 0, 0, 0, 0) != 0
        || linux_syscall6(137, (long)"//", (long)s, 123, 456, 0, 0) != 0
        || !campos_ok(s))
        return 645; /* statfs de la raiz malo */
    /* Ruta mala y destino malo, con la ruta
     * mandando y sin tocar el destino. */
    for (int i = 0; i < 15; i++)
        s[i] = 0x4141414141414141L;
    if (linux_syscall6(137, (long)"", (long)s, 0, 0, 0, 0) != -2
        || linux_syscall6(137, (long)"/no643", (long)s, 0, 0, 0, 0) != -2
        || linux_syscall6(137, 0, (long)s, 0, 0, 0, 0) != -14
        || linux_syscall6(137, (long)"/", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(137, (long)"/", 1, 0, 0, 0, 0) != -14
        || linux_syscall6(137, (long)"/no643", 1, 0, 0, 0, 0) != -2
        || s[0] != 0x4141414141414141L
        || s[14] != 0x4141414141414141L)
        return 646; /* errores de statfs malos */
    /* fstatfs sobre descriptor de la raiz,
     * O_PATH y consola: mismo sistema. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(138, fd, (long)s, 0, 0, 0, 0) != 0
        || !campos_ok(s)
        || linux_syscall6(138, fdp, (long)s, 0, 0, 0, 0) != 0
        || linux_syscall6(138, 0, (long)s, 0, 0, 0, 0) != 0
        || linux_syscall6(138, 1, (long)s, 0, 0, 0, 0) != 0
        || !campos_ok(s))
        return 647; /* fstatfs valido malo */
    /* Descriptor malo -9 mandando sobre el
     * destino, destino malo -14, truncado. */
    for (int i = 0; i < 15; i++)
        s[i] = 0x4242424242424242L;
    if (linux_syscall6(138, 999, (long)s, 0, 0, 0, 0) != -9
        || linux_syscall6(138, 999, 1, 0, 0, 0, 0) != -9
        || linux_syscall6(138, fd, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(138, fd, 1, 0, 0, 0, 0) != -14
        || s[0] != 0x4242424242424242L
        || linux_syscall6(138, 0x100000000L | fdp, (long)s, 0, 0, 0, 0) != 0
        || !campos_ok(s))
        return 648; /* errores de fstatfs malos */
    /* Descriptor cerrado: -9. */
    if (linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(138, fd, (long)s, 0, 0, 0, 0) != -9)
        return 649; /* fstatfs cerrado malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 651; /* write final a stdout malo */
    return 143;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $652, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
