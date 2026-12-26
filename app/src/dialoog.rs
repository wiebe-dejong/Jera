//! De Dialoog uit het design system: een vraag midden in het venster. De focus blijft erin tot hij
//! dichtgaat; Escape of een klik ernaast sluit hem. Zolang er een openstaat doen de sneltoetsen van het
//! venster erachter niets.

use std::rc::Rc;

use gpui_kit::{base::FocusTrapElement, *};

use crate::thema::{self as t, Thema};
use crate::toegankelijk::{Bedien, rol, schuif, stap_in};

/// De hoofdknop met dit woord: vlak in `ink`, tekst in `bg`. De ring van de focus staat er los omheen:
/// erin valt `ink` weg op zijn vlak.
pub fn hoofd(th: &Thema, id: impl Into<ElementId>, woord: &'static str) -> Stateful<Div> {
    let rand = |kleur: u32, dik: f32| BoxShadow {
        color: rgb(kleur).into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(dik),
        inset: false,
    };
    let randen = vec![rand(th.ink, 2.0 * t::STREEP), rand(th.bg, t::STREEP)];
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .h(px(t::H_KNOP))
        .px(px(8.0))
        .border(px(t::LIJN))
        .bg(rgb(th.ink))
        .border_color(rgb(th.ink))
        .text_color(rgb(th.bg))
        .font_weight(FontWeight::BOLD)
        .child(woord)
        .bedien(Role::Button, woord, th)
        .focus_visible(|d| d.shadow(randen))
}

/// Welke knop de focus krijgt als er in de inhoud niets is wat hem al heeft.
#[derive(Clone, Copy)]
pub enum Begin {
    /// De eerste, de veilige.
    Eerste,
    Laatste,
    /// Geen: elk antwoord gooit iets weg.
    Geen,
}

type Klik = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Dialoog {
    kop: SharedString,
    sluit: Klik,
    inhoud: Vec<AnyElement>,
    knoppen: Vec<AnyElement>,
    begin: Begin,
    /// Wat scrolt als het hoger is dan dit.
    lang: Option<(Pixels, Stateful<Div>)>,
}

impl Dialoog {
    pub fn new(kop: impl Into<SharedString>, sluit: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        Self { kop: kop.into(), sluit: Rc::new(sluit), inhoud: Vec::new(), knoppen: Vec::new(), begin: Begin::Eerste, lang: None }
    }

    pub fn inhoud(mut self, inhoud: impl IntoElement) -> Self {
        self.inhoud.push(inhoud.into_any_element());
        self
    }

    pub fn knop(mut self, knop: impl IntoElement) -> Self {
        self.knoppen.push(knop.into_any_element());
        self
    }

    /// De inhoud die kan scrollen, ook met de pijlen: hoogstens zo hoog.
    pub fn lang(mut self, hoog: Pixels, inhoud: Stateful<Div>) -> Self {
        self.lang = Some((hoog, inhoud));
        self
    }

    pub fn begin(mut self, begin: Begin) -> Self {
        self.begin = begin;
        self
    }
}

/// De dialogen die openstaan.
#[derive(Default)]
struct Dialogen(Vec<Open>);

impl Global for Dialogen {}

#[derive(Clone)]
pub struct Open {
    venster: AnyWindowHandle,
    pub focus: FocusHandle,
    /// Wat de focus had voor de dialoog openging.
    pub terug: Option<FocusHandle>,
}

/// De dialoog die in dit venster het laatst openging. Gaat hij dicht, dan is hij hier nog even te vinden.
pub fn open(window: &Window, cx: &App) -> Option<Open> {
    let venster = window.window_handle();
    cx.try_global::<Dialogen>()?.0.iter().rfind(|open| open.venster == venster).cloned()
}

/// Geeft `naar` de focus. Staat er een dialoog open, dan pas als die dichtgaat.
pub fn geef_focus(naar: &FocusHandle, window: &mut Window, cx: &mut App) {
    let venster = window.window_handle();
    match cx.default_global::<Dialogen>().0.iter_mut().find(|open| open.venster == venster) {
        Some(onderste) => onderste.terug = Some(naar.clone()),
        None => window.focus(naar, cx),
    }
}

