use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

use serde_json::{Value, json};

use crate::claude;
use crate::opslag;
use crate::programma;
use crate::status::{Gelezen, Lezer, gelezen};
use crate::taal::t;

#[derive(Clone, PartialEq, Debug)]
pub struct Weg {
    pub id: String,
    project: PathBuf,
    pub map: PathBuf,
    pub root: PathBuf,
    top: PathBuf,
    pub titel: String,
    branch: String,
    basis: String,
    foto: String,
    daar: String,
}

const SSH: [&str; 8] =
    ["-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"];

fn plek(sleutel: &str, anders: &str) -> String {
    let json = opslag::lees_json(&crate::gegevens().join("instellingen.json"));
    json[sleutel].as_str().filter(|pad| !pad.is_empty()).unwrap_or(anders).to_string()
}

fn tmux() -> String {
    format!("T={}\n", q(&plek("laptop_tmux", "/opt/homebrew/bin/tmux")))
}

fn eis_tmux() -> String {
    let fout = t("Op de remote draait geen tmux.", "tmux is not running on the remote.");
    format!("$T ls >/dev/null 2>&1 || {{ echo {} >&2; exit 1; }}", q(fout))
}

fn werkmap() -> String {
    const EERDER: &str = "PycharmProjects/naar-laptop";
    const STANDAARD: &str = "jera-remote";
    match plek("laptop_map", "") {
        eigen if !eigen.is_empty() => format!("b=\"$HOME\"/{}", q(&eigen)),
        _ => format!("b=\"$HOME/{EERDER}\"; [ -d \"$b\" ] || b=\"$HOME/{STANDAARD}\""),
    }
}

fn noteer<T>(wat: &str, uit: Result<T, impl std::fmt::Display>) {
    if let Err(fout) = uit {
        crate::logboek::noteer("laptop", &format!("{wat}: {fout}"));
    }
}

const FOTO: &str = r#"
foto() {
  g=$(git rev-parse --absolute-git-dir) || return 1
  i="$g/jera-index"
  cp "$g/index" "$i" 2>/dev/null
  GIT_INDEX_FILE="$i" git read-tree --reset HEAD &&
  GIT_INDEX_FILE="$i" git -c advice.addEmbeddedRepo=false add -A -- . ':(exclude,glob)**/.env' ':(exclude,glob)**/.env.*' ':(exclude).claude/worktrees' &&
  b=$(GIT_INDEX_FILE="$i" git write-tree) &&
  git commit-tree "$b" -p HEAD -m 'Werk dat nog niet gecommit was'
  r=$?
  rm -f "$i"
  return $r
}
"#;

fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn uitkomst(uit: std::process::Output) -> Result<String, String> {
    if uit.status.success() {
        return Ok(String::from_utf8_lossy(&uit.stdout).trim().to_string());
    }
    let fout = String::from_utf8_lossy(&uit.stderr).trim().to_string();
    Err(if fout.is_empty() { t("mislukt", "failed").into() } else { fout })
}

fn path() -> String {
    let git = programma::vind("git").and_then(|git| Some(git.parent()?.display().to_string()));
    git.into_iter().chain([programma::path()]).collect::<Vec<_>>().join(":")
}

fn script(pc: Option<&str>, map: &Path, tekst: &str) -> Result<String, String> {
    let mut commando = match pc {
        Some(pc) => {
            let mut ssh = Command::new("/usr/bin/ssh");
            ssh.args(SSH).args([pc, "/bin/sh -s"]);
            ssh
        }
        None => {
            let mut sh = Command::new("/bin/sh");
            sh.arg("-s").current_dir(map).env("PATH", path());
            sh
        }
    };
    let mut kind =
        commando.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut invoer) = kind.stdin.take() {
        let _ = invoer.write_all(tekst.as_bytes());
    }
    uitkomst(kind.wait_with_output().map_err(|e| e.to_string())?)
}

fn git(map: &Path, args: &[&str]) -> Result<String, String> {
    let ssh = format!("ssh {}", SSH.join(" "));
    let uit = programma::git().env("GIT_TERMINAL_PROMPT", "0").env("GIT_SSH_COMMAND", ssh).arg("-C").arg(map).args(args).output();
    uitkomst(uit.map_err(|e| e.to_string())?)
}

