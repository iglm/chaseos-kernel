#!/bin/sh
# Suite de regresion QEMU de ChaseOS (M-442, carril 10).
#
# Por que existe: scripts/probar-qemu.sh ya exige una lista manual
# larga de textos, pero esa lista puede quedarse atras cuando una
# etapa nueva anade un marcador CHASEOS_RUST_*_OK al kernel y nadie
# lo agrega a la prueba. Esta suite deriva los marcadores del
# propio codigo fuente (kernel-rust/src/main.rs), de modo que todo
# marcador *_OK que el kernel pueda emitir queda exigido en el
# registro de la corrida, y falla (salida 1) si falta cualquiera.
# Tambien exige la AUSENCIA de los marcadores negativos que el
# kernel emite al fallar (CHASEOS_RUST_BOOT_FAIL, CHASEOS_RUST_PANIC)
# y detecta deriva: si probar-qemu.sh no menciona un marcador que
# existe en el fuente, la suite falla antes de arrancar QEMU.
#
# Uso:
#   sh scripts/regresion-qemu.sh [--log RUTA]
#       Corrida completa: ejecuta probar-qemu.sh, guarda su salida
#       en RUTA (o en un temporal si no se da) y verifica todos
#       los marcadores sobre ese registro.
#   sh scripts/regresion-qemu.sh --solo-verificar-log REGISTRO
#       Solo verifica un registro ya producido (evidencia vieja o
#       artefacto de CI); no compila ni arranca QEMU.
#   sh scripts/regresion-qemu.sh --listar
#       Lista los marcadores derivados del fuente y la deriva
#       frente a probar-qemu.sh, sin correr nada.
#
# Variables:
#   CHASEOS_QEMU_TIMEOUT  segundos maximos de la corrida completa
#                         (defecto 900; requiere el comando timeout,
#                         si no existe se corre sin limite externo).
set -u
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
FUENTE="$ROOT/kernel-rust/src/main.rs"
PRUEBA="$ROOT/scripts/probar-qemu.sh"

[ -f "$FUENTE" ] || { echo "FALLO: no existe $FUENTE" >&2; exit 1; }
[ -f "$PRUEBA" ] || { echo "FALLO: no existe $PRUEBA" >&2; exit 1; }

# Marcadores de exito: todo CHASEOS_RUST_*_OK presente en el fuente.
MARCADORES=$(grep -oE 'CHASEOS_RUST_[A-Z0-9_]+_OK' "$FUENTE" | sort -u)
# Exentos de QEMU (M-444): marcadores que solo puede emitir
# hardware real que QEMU no emula. CHASEOS_RUST_ATH9K_DETECT_OK
# exige una tarjeta Atheros ath9k fisica con calibracion minima
# sana; en QEMU lo honesto es su ausencia junto al texto "wifi
# ath9k escuela: no encontrada en PCI", que probar-qemu.sh si
# exige. Exento no es ignorado: se lista aparte en cada corrida
# y si algun dia aparece en el registro, tambien se reporta.
EXENTOS_QEMU="CHASEOS_RUST_ATH9K_DETECT_OK"
es_exento() {
  case " $EXENTOS_QEMU " in *" $1 "*) return 0 ;; *) return 1 ;; esac
}
# Marcadores negativos: el kernel los emite solo al fallar.
NEGATIVOS=$(grep -oE 'CHASEOS_RUST_(BOOT_FAIL|PANIC)' "$FUENTE" | sort -u)
TOTAL=$(printf '%s\n' "$MARCADORES" | grep -c .)
[ "$TOTAL" -gt 0 ] || { echo "FALLO: ningun marcador *_OK en $FUENTE" >&2; exit 1; }

# Deriva: marcadores del fuente que probar-qemu.sh no menciona.
# Si aparece uno, la prueba manual quedo atras de una etapa nueva.
deriva() {
  for m in $MARCADORES; do
    es_exento "$m" && continue
    grep -q "$m" "$PRUEBA" || printf '%s\n' "$m"
  done
}

verificar_registro() {
  registro=$1
  [ -f "$registro" ] || { echo "FALLO: no existe el registro $registro" >&2; return 1; }
  presentes=0
  faltantes=""
  for m in $MARCADORES; do
    if es_exento "$m"; then
      if grep -q "$m" "$registro"; then
        echo "  OK    $m (exento QEMU, presente: hardware real)"
        presentes=$((presentes + 1))
      else
        echo "  EXENTO $m (solo hardware real; QEMU no lo emula)"
      fi
    elif grep -q "$m" "$registro"; then
      presentes=$((presentes + 1))
      echo "  OK    $m"
    else
      faltantes="$faltantes $m"
      echo "  FALTA $m"
    fi
  done
  echo "marcadores de exito: $presentes de $TOTAL presentes en $registro"
  fallo=0
  if [ -n "$faltantes" ]; then
    echo "FALLO: faltan marcadores:$faltantes" >&2
    fallo=1
  fi
  for m in $NEGATIVOS; do
    if grep -q "$m" "$registro"; then
      echo "FALLO: marcador negativo presente en el registro: $m" >&2
      fallo=1
    else
      echo "  ausente (bien) $m"
    fi
  done
  if grep -q 'PRUEBA QEMU OK' "$registro"; then
    echo "  OK    PRUEBA QEMU OK (cierre de probar-qemu.sh)"
  else
    echo "FALLO: el registro no trae el cierre 'PRUEBA QEMU OK'" >&2
    fallo=1
  fi
  return $fallo
}

