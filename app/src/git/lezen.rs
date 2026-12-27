use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::draai::{self, Fout, LEZEN, Loop, Soort, lees as git};
use super::graaf::{Graaf, Merk, Nr};
use super::vertrouw::{git_mappen, mag_worktree};
use super::*;

const MEEST_EIGEN: usize = 300;
const MEEST_MERGES: usize = 60;
const MEEST_KOPIE: usize = 20;

#[derive(Default)]
pub struct Lezer {
    pub vertrouwd: bool,
    graaf: Graaf,
    verschil: HashMap<(String, String), u64>,
    paden: HashMap<(String, String), u64>,
    stashes: HashMap<String, u32>,
    opgehaald: Option<i64>,
    vorige: Option<(String, Vec<Branch>)>,
}

struct Worktree {
    pad: PathBuf,
    hier: bool,
    wijzigingen: u32,
}

struct Hoofd {
    top: PathBuf,
    git_map: PathBuf,
    common: PathBuf,
}

fn hoofd(map: &Path) -> Result<Option<Hoofd>, Fout> {
    let uit = draai::vraag(map, &["rev-parse", "--show-toplevel", "--absolute-git-dir", "--git-common-dir"], Loop::tot(LEZEN))?;
    if !uit.gelukt {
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

pub(super) fn git_map(map: &Path) -> Result<PathBuf, Fout> {
    git(map, &["rev-parse", "--absolute-git-dir"]).map(PathBuf::from)
}

pub(super) fn remote(map: &Path) -> Result<Option<String>, Fout> {
    let namen = git(map, &["remote"])?;
    Ok(namen.lines().find(|n| *n == "origin").or_else(|| namen.lines().next()).map(str::to_string))
}

impl Lezer {
    pub fn lees(&mut self, map: &Path, diep: usize) -> Result<Option<Repo>, Fout> {
        let Some(plek) = hoofd(map)? else { return Ok(None) };
        let top_van_map = std::fs::canonicalize(map).is_ok_and(|m| m == plek.top);
        if !top_van_map && git_mappen(&plek.top).is_none_or(|(git_map, _)| git_map != plek.git_map) {
            return Err(Fout::new(Soort::Anders, format!("core.worktree: {}", plek.top.display())));
        }
        let nu = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let opgehaald = std::fs::metadata(plek.common.join("FETCH_HEAD"))
            .ok()
            .filter(|m| m.len() > 0)
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        self.opgehaald = opgehaald.or(self.opgehaald);

        let remote_naam = remote(map)?;
        let mut lokaal: Vec<(String, String)> = Vec::new();
        let mut op_remote: HashMap<String, String> = HashMap::new();
        let mut remote_hoofd = None;
        let kop = remote_naam.as_ref().map(|r| format!("refs/remotes/{r}/"));
        let mut vraag = vec!["for-each-ref", "--format=%(objectname) %(refname) %(symref)", "refs/heads"];
        vraag.extend(kop.as_deref());
        let refs = git(map, &vraag)?;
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

        let (worktrees, kop_h, op_branch) = lees_worktrees(map, &plek, &lokaal, self.vertrouwd)?;
        let tussen = tussenstand(&plek.git_map);
        let geparkeerd = self.lees_stash(map)?;
        let wees = geparkeerd.iter().filter(|(b, _)| !lokaal.iter().any(|(l, _)| l == *b)).map(|(b, n)| (b.clone(), *n)).collect();
        let n_hier = || wijzigingen(&plek.top).map(|w| w.len() as u32);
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
            (Some(b), _) if !lokaal.iter().any(|(l, _)| l == b) => repo.ongeboren = Some((b.clone(), n_hier()?)),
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

    fn lees_stash(&mut self, map: &Path) -> Result<HashMap<String, u32>, Fout> {
        let mut per_branch: HashMap<String, u32> = HashMap::new();
        for regel in git(map, &["stash", "list", "--format=%H %gs"])?.lines() {
            let Some((h, b)) = regel.split_once(' ').and_then(|(h, s)| Some((h, geparkeerd_bij(s)?))) else { continue };
            let n = match self.stashes.get(h) {
                Some(n) => *n,
                None => match git(map, &["stash", "show", "--include-untracked", "--name-only", h]) {
                    Ok(namen) => *self.stashes.entry(h.to_string()).or_insert((namen.lines().count() as u32).max(1)),
                    Err(_) => 1,
                },
            };
            *per_branch.entry(b.to_string()).or_default() += n;
        }
        Ok(per_branch)
    }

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

        let mut namen: Vec<&str> = lokaal.iter().map(|(n, _)| n.as_str()).collect();
        namen.sort_by_key(|n| (*n != hoofd, vast_index(n), *n));
        let mut alleen_daar: Vec<&str> = op_remote.keys().map(String::as_str).filter(|n| is_vast(n) && !hier_h.contains_key(n)).collect();
        alleen_daar.sort_by_key(|n| (*n != hoofd, vast_index(n)));
        namen.extend(alleen_daar);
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

        let mut op_lijn: Vec<[u32; 2]> = vec![[u32::MAX; 2]; aantal];
        for i in 0..namen.len() {
            for c in g.hoofdlijn(best(i)) {
                match &mut op_lijn[c as usize] {
                    [a, _] if *a == u32::MAX => *a = i as u32,
                    [_, b] if *b == u32::MAX => *b = i as u32,
                    _ => break,
                }
            }
        }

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
                let erin = |x: &Nr| g.k(*x).ouders.get(1).copied().filter(|&o| m1.heeft(o));
                if let Some(o) = g.hoofdlijn(best(c)).take_while(|&x| c_vast && !is_vast(n) && !m1.heeft(x)).find_map(|x| erin(&x)) {
                    kans.push((g.k(o).ts, c, o));
                }
            }
            kans.sort_by_key(|&(ts, ..)| std::cmp::Reverse(ts));
            let beste = kans.into_iter().find(|&(_, c, x)| {
                let (_, rand) = g.erboven(best(c), &m1, &mut m2);
                g.nieuwste(&rand, &mut m3) == Some(x)
            });
            basis_van.push(Some(beste.map_or(0, |(_, c, _)| c)));
        }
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

        struct Open {
            squash: Vec<(String, String)>,
            zelf: (String, String),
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
                    alles_erin = m == top;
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
            let van = |c: Nr| kopie_paar(c).and_then(|p| verschil.get(&p).copied());
            let kopieen = o.kopie.iter().filter(|(c, l)| van(*c).is_some_and(|v| l.iter().any(|&k| van(k) == Some(v)))).count();
            b.uniek -= kopieen as u32;
        }
        Ok(uit)
    }
}

