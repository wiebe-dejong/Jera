//! De poorten waarop iets luistert en de agent-browsers die draaien, met de sessie die ze startte.
//! De meting staat in `research/poorten.md`.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use crate::claude;
use crate::venster::Soort;

#[derive(Clone, PartialEq, Debug)]
pub struct Poort {
    pub nummer: u16,
    pub pid: u32,
    /// Het commando zonder het programma ervoor, zoals `next dev` of `uvicorn app:main`.
    pub commando: String,
    /// De map waaruit het proces is gestart.
    pub map: PathBuf,
    /// De sessie die het startte: het kenmerk van een terminal in Jera, of het id van het gesprek.
    /// Dat laatste blijft hetzelfde als het gesprek wordt voortgezet, ook na een herstart van Jera.
    pub sessie: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Browser {
    pub naam: String,
    pub pid: u32,
    pub sessie: Option<String>,
}

/// Een terminal van Jera die nu draait.
pub struct Terminal {
    /// Zie `kenmerk`.
    pub kenmerk: String,
    pub soort: Soort,
    pub shell: u32,
    pub map: PathBuf,
    /// Het id van het gesprek van Codex, Antigravity of Gebo erin. Dat van Claude Code staat in zijn sessiebestand.
    pub gesprek: Option<String>,
}

/// Wat er nu draait.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Stand {
    pub poorten: Vec<Poort>,
    pub browsers: Vec<Browser>,
    /// De sessies die draaien: kenmerk of gesprek-id naar het pid van de shell en, bij Claude, de naam uit het sessiebestand.
    pub sessies: HashMap<String, (u32, String)>,
    /// De map waarin elke sessie hierboven liep, ook die niet meer draaien.
    pub mappen: HashMap<String, PathBuf>,
}

impl Stand {
    /// Hoort `sessie` bij een sessie die niet meer draait.
    pub fn wees(&self, sessie: &Option<String>) -> bool {
        sessie.as_ref().is_some_and(|id| !self.sessies.contains_key(id))
    }

    /// De pids met een poort en de namen van de agent-browsers van de sessie in de terminal met deze shell.
    pub fn van_shell(&self, shell: u32) -> (HashSet<u32>, HashSet<String>) {
        let hoort = |sessie: &Option<String>| {
            sessie.as_ref().and_then(|id| self.sessies.get(id)).is_some_and(|(s, _)| *s == shell)
        };
        (
            self.poorten.iter().filter(|p| hoort(&p.sessie)).map(|p| p.pid).collect(),
            self.browsers.iter().filter(|b| hoort(&b.sessie)).map(|b| b.naam.clone()).collect(),
        )
    }

    /// Liep `sessie` in het project in `root`.
    pub fn van_project(&self, sessie: Option<&str>, root: &Path) -> bool {
        sessie.and_then(|id| self.mappen.get(id)).is_some_and(|map| map.starts_with(root))
    }

    /// De poorten van het project in `root`: van een sessie daar, of gestart in die map.
    pub fn poorten_van<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a Poort> {
        self.poorten.iter().filter(move |p| self.van_project(p.sessie.as_deref(), root) || p.map.starts_with(root))
    }

    /// De agent-browsers van een sessie in het project in `root`.
    pub fn browsers_van<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a Browser> {
        self.browsers.iter().filter(move |b| self.van_project(b.sessie.as_deref(), root))
    }
}

/// De map van een sessie die niet meer draait, eenmaal uit haar gesprek gelezen.
static MAPPEN: Mutex<Vec<(String, Option<PathBuf>)>> = Mutex::new(Vec::new());

/// `~/.agent-browser`.
fn browsermap() -> PathBuf {
    crate::thuis().join(".agent-browser")
}

/// De variabele met het kenmerk in de omgeving van elke terminal van Jera. Alles wat daarin start
/// erft hem, ook als het loskomt van zijn ouder.
pub const VARIABELE: &str = "JERA_SESSIE";

