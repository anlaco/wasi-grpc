// Framing de HTTP/2 (RFC 9113). Cabecera de frame: 9 bytes — longitud de
// 24 bits, tipo (1B), marca/flags (1B), id de stream de 31 bits (el bit alto
// del cuarto byte es reservado y siempre 0). Port de `grpc/http2.ana`,
// aquí con operaciones de bits en vez de `cociente`/`resto`.

/// Preface de conexión del cliente (24 bytes). RFC 9113 §3.4.
pub const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

// Tipos de frame (RFC 9113 §6).
pub const TIPO_DATA: u8 = 0;
pub const TIPO_HEADERS: u8 = 1;
pub const TIPO_PRIORITY: u8 = 2;
pub const TIPO_RST_STREAM: u8 = 3;
pub const TIPO_SETTINGS: u8 = 4;
pub const TIPO_PING: u8 = 6;
pub const TIPO_GOAWAY: u8 = 7;
pub const TIPO_WINDOW_UPDATE: u8 = 8;
pub const TIPO_CONTINUATION: u8 = 9;

// Flags usados.
pub const FLAG_END_STREAM: u8 = 0x01;
pub const FLAG_ACK: u8 = 0x01; // para SETTINGS y PING — mismo bit, distinto frame
pub const FLAG_END_HEADERS: u8 = 0x04;
pub const FLAG_PADDED: u8 = 0x08;

/// Un frame HTTP/2. `longitud` es la del payload (máx 2^24-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub longitud: u32,
    pub tipo: u8,
    pub marca: u8,
    pub stream: u32,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(tipo: u8, marca: u8, stream: u32, payload: Vec<u8>) -> Self {
        let longitud = payload.len() as u32;
        Frame { longitud, tipo, marca, stream, payload }
    }

    /// Serializa la cabecera de 9 bytes (sin el payload).
    pub fn cabecera_bytes(&self) -> [u8; 9] {
        let l = self.longitud;
        let s = self.stream & 0x7fff_ffff;
        [
            (l >> 16) as u8,
            (l >> 8) as u8,
            l as u8,
            self.tipo,
            self.marca,
            (s >> 24) as u8,
            (s >> 16) as u8,
            (s >> 8) as u8,
            s as u8,
        ]
    }

    /// Parsea una cabecera de 9 bytes. Devuelve un `Frame` con payload vacío
    /// (el llamante debe leer `longitud` bytes aparte para el payload).
    pub fn parse_header(cab: &[u8; 9]) -> Self {
        let longitud = ((cab[0] as u32) << 16) | ((cab[1] as u32) << 8) | cab[2] as u32;
        let tipo = cab[3];
        let marca = cab[4];
        let stream = (((cab[5] as u32) << 24) | ((cab[6] as u32) << 16)
            | ((cab[7] as u32) << 8) | cab[8] as u32) & 0x7fff_ffff;
        Frame { longitud, tipo, marca, stream, payload: Vec::new() }
    }

    /// Serializa el frame completo (cabecera + payload) en un solo `Vec`.
    pub fn a_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(9 + self.payload.len());
        out.extend_from_slice(&self.cabecera_bytes());
        out.extend_from_slice(&self.payload);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabecera_roundtrip() {
        let f = Frame::new(TIPO_HEADERS, FLAG_END_HEADERS | FLAG_END_STREAM, 3, vec![0xaa, 0xbb, 0xcc]);
        let cab = f.cabecera_bytes();
        // longitud 3, tipo 1, marca 5, stream 3
        assert_eq!(cab, [0, 0, 3, 1, 5, 0, 0, 0, 3]);
        let parsed = Frame::parse_header(&cab);
        assert_eq!(parsed.longitud, 3);
        assert_eq!(parsed.tipo, TIPO_HEADERS);
        assert_eq!(parsed.marca, FLAG_END_HEADERS | FLAG_END_STREAM);
        assert_eq!(parsed.stream, 3);
    }

    #[test]
    fn longitud_24_bits() {
        // longitud que no cabe en 16 bits: 65536 + 256 + 1 = 65793
        let f = Frame::new(TIPO_DATA, 0, 1, Vec::new());
        let mut f = f;
        f.longitud = 0x01_01_01; // 65793
        let cab = f.cabecera_bytes();
        assert_eq!(cab, [0x01, 0x01, 0x01, TIPO_DATA, 0, 0, 0, 0, 1]);
        assert_eq!(Frame::parse_header(&cab).longitud, 0x01_01_01);
    }

    #[test]
    fn preface_es_24_bytes() {
        assert_eq!(PREFACE.len(), 24);
        assert_eq!(PREFACE, b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");
    }

    #[test]
    fn frame_completo_a_bytes() {
        let f = Frame::new(TIPO_SETTINGS, 0, 0, vec![0x00, 0x0a, 0x00, 0x00]);
        let bytes = f.a_bytes();
        assert_eq!(bytes.len(), 13);
        // cabecera: long 4, tipo 4, marca 0, stream 0
        assert_eq!(&bytes[..9], &[0, 0, 4, TIPO_SETTINGS, 0, 0, 0, 0, 0]);
        assert_eq!(&bytes[9..], &[0x00, 0x0a, 0x00, 0x00]);
    }
}