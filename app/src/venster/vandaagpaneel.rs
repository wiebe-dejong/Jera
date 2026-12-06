//! Het paneel vandaag in de kolom rechts: de agenda, wat waarschijnlijk al gedaan is en de
//! to-do's per project. De gegevens komen van `vandaag.rs`.

use super::*;
use crate::vandaag::{self, Dag, Fout, Project, Taak, Twijfel};

/// Zo vaak haalt Jera de dag op zolang het paneel open is.
const ELKE: Duration = Duration::from_secs(60);
/// Dicht is dat na zoveel keer `ELKE`, voor het aantal op de knop.
const DICHT_RONDES: u64 = 5;
/// Zo lang staat de regel met "ongedaan maken" er.
const MELDING: Duration = Duration::from_secs(6);
/// De breedte van een tijd in de agenda, zoals 11:00–12:00.
const B_TIJD: f32 = 84.0;

#[derive(Default)]
pub(super) struct Vandaag {
    /// Leeg zolang de server niet bereikbaar was, of als deze login er niet bij mag: dan is er geen knop.
    dag: Option<Dag>,
    open: bool,
    /// De laatste keer ophalen mislukte; `dag` is van daarvoor.
    lijn_weg: bool,
    /// De to-do's die ik net aftikte en die nog in `dag` staan.
    weg: Vec<String>,
    /// Zoveel tikken zijn onderweg. Wat intussen binnenkomt is van voor die tik en telt niet.
    onderweg: usize,
    /// De nieuwste keer ophalen; een ouder antwoord telt niet.
    ronde: usize,
    /// De fase en het project waarvan alle to-do's in beeld zijn.
    alles: HashSet<(String, String)>,
    /// De regel onderaan, met het token om de tik ongedaan te maken.
    melding: Option<(String, Option<String>)>,
    melding_nr: usize,
}

