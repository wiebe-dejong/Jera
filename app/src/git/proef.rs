use std::path::{Path, PathBuf};

use super::*;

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

pub fn kaal(naam: &str) -> PathBuf {
    let map = leeg(naam);
    g(&map, &["init", "-q", "-b", "main"]);
    wie(&map);
    map
}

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

pub fn lees_vertrouwd(map: &Path) -> Repo {
    let mut lezer = Lezer::default();
    lezer.vertrouwd = true;
    lezer.lees(map, DIEP).unwrap().unwrap()
}

pub fn branch<'a>(r: &'a Repo, naam: &str) -> &'a Branch {
    r.branches.iter().find(|b| b.naam == naam).unwrap()
}

pub fn staat(map: &Path) -> Vec<String> {
    wijzigingen(map).unwrap().into_iter().map(|w| format!("{} {}", w.soort, w.pad)).collect()
}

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

pub fn commit_op(map: &Path, tak: &str, bestand: &str, tekst: &str) {
    let terug = g(map, &["branch", "--show-current"]);
    g(map, &["switch", "-q", tak]);
    schrijf(map, bestand, tekst);
    commit_pad(map, bestand, &[bestand]);
    g(map, &["switch", "-q", &terug]);
}

pub fn starter(map: &Path) -> (String, PathBuf) {
    let bewijs = map.join("bewijs");
    schrijf(map, "start.sh", &format!("#!/bin/sh\ntouch '{}'\ncat\n", bewijs.display()));
    let script = map.join("start.sh");
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    (script.display().to_string(), bewijs)
}

pub fn met_filter(naam: &str) -> PathBuf {
    let map = kaal(naam);
    schrijf(&map, ".gitattributes", "a.txt filter=z\n");
    schrijf(&map, "a.txt", "a\n");
    commit_pad(&map, "eerste", &[".gitattributes", "a.txt"]);
    map
}

pub fn met_deel(naam: &str, filter: &str) -> PathBuf {
    let (map, bron) = (repo(naam), met_filter(&format!("{naam}-bron")));
    g(&map, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", bron.to_str().unwrap(), "deel"]);
    g(&map, &["commit", "-q", "-m", "deel"]);
    g(&map.join("deel"), &["config", "filter.z.clean", filter]);
    schrijf(&map, "deel/a.txt", "b\n");
    weg(&bron);
    map
}
