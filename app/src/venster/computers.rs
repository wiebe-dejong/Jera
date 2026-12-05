//! De andere computers: de wisselaar links in de titelbalk wisselt tussen deze Mac en een andere
//! computer, en het venster toont dan de tabs van die computer. Toevoegen gaat in de menubalk,
//! onder Jera › Computers (`instellingen.rs`). De sessies daar houdt Jera zonder venster vast
//! (`dienst.rs`); Jera hier vraagt steeds wat er draait en koppelt eraan.

use super::*;

/// Zo vaak vraagt Jera elke andere computer welke sessies er draaien.
const LIJST_ELKE: Duration = Duration::from_secs(10);

/// Zo vaak vraagt Jera elke andere computer de stand van zijn sessies, en om de zoveel keer de poorten.
const STAAT_ELKE: Duration = Duration::from_secs(1);
const POORTEN_RONDES: u64 = 3;

const LAPTOP: &[u8] = include_bytes!("../../iconen/laptop.svg");
const WERELDBOL: &[u8] = include_bytes!("../../iconen/wereldbol.svg");

/// Hoe de lijn naar een andere computer erbij staat, voor de kleur van zijn wereldbol.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lijn {
    Verbonden,
    Verbinden,
    Weg,
}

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
        crate::instellingen::ververs_menu(cx);
    }

    /// Haalt een computer uit de wisselaar. Zijn sessies daar lopen door; zijn tabs hier blijven
    /// verborgen tot Jera opnieuw start, en komen terug als ik hem weer toevoeg.
    pub(super) fn haal_computer_weg(&mut self, computer: &str, window: &mut Window, cx: &mut Context<Self>) {
        afstand::haal_weg(computer);
        self.computers.retain(|c| c != computer);
        self.lijn_daar.remove(computer);
        if self.computer.as_deref() == Some(computer) {
            self.toon_computer(None, window, cx);
        }
        crate::instellingen::ververs_menu(cx);
        cx.notify();
    }

    /// Het menu Jera › Computers: zet hem erin of haalt hem eruit.
    pub(super) fn kies_computer(&mut self, computer: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.computers.iter().any(|c| c == computer) {
            true => self.haal_computer_weg(computer, window, cx),
            false => {
                self.voeg_computer_toe(computer, cx);
                self.toon_computer(Some(computer.into()), window, cx);
            }
        }
    }

    /// Hoe de lijn naar `computer` erbij staat. Was hij verbonden en is de lijn nu weg, dan verbindt Jera opnieuw.
    pub(super) fn lijn_van(&self, computer: &str) -> Lijn {
        match self.lijn_daar.get(computer) {
            Some(Lijn::Verbonden) if afstand::open_lijn(computer).is_some() => Lijn::Verbonden,
            Some(Lijn::Weg) => Lijn::Weg,
            _ => Lijn::Verbinden,
        }
    }

    /// Vraagt `computer` steeds welke sessies er draaien, en zet die erbij die Jera nog niet heeft.
    pub(super) fn volg_computer(computer: String, cx: &mut Context<Self>) {
        Self::volg_staat(computer.clone(), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let c = computer.clone();
                let lijst = cx.background_executor().spawn(async move { afstand::lijst(&c) }).await;
                let door = this.update(cx, |this, cx| {
                    if !this.computers.contains(&computer) {
                        return false;
                    }
                    match lijst {
                        Some((lopend, thuis)) => {
                            this.lijn_daar.insert(computer.clone(), Lijn::Verbonden);
                            this.thuis_daar.insert(computer.clone(), thuis);
                            this.koppel(&computer, lopend, cx);
                        }
                        None => {
                            this.lijn_daar.insert(computer.clone(), Lijn::Weg);
                        }
                    }
                    cx.notify();
                    true
                });
                if !door.unwrap_or(false) {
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
                let door = this.update(cx, |this, cx| {
                    if !this.computers.contains(&computer) {
                        return false;
                    }
                    let Some(antwoord) = antwoord else { return true };
                    if this.lijn_daar.insert(computer.clone(), Lijn::Verbonden) != Some(Lijn::Verbonden) {
                        cx.notify();
                    }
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
                    true
                });
                if !door.unwrap_or(false) {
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

    /// De korte naam van een computer in beeld; deze Mac is `mac`.
    fn naam_van(computer: Option<&str>) -> String {
        computer.map(afstand::kort).unwrap_or_else(|| "mac".into())
    }

    /// Het icoon van een computer: een laptop voor deze Mac in `kleur`, een wereldbol voor een
    /// andere in de kleur van de lijn: groen verbonden, grijs bij verbinden, rood als hij weg is.
    fn computer_icoon(&self, computer: Option<&str>, kleur: u32, th: &Thema) -> Svg {
        let (data, kleur) = match computer.map(|c| self.lijn_van(c)) {
            None => (LAPTOP, kleur),
            Some(Lijn::Verbonden) => (WERELDBOL, th.ok),
            Some(Lijn::Verbinden) => (WERELDBOL, th.mute),
            Some(Lijn::Weg) => (WERELDBOL, th.bad),
        };
        svg().data(data).flex_none().size(px(t::ICOON)).text_color(rgb(kleur))
    }

    /// De andere computer die het dringendst op mij wacht, met die status.
    fn wacht_elders(&self) -> Option<(Status, Option<String>)> {
        self.alle_computers()
            .into_iter()
            .filter(|c| *c != self.computer)
            .filter_map(|c| Some((self.status_van(c.as_deref()).filter(|s| s.wacht())?, c)))
            .min_by_key(|(status, _)| *status)
    }

    /// Wisselt naar `computer` en kiest daar de sessie die het dringendst op mij wacht.
    fn ga_naar_wacht(&mut self, computer: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.toon_computer(computer.clone(), window, cx);
        let wacht = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.computer == computer)
            .flat_map(|(i, tab)| tab.sessies.iter().enumerate().map(move |(j, s)| (s.status, i, j)))
            .filter(|(status, ..)| status.wacht())
            .min_by_key(|(status, ..)| *status);
        if let Some((_, i, j)) = wacht {
            self.actief = i;
            self.tabs[i].gekozen = j;
            self.focus(window, cx);
        }
        cx.notify();
    }

    /// Links in de titelbalk, tot de lijn van de kolom: de gekozen computer met ▾, en rechts een
    /// andere computer zolang daar een sessie op mij wacht.
    pub(super) fn wisselaar(&self, th: &Thema, cx: &mut Context<Self>) -> Stateful<Div> {
        let volle: SharedString = self.computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into()).into();
        let elders = self.wacht_elders();
        div()
            .id("computers")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP_KLEIN))
            .w(px(t::B_KOLOM - t::B_LICHTEN - t::LIJN))
            .h_full()
            .pr(px(t::TAB_PAD))
            .font_weight(FontWeight::BOLD)
            .text_color(rgb(th.ink))
            .when(self.computer_menu, |d| d.bg(rgb(th.sel)))
            .child(self.computer_icoon(self.computer.as_deref(), th.ink, th))
            .child(div().min_w_0().truncate().child(Self::naam_van(self.computer.as_deref())))
            .child(pijl(PIJL_OPEN, th))
            .tooltip(move |_, cx| cx.new(|_| Tip(vec![volle.clone()])).into())
            .child(div().flex_1())
            .children(elders.map(|(status, computer)| {
                let regel: SharedString =
                    format!("{}: {}", computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into()), status.woord()).into();
                div()
                    .id("teken")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(GAP_KLEIN))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgb(th.mute))
                    .hover(|d| d.text_color(rgb(th.ink)))
                    .child(self.computer_icoon(computer.as_deref(), th.mute, th))
                    .child(Self::naam_van(computer.as_deref()))
                    .child(icoon(status, "tekendraai", th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![regel.clone()])).into())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.ga_naar_wacht(computer.clone(), window, cx);
                    }))
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.computer_menu = !this.computer_menu;
                cx.notify();
            }))
    }

    /// De vaste eerste tab: de Jera-sessie van de gekozen computer, met haar status.
    pub(super) fn kernel_tab(&self, th: &Thema, cx: &mut Context<Self>) -> Stateful<Div> {
        let thuis = self.thuis_van(self.computer.as_deref());
        let thuis_tab = self.tabs.iter().position(|tab| tab.computer == self.computer && tab.root == thuis);
        tab_vak(th, thuis_tab.is_some_and(|i| i == self.actief))
            .id("thuis")
            .flex_none()
            .child(svg().data(LOGO).flex_none().size(px(t::ICOON)).text_color(rgb(th.ink)))
            .tooltip(|_, cx| cx.new(|_| Tip(vec!["kernel".into()])).into())
            .children(thuis_tab.and_then(|index| self.tabs[index].sessies.iter().map(|s| s.status).min()).map(|status| {
                let woord = status.woord();
                div()
                    .id("thuisstatus")
                    .flex_none()
                    .child(icoon(status, "thuisdraai", th))
                    .tooltip(move |_, cx| cx.new(|_| Tip(vec![woord.into()])).into())
            }))
            .on_click(cx.listener(|this, _, window, cx| this.open_thuis(window, cx)))
    }

    /// Het menu ▾ van de wisselaar: de computers met hun status en sessies.
    pub(super) fn computer_menu_vak(&self, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let regel = |id: ElementId| div().id(id).flex().items_center().gap(px(t::GAP)).h(px(t::H_RIJ + 4.0)).px(px(t::PAD));
        let rijen = self.alle_computers().into_iter().enumerate().map(|(i, computer)| {
            let gekozen = computer == self.computer;
            let status = self.status_van(computer.as_deref()).unwrap_or(Status::Idle);
            let rechts = match computer.as_deref().map(|c| self.lijn_van(c)) {
                Some(Lijn::Weg) => t("geen verbinding", "not connected").to_string(),
                _ => self.aantal_van(computer.as_deref()).to_string(),
            };
            let volle: SharedString = computer.clone().unwrap_or_else(|| t("deze mac", "this mac").into()).into();
            regel(("computer", i).into())
                .border_l(px(t::STREEP))
                .border_color(transparent_black())
                .when(gekozen, |d| d.bg(rgb(th.sel)).font_weight(FontWeight::BOLD).border_color(rgb(th.accent)))
                .when(!gekozen, |d| d.hover(|d| d.bg(rgb(th.sel))))
                .child(icoon(status, ("computerdraai", i), th))
                .child(self.computer_icoon(computer.as_deref(), th.ink, th))
                .child(div().flex_1().min_w_0().truncate().child(Self::naam_van(computer.as_deref())))
                .child(div().flex_none().font_weight(FontWeight::NORMAL).text_color(rgb(th.mute)).child(rechts))
                .tooltip(move |_, cx| cx.new(|_| Tip(vec![volle.clone()])).into())
                .on_click(cx.listener(move |this, _, window, cx| this.toon_computer(computer.clone(), window, cx)))
        });
        deferred(
            anchored().position(point(px(t::B_LICHTEN), px(t::H_TITELBALK - t::LIJN))).snap_to_window_with_margin(px(8.0)).child(
                menuvak(th)
                    .id("computermenu")
                    .w(px(t::B_KOLOM - t::B_LICHTEN))
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.computer_menu = false;
                        cx.notify();
                    }))
                    .children(rijen),
            ),
        )
        .with_priority(2)
        .into_any_element()
    }

    /// Jera › Computers › andere naam…: een dialoog met één veld, voor een computer die niet op Tailscale staat.
    pub(super) fn computer_dialoog(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let veld = self.naam_veld.as_ref().filter(|v| matches!(v.doel, Doel::Computer))?;
        Some(
            deferred(
                div()
                    .id("computer-achter")
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.stop_naam(window, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(420.0))
                            .bg(rgb(th.bg))
                            .border(px(t::LIJN))
                            .border_color(rgb(th.line_strong))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(px(t::H_TITELBALK))
                                    .px(px(t::PAD))
                                    .bg(rgb(th.bar))
                                    .border_b(px(t::LIJN))
                                    .border_color(rgb(th.line))
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("computer", "computer")),
                            )
                            .child(div().flex().p(px(t::PAD)).child(self.naam_invoer(veld, th, cx))),
                    ),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }

    /// Over de terminal van een andere computer zolang de lijn weg is: het laatste beeld gedempt,
    /// met onderaan wat er is.
    pub(super) fn lijn_weg(&self, terminal: Option<&Entity<TerminalView>>, th: &Thema, cx: &App) -> Option<Div> {
        let computer = self.tabs.get(self.actief)?.computer.clone()?;
        if !terminal?.read(cx).lijn_weg() {
            return None;
        }
        let computer = afstand::kort(&computer);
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
