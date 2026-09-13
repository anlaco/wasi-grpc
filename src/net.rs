// Sockets TCP sobre WASI (wasi:sockets, target `wasm32-wasip2`), sobre los
// que se monta el framing HTTP/2 de `h2`. I/O bloqueante sin runtime async,
// pero **sin las variantes `blocking_*` de wasmtime**: esas abortan el guest
// tras diez despertares espurios seguidos, y en Windows ocurre. La espera la
// hacen `read_some` y `Sink::flush` con `subscribe()` + `poll`, sin tope.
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
use wasip2::sockets::tcp::{ErrorCode, TcpSocket};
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
        o[i] = p
            .parse()
            .map_err(|_| Error::Msg(format!("octeto no válido: {p}")))?;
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

/// A destination `OutputBuffer::drain` can push bytes into. Abstracts over
/// `wasi:io/streams` `output-stream` so `OutputBuffer` stays testable in
/// native code without a real WASI stream — see the unit tests below.
pub(crate) trait Sink {
    /// Bytes `write` may accept right now without blocking. `Ok(0)` means
    /// the caller must call `wait_ready` before retrying.
    fn check_write(&self) -> Result<usize, Error>;
    /// Write without flushing. Precondition: `data.len()` is at most the
    /// last value `check_write` returned.
    fn write(&self, data: &[u8]) -> Result<(), Error>;
    /// Blocks until `check_write` would return more than 0.
    fn wait_ready(&self);
    /// Starts flushing everything written since the last flush, without
    /// waiting for it to complete.
    fn start_flush(&self) -> Result<(), Error>;
    /// Flushes everything written since the last flush, once, and blocks
    /// until it completes.
    ///
    /// **Not `blocking_flush`.** wasmtime's `blocking_flush` waits with
    /// `write_ready`, which traps with `max blocking attempts exceeded` after
    /// ten wake-ups that find the stream still not writable
    /// (`wasmtime-wasi-io` 47, `streams.rs`, `MAX_BLOCKING_ATTEMPTS`). A
    /// readiness notification may be spurious — the code there says so — and
    /// on Windows ten in a row happen often enough to take a guest down at
    /// random (anvil's `ci-windows`). So the wait is ours: start the flush,
    /// then poll until `check_write` opens, with no cap on spurious wakes.
    fn flush(&self) -> Result<(), Error> {
        self.start_flush()?;
        loop {
            match self.check_write()? {
                0 => self.wait_ready(),
                _ => return Ok(()),
            }
        }
    }
}

/// A source `read_some` can pull bytes from. Abstracts over
/// `wasi:io/streams` `input-stream` for the same reason `Sink` abstracts
/// over the output side: so the waiting logic can be tested in native code.
pub(crate) trait Source {
    /// Bytes available right now, up to `max`, without blocking. An empty
    /// result means nothing is ready yet — not end of stream, which is
    /// `Err(Error::Closed)`.
    fn read(&self, max: usize) -> Result<Vec<u8>, Error>;
    /// Blocks until `read` may have something to return. May wake early.
    fn wait_ready(&self);
}

/// Reads at least one byte, waiting as long as it takes.
///
/// **Not `blocking_read`.** wasmtime's `blocking_read` traps with `max
/// blocking attempts exceeded` after ten wake-ups whose read comes back
/// empty (`wasmtime-wasi-io` 47, `streams.rs`). Those wake-ups may be
/// spurious, and on Windows ten in a row happen often enough to kill the
/// guest mid-RPC — anvil's embedded executor trapped that way on
/// `windows-latest`, intermittently. An empty read here just waits again.
fn read_some(src: &impl Source, max: usize) -> Result<Vec<u8>, Error> {
    loop {
        let data = src.read(max)?;
        if !data.is_empty() {
            return Ok(data);
        }
        src.wait_ready();
    }
}

impl Source for &InputStream {
    fn read(&self, max: usize) -> Result<Vec<u8>, Error> {
        InputStream::read(self, max as u64).map_err(from_stream)
    }

    fn wait_ready(&self) {
        let p = self.subscribe();
        poll(&[&p]);
    }
}

