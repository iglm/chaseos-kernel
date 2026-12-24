# Controladores bajo demanda (Go)

Implementación en Go puro (solo biblioteca estándar) de la filosofía
de `docs/FILOSOFIA.md`: Chase busca solo el controlador del hardware
presente, verifica licencia, huella SHA-256 y firma Ed25519, lo
transforma a Rust/Go por rutas seguras y lo carga con aprobación y
reversión, sin precargar miles de controladores innecesarios.

- Solo clases básicas por defecto: red/WiFi, discos, pantalla,
  teclado/ratón y audio/micrófono, **sin impresora** (M-398:
  `BasicClass("printer")` es falso y `BuildPlan` la rechaza).
  Cámara y demás: no por defecto.
- Precarga empresarial de fábrica solo con pago verificado; para la
  persona es bajo demanda.
- Planes en paralelo con goroutines, un error por dispositivo sin
  tumbar a los demás y sin inventar controladores desconocidos.

Uso: `go test -race ./... && go run .`
Estado: prototipo verificado con pruebas; el catálogo firmado real
con lo básico (virtio, HID, AHCI/NVMe, WiFi por familias) es el
siguiente paso, cada controlador probado en destino.

Seguridad del manifiesto (auditoría Gemini 2026-12-23, A1/M6):
la forma canónica firmada es JSON v2 con todos los campos de
seguridad, incluidos `redistributable` y `firmware_blob`;
alterarlos tras firmar rompe la firma Ed25519 (antes quedaban
fuera y se podían voltear sin invalidarla). Las firmas de la
forma v1 ya no valen: hay que re-firmar el catálogo. Un blob de
firmware solo pasa la puerta de licencias con licencia nombrada
`LicenseRef-*` (p. ej. la entrada WHENCE de linux-firmware) y
redistribución permitida. La ruta completa de carga es
`BuildPlanVerified`, que verifica huella y firma antes de
planificar; el emparejamiento de IDs es insensible a mayúsculas
y la clase del manifiesto debe coincidir con la del dispositivo.
