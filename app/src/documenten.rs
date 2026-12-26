//! Het venster Documenten: markdown, tabellen (csv en xlsx), json, afbeeldingen en pdf, elk in een
//! tab. Er is hoogstens één zo'n venster. Verandert een bestand op schijf, dan leest het venster
//! het opnieuw. Markdown en json kan ik ook bewerken; een .env opent meteen om te bewerken.

mod bewerk;
mod json;
mod markdown;
mod pad;
mod pdf;
mod regels;
mod tabel;

pub use bewerk::stijl as editor_stijl;
pub use markdown::ontcijfer;
pub use pad::open_pad;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use gpui_kit::{base::text::TextViewState, prelude::FluentBuilder, *};

use crate::bestandsicoon;
use crate::dialoog;
use crate::taal::t;
use crate::thema::{self as t, Thema};
use crate::toegankelijk::{Bedien, Rol, andere_tab, ring, rol, schuif, schuif_lijst, zichtbaar};
use crate::venster::{lijn, naam, tab_vak};
use bewerk::{Bewerk, Vraag};

actions!(documenten, [SluitTab, VorigeTab, VolgendeTab, Bewaar, Wissel]);

/// Zo vaak kijkt het venster of een open bestand op schijf veranderde.
const KIJK_ELKE: Duration = Duration::from_millis(500);
/// Een groter bestand opent alleen-lezen: de editor en de opmaak van markdown worden daar traag van.
const MAX_BEWERK: u64 = 2 << 20;
/// Een groter bestand leest Jera niet in. Een pdf wel: die leest macOS per pagina.
const MAX_LEES: u64 = 64 << 20;

/// Wat het venster kan tonen.
#[derive(Clone, Copy, PartialEq)]
enum Soort {
    Markdown,
    Tabel,
    Json,
    Beeld,
    Pdf,
    /// Een .env, .env.local enzovoort: tekst die alleen in de editor staat.
    Tekst,
}

fn soort(pad: &Path) -> Option<Soort> {
    if pad.file_name()?.to_str()?.starts_with(".env") {
        return Some(Soort::Tekst);
    }
    let ext = pad.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "md" | "markdown" => Soort::Markdown,
        "csv" | "tsv" | "xlsx" | "xlsm" | "xls" | "ods" => Soort::Tabel,
        "json" => Soort::Json,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => Soort::Beeld,
        "pdf" => Soort::Pdf,
        _ => return None,
    })
}

/// Of Jera dit bestand zelf toont.
pub fn kan(pad: &Path) -> bool {
    soort(pad).is_some() && !pad.is_dir()
}

/// Of Jera dit bestand ook bewerkt; dan hoeft het niet naar een andere app.
pub fn bewerkt(pad: &Path) -> bool {
    kan(pad) && soort(pad).is_some_and(bewerkbaar)
}

/// Het open venster Documenten.
struct Venster(AnyWindowHandle, WeakEntity<Documenten>);

impl Global for Venster {}

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-w", SluitTab, Some("Documenten")),
        KeyBinding::new("cmd-shift-[", VorigeTab, Some("Documenten")),
        KeyBinding::new("cmd-shift-]", VolgendeTab, Some("Documenten")),
        KeyBinding::new("cmd-s", Bewaar, Some("Documenten")),
        KeyBinding::new("cmd-e", Wissel, Some("Documenten")),
    ]);
}

/// Heeft een tab in Documenten wijzigingen die niet bewaard zijn, dan toont het venster die tab
/// met de vraag of ik wil bewaren, en is het antwoord waar: nog niet stoppen.
pub fn houd_tegen(cx: &mut App) -> bool {
    let Some(Venster(venster, docs)) = cx.try_global::<Venster>() else { return false };
    let (venster, docs) = (*venster, docs.clone());
    venster.update(cx, |_, window, cx| docs.update(cx, |docs, cx| docs.houd_tegen(window, cx)).unwrap_or(false)).unwrap_or(false)
}

