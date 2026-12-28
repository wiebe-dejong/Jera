use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering},
};

use super::*;
use crate::crash;
use crate::meldingen::{self, Sein, Volger, Zicht};
use crate::opslag::slot;

const STATUS_ACHTER: Duration = Duration::from_secs(1);
const POORTEN_DICHT: Duration = Duration::from_secs(4);
const POORTEN_ACHTER: Duration = Duration::from_secs(15);

const STAPPEN: u32 = 36;
const STAP_ELKE: Duration = Duration::from_millis(1100 / STAPPEN as u64);
static STAP: AtomicU32 = AtomicU32::new(0);

pub(super) fn draai() -> Transformation {
    Transformation::rotate(percentage((STAP.load(Ordering::Relaxed) % STAPPEN) as f32 / STAPPEN as f32))
}

type Wekker = flume::Receiver<()>;

static WEKKERS: Mutex<Vec<flume::Sender<()>>> = Mutex::new(Vec::new());

fn wekker() -> Wekker {
    let (stuur, wekker) = flume::bounded(1);
    slot(&WEKKERS).push(stuur);
    wekker
}

pub(super) fn wek() {
    for stuur in slot(&WEKKERS).iter() {
        let _ = stuur.try_send(());
    }
}

async fn wacht(wekker: &Wekker, duur: Duration, cx: &AsyncWindowContext) {
    let _ = wekker.recv_async().with_timeout(duur, cx.background_executor()).await;
}

#[cfg(feature = "schermafdruk")]
pub(super) static TEST_VOORAAN: Mutex<Option<bool>> = Mutex::new(None);

fn vooraan(cx: &App) -> bool {
    #[cfg(feature = "schermafdruk")]
    if let Some(vooraan) = *slot(&TEST_VOORAAN) {
        return vooraan;
    }
    cx.active_window().is_some()
}

#[derive(Default)]
struct Meldingen(Volger);

impl Global for Meldingen {}

