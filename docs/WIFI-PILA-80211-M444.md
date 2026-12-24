# Pila 802.11 común de ChaseOS (M-444 carril 1)

Autor: Lucas Mateo Tabares Franco · Escrito el 2026-12-24 desde el
carril 1 de M-444, sobre la etapa 12u integrada (58/58 marcadores).

## Qué se construyó y qué no

Se construyó la **pila 802.11 común**: la parte del WiFi que no
depende del chipset, en Rust `no_std`, cero crates, sin copiar
código de ningún driver. Vive en `kernel-rust/src/wifi80211.rs`
(un solo módulo, sin asignación dinámica, buffers fijos) y se
prueba de dos maneras reproducibles: `cargo test` en
`pruebas/wifi80211-host/` (10 pruebas, incluye el mismo archivo
del kernel, no una copia) y el comando `wifi` en QEMU, que corre
la autoprueba determinista con un AP simulado en memoria y solo
declara `CHASEOS_RUST_WIFI80211_OK` si todas las verificaciones
pasan.

No se construyó ningún driver de chipset. Sin ath9k, mt7921 u
otro debajo, **todavía no hay WiFi real en el kernel propio** y
ChaseOS Debian sigue siendo el usable. Ejemplo de finca: esto es
el reglamento y el mayordomo que sabe saludar, negociar y cerrar
con llave; todavía falta el caballo (el chipset) que lleve los
mensajes por el aire.

## Piezas

- **Tramas de gestión**: parseo y construcción de beacon, probe
  request/response, autenticación (sistema abierto y envoltorio
  SAE), asociación/reasociación, desautenticación y
  desasociación. Elementos de información validados: un IE
  truncado es error, nunca un parseo a medias.
- **RSN y seguridad**: parseo del IE RSN (ciphers, AKMs,
  capacidades PMF) y clasificación honesta: abierta, privada sin
  RSN (WEP/WPA1), WPA2-PSK, WPA2 empresa, WPA3-SAE, transición
  WPA2/WPA3 y OWE.
- **Escaneo**: máquina de estados pasiva/activa sobre lista de
  canales que declara el driver, con dwell por ticks, tabla BSS
  acotada a 32 redes, deduplicación por BSSID+SSID quedándose
  con el mejor RSSI, expiración y elección de la mejor red.
- **Estación**: máquina de estados completa
  escanear → autenticar → asociar → apretón de 4 vías →
  conectada, con reintentos y timeouts por ticks. Decisiones de
  seguridad deliberadas: si hay frase y la red es abierta, se
  niega a bajar de seguridad en silencio; si la red es WPA3-SAE
  puro, se niega declarando que SAE no está implementado; en
  transición entra por WPA2-PSK.
- **Criptografía propia verificada contra vectores públicos**:
  SHA-1 y SHA-256 (FIPS 180), HMAC (RFC 2202/4231), PBKDF2 con
  4096 iteraciones (PMK, vector password/IEEE), PRF-384 (PTK,
  contrastada con implementación independiente), AES-128
  (FIPS 197, S-box generada en compilación, no copiada), AES key
  wrap (RFC 3394, para la GTK), CCM/CCMP para datos con
  detección de manipulación, y KDF-Hash-256 como cimiento WPA3.
  MIC y unwrap se comparan en tiempo constante; la frase se
  borra de memoria tras derivar la PMK.
- **Apretón de 4 vías WPA2-PSK completo**, lado estación
  (`Suplicante`) y lado AP (`Autenticador`, para el AP simulado
  y un futuro modo AP): mensajes 1–4, verificación de MIC y de
  replay, GTK desenvuelta con la KEK, IE RSN comprobado en
  mensajes 2 y 3, TK/GTK coincidiendo en ambos lados en la
  prueba de bucle cerrado.

## Contrato con los drivers de los otros carriles

La pila nunca toca hardware ni lee relojes. El driver:

1. Entrega tramas crudas recibidas con canal y RSSI:
   `estacion.recibir(trama, canal, rssi, ticks)`.
2. Ejecuta las acciones devueltas: `CambiarCanal(c)` (sintoniza
   y avisa `canal_listo(ticks)`), `EnviarTrama` (transmite
   `estacion.tx()` tal cual), `Conectada`/`Fallida`.
