# Filosofía de ChaseOS — kernel básico, pesado Chase

Autor: Lucas Mateo Tabares Franco · Registrado el 2026-12-23 (Bogotá)
por orden expresa de Lucas: «todo esto vaya documentándolo en el
GitHub porque después se pierden esas ideas y perdemos mucho; toda
esa filosofía tiene que ir en el GitHub».

Este documento es la fuente canónica de la filosofía. Vive en
`iglm/chaseos-kernel` (`docs/FILOSOFIA.md`), se espeja como puntero
en `iglm/chase-os` y se registra en los cerebros de la casa
(privado completo, público sanitizado). Si una decisión técnica
contradice este documento, manda este documento hasta que Lucas lo
cambie por escrito.

## 1. El objetivo, en palabras de Lucas

No es reemplazar de la noche a la mañana lo que el planeta ya
construyó. El objetivo es que Chase sea algo que se puede instalar,
que usa casi nada de RAM, que se conecta a internet, reconoce el
equipo y sirve para muchísimas cosas sobre los sistemas que la
gente ya conoce de toda la vida. En paralelo, sin depender siempre
de Linux o de Windows, crear algo nuevo e híbrido: un kernel propio
en Rust con Chase en Go como primer programa.

## 2. Kernel solo básico; lo pesado lo hace Chase

El kernel solo hace lo básico: arrancar, pantalla, teclado, ratón,
memoria, reloj, discos, red y WiFi. Lo pesado y lo grande lo hace
Chase por medio de la API en la nube o del modelo local (LM) con
sus modelos auxiliares. Por eso el kernel puede pesar kilobytes
(13.824 bytes verificados el 2026-12-23 en su semilla; 70.656 bytes
medidos en la etapa 12t del 2026-12-24, ya con procesos, red, disco
y audio básico) mientras los núcleos de Linux y Windows pesan
decenas de megabytes: ellos cargan treinta años de controladores
para casi cualquier hardware; nosotros no.

No necesitamos manejar cámaras ni miles de dispositivos. Necesitamos
WiFi y discos duros, lo básico, porque la mayoría de cosas grandes
ya se hacen fuera del computador de uno. Clases básicas admitidas
por defecto: red/WiFi, almacenamiento, pantalla, entrada
(teclado/ratón) y audio. La impresora salió de lo básico por
decisión de Lucas (verificado en el código desde la etapa 7,
M-398: `BasicClass("printer")` es falso, con prueba); si algún día
hace falta, entra bajo demanda y con aprobación, como todo lo
demás, nunca precargada para todos. Ejemplo sencillo: en la finca
se carga en la mula lo que se va a usar ese día, no toda la bodega
por si acaso.

## 3. Liviano como ley, no como adorno

- Presupuesto de RAM: kernel + init en pocos MB; escritorio en
  reposo por debajo de 350 MB; con navegador liviano por debajo de
  700 MB; requisito publicado 1 GB mínimo real, 2 GB recomendado,
  4 GB cómodo. Nunca 4 GB mínimo.
- Sin modelo precargado y sin LibreOffice precargado. Al instalar,
  según las capacidades del equipo, el asistente sugiere un modelo
  a descargar o pegar la API propia.
- La fuente de modelos no puede ser solo Ollama (modelos demasiado
  grandes y costosos): Hugging Face u otra fuente que la persona
  indique, o automático según la detección del equipo. La detección
  del modelo para cada equipo es muy importante.
- Chase debe trabajar bien incluso con modelos sin capacidades
  agénticas, porque la gestión la hacen sus goroutines y sus
  scripts en Go. Si no es así, se cablea para que sea así.
- Navegador liviano y todo lo más liviano posible: nada de un
  monstruo que se coma 4 GB de RAM.
- Inspiración de ligereza: Puppy Linux y las versiones
  ultralivianas (antiX, Slax, Tiny Core) revisadas en DistroWatch;
  se cosecha la idea y el presupuesto, no código con licencia
  incompatible.

## 4. Controladores bajo demanda, no almacén precargado

Chase busca el controlador necesario para el hardware presente, lo
transforma a Go o Rust y lo implementa para la persona en el
momento. No tiene sentido cargar con tanta información que nunca
va a ser utilizada.

La verdad técnica, sin humo: no existe una varita que convierta
cualquier controlador de Windows o Linux en Go/Rust seguro
automáticamente. Un controlador habla con hardware real (registros,
interrupciones, DMA) y traducirlo a ciegas produce fallos y huecos
de seguridad. La vía real tiene cuatro rutas, en orden:

