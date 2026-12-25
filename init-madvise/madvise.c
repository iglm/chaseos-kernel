/* madvise estilo Linux (M-574): decimotercera pieza de
 * la capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571, los limites de recursos de
 * M-572 y las senales de M-573. Es la llamada con la
 * que el runtime Go devuelve memoria del monton al
 * sistema: madvise (28) con MADV_DONTNEED (4) y
 * MADV_FREE (8). Orden de validacion de Linux
 * declarado: direccion no alineada a pagina da -22
 * EINVAL primero; longitud que desborda al redondear
 * a pagina da -22; longitud 0 devuelve 0 antes de
 * mirar el consejo, como Linux; consejo desconocido
 * da -22. La longitud se redondea hacia arriba a
 * paginas enteras, como Linux. Consejos de patron
 * MADV_NORMAL (0), MADV_RANDOM (1), MADV_SEQUENTIAL
 * (2) y MADV_WILLNEED (3) se aceptan sin efecto
 * declarado (no hay readahead que ajustar) y el
 * contenido queda intacto. MADV_DONTNEED tiene efecto
 * real: las paginas vuelven a cero sin desmapear,
 * como Linux, y siguen escribibles. MADV_FREE se
 * comporta como DONTNEED inmediato declarado: Linux
 * permite que el contenido se pierda y aqui se pierde
 * de una vez, sin fingir pereza que no existe. Solo
 * sobre paginas asignadas de la arena mmap propia:
 * rango fuera de la arena (codigo, datos o pila de la
 * imagen incluidos), no asignado o cruzando a paginas
 * no asignadas da -12 ENOMEM como Linux ante un rango
 * no mapeado, sin efectos parciales y sin corromper
 * la imagen, declarado. Otros consejos de Linux dan
 * -22 declarados, no implementados todavia. Este
 * programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso escribiendo
 * patrones y releyendolos, write(1) vivo y sale 103
 * por exit_group solo si todo verifico, con un codigo
 * de fallo distinto por comprobacion (264-280).
 * Limite honesto: la arena sigue acotada tras la
 * imagen y el runtime Go todavia no corre: le falta
 * clone/hilos de verdad y una arena mayor. */
static const char mensaje[] =
    "cargador: madvise Linux verificado en anillo 3\n";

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
#define MADV_NORMAL 0L
#define MADV_RANDOM 1L
#define MADV_SEQUENTIAL 2L
#define MADV_WILLNEED 3L
#define MADV_DONTNEED 4L
#define MADV_FREE 8L
#define PATRON_A 0xA5A5A5A5A5A5A5A5UL
#define PATRON_B 0x5A5A5A5A5A5A5A5AUL

static long mmap_anon(long len, long prot)
{
    return linux_syscall6(9, 0, len, prot,
                          MAP_PRIVATE | MAP_ANONYMOUS
                              | MAP_NORESERVE,
                          -1, 0);
}

static long madvise_(long addr, long len, long advice)
{
    return linux_syscall6(28, addr, len, advice, 0, 0, 0);
}

static int pagina_en_cero(const unsigned long *p)
{
    long i;
    for (i = 0; i < 512; i++)
        if (p[i] != 0)
            return 0;
    return 1;
}

static void llenar(unsigned long *p, unsigned long patron)
{
    long i;
    for (i = 0; i < 512; i++)
        p[i] = patron;
}

static int pagina_con(const unsigned long *p, unsigned long patron)
{
    long i;
    for (i = 0; i < 512; i++)
        if (p[i] != patron)
            return 0;
    return 1;
}

