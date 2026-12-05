//! De andere computers: de kernel-tab wisselt tussen deze Mac en een andere computer, en het
//! venster toont dan de tabs van die computer. De sessies daar houdt Jera zonder venster vast
//! (`dienst.rs`); Jera hier vraagt steeds wat er draait en koppelt eraan.

use super::*;

/// Zo vaak vraagt Jera elke andere computer welke sessies er draaien.
const LIJST_ELKE: Duration = Duration::from_secs(10);

/// Zo vaak vraagt Jera elke andere computer de stand van zijn sessies, en om de zoveel keer de poorten.
const STAAT_ELKE: Duration = Duration::from_secs(1);
const POORTEN_RONDES: u64 = 3;

impl Soort {
    /// De soort bij het commando waarmee een sessie startte.
    fn van(commando: &str) -> Soort {
        match commando.split_whitespace().next() {
            None => Soort::Terminal,
            Some("codex") => Soort::Codex,
            Some("agy") => Soort::Antigravity,
            Some(_) => Soort::Claude,
        }
    }
}

impl Jera {
    /// De thuismap van deze computer; van een andere zodra Jera die weet, tot dan die van hier.
    pub(super) fn thuis_van(&self, computer: Option<&str>) -> PathBuf {
        match computer {
            Some(c) => plek::daar(c, self.thuis_daar.get(c).map(PathBuf::as_path).unwrap_or(&crate::thuis())),
            None => crate::thuis(),
        }
    }

    /// Zet een computer in de lijst en koppelt aan wat daar draait.
    pub(super) fn voeg_computer_toe(&mut self, computer: &str, cx: &mut Context<Self>) {
        if self.computers.iter().any(|c| c == computer) {
            return;
        }
        afstand::voeg_toe(computer);
        self.computers.push(computer.into());
        Self::volg_computer(computer.into(), cx);
    }