impl Sink for &OutputStream {
    fn check_write(&self) -> Result<usize, Error> {
        OutputStream::check_write(*self)
            .map(|n| n as usize)
            .map_err(from_stream)
    }

    fn write(&self, data: &[u8]) -> Result<(), Error> {
        OutputStream::write(*self, data).map_err(from_stream)
    }

    fn wait_ready(&self) {
        let p = self.subscribe();
        poll(&[&p]);
    }

    fn start_flush(&self) -> Result<(), Error> {
        OutputStream::flush(self).map_err(from_stream)
    }
}

/// Output buffer: accumulates the frames of one RPC so they leave as a
/// single TCP segment.
///
/// Without this, one `blocking_write_and_flush` per frame lets Nagle hold
/// the second frame for ~40 ms waiting on the peer's delayed ACK — twice per
/// unary RPC (issue #1). WASI p2 doesn't expose `TCP_NODELAY` (its `tcp`
/// interface only gives keep-alive, hop-limit and buffer sizes), so the only
/// way out is to never give Nagle anything to hold.
///
/// Doesn't depend on WASI on purpose: that's what lets it be tested in
/// native code, against a fake `Sink` that counts how many writes and
/// flushes actually happen.
#[derive(Default)]
pub(crate) struct OutputBuffer {
    buf: Vec<u8>,
}

impl OutputBuffer {
    fn queue(&mut self, data: &[u8]) {
        self.buf.extend_from_slice(data);
    }

    #[cfg(test)]
    fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Flushes everything queued, in as many `Sink::write` calls as
    /// `check_write` permits, ending in a single `Sink::flush`. Leaves the
    /// buffer empty. With an empty buffer, never touches `sink` at all.
    ///
    /// **One flush per drain, not one per chunk, is the fix for issue #2.**
    /// A prior version chunked to a fixed 4096 bytes and called
    /// `blocking_write_and_flush` — write-and-flush — per chunk. Each of
    /// those flushes pushes its chunk out and blocks until it lands, so the
    /// next chunk goes out with the previous one still unacked and under a
    /// full segment from Nagle's point of view: exactly the condition Nagle
    /// holds a segment for, ~40 ms per gap. Chunking by whatever
    /// `check_write` currently permits and flushing only once means every
    /// chunk after the first reaches the socket before any flush is
    /// requested, so the kernel sees one write to coalesce, not several
    /// separated by a flush each.
    ///
    /// The buffer is cleared even if `write` or `flush` fails: if the write
    /// broke partway, those bytes are no longer valid — retrying them on the
    /// next drain would splice garbage into a half-sent frame.
    fn drain(&mut self, sink: &impl Sink) -> Result<(), Error> {
        let buf = std::mem::take(&mut self.buf);
        if buf.is_empty() {
            return Ok(());
        }
        let mut rest = &buf[..];
        while !rest.is_empty() {
            let allowed = loop {
                match sink.check_write()? {
                    0 => sink.wait_ready(),
                    n => break n,
                }
            };
            let n = allowed.min(rest.len());
            sink.write(&rest[..n])?;
            rest = &rest[n..];
        }
        sink.flush()
    }
}

/// Conexión TCP bufferizada sobre WASI: lee frames HTTP/2 sin asumir que un
/// `read_some` trae un frame completo (la red puede partir/juntar
/// envíos). Port del patrón de `grpc/conexion.ana`.
///
/// **El orden de los campos importa.** Rust destruye los campos en orden de
/// declaración, y WASI rechaza soltar un socket que aún tenga recursos hijos
/// vivos (`resource has children`, trampa en tiempo de ejecución). Los
/// streams son hijos del socket, así que van declarados *antes* que él para
/// que se destruyan primero. No reordenar.
pub struct Conn {
    buf: Vec<u8>,      // bytes ya leídos pero aún no consumidos
    out: OutputBuffer, // bytes escritos pero aún no enviados
    is: InputStream,
    os: OutputStream,
    _socket: TcpSocket, // último: sus streams hijos deben morir antes
}

impl Conn {
    fn new(socket: TcpSocket, is: InputStream, os: OutputStream) -> Self {
        Conn {
            buf: Vec::new(),
            out: OutputBuffer::default(),
            is,
            os,
            _socket: socket,
        }
    }

