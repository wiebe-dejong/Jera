use std::cmp::Reverse;

use super::*;

const MEEST_EIGEN: usize = 300;
const MEEST_OP_ORIGIN: usize = 40;
const MEEST_MERGES: usize = 60;
const MEEST_KOPIE: usize = 20;

struct Lijn<'a> {
    naam: &'a str,
    kop: Nr,
    origin: Option<Nr>,
    vast: bool,
    alleen_origin: bool,
}

impl Lijn<'_> {
    fn verste(&self) -> Nr {
        self.origin.unwrap_or(self.kop)
    }
}

#[derive(Default)]
struct Werk {
    basis: Option<usize>,
    aftakpunt: Option<Nr>,
    merge: Option<Nr>,
    alles_erin: bool,
    eigen: Vec<Nr>,
    uniek: usize,
    kandidaten: Kandidaten,
}

#[derive(Default)]
struct Kandidaten {
    hele_branch: Paar,
    squash: Vec<Nr>,
    kopie: Vec<(Nr, Vec<Nr>)>,
}

struct Rekenaar<'a> {
    g: &'a Graaf,
    lijnen: Vec<Lijn<'a>>,
    op_hoofdlijn: Vec<[Option<usize>; 2]>,
    onder: Merk,
    gezien: Merk,
}

impl Lezer {
    pub(super) fn lijnen(
        &mut self,
        map: &Path,
        lokaal: &[(String, String)],
        op_remote: &HashMap<String, String>,
        hoofd: &str,
        diep: usize,
    ) -> Result<Vec<Branch>, Fout> {
        let eindpunten: Vec<&str> = lokaal.iter().map(|(_, h)| h).chain(op_remote.values()).map(String::as_str).collect();
        self.graaf.vul_aan(map, &eindpunten)?;
        let lijnen = op_volgorde(&self.graaf, lokaal, op_remote, hoofd);
        let op_hoofdlijn = op_hoofdlijn(&self.graaf, &lijnen);
        let mut rekenaar = Rekenaar { g: &self.graaf, lijnen, op_hoofdlijn, onder: Merk::default(), gezien: Merk::default() };
        let bases = rekenaar.bases();
        let (mut branches, kandidaten): (Vec<_>, Vec<_>) = bases.into_iter().enumerate().map(|(i, basis)| rekenaar.branch(i, basis, diep)).unzip();
        self.herken_kopieen(map, &mut branches, kandidaten)?;
        Ok(branches)
    }

    fn herken_kopieen(&mut self, map: &Path, branches: &mut [Branch], mut kandidaten: Vec<Kandidaten>) -> Result<(), Fout> {
        let g = &self.graaf;
        let met_squash = kandidaten.iter().filter(|k| !k.squash.is_empty());
        let paren = met_squash.flat_map(|k| k.squash.iter().filter_map(|&c| met_ouder(g, c)).chain([k.hele_branch.clone()])).collect();
        vul(&mut self.paden, map, paren, false)?;

        let mut paren = Vec::new();
        for k in &mut kandidaten {
            k.squash.retain(|&c| zelfde(&self.paden, met_ouder(g, c), &k.hele_branch));
            if !k.squash.is_empty() {
                paren.push(k.hele_branch.clone());
            }
            let kopieen = k.kopie.iter().flat_map(|(c, op_basis)| op_basis.iter().chain([c]));
            paren.extend(k.squash.iter().chain(kopieen).filter_map(|&c| met_ouder(g, c)));
        }
        vul(&mut self.verschil, map, paren, true)?;

        for (b, k) in branches.iter_mut().zip(kandidaten) {
            if let Some(&squash) = k.squash.iter().find(|&&c| zelfde(&self.verschil, met_ouder(g, c), &k.hele_branch)) {
                b.merged_into = Some(punt(g, squash));
                b.alles_erin = true;
                b.uniek = b.eigen.len() as u32;
                continue;
            }
            let staat_erop = |(c, op_basis): &&(Nr, Vec<Nr>)| met_ouder(g, *c).is_some_and(|eigen| op_basis.iter().any(|&k| zelfde(&self.verschil, met_ouder(g, k), &eigen)));
            b.uniek -= k.kopie.iter().filter(staat_erop).count() as u32;
        }
        Ok(())
    }
}

