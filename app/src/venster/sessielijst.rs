//! De sessies van een tab in de linkerkolom, met hun agents, het menu van een sessie en het blok oud.

use super::naar_laptop::{LAPTOP, WERELDBOL};
use super::naast::NAAST;
use super::*;
use crate::taal;

/// Een sessie die ik in de lijst versleep.
#[derive(Clone)]
pub(super) struct GesleepteSessie {
    pub(super) id: usize,
    map: PathBuf,
    titel: String,
}

impl Render for GesleepteSessie {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        sleepvak(t::thema(window)).max_w(px(t::B_KOLOM)).child(div().min_w_0().truncate().child(self.titel.clone()))
    }
}

/// Zet wat op plek `van` staat direct voor wat op plek `doel` staat, of met `onder` er direct na.
fn verplaats<T>(lijst: &mut Vec<T>, van: usize, doel: usize, onder: bool) {
    let item = lijst.remove(van);
    lijst.insert(doel - usize::from(doel > van) + usize::from(onder && doel != van), item);
}

/// De agents onder een sessieregel. Een klik op een agent kiest de sessie, die op plek `plek` van de tab staat.
pub(super) fn agent_rijen(sessie: &Sessie, plek: usize, th: &Thema, cx: &mut Context<Jera>) -> Vec<AnyElement> {
    let id = sessie.id;
    let inspring = px(t::PAD + t::ICOON + t::GAP);
    sessie
        .agents
        .iter()
        .enumerate()
        .map(|(index, agent)| {
            let mut tip: Vec<SharedString> = vec![agent.opdracht.clone().into()];
            tip.extend(agent.bezig_met.clone().filter(|_| agent.stand == agents::Stand::Bezig).map(Into::into));
            div()
                .id(SharedString::from(format!("agent-{id}-{index}")))
                .flex()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_RIJ))
                .pl(inspring)
                .pr(px(t::PAD))
                .hover(|d| d.bg(rgb(th.sel)))
                .child(agent_icoon(agent.stand, SharedString::from(format!("draai-{id}-{index}")), th))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when_some(agent.kleur, |d, kleur| d.text_color(rgb(th.team[kleur])))
                        .child(agent.tekst.clone()),
                )
                .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into())
                .on_click(cx.listener(move |this, _, window, cx| this.kies_sessie(plek, window, cx)))
                .into_any_element()
        })
        .collect()
}

/// Het statusicoon van een agent: bezig, klaar of gestopt.
/// Dezelfde vormen als bij een sessie: het boogje, het vinkje en het streepje.
pub(super) fn agent_icoon(stand: agents::Stand, id: SharedString, th: &Thema) -> AnyElement {
    let status = match stand {
        agents::Stand::Bezig => Status::Bezig,
        agents::Stand::Klaar => Status::NetKlaar,
        agents::Stand::Gestopt => Status::Idle,
    };
    icoon(status, id, th)
}

/// De naam van een groep: de map ten opzichte van de hoofdmap, of de naam van de hoofdmap.
pub(super) fn map_label(map: &Path, root: &Path) -> String {
    match map.strip_prefix(root) {
        Ok(rel) if !rel.as_os_str().is_empty() => format!("{}/", rel.display()),
        _ => format!("{}/", naam(map)),
    }
}

/// Zoveel regels van het blok oud zijn tegelijk te zien, onder de kop.
pub(super) const OUD_ZICHTBAAR: usize = 8;

/// De dag van `tijd`: vandaag, gisteren of bijvoorbeeld 9 nov.
pub(super) fn dag(tijd: std::time::SystemTime) -> String {
    use chrono::Datelike;
    let datum = chrono::DateTime::<chrono::Local>::from(tijd).date_naive();
    let vandaag = chrono::Local::now().date_naive();
    match (vandaag - datum).num_days() {
        0 => t("vandaag", "today").into(),
        1 => t("gisteren", "yesterday").into(),
        _ if datum.year() == vandaag.year() => format!("{} {}", datum.day(), taal::maand(datum.month0() as usize)),
        _ => format!("{} {} {}", datum.day(), taal::maand(datum.month0() as usize), datum.year()),
    }
}

