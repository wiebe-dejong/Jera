//! De branches van een repo lezen: hun lijnen, waar ze aftakten, wat gemerged is en wat nog niet gecommit is.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::draai::{self, Fout, LEZEN, Loop, Soort, lees as git};
use super::graaf::{Graaf, Merk, Nr};
use super::*;

/// Zoveel eigen commits leest `lees` hooguit per branch.
const MEEST_EIGEN: usize = 300;
/// Zoveel merges en PR-commits op de basis bekijkt `lees` hooguit om te zien of een branch gemerged is.
const MEEST_MERGES: usize = 60;
/// Zoveel commits van dezelfde schrijver op hetzelfde moment vergelijkt `lees` hooguit met een eigen commit.
const MEEST_KOPIE: usize = 20;

/// Leest een repo, en onthoudt wat daarvan nooit meer verandert.
#[derive(Default)]
pub struct Lezer {
    graaf: Graaf,
    /// Het verschil tussen twee commits: van, naar.
    verschil: HashMap<(String, String), u64>,
    /// De bestanden die tussen twee commits veranderden.
    paden: HashMap<(String, String), u64>,
    /// Hoeveel bestanden er in een geparkeerde stash zitten.
    stashes: HashMap<String, u32>,
    opgehaald: Option<i64>,
    /// De branches van de vorige keer, met waaraan te zien is dat ze nog kloppen.
    vorige: Option<(String, Vec<Branch>)>,
}

struct Worktree {
    pad: PathBuf,
    hier: bool,
    wijzigingen: u32,
}

/// Waar de map van de tab op staat.
struct Hoofd {
    top: PathBuf,
    git_map: PathBuf,
    common: PathBuf,
}

fn hoofd(map: &Path) -> Result<Option<Hoofd>, Fout> {
    let uit = draai::vraag(map, &["rev-parse", "--show-toplevel", "--absolute-git-dir", "--git-common-dir"], Loop::tot(LEZEN))?;
    if !uit.gelukt {
        // alleen als er echt geen repo is; een repo van een ander of een kale repo is een fout met een reden
        return if uit.fout.contains("not a git repository (or any") { Ok(None) } else { Err(Fout::new(Soort::Anders, uit.fout.trim())) };
    }
    let tekst = String::from_utf8_lossy(&uit.uit).into_owned();
    let mut regels = tekst.lines().map(PathBuf::from);
    let (Some(top), Some(git_map), Some(common)) = (regels.next(), regels.next(), regels.next()) else {
        return Err(Fout::new(Soort::Anders, tekst));
    };
    let echt = |pad: PathBuf| std::fs::canonicalize(map.join(&pad)).unwrap_or(pad);
    Ok(Some(Hoofd { top: echt(top), git_map: echt(git_map), common: echt(common) }))
}

/// Wat er in deze map loopt en eerst af moet.
pub(super) fn tussenstand(git_map: &Path) -> Option<Tussen> {
    let er = |naam: &str| git_map.join(naam).exists();
    if er("rebase-merge") || er("rebase-apply") {
        Some(Tussen::Rebase)
    } else if er("MERGE_HEAD") {
        Some(Tussen::Merge)
    } else if er("CHERRY_PICK_HEAD") || er("REVERT_HEAD") || er("BISECT_LOG") {
        Some(Tussen::Anders)
    } else {
        None
    }
}

/// De map met de git-gegevens van deze worktree.
pub(super) fn git_map(map: &Path) -> PathBuf {
    PathBuf::from(git(map, &["rev-parse", "--absolute-git-dir"]))
}

/// De remote waar Jera mee werkt: origin, en anders de eerste.
pub(super) fn remote(map: &Path) -> Option<String> {
    let namen = git(map, &["remote"]);
    namen.lines().find(|n| *n == "origin").or_else(|| namen.lines().next()).map(str::to_string)
}

