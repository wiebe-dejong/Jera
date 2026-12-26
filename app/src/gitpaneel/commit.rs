//! De commit view: zolang ik commit staat hij op de plek van de graaf. De bestanden die nog niet
//! gecommit zijn, elk met een vinkje, het bericht (Claude stelt het voor) en `commit` en `commit en push`.

use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

use gpui_kit::base::input::{Input, InputEvent, InputState, Textarea, TextareaState};

use super::menu::Taak;
use super::staten::kruis;
use super::*;
use crate::git::Wijziging;
use crate::toegankelijk::{TAB_ERUIT, tab_eruit, veld_naam};

/// Zo lang na het openen of het laatste vinkje schrijft Claude een voorstel. Zo is er tijd om het niet te doen.
const WACHT: Duration = Duration::from_millis(800);

/// Wat Claude met het bericht doet.
enum Claude {
    /// Claude Code staat niet op deze Mac.
    Ontbreekt,
    Uit,
    /// Schrijft, of begint daar zo mee. Gaat dit aan, dan stopt hij.
    Schrijft(Arc<AtomicBool>),
    /// Zijn voorstel staat in het veld.
    Klaar,
}

pub(super) struct CommitView {
    branch: String,
    map: PathBuf,
    bestanden: Vec<Wijziging>,
    /// De bestanden zijn gelezen, of dat mislukte.
    gelezen: bool,
    /// De paden zonder vinkje: die gaan niet mee.
    uit: HashSet<String>,
    invoer: Entity<TextareaState>,
    /// De naam en het mailadres voor git, zolang die niet ingesteld zijn.
    wie: Option<[Entity<InputState>; 2]>,
    /// Het voorstel van Claude dat in het veld staat. Staat er iets anders, dan heb ik getypt.
    voorstel: String,
    claude: Claude,
    /// Telt op bij elk voorstel: een ouder voorstel dat later binnenkomt telt niet meer.
    ronde: u32,
    /// De lijst met bestanden is voor Tab één halte: de pijlen kiezen een regel, spatie zet het vinkje.
    focus: FocusHandle,
    regel: usize,
    greep: UniformListScrollHandle,
    /// Wat de focus had voordat de commit view openging.
    terug: Option<FocusHandle>,
    _volg: Vec<Subscription>,
}

impl CommitView {
    fn gekozen(&self) -> Vec<Wijziging> {
        self.bestanden.iter().filter(|w| !self.uit.contains(&w.pad)).cloned().collect()
    }

    /// De naam en het mailadres die ik invulde, als git ze nog niet kende.
    fn wie(&self, cx: &App) -> Option<[String; 2]> {
        self.wie.as_ref().map(|velden| velden.each_ref().map(|v| v.read(cx).value().trim().to_string()))
    }

    /// Of alles er is voor een commit: een bestand, een bericht en wie ik ben.
    fn compleet(&self, cx: &App) -> bool {
        self.bestanden.iter().any(|w| !self.uit.contains(&w.pad))
            && !self.invoer.read(cx).value().trim().is_empty()
            && self.wie(cx).is_none_or(|w| w.iter().all(|s| !s.is_empty()))
    }

    fn stop_claude(&mut self) {
        if let Claude::Schrijft(stop) = &self.claude {
            stop.store(true, Ordering::Relaxed);
            self.claude = Claude::Uit;
        }
        self.ronde += 1;
    }
}

impl Drop for CommitView {
    fn drop(&mut self) {
        self.stop_claude();
    }
}

