//! Jera zonder venster, op de computer waar de sessies draaien. Houdt de terminals vast, ook als
//! Jera op de andere computer weg is, en bewaart van elke terminal de laatste uitvoer: wie later
//! koppelt, krijgt die eerst. `jera --koppel` verbindt stdin en stdout met deze dienst; zo komt
//! Jera van de andere computer binnen, via ssh.

use std::{
    collections::HashMap,
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    os::unix::{
        fs::MetadataExt,
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use alacritty_terminal::{
    event::{OnResize, WindowSize},
    tty::{self, EventedReadWrite},
};
use polling::{Event, Events, Poller};

use crate::afstand::{self, Bericht};

/// Zoveel uitvoer per terminal bewaart de dienst voor wie later koppelt.
const BEWAAR: usize = 2 * 1024 * 1024;

pub fn sok() -> PathBuf {
    crate::gegevens().join("dienst.sock")
}

fn label() -> &'static str {
    if cfg!(debug_assertions) { "local.jera-test.dienst" } else { "local.jera.dienst" }
}

type Kijker = Arc<Mutex<BufWriter<UnixStream>>>;

struct Terminal {
    /// De map waarin hij startte en het commando, voor de lijst.
    map: PathBuf,
    commando: String,
    /// Het pid van de shell in de pty: daarmee vindt Jera het sessiebestand van Claude.
    pid: u32,
    pty: tty::Pty,
    schrijver: File,
    uitvoer: Vec<u8>,
    /// Per verbinding waar de uitvoer heen gaat.
    kijkers: HashMap<usize, Kijker>,
}

type Terminals = Arc<Mutex<HashMap<u64, Terminal>>>;

fn stuur(kijker: &Kijker, bericht: &Bericht) -> io::Result<()> {
    let mut w = kijker.lock().unwrap();
    afstand::schrijf(&mut *w, bericht)?;
    w.flush()
}

pub fn draai() {
    let _ = std::fs::create_dir_all(crate::gegevens());
    let pad = sok();
    // Een sok van een vorige dienst die niet meer draait.
    if UnixStream::connect(&pad).is_ok() {
        eprintln!("de dienst draait al");
        return;
    }
    let _ = std::fs::remove_file(&pad);
    let luisteraar = match UnixListener::bind(&pad) {
        Ok(l) => l,
        Err(fout) => {
            eprintln!("dienst: {fout}");
            return;
        }
    };
    let terminals: Terminals = Arc::default();
    for (nummer, stroom) in luisteraar.incoming().enumerate() {
        let Ok(stroom) = stroom else { continue };
        let terminals = terminals.clone();
        thread::spawn(move || verbinding(nummer, stroom, terminals));
    }
}

fn verbinding(nummer: usize, stroom: UnixStream, terminals: Terminals) {
    let Ok(uit) = stroom.try_clone() else { return };
    let kijker: Kijker = Arc::new(Mutex::new(BufWriter::new(uit)));
    let mut r = BufReader::new(stroom);
    while let Ok(bericht) = afstand::lees(&mut r) {
        match bericht {
            Bericht::Start { sessie, cols, rows, map, commando } => start(sessie, cols, rows, map, &commando, nummer, &kijker, &terminals),
            Bericht::Invoer { sessie, bytes } => {
                if let Some(t) = terminals.lock().unwrap().get_mut(&sessie) {
                    let _ = t.schrijver.write_all(&bytes);
                }
            }
            Bericht::Maat { sessie, cols, rows, cel_b, cel_h } => {
                if let Some(t) = terminals.lock().unwrap().get_mut(&sessie) {
                    t.pty.on_resize(WindowSize { num_lines: rows, num_cols: cols, cell_width: cel_b, cell_height: cel_h });
                }
            }
            Bericht::Vraag { sessie, json } => {
                let antwoord = beantwoord(&json, &terminals);
                let _ = stuur(&kijker, &Bericht::Antwoord { sessie, json: antwoord.to_string() });
            }
            Bericht::Stop { sessie } => {
                // De pty gaat dicht; de shell krijgt SIGHUP. De lezer meldt het einde.
                terminals.lock().unwrap().remove(&sessie);
                let _ = stuur(&kijker, &Bericht::Einde { sessie });
            }
            _ => {}
        }
    }
    // Deze verbinding is weg; de terminals draaien door.
    for t in terminals.lock().unwrap().values_mut() {
        t.kijkers.remove(&nummer);
    }
}

#[allow(clippy::too_many_arguments)]
fn start(sessie: u64, cols: u16, rows: u16, map: String, commando: &str, nummer: usize, kijker: &Kijker, terminals: &Terminals) {
    let mut alle = terminals.lock().unwrap();
    // Draait ze al, dan koppelt deze verbinding: eerst wat er al stond.
    if let Some(t) = alle.get_mut(&sessie) {
        let _ = stuur(kijker, &Bericht::Uitvoer { sessie, bytes: t.uitvoer.clone() });
        t.kijkers.insert(nummer, kijker.clone());
        t.pty.on_resize(WindowSize { num_lines: rows, num_cols: cols, cell_width: 8, cell_height: 16 });
        return;
    }
    // Zonder map alleen koppelen: deze sessie is er niet meer.
    if map.is_empty() {
        let _ = stuur(kijker, &Bericht::Einde { sessie });
        return;
    }
    let mut map = PathBuf::from(map);
    if !map.is_dir() {
        map = crate::thuis();
    }
    let options = tty::Options {
        shell: Some(tty::Shell::new("/bin/zsh".into(), crate::terminal::shell_args(commando))),
        working_directory: Some(map.clone()),
        drain_on_exit: false,
        env: HashMap::from([("TERM".into(), "xterm-256color".into()), ("COLORTERM".into(), "truecolor".into())]),
    };
    let size = WindowSize { num_lines: rows, num_cols: cols, cell_width: 8, cell_height: 16 };
    let gestart = tty::new(&options, size, 0).and_then(|mut pty| {
        let lezer = pty.file().try_clone()?;
        let schrijver = pty.writer().try_clone()?;
        Ok((pty, lezer, schrijver))
    });
    let (pty, lezer, schrijver) = match gestart {
        Ok(g) => g,
        Err(fout) => {
            let _ = stuur(kijker, &Bericht::Fout { sessie, tekst: format!("De terminal start niet: {fout}") });
            return;
        }
    };
    let pid = pty.child().id();
    alle.insert(sessie, Terminal { map, commando: commando.into(), pid, pty, schrijver, uitvoer: Vec::new(), kijkers: HashMap::from([(nummer, kijker.clone())]) });
    drop(alle);
    let terminals = terminals.clone();
    thread::spawn(move || lees_terminal(sessie, lezer, terminals));
}

/// Het antwoord op een vraag van Jera hier. `{"lijst":true}`: de terminals die draaien.
/// `{"mappen":pad}`: de mappen in pad, een leeg pad is de thuismap.
fn beantwoord(json: &str, terminals: &Terminals) -> serde_json::Value {
    use serde_json::json;
    let vraag: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let thuis = crate::thuis();
    if vraag.get("lijst").is_some() {
        let alle = terminals.lock().unwrap();
        let sessies: Vec<_> = alle
            .iter()
            .map(|(sessie, t)| json!({ "sessie": sessie, "map": t.map, "commando": t.commando }))
            .collect();
        return json!({ "sessies": sessies, "thuis": thuis });
    }
    if vraag.get("staat").is_some() {
        return staat(&vraag, terminals);
    }
    if let Some(pad) = vraag.get("oud").and_then(|p| p.as_str()) {
        return json!({ "uit": crate::oud::lees(std::path::Path::new(pad)) });
    }
    if vraag.get("poorten").is_some() {
        return poorten(&vraag);
    }
    if vraag.get("plek").is_some() {
        return crate::plek::beantwoord(&vraag);
    }
    if vraag.get("git").is_some() {
        return crate::git::beantwoord(&vraag);
    }
    if vraag.get("bewerk").is_some() {
        return crate::bewerk::beantwoord(&vraag);
    }
    if let Some(pad) = vraag.get("mappen").and_then(|p| p.as_str()) {
        let pad = if pad.is_empty() { thuis.clone() } else { PathBuf::from(pad) };
        let Ok(lezer) = std::fs::read_dir(&pad) else {
            return json!({ "fout": format!("{} is niet te lezen", pad.display()) });
        };
        let mut mappen: Vec<String> = lezer
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.starts_with('.'))
            .collect();
        mappen.sort_by_key(|n| n.to_lowercase());
        return json!({ "pad": pad, "thuis": thuis, "mappen": mappen });
    }
    json!({ "fout": "onbekende vraag" })
}