/// Opent `pad` in het venster Documenten, in de tab waarin het al staat of in een nieuwe.
/// Onwaar als Jera dit bestand niet zelf toont.
pub fn open(pad: &Path, cx: &mut App) -> bool {
    if !kan(pad) {
        return false;
    }
    let pad = pad.to_path_buf();
    if let Some(Venster(venster, docs)) = cx.try_global::<Venster>() {
        let (venster, docs) = (*venster, docs.clone());
        let p = pad.clone();
        let gelukt = venster.update(cx, |_, window, cx| {
            docs.update(cx, |docs, cx| docs.toon(p, window, cx)).is_ok() && {
                window.activate_window();
                true
            }
        });
        if matches!(gelukt, Ok(true)) {
            cx.activate(true);
            return true;
        }
    }
    let bounds = Bounds::centered(None, size(px(960.0), px(1000.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(t("Documenten", "Documents").into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.0), px(11.0))),
        }),
        ..Default::default()
    };
    let geopend = gpui_kit::open_window(options, cx, |window, cx| {
        cx.new(|cx| {
            let mut docs = Documenten::new(window, cx);
            docs.toon(pad, window, cx);
            docs
        })
    });
    match geopend {
        Ok((venster, docs)) => {
            cx.set_global(Venster(venster, docs.downgrade()));
            cx.activate(true);
            true
        }
        Err(fout) => {
            crate::logboek::noteer("documenten", &format!("venster: {fout}"));
            false
        }
    }
}

pub struct Documenten {
    tabs: Vec<Doc>,
    actief: usize,
    volgende_id: usize,
    /// De inhoud onder de tabs.
    focus: FocusHandle,
    vraag: Option<Vraag>,
    /// De rij tabs.
    tab_focus: FocusHandle,
    /// De inhoud kreeg de focus zonder Tab: dan staat er geen rand omheen.
    stil: bool,
    tabs_rol: ScrollHandle,
    /// De plek van de actieve tab waarvoor de tabs geschoven zijn, zie `tab_in_beeld`.
    tab_plek: Option<Bounds<Pixels>>,
}

struct Doc {
    id: usize,
    pad: PathBuf,
    soort: Soort,
    /// Wanneer het bestand veranderde en hoe groot het was, bij het laatste lezen.
    gewijzigd: Option<(SystemTime, u64)>,
    inhoud: Inhoud,
    /// De tekst op schijf, van markdown, json en tekst. Leeg zolang die niet gelezen is, en als het
    /// bestand alleen te lezen is: dan is er niets te bewerken.
    tekst: Option<SharedString>,
    /// Waarom ik het bestand niet kan bewerken.
    alleen_lezen: Option<SharedString>,
    /// Bestaat zodra ik markdown of json voor het eerst bewerk.
    bewerk: Option<Bewerk>,
}

enum Inhoud {
    Laden,
    Fout(SharedString),
    Markdown(Entity<TextViewState>),
    Beeld(Arc<Image>),
    Tabel(Entity<tabel::Tabel>),
    Json(Entity<json::Json>),
    Pdf(Entity<pdf::Pdf>),
    Regels(Arc<Vec<SharedString>>, UniformListScrollHandle),
}

/// Wat een achtergrondtaak uit een bestand las.
enum Gelezen {
    Fout(String),
    Markdown(String),
    Beeld(Arc<Image>),
    Tabel(Vec<tabel::Blad>),
    Json(serde_json::Value),
    Pdf(Vec<(f32, f32)>),
    /// Alleen te lezen, met de reden.
    Regels(Vec<SharedString>, SharedString),
}

/// `lees_bestand`, en een staat als het bestand de lezer laat struikelen.
fn lees(pad: &Path, soort: Soort) -> (Gelezen, Option<SharedString>) {
    let (gelezen, tekst) = crate::crash::veilig(|| lees_bestand(pad, soort))
        .unwrap_or_else(|| (Gelezen::Fout(t("Kan dit bestand niet lezen.", "Cannot read this file.").into()), None));
    if let Gelezen::Fout(fout) = &gelezen {
        crate::logboek::noteer("documenten", &format!("{pad:?}: {fout}"));
    }
    (gelezen, tekst)
}

fn grootte(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1 << 20))
}

/// Tekst om te bewerken, of alleen om te lezen als het geen UTF-8 is of te groot.
fn uit_bytes(soort: Soort, bytes: Vec<u8>) -> (Gelezen, Option<SharedString>) {
    let groot = bytes.len() as u64 > MAX_BEWERK;
    match String::from_utf8(bytes) {
        Ok(tekst) if !groot => (uit_tekst(soort, &tekst), Some(tekst.into())),
        Ok(tekst) => (Gelezen::Regels(regels::lees(tekst.as_bytes()), grootte(tekst.len() as u64).into()), None),
        Err(fout) => {
            let reden = t("geen UTF-8", "not UTF-8");
            (Gelezen::Regels(regels::lees(fout.as_bytes()), reden.into()), None)
        }
    }
}

