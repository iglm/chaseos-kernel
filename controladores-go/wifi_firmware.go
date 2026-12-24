// Sistema de firmware WiFi bajo demanda (M-444, carril 5).
//
// Aprovecha el diseño existente de controladores bajo demanda de
// este paquete (Device, Entry, LicenseGate, BasicClass y la pareja
// huella SHA-256 + firma Ed25519 de Verify) y lo especializa para
// el problema real del WiFi: casi ninguna tarjeta funciona sin un
// archivo de firmware del fabricante, y ese archivo solo se puede
// repartir si su licencia lo permite por escrito.
//
// Reglas de la casa que este archivo hace cumplir en código:
//
//   - Catálogo por familia con la licencia verificada en la fuente
//     (WHENCE y el archivo LICENCE.* de linux-firmware, o la
//     documentación oficial cuando la respuesta es "no se puede
//     redistribuir", como Broadcom b43). Ver docs/WIFI-FIRMWARE.md.
//   - Puerta de redistribución: un firmware propietario sin permiso
//     escrito de redistribución nunca entra en un paquete, una ISO
//     ni una descarga de Chase. No basta con que el manifiesto diga
//     redistributable=true: la licencia declarada debe coincidir
//     exactamente con la del catálogo verificado para esa familia.
//   - Descarga bajo demanda solo para hardware presente: se
//     selecciona únicamente el firmware del dispositivo detectado,
//     nunca el catálogo completo.
//   - Carga segura: la firma Ed25519 cubre el manifiesto completo
//     (familia, archivo, licencia, huella y dispositivo) y se
//     verifica antes de descargar; después de descargar se verifica
//     además la huella SHA-256 del archivo recibido. Un archivo
//     alterado o un manifiesto alterado se rechaza.
//   - Rechazo en español sencillo: cada error explica en palabras
//     simples qué pasó y qué puede hacer la persona, sin códigos.
//
// Este archivo no incluye ningún firmware binario ni descarga nada
// por red: es la puerta de selección y verificación que el
// descargador de Chase debe pasar antes y después de bajar el
// archivo. El kernel Rust todavía no tiene controlador WiFi; esto
// no anuncia WiFi funcionando, anuncia la puerta legal y segura
// lista y probada en el anfitrión.
package main

import (
	"crypto/ed25519"
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"path"
	"strings"
)

// WifiFamily es una familia de tarjetas WiFi con su licencia de
// firmware verificada en la fuente. VendorIDs y Buses son solo una
// pista de emparejamiento: la familia por sí sola nunca autoriza
// una descarga; siempre hace falta un manifiesto firmado para el
// dispositivo exacto presente.
type WifiFamily struct {
	ID              string   `json:"id"`
	Vendor          string   `json:"vendor"`
	DriverFamily    string   `json:"driver_family"`
	Buses           []string `json:"buses"`      // pci | usb | sdio
	VendorIDs       []string `json:"vendor_ids"` // pista, no autorización
	PathPrefixes    []string `json:"path_prefixes"`
	LicenseRef      string   `json:"license_ref"` // SPDX LicenseRef-*; vacío si no hay permiso
	LicenseFile     string   `json:"license_file"`
	SourceURL       string   `json:"source_url"`
	Redistributable bool     `json:"redistributable"`
	// UnmodifiedOnly: Chase siempre carga y reparte el archivo tal
	// cual lo publicó el fabricante, sin tocar un byte, aunque
	// alguna licencia permitiera más.
	UnmodifiedOnly bool   `json:"unmodified_only"`
	ConditionsES   string `json:"conditions_es"`
	VerifiedOn     string `json:"verified_on"`
}

