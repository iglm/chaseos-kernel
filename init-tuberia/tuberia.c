/* Tuberias en memoria estilo Linux (M-576):
 * decimoquinta pieza de la capa minima de llamadas
 * Linux que el runtime Go espera, tras la pila de
 * M-548, la entrada syscall de M-549, el TLS de M-552,
 * el mmap anonimo de M-555, el futex de M-557, las
 * llamadas chicas de M-562, getrandom de M-567, la
 * preparacion de hilos de M-568, la identidad del
 * sistema de M-570, la afinidad de CPU de M-571, los
 * limites de recursos de M-572, las senales de M-573,
 * madvise de M-574 y los descriptores de M-575. Son
 * pipe (22), pipe2 (293), read (0) y write (1) sobre
 * tuberias reales en memoria por proceso: cuatro por
 * proceso con bufer circular de 4096 bytes declarado,
 * extremos de solo lectura y solo escritura en la
 * tabla de descriptores de M-575, duplicables y
 * cerrables como cualquier fd. Semantica de Linux
 * declarada, sin fingir: pipe2 acepta solo O_CLOEXEC
 * y O_NONBLOCK (otra bandera -22 sin crear nada),
 * puntero malo -14 sin crear nada y menos de dos
 * huecos libres -24 EMFILE sin crear nada; write copia
 * de verdad al bufer con parcial legal si no cabe
 * todo, sin lectores da -32 EPIPE declarado sin
 * entrega de SIGPIPE todavia, y llena da -11 EAGAIN
 * con O_NONBLOCK y tambien sin el si no copio nada,
 * porque corre un solo programa y nadie drenaria el
 * bufer; read devuelve los bytes en orden y los
 * consume, vacia con escritores da -11 declarado por
 * la misma razon y vacia sin escritores da 0, el EOF
 * de Linux; leer del extremo de escritura o escribir
 * al de lectura da -9 EBADF y count 0 da 0. ioctl
 * FIONREAD dice los bytes listos de verdad y
 * F_GETPIPE_SZ/F_SETPIPE_SZ declaran la capacidad
 * fija de 4096 sin fingir agrandarla. Este programa,
 * desde anillo 3 y con la instruccion syscall real,
 * verifica todo eso, write(1) vivo y sale 105 por
 * exit_group solo si todo verifico, con un codigo de
 * fallo distinto por comprobacion (297-310). Limite
 * honesto: read de consola sigue -38 ENOSYS declarado
 * sin entrada de consola todavia, sin archivos ni
 * sockets detras de los descriptores, sin SIGPIPE
 * entregada, sin bloqueo real hasta que haya hilos o
 * procesos que compartan la tuberia y el runtime Go
 * todavia no corre: le falta clone/hilos de verdad y
 * una arena mayor. */
static const char mensaje[] =
    "cargador: tuberias Linux pipe/pipe2/read/write "
    "verificado en anillo 3\n";

static char grande[8192];
static char vuelta[4096];
static char bufer[64];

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

#define O_RDONLY 0L
#define O_WRONLY 1L
#define O_NONBLOCK 0x800L
#define O_CLOEXEC 0x80000L
#define FD_CLOEXEC 1L
#define F_GETFD 1L
#define F_GETFL 3L
#define F_SETFL 4L
#define F_SETPIPE_SZ 1031L
#define F_GETPIPE_SZ 1032L
#define TCGETS 0x5401L
#define FIONREAD 0x541bL

static long leer(long fd, char *destino, long n)
{
    return linux_syscall6(0, fd, (long)destino, n, 0, 0, 0);
}

static long escribir(long fd, const char *texto, long n)
{
    return linux_syscall6(1, fd, (long)texto, n, 0, 0, 0);
}

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long dup_(long fd)
{
    return linux_syscall6(32, fd, 0, 0, 0, 0, 0);
}

static long fcntl_(long fd, long comando, long arg)
{
    return linux_syscall6(72, fd, comando, arg, 0, 0, 0);
}

static long ioctl_(long fd, long peticion, long arg)
{
    return linux_syscall6(16, fd, peticion, arg, 0, 0, 0);
}

static long tuberia(int *fds)
{
    return linux_syscall6(22, (long)fds, 0, 0, 0, 0, 0);
}

static long tuberia2(int *fds, long banderas)
{
    return linux_syscall6(293, (long)fds, banderas, 0, 0, 0, 0);
}

