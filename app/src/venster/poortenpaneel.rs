use gpui_kit::base::FocusTrapElement;

use super::*;
use crate::artifacts::{self, Artifact};
use crate::crash;
use crate::poorten::{self, Browser, Poort, Proces};
use volgen::wek;

const B_PANEEL: f32 = 460.0;
const H_PLAATJE: f32 = 180.0;
const B_WIE: f32 = 120.0;
const MAX_TIP: usize = 600;

const STOP_WACHT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq)]
enum Stopt {
    Bezig,
    Weigert,
    Mislukt,
}

#[derive(Default)]
pub(super) struct Poorten {
    pub(super) stand: poorten::Stand,
    pub(super) artifacts: HashMap<String, Vec<Artifact>>,
    pub(super) plaatjes: HashMap<String, Arc<RenderImage>>,
}

#[derive(Default)]
struct Stoppen(HashMap<(u16, Proces), Stopt>);

impl Global for Stoppen {}

impl Sessie {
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
    fn sessie_van(&self, id: &str, cx: &App) -> Option<&Sessie> {
        let (ouder, _) = self.poorten.stand.sessies.get(id)?;
        self.sessies().find(|s| s.terminal.read(cx).pid == Some(*ouder))
    }

    pub(super) fn ruim_op(&self, sessie: &Sessie, cx: &App) {
        let Some(terminal) = sessie.als_terminal(cx) else { return };
        let shell = terminal.shell;
        let bekend = self.poorten.stand.van_shell(shell);
        let mut terminals = self.terminals(cx);
        terminals.push(terminal);
        cx.background_executor()
            .spawn(async move {
                let (mut processen, mut browsers) = crash::veilig(|| poorten::lees(&terminals).van_shell(shell)).unwrap_or_default();
                processen.extend(bekend.0);
                browsers.extend(bekend.1.into_iter().filter(|b| !browsers.contains(b)).collect::<Vec<_>>());
                for proces in processen {
                    if let Some(Err(fout)) = crash::veilig(|| poorten::stop(proces, false)) {
                        crate::logboek::noteer("poorten", &format!("stoppen: {fout}"));
                    }
                }
                crash::veilig(|| browsers.iter().for_each(poorten::sluit));
                wek();
            })
            .detach();
    }

