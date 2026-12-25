//! Laten zien wat er misging, en het melden. Onder in het hoofdvenster staat per ding een regel
//! (`Hoofd`). Het venster Probleem melden toont de tekst die gedeeld zou worden, zonder namen van
//! projecten, branches, mensen en computers; Jera verstuurt zelf niets.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

use gpui_kit::{
    base::input::{Copy, Editor, EditorState, Paste, SelectAll},
    prelude::FluentBuilder,
    *,
};
use serde_json::Value;

use crate::crash::{self, Gestopt};
use crate::opslag::{self, Kapot};
use crate::taal::t;
use crate::thema::{self as t, Thema};
use crate::instellingen::{self, LettersGewoon, LettersGroter, LettersKleiner, NaarTerminal, WatIsNieuw, ZoekTerminal};
use crate::toegankelijk::{knop, kruis, veld_naam};
use crate::update::{VERSIE, regel as update};
use crate::venster::{Jera, knop_uit};
use crate::{logboek, programma};

/// Hier komt een melding binnen; de tekst gaat niet mee in het adres.
const ISSUE: &str = "https://github.com/wiebe-dejong/Jera/issues/new";
/// Zoveel regels van het logboek staan in een melding.
const REGELS: usize = 60;
/// Zoveel regels staan er hoogstens tegelijk onder in het venster.
const MAX_IN_BEELD: usize = 3;
/// Zo vaak kijkt het venster of er iets te melden is.
const KIJK_ELKE: Duration = Duration::from_millis(500);
/// Zo lang mag een programma over zijn versie doen.
const VERSIE_WACHT: Duration = Duration::from_secs(5);

static NIEUW: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Zet een regel onder in het hoofdvenster. Mag vanuit elke thread. In het logboek zet de aanroeper
/// de hele fout.
pub fn meld(tekst: String) {
    let mut nieuw = opslag::slot(&NIEUW);
    if !nieuw.contains(&tekst) {
        nieuw.push(tekst);
    }
}

#[derive(Clone, PartialEq)]
enum Melding {
    Gestopt(Gestopt),
    Kapot(Kapot),
    Fout(String),
}

/// Het hoofdvenster: Jera, met daaronder de meldingen.
pub struct Hoofd {
    jera: Entity<Jera>,
    meldingen: Vec<Melding>,
    /// Zoveel kapotte bestanden staan al in `meldingen`, of zijn weggeklikt.
    kapot: usize,
}