1. Puerto existente en Rust/Go con licencia permisiva, con crédito.
2. Generación desde la especificación pública de registros
   (clean-room): especificación → Rust/Go, sin copiar código
   incompatible.
3. Transpilación C→Rust solo en caja de arena, sin red ni
   credenciales, con revisión y pruebas previas. Nunca directo al
   kernel de la persona.
4. Firmware privativo solo como blob y solo si su licencia permite
   redistribuirlo; muchos WiFi lo exigen.

Flujo en el momento: detectar hardware presente (PCI/USB) → buscar
en catálogo firmado solo ese controlador → descargar solo ese →
verificar huella SHA-256 y firma Ed25519 → puerta de licencias →
transformar por la ruta permitida → compilar en caja de arena →
probar aislado con límites → aprobación de la persona en español
simple → cargar con foto previa para revertir → caché firmada; al
retirar el hardware, se descarga de memoria. En memoria vive solo
el controlador del hardware presente, no el almacén completo.

Puerta de licencias: MIT/Apache-2.0/BSD/ISC/0BSD/CC0 al kernel o a
usuario con crédito; MPL como módulo separado; GPL nunca enlazado
al kernel MIT de ChaseOS, solo proceso aislado con fuente ofrecida;
propietario sin permiso de redistribución se rechaza y se explica
en simple. Alterar el manifiesto (incluida la licencia) rompe la
firma.

Código: `controladores-go/` en este repositorio (Go puro, solo
biblioteca estándar): planificador solo-hardware-presente en
paralelo con goroutines, puerta de licencias, verificación
Ed25519+SHA-256, generación de esqueleto Rust desde registros,
clases básicas y regla de precarga empresarial pagada, con pruebas
que rechazan hardware desconocido, cámara por defecto, precarga sin
pago, licencia propietaria y artefacto/manifiesto alterados.

## 5. Modelo de negocio

Libre y liviano para la persona: Chase busca e implementa solo el
controlador que su equipo necesita, sin cargar nada innecesario.

Si una empresa quiere que los aparatos de ellos vengan precargados
(controladores, configuración, marca) desde fábrica, ahí sí que
paguen: eso ya es un servicio comercial diferente. La precarga
empresarial exige pago verificado; el código lo rechaza sin pago
(`EnterprisePreload` sin `PreloadPaid`). El resto no paga por
precarga porque no la necesita.

## 6. Dos carriles, un producto honesto

- **ChaseOS Debian liviano** (estilo Puppy/antiX): el producto
  usable hoy. Escritorio gráfico en español, teclado
  latinoamericano por defecto, asistente gráfico como la app que
  pide WiFi antes que la API, firmware precargado para WiFi/video/
  impresoras, Go preinstalado, persistencia en USB e instalador
  gráfico. Guía de Rufus y arranque seguro incluida.
- **Kernel propio Rust + Chase Go**: la apuesta revolucionaria en
  paralelo. Crece por etapas verificadas (QEMU primero, hardware
  real después) hasta reemplazar al carril Debian con evidencia,
  no con ilusión. Android va como ruta paralela: Kotlin para la
  interfaz/launcher, Go para Chase, Rust para piezas nativas.

Evaluación crítica registrada: un kernel propio que arranca,
muestra pantalla, lee teclado y corre Chase es alcanzable en
semanas; igualar los controladores completos de Linux es trabajo
de años. Por eso básico primero y Chase haciendo lo pesado.

## 7. Método y recursos

- Puro Go en Chase (goroutines, WASM en caja de arena), Rust en el
  kernel. Cada lenguaje en su capa.
- Cosechar de GitHub y DistroWatch con licencia verificada antes
  de mezclar código; lo GPL/propietario se cosecha como idea o
  proceso aislado, nunca mezclado al kernel MIT.
- No quemar API externa innecesaria: la API que Lucas ofrezca (por
  ejemplo un modelo GPT) se usa solo para lo que Muse no pueda
  hacer con sus propios recursos; no se pone a hacer lo que ya se
  puede hacer en casa. Hacerlo real no significa gastar por gastar.
- Nada se anuncia listo sin verificación en destino: prueba
  automática, huella, relectura en GitHub y, cuando aplique,
  prueba de Lucas en su equipo declarada como tal.
- Toda idea de esta filosofía se documenta en GitHub el mismo día,
  para que no se pierda.
