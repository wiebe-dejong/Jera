use super::sessielijst::status_icoon;
use super::*;

const B_NAAM: f32 = 180.0;

impl Jera {
    pub(super) fn rol_naar_tab(&self) {
        if let Some(tab) = self.tabs.get(self.actief) {
            self.rol_naar(&tab.root);
        }
    }

    pub(super) fn rol_naar(&self, root: &Path) {
        let thuis = crate::thuis();
        if let Some(plek) = self.tabs.iter().filter(|tab| tab.root != thuis).position(|tab| tab.root == root) {
            self.tabs_rol.scroll_to_item(plek);
        }
    }

    pub(super) fn titelbalk(&self, th: &Thema, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let thuis = crate::thuis();
        self.toetsen.begin(Lijst::Tabs, self.tabs.get(self.actief).map(|tab| Rij::Tab(tab.root.clone())), window, cx);
        let jera = self.thuis_tab(&thuis, th, window, cx);
        let projecten: Vec<_> = self.tabs.iter().enumerate().filter(|(_, tab)| tab.root != thuis).collect();
        let aantal = projecten.len();
        let tabs: Vec<Div> = projecten.into_iter().map(|(index, tab)| self.project_tab(index, tab, aantal, th, window, cx)).collect();
        div()
            .id("titelbalk")
            .role(Role::TabList)
            .aria_label(t("projecten", "projects"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Tabs, e, window, cx)))
            .flex()
            .flex_none()
            .h(px(thema::H_TITELBALK))
            .pl(px(self.kolom_breedte(window) - thema::LIJN))
            .bg(rgb(th.bar))
            .border_b(px(thema::LIJN))
            .border_color(rgb(th.line))
            .child(lijn(th))
            .child(jera)
            .child(
                div()
                    .id("tabs")
                    .flex()
                    .min_w_0()
                    .mb(px(-thema::LIJN))
                    .pb(px(thema::LIJN))
                    .overflow_x_scroll()
                    .track_scroll(&self.tabs_rol)
                    .children(tabs),
            )
            .child(lijn(th))
            .child(self.map_openen(th, window, cx))
            .child(lijn(th))
    }

    fn thuis_tab(&self, thuis: &Path, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let index = self.tabs.iter().position(|tab| tab.root == thuis);
        let actief = index == Some(self.actief);
        let status = index.and_then(|index| self.tabs[index].sessies.iter().map(|s| s.status).min());
        let vak = tab_vak(th, actief)
            .id("thuis")
            .role(Role::Tab)
            .aria_label(met_status("kernel".into(), status))
            .aria_selected(actief)
            .flex_none()
            .child(svg().data(LOGO).flex_none().size(px(thema::ICOON)).text_color(rgb(th.ink)))
            .tooltip(|_, cx| cx.new(|_| Tip(vec![t("kernel", "kernel").into()])).into())
            .children(status.map(|status| status_icoon(status, status.woord(), "thuisstatus", "thuisdraai", th)))
            .on_click(cx.listener(|this, _, window, cx| this.open_thuis(window, cx)));
        self.toetsen.rij(Lijst::Tabs, Rij::Tab(thuis.to_path_buf()), vak, window, th, cx)
    }

    fn project_tab(&self, index: usize, tab: &Tab, aantal: usize, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Div {
        let actief = index == self.actief;
        let slechtste = tab.sessies.iter().map(|s| s.status).min();
        let sessies = match tab.sessies.len() {
            1 => t("1 sessie", "1 session").to_string(),
            n => format!("{n} {}", t("sessies", "sessions")),
        };
        let naam = naam(&tab.root);
        let lang = naam.chars().count() as f32 * thema::TEKST * 0.6 > B_NAAM;
        let vol: SharedString = naam.clone().into();
        let groep = SharedString::from(format!("tab-{index}"));
        let vak = tab_vak(th, actief)
            .id(("tab", index))
            .role(Role::Tab)
            .aria_label(met_status(format!("{naam}, {sessies}"), slechtste))
            .aria_selected(actief)
            .aria_size_of_set(aantal)
            .flex_none()
            .group(groep.clone())
            .children(slechtste.map(|status| status_icoon(status, status.woord(), ("tabstatus", index), ("tabdraai", index), th)))
            .child(
                div()
                    .id(("tabnaam", index))
                    .max_w(px(B_NAAM))
                    .truncate()
                    .child(naam)
                    .when(lang, |d| d.tooltip(move |_, cx| cx.new(|_| Tip(vec![vol.clone()])).into())),
            )
            .child(aantal_of_kruis(index, tab, groep, th, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.actief = index;
                this.focus(window, cx);
                cx.notify();
            }));
        let vak = self.toetsen.rij(Lijst::Tabs, Rij::Tab(tab.root.clone()), vak, window, th, cx);
        div().flex().flex_none().h_full().child(lijn(th)).child(vak)
    }

    fn map_openen(&self, th: &Thema, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        tab_vak(th, false)
            .id("map")
            .role(Role::Button)
            .aria_label(t("map openen", "open folder"))
            .aria_expanded(self.bovenop.openen)
            .bereikbaar(th)
            .flex_none()
            .child(t("+ map", "+ folder"))
            .on_click(cx.listener(|this, _, window, cx| this.toon_openen(false, window, cx)))
            .when(self.bovenop.openen, |d| {
                let vak = self.openen.update(cx, |openen, cx| openen.vak(window, cx));
                d.child(
                    div()
                        .absolute()
                        .top_full()
                        .left(px(-thema::LIJN))
                        .mt(px(-thema::LIJN))
                        .child(deferred(anchored().snap_to_window().child(vak)).with_priority(2)),
                )
            })
    }
}

fn aantal_of_kruis(index: usize, tab: &Tab, groep: SharedString, th: &Thema, cx: &mut Context<Jera>) -> Div {
    let root = tab.root.clone();
    let aantal = div().text_color(rgb(th.mute)).group_hover(groep.clone(), |s| s.invisible()).child(tab.sessies.len().to_string());
    let kruis = div()
        .id(("sluit", index))
        .role(Role::Button)
        .aria_label(format!("{} {}", naam(&tab.root), t("sluiten", "close")))
        .absolute()
        .inset_0()
        .flex()
        .justify_center()
        .text_color(rgb(th.mute))
        .invisible()
        .group_hover(groep, |s| s.visible())
        .hover(|d| d.text_color(rgb(th.ink)))
        .child("×")
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.sluit_tab(root.clone(), window, cx);
        }));
    div()
        .flex()
        .justify_center()
        .min_w(px(thema::ICOON))
        .font_weight(FontWeight::NORMAL)
        .child(div().relative().flex().justify_center().min_w(px(thema::ICOON)).child(aantal).child(kruis))
}

fn met_status(naam: String, status: Option<Status>) -> String {
    match status {
        Some(status) => format!("{naam}, {}", status.gezegd()),
        None => naam,
    }
}
