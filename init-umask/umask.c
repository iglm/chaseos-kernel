/* Mascara de creacion de archivos estilo Linux
 * (M-622): cuadragesima pieza de la capa minima
 * de llamadas Linux que el runtime Go espera,
 * tras nombre de maquina y dominio de M-616.
 * Es umask (95), por proceso. Semantica calcada
 * del Linux real medido con syscall cruda en
 * esta maquina: devuelve siempre la mascara
 * anterior y guarda la nueva recortada a los
 * bits de permisos 0777 (fijar 012345 deja
 * 0345, fijar -1 deja 0777, medido); el
 * argumento se trunca a 32 bits (2^32+027 vale
 * como 027, medido); nunca da error. Aqui todo
 * proceso nace con 022, el valor clasico de un
 * init, declarado: en Linux se hereda del
 * padre y todavia no hay fork que herede.
 * Limites honestos: la mascara se guarda y se
 * relee exacta por proceso, pero todavia no
 * recorta la creacion de archivos porque el
 * unico archivo regular es el memfd y no hay
 * namespace de archivos ni openat todavia; el
 * runtime Go todavia no corre encima porque le
 * falta clone/hilos de verdad y una arena
 * mayor; sin WiFi real todavia.
 * Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso,
 * restaura 022 y sale 130 por exit_group solo
 * si todo verifico, con un codigo de fallo
 * distinto por comprobacion (546-553, la serie
 * siguiente a la de nombre 538-545). */
static const char mensaje[] =
    "cargador: umask Linux verificado en anillo 3\n";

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

static long umask_llamada(long mascara)
{
    return linux_syscall6(95, mascara, 0, 0, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    /* Nace en 022: la primera llamada devuelve el
     * nacimiento y deja 077. */
    if (umask_llamada(0077) != 0022)
        return 546; /* nacimiento malo */
    if (umask_llamada(0) != 0077)
        return 547; /* no guardo 077 */
    /* Recorte a 0777: 012345 deja 0345. */
    if (umask_llamada(012345) != 0)
        return 548; /* anterior tras 0 malo */
    if (umask_llamada(0027) != 0345)
        return 549; /* recorte a 0777 malo */
    /* Truncado a 32 bits y -1 deja 0777. */
    if (umask_llamada((long)0x100000000L + 0055) != 0027)
        return 550; /* truncado 32 bits malo */
    if (umask_llamada(-1) != 0055)
        return 551; /* anterior tras truncado malo */
    /* Restaurar 022 y comprobar el 0777 de -1. */
    if (umask_llamada(0022) != 0777)
        return 552; /* -1 no dejo 0777 */
    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 553; /* write final a stdout malo */
    return 130;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 553 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $553, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
