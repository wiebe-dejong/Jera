//! Het venster met het toetsenbord. ⌘J gaat uit de terminal naar de linkerkolom en terug, want in de
//! terminal zijn Tab en de pijlen van het programma. Daarbuiten gaat Tab van onderdeel naar onderdeel,
//! gaan de pijlen door een lijst en brengt Escape me terug in de terminal. Een klik met de muis haalt
//! de focus nooit uit de terminal.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use super::*;
use crate::instellingen::NaarTerminal;
use crate::toegankelijk::stap_in;

/// Zoveel verschuift een pijl de lijn naast een paneel.
const STAP: f32 = 16.0;

/// Een lijst waar de pijlen doorheen gaan. Voor Tab is elke lijst één halte.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Lijst {
    Tabs,
    Sessies,
    Boom,
    Oud,
    Menu,
    /// De lijst naast nieuw of pad kopiëren in het menu.
    Sub,
}

/// De lijsten die samen met de linkerkolom scrollen.
pub(super) const IN_KOLOM: [Lijst; 2] = [Lijst::Sessies, Lijst::Boom];

/// Wat in een lijst de focus kan hebben.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Rij {
    Tab(PathBuf),
    /// De + van een map in de sessielijst.
    Plus(PathBuf),
    Sessie(usize),
    /// Agent n van een sessie.
    Agent(usize, usize),
    /// De knop Overnemen van de sessie met dit pid.
    Overnemen(u32),
    Boom(PathBuf),
    /// De kop van het blok oud, een dag erin, en een oude sessie met haar id.
    Oud,
    Dag(String),
    Hervat(String),
    /// Een regel in een menu.
    Regel(&'static str),
}

/// Wat er over het venster ligt en de toetsen krijgt.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Boven {
    Menu,
    Lade,
}

#[derive(Default)]
struct Rijen {
    rijen: Vec<Rij>,
    /// De rij waar Tab uitkomt: die met de focus, anders de gekozen rij, anders de eerste.
    halte: Option<Rij>,
}

pub(super) struct Toetsen {
    handvatten: RefCell<HashMap<(Lijst, Rij), FocusHandle>>,
    lijsten: RefCell<HashMap<Lijst, Rijen>>,
    /// De rij met de focus toen er voor het laatst getekend werd, en waar ze staat.
    rij: RefCell<Option<Rij>>,
    /// De gekozen rij van de linkerkolom, en of die nog in beeld moet komen.
    gekozen: RefCell<Option<Rij>>,
    toon: Cell<bool>,
    plek: Rc<Cell<Bounds<Pixels>>>,
    pub(super) kolom_rol: ScrollHandle,
    /// Wat er in de lade scrolt.
    pub(super) boven_rol: ScrollHandle,
    pub(super) oud_rol: UniformListScrollHandle,
    boven: Option<Boven>,
    /// Waar de focus was voor er iets over het venster kwam.
    terug: Option<FocusHandle>,
    /// Het venster zelf, voor als er geen terminal is. Zonder focus komt er geen toets aan.
    pub(super) venster: FocusHandle,
    /// De rij met sessies en bestanden.
    pub(super) schakelaar: FocusHandle,
    /// Het menu of de lade die erover ligt.
    pub(super) vak: FocusHandle,
}

