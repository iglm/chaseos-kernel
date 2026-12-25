/* futex minimo estilo Linux (M-557): quinta pieza de la
 * capa minima de llamadas Linux que el runtime Go espera,
 * tras la pila de M-548, la entrada syscall de M-549, el
 * TLS de M-552 y el mmap anonimo de M-555. El runtime Go
 * duerme y despierta sus hilos con futex (202)
 * FUTEX_WAIT_PRIVATE / FUTEX_WAKE_PRIVATE sobre palabras
 * de 32 bits en memoria de usuario.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: WAIT_PRIVATE con valor distinto
 * devuelve -11 EAGAIN sin dormir; WAIT_PRIVATE con el
 * valor igual y sin plazo devuelve 0 (despertar espurio,
 * legal en Linux y declarado: todavia no hay hilos ni
 * cola de esperantes, asi que no hay bloqueo real);
 * WAIT con el valor igual y plazo cero devuelve -110
 * ETIMEDOUT; WAIT con plazo de 1 s devuelve 0 espurio sin
 * esperar el segundo; plazo con puntero fuera del rango
 * devuelve -14 EFAULT; plazo con nsec >= 1e9 o sec
 * negativo devuelve -22 EINVAL; direccion desalineada
 * devuelve -22 y direccion nula -14; WAKE_PRIVATE y WAKE
 * devuelven 0 porque nadie espera todavia; WAKE con
 * direccion mala devuelve -14 y desalineada -22; una
 * operacion desconocida devuelve -38 ENOSYS y los bits
 * CLOCK_REALTIME u otros fuera de WAIT/WAKE/PRIVATE
 * devuelven -22, declarado; la misma semantica vale
 * sobre una palabra que vive en la arena mmap (EAGAIN,
 * ETIMEDOUT y WAKE 0) y tras munmap write(1) sigue vivo
 * y sale 95 por exit_group solo si todo verifico, con un
 * codigo de fallo distinto por comprobacion (161-176).
 * Limite honesto: sin hilos (clone) ni cola de esperantes
 * todavia: WAIT nunca bloquea de verdad, despierta
 * espurio de inmediato como Linux permite, y WAKE siempre
 * despierta a cero; el runtime Go todavia no corre. */
static const char mensaje[] =
    "cargador: futex Linux WAIT/WAKE verificado en anillo 3\n";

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

#define FUTEX_WAIT 0L
#define FUTEX_WAKE 1L
#define FUTEX_PRIVATE_FLAG 128L
#define FUTEX_CLOCK_REALTIME 256L

static volatile unsigned int palabra = 1;
static long plazo_cero[2] = {0, 0};
static long plazo_un_segundo[2] = {1, 0};
static long plazo_nsec_malo[2] = {0, 1000000000L};
static long plazo_sec_malo[2] = {-1, 0};

static long futex(long uaddr, long op, long val, long plazo)
{
    return linux_syscall6(202, uaddr, op, val, plazo, 0, 0);
}

void _start(void);

__attribute__((used)) long verificar(void)
{
    long dir = (long)&palabra;
    long v;

    /* Valor distinto: -EAGAIN sin dormir, como Linux. */
    if (futex(dir, FUTEX_WAIT | FUTEX_PRIVATE_FLAG, 0, 0) != -11)
        return 161; /* WAIT_PRIVATE valor distinto no dio -EAGAIN */
    /* Valor igual sin plazo: despertar espurio legal (0),
     * declarado porque aun no hay bloqueo real. */
    if (futex(dir, FUTEX_WAIT | FUTEX_PRIVATE_FLAG, 1, 0) != 0)
        return 162; /* WAIT_PRIVATE valor igual no dio 0 espurio */
    /* Valor igual con plazo cero: -ETIMEDOUT exacto. */
    if (futex(dir, FUTEX_WAIT, 1, (long)plazo_cero) != -110)
        return 163; /* WAIT plazo cero no dio -ETIMEDOUT */
    /* Valor igual con plazo de 1 s: 0 espurio inmediato,
     * sin esperar el segundo (declarado). */
    if (futex(dir, FUTEX_WAIT, 1, (long)plazo_un_segundo) != 0)
        return 164; /* WAIT plazo 1 s no dio 0 espurio */

    /* Casos malos del plazo y la direccion, -errno exacto. */
    if (futex(dir, FUTEX_WAIT, 1, 0x10) != -14)
        return 165; /* plazo fuera de rango no dio -EFAULT */
    if (futex(dir, FUTEX_WAIT, 1, (long)plazo_nsec_malo) != -22)
        return 166; /* nsec >= 1e9 no dio -EINVAL */
    if (futex(dir, FUTEX_WAIT, 1, (long)plazo_sec_malo) != -22)
        return 166; /* sec negativo no dio -EINVAL */
    if (futex(dir + 1, FUTEX_WAIT, 1, 0) != -22)
        return 167; /* direccion desalineada no dio -EINVAL */
    if (futex(0, FUTEX_WAIT, 1, 0) != -14)
        return 168; /* direccion nula no dio -EFAULT */

    /* WAKE sin esperantes despierta a cero, tambien con
     * PRIVATE y pidiendo cero; direccion mala se caza. */
    if (futex(dir, FUTEX_WAKE | FUTEX_PRIVATE_FLAG, 1, 0) != 0)
        return 169; /* WAKE_PRIVATE no dio 0 sin esperantes */
    if (futex(dir, FUTEX_WAKE, 0, 0) != 0)
        return 169; /* WAKE pidiendo cero no dio 0 */
    if (futex(0x10, FUTEX_WAKE, 1, 0) != -14)
        return 170; /* WAKE direccion mala no dio -EFAULT */
    if (futex(dir + 2, FUTEX_WAKE, 1, 0) != -22)
        return 171; /* WAKE desalineada no dio -EINVAL */

    /* Operacion desconocida -ENOSYS; bits fuera de
     * WAIT/WAKE/PRIVATE -EINVAL, declarado. */
    if (futex(dir, 99, 1, 0) != -38)
        return 172; /* operacion desconocida no dio -ENOSYS */
    if (futex(dir, FUTEX_WAIT | FUTEX_CLOCK_REALTIME, 1, 0) != -22)
        return 173; /* CLOCK_REALTIME en WAIT no dio -EINVAL */
    if (futex(dir, FUTEX_WAIT | 512, 1, 0) != -22)
        return 173; /* bit desconocido no dio -EINVAL */

    /* La misma semantica sobre una palabra en la arena
     * mmap: EAGAIN, ETIMEDOUT y WAKE 0. */
    v = linux_syscall6(9, 0, 4096, 3, 0x02 | 0x20 | 0x4000, -1, 0);
    if (v <= 4096 || (v & 4095) != 0)
        return 174; /* mmap para la palabra futex */
    *(volatile unsigned int *)v = 7;
    if (futex(v, FUTEX_WAIT | FUTEX_PRIVATE_FLAG, 6, 0) != -11)
        return 175; /* WAIT en arena valor distinto no dio -EAGAIN */
    if (futex(v, FUTEX_WAIT, 7, (long)plazo_cero) != -110)
        return 175; /* WAIT en arena plazo cero no dio -ETIMEDOUT */
    if (futex(v, FUTEX_WAKE | FUTEX_PRIVATE_FLAG, 1, 0) != 0)
        return 175; /* WAKE en arena no dio 0 */
    if (linux_syscall6(11, v, 4096, 0, 0, 0, 0) != 0)
        return 176; /* munmap de la pagina futex */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 176; /* write(1) tras futex */

    return 95;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 177 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $177, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
