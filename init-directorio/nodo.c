/* Nodo especial estilo Linux (M-671):
 * sexagesima cuarta pieza de la capa
 * minima de llamadas Linux, tras el
 * enlace duro de M-669. mknod (133) y
 * mknodat (259) sobre la unica raiz
 * "/" declarada, sin namespace de
 * archivos montado todavia: todo lo
 * que resuelve a la raiz ya existe y
 * da -17 EEXIST, y no hay nodo nuevo
 * que crear sin fingir. Medido con
 * syscall cruda en el Linux real sobre
 * directorio temporal propio (uid 0):
 * el modo se valida primero y entero,
 * truncado a u32: tipo (modo y
 * 0170000) valido 0 y 010000 fifo,
 * 020000 caracter, 060000 bloque,
 * 0100000 regular y 0140000 socket;
 * tipo 040000 directorio da -1 EPERM
 * mandando incluso sobre ruta nula,
 * vacia o larga y sobre el dirfd, y
 * cualquier otro tipo (030000,
 * 050000, 070000, 0110000, 0120000
 * enlace, -1 y enorme) da -22 EINVAL
 * tambien mandando primero. Con modo
 * valido: existente -17 EEXIST por
 * "/", ".", "..", doble barra y barra
 * final, tambien archivo, enlace y
 * colgante; nombre nuevo real si se
 * crea fifo, regular, sin tipo (queda
 * regular), socket y 255 exactos, con
 * modo y no-umask y setuid/setgid/
 * sticky guardados en el real (aqui
 * sin namespace sin exito declarado,
 * ausente sigue -2; caracter y bloque
 * a nombre nuevo dieron -1 EPERM en
 * el contenedor medido sin capacidad
 * de crear dispositivos, aqui lo
 * ausente sigue -2 declarado), barra
 * final sobre nombre nuevo -2,
 * archivo como componente -20 ENOTDIR
 * (aqui lo ausente sigue -2
 * declarado), vacia o ausente -2
 * ENOENT, nula o mala -14 EFAULT,
 * componente de mas de 255 -36
 * ENAMETOOLONG y dev y argumentos
 * extra ignorados para tipos que no
 * son dispositivo. mknodat: tras el
 * modo, ruta vacia -2 y nula -14
 * antes que el dirfd, dirfd malo
 * relativo -9 EBADF (tambien con
 * componente largo), absoluto ignora
 * el dirfd, consola relativa -20
 * ENOTDIR, dirfd de directorio y
 * O_PATH valen y el dirfd se trunca
 * a int. Limites honestos: solo la
 * raiz resuelve y ya existe, sin
 * persistencia; sin WiFi real todavia.
 * Corre el ultimo, tras DURO.ELF, y
 * no mueve estado alguno. Sale 154 por
 * exit_group solo si todo verifico, con
 * codigo de fallo distinto por
 * comprobacion (732-738, la serie
 * siguiente a la de enlace duro
 * 725-731). */
