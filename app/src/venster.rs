use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::{
    base::input::{Input, InputEvent, InputState},
    prelude::FluentBuilder,
    *,
};

mod afsluiten;
mod bestandsboom;
mod eerste_start;
mod herstel;
mod kolom;
mod naar_laptop;
mod naamveld;
mod naast;
mod onderdelen;
mod poortenpaneel;
mod render_regel;
mod sessielijst;
mod soort;
#[cfg(feature = "schermafdruk")]
mod teststappen;
mod titelbalk;
mod toetsenbord;
mod volgen;

pub(crate) use afsluiten::{stop, stop_echt};
use bestandsboom::{BoomRegel, Gesleept, Item, Menu, lees_map};
#[cfg(feature = "schermafdruk")]
use bestandsboom::{Keuze, Sub};
use naamveld::{Doel, NaamVeld};
pub(crate) use onderdelen::{PIJL_DICHT, PIJL_OPEN, VINK, boog, knop_uit, knop_vak, lijn, menuvak, pijl, scheiding, tab_vak};
use crate::toegankelijk::{Bedien, knop, kruis, tekenknop};
use onderdelen::*;
use sessielijst::titel;
pub(crate) use toetsenbord::toetsen_van_venster;
use toetsenbord::{IN_KOLOM, Lijst, Rij, Toetsen};
pub(crate) use render_regel::RenderSleutel;
pub(crate) use soort::{Soort, is_id};
use soort::STARTCOMMANDO;

use crate::agents::{self, Agent};
use crate::antigravity;
use crate::artifacts::{self, Artifact};
use crate::bestandsicoon;
use crate::bewerk;
use crate::codex;
use crate::dialoog;
use crate::gebo;
use crate::gitpaneel::{self, GitPaneel};
use crate::herstart::Bewaard;
use crate::instellingen::{ToonBestanden, ToonGit, ToonPoorten};
use crate::laptop::{self, Weg};
use crate::openen::{NieuwProject, OpenProject, Openen, OpenenEvent};
use crate::oud::{self, Oud};
use crate::poorten;
use crate::status::{Gelezen, Lezer, Status};
use crate::taal::t;
use crate::terminal::{TerminalEvent, TerminalView};
use crate::thema::{self, Thema};

const GAP_KLEIN: f32 = 6.0;
pub(crate) const B_PLUS: f32 = 32.0;

const MIN_KOLOM: f32 = 200.0;
const MIN_TERMINAL: f32 = 240.0;
const GREEP: f32 = 4.0;
pub(crate) const KLEINST: Size<Pixels> = size(px(MIN_KOLOM + 2.0 * MIN_TERMINAL), px(400.0));

const STATUS_ELKE: Duration = Duration::from_millis(500);
const START_DUUR: Duration = Duration::from_secs(3);
const POORTEN_ELKE: Duration = Duration::from_secs(2);
const KAARTJE_DUUR: Duration = Duration::from_secs(5);
const PLAATJE_ELKE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq)]
enum Stand {
    Sessies,
    Bestanden,
}

#[derive(Clone, Copy)]
enum Rand {
    Kolom,
    Git,
    Naast,
}

struct Sessie {
    id: usize,
    soort: Soort,
    map: PathBuf,
    terminal: Entity<TerminalView>,
    status: Status,
    gewerkt: bool,
    opgestart: bool,
    gestart: Instant,
    loopt: bool,
    agents: Vec<Agent>,
    agents_open: Option<bool>,
    naam: Option<String>,
    gesprek: Option<String>,
    laptop: Option<Weg>,
    klaarzetten: bool,
    onderweg: bool,
}

struct Tab {
    root: PathBuf,
    sessies: Vec<Sessie>,
    gekozen: usize,
    naast: Option<usize>,
    naast_links: bool,
    deel: f32,
    open: HashMap<PathBuf, Vec<Item>>,
    bestand: Option<PathBuf>,
    oud: Vec<Oud>,
    oud_open: bool,
    oud_dicht: HashSet<String>,
    git: Entity<GitPaneel>,
    plakken: Vec<PathBuf>,
}

