/* Dueno de la raiz estilo Linux
 * (M-647): quincuagesima sexta pieza de
 * la capa minima de llamadas Linux, tras
 * permisos de M-646. chown (92), fchown
 * (93), lchown (94) y fchownat (260)
 * sobre la unica raiz "/" declarada, sin
 * namespace de archivos montado todavia:
 * el dueno vive en estado del kernel
 * (nace 0/0) y stat/statx lo describen;
 * la consola declarada guarda el suyo
 * (nace 0/0, visible en fstat). Medido
 * con syscall cruda en el Linux real
 * sobre directorio temporal propio:
 * uid/gid se truncan a 32 bits, -1 no
 * cambia ese lado, -2 da -22 EINVAL sin
 * cambio parcial y manda despues de
 * resolver ruta o descriptor (ausente o
 * vacia con -2 da -2, nula -14,
 * descriptor malo u O_PATH con -2 da
 * -9), vacia o ausente -2 ENOENT, nula
 * o mala -14 EFAULT; chown con modo
 * 047777 no limpia setuid/setgid/sticky
 * en el Linux medido con uid 0; lchown
 * sobre la raiz, que no es enlace,
 * actua igual que chown; fchown sobre
 * directorio cambia la raiz, sobre
 * consola cambia su dueno, malo u
 * O_PATH -9 EBADF, fd truncado a int;
 * fchownat valida las banderas primero
 * (solo 0x100 NOFOLLOW y 0x1000
 * EMPTY_PATH, truncadas a int; otra da
 * -22 incluso con ruta nula, ausente o
 * dirfd malo), vacia con 0x1000 actua
 * sobre el propio dirfd (AT_FDCWD es la
 * raiz, directorio y O_PATH valen,
 * consola cambia su dueno, malo -9),
 * vacia sin 0x1000 da -2 incluso con
 * dirfd malo, dirfd malo relativo -9,
 * consola relativa -20 ENOTDIR pero
 * vacia -2, absoluto ignora el dirfd,
 * dirfd truncado a int y argumentos
 * extra ignorados. Limites honestos:
 * solo la raiz y la consola guardan
 * dueno, otro descriptor valido da -95
 * EOPNOTSUPP declarado, la identidad
 * del proceso sigue 0, sin usuarios ni
 * persistencia; sin WiFi real todavia.
 * Corre el ultimo y restaura 0/0 en
 * raiz y consola. Sale 146 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (669-677, la serie
 * siguiente a la de permisos 661-668). */
static const char mensaje[] =
    "cargador: dueno raiz Linux verificado en anillo 3\n";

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

static long dueno_stat(const char *ruta, long *uid, long *gid)
{
    if (linux_syscall6(262, -100, (long)ruta, (long)buf, 0, 0, 0) != 0)
        return -1;
    *uid = *(unsigned int *)(buf + 28);
    *gid = *(unsigned int *)(buf + 32);
    return 0;
}

static long dueno_fstat(long fd, long *uid, long *gid)
{
    if (linux_syscall6(5, fd, (long)buf, 0, 0, 0, 0) != 0)
        return -1;
    *uid = *(unsigned int *)(buf + 28);
    *gid = *(unsigned int *)(buf + 32);
    return 0;
}

static int dueno_raiz_es(long uid, long gid)
{
    long u = -3, g = -3;
    return dueno_stat("/", &u, &g) == 0 && u == uid && g == gid;
}

