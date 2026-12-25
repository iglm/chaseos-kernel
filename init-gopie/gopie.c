/* Ensayo con la forma del binario Go PIE (M-547): compilado
 * con -pie (no -static-pie) y --hash-style=sysv, emite
 * PT_INTERP y DT_HASH como el init Go compilado con
 * -buildmode=pie (medido: INTERP, DT_HASH, sin DT_NEEDED y
 * 5140 relocalizaciones R_X86_64_RELATIVE), y guarda 6000
 * punteros absolutos en datos para pasar de largo el tope
 * viejo de 64 relocalizaciones del cargador. Sin DT_NEEDED
 * no hay enlazado dinamico que hacer: el kernel aplica el
 * mismo las RELATIVE con la direccion real de carga e ignora
 * el interprete declarado, que no existe en ChaseOS.
 *
 * Verifica desde anillo 3 que los 6000 punteros quedaron
 * relocalizados (comparados contra la direccion rip del
 * mensaje), la version ABI nueva y la RAM por la llamada
 * 14; sale 90 si todo verifica. Limite honesto: esto prueba
 * la forma ELF del binario Go, no el runtime Go, que aun
 * pide llamadas Linux (syscall, mmap, futex, TLS) que este
 * kernel todavia no ofrece. */
static const char mensaje[] =
    "cargador: ELF forma Go PIE relocalizado en anillo 3\n";
#define P1 mensaje,
#define P10 P1 P1 P1 P1 P1 P1 P1 P1 P1 P1
#define P100 P10 P10 P10 P10 P10 P10 P10 P10 P10 P10
#define P1000 P100 P100 P100 P100 P100 P100 P100 P100 P100 P100
static const char *volatile punteros[6000] = {
    P1000 P1000 P1000 P1000 P1000 P1000
};
static volatile long bss;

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
        salir(91);
    for (int i = 0; i < 6000; i++) {
        if (punteros[i] != mensaje)
            salir(92);
    }
    if (llamada(1, (long)punteros[5999],
                (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        salir(93);
    if (llamada(3, 0, 0) != 0x000C003E)
        salir(94);
    if (llamada(14, 0, 0) <= 0)
        salir(95);
    salir(90);
}
