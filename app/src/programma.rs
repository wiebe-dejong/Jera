use std::{
    ffi::{CStr, OsStr},
    io::Read,
    os::unix::{ffi::OsStrExt, fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{OnceLock, RwLock, mpsc},
    time::{Duration, Instant},
};

const VAST: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
const GIT_APPLE: [&str; 3] = [
    "/var/db/xcode_select_link/usr/bin/git",
    "/Library/Developer/CommandLineTools/usr/bin/git",
    "/Applications/Xcode.app/Contents/Developer/usr/bin/git",
];
const SHELL_WACHT: Duration = Duration::from_secs(10);

static PATH: RwLock<Option<String>> = RwLock::new(None);

pub fn shell() -> &'static Path {
    static SHELL: OnceLock<PathBuf> = OnceLock::new();
    SHELL.get_or_init(|| {
        let account = || {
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

pub fn lees_path() {
    if let Some(path) = path_van(shell()) {
        *PATH.write().unwrap_or_else(|fout| fout.into_inner()) = Some(path);
    } else {
        crate::logboek::noteer("shell", "de shell gaf geen PATH");
    }
}

fn path_van(shell: &Path) -> Option<String> {
    vraag_shell(shell, "/usr/bin/printenv PATH", SHELL_WACHT).filter(|path| !path.is_empty())
}

pub fn vraag_shell(shell: &Path, commando: &str, wacht: Duration) -> Option<String> {
    const MERK: &str = "__jera__";
    let mut shell = Command::new(shell);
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

pub fn vind(naam: &str) -> Option<PathBuf> {
    #[cfg(feature = "schermafdruk")]
    if naam == "git" && crate::thuis().join(".proef/zonder-git").exists() {
        return None;
    }
    if naam == "git" {
        return git_pad();
    }
    let eigen = match naam {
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

pub fn commando(naam: &str) -> Command {
    let mut commando = Command::new(vind(naam).unwrap_or_else(|| Path::new("/niet-gevonden").join(naam)));
    commando.env("PATH", path());
    commando
}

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
    fn path_ondanks_een_achtergrondtaak() {
        let map = std::env::temp_dir().join(format!("jera-path-{}", std::process::id()));
        std::fs::create_dir_all(&map).unwrap();
        let shell = map.join("shell");
        std::fs::write(&shell, "#!/bin/sh\nsleep 60 &\nexport PATH=/x/eigen:/usr/bin\neval \"$2\"\n").unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(path_van(&shell).as_deref(), Some("/x/eigen:/usr/bin"));
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn git_is_nooit_het_nepprogramma() {
        assert_ne!(vind("git"), Some("/usr/bin/git".into()));
        assert!(commando("bestaat-echt-niet").output().is_err());
    }
}
