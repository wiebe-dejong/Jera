//! De programma's van de gebruiker vinden. Een app uit Finder krijgt een kaal PATH, dus Jera vraagt
//! het echte aan de eigen shell. En `/usr/bin/git` is zonder de Command Line Tools een nepprogramma
//! dat bij elke aanroep het installatievenster van macOS opent; dat start Jera nooit.

use std::{
    ffi::{CStr, OsStr},
    io::Read,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{OnceLock, RwLock},
    time::{Duration, Instant},
};

/// Waar programma's staan zolang de shell nog niet antwoordde, en ook als haar PATH ze mist.
const VAST: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
/// De echte git van Apple, met de Command Line Tools of met Xcode.
const GIT_APPLE: [&str; 3] = [
    "/var/db/xcode_select_link/usr/bin/git",
    "/Library/Developer/CommandLineTools/usr/bin/git",
    "/Applications/Xcode.app/Contents/Developer/usr/bin/git",
];
/// Zo lang mag de shell erover doen; een rc-bestand kan ergens op wachten.
const SHELL_WACHT: Duration = Duration::from_secs(10);

static PATH: RwLock<Option<String>> = RwLock::new(None);

/// De eigen shell van de gebruiker: `SHELL`, anders die van zijn account.
pub fn shell() -> &'static Path {
    static SHELL: OnceLock<PathBuf> = OnceLock::new();
    SHELL.get_or_init(|| {
        let account = || {
            // Veilig: het antwoord wordt gelezen voor een andere aanroep het kan overschrijven.
            unsafe {
                let wie = libc::getpwuid(libc::getuid());
                if wie.is_null() || (*wie).pw_shell.is_null() {
                    return None;
                }
                Some(PathBuf::from(OsStr::from_bytes(CStr::from_ptr((*wie).pw_shell).to_bytes())))
            }
        };
        std::env::var_os("SHELL")
            .map(PathBuf::from)
            .into_iter()
            .chain(account())
            .find(|pad| uitvoerbaar(pad))
            .unwrap_or_else(|| "/bin/zsh".into())
    })
}

/// Vraagt het PATH aan de shell. Kan seconden duren, dus nooit op de main thread.
pub fn lees_path() {
    if let Some(path) = path_van(shell()) {
        *PATH.write().unwrap_or_else(|fout| fout.into_inner()) = Some(path);
    } else {
        crate::logboek::noteer("shell", "de shell gaf geen PATH");
    }
}

fn path_van(shell: &Path) -> Option<String> {
    // Een rc-bestand kan zelf ook iets printen; het PATH staat tussen de twee merken.
    const MERK: &str = "__jera_path__";
    let mut kind = Command::new(shell)
        .args(["-ilc", &format!("echo {MERK}; /usr/bin/printenv PATH; echo {MERK}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut uitvoer = kind.stdout.take()?;
    let lezer = std::thread::spawn(move || {
        let mut tekst = Vec::new();
        let _ = uitvoer.read_to_end(&mut tekst);
        String::from_utf8_lossy(&tekst).into_owned()
    });
    let begin = Instant::now();
    while matches!(kind.try_wait(), Ok(None)) {
        if begin.elapsed() > SHELL_WACHT {
            let _ = kind.kill();
            let _ = kind.wait();
            // Een kind van de shell kan de uitvoer openhouden; daar wacht Jera niet op.
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // Ook na een nette stop kan een achtergrondtaak uit een rc-bestand de uitvoer openhouden.
    while !lezer.is_finished() {
        if begin.elapsed() > SHELL_WACHT {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let tekst = lezer.join().ok()?;
    let path = tekst.split(MERK).nth(1)?.trim();
    (!path.is_empty()).then(|| path.to_string())
}

/// Het PATH voor de programma's die Jera start, met de vaste plekken erachter.
pub fn path() -> String {
    let gelezen = PATH.read().unwrap_or_else(|fout| fout.into_inner()).clone();
    let mut path = gelezen.or_else(|| std::env::var("PATH").ok()).unwrap_or_else(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
    for map in VAST {
        if !path.split(':').any(|deel| deel == map) {
            path = format!("{path}:{map}");
        }
    }
    path
}

fn uitvoerbaar(pad: &Path) -> bool {
    std::fs::metadata(pad).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Waar programma `naam` staat, of niets als het er niet is. Alleen kijken, er start niets.
pub fn vind(naam: &str) -> Option<PathBuf> {
    if naam == "git" {
        return git_pad();
    }
    let eigen = match naam {
        // Waar het installatiescript van Claude Code het neerzet, ook als het PATH dat nog niet kent.
        "claude" => vec![crate::thuis().join(".local/bin/claude"), crate::thuis().join(".claude/local/claude")],
        _ => Vec::new(),
    };
    path().split(':').map(|map| Path::new(map).join(naam)).chain(eigen).find(|pad| uitvoerbaar(pad))
}

fn git_pad() -> Option<PathBuf> {
    path()
        .split(':')
        .filter(|map| *map != "/usr/bin")
        .map(|map| Path::new(map).join("git"))
        .chain(GIT_APPLE.map(PathBuf::from))
        .find(|pad| uitvoerbaar(pad))
}

/// Een aanroep van programma `naam` met het PATH van de gebruiker, zodat ook wat het zelf start
/// (hooks, helpers) gevonden wordt. Is het er niet, dan mislukt het starten.
pub fn commando(naam: &str) -> Command {
    let mut commando = Command::new(vind(naam).unwrap_or_else(|| Path::new("/niet-gevonden").join(naam)));
    commando.env("PATH", path());
    commando
}

/// `git`, zonder ooit het installatievenster van macOS te openen.
pub fn git() -> Command {
    commando("git")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_uit_elke_shell() {
        for shell in ["/bin/zsh", "/bin/bash"] {
            let path = path_van(Path::new(shell)).unwrap();
            assert!(path.split(':').any(|map| map == "/usr/bin"), "{shell}: {path}");
        }
    }

    #[test]
    fn git_is_nooit_het_nepprogramma() {
        assert_ne!(vind("git"), Some("/usr/bin/git".into()));
        assert!(commando("bestaat-echt-niet").output().is_err());
    }
}
