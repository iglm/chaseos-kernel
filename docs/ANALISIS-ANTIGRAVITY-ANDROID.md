# Análisis minucioso de Yhoanes/antigravity-android y cosecha máxima limpia

Fecha: 2026-12-24 (America/Bogota). Misión M-408. Método: API oficial de GitHub
(metadatos, árbol recursivo, licencias, releases, commits) y lectura de texto de
README, LICENSE, NOTICE, AndroidManifest y docs/ del repositorio. No se ejecutó
código del repositorio ni se instaló el APK: todo veredicto "real" significa
"hay código/artefacto en el repo que lo sostiene", no "probado en un teléfono".

## 1. Qué es, en una frase honesta

Es un envoltorio Android (Java 8, sin Gradle) que empaqueta el motor oficial de
Google Antigravity (`language_server`, binario Go AArch64 de ~268 MB sin comprimir
según su documentación) parcheado binariamente, con bibliotecas glibc, un
userspace tipo Termux, una interfaz web React servida en WebView y puentes a
Android (Shizuku, USB OTG, notificaciones, voz). No es un agente propio: el
cerebro es de Google; la ingeniería del autor es la adaptación a Android sin
root ni contenedores. Eso es meritorio y difícil, y también es su fragilidad.

## 2. Cifras verificadas por API (2026-12-24)

| Dato | Valor |
|---|---|
| Creado | 2026-11-10 |
| Estrellas / forks | 312 / 47 |
| Commits | 40 (38 del autor, 2 externos de 1 commit) |
| Releases | 33, de v2.32.1 (2026-11-15) a v2.43.3 (2026-12-24) |
| Descargas APK acumuladas | 26.897 |
| APK última | 162,1 MB |
| Árbol | 838 archivos, 250,2 MB sin comprimir |
| Lenguajes (bytes GitHub) | JavaScript 3,0 MB, Java 0,84 MB, CSS 0,57 MB, Python 0,18 MB, Shell 0,09 MB |
| CI | Ninguno: `.github/` solo trae FUNDING.yml |
| Pruebas | Solo `bus/selftest` (12 chequeos shell); sin suite Java/JS/Rust en el repo |

Composición del árbol por peso: `core/` 90,1 MB (motor comprimido 84,8 MB +
glibc), `web/` 49,5 MB (main.js 15,8 MB, 30 idiomas, 316 iconos SVG),
`tools/` 42,5 MB (android.jar y r8.jar de compilación), `plugins/` 31,6 MB
(binarios craft-anything/Ghidra), `env/` 28,0 MB (bootstrap Termux 23,6 MB),
`app/` 1,0 MB (129 archivos Java). Es decir: el código fuente propio es una
fracción pequeña; el peso son binarios de terceros empaquetados.

## 3. Arquitectura real (5 capas, confirmada en código y docs)

1. **Anfitrión Android** (`app/`, Java 8 puro, minSdk 24, targetSdk 28 a
   propósito para poder ejecutar binarios desde datos de la app pese a W^X):
   supervisor de proceso con reinicio exponencial (2/5/10 s), servicio en primer
   plano con WakeLock, splash en 3 estados que se retira al primer render real,
   icono lanzador claro/oscuro con actividades reales, DocumentsProvider SAF
   con lista estricta de exclusión de secretos, actualizador OTA propio,
   respaldo/restauración (BackupManager, 56 KB), puente USB OTG en loopback
   (UsbOtgBridgeServer, 51 KB) para ADB/Fastboot/UART sin root, modo anfitrión
   nativo sin WebView (HostDashboardView, 54 KB) y cliente Shizuku propio
   (59 KB).
2. **Interfaz web** (`web/`): SPA React del propio Antigravity adaptada con
   parches JS propios (táctil, i18n por diccionarios, reanudación WebSocket,
   puentes de respaldo/actualización/energía), servida desde disco por
   interceptación de peticiones para no gastar CPU del motor en estáticos.
3. **Motor parcheado** (`patches/`, Python): parches binarios sin offsets fijos,
   localizados por firmas y por la tabla de funciones Go (pclntab), con
   verificación fail-closed e idempotencia: syscalls bloqueadas por seccomp,
   detección de user-namespaces ausentes, ruta DNS, preservación del manejador
   SIGILL para CPU ARMv8.0, y puertas opcionales de elegibilidad/voz/sandbox
   (solo con `--region-bypass`, no en la release normal según su doc).
