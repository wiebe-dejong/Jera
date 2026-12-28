use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use gpui_kit::*;

use crate::opslag::{self, slot};
use crate::status::Status;
use crate::taal::t;

actions!(jera, [MeldingenUit, MeldingenWachten, MeldingenOokKlaar, MeldingenToestaan]);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Keuze {
    Uit,
    Wachten,
    OokKlaar,
}

const KEUZES: [(&str, Keuze); 3] = [("wachten", Keuze::Wachten), ("uit", Keuze::Uit), ("klaar", Keuze::OokKlaar)];

static KEUZE: Mutex<Option<Keuze>> = Mutex::new(None);

fn bestand() -> PathBuf {
    crate::gegevens().join("instellingen.json")
}

fn uit_json(json: &serde_json::Value) -> Keuze {
    KEUZES.iter().find(|(woord, _)| json["meldingen"] == **woord).map_or(KEUZES[0].1, |(_, keuze)| *keuze)
}

pub fn keuze() -> Keuze {
    *slot(&KEUZE).get_or_insert_with(|| uit_json(&opslag::lees_json(&bestand())))
}

pub fn kies(keuze: Keuze) {
    *slot(&KEUZE) = Some(keuze);
    let mut json = opslag::lees_json(&bestand());
    if !json.is_object() {
        json = serde_json::json!({});
    }
    json["meldingen"] = KEUZES.iter().find(|(_, k)| *k == keuze).map(|(woord, _)| *woord).into();
    if let Err(fout) = opslag::schrijf(&bestand(), json.to_string().as_bytes()) {
        crate::logboek::noteer("meldingen", &format!("bewaren: {fout}"));
    }
}

static MENU: OnceLock<fn(&mut App)> = OnceLock::new();

pub fn init(menu: fn(&mut App), cx: &mut App) {
    let _ = MENU.set(menu);
    cx.on_action(move |_: &MeldingenUit, cx| (kies(Keuze::Uit), menu(cx)).1);
    cx.on_action(move |_: &MeldingenWachten, cx| (kies(Keuze::Wachten), menu(cx)).1);
    cx.on_action(move |_: &MeldingenOokKlaar, cx| (kies(Keuze::OokKlaar), menu(cx)).1);
    cx.on_action(|_: &MeldingenToestaan, cx| open_systeeminstellingen(cx));
}

pub fn menu() -> MenuItem {
    let regel = |naam: &str, action: Box<dyn Action>, checked| MenuItem::Action {
        name: naam.to_string().into(),
        action,
        os_action: None,
        checked,
        disabled: false,
    };
    let nu = keuze();
    let mut regels = vec![
        regel(t("Uit", "Off"), Box::new(MeldingenUit), nu == Keuze::Uit),
        regel(t("Als een sessie wacht", "When a session waits"), Box::new(MeldingenWachten), nu == Keuze::Wachten),
        regel(t("Ook als een sessie klaar is", "Also when a session finishes"), Box::new(MeldingenOokKlaar), nu == Keuze::OokKlaar),
    ];
    if geblokkeerd() && nu != Keuze::Uit {
        regels.push(MenuItem::separator());
        regels.push(regel(t("macOS blokkeert meldingen…", "macOS blocks notifications…"), Box::new(MeldingenToestaan), false));
    }
    MenuItem::submenu(Menu::new(t("Meldingen", "Notifications")).items(regels))
}

static GEBLOKKEERD: AtomicBool = AtomicBool::new(false);

pub fn geblokkeerd() -> bool {
    GEBLOKKEERD.load(Ordering::Relaxed)
}

