//! Het git-paneel: de branches van de repo als graaf, rechts naast de terminal. Een klik op een branch
//! opent zijn menu: commit, push, update, checkout en verwijderen; bij de hoofdbranch ook opruimen.
//! Commit opent de commit view op de plek van de graaf.
//! De stijl komt uit `stijl/design-system/components/GitPaneel`:
//! recht, de namen getrapt boven de lijnen, de dagen rechts op hun lijn.
//!
//! `indeling` rekent uit waar alles staat, `tekening` tekent wat in beeld is, `menu` is het menu van een
//! branch, `staten` toont wat er mis of nog niet klaar is, en `commit` is de commit view.

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::{Datelike, Local, TimeZone, Timelike};
use gpui_kit::{prelude::FluentBuilder, *};

use crate::git::{self, Branch, Commit, Fout, Repo, Soort};
use crate::openen::GitHub;
use crate::opslag::slot;
use crate::taal;
use crate::thema::{self as t, Thema};
use crate::toegankelijk::{Bedien, knop, Rol, ring, rol, stap_in, zichtbaar};

mod commit;
mod indeling;
mod menu;
mod staten;
mod tekening;
#[cfg(test)]
mod tests;

use indeling::{Indeling, Staat};
use menu::Actie;
use staten::Melding;
#[cfg(feature = "schermafdruk")]
pub use tekening::svg;
use tekening::*;

/// Zo oud mogen de gelezen branches zijn als het paneel open is.
const VERVERS: Duration = Duration::from_secs(20);
/// Zolang er nog geen branches zijn kijkt het paneel vaker: dan ben ik er net mee bezig.
const VERVERS_LEEG: Duration = Duration::from_secs(3);
/// Zo vaak haalt het paneel op bij GitHub, zolang het open is.
const OPHALEN: Duration = Duration::from_secs(300);

// de maten van de graaf
const LW: f32 = 43.0; // afstand tussen twee lijnen
const X0: f32 = 22.0; // de eerste lijn
const RHMIN: f32 = 26.0; // kleinste afstand tussen twee rijen
const RN: f32 = 18.0; // een regel in de kop met de namen
const RUIMTE: f32 = 4.0; // kleinste afstand tussen twee randen
const LIJN: f32 = 1.5;
const PUNT: f32 = 3.0;
const KOP: f32 = 6.5;
const KOP_LIJN: f32 = 2.0;
/// Breedte van een teken in JetBrains Mono, per px lettergrootte.
const TEKEN: f32 = 0.6;
/// Smaller kan het paneel niet: dan passen de knoppen van de commit view niet meer.
pub const SMALST: f32 = 230.0;
/// Zo breed is het paneel vanzelf minstens.
const VANZELF: f32 = 270.0;

/// Wat voor map dit is.
#[derive(Clone, Copy, PartialEq)]
enum Map {
    /// Nog niet gelezen.
    Onbekend,
    GeenGit,
    GeenRepo,
    Repo,
    /// Git kan er niets mee; de reden staat in `lees_fout`.
    Fout,
}

