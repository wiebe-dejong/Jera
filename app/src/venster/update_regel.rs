//! De update in beeld: een regel links in de statusbalk, met de vraag bij het herstarten en de
//! notities van wat er nieuw is. Wat er gebeurt staat in `update.rs`.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{prelude::FluentBuilder, *};

use super::{Regel, Staat, Waarom};
use crate::{
    dialoog::{self, Dialoog},
    opslag,
    taal::{engels, t},
    thema::{self as t, Thema},
    toegankelijk::{Bedien, knop, rol, schuif, zichtbaar},
    venster::knop_uit,
};

/// Wat er over het venster staat: niets, de vraag of de notities.
static OPEN: AtomicU8 = AtomicU8::new(DICHT);
const DICHT: u8 = 0;
const VRAAG: u8 = 1;
const NOTITIES: u8 = 2;
/// Het commando staat op het klembord.
const GEKOPIEERD: u8 = 3;

fn open(wat: u8, cx: &mut App) {
    OPEN.store(wat, Ordering::Relaxed);
    cx.refresh_windows();
}

/// De regel, leeg als er niets te melden is. Het getal is het aantal sessies dat nog niet klaar is.
#[derive(IntoElement)]
pub struct UpdateRegel(pub usize);

impl RenderOnce for UpdateRegel {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        div().size_full().children(regel(self.0, window))
    }
}

fn regel(bezig: usize, window: &Window) -> Option<AnyElement> {
    let th = t::thema(window);
    let staat = super::staat();
    let nieuws = opslag::slot(&super::BEELD).nieuws.clone();
    let open_nu = OPEN.load(Ordering::Relaxed);
    let (tekst, knop) = match &staat {
        Staat::Rust if nieuws.is_empty() => return None,
        Staat::Rust => (
            format!("Jera {}", super::versie()),
            Some(knop(th, "update-nieuws", t("wat is er nieuw", "what's new")).on_click(|_, _, cx| open(NOTITIES, cx))),
        ),
        Staat::Ophalen(versie, deel) => (
            format!("Jera {versie} {}{}", t("ophalen", "downloading"), deel.map(|deel| format!(" {deel}%")).unwrap_or_default()),
            None,
        ),
        Staat::Klaar(versie) => (
            format!("Jera {versie} {}", t("staat klaar", "is ready")),
            Some(knop(th, "update-herstart", t("herstarten", "restart")).on_click(move |_, _, cx| klik_herstart(bezig, cx))),
        ),
        Staat::Mislukt(versie, waarom) => (
            format!("Jera {versie}: {}", woord(*waarom)),
            match waarom {
                Waarom::StartNiet => None,
                Waarom::Rechten | Waarom::AlleenLezen if open_nu == GEKOPIEERD => {
                    Some(knop_uit(th).id("update-gekopieerd").child(t("gekopieerd", "copied")))
                }
                Waarom::Rechten | Waarom::AlleenLezen => {
                    Some(knop(th, "update-commando", t("kopieer commando", "copy command")).on_click(
                        |_, _, cx| {
                            super::kopieer_commando(cx);
                            open(GEKOPIEERD, cx);
                        },
                    ))
                }
                _ => Some(knop(th, "update-opnieuw", t("opnieuw", "try again")).on_click(|_, _, cx| {
                    super::opnieuw();
                    cx.refresh_windows();
                })),
            },
        ),
    };
    let weg = matches!(staat, Staat::Rust | Staat::Mislukt(..)).then(|| {
        div()
            .id("update-weg")
            .flex()
            .flex_none()
            .items_center()
            .h_full()
            .px(px(t::GAP))
            .text_color(rgb(th.mute))
            .hover(|d| d.text_color(rgb(th.ink)))
            .child("×")
            .bedien(Role::Button, t("Sluiten", "Close"), th)
            .on_click(|_, _, cx| {
                match super::staat() {
                    Staat::Rust => super::nieuws_gezien(),
                    _ => super::klik_weg(),
                }
                open(DICHT, cx);
            })
    });
    let over = (open_nu == VRAAG && matches!(staat, Staat::Klaar(_))).then(|| vraag(bezig, th));
    Some(
        div()
            .flex()
            .items_center()
            .h_full()
            .min_w_0()
            .pl(px(t::PAD))
            .gap(px(t::GAP))
            .child(
                div()
                    .id("update-tekst")
                    .role(Role::Status)
                    .aria_label(tekst.clone())
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(th.mute))
                    .child(tekst),
            )
            .children(knop)
            .children(weg)
            .children(over)
            .into_any_element(),
    )
}

fn woord(waarom: Waarom) -> &'static str {
    match waarom {
        Waarom::Verbinding => t("geen verbinding", "no connection"),
        Waarom::Vol => t("te weinig schijfruimte", "not enough disk space"),
        Waarom::Rechten => t("geen schrijfrecht", "no write access"),
        Waarom::AlleenLezen => t("alleen-lezen plek", "read-only location"),
        Waarom::Handtekening => t("handtekening klopt niet", "signature does not match"),
        Waarom::StartNiet => t("start niet op deze Mac", "does not start on this Mac"),
        Waarom::Anders => t("plaatsen mislukt", "install failed"),
    }
}

fn klik_herstart(bezig: usize, cx: &mut App) {
    if bezig > 0 {
        open(VRAAG, cx);
    } else {
        super::herstart(cx);
    }
}

