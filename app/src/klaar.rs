use std::{
    io::Read,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::{PoisonError, RwLock, mpsc},
    time::{Duration, Instant},
};

use crate::programma;

pub const INSTALLEER_CLAUDE: &str = "curl -fsSL https://claude.ai/install.sh | bash";

pub const CLAUDE_IN_PATH: &str =
    r#"command -v claude >/dev/null || export PATH="$PATH:$HOME/.local/bin:$HOME/.claude/local"; "#;

const PROGRAMMAS: [&str; 4] = ["claude", "codex", "agy", "gebo"];

const WACHT: Duration = Duration::from_secs(15);

static GEVONDEN: RwLock<Vec<&str>> = RwLock::new(Vec::new());

pub fn gevonden(naam: &str) -> bool {
    GEVONDEN.read().unwrap_or_else(PoisonError::into_inner).contains(&naam)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stand {
    Er,
    Ontbreekt,
    Onbekend,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Klaar {
    pub claude: Stand,
    pub login: Stand,
    pub git: Stand,
}

impl Klaar {
    pub fn compleet(&self) -> bool {
        [self.claude, self.login, self.git].iter().all(|stand| *stand != Stand::Ontbreekt)
    }
}

pub fn vluchtig() -> Vec<&'static str> {
    PROGRAMMAS.into_iter().chain(["git"]).filter(|naam| vind(naam)).collect()
}

fn vind(naam: &str) -> bool {
    #[cfg(feature = "schermafdruk")]
    if naam == "git" && crate::thuis().join(".proef/zonder-git").exists() {
        return false;
    }
    programma::vind(naam).is_some()
}

pub fn lees(vorig: Option<Klaar>) -> Klaar {
    let zoek = || PROGRAMMAS.into_iter().partition::<Vec<_>, _>(|naam| vind(naam));
    let (mut er, mut rest) = zoek();
    let mut beantwoord = true;
    if !rest.is_empty() {
        programma::lees_path();
        (er, rest) = zoek();
        let vragen: String = rest.iter().map(|naam| format!("type {naam} >/dev/null 2>&1 && echo {naam}; ")).collect();
        match vraag_shell(&vragen, WACHT) {
            Some(antwoord) => er.extend(rest.into_iter().filter(|naam| antwoord.lines().any(|regel| regel == *naam))),
            None => beantwoord = false,
        }
    }
    let claude = match er.contains(&"claude") {
        true => Stand::Er,
        false if beantwoord => Stand::Ontbreekt,
        false => Stand::Onbekend,
    };
    if beantwoord {
        *GEVONDEN.write().unwrap_or_else(PoisonError::into_inner) = er;
    }
    let login = match claude {
        Stand::Er if vorig.is_some_and(|vorig| vorig.login == Stand::Er) => Stand::Er,
        Stand::Er => vraag_shell(&format!("{CLAUDE_IN_PATH}claude auth status 2>/dev/null"), WACHT)
            .map_or(Stand::Onbekend, |antwoord| login_uit(&antwoord)),
        _ => Stand::Onbekend,
    };
    Klaar { claude, login, git: if vind("git") { Stand::Er } else { Stand::Ontbreekt } }
}

fn login_uit(antwoord: &str) -> Stand {
    let json = antwoord.find('{').zip(antwoord.rfind('}')).and_then(|(van, tot)| antwoord.get(van..=tot));
    let json: Option<serde_json::Value> = json.and_then(|json| serde_json::from_str(json).ok());
    match json.and_then(|json| json["loggedIn"].as_bool()) {
        Some(true) => Stand::Er,
        Some(false) => Stand::Ontbreekt,
        None => Stand::Onbekend,
    }
}

fn vraag_shell(commando: &str, wacht: Duration) -> Option<String> {
    const MERK: &str = "__jera_klaar__";
    let mut shell = Command::new(programma::shell());
    shell
        .args(["-ilc", &format!("echo {MERK}; {commando}\necho {MERK}")])
        .current_dir(crate::thuis())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    unsafe {
        shell.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut kind = shell.spawn().ok()?;
    let mut uitvoer = kind.stdout.take()?;
    let (stuur, ontvang) = mpsc::channel();
    std::thread::spawn(move || {
        let mut deel = [0; 4096];
        while let Ok(n @ 1..) = uitvoer.read(&mut deel) {
            if stuur.send(deel[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let einde = Instant::now() + wacht;
    let mut bytes = Vec::new();
    let antwoord = loop {
        let tekst = String::from_utf8_lossy(&bytes);
        if tekst.matches(MERK).count() > 1 {
            break tekst.split(MERK).nth(1).map(|tekst| tekst.trim().to_string());
        }
        match ontvang.recv_timeout(einde.saturating_duration_since(Instant::now())) {
            Ok(deel) => bytes.extend(deel),
            Err(_) => break None,
        }
    };
    unsafe { libc::kill(-(kind.id() as i32), libc::SIGKILL) };
    let _ = kind.wait();
    antwoord
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_uit_het_antwoord() {
        assert_eq!(login_uit("welkom {x}\n"), Stand::Onbekend);
        assert_eq!(login_uit("hallo\n{\n  \"loggedIn\": true,\n  \"authMethod\": \"claude.ai\"\n}"), Stand::Er);
        assert_eq!(login_uit("{\"loggedIn\": false, \"authMethod\": \"none\"}"), Stand::Ontbreekt);
        assert_eq!(login_uit("error: unknown command 'auth'"), Stand::Onbekend);
        assert_eq!(login_uit("} {"), Stand::Onbekend);
    }

    #[test]
    fn shell_antwoordt_of_wordt_gestopt() {
        assert_eq!(vraag_shell("type ls >/dev/null 2>&1 && echo ls; type bestaat-niet >/dev/null 2>&1 && echo fout", WACHT).as_deref(), Some("ls"));
        let begin = Instant::now();
        assert_eq!(vraag_shell("sleep 30", Duration::from_secs(1)), None);
        assert!(begin.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn alleen_wat_ontbreekt_houdt_op() {
        let klaar = Klaar { claude: Stand::Er, login: Stand::Onbekend, git: Stand::Er };
        assert!(klaar.compleet());
        assert!(!Klaar { git: Stand::Ontbreekt, ..klaar }.compleet());
    }
}
