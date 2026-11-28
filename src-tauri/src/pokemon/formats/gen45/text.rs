//! Gen IV 16-bit character encoding (0xFFFF terminates).

use crate::pokemon::charmaps::GEN4_INT;

pub fn decode_gen4(bytes: &[u8]) -> String {
    let mut out = String::new();
    for c in bytes.chunks_exact(2) {
        let v = u16::from_le_bytes([c[0], c[1]]);
        if v == 0xFFFF || v == 0 {
            break;
        }
        match GEN4_INT.get(v as usize) {
            Some(s) if !s.is_empty() => out.push_str(match *s {
                "\u{246D}" => "♂",
                "\u{246E}" => "♀",
                other => other,
            }),
            _ => out.push('?'),
        }
    }
    out.trim_end().to_string()
}

/// Encode for fixtures/demo data (Latin letters only).
#[cfg(any(test, feature = "testkit"))]
pub fn encode_gen4(s: &str, max_units: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for ch in s.chars().take(max_units - 1) {
        let mut buf = [0u8; 4];
        let cs = ch.encode_utf8(&mut buf);
        let v = GEN4_INT.iter().position(|&e| e == cs).unwrap_or(0x1AC) as u16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.resize(max_units * 2, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_latin() {
        // 0x012B = 'A' in the international table, 0x0145 = 'a'.
        let idx = |ch: &str| GEN4_INT.iter().position(|&e| e == ch).unwrap() as u16;
        let bytes: Vec<u8> = ["P", "i", "k", "a"]
            .iter()
            .flat_map(|c| idx(c).to_le_bytes())
            .chain([0xFF, 0xFF])
            .collect();
        assert_eq!(decode_gen4(&bytes), "Pika");
    }
}
