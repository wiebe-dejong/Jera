use super::indeling::{Indeling, Item, Staat, agent, straal, x};
use super::*;

#[derive(Clone, PartialEq)]
pub(super) enum Klik {
    Groep(String),
    Agents,
    Meer,
    UpdateAlles,
    Branch(String),
    Commit(String),
}

pub(super) struct Doel {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) rx: f32,
    pub(super) ry: f32,
    pub(super) punt: bool,
    pub(super) lijn: Option<usize>,
    pub(super) klik: Klik,
}

pub(super) fn volgorde(doelen: &[Doel]) -> Vec<usize> {
    let mut uit: Vec<usize> = (0..doelen.len()).collect();
    uit.sort_by(|&a, &b| {
        let (a, b) = (&doelen[a], &doelen[b]);
        (a.lijn, a.punt).cmp(&(b.lijn, b.punt)).then(if a.lijn.is_none() { a.x.total_cmp(&b.x) } else { a.y.total_cmp(&b.y) })
    });
    let mut gehad: Vec<&Klik> = Vec::new();
    uit.retain(|&i| {
        let nieuw = !gehad.contains(&&doelen[i].klik);
        gehad.extend(nieuw.then_some(&doelen[i].klik));
        nieuw
    });
    uit
}

pub(super) fn stap(doelen: &[Doel], volgorde: &[usize], nu: usize, toets: &str) -> Option<usize> {
    let laatste = volgorde.len().checked_sub(1)?;
    let lijn = |plek: usize| doelen[volgorde[plek]].lijn;
    let begin = |plek: usize| plek == 0 || lijn(plek).is_none() || lijn(plek - 1) != lijn(plek);
    Some(match toets {
        "up" => nu.saturating_sub(1),
        "down" => (nu + 1).min(laatste),
        "left" => (0..nu).rev().find(|&plek| begin(plek)).unwrap_or(0),
        "right" => (nu + 1..=laatste).find(|&plek| begin(plek)).unwrap_or(nu),
        "home" => 0,
        "end" => laatste,
        _ => return None,
    })
}

pub(super) enum Vorm {
    Lijn { punten: Vec<(f32, f32)>, dik: f32, kleur: Hsla, streep: Option<[f32; 2]> },
    Bol { x: f32, y: f32, r: f32, kleur: Hsla },
    Ring { x: f32, y: f32, r: f32, kleur: Hsla, vul: Hsla },
    Hol { x: f32, y: f32, z: f32, rand: f32, kleur: Hsla, vul: Hsla },
    Wolk { x: f32, y: f32, kleur: Hsla, vul: Hsla },
    Ruit { x: f32, y: f32, r: f32, kleur: Hsla },
    Knop { x: f32, y: f32, w: f32, h: f32, rand: Hsla, vul: Hsla },
    Tekst { x: f32, y: f32, tekst: String, grootte: f32, vet: bool, kleur: Hsla, rechts: bool },
}

#[derive(Default)]
pub(super) struct Tekening {
    pub(super) onder: Vec<Vorm>,
    pub(super) boven: Vec<Vorm>,
    pub(super) kop: Vec<Vorm>,
    pub(super) doelen: Vec<Doel>,
    pub(super) vanaf: f32,
    pub(super) schuif: f32,
    pub(super) lees_verder: bool,
}

pub(super) fn kleur(c: u32, a: f32) -> Hsla {
    let mut h: Hsla = rgb(c).into();
    h.a = a;
    h
}

pub(super) fn kort(n: &str) -> String {
    if n.chars().count() > 24 { n.chars().take(23).chain(['…']).collect() } else { n.to_string() }
}

pub(super) fn middernacht(ts: i64) -> i64 {
    let d = Local.timestamp_opt(ts, 0).single().map(|d| d.date_naive()).unwrap_or_default();
    Local.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap_or_default()).earliest().map_or(ts, |d| d.timestamp())
}

fn datum(ts: i64) -> String {
    let d = Local.timestamp_opt(ts, 0).single().unwrap_or_default();
    format!("{} {}, {:02}:{:02}", d.day(), taal::maand(d.month0() as usize), d.hour(), d.minute())
}

