/* Truncar por ruta estilo Linux (M-659):
 * quincuagesima octava pieza de la capa
 * minima de llamadas Linux, tras tiempos
 * de M-653. truncate (76) por ruta,
 * complemento de ftruncate (77) ya
 * existente sobre el memfd, sobre la
 * unica raiz "/" declarada, sin namespace
 * de archivos montado todavia. La raiz es
 * un directorio, asi que no hay exito que
 * fingir: todo lo que resuelve a la raiz
 * da -21 EISDIR, como el Linux real.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): directorio con longitud 0, 5 o
 * enorme (2^62) da -21 EISDIR, tambien
 * ".", "..", enlace a directorio y ruta
 * de directorio con barra final; archivo
 * regular de contraste acepta 5, 0, 100,
 * 2^62 y 2^63-1 con exito y tamano exacto
 * (aqui no hay archivo regular por ruta
 * todavia, declarado); longitud negativa
 * da -22 EINVAL y manda primero, antes de
 * resolver la ruta: directorio, vacia,
 * ausente, nula, mala y no-directorio con
 * -1 dan todos -22; vacia o ausente -2
 * ENOENT, nula o mala -14 EFAULT, fifo y
 * /dev/null -22, componente de mas de 255
 * -36 ENAMETOOLONG, archivo con barra
 * final o como componente -20 ENOTDIR
 * (aqui sin archivo por ruta, lo ausente
 * sigue -2 declarado) y argumentos extra
 * ignorados. Limites honestos: solo la
 * raiz resuelve y es directorio, asi que
 * truncate nunca tiene exito por ruta
 * todavia; el unico archivo regular sigue
 * siendo el memfd por ftruncate; sin
 * persistencia; sin WiFi real todavia.
 * Corre el ultimo, tras TIEMPOS.ELF, y no
 * mueve estado alguno. Sale 148 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (688-694, la serie
 * siguiente a la de tiempos 678-687). */
static const char mensaje[] =
    "cargador: truncar raiz Linux verificado en anillo 3\n";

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
    /* La raiz es directorio: -21 EISDIR con
     * cualquier longitud no negativa, por
     * cualquier nombre que resuelva a ella,
     * y con argumentos extra ignorados. */
    if (linux_syscall6(76, (long)"/", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)"/", 5, 9, 9, 9, 9) != -21
        || linux_syscall6(76, (long)"/", (long)1 << 62, 0, 0, 0, 0)
               != -21
        || linux_syscall6(76, (long)"/", 9223372036854775807L,
                          0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)".", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)"..", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)"//", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)"/./", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(76, (long)"/../", 0, 0, 0, 0, 0) != -21)
        return 688; /* directorio no dio -21 */
    /* Longitud negativa -22 manda primero,
     * antes de resolver la ruta: ni vacia,
     * ni ausente, ni nula, ni mala cambian
     * eso, como el Linux medido. */
    if (linux_syscall6(76, (long)"/", -1, 0, 0, 0, 0) != -22
        || linux_syscall6(76, (long)"/",
                          -9223372036854775807L - 1, 0, 0, 0, 0)
               != -22
        || linux_syscall6(76, (long)"", -1, 0, 0, 0, 0) != -22
        || linux_syscall6(76, (long)"/no659", -1, 0, 0, 0, 0) != -22
        || linux_syscall6(76, 0, -1, 0, 0, 0, 0) != -22
        || linux_syscall6(76, 1, -1, 0, 0, 0, 0) != -22)
        return 689; /* negativa no mando primero */
    /* Vacia, ausente y componente que no
     * resuelve: -2 ENOENT declarado; compo-
     * nente de mas de 255: -36 ENAMETOOLONG. */
    larga[0] = '/';
    for (int i = 1; i < 301; i++)
        larga[i] = 'x';
    larga[301] = 0;
    if (linux_syscall6(76, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(76, (long)"/no659", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(76, (long)"no659", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(76, (long)"...", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(76, (long)"/no659/otro", 0, 0, 0, 0, 0)
               != -2
        || linux_syscall6(76, (long)larga, 0, 0, 0, 0, 0) != -36
        || linux_syscall6(76, (long)larga, -1, 0, 0, 0, 0) != -22)
        return 690; /* ausente/vacia/larga mala */
    /* Ruta nula o mala con longitud valida:
     * -14 EFAULT. */
    if (linux_syscall6(76, 0, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(76, 1, 0, 0, 0, 0, 0) != -14
        || linux_syscall6(76, 0, 5, 0, 0, 0, 0) != -14)
        return 691; /* nula/mala no dio -14 */
    /* Nada se movio: la raiz sigue siendo el
     * directorio 040755 de siempre en stat. */
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 692; /* la raiz se movio */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 693; /* write final a stdout malo */
    return 148;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $694, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
