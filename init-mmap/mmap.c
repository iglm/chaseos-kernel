/* mmap anonimo estilo Linux (M-555): cuarta pieza de la
 * capa minima de llamadas Linux que el runtime Go espera,
 * tras la pila de entrada de M-548, la entrada syscall de
 * M-549 y el TLS de M-552. El runtime Go reserva su arena
 * con mmap(PROT_NONE, MAP_PRIVATE|MAP_ANONYMOUS|
 * MAP_NORESERVE) y la compromete por trozos con
 * mprotect(PROT_READ|PROT_WRITE); sin esto no hay heap.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real de seis argumentos (rdi/rsi/rdx/r10/r8/r9,
 * el tronco extendido en esta corrida), verifica: mmap
 * RW de 2 paginas devuelve direccion alineada a pagina y
 * en cero, se escribe y relee en ambas paginas y write(1)
 * acepta el bufer que vive en la arena; mmap PROT_NONE
 * de 1 pagina devuelve otra direccion distinta y
 * mprotect a RW la hace usable y en cero; mmap
 * PROT_READ devuelve pagina legible en cero; los casos
 * malos devuelven el -errno exacto (longitud 0, PROT_EXEC
 * por W^X, sin MAP_ANONYMOUS, direccion pista no nula y
 * desplazamiento no cero: -22 EINVAL; fd distinto de -1:
 * -9 EBADF; longitud mayor que la arena: -12 ENOMEM);
 * munmap parcial de la segunda pagina funciona y sobre
 * lo ya liberado mprotect devuelve -12 y munmap -22;
 * munmap desalineado o de longitud 0 devuelve -22; la
 * pagina liberada se reusa con first-fit y vuelve en
 * cero pese a traer patron escrito; munmap de todo lo
 * demas devuelve 0, write(1) sigue vivo y sale 94 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (131-148).
 * Limite honesto: arena acotada a las paginas libres de
 * la ventana de usuario de 511 tras la imagen y la pila,
 * sin MAP_FIXED ni respaldo en archivo, sin ejecucion en
 * la arena (W^X), futex aun no existe y el runtime Go
 * todavia no corre. */
static const char mensaje[] =
    "cargador: mmap Linux anonimo verificado en anillo 3\n";
static const char mensaje_arena[] =
    "cargador: write desde la arena mmap verificado\n";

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

#define PROT_NONE 0L
#define PROT_READ 1L
#define PROT_WRITE 2L
#define PROT_EXEC 4L
#define MAP_PRIVATE 0x02L
#define MAP_ANONYMOUS 0x20L
#define MAP_NORESERVE 0x4000L

static long mmap_anon(long len, long prot, long flags)
{
    return linux_syscall6(9, 0, len, prot, flags, -1, 0);
}

void _start(void);