/// De vraag of Jera nu mag herstarten, met het aantal sessies dat dan stopt.
fn vraag(bezig: usize, th: &Thema) -> Dialoog {
    let aantal = match (engels(), bezig) {
        (false, 1) => "1 sessie is nog niet klaar".into(),
        (false, n) => format!("{n} sessies zijn nog niet klaar"),
        (true, 1) => "1 session is not done yet".into(),
        (true, n) => format!("{n} sessions are not done yet"),
    };
    Dialoog::new(t("Jera herstarten?", "Restart Jera?"), |_, _, cx| open(DICHT, cx))
        .inhoud(div().when(bezig > 0, |d| d.p(px(t::PAD)).child(aantal)))
        .knop(knop(th, "update-annuleren", t("Annuleren", "Cancel")).on_click(|_, _, cx| open(DICHT, cx)))
        .knop(dialoog::hoofd(th, "update-toch", t("Toch herstarten", "Restart anyway")).on_click(|_, _, cx| {
            open(DICHT, cx);
            super::herstart(cx);
        }))
}

/// Toont de notities, ook als er niets klaarstaat.
pub fn toon_notities(cx: &mut App) {
    open(NOTITIES, cx);
}

/// De notities over het hoofdvenster, zolang ze open zijn: wat er nieuw is sinds de vorige versie, of
/// anders wat er in deze versie zit.
#[derive(IntoElement)]
pub struct Notities;

impl RenderOnce for Notities {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div().when(OPEN.load(Ordering::Relaxed) == NOTITIES, |d| d.child(notities(window, cx)))
    }
}

fn notities(window: &mut Window, cx: &mut App) -> Dialoog {
    let th = t::thema(window);
    let mut nieuws = opslag::slot(&super::BEELD).nieuws.clone();
    if nieuws.is_empty() {
        nieuws = super::notities(super::WIJZIGINGEN, None, super::versie());
    }
    let meer = nieuws.len() > 1;
    let versies = nieuws.into_iter().map(|(versie, regels)| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .when(meer, |d| d.child(div().font_weight(FontWeight::BOLD).child(versie)))
            .children(regels.into_iter().map(|regel| match regel {
                Regel::Kop(kop) => div().pt(px(4.0)).text_color(rgb(th.mute)).child(kop_woord(&kop)),
                Regel::Punt(punt) => div()
                    .flex()
                    .gap(px(t::GAP))
                    .child(div().flex_none().text_color(rgb(th.mute)).child("-"))
                    .child(div().flex_1().min_w_0().child(punt)),
            }))
    });
    let greep = window.use_keyed_state("notities-rol", cx, |_, cx| (ScrollHandle::new(), cx.focus_handle().tab_stop(true)));
    let (greep, focus) = greep.read(cx).clone();
    let (schuift, hoog) = (greep.clone(), window.viewport_size().height * 0.6);
    let tekst = div()
        .id("update-notities")
        .role(Role::Document)
        .aria_label(t("Wat is er nieuw", "What's new"))
        .track_focus(&focus)
        .when(zichtbaar(&focus, window), |d| crate::toegankelijk::ring(d, th))
        .on_key_down(move |e, window, cx| {
            if let Some(rol) = rol(&e.keystroke, hoog) {
                schuif(&schuift, rol);
                cx.stop_propagation();
                window.refresh();
            }
        })
        .flex()
        .flex_col()
        .gap(px(t::PAD))
        .max_h(hoog)
        .overflow_y_scroll()
        .track_scroll(&greep)
        .p(px(t::PAD))
        .whitespace_normal()
        .children(versies);
    Dialoog::new(format!("{} Jera {}", t("Nieuw in", "New in"), super::versie()), |_, _, cx| sluit_notities(cx))
        .inhoud(tekst)
        .knop(knop(th, "update-sluit", t("Sluiten", "Close")).on_click(|_, _, cx| sluit_notities(cx)))
}

/// De koppen van `CHANGELOG.md` in de gekozen taal; de punten eronder zijn Engels.
fn kop_woord(kop: &str) -> SharedString {
    match kop {
        "Added" => t("Nieuw", "Added").into(),
        "Changed" => t("Anders", "Changed").into(),
        "Fixed" => t("Opgelost", "Fixed").into(),
        "Removed" => t("Verwijderd", "Removed").into(),
        _ => kop.to_string().into(),
    }
}

fn sluit_notities(cx: &mut App) {
    super::nieuws_gezien();
    open(DICHT, cx);
}

/// Voor de testhulp: "update klaar", "update ophalen", "update nieuws", "update vraag" en de rest
/// zetten die staat in beeld; "update herstart" en "update opnieuw" drukken op de knop.
#[cfg(feature = "schermafdruk")]
pub fn test_stap(stap: &str, cx: &mut App) {
    let versie = || "0.6.0".to_string();
    let mislukt = |waarom| super::zet(Staat::Mislukt(versie(), waarom));
    match stap {
        "ophalen" => super::zet(Staat::Ophalen(versie(), Some(43))),
        "klaar" => super::zet(Staat::Klaar(versie())),
        "vraag" => open(VRAAG, cx),
        "nieuws" | "notities" => {
            super::zet(Staat::Rust);
            opslag::slot(&super::BEELD).nieuws = super::notities(super::WIJZIGINGEN, Some("0.5.8"), "0.6.0");
            if stap == "notities" {
                open(NOTITIES, cx);
            }
        }
        "verbinding" => mislukt(Waarom::Verbinding),
        "vol" => mislukt(Waarom::Vol),
        "rechten" => mislukt(Waarom::Rechten),
        "handtekening" => mislukt(Waarom::Handtekening),
        "startniet" => mislukt(Waarom::StartNiet),
        // Na de herstart staat er niets meer klaar; anders bleef een proef herstarten.
        "herstart" if matches!(super::staat(), Staat::Klaar(_)) => super::herstart(cx),
        "opnieuw" => super::opnieuw(),
        "weg" => super::klik_weg(),
        _ => {}
    }
    cx.refresh_windows();
}
