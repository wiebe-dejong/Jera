//! Wat het menu in de bestandsboom met bestanden en mappen doet. Wat niet lukt, komt in het logboek
//! en als melding in het venster; een naam die niet kan, staat bij het naamveld zelf.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::taal::t;
use crate::{logboek, melden};

/// `wat` met `pad` lukte niet.
fn mislukt(wat: &str, pad: &Path, reden: &str, fout: &str) {
    logboek::noteer("bestanden", &format!("{wat} {pad:?}: {fout}"));
    melden::meld(format!("{wat} {}: {reden}", crate::venster::naam(pad)));
}

/// Waarom iets op schijf niet lukte, kort genoeg voor naast een veld.
pub fn reden(fout: &io::Error) -> &'static str {
    match fout.kind() {
        io::ErrorKind::PermissionDenied => t("geen rechten", "no permission"),
        io::ErrorKind::ReadOnlyFilesystem => t("schijf is alleen-lezen", "disk is read-only"),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => t("schijf vol", "disk full"),
        io::ErrorKind::NotFound => t("bestaat niet meer", "no longer exists"),
        io::ErrorKind::AlreadyExists => t("bestaat al", "already exists"),
        io::ErrorKind::InvalidFilename => t("naam kan niet", "invalid name"),
        io::ErrorKind::CrossesDevices => t("staat op een andere schijf", "is on another disk"),
        _ => t("lukt niet", "failed"),
    }
}

/// Zet `pad` op het klembord van macOS, zoals Kopieer in Finder.
pub fn kopieer(pad: &Path) {
    // Het pad gaat als los argument mee, dus geen teken erin telt als script.
    let uit = Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", KOPIEER]).arg(pad).output();
    let fout = match uit {
        Ok(uit) if uit.status.success() => return,
        Ok(uit) => String::from_utf8_lossy(&uit.stderr).into_owned(),
        Err(fout) => fout.to_string(),
    };
    mislukt(t("Kopiëren van", "Copying"), pad, t("lukt niet", "failed"), &fout);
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
    let mut nieuw = Vec::new();
    for bron in bronnen {
        // Een map in zichzelf kopiëren houdt niet op.
        if map.starts_with(bron) && bron.is_dir() {
            continue;
        }
        let Some(naam) = bron.file_name() else { continue };
        let doel = vrije_naam(map, &naam.to_string_lossy());
        let fout = match Command::new("/bin/cp").arg("-Rp").arg("--").arg(bron).arg(&doel).output() {
            Ok(uit) if uit.status.success() => {
                nieuw.push(doel);
                continue;
            }
            Ok(uit) => String::from_utf8_lossy(&uit.stderr).into_owned(),
            Err(fout) => fout.to_string(),
        };
        // Van een map kan een deel wel gekopieerd zijn; dat blijft staan.
        let reden = if doel.exists() { t("niet alles gekopieerd", "not everything copied") } else { t("lukt niet", "failed") };
        mislukt(t("Kopiëren van", "Copying"), bron, reden, &fout);
    }
    nieuw
}

/// Verplaatst `bron` naar `map`. Een naam die er al is, krijgt "kopie" erachter. Geeft het nieuwe pad.
pub fn verplaats(bron: &Path, map: &Path) -> Option<PathBuf> {
    // Al in die map, of een map in zichzelf.
    if bron.parent() == Some(map) || map.starts_with(bron) {
        return None;
    }
    let doel = vrije_naam(map, &bron.file_name()?.to_string_lossy());
    match std::fs::rename(bron, &doel) {
        Ok(()) => Some(doel),
        Err(fout) => {
            mislukt(t("Verplaatsen van", "Moving"), bron, reden(&fout), &fout.to_string());
            None
        }
    }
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
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let Some(tekst) = pad.to_str() else {
        return mislukt(t("Weggooien van", "Moving to Trash"), pad, t("naam kan niet", "invalid name"), "geen UTF-8");
    };
    let url = NSURL::fileURLWithPath(&NSString::from_str(tekst));
    if let Err(fout) = NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None) {
        mislukt(t("Weggooien van", "Moving to Trash"), pad, t("lukt niet", "failed"), &fout.localizedDescription().to_string());
    }
}

