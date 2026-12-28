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
    let nieuw = if in_app { t::H_RIJ + H_SCHEIDING } else { 0.0 };
    match sub {
        Sub::Nieuw => nieuw,
        Sub::Pad => nieuw + t::H_RIJ * 3.0 + H_SCHEIDING,
    }
}

#[derive(Clone)]
pub(super) struct Gesleept(pub(super) PathBuf);

impl Render for Gesleept {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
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

pub(super) fn lees_map(map: &Path) -> Vec<Item> {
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
            tab.open.insert(pad.to_path_buf(), lees_map(pad));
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
        self.menu = Some(Menu { pad, plek, plakbaar, sub: None });
        cx.notify();
    }

    pub(super) fn kies(&mut self, keuze: Keuze, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Menu { pad, plakbaar, .. }) = self.menu.take() else { return };
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let map = if pad.is_dir() { pad.clone() } else { pad.parent().map(Path::to_path_buf).unwrap_or_default() };
        match keuze {
            Keuze::Nieuw(ext) => {
                tab.open.entry(map.clone()).or_insert_with(|| lees_map(&map));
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
                            tab.ververs();
                        }
                        cx.notify();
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
            tab.open.entry(m.to_path_buf()).or_insert_with(|| lees_map(m));
        }
        tab.plakken.push(map.clone());
        let root = tab.root.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let m = map.clone();
            let nieuw = cx.background_executor().spawn(async move { crash::veilig(|| bewerk::plak(&bronnen, &m)).unwrap_or_default() }).await;
            let _ = this.update(cx, |this, cx| {
                if pad_kopieren && !nieuw.is_empty() {
                    let paden: Vec<String> = nieuw.iter().map(|p| bewerk::vanaf(p, &root)).collect();
                    cx.write_to_clipboard(ClipboardItem::new_string(paden.join(" ")));
                    this.gekopieerd = paden;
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
                    tab.ververs();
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
        tab.open.entry(map.clone()).or_insert_with(|| lees_map(&map));
        tab.ververs();
        cx.notify();
    }

    pub(super) fn zet_sub(&mut self, sub: Option<Sub>, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.as_mut().filter(|m| m.sub != sub) {
            menu.sub = sub;
            cx.notify();
        }
    }

    pub(super) fn menu_vak(&self, menu: &Menu, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.toetsen.begin(Lijst::Menu, None, window, cx);
        self.toetsen.begin(Lijst::Sub, None, window, cx);
        let hoofdmap = self.tabs.get(self.actief).is_some_and(|tab| tab.root == menu.pad);
        let in_app = crate::documenten::kan(&menu.pad) && !crate::documenten::bewerkt(&menu.pad);
        let regel = |id: &'static str, icoon: AnyElement, label: &'static str, rechts: Option<AnyElement>| {
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_RIJ))
                .px(px(t::PAD))
                .child(icoon)
                .child(div().flex_1().child(label))
                .children(rechts)
        };
        let actie = |keuze: Keuze, icoon: &'static [u8], label: &'static str, kan: bool| {
            let regel = regel(label, actie_icoon(icoon, th), label, None);
            let regel = if kan { self.toetsen.regel(Lijst::Menu, label, label, regel, window, cx) } else { regel };
            regel
                .on_hover(cx.listener(|this, hover: &bool, _, cx| {
                    if *hover {
                        this.zet_sub(None, cx);
                    }
                }))
                .when(kan, |d| {
                    d.hover(|d| d.bg(rgb(th.sel)))
                        .on_click(cx.listener(move |this, _, window, cx| this.kies(keuze, window, cx)))
                })
                .when(!kan, |d| d.text_color(rgb(th.mute)))
        };
        let met_lijst = |id: &'static str, icoon: &'static [u8], label: &'static str, sub: Sub| {
            let regel = regel(id, actie_icoon(icoon, th), label, Some(pijl(PIJL_DICHT, th).into_any_element()));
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
        let scheiding = || scheiding(th);
        let vak = |lijst: Lijst, id: &'static str, naam: String| {
            menuvak(th)
                .min_w(px(180.0))
                .id(id)
                .role(Role::Menu)
                .aria_label(naam)
                .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| this.lijst_toets(lijst, e, window, cx)))
        };
        let root = self.tabs.get(self.actief).map(|tab| tab.root.clone()).unwrap_or_default();
        let paden = (menu.sub == Some(Sub::Pad)).then(|| {
            let waarde = |tekst: String| {
                div().max_w(px(240.0)).overflow_hidden().whitespace_nowrap().text_ellipsis_start().text_color(rgb(th.mute)).child(tekst).into_any_element()
            };
            let pad = |id: &'static str, label: &'static str, vanaf_root: bool, tekst: String| {
                let regel = regel(id, actie_icoon(KOPIEER, th), label, Some(waarde(tekst)));
                self.toetsen
                    .regel(Lijst::Sub, id, label, regel, window, cx)
                    .gap(px(16.0))
                    .hover(|d| d.bg(rgb(th.sel)))
                    .on_click(cx.listener(move |this, _, window, cx| this.kies(Keuze::Pad { vanaf_root }, window, cx)))
            };
            vak(Lijst::Sub, "menu-pad", t("pad kopiëren", "copy path").into())
                .ml(px(-t::LIJN))
                .mt(px(sub_boven(Sub::Pad, in_app)))
                .child(pad("pad-root", t("vanaf projectmap", "from project root"), true, bewerk::vanaf(&menu.pad, &root)))
                .child(pad("pad-volledig", t("volledig pad", "full path"), false, menu.pad.display().to_string()))
        });
        let soorten = (menu.sub == Some(Sub::Nieuw)).then(|| {
            let soort = |id: &'static str, icoon: AnyElement, label: &'static str, ext: Option<&'static str>| {
                let rechts = ext.filter(|e| !e.is_empty()).map(|e| div().text_color(rgb(th.mute)).child(e).into_any_element());
                self.toetsen
                    .regel(Lijst::Sub, id, label, regel(id, icoon, label, rechts), window, cx)
                    .hover(|d| d.bg(rgb(th.sel)))
                    .on_click(cx.listener(move |this, _, window, cx| this.kies(Keuze::Nieuw(ext), window, cx)))
            };
            vak(Lijst::Sub, "menu-nieuw", t("nieuw", "new").into())
                .ml(px(-t::LIJN))
                .mt(px(sub_boven(Sub::Nieuw, in_app)))
                .child(soort("soort-map", bestandsicoon::map(false, th), t("map", "folder"), None))
                .child(scheiding())
                .children(SOORTEN.iter().map(|(label, ext)| {
                    let icoon = bestandsicoon::bestand(Path::new(&format!("naam{ext}")), th);
                    let woord = match *label {
                        "bestand" => t("bestand", "file"),
                        "tekst" => t("tekst", "text"),
                        _ => label,
                    };
                    soort(label, icoon, woord, Some(*ext))
                }))
        });
        deferred(
            anchored().position(menu.plek).snap_to_window_with_margin(px(8.0)).child(
                div()
                    .id("menu")
                    .flex()
                    .items_start()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }))
                    .child(
                        vak(Lijst::Menu, "menu-hoofd", naam(&menu.pad))
                            .when(in_app, |d| {
                                let icoon = bestandsicoon::bestand(&menu.pad, th);
                                let woord = t("in app openen", "open in app");
                                d.child(
                                    self.toetsen
                                        .regel(Lijst::Menu, "in-app", woord, regel("in-app", icoon, woord, None), window, cx)
                                        .on_hover(cx.listener(|this, hover: &bool, _, cx| {
                                            if *hover {
                                                this.zet_sub(None, cx);
                                            }
                                        }))
                                        .hover(|d| d.bg(rgb(th.sel)))
                                        .on_click(cx.listener(|this, _, window, cx| this.kies(Keuze::InApp, window, cx))),
                                )
                                .child(scheiding())
                            })
                            .child(met_lijst("nieuw", NIEUW, t("nieuw", "new"), Sub::Nieuw))
                            .child(scheiding())
                            .child(actie(Keuze::Kopieer, KOPIEER, t("kopiëren", "copy"), true))
                            .child(actie(Keuze::Plak, PLAK, t("plakken", "paste"), !menu.plakbaar.is_empty()))
                            .child(met_lijst("pad", KOPIEER, t("pad kopiëren", "copy path"), Sub::Pad))
                            .when(!hoofdmap, |d| {
                                d.child(scheiding())
                                    .child(actie(Keuze::Hernoem, HERNOEM, t("naam wijzigen", "rename"), true))
                                    .child(actie(Keuze::Prullenmand, PRULLENMAND, t("naar prullenmand", "move to trash"), true))
                            }),
                    )
                    .children(soorten)
                    .children(paden)
                    .focus_trap("menu-focus", &self.toetsen.vak),
            ),
        )
        .with_priority(1)
    }

    pub(super) fn boom(&self, tab: &Tab, window: &Window, cx: &mut Context<Self>) -> UniformList {
        let gekozen = tab.bestand.clone().filter(|b| b.parent().is_some_and(|map| tab.open.contains_key(map)));
        self.toetsen.begin(Lijst::Boom, gekozen.map(Rij::Boom), window, cx);
        let mut regels = vec![BoomRegel::Item(Item { pad: tab.root.clone(), map: true }, 0)];
        self.boom_regels(tab, &tab.root, 1, &mut regels);
        for (index, regel) in regels.iter().enumerate() {
            match regel {
                BoomRegel::Item(item, _) => self.toetsen.erbij(Lijst::Boom, Rij::Boom(item.pad.clone())),
                BoomRegel::Nieuw(..) => self.toetsen.boom_rol.scroll_to_item(index, ScrollStrategy::Nearest),
            }
        }
        self.toetsen.toon_in_boom(&regels);
        let halte = self.toetsen.halte(Lijst::Boom);
        uniform_list(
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
        .size_full()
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
        let th = t::thema(window);
        let icoon = match ext {
            None => bestandsicoon::map(false, th),
            Some(ext) => bestandsicoon::bestand(Path::new(&format!("naam{ext}")), th),
        };
        div()
            .flex()
            .items_center()
            .w_full()
            .gap(px(GAP_KLEIN))
            .h(px(t::H_RIJ))
            .pl(px(t::PAD + t::INSPRING * diepte as f32 + t::ICOON + GAP_KLEIN))
            .pr(px(t::PAD))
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
        let th = t::thema(window);
        let open = item.map && tab.open.contains_key(&item.pad);
        let gekozen = match &self.menu {
            Some(menu) => menu.pad == item.pad,
            None => tab.bestand.as_ref() == Some(&item.pad),
        };
        let pad = item.pad.clone();
        let map = match item.map {
            true => pad.clone(),
            false => pad.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        let (sel, accent) = (th.sel, th.accent);
        let mut naam = naam(&item.pad);
        if item.map {
            naam.push('/');
        }
        let label = naam.clone();
        let pijl = match (item.map, open) {
            (false, _) => div().flex_none().size(px(t::ICOON)).into_any_element(),
            (true, false) => pijl(PIJL_DICHT, th).into_any_element(),
            (true, true) => pijl(PIJL_OPEN, th).into_any_element(),
        };
        let icoon = match item.map {
            true => bestandsicoon::map(open, th),
            false => bestandsicoon::bestand(&item.pad, th),
        };
        let waar = (diepte == 0).then(|| kort_pad(&item.pad));
        let hernoem = self.naam_veld.as_ref().filter(|v| matches!(&v.doel, Doel::Hernoem(p) if *p == item.pad));
        let tekst = match (hernoem, waar) {
            (Some(veld), _) => self.naam_invoer(veld, th, cx),
            (None, None) => div().flex_1().min_w_0().truncate().child(naam).into_any_element(),
            (None, Some(waar)) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .gap(px(GAP_KLEIN))
                .child(div().flex_none().child(naam))
                .child(div().min_w_0().truncate().text_color(rgb(th.mute)).child(waar))
                .into_any_element(),
        };
        let plek = Rij::Boom(item.pad.clone());
        let halte = self.toetsen.is_halte(Lijst::Boom, &plek);
        let rij = div()
            .id(SharedString::from(format!("boom-{}", item.pad.display())))
            .role(Role::TreeItem)
            .aria_label(label.clone())
            .aria_level(diepte + 1)
            .aria_selected(gekozen)
            .when(item.map, |d| d.aria_expanded(open))
            .flex()
            .items_center()
            .w_full()
            .gap(px(GAP_KLEIN))
            .h(px(t::H_RIJ))
            .pl(px(t::PAD - t::STREEP + t::INSPRING * diepte as f32))
            .when(!item.map, |d| d.pr(px(t::PAD)))
            .border_l(px(t::STREEP))
            .border_color(transparent_black())
            .hover(|d| d.bg(rgb(th.sel)))
            .when(gekozen, |d| {
                d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent))
            })
            .child(pijl)
            .child(icoon)
            .child(tekst)
            .when(tab.plakken.contains(&item.pad), |d| {
                d.child(
                    svg()
                        .data(BOOG)
                        .flex_none()
                        .size(px(t::ICOON))
                        .text_color(rgb(th.ok))
                        .with_transformation(volgen::draai()),
                )
            })
            .when(item.map, |d| {
                let map = pad.clone();
                d.child(
                    tekenknop(
                        th,
                        SharedString::from(format!("boom-plus-{}", pad.display())),
                        "+",
                        format!("{} {label}", t("nieuwe sessie in", "new session in")),
                    )
                        .when(halte, |d| d.bereikbaar(th))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.start(map.clone(), window, cx);
                        })),
                )
            })
            .on_mouse_down(MouseButton::Right, {
                let pad = pad.clone();
                cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_menu(pad.clone(), e.position, cx))
            })
            .when(diepte > 0, |d| {
                d.on_drag(Gesleept(pad.clone()), |gesleept, _, _, cx| cx.new(|_| gesleept.clone()))
                    .external_drag_payload::<Gesleept>(|gesleept, _, _| {
                        Some(ExternalDragPayload::Files(FileDragPaths::new([(gesleept.0.clone(), gesleept.0.is_dir())])))
                    })
            })
            .drag_over::<Gesleept>(move |d, _, _, _| d.bg(rgb(sel)).border_color(rgb(accent)))
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(rgb(sel)).border_color(rgb(accent)))
            .on_drop::<Gesleept>({
                let (pad, map) = (pad.clone(), map.clone());
                cx.listener(move |this, gesleept: &Gesleept, _, cx| this.zet_neer(&gesleept.0, &pad, map.clone(), cx))
            })
            .on_drop::<ExternalPaths>({
                let map = map.clone();
                cx.listener(move |this, paden: &ExternalPaths, _, cx| this.plak_in(paden.paths().to_vec(), map.clone(), true, cx))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.klik_boom(&pad, cx)));
        self.toetsen.maak(Lijst::Boom, &plek, rij, window, th, cx).into_any_element()
    }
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