fn kopieer(extra: &[&str], van: &[String], naar: &str) -> Result<(), String> {
    let uit = Command::new("/usr/bin/rsync").arg("-a").args(["-e", &format!("ssh {}", SSH.join(" "))]).args(extra).args(van).arg(naar).output();
    uitkomst(uit.map_err(|e| e.to_string())?).map(drop)
}

fn bestand() -> PathBuf {
    crate::gegevens().join("laptop.json")
}

pub fn weg() -> Vec<Weg> {
    let json = opslag::lees_json(&bestand());
    let tekst = |w: &Value, sleutel: &str| w[sleutel].as_str().unwrap_or_default().to_string();
    json.as_array()
        .into_iter()
        .flatten()
        .map(|w| Weg {
            id: tekst(w, "id"),
            project: tekst(w, "project").into(),
            map: tekst(w, "map").into(),
            root: tekst(w, "root").into(),
            top: tekst(w, "top").into(),
            titel: tekst(w, "titel"),
            branch: tekst(w, "branch"),
            basis: tekst(w, "basis"),
            foto: tekst(w, "foto"),
            daar: tekst(w, "daar"),
        })
        .collect()
}

static LIJST: Mutex<()> = Mutex::new(());

fn wijzig(pas_aan: impl FnOnce(&mut Vec<Weg>)) -> Result<(), String> {
    let _slot = opslag::slot(&LIJST);
    let mut alle = weg();
    pas_aan(&mut alle);
    let json: Vec<Value> = alle
        .iter()
        .map(|w| {
            json!({ "id": w.id, "project": w.project, "map": w.map, "root": w.root, "top": w.top, "titel": w.titel,
                "branch": w.branch, "basis": w.basis, "foto": w.foto, "daar": w.daar })
        })
        .collect();
    opslag::schrijf(&bestand(), Value::from(json).to_string().as_bytes()).map_err(|e| e.to_string())
}

fn wacht_op_einde(pid: u32) -> Result<(), String> {
    for _ in 0..100 {
        if claude::proces(pid).is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(t("Claude stopt niet.", "Claude does not stop.").into())
}

pub struct Klaar {
    pub weg: Weg,
    claude: u32,
}

impl Weg {
    fn naam(&self) -> String {
        format!("jera-{}", self.daar.rsplit('/').next().unwrap_or_default())
    }

    fn map_daar(&self) -> String {
        match self.map.strip_prefix(&self.top) {
            Ok(rel) if !rel.as_os_str().is_empty() => format!("{}/{}", self.daar, rel.display()),
            _ => self.daar.clone(),
        }
    }

    fn project_daar(&self) -> String {
        format!(".claude/projects/{}", claude::projectcode(Path::new(&self.map_daar())))
    }

    fn gesprek(&self) -> PathBuf {
        self.project.join(format!("{}.jsonl", self.id))
    }

    fn gesprek_weg(&self) -> PathBuf {
        self.project.join(format!("{}.jsonl.laptop", self.id))
    }

    fn start(&self, claude: &str) -> String {
        let (naam, map) = (q(&self.naam()), q(&self.map_daar()));
        let claude = q(&format!("claude {claude}"));
        format!(
            "{}{}
$T has-session -t {exact} 2>/dev/null || {{ $T new-session -d -s {naam} -x 120 -y 40 -c {map} /bin/zsh -ilc {claude} && $T set -t {naam} status off && $T set -t {naam} mouse on; }}
",
            tmux(),
            eis_tmux(),
            exact = q(&format!("={}", self.naam())),
        )
    }

    fn draait(&self, pc: &str) -> Result<bool, String> {
        let vraag = format!("{}if $T has-session -t {} 2>/dev/null; then echo ja; fi", tmux(), q(&format!("={}", self.naam())));
        script(Some(pc), &self.top, &vraag).map(|uit| uit == "ja")
    }

    pub fn kijk_mee(&self, pc: &str) -> String {
        let naam = self.naam();
        let daar = format!("{}$T attach -t {}", self.start(&format!("--continue --remote-control {}", q(&naam))), q(&format!("={naam}")));
        format!("trap '' INT; while :; do ssh -t {} {} {}; sleep 3; done", SSH.join(" "), q(pc), q(&format!("/bin/sh -c {}", q(&daar))))
    }

    pub fn vraag_daar(&self, bezig: bool) -> String {
        let (hier, daar) = (self.top.display(), &self.daar);
        let waar = match crate::taal::engels() {
            true => format!("This session now runs on another computer. The project is in {daar} instead of {hier}; use only that folder. There are no .env files and dev servers have stopped."),
            false => format!("Deze sessie draait nu op een andere computer. Het project staat in {daar} in plaats van {hier}; werk alleen in die map. Er zijn geen .env-bestanden en dev-servers zijn gestopt."),
        };
        format!("{waar} {}", verder(bezig))
    }

    fn geef_vrij(&self, pc: &str) {
        noteer("werkmap vrijgeven", script(Some(pc), Path::new("/"), &format!("rm -f {}/.git/jera-bezig", q(&self.daar))));
    }
}

impl Klaar {
    pub fn laat_hier(&self, pc: &str) {
        self.weg.geef_vrij(pc);
    }
}

fn verder(bezig: bool) -> &'static str {
    match bezig {
        true => t("Ga verder met waar je mee bezig was.", "Continue what you were working on."),
        false => t("Wacht op mijn volgende bericht.", "Wait for my next message."),
    }
}

