//! De instellingen, in de menubalk onder Jera. Ze staan in
//! `~/Library/Application Support/Jera/instellingen.json`.

use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui_kit::*;

use crate::openen::{NieuwProject, OpenProject};
use crate::taal::{self, t};

actions!(jera, [IconenKleur, IconenZed, TaalNederlands, TaalEngels, Stop, AndereComputer]);

/// Zet een andere computer in de wisselaar, of haalt hem eruit. Het venster doet het.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = jera, no_json)]
pub struct KiesComputer(pub String);

/// De andere Macs op Tailscale, voor het menu Computers.
static MACS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Zo vaak kijkt Jera welke Macs er op Tailscale staan.
const TAILSCALE_ELKE: Duration = Duration::from_secs(60);

/// De iconen in de bestandsboom: van Zed (de standaard) of in kleur (GitLab en Catppuccin).
static ZED: AtomicBool = AtomicBool::new(true);

pub fn zed() -> bool {
    ZED.load(Ordering::Relaxed)
}

fn bestand() -> PathBuf {
    crate::gegevens().join("instellingen.json")
}

fn lees() -> serde_json::Value {
    std::fs::read_to_string(bestand()).ok().and_then(|tekst| serde_json::from_str(&tekst).ok()).unwrap_or_default()
}

/// Het adres van Hidde, voor het paneel Vandaag. Alleen met de hand in het bestand te zetten.
pub fn hidde() -> Option<String> {
    lees()["hidde"].as_str().map(String::from)
}

/// Zet `sleutel` op `waarde`; de andere instellingen blijven staan.
fn bewaar(sleutel: &str, waarde: &str) {
    let mut json = lees();
    json[sleutel] = waarde.into();
    let pad = bestand();
    if let Some(map) = pad.parent() {
        let _ = std::fs::create_dir_all(map);
    }
    let _ = std::fs::write(pad, json.to_string());
}

/// Leest de instellingen en zet het menu.
pub fn init(cx: &mut App) {
    let json = lees();
    ZED.store(json["iconen"] != "kleur", Ordering::Relaxed);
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
    cx.spawn(async move |cx: &mut AsyncApp| {
        loop {
            let macs = cx.background_executor().spawn(async { crate::afstand::macs_op_tailscale() }).await;
            if *MACS.lock().unwrap() != macs {
                *MACS.lock().unwrap() = macs;
                cx.update(menu);
            }
            cx.background_executor().timer(TAILSCALE_ELKE).await;
        }
    })
    .detach();
}

/// Zet het menu opnieuw, als de computers in de wisselaar veranderden.
pub fn ververs_menu(cx: &mut App) {
    menu(cx);
}

/// Computers: de Macs op Tailscale en die ik met de hand toevoegde, met een vinkje als ze in de wisselaar staan.
fn computers_menu() -> Menu {
    let gekozen = crate::afstand::computers();
    let mut alle = MACS.lock().unwrap().clone();
    alle.extend(gekozen.iter().filter(|c| !alle.contains(c)).cloned().collect::<Vec<_>>());
    let mut items = vec![MenuItem::Action {
        name: "mac".into(),
        action: Box::new(AndereComputer),
        os_action: None,
        checked: true,
        disabled: true,
    }];
    items.extend(alle.into_iter().map(|c| {
        let kort = crate::afstand::kort(&c);
        let naam = if kort == c { c.clone() } else { format!("{kort}   {c}") };
        keuze(&naam, KiesComputer(c.clone()), gekozen.contains(&c))
    }));
    items.push(MenuItem::separator());
    items.push(MenuItem::action(t("andere naam…", "other name…"), AndereComputer));
    Menu::new(t("Computers", "Computers")).items(items)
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
        MenuItem::submenu(computers_menu()),
        MenuItem::separator(),
        MenuItem::action(t("Stop Jera", "Quit Jera"), Stop),
    ])]);
}
