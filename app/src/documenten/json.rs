//! Json als boom: een object of lijst klapt open en dicht, met ⌥ ook alles eronder.

use std::{collections::HashSet, ops::Range, sync::Arc};

use gpui_kit::{prelude::FluentBuilder, *};
use serde_json::Value;

use crate::thema::{self as t, Thema};
use crate::venster::{PIJL_DICHT, PIJL_OPEN, pijl};

/// Zo lang wordt een tekst in de boom hoogstens; de rest valt weg.
const MAX_TEKENS: usize = 400;
/// Heeft de buitenste laag hoogstens zoveel onderdelen, dan staan die bij het openen ook open.
const OPEN_BIJ_START: usize = 20;

/// Eén regel van de boom.
struct Regel {
    diepte: usize,
    sleutel: Option<SharedString>,
    /// De sleutel is een plek in een lijst.
    index: bool,
    waarde: SharedString,
    /// Een object of lijst: waar het staat, als json pointer, en of het open is.
    tak: Option<(String, bool)>,
}

pub struct Json {
    waarde: Value,
    open: HashSet<String>,
    regels: Arc<Vec<Regel>>,
    /// De regel van het toetsenbord, te zien zolang ik dat gebruik.
    gekozen: usize,
    scroll: UniformListScrollHandle,
}

impl Json {
    pub fn new(waarde: Value) -> Self {
        let mut open = HashSet::from([String::new()]);
        let kinderen: Vec<(String, &Value)> = kinderen(&waarde, "");
        if kinderen.len() <= OPEN_BIJ_START {
            open.extend(kinderen.into_iter().filter(|(_, w)| w.is_object() || w.is_array()).map(|(p, _)| p));
        }
        let mut json = Self { waarde, open, regels: Arc::default(), gekozen: 0, scroll: UniformListScrollHandle::new() };
        json.bouw();
        json
    }

    /// Het bestand veranderde. Wat open stond, blijft open.
    pub fn vervang(&mut self, waarde: Value, cx: &mut Context<Self>) {
        self.waarde = waarde;
        self.bouw();
        cx.notify();
    }

    fn bouw(&mut self) {
        let mut regels = Vec::new();
        match &self.waarde {
            w @ (Value::Object(_) | Value::Array(_)) => voeg_toe(w, "", 0, &self.open, &mut regels),
            w => regels.push(Regel { diepte: 0, sleutel: None, index: false, waarde: blad(w), tak: None }),
        }
        self.gekozen = self.gekozen.min(regels.len().saturating_sub(1));
        self.regels = Arc::new(regels);
    }

    pub fn greep(&self) -> ScrollHandle {
        self.scroll.0.borrow().base_handle.clone()
    }

    /// De pijlen lopen door de boom: rechts opent een tak of gaat erin, links sluit hem of gaat eruit.
    pub fn toets(&mut self, toets: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(regel) = self.regels.get(self.gekozen) else { return false };
        let (diepte, tak, alles) = (regel.diepte, regel.tak.clone(), toets.modifiers.alt);
        if toets.modifiers.platform || toets.modifiers.control {
            return false;
        }
        let laatste = self.regels.len() - 1;
        self.gekozen = match (toets.key.as_str(), tak) {
            ("up", _) => self.gekozen.saturating_sub(1),
            ("down", _) => (self.gekozen + 1).min(laatste),
            ("home", _) => 0,
            ("end", _) => laatste,
            ("right", Some((pad, false))) => return self.klapt(pad, true, alles, cx),
            ("right", Some((_, true))) => (self.gekozen + 1).min(laatste),
            ("left", Some((pad, true))) => return self.klapt(pad, false, alles, cx),
            ("left", _) => (0..self.gekozen).rev().find(|&i| self.regels[i].diepte < diepte).unwrap_or(self.gekozen),
            ("enter", Some((pad, open))) => return self.klapt(pad, !open, alles, cx),
            _ => return false,
        };
        self.scroll.scroll_to_item(self.gekozen, ScrollStrategy::Nearest);
        cx.notify();
        true
    }

    fn klapt(&mut self, pad: String, open: bool, alles: bool, cx: &mut Context<Self>) -> bool {
        self.klap(pad, open, alles, cx);
        true
    }

    /// Klapt de tak open of dicht. Met ⌥ ook alles eronder.
    fn klap(&mut self, pad: String, open: bool, alles: bool, cx: &mut Context<Self>) {
        if alles {
            let mut takken = Vec::new();
            if let Some(waarde) = self.waarde.pointer(&pad) {
                verzamel(waarde, &pad, &mut takken);
            }
            for tak in takken {
                if open {
                    self.open.insert(tak);
                } else {
                    self.open.remove(&tak);
                }
            }
        } else if open {
            self.open.insert(pad);
        } else {
            self.open.remove(&pad);
        }
        self.bouw();
        cx.notify();
    }

