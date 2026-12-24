package main

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"strings"
	"testing"
)

// manifiestoWifiFirmado construye un manifiesto válido para la
// familia dada y lo firma con la clave de prueba, como haría el
// catálogo firmado de Chase. Los bytes son de juguete: en el repo
// no vive ningún firmware binario real.
func manifiestoWifiFirmado(t *testing.T, priv ed25519.PrivateKey, familia, archivo string, dev Device, artifact []byte) WifiFirmwareManifest {
	t.Helper()
	fam, ok := wifiFamilyByID(familia)
	if !ok {
		t.Fatalf("familia de prueba desconocida: %s", familia)
	}
	sum := sha256.Sum256(artifact)
	m := WifiFirmwareManifest{
		FamilyID: familia, FileName: archivo, Version: "prueba-1",
		LicenseFile: fam.LicenseFile,
		Entry: Entry{
			ID: "wifi-" + familia, Bus: dev.Bus, VendorID: dev.VendorID,
			DeviceID: dev.DeviceID, License: fam.LicenseRef,
			Source: "catalogo-chase firmado", ArtifactSHA256: hex.EncodeToString(sum[:]),
			Transform: "firmware-blob", Redistributable: true,
			FirmwareBlob: true, Class: "wifi",
		},
	}
	m.Entry.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, m.CanonicalWifi()))
	return m
}

func TestCatalogoWifiLicenciasVerificadas(t *testing.T) {
	catalogo := WifiFirmwareCatalog()
	if len(catalogo) < 7 {
		t.Fatalf("catálogo demasiado corto: %d familias", len(catalogo))
	}
	for _, fam := range catalogo {
		if fam.SourceURL == "" || fam.VerifiedOn == "" || fam.ConditionsES == "" {
			t.Fatalf("familia %s sin fuente, fecha o condiciones", fam.ID)
		}
		if fam.Redistributable {
			if !strings.HasPrefix(fam.LicenseRef, "LicenseRef-") || fam.LicenseFile == "" {
				t.Fatalf("familia redistribuible %s sin licencia nombrada", fam.ID)
			}
			// La puerta general existente debe aceptarla como blob.
			e := Entry{License: fam.LicenseRef, Redistributable: true, FirmwareBlob: true}
			if mode, ok, _ := LicenseGate(e); !ok || mode != "firmware-blob" {
				t.Fatalf("familia %s no pasa LicenseGate como firmware-blob", fam.ID)
			}
		}
	}
	// El caso propietario real está catalogado como no repartible.
	b43, ok := wifiFamilyByID("broadcom-b43")
	if !ok || b43.Redistributable || b43.LicenseRef != "" {
		t.Fatalf("broadcom-b43 debe estar catalogado como no redistribuible: %+v", b43)
	}
	// La copia devuelta no puede alterar el catálogo interno.
	catalogo[0].Redistributable = false
	if !WifiFirmwareCatalog()[0].Redistributable {
		t.Fatal("WifiFirmwareCatalog debe devolver una copia")
	}
}

func TestWifiAceptaRedistribuibleSoloHardwarePresente(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	artifact := []byte("firmware-de-juguete-intel")
	presente := Device{Bus: "pci", VendorID: "8086", DeviceID: "2723", Class: "wifi"}
	ausente := Device{Bus: "pci", VendorID: "14c3", DeviceID: "7922", Class: "wifi"}
	mPresente := manifiestoWifiFirmado(t, priv, "intel-iwlwifi", "iwlwifi-ty-a0-gf-a0-83.ucode", presente, artifact)
	mAusente := manifiestoWifiFirmado(t, priv, "mediatek-mt76-mt79", "mediatek/WIFI_RAM_CODE_MT7922_1.bin", ausente, []byte("otro"))

	descargas, errs := SeleccionarDescargasWifi([]Device{presente}, []WifiFirmwareManifest{mPresente, mAusente}, pub)
	if errs[0] != nil || descargas[0].FamilyID != "intel-iwlwifi" {
		t.Fatalf("descargas=%+v errs=%v", descargas, errs)
	}
	// Solo se seleccionó el archivo del hardware presente.
	if descargas[0].Manifest.FileName != "iwlwifi-ty-a0-gf-a0-83.ucode" {
		t.Fatalf("se seleccionó un archivo ajeno: %+v", descargas[0])
	}

	plan, err := VerificarYPlanificarWifi(presente, mPresente, artifact, pub)
	if err != nil || plan.Mode != "firmware-blob" || len(plan.Steps) != 6 {
		t.Fatalf("plan=%+v err=%v", plan, err)
	}
}

