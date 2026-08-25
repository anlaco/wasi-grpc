// Sockets TCP sobre WASI (wasi:sockets, target `wasm32-wasip2`), sobre los
// que se monta el framing HTTP/2 de `h2`. I/O bloqueante: usa
// `blocking_read` / `blocking_write_and_flush` — no hay runtime async.
//
// Los sockets WASI son no-bloqueantes por spec: las operaciones de control
// (bind/listen/accept) pueden devolver `WouldBlock`, así que se espera con
// `subscribe()` + `wasip2::io::poll::poll` antes de reintentar. Verificado
// de punta a punta bajo `wasmtime -S tcp=y -S inherit-network=y` (spike de
// la sesión que originó este proyecto).

use crate::h2;
use wasip2::io::poll::poll;
use wasip2::io::streams::{InputStream, OutputStream, StreamError};
use wasip2::sockets::instance_network::instance_network;
use wasip2::sockets::network::{IpAddressFamily, IpSocketAddress, Ipv4SocketAddress};
use wasip2::sockets::tcp::{TcpSocket, ErrorCode};
use wasip2::sockets::tcp_create_socket::create_tcp_socket;

/// Errores de red. `Wasi` cubre los de sockets; `Closed`/`Eof` de streams;
/// `Msg` para problemas de formato (p.ej. dirección IPv4 malformada).
#[derive(Debug)]
pub enum Error {
    Wasi(ErrorCode),
    Closed,
    Eof,
    Msg(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Wasi(e) => write!(f, "WASI socket error: {e:?}"),
            Error::Closed => write!(f, "stream cerrado"),
            Error::Eof => write!(f, "EOF leyendo frame"),
            Error::Msg(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for Error {}

fn from_stream(e: StreamError) -> Error {
    match e {
        StreamError::Closed => Error::Closed,
        other => Error::Msg(format!("stream: {other:?}")),
    }
}

fn parse_ipv4(s: &str) -> Result<[u8; 4], Error> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return Err(Error::Msg(format!("dirección IPv4 no válida: {s}")));
    }
    let mut o = [0u8; 4];
    for (i, p) in parts.iter().enumerate() {
        o[i] = p.parse().map_err(|_| Error::Msg(format!("octeto no válido: {p}")))?;
    }
    Ok(o)
}

fn ipv4_socket_address(s: &str, port: u16) -> Result<IpSocketAddress, Error> {
    let [a, b, c, d] = parse_ipv4(s)?;
    Ok(IpSocketAddress::Ipv4(Ipv4SocketAddress {
        port,
        address: (a, b, c, d),
    }))
}

/// Espera a que un socket esté listo (para reintentar tras `WouldBlock`).
fn await_ready(s: &TcpSocket) {
    let p = s.subscribe();
    poll(&[&p]);
}

/// Ejecuta una op de control del socket, reintentando tras `WouldBlock`.
fn ctrl<F>(s: &TcpSocket, mut op: F) -> Result<(), ErrorCode>
where
    F: FnMut() -> Result<(), ErrorCode>,
{
    loop {
        match op() {
            Ok(()) => return Ok(()),
            Err(ErrorCode::WouldBlock) => await_ready(s),
            Err(e) => return Err(e),
        }
    }
}

/// Listener TCP sobre WASI.
pub struct TcpListener {
    socket: TcpSocket,
}

impl TcpListener {
    /// Binda y escucha en `addr:port` (IPv4).
    pub fn bind(addr: &str, port: u16) -> Result<Self, Error> {
        let net = instance_network();
        let socket = create_tcp_socket(IpAddressFamily::Ipv4).map_err(Error::Wasi)?;
        let sa = ipv4_socket_address(addr, port)?;
        ctrl(&socket, || socket.start_bind(&net, sa)).map_err(Error::Wasi)?;
        ctrl(&socket, || socket.finish_bind()).map_err(Error::Wasi)?;
        ctrl(&socket, || socket.start_listen()).map_err(Error::Wasi)?;
        ctrl(&socket, || socket.finish_listen()).map_err(Error::Wasi)?;
        Ok(TcpListener { socket })
    }