/// De naam die ik gaf, of de titel die Claude Code zet, zonder het tekentje ervoor.
/// Zolang die "Claude Code" is, de naam van de map.
pub(super) fn titel(sessie: &Sessie, cx: &App) -> String {
    if let Some(naam) = &sessie.naam {
        return naam.clone();
    }
    // Door tmux komt de titel van Claude niet mee.
    if let Some(weg) = &sessie.laptop {
        return weg.titel.clone();
    }
    let titel = &sessie.terminal.read(cx).title;
    let soort = sessie.soort.woord();
    match sessie.soort {
        Soort::Claude => {
            let titel = titel.trim_start_matches(|c: char| !c.is_alphanumeric());
            if titel.is_empty() || titel == "Claude Code" { naam(&sessie.map) } else { titel.to_string() }
        }
        Soort::Codex => codex::naam(titel).unwrap_or(soort).to_string(),
        // De titel van een shell is zijn map; die staat al boven de sessies.
        Soort::Terminal => soort.to_string(),
        Soort::Gebo => gebo::naam(titel).unwrap_or(soort).to_string(),
        Soort::Antigravity => antigravity::naam(titel).unwrap_or(soort).to_string(),
    }
}

/// Hoe lang iets loopt: `40 s`, `12 min`, `1 u 12 min`.
pub(super) fn duur(tijd: Duration) -> String {
    let minuten = tijd.as_secs() / 60;
    match minuten {
        0 => format!("{} s", tijd.as_secs()),
        1..60 => format!("{minuten} min"),
        _ => format!("{} {} {} min", minuten / 60, t("u", "h"), minuten % 60),
    }
}