impl Tab {
    fn new(root: PathBuf, git: Entity<GitPaneel>) -> Self {
        let open = HashMap::from([(root.clone(), lees_map(&root))]);
        Self { root, sessies: Vec::new(), gekozen: 0, naast: None, naast_links: false, deel: 0.5, open, bestand: None, oud: Vec::new(), oud_open: false, oud_dicht: HashSet::new(), git, plakken: Vec::new() }
    }

    fn ververs(&mut self) {
        self.open.retain(|map, _| map.is_dir());
        for (map, items) in &mut self.open {
            *items = lees_map(map);
        }
    }
}

pub struct Jera {
    tabs: Vec<Tab>,
    actief: usize,
    stand: Stand,
    git_open: bool,
    b_kolom: Option<f32>,
    b_git: Option<f32>,
    rand_gesleept: bool,
    volgende_id: usize,
    menu: Option<Menu>,
    sessie_menu: Option<(usize, Point<Pixels>)>,
    plus_menu: Option<(PathBuf, Point<Pixels>)>,
    sluiten: Option<PathBuf>,
    stoppen: bool,
    start: eerste_start::Start,
    venstertitel: String,
    tabs_rol: ScrollHandle,
    tabs_voor: (usize, usize, Pixels, Pixels),
    naam_veld: Option<NaamVeld>,
    openen: Entity<Openen>,
    openen_open: bool,
    poorten: poorten::Stand,
    poorten_open: bool,
    plaatjes: HashMap<String, Arc<RenderImage>>,
    artifacts: HashMap<String, Vec<Artifact>>,
    laptop_standen: Option<HashMap<String, Gelezen>>,
    sleep_map: Option<PathBuf>,
    gekopieerd: Vec<String>,
    kaartje_weg: Option<Task<()>>,
    bewaard: Option<Bewaard>,
    afsluiten: bool,
    dock_getal: Option<usize>,
    render: Entity<render_regel::RenderRegel>,
    buiten: sessielijst::VanBuiten,
    toetsen: Toetsen,
}

impl Jera {
    fn sessies(&self) -> impl Iterator<Item = &Sessie> {
        self.tabs.iter().flat_map(|tab| &tab.sessies)
    }

    fn sessie(&self, id: usize) -> Option<&Sessie> {
        self.sessies().find(|s| s.id == id)
    }

    fn sessie_mut(&mut self, id: usize) -> Option<&mut Sessie> {
        self.tabs.iter_mut().flat_map(|tab| &mut tab.sessies).find(|s| s.id == id)
    }
}

