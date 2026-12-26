/* Enlace simbolico de la raiz estilo
 * Linux (M-645): quincuagesima cuarta
 * pieza de la capa minima de llamadas
 * Linux, tras statfs de M-643. readlink
 * (89) y readlinkat (267) sobre la unica
 * raiz "/" declarada, sin namespace de
 * archivos montado todavia: la raiz es
 * un directorio, no un enlace simbolico,
 * asi que preguntar su destino da -22
 * EINVAL y no se finge ningun destino.
 * Medido con syscall cruda en el Linux
 * real: "/", ".", ".." y "//" dan -22
 * con bufer valido, nulo o malo y con
 * tamano 0 o negativo (el no-enlace
 * manda sobre el bufer), ruta vacia o
 * ausente -2 ENOENT, nula o mala -14
 * EFAULT, ausente con bufer malo da -2,
 * dirfd malo relativo -9 EBADF incluso
 * con ruta vacia, absoluto ignora el
 * dirfd, consola relativa -20 ENOTDIR
 * pero con ruta vacia -2, dirfd de
 * directorio y O_PATH valen, el dirfd
 * se trunca a int de 32 bits, los
 * argumentos extra se ignoran y un
 * error no toca el bufer. Contraste
 * medido: un enlace real si devuelve su
 * destino truncado al tamano. Limites
 * honestos: solo la raiz resuelve y no
 * hay enlaces todavia, sin permisos ni
 * usuarios; sin WiFi real todavia.
 * Sale 144 por exit_group solo si todo
 * verifico, con codigo de fallo distinto
 * por comprobacion (653-660, la serie
 * siguiente a la de statfs 645-652). */
static const char mensaje[] =
    "cargador: enlace raiz Linux verificado en anillo 3\n";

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
    char buf[64];
    for (int i = 0; i < 64; i++)
        buf[i] = 'A';
    /* La raiz no es enlace: -22 manda sobre
     * bufer y tamano, sin tocar el bufer. */
    if (linux_syscall6(89, (long)"/", (long)buf, 64, 0, 0, 0) != -22
        || linux_syscall6(89, (long)".", (long)buf, 64, 0, 0, 0) != -22
        || linux_syscall6(89, (long)"..", (long)buf, 64, 0, 0, 0) != -22
        || linux_syscall6(89, (long)"//", (long)buf, 64, 123, 456, 0) != -22
        || linux_syscall6(89, (long)"/", 0, 64, 0, 0, 0) != -22
        || linux_syscall6(89, (long)"/", 1, 64, 0, 0, 0) != -22
        || linux_syscall6(89, (long)"/", (long)buf, 0, 0, 0, 0) != -22
        || linux_syscall6(89, (long)"/", (long)buf, -1, 0, 0, 0) != -22
        || buf[0] != 'A' || buf[63] != 'A')
        return 653; /* readlink de la raiz malo */
    /* Ruta mala manda sobre el bufer. */
    if (linux_syscall6(89, (long)"", (long)buf, 64, 0, 0, 0) != -2
        || linux_syscall6(89, (long)"/no645", (long)buf, 64, 0, 0, 0) != -2
        || linux_syscall6(89, (long)"/no645", 1, 64, 0, 0, 0) != -2
        || linux_syscall6(89, 0, (long)buf, 64, 0, 0, 0) != -14
        || linux_syscall6(89, 1, (long)buf, 64, 0, 0, 0) != -14
        || buf[0] != 'A')
        return 654; /* errores de readlink malos */
    /* readlinkat con AT_FDCWD y absoluto. */
    if (linux_syscall6(267, -100, (long)"/", (long)buf, 64, 0, 0) != -22
        || linux_syscall6(267, -100, (long)"..", (long)buf, 64, 0, 0) != -22
        || linux_syscall6(267, -100, (long)"", (long)buf, 64, 0, 0) != -2
        || linux_syscall6(267, -100, 0, (long)buf, 64, 0, 0) != -14
        || linux_syscall6(267, 999, (long)"/", (long)buf, 64, 0, 0) != -22
        || linux_syscall6(267, 0x100000000L - 100, (long)"/",
                          (long)buf, 64, 0, 0) != -22)
        return 655; /* readlinkat FDCWD malo */
    /* Dirfd malo relativo -9 incluso vacia,
     * consola -20 pero vacia -2, nula -14. */
    if (linux_syscall6(267, 999, (long)".", (long)buf, 64, 0, 0) != -9
        || linux_syscall6(267, 999, (long)"", (long)buf, 64, 0, 0) != -9
        || linux_syscall6(267, 999, 0, (long)buf, 64, 0, 0) != -14
        || linux_syscall6(267, 0, (long)".", (long)buf, 64, 0, 0) != -20
        || linux_syscall6(267, 0, (long)"", (long)buf, 64, 0, 0) != -2
        || linux_syscall6(267, 0, (long)"/", (long)buf, 64, 0, 0) != -22)
        return 656; /* dirfd de readlinkat malo */
    /* Dirfd de directorio y O_PATH valen;
     * ausente relativo -2; cerrado -9. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(267, fd, (long)".", (long)buf, 64, 0, 0) != -22
        || linux_syscall6(267, fdp, (long)".", (long)buf, 64, 0, 0) != -22
        || linux_syscall6(267, fd, (long)"no645", (long)buf, 64, 0, 0) != -2
        || linux_syscall6(267, fd, (long)"", (long)buf, 64, 0, 0) != -2
        || buf[0] != 'A')
        return 657; /* readlinkat con dirfd malo */
    if (linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(267, fd, (long)".", (long)buf, 64, 0, 0) != -9)
        return 658; /* readlinkat cerrado malo */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 659; /* write final a stdout malo */
    return 144;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $660, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
