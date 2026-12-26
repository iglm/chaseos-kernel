/* Borrado de la raiz estilo Linux
 * (M-662): quincuagesima novena pieza de
 * la capa minima de llamadas Linux, tras
 * truncar de M-659. rmdir (84), unlink
 * (87) y unlinkat (263) sobre la unica
 * raiz "/" declarada, sin namespace de
 * archivos montado todavia: la raiz es
 * el unico directorio y no hay nada que
 * borrar sin fingir, asi que ninguna de
 * las tres tiene exito todavia.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): unlink de directorio da -21
 * EISDIR por "/", ".", "..", "//",
 * "/./", "/../" y barra final, y un
 * enlace a directorio si se borra (aqui
 * no hay enlaces todavia, declarado);
 * rmdir distingue la forma del ultimo
 * componente: solo barras ("/", "//")
 * da -16 EBUSY, "." al final (".",
 * "/.", "./", "./.") da -22 EINVAL y
 * ".." al final ("..", "/..", "../",
 * "./..") da -39 ENOTEMPTY, tambien
 * con dirfd de directorio en unlinkat
 * con AT_REMOVEDIR; directorio vacio
 * real si se borra y archivo regular
 * si se borra con unlink (aqui no hay
 * ninguno por ruta, declarado); vacia
 * o ausente -2 ENOENT, nula o mala -14
 * EFAULT, componente de mas de 255 -36
 * ENAMETOOLONG, archivo como componente
 * o con barra final -20 ENOTDIR (aqui
 * lo ausente sigue -2 declarado) y
 * argumentos extra ignorados.
 * unlinkat: banderas truncadas a int,
 * solo 0x200 AT_REMOVEDIR vale y otra
 * da -22 mandando primero incluso con
 * ruta nula o ausente; dirfd malo
 * relativo -9 EBADF pero vacia -2 antes
 * que el dirfd, absoluto ignora el
 * dirfd, nula -14 antes que el dirfd,
 * consola relativa -20 ENOTDIR, dirfd
 * de directorio y O_PATH valen y el
 * dirfd se trunca a int. Limites
 * honestos: solo la raiz resuelve y es
 * directorio, sin persistencia; sin
 * WiFi real todavia. Corre el ultimo,
 * tras TRUNCAR.ELF, y no mueve estado
 * alguno. Sale 149 por exit_group solo
 * si todo verifico, con codigo de fallo
 * distinto por comprobacion (695-703,
 * la serie siguiente a la de truncar
 * 688-694). */
static const char mensaje[] =
    "cargador: borrado raiz Linux verificado en anillo 3\n";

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

static unsigned char buf[256];
static char larga[320];

