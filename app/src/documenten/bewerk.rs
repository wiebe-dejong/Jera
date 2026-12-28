use gpui_kit::{
    base::input::{Editor, EditorState, InputEditorStyle, InputEvent},
    *,
};

use super::{Doc, Documenten, Gelezen, Soort, gewijzigd, uit_tekst};
use crate::dialoog::{self, Begin, Dialoog};
use crate::taal::t;
use crate::thema::{self as t, Thema};
use crate::toegankelijk::{knop, veld_naam};
use crate::venster::naam;

pub(super) struct Bewerk {
    editor: Entity<EditorState>,
    pub(super) aan: bool,
    pub(super) buiten: bool,
    pub(super) fout: Option<SharedString>,
    _volg: Subscription,
}

pub(super) enum Vraag {
    Sluiten(usize),
    Buiten(usize),
}

impl Doc {
    pub(super) fn bewerkt(&self) -> bool {
        self.bewerk.as_ref().is_some_and(|bewerk| bewerk.aan)
    }

    pub(super) fn gewijzigd(&self, cx: &App) -> bool {
        self.bewerk.as_ref().is_some_and(|bewerk| Some(bewerk.editor.read(cx).value()) != self.tekst)
    }
}

impl Bewerk {
    fn nieuw(id: usize, soort: Soort, tekst: SharedString, window: &mut Window, cx: &mut Context<Documenten>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(window, cx).folding(false).line_number(matches!(soort, Soort::Json | Soort::Tekst)).soft_wrap(soort == Soort::Markdown);
            editor.set_value(tekst, window, cx);
            editor.set_accessibility(veld_naam(t("Tekst", "Text")));
            editor
        });
        let volg = cx.subscribe(&editor, move |docs, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                if let Some(bewerk) = docs.tabs.iter_mut().find(|doc| doc.id == id).and_then(|doc| doc.bewerk.as_mut()) {
                    bewerk.fout = None;
                }
                cx.notify();
            }
        });
        Self { editor, aan: true, buiten: false, fout: None, _volg: volg }
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut App) {
        dialoog::geef_focus(&self.editor.focus_handle(cx), window, cx);
    }

    pub(super) fn neem_over(&mut self, tekst: SharedString, window: &mut Window, cx: &mut App) {
        self.buiten = false;
        self.editor.update(cx, |editor, cx| {
            if editor.value() == tekst {
                return;
            }
            let (kies, scroll) = (editor.selected_range(), editor.scroll_offset());
            let rand = |i: usize| tekst.floor_char_boundary(i);
            editor.set_value(tekst.clone(), window, cx);
            editor.set_selected_range(rand(kies.start)..rand(kies.end), cx);
            editor.set_scroll_offset(scroll, cx);
        });
    }

    pub(super) fn toon(&self, soort: Soort, th: &Thema, window: &Window, cx: &mut App) -> AnyElement {
        let opvulling = match soort {
            Soort::Markdown => {
                let marge = ((window.viewport_size().width - px(super::markdown::BREED)) / 2.0).max(px(32.0));
                Edges { top: px(28.0), bottom: px(28.0), left: marge - px(6.0), right: marge }
            }
            _ => Edges { top: px(8.0), bottom: px(8.0), left: px(0.0), right: px(t::PAD) },
        };
        self.editor.update(cx, |editor, _| {
            editor.set_editor_style(stijl(th));
            editor.set_editor_paddings(opvulling);
        });
        div().size_full().child(Editor::new(&self.editor)).into_any_element()
    }
}

pub fn stijl(th: &Thema) -> InputEditorStyle {
    let kleur = |c: u32| -> Hsla { rgb(c).into() };
    InputEditorStyle {
        foreground: kleur(th.ink),
        muted_foreground: kleur(th.mute),
        background: kleur(th.bg),
        border: kleur(th.line),
        selection: kleur(th.line_strong),
        caret: kleur(th.ink),
        editor_gutter_background: Some(kleur(th.bg)),
        ..Default::default()
    }
}

