/* Nombre de maquina y dominio estilo Linux
 * (M-616): trigesima novena pieza de la capa
 * minima de llamadas Linux que el runtime Go
 * espera, tras politica de planificacion de
 * M-614. Son sethostname (170) y setdomainname
 * (171), reflejadas en los campos nodename y
 * domainname de uname (63). Semantica calcada
 * del Linux real medido con syscall cruda en un
 * espacio de nombres UTS aislado (y restaurando
 * el nombre medido fuera de el): nace nodename
 * chaseos y domainname (none); longitud 0..64
 * vale (64 exactos valen), mas de 64 o negativa
 * da -22 EINVAL mandando sobre el puntero (con
 * direccion mala y longitud 65 da -22, medido);
 * la longitud se trunca a int de 32 bits
 * (2^32+2 vale como 2 y 2^31 como negativo,
 * medido); puntero nulo o malo con longitud
 * positiva da -14 EFAULT sin cambiar el nombre,
 * y puntero nulo con longitud 0 vale y deja el
 * campo vacio (medido); un NUL incrustado se
 * guarda tal cual y uname devuelve los bytes
 * tras el NUL en el campo crudo de 65 bytes
 * (medido a\0b); tras cada fijada el resto del
 * campo queda en cero. Limites honestos: un
 * solo espacio UTS global de la maquina, sin
 * namespaces por proceso todavia; uid 0 fijo
 * sin modelo de CAP_SYS_ADMIN, asi que el
 * proceso corriente puede cambiar el nombre
 * como el dueno unico declarado; el nombre no
 * persiste entre arranques todavia ni se anuncia
 * por red; el runtime Go todavia no corre encima
 * porque le falta clone/hilos de verdad y una
 * arena mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso,
 * restaura chaseos/(none) y sale 129 por
 * exit_group solo si todo verifico, con un
 * codigo de fallo distinto por comprobacion
 * (538-545, la serie siguiente a la de
 * planificacion 530-537). */
static const char mensaje[] =
    "cargador: nombre maquina Linux verificado en anillo 3\n";
static const char equis64[] =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
static const char zeta64[] =
    "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"
    "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";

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

static long llamada(long numero, long a, long b)
{
    return linux_syscall6(numero, a, b, 0, 0, 0, 0);
}

/* uname en un bufer de 6 campos de 65 bytes. */
static char uts[390];

static int campo_igual(int campo, const char *texto, int len)
{
    int i;
    for (i = 0; i < len; i++)
        if (uts[campo * 65 + i] != texto[i])
            return 0;
    for (i = len; i < 65; i++)
        if (uts[campo * 65 + i] != 0)
            return 0;
    return 1;
}

static int releer(void)
{
    return llamada(63, (long)uts, 0) == 0;
}

__attribute__((used)) long verificar(void)
{
    /* Nacimiento declarado chaseos/(none). */
    if (!releer()
        || !campo_igual(0, "ChaseOS", 7)
        || !campo_igual(1, "chaseos", 7)
        || !campo_igual(5, "(none)", 6))
        return 538; /* nacimiento malo */

    /* Fijar nombre y dominio se refleja en uname. */
    if (llamada(170, (long)"finca-1", 7) != 0
        || llamada(171, (long)"casa.local", 10) != 0
        || !releer()
        || !campo_igual(1, "finca-1", 7)
        || !campo_igual(5, "casa.local", 10))
        return 539; /* fijar malo */

    /* 64 exactos valen en los dos campos. */
    if (llamada(170, (long)equis64, 64) != 0
        || llamada(171, (long)zeta64, 64) != 0
        || !releer()
        || !campo_igual(1, equis64, 64)
        || !campo_igual(5, zeta64, 64))
        return 540; /* 64 malo */

    /* Longitud invalida manda sobre el puntero y
     * no cambia nada; truncamiento a int32. */
    if (llamada(170, (long)equis64, 65) != -22
        || llamada(171, (long)zeta64, 65) != -22
        || llamada(170, 1, 65) != -22
        || llamada(170, (long)"a", -1) != -22
        || llamada(171, (long)"a", -1) != -22
        || llamada(170, (long)"a", 0x80000000L) != -22
        || !releer()
        || !campo_igual(1, equis64, 64)
        || !campo_igual(5, zeta64, 64)
        || llamada(170, (long)"xyzz", 0x100000002L) != 0
        || !releer()
        || !campo_igual(1, "xy", 2))
        return 541; /* longitud mala */

    /* Puntero nulo o malo con longitud positiva
     * da -14 sin cambio en los dos campos. */
    if (llamada(170, 0, 1) != -14
        || llamada(170, 1, 1) != -14
        || llamada(171, 0, 1) != -14
        || llamada(171, 1, 1) != -14
        || !releer()
        || !campo_igual(1, "xy", 2)
        || !campo_igual(5, zeta64, 64))
        return 542; /* puntero malo */

    /* NUL incrustado guardado tal cual en el
     * campo crudo, con el resto en cero. */
    if (llamada(170, (long)"a\0b", 3) != 0
        || llamada(171, (long)"d\0e", 3) != 0
        || !releer()
        || !campo_igual(1, "a\0b", 3)
        || !campo_igual(5, "d\0e", 3))
        return 543; /* nul incrustado malo */

    /* Longitud 0 con puntero nulo vale y vacia. */
    if (llamada(170, 0, 0) != 0
        || llamada(171, 0, 0) != 0
        || !releer()
        || !campo_igual(1, "", 0)
        || !campo_igual(5, "", 0))
        return 544; /* vacio malo */

    /* Restaurar el nacimiento declarado. */
    if (llamada(170, (long)"chaseos", 7) != 0
        || llamada(171, (long)"(none)", 6) != 0
        || !releer()
        || !campo_igual(1, "chaseos", 7)
        || !campo_igual(5, "(none)", 6))
        return 544; /* restaurar malo */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 545; /* write final a stdout malo */

    return 129;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 545 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $545, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
