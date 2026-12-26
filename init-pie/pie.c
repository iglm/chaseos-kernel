/* Init reducido como PIE estatico (M-534): el mismo ensayo de
 * init-elf/init.c compilado con -static-pie, que produce un
 * ELF64 ET_DYN con PT_DYNAMIC y relocalizaciones
 * R_X86_64_RELATIVE para cada puntero absoluto guardado en
 * datos. El cargador del kernel valida el segmento dinamico
 * entero (sin DT_NEEDED ni DT_JMPREL: sin enlazado dinamico)
 * y aplica las relocalizaciones con la direccion real de
 * carga antes de fijar los permisos W^X.
 *
 * Verifica desde anillo 3, ademas de BSS en cero, .data,
 * version ABI, argumentos y RAM como el init ET_EXEC, que el
 * puntero a .rodata y el puntero a funcion guardados en datos
 * quedaron relocalizados: se comparan contra la direccion que
 * da el direccionamiento con rip, asi que sin relocalizar
 * valdrian su vaddr del archivo y la comparacion fallaria.
 * Sale 86 si todo verifica; 90..97 segun el fallo. */
static const char mensaje[] =
    "cargador: init ELF PIE relocalizado en anillo 3\n";
static const char *volatile puntero_mensaje = mensaje;
static long codigo_salida(void)
{
    return 86;
}
static long (*volatile puntero_funcion)(void) = codigo_salida;
static volatile long dato = 86;
static volatile long bss;
static char argumentos[128];

static inline long llamada(long numero, long a, long b)
{
    long r;
    __asm__ volatile("int $0x80"
                     : "=a"(r)
                     : "a"(numero), "D"(a), "S"(b)
                     : "rcx", "r11", "memory");
    return r;
}

static void salir(long codigo)
{
    llamada(4, codigo, 0);
    for (;;) {
    }
}

void _start(void)
{
    if (bss != 0)
        salir(90);
    if (dato != 86)
        salir(91);
    if (puntero_mensaje != mensaje)
        salir(96);
    if (puntero_funcion != codigo_salida)
        salir(97);
    bss = puntero_funcion();
    if (llamada(1, (long)puntero_mensaje,
                (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        salir(92);
    if (llamada(3, 0, 0) != 0x000C004D)
        salir(93);
    if (llamada(13, (long)argumentos, (long)sizeof(argumentos)) != 10)
        salir(94);
    const char esperado[] = "chase-init";
    for (int i = 0; i < 10; i++) {
        if (argumentos[i] != esperado[i])
            salir(94);
    }
    if (llamada(14, 0, 0) <= 0)
        salir(95);
    salir(bss);
}