/// Een nieuw kenmerk voor een terminal in `map`: het pid van Jera, een volgnummer en de map, zoals
/// `812-3:/Users/x/webshop`. Zonder spaties, want `ps` zet er een tussen twee variabelen.
pub fn kenmerk(map: &Path) -> String {
    static VOLGENDE: AtomicU32 = AtomicU32::new(0);
    let map = map.to_string_lossy().replace('%', "%25").replace(' ', "%20");
    format!("{}-{}:{map}", std::process::id(), VOLGENDE.fetch_add(1, Ordering::Relaxed))
}

/// De map in een kenmerk. Een gesprek-id is geen kenmerk.
fn map_in(kenmerk: &str) -> Option<PathBuf> {
    let (_, map) = kenmerk.split_once(':')?;
    Some(PathBuf::from(map.replace("%20", " ").replace("%25", "%")))
}

/// Het gesprek-id dat elk programma meegeeft aan de commando's die het draait.
const GESPREKKEN: [&str; 4] =
    ["CLAUDE_CODE_SESSION_ID", "CODEX_SESSION_ID", "OPENCODE_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID"];

/// Wat er van de sessie in de omgeving van een proces staat.
#[derive(Clone, PartialEq, Default, Debug)]
struct Omgeving {
    kenmerk: Option<String>,
    /// In de volgorde van `GESPREKKEN`.
    gesprekken: [Option<String>; 4],
}

impl Omgeving {
    /// Uit een regel van `ps -E`: het commando met daarachter de variabelen. Leeg als er niets van een sessie in staat.
    fn uit(regel: &str) -> Option<Self> {
        let waarde = |naam: &str| {
            let na = regel.split(&format!(" {naam}=")).nth(1)?;
            na.split(char::is_whitespace).next().filter(|w| !w.is_empty()).map(str::to_string)
        };
        let uit = Self { kenmerk: waarde(VARIABELE), gesprekken: GESPREKKEN.map(waarde) };
        (uit != Self::default()).then_some(uit)
    }

    /// De sessie die hierbij hoort. Eerst de terminal, want een gesprek-id kan van een programma
    /// eromheen komen; daarna een gesprek dat ik na een herstart voortzette.
    fn sessie(&self, sessies: &HashMap<String, (u32, String)>, ouders: &HashMap<u32, u32>) -> Option<String> {
        let ids = self.kenmerk.iter().chain(self.gesprekken.iter().flatten());
        if let Some(id) = ids.into_iter().find(|id| sessies.contains_key(*id)) {
            return Some(id.clone());
        }
        // Een terminal van een andere Jera die nog draait, zoals de test-Jera: die is niet gestopt.
        let jera = self.kenmerk.as_ref().and_then(|k| k.split_once('-')?.0.parse::<u32>().ok());
        if jera.is_some_and(|pid| pid != std::process::id() && ouders.contains_key(&pid)) {
            return None;
        }
        // De sessie is gestopt. Van Codex, Gebo en Antigravity buiten Jera is dat niet te weten.
        self.gesprekken[0].clone().or_else(|| self.kenmerk.clone())
    }
}

/// De sessie die `pid` startte. Een proces dat zijn naam overschrijft (zoals next-server) wist zijn
/// omgeving, en die van een programma van macOS (zoals zsh) toont `ps` niet; dan telt een ouder,
/// tot en met de shell van de terminal of Claude Code zelf (`stam`).
fn herkomst(
    pid: u32,
    ouders: &HashMap<u32, u32>,
    stam: &HashMap<u32, String>,
    omgeving: &HashMap<u32, Omgeving>,
    commandos: &HashMap<u32, String>,
    sessies: &HashMap<String, (u32, String)>,
) -> Option<String> {
    for p in boven(pid, ouders) {
        if commandos.get(&p).is_some_and(|c| is_app(c)) {
            return None;
        }
        if let Some(id) = stam.get(&p) {
            return Some(id.clone());
        }
        if let Some(omgeving) = omgeving.get(&p) {
            return omgeving.sessie(sessies, ouders);
        }
    }
    None
}