4. **Bus de shell** (`bus/`): compositor modular POSIX con contrato por canal
   (up/down/args/servicio/doctor), perfiles y registro de endpoints; orquesta
   prefijo, glibc, certificados, DNS, red, motor, paquetes y archivos.
5. **Userspace Bionic** (`env/`): bootstrap tipo Termux reubicado a su paquete,
   gestor `pkg` propio (Bash/AWK y versión Rust multicall `agy-box`: paquetes
   .deb en paralelo con TLS propio, demonio inotify, reescritura de rutas,
   notificaciones), capa de compatibilidad ARMv8.0 por trampa-y-emulación
   (liblse_compat en C) y puente DNS para binarios Go.

## 4. Licencias: la puerta que manda

- GitHub clasifica la licencia como `NOASSERTION` (otra).
- `LICENSE` parte I: las modificaciones del autor (v2.29.0–v2.43.3) son
  **no comerciales** con atribución obligatoria y enlace visible; prohibido
  vender, preinstalar en hardware comercial o rebrander sin permiso escrito.
- Parte II: la base heredada de werdio325-png/antigravity-android es Apache 2.0.
- El motor `language_server`, la UI React y los modelos son de Google, con sus
  propios términos; el repo los redistribuye parcheados. PDF.js es Apache 2.0.
  Ghidra y demás binarios traen licencias propias no inventariadas en un solo
  archivo SBOM del repo.

Conclusión de licencia para la casa: **cero código, cero texto, cero recursos**
de este repo entran a Chase (MIT), ChaseOS o el kernel. Solo conceptos,
reescritos desde cero. Quien quiera la base Apache debe ir al upstream
werdio325-png y verificar archivo por archivo, no a este derivado NC.

## 5. Real contra humo

Real y sostenido por código/artefactos en el repo:
- APK firmado publicándose a ritmo alto (33 releases en ~5 semanas, descargas
  reales), motor parcheado con manifiesto SHA-256, supervisor con reinicio,
  DocumentsProvider con exclusiones de secretos bien pensadas, OTA con
  respaldo, USB OTG loopback, Shizuku/rish, pkg propio con resolución de
  dependencias y comparación de versiones Debian, agy-box Rust multicall,
  compatibilidad ARMv8.0, i18n amplio (30 paquetes web), modo anfitrión sin
  WebView, reglas AGENTS.md y skills progresivas para el agente en Android.

Afirmado pero no verificable desde el repo (humo o, como mínimo, sin evidencia):
- Modelos con nombres no contrastables (Gemini 4 Neon/Carbon/Argon/Hydrogen,
  Claude 5.5): son etiquetas que el motor de Google sirva o no; el repo no
  prueba su existencia ni su acceso.
- Cifras de rendimiento y memoria (112x, 41 ms, 31–36 ms WebRTC, tablas PSS):
  mediciones del autor en un equipo, sin banco reproducible ni CI que las repita.
- "302 herramientas MCP" y "91 herramientas GitHub": conteos de binarios
  empaquetados, no auditados aquí.
- Seguridad: targetSdk 28, cleartext permitido, permisos amplios
  (MANAGE_EXTERNAL_STORAGE, cámara, micrófono, instalar paquetes, ignorar
  optimización de batería, arranque al encender) y ejecución de binarios
  descargados son superficie de riesgo real; no hay auditoría externa visible.
- Sostenibilidad: un solo autor, sin CI, sin pruebas automatizadas serias y
  dependiente de que Google no cambie el motor, los términos o el acceso.
  Cada release de Google puede romper los parches binarios.

Veredicto: aplicación ingeniosa y trabajada de verdad en la capa Android;
producto frágil como dependencia. Para Lucas: estudiarla sí, instalarla en el
teléfono principal con cuentas importantes, no sin pensarlo; basar Chase en
ella, jamás.

## 6. Cosecha máxima limpia (conceptos, sin código)

### Para Chase (Go puro, MIT)
1. Supervisor de proceso con reinicio exponencial y contador que se reinicia
   tras uptime sano; sonda de listo por loopback antes de declarar vivo.
2. Splash/arranque en estados (cargando, transitorio con cuenta atrás, error
   con reintento) que se retira al primer render real, nunca por temporizador.
3. Interfaz anfitriona nativa liviana sin navegador pesado en reposo, con
   presupuesto de memoria medido en equipo real (puerta M-407).
4. Estáticos servidos desde disco por interceptación; el motor solo atiende
   API/streaming.
5. Reanudación de streams tras fondo/pantalla apagada con estado explícito.
6. DocumentsProvider/SAF con exclusión estricta de secretos por ruta, nombre y
   extensión, y carpetas protegidas contra borrado total.