fn dag_naam(ts: i64, nu: i64) -> String {
    let (v, d) = (middernacht(nu), middernacht(ts));
    if d == v {
        return taal::t("vandaag", "today").into();
    }
    if d == middernacht(v - 3600) {
        return taal::t("gisteren", "yesterday").into();
    }
    let t = Local.timestamp_opt(ts, 0).single().unwrap_or_default();
    format!("{} {} {}", taal::weekdag(t.weekday().num_days_from_monday() as usize), t.day(), taal::maand(t.month0() as usize))
}

fn geleden(ts: i64, nu: i64) -> String {
    let s = nu - ts;
    for (n, naam) in [(2592000, taal::t("mnd", "mo")), (604800, "wk"), (86400, "d"), (3600, taal::t("u", "h"))] {
        if s >= n {
            return format!("{} {naam}", s / n);
        }
    }
    taal::t("nu", "now").into()
}

pub(super) fn leeg(b: &Branch) -> bool {
    !b.vast && b.basis.is_some() && b.uniek == 0 && !(b.hier || b.gewijzigd)
}

fn lk(th: &Thema, i: usize) -> u32 {
    th.lanes[i % 4]
}

#[allow(clippy::too_many_arguments)]
fn tekst(x: f32, y: f32, tekst: String, grootte: f32, vet: bool, kleur: Hsla, rechts: bool) -> Vorm {
    Vorm::Tekst { x, y, tekst, grootte, vet, kleur, rechts }
}

fn lijn(punten: Vec<(f32, f32)>, dik: f32, kleur: Hsla, streep: Option<[f32; 2]>) -> Vorm {
    Vorm::Lijn { punten, dik, kleur, streep }
}

fn doel(i: usize, y: f32, r: f32, klik: Klik) -> Doel {
    Doel { x: x(i), y, rx: r, ry: r, punt: true, lijn: Some(i), klik }
}

fn pijl(onder: &mut Vec<Vorm>, x_van: f32, x_naar: f32, yy: f32, k: u32) {
    let d = if x_van > x_naar { 1.0 } else { -1.0 };
    let mut punten = vec![(x_van, yy + BOCHT)];
    for s in 0..=12 {
        let t = s as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
        punten.push((x_naar + d * BOCHT - d * BOCHT * t.sin(), yy + BOCHT * t.cos()));
    }
    onder.push(lijn(punten, LIJN, kleur(k, 1.0), None));
}

pub(super) const BOCHT: f32 = 10.0;

pub(super) const RUIT: f32 = 4.0;