// wifiCatalog es el catálogo verificado. La tabla completa con
// fuentes y condiciones está en docs/WIFI-FIRMWARE.md. La familia
// broadcom-b43 está a propósito con Redistributable=false: es el
// caso real de firmware propietario que no se puede repartir y la
// puerta debe rechazarlo siempre, aunque un manifiesto firmado
// intentara decir lo contrario.
var wifiCatalog = []WifiFamily{
	{
		ID: "intel-iwlwifi", Vendor: "Intel", DriverFamily: "iwlwifi",
		Buses: []string{"pci"}, VendorIDs: []string{"8086"},
		PathPrefixes:    []string{"iwlwifi-", "intel/iwlwifi/"},
		LicenseRef:      "LicenseRef-LICENCE-iwlwifi-firmware",
		LicenseFile:     "LICENCE.iwlwifi_firmware",
		SourceURL:       "https://kernel.googlesource.com/pub/scm/linux/kernel/git/hansg/linux-firmware/+/refs/tags/20201218/LICENCE.iwlwifi_firmware",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "Se puede repartir el archivo binario sin modificar, conservando el aviso de derechos de autor y el texto de la licencia; no se puede desarmar ni cambiar.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "qualcomm-ath10k-ath11k-ath12k", Vendor: "Qualcomm Atheros", DriverFamily: "ath10k/ath11k/ath12k",
		Buses: []string{"pci", "usb", "sdio"}, VendorIDs: []string{"168c", "17cb"},
		PathPrefixes:    []string{"ath10k/", "ath11k/", "ath12k/"},
		LicenseRef:      "LicenseRef-LICENSE-QualcommAtheros-ath10k",
		LicenseFile:     "LICENSE.QualcommAtheros_ath10k",
		SourceURL:       "https://kernel.googlesource.com/pub/scm/linux/kernel/git/kyle/linux-firmware/+/aa23d3665d9f0272f911d8203246f24f2ac56448/LICENSE.QualcommAtheros_ath10k",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "Se puede repartir el archivo binario sin modificar, solo para usarlo con un chip Qualcomm Atheros, conservando el aviso de derechos de autor y el texto de la licencia; no se puede desarmar ni cambiar.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "mediatek-mt76-mt79", Vendor: "MediaTek", DriverFamily: "mt76 (mt7921/mt7922/mt7925 y anteriores)",
		Buses: []string{"pci", "usb", "sdio"}, VendorIDs: []string{"14c3", "0e8d"},
		PathPrefixes:    []string{"mediatek/", "mt76"},
		LicenseRef:      "LicenseRef-LICENCE-mediatek",
		LicenseFile:     "LICENCE.mediatek",
		SourceURL:       "https://github.com/kismetwireless/kismet/blob/master/capture_userspace_usb_wifi/userspace-wifi/firmware/mediatek/LICENCE.mediatek",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "MediaTek da permiso de usar y repartir el firmware para aparatos con sus chips, como archivo separado y sin meterlo dentro del kernel ni bajo licencia GPL; Chase lo reparte sin modificar y con su licencia. Ojo: algunos archivos viejos mt76 usan LICENCE.ralink_a_mediatek_company_firmware, así que el manifiesto de cada archivo debe nombrar la licencia exacta de ese archivo y, si no coincide con la de esta familia, se rechaza hasta catalogarla aparte.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "realtek-rtw88-rtw89-rtlwifi", Vendor: "Realtek", DriverFamily: "rtw88/rtw89/rtlwifi",
		Buses: []string{"pci", "usb"}, VendorIDs: []string{"10ec", "0bda"},
		PathPrefixes:    []string{"rtlwifi/", "rtw88/", "rtw89/"},
		LicenseRef:      "LicenseRef-LICENCE-rtlwifi-firmware",
		LicenseFile:     "LICENCE.rtlwifi_firmware.txt",
		SourceURL:       "https://github.com/kismetwireless/kismet/blob/master/capture_userspace_usb_wifi/userspace-wifi/firmware/rtw89/LICENCE.rtlwifi_firmware.txt",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "Se puede repartir el archivo binario sin modificar, conservando el aviso de derechos de autor y el texto de la licencia; no se puede desarmar ni cambiar.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "broadcom-brcmfmac", Vendor: "Broadcom", DriverFamily: "brcmfmac",
		Buses: []string{"pci", "sdio"}, VendorIDs: []string{"14e4"},
		PathPrefixes:    []string{"brcm/brcmfmac", "brcm/bcm43xx"},
		LicenseRef:      "LicenseRef-LICENCE-broadcom-bcm43xx",
		LicenseFile:     "LICENCE.broadcom_bcm43xx",
		SourceURL:       "https://chromium.googlesource.com/chromiumos/third_party/linux-firmware/+/1504f6418d1a2ba7a9b69f92740b03ce7b21a28b/LICENCE.broadcom_bcm43xx",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "Se puede reproducir y repartir el archivo completo y sin modificar, solo para usarlo con el chip Broadcom para el que fue hecho, entregando copia del acuerdo de licencia; no se puede cambiar ni desarmar. Ojo: algunos archivos brcm/cyfmac son de Cypress con LICENCE.cypress, así que el manifiesto de cada archivo debe nombrar su licencia exacta y, si no coincide con la de esta familia, se rechaza hasta catalogarla aparte.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "atheros-ath9k-htc-open", Vendor: "Qualcomm Atheros", DriverFamily: "ath9k_htc (firmware abierto 1.4.0)",
		Buses: []string{"usb"}, VendorIDs: []string{"0cf3"},
		PathPrefixes:    []string{"ath9k_htc/", "htc_9271", "htc_7010"},
		LicenseRef:      "LicenseRef-LICENCE-open-ath9k-htc-firmware",
		LicenseFile:     "LICENCE.open-ath9k-htc-firmware",
		SourceURL:       "https://git.ceph.com/?p=linux-firmware.git;a=blob;f=LICENCE.open-ath9k-htc-firmware;h=36655b72b57b8f8e2284487bda497a4efbef996f;hb=9dba680579f4071b06b659242cdaf7ab9a959fc4",
		Redistributable: true, UnmodifiedOnly: true,
		ConditionsES: "Es la familia con código fuente público: se puede repartir conservando avisos y licencia. Chase igual lo carga sin modificar, como a todos, para que la huella firmada siga valiendo.",
		VerifiedOn:   "2026-12-24",
	},
	{
		ID: "broadcom-b43", Vendor: "Broadcom", DriverFamily: "b43/b43legacy",
		Buses: []string{"pci"}, VendorIDs: []string{"14e4"},
		PathPrefixes:    []string{"b43/", "b43legacy/"},
		LicenseRef:      "",
		LicenseFile:     "",
		SourceURL:       "https://wireless.docs.kernel.org/en/latest/en/users/drivers/b43/firmware.html",
		Redistributable: false, UnmodifiedOnly: true,
		ConditionsES: "Broadcom no publicó este firmware ni dio permiso de repartirlo: hay que sacarlo del controlador propietario. Chase no lo descarga, no lo mete en la ISO y no lo reparte. La persona tendría que obtenerlo por su cuenta desde la fuente oficial del fabricante, o usar otra tarjeta WiFi.",
		VerifiedOn:   "2026-12-24",
	},
}

