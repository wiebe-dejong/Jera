//! De tweede terminal, naast die van de gekozen sessie. De gekozen sessie heeft de focus; een klik
//! in de andere terminal kiest die, en ze blijven allebei op hun plek.

use super::sessielijst::GesleepteSessie;
use super::*;

pub(super) const NAAST: &[u8] = include_bytes!("../../iconen/naast.svg");

impl Tab {
    /// De sessie in de tweede terminal, als die er is.
    pub(super) fn naast_sessie(&self) -> Option<&Sessie> {
        let gekozen = self.sessies.get(self.gekozen)?.id;
        self.sessies.iter().find(|s| Some(s.id) == self.naast && s.id != gekozen)
    }

    /// Kiest sessie `index`. Staat ze al in de tweede terminal, dan gaat alleen de focus daarheen.
    pub(super) fn kies(&mut self, index: usize) {
        let Some(id) = self.sessies.get(index).map(|s| s.id) else { return };
        if self.naast_sessie().is_some_and(|s| s.id == id) {
            self.naast = self.sessies.get(self.gekozen).map(|s| s.id);
            self.naast_links = !self.naast_links;
        }
        self.gekozen = index;
    }
}

/// Welke sessie blijft staan als `id` links of rechts in beeld komt, met `gekozen` en `naast` nu in
/// beeld. Niets als `id` al alleen in beeld is.
fn blijft(id: usize, links: bool, gekozen: usize, naast: Option<usize>, naast_links: bool) -> Option<usize> {
    let Some(naast) = naast else { return (gekozen != id).then_some(gekozen) };
    let (l, r) = if naast_links { (naast, gekozen) } else { (gekozen, naast) };
    match id {
        _ if id == l => Some(r),
        _ if id == r => Some(l),
        _ if links => Some(r),
        _ => Some(l),
    }
}

impl Jera {
    /// Zet sessie `id` links of rechts in beeld, naast wat er al staat.
    pub(super) fn zet_naast(&mut self, id: usize, links: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        cx.notify();
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let naast = tab.naast_sessie().map(|s| s.id);
        let Some(gekozen) = tab.sessies.get(tab.gekozen).map(|s| s.id) else { return };
        let Some(plek) = tab.sessies.iter().position(|s| s.id == id) else { return };
        let Some(ander) = blijft(id, links, gekozen, naast, tab.naast_links) else { return };
        tab.gekozen = plek;
        tab.naast = Some(ander);
        tab.naast_links = !links;
        self.focus(window, cx);
    }

    /// Opent sessie `id` in de tweede terminal: rechts, of op de plek van wat daar al stond.
    pub(super) fn open_ernaast(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let links = self.tabs.get(self.actief).is_some_and(|tab| tab.naast_sessie().is_some() && tab.naast_links);
        self.zet_naast(id, links, window, cx);
    }