static int texto_igual(const char *a, const char *b, long n)
{
    long i;
    for (i = 0; i < n; i++)
        if (a[i] != b[i])
            return 0;
    return 1;
}

__attribute__((used)) long verificar(void)
{
    int fds[2];
    int fds2[2];
    int listos;
    long i;

    /* Errores de creacion sin crear nada: bandera mala
     * -22 y puntero malo -14, centinela intacto. */
    fds[0] = 777;
    fds[1] = 888;
    if (tuberia2(fds, 0x1) != -22 || fds[0] != 777
        || fds[1] != 888)
        return 297; /* pipe2 bandera mala no dio -EINVAL */
    if (tuberia2((int *)0, 0) != -14 || tuberia((int *)0) != -14)
        return 297; /* pipe puntero malo no dio -EFAULT */

    /* pipe da los menores libres 3 y 4, lectura y
     * escritura, sin FD_CLOEXEC ni O_NONBLOCK. */
    if (tuberia(fds) != 0 || fds[0] != 3 || fds[1] != 4)
        return 298; /* pipe no dio 3 y 4 */
    if (fcntl_(3, F_GETFL, 0) != O_RDONLY
        || fcntl_(4, F_GETFL, 0) != O_WRONLY
        || fcntl_(3, F_GETFD, 0) != 0
        || fcntl_(4, F_GETFD, 0) != 0)
        return 298; /* extremos no nacieron como Linux */

    /* Extremos cruzados y fd malo -9; read de consola
     * sigue -38 declarado sin entrada todavia. */
    if (escribir(3, mensaje, 4) != -9 || leer(4, bufer, 4) != -9
        || leer(9, bufer, 4) != -9 || escribir(9, mensaje, 4) != -9)
        return 299; /* extremo cruzado o fd malo no dio -EBADF */
    if (leer(0, bufer, 4) != -38)
        return 299; /* read de consola no dio -ENOSYS declarado */

    /* write/read reales en orden consumiendo, con
     * FIONREAD y capacidad honesta de 4096. */
    if (escribir(4, "hola tuberia", 12) != 12)
        return 300; /* write a tuberia no copio 12 */
    listos = -1;
    if (ioctl_(3, FIONREAD, (long)&listos) != 0 || listos != 12)
        return 300; /* FIONREAD no dijo 12 */
    if (ioctl_(3, FIONREAD, 0) != -14
        || ioctl_(3, TCGETS, (long)bufer) != -25)
        return 300; /* ioctl tuberia puntero o peticion mala */
    if (fcntl_(3, F_GETPIPE_SZ, 0) != 4096
        || fcntl_(4, F_GETPIPE_SZ, 0) != 4096
        || fcntl_(1, F_GETPIPE_SZ, 0) != -22
        || fcntl_(3, F_SETPIPE_SZ, 1024) != -22
        || fcntl_(3, F_SETPIPE_SZ, 8192) != 4096)
        return 300; /* capacidad de tuberia no honesta */
    if (leer(3, bufer, 5) != 5
        || !texto_igual(bufer, "hola ", 5)
        || leer(3, bufer, 64) != 7
        || !texto_igual(bufer, "tuberia", 7))
        return 300; /* read no devolvio en orden consumiendo */
    if (leer(3, bufer, 4) != -11 || leer(3, bufer, 0) != 0)
        return 300; /* vacia con escritores no dio -EAGAIN */

    /* pipe2 con O_CLOEXEC y O_NONBLOCK en ambos
     * extremos; dup limpia cloexec y el O_NONBLOCK es
     * de la descripcion compartida, como Linux. */
    if (tuberia2(fds2, O_CLOEXEC | O_NONBLOCK) != 0
        || fds2[0] != 5 || fds2[1] != 6)
        return 301; /* pipe2 no dio 5 y 6 */
    if (fcntl_(5, F_GETFD, 0) != FD_CLOEXEC
        || fcntl_(6, F_GETFD, 0) != FD_CLOEXEC
        || fcntl_(5, F_GETFL, 0) != (O_RDONLY | O_NONBLOCK)
        || fcntl_(6, F_GETFL, 0) != (O_WRONLY | O_NONBLOCK))
        return 301; /* pipe2 no puso cloexec/nonblock */
    if (dup_(5) != 7 || fcntl_(7, F_GETFD, 0) != 0
        || fcntl_(7, F_GETFL, 0) != (O_RDONLY | O_NONBLOCK))
        return 301; /* dup de extremo no heredo como Linux */
    if (fcntl_(7, F_SETFL, 0) != 0
        || fcntl_(5, F_GETFL, 0) != O_RDONLY
        || fcntl_(5, F_SETFL, O_NONBLOCK) != 0
        || fcntl_(7, F_GETFL, 0) != (O_RDONLY | O_NONBLOCK))
        return 301; /* O_NONBLOCK no compartido en el extremo */
    if (leer(5, bufer, 4) != -11)
        return 301; /* vacia O_NONBLOCK no dio -EAGAIN */

    /* Llenado completo de 4096, llena -11, parcial al
     * liberar 100 y envoltura circular verificada byte
     * a byte al drenar todo. */
    for (i = 0; i < 8192; i++)
        grande[i] = (char)(i % 251);
    if (escribir(4, grande, 4096) != 4096
        || escribir(4, grande, 1) != -11)
        return 302; /* llenado completo o llena no dio -EAGAIN */
    if (leer(3, vuelta, 100) != 100
        || !texto_igual(vuelta, grande, 100))
        return 302; /* primera lectura del lleno mala */
    if (escribir(4, grande, 200) != 100)
        return 302; /* write parcial no dio el sitio libre */
    if (leer(3, vuelta, 4096) != 4096)
        return 302; /* drenado completo no dio 4096 */
    for (i = 0; i < 3996; i++)
        if (vuelta[i] != grande[100 + i])
            return 302; /* orden tras la envoltura malo */
    for (i = 0; i < 100; i++)
        if (vuelta[3996 + i] != grande[i])
            return 302; /* bytes de la envoltura malos */

    /* EOF: un dup del escritor mantiene viva la
     * tuberia tras cerrar el original; al cerrar el
     * ultimo escritor, drenado lo que queda, read da 0. */
    if (escribir(4, "fin", 3) != 3 || dup_(4) != 8
        || cerrar(4) != 0)
        return 303; /* preparacion EOF mala */
    if (leer(3, bufer, 3) != 3 || !texto_igual(bufer, "fin", 3)
        || leer(3, bufer, 3) != -11)
        return 303; /* dup escritor no mantuvo viva la tuberia */
    if (cerrar(8) != 0 || leer(3, bufer, 3) != 0
        || leer(3, bufer, 3) != 0)
        return 303; /* sin escritores no dio EOF 0 */

    /* Sin lectores: -32 EPIPE declarado, sin SIGPIPE
     * entregada todavia. */
    if (cerrar(5) != 0 || cerrar(7) != 0
        || escribir(6, "x", 1) != -32)
        return 304; /* sin lectores no dio -EPIPE */

    /* Reutilizacion: cerrada entera la primera, una
     * tuberia nueva nace vacia en los menores libres y
     * no resucita los datos viejos. */
    if (cerrar(3) != 0 || cerrar(6) != 0)
        return 305; /* cierre para reutilizar malo */
    if (tuberia(fds) != 0 || fds[0] != 3 || fds[1] != 4
        || leer(3, bufer, 4) != -11)
        return 305; /* tuberia reutilizada no nacio vacia */
    if (escribir(4, "de nuevo", 8) != 8
        || leer(3, bufer, 8) != 8
        || !texto_igual(bufer, "de nuevo", 8))
        return 305; /* tuberia reutilizada no transporta */

    /* Tabla llena: pipe da -24 sin crear nada, con un
     * solo hueco tambien, y con dos huecos crea en
     * ellos. Abiertos 0..4; se llenan 5..15. */
    for (i = 5; i < 16; i++)
        if (dup_(1) != i)
            return 306; /* llenado de tabla malo */
    fds2[0] = 777;
    fds2[1] = 888;
    if (tuberia(fds2) != -24 || fds2[0] != 777 || fds2[1] != 888)
        return 306; /* tabla llena no dio -EMFILE sin crear */
    if (cerrar(15) != 0 || tuberia(fds2) != -24
        || fds2[0] != 777)
        return 306; /* un solo hueco no dio -EMFILE sin crear */
    if (cerrar(14) != 0 || tuberia(fds2) != 0
        || fds2[0] != 14 || fds2[1] != 15)
        return 306; /* con dos huecos no creo en ellos */
    if (escribir(15, "ok", 2) != 2 || leer(14, bufer, 2) != 2
        || !texto_igual(bufer, "ok", 2))
        return 306; /* tuberia de la tabla llena no transporta */

    /* write(1) vivo con el mensaje final. */
    if (escribir(1, mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 307; /* write final a stdout malo */

    return 105;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 311 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $311, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
