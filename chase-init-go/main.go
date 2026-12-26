// Chase init en Go: la capa pesada vive aqui, no en el kernel.
//
// Hoy corre sobre el sistema de desarrollo para probar el contrato;
// en ChaseOS correra como PID 1 sobre las llamadas al sistema del
// kernel Rust. Detecta la RAM del equipo y sugiere modelo local o
// API propia, como ordeno Lucas: nada precargado, todo segun equipo.
// Contrato de RAM (M-489): en el anfitrion sale de /proc/meminfo;
// encima del kernel propio la entrega la llamada 14 sistema
// (selector 0 = RAM usable en MiB, 1 = region mayor MiB,
// 2 = arena del nucleo MiB, 3 = arena usada KiB, 4 = regiones
// del mapa UEFI; otro selector devuelve -22), verificada desde
// anillo 3 en QEMU con el marcador CHASEOS_RUST_INIT_SYSINFO_OK.
// Contrato de reloj (M-491): encima del kernel propio la
// llamada 15 reloj entrega fecha RTC AAAAMMDD (selector 0),
// hora RTC HHMMSS en 24 horas (selector 1) y segundos desde
// el arranque (selector 2); otro selector devuelve -22 y un
// RTC fuera de rango devuelve -5 sin inventar fecha.
// Verificada desde anillo 3 con CHASEOS_RUST_INIT_CLOCK_OK.
// Contrato de registro (M-493): encima del kernel propio la
// llamada 16 registro anexa una linea imprimible de 1 a 128
// bytes a un registro acotado de 4096 bytes en memoria del
// nucleo, con prefijo de fecha/hora RTC, segundos desde el
// arranque y pid puesto por el nucleo; devuelve los bytes
// anexados con prefijo, -22 si el texto no es imprimible o
// la longitud sale de rango, -14 si el bufer sale del rango
// del proceso. Si la linea no cabe entera, el nucleo rota
// (M-498): descarta las lineas completas mas viejas hasta
// que quepa, contando las descartadas (el comando `registro`
// muestra cuantas rotaron fuera); nunca queda una linea
// cortada a medias y la perdida no es silenciosa. Sin disco
// todavia: al apagar se pierde. El comando `registro` lo
// relee. Verificada desde anillo 3 con
// CHASEOS_RUST_INIT_LOG_OK y la rotacion con
// CHASEOS_RUST_INIT_LOG_ROTATE_OK.
// Contrato de lectura del registro (M-495): la llamada 17
// leer registro copia la cola final mas reciente (capacidad
// 1 a 256 bytes) al bufer del proceso y devuelve el total
// guardado; si devuelve mas que la capacidad, el principio
// quedo truncado y eso queda declarado. Capacidad fuera de
// rango devuelve -22 y un bufer fuera del rango del proceso
// -14, sin copiar nada. Asi el init relee su constancia sin
// depender del comando de consola. Verificada desde anillo 3
// con CHASEOS_RUST_INIT_LOG_READ_OK.
// Contrato de red (M-499): encima del kernel propio la
// llamada 18 red, de solo lectura, entrega con el selector 0
// si hay tarjeta virtio-net legacy en PCI (1) o no (0), sin
// inicializarla ni fingir enlace o IP; el selector 1 cuenta
// las entradas guardadas en la cache DNS del nucleo, el 2
// sus desalojos y el 3 su capacidad (8); otro selector
// devuelve -22. Asi el init sabe si puede pedir red antes de
// intentarlo; WiFi real sigue chip por chip esperando
// hardware. Verificada desde anillo 3 con
// CHASEOS_RUST_INIT_NET_OK.
// Contrato de arriendo DHCP (M-500): el Ack confirmado deja
// estado persistente en el nucleo y la misma llamada 18 lo
// entrega de solo lectura: selector 4 = 1 si hay arriendo
// vigente o 0 si no; 5 ip, 6 mascara, 7 puerta, 8 dns y 9
// servidor empaquetados (a<<24)|(b<<16)|(c<<8)|d; 10
// arriendo total en segundos y 11 segundos restantes segun
// ticks desde la adquisicion. Sin arriendo vigente los
// selectores 5 a 11 devuelven 0: nunca una IP inventada ni
// un arriendo vencido como vivo; la renovacion automatica
// todavia no existe. Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_DHCP_OK.
// Contrato de resolucion DNS desde cache (M-501): la
// llamada 19 recibe el nombre de texto (1 a 62 bytes, sin
// punto final) y devuelve la IPv4 del registro A empaquetada
// (a<<24)|(b<<16)|(c<<8)|d si esta en la cache DNS del
// nucleo y su TTL sigue vigente, o 0 si no esta o ya vencio:
// nunca una direccion inventada. Nombre invalido devuelve
// -22 y un bufer fuera del rango del proceso -14; las
// mayusculas se normalizan. Todavia no consulta la red desde
// esta llamada: eso es la llamada 20. Verificada desde
// anillo 3 con
// CHASEOS_RUST_INIT_DNS_CACHE_OK.
// Contrato de resolucion DNS por la red (M-502): la
// llamada 20 recibe el mismo nombre de texto que la 19;
// primero mira la cache y si no esta consulta por UDP al
// servidor DNS del arriendo DHCP guardado, sobre la
// tarjeta virtio-net que el comando `red` deja persistente
// en el nucleo, guardando la respuesta en la cache con su
// TTL. Devuelve la IPv4 A empaquetada, o 0 honesto si no
// hay tarjeta persistente, no hay arriendo vigente o el
// servidor no responde: nunca una direccion inventada.
// Invalido -22 y bufer fuera de rango -14. La tarjeta la
// inicia el propio init con la llamada 24 (M-507) y la
// renovacion del arriendo es la llamada 23 (M-506).
// Verificada desde anillo 3 con
// CHASEOS_RUST_INIT_DNS_NET_OK.
// Contrato de conexion TCP (M-503): la llamada 21 recibe la
// IPv4 destino empaquetada (a<<24)|(b<<16)|(c<<8)|d y el
// puerto destino (1 a 65535); sobre la tarjeta persistente y
// el arriendo vigente abre una conexion TCP de verdad (SYN,
// SYN-ACK verificado y cierre FIN+ACK verificado) y devuelve
// 1 si conecto y cerro, o 0 honesto sin tarjeta, sin
// arriendo o sin respuesta del par. IP cero o puerto fuera
// de rango devuelve -22 sin enviar una trama. Todavia no
// manda ni recibe datos de aplicacion, limite declarado.
// Verificada desde anillo 3 con CHASEOS_RUST_INIT_TCP_OK.
// Contrato de intercambio TCP (M-504): la llamada 22 recibe
// un bufer fijo de 536 bytes del proceso (cabecera de tres
// u64: destino IPv4 empaquetada | puerto << 32, longitud de
// la peticion 1 a 256 y capacidad de respuesta 1 a 256;
// luego 256 bytes de peticion y 256 de respuesta). Envia la
// peticion tras el apreton verificado, copia la respuesta en
// orden de seq hasta la capacidad y cierra verificado;
// devuelve los bytes copiados, o 0 honesto sin tarjeta, sin
// arriendo, sin respuesta o sin cierre verificado. Destino
// o longitudes invalidos devuelven -22 y un bufer fuera del
// rango del proceso -14. Una peticion acotada por llamada,
// sin retransmision todavia. Verificada desde anillo 3 con
// CHASEOS_RUST_INIT_TCP_DATA_OK y el servidor local de la
// prueba contando las peticiones por ruta.
// Contrato de renovacion DHCP (M-506): la llamada 23, sin
// argumentos (otro valor devuelve -22 sin trama), manda un
// Request broadcast pidiendo la IP guardada al servidor
// guardado sobre la tarjeta persistente y solo un Ack
// verificado actualiza el arriendo y su tick de adquisicion,
// devolviendo los segundos restantes; un NAK verificado
// invalida el arriendo y devuelve 0, igual que sin tarjeta,
// sin arriendo guardado o sin respuesta. Funciona tambien
// con el arriendo vencido mientras quede guardado. Sin
// temporizador automatico: el init decide cuando renovar
// mirando el selector 11 de la llamada 18. Verificada desde
// anillo 3 con CHASEOS_RUST_INIT_DHCP_RENEW_OK.
// Contrato de inicio de red (M-507): la llamada 24, sin
// argumentos (otro valor devuelve -22 sin tocar la tarjeta),
// busca la virtio-net legacy en PCI, la reinicia, negocia la
// MAC, monta las colas, hace el DORA DHCP completo y aprende
// la MAC de la puerta del arriendo con ARP verificado; la
// tarjeta y el arriendo quedan persistentes para las llamadas
// 18 a 23 y devuelve los segundos restantes. Sin tarjeta o
// sin respuesta DHCP/ARP devuelve 0 honesto y la tarjeta no
// queda viva. Asi el init levanta la red al arrancar sin el
// comando de consola `red`; si ya estaba viva, la reinicia y
// reemplaza el estado. Solo virtio-net legacy: WiFi real
// sigue chip por chip esperando hardware. Verificada desde
// anillo 3 con CHASEOS_RUST_INIT_NET_START_OK, con las
// llamadas 20 a 23 corriendo sobre la tarjeta que ella dejo.
// Contrato de detencion de red (M-508): la llamada 25, sin
// argumentos (otro valor devuelve -22 sin tocar la tarjeta),
// reinicia el dispositivo virtio-net y limpia todo el estado
// persistente (tarjeta, colas, MAC e indices y el arriendo
// DHCP guardado), de modo que las llamadas 18 a 23 vuelven a
// responder 0 honesto hasta un nuevo inicio con la llamada
// 24. Devuelve 1 si la tarjeta estaba viva y quedo detenida,
// o 0 si ya estaba detenida. Asi el init apaga o recarga la
// red sin reiniciar el sistema; para avisar al servidor
// antes de detener esta la llamada 26 (M-509). Verificada
// desde anillo 3 con CHASEOS_RUST_INIT_NET_STOP_OK,
// deteniendo y reiniciando.
// Contrato de liberacion DHCP (M-509): la llamada 26, sin
// argumentos (otro valor devuelve -22 sin trama ni tocar el
// arriendo), manda un DHCP Release unicast al servidor
// guardado desde la IP arrendada (ciaddr, opcion 54) por la
// MAC de la puerta y, solo si la trama salio de verdad,
// limpia el arriendo guardado sin detener la tarjeta:
// devuelve 1, o 0 honesto sin tarjeta, sin arriendo o sin
// envio. Tras liberar, los selectores 4/5/11 de la llamada
// 18 y renovar (23) vuelven a 0 y un nuevo inicio (24)
// readquiere. El Release no tiene respuesta: que el
// servidor lo procese no se verifica, limite declarado.
// Verificada desde anillo 3 con
// CHASEOS_RUST_INIT_DHCP_RELEASE_OK, liberando y
// readquiriendo.
// Contrato de reloj de renovacion DHCP (M-510): la llamada
// 18 entrega con el selector 12 los segundos hasta que
// toque renovar, con el T1 clasico de DHCP (la mitad del
// arriendo desde la adquisicion), y con el selector 13 si
// la renovacion ya toca (1 pasado el T1, incluido un
// arriendo vencido pero guardado que la llamada 23 todavia
// renueva; 0 si no). Sin arriendo guardado ambos devuelven
// 0, y el selector 13 distingue "toca ya" (12 en 0, 13 en
// 1) de "no hay arriendo" (ambos en 0). Asi el init duerme
// hasta el T1 en vez de sondear los segundos restantes
// (selector 11); el temporizador automatico en el nucleo
// todavia no existe. Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_DHCP_RENEW_DUE_OK.
// Contrato de temporizador automatico de renovacion DHCP
// (M-511): la llamada 27 con rsi en 0 (otro valor o
// selector desconocido devuelve -22 sin cambiar nada):
// selector 0 desarma (1 si estaba armado), 1 arma un
// disparo unico para el T1 sobre la tarjeta y el arriendo
// guardados y devuelve los segundos hasta el disparo (0
// si ya toca, o sin tarjeta/arriendo sin armar nada), 2
// consulta si esta armado y 3 cuenta los disparos que
// renovaron de verdad. Al llegar el T1 el nucleo renueva
// solo en el reposo de la terminal, cuenta el disparo y
// se desarma: el init lo rearma tras cada renovacion. Sin
// respuesta queda armado y reintenta cada 60 s; detener
// la tarjeta (25) o liberar el arriendo (26) lo desarma.
// Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_DHCP_AUTO_RENEW_OK, con el disparo
// real probado encogiendo el arriendo guardado para
// simular la llegada del T1.
// Contrato de persistencia del registro (M-512): la
// llamada 28 sin argumentos (rdi y rsi en 0; otro valor
// devuelve -22 sin tocar el disco) escribe el registro
// fechado entero (hasta 4096 bytes) en REGISTRO.TXT de
// la raiz FAT12/16 acotada sobre virtio-blk, con diario
// copia-al-escribir (datos en clusters libres nuevos,
// cadena en todas las copias de la FAT, compromiso en el
// directorio, liberacion de la cadena vieja y relectura
// final byte a byte) y devuelve los bytes persistidos y
// verificados, o 0 honesto sin disco, fuera del cerco o
// con el registro vacio. Asi la constancia del init
// sobrevive al reinicio. Limites: solo raiz 8.3
// FAT12/16 sobre virtio-blk (NVMe/AHCI de solo lectura),
// sin diario en disco ni fsck. Verificado desde anillo
// 3 con CHASEOS_RUST_INIT_LOG_PERSIST_OK, con el
// registro rotado casi lleno en cadena de varios
// clusters y reescritura liberando la cadena anterior.
// Contrato de recuperacion del registro (M-513): la
// llamada 29 recibe un bufer de 1 a 256 bytes y, empaquetado
// en el mismo argumento, el desplazamiento (0 a 4096)
// desde el que copiar; lee REGISTRO.TXT de la raiz
// FAT12/16 acotada siguiendo su cadena de clusters validada
// (sin ciclos y cerrada con fin de cadena), copia el pedazo
// pedido y devuelve el tamano total del archivo, asi que el
// init recupera la constancia del arranque anterior por
// pedazos acotados antes de anexar la suya. Capacidad o
// desplazamiento fuera de rango devuelve -22, un bufer
// fuera del rango del proceso -14 y sin disco, sin archivo
// o con cadena invalida 0 honesto sin copiar nada. El
// contenido se entrega tal cual: interpretarlo es del init.
// Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_LOG_RECOVER_OK, recuperando por pedazos
// el registro rotado que la llamada 28 persistio.
// Contrato de importacion del registro (M-517): la
// llamada 30 con rsi en 0 (otro valor o selector
// desconocido devuelve -22 sin leer el disco) importa
// con el selector 0, una sola vez por arranque, el
// REGISTRO.TXT recuperado en memoria: exige ASCII
// imprimible con saltos y salto final, lo fusiona antes
// del registro actual (el arranque anterior va primero
// en la cronologia) rotando lineas completas mas viejas
// si el conjunto pasa de 4096, y devuelve los bytes
// anteriores que quedaron en memoria. Repetir devuelve
// 0 sin duplicar; sin disco, sin archivo o con contenido
// invalido devuelve 0 honesto sin cambiar nada ni marcar
// importado, para poder reintentar. El selector 1
// consulta los bytes importados en este arranque. Asi el
// init carga la constancia anterior al arrancar antes de
// anexar la suya. Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_LOG_IMPORT_OK, sin duplicar.
// Contrato de estadisticas del registro (M-518): la
// llamada 31 con rsi en 0 (otro valor o selector
// desconocido devuelve -22 sin cambiar nada) entrega de
// solo lectura el estado del registro fechado en
// memoria: selector 0 bytes guardados, 1 lineas
// guardadas, 2 lineas rotadas fuera desde el arranque
// (la perdida contada, incluida la rotacion al
// importar), 3 bytes importados en este arranque, 4
// capacidad total (4096) y 5 bytes libres. Asi el init
// sabe cuanta constancia guarda, cuanta perdio por
// rotacion y cuanto espacio queda antes de persistir
// con la llamada 28 o de anexar con la 16, sin depender
// del comando de consola ni de contar la cola de la
// llamada 17. Verificado desde anillo 3 con
// CHASEOS_RUST_INIT_LOG_STATS_OK.
// Contrato de estado de persistencia del registro
// (M-519): la llamada 32 con rsi en 0 (otro valor o
// selector desconocido devuelve -22 sin cambiar nada)
// entrega de solo lectura si la memoria ya no es la
// ultima foto persistida: selector 0 bytes sin
// persistir (todo el registro si esta sucio, 0 si
// limpio), 1 necesita persistir (0/1), 2 veces
// persistido con exito en este arranque, 3 bytes de la
// ultima persistencia exitosa y 4 bytes anexados desde
// ella. Anexar ensucia, importar sobre un registro
// actual ensucia e importar sobre vacio no, y solo
// persistir con exito limpia. Asi el init guarda antes
// de cerrar solo si hace falta, sin persistir por si
// acaso ni perder constancia por no saber. Verificado
// desde anillo 3 con CHASEOS_RUST_INIT_LOG_DIRTY_OK.
// Contrato del cargador multipagina (M-526) y ELF64
// (M-528/M-533/M-534): el programa que lance este init
// puede ser un CHX1, un ELF64 ET_EXEC x86-64 de
// herramienta real o un ET_DYN estatico (-static-pie) con
// PT_DYNAMIC validado sin DT_NEEDED ni DT_JMPREL y hasta
// 8192 relocalizaciones R_X86_64_RELATIVE aplicadas con la
// direccion real de carga (M-547: tambien la forma Go PIE
// con PT_INTERP declarado sin DT_NEEDED y DT_HASH, que es
// lo que emite go build -buildmode=pie, medido con 5140
// RELATIVE en este mismo init),
// con hasta 8 PT_LOAD R/RX/RW sin W+X (ni por segmento ni
// por pagina mezclada), segmentos GNU de solo lectura y
// BSS en cero, hasta 1048576 bytes de codigo+rodata y
// 1048064 de datos, con imagen mas pila en 511 paginas de
// usuario como maximo (M-538, ventana de casi 2 MiB). La
// imagen conserva la distribucion relativa de sus
// segmentos: el programa se direcciona con rip (-fpie),
// sin enlazado dinamico todavia, y la version de la
// ventanilla es 0x000C006A.
// Probado en QEMU con AMPLIO.CHX (salida 83,
// CHASEOS_RUST_LOADER_MULTIPAGE_OK), PROGELF.ELF (salida
// 84, CHASEOS_RUST_LOADER_ELF_OK), INITELF.ELF compilado
// con cc desde init-elf/init.c (salida 85,
// CHASEOS_RUST_LOADER_ELF_TOOLCHAIN_OK), INITPIE.ELF
// -static-pie desde init-pie/pie.c (salida 86,
// CHASEOS_RUST_LOADER_ELF_PIE_OK), ANCHO.CHX (salida 87),
// MEGA.CHX (salida 88), GIGA.CHX codigo/datos de 700000
// bytes (salida 89, CHASEOS_RUST_LOADER_2MIB_OK) y
// GOPIE.ELF forma Go PIE con 6000 RELATIVE (salida 90,
// CHASEOS_RUST_LOADER_GO_PIE_OK) y AUXV.ELF verificando en
// anillo 3 la pila de entrada estilo Linux (argc/argv/
// envp/auxv con AT_PHDR/AT_PHENT/AT_PHNUM/AT_PAGESZ/
// AT_ENTRY/AT_RANDOM, salida 91,
// CHASEOS_RUST_LOADER_AUXV_OK, M-548) y SYSCALL.ELF usando
// la instruccion syscall real (write/exit_group/-ENOSYS
// verificados en anillo 3, salida 92,
// CHASEOS_RUST_LINUX_SYSCALL_OK, M-549).
// El binario Go todavia no corre encima: su imagen
// completa (~1,76 MiB) ya cabe en la ventana y su forma
// ELF ya carga, pero su runtime pide llamadas Linux
// (syscall, mmap, futex, TLS) que el kernel aun no ofrece
// (la pila con auxv ya llego en M-548); falta esa capa o
// un Go reducido contra la ABI
// int 0x80.
package main