/// Wat in het bestand staat, en van markdown, json en tekst die ik kan bewerken ook de tekst.
fn lees_bestand(pad: &Path, soort: Soort) -> (Gelezen, Option<SharedString>) {
    if let Ok(lang) = std::fs::metadata(pad).map(|m| m.len()) {
        if lang > MAX_LEES && soort != Soort::Pdf {
            return (Gelezen::Fout(format!("{} ({})", t("Te groot om te tonen", "Too large to show"), grootte(lang))), None);
        }
    }
    let fout = |f: String| Gelezen::Fout(f);
    let gelezen = match soort {
        Soort::Markdown | Soort::Json | Soort::Tekst => match std::fs::read(pad) {
            Ok(bytes) => return uit_bytes(soort, bytes),
            Err(f) => fout(lees_fout(&f)),
        },
        Soort::Beeld => {
            let ext = pad.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
            let formaat = match ext.as_str() {
                "jpg" | "jpeg" => ImageFormat::Jpeg,
                "gif" => ImageFormat::Gif,
                "webp" => ImageFormat::Webp,
                "svg" => ImageFormat::Svg,
                _ => ImageFormat::Png,
            };
            match std::fs::read(pad) {
                Ok(bytes) => Gelezen::Beeld(Arc::new(Image::from_bytes(formaat, bytes))),
                Err(f) => fout(lees_fout(&f)),
            }
        }
        Soort::Tabel => tabel::lees(pad).map_or_else(fout, Gelezen::Tabel),
        Soort::Pdf => pdf::lees(pad).map_or_else(fout, Gelezen::Pdf),
    };
    (gelezen, None)
}

/// Markdown of json uit zijn tekst.
fn uit_tekst(soort: Soort, tekst: &str) -> Gelezen {
    match soort {
        Soort::Json => match serde_json::from_str(tekst) {
            Ok(waarde) => Gelezen::Json(waarde),
            Err(f) => Gelezen::Fout(json_fout(&f)),
        },
        _ => Gelezen::Markdown(tekst.to_string()),
    }
}

fn lees_fout(f: &std::io::Error) -> String {
    format!("{}: {}.", t("Kan dit bestand niet lezen", "Cannot read this file"), crate::bewerk::reden(f))
}

fn json_fout(f: &serde_json::Error) -> String {
    format!("{} {}, {} {}.", t("Geen geldige json: regel", "Not valid json: line"), f.line(), t("teken", "column"), f.column())
}