/// Een app die vanuit een sessie is geopend (zoals Raycast) erft de omgeving ook, maar is geen server
/// van die sessie. Python draait zelf vanuit `Python.framework/…/Python.app`, en is geen app.
fn is_app(commando: &str) -> bool {
    commando.contains(".app/Contents/") && !commando.contains("/Python.app/Contents/")
}

/// Een programma dat in een sessie draait, luistert zelf ook: Codex, `gebo serve`, Antigravity.
fn is_programma(commando: &str) -> bool {
    const PROGRAMMAS: [&str; 7] = ["claude", "codex", "gebo", "opencode", "opencode.exe", "opencode-pty", "antigravity"];
    let naam = commando.split_whitespace().next().and_then(|c| c.rsplit('/').next());
    naam.is_some_and(|naam| PROGRAMMAS.contains(&naam))
}

/// Luisteren een proces en zijn ouder op dezelfde poort (zoals een server met werkers), dan telt de ouder.
fn zonder_werkers(luistert: Vec<(u32, u16)>, ouders: &HashMap<u32, u32>) -> Vec<(u32, u16)> {
    let alle: HashSet<(u32, u16)> = luistert.iter().copied().collect();
    luistert.into_iter().filter(|(pid, nummer)| !boven(*pid, ouders).skip(1).any(|p| alle.contains(&(p, *nummer)))).collect()
}

