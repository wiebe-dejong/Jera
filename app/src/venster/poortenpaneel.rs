//! De teller rechts in de regel onderaan en de lade erboven met drie kopjes: poorten, browsers en
//! artifacts, van het project in de actieve tab.
//! Een kopje zonder regels staat er niet.
//! Elke regel noemt de sessie die het startte; "sessie gestopt" als die sessie niet meer draait.

use super::*;
use crate::artifacts::{self, Artifact};
use crate::poorten::{self, Browser, Poort};

/// De breedte van de lade binnen haar rand.
const B_PANEEL: f32 = 360.0;
const H_PLAATJE: f32 = 180.0;

impl Sessie {
    /// Hoe `poorten` en `artifacts` de sessie kennen. Leeg als haar terminal niet is gestart.
    pub(super) fn als_terminal(&self, cx: &App) -> Option<poorten::Terminal> {
        let terminal = self.terminal.read(cx);
        Some(poorten::Terminal {
            kenmerk: terminal.kenmerk.clone(),
            soort: self.soort,
            shell: terminal.pid?,
            map: self.map.clone(),
            gesprek: self.gesprek.clone(),
        })
    }
}

impl Jera {
    /// De sessie in Jera met dit kenmerk of gesprek-id.
    fn sessie_van(&self, id: &str, cx: &App) -> Option<&Sessie> {
        let (ouder, _) = self.poorten.sessies.get(id)?;
        self.tabs.iter().flat_map(|tab| &tab.sessies).find(|s| s.terminal.read(cx).pid == Some(*ouder))
    }

    /// Stopt de poorten en sluit de browsers die de sessie startte. Voor als ik een sessie in Jera sluit.
    pub(super) fn ruim_op(&self, sessie: &Sessie, cx: &App) {
        let Some(terminal) = sessie.als_terminal(cx) else { return };
        let shell = terminal.shell;
        let bekend = self.poorten.van_shell(shell);
        // De andere sessies erbij, anders lijkt wat daarvan is soms van deze. Haar tab kan al weg zijn.
        let mut terminals = self.terminals(cx);
        terminals.push(terminal);
        cx.background_executor()
            .spawn(async move {
                // Ook wat er sinds de laatste ronde bij kwam.
                let (mut pids, mut namen) = poorten::lees(&terminals).van_shell(shell);
                pids.extend(bekend.0);
                namen.extend(bekend.1);
                pids.into_iter().for_each(poorten::stop);
                namen.iter().for_each(|naam| poorten::sluit(naam));
            })
            .detach();
    }

    /// De artifacts van de sessies van dit project die draaien, in de volgorde van de tabs.
    fn artifacts_van(&self, root: &Path, cx: &App) -> Vec<(&String, &Artifact)> {
        let stand = &self.poorten;
        let volgorde: Vec<u32> = self.tabs.iter().flat_map(|tab| &tab.sessies).filter_map(|s| s.terminal.read(cx).pid).collect();
        let mut sessies: Vec<&String> = self
            .artifacts
            .keys()
            .filter(|id| stand.sessies.contains_key(*id) && stand.van_project(Some(id.as_str()), root))
            .collect();
        sessies.sort_by_key(|id| {
            let (ouder, naam) = &stand.sessies[*id];
            (volgorde.iter().position(|p| p == ouder).unwrap_or(usize::MAX), naam.clone())
        });
        sessies.into_iter().flat_map(|id| self.artifacts[id].iter().map(move |a| (id, a))).collect()
    }

