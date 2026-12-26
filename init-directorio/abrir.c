/* Abrir directorio raiz estilo Linux (M-639):
 * quincuagesima pieza de la capa minima de
 * llamadas Linux, tras cambiar de directorio
 * de M-637. open (2), openat (257) y fchdir
 * (81) sobre la unica raiz "/" declarada, sin
 * namespace de archivos montado todavia,
 * coherente con getcwd/chdir (M-636/M-637) y
 * newfstatat/statx (M-592). Sin fingir
 * archivos: ningun nombre mas resuelve.
 * Medido con syscall cruda en el Linux real:
 * open("/") y openat(AT_FDCWD,".") dan fd de
 * directorio con fstat 040755, read -21
 * EISDIR, write -9 EBADF, lseek SEEK_SET/CUR
 * vale y SEEK_END -22, fchdir 0; O_WRONLY,
 * O_RDWR, O_CREAT y O_TRUNC -21, O_CREAT con
 * O_EXCL -17 EEXIST, O_DIRECT -22 EINVAL;
 * ausente/vacia -2, nula -14; openat relativo
 * dirfd malo -9, dirfd no directorio -20,
 * absoluto ignora dirfd; fchdir consola -20
 * y fd malo -9; O_PATH sin acceso (read,
 * write y lseek -9) pero fchdir 0; F_GETFL
 * trae O_LARGEFILE mas las banderas guardadas
 * sin O_CLOEXEC. Limites honestos: solo la
 * raiz, 12 instancias por proceso, sin
 * getdents todavia, sin permisos ni usuarios;
 * sin WiFi real todavia.
 * Sale 140 por exit_group solo si todo
 * verifico, con codigo de fallo distinto por
 * comprobacion (621-628, la serie siguiente a
 * la de cambiar de directorio 614-620). */
static const char mensaje[] =
    "cargador: abrir directorio Linux verificado en anillo 3\n";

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

static unsigned char buf[256] = {1};

static long leer32(long off)
{
    long v = 0;
    for (int i = 3; i >= 0; i--)
        v = (v << 8) | buf[off + i];
    return v;
}

