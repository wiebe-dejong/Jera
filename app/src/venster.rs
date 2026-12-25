//! Het venster: tabs in de titelbalk, de linkerkolom, de Render-regel, de terminal en het git-paneel.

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
use bestandsboom::{Gesleept, Item, Menu, kort_pad, lees_map};
#[cfg(feature = "schermafdruk")]
use bestandsboom::{Keuze, Sub};
use naamveld::{Doel, NaamVeld};
pub(crate) use onderdelen::{Bereikbaar, PIJL_DICHT, PIJL_OPEN, VINK, boog, knop, knop_uit, knop_vak, lijn, menuvak, pijl, scheiding, tab_vak, tekenknop};
use onderdelen::*;
use sessielijst::titel;
use toetsenbord::{IN_KOLOM, Lijst, Rij, Toetsen, WisselTerminal};
pub(crate) use render_regel::RenderSleutel;
pub(crate) use soort::{Soort, is_id};
use soort::STARTCOMMANDO;

use crate::agents::{self, Agent};
use crate::antigravity;
use crate::artifacts::{self, Artifact};
use crate::bestandsicoon;
use crate::bewerk;
use crate::codex;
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
use crate::thema::{self as t, Thema};

/// Tussen een pijl, icoon of woord en wat ernaast staat: krapper dan `GAP`.
const GAP_KLEIN: f32 = 6.0;
/// De breedte van de + rechts in een regel. Het pijltje van een dag in oud staat eronder.
const B_PLUS: f32 = 32.0;

/// Smaller kan de linkerkolom niet.
const MIN_KOLOM: f32 = 200.0;
/// Zoveel blijft er voor de terminal over als ik de panelen ernaast breder sleep.
const MIN_TERMINAL: f32 = 240.0;
/// Zoveel aan elke kant van de lijn naast een paneel pakt de muis hem vast.
const GREEP: f32 = 4.0;
/// Kleiner wordt het venster niet: de linkerkolom op zijn smalst met twee terminals ernaast.
pub(crate) const KLEINST: Size<Pixels> = size(px(MIN_KOLOM + 2.0 * MIN_TERMINAL), px(400.0));

/// Zo vaak leest Jera de sessiebestanden.
const STATUS_ELKE: Duration = Duration::from_millis(500);
/// Zonder sessiebestand na deze tijd staat Claude Code op een scherm bij de start, zoals
/// de vraag of ik de map vertrouw. Daarvoor is het nog aan het starten.
const START_DUUR: Duration = Duration::from_secs(3);
/// Zo vaak leest Jera de poorten en agent-browsers.
const POORTEN_ELKE: Duration = Duration::from_secs(2);
/// Zo lang staat het kaartje met het gekopieerde pad in de kolom.
const KAARTJE_DUUR: Duration = Duration::from_secs(5);
/// Zolang het paneel open is, komt er zo vaak een nieuw plaatje van elke agent-browser.
const PLAATJE_ELKE: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, PartialEq)]
enum Stand {
    Sessies,
    Bestanden,
}

/// De lijn naast een paneel, die ik versleep.
#[derive(Clone, Copy)]
enum Rand {
    Kolom,
    Git,
    /// Tussen de twee terminals.
    Naast,
}

struct Sessie {
    id: usize,
    soort: Soort,
    map: PathBuf,
    terminal: Entity<TerminalView>,
    status: Status,
    /// Claude heeft gewerkt sinds de laatste keer dat het klaar was.
    gewerkt: bool,
    /// Claude was een keer klaar. Daarvoor is het bezig met opstarten, en dat is geen werk.
    opgestart: bool,
    gestart: Instant,
    /// De sessie is klaar, maar er loopt nog iets dat met haar stopt: een programma in een gewone
    /// terminal, of een commando van Claude op de achtergrond.
    loopt: bool,
    agents: Vec<Agent>,
    /// Agents onder de sessieregel open of dicht. Zolang ik niets koos, is alleen de gekozen sessie open.
    agents_open: Option<bool>,
    /// De naam die ik de sessie gaf, in plaats van de titel van Claude.
    naam: Option<String>,
    /// Het id van het gesprek dat er nu in loopt, zie `zet_gesprekken`. Leeg zolang er geen is.
    gesprek: Option<String>,
    /// De sessie draait op de laptop; de terminal kijkt mee.
    laptop: Option<Weg>,
    /// De code gaat alvast naar de laptop; de sessie werkt hier nog door.
    klaarzetten: bool,
    /// De sessie gaat nu naar de laptop of komt terug.
    onderweg: bool,
}

