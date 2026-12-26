/* Enlace simbolico estilo Linux (M-668):
 * sexagesima segunda pieza de la capa
 * minima de llamadas Linux, tras
 * renombrar de M-666. symlink (88) y
 * symlinkat (266) sobre la unica raiz
 * "/" declarada, sin namespace de
 * archivos montado todavia: crear el
 * enlace donde la ruta ya existe (la
 * raiz) da -17 EEXIST y no hay nombre
 * nuevo que crear sin fingir.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): linkpath existente da -17
 * por "/", ".", "..", doble barra,
 * barra final, directorio, archivo,
 * enlace y enlace colgante; nombre
 * nuevo real si se crea (tambien
 * colgante, aqui sin namespace sin
 * exito declarado, ausente sigue -2),
 * barra final sobre nombre nuevo -2,
 * archivo como componente -20 ENOTDIR
 * (aqui lo ausente sigue -2 declarado),
 * vacia o ausente -2 ENOENT, nula o
 * mala -14 EFAULT, componente de mas
 * de 255 -36 ENAMETOOLONG (255 exactos
 * si se crea en el real) y argumentos
 * extra ignorados. El objetivo se
 * valida primero y entero: vacio -2,
 * nulo o malo -14 y mas de 4095 bytes
 * -36 (4095 exactos y componente de
 * 300 valen, destino colgante vale),
 * mandando sobre linkpath existente,
 * vacio, nulo o largo y sobre el
 * dirfd. symlinkat: tras el objetivo,
 * linkpath vacia -2 y nula -14 antes
 * que el dirfd, dirfd malo relativo
 * -9 EBADF (tambien con componente
 * largo), absoluto ignora el dirfd,
 * consola relativa -20 ENOTDIR, dirfd
 * de directorio y O_PATH valen y el
 * dirfd se trunca a int. Limites
 * honestos: solo la raiz resuelve y ya
 * existe, sin persistencia; sin WiFi
 * real todavia.
 * Corre el ultimo, tras RENOMBR.ELF, y
 * no mueve estado alguno. Sale 152 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (718-724, la serie
 * siguiente a la de renombrar 711-717). */
static const char mensaje[] =
    "cargador: enlace simbolico raiz Linux verificado en anillo 3\n";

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
static char objetivo[4200];