7. Respaldo/restauración con secretos siempre fuera y UUID por dispositivo.
8. OTA en un toque con respaldo previo, verificación de firma/huella y reversión.
9. Multicall propio: un binario, subcomandos por nombre (pkg, demonio,
   notificar, arreglar rutas), arranque rápido y heap pequeño medidos.
10. Gestor de paquetes bajo demanda con resolución de dependencias, comparación
    de versiones correcta, descarga paralela acotada y catálogo firmado.
11. Reglas de entorno siempre activas (AGENTS.md) + skills progresivas que solo
    cargan al invocarse, con presupuesto de tokens declarado.
12. Notificaciones nativas desde terminal y demonio de tareas diferidas/
    periódicas/por evento con límites y registro.
13. Telemetría visible de memoria/latencia/energía en `chase doctor`.
14. Adaptación táctil: menús pensados para hover convertidos a toque, viewport
    que sigue al teclado, sin retardo de tap.
15. Icono/tema lanzador claro-oscuro con actividades reales y splash coherente.
16. Puente USB OTG loopback con autenticación y túneles acotados (solo opt-in).
17. Compatibilidad con CPU viejas por detección de capacidades y ruta segura,
    nunca asumiendo instrucciones modernas.
18. Manifiesto SHA-256 de runtime verificado al primer arranque, fail-closed.
19. Perfiles de entorno componibles (canales up/down LIFO + doctor por canal).
20. i18n por diccionarios cargados bajo demanda, español primero en la casa.

### Para ChaseOS (Debian liviano hoy, kernel mañana)
1. Modo anfitrión liviano: escritorio mínimo en reposo, pesado solo al pedirlo.
2. Actualización A/B con respaldo, restauración y reversión en un toque.
3. Centro con telemetría real (RAM, latencia, energía, servicios) y doctor.
4. Complementos/controladores bajo demanda firmados, licencia visible,
   reversibles, solo para el hardware presente.
5. Primer arranque en estados con reintento claro y registro exportable.
6. Exposición SAF/archivos con secretos excluidos por diseño.
7. Perfiles componibles de servicios con doctor por módulo.
8. Energía: WakeLock solo con trabajo pedido; dormir en reposo.
9. Compatibilidad con hardware humilde detectada, no asumida.
10. Manifiesto de integridad de la imagen verificado al arrancar.

### Para el kernel propio (Rust/Go)
1. Dormir CPU en reposo (tickless/idle) y despertar por interrupción.
2. Detección de capacidades CPU y rutas seguras para hardware viejo.
3. Supervisor de servicios con reinicio acotado y sonda de listo.
4. Controladores bajo demanda firmados con manifiesto SHA-256 fail-closed.
5. Registro de arranque exportable y pantalla de error con reintento.
6. Presupuesto de memoria por servicio visible desde la terminal del kernel.

### Para Android (Chase APK/Termux)
1. APK nativa sin WebView pesado en reposo; Termux como ruta opcional, no base.
2. Sin targetSdk viejo como truco permanente: binarios nativos por la vía
   soportada y permisos mínimos, pedidos al usar la función.
3. Shizuku solo opt-in explícito, nunca privilegio por defecto.
4. Voz opcional apagada en reposo con indicador visible.
5. Descargas bajo demanda con huella verificada y reanudación.

## 7. Lo que no se cosecha y por qué

Código/texto/recursos NC (licencia), parches binarios sobre apps de Google
(fragilidad y términos), bypass de elegibilidad/región (no evadir reglas de
terceros), targetSdk 28 + cleartext + permisos amplios (seguridad), ingeniería
inversa pesada precargada (contradice lo liviano), catálogos sin firma,
privilegios Shizuku por defecto, afirmaciones de modelos sin evidencia y
cifras de rendimiento sin banco reproducible.

## 8. Orden de aplicación sugerido

1. Chase: supervisor+sonda, doctor con telemetría, manifiesto de integridad.
2. Chase Android: interfaz nativa liviana y permisos mínimos por función.
3. ChaseOS: telemetría en Centro, reversión A/B verificada, doctor por módulo.
4. Kernel: idle/dormir CPU, capacidades CPU, supervisor de servicios.
5. Catálogo firmado único de complementos/controladores para los tres.

Cada punto entra con prueba y medición en equipo real; ninguno se anuncia
hecho por estar escrito aquí. Este informe es análisis y cosecha de conceptos:
no se copió código del repositorio analizado.
