// HPACK (RFC 7541) — tabla estática completa + Huffman (ver `huffman`).
// **Sin tabla dinámica** en v0.1: todo se codifica como "Literal Header
// Field without Indexing", que no toca la tabla. Al decodificar se aceptan
// todas las representaciones (indexed, literal-with-incremental-indexing,
// literal-without/never-indexing) — pero no se mantiene estado de tabla
// dinámica, igual que ya hacía (e interop-aba) `grpc/hpack.ana` en Ana.
//
// A diferencia de Ana, aquí los nombres/valores decodificados son `String`
// (Rust sí convierte bytes→texto — se evapora anlaco-lang#6).

use crate::huffman;

const STATIC: &[(&str, Option<&str>)] = &[
    ("", None), // índice 0, placeholder
    (":authority", None), // 1
    (":method", Some("GET")), // 2
    (":method", Some("POST")), // 3
    (":path", Some("/")), // 4
    (":path", Some("/index.html")), // 5
    (":scheme", Some("http")), // 6
    (":scheme", Some("https")), // 7
    (":status", Some("200")), // 8
    (":status", Some("204")), // 9
    (":status", Some("206")), // 10
    (":status", Some("304")), // 11
    (":status", Some("400")), // 12
    (":status", Some("404")), // 13
    (":status", Some("500")), // 14
    ("accept-charset", None), // 15
    ("accept-encoding", Some("gzip, deflate")), // 16
    ("accept-language", None), // 17
    ("accept-ranges", None), // 18
    ("accept", None), // 19
    ("access-control-allow-origin", None), // 20
    ("age", None), // 21
    ("allow", None), // 22
    ("authorization", None), // 23
    ("cache-control", None), // 24
    ("content-disposition", None), // 25
    ("content-encoding", None), // 26
    ("content-language", None), // 27
    ("content-length", None), // 28
    ("content-location", None), // 29
    ("content-range", None), // 30
    ("content-type", None), // 31
    ("cookie", None), // 32
    ("date", None), // 33
    ("etag", None), // 34
    ("expect", None), // 35
    ("expires", None), // 36
    ("from", None), // 37
    ("host", None), // 38
    ("if-match", None), // 39
    ("if-modified-since", None), // 40
    ("if-none-match", None), // 41
    ("if-range", None), // 42
    ("if-unmodified-since", None), // 43
    ("last-modified", None), // 44
    ("link", None), // 45
    ("location", None), // 46
    ("max-forwards", None), // 47
    ("proxy-authenticate", None), // 48
    ("proxy-authorization", None), // 49
    ("range", None), // 50
    ("referer", None), // 51
    ("refresh", None), // 52
    ("retry-after", None), // 53
    ("server", None), // 54
    ("set-cookie", None), // 55
    ("strict-transport-security", None), // 56
    ("transfer-encoding", None), // 57
    ("user-agent", None), // 58
    ("vary", None), // 59
    ("via", None), // 60
    ("www-authenticate", None), // 61
];


fn busca_estatica(nombre: &str, valor: &str) -> Option<usize> {
    STATIC.iter().enumerate().skip(1).find_map(|(i, (n, v))| {
        if *n == nombre {
            if let Some(v2) = v {
                if *v2 == valor { return Some(i); }
            }
        }
        None
    })
}

fn busca_estatica_nombre(nombre: &str) -> Option<usize> {
    STATIC.iter().enumerate().skip(1).find(|(_, (n, _))| *n == nombre).map(|(i, _)| i)
}

/// Codificación de enteros con prefijo (RFC 7541 §5.1).
/// `mascara` = 2^bits_prefijo - 1; `patron` = bits fijos (0x80 para indexed,
/// 0x00 para literal without indexing).
pub fn codifica_entero(valor: u64, mascara: u8, patron: u8) -> Vec<u8> {
    let mut out = Vec::new();
    if valor < mascara as u64 {
        out.push(patron | valor as u8);
        return out;
    }
    out.push(patron | mascara);
    let mut resto = valor - mascara as u64;
    while resto > 127 {
        out.push((resto as u8 & 0x7f) | 0x80);
        resto >>= 7;
    }
    out.push(resto as u8);
    out
}

/// Decodifica un entero con prefijo desde `idx`. `mascara` = 2^bits-1.
/// Devuelve (valor, siguiente índice).
pub fn decodifica_entero(datos: &[u8], idx: usize, mascara: u8) -> Option<(u64, usize)> {
    if idx >= datos.len() { return None; }
    let limite = (mascara as u64) + 1;
    let primer = datos[idx] as u64;
    let prefijo = primer % limite;
    if prefijo < mascara as u64 {
        return Some((prefijo, idx + 1));
    }
    let mut total = mascara as u64;
    let mut multiplicador: u64 = 1;
    let mut i = idx + 1;
    loop {
        if i >= datos.len() { return None; }
        let octeto = datos[i] as u64;
        total += (octeto & 0x7f) * multiplicador;
        multiplicador <<= 7;
        i += 1;
        if octeto < 128 { return Some((total, i)); }
    }
}

/// Cadena literal: longitud (con bit H en el prefijo) + bytes. Usa Huffman
/// cuando comprime, igual que un codificador real.
pub fn codifica_cadena(texto: &str) -> Vec<u8> {
    let plano = texto.as_bytes();
    let comprimido = huffman::codifica(plano);
    let (datos, h) = if comprimido.len() < plano.len() {
        (comprimido, 0x80)
    } else {
        (plano.to_vec(), 0x00)
    };
    let mut out = codifica_entero(datos.len() as u64, 0x7f, h);
    out.extend_from_slice(&datos);
    out
}