type Worktrees = (HashMap<String, Worktree>, Option<String>, Option<String>);

fn lees_worktrees(map: &Path, plek: &Hoofd, lokaal: &[(String, String)], vertrouwd: bool) -> Result<Worktrees, Fout> {
    let mut gevonden: Vec<(String, PathBuf, bool)> = Vec::new();
    let (mut kop_h, mut op_branch) = (None, None);
    let (mut pad, mut hier, mut h) = (PathBuf::new(), false, String::new());
    for (i, blok) in git(map, &["worktree", "list", "--porcelain"])?.split("\n\n").enumerate() {
        for regel in blok.lines() {
            if let Some(p) = regel.strip_prefix("worktree ") {
                pad = if i == 0 && plek.git_map == plek.common { plek.top.clone() } else { PathBuf::from(p) };
                hier = std::fs::canonicalize(&pad).is_ok_and(|p| p == plek.top);
            } else if let Some(c) = regel.strip_prefix("HEAD ") {
                h = c.to_string();
            } else if let Some(b) = regel.strip_prefix("branch refs/heads/") {
                if hier {
                    op_branch = Some(b.to_string());
                }
                if pad.is_dir() && lokaal.iter().any(|(l, _)| l == b) {
                    gevonden.push((b.to_string(), pad.clone(), hier));
                }
            } else if regel == "detached" && hier {
                kop_h = Some(h.clone());
            }
        }
    }
    let worktrees = std::thread::scope(|s| {
        let bezig: Vec<_> = gevonden
            .into_iter()
            .map(|(b, pad, hier)| {
                s.spawn(move || {
                    if !hier && !mag_worktree(&pad, &plek.common, map, vertrouwd) {
                        return Ok(None);
                    }
                    let n = match wijzigingen(&pad) {
                        Ok(w) => w.len() as u32,
                        Err(fout) if hier => return Err(fout),
                        Err(_) => 0,
                    };
                    Ok(Some((b, Worktree { pad, hier, wijzigingen: n })))
                })
            })
            .collect();
        bezig.into_iter().filter_map(|t| t.join().ok()?.transpose()).collect::<Result<_, Fout>>()
    })?;
    Ok((worktrees, kop_h, op_branch))
}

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
            tekst.extend_from_slice(b"@@\n");
        } else {
            if regel.starts_with(b"Binary files ") {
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

pub fn wijzigingen(map: &Path) -> Result<Vec<Wijziging>, Fout> {
    let uit = draai::vraag(map, &["status", "--porcelain", "-uall", "--ignore-submodules=dirty", "-z"], Loop::tot(LEZEN))?;
    if !uit.gelukt {
        return Err(Fout::new(draai::soort(&uit.fout), uit.fout.trim()));
    }
    let tekst = String::from_utf8_lossy(&uit.uit);
    let mut delen = tekst.split('\0');
    let mut lijst = Vec::new();
    while let Some(deel) = delen.next() {
        let (Some(xy), Some(pad)) = (deel.get(..2), deel.get(3..)) else { continue };
        let was = if xy.contains(['R', 'C']) { delen.next().map(str::to_string) } else { None };
        let soort = match xy {
            "??" => 'A',
            "AD" => continue,
            "DD" | "AA" => 'U',
            _ if xy.contains('U') => 'U',
            _ if xy.contains('D') => 'D',
            _ => xy.chars().find(|c| *c != ' ').unwrap_or('M'),
        };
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
    let weg: HashSet<String> = lijst.iter().filter_map(|w| if w.uit_index { Some(w.pad.clone()) } else { w.oud.clone() }).collect();
    lijst.retain(|w| !(w.nieuw && weg.contains(&w.pad)));
    Ok(lijst)
}
