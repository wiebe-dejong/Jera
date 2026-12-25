//! Claude-sessies die buiten deze Jera draaien, zoals in een andere terminal, en ze overnemen. Ze
//! staan in `~/.claude/sessions`, zie `research/sessies.md`.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::claude::{self, Proces};
use crate::poorten::VARIABELE;
use crate::status::{Gelezen, stand};
use crate::taal::t;

/// Zo lang krijgt Claude om te stoppen.
const STOP_WACHT: Duration = Duration::from_secs(10);

/// Een sessie van buiten.
#[derive(Clone, PartialEq, Debug)]
pub struct Buiten {
    pub pid: u32,
    /// Het proces zoals het in de lijst kwam. Alleen datzelfde proces neemt Jera over.
    proces: Proces,
    /// De hoofdmap van de tab waar ze bij hoort, en haar eigen map.
    pub root: PathBuf,
    pub map: PathBuf,
    pub titel: String,
    /// `None`: Claude Code meldt iets wat Jera niet kent.
    pub stand: Option<Gelezen>,
    /// Ze doet niets, dus stoppen kost geen werk. Anders vraagt Jera het eerst.
    pub rust: bool,
    /// Of ze over te nemen is: niet als ze in een andere Jera of zonder terminal draait.
    pub over: bool,
}

/// Waar een proces draait.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Plek {
    DezeJera,
    AndereJera,
    Terminal,
    /// Zonder terminal, zoals een achtergrondsessie of een editor. Of het is geen Claude, of niet te zeggen.
    Anders,
}

/// Leest de sessies van buiten. Een proces verandert niet van plek, dus die onthoudt de lezer.
#[derive(Default)]
pub struct Lezer {
    plekken: HashMap<u32, (Proces, Plek)>,
}

impl Lezer {
    /// De sessies van buiten in de projecten met deze hoofdmappen, op volgorde van starten.
    pub fn lees(&mut self, roots: &[PathBuf], repo_root: fn(&Path) -> PathBuf) -> Vec<Buiten> {
        let mut plekken = HashMap::new();
        let mut uit = Vec::new();
        for json in claude::sessies() {
            let Some((pid, map, id)) = velden(&json) else { continue };
            let Some(root) = root_van(&map, roots, &crate::thuis(), repo_root) else { continue };
            let Some(proces) = claude::proces(pid) else { continue };
            let plek = match self.plekken.get(&pid) {
                Some((toen, plek)) if *toen == proces => *plek,
                _ => plek(pid, &proces),
            };
            plekken.insert(pid, (proces.clone(), plek));
            let stand = stand(&json);
            // Zonder terminal en zonder status is het een los commando, zoals `claude -p`.
            if plek == Plek::DezeJera || (plek == Plek::Anders && stand.is_none()) {
                continue;
            }
            let gesprek = claude::map().join("projects").join(claude::projectcode(&map)).join(format!("{id}.jsonl"));
            let titel = std::fs::metadata(&gesprek)
                .ok()
                .and_then(|info| crate::oud::kop(&gesprek, info.len()).1)
                .or_else(|| json["name"].as_str().filter(|naam| !naam.is_empty()).map(str::to_string))
                .unwrap_or_else(|| crate::venster::naam(&map));
            uit.push(Buiten { pid, root, titel, stand, rust: in_rust(&json), over: plek == Plek::Terminal, proces, map });
        }
        self.plekken = plekken;
        uit.sort_by_key(|sessie| (sessie.proces.start, sessie.pid));
        uit
    }
}

/// Het pid, de map en het id uit een sessiebestand.
fn velden(json: &Value) -> Option<(u32, PathBuf, &str)> {
    let id = json["sessionId"].as_str().filter(|id| is_id(id))?;
    let map = json["cwd"].as_str().map(PathBuf::from).filter(|map| map.is_absolute())?;
    Some((json["pid"].as_u64()?.try_into().ok()?, map, id))
}

/// Een id gaat in een commando voor de shell, dus er mag niets anders in staan.
fn is_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// `shell` telt niet als rust: de achtergrondtaak stopt mee.
fn in_rust(json: &Value) -> bool {
    json["status"] == "idle"
}

/// De hoofdmap waar `map` bij hoort. Onder de thuismap ligt elk project: die telt alleen zelf.
fn root_van(map: &Path, roots: &[PathBuf], thuis: &Path, repo_root: fn(&Path) -> PathBuf) -> Option<PathBuf> {
    let onder = roots.iter().filter(|root| if *root == thuis { map == thuis } else { map.starts_with(root) });
    let onder = onder.max_by_key(|root| root.components().count()).cloned();
    // Een worktree ligt ergens anders dan zijn repo.
    onder.or_else(|| Some(repo_root(map)).filter(|root| roots.contains(root) && *root != thuis))
}

fn plek(pid: u32, proces: &Proces) -> Plek {
    let ik = std::process::id();
    let mut hoger = proces.ouder;
    for _ in 0..32 {
        if hoger == ik {
            return Plek::DezeJera;
        }
        let Some(ouder) = claude::proces(hoger) else { break };
        if ouder.naam.eq_ignore_ascii_case("jera") {
            return Plek::AndereJera;
        }
        hoger = ouder.ouder;
    }
    let commando = ps(&["-ww", "-o", "command="], pid);
    let met_omgeving = ps(&["-E", "-ww", "-o", "command="], pid);
    // Wat los van zijn ouder draait, zoals in tmux, heeft het kenmerk nog in zijn omgeving.
    let omgeving = met_omgeving.strip_prefix(&commando).unwrap_or(&met_omgeving);
    match omgeving.split(&format!(" {VARIABELE}=")).nth(1).and_then(|k| k.split_once('-')?.0.parse::<u32>().ok()) {
        Some(jera) if jera == ik => return Plek::DezeJera,
        Some(jera) if claude::proces(jera).is_some() => return Plek::AndereJera,
        _ => {}
    }
    match proces.terminal && is_claude(&commando) {
        true => Plek::Terminal,
        false => Plek::Anders,
    }
}