/// Eén tab per git-repo. Een map zonder git is zijn eigen tab.
struct Tab {
    root: PathBuf,
    sessies: Vec<Sessie>,
    gekozen: usize,
    /// De sessie in de tweede terminal, en of die links van de gekozen staat, zie `naast.rs`.
    naast: Option<usize>,
    naast_links: bool,
    /// Het deel van de breedte voor de linker terminal.
    deel: f32,
    /// De mappen die openstaan in Bestanden, met wat erin staat. De hoofdmap staat eerst open.
    open: HashMap<PathBuf, Vec<Item>>,
    /// Het bestand dat ik het laatst heb geopend.
    bestand: Option<PathBuf>,
    /// De oude sessies, of het blok oud openstaat en welke dagen erin dicht zijn.
    oud: Vec<Oud>,
    oud_open: bool,
    oud_dicht: HashSet<String>,
    git: Entity<GitPaneel>,
    /// De mappen waarin nu geplakt wordt, een keer per keer plakken.
    plakken: Vec<PathBuf>,
}

impl Tab {
    fn new(root: PathBuf, git: Entity<GitPaneel>) -> Self {
        let open = HashMap::from([(root.clone(), lees_map(&root))]);
        Self { root, sessies: Vec::new(), gekozen: 0, naast: None, naast_links: false, deel: 0.5, open, bestand: None, oud: Vec::new(), oud_open: false, oud_dicht: HashSet::new(), git, plakken: Vec::new() }
    }

    /// Leest de open mappen opnieuw. Een map die er niet meer is, gaat dicht.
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
    /// De breedtes die ik sleepte. Leeg: zoals ze vanzelf zijn.
    b_kolom: Option<f32>,
    b_git: Option<f32>,
    /// Ik versleep nu een rand; bij het loslaten worden de breedtes bewaard.
    rand_gesleept: bool,
    volgende_id: usize,
    menu: Option<Menu>,
    /// Het menu van een twee-vingerklik op de sessie met dit id, op die plek.
    sessie_menu: Option<(usize, Point<Pixels>)>,
    /// Het menu van een twee-vingerklik op de + van deze map, op die plek.
    plus_menu: Option<(PathBuf, Point<Pixels>)>,
    /// De tab met deze hoofdmap wacht op het antwoord of hij dicht mag.
    sluiten: Option<PathBuf>,
    /// Jera wacht op het antwoord of het mag stoppen.
    stoppen: bool,
    /// Wat er ontbreekt, voor de lijst van de eerste start.
    start: eerste_start::Start,
    /// Hoe ver de tabs in de titelbalk geschoven zijn, en voor welke tab, hoeveel tabs en welke breedtes.
    tabs_rol: ScrollHandle,
    tabs_voor: (usize, usize, Pixels, Pixels),
    naam_veld: Option<NaamVeld>,
    openen: Entity<Openen>,
    openen_open: bool,
    /// De poorten en agent-browsers van de hele computer, en of hun paneel openstaat.
    poorten: poorten::Stand,
    poorten_open: bool,
    /// Het laatste plaatje van elke agent-browser.
    plaatjes: HashMap<String, Arc<RenderImage>>,
    /// Per sessie-id de artifacts die de sessie publiceerde.
    artifacts: HashMap<String, Vec<Artifact>>,
    /// De stand van de sessies op de laptop. Leeg als hij niet bereikbaar is.
    laptop_standen: Option<HashMap<String, Gelezen>>,
    /// De map in de sessielijst waar ik een bestand uit Finder boven sleep. Anders is het de hoofdmap.
    sleep_map: Option<PathBuf>,
    /// De paden die net op het klembord kwamen door een bestand uit Finder, voor het kaartje in de kolom.
    gekopieerd: Vec<String>,
    /// Haalt het kaartje weg. Leeg zolang de muis erop staat.
    kaartje_weg: Option<Task<()>>,
    /// De tabs en sessies zoals ze het laatst bewaard zijn.
    bewaard: Option<Bewaard>,
    /// Jera sluit af: wat er nu nog stopt, blijft in het bestand staan.
    afsluiten: bool,
    /// Het getal dat nu op het Dock-icoon staat.
    dock_getal: Option<usize>,
    /// De services van het project bij Render.
    render: Entity<render_regel::RenderRegel>,
    /// De Claude-sessies buiten deze Jera, en het overnemen ervan.
    buiten: sessielijst::VanBuiten,
    toetsen: Toetsen,
}