/// Decodifica una cadena literal; devuelve (bytes, siguiente índice). Si el
/// bit H está puesto, el contenido va Huffman-comprimido.
pub fn decodifica_cadena(datos: &[u8], idx: usize) -> Option<(Vec<u8>, usize)> {
    if idx >= datos.len() { return None; }
    let h_bit = datos[idx] >> 7;
    let (long, sig) = decodifica_entero(datos, idx, 0x7f)?;
    let long = long as usize;
    if sig + long > datos.len() { return None; }
    let crudos = &datos[sig..sig + long];
    let siguiente = sig + long;
    if h_bit == 1 {
        Some((huffman::decodifica(crudos), siguiente))
    } else {
        Some((crudos.to_vec(), siguiente))
    }
}

fn string_de_bytes(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Codifica un campo de cabecera (nombre, valor). Indexed si coincide exacto
/// en la tabla estática; si no, Literal without Indexing (nombre indexado o
/// ambos literales).
pub fn codifica_campo(nombre: &str, valor: &str) -> Vec<u8> {
    if let Some(idx) = busca_estatica(nombre, valor) {
        return codifica_entero(idx as u64, 0x7f, 0x80);
    }
    if let Some(idx) = busca_estatica_nombre(nombre) {
        let mut cab = codifica_entero(idx as u64, 0x0f, 0x00);
        cab.extend_from_slice(&codifica_cadena(valor));
        return cab;
    }
    let mut cab = codifica_entero(0, 0x0f, 0x00);
    cab.extend_from_slice(&codifica_cadena(nombre));
    cab.extend_from_slice(&codifica_cadena(valor));
    cab
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Campo {
    Cabecera(String, String),
    SizeUpdate,
}

/// Decodifica un campo de cabecera desde `idx`. Cubre indexed, literal-with-
/// incremental-indexing (0x40), literal-without/never-indexing (0x00/0x10).
/// 0x20-0x3f (Dynamic Table Size Update) se devuelve como `SizeUpdate`.
pub fn decodifica_campo(datos: &[u8], idx: usize) -> Option<(Campo, usize)> {
    if idx >= datos.len() { return None; }
    let primer = datos[idx];
    if primer >= 0x80 {
        // Indexed Header Field
        let (idx_t, sig) = decodifica_entero(datos, idx, 0x7f)?;
        let (n, v) = STATIC.get(idx_t as usize)?;
        let v = v.clone().unwrap_or_default();
        return Some((Campo::Cabecera(n.to_string(), v.to_string()), sig));
    }
    if primer >= 0x20 && primer < 0x40 {
        // Dynamic Table Size Update — no es un campo.
        let (_, sig) = decodifica_entero(datos, idx, 0x1f)?;
        return Some((Campo::SizeUpdate, sig));
    }
    // 0x40-0x7f: literal with incremental indexing (máscara 63).
    // 0x00-0x1f: literal without/never indexing (máscara 15).
    let mascara = if primer >= 0x40 { 0x3f } else { 0x0f };
    let (idx_t, pos) = decodifica_entero(datos, idx, mascara)?;
    if idx_t == 0 {
        let (nom_b, sig1) = decodifica_cadena(datos, pos)?;
        let (val_b, sig2) = decodifica_cadena(datos, sig1)?;
        return Some((Campo::Cabecera(string_de_bytes(&nom_b), string_de_bytes(&val_b)), sig2));
    }
    let (n, _) = STATIC.get(idx_t as usize)?;
    let (val_b, sig) = decodifica_cadena(datos, pos)?;
    Some((Campo::Cabecera(n.to_string(), string_de_bytes(&val_b)), sig))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Las cabeceras exactas de una petición unaria gRPC (las que manda
    /// motor.ana). Codificar todas y decodificarlas debe dar lo mismo.
    #[test]
    fn hpack_roundtrip_unaria() {
        let campos = [
            (":method", "POST"),
            (":scheme", "http"),
            (":path", "/EjecutorPasos/Invoca"),
            ("content-type", "application/grpc"),
            ("te", "trailers"),
        ];
        let mut buf = Vec::new();
        for (n, v) in campos {
            buf.extend_from_slice(&codifica_campo(n, v));
        }
        let mut pos = 0;
        let mut got = Vec::new();
        while pos < buf.len() {
            let (c, sig) = decodifica_campo(&buf, pos).expect("decode field");
            if let Campo::Cabecera(n, v) = c {
                got.push((n, v));
            }
            pos = sig;
        }
        assert_eq!(got, campos.map(|(n, v)| (n.to_string(), v.to_string())));
    }

    /// Decodifica a mano el patrón "Literal with Incremental Indexing" (0x40)
    /// que usan los clientes gRPC reales (nghttp2/grpc-python) — el que se
    /// descubrió probando contra tráfico real en Ana.
    #[test]
    fn hpack_decodifica_incremental() {
        // 0x40 0x?? : literal-with-incremental-indexing, nombre indexado 4
        // (:path, entry 4) + valor literal "/foo".
        let mut buf = Vec::new();
        buf.extend_from_slice(&codifica_entero(4, 0x3f, 0x40)); // 0x44
        buf.extend_from_slice(&codifica_cadena("/foo"));
        let (c, _) = decodifica_campo(&buf, 0).unwrap();
        assert_eq!(c, Campo::Cabecera(":path".to_string(), "/foo".to_string()));
    }

    #[test]
    fn hpack_indexed_exacto() {
        // :method POST = entrada estática 3 -> 0x83.
        let cod = codifica_campo(":method", "POST");
        assert_eq!(cod, vec![0x83]);
    }
}
