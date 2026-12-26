/* Acceso a la raiz estilo Linux (M-642):
 * quincuagesima segunda pieza de la capa
 * minima de llamadas Linux, tras listar
 * directorio de M-640. access (21) y
 * faccessat (269) sobre la unica raiz "/"
 * declarada, sin namespace de archivos
 * montado todavia y sin fingir archivos:
 * la raiz existe con modo 040755 y dueno 0,
 * asi que F_OK, R_OK, W_OK y X_OK dan 0.
 * Medido con syscall cruda en el Linux
 * real: modo con bits fuera de 7 (8, -1)
 * -22 EINVAL antes de mirar la ruta o el
 * dirfd, y el modo se trunca a int de 32
 * bits; ruta vacia o ausente -2 ENOENT,
 * nula o mala -14 EFAULT; faccessat
 * relativo con dirfd malo -9 EBADF, con
 * consola -20 ENOTDIR, absoluto ignora el
 * dirfd, vacia da -2 antes que el dirfd y
 * las banderas se ignoran (0x100, 0x200,
 * 0x400 y -1 dan 0 sobre la raiz), como
 * el medido. Limites honestos: solo la
 * raiz resuelve, sin permisos ni usuarios
 * todavia; sin WiFi real todavia.
 * Sale 142 por exit_group solo si todo
 * verifico, con codigo de fallo distinto
 * por comprobacion (637-644, la serie
 * siguiente a la de listar 629-636). */
static const char mensaje[] =
    "cargador: acceso raiz Linux verificado en anillo 3\n";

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
    /* La raiz existe y admite lectura,
     * escritura y ejecucion (040755, dueno 0). */
    if (linux_syscall6(21, (long)"/", 0, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 4, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 2, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 1, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 7, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)".", 0, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"..", 0, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"//", 0, 0, 0, 0, 0) != 0)
        return 637; /* la raiz no respondio acceso */
    /* Modo invalido: -22 antes que la ruta,
     * truncado a int de 32 bits. */
    if (linux_syscall6(21, (long)"/", 8, 0, 0, 0, 0) != -22
        || linux_syscall6(21, (long)"/", -1, 0, 0, 0, 0) != -22
        || linux_syscall6(21, 0, 8, 0, 0, 0, 0) != -22
        || linux_syscall6(21, (long)"/no642", 8, 0, 0, 0, 0) != -22
        || linux_syscall6(21, (long)"/", 0x100000007L, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 0x100000008L, 0, 0, 0, 0) != -22)
        return 638; /* modo invalido mal tratado */
    /* Ruta vacia o ausente -2, nula -14. */
    if (linux_syscall6(21, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(21, (long)"/no642", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(21, 0, 0, 0, 0, 0, 0) != -14)
        return 639; /* ruta mala mal tratada */
    /* faccessat desde AT_FDCWD y banderas
     * ignoradas como en el Linux medido. */
    if (linux_syscall6(269, -100, (long)"/", 7, 0, 0, 0) != 0
        || linux_syscall6(269, -100, (long)".", 0, 0, 0, 0) != 0
        || linux_syscall6(269, -100, (long)"/", 0, 0x100, 0, 0) != 0
        || linux_syscall6(269, -100, (long)"/", 0, 0x200, 0, 0) != 0
        || linux_syscall6(269, -100, (long)"/", 0, 0x400, 0, 0) != 0
        || linux_syscall6(269, -100, (long)"/", 0, -1, 0, 0) != 0)
        return 640; /* faccessat AT_FDCWD malo */
    /* faccessat relativo a un descriptor de
     * la raiz, incluido O_PATH como dirfd. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(269, fd, (long)".", 7, 0, 0, 0) != 0
        || linux_syscall6(269, fdp, (long)".", 0, 0, 0, 0) != 0
        || linux_syscall6(269, fd, (long)"no642", 0, 0, 0, 0) != -2)
        return 641; /* faccessat relativo malo */
    /* dirfd malo -9 relativo, absoluto lo
     * ignora, consola -20, vacia -2 antes. */
    if (linux_syscall6(269, 999, (long)".", 0, 0, 0, 0) != -9
        || linux_syscall6(269, 999, (long)"/", 0, 0, 0, 0) != 0
        || linux_syscall6(269, 1, (long)".", 0, 0, 0, 0) != -20
        || linux_syscall6(269, 999, (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(269, 999, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(269, 999, (long)".", 8, 0, 0, 0) != -22)
        return 642; /* dirfd mal tratado */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 643; /* write final a stdout malo */
    return 142;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $644, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