pub fn open_systeeminstellingen(cx: &mut App) {
    let id = macos::bundel().unwrap_or_default();
    cx.open_url(&format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={id}"));
}

pub enum Sein {
    Klik(String),
    Toestemming,
}

static SEIN: OnceLock<flume::Sender<Sein>> = OnceLock::new();

fn stuur(sein: Sein) {
    if let Some(sein_uit) = SEIN.get() {
        let _ = sein_uit.send(sein);
    }
}

pub fn start() -> flume::Receiver<Sein> {
    let (uit, binnen) = flume::unbounded();
    let _ = SEIN.set(uit);
    if macos::bundel().is_some() {
        macos::start();
    }
    binnen
}

pub fn kijk_toestemming() {
    if macos::bundel().is_some() {
        macos::kijk_toestemming();
    }
}

fn zet_geblokkeerd(geblokkeerd: bool) -> bool {
    let nieuw = GEBLOKKEERD.swap(geblokkeerd, Ordering::Relaxed) != geblokkeerd;
    if nieuw {
        stuur(Sein::Toestemming);
    }
    nieuw
}

pub fn ververs_menu(cx: &mut App) {
    if let Some(menu) = MENU.get() {
        menu(cx);
    }
}

pub fn voer_uit(doen: Vec<Doe>) {
    for doe in doen {
        if cfg!(debug_assertions) {
            eprintln!("melding: {doe:?}");
        }
        if macos::bundel().is_some() {
            match doe {
                Doe::Toon(bericht) => macos::toon(bericht),
                Doe::TrekIn(sleutel) => macos::trek_in(&sleutel),
            }
        }
    }
}

pub fn ruim_op() {
    if macos::bundel().is_some() {
        macos::ruim_op();
    }
}

pub struct Zicht {
    pub id: usize,
    pub project: String,
    pub sessie: String,
    pub status: Status,
    pub opgestart: bool,
    pub bekeken: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bericht {
    pub sleutel: String,
    pub titel: String,
    pub tekst: String,
    pub stil: bool,
}

#[derive(PartialEq, Debug)]
pub enum Doe {
    Toon(Bericht),
    TrekIn(String),
}

const VERZAMEL: Duration = Duration::from_secs(2);
const RUST: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq)]
enum Reden {
    Wacht,
    Klaar,
}

struct Kijk {
    status: Status,
    project: String,
    sessie: String,
    opgestart: bool,
    hersteld: bool,
    reden: Option<Reden>,
    keer: u64,
    sinds: Instant,
    gehad: bool,
    laatst: Option<Instant>,
}

struct Melding {
    bericht: Bericht,
    sessies: Vec<(usize, u64)>,
}

#[derive(Default)]
pub struct Volger {
    sessies: HashMap<usize, Kijk>,
    open: Vec<Melding>,
    volgende: u64,
    begonnen: bool,
}

impl Volger {
    pub fn ronde(&mut self, zichten: &[Zicht], vooraan: bool, keuze: Keuze, nu: Instant) -> Vec<Doe> {
        let eerste = !std::mem::replace(&mut self.begonnen, true);
        self.sessies.retain(|id, _| zichten.iter().any(|z| z.id == *id));
        for z in zichten {
            let kijk = self.sessies.entry(z.id).or_insert_with(|| Kijk {
                status: Status::Idle,
                project: String::new(),
                sessie: String::new(),
                opgestart: false,
                hersteld: eerste,
                reden: None,
                keer: 0,
                sinds: nu,
                gehad: false,
                laatst: None,
            });
            kijk.project.clone_from(&z.project);
            kijk.sessie.clone_from(&z.sessie);
            let reden = match z.status {
                Status::Antwoord | Status::Toestemming => Some(Reden::Wacht),
                Status::Bezig => None,
                Status::NetKlaar | Status::Idle => {
                    let net = kijk.opgestart && !matches!(kijk.status, Status::NetKlaar | Status::Idle);
                    if net { Some(Reden::Klaar) } else { kijk.reden.filter(|r| *r == Reden::Klaar) }
                }
            };
            kijk.status = z.status;
            kijk.opgestart = z.opgestart;
            kijk.hersteld &= !z.opgestart;
            if reden != kijk.reden {
                kijk.reden = reden;
                kijk.keer += 1;
                kijk.sinds = nu;
                kijk.gehad = kijk.hersteld;
            }
            let telt = kijk.reden.is_some_and(|reden| wil(keuze, reden));
            kijk.gehad |= z.bekeken || ((vooraan || !telt) && nu - kijk.sinds >= VERZAMEL);
        }

        let mut doen = Vec::new();
        let sessies = &self.sessies;
        self.open.retain_mut(|melding| {
            melding.sessies.retain(|(id, keer)| {
                let bekeken = zichten.iter().any(|z| z.id == *id && z.bekeken);
                sessies.get(id).is_some_and(|k| !bekeken && k.keer == *keer && k.reden.is_some_and(|r| wil(keuze, r)))
            });
            if melding.sessies.is_empty() {
                doen.push(Doe::TrekIn(melding.bericht.sleutel.clone()));
                return false;
            }
            let nieuw = bericht(melding.bericht.sleutel.clone(), true, melding.sessies.iter().filter_map(|(id, _)| sessies.get(id)));
            if (&nieuw.titel, &nieuw.tekst) != (&melding.bericht.titel, &melding.bericht.tekst) {
                melding.bericht = nieuw.clone();
                doen.push(Doe::Toon(nieuw));
            }
            true
        });

        if vooraan {
            return doen;
        }
        let kan = |k: &Kijk| {
            !k.gehad && k.reden.is_some_and(|r| wil(keuze, r)) && k.laatst.is_none_or(|laatst| nu - laatst >= RUST)
        };
        if self.sessies.values().any(|k| kan(k) && nu - k.sinds >= VERZAMEL) {
            let mut erin = Vec::new();
            for z in zichten {
                if let Some(kijk) = self.sessies.get_mut(&z.id).filter(|k| kan(k)) {
                    kijk.gehad = true;
                    kijk.laatst = Some(nu);
                    erin.push((z.id, kijk.keer));
                }
            }
            self.volgende += 1;
            let sleutel = format!("jera-{}-{}", std::process::id(), self.volgende);
            let bericht = bericht(sleutel, false, erin.iter().filter_map(|(id, _)| self.sessies.get(id)));
            doen.push(Doe::Toon(bericht.clone()));
            self.open.push(Melding { bericht, sessies: erin });
        }
        doen
    }

