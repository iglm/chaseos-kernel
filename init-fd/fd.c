/* Descriptores de consola estilo Linux (M-575):
 * decimocuarta pieza de la capa minima de llamadas
 * Linux que el runtime Go espera, tras la pila de
 * M-548, la entrada syscall de M-549, el TLS de M-552,
 * el mmap anonimo de M-555, el futex de M-557, las
 * llamadas chicas de M-562, getrandom de M-567, la
 * preparacion de hilos de M-568, la identidad del
 * sistema de M-570, la afinidad de CPU de M-571, los
 * limites de recursos de M-572, las senales de M-573
 * y madvise de M-574. Son las llamadas con las que
 * glibc y el runtime Go manejan descriptores al
 * arrancar: close (3), dup (32), dup2 (33), dup3
 * (292), fcntl (72) e ioctl (16), sobre una tabla de
 * descriptores por proceso honesta: 16 huecos (fd
 * 0..15, el NOFILE honesto desde esta corrida) sobre
 * las tres descripciones de consola de nacimiento,
 * fd 0 solo lectura (O_RDONLY), fd 1 y 2 solo
 * escritura (O_WRONLY), sin FD_CLOEXEC ni O_NONBLOCK.
 * Semantica de Linux declarada, sin fingir: dup y
 * F_DUPFD asignan el menor fd libre (desde el minimo
 * pedido en F_DUPFD) y limpian FD_CLOEXEC; dup3 y
 * F_DUPFD_CLOEXEC lo ponen si se pide O_CLOEXEC;
 * dup2/dup3 sobre un fd abierto lo cierran y lo
 * reemplazan, dup2 a si mismo devuelve el fd si es
 * valido y dup3 con old==new da -22 EINVAL, igual
 * que banderas de dup3 distintas de O_CLOEXEC; fd
 * invalido, cerrado o fuera de la tabla da -9 EBADF
 * en todas, tambien como destino de dup2/dup3; tabla
 * llena da -24 EMFILE. fcntl atiende F_GETFD/F_SETFD
 * (FD_CLOEXEC por descriptor), F_GETFL/F_SETFL (modo
 * de acceso honesto de la consola y O_NONBLOCK
 * guardado en la descripcion compartida, como Linux:
 * ponerlo por un duplicado se ve por el original;
 * declarado sin efecto sobre la consola, que nunca
 * bloquea, y el resto de banderas de F_SETFL se
 * ignora sin fingirlas en F_GETFL), F_DUPFD y
 * F_DUPFD_CLOEXEC; comando desconocido da -22.
 * ioctl sobre la consola da -25 ENOTTY honesto para
 * TCGETS, TIOCGWINSZ y cualquier peticion: todavia
 * no es un tty con termios, declarado, y no toca el
 * bufer. write respeta la tabla: escribir a un
 * duplicado de stdout/stderr funciona, a un fd
 * cerrado o a un duplicado de stdin da -9 EBADF
 * como Linux. Este programa, desde anillo 3 y con la
 * instruccion syscall real, verifica todo eso,
 * write(1) vivo y sale 104 por exit_group solo si
 * todo verifico, con un codigo de fallo distinto por
 * comprobacion (282-295). Limite honesto: solo hay
 * consola detras de los descriptores, sin archivos,
 * tuberias ni sockets todavia, sin read de consola
 * todavia y el runtime Go todavia no corre: le falta
 * clone/hilos de verdad y una arena mayor. */
static const char mensaje[] =
    "cargador: descriptores Linux close/dup/dup2/"
    "dup3/fcntl/ioctl verificado en anillo 3\n";
static const char por_dup[] =
    "cargador: write por dup de stdout verificado\n";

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
#define F_DUPFD 0L
#define F_GETFD 1L
#define F_SETFD 2L
#define F_GETFL 3L
#define F_SETFL 4L
#define F_DUPFD_CLOEXEC 1030L
#define TCGETS 0x5401L
#define TIOCGWINSZ 0x5413L

static long cerrar(long fd)
{
    return linux_syscall6(3, fd, 0, 0, 0, 0, 0);
}

