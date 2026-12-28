use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::claude;
use crate::taal::t;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Status {
    Toestemming,
    Antwoord,
    NetKlaar,
    Bezig,
    Idle,
}

impl Status {
    pub fn wacht(self) -> bool {
        matches!(self, Status::Antwoord | Status::Toestemming | Status::NetKlaar)
    }

    pub fn woord(self) -> &'static str {
        match self {
            Status::Bezig => t("bezig", "working"),
            Status::Antwoord => t("wacht op antwoord", "waiting for answer"),
            Status::Toestemming => t("wacht op toestemming", "waiting for permission"),
            Status::NetKlaar => t("net klaar", "just finished"),
            Status::Idle => "idle",
        }
    }

    pub fn gezegd(self) -> &'static str {
        match self {
            Status::Idle => t("klaar", "idle"),
            _ => self.woord(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gelezen {
    Bezig,
    Antwoord,
    Toestemming,
    Klaar,
}

pub struct Bestand {
    pub gelezen: Option<Gelezen>,
    pub shell: bool,
    pub id: String,
    pub cwd: PathBuf,
}

pub fn stand(json: &serde_json::Value) -> Option<Gelezen> {
    match (json["status"].as_str()?, json["waitingFor"].as_str()) {
        ("busy", _) => Some(Gelezen::Bezig),
        ("idle" | "shell", _) => Some(Gelezen::Klaar),
        ("waiting", Some("permission prompt")) => Some(Gelezen::Toestemming),
        ("waiting", _) => Some(Gelezen::Antwoord),
        _ => None,
    }
}

pub fn gelezen(json: &serde_json::Value) -> Gelezen {
    stand(json).unwrap_or(Gelezen::Bezig)
}

#[derive(Default)]
pub struct Lezer {
    onbekend: HashSet<String>,
}

impl Lezer {
    pub fn lees(&mut self) -> HashMap<u32, Bestand> {
        let mut uit = HashMap::new();
        for json in claude::sessies() {
            let Some(proces) = json["pid"].as_u64().and_then(|pid| claude::proces(pid as u32)) else { continue };
            if let Some(woord) = json["status"].as_str().filter(|_| stand(&json).is_none()) {
                if self.onbekend.insert(woord.to_string()) {
                    crate::logboek::noteer("status", &format!("Claude Code meldt een onbekende status: {woord}"));
                }
            }
            let id = json["sessionId"].as_str().unwrap_or_default().to_string();
            let cwd = PathBuf::from(json["cwd"].as_str().unwrap_or_default());
            uit.insert(proces.ouder, Bestand { gelezen: stand(&json), shell: json["status"] == "shell", id, cwd });
        }
        uit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_op_de_achtergrond_is_klaar() {
        for (status, verwacht) in [("busy", Gelezen::Bezig), ("shell", Gelezen::Klaar), ("idle", Gelezen::Klaar)] {
            assert_eq!(stand(&serde_json::json!({ "status": status })), Some(verwacht), "{status}");
        }
    }

    #[test]
    fn een_onbekende_status_is_geen_zekerheid() {
        for json in [serde_json::json!({ "status": "dromen" }), serde_json::json!({ "status": 3 }), serde_json::json!({})] {
            assert_eq!((stand(&json), gelezen(&json)), (None, Gelezen::Bezig));
        }
    }
}