fn op_volgorde<'a>(g: &Graaf, lokaal: &'a [(String, String)], op_remote: &'a HashMap<String, String>, hoofd: &str) -> Vec<Lijn<'a>> {
    let alleen_daar = op_remote.keys().filter(|n| VAST.contains(&n.as_str()) && !lokaal.iter().any(|(l, _)| l == *n));
    let mut lijnen: Vec<Lijn> = lokaal
        .iter()
        .map(|(naam, h)| (naam, Some(h)))
        .chain(alleen_daar.map(|naam| (naam, None)))
        .filter_map(|(naam, hier)| {
            let origin = op_remote.get(naam).and_then(|h| g.nr(h));
            let kop = hier.map_or(origin, |h| g.nr(h))?;
            Some(Lijn { naam, kop, origin, vast: VAST.contains(&naam.as_str()), alleen_origin: hier.is_none() })
        })
        .collect();
    let plek = |naam: &str| VAST.iter().position(|v| *v == naam).unwrap_or(VAST.len());
    lijnen.sort_by_key(|l| (l.alleen_origin, l.naam != hoofd, plek(l.naam), l.naam));
    lijnen
}

fn op_hoofdlijn(g: &Graaf, lijnen: &[Lijn]) -> Vec<[Option<usize>; 2]> {
    let mut op_hoofdlijn = vec![[None; 2]; g.knopen.len()];
    for (i, lijn) in lijnen.iter().enumerate() {
        for c in g.hoofdlijn(lijn.verste()) {
            let Some(vrij) = op_hoofdlijn[c as usize].iter_mut().find(|l| l.is_none()) else { break };
            *vrij = Some(i);
        }
    }
    op_hoofdlijn
}

fn zonder_kring(bases: &mut [Option<usize>]) {
    for i in 1..bases.len() {
        let mut gezien = HashSet::from([i]);
        let mut basis = bases[i];
        while let Some(b) = basis.filter(|&b| gezien.insert(b)) {
            basis = bases[b];
        }
        if basis == Some(i) {
            bases[i] = Some(0);
        }
    }
}

fn punt(g: &Graaf, c: Nr) -> Punt {
    Punt { h: g.k(c).h.clone(), ts: g.k(c).ts }
}

fn paar(g: &Graaf, van: Nr, naar: Nr) -> Paar {
    (g.k(van).h.clone(), g.k(naar).h.clone())
}

fn met_ouder(g: &Graaf, c: Nr) -> Option<Paar> {
    Some(paar(g, g.ouder(c)?, c))
}

fn zelfde(bekend: &HashMap<Paar, u64>, een: Option<Paar>, ander: &Paar) -> bool {
    een.and_then(|een| bekend.get(&een)).is_some_and(|som| bekend.get(ander) == Some(som))
}

impl<'a> Rekenaar<'a> {
    fn bases(&mut self) -> Vec<Option<usize>> {
        let mut gedeeld = vec![(0, None); self.g.knopen.len()];
        let mut bases: Vec<_> = (0..self.lijnen.len()).map(|i| (i > 0).then(|| self.basis(i, &mut gedeeld))).collect();
        zonder_kring(&mut bases);
        bases
    }

    fn basis(&mut self, i: usize, gedeeld: &mut [(usize, Option<Nr>)]) -> usize {
        let g = self.g;
        let lijn = &self.lijnen[i];
        g.onder(lijn.verste(), &mut self.onder);
        let mut kansen: Vec<(usize, Nr)> = Vec::new();
        for (b, ander) in self.lijnen.iter().enumerate() {
            if b == i || !(ander.vast || !lijn.vast && ander.origin.is_some()) {
                continue;
            }
            kansen.extend(self.gedeeld_met(i, ander.verste(), gedeeld).map(|c| (b, c)));
            if ander.vast && !lijn.vast {
                let ging_erin = |c: Nr| g.k(c).ouders.get(1).copied().filter(|&o| self.onder.heeft(o));
                kansen.extend(g.hoofdlijn(ander.verste()).take_while(|&c| !self.onder.heeft(c)).find_map(ging_erin).map(|c| (b, c)));
            }
        }
        kansen.sort_by_key(|&(_, c)| Reverse(g.k(c).ts));
        let is_merge_base = |&(b, c): &(usize, Nr)| {
            let (_, rand) = g.erboven(self.lijnen[b].verste(), &self.onder, &mut self.gezien);
            g.nieuwste(&rand, &mut self.gezien) == Some(c)
        };
        kansen.into_iter().find(is_merge_base).map_or(0, |(b, _)| b)
    }

