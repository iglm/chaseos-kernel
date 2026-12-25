/* Afinidad de CPU estilo Linux (M-571): decima pieza de
 * la capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de M-568
 * y la identidad del sistema de M-570. Es la consulta
 * que el runtime Go hace al arrancar para saber cuantas
 * CPU puede usar: sched_getaffinity (204),
 * sched_setaffinity (203) y getcpu (309).
 * Honestidad declarada: hay una sola CPU de usuario, la
 * CPU 0; los AP existen y arrancan, pero todavia no
 * ejecutan programas de usuario, asi que la mascara
 * inicial es solo el bit 0 y no se finge SMP de usuario.
 * El tamano de mascara del kernel es 8 bytes (un u64,
 * 64 CPU posibles en la mascara); getaffinity devuelve
 * ese tamano escrito como Linux, acepta longitudes
 * mayores escribiendo solo esos 8 bytes y rechaza
 * longitudes menores con -22 EINVAL. La mascara se
 * guarda por proceso: setaffinity acepta solo mascaras
 * que incluyan la CPU 0 y guarda tambien los bits extra
 * pedidos, que getaffinity relee exactos; esos bits
 * extra son la preferencia registrada del proceso y no
 * significan que ningun AP ejecute todavia programas de
 * usuario, declarado sin fingir. Mascara vacia o sin
 * CPU 0 da -22 EINVAL sin cambiar nada, pid ajeno da
 * -3 ESRCH y puntero fuera del rango propio da -14
 * EFAULT sin efectos. getcpu escribe cpu 0 (la unica de
 * usuario) y nodo 0 (sin NUMA, declarado), valida cada
 * puntero entero antes de escribir ninguno, tolera
 * punteros nulos como Linux e ignora el tercer
 * argumento tcache como Linux moderno.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: mascara inicial de una sola
 * CPU con pid 0 y con el pid propio, longitud mayor sin
 * tocar el resto del bufer, pid ajeno -3, longitud
 * corta -22 y puntero malo -14 con centinela intacto;
 * fijar mascaras con bits extra y releerlas exactas;
 * mascara vacia, sin CPU 0, pid ajeno, longitud corta y
 * puntero malo rechazados sin cambiar la guardada;
 * volver a la mascara honesta de una CPU; getcpu en
 * ambos punteros, con nulos, con uno solo, con puntero
 * malo en cada sentido sin tocar el bueno y con tcache
 * ignorado; write(1) sigue vivo y sale 100 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (242-261).
 * Limite honesto: una sola CPU de usuario, los AP sin
 * programas de usuario, sin NUMA; el runtime Go todavia
 * no corre: le falta clone/hilos de verdad y una arena
 * mayor. */
static const char mensaje[] =
    "cargador: afinidad Linux sched_getaffinity/"
    "sched_setaffinity/getcpu verificado en anillo 3\n";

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

static unsigned long mascara[2];
static unsigned int cpu_vista;
static unsigned int nodo_visto;

