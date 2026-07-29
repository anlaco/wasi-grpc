# Interoperabilidad contra gRPC real

Aquí vive la prueba de que `wasi-grpc` habla gRPC de verdad y no un dialecto
propio: un cliente y un servidor de Python con **grpcio sin tocar**, contra
los ejemplos wasm.

## Correr

Desde cualquier sitio:

```sh
./tests/interop_py/verifica.sh
```

El script compila los ejemplos, genera los stubs de Python desde `eco.proto`
y corre las tres rondas. Sale con código 0 solo si pasan las tres.

Requiere `wasmtime`, y `grpcio` + `grpcio-tools` de Python:

```sh
pip install grpcio grpcio-tools
```

## Las tres rondas

1. **wasm ↔ wasm** — `echo_server.wasm` ← `echo_client.wasm`. Comprueba que
   las dos mitades propias encajan. No prueba conformidad: si ambas tienen
   el mismo malentendido del protocolo, pasa igual. De ahí las otras dos.
2. **grpcio → wasm** — `echo_server.wasm` ← `cliente.py`. Ejercita el
   **servidor**: si el HPACK, los trailers o el `grpc-status` estuvieran mal,
   grpcio lo rechazaría.
3. **wasm → grpcio** — `servidor.py` ← `echo_client.wasm`. Ejercita el
   **cliente**: grpcio exige `:authority`, manda WINDOW_UPDATE intercalados y
   cierra con trailers.

Cada ronda verifica en el log del servidor que fue él quien atendió, para
que un servidor huérfano de una corrida anterior no pueda hacerla pasar por
la cara. El script además aborta si el puerto 9100 ya está ocupado.

## Ficheros

- `eco.proto` — el contrato. Sin `package`, para que la ruta del método sea
  exactamente `/Eco/Invoca`. **Espeja a mano** los structs `prost` de
  `examples/echo_{server,client}.rs`: v0.1 no tiene codegen, así que si se
  toca uno hay que tocar el otro.
- `servidor.py` / `cliente.py` — las dos mitades de grpcio.
- `verifica.sh` — el corredor de las tres rondas.
- Los `*_pb2*.py` se generan y están en `.gitignore`.

## Detalles que salieron de aquí

Los dos fallos que solo aparecen contra un par real, y que esta carpeta
existe para atrapar:

- El cliente leía la respuesta por posición (HEADERS, DATA, trailers).
  grpcio intercala WINDOW_UPDATE y el DATA caía en el sitio equivocado
  («frame DATA gRPC demasiado corto (4 < 5)»). Ahora se despacha por tipo de
  frame hasta END_STREAM.
- Faltaba la pseudo-cabecera `:authority`, obligatoria en peticiones HTTP/2.

## Antecedente

Esto es el espejo de `grpc/prueba_interop/` del repo `anvil`, donde la misma
pila se validó primero escrita en Ana. El patrón de HPACK con indexado
incremental (`0x40`) que decodifica `src/hpack.rs` se descubrió allí,
leyendo tráfico real de grpcio byte a byte.