    fn gedeeld_met(&self, i: usize, van: Nr, gedeeld: &mut [(usize, Option<Nr>)]) -> Option<Nr> {
        let mut pad = Vec::new();
        let mut gevonden = None;
        for c in self.g.hoofdlijn(van) {
            if self.onder.heeft(c) {
                gevonden = Some(c);
                break;
            }
            if gedeeld[c as usize].0 == i {
                gevonden = gedeeld[c as usize].1;
                break;
            }
            pad.push(c);
        }
        for c in pad {
            gedeeld[c as usize] = (i, gevonden);
        }
        gevonden
    }

    fn merge_base(&mut self, a: Nr, b: Nr) -> Option<Nr> {
        self.g.basis(a, b, &mut self.onder, &mut self.gezien)
    }

    fn erboven(&mut self, van: Nr, grens: Nr) -> Vec<Nr> {
        self.g.onder(grens, &mut self.onder);
        self.g.erboven(van, &self.onder, &mut self.gezien).0
    }

    fn hoofdlijn_tot(&mut self, van: Nr, grens: Nr) -> impl Iterator<Item = Nr> {
        self.g.onder(grens, &mut self.onder);
        self.g.hoofdlijn(van).take_while(|&c| !self.onder.heeft(c))
    }

    fn branch(&mut self, i: usize, basis: Option<usize>, diep: usize) -> (Branch, Kandidaten) {
        let g = self.g;
        let Lijn { naam, kop, origin: daar, vast, alleen_origin } = self.lijnen[i];
        let origin = daar.map(|o| self.origin(kop, o));
        let verder = daar.filter(|_| origin.as_ref().is_some_and(|o| o.behind > 0));
        let top = verder.unwrap_or(kop);
        let op_origin: Vec<Nr> = verder.map(|o| self.hoofdlijn_tot(o, kop).take(MEEST_OP_ORIGIN).collect()).unwrap_or_default();
        let werk = basis.and_then(|b| self.werk(b, kop, top)).unwrap_or_default();

        let getoond: HashSet<Nr> = werk.eigen.iter().chain(&op_origin).copied().collect();
        let tot = diep + getoond.len();
        let alles: Vec<Nr> = g.hoofdlijn(top).take(tot).collect();
        let commits = |lijst: &[Nr]| lijst.iter().map(|&c| self.commit(i, c)).collect();
        let branch = Branch {
            naam: naam.to_string(),
            h: g.k(kop).h.clone(),
            ts: g.k(kop).ts,
            vast,
            hier: false,
            gewijzigd: false,
            map: None,
            wijzigingen: 0,
            geparkeerd: 0,
            alleen_origin,
            origin,
            basis: werk.basis.map(|b| self.lijnen[b].naam.to_string()),
            mb: werk.aftakpunt.map(|c| punt(g, c)),
            merged_into: werk.merge.map(|c| punt(g, c)),
            alles_erin: werk.alles_erin,
            eigen: commits(&werk.eigen),
            op_origin: commits(&op_origin),
            oud: alles.iter().filter(|c| !getoond.contains(c) && **c != kop).map(|&c| self.commit(i, c)).collect(),
            meer: alles.len() == tot,
            uniek: werk.uniek as u32,
        };
        (branch, werk.kandidaten)
    }

