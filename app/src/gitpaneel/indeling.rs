use std::ops::Range;

use super::*;

const MEEST_LIJNEN: usize = 14;
const VANZELF_MEEST: f32 = 560.0;

#[derive(Clone, Default, PartialEq)]
pub(super) struct Staat {
    pub(super) agents: bool,
    pub(super) alles: bool,
    pub(super) open: HashSet<String>,
}

pub(super) enum Item {
    Groep { n: usize, key: String, vaag: bool },
    Los { vaag: bool, key: Option<String>, bron: Option<usize>, ruit: bool },
}

struct Rij {
    h: String,
    ts: i64,
    dag: bool,
}

pub(super) struct Lijn {
    pub(super) b: usize,
    pub(super) door: bool,
    pub(super) vast: Vec<(usize, Item)>,
    pub(super) vakken: BTreeMap<usize, Vec<Item>>,
    lees_verder: Option<Option<usize>>,
}

pub(super) struct Indeling {
    pub(super) repo: Arc<Repo>,
    pub(super) l: Vec<Lijn>,
    pub(super) lane: HashMap<String, usize>,
    rijen: Vec<Rij>,
    pub(super) rij: HashMap<String, usize>,
    pub(super) ys: Vec<f32>,
    pub(super) bodem: f32,
    pub(super) kop_h: f32,
    pub(super) breed: f32,
    pub(super) verborgen: usize,
}

pub(super) fn x(i: usize) -> f32 {
    X0 + i as f32 * LW
}

pub(super) fn agent(b: &Branch) -> bool {
    b.naam.starts_with("worktree-agent-")
}

fn kies(repo: &Repo, staat: &Staat) -> (Vec<bool>, usize) {
    let br = &repo.branches;
    let mut zicht: Vec<bool> = br.iter().map(|b| staat.agents || !agent(b)).collect();
    let mut rij: Vec<usize> = (0..br.len()).filter(|&i| zicht[i]).collect();
    if rij.len() <= MEEST_LIJNEN + 2 {
        return (zicht, 0);
    }
    let altijd = |b: &Branch| b.naam == repo.hoofd || b.vast || b.hier || b.map.is_some() || b.gewijzigd;
    let ts = |b: &Branch| b.origin.as_ref().map_or(b.ts, |o| o.ts.max(b.ts));
    rij.sort_by_key(|&i| (!altijd(&br[i]), std::cmp::Reverse(ts(&br[i]))));
    let op_naam: HashMap<&str, usize> = br.iter().enumerate().map(|(i, b)| (b.naam.as_str(), i)).collect();
    let mut kern = vec![false; br.len()];
    for (plek, &i) in rij.iter().enumerate() {
        if plek >= MEEST_LIJNEN && !altijd(&br[i]) {
            break;
        }
        let mut c = Some(i);
        while let Some(i) = c.filter(|&i| zicht[i] && !kern[i]) {
            kern[i] = true;
            c = br[i].basis.as_deref().and_then(|n| op_naam.get(n)).copied();
        }
    }
    let verborgen = rij.iter().filter(|&&i| !kern[i]).count();
    if !staat.alles {
        zicht = kern;
    }
    (zicht, verborgen)
}

fn volgorde(repo: &Repo, zicht: &[bool]) -> Vec<usize> {
    let br = &repo.branches;
    let op_naam: HashMap<&str, usize> = br.iter().enumerate().map(|(i, b)| (b.naam.as_str(), i)).collect();
    let mut kinderen: Vec<Vec<usize>> = vec![Vec::new(); br.len()];
    for (i, b) in br.iter().enumerate().filter(|(i, _)| zicht[*i]) {
        if let Some(&basis) = b.basis.as_deref().and_then(|n| op_naam.get(n)) {
            kinderen[basis].push(i);
        }
    }
    let heeft: Vec<bool> = kinderen.iter().map(|k| !k.is_empty()).collect();
    for k in &mut kinderen {
        k.sort_by_key(|&c| (!heeft[c], !br[c].vast));
    }
    let (mut uit, mut gehad) = (Vec::new(), vec![false; br.len()]);
    let mut stapel: Vec<usize> = op_naam.get(repo.hoofd.as_str()).copied().into_iter().collect();
    while let Some(i) = stapel.pop() {
        if zicht[i] && !std::mem::replace(&mut gehad[i], true) {
            uit.push(i);
            stapel.extend(kinderen[i].iter().rev());
        }
    }
    uit.extend((0..br.len()).filter(|&i| zicht[i] && !gehad[i]));
    uit
}