    fn regels(&mut self, bereik: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let th = t::thema(window);
        let regels = self.regels.clone();
        let toetsen = window.last_input_was_keyboard();
        bereik.map(|i| self.regel(&regels[i], i, toetsen && i == self.gekozen, th, cx)).collect()
    }

    fn regel(&self, regel: &Regel, i: usize, gekozen: bool, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let pijl_of_ruimte = match &regel.tak {
            Some((_, open)) => pijl(if *open { PIJL_OPEN } else { PIJL_DICHT }, th).into_any_element(),
            None => div().flex_none().w(px(t::ICOON)).into_any_element(),
        };
        div()
            .id(i)
            .role(Role::TreeItem)
            .aria_label(regel.sleutel.iter().fold(regel.waarde.to_string(), |waarde, sleutel| format!("{sleutel}: {waarde}")))
            .aria_level(regel.diepte + 1)
            .aria_selected(gekozen)
            .when(gekozen, |d| d.aria_active_descendant().bg(rgb(th.sel)).border_color(rgb(th.accent)))
            .when_some(regel.tak.as_ref(), |d, (_, open)| d.aria_expanded(*open))
            .border_l(px(t::STREEP))
            .when(!gekozen, |d| d.border_color(transparent_black()))
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(t::H_RIJ))
            .pl(px(t::PAD - t::STREEP + regel.diepte as f32 * t::INSPRING))
            .pr(px(t::PAD))
            .child(pijl_of_ruimte)
            .children(regel.sleutel.clone().map(|sleutel| {
                div()
                    .flex()
                    .flex_none()
                    .child(div().when(regel.index, |d| d.text_color(rgb(th.mute))).child(sleutel))
                    .child(div().text_color(rgb(th.mute)).child(":"))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(regel.tak.is_some(), |d| d.text_color(rgb(th.mute)))
                    .child(regel.waarde.clone()),
            )
            .when_some(regel.tak.clone(), |d, (pad, open)| {
                d.hover(|d| d.bg(rgb(th.sel))).on_click(cx.listener(move |this, klik: &ClickEvent, _, cx| {
                    this.gekozen = i;
                    this.klap(pad.clone(), !open, klik.modifiers().alt, cx)
                }))
            })
            .into_any_element()
    }
}

/// De onderdelen van een object of lijst, met hun pointer.
fn kinderen<'a>(waarde: &'a Value, pad: &str) -> Vec<(String, &'a Value)> {
    match waarde {
        Value::Object(map) => map.iter().map(|(k, w)| (format!("{pad}/{}", k.replace('~', "~0").replace('/', "~1")), w)).collect(),
        Value::Array(lijst) => lijst.iter().enumerate().map(|(i, w)| (format!("{pad}/{i}"), w)).collect(),
        _ => Vec::new(),
    }
}

fn voeg_toe(waarde: &Value, pad: &str, diepte: usize, open: &HashSet<String>, regels: &mut Vec<Regel>) {
    let sleutels: Vec<(SharedString, bool)> = match waarde {
        Value::Object(map) => map.keys().map(|k| (SharedString::from(k.clone()), false)).collect(),
        Value::Array(lijst) => (0..lijst.len()).map(|i| (SharedString::from(i.to_string()), true)).collect(),
        _ => return,
    };
    for ((pad, kind), (sleutel, index)) in kinderen(waarde, pad).into_iter().zip(sleutels) {
        let tak = kind.is_object() || kind.is_array();
        let is_open = tak && open.contains(&pad);
        regels.push(Regel {
            diepte,
            sleutel: Some(sleutel),
            index,
            waarde: if tak { telling(kind) } else { blad(kind) },
            tak: tak.then(|| (pad.clone(), is_open)),
        });
        if is_open {
            voeg_toe(kind, &pad, diepte + 1, open, regels);
        }
    }
}

/// Alle takken onder en met `waarde`.
fn verzamel(waarde: &Value, pad: &str, takken: &mut Vec<String>) {
    if waarde.is_object() || waarde.is_array() {
        takken.push(pad.to_string());
        for (pad, kind) in kinderen(waarde, pad) {
            verzamel(kind, &pad, takken);
        }
    }
}

/// Een object of lijst, kort: {3} of [12].
fn telling(waarde: &Value) -> SharedString {
    match waarde {
        Value::Object(map) => format!("{{{}}}", map.len()).into(),
        Value::Array(lijst) => format!("[{}]", lijst.len()).into(),
        _ => SharedString::default(),
    }
}

/// Een tekst, getal, waar of onwaar, of null, zoals in json.
fn blad(waarde: &Value) -> SharedString {
    let tekst = waarde.to_string();
    match tekst.char_indices().nth(MAX_TEKENS) {
        Some((i, _)) => format!("{}…", &tekst[..i]).into(),
        None => tekst.into(),
    }
}

impl Render for Json {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        uniform_list("json", self.regels.len(), cx.processor(Self::regels))
            .size_full()
            .py(px(8.0))
            .track_scroll(&self.scroll)
    }
}