    /// De teller rechts in de regel onderaan: per soort het woord in `mute` en het aantal in `ink`, vet.
    /// Een soort met 0 staat er niet. Open heeft hij een streep in `accent` erboven.
    pub(super) fn teller(&self, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let root = self.tabs.get(self.actief).map(|tab| tab.root.as_path())?;
        let aantallen = [
            (t("poorten", "ports"), self.poorten.poorten_van(root).count()),
            ("browsers", self.poorten.browsers_van(root).count()),
            ("artifacts", self.artifacts_van(root, cx).len()),
        ];
        let aantallen: Vec<_> = aantallen.into_iter().filter(|(_, n)| *n > 0).collect();
        if aantallen.is_empty() {
            return None;
        }
        let open = self.poorten_open;
        let woord = if open { th.ink } else { th.mute };
        let items = aantallen.into_iter().enumerate().flat_map(|(i, (label, n))| {
            let item = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(t::TAB_PAD))
                .child(div().text_color(rgb(woord)).child(label))
                .child(div().font_weight(FontWeight::BOLD).child(n.to_string()));
            (i > 0).then(|| lijn(th).into_any_element()).into_iter().chain([item.into_any_element()])
        });
        Some(
            div()
                .id("teller")
                .flex()
                .flex_none()
                .border_t(px(t::STREEP))
                .pb(px(t::STREEP))
                .border_color(transparent_black())
                .when(open, |d| d.border_color(rgb(th.accent)))
                .when(!open, |d| d.hover(|d| d.bg(rgb(th.sel))))
                .children(items)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.poorten_open = !this.poorten_open;
                    cx.notify();
                })),
        )
    }

    /// De lade boven de teller, over de terminal, rechts tegen de rand. Een klik ernaast sluit haar.
    pub(super) fn lade(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let achter = div()
            .id("lade-achter")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.poorten_open = false;
                cx.notify();
            }));
        let lade = div()
            .id("lade")
            .max_h_full()
            .w(px(B_PANEEL + 2.0 * t::LIJN))
            .overflow_y_scroll()
            .occlude()
            .bg(rgb(th.bg))
            .border(px(t::LIJN))
            .border_b_0()
            .border_color(rgb(th.line_strong))
            .child(self.poortenpaneel(th, cx));
        // Tussen de titelbalk en de regel onderaan, onderaan.
        let vak = div()
            .absolute()
            .top(px(t::H_TITELBALK))
            .bottom(px(t::H_RIJ + t::LIJN))
            .right_0()
            .flex()
            .flex_col()
            .justify_end()
            .child(lade);
        div().absolute().inset_0().child(achter).child(vak)
    }

    /// Bij wie iets hoort: de titel van de sessie, haar naam als ze niet in Jera draait, of "sessie gestopt".
    fn van_wie(&self, sessie: &Option<String>, cx: &App) -> Option<String> {
        let id = sessie.as_ref()?;
        Some(match (self.sessie_van(id, cx), self.poorten.sessies.get(id)) {
            (Some(sessie), _) => titel(sessie, cx),
            (None, Some((_, naam))) => naam.clone(),
            (None, None) => t("sessie gestopt", "session ended").into(),
        })
    }

    pub(super) fn poortenpaneel(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let stand = &self.poorten;
        let mut rijen: Vec<AnyElement> = Vec::new();
        let leeg = || div().p(px(t::PAD)).text_color(rgb(th.mute)).child(t("Er luistert niets.", "Nothing is listening."));
        let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.as_path()) else { return leeg() };

        let poorten: Vec<&Poort> = stand.poorten_van(root).collect();
        if !poorten.is_empty() {
            let wezen: Vec<u32> = poorten.iter().filter(|p| stand.wees(&p.sessie)).map(|p| p.pid).collect();
            rijen.push(
                groepkop(t("Poorten", "Ports").into(), th)
                    .when(!wezen.is_empty(), |d| {
                        d.child(gevaar_knop("stop-wezen", t("Stop gestopte", "Stop ended"), th).mr(px(t::PAD)).on_click(
                            cx.listener(move |_, _, _, cx| {
                                let wezen = wezen.clone();
                                cx.background_executor().spawn(async move { wezen.into_iter().for_each(poorten::stop) }).detach();
                            }),
                        ))
                    })
                    .into_any_element(),
            );
            for poort in poorten {
                rijen.push(self.poort_rij(poort, th, cx));
            }
        }

        let browsers: Vec<&Browser> = stand.browsers_van(root).collect();
        if !browsers.is_empty() {
            let wezen: Vec<String> = browsers.iter().filter(|b| stand.wees(&b.sessie)).map(|b| b.naam.clone()).collect();
            rijen.push(
                groepkop(t("Browsers", "Browsers").into(), th)
                    .when(!wezen.is_empty(), |d| {
                        d.child(gevaar_knop("sluit-wezen", t("Sluit gestopte", "Close ended"), th).mr(px(t::PAD)).on_click(
                            cx.listener(move |_, _, _, cx| {
                                let wezen = wezen.clone();
                                cx.background_executor().spawn(async move { wezen.iter().for_each(|naam| poorten::sluit(naam)) }).detach();
                            }),
                        ))
                    })
                    .into_any_element(),
            );
            for browser in browsers {
                rijen.extend(self.browser_rijen(browser, th, cx));
            }
        }

        let artifacts = self.artifacts_van(root, cx);
        if !artifacts.is_empty() {
            rijen.push(groepkop(t("Artifacts", "Artifacts").into(), th).into_any_element());
            for (id, artifact) in artifacts {
                rijen.push(artifact_rij(id, artifact, self.van_wie(&Some(id.clone()), cx), th, cx));
            }
        }

        if rijen.is_empty() {
            return leeg();
        }
        div().pb(px(8.0)).children(rijen)
    }

    /// Eén poort: het nummer in vet, het commando, de sessie (of zonder sessie de map) in `mute`, Openen en Stoppen.
    fn poort_rij(&self, poort: &Poort, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let (nummer, pid) = (poort.nummer, poort.pid);
        let map = self.van_wie(&poort.sessie, cx).unwrap_or_else(|| naam(&poort.map));
        let tip: Vec<SharedString> = vec![poort.commando.clone().into(), poort.map.display().to_string().into()];
        div()
            .id(SharedString::from(format!("poort-{nummer}-{pid}")))
            .flex()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ))
            .px(px(t::PAD))
            .child(div().flex_none().w(px(42.0)).font_weight(FontWeight::BOLD).child(nummer.to_string()))
            .child(
                div()
                    .id(SharedString::from(format!("poorttekst-{nummer}-{pid}")))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .child(div().min_w_0().truncate().child(poort.commando.clone()))
                    .child(div().flex_none().text_color(rgb(th.mute)).child(map))
                    .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
            )
            .child(
                knop_vak(th)
                    .id(SharedString::from(format!("openen-{nummer}-{pid}")))
                    .child(t("Openen", "Open"))
                    .on_click(cx.listener(move |_, _, _, _| poorten::open(nummer))),
            )
            .child(
                gevaar_knop(SharedString::from(format!("stoppen-{nummer}-{pid}")), t("Stoppen", "Stop"), th)
                    .on_click(cx.listener(move |_, _, _, _| poorten::stop(pid))),
            )
            .into_any_element()
    }

    /// Een agent-browser: de sessie die hem startte, Sluiten, en eronder het plaatje van wat hij nu toont.
    fn browser_rijen(&self, browser: &Browser, th: &Thema, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let naam = browser.naam.clone();
        let wie = self.van_wie(&browser.sessie, cx).unwrap_or_else(|| t("zonder sessie", "no session").into());
        let rij = div()
            .flex()
            .items_center()
            .gap(px(t::GAP))
            .h(px(t::H_RIJ))
            .px(px(t::PAD))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .child(div().min_w_0().truncate().child(wie)),
            )
            .child(
                gevaar_knop(SharedString::from(format!("sluit-{naam}")), t("Sluiten", "Close"), th).on_click(cx.listener(
                    move |_, _, _, cx| {
                        let naam = naam.clone();
                        cx.background_executor().spawn(async move { poorten::sluit(&naam) }).detach();
                    },
                )),
            )
            .into_any_element();
        // Het plaatje past in de breedte van het paneel en in `H_PLAATJE`, met de verhouding van de pagina.
        let plaatje = self.plaatjes.get(&browser.naam).map(|beeld| {
            let maat = beeld.size(0);
            let (b, h) = (maat.width.0.max(1) as f32, maat.height.0.max(1) as f32);
            let schaal = ((B_PANEEL - 2.0 * t::PAD - 2.0 * t::LIJN) / b).min(H_PLAATJE / h);
            div()
                .mx(px(t::PAD))
                .mt(px(2.0))
                .mb(px(6.0))
                .flex()
                .child(
                    div()
                        .border(px(t::LIJN))
                        .border_color(rgb(th.line))
                        .child(img(beeld.clone()).w(px(b * schaal)).h(px(h * schaal))),
                )
                .into_any_element()
        });
        std::iter::once(rij).chain(plaatje).collect()
    }
}

