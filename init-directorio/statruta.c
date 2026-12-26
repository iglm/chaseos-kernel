/* Metadatos por ruta estilo Linux
 * (M-674): sexagesima sexta pieza de
 * la capa minima de llamadas Linux,
 * tras creat de M-672. stat (4) y
 * lstat (6) sobre la unica raiz "/"
 * declarada, sin namespace de
 * archivos montado todavia: la raiz
 * no es enlace simbolico, asi que
 * ambas describen lo mismo, el
 * directorio raiz 040755 ya descrito
 * por newfstatat/statx. Medido con
 * syscall cruda en el Linux real
 * sobre directorio temporal propio
 * (uid 0): directorio 0 por "/",
 * ".", "..", doble barra, barra
 * final, "/." y "/..", identico en
 * stat y lstat; archivo real 0 con
 * su modo y tamano, enlace stat lo
 * sigue y lstat describe el enlace
 * 0120777, colgante stat -2 y lstat
 * 0 (aqui sin namespace ni enlaces
 * por ruta, ausente sigue -2 en
 * ambas declarado), archivo con
 * barra final o como componente -20
 * ENOTDIR en el real (aqui lo
 * ausente sigue -2 declarado),
 * vacia o ausente -2 ENOENT, nula o
 * mala -14 EFAULT, componente de
 * mas de 255 -36 ENAMETOOLONG, 255
 * exactos ausente -2, destino nulo
 * o malo -14 pero solo tras
 * resolver la ruta: ruta ausente,
 * vacia o larga con destino malo da
 * su propio error primero, y
 * argumentos extra ignorados.
 * Limites honestos: solo la raiz
 * resuelve, sin persistencia; sin
 * WiFi real todavia. Corre el
 * ultimo, tras CREAT.ELF, y no mueve
 * estado alguno. Sale 156 por
 * exit_group solo si todo verifico,
 * con codigo de fallo distinto por
 * comprobacion (744-748, la serie
 * siguiente a la de creat 739-743). */
static const char mensaje[] =
    "cargador: stat/lstat raiz Linux verificado en anillo 3\n";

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
static unsigned char buf2[256];
static char larga[320];

static int raiz_ok(unsigned char *b)
{
    return *(unsigned long *)(b + 8) == 1
        && *(unsigned long *)(b + 16) == 2
        && *(unsigned int *)(b + 24) == 0040755
        && *(unsigned int *)(b + 28) == 0
        && *(unsigned int *)(b + 32) == 0
        && *(unsigned long *)(b + 48) == 4096
        && *(unsigned long *)(b + 56) == 4096
        && *(unsigned long *)(b + 64) == 8;
}

__attribute__((used)) long verificar(void)
{
    /* stat y lstat de la raiz por
     * cualquier forma: 0, mismos
     * metadatos, extra ignorados. */
    const char *formas[] = {"/", ".", "..", "//", "./",
                            "../", "/.", "/.."};
    for (int n = 0; n < 2; n++) {
        long numero = n == 0 ? 4 : 6;
        for (unsigned i = 0; i < sizeof(formas) / sizeof(formas[0]); i++) {
            for (int j = 0; j < 144; j++)
                buf[j] = 0xaa;
            if (linux_syscall6(numero, (long)formas[i],
                               (long)buf, 9, 9, 9, 9) != 0
                || !raiz_ok(buf))
                return 744; /* raiz no descrita */
        }
    }
    if (linux_syscall6(4, (long)"/", (long)buf, 0, 0, 0, 0) != 0
        || linux_syscall6(6, (long)"/", (long)buf2, 0, 0, 0, 0)
               != 0)
        return 744; /* stat/lstat no dieron 0 */
    for (int j = 0; j < 144; j++)
        if (buf[j] != buf2[j])
            return 744; /* stat y lstat difieren */
    /* Destino nulo o malo con ruta
     * buena: -14 EFAULT en ambas. */
    if (linux_syscall6(4, (long)"/", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(4, (long)"/", 1, 0, 0, 0, 0) != -14
        || linux_syscall6(6, (long)"/", 0, 0, 0, 0, 0) != -14
        || linux_syscall6(6, (long)"/", 1, 0, 0, 0, 0) != -14)
        return 745; /* destino malo no dio -14 */
    /* La ruta se resuelve primero:
     * ausente, vacia o larga con
     * destino malo dan su error. */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    if (linux_syscall6(4, (long)"no674", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(6, (long)"", 0, 0, 0, 0, 0) != -2
        || linux_syscall6(4, (long)larga, 0, 0, 0, 0, 0) != -36
        || linux_syscall6(6, (long)larga, 0, 0, 0, 0, 0) != -36)
        return 746; /* destino malo mando sin deber */
    /* Ruta vacia, ausente, nula o mala
     * y larga: -2, -14 y -36; 255
     * exactos ausente -2 declarado sin
     * namespace, en ambas. */
    for (int n = 0; n < 2; n++) {
        long numero = n == 0 ? 4 : 6;
        if (linux_syscall6(numero, (long)"", (long)buf, 0, 0, 0, 0)
                   != -2
            || linux_syscall6(numero, (long)"no674", (long)buf, 0,
                              0, 0, 0)
                   != -2
            || linux_syscall6(numero, (long)"no674/", (long)buf, 0,
                              0, 0, 0)
                   != -2
            || linux_syscall6(numero, (long)"no674/otro",
                              (long)buf, 0, 0, 0, 0)
                   != -2
            || linux_syscall6(numero, 0, (long)buf, 0, 0, 0, 0)
                   != -14
            || linux_syscall6(numero, 1, (long)buf, 0, 0, 0, 0)
                   != -14
            || linux_syscall6(numero, (long)larga, (long)buf, 0, 0,
                              0, 0)
                   != -36)
            return 747; /* ruta mala no dio su error */
    }
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(4, (long)larga, (long)buf, 0, 0, 0, 0) != -2
        || linux_syscall6(6, (long)larga, (long)buf, 0, 0, 0, 0)
               != -2)
        return 747; /* 255 exactos ausente no dio -2 */
    /* Nada se movio: la raiz sigue
     * intacta 040755 en newfstatat. */
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || !raiz_ok(buf))
        return 748; /* raiz cambiada */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 748; /* write final a stdout malo */
    return 156;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $748, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
