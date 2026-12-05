//! Wat het menu in de bestandsboom met bestanden en mappen doet.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::plek;
use crate::taal::t;

/// Op een andere computer doet de dienst daar het werk, met deze zelfde functies.
fn daar(pad: &Path, vraag: Value) -> Option<(String, Result<Value, String>)> {
    let (computer, _) = plek::splits(pad)?;
    let uit = plek::vraag(&computer, vraag);
    Some((computer, uit))
}

/// Een pad uit een antwoord van daar, op die computer.
fn pad_van(computer: &str, v: &Value) -> Option<PathBuf> {
    Some(plek::daar(computer, Path::new(v.as_str()?)))
}

/// Een fout van daar als een van de vaste woorden van hier.
fn fout_van(fout: &str) -> &'static str {
    [t("bestaat al", "already exists"), t("geen naam", "no name"), t("geen / in een naam", "no / in a name")]
        .into_iter()
        .find(|w| *w == fout)
        .unwrap_or(t("lukt niet", "failed"))
}

/// Het antwoord van de dienst op een vraag met `bewerk`.
pub fn beantwoord(v: &Value) -> Value {
    let pad = |k: &str| PathBuf::from(v[k].as_str().unwrap_or_default());
    let tekst = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    match v["bewerk"].as_str().unwrap_or_default() {
        "neerzetten" => {
            let doel = vrije_naam(&pad("map"), &tekst("naam"));
            let inhoud = plek::base64_uit(&tekst("inhoud")).unwrap_or_default();
            let gelukt = match v["is_map"].as_bool().unwrap_or(false) {
                true => std::fs::create_dir(&doel).is_ok(),
                false => std::fs::write(&doel, inhoud).is_ok(),
            };
            if gelukt { json!({ "pad": doel }) } else { json!({ "fout": t("lukt niet", "failed") }) }
        }
        "verplaats" => json!({ "pad": verplaats(&pad("bron"), &pad("map")) }),
        "prullenmand" => {
            prullenmand(&pad("pad"));
            json!({})
        }
        "hernoem" => match hernoem(&pad("pad"), &tekst("naam")) {
            Ok(nieuw) => json!({ "pad": nieuw }),
            Err(fout) => json!({ "fout": fout }),
        },
        "maak" => match maak(&pad("map"), &tekst("naam"), v["is_map"].as_bool().unwrap_or(false)) {
            Ok(nieuw) => json!({ "pad": nieuw }),
            Err(fout) => json!({ "fout": fout }),
        },
        _ => json!({ "fout": "onbekende vraag" }),
    }
}

/// Zet bestanden en mappen van deze Mac neer in `map` op een andere computer.
fn plak_daar(bronnen: &[PathBuf], map: &Path) -> Vec<PathBuf> {
    let kaal = plek::kaal(map);
    let mut nieuw = Vec::new();
    for bron in bronnen {
        let Some(naam) = bron.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let is_map = bron.is_dir();
        let inhoud = if is_map { Vec::new() } else { std::fs::read(bron).unwrap_or_default() };
        let vraag = json!({ "bewerk": "neerzetten", "map": kaal, "naam": naam, "is_map": is_map, "inhoud": plek::base64_in(&inhoud) });
        let Some((computer, Ok(a))) = daar(map, vraag) else { continue };
        let Some(doel) = pad_van(&computer, &a["pad"]) else { continue };
        if is_map {
            // Wat in de map staat, komt erin.
            let kinderen: Vec<PathBuf> = std::fs::read_dir(bron).into_iter().flatten().flatten().map(|e| e.path()).collect();
            plak_daar(&kinderen, &doel);
        }
        nieuw.push(doel);
    }
    nieuw
}

/// Zet `pad` op het klembord van macOS, zoals Kopieer in Finder.
pub fn kopieer(pad: &Path) {
    // Finder kent geen bestand op een andere computer.
    if plek::splits(pad).is_some() {
        return;
    }
    let _ = Command::new("osascript")
        .args(["-l", "JavaScript", "-e", KOPIEER])
        .arg(pad)
        .status();
}

const KOPIEER: &str = r#"function run(argv) {
    ObjC.import("AppKit");
    const pb = $.NSPasteboard.generalPasteboard;
    pb.clearContents;
    pb.writeObjects($(argv.map(p => $.NSURL.fileURLWithPath(p))));
}"#;

/// Kopieert `bronnen` naar `map`. Een naam die er al is, krijgt "kopie" erachter, zoals in Finder.
/// Geeft de nieuwe paden.
pub fn plak(bronnen: &[PathBuf], map: &Path) -> Vec<PathBuf> {
    if plek::splits(map).is_some() {
        return plak_daar(bronnen, map);
    }
    let mut nieuw = Vec::new();
    for bron in bronnen {
        // Een map in zichzelf kopiëren houdt niet op.
        if map.starts_with(bron) && bron.is_dir() {
            continue;
        }
        let Some(naam) = bron.file_name() else { continue };
        let doel = vrije_naam(map, &naam.to_string_lossy());
        if Command::new("cp").arg("-Rp").arg(bron).arg(&doel).status().is_ok_and(|s| s.success()) {
            nieuw.push(doel);
        }
    }
    nieuw
}

