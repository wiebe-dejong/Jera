//! Toetsenbord en schermlezer, voor elk venster. Wat te klikken is krijgt met `bedien` een rol en een
//! naam, is met Tab te bereiken en doet met Enter of spatie hetzelfde als een klik. De ring van de focus
//! staat er alleen na een toets. Lijsten, menu's en ⌘J van het hoofdvenster staan in
//! `venster/toetsenbord.rs`, een vraag in `dialoog.rs`.

use gpui_kit::{base::input::InputAccessibility, *};

use crate::taal::t;
use crate::thema::{self as t, Thema};
use crate::venster::{B_PLUS, knop_vak};

actions!(toegankelijk, [Verder, Terug]);

/// In een vak met deze context gaat Tab uit een tekstveld naar het volgende onderdeel. Anders springt hij
/// daar in. Bij het vak hoort `tab_eruit`.
pub const TAB_ERUIT: &str = "TabEruit";

pub fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("tab", Verder, Some("TabEruit > Input")), KeyBinding::new("shift-tab", Terug, Some("TabEruit > Input"))]);
}

pub fn tab_eruit<E: InteractiveElement>(vak: E) -> E {
    vak.on_action(|_: &Verder, window, cx| window.focus_next(cx)).on_action(|_: &Terug, window, cx| window.focus_prev(cx))
}

/// De rand van wat de focus heeft: `streep` dik in `ink`, binnen het vlak, zodat er niets verschuift.
pub fn ring<S: Styled>(vlak: S, th: &Thema) -> S {
    vlak.shadow(vec![BoxShadow {
        color: rgb(th.ink).into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(t::STREEP),
        inset: true,
    }])
}

pub trait Bedien: StatefulInteractiveElement + Styled {
    /// Met Tab te bereiken, met de ring erom. Een klik laat de focus waar hij is, zodat ik daarna verder
    /// typ in de sessie of de editor.
    fn bereikbaar(self, th: &Thema) -> Self {
        self.tab_index(0).focus_visible(|d| ring(d, th)).on_any_mouse_down(|_, window, _| window.prevent_default())
    }

    /// `bereikbaar`, en te vinden voor een schermlezer als `rol` met deze naam.
    fn bedien(self, rol: Role, naam: impl Into<SharedString>, th: &Thema) -> Self {
        self.role(rol).aria_label(naam).bereikbaar(th)
    }

    /// Een tab in een rij. Alleen de actieve is met Tab te bereiken, daarna gaan de pijlen links en
    /// rechts naar de andere: `focus` is van de rij en hoort bij de actieve.
    fn tab(self, actief: bool, focus: &FocusHandle, naam: impl Into<SharedString>, th: &Thema) -> Self {
        let d = self.role(Role::Tab).aria_label(naam).aria_selected(actief);
        let d = if actief { d.track_focus(&focus.clone().tab_stop(true)).focus_visible(|d| ring(d, th)) } else { d };
        d.on_any_mouse_down(|_, window, _| window.prevent_default())
    }
}

/// Welke tab een pijl kiest, vanaf tab `nu` van `aantal`.
pub fn andere_tab(toets: &Keystroke, nu: usize, aantal: usize) -> Option<usize> {
    let nieuw = match toets.key.as_str() {
        _ if toets.modifiers.modified() => return None,
        "left" => nu.checked_sub(1)?,
        "right" => nu + 1,
        "home" => 0,
        "end" => aantal.checked_sub(1)?,
        _ => return None,
    };
    (nieuw < aantal).then_some(nieuw)
}

impl<E: StatefulInteractiveElement + Styled> Bedien for E {}

/// Een gewone knop met dit woord.
pub fn knop(th: &Thema, id: impl Into<ElementId>, woord: impl Into<SharedString>) -> Stateful<Div> {
    let woord = woord.into();
    knop_vak(th).id(id).child(woord.clone()).bedien(Role::Button, woord, th)
}

/// Een teken dat een knop is, zoals de + in de linkerkolom. Nog niet met Tab te bereiken: in een lijst
/// gaan de pijlen ernaartoe.
pub fn tekenknop(th: &Thema, id: impl Into<ElementId>, teken: &'static str, naam: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(naam)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(B_PLUS))
        .h_full()
        .text_color(rgb(th.mute))
        .hover(|d| d.text_color(rgb(th.ink)))
        .child(teken)
}

/// Het kruis dat iets sluit.
pub fn kruis(th: &Thema, id: impl Into<ElementId>) -> Stateful<Div> {
    tekenknop(th, id, "×", t("sluiten", "close")).bereikbaar(th)
}

/// Zet de focus op het volgende of vorige onderdeel binnen `vak`. Aan het eind blijft hij staan.
pub fn stap_in(vak: &FocusHandle, terug: bool, window: &mut Window, cx: &mut App) -> bool {
    let voor = window.focused(cx);
    if terug { window.focus_prev(cx) } else { window.focus_next(cx) }
    let gelukt = vak.contains_focused(window, cx) && !vak.is_focused(window) && window.focused(cx) != voor;
    if let Some(voor) = voor.filter(|_| !gelukt) {
        window.focus(&voor, cx);
    }
    gelukt
}

/// De naam van een invoerveld voor een schermlezer.
pub fn veld_naam(naam: &'static str) -> InputAccessibility {
    InputAccessibility::new(Some(Role::TextInput)).with_label(Some(naam.into()))
}

/// Of `focus` de focus heeft en ik met het toetsenbord bezig ben: dan is de rand te zien.
pub fn zichtbaar(focus: &FocusHandle, window: &Window) -> bool {
    focus.is_focused(window) && window.last_input_was_keyboard()
}