impl Hoofd {
    pub fn new(jera: Entity<Jera>, gestopt: Option<Gestopt>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.haal_op(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(KIJK_ELKE).await;
            }
        })
        .detach();
        // macOS zegt het niet als ik Verminder beweging omzet; terug in Jera leest ze het opnieuw.
        cx.observe_window_activation(window, |_, _, cx| base::apply_system_reduce_motion(cx)).detach();
        let venster = window.window_handle();
        App::on_action(cx, move |_: &WatIsNieuw, cx| {
            // Het venster zelf kan nog bezig zijn met de actie.
            cx.defer(move |cx| {
                update::toon_notities(cx);
                let _ = venster.update(cx, |_, window, _| window.activate_window());
            });
        });
        if window.focused(cx).is_none() {
            window.focus(&jera.read(cx).rust(cx), cx);
        }
        // Ook als wat de focus had nog bestaat maar niet meer in beeld is, zoals het zoekveld van Openen.
        cx.on_focus_lost(window, |this, window, cx| this.naar_terminal(window, cx)).detach();
        #[cfg(feature = "schermafdruk")]
        crate::toegankelijk::bewaar_boom("JERA_SHOT_BOOM", window, cx);
        Self { jera, meldingen: gestopt.map(Melding::Gestopt).into_iter().collect(), kapot: 0 }
    }

    /// Geeft de gekozen sessie de focus, of zonder sessie het venster.
    fn naar_terminal(&self, window: &mut Window, cx: &mut Context<Self>) {
        let jera = self.jera.read(cx);
        let focus = jera.gekozen_terminal().map_or_else(|| jera.rust(cx), |terminal| terminal.read(cx).focus.clone());
        window.focus(&focus, cx);
    }

    fn in_terminal(&self, window: &Window, cx: &App) -> bool {
        self.jera.read(cx).gekozen_terminal().is_some_and(|terminal| terminal.read(cx).focus.contains_focused(window, cx))
    }

    /// Van de sessie naar de rest van het venster, of terug.
    fn wissel_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_terminal(window, cx) {
            window.focus(&self.jera.read(cx).rust(cx), cx);
            window.focus_next(cx);
        } else {
            self.naar_terminal(window, cx);
        }
    }

    fn haal_op(&mut self, cx: &mut Context<Self>) {
        let voor = self.meldingen.len();
        let kapot = opslag::kapot();
        self.meldingen.extend(kapot.iter().skip(self.kapot).cloned().map(Melding::Kapot));
        self.kapot = kapot.len();
        for tekst in std::mem::take(&mut *opslag::slot(&NIEUW)) {
            let fout = Melding::Fout(tekst);
            if !self.meldingen.contains(&fout) {
                self.meldingen.push(fout);
            }
        }
        if self.meldingen.len() != voor {
            cx.notify();
        }
    }

    fn regel(&self, index: usize, melding: &Melding, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let kleur = if matches!(melding, Melding::Gestopt(_)) { th.warn } else { th.bad };
        let (tekst, naast) = match melding {
            Melding::Gestopt(_) => (t("Jera stopte onverwacht", "Jera quit unexpectedly").to_string(), None),
            Melding::Kapot(kapot) => (
                format!("{} {}", kapot.naam, t("is niet te lezen", "can't be read")),
                kapot.vorige_terug.then(|| t("vorige versie teruggezet", "previous version restored")),
            ),
            Melding::Fout(tekst) => (tekst.clone(), None),
        };
        let knop = |id: &'static str, woord: &'static str| knop(th, (id, index), woord);
        let geheel = [Some(tekst.as_str()), naast].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let knoppen: Vec<AnyElement> = match melding {
            Melding::Gestopt(gestopt) => {
                let verslag = gestopt.verslag.clone();
                let rapport = verslag.is_none().then(|| {
                    knop("rapport", t("Rapport van macOS", "macOS report"))
                        .on_click(|_, _, cx| cx.reveal_path(&crash::rapport_van_macos()))
                        .into_any_element()
                });
                let melden = knop("melden", t("Melden", "Report")).on_click(move |_, _, cx| {
                    let verslag = verslag.clone();
                    cx.defer(move |cx| open(verslag, cx));
                });
                rapport.into_iter().chain([melden.into_any_element()]).collect()
            }
            Melding::Kapot(kapot) => {
                let pad = kapot.pad.clone();
                let toon = knop("toon", t("Toon in Finder", "Show in Finder")).on_click(move |_, _, cx| cx.reveal_path(&pad));
                vec![toon.into_any_element()]
            }
            Melding::Fout(_) => Vec::new(),
        };
        div()
            .id(("melding", index))
            .role(Role::Alert)
            .aria_label(geheel)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ))
            .pl(px(t::PAD))
            .bg(rgb(th.bar))
            .border_t(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(div().flex_none().size(px(6.0)).rounded_full().bg(rgb(kleur)))
            .child(div().min_w_0().truncate().child(tekst))
            .children(naast.map(|naast| div().flex_none().text_color(rgb(th.mute)).child(naast)))
            .child(div().flex_1())
            .children(knoppen)
            .child(kruis(th, ("melding-weg", index)).on_click(cx.listener(move |this, _, _, cx| {
                if index < this.meldingen.len() {
                    this.meldingen.remove(index);
                }
                cx.notify();
            })))
    }
}