impl Documenten {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        cx.on_blur(&focus, window, |this, _, _| this.stil = false).detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(KIJK_ELKE).await;
                if this.update_in(cx, |docs, window, cx| docs.kijk(window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let docs = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            !docs.update(cx, |docs, cx| docs.houd_tegen(window, cx)).unwrap_or(false)
        });
        #[cfg(feature = "schermafdruk")]
        {
            schermafdruk(window, cx);
            crate::toegankelijk::bewaar_boom("JERA_DOC_BOOM", window, cx);
        }
        Self { tabs: Vec::new(), actief: 0, volgende_id: 0, focus, vraag: None, tab_focus: cx.focus_handle(), stil: true, tabs_rol: ScrollHandle::new(), tab_plek: None }
    }

    /// Toont `pad`: de tab waarin het al staat, of een nieuwe achteraan.
    fn toon(&mut self, pad: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.naar_inhoud(window, cx);
        if let Some(index) = self.tabs.iter().position(|doc| doc.pad == pad) {
            self.kies(index, window, cx);
            return;
        }
        let Some(soort) = soort(&pad) else { return };
        let id = self.volgende_id;
        self.volgende_id += 1;
        let gewijzigd = gewijzigd(&pad);
        self.tabs.push(Doc { id, pad, soort, gewijzigd, inhoud: Inhoud::Laden, tekst: None, alleen_lezen: None, bewerk: None });
        self.actief = self.tabs.len() - 1;
        self.lees(id, window, cx);
        cx.notify();
    }

    /// Leest elk bestand opnieuw dat sinds de vorige keer veranderde.
    fn kijk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut opnieuw = Vec::new();
        for doc in &mut self.tabs {
            let nu = gewijzigd(&doc.pad);
            if nu != doc.gewijzigd {
                doc.gewijzigd = nu;
                opnieuw.push(doc.id);
            }
        }
        for id in opnieuw {
            self.lees(id, window, cx);
        }
    }

    fn lees(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.tabs.iter().find(|doc| doc.id == id) else { return };
        let (pad, soort) = (doc.pad.clone(), doc.soort);
        cx.spawn_in(window, async move |this, cx| {
            let (gelezen, tekst) = cx.background_executor().spawn(async move { lees(&pad, soort) }).await;
            let _ = this.update_in(cx, |docs, window, cx| docs.zet(id, gelezen, tekst, window, cx));
        })
        .detach();
    }

    /// Zet wat gelezen is in de tab. Heb ik wijzigingen die niet bewaard zijn, dan blijft de tab
    /// zoals hij is; anders krijgt ook de editor de nieuwe tekst.
    fn zet(&mut self, id: usize, gelezen: Gelezen, tekst: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|doc| doc.id == id) else { return };
        let doc = &mut self.tabs[index];
        let mijn = doc.gewijzigd(cx);
        if let Some(bewerk) = doc.bewerk.as_mut().filter(|_| mijn) {
            bewerk.buiten |= tekst != doc.tekst;
            return;
        }
        doc.alleen_lezen = match &gelezen {
            Gelezen::Regels(_, reden) => Some(reden.clone()),
            _ => None,
        };
        match (&tekst, &mut doc.bewerk) {
            (Some(tekst), Some(bewerk)) => bewerk.neem_over(tekst.clone(), window, cx),
            // Weg, onleesbaar of niet meer te bewerken: dan ook geen editor met de oude tekst.
            (None, Some(_)) => {
                doc.bewerk = None;
                if index == self.actief {
                    self.naar_inhoud(window, cx);
                }
            }
            _ => {}
        }
        let doc = &mut self.tabs[index];
        doc.tekst = tekst;
        // Een .env heeft alleen de editor.
        if doc.soort == Soort::Tekst && doc.tekst.is_some() && doc.bewerk.is_none() {
            self.begin(index, window, cx);
        }
        self.vul(id, gelezen, cx);
    }

    /// Toont wat gelezen is. Een tabel, json of pdf houdt waar ik was.
    fn vul(&mut self, id: usize, gelezen: Gelezen, cx: &mut Context<Self>) {
        let Some(doc) = self.tabs.iter_mut().find(|doc| doc.id == id) else { return };
        let pad = doc.pad.clone();
        doc.inhoud = match (&doc.inhoud, gelezen) {
            (Inhoud::Tabel(tabel), Gelezen::Tabel(bladen)) => {
                tabel.update(cx, |tabel, cx| tabel.vervang(bladen, cx));
                return;
            }
            (Inhoud::Json(json), Gelezen::Json(waarde)) => {
                json.update(cx, |json, cx| json.vervang(waarde, cx));
                return;
            }
            (Inhoud::Pdf(pdf), Gelezen::Pdf(maten)) => {
                pdf.update(cx, |pdf, cx| pdf.vervang(maten, cx));
                return;
            }
            (Inhoud::Markdown(stand), Gelezen::Markdown(tekst)) => {
                stand.update(cx, |stand, cx| stand.set_text(&tekst, cx));
                return;
            }
            (Inhoud::Regels(_, greep), Gelezen::Regels(regels, _)) => Inhoud::Regels(Arc::new(regels), greep.clone()),
            (_, Gelezen::Fout(fout)) => Inhoud::Fout(fout.into()),
            (_, Gelezen::Regels(regels, _)) => Inhoud::Regels(Arc::new(regels), UniformListScrollHandle::new()),
            (_, Gelezen::Markdown(tekst)) => Inhoud::Markdown(cx.new(|cx| TextViewState::markdown(&tekst, cx))),
            (_, Gelezen::Beeld(beeld)) => Inhoud::Beeld(beeld),
            (_, Gelezen::Tabel(bladen)) => Inhoud::Tabel(cx.new(|cx| tabel::Tabel::new(bladen, cx.focus_handle()))),
            (_, Gelezen::Json(waarde)) => Inhoud::Json(cx.new(|_| json::Json::new(waarde))),
            (_, Gelezen::Pdf(maten)) => Inhoud::Pdf(cx.new(|_| pdf::Pdf::new(pad, maten))),
        };
        cx.notify();
    }

    /// Sluit de tab, of vraagt eerst of ik wil bewaren.
    fn sluit(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.tabs.get(index) else { return };
        if doc.gewijzigd(cx) {
            let id = doc.id;
            // Eerst de tab: de dialoog geeft de focus straks terug aan wat hem dan heeft.
            self.kies(index, window, cx);
            self.vraag = Some(Vraag::Sluiten(id));
            cx.notify();
            return;
        }
        self.haal_weg(index, window, cx);
    }

    fn haal_weg(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }
        let doc = self.tabs.remove(index);
        if let Inhoud::Pdf(pdf) = doc.inhoud {
            pdf.update(cx, |pdf, cx| pdf.ruim_op(window, cx));
        }
        if self.tabs.is_empty() {
            window.remove_window();
            return;
        }
        if self.actief > index || self.actief >= self.tabs.len() {
            self.actief = self.actief.saturating_sub(1);
        }
        self.kies(self.actief, window, cx);
    }

    fn kies(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.actief = index;
        // Wat in de vorige tab de focus had is uit beeld.
        match self.tabs.get(index).and_then(|doc| doc.bewerk.as_ref()).filter(|bewerk| bewerk.aan) {
            Some(bewerk) => bewerk.focus(window, cx),
            None => self.naar_inhoud(window, cx),
        }
        self.tab_plek = None;
        cx.notify();
    }

    pub(super) fn naar_inhoud(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stil = true;
        dialoog::geef_focus(&self.focus, window, cx);
    }

    /// Schuift de actieve tab in beeld als hij van plek veranderde. Waar hij staat is pas na het
    /// tekenen bekend.
    fn tab_in_beeld(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dit = cx.weak_entity();
        window.defer(cx, move |_, cx| {
            let _ = dit.update(cx, |this, cx| {
                // Een lijn en een tab wisselen elkaar af.
                let item = 2 * this.actief + 1;
                let plek = this.tabs_rol.bounds_for_item(item).map(|tab| Bounds { origin: tab.origin, size: size(tab.size.width, this.tabs_rol.bounds().size.width) });
                if plek.is_some() && this.tab_plek != plek {
                    this.tab_plek = plek;
                    this.tabs_rol.scroll_to_item(item);
                    cx.notify();
                }
            });
        });
    }

    /// Een toets in de inhoud: kiezen in json, en anders schuiven.
    fn toets(&mut self, toets: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.tabs.get(self.actief) else { return false };
        if doc.bewerk.as_ref().is_some_and(|bewerk| bewerk.aan) {
            // Uit de editor, want daar springt Tab in. Vanaf de tab komt Tab bij de knoppen.
            let eruit = toets.key == "escape" && !self.tab_focus.is_focused(window);
            if eruit {
                window.focus(&self.tab_focus, cx);
            }
            return eruit;
        }
        // Op een tab of een knop doen die een klik.
        if matches!(toets.key.as_str(), "space" | "enter") && !self.focus.is_focused(window) {
            return false;
        }
        if let Inhoud::Json(json) = &doc.inhoud {
            if json.update(cx, |json, cx| json.toets(toets, cx)) {
                return true;
            }
        }
        let Some(rol) = rol(toets, window.viewport_size().height - px(t::H_TITELBALK)) else { return false };
        match &doc.inhoud {
            Inhoud::Markdown(stand) => schuif_lijst(stand.read(cx).list_state(), rol),
            Inhoud::Pdf(pdf) => schuif_lijst(pdf.read(cx).lijst(), rol),
            Inhoud::Json(json) => schuif(&json.read(cx).greep(), rol),
            Inhoud::Regels(_, greep) => schuif(&greep.0.borrow().base_handle, rol),
            Inhoud::Tabel(tabel) => match rol {
                Rol::Opzij(_) => schuif(&tabel.read(cx).opzij, rol),
                _ => schuif(&tabel.read(cx).greep(), rol),
            },
            Inhoud::Laden | Inhoud::Fout(_) | Inhoud::Beeld(_) => return false,
        }
        window.refresh();
        true
    }

    fn titelbalk(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let aantal = self.tabs.len();
        let tabs = self.tabs.iter().enumerate().map(|(index, doc)| {
            let naam = naam(&doc.pad);
            let gewijzigd = doc.gewijzigd(cx);
            // Twee tabs met dezelfde naam: de map erachter zegt welke het is.
            let dubbel = self.tabs.iter().filter(|ander| crate::venster::naam(&ander.pad) == naam).count() > 1;
            let map = doc.pad.parent().map(crate::venster::naam).filter(|_| dubbel);
            let groep = SharedString::from(format!("doc-{index}"));
            let stand = gewijzigd.then(|| t("niet bewaard", "not saved").to_string());
            let voluit = [Some(naam.clone()), map.clone(), stand].into_iter().flatten().collect::<Vec<_>>().join(", ");
            tab_vak(th, index == self.actief)
                .id(("doc", doc.id))
                .group(groep.clone())
                .flex_shrink(1.0)
                .min_w(px(140.0))
                .max_w(px(260.0))
                .child(bestandsicoon::bestand(&doc.pad, th))
                .child(div().min_w_0().truncate().child(naam))
                .children(map.map(|map| div().text_color(rgb(th.mute)).font_weight(FontWeight::NORMAL).child(map)))
                // Niet bewaard: een stip, die onder de muis het kruis wordt.
                .when(gewijzigd, |d| {
                    d.child(
                        div()
                            .flex()
                            .justify_center()
                            .min_w(px(t::ICOON))
                            .text_color(rgb(th.mute))
                            .group_hover(groep.clone(), |s| s.hidden())
                            .child("●"),
                    )
                })
                .child(
                    div()
                        .id(("sluit", doc.id))
                        .flex()
                        .justify_center()
                        .min_w(px(t::ICOON))
                        .text_color(rgb(th.mute))
                        .font_weight(FontWeight::NORMAL)
                        .when(!gewijzigd, |d| d.invisible().group_hover(groep.clone(), |s| s.visible()))
                        .when(gewijzigd, |d| d.hidden().group_hover(groep.clone(), |s| s.flex()))
                        .hover(|d| d.text_color(rgb(th.ink)))
                        .child("×")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.sluit(index, window, cx);
                        })),
                )
                .tab(index == self.actief, &self.tab_focus, voluit, th)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(aantal)
                .on_click(cx.listener(move |this, _, window, cx| this.kies(index, window, cx)))
        });
        let doc = self.tabs.get(self.actief);
        let pad = doc.map(|doc| doc.pad.clone());
        // Markdown en json bewerk ik hier; de rest kan naar de app die macOS ervoor heeft. Tekst staat
        // altijd in de editor.
        let rechts = match doc {
            Some(doc) if doc.soort == Soort::Tekst && doc.tekst.is_some() => None,
            Some(doc) if doc.tekst.is_some() => {
                let bewerkt = doc.bewerk.as_ref().is_some_and(|bewerk| bewerk.aan);
                Some(
                    tab_vak(th, false)
                        .id("bewerken")
                        .flex_none()
                        .child(if bewerkt { t("lezen", "read") } else { t("bewerken", "edit") })
                        .bedien(Role::Button, if bewerkt { t("lezen", "read") } else { t("bewerken", "edit") }, th)
                        .on_click(cx.listener(|this, _, window, cx| this.wissel(window, cx))),
                )
            }
            _ => Some(
                tab_vak(th, false)
                    .id("in-app")
                    .flex_none()
                    .child(t("in app openen", "open in app"))
                    .bedien(Role::Button, t("in app openen", "open in app"), th)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        if let Some(pad) = &pad {
                            cx.open_with_system(pad);
                        }
                    })),
            ),
        };
        // Alleen als er iets te bewaren is.
        let opslaan = doc.filter(|doc| doc.gewijzigd(cx)).map(|_| {
            tab_vak(th, false)
                .id("opslaan")
                .flex_none()
                .text_color(rgb(th.ink))
                .font_weight(FontWeight::BOLD)
                .child(t("opslaan", "save"))
                .bedien(Role::Button, t("opslaan", "save"), th)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.bewaar(this.actief, false, cx);
                }))
        });
        let fout = doc.and_then(|doc| doc.bewerk.as_ref()).and_then(|bewerk| bewerk.fout.clone());
        let alleen_lezen = doc.and_then(|doc| doc.alleen_lezen.as_ref());
        let alleen_lezen = alleen_lezen.map(|reden| SharedString::from(format!("{}, {reden}", t("alleen lezen", "read-only"))));
        div()
            .flex()
            .flex_none()
            .h(px(t::H_TITELBALK))
            .pl(px(t::B_LICHTEN))
            .bg(rgb(th.bar))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(
                div()
                    .id("tabs")
                    .role(Role::TabList)
                    .aria_label(t("Documenten", "Documents"))
                    .track_scroll(&self.tabs_rol)
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                        if let Some(index) = andere_tab(&e.keystroke, this.actief, this.tabs.len()) {
                            this.actief = index;
                            this.tab_plek = None;
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .children(tabs.flat_map(|tab| [lijn(th).into_any_element(), tab.into_any_element()]))
                    .child(lijn(th)),
            )
            .children(fout.or(alleen_lezen).map(|fout| {
                div()
                    .id("tab-melding")
                    .role(Role::Status)
                    .aria_label(fout.clone())
                    .flex()
                    .flex_shrink(1.0)
                    .min_w_0()
                    .items_center()
                    .px(px(t::TAB_PAD))
                    .text_color(rgb(th.mute))
                    .child(div().truncate().child(fout))
            }))
            .children(opslaan.into_iter().flat_map(|opslaan| [lijn(th).into_any_element(), opslaan.into_any_element()]))
            .children(rechts.into_iter().flat_map(|rechts| [lijn(th).into_any_element(), rechts.into_any_element()]))
    }
}

