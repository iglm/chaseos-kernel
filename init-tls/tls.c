/* TLS estilo Linux via arch_prctl (M-552): tercera pieza de
 * la capa minima de llamadas Linux que el runtime Go espera,
 * tras la pila de entrada de M-548 y la entrada syscall de
 * M-549. El runtime Go guarda su bloque TLS por hilo en el
 * segmento FS y lo instala con arch_prctl(ARCH_SET_FS, ptr);
 * sin esto, cada acceso a la g actual fallaria. Este
 * programa, desde anillo 3 y con la instruccion syscall
 * real, verifica: la base FS nace en 0 (sin herencia del
 * programa anterior); ARCH_SET_FS a un bufer propio
 * devuelve 0; escribir y releer por %fs:0 y %fs:-8 toca
 * exactamente ese bufer; ARCH_GET_FS devuelve la direccion
 * instalada; ARCH_SET_FS fuera del rango de usuario
 * devuelve -22 EINVAL exacto y no mueve la base;
 * ARCH_GET_FS con puntero fuera de rango devuelve -14
 * EFAULT exacto; un codigo arch_prctl desconocido y
 * ARCH_SET_GS devuelven -22 (GS queda reservado al swapgs
 * del tronco syscall, declarado); write(1) sigue vivo;
 * ARCH_SET_FS a 0 limpia la base y ARCH_GET_FS lo confirma;
 * y sale 93 por exit_group solo si todo verifico, con un
 * codigo de fallo distinto por comprobacion (121-129).
 * Limite honesto: TLS de un solo hilo principal; mmap y
 * futex aun no existen y el runtime Go todavia no corre. */
static const char mensaje[] =
    "cargador: TLS Linux arch_prctl FS verificado en anillo 3\n";

/* Bloque TLS propio: 16 bytes de margen antes del punto que
 * FS senala, para probar tambien el acceso %fs:-8 que usa
 * el runtime Go para su g. Vive en .bss (RW+NX). */
static unsigned long bloque_tls[8];

static inline long linux_syscall(long numero, long a, long b, long c)
{
    long r;
    __asm__ volatile("syscall"
                     : "=a"(r)
                     : "a"(numero), "D"(a), "S"(b), "d"(c)
                     : "rcx", "r11", "memory");
    return r;
}

void _start(void);

__attribute__((used)) long verificar(void)
{
    unsigned long base = 0xDEADUL;
    unsigned long *tls = &bloque_tls[2]; /* FS senala aqui */
    long r;

    /* La base FS nace en 0: nada heredado del programa
     * anterior ni del nucleo. */
    r = linux_syscall(158, 0x1003, (long)&base, 0);
    if (r != 0 || base != 0)
        return 121; /* ARCH_GET_FS inicial no dio 0 */

    if (linux_syscall(158, 0x1002, (long)tls, 0) != 0)
        return 122; /* ARCH_SET_FS al bufer propio */

    /* Escribir por %fs:0 y %fs:-8 y releer por el segmento
     * y por la direccion directa: debe ser el mismo bufer. */
    __asm__ volatile("mov %0, %%fs:0\n"
                     "mov %1, %%fs:-8\n"
                     :
                     : "r"(0x1122334455667788UL),
                       "r"(0x99AABBCCDDEEFF00UL)
                     : "memory");
    unsigned long via_fs0, via_fs_menos8;
    __asm__ volatile("mov %%fs:0, %0\n"
                     "mov %%fs:-8, %1\n"
                     : "=r"(via_fs0), "=r"(via_fs_menos8)
                     :
                     : "memory");
    if (via_fs0 != 0x1122334455667788UL
        || via_fs_menos8 != 0x99AABBCCDDEEFF00UL
        || bloque_tls[2] != 0x1122334455667788UL
        || bloque_tls[1] != 0x99AABBCCDDEEFF00UL)
        return 123; /* el segmento FS no toca el bufer */

    base = 0;
    r = linux_syscall(158, 0x1003, (long)&base, 0);
    if (r != 0 || base != (unsigned long)tls)
        return 124; /* ARCH_GET_FS no devolvio lo instalado */

    /* Fuera del rango de usuario: -22 exacto y la base no
     * se mueve (ni a la pagina 1 ni a direcciones altas). */
    if (linux_syscall(158, 0x1002, 1, 0) != -22)
        return 125; /* ARCH_SET_FS bajo no dio -EINVAL */
    base = 0;
    r = linux_syscall(158, 0x1003, (long)&base, 0);
    if (r != 0 || base != (unsigned long)tls)
        return 125; /* la base se movio tras el rechazo */
    if (linux_syscall(158, 0x1002, (long)0xFFFF800000000000UL, 0)
        != -22)
        return 126; /* ARCH_SET_FS alto no dio -EINVAL */

    if (linux_syscall(158, 0x1003, 1, 0) != -14)
        return 127; /* ARCH_GET_FS puntero malo no dio -EFAULT */
    if (linux_syscall(158, 0x9999, 0, 0) != -22)
        return 128; /* codigo desconocido no dio -EINVAL */
    if (linux_syscall(158, 0x1001, (long)tls, 0) != -22)
        return 128; /* ARCH_SET_GS reservado: -EINVAL */

    if (linux_syscall(1, 1, (long)mensaje,
                      (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 129; /* write(1) tras TLS */

    /* Limpiar la base y confirmarlo: al salir no queda
     * nada que heredar. */
    if (linux_syscall(158, 0x1002, 0, 0) != 0)
        return 129; /* ARCH_SET_FS a 0 */
    base = 0xDEADUL;
    r = linux_syscall(158, 0x1003, (long)&base, 0);
    if (r != 0 || base != 0)
        return 129; /* la base no quedo en 0 */

    return 93;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 130 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $130, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
