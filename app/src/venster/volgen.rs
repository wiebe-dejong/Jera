//! Wat Jera steeds opnieuw leest: de status van de sessies, de poorten en de plaatjes van browsers.

use super::*;

impl Jera {
    /// Leest de status van de sessies, steeds opnieuw. De bestanden leest Jera op de
    /// achtergrond; alleen de uitkomst komt op de main thread.
    pub fn volg(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let mut lezer = Lezer::default();
            loop {
                let Ok((pids, draden)) = this.update(cx, |this, cx| (this.pids(cx), this.draden(cx))) else { break };
                let (gelezen, codex, terug) = cx
                    .background_executor()
                    .spawn(async move {
                        let codex = draden.into_iter().map(|(id, draad)| (id, codex::gesprek(&draad))).collect();
                        (lees_sessies(&mut lezer, pids), codex, lezer)
                    })
                    .await;
                lezer = terug;
                if this
                    .update(cx, |this, cx| {
                        this.zet_gesprekken(&gelezen, codex, cx);
                        this.zet_status(gelezen, cx)
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(STATUS_ELKE).await;
            }
        })
        .detach();
        Self::volg_poorten(window, cx);
        Self::volg_plaatjes(window, cx);
        Self::volg_laptop(cx);
    }

    /// Leest de poorten en agent-browsers, steeds opnieuw.
    pub(super) fn volg_poorten(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(terminals) = this.update(cx, |this, cx| this.terminals(cx)) else { break };
                let (stand, gepubliceerd) = cx
                    .background_executor()
                    .spawn(async move { (poorten::lees(&terminals), artifacts::lees(&terminals)) })
                    .await;
                let klaar = this.update_in(cx, |this, window, cx| {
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
                });
                if klaar.is_err() {
                    break;
                }
                cx.background_executor().timer(POORTEN_ELKE).await;
            }
        })
        .detach();
    }

    /// Zolang het paneel open is, steeds een nieuw plaatje van elke agent-browser. Los van
    /// `volg_poorten`: een browser die niet antwoordt houdt de lijst anders op.
    pub(super) fn volg_plaatjes(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                let namen = this.update(cx, |this, _| match this.poorten_open {
                    true => this.poorten.browsers.iter().map(|b| b.naam.clone()).collect(),
                    false => Vec::new(),
                });
                let Ok(namen) = namen else { break };
                for naam in namen {
                    let beeld = {
                        let naam = naam.clone();
                        cx.background_executor().spawn(async move { poorten::plaatje(&naam) }).await
                    };
                    let Some(beeld) = beeld else { continue };
                    let beeld = Arc::new(RenderImage::new(vec![image::Frame::new(beeld)]));
                    let klaar = this.update_in(cx, |this, window, cx| {
                        // Intussen gesloten.
                        if !this.poorten.browsers.iter().any(|b| b.naam == naam) {
                            return;
                        }
                        if let Some(oud) = this.plaatjes.insert(naam, beeld) {
                            cx.drop_image(oud, Some(window));
                        }
                        cx.notify();
                    });
                    if klaar.is_err() {
                        return;
                    }
                }
                cx.background_executor().timer(PLAATJE_ELKE).await;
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
                Soort::Claude => terminal.pid.and_then(|pid| gelezen.get(&pid)).map(|(_, _, id)| Some(id.clone())),
                Soort::Codex => codex.remove(&sessie.id),
                Soort::Antigravity => antigravity::gesprek(&terminal.title).map(|id| Some(id.to_string())),
                Soort::Gebo => terminal.gesprek().map(Some),
                Soort::Terminal => None,
            };
            if let Some(gesprek) = gesprek.filter(|gesprek| *gesprek != sessie.gesprek) {
                sessie.gesprek = gesprek;
                cx.notify();
            }
        }
    }

    pub(super) fn zet_status(&mut self, mut gelezen: HashMap<u32, SessieGelezen>, cx: &mut Context<Self>) {
        let open = self.gekozen_id();
        let mut veranderd = false;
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
            let (stand, mut agents) = match sessie.soort {
                // Zolang de laptop niet bereikbaar is, blijft de laatste status staan.
                Soort::Claude if sessie.laptop.is_some() => match standen {
                    Some(standen) => (sessie.laptop.as_ref().and_then(|weg| weg.stand_in(standen)), Vec::new()),
                    None => continue,
                },
                // Het sessiebestand weet ook van agents en teamleden. Zonder bestand telt wat Claude meldt.
                Soort::Claude => match pid.and_then(|pid| gelezen.remove(&pid)) {
                    Some((stand, agents, _)) => (Some(stand), agents),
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
                None if pid.is_none() => Status::Idle,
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
            veranderd |= status != sessie.status || agents != sessie.agents;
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

/// De stand, de agents en het id van het gesprek.
pub(super) type SessieGelezen = (Gelezen, Vec<Agent>, String);

/// Wat de bestanden van Claude Code zeggen over de sessies met deze pids.
pub(super) fn lees_sessies(lezer: &mut Lezer, pids: Vec<u32>) -> HashMap<u32, SessieGelezen> {
    let mut bestanden = lezer.lees();
    pids.into_iter()
        .filter_map(|pid| {
            let bestand = bestanden.remove(&pid)?;
            Some((pid, (bestand.gelezen, agents::lees(&bestand.id, &bestand.cwd), bestand.id)))
        })
        .collect()
}
