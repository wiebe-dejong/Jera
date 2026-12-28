use std::{
    collections::BTreeMap,
    io::{BufRead, Read},
    path::{Path, PathBuf},
    sync::{Mutex, Once, RwLock},
    time::{Duration, SystemTime},
};

use serde_json::Value;

const VARIABELE: &str = "CLAUDE_CONFIG_DIR";

const SHELL_WACHT: Duration = Duration::from_secs(10);

pub const KOP: u64 = 2 << 20;

pub type Stempel = (SystemTime, u64);

type Onthouden = BTreeMap<PathBuf, (Stempel, Value)>;

static VERLEGD: RwLock<Option<PathBuf>> = RwLock::new(None);

pub fn map() -> PathBuf {
    let verlegd = VERLEGD.read().unwrap_or_else(|fout| fout.into_inner()).clone();
    verlegd.unwrap_or_else(|| crate::thuis().join(".claude"))
}

pub fn zoek_map() {
    static EEN_KEER: Once = Once::new();
    EEN_KEER.call_once(|| {
        let zet = |map: Option<PathBuf>| *VERLEGD.write().unwrap_or_else(|fout| fout.into_inner()) = map;
        if let Some(map) = std::env::var_os(VARIABELE).map(PathBuf::from).filter(|map| map.is_absolute()) {
            return zet(Some(map));
        }
        let onthouden = crate::gegevens().join("claude-map.txt");
        let vorige = std::fs::read_to_string(&onthouden).ok().map(PathBuf::from).filter(|map| map.is_absolute());
        zet(vorige.clone());
        std::thread::spawn(move || {
            let Some(nu) = uit_shell(crate::programma::shell(), SHELL_WACHT) else { return crate::logboek::noteer("claude", "de shell zei niet waar de map van Claude Code staat") };
            if nu == vorige {
                return;
            }
            let bewaard = match &nu {
                Some(map) => crate::opslag::schrijf(&onthouden, map.to_string_lossy().as_bytes()),
                None => std::fs::remove_file(&onthouden),
            };
            if let Err(fout) = bewaard {
                crate::logboek::noteer("claude", &format!("de map van Claude Code onthouden: {fout}"));
            }
            zet(nu);
        });
    });
}

fn uit_shell(shell: &Path, wacht: Duration) -> Option<Option<PathBuf>> {
    let map = PathBuf::from(crate::programma::vraag_shell(shell, &format!("/usr/bin/printenv {VARIABELE}"), wacht)?);
    Some(Some(map).filter(|map| map.is_absolute()))
}

