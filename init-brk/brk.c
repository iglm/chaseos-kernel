/* brk estilo Linux (M-606): trigesima segunda
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras msync/mincore de M-604, y
 * la que un malloc C (musl/glibc) usa junto a mmap.
 * Es brk (12) sobre la arena anonima de M-555: el
 * monton nace al final de la imagen, donde empieza
 * la arena, y crece sobre paginas reales de esa
 * arena marcadas como del monton, sin fingir
 * memoria que no exista; la capacidad declarada es
 * la arena entera tras la imagen, compartida con
 * mmap. Semantica verificada contra el Linux real
 * medida con syscall cruda: brk(0) devuelve el
 * break actual, que nace alineado a pagina; crecer
 * y encoger aceptan direcciones exactas al byte,
 * no solo paginas; las paginas nuevas nacen en
 * cero y escribibles; encoger libera las paginas
 * enteras sobrantes (al recrecer vuelven en cero)
 * y la cola de la pagina parcial se conserva, como
 * el Linux real; pedir por debajo del inicio del
 * monton, una direccion enorme, negativa o que no
 * cabe en la arena no mueve nada y devuelve el
 * break actual, nunca un errno, como Linux; crecer
 * hasta tocar un mapeo mmap pegado tambien falla
 * devolviendo el break actual, incluida la pagina
 * de guarda que el Linux real exige entre el fin
 * de pagina del monton y el mapeo siguiente
 * (medido: crecer hasta el inicio del obstaculo o
 * hasta una pagina antes de el en direccion exacta
 * falla, y hasta el borde de pagina anterior si
 * vale). Como el monton y mmap comparten arena,
 * un mmap pegado al monton frena su crecimiento
 * hasta liberarlo, declarado: en el Linux real
 * mmap cae lejos del monton y aqui la asignacion
 * es first-fit. Las paginas del monton son
 * paginas de la arena: mincore cuenta su
 * residencia por toque, msync vale sobre ellas,
 * MADV_DONTNEED las vuelve a cero, mprotect les
 * cambia la proteccion sin perder el monton y
 * munmap puede abrir un hueco en el monton como
 * en Linux; encoger sobre el hueco y recrecer lo
 * vuelve a entregar en cero. Limites honestos
 * declarados: sin RLIMIT_DATA aplicado como freno
 * (la capacidad es la arena), sin monton por hilo
 * ni por proceso todavia porque la arena es una
 * sola como el mmap de M-555, con planificador no
 * hay arena y brk devuelve 0 declarado, la arena
 * sigue acotada tras la imagen y el runtime Go
 * todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor; sin
 * WiFi real todavia. Este programa, desde anillo
 * 3 y con la instruccion syscall real, verifica
 * todo eso y sale 122 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (478-486, la serie siguiente a la
 * de msync 468-477). */
static const char mensaje[] =
    "cargador: brk Linux monton verificado "
    "en anillo 3\n";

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

static long brk_(long addr)
{
    return linux_syscall6(12, addr, 0, 0, 0, 0, 0);
}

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

