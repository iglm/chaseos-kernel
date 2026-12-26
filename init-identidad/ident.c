/* Identidad del sistema estilo Linux (M-570): novena
 * pieza de la capa minima de llamadas Linux que el
 * runtime Go espera, tras la pila de M-548, la entrada
 * syscall de M-549, el TLS de M-552, el mmap anonimo de
 * M-555, el futex de M-557, las llamadas chicas de M-562,
 * getrandom de M-567 y la preparacion de hilos de M-568.
 * Son las llamadas de identidad que glibc y el runtime Go
 * hacen al arrancar: uname (63), sysinfo (99), getuid
 * (102), geteuid (107), getgid (104), getegid (108) y
 * prctl (157) PR_SET_NAME/PR_GET_NAME.
 * Honestidad declarada: sysname es ChaseOS, no se finge
 * Linux; release y version salen de la version ABI de la
 * ventanilla; todavia no hay sistema de usuarios, asi
 * que uid/euid/gid/egid son 0 fijos (un solo usuario, el
 * dueno de la maquina, sin permisos que fingir); sysinfo
 * trae uptime real de ticks APIC y memoria usable real
 * del mapa UEFI menos la arena del nucleo, con el resto
 * en ceros declarados (sin swap, sin carga promedio, sin
 * memoria alta); el nombre prctl es por proceso, de hasta
 * 15 caracteres con NUL en 16 bytes, y nace vacio.
 * Este programa, desde anillo 3 y con la instruccion
 * syscall real, verifica: uname devuelve los seis campos
 * exactos con relleno en cero y un puntero malo da -14
 * sin tocar lo ya escrito; sysinfo devuelve uptime no
 * negativo, memoria total y libre reales con libre no
 * mayor que total, mem_unit 1, procs al menos 1 y los
 * campos no medidos en cero, y un puntero malo da -14
 * sin tocar el centinela; uid/euid/gid/egid son 0;
 * prctl GET inicial da 16 bytes en cero, SET y GET
 * devuelven el nombre exacto, un nombre largo se corta a
 * 15 caracteres con NUL, SET con puntero malo da -14 sin
 * cambiar el nombre, GET con puntero malo da -14 y una
 * opcion desconocida da -22; write(1) sigue vivo y sale
 * 99 por exit_group solo si todo verifico, con un codigo
 * de fallo distinto por comprobacion (223-239).
 * Limite honesto: sin usuarios ni permisos, sin dominio
 * de red, sin carga promedio ni swap medidos; el runtime
 * Go todavia no corre: le falta clone/hilos de verdad y
 * una arena mayor. */
static const char mensaje[] =
    "cargador: identidad Linux uname/sysinfo/uid/gid/prctl "
    "verificado en anillo 3\n";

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

/* utsname de Linux: 6 campos de 65 bytes, 390 en total. */
struct utsname {
    char sysname[65];
    char nodename[65];
    char release[65];
    char version[65];
    char machine[65];
    char domainname[65];
};

/* sysinfo de Linux x86-64: 112 bytes con esta forma. */
struct sysinfo {
    long uptime;
    unsigned long loads[3];
    unsigned long totalram;
    unsigned long freeram;
    unsigned long sharedram;
    unsigned long bufferram;
    unsigned long totalswap;
    unsigned long freeswap;
    unsigned short procs;
    unsigned short pad;
    unsigned long totalhigh;
    unsigned long freehigh;
    unsigned int mem_unit;
    char resto[4];
};

static struct utsname uts;
static struct sysinfo info;
static char nombre[16];

static int texto_igual(const char *a, const char *b)
{
    int i = 0;
    while (a[i] != 0 && b[i] != 0) {
        if (a[i] != b[i])
            return 0;
        i++;
    }
    return a[i] == b[i];
}

static void rellenar(char *p, int n, char v)
{
    int i;
    for (i = 0; i < n; i++)
        p[i] = v;
}