impl Render for Hoofd {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        let regels: Vec<AnyElement> = (0..self.meldingen.len())
            .rev()
            .take(MAX_IN_BEELD)
            .map(|index| self.regel(index, &self.meldingen[index], th, cx).into_any_element())
            .collect();
        t::vlak(div(), th)
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, _: &NaarTerminal, window, cx| this.wissel_focus(window, cx)))
            .on_action(cx.listener(|this, _: &ZoekTerminal, window, cx| {
                if !this.in_terminal(window, cx) {
                    this.naar_terminal(window, cx);
                }
                als_toets("cmd-f", window, cx)
            }))
            .on_action(|_: &LettersGroter, _, cx| instellingen::zet_lettergrootte(Some(1.0), cx))
            .on_action(|_: &LettersKleiner, _, cx| instellingen::zet_lettergrootte(Some(-1.0), cx))
            .on_action(|_: &LettersGewoon, _, cx| instellingen::zet_lettergrootte(None, cx))
            // Een Escape die niemand gebruikte: terug naar de sessie.
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" && !this.in_terminal(window, cx) {
                    this.naar_terminal(window, cx);
                }
            }))
            // Uit de menubalk komt een actie, en de terminal luistert naar toetsen.
            .on_action(|_: &Copy, window, cx| als_toets("cmd-c", window, cx))
            .on_action(|_: &Paste, window, cx| als_toets("cmd-v", window, cx))
            .on_action(|_: &SelectAll, window, cx| als_toets("cmd-a", window, cx))
            .child(div().flex_1().min_h_0().child(self.jera.clone()))
            .children(regels)
            .child(update::Notities)
    }
}

/// Geeft een actie die geen veld afhandelde als toets aan wat de focus heeft. Die toets kan dezelfde
/// actie weer oproepen; dan gaat ze gewoon door.
fn als_toets(toets: &'static str, window: &mut Window, cx: &mut App) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static BEZIG: AtomicBool = AtomicBool::new(false);
    if BEZIG.load(Ordering::Relaxed) {
        cx.propagate();
        return;
    }
    let Ok(toets) = Keystroke::parse(toets) else { return };
    window.defer(cx, move |window, cx| {
        BEZIG.store(true, Ordering::Relaxed);
        window.dispatch_keystroke(toets, cx);
        BEZIG.store(false, Ordering::Relaxed);
    });
}

/// Het open venster Probleem melden.
struct Venster(AnyWindowHandle);

impl Global for Venster {}

/// Opent het venster, met het verslag van een crash erin als er een is.
pub fn open(verslag: Option<String>, cx: &mut App) {
    if let Some(Venster(venster)) = cx.try_global::<Venster>() {
        let venster = *venster;
        if venster.update(cx, |_, window, _| window.activate_window()).is_ok() {
            cx.activate(true);
            return;
        }
    }
    let options = venster_opties(t("Probleem melden", "Report a Problem"), size(px(720.0), px(640.0)), cx);
    match gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Melden::new(verslag, window, cx))) {
        Ok((venster, _)) => {
            cx.set_global(Venster(venster));
            cx.activate(true);
        }
        Err(fout) => {
            logboek::noteer("melden", &format!("venster: {fout}"));
            meld(t("Het venster gaat niet open", "The window won't open").into());
        }
    }
}

/// Een klein eigen venster met de titelbalk van Jera.
pub fn venster_opties(titel: &'static str, maat: Size<Pixels>, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, maat, cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(titel.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.0), px(11.0))),
        }),
        ..Default::default()
    }
}

/// De titelbalk van zo'n venster.
pub fn venster_kop(titel: &'static str, th: &Thema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(t::H_TITELBALK))
        .pl(px(t::B_LICHTEN))
        .bg(rgb(th.bar))
        .border_b(px(t::LIJN))
        .border_color(rgb(th.line))
        .font_weight(FontWeight::BOLD)
        .child(titel)
}

