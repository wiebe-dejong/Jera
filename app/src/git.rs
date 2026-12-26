//! De branches van een repo, voor het git-paneel, en wat het paneel ermee doet:
//! commit, push, update, checkout en verwijderen, per branch.
//! Zonder `gh`: de branch van een PR staat in de merge-commit.
//!
//! `draai` start git en leest zijn fouten, `graaf` houdt de commits in het geheugen, `lezen` maakt er
//! branches van, `acties` verandert iets `bericht` vraagt Claude om een commitbericht en `vertrouw`
//! zegt of een repo vanzelf gelezen mag worden.

use std::{path::PathBuf, sync::Arc};

mod acties;
mod bericht;
mod draai;
mod graaf;
mod lezen;
#[cfg(test)]
pub(crate) mod proef;
#[cfg(test)]
mod tests;
mod vertrouw;

pub use acties::*;
pub use bericht::bericht;
pub use draai::{Fout, Soort, noteer};
pub use graaf::MEEST;
pub use lezen::{Lezer, wijzigingen};
pub use vertrouw::mag_lezen;

/// Branches die blijven bestaan. De eerste die er is, is de hoofdbranch.
const VAST: [&str; 6] = ["main", "master", "staging", "develop", "development", "acceptatie"];

/// Zoveel oudere commits leest `lees` per branch. Het paneel leest er meer als ik verder naar beneden scroll.
pub const DIEP: usize = 150;

/// Het bericht waarmee Jera wijzigingen bij een checkout parkeert: `git stash` maakt er "On branch: jera" van.
const PARKEER: &str = ": jera";

/// De branch waar deze stash bij hoort, als Jera hem parkeerde.
fn geparkeerd_bij(bericht: &str) -> Option<&str> {
    bericht.strip_prefix("On ")?.strip_suffix(PARKEER)
}

#[derive(Clone)]
pub struct Commit {
    pub h: String,
    pub ts: i64,
    /// De branch waar een merge vandaan kwam.
    pub van: Option<String>,
}

#[derive(Clone)]
pub struct Punt {
    pub h: String,
    pub ts: i64,
}

#[derive(Clone)]
pub struct Origin {
    pub h: String,
    pub ts: i64,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Clone)]
pub struct Branch {
    pub naam: String,
    pub h: String,
    pub ts: i64,
    pub vast: bool,
    /// De worktree van deze branch is de map van de tab.
    pub hier: bool,
    /// De worktree van deze branch heeft wijzigingen, of Jera parkeerde ze bij een checkout.
    pub gewijzigd: bool,
    /// Waar de branch uitgecheckt staat: de map van de tab of een andere worktree.
    pub map: Option<PathBuf>,
    /// Hoeveel bestanden in die map nog niet gecommit zijn, nieuwe bestanden meegeteld.
    pub wijzigingen: u32,
    /// Hoeveel bestanden Jera bij een checkout bij deze branch parkeerde.
    pub geparkeerd: u32,
    pub alleen_origin: bool,
    pub origin: Option<Origin>,
    pub basis: Option<String>,
    /// Het aftakpunt: de commit waar de branch zijn basis verliet.
    pub mb: Option<Punt>,
    pub merged_into: Option<Punt>,
    /// Alles van deze branch staat ook op zijn basis. Kwam er na de merge nog iets bij, dan niet.
    pub alles_erin: bool,
    // Gedeeld met de `Lezer`: in een grote repo zijn dit tienduizenden commits.
    pub eigen: Arc<[Commit]>,
    pub op_origin: Arc<[Commit]>,
    pub oud: Arc<[Commit]>,
    /// Onder `oud` staan nog oudere commits, die niet gelezen zijn.
    pub meer: bool,
    pub uniek: u32,
}

impl Branch {
    /// Of `update` deze branch kan bijwerken: op GitHub verder, en lokaal niet ook verder tenzij hij ergens
    /// uitgecheckt staat, want beide kanten verder kan alleen met een rebase in zijn map.
    pub fn bij_te_werken(&self) -> bool {
        self.origin.as_ref().is_some_and(|o| o.behind > 0 && (o.ahead == 0 || self.map.is_some()))
    }
}

/// Wat er in de map loopt en eerst af moet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tussen {
    Merge,
    Rebase,
    /// Een cherry-pick, revert of bisect.
    Anders,
}

pub struct Repo {
    pub nu: i64,
    pub opgehaald: Option<i64>,
    pub hoofd: String,
    /// Leeg zolang er nog geen commits zijn.
    pub branches: Vec<Branch>,
    /// De hoofdmap van de bestanden.
    pub top: PathBuf,
    pub remote: Option<String>,
    /// De map staat op een commit, niet op een branch.
    pub los: Option<String>,
    /// De map staat op een branch die pas bij de eerste commit ontstaat, met hoeveel bestanden er klaarliggen.
    pub ongeboren: Option<(String, u32)>,
    pub tussen: Option<Tussen>,
    /// Geparkeerd bij een branch die er niet meer is, met het aantal bestanden.
    pub wees: Vec<(String, u32)>,
}

/// Een bestand dat nog niet gecommit is.
#[derive(Clone, Debug)]
pub struct Wijziging {
    /// M gewijzigd, A nieuw, D verwijderd, R hernoemd, U in conflict.
    pub soort: char,
    /// Het pad vanaf de hoofdmap.
    pub pad: String,
    /// Bij een hernoemd bestand: hoe het heette.
    pub oud: Option<String>,
    /// Git kent het bestand nog niet.
    pub nieuw: bool,
    /// Er staat al iets van klaar met `git add`.
    pub klaargezet: bool,
    /// Al verwijderd in de index, met `git rm`. Na `git rm --cached` staat het nog wel op schijf.
    pub uit_index: bool,
}
