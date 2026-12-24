# Primera instalación de ChaseOS — guía en español simple

Hay dos caminos y no se confunden: el **producto usable hoy** es ChaseOS sobre Debian, y el **kernel propio** es el prototipo revolucionario que crece por etapas. La primera instalación real se hace con Debian; el kernel se prueba en máquina virtual o USB experimental sin tocar el disco.

## Camino A: ChaseOS Debian (primera instalación real)

1. Descarga la ISO de escritorio desde la publicación oficial: https://github.com/iglm/chase-os/releases/tag/v0.54-debian
2. Graba la ISO en una USB de 16 GB con Rufus: esquema MBR, destino BIOS o UEFI, sistema FAT32. La USB se borra completa, así que copia antes lo importante.
3. Reinicia el computador y entra a la configuración con F10 (en HP). En Opciones de arranque, pon **Arranque seguro** en **Desactivado**, guarda con F10 y acepta.
4. Al reiniciar, entra con F9 al menú de arranque y elige la unidad flash USB.
5. Debe cargar el escritorio gráfico en español, con teclado latinoamericano por defecto. El asistente gráfico pide primero la red y la clave del WiFi, y después sugiere modelo local según el equipo, descargar desde Hugging Face u otra fuente que indiques, o pegar tu propia API. Nada viene precargado: ni modelo ni LibreOffice.
6. Prueba en vivo sin instalar: navegador liviano, archivos, WiFi y Chase Desktop. Si todo funciona, el instalador gráfico permite dejarlo fijo en el disco desde la misma USB.
7. Requisitos honestos: 1 GB de RAM mínimo real, 2 GB recomendado, 4 GB cómodo si descargas un modelo local pequeño; USB de 8 GB mínimo y 16 GB ideal; instalación en disco de 15 a 25 GB sin contar el modelo.

## Camino B: kernel propio (prototipo, sin instalar en disco)

1. El kernel en Rust pesa unos 14 KB, arranca por UEFI sin Linux ni Windows debajo y llega a la terminal de Chase.
2. Se prueba en QEMU con la evidencia automática del repositorio https://github.com/iglm/chaseos-kernel y, cuando pase su verificación visual, en USB experimental con arranque seguro desactivado igual que el camino A.
3. Límites declarados: todavía sin disco, red, WiFi ni procesos de usuario. No se anuncia como sistema completo hasta que cada etapa pase su prueba en destino.

## Si algo falla

Manda una foto de la pantalla con el error exacto. Con eso se sabe si es arranque seguro, modo BIOS/UEFI, la USB o la propia ISO, y se corrige sobre evidencia, sin adivinar.
