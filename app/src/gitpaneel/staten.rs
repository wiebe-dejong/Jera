use super::*;
use crate::git::Tussen;

pub(super) struct Melding {
    pub(super) fout: Fout,
    opnieuw: Option<(Actie, String)>,
    open: bool,
}

impl Melding {
    pub(super) fn new(fout: Fout, opnieuw: Option<(Actie, String)>) -> Self {
        Melding { opnieuw: opnieuw.filter(|_| fout.opnieuw()), fout, open: false }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Welke {
    Actie,
    Ophalen,
    Lezen,
    Gh,
}

fn rij(th: &Thema) -> Div {
    div().flex().flex_none().items_center().gap(px(thema::GAP)).min_h(px(thema::H_RIJ + 8.0)).px(px(thema::PAD)).border_b(px(thema::LIJN)).border_color(rgb(th.line))
}

impl GitPaneel {
    fn melding(&mut self, welke: Welke) -> &mut Option<Melding> {
        match welke {
            Welke::Actie => &mut self.fout,
            Welke::Ophalen => &mut self.ophaal_fout,
            Welke::Lezen => &mut self.lees_fout,
            Welke::Gh => &mut self.gh_fout,
        }
    }

    pub(super) fn staat_rijen(&self, th: &Thema, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(repo) = self.repo() else { return Vec::new() };
        let mut rijen: Vec<AnyElement> = Vec::new();
        let vrij = self.bezig.is_none();
        let knop = |id: &'static str, woord: &'static str| if vrij { knop(th, id, woord) } else { crate::venster::knop_uit(th).id(id).child(woord) };
        let tekst = |s: String| div().flex_1().min_w_0().truncate().child(s);
        match (repo.tussen, &repo.los) {
            (Some(tussen), _) => {
                let woord = match tussen {
                    Tussen::Merge => taal::t("merge bezig", "merge in progress"),
                    Tussen::Rebase => taal::t("rebase bezig", "rebase in progress"),
                    Tussen::Anders => taal::t("cherry-pick of bisect bezig", "cherry-pick or bisect in progress"),
                };
                let vak = rij(th).child(tekst(woord.into()));
                let hier = repo.branches.iter().find(|b| b.hier).map(|b| b.naam.clone());
                rijen.push(match (tussen, hier) {
                    (Tussen::Merge, Some(naam)) => vak.child(knop("rond-af", "commit").on_click(cx.listener(move |p, _, window, cx| p.open_commit(naam.clone(), window, cx)))),
                    (Tussen::Rebase, _) => {
                        const VERDER: &str = "git rebase --continue";
                        let knop = knop("rebase-verder", taal::t("Kopieer", "Copy"));
                        rij(th)
                            .flex_col()
                            .items_start()
                            .gap(px(8.0))
                            .py(px(8.0))
                            .child(woord)
                            .child(div().w_full().min_w_0().truncate().text_color(rgb(th.mute)).child(VERDER))
                            .child(knop.on_click(cx.listener(|_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(VERDER.into())))))
                    }
                    _ => vak,
                }.into_any_element());
            }
            (None, Some(h)) => {
                let kort: String = h.chars().take(7).collect();
                let vak = rij(th).child(tekst(format!("{} {kort}", taal::t("los", "detached"))));
                let knop = knop("maak-branch", taal::t("Maak branch", "Create branch"));
                rijen.push(vak.child(knop.on_click(cx.listener(|p, _, window, cx| p.doe(Actie::MaakBranch, String::new(), window, cx)))).into_any_element());
            }
            _ => {}
        }
        for (i, (naam, n)) in repo.wees.iter().enumerate() {
            let naam = naam.clone();
            let vak = rij(th)
                .child(tekst(format!("{} {n} · {}", taal::t("geparkeerd", "parked"), kort(&naam))));
            let knop = knop("wees", taal::t("Zet terug", "Restore")).id(("wees", i));
            rijen.push(vak.child(knop.on_click(cx.listener(move |p, _, window, cx| p.doe(Actie::Terug, naam.clone(), window, cx)))).into_any_element());
        }
        if repo.remote.is_none() && !repo.branches.is_empty() {
            rijen.extend(self.op_github_rij(th, cx));
        }
        rijen
    }

    pub(super) fn melding_vak(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(bezig) = &self.bezig {
            let tekst = div().w_full().min_w_0().truncate().child(bezig.clone());
            return Some(rij(th).text_color(rgb(th.mute)).child(tekst).into_any_element());
        }
        let lezen = self.lees_fout.as_ref().filter(|_| self.ind.is_some());
        let (welke, melding) = match (&self.fout, lezen, &self.ophaal_fout) {
            (Some(m), ..) => (Welke::Actie, m),
            (_, Some(m), _) => (Welke::Lezen, m),
            (.., Some(m)) => (Welke::Ophalen, m),
            _ => return None,
        };
        Some(self.fout_vak(welke, melding, th, cx))
    }

    fn fout_vak(&self, welke: Welke, melding: &Melding, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let fout = &melding.fout;
        let commando = fout.commando();
        let kopie = commando.clone().unwrap_or_else(|| fout.melding.clone());
        let knop = |id: &'static str, woord: &'static str| knop(th, id, woord);
        let met_knoppen = melding.opnieuw.is_some() || !kopie.is_empty();
        let mut knoppen = div().flex().flex_wrap().gap(px(8.0));
        if let Some((actie, naam)) = melding.opnieuw.clone() {
            knoppen = knoppen.child(if self.kan(actie) {
                knop("opnieuw", taal::t("Opnieuw", "Retry")).on_click(cx.listener(move |p, _, window, cx| p.doe(actie, naam.clone(), window, cx)))
            } else {
                crate::venster::knop_uit(th).id("opnieuw").child(taal::t("Claude bezig", "Claude working"))
            });
        }
        if fout.soort == Soort::NietVertrouwd {
            knoppen = knoppen.child(knop("vertrouw", taal::t("Vertrouw", "Trust")).on_click(cx.listener(|p, _, _, cx| {
                p.vertrouwd = true;
                p.gelezen = None;
                p.ververs(cx);
            })));
        }
        if !fout.melding.is_empty() {
            let woord = if melding.open { taal::t("Verberg", "Hide") } else { taal::t("Melding", "Details") };
            knoppen = knoppen.child(knop("toon", woord).on_click(cx.listener(move |p, _, _, cx| {
                if let Some(m) = p.melding(welke) {
                    m.open = !m.open;
                }
                cx.notify();
            })));
        }
        if !kopie.is_empty() {
            knoppen = knoppen.child(
                knop("kopieer", taal::t("Kopieer", "Copy")).on_click(cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(kopie.clone())))),
            );
        }
        rij(th)
            .id("git-fout")
            .role(Role::Alert)
            .aria_label(fout.kort())
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .py(px(8.0))
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(thema::GAP))
                    .child(div().flex_1().min_w_0().whitespace_normal().line_clamp(3).child(fout.kort()))
                    .when(welke != Welke::Gh && self.map != Map::Fout, |d| {
                        d.child(kruis(th, "fout-weg").on_click(cx.listener(move |p, _, _, cx| {
                            *p.melding(welke) = None;
                            cx.notify();
                        })))
                    }),
            )
            .children(commando.map(|c| div().w_full().min_w_0().truncate().text_color(rgb(th.mute)).child(c)))
            .when(melding.open, |d| {
                d.child(
                    div()
                        .id("git-melding")
                        .w_full()
                        .max_h(px(180.0))
                        .whitespace_normal()
                        .overflow_y_scroll()
                        .text_size(px(thema::KLEIN))
                        .text_color(rgb(th.mute))
                        .children(fout.melding.lines().take(200).map(|r| div().w_full().min_h(px(thema::KLEIN * thema::REGEL)).child(r.chars().take(500).collect::<String>()))),
                )
            })
            .when(met_knoppen, |d| d.child(knoppen))
            .into_any_element()
    }

    fn op_github_rij(&self, th: &Thema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(melding) = &self.gh_fout {
            return Some(self.fout_vak(Welke::Gh, melding, th, cx));
        }
        let eigenaar = self.eigenaars.get(self.eigenaar).cloned()?;
        let vrij = self.bezig.is_none();
        let woord = taal::t("Op GitHub", "To GitHub");
        let knop = if vrij { knop(th, "op-github", woord) } else { crate::venster::knop_uit(th).id("op-github").child(woord) };
        Some(
            rij(th)
                .child(
                    div()
                        .id("eigenaar")
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .h(px(thema::H_KNOP))
                        .px(px(8.0))
                        .ml(px(-8.0))
                        .when(self.eigenaars.len() > 1 && vrij, |d| {
                            let naam = format!("{} {eigenaar}", taal::t("eigenaar", "owner"));
                            d.hover(|d| d.bg(rgb(th.sel))).bedien(Role::Button, naam, th).on_click(cx.listener(|p, _, _, cx| {
                                p.eigenaar = (p.eigenaar + 1) % p.eigenaars.len().max(1);
                                cx.notify();
                            }))
                        })
                        .child(div().flex_1().min_w_0().truncate().child(eigenaar.clone())),
                )
                .child(
                    knop.when(vrij, |d| d.on_click(cx.listener(|p, _, window, cx| p.doe(Actie::OpGithub, String::new(), window, cx)))),
                )
                .into_any_element(),
        )
    }

    pub(super) fn lees_eigenaars(&mut self, cx: &mut Context<Self>) {
        let nodig = self.repo().is_some_and(|r| r.remote.is_none());
        if !nodig || !self.zichtbaar || self.gh_leest || !self.eigenaars.is_empty() {
            return;
        }
        self.gh_leest = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let gelezen = cx.background_executor().spawn(async move { veilig(|| git::gh_klaar().map(|_| GitHub::eigenaars())) }).await;
            let _ = this.update(cx, |p, cx| {
                p.gh_leest = false;
                match gelezen {
                    Ok(eigenaars) => (p.eigenaars, p.gh_fout) = (eigenaars, None),
                    Err(fout) if p.gh_fout.as_ref().is_some_and(|m| m.fout.soort == fout.soort) => {}
                    Err(fout) => {
                        git::noteer("gh", &fout);
                        p.gh_fout = Some(Melding::new(fout, None));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn leeg_vak(&self, th: &Thema, cx: &mut Context<Self>) -> AnyElement {
        let vak = || div().flex().flex_col().items_start().w_full().flex_1().min_h_0().gap(px(thema::GAP)).p(px(thema::PAD));
        let regel = |s: &'static str| div().text_color(rgb(th.mute)).child(s);
        let vrij = self.bezig.is_none();
        let knop = |id: &'static str, woord: String| if vrij { knop(th, id, woord) } else { crate::venster::knop_uit(th).id(id).child(woord) };
        let vak = match (self.map, self.repo()) {
            (Map::Onbekend, _) => vak(),
            (Map::GeenGit, _) => vak().child(regel(taal::t("Git ontbreekt", "Git is missing"))).child(
                knop("installeer-git", taal::t("Installeer", "Install").into()).on_click(|_, _, _| {
                    if let Err(fout) = std::process::Command::new("/usr/bin/xcode-select").arg("--install").spawn() {
                        crate::logboek::noteer("git", &format!("installeren: {fout}"));
                    }
                }),
            ),
            (Map::Fout, _) => match &self.lees_fout {
                Some(melding) => return div().w_full().flex_1().min_h_0().child(self.fout_vak(Welke::Lezen, melding, th, cx)).into_any_element(),
                None => vak(),
            },
            (Map::GeenRepo, _) => vak().child(regel(taal::t("Geen git in deze map", "No git in this folder"))).when(self.root != crate::thuis(), |d| {
                d.child(knop("maak-repo", taal::t("Maak repo", "Create repo").into()).on_click(cx.listener(|p, _, window, cx| p.doe(Actie::Begin, String::new(), window, cx))))
            }),
            (Map::Repo, repo) => vak().child(regel(taal::t("Nog geen commits", "No commits yet"))).children(repo.and_then(|r| r.ongeboren.clone()).filter(|(_, n)| *n > 0).map(|(naam, n)| {
                knop("eerste-commit", format!("commit {n}")).on_click(cx.listener(move |p, _, window, cx| p.open_commit(naam.clone(), window, cx)))
            })),
        };
        vak.into_any_element()
    }
}

pub(super) fn kruis(th: &Thema, id: &'static str) -> Stateful<Div> {
    crate::toegankelijk::kruis(th, id).w(px(thema::ICOON))
}
