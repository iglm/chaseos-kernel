# Cosecha de la misión unificada Gemini — ChaseOS (M-397, 2026-12-23)

Documento de segunda opinión verificado contra la cola viva y el estado real.
La misión completa de Gemini (`Mision_Chaseos_Unificado.md`, entregada por
Lucas el 2026-12-23 21:22 Bogotá) es dato por verificar, no orden automática.
Esto es lo que se cosecha, lo que ya estaba hecho o en curso, y lo que se
descarta, con la filosofía de la casa intacta: kernel solo básico
(WiFi, discos, pantalla, teclado, micrófono y audio, sin impresora),
lo pesado lo hace Chase por API o modelo local, controladores bajo demanda,
precarga empresarial solo pagada.

## Ya hecho o en curso (no duplicar)

- ChaseOS Debian: M-391 ISO v0.58-debian con Chase 0.58 (desfase cerrado)
  y M-392 hallazgos de auditoría implementados.
- Chase: M-393 en curso (symlink en agentico, wasm, buffer, CI Go).
- Kernel/controladores: M-394 en curso (ABI sysv64, IDT/TSS/IST, PIC mask,
  mapa de memoria, firma canónica completa, atómicos) y M-395 etapa 7
  calibración APIC contra RTC. El código de etapa 7 de Gemini (PIC, TSS/IST1,
  paginación propia 4 GiB + GOP >4 GiB, calibración PIT) se cosecha como
  referencia de diseño para esas misiones, no se pega sin compilar ni probar:
  Gemini declaró que no tenía rustc ni QEMU en su entorno.
- Delta segunda auditoría (webui Origin, entorno del motor local, Bearer,
  clave WiFi en argv, innerHTML, autostart duplicado): M-396 bloqueada
  esperando aprobación expresa de Lucas para procesar esos clones.

## Delta nuevo cosechado de la misión unificada

### Ruta por etapas hasta USB instalable en un HP común

Ninguna etapa se cierra sin marcadores automáticos en QEMU y, desde la
etapa 9, sin prueba en hardware físico real.

1. Etapa 7: hardening Ring 0, paginación propia x86-64 (identidad 4 GiB,
   MMIO PCD|PWT, framebuffer GOP por encima de 4 GiB) y calibración APIC.
   Marcadores: PIC_MASK, TSS, PAGING, APIC_CALIBRATED.
2. Etapa 8: frame allocator con mapa UEFI completo, heap propio y
   planificador preemptivo sobre tick calibrado, tarea idle con hlt.
   Nunca spinlock sin cli en Ring 0.
3. Etapa 9: PCIe completo, disco virtio-blk y luego NVMe/AHCI, GPT+FAT32
   y persistencia estilo Puppy. Documentar modo RST/VMD de HP.
4. Etapa 10: red virtio-net/e1000e/r8169 con smoltcp (0BSD); WiFi solo
   2-3 familias concretas con referencia ISC/BSD (OpenBSD iwx/iwm) y
   firmware redistribuible con su licencia exacta. Cero código GPL de Linux.
5. Etapa 11: USB xHCI + HID boot protocol (teclado y ratón).
6. Etapa 12: audio y micrófono por USB Audio o Intel HDA clásico;
   SOF/DSP después. Sin impresora.
7. Etapa 13: Ring 3, syscalls mínimas y Chase como init. Honestidad:
   Go completo exige capa tipo Linux ABI (clone/futex/epoll/mmap); antes,
   init ligero Rust/TinyGo hablando NDJSON por IPC con Chase.
8. Etapa 14: imagen USB GPT/ESP instalable, Secure Boot documentado
   (desactivar en F10 o shim/MOK), instalador con confirmación y rollback A/B.

### Catálogo firmado de controladores bajo demanda

- Manifiesto `chase-driver-manifest/v1` en JSON canónico (sin delimitador
  frágil), firmado Ed25519 con `key_id`, clave activa más respaldo offline
  y lista de revocación firmada. La firma cubre también `redistributable`
  y `firmware_blob`.
- Clases básicas: network, storage, display, input, audio (con micrófono).
  Printer fuera, alineado con la filosofía de Lucas.
- Licencias: MIT/Apache/BSD/ISC/0BSD en Ring 3 o kernel con crédito;
  MPL solo módulo separado; GPL nunca en el kernel MIT, ni transpilado;
  firmware privativo solo si redistribuible con su `LICENCE.*` exacta,
  si no, URL oficial y huella para descarga directa de la persona.
- Transformación segura: generación clean-room desde especificación de
  registros revisada, compilada y probada en CI y firmada antes de publicar;
  Ring 3 con capacidades e IOMMU para DMA; Wasm para lógica sin DMA.
  Nada de generar drivers en caliente con un LLM hacia Ring 0.
- Reversión atómica A/B: ranura buena y candidata, contador de arranques,
  prueba de salud, cuarentena automática de la versión que falla.
- Negocio: gratis bajo demanda para personas; precarga empresarial solo
  pagada con certificado por cliente, imágenes reproducibles y SBOM.
  Hoy se vende sobre ChaseOS Debian, que ya cubre hardware real; el kernel
  propio es I+D por etapas verificadas.

### Regalos cosechados

- Estándar único de confianza: unificar Ed25519+SHA-256 de plásmidos Wasm,
  catálogo de controladores y actualizador de Chase.
- Usar wazero dentro de agentico para cálculo en sandbox en vez de
  ejecutar Go sin protección.
- Partir ChaseOS Debian en Lite (sin compiladores ni impresión) y Dev.
- Protocolo `chase serve --ipc` NDJSON local como contrato futuro con el
  espacio de usuario del kernel.
- Página pública de seguridad y hardware alimentada por diagnóstico real.

### Qué NO hacer

- No activar interrupciones en HP real sin etapa 7 completa y probada.
- No transpilar drivers GPL ni generarlos en caliente hacia Ring 0.
- No portar Chase Go completo al kernel antes de paginación, disco, red
  y capa de syscalls seria.
- No prometer WiFi/audio universal en el kernel; Debian cubre hardware real.
- No vender precarga sobre el kernel hoy; se vende sobre Debian verificado.

## Límites honestos

El kernel propio sigue sin disco, red ni WiFi; ChaseOS Debian v0.58-debian
es el producto usable hoy y falta la prueba de Lucas en su HP. El código de
etapa 7 de Gemini no se integró en esta misión porque M-394/M-395 ya lo
están implementando y probando en su carril; integrarlo dos veces pisaría
ese trabajo. Esta cosecha deja la ruta y el diseño documentados en GitHub
para que no se pierdan las ideas.
