//! Gen I/II international character encoding (0x50 terminates, 0x7F is a space).

use crate::pokemon::charmaps::{GEN1_EN, GEN2_EN};

pub const TERMINATOR: u8 = 0x50;

pub fn decode(bytes: &[u8]) -> String {
    decode_with(bytes, &GEN2_EN)
}

pub fn decode_gen1(bytes: &[u8]) -> String {
    decode_with(bytes, &GEN1_EN)
}

fn decode_with(bytes: &[u8], table: &[&str; 256]) -> String {
    let mut out = String::new();
    for &b in bytes {
        if b == TERMINATOR || b == 0x00 {
            break;
        }
        match (b, table[b as usize]) {
            (0x7F, _) => out.push(' '),
            (_, "") => out.push('?'),
            (_, s) => out.push_str(s),
        }
    }
    out.trim_end().to_string()
}

#[cfg(any(test, feature = "testkit"))]
pub fn encode(s: &str, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for ch in s.chars() {
        if out.len() == len - 1 {
            break;
        }
        let mut buf = [0u8; 4];
        let cs = ch.encode_utf8(&mut buf);
        let idx = if ch == ' ' {
            0x7F
        } else {
            GEN2_EN.iter().position(|&e| e == cs).unwrap_or(0xE6)
        };
        out.push(idx as u8);
    }
    out.push(TERMINATOR);
    out.resize(len, TERMINATOR);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        assert_eq!(decode(&encode("PIKACHU", 11)), "PIKACHU");
        assert_eq!(decode(&encode("Mr Mime", 11)), "Mr Mime");
        assert_eq!(decode(&[0x80, 0xA0, 0x50]), "Aa");
    }
}