#[cfg(feature = "schermafdruk")]
pub fn svg(map: &std::path::Path, licht: bool, hh: f32) -> Option<String> {
    let th = if licht { &thema::LICHT } else { &thema::DONKER };
    let repo = git::Lezer::default().lees(map, git::DIEP).ok()??;
    let staat = Staat::default();
    let ind = Indeling::new(Arc::new(repo), &staat);
    let wd = ind.breed;
    let tek = teken(&ind, &staat, 0.0, wd, wd, hh, th);
    let k = |c: &Hsla| {
        let r = Rgba::from(*c);
        format!("rgba({},{},{},{:.3})", (r.r * 255.0).round(), (r.g * 255.0).round(), (r.b * 255.0).round(), r.a)
    };
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{wd}\" height=\"{hh}\" viewBox=\"0 0 {wd} {hh}\" font-family=\"JetBrains Mono, ui-monospace, Menlo, monospace\"><rect width=\"{wd}\" height=\"{hh}\" fill=\"#{:06x}\"/>",
        th.bg
    );
    for vorm in tek.onder.iter().chain(&tek.boven).chain(&tek.kop) {
        s += &match vorm {
            Vorm::Lijn { punten, dik, kleur, streep } => {
                let p: Vec<String> = punten.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect();
                let st = streep.map_or(String::new(), |[a, b]| format!(" stroke-dasharray=\"{a} {b}\""));
                format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{dik}\"{st}/>", p.join(" "), k(kleur))
            }
            Vorm::Bol { x, y, r, kleur } => format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{}\"/>", k(kleur)),
            Vorm::Ring { x, y, r, kleur, vul } => {
                format!("<circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{LIJN}\"/>", k(vul), k(kleur))
            }
            Vorm::Hol { x, y, z: r, rand, kleur, vul } => {
                format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{rand}\"/>", x - r, y - r, 2.0 * r, 2.0 * r, k(vul), k(kleur))
            }
            Vorm::Wolk { x, y, kleur, vul } => {
                let s = 0.95;
                let q = |a: f32, b: f32| format!("{:.2} {:.2}", x + a * s, y + 1.5 + b * s);
                format!(
                    "<path d=\"M{} A{r1} {r1} 0 0 1 {} A{r2} {r2} 0 0 1 {} A{r3} {r3} 0 0 1 {} Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{KOP_LIJN}\"/>",
                    q(-5.5, 4.5),
                    q(-6.1, -2.65),
                    q(2.7, -3.75),
                    q(5.0, 4.5),
                    k(vul),
                    k(kleur),
                    r1 = 3.6 * s,
                    r2 = 4.6 * s,
                    r3 = 3.9 * s
                )
            }
            Vorm::Ruit { x, y, r, kleur } => {
                format!("<polygon points=\"{x},{} {},{y} {x},{} {},{y}\" fill=\"{}\"/>", y - r, x + r, y + r, x - r, k(kleur))
            }
            Vorm::Knop { x, y, w, h, rand, vul } => {
                format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>", x + 0.5, y + 0.5, w - 1.0, h - 1.0, k(vul), k(rand))
            }
            Vorm::Tekst { x, y, tekst, grootte, vet, kleur, rechts } => {
                let t = tekst.replace('&', "&amp;").replace('<', "&lt;");
                format!(
                    "<text x=\"{x}\" y=\"{}\" font-size=\"{grootte}\" font-weight=\"{}\" fill=\"{}\" dominant-baseline=\"central\"{}>{t}</text>",
                    y + RN / 2.0,
                    if *vet { 600 } else { 400 },
                    k(kleur),
                    if *rechts { " text-anchor=\"end\"" } else { "" }
                )
            }
        };
    }
    s += "</svg>";
    Some(s)
}

fn baan(onder: &mut Vec<Vorm>, punten: Vec<(f32, f32)>, k: u32, soort: &str) {
    match soort {
        "origin" => onder.push(lijn(punten, LIJN, kleur(k, VAAG), Some([1.5, 4.0]))),
        "lokaal" => onder.push(lijn(punten, LIJN, kleur(k, 1.0), Some([4.0, 3.0]))),
        _ => onder.push(lijn(punten, LIJN, kleur(k, 1.0), None)),
    }
}

const VAAG: f32 = 0.45;

struct Naam {
    i: usize,
    xi: f32,
    tot: f32,
    oud: Option<String>,
    leeg: bool,
}

struct Beeld {
    schuif: f32,
    hh: f32,
    kop_vast: bool,
    kop_onder: f32,
}

pub(super) fn teken(ind: &Indeling, staat: &Staat, schuif: f32, wd: f32, rand: f32, hh: f32, th: &Thema) -> Tekening {
    let schuif = ind.begrens(schuif, hh);
    let kop_vast = ind.kop_h <= 0.6 * hh;
    let beeld = Beeld { schuif, hh, kop_vast, kop_onder: if kop_vast { ind.kop_h } else { ind.kop_h - schuif } };
    let vanaf = if schuif > 0.0 && kop_vast { ind.kop_h + 1.0 } else { 0.0 };
    let mut tek = Tekening { schuif, vanaf, lees_verder: ind.lees_verder(schuif, hh), ..Default::default() };
    let tijden = teken_tijd(&mut tek, ind, &beeld, wd, rand, th);
    let namen: Vec<Naam> = (0..ind.l.len()).map(|i| teken_branch(&mut tek, ind, &beeld, i, th)).collect();
    tek.boven.extend(tijden);
    tek.doelen.retain(|d| d.y >= vanaf);
    snij_strepen(&mut tek.onder, hh);
    teken_namen(&mut tek, ind, &beeld, namen, th);
    teken_knoppen(&mut tek, ind, staat, rand, th);
    tek
}