    fn stop_poort(&mut self, poort: &Poort, hard: bool, cx: &mut Context<Self>) {
        let (sleutel, container) = ((poort.nummer, poort.proces), poort.container.clone());
        let proces = poort.proces;
        let stoppen = &mut cx.default_global::<Stoppen>().0;
        stoppen.retain(|(_, proces), _| proces.leeft());
        stoppen.insert(sleutel, Stopt::Bezig);
        cx.notify();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let is_container = container.is_some();
            let gelukt = cx
                .background_executor()
                .spawn(async move {
                    let stop = || match container {
                        Some(naam) => poorten::stop_container(&naam).then_some(()).ok_or_else(|| "docker stop".to_string()),
                        None => poorten::stop(proces, hard).map_err(|fout| fout.to_string()),
                    };
                    crash::veilig(stop).unwrap_or_else(|| Err("panic".into()))
                })
                .await;
            let begin = Instant::now();
            while gelukt.is_ok() && !is_container && proces.leeft() && begin.elapsed() < STOP_WACHT {
                cx.background_executor().timer(Duration::from_millis(200)).await;
            }
            let mislukt = gelukt.is_err();
            let _ = this.update(cx, |_, cx| {
                let stoppen = &mut cx.default_global::<Stoppen>().0;
                match gelukt {
                    Err(fout) => {
                        crate::logboek::noteer("poorten", &format!("stoppen: {fout}"));
                        stoppen.insert(sleutel, Stopt::Mislukt);
                    }
                    Ok(()) if !is_container && proces.leeft() => _ = stoppen.insert(sleutel, Stopt::Weigert),
                    Ok(()) => _ = stoppen.remove(&sleutel),
                }
                cx.notify();
            });
            wek();
            if mislukt {
                cx.background_executor().timer(STOP_WACHT).await;
                let _ = this.update(cx, |_, cx| {
                    cx.default_global::<Stoppen>().0.remove(&sleutel);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn wissel_poorten(&mut self, cx: &mut Context<Self>) {
        self.bovenop.lade = !self.bovenop.lade;
        if self.bovenop.lade {
            wek();
        }
        cx.notify();
    }

    fn artifacts_van(&self, root: &Path, cx: &App) -> Vec<(&String, &Artifact)> {
        let stand = &self.poorten.stand;
        let volgorde: Vec<u32> = self.sessies().filter_map(|s| s.terminal.read(cx).pid).collect();
        let mut sessies: Vec<&String> = self
            .poorten
            .artifacts
            .keys()
            .filter(|id| stand.sessies.contains_key(*id) && stand.van_project(Some(id.as_str()), root))
            .collect();
        sessies.sort_by_key(|id| {
            let sessie = stand.sessies.get(*id);
            (sessie.and_then(|(ouder, _)| volgorde.iter().position(|p| p == ouder)).unwrap_or(usize::MAX), sessie.map(|(_, naam)| naam))
        });
        sessies.into_iter().flat_map(|id| self.poorten.artifacts.get(id).into_iter().flatten().map(move |a| (id, a))).collect()
    }

    pub(super) fn teller(&self, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let root = self.tabs.get(self.actief).map(|tab| tab.root.as_path())?;
        let aantallen = [
            (t("poorten", "ports"), self.poorten.stand.poorten_van(root).count()),
            ("browsers", self.poorten.stand.browsers_van(root).count()),
            ("artifacts", self.artifacts_van(root, cx).len()),
        ];
        let aantallen: Vec<_> = aantallen.into_iter().filter(|(_, n)| *n > 0).collect();
        if aantallen.is_empty() {
            return None;
        }
        let open = self.bovenop.lade;
        let woord = if open { th.ink } else { th.mute };
        let naam = aantallen.iter().map(|(label, n)| format!("{label} {n}")).collect::<Vec<_>>().join(", ");
        let items = aantallen.into_iter().enumerate().flat_map(|(i, (label, n))| {
            let item = div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(thema::TAB_PAD))
                .child(div().text_color(rgb(woord)).child(label))
                .child(div().font_weight(FontWeight::BOLD).child(n.to_string()));
            (i > 0).then(|| lijn(th).into_any_element()).into_iter().chain([item.into_any_element()])
        });
        Some(
            div()
                .id("teller")
                .role(Role::Button)
                .aria_label(naam)
                .aria_expanded(open)
                .bereikbaar(th)
                .flex()
                .flex_none()
                .border_t(px(thema::STREEP))
                .pb(px(thema::STREEP))
                .border_color(transparent_black())
                .when(open, |d| d.border_color(rgb(th.accent)))
                .when(!open, |d| d.hover(|d| d.bg(rgb(th.sel))))
                .children(items)
                .on_click(cx.listener(|this, _, _, cx| this.wissel_poorten(cx))),
        )
    }

    pub(super) fn lade(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let achter = div()
            .id("lade-achter")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.bovenop.lade = false;
                cx.notify();
            }));
        let lade = div()
            .id("lade")
            .role(Role::Dialog)
            .aria_label(t("poorten, browsers en artifacts", "ports, browsers and artifacts"))
            .max_h_full()
            .w(px(B_PANEEL + 2.0 * thema::LIJN))
            .overflow_y_scroll()
            .track_scroll(&self.toetsen.boven_rol)
            .occlude()
            .bg(rgb(th.bg))
            .border(px(thema::LIJN))
            .border_b_0()
            .border_color(rgb(th.line_strong))
            .child(self.poortenpaneel(th, cx))
            .focus_trap("lade-focus", &self.toetsen.vak);
        let vak = div()
            .absolute()
            .top(px(thema::H_TITELBALK))
            .bottom(px(thema::H_RIJ + thema::LIJN))
            .right_0()
            .flex()
            .flex_col()
            .justify_end()
            .child(lade);
        div().absolute().inset_0().child(achter).child(vak)
    }

    fn van_wie(&self, sessie: &Option<String>, cx: &App) -> Option<String> {
        let id = sessie.as_ref()?;
        Some(match (self.sessie_van(id, cx), self.poorten.stand.sessies.get(id)) {
            (Some(sessie), _) => titel(sessie, cx),
            (None, Some((_, naam))) => naam.clone(),
            (None, None) => t("sessie gestopt", "session ended").into(),
        })
    }

