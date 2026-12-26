/* Listar directorio raiz estilo Linux
 * (M-640): quincuagesima primera pieza de la
 * capa minima de llamadas Linux, tras abrir
 * directorio de M-639. getdents64 (217) sobre
 * el descriptor de la unica raiz "/"
 * declarada, sin namespace de archivos
 * montado todavia: la raiz solo contiene "."
 * y "..", ambas tipo directorio (4) con
 * inodo 1 (la raiz es su propio padre), sin
 * fingir archivos. Medido con syscall cruda
 * en el Linux real sobre directorio vacio:
 * dos entradas linux_dirent64 de 24 bytes
 * cada una (48 en total), d_off 1 tras "."
 * y 2147483647 tras "..", segunda llamada 0
 * (fin), lseek a 0 rebobina y vuelve a dar
 * 48, buffer de 24 a 47 da solo "." y la
 * posicion queda en 1, buffer menor de 24
 * -22 EINVAL sin mover la posicion, fd malo
 * -9 EBADF, fd que no es directorio -20
 * ENOTDIR, O_PATH -9, buffer nulo o malo
 * -14 EFAULT sin mover la posicion, cuenta
 * negativa -22. Limites honestos: solo la
 * raiz y sus dos entradas, sin permisos ni
 * usuarios; sin WiFi real todavia.
 * Sale 141 por exit_group solo si todo
 * verifico, con codigo de fallo distinto por
 * comprobacion (629-636, la serie siguiente a
 * la de abrir directorio 621-628). */
static const char mensaje[] =
    "cargador: listar directorio Linux verificado en anillo 3\n";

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

static long leer64(long off)
{
    long v = 0;
    for (int i = 7; i >= 0; i--)
        v = (v << 8) | buf[off + i];
    return v;
}

static long leer16(long off)
{
    return buf[off] | (buf[off + 1] << 8);
}

/* Entrada linux_dirent64 en off: inodo 1,
 * d_off esperado, reclen 24, tipo 4 y el
 * nombre con su NUL. */
static int entrada_ok(long off, long doff, const char *nombre)
{
    if (leer64(off) != 1 || leer64(off + 8) != doff
        || leer16(off + 16) != 24 || buf[off + 18] != 4)
        return 0;
    for (long i = 0;; i++) {
        if (buf[off + 19 + i] != (unsigned char)nombre[i])
            return 0;
        if (nombre[i] == 0)
            return 1;
    }
}

__attribute__((used)) long verificar(void)
{
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    if (fd < 3)
        return 629;
    /* Listado completo: "." y "..", 48 bytes,
     * y la siguiente llamada da fin (0). */
    if (linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 48
        || !entrada_ok(0, 1, ".")
        || !entrada_ok(24, 2147483647L, ".."))
        return 629; /* listado de la raiz malo */
    if (linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 629; /* no dio fin tras ".." */
    /* Rebobinar con lseek y listar de nuevo. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 48
        || !entrada_ok(0, 1, "."))
        return 630; /* rebobinado no repitio */
    /* Buffer justo para una: solo "." y luego
     * ".." en la llamada siguiente. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(217, fd, (long)buf, 24, 0, 0, 0) != 24
        || !entrada_ok(0, 1, ".")
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 1
        || linux_syscall6(217, fd, (long)buf, 47, 0, 0, 0) != 24
        || !entrada_ok(0, 2147483647L, "..")
        || linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 631; /* listado por partes malo */
    /* Buffer corto: -22 sin mover la posicion. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(217, fd, (long)buf, 23, 0, 0, 0) != -22
        || linux_syscall6(217, fd, (long)buf, 0, 0, 0, 0) != -22
        || linux_syscall6(217, fd, (long)buf, -1, 0, 0, 0) != -22
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 0)
        return 632; /* buffer corto no dio -EINVAL */
    /* Buffer nulo o malo: -14 sin mover. */
    if (linux_syscall6(217, fd, 0, 256, 0, 0, 0) != -14
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 0)
        return 633; /* buffer nulo no dio -EFAULT */
    /* fd malo -9, consola -20, O_PATH -9. */
    if (linux_syscall6(217, 999, (long)buf, 256, 0, 0, 0) != -9
        || linux_syscall6(217, -1, (long)buf, 256, 0, 0, 0) != -9
        || linux_syscall6(217, 0, (long)buf, 256, 0, 0, 0) != -20
        || linux_syscall6(217, 1, (long)buf, 256, 0, 0, 0) != -20)
        return 634; /* fd no directorio mal tratado */
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fdp < 3
        || linux_syscall6(217, fdp, (long)buf, 256, 0, 0, 0) != -9)
        return 635; /* O_PATH no dio -EBADF */
    /* Descriptor duplicado comparte posicion:
     * listar por el duplicado agota el original. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0)
        return 636;
    long dup = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (dup < 3
        || linux_syscall6(217, dup, (long)buf, 256, 0, 0, 0) != 48
        || linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 636; /* duplicado no compartio posicion */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 636; /* write final a stdout malo */
    return 141;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $636, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
