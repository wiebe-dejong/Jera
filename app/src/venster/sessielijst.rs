//! De sessies van een tab in de linkerkolom, met hun agents, het menu van een sessie en het blok oud.

use super::naar_laptop::{LAPTOP, WERELDBOL};
use gpui_kit::base::FocusTrapElement;

use super::kolom::VraagRij;
use super::naast::NAAST;
use super::*;
use crate::buiten::{self, Buiten, Niet};
use crate::crash;
use crate::taal;

/// Zo vaak kijkt Jera naar de sessies van buiten.
const BUITEN_ELKE: Duration = Duration::from_secs(1);

/// De Claude-sessies die buiten deze Jera draaien, in de mappen van de open tabs.
#[derive(Default)]
pub(super) struct VanBuiten {
    pub(super) sessies: Vec<Buiten>,
    /// Deze sessie is bezig: overnemen wacht op een antwoord.
    vraag: Option<Buiten>,
    /// Het pid van de sessie die nu stopt.
    onderweg: Option<u32>,
}

impl VanBuiten {
    /// Leest ze steeds opnieuw, op de achtergrond.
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

    /// Of er een vraag over een sessie van buiten openstaat.
    pub(super) fn vraagt(&self) -> bool {
        self.vraag.is_some()
    }

    /// De sessie van die vraag. De vraag is daarna weg.
    pub(super) fn beantwoord(&mut self) -> Option<Buiten> {
        self.vraag.take()
    }

    /// Of er in het project een sessie van buiten bezig is.
    pub(super) fn bezig_in(&self, root: &Path) -> bool {
        self.sessies.iter().any(|s| s.root == root && s.stand == Some(Gelezen::Bezig))
    }
}

/// Het icoon en het woord van een sessie van buiten. Kent Jera de status niet, dan zegt ze dat.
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

/// Een regel van het blok oud: het kopje van een dag, en of die dicht is, of de sessie op die plek.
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

/// De regels van het blok oud die nu open zijn.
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
pub(super) fn agent_rijen(sessie: &Sessie, plek: usize, toetsen: &Toetsen, th: &Thema, window: &Window, cx: &mut Context<Jera>) -> Vec<AnyElement> {
    let id = sessie.id;
    let inspring = px(t::PAD + t::ICOON + t::GAP);
    sessie
        .agents
        .iter()
        .enumerate()
        .map(|(index, agent)| {
            let mut tip: Vec<SharedString> = vec![agent.opdracht.clone().into()];
            tip.extend(agent.bezig_met.clone().filter(|_| agent.stand == agents::Stand::Bezig).map(Into::into));
            let woord = agent_status(agent.stand).woord();
            let rij = div()
                .id(SharedString::from(format!("agent-{id}-{index}")))
                .role(Role::ListItem)
                .aria_label(format!("{}, {woord}, {}", agent.tekst, agent.opdracht))
                .aria_level(2)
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
                .on_click(cx.listener(move |this, _, window, cx| this.kies_sessie(plek, window, cx)));
            toetsen.rij(Lijst::Sessies, Rij::Agent(id, index), rij, window, th, cx).into_any_element()
        })
        .collect()
}