__attribute__((used)) long verificar(void)
{
    int i;

    /* uname bueno: seis campos exactos y honesto. */
    rellenar((char *)&uts, (int)sizeof(uts), (char)0xAA);
    if (linux_syscall6(63, (long)&uts, 0, 0, 0, 0, 0) != 0)
        return 223; /* uname no dio 0 */
    if (!texto_igual(uts.sysname, "ChaseOS"))
        return 224; /* sysname no es ChaseOS */
    if (!texto_igual(uts.nodename, "chaseos"))
        return 224; /* nodename inesperado */
    if (!texto_igual(uts.release, "12.108"))
        return 225; /* release no sale de la ABI */
    if (!texto_igual(uts.version, "#108 ChaseOS ABI 0x000C0078"))
        return 225; /* version no sale de la ABI */
    if (!texto_igual(uts.machine, "x86_64"))
        return 226; /* machine no es x86_64 */
    if (!texto_igual(uts.domainname, "(none)"))
        return 226; /* domainname no declarado */
    if (uts.sysname[10] != 0 || uts.machine[20] != 0)
        return 227; /* relleno no quedo en cero */

    /* uname con puntero malo: -14 y sin tocar lo bueno. */
    if (linux_syscall6(63, 0x10, 0, 0, 0, 0, 0) != -14)
        return 228; /* uname malo no dio -EFAULT */
    if (!texto_igual(uts.sysname, "ChaseOS"))
        return 228; /* uname malo toco el bufer bueno */

    /* sysinfo bueno: cifras reales y ceros declarados. */
    rellenar((char *)&info, (int)sizeof(info), (char)0xAA);
    if (linux_syscall6(99, (long)&info, 0, 0, 0, 0, 0) != 0)
        return 229; /* sysinfo no dio 0 */
    if (info.uptime < 0)
        return 230; /* uptime negativo */
    if (info.totalram == 0 || info.freeram == 0
        || info.freeram > info.totalram)
        return 231; /* memoria no real o incoherente */
    if (info.mem_unit != 1 || info.procs < 1)
        return 232; /* mem_unit o procs malos */
    if (info.loads[0] != 0 || info.loads[1] != 0
        || info.loads[2] != 0 || info.sharedram != 0
        || info.bufferram != 0 || info.totalswap != 0
        || info.freeswap != 0 || info.totalhigh != 0
        || info.freehigh != 0)
        return 233; /* campo no medido no quedo en cero */

    /* sysinfo con puntero malo: -14 y centinela intacto. */
    if (linux_syscall6(99, 0x10, 0, 0, 0, 0, 0) != -14)
        return 234; /* sysinfo malo no dio -EFAULT */
    if (info.mem_unit != 1 || info.totalram == 0)
        return 234; /* sysinfo malo toco el bufer bueno */

    /* Sin usuarios todavia: todo 0 fijo declarado. */
    if (linux_syscall6(102, 0, 0, 0, 0, 0, 0) != 0)
        return 235; /* getuid no dio 0 */
    if (linux_syscall6(107, 0, 0, 0, 0, 0, 0) != 0)
        return 235; /* geteuid no dio 0 */
    if (linux_syscall6(104, 0, 0, 0, 0, 0, 0) != 0)
        return 235; /* getgid no dio 0 */
    if (linux_syscall6(108, 0, 0, 0, 0, 0, 0) != 0)
        return 235; /* getegid no dio 0 */

    /* prctl: nace vacio, SET/GET exactos, corte a 15. */
    rellenar(nombre, 16, (char)0xAA);
    if (linux_syscall6(157, 16, (long)nombre, 0, 0, 0, 0) != 0)
        return 236; /* PR_GET_NAME inicial no dio 0 */
    for (i = 0; i < 16; i++)
        if (nombre[i] != 0)
            return 236; /* nombre inicial no era vacio */
    if (linux_syscall6(157, 15, (long)"ident", 0, 0, 0, 0) != 0)
        return 237; /* PR_SET_NAME no dio 0 */
    rellenar(nombre, 16, (char)0xAA);
    if (linux_syscall6(157, 16, (long)nombre, 0, 0, 0, 0) != 0)
        return 237; /* PR_GET_NAME no dio 0 */
    if (!texto_igual(nombre, "ident") || nombre[15] != 0)
        return 237; /* nombre no volvio exacto en 16 bytes */
    if (linux_syscall6(157, 15, (long)"identidad-prueba-larga",
                       0, 0, 0, 0) != 0)
        return 238; /* PR_SET_NAME largo no dio 0 */
    rellenar(nombre, 16, (char)0xAA);
    if (linux_syscall6(157, 16, (long)nombre, 0, 0, 0, 0) != 0)
        return 238; /* PR_GET_NAME largo no dio 0 */
    if (!texto_igual(nombre, "identidad-prueb")
        || nombre[15] != 0)
        return 238; /* nombre largo no se corto a 15 con NUL */

    /* Punteros malos y opcion desconocida, sin cambiar. */
    if (linux_syscall6(157, 15, 0x10, 0, 0, 0, 0) != -14)
        return 239; /* SET malo no dio -EFAULT */
    if (linux_syscall6(157, 16, 0x10, 0, 0, 0, 0) != -14)
        return 239; /* GET malo no dio -EFAULT */
    if (linux_syscall6(157, 999, 0, 0, 0, 0, 0) != -22)
        return 239; /* opcion desconocida no dio -EINVAL */
    rellenar(nombre, 16, (char)0xAA);
    if (linux_syscall6(157, 16, (long)nombre, 0, 0, 0, 0) != 0)
        return 239; /* GET tras malos no dio 0 */
    if (!texto_igual(nombre, "identidad-prueb"))
        return 239; /* un intento malo cambio el nombre */

    if (linux_syscall6(1, 1, (long)mensaje,
                       (long)sizeof(mensaje) - 1, 0, 0, 0)
        != (long)sizeof(mensaje) - 1)
        return 240; /* write(1) tras identidad */

    return 99;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $231, %%rax\n"
                     "syscall\n"
                     /* exit_group no debe volver jamas: si
                      * vuelve, salir 241 por int 0x80 para
                      * que la prueba lo cace como fallo. */
                     "mov $241, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