fn doorlopend(repo: &Repo) -> Vec<bool> {
    let br = &repo.branches;
    let op_naam: HashMap<&str, usize> = br.iter().enumerate().map(|(i, b)| (b.naam.as_str(), i)).collect();
    fn een(i: usize, br: &[Branch], op_naam: &HashMap<&str, usize>, uit: &mut Vec<Option<bool>>) -> bool {
        if let Some(door) = uit[i] {
            return door;
        }
        let b = &br[i];
        uit[i] = Some(true);
        let door = match b.basis.as_deref().and_then(|n| op_naam.get(n)) {
            None => true,
            Some(_) if b.vast => true,
            Some(&basis) => b.mb.as_ref().is_some_and(|mb| {
                b.eigen.iter().any(|c| c.ts < mb.ts) || (br[basis].mb.as_ref().is_some_and(|m| mb.ts < m.ts) && !een(basis, br, op_naam, uit))
            }),
        };
        uit[i] = Some(door);
        door
    }
    let mut uit = vec![None; br.len()];
    (0..br.len()).map(|i| een(i, br, &op_naam, &mut uit)).collect()
}

pub(super) fn straal(item: &Item) -> f32 {
    if matches!(item, Item::Los { ruit: true, .. }) { RUIT } else { PUNT }
}

fn commits(b: &Branch, door: bool) -> impl Iterator<Item = &Commit> {
    b.eigen.iter().chain(b.oud.iter().filter(move |_| door))
}

fn rijen(repo: &Repo, l: &[usize], lane: &HashMap<String, usize>, door: &[bool]) -> Vec<Rij> {
    let mut rijen: Vec<Rij> = Vec::new();
    let mut gezien: HashSet<String> = HashSet::new();
    let mut zet = |h: &str, ts: i64| {
        if gezien.insert(h.to_string()) {
            rijen.push(Rij { h: h.to_string(), ts, dag: false });
        }
    };
    let mut dagen = Dagen::default();
    dagen.zet(repo.nu);
    for &i in l {
        let (b, door) = (&repo.branches[i], door[i]);
        zet(&b.h, b.ts);
        if let Some(o) = b.origin.as_ref().filter(|o| o.behind > 0 || o.ahead > 0) {
            zet(&o.h, o.ts);
        }
        if let Some(mb) = b.mb.as_ref().filter(|_| !door) {
            zet(&mb.h, mb.ts);
        }
        if let Some(c) = commits(b, door).find(|c| door && b.basis.is_some() && c.van == b.basis) {
            zet(&c.h, c.ts);
        }
        commits(b, door).chain(b.op_origin.iter()).for_each(|c| dagen.zet(c.ts));
    }
    for b in l.iter().map(|&i| &repo.branches[i]) {
        if let Some(m) = b.merged_into.as_ref().filter(|_| b.basis.as_ref().is_some_and(|n| lane.contains_key(n))) {
            zet(&m.h, m.ts);
        }
    }
    if let Some(opgehaald) = repo.opgehaald {
        zet("fetch", opgehaald);
    }
    rijen.iter().for_each(|r| dagen.zet(r.ts));
    rijen.extend(dagen.lijst().into_iter().map(|m| Rij { h: format!("dag:{m}"), ts: m, dag: true }));
    rijen.sort_by(|a, b| a.ts.cmp(&b.ts).then(b.dag.cmp(&a.dag)));
    rijen
}

struct Rooster<'a> {
    repo: &'a Repo,
    lane: &'a HashMap<String, usize>,
    rijen: &'a [Rij],
    rij: &'a HashMap<String, usize>,
    merge_van: HashMap<&'a str, usize>,
    open: &'a HashSet<String>,
}