pub fn projectcode(pad: &Path) -> String {
    pad.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

pub fn gesprek(id: &str) -> Option<PathBuf> {
    let naam = format!("{id}.jsonl");
    std::fs::read_dir(map().join("projects")).ok()?.flatten().map(|d| d.path().join(&naam)).find(|p| p.is_file())
}

pub fn map_van(id: &str) -> Option<PathBuf> {
    kop(&gesprek(id)?, false).0
}

pub fn kop(pad: &Path, met_titel: bool) -> (Option<PathBuf>, Option<String>) {
    let (mut map, mut titel) = (None, None);
    let Ok(bestand) = std::fs::File::open(pad) else { return (map, titel) };
    let mut lezer = std::io::BufReader::new(bestand.take(KOP));
    let mut regel = Vec::new();
    while map.is_none() || (met_titel && titel.is_none()) {
        regel.clear();
        if !lezer.read_until(b'\n', &mut regel).is_ok_and(|n| n > 0) {
            break;
        }
        let tekst = String::from_utf8_lossy(&regel);
        let is_titel = met_titel && titel.is_none() && tekst.contains("\"ai-title\"");
        if !is_titel && !(map.is_none() && tekst.contains("\"cwd\"")) {
            continue;
        }
        let Ok(json) = serde_json::from_str::<Value>(&tekst) else { continue };
        if map.is_none() {
            map = json["cwd"].as_str().map(PathBuf::from);
        }
        if is_titel && json["type"] == "ai-title" {
            titel = json["aiTitle"].as_str().map(str::trim).filter(|titel| !titel.is_empty()).map(str::to_string);
        }
    }
    (map, titel)
}

pub fn stempel(pad: &Path) -> Option<Stempel> {
    let info = std::fs::metadata(pad).ok()?;
    Some((info.modified().ok()?, info.len()))
}

pub fn sessies() -> Vec<Value> {
    static ONTHOUDEN: Mutex<Onthouden> = Mutex::new(BTreeMap::new());
    sessies_in(&map().join("sessions"), &mut crate::opslag::slot(&ONTHOUDEN))
}

pub fn sessies_vers() -> Vec<Value> {
    sessies_in(&map().join("sessions"), &mut Onthouden::new())
}

fn sessies_in(map: &Path, onthouden: &mut Onthouden) -> Vec<Value> {
    let mut vorige = std::mem::take(onthouden);
    let Ok(bestanden) = std::fs::read_dir(map) else { return Vec::new() };
    bestanden
        .flatten()
        .map(|bestand| bestand.path())
        .filter(|pad| pad.extension().is_some_and(|e| e == "json"))
        .filter_map(|pad| {
            let stempel = stempel(&pad)?;
            let json = match vorige.remove(&pad) {
                Some((toen, json)) if toen == stempel => json,
                _ => serde_json::from_slice(&std::fs::read(&pad).ok()?).ok()?,
            };
            onthouden.insert(pad, (stempel, json.clone()));
            let proces = proces(u32::try_from(json["pid"].as_u64()?).ok()?)?;
            (proces.begon() <= stempel.0 + Duration::from_secs(1)).then_some(json)
        })
        .collect()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Proces {
    pub ouder: u32,
    pub start: (u64, u64),
    pub terminal: bool,
    pub naam: String,
}

impl Proces {
    fn begon(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.start.0) + Duration::from_micros(self.start.1)
    }
}

pub fn proces(pid: u32) -> Option<Proces> {
    let info = crate::proces::info(pid)?;
    let naam: Vec<u8> = info.pbi_name.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    Some(Proces {
        ouder: info.pbi_ppid,
        start: (info.pbi_start_tvsec, info.pbi_start_tvusec),
        terminal: info.e_tdev != u32::MAX && info.e_tdev != 0,
        naam: String::from_utf8_lossy(&naam).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kapotte_regels_in_een_gesprek() {
        let map = crate::opslag::testmap("claude-kop");
        let pad = map.join("a.jsonl");
        let mut inhoud = b"{\"type\":\"user\",\"cwd\":\"/x\n\xff\xfe \"cwd\"\n".to_vec();
        inhoud.extend(b"{\"type\":\"user\",\"cwd\":\"/x/mijn map\",\"message\":\"over \\\"ai-title\\\"\"}\n{\"type\":\"ai-title\",\"aiTi");
        std::fs::write(&pad, &inhoud).unwrap();
        assert_eq!(kop(&pad, true), (Some("/x/mijn map".into()), None), "de titel is nog half");
        inhoud.extend(b"tle\":\"Titel\"}\n");
        std::fs::write(&pad, &inhoud).unwrap();
        assert_eq!(kop(&pad, true), (Some("/x/mijn map".into()), Some("Titel".into())));
        assert_eq!(kop(&map.join("weg.jsonl"), true), (None, None));
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn de_map_uit_de_shell() {
        use std::os::unix::fs::PermissionsExt;
        let map = crate::opslag::testmap("claude-shell");
        for (regel, verwacht) in [
            ("echo welkom; export CLAUDE_CONFIG_DIR='/x/mijn claude'", Some(Some("/x/mijn claude".into()))),
            ("unset CLAUDE_CONFIG_DIR", Some(None)),
            ("exit 1", None),
            ("sleep 60 & export CLAUDE_CONFIG_DIR=/x", Some(Some("/x".into()))),
            ("sleep 60", None),
        ] {
            let shell = map.join("shell");
            std::fs::write(&shell, format!("#!/bin/sh\n{regel}\neval \"$2\"\n")).unwrap();
            std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
            let begin = std::time::Instant::now();
            assert_eq!(uit_shell(&shell, Duration::from_secs(5)), verwacht, "{regel}");
            assert!(begin.elapsed() < Duration::from_secs(30), "{regel}");
        }
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn alleen_sessies_die_draaien() {
        let map = crate::opslag::testmap("claude-sessies");
        let zet = |naam: &str, inhoud: String| std::fs::write(map.join(naam), inhoud).unwrap();
        let ik = std::process::id();
        zet("goed.json", format!("{{\"pid\":{ik},\"sessionId\":\"goed\"}}"));
        zet("hergebruikt.json", format!("{{\"pid\":{ik},\"sessionId\":\"oud\"}}"));
        std::fs::File::options().write(true).open(map.join("hergebruikt.json")).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        zet("weg.json", "{\"pid\":99999999}".into());
        zet("kapot.json", "{\"pid\":".into());
        zet("anders.json", "[1]".into());
        let ids = |onthouden: &mut Onthouden| -> Vec<String> {
            sessies_in(&map, onthouden).iter().map(|s| s["sessionId"].as_str().unwrap().into()).collect()
        };
        let mut onthouden = Onthouden::new();
        assert_eq!(ids(&mut onthouden), ["goed"]);

        let toen = std::fs::metadata(map.join("goed.json")).unwrap().modified().unwrap();
        zet("goed.json", format!("{{\"pid\":{ik},\"sessionId\":\"fout\"}}"));
        std::fs::File::options().write(true).open(map.join("goed.json")).unwrap().set_modified(toen).unwrap();
        assert_eq!(ids(&mut onthouden), ["goed"], "zelfde tijd en maat: niet opnieuw gelezen");
        assert_eq!(ids(&mut Onthouden::new()), ["fout"], "vers");
        zet("goed.json", format!("{{\"pid\":{ik},\"sessionId\":\"anders\"}}"));
        assert_eq!(ids(&mut onthouden), ["anders"]);
        zet("goed.json", "{\"pid\":99999999}".into());
        assert_eq!(ids(&mut onthouden), [""; 0]);
        std::fs::remove_dir_all(map).unwrap();
    }
}