impl Jera {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let openen = cx.new(|cx| Openen::new(window, cx));
        cx.observe(&openen, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&openen, window, |this, _, event, window, cx| match event {
            OpenenEvent::Gekozen(map) => {
                this.openen_open = false;
                let thuis = crate::thuis();
                match this.tabs.iter().position(|tab| map.starts_with(&tab.root) && (tab.root != thuis || *map == thuis)) {
                    Some(index) => {
                        this.actief = index;
                        this.focus(window, cx);
                    }
                    None => this.start(map.clone(), window, cx),
                }
                cx.notify();
            }
            OpenenEvent::AndereMap => {
                this.openen_open = false;
                this.kies_map(window, cx);
            }
            OpenenEvent::Terminal { naam, commando } => {
                this.openen_open = false;
                let map = this.tabs.get(this.actief).map_or_else(crate::thuis, |tab| tab.root.clone());
                let commando = format!("echo '$ {naam}'; {commando} || read -r");
                this.voeg_sessie_toe(map, Soort::Terminal, &commando, None, window, cx).naam = Some(naam.to_string());
            }
            OpenenEvent::Sluit => {
                this.openen_open = false;
                this.focus(window, cx);
                cx.notify();
            }
        })
        .detach();
        Self::volg_afsluiten(window, cx);
        Self::volg_start(window, cx);
        let (b_kolom, b_git) = crate::instellingen::breedtes();
        Self {
            tabs: Vec::new(),
            actief: 0,
            stand: Stand::Sessies,
            git_open: false,
            b_kolom,
            b_git,
            rand_gesleept: false,
            volgende_id: 0,
            menu: None,
            sessie_menu: None,
            plus_menu: None,
            sluiten: None,
            stoppen: false,
            start: eerste_start::Start::default(),
            venstertitel: String::new(),
            tabs_rol: ScrollHandle::new(),
            tabs_voor: Default::default(),
            naam_veld: None,
            openen,
            openen_open: false,
            poorten: poorten::Stand::default(),
            poorten_open: false,
            plaatjes: HashMap::new(),
            artifacts: HashMap::new(),
            laptop_standen: None,
            sleep_map: None,
            gekopieerd: Vec::new(),
            kaartje_weg: None,
            bewaard: None,
            afsluiten: false,
            dock_getal: None,
            render: cx.new(|cx| render_regel::RenderRegel::new(window, cx)),
            buiten: sessielijst::VanBuiten::volg(cx),
            toetsen: Toetsen::new(window, cx),
        }
    }

    pub fn toon_openen(&mut self, nieuw: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !nieuw && self.wacht_met_openen() {
            return;
        }
        self.openen.update(cx, |openen, cx| openen.toon(nieuw, window, cx));
        self.openen_open = true;
        cx.notify();
    }

    pub fn start(&mut self, map: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.start_soort(map, Soort::Claude, window, cx);
    }

    fn start_soort(&mut self, map: PathBuf, soort: Soort, window: &mut Window, cx: &mut Context<Self>) {
        self.start_met(map, soort, &soort.commando(None), window, cx);
    }

    fn start_met(&mut self, map: PathBuf, soort: Soort, commando: &str, window: &mut Window, cx: &mut Context<Self>) {
        let root = repo_root(&map);
        if root != crate::thuis() {
            crate::openen::onthoud(&root);
        }
        let nieuwe_tab = !self.tabs.iter().any(|tab| tab.root == root);
        self.voeg_sessie_toe(map, soort, commando, None, window, cx);
        if nieuwe_tab {
            self.koppel_laptop(Some(&root), window, cx);
            self.tabs[self.actief].gekozen = 0;
            self.focus(window, cx);
        }
    }

    fn voeg_sessie_toe(&mut self, map: PathBuf, soort: Soort, commando: &str, laptop: Option<Weg>, window: &mut Window, cx: &mut Context<Self>) -> &mut Sessie {
        let root = repo_root(&map);
        let id = self.volgende_id;
        self.volgende_id += 1;
        let terminal = Self::maak_terminal(id, map.clone(), commando, cx);

        let index = self.tab_van(root, cx);
        let tab = &mut self.tabs[index];
        tab.sessies.push(Sessie {
            id,
            soort,
            map,
            terminal,
            status: Status::Bezig,
            gewerkt: false,
            opgestart: false,
            gestart: Instant::now(),
            loopt: false,
            agents: Vec::new(),
            agents_open: None,
            naam: None,
            gesprek: None,
            laptop,
            klaarzetten: false,
            onderweg: false,
        });
        tab.gekozen = tab.sessies.len() - 1;
        self.actief = index;
        self.stand = Stand::Sessies;
        self.focus(window, cx);
        cx.notify();
        let tab = &mut self.tabs[index];
        &mut tab.sessies[tab.gekozen]
    }

    fn tab_van(&mut self, root: PathBuf, cx: &mut Context<Self>) -> usize {
        if let Some(index) = self.tabs.iter().position(|tab| tab.root == root) {
            return index;
        }
        let git = cx.new(|cx| {
            let mut git = GitPaneel::new(root.clone(), cx);
            git.ververs(cx);
            git
        });
        self.tabs.push(Tab::new(root.clone(), git));
        self.laad_oud(root, cx);
        self.tabs.len() - 1
    }

    fn maak_terminal(id: usize, map: PathBuf, commando: &str, cx: &mut Context<Self>) -> Entity<TerminalView> {
        let terminal = cx.new(|cx| TerminalView::new(map, commando, cx));
        cx.subscribe(&terminal, move |this, terminal, event, cx| match event {
            TerminalEvent::Titel => cx.notify(),
            TerminalEvent::Gestart => {
                if let Some(sessie) = this.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id && s.terminal == terminal) {
                    (sessie.gestart, sessie.opgestart, sessie.gewerkt) = (Instant::now(), false, false);
                    sessie.status = Status::Bezig;
                    cx.notify();
                }
            }
            TerminalEvent::Einde => {}
            TerminalEvent::Gestopt => {
                let sessie = this.sessie(id);
                if sessie.is_some_and(|s| s.terminal == terminal && !s.onderweg) {
                    this.verwijder(id, cx);
                }
            }
        })
        .detach();
        terminal
    }

    fn open_thuis(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let thuis = crate::thuis();
        match self.tabs.iter().position(|tab| tab.root == thuis && !tab.sessies.is_empty()) {
            Some(index) => {
                self.actief = index;
                self.focus(window, cx);
                cx.notify();
            }
            None => self.start(thuis, window, cx),
        }
    }

    pub fn gekozen_terminal(&self) -> Option<&Entity<TerminalView>> {
        let tab = self.tabs.get(self.actief)?;
        Some(&tab.sessies.get(tab.gekozen)?.terminal)
    }

    fn gekozen_id(&self) -> Option<usize> {
        let tab = self.tabs.get(self.actief)?;
        Some(tab.sessies.get(tab.gekozen)?.id)
    }

    fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.openen_open {
            return;
        }
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            if let Some(sessie) = tab.sessies.get_mut(tab.gekozen) {
                if sessie.status == Status::NetKlaar {
                    sessie.status = Status::Idle;
                }
            }
        }
        if let Some(terminal) = self.hulp_terminal().or(self.gekozen_terminal()) {
            let focus = terminal.read(cx).focus.clone();
            dialoog::geef_focus(&focus, window, cx);
        } else {
            dialoog::geef_focus(&self.toetsen.venster, window, cx);
        }
    }

    fn verwijder(&mut self, id: usize, cx: &mut Context<Self>) {
        self.sessie_menu.take_if(|(van, _)| *van == id);
        for index in 0..self.tabs.len() {
            let tab = &mut self.tabs[index];
            let Some(pos) = tab.sessies.iter().position(|s| s.id == id) else { continue };
            let root = tab.root.clone();
            self.laad_oud(root, cx);
            let tab = &mut self.tabs[index];
            let ernaast = tab.naast_sessie().filter(|s| pos == tab.gekozen || s.id == id).map(|s| s.id);
            tab.sessies.remove(pos);
            if ernaast.is_some() {
                tab.naast = None;
            }
            if let Some(plek) = tab.sessies.iter().position(|s| pos == tab.gekozen && Some(s.id) == ernaast) {
                tab.gekozen = plek;
            } else if tab.gekozen > pos || tab.gekozen >= tab.sessies.len() {
                tab.gekozen = tab.gekozen.saturating_sub(1);
            }
            break;
        }
        cx.notify();
    }

    fn stop_sessie(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        if let Some(sessie) = self.sessie(id) {
            self.ruim_op(sessie, cx);
            sessie.terminal.read(cx).stop();
        }
        self.verwijder(id, cx);
        self.focus(window, cx);
    }

    fn vervang_sessie(&mut self, id: usize, soort: Soort, window: &mut Window, cx: &mut Context<Self>) {
        let Some(map) = self.sessie(id).map(|s| s.map.clone()) else { return };
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            if let Some(plek) = tab.naast_sessie().filter(|s| s.id == id).and_then(|s| tab.sessies.iter().position(|ander| ander.id == s.id)) {
                tab.kies(plek);
            }
        }
        self.start_soort(map, soort, window, cx);
        let tab = &mut self.tabs[self.actief];
        let Some(plek) = tab.sessies.iter().position(|s| s.id == id) else { return };
        let oud = tab.sessies.swap_remove(plek);
        tab.gekozen = plek;
        let root = tab.root.clone();
        self.ruim_op(&oud, cx);
        oud.terminal.read(cx).stop();
        self.laad_oud(root, cx);
    }

    fn sluit_tab(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.root == root) else { return };
        let vragen = self.sluiten.is_none() && !self.tabs[index].sessies.is_empty();
        if vragen {
            self.sluiten = Some(root);
            cx.notify();
            return;
        }
        self.sluiten = None;
        let tab = self.tabs.remove(index);
        for sessie in &tab.sessies {
            self.ruim_op(sessie, cx);
            sessie.terminal.read(cx).stop();
        }
        if self.actief > index || self.actief >= self.tabs.len() {
            self.actief = self.actief.saturating_sub(1);
        }
        self.focus(window, cx);
        cx.notify();
    }

    fn kies_map(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paden = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paden))) = paden.await else { return };
            let Some(map) = paden.into_iter().next() else { return };
            let m = map.clone();
            let mag = cx.background_executor().spawn(async move { crate::openen::toegang(&m) }).await;
            let _ = this.update_in(cx, |this, window, cx| match mag {
                Ok(()) => this.start(map, window, cx),
                Err(fout) => drop(window.prompt(PromptLevel::Warning, &naam(&map), Some(&fout), &["OK"], cx)),
            });
        })
        .detach();
    }
}