impl Rooster<'_> {
    fn lijn(&self, i: usize, bi: usize, door: bool) -> Lijn {
        let b = &self.repo.branches[bi];
        let kop = self.rij[&b.h];
        let mut op_rij: Vec<(usize, &Commit)> = Vec::new();
        let mut vakken: BTreeMap<usize, Vec<(&Commit, bool)>> = BTreeMap::new();
        let mut leg = |c, van: usize, tot: usize, vaag: bool| {
            let c: &Commit = c;
            if let Some(&r) = self.rij.get(&c.h) {
                if c.h != b.h && b.origin.as_ref().is_none_or(|o| c.h != o.h) {
                    op_rij.push((r, c));
                }
                return;
            }
            let q = self.rijen.partition_point(|r| r.ts <= c.ts).saturating_sub(1);
            vakken.entry(q.min(tot.saturating_sub(1)).max(van)).or_default().push((c, vaag));
        };
        if let Some(o) = b.origin.as_ref().filter(|o| o.behind > 0) {
            b.op_origin.iter().for_each(|c| leg(c, kop, self.rij[&o.h], true));
        }
        let begin = b.mb.as_ref().filter(|_| !door).map_or(0, |mb| self.rij[&mb.h]);
        commits(b, door).for_each(|c| leg(c, begin, kop, false));
        op_rij.sort_by_key(|(r, _)| *r);

        let van_ander = |c: &Commit| c.van.as_deref().filter(|v| *v != b.naam).and_then(|v| self.lane.get(v)).copied();
        let los = |c: &Commit, vaag: bool, key: Option<String>| {
            let via = van_ander(c);
            let bron = via.or_else(|| self.merge_van.get(c.h.as_str()).copied().filter(|&o| o != i));
            Item::Los { vaag, key, bron, ruit: via.is_some() }
        };
        let groepen = |lijst: Vec<(&Commit, bool)>| {
            let mut items = groepeer(&b.naam, &lijst, self.open, &|c| van_ander(c).is_some(), &los);
            items.reverse();
            items
        };
        Lijn {
            b: bi,
            door,
            vast: op_rij.into_iter().map(|(r, c)| (r, los(c, false, None))).collect(),
            vakken: vakken.into_iter().map(|(q, lijst)| (q, groepen(lijst))).collect(),
            lees_verder: (b.meer && door).then(|| {
                let oudste = commits(b, true).map(|c| c.ts).min().unwrap_or(b.ts);
                self.rijen.iter().position(|r| r.ts >= oudste)
            }),
        }
    }

    fn hoogtes(&self, lijnen: &[Lijn], boven: f32) -> (Vec<f32>, f32) {
        let mut gaps = vec![RHMIN; self.rijen.len()];
        for lijn in lijnen {
            for (&q, items) in &lijn.vakken {
                let moet = straal_op_rij(self.rijen, self.repo, lijn, q)
                    + straal_op_rij(self.rijen, self.repo, lijn, q + 1)
                    + (items.len() + 1) as f32 * RUIMTE
                    + items.iter().map(|o| 2.0 * straal(o)).sum::<f32>();
                if q + 1 < gaps.len() && gaps[q + 1] < moet {
                    gaps[q + 1] = moet;
                }
            }
        }
        let mut ys = vec![0.0; self.rijen.len()];
        let mut y = boven;
        for q in (0..self.rijen.len()).rev() {
            ys[q] = y;
            y += gaps[q];
        }
        (ys, y)
    }
}

impl Indeling {
    pub(super) fn new(repo: Arc<Repo>, staat: &Staat) -> Self {
        let br = &repo.branches;
        let (zicht, verborgen) = kies(&repo, staat);
        let l = volgorde(&repo, &zicht);
        let lane: HashMap<String, usize> = l.iter().enumerate().map(|(i, &b)| (br[b].naam.clone(), i)).collect();
        let door = doorlopend(&repo);

        let rijen = rijen(&repo, &l, &lane, &door);
        let rij: HashMap<String, usize> = rijen.iter().enumerate().map(|(i, r)| (r.h.clone(), i)).collect();
        let mut merge_van: HashMap<&str, usize> = HashMap::new();
        for (i, &b) in l.iter().enumerate() {
            if let Some(m) = &br[b].merged_into {
                merge_van.entry(&m.h).or_insert(i);
            }
        }
        let rooster = Rooster { repo: &repo, lane: &lane, rijen: &rijen, rij: &rij, merge_van, open: &staat.open };
        let lijnen: Vec<Lijn> = l.iter().enumerate().map(|(i, &b)| rooster.lijn(i, b, door[b])).collect();
        let kop_h = 16.0 + l.len() as f32 * RN;
        let (ys, bodem) = rooster.hoogtes(&lijnen, kop_h + 26.0);

        let naam_breed = |b: usize| kort(&br[b].naam).chars().count() as f32 * 12.0 * TEKEN;
        let kop = l.first().map_or(0.0, |&b| x(0) + 7.0 + naam_breed(b) + knoppen(&repo, staat, verborgen).iter().map(|(k, _)| 8.0 + knop_breedte(k)).sum::<f32>() + 8.0);
        let breed = l.iter().enumerate().map(|(i, &b)| x(i) + 7.0 + naam_breed(b) + 50.0).fold(VANZELF.max(kop), f32::max);
        Indeling { repo, l: lijnen, lane, rijen, rij, ys, bodem, kop_h, breed, verborgen }
    }

