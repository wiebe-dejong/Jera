//! De shell van een sessie: hoe hij start, en de pty waarin hij draait.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read},
    os::fd::AsRawFd,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event as TermEvent, EventListener, OnResize, WindowSize},
    event_loop::{EventLoop, EventLoopSender},
    sync::FairMutex,
    term::Term,
    tty,
};

use super::Gemeld;
use crate::opslag::slot;
use crate::osc7501::{self, Bericht, Zoeker};

/// Brengt wat de terminal meldt naar de weergave. Een programma dat blijft schrijven, meldt zich
/// duizenden keren per seconde: wat de weergave nog niet zag, komt er dan niet nog eens bij.
#[derive(Clone)]
pub struct Proxy {
    naar: flume::Sender<TermEvent>,
    /// Er ligt al een melding dat er iets te tekenen is.
    wakker: Arc<AtomicBool>,
    /// De laatste titel, zolang de weergave die niet ophaalde. Een lege tekst haalt de titel weg.
    titel: Arc<Mutex<Option<String>>>,
}

impl Proxy {
    pub fn new(naar: flume::Sender<TermEvent>) -> Self {
        Self { naar, wakker: Arc::default(), titel: Arc::default() }
    }

    /// De weergave gaat tekenen: wat er vanaf nu verandert, telt weer.
    pub fn gezien(&self) {
        self.wakker.store(false, Ordering::Release);
    }

    pub fn neem_titel(&self) -> Option<String> {
        slot(&self.titel).take()
    }
}

impl EventListener for Proxy {
    fn send_event(&self, event: TermEvent) {
        match event {
            TermEvent::Wakeup if self.wakker.swap(true, Ordering::AcqRel) => return,
            TermEvent::Title(_) | TermEvent::ResetTitle => {
                let nieuw = if let TermEvent::Title(titel) = event { titel } else { String::new() };
                if slot(&self.titel).replace(nieuw).is_none() {
                    let _ = self.naar.send(TermEvent::ResetTitle);
                }
                return;
            }
            // Hier doet Jera niets mee.
            TermEvent::Bell | TermEvent::MouseCursorDirty | TermEvent::CursorBlinkingChange => return,
            _ => {}
        }
        let _ = self.naar.send(event);
    }
}

/// Hoe `command` start in `shell`: het programma, wat het meekrijgt, en of het PATH van Jera erbij moet
/// omdat dit niet de eigen shell is. Zonder commando is de terminal de shell zelf.
///
/// Een gewoon commando dat als laatste staat, voert een shell uit in plaats van zichzelf: het programma
/// heeft dan het pid van de shell. Alleen met een functie `claude` in `.zshrc` bleef de shell de ouder.
/// Met een regel erna blijft hij dat altijd; daar zoeken `status.rs` en `poorten.rs` het sessiebestand
/// op. Die regel geeft ook door hoe het programma stopte.
fn aanroep(shell: &Path, command: &str) -> (String, Vec<String>, bool) {
    let pad = shell.display().to_string();
    let naam = shell.file_name().unwrap_or_default().to_string_lossy();
    let bekend = matches!(&*naam, "zsh" | "bash" | "fish" | "sh" | "dash" | "ksh");
    if command.is_empty() {
        // Een shell die Jera niet kent start zonder vlaggen: in een terminal is hij vanzelf interactief.
        return (pad, if bekend { vec!["-il".into()] } else { Vec::new() }, !bekend);
    }
    if naam == "fish" {
        // Een script van Jera is voor sh geschreven; een programma start fish zelf, met zijn functies.
        let script = matches!(command.split_whitespace().next(), Some("if" | "while" | "for" | "trap"));
        let command = match script {
            true => format!("/bin/sh -c '{}'", command.replace('\\', "\\\\").replace('\'', "\\'")),
            false => command.to_string(),
        };
        return (pad, vec!["-ilc".into(), format!("{command}\nexit $status")], false);
    }
    // nu, tcsh, xonsh en andere hebben een eigen taal of andere vlaggen: dan zsh, die elke Mac heeft.
    let pad = if bekend { pad } else { "/bin/zsh".into() };
    (pad, vec!["-ilc".into(), format!("{command}\nexit $?")], !bekend)
}

