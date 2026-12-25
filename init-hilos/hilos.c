/* Preparacion de clone/hilos estilo Linux (M-568): octava
 * pieza de la capa minima de llamadas Linux que el runtime
 * Go espera, tras la pila de M-548, la entrada syscall de
 * M-549, el TLS de M-552, el mmap anonimo de M-555, el
 * futex de M-557, las llamadas chicas de M-562 y getrandom
 * de M-567. Antes de crear hilos, glibc y el runtime Go
 * llaman set_tid_address (218) para dejar el puntero
 * clear_child_tid que el nucleo pone a 0 al morir el hilo,
 * y set_robust_list (273) para registrar la lista de futex
 * robustos; get_robust_list (274) la lee de vuelta.
 * Todavia no hay hilos de verdad: el tid es el pid, al
 * salir el nucleo escribe 0 en clear_child_tid como hace
 * Linux pero no hay esperantes futex que despertar, y la
 * lista robusta se guarda sin recorrerse ni desbloquear
 * nada al salir, todo declarado y sin fingir.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: getpid y gettid coinciden;
 * get_robust_list inicial devuelve head 0 y len 0;
 * set_tid_address devuelve el tid, un puntero fuera de
 * rango da -14 sin pisar el bueno guardado (se comprueba
 * al salir, cuando el nucleo anuncia que escribio 0 en el
 * bueno), limpiar con 0 y volver a fijar el bueno;
 * set_robust_list con len distinta de 24 da -22 y con head
 * fuera de rango da -14, sin guardar nada (get_robust_list
 * sigue en 0/0); head bueno con len 24 devuelve 0 y
 * get_robust_list con pid 0 y con el pid propio devuelve
 * lo guardado exacto; un pid ajeno da -3 ESRCH declarado;
 * get_robust_list con un puntero malo da -14 sin tocar el
 * bueno (centinela intacto en los dos sentidos); limpiar
 * con head 0 y re-leer 0/0; write(1) sigue vivo y sale 98
 * por exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (205-221). La palabra
 * clear_child_tid nace con 12345: que el nucleo la deje en
 * 0 al salir no lo puede ver el programa que sale, asi que
 * esa asercion va sobre el anuncio del nucleo en el
 * registro, declarado.
 * Limite honesto: sin clone ni hilos todavia, sin
 * esperantes futex y sin recorrido de la lista robusta; el
 * runtime Go todavia no corre: le falta clone/hilos de
 * verdad y una arena mayor. */
static const char mensaje[] =
    "cargador: hilos Linux set_tid_address/set_robust_list/"
    "get_robust_list verificado en anillo 3\n";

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

/* robust_list_head de Linux x86-64: 24 bytes exactos. */
struct robust_head {
    long next;
    long futex_offset;
    long list_op_pending;
};

static int palabra_tid;
static struct robust_head cabeza;
static long cabeza_leida;
static long len_leida;

void _start(void);