pub struct GitPaneel {
    root: PathBuf,
    lezer: Arc<Mutex<git::Lezer>>,
    map: Map,
    lees_fout: Option<Melding>,
    /// Wat er gelezen is, met waar alles in de graaf staat.
    ind: Option<Rc<Indeling>>,
    staat: Staat,
    leest: bool,
    gelezen: Option<Instant>,
    /// Hoe ver ik naar beneden scrolde. Het tekenen begrenst het op de onderkant.
    schuif: Rc<Cell<f32>>,
    /// Hoe ver ik opzij scrolde, als de graaf breder is dan het paneel. Het tekenen begrenst het ook.
    opzij: Rc<Cell<f32>>,
    /// Ik zei zelf dat deze repo zijn eigen programma's mag starten.
    vertrouwd: bool,
    /// Hoeveel oudere commits per branch gelezen worden.
    diep: usize,
    oorsprong: Rc<Cell<Point<Pixels>>>,
    doelen: Rc<RefCell<Vec<Doel>>>,
    /// Waar de repo op GitHub kan komen, en welke gekozen is.
    eigenaars: Vec<String>,
    eigenaar: usize,
    /// Waarom er geen eigenaars zijn.
    gh_fout: Option<Melding>,
    gh_leest: bool,
    zichtbaar: bool,
    opgehaald: Option<Instant>,
    haalt_op: bool,
    ophaal_fout: Option<Melding>,
    /// Claude is bezig in deze repo: dan geen checkout, want die verandert de bestanden onder Claude.
    claude_bezig: bool,
    /// Hoe breed de graaf in beeld is, en hoe hoog.
    maat: Rc<Cell<Size<Pixels>>>,
    /// De graaf is voor Tab één halte; de pijlen kiezen erin wat Enter aanklikt.
    focus: FocusHandle,
    gekozen: Option<Klik>,
    /// Het menu van een branch: de naam en waar ik klikte.
    menu: Option<(String, Point<Pixels>)>,
    menu_focus: FocusHandle,
    /// Wat de focus had voor het menu openging.
    menu_terug: Option<FocusHandle>,
    /// De commit view, zolang hij open is: dan staat hij op de plek van de graaf.
    commit: Option<commit::CommitView>,
    /// Wat Jera nu doet, zoals "pushen feat/x".
    bezig: Option<String>,
    fout: Option<Melding>,
}

impl GitPaneel {
    pub fn new(root: PathBuf, cx: &App) -> Self {
        Self {
            root,
            lezer: Arc::default(),
            map: Map::Onbekend,
            lees_fout: None,
            ind: None,
            staat: Staat::default(),
            leest: false,
            gelezen: None,
            schuif: Rc::default(),
            opzij: Rc::default(),
            vertrouwd: false,
            diep: git::DIEP,
            oorsprong: Rc::default(),
            doelen: Rc::default(),
            eigenaars: Vec::new(),
            eigenaar: 0,
            gh_fout: None,
            gh_leest: false,
            zichtbaar: false,
            opgehaald: None,
            haalt_op: false,
            ophaal_fout: None,
            claude_bezig: false,
            maat: Rc::default(),
            focus: cx.focus_handle().tab_stop(true),
            gekozen: None,
            menu: None,
            menu_focus: cx.focus_handle(),
            menu_terug: None,
            commit: None,
            bezig: None,
            fout: None,
        }
    }

    fn repo(&self) -> Option<&Arc<Repo>> {
        self.ind.as_ref().map(|i| &i.repo)
    }

    fn heeft_remote(&self) -> bool {
        self.repo().is_some_and(|r| r.remote.is_some())
    }

    pub fn zet_claude_bezig(&mut self, bezig: bool, cx: &mut Context<Self>) {
        if bezig != self.claude_bezig {
            self.claude_bezig = bezig;
            cx.notify();
        }
    }

    /// Geen checkout zolang Claude bezig is.
    fn kan(&self, actie: Actie) -> bool {
        !(actie == Actie::Checkout && self.claude_bezig)
    }

