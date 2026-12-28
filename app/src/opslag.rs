use std::{
    collections::BTreeMap,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
};

use serde_json::Value;

use crate::logboek;

#[derive(Clone, PartialEq, Debug)]
pub struct Kapot {
    pub naam: String,
    pub pad: PathBuf,
    pub vorige_terug: bool,
}

static KAPOT: Mutex<Vec<Kapot>> = Mutex::new(Vec::new());

static OP_SLOT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

const MET_VORIGE: &str = "sessies.json";

const MET_DE_HAND: &str = "instellingen.json";

static GOED: Mutex<BTreeMap<PathBuf, (Value, bool)>> = Mutex::new(BTreeMap::new());

pub fn slot<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn schrijf(pad: &Path, inhoud: &[u8]) -> io::Result<()> {
    static TELLER: AtomicU32 = AtomicU32::new(0);
    let op_slot = |pad: &Path| match slot(&OP_SLOT).iter().any(|dicht| dicht == pad) {
        true => Err(io::Error::other("het bestand dat er staat was niet te lezen en blijft staan")),
        false => Ok(()),
    };
    op_slot(pad)?;
    let genoemd = pad;
    let pad = std::fs::canonicalize(pad).unwrap_or_else(|_| pad.to_path_buf());
    if met_de_hand(genoemd) {
        let kapot = std::fs::read(&pad).ok().and_then(|bytes| lijst(&bytes).err());
        if let Some(fout) = kapot {
            zet_apart(&pad, &fout);
            op_slot(&pad)?;
        }
    }
    let map = pad.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(map)?;
    let naam = pad.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy();
    let oud = match std::fs::OpenOptions::new().write(true).open(&pad) {
        Ok(oud) => Some(oud),
        Err(fout) if fout.kind() == io::ErrorKind::NotFound => None,
        Err(fout) => return Err(fout),
    };
    let naast = map.join(format!(".{naam}.{}-{}.nieuw", std::process::id(), TELLER.fetch_add(1, Ordering::Relaxed)));
    let klaar = (|| {
        let mut bestand = std::fs::File::create_new(&naast)?;
        if let Some(oud) = &oud {
            neem_kenmerken_over(&pad, &bestand);
            bestand.set_permissions(oud.metadata()?.permissions())?;
        }
        bestand.write_all(inhoud)?;
        bestand.sync_all()?;
        std::fs::rename(&naast, &pad)
    })();
    if klaar.is_err() {
        let _ = std::fs::remove_file(&naast);
    } else if met_de_hand(genoemd) {
        if let Ok(json) = lijst(inhoud) {
            slot(&GOED).insert(genoemd.to_path_buf(), (json, false));
        }
    }
    klaar
}

fn met_de_hand(pad: &Path) -> bool {
    pad.file_name().is_some_and(|naam| naam == MET_DE_HAND)
}

fn lijst(bytes: &[u8]) -> Result<Value, String> {
    let json: Value = serde_json::from_slice(bytes).map_err(|fout| fout.to_string())?;
    if json.is_object() { Ok(json) } else { Err("geen object".into()) }
}

pub struct Straks<T> {
    wacht: Mutex<Option<T>>,
    schrijft: Mutex<()>,
}

impl<T> Straks<T> {
    pub const fn new() -> Self {
        Self { wacht: Mutex::new(None), schrijft: Mutex::new(()) }
    }

    pub fn zet(&self, stand: T) -> bool {
        slot(&self.wacht).replace(stand).is_none()
    }

    pub fn schrijf(&self, doe: impl FnOnce(T)) {
        let _een = slot(&self.schrijft);
        let stand = slot(&self.wacht).take();
        if let Some(stand) = stand {
            doe(stand);
        }
    }
}

fn neem_kenmerken_over(van: &Path, naar: &std::fs::File) {
    use std::os::fd::AsRawFd;
    let Ok(van) = std::fs::File::open(van) else { return };
    unsafe {
        libc::fcopyfile(van.as_raw_fd(), naar.as_raw_fd(), std::ptr::null_mut(), libc::COPYFILE_ACL | libc::COPYFILE_XATTR);
    }
}