impl Render for Jera {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = thema::thema(window);
        let vraagt = self.niet_klaar().next().is_some();
        self.stoppen &= vraagt;
        self.volg_boven(window, cx);
        self.zet_venstertitel(window);
        let b_kolom = self.kolom_breedte(window);
        let werkvlak = self.werkvlak(th, cx);
        self.houd_tab_in_beeld(window);
        let root = self.tabs.get(self.actief).map(|tab| tab.root.clone());
        let toevoegen = root.as_ref().map(|root| {
            let links = if self.stand == Stand::Bestanden { b_kolom } else { 0.0 };
            toevoegen_vlak(self.sleep_doel(root), th).left(px(links))
        });
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(th.bg))
            .capture_any_mouse_up(cx.listener(|this, _, _, cx| this.bewaar_breedtes(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.bewaar_breedtes(cx)))
            .track_focus(&self.toetsen.venster)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .text_color(rgb(th.ink))
            .font_family(thema::LETTER)
            .text_size(px(thema::TEKST))
            .line_height(relative(thema::REGEL))
            .whitespace_nowrap()
            .child(self.titelbalk(th, window, cx))
            .child(
                div()
                    .id("inhoud")
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .on_drag_move::<ExternalPaths>(cx.listener(|this, _, _, cx| {
                        this.sleep_map = None;
                        cx.notify();
                    }))
                    .on_drag_move::<Rand>(cx.listener(|this, e: &DragMoveEvent<Rand>, window, cx| {
                        let rand = *e.drag(cx);
                        this.versleep(rand, e.event.position.x, e.bounds, window, cx);
                    }))
                    .when_some(root, |d, root| {
                        d.on_drop::<ExternalPaths>(cx.listener(move |this, paden: &ExternalPaths, _, cx| {
                            this.plak_in(paden.paths().to_vec(), root.clone(), true, cx)
                        }))
                    })
                    .child(self.kolom(b_kolom, th, window, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(self.render_regel(th, cx))
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .min_h_0()
                                    .child(werkvlak)
                                    .children(self.rechts(th, window, cx)),
                            )
                            .child(self.statusbalk(th, cx)),
                    )
                    .child(greep("rand-kolom", Rand::Kolom, th, cx).left(px(b_kolom - GREEP)))
                    .children(toevoegen),
            )
            .when(self.poorten_open, |d| d.child(self.lade(th, cx)))
            .children(self.menu.as_ref().map(|menu| self.menu_vak(menu, th, window, cx)))
            .children(self.sessie_menu.and_then(|(id, plek)| self.sessie_menu_vak(id, plek, th, window, cx)))
            .children(self.plus_menu.as_ref().map(|(map, plek)| self.plus_menu_vak(map, *plek, th, window, cx)))
            .children(self.vraag(th, cx))
            .when(self.openen_open, |d| {
                d.child(deferred(self.openen.update(cx, |openen, cx| openen.achter(cx))).with_priority(1))
            })
    }
}

