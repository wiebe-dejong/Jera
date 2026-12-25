//! De update in beeld: een regel links in de statusbalk, met de vraag bij het herstarten en de
//! notities van wat er nieuw is. Wat er gebeurt staat in `update.rs`.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{prelude::FluentBuilder, *};

use super::{Regel, Staat, Waarom};
use crate::{
    opslag,
    taal::{engels, t},
    thema::{self as t, Thema},
    venster::{knop_uit, knop_vak},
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
            Some(knop_vak(th).id("update-nieuws").child(t("wat is er nieuw", "what's new")).on_click(|_, _, cx| open(NOTITIES, cx))),
        ),
        Staat::Ophalen(versie, deel) => (
            format!("Jera {versie} {}{}", t("ophalen", "downloading"), deel.map(|deel| format!(" {deel}%")).unwrap_or_default()),
            None,
        ),
        Staat::Klaar(versie) => (
            format!("Jera {versie} {}", t("staat klaar", "is ready")),
            Some(knop_vak(th).id("update-herstart").child(t("herstarten", "restart")).on_click(move |_, _, cx| klik_herstart(bezig, cx))),
        ),
        Staat::Mislukt(versie, waarom) => (
            format!("Jera {versie}: {}", woord(*waarom)),
            match waarom {
                Waarom::StartNiet => None,
                Waarom::Rechten | Waarom::AlleenLezen if open_nu == GEKOPIEERD => {
                    Some(knop_uit(th).id("update-gekopieerd").child(t("gekopieerd", "copied")))
                }
                Waarom::Rechten | Waarom::AlleenLezen => {
                    Some(knop_vak(th).id("update-commando").child(t("kopieer installatiecommando", "copy install command")).on_click(
                        |_, _, cx| {
                            super::kopieer_commando(cx);
                            open(GEKOPIEERD, cx);
                        },
                    ))
                }
                _ => Some(knop_vak(th).id("update-opnieuw").child(t("opnieuw", "try again")).on_click(|_, _, cx| {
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
            .on_click(|_, _, cx| {
                match super::staat() {
                    Staat::Rust => super::nieuws_gezien(),
                    _ => super::klik_weg(),
                }
                open(DICHT, cx);
            })
    });
    let over = match open_nu {
        VRAAG if matches!(staat, Staat::Klaar(_)) => Some(vraag(bezig, th, window)),
        NOTITIES => Some(notities(&nieuws, th, window)),
        _ => None,
    };
    Some(
        div()
            .flex()
            .items_center()
            .h_full()
            .min_w_0()
            .pl(px(t::PAD))
            .gap(px(t::GAP))
            .child(div().min_w_0().truncate().text_color(rgb(th.mute)).child(tekst))
            .children(knop)
            .children(weg)
            .children(over)
            .into_any_element(),
    )
}

fn woord(waarom: Waarom) -> &'static str {
    match waarom {
        Waarom::Verbinding => t("ophalen mislukt, geen verbinding", "download failed, no connection"),
        Waarom::Vol => t("te weinig schijfruimte", "not enough disk space"),
        Waarom::Rechten => t("geen schrijfrecht in de map van Jera", "no write access to Jera's folder"),
        Waarom::AlleenLezen => t("Jera staat op een alleen-lezen plek", "Jera is in a read-only place"),
        Waarom::Handtekening => t("handtekening klopt niet, niet geplaatst", "signature does not match, not installed"),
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
fn vraag(bezig: usize, th: &'static Thema, window: &Window) -> AnyElement {
    let aantal = match (engels(), bezig) {
        (false, 1) => "1 sessie is nog niet klaar".into(),
        (false, n) => format!("{n} sessies zijn nog niet klaar"),
        (true, 1) => "1 session is not done yet".into(),
        (true, n) => format!("{n} sessions are not done yet"),
    };
    let knoppen = [
        knop_vak(th).id("update-annuleren").child(t("Annuleren", "Cancel")).on_click(|_, _, cx| open(DICHT, cx)),
        hoofdknop(th).id("update-toch").child(t("Toch herstarten", "Restart anyway")).on_click(|_, _, cx| {
            open(DICHT, cx);
            super::herstart(cx);
        }),
    ];
    dialoog(t("Jera herstarten?", "Restart Jera?").into(), div().when(bezig > 0, |d| d.p(px(t::PAD)).child(aantal)), knoppen.into(), th, window)
}

fn notities(nieuws: &[(String, Vec<Regel>)], th: &'static Thema, window: &Window) -> AnyElement {
    let versies = nieuws.iter().map(|(versie, regels)| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .when(nieuws.len() > 1, |d| d.child(div().font_weight(FontWeight::BOLD).child(versie.clone())))
            .children(regels.iter().map(|regel| match regel {
                Regel::Kop(kop) => div().pt(px(4.0)).text_color(rgb(th.mute)).child(kop_woord(kop)),
                Regel::Punt(punt) => div()
                    .flex()
                    .gap(px(t::GAP))
                    .child(div().flex_none().text_color(rgb(th.mute)).child("-"))
                    .child(div().flex_1().min_w_0().child(punt.clone())),
            }))
    });
    let tekst = div()
        .id("update-notities")
        .flex()
        .flex_col()
        .gap(px(t::PAD))
        .max_h(window.viewport_size().height * 0.6)
        .overflow_y_scroll()
        .p(px(t::PAD))
        .whitespace_normal()
        .children(versies);
    let sluit = knop_vak(th).id("update-sluit").child(t("Sluiten", "Close")).on_click(|_, _, cx| sluit_notities(cx));
    let kop = format!("{} Jera {}", t("Nieuw in", "New in"), super::versie());
    dialoog(kop, tekst, vec![sluit], th, window)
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

/// De hoofdknop uit het design system: vlak in `ink`, tekst in `bg`.
fn hoofdknop(th: &Thema) -> Div {
    knop_uit(th).bg(rgb(th.ink)).border_color(rgb(th.ink)).text_color(rgb(th.bg)).font_weight(FontWeight::BOLD)
}

/// Een Dialoog midden over het venster, zoals die bij het sluiten van een tab. Een klik ernaast sluit hem.
fn dialoog(kop: String, inhoud: impl IntoElement, knoppen: Vec<Stateful<Div>>, th: &Thema, window: &Window) -> AnyElement {
    let maat = window.viewport_size();
    let vak = div()
        .flex()
        .flex_col()
        .w(px(420.0))
        .bg(rgb(th.bg))
        .border(px(t::LIJN))
        .border_color(rgb(th.line_strong))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .h(px(t::H_TITELBALK))
                .px(px(t::PAD))
                .bg(rgb(th.bar))
                .border_b(px(t::LIJN))
                .border_color(rgb(th.line))
                .font_weight(FontWeight::BOLD)
                .child(kop),
        )
        .child(inhoud)
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.0))
                .p(px(t::PAD))
                .border_t(px(t::LIJN))
                .border_color(rgb(th.line))
                .children(knoppen),
        );
    let achter = div()
        .id("update-achter")
        .flex()
        .items_center()
        .justify_center()
        .w(maat.width)
        .h(maat.height)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| match OPEN.load(Ordering::Relaxed) {
            NOTITIES => sluit_notities(cx),
            _ => open(DICHT, cx),
        })
        .child(vak);
    deferred(anchored().position(point(px(0.0), px(0.0))).child(achter)).with_priority(3).into_any_element()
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