fn ps(args: &[&str], pid: u32) -> String {
    let uit = Command::new("/bin/ps").args(args).args(["-p", &pid.to_string()]).output();
    uit.map(|uit| String::from_utf8_lossy(&uit.stdout).trim().to_string()).unwrap_or_default()
}

/// Of dit commando Claude Code is: `claude`, zijn versie in `…/claude/versions/`, of een script
/// daarvan achter een tolk.
fn is_claude(commando: &str) -> bool {
    commando.split_whitespace().take(2).enumerate().any(|(plek, woord)| {
        (woord.rsplit('/').next() == Some("claude") && (plek == 0 || woord.contains('/')))
            || woord.contains("/claude/versions/")
            || woord.contains("/claude-code/")
    })
}

/// Waarom een sessie niet gestopt is.
#[derive(PartialEq, Debug)]
pub enum Niet {
    /// Ze doet intussen iets, en daar is nog niet naar gevraagd.
    Bezig,
    Fout(String),
}

/// Stopt een sessie van buiten en wacht tot ze weg is. Geeft het id van haar gesprek, of niets als
/// ze er nog geen heeft. Met `toch` ook als ze bezig is.
pub fn stop(sessie: &Buiten, toch: bool) -> Result<Option<String>, Niet> {
    let weg = || Niet::Fout(t("De sessie draait daar niet meer.", "The session is no longer running there.").into());
    // De lijst kan verouderd zijn: het moet nog hetzelfde proces zijn, nog Claude, op een plek waar het mag.
    let bestand = claude::sessies().into_iter().find(|json| json["pid"] == sessie.pid).ok_or_else(weg)?;
    let (_, _, id) = velden(&bestand).ok_or_else(weg)?;
    let proces = claude::proces(sessie.pid).filter(|nu| *nu == sessie.proces).ok_or_else(weg)?;
    if plek(sessie.pid, &proces) != Plek::Terminal {
        return Err(weg());
    }
    if !toch && !in_rust(&bestand) {
        return Err(Niet::Bezig);
    }
    // Tussen de controle en het signaal zit alleen deze regel.
    if claude::proces(sessie.pid).as_ref() != Some(&sessie.proces) {
        return Err(weg());
    }
    // Veilig: een signaal aan één proces, dat hierboven gecontroleerd is.
    if unsafe { libc::kill(sessie.pid as i32, libc::SIGTERM) } != 0 {
        return Err(Niet::Fout(std::io::Error::last_os_error().to_string()));
    }
    let begin = Instant::now();
    while claude::proces(sessie.pid).is_some_and(|nu| nu.start == sessie.proces.start) {
        if begin.elapsed() > STOP_WACHT {
            return Err(Niet::Fout(t("Claude stopt niet.", "Claude does not stop.").into()));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(claude::gesprek(id).map(|_| id.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hoort_bij_het_diepste_project() {
        let roots = ["/u", "/u/a", "/u/a/diep"].map(PathBuf::from);
        let van = |map: &str| {
            let repo = |map: &Path| if map.starts_with("/boom") { PathBuf::from("/u/a") } else { map.to_path_buf() };
            root_van(Path::new(map), &roots, Path::new("/u"), repo).map(|root| root.display().to_string())
        };
        assert_eq!(van("/u").as_deref(), Some("/u"));
        assert_eq!(van("/u/b"), None, "een ander project onder de thuismap");
        assert_eq!(van("/u/a/src").as_deref(), Some("/u/a"));
        assert_eq!(van("/u/a/diep/x").as_deref(), Some("/u/a/diep"));
        assert_eq!(van("/boom/x").as_deref(), Some("/u/a"), "een worktree");
    }

    #[test]
    fn herkent_claude() {
        for commando in [
            "claude",
            "/Users/x/.local/bin/claude --resume abc",
            "/Users/x/.local/share/claude/versions/2.1.400",
            "node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js",
        ] {
            assert!(is_claude(commando), "{commando}");
        }
        for commando in ["", "vim claude", "vim claude.md", "/bin/zsh -ilc claude", "node server.js /x/claude"] {
            assert!(!is_claude(commando), "{commando}");
        }
    }

    #[test]
    fn een_id_is_geen_commando() {
        assert!(is_id("0b7c6f0e-1111-4222-8333-444455556666"));
        for id in ["", "-x", "a b", "a;rm", "$(x)"] {
            assert!(!is_id(id), "{id}");
        }
    }

    /// Een ander proces dan dat uit de lijst blijft draaien, ook met hetzelfde pid.
    #[test]
    fn stopt_nooit_een_ander_proces() {
        let mut kind = Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let mut proces = claude::proces(kind.id()).unwrap();
        // Een kind van deze test draait in "deze Jera".
        assert_eq!(plek(kind.id(), &proces), Plek::DezeJera);
        proces.start.0 -= 60;
        let sessie = Buiten {
            pid: kind.id(),
            proces,
            root: "/x".into(),
            map: "/x".into(),
            titel: "x".into(),
            stand: Some(Gelezen::Klaar),
            rust: true,
            over: true,
        };
        assert!(matches!(stop(&sessie, true), Err(Niet::Fout(_))));
        assert_eq!(kind.try_wait().unwrap(), None);
        kind.kill().unwrap();
        kind.wait().unwrap();
    }
}