/// Leest wat er draait, met de `terminals` van Jera.
pub fn lees(terminals: &[Terminal]) -> Stand {
    let ouders = ouders();
    let mut stam = HashMap::new();
    let mut sessiemappen = HashMap::new();
    let mut sessies: HashMap<String, (u32, String)> = claude::sessies()
        .into_iter()
        .filter_map(|json| {
            let pid = json["pid"].as_u64()? as u32;
            let ouder = *ouders.get(&pid)?;
            let id = json["sessionId"].as_str()?.to_string();
            stam.insert(pid, id.clone());
            if let Some(cwd) = json["cwd"].as_str() {
                sessiemappen.insert(id.clone(), PathBuf::from(cwd));
            }
            Some((id, (ouder, json["name"].as_str().unwrap_or_default().to_string())))
        })
        .collect();
    let claude_pids: HashSet<u32> = stam.keys().copied().collect();
    for terminal in terminals {
        stam.insert(terminal.shell, terminal.kenmerk.clone());
        for id in std::iter::once(&terminal.kenmerk).chain(&terminal.gesprek) {
            sessies.insert(id.clone(), (terminal.shell, String::new()));
            sessiemappen.insert(id.clone(), terminal.map.clone());
        }
    }

    let browsers: Vec<(String, u32)> = std::fs::read_dir(browsermap())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|bestand| {
            let pad = bestand.path();
            if pad.extension()? != "pid" {
                return None;
            }
            let pid: u32 = std::fs::read_to_string(&pad).ok()?.trim().parse().ok()?;
            let naam = pad.file_stem()?.to_string_lossy().into_owned();
            ouders.contains_key(&pid).then_some((naam, pid))
        })
        .collect();
    let browser_pids: HashSet<u32> = browsers.iter().map(|(_, pid)| *pid).collect();

    // De poorten van Claude Code zelf en van agent-browser en zijn Chrome horen er niet bij.
    let luistert: Vec<(u32, u16)> = luisteraars()
        .into_iter()
        .filter(|(pid, _)| !claude_pids.contains(pid))
        .filter(|(pid, _)| !boven(*pid, &ouders).any(|p| browser_pids.contains(&p)))
        .collect();

    let mut rij: Vec<u32> = luistert.iter().map(|(pid, _)| *pid).chain(browser_pids.iter().copied()).collect();
    rij.extend(rij.clone().iter().flat_map(|pid| boven(*pid, &ouders).skip(1)));
    rij.sort();
    rij.dedup();
    let omgeving = omgevingen(&rij);
    let commandos = commandos(&rij);
    let van = |pid: u32| herkomst(pid, &ouders, &stam, &omgeving, &commandos, &sessies);

    let luistert: Vec<(u32, u16)> =
        luistert.into_iter().filter(|(pid, _)| !commandos.get(pid).is_some_and(|c| is_programma(c))).collect();
    let luistert = zonder_werkers(luistert, &ouders);

    // De poorten van macOS zelf (AirPlay in ControlCenter, rapportd) en van een app (Raycast
    // Backend, met Raycast als ouder) horen er ook niet bij, tenzij een sessie ze startte. Niet op
    // `.app/` zoeken: Python draait zelf vanuit `Python.framework/…/Python.app`.
    let apps = crate::thuis().join("Applications/");
    let mac = ["/Applications/", "/System/", "/usr/libexec/", "/usr/sbin/", &apps.to_string_lossy()].map(String::from);
    let draait_uit = |pid: u32, mappen: &[String]| {
        boven(pid, &ouders).take(2).any(|p| commandos.get(&p).is_some_and(|c| mappen.iter().any(|m| c.starts_with(m.as_str()))))
    };
    // Behalve de poorten van Docker-containers: die opent Docker Desktop zelf.
    let docker = match luistert.iter().any(|(pid, _)| draait_uit(*pid, &[DOCKER_APP.to_string()])) {
        true => docker(),
        false => HashMap::new(),
    };
    let luistert: Vec<(u32, u16)> =
        luistert.into_iter().filter(|(pid, nummer)| docker.contains_key(nummer) || van(*pid).is_some() || !draait_uit(*pid, &mac)).collect();

    let pids: Vec<u32> = luistert.iter().map(|(pid, _)| *pid).collect();
    let mappen = mappen(&pids);
    let mut poorten: Vec<Poort> = luistert
        .into_iter()
        .map(|(pid, nummer)| match docker.get(&nummer) {
            // Een container heet naar zichzelf en hoort bij de map van docker compose.
            Some((naam, map)) => Poort { nummer, pid, commando: naam.clone(), map: map.clone(), sessie: None },
            None => Poort {
                nummer,
                pid,
                commando: commandos.get(&pid).map(|c| kort(c)).unwrap_or_default(),
                map: mappen.get(&pid).cloned().unwrap_or_default(),
                sessie: van(pid),
            },
        })
        .collect();
    poorten.sort_by_key(|p| p.nummer);
    let mut browsers: Vec<Browser> =
        browsers.into_iter().map(|(naam, pid)| Browser { naam, pid, sessie: van(pid) }).collect();
    browsers.sort_by(|a, b| a.naam.cmp(&b.naam));

    // De map van een sessie die niet meer draait, staat in haar kenmerk of haar gesprek.
    let mut gelezen = MAPPEN.lock().unwrap();
    let wezen = poorten.iter().map(|p| &p.sessie).chain(browsers.iter().map(|b| &b.sessie)).flatten();
    for id in wezen.filter(|id| !sessiemappen.contains_key(*id)).cloned().collect::<Vec<_>>() {
        let map = match gelezen.iter().find(|(i, _)| *i == id) {
            Some((_, map)) => map.clone(),
            None => {
                let map = map_in(&id).or_else(|| claude::map_van(&id));
                gelezen.push((id.clone(), map.clone()));
                map
            }
        };
        if let Some(map) = map {
            sessiemappen.insert(id, map);
        }
    }
    Stand { poorten, browsers, sessies, mappen: sessiemappen }
}

/// Docker Desktop. De poorten van containers opent `com.docker.backend` daarin.
const DOCKER_APP: &str = "/Applications/Docker.app/";