    pub fn sessie(&self, sleutel: &str) -> Option<usize> {
        let melding = self.open.iter().find(|m| m.bericht.sleutel == sleutel)?;
        melding.sessies.iter().map(|(id, _)| *id).min_by_key(|id| self.sessies.get(id).map(|k| k.status))
    }
}

fn wil(keuze: Keuze, reden: Reden) -> bool {
    match keuze {
        Keuze::Uit => false,
        Keuze::Wachten => reden == Reden::Wacht,
        Keuze::OokKlaar => true,
    }
}

fn bericht<'a>(sleutel: String, stil: bool, sessies: impl Iterator<Item = &'a Kijk>) -> Bericht {
    let sessies: Vec<&Kijk> = sessies.collect();
    let woord = |k: &Kijk| match k.reden {
        Some(Reden::Klaar) => t("klaar", "finished"),
        _ => k.status.woord(),
    };
    let mut projecten: Vec<&str> = Vec::new();
    for kijk in &sessies {
        if !projecten.contains(&kijk.project.as_str()) {
            projecten.push(&kijk.project);
        }
    }
    let titel = match projecten.len() {
        0..=3 => projecten.join(", "),
        n => format!("{n} {}", t("projecten", "projects")),
    };
    let regel = |k: &&Kijk| {
        let eigen = k.sessie != k.project;
        match (projecten.len() > 1, eigen) {
            (true, true) => format!("{} · {}: {}", k.project, k.sessie, woord(k)),
            (false, false) => woord(k).to_string(),
            _ => format!("{}: {}", k.sessie, woord(k)),
        }
    };
    let tekst = sessies.iter().map(regel).collect::<Vec<_>>().join("\n");
    Bericht { sleutel, titel, tekst, stil }
}

mod macos {
    use std::{cell::RefCell, collections::HashSet, ptr::NonNull};

    use block2::{DynBlock, RcBlock};
    use objc2::{
        MainThreadMarker, define_class, msg_send,
        rc::Retained,
        runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    };
    use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
    use objc2_user_notifications::*;

    use super::*;

