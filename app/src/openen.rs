//! Het scherm Openen: bovenaan "open" en "clone repository", daaronder het zoekveld en de
//! mappen die ik het laatst in Jera opende. Een nieuw project gaat via ⌘N.
//! De recente mappen staan in `~/Library/Application Support/Jera/recent.json`,
//! de repo's van GitHub komen uit `gh`. Klonen kan ook zonder `gh`, met een adres in het zoekveld.

use std::{
    collections::HashMap,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use gpui_kit::{
    base::{
        FocusTrapElement,
        input::{Input, InputEvent, InputState},
    },
    prelude::FluentBuilder,
    *,
};

use crate::bestandsicoon;
use crate::crash::veilig;
use crate::logboek;
use crate::opslag;
use crate::programma;
use crate::taal::t;
use crate::thema::{self as t, Thema};
use crate::toegankelijk::{knop, veld_naam};
use crate::venster::naam;

actions!(jera, [OpenProject, NieuwProject]);

/// De regelhoogte van het invoerveld. Met een regelhoogte in verhouding tot de letter tekent
/// het veld zijn tekst te laag.
const REGEL: f32 = t::TEKST * t::REGEL;
/// Een regel met de naam en klein het pad eronder.
const H_REGEL: f32 = 42.0;
/// De twee regels boven het zoekveld: "open" en "clone repository".
const VAST: usize = 2;
/// Zoveel mappen onthoudt Jera.
const MAX_RECENT: usize = 30;

pub enum OpenenEvent {
    Gekozen(PathBuf),
    AndereMap,
    /// Draai dit commando in een terminal die zo heet.
    Terminal { naam: &'static str, commando: String },
    Sluit,
}

#[derive(Clone, Copy, PartialEq)]
enum Stand {
    Recent,
    Github,
    Nieuw,
}

#[derive(Clone)]
enum Regel {
    Github,
    AndereMap,
    Map(PathBuf),
    /// eigenaar/naam op GitHub.
    Repo(String),
    /// Een adres dat in het zoekveld staat.
    Adres(Adres),
}

/// Een adres om te klonen, en de naam van de map die erbij hoort.
#[derive(Clone, PartialEq, Debug)]
struct Adres {
    url: String,
    naam: String,
}

/// Waarom de repo's van GitHub er niet zijn.
#[derive(Clone, PartialEq, Debug)]
enum GhFout {
    Ontbreekt,
    Uitgelogd,
    GeenInternet,
    Anders(String),
}

pub struct Openen {
    stand: Stand,
    /// Het zoekveld, of het naamveld bij een nieuw project.
    veld: Entity<InputState>,
    recent: Vec<PathBuf>,
    repos: Vec<String>,
    github_fout: Option<GhFout>,
    /// GitHub wordt nu gelezen.
    laadt: bool,
    /// Per repo, adres of map hoe het openen gaat: `None` zolang het klonen bezig is, anders wat er misging.
    stand_van: HashMap<String, Option<String>>,
    /// Wat er mis is met een nieuw project.
    fout: Option<String>,
    gekozen: usize,
    scroll: ScrollHandle,
    /// Tab blijft in het scherm zolang het open is.
    focus: FocusHandle,
    _volg: Subscription,
}

impl EventEmitter<OpenenEvent> for Openen {}

impl Openen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let veld = cx.new(|cx| InputState::new(window, cx));
        let volg = cx.subscribe_in(&veld, window, |this, _, event, window, cx| match event {
            InputEvent::Change => {
                this.gekozen = VAST;
                this.fout = None;
                this.scroll.scroll_to_item(0);
                cx.notify();
            }
            InputEvent::PressEnter { .. } if this.stand == Stand::Nieuw => this.maak(cx),
            InputEvent::PressEnter { .. } => this.kies(this.gekozen, window, cx),
            _ => {}
        });
        Self {
            stand: Stand::Recent,
            veld,
            recent: Vec::new(),
            repos: Vec::new(),
            github_fout: None,
            laadt: false,
            stand_van: HashMap::new(),
            fout: None,
            gekozen: 0,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _volg: volg,
        }
    }

    /// Toont de recente mappen, of met `nieuw` het naamveld voor een nieuw project.
    pub fn toon(&mut self, nieuw: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.recent = lees_recent().into_iter().filter(|map| map.is_dir()).collect();
        // Wat misging was de vorige keer; wat nog kloont blijft staan.
        self.stand_van.retain(|_, stand| stand.is_none());
        self.zet_stand(if nieuw { Stand::Nieuw } else { Stand::Recent }, window, cx);
    }

    /// Zet de focus in het zoekveld.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.veld.update(cx, |veld, cx| veld.focus(window, cx));
    }

    fn zet_stand(&mut self, stand: Stand, window: &mut Window, cx: &mut Context<Self>) {
        self.stand = stand;
        // Zonder recente mappen is "open" het eerste om te kiezen.
        self.gekozen = if stand == Stand::Recent && self.recent.is_empty() { 0 } else { VAST };
        self.fout = None;
        let plaats = match stand {
            Stand::Recent => t("zoek", "search"),
            Stand::Github => t("zoek in github, of plak een adres", "search github, or paste a URL"),
            Stand::Nieuw => t("naam van het nieuwe project", "name of the new project"),
        };
        self.veld.update(cx, |veld, cx| {
            veld.set_value("", window, cx);
            veld.set_placeholder(plaats, window, cx);
            veld.set_accessibility(veld_naam(plaats));
            veld.focus(window, cx);
        });
        if stand == Stand::Github {
            self.lees_github(cx);
        }
        cx.notify();
    }

    /// Toont de repo's uit de vorige keer en leest GitHub opnieuw.
    fn lees_github(&mut self, cx: &mut Context<Self>) {
        if let Some(gh) = GitHub::uit_cache() {
            self.repos = gh.repo_namen();
        }
        self.laadt = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let vers = cx.background_executor().spawn(async { veilig(GitHub::lees) }).await;
            let vers = vers.unwrap_or_else(|| Err(GhFout::Anders(mislukt())));
            let _ = this.update(cx, |this, cx| {
                this.laadt = false;
                match vers {
                    Ok(gh) => {
                        this.repos = gh.repo_namen();
                        this.github_fout = None;
                    }
                    Err(fout) => this.github_fout = Some(fout),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// De regels die nu te zien zijn: de twee vaste, en de lijst met alleen de namen waar elk
    /// woord uit het zoekveld in staat.
    fn regels(&self, cx: &App) -> Vec<Regel> {
        let veld = self.veld.read(cx).value();
        if self.stand != Stand::Nieuw && let Some(adres) = adres(&veld) {
            return vec![Regel::AndereMap, Regel::Github, Regel::Adres(adres)];
        }
        let zoek = veld.to_lowercase();
        let woorden: Vec<&str> = zoek.split_whitespace().collect();
        let past = |naam: &str| {
            let naam = naam.to_lowercase();
            woorden.iter().all(|w| naam.contains(w))
        };
        let lijst: Vec<Regel> = match self.stand {
            Stand::Recent => self.recent.iter().filter(|p| past(&naam(p))).cloned().map(Regel::Map).collect(),
            Stand::Github => self.repos.iter().filter(|r| past(repo_naam(r))).cloned().map(Regel::Repo).collect(),
            Stand::Nieuw => return Vec::new(),
        };
        [Regel::AndereMap, Regel::Github].into_iter().chain(lijst).collect()
    }

    fn kies(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(regel) = self.regels(cx).into_iter().nth(index) else { return };
        match regel {
            Regel::Github => {
                let stand = if self.stand == Stand::Github { Stand::Recent } else { Stand::Github };
                self.zet_stand(stand, window, cx)
            }
            Regel::AndereMap => cx.emit(OpenenEvent::AndereMap),
            Regel::Map(map) => self.open_map(map, cx),
            Regel::Repo(repo) => {
                let naam = repo_naam(&repo).to_string();
                self.kloon(repo, naam, false, cx)
            }
            Regel::Adres(adres) => self.kloon(adres.url, adres.naam, true, cx),
        }
    }

    /// Kiest een recente map, of zegt in zijn regel waarom dat niet gaat.
    fn open_map(&mut self, map: PathBuf, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let m = map.clone();
            let mag = cx.background_executor().spawn(async move { veilig(|| toegang(&m)) }).await;
            let mag = mag.unwrap_or_else(|| Err(mislukt()));
            let _ = this.update(cx, |this, cx| match mag {
                Ok(()) => cx.emit(OpenenEvent::Gekozen(map)),
                Err(fout) => {
                    this.stand_van.insert(map.display().to_string(), Some(fout));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Vraagt waar het nieuwe project komt, maakt de map met `git init` en kiest hem.
    fn maak(&mut self, cx: &mut Context<Self>) {
        let naam = self.veld.read(cx).value().trim().to_string();
        self.fout = if naam.is_empty() {
            Some(t("geen naam", "no name").into())
        } else if naam.contains('/') {
            Some(t("geen / in een naam", "no / in a name").into())
        } else {
            None
        };
        cx.notify();
        if self.fout.is_some() {
            return;
        }
        let ouder = kies_plek(t("Maak hier", "Create here"), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Some(ouder) = ouder.await else { return };
            let map = ouder.join(&naam);
            let m = map.clone();
            let uitkomst = cx.background_executor().spawn(async move { veilig(|| maak_project(&m)) }).await;
            let uitkomst = uitkomst.unwrap_or_else(|| Err(mislukt()));
            let _ = this.update(cx, |this, cx| match uitkomst {
                Ok(()) => cx.emit(OpenenEvent::Gekozen(map)),
                Err(fout) => {
                    this.fout = Some(fout);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Vraagt waar de repo komt, kloont hem in een map `naam` en kiest hem. Staat hij daar al, dan
    /// opent hij die. `wat` is eigenaar/naam op GitHub, of met `adres` een heel adres.
    fn kloon(&mut self, wat: String, naam: String, adres: bool, cx: &mut Context<Self>) {
        if self.stand_van.get(&wat).is_some_and(Option::is_none) {
            return;
        }
        let ouder = kies_plek(t("Kloon hier", "Clone here"), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Some(ouder) = ouder.await else { return };
            let map = ouder.join(naam);
            let _ = this.update(cx, |this, cx| {
                this.stand_van.insert(wat.clone(), None);
                cx.notify();
            });
            let (w, m) = (wat.clone(), map.clone());
            let uitkomst = cx.background_executor().spawn(async move { veilig(|| kloon_in(&w, &m, adres)) }).await;
            let uitkomst = uitkomst.unwrap_or_else(|| Err(mislukt()));
            let _ = this.update(cx, |this, cx| {
                match uitkomst {
                    Ok(()) => {
                        this.stand_van.remove(&wat);
                        cx.emit(OpenenEvent::Gekozen(map));
                    }
                    Err(fout) => {
                        this.stand_van.insert(wat, Some(fout));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn verschuif(&mut self, stap: isize, cx: &mut Context<Self>) {
        let aantal = self.regels(cx).len();
        if aantal == 0 {
            return;
        }
        self.gekozen = (self.gekozen as isize + stap).clamp(0, aantal as isize - 1) as usize;
        self.scroll.scroll_to_item(self.gekozen.saturating_sub(VAST));
        cx.notify();
    }

    /// Eén regel: de naam, en klein het pad eronder.
    fn regel(&self, index: usize, aantal: usize, regel: &Regel, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let onder = |sleutel: &str, gewoon: String| match self.stand_van.get(sleutel) {
            Some(None) => t("klonen", "cloning").to_string(),
            Some(Some(fout)) => fout.clone(),
            None => gewoon,
        };
        let (titel, onder) = match regel {
            Regel::AndereMap => ("open".to_string(), None),
            Regel::Github => ("clone repository".to_string(), None),
            Regel::Map(map) => (naam(map), Some(onder(&map.display().to_string(), tilde(map)))),
            Regel::Repo(repo) => (repo_naam(repo).to_string(), Some(onder(repo, repo.clone()))),
            Regel::Adres(adres) => (adres.naam.clone(), Some(onder(&adres.url, logboek::schoon(&adres.url)))),
        };
        let icoon = match regel {
            Regel::AndereMap => Some(bestandsicoon::map(false, th)),
            Regel::Github => Some(bestandsicoon::git(th)),
            Regel::Map(_) | Regel::Repo(_) | Regel::Adres(_) => None,
        };
        let gekozen = index == self.gekozen;
        // De focus blijft in het zoekveld: een schermlezer vindt de regels hier.
        let voor_lezer = |d: Stateful<Div>, naam: String| {
            d.role(Role::ListBoxOption).aria_label(naam).aria_selected(gekozen).aria_position_in_set(index + 1).aria_size_of_set(aantal)
        };
        // In de lijst van GitHub is "clone repository" de actieve regel.
        let actief = matches!(regel, Regel::Github) && self.stand == Stand::Github;
        if let Some(icoon) = icoon {
            return voor_lezer(div().id(("regel", index)), titel.clone())
                .flex()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_RIJ))
                .pl(px(t::PAD - t::STREEP))
                .pr(px(t::PAD))
                .border_l(px(t::STREEP))
                .border_color(transparent_black())
                .when(gekozen || actief, |d| d.font_weight(FontWeight::BOLD))
                .when(gekozen, |d| d.bg(rgb(th.sel)).border_color(rgb(th.accent)))
                .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
                .child(icoon)
                .child(titel)
                .on_click(cx.listener(move |this, _, window, cx| this.kies(index, window, cx)))
                .into_any_element();
        }
        voor_lezer(div().id(("regel", index)), onder.iter().fold(titel.clone(), |naam, onder| format!("{naam}, {onder}")))
            .flex()
            .flex_col()
            .justify_center()
            .h(px(if onder.is_some() { H_REGEL } else { t::H_RIJ }))
            .pl(px(t::PAD - t::STREEP))
            .pr(px(t::PAD))
            .border_l(px(t::STREEP))
            .border_color(transparent_black())
            .when(gekozen, |d| d.bg(rgb(th.sel)).border_color(rgb(th.accent)))
            .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
            .child(div().truncate().when(gekozen, |d| d.font_weight(FontWeight::BOLD)).child(titel))
            .children(onder.map(|onder| div().truncate().text_size(px(11.0)).text_color(rgb(th.mute)).child(onder)))
            .on_click(cx.listener(move |this, _, window, cx| this.kies(index, window, cx)))
            .into_any_element()
    }

    /// Waarom de repo's van GitHub er niet zijn, met de knop die daar iets aan doet.
    fn gh_regel(&self, fout: GhFout, th: &Thema, cx: &mut Context<Self>) -> Div {
        let (tekst, woord): (SharedString, _) = match &fout {
            GhFout::Ontbreekt if programma::vind("brew").is_some() => (t("gh ontbreekt", "gh is missing").into(), t("Installeren", "Install")),
            GhFout::Ontbreekt => (t("gh ontbreekt", "gh is missing").into(), "cli.github.com"),
            GhFout::Uitgelogd => (t("gh is niet ingelogd", "gh is not logged in").into(), t("Inloggen", "Log in")),
            GhFout::GeenInternet => (t("geen internet", "no internet").into(), t("Opnieuw", "Retry")),
            GhFout::Anders(fout) => (fout.clone().into(), t("Opnieuw", "Retry")),
        };
        div()
            .flex()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ + 8.0))
            .px(px(t::PAD))
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(th.mute)).child(tekst))
            .child(knop(th, "gh", woord).on_click(cx.listener(move |this, _, _, cx| match fout {
                GhFout::Ontbreekt => match programma::vind("brew") {
                    Some(brew) => cx.emit(OpenenEvent::Terminal { naam: "brew install gh", commando: format!("'{}' install gh", brew.display()) }),
                    None => cx.open_url("https://cli.github.com"),
                },
                GhFout::Uitgelogd => {
                    let gh = programma::vind("gh").unwrap_or_else(|| "gh".into());
                    let commando = format!("'{}' auth login --hostname github.com --git-protocol https --web", gh.display());
                    cx.emit(OpenenEvent::Terminal { naam: "gh auth login", commando })
                }
                GhFout::GeenInternet | GhFout::Anders(_) => {
                    this.lees_github(cx);
                    cx.notify();
                }
            })))
    }

    /// Het scherm zelf. Het venster hangt het onder de tab "+ map".
    pub fn vak(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let th = t::thema(window);
        let regels = self.regels(cx);
        let mut boven = div().flex_none();
        let mut lijst = div().id("openen-lijst").role(Role::ListBox).aria_label(t("Mappen", "Folders")).flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.scroll);
        for (index, regel) in regels.iter().enumerate() {
            let rij = self.regel(index, regels.len(), regel, th, cx);
            if index < VAST {
                boven = boven.child(rij);
            } else {
                lijst = lijst.child(rij);
            }
        }
        let zoek = self.veld.read(cx).value().trim().to_string();
        let github = self.stand == Stand::Github;
        let leeg = match self.stand {
            _ if regels.len() > VAST => None,
            Stand::Nieuw => None,
            _ if zoek.contains("://") => Some(t("Alleen een adres met https of ssh.", "Only a URL with https or ssh.")),
            Stand::Github if self.repos.is_empty() && self.laadt => Some(t("GitHub laden", "loading GitHub")),
            Stand::Github if self.repos.is_empty() && self.github_fout.is_some() => None,
            Stand::Github => Some(t("Geen repo met deze naam.", "No repo with this name.")),
            Stand::Recent if zoek.is_empty() => Some(t("Nog geen map geopend.", "No folder opened yet.")),
            Stand::Recent => Some(t("Geen map met deze naam.", "No folder with this name.")),
        };
        let fout = self.github_fout.clone().filter(|_| github && !self.laadt).map(|fout| self.gh_regel(fout, th, cx));
        let lijst = lijst.children(leeg.map(|tekst| {
            let regel = div().id("openen-leeg").role(Role::Status).aria_label(tekst);
            regel.flex().items_center().h(px(t::H_RIJ)).px(px(t::PAD)).text_color(rgb(th.mute)).child(tekst)
        }));
        let lijn = || div().flex_none().h(px(t::LIJN)).bg(rgb(th.line));
        let veld = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(t::H_RIJ + 8.0))
            .px(px(t::PAD))
            .child(div().flex_1().min_w_0().h_full().line_height(px(REGEL)).child(Input::new(&self.veld)))
            .children(self.fout.clone().map(|fout| div().id("openen-fout").role(Role::Alert).aria_label(fout.clone()).flex_none().max_w(px(320.0)).truncate().text_color(rgb(th.mute)).child(fout)));

        let lijst_open = self.stand != Stand::Nieuw;
        let onder = lijst_open && (regels.len() > VAST || leeg.is_some());
        let hoogte = f32::from(window.viewport_size().height) - 2.0 * 64.0;
        div()
            .id("openen")
            .role(Role::Dialog)
            .aria_label(if self.stand == Stand::Nieuw { t("Nieuw project", "New project") } else { t("Openen", "Open") })
            .flex()
            .flex_col()
            .w(px(560.0))
            .max_h(px(hoogte.max(200.0)))
            .bg(rgb(th.bg))
            .border(px(t::LIJN))
            .border_color(rgb(th.line_strong))
            .text_color(rgb(th.ink))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                match e.keystroke.key.as_str() {
                    "escape" if this.stand == Stand::Github => this.zet_stand(Stand::Recent, window, cx),
                    "escape" => {
                        cx.stop_propagation();
                        return cx.emit(OpenenEvent::Sluit);
                    }
                    "up" => this.verschuif(-1, cx),
                    "down" => this.verschuif(1, cx),
                    _ => return,
                }
                // Ook vanaf de knop: Enter opent de gekozen regel.
                this.veld.update(cx, |veld, cx| veld.focus(window, cx));
                cx.stop_propagation();
            }))
            .when(lijst_open, |d| d.child(boven).child(lijn()))
            .child(veld)
            .children(fout.map(|fout| div().flex_none().border_t(px(t::LIJN)).border_color(rgb(th.line)).child(fout)))
            .when(onder, |d| d.child(lijn()).child(lijst))
            .focus_trap("openen-val", &self.focus)
            .into_any_element()
    }

    /// Het vlak achter het scherm: een klik ernaast sluit het.
    pub fn achter(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("openen-achter")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _, _, cx| cx.emit(OpenenEvent::Sluit)))
            .into_any_element()
    }
}

/// Voor in de regel als het werk op de achtergrond omviel; het verslag staat in het logboek.
fn mislukt() -> String {
    t("mislukt", "failed").into()
}

fn recent_pad() -> PathBuf {
    crate::gegevens().join("recent.json")
}

/// De mappen die ik in Jera opende, de laatste eerst. Ook een map die er nu niet is: die kan op een
/// schijf staan die straks weer aangesloten wordt.
fn lees_recent() -> Vec<PathBuf> {
    let json = opslag::lees_json(&recent_pad());
    json.as_array().into_iter().flatten().filter_map(|pad| pad.as_str()).map(PathBuf::from).collect()
}

/// Of er al eens een map geopend is.
pub fn eerder_geopend() -> bool {
    !lees_recent().is_empty()
}

/// Of Jera in `map` mag kijken. macOS kan de gebruiker hier om toestemming vragen, dus niet op de
/// main thread.
pub fn toegang(map: &Path) -> Result<(), String> {
    std::fs::read_dir(map).map(|_| ()).map_err(|fout| {
        logboek::noteer("openen", &format!("{map:?}: {fout}"));
        match fout.kind() {
            ErrorKind::NotFound => t("map niet gevonden", "folder not found").into(),
            ErrorKind::PermissionDenied => t("geen toegang tot deze map", "no access to this folder").into(),
            _ => fout.to_string(),
        }
    })
}

/// Maakt de map van een nieuw project, met `git init`. Zonder git blijft het een gewone map.
fn maak_project(map: &Path) -> Result<(), String> {
    std::fs::create_dir(map).map_err(|fout| {
        logboek::noteer("nieuw project", &fout.to_string());
        match fout.kind() {
            ErrorKind::AlreadyExists => t("bestaat al", "already exists").into(),
            ErrorKind::PermissionDenied => t("geen schrijfrecht in die map", "no write access to that folder").into(),
            _ => fout.to_string(),
        }
    })?;
    if programma::vind("git").is_none() {
        logboek::noteer("nieuw project", "zonder git gemaakt");
        return Ok(());
    }
    voer_uit(programma::git().args(["init", "-q", "--"]).arg(map), "nieuw project").inspect_err(|_| {
        // Zo kan het nog een keer met dezelfde naam; een map met iets erin blijft staan.
        let _ = std::fs::remove_dir(map);
    })
}

/// Kloont `wat` in `map`. Staat dezelfde repo daar al, dan is het ook goed.
fn kloon_in(wat: &str, map: &Path, adres: bool) -> Result<(), String> {
    if map.exists() {
        let zelfde = origin(map).is_some_and(|url| url == wat || github_naam(&url).is_some_and(|naam| naam.eq_ignore_ascii_case(wat)));
        return if zelfde { Ok(()) } else { Err(t("bestaat al", "already exists").into()) };
    }
    if programma::vind("git").is_none() {
        return Err(t("git ontbreekt", "git is missing").into());
    }
    let mut commando = match adres {
        // Na `--` is niets meer een vlag, en git volgt zelf ook alleen https en ssh.
        true => {
            let mut git = programma::git();
            git.args(["clone", "-q", "--", wat]).env("GIT_ALLOW_PROTOCOL", "https:ssh");
            git
        }
        false => {
            let mut gh = gh();
            gh.args(["repo", "clone", wat]);
            gh
        }
    };
    voer_uit(met_grens(&mut commando).arg(map), "klonen")
}

/// Zo lang mag een verbinding bij het klonen stilstaan, in seconden.
const STILSTAND: &str = "120";

/// Laat git ophouden als de verbinding stilstaat. Via de omgeving, want `gh` start git zelf.
fn met_grens(commando: &mut Command) -> &mut Command {
    let eigen_ssh = std::env::var_os("GIT_SSH_COMMAND").is_some()
        || programma::git().args(["config", "core.sshCommand"]).stdin(Stdio::null()).output().is_ok_and(|uit| uit.status.success());
    // Wie zelf een ssh-commando instelde, houdt dat.
    if !eigen_ssh {
        commando.env("GIT_SSH_COMMAND", "ssh -o ServerAliveInterval=30 -o ServerAliveCountMax=4");
    }
    // Hoogstens stil, niet traag: een server die een grote repo klaarzet stuurt af en toe een paar bytes.
    commando.envs([
        ("GIT_CONFIG_COUNT", "2"),
        ("GIT_CONFIG_KEY_0", "http.lowSpeedLimit"),
        ("GIT_CONFIG_VALUE_0", "1"),
        ("GIT_CONFIG_KEY_1", "http.lowSpeedTime"),
        ("GIT_CONFIG_VALUE_1", STILSTAND),
    ])
}

/// Voert `commando` uit zonder dat het iets kan vragen, en geeft bij een fout wat er mis is.
fn voer_uit(commando: &mut Command, onderdeel: &str) -> Result<(), String> {
    let uit = commando.env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C").stdin(Stdio::null()).output();
    let uit = uit.map_err(|fout| {
        logboek::noteer(onderdeel, &fout.to_string());
        fout.to_string()
    })?;
    if uit.status.success() {
        return Ok(());
    }
    let tekst = String::from_utf8_lossy(&uit.stderr);
    logboek::noteer(onderdeel, &tekst);
    Err(wat_misging(&tekst))
}

/// Of een melding van git of gh zegt dat er geen verbinding is.
fn geen_internet(tekst: &str) -> bool {
    let tekst = tekst.to_lowercase();
    ["error connecting to", "could not resolve host", "no such host", "failed to connect", "couldn't connect", "network is unreachable", "network is down", "timed out", "i/o timeout", "operation too slow", "timeout, server"]
        .iter()
        .any(|deel| tekst.contains(deel))
}

/// De melding van git of gh in een paar woorden. Een onbekende melding komt er zelf te staan.
fn wat_misging(tekst: &str) -> String {
    let klein = tekst.to_lowercase();
    let een_van = |delen: &[&str]| delen.iter().any(|deel| klein.contains(deel));
    let zin = if geen_internet(tekst) {
        t("geen verbinding", "no connection")
    } else if een_van(&["repository not found", "could not resolve to a repository", "does not appear to be a git repository", "' not found"]) {
        t("repo niet gevonden, of geen toegang", "repo not found, or no access")
    } else if een_van(&["permission denied (publickey", "authentication failed", "could not read username", "could not read password", "bad credentials", "gh auth login"]) {
        t("geen toegang: niet ingelogd", "no access: not logged in")
    } else if een_van(&["host key verification failed"]) {
        t("ssh kent deze host nog niet", "ssh does not know this host yet")
    } else if een_van(&["no space left"]) {
        t("de schijf is vol", "the disk is full")
    } else if een_van(&["permission denied"]) {
        t("geen schrijfrecht in die map", "no write access to that folder")
    } else {
        let laatste = tekst.lines().map(str::trim).rfind(|regel| !regel.is_empty()).unwrap_or_default();
        let laatste = laatste.trim_start_matches("fatal: ").trim_start_matches("error: ");
        return if laatste.is_empty() { t("mislukt", "failed").into() } else { logboek::schoon(laatste) };
    };
    zin.into()
}

/// Het adres in `tekst`, als dat er een is om te klonen: https, ssh of de korte vorm van ssh
/// (`git@github.com:eigenaar/naam`). Van een pagina op GitHub blijft de repo over.
fn adres(tekst: &str) -> Option<Adres> {
    let tekst = tekst.trim();
    if tekst.starts_with('-') || tekst.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let tekst = tekst.split(['?', '#']).next()?.trim_end_matches('/');
    let (host, pad) = match tekst.split_once("://") {
        Some(("https" | "ssh", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => tekst.split_once(':').filter(|(host, _)| host.contains('@') && !host.contains('/'))?,
    };
    let (wie, kaal) = host.rsplit_once('@').unwrap_or(("git", host));
    if wie.starts_with('-') || kaal.is_empty() || kaal.starts_with(['-', ':']) || pad.is_empty() || pad.starts_with('-') {
        return None;
    }
    let mut url = tekst.to_string();
    if tekst.starts_with("https://") && kaal == "github.com" {
        let mut delen = pad.split('/');
        let (eigenaar, repo) = (delen.next()?, delen.next()?);
        url = format!("https://{host}/{eigenaar}/{repo}");
    }
    let naam = url.rsplit(['/', ':']).next()?;
    let naam = naam.strip_suffix(".git").unwrap_or(naam).to_string();
    (!naam.is_empty() && !naam.starts_with(['-', '.'])).then_some(Adres { url, naam })
}

/// Zet `map` bovenaan de recente mappen.
pub fn onthoud(map: &Path) {
    let mut recent = lees_recent();
    recent.retain(|p| p != map);
    recent.insert(0, map.to_path_buf());
    recent.truncate(MAX_RECENT);
    let paden: Vec<String> = recent.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if let Err(fout) = opslag::schrijf(&recent_pad(), serde_json::json!(paden).to_string().as_bytes()) {
        logboek::noteer("recent", &format!("bewaren: {fout}"));
    }
}

/// Het pad met ~ voor de thuismap.
fn tilde(map: &Path) -> String {
    let thuis = crate::thuis();
    match map.strip_prefix(&thuis) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => map.display().to_string(),
    }
}

/// Opent de mapkeuze van macOS met `knop` als knop, en geeft de gekozen map. Een proef kan het
/// venster van macOS niet bedienen: daar staat de map in `~/.proef/plek`.
fn kies_plek(knop: &'static str, cx: &mut App) -> impl std::future::Future<Output = Option<PathBuf>> + use<> {
    #[cfg(feature = "schermafdruk")]
    let proef = std::fs::read_to_string(crate::thuis().join(".proef/plek")).ok();
    #[cfg(not(feature = "schermafdruk"))]
    let proef: Option<String> = None;
    let paden = proef.is_none().then(|| {
        cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(knop.into()) })
    });
    async move {
        let Some(paden) = paden else { return proef.map(|map| PathBuf::from(map.trim())) };
        paden.await.ok()?.ok()??.into_iter().next()
    }
}

/// `gh`, met het PATH van de gebruiker.
pub(crate) fn gh() -> Command {
    programma::commando("gh")
}

fn gh_er() -> bool {
    // Voor een proef op een Mac die gh heeft.
    #[cfg(feature = "schermafdruk")]
    if crate::thuis().join(".proef/zonder-gh").exists() {
        return false;
    }
    programma::vind("gh").is_some()
}

/// De naam uit eigenaar/naam.
fn repo_naam(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

/// Het adres van de origin.
fn origin(map: &Path) -> Option<String> {
    let uit = programma::git().arg("-C").arg(map).args(["config", "--get", "remote.origin.url"]).output().ok()?;
    Some(String::from_utf8_lossy(&uit.stdout).trim().to_string()).filter(|url| !url.is_empty())
}

/// eigenaar/naam uit een adres op GitHub.
fn github_naam(url: &str) -> Option<&str> {
    let rest = url.split_once("github.com")?.1.trim_start_matches([':', '/']);
    let rest = rest.trim_end_matches('/');
    Some(rest.strip_suffix(".git").unwrap_or(rest))
}

/// Mijn account en organisaties op GitHub, met hun repo's.
pub struct GitHub {
    login: String,
    orgs: Vec<String>,
    /// eigenaar/naam en de laatste push, in seconden. Zonder de gearchiveerde.
    repos: Vec<(String, i64)>,
}

/// Wat er mis is als `gh` stopt met deze code en melding. Met code 4 vraagt gh om in te loggen.
fn gh_fout(code: Option<i32>, tekst: &str) -> GhFout {
    if code == Some(4) || tekst.contains("gh auth login") || tekst.contains("HTTP 401") {
        GhFout::Uitgelogd
    } else if geen_internet(tekst) {
        GhFout::GeenInternet
    } else {
        GhFout::Anders(wat_misging(tekst))
    }
}

fn cache_pad() -> PathBuf {
    crate::gegevens().join("github.json")
}

impl GitHub {
    /// Leest GitHub met `gh` en bewaart het voor de volgende keer.
    fn lees() -> Result<Self, GhFout> {
        if !gh_er() {
            // Misschien is het er net bij gekomen.
            programma::lees_path();
            if !gh_er() {
                return Err(GhFout::Ontbreekt);
            }
        }
        let vraag = |args: &[&str]| -> Result<String, GhFout> {
            let uit = gh().arg("api").args(args).stdin(Stdio::null()).output().map_err(|fout| GhFout::Anders(fout.to_string()))?;
            if uit.status.success() {
                return Ok(String::from_utf8_lossy(&uit.stdout).into_owned());
            }
            let tekst = String::from_utf8_lossy(&uit.stderr);
            logboek::noteer("github", &tekst);
            Err(gh_fout(uit.status.code(), &tekst))
        };
        let login = vraag(&["user", "-q", ".login"])?.trim().to_string();
        let orgs = vraag(&["user/orgs", "-q", ".[].login"])?.lines().map(str::to_string).collect();
        let repos = vraag(&[
            "user/repos?per_page=100",
            "--paginate",
            "-q",
            ".[] | select(.archived | not) | [.full_name, .pushed_at] | @tsv",
        ])?
        .lines()
        .filter_map(|regel| {
            let (naam, tijd) = regel.split_once('\t')?;
            let tijd = chrono::DateTime::parse_from_rfc3339(tijd).map(|t| t.timestamp()).unwrap_or(0);
            Some((naam.to_string(), tijd))
        })
        .collect();
        let gh = GitHub { login, orgs, repos };
        gh.bewaar();
        Ok(gh)
    }

    fn bewaar(&self) {
        let json = serde_json::json!({ "login": self.login, "orgs": self.orgs, "repos": self.repos });
        if let Err(fout) = opslag::schrijf(&cache_pad(), json.to_string().as_bytes()) {
            logboek::noteer("github", &format!("bewaren: {fout}"));
        }
    }

    fn uit_cache() -> Option<Self> {
        let json: serde_json::Value = opslag::lees_json(&cache_pad());
        let tekst = |v: &serde_json::Value| v.as_str().map(str::to_string);
        Some(GitHub {
            login: tekst(&json["login"])?,
            orgs: json["orgs"].as_array()?.iter().filter_map(tekst).collect(),
            repos: json["repos"].as_array()?.iter().filter_map(|r| Some((tekst(&r[0])?, r[1].as_i64()?))).collect(),
        })
    }

    /// De repo's, de laatst gepushte eerst.
    fn repo_namen(&self) -> Vec<String> {
        let mut repos = self.repos.clone();
        repos.sort_by_key(|repo| std::cmp::Reverse(repo.1));
        repos.into_iter().map(|(naam, _)| naam).collect()
    }

    /// Waar een nieuwe repo kan komen: mijn account en mijn organisaties. De eigenaar met de
    /// meeste repo's staat eerst.
    pub fn eigenaars() -> Vec<String> {
        let Some(gh) = Self::uit_cache().or_else(|| Self::lees().ok()) else { return Vec::new() };
        let mut eigenaars: Vec<String> = std::iter::once(gh.login.clone()).chain(gh.orgs.clone()).collect();
        let aantal = |e: &str| gh.repos.iter().filter(|(r, _)| r.split('/').next() == Some(e)).count();
        eigenaars.sort_by_key(|e| std::cmp::Reverse(aantal(e)));
        eigenaars
    }
}

#[cfg(feature = "schermafdruk")]
impl Openen {
    pub fn test_zoek(&mut self, tekst: String, window: &mut Window, cx: &mut Context<Self>) {
        self.veld.update(cx, |veld, cx| veld.set_value(tekst, window, cx));
        cx.notify();
    }

    pub fn test_github(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zet_stand(Stand::Github, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn klonen_houdt_op_bij_stilstand() {
        // Zo leest git het zelf, ook als `gh` hem start.
        let uit = met_grens(programma::git().args(["config", "http.lowSpeedTime"])).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&uit.stdout).trim(), STILSTAND);
        for fout in ["error: RPC failed; curl 28 Operation too slow. Less than 1 bytes/sec", "Timeout, server example.com not responding."] {
            assert!(geen_internet(fout), "{fout}");
        }
    }

    #[::core::prelude::v1::test]
    fn adressen_om_te_klonen() {
        let goed = [
            ("https://github.com/octo/hello-world.git", "https://github.com/octo/hello-world.git", "hello-world"),
            (" https://github.com/octo/hello/tree/main?tab=readme#x ", "https://github.com/octo/hello", "hello"),
            ("https://gitlab.com/groep/sub/naam/", "https://gitlab.com/groep/sub/naam", "naam"),
            ("ssh://git@host.nl:2222/a/b.git", "ssh://git@host.nl:2222/a/b.git", "b"),
            ("git@github.com:octo/hello.git", "git@github.com:octo/hello.git", "hello"),
        ];
        for (tekst, url, naam) in goed {
            assert_eq!(adres(tekst), Some(Adres { url: url.into(), naam: naam.into() }), "{tekst}");
        }
        let fout = [
            "webshop",
            "octo/hello",
            "http://github.com/a/b",
            "file:///etc",
            "git://host/a",
            "ext::sh -c x",
            "--upload-pack=x",
            "https://github.com",
            "https://github.com/octo",
            "https:///a/b",
            "ssh://-oProxyCommand=x/a",
            "ssh://git@-oProxyCommand=x/a",
            "-x@host:a",
            "git@-host:a/b",
            "git@host:-a",
            "https://host.nl/a/..",
            "https://host.nl/a/-b",
        ];
        for tekst in fout {
            assert_eq!(adres(tekst), None, "{tekst}");
        }
    }

    #[::core::prelude::v1::test]
    fn drie_staten_van_gh() {
        assert_eq!(gh_fout(Some(4), "To get started with GitHub CLI, please run:  gh auth login"), GhFout::Uitgelogd);
        assert_eq!(gh_fout(Some(1), "gh: Bad credentials (HTTP 401)"), GhFout::Uitgelogd);
        let weg = "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com";
        assert_eq!(gh_fout(Some(1), weg), GhFout::GeenInternet);
        assert_eq!(gh_fout(Some(1), "gh: Server Error (HTTP 502)"), GhFout::Anders("gh: Server Error (HTTP 502)".into()));
    }

    #[::core::prelude::v1::test]
    fn klonen_en_maken_zeggen_wat_er_misging() {
        let map = std::env::temp_dir().join(format!("jera-openen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        std::fs::create_dir_all(&map).unwrap();
        maak_project(&map.join("nieuw")).unwrap();
        assert!(map.join("nieuw/.git").is_dir());
        assert_eq!(maak_project(&map.join("nieuw")).unwrap_err(), "bestaat al");
        assert_eq!(kloon_in("https://host.nl/a/nieuw", &map.join("nieuw"), true).unwrap_err(), "bestaat al");
        // Een ander protocol weigert git zelf ook.
        assert!(kloon_in(&format!("file://{}", map.join("nieuw").display()), &map.join("kopie"), true).unwrap_err().contains("not allowed"));
        assert_eq!(toegang(&map.join("weg")).unwrap_err(), "map niet gevonden");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(map.join("nieuw"), std::fs::Permissions::from_mode(0o0)).unwrap();
        assert_eq!(toegang(&map.join("nieuw")).unwrap_err(), "geen toegang tot deze map");
        std::fs::set_permissions(map.join("nieuw"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(map).unwrap();
        assert_eq!(wat_misging("fatal: Could not resolve host: github.com"), "geen verbinding");
        assert_eq!(wat_misging("remote: Repository not found.\nfatal: repository 'x' not found"), "repo niet gevonden, of geen toegang");
        assert_eq!(wat_misging("warning: a\nfatal: iets nieuws\n"), "iets nieuws");
    }
}
