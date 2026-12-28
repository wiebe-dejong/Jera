use std::{
    collections::{HashMap, HashSet},
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use crate::claude;
use crate::logboek;
use crate::opslag::slot;
use crate::venster::Soort;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Proces {
    pub pid: u32,
    begin: (u64, u64),
}

impl Proces {
    fn van(pid: u32) -> Option<Self> {
        let info: libc::proc_bsdinfo = pidinfo(pid, libc::PROC_PIDTBSDINFO)?;
        Some(Self { pid, begin: (info.pbi_start_tvsec, info.pbi_start_tvusec) })
    }

    pub fn leeft(self) -> bool {
        Self::van(self.pid) == Some(self)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Poort {
    pub nummer: u16,
    pub proces: Proces,
    pub commando: String,
    pub map: PathBuf,
    pub sessie: Option<String>,
    pub container: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Browser {
    pub naam: String,
    pub proces: Proces,
    pub sessie: Option<String>,
}

pub struct Terminal {
    pub kenmerk: String,
    pub soort: Soort,
    pub shell: u32,
    pub map: PathBuf,
    pub gesprek: Option<String>,
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Stand {
    pub poorten: Vec<Poort>,
    pub browsers: Vec<Browser>,
    pub sessies: HashMap<String, (u32, String)>,
    pub mappen: HashMap<String, PathBuf>,
}

impl Stand {
    pub fn wees(&self, sessie: &Option<String>) -> bool {
        sessie.as_ref().is_some_and(|id| !self.sessies.contains_key(id))
    }

    pub fn van_shell(&self, shell: u32) -> (HashSet<Proces>, Vec<Browser>) {
        let hoort = |sessie: &Option<String>| {
            sessie.as_ref().and_then(|id| self.sessies.get(id)).is_some_and(|(s, _)| *s == shell)
        };
        (
            self.poorten.iter().filter(|p| hoort(&p.sessie)).map(|p| p.proces).collect(),
            self.browsers.iter().filter(|b| hoort(&b.sessie)).cloned().collect(),
        )
    }

    pub fn van_project(&self, sessie: Option<&str>, root: &Path) -> bool {
        sessie.and_then(|id| self.mappen.get(id)).is_some_and(|map| map.starts_with(root))
    }

    pub fn poorten_van<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a Poort> {
        self.poorten.iter().filter(move |p| self.van_project(p.sessie.as_deref(), root) || p.map.starts_with(root))
    }

    pub fn browsers_van<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a Browser> {
        self.browsers.iter().filter(move |b| self.van_project(b.sessie.as_deref(), root))
    }
}

static MAPPEN: Mutex<Vec<(String, Option<PathBuf>)>> = Mutex::new(Vec::new());

fn browsermap() -> PathBuf {
    crate::thuis().join(".agent-browser")
}

pub const VARIABELE: &str = "JERA_SESSIE";

pub fn kenmerk(map: &Path) -> String {
    static VOLGENDE: AtomicU32 = AtomicU32::new(0);
    let map = map.to_string_lossy().replace('%', "%25").replace(' ', "%20");
    format!("{}-{}:{map}", std::process::id(), VOLGENDE.fetch_add(1, Ordering::Relaxed))
}

fn map_in(kenmerk: &str) -> Option<PathBuf> {
    let (_, map) = kenmerk.split_once(':')?;
    Some(PathBuf::from(map.replace("%20", " ").replace("%25", "%")))
}

const GESPREKKEN: [&str; 4] =
    ["CLAUDE_CODE_SESSION_ID", "CODEX_SESSION_ID", "OPENCODE_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID"];

#[derive(Clone, PartialEq, Default, Debug)]
struct Omgeving {
    kenmerk: Option<String>,
    gesprekken: [Option<String>; 4],
}

impl Omgeving {
    fn uit<'a>(variabelen: impl Iterator<Item = &'a str> + Clone) -> Option<Self> {
        let waarde = |naam: &str| {
            let waarde = variabelen.clone().find_map(|v| v.strip_prefix(naam)?.strip_prefix('='))?;
            (!waarde.is_empty()).then(|| waarde.to_string())
        };
        let uit = Self { kenmerk: waarde(VARIABELE), gesprekken: GESPREKKEN.map(waarde) };
        (uit != Self::default()).then_some(uit)
    }

    fn sessie(&self, sessies: &HashMap<String, (u32, String)>, ouders: &HashMap<u32, u32>) -> Option<String> {
        let ids = self.kenmerk.iter().chain(self.gesprekken.iter().flatten());
        if let Some(id) = ids.into_iter().find(|id| sessies.contains_key(*id)) {
            return Some(id.clone());
        }
        let jera = self.kenmerk.as_ref().and_then(|k| k.split_once('-')?.0.parse::<u32>().ok());
        if jera.is_some_and(|pid| pid != std::process::id() && ouders.contains_key(&pid)) {
            return None;
        }
        self.gesprekken[0].clone().or_else(|| self.kenmerk.clone())
    }
}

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

fn is_app(commando: &str) -> bool {
    commando.contains(".app/Contents/") && !commando.contains("/Python.app/Contents/")
}

fn is_programma(commando: &str) -> bool {
    const PROGRAMMAS: [&str; 7] = ["claude", "codex", "gebo", "opencode", "opencode.exe", "opencode-pty", "antigravity"];
    let naam = commando.split_whitespace().next().and_then(|c| c.rsplit('/').next());
    naam.is_some_and(|naam| PROGRAMMAS.contains(&naam))
}

fn zonder_werkers(luistert: Vec<(u32, u16)>, ouders: &HashMap<u32, u32>) -> Vec<(u32, u16)> {
    let alle: HashSet<(u32, u16)> = luistert.iter().copied().collect();
    luistert.into_iter().filter(|(pid, nummer)| !boven(*pid, ouders).skip(1).any(|p| alle.contains(&(p, *nummer)))).collect()
}

pub fn lees(terminals: &[Terminal]) -> Stand {
    let processen = processen();
    let ouders: HashMap<u32, u32> = processen.iter().map(|p| (p.pid, p.ouder)).collect();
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

    let browsers: Vec<(String, Proces)> = std::fs::read_dir(browsermap())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|bestand| {
            let pad = bestand.path();
            if pad.extension()? != "pid" {
                return None;
            }
            let pid: u32 = std::fs::read_to_string(&pad).ok()?.trim().parse().ok()?;
            let proces = Proces::van(pid).filter(|_| argumenten(pid).is_some_and(|a| a.commando.contains("agent-browser")))?;
            Some((pad.file_stem()?.to_string_lossy().into_owned(), proces))
        })
        .collect();
    let browser_pids: HashSet<u32> = browsers.iter().map(|(_, proces)| proces.pid).collect();

    let luistert: Vec<(u32, u16)> = luisteraars(&processen)
        .into_iter()
        .filter(|(pid, _)| !claude_pids.contains(pid))
        .filter(|(pid, _)| !boven(*pid, &ouders).any(|p| browser_pids.contains(&p)))
        .collect();

    let mut rij: Vec<u32> = luistert.iter().map(|(pid, _)| *pid).chain(browser_pids.iter().copied()).collect();
    rij.extend(rij.clone().iter().flat_map(|pid| boven(*pid, &ouders).skip(1)));
    rij.sort();
    rij.dedup();
    let (mut omgeving, mut commandos) = (HashMap::new(), HashMap::new());
    for pid in rij {
        let Some(argumenten) = argumenten(pid) else { continue };
        commandos.insert(pid, argumenten.commando);
        if let Some(uit) = argumenten.omgeving {
            omgeving.insert(pid, uit);
        }
    }
    let van = |pid: u32| herkomst(pid, &ouders, &stam, &omgeving, &commandos, &sessies);

    let luistert: Vec<(u32, u16)> =
        luistert.into_iter().filter(|(pid, _)| !commandos.get(pid).is_some_and(|c| is_programma(c))).collect();
    let luistert = zonder_werkers(luistert, &ouders);

    let apps = crate::thuis().join("Applications/");
    let mac = ["/Applications/", "/System/", "/usr/libexec/", "/usr/sbin/", &apps.to_string_lossy()].map(String::from);
    let draait_uit = |pid: u32, mappen: &[String]| {
        boven(pid, &ouders).take(2).any(|p| commandos.get(&p).is_some_and(|c| mappen.iter().any(|m| c.starts_with(m.as_str()))))
    };
    let van_docker: Vec<(u32, u16)> = luistert.iter().copied().filter(|(pid, _)| draait_uit(*pid, &[DOCKER_APP.to_string()])).collect();
    let docker = containers(van_docker);
    let luistert: Vec<(u32, u16)> =
        luistert.into_iter().filter(|(pid, nummer)| docker.contains_key(nummer) || van(*pid).is_some() || !draait_uit(*pid, &mac)).collect();

    let mut poorten: Vec<Poort> = luistert
        .into_iter()
        .filter_map(|(pid, nummer)| {
            let proces = Proces::van(pid)?;
            Some(match docker.get(&nummer) {
                Some((naam, map)) => {
                    Poort { nummer, proces, commando: naam.clone(), map: map.clone(), sessie: None, container: Some(naam.clone()) }
                }
                None => Poort {
                    nummer,
                    proces,
                    commando: commandos.get(&pid).map(|c| kort(c)).unwrap_or_default(),
                    map: werkmap(pid).unwrap_or_default(),
                    sessie: van(pid),
                    container: None,
                },
            })
        })
        .collect();
    poorten.sort_by_key(|p| p.nummer);
    let mut browsers: Vec<Browser> =
        browsers.into_iter().map(|(naam, proces)| Browser { naam, proces, sessie: van(proces.pid) }).collect();
    browsers.sort_by(|a, b| a.naam.cmp(&b.naam));

    let mut gelezen = slot(&MAPPEN);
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

const DOCKER_APP: &str = "/Applications/Docker.app/";

fn docker_programma() -> Command {
    Command::new(format!("{DOCKER_APP}Contents/Resources/bin/docker"))
}

type Containers = HashMap<u16, (String, PathBuf)>;

struct Docker {
    poorten: Vec<(u32, u16)>,
    gevraagd: Instant,
    bezig: bool,
    containers: Containers,
}

static DOCKER: Mutex<Option<Docker>> = Mutex::new(None);

const DOCKER_ELKE: Duration = Duration::from_secs(60);
const DOCKER_WACHT: Duration = Duration::from_secs(10);

fn containers(poorten: Vec<(u32, u16)>) -> Containers {
    if poorten.is_empty() {
        return Containers::new();
    }
    let mut stand = slot(&DOCKER);
    let nodig = match &*stand {
        Some(docker) => !docker.bezig && (docker.poorten != poorten || docker.gevraagd.elapsed() > DOCKER_ELKE),
        None => true,
    };
    let containers = stand.as_ref().map(|docker| docker.containers.clone()).unwrap_or_default();
    if nodig {
        *stand = Some(Docker { poorten, gevraagd: Instant::now(), bezig: true, containers: containers.clone() });
        std::thread::spawn(|| {
            let nieuw = docker();
            if let Some(docker) = &mut *slot(&DOCKER) {
                docker.containers = nieuw;
                docker.bezig = false;
            }
        });
    }
    containers
}

fn docker() -> Containers {
    let opmaak = "{{.Names}}\t{{.Label \"com.docker.compose.project.working_dir\"}}\t{{.Ports}}";
    let mut commando = docker_programma();
    commando.args(["ps", "--format", opmaak]);
    let mut uit = Containers::new();
    let regels = uitvoer(commando, DOCKER_WACHT).unwrap_or_default();
    for regel in regels.lines() {
        let mut delen = regel.split('\t');
        let (Some(naam), Some(map), Some(poorten)) = (delen.next(), delen.next(), delen.next()) else { continue };
        for deel in poorten.split(", ") {
            let nummer = deel.split_once("->").and_then(|(buiten, _)| buiten.rsplit(':').next()?.parse().ok());
            if let Some(nummer) = nummer {
                uit.insert(nummer, (naam.to_string(), PathBuf::from(map)));
            }
        }
    }
    uit
}

fn boven(pid: u32, ouders: &HashMap<u32, u32>) -> impl Iterator<Item = u32> + '_ {
    std::iter::successors(Some(pid), |p| ouders.get(p).copied().filter(|o| *o > 1)).take(32)
}

fn pidinfo<T: Copy>(pid: u32, soort: i32) -> Option<T> {
    let mut uit = std::mem::MaybeUninit::<T>::zeroed();
    let maat = size_of::<T>() as i32;
    let gelezen = unsafe { libc::proc_pidinfo(pid as i32, soort, 0, uit.as_mut_ptr().cast(), maat) };
    (gelezen == maat).then(|| unsafe { uit.assume_init() })
}

#[derive(Clone, Copy)]
#[repr(C)]
struct KortInfo {
    pid: u32,
    ouder: u32,
    _groep: u32,
    status: u32,
    _naam: [u8; 16],
    _vlaggen: u32,
    uid: u32,
    _rest: [u32; 6],
}

const PROC_PIDT_SHORTBSDINFO: i32 = 13;
const SZOMB: u32 = 5;

fn processen() -> Vec<KortInfo> {
    let mut pids = vec![0i32; unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize + 64];
    let aantal = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size_of_val(&pids[..]) as i32) };
    pids.truncate(aantal.max(0) as usize);
    pids.into_iter().filter_map(|pid| pidinfo::<KortInfo>(pid as u32, PROC_PIDT_SHORTBSDINFO)).filter(|p| p.status != SZOMB).collect()
}

const SOCKET_FDINFO: usize = 792;
const SOCKET_SOORT: usize = 256;
const SOCKET_POORT: usize = 268;
const SOCKET_STAND: usize = 344;
const PROC_PIDFDSOCKETINFO: i32 = 3;
const PROX_FDTYPE_SOCKET: u32 = 2;
const SOCKINFO_TCP: i32 = 2;
const TSI_S_LISTEN: i32 = 1;

fn luisteraars(processen: &[KortInfo]) -> Vec<(u32, u16)> {
    let ik = unsafe { libc::getuid() };
    let mut uit = Vec::new();
    let mut fds: Vec<libc::proc_fdinfo> = Vec::new();
    for pid in processen.iter().filter(|p| p.uid == ik).map(|p| p.pid) {
        let maat = size_of::<libc::proc_fdinfo>();
        let nodig = unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0) };
        fds.resize(nodig.max(0) as usize / maat, libc::proc_fdinfo { proc_fd: 0, proc_fdtype: 0 });
        let gelezen =
            unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), size_of_val(&fds[..]) as i32) };
        for fd in fds.iter().take(gelezen.max(0) as usize / maat).filter(|fd| fd.proc_fdtype == PROX_FDTYPE_SOCKET) {
            uit.extend(luistert(pid, fd.proc_fd).map(|nummer| (pid, nummer)));
        }
    }
    uit.sort();
    uit.dedup();
    uit
}

