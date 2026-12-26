/* Creacion de directorio estilo Linux
 * (M-663): sexagesima pieza de la capa
 * minima de llamadas Linux, tras el
 * borrado de M-662. mkdir (83) y
 * mkdirat (258) sobre la unica raiz
 * "/" declarada, sin namespace de
 * archivos montado todavia: todo lo
 * que resuelve a la raiz ya existe y
 * da -17 EEXIST, y no hay directorio
 * nuevo que crear sin fingir.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): mkdir de existente da -17
 * EEXIST por "/", ".", "..", "//",
 * "/./", "/../", "./", "../" y barra
 * final, tambien sobre archivo regular
 * y enlace a directorio, y el modo se
 * ignora si ya existe (0, 0777,
 * 0107777, -1 y enorme dan todos -17);
 * directorio nuevo real si se crea con
 * modo & ~umask (0777 con umask 022
 * queda 0755, con umask 077 queda
 * 0700, modo 0 queda 0, -1 y 0107777
 * quedan 01755 con umask 022: el
 * sticky se guarda y setuid/setgid se
 * quitan), aqui sin namespace no hay
 * exito que fingir, declarado; vacia
 * o ausente -2 ENOENT, nula o mala
 * -14 EFAULT, componente de mas de
 * 255 -36 ENAMETOOLONG (255 exactos
 * si se crea en el real), archivo como
 * componente -20 ENOTDIR y archivo con
 * barra final -17 (aqui lo ausente
 * sigue -2 declarado) y argumentos
 * extra ignorados. mkdirat: dirfd
 * malo relativo -9 EBADF (tambien con
 * componente largo: el dirfd manda
 * sobre el -36), pero vacia -2 antes
 * que el dirfd, absoluto ignora el
 * dirfd, nula o mala -14 antes,
 * consola relativa -20 ENOTDIR,
 * dirfd de directorio y O_PATH valen
 * y el dirfd se trunca a int. Limites
 * honestos: solo la raiz resuelve y
 * ya existe, sin persistencia; sin
 * WiFi real todavia. Corre el ultimo,
 * tras BORRAR.ELF, y no mueve estado
 * alguno. Sale 150 por exit_group solo
 * si todo verifico, con codigo de fallo
 * distinto por comprobacion (704-710,
 * la serie siguiente a la de borrar
 * 695-703). */
static const char mensaje[] =
    "cargador: creacion directorio raiz Linux verificado en anillo 3\n";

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
    /* mkdir: la raiz ya existe, -17
     * EEXIST por cualquier nombre que
     * resuelva a ella, con el modo que
     * sea (se ignora si ya existe) y
     * argumentos extra ignorados. */
    if (linux_syscall6(83, (long)"/", 0755, 9, 9, 9, 9) != -17
        || linux_syscall6(83, (long)".", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"..", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"//", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/./", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/../", 0755, 0, 0, 0, 0)
               != -17
        || linux_syscall6(83, (long)"./", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"../", 0755, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/.", 0, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/..", 0777, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/", 0107777, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/", -1, 0, 0, 0, 0) != -17
        || linux_syscall6(83, (long)"/", 0x7fffffffL, 0, 0, 0, 0)
               != -17
        || linux_syscall6(83, (long)".", -1, 0, 0, 0, 0) != -17)
        return 704; /* mkdir no dio -17 */
    /* Vacia, ausente y componente que no
     * resuelve: -2 (sin namespace no se
     * finge la creacion); largo: -36;
     * nula o mala: -14. */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    if (linux_syscall6(83, (long)"", 0755, 0, 0, 0, 0) != -2
        || linux_syscall6(83, (long)"/no663", 0755, 0, 0, 0, 0) != -2
        || linux_syscall6(83, (long)"no663", 0755, 0, 0, 0, 0) != -2
        || linux_syscall6(83, (long)"...", 0755, 0, 0, 0, 0) != -2
        || linux_syscall6(83, (long)"/no663/otro", 0755, 0, 0, 0, 0)
               != -2
        || linux_syscall6(83, (long)larga, 0755, 0, 0, 0, 0) != -36
        || linux_syscall6(83, 0, 0755, 0, 0, 0, 0) != -14
        || linux_syscall6(83, 1, 0755, 0, 0, 0, 0) != -14)
        return 705; /* ausente/vacia/larga/nula mala */
    /* mkdirat basico con AT_FDCWD: la
     * raiz ya existe -17, modo ignorado,
     * vacia/ausente -2, nula -14, largo
     * -36 y extra ignorados. */
    if (linux_syscall6(258, -100, (long)"/", 0755, 9, 9, 9) != -17
        || linux_syscall6(258, -100, (long)".", 0, 0, 0, 0) != -17
        || linux_syscall6(258, -100, (long)"..", -1, 0, 0, 0) != -17
        || linux_syscall6(258, -100, (long)"", 0755, 0, 0, 0) != -2
        || linux_syscall6(258, -100, (long)"/no663", 0755, 0, 0, 0)
               != -2
        || linux_syscall6(258, -100, 0, 0755, 0, 0, 0) != -14
        || linux_syscall6(258, -100, (long)larga, 0755, 0, 0, 0)
               != -36)
        return 706; /* mkdirat basico malo */
    /* Dirfd: malo relativo -9 (manda
     * sobre el componente largo) pero
     * vacia -2 antes, absoluto lo ignora,
     * nula o mala -14 antes, consola
     * relativa -20. */
    if (linux_syscall6(258, 999, (long)".", 0755, 0, 0, 0) != -9
        || linux_syscall6(258, 999, (long)larga + 1, 0755, 0, 0, 0)
               != -9
        || linux_syscall6(258, 999, (long)"", 0755, 0, 0, 0) != -2
        || linux_syscall6(258, 999, (long)"/", 0755, 0, 0, 0) != -17
        || linux_syscall6(258, 999, 0, 0755, 0, 0, 0) != -14
        || linux_syscall6(258, 999, 1, 0755, 0, 0, 0) != -14
        || linux_syscall6(258, 1, (long)".", 0755, 0, 0, 0) != -20
        || linux_syscall6(258, 1, (long)"", 0755, 0, 0, 0) != -2
        || linux_syscall6(258, 1, (long)"/", 0755, 0, 0, 0) != -17)
        return 707; /* dirfd mkdirat malo */
    /* Dirfd de directorio y O_PATH valen,
     * truncado a int; cerrado -9; la raiz
     * sigue intacta 040755 en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(258, fd, (long)".", 0755, 0, 0, 0) != -17
        || linux_syscall6(258, fd, (long)"..", 0755, 0, 0, 0) != -17
        || linux_syscall6(258, fdp, (long)".", 0755, 0, 0, 0) != -17
        || linux_syscall6(258, fd + (1L << 32), (long)".", 0755,
                          0, 0, 0)
               != -17
        || linux_syscall6(258, fd, (long)"no663", 0755, 0, 0, 0)
               != -2
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(258, fd, (long)".", 0755, 0, 0, 0) != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 708; /* dirfd valido o raiz movida */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 709; /* write final a stdout malo */
    return 150;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $710, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
