/* getrusage y times estilo Linux (M-609): trigesima
 * quinta pieza de la capa minima de llamadas Linux
 * que el runtime Go espera, tras mremap de M-608.
 * Son getrusage (98) y times (100) sobre la
 * contabilidad de CPU por proceso que ya existia
 * (ticks APIC a 1000 Hz que interrumpieron anillo 3),
 * verificadas contra el Linux real medido con syscall
 * cruda: who se trunca a int de 32 bits (2^32 vale
 * como RUSAGE_SELF), validos RUSAGE_SELF (0),
 * RUSAGE_CHILDREN (-1) y RUSAGE_THREAD (1), otro who
 * -22 EINVAL mandando sobre el puntero (who invalido
 * con destino nulo da -22); destino nulo o fuera de
 * rango -14 EFAULT sin escribir, desalineado vale;
 * struct rusage x86-64 de 144 bytes con ru_utime y
 * ru_stime timeval y 14 long despues, utime monotono
 * al quemar CPU; times con destino nulo es valido y
 * devuelve el reloj, destino invalido -14, struct
 * tms de 32 bytes y retorno en ticks de 100 Hz desde
 * el arranque (CLK_TCK medido 100), coherente con
 * CLOCK_MONOTONIC del mismo origen.
 * Limites honestos: sin distincion usuario/sistema
 * todavia, todo el tiempo de anillo 3 va a utime con
 * resolucion de 1 ms y stime queda en 0 declarado;
 * sin hijos reales, CHILDREN y cutime/cstime en cero
 * como un proceso fresco de Linux; THREAD es la
 * misma cuenta que SELF con un hilo por proceso; los
 * 14 long restantes de rusage en cero declarado
 * porque no se miden todavia; el runtime Go todavia
 * no corre encima porque le falta clone/hilos de
 * verdad y una arena mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso y sale 125 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (505-513, la serie
 * siguiente a la de mremap 496-504). */
static const char mensaje[] =
    "cargador: getrusage/times Linux verificados en anillo 3\n";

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

static unsigned char bufer[512];

static long campo(long base, long desplazamiento)
{
    long valor = 0;
    int i;
    for (i = 7; i >= 0; i--)
        valor = (valor << 8) | bufer[base + desplazamiento + i];
    return valor;
}

static void centinela(long base, long cuenta)
{
    long i;
    for (i = 0; i < cuenta; i++)
        bufer[base + i] = 0xAA;
}

static int intacto(long base, long cuenta)
{
    long i;
    for (i = 0; i < cuenta; i++)
        if (bufer[base + i] != 0xAA)
            return 0;
    return 1;
}

static long getrusage_(long who, long destino)
{
    return linux_syscall6(98, who, destino, 0, 0, 0, 0);
}

static long times_(long destino)
{
    return linux_syscall6(100, destino, 0, 0, 0, 0, 0);
}

/* utime de SELF en milisegundos, o -1 si falla. */
static long utime_ms(void)
{
    if (getrusage_(0, (long)bufer) != 0)
        return -1;
    return campo(0, 0) * 1000 + campo(0, 8) / 1000;
}

__attribute__((used)) long verificar(void)
{
    long antes, despues, reloj1, reloj2, mono_sec, i;
    volatile long suma = 0;

    /* SELF basico: 144 bytes escritos, cola intacta,
     * stime y los 14 long en cero declarado, usec en
     * rango y multiplo de 1000 (resolucion 1 ms). */
    centinela(0, 256);
    if (getrusage_(0, (long)bufer) != 0
        || !intacto(144, 112)
        || campo(0, 0) < 0 || campo(0, 8) < 0
        || campo(0, 8) >= 1000000 || campo(0, 8) % 1000 != 0
        || campo(0, 16) != 0 || campo(0, 24) != 0)
        return 505; /* SELF basico malo */
    for (i = 32; i < 144; i += 8)
        if (campo(0, i) != 0)
            return 505; /* long no medido no cero */

    /* THREAD es la misma cuenta que SELF (un hilo) y
     * CHILDREN sale todo en cero sin hijos reales,
     * como un proceso fresco de Linux. */
    antes = utime_ms();
    centinela(256, 200);
    if (antes < 0 || getrusage_(1, (long)(bufer + 256)) != 0
        || campo(256, 0) * 1000 + campo(256, 8) / 1000 < antes
        || campo(256, 0) * 1000 + campo(256, 8) / 1000
               > antes + 1000
        || campo(256, 16) != 0 || campo(256, 24) != 0)
        return 506; /* THREAD malo */
    centinela(256, 200);
    if (getrusage_(-1, (long)(bufer + 256)) != 0
        || !intacto(256 + 144, 56))
        return 507; /* CHILDREN malo */
    for (i = 0; i < 144; i += 8)
        if (campo(256, i) != 0)
            return 507; /* CHILDREN no cero */

    /* Errores como Linux: who invalido -22 mandando
     * sobre el puntero y sin tocar centinela, destino
     * nulo o invalido -14, who truncado a 32 bits y
     * destino desalineado valido. */
    centinela(0, 256);
    if (getrusage_(2, (long)bufer) != -22
        || getrusage_(-2, (long)bufer) != -22
        || getrusage_(99, 0) != -22
        || !intacto(0, 256)
        || getrusage_(0, 0) != -14
        || getrusage_(0, 1) != -14
        || getrusage_(-1, 0) != -14
        || getrusage_(0x100000000L, (long)bufer) != 0
        || getrusage_(0, (long)(bufer + 1)) != 0)
        return 508; /* errores getrusage malos */

    /* Quemar CPU en anillo 3: utime avanza de verdad
     * y nunca retrocede. */
    antes = utime_ms();
    if (antes < 0)
        return 509; /* utime inicial malo */
    for (i = 0; i < 400000000L; i++) {
        suma += i;
        if ((i & 0x3FFFFFL) == 0 && utime_ms() >= antes + 20)
            break;
    }
    despues = utime_ms();
    if (despues < antes + 10)
        return 509; /* utime no avanzo quemando CPU */

    /* times: nulo valido devuelve el reloj sin
     * retroceder, estructura de 32 bytes con utime
     * coherente (ms/10 a 100 Hz), stime/cutime/cstime
     * en cero declarado e invalido -14. */
    reloj1 = times_(0);
    centinela(0, 128);
    reloj2 = times_((long)bufer);
    if (reloj1 <= 0 || reloj2 < reloj1
        || !intacto(32, 96)
        || campo(0, 0) < despues / 10 - 2
        || campo(0, 0) > despues / 10 + 100
        || campo(0, 8) != 0 || campo(0, 16) != 0
        || campo(0, 24) != 0
        || times_(1) != -14
        || times_((long)(bufer + 1)) < reloj2)
        return 510; /* times malo */

    /* Coherencia con CLOCK_MONOTONIC del mismo
     * origen: retorno/100 y segundos monotonicos
     * coinciden con holgura de 2 s. */
    centinela(0, 64);
    if (linux_syscall6(228, 1, (long)bufer, 0, 0, 0, 0) != 0)
        return 511; /* clock_gettime monotonico malo */
    mono_sec = campo(0, 0);
    reloj2 = times_(0);
    if (reloj2 / 100 < mono_sec - 2
        || reloj2 / 100 > mono_sec + 2)
        return 511; /* times y monotonico no coinciden */

    /* SELF sigue monotono tras todo lo anterior. */
    if (utime_ms() < despues)
        return 512; /* utime retrocedio */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 513; /* write final a stdout malo */

    return 125;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 513 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $513, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