impl Documenten {
    pub(super) fn wissel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.actief;
        let Some(doc) = self.tabs.get_mut(index) else { return };
        let (id, soort) = (doc.id, doc.soort);
        if soort == Soort::Tekst || doc.tekst.is_none() {
            return;
        }
        match &mut doc.bewerk {
            Some(bewerk) if bewerk.aan => {
                bewerk.aan = false;
                let gelezen = uit_tekst(soort, &bewerk.editor.read(cx).value());
                self.naar_inhoud(window, cx);
                self.vul(id, gelezen, cx);
            }
            Some(bewerk) => {
                bewerk.aan = true;
                bewerk.editor.update(cx, |editor, cx| editor.focus(window, cx));
            }
            None => self.begin(index, window, cx),
        }
        cx.notify();
    }

    pub(super) fn begin(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.tabs.get_mut(index) else { return };
        let Some(tekst) = doc.tekst.clone() else { return };
        let bewerk = Bewerk::nieuw(doc.id, doc.soort, tekst, window, cx);
        if index == self.actief {
            bewerk.focus(window, cx);
        }
        doc.bewerk = Some(bewerk);
    }

    pub(super) fn bewaar(&mut self, index: usize, overschrijf: bool, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.tabs.get_mut(index) else { return true };
        let Some(bewerk) = &mut doc.bewerk else { return true };
        let tekst = bewerk.editor.read(cx).value();
        if doc.tekst.as_ref() == Some(&tekst) {
            return true;
        }
        let gelezen = uit_tekst(doc.soort, &tekst);
        if let Gelezen::Fout(fout) = &gelezen {
            bewerk.fout = Some(fout.clone().into());
            cx.notify();
            return false;
        }
        let zelfde = match gewijzigd(&doc.pad) {
            Some((_, lang)) if doc.tekst.as_ref().is_none_or(|oud| oud.len() as u64 != lang) => Ok(false),
            _ => std::fs::read(&doc.pad).map(|nu| doc.tekst.as_ref().is_some_and(|oud| oud.as_bytes() == nu)),
        };
        bewerk.buiten = match zelfde {
            Ok(zelfde) => !zelfde,
            Err(fout) if fout.kind() == std::io::ErrorKind::NotFound => false,
            Err(fout) => {
                bewerk.fout = Some(crate::bewerk::reden(&fout).into());
                cx.notify();
                return false;
            }
        };
        if bewerk.buiten && !overschrijf {
            self.vraag = Some(Vraag::Buiten(doc.id));
            cx.notify();
            return false;
        }
        if let Err(fout) = crate::opslag::schrijf(&doc.pad, tekst.as_bytes()) {
            crate::logboek::noteer("documenten", &format!("bewaren van {:?}: {fout}", doc.pad));
            bewerk.fout = Some(format!("{}: {}", t("niet bewaard", "not saved"), crate::bewerk::reden(&fout)).into());
            cx.notify();
            return false;
        }
        bewerk.buiten = false;
        bewerk.fout = None;
        doc.tekst = Some(tekst);
        doc.gewijzigd = gewijzigd(&doc.pad);
        let id = doc.id;
        self.vul(id, gelezen, cx);
        cx.notify();
        true
    }

    #[cfg(feature = "schermafdruk")]
    pub(super) fn typ(&mut self, tekst: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bewerk) = self.tabs.get(self.actief).and_then(|doc| doc.bewerk.as_ref()) {
            bewerk.editor.update(cx, |editor, cx| editor.insert(tekst.to_string(), window, cx));
        }
    }

    fn gooi_weg(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(doc) = self.tabs.iter_mut().find(|doc| doc.id == id) {
            if let (Some(bewerk), Some(tekst)) = (&mut doc.bewerk, &doc.tekst) {
                bewerk.neem_over(tekst.clone(), window, cx);
            }
        }
        self.lees(id, window, cx);
    }

    pub(super) fn houd_tegen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.tabs.iter().position(|doc| doc.gewijzigd(cx)) else { return false };
        self.kies(index, window, cx);
        self.vraag = Some(Vraag::Sluiten(self.tabs[index].id));
        window.activate_window();
        crate::naar_voren(cx);
        cx.notify();
        true
    }

    pub(super) fn dialoog(&self, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (id, buiten) = match self.vraag {
            Some(Vraag::Sluiten(id)) => (id, false),
            Some(Vraag::Buiten(id)) => (id, true),
            None => return None,
        };
        let naam = naam(&self.tabs.iter().find(|doc| doc.id == id)?.pad);
        let engels = crate::taal::engels();
        let (kop, gewoon, hoofd) = match (buiten, engels) {
            (false, false) => (format!("Wijzigingen in {naam} opslaan?"), "Niet opslaan", "Opslaan"),
            (false, true) => (format!("Save changes to {naam}?"), "Don't save", "Save"),
            (true, false) => (format!("{naam} is op schijf veranderd. Overschrijven?"), "Wijziging weggooien", "Overschrijven"),
            (true, true) => (format!("{naam} changed on disk. Overwrite?"), "Discard my changes", "Overwrite"),
        };
        let index = move |this: &Self| this.tabs.iter().position(|doc| doc.id == id);
        let annuleer = cx.listener(|this, _: &MouseDownEvent, _, cx| {
            this.vraag = None;
            cx.notify();
        });
        let gewoon = knop(th, "vraag-gewoon", gewoon).on_click(cx.listener(move |this, _, window, cx| {
            this.vraag = None;
            match (buiten, index(this)) {
                (true, _) => this.gooi_weg(id, window, cx),
                (false, Some(index)) => this.haal_weg(index, window, cx),
                (false, None) => {}
            }
            cx.notify();
        }));
        let hoofd = dialoog::hoofd(th, "vraag-hoofd", hoofd).on_click(cx.listener(move |this, _, window, cx| {
            this.vraag = None;
            if let Some(index) = index(this) {
                if this.bewaar(index, buiten, cx) && !buiten {
                    this.haal_weg(index, window, cx);
                }
            }
            cx.notify();
        }));
        let terug = knop(th, "vraag-annuleren", crate::taal::t("Annuleren", "Cancel")).on_click(cx.listener(|this, _, _, cx| {
            this.vraag = None;
            cx.notify();
        }));
        let begin = if buiten { Begin::Geen } else { Begin::Laatste };
        Some(Dialoog::new(kop, annuleer).knop(gewoon).knop(terug).knop(hoofd).begin(begin))
    }
}
