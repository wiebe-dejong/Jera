use super::naar_laptop::{LAPTOP, WERELDBOL};
use gpui_kit::base::FocusTrapElement;

use super::kolom::VraagRij;
use super::naast::NAAST;
use super::*;
use crate::buiten::{self, Buiten, Niet};
use crate::crash;
use crate::dialoog::Dialoog;
use crate::taal;

const BUITEN_ELKE: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct VanBuiten {
    pub(super) sessies: Vec<Buiten>,
    pub(super) vraag: Option<Buiten>,
    onderweg: Option<u32>,
}

impl VanBuiten {
    pub(super) fn volg(cx: &mut Context<Jera>) -> Self {
        crate::claude::zoek_map();
        cx.spawn(async move |this: WeakEntity<Jera>, cx: &mut AsyncApp| {
            let mut lezer = buiten::Lezer::default();
            loop {
                let Ok(roots) = this.update(cx, |this, _| this.tabs.iter().map(|tab| tab.root.clone()).collect::<Vec<_>>()) else { break };
                let (sessies, terug) = cx
                    .background_executor()
                    .spawn(async move { crash::veilig(move || (lezer.lees(&roots, repo_root), lezer)) })
                    .await
                    .unwrap_or_default();
                lezer = terug;
                let klaar = this.update(cx, |this, cx| {
                    if this.buiten.sessies != sessies {
                        this.buiten.sessies = sessies;
                        cx.notify();
                    }
                });
                if klaar.is_err() {
                    break;
                }
                cx.background_executor().timer(BUITEN_ELKE).await;
            }
        })
        .detach();
        Self::default()
    }

    pub(super) fn bezig_in(&self, root: &Path) -> bool {
        self.sessies.iter().any(|s| s.root == root && s.stand == Some(Gelezen::Bezig))
    }
}

fn buiten_status(sessie: &Buiten) -> (Status, &'static str) {
    let status = match sessie.stand {
        Some(Gelezen::Bezig) => Status::Bezig,
        Some(Gelezen::Antwoord) => Status::Antwoord,
        Some(Gelezen::Toestemming) => Status::Toestemming,
        Some(Gelezen::Klaar) => Status::Idle,
        None => return (Status::Idle, t("status onbekend", "status unknown")),
    };
    (status, status.woord())
}

#[derive(Clone)]
enum OudRegel {
    Dag(String, bool),
    Sessie(usize),
}

impl OudRegel {
    fn rij(&self, tab: &Tab) -> Rij {
        match self {
            OudRegel::Dag(dag, _) => Rij::Dag(dag.clone()),
            OudRegel::Sessie(index) => Rij::Hervat(tab.oud[*index].id.clone()),
        }
    }
}

fn oud_regels(tab: &Tab) -> Vec<OudRegel> {
    let mut regels = Vec::new();
    let mut vorige: Option<(String, bool)> = None;
    for (index, oud) in tab.oud.iter().enumerate() {
        let dag = dag(oud.tijd);
        if vorige.as_ref().is_none_or(|(v, _)| *v != dag) {
            let dicht = tab.oud_dicht.contains(&dag);
            regels.push(OudRegel::Dag(dag.clone(), dicht));
            vorige = Some((dag, dicht));
        }
        if vorige.as_ref().is_some_and(|(_, dicht)| !dicht) {
            regels.push(OudRegel::Sessie(index));
        }
    }
    regels
}

#[derive(Clone)]
pub(super) struct GesleepteSessie {
    pub(super) id: usize,
    map: PathBuf,
    titel: String,
}

impl Render for GesleepteSessie {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        sleepvak(thema::thema(window)).max_w(px(thema::B_KOLOM)).child(div().min_w_0().truncate().child(self.titel.clone()))
    }
}

fn verplaats<T>(lijst: &mut Vec<T>, van: usize, doel: usize, onder: bool) {
    let item = lijst.remove(van);
    lijst.insert(doel - usize::from(doel > van) + usize::from(onder && doel != van), item);
}