/// Verplaatst `bron` naar `map`. Een naam die er al is, krijgt "kopie" erachter. Geeft het nieuwe pad.
pub fn verplaats(bron: &Path, map: &Path) -> Option<PathBuf> {
    if plek::splits(bron).is_some() || plek::splits(map).is_some() {
        if plek::splits(bron).map(|(c, _)| c) != plek::splits(map).map(|(c, _)| c) {
            return None;
        }
        let (computer, a) = daar(map, json!({ "bewerk": "verplaats", "bron": plek::kaal(bron), "map": plek::kaal(map) }))?;
        return pad_van(&computer, &a.ok()?["pad"]);
    }
    // Al in die map, of een map in zichzelf.
    if bron.parent() == Some(map) || map.starts_with(bron) {
        return None;
    }
    let doel = vrije_naam(map, &bron.file_name()?.to_string_lossy());
    std::fs::rename(bron, &doel).ok().map(|_| doel)
}

/// `pad` vanaf `root`, de hoofdmap van het project. De hoofdmap zelf is `.`.
pub fn vanaf(pad: &Path, root: &Path) -> String {
    match pad.strip_prefix(root) {
        Ok(rest) if rest.as_os_str().is_empty() => ".".to_string(),
        Ok(rest) => rest.display().to_string(),
        Err(_) => pad.display().to_string(),
    }
}

/// Verplaatst `pad` naar de prullenmand.
pub fn prullenmand(pad: &Path) {
    if daar(pad, json!({ "bewerk": "prullenmand", "pad": plek::kaal(pad) })).is_some() {
        return;
    }
    let _ = Command::new("trash").arg(pad).status();
}

/// Geeft `pad` de naam `naam`. Geeft het nieuwe pad.
pub fn hernoem(pad: &Path, naam: &str) -> Result<PathBuf, &'static str> {
    if let Some((computer, a)) = daar(pad, json!({ "bewerk": "hernoem", "pad": plek::kaal(pad), "naam": naam })) {
        let a = a.map_err(|f| fout_van(&f))?;
        return pad_van(&computer, &a["pad"]).ok_or(t("lukt niet", "failed"));
    }
    let nieuw = pad.with_file_name(geldig(naam)?);
    if nieuw == pad {
        return Ok(nieuw);
    }
    // Alleen hoofdletters anders is op macOS hetzelfde bestand.
    if nieuw.exists() && !naam.eq_ignore_ascii_case(&pad.file_name().unwrap_or_default().to_string_lossy()) {
        return Err(t("bestaat al", "already exists"));
    }
    std::fs::rename(pad, &nieuw).map_err(|_| t("lukt niet", "failed"))?;
    Ok(nieuw)
}

/// Maakt een leeg bestand of een lege map `naam` in `map`. Geeft het nieuwe pad.
pub fn maak(map: &Path, naam: &str, is_map: bool) -> Result<PathBuf, &'static str> {
    if let Some((computer, a)) = daar(map, json!({ "bewerk": "maak", "map": plek::kaal(map), "naam": naam, "is_map": is_map })) {
        let a = a.map_err(|f| fout_van(&f))?;
        return pad_van(&computer, &a["pad"]).ok_or(t("lukt niet", "failed"));
    }
    let nieuw = map.join(geldig(naam)?);
    if nieuw.exists() {
        return Err(t("bestaat al", "already exists"));
    }
    let gelukt = match is_map {
        true => std::fs::create_dir(&nieuw).is_ok(),
        false => std::fs::File::create_new(&nieuw).is_ok(),
    };
    if gelukt { Ok(nieuw) } else { Err(t("lukt niet", "failed")) }
}

fn geldig(naam: &str) -> Result<&str, &'static str> {
    match naam {
        "" | "." | ".." => Err(t("geen naam", "no name")),
        _ if naam.contains('/') => Err(t("geen / in een naam", "no / in a name")),
        _ => Ok(naam),
    }
}

/// `naam` in `map`, of "naam kopie", "naam kopie 2", enzovoort als die er al is.
fn vrije_naam(map: &Path, naam: &str) -> PathBuf {
    let (stam, ext) = match naam.rfind('.') {
        Some(i) if i > 0 => naam.split_at(i),
        _ => (naam, ""),
    };
    (0..)
        .map(|n| match n {
            0 => naam.to_string(),
            1 => format!("{stam} {}{ext}", t("kopie", "copy")),
            _ => format!("{stam} {} {n}{ext}", t("kopie", "copy")),
        })
        .map(|naam| map.join(naam))
        .find(|pad| !pad.exists())
        .expect("een vrije naam")
}
