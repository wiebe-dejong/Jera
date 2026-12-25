//! Het logboek: `logboek/jera.log` in de gegevensmap, alleen op deze Mac. Er staat in wat er misging,
//! nooit wat er in een terminal staat, de inhoud van een bestand, een titel of een prompt.

use std::{
    io::Write,
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use crate::opslag;

/// Groter wordt het logboek niet: dan begint een nieuw, en het vorige blijft staan.
const MAX: u64 = 1 << 20;
/// Langer dan dit wordt een regel niet.
const MAX_REGEL: usize = 2000;

pub fn map() -> PathBuf {
    crate::gegevens().join("logboek")
}

pub fn bestand() -> PathBuf {
    map().join("jera.log")
}

/// Zet een regel in het logboek: de tijd, het onderdeel en wat er misging. Mislukt nooit hoorbaar.
pub fn noteer(onderdeel: &str, tekst: &str) {
    let tekst: String = schoon(tekst).chars().take(MAX_REGEL).collect();
    let regel = format!("{} {onderdeel}: {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), tekst.trim().replace('\n', " / "));
    if cfg!(debug_assertions) {
        eprint!("{regel}");
    }
    // Een test schrijft niet in de gegevensmap.
    if cfg!(test) {
        return;
    }
    static SLOT: Mutex<()> = Mutex::new(());
    let _slot = opslag::slot(&SLOT);
    let pad = bestand();
    let _ = std::fs::create_dir_all(map());
    if std::fs::metadata(&pad).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&pad, map().join("jera.1.log"));
    }
    if let Ok(mut bestand) = std::fs::OpenOptions::new().create(true).append(true).open(pad) {
        let _ = bestand.write_all(regel.as_bytes());
    }
}

/// Haalt weg wat niet in een logboek hoort: de thuismap wordt `~`, en een wachtwoord in een link of
/// een token wordt `***`.
pub fn schoon(tekst: &str) -> String {
    let thuis = crate::thuis().display().to_string();
    let tekst = if thuis.len() > 1 { tekst.replace(&thuis, "~") } else { tekst.to_string() };
    let geheim = GEHEIM.get_or_init(|| {
        regex::Regex::new(concat!(
            r"(?P<a>[a-zA-Z][a-zA-Z0-9+.-]*://)[^/\s@]+@",
            r"|\b(?:gh[pousr]_|github_pat_|glpat-|sk-|rnd_|xox[a-z]-|AKIA|eyJ)[A-Za-z0-9_.\-]{8,}",
            r#"|(?i:(?P<b>\b(?:authorization|token|password|passwd|secret|api[_-]?key)\b["']?\s*[:=]\s*)(?:(?:bearer|basic)\s+)?[^\s"',]+)"#,
        ))
    });
    match geheim {
        Ok(geheim) => geheim.replace_all(&tekst, "$a$b***").into_owned(),
        Err(_) => tekst,
    }
}

static GEHEIM: OnceLock<Result<regex::Regex, regex::Error>> = OnceLock::new();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zonder_geheimen() {
        let thuis = crate::thuis();
        let zinnen = [
            (format!("fatal: {}/x bestaat niet", thuis.display()), "fatal: ~/x bestaat niet"),
            ("kan https://jan:geheim@github.com/a/b.git niet lezen".into(), "kan https://***github.com/a/b.git niet lezen"),
            ("met ghp_abcdefghijklmnop1234 erin".into(), "met *** erin"),
            ("Authorization: Bearer abc.def".into(), "Authorization: ***"),
            ("token=abc123 rest".into(), "token=*** rest"),
            ("gewone fout: exit 128".into(), "gewone fout: exit 128"),
        ];
        for (zin, verwacht) in zinnen {
            assert_eq!(schoon(&zin), verwacht);
        }
    }
}