/// Een artifact van sessie `id`: de titel, de sessie in `mute` en Openen. De link staat onder de muis.
fn artifact_rij(id: &str, artifact: &Artifact, wie: Option<String>, th: &Thema, cx: &mut Context<Jera>) -> AnyElement {
    let url = artifact.url.clone();
    let tip: Vec<SharedString> = vec![url.clone().into()];
    div()
        .flex()
        .items_center()
        .gap(px(t::GAP))
        .h(px(t::H_RIJ))
        .px(px(t::PAD))
        .child(
            div()
                .id(SharedString::from(format!("artifact-{id}-{url}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .child(artifact.titel.clone())
                .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
        )
        .children(wie.map(|wie| div().flex_none().max_w(px(120.0)).truncate().text_color(rgb(th.mute)).child(wie)))
        .child(
            knop_vak(th)
                .id(SharedString::from(format!("artifact-open-{id}-{url}")))
                .child(t("Openen", "Open"))
                .on_click(cx.listener(move |_, _, _, cx| artifacts::open(&url, cx))),
        )
        .into_any_element()
}

/// De kop van een groep, in `mute`.
fn groepkop(kop: String, th: &Thema) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(t::H_RIJ + 2.0))
        .mt(px(8.0))
        .pl(px(t::PAD))
        .text_color(rgb(th.mute))
        .child(div().flex_1().min_w_0().truncate().child(kop))
}

/// Een knop van de soort gevaar: tekst in `bad`, voor wat iets stopt of sluit.
fn gevaar_knop(id: impl Into<ElementId>, woord: &'static str, th: &Thema) -> Stateful<Div> {
    knop_vak(th).id(id).text_color(rgb(th.bad)).child(woord)
}
