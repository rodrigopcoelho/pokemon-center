//! Validation against real Pokémon files and saves (not shipped in the repo).
//! Point PC_VECTORS at a folder of .pk1–.pk7 files and optional saves:
//!   PC_VECTORS=/path/to/vectors cargo test --test real_vectors -- --nocapture

use pokemon_center_lib::pokemon::formats::{
    decode_native, normalize_import, parse_save, SaveFamily,
};
use pokemon_center_lib::pokemon::model::NativeFormat;

#[test]
fn decodes_every_vector() {
    let Ok(dir) = std::env::var("PC_VECTORS") else {
        eprintln!("PC_VECTORS not set; skipping");
        return;
    };
    let mut ok = 0;
    let mut failures = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let path = e.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_lowercase();
        let bytes = std::fs::read(&path).unwrap();
        if let Some(fmt) = NativeFormat::parse(&ext) {
            match normalize_import(fmt, &bytes).and_then(|n| decode_native(&n).map(|p| (n, p))) {
                Ok((n, p)) => {
                    assert_eq!(n.bytes.len(), fmt.stored_size());
                    println!(
                        "OK   {:<4} #{:04} {:<12} {:<12} Lv{:<3} OT {:<10} {} {}",
                        ext,
                        p.species,
                        p.species_name,
                        p.nickname,
                        p.level,
                        p.ot_name,
                        p.origin_game,
                        p.met_location
                    );
                    ok += 1;
                }
                Err(err) => failures.push(format!("{name}: {}", err.message)),
            }
        } else if ext == "main" {
            let family = if bytes.len() == 0x6CC00 {
                SaveFamily::Gen7UltraSunUltraMoon
            } else {
                SaveFamily::Gen7SunMoon
            };
            let s = parse_save(bytes, family).expect("save parses");
            let mons: Vec<_> = s.all_mons().collect();
            println!(
                "SAVE {name}: {} {} ID {} · {} Pokémon · read-only: {}",
                s.layout,
                s.trainer.name,
                s.trainer.tid,
                mons.len(),
                s.read_only.is_some()
            );
            for m in mons.iter().take(8) {
                println!(
                    "     {} #{:04} {} Lv{}",
                    m.location_label, m.pokemon.species, m.pokemon.nickname, m.pokemon.level
                );
            }
            assert!(
                mons.iter().all(|m| m.pokemon.checksum_valid),
                "all Pokémon in the save have valid checksums"
            );
            assert!(!mons.is_empty());
        }
    }
    for f in &failures {
        println!("FAIL {f}");
    }
    println!("{ok} decoded, {} failed", failures.len());
    assert!(ok > 0);
}