impl Toetsen {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Jera>) -> Self {
        // Verdwijnt wat de focus had, dan gaat die naar de dialoog die openstaat, terug naar waar hij voor de
        // dialoog was, naar het zoekveld van Openen, of naar de terminal.
        cx.on_focus_lost(window, |this, window, cx| {
            let dialoog = dialoog::open(window, cx).and_then(|open| {
                // Alleen in dit venster is deze actie te vinden.
                [Some(open.focus), open.terug].into_iter().flatten().find(|focus| window.is_action_available_in(&NaarTerminal, focus))
            });
            if let Some(focus) = dialoog {
                window.focus(&focus, cx);
            } else if this.openen_open {
                this.openen.update(cx, |openen, cx| openen.focus(window, cx));
            // Of er stopte iets in de lade: die houdt de toetsen.
            } else if this.boven().is_some() {
                window.focus(&this.toetsen.vak, cx);
            } else {
                this.focus(window, cx);
            }
        })
        .detach();
        Self {
            handvatten: RefCell::default(),
            lijsten: RefCell::default(),
            rij: RefCell::default(),
            gekozen: RefCell::default(),
            toon: Cell::default(),
            plek: Rc::default(),
            kolom_rol: ScrollHandle::new(),
            boven_rol: ScrollHandle::new(),
            oud_rol: UniformListScrollHandle::new(),
            boven: None,
            terug: None,
            venster: cx.focus_handle(),
            schakelaar: cx.focus_handle(),
            vak: cx.focus_handle(),
        }
    }

    fn handvat(&self, lijst: Lijst, rij: &Rij, cx: &App) -> FocusHandle {
        self.handvatten.borrow_mut().entry((lijst, rij.clone())).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Begint een lijst opnieuw, voor haar rijen getekend worden. `gekozen` is de rij waar Tab uitkomt
    /// zolang de focus ergens anders is.
    pub(super) fn begin(&self, lijst: Lijst, gekozen: Option<Rij>, window: &Window, cx: &App) {
        if IN_KOLOM.contains(&lijst) && *self.gekozen.borrow() != gekozen {
            self.toon.set(gekozen.is_some());
            self.gekozen.replace(gekozen.clone());
        }
        let mut lijsten = self.lijsten.borrow_mut();
        let rijen = lijsten.entry(lijst).or_default();
        let handvatten = self.handvatten.borrow();
        let focus = rijen.rijen.drain(..).find(|rij| handvatten.get(&(lijst, rij.clone())).is_some_and(|h| h.contains_focused(window, cx)));
        rijen.halte = focus.or(gekozen);
    }

    /// Zet een rij achteraan in de lijst, ook als ze buiten beeld valt en niet getekend wordt.
    pub(super) fn erbij(&self, lijst: Lijst, rij: Rij) {
        let mut lijsten = self.lijsten.borrow_mut();
        let rijen = lijsten.entry(lijst).or_default();
        rijen.halte.get_or_insert_with(|| rij.clone());
        rijen.rijen.push(rij);
    }

    /// Geeft het element van een rij de focus en de ring, en schuift het in beeld.
    pub(super) fn maak(&self, lijst: Lijst, rij: &Rij, d: Stateful<Div>, window: &Window, th: &Thema, cx: &App) -> Stateful<Div> {
        let halte = self.is_halte(lijst, rij);
        let handvat = self.handvat(lijst, rij, cx).tab_index(0).tab_stop(halte);
        let focus = handvat.is_focused(window);
        let nieuw = focus && self.rij.replace(Some(rij.clone())).as_ref() != Some(rij);
        let in_kolom = IN_KOLOM.contains(&lijst);
        let gekozen = in_kolom && self.toon.get() && self.gekozen.borrow().as_ref() == Some(rij);
        if gekozen {
            self.toon.set(false);
        }
        let rol = (in_kolom && (nieuw || gekozen)).then(|| self.kolom_rol.clone());
        let plek = focus.then(|| self.plek.clone());
        d.track_focus(&handvat).bereikbaar(th).children((plek.is_some() || rol.is_some()).then(|| {
            canvas(
                move |vak, window, cx| {
                    if let Some(plek) = plek {
                        plek.set(vak);
                    }
                    let Some(rol) = rol else { return };
                    let zicht = rol.bounds();
                    let te_ver = (vak.bottom() - zicht.bottom()).max(px(0.0)) + (vak.top() - zicht.top()).min(px(0.0));
                    if te_ver != px(0.0) {
                        rol.set_offset(rol.offset() - point(px(0.0), te_ver));
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
        }))
    }

    /// `erbij` en `maak` samen.
    pub(super) fn rij(&self, lijst: Lijst, rij: Rij, d: Stateful<Div>, window: &Window, th: &Thema, cx: &App) -> Stateful<Div> {
        self.erbij(lijst, rij.clone());
        self.maak(lijst, &rij, d, window, th, cx)
    }

    /// Een regel in een menu, met zijn naam voor schermlezers.
    pub(super) fn regel(&self, lijst: Lijst, id: &'static str, naam: &'static str, d: Stateful<Div>, window: &Window, cx: &App) -> Stateful<Div> {
        self.rij(lijst, Rij::Regel(id), d.role(Role::MenuItem).aria_label(naam), window, t::thema(window), cx)
    }

    /// Of Tab op deze rij uitkomt. De knoppen in een rij zijn alleen dan een halte.
    pub(super) fn is_halte(&self, lijst: Lijst, rij: &Rij) -> bool {
        self.lijsten.borrow().get(&lijst).is_some_and(|rijen| rijen.halte.as_ref() == Some(rij))
    }

    /// De rij die nu de focus heeft, of een knop erin.
    fn met_focus(&self, lijst: Lijst, window: &Window, cx: &App) -> Option<Rij> {
        let (lijsten, handvatten) = (self.lijsten.borrow(), self.handvatten.borrow());
        lijsten.get(&lijst)?.rijen.iter().find(|rij| handvatten.get(&(lijst, (*rij).clone())).is_some_and(|h| h.contains_focused(window, cx))).cloned()
    }

    pub(super) fn geef(&self, lijst: Lijst, rij: &Rij, window: &mut Window, cx: &mut App) {
        if let (Lijst::Oud, Some(plek)) = (lijst, self.plek_van(lijst, rij).and_then(|plek| plek.checked_sub(1))) {
            self.oud_rol.scroll_to_item(plek, ScrollStrategy::Nearest);
        }
        self.rij.replace(None);
        let handvat = self.handvat(lijst, rij, cx);
        window.focus(&handvat, cx);
    }

    fn plek_van(&self, lijst: Lijst, rij: &Rij) -> Option<usize> {
        self.lijsten.borrow().get(&lijst)?.rijen.iter().position(|r| r == rij)
    }

    /// De rij waar Tab in deze lijst uitkomt.
    fn halte(&self, lijst: Lijst) -> Option<Rij> {
        let lijsten = self.lijsten.borrow();
        let rijen = lijsten.get(&lijst)?;
        rijen.halte.clone().filter(|halte| rijen.rijen.contains(halte))
    }
}

/// Een toets die door een lijst gaat: naar de plek ernaast, of naar het begin of eind.
fn stap(toets: &str, staand: bool, plek: Option<usize>, aantal: usize) -> Option<usize> {
    let laatste = aantal.checked_sub(1)?;
    match (toets, staand) {
        ("up", true) | ("left", false) => Some(plek.map_or(laatste, |plek| plek.saturating_sub(1))),
        ("down", true) | ("right", false) => Some(plek.map_or(0, |plek| (plek + 1).min(laatste))),
        ("home", _) => Some(0),
        ("end", _) => Some(laatste),
        _ => None,
    }
}

/// De sneltoetsen van het hele venster, ook als de focus op een melding eronder staat. Het vak van een
/// dialoog ligt over alles heen: dan doen ze niets.
pub(crate) fn toetsen_van_venster(vak: Div, jera: &Entity<Jera>, window: &Window) -> Div {
    fn doe<A: Action>(vak: Div, jera: &Entity<Jera>, window: &Window, werk: impl Fn(&mut Jera, &mut Window, &mut Context<Jera>) + 'static) -> Div {
        vak.on_action(window.listener_for(jera, move |jera, _: &A, window, cx| {
            if dialoog::open(window, cx).is_none() {
                werk(jera, window, cx);
            }
        }))
    }
    let vak = vak.on_key_down(window.listener_for(jera, Jera::losse_toets));
    let vak = doe::<NaarTerminal>(vak, jera, window, Jera::wissel_terminal);
    let vak = doe::<OpenProject>(vak, jera, window, |jera, window, cx| jera.toon_openen(false, window, cx));
    let vak = doe::<NieuwProject>(vak, jera, window, |jera, window, cx| jera.toon_openen(true, window, cx));
    let vak = doe::<ToonGit>(vak, jera, window, |jera, _, cx| {
        jera.git_open = !jera.git_open;
        cx.notify();
    });
    let vak = doe::<ToonBestanden>(vak, jera, window, |jera, _, cx| {
        jera.zet_stand(if jera.stand == Stand::Bestanden { Stand::Sessies } else { Stand::Bestanden }, cx);
    });
    doe::<ToonPoorten>(vak, jera, window, |jera, _, cx| {
        // De lade pakt de focus, en Openen ligt erboven.
        if !jera.openen_open {
            jera.poorten_open = !jera.poorten_open;
            cx.notify();
        }
    })
}

impl Jera {
    /// Geeft de terminal de focus, als hij die niet al heeft.
    pub(crate) fn naar_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let terminal = self.hulp_terminal().or(self.gekozen_terminal());
        if !self.openen_open && !terminal.is_some_and(|terminal| terminal.read(cx).focus.contains_focused(window, cx)) {
            self.focus(window, cx);
        }
    }

    pub(super) fn boven(&self) -> Option<Boven> {
        if self.menu.is_some() || self.sessie_menu.is_some() || self.plus_menu.is_some() {
            Some(Boven::Menu)
        } else {
            self.poorten_open.then_some(Boven::Lade)
        }
    }

    /// Komt er iets over het venster, dan krijgt dat de focus; gaat het weg, dan gaat de focus terug.
    pub(super) fn volg_boven(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let nu = self.boven();
        let voor = std::mem::replace(&mut self.toetsen.boven, nu);
        if nu == voor {
            return;
        }
        if nu.is_none() {
            let terug = self.toetsen.terug.take();
            // Koos ik iets, dan staat de focus al waar ze hoort.
            let nog = self.toetsen.vak.contains_focused(window, cx);
            match terug.filter(|_| nog) {
                Some(terug) => window.focus(&terug, cx),
                None if nog => self.focus(window, cx),
                None => {}
            }
            return;
        };
        if voor.is_none() {
            self.toetsen.terug = window.focused(cx);
        }
        window.focus(&self.toetsen.vak, cx);
        if window.last_input_was_keyboard() {
            // Na dit beeld, want nu staan de regels er nog niet.
            cx.defer_in(window, |this, window, cx| match this.toetsen.halte(Lijst::Menu).filter(|_| this.boven() == Some(Boven::Menu)) {
                Some(rij) => this.toetsen.geef(Lijst::Menu, &rij, window, cx),
                // in een lege lade is er niets
                None => _ = stap_in(&this.toetsen.vak, false, window, cx),
            });
        }
    }

    /// Sluit wat er over het venster ligt.
    fn sluit_boven(&mut self, cx: &mut Context<Self>) {
        match self.boven() {
            Some(Boven::Menu) => (self.menu, self.sessie_menu, self.plus_menu) = (None, None, None),
            Some(Boven::Lade) => self.poorten_open = false,
            None => {}
        }
        cx.notify();
    }

    /// De pijlen omhoog en omlaag scrollen de lade een regel. Geeft of dat zo'n pijl was.
    fn rol_boven(&self, toets: &str, cx: &mut Context<Self>) -> bool {
        let stap = match toets {
            "up" => px(t::H_RIJ),
            "down" => px(-t::H_RIJ),
            _ => return false,
        };
        let rol = &self.toetsen.boven_rol;
        rol.set_offset(point(px(0.0), (rol.offset().y + stap).clamp(-rol.max_offset().y, px(0.0))));
        cx.notify();
        true
    }

    /// Escape die niemand gebruikte: sluit wat erboven ligt, of gaat terug naar de terminal.
    fn losse_toets(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.boven() == Some(Boven::Lade) && self.rol_boven(&e.keystroke.key, cx) {
            return cx.stop_propagation();
        }
        if e.keystroke.key != "escape" || e.keystroke.modifiers.modified() {
            return;
        }
        let in_veld = window.context_stack().iter().any(|c| c.contains("Terminal") || c.contains("Input"));
        if self.boven().is_some() {
            self.sluit_boven(cx);
        } else if !in_veld && !self.openen_open {
            self.focus(window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// ⌘J: uit de terminal naar de linkerkolom, en van overal terug.
    fn wissel_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.openen_open {
            return;
        }
        self.sluit_boven(cx);
        let terminal = self.hulp_terminal().or(self.gekozen_terminal()).map(|terminal| terminal.read(cx).focus.clone());
        if terminal.is_some_and(|focus| !focus.is_focused(window)) {
            return self.focus(window, cx);
        }
        let lijst = if self.stand == Stand::Sessies { Lijst::Sessies } else { Lijst::Boom };
        // Zonder sessies naar de tabs.
        if let Some((lijst, rij)) = [lijst, Lijst::Tabs].into_iter().find_map(|lijst| Some((lijst, self.toetsen.halte(lijst)?))) {
            self.toetsen.geef(lijst, &rij, window, cx);
        }
    }

    /// Een toets in een lijst: de pijlen, en wat er bij de rij hoort. Enter en spatie zijn een klik.
    pub(super) fn lijst_toets(&mut self, lijst: Lijst, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.naam_veld.is_some() {
            return;
        }
        let toets = e.keystroke.key.as_str();
        let m = &e.keystroke.modifiers;
        let rij = self.toetsen.met_focus(lijst, window, cx);
        let gedaan = match (toets, m.control, m.shift, m.alt) {
            // Zoals macOS het menu bij een twee-vingerklik met het toetsenbord opent.
            ("enter", true, false, false) | ("f10", false, true, false) => rij.is_some_and(|rij| self.menu_van(rij, cx)),
            ("up" | "down", false, false, true) if lijst == Lijst::Sessies => self.schuif_sessie(rij, toets == "down", cx),
            _ if m.modified() => false,
            _ => rij.clone().is_some_and(|rij| self.rij_toets(lijst, rij, toets, window, cx)) || self.stap_in(lijst, rij, toets, window, cx),
        };
        if gedaan {
            cx.stop_propagation();
        }
    }

    fn stap_in(&mut self, lijst: Lijst, rij: Option<Rij>, toets: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let plek = rij.and_then(|rij| self.toetsen.plek_van(lijst, &rij));
        let naar = {
            let lijsten = self.toetsen.lijsten.borrow();
            let Some(rijen) = lijsten.get(&lijst) else { return false };
            stap(toets, lijst != Lijst::Tabs, plek, rijen.rijen.len()).map(|naar| rijen.rijen[naar].clone())
        };
        let Some(naar) = naar else { return false };
        if let Rij::Tab(root) = &naar {
            self.rol_naar(root);
        }
        self.toetsen.geef(lijst, &naar, window, cx);
        true
    }

    /// Wat links, rechts en wissen op deze rij doen. Geeft of er iets gebeurde.
    fn rij_toets(&mut self, lijst: Lijst, rij: Rij, toets: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match (rij, toets) {
            (Rij::Tab(root), "backspace" | "delete") if root != crate::thuis() => self.sluit_tab(root, window, cx),
            (Rij::Sessie(id), "left" | "right") => {
                let open = self.tabs.get(self.actief).and_then(|tab| tab.sessies.iter().find(|s| s.id == id)).map(|s| {
                    let gekozen = self.gekozen_id() == Some(id);
                    (!s.agents.is_empty(), s.agents_open.unwrap_or(gekozen))
                });
                match (open, toets) {
                    (Some((true, true)), "right") => return self.stap_in(lijst, Some(Rij::Sessie(id)), "down", window, cx),
                    (Some((true, open)), toets) if open == (toets == "left") => self.wissel_agents(id, open, cx),
                    _ => return false,
                }
            }
            (Rij::Agent(id, _), "left") => self.toetsen.geef(lijst, &Rij::Sessie(id), window, cx),
            (Rij::Boom(pad), "left" | "right") => {
                let open = self.tabs.get(self.actief).is_some_and(|tab| tab.open.contains_key(&pad));
                match (toets, open, pad.parent()) {
                    ("right", true, _) => return self.stap_in(lijst, Some(Rij::Boom(pad)), "down", window, cx),
                    ("right", false, _) if pad.is_dir() => self.klik_boom(&pad, cx),
                    ("left", true, _) => self.klik_boom(&pad, cx),
                    ("left", false, Some(ouder)) if self.toetsen.plek_van(lijst, &Rij::Boom(ouder.into())).is_some() => {
                        self.toetsen.geef(lijst, &Rij::Boom(ouder.into()), window, cx)
                    }
                    _ => return false,
                }
            }
            (Rij::Oud, "left" | "right") => {
                if self.tabs.get(self.actief).is_some_and(|tab| tab.oud_open == (toets == "left")) {
                    self.wissel_oud(cx);
                }
            }
            (Rij::Dag(dag), "left" | "right") => {
                if self.tabs.get(self.actief).is_some_and(|tab| tab.oud_dicht.contains(&dag) == (toets == "right")) {
                    self.wissel_dag(dag, cx);
                }
            }
            (Rij::Regel(id), "right") if lijst == Lijst::Menu => {
                let sub = match id {
                    "nieuw" => bestandsboom::Sub::Nieuw,
                    "pad" => bestandsboom::Sub::Pad,
                    _ => return false,
                };
                self.open_sub(sub, window, cx);
            }
            (Rij::Regel(_), "left" | "escape") if lijst == Lijst::Sub => {
                let id = if self.menu.as_ref().is_some_and(|menu| menu.heeft_sub(bestandsboom::Sub::Pad)) { "pad" } else { "nieuw" };
                self.zet_sub(None, cx);
                self.toetsen.geef(Lijst::Menu, &Rij::Regel(id), window, cx);
            }
            _ => return false,
        }
        true
    }

    /// Opent de lijst naast een regel van het menu en gaat erin.
    pub(super) fn open_sub(&mut self, sub: bestandsboom::Sub, window: &mut Window, cx: &mut Context<Self>) {
        self.zet_sub(Some(sub), cx);
        let eerste = match sub {
            bestandsboom::Sub::Nieuw => "soort-map",
            bestandsboom::Sub::Pad => "pad-root",
        };
        self.toetsen.geef(Lijst::Sub, &Rij::Regel(eerste), window, cx);
    }

    /// Opent het menu van een rij, onder haar eigen regel.
    fn menu_van(&mut self, rij: Rij, cx: &mut Context<Self>) -> bool {
        let vak = self.toetsen.plek.get();
        let plek = point(vak.left() + px(t::PAD), vak.bottom());
        match rij {
            Rij::Sessie(id) => self.sessie_menu = Some((id, plek)),
            Rij::Plus(map) => self.plus_menu = Some((map, plek)),
            Rij::Boom(pad) => self.open_menu(pad, plek, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Zet een sessie een plek hoger of lager binnen haar map, zoals slepen.
    fn schuif_sessie(&mut self, rij: Option<Rij>, omlaag: bool, cx: &mut Context<Self>) -> bool {
        let (Some(Rij::Sessie(id)), Some(tab)) = (rij, self.tabs.get(self.actief)) else { return false };
        let Some(map) = tab.sessies.iter().find(|s| s.id == id).map(|s| &s.map) else { return false };
        let groep: Vec<usize> = tab.sessies.iter().filter(|s| s.map == *map).map(|s| s.id).collect();
        let plek = groep.iter().position(|s| *s == id);
        let naast = plek.and_then(|plek| if omlaag { Some(plek + 1) } else { plek.checked_sub(1) }).and_then(|plek| groep.get(plek));
        if let Some(naast) = naast {
            self.verplaats_sessie(id, *naast, omlaag, cx);
        }
        true
    }

    /// Een pijl op de lijn naast een paneel verschuift haar.
    pub(super) fn rand_toets(&mut self, rand: Rand, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stap = match e.keystroke.key.as_str() {
            "left" => -STAP,
            "right" => STAP,
            _ => return,
        };
        let kolom = self.kolom_breedte(window);
        match rand {
            Rand::Kolom => {
                self.b_kolom = Some(kolom + stap);
                self.b_kolom = Some(self.kolom_breedte(window));
            }
            Rand::Git => {
                let Some(git) = self.tabs.get(self.actief).map(|tab| tab.git.clone()) else { return };
                self.b_git = Some(self.git_breedte(&git, window, cx) - stap);
                self.b_git = Some(self.git_breedte(&git, window, cx));
            }
            Rand::Naast => {
                let git = self.tabs.get(self.actief).filter(|_| self.git_open).map_or(0.0, |tab| self.git_breedte(&tab.git, window, cx));
                let breed = f32::from(window.viewport_size().width) - kolom - git;
                self.verdeel(breed, |deel| deel + stap / breed);
            }
        }
        self.rand_gesleept = true;
        self.bewaar_breedtes(cx);
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use super::stap;

    #[::core::prelude::v1::test]
    fn de_pijlen_blijven_in_de_lijst() {
        assert_eq!(stap("down", true, Some(1), 3), Some(2));
        assert_eq!(stap("down", true, Some(2), 3), Some(2));
        assert_eq!(stap("up", true, Some(0), 3), Some(0));
        // Een menu waarin nog niets de focus heeft.
        assert_eq!(stap("down", true, None, 3), Some(0));
        assert_eq!(stap("up", true, None, 3), Some(2));
        assert_eq!(stap("end", false, Some(0), 3), Some(2));
        assert_eq!(stap("right", false, Some(0), 3), Some(1));
        // De andere pijlen zijn voor de rij zelf.
        assert_eq!(stap("right", true, Some(0), 3), None);
        assert_eq!(stap("down", true, None, 0), None);
    }
}