fn snij_strepen(vormen: &mut [Vorm], hh: f32) {
    for vorm in vormen {
        let Vorm::Lijn { punten, streep: Some([a, b]), .. } = vorm else { continue };
        if let [van, naar] = &mut punten[..] {
            if van.0 == naar.0 && van.1 > naar.1 {
                let stap = *a + *b;
                van.1 -= ((van.1 - hh) / stap).floor().max(0.0) * stap;
                naar.1 = naar.1.max(0.0).min(van.1);
            }
        }
    }
}

fn teken_tijd(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, wd: f32, rand: f32, th: &Thema) -> Vec<Vorm> {
    let (repo, hh, kop) = (&ind.repo, beeld.hh, beeld.kop_onder.max(0.0));
    let onder = &mut tek.onder;
    let mut tijden = Vec::new();
    let mut zet = |y: f32, woord: String, vet: bool, k: Hsla| {
        let w = woord.chars().count() as f32 * thema::KLEIN * TEKEN + 12.0;
        let bg = kleur(th.bg, 1.0);
        tijden.push(Vorm::Knop { x: rand - w, y: y + 2.0, w, h: RN - 4.0, rand: bg, vul: bg });
        tijden.push(tekst(rand - 8.0, y, woord, thema::KLEIN, vet, k, true));
    };
    tek.kop.push(lijn(vec![(0.0, beeld.kop_onder + 0.5), (wd, beeld.kop_onder + 0.5)], 1.0, kleur(th.line, 1.0), None));
    let mut vorige = kop;
    let boven = ind.ys.partition_point(|&y| y - beeld.schuif > kop);
    for q in (0..boven).rev() {
        if vorige >= hh {
            break;
        }
        let Some(dag) = ind.dag(q) else { continue };
        let y = ind.ys[q] - beeld.schuif;
        zet((vorige + 4.0).min(y - RN), dag_naam(dag, repo.nu), false, kleur(th.mute, 1.0));
        onder.push(lijn(vec![(0.0, y + 0.5), (wd, y + 0.5)], 1.0, kleur(th.line, 1.0), None));
        vorige = y;
    }
    let ophaal_y = ind.rij.get("fetch").map(|&q| ind.ys[q] - beeld.schuif).filter(|y| (-RN..hh).contains(y));
    if let (Some(f), Some(yf)) = (repo.opgehaald, ophaal_y) {
        let oud = repo.nu - f > 86400;
        let wanneer = if middernacht(f) == middernacht(repo.nu) {
            let d = Local.timestamp_opt(f, 0).single().unwrap_or_default();
            format!("{:02}:{:02}", d.hour(), d.minute())
        } else {
            datum(f)
        };
        let k = kleur(if oud { th.warn } else { th.line_strong }, 1.0);
        onder.push(lijn(vec![(0.0, yf + 0.5), (wd, yf + 0.5)], 1.0, k, Some([3.0, 4.0])));
        zet(yf + 3.0, format!("{} {wanneer}", taal::t("opgehaald", "fetched")), oud, if oud { k } else { kleur(th.mute, 1.0) });
    }
    tijden
}

struct Tak<'a> {
    i: usize,
    ind: &'a Indeling,
    beeld: &'a Beeld,
    th: &'a Thema,
    b: &'a Branch,
    xi: f32,
    yt: f32,
    k: u32,
    bg: Hsla,
}

fn teken_branch(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, i: usize, th: &Thema) -> Naam {
    let b = ind.branch(i);
    let yt = ind.ys[ind.rij[&b.h]] - beeld.schuif;
    let tak = Tak { i, ind, beeld, th, b, xi: x(i), yt, k: lk(th, i), bg: kleur(th.bg, 1.0) };
    let hoogste = match &b.origin {
        Some(o) if o.behind > 0 => tak.y(&o.h),
        _ => yt,
    };
    let (tot, oud) = if hoogste > beeld.hh - 6.0 {
        (tak.stomp(tek), Some(geleden(b.ts, ind.repo.nu)))
    } else {
        tak.lijnen(tek);
        tak.items(tek);
        (tak.kop(tek), None)
    };
    Naam { i, xi: tak.xi, tot, oud, leeg: leeg(b) }
}