__attribute__((used)) long verificar(void)
{
    /* symlink: la ruta que resuelve a la
     * raiz ya existe, -17 EEXIST por
     * cualquier forma, con argumentos
     * extra ignorados. */
    if (linux_syscall6(88, (long)"x", (long)"/", 9, 9, 9, 9) != -17
        || linux_syscall6(88, (long)"x", (long)".", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"..", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"//", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"./", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"../", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"/./", 0, 0, 0, 0)
               != -17
        || linux_syscall6(88, (long)"x", (long)"/../", 0, 0, 0, 0)
               != -17)
        return 718; /* symlink no dio -17 */
    /* Ruta vacia, ausente, larga y nula o
     * mala: -2, -36 y -14; componente de
     * 255 exactos ausente sigue -2
     * declarado sin namespace. */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    if (linux_syscall6(88, (long)"x", (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(88, (long)"x", (long)"no668", 0, 0, 0, 0)
               != -2
        || linux_syscall6(88, (long)"x", (long)"/no668", 0, 0, 0, 0)
               != -2
        || linux_syscall6(88, (long)"x", (long)"no668/", 0, 0, 0, 0)
               != -2
        || linux_syscall6(88, (long)"x", (long)"no668/otro", 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(88, (long)"x", (long)larga, 0, 0, 0, 0)
               != -36
        || linux_syscall6(88, (long)"x", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(88, (long)"x", 1, 0, 0, 0, 0) != -14)
        return 719; /* ruta vacia/ausente/larga/nula mala */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(88, (long)"x", (long)larga, 0, 0, 0, 0) != -2)
        return 719; /* 255 exactos ausente no dio -2 */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    /* Objetivo primero y entero: vacio
     * -2, nulo o malo -14 y mas de 4095
     * -36 mandan sobre la ruta; 4095
     * exactos, componente de 300 y
     * destino colgante valen y la raiz
     * sigue -17. */
    for (int i = 0; i < 4096; i++)
        objetivo[i] = 't';
    objetivo[4096] = 0;
    if (linux_syscall6(88, (long)"", (long)".", 0, 0, 0, 0) != -2
        || linux_syscall6(88, 0, (long)".", 0, 0, 0, 0) != -14
        || linux_syscall6(88, 1, (long)".", 0, 0, 0, 0) != -14
        || linux_syscall6(88, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(88, 0, (long)"", 0, 0, 0, 0) != -14
        || linux_syscall6(88, 0, (long)larga, 0, 0, 0, 0) != -14
        || linux_syscall6(88, (long)"", (long)larga, 0, 0, 0, 0)
               != -2
        || linux_syscall6(88, (long)objetivo, (long)".", 0, 0, 0, 0)
               != -36)
        return 720; /* objetivo no mando primero */
    objetivo[4095] = 0;
    if (linux_syscall6(88, (long)objetivo, (long)".", 0, 0, 0, 0)
            != -17
        || linux_syscall6(88, (long)"noexiste668", (long)".", 0, 0,
                          0, 0)
               != -17)
        return 720; /* objetivo valido no dio -17 */
    for (int i = 0; i < 300; i++)
        objetivo[i] = 't';
    objetivo[300] = 0;
    if (linux_syscall6(88, (long)objetivo, (long)".", 0, 0, 0, 0)
        != -17)
        return 720; /* componente 300 objetivo no valio */
    /* symlinkat basico con AT_FDCWD: la
     * raiz ya existe -17, vacia y ausente
     * -2, nula -14, largo -36, objetivo
     * vacio -2 y nulo -14, extra
     * ignorados. */
    if (linux_syscall6(266, (long)"x", -100, (long)".", 9, 9, 9)
               != -17
        || linux_syscall6(266, (long)"x", -100, (long)"/", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", -100, (long)"", 0, 0, 0)
               != -2
        || linux_syscall6(266, (long)"x", -100, (long)"no668", 0,
                          0, 0)
               != -2
        || linux_syscall6(266, (long)"x", -100, 0, 0, 0, 0) != -14
        || linux_syscall6(266, (long)"x", -100, (long)larga, 0, 0,
                          0)
               != -36
        || linux_syscall6(266, (long)"", -100, (long)".", 0, 0, 0)
               != -2
        || linux_syscall6(266, 0, -100, (long)".", 0, 0, 0) != -14)
        return 721; /* symlinkat basico malo */
    /* Dirfd: malo relativo -9 (manda
     * sobre el componente largo), pero
     * ruta vacia o nula -2 y -14 antes
     * que el dirfd y objetivo vacio o
     * nulo antes que ambos, absoluto lo
     * ignora, consola relativa -20. */
    if (linux_syscall6(266, (long)"x", 999, (long)"no668", 0, 0, 0)
               != -9
        || linux_syscall6(266, (long)"x", 999, (long)larga + 1, 0,
                          0, 0)
               != -9
        || linux_syscall6(266, (long)"x", 999, (long)"", 0, 0, 0)
               != -2
        || linux_syscall6(266, (long)"x", 999, 0, 0, 0, 0) != -14
        || linux_syscall6(266, 0, 999, (long)"no668", 0, 0, 0)
               != -14
        || linux_syscall6(266, (long)"", 999, (long)"no668", 0, 0,
                          0)
               != -2
        || linux_syscall6(266, (long)"x", 999, (long)"/", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", 1, (long)".", 0, 0, 0)
               != -20
        || linux_syscall6(266, (long)"x", 1, (long)"", 0, 0, 0)
               != -2
        || linux_syscall6(266, (long)"x", 1, (long)"/", 0, 0, 0)
               != -17)
        return 722; /* dirfd symlinkat malo */
    /* Dirfd de directorio y O_PATH valen,
     * truncado a int; cerrado -9; la raiz
     * sigue intacta 040755 en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(266, (long)"x", fd, (long)".", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", fdp, (long)"..", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", fd + (1L << 32),
                          (long)".", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", (1L << 32) - 100,
                          (long)".", 0, 0, 0)
               != -17
        || linux_syscall6(266, (long)"x", fd, (long)"no668", 0, 0,
                          0)
               != -2
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(266, (long)"x", fd, (long)"no668", 0, 0,
                          0)
               != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 723; /* dirfd valido o raiz cambiada */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 724; /* write final a stdout malo */
    return 152;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $724, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
