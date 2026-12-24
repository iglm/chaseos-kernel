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
Estado: prototipo verificado con pruebas; el catálogo de familias
WiFi con licencias verificadas ya existe (abajo) y el catálogo
firmado real por dispositivo exacto (virtio, HID, AHCI/NVMe y
manifiestos WiFi firmados con la clave de Chase) es el siguiente
paso, cada controlador probado en destino.

Firmware WiFi bajo demanda (M-444, carril 5,
`wifi_firmware.go` + `docs/WIFI-FIRMWARE.md`): catálogo por
familia con la licencia de redistribución verificada en la
fuente el 2026-12-24 (Intel iwlwifi, Qualcomm
ath10k/ath11k/ath12k, MediaTek mt76, Realtek rtw88/rtw89,
Broadcom brcmfmac y ath9k_htc abierto: redistribuibles sin
modificar y con su licencia; Broadcom b43: propietario sin
permiso, catalogado como no redistribuible). La puerta
`PuertaRedistribucionWifi` impide repartir firmware propietario
o desconocido aunque el manifiesto firmado se declare
redistribuible: la licencia debe coincidir exactamente con la
verificada y el archivo de licencia debe viajar junto al
firmware. `SeleccionarDescargasWifi` solo elige el archivo del
hardware presente y verifica la firma Ed25519 del manifiesto
completo antes de descargar; `VerificarYPlanificarWifi` exige
además la huella SHA-256 exacta de los bytes recibidos antes de
planificar la carga como blob separado y sin modificar.
`ValidarPaqueteWifi` bloquea propietarios en ISO/paquetes. Todo
rechazo va en español sencillo. Pruebas en
`wifi_firmware_test.go`: acepta redistribuible presente y
rechaza propietario, alterado, desconocido y hardware ausente.
En el repo no vive ningún firmware binario; el kernel Rust
todavía no tiene controlador WiFi.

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
