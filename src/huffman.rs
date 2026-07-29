// Huffman de HPACK (RFC 7541 Apéndice B) — 257 símbolos (0-255 más EOS=256).
// Tabla extraída del texto del RFC; verificada en su origen (Ana,
// grpc/huffman.ana) de dos formas: (1) sin colisiones de prefijo entre los
// 257 códigos; (2) codificar "www.example.com" da exactamente
// f1e3c2e5f23a6ba0ab90f4ff (ejemplo oficial del RFC, Apéndice C.4.1).
// Ese mismo test se mantiene aquí (ver `huffman_rfc_example`).

pub struct Entrada {
    pub simbolo: u16,
    pub codigo: u32,
    pub bits: u8,
}

pub const HUFFMAN: &[Entrada] = &[
    Entrada { simbolo: 0, codigo: 8184, bits: 13 },
    Entrada { simbolo: 1, codigo: 8388568, bits: 23 },
    Entrada { simbolo: 2, codigo: 268435426, bits: 28 },
    Entrada { simbolo: 3, codigo: 268435427, bits: 28 },
    Entrada { simbolo: 4, codigo: 268435428, bits: 28 },
    Entrada { simbolo: 5, codigo: 268435429, bits: 28 },
    Entrada { simbolo: 6, codigo: 268435430, bits: 28 },
    Entrada { simbolo: 7, codigo: 268435431, bits: 28 },
    Entrada { simbolo: 8, codigo: 268435432, bits: 28 },
    Entrada { simbolo: 9, codigo: 16777194, bits: 24 },
    Entrada { simbolo: 10, codigo: 1073741820, bits: 30 },
    Entrada { simbolo: 11, codigo: 268435433, bits: 28 },
    Entrada { simbolo: 12, codigo: 268435434, bits: 28 },
    Entrada { simbolo: 13, codigo: 1073741821, bits: 30 },
    Entrada { simbolo: 14, codigo: 268435435, bits: 28 },
    Entrada { simbolo: 15, codigo: 268435436, bits: 28 },
    Entrada { simbolo: 16, codigo: 268435437, bits: 28 },
    Entrada { simbolo: 17, codigo: 268435438, bits: 28 },
    Entrada { simbolo: 18, codigo: 268435439, bits: 28 },
    Entrada { simbolo: 19, codigo: 268435440, bits: 28 },
    Entrada { simbolo: 20, codigo: 268435441, bits: 28 },
    Entrada { simbolo: 21, codigo: 268435442, bits: 28 },
    Entrada { simbolo: 22, codigo: 1073741822, bits: 30 },
    Entrada { simbolo: 23, codigo: 268435443, bits: 28 },
    Entrada { simbolo: 24, codigo: 268435444, bits: 28 },
    Entrada { simbolo: 25, codigo: 268435445, bits: 28 },
    Entrada { simbolo: 26, codigo: 268435446, bits: 28 },
    Entrada { simbolo: 27, codigo: 268435447, bits: 28 },
    Entrada { simbolo: 28, codigo: 268435448, bits: 28 },
    Entrada { simbolo: 29, codigo: 268435449, bits: 28 },
    Entrada { simbolo: 30, codigo: 268435450, bits: 28 },
    Entrada { simbolo: 31, codigo: 268435451, bits: 28 },
    Entrada { simbolo: 32, codigo: 20, bits: 6 },
    Entrada { simbolo: 33, codigo: 1016, bits: 10 },
    Entrada { simbolo: 34, codigo: 1017, bits: 10 },
    Entrada { simbolo: 35, codigo: 4090, bits: 12 },
    Entrada { simbolo: 36, codigo: 8185, bits: 13 },
    Entrada { simbolo: 37, codigo: 21, bits: 6 },
    Entrada { simbolo: 38, codigo: 248, bits: 8 },
    Entrada { simbolo: 39, codigo: 2042, bits: 11 },
    Entrada { simbolo: 40, codigo: 1018, bits: 10 },
    Entrada { simbolo: 41, codigo: 1019, bits: 10 },
    Entrada { simbolo: 42, codigo: 249, bits: 8 },
    Entrada { simbolo: 43, codigo: 2043, bits: 11 },
    Entrada { simbolo: 44, codigo: 250, bits: 8 },
    Entrada { simbolo: 45, codigo: 22, bits: 6 },
    Entrada { simbolo: 46, codigo: 23, bits: 6 },
    Entrada { simbolo: 47, codigo: 24, bits: 6 },
    Entrada { simbolo: 48, codigo: 0, bits: 5 },
    Entrada { simbolo: 49, codigo: 1, bits: 5 },
    Entrada { simbolo: 50, codigo: 2, bits: 5 },
    Entrada { simbolo: 51, codigo: 25, bits: 6 },
    Entrada { simbolo: 52, codigo: 26, bits: 6 },
    Entrada { simbolo: 53, codigo: 27, bits: 6 },
    Entrada { simbolo: 54, codigo: 28, bits: 6 },
    Entrada { simbolo: 55, codigo: 29, bits: 6 },
    Entrada { simbolo: 56, codigo: 30, bits: 6 },
    Entrada { simbolo: 57, codigo: 31, bits: 6 },
    Entrada { simbolo: 58, codigo: 92, bits: 7 },
    Entrada { simbolo: 59, codigo: 251, bits: 8 },
    Entrada { simbolo: 60, codigo: 32764, bits: 15 },
    Entrada { simbolo: 61, codigo: 32, bits: 6 },
    Entrada { simbolo: 62, codigo: 4091, bits: 12 },
    Entrada { simbolo: 63, codigo: 1020, bits: 10 },
    Entrada { simbolo: 64, codigo: 8186, bits: 13 },
    Entrada { simbolo: 65, codigo: 33, bits: 6 },
    Entrada { simbolo: 66, codigo: 93, bits: 7 },
    Entrada { simbolo: 67, codigo: 94, bits: 7 },
    Entrada { simbolo: 68, codigo: 95, bits: 7 },
    Entrada { simbolo: 69, codigo: 96, bits: 7 },
    Entrada { simbolo: 70, codigo: 97, bits: 7 },
    Entrada { simbolo: 71, codigo: 98, bits: 7 },
    Entrada { simbolo: 72, codigo: 99, bits: 7 },
    Entrada { simbolo: 73, codigo: 100, bits: 7 },
    Entrada { simbolo: 74, codigo: 101, bits: 7 },
    Entrada { simbolo: 75, codigo: 102, bits: 7 },
    Entrada { simbolo: 76, codigo: 103, bits: 7 },
    Entrada { simbolo: 77, codigo: 104, bits: 7 },
    Entrada { simbolo: 78, codigo: 105, bits: 7 },
    Entrada { simbolo: 79, codigo: 106, bits: 7 },
    Entrada { simbolo: 80, codigo: 107, bits: 7 },
    Entrada { simbolo: 81, codigo: 108, bits: 7 },
    Entrada { simbolo: 82, codigo: 109, bits: 7 },
    Entrada { simbolo: 83, codigo: 110, bits: 7 },
    Entrada { simbolo: 84, codigo: 111, bits: 7 },
    Entrada { simbolo: 85, codigo: 112, bits: 7 },
    Entrada { simbolo: 86, codigo: 113, bits: 7 },
    Entrada { simbolo: 87, codigo: 114, bits: 7 },
    Entrada { simbolo: 88, codigo: 252, bits: 8 },
    Entrada { simbolo: 89, codigo: 115, bits: 7 },
    Entrada { simbolo: 90, codigo: 253, bits: 8 },
    Entrada { simbolo: 91, codigo: 8187, bits: 13 },
    Entrada { simbolo: 92, codigo: 524272, bits: 19 },
    Entrada { simbolo: 93, codigo: 8188, bits: 13 },
    Entrada { simbolo: 94, codigo: 16380, bits: 14 },
    Entrada { simbolo: 95, codigo: 34, bits: 6 },
    Entrada { simbolo: 96, codigo: 32765, bits: 15 },
    Entrada { simbolo: 97, codigo: 3, bits: 5 },
    Entrada { simbolo: 98, codigo: 35, bits: 6 },
    Entrada { simbolo: 99, codigo: 4, bits: 5 },
    Entrada { simbolo: 100, codigo: 36, bits: 6 },
    Entrada { simbolo: 101, codigo: 5, bits: 5 },
    Entrada { simbolo: 102, codigo: 37, bits: 6 },
    Entrada { simbolo: 103, codigo: 38, bits: 6 },
    Entrada { simbolo: 104, codigo: 39, bits: 6 },
    Entrada { simbolo: 105, codigo: 6, bits: 5 },
    Entrada { simbolo: 106, codigo: 116, bits: 7 },
    Entrada { simbolo: 107, codigo: 117, bits: 7 },
    Entrada { simbolo: 108, codigo: 40, bits: 6 },
    Entrada { simbolo: 109, codigo: 41, bits: 6 },
    Entrada { simbolo: 110, codigo: 42, bits: 6 },
    Entrada { simbolo: 111, codigo: 7, bits: 5 },
    Entrada { simbolo: 112, codigo: 43, bits: 6 },
    Entrada { simbolo: 113, codigo: 118, bits: 7 },
    Entrada { simbolo: 114, codigo: 44, bits: 6 },
    Entrada { simbolo: 115, codigo: 8, bits: 5 },
    Entrada { simbolo: 116, codigo: 9, bits: 5 },
    Entrada { simbolo: 117, codigo: 45, bits: 6 },
    Entrada { simbolo: 118, codigo: 119, bits: 7 },
    Entrada { simbolo: 119, codigo: 120, bits: 7 },
    Entrada { simbolo: 120, codigo: 121, bits: 7 },
    Entrada { simbolo: 121, codigo: 122, bits: 7 },
    Entrada { simbolo: 122, codigo: 123, bits: 7 },
    Entrada { simbolo: 123, codigo: 32766, bits: 15 },
    Entrada { simbolo: 124, codigo: 2044, bits: 11 },
    Entrada { simbolo: 125, codigo: 16381, bits: 14 },
    Entrada { simbolo: 126, codigo: 8189, bits: 13 },
    Entrada { simbolo: 127, codigo: 268435452, bits: 28 },
    Entrada { simbolo: 128, codigo: 1048550, bits: 20 },
    Entrada { simbolo: 129, codigo: 4194258, bits: 22 },
    Entrada { simbolo: 130, codigo: 1048551, bits: 20 },
    Entrada { simbolo: 131, codigo: 1048552, bits: 20 },
    Entrada { simbolo: 132, codigo: 4194259, bits: 22 },
    Entrada { simbolo: 133, codigo: 4194260, bits: 22 },
    Entrada { simbolo: 134, codigo: 4194261, bits: 22 },
    Entrada { simbolo: 135, codigo: 8388569, bits: 23 },
    Entrada { simbolo: 136, codigo: 4194262, bits: 22 },
    Entrada { simbolo: 137, codigo: 8388570, bits: 23 },
    Entrada { simbolo: 138, codigo: 8388571, bits: 23 },
    Entrada { simbolo: 139, codigo: 8388572, bits: 23 },
    Entrada { simbolo: 140, codigo: 8388573, bits: 23 },
    Entrada { simbolo: 141, codigo: 8388574, bits: 23 },
    Entrada { simbolo: 142, codigo: 16777195, bits: 24 },
    Entrada { simbolo: 143, codigo: 8388575, bits: 23 },
    Entrada { simbolo: 144, codigo: 16777196, bits: 24 },
    Entrada { simbolo: 145, codigo: 16777197, bits: 24 },
    Entrada { simbolo: 146, codigo: 4194263, bits: 22 },
    Entrada { simbolo: 147, codigo: 8388576, bits: 23 },
    Entrada { simbolo: 148, codigo: 16777198, bits: 24 },
    Entrada { simbolo: 149, codigo: 8388577, bits: 23 },
    Entrada { simbolo: 150, codigo: 8388578, bits: 23 },
    Entrada { simbolo: 151, codigo: 8388579, bits: 23 },
    Entrada { simbolo: 152, codigo: 8388580, bits: 23 },
    Entrada { simbolo: 153, codigo: 2097116, bits: 21 },
    Entrada { simbolo: 154, codigo: 4194264, bits: 22 },
    Entrada { simbolo: 155, codigo: 8388581, bits: 23 },
    Entrada { simbolo: 156, codigo: 4194265, bits: 22 },
    Entrada { simbolo: 157, codigo: 8388582, bits: 23 },
    Entrada { simbolo: 158, codigo: 8388583, bits: 23 },
    Entrada { simbolo: 159, codigo: 16777199, bits: 24 },
    Entrada { simbolo: 160, codigo: 4194266, bits: 22 },
    Entrada { simbolo: 161, codigo: 2097117, bits: 21 },
    Entrada { simbolo: 162, codigo: 1048553, bits: 20 },
    Entrada { simbolo: 163, codigo: 4194267, bits: 22 },
    Entrada { simbolo: 164, codigo: 4194268, bits: 22 },
    Entrada { simbolo: 165, codigo: 8388584, bits: 23 },
    Entrada { simbolo: 166, codigo: 8388585, bits: 23 },
    Entrada { simbolo: 167, codigo: 2097118, bits: 21 },
    Entrada { simbolo: 168, codigo: 8388586, bits: 23 },
    Entrada { simbolo: 169, codigo: 4194269, bits: 22 },
    Entrada { simbolo: 170, codigo: 4194270, bits: 22 },
    Entrada { simbolo: 171, codigo: 16777200, bits: 24 },
    Entrada { simbolo: 172, codigo: 2097119, bits: 21 },
    Entrada { simbolo: 173, codigo: 4194271, bits: 22 },
    Entrada { simbolo: 174, codigo: 8388587, bits: 23 },
    Entrada { simbolo: 175, codigo: 8388588, bits: 23 },
    Entrada { simbolo: 176, codigo: 2097120, bits: 21 },
    Entrada { simbolo: 177, codigo: 2097121, bits: 21 },
    Entrada { simbolo: 178, codigo: 4194272, bits: 22 },
    Entrada { simbolo: 179, codigo: 2097122, bits: 21 },
    Entrada { simbolo: 180, codigo: 8388589, bits: 23 },
    Entrada { simbolo: 181, codigo: 4194273, bits: 22 },
    Entrada { simbolo: 182, codigo: 8388590, bits: 23 },
    Entrada { simbolo: 183, codigo: 8388591, bits: 23 },
    Entrada { simbolo: 184, codigo: 1048554, bits: 20 },
    Entrada { simbolo: 185, codigo: 4194274, bits: 22 },
    Entrada { simbolo: 186, codigo: 4194275, bits: 22 },
    Entrada { simbolo: 187, codigo: 4194276, bits: 22 },
    Entrada { simbolo: 188, codigo: 8388592, bits: 23 },
    Entrada { simbolo: 189, codigo: 4194277, bits: 22 },
    Entrada { simbolo: 190, codigo: 4194278, bits: 22 },
    Entrada { simbolo: 191, codigo: 8388593, bits: 23 },
    Entrada { simbolo: 192, codigo: 67108832, bits: 26 },
    Entrada { simbolo: 193, codigo: 67108833, bits: 26 },
    Entrada { simbolo: 194, codigo: 1048555, bits: 20 },
    Entrada { simbolo: 195, codigo: 524273, bits: 19 },
    Entrada { simbolo: 196, codigo: 4194279, bits: 22 },
    Entrada { simbolo: 197, codigo: 8388594, bits: 23 },
    Entrada { simbolo: 198, codigo: 4194280, bits: 22 },
    Entrada { simbolo: 199, codigo: 33554412, bits: 25 },
    Entrada { simbolo: 200, codigo: 67108834, bits: 26 },
    Entrada { simbolo: 201, codigo: 67108835, bits: 26 },
    Entrada { simbolo: 202, codigo: 67108836, bits: 26 },
    Entrada { simbolo: 203, codigo: 134217694, bits: 27 },
    Entrada { simbolo: 204, codigo: 134217695, bits: 27 },
    Entrada { simbolo: 205, codigo: 67108837, bits: 26 },
    Entrada { simbolo: 206, codigo: 16777201, bits: 24 },
    Entrada { simbolo: 207, codigo: 33554413, bits: 25 },
    Entrada { simbolo: 208, codigo: 524274, bits: 19 },
    Entrada { simbolo: 209, codigo: 2097123, bits: 21 },
    Entrada { simbolo: 210, codigo: 67108838, bits: 26 },
    Entrada { simbolo: 211, codigo: 134217696, bits: 27 },
    Entrada { simbolo: 212, codigo: 134217697, bits: 27 },
    Entrada { simbolo: 213, codigo: 67108839, bits: 26 },
    Entrada { simbolo: 214, codigo: 134217698, bits: 27 },
    Entrada { simbolo: 215, codigo: 16777202, bits: 24 },
    Entrada { simbolo: 216, codigo: 2097124, bits: 21 },
    Entrada { simbolo: 217, codigo: 2097125, bits: 21 },
    Entrada { simbolo: 218, codigo: 67108840, bits: 26 },
    Entrada { simbolo: 219, codigo: 67108841, bits: 26 },
    Entrada { simbolo: 220, codigo: 268435453, bits: 28 },
    Entrada { simbolo: 221, codigo: 134217699, bits: 27 },
    Entrada { simbolo: 222, codigo: 134217700, bits: 27 },
    Entrada { simbolo: 223, codigo: 134217701, bits: 27 },
    Entrada { simbolo: 224, codigo: 1048556, bits: 20 },
    Entrada { simbolo: 225, codigo: 16777203, bits: 24 },
    Entrada { simbolo: 226, codigo: 1048557, bits: 20 },
    Entrada { simbolo: 227, codigo: 2097126, bits: 21 },
    Entrada { simbolo: 228, codigo: 4194281, bits: 22 },
    Entrada { simbolo: 229, codigo: 2097127, bits: 21 },
    Entrada { simbolo: 230, codigo: 2097128, bits: 21 },
    Entrada { simbolo: 231, codigo: 8388595, bits: 23 },
    Entrada { simbolo: 232, codigo: 4194282, bits: 22 },
    Entrada { simbolo: 233, codigo: 4194283, bits: 22 },
    Entrada { simbolo: 234, codigo: 33554414, bits: 25 },
    Entrada { simbolo: 235, codigo: 33554415, bits: 25 },
    Entrada { simbolo: 236, codigo: 16777204, bits: 24 },
    Entrada { simbolo: 237, codigo: 16777205, bits: 24 },
    Entrada { simbolo: 238, codigo: 67108842, bits: 26 },
    Entrada { simbolo: 239, codigo: 8388596, bits: 23 },
    Entrada { simbolo: 240, codigo: 67108843, bits: 26 },
    Entrada { simbolo: 241, codigo: 134217702, bits: 27 },
    Entrada { simbolo: 242, codigo: 67108844, bits: 26 },
    Entrada { simbolo: 243, codigo: 67108845, bits: 26 },
    Entrada { simbolo: 244, codigo: 134217703, bits: 27 },
    Entrada { simbolo: 245, codigo: 134217704, bits: 27 },
    Entrada { simbolo: 246, codigo: 134217705, bits: 27 },
    Entrada { simbolo: 247, codigo: 134217706, bits: 27 },
    Entrada { simbolo: 248, codigo: 134217707, bits: 27 },
    Entrada { simbolo: 249, codigo: 268435454, bits: 28 },
    Entrada { simbolo: 250, codigo: 134217708, bits: 27 },
    Entrada { simbolo: 251, codigo: 134217709, bits: 27 },
    Entrada { simbolo: 252, codigo: 134217710, bits: 27 },
    Entrada { simbolo: 253, codigo: 134217711, bits: 27 },
    Entrada { simbolo: 254, codigo: 134217712, bits: 27 },
    Entrada { simbolo: 255, codigo: 67108846, bits: 26 },
    Entrada { simbolo: 256, codigo: 1073741823, bits: 30 },
];