fn bewerkbaar(soort: Soort) -> bool {
    matches!(soort, Soort::Markdown | Soort::Json | Soort::Tekst)
}

/// JERA_DOC_SHOT=pad bewaart elke seconde dit venster als afbeelding. JERA_DOC_TAB=n kiest na
/// drie seconden tab n, JERA_DOC_SCROLL=y scrolt daarna zoveel punten omlaag. JERA_DOC_TYP=tekst
/// zet dan de tab op bewerken en typt de tekst, JERA_DOC_BEWAAR bewaart na zes seconden.
#[cfg(feature = "schermafdruk")]
fn schermafdruk(window: &mut Window, cx: &mut Context<Documenten>) {
    let Ok(pad) = std::env::var("JERA_DOC_SHOT") else { return };
    let tab: Option<usize> = std::env::var("JERA_DOC_TAB").ok().and_then(|n| n.parse().ok());
    let scroll: Option<f32> = std::env::var("JERA_DOC_SCROLL").ok().and_then(|n| n.parse().ok());
    let typ = std::env::var("JERA_DOC_TYP");
    let bewaar = std::env::var("JERA_DOC_BEWAAR").is_ok();
    // Een toets per seconde, vanaf de vijfde.
    let toetsen = std::env::var("JERA_DOC_TOETS").unwrap_or_default();
    let mut toetsen: Vec<Keystroke> = toetsen.split('|').rev().filter_map(|toets| Keystroke::parse(Box::leak(toets.into())).ok()).collect();
    cx.spawn_in(window, async move |this, cx| {
        for tik in 1.. {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let pad = pad.clone();
            let gedaan = this.update_in(cx, |docs, window, cx| {
                if tik == 3 {
                    if let Some(tab) = tab {
                        docs.kies(tab.min(docs.tabs.len().saturating_sub(1)), window, cx);
                    }
                }
                if tik == 4 {
                    if let Some(y) = scroll {
                        let midden = window.viewport_size().map(|m| m / 2.0);
                        let event = ScrollEvent {
                            position: point(midden.width, midden.height),
                            delta: ScrollDelta::Pixels(point(px(0.0), px(-y))),
                            ..Default::default()
                        };
                        window.dispatch_event(PlatformInput::Scroll(event), cx);
                    }
                    if let Ok(tekst) = &typ {
                        docs.wissel(window, cx);
                        docs.typ(tekst, window, cx);
                    }
                }
                if tik == 6 && bewaar {
                    window.dispatch_action(Box::new(Bewaar), cx);
                }
            });
            if gedaan.is_err() {
                break;
            }
            // Zelf tekenen: slaapt het scherm of is het venster bedekt, dan doet macOS dat niet.
            let _ = cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                if let Ok(beeld) = window.render_to_image() {
                    let tijdelijk = format!("{pad}.tmp.png");
                    if beeld.save(&tijdelijk).is_ok() {
                        let _ = std::fs::rename(&tijdelijk, &pad);
                    }
                }
            });
            if let Some(toets) = (tik >= 5).then(|| toetsen.pop()).flatten() {
                let _ = cx.update(|window, cx| crate::testhulp::druk(toets, window, cx));
            }
        }
    })
    .detach();
}

