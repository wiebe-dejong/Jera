use super::*;
use crate::herstart::{self, Bewaard};
use crate::instellingen;
use crate::opslag::Straks;
use std::{
    os::unix::net::UnixListener,
    sync::atomic::{AtomicBool, Ordering},
};

static STRAKS: Straks<Bewaard> = Straks::new();
static MISLUKT: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
pub(super) struct Bewaren {
    laatst: Option<Bewaard>,
    afsluiten: bool,
}

impl Jera {
    pub fn herstel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let bewaard = herstart::lees(&herstart::bestand());
        let (weg, pc) = (laptop::weg(), instellingen::laptop());
        for tab in &bewaard.tabs {
            self.tab_van(tab.root.clone(), cx);
            for s in &tab.sessies {
                let gesprek = s.gesprek.clone().filter(|id| s.soort.bestaat(id));
                let (commando, laptop) = match weg.iter().find(|weg| Some(&weg.id) == s.gesprek.as_ref()) {
                    Some(weg) => match &pc {
                        Some(pc) => (weg.kijk_mee(pc), Some(weg.clone())),
                        None => continue,
                    },
                    None => (s.soort.commando(gesprek.as_deref()), None),
                };
                let sessie = self.voeg_sessie_toe(s.map.clone(), s.soort, &commando, laptop, window, cx);
                sessie.gesprek = gesprek;
                sessie.naam = s.naam.clone();
            }
        }
        self.koppel_laptop(None, window, cx);
        for tab in &bewaard.tabs {
            if let Some(hier) = self.tabs.iter_mut().find(|hier| hier.root == tab.root) {
                hier.gekozen = tab.gekozen.min(hier.sessies.len().saturating_sub(1));
                if let Some(naast) = &tab.naast {
                    hier.naast = hier.sessies.get(naast.sessie).map(|s| s.id);
                    (hier.naast_links, hier.deel) = (naast.links, naast.deel);
                }
            }
        }
        if let Some(tab) = bewaard.tabs.get(bewaard.actief) {
            self.actief = self.tabs.iter().position(|hier| hier.root == tab.root).unwrap_or_default();
        }
        self.focus(window, cx);
        !self.tabs.is_empty()
    }

    pub fn open_mappen(&mut self, mappen: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let nieuw = self.volgende_id;
        for map in mappen {
            let terug = self.tabs.iter().enumerate().find_map(|(index, tab)| {
                let plek = tab.sessies.iter().position(|s| s.id < nieuw && s.soort == Soort::Claude && s.map == map)?;
                Some((index, plek))
            });
            match terug {
                Some((index, plek)) => {
                    self.actief = index;
                    self.tabs[index].gekozen = plek;
                    self.focus(window, cx);
                }
                None => self.start(map, window, cx),
            }
        }
    }

    pub fn volg_tweede(luister: Option<UnixListener>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(luister) = luister else { return };
        let vragen = crate::enkel::volg(luister);
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(vraag) = vragen.recv_async().await {
                let klaar = this.update_in(cx, |this, window, cx| {
                    crate::naar_voren(cx);
                    window.activate_window();
                    if !vraag.mappen.is_empty() {
                        this.stand = Stand::Sessies;
                        this.bovenop.openen = false;
                        this.open_mappen(vraag.mappen.clone(), window, cx);
                        cx.notify();
                    }
                });
                if klaar.is_err() {
                    break;
                }
                vraag.gedaan();
            }
        })
        .detach();
    }

    pub fn volg_wijzigingen(cx: &mut Context<Self>) {
        cx.observe_self(|this, cx| {
            if this.bewaar_sessies() {
                cx.background_executor().spawn(async { crate::crash::veilig(schrijf_sessies) }).detach();
            }
            let wachten = this.sessies().filter(|s| !this.wacht_op_claude(s));
            let wachten = wachten.filter(|s| matches!(s.status, Status::Antwoord | Status::Toestemming)).count();
            if this.dock_getal.replace(wachten) != Some(wachten) {
                crate::dock_getal(wachten);
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.bewaar_sessies();
            schrijf_sessies();
            this.bewaren.afsluiten = true;
            async {}
        })
        .detach();
    }

    fn bewaar_sessies(&mut self) -> bool {
        if self.breedtes.gesleept || self.bewaren.afsluiten {
            return false;
        }
        let tabs = self.tabs.iter().map(|tab| herstart::Tab {
            root: tab.root.clone(),
            gekozen: tab.gekozen,
            naast: tab.naast_sessie().and_then(|naast| {
                let sessie = tab.sessies.iter().position(|s| s.id == naast.id)?;
                Some(herstart::Naast { sessie, links: tab.naast_links, deel: tab.deel })
            }),
            sessies: tab
                .sessies
                .iter()
                .map(|s| herstart::Sessie {
                    map: s.map.clone(),
                    soort: s.soort,
                    gesprek: s.laptop.as_ref().map(|weg| weg.id.clone()).or(s.gesprek.clone()),
                    naam: s.naam.clone(),
                })
                .collect(),
        });
        let nu = Bewaard { actief: self.actief, tabs: tabs.collect() };
        if self.bewaren.laatst.as_ref() == Some(&nu) && !MISLUKT.load(Ordering::Relaxed) {
            return false;
        }
        self.bewaren.laatst = Some(nu.clone());
        STRAKS.zet(nu)
    }
}

fn schrijf_sessies() {
    STRAKS.schrijf(|nu| match herstart::bewaar(&herstart::bestand(), &nu) {
        Ok(()) => MISLUKT.store(false, Ordering::Relaxed),
        Err(fout) => {
            if !MISLUKT.swap(true, Ordering::Relaxed) {
                crate::logboek::noteer("sessies", &format!("bewaren: {fout}"));
                crate::melden::meld(format!("{}: {}", t("Sessies niet bewaard", "Sessions not saved"), crate::bewerk::reden(&fout)));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn verder_in_een_gesprek() {
        let verwacht = [
            (Soort::Claude, "claude", " --resume id-1"),
            (Soort::Terminal, "", ""),
            (Soort::Codex, "codex --no-daemon", " resume id-1"),
            (Soort::Antigravity, "agy --settings", " --resume id-1"),
            (Soort::Gebo, "gebo --standalone", " --session id-1"),
        ];
        for (soort, begin, verder) in verwacht {
            let (nieuw, hervat) = (soort.commando(None), soort.commando(Some("id-1")));
            assert!(nieuw.contains(begin), "{nieuw}");
            assert_eq!(hervat.replacen(verder, "", 1), nieuw);
            assert!(hervat.contains(verder), "{hervat}");
        }
    }
}
