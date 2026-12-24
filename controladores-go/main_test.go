package main

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"strings"
	"testing"
)

func TestPlanSoloHardwarePresente(t *testing.T) {
	cat := []Entry{{ID: "virtio-net", Bus: "pci", VendorID: "1af4", DeviceID: "1000", License: "MIT", Transform: "existing-rust"}}
	p, err := BuildPlan(Device{"pci", "1af4", "1000", "network"}, cat)
	if err != nil || len(p.Steps) != 10 {
		t.Fatalf("plan: %v %+v", err, p)
	}
	if _, err := BuildPlan(Device{"pci", "dead", "beef", "network"}, cat); err == nil {
		t.Fatal("hardware desconocido debe rechazarse, no inventarse")
	}
}

func TestLicencias(t *testing.T) {
	if m, ok, _ := LicenseGate(Entry{License: "GPL-2.0"}); !ok || m != "proceso-aislado" {
		t.Fatal("GPL nunca enlazado al kernel")
	}
	if _, ok, _ := LicenseGate(Entry{License: "Propietaria"}); ok {
		t.Fatal("propietaria sin redistribución debe rechazarse")
	}
	if _, ok, _ := LicenseGate(Entry{License: "Apache-2.0"}); !ok {
		t.Fatal("Apache debe pasar")
	}
}

func TestFirmaYHuella(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	artifact := []byte("driver-bytes")
	sum := sha256.Sum256(artifact)
	e := Entry{ID: "x", License: "MIT", ArtifactSHA256: hex.EncodeToString(sum[:]), Transform: "existing-go"}
	e.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, e.Canonical()))
	if err := Verify(e, artifact, pub); err != nil {
		t.Fatal(err)
	}
	if err := Verify(e, []byte("alterado"), pub); err == nil {
		t.Fatal("artefacto alterado debe fallar")
	}
	e.License = "GPL-2.0" // alterar manifiesto rompe la firma
	if err := Verify(e, artifact, pub); err == nil {
		t.Fatal("manifiesto alterado debe fallar firma")
	}
}

func TestCodegen(t *testing.T) {
	s := CodegenRust("VirtioNet", []Register{{"status", 0x12, 8}})
	if !strings.Contains(s, "STATUS") || !strings.Contains(s, "0x12") {
		t.Fatal(s)
	}
}

func TestSoloBasicoYPrecargaPagada(t *testing.T) {
	cat := []Entry{{ID: "cam", Bus: "usb", VendorID: "046d", DeviceID: "0825", License: "MIT", Transform: "existing-go", Class: "camera"}}
	if _, err := BuildPlan(Device{"usb", "046d", "0825", "camera"}, cat); err == nil {
		t.Fatal("camara no es basico: no cargar por defecto")
	}
	cat2 := []Entry{{ID: "wifi-oem", Bus: "pci", VendorID: "8086", DeviceID: "2723", License: "MIT", Transform: "existing-rust", Class: "wifi", EnterprisePreload: true}}
	if _, err := BuildPlan(Device{"pci", "8086", "2723", "wifi"}, cat2); err == nil {
		t.Fatal("precarga empresarial sin pago debe rechazarse")
	}
	cat2[0].PreloadPaid = true
	if _, err := BuildPlan(Device{"pci", "8086", "2723", "wifi"}, cat2); err != nil {
		t.Fatal(err)
	}
}

func TestPlanesParalelosSoloPresentes(t *testing.T) {
	cat := []Entry{{ID: "virtio-net", Bus: "pci", VendorID: "1af4", DeviceID: "1000", License: "MIT", Transform: "existing-rust", Class: "network"}}
	plans, errs := PlansForDevices([]Device{{"pci", "1af4", "1000", "network"}, {"pci", "dead", "beef", "network"}}, cat)
	if errs[0] != nil || plans[0].EntryID != "virtio-net" || errs[1] == nil {
		t.Fatalf("planes=%+v errs=%v", plans, errs)
	}
}

