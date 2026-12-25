/* getrandom estilo Linux (M-567): septima pieza de la capa
 * minima de llamadas Linux que el runtime Go espera, tras la
 * pila de M-548, la entrada syscall de M-549, el TLS de
 * M-552, el mmap anonimo de M-555, el futex de M-557 y las
 * llamadas chicas de arranque de M-562. El runtime Go pide
 * getrandom (318) al arrancar para sembrar su generador y
 * sus mapas; aqui se atiende con el servicio de entropia
 * que el kernel ya tenia (el mismo de la llamada 12 de
 * int 0x80): cada entrega re-siembra mezclando virtio-rng
 * si el dispositivo responde, RDSEED y RDRAND si la CPU los
 * ofrece, y siempre la mezcla debil declarada de ticks APIC,
 * TSC y RTC crudo. Sin inventar criptografia: la calidad es
 * la de esas fuentes reales y en QEMU puede quedar solo la
 * mezcla debil si no hay virtio-rng ni instrucciones de CPU.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: getrandom de 32 bytes devuelve 32
 * y no todo ceros; una segunda lectura de 32 difiere de la
 * primera; las banderas GRND_NONBLOCK/GRND_RANDOM y
 * GRND_INSECURE se toleran declaradas (el servicio no
 * distingue pozos ni bloquea: re-siembra en cada entrega);
 * pedir 512 devuelve 256, el tope por llamada heredado del
 * servicio (lectura parcial legal estilo Linux, declarada),
 * sin tocar el byte 256 en adelante; longitud 0 devuelve 0;
 * un puntero fuera del rango devuelve -14 EFAULT y una
 * bandera desconocida -22 EINVAL; tras todo write(1) sigue
 * vivo y sale 97 por exit_group solo si todo verifico, con
 * un codigo de fallo distinto por comprobacion (195-203).
 * Limite honesto: tope de 256 bytes por llamada, sin pozos
 * separados ni bloqueo por entropia insuficiente, y la
 * calidad real depende de las fuentes presentes; el runtime
 * Go todavia no corre: le falta clone/hilos de verdad y una
 * arena mayor. */
static const char mensaje[] =
    "cargador: getrandom Linux verificado en anillo 3\n";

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

#define GRND_NONBLOCK 1L
#define GRND_RANDOM 2L
#define GRND_INSECURE 4L

static unsigned char bufer_a[32];
static unsigned char bufer_b[32];
static unsigned char bufer_grande[512];

static long aleatorio(long donde, long cuantos, long banderas)
{
    return linux_syscall6(318, donde, cuantos, banderas, 0, 0, 0);
}

void _start(void);

__attribute__((used)) long verificar(void)
{
    long i;
    long todos_cero;
    long iguales;

    /* Primera lectura: 32 bytes pedidos, 32 devueltos y no
     * todo ceros (el bufer nace en cero en BSS). */
    if (aleatorio((long)bufer_a, 32, 0) != 32)
        return 195; /* getrandom 32 no devolvio 32 */
    todos_cero = 1;
    for (i = 0; i < 32; i++)
        if (bufer_a[i] != 0)
            todos_cero = 0;
    if (todos_cero)
        return 196; /* getrandom dejo el bufer en ceros */

    /* Segunda lectura: difiere de la primera; el servicio
     * re-siembra en cada entrega, no repite la foto. */
    if (aleatorio((long)bufer_b, 32, 0) != 32)
        return 195; /* segunda lectura no devolvio 32 */
    iguales = 1;
    for (i = 0; i < 32; i++)
        if (bufer_a[i] != bufer_b[i])
            iguales = 0;
    if (iguales)
        return 197; /* dos lecturas de 32 salieron iguales */

    /* Banderas conocidas toleradas y declaradas: el servicio
     * no distingue pozos ni bloquea, re-siembra siempre. */
    if (aleatorio((long)bufer_b, 32, GRND_NONBLOCK | GRND_RANDOM)
        != 32)
        return 198; /* GRND_NONBLOCK|GRND_RANDOM no toleradas */
    if (aleatorio((long)bufer_b, 32, GRND_INSECURE) != 32)
        return 198; /* GRND_INSECURE no tolerada */

    /* Lectura parcial declarada: pedir 512 devuelve el tope
     * de 256 por llamada heredado del servicio, escribe de
     * verdad esos 256 y no toca del 256 en adelante. */
    for (i = 0; i < 512; i++)
        bufer_grande[i] = 0xA5;
    if (aleatorio((long)bufer_grande, 512, 0) != 256)
        return 199; /* pedir 512 no devolvio el tope 256 */
    todos_cero = 1;
    for (i = 0; i < 256; i++)
        if (bufer_grande[i] != 0)
            todos_cero = 0;
    if (todos_cero)
        return 199; /* los 256 parciales quedaron en ceros */
    for (i = 256; i < 512; i++)
        if (bufer_grande[i] != 0xA5)
            return 200; /* escribio mas alla de lo devuelto */

    /* Longitud cero: devuelve 0, como Linux, sin escribir. */
    if (aleatorio((long)bufer_a, 0, 0) != 0)
        return 201; /* longitud 0 no devolvio 0 */

    /* Casos malos con -errno exacto y sin escribir nada. */
    if (aleatorio(0x10, 32, 0) != -14)
        return 202; /* puntero fuera de rango no dio -EFAULT */
    if (aleatorio((long)bufer_a, 32, 8) != -22)
        return 203; /* bandera desconocida no dio -EINVAL */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 203; /* write(1) tras getrandom */

    return 97;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 204 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $204, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
