use std::{collections::HashMap, path::Path};

use super::draai::{self, Fout, LEZEN, Loop};

pub const MEEST: usize = 100_000;

pub type Nr = u32;

pub struct Knoop {
    pub h: String,
    pub ts: i64,
    pub ouders: Vec<Nr>,
    pub merge: bool,
    pub pr_van: Option<String>,
    pub pr: bool,
    pub schrijver: u64,
}

#[derive(Default)]
pub struct Graaf {
    pub knopen: Vec<Knoop>,
    nrs: HashMap<String, Nr>,
    gelezen: Vec<String>,
}

#[derive(Default)]
pub struct Merk {
    ronde: u32,
    op: Vec<u32>,
}

impl Merk {
    fn begin(&mut self, n: usize) {
        self.ronde += 1;
        self.op.resize(n, 0);
    }

    pub fn heeft(&self, c: Nr) -> bool {
        self.op[c as usize] == self.ronde
    }

    fn zet(&mut self, c: Nr) -> bool {
        std::mem::replace(&mut self.op[c as usize], self.ronde) != self.ronde
    }
}

fn hash(tekst: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    tekst.hash(&mut h);
    h.finish()
}

impl Graaf {
    pub fn nr(&self, h: &str) -> Option<Nr> {
        self.nrs.get(h).copied()
    }

    pub fn k(&self, c: Nr) -> &Knoop {
        &self.knopen[c as usize]
    }

    pub fn ouder(&self, c: Nr) -> Option<Nr> {
        self.k(c).ouders.first().copied()
    }

    pub fn vul_aan(&mut self, map: &Path, eindpunten: &[&str]) -> Result<(), Fout> {
        if eindpunten.iter().all(|h| self.nrs.contains_key(*h)) {
            return Ok(());
        }
        if self.knopen.len() > 2 * MEEST || (!self.gelezen.is_empty() && self.lees_bij(map, eindpunten).is_err()) {
            *self = Graaf::default();
        }
        if self.gelezen.is_empty() {
            self.lees_bij(map, eindpunten)?;
        }
        self.gelezen = eindpunten.iter().map(|h| h.to_string()).collect();
        Ok(())
    }

    fn lees_bij(&mut self, map: &Path, eindpunten: &[&str]) -> Result<(), Fout> {
        let mut invoer: String = eindpunten.iter().map(|h| format!("{h}\n")).collect();
        for h in &self.gelezen {
            invoer += &format!("^{h}\n");
        }
        let aantal = format!("-n{MEEST}");
        let args = ["log", &aantal, "--stdin", "--format=%H%x00%ct%x00%P%x00%at %ae%x00%s%x1e"];
        let uit = draai::vraag(map, &args, Loop { invoer: Some(invoer.into_bytes()), ..Loop::tot(LEZEN) })?;
        if !uit.gelukt {
            return Err(Fout::new(draai::soort(&uit.fout), uit.fout.trim()));
        }
        let tekst = String::from_utf8_lossy(&uit.uit);
        let eerste = self.knopen.len();
        let mut ouders = Vec::new();
        for rec in tekst.split('\x1e') {
            let mut v = rec.trim_start_matches('\n').splitn(5, '\0');
            let (Some(h), Some(ts), Some(p), Some(schrijver), Some(titel)) = (v.next(), v.next(), v.next(), v.next(), v.next()) else { continue };
            if self.nrs.contains_key(h) {
                continue;
            }
            let merge = p.contains(' ');
            let pr_van = titel.strip_prefix("Merge pull request #").filter(|_| merge).and_then(|rest| {
                let (nr, rest) = rest.split_once(" from ")?;
                nr.parse::<u32>().ok()?;
                Some(rest.split_once('/').map_or(rest, |(_, b)| b).to_string())
            });
            self.nrs.insert(h.to_string(), self.knopen.len() as Nr);
            self.knopen.push(Knoop {
                h: h.to_string(),
                ts: ts.parse().unwrap_or(0),
                ouders: Vec::new(),
                merge,
                pr_van,
                pr: !merge && titel.trim_end().ends_with(')') && titel.contains("(#"),
                schrijver: hash(schrijver),
            });
            ouders.push(p);
        }
        for (i, p) in ouders.into_iter().enumerate() {
            self.knopen[eerste + i].ouders = p.split(' ').filter_map(|h| self.nr(h)).collect();
        }
        Ok(())
    }

    pub fn onder(&self, van: Nr, merk: &mut Merk) {
        merk.begin(self.knopen.len());
        self.merk_onder(&[van], merk);
    }

    fn merk_onder(&self, van: &[Nr], merk: &mut Merk) {
        let mut stapel: Vec<Nr> = van.iter().copied().filter(|&c| merk.zet(c)).collect();
        while let Some(c) = stapel.pop() {
            stapel.extend(self.k(c).ouders.iter().copied().filter(|&o| merk.zet(o)));
        }
    }

    pub fn hoofdlijn(&self, van: Nr) -> impl Iterator<Item = Nr> + '_ {
        std::iter::successors(Some(van), |&c| self.ouder(c))
    }

    pub fn erboven(&self, van: Nr, buiten: &Merk, eigen: &mut Merk) -> (Vec<Nr>, Vec<Nr>) {
        eigen.begin(self.knopen.len());
        eigen.zet(van);
        let (mut boven, mut rand, mut stapel) = (Vec::new(), Vec::new(), vec![van]);
        while let Some(c) = stapel.pop() {
            if buiten.heeft(c) {
                rand.push(c);
                continue;
            }
            boven.push(c);
            stapel.extend(self.k(c).ouders.iter().copied().filter(|&o| eigen.zet(o)));
        }
        (boven, rand)
    }

    pub fn nieuwste(&self, rand: &[Nr], merk: &mut Merk) -> Option<Nr> {
        if rand.len() < 2 {
            return rand.first().copied();
        }
        let oudste = rand.iter().map(|&c| self.k(c).ts).min()?;
        merk.begin(self.knopen.len());
        let mut stapel: Vec<Nr> = rand.iter().flat_map(|&c| self.k(c).ouders.iter().copied()).collect();
        while let Some(c) = stapel.pop() {
            if self.k(c).ts >= oudste && merk.zet(c) {
                stapel.extend(self.k(c).ouders.iter().copied());
            }
        }
        rand.iter().copied().filter(|&c| !merk.heeft(c)).max_by_key(|&c| self.k(c).ts)
    }

    pub fn basis(&self, a: Nr, b: Nr, m1: &mut Merk, m2: &mut Merk) -> Option<Nr> {
        if a == b {
            return Some(a);
        }
        self.onder(a, m1);
        let (_, rand) = self.erboven(b, m1, m2);
        self.nieuwste(&rand, m2)
    }
}