/// Het statusicoon van een agent: bezig, klaar of gestopt.
/// Dezelfde vormen als bij een sessie: het boogje, het vinkje en het streepje.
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
            let Some(oud) = cx.background_executor().spawn(async move { crash::veilig(|| oud::lees(&r)) }).await else { return };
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
        self.start_gesprek(oud.map, oud.soort, Some(oud.id), window, cx);
    }

    /// Start een sessie die verdergaat in `gesprek`.
    fn start_gesprek(&mut self, map: PathBuf, soort: Soort, gesprek: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.volgende_id;
        self.start_met(map, soort, &soort.commando(gesprek.as_deref()), window, cx);
        if let Some(sessie) = self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id) {
            sessie.gesprek = gesprek;
        }
    }

    /// Stopt een sessie van buiten en zet haar gesprek hier voort. Doet ze iets, dan vraagt Jera het
    /// eerst, tenzij dat al gebeurd is (`toch`).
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

    /// De regel van een sessie van buiten. Er is geen terminal van, dus een klik kiest haar niet.
    fn buiten_rij(&self, sessie: &Buiten, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (status, woord) = buiten_status(sessie);
        let knop = t("Overnemen", "Take over");
        let doel = sessie.clone();
        div()
            .id(("buiten", sessie.pid))
            .role(Role::ListItem)
            .aria_label(format!("{}, {woord}", sessie.titel))
            .flex()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ))
            .px(px(t::PAD))
            .when(status == Status::Idle, |d| d.text_color(rgb(th.mute)))
            .child(
                div()
                    .id(("buiten-status", sessie.pid))
                    .flex_none()
                    .child(icoon(status, ("buiten-draai", sessie.pid), th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into()),
            )
            .child(div().flex_1().min_w_0().truncate().child(sessie.titel.clone()))
            .when(sessie.over, |d| {
                d.child(match self.buiten.onderweg {
                    Some(_) => knop_uit(th).child(knop).into_any_element(),
                    None => {
                        let vak = self::knop(("overnemen", sessie.pid), knop, th)
                            .aria_label(format!("{knop}: {}", sessie.titel))
                            .on_click(cx.listener(move |this, _, window, cx| this.neem_over(doel.clone(), false, window, cx)));
                        self.toetsen.rij(Lijst::Sessies, Rij::Overnemen(sessie.pid), vak, window, th, cx).into_any_element()
                    }
                })
            })
    }

    /// De vraag of een sessie die bezig is mag stoppen op haar oude plek.
    pub(super) fn neem_over_vraag(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Hooguit één vraag tegelijk.
        let sessie = self.buiten.vraag.as_ref().filter(|_| !self.stoppen && self.sluiten.is_none())?;
        let rij = VraagRij { status: buiten_status(sessie).0, titel: sessie.titel.clone(), project: None };
        let kop = t("Sessie overnemen?", "Take over session?").into();
        Some(self.vraag_vak(kop, vec![rij], t("Toch overnemen", "Take over anyway"), th, cx))
    }

    /// De sessies van de tab, per map: de hoofdmap eerst, dan de submappen.
    /// Een bestand uit Finder neergezet op een map komt in die map, en ernaast in de hoofdmap.
    /// Daarna staat Bestanden open met het nieuwe bestand gekozen, en het pad vanaf de hoofdmap
    /// op het klembord.
    pub(super) fn sessielijst(&self, tab: &Tab, th: &Thema, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buiten: Vec<&Buiten> = self.buiten.sessies.iter().filter(|s| s.root == tab.root).collect();
        let mut mappen: Vec<&Path> = tab.sessies.iter().map(|s| s.map.as_path()).chain(buiten.iter().map(|s| s.map.as_path())).collect();
        mappen.sort_by_key(|map| (*map != tab.root, map.to_path_buf()));
        mappen.dedup();
        self.toetsen.begin(Lijst::Sessies, tab.sessies.get(tab.gekozen).map(|s| Rij::Sessie(s.id)), window, cx);

        let groepen = mappen.into_iter().map(|map| {
            let label = map_label(map, &tab.root);
            let (map_buf, map_menu) = (map.to_path_buf(), map.to_path_buf());
            let plus = tekenknop(
                SharedString::from(format!("plus-{}", map.display())),
                "+",
                format!("{} {label}", t("nieuwe sessie in", "new session in")),
                th,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.start(map_buf.clone(), window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    this.plus_menu = Some((map_menu.clone(), e.position));
                    cx.notify();
                }),
            );
            let plus = self.toetsen.rij(Lijst::Sessies, Rij::Plus(map.into()), plus, window, th, cx);
            let kop = div()
                .flex()
                .items_center()
                .h(px(t::H_RIJ + 2.0))
                .mt(px(8.0))
                .pl(px(t::PAD))
                .text_color(rgb(th.mute))
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .child(plus);
            let naast = tab.naast_sessie().map(|s| s.id);
            let rijen = tab.sessies.iter().enumerate().filter(|(_, s)| s.map == map).map(
                |(index, sessie)| {
                    let gekozen = index == tab.gekozen;
                    let open = sessie.agents_open.unwrap_or(gekozen);
                    let id = sessie.id;
                    let regel = div()
                        .id(("sessie", sessie.id))
                        .role(Role::ListItem)
                        .aria_label(format!("{}, {}", titel(sessie, cx), sessie.status.woord()))
                        .aria_selected(gekozen)
                        .when(!sessie.agents.is_empty(), |d| d.aria_expanded(open))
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
                                    .role(Role::Button)
                                    .aria_label("agents")
                                    .aria_expanded(open)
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
                    let regel = self.toetsen.rij(Lijst::Sessies, Rij::Sessie(id), regel, window, th, cx);
                    div()
                        .relative()
                        .child(regel)
                        .when(open, |d| d.children(agent_rijen(sessie, index, &self.toetsen, th, window, cx)))
                        .children([false, true].map(|onder| self.neerzetvlak(sessie, onder, th, cx)))
                },
            );
            let rijen: Vec<AnyElement> = rijen.map(IntoElement::into_any_element).collect();
            let van_buiten = buiten.iter().filter(|s| s.map == map).map(|s| self.buiten_rij(s, th, window, cx).into_any_element());
            let rijen: Vec<AnyElement> = rijen.into_iter().chain(van_buiten).collect();
            let (sel, map_buf) = (th.sel, map.to_path_buf());
            div()
                .id(SharedString::from(format!("groep-{}", map.display())))
                .role(Role::Group)
                .aria_label(label)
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
        let groepen: Vec<AnyElement> = groepen.map(IntoElement::into_any_element).collect();
        div()
            .id("sessielijst")
            .role(Role::List)
            .aria_label(t("sessies", "sessions"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Sessies, e, window, cx)))
            // Een kolom: anders valt de marge boven de eerste map weg en scrolt de laatste regel niet in beeld.
            .flex()
            .flex_col()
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
            .h(px(t::H_RIJ))
            .pl(px(t::PAD))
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
        let regels = regels.len();
        // Alleen de regels in beeld worden getekend: er kunnen er honderden zijn.
        let lijst = uniform_list(
            "oud-lijst",
            regels,
            cx.processor(|this, zichtbaar: std::ops::Range<usize>, window, cx| {
                let th = t::thema(window);
                let Some(tab) = this.tabs.get(this.actief) else { return Vec::new() };
                let regels = oud_regels(tab).into_iter().skip(zichtbaar.start).take(zichtbaar.len());
                regels.map(|regel| this.oud_rij(tab, regel, th, window, cx)).collect()
            }),
        )
        .track_scroll(&self.toetsen.oud_rol);
        div()
            .id("oud-blok")
            .role(Role::List)
            .aria_label(t("oude sessies", "old sessions"))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.lijst_toets(Lijst::Oud, e, window, cx)))
            .flex_none()
            .border_t(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(kop)
            .when(regels > 0, |d| d.child(lijst.h(px(t::H_RIJ * regels.min(OUD_ZICHTBAAR) as f32))))
    }

    fn oud_rij(&self, tab: &Tab, regel: OudRegel, th: &Thema, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let rij = || div().flex().items_center().w_full().h(px(t::H_RIJ)).hover(|d| d.bg(rgb(th.sel)));
        let plek = regel.rij(tab);
        let rij = match regel {
            OudRegel::Dag(dag, dicht) => rij()
                .id(SharedString::from(format!("dag-{dag}")))
                .role(Role::Button)
                .aria_label(dag.clone())
                .aria_expanded(!dicht)
                .pl(px(t::PAD))
                .text_size(px(t::KLEIN))
                .text_color(rgb(th.mute))
                .child(div().flex_1().child(dag.clone()))
                // Rechts, onder de + van de mappen in de sessielijst.
                .child(div().flex().justify_center().w(px(B_PLUS)).child(pijl(if dicht { PIJL_DICHT } else { PIJL_OPEN }, th)))
                .on_click(cx.listener(move |this, _, _, cx| this.wissel_dag(dag.clone(), cx))),
            OudRegel::Sessie(index) => {
                let oud = &tab.oud[index];
                rij()
                    .id(("hervat", index))
                    .role(Role::ListItem)
                    .aria_label(format!("{}, {}", oud.titel, oud.soort.woord()))
                    .gap(px(t::GAP))
                    .px(px(t::PAD))
                    .child(svg().data(oud.soort.icoon()).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
                    .child(div().flex_1().min_w_0().truncate().child(oud.titel.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.hervat(index, window, cx)))
            }
        };
        self.toetsen.maak(Lijst::Oud, &plek, rij, window, th, cx).into_any_element()
    }

    /// Een regel per soort, met het icoon van zijn merk in `ink`. Een klik start die soort in `map`;
    /// met `vervang` komt hij in de plaats van de sessie met dat id.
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
                    }));
                self.toetsen.regel(Lijst::Menu, soort.woord(), soort.woord(), regel, window, cx)
            })
            .collect()
    }

    /// Het menu van een twee-vingerklik op de + van een map: wat ik daar kan starten.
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
                        this.plus_menu = None;
                        cx.notify();
                    }))
                    .children(self.start_regels(Soort::ALLE.into_iter().filter(|s| s.beschikbaar()), map, None, th, window, cx))
                    .focus_trap("menu-focus", &self.toetsen.vak),
            ),
        )
        .with_priority(1)
    }

    /// Het menu van een twee-vingerklik op een sessie: hoe lang hij loopt, de andere soorten
    /// waardoor ik hem kan vervangen zolang ik er niets in typte, dan naam wijzigen, ongelezen (als hij idle is) en stoppen.
    pub(super) fn sessie_menu_vak(&self, id: usize, plek: Point<Pixels>, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.toetsen.begin(Lijst::Menu, None, window, cx);
        let sessie = self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id)?;
        let vak = |label: &'static str| div().id(label).flex().items_center().gap(px(t::GAP)).h(px(t::H_RIJ)).px(px(t::PAD));
        let info = |label: &'static str, waarde: String| {
            vak(label).child(div().flex_1().text_color(rgb(th.mute)).child(label)).child(waarde)
        };
        let titel = titel(sessie, cx);
        let soort = sessie.soort;
        // De regels in de volgorde waarin ze er staan: zo gaan de pijlen erdoorheen.
        let regel = |id: &'static str, icoon: &'static [u8], woord: &'static str| {
            let regel = vak(id).hover(|d| d.bg(rgb(th.sel))).child(actie_icoon(icoon, th)).child(woord);
            self.toetsen.regel(Lijst::Menu, id, woord, regel, window, cx)
        };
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
                this.sessie_menu = None;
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
                            this.sessie_menu = None;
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