fn gewijzigd(pad: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(pad).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Eén korte regel midden in het venster, voor een fout of een leeg bestand.
fn regel(th: &Thema, tekst: SharedString) -> AnyElement {
    div()
        .id("melding")
        .role(Role::Status)
        .aria_label(tekst.clone())
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .px(px(t::PAD))
        .text_color(rgb(th.mute))
        .whitespace_normal()
        .child(tekst)
        .into_any_element()
}

/// Een sneltoets, die niets doet zolang er een vraag openstaat.
fn zonder_vraag<A: Action>(
    cx: &mut Context<Documenten>,
    doe: impl Fn(&mut Documenten, &A, &mut Window, &mut Context<Documenten>) + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |this, actie: &A, window, cx| {
        if this.vraag.is_none() {
            doe(this, actie, window, cx);
        }
    })
}

impl Render for Documenten {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        self.tab_in_beeld(window, cx);
        let doc = self.tabs.get(self.actief);
        if let Some(doc) = doc {
            window.set_window_title(&naam(&doc.pad));
        }
        let inhoud = doc.map(|doc| match (&doc.bewerk, &doc.inhoud) {
            (Some(bewerk), _) if bewerk.aan => bewerk.toon(doc.soort, th, window, cx),
            (_, Inhoud::Laden) => div().into_any_element(),
            (_, Inhoud::Fout(fout)) => regel(th, fout.clone()),
            (_, Inhoud::Markdown(tekst)) => markdown::toon(tekst, &doc.pad, th, window),
            (_, Inhoud::Beeld(beeld)) => div()
                .size_full()
                .p(px(24.0))
                .child(
                    img(beeld.clone())
                        .size_full()
                        .object_fit(ObjectFit::ScaleDown)
                        .with_fallback(|| regel(th, t("Kan deze afbeelding niet lezen.", "Cannot read this image.").into())),
                )
                .into_any_element(),
            (_, Inhoud::Tabel(tabel)) => tabel.clone().into_any_element(),
            (_, Inhoud::Json(json)) => json.clone().into_any_element(),
            (_, Inhoud::Pdf(pdf)) => pdf.clone().into_any_element(),
            (_, Inhoud::Regels(regels, greep)) => regels::toon(doc.id, regels, greep),
        });
        let bewerkt = doc.is_some_and(|doc| doc.bewerk.as_ref().is_some_and(|bewerk| bewerk.aan));
        let naam = doc.map(|doc| naam(&doc.pad)).unwrap_or_default();
        let inhoud = div()
            .id("inhoud")
            .role(Role::Document)
            .aria_label(naam)
            .track_focus(&self.focus.clone().tab_stop(!bewerkt))
            .flex_1()
            .min_h_0()
            .relative()
            .children(inhoud)
            // Over de inhoud heen, want een tabel en een pdf hebben een eigen vlak.
            .when(!bewerkt && !self.stil && zichtbaar(&self.focus, window), |d| d.child(ring(div().absolute().inset_0(), th)));
        div()
            .key_context("Documenten")
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if this.vraag.is_none() && this.toets(&e.keystroke, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_action(zonder_vraag(cx, |this, _: &SluitTab, window, cx| this.sluit(this.actief, window, cx)))
            .on_action(zonder_vraag(cx, |this, _: &VorigeTab, window, cx| {
                this.kies((this.actief + this.tabs.len().max(1) - 1) % this.tabs.len().max(1), window, cx);
            }))
            .on_action(zonder_vraag(cx, |this, _: &VolgendeTab, window, cx| {
                this.kies((this.actief + 1) % this.tabs.len().max(1), window, cx);
            }))
            .on_action(zonder_vraag(cx, |this, _: &Wissel, window, cx| this.wissel(window, cx)))
            .on_action(zonder_vraag(cx, |this, _: &Bewaar, _, cx| {
                this.bewaar(this.actief, false, cx);
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(th.bg))
            .text_color(rgb(th.ink))
            .font_family(t::LETTER)
            .text_size(px(t::TEKST))
            .line_height(relative(t::REGEL))
            .whitespace_nowrap()
            .child(self.titelbalk(th, cx))
            .child(inhoud)
            .children(self.dialoog(th, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn alleen_lezen_als_bewaren_schade_doet() {
        // Latin-1, met een byte die geen UTF-8 is.
        let (gelezen, tekst) = uit_bytes(Soort::Markdown, b"caf\xe9".to_vec());
        assert!(matches!(gelezen, Gelezen::Regels(..)) && tekst.is_none());
        let (gelezen, tekst) = uit_bytes(Soort::Json, vec![b'1'; MAX_BEWERK as usize + 1]);
        assert!(matches!(gelezen, Gelezen::Regels(..)) && tekst.is_none());
        // Kapotte json is wel te bewerken, anders is ze hier niet te maken.
        let (gelezen, tekst) = uit_bytes(Soort::Json, b"{\r\n".to_vec());
        assert!(matches!(gelezen, Gelezen::Fout(_)));
        assert_eq!(tekst.as_deref(), Some("{\r\n"));
    }

    #[::core::prelude::v1::test]
    fn kapotte_bestanden_geven_een_staat() {
        let map = std::env::temp_dir().join(format!("jera-documenten-{}", std::process::id()));
        std::fs::create_dir_all(&map).unwrap();
        for naam in ["a.pdf", "a.xlsx", "a.xls", "a.ods", "a.json", "leeg.pdf", "leeg.xlsx"] {
            let pad = map.join(naam);
            std::fs::write(&pad, if naam.starts_with("leeg") { "" } else { "PK\u{3}\u{4} geen echt bestand" }).unwrap();
            assert!(matches!(lees(&pad, soort(&pad).unwrap()).0, Gelezen::Fout(_)), "{naam}");
        }
        assert!(matches!(lees(&map.join("weg.md"), Soort::Markdown), (Gelezen::Fout(_), None)));
        std::fs::remove_dir_all(map).unwrap();
    }
}