impl Jera {
    /// Leest de oude sessies van de tab met `root` opnieuw, op de achtergrond.
    pub(super) fn laad_oud(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = root.clone();
            let oud = cx.background_executor().spawn(async move { oud::lees(&r) }).await;
            let _ = this.update(cx, |this, cx| {
                // Van Codex, Antigravity en Gebo weet alleen Jera welk gesprek nu draait.
                let open: HashSet<String> =
                    this.tabs.iter().flat_map(|tab| &tab.sessies).filter_map(|s| s.gesprek.clone()).collect();
                if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.root == root) {
                    tab.oud = oud.into_iter().filter(|oud| !open.contains(&oud.id)).collect();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Klapt het blok oud open of dicht. Open leest het de oude sessies opnieuw.
    pub(super) fn wissel_oud(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        tab.oud_open = !tab.oud_open;
        if tab.oud_open {
            let root = tab.root.clone();
            self.laad_oud(root, cx);
        }
        cx.notify();
    }

    /// Klapt een dag in het blok oud open of dicht.
    pub(super) fn wissel_dag(&mut self, dag: String, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        if !tab.oud_dicht.remove(&dag) {
            tab.oud_dicht.insert(dag);
        }
        cx.notify();
    }

    /// Zet een oude sessie voort in een nieuwe terminal.
    pub(super) fn hervat(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        if index >= tab.oud.len() {
            return;
        }
        let oud = tab.oud.remove(index);
        let id = self.volgende_id;
        self.start_met(oud.map, oud.soort, &oud.soort.commando(Some(&oud.id)), window, cx);
        if let Some(sessie) = self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id) {
            sessie.gesprek = Some(oud.id);
        }
    }

    /// De sessies van de tab, per map: de hoofdmap eerst, dan de submappen.
    /// Een bestand uit Finder neergezet op een map komt in die map, en ernaast in de hoofdmap.
    /// Daarna staat Bestanden open met het nieuwe bestand gekozen, en het pad vanaf de hoofdmap
    /// op het klembord.
    pub(super) fn sessielijst(&self, tab: &Tab, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let mut mappen: Vec<&Path> = tab.sessies.iter().map(|s| s.map.as_path()).collect();
        mappen.sort_by_key(|map| (*map != tab.root, map.to_path_buf()));
        mappen.dedup();

        let groepen = mappen.into_iter().map(|map| {
            let label = map_label(map, &tab.root);
            let (map_buf, map_menu) = (map.to_path_buf(), map.to_path_buf());
            let kop = div()
                .flex()
                .items_center()
                .h(px(t::H_RIJ + 2.0))
                .mt(px(8.0))
                .pl(px(t::PAD))
                .text_color(rgb(th.mute))
                .child(div().flex_1().truncate().child(label))
                .child(
                    div()
                        .id(SharedString::from(format!("plus-{}", map.display())))
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(B_PLUS))
                        .h_full()
                        .hover(|d| d.text_color(rgb(th.ink)))
                        .child("+")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.start(map_buf.clone(), window, cx)
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                this.plus_menu = Some((map_menu.clone(), e.position));
                                cx.notify();
                            }),
                        ),
                );
            let naast = tab.naast_sessie().map(|s| s.id);
            let rijen = tab.sessies.iter().enumerate().filter(|(_, s)| s.map == map).map(
                |(index, sessie)| {
                    let gekozen = index == tab.gekozen;
                    let open = sessie.agents_open.unwrap_or(gekozen);
                    let id = sessie.id;
                    let regel = div()
                        .id(("sessie", sessie.id))
                        .flex()
                        .items_center()
                        .gap(px(t::GAP))
                        .h(px(t::H_RIJ))
                        .pl(px(t::PAD - t::STREEP))
                        .pr(px(t::PAD))
                        .border_l(px(t::STREEP))
                        .border_color(transparent_black())
                        .when(sessie.status == Status::Idle, |d| d.text_color(rgb(th.mute)))
                        .when(gekozen, |d| {
                            d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent))
                        })
                        .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
                        // De sessie in de tweede terminal heeft het vlak `sel`, en ook een sessie zolang haar menu open is.
                        .when(naast == Some(id) || self.sessie_menu.is_some_and(|(m, _)| m == id), |d| d.bg(rgb(th.sel)))
                        .child({
                            let woord = sessie.status.woord();
                            div()
                                .id(("status", sessie.id))
                                .flex_none()
                                .child(icoon(sessie.status, ("draai", sessie.id), th))
                                .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
                        })
                        .child(match self.naam_veld.as_ref().filter(|v| matches!(v.doel, Doel::Sessie(s) if s == id)) {
                            Some(veld) => self.naam_invoer(veld, th, cx),
                            None => div().flex_1().min_w_0().truncate().child(titel(sessie, cx)).into_any_element(),
                        })
                        .children(self.wereldbol(sessie, th))
                        .when(!sessie.agents.is_empty(), |d| {
                            let bezig = sessie.agents.iter().filter(|a| a.stand == agents::Stand::Bezig).count();
                            d.child(
                                div()
                                    .id(("agents", id))
                                    .flex()
                                    .flex_none()
                                    .child(
                                        pijl(if open { PIJL_OPEN } else { PIJL_DICHT }, th)
                                            .hover(|d| d.text_color(rgb(th.ink))),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.wissel_agents(id, open, cx);
                                    })),
                            )
                            .when(!open && bezig > 0, |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .font_weight(FontWeight::NORMAL)
                                        .text_color(rgb(th.mute))
                                        .child(bezig.to_string()),
                                )
                            })
                        })
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                this.sessie_menu = Some((id, e.position));
                                cx.notify();
                            }),
                        )
                        // Niet terwijl ik de naam typ: dan selecteert slepen tekst.
                        .when(!self.naam_veld.as_ref().is_some_and(|v| matches!(v.doel, Doel::Sessie(s) if s == id)), |d| {
                            let gesleept = GesleepteSessie { id, map: sessie.map.clone(), titel: titel(sessie, cx) };
                            d.on_drag(gesleept, |gesleept, _, _, cx| cx.new(|_| gesleept.clone()))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| this.kies_sessie(index, window, cx)));
                    div()
                        .relative()
                        .child(regel)
                        .when(open, |d| d.children(agent_rijen(sessie, index, th, cx)))
                        .children([false, true].map(|onder| self.neerzetvlak(sessie, onder, th, cx)))
                },
            );
            let (sel, map_buf) = (th.sel, map.to_path_buf());
            div()
                .id(SharedString::from(format!("groep-{}", map.display())))
                .child(kop)
                .children(rijen)
                .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(rgb(sel)))
                .on_mouse_move({
                    let map = map_buf.clone();
                    cx.listener(move |this, _, _, cx| {
                        if cx.has_active_drag() {
                            this.sleep_map = Some(map.clone());
                        }
                    })
                })
                .on_drop::<ExternalPaths>(cx.listener(move |this, paden: &ExternalPaths, _, cx| {
                    this.plak_in(paden.paths().to_vec(), map_buf.clone(), true, cx)
                }))
        });
        div()
            .id("sessielijst")
            .min_h_full()
            .children(groepen)
    }

    /// De bovenste of onderste helft van een sessie met haar agents. Een andere sessie uit dezelfde
    /// map komt daar erboven of eronder; de lijn toont waar.
    fn neerzetvlak(&self, sessie: &Sessie, onder: bool, th: &Thema, cx: &mut Context<Self>) -> Div {
        let (id, map, accent) = (sessie.id, sessie.map.clone(), th.accent);
        div()
            .absolute()
            .left_0()
            .w_full()
            .h(relative(0.5))
            .map(|d| if onder { d.bottom_0() } else { d.top_0() })
            .can_drop(move |gesleept, _, _| {
                gesleept.downcast_ref::<GesleepteSessie>().is_some_and(|g| g.id != id && g.map == map)
            })
            .drag_over::<GesleepteSessie>(move |d, _, _, _| {
                let d = d.border_color(rgb(accent));
                if onder { d.border_b(px(t::STREEP)) } else { d.border_t(px(t::STREEP)) }
            })
            .on_drop::<GesleepteSessie>(cx.listener(move |this, gesleept: &GesleepteSessie, _, cx| {
                this.verplaats_sessie(gesleept.id, id, onder, cx)
            }))
    }

    /// Zet sessie `id` boven sessie `doel`, of met `onder` eronder. De gekozen sessie blijft gekozen.
    fn verplaats_sessie(&mut self, id: usize, doel: usize, onder: bool, cx: &mut Context<Self>) {
        let gekozen = self.gekozen_id();
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        let plek = |id| tab.sessies.iter().position(|s| s.id == id);
        let (Some(van), Some(naar)) = (plek(id), plek(doel)) else { return };
        verplaats(&mut tab.sessies, van, naar, onder);
        if let Some(index) = tab.sessies.iter().position(|s| Some(s.id) == gekozen) {
            tab.gekozen = index;
        }
        cx.notify();
    }

    /// Kiest sessie `index` van de tab.
    pub(super) fn kies_sessie(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            tab.kies(index);
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// Zet een idle sessie terug op net klaar, tot ik haar weer open.
    fn zet_ongelezen(&mut self, id: usize, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        let sessie = self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id);
        // Terwijl het menu openstond, kan ze weer aan het werk zijn gegaan.
        if let Some(sessie) = sessie.filter(|s| s.status == Status::Idle) {
            sessie.status = Status::NetKlaar;
        }
        cx.notify();
    }

    /// Klapt de agents van sessie `id` open of dicht.
    pub(super) fn wissel_agents(&mut self, id: usize, open: bool, cx: &mut Context<Self>) {
        if let Some(sessie) = self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id) {
            sessie.agents_open = Some(!open);
        }
        cx.notify();
    }

    /// Onderaan de kolom: het blok oud, standaard dicht. Open schuift de kop omhoog en
    /// toont eronder de oude sessies per dag van het laatste bericht, de nieuwste eerst.
    /// Een dag klapt dicht; een klik op een sessie zet die voort.
    /// Er zijn `OUD_ZICHTBAAR` regels te zien; de rest scrolt binnen het blok.
    pub(super) fn oud_blok(&self, tab: &Tab, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let kop = div()
            .id("oud")
            .flex()
            .items_center()
            .gap(px(GAP_KLEIN))
            .flex_none()
            .h(px(t::H_RIJ))
            .pl(px(t::PAD))
            .text_color(rgb(th.mute))
            .hover(|d| d.bg(rgb(th.sel)))
            .child(pijl(if tab.oud_open { PIJL_OPEN } else { PIJL_DICHT }, th))
            .child(t("oud", "old"))
            .child(div().ml(px(2.0)).child(tab.oud.len().to_string()))
            .on_click(cx.listener(|this, _, _, cx| this.wissel_oud(cx)));
        let mut lijst = div().id("oud-lijst").overflow_y_scroll();
        let mut regels = 0;
        if tab.oud_open {
            let mut vorige = None;
            for (index, oud) in tab.oud.iter().enumerate() {
                let dag = dag(oud.tijd);
                let dicht = tab.oud_dicht.contains(&dag);
                if vorige.as_ref() != Some(&dag) {
                    regels += 1;
                    let d = dag.clone();
                    lijst = lijst.child(
                        div()
                            .id(SharedString::from(format!("dag-{dag}")))
                            .flex()
                            .items_center()
                            .h(px(t::H_RIJ))
                            .pl(px(t::PAD))
                            .text_size(px(t::KLEIN))
                            .text_color(rgb(th.mute))
                            .hover(|d| d.bg(rgb(th.sel)))
                            .child(div().flex_1().child(dag.clone()))
                            // Rechts, onder de + van de mappen in de sessielijst.
                            .child(
                                div()
                                    .flex()
                                    .justify_center()
                                    .w(px(B_PLUS))
                                    .child(pijl(if dicht { PIJL_DICHT } else { PIJL_OPEN }, th)),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.wissel_dag(d.clone(), cx))),
                    );
                    vorige = Some(dag);
                }
                if dicht {
                    continue;
                }
                regels += 1;
                lijst = lijst.child(
                    div()
                        .id(("hervat", index))
                        .flex()
                        .items_center()
                        .gap(px(t::GAP))
                        .h(px(t::H_RIJ))
                        .px(px(t::PAD))
                        .hover(|d| d.bg(rgb(th.sel)))
                        .child(svg().data(oud.soort.icoon()).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
                        .child(div().flex_1().min_w_0().truncate().child(oud.titel.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| this.hervat(index, window, cx))),
                );
            }
        }
        div()
            .flex_none()
            .border_t(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(kop)
            .when(regels > 0, |d| d.child(lijst.h(px(t::H_RIJ * regels.min(OUD_ZICHTBAAR) as f32))))
    }

    /// Een regel per soort, met het icoon van zijn merk in `ink`. Een klik start die soort in `map`;
    /// met `vervang` komt hij in de plaats van de sessie met dat id.
    fn start_regels(
        &self,
        soorten: impl Iterator<Item = Soort>,
        map: &Path,
        vervang: Option<usize>,
        th: &Thema,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        soorten
            .map(|soort| {
                let map = map.to_path_buf();
                div()
                    .id(soort.woord())
                    .flex()
                    .items_center()
                    .gap(px(t::GAP))
                    .h(px(t::H_RIJ))
                    .px(px(t::PAD))
                    .hover(|d| d.bg(rgb(th.sel)))
                    .child(svg().data(soort.icoon()).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
                    .child(soort.woord())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.sessie_menu = None;
                        this.plus_menu = None;
                        match vervang {
                            Some(id) => this.vervang_sessie(id, soort, window, cx),
                            None => this.start_soort(map.clone(), soort, window, cx),
                        }
                    }))
            })
            .collect()
    }

    /// Het menu van een twee-vingerklik op de + van een map: wat ik daar kan starten.
    pub(super) fn plus_menu_vak(&self, map: &Path, plek: Point<Pixels>, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        deferred(
            anchored().position(plek).snap_to_window_with_margin(px(8.0)).child(
                menuvak(th)
                    .id("plusmenu")
                    .min_w(px(180.0))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.plus_menu = None;
                        cx.notify();
                    }))
                    .children(self.start_regels(Soort::ALLE.into_iter().filter(|s| s.beschikbaar()), map, None, th, cx)),
            ),
        )
        .with_priority(1)
    }

    /// Het menu van een twee-vingerklik op een sessie: hoe lang hij loopt, de andere soorten
    /// waardoor ik hem kan vervangen zolang ik er niets in typte, dan naam wijzigen, ongelezen (als hij idle is) en stoppen.
    pub(super) fn sessie_menu_vak(&self, id: usize, plek: Point<Pixels>, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let sessie = self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id)?;
        let regel = |label: &'static str| div().id(label).flex().items_center().gap(px(t::GAP)).h(px(t::H_RIJ)).px(px(t::PAD));
        let info = |label: &'static str, waarde: String| {
            regel(label).child(div().flex_1().text_color(rgb(th.mute)).child(label)).child(waarde)
        };
        let titel = titel(sessie, cx);
        let soort = sessie.soort;
        // Een sessie op de laptop stopt niet hier: eerst terughalen, anders blijft haar werk daar.
        let (hier, onderweg) = (sessie.laptop.is_none(), sessie.onderweg);
        let laptop = match hier {
            true => self.kan_naar_laptop(sessie).then_some((WERELDBOL, t("naar remote", "move to remote"))),
            false => Some((LAPTOP, t("haal terug", "bring back"))),
        };
        // Alleen als er al een andere sessie in beeld is, en deze nog niet.
        let ernaast = self.tabs.get(self.actief).is_some_and(|tab| {
            self.gekozen_id().is_some_and(|gekozen| gekozen != id) && tab.naast_sessie().is_none_or(|naast| naast.id != id)
        });
        let vervang = match sessie.terminal.read(cx).getypt || !hier || onderweg {
            true => Vec::new(),
            false => self.start_regels(Soort::ALLE.into_iter().filter(|s| *s != soort && s.beschikbaar()), &sessie.map, Some(id), th, cx),
        };
        Some(
            deferred(
                anchored().position(plek).snap_to_window_with_margin(px(8.0)).child(
                    menuvak(th)
                        .id("sessiemenu")
                        .min_w(px(200.0))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.sessie_menu = None;
                            cx.notify();
                        }))
                        .child(info(t("looptijd", "runtime"), duur(sessie.gestart.elapsed())))
                        .child(scheiding(th))
                        .when(!vervang.is_empty(), |d| d.children(vervang).child(scheiding(th)))
                        .when(ernaast, |d| d.child(
                            regel("ernaast")
                                .hover(|d| d.bg(rgb(th.sel)))
                                .child(actie_icoon(NAAST, th))
                                .child(t("open ernaast", "open beside"))
                                .on_click(cx.listener(move |this, _, window, cx| this.open_ernaast(id, window, cx))),
                        ))
                        .child(
                            regel("naam wijzigen")
                                .hover(|d| d.bg(rgb(th.sel)))
                                .child(actie_icoon(HERNOEM, th))
                                .child(t("naam wijzigen", "rename"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.sessie_menu = None;
                                    let lengte = titel.len();
                                    this.start_naam(Doel::Sessie(id), &titel, 0..lengte, window, cx);
                                })),
                        )
                        .when(sessie.status == Status::Idle, |d| d.child(
                            regel("ongelezen")
                                .hover(|d| d.bg(rgb(th.sel)))
                                .child(actie_icoon(VINK, th))
                                .child(t("ongelezen", "unread"))
                                .on_click(cx.listener(move |this, _, _, cx| this.zet_ongelezen(id, cx))),
                        ))
                        .children(laptop.filter(|_| !onderweg).map(|(icoon, woord)| {
                            regel("laptop").hover(|d| d.bg(rgb(th.sel))).child(actie_icoon(icoon, th)).child(woord).on_click(cx.listener(
                                move |this, _, window, cx| match hier {
                                    true => this.naar_laptop(id, window, cx),
                                    false => this.haal_terug(id, window, cx),
                                },
                            ))
                        }))
                        .when(hier && !onderweg, |d| d.child(
                            regel("stoppen")
                                .hover(|d| d.bg(rgb(th.sel)))
                                .text_color(rgb(th.bad))
                                .child(actie_icoon(STOP, th))
                                .child(t("stoppen", "stop"))
                                .on_click(cx.listener(move |this, _, window, cx| this.stop_sessie(id, window, cx))),
                        )),
                ),
            )
            .with_priority(1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::verplaats;

    #[test]
    fn verplaatst_voor_of_na_het_doel() {
        let na = |van, doel, onder| {
            let mut lijst = vec!['a', 'b', 'c', 'd'];
            verplaats(&mut lijst, van, doel, onder);
            lijst.into_iter().collect::<String>()
        };
        assert_eq!(na(0, 2, false), "bacd");
        assert_eq!(na(0, 3, true), "bcda");
        assert_eq!(na(3, 0, false), "dabc");
        assert_eq!(na(3, 1, true), "abdc");
        assert_eq!(na(1, 1, true), "abcd");
    }
}