pub fn voorbereid(pc: &str, shell: u32, map: &Path, root: &Path, titel: String) -> Result<Klaar, String> {
    let gesprek = || -> Option<(String, u32, PathBuf)> {
        let id = Lezer::default().lees().remove(&shell)?.id;
        let claude = claude::sessies().iter().find(|s| s["sessionId"] == id.as_str())?["pid"].as_u64()?.try_into().ok()?;
        let projecten = std::fs::read_dir(claude::map().join("projects")).ok()?;
        let project = projecten.flatten().map(|d| d.path()).find(|d| d.join(format!("{id}.jsonl")).is_file())?;
        Some((id, claude, project))
    };
    let geen = || t("Er is nog geen gesprek.", "There is no conversation yet.").to_string();
    gesprek().ok_or_else(geen)?;
    let top = PathBuf::from(git(map, &["rev-parse", "--show-toplevel"])?);
    let basis = git(&top, &["rev-parse", "-q", "--verify", "HEAD"]).map_err(|_| t("Er is nog geen commit.", "There is no commit yet."))?;
    let bezig = "g=$(git rev-parse --absolute-git-dir); [ ! -e \"$g/MERGE_HEAD\" ] && [ ! -e \"$g/rebase-merge\" ] && [ ! -e \"$g/rebase-apply\" ]";
    script(None, &top, bezig).map_err(|_| t("Maak eerst de merge of rebase af.", "Finish the merge or rebase first."))?;

    let map = map.canonicalize().map_err(|e| e.to_string())?;
    let naam: String = crate::venster::naam(root).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let daar = script(
        Some(pc),
        &top,
        &format!(
            "{}{}
{werkmap}; naam={naam}; van={van}; n=$naam; i=1
while [ -e \"$b/$n\" ] && {{ [ -e \"$b/$n/.git/jera-bezig\" ] || [ \"$(cat \"$b/$n/.git/jera-van\" 2>/dev/null)\" != \"$van\" ]; }}; do i=$((i+1)); n=$naam-$i; done
mkdir -p \"$b/$n\" && cd \"$b/$n\" && {{ [ -d .git ] || git init -q; }} && printf %s \"$van\" > .git/jera-van && touch .git/jera-bezig && pwd -P",
            tmux(),
            eis_tmux(),
            werkmap = werkmap(),
            naam = q(&naam),
            van = q(&root.to_string_lossy()),
        ),
    )?;
    let mut weg =
        Weg { id: String::new(), project: PathBuf::new(), map, root: root.into(), top, titel, branch: String::new(), basis, foto: String::new(), daar };
    let klaar = git(&weg.top, &["push", "-q", "--no-verify", "--force", &format!("{pc}:{}", weg.daar), &format!("{}:refs/jera/basis", weg.basis)])
        .and_then(|_| gesprek().ok_or_else(geen));
    match klaar {
        Ok((id, claude, project)) => {
            (weg.id, weg.project) = (id, project);
            Ok(Klaar { weg, claude })
        }
        Err(fout) => {
            weg.geef_vrij(pc);
            Err(fout)
        }
    }
}

pub fn breng(pc: &str, klaar: Klaar, vraag: &str) -> Result<Weg, String> {
    let mut weg = klaar.weg;
    let uit = wacht_op_einde(klaar.claude).and_then(|_| zet_over(pc, &mut weg, vraag));
    if uit.is_err() {
        if weg.gesprek_weg().exists() {
            noteer("gesprek terugzetten", std::fs::rename(weg.gesprek_weg(), weg.gesprek()));
        }
        noteer("lijst bewaren", wijzig(|alle| alle.retain(|w| w.daar != weg.daar)));
        weg.geef_vrij(pc);
    }
    uit.map(|_| weg)
}

fn zet_over(pc: &str, weg: &mut Weg, vraag: &str) -> Result<(), String> {
    weg.basis = git(&weg.top, &["rev-parse", "HEAD"])?;
    weg.branch = git(&weg.top, &["symbolic-ref", "-q", "--short", "HEAD"]).unwrap_or_default();
    weg.foto = script(None, &weg.top, &format!("{FOTO}foto"))?;
    git(&weg.top, &["push", "-q", "--no-verify", "--force", &format!("{pc}:{}", weg.daar), &format!("{}:refs/jera/heen", weg.foto)])?;
    script(Some(pc), &weg.top, &klaarzetten(weg, &git(&weg.top, &["remote", "get-url", "origin"]).unwrap_or_default()))?;

    let project = weg.project_daar();
    script(Some(pc), &weg.top, &format!("cd && rm -rf {p} && mkdir -p {p}", p = q(&project)))?;
    let van: Vec<String> = [weg.gesprek(), weg.project.join(&weg.id), weg.project.join("memory")]
        .iter()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    kopieer(&[], &van, &format!("{pc}:{project}/"))?;

    wijzig(|alle| alle.push(weg.clone()))?;
    std::fs::rename(weg.gesprek(), weg.gesprek_weg()).map_err(|e| e.to_string())?;
    let claude = format!("--resume {} --remote-control {} {}", q(&weg.id), q(&weg.naam()), q(vraag));
    match script(Some(pc), &weg.top, &weg.start(&claude)) {
        Err(fout) if weg.draait(pc) != Ok(false) => {
            noteer("starten", Err::<(), _>(fout));
            Ok(())
        }
        uit => uit.map(drop),
    }
}

fn klaarzetten(weg: &Weg, origin: &str) -> String {
    let branch = if weg.branch.is_empty() { "laptop-werk" } else { &weg.branch };
    let schoon = "git clean -fdq -e .env -e '.env.*'";
    format!(
        "set -e
cd {daar}
git worktree prune
git for-each-ref --format='delete %(refname)' refs/heads | git update-ref --stdin
{schoon}
git update-ref {kop} {basis}
git symbolic-ref HEAD {kop}
git read-tree --reset -u {foto}
{schoon}
git reset -q
git remote remove origin 2>/dev/null || true
[ -z {origin} ] || git remote add origin {origin}",
        daar = q(&weg.daar),
        kop = q(&format!("refs/heads/{branch}")),
        basis = weg.basis,
        foto = weg.foto,
        origin = q(origin),
    )
}

pub struct Terug {
    pub id: String,
    pub branch: Option<String>,
}

impl Terug {
    pub fn start(&self, weg: &Weg, bezig: bool) -> String {
        let hier = weg.top.display();
        let engels = crate::taal::engels();
        let mut vraag = match engels {
            true => format!("This session runs on the first computer again. The project is in {hier}; use only that folder."),
            false => format!("Deze sessie draait weer op de eerste computer. Het project staat in {hier}; werk alleen in die map."),
        };
        if let Some(branch) = &self.branch {
            vraag += &match engels {
                true => format!(" The folder changed in the meantime, so your work from the other computer is in the branch {branch} and not in the folder. Do not merge it without asking."),
                false => format!(" Hier is intussen iets veranderd, dus je werk van de andere computer staat in de branch {branch} en niet in de map. Voeg het niet samen zonder het te vragen."),
            };
        }
        format!("--resume {} {}", q(&self.id), q(&format!("{vraag} {}", verder(bezig && self.branch.is_none()))))
    }
}

pub fn haal(pc: &str, weg: &Weg) -> Result<Terug, String> {
    if !weg.map.is_dir() {
        return Err(format!("{} {}", weg.map.display(), t("is er niet meer.", "no longer exists.")));
    }
    let naam = weg.naam();
    let uit = script(
        Some(pc),
        &weg.top,
        &format!(
            "{}{FOTO}
cd {daar} || exit 1
p=$($T list-panes -s -t {exact} -F '#{{pane_pid}}' 2>/dev/null)
c=$(grep -l {tmux} ~/.claude/sessions/*.json 2>/dev/null | sed 's#.*/##; s#[.]json$##')
$T kill-session -t {exact} 2>/dev/null
for x in $p $c; do n=0; while kill -0 $x 2>/dev/null; do n=$((n+1)); [ $n -lt 100 ] || {{ echo {stopt_niet} >&2; exit 1; }}; sleep 0.1; done; done
f=$(foto) && git update-ref refs/jera/terug $f && echo $f && git rev-parse HEAD && {{ git symbolic-ref -q --short HEAD || echo; }} && cd && basename \"$(ls -t {project}/*.jsonl | head -1)\" .jsonl",
            tmux(),
            stopt_niet = q(t("Claude stopt niet.", "Claude does not stop.")),
            daar = q(&weg.daar),
            exact = q(&format!("={naam}")),
            tmux = q(&format!("\"tmux\":\"{naam}:")),
            project = q(&weg.project_daar()),
        ),
    )?;
    let regels: Vec<&str> = uit.lines().collect();
    let [foto, kop, branch, id] = regels[..] else { return Err(uit) };
    let refs = format!("refs/jera/{naam}");
    git(
        &weg.top,
        &["fetch", "-q", "--no-tags", "--no-write-fetch-head", "--recurse-submodules=no", &format!("{pc}:{}", weg.daar),
            &format!("+refs/heads/*:{refs}/heads/*"), &format!("+refs/jera/terug:{refs}/terug")],
    )?;
    let project = format!("{pc}:{}/", weg.project_daar());
    kopieer(&["--exclude=/memory"], std::slice::from_ref(&project), &format!("{}/", weg.project.display()))?;
    if heeft_geheugen(Some(pc), &weg.project_daar())? {
        haal_geheugen(&format!("{project}memory/"), &weg.project.join("memory"))?;
    }
    let branch = verwerk(weg, foto, kop, branch)?;

    wijzig(|alle| alle.retain(|w| w.daar != weg.daar))?;
    noteer("gesprek opruimen", std::fs::remove_file(weg.gesprek_weg()));
    let opruimen = format!("git for-each-ref --format='delete %(refname)' {refs} | git update-ref --stdin");
    noteer("branches opruimen", script(None, &weg.top, &opruimen));
    weg.geef_vrij(pc);
    Ok(Terug { id: id.into(), branch })
}

fn heeft_geheugen(pc: Option<&str>, project: &str) -> Result<bool, String> {
    let uit = script(pc, Path::new("/"), &format!("cd && if [ -d {} ]; then echo ja; fi", q(&format!("{project}/memory"))))?;
    Ok(uit == "ja")
}

fn haal_geheugen(van: &str, map: &Path) -> Result<(), String> {
    let tijdelijk = map.join(".laptop");
    let klaar = voeg_geheugen_toe(van, &tijdelijk, map);
    let _ = std::fs::remove_dir_all(tijdelijk);
    klaar
}

fn voeg_geheugen_toe(van: &str, tijdelijk: &Path, map: &Path) -> Result<(), String> {
    std::fs::create_dir_all(tijdelijk).map_err(|e| e.to_string())?;
    kopieer(&[], &[van.to_string()], &format!("{}/", tijdelijk.display()))?;
    kopieer(&["--update", "--exclude=/MEMORY.md"], &[format!("{}/", tijdelijk.display())], &format!("{}/", map.display()))?;
    let lijst = map.join("MEMORY.md");
    let fout = |pad: &Path, e: std::io::Error| format!("{}: {e}", pad.display());
    let lees = |pad: &Path| match std::fs::read_to_string(pad) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        uit => uit.map_err(|e| fout(pad, e)),
    };
    let (hier, daar) = (lees(&lijst)?, lees(&tijdelijk.join("MEMORY.md"))?);
    let doel = |regel: &str| regel.split_once("](").and_then(|(_, r)| r.split_once(')')).map(|(d, _)| format!("]({d})"));
    let nieuw: Vec<&str> = daar.lines().filter(|r| doel(r).is_some_and(|d| !hier.contains(&d))).collect();
    if nieuw.is_empty() {
        return Ok(());
    }
    let alles = format!("{}\n{}\n", hier.trim_end(), nieuw.join("\n"));
    opslag::schrijf(&lijst, alles.trim_start().as_bytes()).map_err(|e| fout(&lijst, e))
}

fn verwerk(weg: &Weg, foto: &str, kop: &str, branch: &str) -> Result<Option<String>, String> {
    let top = &weg.top;
    let g = |args: &[&str]| git(top, args);
    let hash = |naam: &str| g(&["rev-parse", "-q", "--verify", &format!("refs/heads/{naam}")]).ok();
    let boom = |commit: &str| g(&["rev-parse", &format!("{commit}^{{tree}}")]);
    let vooruit = |van: &str, naar: &str| g(&["merge-base", "--is-ancestor", van, naar]).is_ok();
    let vrij = |naam: &str| {
        (1..).map(|i| if i == 1 { format!("laptop/{naam}") } else { format!("laptop/{naam}-{i}") }).find(|n| hash(n).is_none()).unwrap_or_default()
    };

    let hier = script(None, top, &format!("{FOTO}foto"))?;
    let botst = g(&["diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", &weg.foto, foto])?
        .split('\0')
        .any(|pad| !pad.is_empty() && top.join(pad).symlink_metadata().is_ok());
    let gelijk = g(&["rev-parse", "HEAD"])? == weg.basis
        && g(&["symbolic-ref", "-q", "--short", "HEAD"]).unwrap_or_default() == weg.branch
        && boom(&hier)? == boom(&weg.foto)?
        && !botst;
    let zelfde = branch == weg.branch && vooruit(&weg.basis, kop);
    let in_map = gelijk
        && !branch.is_empty()
        && (zelfde || hash(branch).is_none())
        && script(
            None,
            top,
            &format!(
                "g=$(git rev-parse --absolute-git-dir); export GIT_INDEX_FILE=\"$g/jera-index\"; cp \"$g/index\" \"$GIT_INDEX_FILE\"
git read-tree --reset {van} && {{ git update-index -q --refresh; git read-tree -m -u {van} {naar}; }}; r=$?; rm -f \"$GIT_INDEX_FILE\"; exit $r",
                van = weg.foto,
                naar = foto,
            ),
        )
        .is_ok();
    let eigen = if in_map {
        if zelfde {
            g(&["update-ref", &format!("refs/heads/{branch}"), kop, &weg.basis])?;
        } else {
            g(&["update-ref", &format!("refs/heads/{branch}"), kop])?;
            g(&["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")])?;
        }
        g(&["reset", "-q"])?;
        None
    } else if boom(foto)? != boom(&weg.foto)? || kop != weg.basis {
        let naam = vrij(if branch.is_empty() { "werk" } else { branch });
        let commit = if boom(foto)? == boom(kop)? { kop } else { foto };
        g(&["update-ref", &format!("refs/heads/{naam}"), commit])?;
        Some(naam)
    } else {
        None
    };

    let refs = format!("refs/jera/{}/heads/", weg.naam());
    for regel in g(&["for-each-ref", "--format=%(objectname) %(refname)", &refs])?.lines() {
        let Some((commit, naam)) = regel.split_once(' ').and_then(|(c, r)| Some((c, r.strip_prefix(&refs)?))) else { continue };
        if naam == branch {
            continue;
        }
        match hash(naam) {
            None if commit == weg.basis => {}
            None => drop(g(&["update-ref", &format!("refs/heads/{naam}"), commit])?),
            Some(h) if vooruit(commit, &h) => {}
            Some(h) if in_map && naam == weg.branch && vooruit(&h, commit) => {
                g(&["update-ref", &format!("refs/heads/{naam}"), commit, &h])?;
            }
            Some(_) => drop(g(&["update-ref", &format!("refs/heads/{}", vrij(naam)), commit])?),
        }
    }
    Ok(eigen)
}

