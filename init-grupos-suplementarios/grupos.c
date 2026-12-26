/* Grupos suplementarios estilo Linux (M-633):
 * cuadragesima quinta pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras hora de pared de M-632. Son getgroups
 * (115) y setgroups (116): la lista de grupos
 * suplementarios del proceso, que completa la
 * identidad uid/gid 0 de M-570. Todo proceso
 * nace sin grupos suplementarios, declarado:
 * en Linux se heredan del padre y todavia no
 * hay fork que herede. Capacidad de la casa:
 * 32 grupos por proceso; pedir mas da -22
 * EINVAL declarado (el Linux medido acepta
 * hasta 65536). Semantica medida con syscall
 * cruda en el Linux real de desarrollo, donde
 * el proceso nacio con 0 grupos: getgroups
 * con tamano 0 devuelve la cuenta sin tocar
 * el puntero, ni nulo ni malo; tamano menor
 * que la cuenta da -22 sin tocar el destino;
 * tamano negativo da -22; puntero malo con
 * sitio de sobra da -14; el tamano se trunca
 * a int de 32 bits. setgroups guarda la lista
 * tal cual, duplicados y orden incluidos;
 * tamano 0 limpia sin mirar el puntero, ni
 * malo; tamano negativo o mayor que 65536 da
 * -22; puntero malo da -14; un gid -1 en la
 * lista da -22 y no cambia nada. Limites
 * honestos: sin sistema de usuarios todavia,
 * los grupos se guardan y se leen pero ningun
 * permiso los consulta todavia; el runtime
 * Go todavia no corre encima porque le falta
 * clone/hilos de verdad y una arena mayor;
 * sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso
 * y sale 135 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto
 * por comprobacion (585-592, la serie
 * siguiente a la de hora 578-584). */
static const char mensaje[] =
    "cargador: grupos suplementarios Linux verificados en anillo 3\n";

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

static unsigned int lista[40];
static unsigned int leidos[40];

static long obtener(long tamano, long donde)
{
    return linux_syscall6(115, tamano, donde, 0, 0, 0, 0);
}

static long fijar(long tamano, long donde)
{
    return linux_syscall6(116, tamano, donde, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    int i;
    /* Nace sin grupos: cuenta 0 sin tocar
     * puntero, ni nulo ni malo. */
    if (obtener(0, 0) != 0)
        return 585; /* no nacio sin grupos */
    if (obtener(0, 0x10) != 0)
        return 585; /* tamano 0 miro el puntero */
    leidos[0] = 0xdead0000u;
    if (obtener(8, (long)leidos) != 0)
        return 585; /* getgroups vacio no dio 0 */
    if (leidos[0] != 0xdead0000u)
        return 585; /* escribio sin grupos */
    /* Fijar tres con duplicado y leerlos tal
     * cual, orden y duplicado incluidos. */
    lista[0] = 7; lista[1] = 7; lista[2] = 9;
    if (fijar(3, (long)lista) != 0)
        return 586; /* setgroups de tres fallo */
    if (obtener(0, 0) != 3)
        return 586; /* la cuenta no es 3 */
    leidos[0] = leidos[1] = leidos[2] = 0xdead0000u;
    if (obtener(8, (long)leidos) != 3)
        return 586; /* getgroups no dio 3 */
    if (leidos[0] != 7 || leidos[1] != 7 || leidos[2] != 9)
        return 586; /* no volvio la lista tal cual */
    /* Sitio corto o negativo: -22 sin tocar el
     * destino; puntero malo con sitio: -14. */
    leidos[0] = 0xdead0000u; leidos[1] = 0xdead0001u;
    if (obtener(2, (long)leidos) != -22)
        return 587; /* sitio corto no dio -EINVAL */
    if (leidos[0] != 0xdead0000u || leidos[1] != 0xdead0001u)
        return 587; /* sitio corto toco el destino */
    if (obtener(-1, (long)leidos) != -22)
        return 587; /* tamano negativo no dio -EINVAL */
    if (obtener(3, 0x10) != -14)
        return 587; /* puntero malo no dio -EFAULT */
    /* Tamano truncado a int de 32 bits como el
     * Linux medido: 2^32+3 vale como 3. */
    if (obtener(4294967299L, (long)leidos) != 3)
        return 588; /* tamano no se trunco a 32 bits */
    if (obtener(4294967295L, (long)leidos) != -22)
        return 588; /* 2^32-1 no valio como -1 */
    /* Gid -1 en la lista: -22 y nada cambia. */
    lista[0] = 5; lista[1] = 0xffffffffu;
    if (fijar(2, (long)lista) != -22)
        return 589; /* gid -1 no dio -EINVAL */
    if (obtener(0, 0) != 3)
        return 589; /* el fallo cambio la lista */
    /* Tamanos malos y puntero malo al fijar. */
    if (fijar(-1, (long)lista) != -22)
        return 590; /* fijar negativo no dio -EINVAL */
    if (fijar(65537, (long)lista) != -22)
        return 590; /* fijar 65537 no dio -EINVAL */
    if (fijar(1, 0x10) != -14)
        return 590; /* fijar puntero malo no dio -EFAULT */
    /* Capacidad de la casa: 32 caben, 33 da
     * -22 declarado y nada cambia. */
    for (i = 0; i < 33; i++)
        lista[i] = (unsigned int)(100 + i);
    if (fijar(33, (long)lista) != -22)
        return 591; /* 33 grupos no dieron -EINVAL de la casa */
    if (obtener(0, 0) != 3)
        return 591; /* el exceso cambio la lista */
    if (fijar(32, (long)lista) != 0)
        return 591; /* 32 grupos no cupieron */
    if (obtener(32, (long)leidos) != 32)
        return 591; /* no se leyeron los 32 */
    if (leidos[0] != 100 || leidos[31] != 131)
        return 591; /* los 32 no volvieron tal cual */
    /* Limpiar con tamano 0 sin mirar el
     * puntero, ni malo, como el Linux medido. */
    if (fijar(0, 0x10) != 0)
        return 592; /* limpiar miro el puntero */
    if (obtener(0, 0) != 0)
        return 592; /* no quedo limpio */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 592; /* write final a stdout malo */
    return 135;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 592 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $592, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
