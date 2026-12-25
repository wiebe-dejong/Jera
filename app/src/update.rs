//! De updater. Jera haalt op de achtergrond de nieuwste release bij GitHub, controleert die en zet
//! het pakket klaar in de gegevensmap (`update/`). Bij de volgende start, voor het venster opent,
//! wisselt Jera.app in één keer met de nieuwe; de oude blijft ernaast staan in `.Jera-update` en
//! komt terug als de nieuwe niet tot een venster komt. `app/uitbrengen.sh` brengt een versie uit,
//! het stuk in beeld staat in `venster/update_regel.rs`.

use std::{
    fs::{self, File},
    io,
    os::unix::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime},
};

use gpui_kit::{App, ClipboardItem};
use self_update::backends::github::{Update, UpdateBuilder};
use serde_json::json;

use crate::{logboek::noteer, opslag};

#[path = "venster/update_regel.rs"]
pub mod regel;

/// De versie van deze build, uit `Cargo.toml`.
pub const VERSIE: &str = env!("CARGO_PKG_VERSION");

/// De publieke helft van de sleutel waarmee `uitbrengen.sh` een release ondertekent.
const SLEUTEL: self_update::VerifyingKey = *include_bytes!("../update.pub");
const WIJZIGINGEN: &str = include_str!("../../CHANGELOG.md");
/// Voor wie Jera op een plek heeft waar hij zichzelf niet kan vervangen.
const INSTALLEER: &str = "curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh";

/// Hoe lang de vraag naar de nieuwste versie mag duren.
const VRAAG: Duration = Duration::from_secs(20);
/// Hoe lang het ophalen mag duren; ook over een trage lijn komt het pakket binnen.
const OPHALEN: Duration = Duration::from_secs(30 * 60);
/// Zo vaak kijkt Jera of er een nieuwe versie is.
const ELKE: Duration = Duration::from_secs(4 * 60 * 60);
/// Zo snel weer, als het vragen niet lukte.
const NOG_EENS: Duration = Duration::from_secs(15 * 60);
/// Zo lang mag een nieuwe build erover doen om zijn versie te noemen. De eerste keer kijkt macOS hem na.
const START: Duration = Duration::from_secs(30);
/// Zo lang moet het venster openstaan voor een nieuwe versie goed is.
const GOED_NA: Duration = Duration::from_secs(3);
/// Na zoveel starts zonder venster komt de vorige versie terug.
const STARTS: u64 = 2;
/// Zoveel ruimte moet er vrij zijn voor het pakket en de uitgepakte app.
const RUIMTE: u64 = 150 << 20;

#[derive(Clone, PartialEq, Debug)]
pub enum Staat {
    Rust,
    /// Het percentage, als de server zegt hoe groot het pakket is.
    Ophalen(String, Option<u8>),
    Klaar(String),
    Mislukt(String, Waarom),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Waarom {
    Verbinding,
    Vol,
    Rechten,
    AlleenLezen,
    Handtekening,
    StartNiet,
    Anders,
}

/// Wat er in beeld staat.
struct Beeld {
    staat: Staat,
    /// Een mislukking die ik wegklikte, komt niet vanzelf terug.
    weg: Option<Staat>,
    /// De versies waarvan ik de notities nog niet zag, met wat erin staat.
    nieuws: Vec<(String, Vec<Regel>)>,
}

static BEELD: Mutex<Beeld> = Mutex::new(Beeld { staat: Staat::Rust, weg: None, nieuws: Vec::new() });
/// Wekt het venster na een nieuwe staat, en de achtergrond na een klik op opnieuw.
static TEKEN: OnceLock<flume::Sender<()>> = OnceLock::new();
static OPNIEUW: OnceLock<flume::Sender<()>> = OnceLock::new();

pub fn staat() -> Staat {
    opslag::slot(&BEELD).staat.clone()
}

impl Beeld {
    /// Geeft of er iets veranderde.
    fn naar(&mut self, staat: Staat) -> bool {
        let staat = if self.weg.as_ref() == Some(&staat) { Staat::Rust } else { staat };
        std::mem::replace(&mut self.staat, staat.clone()) != staat
    }
}

fn zet(staat: Staat) {
    if !opslag::slot(&BEELD).naar(staat) {
        return;
    }
    if let Some(teken) = TEKEN.get() {
        let _ = teken.send(());
    }
}

/// Of deze build zichzelf bijwerkt: de test-Jera en een build met `JERA_GEGEVENS` niet.
pub fn aan() -> bool {
    #[cfg(feature = "updateproef")]
    return proef::bron().is_some() && crate::proefmap().is_some();
    #[cfg(not(feature = "updateproef"))]
    return !cfg!(debug_assertions) && crate::proefmap().is_none();
}

/// De versie die deze build noemt.
pub fn versie() -> &'static str {
    #[cfg(feature = "updateproef")]
    return proef::versie();
    #[cfg(not(feature = "updateproef"))]
    return VERSIE;
}

