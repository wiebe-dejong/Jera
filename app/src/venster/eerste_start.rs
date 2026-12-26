//! De eerste start: een lijst op de plek van de terminal met wat er nog ontbreekt, en per regel de
//! knop die het oplost. De knop draait het echte commando in een terminal onder de lijst. Wie alles
//! heeft, ziet de lijst nooit. Wat er is en wat niet, zoekt `klaar.rs` uit.

use super::*;
use crate::klaar::{self, Klaar, Stand as Er};

/// Zo breed is de breedste knop van de lijst. In een smal venster kort de staat ervoor in.
const B_KNOPPEN: f32 = 118.0;
/// Zo vaak kijkt Jera of er iets te doen is.
const TIK: Duration = Duration::from_millis(500);
/// Zolang de lijst er staat, kijkt Jera zo vaak alles na.
const NAKIJKEN: Duration = Duration::from_secs(5);
/// En anders zo vaak of er een programma bij kwam of verdween, zonder iets te starten.
const VLUCHTIG: Duration = Duration::from_secs(10);
/// Ook dan soms alles: een programma kan ergens staan waar het PATH eerst niet kwam.
const ALLES: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Stap {
    Claude,
    Login,
    Git,
}

impl Stap {
    /// Wat er in de terminal draait.
    fn commando(self) -> &'static str {
        match self {
            Stap::Claude => klaar::INSTALLEER_CLAUDE,
            Stap::Login => "claude auth login",
            // Opent het venster van macOS dat de Command Line Tools installeert.
            Stap::Git => "xcode-select --install",
        }
    }

    fn stand(self, klaar: &Klaar) -> Er {
        match self {
            Stap::Claude => klaar.claude,
            Stap::Login => klaar.login,
            Stap::Git => klaar.git,
        }
    }
}

/// De terminal onder de lijst.
struct Hulp {
    stap: Stap,
    terminal: Entity<TerminalView>,
    /// Het commando is klaar; de uitvoer blijft staan zolang de stap niet gelukt is.
    af: bool,
    /// Daarna is nagekeken of het lukte.
    nagekeken: bool,
}

#[derive(Default)]
pub(super) struct Start {
    /// Leeg tot Jera voor het eerst gekeken heeft.
    klaar: Option<Klaar>,
    hulp: Option<Hulp>,
    /// Kijk nu alles na.
    nu: bool,
    /// De lijst stond er: dan blijft ze tot er een project open is.
    gezien: bool,
    /// macOS is gevraagd om git te installeren.
    git_gevraagd: bool,
    /// Openen wacht tot Jera weet of er iets ontbreekt.
    openen_straks: bool,
}