impl Jera {
    fn zet_venstertitel(&mut self, window: &mut Window) {
        let Some(titel) = self.tabs.get(self.actief).map(|tab| naam(&tab.root)) else { return };
        if self.venstertitel != titel {
            window.set_window_title(&titel);
            self.venstertitel = titel;
        }
    }

    fn houd_tab_in_beeld(&mut self, window: &mut Window) {
        let voor = (self.actief, self.tabs.len(), window.viewport_size().width, self.tabs_rol.bounds().size.width);
        if std::mem::replace(&mut self.tabs_voor, voor) != voor {
            self.rol_naar_tab();
            window.request_animation_frame();
        }
    }

    fn werkvlak(&self, th: &Thema, cx: &mut Context<Self>) -> Div {
        let vlak = div().flex().flex_1().min_w_0();
        if let Some(lijst) = self.eerste_start(th, cx) {
            return vlak.child(lijst);
        }
        let Some(tab) = self.tabs.get(self.actief) else { return vlak };
        if let Some(panelen) = self.panelen(tab, th, cx) {
            return vlak.child(panelen);
        }
        let root = tab.root.clone();
        let start = knop(th, "leeg-sessie", t("Sessie starten", "Start session"))
            .on_click(cx.listener(move |this, _, window, cx| this.start(root.clone(), window, cx)));
        vlak.child(lege_staat(th, t("Geen sessies.", "No sessions."), start))
    }

