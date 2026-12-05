//! De lijn met Jera op een andere computer. Jera hier start daar `jera --koppel` via ssh; dat
//! koppelt aan Jera zonder venster (`dienst.rs`), dat de terminals daar houdt. Over stdin en
//! stdout van ssh gaan berichten in frames: vier bytes lengte, één byte soort, acht bytes sessie,
//! dan wat de soort meeneemt.

use std::{
    collections::HashMap,
    io::{self, BufReader, BufWriter, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// De tekst van de Fout die elke sessie krijgt als de lijn wegvalt.
pub const LIJN_WEG: &str = "de verbinding is weg";

pub enum Bericht {
    /// Hier naar daar: start de sessie, of koppel eraan als ze daar al draait.
    Start { sessie: u64, cols: u16, rows: u16, map: String, commando: String },
    Invoer { sessie: u64, bytes: Vec<u8> },
    Maat { sessie: u64, cols: u16, rows: u16, cel_b: u16, cel_h: u16 },
    Stop { sessie: u64 },
    /// Daar naar hier.
    Uitvoer { sessie: u64, bytes: Vec<u8> },
    Einde { sessie: u64 },
    Fout { sessie: u64, tekst: String },
    /// Heen en terug, met een eigen nummer: een vraag aan de dienst in json, en zijn antwoord.
    Vraag { sessie: u64, json: String },
    Antwoord { sessie: u64, json: String },
}

impl Bericht {
    fn sessie(&self) -> u64 {
        match self {
            Bericht::Start { sessie, .. }
            | Bericht::Invoer { sessie, .. }
            | Bericht::Maat { sessie, .. }
            | Bericht::Stop { sessie }
            | Bericht::Uitvoer { sessie, .. }
            | Bericht::Einde { sessie }
            | Bericht::Fout { sessie, .. }
            | Bericht::Vraag { sessie, .. }
            | Bericht::Antwoord { sessie, .. } => *sessie,
        }
    }
}

pub fn schrijf(w: &mut impl Write, bericht: &Bericht) -> io::Result<()> {
    let (soort, body): (u8, Vec<u8>) = match bericht {
        Bericht::Start { cols, rows, map, commando, .. } => {
            let mut body = Vec::new();
            body.extend(cols.to_be_bytes());
            body.extend(rows.to_be_bytes());
            body.extend((map.len() as u32).to_be_bytes());
            body.extend(map.as_bytes());
            body.extend(commando.as_bytes());
            (1, body)
        }
        Bericht::Invoer { bytes, .. } => (2, bytes.clone()),
        Bericht::Maat { cols, rows, cel_b, cel_h, .. } => (3, [cols, rows, cel_b, cel_h].iter().flat_map(|x| x.to_be_bytes()).collect()),
        Bericht::Stop { .. } => (4, Vec::new()),
        Bericht::Uitvoer { bytes, .. } => (5, bytes.clone()),
        Bericht::Einde { .. } => (6, Vec::new()),
        Bericht::Fout { tekst, .. } => (7, tekst.as_bytes().to_vec()),
        Bericht::Vraag { json, .. } => (8, json.as_bytes().to_vec()),
        Bericht::Antwoord { json, .. } => (9, json.as_bytes().to_vec()),
    };
    w.write_all(&((9 + body.len()) as u32).to_be_bytes())?;
    w.write_all(&[soort])?;
    w.write_all(&bericht.sessie().to_be_bytes())?;
    w.write_all(&body)
}

pub fn lees(r: &mut impl Read) -> io::Result<Bericht> {
    let mut kop = [0u8; 4];
    r.read_exact(&mut kop)?;
    let lengte = u32::from_be_bytes(kop) as usize;
    if lengte < 9 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame te kort"));
    }
    let mut frame = vec![0u8; lengte];
    r.read_exact(&mut frame)?;
    let sessie = u64::from_be_bytes(frame[1..9].try_into().unwrap());
    let body = frame.split_off(9);
    let u16_op = |i: usize| u16::from_be_bytes([body[i], body[i + 1]]);
    let fout = || io::Error::new(io::ErrorKind::InvalidData, "frame klopt niet");
    Ok(match frame[0] {
        1 => {
            if body.len() < 8 {
                return Err(fout());
            }
            let n = u32::from_be_bytes(body[4..8].try_into().unwrap()) as usize;
            let map = body.get(8..8 + n).ok_or_else(fout)?;
            Bericht::Start {
                sessie,
                cols: u16_op(0),
                rows: u16_op(2),
                map: String::from_utf8_lossy(map).into(),
                commando: String::from_utf8_lossy(&body[8 + n..]).into(),
            }
        }
        2 => Bericht::Invoer { sessie, bytes: body },
        3 if body.len() == 8 => Bericht::Maat { sessie, cols: u16_op(0), rows: u16_op(2), cel_b: u16_op(4), cel_h: u16_op(6) },
        4 => Bericht::Stop { sessie },
        5 => Bericht::Uitvoer { sessie, bytes: body },
        6 => Bericht::Einde { sessie },
        7 => Bericht::Fout { sessie, tekst: String::from_utf8_lossy(&body).into() },
        8 => Bericht::Vraag { sessie, json: String::from_utf8_lossy(&body).into() },
        9 => Bericht::Antwoord { sessie, json: String::from_utf8_lossy(&body).into() },
        _ => return Err(fout()),
    })
}

/// Een open lijn naar Jera op één andere computer.
pub struct Verbinding {
    naar: flume::Sender<Bericht>,
    /// Per sessie waar haar berichten heen gaan.
    routes: Arc<Mutex<HashMap<u64, flume::Sender<Bericht>>>>,
    /// De lijn is weg: ssh stopte.
    weg: Arc<AtomicBool>,
}

impl Verbinding {
    pub fn stuur(&self, bericht: Bericht) {
        let _ = self.naar.send(bericht);
    }

    /// De berichten van daar voor deze sessie.
    pub fn volg(&self, sessie: u64) -> flume::Receiver<Bericht> {
        let (tx, rx) = flume::unbounded();
        self.routes.lock().unwrap().insert(sessie, tx);
        rx
    }

    pub fn vergeet(&self, sessie: u64) {
        self.routes.lock().unwrap().remove(&sessie);
    }

    pub fn is_weg(&self) -> bool {
        self.weg.load(Ordering::Relaxed)
    }

    /// Vraagt de dienst iets en wacht op het antwoord. Geen antwoord binnen `wacht`: `None`.
    pub fn vraag(&self, vraag: serde_json::Value, wacht: Duration) -> Option<serde_json::Value> {
        let nummer = nieuw_nummer();
        let antwoord = self.volg(nummer);
        self.stuur(Bericht::Vraag { sessie: nummer, json: vraag.to_string() });
        let uit = antwoord.recv_timeout(wacht);
        self.vergeet(nummer);
        match uit {
            Ok(Bericht::Antwoord { json, .. }) => serde_json::from_str(&json).ok(),
            _ => None,
        }
    }
}

fn lijnen() -> &'static Mutex<HashMap<String, Arc<Verbinding>>> {
    static LIJNEN: OnceLock<Mutex<HashMap<String, Arc<Verbinding>>>> = OnceLock::new();
    LIJNEN.get_or_init(Default::default)
}