pub fn stand(pc: &str) -> Option<HashMap<String, Gelezen>> {
    let uit = script(
        Some(pc),
        Path::new("/"),
        "for f in ~/.claude/sessions/*.json; do p=${f##*/}; kill -0 ${p%.json} 2>/dev/null && { cat \"$f\"; echo; }; done; true",
    )
    .ok()?;
    let sessies = uit.lines().filter_map(|regel| serde_json::from_str::<Value>(regel).ok());
    Some(sessies.filter_map(|json| Some((json["tmux"].as_str()?.split(':').next()?.to_string(), gelezen(&json)))).collect())
}

impl Weg {
    pub fn stand_in(&self, standen: &HashMap<String, Gelezen>) -> Option<Gelezen> {
        standen.get(&self.naam()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Proef {
        weg: Weg,
        laptop: PathBuf,
        _map: PathBuf,
    }

    fn proef(naam: &str) -> Proef {
        let map = std::env::temp_dir().join(format!("jera-laptop-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        let (hier, laptop) = (map.join("hier"), map.join("laptop"));
        std::fs::create_dir_all(&hier).unwrap();
        script(
            None,
            &map,
            "set -e; git init -q -b main laptop; git init -q -b main hier; cd hier
for d in . ../laptop; do git -C $d config user.name x; git -C $d config user.email x@x; done
printf 'uit/\n.env\n' > .gitignore; echo a > a; echo b > b; echo w > weg; git add .; git commit -qm een
echo a2 > a; echo nieuw > nieuw; rm weg; echo geheim > .env; mkdir uit sub; echo x > uit/x; echo geheim > sub/.env.local; git add a",
        )
        .unwrap();
        let weg = Weg {
            id: "x".into(),
            project: map.clone(),
            map: hier.clone(),
            root: hier.clone(),
            top: hier.clone(),
            titel: "x".into(),
            branch: "main".into(),
            basis: git(&hier, &["rev-parse", "HEAD"]).unwrap(),
            foto: script(None, &hier, &format!("{FOTO}foto")).unwrap(),
            daar: laptop.display().to_string(),
        };
        git(&hier, &["push", "-q", &weg.daar, &format!("{}:refs/jera/heen", weg.foto)]).unwrap();
        script(None, &map, &klaarzetten(&weg, "")).unwrap();
        Proef { weg, laptop, _map: map }
    }

    impl Proef {
        fn daar(&self, tekst: &str) {
            script(None, &self.laptop, &format!("set -e; {tekst}")).unwrap();
        }

        fn hier(&self, tekst: &str) -> String {
            script(None, &self.weg.top, tekst).unwrap()
        }

        fn terug(&self) -> Option<String> {
            let foto = script(None, &self.laptop, &format!("{FOTO}foto")).unwrap();
            let kop = git(&self.laptop, &["rev-parse", "HEAD"]).unwrap();
            let branch = git(&self.laptop, &["symbolic-ref", "-q", "--short", "HEAD"]).unwrap_or_default();
            git(&self.laptop, &["update-ref", "refs/jera/terug", &foto]).unwrap();
            let refs = format!("refs/jera/{}", self.weg.naam());
            git(&self.weg.top, &["fetch", "-q", &self.weg.daar, &format!("+refs/heads/*:{refs}/heads/*"), &format!("+refs/jera/terug:{refs}/terug")])
                .unwrap();
            verwerk(&self.weg, &foto, &kop, &branch).unwrap()
        }
    }

    impl Drop for Proef {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self._map);
        }
    }

    #[test]
    fn heen_gaat_alles_mee_behalve_genegeerd_en_env() {
        let p = proef("heen");
        assert_eq!(git(&p.laptop, &["status", "--porcelain"]).unwrap(), "M a\n D weg\n?? nieuw");
        assert!(!p.laptop.join(".env").exists() && !p.laptop.join("sub").exists() && !p.laptop.join("uit").exists());
        assert_eq!(p.hier("git status --porcelain"), "M  a\n D weg\n?? nieuw\n?? sub/");
    }

    #[test]
    fn terug_in_de_map_als_hier_niets_veranderde() {
        let p = proef("terug");
        p.daar("git add -A; git commit -qm twee; echo b3 > b; rm nieuw; echo nog > nog");
        assert_eq!(p.terug(), None);
        assert_eq!(p.hier("git log --format=%s; git status --porcelain"), "twee\neen\n M b\n D nieuw\n?? nog\n?? sub/");
        assert_eq!(p.hier("cat a b nog .env uit/x sub/.env.local"), "a2\nb3\nnog\ngeheim\nx\ngeheim");
    }

    #[test]
    fn terug_als_branch_als_hier_iets_veranderde() {
        let p = proef("branch");
        p.daar("git add -A; git commit -qm twee; echo b3 > b");
        p.hier("echo anders > b");
        assert_eq!(p.terug().as_deref(), Some("laptop/main"));
        assert_eq!(p.hier("cat b; git log --format=%s; git show laptop/main:b"), "anders\neen\nb3");
    }

    #[test]
    fn een_nieuwe_branch_van_de_laptop_staat_hier_open() {
        let p = proef("nieuw");
        p.daar("git checkout -qb functie; git add -A; git commit -qm twee");
        assert_eq!(p.terug(), None);
        assert_eq!(p.hier("git symbolic-ref --short HEAD; git log --format=%s; git log --format=%s main"), "functie\ntwee\neen\neen");
    }

    #[test]
    fn een_genegeerd_bestand_hier_wordt_niet_overschreven() {
        let p = proef("botst");
        p.daar("mkdir uit; echo laptop > uit/x; git add -f uit/x; git commit -qm twee");
        assert_eq!(p.terug().as_deref(), Some("laptop/main"));
        assert_eq!(p.hier("cat uit/x"), "x");
    }

    #[test]
    fn de_werkmap_is_de_volgende_keer_weer_schoon() {
        let p = proef("weer");
        p.daar("git checkout -qb functie; echo rommel > rommel; git add -A; git commit -qm twee; echo los > los; mkdir uit; echo y > uit/y");
        script(None, &p.laptop, &klaarzetten(&p.weg, "")).unwrap();
        assert_eq!(git(&p.laptop, &["status", "--porcelain"]).unwrap(), "M a\n D weg\n?? nieuw");
        assert_eq!(git(&p.laptop, &["branch", "--format=%(refname:short)"]).unwrap(), "main");
        assert!(p.laptop.join("uit/y").exists());
    }

    #[test]
    fn geheugen_dat_niet_terugkomt_is_een_fout() {
        use std::os::unix::fs::PermissionsExt;
        let p = proef("geheugen");
        let (daar, hier) = (p._map.join("daar"), p._map.join("memory"));
        let van = format!("{}/memory/", daar.display());
        let project = daar.display().to_string();
        assert_eq!(heeft_geheugen(None, &project), Ok(false));
        assert!(haal_geheugen(&van, &hier).is_err());
        assert!(!hier.join(".laptop").exists());

        std::fs::create_dir_all(daar.join("memory")).unwrap();
        std::fs::write(daar.join("memory/MEMORY.md"), "- [A](a.md) daar\n- [B](b.md)\n").unwrap();
        std::fs::write(daar.join("memory/b.md"), "b").unwrap();
        assert_eq!(heeft_geheugen(None, &project), Ok(true));
        let lijst = hier.join("MEMORY.md");
        std::fs::write(&lijst, "- [A](a.md) hier\n").unwrap();
        for rechten in [0o000, 0o400] {
            std::fs::set_permissions(&lijst, std::fs::Permissions::from_mode(rechten)).unwrap();
            assert!(haal_geheugen(&van, &hier).is_err(), "{rechten:o}");
            assert!(!hier.join(".laptop").exists());
        }
        std::fs::set_permissions(&lijst, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(haal_geheugen(&van, &hier), Ok(()));
        assert_eq!(std::fs::read_to_string(&lijst).unwrap(), "- [A](a.md) hier\n- [B](b.md)\n");
        assert_eq!(std::fs::read_to_string(hier.join("b.md")).unwrap(), "b");
        assert!(!hier.join(".laptop").exists());
    }
}