    pub(super) fn poortenpaneel(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let stand = &self.poorten.stand;
        let mut rijen: Vec<AnyElement> = Vec::new();
        let leeg = || {
            let niets = t("Er luistert niets.", "Nothing is listening.");
            div().id("poorten-leeg").role(Role::Label).aria_label(niets).p(px(thema::PAD)).text_color(rgb(th.mute)).child(niets)
        };
        let Some(root) = self.tabs.get(self.actief).map(|tab| tab.root.as_path()) else { return leeg() };

        let poorten: Vec<&Poort> = stand.poorten_van(root).collect();
        if !poorten.is_empty() {
            let wezen: Vec<Poort> = poorten.iter().filter(|p| stand.wees(&p.sessie)).map(|p| (*p).clone()).collect();
            rijen.push(
                groepkop(t("Poorten", "Ports").into(), th)
                    .when(!wezen.is_empty(), |d| {
                        d.child(gevaar_knop(th, "stop-wezen", t("Stop gestopte", "Stop ended")).mr(px(thema::PAD)).on_click(
                            cx.listener(move |this, _, _, cx| wezen.iter().for_each(|poort| this.stop_poort(poort, false, cx))),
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
            let wezen: Vec<Browser> = browsers.iter().filter(|b| stand.wees(&b.sessie)).map(|b| (*b).clone()).collect();
            rijen.push(
                groepkop(t("Browsers", "Browsers").into(), th)
                    .when(!wezen.is_empty(), |d| {
                        d.child(gevaar_knop(th, "sluit-wezen", t("Sluit gestopte", "Close ended")).mr(px(thema::PAD)).on_click(
                            cx.listener(move |_, _, _, cx| {
                                sluit_browsers(wezen.clone(), cx);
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
        div().id("poorten-rijen").pb(px(8.0)).children(rijen)
    }

    fn poort_rij(&self, poort: &Poort, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let (nummer, pid) = (poort.nummer, poort.proces.pid);
        let map = self.van_wie(&poort.sessie, cx).unwrap_or_else(|| naam(&poort.map));
        let kort: String = poort.commando.chars().take(MAX_TIP).collect();
        let kort = if kort.len() < poort.commando.len() { kort + "…" } else { kort };
        let tip: Vec<SharedString> = vec![kort.clone().into(), poort.map.display().to_string().into()];
        let stopt = cx.try_global::<Stoppen>().and_then(|s| s.0.get(&(nummer, poort.proces)).copied());
        let id = SharedString::from(format!("stoppen-{nummer}-{pid}"));
        let knop = match stopt {
            Some(Stopt::Bezig) => knop_uit(th).child(t("Stopt…", "Stopping…")).into_any_element(),
            Some(Stopt::Mislukt) => knop_uit(th).child(t("Mislukt", "Failed")).into_any_element(),
            _ => {
                let (poort, hard) = (poort.clone(), stopt == Some(Stopt::Weigert));
                let woord = if hard { t("Forceren", "Force stop") } else { t("Stoppen", "Stop") };
                gevaar_knop(th, id, woord)
                    .aria_label(format!("{woord} {nummer}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.stop_poort(&poort, hard, cx)))
                    .into_any_element()
            }
        };
        let lang = map.chars().count() > 15;
        div()
            .id(SharedString::from(format!("poort-{nummer}-{pid}")))
            .role(Role::ListItem)
            .aria_label(format!("{nummer}, {kort}, {map}"))
            .flex()
            .items_center()
            .gap(px(thema::GAP))
            .h(px(thema::H_RIJ))
            .px(px(thema::PAD))
            .child(div().flex_none().w(px(42.0)).font_weight(FontWeight::BOLD).child(nummer.to_string()))
            .child(
                div()
                    .id(SharedString::from(format!("poorttekst-{nummer}-{pid}")))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .child(div().min_w_0().truncate().child(kort))
                    .child(div().map(|d| if lang { d.min_w(px(B_WIE)) } else { d.flex_none() }).truncate().text_color(rgb(th.mute)).child(map))
                    .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
            )
            .child(
                self::knop(th, SharedString::from(format!("openen-{nummer}-{pid}")), t("Openen", "Open"))
                    .aria_label(format!("{} {nummer}", t("Openen", "Open")))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.background_executor().spawn(async move { crash::veilig(|| poorten::open(nummer)) }).detach();
                    })),
            )
            .child(knop)
            .into_any_element()
    }

    fn browser_rijen(&self, browser: &Browser, th: &Thema, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let dit = browser.clone();
        let wie = self.van_wie(&browser.sessie, cx).unwrap_or_else(|| t("zonder sessie", "no session").into());
        let rij = div()
            .id(SharedString::from(format!("browser-{}", browser.naam)))
            .role(Role::ListItem)
            .aria_label(format!("browser, {wie}"))
            .flex()
            .items_center()
            .gap(px(thema::GAP))
            .h(px(thema::H_RIJ))
            .px(px(thema::PAD))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .child(div().min_w_0().truncate().child(wie.clone())),
            )
            .child(
                gevaar_knop(th, SharedString::from(format!("sluit-{}", browser.naam)), t("Sluiten", "Close"))
                    .aria_label(format!("{} {wie}", t("Sluiten", "Close")))
                    .on_click(cx.listener(move |_, _, _, cx| sluit_browsers(vec![dit.clone()], cx))),
            )
            .into_any_element();
        let plaatje = self.poorten.plaatjes.get(&browser.naam).map(|beeld| {
            let maat = beeld.size(0);
            let (b, h) = (maat.width.0.max(1) as f32, maat.height.0.max(1) as f32);
            let schaal = ((B_PANEEL - 2.0 * thema::PAD - 2.0 * thema::LIJN) / b).min(H_PLAATJE / h);
            div()
                .mx(px(thema::PAD))
                .mt(px(2.0))
                .mb(px(6.0))
                .flex()
                .child(
                    div()
                        .border(px(thema::LIJN))
                        .border_color(rgb(th.line))
                        .child(img(beeld.clone()).w(px(b * schaal)).h(px(h * schaal))),
                )
                .into_any_element()
        });
        std::iter::once(rij).chain(plaatje).collect()
    }
}

fn artifact_rij(id: &str, artifact: &Artifact, wie: Option<String>, th: &Thema, cx: &mut Context<Jera>) -> AnyElement {
    let url = artifact.url.clone();
    let tip: Vec<SharedString> = vec![url.clone().into()];
    let naam = std::iter::once(artifact.titel.clone()).chain(wie.clone()).collect::<Vec<_>>().join(", ");
    div()
        .id(SharedString::from(format!("artifactrij-{id}-{url}")))
        .role(Role::ListItem)
        .aria_label(naam)
        .flex()
        .items_center()
        .gap(px(thema::GAP))
        .h(px(thema::H_RIJ))
        .px(px(thema::PAD))
        .child(
            div()
                .id(SharedString::from(format!("artifact-{id}-{url}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .child(artifact.titel.clone())
                .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
        )
        .children(wie.map(|wie| div().flex_none().max_w(px(B_WIE)).truncate().text_color(rgb(th.mute)).child(wie)))
        .child(
            knop(th, SharedString::from(format!("artifact-open-{id}-{url}")), t("Openen", "Open"))
                .aria_label(format!("{} {}", t("Openen", "Open"), artifact.titel))
                .on_click(cx.listener(move |_, _, _, cx| artifacts::open(&url, cx))),
        )
        .into_any_element()
}

fn sluit_browsers(browsers: Vec<Browser>, cx: &App) {
    cx.background_executor()
        .spawn(async move {
            crash::veilig(|| browsers.iter().for_each(poorten::sluit));
            wek();
        })
        .detach();
}

fn groepkop(kop: String, th: &Thema) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(thema::H_RIJ + 2.0))
        .mt(px(8.0))
        .pl(px(thema::PAD))
        .text_color(rgb(th.mute))
        .child(div().flex_1().min_w_0().truncate().child(kop))
}

fn gevaar_knop(th: &Thema, id: impl Into<ElementId>, woord: &'static str) -> Stateful<Div> {
    knop(th, id, woord).text_color(rgb(th.bad))
}
