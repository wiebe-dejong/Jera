//! Echte repo's in tijdelijke mappen, voor de tests.

use std::path::{Path, PathBuf};

use super::*;

/// Een git-commando dat moet lukken. Geeft wat het schreef.
pub fn g(map: &Path, args: &[&str]) -> String {
    let uit = draai::vraag(map, args, draai::Loop::tot(draai::LEZEN)).unwrap();
    assert!(uit.gelukt, "git {args:?}: {}", uit.fout);
    String::from_utf8_lossy(&uit.uit).trim().to_string()
}

pub fn leeg(naam: &str) -> PathBuf {
    let map = std::env::temp_dir().join(format!("jera-git-{naam}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&map);
    std::fs::create_dir_all(&map).unwrap();
    std::fs::canonicalize(map).unwrap()
}

/// Een lege repo in een eigen tijdelijke map, zonder commits.
pub fn kaal(naam: &str) -> PathBuf {
    let map = leeg(naam);
    g(&map, &["init", "-q", "-b", "main"]);
    wie(&map);
    map
}

/// Een repo met één commit op main.
pub fn repo(naam: &str) -> PathBuf {
    let map = kaal(naam);
    schrijf(&map, "a.txt", "a\n");
    commit_pad(&map, "eerste", &["a.txt"]);
    map
}

fn wie(map: &Path) {
    g(map, &["config", "user.email", "t@t"]);
    g(map, &["config", "user.name", "t"]);
}

pub fn schrijf(map: &Path, naam: &str, inhoud: &str) {
    let pad = map.join(naam);
    std::fs::create_dir_all(pad.parent().unwrap()).unwrap();
    std::fs::write(pad, inhoud).unwrap();
}

pub fn inhoud(map: &Path, naam: &str) -> String {
    std::fs::read_to_string(map.join(naam)).unwrap()
}

/// Commit deze paden, buiten Jera om.
pub fn commit_pad(map: &Path, bericht: &str, paden: &[&str]) {
    for pad in paden {
        g(map, &["--literal-pathspecs", "add", "-A", "--", pad]);
    }
    g(map, &["commit", "-q", "-m", bericht]);
}

pub fn weg(map: &Path) {
    for map in [map.to_path_buf(), map.with_extension("git"), map.with_extension("ander")] {
        let _ = std::fs::remove_dir_all(map);
    }
}

pub fn lees(map: &Path) -> Repo {
    Lezer::default().lees(map, DIEP).unwrap().unwrap()
}

pub fn branch<'a>(r: &'a Repo, naam: &str) -> &'a Branch {
    r.branches.iter().find(|b| b.naam == naam).unwrap()
}

/// Wat er niet gecommit is, als "soort pad".
pub fn staat(map: &Path) -> Vec<String> {
    wijzigingen(map).unwrap().into_iter().map(|w| format!("{} {}", w.soort, w.pad)).collect()
}

/// Een repo met een eigen origin (een kale repo ernaast) en een tweede kloon daarvan, waarin "iemand anders"
/// commit en pusht. Main staat uitgecheckt, feat/a niet; beide staan op origin.
pub fn met_origin(naam: &str) -> (PathBuf, PathBuf) {
    let werk = repo(&format!("{naam}-werk"));
    let origin = werk.with_extension("git");
    let ander = werk.with_extension("ander");
    let _ = std::fs::remove_dir_all(&origin);
    let _ = std::fs::remove_dir_all(&ander);
    g(&werk, &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    g(&werk, &["remote", "add", "origin", origin.to_str().unwrap()]);
    g(&werk, &["branch", "feat/a"]);
    g(&werk, &["push", "-q", "origin", "main", "feat/a"]);
    g(&werk, &["clone", "-q", origin.to_str().unwrap(), ander.to_str().unwrap()]);
    wie(&ander);
    (werk, ander)
}

/// Commit in `map` een bestand op een branch en zet de map terug op de branch waar hij stond.
pub fn commit_op(map: &Path, tak: &str, bestand: &str, tekst: &str) {
    let terug = g(map, &["branch", "--show-current"]);
    g(map, &["switch", "-q", tak]);
    schrijf(map, bestand, tekst);
    commit_pad(map, bestand, &[bestand]);
    g(map, &["switch", "-q", &terug]);
}
