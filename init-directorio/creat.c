/* Creacion/truncado estilo Linux (M-672):
 * sexagesima quinta pieza de la capa
 * minima de llamadas Linux, tras el
 * nodo especial de M-671. creat (85)
 * sobre la unica raiz "/" declarada,
 * sin namespace de archivos montado
 * todavia: la raiz es directorio y
 * todo lo que resuelve a ella da -21
 * EISDIR, y no hay archivo nuevo que
 * crear ni truncar sin fingir. Medido
 * con syscall cruda en el Linux real
 * sobre directorio temporal propio
 * (uid 0): directorio -21 EISDIR por
 * "/", ".", "..", doble barra y barra
 * final, con cualquier modo (0, 0644,
 * -1 y enorme: el modo no se valida,
 * solo manda al crear); archivo
 * existente real se trunca a 0 y se
 * abre de escritura, nombre nuevo
 * real si se crea con modo y umask
 * (0640 queda 0640, 0777 con umask
 * 077 queda 0700, modo 0 queda 0,
 * -1 y enorme guardan los bits bajos
 * con setuid/setgid/sticky), enlace
 * se sigue y trunca el destino,
 * colgante crea el destino y 255
 * exactos si se crea (aqui sin
 * namespace sin exito declarado,
 * ausente sigue -2), barra final
 * sobre nombre nuevo -21 EISDIR en
 * el real (aqui lo ausente sigue -2
 * declarado), archivo como
 * componente -20 ENOTDIR (aqui lo
 * ausente sigue -2 declarado), vacia
 * o ausente -2 ENOENT, nula o mala
 * -14 EFAULT, componente de mas de
 * 255 -36 ENAMETOOLONG y argumentos
 * extra ignorados. Limites honestos:
 * solo la raiz resuelve y es
 * directorio, sin persistencia; sin
 * WiFi real todavia. Corre el ultimo,
 * tras NODO.ELF, y no mueve estado
 * alguno. Sale 155 por exit_group
 * solo si todo verifico, con codigo
 * de fallo distinto por comprobacion
 * (739-745, la serie siguiente a la
 * de nodo especial 732-738). */
static const char mensaje[] =
    "cargador: creat raiz Linux verificado en anillo 3\n";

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
    /* creat sobre la raiz directorio:
     * -21 EISDIR por cualquier forma y
     * con cualquier modo, argumentos
     * extra ignorados. */
    if (linux_syscall6(85, (long)"/", 0644, 9, 9, 9, 9) != -21
        || linux_syscall6(85, (long)".", 0600, 0, 0, 0, 0)
               != -21
        || linux_syscall6(85, (long)"..", 0, 0, 0, 0, 0) != -21
        || linux_syscall6(85, (long)"//", 0777, 0, 0, 0, 0)
               != -21
        || linux_syscall6(85, (long)"./", 0644, 0, 0, 0, 0)
               != -21
        || linux_syscall6(85, (long)"../", 0644, 0, 0, 0, 0)
               != -21
        || linux_syscall6(85, (long)".", -1, 0, 0, 0, 0) != -21
        || linux_syscall6(85, (long)".", (1L << 40) + 0644, 0,
                          0, 0, 0)
               != -21)
        return 739; /* directorio no dio -21 */
    /* El modo no se valida: tampoco
     * manda sobre ruta vacia, nula o
     * larga, que dan su propio error. */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    if (linux_syscall6(85, (long)"", -1, 0, 0, 0, 0) != -2
        || linux_syscall6(85, 0, -1, 0, 0, 0, 0) != -14
        || linux_syscall6(85, (long)larga, -1, 0, 0, 0, 0)
               != -36
        || linux_syscall6(85, (long)"no672", -1, 0, 0, 0, 0)
               != -2)
        return 740; /* modo malo mando sin deber */
    /* Ruta vacia, ausente, nula o mala
     * y larga: -2, -14 y -36; 255
     * exactos ausente -2 declarado sin
     * namespace. */
    if (linux_syscall6(85, (long)"", 0644, 0, 0, 0, 0) != -2
        || linux_syscall6(85, (long)"no672", 0644, 0, 0, 0, 0)
               != -2
        || linux_syscall6(85, (long)"no672/", 0644, 0, 0, 0, 0)
               != -2
        || linux_syscall6(85, (long)"no672/otro", 0644, 0, 0, 0,
                          0)
               != -2
        || linux_syscall6(85, 0, 0644, 0, 0, 0, 0) != -14
        || linux_syscall6(85, 1, 0644, 0, 0, 0, 0) != -14
        || linux_syscall6(85, (long)larga, 0644, 0, 0, 0, 0)
               != -36)
        return 741; /* ruta mala no dio su error */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(85, (long)larga, 0644, 0, 0, 0, 0) != -2)
        return 741; /* 255 exactos ausente no dio -2 */
    /* Nada se creo ni se trunco: la
     * raiz sigue intacta 040755 en
     * stat y sigue sin abrirse de
     * escritura por open. */
    if (linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0, 0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755
        || linux_syscall6(2, (long)"/", 01, 0, 0, 0, 0) != -21)
        return 742; /* raiz cambiada o abierta */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 743; /* write final a stdout malo */
    return 155;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $743, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