impl Jera {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let openen = cx.new(|cx| Openen::new(window, cx));
        cx.observe(&openen, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&openen, window, |this, _, event, window, cx| match event {
            OpenenEvent::Gekozen(map) => {
                this.openen_open = false;
                // Elke map ligt onder de thuismap: de tab daarvan telt alleen voor de thuismap zelf.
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
                // Mislukt het, dan blijft de melding staan tot een Enter.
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

    /// Opent het scherm Openen, met een naamveld als het om een nieuw project gaat.
    pub fn toon_openen(&mut self, nieuw: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !nieuw && self.wacht_met_openen() {
            return;
        }
        self.openen.update(cx, |openen, cx| openen.toon(nieuw, window, cx));
        self.openen_open = true;
        cx.notify();
    }

    /// Start een sessie in `map`, in de tab van zijn repo.
    pub fn start(&mut self, map: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.start_soort(map, Soort::Claude, window, cx);
    }

    /// Start in `map` een sessie van deze soort.
    fn start_soort(&mut self, map: PathBuf, soort: Soort, window: &mut Window, cx: &mut Context<Self>) {
        self.start_met(map, soort, &soort.commando(None), window, cx);
    }

    fn start_met(&mut self, map: PathBuf, soort: Soort, commando: &str, window: &mut Window, cx: &mut Context<Self>) {
        let root = repo_root(&map);
        // De thuismap heeft haar eigen tab en staat niet bij de recente mappen.
        if root != crate::thuis() {
            crate::openen::onthoud(&root);
        }
        let nieuwe_tab = !self.tabs.iter().any(|tab| tab.root == root);
        self.voeg_sessie_toe(map, soort, commando, None, window, cx);
        // Wat er van deze map nog op de laptop staat, komt erbij; de nieuwe sessie blijft gekozen.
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

    /// De plek van de tab met deze hoofdmap. Is die er niet, dan komt hij erbij.
    fn tab_van(&mut self, root: PathBuf, cx: &mut Context<Self>) -> usize {
        if let Some(index) = self.tabs.iter().position(|tab| tab.root == root) {
            return index;
        }
        // De branches staan klaar voordat ik het git-paneel open.
        let git = cx.new(|cx| {
            let mut git = GitPaneel::new(root.clone());
            git.ververs(cx);
            git
        });
        self.tabs.push(Tab::new(root.clone(), git));
        self.laad_oud(root, cx);
        self.tabs.len() - 1
    }

    /// De terminal van sessie `id`. Stopt hij, dan gaat de sessie weg, tenzij ze intussen een andere
    /// terminal heeft of onderweg is van of naar de laptop.
    fn maak_terminal(id: usize, map: PathBuf, commando: &str, cx: &mut Context<Self>) -> Entity<TerminalView> {
        let terminal = cx.new(|cx| TerminalView::new(map, commando, cx));
        cx.subscribe(&terminal, move |this, terminal, event, cx| match event {
            TerminalEvent::Titel => cx.notify(),
            // Het programma start weer op, zoals bij een nieuwe sessie.
            TerminalEvent::Gestart => {
                if let Some(sessie) = this.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id && s.terminal == terminal) {
                    (sessie.gestart, sessie.opgestart, sessie.gewerkt) = (Instant::now(), false, false);
                    sessie.status = Status::Bezig;
                    cx.notify();
                }
            }
            TerminalEvent::Einde => {}
            TerminalEvent::Gestopt => {
                let sessie = this.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id);
                if sessie.is_some_and(|s| s.terminal == terminal && !s.onderweg) {
                    this.verwijder(id, cx);
                }
            }
        })
        .detach();
        terminal
    }

    /// De Jera-sessie: Claude in de thuismap, voor de hele computer. Draait ze al, dan gaat
    /// Jera naar haar tab; anders start ze.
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

    /// Geeft de gekozen sessie de focus. Was die net klaar, dan heb ik hem nu gezien.
    fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            if let Some(sessie) = tab.sessies.get_mut(tab.gekozen) {
                if sessie.status == Status::NetKlaar {
                    sessie.status = Status::Idle;
                }
            }
        }
        if let Some(terminal) = self.hulp_terminal().or(self.gekozen_terminal()) {
            let focus = terminal.read(cx).focus.clone();
            window.focus(&focus, cx);
        } else {
            window.focus(&self.toetsen.venster, cx);
        }
    }

