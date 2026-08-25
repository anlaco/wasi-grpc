// Regresión de rendimiento del issue #1: mide cuánto cuesta de verdad una RPC
// unaria. Con los frames coalescidos son décimas de milisegundo sobre
// loopback; con un write por frame, Nagle mete 40 ms dos veces por llamada y
// la media se va a ~80 ms.
//
// Correr (con `echo_server` ya escuchando en 127.0.0.1:9100):
//   cargo build --target wasm32-wasip2 --example bench_eco
//   wasmtime -S cli -S tcp=y -S inherit-network=y \
//     target/wasm32-wasip2/debug/examples/bench_eco.wasm
//
// Imprime `media_ms: <n>` en stdout, que es lo que compara verifica.sh.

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
    let mut cliente = match Cliente::conectar("127.0.0.1", 9100) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no se pudo conectar: {e}");
            std::process::exit(1);
        }
    };

    // Las llamadas van todas sobre la misma conexión, como hace el motor de
    // anvil: lo que se mide es el coste por RPC, no el del handshake.
    let cuerpo = Peticion { nombre: "bench".to_string() }.encode_to_vec();
    let inicio = Instant::now();
    for i in 0..LLAMADAS {
        let bytes = match cliente.unaria("/Eco/Invoca", &cuerpo) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("la llamada {i} falló: {e}");
                std::process::exit(1);
            }
        };
        match Resultado::decode(&bytes[..]) {
            Ok(r) if r.nombre == "eco: bench" => {}
            Ok(r) => {
                eprintln!("respuesta inesperada en la llamada {i}: {}", r.nombre);
                std::process::exit(1);
            }
            Err(e) => {
                eprintln!("protobuf ilegible en la llamada {i}: {e}");
                std::process::exit(1);
            }
        }
    }
    let total = inicio.elapsed();
    let media_ms = total.as_secs_f64() * 1000.0 / LLAMADAS as f64;

    println!("llamadas: {LLAMADAS}");
    println!("total_ms: {:.3}", total.as_secs_f64() * 1000.0);
    println!("media_ms: {media_ms:.3}");
}