actions!(melden, [Sluit, Escape, Verder, Terug]);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-w", Sluit, Some("Los")),
        KeyBinding::new("escape", Escape, Some("Los")),
        // In een gewone editor springt Tab in; hier gaat hij naar de knoppen.
        KeyBinding::new("tab", Verder, Some("Los > Input")),
        KeyBinding::new("shift-tab", Terug, Some("Los > Input")),
    ]);
}

struct Melden {
    editor: Entity<EditorState>,
    focus: FocusHandle,
    /// De tekst zoals Jera hem maakte. Leeg zolang ze hem nog maakt.
    gemaakt: Option<SharedString>,
    verslag: Option<String>,
    gekopieerd: bool,
    gewist: bool,
    fout: Option<SharedString>,
}

impl Melden {
    fn new(verslag: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(window, cx).folding(false).line_number(false).soft_wrap(true);
            editor.set_accessibility(veld_naam(t("Tekst van de melding", "Report text")));
            editor
        });
        cx.observe(&editor, |this, _, cx| {
            this.gekopieerd = false;
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut melden = Self { editor, focus, gemaakt: None, verslag, gekopieerd: false, gewist: false, fout: None };
        melden.maak(window, cx);
        #[cfg(feature = "schermafdruk")]
        {
            schiet("JERA_SHOT_MELDEN", window, cx);
            crate::toegankelijk::bewaar_boom("JERA_SHOT_BOOM_MELDEN", window, cx);
        }
        melden
    }

    /// Maakt de tekst op de achtergrond. Wat ik er zelf in veranderde, blijft staan.
    fn maak(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let verslag = self.verslag.clone();
        cx.spawn_in(window, async move |this, cx| {
            let tekst = cx.background_executor().spawn(async move { crash::veilig(|| maak_tekst(verslag)) }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let tekst: SharedString = tekst.unwrap_or_default().into();
                if this.onveranderd(cx) {
                    this.editor.update(cx, |editor, cx| {
                        editor.set_value(tekst.clone(), window, cx);
                        editor.focus(window, cx);
                    });
                }
                this.gemaakt = Some(tekst);
                cx.notify();
            });
        })
        .detach();
    }

    /// Of er nog staat wat Jera maakte.
    fn onveranderd(&self, cx: &App) -> bool {
        self.gemaakt.as_ref().is_none_or(|oud| self.editor.read(cx).value() == *oud)
    }

    fn wis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match logboek::wis() {
            Ok(()) => {
                self.gewist = true;
                self.verslag = None;
                self.maak(window, cx);
            }
            Err(fout) => self.fout = Some(fout.to_string().into()),
        }
        cx.notify();
    }
}

impl Render for Melden {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        self.editor.update(cx, |editor, _| {
            editor.set_editor_style(crate::documenten::editor_stijl(th));
            editor.set_editor_paddings(Edges::all(px(t::PAD)));
        });
        let klaar = self.gemaakt.is_some();
        let kopieer = match (klaar, self.gekopieerd) {
            (false, _) => knop_uit(th).id("kopieren").child(t("Kopiëren", "Copy")),
            (true, true) => knop_uit(th).id("kopieren").child(t("Gekopieerd", "Copied")),
            (true, false) => knop(th, "kopieren", t("Kopiëren", "Copy")).on_click(cx.listener(|this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(this.editor.read(cx).value().to_string()));
                this.gekopieerd = true;
                cx.notify();
            })),
        };
        let wissen = match self.gewist {
            true => knop_uit(th).id("wissen").child(t("Logboek gewist", "Log cleared")),
            false => knop(th, "wissen", t("Logboek wissen", "Clear log"))
                .on_click(cx.listener(|this, _, window, cx| this.wis(window, cx))),
        };
        t::vlak(div(), th)
            .key_context("Los")
            .track_focus(&self.focus)
            .on_action(|_: &Sluit, window, _| window.remove_window())
            // Wat ik zelf typte gaat niet met een Escape weg.
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.onveranderd(cx) {
                    window.remove_window();
                }
            }))
            .on_action(|_: &Verder, window, cx| window.focus_next(cx))
            .on_action(|_: &Terug, window, cx| window.focus_prev(cx))
            .size_full()
            .flex()
            .flex_col()
            .child(venster_kop(t("Probleem melden", "Report a Problem"), th))
            .child(div().flex_1().min_h_0().when(klaar, |d| d.child(Editor::new(&self.editor))))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .p(px(t::PAD))
                    .border_t(px(t::LIJN))
                    .border_color(rgb(th.line))
                    .child(knop(th, "logboek", t("Logboek openen", "Open log")).on_click(|_, _, cx| toon_logboek(cx)))
                    .child(wissen)
                    .child(div().flex_1().min_w_0().truncate().text_color(rgb(th.bad)).children(self.fout.clone()))
                    .child(kopieer)
                    .child(knop(th, "github", "Open GitHub").on_click(|_, _, cx| cx.open_url(ISSUE))),
            )
    }
}

