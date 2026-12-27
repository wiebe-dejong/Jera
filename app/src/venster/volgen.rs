//! Wat Jera steeds opnieuw leest: de status van de sessies, de poorten en de plaatjes van browsers.
//! Sta ik in een andere app, dan leest Jera minder vaak; kom ik terug, dan leest ze meteen.

use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering},
};

use super::*;
use crate::crash;
use crate::meldingen::{self, Sein, Volger, Zicht};
use crate::opslag::slot;

/// Zo vaak leest Jera de status als ze niet vooraan staat.
const STATUS_ACHTER: Duration = Duration::from_secs(1);
/// Zo vaak leest Jera de poorten zolang de lade dicht is, en als ze niet vooraan staat.
const POORTEN_DICHT: Duration = Duration::from_secs(4);
const POORTEN_ACHTER: Duration = Duration::from_secs(15);

/// Het boogje van bezig draait in zoveel stappen rond, in 1,1 s. Elke stap tekent het venster opnieuw.
const STAPPEN: u32 = 12;
const STAP_ELKE: Duration = Duration::from_millis(1100 / STAPPEN as u64);
static STAP: AtomicU32 = AtomicU32::new(0);

/// De stand van het boogje van bezig. Alle boogjes draaien gelijk, zodat één stap ze samen tekent.
pub(super) fn draai() -> Transformation {
    Transformation::rotate(percentage((STAP.load(Ordering::Relaxed) % STAPPEN) as f32 / STAPPEN as f32))
}

/// Maakt een lus wakker die anders zou wachten tot het weer tijd is.
type Wekker = flume::Receiver<()>;

static WEKKERS: Mutex<Vec<flume::Sender<()>>> = Mutex::new(Vec::new());

fn wekker() -> Wekker {
    let (stuur, wekker) = flume::bounded(1);
    slot(&WEKKERS).push(stuur);
    wekker
}

/// Laat Jera alles meteen opnieuw lezen.
pub(super) fn wek() {
    for stuur in slot(&WEKKERS).iter() {
        // Vol: die lus wordt al wakker.
        let _ = stuur.try_send(());
    }
}

async fn wacht(wekker: &Wekker, duur: Duration, cx: &AsyncWindowContext) {
    let _ = wekker.recv_async().with_timeout(duur, cx.background_executor()).await;
}

/// Wat een teststap zegt over vooraan staan, in plaats van macOS.
#[cfg(feature = "schermafdruk")]
pub(super) static TEST_VOORAAN: Mutex<Option<bool>> = Mutex::new(None);

/// Staat Jera vooraan, met dit venster of met Documenten.
fn vooraan(cx: &App) -> bool {
    #[cfg(feature = "schermafdruk")]
    if let Some(vooraan) = *slot(&TEST_VOORAAN) {
        return vooraan;
    }
    cx.active_window().is_some()
}

/// Het beslissen over meldingen, een voor heel Jera.
#[derive(Default)]
struct Meldingen(Volger);

impl Global for Meldingen {}

impl Jera {
    /// Leest de status van de sessies, steeds opnieuw. De bestanden leest Jera op de
    /// achtergrond; alleen de uitkomst komt op de main thread.
    pub fn volg(window: &mut Window, cx: &mut Context<Self>) {
        // Alleen als er een boogje te zien is; anders wacht de lus die draait.
        let (draait, draaien) = flume::bounded(1);
        let wekt = wekker();
        cx.spawn_in(window, async move |this, cx| {
            let mut lezer = Lezer::default();
            loop {
                let Ok((pids, draden)) = this.update(cx, |this, cx| (this.pids(cx), this.draden(cx))) else { break };
                let (gelezen, codex, terug) = cx
                    .background_executor()
                    .spawn(async move {
                        crash::veilig(move || {
                            let codex = draden.into_iter().map(|(id, draad)| (id, codex::gesprek(&draad))).collect();
                            (lees_sessies(&mut lezer, pids), codex, lezer)
                        })
                    })
                    .await
                    .unwrap_or_default();
                lezer = terug;
                let elke = this.update_in(cx, |this, window, cx| {
                    this.zet_gesprekken(&gelezen, codex, cx);
                    this.zet_status(gelezen, cx);
                    this.volg_wachten(window, cx);
                    if this.draait(window, cx) {
                        let _ = draait.try_send(());
                    }
                    if vooraan(cx) { STATUS_ELKE } else { STATUS_ACHTER }
                });
                let Ok(elke) = elke else { break };
                wacht(&wekt, elke, cx).await;
            }
        })
        .detach();
        cx.observe_window_activation(window, |_, _, _| {
            wek();
            meldingen::kijk_toestemming();
        })
        .detach();
        Self::volg_boogje(draaien, window, cx);
        Self::volg_poorten(window, cx);
        Self::volg_plaatjes(window, cx);
        Self::volg_meldingen(window, cx);
        Self::volg_laptop(cx);
    }