    fn verwijder(&mut self, id: usize, cx: &mut Context<Self>) {
        for index in 0..self.tabs.len() {
            let tab = &mut self.tabs[index];
            let Some(pos) = tab.sessies.iter().position(|s| s.id == id) else { continue };
            // Een gestopte sessie is nu een oude sessie.
            let root = tab.root.clone();
            self.laad_oud(root, cx);
            let tab = &mut self.tabs[index];
            // Stopt de gekozen sessie, dan houdt die ernaast de hele breedte.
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

    /// Stopt de sessie `id`, met de poorten en browsers die ze startte. Daarna staat hij bij oud.
    fn stop_sessie(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        if let Some(sessie) = self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id) {
            self.ruim_op(sessie, cx);
            sessie.terminal.read(cx).stop();
        }
        self.verwijder(id, cx);
        self.focus(window, cx);
    }

    /// Vervangt de sessie `id` door een van deze soort, in dezelfde map en op dezelfde plek in de lijst.
    fn vervang_sessie(&mut self, id: usize, soort: Soort, window: &mut Window, cx: &mut Context<Self>) {
        let Some(map) = self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id).map(|s| s.map.clone()) else { return };
        // Staat ze in de tweede terminal, dan komt de nieuwe daar ook.
        if let Some(tab) = self.tabs.get_mut(self.actief) {
            if let Some(plek) = tab.naast_sessie().filter(|s| s.id == id).and_then(|s| tab.sessies.iter().position(|ander| ander.id == s.id)) {
                tab.kies(plek);
            }
        }
        // De nieuwe sessie komt achteraan in de tab; daarna neemt ze de plek van de oude.
        self.start_soort(map, soort, window, cx);
        let tab = &mut self.tabs[self.actief];
        let Some(plek) = tab.sessies.iter().position(|s| s.id == id) else { return };
        let oud = tab.sessies.swap_remove(plek);
        tab.gekozen = plek;
        let root = tab.root.clone();
        self.ruim_op(&oud, cx);
        oud.terminal.read(cx).stop();
        // Een hervatte sessie staat weer bij oud.
        self.laad_oud(root, cx);
    }

