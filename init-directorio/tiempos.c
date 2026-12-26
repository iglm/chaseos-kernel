/* Tiempos de la raiz estilo Linux
 * (M-653): quincuagesima septima pieza de
 * la capa minima de llamadas Linux, tras
 * dueno de M-647. utimes (235), futimesat
 * (261) y utimensat (280) sobre la unica
 * raiz "/" declarada, sin namespace de
 * archivos montado todavia: atime/mtime
 * viven en estado del kernel y stat/statx
 * los describen con sec y nsec; la consola
 * declarada guarda los suyos (visible en
 * fstat). Antes de fijarlos stat sigue
 * describiendo el nacimiento como hasta
 * ahora; fijar sec 0 explicito se ve 0.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio:
 * utimensat guarda sec+nsec exactos,
 * UTIME_OMIT no toca ese lado e ignora su
 * sec, UTIME_NOW y times nulo ponen ahora
 * (aqui segundos RTC resolucion 1 s, nsec
 * 0 declarado), nsec 1000000000, -1 u
 * OMIT+2 dan -22 EINVAL sin parcial y se
 * valida despues de resolver ruta/dirfd,
 * sec negativo se guarda, vacia sin
 * EMPTY_PATH -2 ENOENT incluso con dirfd
 * malo, vacia con 0x1000 actua sobre el
 * dirfd (AT_FDCWD raiz, directorio y
 * O_PATH valen, consola guarda, malo -9),
 * ausente -2, nula/mala -14, puntero de
 * tiempos malo -14 y manda antes que
 * ruta ausente/nula/dirfd malo, banderas
 * solo 0x100 NOFOLLOW y 0x1000
 * EMPTY_PATH truncadas a int y otra -22
 * manda primero incluso con ruta
 * nula/ausente, dirfd malo relativo -9,
 * consola relativa -20 ENOTDIR, absoluto
 * ignora dirfd, dirfd truncado a int y
 * extra ignorados; utimes guarda usec
 * como nsec=usec*1000, nulo es ahora,
 * usec 1000000 o -1 da -22 sin parcial y
 * manda antes que la ruta, puntero malo
 * -14 tambien antes, vacia/ausente -2 y
 * nula -14 con tiempos validos;
 * futimesat igual con dirfd pero vacia
 * siempre -2 sin EMPTY_PATH, usec malo
 * -22 manda antes que dirfd/ruta, nulo es
 * ahora, relativo a directorio vale,
 * consola relativa -20 y absoluto ignora
 * dirfd. Limites honestos: solo la raiz
 * y la consola guardan tiempos, otro
 * descriptor valido da -95 EOPNOTSUPP
 * declarado, ctime queda nacimiento como
 * hasta ahora, sin persistencia; sin
 * WiFi real todavia. Corre el ultimo y
 * restaura raiz y consola a 0/0 sec+nsec
 * fijo conocido. Sale 147 por exit_group
 * solo si todo verifico, con codigo de
 * fallo distinto por comprobacion
 * (678-687, la serie siguiente a la de
 * dueno 669-677). */
static const char mensaje[] =
    "cargador: tiempos raiz Linux verificado en anillo 3\n";

#define UTIME_OMIT (((long)1 << 30) - 2)
#define UTIME_NOW (((long)1 << 30) - 1)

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

static int raiz_es(long a_sec, long a_nsec, long m_sec, long m_nsec)
{
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0)
        return 0;
    return *(long *)(buf + 72) == a_sec
        && *(long *)(buf + 80) == a_nsec
        && *(long *)(buf + 88) == m_sec
        && *(long *)(buf + 96) == m_nsec;
}

static int consola_es(long a_sec, long a_nsec, long m_sec, long m_nsec)
{
    if (linux_syscall6(5, 1, (long)buf, 0, 0, 0, 0) != 0)
        return 0;
    return *(long *)(buf + 72) == a_sec
        && *(long *)(buf + 80) == a_nsec
        && *(long *)(buf + 88) == m_sec
        && *(long *)(buf + 96) == m_nsec;
}

static int cerca_de_ahora(long sec, long antes, long despues)
{
    return sec >= antes - 1 && sec <= despues + 1;
}

