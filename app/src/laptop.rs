//! Een Claude-sessie naar de always on laptop brengen en weer terughalen, over ssh. Het gesprek en
//! de code gaan mee, ook wat niet gecommit is. Niet mee gaat wat git negeert, en geen `.env`.
//!
//! Op de laptop heeft elk project een vaste werkmap onder `naar-laptop`: Claude Code vraagt per map
//! of ik haar vertrouw, en zo is dat één keer per project. De sessie draait daar in de tmux-server
//! die er al is; een server die over ssh start, kan niet bij de login van Claude.
//! Zolang een sessie weg is, staat ze in `laptop.json` en heet haar gesprek hier `.jsonl.laptop`,
//! zodat ik haar niet op twee plekken voortzet.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

use serde_json::{Value, json};

use crate::claude;
use crate::status::{Gelezen, Lezer, gelezen};
use crate::taal::t;

/// Een sessie op de laptop.
#[derive(Clone, PartialEq, Debug)]
pub struct Weg {
    /// Het gesprek, en de map onder `~/.claude/projects` waar het hier staat.
    pub id: String,
    project: PathBuf,
    /// De map van de sessie, de hoofdmap van haar tab en de map van haar worktree.
    pub map: PathBuf,
    pub root: PathBuf,
    top: PathBuf,
    pub titel: String,
    /// De branch (leeg: geen), de commit en de foto van de werkmap toen ze wegging.
    branch: String,
    basis: String,
    foto: String,
    /// De werkmap op de laptop.
    daar: String,
}

const SSH: [&str; 8] =
    ["-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"];
const TMUX: &str = "T=/opt/homebrew/bin/tmux\n";

/// `foto`: legt de werkmap vast als commit op HEAD, zonder de werkmap, de index of een branch te
/// veranderen. Zonder `.env`, en zonder de worktrees die Claude in de map zet.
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

/// Tekst als één woord voor de shell.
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