/// De poorten van de containers die draaien: poort naar de naam van de container en de map
/// waaruit docker compose hem startte. Een container zonder compose heeft geen map.
fn docker() -> HashMap<u16, (String, PathBuf)> {
    let opmaak = "{{.Names}}\t{{.Label \"com.docker.compose.project.working_dir\"}}\t{{.Ports}}";
    let docker = format!("{DOCKER_APP}Contents/Resources/bin/docker");
    let mut uit = HashMap::new();
    for regel in uitvoer(&docker, &["ps", "--format", opmaak]).lines() {
        let mut delen = regel.split('\t');
        let (Some(naam), Some(map), Some(poorten)) = (delen.next(), delen.next(), delen.next()) else { continue };
        // Zoals `0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp`.
        for deel in poorten.split(", ") {
            let nummer = deel.split_once("->").and_then(|(buiten, _)| buiten.rsplit(':').next()?.parse().ok());
            if let Some(nummer) = nummer {
                uit.insert(nummer, (naam.to_string(), PathBuf::from(map)));
            }
        }
    }
    uit
}

/// `pid` en zijn ouders, tot launchd.
fn boven(pid: u32, ouders: &HashMap<u32, u32>) -> impl Iterator<Item = u32> + '_ {
    std::iter::successors(Some(pid), |p| ouders.get(p).copied().filter(|o| *o > 1)).take(32)
}

/// Pid naar het pid van de ouder, voor alle processen.
fn ouders() -> HashMap<u32, u32> {
    uitvoer("ps", &["-A", "-o", "pid=,ppid="])
        .lines()
        .filter_map(|regel| {
            let mut delen = regel.split_whitespace().map(|d| d.parse().ok());
            Some((delen.next()??, delen.next()??))
        })
        .collect()
}

/// De poorten waarop iets luistert, met het pid. IPv4 en IPv6 tellen één keer.
fn luisteraars() -> Vec<(u32, u16)> {
    let mut uit = Vec::new();
    let mut pid = 0;
    for regel in uitvoer("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"]).lines() {
        if let Some(p) = regel.strip_prefix('p') {
            pid = p.parse().unwrap_or(0);
        } else if let Some(adres) = regel.strip_prefix('n') {
            if let Some(nummer) = adres.rsplit(':').next().and_then(|n| n.parse().ok()) {
                uit.push((pid, nummer));
            }
        }
    }
    uit.sort();
    uit.dedup();
    uit
}

/// Wat er van een sessie in de omgeving van deze processen staat.
fn omgevingen(pids: &[u32]) -> HashMap<u32, Omgeving> {
    if pids.is_empty() {
        return HashMap::new();
    }
    uitvoer("ps", &["-E", "-ww", "-o", "pid=,command=", "-p", &lijst(pids)])
        .lines()
        .filter_map(|regel| {
            let pid = regel.split_whitespace().next()?.parse().ok()?;
            Some((pid, Omgeving::uit(regel)?))
        })
        .collect()
}

fn commandos(pids: &[u32]) -> HashMap<u32, String> {
    if pids.is_empty() {
        return HashMap::new();
    }
    uitvoer("ps", &["-ww", "-o", "pid=,command=", "-p", &lijst(pids)])
        .lines()
        .filter_map(|regel| {
            let (pid, commando) = regel.trim_start().split_once(' ')?;
            Some((pid.parse().ok()?, commando.trim().to_string()))
        })
        .collect()
}