/// Opent het logboek in de app die macOS ervoor heeft.
pub fn toon_logboek(cx: &mut App) {
    match logboek::open_eigen(&logboek::bestand(), true) {
        Ok(_) => cx.open_with_system(&logboek::bestand()),
        Err(fout) => meld(format!("{}: {}", t("Logboek openen", "Opening the log"), crate::bewerk::reden(&fout))),
    }
}

/// De tekst van een melding: wat ik zelf invul, deze Mac en de programma's, en het logboek. Vraagt
/// git naar de branches en programma's naar hun versie, dus nooit op de main thread.
fn maak_tekst(verslag: Option<String>) -> String {
    let namen = Namen::lees();
    let weet = |naam: &str| crash::sysctl(naam).unwrap_or_else(|| "?".into());
    let taal = if crate::taal::engels() { "en" } else { "nl" };
    let mut uit = format!(
        "{}\n\n\nJera {VERSIE}, macOS {}, {}, {taal}\n{}\n",
        t("Wat gebeurde er?", "What happened?"),
        weet("kern.osproductversion"),
        weet("machdep.cpu.brand_string"),
        versies(),
    );
    let blokken = [(t("Crash", "Crash"), verslag.unwrap_or_default()), (t("Logboek", "Log"), logboek::staart(REGELS))];
    for (kop, tekst) in blokken {
        if !tekst.trim().is_empty() {
            uit.push_str(&format!("\n{kop}\n```\n{}\n```\n", namen.schoon(tekst.trim())));
        }
    }
    uit
}