impl Tak<'_> {
    fn y_rij(&self, q: usize) -> f32 {
        self.ind.ys[q] - self.beeld.schuif
    }

    fn y(&self, h: &str) -> f32 {
        self.y_rij(self.ind.rij[h])
    }

    fn vol(&self) -> Hsla {
        kleur(self.k, 1.0)
    }

    fn uit_basis(&self) -> bool {
        let b = self.b;
        b.basis.is_some() && b.eigen.first().is_some_and(|c| c.h == b.h && c.van == b.basis)
    }

    fn stomp(&self, tek: &mut Tekening) -> f32 {
        let (hh, xi, b) = (self.beeld.hh, self.xi, self.b);
        tek.onder.push(lijn(vec![(xi, hh), (xi, hh - 18.0)], LIJN, self.vol(), None));
        tek.boven.push(Vorm::Hol { x: xi, y: hh - 18.0, z: KOP * 0.9, rand: KOP_LIJN, kleur: self.vol(), vul: if b.hier { self.vol() } else { self.bg } });
        tek.doelen.push(doel(self.i, hh - 18.0, 9.0, Klik::Branch(b.naam.clone())));
        hh - 18.0 - KOP
    }

    fn lijnen(&self, tek: &mut Tekening) {
        let (ind, b, xi, yt, k) = (self.ind, self.b, self.xi, self.yt, self.k);
        let (onder, boven) = (&mut tek.onder, &mut tek.boven);
        let soort = if b.alleen_origin {
            "origin"
        } else if b.origin.is_none() {
            "lokaal"
        } else {
            "vol"
        };
        let door = ind.l[self.i].door;
        let bodem = (ind.bodem - self.beeld.schuif).max(self.beeld.hh);
        let voet = if door { bodem } else { b.mb.as_ref().map_or(bodem, |mb| self.y(&mb.h)) };
        let yp = match &b.origin {
            Some(o) if soort == "vol" && o.ahead > 0 && o.behind == 0 => self.y(&o.h),
            _ => yt,
        };
        let merge = b.merged_into.as_ref().filter(|m| ind.rij.contains_key(m.h.as_str()));
        if let Some(m) = merge {
            let tot = self.y(&m.h) + BOCHT;
            if tot < yt {
                onder.push(lijn(vec![(xi, yt), (xi, tot)], LIJN, self.vol(), None));
            }
        }
        if voet > yp {
            baan(onder, vec![(xi, voet), (xi, yp)], k, soort);
        }
        if yp > yt {
            baan(onder, vec![(xi, yp), (xi, yt)], k, "lokaal");
            boven.push(Vorm::Wolk { x: xi, y: yp, kleur: self.vol(), vul: self.bg });
        }
        if let Some(&j) = b.basis.as_deref().and_then(|n| ind.lane.get(n)) {
            let xj = x(j);
            if let Some(m) = merge.filter(|m| ind.branch(j).h == m.h) {
                pijl(onder, xi, xj, self.y(&m.h), k);
            }
            if self.uit_basis() {
                pijl(onder, xj, xi, yt, lk(self.th, j));
            }
            if let Some(mb) = b.mb.as_ref().filter(|_| !door) {
                let ym = self.y(&mb.h);
                let d = if xi > xj { 1.0 } else { -1.0 };
                baan(onder, vec![(xj, ym), (xi + d * LIJN / 2.0, ym)], k, soort);
            }
        }
        if let Some(o) = b.origin.as_ref().filter(|o| o.behind > 0) {
            let yo = self.y(&o.h);
            baan(onder, vec![(xi, yt), (xi, yo)], k, "origin");
            boven.push(Vorm::Wolk { x: xi, y: yo, kleur: self.vol(), vul: self.bg });
        }
    }

    fn items(&self, tek: &mut Tekening) {
        let (ind, v, schuif, hh) = (self.ind, &self.ind.l[self.i], self.beeld.schuif, self.beeld.hh);
        let te_zien = -10.0..=hh + 10.0;
        let rijen = ind.in_beeld(schuif - 10.0, schuif + hh + 10.0);
        let vast = v.vast.partition_point(|(q, _)| *q < rijen.start)..v.vast.partition_point(|(q, _)| *q < rijen.end);
        for (q, item) in &v.vast[vast] {
            if te_zien.contains(&self.y_rij(*q)) {
                self.item(tek, item, self.y_rij(*q));
            }
        }
        for (&q, items) in v.vakken.range(rijen) {
            let onderkant = self.y_rij(q) - ind.straal_op_rij(v, q);
            let bovenkant = self.y_rij((q + 1).min(ind.ys.len() - 1)) + ind.straal_op_rij(v, q + 1);
            let dik = items.iter().map(|o| 2.0 * straal(o)).sum::<f32>();
            let tussen = (onderkant - bovenkant - dik) / (items.len() + 1) as f32;
            let mut yy = onderkant;
            for o in items {
                let r = straal(o);
                yy -= tussen + r;
                if te_zien.contains(&yy) {
                    self.item(tek, o, yy);
                }
                yy -= r;
            }
        }
    }

    fn item(&self, tek: &mut Tekening, item: &Item, yy: f32) {
        let (b, xi) = (self.b, self.xi);
        let achter = b.origin.as_ref().is_some_and(|o| o.behind > 0) && yy < self.yt - 0.5;
        let alfa = |vaag: bool| if b.alleen_origin || vaag || achter { VAAG } else { 1.0 };
        let bolletje = |vaag: bool| Vorm::Bol { x: xi, y: yy, r: PUNT, kleur: kleur(self.k, alfa(vaag)) };
        match item {
            Item::Groep { n, key, vaag } => {
                tek.boven.push(bolletje(*vaag));
                tek.boven.push(tekst(xi + PUNT + 6.0, yy - 9.0, n.to_string(), thema::KLEIN, true, self.vol(), false));
                tek.doelen.push(doel(self.i, yy, 11.0, Klik::Groep(key.clone())));
            }
            Item::Los { vaag, key, bron, .. } => {
                match *bron {
                    Some(bron) => {
                        pijl(&mut tek.onder, x(bron), xi, yy, lk(self.th, bron));
                        tek.boven.push(Vorm::Ruit { x: xi, y: yy, r: RUIT, kleur: kleur(lk(self.th, bron), alfa(*vaag)) });
                    }
                    None => tek.boven.push(bolletje(*vaag)),
                }
                if let Some(key) = key {
                    tek.doelen.push(doel(self.i, yy, 6.0, Klik::Groep(key.clone())));
                }
            }
        }
    }

    fn kop(&self, tek: &mut Tekening) -> f32 {
        let (ind, b, xi, yt) = (self.ind, self.b, self.xi, self.yt);
        let (onder, boven, doelen) = (&mut tek.onder, &mut tek.boven, &mut tek.doelen);
        let ka = if b.alleen_origin { VAAG } else { 1.0 };
        boven.push(Vorm::Hol { x: xi, y: yt, z: KOP * 0.9, rand: KOP_LIJN, kleur: kleur(self.k, ka), vul: if b.hier { self.vol() } else { self.bg } });
        doelen.push(doel(self.i, yt, 9.0, Klik::Branch(b.naam.clone())));
        let erin = (0..ind.l.len()).map(|o| ind.branch(o)).position(|o| o.basis.as_ref() == Some(&b.naam) && o.merged_into.as_ref().is_some_and(|m| m.h == b.h));
        let basis = b.basis.as_deref().filter(|_| self.uit_basis()).and_then(|n| ind.lane.get(n)).copied();
        if let Some(bron) = erin.or(basis) {
            boven.push(Vorm::Ruit { x: xi, y: yt, r: RUIT, kleur: kleur(lk(self.th, bron), 1.0) });
        }
        let open = b.wijzigingen + b.geparkeerd;
        if open == 0 {
            return yt - KOP - 1.0;
        }
        let yw = yt - RHMIN;
        onder.push(lijn(vec![(xi, yt - KOP), (xi, yw)], LIJN, self.vol(), Some([1.5, 3.0])));
        boven.push(Vorm::Ring { x: xi, y: yw, r: PUNT + 0.5, kleur: self.vol(), vul: self.bg });
        boven.push(tekst(xi + PUNT + 6.0, yw - 9.0, open.to_string(), thema::KLEIN, true, self.vol(), false));
        let klik = if b.wijzigingen > 0 { Klik::Commit(b.naam.clone()) } else { Klik::Branch(b.naam.clone()) };
        doelen.push(doel(self.i, yw, 9.0, klik));
        yw - PUNT - 2.0
    }
}

