//! De graaf als vormen, en hoe die op het scherm komen. Alleen wat in beeld is wordt een vorm.

use super::indeling::{Indeling, Item, Staat, agent, straal, x};
use super::*;

#[derive(Clone, PartialEq)]
pub(super) enum Klik {
    Groep(String),
    Agents,
    /// De branches die niet bij de laatste horen.
    Meer,
    UpdateAlles,
    /// Het menu van een branch.
    Branch(String),
    /// De commit view van een branch.
    Commit(String),
}

/// Een punt of knop waar een klik iets doet.
pub(super) struct Doel {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) rx: f32,
    pub(super) ry: f32,
    /// Een punt op een lijn. Een knop telt alleen als de muis erin staat.
    pub(super) punt: bool,
    /// De lijn waar het bij hoort; een knop rechtsboven heeft er geen.
    pub(super) lijn: Option<usize>,
    pub(super) klik: Klik,
}

/// De doelen in de volgorde van de pijlen: de knoppen rechtsboven, dan per branch zijn naam en wat er van boven naar
/// beneden op zijn lijn staat. Wat twee keer hetzelfde doet staat er één keer in.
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

/// Waar een pijl vanaf plek `nu` in die volgorde heen gaat: omhoog en omlaag een plek, opzij naar de volgende branch.
pub(super) fn stap(doelen: &[Doel], volgorde: &[usize], nu: usize, toets: &str) -> Option<usize> {
    let laatste = volgorde.len().checked_sub(1)?;
    let lijn = |plek: usize| doelen[volgorde[plek]].lijn;
    // de knoppen staan naast elkaar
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
    /// De kop met de namen en de knoppen: die blijft staan als de graaf eronder scrollt.
    pub(super) kop: Vec<Vorm>,
    pub(super) doelen: Vec<Doel>,
    /// Waar de graaf afgekapt wordt: onder de kop zodra er gescrold is.
    pub(super) vanaf: f32,
    /// `Staat::schuif`, begrensd op de onderkant.
    pub(super) schuif: f32,
    /// De onderkant van wat gelezen is komt in beeld, en er zijn nog oudere commits.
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

/// Een branch zonder eigen werk: zijn naam en eindpunt zijn vaag.
pub(super) fn leeg(b: &Branch) -> bool {
    !b.vast && b.basis.is_some() && b.uniek == 0 && !(b.hier || b.gewijzigd)
}

/// De kleur van lijn `i`.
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

/// Een merge: haaks van de branch af en met een bocht de lijn in waar hij in ging, precies op de merge.
fn pijl(onder: &mut Vec<Vorm>, x_van: f32, x_naar: f32, yy: f32, k: u32) {
    let d = if x_van > x_naar { 1.0 } else { -1.0 };
    let mut punten = vec![(x_van, yy + BOCHT)];
    for s in 0..=12 {
        let t = s as f32 / 12.0 * std::f32::consts::FRAC_PI_2;
        punten.push((x_naar + d * BOCHT - d * BOCHT * t.sin(), yy + BOCHT * t.cos()));
    }
    onder.push(lijn(punten, LIJN, kleur(k, 1.0), None));
}

/// De straal van de bocht waarmee een merge de andere lijn in gaat.
pub(super) const BOCHT: f32 = 10.0;

/// De ruit op een merge, in de kleur van de branch die binnenkomt: de halve hoogte, op de lijn
/// en in het vierkant als de merge het eindpunt is.
pub(super) const RUIT: f32 = 4.0;

/// Het paneel als SVG, zonder venster: dezelfde vormen als `verf` tekent.
#[cfg(feature = "schermafdruk")]
pub fn svg(map: &std::path::Path, licht: bool, hh: f32) -> Option<String> {
    let th = if licht { &t::LICHT } else { &t::DONKER };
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

/// De lijn zegt waar een stuk staat: vol = ook op GitHub, gestreept = alleen hier, vaag gestippeld = alleen op GitHub.
fn baan(onder: &mut Vec<Vorm>, punten: Vec<(f32, f32)>, k: u32, soort: &str) {
    match soort {
        "origin" => onder.push(lijn(punten, LIJN, kleur(k, VAAG), Some([1.5, 4.0]))),
        "lokaal" => onder.push(lijn(punten, LIJN, kleur(k, 1.0), Some([4.0, 3.0]))),
        _ => onder.push(lijn(punten, LIJN, kleur(k, 1.0), None)),
    }
}

/// Wat alleen op GitHub staat en nog niet hier.
const VAAG: f32 = 0.45;

/// Waar de naam van lijn `i` komt: de lijn loopt er dun naartoe tot `tot`.
struct Naam {
    i: usize,
    xi: f32,
    tot: f32,
    /// Bij een stompje onderaan: hoe oud de branch is.
    oud: Option<String>,
    leeg: bool,
}

/// Hoe de graaf nu in beeld staat.
struct Beeld {
    schuif: f32,
    hh: f32,
    /// De kop met de namen blijft staan. Is hij hoger dan een groot deel van het paneel, dan scrollt hij mee.
    kop_vast: bool,
    /// De onderkant van de kop, op het scherm.
    kop_onder: f32,
}

/// `wd` is de breedte van de graaf, `rand` waar de rechterrand van het paneel er nu op ligt.
pub(super) fn teken(ind: &Indeling, staat: &Staat, schuif: f32, wd: f32, rand: f32, hh: f32, th: &Thema) -> Tekening {
    let schuif = ind.begrens(schuif, hh);
    let kop_vast = ind.kop_h <= 0.6 * hh;
    let beeld = Beeld { schuif, hh, kop_vast, kop_onder: if kop_vast { ind.kop_h } else { ind.kop_h - schuif } };
    let vanaf = if schuif > 0.0 && kop_vast { ind.kop_h + 1.0 } else { 0.0 };
    let mut tek = Tekening { schuif, vanaf, lees_verder: ind.lees_verder(schuif, hh), ..Default::default() };
    let tijden = teken_tijd(&mut tek, ind, &beeld, wd, rand, th);
    let namen: Vec<Naam> = (0..ind.l.len()).map(|i| teken_branch(&mut tek, ind, &beeld, i, th)).collect();
    // in een smal paneel staan de dagen over de graaf
    tek.boven.extend(tijden);
    // wat onder de kop schoof is niet aan te klikken
    tek.doelen.retain(|d| d.y >= vanaf);
    snij_strepen(&mut tek.onder, hh);
    teken_namen(&mut tek, ind, &beeld, namen, th);
    teken_knoppen(&mut tek, ind, staat, rand, th);
    tek
}

/// Kort gestreepte lijnen in tot wat in beeld is, met hele strepen: dan schuiven de strepen mee met de graaf.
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

/// De kop, en de lijnen van de dagen en het moment van ophalen. Geeft terug wat er rechts op die lijnen staat:
/// dat blijft aan de rechterrand van het paneel, op een vlak in `bg`.
fn teken_tijd(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, wd: f32, rand: f32, th: &Thema) -> Vec<Vorm> {
    let (repo, hh, kop) = (&ind.repo, beeld.hh, beeld.kop_onder.max(0.0));
    let onder = &mut tek.onder;
    let mut tijden = Vec::new();
    let mut zet = |y: f32, woord: String, vet: bool, k: Hsla| {
        let w = woord.chars().count() as f32 * t::KLEIN * TEKEN + 12.0;
        let bg = kleur(th.bg, 1.0);
        tijden.push(Vorm::Knop { x: rand - w, y: y + 2.0, w, h: RN - 4.0, rand: bg, vul: bg });
        tijden.push(tekst(rand - 8.0, y, woord, t::KLEIN, vet, k, true));
    };
    tek.kop.push(lijn(vec![(0.0, beeld.kop_onder + 0.5), (wd, beeld.kop_onder + 0.5)], 1.0, kleur(th.line, 1.0), None));
    let mut vorige = kop;
    // van boven naar beneden, vanaf de eerste rij onder de kop
    let boven = ind.ys.partition_point(|&y| y - beeld.schuif > kop);
    for q in (0..boven).rev() {
        if vorige >= hh {
            break;
        }
        let Some(dag) = ind.dag(q) else { continue };
        let y = ind.ys[q] - beeld.schuif;
        // de dag bovenaan blijft staan tot de volgende hem wegduwt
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

/// Lijn `i`: de lijn zelf, waar hij aftakt of in ging, zijn commits en zijn eindpunt.
fn teken_branch(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, i: usize, th: &Thema) -> Naam {
    let (repo, hh, v) = (&ind.repo, beeld.hh, &ind.l[i]);
    let b = ind.branch(i);
    let (onder, boven, doelen) = (&mut tek.onder, &mut tek.boven, &mut tek.doelen);
    let bg = kleur(th.bg, 1.0);
    let y_rij = |q: usize| ind.ys[q] - beeld.schuif;
    let y = |h: &str| y_rij(ind.rij[h]);
    let (xi, yt, k, door) = (x(i), y(&b.h), lk(th, i), v.door);
    let bodem = (ind.bodem - beeld.schuif).max(hh);
    let hoogste = match &b.origin {
        Some(o) if o.behind > 0 => y(&o.h),
        _ => yt,
    };
    let uit_basis = b.basis.is_some() && b.eigen.first().is_some_and(|c| c.h == b.h && c.van == b.basis);
    // valt de hele branch onder de onderrand, dan een stompje onderaan met zijn naam en hoe oud hij is
    if hoogste > hh - 6.0 {
        onder.push(lijn(vec![(xi, hh), (xi, hh - 18.0)], LIJN, kleur(k, 1.0), None));
        boven.push(Vorm::Hol { x: xi, y: hh - 18.0, z: KOP * 0.9, rand: KOP_LIJN, kleur: kleur(k, 1.0), vul: if b.hier { kleur(k, 1.0) } else { bg } });
        doelen.push(doel(i, hh - 18.0, 9.0, Klik::Branch(b.naam.clone())));
        return Naam { i, xi, tot: hh - 18.0 - KOP, oud: Some(geleden(b.ts, repo.nu)), leeg: leeg(b) };
    }
    let soort = if b.alleen_origin {
        "origin"
    } else if b.origin.is_none() {
        "lokaal"
    } else {
        "vol"
    };
    let voet = if door { bodem } else { b.mb.as_ref().map_or(bodem, |mb| y(&mb.h)) };
    let yp = match &b.origin {
        Some(o) if soort == "vol" && o.ahead > 0 && o.behind == 0 => y(&o.h),
        _ => yt,
    };
    // een gemergde branch loopt door tot zijn merge
    if let Some(m) = b.merged_into.as_ref().filter(|m| ind.rij.contains_key(m.h.as_str())) {
        let tot = y(&m.h) + BOCHT;
        if tot < yt {
            onder.push(lijn(vec![(xi, yt), (xi, tot)], LIJN, kleur(k, 1.0), None));
        }
    }
    if voet > yp {
        baan(onder, vec![(xi, voet), (xi, yp)], k, soort);
    }
    // staat GitHub lager dan het eindpunt, dan is het stuk erboven nog niet gepusht; het wolkje is GitHub
    if yp > yt {
        baan(onder, vec![(xi, yp), (xi, yt)], k, "lokaal");
        boven.push(Vorm::Wolk { x: xi, y: yp, kleur: kleur(k, 1.0), vul: bg });
    }
    if let Some(&j) = b.basis.as_deref().and_then(|n| ind.lane.get(n)) {
        let xj = x(j);
        let basis = ind.branch(j);
        let dikke_merge = b.merged_into.as_ref().filter(|m| ind.rij.contains_key(m.h.as_str()) && basis.h == m.h);
        if let Some(m) = dikke_merge {
            pijl(onder, xi, xj, y(&m.h), k);
        }
        // nam de branch met zijn laatste commit zijn basis in zich op, dan komt die merge op het eindpunt aan
        if uit_basis {
            pijl(onder, xj, xi, yt, lk(th, j));
        }
        if !door {
            // een gewone branch takt hier af van zijn basis, met een rechte hoek
            if let Some(mb) = &b.mb {
                let ym = y(&mb.h);
                let d = if xi > xj { 1.0 } else { -1.0 };
                baan(onder, vec![(xj, ym), (xi + d * LIJN / 2.0, ym)], k, soort);
            }
        }
    }
    if let Some(o) = b.origin.as_ref().filter(|o| o.behind > 0) {
        let yo = y(&o.h);
        baan(onder, vec![(xi, yt), (xi, yo)], k, "origin");
        boven.push(Vorm::Wolk { x: xi, y: yo, kleur: kleur(k, 1.0), vul: bg });
    }
    // een commit die alleen op GitHub staat is vaag
    let achter = b.origin.as_ref().is_some_and(|o| o.behind > 0);
    let alfa = |yy: f32, vaag: bool| if b.alleen_origin || vaag || (achter && yy < yt - 0.5) { VAAG } else { 1.0 };
    let bolletje = |boven: &mut Vec<Vorm>, yy: f32, vaag: bool| boven.push(Vorm::Bol { x: xi, y: yy, r: PUNT, kleur: kleur(k, alfa(yy, vaag)) });

    // één bolletje per commit; waar een branch binnenkomt een ruit in de kleur van die branch
    let zet = |onder: &mut Vec<Vorm>, boven: &mut Vec<Vorm>, doelen: &mut Vec<Doel>, item: &Item, yy: f32| match item {
        Item::Groep { n, key, vaag } => {
            bolletje(boven, yy, *vaag);
            boven.push(tekst(xi + PUNT + 6.0, yy - 9.0, n.to_string(), t::KLEIN, true, kleur(k, 1.0), false));
            doelen.push(doel(i, yy, 11.0, Klik::Groep(key.clone())));
        }
        Item::Los { vaag, key, bron, .. } => {
            match *bron {
                Some(bron) => {
                    pijl(onder, x(bron), xi, yy, lk(th, bron));
                    boven.push(Vorm::Ruit { x: xi, y: yy, r: RUIT, kleur: kleur(lk(th, bron), alfa(yy, *vaag)) });
                }
                None => bolletje(boven, yy, *vaag),
            }
            // een klik op een losse commit uit een uitgeklapte groep klapt hem weer in
            if let Some(key) = key {
                doelen.push(doel(i, yy, 6.0, Klik::Groep(key.clone())));
            }
        }
    };
    let te_zien = -10.0..=hh + 10.0;
    let rijen = ind.in_beeld(beeld.schuif - 10.0, beeld.schuif + hh + 10.0);
    let vast = v.vast.partition_point(|(q, _)| *q < rijen.start)..v.vast.partition_point(|(q, _)| *q < rijen.end);
    for (q, item) in &v.vast[vast] {
        if te_zien.contains(&y_rij(*q)) {
            zet(onder, boven, doelen, item, y_rij(*q));
        }
    }
    for (&q, items) in v.vakken.range(rijen) {
        // gelijke afstand van rand tot rand, ook tot het bolletje op de rij eronder en erboven
        let onderkant = y_rij(q) - ind.straal_op_rij(v, q);
        let bovenkant = y_rij((q + 1).min(ind.ys.len() - 1)) + ind.straal_op_rij(v, q + 1);
        let dik = items.iter().map(|o| 2.0 * straal(o)).sum::<f32>();
        let tussen = (onderkant - bovenkant - dik) / (items.len() + 1) as f32;
        let mut yy = onderkant;
        for o in items {
            let r = straal(o);
            yy -= tussen + r;
            if te_zien.contains(&yy) {
                zet(onder, boven, doelen, o, yy);
            }
            yy -= r;
        }
    }
    // het eindpunt van de branch; vol als dit de map van de tab is
    let rk = KOP;
    let ka = if b.alleen_origin { VAAG } else { 1.0 };
    boven.push(Vorm::Hol { x: xi, y: yt, z: rk * 0.9, rand: KOP_LIJN, kleur: kleur(k, ka), vul: if b.hier { kleur(k, 1.0) } else { bg } });
    doelen.push(doel(i, yt, 9.0, Klik::Branch(b.naam.clone())));
    // is het eindpunt zelf een merge, dan staat de ruit in het vierkant: van de branch die erin ging, of van de basis
    let erin = (0..ind.l.len()).map(|o| ind.branch(o)).position(|o| o.basis.as_ref() == Some(&b.naam) && o.merged_into.as_ref().is_some_and(|m| m.h == b.h));
    let basis = b.basis.as_deref().filter(|_| uit_basis).and_then(|n| ind.lane.get(n)).copied();
    if let Some(bron) = erin.or(basis) {
        boven.push(Vorm::Ruit { x: xi, y: yt, r: RUIT, kleur: kleur(lk(th, bron), 1.0) });
    }
    // wat nog niet gecommit is: een open bolletje boven het eindpunt, met het aantal bestanden
    let open = b.wijzigingen + b.geparkeerd;
    if open > 0 {
        let yw = yt - RHMIN;
        onder.push(lijn(vec![(xi, yt - rk), (xi, yw)], LIJN, kleur(k, 1.0), Some([1.5, 3.0])));
        boven.push(Vorm::Ring { x: xi, y: yw, r: PUNT + 0.5, kleur: kleur(k, 1.0), vul: bg });
        boven.push(tekst(xi + PUNT + 6.0, yw - 9.0, open.to_string(), t::KLEIN, true, kleur(k, 1.0), false));
        // geparkeerd: eerst een checkout, dus het menu
        let klik = if b.wijzigingen > 0 { Klik::Commit(b.naam.clone()) } else { Klik::Branch(b.naam.clone()) };
        doelen.push(doel(i, yw, 9.0, klik));
        return Naam { i, xi, tot: yw - PUNT - 2.0, oud: None, leeg: leeg(b) };
    }
    Naam { i, xi, tot: yt - rk - 1.0, oud: None, leeg: leeg(b) }
}

/// De namen, getrapt boven de lijnen: elke naam op een eigen regel, met de lijn er dun naartoe.
fn teken_namen(tek: &mut Tekening, ind: &Indeling, beeld: &Beeld, namen: Vec<Naam>, th: &Thema) {
    for Naam { i, xi, tot, oud, leeg } in namen {
        let rn = 8.0 + i as f32 * RN - if beeld.kop_vast { 0.0 } else { beeld.schuif };
        let k = lk(th, i);
        let dun = kleur(k, if leeg { 0.2 } else { 0.4 });
        // in de kop, en eronder verder tot het eindpunt; is dat weggeschoven, dan alleen in de kop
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
            tek.kop.push(tekst(xi + 7.0 + breed + 7.0, rn + 1.0, oud, t::KLEIN, false, kleur(th.mute, 1.0), false));
        }
    }
}

/// De knoppen rechtsboven in de kop, van rechts naar links: die voor de branches van agents, die voor de branches
/// die er niet vanzelf staan, en update alles als er een branch is die `update` kan bijwerken.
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
    label.chars().count() as f32 * t::KLEIN * TEKEN + 16.0
}

fn teken_knoppen(tek: &mut Tekening, ind: &Indeling, staat: &Staat, rand: f32, th: &Thema) {
    let mut rechts = rand;
    for (label, klik) in knoppen(&ind.repo, staat, ind.verborgen) {
        let w = knop_breedte(&label);
        let (cx_, cy) = (rechts - 8.0 - w / 2.0, 6.0 + 10.0);
        tek.kop.push(Vorm::Knop { x: cx_ - w / 2.0, y: cy - 10.0, w, h: t::H_KNOP, rand: kleur(th.line_strong, 1.0), vul: kleur(th.bg, 1.0) });
        tek.kop.push(tekst(cx_ - w / 2.0 + 8.0, cy - 9.0, label, t::KLEIN, false, kleur(th.ink, 1.0), false));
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
                // de stand op GitHub: een wolkje op de lijn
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
        font: Font { weight: if vet { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }, ..font(t::LETTER) },
        color: kleur,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let regel = window.text_system().shape_line(s.to_string().into(), px(grootte), &[run], None);
    let plek = if rechts { point(plek.x - regel.width, plek.y) } else { plek };
    let _ = regel.paint(plek, px(RN), TextAlign::Left, None, window, cx);
}