/// De programma's die er zijn met hun versie, niet waar ze staan.
fn versies() -> String {
    let namen = ["claude", "git", "gh", "codex", "agy", "gebo"];
    let vragen: Vec<_> = namen.map(|naam| (naam, std::thread::spawn(move || versie(naam)))).into_iter().collect();
    vragen
        .into_iter()
        .map(|(naam, vraag)| match vraag.join() {
            Ok(Some(versie)) => format!("{naam} {versie}"),
            _ => format!("{naam} -"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Het versienummer van een programma, `?` als het er is maar er geen geeft.
fn versie(naam: &str) -> Option<String> {
    programma::vind(naam)?;
    let nummer = || {
        let mut kind =
            programma::commando(naam).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let begin = Instant::now();
        while matches!(kind.try_wait(), Ok(None)) {
            if begin.elapsed() > VERSIE_WACHT {
                let _ = kind.kill();
                let _ = kind.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let uit = String::from_utf8_lossy(&kind.wait_with_output().ok()?.stdout).into_owned();
        regex::Regex::new(r"\d+(\.\d+)+").ok()?.find(&uit).map(|n| n.as_str().to_string())
    };
    Some(nummer().unwrap_or_else(|| "?".into()))
}

/// De namen die niet in een melding horen, uit wat Jera en git ervan weten.
#[derive(Default)]
struct Namen {
    projecten: HashSet<String>,
    branches: HashSet<String>,
    mensen: HashSet<String>,
    computers: HashSet<String>,
}

/// Namen die van iedereen zijn en tussenvoegsels, die staan in elke zin. Zo blijft een melding leesbaar.
const GEWOON: [&str; 23] = [
    "main", "master", "develop", "dev", "head", "origin", "upstream", "git", "gh", "claude", "jera", "github", "de", "den", "der", "van",
    "het", "ter", "ten", "te", "la", "le", "von",
];

impl Namen {
    fn lees() -> Self {
        let mut namen = Self::default();
        let json = |naam: &str| -> Value {
            std::fs::read(crate::gegevens().join(naam)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
        };
        let thuis = crate::thuis();
        let mut mappen: HashSet<PathBuf> = HashSet::new();
        for bestand in ["sessies.json", "recent.json", "laptop.json"] {
            verzamel_paden(&json(bestand), &mut mappen);
        }
        for map in &mappen {
            // Ook de mappen erboven, want die heten vaak naar een klant of bedrijf.
            for deel in map.strip_prefix(&thuis).unwrap_or(map).iter() {
                namen.projecten.insert(deel.to_string_lossy().into_owned());
            }
            namen.vraag_git(map);
        }
        let github = json("github.json");
        let repos = github["repos"].as_array().into_iter().flatten().filter_map(|r| r[0].as_str());
        namen.projecten.extend(repos.flat_map(|r| r.split('/')).map(String::from));
        namen.projecten.extend(github["orgs"].as_array().into_iter().flatten().filter_map(|o| o.as_str()).map(String::from));
        namen.mensen.extend(github["login"].as_str().map(String::from));
        namen.mensen.extend(thuis.file_name().map(|n| n.to_string_lossy().into_owned()));
        namen.mensen.extend(std::env::var("USER").ok());
        // De hele naam, en elk deel ervan.
        if let Some(naam) = uitvoer(Command::new("/usr/bin/id").arg("-F")) {
            namen.mensen.extend(naam.split_whitespace().map(String::from));
            namen.mensen.insert(naam);
        }
        for soort in ["ComputerName", "LocalHostName", "HostName"] {
            namen.computers.extend(uitvoer(Command::new("/usr/sbin/scutil").args(["--get", soort])));
        }
        namen.computers.extend(crash::sysctl("kern.hostname").map(|h| h.trim_end_matches(".local").to_string()));
        namen.computers.extend(json("instellingen.json")["laptop"].as_str().map(String::from));
        namen
    }

    fn vraag_git(&mut self, map: &Path) {
        let git = |args: &[&str]| uitvoer(programma::git().arg("-C").arg(map).args(args)).unwrap_or_default();
        let branches = git(&["for-each-ref", "--format=%(refname:short)", "refs/heads", "refs/remotes"]);
        for branch in branches.lines() {
            self.branches.insert(branch.to_string());
            self.branches.extend(branch.split_once('/').map(|(_, rest)| rest.to_string()));
        }
        // Alleen de host en de namen in het pad; een link zelf valt altijd al weg.
        for regel in git(&["config", "--get-regexp", r"^remote\..*\.url$"]).lines() {
            let Some((_, url)) = regel.split_once(' ') else { continue };
            let url = url.split_once("://").map_or(url, |(_, rest)| rest);
            let (host, pad) = url.split_once([':', '/']).unwrap_or(("", url));
            self.computers.insert(host.rsplit('@').next().unwrap_or(host).to_string());
            self.projecten.extend(pad.split('/').map(|deel| deel.trim_end_matches(".git").to_string()));
        }
    }

    /// `tekst` zonder deze namen, en zonder links, paden, adressen en wat verder een naam kan zijn.
    fn schoon(&self, tekst: &str) -> String {
        self.probeer(&logboek::schoon(tekst)).unwrap_or_else(|_| "***".into())
    }

    fn probeer(&self, tekst: &str) -> Result<String, regex::Error> {
        let pad = t("[pad]", "[path]");
        let vervang = |tekst: String, patroon: &str, door: &str| -> Result<String, regex::Error> {
            Ok(regex::Regex::new(patroon)?.replace_all(&tekst, door).into_owned())
        };
        // Eerst de paden: in een naam kan van alles staan. Tussen aanhalingstekens is duidelijk waar een
        // pad ophoudt, en anders telt alles tot de volgende `: ` mee, want een naam kan spaties hebben.
        let mut tekst = tekst.to_string();
        tekst = vervang(tekst, r#""[~/](?:[^"\\\n]|\\.)*""#, pad)?;
        tekst = vervang(tekst, r"(?m)'[~/][^\n]*?'($|[^\p{Alphabetic}\p{N}])", &format!("{pad}$1"))?;
        tekst = vervang(tekst, r"(?m)(^|[\s(=])(?:~/|/[^\s/])[^\n]*?: ", &format!("$1{pad}: "))?;
        tekst = vervang(tekst, r#"(?:\b[A-Za-z][\w+.-]*://|\b[\w.-]+@[\w.-]+:)[^\s'"]+"#, "[remote]")?;
        tekst = vervang(tekst, r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "[mail]")?;
        // Een pad kan spaties hebben: een woord erna met een / hoort er nog bij.
        tekst = vervang(tekst, r#"(?:~|\B)/[^\s'":;,)]+(?: [^\s'":;,)/]+/[^\s'":;,)]*)*"#, pad)?;
        tekst = vervang(tekst, r"\b\d{1,3}(?:\.\d{1,3}){3}\b", "[host]")?;
        tekst = vervang(tekst, r"(?i)\b(hostname |to host )[\w.-]+", "$1[host]")?;
        let lijsten =
            [(&self.computers, "[host]"), (&self.mensen, t("[naam]", "[name]")), (&self.branches, "[branch]"), (&self.projecten, "[project]")];
        for (namen, door) in lijsten {
            let mut namen: Vec<&str> = namen
                .iter()
                .map(|naam| naam.trim())
                // Een map "2026" is geen naam; anders verdwijnt het jaar uit elke regel van het logboek.
                .filter(|naam| !(naam.len() == 4 && naam.parse().is_ok_and(|jaar: u16| (1990..2100).contains(&jaar))))
                .filter(|naam| naam.chars().count() > 1 && !GEWOON.contains(&naam.to_lowercase().as_str()) && *naam != "github.com")
                .collect();
            if namen.is_empty() {
                continue;
            }
            namen.sort_by_key(|naam| std::cmp::Reverse(naam.len()));
            let namen = namen.into_iter().map(regex::escape).collect::<Vec<_>>().join("|");
            let regel = regex::RegexBuilder::new(&format!(r"(?P<voor>^|[^\p{{Alphabetic}}\p{{N}}])(?:{namen})(?P<na>$|[^\p{{Alphabetic}}\p{{N}}])"))
                .case_insensitive(true)
                .multi_line(true)
                .size_limit(200 << 20)
                .build()?;
            // Twee keer: twee namen naast elkaar delen het teken ertussen.
            for _ in 0..2 {
                tekst = regel.replace_all(&tekst, format!("${{voor}}{door}${{na}}")).into_owned();
            }
        }
        // Een naam die Jera niet kent: tussen aanhalingstekens, of met een / erin zoals een branch.
        tekst = vervang(tekst, r#"(?m)(^|[\s(=:])(?:'[^'\[\n]+'|"[^"\[\n]+")"#, "$1'***'")?;
        let delen = regex::Regex::new(r"[\w.@+-]+(?:/[\w.@+-]+)+")?;
        Ok(delen
            .replace_all(&tekst, |deel: &regex::Captures| if deel[0].ends_with(".rs") { deel[0].to_string() } else { "***".into() })
            .into_owned())
    }
}

/// Elk pad ergens in `json`.
fn verzamel_paden(json: &Value, uit: &mut HashSet<PathBuf>) {
    match json {
        Value::String(tekst) if tekst.starts_with('/') => {
            uit.insert(tekst.into());
        }
        Value::Array(lijst) => lijst.iter().for_each(|deel| verzamel_paden(deel, uit)),
        Value::Object(map) => map.values().for_each(|deel| verzamel_paden(deel, uit)),
        _ => {}
    }
}

fn uitvoer(commando: &mut Command) -> Option<String> {
    let uit = commando.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let tekst = String::from_utf8_lossy(&uit.stdout).trim().to_string();
    (uit.status.success() && !tekst.is_empty()).then_some(tekst)
}

/// Bewaart elke seconde dit venster als afbeelding, op de plek in de variabele `naam`.
#[cfg(feature = "schermafdruk")]
pub fn schiet<T: 'static>(naam: &str, window: &mut Window, cx: &mut Context<T>) {
    let Ok(pad) = std::env::var(naam) else { return };
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |_, _| ()).is_err() {
                break;
            }
            let gedaan = cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                if let Ok(beeld) = window.render_to_image() {
                    let tijdelijk = format!("{pad}.tmp.png");
                    if beeld.save(&tijdelijk).is_ok() {
                        let _ = std::fs::rename(&tijdelijk, &pad);
                    }
                }
            });
            if gedaan.is_err() {
                break;
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::Namen;

    #[::core::prelude::v1::test]
    fn niets_herkenbaars_in_een_melding() {
        crate::taal::zet_engels(true);
        let lijst = |namen: &[&str]| namen.iter().map(|n| n.to_string()).collect();
        let namen = Namen {
            projecten: lijst(&["orbit-web", "Acme B.V.", "main", "x"]),
            branches: lijst(&["feat/upload", "origin/feat/upload", "main", "hotfix"]),
            mensen: lijst(&["sam", "Sam Example", "Example"]),
            computers: lijst(&["Sams-MacBook", "git.acme.dev"]),
        };
        let zinnen = [
            ("git: fatal: ~/Projects/orbit-web/src is weg", "git: fatal: [path] is weg"),
            ("cp: ~/Mijn Map/Klant X/a.txt: No such file", "cp: [path]: No such file"),
            ("bestanden: ~/Downloads/Loonstrook Jan Jansen 2026.xlsx: failed", "bestanden: [path]: failed"),
            (r#"Copying "~/Klant: Jan's \"map\"/a b.txt": failed"#, "Copying [path]: failed"),
            ("could not create work tree dir '~/Jan's map/Loon strook': exists", "could not create work tree dir [path]: exists"),
            ("cd '/Volumes/Klant X/a b' mislukt", "cd [path] mislukt"),
            ("kan git@git.acme.dev:acme/geheim.git niet lezen", "kan [remote] niet lezen"),
            ("https://github.com/acme/geheim is weg", "[remote] is weg"),
            ("Permission denied (sam@example.com)", "Permission denied ([mail])"),
            ("ORBIT-WEB hotfix, orbit-web hotfix", "[project] [branch], [project] [branch]"),
            ("Sam Example op Sams-MacBook", "[name] op [host]"),
            ("map van Acme B.V. mist", "map van [project] mist"),
            ("pathspec 'onbekend' did not match", "pathspec '***' did not match"),
            (" ! [rejected] main -> main, feat/ander -> feat/ander", " ! [rejected] main -> main, *** -> ***"),
            ("Could not resolve hostname doos: nodename", "Could not resolve hostname [host]: nodename"),
            ("connect to host 10.0.0.12 port 22", "connect to host [host] port 22"),
            ("index out of bounds op src/git.rs:12, thread main", "index out of bounds op src/git.rs:12, thread main"),
            ("samen voorbeeld", "samen voorbeeld"),
        ];
        for (zin, verwacht) in zinnen {
            assert_eq!(namen.schoon(zin), verwacht);
        }
    }
}