impl Lezer {
    /// Leest de branches, met `diep` oudere commits per branch. `None` als de map geen git-repo is.
    pub fn lees(&mut self, map: &Path, diep: usize) -> Result<Option<Repo>, Fout> {
        let Some(plek) = hoofd(map)? else { return Ok(None) };
        let nu = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        // een mislukte poging laat een leeg bestand achter; dan telt de vorige keer
        let opgehaald = std::fs::metadata(plek.common.join("FETCH_HEAD"))
            .ok()
            .filter(|m| m.len() > 0)
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        self.opgehaald = opgehaald.or(self.opgehaald);

        let remote_naam = remote(map);
        let mut lokaal: Vec<(String, String)> = Vec::new();
        let mut op_remote: HashMap<String, String> = HashMap::new();
        let mut remote_hoofd = None;
        let kop = remote_naam.as_ref().map(|r| format!("refs/remotes/{r}/"));
        let mut vraag = vec!["for-each-ref", "--format=%(objectname) %(refname) %(symref)", "refs/heads"];
        vraag.extend(kop.as_deref());
        let refs = git(map, &vraag);
        for regel in refs.lines() {
            let mut v = regel.splitn(3, ' ');
            let (Some(h), Some(ref_), sym) = (v.next(), v.next(), v.next().unwrap_or("")) else { continue };
            if let Some(naam) = ref_.strip_prefix("refs/heads/") {
                lokaal.push((naam.to_string(), h.to_string()));
            } else if let Some(naam) = kop.as_ref().and_then(|k| ref_.strip_prefix(k.as_str())) {
                if naam == "HEAD" {
                    remote_hoofd = kop.as_ref().and_then(|k| sym.strip_prefix(k.as_str())).map(str::to_string);
                } else {
                    op_remote.insert(naam.to_string(), h.to_string());
                }
            }
        }

        let (worktrees, kop_h, op_branch) = lees_worktrees(map, &plek, &lokaal);
        let tussen = tussenstand(&plek.git_map);
        let geparkeerd = self.lees_stash(map);
        let wees = geparkeerd.iter().filter(|(b, _)| !lokaal.iter().any(|(l, _)| l == *b)).map(|(b, n)| (b.clone(), *n)).collect();
        let n_hier = || wijzigingen(&plek.top).map_or(0, |w| w.len() as u32);
        let mut repo = Repo {
            nu,
            opgehaald: self.opgehaald,
            hoofd: String::new(),
            branches: Vec::new(),
            top: plek.top.clone(),
            remote: remote_naam,
            los: None,
            ongeboren: None,
            tussen,
            wees,
        };
        match (&op_branch, &kop_h) {
            // de branch bestaat pas na de eerste commit
            (Some(b), _) if !lokaal.iter().any(|(l, _)| l == b) => repo.ongeboren = Some((b.clone(), n_hier())),
            (None, Some(h)) => repo.los = Some(h.clone()),
            _ => {}
        }

        let heeft = |n: &str| lokaal.iter().any(|(l, _)| l == n);
        let hoofd = VAST
            .iter()
            .find(|n| heeft(n))
            .map(|n| n.to_string())
            .or_else(|| remote_hoofd.clone().filter(|n| heeft(n)))
            .or_else(|| lokaal.first().map(|(l, _)| l.clone()))
            .or_else(|| VAST.iter().find(|n| op_remote.contains_key(**n)).map(|n| n.to_string()));
        let Some(hoofd) = hoofd else { return Ok(Some(repo)) };

        // wat aan de map hangt verandert steeds; de lijnen alleen als er een branch verschoof
        let sleutel = format!("{diep} {hoofd} {kop:?}\n{refs}");
        let mut branches = match self.vorige.take() {
            Some((oud, branches)) if oud == sleutel => branches,
            _ => self.lijnen(map, &lokaal, &op_remote, &hoofd, diep)?,
        };
        for b in &mut branches {
            let boom = worktrees.get(&b.naam);
            b.wijzigingen = boom.map_or(0, |w| w.wijzigingen);
            b.geparkeerd = geparkeerd.get(&b.naam).copied().unwrap_or(0);
            b.gewijzigd = b.wijzigingen + b.geparkeerd > 0;
            b.hier = boom.is_some_and(|w| w.hier);
            b.map = boom.map(|w| w.pad.clone());
        }
        self.vorige = Some((sleutel, branches.clone()));
        repo.branches = branches;
        repo.hoofd = hoofd;
        Ok(Some(repo))
    }