    /// Acepta una conexión bloqueante. Devuelve un `Conn` listo para
    /// leer/escribir frames HTTP/2.
    pub fn accept(&self) -> Result<Conn, Error> {
        loop {
            await_ready(&self.socket);
            match self.socket.accept() {
                Ok((_sock, is, os)) => return Ok(Conn::new(_sock, is, os)),
                Err(ErrorCode::WouldBlock) => continue,
                Err(e) => return Err(Error::Wasi(e)),
            }
        }
    }
}

/// Abre una conexión TCP cliente a `addr:port` (IPv4).
pub fn connect(addr: &str, port: u16) -> Result<Conn, Error> {
    let net = instance_network();
    let socket = create_tcp_socket(IpAddressFamily::Ipv4).map_err(Error::Wasi)?;
    let sa = ipv4_socket_address(addr, port)?;
    ctrl(&socket, || socket.start_connect(&net, sa)).map_err(Error::Wasi)?;
    // finish_connect devuelve (InputStream, OutputStream).
    let (is, os) = loop {
        match socket.finish_connect() {
            Ok(pair) => break pair,
            Err(ErrorCode::WouldBlock) => {
                await_ready(&socket);
                continue;
            }
            Err(e) => return Err(Error::Wasi(e)),
        }
    };
    Ok(Conn::new(socket, is, os))
}

/// Trozo máximo por escritura. `blocking-write-and-flush` está especificado
/// como «perform a write of up to 4096 bytes, and then flush» (io.wit), y por
/// encima de eso el host puede trapear. El troceo no reabre el problema de
/// Nagle: son segmentos llenos consecutivos, y Nagle solo retiene cuando lo
/// pendiente es menos de un MSS.
const MAX_ESCRITURA: usize = 4096;

/// Buffer de salida: acumula los frames de una misma RPC para que salgan en
/// un solo segmento TCP.
///
/// Sin esto, un `blocking_write_and_flush` por frame deja que Nagle retenga el
/// segundo frame 40 ms esperando el ACK retardado del par — dos veces por RPC
/// unaria (issue #1). WASI p2 no expone `TCP_NODELAY` (la interfaz `tcp` solo
/// da keep-alive, hop-limit y tamaños de buffer), así que la única salida es
/// no darle a Nagle nada que retener.
///
/// No depende de WASI a propósito: así se puede probar en nativo con un
/// sumidero de mentira que cuente cuántas escrituras salen.
#[derive(Default)]
pub(crate) struct Salida {
    buf: Vec<u8>,
}

impl Salida {
    fn encola(&mut self, datos: &[u8]) {
        self.buf.extend_from_slice(datos);
    }

    fn vacia(&self) -> bool {
        self.buf.is_empty()
    }

    /// Entrega lo encolado en trozos de `MAX_ESCRITURA` como mucho y deja el
    /// buffer vacío. Con un buffer vacío no llama a `escribe` ni una vez.
    ///
    /// El buffer se vacía aunque `escribe` falle: si la escritura se rompió,
    /// esos bytes ya no valen — reintentarlos en el siguiente flush metería
    /// basura a medio frame en la conexión.
    fn drena<F>(&mut self, mut escribe: F) -> Result<(), Error>
    where
        F: FnMut(&[u8]) -> Result<(), Error>,
    {
        let buf = std::mem::take(&mut self.buf);
        for trozo in buf.chunks(MAX_ESCRITURA) {
            escribe(trozo)?;
        }
        Ok(())
    }
}

/// Conexión TCP bufferizada sobre WASI: lee frames HTTP/2 sin asumir que un
/// `blocking_read` trae un frame completo (la red puede partir/juntar
/// envíos). Port del patrón de `grpc/conexion.ana`.
///
/// **El orden de los campos importa.** Rust destruye los campos en orden de
/// declaración, y WASI rechaza soltar un socket que aún tenga recursos hijos
/// vivos (`resource has children`, trampa en tiempo de ejecución). Los
/// streams son hijos del socket, así que van declarados *antes* que él para
/// que se destruyan primero. No reordenar.
pub struct Conn {
    buf: Vec<u8>,  // bytes ya leídos pero aún no consumidos
    out: Salida,   // bytes escritos pero aún no enviados
    is: InputStream,
    os: OutputStream,
    _socket: TcpSocket, // último: sus streams hijos deben morir antes
}

impl Conn {
    fn new(socket: TcpSocket, is: InputStream, os: OutputStream) -> Self {
        Conn { buf: Vec::new(), out: Salida::default(), is, os, _socket: socket }
    }

    /// Lee exactamente `n` bytes, juntando del buffer y de `blocking_read`.
    ///
    /// **Suelta lo escrito antes de bloquearse.** Es el flush implícito en el
    /// que se apoya todo lo demás: nadie puede quedarse esperando una
    /// respuesta a bytes que todavía tiene encolados, así que el camino normal
    /// (escribir, luego leer) no necesita acordarse de llamar a `flush` y no
    /// hay forma de meter un interbloqueo por olvido. No quitar.
    pub fn read_exact(&mut self, n: usize) -> Result<Vec<u8>, Error> {
        self.flush()?;
        while self.buf.len() < n {
            let mas = self
                .is
                .blocking_read((n - self.buf.len()) as u64)
                .map_err(from_stream)?;
            if mas.is_empty() {
                return Err(Error::Eof);
            }
            self.buf.extend_from_slice(&mas);
        }
        let datos: Vec<u8> = self.buf.drain(..n).collect();
        Ok(datos)
    }

