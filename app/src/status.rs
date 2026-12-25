//! De status van een sessie, gelezen uit `~/.claude/sessions/<pid>.json` van Claude Code.
//! Het formaat staat niet in de documentatie; de meting staat in `research/sessies.md`.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::claude;
use crate::taal::t;

/// Van dringend naar niet dringend: de kleinste is de dringendste.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Status {
    Toestemming,
    Antwoord,
    NetKlaar,
    Bezig,
    Idle,
}

impl Status {
    /// Wacht de sessie op mij.
    pub fn wacht(self) -> bool {
        matches!(self, Status::Antwoord | Status::Toestemming | Status::NetKlaar)
    }

    /// Het woord van de status, voor onder de muis.
    pub fn woord(self) -> &'static str {
        match self {
            Status::Bezig => t("bezig", "working"),
            Status::Antwoord => t("wacht op antwoord", "waiting for answer"),
            Status::Toestemming => t("wacht op toestemming", "waiting for permission"),
            Status::NetKlaar => t("net klaar", "just finished"),
            Status::Idle => "idle",
        }
    }

    /// Het woord dat een schermlezer zegt. "Idle" in een Nederlandse zin is niet te verstaan.
    pub fn gezegd(self) -> &'static str {
        match self {
            Status::Idle => t("klaar", "idle"),
            _ => self.woord(),
        }
    }
}

/// Wat het sessiebestand zegt. Of ik een klare sessie al gezien heb, weet alleen Jera.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gelezen {
    Bezig,
    Antwoord,
    Toestemming,
    Klaar,
}

/// Eén sessiebestand: de stand, en waar de agents van de sessie staan.
pub struct Bestand {
    /// Leeg als Claude Code iets meldt wat Jera niet kent.
    pub gelezen: Option<Gelezen>,
    /// Claude is klaar, maar een commando van hem loopt nog op de achtergrond.
    pub shell: bool,
    pub id: String,
    pub cwd: PathBuf,
}

/// De stand in een sessiebestand. `None` als er iets staat wat Jera niet kent.
pub fn stand(json: &serde_json::Value) -> Option<Gelezen> {
    match (json["status"].as_str()?, json["waitingFor"].as_str()) {
        ("busy", _) => Some(Gelezen::Bezig),
        // shell: Claude is klaar, er draait alleen nog een shell op de achtergrond.
        ("idle" | "shell", _) => Some(Gelezen::Klaar),
        ("waiting", Some("permission prompt")) => Some(Gelezen::Toestemming),
        ("waiting", _) => Some(Gelezen::Antwoord),
        _ => None,
    }
}

/// De stand, met bezig voor wat Jera niet kent: dan doet ze niets waar een sessie last van heeft.
pub fn gelezen(json: &serde_json::Value) -> Gelezen {
    stand(json).unwrap_or(Gelezen::Bezig)
}

/// Leest de sessiebestanden. De sleutel is het pid van de ouder van Claude,
/// bij een sessie van Jera de shell die de terminal start.
#[derive(Default)]
pub struct Lezer {
    /// De onbekende woorden voor een status die al in het logboek staan.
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