/// Per terminal het pid van de shell, en wat het sessiebestand van Claude zegt: de stand en de
/// agents. Met `"poorten": true` ook de poorten en agent-browsers van deze computer.
fn staat(vraag: &serde_json::Value, terminals: &Terminals) -> serde_json::Value {
    use serde_json::json;
    static LEZER: Mutex<Option<crate::status::Lezer>> = Mutex::new(None);
    let pids: Vec<(u64, u32)> = terminals.lock().unwrap().iter().map(|(sessie, t)| (*sessie, t.pid)).collect();
    let mut lezer = LEZER.lock().unwrap();
    let gelezen = crate::venster::lees_sessies(lezer.get_or_insert_with(Default::default), pids.iter().map(|(_, pid)| *pid).collect());
    let sessies: Vec<_> = pids
        .iter()
        .map(|(sessie, pid)| {
            let (stand, agents) = match gelezen.get(pid) {
                Some((stand, agents)) => (json!(stand), json!(agents)),
                None => (json!(null), json!([])),
            };
            json!({ "sessie": sessie, "pid": pid, "stand": stand, "agents": agents })
        })
        .collect();
    let mut uit = json!({ "sessies": sessies });
    if vraag["poorten"].as_bool() == Some(true) {
        uit["poorten"] = json!(crate::poorten::lees());
    }
    uit
}