func TestWifiRechazaPropietarioAunqueVengaFirmado(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	dev := Device{Bus: "pci", VendorID: "14e4", DeviceID: "4315", Class: "wifi"}
	artifact := []byte("firmware-b43-extraido")
	// Manifiesto firmado que miente: dice redistribuible con una
	// licencia inventada para la familia b43 no repartible.
	sum := sha256.Sum256(artifact)
	m := WifiFirmwareManifest{
		FamilyID: "broadcom-b43", FileName: "b43/ucode15.fw", Version: "prueba",
		LicenseFile: "LICENCE.inventada",
		Entry: Entry{
			ID: "wifi-b43", Bus: dev.Bus, VendorID: dev.VendorID, DeviceID: dev.DeviceID,
			License: "LicenseRef-LICENCE-inventada", ArtifactSHA256: hex.EncodeToString(sum[:]),
			Transform: "firmware-blob", Redistributable: true, FirmwareBlob: true, Class: "wifi",
		},
	}
	m.Entry.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, m.CanonicalWifi()))

	if _, errs := SeleccionarDescargasWifi([]Device{dev}, []WifiFirmwareManifest{m}, pub); errs[0] == nil ||
		!strings.Contains(errs[0].Error(), "no dio permiso escrito") {
		t.Fatalf("b43 propietario debe rechazarse en simple, err=%v", errs[0])
	}
	if _, err := VerificarYPlanificarWifi(dev, m, artifact, pub); err == nil {
		t.Fatal("b43 propietario no debe planificarse para carga")
	}
	if err := ValidarPaqueteWifi([]WifiFirmwareManifest{m}); err == nil {
		t.Fatal("b43 propietario no debe entrar en un paquete ni en la ISO")
	}

	// Licencia cambiada por otra familia también se rechaza: el
	// permiso es el de la fuente, no el que declare el manifiesto.
	devIntel := Device{Bus: "pci", VendorID: "8086", DeviceID: "2723", Class: "wifi"}
	mIntel := manifiestoWifiFirmado(t, priv, "intel-iwlwifi", "iwlwifi-ty-a0-gf-a0-83.ucode", devIntel, artifact)
	mIntel.Entry.License = "LicenseRef-LICENCE-mediatek"
	mIntel.Entry.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, mIntel.CanonicalWifi()))
	if _, err := VerificarYPlanificarWifi(devIntel, mIntel, artifact, pub); err == nil ||
		!strings.Contains(err.Error(), "no es la que verifiqué en la fuente") {
		t.Fatalf("licencia ajena a la familia debe rechazarse, err=%v", err)
	}
}

func TestWifiRechazaAlterado(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	artifact := []byte("firmware-de-juguete-qualcomm")
	dev := Device{Bus: "pci", VendorID: "17cb", DeviceID: "1101", Class: "wifi"}
	m := manifiestoWifiFirmado(t, priv, "qualcomm-ath10k-ath11k-ath12k", "ath11k/QCA6390/hw2.0/amss.bin", dev, artifact)

	// Archivo alterado tras descargar: la huella ya no coincide.
	if _, err := VerificarYPlanificarWifi(dev, m, []byte("firmware-alterado"), pub); err == nil ||
		!strings.Contains(err.Error(), "huella de seguridad cambió") {
		t.Fatalf("artefacto alterado debe rechazarse, err=%v", err)
	}
	// Manifiesto alterado tras firmar (archivo cambiado): la
	// firma ya no coincide, aunque el archivo sea el bueno.
	alterado := m
	alterado.FileName = "ath11k/QCA6390/hw2.0/m3.bin"
	if _, err := VerificarYPlanificarWifi(dev, alterado, artifact, pub); err == nil ||
		!strings.Contains(err.Error(), "firma de seguridad") {
		t.Fatalf("manifiesto alterado debe rechazarse, err=%v", err)
	}
	// Voltear redistributable tras firmar también rompe la firma.
	alterado = m
	alterado.Entry.Redistributable = false
	if _, err := VerificarYPlanificarWifi(dev, alterado, artifact, pub); err == nil {
		t.Fatal("voltear redistributable debe rechazarse")
	}
	// Clave no confiable: firma de otro no vale.
	otraPub, _, _ := ed25519.GenerateKey(nil)
	if _, err := VerificarYPlanificarWifi(dev, m, artifact, otraPub); err == nil {
		t.Fatal("firma con clave no confiable debe rechazarse")
	}
	// Nombre que escapa de la carpeta de firmware.
	escapa := manifiestoWifiFirmado(t, priv, "qualcomm-ath10k-ath11k-ath12k", "ath11k/../../etc/passwd", dev, artifact)
	if _, err := VerificarYPlanificarWifi(dev, escapa, artifact, pub); err == nil {
		t.Fatal("ruta con .. debe rechazarse")
	}
}