    /// Wat Jera bij een checkout bij zijn branch parkeerde: de branch en het aantal bestanden.
    fn lees_stash(&mut self, map: &Path) -> HashMap<String, u32> {
        let mut per_branch: HashMap<String, u32> = HashMap::new();
        for regel in git(map, &["stash", "list", "--format=%H %gs"]).lines() {
            let Some((h, b)) = regel.split_once(' ').and_then(|(h, s)| Some((h, geparkeerd_bij(s)?))) else { continue };
            let n = *self.stashes.entry(h.to_string()).or_insert_with(|| {
                // minstens een: een oudere git kent `--include-untracked` hier niet
                (git(map, &["stash", "show", "--include-untracked", "--name-only", h]).lines().count() as u32).max(1)
            });
            *per_branch.entry(b.to_string()).or_default() += n;
        }
        per_branch
    }

    /// De branches met hun lijnen, uit de commits. Wat aan de map hangt vult `lees` in.
    fn lijnen(
        &mut self,
        map: &Path,
        lokaal: &[(String, String)],
        op_remote: &HashMap<String, String>,
        hoofd: &str,
        diep: usize,
    ) -> Result<Vec<Branch>, Fout> {
        let eindpunten: Vec<&str> = lokaal.iter().map(|(_, h)| h).chain(op_remote.values()).map(String::as_str).collect();
        self.graaf.vul_aan(map, &eindpunten)?;
        let g = &self.graaf;
        let vast_index = |n: &str| VAST.iter().position(|v| *v == n).unwrap_or(99);
        let is_vast = |n: &str| VAST.contains(&n);
        let hier_h: HashMap<&str, &str> = lokaal.iter().map(|(n, h)| (n.as_str(), h.as_str())).collect();

        // de namen, met waar ze hier en op GitHub staan
        let mut namen: Vec<&str> = lokaal.iter().map(|(n, _)| n.as_str()).collect();
        namen.sort_by_key(|n| (*n != hoofd, vast_index(n), *n));
        let mut alleen_daar: Vec<&str> = op_remote.keys().map(String::as_str).filter(|n| is_vast(n) && !hier_h.contains_key(n)).collect();
        alleen_daar.sort_by_key(|n| (*n != hoofd, vast_index(n)));
        namen.extend(alleen_daar);
        // `r` is de branch zelf, `best` waar hij het verst is volgens GitHub. Buiten de graaf: overslaan
        let namen: Vec<(&str, Nr, Option<Nr>)> = namen
            .into_iter()
            .filter_map(|n| {
                let o = op_remote.get(n).and_then(|h| g.nr(h));
                let r = hier_h.get(n).map_or(o, |h| g.nr(h))?;
                Some((n, r, o))
            })
            .collect();
        let best = |i: usize| namen[i].2.unwrap_or(namen[i].1);
        let aantal = g.knopen.len();
        let (mut m1, mut m2, mut m3) = (Merk::default(), Merk::default(), Merk::default());

        // per commit de eerste twee branches met die commit op hun hoofdlijn
        let mut op_lijn: Vec<[u32; 2]> = vec![[u32::MAX; 2]; aantal];
        for i in 0..namen.len() {
            for c in g.hoofdlijn(best(i)) {
                match &mut op_lijn[c as usize] {
                    [a, _] if *a == u32::MAX => *a = i as u32,
                    [_, b] if *b == u32::MAX => *b = i as u32,
                    // eronder staan er dan ook al twee
                    _ => break,
                }
            }
        }

        // de basis: de branch waar i het dichtst tegenaan loopt
        let mut basis_van: Vec<Option<usize>> = Vec::with_capacity(namen.len());
        let mut deelt: Vec<(u32, Option<Nr>)> = vec![(u32::MAX, None); aantal];
        for i in 0..namen.len() {
            let n = namen[i].0;
            if n == hoofd || i == 0 {
                basis_van.push(None);
                continue;
            }
            g.onder(best(i), &mut m1);
            let mut kans: Vec<(i64, usize, Nr)> = Vec::new();
            for (c, ander) in namen.iter().enumerate() {
                let c_vast = is_vast(ander.0);
                if c == i || (is_vast(n) && !c_vast) || (!c_vast && ander.2.is_none()) {
                    continue;
                }
                // de eerste gedeelde commit op de hoofdlijn van c
                let (mut pad, mut gevonden) = (Vec::new(), None);
                for x in g.hoofdlijn(best(c)) {
                    if m1.heeft(x) {
                        gevonden = Some(x);
                        break;
                    }
                    if deelt[x as usize].0 == i as u32 {
                        gevonden = deelt[x as usize].1;
                        break;
                    }
                    pad.push(x);
                }
                for x in pad {
                    deelt[x as usize] = (i as u32, gevonden);
                }
                if let Some(x) = gevonden {
                    kans.push((g.k(x).ts, c, x));
                }
                // ging een gewone branch met een merge in een vaste op, dan is de merge-base de commit die erin ging
                let erin = |x: &Nr| g.k(*x).ouders.get(1).copied().filter(|&o| m1.heeft(o));
                if let Some(o) = g.hoofdlijn(best(c)).take_while(|&x| c_vast && !is_vast(n) && !m1.heeft(x)).find_map(|x| erin(&x)) {
                    kans.push((g.k(o).ts, c, o));
                }
            }
            kans.sort_by_key(|&(ts, ..)| std::cmp::Reverse(ts));
            // kwam er langs een merge iets nieuwers binnen, dan ligt de merge-base niet op de hoofdlijn
            let beste = kans.into_iter().find(|&(_, c, x)| {
                let (_, rand) = g.erboven(best(c), &m1, &mut m2);
                g.nieuwste(&rand, &mut m3) == Some(x)
            });
            basis_van.push(Some(beste.map_or(0, |(_, c, _)| c)));
        }
        // geen kringetjes: wijzen twee branches naar elkaar, dan valt de latere terug op de hoofdbranch
        for i in 0..namen.len() {
            let mut gezien = HashSet::from([i]);
            let mut c = basis_van[i];
            while let Some(x) = c.filter(|&x| gezien.insert(x)) {
                c = basis_van[x];
            }
            if c == Some(i) && i > 0 {
                basis_van[i] = Some(0);
            }
        }

        // commits langs de hoofdlijn van `van`, tot aan wat in `buiten` zit
        let lijst = |zelf: usize, van: Nr, buiten: Option<&Merk>, n: usize| -> Vec<Commit> {
            g.hoofdlijn(van)
                .take_while(|&c| buiten.is_none_or(|b| !b.heeft(c)))
                .take(n)
                .map(|c| {
                    let k = g.k(c);
                    let via = k.ouders.get(1).filter(|_| k.merge).and_then(|&o| op_lijn[o as usize].into_iter().find(|&l| l != u32::MAX && l != zelf as u32));
                    let van = via.map(|l| namen[l as usize].0.to_string()).or_else(|| k.pr_van.clone());
                    Commit { h: k.h.clone(), ts: k.ts, van }
                })
                .collect()
        };
        let punt = |c: Nr| Punt { h: g.k(c).h.clone(), ts: g.k(c).ts };

        // wat er per branch uit te zoeken blijft: is hij met een squash gemerged, en staat zijn werk ook los op de basis
        struct Open {
            squash: Vec<(String, String)>,
            zelf: (String, String),
            /// Per eigen commit de commits op de basis die er een kopie van kunnen zijn.
            kopie: Vec<(Nr, Vec<Nr>)>,
        }
        let mut open: Vec<Option<Open>> = Vec::new();
        let mut uit = Vec::new();
        for (i, &(n, r, o)) in namen.iter().enumerate() {
            let alleen_origin = !hier_h.contains_key(n);
            let origin = o.map(|o| {
                let (mut ahead, mut behind) = (0, 0);
                if o != r {
                    g.onder(o, &mut m1);
                    ahead = g.erboven(r, &m1, &mut m2).0.len() as u32;
                    g.onder(r, &mut m1);
                    behind = g.erboven(o, &m1, &mut m2).0.len() as u32;
                }
                Origin { h: g.k(o).h.clone(), ts: g.k(o).ts, ahead, behind }
            });
            let achter = o.filter(|_| origin.as_ref().is_some_and(|o| o.behind > 0));
            let top = achter.unwrap_or(r);
            let op_origin = match achter {
                Some(o) => {
                    g.onder(r, &mut m1);
                    lijst(i, o, Some(&m1), 40)
                }
                None => Vec::new(),
            };
            let (mut mb, mut merged_into, mut eigen, mut uniek, mut alles_erin, mut uitzoeken) = (None, None, Vec::new(), 0, false, None);
            let m = basis_van[i].and_then(|b| Some((b, g.basis(best(b), top, &mut m1, &mut m2)?)));
            let basis = m.map(|(b, _)| namen[b].0.to_string());
            if let Some((b, mut m)) = m {
                g.onder(m, &mut m1);
                eigen = lijst(i, r, Some(&m1), MEEST_EIGEN);
                let merge = g.hoofdlijn(best(b)).filter(|&c| g.k(c).merge).take(MEEST_MERGES).find(|&c| g.k(c).ouders.get(1) == Some(&m));
                if let Some(mi) = merge {
                    // kwam er na de merge nog iets bij, dan staat dat niet op de basis
                    alles_erin = m == top;
                    // gemerged: de merge-base is dan het eindpunt zelf; het echte aftakpunt ligt onder de merge
                    if let Some(m2_) = g.ouder(mi).and_then(|voor| g.basis(voor, top, &mut m1, &mut m2)) {
                        m = m2_;
                        g.onder(m, &mut m1);
                        eigen = lijst(i, r, Some(&m1), MEEST_EIGEN);
                    }
                    merged_into = Some(punt(mi));
                    uniek = eigen.len() as u32;
                } else {
                    g.onder(best(b), &mut m1);
                    let (rechts, _) = g.erboven(top, &m1, &mut m2);
                    let rechts: Vec<Nr> = rechts.into_iter().filter(|&c| !g.k(c).merge).collect();
                    uniek = rechts.len() as u32;
                    if !rechts.is_empty() || !eigen.is_empty() {
                        g.onder(top, &mut m1);
                        let (links, _) = g.erboven(best(b), &m1, &mut m2);
                        let mut per_schrijver: HashMap<u64, Vec<Nr>> = HashMap::new();
                        for c in links.into_iter().filter(|&c| !g.k(c).merge) {
                            per_schrijver.entry(g.k(c).schrijver).or_default().push(c);
                        }
                        let kopie = rechts.iter().filter_map(|&c| Some((c, per_schrijver.get(&g.k(c).schrijver)?.iter().copied().take(MEEST_KOPIE).collect()))).collect();
                        // een squash-merge: een PR-commit op de basis met precies de wijziging van deze branch
                        g.onder(m, &mut m1);
                        let squash = g
                            .hoofdlijn(best(b))
                            .take_while(|&c| !m1.heeft(c))
                            .filter(|&c| !g.k(c).merge)
                            .take(MEEST_MERGES)
                            .filter(|&c| g.k(c).pr && !eigen.is_empty())
                            .filter_map(|c| Some((g.k(g.ouder(c)?).h.clone(), g.k(c).h.clone())))
                            .collect();
                        uitzoeken = Some(Open { squash, zelf: (g.k(m).h.clone(), g.k(top).h.clone()), kopie });
                    }
                }
                // het aftakpunt ligt onder de oudste eigen commit. Nam de branch zijn basis tussendoor in zich op,
                // dan ligt de merge-base hoger: op de laatste commit die zo meekwam
                let aftak = eigen.last().filter(|_| eigen.len() < MEEST_EIGEN).and_then(|c| g.ouder(g.nr(&c.h)?));
                mb = Some(punt(aftak.unwrap_or(m)));
            }
            let gezien: HashSet<&str> = eigen.iter().chain(&op_origin).map(|c| c.h.as_str()).collect();
            let tot = diep + gezien.len();
            let alles = lijst(i, top, None, tot);
            let meer = alles.len() == tot;
            let eind = punt(r);
            let oud: Vec<Commit> = alles.into_iter().filter(|c| !gezien.contains(c.h.as_str()) && c.h != eind.h).collect();
            open.push(uitzoeken);
            uit.push(Branch {
                naam: n.to_string(),
                h: eind.h,
                ts: eind.ts,
                vast: is_vast(n),
                hier: false,
                gewijzigd: false,
                map: None,
                wijzigingen: 0,
                geparkeerd: 0,
                alleen_origin,
                origin,
                basis,
                mb,
                merged_into,
                alles_erin,
                eigen: eigen.into(),
                op_origin: op_origin.into(),
                oud: oud.into(),
                meer,
                uniek,
            });
        }

        // eerst welke bestanden, dat is snel; alleen waar die gelijk zijn het hele verschil
        let paren: Vec<_> = open.iter().flatten().filter(|o| !o.squash.is_empty()).flat_map(|o| o.squash.iter().chain([&o.zelf])).cloned().collect();
        vul(&mut self.paden, map, paren, false)?;
        let paden = &self.paden;
        let kopie_paar = |c: Nr| Some((g.k(g.ouder(c)?).h.clone(), g.k(c).h.clone()));
        let mut diep_: Vec<(String, String)> = Vec::new();
        for o in open.iter_mut().flatten() {
            let zelf = paden.get(&o.zelf).copied();
            o.squash.retain(|p| zelf.is_some() && paden.get(p).copied() == zelf);
            if !o.squash.is_empty() {
                diep_.extend(o.squash.iter().cloned().chain([o.zelf.clone()]));
            }
            diep_.extend(o.kopie.iter().flat_map(|(c, l)| l.iter().chain([c])).filter_map(|&c| kopie_paar(c)));
        }
        vul(&mut self.verschil, map, diep_, true)?;
        let verschil = &self.verschil;
        for (b, o) in uit.iter_mut().zip(open) {
            let Some(o) = o else { continue };
            let zelf = verschil.get(&o.zelf).copied();
            if let Some((_, squash)) = o.squash.iter().find(|p| zelf.is_some() && verschil.get(*p).copied() == zelf) {
                b.merged_into = g.nr(squash).map(punt);
                b.alles_erin = true;
                b.uniek = b.eigen.len() as u32;
                continue;
            }
            // eigen werk: niet als losse commit ook op de basis gezet
            let van = |c: Nr| kopie_paar(c).and_then(|p| verschil.get(&p).copied());
            let kopieen = o.kopie.iter().filter(|(c, l)| van(*c).is_some_and(|v| l.iter().any(|&k| van(k) == Some(v)))).count();
            b.uniek -= kopieen as u32;
        }
        Ok(uit)
    }
}

