/* Permisos de la raiz estilo Linux
 * (M-646): quincuagesima quinta pieza de
 * la capa minima de llamadas Linux, tras
 * enlace de M-645. chmod (90), fchmod
 * (91) y fchmodat (268) sobre la unica
 * raiz "/" declarada, sin namespace de
 * archivos montado todavia: el modo vive
 * en estado del kernel (nace 0755) y
 * stat/statx lo describen como
 * 040000|modo; access da 0 para R/W/X
 * incluso con modo 0000, como el Linux
 * medido con uid 0 (sin usuarios todavia,
 * dueno 0, no se finge un modelo de
 * permisos). Medido con syscall cruda en
 * el Linux real sobre directorio temporal
 * propio: el modo se trunca a mode_t de
 * 32 bits y se enmascara a 07777 sin
 * error jamas (010000 da 0000, -1 y
 * 0777777 dan 07777, el tipo incluido se
 * descarta, setuid/setgid/sticky se
 * guardan), ruta vacia o ausente -2
 * ENOENT, nula o mala -14 EFAULT; fchmod
 * sobre directorio cambia la raiz, sobre
 * consola cambia su modo visible en
 * fstat, malo u O_PATH -9 EBADF, fd
 * truncado a int; fchmodat ignora las
 * banderas enteras en la llamada cruda
 * (0x100, 0x200, 0x400, 1, 0x1000 y -1
 * dan 0; vacia con 0x1000 sigue -2),
 * dirfd malo relativo -9 pero vacia -2
 * antes que el dirfd, consola relativa
 * -20 ENOTDIR pero vacia -2, absoluto
 * ignora el dirfd, dirfd de directorio y
 * O_PATH valen, dirfd truncado a int y
 * argumentos extra ignorados. Limites
 * honestos: solo la raiz y la consola
 * guardan modo, otro descriptor valido
 * da -95 EOPNOTSUPP declarado, sin
 * usuarios ni persistencia; sin WiFi
 * real todavia. Corre el ultimo y
 * restaura 040755 y consola 020600 para
 * no dejar otro modo a quien siga. Sale
 * 145 por exit_group solo si todo
 * verifico, con codigo de fallo distinto
 * por comprobacion (661-668, la serie
 * siguiente a la de enlace 653-660). */
static const char mensaje[] =
    "cargador: permisos raiz Linux verificado en anillo 3\n";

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

static long modo_stat(const char *ruta)
{
    if (linux_syscall6(262, -100, (long)ruta, (long)buf, 0, 0, 0) != 0)
        return -1;
    return *(unsigned int *)(buf + 24);
}

static long modo_fstat(long fd)
{
    if (linux_syscall6(5, fd, (long)buf, 0, 0, 0, 0) != 0)
        return -1;
    return *(unsigned int *)(buf + 24);
}

