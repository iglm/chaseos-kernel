/* Senales estilo Linux (M-573): duodecima pieza de la
 * capa minima de llamadas Linux que el runtime Go
 * espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567, la preparacion de hilos de
 * M-568, la identidad del sistema de M-570, la
 * afinidad de CPU de M-571 y los limites de recursos
 * de M-572. Es el registro con el que el runtime Go
 * instala sus manejadores al arrancar:
 * rt_sigaction (13), rt_sigprocmask (14) y
 * sigaltstack (131). struct sigaction del nucleo
 * x86-64: handler, flags, restorer y mascara, cuatro
 * u64 (32 bytes), con sigsetsize 8 exacto como Linux.
 * Honestidad declarada: las disposiciones, la mascara
 * de bloqueo y la pila alternativa se guardan por
 * proceso y se releen exactas, pero todavia NO hay
 * entrega de senales: nadie envia SIGSEGV/SIGURG ni se
 * invoca el handler guardado, declarado, sin fingir.
 * Reglas como Linux: senal fuera de 1..64 da -22
 * EINVAL; SIGKILL (9) y SIGSTOP (19) no se pueden
 * atrapar ni ignorar (-22 al fijarlas, consultar si);
 * handler distinto de SIG_DFL (0) y SIG_IGN (1) exige
 * SA_RESTORER (0x04000000) y restorer no nulo en
 * x86-64 o -22; sigsetsize distinto de 8 da -22;
 * puntero fuera del rango propio da -14 EFAULT
 * validando los 32 bytes enteros sin parciales y el
 * viejo entregado es el de antes del cambio.
 * rt_sigprocmask: how 0 bloquea, 1 desbloquea y 2
 * fija; otro how con set no nulo da -22, set nulo solo
 * consulta y el how se ignora como Linux; los bits de
 * SIGKILL y SIGSTOP se quitan en silencio de la
 * mascara guardada, como Linux. sigaltstack: struct
 * stack_t de 24 bytes (ss_sp, ss_flags, ss_size);
 * nace deshabilitada (SS_DISABLE 2, sp 0, size 0);
 * fijar exige size >= 2048 (MINSIGSTKSZ) o -12
 * ENOMEM, pila entera dentro del rango propio o -14
 * declarado, banderas desconocidas -22 y SS_DISABLE
 * deshabilita; el viejo entregado es el de antes.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica todo eso con centinelas,
 * rechazos sin cambiar lo guardado, vuelta a
 * SIG_DFL/mascara vacia/pila deshabilitada, write(1)
 * vivo y sale 102 por exit_group solo si todo
 * verifico, con un codigo de fallo distinto por
 * comprobacion (242-263). Limite honesto: registro
 * guardado sin entrega de senales todavia; el runtime
 * Go todavia no corre: le falta clone/hilos de verdad
 * y una arena mayor. */
static const char mensaje[] =
    "cargador: senales Linux rt_sigaction/"
    "rt_sigprocmask/sigaltstack verificado en anillo 3\n";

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

#define SA_RESTORER 0x04000000UL
#define SA_SIGINFO 0x00000004UL
#define CENTINELA 0xAAAAAAAAAAAAAAAAUL

static unsigned long accion[4];
static unsigned long vieja[4];
static unsigned long mascara;
static unsigned long mascara_vieja;
static unsigned long pila_alt[3];
static unsigned long pila_vieja[3];
static unsigned char espacio_alt[8192];

/* Un handler cualquiera: nunca se invoca todavia,
 * declarado; solo su direccion queda guardada. */
static void manejador(void)
{
}

static void restaurador(void)
{
}