/// Of `versie` hoger is dan `dan`. Wat geen versie is, telt als niet hoger.
fn hoger(versie: &str, dan: &str) -> bool {
    self_update::version::bump_is_greater(dan, versie).unwrap_or(false)
}

fn pakket(versie: &str) -> String {
    format!("jera-{versie}-aarch64-apple-darwin.tar.gz")
}

fn map() -> PathBuf {
    crate::gegevens().join("update")
}

/// De Jera.app waarin deze build draait.
fn bundel() -> Option<PathBuf> {
    let exe = fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    let app = exe.ancestors().nth(3)?;
    app.extension().is_some_and(|e| e == "app").then(|| app.to_path_buf())
}

/// De map naast de app, op hetzelfde volume, voor de nieuwe en de vorige versie.
fn naast(app: &Path) -> PathBuf {
    app.with_file_name(".Jera-update")
}

/// Wat de updater onthoudt, in `update/stand.json`.
#[derive(Default, Debug, PartialEq)]
struct Stand {
    /// De versie waarvan het pakket klaarstaat.
    klaar: Option<String>,
    /// De versie die net geplaatst is en nog geen venster opende.
    proef: Option<Proef>,
    /// De versie die niet startte. Die komt er niet nog eens op.
    overslaan: Option<String>,
    /// De versie die net teruggedraaid is, voor het bericht in beeld.
    terug: Option<String>,
    /// De laatste versie waarvan ik de notities zag.
    gezien: Option<String>,
}

#[derive(Debug, PartialEq)]
struct Proef {
    versie: String,
    vorige: String,
    starts: u64,
}

impl Stand {
    fn lees() -> Self {
        Self::uit(&opslag::lees_json(&map().join("stand.json")))
    }

    fn uit(json: &serde_json::Value) -> Self {
        let tekst = |v: &serde_json::Value| v.as_str().map(String::from);
        let proef = &json["proef"];
        Self {
            klaar: tekst(&json["klaar"]),
            proef: tekst(&proef["versie"]).zip(tekst(&proef["vorige"])).map(|(versie, vorige)| Proef {
                versie,
                vorige,
                starts: proef["starts"].as_u64().unwrap_or_default(),
            }),
            overslaan: tekst(&json["overslaan"]),
            terug: tekst(&json["terug"]),
            gezien: tekst(&json["gezien"]),
        }
    }

    fn json(&self) -> serde_json::Value {
        let proef = self.proef.as_ref().map(|p| json!({ "versie": p.versie, "vorige": p.vorige, "starts": p.starts }));
        json!({ "klaar": self.klaar, "proef": proef, "overslaan": self.overslaan, "terug": self.terug, "gezien": self.gezien })
    }
}

/// Verandert de stand op schijf. Het venster en de achtergrond doen dat allebei.
fn wijzig(doe: impl FnOnce(&mut Stand)) -> io::Result<()> {
    static SLOT: Mutex<()> = Mutex::new(());
    let _slot = opslag::slot(&SLOT);
    let mut stand = Stand::lees();
    doe(&mut stand);
    let klaar = opslag::schrijf(&map().join("stand.json"), stand.json().to_string().as_bytes());
    if let Err(fout) = &klaar {
        noteer("update", &format!("stand bewaren: {fout}"));
    }
    klaar
}

/// Eén Jera tegelijk haalt op of plaatst. Het slot gaat vanzelf open als Jera stopt.
fn slot() -> Option<File> {
    fs::create_dir_all(map()).ok()?;
    let bestand = File::options().create(true).append(true).open(map().join("slot")).ok()?;
    bestand.try_lock().ok()?;
    Some(bestand)
}

// ---- Bij de start, voor het venster ----

/// Plaatst de versie die klaarstaat en start die, of zet de vorige terug als de nieuwe niet tot een
/// venster kwam. Er is nog geen sessie die een herstart kan breken.
pub fn bij_start() {
    if !aan() {
        return;
    }
    // Ook een panic in de updater mag de start niet tegenhouden.
    if std::panic::catch_unwind(voor_het_venster).unwrap_or(false) {
        // Keert alleen terug als het starten mislukt; dan draait deze versie door.
        let Err(fout) = self_update::restart::restart();
        noteer("update", &format!("herstart: {fout}"));
    }
    #[cfg(feature = "updateproef")]
    proef::zonder_venster();
}