__attribute__((used)) long verificar(void)
{
    /* Nace 040755; chmod cambia y stat lo ve;
     * con 0000 access sigue 0 como uid 0. */
    if (modo_stat("/") != 0040755
        || linux_syscall6(90, (long)"/", 0700, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040700
        || linux_syscall6(90, (long)".", 0, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040000
        || linux_syscall6(21, (long)"/", 4, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 2, 0, 0, 0, 0) != 0
        || linux_syscall6(21, (long)"/", 1, 0, 0, 0, 0) != 0
        || linux_syscall6(90, (long)"//", 0755, 111, 222, 333, 444) != 0
        || modo_stat("/") != 0040755)
        return 661; /* chmod basico malo */
    /* Enmascarado a 07777 y truncado a mode_t:
     * nunca error por el modo. */
    if (linux_syscall6(90, (long)"/", 07777, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0047777
        || linux_syscall6(90, (long)"/", 010000, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040000
        || linux_syscall6(90, (long)"/", -1, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0047777
        || linux_syscall6(90, (long)"/", 040755, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040755
        || linux_syscall6(90, (long)"/", 0100644, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040644
        || linux_syscall6(90, (long)"/", 0x100000755L, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0043525
        || linux_syscall6(90, (long)"/", 0755, 0, 0, 0, 0) != 0)
        return 662; /* enmascarado de modo malo */
    /* Rutas malas: el modo nunca manda y un
     * error no cambia el modo guardado. */
    if (linux_syscall6(90, (long)"", 0700, 0, 0, 0, 0) != -2
        || linux_syscall6(90, (long)"/no646", 0700, 0, 0, 0, 0) != -2
        || linux_syscall6(90, (long)"/no646", -1, 0, 0, 0, 0) != -2
        || linux_syscall6(90, 0, 0700, 0, 0, 0, 0) != -14
        || linux_syscall6(90, 1, -1, 0, 0, 0, 0) != -14
        || modo_stat("/") != 0040755)
        return 663; /* errores de chmod malos */
    /* fchmod: directorio y consola guardan,
     * malo y O_PATH -9, fd truncado a int,
     * otro descriptor -95 declarado. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    int tubo[2] = {-1, -1};
    if (fd < 3 || fdp < 3
        || linux_syscall6(91, fd, 0711, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040711
        || modo_fstat(fd) != 0040711
        || linux_syscall6(91, 0x100000000L + fd, 0755, 9, 9, 9, 9) != 0
        || modo_stat("/") != 0040755
        || linux_syscall6(91, 999, 0700, 0, 0, 0, 0) != -9
        || linux_syscall6(91, -1, 0700, 0, 0, 0, 0) != -9
        || linux_syscall6(91, fdp, 0700, 0, 0, 0, 0) != -9
        || modo_fstat(1) != 0020600
        || linux_syscall6(91, 1, 0640, 0, 0, 0, 0) != 0
        || modo_fstat(1) != 0020640
        || linux_syscall6(91, 1, 0600, 0, 0, 0, 0) != 0
        || modo_fstat(1) != 0020600
        || linux_syscall6(22, (long)tubo, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(91, tubo[0], 0640, 0, 0, 0, 0) != -95
        || modo_stat("/") != 0040755)
        return 664; /* fchmod malo */
    /* fchmodat: banderas ignoradas, precedencia
     * de dirfd y ruta como el Linux medido. */
    if (linux_syscall6(268, -100, (long)".", 0700, 0x100, 0, 0) != 0
        || modo_stat("/") != 0040700
        || linux_syscall6(268, -100, (long)".", 0755, -1, 777, 888) != 0
        || linux_syscall6(268, -100, (long)".", 0755, 0x200, 0, 0) != 0
        || linux_syscall6(268, -100, (long)"", 0700, 0x1000, 0, 0) != -2
        || linux_syscall6(268, fd, (long)".", 0711, 0, 0, 0) != 0
        || modo_stat("/") != 0040711
        || linux_syscall6(268, fdp, (long)".", 0701, 0, 0, 0) != 0
        || linux_syscall6(268, 0x100000000L + fd, (long)".",
                          0755, 0, 0, 0) != 0
        || linux_syscall6(268, 999, (long)".", 0700, 0, 0, 0) != -9
        || linux_syscall6(268, 999, (long)"", 0700, 0, 0, 0) != -2
        || linux_syscall6(268, 999, 0, 0700, 0, 0, 0) != -14
        || linux_syscall6(268, 999, (long)"/", 0752, 0, 0, 0) != 0
        || modo_stat("/") != 0040752
        || linux_syscall6(268, 0, (long)".", 0700, 0, 0, 0) != -20
        || linux_syscall6(268, 0, (long)"", 0700, 0, 0, 0) != -2
        || linux_syscall6(268, fd, (long)"no646", 0700, 0, 0, 0) != -2
        || modo_stat("/") != 0040752)
        return 665; /* fchmodat malo */
    /* Restaurar el modo de nacimiento para
     * quien corra despues en la misma corrida. */
    if (linux_syscall6(90, (long)"/", 0755, 0, 0, 0, 0) != 0
        || modo_stat("/") != 0040755
        || modo_fstat(1) != 0020600
        || linux_syscall6(21, (long)"/", 7, 0, 0, 0, 0) != 0)
        return 666; /* restauracion mala */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 667; /* write final a stdout malo */
    return 145;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $668, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