__attribute__((used)) long verificar(void)
{
    /* Nace 0/0; chown cambia, -1 no toca ese
     * lado y el valor se trunca a 32 bits. */
    if (!dueno_raiz_es(0, 0)
        || linux_syscall6(92, (long)"/", 1000, 1001, 0, 0, 0) != 0
        || !dueno_raiz_es(1000, 1001)
        || linux_syscall6(92, (long)".", -1, -1, 0, 0, 0) != 0
        || !dueno_raiz_es(1000, 1001)
        || linux_syscall6(92, (long)"/", -1, 1002, 0, 0, 0) != 0
        || !dueno_raiz_es(1000, 1002)
        || linux_syscall6(92, (long)"//", 1003, -1, 9, 9, 9) != 0
        || !dueno_raiz_es(1003, 1002)
        || linux_syscall6(92, (long)"/", 0x100000000L + 1004,
                          0x100000000L + 1005, 0, 0, 0) != 0
        || !dueno_raiz_es(1004, 1005))
        return 669; /* chown basico malo */
    /* -2 invalido sin parcial y despues de la
     * ruta: ausente o vacia con -2 da -2. */
    if (linux_syscall6(92, (long)"/", -2, 2000, 0, 0, 0) != -22
        || !dueno_raiz_es(1004, 1005)
        || linux_syscall6(92, (long)"/", 2000, -2, 0, 0, 0) != -22
        || !dueno_raiz_es(1004, 1005)
        || linux_syscall6(92, (long)"", -2, -2, 0, 0, 0) != -2
        || linux_syscall6(92, (long)"/no647", -2, -2, 0, 0, 0) != -2
        || linux_syscall6(92, 0, -2, -2, 0, 0, 0) != -14
        || linux_syscall6(92, 1, 1, 1, 0, 0, 0) != -14
        || !dueno_raiz_es(1004, 1005))
        return 670; /* invalido o errores de chown malos */
    /* lchown: la raiz no es enlace, actua igual;
     * mismos errores de ruta. */
    if (linux_syscall6(94, (long)"/", 2000, 2001, 0, 0, 0) != 0
        || !dueno_raiz_es(2000, 2001)
        || linux_syscall6(94, (long)"", 1, 1, 0, 0, 0) != -2
        || linux_syscall6(94, (long)"/no647", 1, 1, 0, 0, 0) != -2
        || linux_syscall6(94, 0, 1, 1, 0, 0, 0) != -14
        || linux_syscall6(94, (long)"/", -2, 1, 0, 0, 0) != -22
        || !dueno_raiz_es(2000, 2001))
        return 671; /* lchown malo */
    /* fchown: directorio y consola guardan,
     * malo y O_PATH -9 antes que el -2, fd
     * truncado a int, otro descriptor -95. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    int tubo[2] = {-1, -1};
    long u = -3, g = -3;
    if (fd < 3 || fdp < 3
        || linux_syscall6(93, fd, 3000, 3001, 0, 0, 0) != 0
        || !dueno_raiz_es(3000, 3001)
        || linux_syscall6(93, 0x100000000L + fd, 3002, 3003,
                          9, 9, 9) != 0
        || !dueno_raiz_es(3002, 3003)
        || linux_syscall6(93, 999, -2, -2, 0, 0, 0) != -9
        || linux_syscall6(93, -1, 1, 1, 0, 0, 0) != -9
        || linux_syscall6(93, fdp, -2, -2, 0, 0, 0) != -9
        || linux_syscall6(93, fd, -2, 1, 0, 0, 0) != -22
        || !dueno_raiz_es(3002, 3003)
        || dueno_fstat(1, &u, &g) != 0 || u != 0 || g != 0
        || linux_syscall6(93, 1, 3010, 3011, 0, 0, 0) != 0
        || dueno_fstat(1, &u, &g) != 0 || u != 3010 || g != 3011
        || linux_syscall6(22, (long)tubo, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(93, tubo[0], 1, 1, 0, 0, 0) != -95)
        return 672; /* fchown malo */
    /* fchownat: banderas validadas primero,
     * EMPTY_PATH sobre el dirfd, precedencia
     * de dirfd y ruta como el Linux medido. */
    if (linux_syscall6(260, -100, (long)".", 4000, 4001, 0x100, 0) != 0
        || !dueno_raiz_es(4000, 4001)
        || linux_syscall6(260, -100, (long)".", 1, 1, 0x200, 0) != -22
        || linux_syscall6(260, -100, (long)"/no647", 1, 1, 0x200, 0) != -22
        || linux_syscall6(260, -100, 0, 1, 1, 0x200, 0) != -22
        || linux_syscall6(260, 999, (long)".", 1, 1, -1, 0) != -22
        || linux_syscall6(260, -100, (long)".", 4002, 4003,
                          0x100000000L, 0) != 0
        || !dueno_raiz_es(4002, 4003)
        || linux_syscall6(260, fd, (long)"", 5000, 5001, 0x1000, 0) != 0
        || !dueno_raiz_es(5000, 5001)
        || linux_syscall6(260, fdp, (long)"", 5002, 5003, 0x1100, 0) != 0
        || !dueno_raiz_es(5002, 5003)
        || linux_syscall6(260, -100, (long)"", 5004, 5005, 0x1000, 0) != 0
        || !dueno_raiz_es(5004, 5005)
        || linux_syscall6(260, 1, (long)"", 5006, 5007, 0x1000, 0) != 0
        || dueno_fstat(1, &u, &g) != 0 || u != 5006 || g != 5007
        || linux_syscall6(260, 999, (long)"", 1, 1, 0x1000, 0) != -9
        || linux_syscall6(260, 999, (long)"", 1, 1, 0, 0) != -2
        || linux_syscall6(260, 999, (long)".", 1, 1, 0, 0) != -9
        || linux_syscall6(260, 999, 0, 1, 1, 0, 0) != -14
        || linux_syscall6(260, 999, (long)"/", 5008, 5009, 0, 0) != 0
        || !dueno_raiz_es(5008, 5009)
        || linux_syscall6(260, 0, (long)".", 1, 1, 0, 0) != -20
        || linux_syscall6(260, 0, (long)"", 1, 1, 0, 0) != -2
        || linux_syscall6(260, 0x100000000L + fd, (long)".",
                          5010, 5011, 0, 0) != 0
        || !dueno_raiz_es(5010, 5011)
        || linux_syscall6(260, fd, (long)"no647", 1, 1, 0, 0) != -2
        || linux_syscall6(260, fd, (long)"", -2, 1, 0x1000, 0) != -22
        || !dueno_raiz_es(5010, 5011))
        return 673; /* fchownat malo */
    /* Con uid 0 el chown no limpia los bits
     * setuid/setgid/sticky del modo. */
    if (linux_syscall6(90, (long)"/", 07777, 0, 0, 0, 0) != 0
        || linux_syscall6(92, (long)"/", 6000, 6001, 0, 0, 0) != 0
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || *(unsigned int *)(buf + 24) != 0047777
        || linux_syscall6(90, (long)"/", 0755, 0, 0, 0, 0) != 0)
        return 674; /* modo tras chown malo */
    /* Restaurar 0/0 en raiz y consola y verlo
     * tambien por statx (uid/gid en 20/24). */
    if (linux_syscall6(92, (long)"/", 0, 0, 0, 0, 0) != 0
        || !dueno_raiz_es(0, 0)
        || linux_syscall6(93, 1, 0, 0, 0, 0, 0) != 0
        || dueno_fstat(1, &u, &g) != 0 || u != 0 || g != 0
        || linux_syscall6(332, -100, (long)"/", 0, 0x7ff,
                          (long)buf, 0) != 0
        || *(unsigned int *)(buf + 20) != 0
        || *(unsigned int *)(buf + 24) != 0)
        return 675; /* restauracion mala */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 676; /* write final a stdout malo */
    return 146;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $677, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