// A1 (auditoría Gemini 2026-12-23): alterar Redistributable o
// FirmwareBlob tras firmar debe romper la firma; antes esos
// campos no entraban en Canonical y el manifiesto firmado se
// podía voltear a redistribuible sin invalidarla.
func TestFirmaCubreRedistributableYFirmwareBlob(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	artifact := []byte("driver-bytes")
	sum := sha256.Sum256(artifact)
	e := Entry{ID: "wifi", Bus: "pci", VendorID: "8086", DeviceID: "2723",
		License: "Propietaria", ArtifactSHA256: hex.EncodeToString(sum[:]),
		Transform: "existing-rust", Class: "wifi"}
	e.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, e.Canonical()))
	if err := Verify(e, artifact, pub); err != nil {
		t.Fatal(err)
	}
	alterada := e
	alterada.Redistributable = true
	alterada.FirmwareBlob = true
	if err := Verify(alterada, artifact, pub); err == nil {
		t.Fatal("voltear Redistributable/FirmwareBlob debe romper la firma")
	}
	// Y la puerta de licencias no aprueba el blob solo por los
	// booleanos: exige licencia nombrada LicenseRef-*.
	if _, ok, _ := LicenseGate(alterada); ok {
		t.Fatal("blob sin licencia nombrada no debe pasar la puerta")
	}
	alterada.License = "LicenseRef-linux-firmware"
	if m, ok, _ := LicenseGate(alterada); !ok || m != "firmware-blob" {
		t.Fatal("blob redistribuible con LicenseRef debe pasar como firmware-blob")
	}
}

func TestMatchInsensibleMayusculasYClase(t *testing.T) {
	cat := []Entry{{ID: "virtio-net", Bus: "PCI", VendorID: "1AF4", DeviceID: "1000",
		License: "MIT", Transform: "existing-rust", Class: "network"}}
	if _, err := BuildPlan(Device{"pci", "1af4", "1000", "network"}, cat); err != nil {
		t.Fatal(err)
	}
	if _, err := BuildPlan(Device{"pci", "1af4", "1000", "storage"}, cat); err == nil {
		t.Fatal("clase del manifiesto distinta a la del dispositivo debe rechazarse")
	}
}

func TestBuildPlanVerifiedExigeFirma(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	artifact := []byte("driver-bytes")
	sum := sha256.Sum256(artifact)
	e := Entry{ID: "virtio-net", Bus: "pci", VendorID: "1af4", DeviceID: "1000",
		License: "MIT", ArtifactSHA256: hex.EncodeToString(sum[:]),
		Transform: "existing-rust", Class: "network", Redistributable: true}
	e.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, e.Canonical()))
	dev := Device{"pci", "1af4", "1000", "network"}
	if _, err := BuildPlanVerified(dev, []Entry{e}, artifact, pub); err != nil {
		t.Fatal(err)
	}
	if _, err := BuildPlanVerified(dev, []Entry{e}, []byte("otro"), pub); err == nil {
		t.Fatal("artefacto que no coincide con la huella firmada debe rechazarse")
	}
}

// M-398: la impresora salio de lo basico (filosofia de Lucas:
// wifi/red, discos, pantalla, teclado/raton y audio/microfono,
// sin impresora). BasicClass la rechaza en cualquier caja y
// BuildPlan no planifica un controlador de impresora aunque el
// catalogo lo traiga firmado y con licencia permisiva.
func TestSinImpresoraEnLoBasico(t *testing.T) {
	for _, class := range []string{"network", "wifi", "storage", "display", "input", "audio"} {
		if !BasicClass(class) {
			t.Fatalf("clase basica %q debe pasar", class)
		}
	}
	for _, class := range []string{"printer", "Printer", "PRINTER", "camera", ""} {
		if BasicClass(class) {
			t.Fatalf("clase %q no es basica y no debe pasar", class)
		}
	}
	cat := []Entry{{ID: "printer-usb", Bus: "usb", VendorID: "03f0", DeviceID: "1234",
		License: "MIT", Transform: "existing-go", Class: "printer"}}
	if _, err := BuildPlan(Device{"usb", "03f0", "1234", "printer"}, cat); err == nil {
		t.Fatal("impresora no se carga por defecto: BuildPlan debe rechazarla")
	}
}

// M6: CodegenRust no muta el slice del llamador, sanitiza
// identificadores y soporta registros de 64 bits.
func TestCodegenSeguro(t *testing.T) {
	regs := []Register{{"queue-sel", 0x0e, 16}, {"status reg", 0x12, 8}, {"2base", 0x20, 64}}
	s := CodegenRust("virtio-net", regs)
	if regs[0].Name != "queue-sel" {
		t.Fatal("CodegenRust mutó el slice del llamador")
	}
	for _, want := range []string{"pub struct virtio_net", "QUEUE_SEL", "STATUS_REG", "_2BASE", "u64"} {
		if !strings.Contains(s, want) {
			t.Fatalf("falta %q en:\n%s", want, s)
		}
	}
}
