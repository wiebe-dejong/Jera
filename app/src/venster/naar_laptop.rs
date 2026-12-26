//! Een sessie naar de laptop brengen en terughalen, uit haar menu. Het werk doet `laptop.rs`.

use super::*;
use crate::crash;
use crate::instellingen;

pub(super) const WERELDBOL: &[u8] = include_bytes!("../../iconen/wereldbol.svg");
pub(super) const LAPTOP: &[u8] = include_bytes!("../../iconen/laptop.svg");

/// Zo vaak vraagt Jera de laptop de stand, zolang daar een sessie is.
const LAPTOP_ELKE: Duration = Duration::from_secs(3);

/// Doet `werk` op de achtergrond. Valt het om, dan is het mislukt en staat het verslag in het logboek.
async fn op_achtergrond<T: Send + 'static>(cx: &AsyncApp, werk: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let uit = cx.background_executor().spawn(async move { crash::veilig(werk) }).await;
    uit.unwrap_or_else(|| Err(t("mislukt", "failed").into()))
}

impl Jera {
    fn sessie_mut(&mut self, id: usize) -> Option<&mut Sessie> {
        self.tabs.iter_mut().flat_map(|tab| tab.sessies.iter_mut()).find(|s| s.id == id)
    }

    /// Of deze sessie naar de laptop kan: Claude, in een repo, en er is een laptop ingesteld.
    pub(super) fn kan_naar_laptop(&self, sessie: &Sessie) -> bool {
        let Some(root) = self.tabs.iter().find(|tab| tab.sessies.iter().any(|s| s.id == sessie.id)).map(|tab| &tab.root) else { return false };
        sessie.soort == Soort::Claude
            && sessie.laptop.is_none()
            && !sessie.klaarzetten
            && !sessie.onderweg
            && *root != crate::thuis()
            && root.join(".git").exists()
            && instellingen::laptop().is_some()
    }

