/* Renombrar estilo Linux (M-666):
 * sexagesima primera pieza de la capa
 * minima de llamadas Linux, tras la
 * creacion de directorio de M-663.
 * rename (82), renameat (264) y
 * renameat2 (316) sobre la unica raiz
 * "/" declarada, sin namespace de
 * archivos montado todavia: la raiz no
 * se puede mover ni ser destino, y no
 * hay nombre nuevo que crear sin
 * fingir.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): renombrar "." o ".." a
 * cualquier cosa da -16 EBUSY y tambien
 * cualquier cosa a "." o ".."; "/" a
 * "/" da -16 y "/" a otro nombre -18
 * EXDEV en el real (cruce de montaje;
 * aqui una sola raiz sin otro montaje,
 * se declara -16 EBUSY para todo lo que
 * resuelve a la raiz); directorio o
 * archivo real si se renombra, sobre
 * directorio vacio o archivo se
 * reemplaza, directorio sobre archivo
 * -20 ENOTDIR, archivo sobre directorio
 * -21 EISDIR, enlace se mueve el
 * enlace, aqui sin namespace no hay
 * exito que fingir, declarado; vacia o
 * ausente -2 ENOENT, nula o mala -14
 * EFAULT mandando sobre el ocupado,
 * componente de mas de 255 -36
 * ENAMETOOLONG (255 exactos si vale en
 * el real), archivo como componente
 * -20 ENOTDIR (aqui lo ausente sigue -2
 * declarado) y argumentos extra
 * ignorados. Orden medido: banderas de
 * renameat2 primero, luego ruta vieja
 * (vacia -2 y nula -14 antes que su
 * dirfd), su dirfd, ruta nueva y su
 * dirfd; si cualquiera de las dos
 * resuelve a la raiz, -16 manda sobre
 * el error de la otra ("." a componente
 * largo y componente largo a "." dan
 * -16), y entre ausente y largo manda
 * la vieja. renameat: dirfd malo
 * relativo -9 EBADF (tambien con
 * componente largo), absoluto ignora el
 * dirfd, consola relativa -20 ENOTDIR,
 * dirfd de directorio y O_PATH valen y
 * el dirfd se trunca a int. renameat2:
 * banderas truncadas a u32, validas 0,
 * 1 NOREPLACE, 2 EXCHANGE, 4 WHITEOUT
 * y 5 NOREPLACE+WHITEOUT; 3, 6, 7, 8 y
 * -1 dan -22 EINVAL mandando primero
 * incluso con ruta nula, vacia o dirfd
 * malo, y con banderas validas la raiz
 * sigue -16. Limites honestos: solo la
 * raiz resuelve y no se mueve, sin
 * persistencia; sin WiFi real todavia.
 * Corre el ultimo, tras CREAR.ELF, y
 * no mueve estado alguno. Sale 151 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (711-717, la serie
 * siguiente a la de crear 704-710). */
