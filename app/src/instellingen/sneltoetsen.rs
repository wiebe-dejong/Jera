use gpui_kit::*;

use super::{
    LettersGewoon, LettersGroter, LettersKleiner, Minimaliseer, NaarTerminal, Stop, ToonBestanden, ToonGit, ToonPoorten, Verberg, VerbergAndere,
    VolledigScherm, ZoekTerminal,
};
use crate::documenten::{Bewaar, SluitTab, VolgendeTab, VorigeTab, Wissel};
use crate::melden::{Escape, Sluit, venster_kop, venster_opties};
use crate::openen::{NieuwProject, OpenProject};
use crate::taal::t;
use crate::thema;
use crate::toegankelijk::{rol, schuif};

struct Venster(AnyWindowHandle);

impl Global for Venster {}

pub fn open(cx: &mut App) {
    if let Some(Venster(venster)) = cx.try_global::<Venster>() {
        let venster = *venster;
        if venster.update(cx, |_, window, _| window.activate_window()).is_ok() {
            return;
        }
    }
    let rijen: usize = groepen(&cx.key_bindings().borrow()).iter().map(|(_, rijen)| rijen.len() + 1).sum();
    let scherm = cx.primary_display().map_or(900.0, |scherm| f32::from(scherm.visible_bounds().size.height));
    let hoog = (thema::H_TITELBALK + 16.0 + rijen as f32 * thema::H_RIJ).min(scherm);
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

type Groep = (&'static str, Vec<(&'static str, String)>);

fn sneltoets(keymap: &Keymap, actie: &dyn Action) -> String {
    let binding = keymap.bindings_for_action(actie).next_back();
    binding.map_or_else(String::new, |binding| binding.keystrokes().iter().map(|toets| teken(toets.inner())).collect())
}

fn teken(toets: &Keystroke) -> String {
    let Modifiers { control, alt, shift, platform, .. } = toets.modifiers;
    let tekens = [(control, "⌃"), (alt, "⌥"), (shift, "⇧"), (platform, "⌘")];
    let tekens: String = tekens.into_iter().filter_map(|(aan, teken)| aan.then_some(teken)).collect();
    tekens + &toets.key.to_uppercase()
}

fn groepen(keymap: &Keymap) -> [Groep; 5] {
    let toets = |actie: &dyn Action| sneltoets(keymap, actie);
    [
        ("Jera", vec![
            (t("Openen", "Open"), toets(&OpenProject)),
            (t("Nieuw project", "New project"), toets(&NieuwProject)),
            (t("Verberg Jera", "Hide Jera"), toets(&Verberg)),
            (t("Verberg andere", "Hide others"), toets(&VerbergAndere)),
            (t("Minimaliseer", "Minimize"), toets(&Minimaliseer)),
            (t("Stop Jera", "Quit Jera"), toets(&Stop)),
        ]),
        (t("Weergave", "View"), vec![
            ("Git", toets(&ToonGit)),
            (t("Bestanden", "Files"), toets(&ToonBestanden)),
            (t("Poorten", "Ports"), toets(&ToonPoorten)),
            (t("Schermvullende weergave", "Full screen"), toets(&VolledigScherm)),
            (t("Naar terminal en terug", "To terminal and back"), toets(&NaarTerminal)),
        ]),
        (t("Buiten de terminal", "Outside the terminal"), vec![
            (t("Volgend onderdeel, vorig onderdeel", "Next item, previous item"), "⇥  ⇧⇥".into()),
            (t("Door een lijst", "Through a list"), "↑  ↓".into()),
            (t("Openklappen, dichtklappen", "Expand, collapse"), "→  ←".into()),
            (t("Kiezen", "Choose"), "↩".into()),
            (t("Menu van een regel", "Menu of a row"), "⌃↩".into()),
            (t("Sessie verplaatsen", "Move session"), "⌥↑  ⌥↓".into()),
            (t("Tab van een project sluiten", "Close project tab"), "⌫".into()),
            (t("Sluiten, of terug naar de terminal", "Close, or back to the terminal"), "esc".into()),
        ]),
        ("Terminal", vec![
            (t("Kopiëren", "Copy"), "⌘C".into()),
            (t("Plakken", "Paste"), "⌘V".into()),
            (t("Alles selecteren", "Select all"), "⌘A".into()),
            (t("Zoeken", "Find"), toets(&ZoekTerminal)),
            (t("Geschiedenis wissen", "Clear history"), "⌘K".into()),
            (t("Letters groter, kleiner, normaal", "Text larger, smaller, normal"), [toets(&LettersGroter), toets(&LettersKleiner), toets(&LettersGewoon)].join("  ")),
            (t("Bladeren", "Scroll"), "⇧PageUp  ⇧PageDown".into()),
            (t("Link of bestand openen", "Open link or file"), t("⌘-klik", "⌘-click").into()),
        ]),
        (t("Documenten", "Documents"), vec![
            (t("Opslaan", "Save"), toets(&Bewaar)),
            (t("Lezen of bewerken", "Read or edit"), toets(&Wissel)),
            (t("Tab sluiten", "Close tab"), toets(&SluitTab)),
            (t("Vorige tab", "Previous tab"), toets(&VorigeTab)),
            (t("Volgende tab", "Next tab"), toets(&VolgendeTab)),
        ]),
    ]
}

struct Sneltoetsen {
    focus: FocusHandle,
    greep: ScrollHandle,
}

impl Render for Sneltoetsen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = thema::thema(window);
        let hoog = window.viewport_size().height - px(thema::H_TITELBALK);
        let regel = || div().flex().flex_none().items_center().h(px(thema::H_RIJ)).px(px(thema::PAD));
        let rijen = groepen(&cx.key_bindings().borrow()).into_iter().flat_map(|(kop, rijen)| {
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
        thema::vlak(div(), th)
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

#[cfg(test)]
mod tests {
    use gpui_kit::{KeyBinding, Keymap, Keystroke};

    use super::{ToonGit, groepen, teken};

    fn keymap() -> Keymap {
        Keymap::new(crate::instellingen::toetsen().into_iter().chain(crate::documenten::toetsen()).collect())
    }

    #[test]
    fn toets_zoals_macos_hem_schrijft() {
        let teken = |toets| teken(&Keystroke::parse(toets).unwrap());
        assert_eq!(teken("cmd-o"), "⌘O");
        assert_eq!(teken("cmd-shift-alt-ctrl-f"), "⌃⌥⇧⌘F");
        assert_eq!(teken("cmd-shift-["), "⇧⌘[");
        assert_eq!(teken("cmd--"), "⌘-");
    }

    #[test]
    fn elke_regel_heeft_een_toets() {
        for (kop, rijen) in groepen(&keymap()) {
            for (wat, toets) in rijen {
                assert!(toets.split("  ").all(|toets| !toets.is_empty()), "{kop}, {wat}: {toets:?}");
            }
        }
    }

    #[test]
    fn het_venster_volgt_de_keymap() {
        let toets = |keymap: &Keymap| groepen(keymap)[1].1[0].1.clone();
        let mut keymap = keymap();
        assert_eq!(toets(&keymap), "⇧⌘G");
        keymap.add_bindings([KeyBinding::new("ctrl-cmd-y", ToonGit, None)]);
        assert_eq!(toets(&keymap), "⌃⌘Y");
    }
}