    fn sleep_doel(&self, root: &Path) -> String {
        match self.sleep_map.as_ref().and_then(|map| map.strip_prefix(root).ok()) {
            Some(rest) if !rest.as_os_str().is_empty() => format!("{}/{}/", naam(root), rest.display()),
            _ => format!("{}/", naam(root)),
        }
    }

    fn rechts(&self, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let git = self.tabs.get(self.actief).filter(|_| self.git_open).map(|tab| tab.git.clone())?;
        let breed = self.git_breedte(&git, window, cx);
        Some(
            div()
                .relative()
                .flex_none()
                .w(px(breed + thema::LIJN))
                .h_full()
                .border_l(px(thema::LIJN))
                .border_color(rgb(th.line))
                .child(git)
                .child(greep("rand-git", Rand::Git, th, cx).left(px(-GREEP))),
        )
    }

    fn kolom_breedte(&self, window: &Window) -> f32 {
        let ruimte = f32::from(window.viewport_size().width) - self.min_terminals();
        begrens(self.b_kolom.unwrap_or(thema::B_KOLOM), MIN_KOLOM, ruimte)
    }

    fn min_terminals(&self) -> f32 {
        let twee = self.tabs.get(self.actief).is_some_and(|tab| tab.naast_sessie().is_some());
        if twee { 2.0 * MIN_TERMINAL } else { MIN_TERMINAL }
    }

    fn git_breedte(&self, git: &Entity<GitPaneel>, window: &Window, cx: &App) -> f32 {
        let vanzelf = git.read(cx).breedte();
        let ruimte = f32::from(window.viewport_size().width) - self.kolom_breedte(window) - self.min_terminals();
        begrens(self.b_git.unwrap_or(vanzelf), gitpaneel::SMALST, ruimte)
    }

    fn versleep(&mut self, rand: Rand, x: Pixels, vak: Bounds<Pixels>, window: &Window, cx: &mut Context<Self>) {
        match rand {
            Rand::Kolom => {
                self.b_kolom = Some(f32::from(x - vak.left()).round());
                self.b_kolom = Some(self.kolom_breedte(window));
            }
            Rand::Git => {
                let Some(git) = self.tabs.get(self.actief).map(|tab| tab.git.clone()) else { return };
                self.b_git = Some(f32::from(vak.right() - x).round());
                self.b_git = Some(self.git_breedte(&git, window, cx));
            }
            Rand::Naast => return,
        }
        self.rand_gesleept = true;
        cx.notify();
    }

    fn bewaar_breedtes(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.rand_gesleept) {
            crate::instellingen::bewaar_breedtes(self.b_kolom, self.b_git);
            cx.notify();
        }
    }

    fn statusbalk(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let teller = self.teller(th, cx);
        let bezig = self.niet_klaar().count();
        div().flex_none().border_t(px(thema::LIJN)).border_color(rgb(th.line)).child(
            div()
                .flex()
                .h(px(thema::H_RIJ))
                .child(div().flex_1().min_w_0().child(crate::update::regel::UpdateRegel(bezig)))
                .when_some(teller, |d, teller| d.child(lijn(th)).child(teller)),
        )
    }
}

