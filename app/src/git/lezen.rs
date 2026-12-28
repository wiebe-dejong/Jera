use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use super::draai::{self, Fout, LEZEN, Loop, Soort, lees as git};
use super::graaf::{Graaf, Merk, Nr};
use super::vertrouw::{git_mappen, mag_worktree};
use super::*;

mod lijnen;

type Paar = (String, String);

#[derive(Default)]
pub struct Lezer {
    pub vertrouwd: bool,
    graaf: Graaf,
    verschil: HashMap<Paar, u64>,
    paden: HashMap<Paar, u64>,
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

fn laatst_opgehaald(common: &Path) -> Option<i64> {
    let gegevens = std::fs::metadata(common.join("FETCH_HEAD")).ok().filter(|m| m.len() > 0)?;
    let sinds = gegevens.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some(sinds.as_secs() as i64)
}

struct Refs {
    tekst: String,
    kop: Option<String>,
    lokaal: Vec<(String, String)>,
    op_remote: HashMap<String, String>,
    remote_hoofd: Option<String>,
}

impl Refs {
    fn lees(map: &Path, remote: Option<&str>) -> Result<Self, Fout> {
        let kop = remote.map(|r| format!("refs/remotes/{r}/"));
        let mut vraag = vec!["for-each-ref", "--format=%(objectname) %(refname) %(symref)", "refs/heads"];
        vraag.extend(kop.as_deref());
        let tekst = git(map, &vraag)?;
        let op_remote_naam = |ref_: &str| ref_.strip_prefix(kop.as_deref()?).map(str::to_string);
        let (mut lokaal, mut op_remote, mut remote_hoofd) = (Vec::new(), HashMap::new(), None);
        for regel in tekst.lines() {
            let mut v = regel.splitn(3, ' ');
            let (Some(h), Some(ref_), sym) = (v.next(), v.next(), v.next().unwrap_or("")) else { continue };
            if let Some(naam) = ref_.strip_prefix("refs/heads/") {
                lokaal.push((naam.to_string(), h.to_string()));
            } else if let Some(naam) = op_remote_naam(ref_) {
                if naam == "HEAD" {
                    remote_hoofd = op_remote_naam(sym);
                } else {
                    op_remote.insert(naam, h.to_string());
                }
            }
        }
        Ok(Self { tekst, kop, lokaal, op_remote, remote_hoofd })
    }

    fn heeft(&self, naam: &str) -> bool {
        self.lokaal.iter().any(|(l, _)| l == naam)
    }

    fn hoofdbranch(&self) -> Option<String> {
        VAST.iter()
            .find(|n| self.heeft(n))
            .map(|n| n.to_string())
            .or_else(|| self.remote_hoofd.clone().filter(|n| self.heeft(n)))
            .or_else(|| self.lokaal.first().map(|(l, _)| l.clone()))
            .or_else(|| VAST.iter().find(|n| self.op_remote.contains_key(**n)).map(|n| n.to_string()))
    }
}

impl Lezer {
    pub fn lees(&mut self, map: &Path, diep: usize) -> Result<Option<Repo>, Fout> {
        let Some(plek) = hoofd(map)? else { return Ok(None) };
        let top_van_map = std::fs::canonicalize(map).is_ok_and(|m| m == plek.top);
        if !top_van_map && git_mappen(&plek.top).is_none_or(|(git_map, _)| git_map != plek.git_map) {
            return Err(Fout::new(Soort::Anders, format!("core.worktree: {}", plek.top.display())));
        }
        let nu = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        self.opgehaald = laatst_opgehaald(&plek.common).or(self.opgehaald);
        let remote = remote(map)?;
        let refs = Refs::lees(map, remote.as_deref())?;
        let eindpunten: Vec<&str> = refs.lokaal.iter().map(|(_, h)| h).chain(refs.op_remote.values()).map(String::as_str).collect();
        let vertrouwd = self.vertrouwd;
        let (gelezen, bomen) = std::thread::scope(|s| {
            let bomen = s.spawn(|| lees_worktrees(map, &plek, &refs.lokaal, vertrouwd));
            (self.graaf.vul_aan(map, &eindpunten), bomen.join().unwrap())
        });
        let (worktrees, kop_h, op_branch) = bomen?;
        gelezen?;
        let tussen = tussenstand(&plek.git_map);
        let geparkeerd = self.lees_stash(map)?;
        let wees = geparkeerd.iter().filter(|(b, _)| !refs.heeft(b)).map(|(b, n)| (b.clone(), *n)).collect();
        let mut repo = Repo {
            nu,
            opgehaald: self.opgehaald,
            hoofd: String::new(),
            branches: Vec::new(),
            top: plek.top.clone(),
            remote,
            los: None,
            ongeboren: None,
            tussen,
            wees,
        };
        match (&op_branch, &kop_h) {
            (Some(b), _) if !refs.heeft(b) => repo.ongeboren = Some((b.clone(), wijzigingen(&plek.top)?.len() as u32)),
            (None, Some(h)) => repo.los = Some(h.clone()),
            _ => {}
        }

        let Some(hoofd) = refs.hoofdbranch() else { return Ok(Some(repo)) };
        let sleutel = format!("{diep} {hoofd} {:?}\n{}", refs.kop, refs.tekst);
        let mut branches = match self.vorige.take() {
            Some((oud, branches)) if oud == sleutel => branches,
            _ => self.lijnen(map, &refs.lokaal, &refs.op_remote, &hoofd, diep)?,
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

fn vul(bekend: &mut HashMap<Paar, u64>, map: &Path, paren: Vec<Paar>, inhoud: bool) -> Result<(), Fout> {
    let mut gezien = HashSet::new();
    let nieuw: Vec<Paar> = paren.into_iter().filter(|p| !bekend.contains_key(p) && gezien.insert(p.clone())).collect();
    if nieuw.is_empty() {
        return Ok(());
    }
    let invoer: String = nieuw.iter().map(|(van, naar)| format!("{naar} {van}\n")).collect();
    let soort: &[&str] = if inhoud { &["-p", "--full-index", "--no-ext-diff", "--no-textconv", "--no-color", "--src-prefix=a/", "--dst-prefix=b/"] } else { &["--name-only"] };
    let args: Vec<&str> = ["diff-tree", "--stdin", "-r", "--no-renames", "--always", "--format=%x01%H"].iter().chain(soort).copied().collect();
    let uit = draai::vraag(map, &args, Loop { invoer: Some(invoer.into_bytes()), ..Loop::tot(LEZEN) })?;
    let mut paren = nieuw.into_iter().peekable();
    let mut nu: Option<(Paar, Vec<u8>)> = None;
    let mut laatste_index: &[u8] = b"";
    let sluit = |nu: Option<(Paar, Vec<u8>)>, bekend: &mut HashMap<_, _>| {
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