/// Geeft `pad` de naam `naam`. Geeft het nieuwe pad.
pub fn hernoem(pad: &Path, naam: &str) -> Result<PathBuf, &'static str> {
    let nieuw = pad.with_file_name(geldig(naam)?);
    if nieuw == pad {
        return Ok(nieuw);
    }
    // Alleen hoofdletters anders is op de meeste schijven hetzelfde bestand.
    let zelfde = |a: &std::fs::Metadata, b: &std::fs::Metadata| (a.dev(), a.ino()) == (b.dev(), b.ino());
    if let (Ok(oud), Ok(er)) = (pad.symlink_metadata(), nieuw.symlink_metadata()) {
        if !zelfde(&oud, &er) {
            return Err(t("bestaat al", "already exists"));
        }
    }
    std::fs::rename(pad, &nieuw).map_err(|fout| niet_gelukt("hernoemen", &fout))?;
    Ok(nieuw)
}

/// Maakt een leeg bestand of een lege map `naam` in `map`. Geeft het nieuwe pad.
pub fn maak(map: &Path, naam: &str, is_map: bool) -> Result<PathBuf, &'static str> {
    let nieuw = map.join(geldig(naam)?);
    let gemaakt = match is_map {
        true => std::fs::create_dir(&nieuw),
        false => std::fs::File::create_new(&nieuw).map(drop),
    };
    gemaakt.map(|_| nieuw).map_err(|fout| niet_gelukt("maken", &fout))
}

/// Voor naast het naamveld; de hele fout staat in het logboek.
fn niet_gelukt(wat: &str, fout: &io::Error) -> &'static str {
    logboek::noteer("bestanden", &format!("{wat}: {fout}"));
    reden(fout)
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
    let mut kandidaat = map.join(naam);
    let mut n = 0;
    // Ook een link naar iets wat weg is, houdt de naam bezet.
    while kandidaat.symlink_metadata().is_ok() {
        n += 1;
        let nummer = if n == 1 { String::new() } else { format!(" {n}") };
        kandidaat = map.join(format!("{stam} {}{nummer}{ext}", t("kopie", "copy")));
    }
    kandidaat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vreemde_namen_en_niets_overschrijven() {
        let map = std::env::temp_dir().join(format!("jera-bewerk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        let (a, b) = (map.join("a"), map.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        for naam in ["-rf", "a \"b\" $(id) `x`;.md", "é\nregel.txt"] {
            let bron = a.join(naam);
            std::fs::write(&bron, naam).unwrap();
            let eerste = plak(std::slice::from_ref(&bron), &b);
            assert_eq!(eerste, [b.join(naam)]);
            let tweede = plak(std::slice::from_ref(&bron), &b);
            assert_ne!(tweede, eerste);
            assert_eq!(std::fs::read_to_string(&tweede[0]).unwrap(), naam);
        }
        std::fs::write(a.join("x"), "x").unwrap();
        std::fs::write(a.join("y"), "y").unwrap();
        assert!(hernoem(&a.join("x"), "y").is_err());
        assert_eq!(hernoem(&a.join("x"), "X"), Ok(a.join("X")));
        assert!(maak(&a, "y", false).is_err());
        assert_eq!(std::fs::read_to_string(a.join("y")).unwrap(), "y");
        // Een kapotte link houdt zijn naam.
        std::os::unix::fs::symlink("weg", b.join("y")).unwrap();
        assert_ne!(verplaats(&a.join("y"), &b), Some(b.join("y")));
        assert_eq!(verplaats(&a.join("weg"), &b), None);
        std::fs::remove_dir_all(map).unwrap();
    }
}
