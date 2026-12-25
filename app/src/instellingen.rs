//! De instellingen, in de menubalk onder Jera. Ze staan in
//! `~/Library/Application Support/Jera/instellingen.json`.

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

use gpui_kit::*;

use crate::openen::{NieuwProject, OpenProject};
use crate::taal::{self, t};

actions!(jera, [IconenKleur, IconenZed, TaalNederlands, TaalEngels, Stop]);

/// De iconen in de bestandsboom: van Zed (de standaard) of in kleur (GitLab en Catppuccin).
static ZED: AtomicBool = AtomicBool::new(true);

pub fn zed() -> bool {
    ZED.load(Ordering::Relaxed)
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
        crate::logboek::noteer("instellingen", &format!("bewaren: {fout}"));
    }
}

/// Leest de instellingen en zet het menu.
pub fn init(cx: &mut App) {
    let json = lees();
    ZED.store(json["iconen"] != "kleur", Ordering::Relaxed);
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
        MenuItem::separator(),
        MenuItem::action(t("Stop Jera", "Quit Jera"), Stop),
    ])]);
}