impl Vandaag {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            for ronde in 0u64.. {
                let gedaan = this.update(cx, |this, cx| {
                    if this.open || ronde % DICHT_RONDES == 0 {
                        this.haal(cx);
                    }
                });
                if gedaan.is_err() {
                    break;
                }
                cx.background_executor().timer(ELKE).await;
            }
        })
        .detach();
        Self::default()
    }

    pub(super) fn open(&self) -> bool {
        self.open && self.dag.is_some()
    }

    /// Hoeveel to-do's waarschijnlijk gedaan zijn. Zonder dag is er geen knop.
    pub(super) fn twijfels(&self) -> Option<usize> {
        self.dag.as_ref().map(|dag| self.twijfel(dag).count())
    }

    fn twijfel<'a>(&'a self, dag: &'a Dag) -> impl Iterator<Item = &'a Twijfel> {
        dag.twijfel.iter().filter(|twijfel| !self.weg.contains(&twijfel.id))
    }

    pub(super) fn wissel(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        self.alles.clear();
        if self.open {
            self.haal(cx);
        }
        cx.notify();
    }

    fn haal(&mut self, cx: &mut Context<Self>) {
        let Some(server) = vandaag::server() else { return };
        self.ronde += 1;
        let ronde = self.ronde;
        let antwoord = cx.background_executor().spawn(async move { vandaag::haal(&server) });
        cx.spawn(async move |this, cx| {
            let antwoord = antwoord.await;
            let _ = this.update(cx, |this, cx| {
                if this.ronde != ronde || this.onderweg > 0 {
                    return;
                }
                this.lijn_weg = antwoord.is_err();
                match antwoord {
                    Ok(dag) => {
                        this.dag = Some(dag);
                        this.weg.clear();
                    }
                    Err(Fout::GeenToegang) => this.dag = None,
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Een tik: de to-do is meteen uit beeld en komt terug als het niet lukt.
    fn tik(&mut self, actie: &'static str, id: String, bestand: String, melding: String, cx: &mut Context<Self>) {
        let Some(server) = vandaag::server() else { return };
        self.weg.push(id.clone());
        self.onderweg += 1;
        let antwoord = cx.background_executor().spawn({
            let id = id.clone();
            async move { vandaag::doe(&server, actie, &id, &bestand) }
        });
        cx.spawn(async move |this, cx| {
            let antwoord = antwoord.await;
            let _ = this.update(cx, |this, cx| {
                this.onderweg -= 1;
                match antwoord {
                    Ok(token) => this.meld(melding, Some(token), cx),
                    Err(fout) => {
                        this.weg.retain(|w| *w != id);
                        this.meld(mislukt(fout).into(), None, cx);
                    }
                }
                this.haal(cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn maak_ongedaan(&mut self, token: String, cx: &mut Context<Self>) {
        let Some(server) = vandaag::server() else { return };
        self.melding = None;
        self.onderweg += 1;
        let antwoord = cx.background_executor().spawn(async move { vandaag::terug(&server, &token) });
        cx.spawn(async move |this, cx| {
            let antwoord = antwoord.await;
            let _ = this.update(cx, |this, cx| {
                this.onderweg -= 1;
                if let Err(fout) = antwoord {
                    this.meld(mislukt(fout).into(), None, cx);
                }
                this.haal(cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Zet de regel onderaan, voor even.
    fn meld(&mut self, tekst: String, token: Option<String>, cx: &mut Context<Self>) {
        self.melding = Some((tekst, token));
        self.melding_nr += 1;
        let nr = self.melding_nr;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MELDING).await;
            let _ = this.update(cx, |this, cx| {
                if this.melding_nr == nr {
                    this.melding = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Waarschijnlijk gedaan: de to-do, het bewijs in `mute`, Nee en Ja.
    fn twijfel_rij(&self, twijfel: &Twijfel, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let knop = |actie: &'static str, woord: &'static str, melding: String| {
            let (id, bestand) = (twijfel.id.clone(), twijfel.bestand.clone());
            knop_vak(th)
                .id(SharedString::from(format!("{actie}-{id}")))
                // Op één lijn met de eerste regel tekst.
                .mt(px(-2.0))
                .child(woord)
                .on_click(cx.listener(move |this, _, _, cx| this.tik(actie, id.clone(), bestand.clone(), melding.clone(), cx)))
        };
        div()
            .flex()
            .items_start()
            .gap(px(t::GAP))
            .px(px(t::PAD))
            .py(px(5.0))
            .child(tekst(&twijfel.wat).child(div().text_color(rgb(th.mute)).child(twijfel.bewijs.clone())))
            .child(knop("niet-gedaan", t("Nee", "No"), format!("{}: {}", t("Nog open", "Still open"), twijfel.wat)))
            .child(knop("klaar", t("Ja", "Yes"), klaar(&twijfel.wat)))
            .into_any_element()
    }

    /// Een project: de naam met het moment ernaast, zijn to-do's, en de rest achter "nog N".
    fn project_rijen(&self, fase: &str, project: &Project, max: usize, th: &Thema, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sleutel = (fase.to_string(), project.naam.clone());
        let max = if self.alles.contains(&sleutel) { usize::MAX } else { max };
        let (taken, rest) = project.in_beeld(&self.weg, max);
        if taken.is_empty() {
            return Vec::new();
        }
        let kop = (!project.naam.is_empty()).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .h(px(t::H_RIJ))
                .px(px(t::PAD))
                .child(div().flex_none().font_weight(FontWeight::BOLD).child(project.naam.clone()))
                .children(project.moment.clone().map(|moment| div().flex_1().min_w_0().truncate().text_color(rgb(th.mute)).child(moment)))
                .into_any_element()
        });
        let meer = (rest > 0).then(|| {
            div()
                .id(SharedString::from(format!("nog-{fase}-{}", project.naam)))
                .flex()
                .items_center()
                .h(px(t::H_RIJ))
                .pl(px(t::PAD + t::ICOON + t::GAP))
                .text_color(rgb(th.mute))
                .hover(|d| d.text_color(rgb(th.ink)))
                .child(match crate::taal::engels() {
                    true => format!("{rest} more"),
                    false => format!("nog {rest}"),
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.alles.insert(sleutel.clone());
                    cx.notify();
                }))
                .into_any_element()
        });
        kop.into_iter().chain(taken.into_iter().map(|taak| self.taak_rij(taak, th, cx))).chain(meer).collect()
    }

    /// Een to-do: het ronde vinkje, de tekst, en eronder voor wanneer; te laat in `bad`.
    fn taak_rij(&self, taak: &Taak, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let (id, bestand, melding) = (taak.id.clone(), taak.bestand.clone(), klaar(&taak.wat));
        let voor = taak.voor_tekst.as_ref().map(|voor| match taak.te_laat {
            true => div().text_color(rgb(th.bad)).child(format!("{voor} · {}", t("te laat", "late"))),
            false => div().text_color(rgb(th.mute)).child(voor.clone()),
        });
        // Het vak om het vinkje is ruimer dan het rondje, zodat het makkelijk te raken is.
        let vink = div()
            .id(SharedString::from(format!("vink-{id}")))
            .group("vink")
            .flex_none()
            .pl(px(t::PAD))
            .pr(px(t::GAP))
            .py(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(t::ICOON))
                    .rounded_full()
                    .border(px(t::LIJN))
                    .border_color(rgb(th.mute))
                    .group_hover("vink", |d| d.bg(rgb(th.sel)).border_color(rgb(th.ink))),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.tik("klaar", id.clone(), bestand.clone(), melding.clone(), cx)));
        div().flex().items_start().pr(px(t::PAD)).child(vink).child(tekst(&taak.wat).py(px(5.0)).children(voor)).into_any_element()
    }
}

impl Render for Vandaag {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        let Some(dag) = &self.dag else { return div() };
        let regel = |woorden: &'static str| div().px(px(t::PAD)).py(px(5.0)).text_color(rgb(th.mute)).child(woorden).into_any_element();

        let mut rijen: Vec<AnyElement> = Vec::new();
        if self.lijn_weg {
            rijen.push(regel(t("Geen verbinding. Staat de laptop aan?", "No connection. Is the laptop on?")));
        }
        rijen.push(groepkop(dag.dag_naam.clone(), th).into_any_element());
        if dag.agenda.is_empty() {
            rijen.push(regel(t("Niets in de agenda.", "Nothing scheduled.")));
        }
        rijen.extend(dag.agenda.iter().map(|afspraak| {
            let soort = if afspraak.soort == "Blok" { t("blok", "block") } else { t("afspraak", "meeting") };
            div()
                .flex()
                .items_start()
                .gap(px(t::GAP))
                .px(px(t::PAD))
                .py(px(5.0))
                .child(div().flex_none().w(px(B_TIJD)).text_color(rgb(th.mute)).child(afspraak.tijd.clone()))
                .child(tekst(&afspraak.wat))
                .child(div().flex_none().text_color(rgb(th.mute)).child(soort))
                .into_any_element()
        }));

        if self.twijfel(dag).next().is_some() {
            rijen.push(groepkop(t("Waarschijnlijk gedaan", "Probably done").into(), th).into_any_element());
            rijen.extend(self.twijfel(dag).map(|twijfel| self.twijfel_rij(twijfel, th, cx)));
        }

        let mut leeg = true;
        for fase in &dag.fasen {
            let projecten: Vec<AnyElement> =
                fase.projecten.iter().flat_map(|project| self.project_rijen(&fase.naam, project, dag.per_project, th, cx)).collect();
            if projecten.is_empty() {
                continue;
            }
            leeg = false;
            rijen.push(
                div()
                    .mt(px(8.0))
                    .pt(px(6.0))
                    .px(px(t::PAD))
                    .border_t(px(t::LIJN))
                    .border_color(rgb(th.line))
                    .text_size(px(t::KLEIN))
                    .text_color(rgb(th.mute))
                    .child(fase.naam.clone())
                    .into_any_element(),
            );
            rijen.extend(projecten);
        }
        if leeg {
            rijen.push(regel(t("Geen open to-do's.", "No open to-dos.")));
        }

        let melding = self.melding.clone().map(|(woorden, token)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t::GAP))
                .h(px(t::H_SCHAKELAAR))
                .px(px(t::PAD))
                .border_t(px(t::LIJN))
                .border_color(rgb(th.line))
                .child(div().flex_1().min_w_0().truncate().child(woorden))
                .children(token.map(|token| {
                    knop_vak(th)
                        .id("ongedaan")
                        .child(t("ongedaan maken", "undo"))
                        .on_click(cx.listener(move |this, _, _, cx| this.maak_ongedaan(token.clone(), cx)))
                }))
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(div().id("vandaagpaneel").flex_1().min_h_0().overflow_y_scroll().child(div().pb(px(8.0)).children(rijen)))
            .children(melding)
    }
}

/// Tekst die doorloopt op de volgende regel.
fn tekst(woorden: &str) -> Div {
    div().flex_1().min_w_0().whitespace_normal().child(woorden.to_string())
}

fn klaar(wat: &str) -> String {
    format!("{}: {wat}", t("Klaar", "Done"))
}

fn mislukt(fout: Fout) -> &'static str {
    match fout {
        Fout::Veranderd => t("Die to-do is intussen veranderd.", "That to-do has changed."),
        _ => t("Niet gelukt. Probeer opnieuw.", "That failed. Try again."),
    }
}