    /// Haalt de terminal van sessie `id` uit beeld. De sessie zelf loopt door.
    pub(super) fn sluit_paneel(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            if tab.sessies.get(tab.gekozen).is_some_and(|s| s.id == id) {
                if let Some(plek) = tab.naast_sessie().and_then(|naast| tab.sessies.iter().position(|s| s.id == naast.id)) {
                    tab.gekozen = plek;
                }
            }
            tab.naast = None;
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// De terminal van de gekozen sessie, met de tweede ernaast als die er is.
    pub(super) fn panelen(&self, tab: &Tab, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let gekozen = tab.sessies.get(tab.gekozen)?;
        let vak = || div().relative().flex_1().min_w_0().h_full();
        // De terminal zelf heeft geen naam: die weet alleen het venster.
        let terminal = |sessie: &Sessie| {
            div()
                .id(("terminal", sessie.id))
                .role(Role::Group)
                .aria_label(format!("terminal, {}, {}", titel(sessie, cx), sessie.status.woord()))
                .size_full()
                .child(sessie.terminal.clone())
        };
        let Some(naast) = tab.naast_sessie() else {
            let id = gekozen.id;
            let terminal = terminal(gekozen);
            let helften = [true, false].map(|links| {
                neerzetten(links, move |gesleept| gesleept != id, th, cx).w(relative(0.5)).map(|d| if links { d.left_0() } else { d.right_0() })
            });
            return Some(vak().child(terminal).children(helften).into_any_element());
        };
        let (l, r) = if tab.naast_links { (naast, gekozen) } else { (gekozen, naast) };
        let (terminal_l, terminal_r) = (terminal(l), terminal(r));
        let mut paneel = |sessie: &Sessie, terminal: Stateful<Div>, links: bool| {
            let id = sessie.id;
            let actief = id == gekozen.id;
            div()
                .relative()
                .flex()
                .flex_col()
                .h_full()
                .min_w_0()
                .child(self.paneel_kop(sessie, actief, th, cx))
                .child(div().flex_1().min_h_0().child(terminal))
                .child(neerzetten(links, move |gesleept| gesleept != id, th, cx).left_0().w_full())
                .when(!actief, |d| {
                    // De klik gaat daarna gewoon door naar de terminal zelf.
                    d.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                        let plek = this.tabs.get(this.actief).and_then(|tab| tab.sessies.iter().position(|s| s.id == id));
                        if let Some(plek) = plek {
                            this.kies_sessie(plek, window, cx);
                        }
                    }))
                })
        };
        let links = paneel(l, terminal_l, true).flex_none().w(relative(tab.deel));
        let rechts = paneel(r, terminal_r, false).flex_1().border_l(px(t::LIJN)).border_color(rgb(th.line));
        Some(
            vak()
                .flex()
                .on_drag_move::<Rand>(cx.listener(|this, e: &DragMoveEvent<Rand>, _, cx| {
                    if matches!(e.drag(cx), Rand::Naast) {
                        this.versleep_naast(e.event.position.x, e.bounds, cx);
                    }
                }))
                .child(links)
                .child(rechts)
                .child(greep("rand-naast", Rand::Naast, th, cx).left(relative(tab.deel)).ml(px(-GREEP)))
                .into_any_element(),
        )
    }

    /// Boven elk van de twee terminals: de status, de titel en het kruisje.
    fn paneel_kop(&self, sessie: &Sessie, actief: bool, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let id = sessie.id;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ))
            .pl(px(t::PAD))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .text_color(rgb(if actief { th.ink } else { th.mute }))
            .when(actief, |d| d.font_weight(FontWeight::BOLD))
            .child(icoon(sessie.status, ("paneeldraai", id), th))
            .child(div().flex_1().min_w_0().truncate().child(titel(sessie, cx)))
            .child(
                tekenknop(("paneel-sluit", id), "×", format!("{} {}", titel(sessie, cx), t("uit beeld", "hide")), th)
                    .bereikbaar(th)
                    .on_click(cx.listener(move |this, _, window, cx| this.sluit_paneel(id, window, cx))),
            )
    }

    fn versleep_naast(&mut self, x: Pixels, vak: Bounds<Pixels>, cx: &mut Context<Self>) {
        let breed = f32::from(vak.size.width).max(1.0);
        self.verdeel(breed, |_| f32::from(x - vak.left()) / breed);
        self.rand_gesleept = true;
        cx.notify();
    }

    /// Verdeelt een breedte over de twee terminals. Geen wordt smaller dan `MIN_TERMINAL`.
    pub(super) fn verdeel(&mut self, breed: f32, deel: impl FnOnce(f32) -> f32) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let smalst = (MIN_TERMINAL / breed).min(0.5);
        tab.deel = deel(tab.deel).clamp(smalst, 1.0 - smalst);
    }
}

/// Waar ik een sessie uit de lijst neerzet, links of rechts. Te zien zolang ze erboven hangt.
fn neerzetten(links: bool, mag: impl Fn(usize) -> bool + 'static, th: &Thema, cx: &mut Context<Jera>) -> Div {
    let (bar, accent) = (th.bar, th.accent);
    div()
        .absolute()
        .top_0()
        .h_full()
        .can_drop(move |gesleept, _, _| gesleept.downcast_ref::<GesleepteSessie>().is_some_and(|g| mag(g.id)))
        .drag_over::<GesleepteSessie>(move |d, _, _, _| {
            d.bg(rgba((bar << 8) | 0xB0)).border(px(t::LIJN)).border_dashed().border_color(rgb(accent))
        })
        .on_drop::<GesleepteSessie>(cx.listener(move |this, gesleept: &GesleepteSessie, window, cx| {
            this.zet_naast(gesleept.id, links, window, cx)
        }))
}

#[cfg(test)]
mod tests {
    use super::blijft;

    #[::core::prelude::v1::test]
    fn wat_er_blijft_staan() {
        // Eén terminal in beeld.
        assert_eq!(blijft(1, false, 1, None, false), None);
        assert_eq!(blijft(2, false, 1, None, false), Some(1));
        // 1 links en 2 rechts, met 1 gekozen.
        assert_eq!(blijft(3, false, 1, Some(2), false), Some(1));
        assert_eq!(blijft(3, true, 1, Some(2), false), Some(2));
        assert_eq!(blijft(1, false, 1, Some(2), false), Some(2));
        assert_eq!(blijft(2, true, 1, Some(2), false), Some(1));
        // Hetzelfde met 2 gekozen.
        assert_eq!(blijft(3, false, 2, Some(1), true), Some(1));
    }
}