pub(super) fn agent_rijen(sessie: &Sessie, plek: usize, toetsen: &Toetsen, th: &Thema, window: &Window, cx: &mut Context<Jera>) -> Vec<AnyElement> {
    let id = sessie.id;
    let inspring = px(thema::PAD + thema::ICOON + thema::GAP);
    sessie
        .agents
        .iter()
        .enumerate()
        .map(|(index, agent)| {
            let mut tip: Vec<SharedString> = vec![agent.opdracht.clone().into()];
            tip.extend(agent.bezig_met.clone().filter(|_| agent.stand == agents::Stand::Bezig).map(Into::into));
            let woord = agent_status(agent.stand).gezegd();
            let rij = div()
                .id(SharedString::from(format!("agent-{id}-{index}")))
                .role(Role::ListItem)
                .aria_label(format!("{}, {woord}, {}", agent.tekst, agent.opdracht))
                .aria_level(2)
                .flex()
                .items_center()
                .gap(px(thema::GAP))
                .h(px(thema::H_RIJ))
                .pl(inspring)
                .pr(px(thema::PAD))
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
                .on_click(cx.listener(move |this, _, window, cx| this.kies_sessie(plek, window, cx)));
            toetsen.rij(Lijst::Sessies, Rij::Agent(id, index), rij, window, th, cx).into_any_element()
        })
        .collect()
}

fn agents_pijl(sessie: &Sessie, open: bool, th: &Thema, cx: &mut Context<Jera>) -> Stateful<Div> {
    let id = sessie.id;
    div()
        .id(("agents", id))
        .role(Role::Button)
        .aria_label("agents")
        .aria_expanded(open)
        .flex()
        .flex_none()
        .child(pijl(if open { PIJL_OPEN } else { PIJL_DICHT }, th).hover(|d| d.text_color(rgb(th.ink))))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.wissel_agents(id, open, cx);
        }))
}

pub(super) fn status_icoon(status: Status, woord: &'static str, id: impl Into<ElementId>, draai: impl Into<ElementId>, th: &Thema) -> Stateful<Div> {
    div().id(id).flex_none().child(icoon(status, draai, th)).tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
}

pub(super) fn agent_icoon(stand: agents::Stand, id: SharedString, th: &Thema) -> AnyElement {
    icoon(agent_status(stand), id, th)
}

fn agent_status(stand: agents::Stand) -> Status {
    match stand {
        agents::Stand::Bezig => Status::Bezig,
        agents::Stand::Klaar => Status::NetKlaar,
        agents::Stand::Gestopt => Status::Idle,
    }
}

pub(super) fn map_label(map: &Path, root: &Path) -> String {
    match map.strip_prefix(root) {
        Ok(rel) if !rel.as_os_str().is_empty() => format!("{}/", rel.display()),
        _ => format!("{}/", naam(map)),
    }
}

pub(super) const OUD_ZICHTBAAR: usize = 8;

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

pub(super) fn titel(sessie: &Sessie, cx: &App) -> String {
    if let Some(naam) = &sessie.naam {
        return naam.clone();
    }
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
        Soort::Terminal => soort.to_string(),
        Soort::Gebo => gebo::naam(titel).unwrap_or(soort).to_string(),
        Soort::Antigravity => antigravity::naam(titel).unwrap_or(soort).to_string(),
    }
}

pub(super) fn duur(tijd: Duration) -> String {
    let minuten = tijd.as_secs() / 60;
    match minuten {
        0 => format!("{} s", tijd.as_secs()),
        1..60 => format!("{minuten} min"),
        _ => format!("{} {} {} min", minuten / 60, t("u", "h"), minuten % 60),
    }
}