MODO=corrida
REGISTRO=""
LOG=""
while [ $# -gt 0 ]; do
  case "$1" in
    --listar) MODO=listar ;;
    --solo-verificar-log)
      MODO=solo
      [ $# -ge 2 ] || { echo "uso: --solo-verificar-log REGISTRO" >&2; exit 2; }
      REGISTRO=$2; shift ;;
    --log)
      [ $# -ge 2 ] || { echo "uso: --log RUTA" >&2; exit 2; }
      LOG=$2; shift ;;
    -h|--help)
      sed -n '2,30p' "$0"; exit 0 ;;
    *) echo "opcion desconocida: $1" >&2; exit 2 ;;
  esac
  shift
done

echo "suite de regresion QEMU: $TOTAL marcadores *_OK derivados de kernel-rust/src/main.rs"
DERIVA=$(deriva)
if [ -n "$DERIVA" ]; then
  echo "FALLO: deriva, probar-qemu.sh no menciona estos marcadores del fuente:" >&2
  printf '%s\n' "$DERIVA" >&2
  echo "agregalos a la lista de esperados de probar-qemu.sh (y al comando que los emite, si aplica)" >&2
  exit 1
fi
echo "sin deriva: probar-qemu.sh menciona los marcadores no exentos (exentos QEMU: $EXENTOS_QEMU)"

case "$MODO" in
  listar)
    printf '%s\n' "$MARCADORES"
    echo "negativos exigidos ausentes:"
    printf '%s\n' "$NEGATIVOS"
    exit 0 ;;
  solo)
    verificar_registro "$REGISTRO" || exit 1
    echo "REGRESION QEMU OK (solo verificacion de registro): marcadores exigibles presentes, exentos QEMU declarados: $EXENTOS_QEMU"
    exit 0 ;;
esac

# Corrida completa.
if [ -z "$LOG" ]; then
  LOG=$(mktemp "${TMPDIR:-/tmp}/chaseos-regresion-qemu.XXXXXX.log")
else
  mkdir -p "$(dirname -- "$LOG")"
fi
# Puertos libres propios: sin esto, corridas en paralelo en la
# misma maquina se pisan los servidores locales TCP/DNS de la
# prueba (medido en M-442 con varios carriles QEMU a la vez).
# Si el entorno ya fijo puertos, se respetan.
puerto_libre() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()'
}
: "${CHASEOS_PUERTO_TCP:=$(puerto_libre)}"
: "${CHASEOS_PUERTO_DNS:=$(puerto_libre)}"
# 450 vueltas de 0,2 s = 90 s para que OVMF llegue a la terminal
# aun con la maquina cargada; el defecto historico de 30 s dio
# falsos fallos bajo corridas paralelas.
: "${CHASEOS_ESPERA_TERMINAL:=450}"
# 900 vueltas de 0,2 s = 180 s maximo por comando esperando su
# prompt; la sincronizacion es por prompt, no por pausa fija.
: "${CHASEOS_ESPERA_CMD:=900}"
export CHASEOS_PUERTO_TCP CHASEOS_PUERTO_DNS CHASEOS_ESPERA_TERMINAL
export CHASEOS_ESPERA_CMD
echo "puertos locales de la corrida: tcp=$CHASEOS_PUERTO_TCP dns=$CHASEOS_PUERTO_DNS espera_terminal=$CHASEOS_ESPERA_TERMINAL"
echo "corriendo sh scripts/probar-qemu.sh (registro: $LOG)"
LIMITE=${CHASEOS_QEMU_TIMEOUT:-900}
set +e
if command -v timeout >/dev/null 2>&1; then
  timeout -k 10 "$LIMITE" sh "$PRUEBA" >"$LOG" 2>&1
else
  echo "aviso: sin comando timeout, corrida sin limite externo" >&2
  sh "$PRUEBA" >"$LOG" 2>&1
fi
CODIGO_PRUEBA=$?
tail -n 5 "$LOG"
if [ "$CODIGO_PRUEBA" -ne 0 ]; then
  echo "FALLO: probar-qemu.sh salio con codigo $CODIGO_PRUEBA (registro completo en $LOG)" >&2
fi
# Aunque la prueba falle, se verifican los marcadores para decir
# exactamente cuales faltaron, no solo que algo fallo.
verificar_registro "$LOG"
CODIGO_MARCADORES=$?
if [ "$CODIGO_PRUEBA" -ne 0 ] || [ "$CODIGO_MARCADORES" -ne 0 ]; then
  echo "REGRESION QEMU FALLO: ver $LOG" >&2
  exit 1
fi
echo "REGRESION QEMU OK: marcadores exigibles presentes, exentos QEMU declarados: $EXENTOS_QEMU, sin negativos, cierre presente (registro: $LOG)"