/// Waar elke branch uitgecheckt staat, en waar de map van de tab op staat: de commit en de branch.
fn lees_worktrees(map: &Path, plek: &Hoofd, lokaal: &[(String, String)]) -> (HashMap<String, Worktree>, Option<String>, Option<String>) {
    let mut gevonden: Vec<(String, PathBuf, bool)> = Vec::new();
    let (mut kop_h, mut op_branch) = (None, None);
    let (mut pad, mut hier, mut h) = (PathBuf::new(), false, String::new());
    for (i, blok) in git(map, &["worktree", "list", "--porcelain"]).split("\n\n").enumerate() {
        for regel in blok.lines() {
            if let Some(p) = regel.strip_prefix("worktree ") {
                // bij een submodule noemt git hier de map met de gegevens, niet de map met de bestanden
                pad = if i == 0 && plek.git_map == plek.common { plek.top.clone() } else { PathBuf::from(p) };
                hier = std::fs::canonicalize(&pad).is_ok_and(|p| p == plek.top);
            } else if let Some(c) = regel.strip_prefix("HEAD ") {
                h = c.to_string();
            } else if let Some(b) = regel.strip_prefix("branch refs/heads/") {
                if hier {
                    op_branch = Some(b.to_string());
                }
                // een map die weg is telt niet
                if pad.is_dir() && lokaal.iter().any(|(l, _)| l == b) {
                    gevonden.push((b.to_string(), pad.clone(), hier));
                }
            } else if regel == "detached" && hier {
                kop_h = Some(h.clone());
            }
        }
    }
    // elke worktree apart, tegelijk
    let worktrees = std::thread::scope(|s| {
        let bezig: Vec<_> = gevonden
            .into_iter()
            .map(|(b, pad, hier)| {
                s.spawn(move || {
                    let n = wijzigingen(&pad).map_or(0, |w| w.len() as u32);
                    (b, Worktree { pad, hier, wijzigingen: n })
                })
            })
            .collect();
        bezig.into_iter().filter_map(|t| t.join().ok()).collect()
    });
    (worktrees, kop_h, op_branch)
}

