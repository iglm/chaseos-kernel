/* Cambiar de directorio estilo Linux (M-637):
 * cuadragesima novena pieza de la capa minima
 * de llamadas Linux, tras directorio actual
 * de M-636. chdir (80) acepta solo las rutas
 * que resuelven a la raiz "/" declarada
 * (componentes "." y ".." y barras, en
 * cualquier combinacion: "/", ".", "..",
 * "//", "/.", "/..", "./", "../" y mezclas),
 * porque todavia no hay namespace de
 * archivos Linux montado ni directorios
 * reales salvo esa raiz, coherente con
 * getcwd (79) de M-636 y con newfstatat/statx
 * que ya describen "/" y "." como esa raiz
 * (M-592). Sin fingir directorios que no
 * existen: cualquier otro nombre da -2
 * ENOENT, como el Linux real con un nombre
 * que no existe.
 * Medido con syscall cruda en el Linux real
 * de desarrollo (cwd "/" y "/tmp"): "/",
 * ".", "..", "//", "/.", "/..", "./", "../"
 * y mezclas dan 0 y el cwd queda en la raiz;
 * cadena vacia -2 ENOENT; nombre que no
 * existe -2 ENOENT; ruta a archivo regular
 * (/etc/hosts) -20 ENOTDIR en el Linux real,
 * aqui -2 declarado porque no hay archivos
 * en el namespace; puntero nulo o malo -14
 * EFAULT; componente de mas de 255 bytes -36
 * ENAMETOOLONG y ruta total de 4096 bytes o
 * mas -36, con 4095 valida si resuelve; el
 * primer componente que falla decide entre
 * -2 y -36 ("/no-existe/" mas componente
 * largo da -2, componente largo primero da
 * -36); argumentos extra se ignoran.
 * Limites honestos: sin fchdir todavia, el
 * cwd siempre es la raiz, sin permisos ni
 * usuarios, el runtime Go todavia no corre
 * encima porque le falta clone/hilos de
 * verdad y una arena mayor; sin WiFi real
 * todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo
 * eso y sale 139 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (614-620, la serie
 * siguiente a la de directorio actual
 * 607-613). */
static const char mensaje[] =
    "cargador: cambiar de directorio Linux verificado en anillo 3\n";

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

/* buf inicializado para vivir en .data y no
 * al final del .bss tras larga, fuera del
 * rango de usuario que valida el nucleo. */
static unsigned char buf[16] = {1};
static char larga[4200];

/* getcwd sigue devolviendo la raiz "/" tras
 * cualquier chdir, valido o fallido. */
static int cwd_es_raiz(void)
{
    buf[0] = buf[1] = buf[2] = 0xaa;
    return linux_syscall6(79, (long)buf, 16, 0, 0, 0, 0) == 2
        && buf[0] == '/' && buf[1] == 0 && buf[2] == 0xaa;
}

__attribute__((used)) long verificar(void)
{
    /* Rutas que resuelven a la raiz: 0, y el
     * cwd sigue siendo "/". */
    static const char *const validas[] = {
        "/", ".", "..", "//", "/.", "/..",
        "./", "../", "./.././..//.",
    };
    for (unsigned i = 0;
         i < sizeof(validas) / sizeof(validas[0]); i++)
        if (linux_syscall6(80, (long)validas[i],
                           0, 0, 0, 0, 0) != 0)
            return 614; /* ruta a la raiz no valio */
    if (!cwd_es_raiz())
        return 614; /* cwd dejo de ser la raiz */
    /* Vacia y nombres que no existen: -2
     * ENOENT, sin mover el cwd. */
    static const char *const ausentes[] = {
        "", "/no-existe-xyz", "no-existe-xyz",
        "...", "/no-existe/", "./no-existe-xyz",
    };
    for (unsigned i = 0;
         i < sizeof(ausentes) / sizeof(ausentes[0]); i++)
        if (linux_syscall6(80, (long)ausentes[i],
                           0, 0, 0, 0, 0) != -2)
            return 615; /* ausente no dio -ENOENT */
    if (!cwd_es_raiz())
        return 615; /* fallo movio el cwd */
    /* Nulo o malo: -14 EFAULT. */
    if (linux_syscall6(80, 0, 0, 0, 0, 0, 0) != -14)
        return 616; /* nulo no dio -EFAULT */
    if (linux_syscall6(80, 0x10, 0, 0, 0, 0, 0) != -14)
        return 616; /* malo no dio -EFAULT */
    /* Componente largo: mas de 255 bytes da
     * -36 ENAMETOOLONG si es el primero que
     * falla; 255 exactos que no existe da -2;
     * tras un nombre ausente manda el -2. */
    larga[0] = '/';
    for (int i = 0; i < 300; i++)
        larga[1 + i] = 'a';
    larga[301] = 0;
    if (linux_syscall6(80, (long)larga, 0, 0, 0, 0, 0) != -36)
        return 617; /* componente 300 no dio -ENAMETOOLONG */
    larga[256] = 0; /* "/" mas 255: total 256 */
    if (linux_syscall6(80, (long)larga, 0, 0, 0, 0, 0) != -2)
        return 617; /* componente 255 no dio -ENOENT */
    const char *prefijo = "/no-existe/";
    int n = 0;
    while (prefijo[n]) {
        larga[n] = prefijo[n];
        n++;
    }
    for (int i = 0; i < 300; i++)
        larga[n + i] = 'a';
    larga[n + 300] = 0;
    if (linux_syscall6(80, (long)larga, 0, 0, 0, 0, 0) != -2)
        return 617; /* ausente primero no mando -ENOENT */
    /* Ruta total: 4095 bytes que resuelven a
     * la raiz valen; 4096 dan -36, como el
     * Linux medido. */
    larga[0] = '/';
    for (int i = 0; i < 2047; i++) {
        larga[1 + 2 * i] = '.';
        larga[2 + 2 * i] = '/';
    }
    larga[4095] = 0; /* "/" mas 2047 "./": 4095 */
    if (linux_syscall6(80, (long)larga, 0, 0, 0, 0, 0) != 0)
        return 618; /* 4095 valida no valio */
    larga[4095] = '.';
    larga[4096] = 0; /* 4096 en total */
    if (linux_syscall6(80, (long)larga, 0, 0, 0, 0, 0) != -36)
        return 618; /* 4096 no dio -ENAMETOOLONG */
    if (!cwd_es_raiz())
        return 618; /* cwd dejo de ser la raiz */
    /* Argumentos extra ignorados, en exito y
     * en fallo. */
    if (linux_syscall6(80, (long)"/",
                       999, -1, 12345, 7, 5) != 0)
        return 619; /* extra en exito no ignorados */
    if (linux_syscall6(80, (long)"/no-existe-xyz",
                       999, -1, 12345, 7, 5) != -2)
        return 619; /* extra en fallo no ignorados */
    if (!cwd_es_raiz())
        return 619; /* cwd dejo de ser la raiz */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 620; /* write final a stdout malo */
    return 139;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 620 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $620, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