/// De instellingen van de pty voor `command` in `map`, via de eigen shell, zodat `claude` hetzelfde
/// doet als in de terminal.
pub fn opties(shell: &Path, command: &str, map: &Path, kenmerk: &str) -> tty::Options {
    let (programma, args, path) = aanroep(shell, command);
    let mut env = HashMap::from([
        ("TERM".into(), "xterm-256color".into()),
        ("COLORTERM".into(), "truecolor".into()),
        (crate::poorten::VARIABELE.into(), kenmerk.into()),
    ]);
    if path {
        env.insert("PATH".into(), crate::programma::path());
    }
    // Een app uit Finder heeft geen taal, en dan toont `ls` een vraagteken voor elke é.
    if ["LC_ALL", "LC_CTYPE", "LANG"].iter().all(|naam| std::env::var_os(naam).is_none_or(|taal| taal.is_empty())) {
        env.insert("LC_CTYPE".into(), "UTF-8".into());
    }
    tty::Options {
        shell: Some(tty::Shell::new(programma, args)),
        working_directory: Some(map.to_path_buf()),
        drain_on_exit: true,
        env,
    }
}

/// De pty, met een eigen lezer. De rest doet de pty van `alacritty_terminal`.
struct Pty {
    pty: tty::Pty,
    lezer: Lezer,
    /// De shell is uit zichzelf gestopt.
    klaar: bool,
}

/// Zo lang krijgt een programma om zelf te stoppen; daarna krijgt het SIGKILL.
const STOPTIJD: Duration = Duration::from_secs(5);

/// Stopt de shell en het programma erin. `tty::Pty` stuurt SIGHUP en wacht op de shell, maar leest
/// de pty niet meer uit. macOS houdt een proces dat stopt vast tot zijn uitvoer gelezen is, dus dan
/// blijven ze allebei hangen. Daarom leest Jera door tot ze weg zijn. Dit draait op de draad van de lezer.
impl Drop for Pty {
    fn drop(&mut self) {
        if self.klaar {
            return;
        }
        let shell = self.pty.child().id() as i32;
        let groep = unsafe { libc::tcgetpgrp(self.pty.file().as_raw_fd()) };
        unsafe { libc::kill(shell, libc::SIGHUP) };
        let begin = Instant::now();
        let mut gedwongen = false;
        let mut buf = [0u8; 4096];
        loop {
            // Dicht: de shell heeft de pty losgelaten.
            let dicht = loop {
                match self.lezer.bestand.read(&mut buf) {
                    Ok(0) => break true,
                    Ok(_) => {}
                    Err(fout) if fout.kind() == io::ErrorKind::Interrupted => {}
                    Err(fout) => break fout.kind() != io::ErrorKind::WouldBlock,
                }
                if begin.elapsed() > STOPTIJD * 2 {
                    break false;
                }
            };
            let weg = groep <= 0 || unsafe { libc::kill(-groep, 0) } != 0;
            if (dicht && weg) || begin.elapsed() > STOPTIJD * 2 {
                return;
            }
            if !gedwongen && begin.elapsed() > STOPTIJD {
                gedwongen = true;
                unsafe {
                    if groep > 0 {
                        libc::kill(-groep, libc::SIGKILL);
                    }
                    libc::kill(shell, libc::SIGKILL);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Of er in de terminal van deze shell een ander programma vooraan staat, zoals een build of vim.
pub fn voorgrond(shell: u32) -> bool {
    const MAAT: usize = std::mem::size_of::<libc::proc_bsdinfo>();
    // Veilig: alleen getallen, en macOS vult hoogstens `MAAT` bytes.
    let (info, gelezen) = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let gelezen = libc::proc_pidinfo(shell as i32, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), MAAT as i32);
        (info, gelezen)
    };
    gelezen == MAAT as i32 && info.e_tpgid != 0 && info.e_tpgid != info.pbi_pgid
}

/// Leest de uitvoer van het programma voor de terminal, en zoekt daarin de statuscode OSC 7501:
/// de stand bewaart hij in `gemeld`, de vraag of de terminal de code kent beantwoordt hij.
struct Lezer {
    /// Dezelfde pty, een tweede keer geopend.
    bestand: File,
    zoeker: Zoeker,
    gemeld: Arc<Mutex<Gemeld>>,
    proxy: Proxy,
}

impl Read for Lezer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.bestand.read(buf)?;
        let (gemeld, proxy) = (&self.gemeld, &self.proxy);
        self.zoeker.voer(&buf[..n], |bericht| match bericht {
            Bericht::Vraag => proxy.send_event(TermEvent::PtyWrite(osc7501::ANTWOORD.into())),
            Bericht::Stand(stand) => slot(gemeld).stand = stand,
            Bericht::Gesprek(id) => slot(gemeld).gesprek = Some(id),
        });
        Ok(n)
    }
}

impl tty::EventedReadWrite for Pty {
    type Reader = Lezer;
    type Writer = File;

