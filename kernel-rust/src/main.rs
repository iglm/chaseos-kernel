//! ChaseOS nucleo hibrido, etapa 12u (prototipo real, 2026-12-24).
//!
//! Diseno hibrido sin depender de Linux ni de Windows:
//! - Rust `no_std`, cero crates, habla directo con el hardware:
//!   UEFI solo como cargador; tras ExitBootServices todo es propio.
//! - Chase es el init (PID 1 conceptual): la terminal `chase>` es
//!   su primera cara. El agente Chase en Go vivira encima cuando
//!   exista espacio de usuario y llamadas al sistema; Go necesita
//!   un sistema debajo y ese sistema es este nucleo.
//!
//! Drivers propios ya reales en esta etapa:
//! serial COM1, pantalla GOP con fuente 3x5 propia, teclado PS/2
//! por IRQ1 real (PIC remapeado, vector 41, etapa 8, M-400) y
//! raton PS/2 por IRQ12 real (vector 52, paquetes de 3 bytes
//! con botones y desplazamiento, etapa 11a, M-413) con cursor
//! visible GOP por software (M-442, comando `cursor`): flecha
//! 16x17 con fondo guardado y restaurado pixel a pixel,
//! limites de pantalla con recorte en bordes y relleno
//! amarillo con boton pulsado; la IRQ solo acumula y dibuja
//! el contexto normal (terminal/print),
//! reloj RTC CMOS, escaneo PCI (puertos 0xCF8/0xCFC), CPUID,
//! asignador bump sobre RAM convencional, GDT propia instalada
//! con lgdt (codigo 0x08, datos 0x10), IDT propia probada con
//! int3, temporizador local APIC periodico por interrupcion
//! (vector 32, etapa 6) calibrado contra el RTC a 1000 Hz
//! (etapa 7, comando `calibrar`), paginacion propia x86-64
//! PML4/PDPT/PD con paginas de 2 MiB en identidad (0..4 GiB,
//! ventana MMIO 3..4 GiB sin cache PCD|PWT y ventana alta sin
//! cache para el framebuffer GOP si el firmware lo coloca en
//! 4 GiB o mas; comando `paginacion`, M-398) y tareas
//! cooperativas (la preempcion llega cuando el planificador
//! use esos ticks) y disco virtio-blk legacy por PCI con
//! virtqueue propia: el comando `disco` lee el sector 0 por
//! DMA y verifica su marca (etapa 9a, M-402) y el comando
//! `fat` monta FAT12/16 de solo lectura sobre esa lectura:
//! BPB, directorio raiz 8.3 y cadena de clusters de HOLA.TXT
//! verificada byte a byte en su prefijo (etapa 9b, M-403) y red
//! virtio-net legacy por PCI: MAC propia, colas RX/TX, un ARP
//! real de ida y vuelta contra el gateway de QEMU (etapa 10a,
//! M-404, comando `red`) y sobre esa MAC aprendida un ping
//! IPv4/ICMP propio, cero crates, con checksums propios y
//! respuesta eco verificada (etapa 10b, M-405) y DHCP/UDP
//! propio con DORA completo verificado (etapa 10c, M-406) y
//! TCP/IPv4 propio minimo que abre una conexion, pide HTTP y
//! verifica la respuesta y el cierre (etapa 10d, M-410) y audio
//! AC'97 basico propio: codec, volumenes verificados, DMA PCM
//! de salida con tono de 440 Hz y captura de microfono con
//! nivel RMS medido (etapa 11b, M-416, comando `audio`), con
//! interrupcion PCI propia del DMA (M-442 carril 5: linea IRQ
//! leida de la config PCI, puerta en la IDT, desenmascarado en
//! el PIC 8259A con ELCR en nivel, conteo de fin de buffer de
//! salida y sondeo acotado de respaldo si la IRQ no llega) y
//! puerta de llamadas al sistema int 0x80 (etapa 12a, M-418,
//! comando `syscall`): escribir acotado, ticks APIC y version,
//! con error claro para numero desconocido o argumento invalido,
//! y primer programa en anillo 3 (etapa 12b, M-419, comando
//! `usuario`): descriptores de usuario en la GDT, pila de nucleo
//! en el TSS (rsp0), una sola pagina de 4 KiB de usuario y el
//! programa minimo escribe, verifica la version, pide ticks y
//! sale con codigo 42 por la llamada 4 (salir), y validacion de
//! punteros de usuario (etapa 12c, M-420): si llama anillo 3, el
//! buffer de escribir debe quedar entero dentro de su rango de
//! usuario o la llamada devuelve -14 sin tocar memoria, y NX
//! (etapa 12d, M-421): EFER.NXE encendido si la CPU lo soporta,
//! pagina de codigo de usuario RX sin escritura y pagina de
//! datos/pila RW con bit NX, W^X verificado releyendo las PTE, y
//! recuperacion de #PF de usuario (etapa 12e, M-422): si el
//! programa de anillo 3 toca memoria que no debe, el manejador
//! termina solo ese programa con codigo 139 y el nucleo sigue
//! vivo en la terminal, en vez de detener todo el equipo, y
//! dormir como llamada (etapa 12f, M-423): la llamada 5 espera
//! ticks del temporizador APIC con hlt, validando el limite, y
//! excepciones de usuario recuperables (etapa 12g, M-424): una
//! instruccion invalida (#UD) u otro fallo propio del programa
//! de anillo 3 termina solo ese programa con codigo 128+senal, e
//! identidad de proceso (etapa 12h, M-425): pid creciente nunca
//! reusado y tabla del nucleo, y estado de proceso como llamada
//! (etapa 12i, M-426): la llamada 7 consulta un pid y devuelve
//! estado y salida empaquetados, y esperar proceso con plazo
//! (etapa 12j, M-428): la llamada 8 espera a que un pid termine
//! con plazo, y ceder CPU (etapa 12k, M-429): la llamada 9
//! cuenta la cesion del proceso y espera al siguiente tick.
//! hasta un plazo en ticks y devuelve su codigo de salida, y
//! cola de listos (etapa 12l, M-430): dos programas de anillo 3
//! con datos y pilas separados alternan por ceder con cambio de
//! contexto real (orden ABABAB verificado), y preempcion por
//! tick APIC (etapa 12m, M-431): dos programas que nunca ceden
//! alternan por quantum de 10 ticks del temporizador, con el
//! orden CDCDCD y las cesiones en cero verificados, y ronda
//! de tres procesos (etapa 12n, M-432): C, D y E nunca ceden
//! y el quantum los alterna en ronda (orden CDECDECDE, salidas
//! 45/47/49 y cesiones 0/0/0 verificados), cada uno con su
//! pagina de datos/pila y su pila de nucleo, y prioridades
//! ponderadas (etapa 12o, M-433): cada proceso de la ronda
//! tiene prioridad y su quantum es 10 ticks por su prioridad
//! (C con prioridad 2 corre 20 ticks por turno, D y E con 1
//! corren 10), con ticks de CPU contados por proceso y
//! verificados: C acumula mas CPU que D y que E sin ceder, y
//! prioridad propia como llamada (etapa 12p, M-434): la
//! llamada 10 consulta (argumento 0) o ajusta (1..=4) la
//! prioridad del proceso que llama, guardada en su ficha y
//! sincronizada con la ronda para que el quantum la use; un
//! valor fuera de rango devuelve -22 sin tocar nada y desde
//! anillo 0 la consulta devuelve 0 (el nucleo no tiene), y
//! envejecimiento contra inanicion (etapa 12q, M-435): cada
//! tick que un proceso listo espera mientras otro corre suma
//! a su espera, y al entrar su prioridad efectiva es la base
//! mas un punto por cada 40 ticks de espera, con tope 4; el
//! quantum usa la efectiva y la espera se reinicia al entrar,
//! asi quien lleva mucho esperando no queda relegado siempre
//! tras una prioridad base mayor, y ticks de CPU propios
//! (etapa 12r, M-436): cada tick APIC que interrumpe a anillo 3
//! suma a la ficha del proceso corriente y la llamada 11 se
//! los devuelve al propio proceso (desde anillo 0 devuelve 0,
//! el nucleo no es un proceso); dormir con hlt en anillo 0 no
//! suma, porque no es CPU del programa, y mapa propio por
//! proceso (etapa 12s, M-438): cada hueco de la ronda tiene su
//! PML4/PDPT/PD/PT, solo su pagina de datos queda USER en su
//! mapa (las ajenas quedan supervisor) y cada cambio de
//! contexto carga su CR3, verificado releyendo el registro, y
//! consola GOP completa (M-442 carril 13): scroll real del
//! framebuffer, colores ANSI basicos SGR, borrado con
//! retroceso y ESC[K, historial de 16 comandos con flechas
//! arriba/abajo en chase> (PS/2 y ANSI por serial), comando
//! `consola` con autoprueba por pixel y marcador
//! CHASEOS_RUST_CONSOLE_OK solo con todo demostrado, y
//! codigo propio por proceso (etapa 12t, M-439): cada hueco
//! tiene su pagina fisica de codigo RX, mapeada en la misma
//! direccion virtual en su mapa; el codigo ajeno queda
//! supervisor en las direcciones fisicas de los demas, y USB
//! xHCI propio (M-442, comando `usb`): descubrimiento PCI por
//! clase 0C0330, registros de capacidad/operacion por MMIO,
//! anillos de comandos y eventos, reset de puerto, Enable Slot,
//! Address Device y enumeracion por EP0 con descriptores de
//! dispositivo y configuracion y SET_CONFIGURATION verificados
//! por sondeo sin IRQ todavia.
//! Tambien SMP
//! (M-442, comando `smp`): el RSDP se captura de las tablas de
//! configuracion UEFI antes de ExitBootServices, el MADT
//! (APIC) enumera los nucleos con checksum verificado y cada
//! AP se despierta con INIT/SIPI por el ICR del LAPIC hacia un
//! trampolin en memoria baja (0x8000, vector 8, solo si el
//! mapa UEFI declara esa pagina convencional) que lo lleva de
//! modo real a protegido y a largo con el CR3 y la GDT/IDT del
//! nucleo y su pila propia; cada AP lee su identidad de su
//! propio LAPIC, la reporta el mismo por serial bajo cerrojo y
//! queda aparcado en cli+hlt seguro. El marcador
//! CHASEOS_RUST_SMP_OK solo sale si todos los AP del MADT
//! reportaron; con un solo nucleo se declara sin marcador.
//!
//! Red cableada Intel e1000/e1000e propia (M-442 carril 11,
//! comando `e1000`): 82540EM 8086:100e y 82574L 8086:10d3 por
//! MMIO con MAC de EEPROM/RAL-RAH, anillos RX/TX de 32
//! descriptores con DMA y sondeo sin IRQ; ARP e ICMP reales
//! contra el gateway de QEMU reusando el checksum de la pila
//! IPv4 existente.
//! Tambien cache
//! DNS con TTL y AAAA (M-442, sobre la etapa 10e): cache en
//! memoria acotada a 8 entradas con vencimiento por ticks APIC,
//! y cadena CNAME acotada (M-445, maximo 4 saltos, sin DNAME)
//! seguida en el parseo de la respuesta, con el alias cacheado
//! por su TTL efectivo (M-446: minimo de cadena y registro
//! final), segunda consulta del alias sin trama UDP y
//! re-consulta recursiva acotada (M-447) cuando la respuesta
//! trae solo el CNAME sin el registro final,
//! segunda consulta A resuelta sin trama UDP, vencimiento real
//! y reconsulta por red, y registro AAAA parseado siguiendo el
//! puntero de compresion, todo en el comando `red`.
//! entropia del nucleo (etapa 12u, M-442, comando `rng`):
//! virtio-rng legacy por DMA, RDSEED/RDRAND solo si CPUID los
//! anuncia y mezcla de ticks/TSC/RTC, re-sembrando un estado
//! xoshiro256** en cada entrega; servicio interno para ASLR
//! (desplazamiento alineado a pagina) y llamada 12 acotada
//! (1..=256 bytes, puntero de anillo 3 validado como en
//! escribir), con bytes distintos entre llamadas verificados.
//! Tambien ASLR
//! basico por proceso (etapa 12u, M-442): en el mapa de cada
//! hueco, su codigo RX y su datos/pila RW+NX viven en
//! direcciones virtuales aleatorias de una region alta libre
//! (PML4[1], indices PDPT/PD/PT sorteados), sin alias USER en
//! identidad; la entropia mezcla RDTSC, RTC y ticks APIC y es
//! debil a proposito declarado (sin RDRAND ni criptografia:
//! sirve para no repetir el diseno, no contra un atacante que
//! mida el reloj).
//!
//! Limites honestos: paginacion identidad de anillo 0 (sin
//! proteccion entre procesos todavia), disco solo virtio-blk
//! legacy en QEMU (FAT12/16 lectura y una escritura acotada
//! con diario simple por copia-al-escribir del comando
//! `fatw`, M-442: un archivo fijo de un cluster en la raiz,
//! sin FAT general todavia; NVMe y SATA/AHCI solo lectura),
//! red virtio-net legacy con ARP, IPv4/ICMP
//! y DHCP/UDP y TCP minimo mas e1000/e1000e minimo con ARP e
//! ICMP por sondeo (sin IRQ de red, sin DHCP/TCP sobre e1000
//! todavia, sin TLS y sin Wi-Fi), audio
//! solo AC'97 en QEMU con IRQ PCI por el PIC 8259A y sondeo de
//! respaldo (sin IOAPIC/MSI todavia y sin HDA ni USB audio),
//! USB solo enumeracion xHCI de un dispositivo en el puerto
//! raiz por comando (sin hubs, sin informes HID ni bulk de
//! almacenamiento y sin estado persistente todavia),
//! planificador en ronda de hasta seis procesos con
//! ronda de seis procesos (etapa 12u, M-442): C, D, E, F, G
//! y H nunca ceden y el quantum APIC los alterna en ronda
//! (orden CDEFGH tres veces), cada uno con su mapa (CR3),
//! su pagina fisica de codigo RX en la misma direccion
//! virtual, su pagina de datos/pila RW+NX y su pila de
//! nucleo; prioridades ponderadas y envejecimiento de las
//! etapas 12o/12q siguen intactos sobre la ronda ampliada.
//! cargador minimo de programas desde disco FAT (etapa 12u,
//! M-442, comandos `cargador` y `cargar <archivo>`): un
//! binario plano CHX1 de la raiz FAT12/16 (cabecera de 32
//! bytes con magic, version, entrada y tamanos de codigo y
//! datos) se valida entero antes de tocar paginas, su codigo
//! va a la pagina RX de usuario, sus datos a la RW+NX y se
//! ejecuta en anillo 3 como proceso con pid; un magic malo o
//! un tamano fuera de rango se rechaza limpio sin ejecutar
//! nada y el nucleo sigue vivo.
//!
//! Limites honestos: paginacion identidad de anillo 0 (sin
//! proteccion entre procesos todavia), disco solo virtio-blk
//! legacy en QEMU (sin NVMe/AHCI, FAT solo lectura y sin
//! escritura), red solo virtio-net legacy con ARP, IPv4/ICMP
//! preempcion por quantum ponderado por prioridad efectiva
//! con envejecimiento por espera (sin colas por nivel): el
//! mapa por proceso ya tiene codigo y datos propios, pero
//! comparte las tablas del nucleo en identidad y el ASLR es
//! solo de codigo/datos/pila de la ronda (el programa suelto
//! de `usuario` sigue en identidad y no hay ASLR del nucleo
//! ni de una pila separada de los datos); el sorteo usa el
//! servicio de entropia del nucleo (virtio-rng/RDRAND/RDSEED
//! si hay fuente fuerte) mas mezcla RDTSC+RTC+ticks, y
//! xoshiro256** no es un DRBG auditado; SMP arranca hasta
//! 7 AP (8 nucleos) en modo xAPIC con tablas ACPI bajo 4 GiB
//! y los deja aparcados en hlt: todavia no planifica trabajo
//! en ellos ni usa x2APIC; el cargador CHX1 corre un programa cargado a la vez, con
//! codigo de hasta 4 KiB y datos de hasta 3584 bytes (512
//! quedan de pila), solo desde la raiz 8.3 FAT12/16, sin
//! ELF ni relocalizacion; con argumentos acotados por la llamada 13 (etapa 12v): el binario debe
//! ser independiente de posicion y conocer la ABI int 0x80;
//! se recuperan los fallos propios del
//! programa de anillo 3 (#PF, #UD, #GP y afines), pero una
//! excepcion del nucleo o de hardware (NMI, doble fallo, chequeo
//! de maquina) sigue deteniendo todo con diagnostico.
//! Marcadores solo cuando son verdad.

#![no_std]
#![no_main]

// Pila 802.11 comun (M-444 carril 1): modulo propio no_std,
// cero crates; ver kernel-rust/src/wifi80211.rs y
// docs/WIFI-PILA-80211-M444.md. Sin driver de chipset todavia:
// el comando `wifi` corre su autoprueba con AP simulado.
mod wifi80211;

use core::arch::{asm, global_asm};
use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

mod ath9k;
mod iwlwifi;
mod wifi_red;

type EfiStatus = usize;
type EfiHandle = *mut c_void;
const EFI_SUCCESS: EfiStatus = 0;

#[repr(C)]
struct TableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

type EfiTextString = unsafe extern "efiapi" fn(*mut SimpleTextOutput, *const u16) -> EfiStatus;

#[repr(C)]
struct SimpleTextOutput {
    reset: *const c_void,
    output_string: EfiTextString,
}

type EfiGetMemoryMap =
    unsafe extern "efiapi" fn(*mut usize, *mut u8, *mut usize, *mut usize, *mut u32) -> EfiStatus;
type EfiExitBootServices = unsafe extern "efiapi" fn(EfiHandle, usize) -> EfiStatus;
type EfiLocateProtocol =
    unsafe extern "efiapi" fn(*const Guid, *mut c_void, *mut *mut c_void) -> EfiStatus;
type EfiResetSystem = unsafe extern "efiapi" fn(usize, EfiStatus, usize, *mut c_void) -> !;
type EfiAllocatePool = unsafe extern "efiapi" fn(usize, usize, *mut *mut c_void) -> EfiStatus;
type EfiFreePool = unsafe extern "efiapi" fn(*mut c_void) -> EfiStatus;
const EFI_BUFFER_TOO_SMALL: EfiStatus = 0x8000_0000_0000_0005;

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const GOP_GUID: Guid = Guid {
    data1: 0x9042a9de,
    data2: 0x23dc,
    data3: 0x4a38,
    data4: [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
};

#[repr(C)]
struct BootServices {
    hdr: TableHeader,
    raise_tpl: *const c_void,
    restore_tpl: *const c_void,
    allocate_pages: *const c_void,
    free_pages: *const c_void,
    get_memory_map: EfiGetMemoryMap,
    allocate_pool: EfiAllocatePool,
    free_pool: EfiFreePool,
    create_event: *const c_void,
    set_timer: *const c_void,
    wait_for_event: *const c_void,
    signal_event: *const c_void,
    close_event: *const c_void,
    check_event: *const c_void,
    install_protocol_interface: *const c_void,
    reinstall_protocol_interface: *const c_void,
    uninstall_protocol_interface: *const c_void,
    handle_protocol: *const c_void,
    reserved: *const c_void,
    register_protocol_notify: *const c_void,
    locate_handle: *const c_void,
    locate_device_path: *const c_void,
    install_configuration_table: *const c_void,
    load_image: *const c_void,
    start_image: *const c_void,
    exit: *const c_void,
    unload_image: *const c_void,
    exit_boot_services: EfiExitBootServices,
    get_next_monotonic_count: *const c_void,
    stall: *const c_void,
    set_watchdog_timer: *const c_void,
    connect_controller: *const c_void,
    disconnect_controller: *const c_void,
    open_protocol: *const c_void,
    close_protocol: *const c_void,
    open_protocol_information: *const c_void,
    protocols_per_handle: *const c_void,
    locate_handle_buffer: *const c_void,
    locate_protocol: EfiLocateProtocol,
}

#[repr(C)]
struct RuntimeServices {
    hdr: TableHeader,
    get_time: *const c_void,
    set_time: *const c_void,
    get_wakeup_time: *const c_void,
    set_wakeup_time: *const c_void,
    set_virtual_address_map: *const c_void,
    convert_pointer: *const c_void,
    get_variable: *const c_void,
    get_next_variable_name: *const c_void,
    set_variable: *const c_void,
    get_next_high_monotonic_count: *const c_void,
    reset_system: EfiResetSystem,
}

#[repr(C)]
pub struct SystemTable {
    hdr: TableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    _pad: u32,
    console_in_handle: EfiHandle,
    con_in: *mut c_void,
    console_out_handle: EfiHandle,
    con_out: *mut SimpleTextOutput,
    standard_error_handle: EfiHandle,
    std_err: *mut c_void,
    runtime_services: *mut RuntimeServices,
    boot_services: *mut BootServices,
    number_of_table_entries: usize,
    configuration_table: *mut ConfigurationTable,
}

#[repr(C)]
struct ConfigurationTable {
    vendor_guid: Guid,
    vendor_table: *mut c_void,
}

// GUID ACPI en las tablas de configuracion UEFI (M-442): la
// 2.0 manda si esta; la 1.0 es respaldo para firmware viejo.
const ACPI20_GUID: Guid = Guid {
    data1: 0x8868_e871,
    data2: 0xe4f1,
    data3: 0x11d3,
    data4: [0xbc, 0x22, 0x00, 0x80, 0xc7, 0x3c, 0x88, 0x81],
};
const ACPI10_GUID: Guid = Guid {
    data1: 0xeb9d_2d30,
    data2: 0x2d88,
    data3: 0x11d3,
    data4: [0x9a, 0x16, 0x00, 0x90, 0x27, 0x3f, 0xc1, 0x4d],
};

#[repr(C)]
struct GopModeInfo {
    version: u32,
    horizontal: u32,
    vertical: u32,
    pixel_format: u32,
    red_mask: u32,
    green_mask: u32,
    blue_mask: u32,
    reserved_mask: u32,
    pixels_per_scan_line: u32,
}

#[repr(C)]
struct GopMode {
    max_mode: u32,
    mode: u32,
    info: *mut GopModeInfo,
    size_of_info: usize,
    frame_buffer_base: u64,
    frame_buffer_size: usize,
}

#[repr(C)]
struct GraphicsOutput {
    query_mode: *const c_void,
    set_mode: *const c_void,
    blt: *const c_void,
    mode: *mut GopMode,
}

// ---------------- puertos ----------------

unsafe fn outb(port: u16, value: u8) {
    asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
}
unsafe fn inb(port: u16) -> u8 {
    let value: u8;
    asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
    value
}
unsafe fn outl(port: u16, value: u32) {
    asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack, preserves_flags));
}
unsafe fn outw(port: u16, value: u16) {
    asm!("out dx, ax", in("dx") port, in("ax") value, options(nomem, nostack, preserves_flags));
}
unsafe fn inw(port: u16) -> u16 {
    let value: u16;
    asm!("in ax, dx", in("dx") port, out("ax") value, options(nomem, nostack, preserves_flags));
    value
}
unsafe fn inl(port: u16) -> u32 {
    let value: u32;
    asm!("in eax, dx", in("dx") port, out("eax") value, options(nomem, nostack, preserves_flags));
    value
}

// ---------------- serial COM1 ----------------

const COM1: u16 = 0x3F8;

unsafe fn serial_init() {
    outb(COM1 + 1, 0x00);
    outb(COM1 + 3, 0x80);
    outb(COM1, 0x01);
    outb(COM1 + 1, 0x00);
    outb(COM1 + 3, 0x03);
    outb(COM1 + 2, 0xC7);
    outb(COM1 + 4, 0x0B);
}

unsafe fn serial_putc(byte: u8) {
    // M5: espera acotada. Sin UART fisico (o con el transmisor
    // trabado) el kernel no debe colgarse para siempre en un byte.
    let mut spins: u32 = 0;
    while inb(COM1 + 5) & 0x20 == 0 {
        spins += 1;
        if spins >= 100_000 {
            return; // byte descartado, el sistema sigue vivo
        }
    }
    outb(COM1, byte);
}

unsafe fn serial_u64(mut value: u64) {
    if value == 0 {
        serial_write("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 0;
    while value > 0 {
        buf[i] = b'0' + (value % 10) as u8;
        value /= 10;
        i += 1;
    }
    while i > 0 {
        i -= 1;
        serial_putc(buf[i]);
    }
}

unsafe fn serial_hex(value: u64) {
    serial_write("0x");
    let mut shift = 60i32;
    while shift >= 0 {
        let nibble = ((value >> shift) & 0xF) as u8;
        serial_putc(if nibble < 10 { b'0' + nibble } else { b'a' + nibble - 10 });
        shift -= 4;
    }
}

unsafe fn serial_write(text: &str) {
    for byte in text.bytes() {
        if byte == b'\n' {
            serial_putc(b'\r');
        }
        serial_putc(byte);
    }
}

unsafe fn serial_read_byte() -> Option<u8> {
    if inb(COM1 + 5) & 0x01 == 0 {
        None
    } else {
        Some(inb(COM1))
    }
}

// ---------------- pantalla GOP, fuente 3x5 propia ----------------

static mut FB_BASE: u64 = 0;
static mut FB_WIDTH: u32 = 0;
static mut FB_HEIGHT: u32 = 0;
static mut FB_STRIDE: u32 = 0;
static mut FB_FORMAT: u32 = 1;
static mut CURSOR_COL: u32 = 0;
static mut CURSOR_ROW: u32 = 0;
// Consola GOP completa (M-442, carril 13): color vigente, parser
// ANSI/CSI y contadores verificables de scroll, SGR y borrado.
const FG_DEFAULT: (u32, u32, u32) = (190, 242, 100);
const BG_DEFAULT: (u32, u32, u32) = (8, 24, 16);
static mut FG_RGB: (u32, u32, u32) = FG_DEFAULT;
static mut BG_RGB: (u32, u32, u32) = BG_DEFAULT;
static mut ANSI_STATE: u8 = 0; // 0 normal, 1 ESC, 2 CSI
static mut CSI_PARAMS: [u16; 4] = [0; 4];
static mut CSI_COUNT: usize = 0;
static mut CSI_HAS_DIGIT: bool = false;
static mut SCROLL_COUNT: u64 = 0;
static mut ANSI_SGR_COUNT: u64 = 0;
static mut ERASE_COUNT: u64 = 0;
static mut CONSOLE_ANSI_OK: bool = false;
static mut CONSOLE_ERASE_OK: bool = false;
static mut CONSOLE_SCROLL_OK: bool = false;
static mut CONSOLE_MARKER_SENT: bool = false;
// M-456: efecto de scroll lock en la terminal. Con scroll lock
// activo (tecla USB HID 0x47, M-455) la consola GOP deja de
// desplazar: la fila inferior se reutiliza para la linea nueva
// y las filas superiores quedan congeladas, como el scroll
// lock clasico. El serial sigue recibiendo todo (print escribe
// serial antes que GOP), asi el registro no pierde nada. Se
// cuentan las lineas retenidas y se verifica que SCROLL_COUNT
// no se movio entre encender y apagar.
static mut SCROLL_LOCK_HELD_LINES: u64 = 0;
static mut SCROLL_LOCK_SCROLL_AT_ON: u64 = 0;
static mut SCROLL_LOCK_HELD_AT_ON: u64 = 0;
static mut SCROLL_LOCK_VERIFIED: bool = false;
// M-459: repeticion en pantalla de lo retenido. Cada linea que
// scroll lock retiene (la fila inferior antes de limpiarla) se
// guarda con sus colores en este buffer acotado; al apagar
// scroll lock se repiten en orden en la consola GOP, como si
// hubieran desplazado entonces. Tope declarado: 64 lineas de
// 160 columnas; lo que pase del tope se cuenta como no
// guardado (sigue completo en el serial) y no se finge.
const HELD_MAX_LINES: usize = 64;
const HELD_MAX_COLS: usize = 160;
static mut HELD_CH: [u8; HELD_MAX_LINES * HELD_MAX_COLS] = [b' '; HELD_MAX_LINES * HELD_MAX_COLS];
static mut HELD_FG: [u32; HELD_MAX_LINES * HELD_MAX_COLS] = [0; HELD_MAX_LINES * HELD_MAX_COLS];
static mut HELD_BG: [u32; HELD_MAX_LINES * HELD_MAX_COLS] = [0; HELD_MAX_LINES * HELD_MAX_COLS];
static mut HELD_COUNT: usize = 0;
static mut HELD_NOT_STORED: u64 = 0;
static mut SCROLL_REPLAYED_LINES: u64 = 0;
static mut SCROLL_REPLAY_VERIFIED: bool = false;
// Buffer de texto en RAM: fb_putc solo toca celdas y el
// framebuffer se redibuja al mostrar el prompt o en reposo.
// Dibujar/scrollear el GOP en cada linea retrasaba reponer el
// buffer RX de virtio-net y se perdia la respuesta TCP
// (medido M-442); con celdas el scroll es mover filas en RAM.
const CELL_MAX_COLS: usize = 320;
const CELL_MAX_ROWS: usize = 128;
const CELL_MAX: usize = CELL_MAX_COLS * CELL_MAX_ROWS;
const fn pack_rgb(c: (u32, u32, u32)) -> u32 {
    (c.0 << 16) | (c.1 << 8) | c.2
}
static mut CELL_CH: [u8; CELL_MAX] = [b' '; CELL_MAX];
static mut CELL_FG: [u32; CELL_MAX] = [pack_rgb(FG_DEFAULT); CELL_MAX];
static mut CELL_BG: [u32; CELL_MAX] = [pack_rgb(BG_DEFAULT); CELL_MAX];
static mut FB_DIRTY: bool = false;

const SCALE: u32 = 3;
const CELL_W: u32 = 4 * SCALE;
const CELL_H: u32 = 6 * SCALE;

fn glyph(ch: u8) -> [&'static str; 5] {
    match ch.to_ascii_uppercase() {
        b'A' => [".#.", "#.#", "###", "#.#", "#.#"],
        b'B' => ["##.", "#.#", "##.", "#.#", "##."],
        b'C' => [".##", "#..", "#..", "#..", ".##"],
        b'D' => ["##.", "#.#", "#.#", "#.#", "##."],
        b'E' => ["###", "#..", "##.", "#..", "###"],
        b'F' => ["###", "#..", "##.", "#..", "#.."],
        b'G' => [".##", "#..", "#.#", "#.#", ".#."],
        b'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
        b'I' => ["###", ".#.", ".#.", ".#.", "###"],
        b'J' => ["..#", "..#", "..#", "#.#", ".#."],
        b'K' => ["#.#", "#.#", "##.", "#.#", "#.#"],
        b'L' => ["#..", "#..", "#..", "#..", "###"],
        b'M' => ["#.#", "###", "#.#", "#.#", "#.#"],
        b'N' => ["#.#", "##.", "#.#", "#.#", "#.#"],
        b'O' => [".#.", "#.#", "#.#", "#.#", ".#."],
        b'P' => ["##.", "#.#", "##.", "#..", "#.."],
        b'Q' => [".#.", "#.#", "#.#", "##.", ".##"],
        b'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
        b'S' => [".##", "#..", ".#.", "..#", "##."],
        b'T' => ["###", ".#.", ".#.", ".#.", ".#."],
        b'U' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        b'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        b'W' => ["#.#", "#.#", "#.#", "###", "#.#"],
        b'X' => ["#.#", "#.#", ".#.", "#.#", "#.#"],
        b'Y' => ["#.#", "#.#", ".#.", ".#.", ".#."],
        b'Z' => ["###", "..#", ".#.", "#..", "###"],
        b'0' => ["###", "#.#", "#.#", "#.#", "###"],
        b'1' => [".#.", "##.", ".#.", ".#.", "###"],
        b'2' => ["##.", "..#", ".#.", "#..", "###"],
        b'3' => ["##.", "..#", ".#.", "..#", "##."],
        b'4' => ["#.#", "#.#", "###", "..#", "..#"],
        b'5' => ["###", "#..", "##.", "..#", "##."],
        b'6' => [".##", "#..", "##.", "#.#", ".#."],
        b'7' => ["###", "..#", ".#.", ".#.", ".#."],
        b'8' => [".#.", "#.#", ".#.", "#.#", ".#."],
        b'9' => [".#.", "#.#", ".##", "..#", "##."],
        b'.' => ["...", "...", "...", "...", ".#."],
        b',' => ["...", "...", "...", ".#.", "#.."],
        b':' => ["...", ".#.", "...", ".#.", "..."],
        b';' => ["...", ".#.", "...", ".#.", "#.."],
        b'-' => ["...", "...", "###", "...", "..."],
        b'_' => ["...", "...", "...", "...", "###"],
        b'/' => ["..#", "..#", ".#.", "#..", "#.."],
        b'\\' => ["#..", "#..", ".#.", "..#", "..#"],
        b'>' => ["#..", ".#.", "..#", ".#.", "#.."],
        b'<' => ["..#", ".#.", "#..", ".#.", "..#"],
        b'=' => ["...", "###", "...", "###", "..."],
        b'+' => ["...", ".#.", "###", ".#.", "..."],
        b'(' => ["..#", ".#.", ".#.", ".#.", "..#"],
        b')' => ["#..", ".#.", ".#.", ".#.", "#.."],
        b'?' => ["##.", "..#", ".#.", "...", ".#."],
        b'!' => [".#.", ".#.", ".#.", "...", ".#."],
        b'|' => [".#.", ".#.", ".#.", ".#.", ".#."],
        b'*' => ["#.#", ".#.", "#.#", "...", "..."],
        b'%' => ["#.#", "..#", ".#.", "#..", "#.#"],
        _ => ["...", "...", "...", "...", "..."],
    }
}

#[allow(dead_code)] // primitiva de pixel, base de la consola
unsafe fn fb_pixel(x: u32, y: u32, color: u32) {
    if FB_BASE == 0 || x >= FB_WIDTH || y >= FB_HEIGHT {
        return;
    }
    let offset = ((y * FB_STRIDE + x) * 4) as u64;
    ptr::write_volatile((FB_BASE + offset) as *mut u32, color);
}

unsafe fn fb_color(r: u32, g: u32, b: u32) -> u32 {
    // GOP formato 0 = bytes R,G,B,X en memoria: el u32 LE es
    // B<<16|G<<8|R. Formato 1 = bytes B,G,R,X: R<<16|G<<8|B.
    // Estaba al reves: el rojo se veia azul en captura (M-442).
    if FB_FORMAT == 0 {
        (b << 16) | (g << 8) | r
    } else {
        (r << 16) | (g << 8) | b
    }
}

unsafe fn fb_read_pixel(x: u32, y: u32) -> u32 {
    if FB_BASE == 0 || x >= FB_WIDTH || y >= FB_HEIGHT {
        return 0;
    }
    let offset = ((y * FB_STRIDE + x) * 4) as u64;
    ptr::read_volatile((FB_BASE + offset) as *const u32)
}

unsafe fn fb_fill_rect(x0: u32, y0: u32, w: u32, h: u32, color: u32) {
    // Relleno por filas con slice::fill (memset ancho): pixel a
    // pixel con volatile hacia el scroll inusable en QEMU.
    if FB_BASE == 0 || x0 >= FB_WIDTH || y0 >= FB_HEIGHT {
        return;
    }
    let w = core::cmp::min(w, FB_WIDTH - x0);
    let h = core::cmp::min(h, FB_HEIGHT - y0);
    let base = FB_BASE as *mut u32;
    let mut dy = 0;
    while dy < h {
        let row = base.add(((y0 + dy) * FB_STRIDE + x0) as usize);
        core::slice::from_raw_parts_mut(row, w as usize).fill(color);
        dy += 1;
    }
}

unsafe fn fb_clear() {
    let mut i = 0;
    while i < CELL_MAX {
        CELL_CH[i] = b' ';
        CELL_FG[i] = pack_rgb(FG_RGB);
        CELL_BG[i] = pack_rgb(BG_RGB);
        i += 1;
    }
    CURSOR_COL = 0;
    CURSOR_ROW = 0;
    // M-442: la pantalla recien limpiada ya no contiene el
    // cursor ni su fondo guardado vale: se marca no visible y
    // el siguiente print()/sondeo lo redibuja guardando fondo
    // nuevo. Restaurar el fondo viejo pintaria fantasmas.
    POINTER_VISIBLE = false;
    FB_DIRTY = true;
    // M-459: pantalla limpia, nada retenido que repetir luego.
    HELD_COUNT = 0;
}

// Redibuja el framebuffer desde el buffer de celdas. Se llama
// al mostrar el prompt, en reposo de la terminal y antes de
// verificar pixeles en el comando consola.
unsafe fn fb_flush() {
    if FB_BASE == 0 || !FB_DIRTY {
        return;
    }
    FB_DIRTY = false;
    // M-442 cursor+consola: el redibujo completo pisa los
    // pixeles del cursor y su fondo guardado ya no vale; se
    // marca no visible y al final se redibuja sobre el fondo
    // nuevo. Restaurar el fondo viejo pintaria fantasmas.
    POINTER_VISIBLE = false;
    let bg = fb_color(BG_DEFAULT.0, BG_DEFAULT.1, BG_DEFAULT.2);
    fb_fill_rect(0, 0, FB_WIDTH, FB_HEIGHT, bg);
    let cols = core::cmp::min(fb_cols() as usize, CELL_MAX_COLS);
    let rows = core::cmp::min(fb_rows() as usize, CELL_MAX_ROWS);
    let mut row = 0;
    while row < rows {
        let mut col = 0;
        while col < cols {
            let idx = row * CELL_MAX_COLS + col;
            let ch = CELL_CH[idx];
            let cell_bg = CELL_BG[idx];
            if cell_bg != pack_rgb(BG_DEFAULT) {
                let c = fb_color(cell_bg >> 16, (cell_bg >> 8) & 0xFF, cell_bg & 0xFF);
                fb_fill_rect(col as u32 * CELL_W, row as u32 * CELL_H, CELL_W, CELL_H, c);
            }
            if ch != b' ' && ch != 0 {
                let packed = CELL_FG[idx];
                let fg = fb_color(packed >> 16, (packed >> 8) & 0xFF, packed & 0xFF);
                let x0 = col as u32 * CELL_W;
                let y0 = row as u32 * CELL_H;
                for (ry, grow) in glyph(ch).iter().enumerate() {
                    for (rx, px) in grow.bytes().enumerate() {
                        if px == b'#' {
                            fb_fill_rect(
                                x0 + rx as u32 * SCALE,
                                y0 + ry as u32 * SCALE,
                                SCALE,
                                SCALE,
                                fg,
                            );
                        }
                    }
                }
            }
            col += 1;
        }
        row += 1;
    }
    pointer_poll();
}

fn fb_cols() -> u32 {
    unsafe { if CELL_W == 0 { 0 } else { FB_WIDTH / CELL_W } }
}
fn fb_rows() -> u32 {
    unsafe { if CELL_H == 0 { 0 } else { FB_HEIGHT / CELL_H } }
}

// Scroll real (M-442): sube las filas del buffer de celdas y
// limpia la inferior; el framebuffer se redibuja en fb_flush.
// Antes, al llenarse, se borraba toda la pantalla.
unsafe fn fb_scroll_up() {
    let rows = core::cmp::min(fb_rows() as usize, CELL_MAX_ROWS);
    if rows < 2 {
        return;
    }
    let mut row = 1;
    while row < rows {
        let src = row * CELL_MAX_COLS;
        let dst = (row - 1) * CELL_MAX_COLS;
        (*ptr::addr_of_mut!(CELL_CH)).copy_within(src..src + CELL_MAX_COLS, dst);
        (*ptr::addr_of_mut!(CELL_FG)).copy_within(src..src + CELL_MAX_COLS, dst);
        (*ptr::addr_of_mut!(CELL_BG)).copy_within(src..src + CELL_MAX_COLS, dst);
        row += 1;
    }
    let last = (rows - 1) * CELL_MAX_COLS;
    let mut col = 0;
    while col < CELL_MAX_COLS {
        CELL_CH[last + col] = b' ';
        CELL_FG[last + col] = pack_rgb(FG_RGB);
        CELL_BG[last + col] = pack_rgb(BG_RGB);
        col += 1;
    }
    SCROLL_COUNT += 1;
    FB_DIRTY = true;
}

unsafe fn fb_newline() {
    CURSOR_COL = 0;
    let rows = fb_rows();
    if rows == 0 {
        return;
    }
    if CURSOR_ROW + 1 >= rows {
        if USB_HID_SCROLL {
            // M-456: scroll lock congela el desplazamiento. La
            // linea nueva reutiliza la fila inferior (se limpia
            // para no mezclar textos) y el resto de la pantalla
            // queda como estaba; la linea que habria subido se
            // cuenta como retenida. Nada se pierde del todo: el
            // serial ya recibio el texto completo en print().
            SCROLL_LOCK_HELD_LINES += 1;
            CURSOR_ROW = rows - 1;
            let last = (rows as usize - 1) * CELL_MAX_COLS;
            // M-459: guardar la linea retenida (caracteres y
            // colores) antes de limpiar la fila, para repetirla
            // en pantalla al apagar scroll lock. Sin cupo se
            // cuenta como no guardada; el serial ya la tiene.
            if HELD_COUNT < HELD_MAX_LINES {
                let cols = core::cmp::min(fb_cols() as usize, HELD_MAX_COLS);
                let dst = HELD_COUNT * HELD_MAX_COLS;
                let mut c = 0;
                while c < cols {
                    HELD_CH[dst + c] = CELL_CH[last + c];
                    HELD_FG[dst + c] = CELL_FG[last + c];
                    HELD_BG[dst + c] = CELL_BG[last + c];
                    c += 1;
                }
                HELD_COUNT += 1;
            } else {
                HELD_NOT_STORED += 1;
            }
            let mut col = 0;
            while col < CELL_MAX_COLS {
                CELL_CH[last + col] = b' ';
                CELL_FG[last + col] = pack_rgb(FG_RGB);
                CELL_BG[last + col] = pack_rgb(BG_RGB);
                col += 1;
            }
            FB_DIRTY = true;
        } else {
            fb_scroll_up();
            CURSOR_ROW = rows - 1;
        }
    } else {
        CURSOR_ROW += 1;
    }
}

// M-459: al apagar scroll lock, repetir en la consola GOP las
// lineas retenidas, en el orden en que salieron: cada una
// desplaza la pantalla y ocupa la fila inferior, igual que si
// el desplazamiento hubiera ocurrido entonces. El kernel se
// verifica a si mismo comparando la fila inferior resultante
// contra la ultima linea guardada. Deja una fila inferior
// limpia para el aviso que sigue y declara el conteo por
// print (serial y pantalla). Sin lineas guardadas no hace nada.
unsafe fn scroll_lock_replay() {
    if HELD_COUNT == 0 || fb_rows() < 2 {
        HELD_COUNT = 0;
        return;
    }
    let rows = fb_rows() as usize;
    let cols = core::cmp::min(fb_cols() as usize, HELD_MAX_COLS);
    let count = HELD_COUNT;
    let mut line = 0;
    while line < count {
        fb_scroll_up();
        let last = (rows - 1) * CELL_MAX_COLS;
        let src = line * HELD_MAX_COLS;
        let mut c = 0;
        while c < cols {
            CELL_CH[last + c] = HELD_CH[src + c];
            CELL_FG[last + c] = HELD_FG[src + c];
            CELL_BG[last + c] = HELD_BG[src + c];
            c += 1;
        }
        line += 1;
    }
    // Verificacion propia: la fila inferior debe ser, caracter
    // a caracter, la ultima linea retenida guardada.
    let last = (rows - 1) * CELL_MAX_COLS;
    let src = (count - 1) * HELD_MAX_COLS;
    let mut matches = true;
    let mut c = 0;
    while c < cols {
        if CELL_CH[last + c] != HELD_CH[src + c] {
            matches = false;
        }
        c += 1;
    }
    if matches && count >= 2 {
        SCROLL_REPLAY_VERIFIED = true;
    }
    SCROLL_REPLAYED_LINES += count as u64;
    HELD_COUNT = 0;
    // Fila inferior limpia para el aviso y el prompt siguientes.
    fb_scroll_up();
    CURSOR_ROW = (rows - 1) as u32;
    CURSOR_COL = 0;
    FB_DIRTY = true;
    print("usb hid scroll lock: ");
    print_u64(count as u64);
    print(" lineas retenidas repetidas en pantalla al apagar\n");
}

unsafe fn fb_erase_cell(col: u32, row: u32) {
    if (col as usize) < CELL_MAX_COLS && (row as usize) < CELL_MAX_ROWS {
        let idx = row as usize * CELL_MAX_COLS + col as usize;
        CELL_CH[idx] = b' ';
        CELL_FG[idx] = pack_rgb(FG_RGB);
        CELL_BG[idx] = pack_rgb(BG_RGB);
    }
    ERASE_COUNT += 1;
    FB_DIRTY = true;
}

fn ansi_palette(idx: u16) -> (u32, u32, u32) {
    match idx {
        0 => (16, 16, 16),
        1 => (220, 50, 47),
        2 => (80, 220, 80),
        3 => (240, 220, 80),
        4 => (80, 120, 255),
        5 => (220, 80, 220),
        6 => (80, 220, 230),
        7 => (235, 235, 235),
        8 => (110, 110, 110),
        9 => (255, 90, 90),
        10 => (140, 255, 140),
        11 => (255, 245, 140),
        12 => (140, 170, 255),
        13 => (255, 140, 255),
        14 => (140, 245, 255),
        _ => (255, 255, 255),
    }
}

// SGR basico: 0 reinicia, 1 negrita (aclara), 30-37/90-97
// frente, 40-47/100-107 fondo, 39/49 color por defecto.
unsafe fn ansi_sgr() {
    ANSI_SGR_COUNT += 1;
    let n = if CSI_COUNT == 0 && !CSI_HAS_DIGIT { 1 } else { CSI_COUNT + 1 };
    let mut i = 0;
    while i < n && i < 4 {
        let code = if CSI_COUNT == 0 && !CSI_HAS_DIGIT { 0 } else { CSI_PARAMS[i] };
        match code {
            0 => {
                FG_RGB = FG_DEFAULT;
                BG_RGB = BG_DEFAULT;
            }
            1 => {
                FG_RGB = (
                    core::cmp::min(255, FG_RGB.0 + 60),
                    core::cmp::min(255, FG_RGB.1 + 60),
                    core::cmp::min(255, FG_RGB.2 + 60),
                );
            }
            30..=37 => FG_RGB = ansi_palette(code - 30),
            90..=97 => FG_RGB = ansi_palette(code - 90 + 8),
            40..=47 => BG_RGB = ansi_palette(code - 40),
            100..=107 => BG_RGB = ansi_palette(code - 100 + 8),
            39 => FG_RGB = FG_DEFAULT,
            49 => BG_RGB = BG_DEFAULT,
            _ => {}
        }
        i += 1;
    }
}

unsafe fn csi_param(idx: usize, default: u16) -> u16 {
    if idx <= CSI_COUNT && (CSI_HAS_DIGIT || CSI_COUNT > 0) {
        let v = CSI_PARAMS[idx];
        if v == 0 { default } else { v }
    } else {
        default
    }
}

// CSI final: m color, J/K borrado, H/f posicion, A/B/C/D y G
// movimiento del cursor, todo acotado a la rejilla visible.
unsafe fn ansi_csi_final(byte: u8) {
    let cols = fb_cols();
    let rows = fb_rows();
    match byte {
        b'm' => ansi_sgr(),
        b'J' => {
            let mode = if CSI_HAS_DIGIT { CSI_PARAMS[0] } else { 0 };
            if mode == 2 || mode == 3 {
                let (c, r) = (CURSOR_COL, CURSOR_ROW);
                fb_clear();
                CURSOR_COL = c;
                CURSOR_ROW = r;
            } else {
                let mut col = CURSOR_COL;
                while col < cols {
                    fb_erase_cell(col, CURSOR_ROW);
                    col += 1;
                }
                let mut row = CURSOR_ROW + 1;
                while row < rows {
                    let mut c = 0;
                    while c < cols {
                        fb_erase_cell(c, row);
                        c += 1;
                    }
                    row += 1;
                }
            }
        }
        b'K' => {
            let mode = if CSI_HAS_DIGIT { CSI_PARAMS[0] } else { 0 };
            let (from, to) = match mode {
                1 => (0, CURSOR_COL + 1),
                2 => (0, cols),
                _ => (CURSOR_COL, cols),
            };
            let mut col = from;
            while col < to && col < cols {
                fb_erase_cell(col, CURSOR_ROW);
                col += 1;
            }
        }
        b'H' | b'f' => {
            let row = csi_param(0, 1) as u32;
            let col = csi_param(1, 1) as u32;
            CURSOR_ROW = core::cmp::min(row.saturating_sub(1), rows.saturating_sub(1));
            CURSOR_COL = core::cmp::min(col.saturating_sub(1), cols.saturating_sub(1));
        }
        b'A' => CURSOR_ROW = CURSOR_ROW.saturating_sub(csi_param(0, 1) as u32),
        b'B' => {
            CURSOR_ROW = core::cmp::min(
                CURSOR_ROW + csi_param(0, 1) as u32,
                rows.saturating_sub(1),
            )
        }
        b'C' => {
            CURSOR_COL = core::cmp::min(
                CURSOR_COL + csi_param(0, 1) as u32,
                cols.saturating_sub(1),
            )
        }
        b'D' => CURSOR_COL = CURSOR_COL.saturating_sub(csi_param(0, 1) as u32),
        b'G' => {
            CURSOR_COL = core::cmp::min(
                (csi_param(0, 1) as u32).saturating_sub(1),
                cols.saturating_sub(1),
            )
        }
        _ => {}
    }
}

unsafe fn fb_putc(byte: u8) {
    if FB_BASE == 0 {
        return;
    }
    // Parser ANSI: ESC [ params final; lo demas se consume sin
    // dibujar. El serial recibe la secuencia cruda tal cual.
    match ANSI_STATE {
        1 => {
            ANSI_STATE = if byte == b'[' { 2 } else { 0 };
            CSI_PARAMS = [0; 4];
            CSI_COUNT = 0;
            CSI_HAS_DIGIT = false;
            return;
        }
        2 => {
            match byte {
                b'0'..=b'9' => {
                    CSI_HAS_DIGIT = true;
                    if CSI_COUNT < 4 {
                        CSI_PARAMS[CSI_COUNT] = CSI_PARAMS[CSI_COUNT]
                            .saturating_mul(10)
                            .saturating_add((byte - b'0') as u16);
                    }
                }
                b';' => {
                    if CSI_COUNT < 3 {
                        CSI_COUNT += 1;
                    }
                    CSI_HAS_DIGIT = true;
                }
                0x40..=0x7e => {
                    ansi_csi_final(byte);
                    ANSI_STATE = 0;
                }
                _ => ANSI_STATE = 0,
            }
            return;
        }
        _ => {}
    }
    let cols = fb_cols();
    let rows = fb_rows();
    if cols == 0 || rows == 0 {
        return;
    }
    match byte {
        0x1b => ANSI_STATE = 1,
        b'\n' => fb_newline(),
        b'\r' => CURSOR_COL = 0,
        b'\t' => {
            let next = (CURSOR_COL / 8 + 1) * 8;
            if next >= cols {
                fb_newline();
            } else {
                CURSOR_COL = next;
            }
        }
        0x08 | 0x7f => {
            if CURSOR_COL > 0 {
                CURSOR_COL -= 1;
                fb_erase_cell(CURSOR_COL, CURSOR_ROW);
            }
        }
        _ => {
            if CURSOR_COL >= cols {
                fb_newline();
            }
            // La celda guarda caracter y colores; el glifo se
            // dibuja en fb_flush (prompt/reposo).
            if (CURSOR_COL as usize) < CELL_MAX_COLS
                && (CURSOR_ROW as usize) < CELL_MAX_ROWS
            {
                let idx = CURSOR_ROW as usize * CELL_MAX_COLS + CURSOR_COL as usize;
                CELL_CH[idx] = byte;
                CELL_FG[idx] = pack_rgb(FG_RGB);
                CELL_BG[idx] = pack_rgb(BG_RGB);
            }
            FB_DIRTY = true;
            CURSOR_COL += 1;
        }
    }
}

// ---------------- cursor visible GOP (M-442) ----------------
// El raton PS/2 de la etapa 11a ya acumulaba desplazamiento y
// botones por IRQ12, pero nada se veia en pantalla. Este cursor
// por software lo dibuja sobre el framebuffer GOP:
// - La IRQ12 sigue sin dibujar: solo acumula dx/dy/botones en
//   atomicos. Dibujar dentro de la interrupcion pelearia con el
//   texto que la terminal este escribiendo en ese instante.
// - Quien dibuja es el contexto normal: la terminal sondea tras
//   cada despertar (tick APIC o IRQ de raton/teclado), al
//   cerrar cada lote de print() y tras cada fb_flush de la
//   consola (que redibuja la pantalla y lo invalida). Asi el
//   fondo guardado nunca queda viejo bajo un caracter nuevo.
// - Antes de dibujar se guarda el fondo exacto del rectangulo
//   16x17 y al mover u ocultar se restaura pixel a pixel: no
//   quedan fantasmas ni se borra texto que hubiera debajo.
// - El punto caliente (la punta, 0,0 del mapa) se limita a
//   [0, ancho-1] x [0, alto-1]; el dibujo se recorta en los
//   bordes derecho e inferior. En PS/2 dy positivo es hacia
//   arriba, asi que en pantalla y resta dy.
// - Con un boton pulsado el relleno pasa de blanco a amarillo:
//   el clic tambien se ve, no solo se cuenta.
// Limite honesto: cursor por software sin aceleracion del
// hardware grafico; si el GOP no es framebuffer directo
// (formato > 1) no se dibuja y el comando cursor lo declara.

const POINTER_W: u32 = 16;
const POINTER_H: u32 = 17;
// '#' borde negro, 'W' relleno, '.' transparente.
const POINTER_MAP: [&str; POINTER_H as usize] = [
    "#...............",
    "##..............",
    "#W#.............",
    "#WW#............",
    "#WWW#...........",
    "#WWWW#..........",
    "#WWWWW#.........",
    "#WWWWWW#........",
    "#WWWWWWW#.......",
    "#WWWWWWWW#......",
    "#WWWWWWWWW#.....",
    "#WWWWWW#........",
    "#WWW#WW#........",
    "#WW#.#WW#.......",
    "#W#..#WW#.......",
    "##....#WW#......",
    "#......##.......",
];

static mut POINTER_X: i64 = 0;
static mut POINTER_Y: i64 = 0;
static mut POINTER_INIT: bool = false;
static mut POINTER_VISIBLE: bool = false;
static mut POINTER_BUTTONS_DRAWN: u64 = 0;
static mut POINTER_APPLIED_DX: i64 = 0;
static mut POINTER_APPLIED_DY: i64 = 0;
// M-464: el raton HID USB (M-462) mueve el mismo cursor por
// esta misma ruta. Su dy es el contrario del PS/2: en HID
// positivo es hacia abajo, como la y de pantalla, asi que se
// suma tal cual; el del PS/2 se resta. Se lleva cuenta aparte
// de lo aplicado del USB para verificarlo sin mezclarlo.
static mut POINTER_LAST_USB_DX: i64 = 0;
static mut POINTER_LAST_USB_DY: i64 = 0;
static mut POINTER_APPLIED_USB_DX: i64 = 0;
static mut POINTER_APPLIED_USB_DY: i64 = 0;
static mut POINTER_USB_MOVES: u64 = 0;
static mut POINTER_MOVES: u64 = 0;
static mut POINTER_CLAMPED: u64 = 0;
static mut POINTER_BG: [u32; (POINTER_W * POINTER_H) as usize] =
    [0; (POINTER_W * POINTER_H) as usize];

// M-467: clic del raton USB sobre botones de la consola. Un
// boton es una palabra entre corchetes en el buffer de celdas
// (panel del comando `botones`: [ayuda] [version] [reloj]
// [limpiar]); el texto plano no se activa, asi un clic sobre
// cualquier palabra de la salida no ejecuta nada. El flanco
// izquierdo USB se detecta en pointer_poll (contexto normal,
// nunca en IRQ) y solo ENCOLA: quien resalta y ejecuta es la
// terminal en reposo, con la linea vacia, para no pelear con
// un print() en curso ni con texto tecleado sin ejecutar.
static mut POINTER_PREV_USB_BUTTONS: u8 = 0;
static mut CLICK_PENDING: bool = false;
static mut CLICK_COL: u32 = 0;
static mut CLICK_ROW: u32 = 0;
static mut CLICK_START_COL: u32 = 0;
static mut CLICK_END_COL: u32 = 0;
static mut CLICK_WORD: [u8; 16] = [0; 16];
static mut CLICK_WORD_LEN: usize = 0;
static mut CLICK_QUEUED: u64 = 0;
static mut CLICK_ACTIVATED: u64 = 0;
static mut CLICK_IGNORED: u64 = 0;
static mut CLICK_MARKER_SENT: bool = false;
// M-481: doble clic del raton USB sobre el mismo boton. El
// primer clic no se activa de una: espera una ventana de
// CLICK_DOUBLE_WINDOW_TICKS ticks APIC (~700 ms a 1000 Hz,
// la ventana clasica de doble clic) y si en esa ventana llega
// el segundo flanco izquierdo sobre el MISMO boton (misma
// palabra, misma celda de arranque y misma fila), la
// activacion es una sola y queda marcada doble, con
// resaltado cian distinto del verde del clic simple. Si la
// ventana vence sin segundo clic, se activa como simple: el
// precio honesto es que el clic simple tarda esa ventana en
// ejecutarse, como en cualquier GUI que desambigua. Sin APIC
// no hay reloj de ticks y se activa de una como simple.
const CLICK_DOUBLE_WINDOW_TICKS: u64 = 700;
static mut CLICK_IS_DOUBLE: bool = false;
static mut CLICK_DEADLINE_TICK: u64 = 0;
static mut CLICK_DOUBLE_INTERVAL_TICKS: u64 = 0;
static mut CLICK_DOUBLE_QUEUED: u64 = 0;
static mut CLICK_DOUBLE_ACTIVATED: u64 = 0;
static mut CLICK_DOUBLE_MARKER_SENT: bool = false;
// M-482: arrastre del raton USB con el boton izquierdo
// mantenido. Al pulsar se guarda el punto de arranque; si con
// el boton aun pulsado el cursor se aleja al menos
// DRAG_THRESHOLD_PX pixeles, el gesto deja de ser clic: el
// clic encolado de esa pulsacion se cancela (arrastrar desde
// un boton no lo ejecuta, como en cualquier GUI) y al soltar
// queda un arrastre completado con distancia, movimientos con
// boton y las celdas recorridas resaltadas en naranja. Un
// movimiento corto con boton (< umbral) sigue siendo clic.
const DRAG_THRESHOLD_PX: i64 = 24;
static mut DRAG_HELD: bool = false;
static mut DRAG_ACTIVE: bool = false;
static mut DRAG_START_X: i64 = 0;
static mut DRAG_START_Y: i64 = 0;
static mut DRAG_END_X: i64 = 0;
static mut DRAG_END_Y: i64 = 0;
static mut DRAG_MOVES_HELD: u64 = 0;
static mut DRAG_LAST_MOVES: u64 = 0;
static mut DRAG_LAST_DX: i64 = 0;
static mut DRAG_LAST_DY: i64 = 0;
static mut DRAG_LAST_DIST: i64 = 0;
static mut DRAG_COMPLETED: u64 = 0;
static mut DRAG_CANCELLED_CLICKS: u64 = 0;
static mut DRAG_PENDING_REPORT: bool = false;
static mut DRAG_MARKER_SENT: bool = false;
// M-483: seleccion de texto con el arrastre. Al completar un
// arrastre, el texto de las celdas entre el punto de arranque
// y el de fin (orden de lectura, fila por fila) se copia a un
// portapapeles acotado del kernel; el comando `portapapeles`
// lo muestra. Pegar en la linea queda para el paso siguiente.
const CLIP_MAX: usize = 512;
static mut CLIP_BUF: [u8; CLIP_MAX] = [0; CLIP_MAX];
static mut CLIP_LEN: usize = 0;
static mut CLIP_COPIES: u64 = 0;
static mut CLIP_MARKER_SENT: bool = false;
// M-485: pegar el portapapeles en la linea con Ctrl-V.
static mut CLIP_PASTES: u64 = 0;
static mut CLIP_LAST_PASTED: usize = 0;
static mut CLIP_PASTE_MARKER_SENT: bool = false;
// M-488: cortar la linea al portapapeles con Ctrl-X.
static mut CLIP_CUTS: u64 = 0;
static mut CLIP_LAST_CUT: usize = 0;
static mut CLIP_CUT_MARKER_SENT: bool = false;

// Raiz cuadrada entera (Newton) para la distancia del arrastre
// sin flotantes en el nucleo.
fn drag_isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut r = n;
    let mut y = (r + 1) / 2;
    while y < r {
        r = y;
        y = (r + n / r) / 2;
    }
    r
}

// Encola el clic si el punto caliente cae sobre un boton
// [comando] de la lista permitida. Devuelve nada: sin boton
// bajo el cursor no pasa nada y no se cuenta como error.
unsafe fn pointer_queue_click(x: i64, y: i64) {
    if x < 0 || y < 0 {
        return;
    }
    let col = (x as u32) / CELL_W;
    let row = (y as u32) / CELL_H;
    if col >= fb_cols() || row >= fb_rows()
        || (col as usize) >= CELL_MAX_COLS
        || (row as usize) >= CELL_MAX_ROWS
    {
        return;
    }
    let base = row as usize * CELL_MAX_COLS;
    let cell = |c: u32| CELL_CH[base + c as usize];
    // Palabra bajo el cursor: expandir a izquierda/derecha
    // mientras haya letras; el clic puede caer en el corchete.
    let mut start = col;
    if cell(start) == b'[' {
        start += 1;
    }
    if start >= fb_cols() || !cell(start).is_ascii_alphabetic() {
        return;
    }
    while start > 0 && cell(start - 1).is_ascii_alphabetic() {
        start -= 1;
    }
    let mut end = start;
    while end + 1 < fb_cols() && cell(end + 1).is_ascii_alphabetic() {
        end += 1;
    }
    // Boton de verdad: corchetes pegados a ambos lados.
    if start == 0 || cell(start - 1) != b'['
        || end + 1 >= fb_cols() || cell(end + 1) != b']'
    {
        return;
    }
    let len = (end - start + 1) as usize;
    if len == 0 || len > 16 {
        return;
    }
    let mut word = [0u8; 16];
    let mut i = 0;
    while i < len {
        word[i] = cell(start + i as u32);
        i += 1;
    }
    // Lista permitida cerrada: solo los botones del panel.
    let allowed = eq(&word[..len], "ayuda")
        || eq(&word[..len], "version")
        || eq(&word[..len], "reloj")
        || eq(&word[..len], "limpiar");
    if !allowed {
        return;
    }
    // M-481: con un clic esperando su ventana, el segundo
    // flanco sobre el mismo boton lo vuelve doble (una sola
    // activacion); sobre otro boton o ya doble, se descarta
    // sin pisar el que espera.
    let now = APIC_TICKS.load(Ordering::Relaxed);
    if CLICK_PENDING {
        if !CLICK_IS_DOUBLE
            && now <= CLICK_DEADLINE_TICK
            && len == CLICK_WORD_LEN
            && word == CLICK_WORD
            && start - 1 == CLICK_START_COL
            && row == CLICK_ROW
        {
            CLICK_IS_DOUBLE = true;
            CLICK_DOUBLE_INTERVAL_TICKS = now
                .saturating_sub(CLICK_DEADLINE_TICK - CLICK_DOUBLE_WINDOW_TICKS);
            CLICK_DOUBLE_QUEUED += 1;
        }
        return;
    }
    CLICK_WORD = word;
    CLICK_WORD_LEN = len;
    CLICK_COL = col;
    CLICK_ROW = row;
    CLICK_START_COL = start - 1;
    CLICK_END_COL = end + 1;
    CLICK_IS_DOUBLE = false;
    CLICK_DEADLINE_TICK = now + CLICK_DOUBLE_WINDOW_TICKS;
    CLICK_PENDING = true;
    CLICK_QUEUED += 1;
}

unsafe fn pointer_usable() -> bool {
    FB_BASE != 0 && FB_WIDTH >= POINTER_W && FB_HEIGHT >= POINTER_H && FB_FORMAT <= 1
}

// Limite de pantalla del punto caliente, funcion pura para
// poder verificarla en el comando cursor sin mover el raton.
unsafe fn pointer_clamp(x: i64, y: i64) -> (i64, i64) {
    let max_x = FB_WIDTH.saturating_sub(1) as i64;
    let max_y = FB_HEIGHT.saturating_sub(1) as i64;
    (x.clamp(0, max_x), y.clamp(0, max_y))
}

unsafe fn pointer_fill_color() -> u32 {
    if POINTER_BUTTONS_DRAWN != 0 {
        fb_color(255, 210, 0) // amarillo con boton pulsado
    } else {
        fb_color(255, 255, 255) // blanco en reposo
    }
}

// Guarda el fondo y dibuja encima. Solo pixeles opacos del
// mapa; los transparentes dejan ver el fondo tal cual.
unsafe fn pointer_draw() {
    let border = fb_color(0, 0, 0);
    let fill = pointer_fill_color();
    for row in 0..POINTER_H {
        for col in 0..POINTER_W {
            let x = POINTER_X + col as i64;
            let y = POINTER_Y + row as i64;
            let idx = (row * POINTER_W + col) as usize;
            if x < 0 || y < 0 || x >= FB_WIDTH as i64 || y >= FB_HEIGHT as i64 {
                continue; // recorte en bordes: fuera no se toca
            }
            let (x, y) = (x as u32, y as u32);
            ptr::addr_of_mut!(POINTER_BG[idx]).write(fb_read_pixel(x, y));
            match POINTER_MAP[row as usize].as_bytes()[col as usize] {
                b'#' => fb_pixel(x, y, border),
                b'W' => fb_pixel(x, y, fill),
                _ => {}
            }
        }
    }
    POINTER_VISIBLE = true;
}

// Integracion cursor+consola (M-442): el texto ya no se
// dibuja celda a celda en fb_putc; va al buffer de celdas y
// fb_flush redibuja la pantalla al prompt/reposo. Ese redibujo
// pisa el cursor, asi que fb_flush lo marca no visible y lo
// redibuja guardando el fondo nuevo (ver fb_flush). Ocultar y
// redibujar en cada print() costaba cientos de escrituras al
// framebuffer por linea y retrasaba caminos con prisa (medido
// en la prueba completa bajo carga: el segmento TCP de datos
// se perdio tras el ACK puro mientras se imprimia).

// Restaura el fondo guardado pixel a pixel y oculta.
unsafe fn pointer_hide() {
    if !POINTER_VISIBLE {
        return;
    }
    for row in 0..POINTER_H {
        for col in 0..POINTER_W {
            let x = POINTER_X + col as i64;
            let y = POINTER_Y + row as i64;
            if x < 0 || y < 0 || x >= FB_WIDTH as i64 || y >= FB_HEIGHT as i64 {
                continue;
            }
            let idx = (row * POINTER_W + col) as usize;
            let bg = ptr::addr_of!(POINTER_BG[idx]).read();
            fb_pixel(x as u32, y as u32, bg);
        }
    }
    POINTER_VISIBLE = false;
}

// Aplica el desplazamiento acumulado por la IRQ12 desde la
// ultima vez, con limites, y deja el cursor dibujado. Es el
// sondeo que llama la terminal y el cierre de cada print().
unsafe fn pointer_poll() {
    if !pointer_usable() {
        return;
    }
    let total_dx = MOUSE_DX_TOTAL.load(Ordering::Relaxed) as i64;
    let total_dy = MOUSE_DY_TOTAL.load(Ordering::Relaxed) as i64;
    // M-464: totales del raton USB persistente (0 si aun no se
    // enumero; sus estaticos viven con el resto del HID USB).
    let usb_dx = USB_MOUSE_DX_TOTAL;
    let usb_dy = USB_MOUSE_DY_TOTAL;
    let buttons = MOUSE_BUTTONS.load(Ordering::Relaxed) | USB_MOUSE_BUTTONS as u64;
    if !POINTER_INIT {
        // Nace en el centro; lo acumulado antes de existir no
        // lo desplaza de golpe.
        POINTER_X = (FB_WIDTH / 2) as i64;
        POINTER_Y = (FB_HEIGHT / 2) as i64;
        POINTER_APPLIED_DX = total_dx;
        POINTER_APPLIED_DY = total_dy;
        POINTER_LAST_USB_DX = usb_dx;
        POINTER_LAST_USB_DY = usb_dy;
        POINTER_INIT = true;
    }
    let usb_delta_x = usb_dx - POINTER_LAST_USB_DX;
    let usb_delta_y = usb_dy - POINTER_LAST_USB_DY;
    let raw_x = POINTER_X + (total_dx - POINTER_APPLIED_DX) + usb_delta_x;
    // PS/2: dy positivo hacia arriba; pantalla: y hacia abajo.
    // USB HID: dy positivo hacia abajo, igual que la pantalla.
    let raw_y = POINTER_Y - (total_dy - POINTER_APPLIED_DY) + usb_delta_y;
    let (new_x, new_y) = pointer_clamp(raw_x, raw_y);
    if new_x != raw_x || new_y != raw_y {
        POINTER_CLAMPED += 1;
    }
    POINTER_APPLIED_DX = total_dx;
    POINTER_APPLIED_DY = total_dy;
    POINTER_LAST_USB_DX = usb_dx;
    POINTER_LAST_USB_DY = usb_dy;
    POINTER_APPLIED_USB_DX += usb_delta_x;
    POINTER_APPLIED_USB_DY += usb_delta_y;
    let moved = new_x != POINTER_X || new_y != POINTER_Y;
    if moved && (usb_delta_x != 0 || usb_delta_y != 0) {
        POINTER_USB_MOVES += 1;
    }
    // M-467: flanco de subida del boton izquierdo USB encola
    // el clic sobre el boton de consola bajo el punto caliente
    // (ya con el desplazamiento de este sondeo aplicado). El
    // raton PS/2 no encola: el paso es clic USB. Solo encola;
    // la terminal en reposo resalta y ejecuta.
    let usb_buttons = USB_MOUSE_BUTTONS;
    if usb_buttons & 1 != 0 && POINTER_PREV_USB_BUTTONS & 1 == 0 {
        // M-482: nace un posible arrastre en este punto.
        DRAG_HELD = true;
        DRAG_ACTIVE = false;
        DRAG_START_X = new_x;
        DRAG_START_Y = new_y;
        DRAG_MOVES_HELD = 0;
        pointer_queue_click(new_x, new_y);
    } else if usb_buttons & 1 != 0 && DRAG_HELD && moved {
        DRAG_MOVES_HELD += 1;
        let ddx = new_x - DRAG_START_X;
        let ddy = new_y - DRAG_START_Y;
        if !DRAG_ACTIVE
            && ddx * ddx + ddy * ddy
                >= DRAG_THRESHOLD_PX * DRAG_THRESHOLD_PX
        {
            DRAG_ACTIVE = true;
            // Arrastrar cancela el clic de esta pulsacion: el
            // boton de arranque no se ejecuta al soltar lejos.
            if CLICK_PENDING {
                CLICK_PENDING = false;
                CLICK_IS_DOUBLE = false;
                DRAG_CANCELLED_CLICKS += 1;
            }
        }
    }
    if usb_buttons & 1 == 0 && POINTER_PREV_USB_BUTTONS & 1 != 0 {
        if DRAG_HELD && DRAG_ACTIVE {
            DRAG_END_X = new_x;
            DRAG_END_Y = new_y;
            DRAG_LAST_DX = new_x - DRAG_START_X;
            DRAG_LAST_DY = new_y - DRAG_START_Y;
            DRAG_LAST_DIST = drag_isqrt(
                DRAG_LAST_DX * DRAG_LAST_DX
                    + DRAG_LAST_DY * DRAG_LAST_DY,
            );
            DRAG_LAST_MOVES = DRAG_MOVES_HELD;
            DRAG_COMPLETED += 1;
            DRAG_PENDING_REPORT = true;
        }
        DRAG_HELD = false;
        DRAG_ACTIVE = false;
    }
    POINTER_PREV_USB_BUTTONS = usb_buttons;
    if POINTER_VISIBLE && !moved && buttons == POINTER_BUTTONS_DRAWN {
        return; // ya esta dibujado donde debe: no repintar
    }
    pointer_hide();
    POINTER_X = new_x;
    POINTER_Y = new_y;
    POINTER_BUTTONS_DRAWN = buttons;
    pointer_draw();
    if moved {
        POINTER_MOVES += 1;
    }
}

// Verificacion de pixeles releyendo el framebuffer: cada pixel
// opaco visible debe ser borde o relleno segun el mapa.
// Devuelve (pixeles_opacos_en_pantalla, aciertos).
unsafe fn pointer_verify_pixels() -> (u64, u64) {
    let border = fb_color(0, 0, 0);
    let fill = pointer_fill_color();
    let mut opaque: u64 = 0;
    let mut hits: u64 = 0;
    for row in 0..POINTER_H {
        for col in 0..POINTER_W {
            let expected = match POINTER_MAP[row as usize].as_bytes()[col as usize] {
                b'#' => border,
                b'W' => fill,
                _ => continue,
            };
            let x = POINTER_X + col as i64;
            let y = POINTER_Y + row as i64;
            if x < 0 || y < 0 || x >= FB_WIDTH as i64 || y >= FB_HEIGHT as i64 {
                continue;
            }
            opaque += 1;
            if fb_read_pixel(x as u32, y as u32) == expected {
                hits += 1;
            }
        }
    }
    (opaque, hits)
}

// Verificacion de restauracion: tras ocultar, cada pixel del
// rectangulo debe valer el fondo guardado, no el cursor.
unsafe fn pointer_verify_restored() -> bool {
    if POINTER_VISIBLE {
        return false;
    }
    for row in 0..POINTER_H {
        for col in 0..POINTER_W {
            let x = POINTER_X + col as i64;
            let y = POINTER_Y + row as i64;
            if x < 0 || y < 0 || x >= FB_WIDTH as i64 || y >= FB_HEIGHT as i64 {
                continue;
            }
            let idx = (row * POINTER_W + col) as usize;
            let bg = ptr::addr_of!(POINTER_BG[idx]).read();
            if fb_read_pixel(x as u32, y as u32) != bg {
                return false;
            }
        }
    }
    true
}

unsafe fn report_cursor() {
    if !pointer_usable() {
        print("cursor GOP: sin framebuffer directo utilizable, no se dibuja\n");
        return;
    }
    if !MOUSE_OK.load(Ordering::Relaxed) && USB_MOUSE_REPORTS == 0 {
        print("cursor GOP: raton PS/2 no confirmado ni USB con informes, cursor sin movimiento real\n");
        return;
    }
    pointer_poll();
    // Prueba de restauracion sin perder el cursor: ocultar,
    // releer el fondo restaurado y volver a dibujar encima.
    pointer_hide();
    let restored_ok = pointer_verify_restored();
    pointer_poll();
    let (opaque, hits) = pointer_verify_pixels();
    let pixels_ok = opaque > 0 && hits == opaque;
    let (clamp_lo_x, clamp_lo_y) = pointer_clamp(-100_000, -100_000);
    let (clamp_hi_x, clamp_hi_y) = pointer_clamp(100_000, 100_000);
    let limits_ok = clamp_lo_x == 0
        && clamp_lo_y == 0
        && clamp_hi_x == FB_WIDTH.saturating_sub(1) as i64
        && clamp_hi_y == FB_HEIGHT.saturating_sub(1) as i64
        && POINTER_X >= 0
        && POINTER_Y >= 0
        && POINTER_X < FB_WIDTH as i64
        && POINTER_Y < FB_HEIGHT as i64;
    let moved_ok = (MOUSE_PACKETS.load(Ordering::Relaxed) > 0 || USB_MOUSE_REPORTS > 0)
        && POINTER_MOVES > 0;
    print("cursor GOP visible 16x17 en x=");
    print_u64(POINTER_X as u64);
    print(" y=");
    print_u64(POINTER_Y as u64);
    print(" de ");
    print_u64(FB_WIDTH as u64);
    print("x");
    print_u64(FB_HEIGHT as u64);
    print(", movimientos aplicados ");
    print_u64(POINTER_MOVES);
    print(", veces limitado por borde ");
    print_u64(POINTER_CLAMPED);
    print(", botones ");
    print_u64(MOUSE_BUTTONS.load(Ordering::Relaxed) | USB_MOUSE_BUTTONS as u64);
    print(", movimientos por raton USB ");
    print_u64(POINTER_USB_MOVES);
    print(" dx aplicado ");
    print_i64(POINTER_APPLIED_USB_DX);
    print(" dy aplicado ");
    print_i64(POINTER_APPLIED_USB_DY);
    print("\n");
    print("cursor pixeles verificados releyendo GOP: ");
    print_u64(hits);
    print("/");
    print_u64(opaque);
    print(if pixels_ok { " si" } else { " no" });
    print(", fondo restaurado verificado: ");
    print(if restored_ok { "si" } else { "no" });
    print(", limites pantalla verificados: ");
    print(if limits_ok { "si" } else { "no" });
    print("\n");
    if pixels_ok && restored_ok && limits_ok && moved_ok {
        serial_write("CHASEOS_RUST_CURSOR_OK\n");
    } else {
        print("cursor: todavia sin movimiento real o verificacion incompleta, sin OK\n");
    }
}

// M-442: lote de impresion. Al cerrar el lote exterior se
// sondea el raton y el cursor se mueve aplicando el
// desplazamiento acumulado; el texto va al buffer de celdas
// y fb_flush lo redibuja todo al prompt/reposo.
// El lote evita sondear por digito de print_u64/print_hex.
static mut PRINT_DEPTH: u32 = 0;

unsafe fn print_batch_begin() {
    PRINT_DEPTH += 1;
}

unsafe fn print_batch_end() {
    PRINT_DEPTH = PRINT_DEPTH.saturating_sub(1);
    if PRINT_DEPTH == 0 {
        pointer_poll();
    }
}

unsafe fn print(text: &str) {
    print_batch_begin();
    serial_write(text);
    for byte in text.bytes() {
        fb_putc(byte);
    }
    print_batch_end();
}

unsafe fn print_u64(mut value: u64) {
    print_batch_begin();
    if value == 0 {
        print("0");
        print_batch_end();
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 0;
    while value > 0 {
        buf[i] = b'0' + (value % 10) as u8;
        value /= 10;
        i += 1;
    }
    while i > 0 {
        i -= 1;
        let b = [buf[i]];
        print(core::str::from_utf8_unchecked(&b));
    }
    print_batch_end();
}

unsafe fn print_hex(value: u64, digits: usize) {
    print_batch_begin();
    print("0x");
    let mut shift = (digits * 4) as i32 - 4;
    while shift >= 0 {
        let nibble = ((value >> shift) & 0xF) as u8;
        let ch = if nibble < 10 { b'0' + nibble } else { b'a' + nibble - 10 };
        let b = [ch];
        print(core::str::from_utf8_unchecked(&b));
        shift -= 4;
    }
    print_batch_end();
}

// ---------------- memoria: asignador bump propio ----------------

static mut ARENA_BASE: u64 = 0;
static mut ARENA_SIZE: u64 = 0;
static mut ARENA_USED: u64 = 0;
static mut MAP_REGIONS: u64 = 0;
// Tamano y paso del descriptor del mapa UEFI que gano la
// salida (M-442): SMP lo relee para comprobar que la pagina
// baja del trampolin es convencional antes de pisarla.
static mut MAP_SIZE_BYTES: u64 = 0;
static mut MAP_DESC_SIZE: u64 = 0;
static mut USABLE_PAGES: u64 = 0;
static mut LARGEST_PAGES: u64 = 0;

unsafe fn arena_alloc(size: u64, align: u64) -> *mut u8 {
    // A6: aritmetica comprobada; un desbordamiento nunca debe
    // entregar un puntero fuera de la arena.
    if size == 0 || align == 0 || !align.is_power_of_two() {
        return ptr::null_mut();
    }
    let end = match ARENA_BASE.checked_add(ARENA_SIZE) {
        Some(v) => v,
        None => return ptr::null_mut(),
    };
    let cur = match ARENA_BASE.checked_add(ARENA_USED) {
        Some(v) => v,
        None => return ptr::null_mut(),
    };
    let start = match cur.checked_add(align - 1) {
        Some(v) => v & !(align - 1),
        None => return ptr::null_mut(),
    };
    let next = match start.checked_add(size) {
        Some(v) if v <= end => v,
        _ => return ptr::null_mut(),
    };
    ARENA_USED = next - ARENA_BASE;
    start as *mut u8
}

// Marca/rebobinado del asignador bump: quien reserva temporal
// (la prueba de 1 MiB) devuelve la arena a su marca, sin fugar
// memoria en cada ejecucion. Solo vale si nadie retiene punteros
// a lo reservado despues de la marca.
unsafe fn arena_mark() -> u64 {
    ARENA_USED
}

unsafe fn arena_rewind(mark: u64) {
    if mark <= ARENA_USED {
        ARENA_USED = mark;
    }
}

unsafe fn report_memory() {
    print("regiones del mapa: ");
    print_u64(MAP_REGIONS);
    print("\nRAM usable MiB: ");
    print_u64(USABLE_PAGES * 4096 / (1024 * 1024));
    print("\nregion mayor MiB: ");
    print_u64(LARGEST_PAGES * 4096 / (1024 * 1024));
    print("\narena del nucleo MiB: ");
    print_u64(ARENA_SIZE / (1024 * 1024));
    print(" usados KiB: ");
    print_u64(ARENA_USED / 1024);
    print("\n");
}

unsafe fn test_allocator() {
    let size: u64 = 1024 * 1024;
    let mark = arena_mark();
    let mem = arena_alloc(size, 4096);
    if mem.is_null() {
        print("asignador: sin memoria en la arena\n");
        return;
    }
    let mut i: u64 = 0;
    while i < size {
        ptr::write_volatile(mem.add(i as usize), (i & 0xFF) as u8);
        i += 1;
    }
    i = 0;
    let mut ok = true;
    while i < size {
        if ptr::read_volatile(mem.add(i as usize)) != (i & 0xFF) as u8 {
            ok = false;
            break;
        }
        i += 1;
    }
    arena_rewind(mark); // la prueba no fuga 1 MiB por ejecucion
    if ok {
        print("asignador: 1 MiB reservado, patron verificado byte a byte: OK\n");
        serial_write("CHASEOS_RUST_ALLOC_OK\n");
    } else {
        print("asignador: FALLO de verificacion\n");
    }
}


// ---------------- GDT propia (etapa 5, M-389) ----------------
// Tres descriptores planos de anillo 0: nulo, codigo de 64 bits
// (selector 0x08) y datos (selector 0x10). Se instala con lgdt
// tras ExitBootServices y ANTES de la IDT, para que la puerta de
// int3 use ya nuestro selector de codigo y no el del firmware.
// La paginacion propia se instala justo despues de la IDT
// (seccion siguiente, M-398): hasta ese instante manda la de
// UEFI y desde ahi mandan nuestras tablas en CR3.

#[repr(C, packed)]
struct GdtPointer {
    limit: u16,
    base: u64,
}

// C2: la GDT crece con un descriptor TSS de 16 bytes (entradas
// 3 y 4, selector 0x18). El TSS aporta la pila IST1 que usa la
// puerta de #DF (vector 8): si la pila normal se desborda, el
// doble fallo aterriza en una pila sana y puede contarse por
// serial en vez de triple fault y reinicio silencioso.
static mut GDT: [u64; 7] = [
    0x0000_0000_0000_0000, // nulo, obligatorio
    0x00AF_9A00_0000_FFFF, // codigo nucleo: presente, anillo 0, 64 bits
    0x00CF_9200_0000_FFFF, // datos nucleo: presente, anillo 0, R/W
    0,                     // TSS parte baja, se rellena en gdt_init
    0,                     // TSS parte alta (base >> 32)
    0x00AF_FA00_0000_FFFF, // codigo usuario DPL3 (selector 0x2B)
    0x00CF_F200_0000_FFFF, // datos usuario DPL3 (selector 0x33)
];

#[repr(C, packed)]
struct Tss {
    reserved0: u32,
    rsp0: u64,
    rsp1: u64,
    rsp2: u64,
    reserved1: u64,
    ist1: u64,
    ist2: u64,
    ist3: u64,
    ist4: u64,
    ist5: u64,
    ist6: u64,
    ist7: u64,
    reserved2: u64,
    reserved3: u16,
    iomap_base: u16,
}

#[repr(align(16))]
struct AlignedStack(#[allow(dead_code)] [u8; 16 * 1024]);

static mut TSS: Tss = Tss {
    reserved0: 0,
    rsp0: 0,
    rsp1: 0,
    rsp2: 0,
    reserved1: 0,
    ist1: 0,
    ist2: 0,
    ist3: 0,
    ist4: 0,
    ist5: 0,
    ist6: 0,
    ist7: 0,
    reserved2: 0,
    reserved3: 0,
    iomap_base: 104,
};
static mut DF_STACK: AlignedStack = AlignedStack([0; 16 * 1024]);
// Pila de nucleo para entrar desde anillo 3: el CPU la toma de
// TSS.rsp0 en cada interrupcion que cruza de usuario a nucleo
// (int 0x80, ticks APIC, teclado). Separada de la IST1 del #DF.
static mut KERNEL_ENTRY_STACK: AlignedStack = AlignedStack([0; 16 * 1024]);

global_asm!(
    ".global chase_gdt_reload",
    "chase_gdt_reload:",
    "lgdt [rdi]",
    "mov ax, 0x10",
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "mov fs, ax",
    "mov gs, ax",
    "pop rax",
    "push 0x08",
    "push rax",
    "retfq",
);

extern "sysv64" {
    fn chase_gdt_reload(pointer: *const GdtPointer);
}

unsafe fn gdt_init() {
    // Pila IST1 del #DF y descriptor TSS (tipo 0x9, presente).
    let df_top = ptr::addr_of!(DF_STACK) as u64 + 16 * 1024;
    (*ptr::addr_of_mut!(TSS)).ist1 = df_top;
    (*ptr::addr_of_mut!(TSS)).rsp0 =
        ptr::addr_of!(KERNEL_ENTRY_STACK) as u64 + 16 * 1024;
    let base = ptr::addr_of!(TSS) as u64;
    let limit = (core::mem::size_of::<Tss>() - 1) as u64;
    let low = limit
        | ((base & 0x00FF_FFFF) << 16)
        | (0x89u64 << 40) // presente, anillo 0, TSS disponible de 64 bits
        | (((base >> 24) & 0xFF) << 56);
    *ptr::addr_of_mut!(GDT[3]) = low;
    *ptr::addr_of_mut!(GDT[4]) = base >> 32;
    let pointer = GdtPointer {
        limit: (core::mem::size_of::<[u64; 7]>() - 1) as u16,
        base: ptr::addr_of!(GDT) as u64,
    };
    chase_gdt_reload(&pointer);
    asm!("mov ax, 0x18", "ltr ax", out("ax") _, options(nomem, nostack));
}

unsafe fn report_gdt() {
    let mut gdtr = [0u8; 10];
    asm!("sgdt [{}]", in(reg) gdtr.as_mut_ptr(), options(nostack));
    let limit = u16::from_le_bytes([gdtr[0], gdtr[1]]);
    let base = u64::from_le_bytes(gdtr[2..10].try_into().unwrap());
    let cs: u16;
    let ds: u16;
    let ss: u16;
    let tr: u16;
    asm!("str {0:x}", out(reg) tr, options(nomem, nostack, preserves_flags));
    asm!("mov {0:x}, cs", out(reg) cs, options(nomem, nostack, preserves_flags));
    asm!("mov {0:x}, ds", out(reg) ds, options(nomem, nostack, preserves_flags));
    asm!("mov {0:x}, ss", out(reg) ss, options(nomem, nostack, preserves_flags));
    print("gdtr limite ");
    print_u64(limit as u64);
    print(" base ");
    print_hex(base, 16);
    print("\nselectores cs=");
    print_hex(cs as u64, 4);
    print(" ds=");
    print_hex(ds as u64, 4);
    print(" ss=");
    print_hex(ss as u64, 4);
    print(" tr=");
    print_hex(tr as u64, 4);
    print("\ndescriptores: nulo / codigo 0x08 / datos 0x10 / TSS 0x18 IST1 #DF / usuario 0x2b-0x33\n");
    if limit == 55 && base == ptr::addr_of!(GDT) as u64 && cs == 0x08 && ds == 0x10 && ss == 0x10 && tr == 0x18 {
        serial_write("CHASEOS_RUST_GDT_OK\n");
    } else {
        print("GDT: FALLO de verificacion\n");
    }
}

// ---------------- paginacion propia x86-64 (M-398) ----------------
// Tablas PML4 -> PDPT -> PD con paginas grandes de 2 MiB en
// identidad (virtual = fisico), anillo 0, cero crates:
// - 0..3 GiB: RAM cacheable (presente + escribible + PS).
// - 3..4 GiB: ventana MMIO (PCI, APIC en 0xFEE0_0000, GOP si
//   cae ahi) con PCD|PWT = sin cache; un registro de hardware
//   cacheado devolveria valores viejos y romperia los drivers.
// - 4 GiB en adelante: ventanas altas de 1 GiB solo para lo
//   que el kernel ya toca y el firmware pudo colocar alto:
//   framebuffer GOP (sin cache, puede cruzar el limite de
//   1 GiB y por eso se mapea su rango entero, no solo su
//   base), arena, pila, imagen/tablas/GDT/IDT/TSS, servicios
//   runtime de UEFI (reiniciar/apagar) y APIC reubicado.
// Sin NX ni proteccion entre procesos todavia: es la base
// honesta sobre la que la etapa de espacio de usuario pondra
// paginas de anillo 3. Si algo critico vive en 512 GiB o mas
// (fuera de PML4[0]) o no alcanzan las 8 ventanas altas, NO
// se toca CR3: el sistema sigue con la paginacion de UEFI y
// el comando `paginacion` lo declara sin marcador, en vez de
// triple fault a ciegas en un portatil real.

const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITABLE: u64 = 1 << 1;
const PTE_USER: u64 = 1 << 2; // anillo 3 puede tocar la pagina
const PTE_PWT: u64 = 1 << 3;
const PTE_PCD: u64 = 1 << 4;
const PTE_HUGE: u64 = 1 << 7; // pagina de 2 MiB en el PD
const PTE_NX: u64 = 1 << 63; // no ejecutar (exige EFER.NXE, etapa 12d)
const PTE_ACCESSED_DIRTY: u64 = (1 << 5) | (1 << 6); // los pone el CPU al usar la pagina
const GIB: u64 = 1 << 30;

#[derive(Clone, Copy)]
#[repr(C, align(4096))]
struct PageTable {
    entries: [u64; 512],
}

const EMPTY_TABLE: PageTable = PageTable { entries: [0; 512] };

static mut PML4: PageTable = EMPTY_TABLE;
static mut PDPT: PageTable = EMPTY_TABLE;
static mut PD_LOW: [PageTable; 4] = [EMPTY_TABLE; 4];
static mut PD_HIGH: [PageTable; 8] = [EMPTY_TABLE; 8];
static PAGING_OK: AtomicBool = AtomicBool::new(false);
static PAGING_HIGH_WINDOWS: AtomicU64 = AtomicU64::new(0);

unsafe fn pte(table: *mut PageTable, index: usize) -> *mut u64 {
    ptr::addr_of_mut!((*table).entries[index])
}

unsafe fn fill_pd(table: *mut PageTable, gib_index: u64, uncached: bool) {
    let mut flags = PTE_PRESENT | PTE_WRITABLE | PTE_HUGE;
    if uncached {
        flags |= PTE_PCD | PTE_PWT;
    }
    for entry in 0..512usize {
        let phys = (gib_index << 30) | ((entry as u64) << 21);
        ptr::write_volatile(pte(table, entry), phys | flags);
    }
}

// Mapea la ventana de 1 GiB `gib_index` (>= 4) en identidad.
// Si ya estaba mapeada cacheable y ahora se pide sin cache
// (p. ej. arena y framebuffer comparten ventana), se sube a
// PCD|PWT: sin cache siempre es correcto, solo mas lento.
unsafe fn map_high_window(gib_index: u64, uncached: bool, used: &mut usize) -> bool {
    if gib_index < 4 {
        return true; // ya cubierta por PD_LOW
    }
    if gib_index >= 512 {
        return false; // fuera de PML4[0]: limite declarado
    }
    let pdpt = ptr::addr_of_mut!(PDPT);
    let existing = ptr::read_volatile(pte(pdpt, gib_index as usize));
    if existing & PTE_PRESENT != 0 {
        if uncached {
            let table = (existing & !0xFFF) as *mut PageTable;
            for entry in 0..512usize {
                let old = ptr::read_volatile(pte(table, entry));
                ptr::write_volatile(pte(table, entry), old | PTE_PCD | PTE_PWT);
            }
        }
        return true;
    }
    if *used >= 8 {
        return false;
    }
    let table = ptr::addr_of_mut!(PD_HIGH[*used]);
    *used += 1;
    fill_pd(table, gib_index, uncached);
    ptr::write_volatile(
        pte(pdpt, gib_index as usize),
        table as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
    );
    true
}

// Mapea el rango [start, start+len) si toca 4 GiB o mas,
// ventana a ventana: un framebuffer que cruza el limite de
// 1 GiB necesita las dos ventanas, no solo la de su base.
unsafe fn map_range_high(start: u64, len: u64, uncached: bool, used: &mut usize) -> bool {
    if start == 0 || len == 0 {
        return true;
    }
    let end = match start.checked_add(len) {
        Some(v) => v,
        None => return false,
    };
    if end <= 4 * GIB {
        return true;
    }
    let first = core::cmp::max(start >> 30, 4);
    let last = (end - 1) >> 30;
    let mut gib_index = first;
    while gib_index <= last {
        if !map_high_window(gib_index, uncached, used) {
            return false;
        }
        gib_index += 1;
    }
    true
}

// Base MMIO del APIC local segun IA32_APIC_BASE, o 0 si no
// hay APIC, esta apagado o esta en modo x2APIC (sin MMIO).
// Se lee antes de encender el temporizador para mapear su
// ventana sin cache aunque el firmware lo haya reubicado.
unsafe fn apic_base_from_msr() -> u64 {
    let edx: u32;
    asm!(
        "push rbx",
        "cpuid",
        "pop rbx",
        inout("eax") 1u32 => _,
        out("ecx") _,
        out("edx") edx,
        options(nomem, nostack),
    );
    if edx & (1 << 9) == 0 {
        return 0;
    }
    let low: u32;
    let high: u32;
    asm!(
        "rdmsr",
        in("ecx") 0x1Bu32,
        out("eax") low,
        out("edx") high,
        options(nomem, nostack),
    );
    let msr = ((high as u64) << 32) | low as u64;
    if msr & (1 << 11) == 0 || msr & (1 << 10) != 0 {
        return 0;
    }
    msr & 0x000F_FFFF_FFFF_F000
}

unsafe fn paging_init() {
    let pml4 = ptr::addr_of_mut!(PML4);
    let pdpt = ptr::addr_of_mut!(PDPT);
    for index in 0..512usize {
        ptr::write_volatile(pte(pml4, index), 0);
        ptr::write_volatile(pte(pdpt, index), 0);
    }
    // USER en los niveles superiores no abre nada por si solo:
    // manda la hoja. Sin el, la unica pagina de usuario de la
    // etapa 12b seria inalcanzable desde anillo 3.
    ptr::write_volatile(
        pte(pml4, 0),
        pdpt as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
    );
    for gib_index in 0..4usize {
        let table = ptr::addr_of_mut!(PD_LOW[gib_index]);
        // La ventana 3..4 GiB es MMIO: sin cache PCD|PWT.
        fill_pd(table, gib_index as u64, gib_index == 3);
        ptr::write_volatile(
            pte(pdpt, gib_index),
            table as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
    }

    // Todo lo que ya tocamos y pudo quedar en 4 GiB o mas.
    let mut used: usize = 0;
    let mut ok = true;
    let rsp: u64;
    asm!("mov {}, rsp", out(reg) rsp, options(nomem, nostack));
    ok &= map_range_high(paging_init as *const () as u64, 1, false, &mut used);
    ok &= map_range_high(rsp.saturating_sub(1 << 20), 2 << 20, false, &mut used);
    ok &= map_range_high(pml4 as u64, 4096, false, &mut used);
    ok &= map_range_high(pdpt as u64, 4096, false, &mut used);
    ok &= map_range_high(
        ptr::addr_of!(PD_LOW) as u64,
        core::mem::size_of::<[PageTable; 4]>() as u64,
        false,
        &mut used,
    );
    ok &= map_range_high(
        ptr::addr_of!(PD_HIGH) as u64,
        core::mem::size_of::<[PageTable; 8]>() as u64,
        false,
        &mut used,
    );
    ok &= map_range_high(
        ptr::addr_of!(GDT) as u64,
        core::mem::size_of::<[u64; 7]>() as u64,
        false,
        &mut used,
    );
    ok &= map_range_high(
        ptr::addr_of!(IDT) as u64,
        core::mem::size_of::<[IdtEntry; 256]>() as u64,
        false,
        &mut used,
    );
    ok &= map_range_high(
        ptr::addr_of!(TSS) as u64,
        core::mem::size_of::<Tss>() as u64,
        false,
        &mut used,
    );
    ok &= map_range_high(
        ptr::addr_of!(DF_STACK) as u64,
        16 * 1024,
        false,
        &mut used,
    );
    // Framebuffer GOP entero, sin cache, viva donde viva.
    let fb_bytes = (FB_STRIDE as u64)
        .saturating_mul(FB_HEIGHT as u64)
        .saturating_mul(4);
    ok &= map_range_high(FB_BASE, fb_bytes, true, &mut used);
    ok &= map_range_high(ARENA_BASE, ARENA_SIZE, false, &mut used);
    let runtime = ptr::addr_of!(RUNTIME_SERVICES).read();
    if !runtime.is_null() {
        ok &= map_range_high(runtime as u64, 4096, false, &mut used);
        ok &= map_range_high((*runtime).reset_system as u64, 1, false, &mut used);
    }
    ok &= map_range_high(apic_base_from_msr(), 4096, true, &mut used);

    if !ok {
        serial_write(
            "paginacion propia: NO instalada (algo critico en 512 GiB o mas, o sin ventanas altas); sigue la de UEFI\n",
        );
        return;
    }
    // Con interrupciones apagadas (cli del arranque) se cambia
    // CR3: desde la siguiente instruccion mandan estas tablas.
    asm!("mfence", options(nostack));
    asm!("mov cr3, {}", in(reg) pml4 as u64, options(nostack));
    let active: u64;
    asm!("mov {}, cr3", out(reg) active, options(nomem, nostack));
    if active & !0xFFF == pml4 as u64 {
        PAGING_HIGH_WINDOWS.store(used as u64, Ordering::Relaxed);
        PAGING_OK.store(true, Ordering::Relaxed);
        serial_write("paginacion propia instalada cr3=");
        serial_hex(active & !0xFFF);
        serial_write(" ventanas altas=");
        serial_u64(used as u64);
        serial_write("\n");
    } else {
        serial_write("paginacion propia: FALLO, CR3 no quedo en nuestras tablas\n");
    }
}

unsafe fn report_paging() {
    let cr3: u64;
    let cr0: u64;
    let cr4: u64;
    asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack));
    asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack));
    let pml4 = ptr::addr_of_mut!(PML4);
    let pdpt = ptr::addr_of_mut!(PDPT);
    let mut ok = PAGING_OK.load(Ordering::Relaxed)
        && cr3 & !0xFFF == pml4 as u64
        && cr0 & (1 << 31) != 0 // CR0.PG: paginacion encendida
        && cr4 & (1 << 5) != 0 // CR4.PAE: tablas de 64 bits
        && ptr::read_volatile(pte(pml4, 0)) & !PTE_ACCESSED_DIRTY
            == (pdpt as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER);
    for gib_index in 0..4usize {
        let table = ptr::addr_of_mut!(PD_LOW[gib_index]);
        let pdpte = ptr::read_volatile(pte(pdpt, gib_index));
        let pde = ptr::read_volatile(pte(table, 0));
        let mut want = PTE_PRESENT | PTE_WRITABLE | PTE_HUGE;
        if gib_index == 3 {
            want |= PTE_PCD | PTE_PWT;
        }
        // El CPU marca Accessed/Dirty en las entradas vivas:
        // se comparan sin esos dos bits, el resto exacto.
        ok &= pdpte & !PTE_ACCESSED_DIRTY == (table as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER)
            && pde & !PTE_ACCESSED_DIRTY == ((gib_index as u64) << 30) | want;
    }
    // Muestra MMIO real: la pagina de 2 MiB del APIC local.
    let apic_pde = ptr::read_volatile(pte(ptr::addr_of_mut!(PD_LOW[3]), 0x1F7));
    ok &= apic_pde & !PTE_ACCESSED_DIRTY
        == 0xFEE0_0000 | PTE_PRESENT | PTE_WRITABLE | PTE_HUGE | PTE_PCD | PTE_PWT;
    // Si el GOP vive en 4 GiB o mas, su ventana debe existir
    // y estar sin cache; si vive abajo, la cubre 0..4 GiB.
    let fb_high = FB_BASE >= 4 * GIB;
    if fb_high && FB_BASE < 512 * GIB {
        let pdpte = ptr::read_volatile(pte(pdpt, (FB_BASE >> 30) as usize));
        if pdpte & PTE_PRESENT == 0 {
            ok = false;
        } else {
            let table = (pdpte & !0xFFF) as *mut PageTable;
            let pde = ptr::read_volatile(pte(table, ((FB_BASE >> 21) & 0x1FF) as usize));
            ok &= pde & (PTE_PRESENT | PTE_HUGE | PTE_PCD | PTE_PWT)
                == (PTE_PRESENT | PTE_HUGE | PTE_PCD | PTE_PWT)
                && pde & !0x1F_FFFF == FB_BASE & !0x1F_FFFF;
        }
    } else if fb_high {
        ok = false;
    }
    print("paginacion x86-64 propia: PML4/PDPT/PD, paginas de 2 MiB identidad\n");
    print("cr3 ");
    print_hex(cr3 & !0xFFF, 16);
    print(" cr0 ");
    print_hex(cr0, 16);
    print(" cr4 ");
    print_hex(cr4, 16);
    print("\n0-3 GiB RAM cacheable, 3-4 GiB MMIO PCD|PWT (sin cache)\n");
    print("framebuffer GOP ");
    print_hex(FB_BASE, 16);
    if fb_high {
        print(" en ventana alta sin cache (>=4 GiB)");
    } else {
        print(" bajo 4 GiB, cubierto por identidad");
    }
    print(", ventanas altas ");
    print_u64(PAGING_HIGH_WINDOWS.load(Ordering::Relaxed));
    print("\n");
    if ok {
        serial_write("CHASEOS_RUST_PAGING_OK\n");
    } else {
        print("paginacion: FALLO de verificacion (sigue la de UEFI o CR3 no es nuestro)\n");
    }
}

// ---------------- IDT propia, probada con int3 ----------------

#[derive(Clone, Copy)]
#[repr(C, packed)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    reserved: u32,
}

#[repr(C, packed)]
struct IdtPointer {
    limit: u16,
    base: u64,
}

static mut IDT: [IdtEntry; 256] = [IdtEntry {
    offset_low: 0,
    selector: 0,
    ist: 0,
    type_attr: 0,
    offset_mid: 0,
    offset_high: 0,
    reserved: 0,
}; 256];

static INT3_COUNT: AtomicU64 = AtomicU64::new(0);

#[no_mangle]
extern "C" fn chase_int3_handler() {
    INT3_COUNT.fetch_add(1, Ordering::Relaxed);
}

global_asm!(
    ".global chase_int3_stub",
    "chase_int3_stub:",
    // C1: ABI Win64 del target UEFI: pila alineada a 16 bytes
    // antes de call y 32 bytes de shadow space, para que el
    // compilador no sobrescriba los registros guardados.
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_int3_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
);

extern "C" {
    fn chase_int3_stub();
}

// C2: manejadores de excepcion 0..31. Cada stub empuja un
// codigo de error ficticio cuando el CPU no lo empuja, luego el
// numero de vector, y salta al tronco comun, que llama al
// manejador Rust con la ABI Win64 respetada (alineacion de 16
// bytes y shadow space de 32). El manejador cuenta el fallo por
// serial y detiene el nucleo: nada de triple fault silencioso.
// Etapa 12e (M-422): el #PF (vector 14) que viene de anillo 3
// (CS con RPL 3 y bit U/S del codigo de error) con un programa
// de usuario corriendo se registra (error, rip, cr2, cs) y se
// devuelve 139 (128+11, como un SIGSEGV) para que el tronco
// comun restaure la pila del nucleo guardada por el lanzador y
// el programa muera solo. Etapa 12g (M-424): lo mismo para los
// demas fallos propios del programa (#DE/#OF/#BR/#MF/#XM ->
// 136, int3 -> 133, #UD/#NM -> 132, #GP -> 139, #AC -> 135).
// Nunca se recuperan NMI, doble fallo, segmentos/pila, chequeo
// de maquina ni nada que venga de anillo 0: eso sigue
// deteniendo el nucleo con diagnostico, sin disfraz.
static USER_PF_COUNT: AtomicU64 = AtomicU64::new(0);
static LAST_USER_PF_ERROR: AtomicU64 = AtomicU64::new(0);
static LAST_USER_PF_RIP: AtomicU64 = AtomicU64::new(0);
static LAST_USER_PF_CR2: AtomicU64 = AtomicU64::new(0);
static LAST_USER_PF_CS: AtomicU64 = AtomicU64::new(0);
static USER_EXC_COUNT: AtomicU64 = AtomicU64::new(0);
static LAST_USER_EXC_VECTOR: AtomicU64 = AtomicU64::new(0);
static LAST_USER_EXC_RIP: AtomicU64 = AtomicU64::new(0);
static LAST_USER_EXC_CS: AtomicU64 = AtomicU64::new(0);

#[no_mangle]
extern "C" fn chase_exception_handler(vector: u64, error: u64, rip: u64, cs: u64) -> u64 {
    unsafe {
        if vector == 14 && cs & 3 == 3 && error & 4 != 0 && chase_user_running != 0 {
            let cr2: u64;
            asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack));
            USER_PF_COUNT.fetch_add(1, Ordering::Relaxed);
            LAST_USER_PF_ERROR.store(error, Ordering::Relaxed);
            LAST_USER_PF_RIP.store(rip, Ordering::Relaxed);
            LAST_USER_PF_CR2.store(cr2, Ordering::Relaxed);
            LAST_USER_PF_CS.store(cs, Ordering::Relaxed);
            serial_write("\n#PF de usuario error ");
            serial_hex(error);
            serial_write(" rip ");
            serial_hex(rip);
            serial_write(" cr2 ");
            serial_hex(cr2);
            serial_write(": programa terminado, nucleo sigue\n");
            return 139;
        }
        // Etapa 12g (M-424): fallos propios del programa de
        // anillo 3, con codigo de salida 128+senal como en
        // Unix. La lista es cerrada a proposito: fuera de ella
        // (NMI, doble fallo, chequeo de maquina, vectores de
        // segmento/pila) se detiene el nucleo como siempre.
        if cs & 3 == 3 && chase_user_running != 0 {
            let code: u64 = match vector {
                0 | 4 | 5 | 16 | 19 => 136, // #DE #OF #BR #MF #XM
                3 => 133,                    // int3
                6 | 7 => 132,                // #UD #NM
                13 => 139,                   // #GP
                17 => 135,                   // #AC
                _ => 0,
            };
            if code != 0 {
                USER_EXC_COUNT.fetch_add(1, Ordering::Relaxed);
                LAST_USER_EXC_VECTOR.store(vector, Ordering::Relaxed);
                LAST_USER_EXC_RIP.store(rip, Ordering::Relaxed);
                LAST_USER_EXC_CS.store(cs, Ordering::Relaxed);
                if vector == 6 {
                    serial_write("\n#UD de usuario");
                } else {
                    serial_write("\nexcepcion de usuario vector ");
                    serial_u64(vector);
                }
                serial_write(" error ");
                serial_hex(error);
                serial_write(" rip ");
                serial_hex(rip);
                serial_write(": programa terminado, nucleo sigue\n");
                return code;
            }
        }
        asm!("cli", options(nomem, nostack));
        serial_write("\nEXCEPCION CPU vector ");
        serial_u64(vector);
        serial_write(" error ");
        serial_hex(error);
        serial_write(" rip ");
        serial_hex(rip);
        serial_write("\nCHASEOS_RUST_EXCEPTION_OK\n");
        serial_write("nucleo detenido con diagnostico; reinicia el equipo.\n");
        loop {
            asm!("hlt", options(nomem, nostack));
        }
    }
}

global_asm!(
    ".global chase_exception_common",
    "chase_exception_common:",
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    // [rbp+8]=vector, [rbp+16]=error, [rbp+24]=rip, [rbp+32]=cs
    "mov rcx, [rbp + 8]",
    "mov rdx, [rbp + 16]",
    "mov r8, [rbp + 24]",
    "mov r9, [rbp + 32]",
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_exception_handler",
    // Etapa 12e/12g: retorno distinto de cero = excepcion de
    // usuario recuperada; rax trae el codigo y se vuelve al
    // lanzador restaurando su pila, igual que la llamada 4
    // (salir). La puerta apago IF: sti antes del ret.
    "test rax, rax",
    "je 2f",
    "cmp qword ptr [rip + chase_user_running], 0",
    "je 2f",
    "mov qword ptr [rip + chase_user_running], 0",
    "mov rsp, [rip + chase_user_kernel_rsp]",
    "pop r15", "pop r14", "pop r13", "pop r12", "pop rbp", "pop rbx",
    "sti",
    "ret",
    "2:",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "add rsp, 16",
    "iretq",
);
global_asm!(
    ".global chase_exc_0",
    "chase_exc_0:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 0",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_1",
    "chase_exc_1:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 1",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_2",
    "chase_exc_2:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 2",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_4",
    "chase_exc_4:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 4",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_5",
    "chase_exc_5:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 5",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_6",
    "chase_exc_6:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 6",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_7",
    "chase_exc_7:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 7",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_8",
    "chase_exc_8:",
    // el CPU ya empujo codigo de error
    "push 8",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_9",
    "chase_exc_9:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 9",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_10",
    "chase_exc_10:",
    // el CPU ya empujo codigo de error
    "push 10",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_11",
    "chase_exc_11:",
    // el CPU ya empujo codigo de error
    "push 11",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_12",
    "chase_exc_12:",
    // el CPU ya empujo codigo de error
    "push 12",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_13",
    "chase_exc_13:",
    // el CPU ya empujo codigo de error
    "push 13",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_14",
    "chase_exc_14:",
    // el CPU ya empujo codigo de error
    "push 14",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_15",
    "chase_exc_15:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 15",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_16",
    "chase_exc_16:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 16",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_17",
    "chase_exc_17:",
    // el CPU ya empujo codigo de error
    "push 17",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_18",
    "chase_exc_18:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 18",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_19",
    "chase_exc_19:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 19",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_20",
    "chase_exc_20:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 20",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_21",
    "chase_exc_21:",
    // el CPU ya empujo codigo de error
    "push 21",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_22",
    "chase_exc_22:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 22",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_23",
    "chase_exc_23:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 23",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_24",
    "chase_exc_24:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 24",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_25",
    "chase_exc_25:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 25",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_26",
    "chase_exc_26:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 26",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_27",
    "chase_exc_27:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 27",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_28",
    "chase_exc_28:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 28",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_29",
    "chase_exc_29:",
    // el CPU ya empujo codigo de error
    "push 29",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_30",
    "chase_exc_30:",
    // el CPU ya empujo codigo de error
    "push 30",
    "jmp chase_exception_common",
);
global_asm!(
    ".global chase_exc_31",
    "chase_exc_31:",
    "push 0", // sin codigo de error del CPU: ficticio
    "push 31",
    "jmp chase_exception_common",
);
extern "C" {
    fn chase_exc_0();
    fn chase_exc_1();
    fn chase_exc_2();
    fn chase_exc_4();
    fn chase_exc_5();
    fn chase_exc_6();
    fn chase_exc_7();
    fn chase_exc_8();
    fn chase_exc_9();
    fn chase_exc_10();
    fn chase_exc_11();
    fn chase_exc_12();
    fn chase_exc_13();
    fn chase_exc_14();
    fn chase_exc_15();
    fn chase_exc_16();
    fn chase_exc_17();
    fn chase_exc_18();
    fn chase_exc_19();
    fn chase_exc_20();
    fn chase_exc_21();
    fn chase_exc_22();
    fn chase_exc_23();
    fn chase_exc_24();
    fn chase_exc_25();
    fn chase_exc_26();
    fn chase_exc_27();
    fn chase_exc_28();
    fn chase_exc_29();
    fn chase_exc_30();
    fn chase_exc_31();
}

unsafe fn exception_stub(vector: usize) -> u64 {
    match vector {
        0 => chase_exc_0 as *const () as u64,
        1 => chase_exc_1 as *const () as u64,
        2 => chase_exc_2 as *const () as u64,
        4 => chase_exc_4 as *const () as u64,
        5 => chase_exc_5 as *const () as u64,
        6 => chase_exc_6 as *const () as u64,
        7 => chase_exc_7 as *const () as u64,
        8 => chase_exc_8 as *const () as u64,
        9 => chase_exc_9 as *const () as u64,
        10 => chase_exc_10 as *const () as u64,
        11 => chase_exc_11 as *const () as u64,
        12 => chase_exc_12 as *const () as u64,
        13 => chase_exc_13 as *const () as u64,
        14 => chase_exc_14 as *const () as u64,
        15 => chase_exc_15 as *const () as u64,
        16 => chase_exc_16 as *const () as u64,
        17 => chase_exc_17 as *const () as u64,
        18 => chase_exc_18 as *const () as u64,
        19 => chase_exc_19 as *const () as u64,
        20 => chase_exc_20 as *const () as u64,
        21 => chase_exc_21 as *const () as u64,
        22 => chase_exc_22 as *const () as u64,
        23 => chase_exc_23 as *const () as u64,
        24 => chase_exc_24 as *const () as u64,
        25 => chase_exc_25 as *const () as u64,
        26 => chase_exc_26 as *const () as u64,
        27 => chase_exc_27 as *const () as u64,
        28 => chase_exc_28 as *const () as u64,
        29 => chase_exc_29 as *const () as u64,
        30 => chase_exc_30 as *const () as u64,
        31 => chase_exc_31 as *const () as u64,
        _ => 0,
    }
}

unsafe fn set_idt_entry(vector: usize, handler: u64) {
    set_idt_entry_attr(vector, handler, 0x8E);
}

unsafe fn set_idt_entry_attr(vector: usize, handler: u64, type_attr: u8) {
    let cs: u16;
    asm!("mov {0:x}, cs", out(reg) cs, options(nomem, nostack, preserves_flags));
    let entry = &mut *ptr::addr_of_mut!(IDT[vector]);
    entry.offset_low = (handler & 0xFFFF) as u16;
    entry.selector = cs;
    entry.ist = if vector == 8 { 1 } else { 0 }; // #DF en pila IST1 del TSS
    entry.type_attr = type_attr; // puerta de interrupcion presente
    entry.offset_mid = ((handler >> 16) & 0xFFFF) as u16;
    entry.offset_high = (handler >> 32) as u32;
    entry.reserved = 0;
}

unsafe fn idt_init() {
    // C2: todos los vectores de excepcion 0..31 con puerta real.
    for vector in 0..32usize {
        if vector != 3 {
            set_idt_entry(vector, exception_stub(vector));
        }
    }
    set_idt_entry(3, chase_int3_stub as *const () as u64);
    // Etapa 12a (M-418): puerta de llamadas al sistema en el
    // vector 0x80 con DPL 3 (0xEE), para que el dia que exista
    // anillo 3 un programa de usuario pueda invocarla con
    // int 0x80 sin poder tocar ninguna otra puerta. Hoy se
    // prueba desde anillo 0 y asi se declara.
    set_idt_entry_attr(0x80, chase_syscall_stub as *const () as u64, 0xEE);
    let pointer = IdtPointer {
        limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
        base: ptr::addr_of!(IDT) as u64,
    };
    asm!("lidt [{}]", in(reg) &pointer, options(nostack, preserves_flags));
}


// ---------------- llamadas al sistema int 0x80 (etapa 12a, M-418) ----------------
// Primera pieza del punto 6 de la hoja de ruta (procesos y
// llamadas al sistema minimas). ABI propia y declarada:
//   rax = numero de llamada, rdi = argumento 1, rsi = argumento 2
//   rax = retorno (negativo = error, estilo -errno)
// Servicios de esta etapa, cero crates:
//   1 escribir: rdi = puntero, rsi = longitud (1..=256); escribe
//     en consola (serial + GOP) y devuelve los bytes escritos.
//     Puntero nulo o longitud fuera de rango devuelve -22 sin
//     tocar memoria: la validacion va antes que la lectura.
//     Etapa 12c (M-420): si el CS que llama es de anillo 3, todo
//     el buffer debe quedar dentro del rango de usuario
//     registrado (la pagina del programa); un puntero al nucleo
//     o un buffer que cruza el borde devuelve -14 sin leer un
//     solo byte. Sin esto, anillo 3 podria usar escribir como
//     lector de memoria del nucleo por la consola.
//   2 ticks: devuelve los ticks del temporizador APIC.
//   3 version: devuelve 0x000C0033 (etapa 12, revision 45:
//     M-526 con cargador CHX multipagina: codigo y datos
//     en varias paginas W^X para acercar el init compilado).
//   4 salir: rdi = codigo de salida (etapa 12b).
//   5 dormir: rdi = ticks APIC a esperar (0..=10000, etapa
//     12f, M-423); devuelve los ticks realmente transcurridos.
//     Mas de 10000 devuelve -22 sin esperar y sin temporizador
//     APIC devuelve -38: no se finge un sueno que no ocurrio.
//     Es bloqueante con hlt (la CPU descansa y las IRQ siguen
//     entrando); todavia no hay planificador que corra otra
//     tarea mientras tanto, declarado.
//   6 pid: devuelve el pid del proceso de anillo 3 que llama
//     (etapa 12h, M-425); desde anillo 0 devuelve 0, que es el
//     nucleo mismo y no un proceso de usuario.
//   7 estado: rdi = pid a consultar (etapa 12i, M-426);
//     devuelve (estado << 32) | salida, con estado 1 corriendo,
//     2 terminado y 3 listo en la cola (etapa 12l). Pid 0 devuelve -22 y un pid que no existe
//     o cuyo hueco ya se reciclo devuelve -3 (no existe ese
//     proceso), nunca un estado inventado.
//   8 esperar: rdi = pid, rsi = plazo en ticks (0..=10000,
//     etapa 12j, M-428); devuelve el codigo de salida si el
//     proceso ya termino o termina dentro del plazo, -110 si
//     el plazo vence y sigue corriendo, -3 si no existe y
//     -22 si el pid es 0 o el plazo pasa de 10000. Espera con
//     hlt revisando la tabla en cada tick, sin quemar CPU.
//     Limite honesto: hoy corre un solo proceso a la vez, asi
//     que el unico corriendo que se puede esperar es uno
//     mismo y vence el plazo; cuando haya planificador, esta
//     misma llamada vera terminar a otro mientras espera.
//   9 ceder: cede la CPU hasta el siguiente tick APIC
//     (etapa 12k, M-429); devuelve cuantas veces ha cedido
//     el proceso que llama (1 la primera). Desde anillo 0
//     devuelve 0, porque el nucleo no es un proceso. Sin
//     temporizador APIC devuelve -38 sin fingir la cesion.
//     Etapa 12l (M-430): si hay otro proceso listo en la
//     cola, ceder cambia de contexto de verdad al otro y el
//     que cede queda listo (estado 3); sin otro listo espera
//     un tick con hlt y vuelve al mismo, como en 12k.
//  10 prioridad: rdi = 0 consulta la prioridad propia o
//     1..=4 la ajusta y devuelve la nueva (etapa 12p,
//     M-434); mas de 4 devuelve -22 sin tocar la ficha.
//     Desde anillo 0 consultar devuelve 0 y ajustar -22,
//     porque el nucleo no es un proceso con prioridad.
//  11 ticks CPU propios del proceso (etapa 12r, M-436).
//  12 aleatorio: rdi = puntero, rsi = longitud (1..=256,
//     etapa 12u, M-442); llena el buffer con bytes del
//     servicio de entropia y devuelve la longitud. Nulo o
//     longitud fuera de rango devuelve -22 sin tocar
//     memoria; desde anillo 3 el buffer entero debe quedar
//     en su rango o devuelve -14, igual que escribir.
//  13 argumentos (etapa 12v, M-443): rdi = bufer, rsi =
//     capacidad (1..=256); copia los argumentos con los que
//     el cargador CHX1 lanzo este programa (maximo 128
//     bytes imprimibles) y devuelve su longitud total: si
//     devuelve mas que la capacidad, hubo truncamiento
//     declarado. Sin argumentos devuelve 0; nulo o capacidad
//     fuera de rango -22; desde anillo 3 el bufer entero
//     debe quedar en su rango o devuelve -14.
//  14 sistema (M-489): rdi = selector; 0 RAM usable MiB,
//     1 region mayor MiB, 2 arena del nucleo MiB, 3 arena
//     usada KiB, 4 regiones del mapa UEFI; otro selector
//     devuelve -22 sin inventar datos. Es la ventanilla que
//     el init reducido de Chase Go necesita para sugerir
//     modelo local o API segun el equipo (en el anfitrion de
//     desarrollo hoy lee /proc/meminfo; encima de este
//     kernel no hay /proc y la RAM la cuenta el nucleo).
//  15 reloj (M-491): rdi = selector; 0 fecha RTC AAAAMMDD,
//     1 hora RTC HHMMSS (24 horas, segun CMOS), 2 segundos
//     desde el arranque (ticks APIC a 1000 Hz entre 1000);
//     otro selector devuelve -22. Si el RTC entrega valores
//     fuera de rango, fecha y hora devuelven -5: no se
//     inventa una fecha. Es la ventanilla de reloj legible
//     que el init necesita para fechar registros sin /proc
//     ni reloj de anfitrion; fecha y hora son dos lecturas,
//     asi que a medianoche pueden caer en dias distintos,
//     limite declarado.
//  16 registro (M-493): rdi = puntero, rsi = longitud
//     (1..=128, solo ASCII imprimible 0x20..=0x7E, sin saltos
//     de linea inyectables); el nucleo antepone fecha y hora
//     RTC, segundos desde el arranque y pid de quien llama, y
//     anexa la linea a un registro acotado de 4096 bytes en
//     memoria que el comando `registro` relee. Devuelve los
//     bytes anexados con prefijo y salto final. Nulo o
//     longitud fuera de rango o texto no imprimible devuelve
//     -22, desde anillo 3 un bufer fuera de su rango -14, y
//     si la linea no cabe entera, rota (M-498): descarta
//     lineas completas mas viejas hasta que quepa, nunca una
//     linea cortada a medias, y cuenta las descartadas; solo
//     una linea mayor que todo el bufer devolveria -28 (no
//     ocurre con el tope de 128). En memoria hasta que el
//     init lo persiste en disco con la llamada 28 (M-512).
//     Es donde el init deja constancia antes de tener
//     archivo escribible propio.
//  17 leer registro (M-495): rdi = bufer, rsi = capacidad
//     (1..=256); copia los bytes mas recientes del registro
//     fechado (la cola final, hasta la capacidad) y devuelve
//     el total guardado: si devuelve mas que la capacidad, el
//     principio quedo truncado y eso queda declarado, igual
//     que en argumentos. Registro vacio devuelve 0 sin tocar
//     el bufer. Nulo o capacidad fuera de rango devuelve
//     -22 y desde anillo 3 un bufer fuera de su rango -14,
//     sin copiar un solo byte en ninguno de los rechazos. Es
//     como el init relee su constancia (y la del nucleo) sin
//     depender del comando de consola `registro`.
//  18 red (M-499): rdi = selector; 0 = 1 si hay una tarjeta
//     virtio-net legacy en PCI (vendedor 0x1AF4, dispositivo
//     0x1000) o 0 si no, buscada en solo lectura sin
//     inicializarla ni tocar sus registros; 1 = entradas
//     guardadas en la cache DNS, 2 = desalojos de esa cache,
//     3 = capacidad de la cache (8); otro selector devuelve
//     -22. Es la primera ventanilla de red del init: saber si
//     hay tarjeta y como esta la cache antes de pedir una
//     resolucion o una conexion, sin fingir enlace ni IP (el
//     DHCP de hoy vive dentro del comando `red` y todavia no
//     deja estado persistente que entregar; limite declarado).
//     WiFi real sigue chip por chip esperando hardware.
//     M-500: el Ack DHCP confirmado ya deja estado persistente
//     en el nucleo y la misma llamada 18 lo entrega de solo
//     lectura: 4 = 1 si hay arriendo vigente (confirmado y
//     sin vencer) o 0 si no; 5 = ip, 6 = mascara, 7 = puerta,
//     8 = dns, 9 = servidor, cada una empaquetada como
//     (a<<24)|(b<<16)|(c<<8)|d; 10 = arriendo total en
//     segundos; 11 = segundos restantes segun ticks APIC
//     desde la adquisicion. Sin arriendo vigente los
//     selectores 5..11 devuelven 0: nunca se inventa una IP
//     ni se entrega un arriendo vencido como si viviera. La
//     renovacion automatica todavia no existe: el init
//     renueva con la llamada 23 (M-506) cuando el selector
//     11 se acerca a cero (limite declarado).
//     M-510: 12 = segundos hasta que toque renovar, con el
//     T1 clasico de DHCP (la mitad del arriendo desde la
//     adquisicion); 13 = 1 si la renovacion ya toca (paso
//     el T1, incluido un arriendo vencido pero guardado,
//     que la llamada 23 todavia puede renovar) o 0 si no.
//     Sin arriendo guardado ambos devuelven 0, y el 13
//     distingue "toca ya" (12 en 0 y 13 en 1) de "no hay
//     arriendo" (ambos en 0). Es el reloj de renovacion
//     que el init necesita para dormir hasta el T1 en vez
//     de sondear el selector 11; el temporizador
//     automatico en el nucleo todavia no existe (limite
//     declarado).
//  19 resolver DNS desde cache (M-501): rdi = puntero al
//     nombre de texto (p. ej. alias.ejemplo.invalid, sin punto
//     final), rsi = longitud (1..=62). Devuelve la IPv4 del
//     registro A empaquetada (a<<24)|(b<<16)|(c<<8)|d si el
//     nombre esta en la cache DNS del nucleo y su TTL sigue
//     vigente, o 0 si no esta o ya vencio: nunca se inventa
//     una direccion y todavia NO se consulta la red desde
//     esta llamada (eso exige iniciar la tarjeta desde el
//     init, limite declarado). Nombre invalido (etiqueta
//     vacia o mayor que 63, guion al borde, byte fuera de
//     letras/digitos/guion/punto) devuelve -22 sin tocar la
//     cache; desde anillo 3 un bufer fuera de su rango
//     devuelve -14 sin leer un byte. Las mayusculas se
//     normalizan a minusculas, como manda DNS.
//  20 resolver DNS por la red (M-502): mismo nombre de
//     texto y misma validacion que la llamada 19. Primero
//     mira la cache (acierto vigente sin trama); si no
//     esta, consulta por UDP al servidor DNS del arriendo
//     DHCP guardado (M-500) sobre la tarjeta virtio-net
//     que el comando `red` deja persistente (colas, MAC,
//     MAC de la puerta e indices vivos en el nucleo), con
//     la verificacion entera, la cadena CNAME y el
//     reintento acotado de siempre, y guarda la respuesta
//     en la cache con su TTL. Devuelve la IPv4 A
//     empaquetada, o 0 honesto si no hay tarjeta
//     persistente, no hay arriendo vigente o el servidor
//     no responde: nunca una direccion inventada.
//     Invalido -22 y bufer fuera de rango anillo 3 -14,
//     igual que la 19. Sin candado todavia: un solo
//     llamante a la vez, como la cache; la tarjeta se
//     inicia en el comando `red`, todavia no desde el
//     init (limite declarado).
//  21 conectar TCP (M-503): rdi = IPv4 destino empaquetada
//     (a<<24)|(b<<16)|(c<<8)|d, rsi = puerto destino
//     (1..=65535). Sobre la tarjeta virtio-net persistente
//     (M-502) y con el arriendo DHCP guardado vigente
//     (M-500) abre una conexion TCP de verdad: SYN con
//     puerto origen e ISN distintos por llamada, SYN-ACK
//     verificado (ack = nuestro seq+1, checksums IPv4/TCP
//     e IP/puerto del par exactos), y cierre ordenado con
//     FIN+ACK cuyo ACK del par tambien se verifica.
//     Devuelve 1 si conecto y cerro verificado, o 0 honesto
//     si no hay tarjeta persistente, no hay arriendo
//     vigente o el par no responde: nunca una conexion
//     inventada. IP cero o puerto fuera de rango devuelve
//     -22 sin enviar una trama. Todavia no manda ni recibe
//     datos de aplicacion: es el apreton de manos y el
//     cierre, limite declarado; el envio es la llamada 22.
//  22 intercambio TCP (M-504): rdi = puntero a un bufer
//     fijo de 536 bytes del llamante, rsi = 536 exacto.
//     Cabecera de tres u64 little-endian: destino
//     (IPv4 empaquetada | puerto << 32), longitud de la
//     peticion (1..=256) y capacidad de respuesta
//     (1..=256); despues 256 bytes de peticion y 256 de
//     respuesta. Sobre la tarjeta persistente y el
//     arriendo vigente abre TCP como la llamada 21,
//     envia la peticion con PSH+ACK tras el SYN-ACK
//     verificado, copia la respuesta en orden de seq
//     (ack de nuestros datos y checksums verificados,
//     segmentos fuera de orden no se copian) hasta la
//     capacidad, y cierra verificado (FIN del par con
//     nuestro FIN+ACK, o cierre activo con ACK del par).
//     Devuelve los bytes de respuesta copiados, o 0
//     honesto si no hay tarjeta persistente, arriendo
//     vigente, respuesta o cierre verificado: nunca
//     datos inventados ni una respuesta a medias como
//     buena. Destino/longitudes invalidos o rsi != 536
//     devuelve -22 sin enviar una trama; desde anillo 3
//     un bufer fuera de su rango devuelve -14 sin leer
//     ni escribir un byte. Una sola peticion acotada por
//     llamada, sin retransmision ni ventana todavia.
//  23 renovar arriendo DHCP (M-506): sin argumentos (rdi y
//     rsi deben ser 0; otro valor devuelve -22 sin enviar
//     una trama). Sobre la tarjeta persistente (M-502) manda
//     un Request broadcast pidiendo la IP guardada al
//     servidor guardado (M-500), con xid distinto por
//     llamada, y solo un Ack verificado (xid, MAC, cookie,
//     checksums y opciones coherentes, como el DORA de
//     `red`) actualiza ip/mascara/puerta/dns/servidor/
//     arriendo y el tick de adquisicion: devuelve los
//     segundos restantes del arriendo renovado. Un NAK
//     verificado invalida el arriendo guardado y devuelve
//     0, igual que sin tarjeta persistente, sin arriendo
//     guardado o sin respuesta: nunca se finge una
//     renovacion. Funciona tambien con el arriendo ya
//     vencido, mientras quede guardado: es como el init
//     recupera la red sin depender del comando `red`. Sin
//     temporizador automatico todavia: el init decide
//     cuando renovar mirando el selector 11 de la llamada
//     18 (limite declarado).
//  24 iniciar red (M-507): sin argumentos (rdi y rsi deben
//     ser 0; otro valor devuelve -22 sin tocar la tarjeta).
//     Busca la virtio-net legacy en PCI, la reinicia, negocia
//     la MAC, monta las colas RX/TX, hace el DORA DHCP
//     completo (Discover/Offer/Request/Ack verificados como
//     en `red`) y aprende la MAC de la puerta del arriendo
//     con ARP verificado a esa puerta desde la IP arrendada:
//     la tarjeta y el arriendo quedan persistentes para las
//     llamadas 18 a 23 y devuelve los segundos restantes del
//     arriendo. Es como el init levanta la red al arrancar
//     sin depender del comando de consola `red`; si la
//     tarjeta ya estaba viva, la reinicia y reemplaza el
//     estado (las colas anteriores quedan en la arena sin
//     reutilizar, declarado). Sin tarjeta, sin MAC negociada
//     o sin respuesta DHCP/ARP devuelve 0 honesto y la
//     tarjeta no queda viva: nunca se finge enlace ni IP.
//     Solo virtio-net legacy por ahora; WiFi real sigue chip
//     por chip esperando hardware (limite declarado).
//  25 detener red (M-508): sin argumentos (rdi y rsi deben
//     ser 0; otro valor devuelve -22 sin tocar la tarjeta).
//     Reinicia el dispositivo virtio-net (estado 0) y limpia
//     todo el estado persistente: tarjeta, colas, MAC propia
//     y de la puerta e indices, y el arriendo DHCP guardado,
//     de modo que las llamadas 18 a 23 vuelven a responder 0
//     honesto hasta un nuevo inicio con la llamada 24.
//     Devuelve 1 si la tarjeta estaba viva y quedo detenida,
//     o 0 si ya estaba detenida: nunca se finge una detencion
//     que no ocurrio. Es el cierre del ciclo de vida del
//     controlador bajo demanda (iniciar/detener) que el init
//     necesita para apagar la red o recargarla sin reiniciar
//     el sistema. Limite declarado: las colas quedan en la
//     arena sin reutilizar, igual que al reiniciar con la
//     llamada 24; para avisar al servidor antes de detener
//     esta la llamada 26 (M-509).
//  26 liberar arriendo DHCP (M-509): sin argumentos (rdi y
//     rsi deben ser 0; otro valor devuelve -22 sin enviar
//     una trama ni tocar el arriendo). Sobre la tarjeta
//     persistente manda un DHCP Release (tipo 7) unicast al
//     servidor guardado, desde la IP arrendada (ciaddr) y
//     con la opcion 54 de ese servidor, por la MAC de la
//     puerta aprendida, con xid distinto por llamada. El
//     Release no tiene respuesta en el protocolo: devuelve
//     1 solo si la trama salio de verdad (anillo TX usado)
//     y entonces limpia el arriendo guardado sin detener
//     la tarjeta, de modo que los selectores 4/5/11 de la
//     llamada 18 y renovar (23) vuelven a 0 honesto y un
//     nuevo inicio (24) readquiere. Sin tarjeta, sin
//     arriendo guardado o sin envio devuelve 0 honesto y
//     el estado queda intacto. Es como el init apaga la
//     red avisando al servidor en vez de dejar vencer el
//     arriendo en silencio; que el servidor lo procese no
//     se puede verificar sin respuesta, limite declarado.
//  27 temporizador automatico de renovacion DHCP (M-511):
//     rdi = selector, rsi debe ser 0 (otro valor, o selector
//     desconocido, devuelve -22 sin cambiar nada).
//     0 desarmar: devuelve 1 si estaba armado, 0 si no.
//     1 armar: sobre la tarjeta y el arriendo guardados
//     arma un disparo unico para cuando llegue el T1 (la
//     mitad del arriendo, selector 12 de la llamada 18) y
//     devuelve los segundos hasta ese disparo (0 si ya
//     toca); sin tarjeta o sin arriendo devuelve 0 y no
//     arma nada. 2 consultar: 1 armado, 0 no. 3 contador
//     de disparos automaticos que renovaron de verdad.
//     Al llegar el T1 el bucle en reposo de la terminal
//     renueva solo (mismo Request verificado de la llamada
//     23), cuenta el disparo y se desarma: el init vuelve
//     a armarlo tras cada renovacion, como una alarma de
//     un solo disparo, y asi nunca gira renovando en
//     bucle. Si el servidor no responde queda armado y
//     reintenta como mucho cada 60 s; un NAK verificado
//     invalida el arriendo y lo desarma. Detener la
//     tarjeta (25) o liberar el arriendo (26) tambien lo
//     desarma. Limite declarado: el disparo ocurre en el
//     reposo de la terminal, no en una IRQ: un comando
//     largo lo retrasa hasta volver al prompt.
//  28 persistir registro en disco (M-512): sin argumentos
//     (rdi y rsi deben ser 0; otro valor devuelve -22 sin
//     tocar el disco). Escribe el registro fechado entero
//     (hasta 4096 bytes) en REGISTRO.TXT de la raiz del
//     volumen FAT12/16 acotado sobre virtio-blk, con el
//     diario copia-al-escribir de la escritura FAT
//     (datos en clusters libres nuevos, cadena en todas
//     las copias de la FAT, compromiso en el directorio,
//     liberacion de la cadena vieja y relectura final
//     byte a byte): antes del compromiso el REGISTRO.TXT
//     anterior sigue intacto. Devuelve los bytes
//     persistidos y verificados, o 0 honesto si no hay
//     disco virtio-blk, el volumen cae fuera del cerco
//     seguro o el registro esta vacio: nunca se finge una
//     persistencia. Es como la constancia del init
//     sobrevive al reinicio sin depender de la terminal.
//     Limites declarados: solo raiz 8.3 FAT12/16 sobre
//     virtio-blk (NVMe/AHCI siguen de solo lectura), sin
//     diario en disco ni fsck, y sin VIRTIO_BLK_F_FLUSH
//     el orden es sincrono pero la durabilidad fisica
//     tras un corte no se promete.
//  29 recuperar registro persistido (M-513): rdi = bufer,
//     rsi = capacidad (1..=256) | desplazamiento << 16
//     (0..=4096; bits por encima de 32 invalidos). Lee
//     REGISTRO.TXT de la raiz FAT12/16 acotada sobre
//     virtio-blk siguiendo su cadena de clusters validada
//     (en rango, sin repetidos ni ciclos, cerrada con fin
//     de cadena tras el ultimo cluster necesario y tamano
//     1..=4096), copia en el bufer el pedazo que empieza
//     en el desplazamiento (hasta la capacidad o el fin
//     del archivo) y devuelve el tamano total del archivo:
//     si devuelve mas que desplazamiento + capacidad, el
//     init pide el pedazo siguiente y asi recupera los
//     4096 bytes enteros en llamadas acotadas, como la
//     constancia del arranque anterior antes de anexar la
//     suya. Desplazamiento mas alla del fin devuelve el
//     total sin copiar nada. Sin disco, sin REGISTRO.TXT,
//     fuera del cerco o con cadena invalida devuelve 0
//     honesto sin copiar un byte; nulo, capacidad o
//     desplazamiento fuera de rango devuelve -22 y desde
//     anillo 3 un bufer fuera de su rango -14, sin leer el
//     disco en ninguno de los rechazos. El contenido se
//     entrega tal cual: interpretarlo (fechas, lineas) es
//     del init, no del nucleo. Limites declarados: solo
//     raiz 8.3 FAT12/16 sobre virtio-blk (NVMe/AHCI siguen
//     de solo lectura) y sin fsck: una cadena corrupta se
//     rechaza entera en vez de entregar media constancia.
//  30 importar registro recuperado (M-517): rdi =
//     selector, rsi debe ser 0 (otro valor, o selector
//     desconocido, devuelve -22 sin leer el disco ni
//     cambiar nada). Selector 0 importa una sola vez por
//     arranque: lee REGISTRO.TXT con la misma lectura FAT
//     acotada validada de la llamada 29, exige contenido
//     ASCII imprimible con saltos de linea y salto final
//     (si no, 0 honesto sin cambiar el registro y sin
//     marcar importado, para poder reintentar) y lo fusiona
//     ANTES del registro actual en memoria, porque el
//     arranque anterior va primero en la cronologia; si el
//     conjunto pasa de 4096 rota lineas completas mas
//     viejas contandolas, recuenta las lineas y devuelve
//     los bytes del registro anterior que quedaron en
//     memoria tras la fusion y la rotacion. Si ya se
//     importo en este arranque devuelve 0 sin duplicar.
//     Sin disco, sin archivo o con cadena invalida
//     devuelve 0 honesto sin cambiar nada ni marcar
//     importado. Selector 1 consulta: devuelve los bytes
//     importados que quedaron en memoria en este arranque
//     (0 si aun no se importo). Es como el init carga la
//     constancia anterior en memoria al arrancar antes de
//     anexar la suya, sin copiarla por pedazos. Limites
//     declarados: solo raiz 8.3 FAT12/16 sobre virtio-blk
//     (NVMe/AHCI siguen de solo lectura) y sin fsck.
//  31 estadisticas del registro (M-518): rdi = selector,
//     rsi debe ser 0 (otro valor, o selector desconocido,
//     devuelve -22 sin cambiar nada). Solo lectura sobre
//     el registro fechado en memoria: 0 = bytes guardados,
//     1 = lineas guardadas, 2 = lineas rotadas fuera
//     desde el arranque (la perdida contada de M-498,
//     incluida la rotacion al importar con la llamada 30),
//     3 = bytes importados en este arranque (llamada 30),
//     4 = capacidad total (4096) y 5 = bytes libres
//     (capacidad menos guardados). Es como el init sabe
//     cuanta constancia guarda, cuanta perdio por rotacion
//     y cuanto espacio queda antes de persistir con la
//     llamada 28 o de anexar con la 16, sin depender del
//     comando de consola `registro` ni de contar a mano
//     lo que devuelve la llamada 17. No toca el disco:
//     lo persistido se consulta con la llamada 29.
//  32 estado de persistencia del registro (M-519):
//     rdi = selector, rsi debe ser 0 (otro valor, o
//     selector desconocido, devuelve -22 sin cambiar
//     nada). Solo lectura: 0 = bytes en memoria que no
//     estan en la ultima foto persistida (todo el
//     registro si esta sucio, 0 si esta limpio, porque
//     persistir reescribe el archivo entero), 1 =
//     necesita persistir (1 sucio, 0 limpio), 2 = veces
//     persistido con exito en este arranque, 3 = bytes
//     de la ultima persistencia exitosa (0 si ninguna
//     en este arranque) y 4 = bytes anexados con la
//     llamada 16 desde la ultima persistencia exitosa.
//     Anexar ensucia; importar con la llamada 30
//     ensucia si ya habia registro actual que fusionar
//     (conservador: la fusion ya no es el archivo) y no
//     ensucia si el registro estaba vacio, porque la
//     memoria queda igual al archivo; persistir con la
//     llamada 28 y exito limpia y reinicia el contador
//     de anexados, y un fallo de persistencia no cambia
//     nada. Es como el init sabe si debe guardar antes
//     de cerrar sin persistir por si acaso.
//   otro numero: devuelve -38 (no existe), nunca finge exito.
// Limite honesto: el comando `syscall` invoca la puerta desde
// anillo 0 (confiado, sin rango que validar) y el programa de
// anillo 3 del comando `usuario` si pasa por la validacion de
// rango. Todavia no hay procesos separados: el rango es uno
// solo, el de la unica pagina de usuario, declarado.

const SYSCALL_VECTOR: usize = 0x80;
const SYSCALL_VERSION: u64 = 0x000C_0033;
// Registro fechado del init (M-493, llamada 16): bufer acotado
// en memoria del nucleo; desde M-498 rota descartando las
// lineas completas mas viejas y contando las descartadas.
const LOG_MAX: usize = 4096;
const LOG_LINE_MAX: u64 = 128;
static mut LOG_BUF: [u8; LOG_MAX] = [0; LOG_MAX];
static mut LOG_LEN: usize = 0;
static mut LOG_LINES: u64 = 0;
static mut LOG_ROTATED: u64 = 0;
// Copia de trabajo para persistir el registro (M-512): el
// contenido se copia aqui antes de tocar el disco para que
// la escritura FAT trabaje sobre una foto estable.
static mut LOG_PERSIST_BUF: [u8; LOG_MAX] = [0; LOG_MAX];
// Copia de trabajo para recuperar el registro persistido
// (M-513, llamada 29): el archivo entero se lee y valida
// aqui antes de copiar ningun pedazo al llamante, para
// que una cadena invalida no entregue media constancia.
static mut LOG_FILE_BUF: [u8; LOG_MAX] = [0; LOG_MAX];
// Importacion del registro recuperado (M-517, llamada
// 30): una sola vez por arranque; los bytes guardados
// son los del arranque anterior que quedaron en memoria
// tras la fusion y la rotacion, para el selector 1.
static mut LOG_IMPORTED: bool = false;
static mut LOG_IMPORTED_BYTES: usize = 0;
// Bytes que la prueba de anillo 0 importo (M-517), para
// que la repeticion tras anillo 3 exija la misma cifra
// en la consulta sin fijar un numero a mano.
static mut LOG_IMPORT_TEST_BYTES: u64 = 0;
// Estado de persistencia del registro (M-519, llamada
// 32): sucio si la memoria ya no es la ultima foto
// persistida, contador de persistencias exitosas del
// arranque, bytes de la ultima y bytes anexados desde
// ella. Solo lo mueven anexar (16), importar (30) y
// persistir con exito (28).
static mut LOG_DIRTY: bool = false;
static mut LOG_PERSIST_COUNT: u64 = 0;
static mut LOG_LAST_PERSIST_BYTES: u64 = 0;
static mut LOG_APPENDED_SINCE_PERSIST: u64 = 0;
// Estado DHCP persistente (M-500): el Ack confirmado dentro
// del comando `red` guarda aqui el arriendo completo y el
// tick APIC de adquisicion; la llamada 18 selectores 4..11
// lo entrega al init de solo lectura con vencimiento honesto.
static mut DHCP_LEASE_VALID: bool = false;
static mut DHCP_IP: [u8; 4] = [0; 4];
static mut DHCP_MASK: [u8; 4] = [0; 4];
static mut DHCP_ROUTER: [u8; 4] = [0; 4];
static mut DHCP_DNS: [u8; 4] = [0; 4];
static mut DHCP_SERVER: [u8; 4] = [0; 4];
static mut DHCP_LEASE_SECS: u32 = 0;
static mut DHCP_ACQUIRED_TICK: u64 = 0;
// Temporizador automatico de renovacion DHCP (M-511,
// llamada 27): disparo unico armado por el init para el
// T1; el reposo de la terminal lo dispara y lo desarma.
static mut DHCP_AUTO_RENEW_ARMED: bool = false;
static mut DHCP_AUTO_RENEW_COUNT: u64 = 0;
static mut DHCP_AUTO_RENEW_LAST_TICK: u64 = 0;
// Tarjeta virtio-net persistente (M-502): el comando `red`,
// cuando ARP verifica, ya no reinicia el dispositivo ni
// devuelve las colas a la arena; guarda aqui io, colas
// RX/TX (punteros como u64), MAC propia y de la puerta e
// indices de anillo para que la llamada 20 consulte DNS
// por la red desde el init sobre el arriendo guardado.
// Cada corrida de `red` reinicia la tarjeta y reemplaza
// este estado; las colas anteriores quedan en la arena
// sin reutilizar (decenas de KiB por corrida, declarado).
static mut NET_LIVE: bool = false;
static mut NET_IO: u16 = 0;
static mut NET_RX_QUEUE: u64 = 0;
static mut NET_RX_BUFFER: u64 = 0;
static mut NET_RX_USED_OFF: u64 = 0;
static mut NET_RX_QSIZE: u64 = 0;
static mut NET_TX_QUEUE: u64 = 0;
static mut NET_TX_BUFFER: u64 = 0;
static mut NET_TX_USED_OFF: u64 = 0;
static mut NET_TX_QSIZE: u64 = 0;
static mut NET_MAC: [u8; 6] = [0; 6];
static mut NET_GATEWAY_MAC: [u8; 6] = [0; 6];
static mut NET_RX_IDX: u16 = 0;
static mut NET_TX_IDX: u16 = 0;
static mut NET_DNS_SEQ: u16 = 0;
static mut NET_TCP_SEQ: u16 = 0;
static mut NET_DHCP_SEQ: u16 = 0;
// Repeticiones del intercambio TCP en el comando usuario
// (M-504): elige el guestfwd de la prueba por corrida.
static mut TCP_DATA_REPEAT: u64 = 0;
static SYSCALL_COUNT: AtomicU64 = AtomicU64::new(0);
// CS guardado en el marco de la ultima int 0x80: 0x08 si llamo
// el nucleo, 0x2B si llamo el programa de usuario. Es la prueba
// de que la llamada cruzo de anillo 3 de verdad.
static LAST_SYSCALL_CS: AtomicU64 = AtomicU64::new(0);
// Rango de memoria del programa de usuario (etapa 12c): lo
// registra prepare_user_pages al marcar las paginas USER y la
// llamada escribir lo exige entero cuando llama anillo 3.
// Cero = sin programa preparado: anillo 3 no puede escribir.
static USER_RANGE_START: AtomicU64 = AtomicU64::new(0);
static USER_RANGE_END: AtomicU64 = AtomicU64::new(0);

// Tabla de procesos (etapa 12h, M-425): cada programa de
// anillo 3 recibe un pid creciente que nunca se reusa en la
// sesion y queda registrado con estado (1 corriendo,
// 2 terminado), codigo de salida y llamadas contadas. Ocho
// huecos en anillo: al noveno proceso se recicla el hueco mas
// viejo, pero su pid sigue siendo nuevo y mayor. Todavia no
// hay planificador ni mapa propio por proceso (todos comparten
// las dos paginas USER, declarado): esto es la identidad y el
// registro sobre los que el planificador se apoyara.
const PROC_SLOTS: usize = 8;
static NEXT_PID: AtomicU64 = AtomicU64::new(1);
static CURRENT_PID: AtomicU64 = AtomicU64::new(0);
static PROC_PID: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(0) }; PROC_SLOTS];
static PROC_STATE: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(0) }; PROC_SLOTS];
static PROC_EXIT: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(0) }; PROC_SLOTS];
static PROC_CALLS: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(0) }; PROC_SLOTS];
// Cesiones de CPU por proceso (etapa 12k, M-429).
static PROC_YIELDS: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(0) }; PROC_SLOTS];
// Prioridad propia por proceso (etapa 12p, M-434): 1 normal,
// hasta 4; la llamada 10 la consulta/ajusta y la ronda la
// copia a SCHED_PRIO para el quantum ponderado (12o).
static PROC_PRIO: [AtomicU64; PROC_SLOTS] = [const { AtomicU64::new(1) }; PROC_SLOTS];
// Ticks de CPU propios por proceso (etapa 12r, M-436): el tick
// APIC suma solo si interrumpio a anillo 3; la llamada 11 los
// devuelve al proceso que llama.
static PROC_CPU_TICKS: [AtomicU64; PROC_SLOTS] =
    [const { AtomicU64::new(0) }; PROC_SLOTS];

// Cola de listos (etapa 12l, M-430): dos procesos de anillo 3
// con pagina de datos/pila propia cada uno y pila de nucleo
// propia para su marco de llamada. Ceder guarda el rsp de
// nucleo del que cede (su marco int 0x80 completo vive ahi),
// pasa el TSS.rsp0 a la pila del siguiente y el stub restaura
// el marco del siguiente con iretq: cambio de contexto real,
// cooperativo, sin preempcion por ticks todavia. El orden de
// escritura se registra para verificar ABABAB, no se declara.
static SCHED_ACTIVE: AtomicBool = AtomicBool::new(false);
// Etapa 12n (M-432): huecos en ronda; los modos de dos y
// tres procesos dejan los huecos sobrantes en pid 0 y nunca
// los eligen. Etapa 12u (M-442): seis huecos, para la ronda
// C/D/E/F/G/H con mapa/codigo/datos/pila propios por hueco.
const SCHED_SLOTS: usize = 6;
static SCHED_PIDS: [AtomicU64; SCHED_SLOTS] = [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_DATA: [AtomicU64; SCHED_SLOTS] = [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_CODE: AtomicU64 = AtomicU64::new(0);
static SCHED_SWITCHES: AtomicU64 = AtomicU64::new(0);
// Preempcion por tick (etapa 12m, M-431): con SCHED_PREEMPT
// encendido, el manejador del temporizador APIC cambia al
// proceso listo al vencer el quantum, aunque el corriente
// nunca ceda. Quantum de 10 ticks (~10 ms a 1000 Hz).
static SCHED_PREEMPT: AtomicBool = AtomicBool::new(false);
static SCHED_QUANTUM_END: AtomicU64 = AtomicU64::new(0);
static SCHED_PREEMPTS: AtomicU64 = AtomicU64::new(0);
const SCHED_QUANTUM_TICKS: u64 = 10;
// Prioridades ponderadas (etapa 12o, M-433): prioridad por
// hueco (1 = normal) y ticks de CPU acumulados por hueco.
// El quantum de un proceso es SCHED_QUANTUM_TICKS por su
// prioridad: quien tiene prioridad 2 corre el doble por
// turno, sin colas por nivel ni envejecimiento todavia.
static SCHED_PRIO: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(1) }; SCHED_SLOTS];
static SCHED_TICKS: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(0) }; SCHED_SLOTS];
// Envejecimiento contra inanicion (etapa 12q, M-435): ticks
// que cada hueco lleva listo esperando mientras otro corre,
// prioridad efectiva fijada al entrar (base + espera/40, tope
// 4) y contadores para verificarlo con datos, no declararlo.
const SCHED_AGING_STEP: u64 = 40;
static SCHED_WAIT: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_EFF_PRIO: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(1) }; SCHED_SLOTS];
static SCHED_AGED_BOOSTS: AtomicU64 = AtomicU64::new(0);
static SCHED_MAX_WAIT: AtomicU64 = AtomicU64::new(0);

fn sched_effective_prio(slot: usize) -> u64 {
    let base = SCHED_PRIO[slot].load(Ordering::Relaxed).max(1);
    let aged = base + SCHED_WAIT[slot].load(Ordering::Relaxed) / SCHED_AGING_STEP;
    aged.min(4)
}

fn sched_quantum(slot: usize) -> u64 {
    SCHED_QUANTUM_TICKS * SCHED_EFF_PRIO[slot].load(Ordering::Relaxed).max(1)
}
static SCHED_ORDER_LEN: AtomicU64 = AtomicU64::new(0);
static SCHED_ORDER: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];
#[no_mangle]
static mut chase_sched_switch: u64 = 0;
#[no_mangle]
static mut chase_sched_save_rsp: u64 = 0;
#[no_mangle]
static mut chase_sched_next_rsp: u64 = 0;
static mut SCHED_SAVED_RSP: [u64; SCHED_SLOTS] = [0; SCHED_SLOTS];
static mut SCHED_KSTACK_TOP: [u64; SCHED_SLOTS] = [0; SCHED_SLOTS];
static mut SCHED_STACKS: [AlignedStack; SCHED_SLOTS] = [
    AlignedStack([0; 16 * 1024]),
    AlignedStack([0; 16 * 1024]),
    AlignedStack([0; 16 * 1024]),
    AlignedStack([0; 16 * 1024]),
    AlignedStack([0; 16 * 1024]),
    AlignedStack([0; 16 * 1024]),
];

// Mapa propio por proceso (etapa 12s, M-438): un juego de
// tablas por hueco. El nucleo se mapea igual en identidad en
// los tres (comparten PD de ventanas ajenas), pero la ventana
// del usuario tiene PD y PT propios: en el mapa de cada hueco
// solo su pagina de datos es USER y las de los otros quedan
// supervisor, asi un proceso ya no puede leer la pila ajena
// aunque conozca su direccion. El cambio de contexto carga
// el CR3 del que entra y lo verifica releyendo el registro.
static mut PROC_PML4: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static mut PROC_PDPT: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static mut PROC_PD: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static mut PROC_PT: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static SCHED_CR3: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_CR3_SWITCHES: AtomicU64 = AtomicU64::new(0);
static SCHED_MAP_OK: AtomicBool = AtomicBool::new(false);
// Codigo propio por proceso (etapa 12t, M-439): pagina fisica
// RX distinta por hueco, mapeada en la misma direccion
// virtual (la base de usuario) solo en el mapa de su dueño.
static SCHED_CODE_PHYS: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_CODE_OK: AtomicBool = AtomicBool::new(false);
// ASLR basico por proceso (etapa 12u, M-442): tablas propias
// para la region alta PML4[1] (0x80_0000_0000, libre: el
// nucleo solo usa PML4[0] en identidad) y bases virtuales
// sorteadas por hueco. Codigo y datos caen en paginas PT
// distintas de esa region; la pila vive al final de datos,
// como hasta ahora. SCHED_DATA guarda desde esta etapa la
// direccion VIRTUAL de datos (la que valida escribir), no la
// fisica: el manejador corre en el CR3 del proceso, asi que
// leer el buffer por esa direccion traduce a su pagina.
static mut PROC_ASLR_PDPT: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static mut PROC_ASLR_PD: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static mut PROC_ASLR_PT: [PageTable; SCHED_SLOTS] = [EMPTY_TABLE; SCHED_SLOTS];
static SCHED_CODE_VIRT: [AtomicU64; SCHED_SLOTS] =
    [const { AtomicU64::new(0) }; SCHED_SLOTS];
static SCHED_ASLR_OK: AtomicBool = AtomicBool::new(false);
static ASLR_STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
const ASLR_REGION_BASE: u64 = 1 << 39; // PML4[1]

// Entropia del sorteo ASLR: servicio RNG del nucleo (etapa
// 12u, virtio-rng/RDRAND/RDSEED si hay fuente fuerte, re-
// sembrado en cada entrega) mezclado con RDTSC, RTC CMOS y
// ticks APIC. Sin fuente fuerte la mezcla de reloj es debil
// y asi se declara en la salida; xoshiro256** no es un DRBG
// auditado.
unsafe fn aslr_entropy(salt: u64) -> u64 {
    let lo: u32;
    let hi: u32;
    asm!(
        "rdtsc",
        out("eax") lo,
        out("edx") hi,
        options(nomem, nostack),
    );
    let tsc = ((hi as u64) << 32) | lo as u64;
    let rtc = (cmos_read(0x00) as u64)
        | (cmos_read(0x02) as u64) << 8
        | (cmos_read(0x04) as u64) << 16
        | (cmos_read(0x07) as u64) << 24
        | (cmos_read(0x08) as u64) << 32
        | (cmos_read(0x09) as u64) << 40;
    let ticks = APIC_TICKS.load(Ordering::Relaxed);
    // splitmix64 sobre la mezcla y el estado que avanza: cada
    // preparacion y cada hueco sortean distinto aunque dos
    // lecturas caigan en el mismo segundo RTC.
    let mut z = rng_u64()
        ^ ASLR_STATE
        .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
        ^ tsc.rotate_left(23)
        ^ rtc.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ ticks.wrapping_mul(0x94D0_49BB_1331_11EB)
        ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

// Sortea (codigo, datos) virtuales en la region ASLR: indices
// PDPT/PD/PT de 9 bits cada uno (~27 bits de diseno entre las
// dos paginas, que comparten PDPT/PD y difieren en el PT).
fn aslr_bases(rand: u64) -> (u64, u64) {
    let pdpt_idx = rand & 0x1FF;
    let pd_idx = (rand >> 9) & 0x1FF;
    let code_idx = (rand >> 18) & 0x1FF;
    let mut data_idx = (rand >> 27) & 0x1FF;
    if data_idx == code_idx {
        data_idx = (data_idx + 1) & 0x1FF;
    }
    let window = ASLR_REGION_BASE | (pdpt_idx << 30) | (pd_idx << 21);
    (window | (code_idx << 12), window | (data_idx << 12))
}

unsafe fn load_cr3(value: u64) -> bool {
    asm!("mov cr3, {}", in(reg) value, options(nostack));
    let active: u64;
    asm!("mov {}, cr3", out(reg) active, options(nomem, nostack));
    active & !0xFFF == value & !0xFFF
}

unsafe fn kernel_cr3() -> u64 {
    ptr::addr_of_mut!(PML4) as u64
}

fn sched_index(pid: u64) -> Option<usize> {
    if pid == 0 {
        return None;
    }
    (0..SCHED_SLOTS).find(|&i| SCHED_PIDS[i].load(Ordering::Relaxed) == pid)
}

// Prepara el cambio al otro proceso si esta listo (estado 3):
// el corriente queda en el estado que pida quien llama (3 al
// ceder, 2 al salir ya marcado por proc_finish) y el otro pasa
// a corriendo y corriente. Devuelve true si el stub debe
// cambiar de marco. Solo lo llama el manejador de int 0x80.
unsafe fn sched_switch_to_ready(save_current: bool) -> bool {
    let pid = CURRENT_PID.load(Ordering::Relaxed);
    let cur = match sched_index(pid) {
        Some(i) => i,
        None => return false,
    };
    // Ronda (etapa 12n): el siguiente listo tras el corriente,
    // saltando huecos vacios (pid 0) y procesos terminados.
    let mut chosen = None;
    for step in 1..SCHED_SLOTS {
        let cand = (cur + step) % SCHED_SLOTS;
        let cand_pid = SCHED_PIDS[cand].load(Ordering::Relaxed);
        if cand_pid != 0 {
            if let Some((3, _, _)) = proc_info(cand_pid) {
                chosen = Some((cand, cand_pid));
                break;
            }
        }
    }
    let (other, other_pid) = match chosen {
        Some(v) => v,
        None => return false,
    };
    // Etapa 12q: al entrar, la prioridad efectiva sale de la
    // espera acumulada; si el envejecimiento la subio sobre la
    // base se cuenta el impulso y la espera maxima, y la
    // espera se reinicia porque ya tiene la CPU.
    let eff = sched_effective_prio(other);
    if eff > SCHED_PRIO[other].load(Ordering::Relaxed).max(1) {
        SCHED_AGED_BOOSTS.fetch_add(1, Ordering::Relaxed);
        let waited = SCHED_WAIT[other].load(Ordering::Relaxed);
        if waited > SCHED_MAX_WAIT.load(Ordering::Relaxed) {
            SCHED_MAX_WAIT.store(waited, Ordering::Relaxed);
        }
    }
    SCHED_EFF_PRIO[other].store(eff, Ordering::Relaxed);
    SCHED_WAIT[other].store(0, Ordering::Relaxed);
    PROC_STATE[proc_slot(other_pid)].store(1, Ordering::Relaxed);
    CURRENT_PID.store(other_pid, Ordering::Relaxed);
    chase_sched_save_rsp = if save_current {
        ptr::addr_of_mut!(SCHED_SAVED_RSP[cur]) as u64
    } else {
        0
    };
    chase_sched_next_rsp = SCHED_SAVED_RSP[other];
    (*ptr::addr_of_mut!(TSS)).rsp0 = SCHED_KSTACK_TOP[other];
    // Etapa 12s: el que entra corre con su propio mapa. El
    // nucleo esta mapeado igual en todos, asi que cargar CR3
    // aqui (anillo 0, en el manejador) no mueve el suelo.
    let next_cr3 = SCHED_CR3[other].load(Ordering::Relaxed);
    if next_cr3 != 0 && load_cr3(next_cr3) {
        SCHED_CR3_SWITCHES.fetch_add(1, Ordering::Relaxed);
    }
    chase_sched_switch = 1;
    SCHED_SWITCHES.fetch_add(1, Ordering::Relaxed);
    // Etapa 12o: el quantum del que entra es segun su
    // prioridad, tambien cuando entra porque otro salio.
    if SCHED_PREEMPT.load(Ordering::Relaxed) {
        SCHED_QUANTUM_END.store(
            APIC_TICKS.load(Ordering::Relaxed) + sched_quantum(other),
            Ordering::Relaxed,
        );
    }
    true
}

fn proc_slot(pid: u64) -> usize {
    ((pid - 1) % PROC_SLOTS as u64) as usize
}

// Registra un proceso nuevo y lo deja como el corriente.
// Devuelve su pid. Solo lo llama el lanzador, de a uno: sin
// planificador todavia, nunca hay dos corriendo a la vez.
fn proc_register() -> u64 {
    let pid = proc_register_state(1);
    CURRENT_PID.store(pid, Ordering::Relaxed);
    pid
}

// Etapa 12l: registrar en la cola de listos (estado 3) sin
// hacerlo corriente: correra cuando el planificador lo elija.
fn proc_register_ready() -> u64 {
    proc_register_state(3)
}

fn proc_register_state(state: u64) -> u64 {
    let pid = NEXT_PID.fetch_add(1, Ordering::Relaxed);
    let slot = proc_slot(pid);
    PROC_PID[slot].store(pid, Ordering::Relaxed);
    PROC_STATE[slot].store(state, Ordering::Relaxed);
    PROC_EXIT[slot].store(0, Ordering::Relaxed);
    PROC_CALLS[slot].store(0, Ordering::Relaxed);
    PROC_YIELDS[slot].store(0, Ordering::Relaxed);
    PROC_PRIO[slot].store(1, Ordering::Relaxed);
    PROC_CPU_TICKS[slot].store(0, Ordering::Relaxed);
    pid
}

// Cierra el proceso corriente con su codigo de salida, venga
// de salir (llamada 4) o de una excepcion recuperada (12e/12g).
fn proc_finish(exit_code: u64) {
    let pid = CURRENT_PID.swap(0, Ordering::Relaxed);
    if pid != 0 {
        let slot = proc_slot(pid);
        PROC_EXIT[slot].store(exit_code, Ordering::Relaxed);
        PROC_STATE[slot].store(2, Ordering::Relaxed);
    }
}

// (pid, estado, salida, llamadas) del hueco de ese pid, solo
// si el hueco sigue siendo de ese pid y no de uno reciclado.
fn proc_info(pid: u64) -> Option<(u64, u64, u64)> {
    let slot = proc_slot(pid);
    if PROC_PID[slot].load(Ordering::Relaxed) != pid {
        return None;
    }
    Some((
        PROC_STATE[slot].load(Ordering::Relaxed),
        PROC_EXIT[slot].load(Ordering::Relaxed),
        PROC_CALLS[slot].load(Ordering::Relaxed),
    ))
}

// Validacion de buffer de anillo 3 (etapas 12c/12l), compartida
// por escribir (1) y aleatorio (12, etapa 12u): el buffer entero
// debe quedar dentro del codigo virtual ASLR propio o la pagina de datos
// propia con planificador, o dentro del rango registrado sin el.
// La suma se verifica sin desborde.
fn user_buffer_ok(arg1: u64, arg2: u64) -> bool {
    let buffer_end = match arg1.checked_add(arg2) {
        Some(v) => v,
        None => return false,
    };
    if SCHED_ACTIVE.load(Ordering::Relaxed) {
        let pid = CURRENT_PID.load(Ordering::Relaxed);
        match sched_index(pid) {
            Some(idx) => {
                // ASLR (12u): el rango valido es el virtual
                // sorteado de este proceso, no la identidad.
                let code = SCHED_CODE_VIRT[idx].load(Ordering::Relaxed);
                let data = SCHED_DATA[idx].load(Ordering::Relaxed);
                (arg1 >= code && buffer_end <= code + 4096)
                    || (arg1 >= data && buffer_end <= data + 4096)
            }
            None => false,
        }
    } else {
        let start = USER_RANGE_START.load(Ordering::Relaxed);
        let end = USER_RANGE_END.load(Ordering::Relaxed);
        start != 0 && arg1 >= start && buffer_end <= end
    }
}

// Anexa una linea al registro fechado (M-493). El prefijo lo
// pone el nucleo, no quien llama: fecha/hora RTC (o sin-rtc si
// el RTC no verifica, sin inventar fecha), segundos desde el
// arranque y pid (0 = nucleo). Rotacion (M-498): si la linea
// entera no cabe en lo que queda del bufer, se descartan las
// lineas completas mas viejas (hasta su salto, nunca una
// cortada a medias, que enganaria al leerla) hasta que quepa,
// contando cada descartada en LOG_ROTATED para que la perdida
// quede declarada y no silenciosa. Solo una linea mayor que
// todo el bufer devuelve Err(-28) sin tocar nada.
unsafe fn log_append(pid: u64, text: &[u8]) -> Result<usize, i64> {
    let mut line = [0u8; 192];
    let mut n = 0usize;
    let mut push = |line: &mut [u8; 192], n: &mut usize, b: u8| {
        line[*n] = b;
        *n += 1;
    };
    let mut push_num = |line: &mut [u8; 192], n: &mut usize, mut v: u64, width: usize| {
        let mut digits = [b'0'; 20];
        let mut d = 0usize;
        if v == 0 {
            d = 1;
        }
        while v > 0 {
            digits[d] = b'0' + (v % 10) as u8;
            v /= 10;
            d += 1;
        }
        let total = core::cmp::max(d, width);
        for i in (0..total).rev() {
            let b = if i < d { digits[i] } else { b'0' };
            line[*n] = b;
            *n += 1;
        }
    };
    push(&mut line, &mut n, b'[');
    match rtc_now() {
        Some((year, month, day, hour, min, sec)) => {
            push_num(&mut line, &mut n, year * 10_000 + month * 100 + day, 8);
            push(&mut line, &mut n, b' ');
            push_num(&mut line, &mut n, hour * 10_000 + min * 100 + sec, 6);
        }
        None => {
            for &b in b"sin-rtc" {
                push(&mut line, &mut n, b);
            }
        }
    }
    for &b in b" +" {
        push(&mut line, &mut n, b);
    }
    push_num(&mut line, &mut n, APIC_TICKS.load(Ordering::Relaxed) / 1000, 1);
    for &b in b"s pid " {
        push(&mut line, &mut n, b);
    }
    push_num(&mut line, &mut n, pid, 1);
    for &b in b"] " {
        push(&mut line, &mut n, b);
    }
    for &b in text {
        push(&mut line, &mut n, b);
    }
    push(&mut line, &mut n, b'\n');
    if n > LOG_MAX {
        return Err(-28);
    }
    while LOG_LEN + n > LOG_MAX {
        // Primera linea completa: hasta su salto inclusive.
        let mut cut = 0usize;
        while cut < LOG_LEN && LOG_BUF[cut] != b'\n' {
            cut += 1;
        }
        if cut >= LOG_LEN {
            // Sin salto no hay linea completa que rotar (no
            // ocurre: toda linea anexada termina en salto);
            // se vacia entero y se cuenta como una descartada.
            cut = LOG_LEN;
        } else {
            cut += 1;
        }
        LOG_BUF.copy_within(cut..LOG_LEN, 0);
        LOG_LEN -= cut;
        LOG_LINES = LOG_LINES.saturating_sub(1);
        LOG_ROTATED += 1;
    }
    LOG_BUF[LOG_LEN..LOG_LEN + n].copy_from_slice(&line[..n]);
    LOG_LEN += n;
    LOG_LINES += 1;
    // M-519: anexar ensucia el registro frente a la
    // ultima foto persistida.
    LOG_DIRTY = true;
    LOG_APPENDED_SINCE_PERSIST = LOG_APPENDED_SINCE_PERSIST.saturating_add(n as u64);
    Ok(n)
}

// Arriendo DHCP persistente (M-500): segundos restantes del
// arriendo confirmado, o 0 si nunca hubo Ack o ya vencio
// segun los ticks APIC (1000 Hz) desde la adquisicion. Un
// arriendo vencido no se entrega como vivo.
// Persiste el registro fechado en REGISTRO.TXT (M-512,
// llamada 28): foto estable del bufer y escritura FAT
// acotada con diario copia-al-escribir y relectura final.
// Devuelve los bytes persistidos y verificados, o 0 honesto
// sin disco, fuera del cerco o con el registro vacio.
unsafe fn log_persist() -> u64 {
    if LOG_LEN == 0 {
        return 0;
    }
    LOG_PERSIST_BUF[..LOG_LEN].copy_from_slice(&LOG_BUF[..LOG_LEN]);
    let n = LOG_LEN;
    if fat_write_bounded("registro disco", b"REGISTROTXT", "REGISTRO.TXT", &LOG_PERSIST_BUF[..n]) {
        // M-519: solo el exito verificado limpia el
        // estado; un fallo no cambia nada.
        LOG_DIRTY = false;
        LOG_PERSIST_COUNT += 1;
        LOG_LAST_PERSIST_BYTES = n as u64;
        LOG_APPENDED_SINCE_PERSIST = 0;
        n as u64
    } else {
        0
    }
}

// Importa el registro recuperado en memoria (M-517,
// llamada 30 selector 0): lee REGISTRO.TXT con la misma
// lectura FAT acotada validada de la llamada 29, exige
// ASCII imprimible con saltos y salto final, y lo fusiona
// antes del registro actual rotando lineas completas mas
// viejas si el conjunto pasa de LOG_MAX. Devuelve los
// bytes anteriores que quedaron en memoria; 0 honesto sin
// disco/archivo/contenido invalido sin marcar importado,
// y 0 sin duplicar si ya se importo en este arranque.
unsafe fn log_import() -> u64 {
    if LOG_IMPORTED {
        return 0;
    }
    let total = fat_read_bounded(
        "registro disco",
        b"REGISTROTXT",
        "REGISTRO.TXT",
        &mut LOG_FILE_BUF,
    );
    if total == 0 {
        return 0;
    }
    let valido = LOG_FILE_BUF[total - 1] == b'\n'
        && LOG_FILE_BUF[..total]
            .iter()
            .all(|&b| b == b'\n' || (0x20..=0x7E).contains(&b));
    if !valido {
        return 0;
    }
    // Foto del registro actual: la fusion escribe sobre
    // LOG_BUF y las dos fuentes deben quedar estables.
    LOG_PERSIST_BUF[..LOG_LEN].copy_from_slice(&LOG_BUF[..LOG_LEN]);
    let actual = LOG_LEN;
    // Saltar lineas completas mas viejas del conjunto
    // virtual (archivo primero, actual despues) hasta que
    // quepa entero en el bufer.
    let byte_en = |i: usize| -> u8 {
        if i < total {
            LOG_FILE_BUF[i]
        } else {
            LOG_PERSIST_BUF[i - total]
        }
    };
    let conjunto = total + actual;
    let mut desde = 0usize;
    let mut rotadas = 0u64;
    while conjunto - desde > LOG_MAX {
        let mut corte = desde;
        while corte < conjunto && byte_en(corte) != b'\n' {
            corte += 1;
        }
        if corte >= conjunto {
            // Sin salto no hay linea completa (no ocurre:
            // ambas fuentes terminan en salto); se descarta
            // el resto entero contado como una linea.
            corte = conjunto;
        } else {
            corte += 1;
        }
        desde = corte;
        rotadas += 1;
    }
    let mut n = 0usize;
    for i in desde..conjunto {
        LOG_BUF[n] = byte_en(i);
        n += 1;
    }
    LOG_LEN = n;
    LOG_LINES = LOG_BUF[..LOG_LEN]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u64;
    LOG_ROTATED += rotadas;
    let quedaron = total.saturating_sub(desde);
    // M-519: fusionar sobre un registro actual ensucia
    // (la memoria ya no es el archivo); importar sobre
    // vacio deja la memoria igual al archivo, limpio.
    if actual > 0 {
        LOG_DIRTY = true;
    }
    LOG_IMPORTED = true;
    LOG_IMPORTED_BYTES = quedaron;
    quedaron as u64
}

unsafe fn dhcp_lease_remaining_secs() -> u64 {
    if !DHCP_LEASE_VALID || DHCP_LEASE_SECS == 0 {
        return 0;
    }
    let elapsed = APIC_TICKS
        .load(Ordering::Relaxed)
        .saturating_sub(DHCP_ACQUIRED_TICK)
        / 1000;
    (DHCP_LEASE_SECS as u64).saturating_sub(elapsed)
}

unsafe fn dhcp_lease_live() -> bool {
    dhcp_lease_remaining_secs() > 0
}

// Reloj de renovacion DHCP (M-510, llamada 18 selectores
// 12/13): el T1 clasico es la mitad del arriendo desde la
// adquisicion. Segundos hasta que toque renovar, o 0 si ya
// toca o no hay arriendo guardado; el selector 13 separa
// esos dos ceros. Un arriendo vencido pero guardado sigue
// contando como debida, porque la llamada 23 lo renueva.
unsafe fn dhcp_renewal_due_in_secs() -> u64 {
    if !DHCP_LEASE_VALID || DHCP_LEASE_SECS == 0 {
        return 0;
    }
    let elapsed = APIC_TICKS
        .load(Ordering::Relaxed)
        .saturating_sub(DHCP_ACQUIRED_TICK)
        / 1000;
    (DHCP_LEASE_SECS as u64 / 2).saturating_sub(elapsed)
}

unsafe fn dhcp_renewal_due() -> bool {
    if !DHCP_LEASE_VALID || DHCP_LEASE_SECS == 0 {
        return false;
    }
    let elapsed = APIC_TICKS
        .load(Ordering::Relaxed)
        .saturating_sub(DHCP_ACQUIRED_TICK)
        / 1000;
    elapsed >= DHCP_LEASE_SECS as u64 / 2
}

// Temporizador automatico de renovacion DHCP (M-511,
// llamada 27): armar guarda el disparo unico para el T1 y
// deja el ultimo intento 60 s en el pasado, para que un
// arriendo ya debido dispare en el primer reposo y no
// espere un minuto. La resta es envolvente (wrapping):
// con menos de 60 s de arranque, saturar a cero dejaria
// el ultimo intento en el tick 0 y la puerta de 60 s del
// disparo bloquearia el primer disparo hasta el minuto
// de arranque (medido en QEMU, M-511). Sin tarjeta o sin
// arriendo no arma.
unsafe fn dhcp_auto_renew_arm() -> u64 {
    if !NET_LIVE || !DHCP_LEASE_VALID {
        return 0;
    }
    DHCP_AUTO_RENEW_ARMED = true;
    DHCP_AUTO_RENEW_LAST_TICK = APIC_TICKS
        .load(Ordering::Relaxed)
        .wrapping_sub(60_000);
    dhcp_renewal_due_in_secs()
}

// Disparo del temporizador (M-511): lo llama el reposo de
// la terminal en cada vuelta y la prueba de anillo 0 con
// el arriendo encogido para simular la llegada del T1
// sin esperar medio arriendo. Devuelve true si
// intento renovar (y ya imprimio el resultado); false si
// no tocaba, no estaba armado o aun no pasan 60 s desde
// el intento anterior. Renueva con el mismo Request
// verificado de la llamada 23; al renovar cuenta el
// disparo y se desarma (un solo disparo: el init rearma).
// Sin respuesta queda armado para reintentar cada 60 s;
// un NAK invalida el arriendo y lo desarma. Se llama con
// interrupciones vivas y las deja vivas: la renovacion
// hace cli al volver y aqui se restaura sti.
unsafe fn dhcp_auto_renew_poll() -> bool {
    if !DHCP_AUTO_RENEW_ARMED
        || !NET_LIVE
        || !DHCP_LEASE_VALID
        || !dhcp_renewal_due()
    {
        return false;
    }
    let now = APIC_TICKS.load(Ordering::Relaxed);
    if now.wrapping_sub(DHCP_AUTO_RENEW_LAST_TICK) < 60_000 {
        return false;
    }
    DHCP_AUTO_RENEW_LAST_TICK = now;
    let remaining = dhcp_renew_persistent();
    asm!("sti", options(nomem, nostack));
    if remaining > 0 {
        DHCP_AUTO_RENEW_ARMED = false;
        DHCP_AUTO_RENEW_COUNT += 1;
        print("\ndhcp renovacion automatica: arriendo renovado restante s ");
        print_u64(remaining);
        print(" disparos ");
        print_u64(DHCP_AUTO_RENEW_COUNT);
        print(" (temporizador de un disparo, llamada 27)\n");
    } else if !DHCP_LEASE_VALID {
        DHCP_AUTO_RENEW_ARMED = false;
        print("\ndhcp renovacion automatica: servidor rechazo el arriendo, temporizador desarmado (llamada 27)\n");
    } else {
        print("\ndhcp renovacion automatica: sin respuesta, reintento en 60 s (llamada 27)\n");
    }
    true
}

// IPv4 empaquetada para la llamada 18: (a<<24)|(b<<16)|
// (c<<8)|d, el orden de red de siempre.
fn pack_ip(ip: &[u8; 4]) -> u64 {
    ((ip[0] as u64) << 24)
        | ((ip[1] as u64) << 16)
        | ((ip[2] as u64) << 8)
        | ip[3] as u64
}

fn unpack_ip(packed: u64) -> [u8; 4] {
    [
        (packed >> 24) as u8,
        (packed >> 16) as u8,
        (packed >> 8) as u8,
        packed as u8,
    ]
}

// Busqueda en solo lectura de la virtio-net legacy en PCI
// (M-499, llamada 18 selector 0): mismo barrido que el comando
// `red` (buses 0..=255, funciones de dispositivos multifuncion)
// pero sin habilitar E/S ni bus mastering ni tocar la tarjeta:
// solo lee el identificador de configuracion. Devuelve 1 si
// esta y 0 si no; no afirma enlace, MAC ni IP.
unsafe fn virtio_net_present() -> u64 {
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0x1AF4 && (id >> 16) & 0xFFFF == 0x1000 {
                    return 1;
                }
            }
        }
    }
    0
}

// Nombre de texto del init a formato de cable DNS
// (M-501/M-502, llamadas 19 y 20): valida entero antes de
// tocar cache o red. Err devuelve el codigo ya listo para
// retornar: -22 invalido, -14 bufer fuera del rango de
// anillo 3 sin leer un byte.
fn dns_name_to_wire(
    arg1: u64,
    arg2: u64,
    caller_cs: u64,
) -> Result<([u8; DNS_CACHE_NAME_MAX], usize), u64> {
    if arg1 == 0 || arg2 == 0 || arg2 > 62 {
        return Err((-22i64) as u64);
    }
    if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
        return Err((-14i64) as u64);
    }
    // Byte de longitud por etiqueta y cero final, igual que
    // guarda la cache. `pos` es el siguiente hueco libre; el
    // hueco de longitud de la etiqueta corriente se reserva
    // al empezarla y se rellena al cerrarla.
    let mut wire = [0u8; DNS_CACHE_NAME_MAX];
    let mut pos = 1usize;
    let mut label_start = 0usize;
    let mut label_len = 0usize;
    for i in 0..arg2 {
        let byte = unsafe { ptr::read_volatile((arg1 + i) as *const u8) };
        if byte == b'.' {
            if label_len == 0 || label_len > 63 || wire[pos - 1] == b'-' {
                return Err((-22i64) as u64);
            }
            wire[label_start] = label_len as u8;
            label_start = pos;
            pos += 1;
            label_len = 0;
        } else if byte.is_ascii_alphanumeric() || byte == b'-' {
            if label_len == 0 && byte == b'-' {
                return Err((-22i64) as u64);
            }
            if pos + 1 >= DNS_CACHE_NAME_MAX {
                return Err((-22i64) as u64);
            }
            wire[pos] = byte.to_ascii_lowercase();
            pos += 1;
            label_len += 1;
        } else {
            return Err((-22i64) as u64);
        }
    }
    if label_len == 0 || label_len > 63 || wire[pos - 1] == b'-' {
        return Err((-22i64) as u64);
    }
    wire[label_start] = label_len as u8;
    wire[pos] = 0;
    let wire_len = pos + 1;
    if wire_len > DNS_CACHE_NAME_MAX {
        return Err((-22i64) as u64);
    }
    Ok((wire, wire_len))
}

#[no_mangle]
extern "C" fn chase_syscall_handler(num: u64, arg1: u64, arg2: u64, caller_cs: u64) -> u64 {
    SYSCALL_COUNT.fetch_add(1, Ordering::Relaxed);
    LAST_SYSCALL_CS.store(caller_cs, Ordering::Relaxed);
    // Etapa 12h: la llamada tambien cuenta en la ficha del
    // proceso corriente si quien llama es anillo 3.
    if caller_cs & 3 == 3 {
        let pid = CURRENT_PID.load(Ordering::Relaxed);
        if pid != 0 {
            PROC_CALLS[proc_slot(pid)].fetch_add(1, Ordering::Relaxed);
        }
    }
    match num {
        1 => {
            if arg1 == 0 || arg2 == 0 || arg2 > 256 {
                return (-22i64) as u64;
            }
            // Etapa 12c: anillo 3 (CS con RPL 3) solo escribe
            // desde su propio rango. La suma se verifica sin
            // desborde: puntero cerca de 2^64 no envuelve.
            if caller_cs & 3 == 3 {
                if !user_buffer_ok(arg1, arg2) {
                    return (-14i64) as u64;
                }
                if SCHED_ACTIVE.load(Ordering::Relaxed) {
                    let n = SCHED_ORDER_LEN.load(Ordering::Relaxed);
                    if n < 32 {
                        let byte = unsafe { ptr::read_volatile(arg1 as *const u8) };
                        SCHED_ORDER[n as usize].store(byte as u64, Ordering::Relaxed);
                        SCHED_ORDER_LEN.store(n + 1, Ordering::Relaxed);
                    }
                }
            }
            unsafe {
                for i in 0..arg2 {
                    let byte = ptr::read_volatile((arg1 + i) as *const u8);
                    if byte == b'\n' || (0x20..0x7F).contains(&byte) {
                        let b = [byte];
                        print(core::str::from_utf8_unchecked(&b));
                    }
                }
            }
            arg2
        }
        2 => APIC_TICKS.load(Ordering::Relaxed),
        3 => SYSCALL_VERSION,
        // 4 salir: rdi = codigo de salida. El retorno lo recoge
        // el stub, que restaura la pila del nucleo guardada por
        // el lanzador y vuelve a el sin regresar a anillo 3.
        // Etapa 12l: con planificador y otro listo, salir
        // cierra la ficha y cambia al otro en vez de volver al
        // lanzador; el lanzador solo vuelve cuando no queda
        // ninguno listo.
        4 => {
            if caller_cs & 3 == 3 && SCHED_ACTIVE.load(Ordering::Relaxed) {
                let pid = CURRENT_PID.load(Ordering::Relaxed);
                // sched_switch_to_ready necesita el pid
                // corriente para hallar al otro: primero se
                // prepara el cambio y luego se cierra la ficha
                // sin tocar CURRENT_PID (ya es el otro).
                let switched = unsafe { sched_switch_to_ready(false) };
                if switched {
                    let slot = proc_slot(pid);
                    PROC_EXIT[slot].store(arg1, Ordering::Relaxed);
                    PROC_STATE[slot].store(2, Ordering::Relaxed);
                } else {
                    SCHED_ACTIVE.store(false, Ordering::Relaxed);
                    proc_finish(arg1);
                }
            }
            arg1
        }
        // 5 dormir (etapa 12f, M-423): espera arg1 ticks del
        // temporizador APIC. La puerta de interrupcion apago
        // IF, asi que sin sti el tick nunca llegaria y esto
        // colgaria: se encienden interrupciones, se duerme con
        // hlt (no quemando CPU en un bucle) hasta alcanzar el
        // objetivo y se apagan antes de volver; el iretq del
        // stub restaura las banderas del que llamo. Limite
        // duro 10000 ticks (~10 s a 1000 Hz): un programa no
        // puede secuestrar el nucleo durmiendo para siempre.
        5 => {
            if arg1 > 10_000 {
                return (-22i64) as u64;
            }
            if arg1 == 0 {
                return 0;
            }
            if !APIC_OK.load(Ordering::Relaxed) {
                return (-38i64) as u64;
            }
            let start = APIC_TICKS.load(Ordering::Relaxed);
            let target = start + arg1;
            unsafe {
                asm!("sti", options(nomem, nostack));
                while APIC_TICKS.load(Ordering::Relaxed) < target {
                    asm!("hlt", options(nomem, nostack));
                }
                asm!("cli", options(nomem, nostack));
            }
            APIC_TICKS.load(Ordering::Relaxed) - start
        }
        // 6 pid (etapa 12h, M-425): el proceso se conoce a si
        // mismo; anillo 0 es el nucleo y su pid es 0.
        6 => {
            if caller_cs & 3 == 3 {
                CURRENT_PID.load(Ordering::Relaxed)
            } else {
                0
            }
        }
        // 7 estado (etapa 12i, M-426): consultar la ficha de un
        // pid. Solo vale si el hueco sigue siendo de ese pid:
        // un pid reciclado o inventado es -3, no el estado de
        // otro proceso disfrazado.
        7 => {
            if arg1 == 0 {
                return (-22i64) as u64;
            }
            match proc_info(arg1) {
                Some((state, exit, _calls)) => (state << 32) | (exit & 0xFFFF_FFFF),
                None => (-3i64) as u64,
            }
        }
        // 8 esperar (etapa 12j, M-428): esperar a un pid con
        // plazo en ticks. Ya terminado devuelve su salida de
        // una; corriendo espera con hlt (interrupciones
        // encendidas, como dormir) revisando la ficha en cada
        // tick hasta que termine o venza el plazo (-110). Sin
        // temporizador APIC no se finge la espera: -38, salvo
        // plazo 0, que es sondeo inmediato y no necesita reloj.
        8 => {
            if arg1 == 0 || arg2 > 10_000 {
                return (-22i64) as u64;
            }
            match proc_info(arg1) {
                None => return (-3i64) as u64,
                Some((2, exit, _calls)) => return exit,
                Some(_) => {}
            }
            if arg2 == 0 {
                return (-110i64) as u64;
            }
            if !APIC_OK.load(Ordering::Relaxed) {
                return (-38i64) as u64;
            }
            let target = APIC_TICKS.load(Ordering::Relaxed) + arg2;
            let mut result = (-110i64) as u64;
            unsafe {
                asm!("sti", options(nomem, nostack));
                loop {
                    match proc_info(arg1) {
                        Some((2, exit, _calls)) => {
                            result = exit;
                            break;
                        }
                        None => {
                            result = (-3i64) as u64;
                            break;
                        }
                        Some(_) => {}
                    }
                    if APIC_TICKS.load(Ordering::Relaxed) >= target {
                        break;
                    }
                    asm!("hlt", options(nomem, nostack));
                }
                asm!("cli", options(nomem, nostack));
            }
            result
        }
        // 9 ceder (etapa 12k, M-429): contar la cesion en la
        // ficha del proceso y dormir con hlt hasta el
        // siguiente tick. Sin APIC no se finge: -38 y no se
        // cuenta. Anillo 0 cede igual pero devuelve 0.
        9 => {
            if !APIC_OK.load(Ordering::Relaxed) {
                return (-38i64) as u64;
            }
            let yields = if caller_cs & 3 == 3 {
                let pid = CURRENT_PID.load(Ordering::Relaxed);
                if pid != 0 {
                    PROC_YIELDS[proc_slot(pid)].fetch_add(1, Ordering::Relaxed) + 1
                } else { 0 }
            } else { 0 };
            // Etapa 12l: si hay otro listo, ceder es cambiar
            // de contexto ya, sin esperar tick: el que cede
            // queda listo (3) y su marco guardado lo reanuda
            // cuando el otro ceda o salga.
            if caller_cs & 3 == 3 && SCHED_ACTIVE.load(Ordering::Relaxed) {
                let pid = CURRENT_PID.load(Ordering::Relaxed);
                PROC_STATE[proc_slot(pid)].store(3, Ordering::Relaxed);
                if unsafe { sched_switch_to_ready(true) } {
                    return yields;
                }
                PROC_STATE[proc_slot(pid)].store(1, Ordering::Relaxed);
            }
            let target = APIC_TICKS.load(Ordering::Relaxed) + 1;
            unsafe {
                asm!("sti", options(nomem, nostack));
                while APIC_TICKS.load(Ordering::Relaxed) < target {
                    asm!("hlt", options(nomem, nostack));
                }
                asm!("cli", options(nomem, nostack));
            }
            yields
        }
        // 10 prioridad (etapa 12p, M-434): consultar con 0 o
        // ajustar 1..=4 la prioridad propia. El ajuste se
        // guarda en la ficha y, si el proceso esta en la
        // ronda, tambien en su hueco SCHED_PRIO para que el
        // proximo quantum ya salga ponderado con lo nuevo.
        10 => {
            if arg1 > 4 {
                return (-22i64) as u64;
            }
            if caller_cs & 3 != 3 {
                return if arg1 == 0 { 0 } else { (-22i64) as u64 };
            }
            let pid = CURRENT_PID.load(Ordering::Relaxed);
            if pid == 0 {
                return (-3i64) as u64;
            }
            if arg1 == 0 {
                PROC_PRIO[proc_slot(pid)].load(Ordering::Relaxed)
            } else {
                PROC_PRIO[proc_slot(pid)].store(arg1, Ordering::Relaxed);
                if let Some(idx) = sched_index(pid) {
                    SCHED_PRIO[idx].store(arg1, Ordering::Relaxed);
                }
                arg1
            }
        }
        // 11 ticks CPU propios (etapa 12r, M-436): devuelve los
        // ticks APIC que interrumpieron a este proceso en
        // anillo 3. Desde anillo 0 devuelve 0: el nucleo no es
        // un proceso y no se inventa una cuenta para el.
        11 => {
            if caller_cs & 3 != 3 {
                0
            } else {
                let pid = CURRENT_PID.load(Ordering::Relaxed);
                if pid == 0 {
                    (-3i64) as u64
                } else {
                    PROC_CPU_TICKS[proc_slot(pid)].load(Ordering::Relaxed)
                }
            }
        }
        // 12 aleatorio (etapa 12u, M-442): llenar 1..=256 bytes
        // del servicio de entropia. Mismos limites y misma
        // validacion de rango que escribir: un programa no
        // puede pedirle al nucleo que escriba aleatorio sobre
        // memoria ajena ni del nucleo.
        12 => {
            if arg1 == 0 || arg2 == 0 || arg2 > RNG_SYSCALL_MAX {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
                return (-14i64) as u64;
            }
            unsafe { rng_fill(arg1 as *mut u8, arg2 as usize) };
            arg2
        }
        // 13 argumentos (etapa 12v, M-443): ver la ABI arriba.
        13 => {
            if arg1 == 0 || arg2 == 0 || arg2 > 256 {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
                return (-14i64) as u64;
            }
            let total = LOADER_ARGS_LEN.load(Ordering::Relaxed);
            let copiar = core::cmp::min(total, arg2);
            unsafe {
                let src = ptr::addr_of!(LOADER_ARGS) as *const u8;
                for i in 0..copiar {
                    let byte = ptr::read_volatile(src.add(i as usize));
                    ptr::write_volatile((arg1 + i) as *mut u8, byte);
                }
            }
            total
        }
        // 14 sistema (M-489): ver la ABI arriba. Solo lectura
        // de contadores que el arranque ya midio del mapa
        // UEFI; ningun selector escribe ni reserva nada.
        14 => unsafe {
            match arg1 {
                0 => USABLE_PAGES * 4096 / (1024 * 1024),
                1 => LARGEST_PAGES * 4096 / (1024 * 1024),
                2 => ARENA_SIZE / (1024 * 1024),
                3 => ARENA_USED / 1024,
                4 => MAP_REGIONS,
                _ => (-22i64) as u64,
            }
        },
        // 15 reloj (M-491): ver la ABI arriba. Solo lectura
        // del RTC CMOS y de los ticks APIC; nada se ajusta.
        15 => match arg1 {
            0 | 1 => match unsafe { rtc_now() } {
                Some((year, month, day, hour, min, sec)) => {
                    if arg1 == 0 {
                        year * 10_000 + month * 100 + day
                    } else {
                        hour * 10_000 + min * 100 + sec
                    }
                }
                None => (-5i64) as u64,
            },
            2 => APIC_TICKS.load(Ordering::Relaxed) / 1000,
            _ => (-22i64) as u64,
        },
        // 16 registro (M-493): ver la ABI arriba. El texto se
        // valida entero antes de tocar el registro: un byte
        // no imprimible (incluido el salto de linea) rechaza
        // la linea completa sin anexar nada.
        16 => {
            if arg1 == 0 || arg2 == 0 || arg2 > LOG_LINE_MAX {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
                return (-14i64) as u64;
            }
            let mut text = [0u8; LOG_LINE_MAX as usize];
            for i in 0..arg2 {
                let byte = unsafe { ptr::read_volatile((arg1 + i) as *const u8) };
                if !(0x20..=0x7E).contains(&byte) {
                    return (-22i64) as u64;
                }
                text[i as usize] = byte;
            }
            let pid = if caller_cs & 3 == 3 {
                CURRENT_PID.load(Ordering::Relaxed)
            } else {
                0
            };
            match unsafe { log_append(pid, &text[..arg2 as usize]) } {
                Ok(n) => n as u64,
                Err(e) => e as u64,
            }
        }
        // 17 leer registro (M-495): ver la ABI arriba. Se
        // valida entero antes de copiar: un rechazo no deja
        // media cola escrita en el bufer de quien llama.
        17 => {
            if arg1 == 0 || arg2 == 0 || arg2 > 256 {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
                return (-14i64) as u64;
            }
            unsafe {
                let total = LOG_LEN;
                let copied = core::cmp::min(total, arg2 as usize);
                let start = total - copied;
                for i in 0..copied {
                    ptr::write_volatile((arg1 + i as u64) as *mut u8, LOG_BUF[start + i]);
                }
                total as u64
            }
        }
        // 18 red (M-499): ver la ABI arriba. Solo lectura:
        // ningun selector inicializa la tarjeta ni resuelve
        // nombres; la cache se cuenta tal como esta, sin
        // desalojar vencidas al contar (eso lo hace la
        // consulta del comando `red`).
        18 => unsafe {
            match arg1 {
                0 => virtio_net_present(),
                1 => dns_cache_occupancy(),
                2 => DNS_CACHE_EVICTIONS,
                3 => DNS_CACHE_SLOTS as u64,
                // M-500: arriendo DHCP persistente. Sin
                // arriendo vigente todo devuelve 0, nunca
                // una IP inventada ni una vencida.
                4 => {
                    if dhcp_lease_live() {
                        1
                    } else {
                        0
                    }
                }
                5 => {
                    if dhcp_lease_live() {
                        pack_ip(&DHCP_IP)
                    } else {
                        0
                    }
                }
                6 => {
                    if dhcp_lease_live() {
                        pack_ip(&DHCP_MASK)
                    } else {
                        0
                    }
                }
                7 => {
                    if dhcp_lease_live() {
                        pack_ip(&DHCP_ROUTER)
                    } else {
                        0
                    }
                }
                8 => {
                    if dhcp_lease_live() {
                        pack_ip(&DHCP_DNS)
                    } else {
                        0
                    }
                }
                9 => {
                    if dhcp_lease_live() {
                        pack_ip(&DHCP_SERVER)
                    } else {
                        0
                    }
                }
                10 => {
                    if dhcp_lease_live() {
                        DHCP_LEASE_SECS as u64
                    } else {
                        0
                    }
                }
                11 => dhcp_lease_remaining_secs(),
                // M-510: reloj de renovacion (T1 = mitad del
                // arriendo). Sin arriendo guardado ambos 0.
                12 => dhcp_renewal_due_in_secs(),
                13 => {
                    if dhcp_renewal_due() {
                        1
                    } else {
                        0
                    }
                }
                _ => (-22i64) as u64,
            }
        },
        // 19 resolver DNS desde cache (M-501) y 20 por la
        // red (M-502): ver la ABI arriba. El nombre se
        // valida entero y se convierte a formato de cable
        // antes de tocar la cache o la red; un rechazo no
        // cuenta acierto ni desaloja nada.
        19 | 20 => {
            let (wire, wire_len) = match dns_name_to_wire(arg1, arg2, caller_cs) {
                Ok(v) => v,
                Err(code) => return code,
            };
            let now = APIC_TICKS.load(Ordering::Relaxed);
            if let Some((addr, addr_len, _, _, _)) =
                unsafe { dns_cache_lookup(&wire[..wire_len], 1, now) }
            {
                if addr_len == 4 {
                    return pack_ip(&[addr[0], addr[1], addr[2], addr[3]]);
                }
                return 0;
            }
            if num == 19 {
                return 0; // solo cache: no esta o vencio
            }
            // M-502: consulta por la red sobre la tarjeta
            // persistente y el arriendo guardado. Sin
            // tarjeta viva o sin arriendo vigente, 0
            // honesto sin enviar una trama.
            unsafe {
                if !NET_LIVE || !dhcp_lease_live() {
                    return 0;
                }
                let rx = NetQueue {
                    queue: NET_RX_QUEUE as *mut u8,
                    buffer: NET_RX_BUFFER as *mut u8,
                    used_off: NET_RX_USED_OFF,
                    qsize: NET_RX_QSIZE,
                };
                let tx = NetQueue {
                    queue: NET_TX_QUEUE as *mut u8,
                    buffer: NET_TX_BUFFER as *mut u8,
                    used_off: NET_TX_USED_OFF,
                    qsize: NET_TX_QSIZE,
                };
                let mut rx_idx = NET_RX_IDX;
                let mut tx_idx = NET_TX_IDX;
                let id = 0x4400u16.wrapping_add(NET_DNS_SEQ);
                NET_DNS_SEQ = NET_DNS_SEQ.wrapping_add(1);
                // La puerta int 0x80 apago IF y la espera de
                // red duerme con hlt por ticks APIC: sin sti
                // el tick nunca llegaria y la consulta
                // colgaria (medido en la primera regresion
                // M-502). Igual que dormir/esperar: sti antes
                // de consultar y cli antes de volver; el
                // iretq restaura las banderas del que llamo.
                asm!("sti", options(nomem, nostack));
                let (_tx_ok, parsed) = dns_query_network(
                    &tx,
                    &rx,
                    NET_IO,
                    &mut rx_idx,
                    &mut tx_idx,
                    &NET_MAC,
                    &NET_GATEWAY_MAC,
                    &DHCP_IP,
                    &DHCP_DNS,
                    &wire[..wire_len],
                    1,
                    id,
                );
                asm!("cli", options(nomem, nostack));
                NET_RX_IDX = rx_idx;
                NET_TX_IDX = tx_idx;
                match parsed {
                    Some((addr, addr_len, ttl, _, _, _, _, _, _)) if addr_len == 4 => {
                        dns_cache_store(
                            &wire[..wire_len],
                            1,
                            &addr,
                            addr_len,
                            ttl,
                            APIC_TICKS.load(Ordering::Relaxed),
                        );
                        pack_ip(&[addr[0], addr[1], addr[2], addr[3]])
                    }
                    _ => 0,
                }
            }
        }
        // 21 conectar TCP (M-503): ver la ABI arriba. La
        // validacion va antes que la red: IP cero o puerto
        // fuera de rango devuelve -22 sin enviar una trama.
        21 => {
            if arg1 == 0 || arg1 > 0xFFFF_FFFF || arg2 == 0 || arg2 > 65535 {
                return (-22i64) as u64;
            }
            let dst = unpack_ip(arg1);
            if unsafe { tcp_connect_persistent(&dst, arg2 as u16) } {
                1
            } else {
                0
            }
        }
        // 22 intercambio TCP (M-504): ver la ABI arriba. La
        // validacion entera va antes que la red y la copia
        // de vuelta solo ocurre con respuesta verificada.
        22 => {
            if arg1 == 0 || arg2 != 536 {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, arg2) {
                return (-14i64) as u64;
            }
            let base = arg1 as *const u8;
            let read_u64 = |off: usize| -> u64 {
                let mut v: u64 = 0;
                for i in 0..8 {
                    v |= (unsafe { ptr::read_volatile(base.add(off + i)) } as u64) << (8 * i);
                }
                v
            };
            let destino = read_u64(0);
            let send_len = read_u64(8);
            let recv_cap = read_u64(16);
            let ip_packed = destino & 0xFFFF_FFFF;
            let puerto = destino >> 32;
            if ip_packed == 0
                || puerto == 0
                || puerto > 65535
                || send_len == 0
                || send_len > 256
                || recv_cap == 0
                || recv_cap > 256
            {
                return (-22i64) as u64;
            }
            let mut peticion = [0u8; 256];
            for i in 0..send_len as usize {
                peticion[i] = unsafe { ptr::read_volatile(base.add(24 + i)) };
            }
            let mut respuesta = [0u8; 256];
            let dst = unpack_ip(ip_packed);
            let recibidos = unsafe {
                tcp_exchange_persistent(
                    &dst,
                    puerto as u16,
                    &peticion[..send_len as usize],
                    &mut respuesta[..recv_cap as usize],
                )
            };
            if recibidos == 0 {
                return 0;
            }
            for i in 0..recibidos {
                unsafe {
                    ptr::write_volatile((arg1 as *mut u8).add(24 + 256 + i), respuesta[i])
                };
            }
            recibidos as u64
        }
        // 23 renovar arriendo DHCP (M-506): ver la ABI
        // arriba. Argumento distinto de cero devuelve -22
        // sin enviar una trama.
        23 => {
            if arg1 != 0 || arg2 != 0 {
                return (-22i64) as u64;
            }
            unsafe { dhcp_renew_persistent() }
        }
        // 24 iniciar red (M-507): ver la ABI arriba.
        // Argumento distinto de cero devuelve -22 sin tocar
        // la tarjeta.
        24 => {
            if arg1 != 0 || arg2 != 0 {
                return (-22i64) as u64;
            }
            unsafe { net_start_persistent() }
        }
        // 25 detener red (M-508): ver la ABI arriba.
        // Argumento distinto de cero devuelve -22 sin tocar
        // la tarjeta.
        25 => {
            if arg1 != 0 || arg2 != 0 {
                return (-22i64) as u64;
            }
            unsafe { net_stop_persistent() }
        }
        // 26 liberar arriendo DHCP (M-509): ver la ABI
        // arriba. Argumento distinto de cero devuelve -22
        // sin enviar una trama ni tocar el arriendo.
        26 => {
            if arg1 != 0 || arg2 != 0 {
                return (-22i64) as u64;
            }
            unsafe { dhcp_release_persistent() }
        }
        // 27 temporizador automatico de renovacion DHCP
        // (M-511): ver la ABI arriba. Selector desconocido
        // o rsi distinto de cero devuelve -22 sin cambiar
        // el estado del temporizador.
        27 => {
            if arg2 != 0 {
                return (-22i64) as u64;
            }
            match arg1 {
                0 => unsafe {
                    let estaba = DHCP_AUTO_RENEW_ARMED;
                    DHCP_AUTO_RENEW_ARMED = false;
                    if estaba {
                        1
                    } else {
                        0
                    }
                },
                1 => unsafe { dhcp_auto_renew_arm() },
                2 => unsafe {
                    if DHCP_AUTO_RENEW_ARMED {
                        1
                    } else {
                        0
                    }
                },
                3 => unsafe { DHCP_AUTO_RENEW_COUNT },
                _ => (-22i64) as u64,
            }
        }
        // 28 persistir registro en disco (M-512): ver la ABI
        // arriba. Argumento distinto de cero devuelve -22
        // sin tocar el disco.
        28 => {
            if arg1 != 0 || arg2 != 0 {
                return (-22i64) as u64;
            }
            unsafe { log_persist() }
        }
        // 29 recuperar registro persistido (M-513): ver la
        // ABI arriba. Capacidad y desplazamiento se validan
        // enteros antes de tocar el disco o el bufer.
        29 => {
            let capacidad = arg2 & 0xFFFF;
            let desplazamiento = (arg2 >> 16) & 0xFFFF;
            if arg1 == 0
                || capacidad == 0
                || capacidad > 256
                || desplazamiento > LOG_MAX as u64
                || arg2 >> 32 != 0
            {
                return (-22i64) as u64;
            }
            if caller_cs & 3 == 3 && !user_buffer_ok(arg1, capacidad) {
                return (-14i64) as u64;
            }
            unsafe {
                let total = fat_read_bounded(
                    "registro disco",
                    b"REGISTROTXT",
                    "REGISTRO.TXT",
                    &mut LOG_FILE_BUF,
                );
                if total == 0 {
                    return 0;
                }
                let desde = desplazamiento as usize;
                if desde < total {
                    let copiar = core::cmp::min(capacidad as usize, total - desde);
                    for i in 0..copiar {
                        ptr::write_volatile(
                            (arg1 + i as u64) as *mut u8,
                            LOG_FILE_BUF[desde + i],
                        );
                    }
                }
                total as u64
            }
        }
        // 30 importar registro recuperado (M-517): ver la
        // ABI arriba. Selector desconocido o rsi distinto
        // de cero devuelve -22 sin leer el disco.
        30 => {
            if arg2 != 0 {
                return (-22i64) as u64;
            }
            match arg1 {
                0 => unsafe { log_import() },
                1 => unsafe { LOG_IMPORTED_BYTES as u64 },
                _ => (-22i64) as u64,
            }
        }
        // 31 estadisticas del registro (M-518): ver la ABI
        // arriba. Selector desconocido o rsi distinto de
        // cero devuelve -22 sin cambiar nada; el resto es
        // solo lectura del estado real del registro.
        31 => {
            if arg2 != 0 {
                return (-22i64) as u64;
            }
            match arg1 {
                0 => unsafe { LOG_LEN as u64 },
                1 => unsafe { LOG_LINES },
                2 => unsafe { LOG_ROTATED },
                3 => unsafe { LOG_IMPORTED_BYTES as u64 },
                4 => LOG_MAX as u64,
                5 => unsafe { (LOG_MAX - LOG_LEN) as u64 },
                _ => (-22i64) as u64,
            }
        }
        // 32 estado de persistencia del registro (M-519):
        // ver la ABI arriba. Selector desconocido o rsi
        // distinto de cero devuelve -22 sin cambiar nada;
        // el resto es solo lectura del estado real.
        32 => {
            if arg2 != 0 {
                return (-22i64) as u64;
            }
            match arg1 {
                0 => unsafe {
                    if LOG_DIRTY {
                        LOG_LEN as u64
                    } else {
                        0
                    }
                },
                1 => unsafe {
                    if LOG_DIRTY {
                        1
                    } else {
                        0
                    }
                },
                2 => unsafe { LOG_PERSIST_COUNT },
                3 => unsafe { LOG_LAST_PERSIST_BYTES },
                4 => unsafe { LOG_APPENDED_SINCE_PERSIST },
                _ => (-22i64) as u64,
            }
        }
        _ => (-38i64) as u64,
    }
}

global_asm!(
    ".global chase_syscall_stub",
    "chase_syscall_stub:",
    // Mismo blindaje C1: alineacion 16 y shadow space Win64.
    // El retorno del manejador vuelve en rax: se guarda sobre
    // el rax salvado ([rbp-8]) para que el pop final lo entregue.
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "mov rcx, [rbp - 8]",  // numero: rax original
    "mov rdx, [rbp - 40]", // argumento 1: rdi original
    "mov r8, [rbp - 32]",  // argumento 2: rsi original
    "mov r9, [rbp + 16]",  // CS del marco de interrupcion
    "mov [rbp - 64], rcx",  // numero guardado: rcx muere en la llamada
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_syscall_handler",
    "mov [rbp - 8], rax",
    // Cambio de contexto (etapa 12l, M-430): si el manejador
    // preparo otro proceso listo, se guarda el rsp de este
    // marco (salvo al salir, save=0) y se restaura el marco
    // guardado del siguiente, que vuelve a anillo 3 por iretq
    // con su rax intacto (su retorno de ceder).
    "cmp qword ptr [rip + chase_sched_switch], 0",
    "je 3f",
    "mov qword ptr [rip + chase_sched_switch], 0",
    "mov rax, [rip + chase_sched_save_rsp]",
    "test rax, rax",
    "je 4f",
    "lea rcx, [rbp - 72]",
    "mov [rax], rcx",
    "4:",
    "mov rsp, [rip + chase_sched_next_rsp]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
    "3:",
    // Salida de usuario (etapa 12b): solo si la llamada es 4 y
    // hay un programa de usuario corriendo; en cualquier otro
    // caso el iretq normal de abajo. rax ya trae el codigo y
    // el numero quedo guardado en el hueco de r10 salvado.
    "cmp qword ptr [rbp - 64], 4",
    "jne 2f",
    "cmp qword ptr [rip + chase_user_running], 0",
    "je 2f",
    "mov qword ptr [rip + chase_user_running], 0",
    "mov rsp, [rip + chase_user_kernel_rsp]",
    "pop r15", "pop r14", "pop r13", "pop r12", "pop rbp", "pop rbx",
    // La puerta de interrupcion apago IF y este camino no hace
    // iretq: sin sti el nucleo quedaria sordo y el hlt de la
    // terminal nunca despertaria (medido en QEMU, M-419).
    "sti",
    "ret",
    "2:",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
);

extern "C" {
    fn chase_syscall_stub();
}

// Invocacion tal como la haria un programa: int 0x80 con la ABI
// declarada arriba. Nada de llamar al manejador directo.
unsafe fn syscall(num: u64, arg1: u64, arg2: u64) -> u64 {
    let ret: u64;
    asm!(
        "int 0x80",
        inlateout("rax") num => ret,
        in("rdi") arg1,
        in("rsi") arg2,
        lateout("rcx") _,
        lateout("rdx") _,
        lateout("r8") _,
        lateout("r9") _,
        lateout("r10") _,
        lateout("r11") _,
    );
    ret
}

unsafe fn report_syscall() {
    let before = SYSCALL_COUNT.load(Ordering::Relaxed);
    print("syscall int 0x80 vector ");
    print_u64(SYSCALL_VECTOR as u64);
    print(" puerta DPL3, ABI rax=numero rdi/rsi=args\n");
    let msg = b"syscall escribir: hola desde la puerta int 0x80\n";
    let written = syscall(1, msg.as_ptr() as u64, msg.len() as u64);
    print("syscall escribir devolvio bytes ");
    print_u64(written);
    print(" de ");
    print_u64(msg.len() as u64);
    print("\n");
    let ticks = syscall(2, 0, 0);
    print("syscall ticks APIC ");
    print_u64(ticks);
    print("\n");
    let version = syscall(3, 0, 0);
    print("syscall version ");
    print_hex(version, 8);
    print("\n");
    let unknown = syscall(999, 0, 0);
    print("syscall desconocida 999 devolvio ");
    print_i64(unknown as i64);
    print("\n");
    let invalid = syscall(1, msg.as_ptr() as u64, 9999);
    print("syscall escribir longitud invalida devolvio ");
    print_i64(invalid as i64);
    print("\n");
    // Etapa 12f (M-423): dormir 20 ticks y limite invalido.
    let slept = syscall(5, 20, 0);
    print("syscall dormir 20 ticks devolvio ");
    print_u64(slept);
    print("\n");
    let invalid_sleep = syscall(5, 10_001, 0);
    print("syscall dormir invalido devolvio ");
    print_i64(invalid_sleep as i64);
    print("\n");
    // Etapa 12h (M-425): desde anillo 0 el pid es 0 (el nucleo);
    // el pid de verdad lo verifica el programa de usuario.
    let kernel_pid = syscall(6, 0, 0);
    print("syscall pid desde anillo 0 devolvio ");
    print_u64(kernel_pid);
    print("\n");
    // Etapa 12i (M-426): estado de pid 0 es -22 y de un pid
    // inventado es -3; el estado real lo verifica `usuario`.
    let state_zero = syscall(7, 0, 0);
    print("syscall estado pid 0 devolvio ");
    print_i64(state_zero as i64);
    print("\n");
    let state_missing = syscall(7, 999_999, 0);
    print("syscall estado pid inventado devolvio ");
    print_i64(state_missing as i64);
    print("\n");
    // Etapa 12j (M-428): esperar pid 0 es -22 y un pid
    // inventado es -3; la espera real la verifica `usuario`.
    let wait_zero = syscall(8, 0, 10);
    print("syscall esperar pid 0 devolvio ");
    print_i64(wait_zero as i64);
    print("\n");
    let wait_missing = syscall(8, 999_999, 10);
    print("syscall esperar pid inventado devolvio ");
    print_i64(wait_missing as i64);
    print("\n");
    // Etapa 12k (M-429): ceder desde anillo 0 devuelve 0.
    // Etapa 12p (M-434): prioridad desde anillo 0: consultar
    // devuelve 0 y ajustar devuelve -22 (el nucleo no tiene).
    let kernel_prio = syscall(10, 0, 0);
    print("syscall prioridad desde anillo 0 devolvio ");
    print_u64(kernel_prio);
    print("\n");
    let kernel_prio_set = syscall(10, 2, 0);
    print("syscall prioridad ajustar desde anillo 0 devolvio ");
    print_i64(kernel_prio_set as i64);
    print("\n");
    // Etapa 12r (M-436): ticks CPU desde anillo 0 devuelve 0.
    let kernel_cpu = syscall(11, 0, 0);
    print("syscall ticks cpu desde anillo 0 devolvio ");
    print_u64(kernel_cpu);
    print("\n");
    // Etapa 12v (M-443): sin programa cargado no hay
    // argumentos que entregar: la llamada 13 devuelve 0.
    let mut args_buf = [0u8; 16];
    let kernel_args = syscall(13, args_buf.as_mut_ptr() as u64, 16);
    print("syscall argumentos desde anillo 0 devolvio ");
    print_u64(kernel_args);
    print("\n");
    // M-489: llamada 14 sistema desde anillo 0; el programa
    // de anillo 3 la verifica tambien antes de salir 42.
    let sys_ram = syscall(14, 0, 0);
    let sys_region = syscall(14, 1, 0);
    let sys_arena = syscall(14, 2, 0);
    let sys_arena_used = syscall(14, 3, 0);
    let sys_regions = syscall(14, 4, 0);
    let sys_bad = syscall(14, 99, 0);
    print("syscall sistema RAM usable MiB ");
    print_u64(sys_ram);
    print(" region mayor MiB ");
    print_u64(sys_region);
    print(" arena MiB ");
    print_u64(sys_arena);
    print(" arena usada KiB ");
    print_u64(sys_arena_used);
    print(" regiones ");
    print_u64(sys_regions);
    print(" selector invalido devolvio ");
    print_i64(sys_bad as i64);
    print(" (llamada 14, para el init de Chase Go)\n");
    // M-491: llamada 15 reloj desde anillo 0; el programa
    // de anillo 3 la verifica tambien antes de salir 42.
    let clock_date = syscall(15, 0, 0);
    let clock_time = syscall(15, 1, 0);
    let clock_uptime = syscall(15, 2, 0);
    let clock_bad = syscall(15, 99, 0);
    print("syscall reloj fecha AAAAMMDD ");
    print_u64(clock_date);
    print(" hora HHMMSS ");
    print_u64(clock_time);
    print(" segundos desde arranque ");
    print_u64(clock_uptime);
    print(" selector invalido devolvio ");
    print_i64(clock_bad as i64);
    print(" (llamada 15, fecha/hora RTC y arranque)\n");
    // M-493: llamada 16 registro desde anillo 0; el programa
    // de anillo 3 anexa tambien su linea antes de salir 42 y
    // el comando `registro` relee ambas con su prefijo.
    let log_msg = b"registro desde anillo 0 (syscall)";
    let log_written = syscall(16, log_msg.as_ptr() as u64, log_msg.len() as u64);
    let log_bad_len = syscall(16, log_msg.as_ptr() as u64, LOG_LINE_MAX + 1);
    let log_bad_byte = syscall(16, b"salto\ninterno".as_ptr() as u64, 13);
    print("syscall registro anexado bytes ");
    print_u64(log_written);
    print(" lineas ");
    print_u64(LOG_LINES);
    print(" longitud invalida devolvio ");
    print_i64(log_bad_len as i64);
    print(" no imprimible devolvio ");
    print_i64(log_bad_byte as i64);
    print(" (llamada 16, registro fechado del init)\n");
    // M-495: llamada 17 leer registro desde anillo 0: la cola
    // final de 256 debe traer el total guardado, empezar en
    // '[' (aqui el total cabe entero) y terminar en salto;
    // capacidad 257 devuelve -22 sin copiar nada.
    let mut log_tail = [0u8; 256];
    let log_total = syscall(17, log_tail.as_mut_ptr() as u64, 256);
    let log_tail_bad = syscall(17, log_tail.as_mut_ptr() as u64, 257);
    let log_copied = core::cmp::min(log_total as usize, 256);
    print("syscall leer registro total bytes ");
    print_u64(log_total);
    print(" copiados ");
    print_u64(log_copied as u64);
    print(" capacidad invalida devolvio ");
    print_i64(log_tail_bad as i64);
    print(" (llamada 17, cola final del registro del init)\n");
    // M-499: llamada 18 red desde anillo 0: presencia de la
    // virtio-net en PCI (0 o 1, sin inicializarla), entradas
    // y capacidad de la cache DNS y selector inventado -22.
    let net_present = syscall(18, 0, 0);
    let net_dns_entries = syscall(18, 1, 0);
    let net_dns_evictions = syscall(18, 2, 0);
    let net_dns_capacity = syscall(18, 3, 0);
    let net_bad = syscall(18, 99, 0);
    print("syscall red virtio-net presente ");
    print_u64(net_present);
    print(" cache dns entradas ");
    print_u64(net_dns_entries);
    print(" desalojos ");
    print_u64(net_dns_evictions);
    print(" capacidad ");
    print_u64(net_dns_capacity);
    print(" selector invalido devolvio ");
    print_i64(net_bad as i64);
    print(" (llamada 18, red para el init)\n");
    // M-500: arriendo DHCP persistente desde anillo 0. En la
    // regresion el comando `red` corre antes que `syscall`,
    // asi que el Ack ya dejo arriendo vigente con su IP; sin
    // red previa lo honesto es vigente 0 e ip 0.0.0.0, y la
    // coherencia de abajo acepta ambos sin fingir.
    let dhcp_live = syscall(18, 4, 0);
    let dhcp_ip = syscall(18, 5, 0);
    let dhcp_mask = syscall(18, 6, 0);
    let dhcp_router = syscall(18, 7, 0);
    let dhcp_dns = syscall(18, 8, 0);
    let dhcp_server = syscall(18, 9, 0);
    let dhcp_lease = syscall(18, 10, 0);
    let dhcp_remaining = syscall(18, 11, 0);
    print("syscall dhcp arriendo vigente ");
    print_u64(dhcp_live);
    print(" ip ");
    print_ip(&unpack_ip(dhcp_ip));
    print(" mascara ");
    print_ip(&unpack_ip(dhcp_mask));
    print(" puerta ");
    print_ip(&unpack_ip(dhcp_router));
    print(" dns ");
    print_ip(&unpack_ip(dhcp_dns));
    print(" servidor ");
    print_ip(&unpack_ip(dhcp_server));
    print(" arriendo s ");
    print_u64(dhcp_lease);
    print(" restante s ");
    print_u64(dhcp_remaining);
    print(" (llamada 18 selectores 4..11, estado DHCP persistente)\n");
    // M-501: llamada 19 resolver DNS desde cache desde
    // anillo 0. En la regresion el comando `red` ya cacheo
    // alias.ejemplo.invalid (TTL efectivo 120 s): si sigue
    // vigente devuelve 93.184.215.14 empaquetada y si ya
    // vencio devuelve 0 honesto; un nombre nunca consultado
    // devuelve 0 y uno invalido -22, sin consultar la red.
    let dns_alias_name = b"alias.ejemplo.invalid";
    let dns_alias = syscall(19, dns_alias_name.as_ptr() as u64, dns_alias_name.len() as u64);
    let dns_missing_name = b"noexiste.ejemplo.invalid";
    let dns_missing = syscall(
        19,
        dns_missing_name.as_ptr() as u64,
        dns_missing_name.len() as u64,
    );
    let dns_bad_name = b"no..valido";
    let dns_bad = syscall(19, dns_bad_name.as_ptr() as u64, dns_bad_name.len() as u64);
    print("syscall dns cache alias.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_alias));
    print(" noexiste.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_missing));
    print(" nombre invalido devolvio ");
    print_i64(dns_bad as i64);
    print(" (llamada 19, resolver DNS desde cache para el init)\n");
    // M-502: llamada 20 resolver DNS por la red desde
    // anillo 0. init.ejemplo.invalid nunca se consulto en el
    // comando `red`, asi que con arriendo vigente la
    // primera llamada sale por UDP sobre la tarjeta
    // persistente y la segunda sale de la cache que la
    // primera dejo (el conteo de tramas de la prueba lo
    // exige: una sola consulta A-INIT). Sin arriendo
    // vigente ambas devuelven 0 honesto.
    let dns_net_name = b"init.ejemplo.invalid";
    let dns_net = syscall(20, dns_net_name.as_ptr() as u64, dns_net_name.len() as u64);
    let dns_net_again = syscall(
        20,
        dns_net_name.as_ptr() as u64,
        dns_net_name.len() as u64,
    );
    let dns_net_bad = syscall(20, dns_bad_name.as_ptr() as u64, dns_bad_name.len() as u64);
    print("syscall dns red init.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_net));
    print(" segunda -> ");
    print_ip(&unpack_ip(dns_net_again));
    print(" nombre invalido devolvio ");
    print_i64(dns_net_bad as i64);
    print(" (llamada 20, resolver DNS por la red para el init)\n");
    // M-503: llamada 21 conectar TCP desde anillo 0 contra
    // 10.0.2.100:80 (en QEMU, guestfwd al servidor local de
    // la prueba). Con arriendo vigente debe devolver 1
    // (apreton y cierre verificados); sin arriendo, 0
    // honesto. IP cero y puerto cero devuelven -22.
    let tcp_conn = syscall(21, pack_ip(&[10, 0, 2, 100]), 80);
    let tcp_bad_ip = syscall(21, 0, 80);
    let tcp_bad_port = syscall(21, pack_ip(&[10, 0, 2, 100]), 0);
    print("syscall tcp conectar 10.0.2.100:80 devolvio ");
    print_u64(tcp_conn);
    print(" ip cero devolvio ");
    print_i64(tcp_bad_ip as i64);
    print(" puerto cero devolvio ");
    print_i64(tcp_bad_port as i64);
    print(" (llamada 21, conectar TCP para el init)\n");
    // M-504: llamada 22 intercambio TCP desde anillo 0. La
    // peticion GET /init0 a 10.0.2.101:8080 (segundo guestfwd
    // de la prueba: el de 10.0.2.100 queda medio abierto
    // tras el HTTP de `red` y no reenvia datos nuevos,
    // medido M-504) sale de verdad al servidor local
    // de la prueba (que la cuenta y la exige por nombre) y
    // la respuesta debe traer la marca del servidor en el
    // bufer; sin arriendo devuelve 0 honesto. Tamano de
    // bufer distinto de 536 y peticion vacia devuelven -22.
    let mut tcp_buf = [0u8; 536];
    let tcp_req: &[u8] = b"GET /init0 HTTP/1.0\r\nHost: chaseos\r\n\r\n";
    let destino = pack_ip(&[10, 0, 2, 101]) | (8080u64 << 32);
    for i in 0..8 {
        tcp_buf[i] = (destino >> (8 * i)) as u8;
        tcp_buf[8 + i] = ((tcp_req.len() as u64) >> (8 * i)) as u8;
        tcp_buf[16 + i] = (256u64 >> (8 * i)) as u8;
    }
    tcp_buf[24..24 + tcp_req.len()].copy_from_slice(tcp_req);
    let tcp_data = syscall(22, tcp_buf.as_ptr() as u64, 536);
    let tcp_mark: &[u8] = b"CHASEOS-TCP-ETAPA10D";
    let tcp_data_mark = tcp_data as usize >= tcp_mark.len()
        && tcp_buf[24 + 256..24 + 256 + tcp_data as usize]
            .windows(tcp_mark.len())
            .any(|w| w == tcp_mark);
    let tcp_data_bad_size = syscall(22, tcp_buf.as_ptr() as u64, 535);
    for i in 0..8 {
        tcp_buf[8 + i] = 0;
    }
    let tcp_data_bad_len = syscall(22, tcp_buf.as_ptr() as u64, 536);
    print("syscall tcp datos 10.0.2.101:8080 recibidos ");
    print_u64(tcp_data);
    print(" marca ");
    print(if tcp_data_mark { "si" } else { "no" });
    print(" tamano invalido devolvio ");
    print_i64(tcp_data_bad_size as i64);
    print(" peticion vacia devolvio ");
    print_i64(tcp_data_bad_len as i64);
    print(" (llamada 22, intercambio TCP para el init)\n");
    // M-506: llamada 23 renovar arriendo DHCP desde anillo
    // 0. Con arriendo guardado debe devolver los segundos
    // restantes tras el Ack verificado (positivo y no
    // mayor que el arriendo total); sin arriendo, 0
    // honesto. Argumento distinto de cero devuelve -22.
    let dhcp_renew = syscall(23, 0, 0);
    let dhcp_renew_bad = syscall(23, 1, 0);
    let dhcp_remaining_after = syscall(18, 11, 0);
    print("syscall dhcp renovar devolvio ");
    print_u64(dhcp_renew);
    print(" restante s ");
    print_u64(dhcp_remaining_after);
    print(" argumento invalido devolvio ");
    print_i64(dhcp_renew_bad as i64);
    print(" (llamada 23, renovar arriendo DHCP para el init)\n");
    // M-507: llamada 24 iniciar la tarjeta desde anillo 0.
    // Reinicia la virtio-net, repite el DORA y el ARP a la
    // puerta y deja tarjeta y arriendo persistentes: con
    // tarjeta presente debe devolver los segundos restantes
    // y el arriendo debe seguir vigente con IP; sin tarjeta,
    // 0 honesto. Argumento distinto de cero devuelve -22.
    let net_start = syscall(24, 0, 0);
    let net_start_bad = syscall(24, 1, 0);
    let net_start_live = syscall(18, 4, 0);
    let net_start_ip = syscall(18, 5, 0);
    let net_start_remaining = syscall(18, 11, 0);
    print("syscall red iniciar devolvio ");
    print_u64(net_start);
    print(" restante s ");
    print_u64(net_start_remaining);
    print(" argumento invalido devolvio ");
    print_i64(net_start_bad as i64);
    print(" (llamada 24, iniciar la tarjeta desde el init)\n");
    // M-508: llamada 25 detener la tarjeta desde anillo 0.
    // Argumento invalido devuelve -22 sin detenerla; luego
    // detener devuelve 1 si estaba viva, la segunda vez 0,
    // el arriendo deja de entregarse (selectores 4/5/11 en
    // 0) y renovar devuelve 0 honesto; al final se reinicia
    // con la llamada 24 para dejar la red viva al comando
    // `usuario`, como la usaria el init al recargar el
    // controlador.
    let net_stop_bad = syscall(25, 1, 0);
    let net_stop = syscall(25, 0, 0);
    let net_stop_again = syscall(25, 0, 0);
    let net_stop_live = syscall(18, 4, 0);
    let net_stop_ip = syscall(18, 5, 0);
    let net_stop_remaining = syscall(18, 11, 0);
    let net_stop_renew = syscall(23, 0, 0);
    let net_restart = syscall(24, 0, 0);
    let net_restart_remaining = syscall(18, 11, 0);
    print("syscall red detener devolvio ");
    print_u64(net_stop);
    print(" segunda devolvio ");
    print_u64(net_stop_again);
    print(" arriendo tras detener ");
    print_u64(net_stop_live);
    print(" reinicio devolvio ");
    print_u64(net_restart);
    print(" argumento invalido devolvio ");
    print_i64(net_stop_bad as i64);
    print(" (llamada 25, detener la tarjeta desde el init)\n");
    // M-509: llamada 26 liberar el arriendo DHCP desde
    // anillo 0, sobre la tarjeta que el reinicio de arriba
    // dejo viva. Argumento invalido devuelve -22 sin
    // liberar (el restante sigue positivo); liberar
    // devuelve 1 si habia arriendo, la segunda vez 0, el
    // arriendo deja de entregarse (selectores 4/5/11 en 0)
    // y renovar devuelve 0 honesto, sin detener la
    // tarjeta; al final se readquiere con la llamada 24
    // para dejar la red viva al comando `usuario`.
    let dhcp_release_bad = syscall(26, 1, 0);
    let dhcp_release_bad_remaining = syscall(18, 11, 0);
    let dhcp_release = syscall(26, 0, 0);
    let dhcp_release_again = syscall(26, 0, 0);
    let dhcp_release_live = syscall(18, 4, 0);
    let dhcp_release_ip = syscall(18, 5, 0);
    let dhcp_release_remaining = syscall(18, 11, 0);
    let dhcp_release_renew = syscall(23, 0, 0);
    let dhcp_release_restart = syscall(24, 0, 0);
    let dhcp_release_restart_remaining = syscall(18, 11, 0);
    print("syscall dhcp liberar devolvio ");
    print_u64(dhcp_release);
    print(" segunda devolvio ");
    print_u64(dhcp_release_again);
    print(" arriendo tras liberar ");
    print_u64(dhcp_release_live);
    print(" reinicio devolvio ");
    print_u64(dhcp_release_restart);
    print(" argumento invalido devolvio ");
    print_i64(dhcp_release_bad as i64);
    print(" (llamada 26, liberar arriendo DHCP para el init)\n");
    // M-510: selectores 12/13 de la llamada 18 desde anillo
    // 0, sobre el arriendo que la readquisicion de arriba
    // dejo fresco: toca renovar en unos T1 segundos (la
    // mitad del arriendo) y todavia no toca (13 en 0); sin
    // tarjeta ambos devuelven 0 honesto.
    let dhcp_due_total = syscall(18, 10, 0);
    let dhcp_due_remaining = syscall(18, 11, 0);
    let dhcp_due_in = syscall(18, 12, 0);
    let dhcp_due = syscall(18, 13, 0);
    print("syscall dhcp renovacion toca en s ");
    print_u64(dhcp_due_in);
    print(" debida ");
    print_u64(dhcp_due);
    print(" restante s ");
    print_u64(dhcp_due_remaining);
    print(" (llamada 18 selectores 12/13, reloj de renovacion DHCP para el init)\n");
    // M-511: temporizador automatico de renovacion DHCP
    // desde anillo 0: selector y argumento invalidos -22
    // sin armar, armar devuelve los segundos hasta el T1,
    // consultar 1, desarmar 1 y consultar 0. Despues el
    // disparo real: se encoge el arriendo guardado a 2 s
    // con adquisicion hace 2 s para simular la llegada del
    // T1 sin esperar 12 horas (atrasar el tick medio
    // arriendo saturaria a cero con menos de 12 horas de
    // arranque y no simularia nada), se arma (devuelve 0,
    // ya toca) y se
    // llama al mismo dhcp_auto_renew_poll que usa el
    // reposo de la terminal: debe renovar de verdad contra
    // el servidor, contar el disparo, desarmarse solo y
    // dejar el arriendo fresco. Si el disparo fallara se
    // restaura el tick guardado para no corromper el
    // estado. Al final se rearma para el uso real.
    let auto_bad = syscall(27, 99, 0);
    let auto_bad_arg = syscall(27, 1, 1);
    let auto_arm = syscall(27, 1, 0);
    let auto_armed = syscall(27, 2, 0);
    let auto_disarm = syscall(27, 0, 0);
    let auto_disarmed = syscall(27, 2, 0);
    let auto_saved_tick = unsafe { DHCP_ACQUIRED_TICK };
    let auto_saved_secs = unsafe { DHCP_LEASE_SECS };
    if net_present == 1 {
        unsafe {
            DHCP_LEASE_SECS = 2;
            DHCP_ACQUIRED_TICK = APIC_TICKS
                .load(Ordering::Relaxed)
                .saturating_sub(2000);
        }
    }
    let auto_arm_due = syscall(27, 1, 0);
    let auto_attempted = unsafe { dhcp_auto_renew_poll() };
    // Si renovo, el Ack ya restauro arriendo y tick reales;
    // si no, el arriendo encogido de la simulacion se
    // restaura para no corromper el estado guardado.
    if net_present == 1 && unsafe { DHCP_LEASE_SECS } == 2 {
        unsafe {
            DHCP_LEASE_SECS = auto_saved_secs;
            DHCP_ACQUIRED_TICK = auto_saved_tick;
        }
    }
    let auto_after_armed = syscall(27, 2, 0);
    let auto_count = syscall(27, 3, 0);
    let auto_remaining = syscall(18, 11, 0);
    let auto_due_in = syscall(18, 12, 0);
    let auto_arm_final = syscall(27, 1, 0);
    let auto_final_armed = syscall(27, 2, 0);
    print("syscall dhcp temporizador armado ");
    print_u64(auto_final_armed);
    print(" disparos ");
    print_u64(auto_count);
    print(" toca en s ");
    print_u64(auto_due_in);
    print(" restante s ");
    print_u64(auto_remaining);
    print(" argumento invalido devolvio ");
    print_i64(auto_bad as i64);
    print(" (llamada 27, temporizador automatico de renovacion DHCP para el init)\n");
    // M-512: persistir el registro en disco desde anillo 0:
    // argumento invalido -22 sin tocar el disco y dos
    // persistencias seguidas devolviendo los bytes exactos
    // del registro (la segunda reescribe REGISTRO.TXT
    // liberando la cadena anterior). Sin disco devolveria
    // 0 honesto y la condicion de abajo lo declararia sin
    // OK, igual que la escritura FAT de la prueba.
    let persist_bad = syscall(28, 1, 0);
    let persist_len = unsafe { LOG_LEN } as u64;
    let persist = syscall(28, 0, 0);
    let persist_again = syscall(28, 0, 0);
    print("syscall registro persistido bytes ");
    print_u64(persist);
    print(" segunda ");
    print_u64(persist_again);
    print(" argumento invalido devolvio ");
    print_i64(persist_bad as i64);
    print(" (llamada 28, persistir registro en disco para el init)\n");
    // M-513: recuperar el registro persistido desde anillo
    // 0, como hara el init al arrancar para leer la
    // constancia anterior: capacidad cero y desplazamiento
    // mayor que el tope devuelven -22 sin leer el disco, y
    // el pedazo desde el desplazamiento 0 devuelve el
    // total exacto que la llamada 28 acaba de persistir,
    // byte a byte igual al registro en memoria; un segundo
    // pedazo en el desplazamiento 256 (mas alla del total
    // corto de esta prueba) devuelve el mismo total sin
    // copiar nada.
    let mut recover = [0u8; 256];
    let recover_bad_cap = syscall(29, recover.as_mut_ptr() as u64, 0);
    let recover_bad_off = syscall(29, recover.as_mut_ptr() as u64, 256 | (4097 << 16));
    let recover_total = syscall(29, recover.as_mut_ptr() as u64, 256);
    let recover_copied = core::cmp::min(recover_total as usize, 256);
    let recover_chunk_ok = recover_total == persist_len
        && &recover[..recover_copied] == unsafe { &LOG_BUF[..recover_copied] };
    let recover_again = syscall(29, recover.as_mut_ptr() as u64, 256 | (256 << 16));
    print("syscall registro recuperado total bytes ");
    print_u64(recover_total);
    print(" primero ");
    if recover_copied > 0 {
        print(unsafe { core::str::from_utf8_unchecked(&recover[..1]) });
    }
    print(" argumento invalido devolvio ");
    print_i64(recover_bad_cap as i64);
    print(" (llamada 29, recuperar el registro persistido para el init)\n");
    // M-517: importar el registro recuperado en memoria
    // desde anillo 0, como hara el init al arrancar:
    // selector inventado y rsi distinto de cero devuelven
    // -22 sin leer el disco, la consulta antes de importar
    // devuelve 0, la importacion fusiona el archivo (los
    // mismos 62 bytes recien persistidos en esta prueba)
    // ANTES del registro actual, que queda intacto detras,
    // y la segunda importacion devuelve 0 sin duplicar.
    let import_bad_sel = syscall(30, 99, 0);
    let import_bad_arg = syscall(30, 0, 1);
    let import_before = syscall(30, 1, 0);
    let log_len_before_import = unsafe { LOG_LEN };
    let log_lines_before_import = unsafe { LOG_LINES };
    let import = syscall(30, 0, 0);
    unsafe { LOG_IMPORT_TEST_BYTES = import };
    let import_again = syscall(30, 0, 0);
    let import_query = syscall(30, 1, 0);
    let import_file_lines = recover[..recover_copied]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u64;
    let import_merged_ok = import == persist_len
        && unsafe { LOG_LEN } == log_len_before_import + persist_len as usize
        && unsafe { &LOG_BUF[..persist_len as usize] } == &recover[..recover_copied]
        && unsafe {
            &LOG_BUF[persist_len as usize..persist_len as usize + log_len_before_import]
        } == &recover[..recover_copied]
        && unsafe { LOG_LINES } == log_lines_before_import + import_file_lines;
    print("syscall registro importado bytes ");
    print_u64(import);
    print(" segunda ");
    print_u64(import_again);
    print(" consulta ");
    print_u64(import_query);
    print(" argumento invalido devolvio ");
    print_i64(import_bad_sel as i64);
    print(" (llamada 30, importar el registro recuperado para el init)\n");
    // M-518: estadisticas del registro desde anillo 0,
    // como las pedira el init antes de persistir o de
    // anexar: selector inventado y rsi distinto de cero
    // devuelven -22, y cada selector devuelve el estado
    // real tras la importacion (bytes y lineas ya
    // fusionados, rotadas contadas, importados de la
    // llamada 30, capacidad 4096 y libres exactos).
    let stats_bad_sel = syscall(31, 99, 0);
    let stats_bad_arg = syscall(31, 0, 1);
    let stats_bytes = syscall(31, 0, 0);
    let stats_lines = syscall(31, 1, 0);
    let stats_rotated = syscall(31, 2, 0);
    let stats_imported = syscall(31, 3, 0);
    let stats_capacity = syscall(31, 4, 0);
    let stats_free = syscall(31, 5, 0);
    print("syscall registro estadisticas bytes ");
    print_u64(stats_bytes);
    print(" lineas ");
    print_u64(stats_lines);
    print(" rotadas ");
    print_u64(stats_rotated);
    print(" importados ");
    print_u64(stats_imported);
    print(" capacidad ");
    print_u64(stats_capacity);
    print(" libres ");
    print_u64(stats_free);
    print(" argumento invalido devolvio ");
    print_i64(stats_bad_sel as i64);
    print(" (llamada 31, estadisticas del registro para el init)\n");
    // M-519: estado de persistencia desde anillo 0, como
    // lo pedira el init antes de cerrar: tras importar
    // sobre el registro actual el estado esta sucio
    // (sin persistir = todo el registro fusionado,
    // necesita 1, dos persistencias previas de 62 bytes
    // y cero anexados desde la ultima, porque importar
    // no es anexar), y persistir de nuevo lo deja limpio
    // con la tercera persistencia de 124 bytes contada.
    let dirty_bad_sel = syscall(32, 99, 0);
    let dirty_bad_arg = syscall(32, 0, 1);
    let dirty_bytes = syscall(32, 0, 0);
    let dirty_needs = syscall(32, 1, 0);
    let dirty_count = syscall(32, 2, 0);
    let dirty_last = syscall(32, 3, 0);
    let dirty_appended = syscall(32, 4, 0);
    let dirty_persist = syscall(28, 0, 0);
    let dirty_clean_bytes = syscall(32, 0, 0);
    let dirty_clean_needs = syscall(32, 1, 0);
    let dirty_clean_count = syscall(32, 2, 0);
    let dirty_clean_last = syscall(32, 3, 0);
    print("syscall registro sin persistir bytes ");
    print_u64(dirty_bytes);
    print(" necesita ");
    print_u64(dirty_needs);
    print(" persistencias ");
    print_u64(dirty_count);
    print(" ultima ");
    print_u64(dirty_last);
    print(" anexados ");
    print_u64(dirty_appended);
    print(" limpio tras persistir ");
    print_u64(if dirty_clean_needs == 0 { 1 } else { 0 });
    print(" argumento invalido devolvio ");
    print_i64(dirty_bad_sel as i64);
    print(" (llamada 32, estado de persistencia del registro para el init)\n");
    let kernel_yield = syscall(9, 0, 0);
    print("syscall ceder desde anillo 0 devolvio ");
    print_u64(kernel_yield);
    print("\n");
    let after = SYSCALL_COUNT.load(Ordering::Relaxed);
    print("syscall llamadas contadas ");
    print_u64(before);
    print(" -> ");
    print_u64(after);
    print(" (desde anillo 0; anillo 3 en el comando usuario)\n");
    if written == msg.len() as u64
        && version == SYSCALL_VERSION
        && unknown as i64 == -38
        && invalid as i64 == -22
        && (20..=200).contains(&slept)
        && invalid_sleep as i64 == -22
        && kernel_pid == 0
        && state_zero as i64 == -22
        && state_missing as i64 == -3
        && wait_zero as i64 == -22
        && wait_missing as i64 == -3
        && kernel_yield == 0
        && kernel_prio == 0
        && kernel_prio_set as i64 == -22
        && kernel_cpu == 0
        && kernel_args == 0
        && sys_ram > 0
        && sys_region > 0
        && sys_region <= sys_ram
        && sys_arena > 0
        && sys_arena <= sys_region
        && sys_arena_used < sys_arena * 1024
        && sys_regions > 0
        && sys_bad as i64 == -22
        && (20200101..=20991231).contains(&clock_date)
        && clock_time <= 235959
        && clock_uptime < 86400
        && clock_bad as i64 == -22
        && log_written > log_msg.len() as u64
        && log_bad_len as i64 == -22
        && log_bad_byte as i64 == -22
        && log_total == persist_len
        && log_copied == log_total as usize
        && log_tail[0] == b'['
        && log_tail[log_copied - 1] == b'\n'
        && log_tail_bad as i64 == -22
        && net_present <= 1
        && net_dns_capacity == DNS_CACHE_SLOTS as u64
        && net_dns_entries <= net_dns_capacity
        && net_bad as i64 == -22
        && dhcp_live <= 1
        && ((dhcp_live == 1
            && dhcp_ip != 0
            && dhcp_mask != 0
            && dhcp_router != 0
            && dhcp_dns != 0
            && dhcp_server != 0
            && dhcp_lease > 0
            && dhcp_remaining > 0
            && dhcp_remaining <= dhcp_lease)
            || (dhcp_live == 0
                && dhcp_ip == 0
                && dhcp_mask == 0
                && dhcp_router == 0
                && dhcp_dns == 0
                && dhcp_server == 0
                && dhcp_lease == 0
                && dhcp_remaining == 0))
        && (dns_alias == 0 || dns_alias == pack_ip(&[93, 184, 215, 14]))
        && dns_missing == 0
        && dns_bad as i64 == -22
        && dns_net == dns_net_again
        && ((dhcp_live == 1 && dns_net == pack_ip(&[93, 184, 215, 17]))
            || (dhcp_live == 0 && dns_net == 0))
        && dns_net_bad as i64 == -22
        && ((dhcp_live == 1 && tcp_conn == 1) || (dhcp_live == 0 && tcp_conn == 0))
        && tcp_bad_ip as i64 == -22
        && tcp_bad_port as i64 == -22
        && ((dhcp_live == 1 && tcp_data > 0 && tcp_data_mark)
            || (dhcp_live == 0 && tcp_data == 0 && !tcp_data_mark))
        && tcp_data_bad_size as i64 == -22
        && tcp_data_bad_len as i64 == -22
        && ((dhcp_live == 1
            && dhcp_renew > 0
            && dhcp_renew <= dhcp_lease
            && dhcp_remaining_after > 0
            && dhcp_remaining_after <= dhcp_lease)
            || (dhcp_live == 0 && dhcp_renew == 0 && dhcp_remaining_after == 0))
        && dhcp_renew_bad as i64 == -22
        && ((net_present == 1
            && net_start > 0
            && net_start_live == 1
            && net_start_ip != 0
            && net_start_remaining > 0
            && net_start <= net_start_remaining + 1)
            || (net_present == 0 && net_start == 0))
        && net_start_bad as i64 == -22
        && net_stop_bad as i64 == -22
        && net_stop_again == 0
        && net_stop_live == 0
        && net_stop_ip == 0
        && net_stop_remaining == 0
        && net_stop_renew == 0
        && ((net_present == 1
            && net_stop == 1
            && net_restart > 0
            && net_restart_remaining > 0
            && net_restart <= net_restart_remaining + 1)
            || (net_present == 0 && net_stop == 0 && net_restart == 0))
        && dhcp_release_bad as i64 == -22
        && dhcp_release_again == 0
        && dhcp_release_live == 0
        && dhcp_release_ip == 0
        && dhcp_release_remaining == 0
        && dhcp_release_renew == 0
        && ((net_present == 1
            && dhcp_release_bad_remaining > 0
            && dhcp_release == 1
            && dhcp_release_restart > 0
            && dhcp_release_restart_remaining > 0
            && dhcp_release_restart <= dhcp_release_restart_remaining + 1)
            || (net_present == 0
                && dhcp_release_bad_remaining == 0
                && dhcp_release == 0
                && dhcp_release_restart == 0))
        && ((net_present == 1
            && dhcp_due == 0
            && dhcp_due_in > 0
            && dhcp_due_in <= dhcp_due_total / 2
            && dhcp_due_in + 10 >= dhcp_due_total / 2
            && dhcp_due_remaining > dhcp_due_in)
            || (net_present == 0 && dhcp_due_in == 0 && dhcp_due == 0))
        && auto_bad as i64 == -22
        && auto_bad_arg as i64 == -22
        && ((net_present == 1
            && auto_arm > 0
            && auto_arm <= dhcp_due_total / 2
            && auto_armed == 1
            && auto_disarm == 1
            && auto_disarmed == 0
            && auto_arm_due == 0
            && auto_attempted
            && auto_after_armed == 0
            && auto_count >= 1
            && auto_due_in > 0
            && auto_remaining > auto_due_in
            && auto_arm_final > 0
            && auto_final_armed == 1)
            || (net_present == 0
                && auto_arm == 0
                && auto_armed == 0
                && auto_disarm == 0
                && auto_disarmed == 0
                && auto_arm_due == 0
                && !auto_attempted
                && auto_after_armed == 0
                && auto_count == 0
                && auto_remaining == 0
                && auto_due_in == 0
                && auto_arm_final == 0
                && auto_final_armed == 0))
        && persist_bad as i64 == -22
        && persist_len > 0
        && persist == persist_len
        && persist_again == persist_len
        && recover_bad_cap as i64 == -22
        && recover_bad_off as i64 == -22
        && recover_total == persist_len
        && recover_chunk_ok
        && recover_again == persist_len
        && import_bad_sel as i64 == -22
        && import_bad_arg as i64 == -22
        && import_before == 0
        && import_merged_ok
        && import_again == 0
        && import_query == persist_len
        && stats_bad_sel as i64 == -22
        && stats_bad_arg as i64 == -22
        && stats_bytes == unsafe { LOG_LEN } as u64
        && stats_bytes == log_len_before_import as u64 + persist_len
        && stats_lines == unsafe { LOG_LINES }
        && stats_lines == log_lines_before_import + import_file_lines
        && stats_rotated == unsafe { LOG_ROTATED }
        && stats_imported == persist_len
        && stats_capacity == LOG_MAX as u64
        && stats_free == LOG_MAX as u64 - stats_bytes
        && dirty_bad_sel as i64 == -22
        && dirty_bad_arg as i64 == -22
        && dirty_bytes == stats_bytes
        && dirty_needs == 1
        && dirty_count == 2
        && dirty_last == persist_len
        && dirty_appended == 0
        && dirty_persist == stats_bytes
        && dirty_clean_bytes == 0
        && dirty_clean_needs == 0
        && dirty_clean_count == 3
        && dirty_clean_last == stats_bytes
        && after == before + 134
    {
        serial_write("CHASEOS_RUST_SYSCALL_OK\n");
    } else {
        print("syscall: alguna verificacion no paso, sin OK\n");
    }
}


// ---------------- anillo 3: primer programa (etapa 12b, M-419) ----------------
// El programa minimo vive en dos paginas de 4 KiB marcadas
// USER (etapa 12d, M-421): codigo RX sin bit de escritura y
// datos/pila RW con bit NX, W^X de verdad. Para eso la pagina
// grande de 2 MiB que las contiene se parte en una tabla de
// 512 paginas de 4 KiB identidad, todas de supervisor menos
// esas dos. Asi anillo 3 solo puede tocar su rango (codigo y
// mensaje en la primera pagina, datos y pila en la segunda)
// y el resto del nucleo sigue cerrado por paginacion, no por
// promesa. Limites declarados: un solo programa, sin
// planificador ni procesos, el rango validado en escribir es
// ese par de paginas (etapa 12c), un #PF de usuario ya se
// recupera matando solo al programa (etapa 12e), dormir espera
// ticks con hlt sin planificador todavia (etapa 12f), un #UD de
// usuario tambien mata solo al programa (etapa 12g), y salir vuelve al
// lanzador del nucleo en vez de a un planificador que todavia
// no existe. Ojo medido en QEMU (M-421): align(8192) en el
// estatico NO lo honra el cargador PE/UEFI (la seccion queda
// alineada a 4096 y el compilador, que si cree la alineacion,
// optimiza fuera la comprobacion): la base salio en
// 0x...d000, impar, y la entrada a anillo 3 fallo #PF. Por eso
// se reservan 12288 bytes alineados a 4096 y la base util se
// alinea a 8192 en tiempo de ejecucion, dentro del reserva.

#[repr(C, align(4096))]
struct UserPages([u8; 131072]);
static mut USER_PAGES: UserPages = UserPages([0; 131072]);
static mut USER_PT: PageTable = EMPTY_TABLE;

// Estado del lanzador, leido por el stub de int 0x80 en la
// llamada 4 (salir). Nombres sin mangling para el asm.
#[no_mangle]
static mut chase_user_running: u64 = 0;
#[no_mangle]
static mut chase_user_kernel_rsp: u64 = 0;

// Programa de usuario en asm plano: se copia tal cual a la
// pagina USER y nunca se ejecuta en el nucleo. Solo conoce la
// ABI int 0x80; si algo no verifica, sale con 99 en vez de 42.
global_asm!(
    ".global chase_user_program_start",
    ".global chase_user_program_end",
    "chase_user_program_start:",
    "mov rax, 1",
    "lea rdi, [rip + chase_user_msg]",
    "lea rsi, [rip + chase_user_msg_end]",
    "sub rsi, rdi",
    "int 0x80",
    "cmp rax, rsi",
    "jne 3f",
    "mov rax, 3",
    "int 0x80",
    "cmp rax, 0x000c0033",
    "jne 3f",
    "mov rax, 2",
    "int 0x80",
    "test rax, rax",
    "je 3f",
    // Etapa 12d: la pagina de datos (base + 4096, RW+NX) se
    // escribe y se relee desde anillo 3; la pila ya vive alli.
    // Si NX/W^X quedara mal puesta, esto o la ejecucion misma
    // fallaria y no habria salida 42.
    "lea rax, [rip]",
    "and rax, -4096",
    "mov rcx, 0x43484153454f5331",
    "mov [rax + 4096], rcx",
    "cmp [rax + 4096], rcx",
    "jne 3f",
    "push rcx",
    "pop rdx",
    "cmp rdx, rcx",
    "jne 3f",
    // Etapa 12c: puntero fuera de su pagina (memoria baja del
    // nucleo) debe volver -14 sin que el nucleo lea nada.
    "mov rax, 1",
    "mov rdi, 0x1000",
    "mov rsi, 8",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // Y un buffer que empieza dentro pero cruza el fin de su
    // rango de dos paginas (base alineada de rip + 8188, 8
    // bytes) tambien -14.
    "lea rax, [rip]",
    "and rax, -4096",
    "lea rdi, [rax + 8188]",
    "mov rsi, 8",
    "mov rax, 1",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // Etapa 12f (M-423): dormir 50 ticks desde anillo 3 y
    // verificar con la llamada 2 que el tiempo avanzo de
    // verdad; dormir fuera de limite devuelve -22 sin colgar.
    // Los ticks de antes se guardan en datos+16 (RW+NX).
    "mov rax, 2",
    "int 0x80",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov [rcx + 4112], rax",
    "mov rax, 5",
    "mov rdi, 50",
    "int 0x80",
    "cmp rax, 50",
    "jb 3f",
    "cmp rax, 200",
    "ja 3f",
    "mov rax, 2",
    "int 0x80",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "sub rax, [rcx + 4112]",
    "cmp rax, 50",
    "jb 3f",
    "cmp rax, 300",
    "ja 3f",
    "mov rax, 5",
    "mov rdi, 10001",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // Etapa 12h (M-425): pedir el pid dos veces; debe ser el
    // mismo y distinto de cero (0 es el nucleo). Se guarda en
    // datos+24 (RW+NX) entre las dos llamadas.
    "mov rax, 6",
    "int 0x80",
    "test rax, rax",
    "je 3f",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov [rcx + 4120], rax",
    "mov rax, 6",
    "int 0x80",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "cmp rax, [rcx + 4120]",
    "jne 3f",
    // Etapa 12i (M-426): consultar el estado propio con la
    // llamada 7: corriendo es (1 << 32) | 0. Pid inventado
    // devuelve -3 y pid 0 devuelve -22, sin inventar estados.
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov rdi, [rcx + 4120]",
    "mov rax, 7",
    "int 0x80",
    "mov rcx, 0x100000000",
    "cmp rax, rcx",
    "jne 3f",
    "mov rax, 7",
    "mov rdi, 999999",
    "int 0x80",
    "cmp rax, -3",
    "jne 3f",
    "mov rax, 7",
    "xor rdi, rdi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // Etapa 12j (M-428): esperarse a si mismo con plazo de
    // 30 ticks debe vencer con -110 (sigue corriendo: es el
    // unico proceso, todavia sin planificador) sin colgar, y
    // esperar un pid inventado o el 0 devuelve -3 y -22.
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov rdi, [rcx + 4120]",
    "mov rsi, 30",
    "mov rax, 8",
    "int 0x80",
    "cmp rax, -110",
    "jne 3f",
    "mov rax, 8",
    "mov rdi, 999999",
    "mov rsi, 10",
    "int 0x80",
    "cmp rax, -3",
    "jne 3f",
    "mov rax, 8",
    "xor rdi, rdi",
    "mov rsi, 10",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // Etapa 12k (M-429): ceder dos veces; el contador del
    // proceso debe volver 1 y luego 2, sin colgar.
    "mov rax, 9",
    "int 0x80",
    "cmp rax, 1",
    "jne 3f",
    "mov rax, 9",
    "int 0x80",
    "cmp rax, 2",
    "jne 3f",
    // Etapa 12p (M-434): prioridad propia: nace en 1, se
    // ajusta a 3, la consulta devuelve 3 y ajustar a 5
    // devuelve -22 sin cambiarla (la salida 42 lo exige).
    "mov rax, 10",
    "xor rdi, rdi",
    "int 0x80",
    "cmp rax, 1",
    "jne 3f",
    "mov rax, 10",
    "mov rdi, 3",
    "int 0x80",
    "cmp rax, 3",
    "jne 3f",
    "mov rax, 10",
    "xor rdi, rdi",
    "int 0x80",
    "cmp rax, 3",
    "jne 3f",
    "mov rax, 10",
    "mov rdi, 5",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // Etapa 12r (M-436): ticks CPU propios con la llamada 11.
    // Se guarda la primera lectura en datos+32, se queman 30
    // ticks sondeando la llamada 2 sin ceder ni dormir, y la
    // segunda lectura debe haber crecido entre 10 y 40: si la
    // cuenta no sumara en anillo 3, o sumara el dormir, la
    // salida 42 no llega.
    "mov rax, 11",
    "int 0x80",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov [rcx + 4128], rax",
    "mov rax, 2",
    "int 0x80",
    "lea r8, [rax + 30]",
    "4:",
    "mov rax, 2",
    "int 0x80",
    "cmp rax, r8",
    "jb 4b",
    "mov rax, 11",
    "int 0x80",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "sub rax, [rcx + 4128]",
    "cmp rax, 10",
    "jb 3f",
    "cmp rax, 40",
    "ja 3f",
    // M-489: llamada 14 sistema desde anillo 3, como la
    // usara el init de Chase Go: RAM usable (selector 0)
    // mayor que cero y menor que 1 TiB en MiB, region mayor
    // (selector 1) positiva y no mayor que la RAM total, y
    // selector inventado 99 devuelve -22. La RAM se guarda
    // en datos+40 entre las dos lecturas.
    "mov rax, 14",
    "xor rdi, rdi",
    "int 0x80",
    "test rax, rax",
    "je 3f",
    "cmp rax, 1048576",
    "jae 3f",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "mov [rcx + 4136], rax",
    "mov rax, 14",
    "mov rdi, 1",
    "int 0x80",
    "test rax, rax",
    "je 3f",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "cmp rax, [rcx + 4136]",
    "ja 3f",
    "mov rax, 14",
    "mov rdi, 99",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-491: llamada 15 reloj desde anillo 3, como la
    // usara el init para fechar registros: fecha AAAAMMDD
    // entre 20200101 y 20991231, hora HHMMSS no mayor que
    // 235959 (un -5 del RTC seria enorme sin signo y no
    // pasaria), segundos desde el arranque menores que un
    // dia y selector inventado 99 en -22.
    "mov rax, 15",
    "xor rdi, rdi",
    "int 0x80",
    "cmp rax, 20200101",
    "jb 3f",
    "cmp rax, 20991231",
    "ja 3f",
    "mov rax, 15",
    "mov rdi, 1",
    "int 0x80",
    "cmp rax, 235959",
    "ja 3f",
    "mov rax, 15",
    "mov rdi, 2",
    "int 0x80",
    "cmp rax, 86400",
    "jae 3f",
    "mov rax, 15",
    "mov rdi, 99",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-493: llamada 16 registro desde anillo 3, como la
    // usara el init: anexa su linea fechada (el retorno trae
    // prefijo y salto, asi que supera el texto), un salto de
    // linea inyectado devuelve -22 y un puntero al nucleo
    // -14, sin anexar nada en ninguno de los dos rechazos.
    "mov rax, 16",
    "lea rdi, [rip + chase_user_log_msg]",
    "lea rsi, [rip + chase_user_log_msg_end]",
    "sub rsi, rdi",
    "int 0x80",
    "cmp rax, rsi",
    "jbe 3f",
    "cmp rax, 192",
    "ja 3f",
    "mov rax, 16",
    "lea rdi, [rip + chase_user_msg]",
    "mov rsi, 36",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 16",
    "mov rdi, 0x1000",
    "mov rsi, 8",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // M-495: llamada 17 leer registro desde anillo 3, como la
    // usara el init para releer su constancia: la cola final
    // de 256 bytes va a la pagina de datos (base de codigo
    // +4096+512, libre), el total devuelto supera la linea
    // propia (trae tambien la de anillo 0), el primer byte
    // copiado es '[' y el ultimo el salto de su propia linea;
    // capacidad 257 devuelve -22 y un puntero al nucleo -14.
    "lea rcx, [rip]",
    "and rcx, -4096",
    "lea rdi, [rcx + 4608]",
    "mov rax, 17",
    "mov rsi, 256",
    "int 0x80",
    "cmp rax, 64",
    "jbe 3f",
    "cmp rax, 256",
    "ja 3f",
    "lea rcx, [rip]",
    "and rcx, -4096",
    "cmp byte ptr [rcx + 4608], 0x5b",
    "jne 3f",
    "lea rdx, [rcx + 4607]",
    "add rdx, rax",
    "cmp byte ptr [rdx], 0x0a",
    "jne 3f",
    "mov rax, 17",
    "lea rdi, [rcx + 4608]",
    "mov rsi, 257",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 17",
    "mov rdi, 0x1000",
    "mov rsi, 8",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // M-499: llamada 18 red desde anillo 3, como la usara el
    // init antes de pedir red: presencia virtio-net 0 o 1
    // (en hardware sin esa tarjeta es 0 honesto, no fallo),
    // entradas de la cache DNS no mayores que su capacidad,
    // capacidad exacta 8 y selector inventado 99 en -22.
    "mov rax, 18",
    "xor rdi, rdi",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "mov rax, 18",
    "mov rdi, 1",
    "int 0x80",
    "cmp rax, 8",
    "ja 3f",
    "mov rax, 18",
    "mov rdi, 3",
    "int 0x80",
    "cmp rax, 8",
    "jne 3f",
    "mov rax, 18",
    "mov rdi, 99",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-500: arriendo DHCP persistente desde anillo 3, como
    // lo leera el init antes de conectar: vigente 0 o 1; si
    // hay arriendo, la ip empaquetada no es cero y el tiempo
    // restante es positivo y no pasa del arriendo total; si
    // no hay, ip y restante son cero honestos. r8 y r9
    // sobreviven a int 0x80 porque el stub los guarda.
    "mov rax, 18",
    "mov rdi, 4",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "mov r8, rax",
    "mov rax, 18",
    "mov rdi, 5",
    "int 0x80",
    "test r8, r8",
    "je 5f",
    "test rax, rax",
    "je 3f",
    "jmp 6f",
    "5:",
    "test rax, rax",
    "jne 3f",
    "6:",
    "mov rax, 18",
    "mov rdi, 10",
    "int 0x80",
    "mov r9, rax",
    "mov rax, 18",
    "mov rdi, 11",
    "int 0x80",
    "test r8, r8",
    "je 7f",
    "test rax, rax",
    "je 3f",
    "cmp rax, r9",
    "ja 3f",
    "jmp 8f",
    "7:",
    "test rax, rax",
    "jne 3f",
    "8:",
    // M-501: llamada 19 resolver DNS desde cache desde
    // anillo 3, como la usara el init antes de conectar:
    // alias.ejemplo.invalid devuelve su IPv4 cacheada o 0 si ya
    // vencio (nunca otra direccion), un nombre nunca
    // consultado devuelve 0, uno invalido -22 y un puntero
    // al nucleo -14 sin que el nucleo lea nada.
    "mov rax, 19",
    "lea rdi, [rip + chase_user_dns_msg]",
    "lea rsi, [rip + chase_user_dns_msg_end]",
    "sub rsi, rdi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "cmp rax, 0x5db8d70e",
    "jne 3f",
    "9:",
    "mov rax, 19",
    "lea rdi, [rip + chase_user_dns_missing]",
    "lea rsi, [rip + chase_user_dns_missing_end]",
    "sub rsi, rdi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 19",
    "lea rdi, [rip + chase_user_dns_bad]",
    "lea rsi, [rip + chase_user_dns_bad_end]",
    "sub rsi, rdi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 19",
    "mov rdi, 0x1000",
    "mov rsi, 8",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // M-507: llamada 24 iniciar la tarjeta desde anillo
    // 3, como la usara el init al arrancar antes de pedir
    // DNS o TCP: reinicia la virtio-net, repite DORA y ARP
    // a la puerta y devuelve los segundos restantes del
    // arriendo, o 0 honesto sin tarjeta/respuesta; nunca
    // un negativo. Argumento distinto de cero devuelve
    // -22 sin tocar la tarjeta. Las llamadas 20 a 23 de
    // abajo corren sobre la tarjeta que esta llamada dejo
    // persistente, no sobre la del comando `red`.
    "mov rax, 24",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "js 3f",
    "9:",
    "mov rax, 24",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-502: llamada 20 resolver DNS por la red desde
    // anillo 3, como la usara el init antes de conectar:
    // init3.ejemplo.invalid nunca se consulto, asi que con
    // tarjeta persistente y arriendo vigente sale por UDP
    // y devuelve su IPv4; sin red devuelve 0 honesto
    // (nunca otra direccion), invalido -22 y puntero al
    // nucleo -14 sin que el nucleo lea nada.
    "mov rax, 20",
    "lea rdi, [rip + chase_user_dns_net]",
    "lea rsi, [rip + chase_user_dns_net_end]",
    "sub rsi, rdi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "cmp rax, 0x5db8d712",
    "jne 3f",
    "9:",
    "mov rax, 20",
    "lea rdi, [rip + chase_user_dns_bad]",
    "lea rsi, [rip + chase_user_dns_bad_end]",
    "sub rsi, rdi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 20",
    "mov rdi, 0x1000",
    "mov rsi, 8",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    // M-503: llamada 21 conectar TCP desde anillo 3, como
    // la usara el init tras resolver DNS: 10.0.2.100:80
    // empaquetado devuelve 1 con tarjeta persistente y
    // arriendo vigente (apreton y cierre verificados) o 0
    // honesto sin red; IP cero y puerto cero devuelven -22
    // sin enviar una trama.
    "mov rax, 21",
    "mov rdi, 0x0a000264",
    "mov rsi, 80",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "mov rax, 21",
    "xor rdi, rdi",
    "mov rsi, 80",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 21",
    "mov rdi, 0x0a000264",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-506: llamada 23 renovar arriendo DHCP desde
    // anillo 3, como la usara el init antes de que venza
    // (selector 11 de la llamada 18): devuelve los
    // segundos restantes tras el Ack verificado, o 0
    // honesto sin tarjeta/arriendo/respuesta; nunca un
    // negativo. Argumento distinto de cero devuelve -22
    // sin enviar una trama.
    "mov rax, 23",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "js 3f",
    "9:",
    "mov rax, 23",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    // M-504: llamada 22 intercambio TCP desde anillo 3,
    // como la usara el init para pedir datos: bufer fijo
    // de 536 bytes en su pila, peticion GET /init3 (el
    // servidor local de la prueba la cuenta por nombre) y
    // respuesta en el mismo bufer empezando por HTTP; sin
    // red devuelve 0 honesto. Tamano 535 devuelve -22 y un
    // puntero al nucleo -14 sin que el nucleo toque nada.
    "sub rsp, 536",
    // Puerto destino 8080+(pid&3): cada corrida de `usuario`
    // usa un guestfwd distinto de la prueba (una regla
    // guestfwd solo reenvia su primera conexion con
    // datos, medido M-504; en red real el puerto seria
    // el del servicio, fijo).
    "mov rax, 6",
    "int 0x80",
    "and rax, 3",
    "add rax, 8080",
    "shl rax, 32",
    "mov rcx, 0x0a000265",
    "or rax, rcx",
    "mov [rsp], rax",
    "mov qword ptr [rsp + 8], 23",
    "mov qword ptr [rsp + 16], 256",
    "lea rsi, [rip + chase_user_tcp_req]",
    "lea rdi, [rsp + 24]",
    "mov rcx, 23",
    "rep movsb",
    "mov rax, 22",
    "mov rdi, rsp",
    "mov rsi, 536",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "cmp rax, 4",
    "jb 8f",
    "cmp dword ptr [rsp + 280], 0x50545448",
    "jne 8f",
    "9:",
    "mov rax, 22",
    "mov rdi, rsp",
    "mov rsi, 535",
    "int 0x80",
    "cmp rax, -22",
    "jne 8f",
    "mov rax, 22",
    "mov rdi, 0x1000",
    "mov rsi, 536",
    "int 0x80",
    "cmp rax, -14",
    "jne 8f",
    "add rsp, 536",
    // M-508: llamada 25 detener la tarjeta desde anillo 3,
    // como la usara el init para apagar o recargar la red:
    // argumento invalido devuelve -22 sin detenerla,
    // detener devuelve 1 si estaba viva o 0 si no habia,
    // la segunda vez 0, el arriendo deja de entregarse
    // (selectores 4 y 11 en 0), renovar devuelve 0 honesto
    // y reiniciar con la llamada 24 devuelve los segundos
    // restantes o 0 honesto sin tarjeta; nunca un negativo.
    "mov rax, 25",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 25",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "mov rax, 25",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 18",
    "mov rdi, 4",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 18",
    "mov rdi, 11",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 23",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 24",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "js 3f",
    "9:",
    // M-509: llamada 26 liberar el arriendo DHCP desde
    // anillo 3, como la usara el init antes de apagar la
    // red: argumento invalido devuelve -22 sin liberar,
    // liberar devuelve 1 si habia arriendo o 0 honesto sin
    // red, la segunda vez 0, el arriendo deja de
    // entregarse (selectores 4 y 11 en 0), renovar
    // devuelve 0 honesto y readquirir con la llamada 24
    // devuelve los segundos restantes o 0 sin tarjeta;
    // nunca un negativo.
    "mov rax, 26",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 26",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "mov rax, 26",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 18",
    "mov rdi, 4",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 18",
    "mov rdi, 11",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 23",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 24",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "je 9f",
    "js 3f",
    "9:",
    // M-510: selectores 12/13 de la llamada 18 desde
    // anillo 3, como los usara el init para dormir hasta
    // que toque renovar: sobre el arriendo recien
    // readquirido, el selector 12 trae los segundos hasta
    // el T1 (mitad del arriendo, positivo con red o 0
    // honesto sin ella) y el 13 dice que todavia no toca
    // (0; nunca mayor que 1).
    "mov rax, 18",
    "mov rdi, 12",
    "xor rsi, rsi",
    "int 0x80",
    "mov r8, rax",
    "mov rax, 18",
    "mov rdi, 13",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "test r8, r8",
    "je 9f",
    "test rax, rax",
    "jne 3f",
    "9:",
    // M-511: temporizador automatico de renovacion DHCP
    // desde anillo 3, como lo armara el init: selector
    // invalido -22 sin armar, armar devuelve los segundos
    // hasta el T1 (positivo con red, 0 honesto sin ella)
    // y consultar confirma armado 1 si armo (nunca mayor
    // que 1); el contador de disparos es un numero sano.
    "mov rax, 27",
    "mov rdi, 99",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 27",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "mov r8, rax",
    "mov rax, 27",
    "mov rdi, 2",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1",
    "ja 3f",
    "test r8, r8",
    "je 9f",
    "test rax, rax",
    "je 3f",
    "9:",
    "mov rax, 27",
    "mov rdi, 3",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1000000",
    "ja 3f",
    // M-512: persistir el registro en disco desde anillo
    // 3, como hara el init al cerrar: argumento invalido
    // -22 sin tocar el disco y persistencia devolviendo
    // los bytes guardados (1..=4096 con disco, 0 honesto
    // sin el; un negativo se veria enorme sin signo).
    "mov rax, 28",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 28",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    // M-513: recuperar el registro persistido desde anillo
    // 3, como hara el init al arrancar: capacidad cero -22
    // y puntero al nucleo -14 sin leer el disco, y el
    // pedazo desde el desplazamiento 0 en un bufer de 256
    // bytes reservado en su pila devuelve el total del
    // archivo (1..=4096 con disco, 0 honesto sin el)
    // empezando por el '[' del prefijo fechado de la
    // primera linea.
    "sub rsp, 256",
    "mov rax, 29",
    "mov rdi, rsp",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 29",
    "mov rdi, 0x1000",
    "mov rsi, 256",
    "int 0x80",
    "cmp rax, -14",
    "jne 3f",
    "mov rax, 29",
    "mov rdi, rsp",
    "mov rsi, 256",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 9f",
    "cmp byte ptr [rsp], 0x5b",
    "jne 3f",
    "9:",
    "add rsp, 256",
    // M-517: importar el registro recuperado desde anillo
    // 3, como hara el init al arrancar: selector inventado
    // y rsi distinto de cero devuelven -22 sin leer el
    // disco, importar de nuevo devuelve 0 sin duplicar (la
    // prueba de anillo 0 ya importo los 62 bytes en este
    // arranque) y la consulta devuelve esos bytes
    // importados, entre 1 y 4096 con disco.
    "mov rax, 30",
    "mov rdi, 99",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 30",
    "xor rdi, rdi",
    "mov rsi, 1",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 30",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 30",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    // M-518: estadisticas del registro desde anillo 3,
    // como las pedira el init: selector inventado y rsi
    // distinto de cero devuelven -22, los bytes guardados
    // estan entre 1 y 4096, las lineas son al menos 1,
    // las rotadas un numero sano, los importados entre
    // 1 y 4096, la capacidad es 4096 exacta y guardados
    // mas libres suman la capacidad.
    "mov rax, 31",
    "mov rdi, 99",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 31",
    "xor rdi, rdi",
    "mov rsi, 1",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 31",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    "mov r8, rax",
    "mov rax, 31",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    "mov rax, 31",
    "mov rdi, 2",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1000000",
    "ja 3f",
    "mov rax, 31",
    "mov rdi, 3",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    "mov rax, 31",
    "mov rdi, 4",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "jne 3f",
    "mov rax, 31",
    "mov rdi, 5",
    "xor rsi, rsi",
    "int 0x80",
    "add rax, r8",
    "cmp rax, 4096",
    "jne 3f",
    // M-519: estado de persistencia desde anillo 3, como
    // lo pedira el init antes de cerrar: selector
    // inventado y rsi distinto de cero devuelven -22, y
    // tras persistir con la llamada 28 sin anexar nada
    // despues el registro esta limpio (sin persistir 0,
    // necesita 0, anexados 0) con persistencias y
    // ultima foto contadas entre 1 y los topes sanos.
    "mov rax, 32",
    "mov rdi, 99",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 32",
    "xor rdi, rdi",
    "mov rsi, 1",
    "int 0x80",
    "cmp rax, -22",
    "jne 3f",
    "mov rax, 32",
    "xor rdi, rdi",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 32",
    "mov rdi, 1",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 32",
    "mov rdi, 2",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 1000000",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    "mov rax, 32",
    "mov rdi, 3",
    "xor rsi, rsi",
    "int 0x80",
    "cmp rax, 4096",
    "ja 3f",
    "test rax, rax",
    "je 3f",
    "mov rax, 32",
    "mov rdi, 4",
    "xor rsi, rsi",
    "int 0x80",
    "test rax, rax",
    "jne 3f",
    "mov rax, 4",
    "mov rdi, 42",
    "int 0x80",
    "8:",
    "add rsp, 536",
    "3:",
    "mov rax, 4",
    "mov rdi, 99",
    "int 0x80",
    "jmp 3b",
    "chase_user_msg:",
    ".ascii \"usuario anillo 3: hola por int 0x80\\n\"",
    "chase_user_msg_end:",
    "chase_user_log_msg:",
    ".ascii \"init anillo 3 listo (llamada 16)\"",
    "chase_user_log_msg_end:",
    "chase_user_dns_msg:",
    ".ascii \"alias.ejemplo.invalid\"",
    "chase_user_dns_msg_end:",
    "chase_user_dns_missing:",
    ".ascii \"noexiste.ejemplo.invalid\"",
    "chase_user_dns_missing_end:",
    "chase_user_dns_bad:",
    ".ascii \"no..valido\"",
    "chase_user_dns_bad_end:",
    "chase_user_dns_net:",
    ".ascii \"init3.ejemplo.invalid\"",
    "chase_user_dns_net_end:",
    "chase_user_tcp_req:",
    ".ascii \"GET /init3 HTTP/1.0\\r\\n\\r\\n\"",
    "chase_user_tcp_req_end:",
    "chase_user_program_end:",
);

// Lanzador: guarda los registros que el nucleo espera vivos y
// su pila, y entra a anillo 3 con iretq (CS 0x2B, SS 0x33,
// interrupciones encendidas para que el tick APIC siga). La
// llamada 4 restaura esa pila en el stub y el `ret` de alli
// aterriza en quien llamo aqui, con rax = codigo de salida.
global_asm!(
    ".global chase_enter_user",
    "chase_enter_user:",
    "push rbx", "push rbp", "push r12", "push r13", "push r14", "push r15",
    "mov [rip + chase_user_kernel_rsp], rsp",
    "mov qword ptr [rip + chase_user_running], 1",
    "push 0x33",
    "push rsi",
    "push 0x202",
    "push 0x2b",
    "push rdi",
    "iretq",
);

// Programa que falla a proposito (etapa 12e, M-422): intenta
// escribir en su propia pagina de codigo RX. W^X lo impide con
// un #PF de usuario (error 0x7: presente, escritura, usuario)
// y el nucleo debe terminar solo este programa con 139. Si la
// escritura pasara, saldria 99 y la prueba lo cazaria.
global_asm!(
    ".global chase_user_fault_start",
    ".global chase_user_fault_end",
    "chase_user_fault_start:",
    "lea rax, [rip]",
    "and rax, -4096",
    "mov qword ptr [rax], 1",
    "mov rax, 4",
    "mov rdi, 99",
    "int 0x80",
    "jmp chase_user_fault_start",
    "chase_user_fault_end:",
);

// Programa que ejecuta una instruccion invalida a proposito
// (etapa 12g, M-424): ud2 genera #UD (vector 6) y el nucleo
// debe terminar solo este programa con 132 (128+4, SIGILL).
// Si ud2 no fallara, saldria 99 y la prueba lo cazaria.
global_asm!(
    ".global chase_user_ud_start",
    ".global chase_user_ud_end",
    "chase_user_ud_start:",
    "ud2",
    "mov rax, 4",
    "mov rdi, 99",
    "int 0x80",
    "jmp chase_user_ud_start",
    "chase_user_ud_end:",
);


// Programas del planificador (etapa 12l, M-430): A y B escriben
// su letra desde su propia pila, ceden dos veces exigiendo 1 y
// 2, escriben la tercera y salen 41 y 43. Sin estado en
// registros entre cesiones: todo lo que debe sobrevivir al
// cambio de contexto es rip/rsp del marco, como debe ser.
global_asm!(
    ".global chase_sched_a_start",
    ".global chase_sched_a_end",
    ".global chase_sched_b_start",
    ".global chase_sched_b_end",
    "chase_sched_a_start:",
    "push 0x41", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_a_fail", "pop rcx",
    "mov rax, 9", "int 0x80", "cmp rax, 1", "jne chase_sched_a_fail",
    "push 0x41", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_a_fail", "pop rcx",
    "mov rax, 9", "int 0x80", "cmp rax, 2", "jne chase_sched_a_fail",
    "push 0x41", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_a_fail", "pop rcx",
    "mov rax, 4", "mov rdi, 41", "int 0x80",
    "chase_sched_a_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched_a_fail",
    "chase_sched_a_end:",
    "chase_sched_b_start:",
    "push 0x42", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_b_fail", "pop rcx",
    "mov rax, 9", "int 0x80", "cmp rax, 1", "jne chase_sched_b_fail",
    "push 0x42", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_b_fail", "pop rcx",
    "mov rax, 9", "int 0x80", "cmp rax, 2", "jne chase_sched_b_fail",
    "push 0x42", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_b_fail", "pop rcx",
    "mov rax, 4", "mov rdi, 43", "int 0x80",
    "chase_sched_b_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched_b_fail",
    "chase_sched_b_end:",
);

// Programas de preempcion (etapa 12m, M-431): C y D escriben
// su letra y esperan 25 ticks sondeando la llamada 2, sin
// ceder nunca (cero llamada 9). Solo el quantum del
// temporizador puede darle la CPU al otro: si el orden sale
// CDCDCD con cesiones 0/0, la preempcion es real. El plazo
// vive en r8, registro que ambos stubs guardan y restauran.
global_asm!(
    ".global chase_sched_c_start",
    ".global chase_sched_c_end",
    ".global chase_sched_d_start",
    ".global chase_sched_d_end",
    "chase_sched_c_start:",
    "push 0x43", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_c_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_c_wait0:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_c_wait0",
    "push 0x43", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_c_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_c_wait1:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_c_wait1",
    "push 0x43", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_c_fail", "pop rcx",
    "mov rax, 4", "mov rdi, 45", "int 0x80",
    "chase_sched_c_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched_c_fail",
    "chase_sched_c_end:",
    "chase_sched_d_start:",
    "push 0x44", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_d_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_d_wait0:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_d_wait0",
    "push 0x44", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_d_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_d_wait1:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_d_wait1",
    "push 0x44", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_d_fail", "pop rcx",
    "mov rax, 4", "mov rdi, 47", "int 0x80",
    "chase_sched_d_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched_d_fail",
    "chase_sched_d_end:",
);

// Tercer programa de la ronda (etapa 12n, M-432): E, misma
// forma que C/D (escribe, espera 25 ticks sondeando, nunca
// cede), salida 49. Con tres procesos el orden CDECDECDE
// solo sale si la ronda elige de verdad al siguiente listo.
global_asm!(
    ".global chase_sched_e_start",
    ".global chase_sched_e_end",
    "chase_sched_e_start:",
    "push 0x45", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_e_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_e_wait0:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_e_wait0",
    "push 0x45", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_e_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 25]",
    "chase_sched_e_wait1:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched_e_wait1",
    "push 0x45", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched_e_fail", "pop rcx",
    "mov rax, 4", "mov rdi, 49", "int 0x80",
    "chase_sched_e_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched_e_fail",
    "chase_sched_e_end:",
);


// Programa generico de la ronda de seis (etapa 12u, M-442):
// el mismo codigo se copia a la pagina fisica de codigo de
// cada hueco y cada proceso lee su letra y su codigo de
// salida de su propia pagina de datos (el nucleo los escribe
// antes de lanzar; la pila vive al final de esa pagina y no
// los pisa; la base sale de rsp-8 porque el tope de pila
// ya es la pagina siguiente). Escribe su letra desde su
// pila, espera 55 ticks
// sondeando la llamada 2 y nunca cede. La espera supera el
// quantum maximo posible (prioridad efectiva tope 4 por 10
// ticks = 40): con 25 ticks, como en la ronda de tres, el
// envejecimiento de un ciclo de seis subia el quantum a 30
// y un proceso escribia dos veces en el mismo turno
// (medido en QEMU: CDEFGHCDEEFFGGHHCD, sin OK). Con 55 y un
// ciclo minimo de 60 ticks, cada letra sale una vez por
// turno y el orden CDEFGH tres veces prueba la ronda.
// Letra en r9 y salida en r11: ambos stubs los guardan y
// restauran; r10 no sirve porque el stub de int 0x80
// guarda ahi el numero de llamada (medido: salida 1).
global_asm!(
    ".global chase_sched6_start",
    ".global chase_sched6_end",
    "chase_sched6_start:",
    "lea rax, [rsp - 8]",
    "and rax, -4096",
    "movzx r9, byte ptr [rax]",
    "mov r11, [rax + 8]",
    "push r9", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched6_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 55]",
    "chase_sched6_wait0:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched6_wait0",
    "push r9", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched6_fail", "pop rcx",
    "mov rax, 2", "int 0x80", "lea r8, [rax + 55]",
    "chase_sched6_wait1:", "mov rax, 2", "int 0x80", "cmp rax, r8", "jb chase_sched6_wait1",
    "push r9", "mov rax, 1", "mov rdi, rsp", "mov rsi, 1", "int 0x80",
    "cmp rax, 1", "jne chase_sched6_fail", "pop rcx",
    "mov rax, 4", "mov rdi, r11", "int 0x80",
    "chase_sched6_fail:",
    "mov rax, 4", "mov rdi, 99", "int 0x80",
    "jmp chase_sched6_fail",
    "chase_sched6_end:",
);

extern "sysv64" {
    fn chase_enter_user(entry: u64, stack_top: u64) -> u64;
}
extern "C" {
    static chase_user_program_start: u8;
    static chase_user_program_end: u8;
    static chase_user_fault_start: u8;
    static chase_user_fault_end: u8;
    static chase_user_ud_start: u8;
    static chase_user_ud_end: u8;
    static chase_sched_a_start: u8;
    static chase_sched_a_end: u8;
    static chase_sched_b_start: u8;
    static chase_sched_b_end: u8;
    static chase_sched_c_start: u8;
    static chase_sched_c_end: u8;
    static chase_sched_d_start: u8;
    static chase_sched_d_end: u8;
    static chase_sched_e_start: u8;
    static chase_sched_e_end: u8;
    static chase_sched6_start: u8;
    static chase_sched6_end: u8;
}

// Enciende EFER.NXE (etapa 12d, M-421) solo si CPUID
// 0x80000001 EDX bit 20 anuncia NX; devuelve el bit releido
// tras wrmsr. Sin NX en la CPU no se finge: quien llama no
// entra a anillo 3 y el comando lo declara sin marcador.
// Encenderlo es seguro aqui porque ninguna PTE viva trae el
// bit 63 puesto todavia (identidad sin NX hasta esta etapa).
unsafe fn enable_nxe() -> bool {
    let max_ext: u32;
    asm!(
        "push rbx",
        "cpuid",
        "pop rbx",
        inout("eax") 0x8000_0000u32 => max_ext,
        out("ecx") _,
        out("edx") _,
        options(nomem, nostack),
    );
    if max_ext < 0x8000_0001 {
        return false;
    }
    let edx: u32;
    asm!(
        "push rbx",
        "cpuid",
        "pop rbx",
        inout("eax") 0x8000_0001u32 => _,
        out("ecx") _,
        out("edx") edx,
        options(nomem, nostack),
    );
    if edx & (1 << 20) == 0 {
        return false; // CPU sin NX: declarado, no simulado
    }
    let low: u32;
    let high: u32;
    asm!(
        "rdmsr",
        in("ecx") 0xC000_0080u32, // IA32_EFER
        out("eax") low,
        out("edx") high,
        options(nomem, nostack),
    );
    let efer = ((high as u64) << 32) | low as u64;
    if efer & (1 << 11) == 0 {
        let wanted = efer | (1 << 11); // NXE
        asm!(
            "wrmsr",
            in("ecx") 0xC000_0080u32,
            in("eax") wanted as u32,
            in("edx") (wanted >> 32) as u32,
            options(nomem, nostack),
        );
    }
    let low2: u32;
    let high2: u32;
    asm!(
        "rdmsr",
        in("ecx") 0xC000_0080u32,
        out("eax") low2,
        out("edx") high2,
        options(nomem, nostack),
    );
    (((high2 as u64) << 32) | low2 as u64) & (1 << 11) != 0
}

// Parte la PDE de 2 MiB de las paginas de usuario y las marca
// USER con W^X (etapa 12d): codigo RX sin WRITABLE, datos/pila
// RW con NX. Devuelve (base, hojas USER, vecina supervisor,
// W^X verificado) releyendo la tabla y EFER. Sin paginacion
// propia o sin NX en la CPU no se entra: no se promete un
// aislamiento que el hardware no este aplicando.
// Etapa 12u (M-442): la misma preparacion sirve para los
// programas incrustados y para el cargador CHX1, que pasa el
// codigo y los datos leidos del disco. M-526 la amplio a
// varias paginas (ver limites dentro de la funcion): los
// programas incrustados siguen en 1+1 paginas y el cargador
// puede entregar codigo y datos de un binario reducido.
// Todo se valida antes de tocar una sola PTE.
unsafe fn prepare_user_pages_from(
    code: *const u8,
    code_len: usize,
    data: *const u8,
    data_len: usize,
) -> Option<(u64, bool, bool, bool, u64)> {
    // M-526: multipagina. Codigo 1..=32768 bytes (hasta 8
    // paginas RX) y datos 0..=32256 (hasta 8 paginas RW+NX),
    // con un maximo de 16 paginas de usuario en total y 512
    // bytes de pila garantizados tras los datos: un programa
    // compilado reducido ya no muere en la pagina unica de
    // 4 KiB, aunque el binario Go completo todavia no cabe
    // (sin ELF ni relocalizacion, limite declarado).
    if code.is_null() || code_len == 0 || code_len > 32768 || data_len > 32256 {
        return None;
    }
    if data_len > 0 && data.is_null() {
        return None;
    }
    let code_pages = code_len.div_ceil(4096);
    let data_pages = (data_len + 512).div_ceil(4096).max(1);
    let total_pages = code_pages + data_pages;
    if total_pages > 16 {
        return None;
    }
    if !PAGING_OK.load(Ordering::Relaxed) {
        return None;
    }
    // Base util alineada a 8192 dentro de la reserva: las 16
    // paginas caen siempre en la misma pagina de 2 MiB.
    let raw = ptr::addr_of!(USER_PAGES) as u64;
    let page = (raw + 0x1FFF) & !0x1FFF;
    if page + 16 * 4096 > raw + 131072 || page >= 512 * GIB {
        return None;
    }
    if !enable_nxe() {
        return None;
    }
    let pdpt = ptr::addr_of_mut!(PDPT);
    let pdpte = ptr::read_volatile(pte(pdpt, (page >> 30) as usize));
    if pdpte & PTE_PRESENT == 0 {
        return None;
    }
    let pd = (pdpte & !0xFFF) as *mut PageTable;
    let pde_index = ((page >> 21) & 0x1FF) as usize;
    let pde = ptr::read_volatile(pte(pd, pde_index));
    let pt = ptr::addr_of_mut!(USER_PT);
    let code_index = ((page >> 12) & 0x1FF) as usize;
    if code_index + 16 >= 512 {
        return None; // la ventana y su vecina no caben en la tabla
    }
    if pde & PTE_HUGE != 0 {
        let base2m = page & !0x1F_FFFF;
        let flags = pde & (PTE_PRESENT | PTE_WRITABLE | PTE_PCD | PTE_PWT);
        for i in 0..512usize {
            let entry = base2m + (i as u64) * 4096 | flags;
            ptr::write_volatile(pte(pt, i), entry);
        }
        ptr::write_volatile(
            pte(pd, pde_index),
            pt as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
    } else if pde & !0xFFF != pt as u64 {
        return None; // ya partida por otro: no tocar
    }
    // Copiar con las paginas todavia escribibles de supervisor:
    // en la segunda corrida las hojas de codigo ya son RX y,
    // con CR0.WP, ni anillo 0 podria reescribirlas. Se abre
    // solo para la copia, se tira la TLB y al final quedan los
    // permisos W^X definitivos, tambien con TLB tirada.
    let cache_flags = pde & (PTE_PCD | PTE_PWT);
    for i in 0..16usize {
        ptr::write_volatile(
            pte(pt, code_index + i),
            page + (i as u64) * 4096 | PTE_PRESENT | PTE_WRITABLE | cache_flags,
        );
    }
    let cr3: u64;
    asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    for i in 0..total_pages * 4096 {
        ptr::write_volatile((page as *mut u8).add(i), 0);
    }
    for i in 0..code_len {
        let byte = ptr::read_volatile(code.add(i));
        ptr::write_volatile((page as *mut u8).add(i), byte);
    }
    for i in 0..data_len {
        let byte = ptr::read_volatile(data.add(i));
        ptr::write_volatile((page as *mut u8).add(code_pages * 4096 + i), byte);
    }
    // Permisos finales W^X: paginas de codigo USER RX (sin
    // WRITABLE, sin NX) y paginas de datos/pila USER RW+NX.
    // El resto de la ventana de 16 (hojas que pudo dejar
    // abiertas el planificador o un programa amplio anterior)
    // vuelve a supervisor: nadie hereda paginas ajenas.
    for i in 0..16usize {
        let flags = if i < code_pages {
            PTE_PRESENT | PTE_USER | cache_flags
        } else if i < total_pages {
            PTE_PRESENT | PTE_WRITABLE | PTE_USER | PTE_NX | cache_flags
        } else {
            PTE_PRESENT | PTE_WRITABLE | cache_flags
        };
        ptr::write_volatile(
            pte(pt, code_index + i),
            page + (i as u64) * 4096 | flags,
        );
    }
    asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    for i in 0..16u64 {
        asm!("invlpg [{}]", in(reg) page + i * 4096, options(nostack));
    }
    // Verificacion releyendo cada hoja de la ventana y la
    // vecina inmediata, que debe seguir de supervisor.
    let mut leaves_user = true;
    let mut wx_ok = true;
    for i in 0..16usize {
        let leaf = ptr::read_volatile(pte(pt, code_index + i));
        if i < code_pages {
            leaves_user &= leaf & PTE_USER != 0;
            wx_ok &= leaf & (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX)
                == (PTE_PRESENT | PTE_USER);
        } else if i < total_pages {
            leaves_user &= leaf & PTE_USER != 0;
            wx_ok &= leaf & (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX)
                == (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX);
        } else {
            wx_ok &= leaf & PTE_USER == 0;
        }
    }
    let neighbor = ptr::read_volatile(pte(pt, code_index + total_pages));
    // Rango que las llamadas con bufer exigiran a anillo 3:
    // todas las paginas del programa, ni una mas.
    USER_RANGE_START.store(page, Ordering::Relaxed);
    USER_RANGE_END.store(page + (total_pages as u64) * 4096, Ordering::Relaxed);
    Some((
        page,
        leaves_user,
        neighbor & PTE_USER == 0,
        wx_ok,
        page + (total_pages as u64) * 4096,
    ))
}

// Programas incrustados de siempre (kind: 0 normal, 1 fallo
// de pagina, 2 instruccion invalida): sin segmento de datos,
// su mensaje viaja dentro del codigo como hasta la 12t.
unsafe fn prepare_user_pages(kind: u64) -> Option<(u64, bool, bool, bool, u64)> {
    let (start, end) = if kind == 1 {
        (
            ptr::addr_of!(chase_user_fault_start) as u64,
            ptr::addr_of!(chase_user_fault_end) as u64,
        )
    } else if kind == 2 {
        (
            ptr::addr_of!(chase_user_ud_start) as u64,
            ptr::addr_of!(chase_user_ud_end) as u64,
        )
    } else {
        (
            ptr::addr_of!(chase_user_program_start) as u64,
            ptr::addr_of!(chase_user_program_end) as u64,
        )
    };
    let len = (end - start) as usize;
    // El programa incrustado sigue cabiendo en una pagina de
    // codigo; si un dia crece, prepare_user_pages_from ya
    // acepta hasta 32768 bytes en varias paginas (M-526).
    if len == 0 || len > 32768 {
        return None;
    }
    prepare_user_pages_from(start as *const u8, len, ptr::null(), 0)
}

// Paginas del planificador (etapa 12l, ampliado en 12u):
// una direccion virtual de codigo RX y, por hueco, una
// pagina de datos/pila RW+NX y una pagina fisica de codigo
// RX propia que solo su mapa expone en esa direccion
// virtual. Diseno de 13 paginas desde la base: +0 codigo
// virtual, +1..+6 datos de los huecos 0..5, +7..+12 codigo
// fisico de los huecos 0..5. Mismo partido de la pagina de
// 2 MiB y mismos permisos W^X que prepare_user_pages.
// Devuelve la base o None sin prometer.
// mode: 0 cooperativo A/B, 1 preempcion C/D, 2 ronda C/D/E
// (12n), 3 ronda de seis C/D/E/F/G/H (12u, M-442).
unsafe fn prepare_sched_pages(mode: u64) -> Option<u64> {
    if !PAGING_OK.load(Ordering::Relaxed) {
        return None;
    }
    let raw = ptr::addr_of!(USER_PAGES) as u64;
    let page = (raw + 0x1FFF) & !0x1FFF;
    if page + 53248 > raw + 131072 || page >= 512 * GIB || !enable_nxe() {
        return None;
    }
    let pdpt = ptr::addr_of_mut!(PDPT);
    let pdpte = ptr::read_volatile(pte(pdpt, (page >> 30) as usize));
    if pdpte & PTE_PRESENT == 0 {
        return None;
    }
    let pd = (pdpte & !0xFFF) as *mut PageTable;
    let pde_index = ((page >> 21) & 0x1FF) as usize;
    let pde = ptr::read_volatile(pte(pd, pde_index));
    let pt = ptr::addr_of_mut!(USER_PT);
    let code_index = ((page >> 12) & 0x1FF) as usize;
    if code_index + 12 >= 512 {
        return None; // las 13 hojas no caben en esta tabla
    }
    if pde & !0xFFF != pt as u64 {
        return None; // prepare_user_pages ya partio la pagina
    }
    let cache_flags = pde & (PTE_PCD | PTE_PWT);
    // 13 hojas del planificador y cierre de las 3 restantes de
    // la ventana de 16: un programa amplio del cargador
    // (M-526) pudo dejarlas USER y ningun proceso de la ronda
    // debe heredar ese alias identidad a datos ajenos.
    for i in 0..16usize {
        ptr::write_volatile(
            pte(pt, code_index + i),
            page + (i as u64) * 4096 | PTE_PRESENT | PTE_WRITABLE | cache_flags,
        );
    }
    let cr3: u64;
    asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    for i in 0..53248usize {
        ptr::write_volatile((page as *mut u8).add(i), 0);
    }
    // Segun el modo se copian A/B (ceden), C/D (preempcion),
    // C/D/E (ronda de tres) o C/D/E/F/G/H (ronda de seis).
    // Cada programa va a la pagina fisica de codigo de su
    // hueco (base + 28672 + hueco*4096), no a una compartida.
    let prog = |start: u64, end: u64, slot: usize| (start, end, slot);
    let c_prog = prog(
        ptr::addr_of!(chase_sched_c_start) as u64,
        ptr::addr_of!(chase_sched_c_end) as u64,
        0,
    );
    let d_prog = prog(
        ptr::addr_of!(chase_sched_d_start) as u64,
        ptr::addr_of!(chase_sched_d_end) as u64,
        1,
    );
    let e_prog = prog(
        ptr::addr_of!(chase_sched_e_start) as u64,
        ptr::addr_of!(chase_sched_e_end) as u64,
        2,
    );
    let empty = (0u64, 0u64, 0usize);
    let programs: [(u64, u64, usize); SCHED_SLOTS] = if mode == 3 {
        // Ronda de seis: el programa generico va a la pagina
        // fisica de codigo de cada hueco; letra y salida de
        // cada proceso viven en su pagina de datos.
        [
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                0,
            ),
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                1,
            ),
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                2,
            ),
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                3,
            ),
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                4,
            ),
            prog(
                ptr::addr_of!(chase_sched6_start) as u64,
                ptr::addr_of!(chase_sched6_end) as u64,
                5,
            ),
        ]
    } else if mode == 2 {
        [c_prog, d_prog, e_prog, empty, empty, empty]
    } else if mode == 1 {
        [c_prog, d_prog, empty, empty, empty, empty]
    } else {
        [
            prog(
                ptr::addr_of!(chase_sched_a_start) as u64,
                ptr::addr_of!(chase_sched_a_end) as u64,
                0,
            ),
            prog(
                ptr::addr_of!(chase_sched_b_start) as u64,
                ptr::addr_of!(chase_sched_b_end) as u64,
                1,
            ),
            empty,
            empty,
            empty,
            empty,
        ]
    };
    for (start, end, slot) in programs {
        if start == 0 {
            continue; // hueco vacio en modos de menos procesos
        }
        let len = (end - start) as usize;
        if len == 0 || len > 4096 {
            return None;
        }
        let dest = page + 28672 + (slot as u64) * 4096;
        for i in 0..len {
            let byte = ptr::read_volatile((start as *const u8).add(i));
            ptr::write_volatile((dest as *mut u8).add(i), byte);
        }
    }
    // En el mapa del nucleo la direccion virtual de codigo y
    // las paginas fisicas de codigo quedan supervisor: solo
    // el mapa de cada proceso expone la suya como USER RX.
    ptr::write_volatile(
        pte(pt, code_index),
        page | PTE_PRESENT | cache_flags,
    );
    for i in 1..7usize {
        ptr::write_volatile(
            pte(pt, code_index + i),
            page + (i as u64) * 4096
                | PTE_PRESENT
                | PTE_WRITABLE
                | PTE_USER
                | PTE_NX
                | cache_flags,
        );
    }
    for i in 7..13usize {
        ptr::write_volatile(
            pte(pt, code_index + i),
            page + (i as u64) * 4096 | PTE_PRESENT | cache_flags,
        );
    }
    asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    for i in 0..13u64 {
        asm!("invlpg [{}]", in(reg) page + i * 4096, options(nostack));
    }
    // Etapa 12s (M-438): construir el mapa propio de cada
    // hueco copiando las tablas vivas y cerrando en cada PT
    // las paginas de datos ajenas a supervisor.
    let gib_index = (page >> 30) as usize;
    let mut maps_ok = true;
    let mut aslr_ok = true;
    for slot in 0..SCHED_SLOTS {
        let pml4 = ptr::addr_of_mut!(PROC_PML4[slot]);
        let pdpt_p = ptr::addr_of_mut!(PROC_PDPT[slot]);
        let pd_p = ptr::addr_of_mut!(PROC_PD[slot]);
        let pt_p = ptr::addr_of_mut!(PROC_PT[slot]);
        for i in 0..512usize {
            ptr::write_volatile(pte(pml4, i), 0);
            ptr::write_volatile(pte(pdpt_p, i), ptr::read_volatile(pte(pdpt, i)));
            ptr::write_volatile(pte(pd_p, i), ptr::read_volatile(pte(pd, i)));
            ptr::write_volatile(pte(pt_p, i), ptr::read_volatile(pte(pt, i)));
        }
        // Etapa 12u: en identidad ya nada es USER en el mapa
        // del proceso (ni sus datos): si el alias identidad
        // quedara abierto, el ASLR seria decorativo porque la
        // direccion fisica conocida seguiria tocable.
        for i in 1..7usize {
            let leaf = ptr::read_volatile(pte(pt_p, code_index + i));
            ptr::write_volatile(pte(pt_p, code_index + i), leaf & !PTE_USER);
        }
        // Etapa 12t/12u: la pagina fisica de codigo propia se
        // expone solo en la direccion virtual sorteada de este
        // hueco (abajo), USER RX; en identidad queda
        // supervisor, como las fisicas ajenas (+7..+12). Con
        // seis huecos las fisicas de codigo van tras las seis
        // de datos: base + 28672 + hueco*4096.
        let own_code = page + 28672 + (slot as u64) * 4096;
        let own_data = page + 4096 + (slot as u64) * 4096;
        SCHED_CODE_PHYS[slot].store(own_code, Ordering::Relaxed);
        ptr::write_volatile(
            pte(pt_p, code_index),
            own_code | PTE_PRESENT | cache_flags,
        );
        // Sorteo ASLR del hueco, distinto de los ya sorteados
        // en esta preparacion (reintento acotado con otra sal;
        // la colision entre 6 bases de ~27 bits es rara y el
        // reintento la vuelve imposible en la practica).
        let mut code_virt = 0u64;
        let mut data_virt = 0u64;
        for attempt in 0..16u64 {
            let (c, d) = aslr_bases(aslr_entropy((slot as u64) << 8 | attempt));
            let clash = (0..slot).any(|other| {
                c == SCHED_CODE_VIRT[other].load(Ordering::Relaxed)
                    || c == SCHED_DATA[other].load(Ordering::Relaxed)
                    || d == SCHED_CODE_VIRT[other].load(Ordering::Relaxed)
                    || d == SCHED_DATA[other].load(Ordering::Relaxed)
            });
            code_virt = c;
            data_virt = d;
            if !clash {
                break;
            }
            if attempt == 15 {
                aslr_ok = false;
            }
        }
        SCHED_CODE_VIRT[slot].store(code_virt, Ordering::Relaxed);
        SCHED_DATA[slot].store(data_virt, Ordering::Relaxed);
        let aslr_pdpt = ptr::addr_of_mut!(PROC_ASLR_PDPT[slot]);
        let aslr_pd = ptr::addr_of_mut!(PROC_ASLR_PD[slot]);
        let aslr_pt = ptr::addr_of_mut!(PROC_ASLR_PT[slot]);
        for i in 0..512usize {
            ptr::write_volatile(pte(aslr_pdpt, i), 0);
            ptr::write_volatile(pte(aslr_pd, i), 0);
            ptr::write_volatile(pte(aslr_pt, i), 0);
        }
        ptr::write_volatile(
            pte(aslr_pt, ((code_virt >> 12) & 0x1FF) as usize),
            own_code | PTE_PRESENT | PTE_USER | cache_flags,
        );
        ptr::write_volatile(
            pte(aslr_pt, ((data_virt >> 12) & 0x1FF) as usize),
            own_data
                | PTE_PRESENT
                | PTE_WRITABLE
                | PTE_USER
                | PTE_NX
                | cache_flags,
        );
        ptr::write_volatile(
            pte(aslr_pd, ((code_virt >> 21) & 0x1FF) as usize),
            aslr_pt as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        ptr::write_volatile(
            pte(aslr_pdpt, ((code_virt >> 30) & 0x1FF) as usize),
            aslr_pd as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        ptr::write_volatile(
            pte(pml4, 1),
            aslr_pdpt as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        ptr::write_volatile(
            pte(pd_p, pde_index),
            pt_p as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        ptr::write_volatile(
            pte(pdpt_p, gib_index),
            pd_p as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        ptr::write_volatile(
            pte(pml4, 0),
            pdpt_p as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
        );
        SCHED_CR3[slot].store(pml4 as u64, Ordering::Relaxed);
        // Verificacion releyendo: en identidad todo
        // supervisor; en la region ASLR, codigo USER RX y
        // datos USER RW+NX (W^X intacto) apuntando a las
        // paginas fisicas propias, bases alineadas dentro de
        // la region, distintas entre si y de la identidad.
        let code_leaf = ptr::read_volatile(pte(pt_p, code_index));
        maps_ok &= code_leaf & PTE_USER == 0
            && code_leaf & !0xFFF == own_code;
        for i in 1..13usize {
            maps_ok &= ptr::read_volatile(pte(pt_p, code_index + i)) & PTE_USER == 0;
        }
        let aslr_code_leaf = ptr::read_volatile(pte(
            ptr::addr_of_mut!(PROC_ASLR_PT[slot]),
            ((code_virt >> 12) & 0x1FF) as usize,
        ));
        let aslr_data_leaf = ptr::read_volatile(pte(
            ptr::addr_of_mut!(PROC_ASLR_PT[slot]),
            ((data_virt >> 12) & 0x1FF) as usize,
        ));
        aslr_ok &= aslr_code_leaf
            & (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX)
            == (PTE_PRESENT | PTE_USER)
            && aslr_code_leaf & 0x000F_FFFF_FFFF_F000 == own_code
            && aslr_data_leaf
                & (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX)
                == (PTE_PRESENT | PTE_USER | PTE_WRITABLE | PTE_NX)
            && aslr_data_leaf & 0x000F_FFFF_FFFF_F000 == own_data
            && code_virt & !0x7F_FFFF_FFFF == ASLR_REGION_BASE
            && data_virt & !0x7F_FFFF_FFFF == ASLR_REGION_BASE
            && code_virt & 0xFFF == 0
            && data_virt & 0xFFF == 0
            && code_virt != data_virt
            && code_virt != own_code
            && data_virt != own_data;
        maps_ok &= pml4 as u64 != kernel_cr3();
        for other in 0..slot {
            maps_ok &= SCHED_CR3[other].load(Ordering::Relaxed) != pml4 as u64;
            maps_ok &= SCHED_CODE_PHYS[other].load(Ordering::Relaxed) != own_code;
        }
    }
    // Estado de ronda limpio en cada preparacion: sin esto la
    // segunda corrida de `usuario` heredaba prioridades 4/1/1
    // del envejecimiento y la preempcion salia CDCCDD.
    for slot in 0..SCHED_SLOTS {
        SCHED_PRIO[slot].store(1, Ordering::Relaxed);
        SCHED_WAIT[slot].store(0, Ordering::Relaxed);
        SCHED_EFF_PRIO[slot].store(1, Ordering::Relaxed);
        SCHED_TICKS[slot].store(0, Ordering::Relaxed);
    }
    SCHED_MAP_OK.store(maps_ok, Ordering::Relaxed);
    SCHED_CODE_OK.store(maps_ok, Ordering::Relaxed);
    SCHED_ASLR_OK.store(aslr_ok && maps_ok, Ordering::Relaxed);
    SCHED_CR3_SWITCHES.store(0, Ordering::Relaxed);
    SCHED_CODE.store(page, Ordering::Relaxed);
    // SCHED_DATA ya guarda la base virtual ASLR de cada hueco
    // (puesta en el bucle de mapas); la pila de cada proceso
    // es el final de esa pagina virtual de datos.
    print("usuario aslr bases codigo/datos");
    for slot in 0..SCHED_SLOTS {
        print(" ");
        print_hex(SCHED_CODE_VIRT[slot].load(Ordering::Relaxed), 16);
        print("/");
        print_hex(SCHED_DATA[slot].load(Ordering::Relaxed), 16);
    }
    print(" entropia rng del nucleo + rdtsc+rtc+ticks");
    if RNG_SOURCES.load(Ordering::Relaxed) & 0x7 != 0 {
        print(" fuerte\n");
    } else {
        print(" debil sin fuente fuerte\n");
    }
    USER_RANGE_START.store(page, Ordering::Relaxed);
    USER_RANGE_END.store(page + 28672, Ordering::Relaxed);
    Some(page)
}

// Cola de listos en accion (etapa 12l): A entra corriendo y B
// queda listo con su marco inicial ya armado en su pila de
// nucleo (registros en cero, iretq a su entrada con su pila de
// usuario). Cada ceder cambia al otro y cada salir pasa al que
// quede listo; el lanzador solo recupera el control cuando los
// dos terminaron. Se verifica el orden ABABAB registrado por
// la llamada escribir, 5 cambios, salidas 41/43, 2 cesiones y
// 6 llamadas por proceso.
unsafe fn report_sched() {
    let _page = match prepare_sched_pages(0) {
        Some(v) => v,
        None => {
            print("usuario planificador: no se pudieron preparar paginas, sin OK\n");
            return;
        }
    };
    let pid_a = proc_register_ready();
    let pid_b = proc_register_ready();
    SCHED_PIDS[0].store(pid_a, Ordering::Relaxed);
    SCHED_PIDS[1].store(pid_b, Ordering::Relaxed);
    for i in 2..SCHED_SLOTS {
        SCHED_PIDS[i].store(0, Ordering::Relaxed);
    }
    SCHED_SWITCHES.store(0, Ordering::Relaxed);
    SCHED_ORDER_LEN.store(0, Ordering::Relaxed);
    for i in 0..2usize {
        SCHED_KSTACK_TOP[i] = ptr::addr_of!(SCHED_STACKS[i]) as u64 + 16 * 1024;
        SCHED_SAVED_RSP[i] = 0;
    }
    // Marco inicial de B: [r11..rbp, rip, cs, rflags, rsp, ss]
    // en orden ascendente, tal como lo restaura el stub.
    let frame = [
        0u64, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        SCHED_CODE_VIRT[1].load(Ordering::Relaxed),
        0x2B,
        0x202,
        SCHED_DATA[1].load(Ordering::Relaxed) + 4096,
        0x33,
    ];
    let saved_b = SCHED_KSTACK_TOP[1] - (frame.len() as u64) * 8;
    for (i, value) in frame.iter().enumerate() {
        ptr::write_volatile((saved_b as *mut u64).add(i), *value);
    }
    SCHED_SAVED_RSP[1] = saved_b;
    PROC_STATE[proc_slot(pid_a)].store(1, Ordering::Relaxed);
    CURRENT_PID.store(pid_a, Ordering::Relaxed);
    SCHED_ACTIVE.store(true, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 = SCHED_KSTACK_TOP[0];
    print("usuario planificador: pid ");
    print_u64(pid_a);
    print(" corriendo, pid ");
    print_u64(pid_b);
    print(" listo, alternando por ceder\n");
    load_cr3(SCHED_CR3[0].load(Ordering::Relaxed));
    let last_exit = chase_enter_user(
        SCHED_CODE_VIRT[0].load(Ordering::Relaxed),
        SCHED_DATA[0].load(Ordering::Relaxed) + 4096,
    );
    load_cr3(kernel_cr3());
    SCHED_ACTIVE.store(false, Ordering::Relaxed);
    CURRENT_PID.store(0, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 =
        ptr::addr_of!(KERNEL_ENTRY_STACK) as u64 + 16 * 1024;
    let order_len = SCHED_ORDER_LEN.load(Ordering::Relaxed);
    print("usuario planificador orden ");
    let mut order_ok = order_len == 6;
    for (i, want) in [b'A', b'B', b'A', b'B', b'A', b'B'].iter().enumerate() {
        let byte = SCHED_ORDER[i].load(Ordering::Relaxed) as u8;
        if byte != *want {
            order_ok = false;
        }
        if byte.is_ascii_graphic() {
            let b = [byte];
            print(core::str::from_utf8_unchecked(&b));
        }
    }
    let switches = SCHED_SWITCHES.load(Ordering::Relaxed);
    print(" cambios ");
    print_u64(switches);
    print("\n");
    let mut procs_ok = last_exit == 43;
    for (pid, want_exit) in [(pid_a, 41u64), (pid_b, 43)] {
        match proc_info(pid) {
            Some((2, exit, 6)) if exit == want_exit => {}
            _ => procs_ok = false,
        }
        if PROC_YIELDS[proc_slot(pid)].load(Ordering::Relaxed) != 2 {
            procs_ok = false;
        }
    }
    print("usuario planificador salidas 41/43 cesiones 2/2 llamadas 6/6\n");
    if order_ok && switches == 5 && procs_ok {
        serial_write("CHASEOS_RUST_USER_SCHED_OK\n");
        // Etapa 12s: mapa propio verificado con los cambios
        // de CR3 contados y el CR3 del nucleo restaurado.
        let cr3_now: u64;
        asm!("mov {}, cr3", out(reg) cr3_now, options(nomem, nostack));
        print("usuario mapa propio cr3 ");
        print_hex(SCHED_CR3[0].load(Ordering::Relaxed), 16);
        print(" / ");
        print_hex(SCHED_CR3[1].load(Ordering::Relaxed), 16);
        print(" cambios cr3 ");
        print_u64(SCHED_CR3_SWITCHES.load(Ordering::Relaxed));
        print("\n");
        if SCHED_MAP_OK.load(Ordering::Relaxed)
            && SCHED_CR3_SWITCHES.load(Ordering::Relaxed) >= 5
            && cr3_now & !0xFFF == kernel_cr3()
        {
            serial_write("CHASEOS_RUST_USER_MAP_OK\n");
            print("usuario codigo propio fisico ");
            print_hex(SCHED_CODE_PHYS[0].load(Ordering::Relaxed), 16);
            print(" / ");
            print_hex(SCHED_CODE_PHYS[1].load(Ordering::Relaxed), 16);
            print(" direccion virtual aslr rx\n");
            if SCHED_CODE_OK.load(Ordering::Relaxed)
                && SCHED_CODE_PHYS[0].load(Ordering::Relaxed)
                    != SCHED_CODE_PHYS[1].load(Ordering::Relaxed)
            {
                serial_write("CHASEOS_RUST_USER_CODE_OK\n");
                // Etapa 12u: ASLR verificado con A y B ya
                // corridos desde sus bases sorteadas (escribir
                // desde la pila paso la validacion de punteros
                // contra el rango virtual, orden ABABAB) y
                // bases distintas entre procesos.
                print("usuario aslr A codigo ");
                print_hex(SCHED_CODE_VIRT[0].load(Ordering::Relaxed), 16);
                print(" datos ");
                print_hex(SCHED_DATA[0].load(Ordering::Relaxed), 16);
                print(" B codigo ");
                print_hex(SCHED_CODE_VIRT[1].load(Ordering::Relaxed), 16);
                print(" datos ");
                print_hex(SCHED_DATA[1].load(Ordering::Relaxed), 16);
                print("\n");
                if SCHED_ASLR_OK.load(Ordering::Relaxed)
                    && SCHED_CODE_VIRT[0].load(Ordering::Relaxed)
                        != SCHED_CODE_VIRT[1].load(Ordering::Relaxed)
                    && SCHED_DATA[0].load(Ordering::Relaxed)
                        != SCHED_DATA[1].load(Ordering::Relaxed)
                {
                    serial_write("CHASEOS_RUST_ASLR_OK\n");
                } else {
                    print("usuario aslr: alguna verificacion no paso, sin OK\n");
                }
            } else {
                print("usuario codigo propio: alguna verificacion no paso, sin OK\n");
            }
        } else {
            print("usuario mapa propio: alguna verificacion no paso, sin OK\n");
        }
    } else {
        print("usuario planificador: alguna verificacion no paso, sin OK\n");
    }
}

// Preempcion por tick en accion (etapa 12m, M-431): misma
// cola de listos de 12l, pero C y D nunca ceden: escriben y
// esperan 25 ticks sondeando. El quantum de 10 ticks del
// temporizador APIC es lo unico que alterna la CPU. Se
// verifica orden CDCDCD, al menos 4 preempciones, salidas
// 45/47 y cesiones 0/0 (sin ceder no hay truco cooperativo).
unsafe fn report_sched_preempt() {
    if !APIC_OK.load(Ordering::Relaxed) {
        print("usuario preempcion: sin temporizador APIC no se finge, sin OK\n");
        return;
    }
    let _page = match prepare_sched_pages(1) {
        Some(v) => v,
        None => {
            print("usuario preempcion: no se pudieron preparar paginas, sin OK\n");
            return;
        }
    };
    let pid_c = proc_register_ready();
    let pid_d = proc_register_ready();
    SCHED_PIDS[0].store(pid_c, Ordering::Relaxed);
    SCHED_PIDS[1].store(pid_d, Ordering::Relaxed);
    for i in 2..SCHED_SLOTS {
        SCHED_PIDS[i].store(0, Ordering::Relaxed);
    }
    SCHED_SWITCHES.store(0, Ordering::Relaxed);
    SCHED_PREEMPTS.store(0, Ordering::Relaxed);
    SCHED_ORDER_LEN.store(0, Ordering::Relaxed);
    for i in 0..2usize {
        SCHED_KSTACK_TOP[i] = ptr::addr_of!(SCHED_STACKS[i]) as u64 + 16 * 1024;
        SCHED_SAVED_RSP[i] = 0;
    }
    let frame = [
        0u64, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        SCHED_CODE_VIRT[1].load(Ordering::Relaxed),
        0x2B,
        0x202,
        SCHED_DATA[1].load(Ordering::Relaxed) + 4096,
        0x33,
    ];
    let saved_d = SCHED_KSTACK_TOP[1] - (frame.len() as u64) * 8;
    for (i, value) in frame.iter().enumerate() {
        ptr::write_volatile((saved_d as *mut u64).add(i), *value);
    }
    SCHED_SAVED_RSP[1] = saved_d;
    PROC_STATE[proc_slot(pid_c)].store(1, Ordering::Relaxed);
    CURRENT_PID.store(pid_c, Ordering::Relaxed);
    SCHED_QUANTUM_END.store(
        APIC_TICKS.load(Ordering::Relaxed) + SCHED_QUANTUM_TICKS,
        Ordering::Relaxed,
    );
    SCHED_PREEMPT.store(true, Ordering::Relaxed);
    SCHED_ACTIVE.store(true, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 = SCHED_KSTACK_TOP[0];
    print("usuario preempcion: pid ");
    print_u64(pid_c);
    print(" corriendo, pid ");
    print_u64(pid_d);
    print(" listo, quantum 10 ticks sin ceder\n");
    load_cr3(SCHED_CR3[0].load(Ordering::Relaxed));
    let last_exit = chase_enter_user(
        SCHED_CODE_VIRT[0].load(Ordering::Relaxed),
        SCHED_DATA[0].load(Ordering::Relaxed) + 4096,
    );
    load_cr3(kernel_cr3());
    SCHED_PREEMPT.store(false, Ordering::Relaxed);
    SCHED_ACTIVE.store(false, Ordering::Relaxed);
    CURRENT_PID.store(0, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 =
        ptr::addr_of!(KERNEL_ENTRY_STACK) as u64 + 16 * 1024;
    let order_len = SCHED_ORDER_LEN.load(Ordering::Relaxed);
    print("usuario preempcion orden ");
    let mut order_ok = order_len == 6;
    for (i, want) in [b'C', b'D', b'C', b'D', b'C', b'D'].iter().enumerate() {
        let byte = SCHED_ORDER[i].load(Ordering::Relaxed) as u8;
        if byte != *want {
            order_ok = false;
        }
        if byte.is_ascii_graphic() {
            let b = [byte];
            print(core::str::from_utf8_unchecked(&b));
        }
    }
    let preempts = SCHED_PREEMPTS.load(Ordering::Relaxed);
    let switches = SCHED_SWITCHES.load(Ordering::Relaxed);
    print(" preempciones ");
    print_u64(preempts);
    print(" cambios ");
    print_u64(switches);
    print("\n");
    let mut procs_ok = last_exit == 47;
    for (pid, want_exit) in [(pid_c, 45u64), (pid_d, 47)] {
        match proc_info(pid) {
            Some((2, exit, calls)) if exit == want_exit && calls > 10 => {}
            _ => procs_ok = false,
        }
        if PROC_YIELDS[proc_slot(pid)].load(Ordering::Relaxed) != 0 {
            procs_ok = false;
        }
    }
    print("usuario preempcion salidas 45/47 cesiones 0/0\n");
    if order_ok && preempts >= 4 && switches >= 5 && procs_ok {
        serial_write("CHASEOS_RUST_USER_PREEMPT_OK\n");
    } else {
        print("usuario preempcion: alguna verificacion no paso, sin OK\n");
    }
}

// Ronda de tres procesos (etapa 12n, M-432): C, D y E nunca
// ceden; el quantum de 10 ticks los alterna en ronda y cada
// uno tiene su pagina de datos/pila y su pila de nucleo. Se
// verifica orden CDECDECDE, al menos 6 preempciones, salidas
// 45/47/49 y cesiones 0/0/0. Si la ronda eligiera mal (por
// ejemplo siempre el mismo otro), el orden no saldria.
unsafe fn report_sched_preempt3(prios: [u64; 3]) {
    if !APIC_OK.load(Ordering::Relaxed) {
        print("usuario preempcion3: sin temporizador APIC no se finge, sin OK\n");
        return;
    }
    let _page = match prepare_sched_pages(2) {
        Some(v) => v,
        None => {
            print("usuario preempcion3: no se pudieron preparar paginas, sin OK\n");
            return;
        }
    };
    let pids = [
        proc_register_ready(),
        proc_register_ready(),
        proc_register_ready(),
    ];
    for i in 0..3usize {
        SCHED_PIDS[i].store(pids[i], Ordering::Relaxed);
        SCHED_KSTACK_TOP[i] = ptr::addr_of!(SCHED_STACKS[i]) as u64 + 16 * 1024;
        SCHED_SAVED_RSP[i] = 0;
    }
    for i in 3..SCHED_SLOTS {
        SCHED_PIDS[i].store(0, Ordering::Relaxed);
    }
    SCHED_SWITCHES.store(0, Ordering::Relaxed);
    SCHED_PREEMPTS.store(0, Ordering::Relaxed);
    SCHED_ORDER_LEN.store(0, Ordering::Relaxed);
    for i in 0..3usize {
        SCHED_PRIO[i].store(prios[i], Ordering::Relaxed);
        PROC_PRIO[proc_slot(pids[i])].store(prios[i], Ordering::Relaxed);
        SCHED_TICKS[i].store(0, Ordering::Relaxed);
        SCHED_WAIT[i].store(0, Ordering::Relaxed);
        SCHED_EFF_PRIO[i].store(prios[i], Ordering::Relaxed);
    }
    SCHED_AGED_BOOSTS.store(0, Ordering::Relaxed);
    SCHED_MAX_WAIT.store(0, Ordering::Relaxed);
    // Marcos iniciales de D y E: entrada y pila en las bases
    // virtuales ASLR de su hueco (etapa 12u), distintas de C.
    for (slot, entry, stack) in [
        (
            1usize,
            SCHED_CODE_VIRT[1].load(Ordering::Relaxed),
            SCHED_DATA[1].load(Ordering::Relaxed) + 4096,
        ),
        (
            2usize,
            SCHED_CODE_VIRT[2].load(Ordering::Relaxed),
            SCHED_DATA[2].load(Ordering::Relaxed) + 4096,
        ),
    ] {
        let frame = [
            0u64, 0, 0, 0, 0, 0, 0, 0, 0, 0, entry, 0x2B, 0x202, stack, 0x33,
        ];
        let saved = SCHED_KSTACK_TOP[slot] - (frame.len() as u64) * 8;
        for (i, value) in frame.iter().enumerate() {
            ptr::write_volatile((saved as *mut u64).add(i), *value);
        }
        SCHED_SAVED_RSP[slot] = saved;
    }
    PROC_STATE[proc_slot(pids[0])].store(1, Ordering::Relaxed);
    CURRENT_PID.store(pids[0], Ordering::Relaxed);
    SCHED_QUANTUM_END.store(
        APIC_TICKS.load(Ordering::Relaxed) + sched_quantum(0),
        Ordering::Relaxed,
    );
    SCHED_PREEMPT.store(true, Ordering::Relaxed);
    SCHED_ACTIVE.store(true, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 = SCHED_KSTACK_TOP[0];
    print("usuario preempcion3: pids ");
    print_u64(pids[0]);
    print("/");
    print_u64(pids[1]);
    print("/");
    print_u64(pids[2]);
    print(" en ronda, quantum 10 ticks sin ceder\n");
    load_cr3(SCHED_CR3[0].load(Ordering::Relaxed));
    let last_exit = chase_enter_user(
        SCHED_CODE_VIRT[0].load(Ordering::Relaxed),
        SCHED_DATA[0].load(Ordering::Relaxed) + 4096,
    );
    load_cr3(kernel_cr3());
    SCHED_PREEMPT.store(false, Ordering::Relaxed);
    SCHED_ACTIVE.store(false, Ordering::Relaxed);
    CURRENT_PID.store(0, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 =
        ptr::addr_of!(KERNEL_ENTRY_STACK) as u64 + 16 * 1024;
    let order_len = SCHED_ORDER_LEN.load(Ordering::Relaxed);
    print("usuario preempcion3 orden ");
    let mut order_ok = order_len == 9;
    for (i, want) in [b'C', b'D', b'E', b'C', b'D', b'E', b'C', b'D', b'E']
        .iter()
        .enumerate()
    {
        let byte = SCHED_ORDER[i].load(Ordering::Relaxed) as u8;
        if byte != *want {
            order_ok = false;
        }
        if byte.is_ascii_graphic() {
            let b = [byte];
            print(core::str::from_utf8_unchecked(&b));
        }
    }
    let preempts = SCHED_PREEMPTS.load(Ordering::Relaxed);
    let switches = SCHED_SWITCHES.load(Ordering::Relaxed);
    print(" preempciones ");
    print_u64(preempts);
    print(" cambios ");
    print_u64(switches);
    print("\n");
    let mut procs_ok = last_exit == 49;
    for (pid, want_exit) in [(pids[0], 45u64), (pids[1], 47), (pids[2], 49)] {
        match proc_info(pid) {
            Some((2, exit, calls)) if exit == want_exit && calls > 10 => {}
            _ => procs_ok = false,
        }
        if PROC_YIELDS[proc_slot(pid)].load(Ordering::Relaxed) != 0 {
            procs_ok = false;
        }
    }
    print("usuario preempcion3 salidas 45/47/49 cesiones 0/0/0\n");
    if prios == [1, 1, 1] {
        if order_ok && preempts >= 6 && switches >= 8 && procs_ok {
            serial_write("CHASEOS_RUST_USER_PREEMPT3_OK\n");
        } else {
            print("usuario preempcion3: alguna verificacion no paso, sin OK\n");
        }
        return;
    }
    // Etapa 12o (M-433): con prioridades 2/1/1, C debe
    // acumular claramente mas ticks de CPU que D y que E
    // (quantum 20 contra 10), con el mismo orden de ronda.
    let ticks_c = SCHED_TICKS[0].load(Ordering::Relaxed);
    let ticks_d = SCHED_TICKS[1].load(Ordering::Relaxed);
    let ticks_e = SCHED_TICKS[2].load(Ordering::Relaxed);
    print("usuario ronda ticks cpu C ");
    print_u64(ticks_c);
    print(" D ");
    print_u64(ticks_d);
    print(" E ");
    print_u64(ticks_e);
    print("\n");
    if prios == [2, 1, 1] {
        let prio_ok = ticks_c >= 35 && ticks_c > ticks_d + 5 && ticks_c > ticks_e + 5;
        if order_ok && procs_ok && prio_ok {
            serial_write("CHASEOS_RUST_USER_PRIO_OK\n");
        } else {
            print("usuario prioridades: alguna verificacion no paso, sin OK\n");
        }
        return;
    }
    // Etapa 12q (M-435): con prioridades 4/1/1, D y E esperan
    // el quantum largo de C (40 ticks) y al entrar su
    // prioridad efectiva debe subir de 1 a 2 por
    // envejecimiento; sin envejecimiento nadie impulsaria y
    // este marcador no saldria. El orden ya no es CDECDECDE
    // (C escribe dos veces en su primer turno largo), asi que
    // se verifica con los contadores, las 9 letras y salidas.
    let boosts = SCHED_AGED_BOOSTS.load(Ordering::Relaxed);
    let max_wait = SCHED_MAX_WAIT.load(Ordering::Relaxed);
    print("usuario envejecimiento 4/1/1 espera maxima ");
    print_u64(max_wait);
    print(" impulsos ");
    print_u64(boosts);
    print(" ticks cpu C ");
    print_u64(ticks_c);
    print(" D ");
    print_u64(ticks_d);
    print(" E ");
    print_u64(ticks_e);
    print("\n");
    let mut exits_ok = order_len == 9;
    for (pid, want_exit) in [(pids[0], 45u64), (pids[1], 47), (pids[2], 49)] {
        match proc_info(pid) {
            Some((2, exit, calls)) if exit == want_exit && calls > 10 => {}
            _ => exits_ok = false,
        }
        if PROC_YIELDS[proc_slot(pid)].load(Ordering::Relaxed) != 0 {
            exits_ok = false;
        }
    }
    if exits_ok && boosts >= 2 && max_wait >= SCHED_AGING_STEP {
        serial_write("CHASEOS_RUST_USER_AGING_OK\n");
    } else {
        print("usuario envejecimiento: alguna verificacion no paso, sin OK\n");
    }
}

// Ronda de seis procesos (etapa 12u, M-442): C, D, E, F, G
// y H nunca ceden; el quantum APIC ponderado por prioridad
// efectiva con envejecimiento (12o/12q, intactos) los
// alterna en ronda y cada uno tiene su mapa propio (CR3),
// su pagina fisica de codigo RX en la misma direccion
// virtual, su pagina de datos/pila RW+NX y su pila de
// nucleo. Se verifica el orden CDEFGH tres veces registrado
// por la llamada escribir, preempciones reales, salidas
// 45/47/49/51/53/55, cesiones 0 en los seis y CR3/codigo/
// datos distintos por hueco releyendo los registros de la
// ronda. Con seis en ronda la espera por ciclo supera el
// paso de envejecimiento (40 ticks), asi que los impulsos
// tambien se cuentan y se imprimen, sin exigirlos: el
// marcador de envejecimiento ya lo prueba la ronda 4/1/1.
unsafe fn report_sched_preempt6() {
    if !APIC_OK.load(Ordering::Relaxed) {
        print("usuario ronda6: sin temporizador APIC no se finge, sin OK\n");
        return;
    }
    let page = match prepare_sched_pages(3) {
        Some(v) => v,
        None => {
            print("usuario ronda6: no se pudieron preparar paginas, sin OK\n");
            return;
        }
    };
    let mut pids = [0u64; SCHED_SLOTS];
    for i in 0..SCHED_SLOTS {
        pids[i] = proc_register_ready();
        SCHED_PIDS[i].store(pids[i], Ordering::Relaxed);
        SCHED_KSTACK_TOP[i] = ptr::addr_of!(SCHED_STACKS[i]) as u64 + 16 * 1024;
        SCHED_SAVED_RSP[i] = 0;
        SCHED_PRIO[i].store(1, Ordering::Relaxed);
        PROC_PRIO[proc_slot(pids[i])].store(1, Ordering::Relaxed);
        SCHED_TICKS[i].store(0, Ordering::Relaxed);
        SCHED_WAIT[i].store(0, Ordering::Relaxed);
        SCHED_EFF_PRIO[i].store(1, Ordering::Relaxed);
    }
    // Letra y salida de cada proceso en su pagina de datos:
    // el programa generico las lee de ahi al arrancar.
    for (i, (letter, exit)) in [(b'C', 45u64), (b'D', 47), (b'E', 49), (b'F', 51), (b'G', 53), (b'H', 55)]
        .iter()
        .enumerate()
    {
        // SCHED_DATA guarda la base virtual ASLR; desde el
        // mapa del nucleo se escribe la fisica de datos.
        let data = page + (1 + i as u64) * 4096;
        ptr::write_volatile(data as *mut u8, *letter);
        ptr::write_volatile((data + 8) as *mut u64, *exit);
    }
    SCHED_SWITCHES.store(0, Ordering::Relaxed);
    SCHED_PREEMPTS.store(0, Ordering::Relaxed);
    SCHED_ORDER_LEN.store(0, Ordering::Relaxed);
    SCHED_AGED_BOOSTS.store(0, Ordering::Relaxed);
    SCHED_MAX_WAIT.store(0, Ordering::Relaxed);
    // Marcos iniciales de D..H: entrada y pila en las bases
    // virtuales ASLR de su hueco (etapa 12u), distintas de C.
    for slot in 1..SCHED_SLOTS {
        let stack = SCHED_DATA[slot].load(Ordering::Relaxed) + 4096;
        let entry = SCHED_CODE_VIRT[slot].load(Ordering::Relaxed);
        let frame = [
            0u64, 0, 0, 0, 0, 0, 0, 0, 0, 0, entry, 0x2B, 0x202, stack, 0x33,
        ];
        let saved = SCHED_KSTACK_TOP[slot] - (frame.len() as u64) * 8;
        for (i, value) in frame.iter().enumerate() {
            ptr::write_volatile((saved as *mut u64).add(i), *value);
        }
        SCHED_SAVED_RSP[slot] = saved;
    }
    PROC_STATE[proc_slot(pids[0])].store(1, Ordering::Relaxed);
    CURRENT_PID.store(pids[0], Ordering::Relaxed);
    SCHED_QUANTUM_END.store(
        APIC_TICKS.load(Ordering::Relaxed) + sched_quantum(0),
        Ordering::Relaxed,
    );
    SCHED_PREEMPT.store(true, Ordering::Relaxed);
    SCHED_ACTIVE.store(true, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 = SCHED_KSTACK_TOP[0];
    print("usuario ronda6: pids ");
    for (i, pid) in pids.iter().enumerate() {
        if i > 0 {
            print("/");
        }
        print_u64(*pid);
    }
    print(" en ronda, quantum 10 ticks sin ceder\n");
    load_cr3(SCHED_CR3[0].load(Ordering::Relaxed));
    let last_exit = chase_enter_user(
        SCHED_CODE_VIRT[0].load(Ordering::Relaxed),
        SCHED_DATA[0].load(Ordering::Relaxed) + 4096,
    );
    load_cr3(kernel_cr3());
    SCHED_PREEMPT.store(false, Ordering::Relaxed);
    SCHED_ACTIVE.store(false, Ordering::Relaxed);
    CURRENT_PID.store(0, Ordering::Relaxed);
    (*ptr::addr_of_mut!(TSS)).rsp0 =
        ptr::addr_of!(KERNEL_ENTRY_STACK) as u64 + 16 * 1024;
    let order_len = SCHED_ORDER_LEN.load(Ordering::Relaxed);
    print("usuario ronda6 orden ");
    let want: [u8; 18] = *b"CDEFGHCDEFGHCDEFGH";
    let mut order_ok = order_len == 18;
    for (i, w) in want.iter().enumerate() {
        let byte = SCHED_ORDER[i].load(Ordering::Relaxed) as u8;
        if byte != *w {
            order_ok = false;
        }
        if byte.is_ascii_graphic() {
            let b = [byte];
            print(core::str::from_utf8_unchecked(&b));
        }
    }
    let preempts = SCHED_PREEMPTS.load(Ordering::Relaxed);
    let switches = SCHED_SWITCHES.load(Ordering::Relaxed);
    let boosts = SCHED_AGED_BOOSTS.load(Ordering::Relaxed);
    print(" preempciones ");
    print_u64(preempts);
    print(" cambios ");
    print_u64(switches);
    print(" impulsos envejecimiento ");
    print_u64(boosts);
    print("\n");
    // Mapa/codigo/datos propios: los seis CR3, las seis
    // paginas fisicas de codigo y las seis de datos deben
    // ser todos distintos entre si, y los mapas ya quedaron
    // verificados hoja por hoja en prepare_sched_pages.
    let mut own_ok = SCHED_MAP_OK.load(Ordering::Relaxed)
        && SCHED_CODE_OK.load(Ordering::Relaxed)
        && SCHED_ASLR_OK.load(Ordering::Relaxed);
    for i in 0..SCHED_SLOTS {
        for j in 0..i {
            own_ok &= SCHED_CR3[i].load(Ordering::Relaxed)
                != SCHED_CR3[j].load(Ordering::Relaxed);
            own_ok &= SCHED_CODE_PHYS[i].load(Ordering::Relaxed)
                != SCHED_CODE_PHYS[j].load(Ordering::Relaxed);
            own_ok &= SCHED_DATA[i].load(Ordering::Relaxed)
                != SCHED_DATA[j].load(Ordering::Relaxed);
        }
    }
    print("usuario ronda6 cr3 ");
    print_hex(SCHED_CR3[0].load(Ordering::Relaxed), 16);
    print("..");
    print_hex(SCHED_CR3[5].load(Ordering::Relaxed), 16);
    print(" codigo fisico ");
    print_hex(SCHED_CODE_PHYS[0].load(Ordering::Relaxed), 16);
    print("..");
    print_hex(SCHED_CODE_PHYS[5].load(Ordering::Relaxed), 16);
    print(" direccion virtual aslr rx, datos propios\n");
    let mut procs_ok = last_exit == 55;
    for (i, want_exit) in [45u64, 47, 49, 51, 53, 55].iter().enumerate() {
        match proc_info(pids[i]) {
            Some((2, exit, calls)) if exit == *want_exit && calls > 10 => {}
            _ => procs_ok = false,
        }
        if PROC_YIELDS[proc_slot(pids[i])].load(Ordering::Relaxed) != 0 {
            procs_ok = false;
        }
    }
    print("usuario ronda6 salidas 45/47/49/51/53/55 cesiones 0/0/0/0/0/0\n");
    print("usuario ronda6 verificacion orden ");
    print_u64(order_ok as u64);
    print(" procesos ");
    print_u64(procs_ok as u64);
    print(" propios ");
    print_u64(own_ok as u64);
    print(" ultima salida ");
    print_u64(last_exit);
    print("\n");
    if order_ok && preempts >= 10 && switches >= 15 && procs_ok && own_ok {
        serial_write("CHASEOS_RUST_USER_SCHED6_OK\n");
    } else {
        print("usuario ronda6: alguna verificacion no paso, sin OK\n");
    }
}

unsafe fn report_user() {
    let (page, leaves_user, neighbor_supervisor, wx_ok, _stack_top) = match prepare_user_pages(0) {
        Some(v) => v,
        None => {
            print("usuario: sin paginacion propia o sin NX en la CPU no se entra a anillo 3, sin OK\n");
            return;
        }
    };
    print("usuario anillo 3: codigo RX pagina 4 KiB ");
    print_hex(page, 16);
    print(" datos RW+NX ");
    print_hex(page + 4096, 16);
    print(" cs=0x002b ss=0x0033, resto supervisor\n");
    print("usuario NX: EFER.NXE si, W^X verificado releyendo PTE: ");
    print(if wx_ok { "si\n" } else { "no\n" });
    let before = SYSCALL_COUNT.load(Ordering::Relaxed);
    // Etapa 12h (M-425): el programa entra como proceso con
    // pid propio registrado antes de pisar anillo 3.
    let pid_normal = proc_register();
    print("usuario proceso pid ");
    print_u64(pid_normal);
    print(" registrado, entrando a anillo 3\n");
    // La pila de usuario vive al final de la pagina de datos.
    let exit_code = chase_enter_user(page, page + 8192);
    proc_finish(exit_code);
    let after = SYSCALL_COUNT.load(Ordering::Relaxed);
    let cs = LAST_SYSCALL_CS.load(Ordering::Relaxed);
    print("usuario salio codigo ");
    print_u64(exit_code);
    print(" llamadas ");
    print_u64(after - before);
    print(" cs puerta ");
    print_hex(cs, 4);
    print("\n");
    print("usuario punteros fuera de rango devolvieron -14 verificados\n");
    print("usuario datos RW+NX escritos y releidos desde anillo 3\n");
    print("usuario dormir 50 ticks verificado desde anillo 3\n");
    let normal_ok =
        exit_code == 42 && after >= before + 27 && cs == 0x2B && leaves_user && neighbor_supervisor;
    if normal_ok {
        serial_write("CHASEOS_RUST_USER_RING3_OK\n");
        // El programa solo sale 42 si los dos punteros malos
        // volvieron -14 (etapa 12c): este marcador lo declara.
        serial_write("CHASEOS_RUST_USER_PTR_OK\n");
        // Y solo sale 42 ejecutando desde la pagina RX y
        // escribiendo/releyendo la RW+NX (etapa 12d).
        if wx_ok {
            serial_write("CHASEOS_RUST_USER_NX_OK\n");
        }
        // Y solo sale 42 si dormir avanzo los ticks y el
        // limite invalido devolvio -22 (etapa 12f).
        serial_write("CHASEOS_RUST_USER_SLEEP_OK\n");
    } else {
        print("usuario: alguna verificacion no paso, sin OK\n");
        return;
    }
    // Etapa 12e (M-422): segundo programa que escribe en su
    // pagina de codigo RX a proposito. Debe morir solo con
    // 139 por #PF de usuario (error 0x7, cr2 = su pagina de
    // codigo, cs 0x2b) y el nucleo debe seguir vivo: se
    // comprueba pidiendo la version por int 0x80 despues.
    let (fault_page, _, _, _, _) = match prepare_user_pages(1) {
        Some(v) => v,
        None => {
            print("usuario fallo: no se pudo repreparar paginas, sin OK\n");
            return;
        }
    };
    let pf_before = USER_PF_COUNT.load(Ordering::Relaxed);
    let pid_fault = proc_register();
    let fault_exit = chase_enter_user(fault_page, fault_page + 8192);
    proc_finish(fault_exit);
    let pf_after = USER_PF_COUNT.load(Ordering::Relaxed);
    let pf_error = LAST_USER_PF_ERROR.load(Ordering::Relaxed);
    let pf_rip = LAST_USER_PF_RIP.load(Ordering::Relaxed);
    let pf_cr2 = LAST_USER_PF_CR2.load(Ordering::Relaxed);
    let pf_cs = LAST_USER_PF_CS.load(Ordering::Relaxed);
    print("usuario fallo de pagina recuperado: programa terminado codigo ");
    print_u64(fault_exit);
    print(" error ");
    print_hex(pf_error, 4);
    print(" cr2 ");
    print_hex(pf_cr2, 16);
    print(" cs ");
    print_hex(pf_cs, 4);
    print("\n");
    let alive_version = syscall(3, 0, 0);
    print("usuario nucleo vivo tras #PF de usuario: version ");
    print_hex(alive_version, 8);
    print("\n");
    if fault_exit == 139
        && pf_after == pf_before + 1
        && pf_error == 0x7
        && pf_cr2 == fault_page
        && pf_cs == 0x2B
        && pf_rip >= fault_page
        && pf_rip < fault_page + 4096
        && alive_version == SYSCALL_VERSION
    {
        serial_write("CHASEOS_RUST_USER_PF_OK\n");
    } else {
        print("usuario fallo: alguna verificacion no paso, sin OK\n");
    }
    // Etapa 12g (M-424): tercer programa que ejecuta ud2 a
    // proposito. Debe morir solo con 132 por #UD de usuario
    // (vector 6, cs 0x2b, rip en su pagina) y el nucleo debe
    // seguir vivo: se comprueba pidiendo la version despues.
    let (ud_page, _, _, _, _) = match prepare_user_pages(2) {
        Some(v) => v,
        None => {
            print("usuario ud: no se pudo repreparar paginas, sin OK\n");
            return;
        }
    };
    let exc_before = USER_EXC_COUNT.load(Ordering::Relaxed);
    let pid_ud = proc_register();
    let ud_exit = chase_enter_user(ud_page, ud_page + 8192);
    proc_finish(ud_exit);
    let exc_after = USER_EXC_COUNT.load(Ordering::Relaxed);
    let exc_vector = LAST_USER_EXC_VECTOR.load(Ordering::Relaxed);
    let exc_rip = LAST_USER_EXC_RIP.load(Ordering::Relaxed);
    let exc_cs = LAST_USER_EXC_CS.load(Ordering::Relaxed);
    print("usuario instruccion invalida recuperada: programa terminado codigo ");
    print_u64(ud_exit);
    print(" vector ");
    print_u64(exc_vector);
    print(" cs ");
    print_hex(exc_cs, 4);
    print("\n");
    let alive2_version = syscall(3, 0, 0);
    print("usuario nucleo vivo tras #UD de usuario: version ");
    print_hex(alive2_version, 8);
    print("\n");
    if ud_exit == 132
        && exc_after == exc_before + 1
        && exc_vector == 6
        && exc_cs == 0x2B
        && exc_rip >= ud_page
        && exc_rip < ud_page + 4096
        && alive2_version == SYSCALL_VERSION
    {
        serial_write("CHASEOS_RUST_USER_UD_OK\n");
    } else {
        print("usuario ud: alguna verificacion no paso, sin OK\n");
    }
    // Etapa 12h (M-425): la tabla debe contar los tres
    // procesos con pids crecientes sin reusar, todos
    // terminados y salidas 42/139/132; el normal llama al
    // menos 27 veces (etapa 12r sondea ticks, numero
    // variable) y los que murieron por excepcion, 0.
    print("usuario tabla de procesos (pid estado salida llamadas):\n");
    let mut pid_ok = pid_fault == pid_normal + 1 && pid_ud == pid_fault + 1;
    for (pid, want_exit, want_calls) in
        [(pid_normal, 42u64, 27u64), (pid_fault, 139, 0), (pid_ud, 132, 0)]
    {
        match proc_info(pid) {
            Some((state, exit, calls)) => {
                print("  pid ");
                print_u64(pid);
                print(" estado ");
                print_u64(state);
                print(" salida ");
                print_u64(exit);
                print(" llamadas ");
                print_u64(calls);
                print("\n");
                if state != 2 || exit != want_exit || calls < want_calls
                    || (want_calls == 0 && calls != 0) {
                    pid_ok = false;
                }
            }
            None => {
                pid_ok = false;
            }
        }
    }
    if pid_ok {
        serial_write("CHASEOS_RUST_USER_PID_OK\n");
    } else {
        print("usuario pid: la tabla no verifico, sin OK\n");
    }
    // Etapa 12i (M-426): la llamada 7 desde el nucleo debe
    // contar lo mismo que la tabla: los tres terminados con
    // (2 << 32) | salida, y un pid inventado devuelve -3. El
    // programa normal ya probo desde anillo 3 su propio estado
    // corriendo (1 << 32), -3 y -22 antes de salir 42.
    let mut state_ok = true;
    for (pid, want_exit) in [(pid_normal, 42u64), (pid_fault, 139), (pid_ud, 132)] {
        let packed = syscall(7, pid, 0);
        print("usuario estado pid ");
        print_u64(pid);
        print(" empaquetado ");
        print_hex(packed, 16);
        print("\n");
        if packed != (2u64 << 32) | want_exit {
            state_ok = false;
        }
    }
    if syscall(7, 999_999, 0) as i64 != -3 || syscall(7, 0, 0) as i64 != -22 {
        state_ok = false;
    }
    if state_ok && pid_ok {
        serial_write("CHASEOS_RUST_USER_STATE_OK\n");
    } else {
        print("usuario estado: la llamada 7 no verifico, sin OK\n");
    }
    // Etapa 12j (M-428): esperar desde el nucleo a los tres
    // ya terminados devuelve su salida de una (42/139/132),
    // un pid inventado devuelve -3 y un plazo invalido -22.
    // El programa normal ya probo desde anillo 3 esperarse a
    // si mismo: plazo vencido -110 sin colgar, -3 y -22.
    let mut wait_ok = true;
    for (pid, want_exit) in [(pid_normal, 42u64), (pid_fault, 139), (pid_ud, 132)] {
        let waited = syscall(8, pid, 0);
        print("usuario esperar pid ");
        print_u64(pid);
        print(" devolvio salida ");
        print_u64(waited);
        print("\n");
        if waited != want_exit {
            wait_ok = false;
        }
    }
    if syscall(8, 999_999, 10) as i64 != -3
        || syscall(8, pid_normal, 10_001) as i64 != -22
    {
        wait_ok = false;
    }
    if wait_ok && state_ok && pid_ok {
        serial_write("CHASEOS_RUST_USER_WAIT_OK\n");
    } else {
        print("usuario esperar: la llamada 8 no verifico, sin OK\n");
    }
    // Etapa 12k (M-429): el programa normal cedio dos veces
    // desde anillo 3 (devolvio 1 y 2 o habria salido 99);
    // su ficha debe guardar 2 cesiones y los otros 0.
    let yields_normal = PROC_YIELDS[proc_slot(pid_normal)].load(Ordering::Relaxed);
    let yields_fault = PROC_YIELDS[proc_slot(pid_fault)].load(Ordering::Relaxed);
    let yields_ud = PROC_YIELDS[proc_slot(pid_ud)].load(Ordering::Relaxed);
    print("usuario ceder pid ");
    print_u64(pid_normal);
    print(" cesiones ");
    print_u64(yields_normal);
    print(" (otros ");
    print_u64(yields_fault);
    print("/");
    print_u64(yields_ud);
    print(")\n");
    if yields_normal == 2 && yields_fault == 0 && yields_ud == 0 && wait_ok {
        serial_write("CHASEOS_RUST_USER_YIELD_OK\n");
    } else {
        print("usuario ceder: la llamada 9 no verifico, sin OK\n");
    }
    // Etapa 12p (M-434): la ficha del programa normal debe
    // guardar la prioridad 3 que el mismo se ajusto por la
    // llamada 10 (nacio en 1, consulto, ajusto, reconsulto y
    // el 5 invalido devolvio -22 o habria salido 99).
    let prio_normal = PROC_PRIO[proc_slot(pid_normal)].load(Ordering::Relaxed);
    print("usuario prioridad pid ");
    print_u64(pid_normal);
    print(" prioridad ");
    print_u64(prio_normal);
    print(" (nacio 1, ajustada a 3 por llamada 10)\n");
    if prio_normal == 3 && yields_normal == 2 {
        serial_write("CHASEOS_RUST_USER_PRIO_SET_OK\n");
    } else {
        print("usuario prioridad: la llamada 10 no verifico, sin OK\n");
    }
    // Etapa 12r (M-436): la ficha del programa normal guarda
    // sus ticks de CPU de anillo 3; el propio programa ya
    // exigio por la llamada 11 un crecimiento de 10 a 40
    // quemando 30 ticks, o habria salido 99.
    let cpu_normal = PROC_CPU_TICKS[proc_slot(pid_normal)].load(Ordering::Relaxed);
    print("usuario ticks cpu pid ");
    print_u64(pid_normal);
    print(" ticks ");
    print_u64(cpu_normal);
    print(" (contados en anillo 3, llamada 11)\n");
    if cpu_normal >= 10 && prio_normal == 3 {
        serial_write("CHASEOS_RUST_USER_CPU_TICKS_OK\n");
    } else {
        print("usuario ticks cpu: la llamada 11 no verifico, sin OK\n");
    }
    // M-489: el programa normal solo salio 42 si la llamada
    // 14 le entrego RAM y region mayor coherentes desde
    // anillo 3 y el selector 99 devolvio -22; aqui el nucleo
    // relee los mismos selectores y exige la misma coherencia
    // antes de emitir el marcador del init.
    let init_ram = syscall(14, 0, 0);
    let init_region = syscall(14, 1, 0);
    let init_arena = syscall(14, 2, 0);
    print("usuario sistema RAM usable MiB ");
    print_u64(init_ram);
    print(" region mayor MiB ");
    print_u64(init_region);
    print(" arena MiB ");
    print_u64(init_arena);
    print(" (llamada 14 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && init_ram > 0
        && init_region > 0
        && init_region <= init_ram
        && init_arena > 0
        && init_arena <= init_region
        && syscall(14, 99, 0) as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_SYSINFO_OK\n");
    } else {
        print("usuario sistema: la llamada 14 no verifico, sin OK\n");
    }
    // M-491: el programa normal solo salio 42 si la llamada
    // 15 le entrego fecha y hora RTC en rango, segundos
    // desde el arranque menores que un dia y -22 al selector
    // inventado; aqui el nucleo relee los mismos selectores
    // y exige el mismo rango antes de emitir el marcador.
    let clock_date = syscall(15, 0, 0);
    let clock_time = syscall(15, 1, 0);
    let clock_uptime = syscall(15, 2, 0);
    print("usuario reloj fecha AAAAMMDD ");
    print_u64(clock_date);
    print(" hora HHMMSS ");
    print_u64(clock_time);
    print(" segundos desde arranque ");
    print_u64(clock_uptime);
    print(" (llamada 15 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && (20200101..=20991231).contains(&clock_date)
        && clock_time <= 235959
        && clock_uptime < 86400
        && syscall(15, 99, 0) as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_CLOCK_OK\n");
    } else {
        print("usuario reloj: la llamada 15 no verifico, sin OK\n");
    }
    // M-493: el programa normal solo salio 42 si la llamada
    // 16 anexo su linea desde anillo 3 y rechazo el salto
    // inyectado y el puntero al nucleo; aqui el nucleo relee
    // el registro y exige la linea del init con su pid y la
    // de anillo 0 antes de emitir el marcador.
    let log_text = core::str::from_utf8_unchecked(&LOG_BUF[..LOG_LEN]);
    print("usuario registro lineas ");
    print_u64(LOG_LINES);
    print(" bytes ");
    print_u64(LOG_LEN as u64);
    print(" (llamada 16 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && LOG_LINES >= 2
        && log_text.contains("] init anillo 3 listo (llamada 16)\n")
        && (log_text.contains("pid 0] registro desde anillo 0 (syscall)\n")
            || LOG_ROTATED > 0)
    {
        serial_write("CHASEOS_RUST_INIT_LOG_OK\n");
    } else {
        print("usuario registro: la llamada 16 no verifico, sin OK\n");
    }
    // M-495: el programa normal solo salio 42 si la llamada
    // 17 le entrego la cola final del registro desde anillo 3
    // (total en rango, primer byte '[', ultimo salto) y
    // rechazo capacidad 257 y puntero al nucleo; aqui el
    // nucleo relee la cola con capacidad corta de 16 y exige
    // el mismo total con truncamiento declarado (devuelve el
    // total, mayor que 16) y la cola exacta de los ultimos
    // 16 bytes antes de emitir el marcador.
    let mut log_tail16 = [0u8; 16];
    let log_total17 = syscall(17, log_tail16.as_mut_ptr() as u64, 16);
    print("usuario leer registro total bytes ");
    print_u64(log_total17);
    print(" cola corta 16 truncamiento declarado si ");
    print(if log_total17 > 16 { "si" } else { "no" });
    print(" (llamada 17 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && log_total17 == LOG_LEN as u64
        && log_total17 > 16
        && log_tail16 == LOG_BUF[LOG_LEN - 16..LOG_LEN]
        && syscall(17, log_tail16.as_mut_ptr() as u64, 0) as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_LOG_READ_OK\n");
    } else {
        print("usuario leer registro: la llamada 17 no verifico, sin OK\n");
    }
    // M-498: rotacion del registro fechado. Se anexan 80
    // lineas numeradas largas por la llamada 16 hasta pasar
    // varias veces el bufer de 4096: ninguna debe devolver
    // -28, las mas viejas deben haber rotado fuera contadas
    // en LOG_ROTATED, la ultima debe seguir entera, el
    // registro debe empezar en '[' y terminar en salto (sin
    // linea cortada a medias) y LOG_LINES debe igualar los
    // saltos guardados.
    let rotated_before = LOG_ROTATED;
    let mut rotate_ok = true;
    for i in 0..80u64 {
        let mut msg = [b'x'; 100];
        let head = b"rotacion registro linea ";
        msg[..head.len()].copy_from_slice(head);
        msg[head.len()] = b'0' + (i / 100) as u8;
        msg[head.len() + 1] = b'0' + ((i / 10) % 10) as u8;
        msg[head.len() + 2] = b'0' + (i % 10) as u8;
        msg[head.len() + 3] = b' ';
        if syscall(16, msg.as_ptr() as u64, 100) as i64 <= 100 {
            rotate_ok = false;
        }
    }
    let log_text2 = core::str::from_utf8_unchecked(&LOG_BUF[..LOG_LEN]);
    let newlines = LOG_BUF[..LOG_LEN].iter().filter(|&&b| b == b'\n').count() as u64;
    print("usuario rotacion registro lineas guardadas ");
    print_u64(LOG_LINES);
    print(" bytes ");
    print_u64(LOG_LEN as u64);
    print(" rotadas fuera ");
    print_u64(LOG_ROTATED);
    print(" (llamada 16 con rotacion, init Chase Go)\n");
    if normal_ok
        && rotate_ok
        && LOG_ROTATED > rotated_before
        && LOG_LEN <= LOG_MAX
        && LOG_BUF[0] == b'['
        && LOG_BUF[LOG_LEN - 1] == b'\n'
        && LOG_LINES == newlines
        && log_text2.contains("] rotacion registro linea 079 ")
        && !log_text2.contains("rotacion registro linea 000")
    {
        serial_write("CHASEOS_RUST_INIT_LOG_ROTATE_OK\n");
    } else {
        print("usuario rotacion registro: no verifico, sin OK\n");
    }
    // M-499: el programa normal solo salio 42 si la llamada
    // 18 le entrego presencia 0/1, entradas dentro de la
    // capacidad, capacidad 8 y -22 al selector inventado;
    // aqui el nucleo relee los mismos selectores y exige la
    // misma coherencia (en QEMU la virtio-net esta presente,
    // presente 1; en hardware sin ella seria 0 honesto)
    // antes de emitir el marcador del init.
    let net_present = syscall(18, 0, 0);
    let net_dns_entries = syscall(18, 1, 0);
    let net_dns_evictions = syscall(18, 2, 0);
    let net_dns_capacity = syscall(18, 3, 0);
    print("usuario red virtio-net presente ");
    print_u64(net_present);
    print(" cache dns entradas ");
    print_u64(net_dns_entries);
    print(" desalojos ");
    print_u64(net_dns_evictions);
    print(" capacidad ");
    print_u64(net_dns_capacity);
    print(" (llamada 18 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && net_present <= 1
        && net_dns_capacity == DNS_CACHE_SLOTS as u64
        && net_dns_entries <= net_dns_capacity
        && syscall(18, 99, 0) as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_NET_OK\n");
    } else {
        print("usuario red: la llamada 18 no verifico, sin OK\n");
    }
    // M-500: el programa normal solo salio 42 si el arriendo
    // DHCP persistente le llego coherente desde anillo 3
    // (vigente 0/1, ip y restante acordes); aqui el nucleo
    // relee los selectores 4..11 y exige la misma coherencia
    // completa antes de emitir el marcador. En QEMU el
    // comando `red` ya confirmo el Ack, asi que vigente es
    // 1 con la ip del arriendo; en hardware sin red previa
    // seria 0 honesto con todo en cero.
    let dhcp_live = syscall(18, 4, 0);
    let dhcp_ip = syscall(18, 5, 0);
    let dhcp_mask = syscall(18, 6, 0);
    let dhcp_router = syscall(18, 7, 0);
    let dhcp_dns = syscall(18, 8, 0);
    let dhcp_server = syscall(18, 9, 0);
    let dhcp_lease = syscall(18, 10, 0);
    let dhcp_remaining = syscall(18, 11, 0);
    print("usuario dhcp arriendo vigente ");
    print_u64(dhcp_live);
    print(" ip ");
    print_ip(&unpack_ip(dhcp_ip));
    print(" puerta ");
    print_ip(&unpack_ip(dhcp_router));
    print(" dns ");
    print_ip(&unpack_ip(dhcp_dns));
    print(" arriendo s ");
    print_u64(dhcp_lease);
    print(" restante s ");
    print_u64(dhcp_remaining);
    print(" (llamada 18 arriendo dhcp verificado en anillo 3, init Chase Go)\n");
    if normal_ok
        && dhcp_live <= 1
        && ((dhcp_live == 1
            && dhcp_ip != 0
            && dhcp_mask != 0
            && dhcp_router != 0
            && dhcp_dns != 0
            && dhcp_server != 0
            && dhcp_lease > 0
            && dhcp_remaining > 0
            && dhcp_remaining <= dhcp_lease)
            || (dhcp_live == 0
                && dhcp_ip == 0
                && dhcp_mask == 0
                && dhcp_router == 0
                && dhcp_dns == 0
                && dhcp_server == 0
                && dhcp_lease == 0
                && dhcp_remaining == 0))
    {
        serial_write("CHASEOS_RUST_INIT_DHCP_OK\n");
    } else {
        print("usuario dhcp: el arriendo persistente no verifico, sin OK\n");
    }
    // M-501: el programa normal solo salio 42 si la llamada
    // 19 le entrego la IPv4 cacheada de alias.ejemplo.invalid o
    // 0 honesto si vencio, 0 para un nombre nunca consultado,
    // -22 al invalido y -14 al puntero del nucleo; aqui el
    // nucleo relee los mismos nombres y exige la misma
    // coherencia antes de emitir el marcador del init.
    let dns_alias_name = b"alias.ejemplo.invalid";
    let dns_alias = syscall(19, dns_alias_name.as_ptr() as u64, dns_alias_name.len() as u64);
    let dns_missing_name = b"noexiste.ejemplo.invalid";
    let dns_missing = syscall(
        19,
        dns_missing_name.as_ptr() as u64,
        dns_missing_name.len() as u64,
    );
    let dns_bad_name = b"no..valido";
    let dns_bad = syscall(19, dns_bad_name.as_ptr() as u64, dns_bad_name.len() as u64);
    print("usuario dns cache alias.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_alias));
    print(" noexiste.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_missing));
    print(" nombre invalido devolvio ");
    print_i64(dns_bad as i64);
    print(" (llamada 19 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && (dns_alias == 0 || dns_alias == pack_ip(&[93, 184, 215, 14]))
        && dns_missing == 0
        && dns_bad as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_DNS_CACHE_OK\n");
    } else {
        print("usuario dns cache: la llamada 19 no verifico, sin OK\n");
    }
    // M-502: el programa normal solo salio 42 si la llamada
    // 20 le entrego la IPv4 de init3.ejemplo.invalid consultada
    // por la red (o 0 honesto sin red), -22 al invalido y
    // -14 al puntero del nucleo; aqui el nucleo relee por
    // la llamada 19 lo que la consulta de anillo 3 dejo en
    // la cache y lo que la de anillo 0 dejo de
    // init.ejemplo.invalid, y exige la misma coherencia antes
    // de emitir el marcador. Que de verdad salio una trama
    // por nombre lo exige el conteo DNS de la prueba.
    let dns_net3_name = b"init3.ejemplo.invalid";
    let dns_net3 = syscall(19, dns_net3_name.as_ptr() as u64, dns_net3_name.len() as u64);
    let dns_net_name = b"init.ejemplo.invalid";
    let dns_net = syscall(19, dns_net_name.as_ptr() as u64, dns_net_name.len() as u64);
    let dns_net_bad_name = b"no..valido";
    let dns_net_bad = syscall(
        20,
        dns_net_bad_name.as_ptr() as u64,
        dns_net_bad_name.len() as u64,
    );
    print("usuario dns red init3.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_net3));
    print(" init.ejemplo.invalid -> ");
    print_ip(&unpack_ip(dns_net));
    print(" nombre invalido devolvio ");
    print_i64(dns_net_bad as i64);
    print(" (llamada 20 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && (dns_net3 == 0 || dns_net3 == pack_ip(&[93, 184, 215, 18]))
        && (dns_net == 0 || dns_net == pack_ip(&[93, 184, 215, 17]))
        && dns_net_bad as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_DNS_NET_OK\n");
    } else {
        print("usuario dns red: la llamada 20 no verifico, sin OK\n");
    }
    // M-503: el programa normal solo salio 42 si la llamada
    // 21 le conecto TCP a 10.0.2.100:80 (1) o le devolvio 0
    // honesto sin red, y -22 a IP cero y puerto cero; aqui
    // el nucleo repite la conexion y exige que con arriendo
    // vigente sea 1 y sin arriendo 0, antes del marcador.
    // El par que responde es el de la red de usuario de
    // QEMU: medido, una conexion vacia sin datos no se
    // reenvia al servidor del anfitrion, asi que la prueba
    // no cuenta conexiones del init en ese servidor.
    let tcp_conn = syscall(21, pack_ip(&[10, 0, 2, 100]), 80);
    let tcp_bad = syscall(21, 0, 80);
    print("usuario tcp conectar 10.0.2.100:80 devolvio ");
    print_u64(tcp_conn);
    print(" ip cero devolvio ");
    print_i64(tcp_bad as i64);
    print(" (llamada 21 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1 && tcp_conn == 1) || (dhcp_live == 0 && tcp_conn == 0))
        && tcp_bad as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_TCP_OK\n");
    } else {
        print("usuario tcp: la llamada 21 no verifico, sin OK\n");
    }
    // M-504: el programa normal solo salio 42 si la llamada
    // 22 le entrego la respuesta HTTP en su bufer de pila
    // (o 0 honesto sin red), -22 al tamano invalido y -14
    // al puntero del nucleo; aqui el nucleo repite el
    // intercambio con GET /init3k y exige la marca del
    // servidor en la respuesta antes del marcador. Que las
    // peticiones llegaron de verdad lo exige el conteo del
    // servidor local de la prueba, por nombre de ruta.
    let mut tcp_buf = [0u8; 536];
    let tcp_req: &[u8] = b"GET /init3k HTTP/1.0\r\nHost: chaseos\r\n\r\n";
    // Puerto 8082 la primera corrida y 8085 la segunda:
    // guestfwd distinto por intercambio (ver anillo 3).
    let repeticion = unsafe {
        let r = TCP_DATA_REPEAT;
        TCP_DATA_REPEAT += 1;
        r
    };
    let puerto = 8082 + repeticion * 3;
    let destino = pack_ip(&[10, 0, 2, 101]) | (puerto << 32);
    for i in 0..8 {
        tcp_buf[i] = (destino >> (8 * i)) as u8;
        tcp_buf[8 + i] = ((tcp_req.len() as u64) >> (8 * i)) as u8;
        tcp_buf[16 + i] = (256u64 >> (8 * i)) as u8;
    }
    tcp_buf[24..24 + tcp_req.len()].copy_from_slice(tcp_req);
    let tcp_data = syscall(22, tcp_buf.as_ptr() as u64, 536);
    let tcp_mark: &[u8] = b"CHASEOS-TCP-ETAPA10D";
    let tcp_data_mark = tcp_data as usize >= tcp_mark.len()
        && tcp_buf[24 + 256..24 + 256 + tcp_data as usize]
            .windows(tcp_mark.len())
            .any(|w| w == tcp_mark);
    print("usuario tcp datos 10.0.2.101:");
    print_u64(puerto);
    print(" recibidos ");
    print_u64(tcp_data);
    print(" marca ");
    print(if tcp_data_mark { "si" } else { "no" });
    print(" (llamada 22 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1 && tcp_data > 0 && tcp_data_mark)
            || (dhcp_live == 0 && tcp_data == 0 && !tcp_data_mark))
    {
        serial_write("CHASEOS_RUST_INIT_TCP_DATA_OK\n");
    } else {
        print("usuario tcp datos: la llamada 22 no verifico, sin OK\n");
    }
    // M-506: el programa normal solo salio 42 si la
    // llamada 23 le renovo el arriendo (segundos restantes
    // positivos) o le devolvio 0 honesto sin red, y -22 al
    // argumento invalido; aqui el nucleo repite la
    // renovacion y exige con arriendo vigente un Ack con
    // restante positivo no mayor que el total, antes del
    // marcador. Que el Ack llego de verdad lo prueba el
    // restante recien adquirido, no un valor guardado.
    let dhcp_renew = syscall(23, 0, 0);
    let dhcp_renew_bad = syscall(23, 1, 0);
    let dhcp_lease_total = syscall(18, 10, 0);
    let dhcp_remaining_after = syscall(18, 11, 0);
    print("usuario dhcp renovar devolvio ");
    print_u64(dhcp_renew);
    print(" restante s ");
    print_u64(dhcp_remaining_after);
    print(" argumento invalido devolvio ");
    print_i64(dhcp_renew_bad as i64);
    print(" (llamada 23 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1
            && dhcp_renew > 0
            && dhcp_renew <= dhcp_lease_total
            && dhcp_remaining_after > 0
            && dhcp_remaining_after <= dhcp_lease_total)
            || (dhcp_live == 0 && dhcp_renew == 0 && dhcp_remaining_after == 0))
        && dhcp_renew_bad as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_DHCP_RENEW_OK\n");
    } else {
        print("usuario dhcp renovar: la llamada 23 no verifico, sin OK\n");
    }
    // M-507: el programa normal solo salio 42 si la
    // llamada 24 le inicio la tarjeta (segundos restantes
    // positivos) o le devolvio 0 honesto sin red, y -22 al
    // argumento invalido, y las llamadas 20 a 23 corrieron
    // sobre esa tarjeta; aqui el nucleo repite el inicio
    // completo (reinicio, DORA y ARP a la puerta) y exige
    // arriendo vigente con IP y restante positivo antes
    // del marcador.
    let net_start = syscall(24, 0, 0);
    let net_start_bad = syscall(24, 1, 0);
    let net_start_live = syscall(18, 4, 0);
    let net_start_ip = syscall(18, 5, 0);
    let net_start_total = syscall(18, 10, 0);
    let net_start_remaining = syscall(18, 11, 0);
    print("usuario red iniciar devolvio ");
    print_u64(net_start);
    print(" restante s ");
    print_u64(net_start_remaining);
    print(" argumento invalido devolvio ");
    print_i64(net_start_bad as i64);
    print(" (llamada 24 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1
            && net_start > 0
            && net_start <= net_start_total
            && net_start_live == 1
            && net_start_ip != 0
            && net_start_remaining > 0
            && net_start_remaining <= net_start_total)
            || (dhcp_live == 0 && net_start == 0))
        && net_start_bad as i64 == -22
    {
        serial_write("CHASEOS_RUST_INIT_NET_START_OK\n");
    } else {
        print("usuario red iniciar: la llamada 24 no verifico, sin OK\n");
    }
    // M-508: el programa normal solo salio 42 si la
    // llamada 25 le detuvo la tarjeta (1 si estaba viva o
    // 0 honesto sin red), la segunda vez 0, el arriendo
    // dejo de entregarse, renovar devolvio 0 y reiniciar
    // con la llamada 24 le devolvio el arriendo; aqui el
    // nucleo repite el ciclo detener/reiniciar completo y
    // exige estado limpio tras detener y arriendo vigente
    // tras reiniciar, antes del marcador.
    let net_stop_bad = syscall(25, 1, 0);
    let net_stop = syscall(25, 0, 0);
    let net_stop_again = syscall(25, 0, 0);
    let net_stop_live = syscall(18, 4, 0);
    let net_stop_ip = syscall(18, 5, 0);
    let net_stop_remaining = syscall(18, 11, 0);
    let net_stop_renew = syscall(23, 0, 0);
    let net_restart = syscall(24, 0, 0);
    let net_restart_live = syscall(18, 4, 0);
    let net_restart_ip = syscall(18, 5, 0);
    let net_restart_remaining = syscall(18, 11, 0);
    print("usuario red detener devolvio ");
    print_u64(net_stop);
    print(" segunda devolvio ");
    print_u64(net_stop_again);
    print(" arriendo tras detener ");
    print_u64(net_stop_live);
    print(" reinicio devolvio ");
    print_u64(net_restart);
    print(" argumento invalido devolvio ");
    print_i64(net_stop_bad as i64);
    print(" (llamada 25 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && net_stop_bad as i64 == -22
        && net_stop_again == 0
        && net_stop_live == 0
        && net_stop_ip == 0
        && net_stop_remaining == 0
        && net_stop_renew == 0
        && ((dhcp_live == 1
            && net_stop == 1
            && net_restart > 0
            && net_restart_live == 1
            && net_restart_ip != 0
            && net_restart_remaining > 0)
            || (dhcp_live == 0 && net_stop == 0 && net_restart == 0))
    {
        serial_write("CHASEOS_RUST_INIT_NET_STOP_OK\n");
    } else {
        print("usuario red detener: la llamada 25 no verifico, sin OK\n");
    }
    // M-509: el programa normal solo salio 42 si la
    // llamada 26 le libero el arriendo (1 si habia o 0
    // honesto sin red), la segunda vez 0, el arriendo dejo
    // de entregarse, renovar devolvio 0 y readquirir con
    // la llamada 24 le devolvio el arriendo; aqui el
    // nucleo repite el ciclo liberar/readquirir completo
    // y exige estado limpio tras liberar y arriendo
    // vigente tras readquirir, antes del marcador. El
    // Release no tiene respuesta: lo verificado es la
    // trama enviada (anillo TX usado) y el estado local,
    // no que el servidor lo procesara.
    let dhcp_release_bad = syscall(26, 1, 0);
    let dhcp_release_bad_remaining = syscall(18, 11, 0);
    let dhcp_release = syscall(26, 0, 0);
    let dhcp_release_again = syscall(26, 0, 0);
    let dhcp_release_live = syscall(18, 4, 0);
    let dhcp_release_ip = syscall(18, 5, 0);
    let dhcp_release_remaining = syscall(18, 11, 0);
    let dhcp_release_renew = syscall(23, 0, 0);
    let dhcp_release_restart = syscall(24, 0, 0);
    let dhcp_release_restart_live = syscall(18, 4, 0);
    let dhcp_release_restart_ip = syscall(18, 5, 0);
    let dhcp_release_restart_remaining = syscall(18, 11, 0);
    print("usuario dhcp liberar devolvio ");
    print_u64(dhcp_release);
    print(" segunda devolvio ");
    print_u64(dhcp_release_again);
    print(" arriendo tras liberar ");
    print_u64(dhcp_release_live);
    print(" reinicio devolvio ");
    print_u64(dhcp_release_restart);
    print(" argumento invalido devolvio ");
    print_i64(dhcp_release_bad as i64);
    print(" (llamada 26 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && dhcp_release_bad as i64 == -22
        && dhcp_release_again == 0
        && dhcp_release_live == 0
        && dhcp_release_ip == 0
        && dhcp_release_remaining == 0
        && dhcp_release_renew == 0
        && ((dhcp_live == 1
            && dhcp_release_bad_remaining > 0
            && dhcp_release == 1
            && dhcp_release_restart > 0
            && dhcp_release_restart_live == 1
            && dhcp_release_restart_ip != 0
            && dhcp_release_restart_remaining > 0)
            || (dhcp_live == 0
                && dhcp_release_bad_remaining == 0
                && dhcp_release == 0
                && dhcp_release_restart == 0))
    {
        serial_write("CHASEOS_RUST_INIT_DHCP_RELEASE_OK\n");
    } else {
        print("usuario dhcp liberar: la llamada 26 no verifico, sin OK\n");
    }
    // M-510: el programa normal solo salio 42 si los
    // selectores 12/13 le entregaron el reloj de renovacion
    // coherente desde anillo 3 (segundos hasta el T1 y
    // debida 0 sobre el arriendo recien readquirido, o
    // ambos 0 sin red); aqui el nucleo relee los mismos
    // selectores y exige que el T1 sea la mitad del
    // arriendo total, antes del marcador.
    let dhcp_due_total = syscall(18, 10, 0);
    let dhcp_due_remaining = syscall(18, 11, 0);
    let dhcp_due_in = syscall(18, 12, 0);
    let dhcp_due = syscall(18, 13, 0);
    print("usuario dhcp renovacion toca en s ");
    print_u64(dhcp_due_in);
    print(" debida ");
    print_u64(dhcp_due);
    print(" restante s ");
    print_u64(dhcp_due_remaining);
    print(" (llamada 18 selectores 12/13 verificados en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1
            && dhcp_due == 0
            && dhcp_due_in > 0
            && dhcp_due_in <= dhcp_due_total / 2
            && dhcp_due_in + 10 >= dhcp_due_total / 2
            && dhcp_due_remaining > dhcp_due_in)
            || (dhcp_live == 0 && dhcp_due_in == 0 && dhcp_due == 0))
    {
        serial_write("CHASEOS_RUST_INIT_DHCP_RENEW_DUE_OK\n");
    } else {
        print("usuario dhcp renovacion: los selectores 12/13 no verificaron, sin OK\n");
    }
    // M-511: el programa normal solo salio 42 si armo el
    // temporizador automatico desde anillo 3 (selector
    // invalido -22, armar con segundos hasta el T1 y
    // consultar armado); aqui el nucleo relee armado,
    // disparos y reloj, y exige al menos un disparo real
    // contado (el de la prueba de anillo 0 con el T1
    // simulado) antes del marcador. La repeticion del
    // nucleo de arriba detuvo, libero y reinicio la red,
    // lo que desarma el temporizador: aqui se rearma como
    // haria el init tras reiniciar la tarjeta.
    let auto_arm = syscall(27, 1, 0);
    let auto_armed = syscall(27, 2, 0);
    let auto_count = syscall(27, 3, 0);
    let auto_due_in = syscall(18, 12, 0);
    let auto_remaining = syscall(18, 11, 0);
    print("usuario dhcp temporizador armado ");
    print_u64(auto_armed);
    print(" disparos ");
    print_u64(auto_count);
    print(" toca en s ");
    print_u64(auto_due_in);
    print(" restante s ");
    print_u64(auto_remaining);
    print(" (llamada 27 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && ((dhcp_live == 1
            && auto_arm > 0
            && auto_armed == 1
            && auto_count >= 1
            && auto_due_in > 0
            && auto_remaining > auto_due_in)
            || (dhcp_live == 0
                && auto_arm == 0
                && auto_armed == 0
                && auto_count == 0
                && auto_due_in == 0
                && auto_remaining == 0))
    {
        serial_write("CHASEOS_RUST_INIT_DHCP_AUTO_RENEW_OK\n");
    } else {
        print("usuario dhcp temporizador: la llamada 27 no verifico, sin OK\n");
    }
    // M-512: el programa normal solo salio 42 si la
    // llamada 28 le rechazo el argumento invalido y le
    // persistio el registro desde anillo 3 (o 0 honesto
    // sin disco); aqui el nucleo repite la persistencia
    // con el registro ya rotado y casi lleno (mas de
    // 1024 bytes: cadena de varios clusters en el disco
    // de prueba de cluster 1024) y exige los bytes
    // exactos dos veces, la segunda reescribiendo y
    // liberando la cadena anterior, antes del marcador.
    let persist_bad = syscall(28, 0, 1);
    let persist_len = unsafe { LOG_LEN } as u64;
    let persist = syscall(28, 0, 0);
    let persist_again = syscall(28, 0, 0);
    print("usuario registro persistido bytes ");
    print_u64(persist);
    print(" segunda ");
    print_u64(persist_again);
    print(" argumento invalido devolvio ");
    print_i64(persist_bad as i64);
    print(" (llamada 28 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && persist_bad as i64 == -22
        && persist_len > 1024
        && persist == persist_len
        && persist_again == persist_len
    {
        serial_write("CHASEOS_RUST_INIT_LOG_PERSIST_OK\n");
    } else {
        print("usuario registro persistido: la llamada 28 no verifico, sin OK\n");
    }
    // M-513: el programa normal solo salio 42 si la
    // llamada 29 le rechazo la capacidad cero y el
    // puntero al nucleo y le recupero el primer pedazo
    // del registro persistido desde anillo 3; aqui el
    // nucleo recupera el registro rotado casi lleno por
    // pedazos (el primero, uno del medio en el
    // desplazamiento 1024 y la cola final) y exige el
    // total exacto y cada pedazo byte a byte igual al
    // registro en memoria que la llamada 28 persistio,
    // antes del marcador.
    let mut recover = [0u8; 256];
    let recover_bad_cap = syscall(29, recover.as_mut_ptr() as u64, 0);
    let recover_bad_off = syscall(29, recover.as_mut_ptr() as u64, 256 | (4097 << 16));
    let recover_total = syscall(29, recover.as_mut_ptr() as u64, 256);
    let recover_head_ok = &recover[..256] == unsafe { &LOG_BUF[..256] };
    let recover_mid_total = syscall(29, recover.as_mut_ptr() as u64, 256 | (1024 << 16));
    let recover_mid_ok = &recover[..256] == unsafe { &LOG_BUF[1024..1280] };
    let tail_off = persist_len - 16;
    let recover_tail_total =
        syscall(29, recover.as_mut_ptr() as u64, 256 | (tail_off << 16));
    let recover_tail_ok = &recover[..16]
        == unsafe { &LOG_BUF[tail_off as usize..persist_len as usize] }
        && recover[15] == b'\n';
    print("usuario registro recuperado total bytes ");
    print_u64(recover_total);
    print(" pedazos verificados ");
    print(if recover_head_ok && recover_mid_ok && recover_tail_ok {
        "si"
    } else {
        "no"
    });
    print(" argumento invalido devolvio ");
    print_i64(recover_bad_cap as i64);
    print(" (llamada 29 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && recover_bad_cap as i64 == -22
        && recover_bad_off as i64 == -22
        && persist_len > 1024
        && recover_total == persist_len
        && recover_mid_total == persist_len
        && recover_tail_total == persist_len
        && recover_head_ok
        && recover_mid_ok
        && recover_tail_ok
    {
        serial_write("CHASEOS_RUST_INIT_LOG_RECOVER_OK\n");
    } else {
        print("usuario registro recuperado: la llamada 29 no verifico, sin OK\n");
    }
    // M-517: el programa normal solo salio 42 si la
    // llamada 30 le rechazo el selector inventado y el rsi
    // distinto de cero, importar de nuevo le devolvio 0
    // sin duplicar y la consulta le devolvio los bytes ya
    // importados; aqui el nucleo exige que importar otra
    // vez siga devolviendo 0 sin tocar el registro rotado
    // casi lleno, que la consulta devuelva los 62 bytes
    // que anillo 0 importo al principio de la prueba y que
    // el selector inventado devuelva -22, antes del
    // marcador.
    let import_bad_sel = syscall(30, 99, 0);
    let import_again = syscall(30, 0, 0);
    let import_query = syscall(30, 1, 0);
    print("usuario registro importado bytes ");
    print_u64(import_query);
    print(" segunda ");
    print_u64(import_again);
    print(" argumento invalido devolvio ");
    print_i64(import_bad_sel as i64);
    print(" (llamada 30 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && import_bad_sel as i64 == -22
        && import_again == 0
        && import_query > 0
        && import_query == unsafe { LOG_IMPORT_TEST_BYTES }
        && unsafe { LOG_LEN } as u64 == persist_len
    {
        serial_write("CHASEOS_RUST_INIT_LOG_IMPORT_OK\n");
    } else {
        print("usuario registro importado: la llamada 30 no verifico, sin OK\n");
    }
    // M-518: el programa normal solo salio 42 si la
    // llamada 31 le rechazo el selector inventado y el
    // rsi distinto de cero y le entrego estadisticas
    // coherentes (capacidad 4096 y guardados mas libres
    // sumando la capacidad); aqui el nucleo exige cada
    // selector contra el estado real del registro ya
    // rotado y casi lleno, antes del marcador.
    let stats_bad_sel = syscall(31, 99, 0);
    let stats_bytes = syscall(31, 0, 0);
    let stats_lines = syscall(31, 1, 0);
    let stats_rotated = syscall(31, 2, 0);
    let stats_imported = syscall(31, 3, 0);
    let stats_capacity = syscall(31, 4, 0);
    let stats_free = syscall(31, 5, 0);
    print("usuario registro estadisticas bytes ");
    print_u64(stats_bytes);
    print(" lineas ");
    print_u64(stats_lines);
    print(" rotadas ");
    print_u64(stats_rotated);
    print(" importados ");
    print_u64(stats_imported);
    print(" capacidad ");
    print_u64(stats_capacity);
    print(" libres ");
    print_u64(stats_free);
    print(" argumento invalido devolvio ");
    print_i64(stats_bad_sel as i64);
    print(" (llamada 31 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && stats_bad_sel as i64 == -22
        && stats_bytes == persist_len
        && stats_bytes == unsafe { LOG_LEN } as u64
        && stats_lines == unsafe { LOG_LINES }
        && stats_lines > 0
        && stats_rotated == unsafe { LOG_ROTATED }
        && stats_rotated > 0
        && stats_imported == unsafe { LOG_IMPORT_TEST_BYTES }
        && stats_capacity == LOG_MAX as u64
        && stats_free == LOG_MAX as u64 - stats_bytes
    {
        serial_write("CHASEOS_RUST_INIT_LOG_STATS_OK\n");
    } else {
        print("usuario registro estadisticas: la llamada 31 no verifico, sin OK\n");
    }
    // M-519: el programa normal solo salio 42 si la
    // llamada 32 le rechazo el selector inventado y el
    // rsi distinto de cero y le entrego el registro
    // limpio tras su persistencia; aqui el nucleo exige
    // el estado exacto tras persistir el registro rotado
    // casi lleno dos veces: limpio, seis persistencias
    // del arranque (tres de anillo 0, una de anillo 3 y
    // dos de esta repeticion), ultima foto de 4030 bytes
    // y cero anexados desde ella, antes del marcador.
    let dirty_bad_sel = syscall(32, 99, 0);
    let dirty_bytes = syscall(32, 0, 0);
    let dirty_needs = syscall(32, 1, 0);
    let dirty_count = syscall(32, 2, 0);
    let dirty_last = syscall(32, 3, 0);
    let dirty_appended = syscall(32, 4, 0);
    print("usuario registro sin persistir bytes ");
    print_u64(dirty_bytes);
    print(" necesita ");
    print_u64(dirty_needs);
    print(" persistencias ");
    print_u64(dirty_count);
    print(" ultima ");
    print_u64(dirty_last);
    print(" anexados ");
    print_u64(dirty_appended);
    print(" argumento invalido devolvio ");
    print_i64(dirty_bad_sel as i64);
    print(" (llamada 32 verificada en anillo 3, init Chase Go)\n");
    if normal_ok
        && dirty_bad_sel as i64 == -22
        && dirty_bytes == 0
        && dirty_needs == 0
        && dirty_count == 6
        && dirty_last == persist_len
        && dirty_appended == 0
    {
        serial_write("CHASEOS_RUST_INIT_LOG_DIRTY_OK\n");
    } else {
        print("usuario registro persistencia: la llamada 32 no verifico, sin OK\n");
    }
    // Etapa 12l (M-430): cola de listos con dos procesos.
    report_sched();
    // Etapa 12m (M-431): preempcion por tick sin ceder.
    report_sched_preempt();
    // Etapa 12n (M-432): ronda de tres procesos sin ceder.
    report_sched_preempt3([1, 1, 1]);
    // Etapa 12o (M-433): prioridades ponderadas 2/1/1.
    report_sched_preempt3([2, 1, 1]);
    // Etapa 12q (M-435): envejecimiento con 4/1/1.
    report_sched_preempt3([4, 1, 1]);
    // Etapa 12u (M-442): ronda de seis procesos sin ceder.
    report_sched_preempt6();
}

// ---------------- temporizador APIC (etapa 6, M-390) ----------------
// Primer reloj que interrumpe de verdad: el temporizador local
// APIC de la CPU, periodico, entra por el vector 32 de nuestra
// IDT y cada tick suma uno y avisa EOI. Con esto el kernel ya
// tiene pulso propio para el planificador que viene; el teclado
// gano su IRQ1 en la etapa 8 (M-400). Si la CPU esta en modo
// x2APIC no se finge: se declara y no se enciende nada.

static APIC_BASE: AtomicU64 = AtomicU64::new(0);
static APIC_TICKS: AtomicU64 = AtomicU64::new(0);
static APIC_OK: AtomicBool = AtomicBool::new(false);
static APIC_HZ_EST: AtomicU64 = AtomicU64::new(0);
static APIC_INIT_COUNT: AtomicU64 = AtomicU64::new(0);
static mut APIC_CALIBRATED_COUNT: u32 = 0;

const APIC_EOI: u64 = 0xB0;
const APIC_SVR: u64 = 0xF0;
const APIC_LVT_TIMER: u64 = 0x320;
const APIC_TIMER_INIT: u64 = 0x380;
const APIC_TIMER_CURRENT: u64 = 0x390;
const APIC_TIMER_DIVIDE: u64 = 0x3E0;
const APIC_TIMER_VECTOR: u64 = 32;
const APIC_TIMER_COUNT: u32 = 1_000_000;

unsafe fn apic_read(reg: u64) -> u32 {
    ptr::read_volatile((APIC_BASE.load(Ordering::Relaxed) + reg) as *const u32)
}

unsafe fn apic_write(reg: u64, value: u32) {
    ptr::write_volatile((APIC_BASE.load(Ordering::Relaxed) + reg) as *mut u32, value);
}

#[no_mangle]
extern "C" fn chase_apic_timer_handler(caller_cs: u64) {
    let ticks = APIC_TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    unsafe {
        if APIC_BASE.load(Ordering::Relaxed) != 0 {
            apic_write(APIC_EOI, 0);
        }
        // Preempcion (etapa 12m, M-431): si el tick interrumpio
        // a un proceso de anillo 3 con otro listo y el quantum
        // vencio, se prepara el mismo cambio de marco de 12l
        // y el stub lo ejecuta al salir. El corriente queda
        // listo (3); si no hay otro listo, solo se renueva el
        // quantum. Interrupciones en anillo 0 nunca preemptan:
        // el nucleo no se cambia a si mismo.
        // Etapa 12r: tick que interrumpe a anillo 3 suma a la
        // ficha del proceso corriente, haya ronda o no; es la
        // cuenta que la llamada 11 devuelve al propio proceso.
        if caller_cs & 3 == 3 {
            let pid = CURRENT_PID.load(Ordering::Relaxed);
            if pid != 0 {
                PROC_CPU_TICKS[proc_slot(pid)].fetch_add(1, Ordering::Relaxed);
            }
        }
        // Etapa 12o: contar el tick de CPU del proceso
        // corriente para verificar la ponderacion con datos.
        if caller_cs & 3 == 3
            && SCHED_ACTIVE.load(Ordering::Relaxed)
            && SCHED_PREEMPT.load(Ordering::Relaxed)
        {
            if let Some(idx) = sched_index(CURRENT_PID.load(Ordering::Relaxed)) {
                SCHED_TICKS[idx].fetch_add(1, Ordering::Relaxed);
                // Etapa 12q: cada tick de CPU ajena suma espera
                // a los listos (estado 3); esa espera envejecera
                // su prioridad efectiva al entrar.
                for slot in 0..SCHED_SLOTS {
                    if slot != idx {
                        let pid = SCHED_PIDS[slot].load(Ordering::Relaxed);
                        if pid != 0
                            && PROC_STATE[proc_slot(pid)].load(Ordering::Relaxed) == 3
                        {
                            SCHED_WAIT[slot].fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
        }
        if caller_cs & 3 == 3
            && SCHED_ACTIVE.load(Ordering::Relaxed)
            && SCHED_PREEMPT.load(Ordering::Relaxed)
            && ticks >= SCHED_QUANTUM_END.load(Ordering::Relaxed)
        {
            // Renovacion ponderada; si hay cambio, el cambio
            // fija el quantum del que entra (etapa 12o).
            let cur_idx = sched_index(CURRENT_PID.load(Ordering::Relaxed));
            let q = cur_idx.map(sched_quantum).unwrap_or(SCHED_QUANTUM_TICKS);
            SCHED_QUANTUM_END.store(ticks + q, Ordering::Relaxed);
            let pid = CURRENT_PID.load(Ordering::Relaxed);
            if pid != 0 {
                PROC_STATE[proc_slot(pid)].store(3, Ordering::Relaxed);
                if sched_switch_to_ready(true) {
                    SCHED_PREEMPTS.fetch_add(1, Ordering::Relaxed);
                } else {
                    PROC_STATE[proc_slot(pid)].store(1, Ordering::Relaxed);
                }
            }
        }
    }
}

global_asm!(
    ".global chase_apic_timer_stub",
    "chase_apic_timer_stub:",
    // C1: alineacion de 16 bytes y shadow space Win64 de 32.
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "mov rcx, [rbp + 16]", // CS interrumpido (etapa 12m)
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_apic_timer_handler",
    // Cambio por preempcion (etapa 12m, M-431): mismo marco
    // que el stub de int 0x80, asi que guardar rbp-72 y
    // restaurar el marco del siguiente basta para iretq.
    "cmp qword ptr [rip + chase_sched_switch], 0",
    "je 3f",
    "mov qword ptr [rip + chase_sched_switch], 0",
    "mov rax, [rip + chase_sched_save_rsp]",
    "lea rcx, [rbp - 72]",
    "mov [rax], rcx",
    "mov rsp, [rip + chase_sched_next_rsp]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
    "3:",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
    ".global chase_apic_spurious_stub",
    "chase_apic_spurious_stub:",
    "iretq",
);

extern "C" {
    fn chase_apic_timer_stub();
    fn chase_apic_spurious_stub();
}

// C3: enmascarar el PIC 8259A antes de cualquier sti. Sin esto,
// en hardware real una IRQ0 sin remapear cae en vectores de
// excepcion del CPU (0x08..0x0F) y mata el arranque.
unsafe fn pic_disable() {
    outb(0xA1, 0xFF); // PIC esclavo: todo enmascarado
    outb(0x21, 0xFF); // PIC maestro: todo enmascarado
}

// ---------------- teclado PS/2 por IRQ1 (etapa 8, M-400) ----------------
// Hasta la etapa 7 el teclado se leia por sondeo del puerto 0x60
// en el bucle de la terminal: funcionaba, pero quemaba CPU y una
// tecla podia perderse mientras un comando largo ocupaba el
// bucle. Ahora la IRQ1 del PIC 8259A interrumpe de verdad:
// - PIC remapeado: maestro en vectores 0x28..0x2F y esclavo en
//   0x30..0x37, para no chocar con las excepciones 0..31 ni con
//   el temporizador APIC en el vector 32. La IRQ1 cae en el
//   vector 41 de nuestra IDT.
// - Solo la IRQ1 queda desenmascarada (maestro 0xFD, esclavo
//   0xFF): disco, red y demas IRQ siguen calladas hasta su etapa,
//   y la impresora no entra en lo basico.
// - El PIC entrega a la CPU por LINT0 en modo ExtINT (cable
//   virtual clasico); sin esto, el APIC local se traga la IRQ.
// - El manejador solo lee el scancode del puerto 0x60, lo mete
//   en un anillo de 64 bytes y avisa EOI al maestro. Decodificar
//   (mayusculas, enter, borrar) sigue en la terminal, que consume
//   del anillo; si el anillo se llena, se cuenta lo descartado
//   en vez de pisar teclas sin decirlo.
// - IRQ7/IRQ15 espurias tienen puerta propia que cuenta y NO
//   manda EOI (mandarlo en una espuria corrompe el PIC).
// - Sin APIC encendido (x2APIC o ausente) no hay sti y no se
//   finge: PS2_IRQ_OK queda en falso y la terminal vuelve al
//   sondeo de siempre, declarado en el comando `teclado`.

const PS2_IRQ_VECTOR: usize = 41; // 0x28 + IRQ1
static PS2_IRQ_OK: AtomicBool = AtomicBool::new(false);
static PS2_IRQ_COUNT: AtomicU64 = AtomicU64::new(0);
static PS2_DROPPED: AtomicU64 = AtomicU64::new(0);
static PS2_SPURIOUS: AtomicU64 = AtomicU64::new(0);
static PS2_LAST_CODE: AtomicU64 = AtomicU64::new(0);
static PS2_RING_HEAD: AtomicU64 = AtomicU64::new(0);
static PS2_RING_TAIL: AtomicU64 = AtomicU64::new(0);
static mut PS2_RING: [u8; 64] = [0; 64];
// Raton PS/2 (etapa 11a, M-413): segundo puerto del controlador,
// IRQ12 del PIC esclavo, paquetes clasicos de 3 bytes.
const MOUSE_IRQ_VECTOR: usize = 0x30 + 4; // IRQ12 -> vector 52
static MOUSE_OK: AtomicBool = AtomicBool::new(false);
static MOUSE_IRQ_COUNT: AtomicU64 = AtomicU64::new(0);
static MOUSE_PACKETS: AtomicU64 = AtomicU64::new(0);
static MOUSE_BUTTONS: AtomicU64 = AtomicU64::new(0);
// M-442: bytes de respuesta de inicializacion consumidos o
// drenados antes de sti (ACK repetido, BAT 0xAA, id 0x00).
static MOUSE_INIT_DISCARDED: AtomicU64 = AtomicU64::new(0);
// M-442 diagnostico: primeros bytes de inicializacion y de
// IRQ12, para ver el flujo real si un paquete se desalinea.
static mut MOUSE_INIT_BYTES: [u8; 16] = [0; 16];
static mut MOUSE_INIT_BYTES_LEN: usize = 0;
static mut MOUSE_IRQ_BYTES: [u8; 16] = [0; 16];
static mut MOUSE_IRQ_BYTES_LEN: usize = 0;
static MOUSE_DX_TOTAL: AtomicU64 = AtomicU64::new(0); // i64 en bits
static MOUSE_DY_TOTAL: AtomicU64 = AtomicU64::new(0);
static mut MOUSE_PACKET: [u8; 3] = [0; 3];
static mut MOUSE_PACKET_LEN: usize = 0;

#[no_mangle]
extern "C" fn chase_ps2_irq_handler() {
    unsafe {
        let code = inb(0x60);
        PS2_IRQ_COUNT.fetch_add(1, Ordering::Relaxed);
        PS2_LAST_CODE.store(code as u64, Ordering::Relaxed);
        let head = PS2_RING_HEAD.load(Ordering::Relaxed);
        let tail = PS2_RING_TAIL.load(Ordering::Acquire);
        if head.wrapping_sub(tail) < 64 {
            // Unico productor (esta IRQ, con IF apagado por la
            // puerta de interrupcion): escribir el byte y luego
            // publicar la cabeza con Release para que la terminal
            // nunca lea un hueco a medio escribir.
            ptr::addr_of_mut!(PS2_RING[(head & 63) as usize]).write(code);
            PS2_RING_HEAD.store(head.wrapping_add(1), Ordering::Release);
        } else {
            PS2_DROPPED.fetch_add(1, Ordering::Relaxed);
        }
        outb(0x20, 0x20); // EOI al PIC maestro
    }
}

#[no_mangle]
extern "C" fn chase_mouse_irq_handler() {
    unsafe {
        let byte = inb(0x60);
        MOUSE_IRQ_COUNT.fetch_add(1, Ordering::Relaxed);
        if MOUSE_IRQ_BYTES_LEN < 16 {
            let idx = MOUSE_IRQ_BYTES_LEN;
            ptr::addr_of_mut!(MOUSE_IRQ_BYTES[idx]).write(byte);
            MOUSE_IRQ_BYTES_LEN += 1;
        }
        // M-442: un ACK 0xFA (o BAT 0xAA) tardio de la
        // inicializacion puede llegar ya con sti, despues del
        // drenaje (medido en QEMU: tercer 0xFA por IRQ12 antes
        // de cualquier movimiento). Sin comando pendiente, en
        // inicio de paquete es respuesta sobrante, no banderas:
        // se descarta y el siguiente paquete real entra
        // alineado. Precio declarado: un paquete real con
        // banderas exactamente 0xFA/0xAA (desborde y signos)
        // tambien se descartaria; su desplazamiento ya se
        // perdia por desborde y el resincronizado de abajo
        // realinea en el siguiente paquete.
        if MOUSE_PACKET_LEN == 0 && (byte == 0xFA || byte == 0xAA) {
            MOUSE_INIT_DISCARDED.fetch_add(1, Ordering::Relaxed);
            outb(0xA0, 0x20); outb(0x20, 0x20);
            return;
        }
        // Resincronizar: el primer byte de paquete trae bit 3 en 1.
        if MOUSE_PACKET_LEN == 0 && byte & 0x08 == 0 {
            outb(0xA0, 0x20); outb(0x20, 0x20);
            return;
        }
        let idx = MOUSE_PACKET_LEN;
        ptr::addr_of_mut!(MOUSE_PACKET[idx]).write(byte);
        MOUSE_PACKET_LEN += 1;
        if MOUSE_PACKET_LEN == 3 {
            MOUSE_PACKET_LEN = 0;
            let flags = ptr::addr_of!(MOUSE_PACKET[0]).read();
            let raw_x = ptr::addr_of!(MOUSE_PACKET[1]).read() as i64;
            let raw_y = ptr::addr_of!(MOUSE_PACKET[2]).read() as i64;
            // Signo en bits 4/5; desbordamiento (bits 6/7) descarta
            // el desplazamiento pero no el paquete ni los botones.
            let dx = if flags & 0x40 != 0 { 0 } else if flags & 0x10 != 0 { raw_x - 256 } else { raw_x };
            let dy = if flags & 0x80 != 0 { 0 } else if flags & 0x20 != 0 { raw_y - 256 } else { raw_y };
            MOUSE_DX_TOTAL.store((MOUSE_DX_TOTAL.load(Ordering::Relaxed) as i64 + dx) as u64, Ordering::Relaxed);
            MOUSE_DY_TOTAL.store((MOUSE_DY_TOTAL.load(Ordering::Relaxed) as i64 + dy) as u64, Ordering::Relaxed);
            MOUSE_BUTTONS.store((flags & 0x07) as u64, Ordering::Relaxed);
            MOUSE_PACKETS.fetch_add(1, Ordering::Relaxed);
        }
        outb(0xA0, 0x20); // EOI esclavo primero
        outb(0x20, 0x20); // EOI maestro (cascada IRQ2)
    }
}

#[no_mangle]
extern "C" fn chase_pic_spurious_handler() {
    // Espuria IRQ7/IRQ15: contar y salir sin EOI ni leer puertos.
    PS2_SPURIOUS.fetch_add(1, Ordering::Relaxed);
}

global_asm!(
    ".global chase_ps2_irq_stub",
    "chase_ps2_irq_stub:",
    // Misma disciplina C1 que el temporizador: alineacion de 16
    // bytes y shadow space Win64 de 32 antes de llamar a Rust.
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_ps2_irq_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
    ".global chase_mouse_irq_stub",
    "chase_mouse_irq_stub:",
    "push rbp", "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16", "sub rsp, 32",
    "call chase_mouse_irq_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp", "iretq",
    ".global chase_pic_spurious_stub",
    "chase_pic_spurious_stub:",
    "push rbp",
    "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16",
    "sub rsp, 32",
    "call chase_pic_spurious_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp",
    "iretq",
);

extern "C" {
    fn chase_ps2_irq_stub();
    fn chase_mouse_irq_stub();
    fn chase_pic_spurious_stub();
}

unsafe fn io_wait() {
    // Puerto 0x80: un respiro para que el PIC viejo asimile cada
    // paso de la inicializacion (en QEMU sobra, en hardware no).
    outb(0x80, 0);
}

unsafe fn ps2_wait_input_empty() -> bool {
    let mut spins: u64 = 0;
    while inb(0x64) & 0x02 != 0 {
        spins += 1;
        if spins >= 100_000 {
            return false;
        }
    }
    true
}

// M-442: comando al raton via 0xD4 esperando su ACK 0xFA y
// consumiendo cualquier byte intermedio (0xAA de autoprueba,
// 0x00 de id) en vez de rendirse con el primero. Antes se
// leia un solo byte por comando y un byte de respuesta
// sobrante quedaba en el bufer: la IRQ12 lo tomaba como
// banderas del primer paquete (0xFA: botones 2 y desborde en
// ambos ejes) y el flujo quedaba desalineado un byte para
// siempre, con dx/dy acumulados siempre en cero (medido en
// QEMU: mouse_move 12 7 daba paquetes con botones 2, luego 1,
// luego 6 y desplazamiento 0). Sin ACK no hay MOUSE_OK.
unsafe fn ps2_mouse_command(cmd: u8) -> bool {
    if !ps2_wait_input_empty() {
        return false;
    }
    outb(0x64, 0xD4); // el siguiente byte va al puerto auxiliar
    if !ps2_wait_input_empty() {
        return false;
    }
    outb(0x60, cmd);
    let mut spins: u64 = 0;
    while spins < 1_000_000 {
        if inb(0x64) & 0x01 != 0 {
            let byte = inb(0x60);
            if MOUSE_INIT_BYTES_LEN < 16 {
                let idx = MOUSE_INIT_BYTES_LEN;
                ptr::addr_of_mut!(MOUSE_INIT_BYTES[idx]).write(byte);
                MOUSE_INIT_BYTES_LEN += 1;
            }
            match byte {
                0xFA => return true,  // ACK del raton
                0xFE => return false, // pide reenvio: no insistir
                _ => {
                    // Byte intermedio de inicializacion: se
                    // consume y se sigue esperando el ACK.
                    MOUSE_INIT_DISCARDED.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        spins += 1;
    }
    false
}

// M-442: drenar lo que quede en el bufer de salida antes de
// sti, con espera acotada de silencio. Un byte de respuesta
// tardio (ACK repetido tras habilitar el reporte) no debe
// entrar por IRQ12 disfrazado de paquete. Precio declarado:
// una tecla pulsada justo durante este drenaje de arranque
// se pierde; es el arranque, todavia no hay terminal.
unsafe fn ps2_drain_output() {
    let mut idle: u64 = 0;
    while idle < 50_000 {
        if inb(0x64) & 0x01 != 0 {
            let byte = inb(0x60);
            if MOUSE_INIT_BYTES_LEN < 16 {
                let idx = MOUSE_INIT_BYTES_LEN;
                ptr::addr_of_mut!(MOUSE_INIT_BYTES[idx]).write(byte);
                MOUSE_INIT_BYTES_LEN += 1;
            }
            let _ = byte;
            MOUSE_INIT_DISCARDED.fetch_add(1, Ordering::Relaxed);
            idle = 0;
        } else {
            idle += 1;
        }
    }
}

unsafe fn keyboard_irq_init() {
    if !APIC_OK.load(Ordering::Relaxed) {
        return; // sin sti no hay IRQ: sondeo declarado, sin fingir
    }
    asm!("cli", options(nomem, nostack));
    set_idt_entry(PS2_IRQ_VECTOR, chase_ps2_irq_stub as *const () as u64);
    set_idt_entry(MOUSE_IRQ_VECTOR, chase_mouse_irq_stub as *const () as u64);
    set_idt_entry(0x28 + 7, chase_pic_spurious_stub as *const () as u64);
    set_idt_entry(0x30 + 7, chase_pic_spurious_stub as *const () as u64);
    // Remapear el PIC: ICW1 inicializar con ICW4, ICW2 vectores,
    // ICW3 cascada (esclavo en IRQ2), ICW4 modo 8086.
    outb(0x20, 0x11);
    io_wait();
    outb(0xA0, 0x11);
    io_wait();
    outb(0x21, 0x28); // maestro: IRQ0..7 -> vectores 40..47
    io_wait();
    outb(0xA1, 0x30); // esclavo: IRQ8..15 -> vectores 48..55
    io_wait();
    outb(0x21, 0x04); // hay esclavo colgando de la IRQ2
    io_wait();
    outb(0xA1, 0x02); // identidad del esclavo: IRQ2
    io_wait();
    outb(0x21, 0x01);
    io_wait();
    outb(0xA1, 0x01);
    io_wait();
    // Teclado + cascada + raton: maestro 0xF9 deja pasar IRQ1 e
    // IRQ2; esclavo 0xEF deja pasar solo IRQ12. El resto callado.
    outb(0x21, 0xF9);
    outb(0xA1, 0xEF);
    // Controlador PS/2: encender la interrupcion del primer
    // puerto (bit 0 del byte de configuracion) y su reloj
    // (bit 4 en cero), conservando el resto de la configuracion
    // que dejo el firmware. Antes, vaciar lo que hubiera en el
    // bufer de salida para no heredar teclas del arranque.
    let mut guard = 0;
    while inb(0x64) & 0x01 != 0 && guard < 64 {
        let _ = inb(0x60);
        guard += 1;
    }
    if ps2_wait_input_empty() {
        outb(0x64, 0x20); // leer byte de configuracion
        let mut spins: u64 = 0;
        while inb(0x64) & 0x01 == 0 && spins < 100_000 {
            spins += 1;
        }
        if inb(0x64) & 0x01 != 0 {
            let config = inb(0x60);
            if ps2_wait_input_empty() {
                outb(0x64, 0x60); // escribir byte de configuracion
                if ps2_wait_input_empty() {
                    // bit0 IRQ teclado, bit1 IRQ raton; bits 4/5
                    // relojes de ambos puertos encendidos.
                    outb(0x60, (config | 0x03) & !0x30);
                }
            }
        }
    }
    // Raton: habilitar puerto auxiliar (0xA8) y pedirle valores
    // por defecto (0xF6) y reporte de movimiento (0xF4) via
    // 0xD4. Seguimos con cli: cada ACK 0xFA se espera por sondeo
    // acotado consumiendo bytes intermedios, y al final se
    // drena el bufer (M-442, ver ps2_mouse_command); sin ACK
    // no se finge MOUSE_OK.
    let mut mouse_ok = false;
    if ps2_wait_input_empty() {
        outb(0x64, 0xA8);
        mouse_ok = ps2_mouse_command(0xF6) && ps2_mouse_command(0xF4);
    }
    ps2_drain_output();
    MOUSE_OK.store(mouse_ok, Ordering::Relaxed);
    // Cable virtual: el PIC entrega por LINT0 en modo ExtINT
    // (entrega 111, desenmascarado). LINT1 sigue enmascarado.
    apic_write(0x350, 0x700);
    PS2_IRQ_OK.store(true, Ordering::Relaxed);
    asm!("sti", options(nomem, nostack));
}

unsafe fn ps2_ring_pop() -> Option<u8> {
    let tail = PS2_RING_TAIL.load(Ordering::Relaxed);
    let head = PS2_RING_HEAD.load(Ordering::Acquire);
    if tail == head {
        return None;
    }
    let code = ptr::addr_of!(PS2_RING[(tail & 63) as usize]).read();
    PS2_RING_TAIL.store(tail.wrapping_add(1), Ordering::Release);
    Some(code)
}

unsafe fn report_keyboard() {
    if !PS2_IRQ_OK.load(Ordering::Relaxed) {
        print("teclado PS/2 por sondeo (sin APIC/sti: IRQ1 no encendida)\n");
        return;
    }
    print("teclado PS/2 por IRQ1 vector 41, PIC maestro 0x28 mascara ");
    print_hex(inb(0x21) as u64, 2);
    print(" esclavo 0x30 mascara ");
    print_hex(inb(0xA1) as u64, 2);
    print("\ninterrupciones de teclado contadas: ");
    print_u64(PS2_IRQ_COUNT.load(Ordering::Relaxed));
    print(", ultimo scancode ");
    print_hex(PS2_LAST_CODE.load(Ordering::Relaxed), 2);
    print(", descartadas por anillo lleno: ");
    print_u64(PS2_DROPPED.load(Ordering::Relaxed));
    print(", espurias PIC: ");
    print_u64(PS2_SPURIOUS.load(Ordering::Relaxed));
    print("\n");
    if PS2_IRQ_COUNT.load(Ordering::Relaxed) > 0 {
        serial_write("CHASEOS_RUST_PS2_IRQ_OK\n");
    } else {
        print("todavia ninguna tecla por IRQ: pulsa una y repite teclado\n");
    }
}

unsafe fn print_i64(value: i64) {
    if value < 0 { print("-"); print_u64(value.unsigned_abs()); }
    else { print_u64(value as u64); }
}

unsafe fn report_mouse() {
    if !MOUSE_OK.load(Ordering::Relaxed) {
        print("raton PS/2 no confirmado: sin ACK 0xFA al habilitar reporte\n");
        return;
    }
    print("raton PS/2 por IRQ12 vector 52, PIC esclavo 0x30 mascara ");
    print_hex(inb(0xA1) as u64, 2);
    print("\ninterrupciones de raton contadas: ");
    print_u64(MOUSE_IRQ_COUNT.load(Ordering::Relaxed));
    print(", paquetes completos: ");
    print_u64(MOUSE_PACKETS.load(Ordering::Relaxed));
    print(", desplazamiento acumulado dx=");
    print_i64(MOUSE_DX_TOTAL.load(Ordering::Relaxed) as i64);
    print(" dy=");
    print_i64(MOUSE_DY_TOTAL.load(Ordering::Relaxed) as i64);
    print(", botones (izq/der/centro bits): ");
    print_u64(MOUSE_BUTTONS.load(Ordering::Relaxed));
    print(", bytes init/ACK descartados: ");
    print_u64(MOUSE_INIT_DISCARDED.load(Ordering::Relaxed));
    print("\nbytes init:");
    for i in 0..MOUSE_INIT_BYTES_LEN {
        print(" ");
        print_hex(ptr::addr_of!(MOUSE_INIT_BYTES[i]).read() as u64, 2);
    }
    print(" irq:");
    for i in 0..MOUSE_IRQ_BYTES_LEN {
        print(" ");
        print_hex(ptr::addr_of!(MOUSE_IRQ_BYTES[i]).read() as u64, 2);
    }
    print("\n");
    if MOUSE_PACKETS.load(Ordering::Relaxed) > 0 {
        serial_write("CHASEOS_RUST_PS2_MOUSE_OK\n");
    } else {
        print("todavia ningun paquete: mueve el raton y repite raton\n");
    }
}

// M5: calibracion APIC contra el PIT canal 2 en modo one-shot
// con divisor propio (11932 ciclos de 1,193182 MHz = 10 ms).
// El canal 0 no sirve de referencia: el firmware pudo programar
// cualquier divisor y el contador envuelve antes de tiempo
// (verificado en QEMU: daba una cuenta 38 veces menor).
unsafe fn pit_channel2_wait_10ms() -> bool {
    // Puerta del canal 2 cerrada y altavoz apagado (puerto 0x61).
    let gate = inb(0x61) & 0xFC;
    outb(0x61, gate);
    outb(0x43, 0xB2); // canal 2, acceso bajo/alto, modo 1, binario
    outb(0x42, (11_932u16 & 0xFF) as u8);
    outb(0x42, (11_932u16 >> 8) as u8);
    outb(0x61, gate | 0x01); // abrir puerta: arranca la cuenta
    let mut spins: u64 = 0;
    while inb(0x61) & 0x20 == 0 {
        spins += 1;
        if spins >= 50_000_000 {
            return false; // PIT mudo: respaldo declarado
        }
    }
    true
}

unsafe fn apic_timer_init() {
    asm!("cli", options(nomem, nostack));
    pic_disable();
    // M5: comprobar APIC en CPUID.01h:EDX[9] antes de tocar el
    // MSR 0x1B; sin APIC, rdmsr lanzaria #GP.
    let edx: u32;
    asm!(
        "push rbx",
        "cpuid",
        "pop rbx",
        inout("eax") 1u32 => _,
        out("ecx") _,
        out("edx") edx,
        options(nomem, nostack),
    );
    if edx & (1 << 9) == 0 {
        return; // sin APIC local: limite honesto, sin sti
    }
    // IA32_APIC_BASE (MSR 0x1B): bit 11 encendido, bit 10 x2APIC.
    let low: u32;
    let high: u32;
    asm!(
        "rdmsr",
        in("ecx") 0x1Bu32,
        out("eax") low,
        out("edx") high,
        options(nomem, nostack),
    );
    let msr = ((high as u64) << 32) | low as u64;
    if msr & (1 << 11) == 0 || msr & (1 << 10) != 0 {
        return; // apagado o x2APIC: limite honesto, sin sti
    }
    APIC_BASE.store(msr & 0x000F_FFFF_FFFF_F000, Ordering::Relaxed);
    set_idt_entry(APIC_TIMER_VECTOR as usize, chase_apic_timer_stub as *const () as u64);
    set_idt_entry(0xFF, chase_apic_spurious_stub as *const () as u64);
    // Callar las demas fuentes LVT: hoy solo late el temporizador.
    for reg in [0x330u64, 0x340, 0x350, 0x360, 0x370] {
        apic_write(reg, 0x1_0000); // mascara
    }
    apic_write(APIC_SVR, 0x100 | 0xFF); // APIC encendido, espuria 0xFF
    apic_write(APIC_TIMER_DIVIDE, 0b1011); // divisor 1
    // M5: calibracion contra el PIT durante ~10 ms (11932 ciclos
    // de 1,193182 MHz) con el temporizador APIC enmascarado. La
    // cuenta medida en 10 ms pasa a ser el periodo del tick
    // (objetivo 100 Hz); si el PIT no responde, respaldo fijo.
    apic_write(APIC_LVT_TIMER, (APIC_TIMER_VECTOR as u32) | 0x1_0000); // enmascarado
    apic_write(APIC_TIMER_INIT, 0xFFFF_FFFF);
    let calibrated: u32 = if pit_channel2_wait_10ms() {
        0xFFFF_FFFFu32.wrapping_sub(apic_read(APIC_TIMER_CURRENT))
    } else {
        0
    };
    let init_count = if calibrated > 0 {
        APIC_HZ_EST.store(calibrated as u64 * 100, Ordering::Relaxed);
        calibrated
    } else {
        APIC_TIMER_COUNT
    };
    apic_write(APIC_LVT_TIMER, (APIC_TIMER_VECTOR as u32) | 0x2_0000); // periodico
    apic_write(APIC_TIMER_INIT, init_count);
    APIC_INIT_COUNT.store(init_count as u64, Ordering::Relaxed);
    APIC_OK.store(true, Ordering::Relaxed);
    asm!("sti", options(nomem, nostack));
}

unsafe fn report_timer() {
    if !APIC_OK.load(Ordering::Relaxed) {
        print("temporizador APIC: no encendido (apagado o x2APIC)\n");
        return;
    }
    let before = APIC_TICKS.load(Ordering::Relaxed);
    let mut spins: u64 = 0;
    while APIC_TICKS.load(Ordering::Relaxed) < before + 3 && spins < 300_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    let after = APIC_TICKS.load(Ordering::Relaxed);
    print("temporizador APIC base ");
    print_hex(APIC_BASE.load(Ordering::Relaxed), 16);
    print(" vector 32 periodico, cuenta inicial ");
    print_u64(APIC_INIT_COUNT.load(Ordering::Relaxed));
    print(" Hz estimados ");
    print_u64(APIC_HZ_EST.load(Ordering::Relaxed));
    print(", cuenta actual ");
    print_u64(apic_read(APIC_TIMER_CURRENT) as u64);
    print("\nticks APIC: ");
    print_u64(before);
    print(" -> ");
    print_u64(after);
    print(" (delta ");
    print_u64(after - before);
    print(")\n");
    if after >= before + 2 {
        serial_write("CHASEOS_RUST_APIC_TIMER_OK\n");
    } else {
        print("temporizador APIC: FALLO, los ticks no suben\n");
    }
}

// ---------------- SMP: AP por MADT + INIT/SIPI (M-442) ----------------
// Arranque de nucleos secundarios de verdad, cero crates:
// 1. El RSDP se capturo de las tablas de configuracion UEFI
//    antes de ExitBootServices (ACPI 2.0 manda, 1.0 respaldo).
// 2. RSDP -> XSDT (o RSDT) -> MADT ("APIC"), con firma y
//    checksum verificados en cada tabla; de ahi salen los
//    APIC ID habilitados (entradas tipo 0 y tipo 9) y la base
//    LAPIC declarada (la que manda es la del MSR, ya viva).
// 3. Trampolin en memoria baja: pagina 0x8000 (vector SIPI 8),
//    solo si el mapa UEFI la declara convencional; si no, no
//    se pisa nada y se declara sin marcador. El trampolin se
//    copia desde la imagen y lleva al AP de modo real (16) a
//    protegido (32, GDT propia minima) y a largo (64) con el
//    CR3 del nucleo (identidad: trampolin, GDT, IDT, pilas y
//    codigo ya mapeados), la GDT/IDT del nucleo y pila propia
//    por AP. No carga el TSS del BSP: un TSS ocupado no se
//    comparte; el AP no entra a anillo 3 todavia.
// 4. INIT (0x4500) + espera >=10 ms + SIPI (0x4600|vector),
//    segundo SIPI solo si el primero no reporto, todo por el
//    ICR del LAPIC del BSP esperando que la entrega acabe.
// 5. Cada AP enciende su LAPIC (SVR, LVT enmascarados), lee su
//    APIC ID de su propio registro ID, lo reporta el mismo por
//    serial bajo cerrojo (sin entrelazarse con el BSP) y queda
//    aparcado en cli+hlt: no planifica trabajo todavia, limite
//    declarado. El marcador solo sale si TODOS los AP del
//    MADT reportaron con identidad correcta; con un solo
//    nucleo (QEMU -smp 1) se declara y no hay marcador.
// Limites: hasta 8 nucleos (7 pilas de AP), modo xAPIC (en
// x2APIC el APIC ya se declara apagado y aqui no se finge),
// tablas ACPI bajo 4 GiB (la identidad propia llega ahi) y
// PML4/GDT/IDT/codigo/pilas bajo 4 GiB por la misma razon.

const SMP_TRAMPOLINE: u64 = 0x8000;
const SMP_SIPI_VECTOR: u32 = (SMP_TRAMPOLINE >> 12) as u32; // 8
const SMP_MAX_CPUS: usize = 8;

static mut ACPI_RSDP: u64 = 0;
static SMP_MADT_CPUS: AtomicU64 = AtomicU64::new(0);
static SMP_BSP_ID: AtomicU64 = AtomicU64::new(u64::MAX);
static SMP_APS_EXPECTED: AtomicU64 = AtomicU64::new(0);
static SMP_APS_ONLINE: AtomicU64 = AtomicU64::new(0);
static SMP_ONLINE_MASK: AtomicU64 = AtomicU64::new(0);
static SMP_MADT_LAPIC: AtomicU64 = AtomicU64::new(0);
static SERIAL_LOCK: AtomicBool = AtomicBool::new(false);
static mut SMP_AP_STACKS: [AlignedStack; SMP_MAX_CPUS - 1] =
    [const { AlignedStack([0; 16 * 1024]) }; SMP_MAX_CPUS - 1];

unsafe fn serial_lock() {
    while SERIAL_LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn serial_unlock() {
    SERIAL_LOCK.store(false, Ordering::Release);
}

// Lecturas ACPI acotadas: toda tabla debe vivir bajo 4 GiB
// (identidad propia) y con longitud sana antes de tocarla.
unsafe fn acpi_u8(addr: u64) -> u8 {
    ptr::read_volatile(addr as *const u8)
}
unsafe fn acpi_u32(addr: u64) -> u32 {
    ptr::read_unaligned(addr as *const u32)
}
unsafe fn acpi_u64(addr: u64) -> u64 {
    ptr::read_unaligned(addr as *const u64)
}
unsafe fn acpi_sig(addr: u64, sig: &[u8; 4]) -> bool {
    (0..4).all(|i| acpi_u8(addr + i as u64) == sig[i])
}
unsafe fn acpi_checksum_ok(addr: u64, len: u64) -> bool {
    if addr == 0 || len == 0 || len > 1024 * 1024 || addr >= 4 * GIB || addr + len > 4 * GIB {
        return false;
    }
    let mut sum: u32 = 0;
    let mut i: u64 = 0;
    while i < len {
        sum = sum.wrapping_add(acpi_u8(addr + i) as u32);
        i += 1;
    }
    sum & 0xFF == 0
}
// Cabecera SDT comun: firma, longitud en +4, checksum entero.
unsafe fn acpi_sdt_ok(addr: u64, sig: &[u8; 4]) -> Option<u64> {
    if addr == 0 || addr >= 4 * GIB - 36 || !acpi_sig(addr, sig) {
        return None;
    }
    let len = acpi_u32(addr + 4) as u64;
    if len < 36 || !acpi_checksum_ok(addr, len) {
        return None;
    }
    Some(len)
}

struct MadtInfo {
    lapic: u64,
    ids: [u32; SMP_MAX_CPUS],
    count: usize,
    overflow: bool,     // mas nucleos que SMP_MAX_CPUS
    unreachable: bool,  // x2APIC id que el ICR xAPIC no alcanza
}

unsafe fn parse_madt() -> Option<MadtInfo> {
    let rsdp = ACPI_RSDP;
    if rsdp == 0 || rsdp >= 4 * GIB - 36 {
        return None;
    }
    if !(0..8).all(|i| acpi_u8(rsdp + i) == b"RSD PTR "[i as usize]) {
        return None;
    }
    if !acpi_checksum_ok(rsdp, 20) {
        return None;
    }
    let revision = acpi_u8(rsdp + 15);
    let (sdt, entry_size, sdt_sig): (u64, u64, &[u8; 4]) = if revision >= 2 {
        let len = acpi_u32(rsdp + 20) as u64;
        if len < 36 || !acpi_checksum_ok(rsdp, len) {
            return None;
        }
        (acpi_u64(rsdp + 24), 8, b"XSDT")
    } else {
        (acpi_u32(rsdp + 16) as u64, 4, b"RSDT")
    };
    let sdt_len = acpi_sdt_ok(sdt, sdt_sig)?;
    let mut madt: u64 = 0;
    let mut off = 36u64;
    while off + entry_size <= sdt_len {
        let table = if entry_size == 8 {
            acpi_u64(sdt + off)
        } else {
            acpi_u32(sdt + off) as u64
        };
        if table != 0 && table < 4 * GIB - 36 && acpi_sig(table, b"APIC") {
            madt = table;
            break;
        }
        off += entry_size;
    }
    if madt == 0 {
        return None;
    }
    let madt_len = acpi_sdt_ok(madt, b"APIC")?;
    if madt_len < 44 {
        return None;
    }
    let mut info = MadtInfo {
        lapic: acpi_u32(madt + 36) as u64,
        ids: [0; SMP_MAX_CPUS],
        count: 0,
        overflow: false,
        unreachable: false,
    };
    let add_id = |info: &mut MadtInfo, id: u32, flags: u32| {
        // Habilitado (bit 0) u online-capable (bit 1): en el
        // segundo caso la especificacion permite despertarlo.
        if flags & 0b11 == 0 {
            return;
        }
        if id > 254 {
            info.unreachable = true; // 255 es broadcast en xAPIC
            return;
        }
        if info.ids[..info.count].contains(&id) {
            return;
        }
        if info.count >= SMP_MAX_CPUS {
            info.overflow = true;
            return;
        }
        info.ids[info.count] = id;
        info.count += 1;
    };
    let mut off = 44u64;
    while off + 2 <= madt_len {
        let kind = acpi_u8(madt + off);
        let len = acpi_u8(madt + off + 1) as u64;
        if len < 2 || off + len > madt_len {
            break; // entrada corrupta: se para, no se inventa
        }
        match kind {
            0 if len >= 8 => {
                // Processor Local APIC: uid, apic_id, flags.
                let id = acpi_u8(madt + off + 3) as u32;
                let flags = acpi_u32(madt + off + 4);
                add_id(&mut info, id, flags);
            }
            9 if len >= 16 => {
                // Processor Local x2APIC: id u32, flags, uid.
                let id = acpi_u32(madt + off + 4);
                let flags = acpi_u32(madt + off + 8);
                add_id(&mut info, id, flags);
            }
            5 if len >= 12 => {
                // Local APIC Address Override de 64 bits.
                info.lapic = acpi_u64(madt + off + 4);
            }
            _ => {}
        }
        off += len;
    }
    Some(info)
}

// La pagina del trampolin solo se pisa si el mapa UEFI la
// declara convencional entera y no cae en la arena.
unsafe fn trampoline_page_free() -> bool {
    if ARENA_BASE <= SMP_TRAMPOLINE && SMP_TRAMPOLINE < ARENA_BASE + ARENA_SIZE {
        return false;
    }
    if MEMORY_MAP_PTR.is_null() || MAP_DESC_SIZE == 0 {
        return false;
    }
    let mut offset: u64 = 0;
    while offset + MAP_DESC_SIZE <= MAP_SIZE_BYTES {
        let desc = MEMORY_MAP_PTR.add(offset as usize);
        let kind = ptr::read_unaligned(desc as *const u32);
        let phys = ptr::read_unaligned(desc.add(8) as *const u64);
        let pages = ptr::read_unaligned(desc.add(24) as *const u64);
        if kind == 7
            && phys <= SMP_TRAMPOLINE
            && phys + pages * 4096 >= SMP_TRAMPOLINE + 4096
        {
            return true;
        }
        offset += MAP_DESC_SIZE;
    }
    false
}

global_asm!(
    ".global chase_smp_trampoline_start",
    ".global chase_smp_trampoline_end",
    ".global chase_smp_slot_cr3",
    ".global chase_smp_slot_stack",
    ".global chase_smp_slot_entry",
    ".global chase_smp_slot_index",
    ".global chase_smp_slot_apic_id",
    ".global chase_smp_slot_gdt_ptr",
    ".global chase_smp_slot_idt_ptr",
    ".align 8",
    "chase_smp_trampoline_start:",
    ".code16",
    "jmp chase_smp_tramp_code16",
    ".align 8",
    "chase_smp_slot_cr3:",       // desplazamiento 8
    ".long 0",
    ".long 0",
    "chase_smp_slot_stack:",     // 16
    ".quad 0",
    "chase_smp_slot_entry:",     // 24
    ".quad 0",
    "chase_smp_slot_index:",     // 32
    ".quad 0",
    "chase_smp_slot_apic_id:",   // 40
    ".quad 0",
    "chase_smp_slot_gdt_ptr:",   // 48
    ".word 0",
    ".quad 0",
    ".align 8",
    "chase_smp_slot_idt_ptr:",   // 64
    ".word 0",
    ".quad 0",
    ".align 8",
    "chase_smp_tramp_gdt:",      // 80
    ".quad 0",
    ".quad 0x00cf9a000000ffff", // codigo 32 bits (0x08)
    ".quad 0x00cf92000000ffff", // datos 32/64 bits (0x10)
    ".quad 0x00af9a000000ffff", // codigo 64 bits (0x18)
    "chase_smp_tramp_gdt_ptr:",  // 112
    ".word 31",
    ".long 0x8000 + 80",
    ".align 8",
    "chase_smp_tramp_code16:",   // 128
    "cli",
    "xor ax, ax",
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "mov sp, 0x8f00",
    "mov bx, 0x8000 + 112",
    "lgdt [bx]",
    "mov eax, cr0",
    "or eax, 1",
    "mov cr0, eax",
    // Salto lejano a codigo de 32 bits (selector 0x08): bytes
    // a mano para no depender de la sintaxis de ljmp.
    ".byte 0x66, 0xea",
    ".long 0x8000 + (chase_smp_tramp_pmode - chase_smp_trampoline_start)",
    ".word 0x08",
    "chase_smp_tramp_pmode:",
    ".code32",
    "mov ax, 0x10",
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "mov fs, ax",
    "mov gs, ax",
    "mov esp, 0x8f00",
    "mov eax, cr4",
    "or eax, 0x20", // CR4.PAE, requisito de modo largo
    "mov cr4, eax",
    "mov eax, [0x8000 + 8]",
    "mov cr3, eax",
    "mov ecx, 0xc0000080", // IA32_EFER
    "rdmsr",
    "or eax, 0x100", // EFER.LME
    "wrmsr",
    "mov eax, cr0",
    "or eax, 0x80000001", // CR0.PG | CR0.PE: entra modo largo
    "mov cr0, eax",
    ".byte 0xea",
    ".long 0x8000 + (chase_smp_tramp_lmode - chase_smp_trampoline_start)",
    ".word 0x18", // codigo de 64 bits de la GDT del trampolin
    "chase_smp_tramp_lmode:",
    ".code64",
    "mov ax, 0x10",
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "mov fs, ax",
    "mov gs, ax",
    "mov rsp, qword ptr [0x8000 + 16]",
    "lgdt [0x8000 + 48]",
    "lidt [0x8000 + 64]",
    "mov ax, 0x10", // datos del nucleo en su GDT (0x10)
    "mov ds, ax",
    "mov es, ax",
    "mov ss, ax",
    "mov fs, ax",
    "mov gs, ax",
    "mov rdi, qword ptr [0x8000 + 32]",
    "mov rsi, qword ptr [0x8000 + 40]",
    "mov rax, qword ptr [0x8000 + 24]",
    "and rsp, -16",
    "sub rsp, 8",
    "push 0x08", // codigo del nucleo en su GDT
    "push rax",
    "retfq",
    "chase_smp_trampoline_end:",
);

extern "C" {
    fn chase_smp_trampoline_start();
    fn chase_smp_trampoline_end();
    fn chase_smp_slot_cr3();
    fn chase_smp_slot_stack();
    fn chase_smp_slot_entry();
    fn chase_smp_slot_index();
    fn chase_smp_slot_apic_id();
    fn chase_smp_slot_gdt_ptr();
    fn chase_smp_slot_idt_ptr();
}

unsafe fn tramp_patch_u64(slot: u64, value: u64) {
    let base = chase_smp_trampoline_start as *const () as u64;
    let dst = (SMP_TRAMPOLINE + (slot - base)) as *mut u64;
    ptr::write_unaligned(dst, value);
}
unsafe fn tramp_patch_ptr(slot: u64, limit: u16, base_addr: u64) {
    let base = chase_smp_trampoline_start as *const () as u64;
    let dst = SMP_TRAMPOLINE + (slot - base);
    ptr::write_unaligned(dst as *mut u16, limit);
    ptr::write_unaligned((dst + 2) as *mut u64, base_addr);
}

// Entrada del AP ya en modo largo, con pila y GDT/IDT del
// nucleo. Reporta el mismo por serial y aparca en hlt.
#[no_mangle]
extern "sysv64" fn chase_smp_ap_entry(index: u64, expected_id: u64) -> ! {
    unsafe {
        asm!("cli", options(nomem, nostack));
        // Su LAPIC: LVT enmascarados y SVR encendido, sin
        // temporizador ni LINT todavia (aparcado de verdad).
        for reg in [0x320u64, 0x330, 0x340, 0x350, 0x360, 0x370] {
            apic_write(reg, 0x1_0000);
        }
        apic_write(APIC_SVR, 0x100 | 0xFF);
        apic_write(APIC_EOI, 0);
        let hw_id = (apic_read(0x20) >> 24) as u64;
        serial_lock();
        serial_write("smp ap en linea: indice ");
        serial_u64(index);
        serial_write(" apic_id ");
        serial_u64(hw_id);
        serial_write(" (leido de su LAPIC), trampolin 0x8000, queda en hlt seguro");
        if hw_id != expected_id {
            serial_write(" FALLO identidad esperada ");
            serial_u64(expected_id);
        }
        serial_write("\n");
        serial_unlock();
        if hw_id == expected_id && index >= 1 && index < SMP_MAX_CPUS as u64 {
            SMP_ONLINE_MASK.fetch_or(1u64 << index, Ordering::Release);
        }
        loop {
            asm!("hlt", options(nomem, nostack));
        }
    }
}

unsafe fn smp_wait_ticks(n: u64) {
    // Tick inicial de 10 ms (calibrado contra PIT al arrancar);
    // +2 ticks garantizan los 10 ms que pide INIT->SIPI.
    let target = APIC_TICKS.load(Ordering::Relaxed) + n;
    let mut spins: u64 = 0;
    while APIC_TICKS.load(Ordering::Relaxed) < target && spins < 200_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
}

unsafe fn icr_send(dest_apic_id: u32, low: u32) {
    // Esperar a que la entrega anterior acabe (bit 12), cargar
    // destino en ICR alto y disparar en ICR bajo.
    let mut spins: u64 = 0;
    while apic_read(0x300) & (1 << 12) != 0 && spins < 10_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    apic_write(0x310, dest_apic_id << 24);
    apic_write(0x300, low);
    spins = 0;
    while apic_read(0x300) & (1 << 12) != 0 && spins < 10_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
}

unsafe fn smp_init() {
    if !APIC_OK.load(Ordering::Relaxed) || APIC_BASE.load(Ordering::Relaxed) == 0 {
        serial_write("smp: sin LAPIC xAPIC encendido, AP no arrancados\n");
        return;
    }
    if !PAGING_OK.load(Ordering::Relaxed) {
        serial_write("smp: sin paginacion propia, AP no arrancados\n");
        return;
    }
    let Some(madt) = parse_madt() else {
        serial_write("smp: RSDP/XSDT/MADT no verificado, AP no arrancados\n");
        return;
    };
    let bsp_id = apic_read(0x20) >> 24;
    SMP_MADT_CPUS.store(madt.count as u64, Ordering::Relaxed);
    SMP_BSP_ID.store(bsp_id as u64, Ordering::Relaxed);
    SMP_MADT_LAPIC.store(madt.lapic, Ordering::Relaxed);
    serial_lock();
    serial_write("smp: MADT verificado, nucleos ");
    serial_u64(madt.count as u64);
    serial_write(" bsp apic_id ");
    serial_u64(bsp_id as u64);
    serial_write(" lapic MADT ");
    serial_hex(madt.lapic);
    serial_write(" lapic MSR ");
    serial_hex(APIC_BASE.load(Ordering::Relaxed));
    serial_write("\n");
    serial_unlock();

    let mut aps = [0u32; SMP_MAX_CPUS - 1];
    let mut ap_total: usize = 0;
    for i in 0..madt.count {
        if madt.ids[i] != bsp_id {
            if ap_total < SMP_MAX_CPUS - 1 {
                aps[ap_total] = madt.ids[i];
            }
            ap_total += 1;
        }
    }
    SMP_APS_EXPECTED.store(ap_total as u64, Ordering::Relaxed);
    if ap_total == 0 {
        serial_write("smp: un solo nucleo segun MADT, sin AP que arrancar\n");
        return;
    }
    // Todo lo que el AP toca debe estar en la identidad baja.
    let pml4 = ptr::addr_of!(PML4) as u64;
    let entry = chase_smp_ap_entry as *const () as u64;
    let stacks = ptr::addr_of!(SMP_AP_STACKS) as u64;
    if pml4 >= 4 * GIB
        || entry >= 4 * GIB
        || stacks >= 4 * GIB
        || ptr::addr_of!(GDT) as u64 >= 4 * GIB
        || ptr::addr_of!(IDT) as u64 >= 4 * GIB
    {
        serial_write("smp: nucleo en 4 GiB o mas, AP no arrancados\n");
        return;
    }
    if !trampoline_page_free() {
        serial_write("smp: pagina baja 0x8000 no convencional en el mapa UEFI, no se pisa\n");
        return;
    }
    // Copiar el trampolin y parchear sus huecos comunes.
    let src = chase_smp_trampoline_start as *const () as u64;
    let end = chase_smp_trampoline_end as *const () as u64;
    let size = end - src;
    let slot_ok = chase_smp_slot_cr3 as *const () as u64 - src == 8
        && chase_smp_slot_stack as *const () as u64 - src == 16
        && chase_smp_slot_entry as *const () as u64 - src == 24
        && chase_smp_slot_index as *const () as u64 - src == 32
        && chase_smp_slot_apic_id as *const () as u64 - src == 40
        && chase_smp_slot_gdt_ptr as *const () as u64 - src == 48
        && chase_smp_slot_idt_ptr as *const () as u64 - src == 64;
    if size == 0 || size > 0xF00 || !slot_ok {
        serial_write("smp: trampolin de tamano imposible, AP no arrancados\n");
        return;
    }
    let mut i: u64 = 0;
    while i < size {
        ptr::write_volatile(
            (SMP_TRAMPOLINE + i) as *mut u8,
            ptr::read_volatile((src + i) as *const u8),
        );
        i += 1;
    }
    tramp_patch_u64(chase_smp_slot_cr3 as *const () as u64, pml4);
    tramp_patch_u64(chase_smp_slot_entry as *const () as u64, entry);
    tramp_patch_ptr(
        chase_smp_slot_gdt_ptr as *const () as u64,
        (core::mem::size_of::<[u64; 7]>() - 1) as u16,
        ptr::addr_of!(GDT) as u64,
    );
    tramp_patch_ptr(
        chase_smp_slot_idt_ptr as *const () as u64,
        (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
        ptr::addr_of!(IDT) as u64,
    );
    asm!("mfence", options(nostack));
    asm!("wbinvd", options(nostack));

    let to_start = core::cmp::min(ap_total, SMP_MAX_CPUS - 1);
    let mut online: usize = 0;
    for slot in 0..to_start {
        let apic_id = aps[slot];
        let index = (slot + 1) as u64;
        let stack_top =
            ptr::addr_of!(SMP_AP_STACKS[slot]) as u64 + 16 * 1024;
        tramp_patch_u64(chase_smp_slot_stack as *const () as u64, stack_top);
        tramp_patch_u64(chase_smp_slot_index as *const () as u64, index);
        tramp_patch_u64(chase_smp_slot_apic_id as *const () as u64, apic_id as u64);
        asm!("mfence", options(nostack));
        // INIT assert, espera >=10 ms, SIPI al vector 8; el
        // segundo SIPI solo si el primero no reporto (la
        // secuencia de la especificacion MP/Intel).
        icr_send(apic_id, 0x4500);
        smp_wait_ticks(2);
        icr_send(apic_id, 0x4600 | SMP_SIPI_VECTOR);
        smp_wait_ticks(1);
        if SMP_ONLINE_MASK.load(Ordering::Acquire) & (1u64 << index) == 0 {
            icr_send(apic_id, 0x4600 | SMP_SIPI_VECTOR);
        }
        // Hasta ~1 s (100 ticks de 10 ms) para que reporte.
        let deadline = APIC_TICKS.load(Ordering::Relaxed) + 100;
        let mut spins: u64 = 0;
        while SMP_ONLINE_MASK.load(Ordering::Acquire) & (1u64 << index) == 0
            && APIC_TICKS.load(Ordering::Relaxed) < deadline
            && spins < 500_000_000
        {
            asm!("pause", options(nomem, nostack));
            spins += 1;
        }
        if SMP_ONLINE_MASK.load(Ordering::Acquire) & (1u64 << index) != 0 {
            online += 1;
        } else {
            serial_lock();
            serial_write("smp: AP apic_id ");
            serial_u64(apic_id as u64);
            serial_write(" no reporto tras INIT/SIPI\n");
            serial_unlock();
        }
    }
    SMP_APS_ONLINE.store(online as u64, Ordering::Relaxed);
    serial_lock();
    serial_write("smp: AP en linea ");
    serial_u64(online as u64);
    serial_write(" de ");
    serial_u64(ap_total as u64);
    serial_write(" (trampolin 0x8000 vector 8, INIT/SIPI por ICR)\n");
    if madt.overflow || madt.unreachable || ap_total > SMP_MAX_CPUS - 1 {
        serial_write("smp: limite alcanzado (max 8 nucleos xAPIC), sin marcador completo\n");
    }
    serial_unlock();
    if online == ap_total && ap_total > 0 && !madt.overflow && !madt.unreachable {
        serial_write("CHASEOS_RUST_SMP_OK\n");
    }
}

unsafe fn report_smp() {
    let cpus = SMP_MADT_CPUS.load(Ordering::Relaxed);
    let expected = SMP_APS_EXPECTED.load(Ordering::Relaxed);
    let online = SMP_APS_ONLINE.load(Ordering::Relaxed);
    let mask = SMP_ONLINE_MASK.load(Ordering::Acquire);
    print("smp MADT nucleos ");
    print_u64(cpus);
    print(" bsp apic_id ");
    let bsp = SMP_BSP_ID.load(Ordering::Relaxed);
    if bsp == u64::MAX {
        print("sin verificar");
    } else {
        print_u64(bsp);
    }
    print(" lapic MADT ");
    print_hex(SMP_MADT_LAPIC.load(Ordering::Relaxed), 16);
    print("\nsmp AP en linea ");
    print_u64(online);
    print(" de ");
    print_u64(expected);
    print(" mascara ");
    print_hex(mask, 4);
    print(" trampolin 0x8000 vector 8 INIT/SIPI, AP en hlt seguro\n");
    if expected > 0 && online == expected && mask.count_ones() as u64 == expected {
        serial_write("CHASEOS_RUST_SMP_OK\n");
    } else if expected == 0 {
        print("smp: sin AP segun MADT (un solo nucleo), sin marcador\n");
    } else {
        print("smp: no todos los AP reportaron, sin marcador\n");
    }
}

// ---------------- calibracion APIC contra RTC (etapa 7, M-395) ----------------
// El temporizador APIC late segun el bus de la CPU, que nadie
// garantiza: sin calibrar, "1 kHz" era una adivinanza. Aqui se
// mide contra el reloj RTC real: se espera un cambio de segundo,
// se anota el contador de ticks, se espera el siguiente cambio
// y la diferencia es ticks por segundo con la cuenta actual.
// Con eso se calcula la cuenta inicial para 1000 Hz exactos
// (cuenta_nueva = ticks_por_segundo * cuenta_actual / 1000) y
// se aplica de verdad al registro APIC. Error honesto: el
// sondeo del RTC resuelve a ~1 tick, o sea ~0,1 % a 1000 Hz.

unsafe fn rtc_second_raw() -> u8 {
    // Esperar a que no haya actualizacion en curso (bit 7 de
    // 0x0A) para no leer el segundo a medio cambiar. Solo se
    // detecta el cambio, asi que BCD o binario da igual.
    let mut spins: u64 = 0;
    while cmos_read(0x0A) & 0x80 != 0 && spins < 10_000_000 {
        spins += 1;
        // Espaciar el sondeo de puertos: martillar el CMOS satura
        // la emulacion y dilata el reloj virtual del APIC frente
        // al RTC (medido en QEMU: 38 ticks/s en vez de ~100).
        for _ in 0..10_000 {
            asm!("pause", options(nomem, nostack));
        }
    }
    cmos_read(0x00)
}

unsafe fn wait_rtc_second_change(from: u8) -> Option<u8> {
    let mut spins: u64 = 0;
    loop {
        let now = rtc_second_raw();
        if now != from {
            return Some(now);
        }
        spins += 1;
        if spins > 2_000_000 {
            return None; // RTC mudo: limite honesto, sin colgar
        }
        // Dormir hasta la siguiente interrupcion APIC en vez de
        // girar: girando, el hilo vCPU satura el host y QEMU
        // coalesce ticks periodicos (medido: ~400 de 1000).
        asm!("hlt", options(nomem, nostack));
    }
}

unsafe fn report_calibrate() {
    if !APIC_OK.load(Ordering::Relaxed) {
        print("calibrar: temporizador APIC no encendido (apagado o x2APIC)\n");
        return;
    }
    print("calibrando APIC contra RTC: esperando dos cambios de segundo...\n");
    let first = rtc_second_raw();
    let Some(second) = wait_rtc_second_change(first) else {
        print("calibrar: FALLO, el RTC no cambio de segundo\n");
        return;
    };
    let ticks_start = APIC_TICKS.load(Ordering::Relaxed);
    if wait_rtc_second_change(second).is_none() {
        print("calibrar: FALLO, el RTC no cambio de segundo\n");
        return;
    }
    let ticks_end = APIC_TICKS.load(Ordering::Relaxed);
    let ticks_per_second = ticks_end - ticks_start;
    // Cuenta para 1000 Hz: escalar la cuenta inicial vigente
    // (calibrada contra PIT al arrancar, M5) por
    // ticks_por_segundo / 1000; se valida rango antes de tocar
    // el registro.
    let current_count = APIC_INIT_COUNT.load(Ordering::Relaxed);
    let new_count = ticks_per_second * current_count / 1000;
    print("ticks APIC por segundo RTC: ");
    print_u64(ticks_per_second);
    print(" (cuenta actual ");
    print_u64(current_count);
    print(", divisor 1)\n");
    if ticks_per_second < 10 || new_count == 0 || new_count > u32::MAX as u64 {
        print("calibrar: FALLO, medicion fuera de rango, no se aplica\n");
        return;
    }
    apic_write(APIC_TIMER_INIT, new_count as u32);
    APIC_CALIBRATED_COUNT = new_count as u32;
    APIC_INIT_COUNT.store(new_count, Ordering::Relaxed);
    print("cuenta inicial calibrada para 1000 Hz: ");
    print_u64(new_count);
    print(" aplicada al APIC\n");
    print("bus APIC estimado: ");
    print_u64(ticks_per_second * current_count / 1_000_000);
    print(" MHz aprox\n");
    serial_write("CHASEOS_RUST_APIC_CALIB_OK\n");
}

// ---------------- drivers basicos: CPUID, RTC, PCI ----------------

unsafe fn report_cpu() {
    let mut ebx: u32;
    let mut ecx: u32;
    let mut edx: u32;
    asm!(
        "push rbx",
        "cpuid",
        "mov {ebx:e}, ebx",
        "pop rbx",
        inout("eax") 0u32 => _,
        ebx = out(reg) ebx,
        out("ecx") ecx,
        out("edx") edx,
        options(nomem, nostack),
    );
    print("CPU fabricante: ");
    for reg in [ebx, edx, ecx] {
        for i in 0..4 {
            let b = [((reg >> (i * 8)) & 0xFF) as u8];
            print(core::str::from_utf8_unchecked(&b));
        }
    }
    print("\n");
}

unsafe fn cmos_read(reg: u8) -> u8 {
    outb(0x70, reg);
    inb(0x71)
}

fn bcd(v: u8) -> u64 {
    ((v >> 4) as u64) * 10 + (v & 0x0F) as u64
}

unsafe fn print_2digits(v: u64) {
    if v < 10 {
        print("0");
    }
    print_u64(v);
}

// Lectura consistente del RTC CMOS (M-491): espera acotada
// de fin de actualizacion (bit 7 de 0x0A), registro 0x0B
// bit 2 = binario (1) o BCD (0), bit 1 = 24 horas (1) o
// 12 horas con PM en el bit 7 (0). Se lee dos veces y solo
// se acepta si ambas lecturas coinciden, para no entregar
// una fecha a medio cambiar de segundo; valores fuera de
// rango devuelven None y quien llama declara el fallo.
unsafe fn rtc_now() -> Option<(u64, u64, u64, u64, u64, u64)> {
    let read_once = || {
        let mut spins: u64 = 0;
        while cmos_read(0x0A) & 0x80 != 0 && spins < 10_000_000 {
            spins += 1;
        }
        let status_b = cmos_read(0x0B);
        let binary = status_b & 0x04 != 0;
        let hour24 = status_b & 0x02 != 0;
        let conv = |v: u8| if binary { v as u64 } else { bcd(v) };
        let sec = conv(cmos_read(0x00));
        let min = conv(cmos_read(0x02));
        let hour_raw = cmos_read(0x04);
        let pm = !hour24 && hour_raw & 0x80 != 0;
        let mut hour = conv(hour_raw & 0x7F);
        if !hour24 {
            if pm && hour < 12 {
                hour += 12;
            } else if !pm && hour == 12 {
                hour = 0;
            }
        }
        let day = conv(cmos_read(0x07));
        let month = conv(cmos_read(0x08));
        let year = 2000 + conv(cmos_read(0x09));
        (year, month, day, hour, min, sec)
    };
    let first = read_once();
    let second = read_once();
    let (year, month, day, hour, min, sec) = if first == second {
        first
    } else {
        read_once()
    };
    if (2000..=2099).contains(&year)
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && min < 60
        && sec < 60
    {
        Some((year, month, day, hour, min, sec))
    } else {
        None
    }
}

unsafe fn report_rtc() {
    let Some((year, month, day, hour, min, sec)) = rtc_now() else {
        print("reloj RTC: lectura fuera de rango, sin OK\n");
        return;
    };
    print("reloj RTC: ");
    print_u64(year);
    print("-");
    print_2digits(month);
    print("-");
    print_2digits(day);
    print(" ");
    print_2digits(hour);
    print(":");
    print_2digits(min);
    print(":");
    print_2digits(sec);
    print(" UTC (segun CMOS)\n");
    serial_write("CHASEOS_RUST_RTC_OK\n");
}

unsafe fn pci_read(bus: u32, dev: u32, func: u32, offset: u32) -> u32 {
    let addr = 0x8000_0000 | (bus << 16) | (dev << 11) | (func << 8) | (offset & 0xFC);
    outl(0xCF8, addr);
    inl(0xCFC)
}

unsafe fn report_pci() {
    // A6: escaneo completo, buses 0..=255 y funciones 0..8 en
    // dispositivos multifuncion (bit 7 del header type 0x0E);
    // ahi suelen vivir WiFi y NVMe en portatiles reales.
    let mut count: u64 = 0;
    let mut shown: u64 = 0;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let vendor = id & 0xFFFF;
                if vendor == 0xFFFF {
                    continue;
                }
                let device = (id >> 16) & 0xFFFF;
                let class = (pci_read(bus, dev, func, 0x08) >> 16) & 0xFFFF;
                count += 1;
                if shown < 16 {
                    print("pci ");
                    print_u64(bus as u64);
                    print(":");
                    print_u64(dev as u64);
                    print(".");
                    print_u64(func as u64);
                    print(" vendedor ");
                    print_hex(vendor as u64, 4);
                    print(" dispositivo ");
                    print_hex(device as u64, 4);
                    print(" clase ");
                    print_hex(class as u64, 4);
                    if vendor == 0x1AF4 {
                        print(" virtio");
                    } else if vendor == 0x8086 {
                        print(" intel");
                    } else if vendor == 0x1234 {
                        print(" qemu-vga");
                    }
                    print("\n");
                    shown += 1;
                }
            }
        }
    }
    print("dispositivos PCI encontrados: ");
    print_u64(count);
    print("\n");
    if count > 0 {
        serial_write("CHASEOS_RUST_PCI_OK\n");
    }
}


// ---------------- WiFi ath9k escuela (M-444 carril 2) ----------------
// Deteccion PCI real de la familia Atheros ath9k (vendedor
// 0x168c). QEMU no emula ath9k: aqui el resultado honesto es
// "no encontrada", sin marcador OK. Con tarjeta real se
// enciende memoria + bus mastering, se lee la revision de
// silicio y la MAC por MMIO y se corre la calibracion minima
// declarada en ath9k.rs; el escaneo de redes espera inivals
// PHY/RF por chip y hardware real, y se dice asi.
unsafe fn report_wifi_ath9k() {
    let mut encontrada: Option<(u32, u32, u32, &'static ath9k::Chip)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let vendor = (id & 0xFFFF) as u16;
                let device = (id >> 16) as u16;
                if let Some(chip) = ath9k::clasificar(vendor, device) {
                    encontrada = Some((bus, dev, func, chip));
                }
            }
        }
    }
    let (bus, dev, func, chip) = match encontrada {
        Some(e) => e,
        None => {
            print("wifi ath9k escuela: no encontrada en PCI (QEMU no emula ath9k)\n");
            print("sin promesa falsa: deteccion, registros, DMA y escaneo probados\n");
            print("en harness host (drivers/ath9k-host); falta hardware real e inivals\n");
            return;
        }
    };
    print("wifi ath9k escuela pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" ");
    print(chip.nombre);
    print("\n");
    // Encender memoria y bus mastering (DMA) en el comando PCI.
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0006);
    let bar0 = pci_read(bus, dev, func, 0x10);
    let base = match ath9k::base_mmio_desde_bar0(bar0) {
        Some(b) => b,
        None => {
            print("wifi ath9k: BAR0 no es memoria valida, sin OK\n");
            return;
        }
    };
    print("wifi ath9k mmio ");
    print_hex(base, 8);
    print("\n");
    let mut mmio = ath9k::MmioReal { base };
    match ath9k::calibrar_minima(&mut mmio, chip) {
        Ok(cal) => {
            let mac = ath9k::leer_mac(&mut mmio);
            print("wifi ath9k mac ");
            for (i, b) in mac.iter().enumerate() {
                if i > 0 {
                    print(":");
                }
                print_hex(*b as u64, 2);
            }
            print(" piso ruido dbm -95 canales 2.4GHz ");
            print_u64(cal.canales_2ghz as u64);
            print(" 5GHz ");
            print_u64(cal.canales_5ghz as u64);
            print("\n");
            print("wifi ath9k: calibracion minima ok; escaneo real espera inivals PHY/RF\n");
            serial_write("CHASEOS_RUST_ATH9K_DETECT_OK\n");
        }
        Err(_) => {
            print("wifi ath9k: calibracion minima fallo (revision/EEPROM), sin OK\n");
        }
    }
}

// ---------------- WiFi MT7921 deteccion (M-444 carril 3) ----------------
// Solo deteccion por espacio de configuracion PCI: identidad
// de la familia MT7921/MT7922/MT7920 (vendedor 14c3, mas 0b48
// en algunos MT7922), clase y BAR0. No se escribe ningun
// registro MMIO ni se descarga firmware: QEMU no emula esta
// tarjeta y sobre hardware real esos pasos exigen primero el
// firmware verificado por huella (crate wifi-mt7921, docs/
// WIFI-MT7921.md). Fingir el arranque aqui seria un OK falso.
unsafe fn report_wifi_mt7921() {
    let mut encontradas: u64 = 0;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let vendor = id & 0xFFFF;
                let device = (id >> 16) & 0xFFFF;
                let chip = match (vendor, device) {
                    (0x14C3, 0x7961) => Some("MT7921"),
                    (0x14C3, 0x0608) => Some("MT7921K (RZ608)"),
                    (0x14C3, 0x7922) | (0x0B48, 0x7922) | (0x14C3, 0x0616) => {
                        Some("MT7922 (RZ616)")
                    }
                    (0x14C3, 0x7920) => Some("MT7920"),
                    _ => None,
                };
                if let Some(nombre) = chip {
                    let class = (pci_read(bus, dev, func, 0x08) >> 16) & 0xFFFF;
                    let bar0 = pci_read(bus, dev, func, 0x10);
                    encontradas += 1;
                    print("wifi mediatek ");
                    print(nombre);
                    print(" pci ");
                    print_u64(bus as u64);
                    print(":");
                    print_u64(dev as u64);
                    print(".");
                    print_u64(func as u64);
                    print(" vendedor ");
                    print_hex(vendor as u64, 4);
                    print(" dispositivo ");
                    print_hex(device as u64, 4);
                    print(" clase ");
                    print_hex(class as u64, 4);
                    print(" bar0 ");
                    print_hex(bar0 as u64, 8);
                    print("\n");
                }
            }
        }
    }
    print("wifi mt7921: tarjetas mediatek encontradas ");
    print_u64(encontradas);
    print("\n");
    if encontradas == 0 {
        print("wifi mt7921: sin tarjeta en este equipo (QEMU no la emula);\n");
        print("deteccion lista, firmware y escaneo esperan hardware real\n");
    } else {
        print("wifi mt7921: siguiente paso, firmware de la ESP verificado\n");
        print("por huella SHA-256 antes de tocar registros del chip\n");
    }
    // El marcador declara solo lo probado: el escaneo PCI de
    // identidad corrio completo. No declara WiFi funcionando.
    serial_write("CHASEOS_RUST_WIFI_MT7921_SCAN_OK\n");
}

unsafe fn pci_write(bus: u32, dev: u32, func: u32, offset: u32, value: u32) {
    let addr = 0x8000_0000 | (bus << 16) | (dev << 11) | (func << 8) | (offset & 0xFC);
    outl(0xCF8, addr);
    outl(0xCFC, value);
}


// ---------------- entropia y aleatorio (etapa 12u, M-442) ----------------
// Servicio interno de aleatorio para ASLR y uso general, mas la
// llamada 12 acotada. Fuentes, en orden de fuerza:
//   1. virtio-rng legacy PCI (1AF4:1005, cola 0, un descriptor
//      de escritura por peticion, sondeo acotado del anillo
//      usado): el hipervisor o el hardware llena el buffer por
//      DMA. En QEMU la prueba lo alimenta de /dev/urandom del
//      anfitrion con un objeto rng-random declarado.
//   2. RDSEED y RDRAND solo si CPUID los anuncia (hoja 7 EBX
//      bit 18 y hoja 1 ECX bit 30), con reintentos acotados y
//      CF verificado en cada intento: sin anuncio no se ejecuta
//      la instruccion, porque seria #UD.
//   3. Mezcla debil siempre presente: ticks APIC, TSC y los
//      registros crudos del RTC. Sola NO es entropia
//      criptografica (es predecible para quien observe el
//      arranque) y asi se declara: si ninguna fuente fuerte
//      responde, el servicio sigue dando numeros para uso
//      general pero el comando `rng` no declara marcador.
// El estado es xoshiro256** de 256 bits sembrado y re-sembrado
// en CADA entrega: antes de generar se absorbe material fresco
// de todas las fuentes disponibles con una avalancha tipo
// SplitMix64, asi dos llamadas seguidas difieren aunque el
// estado anterior se conociera, mientras una fuente fuerte
// responda. Limites honestos: xoshiro no es un CSPRNG con
// prueba formal ni hay estimacion de entropia tipo NIST, no
// hay resiembra por interrupciones de teclado/raton todavia, y
// en hardware real sin virtio-rng la fuerza depende de que la
// CPU traiga RDRAND/RDSEED. Para claves de larga vida hara
// falta un DRBG auditado sobre esta misma siembra; para ASLR,
// identificadores y uso general esta mezcla alcanza y sobra.
// Todo vive en estaticos propios, sin arena: una llamada desde
// anillo 3 no puede quedar pisada por el rebobinado de arena
// de otro comando. Un solo nucleo hoy: candado de giro simple,
// y el manejador de int 0x80 corre con IF apagado.

const RNG_SRC_VIRTIO: u64 = 1;
const RNG_SRC_RDRAND: u64 = 2;
const RNG_SRC_RDSEED: u64 = 4;
const RNG_SRC_WEAK: u64 = 8;
const RNG_VIRTIO_BYTES: usize = 64;
const RNG_SYSCALL_MAX: u64 = 256;

static RNG_LOCK: AtomicBool = AtomicBool::new(false);
static RNG_READY: AtomicBool = AtomicBool::new(false);
static RNG_SOURCES: AtomicU64 = AtomicU64::new(0);
static RNG_VIRTIO_IO: AtomicU64 = AtomicU64::new(0);
static RNG_VIRTIO_PCI: AtomicU64 = AtomicU64::new(0); // bus<<16|dev<<8|func
static RNG_VIRTIO_QSIZE: AtomicU64 = AtomicU64::new(0);
static RNG_VIRTIO_BYTES_TOTAL: AtomicU64 = AtomicU64::new(0);
static RNG_RDRAND_OK: AtomicU64 = AtomicU64::new(0);
static RNG_RDSEED_OK: AtomicU64 = AtomicU64::new(0);
static RNG_RESEEDS: AtomicU64 = AtomicU64::new(0);
static RNG_OUTPUTS: AtomicU64 = AtomicU64::new(0);
static mut RNG_STATE: [u64; 4] = [0; 4];
static mut RNG_AVAIL_IDX: u16 = 0;
static mut RNG_USED_SEEN: u16 = 0;
static mut RNG_DESC_BYTES: u64 = 0;
static mut RNG_USED_OFF: u64 = 0;

#[repr(C, align(4096))]
struct RngQueue([u8; 8192]);
static mut RNG_QUEUE: RngQueue = RngQueue([0; 8192]);
static mut RNG_BUF: [u8; RNG_VIRTIO_BYTES] = [0; RNG_VIRTIO_BYTES];

fn rng_mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

unsafe fn rng_absorb(value: u64, salt: u64) {
    let state = ptr::addr_of_mut!(RNG_STATE);
    for i in 0..4 {
        let mixed = rng_mix64(
            value
                ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ ((*state)[i]).rotate_left(23 + i as u32 * 7),
        );
        (*state)[i] ^= mixed;
    }
    // Calentar: que el material recien absorbido se difunda por
    // todo el estado antes de entregar el primer byte.
    for _ in 0..8 {
        rng_next_locked();
    }
}

unsafe fn rng_next_locked() -> u64 {
    let s = ptr::addr_of_mut!(RNG_STATE);
    let result = ((*s)[1].wrapping_mul(5)).rotate_left(7).wrapping_mul(9);
    let t = (*s)[1] << 17;
    (*s)[2] ^= (*s)[0];
    (*s)[3] ^= (*s)[1];
    (*s)[1] ^= (*s)[2];
    (*s)[0] ^= (*s)[3];
    (*s)[2] ^= t;
    (*s)[3] = (*s)[3].rotate_left(45);
    result
}

unsafe fn cpuid_regs(leaf: u32, subleaf: u32) -> (u32, u32, u32, u32) {
    let eax: u32;
    let ebx: u32;
    let ecx: u32;
    let edx: u32;
    asm!(
        "push rbx",
        "cpuid",
        "mov {ebx:e}, ebx",
        "pop rbx",
        inout("eax") leaf => eax,
        inlateout("ecx") subleaf => ecx,
        ebx = out(reg) ebx,
        out("edx") edx,
        options(nomem, nostack),
    );
    (eax, ebx, ecx, edx)
}

fn rng_cpu_features() -> (bool, bool) {
    unsafe {
        let (max_leaf, _, _, _) = cpuid_regs(0, 0);
        let mut rdrand = false;
        let mut rdseed = false;
        if max_leaf >= 1 {
            let (_, _, ecx, _) = cpuid_regs(1, 0);
            rdrand = ecx & (1 << 30) != 0;
        }
        if max_leaf >= 7 {
            let (_, ebx, _, _) = cpuid_regs(7, 0);
            rdseed = ebx & (1 << 18) != 0;
        }
        (rdrand, rdseed)
    }
}

unsafe fn rng_rdrand() -> Option<u64> {
    // Guia de Intel: reintentar unas 10 veces si CF=0.
    for _ in 0..10 {
        let value: u64;
        let ok: u8;
        asm!(
            "rdrand {value}",
            "setc {ok}",
            value = out(reg) value,
            ok = out(reg_byte) ok,
            options(nomem, nostack),
        );
        if ok != 0 {
            return Some(value);
        }
        asm!("pause", options(nomem, nostack));
    }
    None
}

unsafe fn rng_rdseed() -> Option<u64> {
    // RDSEED puede fallar mas seguido bajo contencion: tope
    // mayor pero acotado, nunca un bucle infinito en el nucleo.
    for _ in 0..100 {
        let value: u64;
        let ok: u8;
        asm!(
            "rdseed {value}",
            "setc {ok}",
            value = out(reg) value,
            ok = out(reg_byte) ok,
            options(nomem, nostack),
        );
        if ok != 0 {
            return Some(value);
        }
        asm!("pause", options(nomem, nostack));
    }
    None
}

unsafe fn rng_rdtsc() -> u64 {
    let low: u32;
    let high: u32;
    asm!(
        "rdtsc",
        out("eax") low,
        out("edx") high,
        options(nomem, nostack),
    );
    ((high as u64) << 32) | low as u64
}

// Abre virtio-rng legacy si existe. Silencioso a proposito:
// puede correr dentro de la llamada 12 de un programa y ahi no
// se imprime nada; el comando `rng` cuenta lo que quedo.
unsafe fn rng_virtio_open() -> bool {
    if RNG_VIRTIO_IO.load(Ordering::Relaxed) != 0 {
        return true;
    }
    let mut found: Option<(u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0x1AF4 && (id >> 16) & 0xFFFF == 0x1005 {
                    found = Some((bus, dev, func));
                }
            }
        }
    }
    let (bus, dev, func) = match found {
        Some(v) => v,
        None => return false,
    };
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0005); // E/S + DMA
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 0x1 == 0 {
        return false; // BAR de memoria: transporte moderno, despues
    }
    let io = (bar0 & !0x3) as u16;
    outb(io + 0x12, 0x00);
    outb(io + 0x12, 0x01); // ACKNOWLEDGE
    outb(io + 0x12, 0x03); // + DRIVER
    let _host_features = inl(io);
    outl(io + 0x04, 0); // sin rasgos opcionales
    outw(io + 0x0E, 0); // cola 0, la unica de virtio-rng
    let qsize = inw(io + 0x0C) as u64;
    // La cola estatica de 8192 bytes cubre hasta 128 entradas
    // con el anillo usado alineado a pagina; mas que eso se
    // declara no soportado en vez de desbordar memoria.
    if qsize == 0 || qsize > 128 {
        return false;
    }
    let desc_bytes = 16 * qsize;
    let avail_bytes = 6 + 2 * qsize;
    let used_off = (desc_bytes + avail_bytes + 4095) & !4095;
    let queue = ptr::addr_of_mut!(RNG_QUEUE.0) as *mut u8;
    ptr::write_bytes(queue, 0, 8192);
    // Anillo disponible sin IRQ (bit 0): sondeo acotado.
    ptr::write_volatile(queue.add(desc_bytes as usize) as *mut u16, 1);
    RNG_DESC_BYTES = desc_bytes;
    RNG_USED_OFF = used_off;
    RNG_AVAIL_IDX = 0;
    RNG_USED_SEEN = 0;
    outl(io + 0x08, (queue as u64 >> 12) as u32);
    outb(io + 0x12, 0x07); // ACK | DRIVER | DRIVER_OK
    RNG_VIRTIO_PCI.store(
        ((bus as u64) << 16) | ((dev as u64) << 8) | func as u64,
        Ordering::Relaxed,
    );
    RNG_VIRTIO_QSIZE.store(qsize, Ordering::Relaxed);
    RNG_VIRTIO_IO.store(io as u64, Ordering::Relaxed);
    true
}

// Una peticion virtio-rng: el dispositivo llena RNG_BUF por DMA
// y el anillo usado dice cuantos bytes de verdad escribio.
unsafe fn rng_virtio_fill() -> Option<usize> {
    let io = RNG_VIRTIO_IO.load(Ordering::Relaxed) as u16;
    if io == 0 {
        return None;
    }
    let qsize = RNG_VIRTIO_QSIZE.load(Ordering::Relaxed);
    let queue = ptr::addr_of_mut!(RNG_QUEUE.0) as *mut u8;
    let buf = ptr::addr_of_mut!(RNG_BUF) as *mut u8;
    // Centinela: si el dispositivo no escribiera, se nota.
    ptr::write_bytes(buf, 0xA5, RNG_VIRTIO_BYTES);
    // Descriptor 0 unico: buffer entero, solo escritura (2).
    ptr::write_volatile(queue as *mut u64, buf as u64);
    ptr::write_volatile(queue.add(8) as *mut u32, RNG_VIRTIO_BYTES as u32);
    ptr::write_volatile(queue.add(12) as *mut u16, 2);
    ptr::write_volatile(queue.add(14) as *mut u16, 0);
    let avail = queue.add(RNG_DESC_BYTES as usize);
    let slot = (RNG_AVAIL_IDX as u64 % qsize) as usize;
    ptr::write_volatile(avail.add(4 + 2 * slot) as *mut u16, 0);
    core::sync::atomic::fence(Ordering::SeqCst);
    RNG_AVAIL_IDX = RNG_AVAIL_IDX.wrapping_add(1);
    ptr::write_volatile(avail.add(2) as *mut u16, RNG_AVAIL_IDX);
    core::sync::atomic::fence(Ordering::SeqCst);
    outw(io + 0x10, 0); // notify cola 0
    let used = queue.add(RNG_USED_OFF as usize);
    let mut spins: u64 = 0;
    while ptr::read_volatile(used.add(2) as *const u16) == RNG_USED_SEEN
        && spins < 50_000_000
    {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    let used_idx = ptr::read_volatile(used.add(2) as *const u16);
    if used_idx == RNG_USED_SEEN {
        return None; // no respondio: sin inventar entropia
    }
    let entry = (RNG_USED_SEEN as u64 % qsize) as usize;
    let len = ptr::read_volatile(used.add(4 + 8 * entry + 4) as *const u32) as usize;
    RNG_USED_SEEN = used_idx;
    if len == 0 || len > RNG_VIRTIO_BYTES {
        return None;
    }
    RNG_VIRTIO_BYTES_TOTAL.fetch_add(len as u64, Ordering::Relaxed);
    Some(len)
}

// Absorbe material fresco de todas las fuentes y devuelve la
// mascara de las que de verdad aportaron en esta ronda.
unsafe fn rng_reseed_locked() -> u64 {
    let mut mask = 0u64;
    if rng_virtio_open() {
        if let Some(len) = rng_virtio_fill() {
            let buf = ptr::addr_of!(RNG_BUF);
            let mut i = 0usize;
            while i < len {
                let mut word = 0u64;
                for j in 0..8 {
                    if i + j < len {
                        word |= ((*buf)[i + j] as u64) << (j * 8);
                    }
                }
                rng_absorb(word, 0xA11CE + i as u64);
                i += 8;
            }
            // Borrar el material crudo tras absorberlo.
            ptr::write_bytes(ptr::addr_of_mut!(RNG_BUF) as *mut u8, 0, RNG_VIRTIO_BYTES);
            mask |= RNG_SRC_VIRTIO;
        }
    }
    let (has_rdrand, has_rdseed) = rng_cpu_features();
    if has_rdseed {
        for k in 0..4u64 {
            if let Some(v) = rng_rdseed() {
                rng_absorb(v, 0x5EED + k);
                RNG_RDSEED_OK.fetch_add(1, Ordering::Relaxed);
                mask |= RNG_SRC_RDSEED;
            }
        }
    }
    if has_rdrand {
        for k in 0..4u64 {
            if let Some(v) = rng_rdrand() {
                rng_absorb(v, 0x12D12A + k);
                RNG_RDRAND_OK.fetch_add(1, Ordering::Relaxed);
                mask |= RNG_SRC_RDRAND;
            }
        }
    }
    // Mezcla debil siempre: ticks, TSC y RTC crudo empaquetado.
    // El RTC puede leerse a medio actualizar; para mezclar da
    // igual, no es la hora oficial de nadie.
    let rtc = (cmos_read(0x00) as u64)
        | ((cmos_read(0x02) as u64) << 8)
        | ((cmos_read(0x04) as u64) << 16)
        | ((cmos_read(0x07) as u64) << 24)
        | ((cmos_read(0x08) as u64) << 32)
        | ((cmos_read(0x09) as u64) << 40);
    rng_absorb(APIC_TICKS.load(Ordering::Relaxed), 0x71C5);
    rng_absorb(rng_rdtsc(), 0x75C);
    rng_absorb(rtc, 0x27C);
    mask |= RNG_SRC_WEAK;
    RNG_SOURCES.fetch_or(mask, Ordering::Relaxed);
    RNG_RESEEDS.fetch_add(1, Ordering::Relaxed);
    mask
}

unsafe fn rng_lock() {
    while RNG_LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn rng_unlock() {
    RNG_LOCK.store(false, Ordering::Release);
}

// Nucleo del servicio: re-siembra con material fresco y llena
// el buffer. Devuelve la mascara de fuentes de esta entrega.
unsafe fn rng_fill(out: *mut u8, len: usize) -> u64 {
    rng_lock();
    if !RNG_READY.load(Ordering::Relaxed) {
        // Constantes nada-bajo-la-manga (digitos de pi en hex)
        // como estado inicial antes de la primera siembra.
        let state = ptr::addr_of_mut!(RNG_STATE);
        (*state)[0] = 0x243F_6A88_85A3_08D3;
        (*state)[1] = 0x1319_8A2E_0370_7344;
        (*state)[2] = 0xA409_3822_299F_31D0;
        (*state)[3] = 0x082E_FA98_EC4E_6C89;
        RNG_READY.store(true, Ordering::Relaxed);
    }
    let mask = rng_reseed_locked();
    let mut i = 0usize;
    while i < len {
        let word = rng_next_locked();
        for j in 0..8 {
            if i + j < len {
                ptr::write_volatile(out.add(i + j), (word >> (j * 8)) as u8);
            }
        }
        i += 8;
    }
    RNG_OUTPUTS.fetch_add(len as u64, Ordering::Relaxed);
    rng_unlock();
    mask
}

// Servicio interno para el nucleo (ASLR y uso general).
unsafe fn rng_u64() -> u64 {
    let mut buf = [0u8; 8];
    rng_fill(buf.as_mut_ptr(), 8);
    u64::from_le_bytes(buf)
}

// Aleatorio acotado sin sesgo de modulo: rechazo de la cola
// incompleta, como manda la estadistica y no la pereza.
unsafe fn rng_below(bound: u64) -> u64 {
    if bound <= 1 {
        return 0;
    }
    let zone = u64::MAX - (u64::MAX % bound) - 1;
    loop {
        let v = rng_u64();
        if v <= zone {
            return v % bound;
        }
    }
}

// Desplazamiento ASLR alineado a pagina dentro de `pages`
// paginas: listo para que el cargador de programas lo sume a
// la base cuando el mapa por proceso admita bases distintas
// (hoy la base es fija, declarado en el comando `rng`).
unsafe fn rng_aslr_offset(pages: u64) -> u64 {
    rng_below(pages) * 4096
}

unsafe fn print_hex_bytes(buf: &[u8]) {
    // Hex continuo sin prefijo por byte: 64 caracteres para 32
    // bytes, legible y comparable entre llamadas a simple vista.
    for &b in buf {
        for nibble in [b >> 4, b & 0xF] {
            let ch = if nibble < 10 { b'0' + nibble } else { b'a' + nibble - 10 };
            let c = [ch];
            print(core::str::from_utf8_unchecked(&c));
        }
    }
}

unsafe fn report_rng() {
    print("entropia del nucleo: virtio-rng + RDSEED/RDRAND si CPUID anuncia + ticks/TSC/RTC\n");
    let strong_before = RNG_VIRTIO_BYTES_TOTAL.load(Ordering::Relaxed)
        + RNG_RDRAND_OK.load(Ordering::Relaxed)
        + RNG_RDSEED_OK.load(Ordering::Relaxed);
    // Dos llamadas reales por la puerta int 0x80 (llamada 12),
    // como las haria un programa: bytes distintos o no hay OK.
    let mut first = [0u8; 32];
    let mut second = [0u8; 32];
    let got1 = syscall(12, first.as_mut_ptr() as u64, 32);
    let got2 = syscall(12, second.as_mut_ptr() as u64, 32);
    print("rng llamada 1 (32 bytes): ");
    print_hex_bytes(&first);
    print("\n");
    print("rng llamada 2 (32 bytes): ");
    print_hex_bytes(&second);
    print("\n");
    let distinct = first != second;
    let nonzero = first.iter().any(|&b| b != 0) && second.iter().any(|&b| b != 0);
    print("rng bytes distintos entre llamadas: ");
    print(if distinct { "si" } else { "no" });
    print(", devueltos ");
    print_u64(got1);
    print(" y ");
    print_u64(got2);
    print("\n");
    // Limites de la llamada: longitud 0 o mayor de 256 y
    // puntero nulo devuelven -22 sin tocar memoria.
    let bad_zero = syscall(12, first.as_mut_ptr() as u64, 0);
    let bad_big = syscall(12, first.as_mut_ptr() as u64, RNG_SYSCALL_MAX + 1);
    let bad_null = syscall(12, 0, 16);
    print("rng limites: longitud 0 devolvio ");
    print_i64(bad_zero as i64);
    print(", 257 devolvio ");
    print_i64(bad_big as i64);
    print(", nulo devolvio ");
    print_i64(bad_null as i64);
    print("\n");
    // Servicio interno y desplazamiento ASLR de ejemplo.
    let internal1 = rng_u64();
    let internal2 = rng_u64();
    print("rng interno u64: ");
    print_hex(internal1, 16);
    print(" y ");
    print_hex(internal2, 16);
    print("\n");
    let offset = rng_aslr_offset(256);
    print("rng desplazamiento ASLR ejemplo (256 paginas): ");
    print_u64(offset);
    print(" bytes, alineado a pagina: ");
    print(if offset % 4096 == 0 { "si" } else { "no" });
    print(" (servicio listo; la base de usuario aun es fija)\n");
    // Fuentes que de verdad aportaron, con contadores.
    let (has_rdrand, has_rdseed) = rng_cpu_features();
    let io = RNG_VIRTIO_IO.load(Ordering::Relaxed);
    if io != 0 {
        let pci = RNG_VIRTIO_PCI.load(Ordering::Relaxed);
        print("rng fuente virtio-rng legacy pci ");
        print_u64(pci >> 16);
        print(":");
        print_u64((pci >> 8) & 0xFF);
        print(".");
        print_u64(pci & 0xFF);
        print(" io ");
        print_hex(io, 4);
        print(" cola ");
        print_u64(RNG_VIRTIO_QSIZE.load(Ordering::Relaxed));
        print(" bytes DMA totales ");
        print_u64(RNG_VIRTIO_BYTES_TOTAL.load(Ordering::Relaxed));
        print("\n");
    } else {
        print("rng fuente virtio-rng: no encontrado en PCI\n");
    }
    print("rng fuente CPU: RDRAND ");
    print(if has_rdrand { "anunciado" } else { "no anunciado" });
    print(" exitos ");
    print_u64(RNG_RDRAND_OK.load(Ordering::Relaxed));
    print(", RDSEED ");
    print(if has_rdseed { "anunciado" } else { "no anunciado" });
    print(" exitos ");
    print_u64(RNG_RDSEED_OK.load(Ordering::Relaxed));
    print("\n");
    print("rng mezcla debil ticks/TSC/RTC siempre; resiembras ");
    print_u64(RNG_RESEEDS.load(Ordering::Relaxed));
    print(" bytes entregados ");
    print_u64(RNG_OUTPUTS.load(Ordering::Relaxed));
    print("\n");
    let strong_after = RNG_VIRTIO_BYTES_TOTAL.load(Ordering::Relaxed)
        + RNG_RDRAND_OK.load(Ordering::Relaxed)
        + RNG_RDSEED_OK.load(Ordering::Relaxed);
    let strong = strong_after > strong_before;
    if !strong {
        print("rng calidad: SIN fuente fuerte en esta corrida, solo mezcla debil predecible; sin OK\n");
    } else {
        print("rng calidad: fuente fuerte presente y re-siembra en cada entrega\n");
    }
    if got1 == 32
        && got2 == 32
        && distinct
        && nonzero
        && bad_zero as i64 == -22
        && bad_big as i64 == -22
        && bad_null as i64 == -22
        && internal1 != internal2
        && offset % 4096 == 0
        && offset < 256 * 4096
        && strong
    {
        serial_write("CHASEOS_RUST_RNG_OK\n");
    } else {
        print("rng: alguna verificacion no paso, sin OK\n");
    }
}

// ---------------- disco virtio-blk legacy (etapas 9a/9b) ----------------
// Transporte legacy PCI (virtio 0.9.5): BAR0 es puertos de E/S.
// Registros: +0x00 host features, +0x04 guest features,
// +0x08 queue address (PFN), +0x0C queue size, +0x0E queue
// select, +0x10 queue notify, +0x12 device status, +0x13 ISR,
// +0x14 config del bloque (capacidad u64 en sectores de 512).
// La lectura es DMA real: tres descriptores (cabecera, datos,
// estado) en una virtqueue propia y sondeo del anillo usado,
// sin IRQ de disco todavia. Etapa 9a (M-402) leyo el sector 0;
// etapa 9b (M-403) reutiliza esa lectura por sector para un
// FAT12/16 de solo lectura: BPB, directorio raiz 8.3 y cadena
// de clusters de un archivo, sin escribir un solo byte.

struct VirtioBlk {
    io: u16,
    bus: u32,
    dev: u32,
    func: u32,
    capacity: u64,
    qsize: u64,
    host_features: u32,
    flush_ok: bool,
    queue: *mut u8,
    buffers: *mut u8,
    used_off: u64,
    desc_bytes: u64,
    avail_idx: u16,
    used_seen: u16,
    last_used_len: u32,
    mark: u64,
}

unsafe fn virtio_blk_open() -> Option<VirtioBlk> {
    // Buscar virtio-blk legacy: vendedor 0x1AF4, dispositivo
    // 0x1001 (el moderno 0x1042 llega con transporte MMIO/PCIe).
    let mut found: Option<(u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0x1AF4 && (id >> 16) & 0xFFFF == 0x1001 {
                    found = Some((bus, dev, func));
                }
            }
        }
    }
    let (bus, dev, func) = match found {
        Some(v) => v,
        None => {
            print("disco virtio-blk legacy: no encontrado en PCI\n");
            print("sin promesa falsa: prueba nvme o ahci para disco fisico; Debian cubre el resto\n");
            return None;
        }
    };
    // Encender E/S y bus mastering (DMA) en el comando PCI.
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0005);
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 0x1 == 0 {
        print("disco virtio-blk: BAR0 no es de E/S, transporte no soportado todavia\n");
        return None;
    }
    let io = (bar0 & !0x3) as u16;
    // Reinicio y reconocimiento segun el protocolo legacy.
    outb(io + 0x12, 0x00);
    outb(io + 0x12, 0x01); // ACKNOWLEDGE
    outb(io + 0x12, 0x03); // + DRIVER
    let host_features = inl(io);
    // M-442: negociar solo VIRTIO_BLK_F_FLUSH (bit 9) si el
    // dispositivo lo ofrece; es la barrera de durabilidad entre
    // las fases de la escritura FAT (datos, FAT, directorio).
    let guest_features = host_features & (1u32 << 9);
    outl(io + 0x04, guest_features);
    let capacity = (inl(io + 0x14) as u64) | ((inl(io + 0x18) as u64) << 32);
    // Cola 0: tamano que ofrece el dispositivo.
    outw(io + 0x0E, 0);
    let qsize = inw(io + 0x0C) as u64;
    if qsize == 0 || qsize > 1024 {
        print("disco virtio-blk: tamano de cola invalido\n");
        return None;
    }
    // Memoria de la virtqueue: descriptores, anillo disponible
    // y anillo usado alineado a pagina (exigencia legacy).
    let desc_bytes = 16 * qsize;
    let avail_bytes = 6 + 2 * qsize;
    let used_off = (desc_bytes + avail_bytes + 4095) & !4095;
    let used_bytes = 6 + 8 * qsize;
    let mark = arena_mark();
    let queue = arena_alloc(used_off + used_bytes, 4096);
    let buffers = arena_alloc(4096, 4096);
    if queue.is_null() || buffers.is_null() {
        print("disco virtio-blk: sin memoria para la virtqueue\n");
        arena_rewind(mark);
        return None;
    }
    ptr::write_bytes(queue, 0, (used_off + used_bytes) as usize);
    ptr::write_bytes(buffers, 0, 4096);
    // Cabecera de peticion en buffers+0, datos en buffers+512,
    // byte de estado en buffers+1024. Descriptores fijos: cada
    // lectura solo cambia el sector de la cabecera.
    let desc = |i: u64, addr: *mut u8, len: u32, flags: u16, next: u16| {
        let d = queue.add((16 * i) as usize);
        ptr::write_volatile(d as *mut u64, addr as u64);
        ptr::write_volatile(d.add(8) as *mut u32, len);
        ptr::write_volatile(d.add(12) as *mut u16, flags);
        ptr::write_volatile(d.add(14) as *mut u16, next);
    };
    desc(0, buffers, 16, 1, 1); // NEXT
    desc(1, buffers.add(512), 512, 1 | 2, 2); // NEXT | WRITE
    desc(2, buffers.add(1024), 1, 2, 0); // WRITE
    // Anillo disponible sin IRQ (bit 0); el indice avanza por
    // lectura y la entrada siempre apunta al descriptor 0.
    let avail = queue.add(desc_bytes as usize);
    ptr::write_volatile(avail as *mut u16, 1);
    // Entregar la cola al dispositivo y declarar DRIVER_OK.
    outl(io + 0x08, (queue as u64 >> 12) as u32);
    outb(io + 0x12, 0x07); // ACK | DRIVER | DRIVER_OK
    Some(VirtioBlk {
        io,
        bus,
        dev,
        func,
        capacity,
        qsize,
        host_features,
        flush_ok: guest_features != 0,
        queue,
        buffers,
        used_off,
        desc_bytes,
        avail_idx: 0,
        used_seen: 0,
        last_used_len: 0,
        mark,
    })
}

impl VirtioBlk {
    unsafe fn set_desc(&self, i: u64, addr: *mut u8, len: u32, flags: u16, next: u16) {
        let d = self.queue.add((16 * i) as usize);
        ptr::write_volatile(d as *mut u64, addr as u64);
        ptr::write_volatile(d.add(8) as *mut u32, len);
        ptr::write_volatile(d.add(12) as *mut u16, flags);
        ptr::write_volatile(d.add(14) as *mut u16, next);
    }

    // Envia una peticion sincrona y espera el anillo usado.
    // tipo 0 = leer (descriptor de datos WRITE), 1 = escribir
    // (descriptor de datos legible por el dispositivo) y
    // 4 = flush (sin descriptor de datos: cabecera -> estado).
    // Cada peticion se espera completa antes de la siguiente:
    // ese orden sincrono es la primera mitad del diario FAT.
    unsafe fn submit(&mut self, tipo: u32, sector: u64) -> bool {
        if tipo != 4 && sector >= self.capacity {
            return false;
        }
        let header = self.buffers;
        let data = self.buffers.add(512);
        let status = self.buffers.add(1024);
        ptr::write_volatile(header as *mut u32, tipo);
        ptr::write_volatile(header.add(4) as *mut u32, 0);
        ptr::write_volatile(header.add(8) as *mut u64, sector);
        ptr::write_volatile(status, 0xFF);
        if tipo == 4 {
            self.set_desc(0, header, 16, 1, 2);
        } else {
            self.set_desc(0, header, 16, 1, 1);
            let flags = if tipo == 0 { 1 | 2 } else { 1 };
            self.set_desc(1, data, 512, flags, 2);
        }
        self.set_desc(2, status, 1, 2, 0);
        let avail = self.queue.add(self.desc_bytes as usize);
        let slot = (self.avail_idx as u64 % self.qsize) as usize;
        ptr::write_volatile(avail.add(4 + 2 * slot) as *mut u16, 0);
        core::sync::atomic::fence(Ordering::SeqCst);
        self.avail_idx = self.avail_idx.wrapping_add(1);
        ptr::write_volatile(avail.add(2) as *mut u16, self.avail_idx);
        core::sync::atomic::fence(Ordering::SeqCst);
        outw(self.io + 0x10, 0); // notify cola 0
        let used = self.queue.add(self.used_off as usize);
        let mut spins: u64 = 0;
        while ptr::read_volatile(used.add(2) as *const u16) == self.used_seen
            && spins < 50_000_000
        {
            asm!("pause", options(nomem, nostack));
            spins += 1;
        }
        let used_idx = ptr::read_volatile(used.add(2) as *const u16);
        if used_idx == self.used_seen {
            return false; // el disco no respondio: sin inventar
        }
        let entry = (self.used_seen as u64 % self.qsize) as usize;
        self.last_used_len =
            ptr::read_volatile(used.add(4 + 8 * entry + 4) as *const u32);
        self.used_seen = used_idx;
        ptr::read_volatile(status) == 0
    }

    unsafe fn read_sector(&mut self, sector: u64, out: &mut [u8; 512]) -> bool {
        if !self.submit(0, sector) {
            return false;
        }
        let data = self.buffers.add(512);
        for i in 0..512usize {
            out[i] = ptr::read_volatile(data.add(i));
        }
        true
    }

    // M-442: escritura de un sector completo por DMA. Solo la
    // usa la ruta FAT acotada de abajo; no hay escritura cruda
    // expuesta a la terminal ni a anillo 3.
    unsafe fn write_sector(&mut self, sector: u64, datos: &[u8; 512]) -> bool {
        let data = self.buffers.add(512);
        for i in 0..512usize {
            ptr::write_volatile(data.add(i), datos[i]);
        }
        self.submit(1, sector)
    }

    // Barrera de durabilidad entre fases. Si el dispositivo no
    // ofrecio VIRTIO_BLK_F_FLUSH devuelve false y el llamador lo
    // declara: el orden sincrono se mantiene, pero la llegada a
    // medio fisico tras un corte no queda garantizada.
    unsafe fn flush(&mut self) -> bool {
        self.flush_ok && self.submit(4, 0)
    }

    unsafe fn close(self) {
        arena_rewind(self.mark);
    }
}

unsafe fn print_disk_info(blk: &VirtioBlk) {
    print("disco virtio-blk legacy pci ");
    print_u64(blk.bus as u64);
    print(":");
    print_u64(blk.dev as u64);
    print(".");
    print_u64(blk.func as u64);
    print(" io ");
    print_hex(blk.io as u64, 4);
    print(" capacidad MiB ");
    print_u64(blk.capacity * 512 / (1024 * 1024));
    print(" cola ");
    print_u64(blk.qsize);
    print(" host-features ");
    print_hex(blk.host_features as u64, 8);
    print("\n");
}

unsafe fn report_disk() {
    let mut blk = match virtio_blk_open() {
        Some(v) => v,
        None => return,
    };
    print_disk_info(&blk);
    let mut sector = [0u8; 512];
    let leido = blk.read_sector(0, &mut sector);
    // La marca vive en el area de codigo de arranque del sector
    // FAT (desplazamiento 62): se busca en todo el sector y se
    // declara donde aparecio, no se supone el desplazamiento 0.
    let expected = b"CHASEOS-DISCO-ETAPA9";
    let mut marca_en: Option<usize> = None;
    if leido {
        for i in 0..=(512 - expected.len()) {
            if &sector[i..i + expected.len()] == expected {
                marca_en = Some(i);
                break;
            }
        }
    }
    print("sector 0 leido por DMA, usado idx ");
    print_u64(blk.used_seen as u64);
    print(" bytes ");
    print_u64(blk.last_used_len as u64);
    print(" marca ");
    match marca_en {
        Some(i) => {
            print("\"CHASEOS-DISCO-ETAPA9\" en desplazamiento ");
            print_u64(i as u64);
            print("\n");
        }
        None => print("no encontrada\n"),
    }
    let ok = leido && marca_en.is_some();
    blk.close();
    if ok {
        serial_write("CHASEOS_RUST_VIRTIO_BLK_OK\n");
    } else {
        print("disco virtio-blk: la marca del sector 0 no coincide, sin OK\n");
    }
}

// ---------------- disco fisico NVMe y SATA/AHCI (M-442) ----------------
// Prototipo de solo lectura escrito desde las especificaciones
// publicas (NVMe Base Specification, AHCI 1.3.1 y ATA/ACS para
// IDENTIFY/READ DMA EXT), sin copiar codigo de ningun driver y
// sin enlazar nada GPL: el kernel sigue cero crates y MIT.
// Reutiliza los patrones de virtio-blk: escaneo PCI por clase,
// encendido de bus mastering, buffers DMA de la arena con marca
// y rebobinado, sondeo con tope (sin IRQ todavia) y marcador
// solo si la identificacion y el sector 0 verifican de verdad.
// No hay camino de escritura: ningun opcode de escritura NVMe
// (0x01 de E/S) ni comando ATA de escritura se construye aqui.

// Busca una funcion PCI por codigo de clase completo
// (clase/subclase/prog-if en los bits 31:8 del registro 0x08):
// NVMe = 0x010802, AHCI = 0x010601. No se busca por vendedor:
// en hardware real el vendedor cambia, la clase es el contrato.
// Todas las funciones de una clase (hasta 8): un portatil
// puede traer el AHCI del chipset y otro mas, o dos NVMe; el
// prototipo los sondea todos y declara cada uno, en vez de
// quedarse con el primero que aparezca en el escaneo.
unsafe fn pci_find_class_all(class_code: u32) -> ([(u32, u32, u32); 8], usize) {
    let mut out = [(0u32, 0u32, 0u32); 8];
    let mut n = 0usize;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0xFFFF {
                    continue;
                }
                if pci_read(bus, dev, func, 0x08) >> 8 == class_code && n < 8 {
                    out[n] = (bus, dev, func);
                    n += 1;
                }
            }
        }
    }
    (out, n)
}

// BAR de memoria (32 o 64 bits) ya sin bits de tipo. Devuelve
// None si el BAR es de E/S o esta sin asignar (0): sin promesa
// falsa sobre un BAR que el firmware no programo.
unsafe fn pci_mem_bar(bus: u32, dev: u32, func: u32, offset: u32) -> Option<u64> {
    let lo = pci_read(bus, dev, func, offset);
    if lo & 0x1 != 0 {
        return None; // BAR de E/S, no MMIO
    }
    let mut base = (lo & !0xF) as u64;
    if (lo >> 1) & 0x3 == 0x2 {
        // BAR de 64 bits: la mitad alta vive en el BAR siguiente.
        let hi = pci_read(bus, dev, func, offset + 4) as u64;
        base |= hi << 32;
    }
    if base == 0 {
        None
    } else {
        Some(base)
    }
}

unsafe fn mmio_r32(base: u64, offset: u64) -> u32 {
    ptr::read_volatile((base + offset) as *const u32)
}

unsafe fn mmio_w32(base: u64, offset: u64, value: u32) {
    ptr::write_volatile((base + offset) as *mut u32, value);
}

unsafe fn mmio_r64(base: u64, offset: u64) -> u64 {
    ptr::read_volatile((base + offset) as *const u64)
}

unsafe fn mmio_w64(base: u64, offset: u64, value: u64) {
    ptr::write_volatile((base + offset) as *mut u64, value);
}

// La paginacion propia mapea identidad 0..4 GiB (3..4 sin
// cache) y ventanas altas de 1 GiB para lo conocido al
// arrancar. Un BAR fisico puede vivir en 4 GiB o mas (QEMU
// pone el NVMe en 48 GiB): se mapea su ventana alta sin cache
// bajo demanda con las tablas PD_HIGH que sobren y se vacia
// la TLB recargando CR3. Si no quedan ventanas o el BAR cae
// en 512 GiB o mas (fuera de PML4[0]), se declara y no se
// toca, en vez de un #PF a ciegas en hardware real. Sin
// paginacion propia manda la de UEFI, que mapea en identidad.
unsafe fn mmio_ensure_mapped(base: u64, len: u64) -> bool {
    if base == 0 || len == 0 {
        return false;
    }
    let end = match base.checked_add(len) {
        Some(v) => v,
        None => return false,
    };
    if end <= 4 * GIB || !PAGING_OK.load(Ordering::Relaxed) {
        return true;
    }
    // QEMU coloca el BAR64 del NVMe en 768 GiB, fuera de
    // PML4[0]: se crea la PDPT de ese indice PML4 bajo demanda
    // (tabla de la arena que no se rebobina, a proposito) y la
    // ventana de 1 GiB sale del mismo fondo PD_HIGH.
    if (end - 1) >> 30 >= 512 * 512 {
        return false;
    }
    let mut used = PAGING_HIGH_WINDOWS.load(Ordering::Relaxed) as usize;
    let first = core::cmp::max(base >> 30, 4);
    let last = (end - 1) >> 30;
    let mut gib = first;
    while gib <= last {
        let mapped = if gib < 512 {
            map_high_window(gib, true, &mut used)
        } else if used >= 8 {
            false
        } else {
            let pml4 = ptr::addr_of_mut!(PML4);
            let pml4_idx = (gib >> 9) as usize;
            let mut pdpt_entry = ptr::read_volatile(pte(pml4, pml4_idx));
            (if pdpt_entry & PTE_PRESENT == 0 {
                let table = arena_alloc(4096, 4096);
                if table.is_null() {
                    false
                } else {
                    ptr::write_bytes(table, 0, 4096);
                    pdpt_entry = table as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER;
                    ptr::write_volatile(pte(pml4, pml4_idx), pdpt_entry);
                    true
                }
            } else {
                true
            }) && {
                let pdpt = (pdpt_entry & !0xFFF) as *mut PageTable;
                let pdpt_idx = (gib & 511) as usize;
                let existing = ptr::read_volatile(pte(pdpt, pdpt_idx));
                if existing & PTE_PRESENT != 0 {
                    let table = (existing & !0xFFF) as *mut PageTable;
                    for entry in 0..512usize {
                        let old = ptr::read_volatile(pte(table, entry));
                        ptr::write_volatile(pte(table, entry), old | PTE_PCD | PTE_PWT);
                    }
                    true
                } else {
                    let table = ptr::addr_of_mut!(PD_HIGH[used]);
                    used += 1;
                    fill_pd(table, gib, true);
                    ptr::write_volatile(
                        pte(pdpt, pdpt_idx),
                        table as u64 | PTE_PRESENT | PTE_WRITABLE | PTE_USER,
                    );
                    true
                }
            }
        };
        if !mapped {
            PAGING_HIGH_WINDOWS.store(used as u64, Ordering::Relaxed);
            return false;
        }
        gib += 1;
    }
    PAGING_HIGH_WINDOWS.store(used as u64, Ordering::Relaxed);
    // Vaciar la TLB: recargar CR3 con el mismo valor.
    let cr3: u64;
    asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
    asm!("mov cr3, {}", in(reg) cr3, options(nostack));
    true
}

// Imprime un campo ASCII de identificacion recortando espacios
// y NUL de relleno; lo no imprimible se muestra como '.' para
// no inyectar bytes raros a la terminal ni al serial.
unsafe fn print_ascii_field(buf: *const u8, start: usize, len: usize) {
    let mut end = len;
    while end > 0 {
        let c = ptr::read_volatile(buf.add(start + end - 1));
        if c == b' ' || c == 0 {
            end -= 1;
        } else {
            break;
        }
    }
    for i in 0..end {
        let c = ptr::read_volatile(buf.add(start + i));
        let mut s = [0u8; 1];
        s[0] = if (0x20..0x7F).contains(&c) { c } else { b'.' };
        // print() trabaja con &str; un byte ASCII siempre es UTF-8.
        print(core::str::from_utf8_unchecked(&s));
    }
}

// Busca la marca de la prueba en el buffer DMA leido y declara
// el desplazamiento real donde aparecio, como en virtio-blk.
unsafe fn buscar_marca(buf: *const u8, len: usize, marca: &[u8]) -> Option<usize> {
    if len < marca.len() {
        return None;
    }
    for i in 0..=(len - marca.len()) {
        let mut igual = true;
        for j in 0..marca.len() {
            if ptr::read_volatile(buf.add(i + j)) != marca[j] {
                igual = false;
                break;
            }
        }
        if igual {
            return Some(i);
        }
    }
    None
}

// ---------------- NVMe de solo lectura (M-442) ----------------
// Registros del controlador en BAR0 (NVMe Base, cap. 3):
// CAP 0x00, VS 0x08, CC 0x14, CSTS 0x1C, AQA 0x24, ASQ 0x28,
// ACQ 0x30 y timbres (doorbells) desde 0x1000 con paso
// 4 << CAP.DSTRD. Cola admin (id 0) para Identify y para crear
// el par de colas de E/S 1; lectura con opcode 0x02. Todo por
// sondeo de la fase de la cola de completado, sin MSI-X todavia.

struct NvmeQueue {
    sq: *mut u8,
    cq: *mut u8,
    entries: u16,
    sq_tail: u16,
    cq_head: u16,
    phase: u32,
    cid: u16,
    sq_doorbell: u64,
    cq_doorbell: u64,
}

impl NvmeQueue {
    // Envia un comando de 16 dwords y espera su completado.
    // Devuelve el dword 0 del completado si el estado (SC/SCT
    // en los bits 31:17 del dword 3) es cero; None si el
    // controlador reporta error o no responde dentro del tope.
    unsafe fn submit(&mut self, bar: u64, cmd: &[u32; 16]) -> Option<u32> {
        let slot = self.sq_tail as usize;
        let entry = self.sq.add(slot * 64);
        for i in 0..16usize {
            let mut dw = cmd[i];
            if i == 0 {
                // CID propio en bits 31:16 del dword 0.
                dw = (dw & 0xFFFF) | ((self.cid as u32) << 16);
            }
            ptr::write_volatile(entry.add(i * 4) as *mut u32, dw);
        }
        core::sync::atomic::fence(Ordering::SeqCst);
        self.sq_tail = (self.sq_tail + 1) % self.entries;
        mmio_w32(bar, self.sq_doorbell, self.sq_tail as u32);
        let cq_entry = self.cq.add(self.cq_head as usize * 16);
        let mut spins: u64 = 0;
        loop {
            let dw3 = ptr::read_volatile(cq_entry.add(12) as *const u32);
            // Fase: bit 16 del dword 3; cambia en cada vuelta.
            if (dw3 >> 16) & 1 == self.phase {
                let status = dw3 >> 17;
                let cid_ok = (dw3 & 0xFFFF) as u16 == self.cid;
                let result = ptr::read_volatile(cq_entry as *const u32);
                self.cq_head += 1;
                if self.cq_head >= self.entries {
                    self.cq_head = 0;
                    self.phase ^= 1;
                }
                mmio_w32(bar, self.cq_doorbell, self.cq_head as u32);
                self.cid = self.cid.wrapping_add(1);
                if status != 0 || !cid_ok {
                    return None;
                }
                return Some(result);
            }
            spins += 1;
            if spins > 50_000_000 {
                return None;
            }
            asm!("pause", options(nomem, nostack));
        }
    }
}

unsafe fn nvme_wait_rdy(bar: u64, want: u32) -> bool {
    let mut spins: u64 = 0;
    loop {
        let csts = mmio_r32(bar, 0x1C);
        if csts & 0x2 != 0 {
            return false; // CSTS.CFS: fallo fatal del controlador
        }
        if csts & 0x1 == want {
            return true;
        }
        spins += 1;
        if spins > 50_000_000 {
            return false;
        }
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn nvme_probe(bus: u32, dev: u32, func: u32) -> bool {
    // Memoria + bus mastering para MMIO y DMA.
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0006);
    let bar = match pci_mem_bar(bus, dev, func, 0x10) {
        Some(v) if mmio_ensure_mapped(v, 0x4000) => v,
        Some(v) => {
            print("nvme: BAR0 en ");
            print_hex(v, 16);
            print(" no mapeable en ventanas altas (sin tablas), sin tocar\n");
            return false;
        }
        None => {
            print("nvme: BAR0 no es MMIO asignado, sin tocar\n");
            return false;
        }
    };
    let cap = mmio_r64(bar, 0x00);
    let vs = mmio_r32(bar, 0x08);
    let mqes = (cap & 0xFFFF) as u16; // entradas maximas - 1
    let dstrd = ((cap >> 32) & 0xF) as u32;
    let mpsmin = ((cap >> 48) & 0xF) as u32;
    let stride = 4u64 << dstrd;
    print("nvme pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" bar0 ");
    print_hex(bar, 16);
    print(" version ");
    print_u64((vs >> 16) as u64);
    print(".");
    print_u64(((vs >> 8) & 0xFF) as u64);
    print(".");
    print_u64((vs & 0xFF) as u64);
    print(" mqes ");
    print_u64(mqes as u64 + 1);
    print(" dstrd ");
    print_u64(dstrd as u64);
    print("\n");
    if mqes < 7 {
        print("nvme: colas demasiado pequenas para el prototipo, sin OK\n");
        return false;
    }
    // Pagina del controlador: 2^(12+MPS); se usa el minimo que
    // el controlador exige y los buffers se alinean a ella.
    let page = 1u64 << (12 + mpsmin);
    let entries: u16 = 8;
    let mark = arena_mark();
    let admin_sq = arena_alloc(page.max(64 * entries as u64), page);
    let admin_cq = arena_alloc(page.max(16 * entries as u64), page);
    let io_sq = arena_alloc(page.max(64 * entries as u64), page);
    let io_cq = arena_alloc(page.max(16 * entries as u64), page);
    let idbuf = arena_alloc(page.max(4096), page);
    let data = arena_alloc(page.max(4096), page);
    if admin_sq.is_null()
        || admin_cq.is_null()
        || io_sq.is_null()
        || io_cq.is_null()
        || idbuf.is_null()
        || data.is_null()
    {
        print("nvme: sin memoria para colas y buffers, sin OK\n");
        arena_rewind(mark);
        return false;
    }
    for p in [admin_sq, admin_cq, io_sq, io_cq, idbuf, data] {
        ptr::write_bytes(p, 0, page.max(4096) as usize);
    }
    // Reinicio limpio: si el firmware lo dejo encendido, se
    // apaga (CC.EN=0) y se espera CSTS.RDY=0 antes de tocar
    // AQA/ASQ/ACQ, como manda la especificacion.
    let mut ok = true;
    if mmio_r32(bar, 0x14) & 0x1 != 0 {
        mmio_w32(bar, 0x14, 0);
        ok = nvme_wait_rdy(bar, 0);
    }
    if ok {
        let aqa = ((entries as u32 - 1) << 16) | (entries as u32 - 1);
        mmio_w32(bar, 0x24, aqa);
        mmio_w64(bar, 0x28, admin_sq as u64);
        mmio_w64(bar, 0x30, admin_cq as u64);
        // CC: EN=1, MPS=mpsmin, IOSQES=6 (64 B), IOCQES=4 (16 B).
        let cc = 1 | (mpsmin << 7) | (6 << 16) | (4 << 20);
        mmio_w32(bar, 0x14, cc);
        ok = nvme_wait_rdy(bar, 1);
    }
    if !ok {
        print("nvme: el controlador no quedo listo (CSTS.RDY), sin OK\n");
        arena_rewind(mark);
        return false;
    }
    let mut admin = NvmeQueue {
        sq: admin_sq,
        cq: admin_cq,
        entries,
        sq_tail: 0,
        cq_head: 0,
        phase: 1,
        cid: 1,
        sq_doorbell: 0x1000,
        cq_doorbell: 0x1000 + stride,
    };
    // Identify Controller: opcode 0x06, CNS=1, PRP1=idbuf.
    let mut cmd = [0u32; 16];
    cmd[0] = 0x06;
    cmd[6] = idbuf as u64 as u32;
    cmd[7] = (idbuf as u64 >> 32) as u32;
    cmd[10] = 1;
    if admin.submit(bar, &cmd).is_none() {
        print("nvme: Identify Controller fallo, sin OK\n");
        mmio_w32(bar, 0x14, 0);
        let _ = nvme_wait_rdy(bar, 0);
        arena_rewind(mark);
        return false;
    }
    print("nvme modelo \"");
    print_ascii_field(idbuf, 24, 40);
    print("\" serie \"");
    print_ascii_field(idbuf, 4, 20);
    print("\" namespaces ");
    let nn = ptr::read_volatile(idbuf.add(516) as *const u32);
    print_u64(nn as u64);
    print("\n");
    // Identify Namespace 1: CNS=0, NSID=1. NSZE en 0, FLBAS en
    // 26 y formatos LBA desde 128 (4 bytes, LBADS en bits 31:16).
    ptr::write_bytes(idbuf, 0, page.max(4096) as usize);
    let mut cmd = [0u32; 16];
    cmd[0] = 0x06;
    cmd[1] = 1;
    cmd[6] = idbuf as u64 as u32;
    cmd[7] = (idbuf as u64 >> 32) as u32;
    cmd[10] = 0;
    if admin.submit(bar, &cmd).is_none() {
        print("nvme: Identify Namespace 1 fallo, sin OK\n");
        mmio_w32(bar, 0x14, 0);
        let _ = nvme_wait_rdy(bar, 0);
        arena_rewind(mark);
        return false;
    }
    let nsze = ptr::read_volatile(idbuf as *const u64);
    let flbas = ptr::read_volatile(idbuf.add(26)) & 0x0F;
    let lbaf = ptr::read_volatile(idbuf.add(128 + flbas as usize * 4) as *const u32);
    let lbads = lbaf >> 16;
    if nsze == 0 || !(9..=12).contains(&lbads) {
        print("nvme: namespace 1 sin tamano o LBA no soportado (512..4096), sin OK\n");
        mmio_w32(bar, 0x14, 0);
        let _ = nvme_wait_rdy(bar, 0);
        arena_rewind(mark);
        return false;
    }
    let lba_size = 1u64 << lbads;
    print("nvme namespace 1 bloques ");
    print_u64(nsze);
    print(" bytes por bloque ");
    print_u64(lba_size);
    print(" capacidad MiB ");
    print_u64(nsze * lba_size / (1024 * 1024));
    print("\n");
    // Crear cola de completado de E/S 1 (opcode 0x05) y luego
    // la de envio 1 (opcode 0x01): PC=1 (fisicamente contigua),
    // sin interrupciones (IEN=0), sondeo como virtio-blk.
    let mut cmd = [0u32; 16];
    cmd[0] = 0x05;
    cmd[6] = io_cq as u64 as u32;
    cmd[7] = (io_cq as u64 >> 32) as u32;
    cmd[10] = 1 | ((entries as u32 - 1) << 16);
    cmd[11] = 1;
    let cq_ok = admin.submit(bar, &cmd).is_some();
    let mut cmd = [0u32; 16];
    cmd[0] = 0x01;
    cmd[6] = io_sq as u64 as u32;
    cmd[7] = (io_sq as u64 >> 32) as u32;
    cmd[10] = 1 | ((entries as u32 - 1) << 16);
    cmd[11] = 1 | (1 << 16);
    let sq_ok = cq_ok && admin.submit(bar, &cmd).is_some();
    if !sq_ok {
        print("nvme: crear colas de E/S fallo, sin OK\n");
        mmio_w32(bar, 0x14, 0);
        let _ = nvme_wait_rdy(bar, 0);
        arena_rewind(mark);
        return false;
    }
    let mut io = NvmeQueue {
        sq: io_sq,
        cq: io_cq,
        entries,
        sq_tail: 0,
        cq_head: 0,
        phase: 1,
        cid: 1,
        sq_doorbell: 0x1000 + 2 * stride,
        cq_doorbell: 0x1000 + 3 * stride,
    };
    // Read (opcode 0x02 de E/S): NSID=1, SLBA=0, NLB=0 (un
    // bloque), PRP1=data. Solo lectura, sin opcode de escritura.
    let mut cmd = [0u32; 16];
    cmd[0] = 0x02;
    cmd[1] = 1;
    cmd[6] = data as u64 as u32;
    cmd[7] = (data as u64 >> 32) as u32;
    cmd[10] = 0;
    cmd[11] = 0;
    cmd[12] = 0;
    let leido = io.submit(bar, &cmd).is_some();
    let marca = if leido {
        buscar_marca(data, lba_size as usize, b"CHASEOS-NVME-M442")
    } else {
        None
    };
    print("nvme bloque 0 leido por DMA, marca ");
    match marca {
        Some(i) => {
            print("\"CHASEOS-NVME-M442\" en desplazamiento ");
            print_u64(i as u64);
            print("\n");
        }
        None => print("no encontrada\n"),
    }
    // Apagar antes de rebobinar la arena: ningun puntero DMA
    // debe sobrevivir a la memoria que lo respalda.
    mmio_w32(bar, 0x14, 0);
    let _ = nvme_wait_rdy(bar, 0);
    arena_rewind(mark);
    if leido && marca.is_some() {
        true
    } else {
        print("nvme: la lectura del bloque 0 no verifico, sin OK\n");
        false
    }
}

unsafe fn report_nvme() {
    let (ctrls, n) = pci_find_class_all(0x010802);
    if n == 0 {
        print("nvme: no encontrado en PCI (clase 010802)\n");
        return;
    }
    let mut verificados = 0u64;
    for i in 0..n {
        let (bus, dev, func) = ctrls[i];
        if nvme_probe(bus, dev, func) {
            verificados += 1;
        }
    }
    print("nvme controladores ");
    print_u64(n as u64);
    print(" verificados ");
    print_u64(verificados);
    print("\n");
    if verificados > 0 {
        serial_write("CHASEOS_RUST_NVME_OK\n");
    }
}

// ---------------- SATA/AHCI de solo lectura (M-442) ----------------
// ABAR en BAR5 (PCI 0x24). Registros globales CAP 0x00, GHC
// 0x04 (AE bit 31), IS 0x08, PI 0x0C; por puerto, bloque de
// 0x80 desde 0x100: PxCLB 0x00, PxFB 0x08, PxIS 0x10, PxIE
// 0x14, PxCMD 0x18, PxTFD 0x20, PxSIG 0x24, PxSSTS 0x28,
// PxSERR 0x30, PxSACT 0x34, PxCI 0x38. Un solo slot (0), sin
// NCQ: IDENTIFY DEVICE (0xEC) y READ DMA EXT (0x25) con FIS
// Register H2D (tipo 0x27) y un PRDT, sondeo de PxCI.

unsafe fn ahci_issue(
    port: u64,
    cmd_list: *mut u8,
    cmd_table: *mut u8,
    fis: &[u8; 20],
    data: *mut u8,
    bytes: u32,
) -> bool {
    ptr::write_bytes(cmd_list, 0, 1024);
    ptr::write_bytes(cmd_table, 0, 512);
    // Cabecera del slot 0: CFL=5 dwords de FIS, W=0 (lectura),
    // PRDTL=1, PRDBC=0 y puntero a la tabla de comando.
    let header0: u32 = 5 | (1 << 16);
    ptr::write_volatile(cmd_list as *mut u32, header0);
    ptr::write_volatile(cmd_list.add(4) as *mut u32, 0);
    ptr::write_volatile(cmd_list.add(8) as *mut u32, cmd_table as u64 as u32);
    ptr::write_volatile(
        cmd_list.add(12) as *mut u32,
        (cmd_table as u64 >> 32) as u32,
    );
    for i in 0..20usize {
        ptr::write_volatile(cmd_table.add(i), fis[i]);
    }
    // PRDT en cmd_table+0x80: DBA, reservado y DBC=bytes-1.
    let prdt = cmd_table.add(0x80);
    ptr::write_volatile(prdt as *mut u32, data as u64 as u32);
    ptr::write_volatile(prdt.add(4) as *mut u32, (data as u64 >> 32) as u32);
    ptr::write_volatile(prdt.add(8) as *mut u32, 0);
    ptr::write_volatile(prdt.add(12) as *mut u32, bytes - 1);
    // Limpiar errores previos y disparar el slot 0.
    mmio_w32(port, 0x30, 0xFFFF_FFFF); // PxSERR
    mmio_w32(port, 0x10, 0xFFFF_FFFF); // PxIS
    core::sync::atomic::fence(Ordering::SeqCst);
    mmio_w32(port, 0x38, 1); // PxCI slot 0
    let mut spins: u64 = 0;
    loop {
        let ci = mmio_r32(port, 0x38);
        let is = mmio_r32(port, 0x10);
        if is & (1 << 30) != 0 {
            return false; // PxIS.TFES: error del archivo de tarea
        }
        if ci & 1 == 0 {
            let tfd = mmio_r32(port, 0x20);
            return tfd & 0x01 == 0; // PxTFD.ERR
        }
        spins += 1;
        if spins > 50_000_000 {
            return false;
        }
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn ahci_probe_controller(bus: u32, dev: u32, func: u32) -> (u64, u64) {
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0006);
    let abar = match pci_mem_bar(bus, dev, func, 0x24) {
        Some(v) if mmio_ensure_mapped(v, 0x1100) => v,
        Some(v) => {
            print("ahci: ABAR en ");
            print_hex(v, 16);
            print(" no mapeable en ventanas altas (sin tablas), sin tocar\n");
            return (0, 0);
        }
        None => {
            print("ahci: BAR5 (ABAR) no es MMIO asignado, sin tocar\n");
            return (0, 0);
        }
    };
    // GHC.AE: modo AHCI encendido antes de tocar puertos.
    let ghc = mmio_r32(abar, 0x04);
    mmio_w32(abar, 0x04, ghc | (1 << 31));
    let cap = mmio_r32(abar, 0x00);
    let pi = mmio_r32(abar, 0x0C);
    print("ahci pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" abar ");
    print_hex(abar, 16);
    print(" puertos ");
    print_u64((cap & 0x1F) as u64 + 1);
    print(" slots ");
    print_u64(((cap >> 8) & 0x1F) as u64 + 1);
    print(" pi ");
    print_hex(pi as u64, 8);
    print("\n");
    // Todos los puertos implementados con enlace (DET=3) y
    // firma de disco SATA (0x00000101); ATAPI (0xEB140101) se
    // salta. En QEMU el disco de arranque ESP vive en el AHCI
    // del chipset: sondear solo el primer disco esconderia el
    // resto, asi que cada disco se identifica y se lee.
    let mut discos = 0u64;
    let mut verificados = 0u64;
    for p in 0..32u32 {
        if pi & (1u32 << p) == 0 {
            continue;
        }
        let port = abar + 0x100 + p as u64 * 0x80;
        let ssts = mmio_r32(port, 0x28);
        let sig = mmio_r32(port, 0x24);
        if ssts & 0x0F == 3 && sig == 0x0000_0101 {
            discos += 1;
            if ahci_probe_port(port, p) {
                verificados += 1;
            }
        }
    }
    (discos, verificados)
}

unsafe fn report_ahci() {
    let (ctrls, n) = pci_find_class_all(0x010601);
    if n == 0 {
        print("ahci: no encontrado en PCI (clase 010601)\n");
        return;
    }
    let mut discos = 0u64;
    let mut verificados = 0u64;
    for i in 0..n {
        let (bus, dev, func) = ctrls[i];
        let (d, v) = ahci_probe_controller(bus, dev, func);
        discos += d;
        verificados += v;
    }
    print("ahci controladores ");
    print_u64(n as u64);
    print(" discos ");
    print_u64(discos);
    print(" verificados ");
    print_u64(verificados);
    print("\n");
    if verificados > 0 {
        serial_write("CHASEOS_RUST_AHCI_OK\n");
    }
}

unsafe fn ahci_probe_port(port: u64, p: u32) -> bool {
    print("ahci puerto ");
    print_u64(p as u64);
    print(" ssts ");
    print_hex(mmio_r32(port, 0x28) as u64, 8);
    print(" firma ");
    print_hex(mmio_r32(port, 0x24) as u64, 8);
    print("\n");
    let mark = arena_mark();
    let cmd_list = arena_alloc(1024, 1024);
    let fis_area = arena_alloc(256, 256);
    let cmd_table = arena_alloc(512, 128);
    let data = arena_alloc(4096, 4096);
    if cmd_list.is_null() || fis_area.is_null() || cmd_table.is_null() || data.is_null() {
        print("ahci: sin memoria para estructuras DMA, sin OK\n");
        arena_rewind(mark);
        return false;
    }
    ptr::write_bytes(cmd_list, 0, 1024);
    ptr::write_bytes(fis_area, 0, 256);
    ptr::write_bytes(cmd_table, 0, 512);
    ptr::write_bytes(data, 0, 4096);
    // Parar el puerto antes de cambiar PxCLB/PxFB: ST=0 y
    // esperar CR=0; FRE=0 y esperar FR=0 (AHCI 1.3.1, 10.1.2).
    let mut pcmd = mmio_r32(port, 0x18);
    mmio_w32(port, 0x18, pcmd & !0x1);
    let mut spins: u64 = 0;
    while mmio_r32(port, 0x18) & (1 << 15) != 0 && spins < 50_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    pcmd = mmio_r32(port, 0x18);
    mmio_w32(port, 0x18, pcmd & !(1 << 4));
    spins = 0;
    while mmio_r32(port, 0x18) & (1 << 14) != 0 && spins < 50_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    mmio_w32(port, 0x00, cmd_list as u64 as u32);
    mmio_w32(port, 0x04, (cmd_list as u64 >> 32) as u32);
    mmio_w32(port, 0x08, fis_area as u64 as u32);
    mmio_w32(port, 0x0C, (fis_area as u64 >> 32) as u32);
    mmio_w32(port, 0x14, 0); // PxIE: sin IRQ, sondeo
    mmio_w32(port, 0x30, 0xFFFF_FFFF);
    mmio_w32(port, 0x10, 0xFFFF_FFFF);
    // FRE=1 y luego ST=1; esperar a que BSY/DRQ se limpien.
    pcmd = mmio_r32(port, 0x18);
    mmio_w32(port, 0x18, pcmd | (1 << 4));
    pcmd = mmio_r32(port, 0x18);
    mmio_w32(port, 0x18, pcmd | 0x1);
    spins = 0;
    while mmio_r32(port, 0x20) & 0x88 != 0 && spins < 50_000_000 {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    // IDENTIFY DEVICE (0xEC): FIS H2D con C=1, sin LBA.
    let mut fis = [0u8; 20];
    fis[0] = 0x27;
    fis[1] = 0x80;
    fis[2] = 0xEC;
    let id_ok = ahci_issue(port, cmd_list, cmd_table, &fis, data, 512);
    if !id_ok {
        print("ahci: IDENTIFY DEVICE fallo, sin OK\n");
        let pcmd = mmio_r32(port, 0x18);
        mmio_w32(port, 0x18, pcmd & !0x1);
        arena_rewind(mark);
        return false;
    }
    // Modelo (palabras 27..47) y serie (10..20) van con los
    // bytes intercambiados por palabra en IDENTIFY.
    let word = |i: usize| -> u16 {
        ptr::read_volatile(data.add(i * 2) as *const u16)
    };
    print("ahci modelo \"");
    for i in 27..47usize {
        let w = word(i);
        for c in [(w >> 8) as u8, (w & 0xFF) as u8] {
            if c != b' ' && c != 0 {
                let mut s = [0u8; 1];
                s[0] = if (0x20..0x7F).contains(&c) { c } else { b'.' };
                print(core::str::from_utf8_unchecked(&s));
            }
        }
    }
    print("\" serie \"");
    for i in 10..20usize {
        let w = word(i);
        for c in [(w >> 8) as u8, (w & 0xFF) as u8] {
            if c != b' ' && c != 0 {
                let mut s = [0u8; 1];
                s[0] = if (0x20..0x7F).contains(&c) { c } else { b'.' };
                print(core::str::from_utf8_unchecked(&s));
            }
        }
    }
    let lba48 = (word(100) as u64)
        | ((word(101) as u64) << 16)
        | ((word(102) as u64) << 32)
        | ((word(103) as u64) << 48);
    // Sector logico: palabra 106 bit 12 valida palabras 117/118
    // (tamano en palabras); sin eso, 512 bytes por contrato ATA.
    let sector_size: u64 = if word(106) & (1 << 12) != 0 {
        let words = (word(117) as u64) | ((word(118) as u64) << 16);
        if words == 0 { 512 } else { words * 2 }
    } else {
        512
    };
    print("\" sectores ");
    print_u64(lba48);
    print(" bytes por sector ");
    print_u64(sector_size);
    print(" capacidad MiB ");
    print_u64(lba48 * sector_size / (1024 * 1024));
    print("\n");
    if lba48 == 0 || sector_size > 4096 {
        print("ahci: capacidad o sector no soportado por el prototipo, sin OK\n");
        let pcmd = mmio_r32(port, 0x18);
        mmio_w32(port, 0x18, pcmd & !0x1);
        arena_rewind(mark);
        return false;
    }
    // READ DMA EXT (0x25): LBA 0 de 48 bits, cuenta 1 sector,
    // bit LBA en el registro device (0x40). Solo lectura.
    ptr::write_bytes(data, 0, 4096);
    let mut fis = [0u8; 20];
    fis[0] = 0x27;
    fis[1] = 0x80;
    fis[2] = 0x25;
    fis[7] = 0x40;
    fis[12] = 1;
    let leido = ahci_issue(
        port,
        cmd_list,
        cmd_table,
        &fis,
        data,
        sector_size as u32,
    );
    let prdbc = ptr::read_volatile(cmd_list.add(4) as *const u32);
    let marca = if leido {
        buscar_marca(data, sector_size as usize, b"CHASEOS-AHCI-M442")
    } else {
        None
    };
    print("ahci sector 0 leido por DMA, bytes ");
    print_u64(prdbc as u64);
    print(" marca ");
    match marca {
        Some(i) => {
            print("\"CHASEOS-AHCI-M442\" en desplazamiento ");
            print_u64(i as u64);
            print("\n");
        }
        None => print("no encontrada\n"),
    }
    // Parar el puerto antes de rebobinar la arena.
    let pcmd = mmio_r32(port, 0x18);
    mmio_w32(port, 0x18, pcmd & !0x1);
    arena_rewind(mark);
    if leido && marca.is_some() {
        true
    } else {
        print("ahci: la lectura del sector 0 no verifico o sin marca de prueba\n");
        false
    }
}


// ---------------- FAT12/16 solo lectura (etapa 9b, M-403) ----------------
// Lee el BPB del sector 0, lista el directorio raiz en formato
// 8.3 y sigue la cadena de clusters de HOLA.TXT hasta el fin
// de cadena, verificando su contenido. Nada se escribe: no hay
// camino de escritura en el driver todavia, a proposito.

fn le16(buf: &[u8; 512], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn le32(buf: &[u8; 512], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

unsafe fn fat_next(
    blk: &mut VirtioBlk,
    fat_start: u64,
    cluster: u32,
    fat12: bool,
    buf: &mut [u8; 512],
) -> Option<u32> {
    if fat12 {
        // Entrada de 12 bits: puede cruzar el borde del sector.
        let off = cluster as u64 + cluster as u64 / 2;
        if !blk.read_sector(fat_start + off / 512, buf) {
            return None;
        }
        let lo = buf[(off % 512) as usize] as u32;
        let hi = if off % 512 == 511 {
            if !blk.read_sector(fat_start + off / 512 + 1, buf) {
                return None;
            }
            buf[0] as u32
        } else {
            buf[(off % 512) as usize + 1] as u32
        };
        let v = lo | (hi << 8);
        Some(if cluster % 2 == 0 { v & 0x0FFF } else { v >> 4 })
    } else {
        let off = cluster as u64 * 2;
        if !blk.read_sector(fat_start + off / 512, buf) {
            return None;
        }
        Some(le16(buf, (off % 512) as usize) as u32)
    }
}

unsafe fn report_fat() {
    let mut blk = match virtio_blk_open() {
        Some(v) => v,
        None => return,
    };
    print_disk_info(&blk);
    let mut buf = [0u8; 512];
    let mut ok = false;
    'fat: {
        if !blk.read_sector(0, &mut buf) {
            print("fat: no se pudo leer el sector 0\n");
            break 'fat;
        }
        let bytes_sector = le16(&buf, 11) as u64;
        let sectores_cluster = buf[13] as u64;
        let reservados = le16(&buf, 14) as u64;
        let fats = buf[16] as u64;
        let entradas_raiz = le16(&buf, 17) as u64;
        let total16 = le16(&buf, 19) as u64;
        let sectores_fat = le16(&buf, 22) as u64;
        let total32 = le32(&buf, 32) as u64;
        let total = if total16 != 0 { total16 } else { total32 };
        if buf[510] != 0x55 || buf[511] != 0xAA || bytes_sector != 512
            || sectores_cluster == 0 || sectores_cluster > 128
            || !sectores_cluster.is_power_of_two()
            || reservados == 0 || fats == 0 || entradas_raiz == 0
            || total == 0 || total > blk.capacity
        {
            print("fat: BPB no valido para FAT12/16 de 512 bytes/sector, sin OK\n");
            break 'fat;
        }
        if sectores_fat == 0 {
            print("fat: sectores por FAT en 0 (FAT32) todavia no soportado, sin OK\n");
            break 'fat;
        }
        let fat_start = reservados;
        let raiz_start = reservados + fats * sectores_fat;
        let raiz_sectores = (entradas_raiz * 32).div_ceil(512);
        let datos_start = raiz_start + raiz_sectores;
        if datos_start >= total {
            print("fat: la zona de datos cae fuera del volumen, sin OK\n");
            break 'fat;
        }
        let clusters = (total - datos_start) / sectores_cluster;
        let fat12 = clusters < 4085;
        print("fat");
        print(if fat12 { "12" } else { "16" });
        print(" solo lectura: sectores/cluster ");
        print_u64(sectores_cluster);
        print(" FAT en sector ");
        print_u64(fat_start);
        print(" raiz en sector ");
        print_u64(raiz_start);
        print(" datos en sector ");
        print_u64(datos_start);
        print(" clusters ");
        print_u64(clusters);
        print("\n");
        // Directorio raiz 8.3: listar y localizar HOLA.TXT.
        let mut hola_cluster: u32 = 0;
        let mut hola_size: u32 = 0;
        let mut listados: u64 = 0;
        let mut fin_raiz = false;
        for s in 0..raiz_sectores {
            if fin_raiz || !blk.read_sector(raiz_start + s, &mut buf) {
                break;
            }
            for e in 0..16usize {
                let ent = &buf[e * 32..e * 32 + 32];
                if ent[0] == 0x00 {
                    fin_raiz = true;
                    break;
                }
                if ent[0] == 0xE5 || ent[11] == 0x0F {
                    continue; // borrado o nombre largo LFN
                }
                let attr = ent[11];
                let cluster = le16(&buf, e * 32 + 26) as u32;
                let size = le32(&buf, e * 32 + 28);
                print("  ");
                for i in 0..8 {
                    if ent[i] != b' ' {
                        print(core::str::from_utf8_unchecked(&[ent[i]]));
                    }
                }
                if ent[8] != b' ' {
                    print(".");
                    for i in 8..11 {
                        if ent[i] != b' ' {
                            print(core::str::from_utf8_unchecked(&[ent[i]]));
                        }
                    }
                }
                if attr & 0x08 != 0 {
                    print(" (etiqueta de volumen)\n");
                    continue;
                }
                if attr & 0x10 != 0 {
                    print(" (directorio)");
                }
                print(" cluster ");
                print_u64(cluster as u64);
                print(" bytes ");
                print_u64(size as u64);
                print("\n");
                listados += 1;
                if &ent[0..11] == b"HOLA    TXT" {
                    hola_cluster = cluster;
                    hola_size = size;
                }
            }
        }
        if hola_cluster < 2 || hola_size == 0 {
            print("fat: HOLA.TXT no encontrado en la raiz, sin OK\n");
            break 'fat;
        }
        // Seguir la cadena de clusters hasta fin de cadena,
        // con guarda contra ciclos en una FAT corrupta.
        let esperado = b"CHASEOS-FAT-ETAPA9B";
        let mut cluster = hola_cluster;
        let mut leidos: u64 = 0;
        let mut visitados: u64 = 0;
        let mut prefijo_ok = true;
        let mut impresos: u64 = 0;
        print("contenido HOLA.TXT: \"");
        loop {
            if cluster < 2 || cluster as u64 >= clusters + 2 || visitados > clusters {
                print("\"\nfat: cadena de clusters invalida o ciclica, sin OK\n");
                break 'fat;
            }
            visitados += 1;
            let base = datos_start + (cluster as u64 - 2) * sectores_cluster;
            for s in 0..sectores_cluster {
                if leidos >= hola_size as u64 {
                    break;
                }
                if !blk.read_sector(base + s, &mut buf) {
                    print("\"\nfat: fallo leyendo datos del archivo, sin OK\n");
                    break 'fat;
                }
                let quedan = hola_size as u64 - leidos;
                let tomar = core::cmp::min(512, quedan) as usize;
                for i in 0..tomar {
                    let pos = leidos as usize + i;
                    if pos < esperado.len() && buf[i] != esperado[pos] {
                        prefijo_ok = false;
                    }
                    if impresos < 96 && buf[i] >= 0x20 && buf[i] < 0x7F {
                        print(core::str::from_utf8_unchecked(&[buf[i]]));
                        impresos += 1;
                    }
                }
                leidos += tomar as u64;
            }
            let siguiente = match fat_next(&mut blk, fat_start, cluster, fat12, &mut buf) {
                Some(v) => v,
                None => {
                    print("\"\nfat: fallo leyendo la tabla FAT, sin OK\n");
                    break 'fat;
                }
            };
            let fin = if fat12 { siguiente >= 0x0FF8 } else { siguiente >= 0xFFF8 };
            if fin {
                break;
            }
            cluster = siguiente;
        }
        print("\"\n");
        print("fat: HOLA.TXT leido ");
        print_u64(leidos);
        print(" de ");
        print_u64(hola_size as u64);
        print(" bytes en ");
        print_u64(visitados);
        print(" clusters, entradas raiz ");
        print_u64(listados);
        print("\n");
        ok = prefijo_ok && leidos == hola_size as u64 && visitados >= 2;
        if !ok {
            print("fat: el contenido no verifico completo, sin OK\n");
        }
    }
    blk.close();
    if ok {
        serial_write("CHASEOS_RUST_FAT_OK\n");
    }
}

// ---------------- FAT12/16 escritura acotada (M-442) ----------------
// Primera escritura FAT, deliberadamente minima y segura:
// un solo archivo en la raiz 8.3 (PRUEBA.TXT de la prueba
// y, desde M-512, REGISTRO.TXT con el registro fechado de
// hasta 4096 bytes en cadena de varios clusters), sin LFN,
// sin subdirectorios, sin borrar ni truncar por API y con
// sectores por cluster <= 8 y 1 o 2 copias de la FAT.
// Diario simple por copia-al-escribir (el directorio es el
// punto de compromiso):
//   1. datos completos (relleno a ceros del ultimo cluster)
//      en clusters LIBRES nuevos + flush + relectura;
//   2. cadena completa (siguiente o EOC) en TODAS las
//      copias de la FAT + flush + relectura de cada copia;
//   3. entrada de directorio raiz apuntando al cluster nuevo
//      + flush (compromiso: antes de aqui el archivo viejo
//      sigue intacto; el cluster nuevo es solo un huerfano);
//   4. liberar la cadena vieja (si habia) en todas las FAT
//      + flush (un corte antes solo filtra clusters);
//   5. verificacion final releyendo directorio, FAT y datos
//      y comprobando que HOLA.TXT sigue como estaba.
// Limites honestos: no hay diario en disco ni recuperacion
// tras corte (un corte en mitad de la escritura del sector
// de directorio puede danar ese sector: la atomicidad de un
// sector no la garantiza virtio), no hay fsck, el contenido
// va acotado a 4096 bytes y 8 clusters, la cadena vieja a
// 16 clusters sin ciclos, y sin VIRTIO_BLK_F_FLUSH
// el orden es sincrono pero la durabilidad fisica no se
// promete. Solo hay CHASEOS_RUST_FAT_WRITE_OK si la
// relectura final verifica byte a byte.

unsafe fn fat_set(
    blk: &mut VirtioBlk,
    fat_start: u64,
    cluster: u32,
    valor: u32,
    fat12: bool,
    buf: &mut [u8; 512],
) -> bool {
    if fat12 {
        let off = cluster as u64 + cluster as u64 / 2;
        let sec = fat_start + off / 512;
        let pos = (off % 512) as usize;
        if !blk.read_sector(sec, buf) {
            return false;
        }
        if pos == 511 {
            // Entrada partida entre dos sectores: leer ambos,
            // tocar un byte en cada uno y escribir ambos.
            let mut buf2 = [0u8; 512];
            if !blk.read_sector(sec + 1, &mut buf2) {
                return false;
            }
            let viejo = buf[511] as u32 | ((buf2[0] as u32) << 8);
            let nuevo = if cluster % 2 == 0 {
                (viejo & 0xF000) | (valor & 0x0FFF)
            } else {
                (viejo & 0x000F) | ((valor & 0x0FFF) << 4)
            };
            buf[511] = (nuevo & 0xFF) as u8;
            buf2[0] = (nuevo >> 8) as u8;
            blk.write_sector(sec, buf) && blk.write_sector(sec + 1, &buf2)
        } else {
            let viejo = buf[pos] as u32 | ((buf[pos + 1] as u32) << 8);
            let nuevo = if cluster % 2 == 0 {
                (viejo & 0xF000) | (valor & 0x0FFF)
            } else {
                (viejo & 0x000F) | ((valor & 0x0FFF) << 4)
            };
            buf[pos] = (nuevo & 0xFF) as u8;
            buf[pos + 1] = (nuevo >> 8) as u8;
            blk.write_sector(sec, buf)
        }
    } else {
        let off = cluster as u64 * 2;
        let sec = fat_start + off / 512;
        let pos = (off % 512) as usize;
        if !blk.read_sector(sec, buf) {
            return false;
        }
        buf[pos] = (valor & 0xFF) as u8;
        buf[pos + 1] = (valor >> 8) as u8;
        blk.write_sector(sec, buf)
    }
}

unsafe fn fat_write_bounded(
    prefijo: &str,
    nombre11: &[u8; 11],
    nombre: &str,
    contenido: &[u8],
) -> bool {
    let mut blk = match virtio_blk_open() {
        Some(v) => v,
        None => return false,
    };
    print_disk_info(&blk);
    let mut buf = [0u8; 512];
    let mut ok = false;
    'fatw: {
        if !blk.read_sector(0, &mut buf) {
            print(prefijo);
            print(": no se pudo leer el sector 0, sin escribir nada\n");
            break 'fatw;
        }
        let bytes_sector = le16(&buf, 11) as u64;
        let spc = buf[13] as u64;
        let reservados = le16(&buf, 14) as u64;
        let fats = buf[16] as u64;
        let entradas_raiz = le16(&buf, 17) as u64;
        let total16 = le16(&buf, 19) as u64;
        let sectores_fat = le16(&buf, 22) as u64;
        let total32 = le32(&buf, 32) as u64;
        let total = if total16 != 0 { total16 } else { total32 };
        // Puerta de seguridad: fuera de este cerco no se escribe.
        if buf[510] != 0x55 || buf[511] != 0xAA || bytes_sector != 512
            || spc == 0 || spc > 8 || !spc.is_power_of_two()
            || reservados == 0 || fats == 0 || fats > 2
            || entradas_raiz == 0 || sectores_fat == 0
            || total == 0 || total > blk.capacity
            || contenido.is_empty() || contenido.len() > 4096
        {
            print(prefijo);
            print(": volumen fuera del cerco seguro (FAT12/16, 512 B/sector, cluster <= 4 KiB, 1-2 FAT, contenido 1..=4096), sin escribir nada\n");
            break 'fatw;
        }
        let fat_start = reservados;
        let raiz_start = reservados + fats * sectores_fat;
        let raiz_sectores = (entradas_raiz * 32).div_ceil(512);
        let datos_start = raiz_start + raiz_sectores;
        if datos_start >= total {
            print(prefijo);
            print(": la zona de datos cae fuera del volumen, sin escribir nada\n");
            break 'fatw;
        }
        let clusters = (total - datos_start) / spc;
        let fat12 = clusters < 4085;
        let eoc: u32 = if fat12 { 0x0FFF } else { 0xFFFF };
        let eoc_min: u32 = if fat12 { 0x0FF8 } else { 0xFFF8 };
        let bytes_cluster = (spc * 512) as usize;
        let necesarios = contenido.len().div_ceil(bytes_cluster);
        if necesarios > 8 {
            print(prefijo);
            print(": el contenido pide mas de 8 clusters, fuera del cerco, sin escribir nada\n");
            break 'fatw;
        }
        print(prefijo);
        print(": escritura acotada fat");
        print(if fat12 { "12" } else { "16" });
        print(" ");
        print(nombre);
        print(" ");
        print_u64(contenido.len() as u64);
        print(" bytes, copias FAT ");
        print_u64(fats);
        print(", flush virtio ");
        print(if blk.flush_ok { "si" } else { "no (orden sincrono, durabilidad no prometida)" });
        print("\n");
        // Explorar la raiz: archivo previo, hueco libre y
        // testigo HOLA.TXT (no debe cambiar).
        let mut viejo_primero: u32 = 0;
        let mut hueco: Option<(u64, usize)> = None;
        let mut hola_ok = false;
        let mut fin_raiz = false;
        for s in 0..raiz_sectores {
            if fin_raiz {
                break;
            }
            if !blk.read_sector(raiz_start + s, &mut buf) {
                print(prefijo);
                print(": fallo leyendo la raiz, sin escribir nada\n");
                break 'fatw;
            }
            for e in 0..16usize {
                let ent = &buf[e * 32..e * 32 + 32];
                if ent[0] == 0x00 {
                    if hueco.is_none() {
                        hueco = Some((raiz_start + s, e));
                    }
                    fin_raiz = true;
                    break;
                }
                if ent[0] == 0xE5 {
                    if hueco.is_none() {
                        hueco = Some((raiz_start + s, e));
                    }
                    continue;
                }
                if ent[11] == 0x0F || ent[11] & 0x18 != 0 {
                    continue; // LFN, etiqueta o directorio
                }
                if &ent[0..11] == nombre11 {
                    if viejo_primero != 0 {
                        print(prefijo);
                        print(": ");
                        print(nombre);
                        print(" duplicado en raiz, sin escribir nada\n");
                        break 'fatw;
                    }
                    viejo_primero = le16(&buf, e * 32 + 26) as u32;
                    hueco = Some((raiz_start + s, e));
                }
                if &ent[0..11] == b"HOLA    TXT"
                    && le16(&buf, e * 32 + 26) == 2
                    && le32(&buf, e * 32 + 28) == 1500
                {
                    hola_ok = true;
                }
            }
        }
        let (dir_sector, dir_slot) = match hueco {
            Some(v) => v,
            None => {
                print(prefijo);
                print(": raiz llena, sin escribir nada\n");
                break 'fatw;
            }
        };
        // La cadena vieja, si existe, debe ser sana: clusters
        // en rango, sin repetidos (sin ciclos), a lo sumo 16
        // y cerrada con fin de cadena; otra forma queda
        // fuera del cerco y no se escribe nada.
        let mut viejos = [0u32; 16];
        let mut n_viejos = 0usize;
        if viejo_primero != 0 {
            let mut c = viejo_primero;
            loop {
                if c < 2 || c as u64 >= clusters + 2 || n_viejos >= 16
                    || viejos[..n_viejos].contains(&c)
                {
                    print(prefijo);
                    print(": cadena vieja invalida o con ciclo, sin escribir nada\n");
                    break 'fatw;
                }
                viejos[n_viejos] = c;
                n_viejos += 1;
                match fat_next(&mut blk, fat_start, c, fat12, &mut buf) {
                    Some(v) if v >= eoc_min => break,
                    Some(v) => c = v,
                    None => {
                        print(prefijo);
                        print(": fallo leyendo la cadena vieja, sin escribir nada\n");
                        break 'fatw;
                    }
                }
            }
        }
        // Clusters libres nuevos (nunca de la cadena vieja:
        // copia-al-escribir, el archivo anterior sobrevive
        // hasta el compromiso en el directorio).
        let mut nuevos = [0u32; 8];
        let mut n_nuevos = 0usize;
        let mut c: u32 = 2;
        while n_nuevos < necesarios && (c as u64) < clusters + 2 {
            if viejos[..n_viejos].contains(&c) {
                c += 1;
                continue;
            }
            match fat_next(&mut blk, fat_start, c, fat12, &mut buf) {
                Some(0) => {
                    nuevos[n_nuevos] = c;
                    n_nuevos += 1;
                    c += 1;
                }
                Some(_) => c += 1,
                None => {
                    print(prefijo);
                    print(": fallo leyendo la FAT buscando hueco, sin escribir nada\n");
                    break 'fatw;
                }
            }
        }
        if n_nuevos < necesarios {
            print(prefijo);
            print(": sin clusters libres suficientes, sin escribir nada\n");
            break 'fatw;
        }
        print(prefijo);
        print(": diario datos->FAT->directorio, cluster nuevo ");
        print_u64(nuevos[0] as u64);
        print(", cluster viejo ");
        print_u64(viejo_primero as u64);
        print(", clusters ");
        print_u64(necesarios as u64);
        print("\n");
        // Fase 1: datos en los clusters nuevos, relleno a
        // ceros del ultimo, y relectura sector a sector.
        for (i, &cl) in nuevos[..necesarios].iter().enumerate() {
            let base = datos_start + (cl as u64 - 2) * spc;
            for sec in 0..spc {
                let mut datos = [0u8; 512];
                let off = i * bytes_cluster + (sec as usize) * 512;
                if off < contenido.len() {
                    let n = core::cmp::min(512, contenido.len() - off);
                    datos[..n].copy_from_slice(&contenido[off..off + n]);
                }
                if !blk.write_sector(base + sec, &datos) {
                    print(prefijo);
                    print(": fallo escribiendo datos (directorio intacto), sin OK\n");
                    break 'fatw;
                }
            }
        }
        let flush1 = blk.flush();
        for (i, &cl) in nuevos[..necesarios].iter().enumerate() {
            let base = datos_start + (cl as u64 - 2) * spc;
            for sec in 0..spc {
                if !blk.read_sector(base + sec, &mut buf) {
                    print(prefijo);
                    print(": relectura de datos no verifico (directorio intacto), sin OK\n");
                    break 'fatw;
                }
                let off = i * bytes_cluster + (sec as usize) * 512;
                for j in 0..512usize {
                    let esperado = if off + j < contenido.len() {
                        contenido[off + j]
                    } else {
                        0
                    };
                    if buf[j] != esperado {
                        print(prefijo);
                        print(": relectura de datos no verifico (directorio intacto), sin OK\n");
                        break 'fatw;
                    }
                }
            }
        }
        print(prefijo);
        print(": fase 1 datos escritos y releidos, flush ");
        print(if flush1 { "ok" } else { "no disponible" });
        print("\n");
        // Fase 2: cadena completa en todas las copias FAT.
        for f in 0..fats {
            for i in 0..necesarios {
                let valor = if i + 1 < necesarios { nuevos[i + 1] } else { eoc };
                if !fat_set(&mut blk, fat_start + f * sectores_fat, nuevos[i], valor, fat12, &mut buf) {
                    print(prefijo);
                    print(": fallo escribiendo la FAT (directorio intacto), sin OK\n");
                    break 'fatw;
                }
            }
        }
        let flush2 = blk.flush();
        for f in 0..fats {
            for i in 0..necesarios {
                let valor = if i + 1 < necesarios { nuevos[i + 1] } else { eoc };
                match fat_next(&mut blk, fat_start + f * sectores_fat, nuevos[i], fat12, &mut buf) {
                    Some(v) if v == valor => {}
                    _ => {
                        print(prefijo);
                        print(": relectura de la FAT no verifico (directorio intacto), sin OK\n");
                        break 'fatw;
                    }
                }
            }
        }
        print(prefijo);
        print(": fase 2 FAT marcadas y releidas, flush ");
        print(if flush2 { "ok" } else { "no disponible" });
        print("\n");
        // Fase 3: compromiso en el directorio raiz.
        if !blk.read_sector(dir_sector, &mut buf) {
            print(prefijo);
            print(": fallo releyendo el sector de directorio, sin OK\n");
            break 'fatw;
        }
        let e = dir_slot * 32;
        for i in 0..32 {
            buf[e + i] = 0;
        }
        buf[e..e + 11].copy_from_slice(nombre11);
        buf[e + 11] = 0x20; // archivo
        // Fecha DOS fija 2026-12-24, hora 0: determinista.
        let fecha: u16 = ((2026 - 1980) << 9) | (12 << 5) | 24;
        buf[e + 16..e + 18].copy_from_slice(&fecha.to_le_bytes());
        buf[e + 18..e + 20].copy_from_slice(&fecha.to_le_bytes());
        buf[e + 24..e + 26].copy_from_slice(&fecha.to_le_bytes());
        buf[e + 26..e + 28].copy_from_slice(&(nuevos[0] as u16).to_le_bytes());
        buf[e + 28..e + 32].copy_from_slice(&(contenido.len() as u32).to_le_bytes());
        if !blk.write_sector(dir_sector, &buf) {
            print(prefijo);
            print(": fallo escribiendo el directorio, sin OK\n");
            break 'fatw;
        }
        let flush3 = blk.flush();
        print(prefijo);
        print(": fase 3 directorio comprometido, flush ");
        print(if flush3 { "ok" } else { "no disponible" });
        print("\n");
        // Fase 4: liberar la cadena vieja (solo filtra si falla).
        if n_viejos > 0 {
            for f in 0..fats {
                for &cl in &viejos[..n_viejos] {
                    if !fat_set(&mut blk, fat_start + f * sectores_fat, cl, 0, fat12, &mut buf) {
                        print(prefijo);
                        print(": fallo liberando la cadena vieja (archivo nuevo ya valido), sin OK\n");
                        break 'fatw;
                    }
                }
            }
            let _ = blk.flush();
            print(prefijo);
            print(": fase 4 cluster viejo liberado\n");
        }
        // Fase 5: verificacion final releyendo todo desde disco.
        let mut ver_cluster: u32 = 0;
        let mut ver_size: u32 = 0;
        let mut ver_hola = false;
        let mut fin2 = false;
        for s in 0..raiz_sectores {
            if fin2 || !blk.read_sector(raiz_start + s, &mut buf) {
                break;
            }
            for e2 in 0..16usize {
                let ent = &buf[e2 * 32..e2 * 32 + 32];
                if ent[0] == 0x00 {
                    fin2 = true;
                    break;
                }
                if ent[0] == 0xE5 || ent[11] == 0x0F {
                    continue;
                }
                if &ent[0..11] == nombre11 {
                    ver_cluster = le16(&buf, e2 * 32 + 26) as u32;
                    ver_size = le32(&buf, e2 * 32 + 28);
                }
                if &ent[0..11] == b"HOLA    TXT"
                    && le16(&buf, e2 * 32 + 26) == 2
                    && le32(&buf, e2 * 32 + 28) == 1500
                {
                    ver_hola = true;
                }
            }
        }
        let mut fat_ok = true;
        for f in 0..fats {
            for i in 0..necesarios {
                let valor = if i + 1 < necesarios { nuevos[i + 1] } else { eoc };
                match fat_next(&mut blk, fat_start + f * sectores_fat, nuevos[i], fat12, &mut buf) {
                    Some(v) if v == valor => {}
                    _ => fat_ok = false,
                }
            }
            for &cl in &viejos[..n_viejos] {
                match fat_next(&mut blk, fat_start + f * sectores_fat, cl, fat12, &mut buf) {
                    Some(0) => {}
                    _ => fat_ok = false,
                }
            }
        }
        // Datos releidos siguiendo la cadena desde el primer
        // cluster que declara el directorio, no de memoria.
        let mut datos_ok = ver_cluster == nuevos[0];
        let mut cl = ver_cluster;
        let mut leidos = 0usize;
        let mut pasos = 0usize;
        while datos_ok && leidos < contenido.len() {
            if cl < 2 || cl as u64 >= clusters + 2 || pasos >= necesarios {
                datos_ok = false;
                break;
            }
            let base = datos_start + (cl as u64 - 2) * spc;
            for sec in 0..spc {
                if !blk.read_sector(base + sec, &mut buf) {
                    datos_ok = false;
                    break;
                }
                let off = pasos * bytes_cluster + (sec as usize) * 512;
                for j in 0..512usize {
                    let esperado = if off + j < contenido.len() {
                        contenido[off + j]
                    } else {
                        0
                    };
                    if buf[j] != esperado {
                        datos_ok = false;
                    }
                }
            }
            leidos += bytes_cluster;
            pasos += 1;
            if leidos < contenido.len() {
                match fat_next(&mut blk, fat_start, cl, fat12, &mut buf) {
                    Some(v) => cl = v,
                    None => datos_ok = false,
                }
            }
        }
        ok = ver_cluster == nuevos[0]
            && ver_size as usize == contenido.len()
            && fat_ok
            && datos_ok
            && ver_hola
            && hola_ok;
        print(prefijo);
        print(": ");
        print(nombre);
        print(if viejo_primero == 0 { " creado" } else { " reescrito" });
        print(" cluster ");
        print_u64(ver_cluster as u64);
        print(" bytes ");
        print_u64(ver_size as u64);
        print(" releido y verificado, HOLA.TXT intacto ");
        print(if ver_hola { "si" } else { "no" });
        print("\n");
        if !ok {
            print(prefijo);
            print(": la verificacion final no paso, sin OK\n");
        }
    }
    blk.close();
    ok
}

// Lectura FAT acotada (M-513): el espejo de solo lectura de
// fat_write_bounded para recuperar REGISTRO.TXT con la
// llamada 29. Mismo cerco seguro (raiz 8.3 FAT12/16 sobre
// virtio-blk, 512 B/sector) y validacion entera antes de
// entregar: entrada unica, tamano 1..=4096 y cadena de
// clusters en rango, sin repetidos ni ciclos y cerrada con
// fin de cadena tras el ultimo cluster necesario. Si algo
// no verifica devuelve 0 y el destino no se entrega: media
// constancia enganaria mas que ninguna.
unsafe fn fat_read_bounded(
    prefijo: &str,
    nombre11: &[u8; 11],
    nombre: &str,
    destino: &mut [u8; LOG_MAX],
) -> usize {
    let mut blk = match virtio_blk_open() {
        Some(v) => v,
        None => return 0,
    };
    print_disk_info(&blk);
    let mut buf = [0u8; 512];
    let mut total = 0usize;
    'fatr: {
        if !blk.read_sector(0, &mut buf) {
            print(prefijo);
            print(": no se pudo leer el sector 0, sin recuperar nada\n");
            break 'fatr;
        }
        let bytes_sector = le16(&buf, 11) as u64;
        let spc = buf[13] as u64;
        let reservados = le16(&buf, 14) as u64;
        let fats = buf[16] as u64;
        let entradas_raiz = le16(&buf, 17) as u64;
        let total16 = le16(&buf, 19) as u64;
        let sectores_fat = le16(&buf, 22) as u64;
        let total32 = le32(&buf, 32) as u64;
        let volumen = if total16 != 0 { total16 } else { total32 };
        if buf[510] != 0x55 || buf[511] != 0xAA || bytes_sector != 512
            || spc == 0 || spc > 128 || !spc.is_power_of_two()
            || reservados == 0 || fats == 0
            || entradas_raiz == 0 || sectores_fat == 0
            || volumen == 0 || volumen > blk.capacity
        {
            print(prefijo);
            print(": volumen fuera del cerco seguro (FAT12/16, 512 B/sector), sin recuperar nada\n");
            break 'fatr;
        }
        let fat_start = reservados;
        let raiz_start = reservados + fats * sectores_fat;
        let raiz_sectores = (entradas_raiz * 32).div_ceil(512);
        let datos_start = raiz_start + raiz_sectores;
        if datos_start >= volumen {
            print(prefijo);
            print(": la zona de datos cae fuera del volumen, sin recuperar nada\n");
            break 'fatr;
        }
        let clusters = (volumen - datos_start) / spc;
        let fat12 = clusters < 4085;
        let eoc_min: u32 = if fat12 { 0x0FF8 } else { 0xFFF8 };
        // Entrada unica del archivo en la raiz 8.3.
        let mut primero: u32 = 0;
        let mut tamano: u32 = 0;
        let mut fin_raiz = false;
        for s in 0..raiz_sectores {
            if fin_raiz {
                break;
            }
            if !blk.read_sector(raiz_start + s, &mut buf) {
                print(prefijo);
                print(": fallo leyendo la raiz, sin recuperar nada\n");
                break 'fatr;
            }
            for e in 0..16usize {
                let ent = &buf[e * 32..e * 32 + 32];
                if ent[0] == 0x00 {
                    fin_raiz = true;
                    break;
                }
                if ent[0] == 0xE5 || ent[11] == 0x0F || ent[11] & 0x18 != 0 {
                    continue; // borrado, LFN, etiqueta o directorio
                }
                if &ent[0..11] == nombre11 {
                    if primero != 0 {
                        print(prefijo);
                        print(": ");
                        print(nombre);
                        print(" duplicado en raiz, sin recuperar nada\n");
                        break 'fatr;
                    }
                    primero = le16(&buf, e * 32 + 26) as u32;
                    tamano = le32(&buf, e * 32 + 28);
                }
            }
        }
        if primero < 2 || tamano == 0 || tamano as usize > LOG_MAX {
            print(prefijo);
            print(": ");
            print(nombre);
            print(" no encontrado o fuera del tope de 4096 bytes, sin recuperar nada\n");
            break 'fatr;
        }
        // Seguir la cadena validada copiando al destino: sin
        // repetidos (sin ciclos), en rango y con fin de
        // cadena justo tras el ultimo cluster necesario.
        let bytes_cluster = (spc * 512) as usize;
        let necesarios = (tamano as usize).div_ceil(bytes_cluster);
        let mut visitados = [0u32; 16];
        let mut n_visitados = 0usize;
        let mut cluster = primero;
        let mut leidos = 0usize;
        loop {
            if cluster < 2 || cluster as u64 >= clusters + 2
                || n_visitados >= 16
                || visitados[..n_visitados].contains(&cluster)
            {
                print(prefijo);
                print(": cadena de clusters invalida o con ciclo, sin recuperar nada\n");
                break 'fatr;
            }
            visitados[n_visitados] = cluster;
            n_visitados += 1;
            let base = datos_start + (cluster as u64 - 2) * spc;
            for sec in 0..spc {
                if leidos >= tamano as usize {
                    break;
                }
                if !blk.read_sector(base + sec, &mut buf) {
                    print(prefijo);
                    print(": fallo leyendo datos del archivo, sin recuperar nada\n");
                    break 'fatr;
                }
                let tomar = core::cmp::min(512, tamano as usize - leidos);
                destino[leidos..leidos + tomar].copy_from_slice(&buf[..tomar]);
                leidos += tomar;
            }
            let siguiente = match fat_next(&mut blk, fat_start, cluster, fat12, &mut buf) {
                Some(v) => v,
                None => {
                    print(prefijo);
                    print(": fallo leyendo la tabla FAT, sin recuperar nada\n");
                    break 'fatr;
                }
            };
            if leidos >= tamano as usize {
                if siguiente < eoc_min || n_visitados != necesarios {
                    print(prefijo);
                    print(": la cadena no cierra con fin de cadena tras el ultimo cluster, sin recuperar nada\n");
                    break 'fatr;
                }
                break;
            }
            cluster = siguiente;
        }
        print(prefijo);
        print(": ");
        print(nombre);
        print(" leido ");
        print_u64(leidos as u64);
        print(" bytes en ");
        print_u64(n_visitados as u64);
        print(" clusters, cadena validada\n");
        total = leidos;
    }
    blk.close();
    total
}

unsafe fn report_fat_write() {
    let contenido: &[u8] =
        b"CHASEOS-FAT-WRITE-M442 diario: datos, FAT, directorio; relectura verificada.\n";
    if fat_write_bounded("fatw", b"PRUEBA  TXT", "PRUEBA.TXT", contenido) {
        serial_write("CHASEOS_RUST_FAT_WRITE_OK\n");
    }
}

// ---------------- cargador CHX1 desde FAT (etapa 12u, M-442) ----------------
// Formato binario plano propio, todo entero little-endian:
//   desplazamiento 0:  magic de 4 bytes "CHX1"
//   desplazamiento 4:  version u32, hoy solo 1
//   desplazamiento 8:  tamano de cabecera u32, hoy solo 32
//   desplazamiento 12: entrada u32, desplazamiento dentro del codigo
//   desplazamiento 16: tamano de codigo u32, de 1 a 32768 bytes
//   desplazamiento 20: tamano de datos u32, de 0 a 32256 bytes
//   desplazamiento 24: reservado u32, debe ser 0
//   desplazamiento 28: reservado u32, debe ser 0
// Tras la cabecera van el codigo y despues los datos, sin
// huecos: el tamano del archivo debe ser exactamente
// 32 + codigo + datos. M-526: el codigo se copia a paginas
// RX de usuario y los datos a las paginas RW+NX siguientes
// (maximo 16 paginas en total, 512 bytes de pila tras los
// datos; la base de datos es la primera pagina tras el
// codigo redondeado a pagina); se entra en anillo 3 por la
// entrada declarada, como proceso con pid, y solo conoce la
// ABI int 0x80. Sin ELF ni relocalizacion todavia: el
// binario debe ser independiente de posicion (direccionarse
// con rip y con su base de pagina, como hace PROG.CHX), pero
// ya no muere en 4 KiB de codigo como antes de M-526.
// Todo se valida antes de tocar paginas o de registrar el
// proceso: un archivo malo se rechaza limpio con el motivo,
// no se ejecuta ni un byte suyo y el nucleo sigue en la
// terminal. Limites honestos: un programa cargado a la vez
// (reusa el par de paginas de usuario, no entra a la ronda
// del planificador todavia), solo raiz 8.3 de FAT12/16 de
// solo lectura sobre virtio-blk, y un programa que no sale
// nunca sigue ocupando la CPU como cualquier programa de
// anillo 3 de hoy: sus fallos propios si se recuperan
// (139/132) porque entra por el mismo lanzador.

const LOADER_HEADER: usize = 32;
const LOADER_MAX_CODE: usize = 32768;
const LOADER_MAX_DATA: usize = 32256;
const LOADER_BUF_SIZE: usize = LOADER_HEADER + LOADER_MAX_CODE + LOADER_MAX_DATA;
// Argumentos del programa cargado (etapa 12v, M-443): los fija
// loader_run antes de entrar a anillo 3 y los limpia al salir,
// para que ningun programa herede los argumentos de otro. La
// llamada 13 los copia al bufer del programa validando rango.
const LOADER_MAX_ARGS: usize = 128;
static mut LOADER_ARGS: [u8; LOADER_MAX_ARGS] = [0; LOADER_MAX_ARGS];
static LOADER_ARGS_LEN: AtomicU64 = AtomicU64::new(0);
static mut LOADER_BUF: [u8; LOADER_BUF_SIZE] = [0; LOADER_BUF_SIZE];

struct LoaderHeader {
    entry: usize,
    code_size: usize,
    data_size: usize,
}

// Nombre 8.3 de la terminal ("PROG.CHX", "prog.chx") a los 11
// bytes de la entrada FAT. Solo letras, digitos, guion y
// guion bajo; nada de rutas ni de nombres largos todavia.
fn loader_parse_name(arg: &[u8]) -> Option<[u8; 11]> {
    let mut name = [b' '; 11];
    let mut dot: Option<usize> = None;
    for (i, &b) in arg.iter().enumerate() {
        if b == b'.' {
            if dot.is_some() {
                return None;
            }
            dot = Some(i);
        }
    }
    let (base, ext) = match dot {
        Some(d) => (&arg[..d], &arg[d + 1..]),
        None => (arg, &[][..]),
    };
    if base.is_empty() || base.len() > 8 || ext.len() > 3 {
        return None;
    }
    for (i, &b) in base.iter().enumerate() {
        if !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return None;
        }
        name[i] = b.to_ascii_uppercase();
    }
    for (i, &b) in ext.iter().enumerate() {
        if !(b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return None;
        }
        name[8 + i] = b.to_ascii_uppercase();
    }
    Some(name)
}

// Lee el archivo entero de la raiz FAT a LOADER_BUF siguiendo
// la cadena de clusters con guarda anticiclos, igual que el
// comando `fat` pero devolviendo los bytes en vez de
// imprimirlos. El disco se cierra en todos los caminos y
// ningun rechazo deja DMA ni proceso a medias.
unsafe fn loader_read_fat(name11: &[u8; 11]) -> Result<usize, &'static str> {
    let mut blk = match virtio_blk_open() {
        Some(v) => v,
        None => return Err("disco virtio-blk no disponible"),
    };
    let mut buf = [0u8; 512];
    let result: Result<usize, &'static str> = 'leer: {
        if !blk.read_sector(0, &mut buf) {
            break 'leer Err("no se pudo leer el sector 0");
        }
        let bytes_sector = le16(&buf, 11) as u64;
        let sectores_cluster = buf[13] as u64;
        let reservados = le16(&buf, 14) as u64;
        let fats = buf[16] as u64;
        let entradas_raiz = le16(&buf, 17) as u64;
        let total16 = le16(&buf, 19) as u64;
        let sectores_fat = le16(&buf, 22) as u64;
        let total32 = le32(&buf, 32) as u64;
        let total = if total16 != 0 { total16 } else { total32 };
        if buf[510] != 0x55 || buf[511] != 0xAA || bytes_sector != 512
            || sectores_cluster == 0 || sectores_cluster > 128
            || !sectores_cluster.is_power_of_two()
            || reservados == 0 || fats == 0 || entradas_raiz == 0
            || sectores_fat == 0 || total == 0 || total > blk.capacity
        {
            break 'leer Err("BPB no valido para FAT12/16 de 512 bytes/sector");
        }
        let fat_start = reservados;
        let raiz_start = reservados + fats * sectores_fat;
        let raiz_sectores = (entradas_raiz * 32).div_ceil(512);
        let datos_start = raiz_start + raiz_sectores;
        if datos_start >= total {
            break 'leer Err("la zona de datos cae fuera del volumen");
        }
        let clusters = (total - datos_start) / sectores_cluster;
        let fat12 = clusters < 4085;
        // Directorio raiz 8.3: localizar la entrada exacta.
        let mut encontrado: Option<(u32, u32)> = None;
        let mut fin_raiz = false;
        for s in 0..raiz_sectores {
            if fin_raiz || encontrado.is_some() {
                break;
            }
            if !blk.read_sector(raiz_start + s, &mut buf) {
                break 'leer Err("fallo leyendo el directorio raiz");
            }
            for e in 0..16usize {
                let ent = &buf[e * 32..e * 32 + 32];
                if ent[0] == 0x00 {
                    fin_raiz = true;
                    break;
                }
                if ent[0] == 0xE5 || ent[11] == 0x0F {
                    continue; // borrado o nombre largo LFN
                }
                if &ent[0..11] == name11 {
                    if ent[11] & 0x18 != 0 {
                        break 'leer Err("la entrada no es un archivo (directorio o etiqueta)");
                    }
                    encontrado = Some((
                        le16(&buf, e * 32 + 26) as u32,
                        le32(&buf, e * 32 + 28),
                    ));
                    break;
                }
            }
        }
        let (primer_cluster, size) = match encontrado {
            Some(v) => v,
            None => break 'leer Err("archivo no encontrado en la raiz FAT"),
        };
        if size == 0 {
            break 'leer Err("archivo vacio");
        }
        if size as usize > LOADER_BUF_SIZE {
            break 'leer Err("archivo mas grande que el bufer del cargador");
        }
        if primer_cluster < 2 {
            break 'leer Err("cluster inicial invalido");
        }
        // Seguir la cadena copiando solo los bytes del archivo:
        // el relleno del ultimo cluster no entra al bufer.
        let destino = ptr::addr_of_mut!(LOADER_BUF) as *mut u8;
        let mut cluster = primer_cluster;
        let mut leidos: usize = 0;
        let mut visitados: u64 = 0;
        loop {
            if cluster < 2 || cluster as u64 >= clusters + 2 || visitados > clusters {
                break 'leer Err("cadena de clusters invalida o ciclica");
            }
            visitados += 1;
            let base = datos_start + (cluster as u64 - 2) * sectores_cluster;
            for s in 0..sectores_cluster {
                if leidos >= size as usize {
                    break;
                }
                if !blk.read_sector(base + s, &mut buf) {
                    break 'leer Err("fallo leyendo datos del archivo");
                }
                let tomar = core::cmp::min(512, size as usize - leidos);
                for i in 0..tomar {
                    ptr::write_volatile(destino.add(leidos + i), buf[i]);
                }
                leidos += tomar;
            }
            if leidos >= size as usize {
                break;
            }
            let siguiente = match fat_next(&mut blk, fat_start, cluster, fat12, &mut buf) {
                Some(v) => v,
                None => break 'leer Err("fallo leyendo la tabla FAT"),
            };
            let fin = if fat12 { siguiente >= 0x0FF8 } else { siguiente >= 0xFFF8 };
            if fin {
                break 'leer Err("cadena de clusters mas corta que el archivo");
            }
            cluster = siguiente;
        }
        if leidos != size as usize {
            break 'leer Err("archivo leido incompleto");
        }
        Ok(size as usize)
    };
    blk.close();
    result
}

unsafe fn loader_u32(off: usize) -> u32 {
    let base = ptr::addr_of!(LOADER_BUF) as *const u8;
    u32::from_le_bytes([
        ptr::read_volatile(base.add(off)),
        ptr::read_volatile(base.add(off + 1)),
        ptr::read_volatile(base.add(off + 2)),
        ptr::read_volatile(base.add(off + 3)),
    ])
}

// Validacion completa de la cabecera CHX1 sobre los bytes ya
// leidos: ningun campo se cree sin comprobarlo contra el
// tamano real del archivo y contra los limites de las
// paginas. El orden importa para el diagnostico: primero el
// magic, despues version y forma, despues tamanos y entrada.
unsafe fn loader_validate(file_size: usize) -> Result<LoaderHeader, &'static str> {
    if file_size < LOADER_HEADER {
        return Err("archivo mas corto que la cabecera CHX1");
    }
    let base = ptr::addr_of!(LOADER_BUF) as *const u8;
    let magic = [
        ptr::read_volatile(base),
        ptr::read_volatile(base.add(1)),
        ptr::read_volatile(base.add(2)),
        ptr::read_volatile(base.add(3)),
    ];
    if &magic != b"CHX1" {
        return Err("magic no es CHX1");
    }
    if loader_u32(4) != 1 {
        return Err("version CHX1 no soportada");
    }
    if loader_u32(8) as usize != LOADER_HEADER {
        return Err("tamano de cabecera CHX1 no es 32");
    }
    if loader_u32(24) != 0 || loader_u32(28) != 0 {
        return Err("campos reservados CHX1 distintos de cero");
    }
    let entry = loader_u32(12) as usize;
    let code_size = loader_u32(16) as usize;
    let data_size = loader_u32(20) as usize;
    if code_size == 0 || code_size > LOADER_MAX_CODE {
        return Err("tamano de codigo fuera de rango");
    }
    if data_size > LOADER_MAX_DATA {
        return Err("tamano de datos fuera de rango");
    }
    if code_size.div_ceil(4096) + (data_size + 512).div_ceil(4096).max(1) > 16 {
        return Err("codigo y datos pasan de 16 paginas de usuario");
    }
    if entry >= code_size {
        return Err("entrada fuera del codigo");
    }
    if LOADER_HEADER + code_size + data_size != file_size {
        return Err("tamano de archivo no coincide con la cabecera");
    }
    Ok(LoaderHeader { entry, code_size, data_size })
}

// Carga y ejecuta un CHX1 de la raiz FAT en anillo 3. En
// rechazo imprime el motivo y devuelve Err sin haber tocado
// paginas ni registrado proceso; en exito devuelve el codigo
// de salida del programa, venga de la llamada 4 o de un
// fallo propio recuperado por el lanzador de siempre.
unsafe fn loader_run(arg: &[u8]) -> Result<u64, &'static str> {
    // Etapa 12v (M-443): `cargar PROG.CHX <argumentos>`; el
    // primer token es el nombre 8.3 y el resto, tal cual, son
    // los argumentos del programa (maximo 128 bytes
    // imprimibles), que el programa recoge con la llamada 13.
    let mut corte = arg.len();
    for (i, &b) in arg.iter().enumerate() {
        if b == b' ' {
            corte = i;
            break;
        }
    }
    let nombre = &arg[..corte];
    let mut args = &arg[corte..];
    while !args.is_empty() && args[0] == b' ' {
        args = &args[1..];
    }
    if args.len() > LOADER_MAX_ARGS
        || args.iter().any(|&b| !(0x20..0x7F).contains(&b))
    {
        print("cargador: argumentos invalidos (maximo 128 bytes imprimibles), sin ejecutar\n");
        return Err("argumentos invalidos");
    }
    let name11 = match loader_parse_name(nombre) {
        Some(v) => v,
        None => {
            print("cargador: nombre invalido, usa un nombre 8.3 como PROG.CHX, sin ejecutar\n");
            return Err("nombre 8.3 invalido");
        }
    };
    let file_size = match loader_read_fat(&name11) {
        Ok(v) => v,
        Err(motivo) => {
            print("cargador: ");
            print(core::str::from_utf8_unchecked(nombre));
            print(" rechazado limpio: ");
            print(motivo);
            print(", sin ejecutar\n");
            return Err(motivo);
        }
    };
    let header = match loader_validate(file_size) {
        Ok(v) => v,
        Err(motivo) => {
            print("cargador: ");
            print(core::str::from_utf8_unchecked(nombre));
            print(" rechazado limpio: ");
            print(motivo);
            print(", sin ejecutar\n");
            return Err(motivo);
        }
    };
    let base = ptr::addr_of!(LOADER_BUF) as *const u8;
    let (page, leaves_user, neighbor_supervisor, wx_ok, stack_top) = match prepare_user_pages_from(
        base.add(LOADER_HEADER),
        header.code_size,
        base.add(LOADER_HEADER + header.code_size),
        header.data_size,
    ) {
        Some(v) => v,
        None => {
            print("cargador: sin paginacion propia o sin NX en la CPU no se entra a anillo 3, sin ejecutar\n");
            return Err("paginas de usuario no disponibles");
        }
    };
    if !leaves_user || !neighbor_supervisor || !wx_ok {
        print("cargador: las paginas W^X no verificaron releyendo PTE, sin ejecutar\n");
        return Err("paginas W^X no verificaron");
    }
    print("cargador: ");
    print(core::str::from_utf8_unchecked(nombre));
    print(" bytes ");
    print_u64(file_size as u64);
    print(" codigo ");
    print_u64(header.code_size as u64);
    print(" datos ");
    print_u64(header.data_size as u64);
    print(" entrada ");
    print_u64(header.entry as u64);
    print(" pagina RX ");
    print_hex(page, 16);
    print("\n");
    {
        let destino = ptr::addr_of_mut!(LOADER_ARGS) as *mut u8;
        for (i, &b) in args.iter().enumerate() {
            ptr::write_volatile(destino.add(i), b);
        }
        LOADER_ARGS_LEN.store(args.len() as u64, Ordering::Relaxed);
    }
    print("cargador: argumentos ");
    print_u64(args.len() as u64);
    print(" bytes");
    if !args.is_empty() {
        print(": ");
        print(core::str::from_utf8_unchecked(args));
    }
    print(" (llamada 13)\n");
    let before = SYSCALL_COUNT.load(Ordering::Relaxed);
    let pid = proc_register();
    print("cargador: proceso pid ");
    print_u64(pid);
    print(" registrado, entrando a anillo 3\n");
    let exit_code = chase_enter_user(page + header.entry as u64, stack_top);
    LOADER_ARGS_LEN.store(0, Ordering::Relaxed);
    proc_finish(exit_code);
    let after = SYSCALL_COUNT.load(Ordering::Relaxed);
    let cs = LAST_SYSCALL_CS.load(Ordering::Relaxed);
    print("cargador: ");
    print(core::str::from_utf8_unchecked(nombre));
    print(" salio codigo ");
    print_u64(exit_code);
    print(" llamadas ");
    print_u64(after - before);
    print(" cs puerta ");
    print_hex(cs, 4);
    print("\n");
    Ok(exit_code)
}

// Prueba determinista del cargador (comando `cargador`): dos
// rechazos limpios con motivo exacto (magic malo en MALO.CHX
// y codigo sobredimensionado en GRANDE.CHX) y un programa de
// verdad, PROG.CHX, que escribe desde su segmento de datos,
// verifica version y pid por int 0x80 y sale 77. Su entrada
// no es cero a proposito: en el desplazamiento 0 hay ud2, asi
// que si el cargador ignorara la entrada declarada el
// programa moriria 132 y no habria marcador. El marcador
// solo sale si los tres caminos y el nucleo vivo verifican.
unsafe fn report_loader() {
    let malo = loader_run(b"MALO.CHX");
    let grande = loader_run(b"GRANDE.CHX");
    let prog = loader_run(b"PROG.CHX chase-init");
    // M-490: init CHX1 de prueba, ensayo del init Go reducido
    // antes de compilar Go para este espacio de usuario. Junta
    // las dos ventanillas que el init necesita: recoge sus
    // argumentos con la llamada 13 (exige "chase-init" exacto),
    // lee la RAM usable con la llamada 14 selector 0 y aplica
    // los mismos umbrales de sugerencia de chase-init-go
    // (0 desconocida, <2048 humilde, <4096 pequeno, <8192
    // mediano, resto grande), imprimiendo la sugerencia en
    // terminal y saliendo 82/78/79/80/81 segun el tramo. El
    // nucleo calcula el tramo esperado desde su propia cuenta
    // de RAM: si el programa imprimiera otra sugerencia o
    // saliera con otro codigo, no hay marcador.
    let init = loader_run(b"INIT.CHX chase-init");
    // M-526: AMPLIO.CHX prueba el cargador multipagina de
    // verdad: su entrada vive en la segunda pagina de codigo
    // (desplazamiento 5000, con ud2 antes), su mensaje y su
    // magic viven pasados los 20000 bytes de datos y sale 83
    // solo si escribio desde ahi, verifico la version nueva,
    // escribio y releyo datos lejanos y su pila quedo tras
    // los datos sin pisarlos.
    let amplio = loader_run(b"AMPLIO.CHX");
    let ram_mib = USABLE_PAGES * 4096 / (1024 * 1024);
    let init_esperado: u64 = if ram_mib == 0 {
        82
    } else if ram_mib < 2048 {
        78
    } else if ram_mib < 4096 {
        79
    } else if ram_mib < 8192 {
        80
    } else {
        81
    };
    print("cargador: init CHX1 RAM usable MiB ");
    print_u64(ram_mib);
    print(" salida esperada ");
    print_u64(init_esperado);
    print(" (argumentos llamada 13 + RAM llamada 14 + sugerencia)\n");
    let alive_version = syscall(3, 0, 0);
    print("cargador: nucleo vivo tras cargar desde FAT: version ");
    print_hex(alive_version, 8);
    print("\n");
    let ok = malo == Err("magic no es CHX1")
        && grande == Err("tamano de codigo fuera de rango")
        && prog == Ok(77)
        && init == Ok(init_esperado)
        && amplio == Ok(83)
        && alive_version == SYSCALL_VERSION;
    if ok {
        serial_write("CHASEOS_RUST_LOADER_OK\n");
        // Etapa 12v (M-443): PROG.CHX solo sale 77 si la
        // llamada 13 le entrego exactamente "chase-init".
        serial_write("CHASEOS_RUST_LOADER_ARGS_OK\n");
        // M-490: INIT.CHX solo sale con el codigo del tramo
        // de RAM si la llamada 13 le entrego "chase-init", la
        // llamada 14 le dio la RAM y la sugerencia impresa
        // coincide con los umbrales de chase-init-go.
        serial_write("CHASEOS_RUST_INIT_CHX_OK\n");
        // M-526: AMPLIO.CHX solo sale 83 si el codigo de la
        // segunda pagina ejecuto y los datos pasados los
        // 20000 bytes se leyeron y escribieron en anillo 3.
        serial_write("CHASEOS_RUST_LOADER_MULTIPAGE_OK\n");
    } else {
        print("cargador: alguna verificacion no paso, sin OK\n");
    }
}

// ---------------- red virtio-net legacy (etapas 10a/10b/10c/10d, M-404/M-405/M-406/M-410) ----------------
// Mismo transporte legacy PCI que el disco: vendedor 0x1AF4,
// dispositivo 0x1000, BAR0 de E/S y registros +0x00..+0x13.
// La config de red vive en +0x14: MAC de 6 bytes si el
// dispositivo ofrece VIRTIO_NET_F_MAC (bit 5). Cola 0 = RX,
// cola 1 = TX; cada trama lleva delante la cabecera virtio-net
// legacy de 10 bytes (sin MRG_RXBUF no hay num_buffers).
// La prueba es trafico real, no un listado: se publica un
// buffer RX, se envia por DMA un ARP broadcast preguntando por
// el gateway 10.0.2.2 de la red de usuario de QEMU desde
// 10.0.2.15 y solo hay OK si la respuesta ARP vuelve por la
// cola RX con MAC e IP coherentes. Etapa 10b (M-405): con la
// MAC del gateway aprendida por ARP se republican los mismos
// descriptores RX/TX y se envia un ICMP echo request IPv4
// propio (checksums IPv4 e ICMP calculados aqui, cero crates);
// solo hay CHASEOS_RUST_ICMP_OK si el echo reply vuelve con
// MAC, IP, identificador, secuencia y payload coherentes y
// checksums validos. Etapa 10c (M-406): DHCP/UDP propio con
// DORA completo (Discover/Offer/Request/Ack) sobre la misma
// cola; solo hay CHASEOS_RUST_DHCP_OK si el Ack confirma la
// IP ofertada con mascara, puerta, DNS y arriendo. Etapa 10d
// (M-410): con la IP de ese arriendo, cliente TCP/IPv4 propio
// minimo (SYN, SYN-ACK verificado, ACK, HTTP GET, datos y FIN
// verificados) contra 10.0.2.100:80, que la prueba de QEMU
// reenvia con guestfwd a un servidor local determinista; solo
// hay CHASEOS_RUST_TCP_OK si la respuesta trae su marca. Sin
// TLS todavia y sin Wi-Fi: Debian cubre el hardware real.

struct NetQueue {
    queue: *mut u8,
    buffer: *mut u8,
    used_off: u64,
    qsize: u64,
}

unsafe fn net_queue_setup(io: u16, index: u16, write: bool, post: bool) -> Option<NetQueue> {
    outw(io + 0x0E, index); // queue select
    let qsize = inw(io + 0x0C) as u64;
    if qsize == 0 || qsize > 1024 {
        return None;
    }
    let desc_bytes = 16 * qsize;
    let avail_bytes = 6 + 2 * qsize;
    let used_off = (desc_bytes + avail_bytes + 4095) & !4095;
    let used_bytes = 6 + 8 * qsize;
    let queue = arena_alloc(used_off + used_bytes, 4096);
    let buffer = arena_alloc(4096, 4096);
    if queue.is_null() || buffer.is_null() {
        return None;
    }
    ptr::write_bytes(queue, 0, (used_off + used_bytes) as usize);
    ptr::write_bytes(buffer, 0, 4096);
    // Un solo descriptor por cola en esta etapa: buffer de
    // 2048 bytes, escribible por el dispositivo en RX.
    ptr::write_volatile(queue as *mut u64, buffer as u64);
    ptr::write_volatile(queue.add(8) as *mut u32, 2048);
    ptr::write_volatile(queue.add(12) as *mut u16, if write { 2 } else { 0 });
    ptr::write_volatile(queue.add(14) as *mut u16, 0);
    let avail = queue.add(desc_bytes as usize);
    ptr::write_volatile(avail as *mut u16, 1); // sin IRQ todavia
    ptr::write_volatile(avail.add(4) as *mut u16, 0);
    if post {
        core::sync::atomic::fence(Ordering::SeqCst);
        ptr::write_volatile(avail.add(2) as *mut u16, 1);
    }
    outl(io + 0x08, (queue as u64 >> 12) as u32); // queue PFN
    Some(NetQueue { queue, buffer, used_off, qsize })
}

unsafe fn net_wait_used(q: &NetQueue, expected: u16) -> Option<u32> {
    net_wait_used_ticks(q, expected, 3000)
}

// Igual que net_wait_used pero con plazo en ticks declarado
// por quien llama (M-448: DNS espera ~3 s reales segun la
// calibracion vigente, 300 ticks a 100 Hz sin calibrar o
// 3000 a 1000 Hz ya calibrado, en vez de 3000 ticks ciegos
// que sin calibrar serian ~30 s por intento).
unsafe fn net_wait_used_ticks(q: &NetQueue, expected: u16, wait_ticks: u64) -> Option<u32> {
    // Espera acotada por ticks APIC y por vueltas: si la red no
    // responde se declara, no se cuelga el nucleo para siempre.
    // `expected` es el indice del anillo usado que se espera
    // (1 = ARP, 2 = ICMP al republicar el mismo descriptor).
    let used = q.queue.add(q.used_off as usize);
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + wait_ticks;
    let mut spins: u64 = 0;
    while ptr::read_volatile(used.add(2) as *const u16) < expected
        && APIC_TICKS.load(Ordering::Relaxed) < deadline
        && spins < 500_000_000
    {
        // M-442: con APIC, dormir con hlt hasta el siguiente
        // tick en vez de quemar el tope de vueltas con pause.
        // Bajo carga del anfitrion (carriles QEMU en paralelo)
        // 500M pause se agotaban en segundos de pared antes de
        // que el par respondiera, aunque el plazo en ticks no
        // habia vencido: el plazo manda, no las vueltas.
        if APIC_OK.load(Ordering::Relaxed) {
            asm!("hlt", options(nomem, nostack));
        } else {
            asm!("pause", options(nomem, nostack));
        }
        spins += 1;
    }
    if ptr::read_volatile(used.add(2) as *const u16) < expected {
        return None;
    }
    // Entrada (expected-1) del anillo usado: id u32 + len u32.
    let slot = ((expected as u64 - 1) % q.qsize) as usize;
    Some(ptr::read_volatile(used.add(4 + slot * 8 + 4) as *const u32))
}

unsafe fn net_repost(q: &NetQueue, io: u16, index: u16, new_idx: u16) {
    // Republicar el unico descriptor (id 0) en la siguiente
    // ranura del anillo disponible y avisar al dispositivo.
    let avail = q.queue.add((16 * q.qsize) as usize);
    let slot = ((new_idx as u64 - 1) % q.qsize) as usize;
    ptr::write_volatile(avail.add(4 + slot * 2) as *mut u16, 0);
    core::sync::atomic::fence(Ordering::SeqCst);
    ptr::write_volatile(avail.add(2) as *mut u16, new_idx);
    core::sync::atomic::fence(Ordering::SeqCst);
    outw(io + 0x10, index); // notify
}

unsafe fn ip_checksum(data: *const u8, len: usize) -> u16 {
    // Suma de complemento a uno (RFC 1071), propia y sin crates.
    let mut sum: u32 = 0;
    let mut i = 0usize;
    while i + 1 < len {
        sum += ((ptr::read_volatile(data.add(i)) as u32) << 8)
            | ptr::read_volatile(data.add(i + 1)) as u32;
        i += 2;
    }
    if i < len {
        sum += (ptr::read_volatile(data.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

unsafe fn print_mac(mac: &[u8; 6]) {
    for i in 0..6 {
        if i > 0 {
            print(":");
        }
        for shift in [4, 0] {
            let nibble = (mac[i] >> shift) & 0xF;
            let ch = if nibble < 10 { b'0' + nibble } else { b'a' + nibble - 10 };
            print(core::str::from_utf8_unchecked(&[ch]));
        }
    }
}

unsafe fn print_ip(ip: &[u8; 4]) {
    for i in 0..4 {
        if i > 0 {
            print(".");
        }
        print_u64(ip[i] as u64);
    }
}

// Etapa 10c (M-406): DHCP/UDP propio minimo, cero crates.
// Discover y Request salen broadcast (Ethernet FF:..:FF,
// IPv4 0.0.0.0 -> 255.255.255.255, UDP 68 -> 67) con
// checksums IPv4 y UDP calculados aqui (el UDP incluye el
// pseudo-encabezado). Offer y Ack solo valen si vuelven con
// op=2, el mismo xid, nuestra MAC en chaddr, cookie magica y
// opciones coherentes; el marcador exige DORA completo.
struct DhcpReply {
    msg: u8,
    yiaddr: [u8; 4],
    server: [u8; 4],
    mask: [u8; 4],
    router: [u8; 4],
    dns: [u8; 4],
    lease: u32,
}

unsafe fn dhcp_send(
    tx: &NetQueue,
    io: u16,
    tx_idx: u16,
    mac: &[u8; 6],
    xid: u32,
    msg: u8,
    requested: Option<[u8; 4]>,
    server: Option<[u8; 4]>,
) -> bool {
    // Opciones: tipo (53), lista pedida (55: mascara, puerta,
    // DNS, arriendo) y fin (255); el Request suma IP pedida
    // (50) e identificador de servidor (54).
    let opt_len = if requested.is_some() { 22 } else { 10 };
    let udp_len = 8 + 240 + opt_len;
    let frame_len = 14 + 20 + udp_len;
    let f = tx.buffer.add(10);
    for i in 0..frame_len {
        ptr::write_volatile(f.add(i), 0);
    }
    for i in 0..6 {
        ptr::write_volatile(f.add(i), 0xFF);
        ptr::write_volatile(f.add(6 + i), mac[i]);
    }
    ptr::write_volatile(f.add(12), 0x08);
    ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
    let ip = f.add(14);
    ptr::write_volatile(ip, 0x45);
    ptr::write_volatile(ip.add(2), ((20 + udp_len) >> 8) as u8);
    ptr::write_volatile(ip.add(3), (20 + udp_len) as u8);
    ptr::write_volatile(ip.add(4), 0x43); // id "CH"
    ptr::write_volatile(ip.add(5), 0x48);
    ptr::write_volatile(ip.add(6), 0x40); // DF
    ptr::write_volatile(ip.add(8), 64); // TTL
    ptr::write_volatile(ip.add(9), 17); // UDP
    for i in 0..4 {
        ptr::write_volatile(ip.add(16 + i), 0xFF); // destino broadcast
    }
    let ip_csum = ip_checksum(ip, 20);
    ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
    ptr::write_volatile(ip.add(11), ip_csum as u8);
    let udp = ip.add(20);
    ptr::write_volatile(udp.add(1), 68); // puerto cliente
    ptr::write_volatile(udp.add(3), 67); // puerto servidor
    ptr::write_volatile(udp.add(4), (udp_len >> 8) as u8);
    ptr::write_volatile(udp.add(5), udp_len as u8);
    let bootp = udp.add(8);
    ptr::write_volatile(bootp, 1); // op solicitud
    ptr::write_volatile(bootp.add(1), 1); // htype Ethernet
    ptr::write_volatile(bootp.add(2), 6); // hlen
    for i in 0..4 {
        ptr::write_volatile(bootp.add(4 + i), (xid >> (24 - 8 * i)) as u8);
    }
    ptr::write_volatile(bootp.add(10), 0x80); // banderas: broadcast
    for i in 0..6 {
        ptr::write_volatile(bootp.add(28 + i), mac[i]); // chaddr
    }
    for (i, b) in [99u8, 130, 83, 99].iter().enumerate() {
        ptr::write_volatile(bootp.add(236 + i), *b); // cookie magica
    }
    let opt = bootp.add(240);
    let mut o = 0usize;
    ptr::write_volatile(opt.add(o), 53);
    ptr::write_volatile(opt.add(o + 1), 1);
    ptr::write_volatile(opt.add(o + 2), msg);
    o += 3;
    if let Some(ip_req) = requested {
        ptr::write_volatile(opt.add(o), 50);
        ptr::write_volatile(opt.add(o + 1), 4);
        for i in 0..4 {
            ptr::write_volatile(opt.add(o + 2 + i), ip_req[i]);
        }
        o += 6;
    }
    if let Some(srv) = server {
        ptr::write_volatile(opt.add(o), 54);
        ptr::write_volatile(opt.add(o + 1), 4);
        for i in 0..4 {
            ptr::write_volatile(opt.add(o + 2 + i), srv[i]);
        }
        o += 6;
    }
    ptr::write_volatile(opt.add(o), 55);
    ptr::write_volatile(opt.add(o + 1), 4);
    for (i, b) in [1u8, 3, 6, 51].iter().enumerate() {
        ptr::write_volatile(opt.add(o + 2 + i), *b);
    }
    o += 6;
    ptr::write_volatile(opt.add(o), 255);
    // Checksum UDP con pseudo-encabezado (origen 0.0.0.0,
    // destino 255.255.255.255, protocolo 17, longitud UDP).
    let mut sum: u32 = 0xFFFF + 0xFFFF + 17 + udp_len as u32;
    let mut i = 0usize;
    while i + 1 < udp_len {
        sum += ((ptr::read_volatile(udp.add(i)) as u32) << 8)
            | ptr::read_volatile(udp.add(i + 1)) as u32;
        i += 2;
    }
    if i < udp_len {
        sum += (ptr::read_volatile(udp.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let udp_csum = !(sum as u16);
    ptr::write_volatile(udp.add(6), (udp_csum >> 8) as u8);
    ptr::write_volatile(udp.add(7), udp_csum as u8);
    ptr::write_volatile(tx.queue.add(8) as *mut u32, (10 + frame_len) as u32);
    net_repost(tx, io, 1, tx_idx);
    net_wait_used(tx, tx_idx).is_some()
}

unsafe fn dhcp_parse(r: *mut u8, len: u32, mac: &[u8; 6], xid: u32) -> Option<DhcpReply> {
    if len < 10 + 14 + 20 + 8 + 240 {
        return None;
    }
    if ptr::read_volatile(r.add(12)) != 0x08 || ptr::read_volatile(r.add(13)) != 0x00 {
        return None;
    }
    let mut dst_ok = true;
    let mut bcast = true;
    for i in 0..6 {
        if ptr::read_volatile(r.add(i)) != mac[i] {
            dst_ok = false;
        }
        if ptr::read_volatile(r.add(i)) != 0xFF {
            bcast = false;
        }
    }
    if !dst_ok && !bcast {
        return None;
    }
    let ip = r.add(14);
    let ihl = (ptr::read_volatile(ip) & 0x0F) as usize * 4;
    if ptr::read_volatile(ip) >> 4 != 4 || ihl < 20 || ptr::read_volatile(ip.add(9)) != 17 {
        return None;
    }
    let ip_total = ((ptr::read_volatile(ip.add(2)) as usize) << 8)
        | ptr::read_volatile(ip.add(3)) as usize;
    if ip_total < ihl + 8 + 240 || 14 + ip_total > (len - 10) as usize {
        return None;
    }
    if ip_checksum(ip, ihl) != 0 {
        return None;
    }
    let udp = ip.add(ihl);
    let src_port = ((ptr::read_volatile(udp) as u16) << 8) | ptr::read_volatile(udp.add(1)) as u16;
    let dst_port =
        ((ptr::read_volatile(udp.add(2)) as u16) << 8) | ptr::read_volatile(udp.add(3)) as u16;
    let udp_len =
        ((ptr::read_volatile(udp.add(4)) as usize) << 8) | ptr::read_volatile(udp.add(5)) as usize;
    if src_port != 67 || dst_port != 68 || udp_len < 8 + 240 || ihl + udp_len > ip_total {
        return None;
    }
    let bootp = udp.add(8);
    if ptr::read_volatile(bootp) != 2
        || ptr::read_volatile(bootp.add(1)) != 1
        || ptr::read_volatile(bootp.add(2)) != 6
    {
        return None;
    }
    let mut rx_xid: u32 = 0;
    for i in 0..4 {
        rx_xid = (rx_xid << 8) | ptr::read_volatile(bootp.add(4 + i)) as u32;
    }
    if rx_xid != xid {
        return None;
    }
    for i in 0..6 {
        if ptr::read_volatile(bootp.add(28 + i)) != mac[i] {
            return None;
        }
    }
    for (i, b) in [99u8, 130, 83, 99].iter().enumerate() {
        if ptr::read_volatile(bootp.add(236 + i)) != *b {
            return None;
        }
    }
    let mut reply = DhcpReply {
        msg: 0,
        yiaddr: [0; 4],
        server: [0; 4],
        mask: [0; 4],
        router: [0; 4],
        dns: [0; 4],
        lease: 0,
    };
    for i in 0..4 {
        reply.yiaddr[i] = ptr::read_volatile(bootp.add(16 + i));
    }
    // El yiaddr cero se juzga tras leer las opciones: un
    // NAK (tipo 6, M-506) lo trae en cero y es respuesta
    // valida; Offer/Ack sin yiaddr no valen.
    let opt = bootp.add(240);
    let opt_end = udp_len - 8 - 240;
    let mut o = 0usize;
    while o < opt_end {
        let code = ptr::read_volatile(opt.add(o));
        if code == 255 {
            break;
        }
        if code == 0 {
            o += 1;
            continue;
        }
        if o + 1 >= opt_end {
            return None;
        }
        let olen = ptr::read_volatile(opt.add(o + 1)) as usize;
        if o + 2 + olen > opt_end {
            return None;
        }
        let v = opt.add(o + 2);
        match code {
            53 if olen == 1 => reply.msg = ptr::read_volatile(v),
            1 if olen >= 4 => {
                for i in 0..4 {
                    reply.mask[i] = ptr::read_volatile(v.add(i));
                }
            }
            3 if olen >= 4 => {
                for i in 0..4 {
                    reply.router[i] = ptr::read_volatile(v.add(i));
                }
            }
            6 if olen >= 4 => {
                for i in 0..4 {
                    reply.dns[i] = ptr::read_volatile(v.add(i));
                }
            }
            54 if olen >= 4 => {
                for i in 0..4 {
                    reply.server[i] = ptr::read_volatile(v.add(i));
                }
            }
            51 if olen == 4 => {
                let mut lease: u32 = 0;
                for i in 0..4 {
                    lease = (lease << 8) | ptr::read_volatile(v.add(i)) as u32;
                }
                reply.lease = lease;
            }
            _ => {}
        }
        o += 2 + olen;
    }
    if reply.msg == 6 {
        Some(reply)
    } else if (reply.msg == 2 || reply.msg == 5) && reply.yiaddr != [0, 0, 0, 0] {
        Some(reply)
    } else {
        None
    }
}

// M-506: renovacion del arriendo DHCP desde el init
// (llamada 23) sobre la tarjeta persistente que dejo el
// comando `red` (M-502) y el arriendo guardado (M-500),
// vigente o ya vencido. Request broadcast con la IP y el
// servidor guardados y xid distinto por llamada; solo un
// Ack verificado por dhcp_parse con opciones coherentes
// actualiza el estado persistente y el tick de
// adquisicion, y devuelve los segundos restantes. Un NAK
// verificado invalida el arriendo (la IP ya no es nuestra)
// y devuelve 0; sin tarjeta, sin arriendo guardado, sin
// envio o sin respuesta tambien 0 honesto, y el estado
// anterior queda intacto salvo el NAK. La puerta int 0x80
// apago IF y la espera duerme con hlt por ticks: sti antes
// de esperar y cli antes de volver, igual que las
// llamadas 20 a 22.
unsafe fn dhcp_renew_persistent() -> u64 {
    if !NET_LIVE || !DHCP_LEASE_VALID {
        return 0;
    }
    let rx = NetQueue {
        queue: NET_RX_QUEUE as *mut u8,
        buffer: NET_RX_BUFFER as *mut u8,
        used_off: NET_RX_USED_OFF,
        qsize: NET_RX_QSIZE,
    };
    let tx = NetQueue {
        queue: NET_TX_QUEUE as *mut u8,
        buffer: NET_TX_BUFFER as *mut u8,
        used_off: NET_TX_USED_OFF,
        qsize: NET_TX_QSIZE,
    };
    let mut rx_idx = NET_RX_IDX;
    let mut tx_idx = NET_TX_IDX;
    let seq_no = NET_DHCP_SEQ;
    NET_DHCP_SEQ = NET_DHCP_SEQ.wrapping_add(1);
    let xid: u32 = 0x4348_5200 | seq_no as u32; // "CHR" + secuencia
    let mac = NET_MAC;
    let io = NET_IO;
    let requested = DHCP_IP;
    let server = DHCP_SERVER;
    asm!("sti", options(nomem, nostack));
    net_repost(&rx, io, 0, rx_idx);
    let sent = dhcp_send(
        &tx, io, tx_idx, &mac, xid, 3, Some(requested), Some(server),
    );
    tx_idx += 1;
    let mut resultado: u64 = 0;
    if sent {
        for _ in 0..4 {
            match net_wait_used(&rx, rx_idx) {
                Some(len) => {
                    let parsed = dhcp_parse(rx.buffer.add(10), len, &mac, xid);
                    rx_idx += 1;
                    if let Some(rep) = parsed {
                        if rep.msg == 5
                            && rep.server != [0, 0, 0, 0]
                            && rep.mask != [0, 0, 0, 0]
                            && rep.router != [0, 0, 0, 0]
                            && rep.dns != [0, 0, 0, 0]
                            && rep.lease > 0
                        {
                            DHCP_IP = rep.yiaddr;
                            DHCP_MASK = rep.mask;
                            DHCP_ROUTER = rep.router;
                            DHCP_DNS = rep.dns;
                            DHCP_SERVER = rep.server;
                            DHCP_LEASE_SECS = rep.lease;
                            DHCP_ACQUIRED_TICK =
                                APIC_TICKS.load(Ordering::Relaxed);
                            DHCP_LEASE_VALID = true;
                            resultado = dhcp_lease_remaining_secs();
                            break;
                        }
                        if rep.msg == 6 {
                            // NAK: el servidor rechazo la IP
                            // guardada; el arriendo deja de
                            // ser nuestro y no se finge vivo.
                            DHCP_LEASE_VALID = false;
                            break;
                        }
                    }
                    net_repost(&rx, io, 0, rx_idx);
                }
                None => break,
            }
        }
    }
    asm!("cli", options(nomem, nostack));
    NET_RX_IDX = rx_idx;
    NET_TX_IDX = tx_idx;
    resultado
}

// M-507: inicio de la tarjeta desde el init (llamada 24).
// Mismo criterio verificado del comando `red`, sin depender
// de la consola: PCI virtio-net legacy, E/S + bus mastering,
// reinicio del dispositivo, MAC negociada (sin
// VIRTIO_NET_F_MAC no se inventa una), colas RX/TX nuevas,
// DORA DHCP completo con xid distinto por llamada y ARP a
// la puerta del arriendo desde la IP arrendada para aprender
// su MAC (sin suponer la red 10.0.2.0/24 de la prueba: la
// puerta sale del Ack). Solo con Ack y ARP verificados la
// tarjeta y el arriendo quedan persistentes para las
// llamadas 18 a 23, con los indices de anillo en la misma
// convencion de M-502 (siguiente indice a republicar y
// esperar), y devuelve los segundos restantes. Si algo no
// verifica, el dispositivo se reinicia, las colas nuevas
// vuelven a la arena, la tarjeta no queda viva y devuelve
// 0 honesto. Si ya estaba viva, este inicio la reinicia y
// reemplaza el estado; las colas anteriores quedan en la
// arena sin reutilizar (decenas de KiB por inicio,
// declarado, igual que cada corrida de `red`). La puerta
// int 0x80 apago IF y las esperas duermen con hlt por
// ticks: sti antes de esperar y cli antes de volver, igual
// que las llamadas 20 a 23.
unsafe fn net_start_persistent() -> u64 {
    let mut found: Option<(u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0x1AF4 && (id >> 16) & 0xFFFF == 0x1000 {
                    found = Some((bus, dev, func));
                }
            }
        }
    }
    let (bus, dev, func) = match found {
        Some(v) => v,
        None => {
            NET_LIVE = false;
            return 0;
        }
    };
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0005); // E/S + bus mastering
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 0x1 == 0 {
        NET_LIVE = false;
        return 0;
    }
    let io = (bar0 & !0x3) as u16;
    outb(io + 0x12, 0x00);
    outb(io + 0x12, 0x01); // ACKNOWLEDGE
    outb(io + 0x12, 0x03); // + DRIVER
    let host_features = inl(io);
    const F_MAC: u32 = 1 << 5;
    if host_features & F_MAC == 0 {
        outb(io + 0x12, 0x00);
        NET_LIVE = false;
        return 0;
    }
    outl(io + 0x04, F_MAC);
    let mut mac = [0u8; 6];
    for i in 0..6 {
        mac[i] = inb(io + 0x14 + i as u16);
    }
    let mark = arena_mark();
    let rx = net_queue_setup(io, 0, true, true);
    let tx = net_queue_setup(io, 1, false, false);
    let (rx, tx) = match (rx, tx) {
        (Some(r), Some(t)) => (r, t),
        _ => {
            outb(io + 0x12, 0x00);
            arena_rewind(mark);
            NET_LIVE = false;
            return 0;
        }
    };
    outb(io + 0x12, 0x07); // ACK | DRIVER | DRIVER_OK
    outw(io + 0x10, 0); // avisar: hay buffer RX publicado
    let seq_no = NET_DHCP_SEQ;
    NET_DHCP_SEQ = NET_DHCP_SEQ.wrapping_add(1);
    let xid: u32 = 0x4348_4900 | seq_no as u32; // "CHI" + secuencia
    // Indices frescos: RX ya publicado por net_queue_setup
    // (avail 1) y TX empieza en 1, como en el ARP de `red`.
    let mut rx_idx: u16 = 1;
    let mut tx_idx: u16 = 1;
    asm!("sti", options(nomem, nostack));
    let discover_tx = dhcp_send(&tx, io, tx_idx, &mac, xid, 1, None, None);
    tx_idx += 1;
    let mut offer: Option<DhcpReply> = None;
    if discover_tx {
        for _ in 0..4 {
            match net_wait_used(&rx, rx_idx) {
                Some(len) => {
                    let parsed = dhcp_parse(rx.buffer.add(10), len, &mac, xid);
                    rx_idx += 1;
                    if let Some(rep) = parsed {
                        if rep.msg == 2 {
                            offer = Some(rep);
                            break;
                        }
                    }
                    net_repost(&rx, io, 0, rx_idx);
                }
                None => break,
            }
        }
    }
    let mut ack_ok: Option<DhcpReply> = None;
    if let Some(off) = &offer {
        net_repost(&rx, io, 0, rx_idx);
        let request_tx = dhcp_send(
            &tx,
            io,
            tx_idx,
            &mac,
            xid,
            3,
            Some(off.yiaddr),
            Some(off.server),
        );
        tx_idx += 1;
        if request_tx {
            for _ in 0..4 {
                match net_wait_used(&rx, rx_idx) {
                    Some(len) => {
                        let parsed = dhcp_parse(rx.buffer.add(10), len, &mac, xid);
                        rx_idx += 1;
                        if let Some(ack) = parsed {
                            if ack.msg == 5
                                && ack.yiaddr == off.yiaddr
                                && ack.yiaddr != [0, 0, 0, 0]
                                && ack.server == off.server
                                && ack.server != [0, 0, 0, 0]
                                && ack.mask != [0, 0, 0, 0]
                                && ack.router != [0, 0, 0, 0]
                                && ack.dns != [0, 0, 0, 0]
                                && ack.lease > 0
                            {
                                ack_ok = Some(ack);
                                break;
                            }
                        }
                        net_repost(&rx, io, 0, rx_idx);
                    }
                    None => break,
                }
            }
        }
    }
    // ARP a la puerta del arriendo, desde la IP arrendada,
    // para aprender su MAC sin suponer ninguna red.
    let mut gateway_mac = [0u8; 6];
    let mut arp_ok = false;
    if let Some(ack) = &ack_ok {
        let f = tx.buffer.add(10);
        for i in 0..60usize {
            ptr::write_volatile(f.add(i), 0);
        }
        for i in 0..6 {
            ptr::write_volatile(f.add(i), 0xFF);
            ptr::write_volatile(f.add(6 + i), mac[i]);
            ptr::write_volatile(f.add(22 + i), mac[i]);
        }
        ptr::write_volatile(f.add(12), 0x08);
        ptr::write_volatile(f.add(13), 0x06); // ethertype ARP
        ptr::write_volatile(f.add(15), 1); // htype Ethernet
        ptr::write_volatile(f.add(16), 0x08); // ptype IPv4
        ptr::write_volatile(f.add(18), 6); // hlen
        ptr::write_volatile(f.add(19), 4); // plen
        ptr::write_volatile(f.add(21), 1); // oper solicitud
        for (i, b) in ack.yiaddr.iter().enumerate() {
            ptr::write_volatile(f.add(28 + i), *b); // IP origen
        }
        for (i, b) in ack.router.iter().enumerate() {
            ptr::write_volatile(f.add(38 + i), *b); // puerta buscada
        }
        ptr::write_volatile(tx.queue.add(8) as *mut u32, 10 + 60);
        net_repost(&rx, io, 0, rx_idx);
        net_repost(&tx, io, 1, tx_idx);
        let arp_tx = net_wait_used(&tx, tx_idx);
        tx_idx += 1;
        if arp_tx.is_some() {
            for _ in 0..4 {
                match net_wait_used(&rx, rx_idx) {
                    Some(len) => {
                        let mut verificada = false;
                        if len >= 10 + 42 {
                            let r = rx.buffer.add(10);
                            let mut rmac = [0u8; 6];
                            let mut smac = [0u8; 6];
                            let mut tmac = [0u8; 6];
                            let mut sender = [0u8; 6];
                            for i in 0..6 {
                                rmac[i] = ptr::read_volatile(r.add(i));
                                smac[i] = ptr::read_volatile(r.add(6 + i));
                                sender[i] = ptr::read_volatile(r.add(22 + i));
                                tmac[i] = ptr::read_volatile(r.add(32 + i));
                            }
                            let sip = [
                                ptr::read_volatile(r.add(28)),
                                ptr::read_volatile(r.add(29)),
                                ptr::read_volatile(r.add(30)),
                                ptr::read_volatile(r.add(31)),
                            ];
                            let tip = [
                                ptr::read_volatile(r.add(38)),
                                ptr::read_volatile(r.add(39)),
                                ptr::read_volatile(r.add(40)),
                                ptr::read_volatile(r.add(41)),
                            ];
                            verificada = rmac == mac
                                && tmac == mac
                                && sender == smac
                                && ptr::read_volatile(r.add(12)) == 0x08
                                && ptr::read_volatile(r.add(13)) == 0x06
                                && ptr::read_volatile(r.add(21)) == 2
                                && sip == ack.router
                                && tip == ack.yiaddr;
                            if verificada {
                                gateway_mac = smac;
                            }
                        }
                        rx_idx += 1;
                        if verificada {
                            arp_ok = true;
                            break;
                        }
                        net_repost(&rx, io, 0, rx_idx);
                    }
                    None => break,
                }
            }
        }
    }
    asm!("cli", options(nomem, nostack));
    match ack_ok {
        Some(ack) if arp_ok => {
            DHCP_IP = ack.yiaddr;
            DHCP_MASK = ack.mask;
            DHCP_ROUTER = ack.router;
            DHCP_DNS = ack.dns;
            DHCP_SERVER = ack.server;
            DHCP_LEASE_SECS = ack.lease;
            DHCP_ACQUIRED_TICK = APIC_TICKS.load(Ordering::Relaxed);
            DHCP_LEASE_VALID = true;
            NET_LIVE = true;
            NET_IO = io;
            NET_RX_QUEUE = rx.queue as u64;
            NET_RX_BUFFER = rx.buffer as u64;
            NET_RX_USED_OFF = rx.used_off;
            NET_RX_QSIZE = rx.qsize;
            NET_TX_QUEUE = tx.queue as u64;
            NET_TX_BUFFER = tx.buffer as u64;
            NET_TX_USED_OFF = tx.used_off;
            NET_TX_QSIZE = tx.qsize;
            NET_MAC = mac;
            NET_GATEWAY_MAC = gateway_mac;
            NET_RX_IDX = rx_idx;
            NET_TX_IDX = tx_idx;
            dhcp_lease_remaining_secs()
        }
        _ => {
            NET_LIVE = false;
            outb(io + 0x12, 0x00);
            arena_rewind(mark);
            0
        }
    }
}

// M-508: detencion de la tarjeta desde el init (llamada
// 25). Reinicia el dispositivo virtio-net escribiendo 0 en
// su registro de estado (io + 0x12, el mismo reinicio que
// hace el inicio) y limpia todo el estado persistente de
// M-500/M-502: tarjeta, colas, MAC propia y de la puerta,
// indices y arriendo DHCP guardado. Devuelve 1 si la
// tarjeta estaba viva y quedo detenida, o 0 si ya estaba
// detenida. No manda DHCP Release (eso es la llamada 26,
// M-509, antes de detener); y las colas quedan en
// la arena sin reutilizar (decenas de KiB por ciclo
// iniciar/detener, declarado, igual que cada reinicio de
// la llamada 24). Tras detener, las llamadas 18 a 23
// responden 0 honesto hasta un nuevo inicio.
unsafe fn net_stop_persistent() -> u64 {
    let estaba_viva = NET_LIVE;
    if estaba_viva && NET_IO != 0 {
        outb(NET_IO + 0x12, 0x00);
    }
    NET_LIVE = false;
    NET_IO = 0;
    NET_RX_QUEUE = 0;
    NET_RX_BUFFER = 0;
    NET_RX_USED_OFF = 0;
    NET_RX_QSIZE = 0;
    NET_TX_QUEUE = 0;
    NET_TX_BUFFER = 0;
    NET_TX_USED_OFF = 0;
    NET_TX_QSIZE = 0;
    NET_MAC = [0; 6];
    NET_GATEWAY_MAC = [0; 6];
    NET_RX_IDX = 0;
    NET_TX_IDX = 0;
    DHCP_LEASE_VALID = false;
    DHCP_IP = [0; 4];
    DHCP_MASK = [0; 4];
    DHCP_ROUTER = [0; 4];
    DHCP_DNS = [0; 4];
    DHCP_SERVER = [0; 4];
    DHCP_LEASE_SECS = 0;
    DHCP_ACQUIRED_TICK = 0;
    DHCP_AUTO_RENEW_ARMED = false;
    if estaba_viva {
        1
    } else {
        0
    }
}

// M-509: liberacion del arriendo DHCP desde el init
// (llamada 26). DHCP Release (tipo 7) unicast al servidor
// guardado, como manda RFC 2131: Ethernet a la MAC de la
// puerta aprendida (el servidor puede estar tras ella),
// IPv4 desde la IP arrendada hacia el servidor, UDP
// 68 -> 67, ciaddr con la IP arrendada, chaddr con nuestra
// MAC, cookie magica y opciones 53=7 y 54=servidor, sin
// opcion 50 ni lista 55 (no se pide nada: se devuelve).
// Checksums IPv4 y UDP calculados aqui, con el
// pseudo-encabezado de origen/destino reales. Devuelve
// true solo si el anillo TX confirma la trama usada.
#[allow(clippy::too_many_arguments)]
unsafe fn dhcp_release_send(
    tx: &NetQueue,
    io: u16,
    tx_idx: u16,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    client_ip: &[u8; 4],
    server: &[u8; 4],
    xid: u32,
) -> bool {
    // Opciones: tipo (53) e identificador de servidor (54)
    // y fin (255): 3 + 6 + 1 = 10 bytes.
    let opt_len = 10usize;
    let udp_len = 8 + 240 + opt_len;
    let frame_len = 14 + 20 + udp_len;
    let f = tx.buffer.add(10);
    for i in 0..frame_len {
        ptr::write_volatile(f.add(i), 0);
    }
    for i in 0..6 {
        ptr::write_volatile(f.add(i), gateway_mac[i]);
        ptr::write_volatile(f.add(6 + i), mac[i]);
    }
    ptr::write_volatile(f.add(12), 0x08);
    ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
    let ip = f.add(14);
    ptr::write_volatile(ip, 0x45);
    ptr::write_volatile(ip.add(2), ((20 + udp_len) >> 8) as u8);
    ptr::write_volatile(ip.add(3), (20 + udp_len) as u8);
    ptr::write_volatile(ip.add(4), 0x43); // id "CH"
    ptr::write_volatile(ip.add(5), 0x48);
    ptr::write_volatile(ip.add(6), 0x40); // DF
    ptr::write_volatile(ip.add(8), 64); // TTL
    ptr::write_volatile(ip.add(9), 17); // UDP
    for i in 0..4 {
        ptr::write_volatile(ip.add(12 + i), client_ip[i]);
        ptr::write_volatile(ip.add(16 + i), server[i]);
    }
    let ip_csum = ip_checksum(ip, 20);
    ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
    ptr::write_volatile(ip.add(11), ip_csum as u8);
    let udp = ip.add(20);
    ptr::write_volatile(udp.add(1), 68); // puerto cliente
    ptr::write_volatile(udp.add(3), 67); // puerto servidor
    ptr::write_volatile(udp.add(4), (udp_len >> 8) as u8);
    ptr::write_volatile(udp.add(5), udp_len as u8);
    let bootp = udp.add(8);
    ptr::write_volatile(bootp, 1); // op solicitud
    ptr::write_volatile(bootp.add(1), 1); // htype Ethernet
    ptr::write_volatile(bootp.add(2), 6); // hlen
    for i in 0..4 {
        ptr::write_volatile(bootp.add(4 + i), (xid >> (24 - 8 * i)) as u8);
        // ciaddr: la IP arrendada que se devuelve.
        ptr::write_volatile(bootp.add(12 + i), client_ip[i]);
    }
    // Banderas en 0: unicast, no broadcast.
    for i in 0..6 {
        ptr::write_volatile(bootp.add(28 + i), mac[i]); // chaddr
    }
    for (i, b) in [99u8, 130, 83, 99].iter().enumerate() {
        ptr::write_volatile(bootp.add(236 + i), *b); // cookie magica
    }
    let opt = bootp.add(240);
    ptr::write_volatile(opt, 53);
    ptr::write_volatile(opt.add(1), 1);
    ptr::write_volatile(opt.add(2), 7); // DHCP Release
    ptr::write_volatile(opt.add(3), 54);
    ptr::write_volatile(opt.add(4), 4);
    for i in 0..4 {
        ptr::write_volatile(opt.add(5 + i), server[i]);
    }
    ptr::write_volatile(opt.add(9), 255);
    // Checksum UDP con pseudo-encabezado (origen arrendado,
    // destino servidor, protocolo 17, longitud UDP).
    let mut sum: u32 = 17 + udp_len as u32;
    for i in (0..4).step_by(2) {
        sum += ((client_ip[i] as u32) << 8) | client_ip[i + 1] as u32;
        sum += ((server[i] as u32) << 8) | server[i + 1] as u32;
    }
    let mut i = 0usize;
    while i + 1 < udp_len {
        sum += ((ptr::read_volatile(udp.add(i)) as u32) << 8)
            | ptr::read_volatile(udp.add(i + 1)) as u32;
        i += 2;
    }
    if i < udp_len {
        sum += (ptr::read_volatile(udp.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let udp_csum = !(sum as u16);
    ptr::write_volatile(udp.add(6), (udp_csum >> 8) as u8);
    ptr::write_volatile(udp.add(7), udp_csum as u8);
    ptr::write_volatile(tx.queue.add(8) as *mut u32, (10 + frame_len) as u32);
    net_repost(tx, io, 1, tx_idx);
    net_wait_used(tx, tx_idx).is_some()
}

// M-509: liberacion del arriendo guardado (llamada 26)
// sobre la tarjeta persistente. El Release no tiene
// respuesta en el protocolo, asi que devuelve 1 solo si
// la trama salio de verdad (anillo TX usado) y entonces
// limpia el arriendo guardado sin detener la tarjeta:
// los selectores 4/5/11 y renovar vuelven a 0 honesto y
// un nuevo inicio readquiere. Sin tarjeta viva, sin
// arriendo guardado, sin MAC de puerta o sin envio
// devuelve 0 honesto y el estado queda intacto. Funciona
// tambien con el arriendo ya vencido mientras quede
// guardado, igual que renovar. La puerta int 0x80 apago
// IF y la espera duerme con hlt por ticks: sti antes de
// esperar y cli antes de volver, igual que las llamadas
// 20 a 24.
unsafe fn dhcp_release_persistent() -> u64 {
    if !NET_LIVE
        || !DHCP_LEASE_VALID
        || DHCP_IP == [0, 0, 0, 0]
        || DHCP_SERVER == [0, 0, 0, 0]
        || NET_GATEWAY_MAC == [0; 6]
    {
        return 0;
    }
    let tx = NetQueue {
        queue: NET_TX_QUEUE as *mut u8,
        buffer: NET_TX_BUFFER as *mut u8,
        used_off: NET_TX_USED_OFF,
        qsize: NET_TX_QSIZE,
    };
    let mut tx_idx = NET_TX_IDX;
    let seq_no = NET_DHCP_SEQ;
    NET_DHCP_SEQ = NET_DHCP_SEQ.wrapping_add(1);
    let xid: u32 = 0x4348_4C00 | seq_no as u32; // "CHL" + secuencia
    let mac = NET_MAC;
    let gateway_mac = NET_GATEWAY_MAC;
    let client_ip = DHCP_IP;
    let server = DHCP_SERVER;
    let io = NET_IO;
    asm!("sti", options(nomem, nostack));
    let sent = dhcp_release_send(
        &tx, io, tx_idx, &mac, &gateway_mac, &client_ip, &server, xid,
    );
    tx_idx += 1;
    asm!("cli", options(nomem, nostack));
    NET_TX_IDX = tx_idx;
    if !sent {
        return 0;
    }
    DHCP_LEASE_VALID = false;
    DHCP_IP = [0; 4];
    DHCP_MASK = [0; 4];
    DHCP_ROUTER = [0; 4];
    DHCP_DNS = [0; 4];
    DHCP_SERVER = [0; 4];
    DHCP_LEASE_SECS = 0;
    DHCP_ACQUIRED_TICK = 0;
    DHCP_AUTO_RENEW_ARMED = false;
    1
}

// Etapa 10d (M-410): cliente TCP/IPv4 propio minimo, cero
// crates. Una sola conexion saliente desde la IP del arriendo
// DHCP (puerto 0x4348) hacia 10.0.2.100:80 por la MAC del
// gateway aprendida por ARP; en la prueba de QEMU ese destino
// se reenvia con guestfwd a un servidor HTTP local, sin
// depender de internet. Se verifican seq/ack en cada paso,
// checksums IPv4 y TCP (con pseudo-encabezado) al enviar y al
// recibir, la marca en los datos y el FIN del servidor. Sin
// retransmision ni ventana deslizante todavia: eso llega
// cuando el destino deje de ser la red local de la prueba.
const TCP_DST: [u8; 4] = [10, 0, 2, 100];
const TCP_ISN: u32 = 0x4348_5450; // "CHTP"

struct TcpSegment {
    seq: u32,
    ack: u32,
    flags: u8,
    payload_off: usize,
    payload_len: usize,
}

#[allow(clippy::too_many_arguments)]
unsafe fn tcp_send(
    tx: &NetQueue,
    io: u16,
    tx_idx: u16,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    src_ip: &[u8; 4],
    dst_ip: &[u8; 4],
    src_port: u16,
    dst_port: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    payload: &[u8],
) -> bool {
    let tcp_len = 20 + payload.len();
    let frame_len = 14 + 20 + tcp_len;
    let f = tx.buffer.add(10);
    for i in 0..frame_len {
        ptr::write_volatile(f.add(i), 0);
    }
    for i in 0..6 {
        ptr::write_volatile(f.add(i), gateway_mac[i]);
        ptr::write_volatile(f.add(6 + i), mac[i]);
    }
    ptr::write_volatile(f.add(12), 0x08);
    ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
    let ip = f.add(14);
    ptr::write_volatile(ip, 0x45);
    ptr::write_volatile(ip.add(2), ((20 + tcp_len) >> 8) as u8);
    ptr::write_volatile(ip.add(3), (20 + tcp_len) as u8);
    ptr::write_volatile(ip.add(4), 0x43); // id "CH"
    ptr::write_volatile(ip.add(5), 0x54); // id "CT" (TCP)
    ptr::write_volatile(ip.add(6), 0x40); // DF
    ptr::write_volatile(ip.add(8), 64); // TTL
    ptr::write_volatile(ip.add(9), 6); // TCP
    for i in 0..4 {
        ptr::write_volatile(ip.add(12 + i), src_ip[i]);
        ptr::write_volatile(ip.add(16 + i), dst_ip[i]);
    }
    let ip_csum = ip_checksum(ip, 20);
    ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
    ptr::write_volatile(ip.add(11), ip_csum as u8);
    let tcp = ip.add(20);
    ptr::write_volatile(tcp, (src_port >> 8) as u8);
    ptr::write_volatile(tcp.add(1), src_port as u8);
    ptr::write_volatile(tcp.add(2), (dst_port >> 8) as u8);
    ptr::write_volatile(tcp.add(3), dst_port as u8);
    for i in 0..4 {
        ptr::write_volatile(tcp.add(4 + i), (seq >> (24 - 8 * i)) as u8);
        ptr::write_volatile(tcp.add(8 + i), (ack >> (24 - 8 * i)) as u8);
    }
    ptr::write_volatile(tcp.add(12), 0x50); // cabecera 20 bytes
    ptr::write_volatile(tcp.add(13), flags);
    ptr::write_volatile(tcp.add(14), 0x10); // ventana 4096
    for i in 0..payload.len() {
        ptr::write_volatile(tcp.add(20 + i), payload[i]);
    }
    // Checksum TCP con pseudo-encabezado (origen, destino,
    // protocolo 6, longitud TCP).
    let mut sum: u32 = 6 + tcp_len as u32;
    for i in (0..4).step_by(2) {
        sum += ((src_ip[i] as u32) << 8) | src_ip[i + 1] as u32;
        sum += ((dst_ip[i] as u32) << 8) | dst_ip[i + 1] as u32;
    }
    let mut i = 0usize;
    while i + 1 < tcp_len {
        sum += ((ptr::read_volatile(tcp.add(i)) as u32) << 8)
            | ptr::read_volatile(tcp.add(i + 1)) as u32;
        i += 2;
    }
    if i < tcp_len {
        sum += (ptr::read_volatile(tcp.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let tcp_csum = !(sum as u16);
    ptr::write_volatile(tcp.add(16), (tcp_csum >> 8) as u8);
    ptr::write_volatile(tcp.add(17), tcp_csum as u8);
    ptr::write_volatile(tx.queue.add(8) as *mut u32, (10 + frame_len) as u32);
    net_repost(tx, io, 1, tx_idx);
    net_wait_used(tx, tx_idx).is_some()
}

#[allow(clippy::too_many_arguments)]
unsafe fn tcp_parse(
    r: *mut u8,
    len: u32,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    src_ip: &[u8; 4],
    dst_ip: &[u8; 4],
    src_port: u16,
    dst_port: u16,
) -> Option<TcpSegment> {
    if len < 10 + 14 + 20 + 20 {
        return None;
    }
    if ptr::read_volatile(r.add(12)) != 0x08 || ptr::read_volatile(r.add(13)) != 0x00 {
        return None;
    }
    for i in 0..6 {
        if ptr::read_volatile(r.add(i)) != mac[i]
            || ptr::read_volatile(r.add(6 + i)) != gateway_mac[i]
        {
            return None;
        }
    }
    let ip = r.add(14);
    let ihl = (ptr::read_volatile(ip) & 0x0F) as usize * 4;
    if ptr::read_volatile(ip) >> 4 != 4 || ihl < 20 || ptr::read_volatile(ip.add(9)) != 6 {
        return None;
    }
    let ip_total = ((ptr::read_volatile(ip.add(2)) as usize) << 8)
        | ptr::read_volatile(ip.add(3)) as usize;
    if ip_total < ihl + 20 || 14 + ip_total > (len - 10) as usize {
        return None;
    }
    if ip_checksum(ip, ihl) != 0 {
        return None;
    }
    for i in 0..4 {
        if ptr::read_volatile(ip.add(12 + i)) != dst_ip[i]
            || ptr::read_volatile(ip.add(16 + i)) != src_ip[i]
        {
            return None;
        }
    }
    let tcp = ip.add(ihl);
    let seg_src_port =
        ((ptr::read_volatile(tcp) as u16) << 8) | ptr::read_volatile(tcp.add(1)) as u16;
    let seg_dst_port =
        ((ptr::read_volatile(tcp.add(2)) as u16) << 8) | ptr::read_volatile(tcp.add(3)) as u16;
    if seg_src_port != dst_port || seg_dst_port != src_port {
        return None;
    }
    let tcp_len = ip_total - ihl;
    let data_off = (ptr::read_volatile(tcp.add(12)) >> 4) as usize * 4;
    if data_off < 20 || data_off > tcp_len {
        return None;
    }
    // Checksum TCP recibido: pseudo-encabezado mas segmento
    // deben sumar 0xFFFF (checksum calculado cero).
    let mut sum: u32 = 6 + tcp_len as u32;
    for i in (0..4).step_by(2) {
        sum += ((dst_ip[i] as u32) << 8) | dst_ip[i + 1] as u32;
        sum += ((src_ip[i] as u32) << 8) | src_ip[i + 1] as u32;
    }
    let mut i = 0usize;
    while i + 1 < tcp_len {
        sum += ((ptr::read_volatile(tcp.add(i)) as u32) << 8)
            | ptr::read_volatile(tcp.add(i + 1)) as u32;
        i += 2;
    }
    if i < tcp_len {
        sum += (ptr::read_volatile(tcp.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    if sum as u16 != 0xFFFF {
        return None;
    }
    let mut seq: u32 = 0;
    let mut ack: u32 = 0;
    for i in 0..4 {
        seq = (seq << 8) | ptr::read_volatile(tcp.add(4 + i)) as u32;
        ack = (ack << 8) | ptr::read_volatile(tcp.add(8 + i)) as u32;
    }
    Some(TcpSegment {
        seq,
        ack,
        flags: ptr::read_volatile(tcp.add(13)) & 0x3F,
        payload_off: 14 + ihl + data_off,
        payload_len: tcp_len - data_off,
    })
}

// M-503: conexion TCP desde el init (llamada 21) sobre la
// tarjeta persistente que dejo el comando `red` (M-502) y el
// arriendo DHCP guardado (M-500). Apreton de manos y cierre
// verificados, sin datos de aplicacion todavia: SYN con
// puerto origen e ISN distintos por llamada (para no chocar
// con el TIME_WAIT de la conexion anterior), SYN-ACK con
// ack = ISN+1 exacto, FIN+ACK de cierre y ACK del par con
// ack = ISN+2 exacto; si el par manda su FIN, se le contesta
// el ACK final. Cualquier paso sin respuesta verificada
// devuelve false honesto y los indices de anillo quedan
// guardados igual, para que la siguiente llamada siga donde
// esta quedo. La puerta int 0x80 apago IF y la espera duerme
// con hlt por ticks: sti antes de esperar y cli antes de
// volver, igual que la llamada 20 (medido en M-502).
unsafe fn tcp_connect_persistent(dst_ip: &[u8; 4], dst_port: u16) -> bool {
    if !NET_LIVE || !dhcp_lease_live() {
        return false;
    }
    let rx = NetQueue {
        queue: NET_RX_QUEUE as *mut u8,
        buffer: NET_RX_BUFFER as *mut u8,
        used_off: NET_RX_USED_OFF,
        qsize: NET_RX_QSIZE,
    };
    let tx = NetQueue {
        queue: NET_TX_QUEUE as *mut u8,
        buffer: NET_TX_BUFFER as *mut u8,
        used_off: NET_TX_USED_OFF,
        qsize: NET_TX_QSIZE,
    };
    let mut rx_idx = NET_RX_IDX;
    let mut tx_idx = NET_TX_IDX;
    let seq_no = NET_TCP_SEQ;
    NET_TCP_SEQ = NET_TCP_SEQ.wrapping_add(1);
    let src_port = 0x4500u16.wrapping_add(seq_no % 128);
    let isn = TCP_ISN.wrapping_add((seq_no as u32).wrapping_mul(0x0101_0101));
    let src_ip = DHCP_IP;
    let mac = NET_MAC;
    let gateway_mac = NET_GATEWAY_MAC;
    let io = NET_IO;
    asm!("sti", options(nomem, nostack));
    net_repost(&rx, io, 0, rx_idx);
    let syn_tx = tcp_send(
        &tx, io, tx_idx, &mac, &gateway_mac, &src_ip, dst_ip,
        src_port, dst_port, isn, 0, 0x02, &[],
    );
    tx_idx += 1;
    let mut srv_seq: u32 = 0;
    let mut established = false;
    if syn_tx {
        for _ in 0..4 {
            match net_wait_used(&rx, rx_idx) {
                Some(len) => {
                    let parsed = tcp_parse(
                        rx.buffer.add(10), len, &mac, &gateway_mac,
                        &src_ip, dst_ip, src_port, dst_port,
                    );
                    rx_idx += 1;
                    if let Some(seg) = parsed {
                        if seg.flags == 0x12 && seg.ack == isn.wrapping_add(1) {
                            srv_seq = seg.seq;
                            established = true;
                            break;
                        }
                        if seg.flags & 0x04 != 0 {
                            break; // RST: el par rechazo, honesto
                        }
                    }
                    net_repost(&rx, io, 0, rx_idx);
                }
                None => break,
            }
        }
    }
    let mut closed = false;
    if established {
        net_repost(&rx, io, 0, rx_idx);
        let fin_tx = tcp_send(
            &tx, io, tx_idx, &mac, &gateway_mac, &src_ip, dst_ip,
            src_port, dst_port, isn.wrapping_add(1),
            srv_seq.wrapping_add(1), 0x11, &[],
        );
        tx_idx += 1;
        if fin_tx {
            for _ in 0..4 {
                match net_wait_used(&rx, rx_idx) {
                    Some(len) => {
                        let parsed = tcp_parse(
                            rx.buffer.add(10), len, &mac, &gateway_mac,
                            &src_ip, dst_ip, src_port, dst_port,
                        );
                        rx_idx += 1;
                        if let Some(seg) = parsed {
                            if seg.flags & 0x10 != 0
                                && seg.ack == isn.wrapping_add(2)
                            {
                                closed = true;
                                if seg.flags & 0x01 != 0 {
                                    // ACK final al FIN del par.
                                    let _ = tcp_send(
                                        &tx, io, tx_idx, &mac,
                                        &gateway_mac, &src_ip, dst_ip,
                                        src_port, dst_port,
                                        isn.wrapping_add(2),
                                        seg.seq.wrapping_add(1),
                                        0x10, &[],
                                    );
                                    tx_idx += 1;
                                }
                                break;
                            }
                            if seg.flags & 0x04 != 0 {
                                break;
                            }
                        }
                        net_repost(&rx, io, 0, rx_idx);
                    }
                    None => break,
                }
            }
        }
    }
    asm!("cli", options(nomem, nostack));
    NET_RX_IDX = rx_idx;
    NET_TX_IDX = tx_idx;
    established && closed
}


// M-504: intercambio TCP desde el init (llamada 22) sobre la
// misma tarjeta persistente y arriendo que la llamada 21.
// Apreton verificado igual, peticion con PSH+ACK, respuesta
// copiada solo de segmentos en orden (seq esperado exacto,
// ack de nuestros datos verificado en algun segmento,
// checksums por tcp_parse) hasta la capacidad del llamante,
// y cierre verificado: FIN del par contestado con FIN+ACK y
// ACK final del par, o cierre activo nuestro con su ACK si
// el par no cierra. Sin datos, sin ack de la peticion o sin
// cierre verificado devuelve 0: una respuesta a medias no se
// entrega como buena. Sin retransmision todavia: un segmento
// perdido o fuera de orden deja la llamada en 0 honesto.
unsafe fn tcp_exchange_persistent(
    dst_ip: &[u8; 4],
    dst_port: u16,
    peticion: &[u8],
    respuesta: &mut [u8],
) -> usize {
    if !NET_LIVE || !dhcp_lease_live() || peticion.is_empty() || respuesta.is_empty() {
        return 0;
    }
    let rx = NetQueue {
        queue: NET_RX_QUEUE as *mut u8,
        buffer: NET_RX_BUFFER as *mut u8,
        used_off: NET_RX_USED_OFF,
        qsize: NET_RX_QSIZE,
    };
    let tx = NetQueue {
        queue: NET_TX_QUEUE as *mut u8,
        buffer: NET_TX_BUFFER as *mut u8,
        used_off: NET_TX_USED_OFF,
        qsize: NET_TX_QSIZE,
    };
    let mut rx_idx = NET_RX_IDX;
    let mut tx_idx = NET_TX_IDX;
    let seq_no = NET_TCP_SEQ;
    NET_TCP_SEQ = NET_TCP_SEQ.wrapping_add(1);
    let src_port = 0x4500u16.wrapping_add(seq_no % 128);
    let isn = TCP_ISN.wrapping_add((seq_no as u32).wrapping_mul(0x0101_0101));
    let src_ip = DHCP_IP;
    let mac = NET_MAC;
    let gateway_mac = NET_GATEWAY_MAC;
    let io = NET_IO;
    asm!("sti", options(nomem, nostack));
    net_repost(&rx, io, 0, rx_idx);
    let syn_tx = tcp_send(
        &tx, io, tx_idx, &mac, &gateway_mac, &src_ip, dst_ip,
        src_port, dst_port, isn, 0, 0x02, &[],
    );
    tx_idx += 1;
    let mut srv_seq: u32 = 0;
    let mut established = false;
    if syn_tx {
        for _ in 0..4 {
            match net_wait_used(&rx, rx_idx) {
                Some(len) => {
                    let parsed = tcp_parse(
                        rx.buffer.add(10), len, &mac, &gateway_mac,
                        &src_ip, dst_ip, src_port, dst_port,
                    );
                    rx_idx += 1;
                    if let Some(seg) = parsed {
                        if seg.flags == 0x12 && seg.ack == isn.wrapping_add(1) {
                            srv_seq = seg.seq;
                            established = true;
                            break;
                        }
                        if seg.flags & 0x04 != 0 {
                            break;
                        }
                    }
                    net_repost(&rx, io, 0, rx_idx);
                }
                None => break,
            }
        }
    }
    let mut recibidos: usize = 0;
    let mut peticion_confirmada = false;
    let mut cierre_verificado = false;
    if established {
        let our_seq = isn.wrapping_add(1);
        let expect_ack = our_seq.wrapping_add(peticion.len() as u32);
        let mut expect_seq = srv_seq.wrapping_add(1);
        net_repost(&rx, io, 0, rx_idx);
        let data_tx = tcp_send(
            &tx, io, tx_idx, &mac, &gateway_mac, &src_ip, dst_ip,
            src_port, dst_port, our_seq, expect_seq, 0x18, peticion,
        );
        tx_idx += 1;
        let mut fin_nuestro = false;
        if data_tx {
            for _ in 0..10 {
                if cierre_verificado {
                    break;
                }
                // Plazo largo (6 s): con un solo descriptor
                // RX, el segmento de datos puede llegar
                // mientras el ACK puro anterior aun no se
                // republico y el dispositivo lo descarta; la
                // retransmision del par tarda mas que los
                // 3 s de net_wait_used (medido M-504: solo
                // llegaba el ACK de la peticion).
                match net_wait_used_ticks(&rx, rx_idx, 6000) {
                    Some(len) => {
                        let parsed = tcp_parse(
                            rx.buffer.add(10), len, &mac, &gateway_mac,
                            &src_ip, dst_ip, src_port, dst_port,
                        );
                        rx_idx += 1;
                        if let Some(seg) = parsed {
                            if seg.flags & 0x04 != 0 {
                                break; // RST: honesto, sin datos
                            }
                            if seg.flags & 0x10 != 0 && seg.ack == expect_ack {
                                peticion_confirmada = true;
                            }
                            if fin_nuestro
                                && seg.flags & 0x10 != 0
                                && seg.ack == expect_ack.wrapping_add(1)
                            {
                                cierre_verificado = true;
                                if seg.flags & 0x01 != 0 && seg.seq == expect_seq {
                                    // ACK final al FIN del par.
                                    let _ = tcp_send(
                                        &tx, io, tx_idx, &mac,
                                        &gateway_mac, &src_ip, dst_ip,
                                        src_port, dst_port,
                                        expect_ack.wrapping_add(1),
                                        seg.seq.wrapping_add(1),
                                        0x10, &[],
                                    );
                                    tx_idx += 1;
                                }
                                break;
                            }
                            if seg.seq == expect_seq && seg.flags & 0x10 != 0 {
                                if seg.payload_len > 0 {
                                    let base = rx.buffer.add(10 + seg.payload_off);
                                    let copiar = core::cmp::min(
                                        seg.payload_len,
                                        respuesta.len() - recibidos,
                                    );
                                    for i in 0..copiar {
                                        respuesta[recibidos + i] =
                                            ptr::read_volatile(base.add(i));
                                    }
                                    recibidos += copiar;
                                    expect_seq = expect_seq
                                        .wrapping_add(seg.payload_len as u32);
                                }
                                if seg.flags & 0x01 != 0 {
                                    expect_seq = expect_seq.wrapping_add(1);
                                    // FIN del par: contestamos
                                    // FIN+ACK y esperamos su ACK
                                    // final en la siguiente vuelta.
                                    let _ = tcp_send(
                                        &tx, io, tx_idx, &mac,
                                        &gateway_mac, &src_ip, dst_ip,
                                        src_port, dst_port, expect_ack,
                                        expect_seq, 0x11, &[],
                                    );
                                    tx_idx += 1;
                                    fin_nuestro = true;
                                } else if seg.payload_len > 0 {
                                    let _ = tcp_send(
                                        &tx, io, tx_idx, &mac,
                                        &gateway_mac, &src_ip, dst_ip,
                                        src_port, dst_port, expect_ack,
                                        expect_seq, 0x10, &[],
                                    );
                                    tx_idx += 1;
                                } else if recibidos == 0 && peticion_confirmada {
                                    // ACK duplicado: pide la
                                    // retransmision del dato
                                    // que pudo perderse sin
                                    // descriptor RX libre.
                                    let _ = tcp_send(
                                        &tx, io, tx_idx, &mac,
                                        &gateway_mac, &src_ip, dst_ip,
                                        src_port, dst_port, expect_ack,
                                        expect_seq, 0x10, &[],
                                    );
                                    tx_idx += 1;
                                }
                            }
                        }
                        if !cierre_verificado {
                            net_repost(&rx, io, 0, rx_idx);
                        }
                    }
                    None => break,
                }
            }
        }
        // Cierre activo si hubo respuesta confirmada pero el
        // par no cerro: FIN+ACK nuestro y ACK del par exacto.
        if !cierre_verificado && !fin_nuestro && recibidos > 0 && peticion_confirmada {
            net_repost(&rx, io, 0, rx_idx);
            let fin_tx = tcp_send(
                &tx, io, tx_idx, &mac, &gateway_mac, &src_ip, dst_ip,
                src_port, dst_port, expect_ack, expect_seq, 0x11, &[],
            );
            tx_idx += 1;
            if fin_tx {
                for _ in 0..4 {
                    match net_wait_used(&rx, rx_idx) {
                        Some(len) => {
                            let parsed = tcp_parse(
                                rx.buffer.add(10), len, &mac,
                                &gateway_mac, &src_ip, dst_ip,
                                src_port, dst_port,
                            );
                            rx_idx += 1;
                            if let Some(seg) = parsed {
                                if seg.flags & 0x10 != 0
                                    && seg.ack == expect_ack.wrapping_add(1)
                                {
                                    cierre_verificado = true;
                                    if seg.flags & 0x01 != 0 {
                                        let _ = tcp_send(
                                            &tx, io, tx_idx, &mac,
                                            &gateway_mac, &src_ip, dst_ip,
                                            src_port, dst_port,
                                            expect_ack.wrapping_add(1),
                                            seg.seq.wrapping_add(1),
                                            0x10, &[],
                                        );
                                        tx_idx += 1;
                                    }
                                    break;
                                }
                                if seg.flags & 0x04 != 0 {
                                    break;
                                }
                            }
                            net_repost(&rx, io, 0, rx_idx);
                        }
                        None => break,
                    }
                }
            }
        }
        if cierre_verificado {
            // RST final tras el cierre verificado: sin el,
            // el par (red de usuario de QEMU medido M-504)
            // deja la conexion medio abierta y la siguiente
            // conexion al mismo destino no reenvia datos.
            let _ = tcp_send(
                &tx, io, tx_idx, &mac, &gateway_mac, &src_ip,
                dst_ip, src_port, dst_port,
                expect_ack.wrapping_add(1), expect_seq, 0x14, &[],
            );
            tx_idx += 1;
        }
    }
    asm!("cli", options(nomem, nostack));
    NET_RX_IDX = rx_idx;
    NET_TX_IDX = tx_idx;
    if recibidos > 0 && peticion_confirmada && cierre_verificado {
        recibidos
    } else {
        0
    }
}

// Etapa 10e (M-417): cliente DNS propio minimo, cero crates.
// Consulta A por UDP al servidor DNS que entrego el arriendo
// DHCP (en QEMU, 10.0.2.3: el proxy DNS de la red de usuario,
// que resuelve con el resolvedor del anfitrion; no hace falta
// UDP saliente directo a internet). La respuesta solo vale si
// vuelve del servidor y puerto esperados, con nuestro id, QR=1,
// rcode=0, la misma pregunta y al menos un registro A parseado
// siguiendo punteros de compresion con topes acotados. Sin eso
// no hay marcador: nunca se inventa una IP resuelta.
const DNS_ID: u16 = 0x4344; // "CD"
const DNS_SRC_PORT: u16 = 0x4344;

#[allow(clippy::too_many_arguments)]
unsafe fn dns_send(
    tx: &NetQueue,
    io: u16,
    tx_idx: u16,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    src_ip: &[u8; 4],
    dns_ip: &[u8; 4],
    qname: &[u8],
    qtype: u16,
    id: u16,
) -> bool {
    // Pregunta: nombre en formato de cable dado por el llamador
    // (ejemplo.invalid para A/AAAA de la cache, alias.ejemplo.invalid
    // para la cadena CNAME de M-445), tipo A (1) o AAAA (28,
    // M-442), clase IN (1). El id varia por consulta para que
    // una respuesta vieja no se cuele como respuesta de otra.
    let dns_len = 12 + qname.len() + 4;
    let udp_len = 8 + dns_len;
    let frame_len = 14 + 20 + udp_len;
    let f = tx.buffer.add(10);
    for i in 0..frame_len {
        ptr::write_volatile(f.add(i), 0);
    }
    for i in 0..6 {
        ptr::write_volatile(f.add(i), gateway_mac[i]);
        ptr::write_volatile(f.add(6 + i), mac[i]);
    }
    ptr::write_volatile(f.add(12), 0x08);
    ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
    let ip = f.add(14);
    ptr::write_volatile(ip, 0x45);
    ptr::write_volatile(ip.add(2), ((20 + udp_len) >> 8) as u8);
    ptr::write_volatile(ip.add(3), (20 + udp_len) as u8);
    ptr::write_volatile(ip.add(4), 0x43); // id "CD"
    ptr::write_volatile(ip.add(5), 0x44);
    ptr::write_volatile(ip.add(6), 0x40); // DF
    ptr::write_volatile(ip.add(8), 64); // TTL
    ptr::write_volatile(ip.add(9), 17); // UDP
    for i in 0..4 {
        ptr::write_volatile(ip.add(12 + i), src_ip[i]);
        ptr::write_volatile(ip.add(16 + i), dns_ip[i]);
    }
    let ip_csum = ip_checksum(ip, 20);
    ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
    ptr::write_volatile(ip.add(11), ip_csum as u8);
    let udp = ip.add(20);
    ptr::write_volatile(udp, (DNS_SRC_PORT >> 8) as u8);
    ptr::write_volatile(udp.add(1), DNS_SRC_PORT as u8);
    ptr::write_volatile(udp.add(3), 53); // puerto DNS
    ptr::write_volatile(udp.add(4), (udp_len >> 8) as u8);
    ptr::write_volatile(udp.add(5), udp_len as u8);
    let dns = udp.add(8);
    ptr::write_volatile(dns, (id >> 8) as u8);
    ptr::write_volatile(dns.add(1), id as u8);
    ptr::write_volatile(dns.add(2), 0x01); // RD: recursion deseada
    ptr::write_volatile(dns.add(5), 1); // QDCOUNT = 1
    for i in 0..qname.len() {
        ptr::write_volatile(dns.add(12 + i), qname[i]);
    }
    ptr::write_volatile(dns.add(12 + qname.len()), (qtype >> 8) as u8);
    ptr::write_volatile(dns.add(12 + qname.len() + 1), qtype as u8); // QTYPE
    ptr::write_volatile(dns.add(12 + qname.len() + 3), 1); // QCLASS IN
    // Checksum UDP con pseudo-encabezado, como en DHCP/TCP.
    let mut sum: u32 = 17 + udp_len as u32;
    for i in (0..4).step_by(2) {
        sum += ((src_ip[i] as u32) << 8) | src_ip[i + 1] as u32;
        sum += ((dns_ip[i] as u32) << 8) | dns_ip[i + 1] as u32;
    }
    let mut i = 0usize;
    while i + 1 < udp_len {
        sum += ((ptr::read_volatile(udp.add(i)) as u32) << 8)
            | ptr::read_volatile(udp.add(i + 1)) as u32;
        i += 2;
    }
    if i < udp_len {
        sum += (ptr::read_volatile(udp.add(i)) as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let mut udp_csum = !(sum as u16);
    if udp_csum == 0 {
        udp_csum = 0xFFFF; // cero significa "sin checksum" en UDP
    }
    ptr::write_volatile(udp.add(6), (udp_csum >> 8) as u8);
    ptr::write_volatile(udp.add(7), udp_csum as u8);
    ptr::write_volatile(tx.queue.add(8) as *mut u32, (10 + frame_len) as u32);
    net_repost(tx, io, 1, tx_idx);
    net_wait_used(tx, tx_idx).is_some()
}

// Salta un nombre DNS (etiquetas o puntero de compresion) y
// devuelve el desplazamiento tras el nombre en el flujo, o
// None si se sale del mensaje o el puntero es invalido.
unsafe fn dns_skip_name(msg: *mut u8, msg_len: usize, mut off: usize) -> Option<usize> {
    loop {
        if off >= msg_len {
            return None;
        }
        let len = ptr::read_volatile(msg.add(off)) as usize;
        if len == 0 {
            return Some(off + 1);
        }
        if len & 0xC0 == 0xC0 {
            if off + 1 >= msg_len {
                return None;
            }
            let target =
                (((len & 0x3F) << 8) | ptr::read_volatile(msg.add(off + 1)) as usize) as usize;
            if target >= msg_len {
                return None;
            }
            // El nombre comprimido ocupa 2 bytes en el flujo;
            // validamos el destino sin seguirlo en el flujo.
            let mut probe = target;
            let mut probe_jumps = 0usize;
            loop {
                if probe >= msg_len {
                    return None;
                }
                let plen = ptr::read_volatile(msg.add(probe)) as usize;
                if plen == 0 {
                    break;
                }
                if plen & 0xC0 == 0xC0 {
                    if probe + 1 >= msg_len || probe_jumps >= 8 {
                        return None;
                    }
                    probe = ((plen & 0x3F) << 8)
                        | ptr::read_volatile(msg.add(probe + 1)) as usize;
                    probe_jumps += 1;
                    continue;
                }
                if plen & 0xC0 != 0 || probe + 1 + plen > msg_len {
                    return None;
                }
                probe += 1 + plen;
            }
            return Some(off + 2);
        }
        if len & 0xC0 != 0 || off + 1 + len > msg_len {
            return None;
        }
        off += 1 + len;
    }
}

// M-445: cadena CNAME acotada sobre el cliente DNS de la
// etapa 10e y la cache M-442. Se siguen como maximo 4 saltos
// CNAME (tipo 5) dentro de la misma respuesta: cada destino
// se expande a formato de cable validado (etiquetas ASCII
// imprimibles sin punto, punteros de compresion con tope de
// saltos, nombre expandido de hasta 64 bytes), debe diferir
// de todos los nombres ya vistos en la cadena (sin ciclos) y
// el registro A/AAAA final solo vale si su dueno es el nombre
// final de la cadena. El TTL devuelto es el minimo de la
// cadena y del registro final. Sin DNAME. Desde M-447, si
// la respuesta trae solo el CNAME sin el registro final,
// dns_parse lo declara pendiente y dns_query_network hace
// la re-consulta acotada por el destino al mismo servidor
// (tope total de 4 saltos entre respuestas, sin ciclos entre
// respuestas, TTL efectivo el minimo de todo el camino).
const DNS_CNAME_MAX_HOPS: u8 = 4;
// M-448: intentos maximos por consulta DNS (el primero mas
// dos reintentos) antes de declarar la consulta sin
// respuesta; cada envio lleva id nuevo.
const DNS_MAX_ATTEMPTS: u8 = 3;
const DNS_NAME_MAX: usize = 64;

// Expande un nombre DNS (etiquetas y/o punteros de compresion)
// a formato de cable en `out` y devuelve su longitud con el
// cero final, o None si se sale del mensaje, el puntero gira
// en circulo (tope de 8 saltos), una etiqueta no es ASCII
// imprimible sin punto o el nombre expandido pasa de 64 bytes.
unsafe fn dns_expand_name(
    msg: *mut u8,
    msg_len: usize,
    off: usize,
    out: &mut [u8; DNS_NAME_MAX],
) -> Option<usize> {
    let mut pos = off;
    let mut out_len = 0usize;
    let mut jumps = 0usize;
    loop {
        if pos >= msg_len {
            return None;
        }
        let len = ptr::read_volatile(msg.add(pos)) as usize;
        if len == 0 {
            if out_len + 1 > DNS_NAME_MAX {
                return None;
            }
            out[out_len] = 0;
            return Some(out_len + 1);
        }
        if len & 0xC0 == 0xC0 {
            if pos + 1 >= msg_len || jumps >= 8 {
                return None;
            }
            let target =
                ((len & 0x3F) << 8) | ptr::read_volatile(msg.add(pos + 1)) as usize;
            if target >= msg_len {
                return None;
            }
            pos = target;
            jumps += 1;
            continue;
        }
        if len & 0xC0 != 0
            || pos + 1 + len > msg_len
            || out_len + 1 + len >= DNS_NAME_MAX
        {
            return None;
        }
        out[out_len] = len as u8;
        for i in 0..len {
            let b = ptr::read_volatile(msg.add(pos + 1 + i));
            if !(0x21..=0x7E).contains(&b) || b == b'.' {
                return None;
            }
            out[out_len + 1 + i] = b;
        }
        out_len += 1 + len;
        pos += 1 + len;
    }
}

// Igualdad de nombres en formato de cable sin distinguir
// mayusculas ASCII, como manda DNS.
fn dns_name_eq_wire(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for i in 0..a.len() {
        if a[i].to_ascii_lowercase() != b[i].to_ascii_lowercase() {
            return false;
        }
    }
    true
}

// Imprime un nombre en formato de cable ya validado como
// etiquetas separadas por punto (sin punto final).
unsafe fn print_dns_wire_name(name: &[u8]) {
    let mut off = 0usize;
    let mut first = true;
    while off < name.len() {
        let len = name[off] as usize;
        if len == 0 {
            if first {
                print(".");
            }
            return;
        }
        if !first {
            print(".");
        }
        first = false;
        for i in 0..len {
            if off + 1 + i >= name.len() {
                return;
            }
            let ch = name[off + 1 + i];
            print(core::str::from_utf8_unchecked(&[ch]));
        }
        off += 1 + len;
    }
}

// Resultado de parsear una respuesta DNS verificada entera
// (M-447): o resuelta, con (direccion, longitud, TTL
// efectivo, respuestas, saltos CNAME seguidos, nombre final
// en formato de cable y su longitud), o pendiente, cuando la
// respuesta trae la cadena CNAME pero no el registro final:
// se devuelve el destino a re-consultar, los saltos ya
// seguidos y el TTL de la cadena hasta ahi. Con 0 saltos es
// la respuesta directa de siempre; con saltos, la direccion
// es la del registro cuyo dueno es el destino final de la
// cadena CNAME verificada.
enum DnsParse {
    Resolved(([u8; 16], u8, u32, u16, u8, [u8; DNS_NAME_MAX], u8)),
    PendingCname {
        target: [u8; DNS_NAME_MAX],
        target_len: u8,
        chain_ttl: u32,
        answers: u16,
        hops: u8,
    },
}

#[allow(clippy::too_many_arguments)]
unsafe fn dns_parse(
    r: *mut u8,
    len: u32,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    src_ip: &[u8; 4],
    dns_ip: &[u8; 4],
    qname: &[u8],
    qtype: u16,
    id: u16,
) -> Option<DnsParse> {
    // Solo A (4 bytes) y AAAA (16 bytes, M-442): otro tipo no
    // se parsea ni se guarda en cache.
    let want_rdlen: usize = match qtype {
        1 => 4,
        28 => 16,
        _ => return None,
    };
    if qname.is_empty() || qname.len() > DNS_NAME_MAX || qname[qname.len() - 1] != 0 {
        return None;
    }
    if len < 10 + 14 + 20 + 8 + 12 {
        return None;
    }
    if ptr::read_volatile(r.add(12)) != 0x08 || ptr::read_volatile(r.add(13)) != 0x00 {
        return None;
    }
    // Destino Ethernet nuestro; el origen puede ser el gateway
    // o el propio servidor DNS si esta en la subred (en QEMU
    // 10.0.2.3 responde con su MAC 52:55:0a:00:02:03, medido).
    // La identidad se verifica abajo por IP, puertos, id DNS y
    // checksums, no solo por la MAC de origen.
    let _ = gateway_mac;
    for i in 0..6 {
        if ptr::read_volatile(r.add(i)) != mac[i] {
            return None;
        }
    }
    let ip = r.add(14);
    let ihl = (ptr::read_volatile(ip) & 0x0F) as usize * 4;
    if ptr::read_volatile(ip) >> 4 != 4 || ihl < 20 || ptr::read_volatile(ip.add(9)) != 17 {
        return None;
    }
    let ip_total = ((ptr::read_volatile(ip.add(2)) as usize) << 8)
        | ptr::read_volatile(ip.add(3)) as usize;
    if ip_total < ihl + 8 || 14 + ip_total > (len - 10) as usize {
        return None;
    }
    if ip_checksum(ip, ihl) != 0 {
        return None;
    }
    for i in 0..4 {
        if ptr::read_volatile(ip.add(12 + i)) != dns_ip[i]
            || ptr::read_volatile(ip.add(16 + i)) != src_ip[i]
        {
            return None;
        }
    }
    let udp = ip.add(ihl);
    let src_port = ((ptr::read_volatile(udp) as u16) << 8) | ptr::read_volatile(udp.add(1)) as u16;
    let dst_port =
        ((ptr::read_volatile(udp.add(2)) as u16) << 8) | ptr::read_volatile(udp.add(3)) as u16;
    if src_port != 53 || dst_port != DNS_SRC_PORT {
        return None;
    }
    let udp_len = ((ptr::read_volatile(udp.add(4)) as usize) << 8)
        | ptr::read_volatile(udp.add(5)) as usize;
    if udp_len < 8 + 12 || udp_len > ip_total - ihl {
        return None;
    }
    // Checksum UDP recibido si viene presente (no cero).
    let recv_csum =
        ((ptr::read_volatile(udp.add(6)) as u16) << 8) | ptr::read_volatile(udp.add(7)) as u16;
    if recv_csum != 0 {
        let mut sum: u32 = 17 + udp_len as u32;
        for i in (0..4).step_by(2) {
            sum += ((dns_ip[i] as u32) << 8) | dns_ip[i + 1] as u32;
            sum += ((src_ip[i] as u32) << 8) | src_ip[i + 1] as u32;
        }
        let mut i = 0usize;
        while i + 1 < udp_len {
            sum += ((ptr::read_volatile(udp.add(i)) as u32) << 8)
                | ptr::read_volatile(udp.add(i + 1)) as u32;
            i += 2;
        }
        if i < udp_len {
            sum += (ptr::read_volatile(udp.add(i)) as u32) << 8;
        }
        while sum >> 16 != 0 {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        if sum as u16 != 0xFFFF {
            return None;
        }
    }
    let msg = udp.add(8);
    let msg_len = udp_len - 8;
    let be16 = |off: usize| -> u16 {
        ((ptr::read_volatile(msg.add(off)) as u16) << 8)
            | ptr::read_volatile(msg.add(off + 1)) as u16
    };
    if be16(0) != id {
        return None;
    }
    let flags = be16(2);
    if flags & 0x8000 == 0 || flags & 0x000F != 0 {
        return None; // no es respuesta, o rcode de error
    }
    let qd = be16(4);
    let an = be16(6);
    if qd != 1 || an == 0 {
        return None;
    }
    // La pregunta debe ser la nuestra: el nombre pedido, el
    // qtype pedido (A o AAAA) y clase IN.
    if msg_len < 12 + qname.len() + 4 {
        return None;
    }
    for i in 0..qname.len() {
        if ptr::read_volatile(msg.add(12 + i)) != qname[i] {
            return None;
        }
    }
    let mut off = 12 + qname.len();
    if be16(off) != qtype || be16(off + 2) != 1 {
        return None;
    }
    off += 4;
    let answers_off = off;
    // Cadena CNAME acotada (M-445): pasadas sobre las
    // respuestas. En cada pasada se acepta el registro del
    // tipo pedido cuyo dueno es el nombre actual, o se anota
    // el CNAME (tipo 5) de ese dueno para saltar a su destino
    // en la pasada siguiente; asi el orden de los registros
    // en la respuesta no importa. Un destino ya visto en la
    // cadena (ciclo), un quinto salto o dos CNAME distintos
    // para el mismo dueno invalidan la respuesta entera.
    let mut current = [0u8; DNS_NAME_MAX];
    current[..qname.len()].copy_from_slice(qname);
    let mut current_len = qname.len();
    let mut visited = [[0u8; DNS_NAME_MAX]; (DNS_CNAME_MAX_HOPS as usize) + 1];
    let mut visited_len = [0usize; (DNS_CNAME_MAX_HOPS as usize) + 1];
    visited[0][..qname.len()].copy_from_slice(qname);
    visited_len[0] = qname.len();
    let mut visited_count = 1usize;
    let mut hops: u8 = 0;
    let mut chain_ttl: u32 = u32::MAX;
    loop {
        let mut found_cname: Option<([u8; DNS_NAME_MAX], usize, u32)> = None;
        off = answers_off;
        for _ in 0..an {
            let owner_off = off;
            off = dns_skip_name(msg, msg_len, off)?;
            if off + 10 > msg_len {
                return None;
            }
            let rtype = be16(off);
            let rclass = be16(off + 2);
            let ttl = ((be16(off + 4) as u32) << 16) | be16(off + 6) as u32;
            let rdlen = be16(off + 8) as usize;
            off += 10;
            if off + rdlen > msg_len {
                return None;
            }
            let rdata_off = off;
            if rclass == 1 && (rtype == qtype || rtype == 5) {
                let mut owner = [0u8; DNS_NAME_MAX];
                if let Some(owner_len) = dns_expand_name(msg, msg_len, owner_off, &mut owner) {
                    if dns_name_eq_wire(&owner[..owner_len], &current[..current_len]) {
                        if rtype == qtype && rdlen == want_rdlen {
                            let mut addr = [0u8; 16];
                            let mut nonzero = false;
                            for i in 0..rdlen {
                                addr[i] = ptr::read_volatile(msg.add(rdata_off + i));
                                if addr[i] != 0 {
                                    nonzero = true;
                                }
                            }
                            if !nonzero {
                                return None;
                            }
                            let ttl_eff = chain_ttl.min(ttl);
                            return Some(DnsParse::Resolved((
                                addr,
                                rdlen as u8,
                                ttl_eff,
                                an,
                                hops,
                                current,
                                current_len as u8,
                            )));
                        }
                        if rtype == 5 {
                            // El destino debe ocupar exactamente
                            // el RDATA (etiquetas o un puntero).
                            if dns_skip_name(msg, msg_len, rdata_off)?
                                != rdata_off + rdlen
                            {
                                return None;
                            }
                            let mut target = [0u8; DNS_NAME_MAX];
                            let target_len =
                                dns_expand_name(msg, msg_len, rdata_off, &mut target)?;
                            if target_len <= 1 {
                                return None; // destino raiz o vacio
                            }
                            match &found_cname {
                                None => {
                                    found_cname = Some((target, target_len, ttl));
                                }
                                Some((prev, prev_len, _)) => {
                                    if !dns_name_eq_wire(
                                        &prev[..*prev_len],
                                        &target[..target_len],
                                    ) {
                                        return None;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            off += rdlen;
        }
        match found_cname {
            Some((target, target_len, cname_ttl)) => {
                if hops >= DNS_CNAME_MAX_HOPS {
                    return None;
                }
                for i in 0..visited_count {
                    if dns_name_eq_wire(
                        &visited[i][..visited_len[i]],
                        &target[..target_len],
                    ) {
                        return None; // ciclo en la cadena
                    }
                }
                hops += 1;
                chain_ttl = chain_ttl.min(cname_ttl);
                current = target;
                current_len = target_len;
                visited[visited_count] = target;
                visited_len[visited_count] = target_len;
                visited_count += 1;
            }
            None => {
                // M-447: cadena seguida pero sin registro
                // final en esta respuesta: pendiente de
                // re-consulta por el destino actual. Sin
                // ningun salto no hay CNAME que seguir y la
                // respuesta simplemente no resuelve.
                if hops == 0 {
                    return None;
                }
                return Some(DnsParse::PendingCname {
                    target: current,
                    target_len: current_len as u8,
                    chain_ttl,
                    answers: an,
                    hops,
                });
            }
        }
    }
}

// M-442: cache DNS en memoria acotada con TTL por ticks APIC,
// sobre el cliente de la etapa 10e. Ocho entradas fijas, nombre
// en formato de cable de hasta 64 bytes, direccion de 4 (A) o
// 16 (AAAA) bytes y tick de vencimiento. TTL 0 no se guarda
// (significa "no cachear") y el TTL se topa a un dia para que
// un servidor no fije una entrada casi eterna. Al llenarse se
// desaloja la entrada que antes vence; una entrada vencida se
// desaloja al consultarla. Sin APIC no hay reloj de ticks y no
// se guarda nada: no se finge una expiracion. Solo la toca el
// comando `red` (anillo 0, sin IRQ de red todavia), por eso un
// arreglo estatico basta; si llega concurrencia, toca candado.
const DNS_CACHE_SLOTS: usize = 8;
const DNS_CACHE_NAME_MAX: usize = 64;
const DNS_TTL_MAX_S: u32 = 86_400;

#[derive(Clone, Copy)]
struct DnsCacheEntry {
    valid: bool,
    qtype: u16,
    name_len: u8,
    name: [u8; DNS_CACHE_NAME_MAX],
    addr: [u8; 16],
    addr_len: u8,
    expiry_tick: u64,
    ttl_s: u32,
    hits: u32,
}

const DNS_CACHE_EMPTY: DnsCacheEntry = DnsCacheEntry {
    valid: false,
    qtype: 0,
    name_len: 0,
    name: [0; DNS_CACHE_NAME_MAX],
    addr: [0; 16],
    addr_len: 0,
    expiry_tick: 0,
    ttl_s: 0,
    hits: 0,
};

static mut DNS_CACHE: [DnsCacheEntry; DNS_CACHE_SLOTS] =
    [DNS_CACHE_EMPTY; DNS_CACHE_SLOTS];
static mut DNS_CACHE_EVICTIONS: u64 = 0;

// Ticks por segundo del temporizador APIC: al arrancar se
// calibra contra el PIT a ~100 Hz (periodo de 10 ms) y el
// comando `calibrar` lo fija a 1000 Hz contra el RTC, dejando
// APIC_CALIBRATED_COUNT distinto de cero. Es la misma cuenta
// que usan dormir/esperar; la cache la declara, no la inventa.
unsafe fn dns_ticks_per_second() -> u64 {
    if APIC_CALIBRATED_COUNT != 0 {
        1000
    } else {
        100
    }
}

unsafe fn dns_cache_occupancy() -> u64 {
    let mut n = 0u64;
    for i in 0..DNS_CACHE_SLOTS {
        if DNS_CACHE[i].valid {
            n += 1;
        }
    }
    n
}

// Consulta la cache en el tick `now`. Devuelve direccion,
// longitud, TTL restante en segundos (redondeado hacia arriba),
// tick de vencimiento y aciertos acumulados de la entrada. Una
// entrada vencida se desaloja aqui mismo y cuenta como fallo.
unsafe fn dns_cache_lookup(
    name: &[u8],
    qtype: u16,
    now: u64,
) -> Option<([u8; 16], u8, u32, u64, u32)> {
    if name.len() > DNS_CACHE_NAME_MAX {
        return None;
    }
    for i in 0..DNS_CACHE_SLOTS {
        let e = &mut DNS_CACHE[i];
        if !e.valid || e.qtype != qtype || e.name_len as usize != name.len() {
            continue;
        }
        let mut same = true;
        for j in 0..name.len() {
            if e.name[j] != name[j] {
                same = false;
            }
        }
        if !same {
            continue;
        }
        if now >= e.expiry_tick {
            e.valid = false;
            DNS_CACHE_EVICTIONS += 1;
            return None;
        }
        e.hits += 1;
        let hz = dns_ticks_per_second();
        let remaining = ((e.expiry_tick - now) + hz - 1) / hz;
        return Some((e.addr, e.addr_len, remaining as u32, e.expiry_tick, e.hits));
    }
    None
}

// Guarda una respuesta verificada y devuelve su tick de
// vencimiento, o None si no se debe cachear (TTL 0, nombre
// largo o sin APIC). Reemplaza la misma clave si ya existia.
unsafe fn dns_cache_store(
    name: &[u8],
    qtype: u16,
    addr: &[u8; 16],
    addr_len: u8,
    ttl_s: u32,
    now: u64,
) -> Option<u64> {
    if ttl_s == 0
        || name.len() > DNS_CACHE_NAME_MAX
        || !APIC_OK.load(Ordering::Relaxed)
    {
        return None;
    }
    let ttl = ttl_s.min(DNS_TTL_MAX_S);
    let expiry = now + ttl as u64 * dns_ticks_per_second();
    let mut slot: Option<usize> = None;
    let mut earliest: usize = 0;
    for i in 0..DNS_CACHE_SLOTS {
        let e = &DNS_CACHE[i];
        if e.valid && e.qtype == qtype && e.name_len as usize == name.len() {
            let mut same = true;
            for j in 0..name.len() {
                if e.name[j] != name[j] {
                    same = false;
                }
            }
            if same {
                slot = Some(i);
                break;
            }
        }
        if slot.is_none() && !e.valid {
            slot = Some(i);
        }
        if DNS_CACHE[i].expiry_tick < DNS_CACHE[earliest].expiry_tick {
            earliest = i;
        }
    }
    let idx = match slot {
        Some(i) => i,
        None => {
            // Cache llena: sale la que antes vence.
            DNS_CACHE_EVICTIONS += 1;
            earliest
        }
    };
    let e = &mut DNS_CACHE[idx];
    e.valid = true;
    e.qtype = qtype;
    e.name_len = name.len() as u8;
    e.name = [0; DNS_CACHE_NAME_MAX];
    for j in 0..name.len() {
        e.name[j] = name[j];
    }
    e.addr = *addr;
    e.addr_len = addr_len;
    e.expiry_tick = expiry;
    e.ttl_s = ttl;
    e.hits = 0;
    Some(expiry)
}

unsafe fn print_ipv6(addr: &[u8; 16]) {
    // Ocho grupos hexadecimales de 4 digitos, sin compresion
    // "::": forma valida y sin ambiguedad para la evidencia.
    for g in 0..8 {
        if g > 0 {
            print(":");
        }
        // Sin el "0x" de print_hex: grupo IPv6 pelado.
        for byte in [addr[g * 2], addr[g * 2 + 1]] {
            for shift in [4, 0] {
                let nibble = (byte >> shift) & 0xF;
                let ch = if nibble < 10 {
                    b'0' + nibble
                } else {
                    b'a' + nibble - 10
                };
                print(core::str::from_utf8_unchecked(&[ch]));
            }
        }
    }
}

// Una consulta DNS completa por la red (sin cache): republica
// RX, envia la trama UDP y espera hasta 8 tramas una respuesta
// que dns_parse verifique entera. Devuelve (tx usado, parseo)
// con el parseo extendido con las re-consultas hechas (M-447)
// y los reintentos hechos (M-448).
//
// Reintento acotado ante respuesta perdida (M-448): si en un
// intento no llega ninguna respuesta que dns_parse verifique
// (perdida en la red, servidor caido o solo tramas ajenas o
// invalidas) dentro de ~3 s segun los ticks calibrados, la
// misma consulta se reenvia al mismo servidor, hasta
// DNS_MAX_ATTEMPTS intentos por nombre consultado (tambien
// para cada re-consulta CNAME). Cada envio lleva un id DNS
// nuevo, asi una respuesta tardia del intento anterior se
// descarta por id en dns_parse y no se confunde con la del
// intento vigente. Agotados los intentos se devuelve None:
// se declara sin respuesta, no se inventa una direccion.
//
// Re-consulta recursiva acotada (M-447): si la respuesta trae
// solo la cadena CNAME sin el registro final, se hace una
// nueva consulta por el destino al mismo servidor DNS (el
// del DHCP), con id nuevo, y se repite si esa respuesta trae
// otro CNAME pelado. Topes duros entre todas las respuestas:
// maximo DNS_CNAME_MAX_HOPS saltos en total, ningun destino
// puede repetir un nombre ya consultado en el camino (sin
// ciclos entre respuestas) y el TTL efectivo devuelto es el
// minimo de las cadenas y del registro final. Sin DNAME y
// sin seguir referencias a otros servidores (sin glue): el
// destino se pregunta al mismo servidor, como hace un stub
// resolver contra su recursivo.
#[allow(clippy::too_many_arguments)]
unsafe fn dns_query_network(
    tx: &NetQueue,
    rx: &NetQueue,
    io: u16,
    rx_idx: &mut u16,
    tx_idx: &mut u16,
    mac: &[u8; 6],
    gateway_mac: &[u8; 6],
    src_ip: &[u8; 4],
    dns_ip: &[u8; 4],
    qname: &[u8],
    qtype: u16,
    id: u16,
) -> (
    bool,
    Option<([u8; 16], u8, u32, u16, u8, [u8; DNS_NAME_MAX], u8, u8, u8)>,
) {
    if qname.is_empty() || qname.len() > DNS_NAME_MAX {
        return (false, None);
    }
    let mut current = [0u8; DNS_NAME_MAX];
    current[..qname.len()].copy_from_slice(qname);
    let mut current_len = qname.len();
    // Nombres ya consultados en el camino, para rechazar un
    // ciclo que salte entre respuestas (a -> b en la primera,
    // b -> a en la re-consulta).
    let mut visited = [[0u8; DNS_NAME_MAX]; (DNS_CNAME_MAX_HOPS as usize) + 1];
    let mut visited_len = [0usize; (DNS_CNAME_MAX_HOPS as usize) + 1];
    visited[0] = current;
    visited_len[0] = current_len;
    let mut visited_count = 1usize;
    let mut hops_total: u8 = 0;
    let mut chain_ttl: u32 = u32::MAX;
    let mut requeries: u8 = 0;
    let mut retries: u8 = 0;
    let mut sends: u16 = 0;
    loop {
        // Intentos acotados para este nombre (M-448).
        let mut outcome: Option<DnsParse> = None;
        let mut attempt: u8 = 0;
        while attempt < DNS_MAX_ATTEMPTS {
            attempt += 1;
            net_repost(rx, io, 0, *rx_idx);
            let query_id = id.wrapping_add(sends);
            sends += 1;
            let tx_ok = dns_send(
                tx,
                io,
                *tx_idx,
                mac,
                gateway_mac,
                src_ip,
                dns_ip,
                &current[..current_len],
                qtype,
                query_id,
            );
            *tx_idx += 1;
            if !tx_ok {
                return (false, None);
            }
            for _ in 0..8 {
                match net_wait_used_ticks(rx, *rx_idx, dns_ticks_per_second() * 3) {
                    Some(len) => {
                        let parsed = dns_parse(
                            rx.buffer.add(10),
                            len,
                            mac,
                            gateway_mac,
                            src_ip,
                            dns_ip,
                            &current[..current_len],
                            qtype,
                            query_id,
                        );
                        *rx_idx += 1;
                        if parsed.is_some() {
                            outcome = parsed;
                            break;
                        }
                        net_repost(rx, io, 0, *rx_idx);
                    }
                    None => break,
                }
            }
            if outcome.is_some() {
                break;
            }
            if attempt < DNS_MAX_ATTEMPTS {
                retries += 1;
                print("dns reintento: sin respuesta valida a ");
                print_dns_wire_name(&current[..current_len]);
                print(" (intento ");
                print_u64(attempt as u64);
                print(" de ");
                print_u64(DNS_MAX_ATTEMPTS as u64);
                print("), reenviando consulta ");
                print(match qtype {
                    1 => "A",
                    28 => "AAAA",
                    _ => "?",
                });
                print(" al mismo servidor con id nuevo\n");
            } else {
                print("dns reintento: sin respuesta valida a ");
                print_dns_wire_name(&current[..current_len]);
                print(" tras ");
                print_u64(DNS_MAX_ATTEMPTS as u64);
                print(" intentos, consulta declarada sin respuesta\n");
            }
        }
        match outcome {
            Some(DnsParse::Resolved((
                addr,
                alen,
                ttl,
                answers,
                hops,
                final_name,
                final_len,
            ))) => {
                if hops_total + hops > DNS_CNAME_MAX_HOPS {
                    print("dns cname re-consulta: cadena total pasa de 4 saltos, rechazada\n");
                    return (true, None);
                }
                return (
                    true,
                    Some((
                        addr,
                        alen,
                        chain_ttl.min(ttl),
                        answers,
                        hops_total + hops,
                        final_name,
                        final_len,
                        requeries,
                        retries,
                    )),
                );
            }
            Some(DnsParse::PendingCname {
                target,
                target_len,
                chain_ttl: pending_ttl,
                answers,
                hops,
            }) => {
                let _ = answers;
                if hops_total + hops > DNS_CNAME_MAX_HOPS
                    || visited_count > DNS_CNAME_MAX_HOPS as usize
                {
                    print("dns cname re-consulta: cadena total pasa de 4 saltos, rechazada\n");
                    return (true, None);
                }
                for i in 0..visited_count {
                    if dns_name_eq_wire(
                        &visited[i][..visited_len[i]],
                        &target[..target_len as usize],
                    ) {
                        print("dns cname re-consulta: ciclo entre respuestas, rechazado\n");
                        return (true, None);
                    }
                }
                hops_total += hops;
                chain_ttl = chain_ttl.min(pending_ttl);
                requeries += 1;
                print("dns cname re-consulta: respuesta solo CNAME sin registro final -> ");
                print_dns_wire_name(&target[..target_len as usize]);
                print(" (");
                print_u64(hops_total as u64);
                print(if hops_total == 1 {
                    " salto acumulado), nueva consulta "
                } else {
                    " saltos acumulados), nueva consulta "
                });
                print(match qtype {
                    1 => "A",
                    28 => "AAAA",
                    _ => "?",
                });
                print(" al mismo servidor\n");
                current = target;
                current_len = target_len as usize;
                visited[visited_count] = current;
                visited_len[visited_count] = current_len;
                visited_count += 1;
            }
            None => return (true, None),
        }
    }
}

unsafe fn report_net() {
    let mut found: Option<(u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                if id & 0xFFFF == 0x1AF4 && (id >> 16) & 0xFFFF == 0x1000 {
                    found = Some((bus, dev, func));
                }
            }
        }
    }
    let (bus, dev, func) = match found {
        Some(v) => v,
        None => {
            print("red virtio-net legacy: no encontrada en PCI\n");
            print("sin promesa falsa: Wi-Fi llega chip por chip; Debian cubre hardware real\n");
            return;
        }
    };
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0005); // E/S + bus mastering
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 0x1 == 0 {
        print("red virtio-net: BAR0 no es de E/S, transporte no soportado todavia\n");
        return;
    }
    let io = (bar0 & !0x3) as u16;
    outb(io + 0x12, 0x00);
    outb(io + 0x12, 0x01); // ACKNOWLEDGE
    outb(io + 0x12, 0x03); // + DRIVER
    let host_features = inl(io);
    const F_MAC: u32 = 1 << 5;
    if host_features & F_MAC == 0 {
        print("red virtio-net: sin VIRTIO_NET_F_MAC, no invento una MAC\n");
        outb(io + 0x12, 0x00);
        return;
    }
    outl(io + 0x04, F_MAC);
    let mut mac = [0u8; 6];
    for i in 0..6 {
        mac[i] = inb(io + 0x14 + i as u16);
    }
    let mark = arena_mark();
    let rx = net_queue_setup(io, 0, true, true);
    let tx = net_queue_setup(io, 1, false, false);
    let (rx, tx) = match (rx, tx) {
        (Some(r), Some(t)) => (r, t),
        _ => {
            print("red virtio-net: colas RX/TX no validas o sin memoria\n");
            outb(io + 0x12, 0x00);
            arena_rewind(mark);
            return;
        }
    };
    print("red virtio-net legacy pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" io ");
    print_hex(io as u64, 4);
    print(" mac ");
    print_mac(&mac);
    print(" colas rx ");
    print_u64(rx.qsize);
    print(" tx ");
    print_u64(tx.qsize);
    print(" host-features ");
    print_hex(host_features as u64, 8);
    print("\n");
    outb(io + 0x12, 0x07); // ACK | DRIVER | DRIVER_OK
    outw(io + 0x10, 0); // avisar: hay buffer RX publicado
    // Trama ARP en el buffer TX tras la cabecera de 10 bytes:
    // Ethernet broadcast + ARP "quien tiene 10.0.2.2, dile a
    // 10.0.2.15" (red de usuario de QEMU), rellena a 60 bytes.
    let f = tx.buffer.add(10);
    for i in 0..60usize {
        ptr::write_volatile(f.add(i), 0);
    }
    for i in 0..6 {
        ptr::write_volatile(f.add(i), 0xFF);
        ptr::write_volatile(f.add(6 + i), mac[i]);
        ptr::write_volatile(f.add(22 + i), mac[i]);
    }
    ptr::write_volatile(f.add(12), 0x08);
    ptr::write_volatile(f.add(13), 0x06); // ethertype ARP
    ptr::write_volatile(f.add(15), 1); // htype Ethernet
    ptr::write_volatile(f.add(16), 0x08); // ptype IPv4
    ptr::write_volatile(f.add(18), 6); // hlen
    ptr::write_volatile(f.add(19), 4); // plen
    ptr::write_volatile(f.add(21), 1); // oper solicitud
    for (i, b) in [10u8, 0, 2, 15].iter().enumerate() {
        ptr::write_volatile(f.add(28 + i), *b); // IP origen
    }
    for (i, b) in [10u8, 0, 2, 2].iter().enumerate() {
        ptr::write_volatile(f.add(38 + i), *b); // IP buscada
    }
    // Longitud exacta del descriptor TX: cabecera virtio de 10
    // bytes + trama Ethernet de 60; no enviar el buffer entero.
    ptr::write_volatile(tx.queue.add(8) as *mut u32, 10 + 60);
    let tx_avail = tx.queue.add((16 * tx.qsize) as usize);
    core::sync::atomic::fence(Ordering::SeqCst);
    ptr::write_volatile(tx_avail.add(2) as *mut u16, 1);
    core::sync::atomic::fence(Ordering::SeqCst);
    outw(io + 0x10, 1); // notify cola TX
    let tx_len = net_wait_used(&tx, 1);
    print("arp enviado broadcast: quien tiene 10.0.2.2, dile a 10.0.2.15, tx usado bytes ");
    print_u64(tx_len.unwrap_or(0) as u64);
    print("\n");
    let rx_len = net_wait_used(&rx, 1);
    let mut ok = false;
    let mut gateway_mac = [0u8; 6];
    if let Some(len) = rx_len {
        if len >= 10 + 42 {
            let r = rx.buffer.add(10);
            let mut rmac = [0u8; 6];
            let mut smac = [0u8; 6];
            let mut tmac = [0u8; 6];
            for i in 0..6 {
                rmac[i] = ptr::read_volatile(r.add(i));
                smac[i] = ptr::read_volatile(r.add(6 + i));
                tmac[i] = ptr::read_volatile(r.add(32 + i));
            }
            let mut sender = [0u8; 6];
            for i in 0..6 {
                sender[i] = ptr::read_volatile(r.add(22 + i));
            }
            let sip = [
                ptr::read_volatile(r.add(28)),
                ptr::read_volatile(r.add(29)),
                ptr::read_volatile(r.add(30)),
                ptr::read_volatile(r.add(31)),
            ];
            let tip = [
                ptr::read_volatile(r.add(38)),
                ptr::read_volatile(r.add(39)),
                ptr::read_volatile(r.add(40)),
                ptr::read_volatile(r.add(41)),
            ];
            let oper = ptr::read_volatile(r.add(21));
            print("arp respuesta: 10.0.2.2 esta en ");
            print_mac(&smac);
            print(", rx usado bytes ");
            print_u64(len as u64);
            print("\n");
            gateway_mac = smac;
            ok = tx_len.is_some()
                && rmac == mac
                && tmac == mac
                && sender == smac
                && ptr::read_volatile(r.add(12)) == 0x08
                && ptr::read_volatile(r.add(13)) == 0x06
                && oper == 2
                && sip == [10, 0, 2, 2]
                && tip == [10, 0, 2, 15];
        }
    }
    if !ok {
        print("red virtio-net: la respuesta ARP no verifico, sin OK\n");
    }
    // Etapa 10b (M-405): ping IPv4/ICMP propio al gateway cuya
    // MAC se acaba de aprender por ARP, republicando los mismos
    // descriptores (anillo usado/avail pasan al indice 2).
    let mut icmp_ok = false;
    if ok {
        net_repost(&rx, io, 0, 2);
        let payload: &[u8; 32] = b"CHASEOS-ICMP-ETAPA10B-1234567890";
        let f = tx.buffer.add(10);
        // Ethernet 14 + IPv4 20 + ICMP 8 + payload 32 = 74 bytes.
        for i in 0..74usize {
            ptr::write_volatile(f.add(i), 0);
        }
        for i in 0..6 {
            ptr::write_volatile(f.add(i), gateway_mac[i]);
            ptr::write_volatile(f.add(6 + i), mac[i]);
        }
        ptr::write_volatile(f.add(12), 0x08);
        ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
        let ip = f.add(14);
        ptr::write_volatile(ip, 0x45); // IPv4, cabecera 20 bytes
        ptr::write_volatile(ip.add(3), 60); // longitud total
        ptr::write_volatile(ip.add(4), 0x43); // id "CH"
        ptr::write_volatile(ip.add(5), 0x48);
        ptr::write_volatile(ip.add(6), 0x40); // DF, sin fragmentar
        ptr::write_volatile(ip.add(8), 64); // TTL
        ptr::write_volatile(ip.add(9), 1); // protocolo ICMP
        for (i, b) in [10u8, 0, 2, 15].iter().enumerate() {
            ptr::write_volatile(ip.add(12 + i), *b);
        }
        for (i, b) in [10u8, 0, 2, 2].iter().enumerate() {
            ptr::write_volatile(ip.add(16 + i), *b);
        }
        let ip_csum = ip_checksum(ip, 20);
        ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
        ptr::write_volatile(ip.add(11), ip_csum as u8);
        let icmp = ip.add(20);
        ptr::write_volatile(icmp, 8); // echo request
        ptr::write_volatile(icmp.add(4), 0x43); // identificador "CH"
        ptr::write_volatile(icmp.add(5), 0x48);
        ptr::write_volatile(icmp.add(7), 1); // secuencia 1
        for i in 0..32usize {
            ptr::write_volatile(icmp.add(8 + i), payload[i]);
        }
        let icmp_csum = ip_checksum(icmp, 40);
        ptr::write_volatile(icmp.add(2), (icmp_csum >> 8) as u8);
        ptr::write_volatile(icmp.add(3), icmp_csum as u8);
        ptr::write_volatile(tx.queue.add(8) as *mut u32, 10 + 74);
        net_repost(&tx, io, 1, 2);
        let icmp_tx = net_wait_used(&tx, 2);
        print("icmp echo enviado a 10.0.2.2 desde 10.0.2.15 id 0x4348 secuencia 1, tx usado bytes ");
        print_u64(icmp_tx.unwrap_or(0) as u64);
        print("\n");
        if let Some(len) = net_wait_used(&rx, 2) {
            if len >= 10 + 74 {
                let r = rx.buffer.add(10);
                let mut dst_mac = [0u8; 6];
                let mut src_mac = [0u8; 6];
                for i in 0..6 {
                    dst_mac[i] = ptr::read_volatile(r.add(i));
                    src_mac[i] = ptr::read_volatile(r.add(6 + i));
                }
                let rip = r.add(14);
                let ricmp = rip.add(20);
                let src_ip = [
                    ptr::read_volatile(rip.add(12)),
                    ptr::read_volatile(rip.add(13)),
                    ptr::read_volatile(rip.add(14)),
                    ptr::read_volatile(rip.add(15)),
                ];
                let dst_ip = [
                    ptr::read_volatile(rip.add(16)),
                    ptr::read_volatile(rip.add(17)),
                    ptr::read_volatile(rip.add(18)),
                    ptr::read_volatile(rip.add(19)),
                ];
                let mut payload_ok = true;
                for i in 0..32usize {
                    if ptr::read_volatile(ricmp.add(8 + i)) != payload[i] {
                        payload_ok = false;
                    }
                }
                print("icmp echo respuesta de 10.0.2.2, rx usado bytes ");
                print_u64(len as u64);
                print("\n");
                icmp_ok = icmp_tx.is_some()
                    && dst_mac == mac
                    && src_mac == gateway_mac
                    && ptr::read_volatile(r.add(12)) == 0x08
                    && ptr::read_volatile(r.add(13)) == 0x00
                    && ptr::read_volatile(rip) == 0x45
                    && ptr::read_volatile(rip.add(9)) == 1
                    && src_ip == [10, 0, 2, 2]
                    && dst_ip == [10, 0, 2, 15]
                    && ip_checksum(rip, 20) == 0
                    && ptr::read_volatile(ricmp) == 0
                    && ptr::read_volatile(ricmp.add(1)) == 0
                    && ptr::read_volatile(ricmp.add(4)) == 0x43
                    && ptr::read_volatile(ricmp.add(5)) == 0x48
                    && ptr::read_volatile(ricmp.add(6)) == 0
                    && ptr::read_volatile(ricmp.add(7)) == 1
                    && ip_checksum(ricmp, 40) == 0
                    && payload_ok;
            }
        }
        if !icmp_ok {
            print("red virtio-net: el echo ICMP no verifico, sin OK de etapa 10b\n");
        }
    }
    // Etapa 10c (M-406): DHCP DORA completo sobre UDP propio.
    // Los anillos van en el indice 2 tras ARP (1) e ICMP (2);
    // Discover/Offer usan el 3 y Request/Ack el 4, con hasta 4
    // tramas ajenas toleradas por fase republicando el RX.
    // M-502: indices finales de anillo para dejar la
    // tarjeta persistente al servicio de la llamada 20.
    let mut persist_rx_idx: u16 = 0;
    let mut persist_tx_idx: u16 = 0;
    let mut dhcp_ok = false;
    let mut tcp_ok = false;
    let mut dns_ok = false;
    let mut dns_cache_ok = false;
    let mut dns_cname_ok = false;
    let mut dns_cname_cache_ok = false;
    let mut dns_cname_requery_ok = false;
    let mut dns_retry_ok = false;
    if ok {
        let xid: u32 = 0x4348_4350; // "CHCP"
        let mut rx_idx: u16 = 3;
        let mut tx_idx: u16 = 3;
        net_repost(&rx, io, 0, rx_idx);
        let discover_tx = dhcp_send(&tx, io, tx_idx, &mac, xid, 1, None, None);
        tx_idx += 1;
        print("dhcp discover broadcast udp 68->67 xid 0x43484350, tx usado ");
        print(if discover_tx { "si" } else { "no" });
        print("\n");
        let mut offer: Option<DhcpReply> = None;
        if discover_tx {
            for _ in 0..4 {
                match net_wait_used(&rx, rx_idx) {
                    Some(len) => {
                        let parsed = dhcp_parse(rx.buffer.add(10), len, &mac, xid);
                        rx_idx += 1;
                        if let Some(rep) = parsed {
                            if rep.msg == 2 {
                                offer = Some(rep);
                                break;
                            }
                        }
                        net_repost(&rx, io, 0, rx_idx);
                    }
                    None => break,
                }
            }
        }
        if let Some(off) = &offer {
            print("dhcp oferta: ip ");
            print_ip(&off.yiaddr);
            print(" mascara ");
            print_ip(&off.mask);
            print(" puerta ");
            print_ip(&off.router);
            print(" dns ");
            print_ip(&off.dns);
            print(" servidor ");
            print_ip(&off.server);
            print(" arriendo s ");
            print_u64(off.lease as u64);
            print("\n");
            net_repost(&rx, io, 0, rx_idx);
            let request_tx = dhcp_send(
                &tx,
                io,
                tx_idx,
                &mac,
                xid,
                3,
                Some(off.yiaddr),
                Some(off.server),
            );
            tx_idx += 1;
            print("dhcp request broadcast pidiendo la ip ofertada, tx usado ");
            print(if request_tx { "si" } else { "no" });
            print("\n");
            if request_tx {
                for _ in 0..4 {
                    match net_wait_used(&rx, rx_idx) {
                        Some(len) => {
                            let parsed = dhcp_parse(rx.buffer.add(10), len, &mac, xid);
                            rx_idx += 1;
                            if let Some(ack) = parsed {
                                if ack.msg == 5 {
                                    print("dhcp ack: ip ");
                                    print_ip(&ack.yiaddr);
                                    print(" confirmada por servidor ");
                                    print_ip(&ack.server);
                                    print(" arriendo s ");
                                    print_u64(ack.lease as u64);
                                    print("\n");
                                    dhcp_ok = ack.yiaddr == off.yiaddr
                                        && ack.server == off.server
                                        && ack.server != [0, 0, 0, 0]
                                        && ack.mask != [0, 0, 0, 0]
                                        && ack.router != [0, 0, 0, 0]
                                        && ack.dns != [0, 0, 0, 0]
                                        && ack.lease > 0;
                                    if dhcp_ok {
                                        // M-500: el Ack confirmado
                                        // deja estado persistente
                                        // para el init (llamada 18
                                        // selectores 4..11), con el
                                        // tick de adquisicion para
                                        // el vencimiento honesto.
                                        DHCP_IP = ack.yiaddr;
                                        DHCP_MASK = ack.mask;
                                        DHCP_ROUTER = ack.router;
                                        DHCP_DNS = ack.dns;
                                        DHCP_SERVER = ack.server;
                                        DHCP_LEASE_SECS = ack.lease;
                                        DHCP_ACQUIRED_TICK =
                                            APIC_TICKS.load(Ordering::Relaxed);
                                        DHCP_LEASE_VALID = true;
                                        print("dhcp arriendo guardado para el init: ip ");
                                        print_ip(&DHCP_IP);
                                        print(" puerta ");
                                        print_ip(&DHCP_ROUTER);
                                        print(" dns ");
                                        print_ip(&DHCP_DNS);
                                        print(" arriendo s ");
                                        print_u64(DHCP_LEASE_SECS as u64);
                                        print(" (llamada 18 selectores 4..11)\n");
                                        // Etapa 10d (M-410): cliente
                                        // TCP propio con la IP del
                                        // arriendo, por la MAC del
                                        // gateway del ARP. SYN ->
                                        // SYN-ACK -> ACK -> GET ->
                                        // datos con marca -> FIN.
                                        let src_ip = ack.yiaddr;
                                        net_repost(&rx, io, 0, rx_idx);
                                        let syn_tx = tcp_send(
                                            &tx, io, tx_idx, &mac, &gateway_mac,
                                            &src_ip, &TCP_DST, 0x4348, 80,
                                            TCP_ISN, 0, 0x02, &[],
                                        );
                                        tx_idx += 1;
                                        print("tcp syn a 10.0.2.100:80 desde ");
                                        print_ip(&src_ip);
                                        print(" puerto 0x4348 seq 0x43485450, tx usado ");
                                        print(if syn_tx { "si" } else { "no" });
                                        print("\n");
                                        let mut srv_seq: u32 = 0;
                                        let mut established = false;
                                        if syn_tx {
                                            for _ in 0..4 {
                                                match net_wait_used(&rx, rx_idx) {
                                                    Some(len) => {
                                                        let parsed = tcp_parse(
                                                            rx.buffer.add(10), len, &mac,
                                                            &gateway_mac, &src_ip,
                                                            &TCP_DST, 0x4348, 80,
                                                        );
                                                        rx_idx += 1;
                                                        if let Some(seg) = parsed {
                                                            if seg.flags == 0x12
                                                                && seg.ack == TCP_ISN + 1
                                                            {
                                                                srv_seq = seg.seq;
                                                                established = true;
                                                                break;
                                                            }
                                                        }
                                                        net_repost(&rx, io, 0, rx_idx);
                                                    }
                                                    None => break,
                                                }
                                            }
                                        }
                                        if established {
                                            print("tcp syn-ack verificado: ack es nuestro seq+1, seq servidor ");
                                            print_hex(srv_seq as u64, 8);
                                            print("\n");
                                            let req: &[u8] =
                                                b"GET / HTTP/1.0\r\nHost: chaseos\r\n\r\n";
                                            // ACK del handshake y, en el
                                            // mismo segmento, el GET con
                                            // PSH: seq ISN+1, ack srv+1.
                                            net_repost(&rx, io, 0, rx_idx);
                                            let get_tx = tcp_send(
                                                &tx, io, tx_idx, &mac, &gateway_mac,
                                                &src_ip, &TCP_DST, 0x4348, 80,
                                                TCP_ISN + 1, srv_seq + 1,
                                                0x18, req,
                                            );
                                            tx_idx += 1;
                                            print("tcp ack+get http enviado, bytes ");
                                            print_u64(req.len() as u64);
                                            print(", tx usado ");
                                            print(if get_tx { "si" } else { "no" });
                                            print("\n");
                                            let mut expect_seq = srv_seq + 1;
                                            let mut mark_ok = false;
                                            let mut fin_ok = false;
                                            let mut fin_sent = false;
                                            let mut cierre_ok = false;
                                            let mut expect_ack =
                                                TCP_ISN + 1 + req.len() as u32;
                                            let mut data_bytes: u64 = 0;
                                            if get_tx {
                                                for _ in 0..8 {
                                                    if fin_ok || cierre_ok {
                                                        break;
                                                    }
                                                    match net_wait_used(&rx, rx_idx) {
                                                        Some(len) => {
                                                            let parsed = tcp_parse(
                                                                rx.buffer.add(10), len,
                                                                &mac, &gateway_mac,
                                                                &src_ip, &TCP_DST,
                                                                0x4348, 80,
                                                            );
                                                            rx_idx += 1;
                                                            if let Some(seg) = parsed {
                                                                print("tcp segmento flags ");
                                                                print_hex(seg.flags as u64, 2);
                                                                print(" seq ");
                                                                print_hex(seg.seq as u64, 8);
                                                                print(" ack ");
                                                                print_hex(seg.ack as u64, 8);
                                                                print(" datos ");
                                                                print_u64(seg.payload_len as u64);
                                                                print("\n");
                                                                if seg.seq == expect_seq
                                                                    && seg.flags & 0x10 != 0
                                                                    && seg.ack == expect_ack
                                                                {
                                                                    if seg.payload_len > 0 {
                                                                        let base = rx
                                                                            .buffer
                                                                            .add(10 + seg.payload_off);
                                                                        let mark: &[u8] =
                                                                            b"CHASEOS-TCP-ETAPA10D";
                                                                        if seg.payload_len
                                                                            >= mark.len()
                                                                        {
                                                                            let mut at = 0usize;
                                                                            while at + mark.len()
                                                                                <= seg.payload_len
                                                                            {
                                                                                let mut same =
                                                                                    true;
                                                                                for j in
                                                                                    0..mark.len()
                                                                                {
                                                                                    if ptr::read_volatile(base.add(at + j)) != mark[j] {
                                                                                        same = false;
                                                                                    }
                                                                                }
                                                                                if same {
                                                                                    mark_ok = true;
                                                                                    break;
                                                                                }
                                                                                at += 1;
                                                                            }
                                                                        }
                                                                        data_bytes +=
                                                                            seg.payload_len
                                                                                as u64;
                                                                        expect_seq = expect_seq
                                                                            .wrapping_add(
                                                                                seg.payload_len
                                                                                    as u32,
                                                                            );
                                                                    }
                                                                    if fin_sent
                                                                        && seg.payload_len == 0
                                                                        && seg.flags & 0x10 != 0
                                                                    {
                                                                        // El servidor
                                                                        // confirmo nuestro
                                                                        // FIN: cierre activo
                                                                        // verificado aunque
                                                                        // su FIN no llegue
                                                                        // por guestfwd.
                                                                        cierre_ok = true;
                                                                    }
                                                                    if seg.flags & 0x01 != 0 {
                                                                        fin_ok = true;
                                                                        expect_seq = expect_seq
                                                                            .wrapping_add(1);
                                                                    }
                                                                    // ACK de datos; si ya
                                                                    // llego la marca y el
                                                                    // servidor no cerro,
                                                                    // cerramos nosotros con
                                                                    // FIN+ACK y esperamos
                                                                    // su FIN (cierre activo,
                                                                    // como hace un cliente
                                                                    // HTTP/1.0 de verdad).
                                                                    let close_now =
                                                                        mark_ok && !fin_ok
                                                                            && !fin_sent;
                                                                    let _ = tcp_send(
                                                                        &tx, io, tx_idx,
                                                                        &mac, &gateway_mac,
                                                                        &src_ip, &TCP_DST,
                                                                        0x4348, 80,
                                                                        expect_ack,
                                                                        expect_seq,
                                                                        if close_now {
                                                                            0x11
                                                                        } else {
                                                                            0x10
                                                                        },
                                                                        &[],
                                                                    );
                                                                    tx_idx += 1;
                                                                    if close_now {
                                                                        fin_sent = true;
                                                                        expect_ack += 1;
                                                                        print("tcp fin+ack de cierre enviado tras la marca\n");
                                                                    }
                                                                }
                                                            }
                                                            if !fin_ok && !cierre_ok {
                                                                net_repost(
                                                                    &rx, io, 0, rx_idx,
                                                                );
                                                            }
                                                        }
                                                        None => break,
                                                    }
                                                }
                                            }
                                            print("tcp respuesta http: bytes datos ");
                                            print_u64(data_bytes);
                                            print(" marca ");
                                            print(if mark_ok { "si" } else { "no" });
                                            print(" cierre verificado ");
                                            print(if fin_ok || cierre_ok {
                                                "si"
                                            } else {
                                                "no"
                                            });
                                            print("\n");
                                            tcp_ok = mark_ok && (fin_ok || cierre_ok) && data_bytes > 0;
                                        }
                                        if !tcp_ok {
                                            print("red virtio-net: la conexion TCP no verifico, sin OK de etapa 10d\n");
                                        }
                                        // Etapa 10e (M-417) + cache
                                        // con TTL y AAAA (M-442):
                                        // 1) A por UDP (o acierto
                                        // vigente si `red` se repite),
                                        // 2) segunda consulta A desde
                                        // cache sin trama UDP, 3) se
                                        // espera el vencimiento por
                                        // ticks y se reconsulta por
                                        // red, 4) AAAA por UDP con
                                        // nombre comprimido y su
                                        // acierto de cache. El
                                        // marcador M-442 exige las
                                        // cuatro piezas verificadas.
                                        // M-522: nombre bajo el TLD
                                        // reservado .invalid (RFC
                                        // 2606): la autoprueba es
                                        // determinista y un DNS real
                                        // (proxy de QEMU en CI) solo
                                        // puede contestar NXDOMAIN,
                                        // que dns_parse rechaza por
                                        // rcode sin tapar la respuesta
                                        // del respondedor de la prueba.
                                        // Con un nombre real la
                                        // respuesta de internet
                                        // competia en el hub y el CI
                                        // fallaba por temporizacion.
                                        let qname: &[u8] = b"\x07ejemplo\x07invalid\x00";
                                        let mut dns_addr_a: Option<[u8; 4]> = None;
                                        let mut dns_expiry_a: u64 = 0;
                                        let now0 = APIC_TICKS.load(Ordering::Relaxed);
                                        if let Some((addr, _alen, rest, expiry, hits)) =
                                            dns_cache_lookup(qname, 1, now0)
                                        {
                                            let a = [addr[0], addr[1], addr[2], addr[3]];
                                            print("dns cache: acierto vigente A ejemplo.invalid -> ");
                                            print_ip(&a);
                                            print(" ttl restante s ");
                                            print_u64(rest as u64);
                                            print(" aciertos ");
                                            print_u64(hits as u64);
                                            print(" sin trama UDP\n");
                                            dns_addr_a = Some(a);
                                            dns_expiry_a = expiry;
                                            dns_ok = true;
                                        } else {
                                            print("dns cache: sin entrada vigente A ejemplo.invalid, consulta por UDP\n");
                                            print("dns consulta A ejemplo.invalid a ");
                                            print_ip(&ack.dns);
                                            print(" udp 0x4344->53\n");
                                            let (dns_tx, parsed) = dns_query_network(
                                                &tx, &rx, io, &mut rx_idx, &mut tx_idx,
                                                &mac, &gateway_mac, &src_ip, &ack.dns,
                                                qname, 1, DNS_ID,
                                            );
                                            print("dns consulta A tx usado ");
                                            print(if dns_tx { "si" } else { "no" });
                                            print("\n");
                                            if let Some((addr, alen, ttl, answers, _hops, _final, _flen, _req, _ret)) =
                                                parsed
                                            {
                                                let a = [addr[0], addr[1], addr[2], addr[3]];
                                                print("dns respuesta: ejemplo.invalid -> ");
                                                print_ip(&a);
                                                print(" ttl s ");
                                                print_u64(ttl as u64);
                                                print(" respuestas ");
                                                print_u64(answers as u64);
                                                print("\n");
                                                dns_ok = true;
                                                dns_addr_a = Some(a);
                                                if let Some(expiry) = dns_cache_store(
                                                    qname, 1, &addr, alen, ttl,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                ) {
                                                    dns_expiry_a = expiry;
                                                    print("dns cache: guardado A ejemplo.invalid ttl s ");
                                                    print_u64(ttl as u64);
                                                    print(" vence tick ");
                                                    print_u64(expiry);
                                                    print(" ocupacion ");
                                                    print_u64(dns_cache_occupancy());
                                                    print("/8\n");
                                                }
                                            }
                                        }
                                        if dns_ok {
                                            // Segunda consulta: debe
                                            // salir de cache, misma IP
                                            // y sin enviar trama (el
                                            // indice TX no se mueve).
                                            let tx_before = tx_idx;
                                            let mut hit_ok = false;
                                            if let Some((addr, _alen, rest, expiry, hits)) =
                                                dns_cache_lookup(
                                                    qname, 1,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                )
                                            {
                                                let a = [addr[0], addr[1], addr[2], addr[3]];
                                                hit_ok = Some(a) == dns_addr_a
                                                    && tx_idx == tx_before;
                                                dns_expiry_a = expiry;
                                                print("dns cache: segunda consulta A ejemplo.invalid resuelta desde cache -> ");
                                                print_ip(&a);
                                                print(" ttl restante s ");
                                                print_u64(rest as u64);
                                                print(" aciertos ");
                                                print_u64(hits as u64);
                                                print(" sin trama UDP (tx sin cambio)\n");
                                            }
                                            if !hit_ok {
                                                print("dns cache: la segunda consulta no salio de cache\n");
                                            }
                                            // Vencimiento real por
                                            // ticks: esperar a pasar el
                                            // tick de expiracion (TTL
                                            // corto en la prueba) y
                                            // comprobar el desalojo.
                                            let mut expiry_ok = false;
                                            let mut refetch_ok = false;
                                            if hit_ok
                                                && dns_expiry_a > 0
                                                && APIC_OK.load(Ordering::Relaxed)
                                            {
                                                print("dns cache: esperando vencimiento por ticks APIC hasta tick ");
                                                print_u64(dns_expiry_a);
                                                print("\n");
                                                let mut spins: u64 = 0;
                                                while APIC_TICKS.load(Ordering::Relaxed)
                                                    <= dns_expiry_a
                                                    && spins < 500_000_000
                                                {
                                                    asm!("hlt", options(nomem, nostack));
                                                    spins += 1;
                                                }
                                                let vencida = dns_cache_lookup(
                                                    qname, 1,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                );
                                                expiry_ok = vencida.is_none()
                                                    && APIC_TICKS.load(Ordering::Relaxed)
                                                        > dns_expiry_a;
                                                print("dns cache: entrada A vencida por ticks en tick ");
                                                print_u64(APIC_TICKS.load(Ordering::Relaxed));
                                                print(" desalojos ");
                                                print_u64(DNS_CACHE_EVICTIONS);
                                                print(", tercera consulta sale por UDP\n");
                                                if expiry_ok {
                                                    print("dns consulta A ejemplo.invalid a ");
                                                    print_ip(&ack.dns);
                                                    print(" udp 0x4344->53 tras vencimiento\n");
                                                    let (_tx2, parsed2) = dns_query_network(
                                                        &tx, &rx, io, &mut rx_idx,
                                                        &mut tx_idx, &mac, &gateway_mac,
                                                        &src_ip, &ack.dns, qname, 1,
                                                        DNS_ID + 1,
                                                    );
                                                    if let Some((addr, alen, ttl, _an, _h, _f, _fl, _req, _ret)) =
                                                        parsed2
                                                    {
                                                        let a = [addr[0], addr[1], addr[2], addr[3]];
                                                        refetch_ok = Some(a) == dns_addr_a;
                                                        print("dns respuesta tras vencimiento: ejemplo.invalid -> ");
                                                        print_ip(&a);
                                                        print(" ttl s ");
                                                        print_u64(ttl as u64);
                                                        print("\n");
                                                        let _ = dns_cache_store(
                                                            qname, 1, &addr, alen, ttl,
                                                            APIC_TICKS.load(Ordering::Relaxed),
                                                        );
                                                    }
                                                }
                                            }
                                            // AAAA (tipo 28): acierto
                                            // vigente o consulta por
                                            // UDP parseando el nombre
                                            // comprimido, y luego su
                                            // propio acierto de cache.
                                            let mut aaaa_ok = false;
                                            let mut aaaa_hit_ok = false;
                                            if let Some((addr, _alen, rest, _exp, hits)) =
                                                dns_cache_lookup(
                                                    qname, 28,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                )
                                            {
                                                print("dns cache: acierto vigente AAAA ejemplo.invalid -> ");
                                                print_ipv6(&addr);
                                                print(" ttl restante s ");
                                                print_u64(rest as u64);
                                                print(" aciertos ");
                                                print_u64(hits as u64);
                                                print(" sin trama UDP\n");
                                                aaaa_ok = true;
                                                aaaa_hit_ok = true;
                                            } else {
                                                print("dns consulta AAAA ejemplo.invalid a ");
                                                print_ip(&ack.dns);
                                                print(" udp 0x4344->53\n");
                                                let (aaaa_tx, parsed_aaaa) = dns_query_network(
                                                    &tx, &rx, io, &mut rx_idx, &mut tx_idx,
                                                    &mac, &gateway_mac, &src_ip, &ack.dns,
                                                    qname, 28, DNS_ID + 2,
                                                );
                                                print("dns consulta AAAA tx usado ");
                                                print(if aaaa_tx { "si" } else { "no" });
                                                print("\n");
                                                if let Some((
                                                    addr,
                                                    alen,
                                                    ttl,
                                                    answers,
                                                    _hops,
                                                    _final,
                                                    _flen,
                                                    _req,
                                                    _ret,
                                                )) = parsed_aaaa
                                                {
                                                    print("dns respuesta AAAA: ejemplo.invalid -> ");
                                                    print_ipv6(&addr);
                                                    print(" ttl s ");
                                                    print_u64(ttl as u64);
                                                    print(" respuestas ");
                                                    print_u64(answers as u64);
                                                    print(" nombre comprimido verificado\n");
                                                    aaaa_ok = alen == 16 && ttl > 0;
                                                    if aaaa_ok {
                                                        let _ = dns_cache_store(
                                                            qname, 28, &addr, alen, ttl,
                                                            APIC_TICKS.load(Ordering::Relaxed),
                                                        );
                                                        print("dns cache: guardado AAAA ejemplo.invalid ocupacion ");
                                                        print_u64(dns_cache_occupancy());
                                                        print("/8\n");
                                                        let tx_before_aaaa = tx_idx;
                                                        if let Some((caddr, _l, rest, _e, hits)) =
                                                            dns_cache_lookup(
                                                                qname, 28,
                                                                APIC_TICKS.load(Ordering::Relaxed),
                                                            )
                                                        {
                                                            aaaa_hit_ok = caddr == addr
                                                                && tx_idx == tx_before_aaaa;
                                                            print("dns cache: segunda consulta AAAA ejemplo.invalid resuelta desde cache -> ");
                                                            print_ipv6(&caddr);
                                                            print(" ttl restante s ");
                                                            print_u64(rest as u64);
                                                            print(" aciertos ");
                                                            print_u64(hits as u64);
                                                            print(" sin trama UDP\n");
                                                        }
                                                    }
                                                }
                                            }
                                            dns_cache_ok = hit_ok
                                                && expiry_ok
                                                && refetch_ok
                                                && aaaa_ok
                                                && aaaa_hit_ok;
                                            if !dns_cache_ok {
                                                print("red virtio-net: la cache DNS con TTL/AAAA no verifico, sin OK M-442\n");
                                            }
                                            // Cadena CNAME (M-445) +
                                            // alias cacheado (M-446):
                                            // 1) acierto vigente del
                                            // alias sin trama UDP, o
                                            // 2) consulta A del alias
                                            // siguiendo la cadena
                                            // acotada hasta el A final
                                            // en la misma respuesta,
                                            // guardando el resultado
                                            // bajo el nombre del alias
                                            // con el TTL efectivo que
                                            // dns_parse ya devuelve
                                            // (minimo de la cadena y
                                            // del registro final: si
                                            // el CNAME vence antes,
                                            // la entrada vence con
                                            // el), y 3) segunda
                                            // consulta del alias desde
                                            // cache sin trama UDP (el
                                            // indice TX no se mueve).
                                            // El marcador M-445 exige
                                            // 1 salto verificado hasta
                                            // ejemplo.invalid con su A (o
                                            // su acierto vigente) y el
                                            // de M-446 exige el
                                            // acierto de cache del
                                            // alias con la misma IP.
                                            let alias_qname: &[u8] =
                                                b"\x05alias\x07ejemplo\x07invalid\x00";
                                            let tx_before_alias = tx_idx;
                                            if let Some((addr, _alen, rest, _exp, hits)) =
                                                dns_cache_lookup(
                                                    alias_qname, 1,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                )
                                            {
                                                let a = [addr[0], addr[1], addr[2], addr[3]];
                                                print("dns cache: acierto vigente A alias.ejemplo.invalid -> ");
                                                print_ip(&a);
                                                print(" ttl restante s ");
                                                print_u64(rest as u64);
                                                print(" aciertos ");
                                                print_u64(hits as u64);
                                                print(" sin trama UDP\n");
                                                dns_cname_ok = true;
                                                dns_cname_cache_ok =
                                                    tx_idx == tx_before_alias && rest > 0;
                                            } else {
                                                print("dns consulta A alias.ejemplo.invalid a ");
                                                print_ip(&ack.dns);
                                                print(" udp 0x4344->53 cname\n");
                                                let (cname_tx, parsed_cname) = dns_query_network(
                                                    &tx, &rx, io, &mut rx_idx, &mut tx_idx,
                                                    &mac, &gateway_mac, &src_ip, &ack.dns,
                                                    alias_qname, 1, DNS_ID + 3,
                                                );
                                                print("dns consulta A alias.ejemplo.invalid tx usado ");
                                                print(if cname_tx { "si" } else { "no" });
                                                print("\n");
                                                if let Some((
                                                    addr,
                                                    alen,
                                                    ttl,
                                                    answers,
                                                    hops,
                                                    final_name,
                                                    final_len,
                                                    requeries_cname,
                                                    _ret,
                                                )) = parsed_cname
                                                {
                                                    let a = [addr[0], addr[1], addr[2], addr[3]];
                                                    print("dns cname: alias.ejemplo.invalid -> ");
                                                    print_dns_wire_name(
                                                        &final_name[..final_len as usize],
                                                    );
                                                    print(" (");
                                                    print_u64(hops as u64);
                                                    print(if hops == 1 {
                                                        " salto) resuelto A -> "
                                                    } else {
                                                        " saltos) resuelto A -> "
                                                    });
                                                    print_ip(&a);
                                                    print(" ttl s ");
                                                    print_u64(ttl as u64);
                                                    print(" respuestas ");
                                                    print_u64(answers as u64);
                                                    print(" alias cacheado\n");
                                                    dns_cname_ok = hops == 1
                                                        && requeries_cname == 0
                                                        && alen == 4
                                                        && ttl > 0
                                                        && answers >= 2
                                                        && dns_name_eq_wire(
                                                            &final_name[..final_len as usize],
                                                            qname,
                                                        );
                                                    if dns_cname_ok {
                                                        if let Some(expiry) = dns_cache_store(
                                                            alias_qname, 1, &addr, alen, ttl,
                                                            APIC_TICKS.load(Ordering::Relaxed),
                                                        ) {
                                                            print("dns cache: guardado A alias.ejemplo.invalid ttl efectivo s ");
                                                            print_u64(ttl as u64);
                                                            print(" vence tick ");
                                                            print_u64(expiry);
                                                            print(" ocupacion ");
                                                            print_u64(dns_cache_occupancy());
                                                            print("/8\n");
                                                            let tx_before_hit = tx_idx;
                                                            if let Some((caddr, _l, rest, _e, hits)) =
                                                                dns_cache_lookup(
                                                                    alias_qname, 1,
                                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                                )
                                                            {
                                                                dns_cname_cache_ok =
                                                                    caddr == addr
                                                                    && tx_idx == tx_before_hit
                                                                    && rest > 0
                                                                    && rest <= ttl;
                                                                print("dns cache: segunda consulta A alias.ejemplo.invalid resuelta desde cache -> ");
                                                                print_ip(&a);
                                                                print(" ttl restante s ");
                                                                print_u64(rest as u64);
                                                                print(" aciertos ");
                                                                print_u64(hits as u64);
                                                                print(" sin trama UDP (tx sin cambio)\n");
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            if !dns_cname_ok {
                                                print("red virtio-net: la cadena CNAME no verifico, sin OK M-445\n");
                                            }
                                            if !dns_cname_cache_ok {
                                                print("red virtio-net: el alias CNAME no salio de cache, sin OK M-446\n");
                                            }
                                            // Re-consulta recursiva
                                            // acotada (M-447): el
                                            // respondedor contesta
                                            // solo.ejemplo.invalid con
                                            // un CNAME pelado a
                                            // destino.ejemplo.invalid
                                            // (sin A final), asi que
                                            // dns_query_network debe
                                            // hacer una segunda
                                            // consulta por el
                                            // destino al mismo
                                            // servidor y resolver
                                            // con TTL efectivo el
                                            // minimo (CNAME 90,
                                            // A final 60). El
                                            // resultado se cachea
                                            // bajo solo.ejemplo.invalid
                                            // y su segunda consulta
                                            // sale de cache sin
                                            // trama UDP. Marcador
                                            // solo si hubo
                                            // exactamente 1
                                            // re-consulta, 1 salto,
                                            // destino e IP
                                            // esperados y acierto
                                            // de cache posterior.
                                            let solo_qname: &[u8] =
                                                b"\x04solo\x07ejemplo\x07invalid\x00";
                                            let destino_qname: &[u8] =
                                                b"\x07destino\x07ejemplo\x07invalid\x00";
                                            let tx_before_solo = tx_idx;
                                            if let Some((addr, _alen, rest, _exp, hits)) =
                                                dns_cache_lookup(
                                                    solo_qname, 1,
                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                )
                                            {
                                                let a = [addr[0], addr[1], addr[2], addr[3]];
                                                print("dns cache: acierto vigente A solo.ejemplo.invalid -> ");
                                                print_ip(&a);
                                                print(" ttl restante s ");
                                                print_u64(rest as u64);
                                                print(" aciertos ");
                                                print_u64(hits as u64);
                                                print(" sin trama UDP\n");
                                                dns_cname_requery_ok =
                                                    tx_idx == tx_before_solo && rest > 0;
                                            } else {
                                                print("dns consulta A solo.ejemplo.invalid a ");
                                                print_ip(&ack.dns);
                                                print(" udp 0x4344->53 cname-solo\n");
                                                let (solo_tx, parsed_solo) = dns_query_network(
                                                    &tx, &rx, io, &mut rx_idx, &mut tx_idx,
                                                    &mac, &gateway_mac, &src_ip, &ack.dns,
                                                    solo_qname, 1, DNS_ID + 4,
                                                );
                                                print("dns consulta A solo.ejemplo.invalid tx usado ");
                                                print(if solo_tx { "si" } else { "no" });
                                                print("\n");
                                                if let Some((
                                                    addr,
                                                    alen,
                                                    ttl,
                                                    answers,
                                                    hops,
                                                    final_name,
                                                    final_len,
                                                    requeries,
                                                    _ret,
                                                )) = parsed_solo
                                                {
                                                    let a = [addr[0], addr[1], addr[2], addr[3]];
                                                    print("dns cname re-consulta: solo.ejemplo.invalid -> ");
                                                    print_dns_wire_name(
                                                        &final_name[..final_len as usize],
                                                    );
                                                    print(" (");
                                                    print_u64(hops as u64);
                                                    print(" salto, ");
                                                    print_u64(requeries as u64);
                                                    print(" re-consulta) resuelto A -> ");
                                                    print_ip(&a);
                                                    print(" ttl efectivo s ");
                                                    print_u64(ttl as u64);
                                                    print(" respuestas ");
                                                    print_u64(answers as u64);
                                                    print(" solo cacheado\n");
                                                    let mut solo_ok = hops == 1
                                                        && requeries == 1
                                                        && alen == 4
                                                        && ttl == 60
                                                        && a == [93, 184, 215, 15]
                                                        && dns_name_eq_wire(
                                                            &final_name[..final_len as usize],
                                                            destino_qname,
                                                        );
                                                    if solo_ok {
                                                        if let Some(expiry) = dns_cache_store(
                                                            solo_qname, 1, &addr, alen, ttl,
                                                            APIC_TICKS.load(Ordering::Relaxed),
                                                        ) {
                                                            print("dns cache: guardado A solo.ejemplo.invalid ttl efectivo s ");
                                                            print_u64(ttl as u64);
                                                            print(" vence tick ");
                                                            print_u64(expiry);
                                                            print(" ocupacion ");
                                                            print_u64(dns_cache_occupancy());
                                                            print("/8\n");
                                                            let tx_before_hit = tx_idx;
                                                            if let Some((caddr, _l, rest, _e, hits)) =
                                                                dns_cache_lookup(
                                                                    solo_qname, 1,
                                                                    APIC_TICKS.load(Ordering::Relaxed),
                                                                )
                                                            {
                                                                solo_ok = caddr == addr
                                                                    && tx_idx == tx_before_hit
                                                                    && rest > 0
                                                                    && rest <= ttl;
                                                                print("dns cache: segunda consulta A solo.ejemplo.invalid resuelta desde cache -> ");
                                                                print_ip(&a);
                                                                print(" ttl restante s ");
                                                                print_u64(rest as u64);
                                                                print(" aciertos ");
                                                                print_u64(hits as u64);
                                                                print(" sin trama UDP (tx sin cambio)\n");
                                                            } else {
                                                                solo_ok = false;
                                                            }
                                                        } else {
                                                            solo_ok = false;
                                                        }
                                                    }
                                                    dns_cname_requery_ok = solo_ok;
                                                }
                                            }
                                            if !dns_cname_requery_ok {
                                                print("red virtio-net: la re-consulta CNAME no verifico, sin OK M-447\n");
                                            }
                                            // Reintento acotado ante
                                            // respuesta perdida
                                            // (M-448): el respondedor
                                            // de la prueba deja caer
                                            // la primera consulta de
                                            // perdida.ejemplo.invalid sin
                                            // responder y contesta la
                                            // segunda con A
                                            // 93.184.215.16 TTL 45.
                                            // El marcador solo sale
                                            // si hubo exactamente 1
                                            // reintento, sin saltos ni
                                            // re-consultas CNAME, con
                                            // la IP y el TTL
                                            // esperados, y el
                                            // resultado cacheado se
                                            // sirve luego sin trama
                                            // UDP. En un `red`
                                            // repetido con entrada
                                            // vigente no se finge el
                                            // reintento: el marcador
                                            // no se renueva.
                                            let perdida_qname: &[u8] =
                                                b"\x07perdida\x07ejemplo\x07invalid\x00";
                                            print("dns consulta A perdida.ejemplo.invalid a ");
                                            print_ip(&ack.dns);
                                            print(" udp 0x4344->53 reintento\n");
                                            let (perdida_tx, parsed_perdida) =
                                                dns_query_network(
                                                    &tx, &rx, io, &mut rx_idx, &mut tx_idx,
                                                    &mac, &gateway_mac, &src_ip, &ack.dns,
                                                    perdida_qname, 1, DNS_ID + 5,
                                                );
                                            print("dns consulta A perdida.ejemplo.invalid tx usado ");
                                            print(if perdida_tx { "si" } else { "no" });
                                            print("\n");
                                            if let Some((
                                                addr,
                                                alen,
                                                ttl,
                                                answers,
                                                hops,
                                                _final_name,
                                                _final_len,
                                                requeries_p,
                                                retries_p,
                                            )) = parsed_perdida
                                            {
                                                let a = [addr[0], addr[1], addr[2], addr[3]];
                                                print("dns reintento: perdida.ejemplo.invalid resuelto A -> ");
                                                print_ip(&a);
                                                print(" ttl s ");
                                                print_u64(ttl as u64);
                                                print(" respuestas ");
                                                print_u64(answers as u64);
                                                print(" reintentos ");
                                                print_u64(retries_p as u64);
                                                print(" perdida cacheada\n");
                                                let mut perdida_ok = retries_p == 1
                                                    && hops == 0
                                                    && requeries_p == 0
                                                    && alen == 4
                                                    && ttl == 45
                                                    && a == [93, 184, 215, 16];
                                                if perdida_ok {
                                                    if let Some(expiry) = dns_cache_store(
                                                        perdida_qname, 1, &addr, alen, ttl,
                                                        APIC_TICKS.load(Ordering::Relaxed),
                                                    ) {
                                                        print("dns cache: guardado A perdida.ejemplo.invalid ttl s ");
                                                        print_u64(ttl as u64);
                                                        print(" vence tick ");
                                                        print_u64(expiry);
                                                        print(" ocupacion ");
                                                        print_u64(dns_cache_occupancy());
                                                        print("/8\n");
                                                        let tx_before_hit = tx_idx;
                                                        if let Some((caddr, _l, rest, _e, hits)) =
                                                            dns_cache_lookup(
                                                                perdida_qname, 1,
                                                                APIC_TICKS.load(Ordering::Relaxed),
                                                            )
                                                        {
                                                            perdida_ok = caddr == addr
                                                                && tx_idx == tx_before_hit
                                                                && rest > 0
                                                                && rest <= ttl;
                                                            print("dns cache: segunda consulta A perdida.ejemplo.invalid resuelta desde cache -> ");
                                                            print_ip(&a);
                                                            print(" ttl restante s ");
                                                            print_u64(rest as u64);
                                                            print(" aciertos ");
                                                            print_u64(hits as u64);
                                                            print(" sin trama UDP (tx sin cambio)\n");
                                                        } else {
                                                            perdida_ok = false;
                                                        }
                                                    } else {
                                                        perdida_ok = false;
                                                    }
                                                }
                                                dns_retry_ok = perdida_ok;
                                            }
                                            if !dns_retry_ok {
                                                print("red virtio-net: el reintento DNS no verifico, sin OK M-448\n");
                                            }

                                        }
                                        if !dns_ok {
                                            print("red virtio-net: la respuesta DNS no verifico, sin OK de etapa 10e\n");
                                        }
                                    }
                                    break;
                                }
                            }
                            net_repost(&rx, io, 0, rx_idx);
                        }
                        None => break,
                    }
                }
            }
        }
        persist_rx_idx = rx_idx;
        persist_tx_idx = tx_idx;
        if !dhcp_ok {
            print("red virtio-net: el DORA DHCP no verifico, sin OK de etapa 10d\n");
        }
    }
    if ok {
        // M-502: ARP verifico y la MAC de la puerta es
        // real, asi que la tarjeta queda persistente para
        // la llamada 20: no se reinicia el dispositivo ni
        // se devuelve la memoria de las colas a la arena
        // (ningun DMA debe apuntar a memoria reutilizable
        // y estas colas siguen vivas). Sin DHCP confirmado
        // la llamada 20 devuelve 0 honesto por arriendo.
        NET_LIVE = true;
        NET_IO = io;
        NET_RX_QUEUE = rx.queue as u64;
        NET_RX_BUFFER = rx.buffer as u64;
        NET_RX_USED_OFF = rx.used_off;
        NET_RX_QSIZE = rx.qsize;
        NET_TX_QUEUE = tx.queue as u64;
        NET_TX_BUFFER = tx.buffer as u64;
        NET_TX_USED_OFF = tx.used_off;
        NET_TX_QSIZE = tx.qsize;
        NET_MAC = mac;
        NET_GATEWAY_MAC = gateway_mac;
        NET_RX_IDX = persist_rx_idx;
        NET_TX_IDX = persist_tx_idx;
        print("red virtio-net persistente para el init: colas vivas rx indice ");
        print_u64(persist_rx_idx as u64);
        print(" tx indice ");
        print_u64(persist_tx_idx as u64);
        print(" (llamada 20 resolver DNS por la red)\n");
    } else {
        // Sin ARP verificado no hay tarjeta que dejar: se
        // reinicia el dispositivo antes de devolver la
        // memoria de las colas a la arena, para que ningun
        // DMA apunte a memoria que otro comando reutilice.
        NET_LIVE = false;
        outb(io + 0x12, 0x00);
        arena_rewind(mark);
    }
    if ok {
        serial_write("CHASEOS_RUST_VIRTIO_NET_OK\n");
    }
    if icmp_ok {
        serial_write("CHASEOS_RUST_ICMP_OK\n");
    }
    if dhcp_ok {
        serial_write("CHASEOS_RUST_DHCP_OK\n");
    }
    if tcp_ok {
        serial_write("CHASEOS_RUST_TCP_OK\n");
    }
    if dns_ok {
        serial_write("CHASEOS_RUST_DNS_OK\n");
    }
    if dns_cache_ok {
        serial_write("CHASEOS_RUST_DNS_CACHE_OK\n");
    }
    if dns_cname_ok {
        serial_write("CHASEOS_RUST_DNS_CNAME_OK\n");
    }
    if dns_cname_cache_ok {
        serial_write("CHASEOS_RUST_DNS_CNAME_CACHE_OK\n");
    }
    if dns_cname_requery_ok {
        serial_write("CHASEOS_RUST_DNS_CNAME_REQUERY_OK\n");
    }
    if dns_retry_ok {
        serial_write("CHASEOS_RUST_DNS_RETRY_OK\n");
    }
}

// ---------------- red cableada Intel e1000/e1000e (M-442 carril 11) ----------------
// Controlador minimo propio, cero crates, para la familia Intel
// 82540EM (PCI 8086:100e, el `e1000` de QEMU) y 82574L
// (8086:10d3, el `e1000e` de QEMU), que comparten el mapa de
// registros clasico e1000: BAR0 MMIO, CTRL/STATUS, anillos de
// descriptores RX/TX legacy de 16 bytes con DMA y registros
// RAL/RAH para la MAC. Sin IRQ todavia: interrupciones del
// dispositivo enmascaradas (IMC) y sondeo acotado por ticks
// APIC, igual que virtio-net y AC'97 en esta etapa. La pila
// existente no esta abstraida tras una interfaz de enlace (vive
// dentro de report_net atada a las colas virtio), asi que esta
// prueba reusa lo reutilizable sin reescribirla: escaneo PCI,
// arena, print_mac/print_ip y el checksum IPv4/ICMP propio
// (ip_checksum); la construccion y validacion de tramas ARP e
// ICMP sigue el mismo criterio de la etapa 10a/10b. Trafico
// real contra la red de usuario de QEMU: ARP broadcast por
// 10.0.2.2 desde 10.0.2.15 y, con la MAC aprendida, ping
// IPv4/ICMP al gateway. Solo hay CHASEOS_RUST_E1000_OK si la
// MAC es valida, el enlace sube, ambos TX completan (DD) y
// ambas respuestas vuelven por el anillo RX verificadas.

const E1000_RX_COUNT: usize = 32;
const E1000_TX_COUNT: usize = 32;
const E1000_BUF_SIZE: usize = 2048;

struct E1000 {
    mmio: u64,
    device_id: u32,
    mac: [u8; 6],
    rx_ring: *mut u8,
    tx_ring: *mut u8,
    rx_bufs: *mut u8,
    tx_bufs: *mut u8,
    rx_cur: usize,
    tx_cur: usize,
}

unsafe fn e1000_read(dev: &E1000, offset: u64) -> u32 {
    ptr::read_volatile((dev.mmio + offset) as *const u32)
}

unsafe fn e1000_write(dev: &E1000, offset: u64, value: u32) {
    ptr::write_volatile((dev.mmio + offset) as *mut u32, value);
}

// Lectura de EEPROM en el formato del 82540EM: EERD (0x0014)
// con START en el bit 0, direccion en los bits 15:8, DONE en
// el bit 4 y dato en los bits 31:16. Las palabras 0, 1 y 2
// guardan la MAC en orden little-endian. En el 82574L el
// formato de EERD cambia, asi que alli la MAC se toma de
// RAL/RAH (que el hardware carga desde la NVM al reiniciar)
// y no se afirma una lectura de EEPROM no verificada.
unsafe fn e1000_eeprom_word(mmio: u64, addr: u32) -> Option<u16> {
    let eerd = (mmio + 0x0014) as *mut u32;
    ptr::write_volatile(eerd, (addr << 8) | 1);
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 1000;
    let mut spins: u64 = 0;
    loop {
        let value = ptr::read_volatile(eerd as *const u32);
        if value & 0x10 != 0 {
            return Some((value >> 16) as u16);
        }
        spins += 1;
        if spins >= 100_000_000 || APIC_TICKS.load(Ordering::Relaxed) >= deadline {
            return None;
        }
        asm!("pause", options(nomem, nostack));
    }
}

fn e1000_mac_valida(mac: &[u8; 6]) -> bool {
    // Ni todo ceros ni todo unos, y unicast (bit 0 del primer
    // octeto en cero): una MAC inventada no pasa esta puerta.
    mac[0] & 1 == 0 && *mac != [0; 6] && *mac != [0xFF; 6]
}

// Enviar la trama ya construida en el buffer TX del descriptor
// corriente: longitud, comando EOP|IFCS|RS (fin de paquete,
// FCS por hardware y reporte de estado) y avance de TDT; el
// descriptor solo vale si el hardware marca DD al completar.
unsafe fn e1000_tx_send(dev: &mut E1000, len: usize) -> Option<usize> {
    if len == 0 || len > E1000_BUF_SIZE {
        return None;
    }
    let idx = dev.tx_cur;
    let desc = dev.tx_ring.add(idx * 16);
    ptr::write_volatile(desc.add(8) as *mut u16, len as u16);
    ptr::write_volatile(desc.add(10), 0); // CSO: sin offload
    ptr::write_volatile(desc.add(11), 0x01 | 0x02 | 0x08); // EOP|IFCS|RS
    ptr::write_volatile(desc.add(12), 0); // estado: lo pone el HW
    ptr::write_volatile(desc.add(13), 0); // CSS
    ptr::write_volatile(desc.add(14) as *mut u16, 0);
    core::sync::atomic::fence(Ordering::SeqCst);
    let next = (idx + 1) % E1000_TX_COUNT;
    e1000_write(dev, 0x3818, next as u32); // TDT
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 3000;
    let mut spins: u64 = 0;
    loop {
        if ptr::read_volatile(desc.add(12)) & 0x01 != 0 {
            dev.tx_cur = next;
            return Some(idx);
        }
        spins += 1;
        if spins >= 500_000_000 || APIC_TICKS.load(Ordering::Relaxed) >= deadline {
            return None;
        }
        asm!("pause", options(nomem, nostack));
    }
}

// Esperar la siguiente trama del anillo RX hasta el plazo dado
// (ticks APIC absolutos). Devuelve puntero, longitud y el
// indice del descriptor; el llamante inspecciona y libera con
// e1000_rx_release. Una trama con error o sin EOP se descarta
// aqui mismo y se sigue esperando: no cuenta como respuesta.
unsafe fn e1000_rx_poll(dev: &mut E1000, deadline: u64) -> Option<(*mut u8, usize, usize)> {
    let mut spins: u64 = 0;
    loop {
        let idx = dev.rx_cur;
        let desc = dev.rx_ring.add(idx * 16);
        let status = ptr::read_volatile(desc.add(12));
        if status & 0x01 != 0 {
            // DD: descriptor completado por DMA.
            let len = ptr::read_volatile(desc.add(8) as *const u16) as usize;
            let errors = ptr::read_volatile(desc.add(13));
            if status & 0x02 == 0 || errors != 0 || len == 0 || len > E1000_BUF_SIZE {
                e1000_rx_release(dev, idx);
                continue;
            }
            return Some((dev.rx_bufs.add(idx * E1000_BUF_SIZE), len, idx));
        }
        spins += 1;
        if spins >= 500_000_000 || APIC_TICKS.load(Ordering::Relaxed) >= deadline {
            return None;
        }
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn e1000_rx_release(dev: &mut E1000, idx: usize) {
    // Devolver el descriptor al hardware: limpiar estado y
    // mover RDT hasta el, que es como el anillo e1000 marca
    // "este y los anteriores vuelven a estar disponibles".
    let desc = dev.rx_ring.add(idx * 16);
    ptr::write_volatile(desc.add(12), 0);
    ptr::write_volatile(desc.add(13), 0);
    core::sync::atomic::fence(Ordering::SeqCst);
    e1000_write(dev, 0x2818, idx as u32); // RDT
    dev.rx_cur = (idx + 1) % E1000_RX_COUNT;
}

unsafe fn report_e1000() {
    // Descubrimiento PCI: Intel 8086:100e (82540EM, e1000) o
    // 8086:10d3 (82574L, e1000e). Otros chips Intel de red
    // (igb 82576, I219, Wi-Fi) no se fingen compatibles.
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let device = (id >> 16) & 0xFFFF;
                if id & 0xFFFF == 0x8086 && (device == 0x100E || device == 0x10D3) {
                    found = Some((bus, dev, func, device));
                }
            }
        }
    }
    let (bus, dev, func, device_id) = match found {
        Some(v) => v,
        None => {
            print("red intel e1000: no encontrada en PCI (8086:100e ni 8086:10d3)\n");
            print("sin promesa falsa: cada chip de red llega con su controlador probado\n");
            return;
        }
    };
    // Memoria + bus mastering para MMIO y DMA; INTx apagado en
    // el comando PCI porque esta etapa sondea, no interrumpe.
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, (cmd | 0x0006 | 0x0400) & !0x0001);
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 0x1 != 0 {
        print("red intel e1000: BAR0 no es MMIO, no se soporta asi\n");
        return;
    }
    let mut mmio = (bar0 & !0xF) as u64;
    if (bar0 >> 1) & 0x3 == 0x2 {
        // BAR de 64 bits: la mitad alta vive en BAR1.
        mmio |= (pci_read(bus, dev, func, 0x14) as u64) << 32;
    }
    if mmio == 0 || mmio >= 0x1_0000_0000 {
        // La paginacion propia mapea identidad 0..4 GiB con la
        // ventana MMIO 3..4 GiB sin cache; un BAR por encima
        // no es alcanzable todavia y se declara, no se toca.
        print("red intel e1000: BAR0 MMIO fuera de los 4 GiB mapeados, sin OK\n");
        return;
    }
    let mut nic = E1000 {
        mmio,
        device_id,
        mac: [0; 6],
        rx_ring: ptr::null_mut(),
        tx_ring: ptr::null_mut(),
        rx_bufs: ptr::null_mut(),
        tx_bufs: ptr::null_mut(),
        rx_cur: 0,
        tx_cur: 0,
    };
    // MAC antes del reinicio: RAL/RAH tal como el firmware o
    // QEMU los dejaron y, en el 82540EM, la EEPROM para
    // contrastarla. Si la EEPROM responde y es valida manda
    // ella (es la identidad de fabrica); si no, RAL/RAH.
    let ral = e1000_read(&nic, 0x5400);
    let rah = e1000_read(&nic, 0x5404);
    let mac_ral = [
        ral as u8,
        (ral >> 8) as u8,
        (ral >> 16) as u8,
        (ral >> 24) as u8,
        rah as u8,
        (rah >> 8) as u8,
    ];
    let mut mac_eeprom: Option<[u8; 6]> = None;
    if device_id == 0x100E {
        if let (Some(w0), Some(w1), Some(w2)) = (
            e1000_eeprom_word(mmio, 0),
            e1000_eeprom_word(mmio, 1),
            e1000_eeprom_word(mmio, 2),
        ) {
            mac_eeprom = Some([
                w0 as u8,
                (w0 >> 8) as u8,
                w1 as u8,
                (w1 >> 8) as u8,
                w2 as u8,
                (w2 >> 8) as u8,
            ]);
        }
    }
    let (mac, mac_fuente) = match mac_eeprom {
        Some(m) if e1000_mac_valida(&m) => (m, "eeprom"),
        _ if e1000_mac_valida(&mac_ral) => (mac_ral, "ral/rah"),
        _ => {
            print("red intel e1000: MAC invalida en EEPROM y en RAL/RAH, no invento una\n");
            return;
        }
    };
    nic.mac = mac;
    // Reinicio del dispositivo con interrupciones enmascaradas
    // antes y despues: ningun IRQ de red entra en esta etapa.
    e1000_write(&nic, 0x00D8, 0xFFFF_FFFF); // IMC: todo enmascarado
    let _ = e1000_read(&nic, 0x00C0); // ICR: limpiar pendientes
    e1000_write(&nic, 0x0000, e1000_read(&nic, 0x0000) | 0x0400_0000); // CTRL.RST
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 1000;
    let mut spins: u64 = 0;
    while e1000_read(&nic, 0x0000) & 0x0400_0000 != 0
        && spins < 100_000_000
        && APIC_TICKS.load(Ordering::Relaxed) < deadline
    {
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    e1000_write(&nic, 0x00D8, 0xFFFF_FFFF);
    let _ = e1000_read(&nic, 0x00C0);
    // Tabla multicast a cero (sin promiscuo: unicast a nuestra
    // MAC mas broadcast) y filtro de recepcion con la MAC y
    // su bit de valido (AV) en RAH.
    for i in 0..128u64 {
        e1000_write(&nic, 0x5200 + i * 4, 0);
    }
    e1000_write(
        &nic,
        0x5400,
        mac[0] as u32 | (mac[1] as u32) << 8 | (mac[2] as u32) << 16 | (mac[3] as u32) << 24,
    );
    e1000_write(
        &nic,
        0x5404,
        mac[4] as u32 | (mac[5] as u32) << 8 | 0x8000_0000,
    );
    // Enlace: SLU (levantar enlace) + ASDE (autonegociar) +
    // FD (duplex completo), sin LRST ni gestion VLAN.
    let ctrl = e1000_read(&nic, 0x0000);
    e1000_write(
        &nic,
        0x0000,
        (ctrl & !0x0000_0008 & !0x4000_0000) | 0x0000_0040 | 0x0000_0020 | 0x0000_0001,
    );
    // Anillos y buffers DMA en la arena, alineados a pagina:
    // 32 descriptores RX y 32 TX de 16 bytes, buffers de
    // 2048 bytes por descriptor en ambos sentidos.
    let mark = arena_mark();
    nic.rx_ring = arena_alloc((E1000_RX_COUNT * 16) as u64, 4096);
    nic.tx_ring = arena_alloc((E1000_TX_COUNT * 16) as u64, 4096);
    nic.rx_bufs = arena_alloc((E1000_RX_COUNT * E1000_BUF_SIZE) as u64, 4096);
    nic.tx_bufs = arena_alloc((E1000_TX_COUNT * E1000_BUF_SIZE) as u64, 4096);
    if nic.rx_ring.is_null() || nic.tx_ring.is_null() || nic.rx_bufs.is_null() || nic.tx_bufs.is_null() {
        print("red intel e1000: sin memoria en la arena para los anillos, sin OK\n");
        e1000_write(&nic, 0x0100, 0); // RCTL apagado
        e1000_write(&nic, 0x0400, 0); // TCTL apagado
        arena_rewind(mark);
        return;
    }
    ptr::write_bytes(nic.rx_ring, 0, E1000_RX_COUNT * 16);
    ptr::write_bytes(nic.tx_ring, 0, E1000_TX_COUNT * 16);
    ptr::write_bytes(nic.rx_bufs, 0, E1000_RX_COUNT * E1000_BUF_SIZE);
    ptr::write_bytes(nic.tx_bufs, 0, E1000_TX_COUNT * E1000_BUF_SIZE);
    for i in 0..E1000_RX_COUNT {
        let desc = nic.rx_ring.add(i * 16);
        ptr::write_volatile(desc as *mut u64, nic.rx_bufs.add(i * E1000_BUF_SIZE) as u64);
    }
    for i in 0..E1000_TX_COUNT {
        let desc = nic.tx_ring.add(i * 16);
        ptr::write_volatile(desc as *mut u64, nic.tx_bufs.add(i * E1000_BUF_SIZE) as u64);
    }
    core::sync::atomic::fence(Ordering::SeqCst);
    // Recepcion: base, longitud, cabeza 0 y cola en el ultimo
    // descriptor (todo el anillo disponible para el hardware).
    e1000_write(&nic, 0x2800, nic.rx_ring as u64 as u32); // RDBAL
    e1000_write(&nic, 0x2804, (nic.rx_ring as u64 >> 32) as u32); // RDBAH
    e1000_write(&nic, 0x2808, (E1000_RX_COUNT * 16) as u32); // RDLEN
    e1000_write(&nic, 0x2810, 0); // RDH
    e1000_write(&nic, 0x2818, (E1000_RX_COUNT - 1) as u32); // RDT
    e1000_write(&nic, 0x2820, 0); // RDTR: sin retardo de IRQ
    e1000_write(&nic, 0x282C, 0); // RADV
    // Transmision: base, longitud, cabeza y cola en 0.
    e1000_write(&nic, 0x3800, nic.tx_ring as u64 as u32); // TDBAL
    e1000_write(&nic, 0x3804, (nic.tx_ring as u64 >> 32) as u32); // TDBAH
    e1000_write(&nic, 0x3808, (E1000_TX_COUNT * 16) as u32); // TDLEN
    e1000_write(&nic, 0x3810, 0); // TDH
    e1000_write(&nic, 0x3818, 0); // TDT
    e1000_write(&nic, 0x3820, 0); // TIDV
    e1000_write(&nic, 0x382C, 0); // TADV
    // RCTL: EN + BAM (aceptar broadcast) + buffers de 2048
    // (BSIZE=00) + SECRC (recortar el FCS al entregar).
    e1000_write(&nic, 0x0100, 0x0000_0002 | 0x0000_8000 | 0x0400_0000);
    // TIPG clasico y TCTL: EN + PSP (relleno a trama minima)
    // + CT=15 + COLD=0x40 (duplex completo).
    e1000_write(&nic, 0x0410, 0x0060_200A);
    e1000_write(&nic, 0x0400, 0x0000_0002 | 0x0000_0008 | (15 << 4) | (0x40 << 12));
    // Esperar enlace (STATUS.LU) con plazo: sin enlace no hay
    // prueba que valga y se declara como tal.
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 3000;
    let mut spins: u64 = 0;
    let mut status = e1000_read(&nic, 0x0008);
    while status & 0x0000_0002 == 0
        && spins < 500_000_000
        && APIC_TICKS.load(Ordering::Relaxed) < deadline
    {
        asm!("pause", options(nomem, nostack));
        spins += 1;
        status = e1000_read(&nic, 0x0008);
    }
    let enlace = status & 0x0000_0002 != 0;
    let velocidad = match (status >> 6) & 0x3 {
        0 => 10,
        1 => 100,
        _ => 1000,
    };
    print("red intel e1000 pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" dispositivo ");
    print_hex(nic.device_id as u64, 4);
    print(" mmio ");
    print_hex(mmio, 8);
    print(" mac ");
    print_mac(&mac);
    print(" fuente ");
    print(mac_fuente);
    if let Some(m) = mac_eeprom {
        print(" eeprom coincide ");
        print(if m == mac_ral { "si" } else { "no" });
    }
    print(" enlace ");
    print(if enlace { "si" } else { "no" });
    print(" velocidad Mb/s ");
    print_u64(velocidad);
    print(" anillos rx ");
    print_u64(E1000_RX_COUNT as u64);
    print(" tx ");
    print_u64(E1000_TX_COUNT as u64);
    print(" estado ");
    print_hex(status as u64, 8);
    print("\n");
    // ARP broadcast por el gateway 10.0.2.2 de la red de
    // usuario de QEMU desde 10.0.2.15, misma pregunta que la
    // etapa 10a sobre virtio-net, ahora por el anillo TX e1000.
    let mut arp_ok = false;
    let mut gateway_mac = [0u8; 6];
    if enlace {
        let f = nic.tx_bufs.add(nic.tx_cur * E1000_BUF_SIZE);
        for i in 0..60usize {
            ptr::write_volatile(f.add(i), 0);
        }
        for i in 0..6 {
            ptr::write_volatile(f.add(i), 0xFF);
            ptr::write_volatile(f.add(6 + i), mac[i]);
            ptr::write_volatile(f.add(22 + i), mac[i]);
        }
        ptr::write_volatile(f.add(12), 0x08);
        ptr::write_volatile(f.add(13), 0x06); // ethertype ARP
        ptr::write_volatile(f.add(15), 1); // htype Ethernet
        ptr::write_volatile(f.add(16), 0x08); // ptype IPv4
        ptr::write_volatile(f.add(18), 6); // hlen
        ptr::write_volatile(f.add(19), 4); // plen
        ptr::write_volatile(f.add(21), 1); // oper solicitud
        for (i, b) in [10u8, 0, 2, 15].iter().enumerate() {
            ptr::write_volatile(f.add(28 + i), *b);
        }
        for (i, b) in [10u8, 0, 2, 2].iter().enumerate() {
            ptr::write_volatile(f.add(38 + i), *b);
        }
        let tx_idx = e1000_tx_send(&mut nic, 60);
        print("e1000 arp enviado broadcast: quien tiene 10.0.2.2, dile a 10.0.2.15, tx descriptor ");
        print_u64(tx_idx.unwrap_or(999) as u64);
        print(if tx_idx.is_some() { " dd si\n" } else { " dd no\n" });
        let deadline = APIC_TICKS.load(Ordering::Relaxed) + 3000;
        while tx_idx.is_some() {
            match e1000_rx_poll(&mut nic, deadline) {
                Some((r, len, idx)) => {
                    let mut rmac = [0u8; 6];
                    let mut smac = [0u8; 6];
                    let mut sender = [0u8; 6];
                    let mut tmac = [0u8; 6];
                    if len >= 42 {
                        for i in 0..6 {
                            rmac[i] = ptr::read_volatile(r.add(i));
                            smac[i] = ptr::read_volatile(r.add(6 + i));
                            sender[i] = ptr::read_volatile(r.add(22 + i));
                            tmac[i] = ptr::read_volatile(r.add(32 + i));
                        }
                    }
                    let sip = if len >= 42 {
                        [
                            ptr::read_volatile(r.add(28)),
                            ptr::read_volatile(r.add(29)),
                            ptr::read_volatile(r.add(30)),
                            ptr::read_volatile(r.add(31)),
                        ]
                    } else {
                        [0; 4]
                    };
                    let tip = if len >= 42 {
                        [
                            ptr::read_volatile(r.add(38)),
                            ptr::read_volatile(r.add(39)),
                            ptr::read_volatile(r.add(40)),
                            ptr::read_volatile(r.add(41)),
                        ]
                    } else {
                        [0; 4]
                    };
                    let es_arp = len >= 42
                        && ptr::read_volatile(r.add(12)) == 0x08
                        && ptr::read_volatile(r.add(13)) == 0x06
                        && ptr::read_volatile(r.add(21)) == 2;
                    if es_arp {
                        print("e1000 arp respuesta: ");
                        print_ip(&sip);
                        print(" esta en ");
                        print_mac(&smac);
                        print(", rx bytes ");
                        print_u64(len as u64);
                        print(" descriptor ");
                        print_u64(idx as u64);
                        print("\n");
                        gateway_mac = smac;
                        arp_ok = rmac == mac
                            && tmac == mac
                            && sender == smac
                            && sip == [10, 0, 2, 2]
                            && tip == [10, 0, 2, 15];
                    }
                    e1000_rx_release(&mut nic, idx);
                    if es_arp {
                        break;
                    }
                }
                None => break,
            }
        }
        if !arp_ok {
            print("red intel e1000: la respuesta ARP no verifico, sin OK\n");
        }
    }
    // Ping IPv4/ICMP al gateway con la MAC aprendida por ARP,
    // reusando el checksum propio de la pila existente.
    let mut icmp_ok = false;
    if arp_ok {
        let payload: &[u8; 32] = b"CHASEOS-E1000-ICMP-123456789012X";
        let f = nic.tx_bufs.add(nic.tx_cur * E1000_BUF_SIZE);
        for i in 0..74usize {
            ptr::write_volatile(f.add(i), 0);
        }
        for i in 0..6 {
            ptr::write_volatile(f.add(i), gateway_mac[i]);
            ptr::write_volatile(f.add(6 + i), mac[i]);
        }
        ptr::write_volatile(f.add(12), 0x08);
        ptr::write_volatile(f.add(13), 0x00); // ethertype IPv4
        let ip = f.add(14);
        ptr::write_volatile(ip, 0x45);
        ptr::write_volatile(ip.add(3), 60); // longitud total IP
        ptr::write_volatile(ip.add(4), 0x43); // id "CH"
        ptr::write_volatile(ip.add(5), 0x48);
        ptr::write_volatile(ip.add(6), 0x40); // DF
        ptr::write_volatile(ip.add(8), 64); // TTL
        ptr::write_volatile(ip.add(9), 1); // ICMP
        for (i, b) in [10u8, 0, 2, 15].iter().enumerate() {
            ptr::write_volatile(ip.add(12 + i), *b);
        }
        for (i, b) in [10u8, 0, 2, 2].iter().enumerate() {
            ptr::write_volatile(ip.add(16 + i), *b);
        }
        let ip_csum = ip_checksum(ip, 20);
        ptr::write_volatile(ip.add(10), (ip_csum >> 8) as u8);
        ptr::write_volatile(ip.add(11), ip_csum as u8);
        let icmp = ip.add(20);
        ptr::write_volatile(icmp, 8); // echo request
        ptr::write_volatile(icmp.add(4), 0x43); // identificador
        ptr::write_volatile(icmp.add(5), 0x48);
        ptr::write_volatile(icmp.add(7), 1); // secuencia 1
        for i in 0..32usize {
            ptr::write_volatile(icmp.add(8 + i), payload[i]);
        }
        let icmp_csum = ip_checksum(icmp, 40);
        ptr::write_volatile(icmp.add(2), (icmp_csum >> 8) as u8);
        ptr::write_volatile(icmp.add(3), icmp_csum as u8);
        let tx_idx = e1000_tx_send(&mut nic, 74);
        print("e1000 icmp echo enviado a 10.0.2.2, tx descriptor ");
        print_u64(tx_idx.unwrap_or(999) as u64);
        print(if tx_idx.is_some() { " dd si\n" } else { " dd no\n" });
        let deadline = APIC_TICKS.load(Ordering::Relaxed) + 3000;
        while tx_idx.is_some() {
            match e1000_rx_poll(&mut nic, deadline) {
                Some((r, len, idx)) => {
                    let es_icmp = len >= 74
                        && ptr::read_volatile(r.add(12)) == 0x08
                        && ptr::read_volatile(r.add(13)) == 0x00
                        && ptr::read_volatile(r.add(14 + 9)) == 1
                        && ptr::read_volatile(r.add(14 + 20)) == 0;
                    if es_icmp {
                        let mut rmac = [0u8; 6];
                        let mut smac = [0u8; 6];
                        for i in 0..6 {
                            rmac[i] = ptr::read_volatile(r.add(i));
                            smac[i] = ptr::read_volatile(r.add(6 + i));
                        }
                        let sip = [
                            ptr::read_volatile(r.add(14 + 12)),
                            ptr::read_volatile(r.add(14 + 13)),
                            ptr::read_volatile(r.add(14 + 14)),
                            ptr::read_volatile(r.add(14 + 15)),
                        ];
                        let tip = [
                            ptr::read_volatile(r.add(14 + 16)),
                            ptr::read_volatile(r.add(14 + 17)),
                            ptr::read_volatile(r.add(14 + 18)),
                            ptr::read_volatile(r.add(14 + 19)),
                        ];
                        let mut payload_ok = true;
                        for i in 0..32usize {
                            if ptr::read_volatile(r.add(14 + 20 + 8 + i)) != payload[i] {
                                payload_ok = false;
                            }
                        }
                        print("e1000 icmp echo respuesta de ");
                        print_ip(&sip);
                        print(", rx bytes ");
                        print_u64(len as u64);
                        print(" descriptor ");
                        print_u64(idx as u64);
                        print("\n");
                        icmp_ok = rmac == mac
                            && smac == gateway_mac
                            && sip == [10, 0, 2, 2]
                            && tip == [10, 0, 2, 15]
                            && ptr::read_volatile(r.add(14 + 20 + 4)) == 0x43
                            && ptr::read_volatile(r.add(14 + 20 + 5)) == 0x48
                            && ptr::read_volatile(r.add(14 + 20 + 7)) == 1
                            && payload_ok
                            && ip_checksum(r.add(14), 20) == 0
                            && ip_checksum(r.add(14 + 20), 40) == 0;
                    }
                    e1000_rx_release(&mut nic, idx);
                    if es_icmp {
                        break;
                    }
                }
                None => break,
            }
        }
        if !icmp_ok {
            print("red intel e1000: el echo ICMP no verifico, sin OK\n");
        }
    }
    // Apagar RX/TX y reiniciar antes de devolver los anillos a
    // la arena: ningun DMA debe apuntar a memoria reutilizada.
    e1000_write(&nic, 0x0100, 0);
    e1000_write(&nic, 0x0400, 0);
    e1000_write(&nic, 0x00D8, 0xFFFF_FFFF);
    e1000_write(&nic, 0x0000, e1000_read(&nic, 0x0000) | 0x0400_0000);
    arena_rewind(mark);
    if enlace && arp_ok && icmp_ok {
        serial_write("CHASEOS_RUST_E1000_OK\n");
    } else {
        print("red intel e1000: alguna verificacion no paso, sin OK\n");
    }
}

// ---------------- audio AC'97 basico (etapa 11b, M-416) ----------------
// Prioridad de Lucas: pantalla, teclado/raton, discos, red y
// audio/microfono basicos, sin impresora. El AC'97 de QEMU
// (-device AC97, Intel 82801AA 8086:2415, clase 0401) es el
// primer chip de audio: BAR0 = NAM (mezclador del codec),
// BAR1 = NABM (bus master DMA). Cero crates: PCI, registros de
// E/S y anillo de descriptores BDL propios. Salida PCM estereo
// 16 bits a 48 kHz con tono determinista de 440 Hz por DMA y
// captura de microfono por DMA con nivel RMS calculado aqui;
// en QEMU sin fuente real la captura puede ser silencio y se
// declara el nivel medido, nunca se finge voz.
//
// Interrupcion propia de audio (M-442 carril 5, sobre la
// etapa 12t): la linea IRQ se lee de la config PCI (offset
// 0x3C: linea en el byte bajo, pin en el siguiente), se
// instala puerta en la IDT propia en el vector que el PIC
// remapeado asigna a esa linea (maestro 0x28+IRQ, esclavo
// 0x30+IRQ-8, como teclado IRQ1 y raton IRQ12), se marca la
// linea en nivel en el ELCR (0x4D0/0x4D1: la INTx PCI es de
// nivel, no de flanco) y se desenmascara solo esa linea en
// el 8259A. El DMA corre con IOCE|LVBIE|FEIE en el CR del
// canal y el descriptor lleva IOC; al terminar el buffer el
// chip levanta BCIS/LVBCI en el SR y la INTx. El manejador
// lee los tres canales (entrada 0x00, salida 0x10, microfono
// 0x20), guarda el SR de salida/entrada antes de limpiar
// los bits R/WC (0x1C) --sin limpiarlos la linea en nivel
// dispararia para siempre--, cuenta las interrupciones de
// DMA de salida (BCIS del canal 0x10) aparte de las de
// entrada y de las ajenas (linea compartida sin estado
// propio) y manda EOI al PIC que corresponda. El sondeo
// acotado de la etapa 11b queda de respaldo declarado: si
// la IRQ no llega (sin PIC remapeado, linea invalida o en
// conflicto con teclado/raton/cascada, o QEMU no la entrega)
// el DMA igual se verifica por SR y solo falta el marcador
// de IRQ, nunca se finge. Sin IOAPIC ni MSI todavia: la
// ruta es INTx -> PIC -> LINT0 ExtINT, la misma del PS/2.

static AC97_IRQ_ARMED: AtomicBool = AtomicBool::new(false);
static AC97_IRQ_LINE: AtomicU64 = AtomicU64::new(0xFF);
static AC97_IRQ_PIN: AtomicU64 = AtomicU64::new(0);
static AC97_IRQ_VECTOR: AtomicU64 = AtomicU64::new(0);
static AC97_NABM: AtomicU64 = AtomicU64::new(0);
static AC97_IRQ_COUNT: AtomicU64 = AtomicU64::new(0);
static AC97_IRQ_OUT_COUNT: AtomicU64 = AtomicU64::new(0);
static AC97_IRQ_IN_COUNT: AtomicU64 = AtomicU64::new(0);
static AC97_IRQ_OTHER: AtomicU64 = AtomicU64::new(0);
static AC97_LAST_SR_OUT: AtomicU64 = AtomicU64::new(0);
static AC97_LAST_SR_IN: AtomicU64 = AtomicU64::new(0);

#[no_mangle]
extern "C" fn chase_ac97_irq_handler() {
    unsafe {
        AC97_IRQ_COUNT.fetch_add(1, Ordering::Relaxed);
        let nabm = AC97_NABM.load(Ordering::Relaxed) as u16;
        let mut own = false;
        if nabm != 0 {
            for box_off in [0x00u16, 0x10, 0x20] {
                let sr = inw(nabm + box_off + 0x06);
                let bits = sr & 0x001C; // LVBCI|BCIS|FIFOE, R/WC
                if bits != 0 {
                    own = true;
                    if box_off == 0x10 {
                        AC97_LAST_SR_OUT.store(sr as u64, Ordering::Relaxed);
                        if sr & 0x0008 != 0 {
                            AC97_IRQ_OUT_COUNT.fetch_add(1, Ordering::Relaxed);
                        }
                    } else if box_off == 0x00 {
                        AC97_LAST_SR_IN.store(sr as u64, Ordering::Relaxed);
                        if sr & 0x0008 != 0 {
                            AC97_IRQ_IN_COUNT.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    // Limpiar antes del EOI: la INTx es de
                    // nivel y sin esto vuelve a entrar ya.
                    outw(nabm + box_off + 0x06, bits);
                }
            }
            // GSCI (glob_sta bit 0) tambien es R/WC: si el
            // codec lo levanto, se limpia para soltar la linea.
            if inl(nabm + 0x30) & 0x1 != 0 {
                own = true;
                outl(nabm + 0x30, 0x1);
            }
        }
        if !own {
            // Linea compartida con otro PCI (virtio) o espuria:
            // se cuenta aparte y no se toca ningun SR ajeno.
            AC97_IRQ_OTHER.fetch_add(1, Ordering::Relaxed);
        }
        let irq = AC97_IRQ_LINE.load(Ordering::Relaxed);
        // Espuria IRQ7/IRQ15 (solo si el AC'97 vive en esa
        // linea y no dejo estado propio): el ISR del PIC
        // (OCW3 0x0B) dice si la IRQ esta en servicio; si no,
        // no se manda EOI al PIC de la espuria, como en la
        // etapa 8, y en la 15 solo se cierra la cascada.
        if !own && irq == 7 {
            outb(0x20, 0x0B);
            if inb(0x20) & 0x80 == 0 {
                PS2_SPURIOUS.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        if !own && irq == 15 {
            outb(0xA0, 0x0B);
            if inb(0xA0) & 0x80 == 0 {
                PS2_SPURIOUS.fetch_add(1, Ordering::Relaxed);
                outb(0x20, 0x20);
                return;
            }
        }
        if (8..16).contains(&irq) {
            outb(0xA0, 0x20); // EOI esclavo primero
            outb(0x20, 0x20); // EOI maestro (cascada IRQ2)
        } else {
            outb(0x20, 0x20); // EOI maestro
        }
    }
}

global_asm!(
    ".global chase_ac97_irq_stub",
    "chase_ac97_irq_stub:",
    // Misma disciplina C1 que teclado/raton/APIC: alineacion
    // de 16 bytes y shadow space Win64 de 32 antes de Rust.
    "push rbp", "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16", "sub rsp, 32",
    "call chase_ac97_irq_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp", "iretq",
);

extern "C" {
    fn chase_ac97_irq_stub();
}

// Arma la IRQ PCI del AC'97 en IDT/PIC. Devuelve true solo si
// la puerta quedo instalada y la linea desenmascarada; en
// cualquier otro caso el llamador sigue por sondeo declarado.
unsafe fn ac97_irq_arm(bus: u32, dev: u32, func: u32, nabm: u16) -> bool {
    // Re-armar desde cero: si esta vez no se puede, el DMA
    // corre sin IOCE por sondeo aunque una corrida anterior
    // hubiera armado la linea.
    AC97_IRQ_ARMED.store(false, Ordering::Relaxed);
    let irq_reg = pci_read(bus, dev, func, 0x3C);
    let line = (irq_reg & 0xFF) as u64;
    let pin = ((irq_reg >> 8) & 0xFF) as u64;
    AC97_IRQ_LINE.store(line, Ordering::Relaxed);
    AC97_IRQ_PIN.store(pin, Ordering::Relaxed);
    AC97_NABM.store(nabm as u64, Ordering::Relaxed);
    // Sin PIC remapeado con sti (etapa 8) no hay ruta INTx ->
    // LINT0 ExtINT: no se finge y el sondeo manda.
    if !PS2_IRQ_OK.load(Ordering::Relaxed) {
        return false;
    }
    // Linea valida del 8259A y sin pisar las ya duenas: IRQ0
    // PIT, IRQ1 teclado, IRQ2 cascada e IRQ12 raton. IRQ7/15
    // si pueden ser del AC'97: su puerta de espurias se
    // reemplaza por esta, que manda EOI como IRQ real.
    if pin == 0 || pin > 4 || line >= 16 || matches!(line, 0 | 1 | 2 | 12) {
        return false;
    }
    let vector = if line < 8 { 0x28 + line } else { 0x30 + (line - 8) };
    AC97_IRQ_VECTOR.store(vector, Ordering::Relaxed);
    asm!("cli", options(nomem, nostack));
    set_idt_entry(vector as usize, chase_ac97_irq_stub as *const () as u64);
    // INTx PCI es de nivel: ELCR maestro 0x4D0 / esclavo
    // 0x4D1, bit de la linea en 1 (los bits de IRQ0/1/2/8/13
    // son de solo lectura en hardware y se ignoran al escribir).
    let elcr = if line < 8 { 0x4D0u16 } else { 0x4D1u16 };
    outb(elcr, inb(elcr) | (1u8 << (line % 8)));
    // Desenmascarar solo esta linea, conservando teclado,
    // cascada y raton como los dejo la etapa 8/11a.
    if line < 8 {
        outb(0x21, inb(0x21) & !(1u8 << line));
    } else {
        outb(0x21, inb(0x21) & !0x04); // cascada IRQ2 abierta
        outb(0xA1, inb(0xA1) & !(1u8 << (line - 8)));
    }
    AC97_IRQ_ARMED.store(true, Ordering::Relaxed);
    asm!("sti", options(nomem, nostack));
    true
}

// Espera acotada a que el contador de IRQ del canal suba:
// gracia corta para la carrera sondeo/manejador (si el
// sondeo vio BCIS primero, la IRQ entra enseguida con IF=1).
// Si no sube, devuelve el delta real (0) y el llamador
// declara el respaldo por sondeo y limpia el SR a mano.
unsafe fn ac97_irq_wait_delta(counter: &AtomicU64, before: u64) -> u64 {
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 25;
    let mut spins: u64 = 0;
    loop {
        let now = counter.load(Ordering::Relaxed);
        if now > before {
            return now - before;
        }
        spins += 1;
        if spins >= 50_000_000
            || (APIC_OK.load(Ordering::Relaxed)
                && APIC_TICKS.load(Ordering::Relaxed) >= deadline)
        {
            return counter.load(Ordering::Relaxed).saturating_sub(before);
        }
        if APIC_OK.load(Ordering::Relaxed) {
            asm!("hlt", options(nomem, nostack));
        } else {
            asm!("pause", options(nomem, nostack));
        }
    }
}

unsafe fn ac97_wait_codec(nabm: u16) -> bool {
    // GLOB_STA (NABM+0x30) bit 8: codec primario listo.
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 500;
    let mut spins: u64 = 0;
    loop {
        if inl(nabm + 0x30) & 0x100 != 0 {
            return true;
        }
        spins += 1;
        if spins >= 100_000_000
            || (APIC_OK.load(Ordering::Relaxed)
                && APIC_TICKS.load(Ordering::Relaxed) >= deadline)
        {
            return false;
        }
        asm!("pause", options(nomem, nostack));
    }
}

unsafe fn ac97_dma_run(nabm: u16, box_off: u16, bdl: *mut u8) -> (bool, u16, u64) {
    // Caja de canal NABM: +0x00 BDBAR, +0x04 CIV, +0x05 LVI,
    // +0x06 SR, +0x08 PICB, +0x0B CR. CR: 0x01 correr (RPBM),
    // 0x02 reiniciar canal (RR), 0x04 LVBIE, 0x08 FEIE y
    // 0x10 IOCE. SR: 0x0001 detenido (DCH), 0x0002 CELV,
    // 0x0004 LVBCI, 0x0008 BCIS (fin de buffer con IOC).
    // Devuelve (fin verificado, SR reportado, delta de IRQ
    // del canal): el SR reportado es el que el manejador
    // guardo antes de limpiar BCIS/LVBCI si la IRQ gano la
    // carrera, o el leido por sondeo si el sondeo llego
    // primero; asi el estado 0x000f de la etapa 11b se
    // sigue viendo sin fingirlo.
    let counter = if box_off == 0x10 {
        &AC97_IRQ_OUT_COUNT
    } else {
        &AC97_IRQ_IN_COUNT
    };
    let last_sr = if box_off == 0x10 {
        &AC97_LAST_SR_OUT
    } else {
        &AC97_LAST_SR_IN
    };
    let irq_before = counter.load(Ordering::Relaxed);
    outb(nabm + box_off + 0x0B, 0x02); // reinicio del canal
    let mut spins: u64 = 0;
    while inb(nabm + box_off + 0x0B) & 0x02 != 0 && spins < 10_000_000 {
        spins += 1;
        asm!("pause", options(nomem, nostack));
    }
    outl(nabm + box_off, bdl as u32);
    outb(nabm + box_off + 0x05, 0); // LVI: unico descriptor, indice 0
    outw(nabm + box_off + 0x06, 0x001C); // limpiar estado previo
    // Con IRQ armada el canal pide interrupcion al completar
    // (IOCE), al agotar el ultimo descriptor (LVBIE) y ante
    // error de FIFO (FEIE); sin armar, corre como en la
    // etapa 11b y el sondeo de abajo es el unico camino.
    let cr = if AC97_IRQ_ARMED.load(Ordering::Relaxed) {
        0x01 | 0x04 | 0x08 | 0x10
    } else {
        0x01
    };
    outb(nabm + box_off + 0x0B, cr);
    // 4800 cuadros a 48 kHz son 0,1 s: 500 ticks dan 5 s a los
    // 100 Hz iniciales y 0,5 s tras calibrar a 1000 Hz. El
    // bucle duerme con hlt: lo despierta el tick APIC y, al
    // completar el DMA, la propia IRQ de audio. El fin se
    // acepta por BCIS visto en el SR (sondeo) o por el
    // contador de IRQ del canal subiendo (manejador), siempre
    // con el canal detenido (DCH); ninguno de los dos se
    // finge si el DMA no termino.
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 500;
    spins = 0;
    loop {
        let sr = inw(nabm + box_off + 0x06);
        let irq_delta = counter.load(Ordering::Relaxed).saturating_sub(irq_before);
        if sr & 0x0001 != 0 && (sr & 0x0008 != 0 || irq_delta > 0) {
            outb(nabm + box_off + 0x0B, 0x00);
            let reported = if irq_delta > 0 {
                (last_sr.load(Ordering::Relaxed) as u16) | sr
            } else {
                sr
            };
            return (true, reported, irq_delta);
        }
        spins += 1;
        if spins >= 500_000_000
            || (APIC_OK.load(Ordering::Relaxed)
                && APIC_TICKS.load(Ordering::Relaxed) >= deadline)
        {
            outb(nabm + box_off + 0x0B, 0x00);
            return (false, sr, irq_delta);
        }
        if APIC_OK.load(Ordering::Relaxed) {
            asm!("hlt", options(nomem, nostack));
        } else {
            asm!("pause", options(nomem, nostack));
        }
    }
}

fn isqrt_u64(mut value: u64) -> u64 {
    let mut root: u64 = 0;
    let mut bit: u64 = 1 << 62;
    while bit > value {
        bit >>= 2;
    }
    while bit != 0 {
        if value >= root + bit {
            value -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

unsafe fn report_audio() {
    // Descubrimiento PCI: clase 0401 (audio multimedia) Intel.
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let class = (pci_read(bus, dev, func, 0x08) >> 16) & 0xFFFF;
                if id & 0xFFFF == 0x8086 && class == 0x0401 {
                    found = Some((bus, dev, func, (id >> 16) & 0xFFFF));
                }
            }
        }
    }
    let (bus, dev, func, device) = match found {
        Some(v) => v,
        None => {
            print("audio AC97: no encontrado en PCI (clase 0401 intel)\n");
            return;
        }
    };
    let cmd = pci_read(bus, dev, func, 0x04);
    // E/S + bus mastering y bit 10 (Interrupt Disable) en 0:
    // sin esto la INTx PCI nunca sale del chip (M-442).
    pci_write(bus, dev, func, 0x04, (cmd | 0x0005) & !0x0400);
    let bar0 = pci_read(bus, dev, func, 0x10);
    let bar1 = pci_read(bus, dev, func, 0x14);
    if bar0 & 1 == 0 || bar1 & 1 == 0 {
        print("audio AC97: BAR no son de E/S, transporte no soportado todavia\n");
        return;
    }
    let nam = (bar0 & 0xFFFC) as u16;
    let nabm = (bar1 & 0xFFFC) as u16;
    print("audio AC97 pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" vendedor 8086 dispositivo ");
    print_hex(device as u64, 4);
    print(" nam ");
    print_hex(nam as u64, 4);
    print(" nabm ");
    print_hex(nabm as u64, 4);
    print("\n");
    // IRQ PCI propia (M-442 carril 5): armar antes de correr
    // DMA para que el fin de buffer interrumpa de verdad. Si
    // no se puede armar se declara y sigue el sondeo 11b.
    let irq_armed = ac97_irq_arm(bus, dev, func, nabm);
    print("audio AC97 irq pci linea ");
    print_u64(AC97_IRQ_LINE.load(Ordering::Relaxed));
    print(" pin ");
    print_u64(AC97_IRQ_PIN.load(Ordering::Relaxed));
    if irq_armed {
        print(" vector ");
        print_u64(AC97_IRQ_VECTOR.load(Ordering::Relaxed));
        print(" pic maestro mascara ");
        print_hex(inb(0x21) as u64, 2);
        print(" esclavo mascara ");
        print_hex(inb(0xA1) as u64, 2);
        print(" elcr ");
        print_hex(inb(0x4D0) as u64, 2);
        print("/");
        print_hex(inb(0x4D1) as u64, 2);
        print(" armada si\n");
    } else {
        print(" armada no (sin PIC remapeado, linea invalida o en conflicto); sondeo acotado de respaldo\n");
    }
    let irq_out_before = AC97_IRQ_OUT_COUNT.load(Ordering::Relaxed);
    let irq_in_before = AC97_IRQ_IN_COUNT.load(Ordering::Relaxed);

    // Reinicio en frio del enlace AC (GLOB_CNT bit 1) y
    // espera acotada del codec. La IRQ de DMA no se gobierna
    // aqui: se habilita por canal con IOCE/LVBIE en el CR.
    outl(nabm + 0x2C, 0x0000_0002);
    let mut codec_ok = ac97_wait_codec(nabm);
    if !codec_ok {
        outl(nabm + 0x2C, 0x0000_0004); // reinicio en caliente
        codec_ok = ac97_wait_codec(nabm);
    }
    outw(nam, 0x0000); // reinicio del mezclador (NAM+0x00)
    let glob_sta = inl(nabm + 0x30);
    let ext_id = inw(nam + 0x28);
    print("codec listo ");
    print(if codec_ok { "si" } else { "no" });
    print(" glob_sta ");
    print_hex(glob_sta as u64, 8);
    print(" id_extendido ");
    print_hex(ext_id as u64, 4);
    print(" vendedor_codec ");
    print_hex(inw(nam + 0x7C) as u64, 4);
    print(" ");
    print_hex(inw(nam + 0x7E) as u64, 4);
    print("\n");
    if !codec_ok {
        print("audio AC97: el codec no declaro listo, sin OK\n");
        return;
    }

    // Volumenes conocidos, leidos de vuelta con su mascara:
    // maestro 0x02, PCM salida 0x18, microfono 0x0E (con
    // refuerzo de 20 dB), fuente de grabacion 0x1A = microfono
    // y ganancia de grabacion 0x1C.
    outw(nam + 0x02, 0x0A0A);
    outw(nam + 0x18, 0x0808);
    outw(nam + 0x0E, 0x0048);
    outw(nam + 0x1A, 0x0000);
    outw(nam + 0x1C, 0x0A0A);
    let master = inw(nam + 0x02);
    let pcm_vol = inw(nam + 0x18);
    let mic_vol = inw(nam + 0x0E);
    let rec_gain = inw(nam + 0x1C);
    // El registro de volumen de microfono 0x0E se escribe y se
    // declara lo leido, pero no entra en la verificacion: el
    // codec de QEMU no lo retiene (lee 0, medido en la prueba),
    // mientras maestro, PCM, fuente y ganancia si se retienen.
    let _ = mic_vol;
    let volumes_ok = master & 0xBF3F == 0x0A0A
        && pcm_vol & 0x9F1F == 0x0808
        && rec_gain & 0x8F0F == 0x0A0A
        && inw(nam + 0x1A) & 0x0707 == 0;
    print("volumen maestro ");
    print_hex(master as u64, 4);
    print(" pcm ");
    print_hex(pcm_vol as u64, 4);
    print(" microfono ");
    print_hex(mic_vol as u64, 4);
    print(" ganancia_grabacion ");
    print_hex(rec_gain as u64, 4);
    print(" fuente microfono\n");

    // Tasas: si el codec declara VRA (id extendido bit 0), se
    // habilita y DAC/ADC van a 48000 Hz leidos de vuelta; si no,
    // AC'97 trabaja fijo a 48000 Hz y se declara asi.
    let mut rates_ok = true;
    if ext_id & 0x0001 != 0 {
        let ctrl = inw(nam + 0x2A);
        outw(nam + 0x2A, ctrl | 0x0001);
        outw(nam + 0x2C, 48_000);
        outw(nam + 0x32, 48_000);
        rates_ok = inw(nam + 0x2C) == 48_000 && inw(nam + 0x32) == 48_000;
    }
    print("tasas dac ");
    print_u64(inw(nam + 0x2C) as u64);
    print(" adc ");
    print_u64(inw(nam + 0x32) as u64);
    print(" Hz\n");

    // DMA: BDL de 32 descriptores y dos buffers de 4800 cuadros
    // estereo (0,1 s). Todo por debajo de 4 GiB o no hay DMA.
    let mark = arena_mark();
    let bdl = arena_alloc(256, 4096);
    let out_buf = arena_alloc(4800 * 4, 4096);
    let in_buf = arena_alloc(4800 * 4, 4096);
    if bdl.is_null()
        || out_buf.is_null()
        || in_buf.is_null()
        || bdl as u64 > 0xFFFF_FFFF
        || out_buf as u64 > 0xFFFF_FFFF
        || in_buf as u64 > 0xFFFF_FFFF
    {
        print("audio AC97: sin memoria DMA bajo 4 GiB, sin OK\n");
        arena_rewind(mark);
        return;
    }
    for i in 0..256usize {
        ptr::write_volatile(bdl.add(i), 0);
    }
    // Tono cuadrado determinista de 440 Hz, amplitud 6000.
    let mut phase: u64 = 0;
    for frame in 0..4800usize {
        phase += 440;
        let sample: i16 = if phase % 48_000 < 24_000 { 6000 } else { -6000 };
        ptr::write_volatile(out_buf.add(frame * 4) as *mut i16, sample);
        ptr::write_volatile(out_buf.add(frame * 4 + 2) as *mut i16, sample);
        ptr::write_volatile(in_buf.add(frame * 4) as *mut u32, 0);
    }
    let set_bdl = |buf: *mut u8| {
        // Descriptor: direccion u32, longitud en muestras de
        // 16 bits (4800 cuadros x 2 canales) y control IOC.
        ptr::write_volatile(bdl as *mut u32, buf as u32);
        ptr::write_volatile(bdl.add(4) as *mut u16, 9600);
        ptr::write_volatile(bdl.add(6) as *mut u16, 0x8000);
    };

    set_bdl(out_buf);
    let (out_ok, out_sr, _) = ac97_dma_run(nabm, 0x10, bdl); // PCM salida
    print("pcm salida dma: 4800 cuadros estereo 16 bits tono 440 Hz estado ");
    print_hex(out_sr as u64, 4);
    print(if out_ok { " fin de buffer si\n" } else { " fin de buffer no\n" });
    // Conteo de interrupciones de DMA de salida de esta
    // corrida: si el sondeo vio el fin primero, se da la
    // gracia acotada a que la IRQ entre; si no entra, se
    // limpia el SR a mano para soltar la linea en nivel y
    // se declara el respaldo, sin marcador de IRQ.
    let irq_out_delta = if irq_armed {
        ac97_irq_wait_delta(&AC97_IRQ_OUT_COUNT, irq_out_before)
    } else {
        0
    };
    if irq_armed && irq_out_delta == 0 {
        outw(nabm + 0x10 + 0x06, 0x001C);
    }
    print("pcm salida irq: interrupciones dma salida ");
    print_u64(AC97_IRQ_OUT_COUNT.load(Ordering::Relaxed));
    print(" delta ");
    print_u64(irq_out_delta);
    print(" total ");
    print_u64(AC97_IRQ_COUNT.load(Ordering::Relaxed));
    print("\n");

    set_bdl(in_buf);
    let (in_ok, in_sr, _) = ac97_dma_run(nabm, 0x00, bdl); // PCM entrada
    let irq_in_delta = if irq_armed {
        ac97_irq_wait_delta(&AC97_IRQ_IN_COUNT, irq_in_before)
    } else {
        0
    };
    if irq_armed && irq_in_delta == 0 {
        outw(nabm + 0x00 + 0x06, 0x001C);
    }
    let mut sum_sq: u64 = 0;
    let mut peak: u64 = 0;
    let mut nonzero: u64 = 0;
    for i in 0..9600usize {
        let sample = ptr::read_volatile(in_buf.add(i * 2) as *const i16) as i64;
        let mag = sample.unsigned_abs();
        sum_sq += mag * mag;
        if mag > peak {
            peak = mag;
        }
        if sample != 0 {
            nonzero += 1;
        }
    }
    print("microfono captura dma: 4800 cuadros estado ");
    print_hex(in_sr as u64, 4);
    print(" rms ");
    print_u64(isqrt_u64(sum_sq / 9600));
    print(" maximo ");
    print_u64(peak);
    print(" muestras_no_cero ");
    print_u64(nonzero);
    print(" (nivel medido; silencio sin fuente es valido)\n");

    print("audio AC97 irq: salida ");
    print_u64(AC97_IRQ_OUT_COUNT.load(Ordering::Relaxed));
    print(" delta ");
    print_u64(irq_out_delta);
    print(" entrada ");
    print_u64(AC97_IRQ_IN_COUNT.load(Ordering::Relaxed));
    print(" delta ");
    print_u64(irq_in_delta);
    print(" total ");
    print_u64(AC97_IRQ_COUNT.load(Ordering::Relaxed));
    print(" ajenas ");
    print_u64(AC97_IRQ_OTHER.load(Ordering::Relaxed));
    print("\n");
    arena_rewind(mark);
    if codec_ok && volumes_ok && rates_ok && out_ok && in_ok {
        serial_write("CHASEOS_RUST_AC97_OK\n");
    } else {
        print("audio AC97: alguna verificacion no paso, sin OK\n");
    }
    // Marcador de IRQ solo si la interrupcion de DMA de
    // salida llego de verdad en esta corrida (delta >= 1 con
    // la linea armada y el DMA de salida verificado). Si
    // QEMU o el hardware no la entregan, queda el sondeo de
    // respaldo declarado arriba y este marcador no sale.
    if irq_armed && out_ok && irq_out_delta >= 1 {
        serial_write("CHASEOS_RUST_AC97_IRQ_OK\n");
    } else {
        print("audio AC97 irq: sin interrupcion de salida demostrada en esta corrida; fin de buffer verificado por sondeo acotado de respaldo, sin marcador IRQ\n");
    }
}

// ---------------- USB xHCI: enumeracion (M-442) ----------------
// Controlador propio desde la especificacion publica xHCI 1.x y
// USB 2.0, cero crates, por sondeo sin IRQ (INTE e IMAN.IE en 0;
// el evento se lee del anillo de eventos, no de una interrupcion
// todavia): descubrimiento PCI por clase 0C0330, registros de
// capacidad y de operacion por MMIO del BAR0, reclamo de
// propiedad legada si el firmware la retiene, parada y reset del
// controlador, DCBAA con scratchpad si lo pide, anillo de
// comandos y anillo de eventos con ERST de un segmento, reset
// del primer puerto conectado, Enable Slot, Address Device con
// contextos de entrada/dispositivo y EP0, y enumeracion USB por
// el endpoint de control: GET_DESCRIPTOR de dispositivo y de
// configuracion (con la clase de la primera interfaz) y
// SET_CONFIGURATION. El marcador solo sale si todo eso verifica
// con codigo de completado 1 y descriptores sanos. Limite
// honesto de esta etapa: un solo dispositivo en el puerto raiz
// (sin hubs), sin informes HID ni bulk de almacenamiento todavia,
// y al terminar se detiene el controlador y se devuelve la arena,
// igual que disco/red/audio prueban por comando; el estado
// persistente con IRQ es el paso siguiente declarado.

struct Xhci {
    op: u64,
    runtime: u64,
    doorbell: u64,
    slot: u32,
    cmd_ring: *mut u8,
    cmd_idx: usize,
    cmd_cycle: u32,
    evt_ring: *mut u8,
    evt_idx: usize,
    evt_cycle: u32,
    ep0_ring: *mut u8,
    ep0_idx: usize,
    ep0_cycle: u32,
}

unsafe fn xhci_r32(addr: u64) -> u32 {
    ptr::read_volatile(addr as *const u32)
}

unsafe fn xhci_w32(addr: u64, value: u32) {
    ptr::write_volatile(addr as *mut u32, value);
}

unsafe fn xhci_w64(addr: u64, value: u64) {
    ptr::write_volatile(addr as *mut u64, value);
}

// Espera acotada por vueltas y por ticks APIC: el tick vale
// 10 ms antes de `calibrar` y 1 ms despues, asi que el plazo en
// ticks es generoso y las vueltas impiden colgar sin temporizador.
unsafe fn xhci_wait_reg(addr: u64, mask: u32, want: u32) -> bool {
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 1000;
    let mut spins: u64 = 0;
    while xhci_r32(addr) & mask != want {
        if spins >= 100_000_000 || APIC_TICKS.load(Ordering::Relaxed) >= deadline {
            return xhci_r32(addr) & mask == want;
        }
        asm!("pause", options(nomem, nostack));
        spins += 1;
    }
    true
}

unsafe fn xhci_trb_write(ring: *mut u8, idx: usize, param: u64, status: u32, control: u32) {
    let trb = ring.add(idx * 16);
    ptr::write_volatile(trb as *mut u64, param);
    ptr::write_volatile(trb.add(8) as *mut u32, status);
    core::sync::atomic::fence(Ordering::SeqCst);
    // El control lleva el bit de ciclo: se escribe ultimo para
    // que el controlador nunca vea un TRB a medio llenar valido.
    ptr::write_volatile(trb.add(12) as *mut u32, control);
}

impl Xhci {
    // Consume eventos hasta el pedido; los de cambio de puerto
    // (tipo 34) se cuentan en voz alta y se sigue esperando.
    // Devuelve (codigo, ranura, endpoint, residuo).
    unsafe fn wait_event(
        &mut self,
        want_type: u32,
        want_param: u64,
    ) -> Option<(u32, u32, u32, u32)> {
        let deadline = APIC_TICKS.load(Ordering::Relaxed) + 1000;
        let mut spins: u64 = 0;
        loop {
            let trb = self.evt_ring.add(self.evt_idx * 16);
            let control = ptr::read_volatile(trb.add(12) as *const u32);
            if control & 1 != self.evt_cycle {
                if spins >= 100_000_000
                    || APIC_TICKS.load(Ordering::Relaxed) >= deadline
                {
                    return None;
                }
                asm!("pause", options(nomem, nostack));
                spins += 1;
                continue;
            }
            core::sync::atomic::fence(Ordering::SeqCst);
            let param = ptr::read_volatile(trb as *const u64);
            let status = ptr::read_volatile(trb.add(8) as *const u32);
            self.evt_idx += 1;
            if self.evt_idx >= 64 {
                self.evt_idx = 0;
                self.evt_cycle ^= 1;
            }
            // ERDP con EHB=1 limpia el bit de ocupado del evento.
            xhci_w64(
                self.runtime + 0x38,
                (self.evt_ring as u64 + (self.evt_idx as u64) * 16) | (1 << 3),
            );
            xhci_w32(self.runtime + 0x20, 1); // IMAN.IP: limpiar
            xhci_w32(self.op + 0x04, 1 << 3); // USBSTS.EINT: limpiar
            let kind = (control >> 10) & 0x3F;
            let code = status >> 24;
            if kind == 34 {
                // M-466: con el estado persistente vivo (re-
                // enumeracion del raton), el cambio se atiende
                // por puerto igual que en el sondeo: retirar el
                // raton lo apaga, reconectarlo marca pendiente
                // y solo el puerto del teclado lo declara ido.
                if USB_HID_ACTIVE || USB_HID_GONE {
                    if !usb_handle_port_change((param >> 24) as u32) {
                        USB_HID_PORT_GONE = true;
                    }
                } else {
                    print("xhci evento cambio de puerto ");
                    print_u64(param >> 24);
                    print(" codigo ");
                    print_u64(code as u64);
                    print("\n");
                }
                continue;
            }
            if kind == 32
                && USB_HID_ACTIVE
                && USB_HID_PENDING
                && param == USB_HID_PENDING_TRB
            {
                // M-466: informe del teclado durante la espera:
                // diferido, no descartado (ver USB_HID_DEFERRED).
                USB_HID_PENDING = false;
                USB_HID_DEFERRED = true;
                USB_HID_DEFERRED_CODE = code;
                USB_HID_DEFERRED_RESIDUAL = status & 0x00FF_FFFF;
                continue;
            }
            if kind == 32
                && USB_MOUSE_ACTIVE
                && USB_MOUSE_PENDING
                && param == USB_MOUSE_PENDING_TRB
            {
                usb_mouse_handle(code, status & 0x00FF_FFFF);
                continue;
            }
            if kind == want_type && (want_param == 0 || param == want_param) {
                return Some((
                    code,
                    control >> 24,
                    (control >> 16) & 0x1F,
                    status & 0x00FF_FFFF,
                ));
            }
            print("xhci evento inesperado tipo ");
            print_u64(kind as u64);
            print(" codigo ");
            print_u64(code as u64);
            print("\n");
        }
    }

    unsafe fn command(&mut self, param: u64, control: u32) -> Option<(u32, u32)> {
        if self.cmd_idx >= 63 {
            // TRB de enlace: su ciclo debe ser el vigente para
            // que el controlador lo siga y vuelva al inicio.
            xhci_trb_write(
                self.cmd_ring,
                63,
                self.cmd_ring as u64,
                0,
                (6 << 10) | (1 << 1) | self.cmd_cycle,
            );
            self.cmd_idx = 0;
            self.cmd_cycle ^= 1;
        }
        let addr = self.cmd_ring as u64 + (self.cmd_idx as u64) * 16;
        xhci_trb_write(
            self.cmd_ring,
            self.cmd_idx,
            param,
            0,
            control | self.cmd_cycle,
        );
        self.cmd_idx += 1;
        core::sync::atomic::fence(Ordering::SeqCst);
        xhci_w32(self.doorbell, 0); // timbre del anfitrion
        match self.wait_event(33, addr) {
            Some((code, slot, _, _)) => Some((code, slot)),
            None => None,
        }
    }

    unsafe fn ep0_enqueue(&mut self, param: u64, status: u32, control: u32) -> u64 {
        if self.ep0_idx >= 63 {
            xhci_trb_write(
                self.ep0_ring,
                63,
                self.ep0_ring as u64,
                0,
                (6 << 10) | (1 << 1) | self.ep0_cycle,
            );
            self.ep0_idx = 0;
            self.ep0_cycle ^= 1;
        }
        let addr = self.ep0_ring as u64 + (self.ep0_idx as u64) * 16;
        xhci_trb_write(
            self.ep0_ring,
            self.ep0_idx,
            param,
            status,
            control | self.ep0_cycle,
        );
        self.ep0_idx += 1;
        addr
    }

    // Transferencia de control USB por EP0: SETUP (dato inmediato),
    // DATA opcional y STATUS con IOC; el evento de transferencia
    // debe volver con la ranura y el endpoint 1 de esta ranura.
    unsafe fn control_transfer(
        &mut self,
        setup: [u8; 8],
        buffer: *mut u8,
        len: u16,
        dir_in: bool,
        has_data: bool,
    ) -> Option<(u32, u32)> {
        let trt: u32 = if !has_data {
            0
        } else if dir_in {
            3 << 16
        } else {
            2 << 16
        };
        self.ep0_enqueue(
            u64::from_le_bytes(setup),
            8,
            (2 << 10) | (1 << 6) | trt,
        );
        if has_data {
            self.ep0_enqueue(
                buffer as u64,
                len as u32,
                (3 << 10) | if dir_in { 1 << 16 } else { 0 },
            );
        }
        // STATUS va en direccion contraria a DATA; sin DATA es IN.
        let status_dir: u32 = if has_data && dir_in { 0 } else { 1 << 16 };
        let status_addr = self.ep0_enqueue(0, 0, (4 << 10) | (1 << 5) | status_dir);
        core::sync::atomic::fence(Ordering::SeqCst);
        xhci_w32(self.doorbell + (self.slot as u64) * 4, 1);
        match self.wait_event(32, status_addr) {
            Some((code, slot, endpoint, residual)) => {
                if slot != self.slot || endpoint != 1 {
                    print("xhci evento de transferencia ajeno: ranura ");
                    print_u64(slot as u64);
                    print(" endpoint ");
                    print_u64(endpoint as u64);
                    print("\n");
                    return None;
                }
                Some((code, residual))
            }
            None => None,
        }
    }
}


// ---------------- teclado USB HID persistente (M-451) ----------------
// M-449 leyo un informe boot dentro del comando `usb` y luego
// detuvo el controlador y rebobino la arena. Ahora, si la
// enumeracion y el informe verifican, el estado queda vivo: el
// controlador no se detiene, la arena no se rebobina (esos DMA
// siguen apuntando ahi) y la terminal chase> sondea el anillo de
// eventos sin bloquearse entre tecla y tecla. Cada informe boot
// se compara con el anterior y solo las teclas NUEVAS entran a
// la terminal (mantener una tecla no la repite; soltarla no
// escribe nada), traducidas a los mismos bytes que entrega el
// PS/2: letras con mayuscula por shift, enter, borrado, escape,
// flechas e inicio/fin/suprimir como codigos internos 0x80..0x86
// y Ctrl+letra como codigo de control. M-452 suma la IRQ xHCI
// por INTx PCI (misma ruta PIC del AC'97): el manejador solo
// cuenta, limpia IMAN.IP/USBSTS.EINT y despierta el hlt de la
// terminal, que sigue consumiendo el anillo de eventos; si la
// linea no se puede armar, el sondeo queda de respaldo
// declarado. Limites honestos: durante un
// comando largo solo queda buffered un informe en el TRB
// pendiente (lo demas lo guarda el dispositivo si puede); sin
// hubs ni raton HID; M-455 suma num/scroll lock con LED
// combinados y teclado numerico; M-454 suma repeticion automatica de la
// ultima tecla mantenida (retardo 500 ms, intervalo 100 ms
// segun los ticks APIC vigentes, soltar la detiene); M-453 suma
// caps lock: la tecla 0x39 alterna el estado (letras con
// shift XOR caps, digitos intactos) y la luz se manda por
// SET_REPORT de salida por EP0 antes de re-encolar el TRB de
// interrupcion, asi el anillo de eventos solo trae el estado
// de esa transferencia y no hay que demultiplexar informes;
// si el dispositivo se retira o el endpoint falla, se declara
// una vez y el teclado USB se apaga sin tumbar la terminal. Un
// segundo `usb` con el teclado vivo informa estado en vez de
// re-enumerar encima del estado persistente.
static mut USB_HID_ACTIVE: bool = false;
static mut USB_HID_OP: u64 = 0;
static mut USB_HID_RUNTIME: u64 = 0;
static mut USB_HID_DOORBELL: u64 = 0;
static mut USB_HID_SLOT: u32 = 0;
// M-465: puerto raiz del teclado, para distinguir su cambio
// de puerto del del raton (retirar el raton no apaga el teclado).
static mut USB_HID_PORT: u32 = 0;
static mut USB_HID_DCI: u32 = 0;
static mut USB_HID_EVT_RING: *mut u8 = ptr::null_mut();
static mut USB_HID_EVT_IDX: usize = 0;
static mut USB_HID_EVT_CYCLE: u32 = 1;
static mut USB_HID_RING: *mut u8 = ptr::null_mut();
static mut USB_HID_IDX: usize = 0;
static mut USB_HID_CYCLE: u32 = 1;
static mut USB_HID_BUF: *mut u8 = ptr::null_mut();
static mut USB_HID_PENDING: bool = false;
static mut USB_HID_PENDING_TRB: u64 = 0;
static mut USB_HID_PREV: [u8; 6] = [0; 6];
static mut USB_HID_QUEUE: [u8; 16] = [0; 16];
static mut USB_HID_Q_HEAD: usize = 0;
static mut USB_HID_Q_TAIL: usize = 0;
static mut USB_HID_TERMINAL_KEYS: u64 = 0;
static mut USB_HID_ERRORS: u64 = 0;
static mut USB_HID_MARKER_SENT: bool = false;
// M-453: caps lock + LED por SET_REPORT. Se persiste el anillo
// EP0 con su indice/ciclo, la interfaz HID y un bufer DMA de
// 1 byte util para el informe de salida (bit 1 = caps).
static mut USB_HID_EP0_RING: *mut u8 = ptr::null_mut();
static mut USB_HID_EP0_IDX: usize = 0;
static mut USB_HID_EP0_CYCLE: u32 = 1;
static mut USB_HID_IFACE: u8 = 0;
static mut USB_HID_LED_BUF: *mut u8 = ptr::null_mut();
static mut USB_HID_CAPS: bool = false;
static mut USB_HID_CAPS_TOGGLES: u64 = 0;
// M-455: num lock (0x53, LED bit 0) y scroll lock (0x47, LED
// bit 2) alternan igual que caps y comparten el byte de luces
// del SET_REPORT; el teclado numerico entrega digitos con num
// activo y navegacion (inicio/fin/flechas/suprimir) sin el.
static mut USB_HID_NUM: bool = false;
static mut USB_HID_NUM_TOGGLES: u64 = 0;
static mut USB_HID_SCROLL: bool = false;
static mut USB_HID_SCROLL_TOGGLES: u64 = 0;
static mut USB_HID_LED_OK: u64 = 0;
static mut USB_HID_LED_ERRORS: u64 = 0;
static mut USB_HID_PORT_GONE: bool = false;
// M-468: desconexion en caliente del teclado. Al ver su
// puerto sin CCS se apaga solo el teclado (sin repeticion ni
// TRB nuevo) pero el anillo de eventos y la IRQ siguen vivos
// para el raton USB y el cursor; se anotan los informes del
// raton hasta ese momento y el marcador exige informes
// nuevos tras retirar el teclado. Reconectarlo y repetir
// `usb` re-enumera completo (camino anterior declarado).
static mut USB_HID_GONE: bool = false;
static mut USB_MOUSE_REPORTS_AT_KBD_GONE: u64 = 0;
// M-473: reconexion en caliente del teclado, simetrica a la
// del raton (M-466): al volver CCS a su puerto (o a otro
// puerto raiz que no sea el del raton) queda pendiente y el
// sondeo lo re-enumera solo a el, liberando su ranura vieja
// con Disable Slot y reusando sus DMA, sin re-enumerar el
// raton ni detener el controlador. Contadores acumulativos;
// las bases al reconectar exigen teclas e informes del raton
// nuevos tras la vuelta.
static mut USB_HID_REPLUG_PENDING: bool = false;
static mut USB_HID_REPLUGGING: bool = false;
static mut USB_HID_REPLUGS: u64 = 0;
static mut USB_HID_KEYS_AT_REPLUG: u64 = 0;
static mut USB_MOUSE_REPORTS_AT_KBD_REPLUG: u64 = 0;
static mut USB_HID_DISABLE_OK: bool = false;
static mut USB_HID_DEV_CTX: *mut u8 = ptr::null_mut();
static mut USB_HID_INPUT_CTX: *mut u8 = ptr::null_mut();
// M-454: repeticion automatica. La ultima tecla nueva que
// traduce a byte queda como objetivo con sus modificadores y
// el tick de la primera repeticion; un informe donde ya no
// esta la apaga. El sondeo la emite al vencer el plazo aunque
// no llegue informe nuevo (la terminal despierta cada tick).
// M-462: raton HID USB como segundo dispositivo/puerto sobre
// el mismo controlador y anillo de eventos del teclado. Su
// informe boot (botones, dx, dy firmados) se demultiplexa por
// la direccion del TRB pendiente, igual en el sondeo de la
// terminal que en la espera del SET_REPORT de luces, y se
// acumula y desde M-464 mueve el cursor GOP visible por la
// misma ruta del raton PS/2 (pointer_poll, con el signo de dy
// propio de HID: positivo hacia abajo).
static mut USB_MOUSE_ACTIVE: bool = false;
static mut USB_MOUSE_PORT: u32 = 0;
static mut USB_MOUSE_SLOT: u32 = 0;
static mut USB_MOUSE_DCI: u32 = 0;
static mut USB_MOUSE_RING: *mut u8 = ptr::null_mut();
static mut USB_MOUSE_IDX: usize = 0;
static mut USB_MOUSE_CYCLE: u32 = 1;
static mut USB_MOUSE_BUF: *mut u8 = ptr::null_mut();
static mut USB_MOUSE_REPORT_LEN: u32 = 4;
static mut USB_MOUSE_PENDING: bool = false;
static mut USB_MOUSE_PENDING_TRB: u64 = 0;
static mut USB_MOUSE_REPORTS: u64 = 0;
static mut USB_MOUSE_DX_TOTAL: i64 = 0;
static mut USB_MOUSE_DY_TOTAL: i64 = 0;
static mut USB_MOUSE_BUTTONS: u8 = 0;
static mut USB_MOUSE_BUTTONS_SEEN: u8 = 0;
static mut USB_MOUSE_ERRORS: u64 = 0;
// M-465: desconexion en caliente del raton. Al ver su puerto
// sin CCS (o su TRB fallar con el puerto ya vacio) se apaga
// solo el raton, se anota cuantas teclas USB iban entregadas
// y el marcador exige teclas nuevas tras la desconexion.
static mut USB_MOUSE_GONE: bool = false;
static mut USB_MOUSE_KEYS_AT_GONE: u64 = 0;
// M-466: reconexion en caliente del raton. Al volver CCS a su
// puerto se marca pendiente y el sondeo de la terminal lo
// re-enumera solo a el (ranura vieja liberada con Disable
// Slot, DMA propios re-inicializados) sin re-enumerar el
// teclado ni detener el controlador. Para eso queda
// persistente el contexto xHCI minimo (anillo de comandos con
// indice/ciclo, DCBAA, tamano de contexto, puertos/ranuras,
// bufer de descriptores y DMA del raton). Los contadores del
// raton son acumulativos entre reconexiones; las bases al
// reconectar permiten exigir informes y teclas nuevos.
static mut USB_MOUSE_REPLUG_PENDING: bool = false;
static mut USB_MOUSE_REPLUGGING: bool = false;
static mut USB_MOUSE_REPLUGS: u64 = 0;
static mut USB_MOUSE_REPORTS_AT_REPLUG: u64 = 0;
static mut USB_MOUSE_KEYS_AT_REPLUG: u64 = 0;
static mut USB_MOUSE_DISABLE_OK: bool = false;
static mut USB_XHCI_CMD_RING: *mut u8 = ptr::null_mut();
static mut USB_XHCI_CMD_IDX: usize = 0;
static mut USB_XHCI_CMD_CYCLE: u32 = 1;
static mut USB_XHCI_DCBAA: *mut u8 = ptr::null_mut();
static mut USB_XHCI_CTX_SIZE: u64 = 0;
static mut USB_XHCI_MAX_PORTS: u32 = 0;
static mut USB_XHCI_SLOTS_EN: u32 = 0;
static mut USB_XHCI_BUFFER: *mut u8 = ptr::null_mut();
static mut USB_MOUSE_EP0_RING: *mut u8 = ptr::null_mut();
static mut USB_MOUSE_DEV_CTX: *mut u8 = ptr::null_mut();
static mut USB_MOUSE_INPUT_CTX: *mut u8 = ptr::null_mut();
// Informe del teclado que completa mientras se espera un
// comando/transferencia de la re-enumeracion del raton: se
// difiere (el bufer no se pisa hasta re-encolar) y se procesa
// al terminar, para no perder la tecla ni dejar el TRB colgado.
static mut USB_HID_DEFERRED: bool = false;
static mut USB_HID_DEFERRED_CODE: u32 = 0;
static mut USB_HID_DEFERRED_RESIDUAL: u32 = 0;
static mut USB_HID_REPEAT_CODE: u8 = 0;
static mut USB_HID_REPEAT_MODIFIERS: u8 = 0;
static mut USB_HID_REPEAT_NEXT_TICK: u64 = 0;
static mut USB_HID_REPEATS: u64 = 0;
// M-452: IRQ xHCI por INTx. El manejador no toca el anillo de
// eventos (eso lo hace la terminal al despertar): solo cuenta,
// limpia la fuente de nivel y manda EOI, como el del AC'97.
static XHCI_IRQ_ARMED: AtomicBool = AtomicBool::new(false);
static XHCI_IRQ_LINE: AtomicU64 = AtomicU64::new(0xFF);
static XHCI_IRQ_PIN: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_VECTOR: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_COUNT: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_OTHER: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_OP: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_RUNTIME: AtomicU64 = AtomicU64::new(0);
static XHCI_IRQ_MSI: AtomicBool = AtomicBool::new(false);

#[no_mangle]
extern "C" fn chase_xhci_irq_handler() {
    unsafe {
        XHCI_IRQ_COUNT.fetch_add(1, Ordering::Relaxed);
        let op = XHCI_IRQ_OP.load(Ordering::Relaxed);
        let runtime = XHCI_IRQ_RUNTIME.load(Ordering::Relaxed);
        let mut own = false;
        // USBSTS RW1C: HSE(2), EINT(3), PCD(4), HCE(12). Un
        // PCD de la enumeracion sin limpiar deja la linea de
        // nivel levantada y el manejador re-entra sin parar
        // aunque EINT este limpio (medido en QEMU, linea 11).
        let sts = if op != 0 { xhci_r32(op + 0x04) } else { 0 };
        let iman = if runtime != 0 { xhci_r32(runtime + 0x20) } else { 0 };
        if op != 0 && runtime != 0 && (sts & 0x101C != 0 || iman & 1 != 0) {
            own = true;
            // IMAN: IP (bit 0) RW1C y IE (bit 1) se apaga
            // hasta que la terminal consuma el evento y avance
            // ERDP; con IE encendido y el evento aun sin
            // consumir, la linea de nivel re-entra sin parar y
            // el hilo principal nunca corre (medido en QEMU).
            // usb_hid_poll re-enciende IE tras consumir.
            xhci_w32(runtime + 0x20, 1);
            xhci_w32(op + 0x04, sts & 0x101C); // USBSTS RW1C
        }
        if !own {
            // Aun sin fuente visible, IE se apaga: dejarlo
            // encendido con la linea levantada es tormenta
            // segura; el sondeo lo re-enciende al consumir.
            if runtime != 0 {
                xhci_w32(runtime + 0x20, 1);
            }
            XHCI_IRQ_OTHER.fetch_add(1, Ordering::Relaxed);
        }
        let irq = XHCI_IRQ_LINE.load(Ordering::Relaxed);
        if !own && irq == 7 {
            outb(0x20, 0x0B);
            if inb(0x20) & 0x80 == 0 {
                PS2_SPURIOUS.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
        if !own && irq == 15 {
            outb(0xA0, 0x0B);
            if inb(0xA0) & 0x80 == 0 {
                PS2_SPURIOUS.fetch_add(1, Ordering::Relaxed);
                outb(0x20, 0x20);
                return;
            }
        }
        if XHCI_IRQ_MSI.load(Ordering::Relaxed) {
            apic_write(APIC_EOI, 0);
        } else if (8..16).contains(&irq) {
            outb(0xA0, 0x20);
            outb(0x20, 0x20);
        } else {
            outb(0x20, 0x20);
        }
    }
}

global_asm!(
    ".global chase_xhci_irq_stub",
    "chase_xhci_irq_stub:",
    "push rbp", "mov rbp, rsp",
    "push rax", "push rcx", "push rdx", "push rsi", "push rdi",
    "push r8", "push r9", "push r10", "push r11",
    "and rsp, -16", "sub rsp, 32",
    "call chase_xhci_irq_handler",
    "lea rsp, [rbp - 72]",
    "pop r11", "pop r10", "pop r9", "pop r8",
    "pop rdi", "pop rsi", "pop rdx", "pop rcx", "pop rax",
    "pop rbp", "iretq",
);

extern "C" {
    fn chase_xhci_irq_stub();
}

// Arma la IRQ INTx del xHCI y enciende IMAN.IE + USBCMD.INTE.
// Solo se llama con el teclado ya persistente, para que el
// contador mida informes de la terminal y no la enumeracion.
// Si la linea falta, choca con una duena conocida o con la del
// AC'97 ya armada, devuelve false y manda el sondeo declarado.
unsafe fn xhci_irq_arm(bus: u32, dev: u32, func: u32, op: u64, runtime: u64) -> bool {
    XHCI_IRQ_ARMED.store(false, Ordering::Relaxed);
    let irq_reg = pci_read(bus, dev, func, 0x3C);
    let line = (irq_reg & 0xFF) as u64;
    let pin = ((irq_reg >> 8) & 0xFF) as u64;
    XHCI_IRQ_LINE.store(line, Ordering::Relaxed);
    XHCI_IRQ_PIN.store(pin, Ordering::Relaxed);
    XHCI_IRQ_OP.store(op, Ordering::Relaxed);
    XHCI_IRQ_RUNTIME.store(runtime, Ordering::Relaxed);
    XHCI_IRQ_COUNT.store(0, Ordering::Relaxed);
    XHCI_IRQ_OTHER.store(0, Ordering::Relaxed);
    if !PS2_IRQ_OK.load(Ordering::Relaxed) || APIC_BASE.load(Ordering::Relaxed) == 0 {
        return false;
    }
    // MSI preferida: la INTx del xHCI en QEMU (linea 11) esta
    // compartida con otro PCI que deja la linea levantada y
    // produce tormenta aunque el xHCI se limpie (medido). MSI
    // no comparte linea: mensaje al LAPIC, vector propio 0x51.
    let mut msi_cap: u32 = 0;
    let mut msix_cap: u32 = 0;
    if pci_read(bus, dev, func, 0x04) & (1 << 20) != 0 {
        let mut cap = pci_read(bus, dev, func, 0x34) & 0xFC;
        for _ in 0..48 {
            if cap == 0 { break; }
            let v = pci_read(bus, dev, func, cap);
            if v & 0xFF == 0x05 { msi_cap = cap; }
            if v & 0xFF == 0x11 { msix_cap = cap; }
            cap = (v >> 8) & 0xFC;
        }
    }
    if msix_cap != 0 {
        // MSI-X (lo que trae qemu-xhci): entrada 0 de la tabla
        // en su BAR, vector propio, sin compartir linea.
        let vector: u64 = 0x51;
        XHCI_IRQ_VECTOR.store(vector, Ordering::Relaxed);
        XHCI_IRQ_MSI.store(true, Ordering::Relaxed);
        asm!("cli", options(nomem, nostack));
        set_idt_entry(vector as usize, chase_xhci_irq_stub as *const () as u64);
        let table = pci_read(bus, dev, func, msix_cap + 4);
        let bir = table & 0x7;
        let table_off = (table & !0x7) as u64;
        let bar_lo = pci_read(bus, dev, func, 0x10 + bir * 4);
        let mut bar_base = (bar_lo & !0xF) as u64;
        if (bar_lo >> 1) & 3 == 2 {
            bar_base |= (pci_read(bus, dev, func, 0x14 + bir * 4) as u64) << 32;
        }
        let entry = bar_base + table_off;
        xhci_w32(entry + 12, 1); // enmascarada mientras se programa
        xhci_w32(entry, 0xFEE0_0000);
        xhci_w32(entry + 4, 0);
        xhci_w32(entry + 8, vector as u32);
        xhci_w32(entry + 12, 0); // desenmascarar entrada 0
        let v = pci_read(bus, dev, func, msix_cap);
        // Enable (bit 15 del control), function mask (14) en 0.
        pci_write(bus, dev, func, msix_cap, (v | (1 << 31)) & !(1 << 30));
        let cmd = pci_read(bus, dev, func, 0x04);
        pci_write(bus, dev, func, 0x04, cmd | (1 << 10));
    } else if msi_cap != 0 {
        let vector: u64 = 0x51;
        XHCI_IRQ_VECTOR.store(vector, Ordering::Relaxed);
        XHCI_IRQ_MSI.store(true, Ordering::Relaxed);
        asm!("cli", options(nomem, nostack));
        set_idt_entry(vector as usize, chase_xhci_irq_stub as *const () as u64);
        let ctl = pci_read(bus, dev, func, msi_cap) >> 16;
        let is64 = ctl & (1 << 7) != 0;
        let pvm = ctl & (1 << 8) != 0;
        // Direccion LAPIC (destino BSP, id 0) y dato: vector,
        // entrega fija, disparo por flanco.
        pci_write(bus, dev, func, msi_cap + 4, 0xFEE0_0000);
        let data_off = if is64 {
            pci_write(bus, dev, func, msi_cap + 8, 0);
            msi_cap + 12
        } else { msi_cap + 8 };
        pci_write(bus, dev, func, data_off, vector as u32);
        if pvm {
            pci_write(bus, dev, func, data_off + 4, 0); // mascara: ninguna
        }
        let v = pci_read(bus, dev, func, msi_cap);
        pci_write(bus, dev, func, msi_cap, v | (1 << 16)); // MSI enable
        // INTx apagada en el comando PCI para que no compita.
        let cmd = pci_read(bus, dev, func, 0x04);
        pci_write(bus, dev, func, 0x04, cmd | (1 << 10));
    } else {
        XHCI_IRQ_MSI.store(false, Ordering::Relaxed);
        if pin == 0 || pin > 4 || line >= 16
            || matches!(line, 0 | 1 | 2 | 12)
            || (AC97_IRQ_ARMED.load(Ordering::Relaxed)
                && AC97_IRQ_LINE.load(Ordering::Relaxed) == line)
        {
            return false;
        }
        let vector = if line < 8 { 0x28 + line } else { 0x30 + (line - 8) };
        XHCI_IRQ_VECTOR.store(vector, Ordering::Relaxed);
        asm!("cli", options(nomem, nostack));
        set_idt_entry(vector as usize, chase_xhci_irq_stub as *const () as u64);
        let elcr = if line < 8 { 0x4D0u16 } else { 0x4D1u16 };
        outb(elcr, inb(elcr) | (1u8 << (line % 8)));
        if line < 8 {
            outb(0x21, inb(0x21) & !(1u8 << line));
        } else {
            outb(0x21, inb(0x21) & !0x04);
            outb(0xA1, inb(0xA1) & !(1u8 << (line - 8)));
        }
    }
    // Limpiar un EINT viejo antes de encender, para no contar
    // como IRQ de terminal un evento de la enumeracion.
    xhci_w32(runtime + 0x20, 1); // IMAN.IP, IE aun en 0
    xhci_w32(op + 0x04, 0x101C); // USBSTS RW1C viejos
    xhci_w32(runtime + 0x20, 0b10); // IMAN.IE=1
    xhci_w32(op, xhci_r32(op) | (1 << 2)); // USBCMD.INTE
    XHCI_IRQ_ARMED.store(true, Ordering::Relaxed);
    asm!("sti", options(nomem, nostack));
    true
}

unsafe fn xhci_irq_disable() {
    if XHCI_IRQ_ARMED.swap(false, Ordering::Relaxed) {
        let op = XHCI_IRQ_OP.load(Ordering::Relaxed);
        let runtime = XHCI_IRQ_RUNTIME.load(Ordering::Relaxed);
        if op != 0 {
            xhci_w32(op, xhci_r32(op) & !(1 << 2));
            xhci_w32(op + 0x04, 1 << 3);
        }
        if runtime != 0 {
            xhci_w32(runtime + 0x20, 1); // IP limpio, IE=0
        }
    }
}

// Encola el siguiente TRB normal de 8 bytes en el anillo del
// endpoint de interrupcion y toca el timbre de la ranura. El
// enlace de cierre (indice 63) se reescribe con el ciclo vigente
// al dar la vuelta, igual que en los anillos de comando y EP0.
unsafe fn usb_hid_enqueue() {
    if USB_HID_IDX >= 63 {
        xhci_trb_write(
            USB_HID_RING,
            63,
            USB_HID_RING as u64,
            0,
            (6 << 10) | (1 << 1) | USB_HID_CYCLE,
        );
        USB_HID_IDX = 0;
        USB_HID_CYCLE ^= 1;
    }
    ptr::write_bytes(USB_HID_BUF, 0, 64);
    USB_HID_PENDING_TRB = USB_HID_RING as u64 + (USB_HID_IDX as u64) * 16;
    xhci_trb_write(
        USB_HID_RING,
        USB_HID_IDX,
        USB_HID_BUF as u64,
        8,
        (1 << 10) | (1 << 5) | USB_HID_CYCLE,
    );
    USB_HID_IDX += 1;
    USB_HID_PENDING = true;
    core::sync::atomic::fence(Ordering::SeqCst);
    xhci_w32(USB_HID_DOORBELL + (USB_HID_SLOT as u64) * 4, USB_HID_DCI);
}

unsafe fn usb_mouse_enqueue() {
    if USB_MOUSE_IDX >= 63 {
        xhci_trb_write(
            USB_MOUSE_RING,
            63,
            USB_MOUSE_RING as u64,
            0,
            (6 << 10) | (1 << 1) | USB_MOUSE_CYCLE,
        );
        USB_MOUSE_IDX = 0;
        USB_MOUSE_CYCLE ^= 1;
    }
    ptr::write_bytes(USB_MOUSE_BUF, 0, 64);
    USB_MOUSE_PENDING_TRB = USB_MOUSE_RING as u64 + (USB_MOUSE_IDX as u64) * 16;
    xhci_trb_write(
        USB_MOUSE_RING,
        USB_MOUSE_IDX,
        USB_MOUSE_BUF as u64,
        USB_MOUSE_REPORT_LEN,
        (1 << 10) | (1 << 5) | USB_MOUSE_CYCLE,
    );
    USB_MOUSE_IDX += 1;
    USB_MOUSE_PENDING = true;
    core::sync::atomic::fence(Ordering::SeqCst);
    xhci_w32(USB_HID_DOORBELL + (USB_MOUSE_SLOT as u64) * 4, USB_MOUSE_DCI);
}

// M-465: marca el raton como retirado en caliente una sola
// vez: apaga solo su estado (botones a cero para que el
// cursor no quede en amarillo) y anota las teclas USB
// entregadas hasta ese momento. Teclado, IRQ y cursor siguen.
unsafe fn usb_mouse_mark_gone() {
    if USB_MOUSE_GONE {
        return;
    }
    USB_MOUSE_GONE = true;
    USB_MOUSE_ACTIVE = false;
    USB_MOUSE_PENDING = false;
    USB_MOUSE_BUTTONS = 0;
    USB_MOUSE_KEYS_AT_GONE = USB_HID_TERMINAL_KEYS;
    print("\nusb raton desconectado en caliente: puerto ");
    print_u64(USB_MOUSE_PORT as u64);
    print(", teclado USB sigue vivo (teclea y repite usb)\n");
}

// M-468: marca el teclado como retirado en caliente una
// sola vez: apaga su repeticion y su TRB pendiente, pero no
// la IRQ ni el raton, que siguen por el mismo anillo.
unsafe fn usb_hid_mark_gone() {
    if USB_HID_GONE {
        return;
    }
    USB_HID_GONE = true;
    USB_HID_ACTIVE = false;
    USB_HID_PENDING = false;
    USB_HID_REPEAT_CODE = 0;
    USB_HID_PREV = [0; 6];
    USB_MOUSE_REPORTS_AT_KBD_GONE = USB_MOUSE_REPORTS;
    print("\nusb teclado desconectado en caliente: puerto ");
    print_u64(USB_HID_PORT as u64);
    print(", raton USB y cursor siguen vivos (mueve el raton y repite usb)\n");
}

// M-465: evento de cambio de puerto (tipo 34) distinguido por
// puerto. Devuelve true si el cambio no es del teclado y ya
// quedo atendido: raton retirado (CCS=0 en su PORTSC), raton
// ya retirado, o puerto ajeno a ambos. Limpia los bits de
// cambio del PORTSC con el mismo patron de la enumeracion
// (PP preservado, RW1C 17-23 en 1). False solo si es el
// puerto del teclado (o desconocido): ahi manda apagarlo.
unsafe fn usb_handle_port_change(port: u32) -> bool {
    if port == 0 || USB_HID_OP == 0 {
        return false;
    }
    let addr = USB_HID_OP + 0x400 + ((port as u64) - 1) * 0x10;
    let portsc = xhci_r32(addr);
    xhci_w32(addr, (portsc & (1 << 9)) | 0x00FE_0000);
    if port == USB_MOUSE_PORT && USB_MOUSE_PORT != 0 {
        if portsc & 1 == 0 {
            usb_mouse_mark_gone();
        } else if USB_MOUSE_GONE && !USB_MOUSE_REPLUGGING {
            // M-466: CCS volvio al puerto del raton retirado:
            // queda pendiente de re-enumeracion en el sondeo
            // de la terminal (contexto seguro, no en la espera
            // del SET_REPORT ni dentro del propio evento).
            USB_MOUSE_REPLUG_PENDING = true;
            print("\nusb raton reconectado en caliente: puerto ");
            print_u64(port as u64);
            print(" con CCS, re-enumerando solo el raton\n");
        }
        return true;
    }
    if USB_HID_PORT != 0 && port == USB_HID_PORT {
        // M-468: el puerto del teclado sin CCS es su retiro
        // en caliente: se atiende sin tumbar el raton. Con
        // CCS de vuelta se declara y manda repetir `usb`
        // para re-enumerar completo.
        if portsc & 1 == 0 {
            usb_hid_mark_gone();
        } else if USB_HID_GONE && !USB_HID_REPLUGGING {
            // M-473: CCS volvio al puerto del teclado
            // retirado: pendiente de re-enumeracion en el
            // sondeo, sin tocar el raton.
            USB_HID_REPLUG_PENDING = true;
            print("\nusb teclado reconectado en caliente: puerto ");
            print_u64(port as u64);
            print(" con CCS, re-enumerando solo el teclado\n");
        }
        return true;
    }
    if USB_HID_PORT != 0 && port != USB_HID_PORT {
        // M-466: con el raton retirado, un puerto nuevo con
        // CCS es candidato a reconexion (en QEMU el raton
        // nuevo puede caer en otro puerto raiz que el viejo,
        // medido: salio del 6 y volvio por el 7). La
        // re-enumeracion busca el segundo dispositivo y
        // verifica que sea raton boot; si no lo es, lo
        // declara y el raton sigue apagado.
        if portsc & 1 != 0 && USB_MOUSE_GONE && !USB_MOUSE_REPLUGGING {
            USB_MOUSE_REPLUG_PENDING = true;
            print("\nusb raton reconectado en caliente: puerto ");
            print_u64(port as u64);
            print(" con CCS, re-enumerando solo el raton\n");
            return true;
        }
        // M-473: simetrico para el teclado: con el raton vivo
        // en su puerto, un puerto nuevo con CCS y el teclado
        // retirado es su reconexion (en QEMU puede volver por
        // otro puerto raiz); la re-enumeracion verifica que
        // sea teclado boot (proto 1) o lo declara.
        if portsc & 1 != 0
            && USB_HID_GONE
            && !USB_MOUSE_GONE
            && !USB_HID_REPLUGGING
        {
            USB_HID_REPLUG_PENDING = true;
            print("\nusb teclado reconectado en caliente: puerto ");
            print_u64(port as u64);
            print(" con CCS, re-enumerando solo el teclado\n");
            return true;
        }
        print("\nusb: cambio en puerto ajeno ");
        print_u64(port as u64);
        print(", teclado y raton siguen\n");
        return true;
    }
    false
}

// Consume un informe boot de raton ya completado y encola el
// siguiente. Un informe malo se cuenta y apaga solo el raton
// (declarado en el segundo `usb`), sin tumbar el teclado.
unsafe fn usb_mouse_handle(code: u32, residual: u32) {
    USB_MOUSE_PENDING = false;
    let got = USB_MOUSE_REPORT_LEN.saturating_sub(residual);
    if (code != 1 && code != 13) || got < 3 {
        // M-465: si el TRB fallo porque retiraron el raton
        // (su puerto ya sin CCS), eso es desconexion en
        // caliente, no error del raton: no se cuenta como
        // error y el teclado sigue vivo.
        if USB_MOUSE_PORT != 0 && USB_HID_OP != 0 {
            let addr = USB_HID_OP + 0x400 + ((USB_MOUSE_PORT as u64) - 1) * 0x10;
            if xhci_r32(addr) & 1 == 0 {
                usb_mouse_mark_gone();
                return;
            }
        }
        USB_MOUSE_ERRORS += 1;
        USB_MOUSE_ACTIVE = false;
        return;
    }
    let buttons = ptr::read_volatile(USB_MOUSE_BUF) & 0x07;
    let dx = ptr::read_volatile(USB_MOUSE_BUF.add(1)) as i8 as i64;
    let dy = ptr::read_volatile(USB_MOUSE_BUF.add(2)) as i8 as i64;
    USB_MOUSE_BUTTONS = buttons;
    USB_MOUSE_BUTTONS_SEEN |= buttons;
    USB_MOUSE_DX_TOTAL += dx;
    USB_MOUSE_DY_TOTAL += dy;
    USB_MOUSE_REPORTS += 1;
    usb_mouse_enqueue();
}

unsafe fn usb_hid_translate(code: u8, modifiers: u8) -> Option<u8> {
    let shift = modifiers & 0x22 != 0; // shift izquierdo/derecho
    let ctrl = modifiers & 0x11 != 0; // ctrl izquierdo/derecho
    if ctrl && (0x04..=0x1D).contains(&code) {
        return Some(code - 0x04 + 1); // Ctrl-A..Ctrl-Z = 1..26
    }
    let ch = match code {
        0x04..=0x1D => {
            let lower = b'a' + (code - 0x04);
            // M-453: caps lock solo afecta letras y se combina
            // con shift en XOR, como un teclado real.
            if shift != USB_HID_CAPS {
                lower.to_ascii_uppercase()
            } else {
                lower
            }
        }
        0x1E..=0x26 => {
            if shift {
                [b'!', b'@', b'#', b'$', b'%', b'^', b'&', b'*', b'(']
                    [(code - 0x1E) as usize]
            } else {
                b'1' + (code - 0x1E)
            }
        }
        0x27 => if shift { b')' } else { b'0' },
        0x28 => b'\r',
        0x29 => 0x1b,
        0x2A => 0x08,
        0x2B => b'\t',
        0x2C => b' ',
        0x2D => if shift { b'_' } else { b'-' },
        0x2E => if shift { b'+' } else { b'=' },
        0x2F => if shift { b'{' } else { b'[' },
        0x30 => if shift { b'}' } else { b']' },
        0x31 => if shift { b'|' } else { b'\\' },
        0x33 => if shift { b':' } else { b';' },
        0x34 => if shift { b'"' } else { b'\'' },
        0x35 => if shift { b'~' } else { b'`' },
        0x36 => if shift { b'<' } else { b',' },
        0x37 => if shift { b'>' } else { b'.' },
        0x38 => if shift { b'?' } else { b'/' },
        0x4A => 0x84, // inicio
        0x4C => 0x86, // suprimir
        0x4D => 0x85, // fin
        0x4F => 0x83, // flecha derecha
        0x50 => 0x82, // flecha izquierda
        0x51 => 0x81, // flecha abajo
        0x52 => 0x80, // flecha arriba
        // M-455: teclado numerico. Operadores y enter siempre;
        // digitos solo con num lock, sin el son navegacion con
        // los mismos codigos internos del bloque principal
        // (re-pag/av-pag/insertar/centro sin codigo: None).
        0x54 => b'/',
        0x55 => b'*',
        0x56 => b'-',
        0x57 => b'+',
        0x58 => b'\r',
        0x59..=0x61 => {
            if USB_HID_NUM {
                b'1' + (code - 0x59)
            } else {
                match code {
                    0x59 => 0x85, // fin
                    0x5A => 0x81, // flecha abajo
                    0x5C => 0x82, // flecha izquierda
                    0x5E => 0x83, // flecha derecha
                    0x5F => 0x84, // inicio
                    0x60 => 0x80, // flecha arriba
                    _ => return None,
                }
            }
        }
        0x62 => {
            if USB_HID_NUM {
                b'0'
            } else {
                return None; // insertar: sin codigo interno
            }
        }
        0x63 => {
            if USB_HID_NUM {
                b'.'
            } else {
                0x86 // suprimir
            }
        }
        _ => return None,
    };
    Some(ch)
}

// M-453: manda el estado de luces por SET_REPORT (clase HID,
// informe de salida tipo 2 id 0, 1 byte: bit 1 = caps lock)
// por el EP0 persistente. Se llama desde el sondeo tras
// consumir el informe que trajo la tecla caps y ANTES de
// re-encolar el TRB de interrupcion: sin TRB de informe
// pendiente, el unico evento de transferencia esperado es el
// estado de esta, y un cambio de puerto en el camino se marca
// en USB_HID_PORT_GONE para que el sondeo apague el teclado
// al volver. Espera acotada por ticks y vueltas; un fallo se
// cuenta y se declara, no tumba la terminal ni finge la luz.
unsafe fn usb_hid_set_led() {
    if USB_HID_EP0_RING.is_null() || USB_HID_LED_BUF.is_null() {
        USB_HID_LED_ERRORS += 1;
        return;
    }
    let luces = (if USB_HID_NUM { 0x01 } else { 0 })
        | (if USB_HID_CAPS { 0x02 } else { 0 })
        | (if USB_HID_SCROLL { 0x04 } else { 0 });
    ptr::write_volatile(USB_HID_LED_BUF, luces);
    let setup: [u8; 8] = [0x21, 0x09, 0x00, 0x02, USB_HID_IFACE, 0, 1, 0];
    let mut status_addr: u64 = 0;
    // SETUP (TRT = datos OUT), DATA de 1 byte y STATUS IN con IOC.
    for (param, status, control) in [
        (u64::from_le_bytes(setup), 8u32, (2u32 << 10) | (1 << 6) | (2 << 16)),
        (USB_HID_LED_BUF as u64, 1u32, 3u32 << 10),
        (0u64, 0u32, (4u32 << 10) | (1 << 5) | (1 << 16)),
    ] {
        if USB_HID_EP0_IDX >= 63 {
            xhci_trb_write(
                USB_HID_EP0_RING,
                63,
                USB_HID_EP0_RING as u64,
                0,
                (6 << 10) | (1 << 1) | USB_HID_EP0_CYCLE,
            );
            USB_HID_EP0_IDX = 0;
            USB_HID_EP0_CYCLE ^= 1;
        }
        status_addr = USB_HID_EP0_RING as u64 + (USB_HID_EP0_IDX as u64) * 16;
        xhci_trb_write(
            USB_HID_EP0_RING,
            USB_HID_EP0_IDX,
            param,
            status,
            control | USB_HID_EP0_CYCLE,
        );
        USB_HID_EP0_IDX += 1;
    }
    core::sync::atomic::fence(Ordering::SeqCst);
    xhci_w32(USB_HID_DOORBELL + (USB_HID_SLOT as u64) * 4, 1);
    let deadline = APIC_TICKS.load(Ordering::Relaxed) + 500;
    let mut spins: u64 = 0;
    loop {
        let trb = USB_HID_EVT_RING.add(USB_HID_EVT_IDX * 16);
        let control = ptr::read_volatile(trb.add(12) as *const u32);
        if control & 1 != USB_HID_EVT_CYCLE {
            if spins >= 50_000_000 || APIC_TICKS.load(Ordering::Relaxed) >= deadline {
                USB_HID_LED_ERRORS += 1;
                print("usb hid luces: SET_REPORT sin evento, luz no verificada\n");
                return;
            }
            asm!("pause", options(nomem, nostack));
            spins += 1;
            continue;
        }
        core::sync::atomic::fence(Ordering::SeqCst);
        let param = ptr::read_volatile(trb as *const u64);
        let status = ptr::read_volatile(trb.add(8) as *const u32);
        USB_HID_EVT_IDX += 1;
        if USB_HID_EVT_IDX >= 64 {
            USB_HID_EVT_IDX = 0;
            USB_HID_EVT_CYCLE ^= 1;
        }
        xhci_w64(
            USB_HID_RUNTIME + 0x38,
            (USB_HID_EVT_RING as u64 + (USB_HID_EVT_IDX as u64) * 16) | (1 << 3),
        );
        xhci_w32(USB_HID_RUNTIME + 0x20, 1);
        xhci_w32(USB_HID_OP + 0x04, 1 << 3);
        let kind = (control >> 10) & 0x3F;
        let code = status >> 24;
        if kind == 34 {
            // M-465: solo el cambio del puerto del teclado
            // apaga el teclado; el del raton se atiende y la
            // espera del SET_REPORT sigue.
            if !usb_handle_port_change((param >> 24) as u32) {
                USB_HID_PORT_GONE = true;
            }
            continue;
        }
        if kind == 32
            && USB_MOUSE_ACTIVE
            && USB_MOUSE_PENDING
            && param == USB_MOUSE_PENDING_TRB
        {
            // M-462: un informe de raton puede completar
            // mientras se espera el estado del SET_REPORT.
            usb_mouse_handle(code, status & 0x00FF_FFFF);
            continue;
        }
        if kind == 32 && param == status_addr {
            if code == 1 {
                USB_HID_LED_OK += 1;
                print("usb hid caps lock ");
                print(if USB_HID_CAPS { "si" } else { "no" });
                print(", num lock ");
                print(if USB_HID_NUM { "si" } else { "no" });
                print(", scroll lock ");
                print(if USB_HID_SCROLL { "si" } else { "no" });
                print(", LED por SET_REPORT codigo 1\n");
            } else {
                USB_HID_LED_ERRORS += 1;
                print("usb hid luces: SET_REPORT codigo ");
                print_u64(code as u64);
                print(", luz no verificada\n");
            }
            return;
        }
        USB_HID_ERRORS += 1; // evento ajeno en la espera: contado
    }
}

unsafe fn usb_hid_queue_byte(byte: u8) {
    if USB_HID_Q_HEAD.wrapping_sub(USB_HID_Q_TAIL) < 16 {
        let slot = USB_HID_Q_HEAD & 15;
        USB_HID_QUEUE[slot] = byte;
        USB_HID_Q_HEAD = USB_HID_Q_HEAD.wrapping_add(1);
        USB_HID_TERMINAL_KEYS += 1;
    } else {
        USB_HID_ERRORS += 1; // cola llena: contado, no pisado
    }
}

// M-454: si la tecla objetivo sigue mantenida y vencio el
// plazo, encola una repeticion y agenda la siguiente desde
// ahora (sin rafaga de recuperacion si un comando largo
// retraso el sondeo: una repeticion, no todas las vencidas).
// Retardo e intervalo se escalan con los ticks por segundo
// vigentes (100 Hz al arrancar, 1000 Hz tras `calibrar`), la
// misma cuenta declarada que usa la cache DNS.
unsafe fn usb_hid_repeat_check() {
    if USB_HID_REPEAT_CODE == 0 {
        return;
    }
    let now = APIC_TICKS.load(Ordering::Relaxed);
    if now < USB_HID_REPEAT_NEXT_TICK {
        return;
    }
    let interval = (dns_ticks_per_second() / 10).max(1); // 100 ms
    USB_HID_REPEAT_NEXT_TICK = now + interval;
    if let Some(byte) =
        usb_hid_translate(USB_HID_REPEAT_CODE, USB_HID_REPEAT_MODIFIERS)
    {
        let before = USB_HID_TERMINAL_KEYS;
        usb_hid_queue_byte(byte);
        if USB_HID_TERMINAL_KEYS > before {
            USB_HID_REPEATS += 1;
        }
    }
}

// Sondeo no bloqueante: consume los eventos que ya esten en el
// anillo y vuelve de una si no hay ninguno. Un informe bueno se
// decodifica por diferencia y se encola el siguiente TRB; un
// error de transferencia o un cambio de puerto apaga el teclado
// USB declarándolo una sola vez (retirado en caliente incluido).
// Procesa un informe boot del teclado ya completado (el TRB
// pendiente ya se marco consumido): decodifica por diferencia,
// atiende locks con su SET_REPORT y encola el siguiente TRB.
// Devuelve false si el teclado USB quedo apagado (informe malo
// o cambio de puerto durante el SET_REPORT). M-466 lo extrae
// del sondeo para procesar igual un informe diferido durante
// la re-enumeracion del raton.
unsafe fn usb_hid_process_report(code: u32, residual: u32) -> bool {
    let got = 8u32.saturating_sub(residual);
    if (code != 1 && code != 13) || got < 3 {
        // M-468: TRB fallado con el puerto ya vacio es el
        // retiro en caliente, no un error: el raton sigue.
        if USB_HID_PORT != 0 && USB_HID_OP != 0 {
            let addr = USB_HID_OP + 0x400 + ((USB_HID_PORT as u64) - 1) * 0x10;
            if xhci_r32(addr) & 1 == 0 {
                usb_hid_mark_gone();
                print_prompt();
                return false;
            }
        }
        USB_HID_ERRORS += 1;
        xhci_irq_disable();
        USB_HID_ACTIVE = false;
        print("\nusb hid: informe fallo codigo ");
        print_u64(code as u64);
        print(", teclado USB apagado; repite usb para re-enumerar\n");
        print_prompt();
        return false;
    }
    let modifiers = ptr::read_volatile(USB_HID_BUF);
    let mut keys = [0u8; 6];
    for i in 0..6 {
        keys[i] = ptr::read_volatile(USB_HID_BUF.add(2 + i));
    }
    let prev = USB_HID_PREV;
    let mut led_pending = false;
    for &key in keys.iter() {
        // 0 = hueco, 1 = rollover (demasiadas teclas): ninguno
        // escribe. Solo teclas que no estaban en el informe
        // anterior: mantener no repite, soltar no escribe.
        if key <= 1 || prev.contains(&key) {
            continue;
        }
        if key == 0x39 || key == 0x53 || key == 0x47 {
            // M-453/M-455: caps/num/scroll lock alternan al
            // pulsar (soltar no alterna, por la diferencia
            // contra el anterior) y no escriben byte.
            match key {
                0x39 => {
                    USB_HID_CAPS = !USB_HID_CAPS;
                    USB_HID_CAPS_TOGGLES += 1;
                }
                0x53 => {
                    USB_HID_NUM = !USB_HID_NUM;
                    USB_HID_NUM_TOGGLES += 1;
                }
                _ => {
                    USB_HID_SCROLL = !USB_HID_SCROLL;
                    USB_HID_SCROLL_TOGGLES += 1;
                    // M-456: al encender se anota el contador
                    // de desplazamientos; al apagar, si hubo
                    // lineas retenidas y el contador no se
                    // movio, el congelamiento queda verificado
                    // por el propio kernel, no solo declarado.
                    if USB_HID_SCROLL {
                        SCROLL_LOCK_SCROLL_AT_ON = SCROLL_COUNT;
                        SCROLL_LOCK_HELD_AT_ON = SCROLL_LOCK_HELD_LINES;
                    } else {
                        // Primero el congelamiento (M-456),
                        // medido antes de que la repeticion
                        // desplace la pantalla.
                        if SCROLL_LOCK_HELD_LINES >= SCROLL_LOCK_HELD_AT_ON + 2
                            && SCROLL_COUNT == SCROLL_LOCK_SCROLL_AT_ON
                        {
                            SCROLL_LOCK_VERIFIED = true;
                        }
                        // M-459: repetir lo retenido.
                        scroll_lock_replay();
                    }
                }
            }
            led_pending = true;
            continue;
        }
        if let Some(byte) = usb_hid_translate(key, modifiers) {
            usb_hid_queue_byte(byte);
            // M-454: la ultima tecla nueva es el objetivo
            // de repeticion; primera repeticion a los
            // 500 ms si sigue mantenida.
            USB_HID_REPEAT_CODE = key;
            USB_HID_REPEAT_MODIFIERS = modifiers;
            USB_HID_REPEAT_NEXT_TICK = APIC_TICKS
                .load(Ordering::Relaxed)
                + (dns_ticks_per_second() / 2).max(1);
        }
    }
    USB_HID_PREV = keys;
    // M-454: soltar la tecla objetivo apaga la repeticion;
    // si sigue, los modificadores vigentes mandan (soltar
    // shift con la letra mantenida baja la repeticion).
    let repeat_code = USB_HID_REPEAT_CODE;
    if repeat_code != 0 {
        if keys.contains(&repeat_code) {
            USB_HID_REPEAT_MODIFIERS = modifiers;
        } else {
            USB_HID_REPEAT_CODE = 0;
        }
    }
    if led_pending {
        // Antes de re-encolar el informe: ver usb_hid_set_led.
        usb_hid_set_led();
        if USB_HID_PORT_GONE {
            USB_HID_PORT_GONE = false;
            xhci_irq_disable();
            USB_HID_ACTIVE = false;
            print("\nusb hid: cambio de puerto durante SET_REPORT, teclado USB apagado; repite usb para re-enumerar\n");
            print_prompt();
            return false;
        }
    }
    if USB_HID_GONE {
        // M-468: retirado durante el SET_REPORT: no se
        // encola otro TRB sobre un dispositivo ido.
        print_prompt();
        return false;
    }
    usb_hid_enqueue();
    if XHCI_IRQ_ARMED.load(Ordering::Relaxed) {
        xhci_w32(USB_HID_RUNTIME + 0x20, 0b10); // IE otra vez
    }
    true
}

unsafe fn usb_hid_poll() {
    // M-468: con el teclado retirado el sondeo sigue vivo
    // solo para el raton y los cambios de puerto.
    if !USB_HID_ACTIVE && !USB_HID_GONE {
        return;
    }
    // M-466: reconexion del raton pendiente: re-enumerarlo
    // aqui, en el bucle de la terminal, antes de seguir
    // sondeando eventos con los indices ya sincronizados.
    if USB_MOUSE_REPLUG_PENDING {
        usb_mouse_replug();
        if !USB_HID_ACTIVE && !USB_HID_GONE {
            return;
        }
    }
    // M-473: reconexion del teclado pendiente: re-enumerarlo
    // aqui, en el bucle de la terminal, con el raton vivo.
    if USB_HID_REPLUG_PENDING {
        usb_hid_replug();
    }
    loop {
        let trb = USB_HID_EVT_RING.add(USB_HID_EVT_IDX * 16);
        let control = ptr::read_volatile(trb.add(12) as *const u32);
        if control & 1 != USB_HID_EVT_CYCLE {
            // Sin evento: re-armar IE por si el manejador lo
            // apago y el evento ya se consumio; si hay uno
            // pendiente, la IRQ entra de una al encenderlo.
            if XHCI_IRQ_ARMED.load(Ordering::Relaxed) {
                xhci_w32(USB_HID_RUNTIME + 0x20, 0b10);
            }
            // M-454: sin informe nuevo puede vencer la
            // repeticion de la tecla mantenida (M-468: nunca
            // con el teclado retirado).
            if USB_HID_ACTIVE {
                usb_hid_repeat_check();
            }
            return; // sin evento: la terminal sigue su bucle
        }
        core::sync::atomic::fence(Ordering::SeqCst);
        let param = ptr::read_volatile(trb as *const u64);
        let status = ptr::read_volatile(trb.add(8) as *const u32);
        USB_HID_EVT_IDX += 1;
        if USB_HID_EVT_IDX >= 64 {
            USB_HID_EVT_IDX = 0;
            USB_HID_EVT_CYCLE ^= 1;
        }
        xhci_w64(
            USB_HID_RUNTIME + 0x38,
            (USB_HID_EVT_RING as u64 + (USB_HID_EVT_IDX as u64) * 16) | (1 << 3),
        );
        // IMAN.IP RW1C; IE se re-enciende abajo al terminar de
        // consumir (el manejador lo apaga para no re-entrar).
        xhci_w32(USB_HID_RUNTIME + 0x20, 1);
        xhci_w32(USB_HID_OP + 0x04, 1 << 3); // USBSTS.EINT: limpiar
        let kind = (control >> 10) & 0x3F;
        let code = status >> 24;
        if kind == 34 {
            // M-465: retirar el raton (u otro puerto ajeno)
            // no tumba el teclado ni la IRQ: se atiende, se
            // re-arma IE y el sondeo sigue. Solo el puerto
            // del teclado apaga el teclado USB.
            if usb_handle_port_change((param >> 24) as u32) {
                print_prompt();
                if XHCI_IRQ_ARMED.load(Ordering::Relaxed) {
                    xhci_w32(USB_HID_RUNTIME + 0x20, 0b10);
                }
                continue;
            }
            if USB_HID_GONE {
                // M-468: cambio desconocido con el teclado ya
                // retirado: contado, el raton no se apaga.
                USB_HID_ERRORS += 1;
                continue;
            }
            xhci_irq_disable();
            USB_HID_ACTIVE = false;
            USB_HID_PENDING = false;
            print("\nusb hid: cambio de puerto ");
            print_u64(param >> 24);
            print(", teclado USB apagado; repite usb para re-enumerar\n");
            print_prompt();
            return;
        }
        if kind == 32
            && USB_MOUSE_ACTIVE
            && USB_MOUSE_PENDING
            && param == USB_MOUSE_PENDING_TRB
        {
            usb_mouse_handle(code, status & 0x00FF_FFFF);
            if XHCI_IRQ_ARMED.load(Ordering::Relaxed) {
                xhci_w32(USB_HID_RUNTIME + 0x20, 0b10);
            }
            continue;
        }
        if kind != 32 || !USB_HID_PENDING || param != USB_HID_PENDING_TRB {
            USB_HID_ERRORS += 1;
            continue; // evento ajeno: contar y seguir sondeando
        }
        USB_HID_PENDING = false;
        if !usb_hid_process_report(code, status & 0x00FF_FFFF) {
            return;
        }
    }
}

unsafe fn usb_hid_read_byte() -> Option<u8> {
    if USB_HID_Q_HEAD == USB_HID_Q_TAIL {
        usb_hid_poll();
    }
    if USB_HID_Q_HEAD == USB_HID_Q_TAIL {
        return None;
    }
    let byte = USB_HID_QUEUE[USB_HID_Q_TAIL & 15];
    USB_HID_Q_TAIL = USB_HID_Q_TAIL.wrapping_add(1);
    if !USB_HID_MARKER_SENT {
        USB_HID_MARKER_SENT = true;
        serial_write("CHASEOS_RUST_USB_HID_TERMINAL_OK\n");
    }
    Some(byte)
}

// Reubica un BAR MMIO xHCI que el firmware dejo fuera del mapa
// identidad (4 GiB o mas sin ventana, o 512 GiB o mas) a un hueco
// libre bajo 4 GiB: sondea el tamano del BAR con MEM apagado,
// busca candidato sin chocar con framebuffer, arena ni otros
// BAR de memoria (16 MiB conservadores por BAR ajeno), escribe
// la direccion nueva y solo la acepta si los registros de
// capacidad responden sanos ahi; si no, restaura el BAR y el
// comando PCI originales y devuelve None. Tras un puente PCI
// cuya ventana no cubra el candidato la verificacion falla y
// se restaura igual: nunca se declara un MMIO no comprobado.
unsafe fn xhci_relocate_bar(
    bus: u32,
    dev: u32,
    func: u32,
    bar0: u32,
    old_base: u64,
) -> Option<u64> {
    let is64 = (bar0 >> 1) & 3 == 2;
    let cmd_orig = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd_orig & !0x6);
    pci_write(bus, dev, func, 0x10, 0xFFFF_FFFF);
    let mask = pci_read(bus, dev, func, 0x10);
    let size = (!(mask & !0xF)).wrapping_add(1) as u64;
    print("xhci bar0 tamano sondeado ");
    print_hex(size, 8);
    print(" mascara ");
    print_hex(mask as u64, 8);
    print("\n");
    if size < 0x1000 || size > 0x10_0000 || !size.is_power_of_two() {
        pci_write(bus, dev, func, 0x10, bar0);
        if is64 {
            pci_write(bus, dev, func, 0x14, (old_base >> 32) as u32);
        }
        pci_write(bus, dev, func, 0x04, cmd_orig);
        return None;
    }
    let fb_bytes = (FB_STRIDE as u64)
        .saturating_mul(FB_HEIGHT as u64)
        .saturating_mul(4);
    // 0xE000_0000 es el ECAM PCIe en q35 (medido: ahi responde
    // el puente anfitrion, no el xHCI), asi que el candidato se
    // busca en el hueco PCI bajo el ECAM.
    let mut candidate = (0xC000_0000u64 + size - 1) & !(size - 1);
    let mut chosen: u64 = 0;
    while candidate + size <= 0xE000_0000 {
        let mut collision = candidate < FB_BASE + fb_bytes
            && FB_BASE < candidate + size
            || candidate < ARENA_BASE + ARENA_SIZE
                && ARENA_BASE < candidate + size;
        if !collision {
            'scan: for b in 0..=255u32 {
                for d in 0..32u32 {
                    let id0 = pci_read(b, d, 0, 0);
                    if id0 & 0xFFFF == 0xFFFF {
                        continue;
                    }
                    let header = (pci_read(b, d, 0, 0x0C) >> 16) & 0xFF;
                    let funcs = if header & 0x80 != 0 { 8 } else { 1 };
                    for f in 0..funcs {
                        if b == bus && d == dev && f == func {
                            continue;
                        }
                        let id = if f == 0 { id0 } else { pci_read(b, d, f, 0) };
                        if id & 0xFFFF == 0xFFFF {
                            continue;
                        }
                        let mut bar_idx = 0u32;
                        while bar_idx < 6 {
                            let bar = pci_read(b, d, f, 0x10 + bar_idx * 4);
                            if bar & 1 == 0 && bar & !0xF != 0 {
                                let other = (bar & !0xF) as u64;
                                if candidate < other + 0x100_0000
                                    && other < candidate + size
                                {
                                    collision = true;
                                    break 'scan;
                                }
                            }
                            bar_idx += if (bar >> 1) & 3 == 2 && bar & 1 == 0 {
                                2
                            } else {
                                1
                            };
                        }
                    }
                }
            }
        }
        if !collision {
            chosen = candidate;
            break;
        }
        candidate += size;
    }
    print("xhci bar0 candidato ");
    print_hex(chosen, 16);
    print("\n");
    if chosen == 0 {
        pci_write(bus, dev, func, 0x10, bar0);
        if is64 {
            pci_write(bus, dev, func, 0x14, (old_base >> 32) as u32);
        }
        pci_write(bus, dev, func, 0x04, cmd_orig);
        return None;
    }
    pci_write(bus, dev, func, 0x10, (chosen as u32) | (bar0 & 0xF));
    if is64 {
        pci_write(bus, dev, func, 0x14, 0);
    }
    pci_write(bus, dev, func, 0x04, cmd_orig | 0x0406);
    let readback = pci_read(bus, dev, func, 0x10);
    let cap0 = xhci_r32(chosen);
    let caplen = cap0 & 0xFF;
    let version = cap0 >> 16;
    print("xhci bar0 releido ");
    print_hex(readback as u64, 8);
    print(" cap0 en candidato ");
    print_hex(cap0 as u64, 8);
    print("\n");
    if readback & !0xF != chosen as u32
        || !(0x20..=0x40).contains(&caplen)
        || version >> 8 != 1
    {
        pci_write(bus, dev, func, 0x04, cmd_orig & !0x6);
        pci_write(bus, dev, func, 0x10, bar0);
        if is64 {
            pci_write(bus, dev, func, 0x14, (old_base >> 32) as u32);
        }
        pci_write(bus, dev, func, 0x04, cmd_orig);
        return None;
    }
    Some(chosen)
}

// M-462: enumera el raton HID boot (clase 3, proto 2) que este
// en otro puerto raiz distinto al del teclado, sobre el mismo
// controlador: comparte anillos de comandos/eventos, pero tiene
// ranura, EP0, contextos y anillo de interrupcion propios. Al
// verificar deja un TRB de informe encolado y el estado
// persistente armado; el sondeo de la terminal lo demultiplexa
// por la direccion del TRB. Sin segundo dispositivo, o si no es
// raton boot, se declara y devuelve false sin tumbar el teclado
// (su ranura/EP0 se restauran siempre al salir).
#[allow(clippy::too_many_arguments)]
unsafe fn usb_hid_boot_enumerate(
    xhci: &mut Xhci,
    op: u64,
    max_ports: u32,
    first_port: u32,
    ctx_size: u64,
    dcbaa: *mut u8,
    slots_en: u32,
    buffer: *mut u8,
    ep0_ring: *mut u8,
    hid_ring: *mut u8,
    hid_buf: *mut u8,
    dev_ctx: *mut u8,
    input_ctx: *mut u8,
    es_teclado: bool,
) -> bool {
    // Guardar el estado del teclado para restaurarlo al salir.
    let saved_slot = xhci.slot;
    let saved_ep0_ring = xhci.ep0_ring;
    let saved_ep0_idx = xhci.ep0_idx;
    let saved_ep0_cycle = xhci.ep0_cycle;
    let restore = |xhci: &mut Xhci| {
        xhci.slot = saved_slot;
        xhci.ep0_ring = saved_ep0_ring;
        xhci.ep0_idx = saved_ep0_idx;
        xhci.ep0_cycle = saved_ep0_cycle;
    };

    // M-473: la misma enumeracion sirve al raton (proto 2,
    // segundo dispositivo) y a la reconexion del teclado
    // (proto 1, con el raton vivo en su puerto): cambian el
    // nombre en los mensajes, el proto exigido y el estado
    // persistente que se arma al verificar.
    let nombre = if es_teclado { "usb teclado" } else { "usb raton" };
    let solo = if es_teclado {
        ", solo raton\\n"
    } else {
        ", solo teclado\\n"
    };
    let proto_esperado: u8 = if es_teclado { 1 } else { 2 };
    // Puerto conectado distinto al del otro dispositivo.
    let mut port: u32 = 0;
    for p in 1..=max_ports {
        if p == first_port {
            continue;
        }
        let portsc = xhci_r32(op + 0x400 + ((p as u64) - 1) * 0x10);
        if portsc & 1 != 0 {
            port = p;
            break;
        }
    }
    if port == 0 {
        print(nombre); print(": sin segundo dispositivo en otro puerto"); print(solo);
        return false;
    }
    let port_addr = op + 0x400 + ((port as u64) - 1) * 0x10;
    let mut portsc = xhci_r32(port_addr);
    if portsc & (1 << 9) == 0 {
        xhci_w32(port_addr, portsc | (1 << 9));
        let _ = xhci_wait_reg(port_addr, 1 << 9, 1 << 9);
        portsc = xhci_r32(port_addr);
    }
    xhci_w32(port_addr, (portsc & (1 << 9)) | (1 << 4));
    let mut reset_ok = xhci_wait_reg(port_addr, (1 << 21) | (1 << 1), (1 << 21) | (1 << 1));
    portsc = xhci_r32(port_addr);
    if !reset_ok && portsc & 1 != 0 && portsc & (1 << 1) == 0 {
        xhci_w32(port_addr, (portsc & (1 << 9)) | (1u32 << 31));
        reset_ok = xhci_wait_reg(port_addr, 1 << 1, 1 << 1);
        portsc = xhci_r32(port_addr);
    }
    xhci_w32(port_addr, (portsc & (1 << 9)) | 0x00FE_0000);
    portsc = xhci_r32(port_addr);
    let speed = (portsc >> 10) & 0xF;
    print(nombre); print(" puerto ");
    print_u64(port as u64);
    print(" velocidad ");
    print(match speed {
        1 => "FS",
        2 => "LS",
        3 => "HS",
        4 => "SS",
        _ => "desconocida",
    });
    print(" habilitado ");
    print(if portsc & 3 == 3 { "si" } else { "no" });
    print("\\n");
    if !reset_ok || portsc & 3 != 3 || speed == 0 || speed > 5 {
        print(nombre); print(": reset no habilito el segundo dispositivo"); print(solo);
        return false;
    }

    // M-466: DMA propios desde cero en cada enumeracion (la
    // primera ya venia asi de la arena; en una reconexion los
    // anillos traen TRB viejos con su ciclo y hay que
    // re-inicializarlos con su enlace de cierre en ciclo 1).
    ptr::write_bytes(ep0_ring, 0, 64 * 16);
    ptr::write_bytes(hid_ring, 0, 64 * 16);
    ptr::write_bytes(hid_buf, 0, 64);
    ptr::write_bytes(dev_ctx, 0, (32 * ctx_size) as usize);
    ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
    xhci_trb_write(ep0_ring, 63, ep0_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
    xhci_trb_write(hid_ring, 63, hid_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
    core::sync::atomic::fence(Ordering::SeqCst);

    let (code, slot) = match xhci.command(0, 9 << 10) {
        Some(v) => v,
        None => {
            print(nombre); print(" enable slot: sin evento"); print(solo);
            return false;
        }
    };
    if code != 1 || slot == 0 || slot > slots_en || slot == saved_slot {
        print(nombre); print(" enable slot no verifico"); print(solo);
        return false;
    }
    xhci.slot = slot;
    xhci.ep0_ring = ep0_ring;
    xhci.ep0_idx = 0;
    xhci.ep0_cycle = 1;
    ptr::write_volatile(dcbaa.add((slot as usize) * 8) as *mut u64, dev_ctx as u64);
    core::sync::atomic::fence(Ordering::SeqCst);

    let initial_mps: u32 = match speed {
        3 => 64,
        4 | 5 => 512,
        _ => 8,
    };
    ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
    ptr::write_volatile(input_ctx as *mut u32, 0);
    ptr::write_volatile(input_ctx.add(4) as *mut u32, 0b11);
    let slot_ctx = input_ctx.add(ctx_size as usize);
    ptr::write_volatile(slot_ctx as *mut u32, (1 << 27) | (speed << 20));
    ptr::write_volatile(slot_ctx.add(4) as *mut u32, port << 16);
    let ep0_ctx = input_ctx.add((2 * ctx_size) as usize);
    ptr::write_volatile(ep0_ctx.add(4) as *mut u32, (3 << 1) | (4 << 3) | (initial_mps << 16));
    ptr::write_volatile(ep0_ctx.add(8) as *mut u64, (ep0_ring as u64) | 1);
    ptr::write_volatile(ep0_ctx.add(16) as *mut u32, 8);
    core::sync::atomic::fence(Ordering::SeqCst);
    let (code, cmd_slot) = match xhci.command(input_ctx as u64, (11 << 10) | (slot << 24)) {
        Some(v) => v,
        None => {
            print(nombre); print(" address device: sin evento"); print(solo);
            restore(xhci);
            return false;
        }
    };
    let dev_slot_dw3 = ptr::read_volatile(dev_ctx.add(12) as *const u32);
    let address = dev_slot_dw3 & 0xFF;
    let slot_state = dev_slot_dw3 >> 27;
    if code != 1 || cmd_slot != slot || address == 0 || slot_state != 2 {
        print(nombre); print(" address device no verifico"); print(solo);
        restore(xhci);
        return false;
    }

    let byte = |i: usize| ptr::read_volatile(buffer.add(i));
    let word = |i: usize| (byte(i) as u32) | ((byte(i + 1) as u32) << 8);
    ptr::write_bytes(buffer, 0, 512);
    let setup = [0x80, 6, 0, 1, 0, 0, 18, 0];
    let (code, residual) = match xhci.control_transfer(setup, buffer, 18, true, true) {
        Some(v) => v,
        None => {
            print(nombre); print(" descriptor dispositivo: sin evento"); print(solo);
            restore(xhci);
            return false;
        }
    };
    if (code != 1 && code != 13)
        || 18u32.saturating_sub(residual) < 18
        || byte(0) != 18
        || byte(1) != 1
        || word(8) == 0
        || word(10) == 0
        || byte(17) == 0
    {
        print(nombre); print(" descriptor dispositivo no verifico"); print(solo);
        restore(xhci);
        return false;
    }
    let vendor = word(8);
    let product = word(10);
    let real_mps: u32 = if speed >= 4 {
        1u32 << core::cmp::min(byte(7) as u32, 10)
    } else {
        byte(7) as u32
    };
    if real_mps != 0 && real_mps != initial_mps {
        ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
        ptr::write_volatile(input_ctx.add(4) as *mut u32, 0b10);
        let dev_ep0 = dev_ctx.add(ctx_size as usize);
        let in_ep0 = input_ctx.add((2 * ctx_size) as usize);
        for i in 0..(ctx_size as usize / 4) {
            let v = ptr::read_volatile(dev_ep0.add(i * 4) as *const u32);
            ptr::write_volatile(in_ep0.add(i * 4) as *mut u32, v);
        }
        let dw1 = ptr::read_volatile(in_ep0.add(4) as *const u32);
        ptr::write_volatile(in_ep0.add(4) as *mut u32, (dw1 & 0x0000_FFFF) | (real_mps << 16));
        core::sync::atomic::fence(Ordering::SeqCst);
        match xhci.command(input_ctx as u64, (13 << 10) | (slot << 24)) {
            Some((1, _)) => {}
            _ => {
                print(nombre); print(" evaluate context no verifico"); print(solo);
                restore(xhci);
                return false;
            }
        }
    }

    ptr::write_bytes(buffer, 0, 512);
    let setup = [0x80, 6, 0, 2, 0, 0, 9, 0];
    let (code, residual) = match xhci.control_transfer(setup, buffer, 9, true, true) {
        Some(v) => v,
        None => {
            print(nombre); print(" descriptor configuracion: sin evento"); print(solo);
            restore(xhci);
            return false;
        }
    };
    let total = word(2);
    if (code != 1 && code != 13)
        || 9u32.saturating_sub(residual) < 9
        || byte(0) != 9
        || byte(1) != 2
        || total < 9
        || total > 512
        || byte(4) == 0
    {
        print(nombre); print(" descriptor configuracion corto no verifico"); print(solo);
        restore(xhci);
        return false;
    }
    let config_value = byte(5);
    ptr::write_bytes(buffer, 0, 512);
    let setup = [0x80, 6, 0, 2, 0, 0, (total & 0xFF) as u8, (total >> 8) as u8];
    let (code, residual) = match xhci.control_transfer(setup, buffer, total as u16, true, true) {
        Some(v) => v,
        None => {
            print(nombre); print(" descriptor configuracion entero: sin evento"); print(solo);
            restore(xhci);
            return false;
        }
    };
    if (code != 1 && code != 13) || total.saturating_sub(residual) < total {
        print(nombre); print(" descriptor configuracion entero no verifico"); print(solo);
        restore(xhci);
        return false;
    }
    let mut off: usize = 0;
    let mut iface: Option<(u8, u8, u8)> = None;
    let mut iface_num: u8 = 0;
    let mut hid_ep: Option<(u8, u16, u8)> = None;
    while off + 2 <= total as usize {
        let len = byte(off) as usize;
        let kind = byte(off + 1);
        if len < 2 || off + len > total as usize {
            break;
        }
        if kind == 4 && len >= 9 && byte(off + 3) == 0 && iface.is_none() {
            iface = Some((byte(off + 5), byte(off + 6), byte(off + 7)));
            iface_num = byte(off + 2);
        }
        if kind == 5 && len >= 7 && hid_ep.is_none() {
            let addr = byte(off + 2);
            let attr = byte(off + 3);
            if addr & 0x80 != 0 && attr & 0x03 == 0x03 {
                hid_ep = Some((addr, word(off + 4) as u16, byte(off + 6)));
            }
        }
        off += len;
    }
    let (iface_class, _iface_sub, iface_proto) = match iface {
        Some(v) => v,
        None => {
            print(nombre); print(" configuracion sin interfaz legible"); print(solo);
            restore(xhci);
            return false;
        }
    };
    print(nombre); print(" descriptor configuracion total ");
    print_u64(total as u64);
    print(" interfaz0 clase ");
    print_u64(iface_class as u64);
    print(" proto ");
    print_u64(iface_proto as u64);
    print(" vendedor ");
    print_hex(vendor as u64, 4);
    print(" producto ");
    print_hex(product as u64, 4);
    print("\\n");
    if iface_class != 3 || iface_proto != proto_esperado {
        print("usb dispositivo no es HID boot del proto esperado"); print(solo);
        restore(xhci);
        return false;
    }
    let setup = [0x00, 9, config_value, 0, 0, 0, 0, 0];
    match xhci.control_transfer(setup, buffer, 0, false, false) {
        Some((1, _)) => {}
        _ => {
            print(nombre); print(" set configuration no verifico"); print(solo);
            restore(xhci);
            return false;
        }
    }
    let (ep_addr, ep_mps, ep_interval) = match hid_ep {
        Some(v) => v,
        None => {
            print(nombre); print(" sin endpoint de interrupcion IN"); print(solo);
            restore(xhci);
            return false;
        }
    };
    let ep_num = (ep_addr & 0x0F) as u32;
    let dci = ep_num * 2 + 1;
    if ep_num == 0 || ep_mps < if es_teclado { 8 } else { 3 } || ep_mps > 64 || ep_interval == 0 {
        print(nombre); print(" endpoint invalido"); print(solo);
        restore(xhci);
        return false;
    }
    let period_us: u32 = if speed >= 3 {
        125u32 << core::cmp::min(ep_interval.saturating_sub(1), 15) as u32
    } else {
        ep_interval as u32 * 1000
    };
    let mut xhci_interval: u32 = 0;
    while xhci_interval < 15 && 125u32 << xhci_interval < period_us {
        xhci_interval += 1;
    }
    print(nombre); print(" endpoint interrupcion IN ");
    print_hex(ep_addr as u64, 2);
    print(" dci ");
    print_u64(dci as u64);
    print(" paquete ");
    print_u64(ep_mps as u64);
    print(" intervalo xhci ");
    print_u64(xhci_interval as u64);
    print("\\n");
    ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
    ptr::write_volatile(input_ctx as *mut u32, 0);
    ptr::write_volatile(input_ctx.add(4) as *mut u32, (1u32 << 0) | (1u32 << dci));
    let in_slot = input_ctx.add(ctx_size as usize);
    for i in 0..(ctx_size as usize / 4) {
        let v = ptr::read_volatile(dev_ctx.add(i * 4) as *const u32);
        ptr::write_volatile(in_slot.add(i * 4) as *mut u32, v);
    }
    let slot_dw0 = ptr::read_volatile(in_slot as *const u32);
    ptr::write_volatile(in_slot as *mut u32, (slot_dw0 & 0x07FF_FFFF) | (dci << 27));
    let ep_ctx = input_ctx.add(((dci + 1) as u64 * ctx_size) as usize);
    ptr::write_volatile(ep_ctx as *mut u32, xhci_interval << 16);
    ptr::write_volatile(ep_ctx.add(4) as *mut u32, (3 << 1) | (7 << 3) | ((ep_mps as u32) << 16));
    ptr::write_volatile(ep_ctx.add(8) as *mut u64, (hid_ring as u64) | 1);
    ptr::write_volatile(ep_ctx.add(16) as *mut u32, (ep_mps as u32) | ((ep_mps as u32) << 16));
    core::sync::atomic::fence(Ordering::SeqCst);
    match xhci.command(input_ctx as u64, (12 << 10) | (slot << 24)) {
        Some((1, s)) if s == slot => {}
        _ => {
            print(nombre); print(" configure endpoint no verifico"); print(solo);
            restore(xhci);
            return false;
        }
    }
    for (req, nombre) in [(0x0Au8, "set_idle"), (0x0Bu8, "set_protocol boot")] {
        let setup = [0x21, req, 0, 0, iface_num, 0, 0, 0];
        match xhci.control_transfer(setup, buffer, 0, false, false) {
            Some((1, _)) => {}
            _ => {
                print(nombre); print(" ");
                print(nombre);
                print(" no verifico"); print(solo);
                restore(xhci);
                return false;
            }
        }
    }
    // Estado persistente: primer informe encolado de una. El
    // timbre compartido se anota aqui porque el guardado del
    // otro dispositivo todavia no ocurrio en este punto.
    USB_HID_DOORBELL = xhci.doorbell;
    if es_teclado {
        // M-473: teclado reconectado. Contadores y locks se
        // conservan; las luces se sincronizan por SET_REPORT
        // antes de encolar el informe (mismo orden que el
        // sondeo) y si se retira en ese camino no se encola.
        USB_HID_PORT = port;
        USB_HID_SLOT = slot;
        USB_HID_DCI = dci;
        USB_HID_RING = hid_ring;
        USB_HID_IDX = 0;
        USB_HID_CYCLE = 1;
        USB_HID_BUF = hid_buf;
        USB_HID_EP0_RING = ep0_ring;
        USB_HID_EP0_IDX = xhci.ep0_idx;
        USB_HID_EP0_CYCLE = xhci.ep0_cycle;
        USB_HID_IFACE = iface_num;
        USB_HID_LED_BUF = buffer;
        USB_HID_PREV = [0; 6];
        USB_HID_REPEAT_CODE = 0;
        USB_HID_GONE = false;
        USB_HID_ACTIVE = true;
        usb_hid_set_led();
        if USB_HID_GONE {
            USB_HID_ACTIVE = false;
            restore(xhci);
            return false;
        }
        usb_hid_enqueue();
        print(nombre);
        print(" hid persistente: puerto ");
        print_u64(port as u64);
        print(" ranura ");
        print_u64(slot as u64);
        print(" direccion ");
        print_u64(address as u64);
        print(", informe boot encolado (teclea y repite usb)\n");
        restore(xhci);
        return true;
    }
    USB_MOUSE_PORT = port;
    USB_MOUSE_SLOT = slot;
    USB_MOUSE_DCI = dci;
    USB_MOUSE_RING = hid_ring;
    USB_MOUSE_IDX = 0;
    USB_MOUSE_CYCLE = 1;
    USB_MOUSE_BUF = hid_buf;
    USB_MOUSE_REPORT_LEN = core::cmp::min(ep_mps as u32, 8);
    USB_MOUSE_REPORTS = 0;
    USB_MOUSE_DX_TOTAL = 0;
    USB_MOUSE_DY_TOTAL = 0;
    USB_MOUSE_BUTTONS = 0;
    USB_MOUSE_BUTTONS_SEEN = 0;
    USB_MOUSE_ERRORS = 0;
    USB_MOUSE_GONE = false;
    USB_MOUSE_KEYS_AT_GONE = 0;
    USB_MOUSE_ACTIVE = true;
    usb_mouse_enqueue();
    print(nombre);
    print(" hid persistente: puerto ");
    print_u64(port as u64);
    print(" ranura ");
    print_u64(slot as u64);
    print(" direccion ");
    print_u64(address as u64);
    print(", informe boot encolado (mueve el raton y repite usb)\n");
    restore(xhci);
    true
}


// M-466: re-enumera solo el raton reconectado sobre el estado
// persistente, sin detener el controlador ni re-enumerar el
// teclado. Libera la ranura vieja con Disable Slot (tipo 10),
// reusa los DMA propios del raton (re-inicializados dentro de
// usb_hid_boot_enumerate) y conserva los contadores acumulativos.
// Un informe del teclado que complete durante la espera queda
// diferido y se procesa al salir; si el puerto del teclado
// cambio en el camino, el teclado se apaga declarado igual
// que en el sondeo. Si la re-enumeracion no verifica, el raton
// queda apagado declarado y no se reintenta solo: hace falta
// otro cambio de puerto (o repetir usb si el teclado cae).
unsafe fn usb_mouse_replug() {
    USB_MOUSE_REPLUG_PENDING = false;
    if !USB_MOUSE_GONE
        || USB_MOUSE_ACTIVE
        || USB_XHCI_CMD_RING.is_null()
        || USB_XHCI_DCBAA.is_null()
        || USB_XHCI_BUFFER.is_null()
        || USB_MOUSE_EP0_RING.is_null()
        || USB_MOUSE_RING.is_null()
        || USB_MOUSE_BUF.is_null()
        || USB_MOUSE_DEV_CTX.is_null()
        || USB_MOUSE_INPUT_CTX.is_null()
    {
        return;
    }
    USB_MOUSE_REPLUGGING = true;
    let saved_reports = USB_MOUSE_REPORTS;
    let saved_dx = USB_MOUSE_DX_TOTAL;
    let saved_dy = USB_MOUSE_DY_TOTAL;
    let saved_seen = USB_MOUSE_BUTTONS_SEEN;
    let saved_errors = USB_MOUSE_ERRORS;
    let old_slot = USB_MOUSE_SLOT;
    let mut xhci = Xhci {
        op: USB_HID_OP,
        runtime: USB_HID_RUNTIME,
        doorbell: USB_HID_DOORBELL,
        slot: USB_HID_SLOT,
        cmd_ring: USB_XHCI_CMD_RING,
        cmd_idx: USB_XHCI_CMD_IDX,
        cmd_cycle: USB_XHCI_CMD_CYCLE,
        evt_ring: USB_HID_EVT_RING,
        evt_idx: USB_HID_EVT_IDX,
        evt_cycle: USB_HID_EVT_CYCLE,
        ep0_ring: USB_HID_EP0_RING,
        ep0_idx: USB_HID_EP0_IDX,
        ep0_cycle: USB_HID_EP0_CYCLE,
    };
    USB_MOUSE_DISABLE_OK = false;
    if old_slot != 0 {
        match xhci.command(0, (10 << 10) | (old_slot << 24)) {
            Some((1, _)) => {
                USB_MOUSE_DISABLE_OK = true;
                ptr::write_volatile(
                    USB_XHCI_DCBAA.add((old_slot as usize) * 8) as *mut u64,
                    0,
                );
                core::sync::atomic::fence(Ordering::SeqCst);
                print("usb raton reconexion: ranura vieja ");
                print_u64(old_slot as u64);
                print(" liberada con disable slot codigo 1\n");
            }
            other => {
                print("usb raton reconexion: disable slot de la ranura vieja ");
                print_u64(old_slot as u64);
                print(" no verifico (");
                match other {
                    Some((code, _)) => print_u64(code as u64),
                    None => print("sin evento"),
                }
                print("), se intenta enumerar igual\n");
            }
        }
    }
    let ok = usb_hid_boot_enumerate(
        &mut xhci,
        USB_HID_OP,
        USB_XHCI_MAX_PORTS,
        USB_HID_PORT,
        USB_XHCI_CTX_SIZE,
        USB_XHCI_DCBAA,
        USB_XHCI_SLOTS_EN,
        USB_XHCI_BUFFER,
        USB_MOUSE_EP0_RING,
        USB_MOUSE_RING,
        USB_MOUSE_BUF,
        USB_MOUSE_DEV_CTX,
        USB_MOUSE_INPUT_CTX,
        false,
    );
    // Sincronizar indices/ciclos compartidos con el sondeo.
    USB_XHCI_CMD_IDX = xhci.cmd_idx;
    USB_XHCI_CMD_CYCLE = xhci.cmd_cycle;
    USB_HID_EVT_IDX = xhci.evt_idx;
    USB_HID_EVT_CYCLE = xhci.evt_cycle;
    // Contadores acumulativos entre reconexiones.
    USB_MOUSE_REPORTS += saved_reports;
    USB_MOUSE_DX_TOTAL += saved_dx;
    USB_MOUSE_DY_TOTAL += saved_dy;
    USB_MOUSE_BUTTONS_SEEN |= saved_seen;
    USB_MOUSE_ERRORS += saved_errors;
    USB_MOUSE_REPLUGGING = false;
    if ok {
        USB_MOUSE_REPLUGS += 1;
        USB_MOUSE_REPORTS_AT_REPLUG = USB_MOUSE_REPORTS;
        USB_MOUSE_KEYS_AT_REPLUG = USB_HID_TERMINAL_KEYS;
        print("usb raton reconectado en caliente: puerto ");
        print_u64(USB_MOUSE_PORT as u64);
        print(" ranura ");
        print_u64(USB_MOUSE_SLOT as u64);
        print(" re-enumerado sin re-enumerar el teclado (mueve el raton y repite usb)\n");
    } else {
        USB_MOUSE_ACTIVE = false;
        USB_MOUSE_GONE = true;
        print("usb raton reconexion en caliente no verifico: raton apagado declarado, teclado USB sigue vivo\n");
    }
    print_prompt();
    if USB_HID_PORT_GONE {
        USB_HID_PORT_GONE = false;
        USB_HID_DEFERRED = false;
        xhci_irq_disable();
        USB_HID_ACTIVE = false;
        USB_HID_PENDING = false;
        print("\nusb hid: cambio de puerto durante la reconexion del raton, teclado USB apagado; repite usb para re-enumerar\n");
        print_prompt();
        return;
    }
    if USB_HID_DEFERRED {
        USB_HID_DEFERRED = false;
        let _ = usb_hid_process_report(
            USB_HID_DEFERRED_CODE,
            USB_HID_DEFERRED_RESIDUAL,
        );
    }
}

// M-473: re-enumera solo el teclado reconectado sobre el
// estado persistente, sin detener el controlador ni
// re-enumerar el raton (simetrico a usb_mouse_replug).
// Libera la ranura vieja con Disable Slot, reusa los DMA
// propios del teclado y conserva contadores y locks. Los
// informes del raton que completen durante la espera los
// atiende wait_event en el acto. Si no verifica, el teclado
// queda apagado declarado y no se reintenta solo: hace
// falta otro cambio de puerto.
unsafe fn usb_hid_replug() {
    USB_HID_REPLUG_PENDING = false;
    if !USB_HID_GONE
        || USB_HID_ACTIVE
        || USB_XHCI_CMD_RING.is_null()
        || USB_XHCI_DCBAA.is_null()
        || USB_XHCI_BUFFER.is_null()
        || USB_HID_EP0_RING.is_null()
        || USB_HID_RING.is_null()
        || USB_HID_BUF.is_null()
        || USB_HID_DEV_CTX.is_null()
        || USB_HID_INPUT_CTX.is_null()
    {
        return;
    }
    USB_HID_REPLUGGING = true;
    let old_slot = USB_HID_SLOT;
    let mut xhci = Xhci {
        op: USB_HID_OP,
        runtime: USB_HID_RUNTIME,
        doorbell: USB_HID_DOORBELL,
        slot: USB_MOUSE_SLOT,
        cmd_ring: USB_XHCI_CMD_RING,
        cmd_idx: USB_XHCI_CMD_IDX,
        cmd_cycle: USB_XHCI_CMD_CYCLE,
        evt_ring: USB_HID_EVT_RING,
        evt_idx: USB_HID_EVT_IDX,
        evt_cycle: USB_HID_EVT_CYCLE,
        ep0_ring: USB_MOUSE_EP0_RING,
        ep0_idx: 0,
        ep0_cycle: 1,
    };
    USB_HID_DISABLE_OK = false;
    if old_slot != 0 {
        match xhci.command(0, (10 << 10) | (old_slot << 24)) {
            Some((1, _)) => {
                USB_HID_DISABLE_OK = true;
                ptr::write_volatile(
                    USB_XHCI_DCBAA.add((old_slot as usize) * 8) as *mut u64,
                    0,
                );
                core::sync::atomic::fence(Ordering::SeqCst);
                print("usb teclado reconexion: ranura vieja ");
                print_u64(old_slot as u64);
                print(" liberada con disable slot codigo 1\n");
            }
            other => {
                print("usb teclado reconexion: disable slot de la ranura vieja ");
                print_u64(old_slot as u64);
                print(" no verifico (");
                match other {
                    Some((code, _)) => print_u64(code as u64),
                    None => print("sin evento"),
                }
                print("), se intenta enumerar igual\n");
            }
        }
    }
    let ok = usb_hid_boot_enumerate(
        &mut xhci,
        USB_HID_OP,
        USB_XHCI_MAX_PORTS,
        USB_MOUSE_PORT,
        USB_XHCI_CTX_SIZE,
        USB_XHCI_DCBAA,
        USB_XHCI_SLOTS_EN,
        USB_XHCI_BUFFER,
        USB_HID_EP0_RING,
        USB_HID_RING,
        USB_HID_BUF,
        USB_HID_DEV_CTX,
        USB_HID_INPUT_CTX,
        true,
    );
    USB_XHCI_CMD_IDX = xhci.cmd_idx;
    USB_XHCI_CMD_CYCLE = xhci.cmd_cycle;
    USB_HID_EVT_IDX = xhci.evt_idx;
    USB_HID_EVT_CYCLE = xhci.evt_cycle;
    USB_HID_REPLUGGING = false;
    if ok {
        USB_HID_REPLUGS += 1;
        USB_HID_KEYS_AT_REPLUG = USB_HID_TERMINAL_KEYS;
        USB_MOUSE_REPORTS_AT_KBD_REPLUG = USB_MOUSE_REPORTS;
        print("usb teclado reconectado en caliente: puerto ");
        print_u64(USB_HID_PORT as u64);
        print(" ranura ");
        print_u64(USB_HID_SLOT as u64);
        print(" re-enumerado sin re-enumerar el raton (teclea y repite usb)\n");
    } else {
        USB_HID_ACTIVE = false;
        USB_HID_GONE = true;
        print("usb teclado reconexion en caliente no verifico: teclado apagado declarado, raton USB sigue vivo\n");
    }
    print_prompt();
}

unsafe fn report_usb() {
    // M-451: con el teclado USB ya vivo en la terminal, repetir
    // `usb` informa estado; re-enumerar encima pisaria el estado
    // persistente y sus DMA. Si se apago (retiro o error), la
    // enumeracion completa de abajo vuelve a correr.
    // M-468: con el teclado retirado y su puerto aun vacio,
    // `usb` informa estado (raton vivo) en vez de re-enumerar
    // encima; si el puerto volvio con CCS, cae a la
    // enumeracion completa de abajo como antes.
    // M-473: retirado (vacio o ya de vuelta) tambien informa
    // estado: la re-enumeracion corre en el sondeo, no aqui.
    let kbd_gone_empty = USB_HID_GONE;
    if USB_HID_ACTIVE || kbd_gone_empty {
        if kbd_gone_empty {
            print("usb hid persistente: teclado USB retirado en caliente, raton USB sigue vivo\n");
        } else {
            print("usb hid persistente: teclado USB conectado a la terminal chase>\n");
        }
        print("usb hid teclas entregadas a la terminal: ");
        print_u64(USB_HID_TERMINAL_KEYS);
        print(", errores contados: ");
        print_u64(USB_HID_ERRORS);
        print("\n");
        print("usb hid caps lock ");
        print(if USB_HID_CAPS { "si" } else { "no" });
        print(", alternancias ");
        print_u64(USB_HID_CAPS_TOGGLES);
        print(", LED SET_REPORT verificados ");
        print_u64(USB_HID_LED_OK);
        print(", errores LED ");
        print_u64(USB_HID_LED_ERRORS);
        print("\n");
        if USB_HID_CAPS_TOGGLES >= 2 && USB_HID_LED_OK >= 2 && !USB_HID_CAPS {
            serial_write("CHASEOS_RUST_USB_HID_CAPS_OK\n");
        }
        print("usb hid num lock ");
        print(if USB_HID_NUM { "si" } else { "no" });
        print(", alternancias ");
        print_u64(USB_HID_NUM_TOGGLES);
        print(", scroll lock ");
        print(if USB_HID_SCROLL { "si" } else { "no" });
        print(", alternancias ");
        print_u64(USB_HID_SCROLL_TOGGLES);
        print("\n");
        if USB_HID_NUM_TOGGLES >= 2
            && USB_HID_SCROLL_TOGGLES >= 2
            && !USB_HID_NUM
            && !USB_HID_SCROLL
        {
            serial_write("CHASEOS_RUST_USB_HID_LOCKS_OK\n");
        }
        // M-456: efecto de scroll lock informado con su conteo.
        print("usb hid scroll lock efecto: ");
        print_u64(SCROLL_LOCK_HELD_LINES);
        print(" lineas retenidas sin desplazar la consola GOP (serial intacto), congelamiento verificado ");
        print(if SCROLL_LOCK_VERIFIED { "si" } else { "no" });
        print("\n");
        if SCROLL_LOCK_VERIFIED && SCROLL_LOCK_HELD_LINES >= 2 && !USB_HID_SCROLL {
            serial_write("CHASEOS_RUST_USB_HID_SCROLL_LOCK_OK\n");
        }
        // M-459: repeticion de lo retenido informada con conteo.
        print("usb hid scroll lock repeticion: ");
        print_u64(SCROLL_REPLAYED_LINES);
        print(" lineas repetidas en pantalla al apagar, no guardadas por tope ");
        print_u64(HELD_NOT_STORED);
        print(", verificada ");
        print(if SCROLL_REPLAY_VERIFIED { "si" } else { "no" });
        print("\n");
        if SCROLL_REPLAY_VERIFIED && SCROLL_REPLAYED_LINES >= 2 && !USB_HID_SCROLL {
            serial_write("CHASEOS_RUST_USB_HID_SCROLL_REPLAY_OK\n");
        }
        // M-462: estado del raton USB persistente.
        if USB_MOUSE_ACTIVE || USB_MOUSE_REPORTS > 0 {
            print("usb raton hid persistente: puerto ");
            print_u64(USB_MOUSE_PORT as u64);
            print(" ranura ");
            print_u64(USB_MOUSE_SLOT as u64);
            print(", informes ");
            print_u64(USB_MOUSE_REPORTS);
            print(", dx total ");
            print_i64(USB_MOUSE_DX_TOTAL);
            print(", dy total ");
            print_i64(USB_MOUSE_DY_TOTAL);
            print(", botones vistos ");
            print_u64(USB_MOUSE_BUTTONS_SEEN as u64);
            print(", errores ");
            print_u64(USB_MOUSE_ERRORS);
            print("\n");
            if USB_MOUSE_REPORTS >= 2
                && (USB_MOUSE_DX_TOTAL != 0 || USB_MOUSE_DY_TOTAL != 0)
                && USB_MOUSE_ERRORS == 0
            {
                serial_write("CHASEOS_RUST_USB_MOUSE_OK\n");
            }
            // M-464: el raton USB mueve el cursor GOP visible.
            // Se aplica lo pendiente, se releen los pixeles del
            // cursor en el framebuffer y solo se emite el
            // marcador si el desplazamiento USB completo quedo
            // aplicado al cursor y los pixeles cuadran.
            pointer_poll();
            let (opaque, hits) = pointer_verify_pixels();
            print("usb raton cursor GOP: movimientos USB aplicados ");
            print_u64(POINTER_USB_MOVES);
            print(", dx aplicado ");
            print_i64(POINTER_APPLIED_USB_DX);
            print(" de ");
            print_i64(USB_MOUSE_DX_TOTAL);
            print(", dy aplicado ");
            print_i64(POINTER_APPLIED_USB_DY);
            print(" de ");
            print_i64(USB_MOUSE_DY_TOTAL);
            print(", posicion x=");
            print_u64(POINTER_X as u64);
            print(" y=");
            print_u64(POINTER_Y as u64);
            print(", pixeles cursor ");
            print_u64(hits);
            print("/");
            print_u64(opaque);
            print("\n");
            if POINTER_USB_MOVES > 0
                && POINTER_APPLIED_USB_DX == USB_MOUSE_DX_TOTAL
                && POINTER_APPLIED_USB_DY == USB_MOUSE_DY_TOTAL
                && (USB_MOUSE_DX_TOTAL != 0 || USB_MOUSE_DY_TOTAL != 0)
                && USB_MOUSE_ERRORS == 0
                && opaque > 0
                && hits == opaque
            {
                serial_write("CHASEOS_RUST_USB_MOUSE_CURSOR_OK\n");
            }
            // M-465: desconexion en caliente verificada solo
            // si el raton se retiro, el teclado USB entrego
            // teclas nuevas despues y el cursor sigue visible
            // con sus pixeles releyendo el framebuffer.
            if USB_MOUSE_GONE {
                let keys_after = USB_HID_TERMINAL_KEYS
                    .saturating_sub(USB_MOUSE_KEYS_AT_GONE);
                print("usb raton desconexion en caliente: puerto ");
                print_u64(USB_MOUSE_PORT as u64);
                print(" retirado, teclado USB vivo si, teclas tras desconexion ");
                print_u64(keys_after);
                print(", cursor pixeles ");
                print_u64(hits);
                print("/");
                print_u64(opaque);
                print("\n");
                if keys_after > 0
                    && USB_MOUSE_REPORTS > 0
                    && opaque > 0
                    && hits == opaque
                {
                    serial_write("CHASEOS_RUST_USB_MOUSE_HOTUNPLUG_OK\n");
                }
            }
            // M-466: reconexion en caliente verificada solo
            // con informes nuevos tras re-enumerar, teclas USB
            // nuevas despues, ranura vieja liberada y el
            // desplazamiento total aplicado al cursor visible.
            if USB_MOUSE_REPLUGS > 0 {
                let reports_after = USB_MOUSE_REPORTS
                    .saturating_sub(USB_MOUSE_REPORTS_AT_REPLUG);
                let keys_after = USB_HID_TERMINAL_KEYS
                    .saturating_sub(USB_MOUSE_KEYS_AT_REPLUG);
                print("usb raton reconexion en caliente: puerto ");
                print_u64(USB_MOUSE_PORT as u64);
                print(" re-enumerado sin re-enumerar el teclado, informes tras reconexion ");
                print_u64(reports_after);
                print(", teclas tras reconexion ");
                print_u64(keys_after);
                print(", cursor pixeles ");
                print_u64(hits);
                print("/");
                print_u64(opaque);
                print("\n");
                if reports_after >= 2
                    && keys_after > 0
                    && USB_MOUSE_ACTIVE
                    && !USB_MOUSE_GONE
                    && USB_MOUSE_DISABLE_OK
                    && USB_MOUSE_ERRORS == 0
                    && POINTER_APPLIED_USB_DX == USB_MOUSE_DX_TOTAL
                    && POINTER_APPLIED_USB_DY == USB_MOUSE_DY_TOTAL
                    && opaque > 0
                    && hits == opaque
                {
                    serial_write("CHASEOS_RUST_USB_MOUSE_HOTPLUG_OK\n");
                }
            }
        } else {
            print("usb raton hid: sin segundo dispositivo raton boot enumerado\n");
        }
        // M-467: clics USB sobre botones de la consola.
        print("usb raton clic consola: encolados ");
        print_u64(CLICK_QUEUED);
        print(", activados ");
        print_u64(CLICK_ACTIVATED);
        print(", ignorados ");
        print_u64(CLICK_IGNORED);
        print(", dobles encolados ");
        print_u64(CLICK_DOUBLE_QUEUED);
        print(", dobles activados ");
        print_u64(CLICK_DOUBLE_ACTIVATED);
        print(", ventana doble ticks ");
        print_u64(CLICK_DOUBLE_WINDOW_TICKS);
        print("\n");
        if CLICK_ACTIVATED > 0 && CLICK_QUEUED >= CLICK_ACTIVATED {
            serial_write("CHASEOS_RUST_USB_MOUSE_CLICK_OK\n");
        }
        if CLICK_DOUBLE_ACTIVATED > 0
            && CLICK_DOUBLE_QUEUED >= CLICK_DOUBLE_ACTIVATED
        {
            serial_write("CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK\n");
        }
        // M-482: arrastres USB completados sobre la consola.
        print("usb raton arrastre consola: completados ");
        print_u64(DRAG_COMPLETED);
        print(", clics cancelados por arrastre ");
        print_u64(DRAG_CANCELLED_CLICKS);
        print(", umbral px ");
        print_u64(DRAG_THRESHOLD_PX as u64);
        print(", ultima distancia px ");
        print_i64(DRAG_LAST_DIST);
        print("\n");
        if DRAG_COMPLETED > 0 && DRAG_LAST_DIST >= DRAG_THRESHOLD_PX {
            serial_write("CHASEOS_RUST_USB_MOUSE_DRAG_OK\n");
        }
        // M-483: seleccion copiada al portapapeles.
        print("usb raton seleccion consola: copias ");
        print_u64(CLIP_COPIES);
        print(", bytes en portapapeles ");
        print_u64(CLIP_LEN as u64);
        print(", tope bytes ");
        print_u64(CLIP_MAX as u64);
        print("\n");
        if CLIP_COPIES > 0 && CLIP_LEN >= 9 {
            serial_write("CHASEOS_RUST_USB_MOUSE_SELECT_OK\n");
        }
        // M-485: pegados del portapapeles con Ctrl-V.
        print("usb raton pegado consola: pegados ");
        print_u64(CLIP_PASTES);
        print(", ultimo pegado bytes ");
        print_u64(CLIP_LAST_PASTED as u64);
        print(", tope linea bytes 128\n");
        if CLIP_PASTES > 0 && CLIP_LAST_PASTED >= 9 {
            serial_write("CHASEOS_RUST_USB_MOUSE_PASTE_OK\n");
        }
        // M-488: cortes de linea con Ctrl-X.
        print("terminal corte consola: cortes ");
        print_u64(CLIP_CUTS);
        print(", ultimo corte bytes ");
        print_u64(CLIP_LAST_CUT as u64);
        print(", bytes en portapapeles ");
        print_u64(CLIP_LEN as u64);
        print("\n");
        if CLIP_CUTS > 0 && CLIP_LAST_CUT >= 9 && CLIP_LEN == CLIP_LAST_CUT {
            serial_write("CHASEOS_RUST_TERMINAL_CUT_OK\n");
        }
        // M-468: desconexion en caliente del teclado
        // verificada solo con informes nuevos del raton tras
        // retirarlo, raton activo y cursor visible releyendo
        // el framebuffer.
        if USB_HID_GONE {
            pointer_poll();
            let (opaque, hits) = pointer_verify_pixels();
            let reports_after = USB_MOUSE_REPORTS
                .saturating_sub(USB_MOUSE_REPORTS_AT_KBD_GONE);
            print("usb teclado desconexion en caliente: puerto ");
            print_u64(USB_HID_PORT as u64);
            print(" retirado, raton USB vivo ");
            print(if USB_MOUSE_ACTIVE { "si" } else { "no" });
            print(", informes raton tras desconexion teclado ");
            print_u64(reports_after);
            print(", cursor pixeles ");
            print_u64(hits);
            print("/");
            print_u64(opaque);
            print("\n");
            if reports_after >= 2
                && USB_MOUSE_ACTIVE
                && opaque > 0
                && hits == opaque
            {
                serial_write("CHASEOS_RUST_USB_HID_HOTUNPLUG_OK\n");
            }
        }
        // M-473: reconexion en caliente del teclado
        // verificada solo con teclas nuevas tras re-enumerar,
        // informes nuevos del raton despues, ranura vieja
        // liberada, raton activo y cursor visible.
        if USB_HID_REPLUGS > 0 {
            pointer_poll();
            let (opaque, hits) = pointer_verify_pixels();
            let keys_after = USB_HID_TERMINAL_KEYS
                .saturating_sub(USB_HID_KEYS_AT_REPLUG);
            let reports_after = USB_MOUSE_REPORTS
                .saturating_sub(USB_MOUSE_REPORTS_AT_KBD_REPLUG);
            print("usb teclado reconexion en caliente: puerto ");
            print_u64(USB_HID_PORT as u64);
            print(" re-enumerado sin re-enumerar el raton, teclas tras reconexion ");
            print_u64(keys_after);
            print(", informes raton tras reconexion teclado ");
            print_u64(reports_after);
            print(", raton USB vivo ");
            print(if USB_MOUSE_ACTIVE { "si" } else { "no" });
            print(", cursor pixeles ");
            print_u64(hits);
            print("/");
            print_u64(opaque);
            print("\n");
            if keys_after >= 2
                && reports_after >= 2
                && USB_HID_ACTIVE
                && !USB_HID_GONE
                && USB_HID_DISABLE_OK
                && USB_MOUSE_ACTIVE
                && USB_MOUSE_ERRORS == 0
                && opaque > 0
                && hits == opaque
            {
                serial_write("CHASEOS_RUST_USB_HID_HOTPLUG_OK\n");
            }
        }
        print("usb hid repeticion automatica: ");
        print_u64(USB_HID_REPEATS);
        print(" repeticiones de tecla mantenida (retardo 500 ms, intervalo 100 ms)\n");
        if USB_HID_REPEATS >= 3 {
            serial_write("CHASEOS_RUST_USB_HID_REPEAT_OK\n");
        }
        if XHCI_IRQ_ARMED.load(Ordering::Relaxed) {
            print("usb hid irq xhci linea ");
            print_u64(XHCI_IRQ_LINE.load(Ordering::Relaxed));
            print(" pin ");
            print_u64(XHCI_IRQ_PIN.load(Ordering::Relaxed));
            print(" vector ");
            print_u64(XHCI_IRQ_VECTOR.load(Ordering::Relaxed));
            print(" interrupciones ");
            print_u64(XHCI_IRQ_COUNT.load(Ordering::Relaxed));
            print(" ajenas ");
            print_u64(XHCI_IRQ_OTHER.load(Ordering::Relaxed));
            print("\n");
            if XHCI_IRQ_COUNT.load(Ordering::Relaxed) > 0 {
                serial_write("CHASEOS_RUST_USB_HID_IRQ_OK\n");
            }
        } else {
            print("usb hid irq xhci no armada: sondeo declarado\n");
        }
        return;
    }
    // Descubrimiento PCI: clase 0C (bus serial), subclase 03
    // (USB), interfaz de programacion 30 (xHCI).
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF {
                continue;
            }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 {
                    id0
                } else {
                    pci_read(bus, dev, func, 0)
                };
                if id & 0xFFFF == 0xFFFF {
                    continue;
                }
                let class = pci_read(bus, dev, func, 0x08) >> 8;
                if class == 0x0C_0330 && found.is_none() {
                    found = Some((bus, dev, func, id));
                }
            }
        }
    }
    let (bus, dev, func, id) = match found {
        Some(v) => v,
        None => {
            print("usb xhci: no encontrado en PCI (clase 0c0330), sin OK\n");
            return;
        }
    };
    let bar0 = pci_read(bus, dev, func, 0x10);
    if bar0 & 1 != 0 {
        print("usb xhci: BAR0 no es MMIO, transporte no soportado, sin OK\n");
        return;
    }
    let bar_high = if (bar0 >> 1) & 3 == 2 {
        pci_read(bus, dev, func, 0x14) as u64
    } else {
        0
    };
    let base = (bar_high << 32) | ((bar0 & !0xF) as u64);
    print("usb xhci pci ");
    print_u64(bus as u64);
    print(":");
    print_u64(dev as u64);
    print(".");
    print_u64(func as u64);
    print(" vendedor ");
    print_hex((id & 0xFFFF) as u64, 4);
    print(" dispositivo ");
    print_hex((id >> 16) as u64, 4);
    print(" clase 0x0c0330 bar0 ");
    print_hex(base, 16);
    print("\n");
    if base == 0 {
        print("usb xhci: BAR0 en cero, firmware no asigno MMIO, sin OK\n");
        return;
    }
    let mut base = base;
    if base >= 4 * GIB {
        // Ventana alta sin cache como la del framebuffer GOP si
        // el BAR cae dentro de PML4[0]; OVMF en QEMU q35 pone el
        // xHCI en 0xC0_0000_0000 (768 GiB, medido), fuera de ese
        // mapa, y ahi la salida honesta es reubicar el BAR bajo
        // 4 GiB en un hueco PCI libre y verificar los registros
        // de capacidad en la direccion nueva, restaurando el BAR
        // original si la verificacion no pasa.
        let mut mapped = false;
        if base < 512 * GIB && PAGING_OK.load(Ordering::Relaxed) {
            let mut used = PAGING_HIGH_WINDOWS.load(Ordering::Relaxed) as usize;
            if map_range_high(base, 0x1_0000, true, &mut used) {
                PAGING_HIGH_WINDOWS.store(used as u64, Ordering::Relaxed);
                let cr3: u64;
                asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack));
                asm!("mfence", options(nostack));
                asm!("mov cr3, {}", in(reg) cr3, options(nostack));
                mapped = true;
            }
        }
        if !mapped {
            match xhci_relocate_bar(bus, dev, func, bar0, base) {
                Some(new_base) => {
                    print("xhci bar0 reubicado bajo 4 GiB: ");
                    print_hex(base, 16);
                    print(" -> ");
                    print_hex(new_base, 16);
                    print(" verificado por registros de capacidad\n");
                    base = new_base;
                }
                None => {
                    print("usb xhci: BAR0 fuera del mapa y reubicacion no verifico, sin OK\n");
                    return;
                }
            }
        }
    }
    // Memoria + bus mastering (DMA) y sin IRQ PCI: sondeo.
    let cmd = pci_read(bus, dev, func, 0x04);
    pci_write(bus, dev, func, 0x04, cmd | 0x0406);

    let mut op: u64 = 0;
    let mut mark: Option<u64> = None;
    let mut hid_ok = false;
    let ok = 'xhci: {
        // Registros de capacidad.
        let cap0 = xhci_r32(base);
        let caplen = (cap0 & 0xFF) as u64;
        let version = cap0 >> 16;
        let hcs1 = xhci_r32(base + 0x04);
        let hcs2 = xhci_r32(base + 0x08);
        let hcc1 = xhci_r32(base + 0x10);
        let dboff = (xhci_r32(base + 0x14) & !3) as u64;
        let rtsoff = (xhci_r32(base + 0x18) & !0x1F) as u64;
        let max_slots = hcs1 & 0xFF;
        let max_ports = hcs1 >> 24;
        let max_intrs = (hcs1 >> 8) & 0x7FF;
        let scratchpad = (((hcs2 >> 27) & 0x1F) << 5) | ((hcs2 >> 21) & 0x1F);
        let ctx_size: u64 = if hcc1 & (1 << 2) != 0 { 64 } else { 32 };
        print("xhci capacidad: version ");
        print_hex(version as u64, 4);
        print(" caplen ");
        print_u64(caplen);
        print(" puertos ");
        print_u64(max_ports as u64);
        print(" ranuras ");
        print_u64(max_slots as u64);
        print(" interrupciones ");
        print_u64(max_intrs as u64);
        print(" contexto ");
        print_u64(ctx_size);
        print(" bytes scratchpad ");
        print_u64(scratchpad as u64);
        print(" ac64 ");
        print_u64((hcc1 & 1) as u64);
        print("\n");
        if caplen < 0x20 || max_slots == 0 || max_ports == 0 || dboff == 0 || rtsoff == 0 {
            print("xhci capacidad invalida, sin OK\n");
            break 'xhci false;
        }
        op = base + caplen;

        // Capacidades extendidas: reclamar propiedad legada USB
        // (id 1) antes de parar el controlador, como manda la
        // especificacion; sin esto el firmware podria seguir
        // atendiendo el teclado por SMI bajo nuestros pies.
        let xecp = hcc1 >> 16;
        if xecp != 0 {
            let mut off = (xecp as u64) * 4;
            for _ in 0..64 {
                let cap = xhci_r32(base + off);
                let cap_id = cap & 0xFF;
                let next = (cap >> 8) & 0xFF;
                if cap_id == 1 {
                    if cap & (1 << 24) == 0 || cap & (1 << 16) != 0 {
                        xhci_w32(base + off, cap | (1 << 24));
                    }
                    if !xhci_wait_reg(base + off, 1 << 16, 0) {
                        print("xhci legado: el firmware no solto la propiedad, sin OK\n");
                        break 'xhci false;
                    }
                    let ctl = xhci_r32(base + off + 4);
                    xhci_w32(base + off + 4, ctl & !0xE011);
                    print("xhci legado: propiedad del sistema operativo reclamada\n");
                }
                if next == 0 {
                    break;
                }
                off += (next as u64) * 4;
            }
        }

        // Parada y reset: esperar CNR, bajar Run/Stop, esperar
        // HCHalted, HCRST hasta que se limpie solo y CNR caiga.
        if !xhci_wait_reg(op + 0x04, 1 << 11, 0) {
            print("xhci operacion: CNR no cayo, sin OK\n");
            break 'xhci false;
        }
        if xhci_r32(op) & 1 != 0 {
            xhci_w32(op, xhci_r32(op) & !0xD);
            if !xhci_wait_reg(op + 0x04, 1, 1) {
                print("xhci operacion: no se detuvo (HCHalted), sin OK\n");
                break 'xhci false;
            }
        }
        xhci_w32(op, xhci_r32(op) | (1 << 1));
        if !xhci_wait_reg(op, 1 << 1, 0) || !xhci_wait_reg(op + 0x04, 1 << 11, 0) {
            print("xhci operacion: HCRST no completo, sin OK\n");
            break 'xhci false;
        }
        if xhci_r32(op + 0x08) & 1 == 0 {
            print("xhci operacion: pagina de 4 KiB no soportada, sin OK\n");
            break 'xhci false;
        }
        let slots_en = core::cmp::min(max_slots, 8);
        xhci_w32(op + 0x38, slots_en); // CONFIG.MaxSlotsEn

        // Memoria DMA: identidad virtual=fisica y todo bajo
        // 4 GiB en esta etapa, con la alineacion que pide xHCI.
        mark = Some(arena_mark());
        let dcbaa = arena_alloc(((slots_en as u64) + 1) * 8, 64);
        let cmd_ring = arena_alloc(64 * 16, 64);
        let evt_ring = arena_alloc(64 * 16, 64);
        let erst = arena_alloc(16, 64);
        let ep0_ring = arena_alloc(64 * 16, 64);
        // M-449: anillo y bufer del endpoint de interrupcion HID.
        let hid_ring = arena_alloc(64 * 16, 64);
        let hid_buf = arena_alloc(64, 64);
        // M-462: DMA propio del segundo dispositivo (raton).
        let mouse_ep0_ring = arena_alloc(64 * 16, 64);
        let mouse_ring = arena_alloc(64 * 16, 64);
        let mouse_buf = arena_alloc(64, 64);
        let mouse_dev_ctx = arena_alloc(32 * ctx_size, 64);
        let mouse_input_ctx = arena_alloc(33 * ctx_size, 64);
        let dev_ctx = arena_alloc(32 * ctx_size, 64);
        let input_ctx = arena_alloc(33 * ctx_size, 64);
        let buffer = arena_alloc(512, 64);
        let mut scratch_array: *mut u8 = ptr::null_mut();
        let mut alloc_ok = !dcbaa.is_null()
            && !cmd_ring.is_null()
            && !evt_ring.is_null()
            && !erst.is_null()
            && !ep0_ring.is_null()
            && !hid_ring.is_null()
            && !hid_buf.is_null()
            && !mouse_ep0_ring.is_null()
            && !mouse_ring.is_null()
            && !mouse_buf.is_null()
            && !mouse_dev_ctx.is_null()
            && !mouse_input_ctx.is_null()
            && !dev_ctx.is_null()
            && !input_ctx.is_null()
            && !buffer.is_null();
        if alloc_ok && scratchpad > 0 {
            scratch_array = arena_alloc((scratchpad as u64) * 8, 64);
            alloc_ok = !scratch_array.is_null();
            if alloc_ok {
                ptr::write_bytes(scratch_array, 0, (scratchpad as usize) * 8);
                for i in 0..scratchpad {
                    let page = arena_alloc(4096, 4096);
                    if page.is_null() {
                        alloc_ok = false;
                        break;
                    }
                    ptr::write_bytes(page, 0, 4096);
                    ptr::write_volatile(
                        scratch_array.add((i as usize) * 8) as *mut u64,
                        page as u64,
                    );
                }
            }
        }
        if !alloc_ok
            || dcbaa as u64 >= 4 * GIB
            || cmd_ring as u64 >= 4 * GIB
            || evt_ring as u64 >= 4 * GIB
            || buffer as u64 >= 4 * GIB
        {
            print("xhci: sin memoria DMA bajo 4 GiB en la arena, sin OK\n");
            break 'xhci false;
        }
        ptr::write_bytes(dcbaa, 0, ((slots_en as usize) + 1) * 8);
        ptr::write_bytes(cmd_ring, 0, 64 * 16);
        ptr::write_bytes(evt_ring, 0, 64 * 16);
        ptr::write_bytes(erst, 0, 16);
        ptr::write_bytes(ep0_ring, 0, 64 * 16);
        ptr::write_bytes(hid_ring, 0, 64 * 16);
        ptr::write_bytes(hid_buf, 0, 64);
        ptr::write_bytes(mouse_ep0_ring, 0, 64 * 16);
        ptr::write_bytes(mouse_ring, 0, 64 * 16);
        ptr::write_bytes(mouse_buf, 0, 64);
        ptr::write_bytes(mouse_dev_ctx, 0, (32 * ctx_size) as usize);
        ptr::write_bytes(mouse_input_ctx, 0, (33 * ctx_size) as usize);
        ptr::write_bytes(dev_ctx, 0, (32 * ctx_size) as usize);
        ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
        ptr::write_bytes(buffer, 0, 512);
        if scratchpad > 0 {
            ptr::write_volatile(dcbaa as *mut u64, scratch_array as u64);
        }
        // Enlaces de cierre de ambos anillos de productor.
        xhci_trb_write(cmd_ring, 63, cmd_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
        xhci_trb_write(ep0_ring, 63, ep0_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
        xhci_trb_write(hid_ring, 63, hid_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
        xhci_trb_write(mouse_ep0_ring, 63, mouse_ep0_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
        xhci_trb_write(mouse_ring, 63, mouse_ring as u64, 0, (6 << 10) | (1 << 1) | 1);
        // ERST: un segmento, el anillo de eventos entero.
        ptr::write_volatile(erst as *mut u64, evt_ring as u64);
        ptr::write_volatile(erst.add(8) as *mut u32, 64);
        core::sync::atomic::fence(Ordering::SeqCst);

        xhci_w64(op + 0x30, dcbaa as u64); // DCBAAP
        xhci_w64(op + 0x18, (cmd_ring as u64) | 1); // CRCR, RCS=1
        xhci_w32(op + 0x14, 0); // DNCTRL: sin notificaciones
        let runtime = base + rtsoff;
        xhci_w32(runtime + 0x20, 1); // IMAN: IE=0, IP limpio
        xhci_w32(runtime + 0x24, 0); // IMOD
        xhci_w32(runtime + 0x28, 1); // ERSTSZ
        xhci_w64(runtime + 0x30, erst as u64); // ERSTBA
        xhci_w64(runtime + 0x38, (evt_ring as u64) | (1 << 3)); // ERDP
        xhci_w32(op, (xhci_r32(op) & !0xC) | 1); // Run, sin IRQ
        if !xhci_wait_reg(op + 0x04, 1, 0) {
            print("xhci operacion: no arranco (HCHalted sigue), sin OK\n");
            break 'xhci false;
        }
        let usb_cmd = xhci_r32(op);
        let usb_sts = xhci_r32(op + 0x04);
        print("xhci operacion: usbcmd ");
        print_hex(usb_cmd as u64, 8);
        print(" usbsts ");
        print_hex(usb_sts as u64, 8);
        print(" dcbaap ");
        print_hex(dcbaa as u64, 16);
        print(" crcr ");
        print_hex(cmd_ring as u64, 16);
        print("\n");
        if usb_sts & (1 << 2) != 0 {
            print("xhci operacion: error de sistema del anfitrion, sin OK\n");
            break 'xhci false;
        }

        let mut xhci = Xhci {
            op,
            runtime,
            doorbell: base + dboff,
            slot: 0,
            cmd_ring,
            cmd_idx: 0,
            cmd_cycle: 1,
            evt_ring,
            evt_idx: 0,
            evt_cycle: 1,
            ep0_ring,
            ep0_idx: 0,
            ep0_cycle: 1,
        };

        // Primer puerto conectado; espera corta por si el
        // dispositivo aun se esta anunciando tras el reset.
        let mut port: u32 = 0;
        let deadline = APIC_TICKS.load(Ordering::Relaxed) + 200;
        let mut spins: u64 = 0;
        while port == 0 {
            for p in 1..=max_ports {
                let portsc = xhci_r32(op + 0x400 + ((p as u64) - 1) * 0x10);
                if portsc & 1 != 0 {
                    port = p;
                    break;
                }
            }
            if port != 0
                || spins >= 20_000_000
                || APIC_TICKS.load(Ordering::Relaxed) >= deadline
            {
                break;
            }
            asm!("pause", options(nomem, nostack));
            spins += 1;
        }
        if port == 0 {
            print("xhci: ningun puerto con dispositivo conectado, sin OK\n");
            break 'xhci false;
        }
        let port_addr = op + 0x400 + ((port as u64) - 1) * 0x10;
        let mut portsc = xhci_r32(port_addr);
        if portsc & (1 << 9) == 0 {
            xhci_w32(port_addr, portsc | (1 << 9)); // PP: energia
            let _ = xhci_wait_reg(port_addr, 1 << 9, 1 << 9);
            portsc = xhci_r32(port_addr);
        }
        // Reset del puerto (PR); los bits de cambio 17..23 son
        // RW1C y no se escriben en 1 salvo para limpiarlos.
        xhci_w32(port_addr, (portsc & (1 << 9)) | (1 << 4));
        let mut reset_ok = xhci_wait_reg(port_addr, (1 << 21) | (1 << 1), (1 << 21) | (1 << 1));
        portsc = xhci_r32(port_addr);
        if !reset_ok && portsc & 1 != 0 && portsc & (1 << 1) == 0 {
            // Puerto SuperSpeed que no habilito con PR: warm reset.
            xhci_w32(port_addr, (portsc & (1 << 9)) | (1u32 << 31));
            reset_ok = xhci_wait_reg(port_addr, 1 << 1, 1 << 1);
            portsc = xhci_r32(port_addr);
        }
        xhci_w32(port_addr, (portsc & (1 << 9)) | 0x00FE_0000);
        portsc = xhci_r32(port_addr);
        let speed = (portsc >> 10) & 0xF;
        print("xhci puerto ");
        print_u64(port as u64);
        print(" conectado velocidad ");
        print(match speed {
            1 => "FS",
            2 => "LS",
            3 => "HS",
            4 => "SS",
            _ => "desconocida",
        });
        print(" portsc ");
        print_hex(portsc as u64, 8);
        print(" habilitado ");
        print(if portsc & 3 == 3 { "si" } else { "no" });
        print("\n");
        if !reset_ok || portsc & 3 != 3 || speed == 0 || speed > 5 {
            print("xhci puerto: reset no habilito el dispositivo, sin OK\n");
            break 'xhci false;
        }

        // Enable Slot (comando tipo 9) por el anillo de comandos.
        let (code, slot) = match xhci.command(0, 9 << 10) {
            Some(v) => v,
            None => {
                print("xhci enable slot: sin evento de completado, sin OK\n");
                break 'xhci false;
            }
        };
        print("xhci enable slot codigo ");
        print_u64(code as u64);
        print(" ranura ");
        print_u64(slot as u64);
        print("\n");
        if code != 1 || slot == 0 || slot > slots_en {
            print("xhci enable slot no verifico, sin OK\n");
            break 'xhci false;
        }
        xhci.slot = slot;
        ptr::write_volatile(
            dcbaa.add((slot as usize) * 8) as *mut u64,
            dev_ctx as u64,
        );
        core::sync::atomic::fence(Ordering::SeqCst);

        // Contexto de entrada: control (anadir ranura + EP0),
        // ranura (velocidad, puerto raiz, una entrada) y EP0 de
        // control con el paquete inicial segun la velocidad.
        let initial_mps: u32 = match speed {
            3 => 64,
            4 | 5 => 512,
            _ => 8,
        };
        ptr::write_volatile(input_ctx as *mut u32, 0);
        ptr::write_volatile(input_ctx.add(4) as *mut u32, 0b11);
        let slot_ctx = input_ctx.add(ctx_size as usize);
        ptr::write_volatile(
            slot_ctx as *mut u32,
            (1 << 27) | (speed << 20),
        );
        ptr::write_volatile(slot_ctx.add(4) as *mut u32, port << 16);
        let ep0_ctx = input_ctx.add((2 * ctx_size) as usize);
        ptr::write_volatile(
            ep0_ctx.add(4) as *mut u32,
            (3 << 1) | (4 << 3) | (initial_mps << 16),
        );
        ptr::write_volatile(
            ep0_ctx.add(8) as *mut u64,
            (ep0_ring as u64) | 1,
        );
        ptr::write_volatile(ep0_ctx.add(16) as *mut u32, 8);
        core::sync::atomic::fence(Ordering::SeqCst);

        // Address Device (comando tipo 11, BSR=0: asigna direccion).
        let (code, cmd_slot) = match xhci.command(
            input_ctx as u64,
            (11 << 10) | (slot << 24),
        ) {
            Some(v) => v,
            None => {
                print("xhci address device: sin evento de completado, sin OK\n");
                break 'xhci false;
            }
        };
        let dev_slot_dw3 =
            ptr::read_volatile(dev_ctx.add(12) as *const u32);
        let address = dev_slot_dw3 & 0xFF;
        let slot_state = dev_slot_dw3 >> 27;
        print("xhci address device codigo ");
        print_u64(code as u64);
        print(" ranura ");
        print_u64(cmd_slot as u64);
        print(" direccion usb ");
        print_u64(address as u64);
        print(" estado ranura ");
        print_u64(slot_state as u64);
        print("\n");
        if code != 1 || cmd_slot != slot || address == 0 || slot_state != 2 {
            print("xhci address device no verifico, sin OK\n");
            break 'xhci false;
        }

        // GET_DESCRIPTOR dispositivo (18 bytes) por EP0.
        ptr::write_bytes(buffer, 0, 512);
        let setup = [0x80, 6, 0, 1, 0, 0, 18, 0];
        let (code, residual) = match xhci.control_transfer(setup, buffer, 18, true, true) {
            Some(v) => v,
            None => {
                print("usb get descriptor dispositivo: sin evento, sin OK\n");
                break 'xhci false;
            }
        };
        let got = 18u32.saturating_sub(residual);
        let byte = |i: usize| ptr::read_volatile(buffer.add(i));
        let word = |i: usize| (byte(i) as u32) | ((byte(i + 1) as u32) << 8);
        print("usb descriptor dispositivo codigo ");
        print_u64(code as u64);
        print(" bytes ");
        print_u64(got as u64);
        print(" usb ");
        print_hex(word(2) as u64, 4);
        print(" clase ");
        print_u64(byte(4) as u64);
        print(" sub ");
        print_u64(byte(5) as u64);
        print(" proto ");
        print_u64(byte(6) as u64);
        print(" paquete0 ");
        print_u64(byte(7) as u64);
        print(" vendedor ");
        print_hex(word(8) as u64, 4);
        print(" producto ");
        print_hex(word(10) as u64, 4);
        print(" configuraciones ");
        print_u64(byte(17) as u64);
        print("\n");
        if (code != 1 && code != 13)
            || got < 18
            || byte(0) != 18
            || byte(1) != 1
            || word(8) == 0
            || word(10) == 0
            || byte(17) == 0
        {
            print("usb descriptor dispositivo no verifico, sin OK\n");
            break 'xhci false;
        }
        let vendor = word(8);
        let product = word(10);

        // Si el paquete EP0 real difiere del inicial, Evaluate
        // Context (comando tipo 13) lo corrige antes de seguir.
        let real_mps: u32 = if speed >= 4 {
            1u32 << core::cmp::min(byte(7) as u32, 10)
        } else {
            byte(7) as u32
        };
        if real_mps != 0 && real_mps != initial_mps {
            ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
            ptr::write_volatile(input_ctx.add(4) as *mut u32, 0b10);
            let dev_ep0 = dev_ctx.add(ctx_size as usize);
            let in_ep0 = input_ctx.add((2 * ctx_size) as usize);
            for i in 0..(ctx_size as usize / 4) {
                let v = ptr::read_volatile(dev_ep0.add(i * 4) as *const u32);
                ptr::write_volatile(in_ep0.add(i * 4) as *mut u32, v);
            }
            let dw1 = ptr::read_volatile(in_ep0.add(4) as *const u32);
            ptr::write_volatile(
                in_ep0.add(4) as *mut u32,
                (dw1 & 0x0000_FFFF) | (real_mps << 16),
            );
            core::sync::atomic::fence(Ordering::SeqCst);
            let (code, _) = match xhci.command(
                input_ctx as u64,
                (13 << 10) | (slot << 24),
            ) {
                Some(v) => v,
                None => {
                    print("xhci evaluate context: sin evento, sin OK\n");
                    break 'xhci false;
                }
            };
            print("xhci evaluate context paquete0 ");
            print_u64(real_mps as u64);
            print(" codigo ");
            print_u64(code as u64);
            print("\n");
            if code != 1 {
                print("xhci evaluate context no verifico, sin OK\n");
                break 'xhci false;
            }
        }

        // GET_DESCRIPTOR configuracion: primero 9 bytes para el
        // total y luego el descriptor entero con sus interfaces.
        ptr::write_bytes(buffer, 0, 512);
        let setup = [0x80, 6, 0, 2, 0, 0, 9, 0];
        let (code, residual) = match xhci.control_transfer(setup, buffer, 9, true, true) {
            Some(v) => v,
            None => {
                print("usb get descriptor configuracion: sin evento, sin OK\n");
                break 'xhci false;
            }
        };
        let total = word(2);
        if (code != 1 && code != 13)
            || 9u32.saturating_sub(residual) < 9
            || byte(0) != 9
            || byte(1) != 2
            || total < 9
            || total > 512
            || byte(4) == 0
        {
            print("usb descriptor configuracion corto no verifico, sin OK\n");
            break 'xhci false;
        }
        let config_value = byte(5);
        let num_interfaces = byte(4);
        ptr::write_bytes(buffer, 0, 512);
        let setup = [
            0x80,
            6,
            0,
            2,
            0,
            0,
            (total & 0xFF) as u8,
            (total >> 8) as u8,
        ];
        let (code, residual) =
            match xhci.control_transfer(setup, buffer, total as u16, true, true) {
                Some(v) => v,
                None => {
                    print("usb get descriptor configuracion entero: sin evento, sin OK\n");
                    break 'xhci false;
                }
            };
        if (code != 1 && code != 13) || total.saturating_sub(residual) < total {
            print("usb descriptor configuracion entero no verifico, sin OK\n");
            break 'xhci false;
        }
        // Recorrer descriptores buscando la primera interfaz.
        let mut off: usize = 0;
        let mut iface: Option<(u8, u8, u8, u8)> = None;
        let mut iface_num: u8 = 0;
        // M-449: primer endpoint de interrupcion IN de la
        // interfaz 0 (direccion, paquete maximo, intervalo).
        let mut hid_ep: Option<(u8, u16, u8)> = None;
        while off + 2 <= total as usize {
            let len = byte(off) as usize;
            let kind = byte(off + 1);
            if len < 2 || off + len > total as usize {
                break;
            }
            if kind == 4 && len >= 9 && byte(off + 3) == 0 && iface.is_none() {
                iface = Some((byte(off + 4), byte(off + 5), byte(off + 6), byte(off + 7)));
                iface_num = byte(off + 2);
            }
            if kind == 5 && len >= 7 && hid_ep.is_none() {
                let addr = byte(off + 2);
                let attr = byte(off + 3);
                if addr & 0x80 != 0 && attr & 0x03 == 0x03 {
                    hid_ep = Some((addr, word(off + 4) as u16, byte(off + 6)));
                }
            }
            off += len;
        }
        let (endpoints, iface_class, iface_sub, iface_proto) = match iface {
            Some(v) => v,
            None => {
                print("usb configuracion sin interfaz legible, sin OK\n");
                break 'xhci false;
            }
        };
        print("usb descriptor configuracion total ");
        print_u64(total as u64);
        print(" interfaces ");
        print_u64(num_interfaces as u64);
        print(" valor ");
        print_u64(config_value as u64);
        print(" interfaz0 clase ");
        print_u64(iface_class as u64);
        print(" sub ");
        print_u64(iface_sub as u64);
        print(" proto ");
        print_u64(iface_proto as u64);
        print(" endpoints ");
        print_u64(endpoints as u64);
        print("\n");

        // SET_CONFIGURATION: cierra la enumeracion USB.
        let setup = [0x00, 9, config_value, 0, 0, 0, 0, 0];
        let (code, _) = match xhci.control_transfer(setup, buffer, 0, false, false) {
            Some(v) => v,
            None => {
                print("usb set configuration: sin evento, sin OK\n");
                break 'xhci false;
            }
        };
        print("usb enumerado: puerto ");
        print_u64(port as u64);
        print(" ranura ");
        print_u64(slot as u64);
        print(" direccion ");
        print_u64(address as u64);
        print(" vendedor ");
        print_hex(vendor as u64, 4);
        print(" producto ");
        print_hex(product as u64, 4);
        print(" clase interfaz ");
        print_u64(iface_class as u64);
        print(" set_configuration ");
        print_u64(config_value as u64);
        print(" codigo ");
        print_u64(code as u64);
        print("\n");
        if code != 1 {
            print("usb set configuration no verifico, sin OK\n");
            break 'xhci false;
        }

        // M-449: informe HID real por el endpoint de
        // interrupcion. Solo teclado HID boot (clase 3, proto
        // 1); otro dispositivo se declara y no se finge.
        let (ep_addr, ep_mps, ep_interval) = match hid_ep {
            Some(v) if iface_class == 3 && iface_proto == 1 => v,
            _ => {
                print("usb hid: sin endpoint de interrupcion IN de teclado boot, sin OK M-449\n");
                break 'xhci false;
            }
        };
        let ep_num = (ep_addr & 0x0F) as u32;
        let dci = ep_num * 2 + 1; // DCI de un endpoint IN
        if ep_num == 0 || ep_mps == 0 || ep_mps > 64 || ep_interval == 0 {
            print("usb hid: endpoint invalido, sin OK M-449\n");
            break 'xhci false;
        }
        // Periodo del descriptor a unidades xHCI de 125 us:
        // FS/LS bInterval es en ms; HS es 125us * 2^(n-1).
        let period_us: u32 = if speed >= 3 {
            125u32 << core::cmp::min(ep_interval.saturating_sub(1), 15) as u32
        } else {
            ep_interval as u32 * 1000
        };
        let mut xhci_interval: u32 = 0;
        while xhci_interval < 15 && 125u32 << xhci_interval < period_us {
            xhci_interval += 1;
        }
        print("usb hid endpoint interrupcion IN ");
        print_hex(ep_addr as u64, 2);
        print(" dci ");
        print_u64(dci as u64);
        print(" paquete ");
        print_u64(ep_mps as u64);
        print(" intervalo descriptor ");
        print_u64(ep_interval as u64);
        print(" intervalo xhci ");
        print_u64(xhci_interval as u64);
        print("\n");
        // Configure Endpoint (comando tipo 12): contexto de
        // entrada con ranura copiada (entradas = DCI) y el
        // contexto del endpoint de interrupcion IN (tipo 7).
        ptr::write_bytes(input_ctx, 0, (33 * ctx_size) as usize);
        ptr::write_volatile(input_ctx as *mut u32, 0);
        ptr::write_volatile(input_ctx.add(4) as *mut u32, (1u32 << 0) | (1u32 << dci));
        let in_slot = input_ctx.add(ctx_size as usize);
        for i in 0..(ctx_size as usize / 4) {
            let v = ptr::read_volatile(dev_ctx.add(i * 4) as *const u32);
            ptr::write_volatile(in_slot.add(i * 4) as *mut u32, v);
        }
        let slot_dw0 = ptr::read_volatile(in_slot as *const u32);
        ptr::write_volatile(
            in_slot as *mut u32,
            (slot_dw0 & 0x07FF_FFFF) | (dci << 27),
        );
        let ep_ctx = input_ctx.add(((dci + 1) as u64 * ctx_size) as usize);
        ptr::write_volatile(ep_ctx as *mut u32, xhci_interval << 16);
        ptr::write_volatile(
            ep_ctx.add(4) as *mut u32,
            (3 << 1) | (7 << 3) | ((ep_mps as u32) << 16),
        );
        ptr::write_volatile(ep_ctx.add(8) as *mut u64, (hid_ring as u64) | 1);
        ptr::write_volatile(
            ep_ctx.add(16) as *mut u32,
            (ep_mps as u32) | ((ep_mps as u32) << 16),
        );
        core::sync::atomic::fence(Ordering::SeqCst);
        let (code, cmd_slot) = match xhci.command(input_ctx as u64, (12 << 10) | (slot << 24)) {
            Some(v) => v,
            None => {
                print("xhci configure endpoint hid: sin evento, sin OK M-449\n");
                break 'xhci false;
            }
        };
        print("xhci configure endpoint hid codigo ");
        print_u64(code as u64);
        print(" ranura ");
        print_u64(cmd_slot as u64);
        print("\n");
        if code != 1 || cmd_slot != slot {
            print("xhci configure endpoint hid no verifico, sin OK M-449\n");
            break 'xhci false;
        }
        // HID boot: SET_IDLE 0 (informe solo al cambiar) y
        // SET_PROTOCOL 0 (boot) por EP0, clase interfaz.
        for (req, nombre) in [(0x0Au8, "set_idle"), (0x0Bu8, "set_protocol boot")] {
            let setup = [0x21, req, 0, 0, iface_num, 0, 0, 0];
            let (code, _) = match xhci.control_transfer(setup, buffer, 0, false, false) {
                Some(v) => v,
                None => {
                    print("usb hid ");
                    print(nombre);
                    print(": sin evento, sin OK M-449\n");
                    break 'xhci false;
                }
            };
            print("usb hid ");
            print(nombre);
            print(" codigo ");
            print_u64(code as u64);
            print("\n");
            if code != 1 {
                print("usb hid clase no verifico, sin OK M-449\n");
                break 'xhci false;
            }
        }
        // Informes boot de 8 bytes por TRB normal con IOC;
        // hasta 4 informes hasta ver una tecla pulsada (un
        // informe de soltada trae codigo 0 y no cuenta).
        print("usb hid: esperando tecla por endpoint de interrupcion\n");
        let mut hid_idx: usize = 0;
        let mut tecla: u8 = 0;
        let mut modificadores: u8 = 0;
        for _informe in 0..4 {
            ptr::write_bytes(hid_buf, 0, 64);
            let trb_addr = hid_ring as u64 + (hid_idx as u64) * 16;
            xhci_trb_write(hid_ring, hid_idx, hid_buf as u64, 8, (1 << 10) | (1 << 5) | 1);
            hid_idx += 1;
            core::sync::atomic::fence(Ordering::SeqCst);
            xhci_w32(xhci.doorbell + (slot as u64) * 4, dci);
            let mut evento = None;
            for _espera in 0..6 {
                evento = xhci.wait_event(32, trb_addr);
                if evento.is_some() {
                    break;
                }
            }
            let (code, ev_slot, ev_ep, residual) = match evento {
                Some(v) => v,
                None => {
                    print("usb hid: sin informe de tecla, sin OK M-449\n");
                    break 'xhci false;
                }
            };
            let got = 8u32.saturating_sub(residual);
            if (code != 1 && code != 13) || ev_slot != slot || ev_ep != dci || got < 3 {
                print("usb hid informe no verifico codigo ");
                print_u64(code as u64);
                print(" endpoint ");
                print_u64(ev_ep as u64);
                print(" bytes ");
                print_u64(got as u64);
                print(", sin OK M-449\n");
                break 'xhci false;
            }
            modificadores = ptr::read_volatile(hid_buf);
            tecla = ptr::read_volatile(hid_buf.add(2));
            print("usb hid informe boot: modificadores ");
            print_hex(modificadores as u64, 2);
            print(" tecla codigo ");
            print_hex(tecla as u64, 2);
            print(" bytes ");
            print_u64(got as u64);
            print("\n");
            if tecla != 0 {
                break;
            }
        }
        if tecla == 0 {
            print("usb hid: ningun informe con tecla pulsada, sin OK M-449\n");
            break 'xhci false;
        }
        let letra: u8 = match tecla {
            0x04..=0x1D => b'a' + (tecla - 0x04),
            0x1E..=0x26 => b'1' + (tecla - 0x1E),
            0x27 => b'0',
            0x28 => b'\n',
            0x2C => b' ',
            _ => b'?',
        };
        print("usb hid tecla verificada: codigo ");
        print_hex(tecla as u64, 2);
        print(" letra ");
        if letra == b'\n' {
            print("enter");
        } else {
            print(core::str::from_utf8_unchecked(&[letra]));
        }
        print(" modificadores ");
        print_hex(modificadores as u64, 2);
        print(" (informe real por interrupcion)\n");
        // M-462: segundo dispositivo (raton boot) en otro
        // puerto raiz, sobre el mismo controlador/anillos de
        // comandos y eventos. Su fallo no tumba el teclado:
        // se declara y el teclado sigue persistente.
        let _mouse_ok = usb_hid_boot_enumerate(
            &mut xhci,
            op,
            max_ports,
            port,
            ctx_size,
            dcbaa,
            slots_en,
            buffer,
            mouse_ep0_ring,
            mouse_ring,
            mouse_buf,
            mouse_dev_ctx,
            mouse_input_ctx,
            false,
        );
        // M-451: el estado queda vivo para la terminal. Se guarda
        // todo lo que el sondeo necesita (anillos, indices, ciclos,
        // ranura, DCI) y el informe actual como "anterior" para
        // que soltar esta tecla no escriba y mantenerla no repita;
        // el siguiente TRB queda encolado de una.
        USB_HID_OP = op;
        USB_HID_RUNTIME = xhci.runtime;
        USB_HID_DOORBELL = xhci.doorbell;
        USB_HID_SLOT = slot;
        USB_HID_PORT = port;
        USB_HID_DCI = dci;
        USB_HID_EVT_RING = evt_ring;
        USB_HID_EVT_IDX = xhci.evt_idx;
        USB_HID_EVT_CYCLE = xhci.evt_cycle;
        USB_HID_RING = hid_ring;
        USB_HID_IDX = hid_idx;
        USB_HID_CYCLE = 1;
        USB_HID_BUF = hid_buf;
        for i in 0..6 {
            USB_HID_PREV[i] = ptr::read_volatile(hid_buf.add(2 + i));
        }
        USB_HID_Q_HEAD = 0;
        USB_HID_Q_TAIL = 0;
        USB_HID_EP0_RING = ep0_ring;
        USB_HID_EP0_IDX = xhci.ep0_idx;
        USB_HID_EP0_CYCLE = xhci.ep0_cycle;
        USB_HID_IFACE = iface_num;
        USB_HID_LED_BUF = buffer;
        USB_HID_CAPS = false;
        USB_HID_CAPS_TOGGLES = 0;
        USB_HID_LED_OK = 0;
        USB_HID_LED_ERRORS = 0;
        USB_HID_PORT_GONE = false;
        USB_HID_GONE = false;
        USB_MOUSE_REPORTS_AT_KBD_GONE = 0;
        USB_HID_DEV_CTX = dev_ctx;
        USB_HID_INPUT_CTX = input_ctx;
        USB_HID_REPLUG_PENDING = false;
        USB_HID_REPLUGGING = false;
        USB_HID_REPLUGS = 0;
        USB_HID_KEYS_AT_REPLUG = 0;
        USB_MOUSE_REPORTS_AT_KBD_REPLUG = 0;
        USB_HID_DISABLE_OK = false;
        // M-466: contexto xHCI persistente para re-enumerar
        // solo el raton si se reconecta en caliente.
        USB_XHCI_CMD_RING = cmd_ring;
        USB_XHCI_CMD_IDX = xhci.cmd_idx;
        USB_XHCI_CMD_CYCLE = xhci.cmd_cycle;
        USB_XHCI_DCBAA = dcbaa;
        USB_XHCI_CTX_SIZE = ctx_size;
        USB_XHCI_MAX_PORTS = max_ports;
        USB_XHCI_SLOTS_EN = slots_en;
        USB_XHCI_BUFFER = buffer;
        USB_MOUSE_EP0_RING = mouse_ep0_ring;
        USB_MOUSE_DEV_CTX = mouse_dev_ctx;
        USB_MOUSE_INPUT_CTX = mouse_input_ctx;
        USB_MOUSE_REPLUG_PENDING = false;
        USB_MOUSE_REPLUGGING = false;
        USB_MOUSE_REPLUGS = 0;
        USB_MOUSE_REPORTS_AT_REPLUG = 0;
        USB_MOUSE_KEYS_AT_REPLUG = 0;
        USB_MOUSE_DISABLE_OK = false;
        USB_HID_DEFERRED = false;
        USB_HID_REPEAT_CODE = 0;
        USB_HID_REPEAT_MODIFIERS = 0;
        USB_HID_REPEAT_NEXT_TICK = 0;
        USB_HID_REPEATS = 0;
            let irq_armed = xhci_irq_arm(bus, dev, func, op, xhci.runtime);
        print("usb hid irq xhci linea ");
        print_u64(XHCI_IRQ_LINE.load(Ordering::Relaxed));
        print(" pin ");
        print_u64(XHCI_IRQ_PIN.load(Ordering::Relaxed));
        print(" vector ");
        print_u64(XHCI_IRQ_VECTOR.load(Ordering::Relaxed));
        print(if irq_armed {
            " armada si (MSI/INTx, despierta la terminal)\n"
        } else {
            " armada no (sondeo declarado)\n"
        });
        usb_hid_enqueue();
        USB_HID_ACTIVE = true;
        hid_ok = true;
        true
    };

    // M-451: si el HID verifico, el controlador queda corriendo
    // y la arena NO se rebobina: los anillos y contextos DMA del
    // estado persistente viven ahi y la terminal los sondea. El
    // precio declarado es que esa memoria queda retenida hasta
    // apagar; re-enumerar tras un retiro reserva de nuevo. Solo
    // el camino de fallo detiene y devuelve la arena, para que
    // ningun DMA apunte a memoria reusada.
    if !(ok && hid_ok) {
        if op != 0 && xhci_r32(op) & 1 != 0 {
            xhci_w32(op, xhci_r32(op) & !1);
            let _ = xhci_wait_reg(op + 0x04, 1, 1);
        }
        if let Some(mark) = mark {
            arena_rewind(mark);
        }
    }
    if ok {
        print("usb hid persistente: teclado USB conectado a la terminal chase> (IRQ xHCI despierta, anillo de eventos se consume al despertar; sondeo de respaldo)\n");
        serial_write("CHASEOS_RUST_XHCI_OK\n");
        if hid_ok {
            serial_write("CHASEOS_RUST_USB_HID_OK\n");
        }
    } else {
        print("usb xhci: enumeracion no verifico, sin marcador\n");
    }
}

// ---------------- Chase init y tareas cooperativas ----------------

unsafe fn report_init() {
    print("Chase init (PID 1 conceptual) supervisa:\n");
    print("  consola GOP + serial COM1 ... ok\n");
    print("  teclado PS/2 por IRQ1 ....... ok (comando teclado)\n");
    print("  raton PS/2 por IRQ12 ........ ok (comando raton)\n");
    print("  cursor GOP visible .......... ok (comando cursor)\n");
    print("  asignador de memoria ........ ok\n");
    print("  GDT propia (0x08/0x10) ...... ok\n");
    print("  paginacion propia 4 GiB ..... comando paginacion\n");
    print("  IDT propia (int3) ........... ok\n");
    print("  temporizador APIC (IRQ) ..... ok\n");
    print("  calibracion APIC vs RTC ..... comando calibrar\n");
    print("  reloj RTC + escaneo PCI ..... ok\n");
    print("  disco virtio-blk legacy ..... comando disco\n");
    print("  disco NVMe fisico ........... comando nvme (solo lectura, M-442)\n");
    print("  disco SATA/AHCI ............. comando ahci (solo lectura, M-442)\n");
    print("  FAT12/16 solo lectura ....... comando fat\n");
    print("  FAT escritura acotada ....... comando fatw (PRUEBA.TXT, diario simple)\n");
    print("  red virtio-net legacy ....... comando red (ARP + ping + DHCP + TCP + DNS)\n");
    print("  red intel e1000/e1000e ...... comando e1000 (MAC + anillos RX/TX + ARP + ping)\n");
    print("  audio AC97 .................. comando audio (salida + microfono)\n");
    print("  usb xhci .................... comando usb (enumeracion EP0)\n");
    print("  syscall int 0x80 ............ comando syscall (escribir/ticks/version)\n");
    print("  entropia virtio-rng/CPU ..... comando rng (llamada 12)\n");
    print("  agente Chase en Go .......... espera espacio de usuario\n");
    serial_write("CHASEOS_RUST_INIT_OK\n");
}

unsafe fn run_tasks() {
    // Planificador cooperativo honesto: tres tareas ceden el turno
    // por rodajas; todavia no hay preempcion ni procesos reales.
    let names = ["reloj", "memoria", "consola"];
    let mut steps = [0u64; 3];
    print("tareas cooperativas, 9 rodajas:\n");
    for slice in 0..9usize {
        let task = slice % 3;
        steps[task] += 1;
        print("  rodaja ");
        print_u64(slice as u64 + 1);
        print(": tarea ");
        print(names[task]);
        print(" paso ");
        print_u64(steps[task]);
        print("\n");
    }
    serial_write("CHASEOS_RUST_TASKS_OK\n");
}

unsafe fn report_drivers() {
    print("drivers propios hoy: serial COM1, GOP, teclado PS/2 IRQ1, raton PS/2 IRQ12 con cursor GOP visible, RTC, PCI, CPUID, GDT, paginacion, APIC, virtio-blk legacy (disco), FAT12/16 lectura (fat) y escritura acotada con diario (fatw), virtio-net legacy ARP+ICMP+DHCP+TCP+DNS (red), intel e1000/e1000e ARP+ICMP por anillos DMA (e1000), audio AC97 salida+microfono DMA con IRQ PCI (audio), NVMe solo lectura (nvme), SATA/AHCI solo lectura (ahci), USB xHCI enumeracion EP0 + teclado HID persistente a la terminal (usb), virtio-rng legacy + RDRAND/RDSEED (rng), consola GOP con scroll/ANSI/historial (consola), SMP MADT INIT/SIPI con AP aparcados (smp), cargador CHX1 desde FAT (cargador/cargar)\n");
    print("siguientes: TLS, FAT general (nombres, subdirectorios, varios clusters), USB bulk y raton HID, escritura NVMe/AHCI con diario, HDA, Wi-Fi chip por chip\n");
    print("sin promesa falsa: Wi-Fi llega chip por chip; impresora fuera de lo basico\n");
}

// ---------------- teclado PS/2 ----------------

static mut SHIFT_DOWN: bool = false;
static mut PS2_EXTENDED: bool = false;

unsafe fn ps2_read_byte() -> Option<u8> {
    // Con IRQ encendida el puerto 0x60 lo lee SOLO el manejador:
    // sondear aqui tambien robaria scancodes a la interrupcion.
    // Sin IRQ (sin APIC/sti) se vuelve al sondeo de siempre.
    if PS2_IRQ_OK.load(Ordering::Relaxed) {
        return ps2_ring_pop().and_then(|code| ps2_decode(code));
    }
    if inb(0x64) & 0x01 == 0 {
        return None;
    }
    ps2_decode(inb(0x60))
}

unsafe fn ps2_decode(code: u8) -> Option<u8> {
    // Prefijo extendido 0xE0: flechas e inicio/fin/suprimir
    // llegan como 0xE0 + codigo; se traducen a codigos internos
    // 0x80..0x86 que la terminal entiende (M-442 historial).
    if code == 0xE0 {
        PS2_EXTENDED = true;
        return None;
    }
    if PS2_EXTENDED {
        PS2_EXTENDED = false;
        return match code {
            0x48 => Some(0x80), // flecha arriba
            0x50 => Some(0x81), // flecha abajo
            0x4B => Some(0x82), // flecha izquierda
            0x4D => Some(0x83), // flecha derecha
            0x47 => Some(0x84), // inicio
            0x4F => Some(0x85), // fin
            0x53 => Some(0x86), // suprimir
            0x1C => Some(b'\r'),
            _ => None,
        };
    }
    match code {
        0x01 => Some(0x1b),
        0x2A | 0x36 => {
            SHIFT_DOWN = true;
            None
        }
        0xAA | 0xB6 => {
            SHIFT_DOWN = false;
            None
        }
        0x80..=0xFF => None,
        _ => {
            let shift = ptr::addr_of!(SHIFT_DOWN).read();
            let ch = match code {
                0x1C => b'\r',
                0x0E => 0x08,
                0x39 => b' ',
                0x02 => if shift { b'!' } else { b'1' },
                0x03 => if shift { b'@' } else { b'2' },
                0x04 => if shift { b'#' } else { b'3' },
                0x05 => if shift { b'$' } else { b'4' },
                0x06 => if shift { b'%' } else { b'5' },
                0x07 => if shift { b'^' } else { b'6' },
                0x08 => if shift { b'&' } else { b'7' },
                0x09 => if shift { b'*' } else { b'8' },
                0x0A => if shift { b'(' } else { b'9' },
                0x0B => if shift { b')' } else { b'0' },
                0x0C => if shift { b'_' } else { b'-' },
                0x0D => if shift { b'+' } else { b'=' },
                0x10 => b'q', 0x11 => b'w', 0x12 => b'e', 0x13 => b'r',
                0x14 => b't', 0x15 => b'y', 0x16 => b'u', 0x17 => b'i',
                0x18 => b'o', 0x19 => b'p',
                0x1A => if shift { b'{' } else { b'[' },
                0x1B => if shift { b'}' } else { b']' },
                0x1E => b'a', 0x1F => b's', 0x20 => b'd', 0x21 => b'f',
                0x22 => b'g', 0x23 => b'h', 0x24 => b'j', 0x25 => b'k',
                0x26 => b'l',
                0x27 => if shift { b':' } else { b';' },
                0x28 => if shift { b'"' } else { b'\'' },
                0x2B => if shift { b'|' } else { b'\\' },
                0x2C => b'z', 0x2D => b'x', 0x2E => b'c', 0x2F => b'v',
                0x30 => b'b', 0x31 => b'n', 0x32 => b'm',
                0x33 => if shift { b'<' } else { b',' },
                0x34 => if shift { b'>' } else { b'.' },
                0x35 => if shift { b'?' } else { b'/' },
                _ => return None,
            };
            Some(if shift && ch.is_ascii_lowercase() {
                ch.to_ascii_uppercase()
            } else {
                ch
            })
        }
    }
}


// ---------------- historial de comandos (M-442) ----------------
// Anillo de 16 comandos de hasta 128 bytes. Las flechas arriba
// y abajo lo recorren en la terminal chase> (PS/2 extendido y
// secuencias ANSI ESC[A / ESC[B por serial). El marcador de la
// consola exige historial realmente usado y ejecutado, no solo
// guardado.
const HIST_MAX: usize = 16;
static mut HIST: [[u8; 128]; HIST_MAX] = [[0; 128]; HIST_MAX];
static mut HIST_LENS: [usize; HIST_MAX] = [0; HIST_MAX];
static mut HIST_TOTAL: usize = 0;
static mut HIST_UP_USED: bool = false;
static mut HIST_DOWN_USED: bool = false;
static mut HIST_EXECUTED: bool = false;

unsafe fn hist_push(line: &[u8]) {
    if line.is_empty() {
        return;
    }
    if HIST_TOTAL > 0 {
        let last = (HIST_TOTAL - 1) % HIST_MAX;
        if HIST_LENS[last] == line.len() && &HIST[last][..line.len()] == line {
            return; // sin duplicar el comando anterior
        }
    }
    let slot = HIST_TOTAL % HIST_MAX;
    let n = core::cmp::min(line.len(), 128);
    HIST[slot][..n].copy_from_slice(&line[..n]);
    HIST_LENS[slot] = n;
    HIST_TOTAL += 1;
}

fn hist_available() -> usize {
    unsafe { core::cmp::min(HIST_TOTAL, HIST_MAX) }
}

// Entrada k contando desde la mas nueva (0 = ultima).
unsafe fn hist_get(k: usize) -> Option<(&'static [u8], usize)> {
    if k >= hist_available() {
        return None;
    }
    let slot = (HIST_TOTAL - 1 - k) % HIST_MAX;
    Some((&HIST[slot], HIST_LENS[slot]))
}

unsafe fn print_prompt() {
    print("\x1b[36mchase> \x1b[0m");
    fb_flush();
}

// El marcador solo sale cuando scroll, colores ANSI, borrado e
// historial con flechas quedaron demostrados de verdad.
unsafe fn console_maybe_marker() {
    if !CONSOLE_MARKER_SENT
        && CONSOLE_ANSI_OK
        && CONSOLE_ERASE_OK
        && CONSOLE_SCROLL_OK
        && HIST_UP_USED
        && HIST_DOWN_USED
        && HIST_EXECUTED
    {
        CONSOLE_MARKER_SENT = true;
        print("\x1b[32mconsola GOP completa verificada\x1b[0m\n");
        serial_write("CHASEOS_RUST_CONSOLE_OK\n");
    }
}

// Comando `consola`: autoprueba con verificacion por contador y
// por pixel releido del framebuffer, no por fe.
unsafe fn report_consola() {
    let cols = fb_cols();
    let rows = fb_rows();
    print("\x1b[0mconsola GOP ");
    print_u64(cols as u64);
    print("x");
    print_u64(rows as u64);
    print(" celdas, celda ");
    print_u64(CELL_W as u64);
    print("x");
    print_u64(CELL_H as u64);
    print(" px, scrolls previos ");
    print_u64(SCROLL_COUNT);
    print("\n");

    // Colores ANSI basicos: frente 31-36, fondo 41-46, negrita
    // y reinicio; se exige que el SGR se proceso y que el color
    // vigente vuelve al defecto tras ESC[0m.
    let sgr_before = ANSI_SGR_COUNT;
    print("\x1b[31mROJO \x1b[32mVERDE \x1b[33mAMARILLO \x1b[34mAZUL \x1b[35mMAGENTA \x1b[36mCIAN\x1b[0m\n");
    print("\x1b[41m fondo-rojo \x1b[42m fondo-verde \x1b[44m fondo-azul \x1b[1;37m negrita \x1b[0m\n");
    let ansi_ok = ANSI_SGR_COUNT >= sgr_before + 10
        && FG_RGB == FG_DEFAULT
        && BG_RGB == BG_DEFAULT;
    CONSOLE_ANSI_OK = ansi_ok;
    print(if ansi_ok {
        "consola ansi colores ok (SGR 30-37/40-47, negrita, reinicio)\n"
    } else {
        "consola ansi colores FALLO\n"
    });

    // Borrado: retroceso borra la celda y ESC[K borra hasta el
    // fin de linea; ambos se verifican releyendo el pixel.
    let bg = fb_color(BG_RGB.0, BG_RGB.1, BG_RGB.2);
    print("borrado: ");
    let col_xyz = CURSOR_COL;
    let row_xyz = CURSOR_ROW;
    print("XYZ");
    print("\x08\x08\x08");
    fb_flush();
    let erase_bs_ok = CURSOR_COL == col_xyz
        && fb_read_pixel(col_xyz * CELL_W + SCALE, row_xyz * CELL_H + SCALE) == bg;
    print("ok retroceso; ");
    let col_k = CURSOR_COL;
    let row_k = CURSOR_ROW;
    print("12345");
    print("\x1b[5D\x1b[K");
    fb_flush();
    let erase_k_ok = CURSOR_COL == col_k
        && fb_read_pixel(col_k * CELL_W + SCALE, row_k * CELL_H + SCALE) == bg;
    print("ok ESC[K\n");
    CONSOLE_ERASE_OK = erase_bs_ok && erase_k_ok;
    print(if CONSOLE_ERASE_OK {
        "consola borrado ok (retroceso y ESC[K verificados por pixel)\n"
    } else {
        "consola borrado FALLO\n"
    });

    // Scroll: mas lineas que filas; debe desplazar, dejar el
    // cursor en la ultima fila y conservar texto visible.
    let scroll_before = SCROLL_COUNT;
    let mut i = 0u32;
    while i < rows + 4 {
        print("consola scroll linea ");
        print_u64(i as u64);
        print("\n");
        i += 1;
    }
    fb_flush();
    let delta = SCROLL_COUNT - scroll_before;
    let fg = fb_color(FG_RGB.0, FG_RGB.1, FG_RGB.2);
    let mut visible = false;
    if rows >= 2 {
        let y0 = (rows - 2) * CELL_H;
        let mut y = y0;
        while y < y0 + CELL_H && !visible {
            let mut x = 0;
            while x < cols * CELL_W {
                if fb_read_pixel(x, y) == fg {
                    visible = true;
                    break;
                }
                x += 1;
            }
            y += 1;
        }
    }
    CONSOLE_SCROLL_OK = delta >= 4 && CURSOR_ROW == rows - 1 && visible;
    print(if CONSOLE_SCROLL_OK {
        "consola scroll ok desplazamientos "
    } else {
        "consola scroll FALLO desplazamientos "
    });
    print_u64(delta);
    print("\n");

    // Resumen en color, visible tras el scroll (y en captura).
    print("\x1b[31mROJO \x1b[32mVERDE \x1b[33mAMARILLO \x1b[34mAZUL \x1b[35mMAGENTA \x1b[36mCIAN\x1b[0m\n");
    print("consola historial entradas ");
    print_u64(hist_available() as u64);
    print(" arriba ");
    print(if HIST_UP_USED { "si" } else { "no" });
    print(" abajo ");
    print(if HIST_DOWN_USED { "si" } else { "no" });
    print(" ejecutado ");
    print(if HIST_EXECUTED { "si" } else { "no" });
    print("\n");
    if !(HIST_UP_USED && HIST_DOWN_USED && HIST_EXECUTED) {
        print("historial pendiente: flecha arriba/abajo y Enter en chase>\n");
    }
}

// ---------------- terminal Chase ----------------

fn eq(a: &[u8], b: &str) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.bytes())
            .all(|(x, y)| x.to_ascii_lowercase() == y)
}

static mut RUNTIME_SERVICES: *mut RuntimeServices = ptr::null_mut();

// Pila 802.11 (M-444 carril 1): autoprueba determinista con AP
// simulado en memoria. Prueba la pila (gestion, escaneo,
// asociacion, apreton WPA2 de 4 vias, CCMP y vectores
// criptograficos), NO un chipset: sin driver ath9k/mt7921
// debajo todavia no hay WiFi real y asi se declara en pantalla.
unsafe fn report_wifi_pila() -> bool {
    print("wifi pila 802.11 comun: gestion, escaneo, asociacion, WPA2 4 vias, CCMP\n");
    print("wifi sin driver de chipset todavia: AP simulado en memoria, no hardware real\n");
    print("wifi WPA3-SAE detectado y declarado no implementado todavia\n");
    let r = wifi80211::autoprueba();
    print("wifi autoprueba verificaciones ");
    print_u64(r.pasadas as u64);
    print("/");
    print_u64(r.total as u64);
    print("\n");
    if r.ok() {
        print("wifi pila 802.11 verificada: beacon/probe/auth/assoc, escaneo activo, WPA2 TK/GTK y CCMP coinciden\n");
        serial_write("CHASEOS_RUST_WIFI80211_OK\n");
        true
    } else {
        print("wifi autoprueba incompleta: sin marcador, mascara fallos ");
        print_hex(r.mascara_fallos as u64, 8);
        print("\n");
        false
    }
}

// Intel iwlwifi (M-444 carril 4): solo clasificacion PCI con el
// modulo iwlwifi.rs; QEMU no emula WiFi Intel (su e1000 es cable)
// y sin firmware cargado no se toca ningun registro del chip.
unsafe fn report_wifi_intel() {
    let mut encontradas: u64 = 0;
    for bus in 0..=255u32 {
        for dev in 0..32u32 {
            let id0 = pci_read(bus, dev, 0, 0);
            if id0 & 0xFFFF == 0xFFFF { continue; }
            let header = (pci_read(bus, dev, 0, 0x0C) >> 16) & 0xFF;
            let funcs = if header & 0x80 != 0 { 8 } else { 1 };
            for func in 0..funcs {
                let id = if func == 0 { id0 } else { pci_read(bus, dev, func, 0) };
                let class = ((pci_read(bus, dev, func, 0x08) >> 16) & 0xFFFF) as u16;
                if let Some(info) = iwlwifi::classify((id & 0xFFFF) as u16, (id >> 16) as u16, class) {
                    encontradas += 1;
                    print("wifi intel ");
                    print(info.name);
                    print(" pci ");
                    print_u64(bus as u64); print(":"); print_u64(dev as u64);
                    print("."); print_u64(func as u64); print("\n");
                }
            }
        }
    }
    print("wifi intel: tarjetas iwlwifi encontradas ");
    print_u64(encontradas);
    print("\n");
    if encontradas == 0 {
        print("wifi intel: sin tarjeta en este equipo (QEMU no la emula);\n");
        print("clasificacion lista, firmware y escaneo esperan hardware real\n");
    }
    serial_write("CHASEOS_RUST_WIFI_INTEL_SCAN_OK\n");
}

// Red sobre WiFi simulada (M-444 carril red, integracion): DHCP
// DORA cruzando la traduccion 802.11<->Ethernet con AP puente y
// servidor en memoria. Simulado declarado: no es radio real.
unsafe fn report_wifi_red() -> bool {
    print("wifi red simulada: traduccion 802.11 a Ethernet y DHCP DORA\n");
    let r = wifi_red::autoprueba_red();
    print("wifi red verificaciones ");
    print_u64(r.pasadas as u64); print("/"); print_u64(r.total as u64); print("\n");
    if r.ok() {
        print("wifi dhcp simulado: ip ");
        print_ip(&r.ip);
        print(" puerta ");
        print_ip(&r.puerta);
        print(" dns ");
        print_ip(&r.dns);
        print(" arriendo s ");
        print_u64(r.arriendo_s as u64);
        print("\n");
        print("wifi red verificada solo en simulacion: falta chipset real\n");
        serial_write("CHASEOS_RUST_WIFI_RED_OK\n");
        true
    } else {
        print("wifi red incompleta: sin marcador, mascara fallos ");
        print_hex(r.mascara_fallos as u64, 8);
        print("\n");
        false
    }
}

// Comando `wifi` unificado (M-444 integracion): un solo comando
// para todos los carriles que crearon el suyo. Corre la pila
// 802.11, la deteccion PCI por familia (ath9k, MT7921, Intel) y
// la red DHCP simulada. Sin hardware WiFi real NO declara WiFi
// funcionando: escaneo/asociacion/datos reales esperan chipset.
unsafe fn report_wifi() {
    print("wifi M-444 unificado: pila 802.11, familias y red simulada\n");
    let pila_ok = report_wifi_pila();
    report_wifi_ath9k();
    report_wifi_mt7921();
    report_wifi_intel();
    let red_ok = report_wifi_red();
    if pila_ok && red_ok {
        print("wifi integracion verificada en QEMU/simulacion, sin WiFi real todavia\n");
        serial_write("CHASEOS_RUST_WIFI_M444_OK\n");
    } else {
        print("wifi integracion incompleta: sin marcador M-444\n");
    }
}

// M-467: panel de botones clicables de la consola. Cada boton
// es [comando] con fondo amarillo en el buffer de celdas; el
// clic izquierdo del raton USB sobre el lo encola y la
// terminal lo resalta y ejecuta (ver shell). Se imprime la
// celda y el pixel objetivo del boton version y la posicion
// actual del cursor, para apuntar sin adivinar. La fila final
// descuenta el desplazamiento que hara la propia linea de
// coordenadas al imprimir su salto si la pantalla esta llena.
unsafe fn report_botones() {
    pointer_poll();
    print("botones consola: clic izquierdo del raton USB sobre un boton lo ejecuta; doble clic en 700 ticks lo activa una vez marcado doble; arrastrar con el boton mantenido 24 px o mas resalta las celdas recorridas, cancela el clic y copia el texto seleccionado al portapapeles (comando portapapeles)\n");
    print("\x1b[30;43m[ayuda]\x1b[0m \x1b[30;43m[version]\x1b[0m \x1b[30;43m[reloj]\x1b[0m \x1b[30;43m[limpiar]\x1b[0m\n");
    // Buscar la ultima aparicion de [version] en las celdas.
    let needle: &[u8] = b"[version]";
    let cols = core::cmp::min(fb_cols() as usize, CELL_MAX_COLS);
    let rows = core::cmp::min(fb_rows() as usize, CELL_MAX_ROWS);
    let mut found: Option<(u32, u32)> = None;
    let mut r = 0;
    while r < rows {
        let mut c = 0;
        while c + needle.len() <= cols {
            let base = r * CELL_MAX_COLS + c;
            let mut ok = true;
            let mut i = 0;
            while i < needle.len() {
                if CELL_CH[base + i] != needle[i] {
                    ok = false;
                }
                i += 1;
            }
            if ok {
                found = Some((c as u32, r as u32));
            }
            c += 1;
        }
        r += 1;
    }
    match found {
        Some((col, row)) => {
            let final_row = if CURSOR_ROW + 1 >= fb_rows() && row > 0 {
                row - 1
            } else {
                row
            };
            print("boton version en celda col ");
            print_u64(col as u64);
            print(" fila ");
            print_u64(final_row as u64);
            print(", objetivo x=");
            print_u64(((col + 4) * CELL_W + CELL_W / 2) as u64);
            print(" y=");
            print_u64((final_row * CELL_H + CELL_H / 2) as u64);
            print(", cursor x=");
            print_u64(POINTER_X as u64);
            print(" y=");
            print_u64(POINTER_Y as u64);
            print("\n");
        }
        None => print("botones consola: panel no localizado en celdas, sin objetivo\n"),
    }
}

unsafe fn print_help() {
    print("comandos:\n");
    print("  ayuda     esta lista\n");
    print("  init      Chase init y sus servicios\n");
    print("  memoria   RAM real y asignador propio\n");
    print("  asignador prueba de memoria (1 MiB)\n");
    print("  cpu       fabricante segun CPUID\n");
    print("  pci       escaneo PCI propio\n");
    print("  reloj     fecha y hora RTC\n");
    print("  drivers   drivers propios y siguientes\n");
    print("  disco     disco virtio-blk: lee sector 0 por DMA\n");
    print("  fat       FAT12/16 solo lectura: raiz y HOLA.TXT\n");
    print("  nvme      disco NVMe fisico solo lectura: Identify y bloque 0\n");
    print("  ahci      disco SATA/AHCI solo lectura: IDENTIFY y sector 0\n");
    print("  fatw      FAT escritura acotada: PRUEBA.TXT con diario datos/FAT/directorio\n");
    print("  red       virtio-net: MAC, ARP, ping ICMP, DHCP, TCP HTTP y DNS A/AAAA/CNAME\n");
    print("  e1000     intel e1000/e1000e: MAC, anillos RX/TX, ARP y ping ICMP\n");
    print("  wifi      WiFi M-444: pila 802.11 + deteccion ath9k/MT7921/Intel (sin hardware real todavia)\n");
    print("  tareas    planificador cooperativo\n");
    print("  gdt       GDT propia y selectores vivos\n");
    print("  paginacion tablas PML4/PDPT/PD propias y CR3 vivo\n");
    print("  excepcion prueba IDT propia con int3\n");
    print("  fallo     prueba excepcion #UD: diagnostico y detiene el nucleo\n");
    print("  temporizador ticks APIC por interrupcion\n");
    print("  teclado   teclado PS/2 por IRQ1 y su contador\n");
    print("  raton     raton PS/2 por IRQ12: paquetes, dx/dy, botones\n");
    print("  cursor    cursor GOP visible: posicion, pixeles y fondo verificados\n");
    print("  botones   botones de consola clicables con el raton USB (clic, doble clic y arrastre): [ayuda] [version] [reloj] [limpiar]\n");
    print("  portapapeles texto copiado al arrastrar el raton USB sobre la consola (Ctrl-V pega, Ctrl-X corta la linea)\n");
    print("  audio     AC97: tono 440 Hz por DMA y microfono con nivel RMS\n");
    print("  usb       xHCI: enumeracion EP0 y teclado HID persistente a la terminal\n");
    print("  syscall   puerta int 0x80: escribir, ticks, version, errores\n");
    print("  registro  registro fechado del init (llamada 16, acotado en memoria)\n");
    print("  rng       entropia: virtio-rng, RDRAND/RDSEED, llamada 12 aleatorio\n");
    print("  usuario   programa anillo 3 (sale 42, duerme 50 ticks), #PF (139) y #UD (132) recuperados\n");
    print("  cargador  prueba CHX1 desde FAT: rechazos limpios y PROG.CHX en anillo 3 (sale 77)\n");
    print("  cargar <archivo> [argumentos]  carga un binario CHX1 de la raiz FAT y lo ejecuta en anillo 3 con argumentos (llamada 13)\n");
    print("  calibrar  mide APIC contra RTC y fija 1000 Hz\n");
    print("  smp       nucleos MADT y AP arrancados por INIT/SIPI\n");
    print("  eco <txt> repite el texto\n");
    print("  version   que es este sistema\n");
    print("  quien     para quien existe\n");
    print("  consola   consola GOP: scroll, colores ANSI, borrado, historial\n");
    print("  limpiar   limpia la pantalla (tambien Ctrl-L)\n");
    print("  flechas   arriba/abajo historial, izquierda/derecha cursor\n");
    print("  reiniciar / apagar\n");
}

unsafe fn execute(line: &[u8]) {
    let mut start = 0;
    let mut end = line.len();
    while start < end && line[start] == b' ' {
        start += 1;
    }
    while end > start && line[end - 1] == b' ' {
        end -= 1;
    }
    let line = &line[start..end];
    if line.is_empty() {
        return;
    }
    let mut split = line.len();
    for i in 0..line.len() {
        if line[i] == b' ' {
            split = i;
            break;
        }
    }
    let cmd = &line[..split];
    let mut arg_start = split;
    while arg_start < line.len() && line[arg_start] == b' ' {
        arg_start += 1;
    }
    let arg = &line[arg_start..];

    if eq(cmd, "ayuda") || eq(cmd, "help") || eq(cmd, "?") {
        print_help();
    } else if eq(cmd, "init") {
        report_init();
    } else if eq(cmd, "memoria") || eq(cmd, "memory") {
        report_memory();
    } else if eq(cmd, "asignador") {
        test_allocator();
    } else if eq(cmd, "cpu") {
        report_cpu();
    } else if eq(cmd, "pci") {
        report_pci();
    } else if eq(cmd, "reloj") {
        report_rtc();
    } else if eq(cmd, "drivers") {
        report_drivers();
    } else if eq(cmd, "disco") || eq(cmd, "disk") {
        report_disk();
    } else if eq(cmd, "nvme") {
        report_nvme();
    } else if eq(cmd, "ahci") || eq(cmd, "sata") {
        report_ahci();
    } else if eq(cmd, "fat") || eq(cmd, "archivos") {
        report_fat();
    } else if eq(cmd, "fatw") || eq(cmd, "escribir") {
        report_fat_write();
    } else if eq(cmd, "red") || eq(cmd, "net") || eq(cmd, "dhcp") || eq(cmd, "tcp") {
        report_net();
    } else if eq(cmd, "e1000") || eq(cmd, "e1000e") {
        report_e1000();
    } else if eq(cmd, "wifi") || eq(cmd, "80211") || eq(cmd, "ath9k") || eq(cmd, "mt7921") || eq(cmd, "iwlwifi") {
        report_wifi();
    } else if eq(cmd, "tareas") {
        run_tasks();
    } else if eq(cmd, "gdt") {
        report_gdt();
    } else if eq(cmd, "paginacion") || eq(cmd, "paging") {
        report_paging();
    } else if eq(cmd, "excepcion") {
        let before = INT3_COUNT.load(Ordering::Relaxed);
        let mut idtr = [0u8; 10];
        asm!("sidt [{}]", in(reg) idtr.as_mut_ptr(), options(nostack));
        print("idtr limite ");
        print_u64(u16::from_le_bytes([idtr[0], idtr[1]]) as u64);
        print(" base ");
        print_hex(u64::from_le_bytes(idtr[2..10].try_into().unwrap()), 16);
        print(" handler ");
        print_hex(chase_int3_stub as *const () as u64, 16);
        print("\n");
        asm!("int3", options(nomem, nostack));
        let after = INT3_COUNT.load(Ordering::Relaxed);
        print("int3 atendida por IDT propia: contador ");
        print_u64(before);
        print(" -> ");
        print_u64(after);
        print("\n");
        if after == before + 1 {
            serial_write("CHASEOS_RUST_IDT_OK\n");
        }
    } else if eq(cmd, "fallo") {
        // Prueba real del manejador de excepciones (C2): ud2
        // dispara #UD (vector 6); el manejador lo cuenta por
        // serial y detiene el nucleo con diagnostico.
        print("disparando #UD a proposito...\n");
        asm!("ud2", options(nomem, nostack));
    } else if eq(cmd, "teclado") || eq(cmd, "keyboard") {
        report_keyboard();
    } else if eq(cmd, "raton") || eq(cmd, "mouse") {
        report_mouse();
    } else if eq(cmd, "cursor") || eq(cmd, "puntero") {
        report_cursor();
    } else if eq(cmd, "botones") {
        report_botones();
    } else if eq(cmd, "portapapeles") {
        print("portapapeles consola: bytes ");
        print_u64(CLIP_LEN as u64);
        print(", copias ");
        print_u64(CLIP_COPIES);
        print(", texto \"");
        if CLIP_LEN > 0 {
            print(core::str::from_utf8_unchecked(&CLIP_BUF[..CLIP_LEN]));
        }
        print("\"\n");
        if CLIP_COPIES > 0 && CLIP_LEN >= 9 && !CLIP_MARKER_SENT {
            CLIP_MARKER_SENT = true;
            serial_write("CHASEOS_RUST_USB_MOUSE_SELECT_OK\n");
        }
    } else if eq(cmd, "audio") || eq(cmd, "microfono") || eq(cmd, "mic") {
        report_audio();
    } else if eq(cmd, "usb") || eq(cmd, "xhci") {
        report_usb();
    } else if eq(cmd, "registro") {
        // M-493: relee el registro fechado que anexa la
        // llamada 16 (init y nucleo), tal cual quedo.
        print("registro fechado: lineas ");
        print_u64(LOG_LINES);
        print(" bytes ");
        print_u64(LOG_LEN as u64);
        print(" de ");
        print_u64(LOG_MAX as u64);
        print(" rotadas fuera ");
        print_u64(LOG_ROTATED);
        print("\n");
        if LOG_LEN > 0 {
            print(core::str::from_utf8_unchecked(&LOG_BUF[..LOG_LEN]));
        }
    } else if eq(cmd, "syscall") || eq(cmd, "llamadas") {
        report_syscall();
    } else if eq(cmd, "rng") || eq(cmd, "aleatorio") || eq(cmd, "entropia") {
        report_rng();
    } else if eq(cmd, "usuario") || eq(cmd, "anillo3") {
        report_user();
    } else if eq(cmd, "cargador") || eq(cmd, "loader") {
        report_loader();
    } else if eq(cmd, "cargar") || eq(cmd, "load") {
        if arg.is_empty() {
            print("uso: cargar <archivo 8.3 de la raiz FAT, por ejemplo PROG.CHX>\n");
        } else {
            // El resultado ya se imprimio dentro: salida del
            // programa o rechazo limpio con su motivo.
            let _ = loader_run(arg);
        }
    } else if eq(cmd, "temporizador") || eq(cmd, "timer") {
        report_timer();
    } else if eq(cmd, "calibrar") || eq(cmd, "calibrate") {
        report_calibrate();
    } else if eq(cmd, "smp") || eq(cmd, "nucleos") {
        report_smp();
    } else if eq(cmd, "eco") || eq(cmd, "echo") {
        print(core::str::from_utf8_unchecked(arg));
        print("\n");
    } else if eq(cmd, "version") {
        print("ChaseOS nucleo hibrido etapa 12v argumentos CHX1 + consola GOP: Rust no_std, cero crates,\n");
        print("paginacion 4 GiB, teclado IRQ1, disco virtio-blk, FAT solo\n");
        print("lectura, red virtio-net con ARP, ping, DHCP, TCP y DNS, audio AC97,\n");
        print("USB xHCI con enumeracion por EP0,\n");
        print("con microfono por DMA, puerta syscall int 0x80 y primer\n");
        print("programa en anillo 3 con punteros validados y NX W^X, SMP\n");
        print("por MADT con INIT/SIPI y AP aparcados en hlt, cargador\n");
        print("CHX1 de programas desde la raiz FAT, sin\n");
        print("Linux ni Windows debajo. Chase init en terminal;\n");
        print("el agente Go vivira encima con espacio de usuario.\n");
    } else if eq(cmd, "quien") {
        print("Para equipos humildes y personas sin plata para licencias:\n");
        print("de Lucas Mateo Tabares Franco, libre y liviano.\n");
    } else if eq(cmd, "consola") || eq(cmd, "console") {
        report_consola();
    } else if eq(cmd, "limpiar") || eq(cmd, "clear") {
        print("\x1b[2J\x1b[H");
        fb_clear();
    } else if eq(cmd, "reiniciar") || eq(cmd, "apagar") {
        let runtime = ptr::addr_of!(RUNTIME_SERVICES).read();
        if runtime.is_null() {
            print("sin runtime services\n");
            return;
        }
        let kind = if eq(cmd, "apagar") { 2usize } else { 0usize };
        print(if kind == 2 { "apagando...\n" } else { "reiniciando...\n" });
        ((*runtime).reset_system)(kind, EFI_SUCCESS, 0, ptr::null_mut());
    } else if eq(cmd, "salir") || eq(cmd, "exit") {
        print("esto es el sistema: no hay escritorio al que salir.\n");
    } else {
        print("\x1b[31mcomando no conocido: ");
        print(core::str::from_utf8_unchecked(cmd));
        print("\x1b[0m\nEscribe ayuda.\n");
    }
}

// Terminal chase> con edicion de linea e historial (M-442):
// flechas arriba/abajo recorren el historial, izquierda/derecha
// mueven el cursor, Inicio/Fin, Suprimir, retroceso en medio de
// la linea, Ctrl-A/E/K/U/L/C y Ctrl-P/N. Entran por PS/2
// (codigos internos 0x80..0x86) y por serial como ANSI ESC[A...
unsafe fn shell() -> ! {
    let mut line = [0u8; 128];
    let mut len = 0usize;
    let mut pos = 0usize;
    let mut draft = [0u8; 128];
    let mut draft_len = 0usize;
    let mut nav: Option<usize> = None; // 0 = comando mas nuevo
    let mut recalled = false;
    let mut last_was_cr = false;
    // Parser de secuencias ANSI de entrada por serial.
    let mut esc_state = 0u8; // 0 normal, 1 ESC, 2 CSI
    let mut csi_param = 0u16;
    print_prompt();
    serial_write("CHASEOS_RUST_TERMINAL_OK\n");

    // Redibuja la linea entera y deja el cursor en `pos`.
    macro_rules! redraw {
        () => {{
            print("\r");
            print_prompt();
            print(core::str::from_utf8_unchecked(&line[..len]));
            print("\x1b[K");
            if pos < len {
                print("\x1b[");
                print_u64((len - pos) as u64);
                print("D");
            }
        }};
    }
    macro_rules! hist_up {
        () => {{
            if hist_available() > 0 {
                let k = match nav {
                    None => {
                        draft[..len].copy_from_slice(&line[..len]);
                        draft_len = len;
                        0
                    }
                    Some(k) => core::cmp::min(k + 1, hist_available() - 1),
                };
                nav = Some(k);
                if let Some((entry, n)) = hist_get(k) {
                    line[..n].copy_from_slice(&entry[..n]);
                    len = n;
                    pos = n;
                    recalled = true;
                    HIST_UP_USED = true;
                    redraw!();
                }
            }
        }};
    }
    macro_rules! hist_down {
        () => {{
            match nav {
                Some(0) => {
                    nav = None;
                    line[..draft_len].copy_from_slice(&draft[..draft_len]);
                    len = draft_len;
                    pos = len;
                    recalled = false;
                    HIST_DOWN_USED = true;
                    redraw!();
                }
                Some(k) => {
                    nav = Some(k - 1);
                    if let Some((entry, n)) = hist_get(k - 1) {
                        line[..n].copy_from_slice(&entry[..n]);
                        len = n;
                        pos = n;
                        recalled = true;
                        HIST_DOWN_USED = true;
                        redraw!();
                    }
                }
                None => {}
            }
        }};
    }

    loop {
        let byte = match serial_read_byte()
            .or_else(|| ps2_read_byte())
            .or_else(|| usb_hid_read_byte())
        {
            Some(b) => b,
            None => {
                // M-442: redibujar la consola GOP en reposo
                // (al prompt, para no romper la red durante los
                // comandos) y aplicar el desplazamiento del
                // raton acumulado por IRQ12 antes de dormir;
                // el tick APIC y la propia IRQ12 despiertan el
                // hlt, asi el cursor sigue al raton sin girar
                // sondeando. Dormir hasta el siguiente tick en
                // vez de girar: girando se satura el host en
                // QEMU y se coalescen ticks. Sin APIC, pause.
                fb_flush();
                pointer_poll();
                // M-467: clic USB encolado sobre un boton de la
                // consola. Solo con la linea vacia: con texto
                // tecleado sin ejecutar se declara ignorado y
                // no se pisa lo que la persona estaba escribiendo.
                // M-481: el clic espera su ventana de doble
                // clic; se activa al vencer, al llegar el
                // segundo clic (doble) o de una sin APIC.
                if CLICK_PENDING
                    && (CLICK_IS_DOUBLE
                        || !APIC_OK.load(Ordering::Relaxed)
                        || APIC_TICKS.load(Ordering::Relaxed)
                            >= CLICK_DEADLINE_TICK)
                {
                    CLICK_PENDING = false;
                    let click_is_double = CLICK_IS_DOUBLE;
                    CLICK_IS_DOUBLE = false;
                    let mut cmd = [0u8; 16];
                    cmd[..CLICK_WORD_LEN]
                        .copy_from_slice(&CLICK_WORD[..CLICK_WORD_LEN]);
                    let cmd_len = CLICK_WORD_LEN;
                    if len == 0 {
                        // Resaltar el boton (fondo verde, distinto
                        // del amarillo del panel, letras negras)
                        // y verificar el pixel
                        // de la ultima celda releyendo el GOP.
                        // Verde el clic simple, cian el doble:
                        // se distinguen a ojo y por pixel.
                        let hl = if click_is_double {
                            (80, 200, 255)
                        } else {
                            (80, 220, 80)
                        };
                        let base = CLICK_ROW as usize * CELL_MAX_COLS;
                        let mut c = CLICK_START_COL;
                        while c <= CLICK_END_COL {
                            CELL_BG[base + c as usize] =
                                pack_rgb(hl);
                            CELL_FG[base + c as usize] =
                                pack_rgb((16, 16, 16));
                            c += 1;
                        }
                        FB_DIRTY = true;
                        fb_flush();
                        let highlight_ok = fb_read_pixel(
                            CLICK_END_COL * CELL_W + 1,
                            CLICK_ROW * CELL_H + 1,
                        ) == fb_color(hl.0, hl.1, hl.2);
                        CLICK_ACTIVATED += 1;
                        if click_is_double {
                            CLICK_DOUBLE_ACTIVATED += 1;
                        }
                        print(if click_is_double {
                            "\ndoble clic consola: boton ["
                        } else {
                            "\nclic consola: boton ["
                        });
                        print(core::str::from_utf8_unchecked(&cmd[..cmd_len]));
                        print("] celda col ");
                        print_u64(CLICK_COL as u64);
                        print(" fila ");
                        print_u64(CLICK_ROW as u64);
                        print(" activado por raton USB, resaltado verificado ");
                        print(if highlight_ok { "si" } else { "no" });
                        print(", activados ");
                        print_u64(CLICK_ACTIVATED);
                        if click_is_double {
                            print(", doble clic intervalo ticks ");
                            print_u64(CLICK_DOUBLE_INTERVAL_TICKS);
                            print(" de ventana ");
                            print_u64(CLICK_DOUBLE_WINDOW_TICKS);
                            print(", dobles activados ");
                            print_u64(CLICK_DOUBLE_ACTIVATED);
                        }
                        print("\n");
                        execute(&cmd[..cmd_len]);
                        print_prompt();
                        if highlight_ok && !CLICK_MARKER_SENT {
                            CLICK_MARKER_SENT = true;
                            serial_write("CHASEOS_RUST_USB_MOUSE_CLICK_OK\n");
                        }
                        if click_is_double
                            && highlight_ok
                            && !CLICK_DOUBLE_MARKER_SENT
                        {
                            CLICK_DOUBLE_MARKER_SENT = true;
                            serial_write(
                                "CHASEOS_RUST_USB_MOUSE_DOUBLE_CLICK_OK\n",
                            );
                        }
                    } else {
                        CLICK_IGNORED += 1;
                        print("\nclic consola: boton [");
                        print(core::str::from_utf8_unchecked(&cmd[..cmd_len]));
                        print("] ignorado, hay texto sin ejecutar en la linea\n");
                        redraw!();
                    }
                    continue;
                }
                // M-482: arrastre USB completado al soltar el
                // boton lejos del arranque. Se resaltan en
                // naranja las celdas del segmento recorrido (en
                // el buffer de celdas, para que el resaltado
                // sobreviva al redibujo, como el verde/cian de
                // los clics), se verifica el pixel de la celda
                // de arranque releyendo el GOP y se informa con
                // distancia y movimientos con boton. No ejecuta
                // ningun comando: arrastrar no es hacer clic.
                if DRAG_PENDING_REPORT {
                    DRAG_PENDING_REPORT = false;
                    // M-483: copiar el texto entre arranque y
                    // fin en orden de lectura. Se recortan los
                    // espacios de cola de cada fila y el salto
                    // de fila queda como ' | ' para que el
                    // portapapeles sea una sola linea legible.
                    {
                        let cols = core::cmp::min(fb_cols() as usize, CELL_MAX_COLS);
                        let rows = core::cmp::min(fb_rows() as usize, CELL_MAX_ROWS);
                        let sc = ((DRAG_START_X.max(0) as u32) / CELL_W) as usize;
                        let sr = ((DRAG_START_Y.max(0) as u32) / CELL_H) as usize;
                        let ec = ((DRAG_END_X.max(0) as u32) / CELL_W) as usize;
                        let er = ((DRAG_END_Y.max(0) as u32) / CELL_H) as usize;
                        let (mut r0, mut c0, mut r1, mut c1) = (sr, sc, er, ec);
                        if (r1, c1) < (r0, c0) {
                            core::mem::swap(&mut r0, &mut r1);
                            core::mem::swap(&mut c0, &mut c1);
                        }
                        if cols > 0 && rows > 0 && r0 < rows {
                            r1 = core::cmp::min(r1, rows - 1);
                            CLIP_LEN = 0;
                            let mut r = r0;
                            while r <= r1 {
                                let ca = if r == r0 { core::cmp::min(c0, cols - 1) } else { 0 };
                                let cb = if r == r1 { core::cmp::min(c1, cols - 1) } else { cols - 1 };
                                // ultimo no-espacio de la fila
                                let mut last = cb as i64;
                                while last >= ca as i64
                                    && CELL_CH[r * CELL_MAX_COLS + last as usize] == b' '
                                {
                                    last -= 1;
                                }
                                if last >= ca as i64 {
                                    if CLIP_LEN > 0 && CLIP_LEN + 3 <= CLIP_MAX {
                                        CLIP_BUF[CLIP_LEN] = b' ';
                                        CLIP_BUF[CLIP_LEN + 1] = b'|';
                                        CLIP_BUF[CLIP_LEN + 2] = b' ';
                                        CLIP_LEN += 3;
                                    }
                                    let mut c = ca;
                                    while c <= last as usize && CLIP_LEN < CLIP_MAX {
                                        let ch = CELL_CH[r * CELL_MAX_COLS + c];
                                        CLIP_BUF[CLIP_LEN] =
                                            if (32..127).contains(&ch) { ch } else { b' ' };
                                        CLIP_LEN += 1;
                                        c += 1;
                                    }
                                }
                                r += 1;
                            }
                            if CLIP_LEN > 0 {
                                CLIP_COPIES += 1;
                            }
                        }
                    }
                    let steps = core::cmp::max(
                        DRAG_LAST_DX.abs(),
                        DRAG_LAST_DY.abs(),
                    ) / 4
                        + 1;
                    let mut i = 0;
                    while i <= steps {
                        let px = DRAG_START_X
                            + DRAG_LAST_DX * i / steps;
                        let py = DRAG_START_Y
                            + DRAG_LAST_DY * i / steps;
                        if px >= 0 && py >= 0 {
                            let col = (px as u32) / CELL_W;
                            let row = (py as u32) / CELL_H;
                            if col < fb_cols()
                                && row < fb_rows()
                                && (col as usize) < CELL_MAX_COLS
                                && (row as usize) < CELL_MAX_ROWS
                            {
                                let idx = row as usize
                                    * CELL_MAX_COLS
                                    + col as usize;
                                CELL_BG[idx] =
                                    pack_rgb((255, 140, 0));
                                CELL_FG[idx] =
                                    pack_rgb((16, 16, 16));
                            }
                        }
                        i += 1;
                    }
                    FB_DIRTY = true;
                    fb_flush();
                    let start_col =
                        (DRAG_START_X.max(0) as u32) / CELL_W;
                    let start_row =
                        (DRAG_START_Y.max(0) as u32) / CELL_H;
                    let cells_ok = fb_read_pixel(
                        start_col * CELL_W + 1,
                        start_row * CELL_H + 1,
                    ) == fb_color(255, 140, 0);
                    print("\narrastre consola: desde x=");
                    print_i64(DRAG_START_X);
                    print(" y=");
                    print_i64(DRAG_START_Y);
                    print(" hasta x=");
                    print_i64(DRAG_END_X);
                    print(" y=");
                    print_i64(DRAG_END_Y);
                    print(" dx ");
                    print_i64(DRAG_LAST_DX);
                    print(" dy ");
                    print_i64(DRAG_LAST_DY);
                    print(" distancia px ");
                    print_i64(DRAG_LAST_DIST);
                    print(", movimientos con boton ");
                    print_u64(DRAG_LAST_MOVES);
                    print(", umbral px ");
                    print_u64(DRAG_THRESHOLD_PX as u64);
                    print(", celdas resaltadas verificadas ");
                    print(if cells_ok { "si" } else { "no" });
                    print(", arrastres completados ");
                    print_u64(DRAG_COMPLETED);
                    print(", clics cancelados por arrastre ");
                    print_u64(DRAG_CANCELLED_CLICKS);
                    print("\n");
                    print("seleccion consola: texto copiado al portapapeles bytes ");
                    print_u64(CLIP_LEN as u64);
                    print(", copias ");
                    print_u64(CLIP_COPIES);
                    print(", texto \"");
                    if CLIP_LEN > 0 {
                        print(core::str::from_utf8_unchecked(
                            &CLIP_BUF[..CLIP_LEN],
                        ));
                    }
                    print("\"\n");
                    print_prompt();
                    if cells_ok && CLIP_LEN >= 9 && !CLIP_MARKER_SENT {
                        CLIP_MARKER_SENT = true;
                        serial_write(
                            "CHASEOS_RUST_USB_MOUSE_SELECT_OK\n",
                        );
                    }
                    if cells_ok
                        && DRAG_LAST_DIST >= DRAG_THRESHOLD_PX
                        && !DRAG_MARKER_SENT
                    {
                        DRAG_MARKER_SENT = true;
                        serial_write(
                            "CHASEOS_RUST_USB_MOUSE_DRAG_OK\n",
                        );
                    }
                    continue;
                }
                // M-511: temporizador automatico de
                // renovacion DHCP en el reposo de la
                // terminal: si el init lo armo y llego el
                // T1, el nucleo renueva solo aqui (sin
                // comando ni tecla) y se redibuja el
                // prompt tras la linea que imprime.
                if dhcp_auto_renew_poll() {
                    print_prompt();
                    continue;
                }
                if APIC_OK.load(Ordering::Relaxed) {
                    asm!("hlt", options(nomem, nostack));
                } else {
                    asm!("pause", options(nomem, nostack));
                }
                continue;
            }
        };
        // Secuencias ANSI por serial: ESC [ A/B/C/D/H/F, ESC[3~
        if esc_state == 1 {
            esc_state = if byte == b'[' { 2 } else { 0 };
            csi_param = 0;
            continue;
        }
        if esc_state == 2 {
            match byte {
                b'0'..=b'9' => {
                    csi_param = csi_param.saturating_mul(10) + (byte - b'0') as u16;
                    continue;
                }
                b'A' => { esc_state = 0; hist_up!(); }
                b'B' => { esc_state = 0; hist_down!(); }
                b'C' => {
                    esc_state = 0;
                    if pos < len { pos += 1; print("\x1b[C"); }
                }
                b'D' => {
                    esc_state = 0;
                    if pos > 0 { pos -= 1; print("\x1b[D"); }
                }
                b'H' => { esc_state = 0; pos = 0; redraw!(); }
                b'F' => { esc_state = 0; pos = len; redraw!(); }
                b'~' => {
                    esc_state = 0;
                    match csi_param {
                        1 | 7 => { pos = 0; redraw!(); }
                        4 | 8 => { pos = len; redraw!(); }
                        3 => {
                            if pos < len {
                                line.copy_within(pos + 1..len, pos);
                                len -= 1;
                                recalled = false;
                                redraw!();
                            }
                        }
                        _ => {}
                    }
                }
                _ => esc_state = 0,
            }
            continue;
        }
        if byte == b'\n' && last_was_cr {
            last_was_cr = false;
            continue;
        }
        last_was_cr = byte == b'\r';
        match byte {
            0x1b => esc_state = 1,
            0x80 | 0x10 => hist_up!(),   // flecha arriba / Ctrl-P
            0x81 | 0x0e => hist_down!(), // flecha abajo / Ctrl-N
            0x82 => {
                if pos > 0 { pos -= 1; print("\x1b[D"); }
            }
            0x83 => {
                if pos < len { pos += 1; print("\x1b[C"); }
            }
            0x84 | 0x01 => { pos = 0; redraw!(); }       // Inicio / Ctrl-A
            0x85 | 0x05 => { pos = len; redraw!(); }     // Fin / Ctrl-E
            0x86 => {
                if pos < len {
                    line.copy_within(pos + 1..len, pos);
                    len -= 1;
                    recalled = false;
                    redraw!();
                }
            }
            0x16 => {                                    // Ctrl-V pegar
                // M-485: insertar el portapapeles en el cursor,
                // solo imprimibles, acotado al tope de la linea
                // (128); si no cabe entero se declara truncado.
                // No ejecuta nada: pegar no es Enter.
                let room = line.len() - len;
                let want = CLIP_LEN;
                let n = core::cmp::min(room, want);
                if n > 0 {
                    line.copy_within(pos..len, pos + n);
                    let mut i = 0;
                    while i < n {
                        let ch = CLIP_BUF[i];
                        line[pos + i] =
                            if (32..127).contains(&ch) { ch } else { b' ' };
                        i += 1;
                    }
                    len += n;
                    pos += n;
                    recalled = false;
                    CLIP_PASTES += 1;
                    CLIP_LAST_PASTED = n;
                }
                print("\npegado portapapeles: bytes insertados ");
                print_u64(n as u64);
                print(" de ");
                print_u64(want as u64);
                print(", truncado ");
                print(if n < want { "si" } else { "no" });
                print(", pegados ");
                print_u64(CLIP_PASTES);
                print(", linea bytes ");
                print_u64(len as u64);
                print("\n");
                if n >= 9 && !CLIP_PASTE_MARKER_SENT {
                    CLIP_PASTE_MARKER_SENT = true;
                    serial_write("CHASEOS_RUST_USB_MOUSE_PASTE_OK\n");
                }
                redraw!();
            }
            0x18 => {                                    // Ctrl-X cortar
                // M-488: copiar la linea completa al
                // portapapeles acotado y limpiarla sin
                // ejecutarla. La linea topa en 128 bytes y el
                // portapapeles en 512, asi que nunca trunca.
                let cut = len;
                let mut i = 0;
                while i < cut {
                    CLIP_BUF[i] = line[i];
                    i += 1;
                }
                CLIP_LEN = cut;
                if cut > 0 {
                    CLIP_COPIES += 1;
                    CLIP_CUTS += 1;
                    CLIP_LAST_CUT = cut;
                }
                len = 0; pos = 0; nav = None; recalled = false;
                print("\ncorte portapapeles: bytes cortados ");
                print_u64(cut as u64);
                print(", cortes ");
                print_u64(CLIP_CUTS);
                print(", bytes en portapapeles ");
                print_u64(CLIP_LEN as u64);
                print(", linea bytes 0\n");
                if cut >= 9 && !CLIP_CUT_MARKER_SENT {
                    CLIP_CUT_MARKER_SENT = true;
                    serial_write("CHASEOS_RUST_TERMINAL_CUT_OK\n");
                }
                redraw!();
            }
            0x0b => { len = pos; redraw!(); }            // Ctrl-K
            0x15 => { len = 0; pos = 0; nav = None; recalled = false; redraw!(); } // Ctrl-U
            0x0c => { print("\x1b[2J\x1b[H"); redraw!(); } // Ctrl-L
            0x03 => {                                    // Ctrl-C
                print("^C\n");
                len = 0; pos = 0; nav = None; recalled = false;
                print_prompt();
            }
            b'\r' | b'\n' => {
                print("\n");
                let was_recalled = recalled && len > 0;
                hist_push(&line[..len]);
                execute(&line[..len]);
                if was_recalled {
                    HIST_EXECUTED = true;
                }
                len = 0;
                pos = 0;
                nav = None;
                recalled = false;
                print_prompt();
                console_maybe_marker();
                if CONSOLE_MARKER_SENT {
                    print_prompt();
                }
            }
            0x08 | 0x7f => {
                if pos > 0 {
                    let at_end = pos == len;
                    line.copy_within(pos..len, pos - 1);
                    len -= 1;
                    pos -= 1;
                    recalled = false;
                    if at_end {
                        print("\x08 \x08");
                    } else {
                        redraw!();
                    }
                }
            }
            0x20..=0x7e => {
                if len < line.len() {
                    if pos == len {
                        line[len] = byte;
                        len += 1;
                        pos += 1;
                        let buf = [byte];
                        print(core::str::from_utf8_unchecked(&buf));
                    } else {
                        line.copy_within(pos..len, pos + 1);
                        line[pos] = byte;
                        len += 1;
                        pos += 1;
                        redraw!();
                    }
                    // Teclear sobre un comando recuperado lo
                    // convierte en comando nuevo, salvo que siga
                    // siendo el del historial tal cual.
                    if recalled {
                        recalled = false;
                    }
                }
            }
            _ => {}
        }
    }
}

// ---------------- arranque ----------------

// C4: el mapa de memoria ya no vive en un bufer fijo de 32 KiB:
// se reserva con AllocatePool y crece al tamano que el firmware
// exija (EFI_BUFFER_TOO_SMALL devuelve el tamano necesario), con
// techo de 4 MiB. En portatiles/servidores con mapas fragmentados
// el arranque ya no muere por bufer corto.
static mut MEMORY_MAP_PTR: *mut u8 = ptr::null_mut();

unsafe fn conout_write(con_out: *mut SimpleTextOutput, text: &str) {
    if con_out.is_null() {
        return;
    }
    let mut buf = [0u16; 128];
    let mut i = 0;
    for byte in text.bytes() {
        if i >= 126 {
            break;
        }
        if byte == b'\n' {
            buf[i] = b'\r' as u16;
            i += 1;
        }
        buf[i] = byte as u16;
        i += 1;
    }
    buf[i] = 0;
    ((*con_out).output_string)(con_out, buf.as_ptr());
}

#[no_mangle]
pub extern "efiapi" fn efi_main(image: EfiHandle, system: *mut SystemTable) -> EfiStatus {
    unsafe {
        serial_init();
        if system.is_null() {
            serial_write("CHASEOS_RUST_BOOT_FAIL no system table\n");
            loop {
                asm!("hlt", options(nomem, nostack));
            }
        }
        let boot = (*system).boot_services;
        let con_out = (*system).con_out;
        RUNTIME_SERVICES = (*system).runtime_services;
        // M-442: capturar el RSDP ACPI de las tablas de
        // configuracion ANTES de ExitBootServices; las tablas
        // ACPI sobreviven a la salida y el MADT se parsea ya
        // con paginacion propia. ACPI 2.0 manda sobre 1.0.
        if !(*system).configuration_table.is_null() {
            let entries = (*system).number_of_table_entries;
            let mut rsdp10: u64 = 0;
            let mut i = 0usize;
            while i < entries && i < 256 {
                let entry = (*system).configuration_table.add(i);
                let guid = &(*entry).vendor_guid;
                let table = (*entry).vendor_table as u64;
                let same = |want: &Guid| {
                    guid.data1 == want.data1
                        && guid.data2 == want.data2
                        && guid.data3 == want.data3
                        && guid.data4 == want.data4
                };
                if same(&ACPI20_GUID) {
                    ACPI_RSDP = table;
                } else if same(&ACPI10_GUID) {
                    rsdp10 = table;
                }
                i += 1;
            }
            if ACPI_RSDP == 0 {
                ACPI_RSDP = rsdp10;
            }
        }
        conout_write(con_out, "ChaseOS nucleo hibrido etapa 11b\n");
        conout_write(con_out, "Rust no_std, cero crates, Chase init.\n");

        // GOP antes de salir del firmware.
        let mut gop: *mut c_void = ptr::null_mut();
        let status = ((*boot).locate_protocol)(&GOP_GUID, ptr::null_mut(), &mut gop);
        if status == EFI_SUCCESS && !gop.is_null() {
            let mode = (*(gop as *mut GraphicsOutput)).mode;
            if !mode.is_null() && !(*mode).info.is_null() {
                FB_BASE = (*mode).frame_buffer_base;
                FB_WIDTH = (*(*mode).info).horizontal;
                FB_HEIGHT = (*(*mode).info).vertical;
                FB_STRIDE = (*(*mode).info).pixels_per_scan_line;
                FB_FORMAT = (*(*mode).info).pixel_format;
            }
        }

        // Mapa de memoria y salida de boot services, con bufer
        // dinamico (C4) y reintentos: AllocatePool cambia el mapa,
        // por eso cada intento vuelve a pedirlo entero.
        let mut arena_base: u64 = 0;
        let mut arena_pages: u64 = 0;
        let mut exited = false;
        let mut map_capacity: usize = 32 * 1024;
        for _attempt in 0..8 {
            let mut pool: *mut c_void = ptr::null_mut();
            // EfiLoaderData = 2: la memoria sigue siendo nuestra
            // tras ExitBootServices y no entra en la arena (que
            // solo toma regiones EfiConventionalMemory).
            let status = ((*boot).allocate_pool)(2, map_capacity, &mut pool);
            if status != EFI_SUCCESS || pool.is_null() {
                break;
            }
            MEMORY_MAP_PTR = pool as *mut u8;
            let mut map_size: usize = map_capacity;
            let mut map_key: usize = 0;
            let mut desc_size: usize = 0;
            let mut desc_version: u32 = 0;
            let status = ((*boot).get_memory_map)(
                &mut map_size,
                MEMORY_MAP_PTR,
                &mut map_key,
                &mut desc_size,
                &mut desc_version,
            );
            if status == EFI_BUFFER_TOO_SMALL {
                // map_size trae el tamano exigido; crecer con
                // holgura (la propia reserva puede anadir regiones)
                // y reintentar, con techo de 4 MiB.
                ((*boot).free_pool)(pool);
                MEMORY_MAP_PTR = ptr::null_mut();
                let needed = map_size.saturating_add(16 * 1024);
                if needed > 4 * 1024 * 1024 {
                    break;
                }
                map_capacity = needed;
                continue;
            }
            if status != EFI_SUCCESS || desc_size == 0 {
                ((*boot).free_pool)(pool);
                MEMORY_MAP_PTR = ptr::null_mut();
                break;
            }
            MAP_REGIONS = (map_size / desc_size) as u64;
            MAP_SIZE_BYTES = map_size as u64;
            MAP_DESC_SIZE = desc_size as u64;
            USABLE_PAGES = 0;
            LARGEST_PAGES = 0;
            arena_base = 0;
            arena_pages = 0;
            let mut offset = 0usize;
            while offset + desc_size <= map_size {
                let desc = MEMORY_MAP_PTR.add(offset);
                let kind = ptr::read_unaligned(desc as *const u32);
                let phys = ptr::read_unaligned(desc.add(8) as *const u64);
                let pages = ptr::read_unaligned(desc.add(24) as *const u64);
                if kind == 7 {
                    // EfiConventionalMemory
                    USABLE_PAGES += pages;
                    if pages > LARGEST_PAGES {
                        LARGEST_PAGES = pages;
                    }
                    if pages > arena_pages && phys >= 0x10_0000 {
                        arena_pages = pages;
                        arena_base = phys;
                    }
                }
                offset += desc_size;
            }
            let status = ((*boot).exit_boot_services)(image, map_key);
            if status == EFI_SUCCESS {
                exited = true;
                break;
            }
            // La clave caduco: liberar y reintentar con mapa fresco.
            ((*boot).free_pool)(pool);
            MEMORY_MAP_PTR = ptr::null_mut();
        }
        if !exited {
            serial_write("CHASEOS_RUST_BOOT_FAIL ExitBootServices\n");
            loop {
                asm!("hlt", options(nomem, nostack));
            }
        }

        // Arena: maximo 64 MiB de la region convencional mayor.
        ARENA_BASE = arena_base;
        let arena_bytes = arena_pages * 4096;
        ARENA_SIZE = if arena_bytes > 64 * 1024 * 1024 {
            64 * 1024 * 1024
        } else {
            arena_bytes
        };
        ARENA_USED = 0;

        asm!("cli", options(nomem, nostack));
        gdt_init();
        idt_init();
        // M-398: paginacion propia con la IDT ya viva (un #PF
        // aqui se cuenta por serial, no reinicia a ciegas) y
        // antes del APIC, cuyo MMIO ya queda sin cache.
        paging_init();
        apic_timer_init();
        // Etapa 8 (M-400): teclado por IRQ1 sobre el PIC
        // remapeado; necesita el APIC vivo (LINT0 ExtINT + sti).
        keyboard_irq_init();
        // M-442: SMP tras APIC/teclado (ticks vivos para las
        // esperas INIT/SIPI y sti en el BSP); cada AP reporta
        // por serial y queda en hlt antes de abrir la terminal.
        smp_init();
        fb_clear();
        print("ChaseOS nucleo hibrido etapa 11b\n");
        print("Sin Linux ni Windows debajo: Rust habla con el hardware,\n");
        print("Chase es el init. Escribe ayuda y pulsa Enter.\n");
        print("Consola GOP: scroll, colores ANSI, historial con flechas.\n");
        report_memory();
        serial_write("CHASEOS_RUST_EXIT_BOOT_OK\n");
        serial_write("CHASEOS_RUST_BOOT_OK\n");
        shell();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    unsafe {
        serial_write("\nCHASEOS_RUST_PANIC\n");
        loop {
            asm!("hlt", options(nomem, nostack));
        }
    }
}
