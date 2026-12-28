use std::{path::PathBuf, sync::Arc};

mod acties;
mod bericht;
pub(crate) mod draai;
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

const VAST: [&str; 6] = ["main", "master", "staging", "develop", "development", "acceptatie"];

pub const DIEP: usize = 150;

const PARKEER: &str = "jera";

fn parkeer_bericht(branch: &str) -> String {
    format!("{PARKEER} refs/heads/{branch}")
}

fn geparkeerd_bij(bericht: &str) -> Option<&str> {
    let (branch_van_git, eigen) = bericht.strip_prefix("On ")?.split_once(": ")?;
    match eigen.strip_prefix(PARKEER)? {
        "" => Some(branch_van_git),
        rest => rest.strip_prefix(" refs/heads/"),
    }
}

#[derive(Clone)]
pub struct Commit {
    pub h: String,
    pub ts: i64,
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
    pub hier: bool,
    pub gewijzigd: bool,
    pub map: Option<PathBuf>,
    pub wijzigingen: u32,
    pub geparkeerd: u32,
    pub alleen_origin: bool,
    pub origin: Option<Origin>,
    pub basis: Option<String>,
    pub mb: Option<Punt>,
    pub merged_into: Option<Punt>,
    pub alles_erin: bool,
    pub eigen: Arc<[Commit]>,
    pub op_origin: Arc<[Commit]>,
    pub oud: Arc<[Commit]>,
    pub meer: bool,
    pub uniek: u32,
}

impl Branch {
    pub fn bij_te_werken(&self) -> bool {
        self.origin.as_ref().is_some_and(|o| o.behind > 0 && (o.ahead == 0 || self.map.is_some()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tussen {
    Merge,
    Rebase,
    Anders,
}

pub struct Repo {
    pub nu: i64,
    pub opgehaald: Option<i64>,
    pub hoofd: String,
    pub branches: Vec<Branch>,
    pub top: PathBuf,
    pub remote: Option<String>,
    pub los: Option<String>,
    pub ongeboren: Option<(String, u32)>,
    pub tussen: Option<Tussen>,
    pub wees: Vec<(String, u32)>,
}

#[derive(Clone, Debug)]
pub struct Wijziging {
    pub soort: char,
    pub pad: String,
    pub oud: Option<String>,
    pub nieuw: bool,
    pub klaargezet: bool,
    pub uit_index: bool,
}