fn luistert(pid: u32, fd: i32) -> Option<u16> {
    let mut info = [0u8; SOCKET_FDINFO];
    let gelezen = unsafe { libc::proc_pidfdinfo(pid as i32, fd, PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), SOCKET_FDINFO as i32) };
    let getal = |plek: usize| i32::from_ne_bytes([info[plek], info[plek + 1], info[plek + 2], info[plek + 3]]);
    let ja = gelezen == SOCKET_FDINFO as i32 && getal(SOCKET_SOORT) == SOCKINFO_TCP && getal(SOCKET_STAND) == TSI_S_LISTEN;
    ja.then(|| u16::from_be_bytes([info[SOCKET_POORT], info[SOCKET_POORT + 1]]))
}

struct Argumenten {
    commando: String,
    omgeving: Option<Omgeving>,
}

fn argumenten(pid: u32) -> Option<Argumenten> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as i32];
    let mut maat = 0;
    let mut vraag = |buffer: *mut libc::c_void, maat: &mut usize| unsafe {
        libc::sysctl(mib.as_mut_ptr(), mib.len() as u32, buffer, maat, std::ptr::null_mut(), 0) == 0
    };
    if !vraag(std::ptr::null_mut(), &mut maat) {
        return None;
    }
    let mut buffer = vec![0u8; maat];
    if !vraag(buffer.as_mut_ptr().cast(), &mut maat) {
        return None;
    }
    buffer.truncate(maat);
    ontleed(&buffer)
}

