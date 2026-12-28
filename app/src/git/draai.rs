use std::{
    io::{Read, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use crate::{logboek, opslag::slot, programma, taal::t};

pub const LEZEN: Duration = Duration::from_secs(60);
pub const OPHALEN: Duration = Duration::from_secs(120);
pub const ACTIE: Duration = Duration::from_secs(900);
const NETJES: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Soort {
    GeenGit,
    GeenGh,
    TeLang,
    Onbereikbaar,
    GeenToegang,
    Achter,
    Geweigerd,
    Conflict,
    ConflictBewaard,
    GeenNaam,
    Hook,
    HookDaarna,
    Slot,
    Botsing,
    Ondertekenen,
    Bezig,
    Los,
    Deel,
    Veranderd,
    AndereBranch,
    NietVertrouwd,
    InDeWeg,
    Gestopt,
    Anders,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fout {
    pub soort: Soort,
    pub melding: String,
    pub bij: Option<String>,
}

impl Fout {
    pub fn new(soort: Soort, melding: impl Into<String>) -> Self {
        Fout { soort, melding: melding.into(), bij: None }
    }

    pub fn kort(&self) -> String {
        let tekst = match self.soort {
            Soort::GeenGit => t("git ontbreekt", "git is missing"),
            Soort::GeenGh => t("gh ontbreekt", "gh is missing"),
            Soort::TeLang => t("duurde te lang · gestopt", "took too long · stopped"),
            Soort::Onbereikbaar => t("remote niet bereikbaar", "remote unreachable"),
            Soort::GeenToegang => t("geen toegang · log in", "no access · log in"),
            Soort::Achter => t("remote is verder · eerst update", "remote is ahead · update first"),
            Soort::Geweigerd => t("remote weigert de push", "remote rejected the push"),
            Soort::Conflict => t("conflict · vraag Claude om samen te voegen", "conflict · ask Claude to merge"),
            Soort::ConflictBewaard => t("conflict · vraag Claude om samen te voegen, kopie in git stash", "conflict · ask Claude to merge, copy in git stash"),
            Soort::GeenNaam => t("geen naam of e-mail in git", "no name or email in git"),
            Soort::Hook => t("een hook weigert", "a hook refused"),
            Soort::HookDaarna => t("checkout gelukt · een hook mislukte", "checked out · a hook failed"),
            Soort::Botsing => t("een branch met die naam staat in de weg", "a branch with that name is in the way"),
            Soort::Slot => t("een ander git-commando is bezig", "another git command is running"),
            Soort::Ondertekenen => t("ondertekenen mislukt", "signing failed"),
            Soort::Bezig => t("eerst de merge of rebase afmaken", "finish the merge or rebase first"),
            Soort::Los => t("nog zonder branch · maak er eerst een", "not on a branch · create one first"),
            Soort::Deel => t("kies ook wat al klaarstaat in git", "also select what is already staged"),
            Soort::Veranderd => t("branch is veranderd · niets verwijderd", "branch changed · nothing deleted"),
            Soort::AndereBranch => t("andere branch uitgecheckt · niets gedaan", "another branch is checked out · nothing done"),
            Soort::NietVertrouwd => t("deze repo start eigen programma's", "this repo runs its own programs"),
            Soort::InDeWeg => t("een eigen bestand staat in de weg", "an untracked file is in the way"),
            Soort::Gestopt => t("gestopt", "stopped"),
            Soort::Anders => return self.met_bij(self.regel()),
        };
        self.met_bij(tekst.to_string())
    }

    fn met_bij(&self, tekst: String) -> String {
        match &self.bij {
            Some(bij) => format!("{bij}: {tekst}"),
            None => tekst,
        }
    }

    fn regel(&self) -> String {
        let regels = || self.melding.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("hint:"));
        let regel = regels().find(|l| !l.starts_with("warning:")).or_else(|| regels().next());
        let regel = regel.unwrap_or(t("mislukt", "failed"));
        regel.trim_start_matches("fatal: ").trim_start_matches("error: ").to_string()
    }

    pub fn commando(&self) -> Option<String> {
        match self.soort {
            Soort::GeenGit => Some("xcode-select --install".into()),
            Soort::GeenGh => Some("brew install gh".into()),
            Soort::GeenToegang => Some(
                if self.melding.contains("publickey") {
                    "ssh-add --apple-use-keychain"
                } else if self.melding.contains("Host key") {
                    "ssh -T git@github.com"
                } else {
                    "gh auth login"
                }
                .into(),
            ),
            _ => None,
        }
    }

    pub fn opnieuw(&self) -> bool {
        matches!(self.soort, Soort::TeLang | Soort::Onbereikbaar | Soort::GeenToegang | Soort::GeenGh | Soort::Slot | Soort::Hook | Soort::Ondertekenen)
    }
}

pub fn soort(tekst: &str) -> Soort {
    let heeft = |woorden: &[&str]| woorden.iter().any(|w| tekst.contains(w));
    let ref_op_slot = tekst.contains("cannot lock ref") && heeft(&["but expected", "File exists", "reference already exists"]);
    if ref_op_slot || heeft(&["index.lock': File exists", "HEAD.lock': File exists", "config.lock"]) {
        Soort::Slot
    } else if (tekst.contains("cannot lock ref") && heeft(&["exists; cannot create", "blocking reference"]))
        || tekst.contains("some local refs could not be updated")
    {
        Soort::Botsing
    } else if heeft(&["Please tell me who you are", "unable to auto-detect email", "empty ident name", "no email was given", "no name was given"]) {
        Soort::GeenNaam
    } else if heeft(&["failed to sign the data", "gpg failed", "Couldn't load public key", "error: Load key"]) {
        Soort::Ondertekenen
    } else if heeft(&[
        "Permission denied (",
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "terminal prompts disabled",
        "returned error: 401",
        "returned error: 403",
        "Repository not found",
        "Host key verification failed",
        "gh auth login",
        "HTTP 401",
        "Bad credentials",
    ]) || (tekst.contains("Permission to ") && tekst.contains(" denied to "))
    {
        Soort::GeenToegang
    } else if heeft(&[
        "Could not resolve host",
        "ould not resolve hostname",
        "timed out",
        "Connection refused",
        "Connection reset",
        "Connection closed",
        "Network is unreachable",
        "No route to host",
        "Failed to connect",
        "Couldn't connect",
        "unable to access",
        "does not appear to be a git repository",
        "Could not read from remote repository",
        "error connecting to",
    ]) {
        Soort::Onbereikbaar
    } else if heeft(&["hook declined", "protected branch", "GH006", "GH013", "GH001", "[remote rejected]"]) {
        Soort::Geweigerd
    } else if heeft(&["(stale info)"]) {
        Soort::Veranderd
    } else if heeft(&["(fetch first)", "(non-fast-forward)"]) {
        Soort::Achter
    } else if heeft(&["untracked working tree files would be", "already exists, no checkout"]) {
        Soort::InDeWeg
    } else if heeft(&["CONFLICT (", "needs merge", "unmerged files", "resolve your current index"]) {
        Soort::Conflict
    } else if heeft(&["You have not concluded your merge", "in the middle of a", "while rebasing", "while merging", "partial commit during a", "rebase-merge directory"]) {
        Soort::Bezig
    } else {
        Soort::Anders
    }
}

pub struct Loop<'a> {
    pub grens: Duration,
    pub invoer: Option<Vec<u8>>,
    pub genoeg: Option<usize>,
    pub stop: Option<&'a AtomicBool>,
}

impl Loop<'_> {
    pub fn tot(grens: Duration) -> Self {
        Loop { grens, invoer: None, genoeg: None, stop: None }
    }
}

