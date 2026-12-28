use gpui_kit::base::FocusTrapElement;

use super::*;
use crate::git::Weg;
use crate::instellingen::NaarTerminal;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Actie {
    Commit { push: bool },
    Push { nieuw: bool },
    Update,
    Checkout,
    Terug,
    Verwijder,
    Opruimen,
    UpdateAlles,
    Ophalen,
    Begin,
    MaakBranch,
    OpGithub,
}

pub(super) type Taak = Box<dyn FnOnce() -> Result<(), Fout> + Send>;

impl Actie {
    pub(super) fn bezig(self) -> &'static str {
        match self {
            Actie::Commit { .. } => taal::t("committen", "committing"),
            Actie::Push { .. } => taal::t("pushen", "pushing"),
            Actie::Update | Actie::UpdateAlles => taal::t("updaten", "updating"),
            Actie::Checkout => taal::t("checkout", "checking out"),
            Actie::Terug => taal::t("terugzetten", "restoring"),
            Actie::Verwijder => taal::t("verwijderen", "deleting"),
            Actie::Opruimen => taal::t("opruimen", "cleaning up"),
            Actie::Ophalen => taal::t("ophalen", "fetching"),
            Actie::Begin => taal::t("repo maken", "creating repo"),
            Actie::MaakBranch => taal::t("branch maken", "creating branch"),
            Actie::OpGithub => taal::t("op GitHub zetten", "publishing to GitHub"),
        }
    }

    pub(super) fn van_een_branch(self) -> bool {
        !matches!(self, Actie::Opruimen | Actie::UpdateAlles)
    }

    fn woord(self) -> (&'static str, &'static str) {
        match self {
            Actie::Commit { .. } => ("commit", "commit"),
            Actie::Push { .. } => ("push", "push"),
            Actie::Update => ("update", "update"),
            Actie::Checkout => ("checkout", "checkout"),
            Actie::Terug => ("terug", taal::t("zet terug", "restore")),
            Actie::Verwijder => ("verwijder", taal::t("verwijder", "delete")),
            Actie::Opruimen => ("opruimen", taal::t("opruimen", "clean up")),
            _ => ("", ""),
        }
    }
}

pub(super) fn bestanden(n: u32) -> String {
    format!("{n} {}", if n == 1 { taal::t("bestand", "file") } else { taal::t("bestanden", "files") })
}

pub(super) fn acties(repo: &Repo, b: &Branch) -> Vec<(Actie, String)> {
    let mut v = Vec::new();
    if b.map.is_some() && b.wijzigingen > 0 {
        v.push((Actie::Commit { push: false }, bestanden(b.wijzigingen)));
    }
    if repo.remote.is_some() && !b.alleen_origin {
        match &b.origin {
            None => v.push((Actie::Push { nieuw: true }, taal::t("nieuw", "new").to_string())),
            Some(o) if o.ahead > 0 && o.behind == 0 => v.push((Actie::Push { nieuw: false }, format!("↑{}", o.ahead))),
            _ => {}
        }
    }
    if let Some(o) = b.origin.as_ref().filter(|_| b.bij_te_werken()) {
        v.push((Actie::Update, format!("↓{}", o.behind)));
    }
    if !b.hier && b.map.is_none() {
        v.push((Actie::Checkout, String::new()));
    }
    if b.map.is_some() && b.geparkeerd > 0 {
        v.push((Actie::Terug, bestanden(b.geparkeerd)));
    }
    if gemerged(b) {
        v.push((Actie::Verwijder, String::new()));
    }
    if b.naam == repo.hoofd {
        let n = repo.branches.iter().filter(|b| gemerged(b)).count();
        if n > 0 {
            v.push((Actie::Opruimen, format!("{n} {}", taal::t("gemerged", "merged"))));
        }
    }
    v
}

pub(super) fn gemerged(b: &Branch) -> bool {
    b.merged_into.is_some() && b.alles_erin && !b.vast && b.map.is_none() && b.geparkeerd == 0 && b.origin.as_ref().is_none_or(|o| o.ahead == 0)
}

fn weg(b: &Branch) -> Weg {
    let op_remote = if b.alleen_origin { Some(b.h.clone()) } else { b.origin.as_ref().map(|o| o.h.clone()) };
    Weg { naam: b.naam.clone(), lokaal: (!b.alleen_origin).then(|| b.h.clone()), op_remote }
}

impl GitPaneel {
    pub(super) fn open_menu(&mut self, naam: String, plek: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_terug = window.focused(cx);
        self.menu = Some((naam, plek));
        window.focus(&self.menu_focus, cx);
        if window.last_input_was_keyboard() {
            cx.defer_in(window, |p, window, cx| _ = stap_in(&p.menu_focus, false, window, cx));
        }
        cx.notify();
    }

