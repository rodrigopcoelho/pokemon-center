//! Gen III proprietary character encoding.

use super::charmap::{JAPANESE, WESTERN};

pub const TERMINATOR: u8 = 0xFF;

/// Decode a fixed-size Gen III string. `japanese` selects the Japanese table.
pub fn decode(bytes: &[u8], japanese: bool) -> String {
    let table = if japanese { &JAPANESE } else { &WESTERN };
    let mut out = String::new();
    for &b in bytes {
        if b == TERMINATOR {
            break;
        }
        let s = table[b as usize];
        if s.is_empty() {
            out.push('?');
        } else {
            out.push_str(s);
        }
    }
    out.trim_end().to_string()
}

/// Encode a string for tests / fixtures (Western table only). Unknown chars become '?'.
#[cfg(any(test, feature = "testkit"))]
pub fn encode(s: &str, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for ch in s.chars() {
        let mut buf = [0u8; 4];
        let cs = ch.encode_utf8(&mut buf);
        let idx = WESTERN.iter().position(|&e| e == cs).unwrap_or(0xAC);
        out.push(idx as u8);
        if out.len() == len {
            return out;
        }
    }
    while out.len() < len {
        out.push(TERMINATOR);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_western() {
        let enc = encode("PIKACHU", 10);
        assert_eq!(enc[0], 0xCA); // 'P'
        assert_eq!(decode(&enc, false), "PIKACHU");
        assert_eq!(decode(&encode("Brock", 7), false), "Brock");
    }

    #[test]
    fn decodes_symbols() {
        assert_eq!(
            decode(&[0xC8, 0xC3, 0xBE, 0xC9, 0xBB, 0xB5, 0xFF], false),
            "NIDOA♂"
        );
    }
}