/// De open lijn naar deze computer, zonder een nieuwe te openen.
pub fn open_lijn(computer: &str) -> Option<Arc<Verbinding>> {
    lijnen().lock().unwrap().get(computer).filter(|lijn| !lijn.is_weg()).cloned()
}

/// Waar Jera op de andere computer staat. `JERA_DAAR` gaat voor, voor een proef met een eigen build.
fn programma_daar() -> String {
    std::env::var("JERA_DAAR").unwrap_or_else(|_| "/Applications/Jera.app/Contents/MacOS/Jera".into())
}

/// De lijn naar deze computer: de open lijn, anders een nieuwe.
pub fn verbinding(computer: &str) -> io::Result<Arc<Verbinding>> {
    let mut lijnen = lijnen().lock().unwrap();
    if let Some(lijn) = lijnen.get(computer).filter(|lijn| !lijn.is_weg()) {
        return Ok(lijn.clone());
    }
    let lijn = open(computer)?;
    lijnen.insert(computer.into(), lijn.clone());
    Ok(lijn)
}

fn open(computer: &str) -> io::Result<Arc<Verbinding>> {
    let mut ssh = Command::new("ssh")
        .args(["-T", "-o", "BatchMode=yes", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4", computer])
        .arg(format!("\"{}\" --koppel", programma_daar()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let (mut stdin, stdout) = (ssh.stdin.take().unwrap(), ssh.stdout.take().unwrap());
    let (naar, van_hier) = flume::unbounded::<Bericht>();
    let routes: Arc<Mutex<HashMap<u64, flume::Sender<Bericht>>>> = Arc::default();

    thread::spawn(move || {
        let mut w = BufWriter::new(&mut stdin);
        while let Ok(bericht) = van_hier.recv() {
            if schrijf(&mut w, &bericht).is_err() {
                break;
            }
            // Wat er nog klaarstaat gaat in dezelfde keer mee.
            while let Ok(bericht) = van_hier.try_recv() {
                if schrijf(&mut w, &bericht).is_err() {
                    return;
                }
            }
            if w.flush().is_err() {
                break;
            }
        }
    });
    let lezer_routes = routes.clone();
    let weg = Arc::new(AtomicBool::new(false));
    let lezer_weg = weg.clone();
    thread::spawn(move || {
        let mut r = BufReader::new(stdout);
        while let Ok(bericht) = lees(&mut r) {
            let sessie = bericht.sessie();
            if let Some(route) = lezer_routes.lock().unwrap().get(&sessie) {
                let _ = route.send(bericht);
            }
        }
        // De lijn is weg: elke sessie hoort het.
        lezer_weg.store(true, Ordering::Relaxed);
        for (sessie, route) in lezer_routes.lock().unwrap().drain() {
            let _ = route.send(Bericht::Fout { sessie, tekst: LIJN_WEG.into() });
        }
        let _ = ssh.wait();
    });
    Ok(Arc::new(Verbinding { naar, routes, weg }))
}

fn computers_pad() -> std::path::PathBuf {
    crate::gegevens().join("computers.json")
}

/// De andere computers die ik in Jera toevoegde, met hun naam op Tailscale of in ssh.
pub fn computers() -> Vec<String> {
    let tekst = std::fs::read_to_string(computers_pad()).unwrap_or_default();
    serde_json::from_str(&tekst).unwrap_or_default()
}

/// Voegt een computer toe aan de lijst. Stond hij er al, dan blijft alles zoals het was.
pub fn voeg_toe(computer: &str) {
    let mut alle = computers();
    if alle.iter().any(|c| c == computer) {
        return;
    }
    alle.push(computer.into());
    let _ = std::fs::create_dir_all(crate::gegevens());
    let _ = std::fs::write(computers_pad(), serde_json::json!(alle).to_string());
}

/// Haalt een computer uit de lijst.
pub fn haal_weg(computer: &str) {
    let alle: Vec<String> = computers().into_iter().filter(|c| c != computer).collect();
    let _ = std::fs::write(computers_pad(), serde_json::json!(alle).to_string());
}

/// De korte naam in beeld: macbook-pro-2 wordt mbp-2, mac-mini wordt mini. De volle naam staat in de tooltip.
pub fn kort(computer: &str) -> String {
    let naam = computer.split('.').next().unwrap_or(computer).to_lowercase();
    for (lang, kort) in [("macbook-pro", "mbp"), ("macbook-air", "mba"), ("macbook", "mb"), ("mac-mini", "mini"), ("mac-studio", "studio")] {
        if let Some(rest) = naam.strip_prefix(lang).filter(|r| r.is_empty() || r.starts_with('-')) {
            return format!("{kort}{rest}");
        }
    }
    naam
}

/// De andere Macs op mijn Tailscale, met hun naam daar (het eerste deel van de DNS-naam).
pub fn macs_op_tailscale() -> Vec<String> {
    // Ook als Jera buiten de shell start en /usr/local/bin niet in het PATH staat.
    let pad = ["/usr/local/bin/tailscale", "/opt/homebrew/bin/tailscale", "/Applications/Tailscale.app/Contents/MacOS/Tailscale"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .unwrap_or("tailscale");
    let Ok(uit) = Command::new(pad).args(["status", "--json"]).stderr(Stdio::null()).output() else { return Vec::new() };
    let json: serde_json::Value = serde_json::from_slice(&uit.stdout).unwrap_or_default();
    let mut macs: Vec<String> = json["Peer"]
        .as_object()
        .into_iter()
        .flat_map(|peers| peers.values())
        .filter(|p| p["OS"] == "macOS")
        .filter_map(|p| Some(p["DNSName"].as_str()?.split('.').next()?.to_string()))
        .filter(|n| !n.is_empty())
        .collect();
    macs.sort();
    macs
}

/// Een sessie die de dienst op een andere computer draait.
pub struct Lopend {
    pub sessie: u64,
    pub map: std::path::PathBuf,
    pub commando: String,
}

/// Wat de dienst op `computer` draait, en de thuismap daar. Niet bereikbaar: `None`.
pub fn lijst(computer: &str) -> Option<(Vec<Lopend>, std::path::PathBuf)> {
    let antwoord = verbinding(computer).ok()?.vraag(serde_json::json!({ "lijst": true }), Duration::from_secs(15))?;
    let sessies = antwoord["sessies"]
        .as_array()?
        .iter()
        .filter_map(|s| {
            Some(Lopend { sessie: s["sessie"].as_u64()?, map: s["map"].as_str()?.into(), commando: s["commando"].as_str()?.into() })
        })
        .collect();
    Some((sessies, antwoord["thuis"].as_str()?.into()))
}

/// De mappen in `pad` op `computer`; een leeg pad is de thuismap. Geeft het pad zelf mee.
pub fn mappen(computer: &str, pad: &str) -> Result<(std::path::PathBuf, Vec<String>), String> {
    let lijn = verbinding(computer).map_err(|e| e.to_string())?;
    let antwoord =
        lijn.vraag(serde_json::json!({ "mappen": pad }), Duration::from_secs(15)).ok_or_else(|| format!("{computer} antwoordt niet"))?;
    if let Some(fout) = antwoord["fout"].as_str() {
        return Err(fout.into());
    }
    let pad = antwoord["pad"].as_str().unwrap_or_default().into();
    let mappen = antwoord["mappen"].as_array().map(|m| m.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default();
    Ok((pad, mappen))
}

/// Een nieuw nummer voor een sessie, uniek genoeg tussen alle Jera's.
pub fn nieuw_nummer() -> u64 {
    let tijd = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    tijd ^ ((std::process::id() as u64) << 48)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korte_namen() {
        assert_eq!(kort("macbook-pro-2"), "mbp-2");
        assert_eq!(kort("macbook-pro"), "mbp");
        assert_eq!(kort("mac-mini"), "mini");
        assert_eq!(kort("macbook-pro-2.tailcdc82a.ts.net"), "mbp-2");
        assert_eq!(kort("macbookpro"), "macbookpro");
        assert_eq!(kort("server"), "server");
    }

    #[test]
    fn heen_en_terug() {
        let berichten = [
            Bericht::Start { sessie: 7, cols: 100, rows: 30, map: "/Users/x/één".into(), commando: "claude".into() },
            Bericht::Invoer { sessie: 7, bytes: b"ls\r".to_vec() },
            Bericht::Maat { sessie: 7, cols: 120, rows: 40, cel_b: 8, cel_h: 16 },
            Bericht::Stop { sessie: 7 },
            Bericht::Uitvoer { sessie: u64::MAX, bytes: vec![0, 1, 2] },
            Bericht::Einde { sessie: 1 },
            Bericht::Fout { sessie: 2, tekst: "weg".into() },
            Bericht::Vraag { sessie: 3, json: r#"{"lijst":true}"#.into() },
            Bericht::Antwoord { sessie: 3, json: "{}".into() },
        ];
        let mut buf = Vec::new();
        for b in &berichten {
            schrijf(&mut buf, b).unwrap();
        }
        let mut r = &buf[..];
        for b in &berichten {
            let terug = lees(&mut r).unwrap();
            let mut a = Vec::new();
            let mut c = Vec::new();
            schrijf(&mut a, b).unwrap();
            schrijf(&mut c, &terug).unwrap();
            assert_eq!(a, c);
        }
        assert!(lees(&mut r).is_err());
    }
}