    /// **Encola** para enviar: no toca el socket todavía. Los bytes salen en
    /// el siguiente `flush`, que hace por su cuenta cualquier `read_exact`.
    ///
    /// Encolar en vez de escribir es lo que arregla el issue #1: los frames de
    /// una misma RPC salen en un solo segmento y Nagle no tiene nada que
    /// retener. Si esto vuelve a escribir directo, vuelven los 40 ms.
    pub fn write_all(&mut self, datos: &[u8]) -> Result<(), Error> {
        self.out.encola(datos);
        Ok(())
    }

    /// Manda de verdad lo encolado. Solo hace falta llamarlo a mano cuando se
    /// escribe algo y no se va a leer después (el caso del servidor: responde
    /// y puede que el cliente cierre sin más).
    pub fn flush(&mut self) -> Result<(), Error> {
        if self.out.vacia() {
            return Ok(());
        }
        let os = &self.os;
        self.out
            .drena(|trozo| os.blocking_write_and_flush(trozo).map_err(from_stream))
    }

    /// Lee un frame HTTP/2 completo (cabecera 9B + payload).
    pub fn read_frame(&mut self) -> Result<h2::Frame, Error> {
        let cab = self.read_exact(9)?;
        let mut cab_arr = [0u8; 9];
        cab_arr.copy_from_slice(&cab);
        let mut frame = h2::Frame::parse_header(&cab_arr);
        if frame.longitud == 0 {
            return Ok(frame);
        }
        frame.payload = self.read_exact(frame.longitud as usize)?;
        Ok(frame)
    }

    /// Escribe un frame HTTP/2 completo.
    pub fn write_frame(&mut self, frame: &h2::Frame) -> Result<(), Error> {
        self.write_all(&frame.a_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sumidero de mentira: se queda con cada trozo que le pasa `drena`, para
    /// poder contar **cuántas escrituras** salen, no solo qué bytes.
    fn recoge(salida: &mut Salida) -> Vec<Vec<u8>> {
        let mut trozos = Vec::new();
        salida
            .drena(|t| {
                trozos.push(t.to_vec());
                Ok(())
            })
            .unwrap();
        trozos
    }

    #[test]
    fn los_frames_de_una_rpc_salen_en_una_sola_escritura() {
        // La política del issue #1: HEADERS + DATA + trailers encolados salen
        // en UN write. Se pone rojo si se trocea de más o se pierde el orden.
        //
        // Lo que este test NO puede ver es que `Conn::write_all` siga usando
        // el buffer: `Conn` envuelve streams WASI y no se instancia en
        // nativo. Ese camino lo vigila la ronda 4 de `verifica.sh`, y se la
        // ha visto en rojo (82,177 ms/RPC) devolviendo `write_all` a escribir
        // directo. Las dos hacen falta.
        let mut s = Salida::default();
        s.encola(b"HEADERS");
        s.encola(b"DATA");
        s.encola(b"TRAILERS");
        let trozos = recoge(&mut s);
        assert_eq!(trozos.len(), 1, "un write por RPC, no uno por frame");
        assert_eq!(trozos[0], b"HEADERSDATATRAILERS");
        assert!(s.vacia(), "drena deja el buffer vacío");
    }

    #[test]
    fn trocea_a_4096_lo_que_no_cabe() {
        // `blocking-write-and-flush` está especificado hasta 4096 bytes.
        let mut s = Salida::default();
        s.encola(&vec![7u8; 10_000]);
        let trozos = recoge(&mut s);
        let tam: Vec<usize> = trozos.iter().map(|t| t.len()).collect();
        assert_eq!(tam, vec![4096, 4096, 1808]);
        assert!(trozos.iter().all(|t| t.iter().all(|&b| b == 7)));
    }

    #[test]
    fn buffer_vacio_no_escribe_nada() {
        // Ni un segmento vacío al socket cuando no hay nada pendiente.
        let mut s = Salida::default();
        assert!(s.vacia());
        assert_eq!(recoge(&mut s).len(), 0);
    }

    #[test]
    fn parse_ipv4_ok() {
        assert_eq!(parse_ipv4("127.0.0.1").unwrap(), [127, 0, 0, 1]);
        assert_eq!(parse_ipv4("0.0.0.0").unwrap(), [0, 0, 0, 0]);
        assert!(parse_ipv4("127.0.1").is_err());
        assert!(parse_ipv4("a.b.c.d").is_err());
    }
}