fn ontleed(buffer: &[u8]) -> Option<Argumenten> {
    let (aantal, rest) = buffer.split_first_chunk::<4>()?;
    let aantal = i32::from_ne_bytes(*aantal).max(0) as usize;
    let rest = &rest[rest.iter().position(|b| *b == 0)?..];
    let rest = &rest[rest.iter().position(|b| *b != 0).unwrap_or(rest.len())..];
    let delen: Vec<_> = rest.split(|b| *b == 0).map(String::from_utf8_lossy).collect();
    let (argumenten, variabelen) = delen.split_at(aantal.min(delen.len()));
    let commando = argumenten.join(" ").trim().to_string();
    Some(Argumenten { commando, omgeving: Omgeving::uit(variabelen.iter().map(|v| &**v)) })
}

fn werkmap(pid: u32) -> Option<PathBuf> {
    let info: libc::proc_vnodepathinfo = pidinfo(pid, libc::PROC_PIDVNODEPATHINFO)?;
    let pad: Vec<u8> = info.pvi_cdir.vip_path.as_flattened().iter().map(|c| *c as u8).take_while(|b| *b != 0).collect();
    (!pad.is_empty()).then(|| PathBuf::from(String::from_utf8_lossy(&pad).into_owned()))
}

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

fn uitvoer(mut commando: Command, wacht: Duration) -> Option<String> {
    let mut kind = commando.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut pijp = kind.stdout.take()?;
    let (stuur, krijg) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut tekst = Vec::new();
        let _ = pijp.read_to_end(&mut tekst);
        let _ = stuur.send(tekst);
    });
    let begin = Instant::now();
    let gelukt = loop {
        match kind.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if begin.elapsed() < wacht => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = kind.kill();
                let _ = kind.wait();
                return None;
            }
        }
    };
    let tekst = krijg.recv_timeout(Duration::from_secs(1)).ok()?;
    gelukt.then(|| String::from_utf8_lossy(&tekst).into_owned())
}

