/* Getdents clasico de la raiz estilo Linux
 * (M-676): sexagesima octava pieza de la
 * capa minima de llamadas Linux, tras utime
 * de M-675. getdents (78) sobre el descriptor
 * de la unica raiz "/" declarada, sin
 * namespace de archivos montado todavia:
 * complemento clasico de getdents64 (217) de
 * M-640, con la misma posicion del descriptor.
 * Medido con syscall cruda en el Linux real
 * sobre directorio vacio: dos entradas
 * linux_dirent de 24 bytes (48 en total),
 * nombre en el byte 18, tipo directorio (4)
 * en el ultimo byte del registro (23), inodo
 * 1 en ambas (la raiz es su propio padre),
 * d_off 1 tras "." y 2147483647 tras "..",
 * siguiente llamada 0 y al final 0 antes de
 * mirar el buffer, buffer de 24 a 47 da solo
 * la primera y deja la posicion en 1, buffer
 * menor de 24 o cuenta negativa -22 EINVAL
 * sin mover la posicion, fd malo -9 EBADF,
 * no directorio -20 ENOTDIR, O_PATH -9,
 * buffer nulo o malo -14 EFAULT sin mover,
 * posicion compartida con getdents64 y con
 * lseek (rebobina), duplicado comparte
 * posicion y extra ignorados.
 * Limites honestos: solo la raiz y sus dos
 * entradas, sin permisos ni usuarios; sin
 * WiFi real todavia.
 * Corre el ultimo, tras UTIME.ELF. Sale 158
 * por exit_group solo si todo verifico, con
 * codigo de fallo distinto por comprobacion
 * (754-758, la serie siguiente a la de utime
 * 749-753). */
static const char mensaje[] =
    "cargador: getdents clasico raiz Linux verificado en anillo 3\n";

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

/* Entrada linux_dirent clasica en off: inodo
 * 1, d_off esperado, reclen 24, nombre desde
 * el byte 18 con su NUL y ceros de relleno,
 * tipo 4 en el ultimo byte (23). */
static int entrada_ok(long off, long doff, const char *nombre)
{
    if (leer64(off) != 1 || leer64(off + 8) != doff
        || leer16(off + 16) != 24 || buf[off + 23] != 4)
        return 0;
    for (long i = 0; i < 5; i++) {
        unsigned char esperado = 0;
        if (nombre[i] != 0)
            esperado = (unsigned char)nombre[i];
        else if (i > 0 && nombre[i - 1] == 0)
            esperado = 0;
        if (buf[off + 18 + i] != esperado)
            return 0;
        if (nombre[i] == 0) {
            for (long j = i + 1; j < 5; j++)
                if (buf[off + 18 + j] != 0)
                    return 0;
            return 1;
        }
    }
    return 1;
}

__attribute__((used)) long verificar(void)
{
    long fd = linux_syscall6(2, (long)"/", 0200000, 0, 0, 0, 0);
    if (fd < 3)
        return 754;
    /* Listado completo clasico: "." y "..",
     * 48 bytes, extra ignorados, y fin (0)
     * despues incluso con buffer malo o
     * cuenta corta, como el medido. */
    if (linux_syscall6(78, fd, (long)buf, 256, 9, 9, 0) != 48
        || !entrada_ok(0, 1, ".")
        || !entrada_ok(24, 2147483647L, ".."))
        return 754; /* listado clasico malo */
    if (linux_syscall6(78, fd, (long)buf, 256, 0, 0, 0) != 0
        || linux_syscall6(78, fd, 0, 256, 0, 0, 0) != 0
        || linux_syscall6(78, fd, (long)buf, 1, 0, 0, 0) != 0)
        return 754; /* no dio fin tras ".." */
    /* Rebobinar y listar por partes; la
     * posicion se comparte con getdents64:
     * tras la primera clasica, la de 64 da
     * ".." en su formato, y al reves. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(78, fd, (long)buf, 24, 0, 0, 0) != 24
        || !entrada_ok(0, 1, ".")
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 1
        || linux_syscall6(217, fd, (long)buf, 47, 0, 0, 0) != 24
        || leer64(0) != 1 || leer64(8) != 2147483647L
        || leer16(16) != 24 || buf[18] != 4
        || buf[19] != '.' || buf[20] != '.' || buf[21] != 0
        || linux_syscall6(78, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 755; /* partes o posicion compartida mal */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(217, fd, (long)buf, 24, 0, 0, 0) != 24
        || linux_syscall6(78, fd, (long)buf, 47, 0, 0, 0) != 24
        || !entrada_ok(0, 2147483647L, "..")
        || linux_syscall6(217, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 755; /* compartida al reves mala */
    /* Buffer corto: -22 sin mover la posicion. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0
        || linux_syscall6(78, fd, (long)buf, 23, 0, 0, 0) != -22
        || linux_syscall6(78, fd, (long)buf, 0, 0, 0, 0) != -22
        || linux_syscall6(78, fd, (long)buf, -1, 0, 0, 0) != -22
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 0)
        return 756; /* buffer corto no dio -EINVAL */
    /* Buffer nulo o malo: -14 sin mover. */
    if (linux_syscall6(78, fd, 0, 256, 0, 0, 0) != -14
        || linux_syscall6(78, fd, 1, 256, 0, 0, 0) != -14
        || linux_syscall6(8, fd, 0, 1, 0, 0, 0) != 0)
        return 756; /* buffer malo no dio -EFAULT */
    /* fd malo -9, consola -20, O_PATH -9. */
    if (linux_syscall6(78, 999, (long)buf, 256, 0, 0, 0) != -9
        || linux_syscall6(78, -1, (long)buf, 256, 0, 0, 0) != -9
        || linux_syscall6(78, 0, (long)buf, 256, 0, 0, 0) != -20
        || linux_syscall6(78, 1, (long)buf, 256, 0, 0, 0) != -20)
        return 757; /* fd no directorio mal tratado */
    long fdp = linux_syscall6(2, (long)"/", 010000000, 0, 0, 0, 0);
    if (fdp < 3
        || linux_syscall6(78, fdp, (long)buf, 256, 0, 0, 0) != -9)
        return 757; /* O_PATH no dio -EBADF */
    /* Descriptor duplicado comparte posicion:
     * listar por el duplicado agota el original. */
    if (linux_syscall6(8, fd, 0, 0, 0, 0, 0) != 0)
        return 758;
    long dup = linux_syscall6(32, fd, 0, 0, 0, 0, 0);
    if (dup < 3
        || linux_syscall6(78, dup, (long)buf, 256, 0, 0, 0) != 48
        || !entrada_ok(0, 1, ".")
        || linux_syscall6(78, fd, (long)buf, 256, 0, 0, 0) != 0)
        return 758; /* duplicado no compartio posicion */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 758; /* write final a stdout malo */
    return 158;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     "mov $758, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