__attribute__((used)) long verificar(void)
{
    long inicio, p, i, suma;
    volatile unsigned char *b;

    /* Basico: el break nace alineado a pagina,
     * crecer acepta el byte exacto y las paginas
     * nuevas nacen en cero y escribibles. */
    inicio = brk_(0);
    if (inicio <= PAGINA || (inicio & (PAGINA - 1)) != 0)
        return 478; /* break inicial malo */
    if (brk_(inicio + 1) != inicio + 1 || brk_(0) != inicio + 1)
        return 478; /* crecer un byte malo */
    b = (volatile unsigned char *)inicio;
    b[0] = 0x5A;
    if (brk_(inicio + 8292) != inicio + 8292)
        return 478; /* crecer exacto malo */
    if (b[0] != 0x5A || b[PAGINA] != 0 || b[8291] != 0)
        return 478; /* pagina nueva no nacio en cero */
    for (i = 0; i < 8292; i++)
        b[i] = 0xAB;
    if (b[0] != 0xAB || b[4095] != 0xAB || b[8291] != 0xAB)
        return 478; /* monton no escribible entero */

    /* Encoger y recrecer: la cola de la pagina
     * parcial se conserva y las paginas enteras
     * liberadas vuelven en cero, como Linux. */
    if (brk_(inicio + 100) != inicio + 100 || b[99] != 0xAB)
        return 479; /* encoger exacto malo */
    if (brk_(inicio + 8292) != inicio + 8292)
        return 479; /* recrecer malo */
    if (b[100] != 0xAB || b[4000] != 0xAB)
        return 479; /* cola parcial no se conservo */
    if (b[5000] != 0 || b[8291] != 0)
        return 479; /* pagina liberada no volvio en cero */

    /* Invalidos: por debajo del inicio, direccion
     * chica, enorme o negativa no mueven nada y
     * devuelven el break actual, nunca un errno. */
    if (brk_(inicio - PAGINA) != inicio + 8292
        || brk_(1) != inicio + 8292
        || brk_(inicio + ENORME) != inicio + 8292
        || brk_(-PAGINA) != inicio + 8292
        || brk_(0) != inicio + 8292
        || brk_(inicio + 8292) != inicio + 8292)
        return 480; /* invalido movio el break */
    if (brk_(inicio) != inicio || brk_(inicio - 1) != inicio
        || brk_(0) != inicio)
        return 480; /* encoger al inicio malo */

    /* Obstaculo mmap: con el monton vacio, mmap
     * first-fit toma su primera pagina y crecer
     * falla devolviendo el break; al liberarla,
     * crecer vuelve a valer. Con el monton de 8
     * paginas y un mapeo pegado tras el, crecer
     * hasta el obstaculo o hasta su pagina de
     * guarda falla y hasta el borde anterior vale,
     * como el Linux real medido. */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p != inicio)
        return 481; /* mmap no tomo la pagina del monton */
    if (brk_(inicio + 1) != inicio || munmap_(p, PAGINA) != 0
        || brk_(inicio + 1) != inicio + 1
        || brk_(inicio) != inicio)
        return 481; /* obstaculo pegado no freno */
    if (brk_(inicio + 8 * PAGINA) != inicio + 8 * PAGINA)
        return 481; /* crecer 8 paginas malo */
    p = mmap_anon(PAGINA, PROT_READ | PROT_WRITE);
    if (p != inicio + 8 * PAGINA)
        return 481; /* obstaculo no quedo pegado */
    if (brk_(inicio) != inicio
        || brk_(p) != inicio
        || brk_(p - PAGINA + 1) != inicio
        || brk_(p - PAGINA) != p - PAGINA
        || brk_(inicio) != inicio
        || munmap_(p, PAGINA) != 0
        || brk_(p + PAGINA) != p + PAGINA
        || brk_(inicio) != inicio)
        return 481; /* guarda del obstaculo mala */

    /* El monton es arena: mincore cuenta residencia
     * por toque, msync vale, write lee del monton y
     * MADV_DONTNEED vuelve la pagina a cero y a no
     * residente sin desmapear el monton. */
    if (brk_(inicio + 2 * PAGINA) != inicio + 2 * PAGINA)
        return 482; /* crecer para interop malo */
    b = (volatile unsigned char *)inicio;
    b[0] = 'h';
    b[1] = 'o';
    b[2] = 'l';
    b[3] = 'a';
    b[4] = '\n';
    vec[0] = 0xAA;
    vec[1] = 0xAA;
    if (linux_syscall6(27, inicio, 2 * PAGINA, (long)vec,
                       0, 0, 0) != 0
        || vec[0] != 1 || vec[1] != 0)
        return 482; /* mincore del monton malo */
    if (linux_syscall6(26, inicio, 2 * PAGINA, 4, 0, 0, 0) != 0
        || linux_syscall6(1, 1, inicio, 5, 0, 0, 0) != 5)
        return 482; /* msync o write del monton malo */
    if (linux_syscall6(28, inicio, PAGINA, 4, 0, 0, 0) != 0)
        return 482; /* dontneed del monton malo */
    /* Residencia antes de releer: leerla la vuelve
     * residente otra vez, como en el Linux real. */
    vec[0] = 0xAA;
    if (linux_syscall6(27, inicio, PAGINA, (long)vec,
                       0, 0, 0) != 0
        || vec[0] != 0 || b[0] != 0)
        return 482; /* descartada del monton residente */
    if (brk_(inicio) != inicio)
        return 482; /* encoger tras interop malo */

    /* mprotect y munmap sobre el monton: cambiar la
     * proteccion no pierde el monton (crecer y
     * encoger siguen valiendo) y munmap abre un
     * hueco que encoger y recrecer entrega en cero,
     * como en Linux. */
    if (brk_(inicio + 4 * PAGINA) != inicio + 4 * PAGINA)
        return 483; /* crecer para mprotect malo */
    b = (volatile unsigned char *)inicio;
    for (i = 0; i < 4 * PAGINA; i++)
        b[i] = 0xCD;
    if (linux_syscall6(10, inicio, PAGINA, PROT_READ,
                       0, 0, 0) != 0
        || b[0] != 0xCD
        || brk_(inicio + 5 * PAGINA) != inicio + 5 * PAGINA
        || brk_(inicio + 4 * PAGINA) != inicio + 4 * PAGINA)
        return 483; /* mprotect perdio el monton */
    if (munmap_(inicio + 2 * PAGINA, PAGINA) != 0
        || brk_(inicio) != inicio
        || brk_(inicio + 4 * PAGINA) != inicio + 4 * PAGINA
        || b[0] != 0 || b[2 * PAGINA] != 0
        || b[4 * PAGINA - 1] != 0)
        return 483; /* hueco del monton malo */
    if (brk_(inicio) != inicio)
        return 483; /* encoger tras hueco malo */

    /* Patron de malloc: crecer 64 KiB, llenarlo,
     * verificar la suma, encoger a la mitad con la
     * primera mitad intacta y recrecer en cero. */
    if (brk_(inicio + 65536) != inicio + 65536)
        return 484; /* crecer 64 KiB malo */
    b = (volatile unsigned char *)inicio;
    for (i = 0; i < 65536; i++)
        b[i] = (unsigned char)(i * 31 + 7);
    suma = 0;
    for (i = 0; i < 65536; i++)
        suma += b[i];
    if (suma != 8355840L)
        return 484; /* contenido de 64 KiB malo */
    if (brk_(inicio + 32768) != inicio + 32768
        || b[0] != 7 || b[32767] != (unsigned char)(32767 * 31 + 7))
        return 484; /* encoger a la mitad malo */
    if (brk_(inicio) != inicio
        || brk_(inicio + 65536) != inicio + 65536
        || b[0] != 0 || b[32768] != 0 || b[65535] != 0)
        return 484; /* recrecer 64 KiB no dio ceros */
    if (brk_(inicio) != inicio)
        return 484; /* encoger final del patron malo */

    /* Capacidad declarada: pedir mas que la arena
     * entera no mueve el break y el estado final
     * vuelve al inicio, listo para el siguiente. */
    if (brk_(inicio + 64 * 1024 * 1024) != inicio
        || brk_(0) != inicio)
        return 485; /* capacidad de la arena mala */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 486; /* write final a stdout malo */

    return 122;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 486 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $486, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