fn begrens(breed: f32, smalst: f32, ruimte: f32) -> f32 {
    breed.min(ruimte).max(smalst)
}

fn greep(id: &'static str, rand: Rand, th: &Thema, cx: &mut Context<Jera>) -> Stateful<Div> {
    let naam = match rand {
        Rand::Kolom => t("breedte van de linkerkolom", "width of the left column"),
        Rand::Git => t("breedte van git", "width of git"),
        Rand::Naast => t("verdeling van de terminals", "split between the terminals"),
    };
    div()
        .id(id)
        .role(Role::Splitter)
        .aria_label(naam)
        .aria_orientation(Orientation::Vertical)
        .bereikbaar(th)
        .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| this.rand_toets(rand, e, window, cx)))
        .absolute()
        .top_0()
        .w(px(2.0 * GREEP))
        .h_full()
        .block_mouse_except_scroll()
        .cursor_col_resize()
        .on_drag(rand, |_, _, _, cx| cx.new(|_| Empty))
}

fn toevoegen_vlak(doel: String, th: &Thema) -> Stateful<Div> {
    div()
        .id("toevoegen")
        .absolute()
        .inset_0()
        .p(px(8.0))
        .invisible()
        .drag_over::<ExternalPaths>(|d, _, _, _| d.visible())
        .child(
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(thema::GAP))
                .bg(rgba((th.bar << 8) | 0xE6))
                .border(px(thema::LIJN))
                .border_dashed()
                .border_color(rgb(th.accent))
                .child(svg().data(NIEUW).size(px(thema::ICOON)).text_color(rgb(th.accent)))
                .child(t("bestand toevoegen", "add file"))
                .child(div().text_color(rgb(th.mute)).child(doel)),
        )
}

fn lege_staat(th: &Thema, regel: &'static str, knop: impl IntoElement) -> impl IntoElement {
    div()
        .id("leeg")
        .role(Role::Group)
        .aria_label(regel)
        .flex()
        .flex_col()
        .items_start()
        .gap(px(thema::PAD))
        .p(px(thema::PAD))
        .text_color(rgb(th.mute))
        .child(regel)
        .child(knop)
}

pub(crate) fn naam(map: &Path) -> String {
    map.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| map.display().to_string())
}

fn repo_root(map: &Path) -> PathBuf {
    for hoger in map.ancestors() {
        let git = hoger.join(".git");
        if git.is_dir() {
            return hoger.to_path_buf();
        }
        let Some(wijst) = std::fs::read_to_string(&git).ok().and_then(|t| Some(hoger.join(t.strip_prefix("gitdir:")?.trim()))) else {
            continue;
        };
        let Ok(deelt) = std::fs::read_to_string(wijst.join("commondir")) else { return hoger.to_path_buf() };
        let gedeeld = wijst.join(deelt.trim());
        let gedeeld = std::fs::canonicalize(&gedeeld).unwrap_or(gedeeld);
        return match gedeeld.file_name() {
            Some(naam) if naam == ".git" => gedeeld.parent().map(Path::to_path_buf).unwrap_or(gedeeld),
            _ => gedeeld,
        };
    }
    map.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::repo_root;

    #[test]
    fn hoofdmap_van_repo_en_worktree() {
        let map = std::env::temp_dir().join(format!("jera-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        std::fs::create_dir_all(map.join("repo/diep")).unwrap();
        std::fs::create_dir_all(map.join("los")).unwrap();
        let map = std::fs::canonicalize(map).unwrap();
        let git = |args: &[&str]| assert!(crate::programma::git().arg("-C").arg(map.join("repo")).args(args).output().unwrap().status.success());
        git(&["init", "-q"]);
        git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "a"]);
        git(&["worktree", "add", "-q", "../boom"]);
        assert_eq!(repo_root(&map.join("repo/diep")), map.join("repo"));
        assert_eq!(repo_root(&map.join("boom")), map.join("repo"));
        assert_eq!(repo_root(&map.join("los")), map.join("los"));
        std::fs::remove_dir_all(map).unwrap();
    }
}