// WifiFirmwareCatalog devuelve una copia del catálogo verificado,
// para que ningún llamador pueda alterar la tabla en memoria y
// volver redistribuible lo que no lo es.
func WifiFirmwareCatalog() []WifiFamily {
	out := make([]WifiFamily, len(wifiCatalog))
	for i, f := range wifiCatalog {
		out[i] = f
		out[i].Buses = append([]string(nil), f.Buses...)
		out[i].VendorIDs = append([]string(nil), f.VendorIDs...)
		out[i].PathPrefixes = append([]string(nil), f.PathPrefixes...)
	}
	return out
}

func wifiFamilyByID(id string) (WifiFamily, bool) {
	for _, f := range wifiCatalog {
		if strings.EqualFold(f.ID, id) {
			return f, true
		}
	}
	return WifiFamily{}, false
}

// WifiFirmwareManifest es el manifiesto firmado de UN archivo de
// firmware para UN dispositivo exacto. Reusa Entry del diseño de
// controladores (licencia, fuente, huella, firma, clase) y añade
// la familia, el nombre de archivo y el archivo de licencia que
// debe viajar con él. La firma cubre todo, no solo Entry.
type WifiFirmwareManifest struct {
	FamilyID    string `json:"family_id"`
	FileName    string `json:"file_name"` // ruta relativa, p. ej. ath11k/QCA6390/hw2.0/amss.bin
	Version     string `json:"version"`
	LicenseFile string `json:"license_file"`
	Entry       Entry  `json:"entry"`
}