    /// Doet een actie op de achtergrond, en leest daarna opnieuw.
    fn doe(&mut self, actie: Actie, naam: String, window: &mut Window, cx: &mut Context<Self>) {
        // ook via `Opnieuw`: een checkout verandert de bestanden onder Claude
        if self.bezig.is_some() || !self.kan(actie) {
            return;
        }
        let Some((taak, daarna)) = self.taak(actie, &naam, cx) else { return };
        let woord = actie.bezig();
        self.bezig = Some(if naam.is_empty() || !actie.van_een_branch() { woord.to_string() } else { format!("{woord} {}", kort(&naam)) });
        self.fout = None;
        self.sluit_menu(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let uitkomst = cx.background_executor().spawn(async move { veilig(taak) }).await;
            let _ = this.update_in(cx, |p, window, cx| {
                p.bezig = None;
                p.gelezen = None;
                match uitkomst {
                    Ok(()) => {
                        if matches!(actie, Actie::Commit { .. }) {
                            p.stop_commit(window, cx);
                        }
                        if matches!(actie, Actie::Push { .. } | Actie::Update | Actie::UpdateAlles) {
                            p.ophaal_fout = None;
                        }
                        if let Some(push) = daarna {
                            p.doe(push, naam, window, cx);
                            return;
                        }
                    }
                    Err(fout) => {
                        git::noteer(woord, &fout);
                        p.fout = Some(Melding::new(fout, Some((actie, naam))));
                        if matches!(actie, Actie::Commit { .. }) {
                            p.lees_bestanden(window, cx);
                        }
                    }
                }
                p.ververs(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Hoe breed het paneel vanzelf is.
    pub fn breedte(&self) -> f32 {
        self.ind.as_ref().map_or(VANZELF, |i| i.vanzelf())
    }

    /// Of het paneel open staat. Bij het openen leest het opnieuw en haalt het meteen op.
    pub fn zet_zichtbaar(&mut self, open: bool) {
        if open && !self.zichtbaar {
            self.opgehaald = None;
            self.gelezen = None;
        }
        self.zichtbaar = open;
    }

    /// Haalt op bij GitHub als het paneel open is en het langer dan `OPHALEN` geleden is.
    fn haal_op(&mut self, cx: &mut Context<Self>) {
        // niet tijdens een actie: twee keer ophalen tegelijk laat er een mislukken
        if !self.zichtbaar || self.haalt_op || self.bezig.is_some() || !self.heeft_remote() {
            return;
        }
        if self.opgehaald.is_some_and(|t| t.elapsed() < OPHALEN) {
            return;
        }
        self.haalt_op = true;
        let root = self.root.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let uitkomst = cx.background_executor().spawn(async move { veilig(|| git::haal_op(&root)) }).await;
            let _ = this.update(cx, |p, cx| {
                p.haalt_op = false;
                p.opgehaald = Some(Instant::now());
                p.gelezen = None;
                match uitkomst {
                    Ok(()) => p.ophaal_fout = None,
                    // zonder netwerk mislukt het elke keer hetzelfde: dat hoeft maar een keer in het logboek
                    Err(fout) if p.ophaal_fout.as_ref().is_some_and(|m| m.fout.soort == fout.soort) => {}
                    // een sessie haalde net zelf op
                    Err(fout) if fout.soort == Soort::Slot => {}
                    Err(fout) => {
                        git::noteer("ophalen", &fout);
                        p.ophaal_fout = Some(Melding::new(fout, Some((Actie::Ophalen, String::new()))));
                    }
                }
                p.ververs(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Leest de branches opnieuw als ze te oud zijn. Met het paneel dicht alleen de eerste keer, zodat ze klaarstaan,
    /// en na een actie.
    pub fn ververs(&mut self, cx: &mut Context<Self>) {
        self.haal_op(cx);
        let grens = if self.repo().is_some_and(|r| !r.branches.is_empty()) { VERVERS } else { VERVERS_LEEG };
        if self.leest || self.gelezen.is_some_and(|t| !self.zichtbaar || t.elapsed() < grens) {
            return;
        }
        self.leest = true;
        let (root, diep, lezer, vertrouwd) = (self.root.clone(), self.diep, self.lezer.clone(), self.vertrouwd);
        let lees = move || {
            if !vertrouwd {
                git::mag_lezen(&root)?;
            }
            // na een panic halverwege klopt wat hij onthield misschien niet: de volgende keer begint hij leeg
            let mut lezer = slot(&lezer);
            let mut nu = std::mem::take(&mut *lezer);
            #[cfg(feature = "schermafdruk")]
            let begin = Instant::now();
            let gelezen = nu.lees(&root, diep);
            #[cfg(feature = "schermafdruk")]
            crate::meet::git_gelezen(begin.elapsed());
            *lezer = nu;
            gelezen
        };
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let gelezen = cx.background_executor().spawn(async move { veilig(lees) }).await;
            let _ = this.update(cx, |p, cx| {
                p.leest = false;
                p.gelezen = Some(Instant::now());
                p.neem_over(gelezen, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn neem_over(&mut self, gelezen: Result<Option<Repo>, Fout>, cx: &mut Context<Self>) {
        let fout = match gelezen {
            Ok(repo) => {
                self.map = if repo.is_some() { Map::Repo } else { Map::GeenRepo };
                self.lees_fout = None;
                self.ind = repo.map(|repo| Rc::new(Indeling::new(Arc::new(repo), &self.staat)));
                self.lees_eigenaars(cx);
                return;
            }
            Err(fout) => fout,
        };
        if fout.soort == Soort::GeenGit {
            (self.map, self.ind) = (Map::GeenGit, None);
            return;
        }
        // dezelfde fout als net: laat staan wat ik openklapte, en noteer hem niet nog eens
        if self.lees_fout.as_ref().is_none_or(|m| m.fout != fout) {
            git::noteer("lezen", &fout);
            // te lang of even op slot: de vorige keer klopt nog
            if self.ind.is_none() {
                self.map = Map::Fout;
            }
            self.lees_fout = Some(Melding::new(fout, None));
        }
    }

    /// Wat ik openklapte veranderde: rekent de graaf opnieuw uit.
    fn deel_in(&mut self) {
        if let Some(ind) = &self.ind {
            self.ind = Some(Rc::new(Indeling::new(ind.repo.clone(), &self.staat)));
        }
    }

    /// Leest verder terug in de tijd. Leest het paneel al, dan vraagt het tekenen er daarna opnieuw om.
    fn lees_verder(&mut self, cx: &mut Context<Self>) {
        // lukt het lezen niet, dan probeert `ververs` het later weer; anders vraagt het tekenen er meteen opnieuw om
        let Some(diep) = dieper(self.diep).filter(|_| !self.leest && self.lees_fout.is_none()) else { return };
        self.diep = diep;
        self.gelezen = None;
        self.ververs(cx);
    }

    /// Een knop als de muis erin staat, anders het dichtstbijzijnde punt binnen 30 px opzij en 20 px
    /// boven of onder. Punten op een lijn liggen dichter bij elkaar, dus langs een lijn zit geen gat.
    fn doel_op(&self, positie: Point<Pixels>) -> Option<usize> {
        let p = positie - self.oorsprong.get();
        let (x, y) = (f32::from(p.x), f32::from(p.y));
        let doelen = self.doelen.borrow();
        if let Some(i) = doelen.iter().rposition(|d| !d.punt && (x - d.x).abs() <= d.rx && (y - d.y).abs() <= d.ry) {
            return Some(i);
        }
        doelen
            .iter()
            .enumerate()
            .filter(|(_, d)| d.punt)
            .filter_map(|(i, d)| {
                let (dx, dy) = ((x - d.x).abs(), (y - d.y).abs());
                (dx <= 30.0 && dy <= 20.0).then_some((i, dx * dx + 2.0 * dy * dy))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    fn klik(&mut self, klik: Klik, plek: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        match klik {
            Klik::Groep(key) => {
                if !self.staat.open.remove(&key) {
                    self.staat.open.insert(key);
                }
                self.deel_in();
            }
            Klik::Agents => {
                self.staat.agents = !self.staat.agents;
                self.deel_in();
            }
            Klik::Meer => {
                self.staat.alles = !self.staat.alles;
                self.deel_in();
            }
            Klik::UpdateAlles => self.doe(Actie::UpdateAlles, String::new(), window, cx),
            Klik::Branch(naam) => self.open_menu(naam, plek, window, cx),
            // een klik op het open bolletje opent meteen de commit view
            Klik::Commit(naam) => self.open_commit(naam, window, cx),
        }
    }

    /// De toetsen van de graaf: de pijlen kiezen, Enter en spatie klikken op wat gekozen is, en PageUp en PageDown
    /// schuiven door de tijd.
    fn graaf_toets(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let toets = e.keystroke.key.as_str();
        if e.keystroke.modifiers.modified() {
            return;
        }
        let gekozen = {
            let doelen = self.doelen.borrow();
            let volgorde = volgorde(&doelen);
            let nu = volgorde.iter().position(|&i| Some(&doelen[i].klik) == self.gekozen.as_ref()).unwrap_or(0);
            match toets {
                "enter" | "space" => volgorde.get(nu).map(|&i| (&doelen[i], true)),
                _ => stap(&doelen, &volgorde, nu, toets).map(|plek| (&doelen[volgorde[plek]], false)),
            }
            .map(|(doel, klik)| (doel.klik.clone(), doel.x, doel.y, klik))
        };
        let maat = self.maat.get();
        match (gekozen, rol(&e.keystroke, maat.height)) {
            (Some((klik, x, y, true)), _) => {
                if self.bezig.is_none() {
                    self.fout = None;
                }
                self.gekozen = Some(klik.clone());
                self.klik(klik, self.oorsprong.get() + point(px(x), px(y)), window, cx);
            }
            (Some((klik, x, ..)), _) => {
                self.gekozen = Some(klik);
                // in een smal paneel ligt een deel achter de rand
                let ruim = f32::from(maat.width) - LW;
                self.opzij.set(self.opzij.get().clamp((x - ruim).max(0.0), (x - LW).max(0.0)));
            }
            (None, Some(Rol::Op(y))) => self.schuif.set((self.schuif.get() + y).max(0.0)),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Hoe een doel in de graaf heet voor een schermlezer.
    fn doel_naam(ind: &Indeling, staat: &Staat, doel: &Doel) -> String {
        let repo = &ind.repo;
        let branch = |naam: &str| repo.branches.iter().find(|b| b.naam == naam);
        match &doel.klik {
            Klik::Branch(naam) => {
                let Some(b) = branch(naam) else { return naam.clone() };
                let (voor, achter) = b.origin.as_ref().map_or((0, 0), |o| (o.ahead, o.behind));
                let delen = [
                    b.hier.then(|| taal::t("uitgecheckt", "checked out").to_string()),
                    (b.wijzigingen > 0).then(|| menu::bestanden(b.wijzigingen)),
                    (voor > 0).then(|| format!("{voor} {}", taal::t("te pushen", "to push"))),
                    (achter > 0).then(|| format!("{achter} {}", taal::t("te halen", "to pull"))),
                ];
                std::iter::once(naam.clone()).chain(delen.into_iter().flatten()).collect::<Vec<_>>().join(", ")
            }
            Klik::Commit(naam) => format!("commit, {naam}, {}", menu::bestanden(branch(naam).map_or(0, |b| b.wijzigingen))),
            Klik::Groep(_) => {
                let naam = doel.lijn.map(|i| ind.branch(i).naam.clone()).unwrap_or_default();
                format!("commits, {naam}")
            }
            klik => {
                let knoppen = knoppen(repo, staat, ind.verborgen);
                knoppen.into_iter().find(|(_, k)| k == klik).map(|(woord, _)| woord.trim_end_matches([' ', '▾', '▸']).to_string()).unwrap_or_default()
            }
        }
    }

    /// Over de tekening heen: de ring om wat gekozen is, en voor een schermlezer elk doel met zijn naam. Een klik van de
    /// schermlezer komt als muisklik bij de graaf.
    #[allow(clippy::too_many_arguments)]
    fn over_graaf(ind: &Indeling, staat: &Staat, doelen: &[Doel], gekozen: Option<&Klik>, ring_om: bool, opzij: f32, th: &Thema, window: &Window) -> AnyElement {
        let lezer = window.is_a11y_active();
        if !lezer && !ring_om {
            return Empty.into_any_element();
        }
        let volgorde = volgorde(doelen);
        let nu = volgorde.iter().position(|&i| Some(&doelen[i].klik) == gekozen).unwrap_or(0);
        let vakken = volgorde.iter().enumerate().filter(|(plek, _)| lezer || ring_om && *plek == nu).map(|(plek, &i)| {
            let doel = &doelen[i];
            let vak = div().absolute().left(px(doel.x - doel.rx - opzij)).top(px(doel.y - doel.ry)).w(px(2.0 * doel.rx)).h(px(2.0 * doel.ry));
            let vak = if ring_om && plek == nu { ring(vak, th) } else { vak };
            let vak = vak.id(("doel", plek)).role(Role::Button).aria_label(Self::doel_naam(ind, staat, doel));
            let vak = match &doel.klik {
                Klik::Groep(key) => vak.aria_expanded(staat.open.contains(key)),
                Klik::Agents => vak.aria_expanded(staat.agents),
                Klik::Meer => vak.aria_expanded(staat.alles),
                _ => vak,
            };
            if plek == nu { vak.aria_active_descendant() } else { vak }
        });
        div().relative().size_full().children(vakken.collect::<Vec<_>>()).into_any_element()
    }

    /// De branches als graaf.
    fn graaf(&mut self, ind: Rc<Indeling>, th: &'static Thema, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let staat = self.staat.clone();
        let (oorsprong, doelen, paneel) = (self.oorsprong.clone(), self.doelen.clone(), cx.weak_entity());
        let (schuif, opzij, maat) = (self.schuif.clone(), self.opzij.clone(), self.maat.clone());
        let (gekozen, ring_om) = (self.gekozen.clone(), zichtbaar(&self.focus, window));
        div()
            .id("git-paneel")
            .role(Role::Group)
            .aria_label("git")
            .track_focus(&self.focus)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_key_down(cx.listener(Self::graaf_toets))
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                let delta = e.delta.pixel_delta(window.line_height());
                let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                // één richting tegelijk: anders schuift de graaf opzij terwijl ik naar beneden scrol
                if dx.abs() > dy.abs() {
                    this.opzij.set((this.opzij.get() - dx).max(0.0));
                } else {
                    this.schuif.set((this.schuif.get() - dy).max(0.0));
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    if this.bezig.is_none() {
                        this.fout = None;
                    }
                    if let Some(i) = this.doel_op(e.position) {
                        let klik = this.doelen.borrow()[i].klik.clone();
                        this.klik(klik, e.position, window, cx);
                    }
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    move |vak, window, cx| {
                        // in een smaller paneel houdt de graaf zijn breedte: de rest ligt achter de rand
                        let breed = px(ind.breed).max(vak.size.width);
                        opzij.set(opzij.get().min(f32::from(breed - vak.size.width)));
                        let bounds = Bounds::new(point(vak.left() - px(opzij.get()), vak.top()), size(breed, vak.size.height));
                        oorsprong.set(bounds.origin);
                        maat.set(vak.size);
                        let rand = opzij.get() + f32::from(vak.size.width);
                        let tek = teken(&ind, &staat, schuif.get(), f32::from(breed), rand, f32::from(bounds.size.height), th);
                        schuif.set(tek.schuif);
                        let mut over = Self::over_graaf(&ind, &staat, &tek.doelen, gekozen.as_ref(), ring_om, opzij.get(), th, window);
                        over.prepaint_as_root(vak.origin, vak.size.into(), window, cx);
                        (bounds, tek, over)
                    },
                    move |_, (bounds, tek, mut over), window, cx| {
                        verf(&tek, bounds, th, window, cx);
                        over.paint(window, cx);
                        *doelen.borrow_mut() = tek.doelen;
                        if tek.lees_verder {
                            let _ = paneel.update(cx, |p, cx| p.lees_verder(cx));
                        }
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
}

/// Hoeveel oudere commits de volgende keer, zolang er meer te lezen kan zijn.
fn dieper(diep: usize) -> Option<usize> {
    (diep < git::MEEST).then(|| diep.saturating_mul(4).min(git::MEEST))
}

/// Doet werk op de achtergrond; een panic daarin is een fout in beeld, en geen actie die blijft hangen.
fn veilig<T>(werk: impl FnOnce() -> Result<T, Fout>) -> Result<T, Fout> {
    crate::crash::veilig(werk).unwrap_or_else(|| Err(Fout::new(Soort::Anders, "")))
}

impl Render for GitPaneel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        let rijen = if self.commit.is_none() { self.staat_rijen(th, cx) } else { Vec::new() };
        let melding = self.melding_vak(th, cx);
        let inhoud = match (self.commit_vak(th, cx), self.ind.clone()) {
            (Some(vak), _) => vak,
            (None, Some(ind)) if !ind.l.is_empty() => self.graaf(ind, th, window, cx),
            _ => self.leeg_vak(th, cx),
        };
        div().flex().flex_col().h_full().children(rijen).children(melding).child(inhoud).children(self.menu_vak(th, cx))
    }
}
