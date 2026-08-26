#!/usr/bin/env bash
# Las cinco rondas de verificación de wasi-grpc. Correr desde cualquier
# sitio:  ./tests/interop_py/verifica.sh
#
#   1. wasm  <-> wasm    (echo_server.wasm  <- echo_client.wasm)
#   2. grpcio -> wasm    (echo_server.wasm  <- cliente.py)
#   3. wasm  -> grpcio   (servidor.py       <- echo_client.wasm)
#   4. rendimiento, mensaje corto      (bench_eco.wasm), regresión #1
#   5. rendimiento, mensaje > 4096 B   (bench_eco.wasm), regresión #2
#
# Requiere: wasmtime, grpcio + grpcio-tools de Python. Los stubs *_pb2*.py se
# generan aquí (están en .gitignore).

set -uo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
INTEROP="$RAIZ/tests/interop_py"
EJEMPLOS="$RAIZ/target/wasm32-wasip2/debug/examples"
WASMTIME_FLAGS=(-S cli -S tcp=y -S inherit-network=y)
PUERTO=9100
# Umbral de las rondas 4 y 5 (issues #1 y #2). Medido en esta máquina:
# 0,4-1,1 ms/RPC coalescido (varía con la carga), 75-82 ms/RPC con un flush
# de más (uno por frame en el #1, uno por trozo de 4096 en el #2). 10 ms es
# el criterio de «hecho» de ambos issues y cae entre los dos con margen de
# sobra por los dos lados: ni salta por ruido, ni deja pasar la regresión.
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

# Shared by rounds 4 and 5: run bench_eco with a given extra-byte payload
# size and check its reported media_ms against a threshold. `id` names the
# round's log files, `titulo` is what gets echoed, `regresion` is the issue
# named in the failure message.
ronda_rendimiento() {
  local id="$1" titulo="$2" extra_bytes="$3" umbral="$4" regresion="$5"
  echo; echo "=== $titulo ==="
  wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/echo_server.wasm" > "$TMP/$id.log" 2>&1 &
  SRV=$!
  if espera_servidor "$TMP/$id.log"; then
    if timeout 60 wasmtime "${WASMTIME_FLAGS[@]}" "$EJEMPLOS/bench_eco.wasm" "$extra_bytes" \
        > "$TMP/$id.bench" 2>&1; then
      sed 's/^/    /' "$TMP/$id.bench"
      MEDIA="$(awk -F': ' '/^media_ms:/ {print $2}' "$TMP/$id.bench")"
      if [ -z "$MEDIA" ]; then
        fallo "el bench no imprimió media_ms ($id)"
      elif awk -v m="$MEDIA" -v u="$umbral" 'BEGIN { exit !(m < u) }'; then
        echo "-> OK ($MEDIA ms/RPC < $umbral)"
      else
        fallo "$MEDIA ms por RPC, por encima del umbral de $umbral ms: $regresion"
      fi
    else
      fallo "el bench salió con error ($id)"
    fi
  else
    fallo "el servidor wasm no arrancó ($id)"
  fi
  para_servidor
}

# --- Ronda 4: rendimiento, mensaje corto (regresión del issue #1) ---------
ronda_rendimiento r4 "Ronda 4: rendimiento wasm <-> wasm (mensaje corto)" 0 "$UMBRAL_MS" \
  "los frames de una misma RPC han vuelto a salir en writes separados (issue #1)"

# --- Ronda 5: rendimiento, mensaje > 4096 bytes (regresión del issue #2) --
# El issue #1 se cerró troceando la salida a 4096 bytes, pero con un flush
# por trozo: por encima de ese tamaño Nagle volvía a retener ~40 ms por
# trozo de más. La ronda 4 nunca cruzaba ese tamaño (mensaje corto) y las
# rondas 1 y 3 mandan un mensaje grande sin cronometrarlo — ninguna cruzaba
# las dos cosas. Esta sí: 10000 bytes extra, mismo umbral.
ronda_rendimiento r5 "Ronda 5: rendimiento wasm <-> wasm (mensaje > 4096 bytes)" 10000 "$UMBRAL_MS" \
  "por encima de 4096 bytes ha vuelto a haber un flush por trozo (issue #2)"

echo
if [ "$FALLOS" -eq 0 ]; then
  echo "Las 5 rondas pasan."
else
  echo "$FALLOS ronda(s) fallaron."
fi
exit "$FALLOS"
