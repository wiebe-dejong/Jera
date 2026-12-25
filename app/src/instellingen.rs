//! De menubalk, met de instellingen onder Jera. Die staan in `instellingen.json` in de gegevensmap.

mod sneltoetsen;

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

use gpui_kit::{
    base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo},
    *,
};

use crate::documenten::{Bewaar, SluitTab, Wissel};
use crate::openen::{NieuwProject, OpenProject};
use crate::taal::{self, t};
use crate::{logboek, melden};

actions!(jera, [
    IconenKleur, IconenZed, TaalNederlands, TaalEngels, BerichtVanClaude, Stop, OverJera, Verberg, VerbergAndere, ToonAlles, Minimaliseer,
    Zoom, VolledigScherm, ProbleemMelden, LogboekTonen, Sneltoetsen, WatIsNieuw, Website,
]);

// Voor het hoofdvenster. Zonder `on_action` in `venster.rs` staan ze grijs in het menu.
actions!(jera, [ToonGit, ToonBestanden, ToonPoorten]);
// Zo ook deze, die `Hoofd` in `melden.rs` doet.
actions!(jera, [ZoekTerminal, LettersGroter, LettersKleiner, LettersGewoon, NaarTerminal]);

const WEBSITE: &str = "https://github.com/wiebe-dejong/Jera";

/// De iconen in de bestandsboom: zwartwit (de standaard, `zed` in instellingen.json) of in kleur (GitLab en Catppuccin).
static ZED: AtomicBool = AtomicBool::new(true);

pub fn zed() -> bool {
    ZED.load(Ordering::Relaxed)
}

/// Of Claude in de commit view vanzelf een bericht voorstelt. Hij leest daarvoor de wijzigingen.
static BERICHT: AtomicBool = AtomicBool::new(true);

pub fn bericht_van_claude() -> bool {
    BERICHT.load(Ordering::Relaxed)
}

fn bestand() -> PathBuf {
    crate::gegevens().join("instellingen.json")
}

fn lees() -> serde_json::Value {
    crate::opslag::lees_json(&bestand())
}

/// Na de actie zelf: tijdens de actie is het venster bezig en kan het zichzelf niet bijwerken.
fn straks<A: Action>(cx: &mut App, doe: impl Fn(&mut App) + Clone + 'static) {
    cx.on_action(move |_: &A, cx| cx.defer(doe.clone()));
}

/// Doet `doe` met het venster dat vooraan staat.
fn met_venster(cx: &mut App, doe: impl FnOnce(&Window)) {
    if let Some(venster) = cx.active_window() {
        let _ = venster.update(cx, |_, window, _| doe(window));
    }
}

/// De tweede Mac van Naar laptop, met zijn naam in ssh. Alleen met de hand in het bestand te zetten.
pub fn laptop() -> Option<String> {
    lees()["laptop"].as_str().map(String::from)
}

/// De breedte van de linkerkolom en van het git-paneel, als ik ze versleepte.
pub fn breedtes() -> (Option<f32>, Option<f32>) {
    let json = lees();
    let breed = |sleutel: &str| json[sleutel].as_f64().map(|b| b as f32);
    (breed("breedte_kolom"), breed("breedte_git"))
}

pub fn bewaar_breedtes(kolom: Option<f32>, git: Option<f32>) {
    bewaar("breedte_kolom", kolom);
    bewaar("breedte_git", git);
}

/// De grootte van de letter in de terminals, als bits van een `f32`. 0 is de gewone.
static LETTER: AtomicU32 = AtomicU32::new(0);

pub fn lettergrootte() -> f32 {
    match LETTER.load(Ordering::Relaxed) {
        0 => crate::thema::TEKST,
        bits => f32::from_bits(bits),
    }
}

/// Maakt de letter in de terminals `stap` groter, of zonder stap weer gewoon.
pub fn zet_lettergrootte(stap: Option<f32>, cx: &mut App) {
    let nieuw = stap.map(|stap| (lettergrootte() + stap).clamp(LETTER_MIN, LETTER_MAX)).filter(|g| *g != crate::thema::TEKST);
    LETTER.store(nieuw.map_or(0, f32::to_bits), Ordering::Relaxed);
    bewaar("lettergrootte", nieuw);
    cx.refresh_windows();
}

const LETTER_MIN: f32 = 7.5;
const LETTER_MAX: f32 = 32.5;

/// Zet `sleutel` op `waarde`; de andere instellingen blijven staan.
fn bewaar(sleutel: &str, waarde: impl Into<serde_json::Value>) {
    let mut json = lees();
    // Een bestand met iets anders dan een lijst van instellingen telt als leeg.
    if !json.is_object() {
        json = serde_json::json!({});
    }
    json[sleutel] = waarde.into();
    if let Err(fout) = crate::opslag::schrijf(&bestand(), json.to_string().as_bytes()) {
        logboek::noteer("instellingen", &format!("bewaren: {fout}"));
        melden::meld(format!("{}: {}", t("Instellingen bewaren", "Saving settings"), crate::bewerk::reden(&fout)));
    }
}

