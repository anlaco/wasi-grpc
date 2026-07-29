//! `wasi-grpc`: pila gRPC (HTTP/2 + protobuf) sobre sockets WASI nativos,
//! para `wasm32-wasip2` corriendo bajo wasmtime.
//!
//! Lo que no existe off-the-shelf en el target WASM es el *transporte*
//! (HTTP/2 + HPACK sobre sockets WASI). Los *mensajes* protobuf los aporta
//! el consumidor con `prost` (ver `examples/`); esta librería trata los
//! payloads como bytes crudos — es agnóstica al codec de protobuf.
//!
//! **Alcance v0.1:** RPC unaria, un stream por petición, I/O bloqueante,
//! HPACK con tabla estática + Huffman (sin tabla dinámica), sin control de
//! flujo (se ignoran WINDOW_UPDATE). Ver el README para qué queda fuera.

pub mod huffman;
pub mod hpack;
pub mod h2;
pub mod net;
pub mod grpc;