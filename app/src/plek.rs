//! De laag computer: elk pad weet op welke computer het staat. Een pad op een andere computer
//! staat in Jera als `/@computer/pad`; zo blijft de rest van Jera met gewone paden werken. Wat
//! een pad op een andere computer leest of verandert, doet de dienst daar (`dienst.rs`), met
//! dezelfde code als Jera hier.

use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::afstand;

const TEKEN: &str = "/@";

/// Zo lang wacht Jera op een antwoord van de dienst. Een push of een grote map kan even duren.
const WACHT: Duration = Duration::from_secs(120);

/// `pad` op `computer`.
pub fn daar(computer: &str, pad: &Path) -> PathBuf {
    PathBuf::from(format!("{TEKEN}{computer}{}", pad.display()))
}

/// De computer en het pad daar. Een pad op deze Mac geeft `None`.
pub fn splits(pad: &Path) -> Option<(String, PathBuf)> {
    let rest = pad.to_str()?.strip_prefix(TEKEN)?;
    match rest.split_once('/') {
        Some((computer, pad)) => Some((computer.into(), PathBuf::from(format!("/{pad}")))),
        None => Some((rest.into(), PathBuf::from("/"))),
    }
}

/// Het pad op zijn eigen computer, zonder de computer ervoor.
pub fn kaal(pad: &Path) -> PathBuf {
    splits(pad).map(|(_, p)| p).unwrap_or_else(|| pad.to_path_buf())
}

/// `pad` op dezelfde computer als `als`.
pub fn zelfde(als: &Path, pad: &Path) -> PathBuf {
    match splits(als) {
        Some((computer, _)) => daar(&computer, pad),
        None => pad.to_path_buf(),
    }
}

/// Vraagt de dienst op `computer` iets. Een fout van daar komt terug als tekst.
pub fn vraag(computer: &str, vraag: Value) -> Result<Value, String> {
    let lijn = afstand::verbinding(computer).map_err(|e| e.to_string())?;
    let antwoord = lijn.vraag(vraag, WACHT).ok_or_else(|| format!("{computer} antwoordt niet"))?;
    match antwoord["fout"].as_str() {
        Some(fout) => Err(fout.into()),
        None => Ok(antwoord),
    }
}

fn io_fout(fout: String) -> io::Error {
    io::Error::other(fout)
}

/// Wat er in `map` staat: elk pad, en of het een map is. De paden staan op dezelfde computer.
pub fn lees_map(map: &Path) -> Vec<(PathBuf, bool)> {
    let Some((computer, kaal)) = splits(map) else {
        return std::fs::read_dir(map).into_iter().flatten().flatten().map(|e| (e.path(), e.path().is_dir())).collect();
    };
    let Ok(antwoord) = vraag(&computer, json!({ "plek": "lees_map", "pad": kaal })) else { return Vec::new() };
    antwoord["items"]
        .as_array()
        .map(|items| {
            items.iter().filter_map(|i| Some((daar(&computer, Path::new(i[0].as_str()?)), i[1].as_bool()?))).collect()
        })
        .unwrap_or_default()
}

pub struct Info {
    pub bestaat: bool,
    pub map: bool,
    pub gewijzigd: Option<SystemTime>,
}

fn info_hier(pad: &Path) -> Info {
    match std::fs::metadata(pad) {
        Ok(m) => Info { bestaat: true, map: m.is_dir(), gewijzigd: m.modified().ok() },
        Err(_) => Info { bestaat: false, map: false, gewijzigd: None },
    }
}

pub fn info(pad: &Path) -> Info {
    let Some((computer, kaal)) = splits(pad) else { return info_hier(pad) };
    match vraag(&computer, json!({ "plek": "info", "pad": kaal })) {
        Ok(a) => Info {
            bestaat: a["bestaat"].as_bool().unwrap_or(false),
            map: a["map"].as_bool().unwrap_or(false),
            gewijzigd: a["gewijzigd"].as_f64().map(|s| UNIX_EPOCH + Duration::from_secs_f64(s)),
        },
        Err(_) => Info { bestaat: false, map: false, gewijzigd: None },
    }
}

pub fn lees(pad: &Path) -> io::Result<Vec<u8>> {
    let Some((computer, kaal)) = splits(pad) else { return std::fs::read(pad) };
    let a = vraag(&computer, json!({ "plek": "lees", "pad": kaal })).map_err(io_fout)?;
    base64_uit(a["inhoud"].as_str().unwrap_or_default()).ok_or_else(|| io_fout("onleesbaar antwoord".into()))
}