pub fn stop(proces: Proces, hard: bool) -> io::Result<()> {
    if !proces.leeft() {
        return Ok(());
    }
    let signaal = if hard { libc::SIGKILL } else { libc::SIGTERM };
    match unsafe { libc::kill(proces.pid as i32, signaal) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

pub fn stop_container(naam: &str) -> bool {
    let mut commando = docker_programma();
    commando.args(["stop", naam]);
    uitvoer(commando, Duration::from_secs(30)).is_some()
}

pub fn open(nummer: u16) {
    if let Err(fout) = Command::new("/usr/bin/open").arg(format!("http://localhost:{nummer}")).status() {
        logboek::noteer("poorten", &format!("openen: {fout}"));
    }
}

const BROWSER_WACHT: Duration = Duration::from_secs(15);

fn agent_browser(naam: &str) -> Option<Command> {
    crate::programma::vind("agent-browser")?;
    let mut commando = crate::programma::commando("agent-browser");
    commando.args(["--session", naam]);
    Some(commando)
}

pub fn sluit(browser: &Browser) {
    let gesloten = agent_browser(&browser.naam).and_then(|mut commando| {
        commando.arg("close");
        uitvoer(commando, BROWSER_WACHT)
    });
    if gesloten.is_none() {
        if let Err(fout) = stop(browser.proces, false) {
            logboek::noteer("poorten", &format!("agent-browser sluiten: {fout}"));
        }
    }
}

const B_PLAATJE: u32 = 720;

pub fn plaatje(naam: &str) -> Option<image::RgbaImage> {
    let pad = std::env::temp_dir().join(format!("jera-plaatje-{naam}.png"));
    let mut commando = agent_browser(naam)?;
    commando.arg("screenshot").arg(&pad);
    let bytes = uitvoer(commando, BROWSER_WACHT).and_then(|_| std::fs::read(&pad).ok());
    let _ = std::fs::remove_file(&pad);
    let beeld = image::load_from_memory_with_format(&bytes?, image::ImageFormat::Png).ok()?;
    let beeld = match beeld.width() > B_PLAATJE {
        true => beeld.resize(B_PLAATJE, u32::MAX, image::imageops::FilterType::Triangle),
        false => beeld,
    };
    let mut data = beeld.into_rgba8();
    for pixel in data.as_chunks_mut::<4>().0 {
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

    const ANDERE: u32 = 70;
    const WEG: u32 = 71;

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
        fn met(mut self, pid: u32, ouder: u32, variabelen: &str) -> Self {
            self.ouders.insert(pid, ouder);
            if let Some(omgeving) = Omgeving::uit(format!("PATH=/bin {variabelen} HOME=/x").split(' ')) {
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
        let p = proef().met(300, 1, "JERA_SESSIE=k1").met(301, 300, "");
        assert_eq!(p.van(301).as_deref(), Some("k1"));
        assert_eq!(proef().met(300, 101, "").van(300).as_deref(), Some("k1"));
        assert_eq!(proef().met(300, 201, "").van(300).as_deref(), Some("claude-2"));
        assert_eq!(proef().met(300, 1, "").van(300), None);
    }

    #[test]
    fn na_een_herstart_van_jera() {
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={WEG}-0:/x CLAUDE_CODE_SESSION_ID=claude-2")).van(300).as_deref(), Some("claude-2"));
        assert_eq!(proef().met(300, 1, &format!("JERA_SESSIE={WEG}-0:/x CODEX_SESSION_ID=codex-1")).van(300).as_deref(), Some("codex-1"));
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

    #[test]
    fn losgekomen_server_echt() {
        let map = std::env::temp_dir();
        let terminal = |shell| Terminal { kenmerk: kenmerk(&map), soort: Soort::Codex, shell, map: map.clone(), gesprek: None };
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
        let proces = Proces::van(pid).unwrap();
        stop(Proces { begin: (1, 0), ..proces }, true).unwrap();
        assert!(proces.leeft());
        stop(proces, false).unwrap();
        assert_eq!(sessie(&nu), Some(Some(terminals[1].kenmerk.clone())));
        assert_eq!(nu.poorten.iter().find(|p| p.nummer == nummer).unwrap().map, std::env::current_dir().unwrap());
        assert_eq!(nu.van_shell(u32::MAX).0, HashSet::from([proces]));
        assert!(nu.van_shell(u32::MAX - 1).0.is_empty());
        let id = sessie(&daarna).unwrap();
        assert!(daarna.wees(&id) && daarna.van_project(id.as_deref(), &map));
    }

    #[test]
    fn gelijk_aan_ps_en_lsof() {
        let ik = std::process::id();
        let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let nummer = server.local_addr().unwrap().port();
        assert!(luisteraars(&processen()).contains(&(ik, nummer)));
        let mut lsof = Command::new("/usr/sbin/lsof");
        lsof.args(["-nP", "-a", "-iTCP", "-sTCP:LISTEN", "-Fn", "-p", &ik.to_string()]);
        assert!(uitvoer(lsof, Duration::from_secs(20)).unwrap().contains(&format!(":{nummer}\n")));

        let mut ps = Command::new("/bin/ps");
        ps.args(["-ww", "-o", "ppid=,command=", "-p", &ik.to_string()]);
        let ps = uitvoer(ps, Duration::from_secs(20)).unwrap();
        let (vader, commando) = ps.trim().split_once(' ').unwrap();
        let ouder = |pid| pidinfo::<KortInfo>(pid, PROC_PIDT_SHORTBSDINFO).map(|info| info.ouder);
        assert_eq!(ouder(ik), vader.parse().ok());
        assert_eq!(argumenten(ik).unwrap().commando, commando.trim());
        assert_eq!(ouder(u32::MAX / 2), None);
    }

    #[test]
    fn argumenten_en_variabelen() {
        let buffer = |aantal: i32, rest: &[u8]| [&aantal.to_ne_bytes()[..], rest].concat();
        let uit = ontleed(&buffer(2, b"/bin/node\0\0\0\0node\0a b.js\0PATH=/bin\0JERA_SESSIE=1-0:/x\0")).unwrap();
        assert_eq!(uit.commando, "node a b.js");
        assert_eq!(uit.omgeving.unwrap().kenmerk.as_deref(), Some("1-0:/x"));
        let uit = ontleed(&buffer(3, b"/bin/node\0\0next-server (v15)\0\0\0\0\0")).unwrap();
        assert_eq!((uit.commando.as_str(), uit.omgeving), ("next-server (v15)", None));
        for kort in [&b""[..], b"\x01\0", b"\x01\0\0\0", b"\xff\xff\xff\xff\0"] {
            assert!(ontleed(kort).is_none_or(|a| a.commando.is_empty()));
        }
    }

    #[test]
    fn programma_dat_niet_antwoordt_houdt_niets_op() {
        let mut traag = Command::new("/bin/sleep");
        traag.arg("30");
        let begin = Instant::now();
        assert_eq!(uitvoer(traag, Duration::from_millis(200)), None);
        assert!(begin.elapsed() < Duration::from_secs(5));
        assert_eq!(uitvoer(Command::new("/niet/gevonden"), Duration::from_secs(1)), None);
    }

    #[test]
    fn proces_dat_niet_wil_stoppen() {
        let mut kind = Command::new("/usr/bin/python3")
            .args(["-c", "import signal,time\nsignal.signal(signal.SIGTERM,signal.SIG_IGN)\nprint(1,flush=True)\ntime.sleep(30)"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        kind.stdout.as_mut().unwrap().read_exact(&mut [0]).unwrap();
        let proces = Proces::van(kind.id()).unwrap();
        stop(proces, false).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(proces.leeft());
        stop(proces, true).unwrap();
        kind.wait().unwrap();
        assert!(!proces.leeft());
        assert_eq!(Proces::van(1), None);
    }
}
