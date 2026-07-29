// Servidor gRPC de eco sobre wasi-grpc. Los mensajes se declaran a mano con
// `prost` (sin codegen, ver el alcance de v0.1 en el README) e implementan
// `Eco.Invoca`: devuelve el nombre recibido, prefijado con "eco: ".
//
// Correr (desde la raíz del repo):
//   cargo build --target wasm32-wasip2 --example echo_server
//   wasmtime -S cli -S tcp=y -S inherit-network=y \
//     target/wasm32-wasip2/debug/examples/echo_server.wasm

use prost::Message;
use wasi_grpc::grpc::Servidor;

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
    let servidor = match Servidor::escuchar("127.0.0.1", 9100) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("no se pudo escuchar: {e}");
            return;
        }
    };
    eprintln!("servidor eco escuchando en 127.0.0.1:9100");

    let mut conn = match servidor.aceptar() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no se pudo aceptar: {e}");
            return;
        }
    };
    eprintln!("cliente conectado");

    loop {
        let peticion = match conn.siguiente_peticion() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("fin de la conexión: {e}");
                break;
            }
        };
        eprintln!(
            "peticion: path={} cuerpo={}B",
            peticion.path,
            peticion.cuerpo.len()
        );
        let pet = match Peticion::decode(&peticion.cuerpo[..]) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("protobuf ilegible: {e}");
                break;
            }
        };
        eprintln!("  nombre pedido: {}", pet.nombre);

        let resp = Resultado {
            nombre: format!("eco: {}", pet.nombre),
        };
        if let Err(e) = conn.responder(peticion.stream, &resp.encode_to_vec()) {
            eprintln!("error respondiendo: {e}");
            break;
        }
        eprintln!("  respondido: {}", resp.nombre);
    }
}