    pub(super) fn branch(&self, i: usize) -> &Branch {
        &self.repo.branches[self.l[i].b]
    }

    pub(super) fn vanzelf(&self) -> f32 {
        self.breed.min(VANZELF_MEEST)
    }

    pub(super) fn begrens(&self, schuif: f32, hh: f32) -> f32 {
        schuif.min(self.bodem - hh).max(0.0)
    }

    pub(super) fn lees_verder(&self, schuif: f32, hh: f32) -> bool {
        self.l.iter().filter_map(|l| l.lees_verder).any(|q| q.is_none_or(|q| self.ys[q] - schuif < hh))
    }

    pub(super) fn in_beeld(&self, van: f32, tot: f32) -> Range<usize> {
        let begin = self.ys.partition_point(|&y| y > tot).saturating_sub(1);
        let eind = self.ys.partition_point(|&y| y >= van);
        begin..eind.max(begin)
    }

    pub(super) fn dag(&self, q: usize) -> Option<i64> {
        Some(&self.rijen[q]).filter(|r| r.dag).map(|r| r.ts)
    }

    pub(super) fn straal_op_rij(&self, lijn: &Lijn, q: usize) -> f32 {
        straal_op_rij(&self.rijen, &self.repo, lijn, q)
    }
}

fn straal_op_rij(rijen: &[Rij], repo: &Repo, lijn: &Lijn, r: usize) -> f32 {
    let (Some(rij), b) = (rijen.get(r), &repo.branches[lijn.b]) else { return 0.0 };
    if rij.h == b.h {
        return KOP + KOP_LIJN / 2.0;
    }
    if b.origin.as_ref().is_some_and(|o| o.h == rij.h) || lijn.vast.binary_search_by_key(&r, |(q, _)| *q).is_ok() { PUNT } else { 0.0 }
}

#[derive(Default)]
struct Dagen {
    dagen: BTreeMap<i64, i64>,
}

impl Dagen {
    fn zet(&mut self, ts: i64) {
        if let Some((&m, tot)) = self.dagen.range_mut(..=ts).next_back() {
            if ts <= *tot {
                return;
            }
            if ts - m < 90_000 && middernacht(ts) == m {
                *tot = ts;
                return;
            }
        }
        let m = middernacht(ts);
        let tot = self.dagen.entry(m).or_insert(ts);
        *tot = ts.max(*tot);
    }

    fn lijst(self) -> Vec<i64> {
        self.dagen.into_keys().collect()
    }
}

fn groepeer(naam: &str, lijst: &[(&Commit, bool)], open: &HashSet<String>, merge: &dyn Fn(&Commit) -> bool, los: &dyn Fn(&Commit, bool, Option<String>) -> Item) -> Vec<Item> {
    let mut uit = Vec::new();
    let mut run: Vec<(&Commit, bool)> = Vec::new();
    let sluit = |run: &mut Vec<(&Commit, bool)>, uit: &mut Vec<Item>| {
        let Some(&(eerste, vaag)) = run.first() else { return };
        let key = format!("{naam}:{}", eerste.h);
        let veel = run.len() >= 3;
        if veel && !open.contains(&key) {
            uit.push(Item::Groep { n: run.len(), key, vaag });
            run.clear();
        } else {
            uit.extend(run.drain(..).map(|(c, vaag)| los(c, vaag, veel.then(|| key.clone()))));
        }
    };
    for &(c, vaag) in lijst {
        if merge(c) {
            sluit(&mut run, &mut uit);
            uit.push(los(c, vaag, None));
        } else {
            run.push((c, vaag));
        }
    }
    sluit(&mut run, &mut uit);
    uit
}