    unsafe fn register(&mut self, poll: &Arc<polling::Poller>, event: polling::Event, mode: polling::PollMode) -> io::Result<()> {
        unsafe { self.pty.register(poll, event, mode) }
    }

    fn reregister(&mut self, poll: &Arc<polling::Poller>, event: polling::Event, mode: polling::PollMode) -> io::Result<()> {
        self.pty.reregister(poll, event, mode)
    }

    fn deregister(&mut self, poll: &Arc<polling::Poller>) -> io::Result<()> {
        self.pty.deregister(poll)
    }

    fn reader(&mut self) -> &mut Lezer {
        &mut self.lezer
    }

    fn writer(&mut self) -> &mut File {
        self.pty.writer()
    }
}

impl tty::EventedPty for Pty {
    fn next_child_event(&mut self) -> Option<tty::ChildEvent> {
        let event = self.pty.next_child_event();
        self.klaar |= event.is_some();
        event
    }
}

impl OnResize for Pty {
    fn on_resize(&mut self, size: WindowSize) {
        self.pty.on_resize(size)
    }
}

/// Opent de pty met de shell en start de lus die hem leest. Stopt de shell, dan leest de lus eerst wat
/// er nog ligt, zodat een laatste foutmelding in beeld komt. Geeft de zender en het pid van de shell.
pub fn start(
    options: &tty::Options,
    size: WindowSize,
    term: Arc<FairMutex<Term<Proxy>>>,
    proxy: Proxy,
    gemeld: Arc<Mutex<Gemeld>>,
) -> std::io::Result<(EventLoopSender, u32)> {
    let pty = tty::new(options, size, 0)?;
    let pid = pty.child().id();
    let lezer = Lezer { bestand: pty.file().try_clone()?, zoeker: Zoeker::default(), gemeld, proxy: proxy.clone() };
    let pty = Pty { pty, lezer, klaar: false };
    let event_loop = EventLoop::new(term, proxy, pty, true, false)?;
    let sender = event_loop.channel();
    event_loop.spawn();
    Ok((sender, pid))
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::{event_loop::Msg, term::Config};

    use super::super::Grid;
    use super::*;
    use alacritty_terminal::grid::Dimensions;

    #[test]
    fn meldt_zich_een_keer_tot_de_weergave_tekent() {
        let (naar, van) = flume::unbounded();
        let proxy = Proxy::new(naar);
        for _ in 0..3 {
            proxy.send_event(TermEvent::Wakeup);
        }
        assert_eq!(van.drain().count(), 1);
        proxy.gezien();
        proxy.send_event(TermEvent::Wakeup);
        assert_eq!(van.drain().count(), 1);
    }

    /// De shells op deze Mac die Jera kent. Fish staat er alleen als iemand hem installeerde, of met
    /// `JERA_FISH` naar een los programma.
    fn shells() -> Vec<String> {
        let fish = std::env::var("JERA_FISH").ok();
        let paden = ["/bin/zsh", "/bin/bash", "/bin/sh", "/bin/dash", "/bin/ksh", "/opt/homebrew/bin/fish"].map(String::from);
        paden.into_iter().chain(fish).filter(|pad| Path::new(pad).exists()).collect()
    }

    fn draai(shell: &str, command: &str) -> (u32, std::process::Output) {
        let kind = std::process::Command::new(shell)
            .args(aanroep(Path::new(shell), command).1)
            .env("ZDOTDIR", "/var/empty")
            .env("HOME", "/var/empty")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        (kind.id(), kind.wait_with_output().unwrap())
    }

    /// Zonder eigen `.zshrc` is `claude` een gewoon commando, zoals `sh` hier.
    #[::core::prelude::v1::test]
    fn shell_blijft_de_ouder_en_geeft_de_code_door() {
        for shell in shells() {
            let (pid, uit) = draai(&shell, "sh -c 'echo $PPID; exit 7'");
            assert_eq!(String::from_utf8_lossy(&uit.stdout).trim(), pid.to_string(), "{shell}");
            assert_eq!(uit.status.code(), Some(7), "{shell}");
            assert_eq!(draai(&shell, "bestaat-echt-niet").1.status.code(), Some(127), "{shell}");
        }
    }

    /// De scripts van Jera (Gebo, meekijken met de laptop) zijn voor sh, en werken ook in fish.
    #[::core::prelude::v1::test]
    fn script_in_elke_shell() {
        for shell in shells() {
            let (_, uit) = draai(&shell, r#"if command -v ls >/dev/null; then echo 'ja\n "$HOME"'; fi"#);
            assert!(String::from_utf8_lossy(&uit.stdout).contains(r#""$HOME""#), "{shell}: {uit:?}");
        }
    }

    #[::core::prelude::v1::test]
    fn onbekende_shell() {
        let nu = Path::new("/opt/homebrew/bin/nu");
        assert_eq!(aanroep(nu, "claude"), ("/bin/zsh".into(), vec!["-ilc".into(), "claude\nexit $?".into()], true));
        assert_eq!(aanroep(nu, ""), ("/opt/homebrew/bin/nu".into(), vec![], true));
        assert_eq!(aanroep(Path::new("/bin/bash"), ""), ("/bin/bash".into(), vec!["-il".into()], false));
    }

    #[::core::prelude::v1::test]
    fn meldingen_stapelen_niet() {
        let (tx, rx) = flume::unbounded();
        let proxy = Proxy::new(tx);
        for i in 0..1000 {
            proxy.send_event(TermEvent::Wakeup);
            proxy.send_event(TermEvent::Title(format!("titel {i}")));
            proxy.send_event(TermEvent::Bell);
        }
        assert_eq!(rx.len(), 2);
        assert_eq!(proxy.neem_titel().as_deref(), Some("titel 999"));
        proxy.gezien();
        proxy.send_event(TermEvent::Wakeup);
        proxy.send_event(TermEvent::ResetTitle);
        assert_eq!(rx.len(), 4);
        assert_eq!(proxy.neem_titel().as_deref(), Some(""));
    }

    /// Start `commando` zoals een sessie, wacht tot het `klaar` toont, sluit het, en geeft hoe lang
    /// het duurde tot het programma weg was.
    fn sluit(commando: &str) -> Duration {
        let (tx, _rx) = flume::unbounded();
        let proxy = Proxy::new(tx);
        let grid = Grid { cols: 80, rows: 5 };
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &grid, proxy.clone())));
        let mut options = opties(Path::new("/bin/zsh"), commando, Path::new("/"), "");
        options.env.insert("ZDOTDIR".into(), "/var/empty".into());
        let size = WindowSize { num_lines: 5, num_cols: 80, cell_width: 8, cell_height: 16 };
        let (pty, shell) = start(&options, size, term.clone(), proxy, Arc::default()).unwrap();
        let begin = Instant::now();
        let kind = loop {
            assert!(begin.elapsed() < Duration::from_secs(10), "start niet: {commando}");
            std::thread::sleep(Duration::from_millis(50));
            let term = term.lock();
            let beeld: String = term.grid().display_iter().map(|cel| cel.c).collect();
            // Het programma toont `klaar <pid>.`
            if let Some((pid, _)) = beeld.split_once("klaar ").and_then(|(_, rest)| rest.split_once('.')) {
                break pid.parse::<i32>().unwrap();
            }
        };
        let begin = Instant::now();
        pty.send(Msg::Shutdown).unwrap();
        while [shell as i32, kind].iter().any(|pid| unsafe { libc::kill(*pid, 0) } == 0) {
            assert!(begin.elapsed() < STOPTIJD * 3, "draait nog: {commando}");
            std::thread::sleep(Duration::from_millis(50));
        }
        begin.elapsed()
    }

    #[::core::prelude::v1::test]
    fn sluiten_stopt_het_programma() {
        assert!(sluit(r#"sh -c 'echo "klaar $$."; exec sleep 300'"#) < STOPTIJD);
        // Schrijft nog bij het stoppen, meer dan er in de pty past.
        assert!(sluit(r#"perl -e '$|=1; $SIG{HUP}=sub{print "x" x 200000; exit}; print "klaar $$.\n"; sleep 1 while 1'"#) < STOPTIJD);
        // Luistert niet naar SIGHUP.
        assert!(sluit(r#"perl -e '$|=1; $SIG{HUP}="IGNORE"; print "klaar $$.\n"; sleep 1 while 1'"#) >= STOPTIJD);
    }

    /// Een gewone terminal: aan de prompt loopt er niets, tijdens een commando wel.
    #[::core::prelude::v1::test]
    fn programma_op_de_voorgrond() {
        let (tx, _rx) = flume::unbounded();
        let proxy = Proxy::new(tx);
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &Grid { cols: 80, rows: 5 }, proxy.clone())));
        // bash leest hier geen rc-bestand, dus de prompt staat er meteen.
        let mut options = opties(Path::new("/bin/bash"), "", Path::new("/"), "");
        options.env.insert("HOME".into(), "/var/empty".into());
        let size = WindowSize { num_lines: 5, num_cols: 80, cell_width: 8, cell_height: 16 };
        let (pty, shell) = start(&options, size, term, proxy, Arc::default()).unwrap();
        let wacht_op = |stand: bool| {
            let begin = Instant::now();
            while voorgrond(shell) != stand {
                assert!(begin.elapsed() < Duration::from_secs(20), "voorgrond werd niet {stand}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        assert!(!voorgrond(shell));
        pty.send(Msg::Input(b"sleep 300\r".as_slice().into())).unwrap();
        wacht_op(true);
        pty.send(Msg::Input(b"\x03".as_slice().into())).unwrap();
        wacht_op(false);
        pty.send(Msg::Shutdown).unwrap();
    }

    /// Een log van 100 MB: alles komt binnen, de geschiedenis houdt haar maat, en de weergave krijgt
    /// geen berg meldingen.
    #[::core::prelude::v1::test]
    fn grote_uitvoer_blijft_klein() {
        let (tx, rx) = flume::unbounded();
        let proxy = Proxy::new(tx);
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &Grid { cols: 80, rows: 5 }, proxy.clone())));
        let mut options = opties(Path::new("/bin/zsh"), "yes 'een regel uit een log' | head -c 100000000; echo; echo einde", Path::new("/"), "");
        options.env.insert("ZDOTDIR".into(), "/var/empty".into());
        let size = WindowSize { num_lines: 5, num_cols: 80, cell_width: 8, cell_height: 16 };
        start(&options, size, term.clone(), proxy, Arc::default()).unwrap();
        let begin = Instant::now();
        let mut meest = 0;
        // Niemand haalt de meldingen op, alsof het venster stilstaat.
        while !rx.try_iter().any(|event| matches!(event, TermEvent::Exit)) {
            assert!(begin.elapsed() < Duration::from_secs(120));
            std::thread::sleep(Duration::from_millis(20));
            meest = meest.max(rx.len());
        }
        let term = term.lock();
        let beeld: String = term.grid().display_iter().map(|cel| cel.c).collect();
        assert!(beeld.contains("einde"), "{beeld}");
        assert!(meest <= 3, "{meest} meldingen");
        assert_eq!(term.grid().history_size(), Config::default().scrolling_history);
    }
}