// CanonicalWifi es la forma firmada del manifiesto WiFi: JSON con
// todos los campos de seguridad, incluidos familia, archivo,
// licencia y huella. Cambiar cualquiera tras firmar rompe la
// firma Ed25519, igual que en el manifiesto v2 de controladores.
func (m WifiFirmwareManifest) CanonicalWifi() []byte {
	canon := struct {
		FamilyID    string `json:"family_id"`
		FileName    string `json:"file_name"`
		Version     string `json:"version"`
		LicenseFile string `json:"license_file"`
		Entry       []byte `json:"entry_canonical"`
	}{
		FamilyID:    strings.ToLower(m.FamilyID),
		FileName:    m.FileName,
		Version:     m.Version,
		LicenseFile: m.LicenseFile,
		Entry:       m.Entry.Canonical(),
	}
	// La firma del manifiesto WiFi no puede depender de la firma
	// que trae dentro: Entry.Canonical ya la excluye.
	b, _ := json.Marshal(canon)
	return b
}

func rechazoWifi(formato string, args ...any) error {
	return fmt.Errorf("No puedo usar este WiFi todavía: "+formato, args...)
}

func contieneFold(lista []string, valor string) bool {
	for _, v := range lista {
		if strings.EqualFold(v, valor) {
			return true
		}
	}
	return false
}

// nombreSeguro exige una ruta relativa limpia dentro de la carpeta
// de firmware: nada de rutas absolutas, ".." ni barras invertidas
// que saquen el archivo de su sitio al instalarlo.
func nombreSeguro(nombre string) bool {
	if nombre == "" || strings.Contains(nombre, "\\") || path.IsAbs(nombre) {
		return false
	}
	limpio := path.Clean(nombre)
	return limpio == nombre && limpio != "." &&
		!strings.HasPrefix(limpio, "../") && limpio != ".."
}

// PuertaRedistribucionWifi decide si Chase puede repartir este
// firmware (en la ISO, en un paquete o por descarga). Es la
// puerta que impide redistribuir firmware propietario: exige
// familia catalogada y redistribuible, licencia declarada idéntica
// a la verificada en la fuente y archivo de licencia nombrado.
// Un manifiesto que se declare redistribuible sin cumplir eso se
// rechaza igual, esté firmado o no.
func PuertaRedistribucionWifi(m WifiFirmwareManifest) (WifiFamily, error) {
	fam, ok := wifiFamilyByID(m.FamilyID)
	if !ok {
		return WifiFamily{}, rechazoWifi("esta tarjeta es de una familia que todavía no conozco (%q). No voy a inventar un archivo ni bajar uno parecido, porque podría dañar la tarjeta o ser ilegal repartirlo. Si me pasas el modelo exacto, lo reviso y lo agrego al catálogo con su licencia verificada.", m.FamilyID)
	}
	if !fam.Redistributable || fam.LicenseRef == "" {
		return fam, rechazoWifi("el fabricante de esta tarjeta (%s, familia %s) no dio permiso escrito para repartir su archivo de arranque, así que Chase no lo puede descargar ni meter en la ISO. %s", fam.Vendor, fam.DriverFamily, fam.ConditionsES)
	}
	if !m.Entry.FirmwareBlob || !m.Entry.Redistributable {
		return fam, rechazoWifi("el manifiesto de este archivo no lo declara como firmware repartible, así que lo trato como propietario y no lo reparto.")
	}
	if m.Entry.License != fam.LicenseRef {
		return fam, rechazoWifi("la licencia que declara el manifiesto (%q) no es la que verifiqué en la fuente para esta familia (%q). Sin esa coincidencia exacta no reparto el archivo, porque la licencia es el permiso legal para hacerlo.", m.Entry.License, fam.LicenseRef)
	}
	if m.LicenseFile != fam.LicenseFile {
		return fam, rechazoWifi("el archivo de licencia que debe viajar junto al firmware (%q) no es el verificado para esta familia (%q). Sin entregar la licencia junto al archivo, no lo reparto.", m.LicenseFile, fam.LicenseFile)
	}
	if mode, ok, _ := LicenseGate(m.Entry); !ok || mode != "firmware-blob" {
		return fam, rechazoWifi("este archivo no pasó la puerta general de licencias de Chase como firmware separado y sin modificar, así que no lo reparto.")
	}
	return fam, nil
}

