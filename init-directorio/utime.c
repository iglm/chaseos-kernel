/* Utime clasico de la raiz estilo Linux
 * (M-675): sexagesima septima pieza de
 * la capa minima de llamadas Linux, tras
 * stat/lstat de M-674. utime (132) sobre
 * la unica raiz "/" declarada, sin
 * namespace de archivos montado todavia:
 * complemento clasico de utimes (235),
 * futimesat (261) y utimensat (280) de
 * M-653, con el mismo estado de tiempos
 * de la raiz que stat/statx describen.
 * Medido con syscall cruda en el Linux
 * real sobre directorio temporal propio
 * (uid 0): struct utimbuf de dos time_t
 * (actime, modtime) en segundos exactos
 * con nsec 0, puntero nulo pone ahora en
 * ambos, sec negativo se guarda, 0 por
 * "/", ".", "..", doble barra, barra
 * final, "/." y "/..", archivo real 0,
 * enlace se sigue y cambia el destino,
 * colgante -2 ENOENT (aqui sin namespace
 * ni enlaces por ruta, ausente sigue -2
 * declarado), archivo con barra final o
 * como componente -20 ENOTDIR en el real
 * (aqui lo ausente sigue -2 declarado),
 * vacia o ausente -2, nula o mala -14
 * EFAULT, componente de mas de 255 -36
 * ENAMETOOLONG, 255 exactos ausente -2,
 * bufer malo -14 y manda antes que la
 * ruta (ausente, vacia, nula o larga con
 * bufer malo dan -14 primero, se copia
 * primero como utimes), extra ignorados
 * y un error no mueve los tiempos.
 * Limites honestos: solo la raiz guarda
 * tiempos por esta via, ctime queda
 * nacimiento como hasta ahora, sin
 * persistencia; sin WiFi real todavia.
 * Corre el ultimo, tras STATR.ELF, y
 * restaura la raiz a 0/0 sec+nsec fijo
 * conocido como tiempos.c. Sale 157 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (749-753, la serie
 * siguiente a la de statruta 744-748). */
static const char mensaje[] =
    "cargador: utime raiz Linux verificado en anillo 3\n";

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

static int raiz_es(long a_sec, long a_nsec, long m_sec,
                   long m_nsec)
{
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0,
                       0)
        != 0)
        return 0;
    return *(long *)(buf + 72) == a_sec
        && *(long *)(buf + 80) == a_nsec
        && *(long *)(buf + 88) == m_sec
        && *(long *)(buf + 96) == m_nsec;
}

__attribute__((used)) long verificar(void)
{
    long t[2];
    long antes, despues;
    /* Basico exacto en segundos, nsec 0,
     * visible en newfstatat y en statx. */
    t[0] = 1000000000;
    t[1] = 1100000000;
    if (linux_syscall6(132, (long)"/", (long)t, 9, 9, 0, 0)
            != 0
        || !raiz_es(1000000000, 0, 1100000000, 0)
        || linux_syscall6(332, -100, (long)"/", 0, 0x7ff,
                          (long)buf, 0)
               != 0
        || *(long *)(buf + 64) != 1000000000
        || *(unsigned int *)(buf + 72) != 0
        || *(long *)(buf + 112) != 1100000000
        || *(unsigned int *)(buf + 120) != 0)
        return 749; /* utime basico malo */
    /* Todas las formas de la raiz valen y
     * el sec negativo se guarda. */
    t[0] = -5;
    t[1] = -9;
    if (linux_syscall6(132, (long)".", (long)t, 0, 0, 0, 0)
            != 0
        || !raiz_es(-5, 0, -9, 0)
        || linux_syscall6(132, (long)"..", (long)t, 0, 0, 0,
                          0)
               != 0
        || linux_syscall6(132, (long)"//", (long)t, 0, 0, 0,
                          0)
               != 0
        || linux_syscall6(132, (long)"/.", (long)t, 0, 0, 0,
                          0)
               != 0
        || linux_syscall6(132, (long)"/..", (long)t, 0, 0,
                          0, 0)
               != 0
        || !raiz_es(-5, 0, -9, 0))
        return 750; /* formas o negativo malos */
    /* Puntero nulo pone ahora en ambos,
     * con nsec 0 declarado. */
    antes = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(132, (long)"/", 0, 0, 0, 0, 0) != 0)
        return 751; /* nulo no dio 0 */
    despues = linux_syscall6(201, 0, 0, 0, 0, 0, 0);
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0,
                       0)
            != 0
        || *(long *)(buf + 72) < antes - 1
        || *(long *)(buf + 72) > despues + 1
        || *(long *)(buf + 88) < antes - 1
        || *(long *)(buf + 88) > despues + 1
        || *(long *)(buf + 80) != 0
        || *(long *)(buf + 96) != 0)
        return 751; /* nulo no puso ahora */
    /* Base conocida: los errores no mueven
     * los tiempos y el bufer malo manda
     * antes que la ruta. */
    t[0] = 1300000000;
    t[1] = 1400000000;
    if (linux_syscall6(132, (long)"/", (long)t, 0, 0, 0, 0)
            != 0
        || !raiz_es(1300000000, 0, 1400000000, 0))
        return 752; /* base mala */
    for (int i = 0; i < 256; i++)
        larga[i] = 'x';
    larga[256] = 0;
    if (linux_syscall6(132, (long)"", (long)t, 0, 0, 0, 0)
            != -2
        || linux_syscall6(132, (long)"no675", (long)t, 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(132, (long)"no675/", (long)t, 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(132, (long)"no675/otro", (long)t,
                          0, 0, 0, 0)
               != -2
        || linux_syscall6(132, 0, (long)t, 0, 0, 0, 0) != -14
        || linux_syscall6(132, 1, (long)t, 0, 0, 0, 0) != -14
        || linux_syscall6(132, (long)larga, (long)t, 0, 0, 0,
                          0)
               != -36
        || linux_syscall6(132, (long)"/", 1, 0, 0, 0, 0)
               != -14
        || linux_syscall6(132, (long)"no675", 1, 0, 0, 0, 0)
               != -14
        || linux_syscall6(132, (long)"", 1, 0, 0, 0, 0)
               != -14
        || linux_syscall6(132, 0, 1, 0, 0, 0, 0) != -14
        || linux_syscall6(132, (long)larga, 1, 0, 0, 0, 0)
               != -14
        || !raiz_es(1300000000, 0, 1400000000, 0))
        return 752; /* errores o precedencia malos */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(132, (long)larga, (long)t, 0, 0, 0,
                       0)
        != -2)
        return 752; /* 255 exactos ausente no dio -2 */
    /* Restaurar 0/0 fijo conocido, como
     * tiempos.c, y cerrar. */
    t[0] = 0;
    t[1] = 0;
    if (linux_syscall6(132, (long)"/", (long)t, 0, 0, 0, 0)
            != 0
        || !raiz_es(0, 0, 0, 0))
        return 753; /* restauracion mala */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 753; /* write final a stdout malo */
    return 157;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $753, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
