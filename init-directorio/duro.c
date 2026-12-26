/* Enlace duro estilo Linux (M-669):
 * sexagesima tercera pieza de la capa
 * minima de llamadas Linux, tras el
 * enlace simbolico de M-668. link (86)
 * y linkat (265) sobre la unica raiz
 * "/" declarada, sin namespace de
 * archivos montado todavia: la raiz es
 * un directorio y enlazarla duro da
 * -1 EPERM, el destino que ya existe
 * (la raiz) da -17 EEXIST y no hay
 * archivo que enlazar sin fingir.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): archivo a nombre nuevo si
 * se crea (255 exactos tambien) y a
 * existente -17, enlace simbolico sin
 * seguir se copia como enlace y con
 * AT_SYMLINK_FOLLOW se sigue, aqui sin
 * archivos ni enlaces por ruta sin
 * exito declarado; directorio a nombre
 * nuevo -1 EPERM por ".", "..", doble
 * barra y barra final ("/" a nombre
 * nuevo dio -18 EXDEV en el real por
 * cruce de montaje, aqui una sola raiz
 * sin otro montaje declarado -1 para
 * todo lo que resuelve a la raiz),
 * destino existente -17 mandando sobre
 * el -1, destino ausente con barra
 * final o componente despues -2,
 * vacia o ausente -2 ENOENT, nula o
 * mala -14 EFAULT, componente de mas
 * de 255 -36 ENAMETOOLONG y argumentos
 * extra ignorados; la ruta vieja se
 * resuelve antes que la nueva (vieja
 * ausente o larga manda sobre nueva
 * vacia, nula o larga). linkat:
 * banderas truncadas a u32, solo 0 y
 * 0x400 AT_SYMLINK_FOLLOW valen y otra
 * da -22 EINVAL mandando primero
 * incluso con ruta nula o vacia;
 * dirfd malo relativo -9 EBADF en
 * cualquiera de las dos rutas (tambien
 * con componente largo), ruta vacia
 * -2 y nula -14 antes que su dirfd,
 * absoluto ignora el dirfd, consola
 * relativa -20 ENOTDIR, dirfd de
 * directorio y O_PATH valen y el
 * dirfd se trunca a int. Limites
 * honestos: solo la raiz resuelve y es
 * directorio, sin persistencia; sin
 * WiFi real todavia.
 * Corre el ultimo, tras SIMBOL.ELF, y
 * no mueve estado alguno. Sale 153 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (725-731, la serie
 * siguiente a la de simbolico 718-724). */