/// Geeft de dialoog de focus, tenzij iets erin hem al heeft.
fn pak_focus(focus: &FocusHandle, begin: Begin, window: &mut Window, cx: &mut App) {
    if focus.contains_focused(window, cx) {
        return;
    }
    window.focus(focus, cx);
    // Nooit meer stappen dan er knoppen zijn.
    for _ in 0..match begin {
        Begin::Geen => 0,
        Begin::Eerste => 1,
        Begin::Laatste => 20,
    } {
        let voor = window.focused(cx);
        window.focus_next(cx);
        if !focus.contains_focused(window, cx) || focus.is_focused(window) {
            if let Some(voor) = voor {
                window.focus(&voor, cx);
            }
            break;
        }
    }
}

impl RenderOnce for Dialoog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (th, maat, begin) = (t::thema(window), window.viewport_size(), self.begin);
        // Bestaat zolang de dialoog in beeld is, dus elke nieuwe dialoog pakt de focus opnieuw.
        let staat = window.use_keyed_state("dialoog-focus", cx, |window, cx| {
            let open = Open { venster: window.window_handle(), focus: cx.focus_handle(), terug: window.focused(cx) };
            cx.default_global::<Dialogen>().0.push(open.clone());
            // De knoppen zijn pas na het tekenen te vinden.
            let dit = open.focus.clone();
            window.defer(cx, move |window, cx| pak_focus(&dit, begin, window, cx));
            // Dicht: wat eerst de focus had krijgt hem terug, tenzij iets anders hem al pakte.
            let dit = open.focus.clone();
            cx.on_release(move |_, cx| {
                let dialogen = &mut cx.default_global::<Dialogen>().0;
                let Some(plek) = dialogen.iter().position(|open| open.focus == dit) else { return };
                let open = dialogen.remove(plek);
                cx.defer(move |cx| {
                    let _ = open.venster.update(cx, |_, window, cx| match open.terug {
                        Some(terug) if window.focused(cx).is_none_or(|nu| nu == open.focus) => window.focus(&terug, cx),
                        _ => {}
                    });
                })
            })
            .detach();
            (open.focus, cx.focus_handle(), ScrollHandle::new())
        });
        let (focus, rij, greep) = staat.read(cx).clone();
        let hoog = self.lang.as_ref().map(|(hoog, _)| *hoog);
        let lang = self.lang.map(|(hoog, inhoud)| inhoud.max_h(hoog).overflow_y_scroll().track_scroll(&greep));
        let escape = self.sluit.clone();
        let vak = div()
            .id("dialoog")
            .role(Role::Dialog)
            .aria_label(self.kop.clone())
            .flex()
            .flex_col()
            .w(px(420.0))
            .bg(rgb(th.bg))
            .border(px(t::LIJN))
            .border_color(rgb(th.line_strong))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(move |e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    escape(&MouseDownEvent::default(), window, cx);
                }
            })
            .on_key_down(move |e: &KeyDownEvent, window, cx| {
                // Spatie en de pijlen opzij zijn van de knoppen.
                let Some(hoog) = hoog.filter(|_| !matches!(e.keystroke.key.as_str(), "space" | "left" | "right")) else { return };
                if let Some(rol) = rol(&e.keystroke, hoog) {
                    schuif(&greep, rol);
                    cx.stop_propagation();
                    window.refresh();
                }
            })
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
                    .child(div().min_w_0().truncate().child(self.kop)),
            )
            .children(self.inhoud)
            .children(lang)
            .child(
                div()
                    .id("dialoog-knoppen")
                    .track_focus(&rij)
                    .on_any_mouse_down(|_, window, _| window.prevent_default())
                    .on_key_down(move |e: &KeyDownEvent, window, cx| {
                        if let ("left" | "right", false) = (e.keystroke.key.as_str(), e.keystroke.modifiers.modified()) {
                            stap_in(&rij, e.keystroke.key == "left", window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .p(px(t::PAD))
                    .border_t(px(t::LIJN))
                    .border_color(rgb(th.line))
                    .children(self.knoppen),
            )
            .focus_trap("dialoog-val", &focus);
        let sluit = self.sluit;
        let achter = div()
            .id("dialoog-achter")
            .flex()
            .items_center()
            .justify_center()
            .w(maat.width)
            .h(maat.height)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |e, window, cx| sluit(e, window, cx))
            .child(vak);
        // Over het hele venster, waar de dialoog ook getekend wordt.
        deferred(anchored().position(point(px(0.0), px(0.0))).child(achter)).with_priority(3)
    }
}