// validarManifiestoWifi hace todas las comprobaciones que no
// necesitan el archivo descargado: hardware presente y básico,
// familia y licencia por la puerta de redistribución, dispositivo
// exacto, nombre seguro dentro de la familia y firma Ed25519 del
// manifiesto completo contra la clave confiable de Chase.
func validarManifiestoWifi(dev Device, m WifiFirmwareManifest, trusted ed25519.PublicKey) (WifiFamily, error) {
	if !strings.EqualFold(dev.Class, "wifi") || !BasicClass(dev.Class) {
		return WifiFamily{}, rechazoWifi("esto no es una tarjeta WiFi de las básicas que Chase carga por defecto (clase %q), así que no descargo firmware para ella.", dev.Class)
	}
	fam, err := PuertaRedistribucionWifi(m)
	if err != nil {
		return fam, err
	}
	if !contieneFold(fam.Buses, dev.Bus) || !contieneFold(fam.VendorIDs, dev.VendorID) {
		return fam, rechazoWifi("la tarjeta detectada (%s %s:%s) no coincide con la familia %s del manifiesto. No descargo un archivo pensado para otra tarjeta.", dev.Bus, dev.VendorID, dev.DeviceID, fam.ID)
	}
	e := m.Entry
	if !strings.EqualFold(e.Bus, dev.Bus) || !strings.EqualFold(e.VendorID, dev.VendorID) ||
		!strings.EqualFold(e.DeviceID, dev.DeviceID) || !strings.EqualFold(e.Class, "wifi") {
		return fam, rechazoWifi("el manifiesto firmado es para otra tarjeta (%s %s:%s, clase %q) y no para la que está en este equipo (%s %s:%s). Solo descargo el archivo de la tarjeta presente.", e.Bus, e.VendorID, e.DeviceID, e.Class, dev.Bus, dev.VendorID, dev.DeviceID)
	}
	if !nombreSeguro(m.FileName) {
		return fam, rechazoWifi("el nombre de archivo del manifiesto (%q) no es una ruta segura dentro de la carpeta de firmware, así que no lo descargo ni lo instalo.", m.FileName)
	}
	enFamilia := false
	for _, prefijo := range fam.PathPrefixes {
		if strings.HasPrefix(m.FileName, prefijo) {
			enFamilia = true
			break
		}
	}
	if !enFamilia {
		return fam, rechazoWifi("el archivo %q no pertenece a la familia %s según el catálogo verificado, así que no lo descargo.", m.FileName, fam.ID)
	}
	if len(trusted) != ed25519.PublicKeySize {
		return fam, rechazoWifi("no tengo la clave confiable de Chase para comprobar la firma, así que no descargo nada a ciegas.")
	}
	sig, err := base64.StdEncoding.DecodeString(e.SignatureB64)
	if err != nil || !ed25519.Verify(trusted, m.CanonicalWifi(), sig) {
		return fam, rechazoWifi("la firma de seguridad del manifiesto no coincide. Puede que alguien lo haya cambiado o que no venga de Chase, así que no descargo este archivo.")
	}
	return fam, nil
}

// WifiDownload es una descarga aprobada para un dispositivo
// presente. Todavía no es permiso de carga: al terminar de bajar
// hay que pasar VerificarYPlanificarWifi con los bytes recibidos.
type WifiDownload struct {
	Device   Device               `json:"device"`
	FamilyID string               `json:"family_id"`
	Manifest WifiFirmwareManifest `json:"manifest"`
	StepsES  []string             `json:"steps_es"`
}