__attribute__((used)) long verificar(void)
{
    /* Nacimiento: SIGSEGV (11) en SIG_DFL exacto. */
    for (int i = 0; i < 4; i++)
        vieja[i] = CENTINELA;
    if (linux_syscall6(13, 11, 0, (long)&vieja[0], 8, 0, 0) != 0)
        return 242; /* consultar SIGSEGV no dio 0 */
    if (vieja[0] != 0 || vieja[1] != 0 || vieja[2] != 0
        || vieja[3] != 0)
        return 242; /* SIGSEGV no nacio en SIG_DFL limpio */

    /* Errores de rt_sigaction sin tocar el viejo. */
    for (int i = 0; i < 4; i++)
        vieja[i] = CENTINELA;
    if (linux_syscall6(13, 0, 0, (long)&vieja[0], 8, 0, 0) != -22)
        return 243; /* senal 0 no dio -EINVAL */
    if (linux_syscall6(13, 65, 0, (long)&vieja[0], 8, 0, 0) != -22)
        return 243; /* senal 65 no dio -EINVAL */
    if (linux_syscall6(13, 11, 0, (long)&vieja[0], 16, 0, 0) != -22)
        return 243; /* sigsetsize 16 no dio -EINVAL */
    if (vieja[0] != CENTINELA || vieja[3] != CENTINELA)
        return 243; /* error toco el viejo */
    if (linux_syscall6(13, 11, 0, 0x10, 8, 0, 0) != -14)
        return 244; /* viejo malo no dio -EFAULT */
    accion[0] = 1; /* SIG_IGN */
    accion[1] = 0;
    accion[2] = 0;
    accion[3] = 0;
    if (linux_syscall6(13, 11, 0x10, (long)&vieja[0], 8, 0, 0)
        != -14)
        return 244; /* nueva mala no dio -EFAULT */
    if (vieja[0] != CENTINELA)
        return 244; /* puntero malo toco el viejo */

    /* SIGKILL y SIGSTOP no se atrapan; consultar si. */
    if (linux_syscall6(13, 9, (long)&accion[0], 0, 8, 0, 0) != -22)
        return 245; /* fijar SIGKILL no dio -EINVAL */
    if (linux_syscall6(13, 19, (long)&accion[0], 0, 8, 0, 0) != -22)
        return 245; /* fijar SIGSTOP no dio -EINVAL */
    vieja[0] = CENTINELA;
    if (linux_syscall6(13, 9, 0, (long)&vieja[0], 8, 0, 0) != 0
        || vieja[0] != 0)
        return 245; /* consultar SIGKILL no dio SIG_DFL */

    /* Handler sin SA_RESTORER o sin restorer: -22. */
    accion[0] = (unsigned long)manejador;
    accion[1] = SA_SIGINFO;
    accion[2] = (unsigned long)restaurador;
    accion[3] = 0x1234;
    if (linux_syscall6(13, 11, (long)&accion[0], 0, 8, 0, 0) != -22)
        return 246; /* sin SA_RESTORER no dio -EINVAL */
    accion[1] = SA_SIGINFO | SA_RESTORER;
    accion[2] = 0;
    if (linux_syscall6(13, 11, (long)&accion[0], 0, 8, 0, 0) != -22)
        return 246; /* restorer nulo no dio -EINVAL */
    vieja[0] = CENTINELA;
    if (linux_syscall6(13, 11, 0, (long)&vieja[0], 8, 0, 0) != 0
        || vieja[0] != 0)
        return 246; /* rechazo cambio lo guardado */

    /* Fijar handler completo y releerlo exacto, con el
     * viejo de antes del cambio. */
    accion[0] = (unsigned long)manejador;
    accion[1] = SA_SIGINFO | SA_RESTORER;
    accion[2] = (unsigned long)restaurador;
    accion[3] = 0x1234;
    for (int i = 0; i < 4; i++)
        vieja[i] = CENTINELA;
    if (linux_syscall6(13, 11, (long)&accion[0],
                       (long)&vieja[0], 8, 0, 0) != 0)
        return 247; /* fijar handler no dio 0 */
    if (vieja[0] != 0 || vieja[1] != 0)
        return 247; /* viejo no es el de antes */
    for (int i = 0; i < 4; i++)
        vieja[i] = CENTINELA;
    if (linux_syscall6(13, 11, 0, (long)&vieja[0], 8, 0, 0) != 0
        || vieja[0] != (unsigned long)manejador
        || vieja[1] != (SA_SIGINFO | SA_RESTORER)
        || vieja[2] != (unsigned long)restaurador
        || vieja[3] != 0x1234)
        return 247; /* handler guardado no se releyo exacto */

    /* SIG_IGN en SIGURG (23), la del runtime Go, y otra
     * senal intacta en SIG_DFL. */
    accion[0] = 1;
    accion[1] = 0;
    accion[2] = 0;
    accion[3] = 0;
    if (linux_syscall6(13, 23, (long)&accion[0], 0, 8, 0, 0) != 0)
        return 248; /* SIG_IGN SIGURG no dio 0 */
    vieja[0] = CENTINELA;
    if (linux_syscall6(13, 23, 0, (long)&vieja[0], 8, 0, 0) != 0
        || vieja[0] != 1)
        return 248; /* SIG_IGN no se releyo */
    vieja[0] = CENTINELA;
    if (linux_syscall6(13, 10, 0, (long)&vieja[0], 8, 0, 0) != 0
        || vieja[0] != 0)
        return 248; /* SIGUSR1 debia seguir en SIG_DFL */

    /* Mascara: nace vacia; bloquear SIGURG y SIGSEGV. */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != 0)
        return 249; /* mascara no nacio vacia */
    mascara = (1UL << (23 - 1)) | (1UL << (11 - 1));
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, (long)&mascara,
                       (long)&mascara_vieja, 8, 0, 0) != 0)
        return 250; /* bloquear no dio 0 */
    if (mascara_vieja != 0)
        return 250; /* vieja no es la de antes */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 99, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != ((1UL << 22) | (1UL << 10)))
        return 250; /* consulta con how ignorado no releyo */

    /* Desbloquear SIGSEGV; SIGKILL/SIGSTOP se quitan en
     * silencio al fijar. */
    mascara = 1UL << (11 - 1);
    if (linux_syscall6(14, 1, (long)&mascara, 0, 8, 0, 0) != 0)
        return 251; /* desbloquear no dio 0 */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != (1UL << 22))
        return 251; /* desbloqueo no dejo solo SIGURG */
    mascara = (1UL << (9 - 1)) | (1UL << (19 - 1)) | (1UL << 22);
    if (linux_syscall6(14, 2, (long)&mascara, 0, 8, 0, 0) != 0)
        return 252; /* fijar mascara no dio 0 */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != (1UL << 22))
        return 252; /* SIGKILL/SIGSTOP no se quitaron */

    /* Errores de mascara sin cambiar lo guardado. */
    mascara = 0xFFFF;
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 3, (long)&mascara,
                       (long)&mascara_vieja, 8, 0, 0) != -22)
        return 253; /* how 3 no dio -EINVAL */
    if (linux_syscall6(14, 0, (long)&mascara,
                       (long)&mascara_vieja, 16, 0, 0) != -22)
        return 253; /* sigsetsize 16 no dio -EINVAL */
    if (mascara_vieja != CENTINELA)
        return 253; /* error toco la vieja */
    if (linux_syscall6(14, 0, 0x10, (long)&mascara_vieja, 8, 0, 0)
        != -14)
        return 254; /* set malo no dio -EFAULT */
    if (linux_syscall6(14, 0, (long)&mascara, 0x10, 8, 0, 0) != -14)
        return 254; /* oset malo no dio -EFAULT */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != (1UL << 22))
        return 254; /* error cambio la mascara guardada */

    /* Pila alternativa: nace deshabilitada. */
    pila_vieja[0] = CENTINELA;
    pila_vieja[1] = CENTINELA;
    pila_vieja[2] = CENTINELA;
    if (linux_syscall6(131, 0, (long)&pila_vieja[0], 0, 0, 0, 0) != 0)
        return 255; /* consultar pila no dio 0 */
    if (pila_vieja[0] != 0 || (pila_vieja[1] & 0xFFFFFFFFUL) != 2
        || pila_vieja[2] != 0)
        return 255; /* pila no nacio deshabilitada */

    /* Fijar pila de 8192 y releerla exacta, viejo antes. */
    pila_alt[0] = (unsigned long)espacio_alt;
    pila_alt[1] = 0;
    pila_alt[2] = sizeof(espacio_alt);
    pila_vieja[0] = CENTINELA;
    if (linux_syscall6(131, (long)&pila_alt[0],
                       (long)&pila_vieja[0], 0, 0, 0, 0) != 0)
        return 256; /* fijar pila no dio 0 */
    if (pila_vieja[0] != 0
        || (pila_vieja[1] & 0xFFFFFFFFUL) != 2)
        return 256; /* vieja no es la deshabilitada */
    pila_vieja[0] = CENTINELA;
    pila_vieja[1] = CENTINELA;
    pila_vieja[2] = CENTINELA;
    if (linux_syscall6(131, 0, (long)&pila_vieja[0], 0, 0, 0, 0) != 0
        || pila_vieja[0] != (unsigned long)espacio_alt
        || (pila_vieja[1] & 0xFFFFFFFFUL) != 0
        || pila_vieja[2] != sizeof(espacio_alt))
        return 256; /* pila guardada no se releyo exacta */

    /* Errores de pila sin cambiar lo guardado. */
    pila_alt[0] = (unsigned long)espacio_alt;
    pila_alt[1] = 0;
    pila_alt[2] = 1024; /* menor que MINSIGSTKSZ 2048 */
    if (linux_syscall6(131, (long)&pila_alt[0], 0, 0, 0, 0, 0) != -12)
        return 257; /* pila chica no dio -ENOMEM */
    pila_alt[2] = sizeof(espacio_alt);
    pila_alt[1] = 0x40; /* bandera desconocida */
    if (linux_syscall6(131, (long)&pila_alt[0], 0, 0, 0, 0, 0) != -22)
        return 258; /* bandera mala no dio -EINVAL */
    pila_alt[0] = 0x10;
    pila_alt[1] = 0;
    if (linux_syscall6(131, (long)&pila_alt[0], 0, 0, 0, 0, 0) != -14)
        return 259; /* pila fuera de rango no dio -EFAULT */
    if (linux_syscall6(131, 0x10, 0, 0, 0, 0, 0) != -14)
        return 259; /* ss malo no dio -EFAULT */
    pila_vieja[0] = CENTINELA;
    if (linux_syscall6(131, 0, 0x10, 0, 0, 0, 0) != -14)
        return 259; /* oss malo no dio -EFAULT */
    pila_vieja[0] = CENTINELA;
    pila_vieja[2] = CENTINELA;
    if (linux_syscall6(131, 0, (long)&pila_vieja[0], 0, 0, 0, 0) != 0
        || pila_vieja[0] != (unsigned long)espacio_alt
        || pila_vieja[2] != sizeof(espacio_alt))
        return 259; /* error cambio la pila guardada */

    /* Deshabilitar con SS_DISABLE y releer. */
    pila_alt[0] = 0;
    pila_alt[1] = 2; /* SS_DISABLE */
    pila_alt[2] = 0;
    if (linux_syscall6(131, (long)&pila_alt[0], 0, 0, 0, 0, 0) != 0)
        return 260; /* deshabilitar pila no dio 0 */
    pila_vieja[0] = CENTINELA;
    pila_vieja[1] = CENTINELA;
    pila_vieja[2] = CENTINELA;
    if (linux_syscall6(131, 0, (long)&pila_vieja[0], 0, 0, 0, 0) != 0
        || pila_vieja[0] != 0
        || (pila_vieja[1] & 0xFFFFFFFFUL) != 2
        || pila_vieja[2] != 0)
        return 260; /* pila no quedo deshabilitada */

    /* Vuelta a SIG_DFL y mascara vacia. */
    accion[0] = 0;
    accion[1] = 0;
    accion[2] = 0;
    accion[3] = 0;
    if (linux_syscall6(13, 11, (long)&accion[0], 0, 8, 0, 0) != 0)
        return 261; /* vuelta SIG_DFL no dio 0 */
    if (linux_syscall6(13, 23, (long)&accion[0], 0, 8, 0, 0) != 0)
        return 261; /* vuelta SIGURG SIG_DFL no dio 0 */
    mascara = 0;
    if (linux_syscall6(14, 2, (long)&mascara, 0, 8, 0, 0) != 0)
        return 262; /* mascara vacia no dio 0 */
    mascara_vieja = CENTINELA;
    if (linux_syscall6(14, 0, 0, (long)&mascara_vieja, 8, 0, 0) != 0
        || mascara_vieja != 0)
        return 262; /* mascara no quedo vacia */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 263; /* write(1) tras senales */

    return 102;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 243 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $243, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