fn teken_namen(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, namen: Vec<Naam>, th: &Thema) {
    for Naam { i, xi, tot, oud, leeg } in namen {
        let rn = 8.0 + i as f32 * RN - if beeld.kop_vast { 0.0 } else { beeld.schuif };
        let k = lk(th, i);
        let dun = kleur(k, if leeg { 0.2 } else { 0.4 });
        let in_kop = if tek.vanaf > 0.0 { beeld.kop_onder } else { tot.min(beeld.kop_onder) }.min(beeld.hh);
        if in_kop > (rn + 4.0).max(0.0) {
            tek.kop.push(lijn(vec![(xi, (rn + 4.0).max(0.0)), (xi, in_kop)], LIJN, dun, None));
        }
        if tot > beeld.kop_onder.max(0.0) {
            tek.onder.push(lijn(vec![(xi, beeld.kop_onder.max(0.0)), (xi, tot)], LIJN, dun, None));
        }
        if !(-RN..beeld.hh).contains(&rn) {
            continue;
        }
        let volledig = &ind.branch(i).naam;
        let naam = kort(volledig);
        let breed = naam.chars().count() as f32 * 12.0 * TEKEN;
        tek.kop.push(tekst(xi + 7.0, rn, naam, 12.0, true, kleur(k, if leeg { 0.45 } else { 1.0 }), false));
        tek.doelen.push(Doel { x: xi + 7.0 + breed / 2.0, y: rn + RN / 2.0, rx: breed / 2.0 + 4.0, ry: RN / 2.0, punt: false, lijn: Some(i), klik: Klik::Branch(volledig.clone()) });
        if let Some(oud) = oud {
            tek.kop.push(tekst(xi + 7.0 + breed + 7.0, rn + 1.0, oud, thema::KLEIN, false, kleur(th.mute, 1.0), false));
        }
    }
}

