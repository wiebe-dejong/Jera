//! Eén Jera per gegevensmap. Twee zouden allebei dezelfde gesprekken hervatten en elkaars
//! `sessies.json` overschrijven. De eerste houdt een slot vast zolang hij draait; stopt hij, ook met
//! een crash, dan geeft macOS het vrij. Een tweede geeft zijn mappen aan de eerste en stopt.

use std::{
    ffi::OsStr,
    fs::{File, TryLockError},
    io::{Read, Write},
    os::unix::{
        ffi::OsStrExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::logboek::noteer;

/// Zo lang wacht een tweede Jera op antwoord; de eerste kan nog aan het starten zijn.
const WACHT: Duration = Duration::from_secs(15);
/// Zo lang mag een tweede over zijn vraag doen.
const VRAAG: Duration = Duration::from_secs(2);

pub enum Start {
    Eerste(Enkel),
    /// De Jera die al draait, deed wat hier gevraagd werd.
    Overgenomen,
    GeenAntwoord,
}

/// Wat de eerste Jera vasthoudt. Leeg als de map geen slot of socket aankan: dan start Jera gewoon.
/// Rust geeft geen van beide door aan een programma dat Jera start, en ook niet aan de nieuwe versie
/// waarmee de updater dit proces vervangt; die neemt het slot opnieuw.
pub struct Enkel {
    pub slot: Option<File>,
    pub luister: Option<UnixListener>,
}

/// Neemt het slot van de gegevensmap `map`, of geeft `mappen` aan de Jera die het heeft.
pub fn neem(map: &Path, mappen: &[PathBuf]) -> Start {
    neem_binnen(map, mappen, WACHT)
}

fn neem_binnen(map: &Path, mappen: &[PathBuf], wacht: Duration) -> Start {
    let socket = map.join("jera.sock");
    let begin = Instant::now();
    loop {
        let slot = std::fs::create_dir_all(map).and_then(|()| File::options().create(true).append(true).open(map.join("jera.slot")));
        let slot = match slot.map(|bestand| (bestand.try_lock(), bestand)) {
            Ok((Ok(()), bestand)) => Some(bestand),
            Ok((Err(TryLockError::WouldBlock), _)) => {
                let rest = wacht.saturating_sub(begin.elapsed());
                if rest.is_zero() {
                    return Start::GeenAntwoord;
                }
                if vraag(&socket, mappen, rest) {
                    return Start::Overgenomen;
                }
                // De eerste stopt net, of begint net: dan is het slot zo vrij, of luistert hij zo.
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Ok((Err(TryLockError::Error(fout)), _)) | Err(fout) => {
                noteer("start", &format!("slot: {fout}"));
                None
            }
        };
        // Zonder slot kan de socket van een ander zijn.
        let luister = slot.as_ref().and_then(|_| {
            // Een Jera die omviel, liet zijn socket staan.
            let _ = std::fs::remove_file(&socket);
            UnixListener::bind(&socket).map_err(|fout| noteer("start", &format!("socket: {fout}"))).ok()
        });
        return Start::Eerste(Enkel { slot, luister });
    }
}

/// Of de Jera die al draait antwoordde. Elk pad eindigt op een nul.
fn vraag(socket: &Path, mappen: &[PathBuf], wacht: Duration) -> bool {
    let bericht: Vec<u8> = mappen.iter().flat_map(|map| map.as_os_str().as_bytes().iter().copied().chain([0])).collect();
    let antwoord = UnixStream::connect(socket).and_then(|mut stroom| {
        stroom.set_read_timeout(Some(wacht))?;
        stroom.set_write_timeout(Some(wacht))?;
        stroom.write_all(&bericht)?;
        stroom.shutdown(std::net::Shutdown::Write)?;
        stroom.read_exact(&mut [0])
    });
    antwoord.is_ok()
}

/// Wat een tweede Jera vraagt.
pub struct Vraag {
    pub mappen: Vec<PathBuf>,
    stroom: UnixStream,
}

impl Vraag {
    /// De tweede kan stoppen. Zonder dit antwoord probeert hij het opnieuw.
    pub fn gedaan(mut self) {
        let _ = self.stroom.write_all(&[1]);
    }
}

/// Leest de vragen op een eigen draad.
pub fn volg(luister: UnixListener) -> flume::Receiver<Vraag> {
    let (stuur, vragen) = flume::unbounded();
    std::thread::spawn(move || {
        for stroom in luister.incoming() {
            let Ok(mut stroom) = stroom else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let mut bericht = Vec::new();
            if stroom.set_read_timeout(Some(VRAAG)).and_then(|()| stroom.read_to_end(&mut bericht)).is_err() {
                continue;
            }
            let mappen = bericht.split(|byte| *byte == 0).filter(|pad| !pad.is_empty());
            let mappen = mappen.map(|pad| PathBuf::from(OsStr::from_bytes(pad))).collect();
            if stuur.send(Vraag { mappen, stroom }).is_err() {
                break;
            }
        }
    });
    vragen
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kort, want een pad naar een socket mag hoogstens 104 tekens hebben.
    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        map
    }

    fn eerste(map: &Path) -> Enkel {
        match neem_binnen(map, &[], Duration::from_secs(5)) {
            Start::Eerste(enkel) => enkel,
            Start::Overgenomen | Start::GeenAntwoord => panic!("het slot is bezet"),
        }
    }

    #[test]
    fn tweede_geeft_zijn_mappen_door() {
        let map = proefmap("een");
        let mut enkel = eerste(&map);
        let vragen = volg(enkel.luister.take().unwrap());
        let mappen = vec![PathBuf::from("/a/met spatie"), PathBuf::from("/b/é\n")];
        std::thread::scope(|scope| {
            let tweede = scope.spawn(|| neem_binnen(&map, &mappen, Duration::from_secs(5)));
            let vraag = vragen.recv().unwrap();
            assert_eq!(vraag.mappen, mappen);
            vraag.gedaan();
            assert!(matches!(tweede.join().unwrap(), Start::Overgenomen));
        });
        std::fs::remove_dir_all(map).unwrap();
    }

    /// Wie geen antwoord geeft, houdt zijn slot. Stopt hij terwijl de tweede wacht, dan start die, ook
    /// als er nog een programma van de eerste draait.
    #[test]
    fn slot_komt_vrij_als_de_eerste_stopt() {
        let map = proefmap("vrij");
        let enkel = eerste(&map);
        assert!(matches!(neem_binnen(&map, &[], Duration::from_millis(300)), Start::GeenAntwoord));
        let mut kind = std::process::Command::new("/bin/sleep").arg("60").spawn().unwrap();
        std::thread::scope(|scope| {
            let tweede = scope.spawn(|| eerste(&map));
            std::thread::sleep(Duration::from_millis(200));
            drop(enkel);
            assert!(tweede.join().unwrap().luister.is_some());
        });
        kind.kill().unwrap();
        kind.wait().unwrap();
        std::fs::remove_dir_all(map).unwrap();
    }
}