    /// Zet de sessies die op de laptop staan in hun tab: allemaal, of alleen die van `root`.
    pub fn koppel_laptop(&mut self, root: Option<&Path>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pc) = instellingen::laptop() else { return };
        for weg in laptop::weg() {
            let staat_er = self
                .tabs
                .iter()
                .flat_map(|tab| &tab.sessies)
                .any(|s| s.laptop.as_ref() == Some(&weg) || (s.onderweg && s.map == weg.map));
            if !staat_er && root.is_none_or(|root| root == weg.root) {
                self.voeg_sessie_toe(weg.map.clone(), Soort::Claude, &weg.kijk_mee(&pc), Some(weg), window, cx);
            }
        }
    }

    /// Vraagt de laptop steeds de stand van zijn sessies, zolang Jera er een heeft.
    pub(super) fn volg_laptop(cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let Ok(nodig) = this.update(cx, |this, _| this.tabs.iter().flat_map(|tab| &tab.sessies).any(|s| s.laptop.is_some())) else {
                    break;
                };
                if let Some(pc) = instellingen::laptop().filter(|_| nodig) {
                    let standen = cx.background_executor().spawn(async move { crash::veilig(|| laptop::stand(&pc)).flatten() }).await;
                    let klaar = this.update(cx, |this, cx| {
                        if this.laptop_standen != standen {
                            this.laptop_standen = standen;
                            cx.notify();
                        }
                    });
                    if klaar.is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(LAPTOP_ELKE).await;
            }
        })
        .detach();
    }

    /// Geeft de sessie een nieuwe terminal, op haar plek in de lijst.
    fn zet_terminal(&mut self, id: usize, commando: &str, laptop: Option<Weg>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(map) = self.sessie_mut(id).map(|s| s.map.clone()) else { return };
        let terminal = Self::maak_terminal(id, map, commando, cx);
        if laptop.is_some() {
            // De laptop was er net nog.
            self.laptop_standen.get_or_insert_default();
        }
        let Some(sessie) = self.sessie_mut(id) else { return };
        sessie.terminal = terminal;
        sessie.laptop = laptop;
        sessie.onderweg = false;
        sessie.opgestart = false;
        sessie.gestart = Instant::now();
        if self.gekozen_id() == Some(id) {
            self.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn meld(kop: &str, fout: &str, window: &mut Window, cx: &mut Context<Self>) {
        drop(window.prompt(PromptLevel::Warning, kop, Some(fout), &["OK"], cx));
    }

    /// Brengt sessie `id` naar de laptop. Ze werkt hier door tot de code daar staat.
    pub(super) fn naar_laptop(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        cx.notify();
        let Some(pc) = instellingen::laptop() else { return };
        let Some(sessie) = self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id) else { return };
        if !self.kan_naar_laptop(sessie) {
            return;
        }
        let Some(shell) = sessie.terminal.read(cx).pid else { return };
        let (map, root, titel) = (sessie.map.clone(), repo_root(&sessie.map), sessielijst::titel(sessie, cx));
        self.sessie_mut(id).into_iter().for_each(|s| s.klaarzetten = true);
        let mislukt = t("Niet naar remote", "Not moved to remote");
        cx.spawn_in(window, async move |this, cx| {
            let klaar = {
                let pc = pc.clone();
                op_achtergrond(cx, move || laptop::voorbereid(&pc, shell, &map, &root, titel)).await
            };
            let klaar = match klaar {
                Ok(klaar) => klaar,
                Err(fout) => {
                    let _ = this.update_in(cx, |this, window, cx| {
                        this.sessie_mut(id).into_iter().for_each(|s| s.klaarzetten = false);
                        cx.notify();
                        Self::meld(mislukt, &fout, window, cx)
                    });
                    return;
                }
            };
            let gesprek = klaar.weg.id.clone();
            let bezig = this.update(cx, |this, cx| {
                let sessie = this.sessie_mut(id)?;
                let bezig = sessie.status == Status::Bezig;
                sessie.klaarzetten = false;
                sessie.onderweg = true;
                sessie.agents.clear();
                let sessie = this.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.id == id)?;
                this.ruim_op(sessie, cx);
                sessie.terminal.read(cx).stop();
                cx.notify();
                Some(bezig)
            });
            // Intussen gesloten: dan blijft ze hier, bij oud.
            let Ok(Some(bezig)) = bezig else {
                cx.background_executor().spawn(async move { crash::veilig(|| klaar.laat_hier(&pc)) }).await;
                return;
            };
            let vraag = klaar.weg.vraag_daar(bezig);
            let uit = {
                let pc = pc.clone();
                op_achtergrond(cx, move || laptop::breng(&pc, klaar, &vraag)).await
            };
            let _ = this.update_in(cx, |this, window, cx| match uit {
                Ok(weg) => this.zet_terminal(id, &weg.kijk_mee(&pc), Some(weg), window, cx),
                Err(fout) => {
                    this.zet_terminal(id, &format!("{STARTCOMMANDO} --resume {gesprek}"), None, window, cx);
                    Self::meld(mislukt, &fout, window, cx);
                }
            });
        })
        .detach();
    }

    /// Haalt sessie `id` terug van de laptop, met haar code. Ze gaat hier verder.
    pub(super) fn haal_terug(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sessie_menu = None;
        let Some(pc) = instellingen::laptop() else { return };
        let Some(sessie) = self.sessie_mut(id).filter(|s| !s.onderweg) else { return };
        let Some(weg) = sessie.laptop.clone() else { return };
        let bezig = sessie.status == Status::Bezig;
        sessie.onderweg = true;
        // Eerst de terminal hier: die zou de sessie daar anders opnieuw starten.
        sessie.terminal.read(cx).stop();
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let uit = {
                let (pc, weg) = (pc.clone(), weg.clone());
                op_achtergrond(cx, move || laptop::haal(&pc, &weg)).await
            };
            let _ = this.update_in(cx, |this, window, cx| match uit {
                Ok(terug) => {
                    this.zet_terminal(id, &format!("{STARTCOMMANDO} {}", terug.start(&weg, bezig)), None, window, cx);
                    let root = weg.root.clone();
                    this.laad_oud(root, cx);
                }
                Err(fout) => {
                    this.zet_terminal(id, &weg.kijk_mee(&pc), Some(weg), window, cx);
                    Self::meld(t("Niet teruggehaald", "Not brought back"), &fout, window, cx);
                }
            });
        })
        .detach();
    }

    /// De wereldbol in de regel van een sessie op de laptop, in de kleur van de lijn.
    pub(super) fn wereldbol(&self, sessie: &Sessie, th: &Thema) -> Option<impl IntoElement> {
        let (kleur, woord) = match (&sessie.laptop, sessie.onderweg || sessie.klaarzetten) {
            (None, false) => return None,
            (None, true) => (th.mute, t("naar remote", "moving to remote")),
            (Some(_), true) => (th.mute, t("komt terug", "coming back")),
            (Some(_), false) if self.laptop_standen.is_some() => (th.ok, t("op remote", "on remote")),
            (Some(_), false) => (th.bad, t("geen verbinding met remote", "no connection to remote")),
        };
        Some(
            div()
                .id(("wereldbol", sessie.id))
                .flex_none()
                .child(svg().data(WERELDBOL).size(px(t::ICOON)).text_color(rgb(kleur)))
                .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into()),
        )
    }
}
