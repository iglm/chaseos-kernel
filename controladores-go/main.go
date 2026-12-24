// Prototipo seguro de controladores bajo demanda para Chase/ChaseOS.
// Go puro, solo biblioteca estándar. No descarga ni ejecuta código ajeno:
// planifica, verifica licencia/firma/huella y genera esqueleto Rust desde
// una especificación de registros (clean-room), nunca transpila a ciegas.
package main

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"sort"
	"strings"
	"sync"
)

type Device struct {
	Bus      string `json:"bus"` // pci | usb
	VendorID string `json:"vendor_id"`
	DeviceID string `json:"device_id"`
	Class    string `json:"class"` // network | wifi | storage | display | input | audio (sin printer)
}

type Entry struct {
	ID                string `json:"id"`
	Bus               string `json:"bus"`
	VendorID          string `json:"vendor_id"`
	DeviceID          string `json:"device_id"`
	License           string `json:"license"`
	Source            string `json:"source"`
	ArtifactSHA256    string `json:"artifact_sha256"`
	SignatureB64      string `json:"signature_b64"` // Ed25519 sobre Canonical()
	Transform         string `json:"transform"`     // existing-rust | existing-go | spec-codegen | c2rust-sandbox
	Redistributable   bool   `json:"redistributable"`
	FirmwareBlob      bool   `json:"firmware_blob"`
	Class             string `json:"class"`              // network|wifi|storage|display|input|audio (sin printer)
	EnterprisePreload bool   `json:"enterprise_preload"` // precarga de fabrica pagada por empresa
	PreloadPaid       bool   `json:"preload_paid"`
}

// Canonical es la forma firmada del manifiesto (v2, auditoría
// Gemini 2026-12-23 A1): JSON canónico con TODOS los campos de
// seguridad, incluidos Redistributable y FirmwareBlob. Antes se
// unían 11 campos con "|" y esos dos quedaban fuera: un
// manifiesto firmado podía alterarse a Redistributable=true y
// FirmwareBlob=true sin invalidar la firma Ed25519. Cambiar esta
// forma invalida firmas viejas a propósito: hay que re-firmar el
// catálogo con la clave confiable, nunca aceptar la forma v1.
func (e Entry) Canonical() []byte {
	canon := struct {
		ID                string `json:"id"`
		Bus               string `json:"bus"`
		VendorID          string `json:"vendor_id"`
		DeviceID          string `json:"device_id"`
		License           string `json:"license"`
		Source            string `json:"source"`
		ArtifactSHA256    string `json:"artifact_sha256"`
		Transform         string `json:"transform"`
		Redistributable   bool   `json:"redistributable"`
		FirmwareBlob      bool   `json:"firmware_blob"`
		Class             string `json:"class"`
		EnterprisePreload bool   `json:"enterprise_preload"`
		PreloadPaid       bool   `json:"preload_paid"`
	}{
		ID:                e.ID,
		Bus:               strings.ToLower(e.Bus),
		VendorID:          strings.ToLower(e.VendorID),
		DeviceID:          strings.ToLower(e.DeviceID),
		License:           e.License,
		Source:            e.Source,
		ArtifactSHA256:    strings.ToLower(e.ArtifactSHA256),
		Transform:         e.Transform,
		Redistributable:   e.Redistributable,
		FirmwareBlob:      e.FirmwareBlob,
		Class:             strings.ToLower(e.Class),
		EnterprisePreload: e.EnterprisePreload,
		PreloadPaid:       e.PreloadPaid,
	}
	b, _ := json.Marshal(canon)
	return b
}

var permissive = map[string]bool{
	"MIT": true, "Apache-2.0": true, "BSD-2-Clause": true,
	"BSD-3-Clause": true, "ISC": true, "0BSD": true, "CC0-1.0": true,
}

// LicenseGate decide dónde puede vivir el controlador según su licencia.
func LicenseGate(e Entry) (mode string, ok bool, reason string) {
	switch {
	case permissive[e.License]:
		return "kernel-o-usuario", true, "licencia permisiva con crédito"
	case e.License == "MPL-2.0":
		return "modulo-separado", true, "MPL: archivos separados, cambios publicados"
	case strings.HasPrefix(e.License, "GPL") || strings.HasPrefix(e.License, "LGPL"):
		// Nunca enlazar GPL dentro del kernel MIT de ChaseOS.
		return "proceso-aislado", true, "GPL solo como proceso separado con fuente ofrecida, nunca enlazado al kernel"
	case e.FirmwareBlob && e.Redistributable && strings.HasPrefix(e.License, "LicenseRef-"):
		// A1: el blob no pasa solo por dos booleanos; la licencia
		// debe estar nombrada (SPDX LicenseRef-*, p. ej. la
		// entrada WHENCE de linux-firmware que permite
		// redistribuirlo sin modificar).
		return "firmware-blob", true, "firmware solo como blob separado, sin modificar, con licencia nombrada que permite redistribuir"
	default:
		return "", false, "licencia desconocida o no redistribuible: no se cosecha código"
	}
}