impl Jera {
    pub fn volg(window: &mut Window, cx: &mut Context<Self>) {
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

    fn draait(&self, window: &Window, cx: &App) -> bool {
        let actief = self.tabs.get(self.actief).filter(|_| self.stand == Stand::Sessies);
        let sessies = || actief.into_iter().flat_map(|tab| &tab.sessies);
        #[cfg(feature = "schermafdruk")]
        let filmt = crate::testhulp::filmt() || crate::meet::aan();
        #[cfg(not(feature = "schermafdruk"))]
        let filmt = false;
        (filmt || window.visibility() == WindowVisibility::Visible)
            && !cx.reduce_motion()
            && (self.tabs.get(self.actief).is_some_and(|tab| self.stand == Stand::Bestanden && !tab.plakken.is_empty())
                || self.tabs.iter().any(|tab| tab.sessies.iter().map(|s| s.status).min() == Some(Status::Bezig))
                || actief.is_some_and(|tab| self.buiten.bezig_in(&tab.root))
                || sessies().any(|s| s.status == Status::Bezig || s.agents.iter().any(|a| a.stand == agents::Stand::Bezig)))
    }

    fn volg_boogje(draaien: Wekker, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            while draaien.recv_async().await.is_ok() {
                loop {
                    let draait = this.update_in(cx, |this, window, cx| {
                        let draait = this.draait(window, cx);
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

    fn volg_wachten(&mut self, window: &Window, cx: &mut Context<Self>) {
        let vooraan = vooraan(cx);
        let gekozen = self.gekozen_id().filter(|_| vooraan && (window.is_window_active() || cfg!(feature = "schermafdruk")));
        let (thuis, bereikbaar) = (crate::thuis(), self.laptop_standen.is_some());
        let mut zichten = Vec::new();
        for tab in &self.tabs {
            let project = if tab.root == thuis { "Jera".to_string() } else { naam(&tab.root) };
            for s in tab.sessies.iter().filter(|s| !s.onderweg) {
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

    pub(super) fn open_melding(&mut self, sleutel: &str, window: &mut Window, cx: &mut Context<Self>) {
        cx.activate(true);
        window.activate_window();
        let Some(id) = cx.default_global::<Meldingen>().0.sessie(sleutel) else { return };
        let plek = self.tabs.iter().enumerate().find_map(|(i, tab)| Some((i, tab.sessies.iter().position(|s| s.id == id)?)));
        let Some((tab, sessie)) = plek else { return };
        self.actief = tab;
        self.stand = Stand::Sessies;
        self.bovenop.openen = false;
        self.bovenop.lade = false;
        self.kies_sessie(sessie, window, cx);
    }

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
                    if this.poorten.stand != stand {
                        this.poorten.stand = stand;
                        cx.notify();
                    }
                    if this.poorten.artifacts != gepubliceerd {
                        this.poorten.artifacts = gepubliceerd;
                        cx.notify();
                    }
                    let browsers = &this.poorten.stand.browsers;
                    let weg: Vec<String> =
                        this.poorten.plaatjes.keys().filter(|naam| !browsers.iter().any(|b| &b.naam == *naam)).cloned().collect();
                    for naam in weg {
                        if let Some(beeld) = this.poorten.plaatjes.remove(&naam) {
                            cx.drop_image(beeld, Some(window));
                        }
                    }
                    match (vooraan(cx), this.bovenop.lade) {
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

    pub(super) fn volg_plaatjes(window: &mut Window, cx: &mut Context<Self>) {
        let wekt = wekker();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let namen = this.update(cx, |this, cx| match this.tabs.get(this.actief).filter(|_| this.bovenop.lade && vooraan(cx)) {
                    Some(tab) => this.poorten.stand.browsers_van(&tab.root).map(|b| b.naam.clone()).collect(),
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
                        let zelfde = this.poorten.plaatjes.get(&naam).is_some_and(|oud| oud.as_bytes(0) == Some(beeld.as_raw()));
                        if zelfde || !this.poorten.stand.browsers.iter().any(|b| b.naam == naam) {
                            return;
                        }
                        let beeld = Arc::new(RenderImage::new(vec![image::Frame::new(beeld)]));
                        if let Some(oud) = this.poorten.plaatjes.insert(naam, beeld) {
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

    pub(super) fn terminals(&self, cx: &App) -> Vec<poorten::Terminal> {
        self.sessies().filter_map(|sessie| sessie.als_terminal(cx)).collect()
    }

    pub(super) fn pids(&self, cx: &App) -> Vec<u32> {
        self.sessies().filter_map(|s| s.terminal.read(cx).pid).collect()
    }

    pub(super) fn draden(&self, cx: &App) -> Vec<(usize, String)> {
        let codex = self.sessies().filter(|s| s.soort == Soort::Codex);
        codex
            .filter_map(|s| Some((s.id, codex::draad(&s.terminal.read(cx).title)?.to_string(), &s.gesprek)))
            .filter(|(_, draad, gesprek)| !gesprek.as_ref().is_some_and(|g| g.starts_with(draad.as_str())))
            .map(|(id, draad, _)| (id, draad))
            .collect()
    }

    pub(super) fn zet_gesprekken(&mut self, gelezen: &HashMap<u32, SessieGelezen>, mut codex: HashMap<usize, Option<String>>, cx: &mut Context<Self>) {
        for sessie in self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).filter(|s| s.laptop.is_none() && !s.onderweg) {
            let terminal = sessie.terminal.read(cx);
            let gesprek = match sessie.soort {
                Soort::Claude => terminal.pid.and_then(|pid| gelezen.get(&pid)).map(|bestand| Some(bestand.gesprek.clone())),
                Soort::Codex => codex.remove(&sessie.id),
                Soort::Antigravity => antigravity::gesprek(&terminal.title).map(|id| Some(id.to_string())),
                Soort::Gebo => terminal.gesprek().map(Some),
                Soort::Terminal => None,
            };
            if let Some(gesprek) = gesprek.filter(|gesprek| *gesprek != sessie.gesprek) {
                sessie.gesprek = gesprek;
                let commando = sessie.soort.commando(sessie.gesprek.as_deref());
                sessie.terminal.update(cx, |terminal, _| terminal.zet_commando(commando));
                cx.notify();
            }
        }
    }

    pub(super) fn zet_status(&mut self, mut gelezen: HashMap<u32, SessieGelezen>, cx: &mut Context<Self>) {
        let open = self.gekozen_id();
        let mut veranderd = false;
        let wachten_op_claude: Vec<usize> =
            self.sessies().filter(|s| self.wacht_op_claude(s)).map(|s| s.id).collect();
        let standen = &self.laptop_standen;
        for sessie in self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()) {
            if sessie.onderweg {
                veranderd |= sessie.status != Status::Bezig;
                sessie.status = Status::Bezig;
                continue;
            }
            let terminal = sessie.terminal.read(cx);
            let bestand = terminal.pid.and_then(|pid| gelezen.remove(&pid));
            let achtergrond = bestand.as_ref().is_some_and(|bestand| bestand.shell);
            let loopt = if sessie.soort == Soort::Terminal { terminal.loopt() } else { achtergrond };
            let bestand = bestand.filter(|_| sessie.soort == Soort::Claude && sessie.laptop.is_none());
            let stand = match (&sessie.laptop, standen) {
                (None, _) => stand_bij(sessie.soort, bestand.as_ref().map(|bestand| bestand.stand), terminal.gemeld(), &terminal.title),
                (Some(weg), Some(standen)) => weg.stand_in(standen),
                (Some(_), None) => continue,
            };
            let agents = agents_bij(stand, bestand.map(|bestand| bestand.agents).unwrap_or_default());
            let draait = terminal.pid.is_some() && !wachten_op_claude.contains(&sessie.id);
            let status = sessie.volgende_status(stand, open == Some(sessie.id), draait);
            veranderd |= status != sessie.status || agents != sessie.agents || loopt != sessie.loopt;
            sessie.loopt = loopt;
            sessie.status = status;
            sessie.agents = agents;
        }
        if veranderd {
            cx.notify();
        }
        self.volg_git(cx);
    }

    fn volg_git(&self, cx: &mut Context<Self>) {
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

impl Sessie {
    fn volgende_status(&mut self, stand: Option<Gelezen>, bekeken: bool, draait: bool) -> Status {
        let mut net_klaar = self.status == Status::NetKlaar;
        if stand == Some(Gelezen::Klaar) {
            self.opgestart = true;
            net_klaar |= std::mem::take(&mut self.gewerkt) && !bekeken;
        }
        let status = status_bij(stand, net_klaar, draait, self.gestart.elapsed());
        if self.opgestart && matches!(status, Status::Bezig | Status::Antwoord | Status::Toestemming) {
            self.gewerkt = true;
        }
        status
    }
}

fn stand_bij(soort: Soort, bestand: Option<Option<Gelezen>>, gemeld: Option<Gelezen>, titel: &str) -> Option<Gelezen> {
    match soort {
        Soort::Claude => match bestand {
            Some(stand) => stand.or(gemeld).or(Some(Gelezen::Bezig)),
            None => gemeld,
        },
        Soort::Codex => gemeld.or_else(|| codex::stand(titel)),
        Soort::Antigravity | Soort::Gebo => gemeld.or(Some(Gelezen::Klaar)),
        Soort::Terminal => Some(Gelezen::Klaar),
    }
}

fn agents_bij(stand: Option<Gelezen>, mut agents: Vec<Agent>) -> Vec<Agent> {
    if stand == Some(Gelezen::Klaar) {
        agents.retain(|a| a.stand != agents::Stand::Bezig);
    }
    agents
}

fn status_bij(stand: Option<Gelezen>, net_klaar: bool, draait: bool, sinds_start: Duration) -> Status {
    match stand {
        Some(Gelezen::Bezig) => Status::Bezig,
        Some(Gelezen::Antwoord) => Status::Antwoord,
        Some(Gelezen::Toestemming) => Status::Toestemming,
        Some(Gelezen::Klaar) if net_klaar => Status::NetKlaar,
        Some(Gelezen::Klaar) => Status::Idle,
        None if !draait => Status::Idle,
        None if sinds_start > START_DUUR => Status::Toestemming,
        None => Status::Bezig,
    }
}

pub(super) struct SessieGelezen {
    stand: Option<Gelezen>,
    agents: Vec<Agent>,
    gesprek: String,
    shell: bool,
}

pub(super) fn lees_sessies(lezer: &mut Lezer, pids: Vec<u32>) -> HashMap<u32, SessieGelezen> {
    let mut bestanden = lezer.lees();
    pids.into_iter()
        .filter_map(|pid| {
            let bestand = bestanden.remove(&pid)?;
            let agents = agents::lees(&bestand.id, &bestand.cwd);
            Some((pid, SessieGelezen { stand: bestand.gelezen, agents, gesprek: bestand.id, shell: bestand.shell }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn stand_bij_elke_soort() {
        let (bezig, klaar, vraagt) = (Some(Gelezen::Bezig), Some(Gelezen::Klaar), Some(Gelezen::Toestemming));
        for (soort, bestand, gemeld, titel, verwacht) in [
            (Soort::Claude, Some(klaar), bezig, "", klaar),
            (Soort::Claude, Some(None), klaar, "", klaar),
            (Soort::Claude, Some(None), None, "", bezig),
            (Soort::Claude, None, klaar, "", klaar),
            (Soort::Claude, None, None, "", None),
            (Soort::Codex, None, klaar, "[ ! ] Action Required", klaar),
            (Soort::Codex, None, None, "[ ! ] Action Required", vraagt),
            (Soort::Codex, None, None, "", None),
            (Soort::Antigravity, None, vraagt, "", vraagt),
            (Soort::Antigravity, None, None, "", klaar),
            (Soort::Gebo, None, None, "", klaar),
            (Soort::Terminal, None, bezig, "", klaar),
        ] {
            assert_eq!(stand_bij(soort, bestand, gemeld, titel), verwacht, "{soort:?} {bestand:?} {gemeld:?} {titel}");
        }
    }

    #[::core::prelude::v1::test]
    fn alleen_een_idle_sessie_verliest_haar_bezige_agents() {
        let agent = |stand| Agent { tekst: String::new(), opdracht: String::new(), kleur: None, stand, bezig_met: None };
        let agents = [agents::Stand::Bezig, agents::Stand::Klaar, agents::Stand::Gestopt].map(agent).to_vec();
        for (stand, blijft) in [(Some(Gelezen::Klaar), 1), (Some(Gelezen::Bezig), 0), (Some(Gelezen::Antwoord), 0), (None, 0)] {
            assert_eq!(agents_bij(stand, agents.clone()), agents[blijft..], "{stand:?}");
        }
    }

    #[::core::prelude::v1::test]
    fn status_bij_elke_stand() {
        let (net, lang) = (Duration::ZERO, START_DUUR * 2);
        for (stand, net_klaar, draait, sinds, verwacht) in [
            (Some(Gelezen::Bezig), true, true, net, Status::Bezig),
            (Some(Gelezen::Antwoord), false, true, net, Status::Antwoord),
            (Some(Gelezen::Toestemming), false, true, net, Status::Toestemming),
            (Some(Gelezen::Klaar), true, true, lang, Status::NetKlaar),
            (Some(Gelezen::Klaar), false, true, lang, Status::Idle),
            (None, false, false, lang, Status::Idle),
            (None, false, true, net, Status::Bezig),
            (None, false, true, lang, Status::Toestemming),
        ] {
            assert!(status_bij(stand, net_klaar, draait, sinds) == verwacht, "{stand:?} {net_klaar} {draait} {sinds:?}");
        }
    }
}
