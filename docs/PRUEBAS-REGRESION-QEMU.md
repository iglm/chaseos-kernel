# Pruebas: suite de regresión QEMU (M-442 carril 10)

La puerta de regresión del kernel es `scripts/regresion-qemu.sh`.
Existe porque la lista manual de textos esperados de
`scripts/probar-qemu.sh` puede quedarse atrás cuando una etapa
nueva añade un marcador `CHASEOS_RUST_*_OK` al kernel: la suite
deriva los marcadores del propio `kernel-rust/src/main.rs`, así
que todo marcador de éxito que el kernel pueda emitir queda
exigido en el registro de la corrida, y la suite sale con código
1 si falta cualquiera. También exige la ausencia de los
marcadores negativos `CHASEOS_RUST_BOOT_FAIL` y
`CHASEOS_RUST_PANIC`, detecta deriva si `probar-qemu.sh` no
menciona un marcador que existe en el fuente, y exige el cierre
`PRUEBA QEMU OK` de la prueba completa.

## Uso

```sh
# Corrida completa: compila, arranca QEMU/OVMF, teclea los
# comandos reales y verifica todos los marcadores.
sh scripts/regresion-qemu.sh --log regresion-qemu.log

# Solo verificar un registro ya producido (evidencia o CI).
sh scripts/regresion-qemu.sh --solo-verificar-log evidencia/prueba-qemu-etapa12t-2026-12-24.log

# Listar los marcadores derivados y la deriva, sin correr nada.
sh scripts/regresion-qemu.sh --listar
```

## Endurecimiento medido en M-442

Corriendo varios carriles QEMU en la misma máquina aparecieron
tres fallos de temporización que no eran del kernel, y la suite
los corrige de raíz:

1. **Puertos locales fijos** (18080 y 19001): dos corridas en
   paralelo se pisaban los servidores locales TCP y DNS de la
   prueba. Ahora `probar-qemu.sh` acepta `CHASEOS_PUERTO_TCP` y
   `CHASEOS_PUERTO_DNS`, y la suite elige puertos libres por
   corrida si el entorno no los fijó.
2. **Pausas fijas entre comandos** (1 s, 4 s en `calibrar`): con
   la máquina cargada el huésped no alcanzaba a responder, los
   comandos se perdían en el FIFO y una corrida llegó a dar
   10 de 44 marcadores con el kernel sano. Ahora la prueba
   espera el siguiente prompt real `chase> ` tras cada comando,
   con límite `CHASEOS_ESPERA_CMD` (vueltas de 0,2 s; defecto
   300 en la prueba, 900 desde la suite). La corrida normal
   además termina antes, porque ya no duerme de más.
3. **Verificación con el registro a medio vaciar**: al matar
   QEMU se espera a que el `cat` del FIFO serial termine de
   escribir el registro antes de verificar marcadores.

La espera de la terminal también es parametrizable
(`CHASEOS_ESPERA_TERMINAL`, defecto histórico 150 vueltas de
0,2 s; la suite usa 450) y la suite limita la corrida completa
con `CHASEOS_QEMU_TIMEOUT` (defecto 900 s, si existe el comando
`timeout`).

## Límites honestos

- La segunda medición de calibración del APIC (meta 1000
  ticks/s, rango aceptado 900 a 1100) sigue siendo sensible a la
  carga del anfitrión: con seis QEMU en paralelo se midieron 532
  y 536 ticks/s con los 44 marcadores presentes, y en dos
  corridas el marcador TCP faltó porque la ventana de sondeo del
  kernel venció antes de que llegara el segmento de datos. En
  CI, sin esa carga, el rango estricto es correcto y es el
  defecto; solo en una máquina saturada y de forma declarada se
  puede ensanchar con `CHASEOS_TICKS_MIN`/`CHASEOS_TICKS_MAX`,
  nunca en CI.
- Los marcadores se buscan como subcadena en el registro, igual
  que la lista manual histórica. Un marcador que sea prefijo de
  otro podría dar un falso presente; hoy ninguno lo es entre los
  44 de la etapa 12t.
- La suite verifica presencia de marcadores, no su orden ni sus
  valores numéricos, salvo las comprobaciones que ya trae
  `probar-qemu.sh` (calibración, petición HTTP recibida,
  consulta DNS recibida).

## CI

`.github/workflows/ci.yml` corre esta suite como puerta QEMU,
con límite de 20 minutos por trabajo, cancelación de corridas
superadas de la misma rama, el registro guardado como artefacto
cuando algo falla y una autoprueba negativa previa: la suite
debe rechazar un registro truncado de la evidencia de la etapa
12t, para cazar el día en que la puerta deje de poder fallar.
Pendiente anotado en el propio flujo: fijar acciones por SHA
completo y acordar un `rust-toolchain.toml` para
reproducibilidad exacta.
