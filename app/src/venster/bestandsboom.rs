use gpui_kit::base::FocusTrapElement;

use super::*;
use crate::crash;

#[derive(Clone)]
pub(super) struct Item {
    pub(super) pad: PathBuf,
    pub(super) map: bool,
}

pub(super) enum BoomRegel {
    Item(Item, usize),
    Nieuw(Option<&'static str>, usize),
}

impl BoomRegel {
    pub(super) fn rij(&self) -> Option<Rij> {
        match self {
            BoomRegel::Item(item, _) => Some(Rij::Boom(item.pad.clone())),
            BoomRegel::Nieuw(..) => None,
        }
    }
}

pub(super) struct Menu {
    pad: PathBuf,
    plek: Point<Pixels>,
    plakbaar: Vec<PathBuf>,
    sub: Option<Sub>,
}

impl Menu {
    pub(super) fn heeft_sub(&self, sub: Sub) -> bool {
        self.sub == Some(sub)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sub {
    Nieuw,
    Pad,
}

fn sub_boven(sub: Sub, in_app: bool) -> f32 {
    let nieuw = if in_app { thema::H_RIJ + H_SCHEIDING } else { 0.0 };
    match sub {
        Sub::Nieuw => nieuw,
        Sub::Pad => nieuw + thema::H_RIJ * 3.0 + H_SCHEIDING,
    }
}

#[derive(Clone)]
pub(super) struct Gesleept(pub(super) PathBuf);

impl Render for Gesleept {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let th = thema::thema(window);
        let icoon = match self.0.is_dir() {
            true => bestandsicoon::map(false, th),
            false => bestandsicoon::bestand(&self.0, th),
        };
        sleepvak(th).child(icoon).child(naam(&self.0))
    }
}

pub(super) const SOORTEN: [(&str, &str); 13] = [
    ("bestand", ""),
    ("markdown", ".md"),
    ("rust", ".rs"),
    ("python", ".py"),
    ("typescript", ".ts"),
    ("javascript", ".js"),
    ("html", ".html"),
    ("css", ".css"),
    ("json", ".json"),
    ("toml", ".toml"),
    ("yaml", ".yml"),
    ("shell", ".sh"),
    ("tekst", ".txt"),
];

#[derive(Clone, Copy)]
pub(super) enum Keuze {
    Nieuw(Option<&'static str>),
    Kopieer,
    Pad { vanaf_root: bool },
    Plak,
    Hernoem,
    Prullenmand,
    InApp,
}

pub(super) const VERBORGEN: [&str; 2] = [".git", ".DS_Store"];

fn lees_map(map: &Path) -> Vec<Item> {
    let mut items: Vec<Item> = std::fs::read_dir(map)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !VERBORGEN.contains(&e.file_name().to_string_lossy().as_ref()))
        .map(|e| {
            let pad = e.path();
            let map = e.file_type().is_ok_and(|soort| if soort.is_symlink() { pad.is_dir() } else { soort.is_dir() });
            Item { pad, map }
        })
        .collect();
    items.sort_by_cached_key(|i| (!i.map, naam(&i.pad).to_lowercase()));
    items
}

impl Tab {
    pub(super) fn ververs(&mut self, cx: &mut Context<Jera>) {
        let root = self.root.clone();
        let mappen: Vec<PathBuf> = self.open.keys().cloned().collect();
        self.leest = Some(cx.spawn(async move |this: WeakEntity<Jera>, cx: &mut AsyncApp| {
            let lees = move || mappen.into_iter().map(|map| (map.is_dir().then(|| lees_map(&map)), map)).collect::<Vec<_>>();
            let gelezen = cx.background_executor().spawn(async move { crash::veilig(lees) }).await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                let Some(tab) = this.tabs.iter_mut().find(|tab| tab.root == root) else { return };
                for (items, map) in gelezen {
                    match items {
                        Some(items) => _ = tab.open.entry(map).and_modify(|oud| *oud = items),
                        None => _ = tab.open.remove(&map),
                    }
                }
                cx.notify();
            });
        }));
    }
}

fn kort_pad(map: &Path) -> String {
    let ouder = map.parent().unwrap_or(map);
    let thuis = crate::thuis();
    match ouder.strip_prefix(&thuis) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => ouder.display().to_string(),
    }
}

