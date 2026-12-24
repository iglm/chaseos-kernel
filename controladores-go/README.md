# Controladores bajo demanda (Go)

Implementación en Go puro (solo biblioteca estándar) de la filosofía
de `docs/FILOSOFIA.md`: Chase busca solo el controlador del hardware
presente, verifica licencia, huella SHA-256 y firma Ed25519, lo
transforma a Rust/Go por rutas seguras y lo carga con aprobación y
reversión, sin precargar miles de controladores innecesarios.

- Solo clases básicas por defecto: red/WiFi, discos, pantalla,
  teclado/ratón, impresora, audio. Cámara y demás: no por defecto.
- Precarga empresarial de fábrica solo con pago verificado; para la
  persona es bajo demanda.
- Planes en paralelo con goroutines, un error por dispositivo sin
  tumbar a los demás y sin inventar controladores desconocidos.

Uso: `go test -race ./... && go run .`
Estado: prototipo verificado con pruebas; el catálogo firmado real
con lo básico (virtio, HID, AHCI/NVMe, WiFi por familias) es el
siguiente paso, cada controlador probado en destino.