impl Jera {
    /// Kijkt op de achtergrond wat er is, en opnieuw zolang er iets ontbreekt.
    pub(super) fn volg_start(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut er = Vec::new();
            let (mut alles, mut vluchtig): (Option<Instant>, _) = (None, Instant::now());
            loop {
                let Ok((nu, lijst, bezig, vorig)) = this.update(cx, |this, _| {
                    let bezig = this.start.hulp.as_ref().is_some_and(|hulp| !hulp.af);
                    (std::mem::take(&mut this.start.nu), this.toont_lijst(), bezig, this.start.klaar)
                }) else {
                    break;
                };
                let sinds = alles.map_or(Duration::MAX, |toen| toen.elapsed());
                let mut kijk = nu || sinds > if lijst { NAKIJKEN } else { ALLES };
                if !kijk && !bezig && vluchtig.elapsed() > VLUCHTIG {
                    vluchtig = Instant::now();
                    kijk = cx.background_executor().spawn(async { klaar::vluchtig() }).await != er;
                }
                // Een installatie die loopt, is halverwege nog niet klaar.
                if kijk && !bezig {
                    let klaar;
                    (klaar, er) = cx.background_executor().spawn(async move { (klaar::lees(vorig), klaar::vluchtig()) }).await;
                    alles = Some(Instant::now());
                    if this.update_in(cx, |this, window, cx| this.zet_klaar(klaar, window, cx)).is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(TIK).await;
            }
        })
        .detach();
    }

    /// Of Openen nog even wacht: bij de allereerste start hoort eerst de lijst, als er iets ontbreekt.
    pub(super) fn wacht_met_openen(&mut self) -> bool {
        let wacht = self.start.klaar.is_none() && !self.start.openen_straks && !crate::openen::eerder_geopend();
        self.start.openen_straks = wacht;
        wacht
    }

    /// Of deze sessie niet kon starten omdat Claude Code er niet is.
    pub(super) fn wacht_op_claude(&self, sessie: &Sessie) -> bool {
        let ontbreekt = self.start.klaar.is_some_and(|klaar| klaar.claude == Er::Ontbreekt);
        ontbreekt && sessie.soort == Soort::Claude && sessie.laptop.is_none() && !sessie.opgestart
    }

    /// Of de lijst op de plek van de terminal staat.
    pub(super) fn toont_lijst(&self) -> bool {
        let Some(klaar) = self.start.klaar else { return false };
        match self.tabs.get(self.actief).and_then(|tab| tab.sessies.get(tab.gekozen)) {
            Some(sessie) => self.wacht_op_claude(sessie),
            None => !klaar.compleet() || (self.start.gezien && self.tabs.is_empty()),
        }
    }

    fn zet_klaar(&mut self, klaar: Klaar, window: &mut Window, cx: &mut Context<Self>) {
        let wachten: Vec<(usize, PathBuf, String)> = self
            .tabs
            .iter()
            .flat_map(|tab| &tab.sessies)
            .filter(|s| klaar.claude == Er::Er && self.wacht_op_claude(s))
            .map(|s| (s.id, s.map.clone(), s.soort.commando(s.gesprek.as_deref())))
            .collect();
        let veranderd = self.start.klaar.replace(klaar) != Some(klaar);
        let gelukt = self.start.hulp.as_ref().is_some_and(|hulp| hulp.af && hulp.stap.stand(&klaar) != Er::Ontbreekt);
        if gelukt {
            self.start.hulp = None;
        }
        let nagekeken = self.start.hulp.as_mut().filter(|hulp| hulp.af && !hulp.nagekeken).map(|hulp| hulp.nagekeken = true).is_some();
        // Wat op Claude Code wachtte, start nu.
        for (id, map, commando) in &wachten {
            let terminal = Self::maak_terminal(*id, map.clone(), commando, cx);
            if let Some(sessie) = self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == *id) {
                std::mem::replace(&mut sessie.terminal, terminal).read(cx).stop();
                sessie.gestart = Instant::now();
            }
        }
        if !klaar.compleet() {
            self.start.gezien = true;
        }
        if std::mem::take(&mut self.start.openen_straks) && klaar.compleet() && self.tabs.is_empty() {
            self.toon_openen(false, window, cx);
        } else if (gelukt || !wachten.is_empty()) && !self.openen_open {
            self.focus(window, cx);
        }
        if veranderd || gelukt || nagekeken {
            cx.notify();
        }
    }

    /// Voor de testhulp: wat Jera nu weet, in woorden, met de status van elke sessie en of de stopvraag er staat.
    #[cfg(feature = "schermafdruk")]
    pub(super) fn test_staat(&self) -> String {
        let klaar = self.start.klaar.map(|k| format!("claude={:?} login={:?} git={:?}", k.claude, k.login, k.git));
        let hulp = self.start.hulp.as_ref().map(|hulp| if hulp.nagekeken { "af" } else { "loopt" });
        let sessies: usize = self.tabs.iter().map(|tab| tab.sessies.len()).sum();
        let soorten: Vec<_> = Soort::ALLE.into_iter().filter(|s| s.beschikbaar()).map(Soort::woord).collect();
        let standen: Vec<_> = self.tabs.iter().flat_map(|tab| &tab.sessies).map(|s| format!("{:?}", s.status)).collect();
        format!(
            "lijst={} {} hulp={} tabs={} sessies={sessies} openen={} menu={} standen={} vraag={}",
            self.toont_lijst(),
            klaar.unwrap_or("onbekend".into()),
            hulp.unwrap_or("geen"),
            self.tabs.len(),
            self.openen_open,
            soorten.join(","),
            standen.join(","),
            self.stoppen
        )
    }

    /// De terminal onder de lijst, als die er staat.
    pub(super) fn hulp_terminal(&self) -> Option<&Entity<TerminalView>> {
        self.start.hulp.as_ref().filter(|_| self.toont_lijst()).map(|hulp| &hulp.terminal)
    }

    /// Draait het commando van `stap` in de terminal onder de lijst.
    pub(super) fn doe_stap(&mut self, stap: Stap, window: &mut Window, cx: &mut Context<Self>) {
        if self.start.hulp.as_ref().is_some_and(|hulp| !hulp.af) {
            return;
        }
        let vooraf = if stap == Stap::Login { klaar::CLAUDE_IN_PATH } else { "" };
        let commando = stap.commando();
        let terminal = cx.new(|cx| TerminalView::new(crate::thuis(), &format!("{vooraf}echo '$ {commando}'; {commando}"), cx));
        terminal.update(cx, |terminal, _| terminal.naam = format!("terminal, {commando}").into());
        cx.subscribe(&terminal, |this, terminal, event, cx| {
            let Some(hulp) = this.start.hulp.as_mut().filter(|hulp| hulp.terminal == terminal) else { return };
            match event {
                // Met `opnieuw` onder de uitvoer.
                TerminalEvent::Gestart => (hulp.af, hulp.nagekeken) = (false, false),
                TerminalEvent::Einde => {
                    hulp.af = true;
                    this.start.nu = true;
                }
                // Met `sluiten` onder de uitvoer. Anders blijft die staan tot de stap gelukt is.
                TerminalEvent::Gestopt if terminal.read(cx).blijft() => this.sluit_hulp(cx),
                _ => return,
            }
            cx.notify();
        })
        .detach();
        self.start.git_gevraagd |= stap == Stap::Git;
        // Startte de terminal niet, dan is het meteen af.
        let af = terminal.read(cx).pid.is_none();
        self.start.nu |= af;
        self.start.hulp = Some(Hulp { stap, terminal, af, nagekeken: false });
        self.focus(window, cx);
        cx.notify();
    }

    fn sluit_hulp(&mut self, cx: &mut Context<Self>) {
        if let Some(hulp) = self.start.hulp.take() {
            hulp.terminal.read(cx).stop();
        }
        self.start.nu = true;
        cx.notify();
    }

    /// De lijst, met eronder de terminal van de knop die ik het laatst koos.
    pub(super) fn eerste_start(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let klaar = self.start.klaar.filter(|_| self.toont_lijst())?;
        let hulp = self.start.hulp.as_ref();
        let bezig = |stap| hulp.is_some_and(|hulp| hulp.stap == stap && !hulp.nagekeken);
        let mislukt = |stap| hulp.is_some_and(|hulp| hulp.stap == stap && hulp.nagekeken);
        let stap_regel = |naam: &'static str, stap: Stap, woorden: [&'static str; 3], doe: &'static str| {
            let [er, ontbreekt, loopt] = woorden;
            let (beeld, staat) = match stap.stand(&klaar) {
                _ if bezig(stap) => (Status::Bezig, loopt),
                Er::Er => (Status::NetKlaar, er),
                Er::Onbekend if stap == Stap::Login && klaar.claude == Er::Ontbreekt => (Status::Idle, ontbreekt),
                Er::Onbekend => (Status::Idle, t("niet te controleren", "could not check")),
                Er::Ontbreekt if stap == Stap::Git && self.start.git_gevraagd => (Status::Idle, t("gevraagd aan macOS", "requested from macOS")),
                Er::Ontbreekt if mislukt(stap) => (Status::Idle, t("niet gelukt", "did not work")),
                Er::Ontbreekt => (Status::Idle, ontbreekt),
            };
            let woord = if mislukt(stap) { t("Opnieuw", "Retry") } else { doe };
            let kan = !hulp.is_some_and(|hulp| !hulp.af);
            let knop = (stap.stand(&klaar) == Er::Ontbreekt && !bezig(stap)).then(|| match kan {
                true => knop(th, naam, woord)
                    .aria_label(format!("{woord} {naam}"))
                    .on_click(cx.listener(move |this, _, window, cx| this.doe_stap(stap, window, cx)))
                    .into_any_element(),
                false => knop_uit(th).child(woord).into_any_element(),
            });
            regel(naam, beeld, staat.into(), knop.into_iter().collect(), th)
        };
        let ontbreekt = t("ontbreekt", "missing");
        let er = t("geïnstalleerd", "installed");
        let loopt = t("wordt geïnstalleerd", "installing");
        let installeren = t("Installeren", "Install");
        let claude = stap_regel("Claude Code", Stap::Claude, [er, ontbreekt, loopt], installeren);
        let login = stap_regel(
            "login",
            Stap::Login,
            [t("ingelogd", "logged in"), t("niet ingelogd", "not logged in"), t("inloggen", "logging in")],
            t("Inloggen", "Log in"),
        );
        let git = stap_regel("git", Stap::Git, [er, ontbreekt, loopt], installeren);
        let project = match self.tabs.get(self.actief) {
            Some(tab) => {
                let root = tab.root.clone();
                let starten = klaar.claude != Er::Ontbreekt && tab.sessies.is_empty();
                let knop = starten.then(|| {
                    knop(th, "eerste-sessie", t("Sessie starten", "Start session"))
                        .on_click(cx.listener(move |this, _, window, cx| this.start(root.clone(), window, cx)))
                        .into_any_element()
                });
                regel("project", Status::NetKlaar, naam(&tab.root).into(), knop.into_iter().collect(), th)
            }
            None => {
                let openen = knop(th, "eerste-openen", t("Openen", "Open"))
                    .on_click(cx.listener(|this, _, window, cx| this.toon_openen(false, window, cx)));
                let nieuw = knop(th, "eerste-nieuw", t("Nieuw project", "New project"))
                    .on_click(cx.listener(|this, _, window, cx| this.toon_openen(true, window, cx)));
                let knoppen = vec![openen.into_any_element(), nieuw.into_any_element()];
                regel("project", Status::Idle, t("niet geopend", "not opened").into(), knoppen, th)
            }
        };
        let onder = hulp.map(|hulp| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .border_t(px(t::LIJN))
                .border_color(rgb(th.line))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(px(t::H_RIJ))
                        .pl(px(t::PAD))
                        .border_b(px(t::LIJN))
                        .border_color(rgb(th.line))
                        .text_color(rgb(th.mute))
                        .child(div().flex_1().min_w_0().truncate().child(hulp.stap.commando()))
                        .child(
                            kruis(th, "hulp-sluit")
                                .on_click(cx.listener(|this, _, _, cx| this.sluit_hulp(cx))),
                        ),
                )
                .child(div().flex_1().min_h_0().child(hulp.terminal.clone()))
        });
        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(div().flex_none().py(px(8.0)).children([claude, login, git, project]))
                .children(onder)
                .into_any_element(),
        )
    }
}

/// Een regel van de lijst: het icoon en het woord van de staat achter de naam, daarna de knoppen.
/// Passen de knoppen er in een smal venster niet naast elkaar, dan komen ze onder elkaar.
fn regel(naam: &'static str, beeld: Status, staat: SharedString, knoppen: Vec<AnyElement>, th: &Thema) -> Stateful<Div> {
    let vak = || div().flex().flex_none().items_center().h(px(t::H_RIJ));
    div()
        .id(SharedString::from(format!("regel-{naam}")))
        .role(Role::Group)
        .aria_label(format!("{naam}, {staat}"))
        .flex()
        .items_start()
        .gap(px(t::GAP))
        .min_h(px(t::H_RIJ))
        .px(px(t::PAD))
        .child(vak().child(icoon(beeld, SharedString::from(format!("eerste-{naam}")), th)))
        .child(vak().w(px(100.0)).child(naam))
        .child(vak().flex_shrink(1.0).min_w_0().w(px(156.0)).text_color(rgb(th.mute)).child(div().min_w_0().truncate().child(staat)))
        .child(div().flex().flex_1().flex_wrap().min_w(px(B_KNOPPEN)).gap_x(px(t::GAP)).children(knoppen.into_iter().map(|knop| vak().child(knop))))
}