func Verify(e Entry, artifact []byte, trusted ed25519.PublicKey) error {
	sum := sha256.Sum256(artifact)
	if hex.EncodeToString(sum[:]) != strings.ToLower(e.ArtifactSHA256) {
		return fmt.Errorf("huella SHA-256 no coincide")
	}
	sig, err := base64.StdEncoding.DecodeString(e.SignatureB64)
	if err != nil || !ed25519.Verify(trusted, e.Canonical(), sig) {
		return fmt.Errorf("firma Ed25519 inválida o clave no confiable")
	}
	return nil
}

func Match(dev Device, catalog []Entry) (Entry, bool) {
	for _, e := range catalog {
		// A1: los IDs PCI/USB son hexadecimales; "1AF4" y "1af4"
		// son el mismo dispositivo.
		if strings.EqualFold(e.Bus, dev.Bus) &&
			strings.EqualFold(e.VendorID, dev.VendorID) &&
			strings.EqualFold(e.DeviceID, dev.DeviceID) {
			return e, true
		}
	}
	return Entry{}, false
}

// BuildPlanVerified es la ruta completa y segura: primero verifica
// huella SHA-256 y firma Ed25519 del manifiesto canónico contra
// la clave confiable, y solo entonces planifica. BuildPlan solo
// planifica (no tiene artefacto ni clave); quien descargue un
// controlador debe pasar por aquí antes de cargarlo.
func BuildPlanVerified(dev Device, catalog []Entry, artifact []byte, trusted ed25519.PublicKey) (Plan, error) {
	e, found := Match(dev, catalog)
	if !found {
		return Plan{}, fmt.Errorf("sin controlador catalogado para %s %s:%s; Chase pide especificación/fuente, no inventa uno", dev.Bus, dev.VendorID, dev.DeviceID)
	}
	if err := Verify(e, artifact, trusted); err != nil {
		return Plan{}, fmt.Errorf("verificación del controlador %s: %w", e.ID, err)
	}
	return BuildPlan(dev, catalog)
}

type Plan struct {
	Device  Device   `json:"device"`
	EntryID string   `json:"entry_id"`
	Mode    string   `json:"mode"`
	Steps   []string `json:"steps"`
}

// BuildPlan: solo el controlador del hardware presente; nada precargado.
func BuildPlan(dev Device, catalog []Entry) (Plan, error) {
	e, found := Match(dev, catalog)
	if !found {
		return Plan{}, fmt.Errorf("sin controlador catalogado para %s %s:%s; Chase pide especificación/fuente, no inventa uno", dev.Bus, dev.VendorID, dev.DeviceID)
	}
	if e.Class != "" && !strings.EqualFold(e.Class, dev.Class) {
		return Plan{}, fmt.Errorf("clase del manifiesto (%q) no coincide con dispositivo (%q)", e.Class, dev.Class)
	}
	if !BasicClass(dev.Class) {
		return Plan{}, fmt.Errorf("clase %q fuera de lo basico de ChaseOS (wifi/red, discos, pantalla, teclado/raton, audio/microfono; sin impresora); no se carga por defecto", dev.Class)
	}
	if e.FirmwareBlob && strings.EqualFold(dev.Class, "wifi") {
		// M-444: el firmware WiFi no entra por la puerta genérica,
		// que solo exige un LicenseRef-* cualquiera. Debe pasar la
		// puerta por familia de wifi_firmware.go, donde la licencia
		// declarada coincide exactamente con la verificada en la
		// fuente (así Broadcom b43 y licencias inventadas quedan
		// fuera aunque el manifiesto se declare redistribuible).
		return Plan{}, fmt.Errorf("No puedo usar este WiFi todavía: su archivo de arranque debe pasar la puerta de firmware WiFi por familia (SeleccionarDescargasWifi y VerificarYPlanificarWifi), no la puerta genérica de controladores")
	}
	if e.EnterprisePreload && !e.PreloadPaid {
		return Plan{}, fmt.Errorf("precarga empresarial sin pago verificado: para la persona es bajo demanda; la precarga de fabrica es servicio comercial pagado")
	}
	mode, ok, reason := LicenseGate(e)
	if !ok {
		return Plan{}, fmt.Errorf("puerta de licencia: %s", reason)
	}
	transform := map[string]string{
		"existing-rust":  "usar puerto Rust existente verificado",
		"existing-go":    "usar puerto Go existente verificado",
		"spec-codegen":   "generar Rust desde especificación de registros (clean-room), sin copiar código",
		"c2rust-sandbox": "transpilar C a Rust solo en caja de arena sin red, revisión humana obligatoria",
	}[e.Transform]
	if transform == "" {
		return Plan{}, fmt.Errorf("transformación no permitida: %s", e.Transform)
	}
	return Plan{Device: dev, EntryID: e.ID, Mode: mode, Steps: []string{
		"detectar hardware presente (PCI/USB), no cargar catálogo completo en RAM",
		"descargar solo este controlador: " + e.Source,
		"verificar SHA-256 y firma Ed25519 contra clave confiable de Chase",
		"puerta de licencia: " + reason,
		"transformar: " + transform,
		"compilar en caja de arena sin red ni credenciales",
		"probar en máquina virtual / proceso aislado con límites de memoria y tiempo",
		"pedir aprobación de la persona en lenguaje simple",
		"cargar como " + mode + " con foto previa para revertir",
		"guardar en caché firmada; al retirar el hardware, descargar de memoria",
	}}, nil
}

