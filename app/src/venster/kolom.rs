//! De linkerkolom, met het kaartje en de vraag bij het sluiten van een tab.

use gpui_kit::base::FocusTrapElement;

use super::*;

/// Een sessie in een vraag: haar status, haar titel, en waar het telt haar project.
pub(super) struct VraagRij {
    pub(super) status: Status,
    pub(super) titel: String,
    pub(super) project: Option<String>,
}

pub(super) fn vraag_rij(sessie: &Sessie, project: bool, cx: &App) -> VraagRij {
    VraagRij {
        status: if sessie.loopt { Status::Bezig } else { sessie.status },
        titel: titel(sessie, cx),
        project: project.then(|| naam(&repo_root(&sessie.map))),
    }
}

impl Jera {
    pub(super) fn kolom(&self, breed: f32, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        // De sessie die het dringendst op mij wacht, voor de stip op "sessies".
        let wacht = self.tabs.get(self.actief).and_then(|tab| {
            tab.sessies.iter().map(|s| s.status).filter(|s| s.wacht()).min()
        });
        let knop = |stand: Stand, label: &'static str| {
            let actief = self.stand == stand;
            let stip = match wacht {
                Some(status) if stand == Stand::Sessies && !actief => Some(kleur(status, th)),
                _ => None,
            };
            let naam = match wacht.filter(|_| stip.is_some()) {
                Some(status) => format!("{label}, {}", status.woord()),
                None => label.to_string(),
            };
            div()
                .id(label)
                .role(Role::Tab)
                .aria_label(naam)
                .aria_selected(actief)
                .bereikbaar(th)
                .flex()
                // Ruimte tussen het woord en de ring van de focus.
                .px(px(GAP_KLEIN))
                .mx(px(-GAP_KLEIN))
                .text_color(rgb(th.mute))
                .when(!actief, |d| d.hover(|d| d.text_color(rgb(th.ink))))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .pt(px(t::STREEP))
                        .border_b(px(t::STREEP))
                        .border_color(transparent_black())
                        .when(actief, |d| {
                            d.text_color(rgb(th.ink)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent))
                        })
                        .gap(px(GAP_KLEIN))
                        .child(label)
                        .children(stip.map(|kleur| div().size(px(6.0)).rounded_full().bg(rgb(kleur)))),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if stand == Stand::Bestanden {
                        if let Some(tab) = this.tabs.get_mut(this.actief) {
                            tab.ververs();
                        }
                    }
                    this.stand = stand;
                    cx.notify();
                }))
        };
        let schakelaar = div()
            .id("schakelaar")
            .role(Role::TabList)
            .aria_label(t("linkerkolom", "left column"))
            .flex()
            .flex_none()
            .gap(px(18.0))
            .h(px(t::H_SCHAKELAAR))
            .px(px(t::PAD))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(knop(Stand::Sessies, t("sessies", "sessions")))
            .child(knop(Stand::Bestanden, t("bestanden", "files")));

        let inhoud = match (self.stand, self.tabs.get(self.actief)) {
            (Stand::Sessies, Some(tab)) => self.sessielijst(tab, th, window, cx).into_any_element(),
            (Stand::Bestanden, Some(tab)) => {
                // Het laatst geopende bestand, zolang zijn map openstaat.
                let gekozen = tab.bestand.clone().filter(|b| b.parent().is_some_and(|map| tab.open.contains_key(map)));
                self.toetsen.begin(Lijst::Boom, gekozen.map(Rij::Boom), window, cx);
                let hoofdmap = Item { pad: tab.root.clone(), map: true };
                let mut rijen = vec![self.boom_rij(tab, &hoofdmap, 0, Some(kort_pad(&tab.root)), window, cx)];
                self.boom(tab, &tab.root, 1, window, cx, &mut rijen);
                // Neerzetten onder de regels gaat in de hoofdmap.
                let root = tab.root.clone();
                div()
                    .id("boom")
                    .role(Role::Tree)
                    .aria_label(t("bestanden", "files"))
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Boom, e, window, cx)))
                    .min_h_full()
                    .children(rijen)
                    .on_drop::<Gesleept>(
                        cx.listener(move |this, gesleept: &Gesleept, _, cx| this.zet_neer(&gesleept.0, &root, root.clone(), cx)),
                    )
                    .into_any_element()
            }
            (Stand::Sessies | Stand::Bestanden, None) => {
                for lijst in IN_KOLOM {
                    self.toetsen.begin(lijst, None, window, cx);
                }
                lege_staat(
                th,
                t("Nog geen sessie.", "No session yet."),
                self::knop("leeg-map", t("+ map", "+ folder"), th)
                    .on_click(cx.listener(|this, _, window, cx| this.toon_openen(false, window, cx))),
                )
                .into_any_element()
            }
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(breed))
            .bg(rgb(th.bar))
            .border_r(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(schakelaar)
            .child(div().id("kolom").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.toetsen.kolom_rol).child(inhoud))
            .when(!self.gekopieerd.is_empty(), |d| d.child(self.kaartje(th, cx)))
            .when_some(self.tabs.get(self.actief).filter(|_| self.stand == Stand::Sessies), |d, tab| {
                d.child(self.oud_blok(tab, th, window, cx))
            })
    }

    /// Onder in de kolom, nadat ik een bestand uit Finder losliet: welk pad er op het klembord staat.
    pub(super) fn kaartje(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let paden = self.gekopieerd.iter().map(|pad| {
            let naam = pad.rfind('/').map_or(0, |i| i + 1);
            let map = HighlightStyle { color: Some(rgb(th.mute).into()), ..Default::default() };
            let vet = HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() };
            div().child(StyledText::new(pad.clone()).with_highlights([(0..naam, map), (naam..pad.len(), vet)]))
        });
        div()
            .id("kaartje")
            .role(Role::Status)
            .aria_label(format!("{}: {}", t("pad gekopieerd", "path copied"), self.gekopieerd.join(", ")))
            .flex_none()
            .bg(rgb(th.bg))
            .border_t(px(t::LIJN))
            .border_color(rgb(th.line_strong))
            .on_hover(cx.listener(|this, erop: &bool, _, cx| match erop {
                true => this.kaartje_weg = None,
                false => this.start_kaartje_weg(cx),
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(t::GAP))
                    .h(px(t::H_RIJ))
                    .pl(px(t::PAD))
                    .bg(rgb(th.bar))
                    .border_b(px(t::LIJN))
                    .border_color(rgb(th.line))
                    .child(svg().data(VINK).flex_none().size(px(t::ICOON)).text_color(rgb(th.ok)))
                    .child(div().flex_1().child(t("pad gekopieerd", "path copied")))
                    .child(
                        tekenknop("kaartje-sluit", "×", t("sluiten", "close"), th)
                            .bereikbaar(th)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.gekopieerd.clear();
                                this.kaartje_weg = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("kaartje-paden")
                    .max_h(px(120.0))
                    .overflow_y_scroll()
                    .p(px(t::PAD))
                    .whitespace_normal()
                    .children(paden),
            )
    }

    pub(super) fn start_kaartje_weg(&mut self, cx: &mut Context<Self>) {
        self.kaartje_weg = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(KAARTJE_DUUR).await;
            let _ = this.update(cx, |this, cx| {
                this.gekopieerd.clear();
                cx.notify();
            });
        }));
    }

    /// De vraag of de tab dicht mag terwijl er sessies draaien, met die sessies.
    pub(super) fn sluit_vraag(&self, root: &Path, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let tab = self.tabs.iter().find(|tab| tab.root == root)?;
        let kop = match crate::taal::engels() {
            true => format!("Close {}?", naam(&tab.root)),
            false => format!("{} sluiten?", naam(&tab.root)),
        };
        let rijen = tab.sessies.iter().map(|sessie| vraag_rij(sessie, false, cx)).collect();
        Some(self.vraag_vak(kop, rijen, t("Toch sluiten", "Close anyway"), th, cx))
    }

    /// De Dialoog uit het design system: de vraag en de sessies waar het om gaat. Escape of een klik
    /// ernaast annuleert, Enter gaat door.
    pub(super) fn vraag_vak(&self, kop: String, rijen: Vec<VraagRij>, toch: &'static str, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let rijen = rijen.into_iter().enumerate().map(|(index, VraagRij { status, titel, project })| {
            let naam = [Some(titel.clone()), project.clone(), Some(status.woord().to_string())];
            div()
                .id(("vraagrij", index))
                .role(Role::ListItem)
                .aria_label(naam.into_iter().flatten().collect::<Vec<_>>().join(", "))
                .flex()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_RIJ))
                .px(px(t::PAD))
                .child(icoon(status, ("vraagdraai", index), th))
                .child(div().flex_1().min_w_0().truncate().child(titel))
                .children(project.map(|project| div().flex_none().max_w(px(140.0)).truncate().text_color(rgb(th.mute)).child(project)))
        });
        let rijen: Vec<Stateful<Div>> = rijen.collect();
        deferred(
            div()
                .id("sluit-achter")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.antwoord(false, window, cx)))
                .child(
                    div()
                        .id("vraag")
                        .role(Role::AlertDialog)
                        .aria_label(kop.clone())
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
                                .child(div().min_w_0().truncate().child(kop)),
                        )
                        .child(div().id("vraag-sessies").max_h(px(8.0 * t::H_RIJ + 16.0)).overflow_y_scroll().track_scroll(&self.toetsen.boven_rol).py(px(8.0)).children(rijen))
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.0))
                                .p(px(t::PAD))
                                .border_t(px(t::LIJN))
                                .border_color(rgb(th.line))
                                .child(
                                    knop("annuleren", t("Annuleren", "Cancel"), th)
                                        .track_focus(&self.toetsen.nee)
                                        .on_click(cx.listener(|this, _, window, cx| this.antwoord(false, window, cx))),
                                )
                                .child(
                                    // De hoofdknop: vlak in `ink`, tekst in `bg`.
                                    div()
                                        .id("toch")
                                        .role(Role::DefaultButton)
                                        .aria_label(toch)
                                        .bereikbaar_in(th.bg)
                                        .track_focus(&self.toetsen.ja)
                                        .flex()
                                        .items_center()
                                        .h(px(t::H_KNOP))
                                        .px(px(8.0))
                                        .border(px(t::LIJN))
                                        .bg(rgb(th.ink))
                                        .border_color(rgb(th.ink))
                                        .text_color(rgb(th.bg))
                                        .font_weight(FontWeight::BOLD)
                                        .child(toch)
                                        .on_click(cx.listener(|this, _, window, cx| this.antwoord(true, window, cx))),
                                ),
                        )
                        .focus_trap("vraag-focus", &self.toetsen.vak),
                ),
        )
        .with_priority(3)
        .into_any_element()
    }
}