    /// Sluit de tab met `root`, met de poorten en browsers die de sessies daarin startten.
    /// Draait er nog een sessie, dan vraagt Jera het eerst.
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
        let th = t::thema(window);
        // Zijn de sessies intussen klaar, dan is er geen vraag meer, en ook niets wat toetsen vangt.
        let vraagt = self.niet_klaar().next().is_some();
        self.stoppen &= vraagt;
        self.volg_boven(window, cx);
        if let Some(tab) = self.tabs.get(self.actief) {
            window.set_window_title(&naam(&tab.root));
        }
        let b_kolom = self.kolom_breedte(window);
        let lijst = self.eerste_start(th, cx);
        let terminal = match self.tabs.get(self.actief) {
            Some(tab) if lijst.is_none() => self.panelen(tab, th, cx),
            _ => None,
        };
        // De gekozen tab schuift in beeld als hij verandert, of de ruimte ervoor.
        // De ruimte is pas na het tekenen bekend, dus dan volgt nog een keer.
        let voor = (self.actief, self.tabs.len(), window.viewport_size().width, self.tabs_rol.bounds().size.width);
        if std::mem::replace(&mut self.tabs_voor, voor) != voor {
            self.rol_naar_tab();
            window.request_animation_frame();
        }
        // Een tab zonder sessies blijft open, met in plaats van de terminal een knop voor een nieuwe.
        let leeg = match (&terminal, self.tabs.get(self.actief)) {
            (None, Some(tab)) if lijst.is_none() => {
                let root = tab.root.clone();
                Some(lege_staat(
                    th,
                    t("Geen sessies.", "No sessions."),
                    knop("leeg-sessie", t("Sessie starten", "Start session"), th)
                        .on_click(cx.listener(move |this, _, window, cx| this.start(root.clone(), window, cx))),
                ))
            }
            _ => None,
        };
        // Waar een bestand uit Finder heen gaat als ik het nu loslaat. In Bestanden wijst de regel
        // onder de muis de map aan, dus daar ligt het vlak alleen rechts van de kolom.
        let root = self.tabs.get(self.actief).map(|tab| tab.root.clone());
        let vlak = root.as_ref().map(|root| {
            let doel = match self.sleep_map.as_ref().and_then(|map| map.strip_prefix(root).ok()) {
                Some(rest) if !rest.as_os_str().is_empty() => format!("{}/{}/", naam(root), rest.display()),
                _ => format!("{}/", naam(root)),
            };
            toevoegen_vlak(doel, th).left(px(if self.stand == Stand::Bestanden { b_kolom } else { 0.0 }))
        });
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(th.bg))
            // Samen horen deze twee het loslaten overal, ook buiten het venster.
            .capture_any_mouse_up(cx.listener(|this, _, _, cx| this.bewaar_breedtes(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.bewaar_breedtes(cx)))
            // Zolang er een vraag openstaat gaan de toetsen daarheen, niet naar de sessie.
            .when(self.boven() == Some(toetsenbord::Boven::Vraag), |d| d.capture_key_down(cx.listener(Self::vraag_toets)))
            .track_focus(&self.toetsen.venster)
            // Een klik ernaast laat de focus waar ze is.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_key_down(cx.listener(Self::losse_toets))
            .on_action(cx.listener(|this, _: &WisselTerminal, window, cx| this.wissel_terminal(window, cx)))
            .on_action(cx.listener(|this, _: &OpenProject, window, cx| this.toon_openen(false, window, cx)))
            .on_action(cx.listener(|this, _: &NieuwProject, window, cx| this.toon_openen(true, window, cx)))
            .on_action(cx.listener(|this, _: &ToonGit, _, cx| {
                this.git_open = !this.git_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToonBestanden, _, cx| {
                this.stand = if this.stand == Stand::Bestanden { Stand::Sessies } else { Stand::Bestanden };
                if let Some(tab) = this.tabs.get_mut(this.actief).filter(|_| this.stand == Stand::Bestanden) {
                    tab.ververs();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToonPoorten, _, cx| {
                this.poorten_open = !this.poorten_open;
                cx.notify();
            }))
            .text_color(rgb(th.ink))
            .font_family(t::LETTER)
            .text_size(px(t::TEKST))
            .line_height(relative(t::REGEL))
            .whitespace_nowrap()
            .child(self.titelbalk(th, window, cx))
            .child(
                div()
                    .id("inhoud")
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    // Dit komt voor de mappen in de sessielijst, die zetten hun eigen map.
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
                                    .child(div().flex().flex_1().min_w_0().children(terminal).children(leeg).children(lijst))
                                    .children(self.rechts(th, window, cx)),
                            )
                            .child(self.statusbalk(th, cx)),
                    )
                    .child(greep("rand-kolom", Rand::Kolom, th, cx).left(px(b_kolom - GREEP)))
                    .children(vlak),
            )
            .when(self.poorten_open, |d| d.child(self.lade(th, cx)))
            .children(self.menu.as_ref().map(|menu| self.menu_vak(menu, th, window, cx)))
            .children(self.sessie_menu.and_then(|(id, plek)| self.sessie_menu_vak(id, plek, th, window, cx)))
            .children(self.plus_menu.as_ref().map(|(map, plek)| self.plus_menu_vak(map, *plek, th, window, cx)))
            .children(self.sluiten.as_deref().and_then(|root| self.sluit_vraag(root, th, cx)))
            .children(self.stop_vraag(th, cx))
            .children(self.neem_over_vraag(th, cx))
            .when(self.openen_open, |d| {
                d.child(deferred(self.openen.update(cx, |openen, cx| openen.achter(cx))).with_priority(1))
            })
    }
}

impl Jera {
    /// De kolom rechts van de terminal: het git-paneel.
    fn rechts(&self, th: &Thema, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let git = self.tabs.get(self.actief).filter(|_| self.git_open).map(|tab| tab.git.clone())?;
        let breed = self.git_breedte(&git, window, cx);
        Some(
            div()
                .relative()
                .flex_none()
                .w(px(breed + t::LIJN))
                .h_full()
                .border_l(px(t::LIJN))
                .border_color(rgb(th.line))
                .child(git)
                .child(greep("rand-git", Rand::Git, th, cx).left(px(-GREEP))),
        )
    }