type Register struct {
	Name   string `json:"name"`
	Offset int    `json:"offset"`
	Bits   int    `json:"bits"`
}

// CodegenRust genera un esqueleto seguro desde la especificación pública
// de registros. Es la vía honesta de "transformar": especificación -> Rust,
// no copiar ni traducir código con licencia incompatible.
// sanitizeRustIdent deja un identificador Rust válido: solo
// [A-Za-z0-9_], cualquier otro carácter pasa a "_" y un dígito
// inicial recibe prefijo "_". Sin esto, un nombre de registro con
// guiones o espacios generaba Rust que no compila (M6).
func sanitizeRustIdent(name string) string {
	var b strings.Builder
	for _, r := range name {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r >= '0' && r <= '9', r == '_':
			b.WriteRune(r)
		default:
			b.WriteByte('_')
		}
	}
	out := b.String()
	if out == "" {
		return "_sin_nombre"
	}
	if out[0] >= '0' && out[0] <= '9' {
		out = "_" + out
	}
	return out
}

func CodegenRust(driver string, regs []Register) string {
	// M6: no mutar el slice del llamador al ordenar.
	ordered := make([]Register, len(regs))
	copy(ordered, regs)
	sort.Slice(ordered, func(i, j int) bool { return ordered[i].Offset < ordered[j].Offset })
	driver = sanitizeRustIdent(driver)
	var b strings.Builder
	fmt.Fprintf(&b, "// Generado por Chase desde especificación pública. Revisar antes de cargar.\npub struct %s { base: usize }\nimpl %s {\n", driver, driver)
	for _, r := range ordered {
		typ := "u32"
		switch r.Bits {
		case 8:
			typ = "u8"
		case 16:
			typ = "u16"
		case 32:
			typ = "u32"
		case 64:
			typ = "u64"
		}
		offset := r.Offset
		nota := ""
		if offset < 0 {
			offset = 0
			nota = " // offset negativo en la especificación: corregido a 0, revisar"
		}
		fmt.Fprintf(&b, "    pub const %s: usize = %#x; // %s%s\n",
			strings.ToUpper(sanitizeRustIdent(r.Name)), offset, typ, nota)
	}
	b.WriteString("}\n")
	return b.String()
}

func main() {
	dev := Device{Bus: "pci", VendorID: "1af4", DeviceID: "1000", Class: "network"}
	catalog := []Entry{{ID: "virtio-net", Bus: "pci", VendorID: "1af4", DeviceID: "1000",
		License: "MIT", Source: "catalogo-chase firmado", Transform: "existing-rust", Redistributable: true}}
	plan, err := BuildPlan(dev, catalog)
	if err != nil {
		panic(err)
	}
	out, _ := json.MarshalIndent(plan, "", "  ")
	fmt.Println(string(out))
	fmt.Print(CodegenRust("VirtioNet", []Register{{"status", 0x12, 8}, {"queue_sel", 0x0e, 16}}))
}

// BasicClass: filosofia Lucas 2026-12-23. ChaseOS no carga camaras ni
// miles de dispositivos por defecto; solo lo basico para que el equipo
// funcione y Chase haga lo pesado por API/modelo local.
func BasicClass(class string) bool {
	switch strings.ToLower(class) {
	case "network", "wifi", "storage", "display", "input", "audio":
		return true
	}
	return false
}

// PlansForDevices planifica en paralelo (goroutines) solo el hardware
// presente. Un dispositivo sin controlador no tumba a los demas: su error
// queda registrado y Chase lo explica en simple, sin inventar driver.
func PlansForDevices(devices []Device, catalog []Entry) ([]Plan, []error) {
	plans := make([]Plan, len(devices))
	errs := make([]error, len(devices))
	var wg sync.WaitGroup
	for i, dev := range devices {
		wg.Add(1)
		go func(i int, dev Device) {
			defer wg.Done()
			plans[i], errs[i] = BuildPlan(dev, catalog)
		}(i, dev)
	}
	wg.Wait()
	return plans, errs
}
