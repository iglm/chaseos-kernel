# Recursos gratuitos de la casa al servicio de Chase y ChaseOS

Orden de Lucas Mateo Tabares Franco, 2026-12-23: todo lo que la casa ya creó, estudió o cosechó en GitHub queda al servicio de Chase, para que ChaseOS nazca liviano y no reinventemos lo que ya funciona. Este documento es el mapa; cada pieza se usa por su ruta segura y con su licencia respetada.

## Piezas propias de la casa

- **Companion muse-xkit / xmuse** (`iglm/muse-xkit`, `iglm/muse-xkit-companion`): única ruta para leer enlaces de X/Twitter, con comandos acotados de lectura y comentarios, aislamiento sin credenciales y lista blanca de red. En ChaseOS es el módulo de lectura de X; nunca se evaden muros ni se usan sesiones ajenas.
- **GemBridge** (`iglm/GemBridge`, producción 0.13.1): puente MCP con emparejamiento de un toque, aprobación en la cuenta propia de cada persona y acceso de solo lectura cuando así se concede. En Chase es la vía para que el agente use herramientas sin copiar tokens; nadie entra al servidor de otra persona.
- **Lightpanda** (fork `iglm/browser`, AGPL-3.0): navegador liviano probado en aislamiento como respaldo de lectura de páginas públicas con JavaScript. Por su licencia vive como proceso externo aislado, nunca mezclado en el código MIT de Chase, y no reemplaza a xkit para X.
- **SecondPhone** (fork `iglm/secondphone`, MIT): patrón de emparejamiento seguro, pausa, revocación y aprobación por acción, ya cosechado en Chase. Es el modelo para conectar el celular sin entregar la cuenta.
- **Decepticon** (fork `iglm/Decepticon`, Apache-2.0): cosecha defensiva invertida ya integrada en Chase 0.54: plan aprobado por alcance, lista blanca de carpetas, bloqueo de escapes de ruta y auditoría encadenada por huella. Nada ofensivo entra a Chase.
- **Chase** (`iglm/chase`, Go puro): memoria visible y editable, deshacer acciones, modo sin internet, voz en español, plantillas, costo en pesos, modos niño y adulto, exportación completa, ahorro de tokens, enrutado por costo, escalera de lectura web, plugins WebAssembly en caja de arena y briefing concurrente con goroutines. Es el corazón pesado; el kernel solo hace lo básico.
- **ChaseOS Debian** (`iglm/chase-os`): producto usable hoy, escritorio en español, teclado latinoamericano, asistente gráfico que pide WiFi antes que la API y Go preinstalado. Es la primera instalación real mientras el kernel propio crece.
- **Kernel propio** (`iglm/chaseos-kernel`, Rust `no_std`): arranque UEFI sin Linux ni Windows debajo, pantalla, teclado, memoria, reloj, escaneo de hardware y terminal de Chase, con controladores bajo demanda en Go y Rust.

## Cosecha de repositorios estudiados

- 75 repositorios con estrella revisados uno por uno con veredicto de licencia: lo permisivo (MIT, Apache-2.0, BSD, ISC, CC0) se cosecha en código con crédito; AGPL y GPL solo como idea o proceso externo aislado; sin licencia clara no se copia código.
- Búsqueda adicional en GitHub: MCP en Go con aprobación por herramienta, memoria local exportable, interfaz Charm, pasarela de proveedores con presupuesto, navegador aprobado desde Go, SQLite sin CGO, vigilancia de carpetas con goroutines, Git en Go para deshacer, almacén seguro de credenciales y reintentos con tope.
- DistroWatch modelo por modelo: antiX, Puppy y Slax como patrón de ligereza sobre Debian; Tiny Core y SliTaz como presupuesto de memoria; NomadBSD como contraste; Redox y KolibriOS descartados como base por controladores y navegador.
- Kernel: Redox y MOROS (MIT), Hermit y ArceOS (Apache-2.0), smoltcp (0BSD) para red futura, virtio-drivers (MIT) para máquina virtual, gVisor (Apache-2.0) y TamaGo para Go en metal desnudo, cada uno con su licencia verificada.

## Reglas de uso

1. Licencia primero: sin licencia permisiva verificada no se mezcla código en Chase ni en el kernel.
2. Nada de evadir salvaguardas, muros anti-bot, tarjetas de aprobación ni términos de terceros.
3. Lo pesado lo hace Chase por API o modelo local; el sistema solo carga lo básico y el controlador exacto del hardware presente.
4. Cada cosecha entra con prueba en destino y evidencia, nunca anunciada sin verificar.
5. Capacitación permanente en Rust y Go: cada pieza nueva se documenta en español simple, con ejemplo de finca cuando ayude, para que Lucas y cualquier persona la entiendan.