/// Geeft of er nu een andere versie op de plek van deze staat.
fn voor_het_venster() -> bool {
    zoek_nieuws();
    let (Some(app), Some(_slot)) = (bundel(), slot()) else { return false };
    let stand = Stand::lees();
    if let Some(versie) = stand.terug {
        zet(Staat::Mislukt(versie, Waarom::StartNiet));
        let _ = wijzig(|stand| stand.terug = None);
    }
    if let Some(proef) = stand.proef.filter(|proef| proef.versie == versie()) {
        if proef.starts >= STARTS {
            return zet_terug(&app, &proef.vorige);
        }
        let _ = wijzig(|stand| stand.proef = Some(Proef { starts: proef.starts + 1, ..proef }));
        return false;
    }
    let Some(nieuw) = stand.klaar else { return false };
    if !hoger(&nieuw, versie()) {
        let _ = wijzig(|stand| stand.klaar = None);
        let _ = fs::remove_dir_all(map().join("pakket"));
        return false;
    }
    match plaats(&app, &nieuw) {
        Ok(()) => {
            noteer("update", &format!("{} vervangen door {nieuw}", versie()));
            let _ = fs::remove_dir_all(map().join("pakket"));
            true
        }
        Err((waarom, fout)) => {
            mislukt(&nieuw, waarom, &fout);
            false
        }
    }
}

fn mislukt(versie: &str, waarom: Waarom, fout: &str) {
    noteer("update", &format!("{versie}: {fout}"));
    if matches!(waarom, Waarom::Handtekening | Waarom::StartNiet) {
        let _ = wijzig(|stand| {
            stand.klaar.take_if(|klaar| klaar == versie);
            if waarom == Waarom::StartNiet {
                stand.overslaan = Some(versie.into());
            }
        });
    }
    zet(Staat::Mislukt(versie.into(), waarom));
}

type Fout = (Waarom, String);

/// Pakt het pakket uit naast de app, controleert het opnieuw en wisselt. Tot de wissel blijft de app
/// staan zoals hij is.
fn plaats(app: &Path, nieuw: &str) -> Result<(), Fout> {
    let bestand = map().join("pakket").join(pakket(nieuw));
    self_update::verify_signature(&bestand, &[sleutel()]).map_err(|fout| (Waarom::Handtekening, fout.to_string()))?;
    kan_vervangen(app)?;
    let naast = naast(app);
    let (vers, vorige) = (naast.join("nieuw"), naast.join("vorige"));
    let plaatsen = |fout: io::Error| (soort(&fout, Waarom::Anders), fout.to_string());
    leeg(&vers).map_err(plaatsen)?;
    self_update::Extract::from_source(&bestand).extract_into(&vers).map_err(|fout| (waarom(&fout), fout.to_string()))?;
    noemt_versie(&vers.join("Jera.app"), nieuw)?;
    // De nieuwe gaat eerst op de plek van de reserve. Zo zet één wissel meteen de oude daar neer.
    match fs::remove_dir_all(&vorige) {
        Err(fout) if fout.kind() != io::ErrorKind::NotFound => return Err(plaatsen(fout)),
        _ => fs::rename(&vers, &vorige).map_err(plaatsen)?,
    }
    let proef = Proef { versie: nieuw.into(), vorige: versie().into(), starts: 0 };
    // Zonder deze stand kan Jera straks niet terug.
    wijzig(|stand| (stand.klaar, stand.proef) = (None, Some(proef))).map_err(plaatsen)?;
    wissel(&vorige.join("Jera.app"), app).map_err(|fout| {
        let _ = wijzig(|stand| (stand.klaar, stand.proef) = (Some(nieuw.into()), None));
        plaatsen(fout)
    })
}

fn zet_terug(app: &Path, vorige: &str) -> bool {
    let reserve = naast(app).join("vorige/Jera.app");
    let gelukt = noemt_versie(&reserve, vorige).and_then(|()| wissel(&reserve, app).map_err(|fout| (Waarom::Anders, fout.to_string())));
    noteer("update", &match &gelukt {
        Ok(()) => format!("{} startte niet, terug naar {vorige}", versie()),
        Err((_, fout)) => format!("{} startte niet, en terug naar {vorige} lukt niet: {fout}", versie()),
    });
    let _ = wijzig(|stand| {
        stand.proef = None;
        if gelukt.is_ok() {
            stand.klaar = None;
            stand.overslaan = Some(versie().into());
            stand.terug = Some(versie().into());
        }
    });
    gelukt.is_ok()
}