import (
	"fmt"
	"os"
	"runtime"
	"strconv"
	"strings"
	"sync"
)

func ramMiB() int {
	data, err := os.ReadFile("/proc/meminfo")
	if err == nil {
		for _, line := range strings.Split(string(data), "\n") {
			if strings.HasPrefix(line, "MemTotal:") {
				fields := strings.Fields(line)
				if len(fields) >= 2 {
					kb, _ := strconv.Atoi(fields[1])
					return kb / 1024
				}
			}
		}
	}
	return 0
}

func sugerenciaModelo(ram int) string {
	switch {
	case ram == 0:
		return "RAM desconocida: pegar API propia o elegir fuente (Hugging Face u otra)"
	case ram < 2048:
		return "equipo humilde: solo herramientas locales o API propia; modelo local no recomendado"
	case ram < 4096:
		return "modelo local pequeno (1B-3B cuantizado) desde Hugging Face o API propia"
	case ram < 8192:
		return "modelo local mediano (3B-7B cuantizado) desde Hugging Face o API propia"
	default:
		return "modelo local grande (7B+) desde Hugging Face o API propia"
	}
}

func main() {
	ram := ramMiB()
	fmt.Println("Chase init (Go) - capa pesada fuera del kernel")
	fmt.Printf("sistema anfitrion de desarrollo: %s/%s, RAM MiB: %d\n", runtime.GOOS, runtime.GOARCH, ram)
	fmt.Println("sugerencia:", sugerenciaModelo(ram))

	// Auxiliares concurrentes con goroutines: asi gestiona Chase
	// modelos incluso sin capacidades agenticas.
	servicios := []string{"consola", "memoria-editable", "herramientas", "avisos", "respaldo"}
	var wg sync.WaitGroup
	resultados := make(chan string, len(servicios))
	for _, s := range servicios {
		wg.Add(1)
		go func(nombre string) {
			defer wg.Done()
			resultados <- nombre + " listo"
		}(s)
	}
	wg.Wait()
	close(resultados)
	for r := range resultados {
		fmt.Println(" servicio:", r)
	}
	fmt.Println("CHASE_INIT_GO_OK")
}