pub fn lees_json(pad: &Path) -> Value {
    let met_vorige = pad.file_name().is_some_and(|naam| naam == MET_VORIGE);
    let bytes = match std::fs::read(pad) {
        Ok(bytes) => bytes,
        Err(fout) if fout.kind() == io::ErrorKind::NotFound => return Value::Null,
        Err(fout) => {
            houd_dicht(pad, &fout.to_string());
            return Value::Null;
        }
    };
    slot(&OP_SLOT).retain(|dicht| dicht != pad);
    if met_de_hand(pad) {
        return lees_met_de_hand(pad, &bytes);
    }
    let fout = match serde_json::from_slice::<Value>(&bytes) {
        Ok(json) if !met_vorige || json.is_object() => {
            if met_vorige && json["tabs"].as_array().is_some_and(|tabs| !tabs.is_empty()) {
                if let Err(fout) = schrijf(&vorige(pad), &bytes) {
                    logboek::noteer("opslag", &format!("vorige versie bewaren: {fout}"));
                }
            }
            return json;
        }
        Ok(_) => "geen object".to_string(),
        Err(fout) => fout.to_string(),
    };
    zet_apart(pad, &fout);
    let terug = std::fs::read(vorige(pad)).ok().filter(|_| met_vorige);
    let Some(json) = terug.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) else { return Value::Null };
    if let Some(kapot) = slot(&KAPOT).iter_mut().rfind(|kapot| kapot.pad.parent() == pad.parent()) {
        kapot.vorige_terug = true;
    }
    json
}

fn lees_met_de_hand(pad: &Path, bytes: &[u8]) -> Value {
    let mut goed = slot(&GOED);
    let (goed, gemeld) = goed.entry(pad.to_path_buf()).or_default();
    match lijst(bytes) {
        Ok(json) => (*goed, *gemeld) = (json, false),
        Err(fout) => {
            if !std::mem::replace(gemeld, true) {
                logboek::noteer("opslag", &format!("{} is kapot en blijft staan: {fout}", naam(pad)));
                slot(&KAPOT).push(Kapot { naam: naam(pad), pad: pad.to_path_buf(), vorige_terug: false });
            }
        }
    }
    goed.clone()
}

fn vorige(pad: &Path) -> PathBuf {
    pad.with_extension("vorige.json")
}

pub fn zet_apart(pad: &Path, fout: &str) {
    let naam = naam(pad);
    let nieuw = pad.with_file_name(format!("{naam}.kapot-{}", chrono::Local::now().format("%Y%m%d-%H%M%S%3f")));
    match std::fs::rename(pad, &nieuw) {
        Ok(()) => {
            logboek::noteer("opslag", &format!("{naam} is kapot en staat apart: {fout}"));
            slot(&KAPOT).push(Kapot { naam, pad: nieuw, vorige_terug: false });
        }
        Err(ander) => houd_dicht(pad, &format!("{fout}; apart zetten: {ander}")),
    }
}

fn houd_dicht(pad: &Path, fout: &str) {
    let naam = naam(pad);
    logboek::noteer("opslag", &format!("{naam} is niet te lezen: {fout}"));
    let mut dicht = slot(&OP_SLOT);
    if !dicht.iter().any(|ander| ander == pad) {
        dicht.push(pad.to_path_buf());
        slot(&KAPOT).push(Kapot { naam, pad: pad.to_path_buf(), vorige_terug: false });
    }
}