/// Leest de instellingen en zet het menu.
pub fn init(cx: &mut App) {
    let json = lees();
    ZED.store(json["iconen"] != "kleur", Ordering::Relaxed);
    BERICHT.store(json["bericht_van_claude"] != false, Ordering::Relaxed);
    let letter = json["lettergrootte"].as_f64().map(|g| (g as f32).clamp(LETTER_MIN, LETTER_MAX));
    LETTER.store(letter.map_or(0, f32::to_bits), Ordering::Relaxed);
    taal::zet_engels(match json["taal"].as_str() {
        Some("nl") => false,
        Some("en") => true,
        _ => taal::macos_engels(),
    });
    cx.on_action(|_: &IconenKleur, cx| kies_iconen(false, cx));
    cx.on_action(|_: &IconenZed, cx| kies_iconen(true, cx));
    cx.on_action(|_: &TaalNederlands, cx| kies_taal(false, cx));
    cx.on_action(|_: &TaalEngels, cx| kies_taal(true, cx));
    cx.on_action(|_: &BerichtVanClaude, cx| {
        let aan = !bericht_van_claude();
        BERICHT.store(aan, Ordering::Relaxed);
        bewaar("bericht_van_claude", aan);
        menu(cx);
    });
    straks::<Stop>(cx, crate::venster::stop);
    straks::<OverJera>(cx, |_| over_jera());
    straks::<Verberg>(cx, |cx| cx.hide());
    straks::<VerbergAndere>(cx, |cx| cx.hide_other_apps());
    straks::<ToonAlles>(cx, |cx| cx.unhide_other_apps());
    straks::<Minimaliseer>(cx, |cx| met_venster(cx, |window| window.minimize_window()));
    straks::<Zoom>(cx, |cx| met_venster(cx, |window| window.zoom_window()));
    straks::<VolledigScherm>(cx, |cx| met_venster(cx, |window| window.toggle_fullscreen()));
    straks::<ProbleemMelden>(cx, |cx| melden::open(None, cx));
    straks::<LogboekTonen>(cx, melden::toon_logboek);
    straks::<Sneltoetsen>(cx, sneltoetsen::open);
    straks::<Website>(cx, |cx| cx.open_url(WEBSITE));
    melden::init(cx);
    crate::toegankelijk::init(cx);
    cx.bind_keys([
        KeyBinding::new("cmd-q", Stop, None),
        KeyBinding::new("cmd-h", Verberg, None),
        KeyBinding::new("alt-cmd-h", VerbergAndere, None),
        KeyBinding::new("cmd-m", Minimaliseer, None),
        KeyBinding::new("ctrl-cmd-f", VolledigScherm, None),
        KeyBinding::new("cmd-shift-g", ToonGit, None),
        KeyBinding::new("cmd-shift-e", ToonBestanden, None),
        KeyBinding::new("cmd-shift-p", ToonPoorten, None),
        KeyBinding::new("cmd-j", NaarTerminal, None),
        KeyBinding::new("cmd-f", ZoekTerminal, Some("Terminal")),
        KeyBinding::new("cmd-=", LettersGroter, Some("Terminal")),
        KeyBinding::new("cmd-+", LettersGroter, Some("Terminal")),
        KeyBinding::new("cmd--", LettersKleiner, Some("Terminal")),
        KeyBinding::new("cmd-0", LettersGewoon, Some("Terminal")),
        KeyBinding::new("cmd-o", OpenProject, None),
        KeyBinding::new("cmd-n", NieuwProject, None),
        // GPUI Kit maakt van Tab en Shift-Tab een focussprong; in de terminal gaan ze naar de sessie.
        KeyBinding::new("tab", NoAction, Some("Terminal")),
        KeyBinding::new("shift-tab", NoAction, Some("Terminal")),
    ]);
    crate::meldingen::init(menu, cx);
    menu(cx);
}

fn kies_iconen(zed: bool, cx: &mut App) {
    ZED.store(zed, Ordering::Relaxed);
    bewaar("iconen", if zed { "zed" } else { "kleur" });
    menu(cx);
    cx.refresh_windows();
}

fn kies_taal(engels: bool, cx: &mut App) {
    taal::zet_engels(engels);
    bewaar("taal", if engels { "en" } else { "nl" });
    menu(cx);
    cx.refresh_windows();
}

fn keuze(naam: &str, action: impl Action, checked: bool) -> MenuItem {
    MenuItem::Action { name: naam.to_string().into(), action: Box::new(action), os_action: None, checked, disabled: false }
}

