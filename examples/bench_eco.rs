//! Performance regression bench for unary RPCs.
//!
//! Issue #1: with frames coalesced into one write, a round trip is tenths of
//! a millisecond over loopback; with one write per frame, Nagle adds ~40 ms
//! twice per call and the average goes to ~80 ms.
//!
//! Issue #2: the same ~80 ms comes back once a single message crosses 4096
//! bytes, because the old chunking flushed once per chunk instead of once
//! for the whole buffer. `verifica.sh` round 4 only ever sent a tiny
//! request, so it measured time but never crossed the size that triggers
//! this — that's why an optional payload size exists here: to cross both at
//! once.
//!
//! Run (with `echo_server` already listening on 127.0.0.1:9100):
//! ```sh
//! cargo build --target wasm32-wasip2 --example bench_eco
//! wasmtime -S cli -S tcp=y -S inherit-network=y \
//!   target/wasm32-wasip2/debug/examples/bench_eco.wasm [extra_bytes]
//! ```
//!
//! `extra_bytes` (default 0) pads the request body by that many bytes, to
//! push it past the 4096-byte chunking threshold. Prints `media_ms: <n>` on
//! stdout, which is what `verifica.sh` compares against its threshold.

use prost::Message;
use std::time::Instant;
use wasi_grpc::grpc::Cliente;

const LLAMADAS: u32 = 50;

#[derive(Clone, PartialEq, Message)]
pub struct Peticion {
    #[prost(string, tag = "1")]
    pub nombre: String,
}

#[derive(Clone, PartialEq, Message)]
pub struct Resultado {
    #[prost(string, tag = "1")]
    pub nombre: String,
}

fn main() {
    let extra_bytes: usize = std::env::args()
        .nth(1)
        .map(|s| {
            s.parse().unwrap_or_else(|_| {
                eprintln!("extra_bytes must be a number: {s}");
                std::process::exit(1);
            })
        })
        .unwrap_or(0);

    let mut client = match Cliente::conectar("127.0.0.1", 9100) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("could not connect: {e}");
            std::process::exit(1);
        }
    };

    // All calls share one connection, like anvil's engine does: what's
    // measured is the per-RPC cost, not the handshake.
    let name = format!("bench{}", "x".repeat(extra_bytes));
    let expected = format!("eco: {name}");
    let body = Peticion { nombre: name }.encode_to_vec();
    let start = Instant::now();
    for i in 0..LLAMADAS {
        let bytes = match client.unaria("/Eco/Invoca", &body) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("call {i} failed: {e}");
                std::process::exit(1);
            }
        };
        match Resultado::decode(&bytes[..]) {
            Ok(r) if r.nombre == expected => {}
            Ok(r) => {
                eprintln!("unexpected response on call {i}: {} bytes", r.nombre.len());
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("unreadable protobuf on call {i}: {e}");
                std::process::exit(1);
            }
        }
    }
    let total = start.elapsed();
    let media_ms = total.as_secs_f64() * 1000.0 / LLAMADAS as f64;

    println!("calls: {LLAMADAS}");
    println!("bytes_per_request: {}", body.len());
    println!("total_ms: {:.3}", total.as_secs_f64() * 1000.0);
    println!("media_ms: {media_ms:.3}");
}