__attribute__((used)) long verificar(void)
{
    long pid = linux_syscall6(39, 0, 0, 0, 0, 0, 0);
    if (pid <= 0)
        return 242; /* getpid no dio un pid propio */

    /* Mascara inicial honesta: solo la CPU 0. */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    mascara[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8)
        return 243; /* getaffinity pid 0 no devolvio 8 */
    if (mascara[0] != 1UL)
        return 243; /* mascara inicial no es solo CPU 0 */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    mascara[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, pid, 16, (long)&mascara[0],
                       0, 0, 0) != 8)
        return 244; /* getaffinity propio len 16 no dio 8 */
    if (mascara[0] != 1UL
        || mascara[1] != 0xAAAAAAAAAAAAAAAAUL)
        return 244; /* len mayor toco mas de 8 bytes */

    /* Errores de getaffinity con centinela intacto. */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, pid + 1000, 8, (long)&mascara[0],
                       0, 0, 0) != -3)
        return 245; /* pid ajeno no dio -ESRCH */
    if (mascara[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 245; /* pid ajeno toco la mascara */
    if (linux_syscall6(204, 0, 7, (long)&mascara[0],
                       0, 0, 0) != -22)
        return 246; /* len 7 no dio -EINVAL */
    if (linux_syscall6(204, 0, 0, (long)&mascara[0],
                       0, 0, 0) != -22)
        return 246; /* len 0 no dio -EINVAL */
    if (mascara[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 246; /* len corta toco la mascara */
    if (linux_syscall6(204, 0, 8, 0x10, 0, 0, 0) != -14)
        return 247; /* puntero malo no dio -EFAULT */
    if (mascara[0] != 0xAAAAAAAAAAAAAAAAUL)
        return 247; /* puntero malo toco el bufer bueno */

    /* Fijar bits extra declarados y releer exacto. */
    mascara[0] = 0x5UL; /* CPU 0 y CPU 2 pedidas */
    if (linux_syscall6(203, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 0)
        return 248; /* setaffinity 0b101 no dio 0 */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8 || mascara[0] != 0x5UL)
        return 248; /* mascara 0b101 no se releyo exacta */
    mascara[0] = (1UL << 63) | 1UL;
    mascara[1] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(203, pid, 16, (long)&mascara[0],
                       0, 0, 0) != 0)
        return 249; /* setaffinity propio len 16 no dio 0 */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, pid, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 249; /* bit 63 extra no se releyo exacto */

    /* Rechazos de setaffinity sin cambiar la guardada. */
    mascara[0] = 0;
    if (linux_syscall6(203, 0, 8, (long)&mascara[0],
                       0, 0, 0) != -22)
        return 250; /* mascara vacia no dio -EINVAL */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 250; /* mascara vacia cambio la guardada */
    mascara[0] = 0x2UL; /* solo CPU 1: sin la de usuario */
    if (linux_syscall6(203, 0, 8, (long)&mascara[0],
                       0, 0, 0) != -22)
        return 251; /* sin CPU 0 no dio -EINVAL */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 251; /* sin CPU 0 cambio la guardada */
    mascara[0] = 1UL;
    if (linux_syscall6(203, pid + 1000, 8, (long)&mascara[0],
                       0, 0, 0) != -3)
        return 252; /* set pid ajeno no dio -ESRCH */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 252; /* set pid ajeno cambio la guardada */
    mascara[0] = 1UL;
    if (linux_syscall6(203, 0, 7, (long)&mascara[0],
                       0, 0, 0) != -22)
        return 253; /* set len 7 no dio -EINVAL */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 253; /* set len corta cambio la guardada */
    if (linux_syscall6(203, 0, 8, 0x10, 0, 0, 0) != -14)
        return 254; /* set puntero malo no dio -EFAULT */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8
        || mascara[0] != ((1UL << 63) | 1UL))
        return 254; /* set puntero malo cambio guardada */

    /* Volver a la mascara honesta de una sola CPU. */
    mascara[0] = 1UL;
    if (linux_syscall6(203, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 0)
        return 255; /* setaffinity de vuelta no dio 0 */
    mascara[0] = 0xAAAAAAAAAAAAAAAAUL;
    if (linux_syscall6(204, 0, 8, (long)&mascara[0],
                       0, 0, 0) != 8 || mascara[0] != 1UL)
        return 255; /* mascara de vuelta no es solo CPU 0 */

    /* getcpu: CPU 0 y nodo 0, nulos tolerados. */
    cpu_vista = 0xFFFFFFFFU;
    nodo_visto = 0xFFFFFFFFU;
    if (linux_syscall6(309, (long)&cpu_vista,
                       (long)&nodo_visto, 0, 0, 0, 0) != 0)
        return 256; /* getcpu no dio 0 */
    if (cpu_vista != 0 || nodo_visto != 0)
        return 256; /* getcpu no dio cpu 0 y nodo 0 */
    if (linux_syscall6(309, 0, 0, 0, 0, 0, 0) != 0)
        return 257; /* getcpu nulo/nulo no dio 0 */
    cpu_vista = 0xFFFFFFFFU;
    if (linux_syscall6(309, (long)&cpu_vista, 0,
                       0, 0, 0, 0) != 0 || cpu_vista != 0)
        return 257; /* getcpu solo cpu no dio 0/0 */
    nodo_visto = 0xFFFFFFFFU;
    if (linux_syscall6(309, 0, (long)&nodo_visto,
                       0, 0, 0, 0) != 0 || nodo_visto != 0)
        return 257; /* getcpu solo nodo no dio 0/0 */

    /* getcpu malo en cada sentido sin tocar el bueno. */
    nodo_visto = 0xFFFFFFFFU;
    if (linux_syscall6(309, 0x10, (long)&nodo_visto,
                       0, 0, 0, 0) != -14)
        return 258; /* getcpu cpu mala no dio -EFAULT */
    if (nodo_visto != 0xFFFFFFFFU)
        return 258; /* getcpu cpu mala toco el nodo */
    cpu_vista = 0xFFFFFFFFU;
    if (linux_syscall6(309, (long)&cpu_vista, 0x10,
                       0, 0, 0, 0) != -14)
        return 259; /* getcpu nodo malo no dio -EFAULT */
    if (cpu_vista != 0xFFFFFFFFU)
        return 259; /* getcpu nodo malo toco la cpu */

    /* tcache ignorado como en Linux moderno. */
    cpu_vista = 0xFFFFFFFFU;
    nodo_visto = 0xFFFFFFFFU;
    if (linux_syscall6(309, (long)&cpu_vista,
                       (long)&nodo_visto, 0x10, 0, 0, 0) != 0)
        return 260; /* getcpu con tcache no dio 0 */
    if (cpu_vista != 0 || nodo_visto != 0)
        return 260; /* getcpu con tcache no dio 0/0 */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 261; /* write(1) tras afinidad */

    return 100;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 263 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $263, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
