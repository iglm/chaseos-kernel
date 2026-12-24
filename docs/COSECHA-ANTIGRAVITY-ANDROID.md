# Cosecha limpia de conceptos: antigravity-android para Chase y ChaseOS

Fecha: 2026-12-24. Misión M-407. Autor del proyecto: Lucas Mateo Tabares Franco.

## Fuente y puerta de licencia

Fuente revisada: https://github.com/Yhoanes/antigravity-android (v2.43.3 anunciada, 312 estrellas al revisar).

La licencia del repositorio es mixta y restrictiva: la parte de modificaciones se ofrece como no comercial con atribución obligatoria (BY-NC) sobre una base Apache 2.0, y GitHub la clasifica como `NOASSERTION`. Por tanto esta cosecha es **solo de conceptos generales escritos desde cero en palabras propias**: no se copió código, texto, imágenes, nombres de componentes internos ni recursos de ese repositorio, y nada de allí entra a Chase (MIT) ni a ChaseOS. Si en el futuro se quisiera usar una pieza concreta, primero habría que aislarla, probar que es Apache 2.0 pura y registrarla en `THIRD_PARTY_NOTICES.md`; sin esa prueba, se rechaza.

## Conceptos cosechados y cómo se aplican

### 1. Modo anfitrión nativo sin navegador pesado incrustado
Idea general: la interfaz permanente del agente no debe cargar un motor de navegador completo solo para mostrar estado y controles.
- **Chase Android:** pantalla principal nativa y liviana (estado, conectar modelo/API, voz, tareas); el panel web completo solo se abre bajo demanda y se cierra liberando memoria. Presupuesto de aceptación: interfaz en reposo sin procesos de navegador; medir RAM PSS antes/después en el teléfono real y publicar la cifra, no prometerla.
- **ChaseOS Debian:** el escritorio liviano ya cumple este papel; Chase Desktop no debe depender de un navegador para lo básico.
- **Kernel propio:** ya nace así, pantalla por framebuffer y terminal propia, sin capas web.

### 2. Ejecución nativa ARM64 sin contenedores en el teléfono
Idea general: correr el binario directo para la arquitectura del teléfono evita la sobrecarga de virtualizar un Linux entero.
- **Chase:** se mantiene Go puro compilado para Android/Termux ARM64, sin PRoot obligatorio. Termux queda como ruta opcional, no como requisito.
- **ChaseOS:** en PC, binario nativo x86_64; en teléfono, la misma base Go con interfaz Kotlin fina cuando aplique.

### 3. Complementos y controladores solo bajo demanda, firmados
Idea general: una tienda/catálogo donde cada pieza se descarga solo si la persona la necesita.
- **Chase:** catálogo de habilidades/conectores con firma, huella SHA-256, licencia visible y permiso explicado en español simple antes de instalar; nada precargado que no se use.
- **ChaseOS/kernel:** es la misma filosofía de controladores bajo demanda ya diseñada: detectar hardware presente, descargar solo ese controlador, verificar firma y huella, probar aislado y poder revertir. Empresas que quieran precarga pagan ese servicio; la persona común no carga peso muerto.

### 4. Telemetría visible de memoria y latencia
Idea general: mostrar cuánto consume cada pieza genera confianza y permite decidir.
- **Chase:** `chase doctor` y el panel deben reportar RAM del proceso, tamaño en disco, modelo/API activo y latencia de la última respuesta, con cifras medidas en el equipo de la persona.
- **ChaseOS:** el Centro de ChaseOS muestra RAM en reposo del escritorio y de Chase por separado.

### 5. Actualización con respaldo, restauración y reversión
Idea general: actualizar en un toque solo es bueno si volver atrás también es un toque.
- **Chase:** actualización verificada por huella (y firma Ed25519 cuando Lucas active la clave), con copia de la versión anterior y comando de reversión probado.
- **ChaseOS:** actualización reversible y foto previa del sistema, ya en la ruta; los respaldos nunca incluyen claves ni tokens.

### 6. Voz en tiempo real como modo opcional
Idea general: hablar con el agente sin teclear, sin que la voz sea obligatoria ni consuma en reposo.
- **Chase/ChaseOS:** micrófono y audio básicos sí; activación explícita, indicador visible de grabación y apagado total cuando no se usa. Sin impresora en el kernel básico, como ordenó Lucas.

### 7. Subagentes paralelos con límites
Idea general: repartir tareas en paralelo acelera, pero sin límites quema cuota y desordena.
- **Chase:** goroutines con límite de concurrencia, presupuesto por tarea, lista blanca de herramientas y verificador distinto del productor. Nada de aprobación automática total.

### 8. Políticas de ejecución y secretos fuera de respaldos
Idea general: permisos por niveles y secretos que nunca viajan en copias.
- **Chase/ChaseOS:** aprobación por pieza para gastar, enviar a terceros o borrar; claves solo en llavero del sistema; respaldos y exportaciones excluyen credenciales por diseño y se escanean antes de guardar.

### 9. Energía solo cuando hay trabajo
Idea general: mantener despierto el equipo únicamente durante la tarea.
- **Chase Android:** bloqueo de suspensión solo mientras corre una tarea pedida por la persona, con aviso visible.
- **Kernel:** temporizador y tareas cooperativas ya existen; el siguiente paso es dormir la CPU cuando no hay trabajo.

## Lo que se rechaza, con motivo

- Ingeniería inversa pesada y descompiladores precargados: contradicen lo liviano y son otro producto.
- Parches binarios sobre aplicaciones de terceros y puentes con privilegios tipo Shizuku por defecto: frágiles, riesgosos para cuentas y contrarios a la ruta oficial y segura.
- Afirmaciones de modelos sin evidencia verificable: Chase solo anuncia modelos que la persona conectó o descargó de una fuente identificada (API propia o Hugging Face u otra indicada).
- Código o recursos con licencia no comercial: fuera de Chase/ChaseOS, sin excepción.
- Catálogos sin firma ni licencia visible: fuera.

## Puertas de aceptación medibles (aplicación inmediata)

| Puerta | Chase | ChaseOS |
|---|---|---|
| Interfaz en reposo | Sin navegador incrustado cargado; RAM medida y publicada | Escritorio liviano; RAM en reposo medida en QEMU y hardware |
| Instalación | Binario nativo por arquitectura; Termux opcional | ISO liviana sin modelo ni ofimática precargados |
| Complementos | Solo bajo demanda, firmados, licencia visible | Controladores solo del hardware presente, firmados, reversibles |
| Actualización | Huella verificada, reversión probada | Foto previa y reversión en un toque |
| Secretos | Fuera de respaldos y exportaciones, escaneo previo | Igual; WiFi y claves nunca en argumentos visibles |
| Voz | Opcional, indicador visible, apagada en reposo | Micrófono/audio básicos, sin impresora en kernel |

La versión máquina de estas puertas vive en `cosecha-antigravity-android.json` junto a este documento en el repositorio de Chase, para que una prueba automática pueda verificar que ninguna puerta se borre en silencio.

## Orden de aplicación

1. Chase Android: interfaz nativa liviana y telemetría en `doctor` (siguiente versión con instaladores completos).
2. Chase: catálogo firmado de complementos bajo demanda reutilizando el verificador de huellas existente.
3. ChaseOS Debian: telemetría visible en el Centro y reversión probada en la próxima ISO.
4. Kernel: dormir CPU sin trabajo y catálogo de controladores firmado, en su ruta de etapas.