static const char mensaje[] =
    "cargador: renombrar raiz Linux verificado en anillo 3\n";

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
    /* rename: la raiz no se mueve ni es
     * destino, -16 EBUSY por cualquier
     * nombre que resuelva a ella en
     * cualquiera de los dos lados, con
     * argumentos extra ignorados. */
    if (linux_syscall6(82, (long)"/", (long)"/", 9, 9, 9, 9) != -16
        || linux_syscall6(82, (long)".", (long)".", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"..", (long)"..", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"/", (long)".", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)".", (long)"/", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"//", (long)"no666", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"./", (long)"no666", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"../", (long)"no666", 0, 0, 0,
                          0)
               != -16
        || linux_syscall6(82, (long)"/./", (long)"no666", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"/../", (long)"no666", 0, 0, 0,
                          0)
               != -16
        || linux_syscall6(82, (long)"no666", (long)".", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"no666", (long)"..", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)"no666", (long)"/", 0, 0, 0, 0)
               != -16)
        return 711; /* rename no dio -16 */
    /* Vacia, ausente, largo y nula o mala:
     * -2, -36 y -14; la nula y la vacia
     * mandan sobre el ocupado, el ocupado
     * manda sobre el largo de la otra y
     * entre ausente y largo manda la
     * vieja. */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    if (linux_syscall6(82, (long)"", (long)"no666", 0, 0, 0, 0) != -2
        || linux_syscall6(82, (long)".", (long)"", 0, 0, 0, 0) != -2
        || linux_syscall6(82, (long)"", (long)".", 0, 0, 0, 0) != -2
        || linux_syscall6(82, (long)"no666", (long)"otro666", 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(82, (long)"/no666", (long)"otro666", 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(82, (long)larga, (long)"no666", 0, 0, 0, 0)
               != -36
        || linux_syscall6(82, (long)"no666", (long)larga, 0, 0, 0, 0)
               != -2
        || linux_syscall6(82, (long)".", (long)larga, 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, (long)larga, (long)".", 0, 0, 0, 0)
               != -16
        || linux_syscall6(82, 0, (long)".", 0, 0, 0, 0) != -14
        || linux_syscall6(82, (long)".", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(82, 1, (long)"no666", 0, 0, 0, 0) != -14
        || linux_syscall6(82, (long)"no666", 1, 0, 0, 0, 0) != -14)
        return 712; /* vacia/ausente/larga/nula mala */
    /* renameat basico con AT_FDCWD: la
     * raiz no se mueve -16, vacia y
     * ausente -2, nula -14, largo -36 y
     * extra ignorados. */
    if (linux_syscall6(264, -100, (long)".", -100, (long)".", 9, 9)
               != -16
        || linux_syscall6(264, -100, (long)"/", -100, (long)"no666",
                          0, 0)
               != -16
        || linux_syscall6(264, -100, (long)"", -100, (long)"no666",
                          0, 0)
               != -2
        || linux_syscall6(264, -100, (long)".", -100, (long)"", 0, 0)
               != -2
        || linux_syscall6(264, -100, (long)"no666", -100,
                          (long)"otro666", 0, 0)
               != -2
        || linux_syscall6(264, -100, 0, -100, (long)"no666", 0, 0)
               != -14
        || linux_syscall6(264, -100, (long)".", -100, 0, 0, 0) != -14
        || linux_syscall6(264, -100, (long)larga, -100,
                          (long)"no666", 0, 0)
               != -36)
        return 713; /* renameat basico malo */
    /* Dirfds: malo relativo -9 en
     * cualquiera de los dos lados (manda
     * sobre el componente largo y sobre la
     * ruta nueva nula o vacia si es el
     * viejo), pero vacia o nula vieja -2 y
     * -14 antes que su dirfd, absoluto lo
     * ignora, consola relativa -20. */
    if (linux_syscall6(264, 999, (long)".", -100, (long)"no666", 0,
                       0)
               != -9
        || linux_syscall6(264, -100, (long)".", 999, (long)"no666",
                          0, 0)
               != -9
        || linux_syscall6(264, 999, (long)larga + 1, -100,
                          (long)"no666", 0, 0)
               != -9
        || linux_syscall6(264, -100, (long)".", 999, (long)larga + 1,
                          0, 0)
               != -9
        || linux_syscall6(264, 999, (long)"", -100, (long)"no666", 0,
                          0)
               != -2
        || linux_syscall6(264, 999, 0, -100, (long)"no666", 0, 0)
               != -14
        || linux_syscall6(264, 999, (long)".", -100, (long)"", 0, 0)
               != -9
        || linux_syscall6(264, 999, (long)".", -100, 0, 0, 0) != -9
        || linux_syscall6(264, -100, (long)"", 999, (long)"no666",
                          0, 0)
               != -2
        || linux_syscall6(264, 999, (long)"/", 999, (long)"/", 0, 0)
               != -16
        || linux_syscall6(264, 999, (long)"/", 999, (long)"no666",
                          0, 0)
               != -9
        || linux_syscall6(264, 1, (long)".", -100, (long)"no666", 0,
                          0)
               != -20
        || linux_syscall6(264, -100, (long)".", 1, (long)"no666", 0,
                          0)
               != -20
        || linux_syscall6(264, 1, (long)"", -100, (long)"no666", 0,
                          0)
               != -2
        || linux_syscall6(264, 1, (long)"/", 1, (long)"/", 0, 0)
               != -16)
        return 714; /* dirfd renameat malo */
    /* Dirfd de directorio y O_PATH valen
     * en los dos lados, truncado a int;
     * cerrado -9; la raiz sigue intacta
     * 040755 en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(264, fd, (long)".", fd, (long)".", 0, 0)
               != -16
        || linux_syscall6(264, fdp, (long)".", fdp, (long)"..", 0, 0)
               != -16
        || linux_syscall6(264, fd + (1L << 32), (long)".",
                          fd + (1L << 32), (long)".", 0, 0)
               != -16
        || linux_syscall6(264, fd, (long)"no666", fd,
                          (long)"otro666", 0, 0)
               != -2
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(264, fd, (long)".", -100, (long)"no666",
                          0, 0)
               != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 715; /* dirfd valido o raiz movida */
    /* renameat2: banderas validas 0, 1, 2,
     * 4 y 5 con la raiz -16 y truncadas a
     * u32; invalidas 3, 6, 7, 8 y -1 dan
     * -22 mandando primero incluso con
     * ruta nula, vacia o dirfd malo. */
    if (linux_syscall6(316, -100, (long)".", -100, (long)".", 0, 9)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 1,
                          0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 2,
                          0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 4,
                          0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 5,
                          0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".",
                          0x100000000L, 0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".",
                          0x100000001L, 0)
               != -16
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 3,
                          0)
               != -22
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 6,
                          0)
               != -22
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 7,
                          0)
               != -22
        || linux_syscall6(316, -100, (long)".", -100, (long)".", 8,
                          0)
               != -22
        || linux_syscall6(316, -100, (long)".", -100, (long)".", -1,
                          0)
               != -22
        || linux_syscall6(316, -100, 0, -100, (long)"no666", 8, 0)
               != -22
        || linux_syscall6(316, -100, (long)"", -100, (long)"no666",
                          8, 0)
               != -22
        || linux_syscall6(316, 999, (long)".", -100, (long)"no666",
                          8, 0)
               != -22
        || linux_syscall6(316, -100, (long)"no666", -100,
                          (long)"otro666", 0, 0)
               != -2)
        return 716; /* banderas renameat2 malas */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 717; /* write final a stdout malo */
    return 151;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $717, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