    pub(super) fn sluit_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terug) = self.menu_terug.take().filter(|_| self.menu_focus.contains_focused(window, cx)) {
            window.focus(&terug, cx);
        }
        self.menu = None;
        cx.notify();
    }

    fn menu_toets(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match e.keystroke.key.as_str() {
            "escape" => self.sluit_menu(window, cx),
            "up" => _ = stap_in(&self.menu_focus, true, window, cx),
            "down" => _ = stap_in(&self.menu_focus, false, window, cx),
            toets @ ("home" | "end") => while stap_in(&self.menu_focus, toets == "home", window, cx) {},
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn taak(&mut self, actie: Actie, naam: &str, cx: &mut Context<Self>) -> Option<(Taak, Option<Actie>)> {
        let (root, naam) = (self.root.clone(), naam.to_string());
        let repo = self.repo().cloned();
        let b = repo.as_ref().and_then(|r| r.branches.iter().find(|b| b.naam == naam));
        let taak: Taak = match actie {
            Actie::Commit { push } => {
                let daarna = push.then_some(Actie::Push { nieuw: b.is_none_or(|b| b.origin.is_none()) });
                return Some((self.commit_taak(cx)?, daarna));
            }
            Actie::Push { nieuw } => Box::new(move || git::push(&root, &naam, nieuw)),
            Actie::Update => {
                let map = b?.map.clone();
                Box::new(move || git::update(&root, &naam, map.as_deref()))
            }
            Actie::Checkout => Box::new(move || git::checkout(&root, &naam)),
            Actie::Terug => {
                let map = b.and_then(|b| b.map.clone()).unwrap_or(root);
                Box::new(move || git::haal_terug(&map, &naam))
            }
            Actie::Verwijder => {
                let weg = weg(b?);
                Box::new(move || git::verwijder(&root, &[weg]))
            }
            Actie::Opruimen => {
                let weg: Vec<Weg> = repo.as_ref()?.branches.iter().filter(|b| gemerged(b)).map(weg).collect();
                Box::new(move || git::verwijder(&root, &weg))
            }
            Actie::UpdateAlles => {
                let vertrouwd = self.vertrouwd;
                Box::new(move || git::update_alles(&root, vertrouwd))
            }
            Actie::Ophalen => {
                let vertrouwd = self.vertrouwd;
                Box::new(move || git::haal_op(&root, vertrouwd))
            }
            Actie::Begin => Box::new(move || git::begin(&root)),
            Actie::MaakBranch => Box::new(move || git::maak_branch(&root)),
            Actie::OpGithub => {
                let eigenaar = self.eigenaars.get(self.eigenaar)?.clone();
                Box::new(move || git::op_github(&root, &eigenaar))
            }
        };
        Some((taak, None))
    }

    pub(super) fn menu_vak(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (naam, plek) = self.menu.clone()?;
        let repo = self.repo()?;
        let b = repo.branches.iter().find(|b| b.naam == naam)?;
        let regel = |id: &'static str| div().id(id).flex().items_center().gap(px(thema::GAP)).h(px(thema::H_RIJ)).px(px(thema::PAD));
        let mut vak = crate::venster::menuvak(th).id("branchmenu").min_w(px(200.0)).max_w(px(320.0))
            .role(Role::Menu)
            .aria_label(naam.clone())
            .on_key_down(cx.listener(Self::menu_toets))
            .on_action(cx.listener(|p, _: &NaarTerminal, window, cx| {
                p.sluit_menu(window, cx);
                cx.propagate();
            }))
            .on_mouse_down_out(cx.listener(|p, _, window, cx| {
                if p.bezig.is_none() {
                    p.sluit_menu(window, cx);
                }
            }));
        if kort(&naam) != naam {
            let tekens: Vec<char> = naam.chars().collect();
            let regels = tekens.chunks(36).map(|r| div().child(r.iter().collect::<String>()));
            vak = vak.child(div().px(px(thema::PAD)).py(px(4.0)).text_color(rgb(th.mute)).children(regels)).child(crate::venster::scheiding(th));
        }
        let lijst = acties(repo, b);
        if lijst.is_empty() {
            vak = vak.child(regel("niets").text_color(rgb(th.mute)).child(taal::t("niets te doen", "nothing to do")));
        }
        let mut vorige_gevaarlijk = true;
        for (actie, rechts) in lijst {
            let gevaarlijk = matches!(actie, Actie::Verwijder | Actie::Opruimen);
            if gevaarlijk && !vorige_gevaarlijk {
                vak = vak.child(crate::venster::scheiding(th));
            }
            vorige_gevaarlijk = gevaarlijk;
            let (id, woord) = actie.woord();
            let kan = self.kan(actie);
            let rechts = if kan { rechts } else { taal::t("Claude bezig", "Claude working").to_string() };
            let tak = naam.clone();
            vak = vak.child(
                regel(id)
                    .text_color(rgb(if !kan { th.mute } else if gevaarlijk { th.bad } else { th.ink }))
                    .child(div().flex_1().child(woord))
                    .child(div().text_color(rgb(th.mute)).child(rechts.clone()))
                    .when(kan, |d| {
                        let naam = if rechts.is_empty() { woord.to_string() } else { format!("{woord}, {rechts}") };
                        d.hover(|d| d.bg(rgb(th.sel))).bedien(Role::MenuItem, naam, th).on_click(cx.listener(move |p, _, window, cx| match actie {
                            Actie::Commit { .. } => p.open_commit(tak.clone(), window, cx),
                            _ => p.doe(actie, tak.clone(), window, cx),
                        }))
                    }),
            );
        }
        Some(deferred(anchored().position(plek).snap_to_window_with_margin(px(8.0)).child(vak.focus_trap("branchmenu-focus", &self.menu_focus))).with_priority(1).into_any_element())
    }
}