impl Jera {
    pub(super) fn klik_boom(&mut self, pad: &Path, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        if !pad.is_dir() {
            let p = pad.to_path_buf();
            cx.defer(move |cx| crate::documenten::open_pad(&p, cx));
            tab.bestand = Some(pad.to_path_buf());
        } else if tab.open.contains_key(pad) {
            tab.open.retain(|map, _| !map.starts_with(pad));
        } else {
            tab.open.insert(pad.to_path_buf(), Vec::new());
            tab.ververs(cx);
        }
        cx.notify();
    }

    pub(super) fn open_menu(&mut self, pad: PathBuf, plek: Point<Pixels>, cx: &mut Context<Self>) {
        let plakbaar = cx
            .read_from_clipboard()
            .and_then(|item| {
                item.entries().iter().find_map(|entry| match entry {
                    ClipboardEntry::ExternalPaths(paden) => Some(paden.paths().to_vec()),
                    _ => None,
                })
            })
            .unwrap_or_default();
        self.bovenop.menu = Some(Menu { pad, plek, plakbaar, sub: None });
        cx.notify();
    }

    pub(super) fn kies(&mut self, keuze: Keuze, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Menu { pad, plakbaar, .. }) = self.bovenop.menu.take() else { return };
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let map = if pad.is_dir() { pad.clone() } else { pad.parent().map(Path::to_path_buf).unwrap_or_default() };
        match keuze {
            Keuze::Nieuw(ext) => {
                tab.open.entry(map.clone()).or_default();
                tab.ververs(cx);
                self.start_naam(Doel::Nieuw { map, ext }, ext.unwrap_or(""), 0..0, window, cx);
            }
            Keuze::Hernoem => {
                let naam = naam(&pad);
                let stam = match naam.rfind('.') {
                    Some(i) if i > 0 => i,
                    _ => naam.len(),
                };
                self.start_naam(Doel::Hernoem(pad), &naam, 0..stam, window, cx);
            }
            Keuze::Kopieer => cx.background_executor().spawn(async move { crash::veilig(|| bewerk::kopieer(&pad)) }).detach(),
            Keuze::Pad { vanaf_root } => {
                let tekst = match vanaf_root {
                    true => bewerk::vanaf(&pad, &tab.root),
                    false => pad.display().to_string(),
                };
                cx.write_to_clipboard(ClipboardItem::new_string(tekst));
            }
            Keuze::Plak => self.plak_in(plakbaar, map, false, cx),
            Keuze::InApp => cx.open_with_system(&pad),
            Keuze::Prullenmand => {
                if tab.bestand.as_ref().is_some_and(|b| b.starts_with(&pad)) {
                    tab.bestand = None;
                }
                let root = tab.root.clone();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().spawn(async move { crash::veilig(|| bewerk::prullenmand(&pad)) }).await;
                    let _ = this.update(cx, |this, cx| {
                        if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.root == root) {
                            tab.ververs(cx);
                        }
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    pub(super) fn plak_in(&mut self, bronnen: Vec<PathBuf>, map: PathBuf, pad_kopieren: bool, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        for m in map.ancestors().take_while(|m| m.starts_with(&tab.root)) {
            tab.open.entry(m.to_path_buf()).or_default();
        }
        tab.ververs(cx);
        tab.plakken.push(map.clone());
        let root = tab.root.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let m = map.clone();
            let nieuw = cx.background_executor().spawn(async move { crash::veilig(|| bewerk::plak(&bronnen, &m)).unwrap_or_default() }).await;
            let _ = this.update(cx, |this, cx| {
                if pad_kopieren && !nieuw.is_empty() {
                    let paden: Vec<String> = nieuw.iter().map(|p| bewerk::vanaf(p, &root)).collect();
                    cx.write_to_clipboard(ClipboardItem::new_string(paden.join(" ")));
                    this.kaartje.paden = paden;
                    this.start_kaartje_weg(cx);
                    cx.notify();
                }
                if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.root == root) {
                    if let Some(i) = tab.plakken.iter().position(|p| *p == map) {
                        tab.plakken.remove(i);
                    }
                    if pad_kopieren && !nieuw.is_empty() {
                        tab.bestand = nieuw.first().cloned();
                    }
                    tab.ververs(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn zet_neer(&mut self, bron: &Path, doel: &Path, map: PathBuf, cx: &mut Context<Self>) {
        if bron == doel {
            return self.klik_boom(bron, cx);
        }
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let Some(nieuw) = bewerk::verplaats(bron, &map) else { return };
        if let Some(rest) = tab.bestand.as_ref().and_then(|b| b.strip_prefix(bron).ok()) {
            tab.bestand = Some(nieuw.join(rest));
        }
        tab.open.entry(map).or_default();
        tab.ververs(cx);
        cx.notify();
    }

    pub(super) fn zet_sub(&mut self, sub: Option<Sub>, cx: &mut Context<Self>) {
        if let Some(menu) = self.bovenop.menu.as_mut().filter(|m| m.sub != sub) {
            menu.sub = sub;
            cx.notify();
        }
    }

    pub(super) fn menu_vak(&self, menu: &Menu, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.toetsen.begin(Lijst::Menu, None, window, cx);
        self.toetsen.begin(Lijst::Sub, None, window, cx);
        let hoofdmap = self.tabs.get(self.actief).is_some_and(|tab| tab.root == menu.pad);
        let in_app = crate::documenten::kan(&menu.pad) && !crate::documenten::bewerkt(&menu.pad);
        let zonder_sub = |regel: Stateful<Div>| {
            regel.on_hover(cx.listener(|this, hover: &bool, _, cx| {
                if *hover {
                    this.zet_sub(None, cx);
                }
            }))
        };
        let actie = |keuze: Keuze, icoon: &'static [u8], label: &'static str, kan: bool| {
            let regel = menu_regel(label, actie_icoon(icoon, th), label, None);
            zonder_sub(match kan {
                true => kiesbaar(self.toetsen.regel(Lijst::Menu, label, label, regel, window, cx), keuze, th, cx),
                false => regel.text_color(rgb(th.mute)),
            })
        };
        let met_lijst = |id: &'static str, icoon: &'static [u8], label: &'static str, sub: Sub| {
            let regel = menu_regel(id, actie_icoon(icoon, th), label, Some(pijl(PIJL_DICHT, th).into_any_element()));
            self.toetsen
                .regel(Lijst::Menu, id, label, regel, window, cx)
                .aria_expanded(menu.sub == Some(sub))
                .when(menu.sub == Some(sub), |d| d.bg(rgb(th.sel)))
                .on_hover(cx.listener(move |this, hover: &bool, _, cx| {
                    if *hover {
                        this.zet_sub(Some(sub), cx);
                    }
                }))
                .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| match e {
                    ClickEvent::Keyboard(_) => this.open_sub(sub, window, cx),
                    _ => this.zet_sub(Some(sub), cx),
                }))
        };
        let hoofd = menu_lijst(Lijst::Menu, "menu-hoofd", naam(&menu.pad), th, cx)
            .when(in_app, |d| {
                let woord = t("in app openen", "open in app");
                let regel = menu_regel("in-app", bestandsicoon::bestand(&menu.pad, th), woord, None);
                let regel = self.toetsen.regel(Lijst::Menu, "in-app", woord, regel, window, cx);
                d.child(zonder_sub(kiesbaar(regel, Keuze::InApp, th, cx))).child(scheiding(th))
            })
            .child(met_lijst("nieuw", NIEUW, t("nieuw", "new"), Sub::Nieuw))
            .child(scheiding(th))
            .child(actie(Keuze::Kopieer, KOPIEER, t("kopiëren", "copy"), true))
            .child(actie(Keuze::Plak, PLAK, t("plakken", "paste"), !menu.plakbaar.is_empty()))
            .child(met_lijst("pad", KOPIEER, t("pad kopiëren", "copy path"), Sub::Pad))
            .when(!hoofdmap, |d| {
                d.child(scheiding(th))
                    .child(actie(Keuze::Hernoem, HERNOEM, t("naam wijzigen", "rename"), true))
                    .child(actie(Keuze::Prullenmand, PRULLENMAND, t("naar prullenmand", "move to trash"), true))
            });
        let sub = menu.sub.map(|sub| {
            let lijst = match sub {
                Sub::Nieuw => self.nieuw_menu(th, window, cx),
                Sub::Pad => self.pad_menu(&menu.pad, th, window, cx),
            };
            lijst.ml(px(-thema::LIJN)).mt(px(sub_boven(sub, in_app)))
        });
        deferred(
            anchored().position(menu.plek).snap_to_window_with_margin(px(8.0)).child(
                div()
                    .id("menu")
                    .flex()
                    .items_start()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.bovenop.menu = None;
                        cx.notify();
                    }))
                    .child(hoofd)
                    .children(sub)
                    .focus_trap("menu-focus", &self.toetsen.vak),
            ),
        )
        .with_priority(1)
    }

    fn nieuw_menu(&self, th: &Thema, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let soort = |id: &'static str, icoon: AnyElement, label: &'static str, ext: Option<&'static str>| {
            let rechts = ext.filter(|e| !e.is_empty()).map(|e| div().text_color(rgb(th.mute)).child(e).into_any_element());
            let regel = self.toetsen.regel(Lijst::Sub, id, label, menu_regel(id, icoon, label, rechts), window, cx);
            kiesbaar(regel, Keuze::Nieuw(ext), th, cx)
        };
        menu_lijst(Lijst::Sub, "menu-nieuw", t("nieuw", "new").into(), th, cx)
            .child(soort("soort-map", bestandsicoon::map(false, th), t("map", "folder"), None))
            .child(scheiding(th))
            .children(SOORTEN.iter().map(|(label, ext)| {
                let icoon = bestandsicoon::bestand(Path::new(&format!("naam{ext}")), th);
                let woord = match *label {
                    "bestand" => t("bestand", "file"),
                    "tekst" => t("tekst", "text"),
                    _ => label,
                };
                soort(label, icoon, woord, Some(*ext))
            }))
    }

