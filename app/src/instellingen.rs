//! De instellingen, in de menubalk onder Jera. Ze staan in
//! `~/Library/Application Support/Jera/instellingen.json`.

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

use gpui_kit::*;

use crate::openen::{NieuwProject, OpenProject};
use crate::taal::{self, t};

actions!(jera, [IconenKleur, IconenZed, TaalNederlands, TaalEngels, BerichtVanClaude, Stop]);

/// De iconen in de bestandsboom: van Zed (de standaard) of in kleur (GitLab en Catppuccin).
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

/// De always on laptop, met zijn naam in ssh. Alleen met de hand in het bestand te zetten.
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

/// Zet `sleutel` op `waarde`; de andere instellingen blijven staan.
fn bewaar(sleutel: &str, waarde: impl Into<serde_json::Value>) {
    let mut json = lees();
    // Een bestand met iets anders dan een lijst van instellingen telt als leeg.
    if !json.is_object() {
        json = serde_json::json!({});
    }
    json[sleutel] = waarde.into();
    if let Err(fout) = crate::opslag::schrijf(&bestand(), json.to_string().as_bytes()) {
        crate::logboek::noteer("instellingen", &format!("bewaren: {fout}"));
    }
}

/// Leest de instellingen en zet het menu.
pub fn init(cx: &mut App) {
    let json = lees();
    ZED.store(json["iconen"] != "kleur", Ordering::Relaxed);
    BERICHT.store(json["bericht_van_claude"] != false, Ordering::Relaxed);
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
    cx.on_action(|_: &Stop, cx| {
        if !crate::documenten::houd_tegen(cx) {
            cx.quit();
        }
    });
    cx.bind_keys([
        KeyBinding::new("cmd-q", Stop, None),
        KeyBinding::new("cmd-o", OpenProject, None),
        KeyBinding::new("cmd-n", NieuwProject, None),
        // GPUI Kit maakt van Tab en Shift-Tab een focussprong; in de terminal gaan ze naar de sessie.
        KeyBinding::new("tab", NoAction, Some("Terminal")),
        KeyBinding::new("shift-tab", NoAction, Some("Terminal")),
    ]);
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
    cx.set_menus([Menu::new("Jera").items([
        MenuItem::action(t("Openen…", "Open…"), OpenProject),
        MenuItem::action(t("Nieuw project", "New project"), NieuwProject),
        MenuItem::separator(),
        MenuItem::submenu(Menu::new(t("Iconen", "Icons")).items([
            keuze(t("Kleur", "Color"), IconenKleur, !zed()),
            keuze(t("Zwartwit", "Monochrome"), IconenZed, zed()),
        ])),
        MenuItem::submenu(Menu::new(t("Taal", "Language")).items([
            keuze("Nederlands", TaalNederlands, !taal::engels()),
            keuze("English", TaalEngels, taal::engels()),
        ])),
        keuze(t("Claude schrijft commitberichten", "Claude writes commit messages"), BerichtVanClaude, bericht_van_claude()),
        MenuItem::separator(),
        MenuItem::action(t("Stop Jera", "Quit Jera"), Stop),
    ])]);
}
