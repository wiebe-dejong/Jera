use std::{
    ffi::CString,
    io::Write,
    panic::{AssertUnwindSafe, PanicHookInfo},
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde_json::{Value, json};

use crate::{claude, logboek, opslag, update::VERSIE};

const DIEP: usize = 40;
const MAX_NAAM: usize = 120;

#[derive(Clone, PartialEq, Debug)]
pub struct Gestopt {
    pub verslag: Option<String>,
}

fn bestand() -> PathBuf {
    crate::gegevens().join("crash.txt")
}

fn markering() -> PathBuf {
    crate::gegevens().join("loopt.json")
}

pub fn vang() {
    std::panic::set_hook(Box::new(|info| {
        let (kop, spoor) = verslag(info);
        let verslag = format!("{kop}, {}\n{spoor}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        eprintln!("{verslag}");
        if let Ok(mut bestand) = logboek::open_eigen(&bestand(), false) {
            let _ = bestand.write_all(verslag.as_bytes());
        }
        logboek::noteer("panic", &format!("{kop}\n{spoor}"));
    }));
}

fn verslag(info: &PanicHookInfo) -> (String, String) {
    let wat = info.payload();
    let wat = wat.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| wat.downcast_ref::<String>().cloned());
    let plek = info.location().map(|p| format!("{}:{}", kort(p.file()), p.line())).unwrap_or_default();
    let draad = std::thread::current().name().unwrap_or("?").to_string();
    let spoor = functies(&std::backtrace::Backtrace::force_capture().to_string());
    let kop = format!("{} op {plek}, thread {draad}, versie {VERSIE}", zonder_inhoud(&wat.unwrap_or_default()));
    (logboek::schoon(&kop), logboek::schoon(&spoor))
}

fn kort(pad: &str) -> &str {
    match pad.split_once("/registry/src/") {
        Some((_, rest)) => rest.split_once('/').map_or(rest, |(_, rest)| rest),
        None => pad,
    }
}

fn zonder_inhoud(wat: &str) -> String {
    let mut wat = wat.to_string();
    for merk in ["; it is inside", " of `", "left:", " when slicing `"] {
        if let Some(i) = wat.find(merk) {
            wat.truncate(i + merk.len());
            wat.push_str(" ***");
        }
    }
    wat
}

fn functies(spoor: &str) -> String {
    let namen = spoor.lines().filter_map(|regel| {
        let (nummer, naam) = regel.trim_start().split_once(": ")?;
        nummer.parse::<u32>().ok().map(|_| naam.trim())
    });
    let eigen = ["std::", "core::", "alloc::", "rust_", "pthread_", "jera::crash::", "unknown>"];
    namen
        .filter(|naam| !eigen.iter().any(|begin| naam.trim_start_matches(['<', '_']).starts_with(begin)))
        .map(|naam| naam.chars().take(MAX_NAAM).collect::<String>())
        .take(DIEP)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn veilig<T>(werk: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(AssertUnwindSafe(werk)).ok()
}

pub fn begin() -> Option<Gestopt> {
    let gestopt = vorige(&markering(), &bestand());
    let pid = std::process::id();
    let nu = json!({ "pid": pid, "begin": claude::proces(pid).map(|p| p.start), "opgestart": opgestart(), "versie": VERSIE });
    if let Err(fout) = opslag::schrijf(&markering(), nu.to_string().as_bytes()) {
        logboek::noteer("start", &format!("markering: {fout}"));
    }
    if let Some(gestopt) = &gestopt {
        let waar = if gestopt.verslag.is_some() { "zie de panic hiervoor" } else { "buiten Rust" };
        logboek::noteer("start", &format!("de vorige keer stopte Jera onverwacht, {waar}"));
    }
    gestopt
}

pub fn einde() {
    let _ = std::fs::remove_file(markering());
}

fn vorige(markering: &Path, crash: &Path) -> Option<Gestopt> {
    let json: Value = serde_json::from_slice(&std::fs::read(markering).ok()?).ok()?;
    if json["opgestart"].as_str() != opgestart().as_deref() {
        return None;
    }
    let pid = u32::try_from(json["pid"].as_u64()?).ok()?;
    if claude::proces(pid).is_some_and(|p| json["begin"] == json!(p.start)) {
        return None;
    }
    let sinds = gewijzigd(markering)?;
    let verslag = std::fs::read_to_string(crash).ok().filter(|_| gewijzigd(crash).is_some_and(|w| w >= sinds));
    Some(Gestopt { verslag })
}

fn gewijzigd(pad: &Path) -> Option<SystemTime> {
    std::fs::metadata(pad).and_then(|m| m.modified()).ok()
}

pub fn rapport_van_macos() -> PathBuf {
    let map = crate::thuis().join("Library/Logs/DiagnosticReports");
    let van_jera = |pad: &PathBuf| pad.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("jera-"));
    let rapporten = std::fs::read_dir(&map).into_iter().flatten().flatten().map(|r| r.path()).filter(van_jera);
    rapporten.max_by_key(|pad| gewijzigd(pad)).unwrap_or(map)
}

fn opgestart() -> Option<String> {
    sysctl("kern.bootsessionuuid")
}

pub fn sysctl(naam: &str) -> Option<String> {
    let naam = CString::new(naam).ok()?;
    let mut tekst = [0u8; 256];
    let mut lang = tekst.len();
    let klaar = unsafe { libc::sysctlbyname(naam.as_ptr(), tekst.as_mut_ptr().cast(), &mut lang, std::ptr::null_mut(), 0) };
    if klaar != 0 {
        return None;
    }
    let tekst = String::from_utf8_lossy(tekst.get(..lang)?);
    Some(tekst.trim_end_matches('\0').trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(feature = "schermafdruk")]
pub fn proef(cx: &mut gpui_kit::App) {
    let waar = std::env::var("JERA_SHOT_CRASH").unwrap_or_default();
    let actie = std::env::var("JERA_SHOT_ACTIE").ok();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_secs(4)).await;
        if let Some(actie) = actie {
            let actie = if actie.contains("::") { actie } else { format!("jera::{actie}") };
            cx.update(|cx| match cx.build_action(&actie, None) {
                Ok(actie) => cx.dispatch_action(actie.as_ref()),
                Err(fout) => eprintln!("JERA_SHOT_ACTIE: {fout}"),
            });
        }
        match waar.as_str() {
            "main" => panic!("proef op de main thread"),
            "achtergrond" => cx.background_executor().spawn(async { panic!("proef op de achtergrond") }).await,
            "draad" => drop(std::thread::spawn(|| panic!("proef in een thread")).join()),
            "buiten" => std::process::abort(),
            _ => {}
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alleen_de_namen_van_functies() {
        let spoor = "   0: std::backtrace::Backtrace::create\n             at /rustc/abc/library/std/src/backtrace.rs:331:13\n   1: jera::crash::verslag\n   2: core::panicking::panic\n   3: jera::git::lees\n             at /Users/sam/jera/app/src/git.rs:12:5\n   4: jera::main\n";
        assert_eq!(functies(spoor), "jera::git::lees\njera::main");
        assert_eq!(kort("/Users/sam/.cargo/registry/src/index-1/gpui-1.0/src/app.rs"), "gpui-1.0/src/app.rs");
    }

    #[test]
    fn geen_tekst_uit_de_terminal() {
        for wat in [
            "byte index 1 is not a char boundary; it is inside 'é' (bytes 0..2) of `één geheim`",
            "assertion `left == right` failed\n  left: \"geheim\"\n right: \"x\"",
            "byte index 9 is out of bounds of `geheim`",
        ] {
            assert!(!zonder_inhoud(wat).contains("geheim"), "{wat}");
        }
        assert_eq!(zonder_inhoud("index out of bounds: the len is 0"), "index out of bounds: the len is 0");
    }

    #[test]
    fn alleen_een_echte_crash_telt() {
        let map = std::env::temp_dir().join(format!("jera-crash-{}", std::process::id()));
        std::fs::create_dir_all(&map).unwrap();
        let (markering, crash) = (map.join("loopt.json"), map.join("crash.txt"));
        assert_eq!(vorige(&markering, &crash), None);
        let mut kind = std::process::Command::new("/usr/bin/true").spawn().unwrap();
        let weg = kind.id();
        kind.wait().unwrap();
        std::fs::write(&crash, "panic").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let begin = claude::proces(std::process::id()).unwrap().start;
        let zet = |pid: u32, begin: Value, boot: Option<String>| {
            std::fs::write(&markering, json!({ "pid": pid, "begin": begin, "opgestart": boot }).to_string()).unwrap();
        };
        zet(weg, json!(begin), opgestart());
        assert_eq!(vorige(&markering, &crash), Some(Gestopt { verslag: None }));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&crash, "panic").unwrap();
        assert_eq!(vorige(&markering, &crash), Some(Gestopt { verslag: Some("panic".into()) }));
        zet(weg, json!(begin), Some("een andere keer".into()));
        assert_eq!(vorige(&markering, &crash), None);
        zet(std::process::id(), json!(begin), opgestart());
        assert_eq!(vorige(&markering, &crash), None);
        for ander in [json!((begin.0 - 1, begin.1)), Value::Null] {
            zet(std::process::id(), ander, opgestart());
            assert_eq!(vorige(&markering, &crash), Some(Gestopt { verslag: None }), "het pid is nu van een ander proces");
        }
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn veilig_overleeft_een_panic() {
        assert_eq!(veilig(|| 3), Some(3));
        assert_eq!(veilig(|| -> u8 { std::hint::black_box(None).unwrap() }), None);
    }
}
