//! De status van een sessie, gelezen uit `~/.claude/sessions/<pid>.json` van Claude Code.
//! Het formaat staat niet in de documentatie; de meting staat in `research/sessies.md`.

use std::{collections::HashMap, path::PathBuf, process::Command};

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
    pub gelezen: Gelezen,
    pub id: String,
    pub cwd: PathBuf,
}

/// De stand in een sessiebestand.
pub fn gelezen(json: &serde_json::Value) -> Gelezen {
    match (json["status"].as_str(), json["waitingFor"].as_str()) {
        // shell: Claude is klaar, er draait alleen nog een shell op de achtergrond.
        (Some("idle" | "shell"), _) => Gelezen::Klaar,
        (Some("waiting"), Some("permission prompt")) => Gelezen::Toestemming,
        (Some("waiting"), _) => Gelezen::Antwoord,
        _ => Gelezen::Bezig,
    }
}

/// Leest de sessiebestanden. De sleutel is het pid van de ouder van Claude,
/// bij een sessie van Jera de shell die de terminal start.
#[derive(Default)]
pub struct Lezer {
    ouders: HashMap<u32, u32>,
}

impl Lezer {
    pub fn lees(&mut self) -> HashMap<u32, Bestand> {
        let mut uit = HashMap::new();
        for json in claude::sessies() {
            let Some(pid) = json["pid"].as_u64().map(|p| p as u32) else { continue };
            let gelezen = gelezen(&json);
            if let Some(ouder) = self.ouder(pid) {
                let id = json["sessionId"].as_str().unwrap_or_default().to_string();
                let cwd = PathBuf::from(json["cwd"].as_str().unwrap_or_default());
                uit.insert(ouder, Bestand { gelezen, id, cwd });
            }
        }
        uit
    }

    /// De ouder van `pid`. `ps` draait alleen als er een onbekend pid bij komt.
    fn ouder(&mut self, pid: u32) -> Option<u32> {
        if !self.ouders.contains_key(&pid) {
            let uit = Command::new("ps").args(["-A", "-o", "pid=,ppid="]).output().ok()?;
            self.ouders = String::from_utf8_lossy(&uit.stdout)
                .lines()
                .filter_map(|regel| {
                    let mut delen = regel.split_whitespace().map(|d| d.parse().ok());
                    Some((delen.next()??, delen.next()??))
                })
                .collect();
        }
        self.ouders.get(&pid).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_op_de_achtergrond_is_klaar() {
        for (status, verwacht) in [("busy", Gelezen::Bezig), ("shell", Gelezen::Klaar), ("idle", Gelezen::Klaar)] {
            assert_eq!(gelezen(&serde_json::json!({ "status": status })), verwacht, "{status}");
        }
    }
}