fn naam(pad: &Path) -> String {
    pad.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn kapot() -> Vec<Kapot> {
    slot(&KAPOT).clone()
}

#[cfg(test)]
pub fn testmap(naam: &str) -> PathBuf {
    let map = std::env::temp_dir().join(format!("jera-{naam}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&map);
    std::fs::create_dir_all(&map).unwrap();
    map
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    #[test]
    fn schrijven_houdt_link_en_rechten() {
        let map = testmap("opslag-schrijf");
        let (echt, link) = (map.join("echt.sh"), map.join("link.sh"));
        std::fs::write(&echt, "oud").unwrap();
        std::fs::set_permissions(&echt, std::fs::Permissions::from_mode(0o750)).unwrap();
        symlink(&echt, &link).unwrap();
        schrijf(&link, b"nieuw").unwrap();
        assert_eq!(std::fs::read(&echt).unwrap(), b"nieuw");
        assert!(link.is_symlink());
        assert_eq!(std::fs::metadata(&echt).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(std::fs::read_dir(&map).unwrap().count(), 2, "er blijft niets naast staan");
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn kapot_bestand_blijft_bewaard() {
        let map = testmap("opslag-kapot");
        let pad = map.join("laptop.json");
        assert_eq!(lees_json(&pad), Value::Null);
        std::fs::write(&pad, "{\"taal\": \"n").unwrap();
        assert_eq!(lees_json(&pad), Value::Null);
        assert!(!pad.exists());
        let apart = kapot().into_iter().find(|k| k.pad.starts_with(&map)).unwrap();
        assert_eq!((apart.naam.as_str(), apart.vorige_terug), ("laptop.json", false));
        assert_eq!(std::fs::read_to_string(apart.pad).unwrap(), "{\"taal\": \"n");
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn instellingen_met_een_tikfout() {
        let map = testmap("opslag-hand");
        let echt = map.join("dotfiles.json");
        let pad = map.join("instellingen.json");
        symlink(&echt, &pad).unwrap();
        let apart = || {
            let namen = std::fs::read_dir(&map).unwrap().map(|b| b.unwrap().file_name().into_string().unwrap());
            namen.filter(|naam| naam.contains(".kapot-")).collect::<Vec<_>>()
        };
        std::fs::write(&echt, r#"{"taal":"nl"}"#).unwrap();
        let goed = lees_json(&pad);
        for tikfout in [r#"{"taal":"nl","laptop":"x",}"#, "", "[]"] {
            std::fs::write(&echt, tikfout).unwrap();
            assert_eq!(lees_json(&pad), goed, "{tikfout}");
            assert_eq!(std::fs::read_to_string(&pad).unwrap(), tikfout);
        }
        assert!(apart().is_empty());
        assert_eq!(kapot().iter().filter(|k| k.pad.starts_with(&map)).count(), 1, "een melding, niet bij elke lezing");
        std::fs::write(&echt, r#"{"taal":"en"}"#).unwrap();
        assert_eq!(lees_json(&pad)["taal"], "en");
        std::fs::write(&echt, "{\"taal\":").unwrap();
        let mut json = lees_json(&pad);
        json["iconen"] = "zed".into();
        schrijf(&pad, json.to_string().as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&echt).unwrap(), r#"{"taal":"en","iconen":"zed"}"#);
        assert!(pad.is_symlink());
        assert_eq!(std::fs::read_to_string(map.join(&apart()[0])).unwrap(), "{\"taal\":");
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn alleen_de_laatste_stand() {
        let (straks, op_schijf) = (Straks::new(), Mutex::new(Vec::new()));
        let schrijf = || {
            straks.schrijf(|stand: u32| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                slot(&op_schijf).push(stand);
            })
        };
        std::thread::scope(|scope| {
            for stand in 1..=100 {
                if straks.zet(stand) {
                    scope.spawn(schrijf);
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            straks.zet(101);
            schrijf();
            assert_eq!(slot(&op_schijf).last(), Some(&101));
        });
        let op_schijf = slot(&op_schijf);
        assert!(op_schijf.is_sorted() && op_schijf.last() == Some(&101), "{op_schijf:?}");
        assert!(op_schijf.len() < 50, "{}", op_schijf.len());
    }

    #[test]
    fn sessies_komen_terug_uit_de_vorige_versie() {
        let map = testmap("opslag-vorige");
        let pad = map.join("sessies.json");
        let goed = r#"{"actief":0,"tabs":[{"root":"/a"}]}"#;
        std::fs::write(&pad, goed).unwrap();
        lees_json(&pad);
        std::fs::write(&pad, r#"{"actief":0,"tabs":[]}"#).unwrap();
        lees_json(&pad);
        for stuk in ["", "null", "{\"tabs\":["] {
            std::fs::write(&pad, stuk).unwrap();
            assert_eq!(lees_json(&pad).to_string(), goed, "{stuk}");
        }
        assert_eq!(kapot().iter().filter(|k| k.pad.starts_with(&map) && k.vorige_terug).count(), 3);
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn onleesbaar_bestand_wordt_niet_overschreven() {
        let map = testmap("opslag-dicht");
        let pad = map.join("recent.json");
        std::fs::write(&pad, "[\"a\"]").unwrap();
        let rechten = |bits| std::fs::set_permissions(&pad, std::fs::Permissions::from_mode(bits)).unwrap();
        rechten(0o200);
        assert_eq!(lees_json(&pad), Value::Null);
        assert!(schrijf(&pad, b"[]").is_err());
        rechten(0o600);
        assert_eq!(lees_json(&pad), serde_json::json!(["a"]));
        schrijf(&pad, b"[]").unwrap();
        rechten(0o400);
        assert!(schrijf(&pad, b"[1]").is_err());
        assert_eq!(std::fs::read(&pad).unwrap(), b"[]");
        std::fs::remove_dir_all(map).unwrap();
    }
}