pub struct Uit {
    pub gelukt: bool,
    pub code: Option<i32>,
    pub uit: Vec<u8>,
    pub fout: String,
}

fn stop(kind: &mut Child) {
    let groep = -(kind.id() as i32);
    unsafe { libc::kill(groep, libc::SIGTERM) };
    let begin = Instant::now();
    while begin.elapsed() < NETJES && unsafe { libc::kill(groep, 0) } == 0 {
        std::thread::sleep(Duration::from_millis(20));
    }
    unsafe { libc::kill(groep, libc::SIGKILL) };
    let _ = kind.wait();
}

pub fn draai(mut cmd: Command, loop_: Loop) -> Result<Uit, Fout> {
    let mut kind = cmd
        .stdin(if loop_.invoer.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| Fout::new(Soort::Anders, e.to_string()))?;
    if let (Some(mut naar), Some(invoer)) = (kind.stdin.take(), loop_.invoer) {
        std::thread::spawn(move || naar.write_all(&invoer));
    }
    let (klaar, wacht) = mpsc::channel();
    let lees = |bron: Option<Box<dyn Read + Send>>, genoeg: Option<usize>| {
        let (tekst, klaar) = (Arc::new(Mutex::new(Vec::new())), klaar.clone());
        let vol = tekst.clone();
        std::thread::spawn(move || {
            let mut stuk = vec![0; 64 * 1024];
            let mut bron = bron;
            while let Some(n) = bron.as_mut().and_then(|b| b.read(&mut stuk).ok()).filter(|n| *n > 0) {
                let mut vol = slot(&vol);
                vol.extend_from_slice(&stuk[..n]);
                if genoeg.is_some_and(|g| vol.len() >= g) {
                    let _ = klaar.send(true);
                    return;
                }
            }
            let _ = klaar.send(false);
        });
        tekst
    };
    let uit = lees(kind.stdout.take().map(|b| Box::new(b) as _), loop_.genoeg);
    let fout = lees(kind.stderr.take().map(|b| Box::new(b) as _), None);
    drop(klaar);

    let begin = Instant::now();
    let (mut open, mut gestopt_op) = (2, None);
    let status = loop {
        match wacht.recv_timeout(if open > 0 { Duration::from_millis(50) } else { Duration::ZERO }) {
            Ok(true) => {
                stop(&mut kind);
                break None;
            }
            Ok(false) => open -= 1,
            Err(_) if open == 0 => std::thread::sleep(Duration::from_millis(1)),
            Err(_) => {}
        }
        if let Ok(Some(status)) = kind.try_wait() {
            let sinds = *gestopt_op.get_or_insert_with(Instant::now);
            if open == 0 || sinds.elapsed() > Duration::from_secs(1) {
                break Some(status);
            }
            continue;
        }
        if loop_.stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
            stop(&mut kind);
            return Err(Fout::new(Soort::Gestopt, ""));
        }
        if begin.elapsed() > loop_.grens {
            stop(&mut kind);
            return Err(Fout::new(Soort::TeLang, String::from_utf8_lossy(&slot(&fout))));
        }
    };
    let uit = std::mem::take(&mut *slot(&uit));
    let fout = String::from_utf8_lossy(&slot(&fout)).into_owned();
    Ok(Uit { gelukt: status.is_none_or(|s| s.success()), code: status.and_then(|s| s.code()), uit, fout })
}