__attribute__((used)) long verificar(void)
{
    long flags = MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE;
    unsigned long *p;
    unsigned long *q;
    unsigned long *r;
    long v;

    /* mmap RW de 2 paginas: direccion alineada, en cero,
     * escribible y legible en ambas paginas. */
    v = mmap_anon(8192, PROT_READ | PROT_WRITE, flags);
    if (v <= 4096 || (v & 4095) != 0)
        return 131; /* mmap RW no devolvio pagina alineada */
    p = (unsigned long *)v;
    if (p[0] != 0 || p[511] != 0 || p[512] != 0 || p[1023] != 0)
        return 132; /* la arena no nacio en cero */
    p[0] = 0x1122334455667788UL;
    p[512] = 0x99AABBCCDDEEFF00UL;
    p[1023] = 0x0123456789ABCDEFUL;
    if (p[0] != 0x1122334455667788UL
        || p[512] != 0x99AABBCCDDEEFF00UL
        || p[1023] != 0x0123456789ABCDEFUL)
        return 133; /* escritura/relectura en la arena */

    /* write(1) acepta un bufer que vive en la arena mmap,
     * no solo en la imagen cargada. */
    {
        char *destino = (char *)p;
        long i;
        for (i = 0; mensaje_arena[i] != '\0'; i++)
            destino[i] = mensaje_arena[i];
        if (linux_syscall6(1, 1, (long)destino, i, 0, 0, 0) != i)
            return 134; /* write(1) desde la arena */
    }

    /* Reserva PROT_NONE como la del runtime Go, en otra
     * direccion, y compromiso con mprotect a RW: nace en
     * cero y queda escribible. */
    v = mmap_anon(4096, PROT_NONE, flags);
    if (v <= 4096 || (v & 4095) != 0 || v == (long)p
        || v == (long)p + 4096)
        return 135; /* mmap PROT_NONE */
    q = (unsigned long *)v;
    if (linux_syscall6(10, (long)q, 4096,
                       PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 136; /* mprotect PROT_NONE -> RW */
    if (q[0] != 0 || q[511] != 0)
        return 137; /* la reserva no estaba en cero */
    q[0] = 0xFEEDFACE12345678UL;
    if (q[0] != 0xFEEDFACE12345678UL)
        return 137; /* escritura tras mprotect */

    /* Pagina solo lectura: legible y en cero. */
    v = mmap_anon(4096, PROT_READ, flags);
    if (v <= 4096 || (v & 4095) != 0)
        return 138; /* mmap PROT_READ */
    r = (unsigned long *)v;
    if (r[0] != 0 || r[511] != 0)
        return 138; /* PROT_READ no nacio en cero */
    if (linux_syscall6(11, (long)r, 4096, 0, 0, 0, 0) != 0)
        return 138; /* munmap de la pagina PROT_READ */

    /* Casos malos con -errno exacto, uno por codigo. */
    if (mmap_anon(0, PROT_READ | PROT_WRITE, flags) != -22)
        return 139; /* longitud 0 no dio -EINVAL */
    if (mmap_anon(4096, PROT_READ | PROT_EXEC, flags) != -22)
        return 140; /* PROT_EXEC (W^X) no dio -EINVAL */
    if (mmap_anon(4096, PROT_READ | PROT_WRITE,
                  MAP_PRIVATE) != -22)
        return 141; /* sin MAP_ANONYMOUS no dio -EINVAL */
    if (linux_syscall6(9, 0, 4096, PROT_READ | PROT_WRITE,
                       flags, 3, 0) != -9)
        return 142; /* fd distinto de -1 no dio -EBADF */
    if (linux_syscall6(9, 0, 4096, PROT_READ | PROT_WRITE,
                       flags, -1, 4096) != -22)
        return 143; /* desplazamiento no cero no dio -EINVAL */
    if (linux_syscall6(9, 0x10000000L, 4096,
                       PROT_READ | PROT_WRITE, flags, -1, 0)
        != -22)
        return 144; /* direccion pista no dio -EINVAL */
    if (mmap_anon(1L << 40, PROT_READ | PROT_WRITE, flags)
        != -12)
        return 145; /* mayor que la arena no dio -ENOMEM */

    /* munmap parcial de la segunda pagina de p; sobre lo
     * liberado, mprotect da -12 y munmap da -22. */
    if (linux_syscall6(11, (long)p + 4096, 4096, 0, 0, 0, 0)
        != 0)
        return 146; /* munmap parcial */
    if (linux_syscall6(10, (long)p + 4096, 4096,
                       PROT_READ | PROT_WRITE, 0, 0, 0) != -12)
        return 147; /* mprotect sobre liberado no dio -ENOMEM */
    if (linux_syscall6(11, (long)p + 4096, 4096, 0, 0, 0, 0)
        != -22)
        return 147; /* munmap sobre liberado no dio -EINVAL */
    if (linux_syscall6(11, (long)p + 1, 4096, 0, 0, 0, 0) != -22)
        return 148; /* munmap desalineado no dio -EINVAL */
    if (linux_syscall6(11, (long)p, 0, 0, 0, 0, 0) != -22)
        return 148; /* munmap longitud 0 no dio -EINVAL */

    /* La pagina liberada se reusa (first-fit declarado) y
     * vuelve en cero pese al patron que traia escrito. */
    v = mmap_anon(4096, PROT_READ | PROT_WRITE, flags);
    if (v != (long)p + 4096)
        return 149; /* la pagina liberada no se reuso */
    if (((unsigned long *)v)[0] != 0
        || ((unsigned long *)v)[511] != 0)
        return 150; /* la pagina reusada no volvio en cero */

    /* Liberar todo y confirmar que write(1) sigue vivo. */
    if (linux_syscall6(11, (long)p, 8192, 0, 0, 0, 0) != 0)
        return 151; /* munmap final de p y su reuso */
    if (linux_syscall6(11, (long)q, 4096, 0, 0, 0, 0) != 0)
        return 151; /* munmap final de la reserva */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 152; /* write(1) tras mmap/munmap */

    return 94;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 153 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $153, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