static long dup_(long fd)
{
    return linux_syscall6(32, fd, 0, 0, 0, 0, 0);
}

static long dup2_(long viejo, long nuevo)
{
    return linux_syscall6(33, viejo, nuevo, 0, 0, 0, 0);
}

static long dup3_(long viejo, long nuevo, long banderas)
{
    return linux_syscall6(292, viejo, nuevo, banderas,
                          0, 0, 0);
}

static long fcntl_(long fd, long comando, long arg)
{
    return linux_syscall6(72, fd, comando, arg, 0, 0, 0);
}

static long ioctl_(long fd, long peticion, long arg)
{
    return linux_syscall6(16, fd, peticion, arg, 0, 0, 0);
}

static long escribir(long fd, const char *texto, long n)
{
    return linux_syscall6(1, fd, (long)texto, n, 0, 0, 0);
}

__attribute__((used)) long verificar(void)
{
    unsigned long centinela[8];
    long i;
    long esperado;

    /* Nacimiento honesto: 0 solo lectura, 1 y 2 solo
     * escritura, sin FD_CLOEXEC ni O_NONBLOCK. */
    if (fcntl_(0, F_GETFL, 0) != O_RDONLY
        || fcntl_(1, F_GETFL, 0) != O_WRONLY
        || fcntl_(2, F_GETFL, 0) != O_WRONLY)
        return 282; /* modo de acceso de nacimiento */
    if (fcntl_(0, F_GETFD, 0) != 0
        || fcntl_(1, F_GETFD, 0) != 0
        || fcntl_(2, F_GETFD, 0) != 0)
        return 282; /* FD_CLOEXEC de nacimiento no es 0 */

    /* Fd invalido, cerrado o fuera de tabla: -9 en
     * todas, y escribir a stdin tambien -9. */
    if (cerrar(3) != -9 || cerrar(-1) != -9
        || cerrar(16) != -9)
        return 283; /* close de fd malo no dio -EBADF */
    if (dup_(3) != -9 || dup_(-1) != -9 || dup_(16) != -9)
        return 283; /* dup de fd malo no dio -EBADF */
    if (fcntl_(3, F_GETFD, 0) != -9
        || ioctl_(3, TCGETS, 0) != -9)
        return 283; /* fcntl/ioctl de fd malo no dio -EBADF */
    if (escribir(3, mensaje, 4) != -9
        || escribir(-1, mensaje, 4) != -9
        || escribir(0, mensaje, 4) != -9)
        return 283; /* write a fd malo o stdin no dio -EBADF */

    /* dup(1) asigna el menor libre, 3, escribible. */
    if (dup_(1) != 3)
        return 284; /* dup(1) no dio el menor libre 3 */
    if (escribir(3, por_dup, (long)sizeof(por_dup) - 1)
        != (long)sizeof(por_dup) - 1)
        return 284; /* write por dup de stdout */
    if (fcntl_(3, F_GETFL, 0) != O_WRONLY
        || fcntl_(3, F_GETFD, 0) != 0)
        return 284; /* dup no heredo modo ni limpio cloexec */

    /* dup(0) da 4, de solo lectura: write -9. */
    if (dup_(0) != 4)
        return 285; /* dup(0) no dio 4 */
    if (escribir(4, mensaje, 4) != -9
        || fcntl_(4, F_GETFL, 0) != O_RDONLY)
        return 285; /* dup de stdin escribible o modo malo */

    /* close libera y el hueco se reutiliza como menor
     * libre; el cerrado ya no sirve para nada. */
    if (cerrar(3) != 0 || cerrar(3) != -9
        || escribir(3, mensaje, 4) != -9
        || fcntl_(3, F_GETFD, 0) != -9)
        return 286; /* close no libero o el cerrado sirve */
    if (dup_(2) != 3 || fcntl_(3, F_GETFL, 0) != O_WRONLY)
        return 286; /* hueco cerrado no se reutilizo */

    /* dup2: destino libre, a si mismo, origen malo sin
     * crear destino, destino fuera de tabla y reemplazo
     * de un fd abierto cambiando su descripcion. */
    if (dup2_(1, 5) != 5
        || escribir(5, por_dup, (long)sizeof(por_dup) - 1)
            != (long)sizeof(por_dup) - 1)
        return 287; /* dup2(1,5) no quedo escribible */
    if (dup2_(5, 5) != 5 || dup2_(9, 6) != -9
        || fcntl_(6, F_GETFD, 0) != -9)
        return 287; /* dup2 a si mismo u origen malo */
    if (dup2_(1, 16) != -9 || dup2_(1, -1) != -9)
        return 287; /* dup2 destino fuera de tabla */
    if (dup2_(0, 5) != 5 || escribir(5, mensaje, 4) != -9
        || fcntl_(5, F_GETFL, 0) != O_RDONLY)
        return 287; /* dup2 no reemplazo la descripcion */
    if (dup2_(1, 5) != 5
        || escribir(5, por_dup, (long)sizeof(por_dup) - 1)
            != (long)sizeof(por_dup) - 1)
        return 287; /* dup2 de vuelta a stdout */

    /* dup3: O_CLOEXEC puesto solo si se pide, old==new
     * y banderas malas -22 sin crear destino, origen
     * malo y destino fuera de tabla -9. */
    if (dup3_(1, 6, 0) != 6 || fcntl_(6, F_GETFD, 0) != 0)
        return 288; /* dup3 sin banderas puso cloexec */
    if (dup3_(1, 6, O_CLOEXEC) != 6
        || fcntl_(6, F_GETFD, 0) != FD_CLOEXEC)
        return 288; /* dup3 O_CLOEXEC no lo puso */
    if (dup3_(1, 1, 0) != -22 || dup3_(1, 7, 0x1) != -22
        || fcntl_(7, F_GETFD, 0) != -9)
        return 288; /* dup3 old==new o banderas malas */
    if (dup3_(9, 7, 0) != -9 || dup3_(1, 16, 0) != -9)
        return 288; /* dup3 origen malo o destino fuera */

    /* fcntl FD_CLOEXEC por descriptor, dup lo limpia,
     * F_DUPFD respeta el minimo y F_DUPFD_CLOEXEC lo
     * pone; minimo malo -22 y origen malo -9. */
    if (fcntl_(6, F_SETFD, 0) != 0
        || fcntl_(6, F_GETFD, 0) != 0
        || fcntl_(6, F_SETFD, FD_CLOEXEC) != 0
        || fcntl_(6, F_GETFD, 0) != FD_CLOEXEC)
        return 289; /* F_SETFD/F_GETFD no guardaron */
    if (dup_(6) != 7 || fcntl_(7, F_GETFD, 0) != 0)
        return 289; /* dup no limpio FD_CLOEXEC */
    if (fcntl_(1, F_DUPFD_CLOEXEC, 10) != 10
        || fcntl_(10, F_GETFD, 0) != FD_CLOEXEC)
        return 289; /* F_DUPFD_CLOEXEC no dio 10 con cloexec */
    if (fcntl_(1, F_DUPFD, 10) != 11
        || fcntl_(11, F_GETFD, 0) != 0)
        return 289; /* F_DUPFD no salto el ocupado 10 */
    if (fcntl_(1, F_DUPFD, -1) != -22
        || fcntl_(1, F_DUPFD, 16) != -22
        || fcntl_(9, F_DUPFD, 0) != -9)
        return 289; /* F_DUPFD minimo u origen malos */

    /* O_NONBLOCK vive en la descripcion compartida:
     * puesto por el duplicado de stderr se ve por el
     * fd 2 y no toca stdout; igual con stdin y su
     * duplicado. Declarado sin efecto en la consola. */
    if (fcntl_(3, F_SETFL, O_NONBLOCK | O_WRONLY) != 0
        || fcntl_(3, F_GETFL, 0) != (O_WRONLY | O_NONBLOCK)
        || fcntl_(2, F_GETFL, 0) != (O_WRONLY | O_NONBLOCK)
        || fcntl_(1, F_GETFL, 0) != O_WRONLY)
        return 290; /* O_NONBLOCK no compartido en stderr */
    if (fcntl_(2, F_SETFL, 0) != 0
        || fcntl_(3, F_GETFL, 0) != O_WRONLY)
        return 290; /* quitar O_NONBLOCK no se vio en el dup */
    if (fcntl_(0, F_SETFL, O_NONBLOCK) != 0
        || fcntl_(0, F_GETFL, 0) != (O_RDONLY | O_NONBLOCK)
        || fcntl_(4, F_GETFL, 0) != (O_RDONLY | O_NONBLOCK)
        || fcntl_(4, F_SETFL, 0) != 0
        || fcntl_(0, F_GETFL, 0) != O_RDONLY)
        return 290; /* O_NONBLOCK no compartido en stdin */

    /* Comando fcntl desconocido -22, pero el fd malo
     * manda primero con -9, como Linux. */
    if (fcntl_(1, 999, 0) != -22 || fcntl_(9, 999, 0) != -9)
        return 291; /* fcntl desconocido no dio -EINVAL */

    /* ioctl: la consola no es un tty todavia, -25
     * ENOTTY honesto sin tocar el bufer centinela. */
    for (i = 0; i < 8; i++)
        centinela[i] = 0x5A5A5A5A5A5A5A5AUL;
    if (ioctl_(0, TCGETS, (long)&centinela[0]) != -25
        || ioctl_(1, TCGETS, (long)&centinela[0]) != -25
        || ioctl_(2, TIOCGWINSZ, (long)&centinela[0]) != -25
        || ioctl_(1, 0x9999, (long)&centinela[0]) != -25)
        return 292; /* ioctl consola no dio -ENOTTY */
    for (i = 0; i < 8; i++)
        if (centinela[i] != 0x5A5A5A5A5A5A5A5AUL)
            return 292; /* ioctl toco el bufer centinela */
    if (ioctl_(9, TCGETS, (long)&centinela[0]) != -9)
        return 292; /* ioctl fd malo no dio -EBADF */

    /* Tabla llena: abiertos 0..7, 10 y 11; los libres
     * 8, 9, 12, 13, 14 y 15 se llenan en orden y el
     * siguiente dup da -24 EMFILE, pero dup2 sobre un
     * abierto sigue funcionando con la tabla llena. */
    esperado = 8;
    for (i = 0; i < 6; i++) {
        if (dup_(1) != esperado)
            return 293; /* llenado no dio el menor libre */
        esperado++;
        if (esperado == 10)
            esperado = 12;
    }
    if (dup_(1) != -24 || fcntl_(1, F_DUPFD, 0) != -24)
        return 293; /* tabla llena no dio -EMFILE */
    if (dup2_(1, 15) != 15 || cerrar(15) != 0
        || dup_(0) != 15 || escribir(15, mensaje, 4) != -9)
        return 293; /* dup2 con tabla llena o reuso del 15 */

    /* Cerrar stdout de verdad y recuperarlo como
     * duplicado de stderr en el mismo fd 1: la tabla
     * manda, no el numero. */
    if (cerrar(1) != 0 || escribir(1, mensaje, 4) != -9)
        return 294; /* stdout cerrado sigue escribible */
    if (dup_(2) != 1 || fcntl_(1, F_GETFL, 0) != O_WRONLY
        || escribir(1, por_dup, (long)sizeof(por_dup) - 1)
            != (long)sizeof(por_dup) - 1)
        return 294; /* fd 1 no volvio como dup de stderr */

    /* Y cerrar stdin para que el fd 0 nazca escribible
     * como duplicado de stdout, con el mensaje final. */
    if (cerrar(0) != 0 || dup_(1) != 0
        || escribir(0, mensaje, (long)sizeof(mensaje) - 1)
            != (long)sizeof(mensaje) - 1)
        return 295; /* fd 0 no volvio escribible o write */

    return 104;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 296 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $296, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