__attribute__((used)) long verificar(void)
{
    /* open de la raiz: fd nuevo, fstat de
     * directorio 040755 ino 1, read -21,
     * write -9, lseek y fchdir 0, getcwd "/". */
    long fd = linux_syscall6(2, (long)"/", 0, 0, 0, 0, 0);
    if (fd < 3)
        return 621;
    if (linux_syscall6(5, fd, (long)buf, 0, 0, 0, 0) != 0
        || leer32(24) != 0040755)
        return 621; /* fstat no describio la raiz */
    if (linux_syscall6(0, fd, (long)buf, 8, 0, 0, 0) != -21)
        return 621; /* read no dio -EISDIR */
    if (linux_syscall6(1, fd, (long)"x", 1, 0, 0, 0) != -9)
        return 621; /* write no dio -EBADF */
    if (linux_syscall6(8, fd, 10, 0, 0, 0, 0) != 10
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 10
        || linux_syscall6(8, fd, 0, 2, 0, 0, 0) != -22)
        return 621; /* lseek de directorio malo */
    if (linux_syscall6(81, fd, 0, 0, 0, 0, 0) != 0)
        return 621; /* fchdir a la raiz no valio */
    buf[0] = buf[1] = buf[2] = 0xaa;
    if (linux_syscall6(79, (long)buf, 16, 0, 0, 0, 0) != 2
        || buf[0] != '/' || buf[1] != 0)
        return 621; /* cwd dejo de ser la raiz */
    /* openat relativo al descriptor y a
     * AT_FDCWD, absoluto ignora dirfd malo. */
    long fd2 = linux_syscall6(257, fd, (long)".",
                              0200000 /* O_DIRECTORY */, 0, 0, 0);
    if (fd2 < 3 || fd2 == fd)
        return 622;
    if (linux_syscall6(72, fd2, 3, 0, 0, 0, 0)
        != (0200000 | 0100000))
        return 622; /* GETFL sin DIRECTORY|LARGEFILE */
    long fd3 = linux_syscall6(257, -100, (long)"..", 0, 0, 0, 0);
    if (fd3 < 3)
        return 622;
    long fd4 = linux_syscall6(257, 999, (long)"/", 0, 0, 0, 0);
    if (fd4 < 3)
        return 622; /* absoluto no ignoro dirfd */
    /* Errores de ruta y dirfd medidos. */
    if (linux_syscall6(2, (long)"/no-existe-xyz", 0, 0, 0, 0, 0)
        != -2)
        return 623;
    if (linux_syscall6(2, (long)"", 0, 0, 0, 0, 0) != -2)
        return 623;
    if (linux_syscall6(2, 0, 0, 0, 0, 0, 0) != -14)
        return 623;
    if (linux_syscall6(257, 999, (long)".", 0, 0, 0, 0) != -9)
        return 623; /* dirfd malo no dio -EBADF */
    if (linux_syscall6(257, 0, (long)".", 0, 0, 0, 0) != -20)
        return 623; /* dirfd consola no dio -ENOTDIR */
    if (linux_syscall6(257, fd, (long)"no-existe-xyz", 0, 0, 0, 0)
        != -2)
        return 623;
    /* Banderas sobre directorio medidas. */
    if (linux_syscall6(2, (long)"/", 1, 0, 0, 0, 0) != -21)
        return 624; /* O_WRONLY no dio -EISDIR */
    if (linux_syscall6(2, (long)"/", 2, 0, 0, 0, 0) != -21)
        return 624; /* O_RDWR no dio -EISDIR */
    if (linux_syscall6(2, (long)"/", 0100, 0, 0, 0, 0) != -21)
        return 624; /* O_CREAT no dio -EISDIR */
    if (linux_syscall6(2, (long)"/", 0100 | 0200, 0, 0, 0, 0)
        != -17)
        return 624; /* O_CREAT|O_EXCL no dio -EEXIST */
    if (linux_syscall6(2, (long)"/", 01000, 0, 0, 0, 0) != -21)
        return 624; /* O_TRUNC no dio -EISDIR */
    if (linux_syscall6(2, (long)"/", 040000, 0, 0, 0, 0) != -22)
        return 624; /* O_DIRECT no dio -EINVAL */
    /* O_PATH: sin acceso, fchdir vale. */
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fdp < 3)
        return 625;
    if (linux_syscall6(0, fdp, (long)buf, 8, 0, 0, 0) != -9
        || linux_syscall6(8, fdp, 0, 0, 0, 0, 0) != -9
        || linux_syscall6(81, fdp, 0, 0, 0, 0, 0) != 0)
        return 625; /* O_PATH no se comporto */
    /* fchdir sobre no directorio y fd malo. */
    if (linux_syscall6(81, 0, 0, 0, 0, 0, 0) != -20
        || linux_syscall6(81, 1, 0, 0, 0, 0, 0) != -20
        || linux_syscall6(81, 999, 0, 0, 0, 0, 0) != -9
        || linux_syscall6(81, -1, 0, 0, 0, 0, 0) != -9)
        return 626;
    /* O_CLOEXEC vive en FD_CLOEXEC, no en
     * F_GETFL; cerrar libera y reabrir vale. */
    long fdc = linux_syscall6(2, (long)"/", 02000000, 0, 0, 0, 0);
    if (fdc < 3)
        return 627;
    if (linux_syscall6(72, fdc, 1, 0, 0, 0, 0) != 1
        || linux_syscall6(72, fdc, 3, 0, 0, 0, 0) != 0100000)
        return 627; /* CLOEXEC mal puesto */
    if (linux_syscall6(3, fdc, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(81, fdc, 0, 0, 0, 0, 0) != -9)
        return 627; /* cerrado no dio -EBADF */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 628; /* write final a stdout malo */
    return 140;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $628, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