    /// Vraagt `computer` steeds welke sessies er draaien, en zet die erbij die Jera nog niet heeft.
    pub(super) fn volg_computer(computer: String, cx: &mut Context<Self>) {
        Self::volg_staat(computer.clone(), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let c = computer.clone();
                let lijst = cx.background_executor().spawn(async move { afstand::lijst(&c) }).await;
                let klaar = this.update(cx, |this, cx| {
                    if let Some((lopend, thuis)) = lijst {
                        this.thuis_daar.insert(computer.clone(), thuis);
                        this.koppel(&computer, lopend, cx);
                    }
                    cx.notify();
                });
                if klaar.is_err() {
                    break;
                }
                cx.background_executor().timer(LIJST_ELKE).await;
            }
        })
        .detach();
    }

    /// Vraagt `computer` steeds wat de sessiebestanden daar zeggen, en de poorten daar.
    fn volg_staat(computer: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            for ronde in 0u64.. {
                let (c, poorten) = (computer.clone(), ronde % POORTEN_RONDES == 0);
                let antwoord = cx
                    .background_executor()
                    .spawn(async move { plek::vraag(&c, serde_json::json!({ "staat": true, "poorten": poorten })).ok() })
                    .await;
                let klaar = this.update(cx, |this, cx| {
                    let Some(antwoord) = antwoord else { return };
                    let sessies: Vec<(u64, Daarstaat)> = antwoord["sessies"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| Some((s["sessie"].as_u64()?, serde_json::from_value(s.clone()).ok()?)))
                        .collect();
                    this.staat_daar.insert(computer.clone(), sessies.into_iter().collect());
                    if let Ok(stand) = serde_json::from_value::<poorten::Stand>(antwoord["poorten"].clone()) {
                        let stand = stand.op(&computer);
                        if this.poorten_daar.get(&computer) != Some(&stand) {
                            this.poorten_daar.insert(computer.clone(), stand);
                            cx.notify();
                        }
                    }
                });
                if klaar.is_err() {
                    break;
                }
                cx.background_executor().timer(STAAT_ELKE).await;
            }
        })
        .detach();
    }

    /// Koppelt aan de sessies van `computer` die nog geen sessie in Jera hebben.
    fn koppel(&mut self, computer: &str, lopend: Vec<afstand::Lopend>, cx: &mut Context<Self>) {
        let bekend: HashSet<u64> = self
            .tabs
            .iter()
            .filter(|tab| tab.computer.as_deref() == Some(computer))
            .flat_map(|tab| tab.sessies.iter().filter_map(|s| s.nummer))
            .collect();
        for sessie in lopend.into_iter().filter(|s| !bekend.contains(&s.sessie)) {
            let daar = Daar { computer: computer.into(), sessie: sessie.sessie };
            self.voeg_sessie_toe(sessie.map, Soort::van(&sessie.commando), &sessie.commando, Some(daar), cx);
        }
    }

    /// Toont de tabs van deze computer, met de tab die daar het laatst actief was.
    pub(super) fn toon_computer(&mut self, computer: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.computer_menu = false;
        self.openen_open = false;
        if let Some(tab) = self.tabs.get(self.actief).filter(|tab| tab.computer == self.computer) {
            self.laatste.insert(self.computer.clone(), tab.root.clone());
        }
        self.computer = computer;
        let laatste = self.laatste.get(&self.computer);
        self.actief = self
            .tabs
            .iter()
            .position(|tab| tab.computer == self.computer && Some(&tab.root) == laatste)
            .or_else(|| self.tabs.iter().position(|tab| tab.computer == self.computer))
            .unwrap_or(usize::MAX);
        self.stand = Stand::Sessies;
        self.focus(window, cx);
        cx.notify();
    }

    /// De actieve tab staat altijd op de computer die het venster toont. Geen tab daar: geen actieve.
    pub(super) fn herstel_actief(&mut self) {
        if self.tabs.get(self.actief).is_some_and(|tab| tab.computer == self.computer) {
            return;
        }
        self.actief = self.tabs.iter().position(|tab| tab.computer == self.computer).unwrap_or(usize::MAX);
    }

    /// De slechtste status op deze computer.
    fn status_van(&self, computer: Option<&str>) -> Option<Status> {
        self.tabs.iter().filter(|tab| tab.computer.as_deref() == computer).flat_map(|tab| &tab.sessies).map(|s| s.status).min()
    }

    fn aantal_van(&self, computer: Option<&str>) -> usize {
        self.tabs.iter().filter(|tab| tab.computer.as_deref() == computer).map(|tab| tab.sessies.len()).sum()
    }

    /// De computers in het menu: deze Mac eerst.
    fn alle_computers(&self) -> Vec<Option<String>> {
        std::iter::once(None).chain(self.computers.iter().cloned().map(Some)).collect()
    }

    /// De vaste tab links: de Jera-sessie van de computer die het venster toont, met zijn naam,
    /// het pijltje naar de andere computers en het teken van een andere computer die op mij wacht.
    pub(super) fn kernel_tab(&self, th: &Thema, cx: &mut Context<Self>) -> Stateful<Div> {
        let thuis = self.thuis_van(self.computer.as_deref());
        let thuis_tab = self.tabs.iter().position(|tab| tab.computer == self.computer && tab.root == thuis);
        let naam: SharedString = self.computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into()).into();
        // De andere computer die het dringendst op mij wacht.
        let teken = self
            .alle_computers()
            .into_iter()
            .filter(|c| *c != self.computer)
            .filter_map(|c| Some((self.status_van(c.as_deref()).filter(|s| s.wacht())?, c)))
            .min_by_key(|(status, _)| *status);
        tab_vak(th, thuis_tab.is_some_and(|i| i == self.actief))
            .id("thuis")
            .flex_none()
            .w(px(t::B_KOLOM - t::B_LICHTEN - 2.0 * t::LIJN))
            .child(svg().data(LOGO).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
            .child(div().min_w_0().truncate().child(naam))
            .children(thuis_tab.and_then(|index| self.tabs[index].sessies.iter().map(|s| s.status).min()).map(|status| {
                let woord = status.woord();
                div()
                    .id("thuisstatus")
                    .flex_none()
                    .child(icoon(status, "thuisdraai", th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
            }))
            .child(
                div()
                    .id("computers")
                    .flex_none()
                    .flex()
                    .items_center()
                    .h_full()
                    .px(px(4.0))
                    .child(pijl(PIJL_OPEN, th).hover(|s| s.text_color(rgb(th.ink))))
                    .on_click(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.computer_menu = !this.computer_menu;
                        cx.notify();
                    })),
            )
            .child(div().flex_1())
            .children(teken.map(|(status, computer)| {
                let regel: SharedString = format!(
                    "{}: {}",
                    computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into()),
                    status.woord()
                )
                .into();
                div()
                    .id("teken")
                    .flex_none()
                    .child(icoon(status, "tekendraai", th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![regel.clone()])).into())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.toon_computer(computer.clone(), window, cx);
                    }))
            }))
            .on_click(cx.listener(|this, _, window, cx| this.open_thuis(window, cx)))
    }

    /// Het menu onder de kernel-tab: de computers met hun status en sessies, en een computer toevoegen.
    pub(super) fn computer_menu_vak(&self, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let regel = |id: ElementId| div().id(id).flex().items_center().gap(px(t::GAP)).h(px(t::H_RIJ + 4.0)).px(px(t::PAD));
        let computers = self.alle_computers();
        let rijen = computers.into_iter().enumerate().map(|(i, computer)| {
            let gekozen = computer == self.computer;
            let status = self.status_van(computer.as_deref()).unwrap_or(Status::Idle);
            let weg = computer.as_deref().is_some_and(|c| afstand::open_lijn(c).is_none());
            let naam = computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into());
            let rechts = match weg {
                true => t("geen verbinding", "not connected").to_string(),
                false => self.aantal_van(computer.as_deref()).to_string(),
            };
            regel(("computer", i).into())
                .border_l(px(t::STREEP))
                .border_color(transparent_black())
                .when(gekozen, |d| d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent)))
                .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
                .child(icoon(status, ("computerdraai", i), th))
                .child(div().flex_1().min_w_0().truncate().when(weg, |d| d.text_color(rgb(th.mute))).child(naam))
                .child(div().flex_none().font_weight(FontWeight::NORMAL).text_color(rgb(th.mute)).child(rechts))
                .on_click(cx.listener(move |this, _, window, cx| this.toon_computer(computer.clone(), window, cx)))
        }).collect::<Vec<_>>();
        let toevoegen = match self.naam_veld.as_ref().filter(|v| matches!(v.doel, Doel::Computer)) {
            Some(veld) => regel("computer-naam".into()).child(self.naam_invoer(veld, th, cx)).into_any_element(),
            None => regel("computer-toevoegen".into())
                .text_color(rgb(th.mute))
                .hover(|d| d.bg(rgb(th.sel)).text_color(rgb(th.ink)))
                .child(t("+ computer", "+ computer"))
                .on_click(cx.listener(|this, _, window, cx| this.start_naam(Doel::Computer, "", 0..0, window, cx)))
                .into_any_element(),
        };
        deferred(
            anchored().position(point(px(t::B_LICHTEN), px(t::H_TITELBALK - t::LIJN))).snap_to_window_with_margin(px(8.0)).child(
                menuvak(th)
                    .id("computermenu")
                    .w(px(320.0))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        // Typ ik een naam, dan blijft het menu open tot die klaar is.
                        if !this.naam_veld.as_ref().is_some_and(|v| matches!(v.doel, Doel::Computer)) {
                            this.computer_menu = false;
                            cx.notify();
                        }
                    }))
                    .children(rijen)
                    .child(scheiding(th))
                    .child(toevoegen),
            ),
        )
        .with_priority(2)
        .into_any_element()
    }

    /// Over de terminal van een andere computer zolang de lijn weg is: het laatste beeld gedempt,
    /// met onderaan wat er is.
    pub(super) fn lijn_weg(&self, terminal: Option<&Entity<TerminalView>>, th: &Thema, cx: &App) -> Option<Div> {
        let computer = self.tabs.get(self.actief)?.computer.clone()?;
        if !terminal?.read(cx).lijn_weg() {
            return None;
        }
        let regel = match crate::taal::engels() {
            true => format!("No connection to {computer}. Is it on?"),
            false => format!("Geen verbinding met {computer}. Staat hij aan?"),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .justify_end()
                .bg(rgba((th.bg << 8) | 0xB3))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(t::H_RIJ + 6.0))
                        .px(px(t::TAB_PAD))
                        .bg(rgb(th.bar))
                        .border_t(px(t::LIJN))
                        .border_color(rgb(th.line_strong))
                        .child(regel),
                ),
        )
    }
}