/// Hoe ver een toets een lijst of bladzijde schuift.
#[derive(Clone, Copy, PartialEq)]
pub enum Rol {
    /// Zoveel punten omlaag, of omhoog als het negatief is.
    Op(f32),
    /// Zoveel punten naar rechts.
    Opzij(f32),
    Begin,
    Eind,
}

/// Wat deze toets schuift, in een vlak dat zo hoog is.
pub fn rol(toets: &Keystroke, hoog: Pixels) -> Option<Rol> {
    let regel = 3.0 * t::H_RIJ;
    // Een stukje van de vorige bladzijde blijft staan.
    let blad = (f32::from(hoog) - 2.0 * t::H_RIJ).max(regel);
    let m = toets.modifiers;
    if m.control || m.alt || m.function && !matches!(toets.key.as_str(), "home" | "end" | "pageup" | "pagedown" | "up" | "down" | "left" | "right") {
        return None;
    }
    Some(match toets.key.as_str() {
        "up" if m.platform => Rol::Begin,
        "down" if m.platform => Rol::Eind,
        _ if m.platform => return None,
        "up" => Rol::Op(-regel),
        "down" => Rol::Op(regel),
        "left" => Rol::Opzij(-regel),
        "right" => Rol::Opzij(regel),
        "pageup" => Rol::Op(-blad),
        "pagedown" => Rol::Op(blad),
        "space" if m.shift => Rol::Op(-blad),
        "space" => Rol::Op(blad),
        "home" => Rol::Begin,
        "end" => Rol::Eind,
        _ => return None,
    })
}

/// Schuift een vlak met deze greep.
pub fn schuif(greep: &ScrollHandle, rol: Rol) {
    let (nu, meest) = (greep.offset(), greep.max_offset());
    let tussen = |waarde: Pixels, meest: Pixels| waarde.min(px(0.0)).max(-meest);
    greep.set_offset(match rol {
        Rol::Op(y) => point(nu.x, tussen(nu.y - px(y), meest.y)),
        Rol::Opzij(x) => point(tussen(nu.x - px(x), meest.x), nu.y),
        Rol::Begin => point(nu.x, px(0.0)),
        Rol::Eind => point(nu.x, -meest.y),
    });
}

/// Schuift een lijst met rijen van verschillende hoogte.
pub fn schuif_lijst(lijst: &ListState, rol: Rol) {
    match rol {
        Rol::Op(y) => lijst.scroll_by(px(y)),
        Rol::Opzij(_) => {}
        Rol::Begin => lijst.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.0) }),
        Rol::Eind => lijst.scroll_to_end(),
    }
}

/// Voor een proef: bewaart elke seconde wat een schermlezer van dit venster ziet als json, op de plek
/// in de variabele `naam`. Vraagt het eerst zelf aan de eigen vensters, want zonder schermlezer maakt
/// GPUI die boom niet.
#[cfg(feature = "schermafdruk")]
pub fn bewaar_boom<T: 'static>(naam: &str, window: &mut Window, cx: &mut Context<T>) {
    use objc2::{msg_send, rc::Retained, runtime::AnyObject};
    fn vraag(vlak: &AnyObject) {
        // Veilig: op de main thread, en elk NSView kent deze twee.
        unsafe {
            let _: Option<Retained<AnyObject>> = msg_send![vlak, accessibilityChildren];
            let onder: Retained<objc2_foundation::NSArray<AnyObject>> = msg_send![vlak, subviews];
            onder.iter().for_each(|vlak| vraag(&vlak));
        }
    }
    let Ok(pad) = std::env::var(naam) else { return };
    cx.spawn_in(window, async move |this, cx| {
        loop {
            cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
            if let Some(mtm) = objc2::MainThreadMarker::new() {
                for venster in objc2_app_kit::NSApplication::sharedApplication(mtm).windows() {
                    // Veilig: zie hierboven.
                    let vlak: Option<Retained<AnyObject>> = unsafe { msg_send![&*venster, contentView] };
                    vlak.iter().for_each(|vlak| vraag(vlak));
                }
            }
            let gedaan = this.update_in(cx, |_, window, _| {
                window.refresh();
                if let Some(boom) = window.debug_a11y_tree_json() {
                    let _ = std::fs::write(&pad, boom);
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
    use super::{Rol, andere_tab, rol};
    use gpui_kit::{Keystroke, px};

    #[test]
    fn pijlen_lopen_langs_de_tabs() {
        let naar = |toets: &'static str, nu| andere_tab(&Keystroke::parse(toets).unwrap(), nu, 3);
        assert_eq!([naar("left", 0), naar("left", 2), naar("right", 1), naar("right", 2)], [None, Some(1), Some(2), None]);
        assert_eq!([naar("home", 2), naar("end", 0), naar("cmd-right", 0)], [Some(0), Some(2), None]);
    }

    #[test]
    fn toetsen_schuiven() {
        let r = |toets: &'static str| rol(&Keystroke::parse(toets).unwrap(), px(500.0));
        assert!(r("down") == Some(Rol::Op(78.0)) && r("up") == Some(Rol::Op(-78.0)));
        assert!(r("space") == Some(Rol::Op(448.0)) && r("shift-space") == Some(Rol::Op(-448.0)));
        assert!(r("cmd-down") == Some(Rol::Eind) && r("home") == Some(Rol::Begin));
        assert!(r("cmd-c").is_none() && r("a").is_none() && r("ctrl-down").is_none());
    }
}