/// Zoekt voor deze paren commits het verschil op, in één proces: `inhoud` met de regels erbij, anders alleen welke
/// bestanden. Wat al bekend is wordt niet nog eens gelezen.
fn vul(bekend: &mut HashMap<(String, String), u64>, map: &Path, paren: Vec<(String, String)>, inhoud: bool) -> Result<(), Fout> {
    let mut gezien = HashSet::new();
    let nieuw: Vec<(String, String)> = paren.into_iter().filter(|p| !bekend.contains_key(p) && gezien.insert(p.clone())).collect();
    if nieuw.is_empty() {
        return Ok(());
    }
    let invoer: String = nieuw.iter().map(|(van, naar)| format!("{naar} {van}\n")).collect();
    let soort: &[&str] = if inhoud { &["-p", "--full-index", "--no-ext-diff", "--no-textconv", "--no-color", "--src-prefix=a/", "--dst-prefix=b/"] } else { &["--name-only"] };
    let args: Vec<&str> = ["diff-tree", "--stdin", "-r", "--no-renames", "--always", "--format=%x01%H"].iter().chain(soort).copied().collect();
    let uit = draai::vraag(map, &args, Loop { invoer: Some(invoer.into_bytes()), ..Loop::tot(LEZEN) })?;
    let mut paren = nieuw.into_iter().peekable();
    let mut nu: Option<((String, String), Vec<u8>)> = None;
    let mut laatste_index: &[u8] = b"";
    let sluit = |nu: Option<((String, String), Vec<u8>)>, bekend: &mut HashMap<_, _>| {
        if let Some((paar, tekst)) = nu {
            // zonder verschil valt er niets te vergelijken; de lege regels eromheen horen bij de lijst
            let tekst = tekst.trim_ascii();
            if !tekst.is_empty() {
                bekend.insert(paar, som(tekst));
            }
        }
    };
    for regel in uit.uit.split(|&b| b == b'\n') {
        let kop = regel.strip_prefix(b"\x01").is_some_and(|h| paren.peek().is_some_and(|(_, naar)| naar.as_bytes() == h));
        if kop {
            sluit(nu.take(), bekend);
            nu = paren.next().map(|p| (p, Vec::new()));
            continue;
        }
        let Some((_, tekst)) = nu.as_mut() else { continue };
        if regel.starts_with(b"index ") {
            laatste_index = regel;
        } else if regel.starts_with(b"@@ ") {
            // de regelnummers schuiven als de basis verandert
            tekst.extend_from_slice(b"@@\n");
        } else {
            if regel.starts_with(b"Binary files ") {
                // van een binair bestand telt wat het werd
                tekst.extend_from_slice(laatste_index.splitn(2, |&b| b == b'.').nth(1).unwrap_or_default());
            }
            tekst.extend_from_slice(regel);
            tekst.push(b'\n');
        }
    }
    sluit(nu, bekend);
    Ok(())
}