// SeleccionarDescargasWifi elige, solo para el hardware presente,
// los manifiestos que pasan la puerta de redistribución y la firma.
// Un manifiesto para hardware ausente ni siquiera se considera: no
// se descarga el catálogo completo "por si acaso". Cada dispositivo
// presente sin manifiesto válido deja su rechazo en español en el
// error de su posición, sin tumbar a los demás.
func SeleccionarDescargasWifi(presentes []Device, manifiestos []WifiFirmwareManifest, trusted ed25519.PublicKey) ([]WifiDownload, []error) {
	descargas := make([]WifiDownload, len(presentes))
	errs := make([]error, len(presentes))
	for i, dev := range presentes {
		var ultimo error
		encontrado := false
		for _, m := range manifiestos {
			// Solo hardware presente: el manifiesto debe ser de
			// este dispositivo exacto antes de mirar nada más.
			if !strings.EqualFold(m.Entry.Bus, dev.Bus) ||
				!strings.EqualFold(m.Entry.VendorID, dev.VendorID) ||
				!strings.EqualFold(m.Entry.DeviceID, dev.DeviceID) {
				continue
			}
			encontrado = true
			fam, err := validarManifiestoWifi(dev, m, trusted)
			if err != nil {
				ultimo = err
				continue
			}
			descargas[i] = WifiDownload{
				Device: dev, FamilyID: fam.ID, Manifest: m,
				StepsES: []string{
					"tu tarjeta WiFi es de la familia " + fam.DriverFamily + " (" + fam.Vendor + ") y está presente en este equipo",
					"su archivo de arranque se puede repartir sin modificar según " + fam.LicenseFile + ", y esa licencia viaja junto al archivo",
					"descargo solo este archivo: " + m.FileName + " (versión " + m.Version + "), nada más del catálogo",
					"al terminar, compruebo su huella SHA-256 y la firma de Chase antes de cargarlo; si algo cambió en el camino, lo rechazo",
				},
			}
			ultimo = nil
			break
		}
		if descargas[i].FamilyID == "" {
			if !encontrado {
				ultimo = rechazoWifi("no tengo catalogado un archivo firmado para tu tarjeta WiFi (%s %s:%s). No voy a inventar uno ni bajar uno parecido. Puedo seguir por cable o con otra tarjeta mientras reviso este modelo.", dev.Bus, dev.VendorID, dev.DeviceID)
			}
			errs[i] = ultimo
		}
	}
	return descargas, errs
}

// VerificarYPlanificarWifi es la carga segura después de descargar:
// revalida manifiesto, licencia y firma, y exige que la huella
// SHA-256 de los bytes recibidos sea exactamente la firmada. Solo
// entonces devuelve el plan de carga como blob separado y sin
// modificar, con la licencia entregada junto al archivo.
func VerificarYPlanificarWifi(dev Device, m WifiFirmwareManifest, artifact []byte, trusted ed25519.PublicKey) (Plan, error) {
	fam, err := validarManifiestoWifi(dev, m, trusted)
	if err != nil {
		return Plan{}, err
	}
	if len(artifact) == 0 {
		return Plan{}, rechazoWifi("el archivo descargado llegó vacío, así que no lo cargo. Revisa la conexión y lo intentamos de nuevo.")
	}
	sum := sha256.Sum256(artifact)
	if hex.EncodeToString(sum[:]) != strings.ToLower(m.Entry.ArtifactSHA256) {
		return Plan{}, rechazoWifi("el archivo que llegó no es el mismo que firmó Chase: su huella de seguridad cambió. Puede haberse dañado en la descarga o alguien lo cambió, así que no lo cargo.")
	}
	return Plan{
		Device: dev, EntryID: m.Entry.ID, Mode: "firmware-blob",
		Steps: []string{
			"tarjeta WiFi presente y familia verificada: " + fam.DriverFamily + " (" + fam.Vendor + ")",
			"licencia verificada en la fuente: " + fam.LicenseFile + " permite repartir el archivo sin modificar; la licencia se entrega junto al archivo",
			"firma Ed25519 del manifiesto y huella SHA-256 del archivo comprobadas contra la clave confiable de Chase",
			"cargar " + m.FileName + " como archivo separado y sin tocar un byte, nunca enlazado dentro del kernel",
			"guardar en caché firmada junto a su licencia; al retirar la tarjeta, descargar de memoria",
			"si la tarjeta no responde, revertir a la foto previa y explicarlo en simple, sin reintentar a ciegas",
		},
	}, nil
}

// ValidarPaqueteWifi es la puerta de empaquetado: ningún firmware
// propietario o desconocido entra en una ISO, un paquete o un
// espejo de Chase. Devuelve el primer rechazo en español sencillo.
func ValidarPaqueteWifi(manifiestos []WifiFirmwareManifest) error {
	for _, m := range manifiestos {
		if _, err := PuertaRedistribucionWifi(m); err != nil {
			return err
		}
		if !nombreSeguro(m.FileName) {
			return rechazoWifi("el archivo %q no tiene un nombre seguro para empaquetarlo, así que el paquete no sale.", m.FileName)
		}
	}
	return nil
}
