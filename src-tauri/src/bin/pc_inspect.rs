//! `pc-inspect <save file> <game>` — read-only diagnostic dump of a save.
//! Games: rby, gs, crystal, rs, emerald, frlg, dp, pt, hgss, bw, b2w2, xy, oras, sm, usum.
//! Never writes anything.

use pokemon_center_lib::pokemon::formats::{parse_save, SaveFamily};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: pc-inspect <save file> <rby|gs|crystal|rs|emerald|frlg|dp|pt|hgss|bw|b2w2|xy|oras|sm|usum>");
        std::process::exit(2);
    };
    let family = match args.next().as_deref() {
        Some("rby") => SaveFamily::Gen1,
        Some("gs") => SaveFamily::Gen2GoldSilver,
        Some("crystal") => SaveFamily::Gen2Crystal,
        Some("rs") => SaveFamily::Gen3RubySapphire,
        Some("frlg") => SaveFamily::Gen3FireRedLeafGreen,
        Some("dp") => SaveFamily::Gen4DiamondPearl,
        Some("pt") => SaveFamily::Gen4Platinum,
        Some("hgss") => SaveFamily::Gen4HeartGoldSoulSilver,
        Some("bw") => SaveFamily::Gen5BlackWhite,
        Some("b2w2") => SaveFamily::Gen5Black2White2,
        Some("xy") => SaveFamily::Gen6XY,
        Some("oras") => SaveFamily::Gen6OmegaRubyAlphaSapphire,
        Some("sm") => SaveFamily::Gen7SunMoon,
        Some("usum") => SaveFamily::Gen7UltraSunUltraMoon,
        _ => SaveFamily::Gen3Emerald,
    };
    let bytes = std::fs::read(&path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        std::process::exit(1)
    });
    match parse_save(bytes, family) {
        Ok(s) => {
            let t = &s.trainer;
            println!("Layout:  {}", s.layout);
            println!(
                "Trainer: {} ({}) ID {:05} SID {:05}, {}h{:02}m",
                t.name,
                t.gender,
                t.tid,
                t.sid,
                t.play_time_minutes / 60,
                t.play_time_minutes % 60
            );
            println!(
                "Pokédex: {} owned, {} seen",
                s.pokedex_owned.len(),
                s.pokedex_seen.len()
            );
            for w in &s.warnings {
                println!("Warning: {w}");
            }
            for m in s.all_mons() {
                let p = &m.pokemon;
                println!(
                    "  {:<24} #{:03} {:<12} {:<10} Lv{:>3} {}{} OT {} {}",
                    m.location_label,
                    p.species,
                    p.species_name,
                    p.nickname,
                    p.level,
                    if p.shiny { "★ " } else { "" },
                    p.nature,
                    p.ot_name,
                    if p.checksum_valid {
                        ""
                    } else {
                        "[BAD CHECKSUM]"
                    }
                );
            }
        }
        Err(e) => {
            eprintln!("Could not parse: {}", e.message);
            std::process::exit(1);
        }
    }
}