/// Verwisselt twee mappen in één keer. Kan het volume dat niet, dan in twee stappen, met herstel.
fn wissel(nieuw: &Path, app: &Path) -> io::Result<()> {
    let pad = |pad: &Path| std::ffi::CString::new(pad.as_os_str().as_bytes()).map_err(io::Error::from);
    let (a, b) = (pad(nieuw)?, pad(app)?);
    // Veilig: twee geldige paden die met een nul eindigen.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    wissel_in_stappen(nieuw, app)
}

fn wissel_in_stappen(nieuw: &Path, app: &Path) -> io::Result<()> {
    let opzij = nieuw.with_extension("opzij");
    fs::rename(app, &opzij)?;
    if let Err(fout) = fs::rename(nieuw, app) {
        fs::rename(&opzij, app)?;
        return Err(fout);
    }
    fs::rename(&opzij, nieuw)
}

fn leeg(map: &Path) -> io::Result<()> {
    match fs::remove_dir_all(map) {
        Err(fout) if fout.kind() != io::ErrorKind::NotFound => Err(fout),
        _ => fs::create_dir_all(map),
    }
}

/// Start de build in `app` met `--version` en kijkt of hij `versie` noemt.
fn noemt_versie(app: &Path, versie: &str) -> Result<(), Fout> {
    let fout = |tekst: String| (Waarom::StartNiet, format!("de build start niet: {tekst}"));
    let mut kind = Command::new(app.join("Contents/MacOS/Jera"))
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| fout(e.to_string()))?;
    let begin = Instant::now();
    while matches!(kind.try_wait(), Ok(None)) {
        if begin.elapsed() > START {
            let _ = kind.kill();
            let _ = kind.wait();
            return Err(fout("geen antwoord".into()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let uit = kind.wait_with_output().map_err(|e| fout(e.to_string()))?;
    let noemt = String::from_utf8_lossy(&uit.stdout).trim().to_string();
    if uit.status.success() && noemt == versie { Ok(()) } else { Err(fout(format!("{}, noemt {noemt:?}", uit.status))) }
}

/// Of Jera de app op deze plek mag vervangen, en of er ruimte voor is.
fn kan_vervangen(app: &Path) -> Result<(), Fout> {
    let ouder = app.parent().unwrap_or(app);
    for plek in [ouder, app] {
        let pad = std::ffi::CString::new(plek.as_os_str().as_bytes()).map_err(|fout| (Waarom::Anders, fout.to_string()))?;
        // Veilig: een geldig pad dat met een nul eindigt.
        if unsafe { libc::access(pad.as_ptr(), libc::W_OK) } != 0 {
            let fout = io::Error::last_os_error();
            return Err((soort(&fout, Waarom::Rechten), format!("{}: {fout}", plek.display())));
        }
    }
    for plek in [ouder, &map()] {
        if vrij(plek).is_some_and(|vrij| vrij < RUIMTE) {
            return Err((Waarom::Vol, format!("te weinig ruimte bij {}", plek.display())));
        }
    }
    Ok(())
}

/// De vrije ruimte op het volume van `map`, in bytes.
fn vrij(map: &Path) -> Option<u64> {
    let pad = std::ffi::CString::new(map.as_os_str().as_bytes()).ok()?;
    let mut stand = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // Veilig: een geldig pad, en `stand` wordt alleen gelezen als statfs hem vulde.
    unsafe { (libc::statfs(pad.as_ptr(), stand.as_mut_ptr()) == 0).then(|| stand.assume_init()) }
        .map(|stand| stand.f_bavail * u64::from(stand.f_bsize))
}

fn soort(fout: &io::Error, anders: Waarom) -> Waarom {
    match fout.raw_os_error() {
        Some(libc::ENOSPC | libc::EDQUOT) => Waarom::Vol,
        Some(libc::EACCES | libc::EPERM) => Waarom::Rechten,
        Some(libc::EROFS) => Waarom::AlleenLezen,
        _ => anders,
    }
}

fn waarom(fout: &self_update::Error) -> Waarom {
    use self_update::Error;
    match fout {
        // Een verbinding die halverwege wegvalt, komt ook als leesfout binnen.
        Error::Io(fout) => soort(fout, Waarom::Verbinding),
        Error::Transport(_) | Error::RateLimited { .. } | Error::HttpStatus { .. } | Error::NotFound { .. } | Error::Unauthorized { .. } => {
            Waarom::Verbinding
        }
        Error::ChecksumMismatch { .. } | Error::Signature(_) | Error::NoSignatures(_) | Error::ArchiveVerificationRejected { .. } => {
            Waarom::Handtekening
        }
        Error::VerificationRejected { .. } => Waarom::StartNiet,
        _ => Waarom::Anders,
    }
}

// ---- Met het venster open ----

/// Het venster staat open: deze versie is goed, en vanaf nu kijkt Jera of er een nieuwere is.
pub fn venster_open(cx: &mut App) {
    if !aan() {
        return;
    }
    let (teken, tekens) = flume::unbounded();
    let (opnieuw, vragen) = flume::unbounded();
    let _ = TEKEN.set(teken);
    let _ = OPNIEUW.set(opnieuw);
    // Wie meteen weer afsluit, had ook een venster.
    cx.on_app_quit(|_| {
        goed();
        async {}
    })
    .detach();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(GOED_NA).await;
        cx.background_executor().spawn(async { goed() }).await;
        while tekens.recv_async().await.is_ok() {
            cx.update(|cx| cx.refresh_windows());
        }
    })
    .detach();
    if let Some(app) = bundel() {
        std::thread::spawn(move || volg(&app, &vragen));
    }
}

fn goed() {
    if Stand::lees().proef.is_some_and(|proef| proef.versie == versie()) {
        let _ = wijzig(|stand| stand.proef = None);
    }
}

fn volg(app: &Path, vragen: &flume::Receiver<()>) {
    // Wat er bij de start misging blijft staan, tot ik opnieuw kies of tot de volgende keer.
    let mut wacht = if staat() == Staat::Rust { Duration::ZERO } else { ELKE };
    loop {
        let tot = SystemTime::now() + wacht;
        let mut gevraagd = false;
        // In stukken, op de klok: in de slaapstand telt een lange wachttijd niet door.
        while !gevraagd && let Ok(rest) = tot.duration_since(SystemTime::now()) {
            match vragen.recv_timeout(rest.min(Duration::from_secs(60))) {
                Ok(()) => gevraagd = true,
                Err(flume::RecvTimeoutError::Timeout) => {}
                Err(flume::RecvTimeoutError::Disconnected) => return,
            }
        }
        let klaar = std::panic::catch_unwind(|| kijk(app, gevraagd)).unwrap_or(false);
        // Bezig blijft alleen staan zolang er iets gebeurt, ook na een panic of als een andere Jera ophaalt.
        if let Staat::Ophalen(versie, _) = staat() {
            zet(Staat::Mislukt(versie, Waarom::Anders));
        }
        wacht = if klaar { ELKE } else { NOG_EENS };
    }
}

/// Kijkt of er een nieuwere versie is en zet die klaar. Onwaar als het vragen niet lukte.
fn kijk(app: &Path, gevraagd: bool) -> bool {
    let Some(_slot) = slot() else { return false };
    let stand = Stand::lees();
    let klaar = stand.klaar.filter(|klaar| hoger(klaar, versie()) && map().join("pakket").join(pakket(klaar)).is_file());
    if let Some(klaar) = &klaar {
        zet(Staat::Klaar(klaar.clone()));
    }
    // De nieuwste release vraagt Jera op `releases/latest`, waar ook het installatiescript
    // vandaan komt. De lijst met alle releases loopt bij GitHub soms minuten achter.
    let nieuwste = match updater(VRAAG).build().and_then(|updater| updater.get_latest_release()) {
        Ok(releases) => releases.latest().map(|release| release.version().to_string()),
        Err(fout) => {
            noteer("update", &format!("vragen: {fout}"));
            // Zonder internet is er niets te melden, tenzij ik er net om vroeg.
            if gevraagd && let Staat::Ophalen(versie, _) = staat() {
                zet(Staat::Mislukt(versie, Waarom::Verbinding));
            }
            return false;
        }
    };
    let Some(nieuw) = nieuwste.filter(|nieuw| hoger(nieuw, klaar.as_deref().unwrap_or(versie())) && stand.overslaan.as_ref() != Some(nieuw)) else {
        if klaar.is_none() {
            zet(Staat::Rust);
        }
        return true;
    };
    match kan_vervangen(app).and_then(|()| haal(&nieuw)) {
        Ok(()) => zet(Staat::Klaar(nieuw)),
        Err((waarom, fout)) => {
            // Ook als een andere fout het gevolg is van een volle schijf.
            let vol = vrij(&map()).is_some_and(|vrij| vrij < RUIMTE / 4);
            mislukt(&nieuw, if vol { Waarom::Vol } else { waarom }, &fout);
        }
    }
    true
}

/// Haalt het pakket van `nieuw` op. Pas als het controlegetal en de handtekening kloppen en de build
/// hier draait, staat het klaar.
fn haal(nieuw: &str) -> Result<(), Fout> {
    zet(Staat::Ophalen(nieuw.into(), None));
    let klaarzetten = |fout: io::Error| (soort(&fout, Waarom::Anders), fout.to_string());
    let (uitgepakt, klaar) = (map().join("uitgepakt"), map().join("pakket"));
    leeg(&uitgepakt).map_err(klaarzetten)?;
    fs::create_dir_all(&klaar).map_err(klaarzetten)?;
    let (naam, voor, doel) = (pakket(nieuw), nieuw.to_string(), klaar.join(pakket(nieuw)));
    let mut updater = updater(OPHALEN);
    updater
        .release_tag(format!("v{nieuw}"))
        .bundle_install_path(uitgepakt.join("Jera.app"))
        .progress_callback(move |binnen, totaal| {
            let deel = totaal.map(|totaal| (binnen * 100 / totaal.max(1)).min(100) as u8);
            zet(Staat::Ophalen(voor.clone(), deel));
        })
        // De naam telt mee in de handtekening, dus een ouder pakket kan zich niet voordoen als dit.
        .verify_archive(move |bestand: &Path| {
            if bestand.file_name().is_none_or(|n| *n != *naam) {
                return Err(self_update::Error::archive_verification_rejected("het pakket heet anders"));
            }
            fs::copy(bestand, &doel)?;
            Ok(())
        });
    let gehaald = updater.build().and_then(|updater| updater.update()).map_err(|fout| (waarom(&fout), fout.to_string()));
    let gehaald = gehaald.and_then(|_| noemt_versie(&uitgepakt.join("Jera.app"), nieuw));
    let _ = fs::remove_dir_all(&uitgepakt);
    let klaargezet = gehaald.and_then(|()| wijzig(|stand| stand.klaar = Some(nieuw.into())).map_err(klaarzetten));
    // Alleen het pakket dat klaarstaat blijft: een ouder of een half pakket gaat weg.
    let blijft = Stand::lees().klaar.map(|klaar| pakket(&klaar));
    for ander in fs::read_dir(&klaar).into_iter().flatten().flatten() {
        if blijft.as_ref().is_none_or(|blijft| ander.file_name() != **blijft) {
            let _ = fs::remove_file(ander.path());
        }
    }
    klaargezet
}

/// De release van `uitbrengen.sh` bij GitHub, met de handtekening en het controlegetal gecontroleerd.
fn updater(wacht: Duration) -> UpdateBuilder {
    let mut updater = Update::configure();
    updater
        .repo_owner("wiebe-dejong")
        .repo_name("Jera")
        .bin_name("jera")
        .current_version(versie())
        .bundle_path_in_archive("Jera.app")
        // `haal` noemt de echte plek; zonder vraagt self_update om een app om deze build heen.
        .bundle_install_path(map().join("uitgepakt/Jera.app"))
        .verifying_keys([sleutel()])
        .unattended()
        .timeout(wacht);
    #[cfg(feature = "updateproef")]
    if let Some((bron, _)) = proef::bron() {
        updater.api_base_url(bron);
    }
    updater
}

fn sleutel() -> self_update::VerifyingKey {
    #[cfg(feature = "updateproef")]
    if let Some((_, sleutel)) = proef::bron() {
        return sleutel;
    }
    SLEUTEL
}

// ---- De knoppen ----

fn opnieuw() {
    let mut beeld = opslag::slot(&BEELD);
    beeld.weg = None;
    if let Staat::Mislukt(versie, _) = &beeld.staat {
        beeld.staat = Staat::Ophalen(versie.clone(), None);
    }
    drop(beeld);
    if let Some(opnieuw) = OPNIEUW.get() {
        let _ = opnieuw.send(());
    }
}

fn klik_weg() {
    let mut beeld = opslag::slot(&BEELD);
    beeld.weg = Some(std::mem::replace(&mut beeld.staat, Staat::Rust));
}

fn kopieer_commando(cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(INSTALLEER.into()));
}

