// El envoltorio gRPC sobre HTTP/2: RPC unaria, bloqueante, un stream por
// petición. Port del bucle que ya está probado en Ana —
// `secuenciador/rpc/motor.ana` (cliente) y `secuenciador/rpc/ejecutor_pasos.ana`
// (servidor) — sobre la `Conn` de `net` y el framing de `h2`/`hpack`.
//
// v0.1: un stream por petición, sin multiplexación ni control de flujo (se
// ignoran WINDOW_UPDATE y PRIORITY). Los SETTINGS que aparezcan
// intercalados se tragan y se contestan con ACK, igual que en Ana.

use crate::h2::{self, Frame};
use crate::hpack::{self, Campo};
use crate::net::{self, Conn};

/// Prefijo gRPC de 5 bytes: flag de compresión (0) + longitud big-endian.
fn prefijo_grpc(len: usize) -> [u8; 5] {
    [
        0,
        (len >> 24) as u8,
        (len >> 16) as u8,
        (len >> 8) as u8,
        len as u8,
    ]
}

/// Envuelve un mensaje protobuf en su frame de datos gRPC (prefijo + msg).
fn envolver(msg: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(5 + msg.len());
    v.extend_from_slice(&prefijo_grpc(msg.len()));
    v.extend_from_slice(msg);
    v
}

/// Quita el prefijo gRPC de 5 bytes; devuelve el payload protobuf.
fn desenfundar(data: &[u8]) -> Result<&[u8], net::Error> {
    if data.len() < 5 {
        return Err(net::Error::Msg(format!(
            "frame DATA gRPC demasiado corto ({} < 5)",
            data.len()
        )));
    }
    Ok(&data[5..])
}

