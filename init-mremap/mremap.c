/* mremap estilo Linux (M-608): trigesima cuarta
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras mlock de M-607. Es
 * mremap (25) sobre la arena anonima de M-555,
 * verificada contra el Linux real medido con
 * syscall cruda: banderas fuera de MAYMOVE(1)|
 * FIXED(2)|DONTUNMAP(4) o FIXED/DONTUNMAP sin
 * MAYMOVE -22 EINVAL; direccion vieja no alineada
 * -22; tamano viejo o nuevo 0 -22; tamanos
 * redondeados hacia arriba a paginas; tamano
 * enorme -22; rango viejo no mapeado o nulo -14
 * EFAULT; encoger queda en el sitio y lo liberado
 * al recrecer vuelve en cero; crecer en el sitio
 * si lo siguiente esta libre, tambien sin MAYMOVE,
 * con paginas nuevas en cero; crecer pegado a otro
 * mapeo sin MAYMOVE -12 ENOMEM y con MAYMOVE mueve
 * copiando contenido, proteccion por pagina y
 * bloqueo mlock; mismo tamano devuelve la misma
 * direccion; MREMAP_FIXED mueve a la direccion
 * pedida reemplazando lo que hubiera, nueva no
 * alineada -22, nula -1 EPERM, sobre si mismo -22;
 * MREMAP_DONTUNMAP solo con el mismo tamano (otro
 * -22 medido) y deja el origen reservado PROT_NONE.
 * Limites honestos: sin fronteras de VMA todavia,
 * el rango viejo entero debe estar asignado en la
 * arena y sin marca de monton brk (cruzar a
 * liberado -14, monton -22, declarados), el
 * destino FIXED debe caber en la arena sin solapar
 * el origen ni tocar el monton (-22 declarado),
 * las paginas extra heredan la proteccion de la
 * ultima vieja y el bloqueo mlockall FUTURE, la
 * residencia mincore copiada se conserva, la arena
 * sigue acotada tras la imagen y el runtime Go
 * todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor; sin
 * WiFi real todavia. Este programa, desde anillo 3
 * y con la instruccion syscall real, verifica todo
 * eso y sale 124 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (496-504, la serie siguiente a la
 * de mlock 487-495). */
static const char mensaje[] =
    "cargador: mremap Linux verificado en anillo 3\n";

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
#define MAP_PRIVATE 0x02L
#define MAP_ANONYMOUS 0x20L
#define MAP_NORESERVE 0x4000L
#define PAGINA 4096L
#define ENORME ((long)0x4000000000000000L)

static unsigned char vec[16];

static long mmap_anon(long len, long prot)
{
    return linux_syscall6(9, 0, len, prot,
                          MAP_PRIVATE | MAP_ANONYMOUS
                              | MAP_NORESERVE,
                          -1, 0);
}

static long munmap_(long addr, long len)
{
    return linux_syscall6(11, addr, len, 0, 0, 0, 0);
}

static long mremap_(long addr, long viejo, long nuevo,
                    long banderas, long destino)
{
    return linux_syscall6(25, addr, viejo, nuevo, banderas,
                          destino, 0);
}

static long mincore_(long addr, long len)
{
    vec[0] = 0xAA;
    vec[1] = 0xAA;
    if (linux_syscall6(27, addr, len, (long)vec, 0, 0, 0) != 0)
        return -1;
    if (len <= PAGINA)
        return vec[0];
    return vec[0] | (vec[1] << 8);
}