    fn pad_menu(&self, pad: &Path, th: &Thema, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let root = self.tabs.get(self.actief).map(|tab| tab.root.clone()).unwrap_or_default();
        let regel = |id: &'static str, label: &'static str, vanaf_root: bool, tekst: String| {
            let waarde = div().max_w(px(240.0)).overflow_hidden().whitespace_nowrap().text_ellipsis_start().text_color(rgb(th.mute)).child(tekst);
            let regel = menu_regel(id, actie_icoon(KOPIEER, th), label, Some(waarde.into_any_element()));
            let regel = self.toetsen.regel(Lijst::Sub, id, label, regel, window, cx).gap(px(16.0));
            kiesbaar(regel, Keuze::Pad { vanaf_root }, th, cx)
        };
        menu_lijst(Lijst::Sub, "menu-pad", t("pad kopiëren", "copy path").into(), th, cx)
            .child(regel("pad-root", t("vanaf projectmap", "from project root"), true, bewerk::vanaf(pad, &root)))
            .child(regel("pad-volledig", t("volledig pad", "full path"), false, pad.display().to_string()))
    }

    pub(super) fn boom(&self, tab: &Tab, window: &Window, cx: &mut Context<Self>) -> Div {
        let gekozen = tab.bestand.clone().filter(|b| b.parent().is_some_and(|map| tab.open.contains_key(map)));
        self.toetsen.begin(Lijst::Boom, gekozen.map(Rij::Boom), window, cx);
        let mut regels = vec![BoomRegel::Item(Item { pad: tab.root.clone(), map: true }, 0)];
        self.boom_regels(tab, &tab.root, 1, &mut regels);
        for (index, regel) in regels.iter().enumerate() {
            match regel {
                BoomRegel::Item(item, _) => {
                    self.toetsen.erbij(Lijst::Boom, Rij::Boom(item.pad.clone()));
                    if self.hernoemt(&item.pad).is_some() {
                        self.toetsen.boom_rol.scroll_to_item(index, ScrollStrategy::Nearest);
                    }
                }
                BoomRegel::Nieuw(..) => self.toetsen.boom_rol.scroll_to_item(index, ScrollStrategy::Nearest),
            }
        }
        self.toetsen.toon_in_boom(&regels);
        let halte = self.toetsen.halte(Lijst::Boom);
        let buiten_beeld = halte.clone().map(|rij| self.toetsen.buiten_beeld(Lijst::Boom, &rij, cx).on_click(cx.listener(move |this, _, _, cx| {
            if let Rij::Boom(pad) = &rij {
                this.klik_boom(pad, cx);
            }
        })));
        let lijst = uniform_list(
            "boom-lijst",
            regels.len(),
            cx.processor(move |this, zichtbaar: std::ops::Range<usize>, window, cx| {
                let Some(tab) = this.tabs.get(this.actief) else { return Vec::new() };
                let regels = &regels[zichtbaar];
                this.toetsen.zet_halte(Lijst::Boom, halte.as_ref(), regels.iter().filter_map(BoomRegel::rij));
                regels
                    .iter()
                    .map(|regel| match regel {
                        BoomRegel::Item(item, diepte) => this.boom_rij(tab, item, *diepte, window, cx),
                        BoomRegel::Nieuw(ext, diepte) => this.nieuw_rij(*ext, *diepte, window, cx),
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.toetsen.boom_rol)
        .size_full();
        div().size_full().children(buiten_beeld).child(lijst)
    }

    fn hernoemt(&self, pad: &Path) -> Option<&NaamVeld> {
        self.naam_veld.as_ref().filter(|veld| matches!(&veld.doel, Doel::Hernoem(p) if p == pad))
    }

    fn boom_regels(&self, tab: &Tab, map: &Path, diepte: usize, regels: &mut Vec<BoomRegel>) {
        let Some(items) = tab.open.get(map) else { return };
        if let Some(Doel::Nieuw { map: hierin, ext }) = self.naam_veld.as_ref().map(|veld| &veld.doel) {
            if hierin == map {
                regels.push(BoomRegel::Nieuw(*ext, diepte));
            }
        }
        for item in items {
            regels.push(BoomRegel::Item(item.clone(), diepte));
            if item.map {
                self.boom_regels(tab, &item.pad, diepte + 1, regels);
            }
        }
    }

    fn nieuw_rij(&self, ext: Option<&'static str>, diepte: usize, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let th = thema::thema(window);
        let icoon = match ext {
            None => bestandsicoon::map(false, th),
            Some(ext) => bestandsicoon::bestand(Path::new(&format!("naam{ext}")), th),
        };
        div()
            .flex()
            .items_center()
            .w_full()
            .gap(px(GAP_KLEIN))
            .h(px(thema::H_RIJ))
            .pl(px(thema::PAD + thema::INSPRING * diepte as f32 + thema::ICOON + GAP_KLEIN))
            .pr(px(thema::PAD))
            .child(icoon)
            .children(self.naam_veld.as_ref().map(|veld| self.naam_invoer(veld, th, cx)))
            .into_any_element()
    }

    fn boom_rij(
        &self,
        tab: &Tab,
        item: &Item,
        diepte: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let th = thema::thema(window);
        let open = item.map && tab.open.contains_key(&item.pad);
        let gekozen = match &self.bovenop.menu {
            Some(menu) => menu.pad == item.pad,
            None => tab.bestand.as_ref() == Some(&item.pad),
        };
        let pad = item.pad.clone();
        let mut naam = naam(&pad);
        if item.map {
            naam.push('/');
        }
        let pijl = match (item.map, open) {
            (false, _) => div().flex_none().size(px(thema::ICOON)).into_any_element(),
            (true, false) => pijl(PIJL_DICHT, th).into_any_element(),
            (true, true) => pijl(PIJL_OPEN, th).into_any_element(),
        };
        let icoon = match item.map {
            true => bestandsicoon::map(open, th),
            false => bestandsicoon::bestand(&pad, th),
        };
        let plek = Rij::Boom(pad.clone());
        let halte = self.toetsen.is_halte(Lijst::Boom, &plek);
        let rij = div()
            .id(SharedString::from(format!("boom-{}", pad.display())))
            .role(Role::TreeItem)
            .aria_label(naam.clone())
            .aria_level(diepte + 1)
            .aria_selected(gekozen)
            .when(item.map, |d| d.aria_expanded(open))
            .flex()
            .items_center()
            .w_full()
            .gap(px(GAP_KLEIN))
            .h(px(thema::H_RIJ))
            .pl(px(thema::PAD - thema::STREEP + thema::INSPRING * diepte as f32))
            .when(!item.map, |d| d.pr(px(thema::PAD)))
            .border_l(px(thema::STREEP))
            .border_color(transparent_black())
            .hover(|d| d.bg(rgb(th.sel)))
            .when(gekozen, |d| {
                d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent))
            })
            .child(pijl)
            .child(icoon)
            .child(self.boom_naam(&pad, naam.clone(), diepte, th, cx))
            .when(tab.plakken.contains(&pad), |d| {
                d.child(
                    svg()
                        .data(BOOG)
                        .flex_none()
                        .size(px(thema::ICOON))
                        .text_color(rgb(th.ok))
                        .with_transformation(volgen::draai()),
                )
            })
            .when(item.map, |d| d.child(boom_plus(&pad, &naam, th, cx).when(halte, |d| d.bereikbaar(th))))
            .map(|d| boom_slepen(d, item, diepte, th, cx))
            .on_mouse_down(MouseButton::Right, {
                let pad = pad.clone();
                cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_menu(pad.clone(), e.position, cx))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.klik_boom(&pad, cx)));
        self.toetsen.maak(Lijst::Boom, &plek, rij, window, th, cx).into_any_element()
    }

    fn boom_naam(&self, pad: &Path, naam: String, diepte: usize, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        if let Some(veld) = self.hernoemt(pad) {
            return self.naam_invoer(veld, th, cx);
        }
        if diepte > 0 {
            return div().flex_1().min_w_0().truncate().child(naam).into_any_element();
        }
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .gap(px(GAP_KLEIN))
            .child(div().flex_none().child(naam))
            .child(div().min_w_0().truncate().text_color(rgb(th.mute)).child(kort_pad(pad)))
            .into_any_element()
    }
}

fn boom_plus(map: &Path, naam: &str, th: &Thema, cx: &mut Context<Jera>) -> Stateful<Div> {
    let id = SharedString::from(format!("boom-plus-{}", map.display()));
    let map = map.to_path_buf();
    tekenknop(th, id, "+", format!("{} {naam}", t("nieuwe sessie in", "new session in"))).on_click(cx.listener(move |this, _, window, cx| {
        cx.stop_propagation();
        this.start(map.clone(), window, cx);
    }))
}

fn boom_slepen(rij: Stateful<Div>, item: &Item, diepte: usize, th: &Thema, cx: &mut Context<Jera>) -> Stateful<Div> {
    let pad = item.pad.clone();
    let map = match item.map {
        true => pad.clone(),
        false => pad.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let plak_map = map.clone();
    let (sel, accent) = (th.sel, th.accent);
    rij.when(diepte > 0, |d| {
        d.on_drag(Gesleept(pad.clone()), |gesleept, _, _, cx| cx.new(|_| gesleept.clone()))
            .external_drag_payload::<Gesleept>(|gesleept, _, _| {
                Some(ExternalDragPayload::Files(FileDragPaths::new([(gesleept.0.clone(), gesleept.0.is_dir())])))
            })
    })
    .drag_over::<Gesleept>(move |d, _, _, _| d.bg(rgb(sel)).border_color(rgb(accent)))
    .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(rgb(sel)).border_color(rgb(accent)))
    .on_drop::<Gesleept>(cx.listener(move |this, gesleept: &Gesleept, _, cx| this.zet_neer(&gesleept.0, &pad, map.clone(), cx)))
    .on_drop::<ExternalPaths>(cx.listener(move |this, paden: &ExternalPaths, _, cx| {
        this.plak_in(paden.paths().to_vec(), plak_map.clone(), true, cx)
    }))
}

fn menu_lijst(lijst: Lijst, id: &'static str, naam: String, th: &Thema, cx: &Context<Jera>) -> Stateful<Div> {
    menuvak(th)
        .min_w(px(180.0))
        .id(id)
        .role(Role::Menu)
        .aria_label(naam)
        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| this.lijst_toets(lijst, e, window, cx)))
}

fn menu_regel(id: &'static str, icoon: AnyElement, label: &'static str, rechts: Option<AnyElement>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(thema::GAP))
        .h(px(thema::H_RIJ))
        .px(px(thema::PAD))
        .child(icoon)
        .child(div().flex_1().child(label))
        .children(rechts)
}

fn kiesbaar(regel: Stateful<Div>, keuze: Keuze, th: &Thema, cx: &Context<Jera>) -> Stateful<Div> {
    regel.hover(|d| d.bg(rgb(th.sel))).on_click(cx.listener(move |this, _, window, cx| this.kies(keuze, window, cx)))
}

#[cfg(test)]
mod tests {
    use super::{Sub, sub_boven};

    #[test]
    fn submenu_staat_naast_zijn_regel() {
        assert_eq!(sub_boven(Sub::Nieuw, false), 0.0);
        assert_eq!(sub_boven(Sub::Nieuw, true), 35.0);
        assert_eq!(sub_boven(Sub::Pad, false), 87.0);
        assert_eq!(sub_boven(Sub::Pad, true), 122.0);
    }
}
