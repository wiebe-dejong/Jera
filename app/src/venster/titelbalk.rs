//! De titelbalk met een tab per project.

use super::*;

/// Een langere projectnaam wordt in de tab afgekapt; het kaartje toont hem dan helemaal.
const B_NAAM: f32 = 180.0;

impl Jera {
    /// Schuift de gekozen tab in beeld.
    pub(super) fn rol_naar_tab(&self) {
        if let Some(tab) = self.tabs.get(self.actief) {
            self.rol_naar(&tab.root);
        }
    }

    /// Schuift de tab van `root` in beeld.
    pub(super) fn rol_naar(&self, root: &Path) {
        let thuis = crate::thuis();
        if let Some(plek) = self.tabs.iter().filter(|tab| tab.root != thuis).position(|tab| tab.root == root) {
            self.tabs_rol.scroll_to_item(plek);
        }
    }

    pub(super) fn titelbalk(&self, th: &Thema, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // De vaste tab van de Jera-sessie, voor de projecten: het teken en de status van de sessie.
        let thuis = crate::thuis();
        let thuis_tab = self.tabs.iter().position(|tab| tab.root == thuis);
        let thuis_status = thuis_tab.and_then(|index| self.tabs[index].sessies.iter().map(|s| s.status).min());
        self.toetsen.begin(Lijst::Tabs, self.tabs.get(self.actief).map(|tab| Rij::Tab(tab.root.clone())), window, cx);
        let jera = tab_vak(th, thuis_tab == Some(self.actief))
            .id("thuis")
            .role(Role::Tab)
            .aria_label(met_status("kernel".into(), thuis_status))
            .aria_selected(thuis_tab == Some(self.actief))
            .flex_none()
            .child(svg().data(LOGO).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
            .tooltip(|_, cx| cx.new(|_| Tip(vec![t("kernel", "kernel").into()])).into())
            .children(thuis_status.map(|status| {
                let woord = status.woord();
                div()
                    .id("thuisstatus")
                    .flex_none()
                    .child(icoon(status, "thuisdraai", th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
            }))
            .on_click(cx.listener(|this, _, window, cx| this.open_thuis(window, cx)));
        let jera = self.toetsen.rij(Lijst::Tabs, Rij::Tab(thuis.clone()), jera, window, th, cx);
        let aantal = self.tabs.iter().filter(|tab| tab.root != thuis).count();
        let tabs = self.tabs.iter().enumerate().filter(|(_, tab)| tab.root != thuis).map(|(index, tab)| {
            let actief = index == self.actief;
            // De slechtste status van de sessies in de tab: rood boven geel boven groen.
            let slechtste = tab.sessies.iter().map(|s| s.status).min();
            let root = tab.root.clone();
            let sessies = match tab.sessies.len() {
                1 => t("1 sessie", "1 session").to_string(),
                n => format!("{n} {}", t("sessies", "sessions")),
            };
            // Onder de muis staat een kruisje op de plek van het aantal. Beide staan er altijd,
            // zodat het kruisje er nog is als de muis tijdens de klik iets beweegt.
            let groep = SharedString::from(format!("tab-{index}"));
            let rechts = div()
                .relative()
                .flex()
                .justify_center()
                .min_w(px(t::ICOON))
                .child(
                    div()
                        .text_color(rgb(th.mute))
                        .group_hover(groep.clone(), |s| s.invisible())
                        .child(tab.sessies.len().to_string()),
                )
                .child(
                    div()
                        .id(("sluit", index))
                        .role(Role::Button)
                        .aria_label(format!("{} {}", naam(&tab.root), t("sluiten", "close")))
                        .absolute()
                        .inset_0()
                        .flex()
                        .justify_center()
                        .text_color(rgb(th.mute))
                        .invisible()
                        .group_hover(groep.clone(), |s| s.visible())
                        .hover(|d| d.text_color(rgb(th.ink)))
                        .child("×")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.sluit_tab(root.clone(), window, cx);
                        })),
                );
            let vak = tab_vak(th, actief)
                .id(("tab", index))
                .role(Role::Tab)
                .aria_label(met_status(format!("{}, {sessies}", naam(&tab.root)), slechtste))
                .aria_selected(actief)
                .aria_size_of_set(aantal)
                .flex_none()
                .group(groep)
                .children(slechtste.map(|status| {
                    let woord = status.woord();
                    div()
                        .id(("tabstatus", index))
                        .flex_none()
                        .child(icoon(status, ("tabdraai", index), th))
                        .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
                }))
                .child({
                    let naam = naam(&tab.root);
                    // In deze letter is elk teken 0,6 keer zo breed als hoog.
                    let lang = naam.chars().count() as f32 * t::TEKST * 0.6 > B_NAAM;
                    let vol: SharedString = naam.clone().into();
                    div()
                        .id(("tabnaam", index))
                        .max_w(px(B_NAAM))
                        .truncate()
                        .child(naam)
                        .when(lang, |d| d.tooltip(move |_, cx| cx.new(|_| Tip(vec![vol.clone()])).into()))
                })
                .child(div().flex().justify_center().min_w(px(t::ICOON)).font_weight(FontWeight::NORMAL).child(rechts))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.actief = index;
                    this.focus(window, cx);
                    cx.notify();
                }));
            let vak = self.toetsen.rij(Lijst::Tabs, Rij::Tab(tab.root.clone()), vak, window, th, cx);
            // Samen een onderdeel, zodat `rol_naar_tab` op de plek van de tab kan rekenen.
            div().flex().flex_none().h_full().child(lijn(th)).child(vak)
        });
        let tabs: Vec<Div> = tabs.collect();
        div()
            .id("titelbalk")
            .role(Role::TabList)
            .aria_label(t("projecten", "projects"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Tabs, e, window, cx)))
            .flex()
            .flex_none()
            .h(px(t::H_TITELBALK))
            // De tabs beginnen op de lijn van de linkerkolom.
            .pl(px(self.kolom_breedte(window) - t::LIJN))
            .bg(rgb(th.bar))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(lijn(th))
            .child(jera)
            // Passen ze niet, dan schuiven de tabs; `+ map` blijft staan.
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .min_w_0()
                    .mb(px(-t::LIJN))
                    .pb(px(t::LIJN))
                    .overflow_x_scroll()
                    .track_scroll(&self.tabs_rol)
                    .children(tabs),
            )
            .child(lijn(th))
            .child(
                tab_vak(th, false)
                    .id("map")
                    .role(Role::Button)
                    .aria_label(t("map openen", "open folder"))
                    .aria_expanded(self.openen_open)
                    .bereikbaar(th)
                    .flex_none()
                    .child(t("+ map", "+ folder"))
                    .on_click(cx.listener(|this, _, window, cx| this.toon_openen(false, window, cx)))
                    // Openen hangt onder deze tab. De randen vallen samen met de lijnen van de titelbalk.
                    .when(self.openen_open, |d| {
                        let vak = self.openen.update(cx, |openen, cx| openen.vak(window, cx));
                        d.child(
                            div()
                                .absolute()
                                .top_full()
                                .left(px(-t::LIJN))
                                .mt(px(-t::LIJN))
                                .child(deferred(anchored().snap_to_window().child(vak)).with_priority(2)),
                        )
                    }),
            )
            .child(lijn(th))
    }
}

/// De naam van een tab voor schermlezers, met de dringendste status van haar sessies.
fn met_status(naam: String, status: Option<Status>) -> String {
    match status {
        Some(status) => format!("{naam}, {}", status.gezegd()),
        None => naam,
    }
}