__attribute__((used)) long verificar(void)
{
    long t[4];
    long antes, despues;
    /* Basico exacto sec+nsec, visible en stat
     * y en statx (atime 64/72, mtime 112/120). */
    t[0] = 1000000000; t[1] = 123456789;
    t[2] = 1100000000; t[3] = 987654321;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 9, 9) != 0
        || !raiz_es(1000000000, 123456789, 1100000000, 987654321)
        || linux_syscall6(332, -100, (long)"/", 0, 0x7ff,
                          (long)buf, 0) != 0
        || *(long *)(buf + 64) != 1000000000
        || *(unsigned int *)(buf + 72) != 123456789
        || *(long *)(buf + 112) != 1100000000
        || *(unsigned int *)(buf + 120) != 987654321)
        return 678; /* utimensat basico malo */
    /* OMIT no toca ese lado e ignora su sec;
     * sec negativo se guarda; NOW y nulo
     * ponen ahora con nsec 0 declarado. */
    t[0] = 555; t[1] = UTIME_OMIT;
    t[2] = 1200000000; t[3] = 111;
    if (linux_syscall6(280, -100, (long)".", (long)t, 0, 0, 0) != 0
        || !raiz_es(1000000000, 123456789, 1200000000, 111))
        return 679; /* OMIT atime malo */
    t[0] = -1; t[1] = 222;
    t[2] = 555; t[3] = UTIME_OMIT;
    if (linux_syscall6(280, -100, (long)"//", (long)t, 0x100, 0, 0) != 0
        || !raiz_es(-1, 222, 1200000000, 111))
        return 679; /* OMIT mtime o sec negativo malo */
    antes = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    t[0] = 555; t[1] = UTIME_NOW;
    t[2] = 555; t[3] = UTIME_OMIT;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != 0)
        return 679; /* NOW malo */
    despues = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || !cerca_de_ahora(*(long *)(buf + 72), antes, despues)
        || *(long *)(buf + 80) != 0
        || *(long *)(buf + 88) != 1200000000
        || *(long *)(buf + 96) != 111)
        return 679; /* NOW no puso ahora */
    antes = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(280, -100, (long)"/", 0, 0, 0, 0) != 0)
        return 679; /* times nulo malo */
    despues = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || !cerca_de_ahora(*(long *)(buf + 72), antes, despues)
        || !cerca_de_ahora(*(long *)(buf + 88), antes, despues)
        || *(long *)(buf + 80) != 0 || *(long *)(buf + 96) != 0)
        return 679; /* nulo no puso ahora en ambos */
    /* nsec invalido -22 sin parcial, validado
     * despues de resolver; puntero de tiempos
     * malo -14 manda antes que la ruta. */
    t[0] = 1300000000; t[1] = 333;
    t[2] = 1400000000; t[3] = 444;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != 0
        || !raiz_es(1300000000, 333, 1400000000, 444))
        return 680; /* base invalido mala */
    t[0] = 1500000000; t[1] = 1000000000;
    t[2] = 1600000000; t[3] = 1;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != -22
        || !raiz_es(1300000000, 333, 1400000000, 444))
        return 680; /* nsec grande no dio -22 sin parcial */
    t[1] = 1; t[3] = -1;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != -22
        || !raiz_es(1300000000, 333, 1400000000, 444))
        return 680; /* nsec -1 no dio -22 sin parcial */
    t[1] = UTIME_OMIT + 2; t[3] = 1;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != -22
        || !raiz_es(1300000000, 333, 1400000000, 444)
        || linux_syscall6(280, -100, (long)"/no653", (long)t, 0, 0, 0)
               != -2
        || linux_syscall6(280, -100, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(280, 999, (long)".", (long)t, 0, 0, 0) != -9
        || linux_syscall6(280, 0, (long)".", (long)t, 0, 0, 0) != -20
        || linux_syscall6(280, -100, 0, (long)t, 0, 0, 0) != -14
        || linux_syscall6(280, -100, (long)"/no653", 1, 0, 0, 0) != -14
        || linux_syscall6(280, -100, 0, 1, 0, 0, 0) != -14
        || linux_syscall6(280, 999, (long)".", 1, 0, 0, 0) != -14
        || linux_syscall6(280, 999, (long)"", 1, 0, 0, 0) != -14
        || !raiz_es(1300000000, 333, 1400000000, 444))
        return 680; /* precedencia nsec/puntero mala */
    /* Banderas primero, EMPTY_PATH sobre el
     * dirfd, consola guarda, tuberia -95. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    int tubo[2] = {-1, -1};
    t[0] = 1700000000; t[1] = 555;
    t[2] = 1800000000; t[3] = 666;
    if (fd < 3 || fdp < 3
        || linux_syscall6(280, -100, 0, (long)t, 0x200, 0, 0) != -22
        || linux_syscall6(280, -100, (long)"/no653", (long)t, 0x200, 0, 0)
               != -22
        || linux_syscall6(280, 999, (long)".", (long)t, -1, 0, 0) != -22
        || linux_syscall6(280, -100, (long)"/", (long)t,
                          0x100000000L, 0, 0) != 0
        || !raiz_es(1700000000, 555, 1800000000, 666)
        || linux_syscall6(280, 999, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(280, fd, (long)"", (long)t, 0x1000, 0, 0) != 0
        || linux_syscall6(280, fdp, (long)"", (long)t, 0x1100, 0, 0) != 0
        || linux_syscall6(280, -100, (long)"", (long)t, 0x1000, 0, 0) != 0
        || linux_syscall6(280, 1, (long)"", (long)t, 0x1000, 0, 0) != 0
        || !consola_es(1700000000, 555, 1800000000, 666)
        || linux_syscall6(22, (long)tubo, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(280, tubo[0], (long)"", (long)t, 0x1000, 0, 0)
               != -95
        || linux_syscall6(280, 999, (long)"", (long)t, 0x1000, 0, 0) != -9
        || linux_syscall6(280, -100, (long)"/no653", (long)t, 0, 0, 0)
               != -2
        || linux_syscall6(280, -100, 0, (long)t, 0, 0, 0) != -14
        || linux_syscall6(280, -100, (long)1, (long)t, 0, 0, 0) != -14
        || linux_syscall6(280, 999, (long)".", (long)t, 0, 0, 0) != -9
        || linux_syscall6(280, 0, (long)".", (long)t, 0, 0, 0) != -20
        || linux_syscall6(280, 999, (long)"/", (long)t, 0, 0, 0) != 0
        || linux_syscall6(280, 0x100000000L + fd, (long)".", (long)t,
                          0, 9, 9) != 0
        || !raiz_es(1700000000, 555, 1800000000, 666))
        return 681; /* banderas/dirfd utimensat malo */
    /* utimes: usec se guarda como nsec*1000,
     * nulo es ahora. */
    t[0] = 1500000000; t[1] = 123456;
    t[2] = 1600000000; t[3] = 654321;
    if (linux_syscall6(235, (long)"/", (long)t, 9, 9, 9, 9) != 0
        || !raiz_es(1500000000, 123456000, 1600000000, 654321000))
        return 682; /* utimes basico malo */
    antes = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(235, (long)".", 0, 0, 0, 0, 0) != 0)
        return 682; /* utimes nulo malo */
    despues = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || !cerca_de_ahora(*(long *)(buf + 72), antes, despues)
        || !cerca_de_ahora(*(long *)(buf + 88), antes, despues)
        || *(long *)(buf + 80) != 0 || *(long *)(buf + 96) != 0)
        return 682; /* utimes nulo no puso ahora */
    /* utimes: usec malo -22 y puntero malo
     * -14 mandan antes que la ruta. */
    t[0] = 1300000000; t[1] = 333;
    t[2] = 1400000000; t[3] = 444;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != 0)
        return 683; /* base utimes mala */
    t[0] = 1500000000; t[1] = 1000000;
    t[2] = 1600000000; t[3] = 1;
    if (linux_syscall6(235, (long)"/", (long)t, 0, 0, 0, 0) != -22
        || !raiz_es(1300000000, 333, 1400000000, 444)
        || linux_syscall6(235, (long)"", (long)t, 0, 0, 0, 0) != -22
        || linux_syscall6(235, (long)"/no653", (long)t, 0, 0, 0, 0) != -22
        || linux_syscall6(235, 0, (long)t, 0, 0, 0, 0) != -22)
        return 683; /* usec grande o precedencia mala */
    t[1] = 1; t[3] = -1;
    if (linux_syscall6(235, (long)"/", (long)t, 0, 0, 0, 0) != -22
        || !raiz_es(1300000000, 333, 1400000000, 444)
        || linux_syscall6(235, (long)"/no653", (long)1, 0, 0, 0, 0) != -14
        || linux_syscall6(235, 0, (long)1, 0, 0, 0, 0) != -14
        || linux_syscall6(235, (long)"", (long)1, 0, 0, 0, 0) != -14)
        return 683; /* usec -1 o puntero malo mal */
    t[1] = 1; t[3] = 2;
    if (linux_syscall6(235, (long)"", (long)t, 0, 0, 0, 0) != -2
        || linux_syscall6(235, (long)"/no653", (long)t, 0, 0, 0, 0) != -2
        || linux_syscall6(235, 0, (long)t, 0, 0, 0, 0) != -14
        || !raiz_es(1300000000, 333, 1400000000, 444))
        return 683; /* ruta utimes mala */
    /* futimesat: como utimes con dirfd, vacia
     * siempre -2, usec malo manda antes. */
    t[0] = 1700000000; t[1] = 111111;
    t[2] = 1800000000; t[3] = 222222;
    if (linux_syscall6(261, fd, (long)".", (long)t, 9, 9, 9) != 0
        || !raiz_es(1700000000, 111111000, 1800000000, 222222000)
        || linux_syscall6(261, -100, (long)".", (long)t, 0, 0, 0) != 0
        || linux_syscall6(261, 0x100000000L + fd, (long)"..", (long)t,
                          0, 0, 0) != 0
        || linux_syscall6(261, 999, (long)"/", (long)t, 0, 0, 0) != 0
        || linux_syscall6(261, fd, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(261, -100, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(261, 1, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(261, 999, (long)"", (long)t, 0, 0, 0) != -2
        || linux_syscall6(261, 999, (long)".", (long)t, 0, 0, 0) != -9
        || linux_syscall6(261, 0, (long)".", (long)t, 0, 0, 0) != -20
        || linux_syscall6(261, fd, (long)"no653", (long)t, 0, 0, 0) != -2
        || linux_syscall6(261, 999, 0, (long)t, 0, 0, 0) != -14)
        return 684; /* futimesat basico/dirfd malo */
    t[1] = 1000000;
    if (linux_syscall6(261, 999, (long)".", (long)t, 0, 0, 0) != -22
        || linux_syscall6(261, 999, (long)"", (long)t, 0, 0, 0) != -22
        || linux_syscall6(261, -100, 0, (long)t, 0, 0, 0) != -22
        || linux_syscall6(261, 999, (long)".", (long)1, 0, 0, 0) != -14
        || !raiz_es(1700000000, 111111000, 1800000000, 222222000))
        return 684; /* precedencia futimesat mala */
    antes = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(261, fd, (long)".", 0, 0, 0, 0) != 0)
        return 684; /* futimesat nulo malo */
    despues = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0) != 0
        || !cerca_de_ahora(*(long *)(buf + 72), antes, despues)
        || !cerca_de_ahora(*(long *)(buf + 88), antes, despues))
        return 684; /* futimesat nulo no puso ahora */
    /* Restaurar raiz y consola a 0/0 fijo
     * conocido y verlo en stat/statx/fstat. */
    t[0] = 0; t[1] = 0; t[2] = 0; t[3] = 0;
    if (linux_syscall6(280, -100, (long)"/", (long)t, 0, 0, 0) != 0
        || !raiz_es(0, 0, 0, 0)
        || linux_syscall6(280, 1, (long)"", (long)t, 0x1000, 0, 0) != 0
        || !consola_es(0, 0, 0, 0)
        || linux_syscall6(332, -100, (long)"/", 0, 0x7ff,
                          (long)buf, 0) != 0
        || *(long *)(buf + 64) != 0
        || *(unsigned int *)(buf + 72) != 0
        || *(long *)(buf + 112) != 0
        || *(unsigned int *)(buf + 120) != 0)
        return 685; /* restauracion mala */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 686; /* write final a stdout malo */
    return 147;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $687, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