__attribute__((used)) long verificar(void)
{
    /* unlink: la raiz es directorio, -21
     * EISDIR por cualquier nombre que
     * resuelva a ella, extra ignorados. */
    if (linux_syscall6(87, (long)"/", 9, 9, 9, 9, 9) != -21
        || linux_syscall6(87, (long)".", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(87, (long)"..", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(87, (long)"//", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(87, (long)"/./", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(87, (long)"/../", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(87, (long)"./..", 0, 0, 0, 0, 0) != -21)
        return 695; /* unlink no dio -21 */
    /* rmdir distingue la forma del ultimo
     * componente: solo barras -16 EBUSY,
     * "." al final -22, ".." -39. */
    if (linux_syscall6(84, (long)"/", 9, 9, 9, 9, 9) != -16
        || linux_syscall6(84, (long)"//", 0, 0, 0, 0, 0) != -16
        || linux_syscall6(84, (long)".", 0, 0, 0, 0, 0) != -22
        || linux_syscall6(84, (long)"/.", 0, 0, 0, 0, 0) != -22
        || linux_syscall6(84, (long)"./", 0, 0, 0, 0, 0) != -22
        || linux_syscall6(84, (long)"./.", 0, 0, 0, 0, 0) != -22
        || linux_syscall6(84, (long)"../.", 0, 0, 0, 0, 0) != -22
        || linux_syscall6(84, (long)"..", 0, 0, 0, 0, 0) != -39
        || linux_syscall6(84, (long)"/..", 0, 0, 0, 0, 0) != -39
        || linux_syscall6(84, (long)"../", 0, 0, 0, 0, 0) != -39
        || linux_syscall6(84, (long)"./..", 0, 0, 0, 0, 0) != -39
        || linux_syscall6(84, (long)"../..", 0, 0, 0, 0, 0) != -39)
        return 696; /* rmdir no distinguio forma */
    /* Vacia, ausente y componente que no
     * resuelve: -2; largo: -36; nula o
     * mala: -14, en las tres llamadas. */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    if (linux_syscall6(87, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(84, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(87, (long)"/no662", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(84, (long)"no662", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(87, (long)"...", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(84, (long)"/no662/otro", 0, 0, 0, 0, 0)
               != -2
        || linux_syscall6(87, (long)larga, 0, 0, 0, 0, 0) != -36
        || linux_syscall6(84, (long)larga, 0, 0, 0, 0, 0) != -36
        || linux_syscall6(87, 0, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(84, 1, 0, 0, 0, 0, 0) != -14)
        return 697; /* ausente/vacia/larga/nula mala */
    /* unlinkat sin banderas es unlink y
     * con AT_REMOVEDIR es rmdir, tambien
     * con AT_FDCWD; extra ignorados. */
    if (linux_syscall6(263, -100, (long)"/", 0, 9, 9, 9) != -21
        || linux_syscall6(263, -100, (long)"/", 0x200, 0, 0, 0)
               != -16
        || linux_syscall6(263, -100, (long)".", 0x200, 0, 0, 0)
               != -22
        || linux_syscall6(263, -100, (long)"..", 0x200, 0, 0, 0)
               != -39
        || linux_syscall6(263, -100, (long)".", 0, 0, 0, 0) != -21
        || linux_syscall6(263, -100, (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(263, -100, (long)"", 0x200, 0, 0, 0)
               != -2
        || linux_syscall6(263, -100, (long)"/no662", 0, 0, 0, 0)
               != -2
        || linux_syscall6(263, -100, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(263, -100, (long)larga, 0, 0, 0, 0)
               != -36)
        return 698; /* unlinkat basico malo */
    /* Banderas: solo 0x200, truncadas a
     * int, y mandan primero incluso con
     * ruta nula o ausente. */
    if (linux_syscall6(263, -100, (long)"/", 1, 0, 0, 0) != -22
        || linux_syscall6(263, -100, (long)"/", 0x100, 0, 0, 0)
               != -22
        || linux_syscall6(263, -100, (long)"/", -1, 0, 0, 0)
               != -22
        || linux_syscall6(263, -100, (long)"/no662", 0x201, 0, 0, 0)
               != -22
        || linux_syscall6(263, -100, 0, 1, 0, 0, 0) != -22
        || linux_syscall6(263, -100, (long)"/",
                          (long)((1UL << 32) | 0x200), 0, 0, 0)
               != -16)
        return 699; /* banderas unlinkat malas */
    /* Dirfd: malo relativo -9 pero vacia
     * -2 antes, absoluto lo ignora, nula
     * -14 antes, consola relativa -20. */
    if (linux_syscall6(263, 999, (long)".", 0, 0, 0, 0) != -9
        || linux_syscall6(263, 999, (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(263, 999, (long)"/", 0, 0, 0, 0) != -21
        || linux_syscall6(263, 999, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(263, 1, (long)".", 0, 0, 0, 0) != -20
        || linux_syscall6(263, 1, (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(263, 1, (long)"/", 0x200, 0, 0, 0)
               != -16)
        return 700; /* dirfd unlinkat malo */
    /* Dirfd de directorio y O_PATH valen,
     * truncado a int; cerrado -9; la raiz
     * sigue intacta 040755 en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(263, fd, (long)".", 0x200, 0, 0, 0)
               != -22
        || linux_syscall6(263, fd, (long)"..", 0x200, 0, 0, 0)
               != -39
        || linux_syscall6(263, fdp, (long)".", 0, 0, 0, 0) != -21
        || linux_syscall6(263, fd + (1L << 32), (long)".", 0x200,
                          0, 0, 0)
               != -22
        || linux_syscall6(263, fd, (long)"no662", 0, 0, 0, 0)
               != -2
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(263, fd, (long)".", 0, 0, 0, 0) != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 701; /* dirfd valido o raiz movida */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 702; /* write final a stdout malo */
    return 149;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $703, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
