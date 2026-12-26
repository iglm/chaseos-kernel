/* Init reducido compilado de verdad (M-533): el ensayo del init
 * de Chase antes de que el binario Go quepa en los techos del
 * cargador. Se compila con la cadena real (gcc -nostdlib
 * -static -fpie -no-pie -Wl,-z,separate-code) y produce un
 * ELF64 ET_EXEC con varios PT_LOAD (R de cabeceras, RX de
 * codigo, R de rodata y RW con BSS) mas PT_NOTE,
 * PT_GNU_PROPERTY y PT_GNU_STACK, como cualquier binario de
 * herramienta real. El cargador del kernel conserva la
 * distribucion relativa de los segmentos, asi que el codigo
 * debe direccionarse con rip (-fpie): sin relocalizaciones ni
 * enlazado dinamico todavia, limite declarado.
 *
 * Verifica desde anillo 3: BSS en cero al nacer, dato .data
 * intacto, mensaje en .rodata escrito por la llamada 1,
 * version ABI 0x000C0075 por la llamada 3, argumentos
 * "chase-init" por la llamada 13 y RAM usable mayor que cero
 * por la llamada 14. Sale 85 si todo verifica; 90..95 segun
 * el fallo, nunca un OK fingido. */
static const char mensaje[] =
    "cargador: init ELF compilado en anillo 3\n";
static volatile long dato = 85;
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
    if (dato != 85)
        salir(91);
    bss = dato;
    if (llamada(1, (long)mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        salir(92);
    if (llamada(3, 0, 0) != 0x000C0075)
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