fn menu(cx: &mut App) {
    let bewerken = |naam, action: Box<dyn Action>, os_action| MenuItem::Action {
        name: SharedString::new_static(naam),
        action,
        os_action: Some(os_action),
        checked: false,
        disabled: false,
    };
    cx.set_menus([
        Menu::new("Jera").items([
            MenuItem::action(t("Over Jera", "About Jera"), OverJera),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new(t("Iconen", "Icons")).items([
                keuze(t("Kleur", "Color"), IconenKleur, !zed()),
                keuze(t("Zwartwit", "Monochrome"), IconenZed, zed()),
            ])),
            MenuItem::submenu(Menu::new(t("Taal", "Language")).items([
                keuze("Nederlands", TaalNederlands, !taal::engels()),
                keuze("English", TaalEngels, taal::engels()),
            ])),
            crate::meldingen::menu(),
            keuze(t("Claude schrijft commitberichten", "Claude writes commit messages"), BerichtVanClaude, bericht_van_claude()),
            MenuItem::action(t("Render-sleutel…", "Render key…"), crate::venster::RenderSleutel),
            MenuItem::separator(),
            MenuItem::os_submenu(t("Voorzieningen", "Services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(t("Verberg Jera", "Hide Jera"), Verberg),
            MenuItem::action(t("Verberg andere", "Hide Others"), VerbergAndere),
            MenuItem::action(t("Toon alles", "Show All"), ToonAlles),
            MenuItem::separator(),
            MenuItem::action(t("Stop Jera", "Quit Jera"), Stop),
        ]),
        Menu::new(t("Bestand", "File")).items([
            MenuItem::action(t("Openen…", "Open…"), OpenProject),
            MenuItem::action(t("Nieuw project…", "New Project…"), NieuwProject),
            MenuItem::separator(),
            MenuItem::action(t("Sluit tab", "Close Tab"), SluitTab),
            MenuItem::action(t("Opslaan", "Save"), Bewaar),
            MenuItem::action(t("Lezen of bewerken", "Read or Edit"), Wissel),
        ]),
        Menu::new(t("Bewerken", "Edit")).items([
            bewerken(t("Herstel", "Undo"), Box::new(Undo), OsAction::Undo),
            bewerken(t("Opnieuw", "Redo"), Box::new(Redo), OsAction::Redo),
            MenuItem::separator(),
            bewerken(t("Knip", "Cut"), Box::new(Cut), OsAction::Cut),
            bewerken(t("Kopieer", "Copy"), Box::new(Copy), OsAction::Copy),
            bewerken(t("Plak", "Paste"), Box::new(Paste), OsAction::Paste),
            bewerken(t("Selecteer alles", "Select All"), Box::new(SelectAll), OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action(t("Zoek in terminal", "Find in Terminal"), ZoekTerminal),
        ]),
        Menu::new(t("Weergave", "View")).items([
            MenuItem::action("Git", ToonGit),
            MenuItem::action(t("Bestanden", "Files"), ToonBestanden),
            MenuItem::action(t("Poorten", "Ports"), ToonPoorten),
            MenuItem::action(t("Naar terminal en terug", "To Terminal and Back"), NaarTerminal),
            MenuItem::separator(),
            MenuItem::action(t("Letters groter", "Larger Text"), LettersGroter),
            MenuItem::action(t("Letters kleiner", "Smaller Text"), LettersKleiner),
            MenuItem::action(t("Letters normaal", "Normal Text Size"), LettersGewoon),
            MenuItem::separator(),
            MenuItem::action(t("Schermvullende weergave", "Full Screen"), VolledigScherm),
        ]),
        Menu::new(t("Venster", "Window")).items([
            MenuItem::action(t("Minimaliseer", "Minimize"), Minimaliseer),
            MenuItem::action("Zoom", Zoom),
        ]),
        Menu::new("Help").items([
            MenuItem::action(t("Sneltoetsen", "Keyboard Shortcuts"), Sneltoetsen),
            MenuItem::action(t("Wat is er nieuw", "What's New"), WatIsNieuw),
            MenuItem::action(t("Website van Jera", "Jera Website"), Website),
            MenuItem::separator(),
            MenuItem::action(t("Probleem melden…", "Report a Problem…"), ProbleemMelden),
            MenuItem::action(t("Logboek tonen", "Show Log"), LogboekTonen),
        ]),
    ]);
    // macOS zet zelf de open vensters in het ene menu en het zoekveld in het andere.
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let Some(balk) = app.mainMenu() else { return };
    let laatste = |terug: isize| balk.itemAtIndex(balk.numberOfItems() - terug).and_then(|item| item.submenu());
    app.setWindowsMenu(laatste(2).as_deref());
    app.setHelpMenu(laatste(1).as_deref());
}

/// Het venster van macOS met het icoon en de versie. Een build zonder Jera.app kent die zelf niet.
fn over_jera() {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSAboutPanelOptionApplicationName, NSAboutPanelOptionApplicationVersion, NSAboutPanelOptionVersion, NSApplication};
    use objc2_foundation::{NSDictionary, NSString};
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let (naam, versie, leeg) = (NSString::from_str("Jera"), NSString::from_str(crate::update::VERSIE), NSString::new());
    // Veilig: de sleutels zijn van AppKit, en bij elk ervan hoort een NSString.
    unsafe {
        let sleutels = [NSAboutPanelOptionApplicationName, NSAboutPanelOptionApplicationVersion, NSAboutPanelOptionVersion];
        let waarden: [&AnyObject; 3] = [&naam, &versie, &leeg];
        let opties = NSDictionary::from_slices(&sleutels, &waarden);
        NSApplication::sharedApplication(mtm).orderFrontStandardAboutPanelWithOptions(&opties);
    }
}