/// Een poort stoppen of een agent-browser sluiten op deze computer.
fn poorten(vraag: &serde_json::Value) -> serde_json::Value {
    match vraag["poorten"].as_str() {
        Some("stop") => crate::poorten::stop(&None, vraag["pid"].as_u64().unwrap_or_default() as u32),
        Some("sluit") => crate::poorten::sluit(&None, vraag["naam"].as_str().unwrap_or_default()),
        _ => return serde_json::json!({ "fout": "onbekende vraag" }),
    }
    serde_json::json!({})
}

/// Leest de uitvoer van één terminal tot hij stopt, en geeft hem door aan wie kijkt.
fn lees_terminal(sessie: u64, mut lezer: File, terminals: Terminals) {
    let Ok(poller) = Poller::new() else { return };
    // Veilig: de lezer leeft zolang deze functie loopt en wordt voor het einde weer afgemeld.
    if unsafe { poller.add(&lezer, Event::readable(0)) }.is_err() {
        return;
    }
    let mut events = Events::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match lezer.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                events.clear();
                let _ = poller.wait(&mut events, None);
                let _ = poller.modify(&lezer, Event::readable(0));
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            // Op macOS geeft de pty EIO zodra de shell stopt.
            Err(_) => break,
        };
        let mut alle = terminals.lock().unwrap();
        let Some(t) = alle.get_mut(&sessie) else { break };
        t.uitvoer.extend_from_slice(&buf[..n]);
        if t.uitvoer.len() > BEWAAR {
            let weg = t.uitvoer.len() - BEWAAR;
            t.uitvoer.drain(..weg);
        }
        let bericht = Bericht::Uitvoer { sessie, bytes: buf[..n].to_vec() };
        t.kijkers.retain(|_, kijker| stuur(kijker, &bericht).is_ok());
    }
    let _ = poller.delete(&lezer);
    if let Some(t) = terminals.lock().unwrap().remove(&sessie) {
        for kijker in t.kijkers.values() {
            let _ = stuur(kijker, &Bericht::Einde { sessie });
        }
    }
}

/// `jera --koppel`: verbindt stdin en stdout met de dienst, en start die als hij niet draait.
pub fn koppel() {
    let stroom = match UnixStream::connect(sok()) {
        Ok(s) => s,
        Err(_) => {
            start_dienst();
            let mut stroom = None;
            for _ in 0..50 {
                thread::sleep(Duration::from_millis(100));
                if let Ok(s) = UnixStream::connect(sok()) {
                    stroom = Some(s);
                    break;
                }
            }
            match stroom {
                Some(s) => s,
                None => {
                    eprintln!("de dienst start niet");
                    std::process::exit(1);
                }
            }
        }
    };
    let Ok(mut naar_dienst) = stroom.try_clone() else { return };
    thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        let mut buf = vec![0u8; 64 * 1024];
        while let Ok(n) = stdin.read(&mut buf) {
            if n == 0 || naar_dienst.write_all(&buf[..n]).is_err() {
                break;
            }
        }
        // Jera aan de andere kant is weg: de dienst hoort dat deze verbinding stopt.
        let _ = naar_dienst.shutdown(std::net::Shutdown::Both);
        std::process::exit(0);
    });
    let mut van_dienst = stroom;
    let mut stdout = io::stdout().lock();
    let mut buf = vec![0u8; 64 * 1024];
    while let Ok(n) = van_dienst.read(&mut buf) {
        if n == 0 || stdout.write_all(&buf[..n]).and_then(|_| stdout.flush()).is_err() {
            break;
        }
    }
}

/// Start de dienst in de ingelogde gebruiker, via launchd: zo heeft hij dezelfde rechten als een
/// app die ik zelf open, en start launchd hem opnieuw als hij stopt.
fn start_dienst() {
    let Ok(programma) = std::env::current_exe() else { return };
    let thuis = crate::thuis();
    let plist = thuis.join("Library/LaunchAgents").join(format!("{}.plist", label()));
    let log = crate::gegevens().join("dienst.log");
    let _ = std::fs::create_dir_all(crate::gegevens());
    let inhoud = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key><array><string>{programma}</string><string>--dienst</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ProcessType</key><string>Interactive</string>
  <key>StandardOutPath</key><string>{log}</string>
  <key>StandardErrorPath</key><string>{log}</string>
</dict></plist>
"#,
        label = label(),
        programma = programma.display(),
        log = log.display(),
    );
    let _ = std::fs::create_dir_all(plist.parent().unwrap());
    if std::fs::write(&plist, inhoud).is_err() {
        return;
    }
    let uid = std::fs::metadata(&thuis).map(|m| m.uid()).unwrap_or(501);
    let domein = format!("gui/{uid}");
    let _ = Command::new("launchctl").args(["bootout", &format!("{domein}/{}", label())]).output();
    let _ = Command::new("launchctl").arg("bootstrap").arg(&domein).arg(&plist).output();
}