/// Het commando zonder de tolk ervoor en zonder paden: `node …/.bin/next dev` wordt `next dev`.
pub fn kort(commando: &str) -> String {
    const TOLKEN: [&str; 8] = ["node", "python", "python3", "Python", "bun", "deno", "ruby", "uv"];
    let mut delen: Vec<&str> = commando.split_whitespace().collect();
    let tolk = |d: &str| {
        let naam = Path::new(d).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        TOLKEN.iter().any(|t| naam == *t || naam.starts_with(&format!("{t}3.")) || naam.starts_with(&format!("{t}@")))
    };
    if delen.len() > 1 && tolk(delen[0]) {
        delen.remove(0);
        if delen.first() == Some(&"-m") || delen.first() == Some(&"run") {
            delen.remove(0);
        }
    }
    delen
        .iter()
        .enumerate()
        .map(|(i, d)| match i {
            0 => Path::new(d).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| d.to_string()),
            _ => d.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn mappen(pids: &[u32]) -> HashMap<u32, PathBuf> {
    if pids.is_empty() {
        return HashMap::new();
    }
    let mut uit = HashMap::new();
    let mut pid = 0;
    for regel in uitvoer("lsof", &["-a", "-d", "cwd", "-Fpn", "-p", &lijst(pids)]).lines() {
        if let Some(p) = regel.strip_prefix('p') {
            pid = p.parse().unwrap_or(0);
        } else if let Some(map) = regel.strip_prefix('n') {
            uit.insert(pid, PathBuf::from(map));
        }
    }
    uit
}

fn lijst(pids: &[u32]) -> String {
    pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

fn uitvoer(programma: &str, args: &[&str]) -> String {
    Command::new(programma)
        .args(args)
        .output()
        .map(|uit| String::from_utf8_lossy(&uit.stdout).into_owned())
        .unwrap_or_default()
}

/// Stopt het proces.
pub fn stop(pid: u32) {
    let _ = Command::new("kill").args(["-TERM", &pid.to_string()]).status();
}

/// Opent de poort in de standaardbrowser.
pub fn open(nummer: u16) {
    let _ = Command::new("open").arg(format!("http://localhost:{nummer}")).status();
}

/// `agent-browser`, ook als Jera buiten de shell start en Homebrew niet in het PATH staat.
fn agent_browser() -> Command {
    let pad = ["/opt/homebrew/bin/agent-browser", "/usr/local/bin/agent-browser"]
        .into_iter()
        .find(|p| Path::new(p).exists())
        .unwrap_or("agent-browser");
    Command::new(pad)
}

/// Sluit de agent-browser met deze naam.
pub fn sluit(naam: &str) {
    let _ = agent_browser().args(["--session", naam, "close"]).output();
}

/// Zo breed wordt een plaatje hoogstens bewaard, in pixels.
const B_PLAATJE: u32 = 720;

/// Een plaatje van wat de agent-browser `naam` nu toont, in BGRA zoals GPUI het wil.
pub fn plaatje(naam: &str) -> Option<image::RgbaImage> {
    let pad = std::env::temp_dir().join(format!("jera-plaatje-{naam}.png"));
    let uit = agent_browser().args(["--session", naam, "screenshot"]).arg(&pad).output().ok()?;
    let bytes = uit.status.success().then(|| std::fs::read(&pad).ok()).flatten();
    let _ = std::fs::remove_file(&pad);
    let beeld = image::load_from_memory_with_format(&bytes?, image::ImageFormat::Png).ok()?;
    let beeld = match beeld.width() > B_PLAATJE {
        true => beeld.resize(B_PLAATJE, u32::MAX, image::imageops::FilterType::Triangle),
        false => beeld,
    };
    let mut data = beeld.into_rgba8();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commando_kort() {
        assert_eq!(kort("/opt/homebrew/bin/node /x/node_modules/.bin/next dev"), "next dev");
        assert_eq!(kort("/usr/bin/python3 -m uvicorn app:main"), "uvicorn app:main");
        assert_eq!(kort("python3.13 -m http.server 8798"), "http.server 8798");
        assert_eq!(kort("/opt/homebrew/opt/postgresql@16/bin/postgres -D /var"), "postgres -D /var");
        assert_eq!(kort("next-server (v15)"), "next-server (v15)");
    }

    /// Een andere Jera die draait, en een die gestopt is.
    const ANDERE: u32 = 70;
    const WEG: u32 = 71;

    /// Twee terminals in dezelfde map: 100 met Codex (101), 200 met Claude Code (201). Jera is 50.
    struct Proef {
        ouders: HashMap<u32, u32>,
        stam: HashMap<u32, String>,
        sessies: HashMap<String, (u32, String)>,
        omgeving: HashMap<u32, Omgeving>,
        commandos: HashMap<u32, String>,
    }

    fn proef() -> Proef {
        let sessie = |id: &str, shell| (id.to_string(), (shell, String::new()));
        Proef {
            ouders: HashMap::from([(50, 1), (ANDERE, 1), (100, 50), (101, 100), (200, 50), (201, 200)]),
            stam: HashMap::from([(100, "k1".into()), (200, "k2".into()), (201, "claude-2".into())]),
            sessies: HashMap::from([sessie("k1", 100), sessie("codex-1", 100), sessie("k2", 200), sessie("claude-2", 200)]),
            omgeving: HashMap::new(),
            commandos: HashMap::from([(50, "/Applications/Jera.app/Contents/MacOS/Jera".into())]),
        }
    }

    impl Proef {
        /// Een proces met deze ouder en deze variabelen.
        fn met(mut self, pid: u32, ouder: u32, variabelen: &str) -> Self {
            self.ouders.insert(pid, ouder);
            if let Some(omgeving) = Omgeving::uit(&format!("{pid} node server.js PATH=/bin {variabelen} HOME=/x")) {
                self.omgeving.insert(pid, omgeving);
            }
            self
        }

        fn van(&self, pid: u32) -> Option<String> {
            herkomst(pid, &self.ouders, &self.stam, &self.omgeving, &self.commandos, &self.sessies)
        }
    }

    #[test]
    fn losgekomen_proces_houdt_zijn_sessie() {
        for gesprek in ["CODEX_SESSION_ID=x", "OPENCODE_SESSION_ID=x", "ANTIGRAVITY_CONVERSATION_ID=x", "CLAUDE_CODE_SESSION_ID=x", ""] {
            assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE=k1 {gesprek}")).van(300).as_deref(), Some("k1"), "{gesprek}");
        }
    }

    #[test]
    fn twee_sessies_in_dezelfde_map() {
        let p = proef().met(300, 1, "JERA_SESSIE=k1").met(301, 1, "JERA_SESSIE=k2 CLAUDE_CODE_SESSION_ID=claude-2");
        assert_eq!((p.van(300).as_deref(), p.van(301).as_deref()), (Some("k1"), Some("k2")));
    }

    #[test]
    fn gewiste_omgeving_telt_de_ouder() {
        // next-server onder next dev, dat losgekomen is.
        let p = proef().met(300, 1, "JERA_SESSIE=k1").met(301, 300, "");
        assert_eq!(p.van(301).as_deref(), Some("k1"));
        // Niets in de keten heeft een omgeving, tot de shell of Claude Code.
        assert_eq!(proef().met(300, 101, "").van(300).as_deref(), Some("k1"));
        assert_eq!(proef().met(300, 201, "").van(300).as_deref(), Some("claude-2"));
        // Losgekomen en gewist: niet te weten.
        assert_eq!(proef().met(300, 1, "").van(300), None);
    }

    #[test]
    fn na_een_herstart_van_jera() {
        // Het gesprek gaat verder in een nieuwe terminal.
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={WEG}-0:/x CLAUDE_CODE_SESSION_ID=claude-2")).van(300).as_deref(), Some("claude-2"));
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={WEG}-0:/x CODEX_SESSION_ID=codex-1")).van(300).as_deref(), Some("codex-1"));
        // Niet verder: een gestopte sessie.
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={WEG}-0:/x")).van(300), Some(format!("{WEG}-0:/x")));
        assert_eq!(proef().met(300, 1, "CLAUDE_CODE_SESSION_ID=oud").van(300).as_deref(), Some("oud"));
    }

    #[test]
    fn van_buiten_deze_jera_is_niet_gestopt() {
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={ANDERE}-0:/x CLAUDE_CODE_SESSION_ID=oud")).van(300), None);
        assert_eq!(proef().met(300, 1, "CODEX_SESSION_ID=elders").van(300), None);
    }

    #[test]
    fn app_is_geen_server_van_een_sessie_python_wel() {
        let mut p = proef().met(300, 1, "JERA_SESSIE=k1");
        p.commandos.insert(300, "/Applications/Raycast.app/Contents/MacOS/Raycast".into());
        assert_eq!(p.van(300), None);
        p.commandos.insert(300, "/opt/homebrew/Cellar/python@3.15/3.15.3/Frameworks/Python.framework/Versions/3.15/Resources/Python.app/Contents/MacOS/Python -m http.server".into());
        assert_eq!(p.van(300).as_deref(), Some("k1"));
    }

    #[test]
    fn server_van_het_programma_zelf() {
        for eigen in [
            "/Users/x/.local/bin/gebo serve --stdio --port 0",
            "/opt/homebrew/lib/node_modules/@openai/codex/vendor/aarch64-apple-darwin/bin/codex --no-daemon",
            "/opt/homebrew/Caskroom/antigravity-cli/1.6.1,58/antigravity --settings {}",
            "/Users/x/.cache/opencode/bin/opencode-pty/0.6.1/opencode-pty daemon",
        ] {
            assert!(is_programma(eigen), "{eigen}");
        }
        assert!(!is_programma("node /x/gebo/node_modules/.bin/vite"));
    }

    #[test]
    fn werkers_op_dezelfde_poort_tellen_een_keer() {
        let ouders = HashMap::from([(10, 1), (11, 10), (12, 11), (20, 1)]);
        let luistert = vec![(10, 8000), (11, 8000), (12, 8000), (12, 9000), (20, 8000)];
        assert_eq!(zonder_werkers(luistert, &ouders), [(10, 8000), (12, 9000), (20, 8000)]);
    }

    #[test]
    fn kenmerk_met_de_map() {
        let map = Path::new("/Users/x/100% mijn%20map");
        let (een, twee) = (kenmerk(map), kenmerk(map));
        assert_ne!(een, twee);
        assert!(!een.contains(' '));
        assert_eq!(map_in(&een).as_deref(), Some(map));
        assert_eq!(map_in("ses_1"), None);
    }

    /// Echt: een server die loskomt van de shell die hem startte.
    #[test]
    fn losgekomen_server_echt() {
        let map = std::env::temp_dir();
        let terminal = |shell| Terminal { kenmerk: kenmerk(&map), soort: Soort::Codex, shell, map: map.clone(), gesprek: None };
        // Geen echte shells: het kenmerk in de omgeving moet het doen.
        let terminals = [terminal(u32::MAX - 1), terminal(u32::MAX)];
        let server = "import socket,time\ns=socket.create_server(('127.0.0.1',0))\nprint(s.getsockname()[1],flush=True)\ntime.sleep(20)";
        let mut shell = Command::new("/bin/zsh")
            .args(["-fc", "/usr/bin/python3 -c \"$SERVER\" & echo $!"])
            .env("SERVER", server)
            .env(VARIABELE, &terminals[1].kenmerk)
            .env_remove(GESPREKKEN[0])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut regels = std::io::BufRead::lines(std::io::BufReader::new(shell.stdout.take().unwrap()));
        let mut getal = || regels.next().unwrap().unwrap().parse::<u32>().unwrap();
        let (pid, nummer) = (getal(), getal() as u16);
        shell.wait().unwrap();

        let sessie = |stand: &Stand| stand.poorten.iter().find(|p| p.nummer == nummer).map(|p| p.sessie.clone());
        let nu = lees(&terminals);
        let daarna = lees(&terminals[..1]);
        stop(pid);
        assert_eq!(sessie(&nu), Some(Some(terminals[1].kenmerk.clone())));
        assert_eq!(nu.van_shell(u32::MAX).0, HashSet::from([pid]));
        assert!(nu.van_shell(u32::MAX - 1).0.is_empty());
        // De terminal is dicht: de server hoort bij een gestopte sessie van dit project.
        let id = sessie(&daarna).unwrap();
        assert!(daarna.wees(&id) && daarna.van_project(id.as_deref(), &map));
    }
}