__attribute__((used)) long verificar(void)
{
    unsigned long *p;
    unsigned long *q;
    long v;
    long consejo;

    /* Arena RW de 2 paginas con patron en ambas. */
    v = mmap_anon(8192, PROT_READ | PROT_WRITE);
    if (v <= 4096 || (v & 4095) != 0)
        return 264; /* mmap RW no devolvio pagina alineada */
    p = (unsigned long *)v;
    if (!pagina_en_cero(p) || !pagina_en_cero(p + 512))
        return 264; /* la arena no nacio en cero */
    llenar(p, PATRON_A);
    llenar(p + 512, PATRON_B);

    /* Consejos de patron 0..3: exito sin tocar nada. */
    for (consejo = MADV_NORMAL; consejo <= MADV_WILLNEED;
         consejo++)
        if (madvise_((long)p, 8192, consejo) != 0)
            return 265; /* consejo de patron no dio 0 */
    if (!pagina_con(p, PATRON_A)
        || !pagina_con(p + 512, PATRON_B))
        return 265; /* consejo de patron toco el contenido */

    /* DONTNEED solo la primera pagina: ceros de verdad,
     * segunda intacta y primera escribible sin desmapear. */
    if (madvise_((long)p, 4096, MADV_DONTNEED) != 0)
        return 266; /* DONTNEED no dio 0 */
    if (!pagina_en_cero(p))
        return 266; /* DONTNEED no volvio a cero */
    if (!pagina_con(p + 512, PATRON_B))
        return 266; /* DONTNEED toco la otra pagina */
    p[0] = PATRON_A;
    p[511] = PATRON_A;
    if (p[0] != PATRON_A || p[511] != PATRON_A)
        return 266; /* pagina no escribible tras DONTNEED */
    llenar(p, PATRON_A);

    /* FREE inmediato declarado: tambien ceros de verdad. */
    if (madvise_((long)p + 4096, 4096, MADV_FREE) != 0)
        return 267; /* FREE no dio 0 */
    if (!pagina_en_cero(p + 512))
        return 267; /* FREE no volvio a cero */
    if (!pagina_con(p, PATRON_A))
        return 267; /* FREE toco la otra pagina */
    llenar(p + 512, PATRON_B);
    if (!pagina_con(p + 512, PATRON_B))
        return 267; /* pagina no escribible tras FREE */

    /* Longitud parcial se redondea a pagina entera. */
    if (madvise_((long)p, 1, MADV_DONTNEED) != 0)
        return 268; /* DONTNEED longitud 1 no dio 0 */
    if (!pagina_en_cero(p))
        return 268; /* redondeo no limpio la pagina entera */
    if (!pagina_con(p + 512, PATRON_B))
        return 268; /* redondeo cruzo a la otra pagina */
    llenar(p, PATRON_A);

    /* Direccion desalineada: -22, tambien con longitud 0,
     * y sin tocar el contenido. */
    if (madvise_((long)p + 1, 4096, MADV_DONTNEED) != -22)
        return 269; /* desalineada no dio -EINVAL */
    if (madvise_((long)p + 8, 0, MADV_DONTNEED) != -22)
        return 269; /* desalineada longitud 0 no dio -EINVAL */
    if (!pagina_con(p, PATRON_A))
        return 269; /* error desalineada toco el contenido */

    /* Consejo desconocido: -22 sin tocar el contenido. */
    if (madvise_((long)p, 4096, 99) != -22)
        return 270; /* consejo 99 no dio -EINVAL */
    if (madvise_((long)p, 4096, 5) != -22)
        return 270; /* consejo 5 no declarado no dio -EINVAL */
    if (madvise_((long)p, 4096, -1) != -22)
        return 270; /* consejo -1 no dio -EINVAL */
    if (!pagina_con(p, PATRON_A))
        return 270; /* error consejo toco el contenido */

    /* Longitud 0: exito en el orden de Linux, tambien con
     * consejo malo, y sin tocar el contenido. */
    if (madvise_((long)p, 0, MADV_DONTNEED) != 0)
        return 271; /* longitud 0 no dio 0 */
    if (madvise_((long)p, 0, 99) != 0)
        return 271; /* longitud 0 consejo malo no dio 0 */
    if (!pagina_con(p, PATRON_A))
        return 271; /* longitud 0 toco el contenido */

    /* Longitud que desborda al redondear: -22. */
    if (madvise_((long)p, -4096L, MADV_DONTNEED) != -22)
        return 272; /* desborde no dio -EINVAL */
    if (!pagina_con(p, PATRON_A))
        return 272; /* error desborde toco el contenido */

    /* Rango fuera de la arena: -12 ENOMEM declarado. */
    if (madvise_(0x10000000L, 4096, MADV_DONTNEED) != -12)
        return 273; /* fuera de arena no dio -ENOMEM */
    if (madvise_(0, 4096, MADV_NORMAL) != -12)
        return 273; /* direccion 0 no dio -ENOMEM */

    /* Imagen propia rechazada -12 sin corromperla: la
     * pagina de datos de este programa no es arena. */
    v = (long)mensaje & ~4095L;
    if (madvise_(v, 4096, MADV_DONTNEED) != -12)
        return 274; /* imagen no dio -ENOMEM declarado */
    if (mensaje[0] != 'c' || mensaje[10] != 'm')
        return 274; /* la imagen quedo corrompida */

    /* Rango cruzando a no asignado: -12 sin parciales.
     * Se libera la segunda pagina y se pide el rango
     * entero: la primera debe quedar con su patron. */
    if (linux_syscall6(11, (long)p + 4096, 4096, 0, 0, 0, 0)
        != 0)
        return 275; /* munmap segunda pagina */
    if (madvise_((long)p, 8192, MADV_DONTNEED) != -12)
        return 275; /* cruce a liberado no dio -ENOMEM */
    if (!pagina_con(p, PATRON_A))
        return 275; /* efecto parcial pese al error */
    if (madvise_((long)p + 4096, 4096, MADV_DONTNEED) != -12)
        return 276; /* liberado no dio -ENOMEM */
    if (madvise_((long)p, 8192, MADV_NORMAL) != -12)
        return 276; /* cruce patron no dio -ENOMEM */

    /* DONTNEED sobre PROT_NONE: exito y al comprometer
     * con mprotect la pagina se lee en cero. */
    v = mmap_anon(4096, PROT_NONE);
    if (v <= 4096 || (v & 4095) != 0)
        return 277; /* mmap PROT_NONE */
    q = (unsigned long *)v;
    if (madvise_((long)q, 4096, MADV_DONTNEED) != 0)
        return 277; /* DONTNEED PROT_NONE no dio 0 */
    if (linux_syscall6(10, (long)q, 4096,
                       PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 277; /* mprotect tras DONTNEED */
    if (!pagina_en_cero(q))
        return 277; /* PROT_NONE no quedo en cero */

    /* DONTNEED sobre PROT_READ con patron: el nucleo
     * limpia sin depender de que anillo 3 pueda escribir
     * y la proteccion se conserva. */
    llenar(q, PATRON_B);
    if (linux_syscall6(10, (long)q, 4096, PROT_READ, 0, 0, 0)
        != 0)
        return 278; /* mprotect a PROT_READ */
    if (madvise_((long)q, 4096, MADV_FREE) != 0)
        return 278; /* FREE PROT_READ no dio 0 */
    if (!pagina_en_cero(q))
        return 278; /* PROT_READ no volvio a cero */
    if (linux_syscall6(10, (long)q, 4096,
                       PROT_READ | PROT_WRITE, 0, 0, 0) != 0)
        return 278; /* mprotect de vuelta a RW */
    q[0] = PATRON_A;
    if (q[0] != PATRON_A)
        return 278; /* no escribible tras FREE PROT_READ */

    /* Liberar todo y confirmar write(1) vivo: la imagen
     * rechazada antes sigue intacta. */
    if (linux_syscall6(11, (long)p, 4096, 0, 0, 0, 0) != 0)
        return 279; /* munmap final de p */
    if (linux_syscall6(11, (long)q, 4096, 0, 0, 0, 0) != 0)
        return 279; /* munmap final de q */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 280; /* write(1) tras madvise */

    return 103;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 281 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $281, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
