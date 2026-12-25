//! De Dialoog uit het design system: een vraag midden in het venster. De focus blijft erin tot hij
//! dichtgaat; Escape of een klik ernaast sluit hem.

use std::rc::Rc;

use gpui_kit::{base::FocusTrapElement, *};

use crate::thema::{self as t, Thema};
use crate::toegankelijk::Bedien;

/// De hoofdknop van een dialoog: vlak in `ink`, tekst in `bg`.
pub fn hoofdknop(th: &Thema) -> Div {
    div()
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
}

/// De hoofdknop met dit woord, ook voor het toetsenbord. De rand van de focus staat er los omheen: erin
/// valt `ink` weg op zijn vlak.
pub fn hoofd(th: &Thema, id: impl Into<ElementId>, woord: &'static str) -> Stateful<Div> {
    let rand = |kleur: u32, dik: f32| BoxShadow {
        color: rgb(kleur).into(),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(dik),
        inset: false,
    };
    let randen = vec![rand(th.ink, 2.0 * t::STREEP), rand(th.bg, t::STREEP)];
    hoofdknop(th).id(id).child(woord).bedien(Role::Button, woord, th).focus_visible(|d| d.shadow(randen))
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
}

impl Dialoog {
    pub fn new(kop: impl Into<SharedString>, sluit: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        Self { kop: kop.into(), sluit: Rc::new(sluit), inhoud: Vec::new(), knoppen: Vec::new(), begin: Begin::Eerste }
    }

    pub fn inhoud(mut self, inhoud: impl IntoElement) -> Self {
        self.inhoud.push(inhoud.into_any_element());
        self
    }

    pub fn knop(mut self, knop: impl IntoElement) -> Self {
        self.knoppen.push(knop.into_any_element());
        self
    }

    pub fn begin(mut self, begin: Begin) -> Self {
        self.begin = begin;
        self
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
        let focus = window.use_keyed_state("dialoog-focus", cx, |window, cx| {
            let focus = cx.focus_handle();
            let (dit, terug, venster) = (focus.clone(), window.focused(cx), window.window_handle());
            // De knoppen zijn pas na het tekenen te vinden.
            window.defer(cx, move |window, cx| pak_focus(&dit, begin, window, cx));
            // Dicht: wat eerst de focus had krijgt hem terug, tenzij iets anders hem al pakte.
            cx.on_release(move |_, cx| {
                cx.defer(move |cx| {
                    let _ = venster.update(cx, |_, window, cx| match terug {
                        Some(terug) if window.focused(cx).is_none() => window.focus(&terug, cx),
                        _ => {}
                    });
                })
            })
            .detach();
            focus
        });
        let focus = focus.read(cx).clone();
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
            .child(div().flex().justify_end().gap(px(8.0)).p(px(t::PAD)).border_t(px(t::LIJN)).border_color(rgb(th.line)).children(self.knoppen))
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