pub(super) fn knoppen(repo: &Repo, staat: &Staat, verborgen: usize) -> Vec<(String, Klik)> {
    let mut v = Vec::new();
    let pijl = |open: bool| if open { "▾" } else { "▸" };
    let n_agent = repo.branches.iter().filter(|b| agent(b)).count();
    if n_agent > 0 {
        v.push((format!("{n_agent} agents {}", pijl(staat.agents)), Klik::Agents));
    }
    if verborgen > 0 {
        v.push((format!("{verborgen} {} {}", taal::t("meer", "more"), pijl(staat.alles)), Klik::Meer));
    }
    if repo.branches.iter().any(Branch::bij_te_werken) {
        v.push((taal::t("update alles", "update all").to_string(), Klik::UpdateAlles));
    }
    v
}

pub(super) fn knop_breedte(label: &str) -> f32 {
    label.chars().count() as f32 * thema::KLEIN * TEKEN + 16.0
}

fn teken_knoppen(tek: &mut Tekening, ind: &Indeling, staat: &Staat, rand: f32, th: &Thema) {
    let mut rechts = rand;
    for (label, klik) in knoppen(&ind.repo, staat, ind.verborgen) {
        let w = knop_breedte(&label);
        let (cx_, cy) = (rechts - 8.0 - w / 2.0, 6.0 + 10.0);
        tek.kop.push(Vorm::Knop { x: cx_ - w / 2.0, y: cy - 10.0, w, h: thema::H_KNOP, rand: kleur(th.line_strong, 1.0), vul: kleur(th.bg, 1.0) });
        tek.kop.push(tekst(cx_ - w / 2.0 + 8.0, cy - 9.0, label, thema::KLEIN, false, kleur(th.ink, 1.0), false));
        tek.doelen.push(Doel { x: cx_, y: cy, rx: w / 2.0, ry: 10.0, punt: false, lijn: None, klik });
        rechts = cx_ - w / 2.0;
    }
}

pub(super) fn verf(tek: &Tekening, bounds: Bounds<Pixels>, th: &Thema, window: &mut Window, cx: &mut App) {
    window.paint_quad(fill(bounds, rgb(th.bg)));
    let graaf = Bounds::from_corners(point(bounds.left(), bounds.top() + px(tek.vanaf)), bounds.bottom_right());
    window.with_content_mask(Some(ContentMask { bounds: graaf }), |window| {
        verf_vormen(tek.onder.iter().chain(&tek.boven), bounds.origin, window, cx);
    });
    verf_vormen(tek.kop.iter(), bounds.origin, window, cx);
}