static const char mensaje[] =
    "cargador: nodo especial raiz Linux verificado en anillo 3\n";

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
    /* mknod con modo valido sobre la
     * raiz que ya existe: -17 EEXIST
     * por cualquier forma y tipo, con
     * dev y argumentos extra ignorados. */
    if (linux_syscall6(133, (long)".", 0010600, 9, 9, 9, 9)
               != -17
        || linux_syscall6(133, (long)"..", 0100600, 0, 0, 0, 0)
               != -17
        || linux_syscall6(133, (long)"/", 0, 0, 0, 0, 0) != -17
        || linux_syscall6(133, (long)"//", 0600, 0, 0, 0, 0)
               != -17
        || linux_syscall6(133, (long)"./", 0140600, 0, 0, 0, 0)
               != -17
        || linux_syscall6(133, (long)"../", 0020600, 0x103, 0, 0,
                          0)
               != -17
        || linux_syscall6(133, (long)".", 0060600, 0x800, 0, 0,
                          0)
               != -17
        || linux_syscall6(133, (long)".", 0017777, 0, 0, 0, 0)
               != -17)
        return 732; /* existente no dio -17 */
    /* El modo manda primero: tipo
     * directorio -1 EPERM y otro tipo
     * -22 EINVAL incluso con ruta nula,
     * vacia, ausente o larga; el modo
     * se trunca a u32. */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    if (linux_syscall6(133, (long)".", 0040755, 0, 0, 0, 0) != -1
        || linux_syscall6(133, (long)"no671", 0040755, 0, 0, 0,
                          0)
               != -1
        || linux_syscall6(133, (long)"", 0040755, 0, 0, 0, 0)
               != -1
        || linux_syscall6(133, 0, 0040755, 0, 0, 0, 0) != -1
        || linux_syscall6(133, (long)larga, 0040755, 0, 0, 0, 0)
               != -1
        || linux_syscall6(133, (long)".", 0030600, 0, 0, 0, 0)
               != -22
        || linux_syscall6(133, (long)"no671", 0050600, 0, 0, 0,
                          0)
               != -22
        || linux_syscall6(133, (long)"", 0070600, 0, 0, 0, 0)
               != -22
        || linux_syscall6(133, 0, 0120777, 0, 0, 0, 0) != -22
        || linux_syscall6(133, (long)larga, 0110600, 0, 0, 0, 0)
               != -22
        || linux_syscall6(133, (long)".", -1, 0, 0, 0, 0) != -22
        || linux_syscall6(133, (long)".", 07777777, 0, 0, 0, 0)
               != -22
        || linux_syscall6(133, (long)".", (1L << 32) + 0010600,
                          0, 0, 0, 0)
               != -17
        || linux_syscall6(133, (long)".", (1L << 32) + 0030600,
                          0, 0, 0, 0)
               != -22)
        return 733; /* modo no mando primero */
    /* Ruta vacia, ausente, nula o mala
     * y larga con modo valido: -2, -14
     * y -36; 255 exactos ausente -2
     * declarado sin namespace. */
    if (linux_syscall6(133, (long)"", 0010600, 0, 0, 0, 0) != -2
        || linux_syscall6(133, (long)"no671", 0010600, 0, 0, 0,
                          0)
               != -2
        || linux_syscall6(133, (long)"no671/", 0010600, 0, 0, 0,
                          0)
               != -2
        || linux_syscall6(133, (long)"no671/otro", 0100600, 0, 0,
                          0, 0)
               != -2
        || linux_syscall6(133, 0, 0010600, 0, 0, 0, 0) != -14
        || linux_syscall6(133, 1, 0010600, 0, 0, 0, 0) != -14
        || linux_syscall6(133, (long)larga, 0010600, 0, 0, 0, 0)
               != -36)
        return 734; /* ruta mala no dio su error */
    for (int i = 0; i < 255; i++)
        larga[i] = 'y';
    larga[255] = 0;
    if (linux_syscall6(133, (long)larga, 0010600, 0, 0, 0, 0)
        != -2)
        return 734; /* 255 exactos ausente no dio -2 */
    for (int i = 0; i < 300; i++)
        larga[i] = 'x';
    larga[300] = 0;
    /* mknodat basico con AT_FDCWD y el
     * modo mandando tambien sobre el
     * dirfd. */
    if (linux_syscall6(259, -100, (long)".", 0010600, 0, 9, 9)
               != -17
        || linux_syscall6(259, -100, (long)"no671", 0010600, 0, 0,
                          0)
               != -2
        || linux_syscall6(259, 999, (long)"no671", 0040755, 0, 0,
                          0)
               != -1
        || linux_syscall6(259, 999, (long)"no671", 0030600, 0, 0,
                          0)
               != -22
        || linux_syscall6(259, 999, (long)"", 0040755, 0, 0, 0)
               != -1)
        return 735; /* mknodat basico o modo malo */
    /* Dirfd: malo relativo -9 tambien
     * con componente largo, pero ruta
     * vacia o nula -2 y -14 antes que
     * el dirfd; absoluto lo ignora,
     * consola relativa -20. */
    if (linux_syscall6(259, 999, (long)".", 0010600, 0, 0, 0)
               != -9
        || linux_syscall6(259, 999, (long)larga, 0010600, 0, 0,
                          0)
               != -9
        || linux_syscall6(259, 999, (long)"", 0010600, 0, 0, 0)
               != -2
        || linux_syscall6(259, 999, 0, 0010600, 0, 0, 0) != -14
        || linux_syscall6(259, 999, (long)"/", 0010600, 0, 0, 0)
               != -17
        || linux_syscall6(259, 1, (long)".", 0010600, 0, 0, 0)
               != -20)
        return 736; /* dirfd mknodat malo */
    /* Dirfd de directorio y O_PATH
     * valen, truncado a int; cerrado
     * -9; la raiz sigue intacta 040755
     * en stat. */
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fd < 3 || fdp < 3
        || linux_syscall6(259, fd, (long)".", 0010600, 0, 0, 0)
               != -17
        || linux_syscall6(259, fdp, (long)"..", 0100600, 0, 0, 0)
               != -17
        || linux_syscall6(259, fd + (1L << 32), (long)".",
                          0010600, 0, 0, 0)
               != -17
        || linux_syscall6(259, (1L << 32) - 100, (long)".",
                          0010600, 0, 0, 0)
               != -17
        || linux_syscall6(3, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(259, fd, (long)".", 0010600, 0, 0, 0)
               != -9
        || linux_syscall6(262, -100, (long)"/", (long)buf, 0, 0,
                          0)
               != 0
        || *(unsigned int *)(buf + 24) != 0040755)
        return 737; /* dirfd valido o raiz cambiada */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 738; /* write final a stdout malo */
    return 154;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $738, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
