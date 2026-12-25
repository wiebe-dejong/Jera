//! Bestanden veilig bewaren en teruglezen. Schrijven gaat eerst ernaast en dan in één keer op zijn
//! plek, zodat er nooit een half bestand staat. Een kapot bestand gaat apart in plaats van weg.

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
};

use serde_json::Value;

use crate::logboek;

/// De kapotte bestanden die deze start apart gezet zijn, met hun nieuwe naam.
static KAPOT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Een slot dat ook na een panic in een andere thread nog open kan.
pub fn slot<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Zet `inhoud` in één keer op de plek van `pad`. Een link blijft een link, en de rechten van het
/// bestand dat er stond blijven staan. De map komt er als hij er nog niet is.
pub fn schrijf(pad: &Path, inhoud: &[u8]) -> io::Result<()> {
    static TELLER: AtomicU32 = AtomicU32::new(0);
    let pad = std::fs::canonicalize(pad).unwrap_or_else(|_| pad.to_path_buf());
    let map = pad.parent().ok_or(io::ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(map)?;
    let naam = pad.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy();
    let naast = map.join(format!(".{naam}.{}-{}.nieuw", std::process::id(), TELLER.fetch_add(1, Ordering::Relaxed)));
    let klaar = (|| {
        let mut bestand = std::fs::File::create_new(&naast)?;
        if let Ok(oud) = std::fs::metadata(&pad) {
            bestand.set_permissions(oud.permissions())?;
        }
        bestand.write_all(inhoud)?;
        bestand.sync_all()?;
        std::fs::rename(&naast, &pad)
    })();
    if klaar.is_err() {
        let _ = std::fs::remove_file(&naast);
    }
    klaar
}

/// Leest een JSON-bestand van Jera. Zonder bestand is het leeg. Een kapot bestand krijgt een andere
/// naam, zodat de volgende keer bewaren het niet overschrijft.
pub fn lees_json(pad: &Path) -> Value {
    let fout = match std::fs::read(pad) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(json) => return json,
            Err(fout) => fout.to_string(),
        },
        Err(fout) if fout.kind() == io::ErrorKind::NotFound => return Value::Null,
        Err(fout) => fout.to_string(),
    };
    zet_apart(pad, &fout);
    Value::Null
}

/// Geeft `pad` de naam `<naam>.kapot-<tijd>` en onthoudt dat voor het bericht in beeld.
pub fn zet_apart(pad: &Path, fout: &str) {
    let naam = pad.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let nieuw = pad.with_file_name(format!("{naam}.kapot-{}", chrono::Local::now().format("%Y%m%d-%H%M%S%3f")));
    match std::fs::rename(pad, &nieuw) {
        Ok(()) => {
            logboek::noteer("opslag", &format!("{naam} is kapot en staat apart: {fout}"));
            slot(&KAPOT).push(nieuw);
        }
        Err(ander) => logboek::noteer("opslag", &format!("{naam} is kapot ({fout}) en kan niet apart: {ander}")),
    }
}

/// De bestanden die deze start apart gezet zijn.
#[allow(dead_code)] // Het bericht in beeld komt met het onderdeel fouten.
pub fn kapot() -> Vec<PathBuf> {
    slot(&KAPOT).clone()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-opslag-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        std::fs::create_dir_all(&map).unwrap();
        map
    }

    #[test]
    fn schrijven_houdt_link_en_rechten() {
        let map = proefmap("schrijf");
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
        let map = proefmap("kapot");
        let pad = map.join("instellingen.json");
        assert_eq!(lees_json(&pad), Value::Null);
        std::fs::write(&pad, "{\"taal\": \"n").unwrap();
        assert_eq!(lees_json(&pad), Value::Null);
        assert!(!pad.exists());
        let apart = kapot().into_iter().find(|p| p.starts_with(&map)).unwrap();
        assert_eq!(std::fs::read_to_string(apart).unwrap(), "{\"taal\": \"n");
        std::fs::remove_dir_all(map).unwrap();
    }
}