static const char mensaje[] =
    "cargador: enlace duro raiz Linux verificado en anillo 3\n";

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
    /* link: la raiz es directorio y
     * enlazarla duro a un nombre nuevo
     * da -1 EPERM por cualquier forma,
     * con argumentos extra ignorados. */
    if (linux_syscall6(86, (long)".", (long)"no669", 9, 9, 9, 9)
               != -1
        || linux_syscall6(86, (long)"..", (long)"no669", 0, 0, 0,
                          0)
               != -1
        || linux_syscall6(86, (long)"/", (long)"no669", 0, 0, 0,
                          0)
               != -1
        || linux_syscall6(86, (long)"//", (long)"no669", 0, 0, 0,
                          0)
               != -1
        || linux_syscall6(86, (long)"./", (long)"no669", 0, 0, 0,
                          0)
               != -1
        || linux_syscall6(86, (long)"../", (long)"no669", 0, 0,
                          0, 0)
               != -1
        || linux_syscall6(86, (long)".", (long)"./no669", 0, 0,
                          0, 0)
               != -1
        || linux_syscall6(86, (long)".", (long)"/no669", 0, 0, 0,
                          0)
               != -1)
        return 725; /* link raiz no dio -1 */
    /* Destino que ya existe (la raiz):
     * -17 EEXIST, mandando sobre el -1
     * del directorio. */
    if (linux_syscall6(86, (long)".", (long)".", 0, 0, 0, 0)
               != -17
        || linux_syscall6(86, (long)"/", (long)"/", 0, 0, 0, 0)
               != -17
        || linux_syscall6(86, (long)".", (long)"/", 0, 0, 0, 0)
               != -17
        || linux_syscall6(86, (long)"..", (long)"./", 0, 0, 0, 0)
               != -17)
        return 726; /* destino existente no dio -17 */
    /* Ruta vieja vacia, ausente, larga y
     * nula o mala: -2, -36 y -14; y se
     * resuelve antes que la nueva. */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    if (linux_syscall6(86, (long)"", (long)".", 0, 0, 0, 0) != -2
        || linux_syscall6(86, (long)"no669", (long)".", 0, 0, 0,
                          0)
               != -2
        || linux_syscall6(86, 0, (long)".", 0, 0, 0, 0) != -14
        || linux_syscall6(86, 1, (long)".", 0, 0, 0, 0) != -14
        || linux_syscall6(86, (long)larga, (long)".", 0, 0, 0, 0)
               != -36
        || linux_syscall6(86, (long)"no669", (long)larga, 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(86, (long)larga, (long)"", 0, 0, 0, 0)
               != -36
        || linux_syscall6(86, (long)larga, 0, 0, 0, 0, 0) != -36)
        return 727; /* ruta vieja mala o no mando */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(86, (long)larga, (long)".", 0, 0, 0, 0)
        != -2)
        return 727; /* 255 exactos ausente no dio -2 */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    /* Ruta nueva vacia, nula o mala,
     * larga y ausente con barra: -2,
     * -14 y -36; nombre nuevo de 255
     * exactos vale y la raiz sigue -1. */
    if (linux_syscall6(86, (long)".", (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(86, (long)".", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(86, (long)".", 1, 0, 0, 0, 0) != -14
        || linux_syscall6(86, (long)".", (long)larga, 0, 0, 0, 0)
               != -36
        || linux_syscall6(86, (long)".", (long)"no669/", 0, 0, 0,
                          0)
               != -2
        || linux_syscall6(86, (long)".", (long)"no669/otro", 0,
                          0, 0, 0)
               != -2
        || linux_syscall6(86, (long)".", (long)"no669/.", 0, 0,
                          0, 0)
               != -2)
        return 728; /* ruta nueva mala */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(86, (long)".", (long)larga, 0, 0, 0, 0)
        != -1)
        return 728; /* 255 exactos nuevo no dio -1 */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    /* linkat basico con AT_FDCWD y
     * banderas: solo 0 y 0x400 valen,
     * truncadas a u32, y otra da -22
     * mandando primero. */
    if (linux_syscall6(265, -100, (long)".", -100, (long)"no669",
                       0, 9)
               != -1
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", 0x400, 0)
               != -1
        || linux_syscall6(265, -100, (long)".", -100, (long)".",
                          0, 0)
               != -17
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", 1L << 32, 0)
               != -1
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", (1L << 32) | 0x400, 0)
               != -1
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", 1, 0)
               != -22
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", 0x100, 0)
               != -22
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", -1, 0)
               != -22
        || linux_syscall6(265, -100, (long)".", -100,
                          (long)"no669", 0x401, 0)
               != -22
        || linux_syscall6(265, -100, 0, -100, (long)"no669", 1, 0)
               != -22
        || linux_syscall6(265, -100, (long)"", -100,
                          (long)"no669", 1, 0)
               != -22)
        return 729; /* linkat basico o banderas malas */
    /* Dirfd: malo relativo -9 en
     * cualquiera de las dos rutas, pero
     * ruta vacia o nula -2 y -14 antes
     * que su dirfd y la vieja larga
     * antes que el dirfd nuevo;
     * absoluto lo ignora, consola
     * relativa -20. */
    if (linux_syscall6(265, 999, (long)".", -100, (long)"no669",
                       0, 0)
               != -9
        || linux_syscall6(265, -100, (long)".", 999,
                          (long)"no669", 0, 0)
               != -9
        || linux_syscall6(265, 999, (long)larga, -100,
                          (long)"no669", 0, 0)
               != -9
        || linux_syscall6(265, -100, (long)".", 999, (long)larga,
                          0, 0)
               != -9
        || linux_syscall6(265, 999, (long)"", -100, (long)"no669",
                          0, 0)
               != -2
        || linux_syscall6(265, 999, 0, -100, (long)"no669", 0, 0)
               != -14
        || linux_syscall6(265, -100, (long)".", 999, (long)"", 0,
                          0)
               != -2
        || linux_syscall6(265, -100, (long)".", 999, 0, 0, 0)
               != -14
        || linux_syscall6(265, -100, (long)larga, 999,
                          (long)"no669", 0, 0)
               != -36
        || linux_syscall6(265, 999, (long)"/", 999,
                          (long)"/no669", 0, 0)
               != -1
        || linux_syscall6(265, 1, (long)".", -100, (long)"no669",
                          0, 0)
               != -20
        || linux_syscall6(265, -100, (long)".", 1, (long)"no669",
                          0, 0)
               != -20)
        return 730; /* dirfd linkat malo */
    /* Dirfd de directorio y O_PATH valen,
     * truncado a int; cerrado -9; la raiz
     * sigue intacta 040755 en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(265, fd, (long)".", fd, (long)"no669",
                          0, 0)
               != -1
        || linux_syscall6(265, fdp, (long)"..", fdp,
                          (long)"no669", 0x400, 0)
               != -1
        || linux_syscall6(265, fd + (1L << 32), (long)".",
                          fd + (1L << 32), (long)"no669", 0, 0)
               != -1
        || linux_syscall6(265, (1L << 32) - 100, (long)".",
                          (1L << 32) - 100, (long)"no669", 0, 0)
               != -1
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(265, fd, (long)".", -100,
                          (long)"no669", 0, 0)
               != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0,
                          0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 731; /* dirfd valido o raiz cambiada */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 731; /* write final a stdout malo */
    return 153;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $731, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
