// Cliente gRPC unario de eco sobre wasi-grpc. Espejo de `echo_server.rs`:
// llama a `/Eco/Invoca` con un `Peticion{nombre}` y espera `"eco: <nombre>"`.
// Dos llamadas: una corta y otra de 10 KB, que ejercita el troceo de la
// escritura (ver issue #1).
//
// Correr (con un servidor eco ya escuchando en 127.0.0.1:9100 — el de
// `echo_server.rs` o el `servidor.py` de tests/interop_py):
//   cargo build --target wasm32-wasip2 --example echo_client
//   wasmtime -S cli -S tcp=y -S inherit-network=y \
//     target/wasm32-wasip2/debug/examples/echo_client.wasm

use prost::Message;
use wasi_grpc::grpc::Cliente;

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
    eprintln!("conectado a 127.0.0.1:9100");

    let pet = Peticion {
        nombre: "hola".to_string(),
    };
    let bytes = match cliente.unaria("/Eco/Invoca", &pet.encode_to_vec()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("la llamada falló: {e}");
            std::process::exit(1);
        }
    };
    let res = match Resultado::decode(&bytes[..]) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("protobuf ilegible: {e}");
            std::process::exit(1);
        }
    };
    println!("respuesta: {}", res.nombre);

    if res.nombre != "eco: hola" {
        eprintln!("INESPERADO: se esperaba \"eco: hola\"");
        std::process::exit(1);
    }

    // Segunda llamada, con un mensaje que no cabe en una sola escritura WASI:
    // `blocking-write-and-flush` está especificado hasta 4096 bytes y el host
    // trapea por encima («Buffer too large»). Antes de bufferizar la salida
    // (issue #1) esto reventaba el cliente; ahora `Conn::flush` lo trocea.
    let grande = "x".repeat(10_000);
    let pet = Peticion { nombre: grande.clone() };
    let bytes = match cliente.unaria("/Eco/Invoca", &pet.encode_to_vec()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("la llamada grande falló: {e}");
            std::process::exit(1);
        }
    };
    let res = match Resultado::decode(&bytes[..]) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("protobuf ilegible en la llamada grande: {e}");
            std::process::exit(1);
        }
    };
    println!("respuesta grande: {} bytes", res.nombre.len());
    if res.nombre != format!("eco: {grande}") {
        eprintln!("INESPERADO: la respuesta grande no coincide");
        std::process::exit(1);
    }

    println!("OK");
}