    fn origin(&mut self, kop: Nr, origin: Nr) -> Origin {
        let k = self.g.k(origin);
        let (ahead, behind) = if origin == kop { (0, 0) } else { (self.erboven(kop, origin).len(), self.erboven(origin, kop).len()) };
        Origin { h: k.h.clone(), ts: k.ts, ahead: ahead as u32, behind: behind as u32 }
    }

    fn commit(&self, i: usize, c: Nr) -> Commit {
        let k = self.g.k(c);
        let via = k.ouders.get(1).and_then(|&o| self.op_hoofdlijn[o as usize].into_iter().flatten().find(|&l| l != i));
        Commit { h: k.h.clone(), ts: k.ts, van: via.map(|l| self.lijnen[l].naam.to_string()).or_else(|| k.pr_van.clone()) }
    }

    fn werk(&mut self, basis: usize, kop: Nr, top: Nr) -> Option<Werk> {
        let g = self.g;
        let op_basis = self.lijnen[basis].verste();
        let gedeeld = self.merge_base(op_basis, top)?;
        let merge = g.hoofdlijn(op_basis).filter(|&c| g.k(c).merge).take(MEEST_MERGES).find(|&c| g.k(c).ouders.get(1) == Some(&gedeeld));
        let grens = merge.and_then(|c| g.ouder(c)).and_then(|voor| self.merge_base(voor, top)).unwrap_or(gedeeld);
        let eigen: Vec<Nr> = self.hoofdlijn_tot(kop, grens).take(MEEST_EIGEN).collect();
        let onder_eigen = eigen.last().filter(|_| eigen.len() < MEEST_EIGEN).and_then(|&c| g.ouder(c));
        let mut werk = Werk { basis: Some(basis), aftakpunt: onder_eigen.or(Some(grens)), merge, alles_erin: merge.is_some() && gedeeld == top, uniek: eigen.len(), ..Werk::default() };
        if merge.is_none() {
            let los = self.zonder_merges(top, op_basis);
            werk.uniek = los.len();
            werk.kandidaten = Kandidaten {
                hele_branch: paar(g, gedeeld, top),
                squash: if eigen.is_empty() { Vec::new() } else { self.squash_kandidaten(op_basis, gedeeld) },
                kopie: self.kopie_kandidaten(los, op_basis, top),
            };
        }
        werk.eigen = eigen;
        Some(werk)
    }

    fn zonder_merges(&mut self, van: Nr, grens: Nr) -> Vec<Nr> {
        let g = self.g;
        self.erboven(van, grens).into_iter().filter(|&c| !g.k(c).merge).collect()
    }

    fn squash_kandidaten(&mut self, op_basis: Nr, gedeeld: Nr) -> Vec<Nr> {
        let g = self.g;
        self.hoofdlijn_tot(op_basis, gedeeld).filter(|&c| !g.k(c).merge).take(MEEST_MERGES).filter(|&c| g.k(c).pr).collect()
    }

    fn kopie_kandidaten(&mut self, los: Vec<Nr>, op_basis: Nr, top: Nr) -> Vec<(Nr, Vec<Nr>)> {
        if los.is_empty() {
            return Vec::new();
        }
        let g = self.g;
        let mut per_schrijver: HashMap<u64, Vec<Nr>> = HashMap::new();
        for c in self.zonder_merges(op_basis, top) {
            per_schrijver.entry(g.k(c).schrijver).or_default().push(c);
        }
        los.into_iter().filter_map(|c| Some((c, per_schrijver.get(&g.k(c).schrijver)?.iter().copied().take(MEEST_KOPIE).collect()))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_kring_valt_terug_op_de_hoofdbranch() {
        let zonder = |mut bases: Vec<Option<usize>>| {
            zonder_kring(&mut bases);
            bases
        };
        assert_eq!(zonder(vec![]), []);
        assert_eq!(zonder(vec![None, Some(0), Some(1)]), [None, Some(0), Some(1)]);
        assert_eq!(zonder(vec![None, Some(2), Some(1), Some(2)]), [None, Some(0), Some(1), Some(2)]);
        assert_eq!(zonder(vec![None, Some(2), Some(3), Some(1)]), [None, Some(0), Some(3), Some(1)]);
    }
}