fn verf_vormen<'a>(vormen: impl Iterator<Item = &'a Vorm>, o: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let p = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    for vorm in vormen {
        match vorm {
            Vorm::Lijn { punten, dik, kleur, streep } => {
                let mut pad = PathBuilder::stroke(px(*dik));
                if let Some([a, b]) = streep {
                    pad = pad.dash_array(&[px(*a), px(*b)]);
                }
                pad.move_to(p(punten[0].0, punten[0].1));
                for &(x, y) in &punten[1..] {
                    pad.line_to(p(x, y));
                }
                if let Ok(pad) = pad.build() {
                    window.paint_path(pad, *kleur);
                }
            }
            Vorm::Bol { x, y, r, kleur } => {
                window.paint_quad(fill(Bounds::new(p(x - r, y - r), size(px(2.0 * r), px(2.0 * r))), *kleur).corner_radii(px(*r)));
            }
            Vorm::Ring { x, y, r, kleur, vul } => {
                let zz = r + LIJN / 2.0;
                window.paint_quad(quad(Bounds::new(p(x - zz, y - zz), size(px(2.0 * zz), px(2.0 * zz))), px(zz), *vul, px(LIJN), *kleur, BorderStyle::default()));
            }
            Vorm::Hol { x, y, z: r, rand, kleur, vul } => {
                let zz = r + rand / 2.0;
                if zz > 0.0 {
                    let b = Bounds::new(p(x - zz, y - zz), size(px(2.0 * zz), px(2.0 * zz)));
                    window.paint_quad(quad(b, px(0.0), *vul, px(*rand), *kleur, BorderStyle::default()));
                }
            }
            Vorm::Ruit { x, y, r, kleur } => {
                let mut pad = PathBuilder::fill();
                pad.move_to(p(*x, y - r));
                pad.line_to(p(x + r, *y));
                pad.line_to(p(*x, y + r));
                pad.line_to(p(x - r, *y));
                pad.close();
                if let Ok(pad) = pad.build() {
                    window.paint_path(pad, *kleur);
                }
            }
            Vorm::Knop { x, y, w, h, rand, vul } => {
                window.paint_quad(quad(Bounds::new(p(*x, *y), size(px(*w), px(*h))), px(0.0), *vul, px(1.0), *rand, BorderStyle::default()));
            }
            Vorm::Wolk { x, y, kleur, vul } => {
                let s = 0.95;
                let q = |a: f32, b: f32| p(x + a * s, y + 1.5 + b * s);
                for (mut pad, k) in [(PathBuilder::fill(), *vul), (PathBuilder::stroke(px(KOP_LIJN)), *kleur)] {
                    pad.move_to(q(-5.5, 4.5));
                    pad.arc_to(point(px(3.6 * s), px(3.6 * s)), px(0.0), false, true, q(-6.1, -2.65));
                    pad.arc_to(point(px(4.6 * s), px(4.6 * s)), px(0.0), false, true, q(2.7, -3.75));
                    pad.arc_to(point(px(3.9 * s), px(3.9 * s)), px(0.0), false, true, q(5.0, 4.5));
                    pad.close();
                    if let Ok(pad) = pad.build() {
                        window.paint_path(pad, k);
                    }
                }
            }
            Vorm::Tekst { x, y, tekst, grootte, vet, kleur, rechts } => {
                schrijf(tekst, *grootte, *vet, *kleur, p(*x, *y), *rechts, window, cx);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn schrijf(s: &str, grootte: f32, vet: bool, kleur: Hsla, plek: Point<Pixels>, rechts: bool, window: &mut Window, cx: &mut App) {
    let run = TextRun {
        len: s.len(),
        font: Font { weight: if vet { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }, ..font(thema::LETTER) },
        color: kleur,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let regel = window.text_system().shape_line(s.to_string().into(), px(grootte), &[run], None);
    let plek = if rechts { point(plek.x - regel.width, plek.y) } else { plek };
    let _ = regel.paint(plek, px(RN), TextAlign::Left, None, window, cx);
}