__attribute__((used)) long verificar(void)
{
    long p, q, r, t, inicio;
    volatile unsigned char *b;

    /* Basico: mismo tamano y encoger quedan en el
     * sitio, lo liberado al recrecer vuelve en cero
     * y los tamanos se redondean a paginas. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 496; /* mapeo basico malo */
    b = (volatile unsigned char *)p;
    b[0] = 11;
    b[PAGINA] = 22;
    if (mremap_(p, 2 * PAGINA, 2 * PAGINA, 0, 0) != p
        || mremap_(p, 2 * PAGINA, PAGINA + 1, 0, 0) != p
        || b[PAGINA] != 22
        || mremap_(p, PAGINA + 1, PAGINA, 1, 0) != p
        || b[0] != 11
        || mremap_(p, PAGINA, 2 * PAGINA, 0, 0) != p
        || b[0] != 11 || b[PAGINA] != 0)
        return 496; /* encoger o recrecer malo */
    if (munmap_(p, 2 * PAGINA) != 0)
        return 496; /* liberar basico malo */

    /* Crecer pegado a otro mapeo: sin MAYMOVE -12,
     * con MAYMOVE mueve copiando y el vecino queda
     * intacto con la pagina nueva en cero. */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    q = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || q != p + PAGINA)
        return 497; /* vecino no pegado */
    b = (volatile unsigned char *)p;
    b[0] = 33;
    ((volatile unsigned char *)q)[0] = 44;
    if (mremap_(p, PAGINA, 2 * PAGINA, 0, 0) != -12)
        return 497; /* crecer pegado sin maymove no dio -12 */
    r = mremap_(p, PAGINA, 2 * PAGINA, 1, 0);
    if (r <= PAGINA || r == p || r == q || r == q - PAGINA)
        return 497; /* maymove no movio */
    b = (volatile unsigned char *)r;
    if (mincore_(r, 2 * PAGINA) != 1
        || b[0] != 33 || b[PAGINA] != 0
        || ((volatile unsigned char *)q)[0] != 44)
        return 497; /* copia o residencia mala */
    if (munmap_(r, 2 * PAGINA) != 0 || munmap_(q, PAGINA) != 0)
        return 497; /* liberar maymove malo */

    /* Errores: banderas, alineacion, tamanos y
     * rango viejo como el Linux real medido. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 498; /* mapeo errores malo */
    if (mremap_(p, 2 * PAGINA, PAGINA, 8, 0) != -22
        || mremap_(p, 2 * PAGINA, PAGINA, 2, p) != -22
        || mremap_(p, 2 * PAGINA, PAGINA, 4, 0) != -22
        || mremap_(p, 2 * PAGINA, PAGINA, 9, 0) != -22
        || mremap_(p + 100, PAGINA, PAGINA, 0, 0) != -22
        || mremap_(p, 0, PAGINA, 0, 0) != -22
        || mremap_(p, PAGINA, 0, 0, 0) != -22
        || mremap_(p, PAGINA, ENORME, 1, 0) != -22
        || mremap_(0x10000, PAGINA, 2 * PAGINA, 1, 0) != -14
        || mremap_(0, PAGINA, 2 * PAGINA, 1, 0) != -14)
        return 498; /* error de validacion malo */
    if (munmap_(p + PAGINA, PAGINA) != 0
        || mremap_(p, 2 * PAGINA, PAGINA, 0, 0) != -14
        || munmap_(p, PAGINA) != 0)
        return 498; /* cruce a liberado malo */

    /* FIXED: mueve al destino libre, reemplaza el
     * ocupado y rechaza si mismo, no alineado, nulo
     * y fuera de la arena declarado. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    t = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || t <= PAGINA || munmap_(t, 2 * PAGINA) != 0)
        return 499; /* preparar fixed malo */
    b = (volatile unsigned char *)p;
    b[0] = 55;
    b[PAGINA] = 66;
    if (mremap_(p, 2 * PAGINA, 2 * PAGINA, 3, t) != t
        || ((volatile unsigned char *)t)[0] != 55
        || ((volatile unsigned char *)t)[PAGINA] != 66
        || munmap_(t, 2 * PAGINA) != 0)
        return 499; /* fixed a libre malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    q = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || q <= PAGINA)
        return 499; /* preparar reemplazo malo */
    ((volatile unsigned char *)p)[0] = 77;
    ((volatile unsigned char *)q)[0] = 88;
    if (mremap_(p, PAGINA, PAGINA, 3, q) != q
        || ((volatile unsigned char *)q)[0] != 77
        || mremap_(q, PAGINA, PAGINA, 3, q) != -22
        || mremap_(q, PAGINA, PAGINA, 3, q + 100) != -22
        || mremap_(q, PAGINA, PAGINA, 3, 0) != -1
        || mremap_(q, PAGINA, PAGINA, 3, 0x100000000L) != -22
        || munmap_(q, PAGINA) != 0)
        return 499; /* fixed reemplazo o errores malos */

    /* DONTUNMAP: solo mismo tamano, mueve copiando
     * y el origen queda reservado PROT_NONE que
     * mincore ve no residente y munmap libera. */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA)
        return 500; /* mapeo dontunmap malo */
    ((volatile unsigned char *)p)[0] = 99;
    if (mremap_(p, PAGINA, 2 * PAGINA, 5, 0) != -22)
        return 500; /* dontunmap crecer no dio -22 */
    r = mremap_(p, PAGINA, PAGINA, 5, 0);
    if (r <= PAGINA || r == p
        || ((volatile unsigned char *)r)[0] != 99
        || mincore_(p, PAGINA) != 0
        || linux_syscall6(10, p, PAGINA, PROT_READ | PROT_WRITE,
                          0, 0, 0) != 0
        || munmap_(p, PAGINA) != 0
        || munmap_(r, PAGINA) != 0)
        return 500; /* dontunmap o reserva mala */

    /* Proteccion por pagina y bloqueo mlock se
     * mueven con la copia: DONTNEED sobre la
     * bloqueada movida sigue -22 y la de solo
     * lectura se puede comprometer despues. */
    p = mmap_anon(2 * PAGINA, PROT_READ | PROT_WRITE);
    q = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p <= PAGINA || q != p + 2 * PAGINA)
        return 501; /* vecino proteccion no pegado */
    b = (volatile unsigned char *)p;
    b[0] = 21;
    b[PAGINA] = 22;
    if (linux_syscall6(149, p, PAGINA, 0, 0, 0, 0) != 0
        || linux_syscall6(10, p + PAGINA, PAGINA, PROT_READ,
                          0, 0, 0) != 0)
        return 501; /* preparar proteccion malo */
    r = mremap_(p, 2 * PAGINA, 3 * PAGINA, 1, 0);
    if (r <= PAGINA || r == p)
        return 501; /* mover proteccion malo */
    b = (volatile unsigned char *)r;
    if (b[0] != 21 || b[PAGINA] != 22 || b[2 * PAGINA] != 0
        || linux_syscall6(28, r, PAGINA, 4, 0, 0, 0) != -22
        || linux_syscall6(10, r + PAGINA, PAGINA,
                          PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 501; /* bloqueo o proteccion no se movio */
    b[PAGINA] = 23;
    if (b[PAGINA] != 23
        || linux_syscall6(150, r, PAGINA, 0, 0, 0, 0) != 0
        || munmap_(r, 3 * PAGINA) != 0
        || munmap_(q, PAGINA) != 0)
        return 501; /* liberar proteccion malo */

    /* PROT_NONE encoge en el sitio y crece moviendo
     * si esta pegado, y el monton brk no se mueve
     * declarado. */
    p = mmap_anon(2 * PAGINA, PROT_NONE);
    if (p <= PAGINA || mremap_(p, 2 * PAGINA, PAGINA, 0, 0) != p)
        return 502; /* protnone encoger malo */
    q = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (q != p + PAGINA)
        return 502; /* vecino protnone no pegado */
    r = mremap_(p, PAGINA, 2 * PAGINA, 1, 0);
    if (r <= PAGINA || r == p
        || linux_syscall6(10, r, 2 * PAGINA,
                          PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 502; /* protnone crecer malo */
    ((volatile unsigned char *)r)[PAGINA] = 31;
    if (((volatile unsigned char *)r)[PAGINA] != 31
        || munmap_(r, 2 * PAGINA) != 0
        || munmap_(q, PAGINA) != 0)
        return 502; /* liberar protnone malo */
    inicio = linux_syscall6(12, 0, 0, 0, 0, 0, 0);
    if (inicio <= PAGINA
        || linux_syscall6(12, inicio + PAGINA, 0, 0, 0, 0, 0)
               != inicio + PAGINA
        || mremap_(inicio, PAGINA, 2 * PAGINA, 1, 0) != -22
        || linux_syscall6(12, inicio, 0, 0, 0, 0, 0) != inicio)
        return 503; /* monton mremap malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 504; /* write final a stdout malo */

    return 124;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 504 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $504, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