    /// Lee exactamente `n` bytes, juntando del buffer y de `read_some`.
    ///
    /// **Suelta lo escrito antes de bloquearse.** Es el flush implícito en el
    /// que se apoya todo lo demás: nadie puede quedarse esperando una
    /// respuesta a bytes que todavía tiene encolados, así que el camino normal
    /// (escribir, luego leer) no necesita acordarse de llamar a `flush` y no
    /// hay forma de meter un interbloqueo por olvido. No quitar.
    pub fn read_exact(&mut self, n: usize) -> Result<Vec<u8>, Error> {
        self.flush()?;
        while self.buf.len() < n {
            let mas = read_some(&&self.is, n - self.buf.len())?;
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
        self.out.queue(datos);
        Ok(())
    }

    /// Manda de verdad lo encolado. Solo hace falta llamarlo a mano cuando se
    /// escribe algo y no se va a leer después (el caso del servidor: responde
    /// y puede que el cliente cierre sin más).
    pub fn flush(&mut self) -> Result<(), Error> {
        self.out.drain(&&self.os)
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
    use std::cell::RefCell;

    /// Fake `Sink`: records every chunk passed to `write`, how many times
    /// `flush` was called, and hands out `check_write` in fixed-size
    /// permits — so a test can see both what `OutputBuffer::drain` sends and
    /// how it's grouped into flushes, without touching a real WASI stream.
    struct FakeSink {
        permit: usize,
        chunks: RefCell<Vec<Vec<u8>>>,
        flushes: RefCell<u32>,
    }

    impl FakeSink {
        fn new(permit: usize) -> Self {
            FakeSink {
                permit,
                chunks: RefCell::new(Vec::new()),
                flushes: RefCell::new(0),
            }
        }
    }

    impl Sink for FakeSink {
        fn check_write(&self) -> Result<usize, Error> {
            Ok(self.permit)
        }

        fn write(&self, data: &[u8]) -> Result<(), Error> {
            self.chunks.borrow_mut().push(data.to_vec());
            Ok(())
        }

        fn wait_ready(&self) {
            unreachable!("check_write siempre da permit > 0 en este fake");
        }

        fn start_flush(&self) -> Result<(), Error> {
            *self.flushes.borrow_mut() += 1;
            Ok(())
        }
    }

    /// A `Source` that answers empty `spurious` times — a wake-up that found
    /// nothing, as a readiness notification may be — before handing over
    /// `data`. Counts how many times it was waited on.
    struct SpuriousSource {
        spurious: RefCell<u32>,
        data: Vec<u8>,
        waits: RefCell<u32>,
    }

    impl Source for SpuriousSource {
        fn read(&self, max: usize) -> Result<Vec<u8>, Error> {
            let mut left = self.spurious.borrow_mut();
            if *left > 0 {
                *left -= 1;
                return Ok(Vec::new());
            }
            Ok(self.data[..max.min(self.data.len())].to_vec())
        }

        fn wait_ready(&self) {
            *self.waits.borrow_mut() += 1;
        }
    }

    /// A `Sink` whose flush takes `spurious` wake-ups to finish: `check_write`
    /// stays at 0 that many times after `start_flush`.
    struct SlowFlushSink {
        spurious: RefCell<u32>,
        waits: RefCell<u32>,
    }

    impl Sink for SlowFlushSink {
        fn check_write(&self) -> Result<usize, Error> {
            let mut left = self.spurious.borrow_mut();
            if *left > 0 {
                *left -= 1;
                return Ok(0);
            }
            Ok(4096)
        }

        fn write(&self, _data: &[u8]) -> Result<(), Error> {
            Ok(())
        }

        fn wait_ready(&self) {
            *self.waits.borrow_mut() += 1;
        }

        fn start_flush(&self) -> Result<(), Error> {
            Ok(())
        }
    }

    #[test]
    fn a_read_survives_any_number_of_spurious_wake_ups() {
        // wasmtime's blocking_read gives up and traps after ten of these; on
        // Windows the embedded executor died that way at random. Fifty is
        // well past that cap, and must still end in the data.
        let src = SpuriousSource {
            spurious: RefCell::new(50),
            data: b"frame".to_vec(),
            waits: RefCell::new(0),
        };
        assert_eq!(read_some(&src, 64).unwrap(), b"frame");
        assert_eq!(*src.waits.borrow(), 50, "one wait per empty read");
    }

    #[test]
    fn a_closed_source_is_an_error_not_an_endless_wait() {
        struct Closed;
        impl Source for Closed {
            fn read(&self, _max: usize) -> Result<Vec<u8>, Error> {
                Err(Error::Closed)
            }
            fn wait_ready(&self) {
                unreachable!("a closed stream must not be waited on");
            }
        }
        assert!(matches!(read_some(&Closed, 9), Err(Error::Closed)));
    }

    #[test]
    fn a_flush_survives_any_number_of_spurious_wake_ups() {
        // blocking_flush waits through write_ready, which has the same cap
        // of ten as blocking_read.
        let sink = SlowFlushSink {
            spurious: RefCell::new(50),
            waits: RefCell::new(0),
        };
        sink.flush().unwrap();
        assert_eq!(*sink.waits.borrow(), 50);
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
        let mut s = OutputBuffer::default();
        s.queue(b"HEADERS");
        s.queue(b"DATA");
        s.queue(b"TRAILERS");
        let sink = FakeSink::new(4096);
        s.drain(&sink).unwrap();
        let chunks = sink.chunks.into_inner();
        assert_eq!(chunks.len(), 1, "un write por RPC, no uno por frame");
        assert_eq!(chunks[0], b"HEADERSDATATRAILERS");
        assert!(s.is_empty(), "drain deja el buffer vacío");
    }

    #[test]
    fn trocea_lo_que_no_cabe_en_un_permit() {
        // Con un host que solo admite 4096 bytes por `write` (el límite real
        // de `blocking-write-and-flush`), un buffer más grande se manda en
        // varios `write`... pero con un único `flush` al final: ver el
        // siguiente test.
        let mut s = OutputBuffer::default();
        s.queue(&vec![7u8; 10_000]);
        let sink = FakeSink::new(4096);
        s.drain(&sink).unwrap();
        let chunks = sink.chunks.into_inner();
        let tam: Vec<usize> = chunks.iter().map(|c| c.len()).collect();
        assert_eq!(tam, vec![4096, 4096, 1808]);
        assert!(chunks.iter().all(|c| c.iter().all(|&b| b == 7)));
    }

    #[test]
    fn single_flush_even_when_chunked() {
        // El arreglo real del issue #2: un buffer de 10 KB con un permit de
        // 4096 se trocea en varios `write`, pero solo se pide **un** flush.
        // Con el código anterior (un `blocking_write_and_flush` — write y
        // flush juntos — por trozo) esto daba 3 flushes, no 1: eso es lo que
        // le daba a Nagle un hueco para retener cada trozo salvo el primero.
        // Este test se pone en rojo si `drain` vuelve a flushear por trozo.
        let mut s = OutputBuffer::default();
        s.queue(&vec![7u8; 10_000]);
        let sink = FakeSink::new(4096);
        s.drain(&sink).unwrap();
        assert_eq!(sink.chunks.borrow().len(), 3, "sigue troceando en 3 writes");
        assert_eq!(
            *sink.flushes.borrow(),
            1,
            "un solo flush para todo el buffer, no uno por trozo"
        );
    }

    #[test]
    fn buffer_vacio_no_escribe_nada() {
        // Ni un segmento vacío al socket, ni un flush, cuando no hay nada
        // pendiente.
        let mut s = OutputBuffer::default();
        assert!(s.is_empty());
        let sink = FakeSink::new(4096);
        s.drain(&sink).unwrap();
        assert_eq!(sink.chunks.into_inner().len(), 0);
        assert_eq!(*sink.flushes.borrow(), 0);
    }

    #[test]
    fn parse_ipv4_ok() {
        assert_eq!(parse_ipv4("127.0.0.1").unwrap(), [127, 0, 0, 1]);
        assert_eq!(parse_ipv4("0.0.0.0").unwrap(), [0, 0, 0, 0]);
        assert!(parse_ipv4("127.0.1").is_err());
        assert!(parse_ipv4("a.b.c.d").is_err());
    }
}