pub fn schrijf(pad: &Path, inhoud: &[u8]) -> io::Result<()> {
    let Some((computer, kaal)) = splits(pad) else { return std::fs::write(pad, inhoud) };
    vraag(&computer, json!({ "plek": "schrijf", "pad": kaal, "inhoud": base64_in(inhoud) })).map(|_| ()).map_err(io_fout)
}

/// Een pad op deze Mac met wat in `pad` staat: `pad` zelf, of van een andere computer een kopie
/// in de gegevensmap, voor wat alleen een bestand hier kan lezen (pdf, werkboek).
pub fn lokaal(pad: &Path) -> io::Result<PathBuf> {
    if splits(pad).is_none() {
        return Ok(pad.to_path_buf());
    }
    let kopie = kopie(pad);
    if let Some(map) = kopie.parent() {
        std::fs::create_dir_all(map)?;
    }
    std::fs::write(&kopie, lees(pad)?)?;
    Ok(kopie)
}

/// Waar `lokaal` de kopie van `pad` zet; een pad op deze Mac is zichzelf.
pub fn kopie(pad: &Path) -> PathBuf {
    match splits(pad) {
        Some((computer, kaal)) => crate::gegevens().join("daar").join(computer).join(kaal.strip_prefix("/").unwrap_or(&kaal)),
        None => pad.to_path_buf(),
    }
}

/// Het antwoord van de dienst op een vraag met `plek`: lezen en schrijven op deze computer.
pub fn beantwoord(vraag: &Value) -> Value {
    let pad = PathBuf::from(vraag["pad"].as_str().unwrap_or_default());
    match vraag["plek"].as_str().unwrap_or_default() {
        "lees_map" => {
            let items: Vec<Value> = lees_map(&pad).into_iter().map(|(p, map)| json!([p, map])).collect();
            json!({ "items": items })
        }
        "info" => {
            let i = info_hier(&pad);
            let s = i.gewijzigd.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs_f64());
            json!({ "bestaat": i.bestaat, "map": i.map, "gewijzigd": s })
        }
        "repo_root" => json!({ "pad": crate::venster::repo_root(&pad) }),
        "lees" => match std::fs::read(&pad) {
            Ok(inhoud) => json!({ "inhoud": base64_in(&inhoud) }),
            Err(fout) => json!({ "fout": fout.to_string() }),
        },
        "schrijf" => {
            let inhoud = base64_uit(vraag["inhoud"].as_str().unwrap_or_default()).unwrap_or_default();
            match std::fs::write(&pad, inhoud) {
                Ok(()) => json!({}),
                Err(fout) => json!({ "fout": fout.to_string() }),
            }
        }
        _ => json!({ "fout": "onbekende vraag" }),
    }
}

const ALFABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_in(bytes: &[u8]) -> String {
    let mut uit = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for stuk in bytes.chunks(3) {
        let n = (stuk[0] as u32) << 16 | (*stuk.get(1).unwrap_or(&0) as u32) << 8 | *stuk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= stuk.len() {
                uit.push(ALFABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                uit.push('=');
            }
        }
    }
    uit
}

pub fn base64_uit(tekst: &str) -> Option<Vec<u8>> {
    let mut uit = Vec::with_capacity(tekst.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for c in tekst.bytes().filter(|c| *c != b'=') {
        n = n << 6 | ALFABET.iter().position(|a| *a == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            uit.push((n >> bits) as u8);
        }
    }
    Some(uit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paden() {
        let p = daar("pc", Path::new("/Users/x/a b"));
        assert_eq!(p, PathBuf::from("/@pc/Users/x/a b"));
        assert_eq!(splits(&p), Some(("pc".into(), PathBuf::from("/Users/x/a b"))));
        assert_eq!(splits(Path::new("/Users/x")), None);
        assert_eq!(zelfde(&p, Path::new("/tmp")), PathBuf::from("/@pc/tmp"));
        assert_eq!(p.join("c").parent(), Some(p.as_path()));
    }

    #[test]
    fn base64() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0, 255, 128, 7, 9]] {
            assert_eq!(base64_uit(&base64_in(bytes)).unwrap(), bytes);
        }
        assert_eq!(base64_in(b"Man"), "TWFu");
    }
}