/// Draait een script op `pc`, of hier in `map`.
fn script(pc: Option<&str>, map: &Path, tekst: &str) -> Result<String, String> {
    let mut commando = match pc {
        Some(pc) => {
            let mut ssh = Command::new("ssh");
            ssh.args(SSH).args([pc, "/bin/sh -s"]);
            ssh
        }
        None => {
            let mut sh = Command::new("/bin/sh");
            sh.arg("-s").current_dir(map);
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
    let uit = Command::new("git").env("GIT_TERMINAL_PROMPT", "0").env("GIT_SSH_COMMAND", ssh).arg("-C").arg(map).args(args).output();
    uitkomst(uit.map_err(|e| e.to_string())?)
}

/// Kopieert met rsync. `pc:` voor een pad is de laptop.
fn kopieer(extra: &[&str], van: &[String], naar: &str) -> Result<(), String> {
    let uit = Command::new("rsync").arg("-a").args(["-e", &format!("ssh {}", SSH.join(" "))]).args(extra).args(van).arg(naar).output();
    uitkomst(uit.map_err(|e| e.to_string())?).map(drop)
}

fn bestand() -> PathBuf {
    crate::gegevens().join("laptop.json")
}

/// De sessies die nu op de laptop staan.
pub fn weg() -> Vec<Weg> {
    let json: Value = std::fs::read_to_string(bestand()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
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

fn bewaar(alle: &[Weg]) -> Result<(), String> {
    let json: Vec<Value> = alle
        .iter()
        .map(|w| {
            json!({ "id": w.id, "project": w.project, "map": w.map, "root": w.root, "top": w.top, "titel": w.titel,
                "branch": w.branch, "basis": w.basis, "foto": w.foto, "daar": w.daar })
        })
        .collect();
    // Eerst ernaast: een half bestand zou de sessies op de laptop kwijt zijn.
    let nieuw = bestand().with_extension("nieuw");
    std::fs::create_dir_all(crate::gegevens())
        .and_then(|_| std::fs::write(&nieuw, json!(json).to_string()))
        .and_then(|_| std::fs::rename(&nieuw, bestand()))
        .map_err(|e| e.to_string())
}

/// Wacht tot proces `pid` weg is.
fn wacht_op_einde(pid: u64) -> Result<(), String> {
    for _ in 0..100 {
        let leeft = Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !leeft {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(t("Claude stopt niet.", "Claude does not stop.").into())
}

/// Een sessie die klaarstaat om te gaan, met het proces van Claude.
pub struct Klaar {
    pub weg: Weg,
    claude: u64,
}

impl Weg {
    /// De naam van de werkmap, en van de sessie in tmux en in de Claude-app.
    fn naam(&self) -> String {
        format!("jera-{}", self.daar.rsplit('/').next().unwrap_or_default())
    }

    /// De map van de sessie op de laptop.
    fn map_daar(&self) -> String {
        match self.map.strip_prefix(&self.top) {
            Ok(rel) if !rel.as_os_str().is_empty() => format!("{}/{}", self.daar, rel.display()),
            _ => self.daar.clone(),
        }
    }

    /// De map van haar gesprekken op de laptop, vanaf de thuismap daar.
    fn project_daar(&self) -> String {
        format!(".claude/projects/{}", claude::projectcode(Path::new(&self.map_daar())))
    }

    fn gesprek(&self) -> PathBuf {
        self.project.join(format!("{}.jsonl", self.id))
    }

    fn gesprek_weg(&self) -> PathBuf {
        self.project.join(format!("{}.jsonl.laptop", self.id))
    }

    /// Start de sessie in tmux als ze daar niet draait.
    fn start(&self, claude: &str) -> String {
        let (naam, map) = (q(&self.naam()), q(&self.map_daar()));
        let claude = q(&format!("claude {claude}"));
        format!(
            "{TMUX}$T ls >/dev/null 2>&1 || {{ echo 'tmux draait niet op de laptop' >&2; exit 1; }}
$T has-session -t {exact} 2>/dev/null || {{ $T new-session -d -s {naam} -x 120 -y 40 -c {map} /bin/zsh -ilc {claude} && $T set -t {naam} status off && $T set -t {naam} mouse on; }}
",
            exact = q(&format!("={}", self.naam())),
        )
    }

    /// Het commando voor de terminal hier: kijkt mee op de laptop en koppelt opnieuw als de lijn
    /// wegvalt. Draait de sessie daar niet meer, dan gaat ze verder waar ze was.
    pub fn kijk_mee(&self, pc: &str) -> String {
        let naam = self.naam();
        let daar = format!("{}$T attach -t {}", self.start(&format!("--continue --remote-control {}", q(&naam))), q(&format!("={naam}")));
        format!("trap '' INT; while :; do ssh -t {} {} {}; sleep 3; done", SSH.join(" "), q(pc), q(&format!("/bin/sh -c {}", q(&daar))))
    }

    /// Het eerste bericht op de laptop.
    pub fn vraag_daar(&self, bezig: bool) -> String {
        let (hier, daar) = (self.top.display(), &self.daar);
        let waar = match crate::taal::engels() {
            true => format!("This session now runs on my always-on laptop. The project is in {daar} instead of {hier}; use only that folder. There are no .env files and dev servers have stopped."),
            false => format!("Deze sessie draait nu op mijn always on laptop. Het project staat in {daar} in plaats van {hier}; werk alleen in die map. Er zijn geen .env-bestanden en dev-servers zijn gestopt."),
        };
        format!("{waar} {}", verder(bezig))
    }

    /// Maakt de werkmap op de laptop vrij voor een volgende sessie.
    fn geef_vrij(&self, pc: &str) {
        let _ = script(Some(pc), Path::new("/"), &format!("rm -f {}/.git/jera-bezig", q(&self.daar)));
    }
}

impl Klaar {
    /// De sessie gaat toch niet.
    pub fn laat_hier(&self, pc: &str) {
        self.weg.geef_vrij(pc);
    }
}

/// Wat Claude te horen krijgt op de plek waar hij verdergaat.
fn verder(bezig: bool) -> &'static str {
    match bezig {
        true => t("Ga verder met waar je mee bezig was.", "Continue what you were working on."),
        false => t("Wacht op mijn volgende bericht.", "Wait for my next message."),
    }
}

/// Zet de code tot en met de laatste commit alvast op de laptop. De sessie draait hier nog door;
/// `shell` is het pid van haar shell.
pub fn voorbereid(pc: &str, shell: u32, map: &Path, root: &Path, titel: String) -> Result<Klaar, String> {
    let gesprek = || -> Option<(String, u64, PathBuf)> {
        let id = Lezer::default().lees().remove(&shell)?.id;
        let claude = claude::sessies().iter().find(|s| s["sessionId"] == id.as_str())?["pid"].as_u64()?;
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
    // Een werkmap die bezet is of van een ander project met dezelfde naam, krijgt een nummer erachter.
    let daar = script(
        Some(pc),
        &top,
        &format!(
            "{TMUX}$T ls >/dev/null 2>&1 || {{ echo 'tmux draait niet op de laptop' >&2; exit 1; }}
b=\"$HOME/PycharmProjects/naar-laptop\"; naam={naam}; van={van}; n=$naam; i=1
while [ -e \"$b/$n\" ] && {{ [ -e \"$b/$n/.git/jera-bezig\" ] || [ \"$(cat \"$b/$n/.git/jera-van\" 2>/dev/null)\" != \"$van\" ]; }}; do i=$((i+1)); n=$naam-$i; done
mkdir -p \"$b/$n\" && cd \"$b/$n\" && {{ [ -d .git ] || git init -q; }} && printf %s \"$van\" > .git/jera-van && touch .git/jera-bezig && pwd -P",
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

/// Brengt de sessie weg. Ze is hier net gestopt. Lukt het niet, dan staat alles hier zoals het was.
pub fn breng(pc: &str, klaar: Klaar, vraag: &str) -> Result<Weg, String> {
    let mut weg = klaar.weg;
    let uit = wacht_op_einde(klaar.claude).and_then(|_| zet_over(pc, &mut weg, vraag));
    if uit.is_err() {
        if weg.gesprek_weg().exists() {
            let _ = std::fs::rename(weg.gesprek_weg(), weg.gesprek());
        }
        let _ = bewaar(&self::weg().into_iter().filter(|w| w.daar != weg.daar).collect::<Vec<_>>());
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

    let mut alle = self::weg();
    alle.push(weg.clone());
    bewaar(&alle)?;
    std::fs::rename(weg.gesprek(), weg.gesprek_weg()).map_err(|e| e.to_string())?;
    let claude = format!("--resume {} --remote-control {} {}", weg.id, q(&weg.naam()), q(vraag));
    script(Some(pc), &weg.top, &weg.start(&claude)).map(drop)
}

/// Zet de werkmap op de laptop gelijk met hier: dezelfde branch en commit, met het werk dat niet
/// gecommit was als wijzigingen. Wat er van de vorige keer stond is al teruggehaald.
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

/// Een sessie die terug is: haar gesprek, en de branch met haar werk als dat niet in de map zelf kon.
pub struct Terug {
    pub id: String,
    pub branch: Option<String>,
}

impl Terug {
    /// Waarmee Claude hier verdergaat: het gesprek en het eerste bericht.
    pub fn start(&self, weg: &Weg, bezig: bool) -> String {
        let hier = weg.top.display();
        let engels = crate::taal::engels();
        let mut vraag = match engels {
            true => format!("This session runs on my Mac again. The project is in {hier}; use only that folder."),
            false => format!("Deze sessie draait weer op mijn Mac. Het project staat in {hier}; werk alleen in die map."),
        };
        if let Some(branch) = &self.branch {
            vraag += &match engels {
                true => format!(" The folder changed in the meantime, so your work from the laptop is in the branch {branch} and not in the folder. Do not merge it without asking."),
                false => format!(" Hier is intussen iets veranderd, dus je werk van de laptop staat in de branch {branch} en niet in de map. Voeg het niet samen zonder het te vragen."),
            };
        }
        // Met werk in een aparte branch beslis ik eerst wat ermee gebeurt.
        format!("--resume {} {}", self.id, q(&format!("{vraag} {}", verder(bezig && self.branch.is_none()))))
    }
}

/// Stopt de sessie op de laptop en haalt haar gesprek en code terug.
pub fn haal(pc: &str, weg: &Weg) -> Result<Terug, String> {
    if !weg.map.is_dir() {
        return Err(format!("{} {}", weg.map.display(), t("is er niet meer.", "no longer exists.")));
    }
    let naam = weg.naam();
    let uit = script(
        Some(pc),
        &weg.top,
        &format!(
            "{TMUX}{FOTO}
cd {daar} || exit 1
p=$($T list-panes -s -t {exact} -F '#{{pane_pid}}' 2>/dev/null)
c=$(grep -l {tmux} ~/.claude/sessions/*.json 2>/dev/null | sed 's#.*/##; s#[.]json$##')
$T kill-session -t {exact} 2>/dev/null
for x in $p $c; do n=0; while kill -0 $x 2>/dev/null; do n=$((n+1)); [ $n -lt 100 ] || {{ echo 'Claude stopt niet' >&2; exit 1; }}; sleep 0.1; done; done
f=$(foto) && git update-ref refs/jera/terug $f && echo $f && git rev-parse HEAD && {{ git symbolic-ref -q --short HEAD || echo; }} && cd && basename \"$(ls -t {project}/*.jsonl | head -1)\" .jsonl",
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
    haal_geheugen(&format!("{project}memory/"), &weg.project.join("memory"));
    let branch = verwerk(weg, foto, kop, branch)?;

    bewaar(&self::weg().into_iter().filter(|w| w.daar != weg.daar).collect::<Vec<_>>())?;
    let _ = std::fs::remove_file(weg.gesprek_weg());
    let _ = script(None, &weg.top, &format!("git for-each-ref --format='delete %(refname)' {refs} | git update-ref --stdin"));
    weg.geef_vrij(pc);
    Ok(Terug { id: id.into(), branch })
}

/// Wat Claude op de laptop onthield: nieuwe en nieuwere bestanden, en hun regels in `MEMORY.md`.
fn haal_geheugen(van: &str, map: &Path) {
    let tijdelijk = map.join(".laptop");
    if std::fs::create_dir_all(&tijdelijk).is_ok()
        && kopieer(&[], &[van.to_string()], &format!("{}/", tijdelijk.display())).is_ok()
        && kopieer(&["--update", "--exclude=/MEMORY.md"], &[format!("{}/", tijdelijk.display())], &format!("{}/", map.display())).is_ok()
    {
        let lees = |pad: PathBuf| std::fs::read_to_string(pad).unwrap_or_default();
        let hier = lees(map.join("MEMORY.md"));
        // Een regel hoort bij een bestand: staat dat er hier al in, dan blijft de regel van hier.
        let doel = |regel: &str| regel.split_once("](").and_then(|(_, r)| r.split_once(')')).map(|(d, _)| format!("]({d})"));
        let nieuw: Vec<String> = lees(tijdelijk.join("MEMORY.md"))
            .lines()
            .filter(|r| doel(r).is_some_and(|d| !hier.contains(&d)))
            .map(str::to_string)
            .collect();
        if !nieuw.is_empty() {
            let _ = std::fs::write(map.join("MEMORY.md"), format!("{}\n{}\n", hier.trim_end(), nieuw.join("\n")).trim_start());
        }
    }
    let _ = std::fs::remove_dir_all(tijdelijk);
}

/// Zet het werk van de laptop in de map. Is hier intussen iets veranderd, dan komt het in een eigen
/// branch en blijft de map zoals ze is; die branch komt terug. De branches van de laptop staan al
/// onder `refs/jera/<naam>/heads`.
fn verwerk(weg: &Weg, foto: &str, kop: &str, branch: &str) -> Result<Option<String>, String> {
    let top = &weg.top;
    let g = |args: &[&str]| git(top, args);
    let hash = |naam: &str| g(&["rev-parse", "-q", "--verify", &format!("refs/heads/{naam}")]).ok();
    let boom = |commit: &str| g(&["rev-parse", &format!("{commit}^{{tree}}")]);
    let vooruit = |van: &str, naar: &str| g(&["merge-base", "--is-ancestor", van, naar]).is_ok();
    // Een vrije naam onder laptop/.
    let vrij = |naam: &str| {
        (1..).map(|i| if i == 1 { format!("laptop/{naam}") } else { format!("laptop/{naam}-{i}") }).find(|n| hash(n).is_none()).unwrap()
    };

    let hier = script(None, top, &format!("{FOTO}foto"))?;
    // Een nieuw bestand van de laptop dat hier al staat, ook als git het hier negeert.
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
        // Van de foto toen naar de foto nu: git raakt alleen aan wat op de laptop veranderde.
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

    // De andere branches die daar gemaakt of verder gegaan zijn.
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

/// De stand van de sessies op de laptop, op de naam van hun tmux-sessie. `None`: niet bereikbaar.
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

    /// Een repo met een wijziging, een nieuw bestand en een .env, en de werkmap op de "laptop".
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
        // Hier is er niets veranderd, ook niet wat klaarstond voor de commit.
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
}
