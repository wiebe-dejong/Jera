//! Waar Claude Code zijn bestanden bewaart, en welke processen van hem draaien. Het formaat staat niet
//! in de documentatie; de metingen staan in `research/sessies.md` en `research/agents.md`.

use std::{
    io::{BufRead, Read},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Once, RwLock, mpsc},
    time::{Duration, SystemTime},
};

use serde_json::Value;

/// De variabele waarmee iemand de map van Claude Code verlegt.
const VARIABELE: &str = "CLAUDE_CONFIG_DIR";

/// Zo lang mag de shell erover doen; een rc-bestand kan ergens op wachten.
const SHELL_WACHT: Duration = Duration::from_secs(10);

/// Zo ver leest Jera in een gesprek naar de titel en de map. Een gesprek kan tientallen MB zijn.
pub const KOP: u64 = 2 << 20;

/// De verlegde map, als die er is.
static VERLEGD: RwLock<Option<PathBuf>> = RwLock::new(None);

/// `~/.claude`, of de map uit `CLAUDE_CONFIG_DIR`.
pub fn map() -> PathBuf {
    let verlegd = VERLEGD.read().unwrap_or_else(|fout| fout.into_inner()).clone();
    verlegd.unwrap_or_else(|| crate::thuis().join(".claude"))
}

/// Zoekt uit of de map van Claude Code verlegd is. Een app uit Finder kent de variabelen van de shell
/// niet, dus Jera vraagt het haar op de achtergrond. Tot het antwoord er is telt dat van de vorige keer.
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

