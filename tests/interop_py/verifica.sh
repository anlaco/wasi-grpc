#!/usr/bin/env bash
# Las tres rondas de verificación de wasi-grpc v0.1. Correr desde cualquier
# sitio:  ./tests/interop_py/verifica.sh
#
#   1. wasm  <-> wasm    (echo_server.wasm  <- echo_client.wasm)
#   2. grpcio -> wasm    (echo_server.wasm  <- cliente.py)
#   3. wasm  -> grpcio   (servidor.py       <- echo_client.wasm)
#   4. rendimiento       (echo_server.wasm  <- bench_eco.wasm), regresión #1
#
# Requiere: wasmtime, grpcio + grpcio-tools de Python. Los stubs *_pb2*.py se
# generan aquí (están en .gitignore).

set -uo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
INTEROP="$RAIZ/tests/interop_py"
EJEMPLOS="$RAIZ/target/wasm32-wasip2/debug/examples"
WASMTIME_FLAGS=(-S cli -S tcp=y -S inherit-network=y)
PUERTO=9100
# Umbral de la ronda 4 (issue #1). Medido en esta máquina: 0,4-1,1 ms/RPC
# coalescido (varía con la carga), 82,2 ms/RPC con un write por frame. 10 ms
# es el criterio de «hecho» del issue y cae entre los dos con margen de sobra
# por los dos lados: ni salta por ruido, ni deja pasar la regresión.
UMBRAL_MS=10
TMP="$(mktemp -d)"
FALLOS=0
SRV=""

limpia() {
  [ -n "$SRV" ] && kill "$SRV" 2>/dev/null
  rm -rf "$TMP"
}
trap limpia EXIT

fallo() { echo "-> FALLO: $1"; FALLOS=$((FALLOS + 1)); }

# El puerto tiene que estar libre: un servidor huérfano de una corrida previa
# atendería las llamadas y las rondas pasarían sin ejercitar el wasm.
exige_puerto_libre() {
  if ss -ltn 2>/dev/null | grep -q ":$PUERTO "; then
    echo "ERROR: el puerto $PUERTO ya está ocupado. Procesos:"
    ss -ltnp 2>/dev/null | grep ":$PUERTO "
    exit 1
  fi
}

# Espera a que el servidor anuncie que escucha, leyendo su log. NO se sondea
# el puerto abriendo una conexión: el servidor de v0.1 acepta *una* conexión
# por proceso, así que el sondeo se la comería. Si el servidor muere o falla
# al bindear, se aborta la ronda en vez de dejar que el cliente hable con
# quien sea que tenga el puerto.
espera_servidor() {
  local fichero="$1"
  for _ in $(seq 1 60); do
    grep -q "escuchando" "$fichero" 2>/dev/null && return 0
    if ! kill -0 "$SRV" 2>/dev/null; then
      echo "el servidor murió al arrancar:"; sed 's/^/    /' "$fichero"
      return 1
    fi
    sleep 0.2
  done
  echo "el servidor no anunció que escucha en 12s:"; sed 's/^/    /' "$fichero"
  return 1
}

para_servidor() { kill "$SRV" 2>/dev/null; wait "$SRV" 2>/dev/null; SRV=""; }

echo "Compilando ejemplos para wasm32-wasip2..."
(cd "$RAIZ" && cargo build --target wasm32-wasip2 --examples) || exit 1

echo "Generando stubs de Python desde eco.proto..."
(cd "$INTEROP" && python3 -m grpc_tools.protoc -I. --python_out=. --grpc_python_out=. eco.proto) || exit 1

exige_puerto_libre

# --- Ronda 1: wasm <-> wasm ------------------------------------------------
echo; echo "=== Ronda 1: wasm <-> wasm ==="
wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_server.wasm" > "$TMP/r1.log" 2>&1 &
SRV=$!
if espera_servidor "$TMP/r1.log"; then
  if timeout 20 wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_client.wasm"; then
    # Prueba de que atendió el servidor wasm, no otro proceso con el puerto.
    grep -q "nombre pedido: hola" "$TMP/r1.log" \
      && echo "-> OK" \
      || fallo "el servidor wasm no registró la petición"
  else
    fallo "el cliente wasm salió con error"
  fi
else
  fallo "el servidor wasm no arrancó"
fi
para_servidor

# --- Ronda 2: grpcio real -> servidor wasm ---------------------------------
echo; echo "=== Ronda 2: grpcio -> wasm ==="
wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_server.wasm" > "$TMP/r2.log" 2>&1 &
SRV=$!
if espera_servidor "$TMP/r2.log"; then
  if (cd "$INTEROP" && timeout 20 python3 cliente.py); then
    grep -q "nombre pedido: grpcio" "$TMP/r2.log" \
      && echo "-> OK" \
      || fallo "el servidor wasm no registró la petición"
  else
    fallo "el cliente grpcio salió con error"
  fi
else
  fallo "el servidor wasm no arrancó"
fi
para_servidor

# --- Ronda 3: cliente wasm -> grpcio real ----------------------------------
echo; echo "=== Ronda 3: wasm -> grpcio ==="
(cd "$INTEROP" && exec python3 servidor.py) > "$TMP/r3.log" 2>&1 &
SRV=$!
if espera_servidor "$TMP/r3.log"; then
  if timeout 20 wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_client.wasm"; then
    grep -q "peticion: hola" "$TMP/r3.log" \
      && echo "-> OK" \
      || fallo "el servidor grpcio no registró la petición"
  else
    fallo "el cliente wasm salió con error"
  fi
else
  fallo "el servidor grpcio no arrancó"
fi
para_servidor

# --- Ronda 4: rendimiento (regresión del issue #1) -------------------------
echo; echo "=== Ronda 4: rendimiento wasm <-> wasm ==="
wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_server.wasm" > "$TMP/r4.log" 2>&1 &
SRV=$!
if espera_servidor "$TMP/r4.log"; then
  if timeout 60 wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/bench_eco.wasm" \
      > "$TMP/r4.bench" 2>&1; then
    sed 's/^/    /' "$TMP/r4.bench"
    MEDIA="$(awk -F': ' '/^media_ms:/ {print $2}' "$TMP/r4.bench")"
    if [ -z "$MEDIA" ]; then
      fallo "el bench no imprimió media_ms"
    elif awk -v m="$MEDIA" -v u="$UMBRAL_MS" 'BEGIN { exit !(m < u) }'; then
      echo "-> OK ($MEDIA ms/RPC < $UMBRAL_MS)"
    else
      fallo "$MEDIA ms por RPC, por encima del umbral de $UMBRAL_MS ms: los frames de una misma RPC han vuelto a salir en writes separados (issue #1)"
    fi
  else
    fallo "el bench salió con error"
  fi
else
  fallo "el servidor wasm no arrancó"
fi
para_servidor

echo
if [ "$FALLOS" -eq 0 ]; then
  echo "Las 4 rondas pasan."
else
  echo "$FALLOS ronda(s) fallaron."
fi
exit "$FALLOS"