__attribute__((used)) long verificar(void)
{
    long pid;
    long tid;

    pid = linux_syscall6(39, 0, 0, 0, 0, 0, 0); /* getpid */
    tid = linux_syscall6(186, 0, 0, 0, 0, 0, 0); /* gettid */
    if (pid <= 0 || tid != pid)
        return 205; /* tid no es el pid sin hilos */

    /* Sin lista fijada todavia: head 0 y len 0. */
    cabeza_leida = 777;
    len_leida = 888;
    if (linux_syscall6(274, 0, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != 0)
        return 206; /* get_robust_list inicial no dio 0 */
    if (cabeza_leida != 0 || len_leida != 0)
        return 206; /* inicial no era 0/0 */

    /* set_tid_address bueno: devuelve el tid. */
    palabra_tid = 12345;
    if (linux_syscall6(218, (long)&palabra_tid, 0, 0, 0, 0, 0)
        != tid)
        return 207; /* set_tid_address no devolvio el tid */

    /* Puntero fuera de rango: -14 y sin pisar el bueno; si
     * lo pisara, al salir el nucleo no podria anunciar que
     * escribio 0 en el bueno y la prueba lo caza. */
    if (linux_syscall6(218, 0x10, 0, 0, 0, 0, 0) != -14)
        return 208; /* tidptr fuera no dio -EFAULT */

    /* Limpiar con 0 y volver a fijar el bueno para que la
     * salida escriba el 0 en el. */
    if (linux_syscall6(218, 0, 0, 0, 0, 0, 0) != tid)
        return 209; /* limpiar tidptr no devolvio el tid */
    if (linux_syscall6(218, (long)&palabra_tid, 0, 0, 0, 0, 0)
        != tid)
        return 209; /* re-fijar tidptr no devolvio el tid */

    /* set_robust_list: len mala -22, head fuera -14, y
     * ninguno de los dos intentos guarda nada. */
    cabeza.next = (long)&cabeza;
    cabeza.futex_offset = 0;
    cabeza.list_op_pending = 0;
    if (linux_syscall6(273, (long)&cabeza, 23, 0, 0, 0, 0)
        != -22)
        return 210; /* len 23 no dio -EINVAL */
    if (linux_syscall6(273, 0x10, 24, 0, 0, 0, 0) != -14)
        return 211; /* head fuera no dio -EFAULT */
    cabeza_leida = 777;
    len_leida = 888;
    if (linux_syscall6(274, 0, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != 0)
        return 212; /* get tras intentos malos no dio 0 */
    if (cabeza_leida != 0 || len_leida != 0)
        return 212; /* un intento malo guardo algo */

    /* Head bueno con len 24: 0 y lectura exacta. */
    if (linux_syscall6(273, (long)&cabeza, 24, 0, 0, 0, 0)
        != 0)
        return 213; /* set_robust_list bueno no dio 0 */
    cabeza_leida = 0;
    len_leida = 0;
    if (linux_syscall6(274, 0, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != 0)
        return 214; /* get_robust_list(0) no dio 0 */
    if (cabeza_leida != (long)&cabeza || len_leida != 24)
        return 214; /* lo guardado no volvio exacto */
    cabeza_leida = 0;
    len_leida = 0;
    if (linux_syscall6(274, pid, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != 0)
        return 215; /* get_robust_list(pid) no dio 0 */
    if (cabeza_leida != (long)&cabeza || len_leida != 24)
        return 215; /* pid propio no volvio exacto */

    /* Pid ajeno: -3 ESRCH declarado, sin otros visibles. */
    if (linux_syscall6(274, pid + 1000, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != -3)
        return 216; /* pid ajeno no dio -ESRCH */

    /* Puntero malo: -14 sin tocar el bueno, en los dos
     * sentidos, con centinela. */
    len_leida = 424242;
    if (linux_syscall6(274, 0, 0x10, (long)&len_leida, 0, 0, 0)
        != -14)
        return 217; /* head_ptr malo no dio -EFAULT */
    if (len_leida != 424242)
        return 217; /* escribio len pese al head malo */
    cabeza_leida = 313131;
    if (linux_syscall6(274, 0, (long)&cabeza_leida, 0x10,
                       0, 0, 0) != -14)
        return 218; /* len_ptr malo no dio -EFAULT */
    if (cabeza_leida != 313131)
        return 218; /* escribio head pese al len malo */

    /* Limpiar con head 0 y re-leer 0/0. */
    if (linux_syscall6(273, 0, 24, 0, 0, 0, 0) != 0)
        return 219; /* limpiar robusta no dio 0 */
    cabeza_leida = 777;
    len_leida = 888;
    if (linux_syscall6(274, 0, (long)&cabeza_leida,
                       (long)&len_leida, 0, 0, 0) != 0)
        return 220; /* get tras limpiar no dio 0 */
    if (cabeza_leida != 0 || len_leida != 0)
        return 220; /* tras limpiar no era 0/0 */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 221; /* write(1) tras hilos */

    return 98;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 222 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $222, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
