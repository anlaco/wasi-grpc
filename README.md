# wasi-grpc

gRPC (HTTP/2 + protobuf) sobre sockets WASI nativos, para `wasm32-wasip2`
corriendo bajo wasmtime. Sin tokio, sin hyper, sin runtime async.

## Por qué existe

La pila gRPC de Rust no llega al target WASM. `tonic` necesita `hyper`, que
necesita `tokio`, y `tokio` **rechaza** el feature `net` al compilar a wasm
(«Only features sync,macros,io-util,rt,time are supported on wasm»). Los
forks que sí compilan (`tokio_wasi` + `hyper_wasi`) apuntan a WasmEdge y a
WASI Preview 1 — bajo wasmtime fallan por `sock_setsockopt`.

Pero **wasmtime sí trae sockets TCP nativos** vía `wasi:sockets` en WASI
Preview 2. Lo que falta no es la red: es el transporte HTTP/2 encima. Eso es
lo que hay aquí.

La división es deliberada: los **mensajes** protobuf los pone
[`prost`](https://github.com/tokio-rs/prost), que sí compila a
`wasm32-wasip2` (solo depende de `bytes` y de un proc-macro que corre en el
host). Esta librería no reinventa protobuf — trata los payloads como bytes
crudos y es agnóstica al codec. Solo construye lo que el ecosistema no llevó
a WASM: sockets WASI + framing HTTP/2 + HPACK.

## Alcance de v0.1 — lo que hace y lo que no

**Hace:**

- RPC **unaria**, cliente y servidor.
- Un stream por petición, una conexión a la vez, **I/O bloqueante**
  (`blocking_read` / `blocking_write_and_flush` de WASI).
- HPACK con tabla estática (61 entradas) + Huffman completo del RFC 7541
  Apéndice B. Decodifica todas las representaciones: indexada, literal con
  indexado incremental (`0x40`), literal sin indexar (`0x00`), literal nunca
  indexada (`0x10`), y actualizaciones de tamaño de tabla.
- Traga y contesta lo que un par real intercala: SETTINGS + ACK, PING + ACK,
  WINDOW_UPDATE, PRIORITY.

**No hace (huecos conocidos, no accidentes):**

- Tabla **dinámica** de HPACK. Se decodifica el prefijo `0x40` pero no se
  guarda la entrada, así que un par que luego se refiera a ella por índice
  no será entendido. En la práctica grpcio no lo hace para estas cabeceras.
- Control de flujo real: los `WINDOW_UPDATE` se ignoran y nunca se emiten.
- Streams concurrentes / multiplexación.
- Mensajes partidos en varios frames DATA de distintos streams, o cabeceras
  que necesiten CONTINUATION.
- RPC streaming (server/client/bidi), reflexión gRPC, TLS.
- Codegen: no hay `prost-build`/protoc. Los structs se escriben a mano con
  `#[derive(prost::Message)]` y el despacho del servicio también (ver
  `examples/`).

## Uso

```rust
// Servidor
let servidor = Servidor::escuchar("127.0.0.1", 9100)?;
let mut conn = servidor.aceptar()?;
loop {
    let pet = conn.siguiente_peticion()?;      // .stream, .path, .cuerpo
    let msg = MiPeticion::decode(&pet.cuerpo[..])?;
    let resp = MiResultado { /* ... */ };
    conn.responder(pet.stream, &resp.encode_to_vec())?;
}

// Cliente
let mut cliente = Cliente::conectar("127.0.0.1", 9100)?;
let bytes = cliente.unaria("/Eco/Invoca", &pet.encode_to_vec())?;
let res = MiResultado::decode(&bytes[..])?;
```

Los ejemplos completos están en `examples/echo_server.rs` y
`examples/echo_client.rs`.

## Compilar y correr

```sh
cargo build --target wasm32-wasip2 --examples
wasmtime -S cli -S tcp=y -S inherit-network=y \
  target/wasm32-wasip2/debug/examples/echo_server.wasm
```

Los flags de wasmtime no son opcionales: sin `-S tcp=y -S
inherit-network=y` el guest no puede tocar la red.

## Verificación

El estándar es interoperar con gRPC **real**, no con uno mismo. El script
`tests/interop_py/verifica.sh` corre cuatro rondas y las cuatro deben pasar:

| # | Ronda | Qué prueba |
|---|-------|-----------|
| 1 | wasm ↔ wasm | cliente y servidor propios se entienden |
| 2 | grpcio → wasm | el **servidor** habla gRPC de verdad |
| 3 | wasm → grpcio | el **cliente** habla gRPC de verdad |
| 4 | rendimiento | 50 RPCs seguidas: la media por llamada baja de 10 ms |

```sh
./tests/interop_py/verifica.sh
```

Las tres primeras comprueban en el log del servidor que fue *él* quien
atendió la petición, no otro proceso que tuviera el puerto. La cuarta es la
regresión del issue #1: mide 50 llamadas sobre la misma conexión y falla si
la media pasa de 10 ms.

Las rondas 1 y 3 mandan además un mensaje de 10 KB, que no cabe en una sola
escritura WASI y ejercita el troceo.

Además, `cargo test --lib` corre 17 tests unitarios en nativo (Huffman
contra el vector del RFC, HPACK, framing HTTP/2, envoltorio gRPC, buffer de
salida).

**Última verificación:** las 4 rondas pasan con wasmtime 46.0.1, rustc
1.97.1, grpcio 1.83.0, Linux x86-64. Media de la ronda 4: **0,45 ms por
RPC** (era 82,2 ms antes del buffer de salida).

## Qué versión del estándar

Se depende de la crate **`wasip2`** (no de `wasi`), que es lo que
recomienda bytecodealliance para el target `wasm32-wasip2`: `wasi` es solo
`pub use wasip2::*;` y su número de versión ya no refleja qué release de
WASI se está usando. Con `wasip2` la versión está a la vista en el árbol de
dependencias — hoy WASI **0.2.12**.

**Por qué no WASI 0.3 (P3)**, aunque la spec salió estable en junio de
2026: el target `wasm32-wasip3` está en **Tier 3** de Rust — el compilador
tiene soporte pero el proyecto no lo construye ni lo testea
automáticamente, y `rustup` no lo ofrece. `wasm32-wasip2` es Tier 2 con
host tools. Cuando P3 llegue a Tier 2 merece la pena migrar: su async
nativo para componentes es justo lo que hoy obliga a que esta librería sea
bloqueante y de una conexión a la vez.

**Por qué no wasm64:** no existe target `wasm64-wasip2`, y no por descuido.
Lo bloquea
[component-model#22](https://github.com/WebAssembly/component-model/issues/22)
— el Component Model todavía no especifica cómo interactúa memory64 con el
ABI canónico. Memory64 sirve para pasar de 4 GB de memoria lineal, un
problema que esta librería no tiene.

## Notas de implementación

Dos cosas que costaron y conviene no re-descubrir:

- **Orden de campos en `net::Conn`.** WASI rechaza soltar un socket que aún
  tenga recursos hijos vivos (`resource has children`). Rust destruye los
  campos en orden de declaración, así que los streams van declarados *antes*
  que el socket. Si se reordenan, el programa hace trap al terminar aunque
  el RPC haya ido bien.
- **La salida es bufferizada, y `read_exact` hace flush.** Un
  `blocking_write_and_flush` por frame deja que Nagle retenga el segundo
  frame de la RPC 40 ms, esperando el ACK retardado del par: dos veces por
  llamada, ~82 ms de los ~82,6 medidos (issue #1). No hay `set_nodelay` que
  valga — **WASI p2 no expone `TCP_NODELAY`**: su interfaz `tcp` solo ofrece
  keep-alive, hop-limit y tamaños de buffer. La salida se acumula en un
  buffer y sale junta; `Conn::read_exact` la suelta antes de bloquearse, así
  que nadie puede quedarse esperando bytes que aún tiene encolados. Ese flush
  implícito es lo que hace que el camino normal no necesite acordarse de
  nada: si se quita, vuelve el riesgo de interbloqueo. El único `flush()`
  explícito está en `responder`, porque el servidor puede no volver a leer.
  El buffer se entrega en trozos de 4096 bytes, que es lo que
  `blocking-write-and-flush` admite por spec — antes, un mensaje de más de
  4 KiB hacía trap («Buffer too large»).
- **No asumir el orden de los frames.** Un servidor real intercala
  WINDOW_UPDATE, PING y SETTINGS entre HEADERS y DATA. El cliente despacha
  por tipo de frame hasta ver END_STREAM, no por posición.

## Licencia

Copyright (C) 2026 Angel Laforga Olabarria (ANLACO). Ver [NOTICE](NOTICE).

Apache-2.0. Ver [LICENSE](LICENSE).

"ANLACO" y "Solder" son marcas: ver [TRADEMARKS.md](TRADEMARKS.md). Los textos de licencia están pendientes
de revisión por un abogado de propiedad intelectual.