fn busca_simbolo(simbolo: u16) -> Option<&'static Entrada> {
    HUFFMAN.iter().find(|e| e.simbolo == simbolo)
}

fn busca_codigo(candidato: u64, longitud: u8) -> Option<&'static Entrada> {
    HUFFMAN.iter().find(|e| e.bits == longitud && e.codigo as u64 == candidato)
}

/// Codifica bytes a Huffman, con el relleno final de unos que exige el
/// estándar (RFC 7541 §5.2). Devuelve la representación comprimida.
pub fn codifica(entrada: &[u8]) -> Vec<u8> {
    let mut salida: Vec<u8> = Vec::new();
    let mut buffer_valor: u64 = 0;
    let mut buffer_bits: u32 = 0;
    for &s in entrada {
        let e = busca_simbolo(s as u16).expect("0-255 siempre en la tabla");
        let pot_codigo: u64 = 1 << e.bits;
        buffer_valor = buffer_valor * pot_codigo + e.codigo as u64;
        buffer_bits += e.bits as u32;
        while buffer_bits > 7 {
            let extra = buffer_bits - 8;
            let pot_extra: u64 = 1 << extra;
            let byte_arriba = (buffer_valor >> extra) as u8;
            buffer_valor &= pot_extra - 1;
            buffer_bits = extra;
            salida.push(byte_arriba);
        }
    }
    if buffer_bits > 0 {
        let bits_faltan = 8 - buffer_bits;
        let relleno: u64 = (1 << bits_faltan) - 1;
        let byte_final = ((buffer_valor << bits_faltan) | relleno) as u8;
        salida.push(byte_final);
    }
    salida
}