fn som(tekst: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    h.write(tekst);
    h.finish()
}

/// Wat in de map nog niet gecommit is, nieuwe bestanden meegeteld.
pub fn wijzigingen(map: &Path) -> Result<Vec<Wijziging>, Fout> {
    // van een submodule telt alleen een andere commit: wat erin gewijzigd is, kan deze repo niet committen
    let uit = draai::vraag(map, &["status", "--porcelain", "-uall", "--ignore-submodules=dirty", "-z"], Loop::tot(LEZEN))?;
    if !uit.gelukt {
        return Err(Fout::new(draai::soort(&uit.fout), uit.fout.trim()));
    }
    let tekst = String::from_utf8_lossy(&uit.uit);
    let mut delen = tekst.split('\0');
    let mut lijst = Vec::new();
    while let Some(deel) = delen.next() {
        let (Some(xy), Some(pad)) = (deel.get(..2), deel.get(3..)) else { continue };
        // na een hernoemd bestand volgt hoe het heette; bij een kopie blijft het oude staan zoals het is
        let was = if xy.contains(['R', 'C']) { delen.next().map(str::to_string) } else { None };
        let soort = match xy {
            "??" => 'A',
            // klaargezet en daarna weggehaald: er is niets te committen
            "AD" => continue,
            "DD" | "AA" => 'U',
            _ if xy.contains('U') => 'U',
            _ if xy.contains('D') => 'D',
            _ => xy.chars().find(|c| *c != ' ').unwrap_or('M'),
        };
        // een repo in de repo, zoals een worktree van Claude: daar blijft git van af
        if xy == "??" && pad.ends_with('/') {
            continue;
        }
        lijst.push(Wijziging {
            soort,
            pad: pad.to_string(),
            oud: was.filter(|_| xy.contains('R')),
            nieuw: xy == "??",
            klaargezet: !xy.starts_with([' ', '?']),
            uit_index: soort == 'D' && xy.starts_with('D'),
        });
    }
    // uit de index en nog op schijf noemt git twee keer: verwijderd en nieuw. De verwijdering gaat voor
    let weg: HashSet<String> = lijst.iter().filter_map(|w| if w.uit_index { Some(w.pad.clone()) } else { w.oud.clone() }).collect();
    lijst.retain(|w| !(w.nieuw && weg.contains(&w.pad)));
    Ok(lijst)
}