    /// Is er nu een boogje van bezig te zien: in een tab, of in de sessielijst van de actieve tab.
    fn draait(&self, window: &Window, cx: &App) -> bool {
        let actief = self.tabs.get(self.actief).filter(|_| self.stand == Stand::Sessies);
        let sessies = || actief.into_iter().flat_map(|tab| &tab.sessies);
        // Een opname voor de film gaat ook door als het venster achter een ander ligt.
        #[cfg(feature = "schermafdruk")]
        let filmt = crate::testhulp::filmt();
        #[cfg(not(feature = "schermafdruk"))]
        let filmt = false;
        (filmt || window.visibility() == WindowVisibility::Visible)
            && !cx.reduce_motion()
            && (self.tabs.get(self.actief).is_some_and(|tab| self.stand == Stand::Bestanden && !tab.plakken.is_empty())
                || self.tabs.iter().any(|tab| tab.sessies.iter().map(|s| s.status).min() == Some(Status::Bezig))
                || actief.is_some_and(|tab| self.buiten.bezig_in(&tab.root))
                || sessies().any(|s| s.status == Status::Bezig || s.agents.iter().any(|a| a.stand == agents::Stand::Bezig)))
    }

    /// Zet het boogje van bezig steeds een stap verder, zolang er een te zien is.
    fn volg_boogje(draaien: Wekker, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            while draaien.recv_async().await.is_ok() {
                loop {
                    let draait = this.update_in(cx, |this, window, cx| {
                        let draait = this.draait(window, cx);
                        // Even snel rond, maar met grotere stappen als ik in een andere app zit.
                        let stappen = if vooraan(cx) { 1 } else { 2 };
                        if draait {
                            STAP.fetch_add(stappen, Ordering::Relaxed);
                            cx.notify();
                        }
                        draait.then_some(stappen)
                    });
                    match draait {
                        Ok(Some(stappen)) => cx.background_executor().timer(STAP_ELKE * stappen).await,
                        Ok(None) => break,
                        Err(_) => return,
                    }
                }
            }
        })
        .detach();
    }

    /// Geeft de sessies aan de volger, en doet wat die besluit.
    fn volg_wachten(&mut self, window: &Window, cx: &mut Context<Self>) {
        let vooraan = vooraan(cx);
        let gekozen = self.gekozen_id().filter(|_| vooraan && (window.is_window_active() || cfg!(feature = "schermafdruk")));
        let (thuis, bereikbaar) = (crate::thuis(), self.laptop_standen.is_some());
        let mut zichten = Vec::new();
        for tab in &self.tabs {
            let project = if tab.root == thuis { "Jera".to_string() } else { naam(&tab.root) };
            for s in tab.sessies.iter().filter(|s| !s.onderweg) {
                // Een sessie op de laptop liep al; Jera kijkt alleen mee.
                let loopt = s.laptop.is_some() && bereikbaar && s.status == Status::Bezig;
                zichten.push(Zicht {
                    id: s.id,
                    project: project.clone(),
                    sessie: titel(s, cx),
                    status: s.status,
                    opgestart: s.opgestart || loopt,
                    bekeken: gekozen == Some(s.id),
                });
            }
        }
        let doen = cx.default_global::<Meldingen>().0.ronde(&zichten, vooraan, meldingen::keuze(), Instant::now());
        meldingen::voer_uit(doen);
    }

    /// Wacht op een klik op een melding, en op macOS dat meldingen tegenhoudt of toelaat.
    fn volg_meldingen(window: &mut Window, cx: &mut Context<Self>) {
        let seinen = meldingen::start();
        cx.on_app_quit(|_, _| {
            meldingen::ruim_op();
            async {}
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(sein) = seinen.recv_async().await {
                let klaar = this.update_in(cx, |this, window, cx| match sein {
                    Sein::Klik(sleutel) => this.open_melding(&sleutel, window, cx),
                    Sein::Toestemming => meldingen::ververs_menu(cx),
                });
                if klaar.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Haalt Jera naar voren en kiest de sessie van de melding. Is die er niet meer, dan komt alleen Jera.
    pub(super) fn open_melding(&mut self, sleutel: &str, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
        let Some(id) = cx.default_global::<Meldingen>().0.sessie(sleutel) else { return };
        let plek = self.tabs.iter().enumerate().find_map(|(i, tab)| Some((i, tab.sessies.iter().position(|s| s.id == id)?)));
        let Some((tab, sessie)) = plek else { return };
        self.actief = tab;
        self.stand = Stand::Sessies;
        self.openen_open = false;
        self.poorten_open = false;
        self.kies_sessie(sessie, window, cx);
    }

    /// Leest de poorten en agent-browsers, steeds opnieuw.
    pub(super) fn volg_poorten(window: &mut Window, cx: &mut Context<Self>) {
        let wekt = wekker();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(terminals) = this.update(cx, |this, cx| this.terminals(cx)) else { break };
                let (stand, gepubliceerd) = cx
                    .background_executor()
                    .spawn(async move { crash::veilig(|| (poorten::lees(&terminals), artifacts::lees(&terminals))) })
                    .await
                    .unwrap_or_default();
                let elke = this.update_in(cx, |this, window, cx| {
                    if this.poorten != stand {
                        this.poorten = stand;
                        cx.notify();
                    }
                    if this.artifacts != gepubliceerd {
                        this.artifacts = gepubliceerd;
                        cx.notify();
                    }
                    // Het plaatje van een browser die er niet meer is, gaat weg.
                    let browsers = &this.poorten.browsers;
                    let weg: Vec<String> =
                        this.plaatjes.keys().filter(|naam| !browsers.iter().any(|b| &b.naam == *naam)).cloned().collect();
                    for naam in weg {
                        if let Some(beeld) = this.plaatjes.remove(&naam) {
                            cx.drop_image(beeld, Some(window));
                        }
                    }
                    match (vooraan(cx), this.poorten_open) {
                        (false, _) => POORTEN_ACHTER,
                        (true, false) => POORTEN_DICHT,
                        (true, true) => POORTEN_ELKE,
                    }
                });
                let Ok(elke) = elke else { break };
                wacht(&wekt, elke, cx).await;
            }
        })
        .detach();
    }

    /// Zolang de lade open is en Jera vooraan staat, steeds een nieuw plaatje van elke agent-browser
    /// van dit project. Los van `volg_poorten`: een browser die niet antwoordt houdt de lijst anders op.
    pub(super) fn volg_plaatjes(window: &mut Window, cx: &mut Context<Self>) {
        let wekt = wekker();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let namen = this.update(cx, |this, cx| match this.tabs.get(this.actief).filter(|_| this.poorten_open && vooraan(cx)) {
                    Some(tab) => this.poorten.browsers_van(&tab.root).map(|b| b.naam.clone()).collect(),
                    None => Vec::new(),
                });
                let Ok(namen) = namen else { break };
                for naam in namen {
                    let beeld = {
                        let naam = naam.clone();
                        cx.background_executor().spawn(async move { crash::veilig(|| poorten::plaatje(&naam)).flatten() }).await
                    };
                    let Some(beeld) = beeld else { continue };
                    let klaar = this.update_in(cx, |this, window, cx| {
                        // Intussen gesloten, of er is niets veranderd.
                        let zelfde = this.plaatjes.get(&naam).is_some_and(|oud| oud.as_bytes(0) == Some(beeld.as_raw()));
                        if zelfde || !this.poorten.browsers.iter().any(|b| b.naam == naam) {
                            return;
                        }
                        let beeld = Arc::new(RenderImage::new(vec![image::Frame::new(beeld)]));
                        if let Some(oud) = this.plaatjes.insert(naam, beeld) {
                            cx.drop_image(oud, Some(window));
                        }
                        cx.notify();
                    });
                    if klaar.is_err() {
                        return;
                    }
                }
                wacht(&wekt, PLAATJE_ELKE, cx).await;
            }
        })
        .detach();
    }

    /// De terminals van alle sessies.
    pub(super) fn terminals(&self, cx: &App) -> Vec<poorten::Terminal> {
        self.tabs.iter().flat_map(|tab| &tab.sessies).filter_map(|sessie| sessie.als_terminal(cx)).collect()
    }

    /// De pids van de shells van alle sessies.
    pub(super) fn pids(&self, cx: &App) -> Vec<u32> {
        self.tabs.iter().flat_map(|tab| &tab.sessies).filter_map(|s| s.terminal.read(cx).pid).collect()
    }

    /// De Codex-sessies met een ander gesprek in hun titel dan Jera weet: het sessienummer en het
    /// begin van het id.
    pub(super) fn draden(&self, cx: &App) -> Vec<(usize, String)> {
        let codex = self.tabs.iter().flat_map(|tab| &tab.sessies).filter(|s| s.soort == Soort::Codex);
        codex
            .filter_map(|s| Some((s.id, codex::draad(&s.terminal.read(cx).title)?.to_string(), &s.gesprek)))
            .filter(|(_, draad, gesprek)| !gesprek.as_ref().is_some_and(|g| g.starts_with(draad.as_str())))
            .map(|(id, draad, _)| (id, draad))
            .collect()
    }

    /// Zet per sessie het id van het gesprek dat er nu in loopt. Dat kan veranderen, zoals na `/clear`.
    /// Zegt een programma er niets over, dan blijft het laatste staan.
    pub(super) fn zet_gesprekken(&mut self, gelezen: &HashMap<u32, SessieGelezen>, mut codex: HashMap<usize, Option<String>>, cx: &mut Context<Self>) {
        for sessie in self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).filter(|s| s.laptop.is_none() && !s.onderweg) {
            let terminal = sessie.terminal.read(cx);
            let gesprek = match sessie.soort {
                Soort::Claude => terminal.pid.and_then(|pid| gelezen.get(&pid)).map(|(_, _, id, _)| Some(id.clone())),
                Soort::Codex => codex.remove(&sessie.id),
                Soort::Antigravity => antigravity::gesprek(&terminal.title).map(|id| Some(id.to_string())),
                Soort::Gebo => terminal.gesprek().map(Some),
                Soort::Terminal => None,
            };
            if let Some(gesprek) = gesprek.filter(|gesprek| *gesprek != sessie.gesprek) {
                sessie.gesprek = gesprek;
                // Stopt het programma met een fout, dan gaat `opnieuw` verder in dit gesprek.
                let commando = sessie.soort.commando(sessie.gesprek.as_deref());
                sessie.terminal.update(cx, |terminal, _| terminal.zet_commando(commando));
                cx.notify();
            }
        }
    }

    pub(super) fn zet_status(&mut self, mut gelezen: HashMap<u32, SessieGelezen>, cx: &mut Context<Self>) {
        let open = self.gekozen_id();
        let mut veranderd = false;
        // Een sessie die op de installatie van Claude Code wacht, staat stil: de lijst op haar plek zegt waarom.
        let wachten_op_claude: Vec<usize> =
            self.tabs.iter().flat_map(|tab| &tab.sessies).filter(|s| self.wacht_op_claude(s)).map(|s| s.id).collect();
        let standen = &self.laptop_standen;
        for sessie in self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()) {
            let terminal = sessie.terminal.read(cx);
            // Wat het programma zelf meldt met OSC 7501.
            let (pid, gemeld) = (terminal.pid, terminal.gemeld());
            if sessie.onderweg {
                veranderd |= sessie.status != Status::Bezig;
                sessie.status = Status::Bezig;
                continue;
            }
            let achtergrond = pid.and_then(|pid| gelezen.get(&pid)).is_some_and(|(_, _, _, shell)| *shell);
            let loopt = if sessie.soort == Soort::Terminal { terminal.loopt() } else { achtergrond };
            let (stand, mut agents) = match sessie.soort {
                // Zolang de laptop niet bereikbaar is, blijft de laatste status staan.
                Soort::Claude if sessie.laptop.is_some() => match standen {
                    Some(standen) => (sessie.laptop.as_ref().and_then(|weg| weg.stand_in(standen)), Vec::new()),
                    None => continue,
                },
                // Het sessiebestand weet ook van agents en teamleden. Zonder bestand telt wat Claude meldt.
                Soort::Claude => match pid.and_then(|pid| gelezen.remove(&pid)) {
                    Some((stand, agents, ..)) => (stand.or(gemeld).or(Some(Gelezen::Bezig)), agents),
                    None => (gemeld, Vec::new()),
                },
                // Een Codex van voor 0.172.0 meldt niets: dan staat de stand in zijn titel.
                Soort::Codex => (gemeld.or_else(|| codex::stand(&terminal.title)), Vec::new()),
                // Zonder statusmelding blijft de sessie op idle.
                Soort::Antigravity | Soort::Gebo => (gemeld.or(Some(Gelezen::Klaar)), Vec::new()),
                Soort::Terminal => (Some(Gelezen::Klaar), Vec::new()),
            };
            let status = match stand {
                Some(Gelezen::Bezig) => Status::Bezig,
                Some(Gelezen::Antwoord) => Status::Antwoord,
                Some(Gelezen::Toestemming) => Status::Toestemming,
                Some(Gelezen::Klaar) => {
                    sessie.opgestart = true;
                    let net = std::mem::take(&mut sessie.gewerkt) && open != Some(sessie.id);
                    if net || sessie.status == Status::NetKlaar { Status::NetKlaar } else { Status::Idle }
                }
                // De terminal is niet gestart: er draait niets.
                None if pid.is_none() || wachten_op_claude.contains(&sessie.id) => Status::Idle,
                None if sessie.gestart.elapsed() > START_DUUR => Status::Toestemming,
                None => Status::Bezig,
            };
            if sessie.opgestart && matches!(status, Status::Bezig | Status::Antwoord | Status::Toestemming) {
                sessie.gewerkt = true;
            }
            // Een idle sessie heeft geen agent meer aan het werk: een die nog bezig lijkt, is gestopt.
            if stand == Some(Gelezen::Klaar) {
                agents.retain(|a| a.stand != agents::Stand::Bezig);
            }
            veranderd |= status != sessie.status || agents != sessie.agents || loopt != sessie.loopt;
            sessie.loopt = loopt;
            sessie.status = status;
            sessie.agents = agents;
        }
        if veranderd {
            cx.notify();
        }
        // zolang Claude bezig is in een repo, kan het git-paneel daar geen checkout doen
        for tab in &self.tabs {
            let bezig = tab.sessies.iter().any(|s| s.status == Status::Bezig && s.laptop.is_none() && s.map.starts_with(&tab.root));
            tab.git.update(cx, |git, cx| git.zet_claude_bezig(bezig, cx));
        }
        if let Some(tab) = self.tabs.get(self.actief) {
            let open = self.git_open;
            tab.git.update(cx, |git, cx| {
                git.zet_zichtbaar(open);
                git.ververs(cx);
            });
        }
    }
}

/// De stand, de agents, het id van het gesprek en of er nog een commando op de achtergrond loopt.
pub(super) type SessieGelezen = (Option<Gelezen>, Vec<Agent>, String, bool);

/// Wat de bestanden van Claude Code zeggen over de sessies met deze pids.
pub(super) fn lees_sessies(lezer: &mut Lezer, pids: Vec<u32>) -> HashMap<u32, SessieGelezen> {
    let mut bestanden = lezer.lees();
    pids.into_iter()
        .filter_map(|pid| {
            let bestand = bestanden.remove(&pid)?;
            Some((pid, (bestand.gelezen, agents::lees(&bestand.id, &bestand.cwd), bestand.id, bestand.shell)))
        })
        .collect()
}