/// Error de una llamada `unaria`: separa el fallo de **transporte**
/// (`net::Error` — el socket, un RST_STREAM, un GOAWAY) del error de
/// **aplicación** que un servidor gRPC manda con `grpc-status`/
/// `grpc-message` en unas cabeceras de fin de stream. Un servidor real
/// puede mandar el segundo sin un solo frame DATA (respuesta
/// *trailers-only*, legítima en gRPC para un error) — issue #4: antes de
/// este tipo, esa respuesta se leía como si el stream se hubiera cerrado
/// sin traer mensaje, indistinguible de un fallo de transporte.
#[derive(Debug)]
pub enum Error {
    Transporte(net::Error),
    /// `codigo` es el valor crudo de `grpc-status` (0 = OK; los códigos de
    /// error están en https://grpc.io/docs/guides/status-codes/).
    Aplicacion { codigo: u32, mensaje: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Transporte(e) => write!(f, "{e}"),
            Error::Aplicacion { codigo, mensaje } => {
                write!(f, "error de aplicación gRPC {codigo}: {mensaje}")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<net::Error> for Error {
    fn from(e: net::Error) -> Self {
        Error::Transporte(e)
    }
}

/// `grpc-status`/`grpc-message` encontrados en un bloque de cabeceras
/// (HEADERS de respuesta o trailers). `None` si el bloque no trae
/// `grpc-status` — así distingue "no hay veredicto en este HEADERS" de
/// "el veredicto es OK".
struct Veredicto {
    codigo: u32,
    mensaje: String,
}

/// Recorre los campos HPACK de `payload` buscando `grpc-status` (obligatorio
/// para que haya veredicto) y `grpc-message` (opcional). No usa la tabla
/// dinámica (v0.1 no la mantiene, ver módulo `hpack`), igual que el resto
/// del cliente.
fn busca_veredicto(payload: &[u8]) -> Option<Veredicto> {
    let mut codigo: Option<u32> = None;
    let mut mensaje = String::new();
    let mut pos = 0;
    while pos < payload.len() {
        match hpack::decodifica_campo(payload, pos) {
            Some((Campo::Cabecera(n, v), sig)) => {
                if n == "grpc-status" {
                    codigo = v.parse().ok();
                } else if n == "grpc-message" {
                    mensaje = decodifica_grpc_message(&v);
                }
                pos = sig;
            }
            Some((Campo::SizeUpdate, sig)) => pos = sig,
            None => break,
        }
    }
    codigo.map(|codigo| Veredicto { codigo, mensaje })
}

/// `grpc-message` va percent-encoded (grpc-over-HTTP2 §"Requests" — igual
/// que en las respuestas): decodifica `%XX`; deja el resto tal cual, y si
/// un `%` no va seguido de dos hex válidos lo copia literal en vez de
/// fallar — es un mensaje humano, no hace falta ser estricto.
fn decodifica_grpc_message(v: &str) -> String {
    let bytes = v.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(byte) = u8::from_str_radix(&v[i + 1..i + 3], 16) {
                out.push(byte);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------
// Cliente
// ---------------------------------------------------------------------------

/// Cliente gRPC unario sobre una conexión HTTP/2. Cada `unaria` gasta un
/// stream nuevo (id impar: 1, 3, 5, …).
pub struct Cliente {
    conn: Conn,
    stream: u32,
    autoridad: String,
}

impl Cliente {
    /// Conecta a `addr:port`, manda el preface y SETTINGS del cliente, y
    /// contesta con ACK el SETTINGS del servidor.
    pub fn conectar(addr: &str, port: u16) -> Result<Self, net::Error> {
        let mut conn = net::connect(addr, port)?;
        conn.write_all(h2::PREFACE)?;
        conn.write_frame(&Frame::new(h2::TIPO_SETTINGS, 0, 0, Vec::new()))?;
        // El servidor manda su SETTINGS: si trae flags 0, ACK.
        let rf = conn.read_frame()?;
        if rf.tipo == h2::TIPO_SETTINGS && rf.marca == 0 {
            conn.write_frame(&Frame::new(h2::TIPO_SETTINGS, h2::FLAG_ACK, 0, Vec::new()))?;
        }
        Ok(Cliente {
            conn,
            stream: 1,
            autoridad: format!("{addr}:{port}"),
        })
    }

    /// Llamada unaria: manda HEADERS + DATA, lee la respuesta (HEADERS +
    /// DATA + trailers) y devuelve el payload protobuf de la respuesta.
    pub fn unaria(&mut self, path: &str, req: &[u8]) -> Result<Vec<u8>, Error> {
        let stream = self.stream;
        self.stream += 2;

        // HEADERS: pseudo-cabeceras primero (RFC 9113 §8.3), luego el resto.
        // `:authority` es obligatoria en peticiones y grpcio la exige.
        let mut cab = Vec::new();
        cab.extend_from_slice(&hpack::codifica_campo(":method", "POST"));
        cab.extend_from_slice(&hpack::codifica_campo(":scheme", "http"));
        cab.extend_from_slice(&hpack::codifica_campo(":path", path));
        cab.extend_from_slice(&hpack::codifica_campo(":authority", &self.autoridad));
        cab.extend_from_slice(&hpack::codifica_campo("content-type", "application/grpc"));
        cab.extend_from_slice(&hpack::codifica_campo("te", "trailers"));
        let h = Frame::new(h2::TIPO_HEADERS, h2::FLAG_END_HEADERS, stream, cab);
        self.conn.write_frame(&h)?;

        // DATA con END_STREAM: prefijo gRPC + protobuf.
        let cuerpo = envolver(req);
        let d = Frame::new(h2::TIPO_DATA, h2::FLAG_END_STREAM, stream, cuerpo);
        self.conn.write_frame(&d)?;

        // Ni un flush aquí: HEADERS y DATA quedan encolados y los suelta
        // juntos la primera lectura de `leer_respuesta` (issue #1 — los dos
        // frames en un solo segmento, para que Nagle no retenga el segundo).
        self.leer_respuesta(stream)
    }

    /// Lee la respuesta del stream hasta END_STREAM y devuelve el payload
    /// protobuf. No asume un orden fijo de frames: un servidor real (grpcio)
    /// intercala WINDOW_UPDATE, PING y SETTINGS entre HEADERS y DATA, así que
    /// se despacha por tipo en vez de leer posiciones.
    ///
    /// Cualquier HEADERS de este stream se mira por si trae `grpc-status`:
    /// puede ser el HEADERS inicial de una respuesta *trailers-only* (sin
    /// DATA — un error sin mensaje, issue #4) o los trailers de cierre de
    /// una respuesta normal. Solo un `grpc-status` distinto de `0` corta la
    /// llamada; `0` (o ausencia de `grpc-status`, p.ej. en el HEADERS
    /// inicial de una respuesta con cuerpo) no cambia nada.
    fn leer_respuesta(&mut self, stream: u32) -> Result<Vec<u8>, Error> {
        let mut cuerpo: Vec<u8> = Vec::new();
        let mut visto_data = false;
        loop {
            let rf = self.conn.read_frame()?;
            match rf.tipo {
                h2::TIPO_SETTINGS if rf.marca == 0 => {
                    self.conn.write_frame(&Frame::new(
                        h2::TIPO_SETTINGS,
                        h2::FLAG_ACK,
                        0,
                        Vec::new(),
                    ))?;
                }
                h2::TIPO_PING if rf.marca == 0 => {
                    // PING ACK: mismos 8 bytes de payload, stream 0, flag ACK.
                    self.conn.write_frame(&Frame::new(
                        h2::TIPO_PING,
                        h2::FLAG_ACK,
                        0,
                        rf.payload.clone(),
                    ))?;
                }
                h2::TIPO_DATA if rf.stream == stream => {
                    // Un servidor puede mandar un DATA vacío solo para cerrar
                    // el stream: solo desenfunda si trae mensaje.
                    if !rf.payload.is_empty() {
                        cuerpo.extend_from_slice(desenfundar(&rf.payload)?);
                        visto_data = true;
                    }
                    if rf.marca & h2::FLAG_END_STREAM != 0 {
                        break;
                    }
                }
                h2::TIPO_HEADERS if rf.stream == stream => {
                    if let Some(v) = busca_veredicto(&rf.payload) {
                        if v.codigo != 0 {
                            return Err(Error::Aplicacion {
                                codigo: v.codigo,
                                mensaje: v.mensaje,
                            });
                        }
                    }
                    // HEADERS de respuesta o trailers; los trailers cierran.
                    if rf.marca & h2::FLAG_END_STREAM != 0 {
                        break;
                    }
                }
                h2::TIPO_RST_STREAM if rf.stream == stream => {
                    return Err(net::Error::Msg(format!(
                        "el servidor cortó el stream {stream} (RST_STREAM)"
                    ))
                    .into());
                }
                h2::TIPO_GOAWAY => {
                    return Err(net::Error::Msg("el servidor mandó GOAWAY".to_string()).into());
                }
                // SETTINGS ACK, PING ACK, WINDOW_UPDATE, PRIORITY, frames de
                // otros streams: irrelevantes para esta llamada.
                _ => {}
            }
        }
        if !visto_data {
            return Err(net::Error::Msg(format!(
                "el stream {stream} cerró sin traer mensaje"
            ))
            .into());
        }
        Ok(cuerpo)
    }
}

// ---------------------------------------------------------------------------
// Servidor
// ---------------------------------------------------------------------------

/// Una petición entrante: stream sobre el que llegó, `:path` y cuerpo
/// protobuf (sin el prefijo gRPC de 5 bytes).
pub struct Peticion {
    pub stream: u32,
    pub path: String,
    pub cuerpo: Vec<u8>,
}

/// Listener gRPC unario.
pub struct Servidor {
    listener: net::TcpListener,
}

impl Servidor {
    pub fn escuchar(addr: &str, port: u16) -> Result<Self, net::Error> {
        let listener = net::TcpListener::bind(addr, port)?;
        Ok(Servidor { listener })
    }

    /// Acepta una conexión, lee el preface del cliente y manda su SETTINGS.
    pub fn aceptar(&self) -> Result<ConexionServidor, net::Error> {
        let mut conn = self.listener.accept()?;
        // preface de 24 bytes del cliente.
        let _ = conn.read_exact(h2::PREFACE.len())?;
        conn.write_frame(&Frame::new(h2::TIPO_SETTINGS, 0, 0, Vec::new()))?;
        Ok(ConexionServidor { conn })
    }
}

/// Una conexión de servidor: atiende peticiones unarias en secuencia
/// (streams 1, 3, 5… del mismo cliente, igual que hace el motor de anvil).
pub struct ConexionServidor {
    conn: Conn,
}

impl ConexionServidor {
    /// Lee la siguiente petición: traga SETTINGS, captura `:path` del
    /// HEADERS y el cuerpo del DATA (hasta END_STREAM).
    pub fn siguiente_peticion(&mut self) -> Result<Peticion, net::Error> {
        let mut stream: u32 = 0;
        let mut path = String::new();
        let mut cuerpo: Vec<u8> = Vec::new();
        let mut fin = false;
        while !fin {
            let rf = self.conn.read_frame()?;
            match rf.tipo {
                h2::TIPO_SETTINGS if rf.marca == 0 => {
                    self.conn.write_frame(&Frame::new(
                        h2::TIPO_SETTINGS,
                        h2::FLAG_ACK,
                        0,
                        Vec::new(),
                    ))?;
                }
                h2::TIPO_SETTINGS => { /* ACK del servidor: ignorar */ }
                h2::TIPO_PING if rf.marca == 0 => {
                    self.conn.write_frame(&Frame::new(
                        h2::TIPO_PING,
                        h2::FLAG_ACK,
                        0,
                        rf.payload.clone(),
                    ))?;
                }
                h2::TIPO_PING => { /* PING ACK del cliente: ignorar */ }
                h2::TIPO_HEADERS => {
                    stream = rf.stream;
                    let mut pos = 0;
                    while pos < rf.payload.len() {
                        match hpack::decodifica_campo(&rf.payload, pos) {
                            Some((hpack::Campo::Cabecera(n, v), sig)) => {
                                if n == ":path" {
                                    path = v;
                                }
                                pos = sig;
                            }
                            Some((hpack::Campo::SizeUpdate, sig)) => pos = sig,
                            None => break,
                        }
                    }
                }
                h2::TIPO_DATA => {
                    stream = rf.stream;
                    let payload = desenfundar(&rf.payload)?;
                    cuerpo.extend_from_slice(payload);
                    if rf.marca & h2::FLAG_END_STREAM != 0 {
                        fin = true;
                    }
                }
                _ => { /* WINDOW_UPDATE, PRIORITY, etc.: ignorar en v0.1 */ }
            }
        }
        Ok(Peticion {
            stream,
            path,
            cuerpo,
        })
    }

    /// Responde a una petición: HEADERS `:status 200` + content-type, DATA
    /// con el protobuf (END_STREAM), y trailers `grpc-status 0`. Mismo
    /// patrón de frames que `ejecutor_pasos.ana:manda_respuesta`.
    pub fn responder(&mut self, stream: u32, resp: &[u8]) -> Result<(), net::Error> {
        let mut cab = Vec::new();
        cab.extend_from_slice(&hpack::codifica_campo(":status", "200"));
        cab.extend_from_slice(&hpack::codifica_campo("content-type", "application/grpc"));
        let h = Frame::new(h2::TIPO_HEADERS, h2::FLAG_END_HEADERS, stream, cab);
        self.conn.write_frame(&h)?;

        let cuerpo = envolver(resp);
        let d = Frame::new(h2::TIPO_DATA, 0, stream, cuerpo);
        self.conn.write_frame(&d)?;

        let mut trailers = Vec::new();
        trailers.extend_from_slice(&hpack::codifica_campo("grpc-status", "0"));
        let t = Frame::new(
            h2::TIPO_HEADERS,
            h2::FLAG_END_HEADERS | h2::FLAG_END_STREAM,
            stream,
            trailers,
        );
        self.conn.write_frame(&t)?;

        // El único flush explícito de la librería. El servidor puede no
        // volver a leer nunca (el cliente hace su llamada y cierra), así que
        // aquí no vale el flush implícito de `read_exact`: sin esto la
        // respuesta se quedaría en el buffer. Los tres frames salen juntos.
        self.conn.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefijo_y_envoltura() {
        // 1 byte de payload -> prefijo [0,0,0,0,1] + byte.
        assert_eq!(prefijo_grpc(1), [0, 0, 0, 0, 1]);
        assert_eq!(envolver(b"x"), vec![0, 0, 0, 0, 1, b'x']);
        assert_eq!(desenfundar(&envolver(b"hola")).unwrap(), b"hola");
    }

    #[test]
    fn prefijo_24_bits() {
        // longitud > 16 bits.
        let n = 0x01_02_03;
        assert_eq!(prefijo_grpc(n), [0, 0x00, 0x01, 0x02, 0x03]);
    }

    #[test]
    fn desenfundar_corto_falla() {
        assert!(desenfundar(&[0, 1, 2, 3]).is_err());
    }

    // --- issue #4: trailers-only (grpc-status/grpc-message sin DATA) ------

    #[test]
    fn veredicto_error_sin_data() {
        // El bloque de cabeceras que manda un servidor real en una
        // respuesta trailers-only: :status + content-type + grpc-status +
        // grpc-message, todo en el único HEADERS que cierra el stream. Si
        // esto no se leyera, `leer_respuesta` lo trataría como "cerró sin
        // traer mensaje" en vez de como el error 13 que es (issue #4).
        let mut cab = Vec::new();
        cab.extend_from_slice(&hpack::codifica_campo(":status", "200"));
        cab.extend_from_slice(&hpack::codifica_campo("content-type", "application/grpc"));
        cab.extend_from_slice(&hpack::codifica_campo("grpc-status", "13"));
        cab.extend_from_slice(&hpack::codifica_campo(
            "grpc-message",
            "boom: fallo simulado",
        ));
        let v = busca_veredicto(&cab).expect("debe encontrar grpc-status");
        assert_eq!(v.codigo, 13);
        assert_eq!(v.mensaje, "boom: fallo simulado");
    }

    #[test]
    fn veredicto_ok_no_es_error() {
        // Los trailers normales de éxito (grpc-status 0, como manda
        // `ConexionServidor::responder`) siguen sin mensaje: hay veredicto,
        // pero no es un error.
        let mut cab = Vec::new();
        cab.extend_from_slice(&hpack::codifica_campo("grpc-status", "0"));
        let v = busca_veredicto(&cab).expect("debe encontrar grpc-status");
        assert_eq!(v.codigo, 0);
    }

    #[test]
    fn veredicto_ausente_sin_grpc_status() {
        // El HEADERS inicial de una respuesta con cuerpo (:status +
        // content-type, sin grpc-status): no hay veredicto todavía.
        let mut cab = Vec::new();
        cab.extend_from_slice(&hpack::codifica_campo(":status", "200"));
        cab.extend_from_slice(&hpack::codifica_campo("content-type", "application/grpc"));
        assert!(busca_veredicto(&cab).is_none());
    }

    #[test]
    fn grpc_message_percent_decode() {
        assert_eq!(decodifica_grpc_message("hola%20mundo"), "hola mundo");
        assert_eq!(decodifica_grpc_message("sin escapes"), "sin escapes");
        // '%' sin dos hex detrás: se copia literal, no se rompe.
        assert_eq!(decodifica_grpc_message("100% seguro"), "100% seguro");
    }
}