pub fn commando(map: &Path) -> Result<Command, Fout> {
    if programma::vind("git").is_none() {
        return Err(Fout::new(Soort::GeenGit, ""));
    }
    let mut cmd = programma::git();
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_EDITOR", "true")
        .env_remove("LC_ALL")
        .env("LC_MESSAGES", "C")
        .env("LANGUAGE", "en")
        .args(["-c", "color.ui=false", "-c", "log.showSignature=false", "-c", "core.fsmonitor=false"])
        .arg("-C")
        .arg(map);
    Ok(cmd)
}

fn naar_remote(cmd: &mut Command, map: &Path) -> Result<(), Fout> {
    let eigen = std::env::var("GIT_SSH_COMMAND").ok().filter(|s| !s.is_empty());
    let ssh = match eigen {
        Some(ssh) => ssh,
        None => zoek(map, &["config", "--get", "core.sshCommand"])?.filter(|s| !s.is_empty()).unwrap_or_else(|| "ssh".to_string()),
    };
    if ssh.split_whitespace().next().is_some_and(|p| p.ends_with("ssh")) {
        cmd.env("GIT_SSH_COMMAND", format!("{ssh} -oBatchMode=yes -oConnectTimeout=20 -oServerAliveInterval=30 -oServerAliveCountMax=4"));
    }
    cmd.args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=120"]);
    Ok(())
}