/// Sluit Jera af en opent hem weer; de start plaatst de update en zet de sessies terug.
fn herstart(cx: &mut App) {
    if crate::documenten::houd_tegen(cx) {
        return;
    }
    let Some(app) = bundel() else { return };
    // Een proef-Jera moet zijn eigen gegevensmap houden, en `open` geeft de omgeving niet door.
    let openen = if crate::proefmap().is_some() { r#"exec "$1/Contents/MacOS/Jera""# } else { r#"exec /usr/bin/open "$1""# };
    let script = format!("n=0; while kill -0 $0 2>/dev/null; do n=$((n+1)); [ $n -lt 600 ] || exit 1; sleep 0.1; done; {openen}");
    let gestart = Command::new("/bin/sh")
        .args(["-c", &script, &std::process::id().to_string()])
        .arg(app)
        .stdin(Stdio::null())
        .process_group(0)
        .spawn();
    match gestart {
        // Wat er nog liep, is hier al gevraagd.
        Ok(_) => crate::venster::stop_echt(cx),
        Err(fout) => noteer("update", &format!("herstart: {fout}")),
    }
}

// ---- Wat er nieuw is ----

#[derive(Clone, PartialEq, Debug)]
enum Regel {
    Kop(String),
    Punt(String),
}

/// Na een update staan de notities klaar van elke versie sinds de vorige keer.
fn zoek_nieuws() {
    let gezien = Stand::lees().gezien;
    // Een Jera van voor deze updater onthield niets; aan zijn bestanden is te zien dat hij er was.
    let oud = || ["sessies.json", "instellingen.json", "recent.json"].iter().any(|naam| crate::gegevens().join(naam).exists());
    let nieuws = match &gezien {
        Some(gezien) if !hoger(versie(), gezien) => return,
        Some(gezien) => notities(WIJZIGINGEN, Some(gezien), versie()),
        None if oud() => notities(WIJZIGINGEN, None, versie()),
        None => Vec::new(),
    };
    if nieuws.is_empty() {
        nieuws_gezien();
    }
    opslag::slot(&BEELD).nieuws = nieuws;
}

fn nieuws_gezien() {
    opslag::slot(&BEELD).nieuws.clear();
    let _ = wijzig(|stand| stand.gezien = Some(versie().into()));
}

/// De notities uit `CHANGELOG.md` van na `sinds` tot en met `tot`. Zonder `sinds` alleen die van `tot`.
fn notities(tekst: &str, sinds: Option<&str>, tot: &str) -> Vec<(String, Vec<Regel>)> {
    let mut uit: Vec<(String, Vec<Regel>)> = Vec::new();
    let mut telt = false;
    let kaal = |regel: &str| regel.replace("**", "").replace('`', "");
    for regel in tekst.lines() {
        if let Some(kop) = regel.strip_prefix("## ") {
            let versie = kop.trim_start_matches('[').split([']', ' ']).next().unwrap_or_default();
            telt = versie == tot || sinds.is_some_and(|sinds| hoger(versie, sinds) && hoger(tot, versie));
            if telt {
                uit.push((versie.into(), Vec::new()));
            }
            continue;
        }
        let Some((_, regels)) = uit.last_mut().filter(|_| telt) else { continue };
        if let Some(kop) = regel.strip_prefix("### ") {
            regels.push(Regel::Kop(kaal(kop)));
        } else if let Some(punt) = regel.strip_prefix("- ") {
            regels.push(Regel::Punt(kaal(punt)));
        } else if let (true, Some(Regel::Punt(punt))) = (regel.starts_with("  "), regels.last_mut()) {
            // Een lang punt loopt door op de volgende regel.
            *punt = format!("{punt} {}", kaal(regel.trim()));
        }
    }
    uit.retain(|(_, regels)| !regels.is_empty());
    uit
}

/// Alleen met `--features updateproef`, voor `app/proef/test-updaten.sh`: een eigen bron en sleutel,
/// een versie uit een bestand in de app, en de updater zonder venster.
#[cfg(feature = "updateproef")]
mod proef {
    use super::*;

    /// `JERA_UPDATE_BRON` (het adres) en `JERA_UPDATE_SLEUTEL` (het bestand met de publieke sleutel).
    pub fn bron() -> Option<(String, self_update::VerifyingKey)> {
        let sleutel = fs::read(std::env::var_os("JERA_UPDATE_SLEUTEL")?).ok()?;
        Some((std::env::var("JERA_UPDATE_BRON").ok()?, sleutel.try_into().ok()?))
    }

    pub fn versie() -> &'static str {
        static VAN: OnceLock<String> = OnceLock::new();
        VAN.get_or_init(|| {
            let bestand = bundel().map(|app| app.join("Contents/Resources/proefversie"));
            bestand.and_then(|pad| fs::read_to_string(pad).ok()).map_or(VERSIE.into(), |tekst| tekst.trim().into())
        })
    }

    /// `JERA_PROEF_STUK=versie`: die versie valt om voor er een venster is.
    /// `JERA_PROEF_KIJK=1`: kijk één keer, noem de versie en de staat, en stop.
    pub fn zonder_venster() {
        if std::env::var("JERA_PROEF_STUK").as_deref() == Ok(versie()) {
            std::process::exit(3);
        }
        if std::env::var_os("JERA_PROEF_KIJK").is_none() {
            return;
        }
        goed();
        let start = staat();
        let gevraagd = bundel().map(|app| kijk(&app, false));
        println!("{} start={start:?} staat={:?} gevraagd={gevraagd:?} nieuws={}", versie(), staat(), opslag::slot(&BEELD).nieuws.len());
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-update-{naam}-{}", std::process::id()));
        leeg(&map).unwrap();
        map
    }

    #[test]
    fn alleen_hoger() {
        assert!(hoger("0.10.0", "0.9.9"));
        assert!(!hoger("0.9.9", "0.9.9"));
        assert!(!hoger("0.5.0", "0.5.10"));
        assert!(!hoger("geen versie", "0.1.0"));
    }

    /// Wat ik wegklikte blijft weg, ook na een nieuwe poging. Iets anders komt wel in beeld.
    #[test]
    fn weggeklikt_blijft_weg() {
        let mislukt = |waarom| Staat::Mislukt("0.7.0".into(), waarom);
        let mut beeld = Beeld { staat: Staat::Rust, weg: Some(mislukt(Waarom::Verbinding)), nieuws: Vec::new() };
        assert!(beeld.naar(Staat::Ophalen("0.7.0".into(), None)));
        assert!(beeld.naar(mislukt(Waarom::Verbinding)));
        assert_eq!(beeld.staat, Staat::Rust);
        assert!(!beeld.naar(mislukt(Waarom::Verbinding)));
        assert!(beeld.naar(mislukt(Waarom::Vol)));
        assert_eq!(beeld.staat, mislukt(Waarom::Vol));
    }

    #[test]
    fn stand_heen_en_terug() {
        let stand = Stand {
            klaar: Some("0.7.0".into()),
            proef: Some(Proef { versie: "0.6.0".into(), vorige: "0.5.10".into(), starts: 1 }),
            overslaan: Some("0.6.1".into()),
            terug: None,
            gezien: Some("0.5.10".into()),
        };
        assert_eq!(Stand::uit(&stand.json()), stand);
        assert_eq!(Stand::uit(&serde_json::Value::Null), Stand::default());
        assert_eq!(Stand::uit(&json!({ "klaar": 3, "proef": { "versie": "1.0.0" } })), Stand::default());
    }

    /// Beide manieren van wisselen, en de tweede laat de app staan als de nieuwe er niet is.
    #[test]
    fn wisselen() {
        let map = proefmap("wissel");
        let (app, nieuw) = (map.join("Jera.app"), map.join("vorige/Jera.app"));
        for (pad, tekst) in [(&app, "a"), (&nieuw, "b")] {
            fs::create_dir_all(pad).unwrap();
            fs::write(pad.join("versie"), tekst).unwrap();
        }
        let staat = || [&app, &nieuw].map(|pad| fs::read_to_string(pad.join("versie")).unwrap_or_default()).concat();
        wissel(&nieuw, &app).unwrap();
        assert_eq!(staat(), "ba");
        wissel_in_stappen(&nieuw, &app).unwrap();
        assert_eq!(staat(), "ab");
        fs::remove_dir_all(&nieuw).unwrap();
        assert!(wissel(&nieuw, &app).is_err());
        assert_eq!(staat(), "a");
        fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn notities_per_versie() {
        let tekst = "# Changelog\n\n## [0.7.0] - Unreleased\n\n### Added\n\n- Later\n\n## [0.6.0] - 2027-01-02\n\n### Added\n\n- **Een** ding\n  met `code`\n\n## [0.5.10] - 2026-12-25\n\n- Oud\n\n## [0.5.9]\n";
        let zes = ("0.6.0".to_string(), vec![Regel::Kop("Added".into()), Regel::Punt("Een ding met code".into())]);
        let tien = ("0.5.10".to_string(), vec![Regel::Punt("Oud".into())]);
        assert_eq!(notities(tekst, Some("0.5.10"), "0.6.0"), std::slice::from_ref(&zes));
        assert_eq!(notities(tekst, Some("0.5.8"), "0.6.0"), [zes.clone(), tien]);
        assert_eq!(notities(tekst, None, "0.6.0"), [zes]);
        assert_eq!(notities(tekst, None, "0.9.0"), []);
    }

    /// Elke kop in het echte bestand is een versie met iets eronder, van hoog naar laag.
    #[test]
    fn changelog_is_te_lezen() {
        let versies: Vec<String> = notities(WIJZIGINGEN, Some("0.5.0"), "99.0.0").into_iter().map(|(versie, _)| versie).collect();
        assert_eq!(versies.len(), WIJZIGINGEN.lines().filter(|regel| regel.starts_with("## ")).count());
        assert!(versies.is_sorted_by(|a, b| hoger(a, b)), "{versies:?}");
        assert!(versies.iter().any(|versie| versie == "0.5.10"));
    }
}