    pub fn bundel() -> Option<&'static str> {
        static BUNDEL: OnceLock<Option<String>> = OnceLock::new();
        BUNDEL
            .get_or_init(|| {
                let bundel = NSBundle::mainBundle();
                let app = !cfg!(test) && bundel.bundlePath().to_string().ends_with(".app");
                bundel.bundleIdentifier().filter(|_| app).map(|id| id.to_string()).filter(|id| !id.is_empty())
            })
            .as_deref()
    }

    static GEWENST: Mutex<Option<HashSet<String>>> = Mutex::new(None);

    fn gewenst(sleutel: &str) -> bool {
        slot(&GEWENST).as_ref().is_some_and(|g| g.contains(sleutel))
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "JeraMeldingen"]
        struct Luisteraar;

        unsafe impl NSObjectProtocol for Luisteraar {}

        unsafe impl UNUserNotificationCenterDelegate for Luisteraar {
            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn klik(&self, _: &UNUserNotificationCenter, antwoord: &UNNotificationResponse, klaar: &DynBlock<dyn Fn()>) {
                stuur(Sein::Klik(antwoord.notification().request().identifier().to_string()));
                klaar.call(());
            }
        }
    );

    thread_local! {
        static LUISTERAAR: RefCell<Option<Retained<Luisteraar>>> = const { RefCell::new(None) };
    }

    pub fn start() {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let luisteraar: Retained<Luisteraar> = unsafe { msg_send![<Luisteraar as objc2::ClassType>::class(), new] };
        UNUserNotificationCenter::currentNotificationCenter().setDelegate(Some(ProtocolObject::from_ref(&*luisteraar)));
        LUISTERAAR.with_borrow_mut(|plek| *plek = Some(luisteraar));
        ruim_op();
        kijk_toestemming();
    }

    pub fn ruim_op() {
        *slot(&GEWENST) = None;
        UNUserNotificationCenter::currentNotificationCenter().removeAllDeliveredNotifications();
    }

    pub fn kijk_toestemming() {
        let klaar = RcBlock::new(|stand: NonNull<UNNotificationSettings>| {
            let stand = unsafe { stand.as_ref() };
            zet_geblokkeerd(stand.authorizationStatus() == UNAuthorizationStatus::Denied);
        });
        UNUserNotificationCenter::currentNotificationCenter().getNotificationSettingsWithCompletionHandler(&klaar);
    }

    pub fn toon(bericht: Bericht) {
        slot(&GEWENST).get_or_insert_default().insert(bericht.sleutel.clone());
        let klaar = RcBlock::new(move |mag: Bool, fout: *mut NSError| {
            let nieuw = zet_geblokkeerd(!mag.as_bool());
            if mag.as_bool() {
                zet_neer(&bericht);
            } else if nieuw {
                noteer("toestemming", fout);
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &klaar);
    }

    fn zet_neer(bericht: &Bericht) {
        if !gewenst(&bericht.sleutel) {
            return;
        }
        let inhoud = UNMutableNotificationContent::new();
        inhoud.setTitle(&NSString::from_str(&bericht.titel));
        inhoud.setBody(&NSString::from_str(&bericht.tekst));
        if bericht.stil {
            inhoud.setInterruptionLevel(UNNotificationInterruptionLevel::Passive);
        }
        let sleutel = bericht.sleutel.clone();
        let verzoek = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&sleutel), &inhoud, None);
        let klaar = RcBlock::new(move |fout: *mut NSError| {
            noteer("tonen", fout);
            if !gewenst(&sleutel) {
                haal_weg(&sleutel);
            }
        });
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&verzoek, Some(&klaar));
    }

    pub fn trek_in(sleutel: &str) {
        if let Some(gewenst) = &mut *slot(&GEWENST) {
            gewenst.remove(sleutel);
        }
        haal_weg(sleutel);
    }

    fn haal_weg(sleutel: &str) {
        let sleutels = NSArray::from_retained_slice(&[NSString::from_str(sleutel)]);
        let center = UNUserNotificationCenter::currentNotificationCenter();
        center.removePendingNotificationRequestsWithIdentifiers(&sleutels);
        center.removeDeliveredNotificationsWithIdentifiers(&sleutels);
    }

    fn noteer(wat: &str, fout: *mut NSError) {
        if let Some(fout) = unsafe { fout.as_ref() } {
            crate::logboek::noteer("meldingen", &format!("{wat}: {}", fout.localizedDescription()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Proef {
        volger: Volger,
        nu: Instant,
        zichten: Vec<Zicht>,
        vooraan: bool,
        keuze: Keuze,
    }

    fn zicht(id: usize, project: &str, status: Status, opgestart: bool) -> Zicht {
        Zicht { id, project: project.into(), sessie: format!("s{id}"), status, opgestart, bekeken: false }
    }

    fn proef(projecten: &[&str]) -> Proef {
        let zichten = projecten.iter().enumerate().map(|(id, p)| zicht(id, p, Status::Idle, true)).collect();
        let mut proef = Proef { volger: Volger::default(), nu: Instant::now(), zichten, vooraan: false, keuze: Keuze::Wachten };
        assert_eq!(proef.duurt(5), []);
        proef
    }

    impl Proef {
        fn duurt(&mut self, seconden: u32) -> Vec<Doe> {
            (0..seconden * 2)
                .flat_map(|_| {
                    self.nu += Duration::from_millis(500);
                    self.volger.ronde(&self.zichten, self.vooraan, self.keuze, self.nu)
                })
                .collect()
        }

        fn zet(&mut self, id: usize, status: Status) -> &mut Self {
            self.zichten[id].status = status;
            self
        }
    }

    fn teksten(doen: &[Doe]) -> Vec<String> {
        doen.iter()
            .map(|doe| match doe {
                Doe::Toon(b) => format!("{}{}: {}", if b.stil { "~" } else { "" }, b.titel, b.tekst),
                Doe::TrekIn(_) => "-".into(),
            })
            .collect()
    }

    #[::core::prelude::v1::test]
    fn een_melding_per_keer_wachten() {
        let mut p = proef(&["orbit"]);
        assert_eq!(p.zet(0, Status::Bezig).duurt(60), []);
        assert_eq!(teksten(&p.zet(0, Status::Toestemming).duurt(600)), ["orbit: s0: wacht op toestemming"]);
        assert_eq!(teksten(&p.zet(0, Status::Bezig).duurt(5)), ["-"]);
        assert_eq!(teksten(&p.zet(0, Status::Antwoord).duurt(5)), ["orbit: s0: wacht op antwoord"]);
        assert_eq!(teksten(&p.zet(0, Status::Toestemming).duurt(5)), ["~orbit: s0: wacht op toestemming"]);
        p.zichten.clear();
        assert_eq!(teksten(&p.duurt(5)), ["-"]);
    }

    #[::core::prelude::v1::test]
    fn niet_als_jera_vooraan_staat() {
        let mut p = proef(&["orbit", "harbor"]);
        p.vooraan = true;
        assert_eq!(p.zet(0, Status::Antwoord).duurt(5), []);
        p.vooraan = false;
        assert_eq!(p.duurt(60), []);
        assert_eq!(teksten(&p.zet(1, Status::Antwoord).duurt(5)), ["harbor: s1: wacht op antwoord"]);
        p.vooraan = true;
        assert_eq!(p.duurt(5), []);
        p.zichten[1].bekeken = true;
        assert_eq!(teksten(&p.duurt(5)), ["-"]);
    }

    #[::core::prelude::v1::test]
    fn meer_binnen_twee_seconden_is_een_melding() {
        let mut p = proef(&["orbit", "harbor", "orbit", "tide"]);
        p.zet(0, Status::Antwoord);
        assert_eq!(p.duurt(1), []);
        p.zet(1, Status::Toestemming).zet(2, Status::Antwoord);
        let doen = p.duurt(5);
        assert_eq!(teksten(&doen), ["orbit, harbor: orbit · s0: wacht op antwoord\nharbor · s1: wacht op toestemming\norbit · s2: wacht op antwoord"]);
        let [Doe::Toon(bericht)] = &doen[..] else { panic!() };
        assert_eq!(p.volger.sessie(&bericht.sleutel), Some(1));
        assert_eq!(teksten(&p.zet(1, Status::Bezig).duurt(3)), ["~orbit: s0: wacht op antwoord\ns2: wacht op antwoord"]);
        assert_eq!(teksten(&p.zet(0, Status::Bezig).duurt(3)), ["~orbit: s2: wacht op antwoord"]);
        assert_eq!(p.volger.sessie(&bericht.sleutel), Some(2));
        assert_eq!(teksten(&p.zet(3, Status::Antwoord).duurt(3)), ["tide: s3: wacht op antwoord"]);
        assert_eq!(teksten(&p.zet(2, Status::Bezig).duurt(3)), ["-"]);
        assert_eq!(p.volger.sessie(&bericht.sleutel), None);
    }

    #[::core::prelude::v1::test]
    fn zonder_eigen_naam_staat_het_project_er_een_keer() {
        let mut p = proef(&["orbit", "harbor"]);
        p.zichten[0].sessie = "orbit".into();
        assert_eq!(teksten(&p.zet(0, Status::Antwoord).duurt(5)), ["orbit: wacht op antwoord"]);
        p.zet(0, Status::Bezig).duurt(60);
        p.zet(0, Status::Antwoord).zet(1, Status::Antwoord);
        assert_eq!(teksten(&p.duurt(5)), ["orbit, harbor: orbit: wacht op antwoord\nharbor · s1: wacht op antwoord"]);
    }

    #[::core::prelude::v1::test]
    fn heen_en_weer_is_geen_stroom() {
        let mut p = proef(&["orbit"]);
        for _ in 0..20 {
            assert_eq!(p.zet(0, Status::Toestemming).duurt(1), []);
            assert_eq!(p.zet(0, Status::Bezig).duurt(1), []);
        }
        let mut doen = Vec::new();
        for _ in 0..20 {
            doen.extend(p.zet(0, Status::Toestemming).duurt(3));
            doen.extend(p.zet(0, Status::Bezig).duurt(3));
        }
        let getoond = doen.iter().filter(|doe| matches!(doe, Doe::Toon(_))).count();
        assert!((1..=4).contains(&getoond), "{getoond}");
        p.zet(0, Status::Toestemming).duurt(3);
        p.zet(0, Status::Bezig).duurt(1);
        let doen = p.zet(0, Status::Toestemming).duurt(40);
        assert_eq!(teksten(&doen).iter().filter(|t| *t != "-").count(), 1);
    }

    #[::core::prelude::v1::test]
    fn start_van_jera_geeft_niets() {
        let zichten = (0..20).map(|id| zicht(id, "orbit", Status::Bezig, false)).collect();
        let mut p = Proef { volger: Volger::default(), nu: Instant::now(), zichten, vooraan: false, keuze: Keuze::OokKlaar };
        assert_eq!(p.duurt(3), []);
        (0..5).for_each(|id| p.zichten[id].status = Status::Toestemming);
        (5..20).for_each(|id| p.zichten[id] = zicht(id, "orbit", Status::Idle, true));
        assert_eq!(p.duurt(60), []);
        p.zichten[0] = zicht(0, "orbit", Status::Idle, true);
        assert_eq!(p.duurt(5), []);
        p.zet(0, Status::Bezig).duurt(5);
        assert_eq!(teksten(&p.zet(0, Status::Antwoord).duurt(5)), ["orbit: s0: wacht op antwoord"]);
        p.zichten.push(zicht(20, "tide", Status::Toestemming, false));
        assert_eq!(teksten(&p.duurt(5)), ["tide: s20: wacht op toestemming"]);
    }

    #[::core::prelude::v1::test]
    fn de_drie_standen() {
        let mut p = proef(&["orbit"]);
        p.zet(0, Status::Bezig).duurt(5);
        assert_eq!(p.zet(0, Status::NetKlaar).duurt(5), []);
        p.keuze = Keuze::OokKlaar;
        assert_eq!(p.duurt(60), []);
        p.zet(0, Status::Bezig).duurt(5);
        assert_eq!(teksten(&p.zet(0, Status::NetKlaar).duurt(60)), ["orbit: s0: klaar"]);
        assert_eq!(teksten(&p.zet(0, Status::Bezig).duurt(60)), ["-"]);
        assert_eq!(teksten(&p.zet(0, Status::Idle).duurt(60)), ["orbit: s0: klaar"]);
        p.keuze = Keuze::Uit;
        assert_eq!(teksten(&p.duurt(5)), ["-"]);
        assert_eq!(p.zet(0, Status::Antwoord).duurt(60), []);
    }

    #[::core::prelude::v1::test]
    fn keuze_uit_het_bestand() {
        for (json, verwacht) in [("{}", Keuze::Wachten), (r#"{"meldingen":"uit"}"#, Keuze::Uit), (r#"{"meldingen":"klaar"}"#, Keuze::OokKlaar), (r#"{"meldingen":3}"#, Keuze::Wachten), ("null", Keuze::Wachten)] {
            assert_eq!(uit_json(&serde_json::from_str(json).unwrap()), verwacht, "{json}");
        }
        assert_eq!(macos::bundel(), None);
    }
}
