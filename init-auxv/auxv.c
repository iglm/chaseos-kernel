/* Pila de entrada estilo Linux para ELF cargados (M-548):
 * primera pieza de la capa minima de llamadas Linux que el
 * runtime Go espera al arrancar. El cargador construye en la
 * pagina de pila del programa la forma que Linux entrega en
 * rsp al entrar: argc, argv[] con NULL, envp[] con NULL y
 * auxv[] terminado en AT_NULL, con las cadenas y los 16
 * bytes de AT_RANDOM por encima. Este programa entra por un
 * _start desnudo que captura rsp tal cual lo dejo el kernel
 * (sin prologo de compilador que lo mueva) y verifica desde
 * anillo 3: rsp alineado a 16, argc 2, argv[0] "AUXV.ELF",
 * argv[1] "chase-init", envp[0] "CHASEOS=1", auxv con
 * AT_PHDR/AT_PHENT 56/AT_PHNUM/AT_PAGESZ 4096/AT_ENTRY
 * igual a la direccion real de _start, AT_RANDOM apuntando
 * a 16 bytes no cero dentro de la pagina de pila, y que los
 * program headers apuntados por AT_PHDR describen esta
 * misma imagen (PT_PHDR coherente con el sesgo de carga y
 * un PT_LOAD RX que contiene la entrada). Sale 91 si todo
 * verifica y un codigo distinto por cada fallo (101 a 112).
 * Limite honesto: esto prueba la pila de entrada, no el
 * runtime Go, que aun pide syscall/mmap/futex/TLS. */
static const char mensaje[] =
    "cargador: pila Linux argc argv envp auxv verificada en anillo 3\n";

static inline long llamada(long numero, long a, long b)
{
    long r;
    __asm__ volatile("int $0x80"
                     : "=a"(r)
                     : "a"(numero), "D"(a), "S"(b)
                     : "rcx", "r11", "memory");
    return r;
}

static int iguales(const char *a, const char *b)
{
    if (!a || !b)
        return 0;
    while (*a && *a == *b) {
        a++;
        b++;
    }
    return *a == *b;
}

void _start(void);

__attribute__((used)) long verificar(long *sp)
{
    if (((long)sp & 15) != 0)
        return 100;
    long argc = sp[0];
    if (argc != 2)
        return 101;
    char **argv = (char **)(sp + 1);
    if (!iguales(argv[0], "AUXV.ELF"))
        return 102;
    if (!iguales(argv[1], "chase-init"))
        return 103;
    if (argv[2] != 0)
        return 104;
    char **envp = argv + argc + 1;
    if (!iguales(envp[0], "CHASEOS=1") || envp[1] != 0)
        return 105;
    long *auxv = (long *)(envp + 2);
    long phdr = 0, phent = 0, phnum = 0, pagesz = 0;
    long entry = 0, random = 0;
    int vio_nulo = 0;
    for (int i = 0; i < 32; i++) {
        long tipo = auxv[2 * i];
        long valor = auxv[2 * i + 1];
        if (tipo == 0) {
            vio_nulo = 1;
            break;
        }
        if (tipo == 3)
            phdr = valor; /* AT_PHDR */
        else if (tipo == 4)
            phent = valor; /* AT_PHENT */
        else if (tipo == 5)
            phnum = valor; /* AT_PHNUM */
        else if (tipo == 6)
            pagesz = valor; /* AT_PAGESZ */
        else if (tipo == 9)
            entry = valor; /* AT_ENTRY */
        else if (tipo == 25)
            random = valor; /* AT_RANDOM */
    }
    if (!vio_nulo || !phdr || !phent || !phnum || !pagesz
        || !entry || !random)
        return 106;
    if (phent != 56 || phnum < 1 || phnum > 16 || pagesz != 4096)
        return 107;
    if (entry != (long)_start)
        return 108;
    if (random <= (long)sp || random + 16 > (long)sp + 4096)
        return 109;
    const unsigned char *azar = (const unsigned char *)random;
    int no_cero = 0;
    for (int i = 0; i < 16; i++)
        no_cero |= azar[i];
    if (!no_cero)
        return 109;
    /* Los program headers de AT_PHDR deben describir esta
     * imagen: el PT_PHDR fija el sesgo de carga (direccion
     * real menos vaddr del archivo) y con ese sesgo un
     * PT_LOAD RX debe contener la entrada real y algun
     * PT_LOAD debe contener los propios program headers. */
    long sesgo = 0;
    int vio_phdr = 0;
    for (long i = 0; i < phnum; i++) {
        const unsigned int *ph =
            (const unsigned int *)(phdr + i * phent);
        if (ph[0] == 6) { /* PT_PHDR */
            const long *campos = (const long *)ph;
            sesgo = phdr - campos[2]; /* p_vaddr */
            vio_phdr = 1;
        }
    }
    if (!vio_phdr)
        return 110;
    int entrada_en_rx = 0, phdr_en_carga = 0, cargas = 0;
    for (long i = 0; i < phnum; i++) {
        const unsigned int *ph =
            (const unsigned int *)(phdr + i * phent);
        if (ph[0] != 1) /* PT_LOAD */
            continue;
        cargas++;
        const long *campos = (const long *)ph;
        long vaddr = campos[2];
        long memsz = campos[5];
        long desde = sesgo + vaddr;
        long hasta = desde + memsz;
        if (ph[1] == 5 && entry >= desde && entry < hasta)
            entrada_en_rx = 1;
        if (phdr >= desde && phdr + phnum * phent <= hasta)
            phdr_en_carga = 1;
    }
    if (cargas < 2 || !entrada_en_rx || !phdr_en_carga)
        return 110;
    if (llamada(3, 0, 0) != 0x000C004C)
        return 111;
    if (llamada(1, (long)mensaje, (long)sizeof(mensaje) - 1)
        != (long)sizeof(mensaje) - 1)
        return 112;
    return 91;
}

__attribute__((naked)) void _start(void)
{
    __asm__ volatile("mov %%rsp, %%rdi\n"
                     "call verificar\n"
                     "mov %%rax, %%rdi\n"
                     "mov $4, %%rax\n"
                     "int $0x80\n"
                     "1: jmp 1b\n"
                     :
                     :
                     : "memory");
}