pub fn vraag(map: &Path, args: &[&str], loop_: Loop) -> Result<Uit, Fout> {
    let mut cmd = commando(map)?;
    if !args.contains(&"--git-path") {
        cmd.args(["-c", "core.hooksPath=/dev/null"]);
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0").args(args);
    draai(cmd, loop_)
}

fn gelezen(uit: Uit) -> Result<String, Fout> {
    if uit.gelukt { Ok(String::from_utf8_lossy(&uit.uit).into_owned()) } else { Err(Fout::new(soort(&uit.fout), uit.fout.trim())) }
}

pub fn lees(map: &Path, args: &[&str]) -> Result<String, Fout> {
    gelezen(vraag(map, args, Loop::tot(LEZEN))?).map(|tekst| tekst.trim().to_string())
}

pub fn lees_rij(map: &Path, args: &[&str]) -> Result<Vec<String>, Fout> {
    let tekst = gelezen(vraag(map, args, Loop::tot(LEZEN))?)?;
    Ok(tekst.split('\0').filter(|deel| !deel.is_empty()).map(str::to_string).collect())
}

pub fn zoek(map: &Path, args: &[&str]) -> Result<Option<String>, Fout> {
    let uit = vraag(map, args, Loop::tot(LEZEN))?;
    if uit.code == Some(1) { Ok(None) } else { gelezen(uit).map(|tekst| Some(tekst.trim().to_string())) }
}

pub fn doe(map: &Path, args: &[&str]) -> Result<(), Fout> {
    doe_met(map, args, None)
}

pub fn doe_met(map: &Path, args: &[&str], paden: Option<&[&str]>) -> Result<(), Fout> {
    let mut poging = 0;
    loop {
        let uitkomst = doe_een_keer(map, args, paden);
        poging += 1;
        match uitkomst {
            Err(fout) if fout.soort == Soort::Slot && fout.melding.contains("index.lock") && poging < 5 => {
                std::thread::sleep(Duration::from_millis(400));
            }
            uitkomst => return uitkomst,
        }
    }
}

fn doe_een_keer(map: &Path, args: &[&str], paden: Option<&[&str]>) -> Result<(), Fout> {
    let mut cmd = commando(map)?;
    if matches!(args.first(), Some(&("fetch" | "pull" | "push" | "ls-remote"))) {
        naar_remote(&mut cmd, map)?;
    }
    cmd.args(args);
    if paden.is_some() {
        cmd.args(["--pathspec-from-file=-", "--pathspec-file-nul"]);
    }
    let invoer = paden.map(|paden| paden.iter().map(|p| format!(":(literal){p}")).collect::<Vec<_>>().join("\0").into_bytes());
    let uit = draai(cmd, Loop { invoer, ..Loop::tot(ACTIE) })?;
    if uit.gelukt {
        return Ok(());
    }
    let melding = format!("{}\n{}", uit.fout.trim(), String::from_utf8_lossy(&uit.uit).trim()).trim().to_string();
    let slot = || lees(map, &["rev-parse", "--absolute-git-dir"]).ok().map(|git_map| Path::new(&git_map).join("index.lock")).filter(|slot| slot.exists());
    let melding = match melding.is_empty().then(slot).flatten() {
        Some(slot) => format!("Unable to create '{}': File exists.", slot.display()),
        None => melding,
    };
    Err(Fout::new(soort(&melding), melding))
}

pub fn vraag_remote(map: &Path, args: &[&str]) -> Result<String, Fout> {
    let mut cmd = commando(map)?;
    naar_remote(&mut cmd, map)?;
    cmd.args(args);
    let uit = draai(cmd, Loop::tot(OPHALEN))?;
    if uit.gelukt { Ok(String::from_utf8_lossy(&uit.uit).into_owned()) } else { Err(Fout::new(soort(&uit.fout), uit.fout.trim())) }
}

pub fn noteer(actie: &str, fout: &Fout) {
    logboek::noteer("git", &log_regel(actie, fout));
}

fn log_regel(actie: &str, fout: &Fout) -> String {
    match fout.soort {
        soort @ (Soort::Hook | Soort::HookDaarna | Soort::TeLang) => format!("{actie}: {soort:?}"),
        soort => format!("{actie}: {soort:?}: {}", fout.melding),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopt_op_tijd_met_alles_wat_het_startte() {
        let begin = Instant::now();
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 30 & echo $!; wait"]);
        let fout = draai(cmd, Loop::tot(Duration::from_millis(300))).err().unwrap();
        assert_eq!(fout.soort, Soort::TeLang);
        assert!(begin.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn stopt_ook_een_kleinkind_dat_niet_wil() {
        let bewijs = std::env::temp_dir().join(format!("jera-draai-{}", std::process::id()));
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "(trap '' TERM; sleep 5; touch \"$0\") & sleep 30"]).arg(&bewijs);
        let begin = Instant::now();
        assert_eq!(draai(cmd, Loop::tot(Duration::from_millis(300))).err().unwrap().soort, Soort::TeLang);
        std::thread::sleep(Duration::from_secs(7).saturating_sub(begin.elapsed()));
        assert!(!bewijs.exists());
    }

    #[test]
    fn een_hook_komt_niet_in_het_logboek() {
        for soort in [Soort::Hook, Soort::HookDaarna, Soort::TeLang] {
            assert!(!log_regel("committen", &Fout::new(soort, "SLEUTEL")).contains("SLEUTEL"));
        }
        assert!(log_regel("lezen", &Fout::new(Soort::Anders, "fatal: x")).contains("fatal: x"));
    }

    #[test]
    fn wacht_niet_op_een_achterblijver() {
        let begin = Instant::now();
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 8 & echo klaar"]);
        let uit = draai(cmd, Loop::tot(Duration::from_secs(20))).unwrap();
        assert!(uit.gelukt && uit.uit == b"klaar\n");
        assert!(begin.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn stopt_als_ik_het_vraag_of_als_het_genoeg_is() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "sleep 30"]);
        let aan = AtomicBool::new(true);
        assert_eq!(draai(cmd, Loop { stop: Some(&aan), ..Loop::tot(LEZEN) }).err().unwrap().soort, Soort::Gestopt);
        let uit = draai(Command::new("/usr/bin/yes"), Loop { genoeg: Some(1000), ..Loop::tot(LEZEN) }).unwrap();
        assert!(uit.gelukt && uit.uit.len() >= 1000);
    }

    #[test]
    fn elke_fout_zijn_soort() {
        for (tekst, verwacht) in [
            ("fatal: Unable to create '/x/.git/index.lock': File exists.", Soort::Slot),
            ("error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2", Soort::Slot),
            ("error: cannot lock ref 'refs/remotes/origin/f/x': 'refs/remotes/origin/f' exists; cannot create 'refs/remotes/origin/f/x'", Soort::Botsing),
            ("error: some local refs could not be updated; try running\n 'git remote prune origin' to remove any old, conflicting branches", Soort::Botsing),
            ("git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository.", Soort::GeenToegang),
            ("fatal: could not read Username for 'https://github.com': terminal prompts disabled", Soort::GeenToegang),
            ("fatal: unable to access 'https://x/': Could not resolve host: x", Soort::Onbereikbaar),
            ("ssh: Could not resolve hostname x: nodename nor servname provided\nfatal: Could not read from remote repository.", Soort::Onbereikbaar),
            (" ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs", Soort::Achter),
            (" ! [rejected]        feat/y (stale info)\nerror: failed to push some refs", Soort::Veranderd),
            ("remote: error: GH006: Protected branch update failed\n ! [remote rejected] main -> main (protected branch hook declined)", Soort::Geweigerd),
            ("*** Please tell me who you are.", Soort::GeenNaam),
            ("error: gpg failed to sign the data", Soort::Ondertekenen),
            ("CONFLICT (content): Merge conflict in a", Soort::Conflict),
            ("fatal: iets anders", Soort::Anders),
        ] {
            assert_eq!(soort(tekst), verwacht, "{tekst}");
        }
        assert_eq!(Fout::new(Soort::Anders, "warning: x\nhint: y\nfatal: kapot").kort(), "kapot");
    }
}
