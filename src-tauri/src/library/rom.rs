//! ROM identification from cartridge headers. ROM files are only ever read.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::catalog::{self, CatalogEntry};
use super::game::Platform;

#[derive(Debug, Clone, Default)]
pub struct RomHeader {
    pub title: Option<String>,
    pub code: Option<String>,
    pub cgb_only: bool,
    pub cgb_compatible: bool,
}

#[derive(Debug, Clone)]
pub struct Identification {
    pub entry: Option<&'static CatalogEntry>,
    pub region: Option<&'static str>,
    pub header: RomHeader,
    /// Platform as determined by the header (may differ from the folder).
    pub platform: Platform,
}

fn read_at(f: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; len];
    f.seek(SeekFrom::Start(offset)).ok()?;
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| b != 0)
        .filter(|b| b.is_ascii_graphic() || **b == b' ')
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn read_header(path: &Path, platform: Platform) -> RomHeader {
    let Ok(mut f) = File::open(path) else {
        return RomHeader::default();
    };
    match platform {
        Platform::GameBoy | Platform::GameBoyColor => {
            let Some(h) = read_at(&mut f, 0x134, 16) else {
                return RomHeader::default();
            };
            let cgb = h[15];
            let title_len = if cgb & 0x80 != 0 { 15 } else { 16 };
            RomHeader {
                title: Some(ascii(&h[..title_len])),
                code: None,
                cgb_only: cgb == 0xC0,
                cgb_compatible: cgb & 0x80 != 0,
            }
        }
        Platform::GameBoyAdvance => match read_at(&mut f, 0xA0, 16) {
            Some(h) => RomHeader {
                title: Some(ascii(&h[..12])),
                code: Some(ascii(&h[12..16])),
                ..Default::default()
            },
            None => RomHeader::default(),
        },
        Platform::NintendoDs => match read_at(&mut f, 0x00, 16) {
            Some(h) => RomHeader {
                title: Some(ascii(&h[..12])),
                code: Some(ascii(&h[12..16])),
                ..Default::default()
            },
            None => RomHeader::default(),
        },
        Platform::Nintendo3ds => {
            // NCSD image: first NCCH partition normally starts at 0x4000; its
            // (unencrypted) product code sits at +0x150, e.g. "CTR-P-EKJA".
            match read_at(&mut f, 0x4150, 16) {
                Some(h) => {
                    let pc = ascii(&h);
                    let code = pc
                        .strip_prefix("CTR-P-")
                        .or_else(|| pc.strip_prefix("KTR-P-"))
                        .map(str::to_string);
                    RomHeader {
                        title: None,
                        code,
                        ..Default::default()
                    }
                }
                None => RomHeader::default(),
            }
        }
        _ => RomHeader::default(),
    }
}

/// Identify a ROM using its header first, then its filename.
pub fn identify(path: &Path, folder_platform: Platform) -> Identification {
    let header = read_header(path, folder_platform);
    let mut platform = folder_platform;
    if matches!(folder_platform, Platform::GameBoy | Platform::GameBoyColor) && header.cgb_only {
        platform = Platform::GameBoyColor;
    }
    let mut entry = None;
    let mut region = None;
    if let Some(code) = &header.code {
        if let Some((e, r)) = catalog::match_code(code) {
            entry = Some(e);
            region = r;
        }
    }
    if entry.is_none() {
        if let Some(t) = &header.title {
            entry = catalog::match_gb_title(t);
        }
    }
    if entry.is_none() {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        entry = catalog::match_filename(stem, folder_platform);
        if region.is_none() {
            region = region_from_filename(stem);
        }
    }
    if let Some(e) = entry {
        // Trust the catalog for GB vs GBC (e.g. Gold in the Game Boy folder).
        if matches!(folder_platform, Platform::GameBoy | Platform::GameBoyColor) {
            platform = e.platform;
        }
    }
    Identification {
        entry,
        region,
        header,
        platform,
    }
}

pub fn region_from_filename(stem: &str) -> Option<&'static str> {
    let s = stem.to_ascii_lowercase();
    if s.contains("(usa, europe)") || s.contains("(usa,europe)") {
        Some("USA, Europe")
    } else if s.contains("(usa)") || s.contains("(u)") {
        Some("USA")
    } else if s.contains("(europe)") || s.contains("(e)") {
        Some("Europe")
    } else if s.contains("(japan)") || s.contains("(j)") {
        Some("Japan")
    } else {
        None
    }
}

/// Is this file a ROM-like file we should consider?
pub fn rom_platform_for(path: &Path) -> Option<Platform> {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(Platform::from_extension)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn identifies_gba_by_header() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("whatever name.gba");
        let mut rom = vec![0u8; 0x200];
        rom[0xA0..0xAC].copy_from_slice(b"POKEMON EMER");
        rom[0xAC..0xB0].copy_from_slice(b"BPEE");
        std::fs::File::create(&p).unwrap().write_all(&rom).unwrap();
        let id = identify(&p, Platform::GameBoyAdvance);
        assert_eq!(id.entry.unwrap().key, "emerald");
        assert_eq!(id.region, Some("USA"));
    }

    #[test]
    fn identifies_gbc_by_header_even_in_gb_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("crys.gb");
        let mut rom = vec![0u8; 0x200];
        rom[0x134..0x13E].copy_from_slice(b"PM_CRYSTAL");
        rom[0x143] = 0xC0;
        std::fs::File::create(&p).unwrap().write_all(&rom).unwrap();
        let id = identify(&p, Platform::GameBoy);
        assert_eq!(id.entry.unwrap().key, "crystal");
        assert_eq!(id.platform, Platform::GameBoyColor);
    }

    #[test]
    fn falls_back_to_filename() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Pokemon - LeafGreen Version (USA).gba");
        std::fs::write(&p, [0u8; 16]).unwrap();
        let id = identify(&p, Platform::GameBoyAdvance);
        assert_eq!(id.entry.unwrap().key, "leafgreen");
        assert_eq!(id.region, Some("USA"));
    }
}
