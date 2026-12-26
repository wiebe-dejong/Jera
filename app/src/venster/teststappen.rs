//! De stappen van de testhulp, zie `testhulp.rs`.

use super::*;

impl Jera {
    /// Voor de testhulp: "kies N" kiest sessie N van de tab, "sessies" en "bestanden" de stand,
    /// "klik pad" klikt in de bestandsboom op dat pad, vanaf de hoofdmap, "zed" en "kleur" kiezen
    /// de iconen zoals het menu, "nl" en "en" de taal, "oud" klapt het blok oud open of dicht,
    /// "dag D" klapt die dag in het blok oud open of dicht, "hervat N" hervat de oude sessie op plek N en "git" klapt het
    /// git-paneel open of dicht, "commit" opent daarin de commit view en "paneel stap" doet daar een stap uit `GitPaneel::test_paneel`. "menu pad" opent het menu van dat pad, "keuze woord" kiest
    /// daarin ("pad" opent de lijst naast pad kopiëren, "vanaf" en "volledig" kiezen daaruit), "naam tekst" typt die naam in het veld en drukt op Enter. "openen" opent het scherm
    /// Openen, "nieuw" opent het met het naamveld, "zoek tekst" typt in het veld, "github" toont de
    /// repo's van GitHub. "agents" klapt
    /// de agents van de gekozen sessie open of dicht. "sessiemenu" opent
    /// het menu van de gekozen sessie, "sessiemenu N" dat van sessie N, "plusmenu" dat van de + van de hoofdmap, "sluit" sluit de actieve tab, of vraagt dat eerst. "thuis"
    /// klikt op de vaste tab van de Jera-sessie. "laptop" brengt de gekozen sessie naar de laptop, "terug" haalt haar terug.
    /// "render adres [sleutel]" leest een nagemaakte API van Render op dat adres, "sleutel" opent het venster voor de
    /// sleutel, "sleutel tekst" vult hem daar in en bewaart hem, "sleutel weg" verwijdert hem, "overnemen N" neemt sessie N van buiten over.
    /// "voor" en "achter" doen alsof Jera wel of niet vooraan staat, "melding" klikt op de eerste
    /// melding en "meldingen uit" en "meldingen klaar" kiezen waarvoor er een komt.
    /// "doe claude", "doe login" en "doe git" klikken op de knop in de lijst van de eerste start,
    /// "ernaast N" opent sessie N in de tweede terminal, "uitbeeld" sluit de gekozen terminal, "tab N" kiest tab N,
    /// "sluitvenster" sluit het venster zoals het rode knopje, en "stop" stopt Jera zoals het menu. "terminal" start een gewone terminal in de actieve tab, "map pad" kiest die map zoals Openen, en "staat woord" print
    /// wat Jera weet, met dat woord ervoor, zie `test_staat`.
    /// "opnieuw woord" drukt op Enter en print die staat anderhalve seconde later.
    /// "stil" doet alsof macOS om minder beweging vraagt.
    /// "kaartje pad pad" toont het kaartje met die paden, zonder het klembord aan te raken.
    /// "update ..." toont een staat van de updater, zie `test_stap` in `update_regel.rs`.
    #[cfg(feature = "schermafdruk")]
    pub fn test_stap(&mut self, stap: &str, window: &mut Window, cx: &mut Context<Self>) {
        match stap {
            "sessies" => self.stand = Stand::Sessies,
            "bestanden" => self.stand = Stand::Bestanden,
            "git" => self.git_open = !self.git_open,
            "commit" => {
                if let Some(tab) = self.tabs.get(self.actief) {
                    tab.git.update(cx, |git, cx| git.test_commit(window, cx));
                }
            }
            _ if stap.starts_with("paneel ") => {
                if let Some(tab) = self.tabs.get(self.actief) {
                    tab.git.update(cx, |git, cx| git.test_paneel(&stap[7..], window, cx));
                }
            }
            "stil" => cx.set_reduce_motion(true),
            "poorten" => self.poorten_open = !self.poorten_open,
            "voor" => *crate::opslag::slot(&volgen::TEST_VOORAAN) = Some(true),
            "achter" => *crate::opslag::slot(&volgen::TEST_VOORAAN) = Some(false),
            "melding" => self.open_melding(&format!("jera-{}-1", std::process::id()), window, cx),
            "meldingen uit" => crate::meldingen::kies(crate::meldingen::Keuze::Uit),
            "meldingen klaar" => crate::meldingen::kies(crate::meldingen::Keuze::OokKlaar),
            "oud" => self.wissel_oud(cx),
            "agents" => {
                let Some(tab) = self.tabs.get(self.actief) else { return };
                let Some(sessie) = tab.sessies.get(tab.gekozen) else { return };
                let id = sessie.id;
                self.wissel_agents(id, sessie.agents_open.unwrap_or(true), cx);
            }
            "sessiemenu" => self.sessie_menu = self.gekozen_id().map(|id| (id, point(px(160.0), px(110.0)))),
            _ if stap.starts_with("sessiemenu ") => {
                let nummer: usize = stap[11..].parse().unwrap_or(0);
                let id = self.tabs.get(self.actief).and_then(|tab| tab.sessies.get(nummer)).map(|sessie| sessie.id);
                self.sessie_menu = id.map(|id| (id, point(px(160.0), px(110.0))));
            }
            "plusmenu" => {
                self.plus_menu = self.tabs.get(self.actief).map(|tab| (tab.root.clone(), point(px(160.0), px(110.0))))
            }
            "sluit" => {
                if let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.clone()) {
                    self.sluit_tab(root, window, cx);
                }
            }
            "terminal" => {
                if let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.clone()) {
                    self.start_soort(root, Soort::Terminal, window, cx);
                }
            }
            "thuis" => self.open_thuis(window, cx),
            "laptop" => self.gekozen_id().into_iter().for_each(|id| self.naar_laptop(id, window, cx)),
            "terug" => self.gekozen_id().into_iter().for_each(|id| self.haal_terug(id, window, cx)),
            "sleutel" => window.dispatch_action(Box::new(render_regel::RenderSleutel), cx),
            _ if stap.starts_with("sleutel ") => {
                self.render.update(cx, |render, cx| render.test_sleutel(&stap[8..], window, cx));
            }
            _ if stap.starts_with("render ") => {
                let mut delen = stap[7..].split(' ');
                let (adres, sleutel) = (delen.next().unwrap_or_default(), delen.next());
                self.render.update(cx, |render, cx| render.test_adres(adres, sleutel, cx));
            }
            _ if stap.starts_with("overnemen ") => {
                if let Some(sessie) = stap[10..].parse::<usize>().ok().and_then(|n| self.buiten.sessies.get(n).cloned()) {
                    self.neem_over(sessie, false, window, cx);
                }
            }
            "doe claude" => self.doe_stap(eerste_start::Stap::Claude, window, cx),
            "doe login" => self.doe_stap(eerste_start::Stap::Login, window, cx),
            "doe git" => self.doe_stap(eerste_start::Stap::Git, window, cx),
            "stop" => window.dispatch_action(Box::new(crate::instellingen::Stop), cx),
            _ if stap.starts_with("opnieuw ") => {
                let woord = stap[8..].to_string();
                cx.spawn_in(window, async move |this, cx| {
                    let _ = cx.update(|window, cx| window.dispatch_keystroke(Keystroke::parse("enter").unwrap_or_default(), cx));
                    cx.background_executor().timer(Duration::from_millis(1500)).await;
                    let _ = this.update(cx, |this, _| eprintln!("staat {woord}: {}", this.test_staat()));
                })
                .detach();
            }
            _ if stap.starts_with("staat ") => eprintln!("staat {}: {}", &stap[6..], self.test_staat()),
            _ if stap.starts_with("kaartje ") => self.gekopieerd = stap[8..].split(' ').map(str::to_string).collect(),
            _ if stap.starts_with("map ") => {
                let map = PathBuf::from(&stap[4..]);
                self.openen.update(cx, |_, cx| cx.emit(OpenenEvent::Gekozen(map)));
            }
            // Zoals het rode knopje. Pas na deze stap, want macOS vraagt het venster dan meteen iets.
            "sluitvenster" => cx.spawn(async |_, _| {
                use objc2::{msg_send, runtime::AnyObject};
                let Some(mtm) = objc2::MainThreadMarker::new() else { return };
                let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
                // Veilig: op de main thread, en een venster kent `performClose:`.
                unsafe {
                    let vensters: *mut AnyObject = msg_send![&*app, windows];
                    let venster: *mut AnyObject = msg_send![vensters, firstObject];
                    let _: () = msg_send![venster, performClose: std::ptr::null_mut::<AnyObject>()];
                }
            }).detach(),
            "uitbeeld" => self.gekozen_id().into_iter().for_each(|id| self.sluit_paneel(id, window, cx)),
            _ if stap.starts_with("ernaast ") => {
                let id = stap[8..].parse().ok().and_then(|n: usize| Some(self.tabs.get(self.actief)?.sessies.get(n)?.id));
                id.into_iter().for_each(|id| self.open_ernaast(id, window, cx));
            }
            _ if stap.starts_with("tab ") => {
                self.actief = stap[4..].parse().unwrap_or(0).min(self.tabs.len().saturating_sub(1));
                self.focus(window, cx);
            }
            "openen" => self.toon_openen(false, window, cx),
            "nieuw" => self.toon_openen(true, window, cx),
            _ if stap.starts_with("zoek ") => {
                let zoek = stap[5..].to_string();
                self.openen.update(cx, |openen, cx| openen.test_zoek(zoek, window, cx));
            }
            _ if stap.starts_with("update ") => crate::update::regel::test_stap(&stap[7..], cx),
            "github" => self.openen.update(cx, |openen, cx| openen.test_github(window, cx)),
            _ if stap.starts_with("dag ") => self.wissel_dag(stap[4..].to_string(), cx),
            _ if stap.starts_with("hervat ") => {
                if let Ok(n) = stap[7..].parse() {
                    self.hervat(n, window, cx);
                }
            }
            "zed" => window.dispatch_action(Box::new(crate::instellingen::IconenZed), cx),
            "kleur" => window.dispatch_action(Box::new(crate::instellingen::IconenKleur), cx),
            "nl" => window.dispatch_action(Box::new(crate::instellingen::TaalNederlands), cx),
            "en" => window.dispatch_action(Box::new(crate::instellingen::TaalEngels), cx),
            _ if stap.starts_with("menu ") => {
                if let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.clone()) {
                    self.open_menu(root.join(&stap[5..]), point(px(160.0), px(120.0)), cx);
                }
            }
            _ if stap.starts_with("keuze ") => {
                let keuze = match &stap[6..] {
                    "nieuw" => Keuze::Nieuw(Some(".md")),
                    "map" => Keuze::Nieuw(None),
                    "soorten" => {
                        self.zet_sub(Some(Sub::Nieuw), cx);
                        return;
                    }
                    "pad" => {
                        self.zet_sub(Some(Sub::Pad), cx);
                        return;
                    }
                    "kopieer" => Keuze::Kopieer,
                    "volledig" => Keuze::Pad { vanaf_root: false },
                    "vanaf" => Keuze::Pad { vanaf_root: true },
                    "plak" => Keuze::Plak,
                    "hernoem" => Keuze::Hernoem,
                    _ => Keuze::Prullenmand,
                };
                self.kies(keuze, window, cx);
            }
            _ if stap.starts_with("naam ") => {
                if let Some(veld) = &self.naam_veld {
                    veld.invoer.update(cx, |invoer, cx| invoer.set_value(stap[5..].to_string(), window, cx));
                    self.bevestig_naam(false, window, cx);
                }
            }
            _ if stap.starts_with("klik ") => {
                if let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.clone()) {
                    self.klik_boom(&root.join(&stap[5..]), cx);
                }
            }
            _ => {
                if let (Some(n), Some(tab)) =
                    (stap.strip_prefix("kies ").and_then(|n| n.parse().ok()), self.tabs.get_mut(self.actief))
                {
                    tab.kies(n);
                    self.focus(window, cx);
                }
            }
        }
        cx.notify();
    }
}
