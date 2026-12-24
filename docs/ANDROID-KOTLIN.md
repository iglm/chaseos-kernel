# ChaseOS en Android: Kotlin, Go y Rust

Pregunta de Lucas (2026-12-23): evaluar el lenguaje de Android,
Kotlin, meter ChaseOS en Android y que funcione; investigar si
existe algo nunca hecho.

## Lo que ya existe (GitHub, 2026-12-23)

- Launchers Kotlin libres y livianos: vulcan-launcher (0,7 MB,
  MIT), folio (MIT), once-home (GPL-3.0). Un launcher no es un SO.
- Agentes sobre Android: flowork-os/agent-android (Rust, GPL-3.0,
  launcher agente), cheip-os (Rust sobre postmarketOS, GPL-3.0,
  reciclar teléfonos viejos), thir (Linux + userland Rust, MIT).
- Rutas de sistema: AOSP/LineageOS (Apache-2.0/GPL), GSI Treble,
  postmarketOS (Linux mainline en teléfonos). Android ya usa Rust
  en su plataforma y Kotlin es su lenguaje oficial de apps.

## Lo nunca hecho, dicho con cuidado

No se encontró un sistema agente-primero para teléfonos humildes
en español latinoamericano, sin cuenta obligatoria, con modelo
local sugerido según el equipo o API propia, memoria editable,
funcionando sin internet y con Chase como init/launcher. Eso es
el hueco de ChaseOS Android; no es «nadie hizo un SO», es «nadie
hizo este producto para esta gente».

## Ruta realista por capas

1. **App/launcher Kotlin + núcleo Go** (gomobile o binario Go
   arm64): funciona en cualquier Android sin root, Chase como
   pantalla principal, voz, archivos, modelo local/API. Esto se
   puede hacer ya y es lo que la persona toca.
2. **GSI/LineageOS con Chase preinstalado** en equipos con
   bootloader desbloqueable: más sistema, más fricción, drivers
   del fabricante mandan.
3. **postmarketOS + Chase** en teléfonos soportados: Linux real,
   sin apps Android; nicho.
4. Kernel propio en teléfono: no al principio; bootloader cerrado
   y drivers privativos lo hacen inviable como producto.

Kotlin para la interfaz Android, Go para Chase, Rust para piezas
nativas y el kernel de PC. Cada lenguaje en su capa, como en el
diseño híbrido.