/// Decodifica bytes Huffman a símbolos (0-255). Para cuando quedan <5 bits
/// o el prefijo que queda no es ningún código válido (relleno final de
/// unos). Longitud mínima de código = 5 bits.
pub fn decodifica(datos: &[u8]) -> Vec<u8> {
    let mut salida: Vec<u8> = Vec::new();
    let total_bits = (datos.len() as u32) * 8;
    let mut pos: u32 = 0;
    while total_bits - pos >= 5 {
        let mut candidato: u64 = 0;
        let mut l: u8 = 0;
        let mut encontrado: Option<&'static Entrada> = None;
        while l < 30 && pos + (l as u32) < total_bits {
            let pl = pos + l as u32;
            let byte = datos[(pl >> 3) as usize];
            let bit = (byte >> (7 - (pl & 7))) & 1;
            candidato = (candidato << 1) | bit as u64;
            l += 1;
            if l > 4 {
                if let Some(e) = busca_codigo(candidato, l) {
                    encontrado = Some(e);
                    break;
                }
            }
        }
        match encontrado {
            Some(e) => {
                salida.push(e.simbolo as u8);
                pos += e.bits as u32;
            }
            None => break,
        }
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn huffman_rfc_example() {
        // RFC 7541 Apéndice C.4.1.
        let cod = codifica(b"www.example.com");
        assert_eq!(
            cod,
            vec![0xf1, 0xe3, 0xc2, 0xe5, 0xf2, 0x3a, 0x6b, 0xa0, 0xab, 0x90, 0xf4, 0xff]
        );
    }

    #[test]
    fn huffman_roundtrip_rfc() {
        let original = b"www.example.com";
        assert_eq!(decodifica(&codifica(original)), original);
    }

    #[test]
    fn huffman_roundtrip_varios() {
        for s in [
            "POST", "/EjecutorPasos/Invoca", "application/grpc", "content-type",
            "te", "trailers", ":status", "200", "grpc-status", "hola-wasm-grpc",
        ] {
            assert_eq!(decodifica(&codifica(s.as_bytes())), s.as_bytes(), "roundtrip {:?}", s);
        }
    }
}
