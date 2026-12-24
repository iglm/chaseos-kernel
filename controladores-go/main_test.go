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