impl GitPaneel {
    /// Opent de commit view van een branch. Claude schrijft een voorstel voor het bericht, tenzij dat uit staat.
    pub(super) fn open_commit(&mut self, naam: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = self.repo() else { return };
        let ongeboren = repo.ongeboren.as_ref().is_some_and(|(b, _)| *b == naam);
        let map = if ongeboren { Some(repo.top.clone()) } else { repo.branches.iter().find(|b| b.naam == naam).and_then(|b| b.map.clone()) };
        let Some(map) = map else { return };
        let invoer = cx.new(|cx| {
            // het veld groeit mee met het bericht; Enter en ⌘Enter commit, Shift+Enter is een nieuwe regel
            let mut veld = TextareaState::new(window, cx).auto_grow(1, 5).submit_on_enter(true);
            veld.set_placeholder(taal::t("bericht", "message"), window, cx);
            veld.set_accessibility(veld_naam(taal::t("bericht", "message")));
            veld
        });
        // eerst het menu dicht: wat daarvoor de focus had krijgt hem na de commit terug
        self.sluit_menu(window, cx);
        let terug = window.focused(cx);
        invoer.update(cx, |veld, cx| veld.focus(window, cx));
        let volg = cx.subscribe_in(&invoer, window, move |this, _, event, window, cx| {
            match event {
                InputEvent::PressEnter { shift: false, .. } => this.bevestig(false, window, cx),
                // de knoppen hangen af van wat er staat
                InputEvent::Change => cx.notify(),
                _ => {}
            }
        });
        let claude = if crate::programma::vind("claude").is_none() { Claude::Ontbreekt } else { Claude::Uit };
        self.fout = None;
        self.commit = Some(CommitView {
            branch: naam,
            map: map.clone(),
            bestanden: Vec::new(),
            gelezen: false,
            uit: HashSet::new(),
            invoer: invoer.clone(),
            wie: None,
            voorstel: String::new(),
            claude,
            ronde: 0,
            focus: cx.focus_handle().tab_stop(true),
            regel: 0,
            greep: UniformListScrollHandle::new(),
            terug,
            _volg: vec![volg],
        });
        if crate::instellingen::bericht_van_claude() {
            self.stel_voor(window, cx);
        }
        self.lees_bestanden(window, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let Some((naam, mail)) = cx.background_executor().spawn(async move { crate::crash::veilig(|| git::naam_en_mail(&map)) }).await else { return };
            if naam.is_some() && mail.is_some() {
                return;
            }
            let _ = this.update_in(cx, |p, window, cx| {
                let Some(view) = p.commit.as_mut().filter(|v| v.invoer == invoer) else { return };
                let mut veld = |plaats: &'static str, waarde: Option<String>| {
                    cx.new(|cx| {
                        let mut veld = InputState::new(window, cx);
                        veld.set_placeholder(plaats, window, cx);
                        veld.set_accessibility(veld_naam(plaats));
                        veld.set_value(waarde.unwrap_or_default(), window, cx);
                        veld
                    })
                };
                let wie = [veld(taal::t("jouw naam in git", "your name in git"), naam), veld(taal::t("jouw e-mail in git", "your email in git"), mail)];
                view._volg.extend(wie.iter().map(|v| cx.observe(v, |_, _, cx| cx.notify())));
                view.wie = Some(wie);
                cx.notify();
            });
        })
        .detach();
    }

    /// Leest wat er niet gecommit is in de map van de commit view. De vinkjes blijven zoals ze staan.
    pub(super) fn lees_bestanden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = &self.commit else { return };
        let (map, invoer) = (view.map.clone(), view.invoer.clone());
        cx.spawn_in(window, async move |this, cx| {
            let gelezen = cx.background_executor().spawn(async move { veilig(|| git::wijzigingen(&map)) }).await;
            let _ = this.update(cx, |p, cx| {
                let Some(view) = p.commit.as_mut().filter(|v| v.invoer == invoer) else { return };
                view.gelezen = true;
                match gelezen {
                    Ok(bestanden) => view.bestanden = bestanden,
                    Err(fout) => {
                        git::noteer("wijzigingen", &fout);
                        p.fout = Some(Melding::new(fout, None));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Sluit de commit view en geeft de focus terug aan wat hem had.
    pub(super) fn stop_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.commit.take().and_then(|mut v| v.terug.take()) {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn sluit_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bezig.is_none() {
            self.fout = None;
            self.stop_commit(window, cx);
        }
    }

    fn bevestig(&mut self, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tak) = self.commit.as_ref().map(|v| v.branch.clone()) else { return };
        self.doe(Actie::Commit { push }, tak, window, cx);
    }

    /// Wat er moet gebeuren voor een commit, of niets als er nog iets ontbreekt.
    pub(super) fn commit_taak(&mut self, cx: &mut Context<Self>) -> Option<Taak> {
        let view = self.commit.as_mut().filter(|v| v.compleet(cx))?;
        let bericht = view.invoer.read(cx).value().trim().to_string();
        let (gekozen, map, branch) = (view.gekozen(), view.map.clone(), view.branch.clone());
        let wie = view.wie(cx);
        view.stop_claude();
        Some(Box::new(move || {
            if let Some([naam, mail]) = wie {
                git::zet_naam_en_mail(&map, &naam, &mail)?;
            }
            git::commit(&map, &branch, &bericht, &gekozen)
        }))
    }

    /// Zet het vinkje van een bestand aan of uit. Het voorstel volgt de bestanden met een vinkje.
    fn wissel(&mut self, pad: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.commit.as_mut() else { return };
        if !view.uit.remove(pad) {
            view.uit.insert(pad.to_string());
        }
        // typte ik zelf iets, of wilde ik geen voorstel, dan blijft het daarbij
        let volgt = matches!(view.claude, Claude::Schrijft(_) | Claude::Klaar) && view.invoer.read(cx).value() == view.voorstel;
        if volgt {
            self.stel_voor(window, cx);
        }
        cx.notify();
    }

    /// Laat Claude het bericht schrijven voor de bestanden met een vinkje. Wat ik zelf typ blijft staan.
    fn stel_voor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.commit.as_mut().filter(|v| !matches!(v.claude, Claude::Ontbreekt)) else { return };
        view.stop_claude();
        let stop = Arc::new(AtomicBool::new(false));
        view.claude = Claude::Schrijft(stop.clone());
        let (ronde, invoer) = (view.ronde, view.invoer.clone());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(WACHT).await;
            // de vinkjes van nu; is de lijst er nog niet, dan even later
            let gekozen = loop {
                let nu = this.read_with(cx, |p, _| {
                    let view = p.commit.as_ref().filter(|v| v.invoer == invoer && v.ronde == ronde)?;
                    Some((view.map.clone(), view.gekozen(), view.gelezen))
                });
                match nu {
                    Ok(Some((_, _, false))) => cx.background_executor().timer(WACHT).await,
                    Ok(Some((map, gekozen, true))) => break (!gekozen.is_empty()).then_some((map, gekozen)),
                    _ => return,
                }
            };
            let bericht = match gekozen {
                Some((map, gekozen)) => cx.background_executor().spawn(async move { veilig(|| git::bericht(&map, &gekozen, &stop)) }).await.map(Some),
                None => Ok(None),
            };
            let _ = this.update_in(cx, |p, window, cx| {
                let Some(view) = p.commit.as_mut().filter(|v| v.invoer == invoer && v.ronde == ronde) else { return };
                view.claude = Claude::Uit;
                match bericht {
                    Ok(Some(bericht)) if invoer.read(cx).value() == view.voorstel => {
                        view.voorstel = bericht.clone();
                        view.claude = Claude::Klaar;
                        invoer.update(cx, |veld, cx| veld.set_value(bericht, window, cx));
                    }
                    Ok(_) => {}
                    Err(fout) => git::noteer("bericht van Claude", &fout),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Het kruisje bij Claude: hij stopt, en zijn voorstel gaat weg.
    fn zonder_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.commit.as_mut() else { return };
        view.stop_claude();
        view.claude = Claude::Uit;
        let (voorstel, invoer) = (std::mem::take(&mut view.voorstel), view.invoer.clone());
        invoer.update(cx, |veld, cx| {
            if !voorstel.is_empty() && veld.value() == voorstel {
                veld.set_value("", window, cx);
            }
            veld.focus(window, cx);
        });
        cx.notify();
    }

    /// De knop: Claude schrijft het bericht, ook als er al iets staat.
    fn met_claude(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.commit.as_mut() {
            view.voorstel = view.invoer.read(cx).value().to_string();
            self.stel_voor(window, cx);
        }
    }

    /// Boven het veld: wat Claude met het bericht doet.
    fn claude_rij(&self, view: &CommitView, th: &Thema, cx: &mut Context<Self>) -> Option<Div> {
        let rij = div().flex().items_center().gap(px(t::GAP)).h(px(t::H_KNOP)).text_color(rgb(th.mute));
        let kruis = |cx: &mut Context<Self>| kruis(th, "zonder-claude").aria_label(taal::t("zonder Claude", "without Claude")).on_click(cx.listener(|p, _, window, cx| p.zonder_claude(window, cx)));
        let woord = |s: &'static str| div().flex_1().min_w_0().truncate().child(s);
        let eigen = view.invoer.read(cx).value() != view.voorstel;
        match &view.claude {
            Claude::Ontbreekt => None,
            Claude::Schrijft(_) => {
                Some(rij.child(crate::venster::boog("claude-schrijft", th)).child(woord(taal::t("Claude schrijft", "Claude is writing"))).child(kruis(cx)))
            }
            Claude::Klaar if !eigen => Some(rij.child(woord(taal::t("bericht van Claude", "message by Claude"))).child(kruis(cx))),
            _ => {
                let knop = knop(th, "met-claude", taal::t("Bericht van Claude", "Ask Claude"));
                Some(rij.child(knop.on_click(cx.listener(|p, _, window, cx| p.met_claude(window, cx)))))
            }
        }
    }

    /// De commit view, zo breed als het paneel.
    pub(super) fn commit_vak(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let view = self.commit.as_ref()?;
        let repo = self.repo()?;
        let (aan, totaal) = (view.bestanden.iter().filter(|w| !view.uit.contains(&w.pad)).count(), view.bestanden.len());
        let woord = if totaal == 1 { taal::t("bestand", "file") } else { taal::t("bestanden", "files") };
        let teller = if aan == totaal { format!("{totaal} {woord}") } else { format!("{aan} {} {totaal} {woord}", taal::t("van", "of")) };
        // push pas als er niets te halen is: anders weigert GitHub hem
        let push = repo.remote.is_some() && repo.branches.iter().find(|b| b.naam == view.branch).is_none_or(|b| b.origin.as_ref().is_none_or(|o| o.behind == 0));
        let kan = view.compleet(cx) && self.bezig.is_none();

        let kop = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ + 8.0))
            .px(px(t::PAD))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::BOLD).child(view.branch.clone()))
            .child(div().flex_none().text_color(rgb(th.mute)).child(teller.clone()))
            .child(kruis(th, "commit-sluit").on_click(cx.listener(|p, _, window, cx| p.sluit_commit(window, cx))));

        // alleen de regels die in beeld zijn: een nieuw project kan duizenden bestanden hebben
        let lijst = div()
            .id("commit-bestanden")
            .role(Role::ListBox)
            .aria_label(teller)
            .track_focus(&view.focus)
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_key_down(cx.listener(Self::bestand_toets))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(uniform_list("commit-lijst", totaal, cx.processor(Self::bestand_regels)).track_scroll(&view.greep).flex_1().min_h_0());

        let knop = |id: &'static str, woord: &'static str, push: bool| {
            let vak = if kan { knop(th, id, woord) } else { crate::venster::knop_uit(th).id(id).child(woord) };
            vak.when(kan, |d| d.on_click(cx.listener(move |p, _, window, cx| p.bevestig(push, window, cx))))
        };
        let (ok, en_push) = (knop("commit-ok", "commit", false), knop("commit-push", taal::t("commit en push", "commit and push"), true));
        let veld = || div().px(px(4.0)).border(px(t::LIJN)).border_color(rgb(th.line_strong));
        let onder = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.0))
            .p(px(t::PAD))
            .border_t(px(t::LIJN))
            .border_color(rgb(th.line))
            .children(view.wie.iter().flatten().map(|v| veld().child(Input::new(v))))
            .children(self.claude_rij(view, th, cx))
            .child(veld().child(Textarea::new(&view.invoer)))
            .child(div().flex().justify_end().gap(px(t::GAP)).child(ok).when(push, |d| d.child(en_push)));

        Some(
            tab_eruit(div())
                .key_context(TAB_ERUIT)
                .flex()
                .flex_col()
                .w_full()
                .flex_1()
                .min_h_0()
                .capture_key_down(cx.listener(|p, e: &KeyDownEvent, window, cx| {
                    if e.keystroke.key == "escape" {
                        cx.stop_propagation();
                        p.sluit_commit(window, cx);
                    }
                }))
                .child(kop)
                .child(lijst)
                .child(onder)
                .into_any_element(),
        )
    }

    fn bestand_toets(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.commit.as_mut().filter(|v| !v.bestanden.is_empty() && !e.keystroke.modifiers.modified()) else { return };
        let laatste = view.bestanden.len() - 1;
        view.regel = view.regel.min(laatste);
        match e.keystroke.key.as_str() {
            "up" => view.regel = view.regel.saturating_sub(1),
            "down" => view.regel = (view.regel + 1).min(laatste),
            "home" => view.regel = 0,
            "end" => view.regel = laatste,
            "space" | "enter" => {
                let pad = view.bestanden[view.regel].pad.clone();
                self.wissel(&pad, window, cx);
                return cx.stop_propagation();
            }
            _ => return,
        }
        view.greep.scroll_to_item(view.regel, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }

    fn bestand_regels(&mut self, bereik: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let th = t::thema(window);
        let Some(view) = &self.commit else { return Vec::new() };
        let (nu, ring_om) = (view.regel.min(view.bestanden.len().saturating_sub(1)), zichtbaar(&view.focus, window));
        let regel = |i: usize| {
            let w = view.bestanden.get(i)?;
            let aan = !view.uit.contains(&w.pad);
            let (map, naam) = w.pad.rsplit_once('/').unwrap_or(("", &w.pad));
            let pad = w.pad.clone();
            // een nieuwe regel in een naam zou de rij oprekken
            let plat = |s: &str| s.replace(['\n', '\r'], "⏎");
            let rij = div()
                .id(("bestand", i))
                .role(Role::CheckBox)
                .aria_label(format!("{}, {}", plat(&w.pad), w.soort))
                .aria_toggled(if aan { Toggled::True } else { Toggled::False })
                .when(i == nu, |d| d.aria_active_descendant())
                .when(i == nu && ring_om, |d| ring(d, th))
                .flex()
                .w_full()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_RIJ))
                .px(px(t::PAD))
                .hover(|d| d.bg(rgb(th.sel)))
                .child(vinkje(aan, th))
                .child(div().flex_none().text_color(rgb(if w.soort == 'U' { th.bad } else { th.mute })).child(w.soort.to_string()))
                .child(div().min_w_0().truncate().when(!aan, |d| d.text_color(rgb(th.mute))).child(plat(naam)))
                .child(div().flex_1().min_w_0().truncate().text_color(rgb(th.mute)).child(plat(map)))
                .on_click(cx.listener(move |p, _, window, cx| p.wissel(&pad, window, cx)));
            Some(rij.into_any_element())
        };
        bereik.filter_map(regel).collect()
    }

    /// Voor de testhulp: opent de commit view van de branch van de map.
    #[cfg(feature = "schermafdruk")]
    pub fn test_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hier = |r: &Arc<Repo>| r.branches.iter().find(|b| b.hier).map(|b| b.naam.clone()).or_else(|| r.ongeboren.as_ref().map(|(b, _)| b.clone()));
        if let Some(naam) = self.repo().and_then(hier) {
            self.open_commit(naam, window, cx);
        }
    }

    /// Voor de testhulp: "menu branch", "meer", "scrol px", "checkout branch", "push branch" en "bericht tekst". "teken"
    /// verandert het venster een punt van maat, want een venster dat achter een ander ligt tekent anders niet.
    #[cfg(feature = "schermafdruk")]
    pub fn test_paneel(&mut self, stap: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (wat, rest) = stap.split_once(' ').unwrap_or((stap, ""));
        let rechts = window.viewport_size().width - px(260.0);
        match wat {
            "menu" => self.open_menu(rest.to_string(), point(rechts, px(120.0)), window, cx),
            "teken" => {
                let maat = window.viewport_size();
                window.resize(size(maat.width, if maat.height > px(800.0) { px(800.0) } else { px(801.0) }));
            }
            "meer" => self.klik(Klik::Meer, point(px(0.0), px(0.0)), window, cx),
            "scrol" => self.schuif.set(rest.parse().unwrap_or(0.0)),
            "checkout" => self.doe(Actie::Checkout, rest.to_string(), window, cx),
            "push" => self.doe(Actie::Push { nieuw: true }, rest.to_string(), window, cx),
            "bericht" => {
                if let Some(view) = &self.commit {
                    view.invoer.update(cx, |veld, cx| veld.set_value(rest.to_string(), window, cx));
                }
            }
            _ => {}
        }
        cx.notify();
    }
}

/// Het vinkje van een bestand: een vakje met een rand, met het vinkje erin als het bestand meegaat.
fn vinkje(aan: bool, th: &Thema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(t::ICOON))
        .border(px(t::LIJN))
        .border_color(rgb(th.line_strong))
        .when(aan, |d| d.child(gpui_kit::svg().data(crate::venster::VINK).size(px(10.0)).text_color(rgb(th.ink))))
}