func TestWifiRechazaDesconocidoEnEspanolSencillo(t *testing.T) {
	pub, priv, _ := ed25519.GenerateKey(nil)
	// Tarjeta sin manifiesto catalogado.
	dev := Device{Bus: "pci", VendorID: "dead", DeviceID: "beef", Class: "wifi"}
	descargas, errs := SeleccionarDescargasWifi([]Device{dev}, nil, pub)
	if descargas[0].FamilyID != "" || errs[0] == nil ||
		!strings.Contains(errs[0].Error(), "No puedo usar este WiFi todavía") ||
		!strings.Contains(errs[0].Error(), "No voy a inventar") {
		t.Fatalf("desconocido debe rechazarse en simple, errs=%v", errs)
	}
	// Familia desconocida en el manifiesto.
	m := manifiestoWifiFirmado(t, priv, "intel-iwlwifi", "iwlwifi-x.ucode",
		Device{Bus: "pci", VendorID: "8086", DeviceID: "2723", Class: "wifi"}, []byte("x"))
	m.FamilyID = "familia-inventada"
	m.Entry.SignatureB64 = base64.StdEncoding.EncodeToString(ed25519.Sign(priv, m.CanonicalWifi()))
	if _, err := PuertaRedistribucionWifi(m); err == nil ||
		!strings.Contains(err.Error(), "familia que todavía no conozco") {
		t.Fatalf("familia desconocida debe rechazarse, err=%v", err)
	}
	// Hardware ausente: el manifiesto válido de otra tarjeta no
	// se descarga para esta.
	presente := Device{Bus: "pci", VendorID: "8086", DeviceID: "2723", Class: "wifi"}
	otra := Device{Bus: "pci", VendorID: "8086", DeviceID: "a0f0", Class: "wifi"}
	mOtra := manifiestoWifiFirmado(t, priv, "intel-iwlwifi", "iwlwifi-so-a0-gf-a0-83.ucode", otra, []byte("y"))
	descargas, errs = SeleccionarDescargasWifi([]Device{presente}, []WifiFirmwareManifest{mOtra}, pub)
	if descargas[0].FamilyID != "" || errs[0] == nil {
		t.Fatalf("firmware de hardware ausente no debe descargarse: %+v %v", descargas, errs)
	}
}

// La puerta genérica de controladores no debe ser un atajo para
// meter firmware WiFi propietario con un LicenseRef inventado:
// BuildPlan lo manda a la puerta por familia.
func TestWifiBlobNoEntraPorPuertaGenerica(t *testing.T) {
	dev := Device{Bus: "pci", VendorID: "14e4", DeviceID: "4315", Class: "wifi"}
	cat := []Entry{{ID: "wifi-b43", Bus: "pci", VendorID: "14e4", DeviceID: "4315",
		License: "LicenseRef-LICENCE-inventada", Transform: "existing-rust",
		Redistributable: true, FirmwareBlob: true, Class: "wifi"}}
	if _, err := BuildPlan(dev, cat); err == nil ||
		!strings.Contains(err.Error(), "puerta de firmware WiFi por familia") {
		t.Fatalf("blob WiFi por puerta genérica debe rechazarse, err=%v", err)
	}
}

func TestPaqueteWifiSoloRedistribuibles(t *testing.T) {
	_, priv, _ := ed25519.GenerateKey(nil)
	intel := manifiestoWifiFirmado(t, priv, "intel-iwlwifi", "iwlwifi-ty-a0-gf-a0-83.ucode",
		Device{Bus: "pci", VendorID: "8086", DeviceID: "2723", Class: "wifi"}, []byte("a"))
	realtek := manifiestoWifiFirmado(t, priv, "realtek-rtw88-rtw89-rtlwifi", "rtw89/rtw8852a_fw.bin",
		Device{Bus: "pci", VendorID: "10ec", DeviceID: "8852", Class: "wifi"}, []byte("b"))
	if err := ValidarPaqueteWifi([]WifiFirmwareManifest{intel, realtek}); err != nil {
		t.Fatal(err)
	}
	// Sin archivo de licencia junto al firmware, el paquete no sale.
	sinLicencia := realtek
	sinLicencia.LicenseFile = ""
	if err := ValidarPaqueteWifi([]WifiFirmwareManifest{intel, sinLicencia}); err == nil {
		t.Fatal("paquete sin licencia entregada debe rechazarse")
	}
}
