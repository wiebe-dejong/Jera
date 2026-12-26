//! Het venster Sneltoetsen, uit het menu Help.

use gpui_kit::*;

use crate::melden::{Escape, Sluit, venster_kop, venster_opties};
use crate::taal::t;
use crate::thema as t;
use crate::toegankelijk::{rol, schuif};

/// Het open venster.
struct Venster(AnyWindowHandle);

impl Global for Venster {}

pub fn open(cx: &mut App) {
    if let Some(Venster(venster)) = cx.try_global::<Venster>() {
        let venster = *venster;
        if venster.update(cx, |_, window, _| window.activate_window()).is_ok() {
            return;
        }
    }
    let rijen: usize = groepen().iter().map(|(_, rijen)| rijen.len() + 1).sum();
    // Op een klein scherm schuift de lijst.
    let scherm = cx.primary_display().map_or(900.0, |scherm| f32::from(scherm.visible_bounds().size.height));
    let hoog = (t::H_TITELBALK + 16.0 + rijen as f32 * t::H_RIJ).min(scherm);
    let options = venster_opties(t("Sneltoetsen", "Keyboard Shortcuts"), size(px(420.0), px(hoog)), cx);
    let geopend = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            cx.observe_window_appearance(window, |_: &mut Sneltoetsen, _, cx| cx.notify()).detach();
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            #[cfg(feature = "schermafdruk")]
            crate::melden::schiet("JERA_SHOT_SNELTOETSEN", window, cx);
            #[cfg(feature = "schermafdruk")]
            crate::toegankelijk::bewaar_boom("JERA_SHOT_BOOM_SNELTOETSEN", window, cx);
            Sneltoetsen { focus, greep: ScrollHandle::new() }
        })
    });
    match geopend {
        Ok((venster, _)) => cx.set_global(Venster(venster)),
        Err(fout) => crate::logboek::noteer("sneltoetsen", &format!("venster: {fout}")),
    }
}

type Groep = (&'static str, Vec<(&'static str, &'static str)>);

/// Per groep wat het doet en de toets. Die in `instellingen::init` en `documenten::init` horen hier ook.
fn groepen() -> [Groep; 5] {
    [
        ("Jera", vec![
            (t("Openen", "Open"), "⌘O"),
            (t("Nieuw project", "New project"), "⌘N"),
            (t("Verberg Jera", "Hide Jera"), "⌘H"),
            (t("Verberg andere", "Hide others"), "⌥⌘H"),
            (t("Minimaliseer", "Minimize"), "⌘M"),
            (t("Stop Jera", "Quit Jera"), "⌘Q"),
        ]),
        (t("Weergave", "View"), vec![
            ("Git", "⇧⌘G"),
            (t("Bestanden", "Files"), "⇧⌘E"),
            (t("Poorten", "Ports"), "⇧⌘P"),
            (t("Schermvullende weergave", "Full screen"), "⌃⌘F"),
            (t("Naar terminal en terug", "To terminal and back"), "⌘J"),
        ]),
        // Wat `venster/toetsenbord.rs` doet zodra de focus niet in de terminal staat.
        (t("Buiten de terminal", "Outside the terminal"), vec![
            (t("Volgend onderdeel, vorig onderdeel", "Next item, previous item"), "⇥  ⇧⇥"),
            (t("Door een lijst", "Through a list"), "↑  ↓"),
            (t("Openklappen, dichtklappen", "Expand, collapse"), "→  ←"),
            (t("Kiezen", "Choose"), "↩"),
            (t("Menu van een regel", "Menu of a row"), "⌃↩"),
            (t("Sessie verplaatsen", "Move session"), "⌥↑  ⌥↓"),
            (t("Tab van een project sluiten", "Close project tab"), "⌫"),
            (t("Sluiten, of terug naar de terminal", "Close, or back to the terminal"), "esc"),
        ]),
        ("Terminal", vec![
            (t("Kopiëren", "Copy"), "⌘C"),
            (t("Plakken", "Paste"), "⌘V"),
            (t("Alles selecteren", "Select all"), "⌘A"),
            (t("Zoeken", "Find"), "⌘F"),
            (t("Geschiedenis wissen", "Clear history"), "⌘K"),
            (t("Letters groter, kleiner, normaal", "Text larger, smaller, normal"), "⌘+  ⌘-  ⌘0"),
            (t("Bladeren", "Scroll"), "⇧PageUp  ⇧PageDown"),
            (t("Link of bestand openen", "Open link or file"), t("⌘-klik", "⌘-click")),
        ]),
        (t("Documenten", "Documents"), vec![
            (t("Opslaan", "Save"), "⌘S"),
            (t("Lezen of bewerken", "Read or edit"), "⌘E"),
            (t("Tab sluiten", "Close tab"), "⌘W"),
            (t("Vorige tab", "Previous tab"), "⇧⌘["),
            (t("Volgende tab", "Next tab"), "⇧⌘]"),
        ]),
    ]
}

struct Sneltoetsen {
    focus: FocusHandle,
    greep: ScrollHandle,
}

impl Render for Sneltoetsen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        let hoog = window.viewport_size().height - px(t::H_TITELBALK);
        let regel = || div().flex().flex_none().items_center().h(px(t::H_RIJ)).px(px(t::PAD));
        let rijen = groepen().into_iter().flat_map(|(kop, rijen)| {
            let rijen = rijen.into_iter().map(move |(wat, toets)| {
                regel()
                    .id(SharedString::from(format!("{kop} {wat}")))
                    .role(Role::ListItem)
                    .aria_label(format!("{wat}, {toets}"))
                    .child(div().flex_1().child(wat))
                    .child(div().text_color(rgb(th.mute)).child(toets))
            });
            let kop = regel().id(kop).role(Role::Heading).aria_label(kop).font_weight(FontWeight::BOLD).child(kop);
            std::iter::once(kop).chain(rijen.collect::<Vec<_>>())
        });
        t::vlak(div(), th)
            .key_context("Los")
            .track_focus(&self.focus)
            .on_action(|_: &Sluit, window, _| window.remove_window())
            .on_action(|_: &Escape, window, _| window.remove_window())
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                if let Some(rol) = rol(&e.keystroke, hoog) {
                    schuif(&this.greep, rol);
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .child(venster_kop(t("Sneltoetsen", "Keyboard Shortcuts"), th))
            .child(div().id("rijen").role(Role::List).flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.greep).py(px(8.0)).children(rijen))
    }
}