    fn kolom_breedte(&self, window: &Window) -> f32 {
        let ruimte = f32::from(window.viewport_size().width) - self.min_terminals();
        begrens(self.b_kolom.unwrap_or(t::B_KOLOM), MIN_KOLOM, ruimte)
    }

    /// Wat er voor de terminals overblijft: een of twee keer de smalste.
    fn min_terminals(&self) -> f32 {
        let twee = self.tabs.get(self.actief).is_some_and(|tab| tab.naast_sessie().is_some());
        if twee { 2.0 * MIN_TERMINAL } else { MIN_TERMINAL }
    }

    fn git_breedte(&self, git: &Entity<GitPaneel>, window: &Window, cx: &App) -> f32 {
        let vanzelf = git.read(cx).breedte();
        let ruimte = f32::from(window.viewport_size().width) - self.kolom_breedte(window) - self.min_terminals();
        begrens(self.b_git.unwrap_or(vanzelf), gitpaneel::SMALST, ruimte)
    }

    /// De muis staat op `x` met een rand vast; `vak` is het venster onder de titelbalk.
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
            // Die rekent met het vak van de terminals, zie `panelen`.
            Rand::Naast => return,
        }
        self.rand_gesleept = true;
        cx.notify();
    }

    fn bewaar_breedtes(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.rand_gesleept) {
            crate::instellingen::bewaar_breedtes(self.b_kolom, self.b_git);
            // De verdeling van twee terminals staat bij de tab, zie `bewaar_sessies`.
            cx.notify();
        }
    }

    /// De regel onderaan rechts van de linkerkolom, op één lijn met de kop oud, met rechts de teller.
    fn statusbalk(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let teller = self.teller(th, cx);
        let bezig = self.niet_klaar().count();
        div().flex_none().border_t(px(t::LIJN)).border_color(rgb(th.line)).child(
            div()
                .flex()
                .h(px(t::H_RIJ))
                .child(div().flex_1().min_w_0().child(crate::update::regel::UpdateRegel(bezig)))
                .when_some(teller, |d, teller| d.child(lijn(th)).child(teller)),
        )
    }
}

/// Een breedte tussen `smalst` en `ruimte`. Is er te weinig ruimte, dan wint `smalst`.
fn begrens(breed: f32, smalst: f32, ruimte: f32) -> f32 {
    breed.min(ruimte).max(smalst)
}

/// De greep over de lijn naast een paneel. Wat eronder ligt krijgt de klik niet.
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

/// Over het venster zolang ik een bestand uit Finder erboven sleep, met de map waar het heen gaat.
/// Het vlak vangt de drop niet zelf: die gaat naar wat eronder ligt.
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
                .gap(px(t::GAP))
                .bg(rgba((th.bar << 8) | 0xE6))
                .border(px(t::LIJN))
                .border_dashed()
                .border_color(rgb(th.accent))
                .child(svg().data(NIEUW).size(px(t::ICOON)).text_color(rgb(th.accent)))
                .child(t("bestand toevoegen", "add file"))
                .child(div().text_color(rgb(th.mute)).child(doel)),
        )
}

/// Wat er staat als er niets is: één regel in `mute` en de knop die het laat verschijnen.
fn lege_staat(th: &Thema, regel: &'static str, knop: impl IntoElement) -> impl IntoElement {
    div()
        .id("leeg")
        .role(Role::Group)
        .aria_label(regel)
        .flex()
        .flex_col()
        .items_start()
        .gap(px(t::PAD))
        .p(px(t::PAD))
        .text_color(rgb(th.mute))
        .child(regel)
        .child(knop)
}

pub(crate) fn naam(map: &Path) -> String {
    map.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| map.display().to_string())
}

/// De hoofdmap van de repo van `map`: waar `.git` staat. Een worktree valt onder zijn repo, een map
/// zonder git is zijn eigen hoofdmap. Alleen kijken in bestanden, dus dit mag op de main thread.
fn repo_root(map: &Path) -> PathBuf {
    for hoger in map.ancestors() {
        let git = hoger.join(".git");
        if git.is_dir() {
            return hoger.to_path_buf();
        }
        // Een worktree of submodule heeft een bestand dat naar de echte map wijst.
        let Some(wijst) = std::fs::read_to_string(&git).ok().and_then(|t| Some(hoger.join(t.strip_prefix("gitdir:")?.trim()))) else {
            continue;
        };
        // Zonder `commondir` is het een submodule: die is haar eigen repo.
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