/// Wat de eigen shell als map heeft. `None`: ze antwoordde niet binnen `wacht`; `Some(None)`: de gewone map.
fn uit_shell(shell: &Path, wacht: Duration) -> Option<Option<PathBuf>> {
    // Een rc-bestand kan zelf ook iets printen; de map staat tussen de twee merken.
    const MERK: &str = "__jera_claude__";
    let mut shell = Command::new(shell);
    shell
        .args(["-ilc", &format!("echo {MERK}; /usr/bin/printenv {VARIABELE}; echo {MERK}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Een eigen sessie, zoals `vraag_shell` in `klaar.rs`: zo stopt straks alles tegelijk.
    // Veilig: `setsid` mag tussen fork en exec.
    unsafe {
        shell.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut kind = shell.spawn().ok()?;
    let uitvoer = kind.stdout.take()?;
    let (stuur, ontvang) = mpsc::channel();
    // Tot het tweede merk, niet tot het einde: een achtergrondtaak uit een rc-bestand kan de uitvoer
    // openhouden.
    std::thread::spawn(move || {
        let (mut lezer, mut tekst) = (std::io::BufReader::new(uitvoer), Vec::new());
        while String::from_utf8_lossy(&tekst).matches(MERK).count() < 2 {
            if !lezer.read_until(b'\n', &mut tekst).is_ok_and(|n| n > 0) {
                return;
            }
        }
        let _ = stuur.send(String::from_utf8_lossy(&tekst).into_owned());
    });
    let tekst = ontvang.recv_timeout(wacht).ok();
    // Veilig: `kind` is nog niet opgehaald, dus dit nummer is nog van zijn eigen groep.
    unsafe { libc::kill(-(kind.id() as i32), libc::SIGKILL) };
    let _ = kind.wait();
    let map = PathBuf::from(tekst?.split(MERK).nth(1)?.trim());
    Some(Some(map).filter(|map| map.is_absolute()))
}

/// De naam van de map onder `~/.claude/projects` voor `pad`: Claude Code zet een streepje
/// voor elk ander teken dan een letter of cijfer. Dat is niet terug te rekenen.
pub fn projectcode(pad: &Path) -> String {
    pad.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// Het gesprek van sessie `id`, in welke projectmap het ook staat.
pub fn gesprek(id: &str) -> Option<PathBuf> {
    let naam = format!("{id}.jsonl");
    std::fs::read_dir(map().join("projects")).ok()?.flatten().map(|d| d.path().join(&naam)).find(|p| p.is_file())
}

/// De map waarin sessie `id` liep: de eerste `cwd` in haar gesprek.
pub fn map_van(id: &str) -> Option<PathBuf> {
    kop(&gesprek(id)?, false).0
}

/// De map en, met `titel`, de titel uit het begin van een gesprek. Een regel die geen JSON is, half
/// geschreven is of een ander teken heeft, telt niet mee.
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
        // Alleen een regel waar het in kan staan als JSON lezen: de rest kan groot zijn.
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

/// De sessiebestanden in `~/.claude/sessions`: één per sessie die nu draait, in Jera of elders.
/// Een kapot bestand en een bestand van een sessie die niet meer draait tellen niet mee.
pub fn sessies() -> Vec<Value> {
    sessies_in(&map().join("sessions"))
}

fn sessies_in(map: &Path) -> Vec<Value> {
    let Ok(bestanden) = std::fs::read_dir(map) else { return Vec::new() };
    bestanden
        .flatten()
        .map(|bestand| bestand.path())
        .filter(|pad| pad.extension().is_some_and(|e| e == "json"))
        .filter_map(|pad| {
            let json: Value = serde_json::from_slice(&std::fs::read(&pad).ok()?).ok()?;
            let proces = proces(u32::try_from(json["pid"].as_u64()?).ok()?)?;
            // Een sessie die crashte laat haar bestand staan. Kreeg een ander proces daarna haar pid,
            // dan begon dat pas na de laatste keer dat het bestand geschreven is.
            let geschreven = std::fs::metadata(&pad).and_then(|m| m.modified()).ok()?;
            (proces.begon() <= geschreven + Duration::from_secs(1)).then_some(json)
        })
        .collect()
}

/// Een proces dat nu draait. Het pid en `start` samen zijn van één proces, ook als macOS het pid later
/// opnieuw uitgeeft.
#[derive(Clone, PartialEq, Debug)]
pub struct Proces {
    pub ouder: u32,
    /// Wanneer het begon, in seconden en microseconden.
    pub start: (u64, u64),
    /// Of het een terminal heeft.
    pub terminal: bool,
    pub naam: String,
}

impl Proces {
    fn begon(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.start.0) + Duration::from_micros(self.start.1)
    }
}

/// Het proces met dit pid, of niets als het niet draait of van een andere gebruiker is.
pub fn proces(pid: u32) -> Option<Proces> {
    const MAAT: usize = std::mem::size_of::<libc::proc_bsdinfo>();
    // Veilig: alleen getallen, en macOS vult hoogstens `MAAT` bytes.
    let info = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let gelezen = libc::proc_pidinfo(pid.try_into().ok()?, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), MAAT as i32);
        (gelezen == MAAT as i32).then_some(info)?
    };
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

    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-claude-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        std::fs::create_dir_all(&map).unwrap();
        map
    }

    #[test]
    fn kapotte_regels_in_een_gesprek() {
        let map = proefmap("kop");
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
        let map = proefmap("shell");
        for (regel, verwacht) in [
            ("echo welkom; export CLAUDE_CONFIG_DIR='/x/mijn claude'", Some(Some("/x/mijn claude".into()))),
            ("unset CLAUDE_CONFIG_DIR", Some(None)),
            ("exit 1", None),
            // Een achtergrondtaak die de uitvoer openhoudt, en een rc-bestand dat blijft wachten.
            ("sleep 60 & export CLAUDE_CONFIG_DIR=/x", Some(Some("/x".into()))),
            ("sleep 60", None),
        ] {
            // Een shell met een eigen rc-bestand: `-ilc` en dan het commando.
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
        let map = proefmap("sessies");
        let zet = |naam: &str, inhoud: String| std::fs::write(map.join(naam), inhoud).unwrap();
        let ik = std::process::id();
        zet("goed.json", format!("{{\"pid\":{ik},\"sessionId\":\"goed\"}}"));
        zet("hergebruikt.json", format!("{{\"pid\":{ik},\"sessionId\":\"oud\"}}"));
        std::fs::File::options().write(true).open(map.join("hergebruikt.json")).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        zet("weg.json", "{\"pid\":99999999}".into());
        zet("kapot.json", "{\"pid\":".into());
        zet("anders.json", "[1]".into());
        let ids: Vec<String> = sessies_in(&map).iter().map(|s| s["sessionId"].as_str().unwrap().into()).collect();
        assert_eq!(ids, ["goed"]);
        std::fs::remove_dir_all(map).unwrap();
    }
}