impl Jera {
    pub(super) fn laad_oud(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = root.clone();
            let Some(oud) = cx.background_executor().spawn(async move { crash::veilig(|| oud::lees(&r)) }).await else { return };
            let _ = this.update(cx, |this, cx| {
                let open: HashSet<String> =
                    this.sessies().filter_map(|s| s.gesprek.clone()).collect();
                if let Some(tab) = this.tabs.iter_mut().find(|tab| tab.root == root) {
                    tab.oud = oud.into_iter().filter(|oud| !open.contains(&oud.id)).collect();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn wissel_oud(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        tab.oud_open = !tab.oud_open;
        if tab.oud_open {
            let root = tab.root.clone();
            self.laad_oud(root, cx);
        }
        cx.notify();
    }

    pub(super) fn wissel_dag(&mut self, dag: String, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        if !tab.oud_dicht.remove(&dag) {
            tab.oud_dicht.insert(dag);
        }
        cx.notify();
    }

    pub(super) fn hervat(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.actief) else { return };
        if index >= tab.oud.len() {
            return;
        }
        let oud = tab.oud.remove(index);
        self.start_gesprek(oud.map, oud.soort, Some(oud.id), window, cx);
    }

    fn start_gesprek(&mut self, map: PathBuf, soort: Soort, gesprek: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.volgende_id;
        self.start_met(map, soort, &soort.commando(gesprek.as_deref()), window, cx);
        if let Some(sessie) = self.sessie_mut(id) {
            sessie.gesprek = gesprek;
        }
    }

    pub(super) fn neem_over(&mut self, sessie: Buiten, toch: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !sessie.over || self.buiten.onderweg.is_some() {
            return;
        }
        cx.notify();
        if !toch && !sessie.rust {
            self.buiten.vraag = Some(sessie);
            return;
        }
        self.buiten.vraag = None;
        self.buiten.onderweg = Some(sessie.pid);
        cx.spawn_in(window, async move |this, cx| {
            let (sessie, uit) = cx
                .background_executor()
                .spawn(async move {
                    let uit = crash::veilig(|| buiten::stop(&sessie, toch)).unwrap_or_else(|| Err(Niet::Fout(t("mislukt", "failed").into())));
                    (sessie, uit)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.buiten.onderweg = None;
                match uit {
                    Ok(gesprek) => {
                        this.buiten.sessies.retain(|s| s.pid != sessie.pid);
                        this.start_gesprek(sessie.map, Soort::Claude, gesprek, window, cx);
                    }
                    Err(Niet::Bezig) => this.buiten.vraag = Some(sessie),
                    Err(Niet::Fout(fout)) => {
                        crate::logboek::noteer("overnemen", &fout);
                        Self::meld(t("Niet overgenomen", "Not taken over"), &fout, window, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn buiten_rij(&self, sessie: &Buiten, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (status, woord) = buiten_status(sessie);
        let gezegd = if sessie.stand.is_some() { status.gezegd() } else { woord };
        let neem = t("Overnemen", "Take over");
        let doel = sessie.clone();
        div()
            .id(("buiten", sessie.pid))
            .role(Role::ListItem)
            .aria_label(format!("{}, {gezegd}", sessie.titel))
            .flex()
            .items_center()
            .gap(px(thema::GAP))
            .h(px(thema::H_RIJ))
            .px(px(thema::PAD))
            .when(status == Status::Idle, |d| d.text_color(rgb(th.mute)))
            .child(status_icoon(status, woord, ("buiten-status", sessie.pid), ("buiten-draai", sessie.pid), th))
            .child(div().flex_1().min_w_0().truncate().child(sessie.titel.clone()))
            .when(sessie.over, |d| {
                d.child(match self.buiten.onderweg {
                    Some(_) => knop_uit(th).child(neem).into_any_element(),
                    None => {
                        let vak = knop(th, ("overnemen", sessie.pid), neem)
                            .aria_label(format!("{neem}: {}", sessie.titel))
                            .on_click(cx.listener(move |this, _, window, cx| this.neem_over(doel.clone(), false, window, cx)));
                        self.toetsen.rij(Lijst::Sessies, Rij::Overnemen(sessie.pid), vak, window, th, cx).into_any_element()
                    }
                })
            })
    }

    pub(super) fn neem_over_vraag(&self, sessie: &Buiten, th: &Thema, cx: &mut Context<Self>) -> Dialoog {
        let rij = VraagRij { status: buiten_status(sessie).0, titel: sessie.titel.clone(), project: None };
        let kop = t("Sessie overnemen?", "Take over session?").into();
        self.vraag_vak(kop, vec![rij], t("Toch overnemen", "Take over anyway"), th, cx)
    }

    pub(super) fn sessielijst(&self, tab: &Tab, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buiten: Vec<&Buiten> = self.buiten.sessies.iter().filter(|s| s.root == tab.root).collect();
        let mut mappen: Vec<&Path> = tab.sessies.iter().map(|s| s.map.as_path()).chain(buiten.iter().map(|s| s.map.as_path())).collect();
        mappen.sort_by_key(|map| (*map != tab.root, map.to_path_buf()));
        mappen.dedup();
        self.toetsen.begin(Lijst::Sessies, tab.sessies.get(tab.gekozen).map(|s| Rij::Sessie(s.id)), window, cx);
        let groepen: Vec<_> = mappen.into_iter().map(|map| self.map_groep(tab, map, &buiten, th, window, cx)).collect();
        div()
            .id("sessielijst")
            .role(Role::List)
            .aria_label(t("sessies", "sessions"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Sessies, e, window, cx)))
            .flex()
            .flex_col()
            .min_h_full()
            .children(groepen)
    }

    fn map_groep(&self, tab: &Tab, map: &Path, buiten: &[&Buiten], th: &Thema, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = map_label(map, &tab.root);
        let kop = self.map_kop(map, &label, th, window, cx);
        let hier = tab.sessies.iter().enumerate().filter(|(_, s)| s.map == map);
        let sessies: Vec<_> = hier.map(|(index, sessie)| self.sessie_blok(tab, index, sessie, th, window, cx)).collect();
        let van_buiten: Vec<_> = buiten.iter().filter(|s| s.map == map).map(|s| self.buiten_rij(s, th, window, cx)).collect();
        let (sel, sleep_map, map) = (th.sel, map.to_path_buf(), map.to_path_buf());
        div()
            .id(SharedString::from(format!("groep-{}", map.display())))
            .role(Role::Group)
            .aria_label(label)
            .child(kop)
            .children(sessies)
            .children(van_buiten)
            .drag_over::<ExternalPaths>(move |d, _, _, _| d.bg(rgb(sel)))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if cx.has_active_drag() {
                    this.sleep_map = Some(sleep_map.clone());
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(move |this, paden: &ExternalPaths, _, cx| {
                this.plak_in(paden.paths().to_vec(), map.clone(), true, cx)
            }))
    }

    fn map_kop(&self, map: &Path, label: &str, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Div {
        let (map_start, map_menu) = (map.to_path_buf(), map.to_path_buf());
        let plus = tekenknop(
            th,
            SharedString::from(format!("plus-{}", map.display())),
            "+",
            format!("{} {label}", t("nieuwe sessie in", "new session in")),
        )
        .on_click(cx.listener(move |this, _, window, cx| this.start(map_start.clone(), window, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                this.bovenop.plus_menu = Some((map_menu.clone(), e.position));
                cx.notify();
            }),
        );
        div()
            .flex()
            .items_center()
            .h(px(thema::H_RIJ + 2.0))
            .mt(px(8.0))
            .pl(px(thema::PAD))
            .text_color(rgb(th.mute))
            .child(div().flex_1().min_w_0().truncate().child(label.to_string()))
            .child(self.toetsen.rij(Lijst::Sessies, Rij::Plus(map.into()), plus, window, th, cx))
    }

    fn sessie_blok(&self, tab: &Tab, index: usize, sessie: &Sessie, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Div {
        let gekozen = index == tab.gekozen;
        let open = sessie.agents_open.unwrap_or(gekozen);
        let id = sessie.id;
        let titel = titel(sessie, cx);
        let bezig = sessie.agents.iter().filter(|a| a.stand == agents::Stand::Bezig).count();
        let naam_veld = self.naam_veld.as_ref().filter(|v| matches!(v.doel, Doel::Sessie(s) if s == id));
        let gemarkeerd = tab.naast_sessie().is_some_and(|s| s.id == id) || self.bovenop.sessie_menu.is_some_and(|(m, _)| m == id);
        let regel = div()
            .id(("sessie", id))
            .role(Role::ListItem)
            .aria_label(format!("{titel}, {}", sessie.status.gezegd()))
            .aria_selected(gekozen)
            .when(!sessie.agents.is_empty(), |d| d.aria_expanded(open))
            .flex()
            .items_center()
            .gap(px(thema::GAP))
            .h(px(thema::H_RIJ))
            .pl(px(thema::PAD - thema::STREEP))
            .pr(px(thema::PAD))
            .border_l(px(thema::STREEP))
            .border_color(transparent_black())
            .when(sessie.status == Status::Idle, |d| d.text_color(rgb(th.mute)))
            .when(gekozen, |d| {
                d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent))
            })
            .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
            .when(gemarkeerd, |d| d.bg(rgb(th.sel)))
            .child(status_icoon(sessie.status, sessie.status.woord(), ("status", id), ("draai", id), th))
            .child(match naam_veld {
                Some(veld) => self.naam_invoer(veld, th, cx),
                None => div().flex_1().min_w_0().truncate().child(titel.clone()).into_any_element(),
            })
            .children(self.wereldbol(sessie, th))
            .when(!sessie.agents.is_empty(), |d| d.child(agents_pijl(sessie, open, th, cx)))
            .when(!open && bezig > 0, |d| {
                d.child(div().flex_none().font_weight(FontWeight::NORMAL).text_color(rgb(th.mute)).child(bezig.to_string()))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.bovenop.sessie_menu = Some((id, e.position));
                    cx.notify();
                }),
            )
            .when(naam_veld.is_none(), |d| {
                let gesleept = GesleepteSessie { id, map: sessie.map.clone(), titel };
                d.on_drag(gesleept, |gesleept, _, _, cx| cx.new(|_| gesleept.clone()))
            })
            .on_click(cx.listener(move |this, _, window, cx| this.kies_sessie(index, window, cx)));
        div()
            .relative()
            .child(self.toetsen.rij(Lijst::Sessies, Rij::Sessie(id), regel, window, th, cx))
            .when(open, |d| d.children(agent_rijen(sessie, index, &self.toetsen, th, window, cx)))
            .children([false, true].map(|onder| self.neerzetvlak(sessie, onder, th, cx)))
    }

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
                if onder { d.border_b(px(thema::STREEP)) } else { d.border_t(px(thema::STREEP)) }
            })
            .on_drop::<GesleepteSessie>(cx.listener(move |this, gesleept: &GesleepteSessie, _, cx| {
                this.verplaats_sessie(gesleept.id, id, onder, cx)
            }))
    }

    pub(super) fn verplaats_sessie(&mut self, id: usize, doel: usize, onder: bool, cx: &mut Context<Self>) {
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

    pub(super) fn kies_sessie(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            tab.kies(index);
        }
        self.focus(window, cx);
        cx.notify();
    }

    fn zet_ongelezen(&mut self, id: usize, cx: &mut Context<Self>) {
        self.bovenop.sessie_menu = None;
        let sessie = self.sessie_mut(id);
        if let Some(sessie) = sessie.filter(|s| s.status == Status::Idle) {
            sessie.status = Status::NetKlaar;
        }
        cx.notify();
    }

    pub(super) fn wissel_agents(&mut self, id: usize, open: bool, cx: &mut Context<Self>) {
        if let Some(sessie) = self.sessie_mut(id) {
            sessie.agents_open = Some(!open);
        }
        cx.notify();
    }

    pub(super) fn oud_blok(&self, tab: &Tab, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.toetsen.begin(Lijst::Oud, None, window, cx);
        let kop = div()
            .id("oud")
            .role(Role::Button)
            .aria_label(format!("{}, {}", t("oude sessies", "old sessions"), tab.oud.len()))
            .aria_expanded(tab.oud_open)
            .flex()
            .items_center()
            .gap(px(GAP_KLEIN))
            .flex_none()
            .h(px(thema::H_RIJ))
            .pl(px(thema::PAD))
            .text_color(rgb(th.mute))
            .hover(|d| d.bg(rgb(th.sel)))
            .child(pijl(if tab.oud_open { PIJL_OPEN } else { PIJL_DICHT }, th))
            .child(t("oud", "old"))
            .child(div().ml(px(2.0)).child(tab.oud.len().to_string()))
            .on_click(cx.listener(|this, _, _, cx| this.wissel_oud(cx)));
        let kop = self.toetsen.rij(Lijst::Oud, Rij::Oud, kop, window, th, cx);
        let regels = if tab.oud_open { oud_regels(tab) } else { Vec::new() };
        for regel in &regels {
            self.toetsen.erbij(Lijst::Oud, regel.rij(tab));
        }
        let aantal = regels.len();
        let lijst = uniform_list(
            "oud-lijst",
            aantal,
            cx.processor(move |this, zichtbaar: std::ops::Range<usize>, window, cx| {
                let th = thema::thema(window);
                let Some(tab) = this.tabs.get(this.actief) else { return Vec::new() };
                regels[zichtbaar].iter().map(|regel| this.oud_rij(tab, regel.clone(), th, window, cx)).collect()
            }),
        )
        .track_scroll(&self.toetsen.oud_rol);
        div()
            .id("oud-blok")
            .role(Role::List)
            .aria_label(t("oude sessies", "old sessions"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Oud, e, window, cx)))
            .flex_none()
            .border_t(px(thema::LIJN))
            .border_color(rgb(th.line))
            .child(kop)
            .when(aantal > 0, |d| d.child(lijst.h(px(thema::H_RIJ * aantal.min(OUD_ZICHTBAAR) as f32))))
    }

    fn oud_rij(&self, tab: &Tab, regel: OudRegel, th: &Thema, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let rij = || div().flex().items_center().w_full().h(px(thema::H_RIJ)).hover(|d| d.bg(rgb(th.sel)));
        let plek = regel.rij(tab);
        let rij = match regel {
            OudRegel::Dag(dag, dicht) => rij()
                .id(SharedString::from(format!("dag-{dag}")))
                .role(Role::Button)
                .aria_label(dag.clone())
                .aria_expanded(!dicht)
                .pl(px(thema::PAD))
                .text_size(px(thema::KLEIN))
                .text_color(rgb(th.mute))
                .child(div().flex_1().child(dag.clone()))
                .child(div().flex().justify_center().w(px(B_PLUS)).child(pijl(if dicht { PIJL_DICHT } else { PIJL_OPEN }, th)))
                .on_click(cx.listener(move |this, _, _, cx| this.wissel_dag(dag.clone(), cx))),
            OudRegel::Sessie(index) => {
                let oud = &tab.oud[index];
                rij()
                    .id(("hervat", index))
                    .role(Role::ListItem)
                    .aria_label(format!("{}, {}", oud.titel, oud.soort.woord()))
                    .gap(px(thema::GAP))
                    .px(px(thema::PAD))
                    .child(svg().data(oud.soort.icoon()).flex_none().size(px(thema::ICOON)).text_color(rgb(th.ink)))
                    .child(div().flex_1().min_w_0().truncate().child(oud.titel.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.hervat(index, window, cx)))
            }
        };
        self.toetsen.maak(Lijst::Oud, &plek, rij, window, th, cx).into_any_element()
    }

    fn start_regels(
        &self,
        soorten: impl Iterator<Item = Soort>,
        map: &Path,
        vervang: Option<usize>,
        th: &Thema,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<Stateful<Div>> {
        soorten
            .map(|soort| {
                let map = map.to_path_buf();
                let regel = div()
                    .id(soort.woord())
                    .flex()
                    .items_center()
                    .gap(px(thema::GAP))
                    .h(px(thema::H_RIJ))
                    .px(px(thema::PAD))
                    .hover(|d| d.bg(rgb(th.sel)))
                    .child(svg().data(soort.icoon()).flex_none().size(px(thema::ICOON)).text_color(rgb(th.ink)))
                    .child(soort.woord())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.bovenop.sessie_menu = None;
                        this.bovenop.plus_menu = None;
                        match vervang {
                            Some(id) => this.vervang_sessie(id, soort, window, cx),
                            None => this.start_soort(map.clone(), soort, window, cx),
                        }
                    }));
                self.toetsen.regel(Lijst::Menu, soort.woord(), soort.woord(), regel, window, cx)
            })
            .collect()
    }

    pub(super) fn plus_menu_vak(&self, map: &Path, plek: Point<Pixels>, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.toetsen.begin(Lijst::Menu, None, window, cx);
        deferred(
            anchored().position(plek).snap_to_window_with_margin(px(8.0)).child(
                menuvak(th)
                    .id("plusmenu")
                    .role(Role::Menu)
                    .aria_label(map_label(map, map))
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Menu, e, window, cx)))
                    .min_w(px(180.0))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.bovenop.plus_menu = None;
                        cx.notify();
                    }))
                    .children(self.start_regels(Soort::ALLE.into_iter().filter(|s| s.beschikbaar()), map, None, th, window, cx))
                    .focus_trap("menu-focus", &self.toetsen.vak),
            ),
        )
        .with_priority(1)
    }

    pub(super) fn sessie_menu_vak(&self, id: usize, plek: Point<Pixels>, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.toetsen.begin(Lijst::Menu, None, window, cx);
        let sessie = self.sessie(id)?;
        let vak = |label: &'static str| div().id(label).flex().items_center().gap(px(thema::GAP)).h(px(thema::H_RIJ)).px(px(thema::PAD));
        let info = |label: &'static str, waarde: String| {
            vak(label).child(div().flex_1().text_color(rgb(th.mute)).child(label)).child(waarde)
        };
        let titel = titel(sessie, cx);
        let soort = sessie.soort;
        let regel = |id: &'static str, icoon: &'static [u8], woord: &'static str| {
            let regel = vak(id).hover(|d| d.bg(rgb(th.sel))).child(actie_icoon(icoon, th)).child(woord);
            self.toetsen.regel(Lijst::Menu, id, woord, regel, window, cx)
        };
        let (hier, onderweg) = (sessie.laptop.is_none(), sessie.onderweg);
        let laptop = match hier {
            true => self.kan_naar_laptop(sessie).then_some((WERELDBOL, t("naar remote", "move to remote"))),
            false => Some((LAPTOP, t("haal terug", "bring back"))),
        };
        let ernaast = self.tabs.get(self.actief).is_some_and(|tab| {
            self.gekozen_id().is_some_and(|gekozen| gekozen != id) && tab.naast_sessie().is_none_or(|naast| naast.id != id)
        });
        let vervang = match sessie.terminal.read(cx).getypt || !hier || onderweg {
            true => Vec::new(),
            false => self.start_regels(Soort::ALLE.into_iter().filter(|s| *s != soort && s.beschikbaar()), &sessie.map, Some(id), th, window, cx),
        };
        let duur = duur(sessie.gestart.elapsed());
        let mut rijen = vec![
            info(t("looptijd", "runtime"), duur.clone()).role(Role::Label).aria_label(format!("{} {duur}", t("looptijd", "runtime"))).into_any_element(),
            scheiding(th).into_any_element(),
        ];
        if !vervang.is_empty() {
            rijen.extend(vervang.into_iter().map(IntoElement::into_any_element));
            rijen.push(scheiding(th).into_any_element());
        }
        if ernaast {
            let regel = regel("ernaast", NAAST, t("open ernaast", "open beside"));
            rijen.push(regel.on_click(cx.listener(move |this, _, window, cx| this.open_ernaast(id, window, cx))).into_any_element());
        }
        let naam = regel("naam wijzigen", HERNOEM, t("naam wijzigen", "rename")).on_click(cx.listener({
            let titel = titel.clone();
            move |this, _, window, cx| {
                this.bovenop.sessie_menu = None;
                this.start_naam(Doel::Sessie(id), &titel, 0..titel.len(), window, cx);
            }
        }));
        rijen.push(naam.into_any_element());
        if sessie.status == Status::Idle {
            let regel = regel("ongelezen", VINK, t("ongelezen", "unread"));
            rijen.push(regel.on_click(cx.listener(move |this, _, _, cx| this.zet_ongelezen(id, cx))).into_any_element());
        }
        if let Some((icoon, woord)) = laptop.filter(|_| !onderweg) {
            let klik = cx.listener(move |this, _: &ClickEvent, window, cx| match hier {
                true => this.naar_laptop(id, window, cx),
                false => this.haal_terug(id, window, cx),
            });
            rijen.push(regel("laptop", icoon, woord).on_click(klik).into_any_element());
        }
        if hier && !onderweg {
            let regel = regel("stoppen", STOP, t("stoppen", "stop")).text_color(rgb(th.bad));
            rijen.push(regel.on_click(cx.listener(move |this, _, window, cx| this.stop_sessie(id, window, cx))).into_any_element());
        }
        Some(
            deferred(
                anchored().position(plek).snap_to_window_with_margin(px(8.0)).child(
                    menuvak(th)
                        .id("sessiemenu")
                        .role(Role::Menu)
                        .aria_label(titel)
                        .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Menu, e, window, cx)))
                        .min_w(px(200.0))
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.bovenop.sessie_menu = None;
                            cx.notify();
                        }))
                        .children(rijen)
                        .focus_trap("menu-focus", &self.toetsen.vak),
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