3. Llama `estacion.tick(ticks)` periódicamente para dwell,
   timeouts y reintentos.
4. Entrega el SNonce desde la entropía del núcleo (carril RNG);
   la pila no inventa aleatoriedad.
5. Al conectar, toma `estacion.tk()` y `estacion.gtk()` y cifra
   datos con `ccmp_cifrar`/`ccmp_descifrar`, llevando su propio
   contador PN por clave y rechazando PN repetidos o menores
   (anti-replay) antes de aceptar el plano.

Para un driver **SoftMAC** (ath9k), la pila se usa entera: el
chipset solo transmite/recibe tramas y sintoniza canales. Para
un driver **FullMAC** (mt7921, ath10k, Intel), el firmware hace
escaneo/asociación por comandos propios; de esta pila se reusan
sobre todo el parseo BSS/RSN, la clasificación de seguridad y la
criptografía (PMK/PTK/CCMP) cuando el firmware delega claves.

## WPA3: diseño y viabilidad, con lo que falta declarado

WPA3-Personal es SAE (Dragonfly) en vez de PSK. Estado real hoy:

- **Hecho**: detección y clasificación SAE/transición, PMF
  capaz/requerido desde RSN, construcción del IE RSN WPA3 con
  PMF requerido, envoltorio y validación de forma del commit
  SAE (grupo 19), SHA-256/HMAC-SHA-256/KDF-Hash-256 verificados.
- **Falta, y es el trabajo duro**: aritmética de curva P-256
  (campo, punto, multiplicación escalar en tiempo constante),
  hash-to-element (H2E, RFC 9380 perfil de 802.11) o
  hunting-and-pecking, derivación de PWE, commit/confirm con
  sus KCK/PMK, y después GCMP-128 y BIP-CMAC para PMF. Es
  criptografía estándar y documentada, pero un error sutil ahí
  no se ve: se prueba contra los vectores de RFC 7664 y de la
  especificación 802.11 antes de declarar nada, con revisión de
  un carril distinto del productor.
- **Mientras tanto**: la estación se niega ante SAE puro con
  `MotivoFallo::SaeNoImplementado`. Fingir WPA3 sería peor que
  no tenerlo: una red que cree estar protegida y no lo está es
  una trampa, no una función.

Orden sugerido cuando haya manos: P-256 con vectores →
hash-to-element → commit/confirm contra vectores → PMF con
BIP-CMAC → GCMP. Cada paso con su prueba antes del siguiente.

## Límites honestos

- Criptografía propia **no auditada**: AES con tablas tiene
  riesgo de canal lateral por caché; SHA/HMAC/PBKDF2 son
  directos. Antes de uso serio con claves reales conviene
  revisión externa o AES por bits (bitslice) / instrucciones
  AES-NI cuando el chipset y la CPU lo permitan.
- Sin agregación A-MPDU/A-MSDU, sin WMM/QoS (el AAD de CCMP es
  el perfil sin QoS, declarado en el código), sin control de
  tasa, sin roaming 802.11r/k/v, sin 802.11ax/be (HE/EHT).
- Sin dominio regulatorio: los canales permitidos y potencias
  los declara el driver según el país; la lista 1–13 de 2.4 GHz
  es solo un defecto útil, no una afirmación legal.
- Escaneo y asociación suponen un driver que sintoniza y
  transmite tramas de gestión crudas; algunos FullMAC no lo
  permiten y usarán su propio camino (ver contrato arriba).
- El binario EFI crece unos 30 KB con la pila y su autoprueba
  (514.560 → 544.768 bytes en esta rama): dentro de la ley de
  ligereza, pero se declara.

## Cómo probar

```sh
cd pruebas/wifi80211-host && cargo test   # 10 pruebas de host
sh scripts/probar-qemu.sh                # suite completa, comando wifi incluido
```

En la terminal del kernel, `wifi` imprime el conteo de
verificaciones y el marcador solo si la autoprueba cierra
completa: vectores, beacon/probe, escaneo activo, autenticación,
asociación, apretón WPA2 con TK/GTK coincidentes, CCMP con
manipulación detectada, red abierta y negativa a bajar de
seguridad.
