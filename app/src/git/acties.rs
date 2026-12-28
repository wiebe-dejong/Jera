use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use super::draai::{self, ACTIE, Fout, Loop, OPHALEN, Soort, doe, doe_met, lees as git, lees_rij, zoek};
use super::lezen::{git_map, remote, tussenstand};
use super::*;
use crate::{logboek, programma, taal::t};

type Uitkomst = Result<(), Fout>;

fn met_remote(map: &Path) -> Result<String, Fout> {
    remote(map)?.ok_or_else(|| Fout::new(Soort::Onbereikbaar, "no remote"))
}

pub fn haal_op(map: &Path, vertrouwd: bool) -> Uitkomst {
    if !vertrouwd {
        mag_lezen(map)?;
    }
    fetch(map, &met_remote(map)?, None)
}

fn fetch(map: &Path, remote: &str, refs: Option<&str>) -> Uitkomst {
    let zonder_hooks = ["-c", "core.hooksPath=/dev/null"];
    let doe = |args: &[&str]| draai::vraag_remote(map, &[&zonder_hooks, args].concat()).map(|_| ());
    let args: Vec<&str> = ["fetch", "-q", "--no-recurse-submodules", remote].into_iter().chain(refs).collect();
    match opnieuw_bij_slot(|| doe(&args)) {
        Err(fout) if fout.soort == Soort::Botsing => {
            doe(&["remote", "prune", remote])?;
            doe(&args)
        }
        uitkomst => uitkomst,
    }
}

pub(super) fn opnieuw_bij_slot(mut doe: impl FnMut() -> Uitkomst) -> Uitkomst {
    match doe() {
        Err(fout) if fout.soort == Soort::Slot => doe(),
        uitkomst => uitkomst,
    }
}

pub fn begin(map: &Path) -> Uitkomst {
    if zoek(map, &["config", "--get", "init.defaultBranch"])?.is_none_or(|naam| naam.is_empty()) {
        doe(map, &["init", "-q", "-b", "main"])
    } else {
        doe(map, &["init", "-q"])
    }
}

pub fn maak_branch(map: &Path) -> Uitkomst {
    let basis = format!("branch-{}", git(map, &["rev-parse", "--short", "HEAD"])?);
    let (mut naam, mut n) = (basis.clone(), 1);
    while hash_van(map, &format!("refs/heads/{naam}"))?.is_some() {
        n += 1;
        naam = format!("{basis}-{n}");
    }
    doe(map, &["switch", "-q", "-c", &naam])
}

pub fn naam_en_mail(map: &Path) -> Result<(Option<String>, Option<String>), Fout> {
    let ingesteld = zoek(map, &["config", "--get-regexp", "^(user|author)\\.(name|email)$"])?.unwrap_or_default();
    let waarde = |wat: &str| {
        ingesteld.lines().find_map(|r| r.split_once(' ').filter(|(k, v)| k.ends_with(wat) && !v.trim().is_empty()).map(|(_, v)| v.trim().to_string()))
    };
    Ok((waarde(".name"), waarde(".email")))
}

pub fn zet_naam_en_mail(map: &Path, naam: &str, mail: &str) -> Uitkomst {
    doe(map, &["config", "--global", "user.name", naam])?;
    doe(map, &["config", "--global", "user.email", mail])
}

fn heeft_hook(map: &Path, namen: &[&str]) -> bool {
    let Ok(hooks) = git(map, &["rev-parse", "--git-path", "hooks"]).map(|hooks| map.join(hooks)) else { return false };
    namen.iter().any(|n| std::fs::metadata(hooks.join(n)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

fn open_conflict(map: &Path, pad: &str) -> Result<bool, Fout> {
    let Ok(inhoud) = std::fs::read(map.join(pad)) else { return Ok(false) };
    if inhoud.split(|&b| b == b'\n').any(|r| r.starts_with(b"<<<<<<< ")) {
        return Ok(true);
    }
    let kanten = lees_rij(map, &["--literal-pathspecs", "ls-files", "-u", "-z", "--", pad])?;
    let kant = |n: &str| kanten.iter().filter_map(|r| r.split_once('\t')?.0.split_once(' ')?.1.split_once(' ')).find(|(_, k)| *k == n).map(|(h, _)| h);
    let (mijn, ander) = (kant("2"), kant("3"));
    let zonder_tekens = mijn.is_none() || ander.is_none() || inhoud.iter().take(8000).any(|b| *b == 0) || git(map, &["check-attr", "merge", "--", pad])?.ends_with(": merge: unset");
    Ok(zonder_tekens && [mijn, ander].contains(&Some(git(map, &["hash-object", "--", pad])?.as_str())))
}

fn op_branch(map: &Path, branch: &str) -> Uitkomst {
    if zoek(map, &["symbolic-ref", "-q", "HEAD"])? == Some(format!("refs/heads/{branch}")) { Ok(()) } else { Err(Fout::new(Soort::AndereBranch, "")) }
}

pub fn commit(map: &Path, branch: &str, bericht: &str, gekozen: &[Wijziging]) -> Uitkomst {
    let paden: Vec<&str> = gekozen.iter().flat_map(|w| [Some(w.pad.as_str()), w.oud.as_deref()]).flatten().collect();
    if paden.is_empty() {
        return Ok(());
    }
    for w in gekozen.iter().filter(|w| w.soort == 'U') {
        if open_conflict(map, &w.pad)? {
            return Err(Fout::new(Soort::Conflict, ""));
        }
    }
    let tussen = tussenstand(&git_map(map)?);
    if matches!(tussen, Some(Tussen::Rebase)) {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    op_branch(map, branch)?;
    let hoofdletters = gekozen.iter().any(|w| w.oud.as_ref().is_some_and(|o| o.to_lowercase() == w.pad.to_lowercase()));
    let op_schijf = |pad: &str| map.join(pad).symlink_metadata().is_ok();
    let uit_git = gekozen.iter().any(|w| (w.uit_index && op_schijf(&w.pad)) || (w.klaargezet && w.oud.as_deref().is_some_and(op_schijf)));
    let heel = tussen.is_some() || hoofdletters || uit_git || gekozen.iter().any(|w| w.soort == 'U');
    let klaargezet = |w: &Wijziging| w.klaargezet || w.soort == 'U';
    if heel && wijzigingen(map)?.iter().any(|w| klaargezet(w) && !paden.contains(&w.pad.as_str())) {
        return Err(Fout::new(Soort::Deel, ""));
    }

    let basis = ["commit", "-q", "--cleanup=whitespace", "-m", bericht];
    let nieuw: Vec<&str> = gekozen.iter().filter(|w| w.nieuw).map(|w| w.pad.as_str()).collect();
    let uitkomst = if heel {
        let oud = gekozen.iter().filter(|w| !w.klaargezet).filter_map(|w| w.oud.as_deref());
        let nu: Vec<&str> = gekozen.iter().filter(|w| !w.uit_index).map(|w| w.pad.as_str()).chain(oud).collect();
        let klaar = if nu.is_empty() { Ok(()) } else { doe_met(map, &["add", "-A"], Some(&nu)) };
        klaar.and_then(|_| doe(map, &basis))
    } else {
        let ken = if nieuw.is_empty() { Ok(()) } else { doe_met(map, &["add", "-N"], Some(&nieuw)) };
        ken.and_then(|_| doe_met(map, &basis, Some(&paden))).map(|_| index_als_commit(map))
    };
    uitkomst.map_err(|mut fout| {
        if !nieuw.is_empty() && !heel {
            let _ = doe_met(map, &["reset", "-q"], Some(&nieuw));
        }
        let van_git = matches!(fout.soort, Soort::Slot | Soort::GeenNaam | Soort::Ondertekenen | Soort::TeLang | Soort::GeenGit | Soort::Bezig | Soort::Conflict);
        let niets = ["nothing to commit", "nothing added to commit", "no changes added", "did not match any"].iter().any(|w| fout.melding.contains(w));
        if !van_git && !niets && heeft_hook(map, &["pre-commit", "prepare-commit-msg", "commit-msg"]) {
            fout.soort = Soort::Hook;
        }
        fout
    })
}

fn index_als_commit(map: &Path) {
    let args = ["diff-tree", "--root", "--no-commit-id", "--name-only", "--no-renames", "-r", "-z", "HEAD"];
    let uitkomst = lees_rij(map, &args).and_then(|rij| {
        let paden: Vec<&str> = rij.iter().map(String::as_str).collect();
        if paden.is_empty() { Ok(()) } else { doe_met(map, &["reset", "-q"], Some(&paden)) }
    });
    if let Err(fout) = uitkomst {
        draai::noteer("index na commit", &fout);
    }
}

pub fn push(map: &Path, branch: &str, nieuw: bool) -> Uitkomst {
    let remote = met_remote(map)?;
    let refs = format!("refs/heads/{branch}:refs/heads/{branch}");
    let args = ["push", "-q", "-u", &remote, &refs];
    let args: Vec<&str> = args.into_iter().filter(|a| nieuw || *a != "-u").collect();
    doe(map, &args).map_err(|mut fout| {
        if fout.soort == Soort::Anders && !fout.melding.contains("remote:") && !fout.melding.contains("fatal:") && heeft_hook(map, &["pre-push"]) {
            fout.soort = Soort::Hook;
        }
        fout
    })
}

pub fn update(root: &Path, branch: &str, map: Option<&Path>) -> Uitkomst {
    let remote = met_remote(root)?;
    let refs = format!("refs/heads/{branch}");
    fetch(root, &remote, Some(&refs))?;
    werk_bij(root, &remote, branch, map)
}

fn werk_bij(root: &Path, remote: &str, branch: &str, map: Option<&Path>) -> Uitkomst {
    let daar = format!("refs/remotes/{remote}/{branch}");
    let Some(map) = map else {
        return opnieuw_bij_slot(|| doe(root, &["fetch", "-q", "--no-recurse-submodules", ".", &format!("{daar}:refs/heads/{branch}")]));
    };
    let gegevens = git_map(map)?;
    if tussenstand(&gegevens).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    op_branch(map, branch)?;
    let basis = zoek(map, &["merge-base", "HEAD", &daar])?.unwrap_or_else(|| "HEAD".to_string());
    let nieuw = lees_rij(map, &["diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", &basis, &daar])?;
    let mut in_de_weg: Vec<&str> = nieuw.iter().map(String::as_str).filter(|p| map.join(p).symlink_metadata().is_ok()).collect();
    if !in_de_weg.is_empty() {
        let gelijk = zoek(map, &["config", "--type=bool", "--get", "core.ignorecase"])?.as_deref() == Some("true");
        let vorm = |p: &str| if gelijk { p.to_lowercase() } else { p.to_string() };
        let bekend: std::collections::HashSet<String> = lees_rij(map, &["ls-files", "-z"])?.iter().map(|p| vorm(p)).collect();
        in_de_weg.retain(|p| !bekend.contains(&vorm(p)));
    }
    if !in_de_weg.is_empty() {
        let uitleg = "untracked working tree files would be overwritten by update:";
        return Err(Fout::new(Soort::InDeWeg, format!("{uitleg}\n{}", in_de_weg.join("\n"))));
    }
    let voor = stash_kop(map)?;
    let uitkomst = doe(map, &["pull", "-q", "--rebase=merges", "--autostash", "--no-recurse-submodules", ".", &daar]);
    if tussenstand(&gegevens) == Some(Tussen::Rebase) {
        doe(map, &["rebase", "--abort"])?;
        let melding = uitkomst.err().map(|f| f.melding).unwrap_or_default();
        return Err(Fout::new(Soort::Conflict, melding));
    }
    uitkomst?;
    if stash_kop(map)? != voor {
        return Err(Fout::new(Soort::ConflictBewaard, git(map, &["status", "--short", "--ignore-submodules=dirty"]).unwrap_or_else(|fout| fout.melding)));
    }
    Ok(())
}

fn alle<T>(rij: &[T], naam: impl Fn(&T) -> &str, doe: impl Fn(&T) -> Uitkomst) -> Uitkomst {
    let mislukt: Vec<(&str, Fout)> = rij.iter().filter_map(|b| doe(b).err().map(|fout| (naam(b), fout))).collect();
    let meer = mislukt.len().saturating_sub(1);
    let Some((naam, mut fout)) = mislukt.into_iter().next() else { return Ok(()) };
    fout.bij = Some(if meer == 0 { naam.to_string() } else { format!("{naam} {}", t("en {} meer", "and {} more").replace("{}", &meer.to_string())) });
    Err(fout)
}

pub fn update_alles(root: &Path, vertrouwd: bool) -> Uitkomst {
    let remote = met_remote(root)?;
    fetch(root, &remote, None)?;
    let mut lezer = Lezer::default();
    lezer.vertrouwd = vertrouwd;
    let Some(repo) = lezer.lees(root, 1)? else { return Ok(()) };
    let bij: Vec<&Branch> = repo.branches.iter().filter(|b| b.bij_te_werken()).collect();
    alle(&bij, |b| &b.naam, |b| werk_bij(root, &remote, &b.naam, b.map.as_deref()))
}

fn hash_van(map: &Path, naam: &str) -> Result<Option<String>, Fout> {
    zoek(map, &["rev-parse", "--verify", "-q", naam])
}

fn stash_kop(map: &Path) -> Result<Option<String>, Fout> {
    hash_van(map, "refs/stash")
}

fn stashes(map: &Path) -> Result<Vec<(String, String)>, Fout> {
    let lijst = git(map, &["stash", "list", "--format=%H %gs"])?;
    Ok(lijst.lines().filter_map(|r| r.split_once(' ')).map(|(h, s)| (h.to_string(), s.to_string())).collect())
}

fn haal_weg(map: &Path, h: &str) -> Result<bool, Fout> {
    let Some(i) = stashes(map)?.iter().position(|(s, _)| s == h) else { return Ok(false) };
    doe(map, &["stash", "drop", "-q", &format!("stash@{{{i}}}")]).map(|_| true)
}

fn hernoem_stash(map: &Path, h: &str, branch: &str) {
    logboek::noteer("git", &format!("stash {h} wordt een kopie"));
    let uitkomst = haal_weg(map, h).and_then(|weg| if weg { doe(map, &["stash", "store", "-q", "-m", &format!("On {branch}: {PARKEER} conflict"), h]) } else { Ok(()) });
    if let Err(fout) = uitkomst {
        draai::noteer("stash hernoemen", &fout);
    }
}

fn zet_terug(map: &Path, h: &str, branch: &str) -> Uitkomst {
    if !stashes(map)?.iter().any(|(s, _)| s == h) {
        return Ok(());
    }
    let stand = || git(map, &["status", "--porcelain", "-uall", "--ignore-submodules=dirty"]);
    let voor = stand()?;
    let mut uitkomst = doe(map, &["stash", "apply", "-q", "--index", h]);
    if uitkomst.as_ref().is_err_and(|f| f.melding.contains("without --index")) {
        uitkomst = doe(map, &["stash", "apply", "-q", h]);
    }
    let Err(mut fout) = uitkomst else { return haal_weg(map, h).map(|_| ()) };
    if stand().is_ok_and(|nu| nu != voor) {
        hernoem_stash(map, h, branch);
        return Err(Fout::new(Soort::ConflictBewaard, fout.melding));
    }
    if fout.soort == Soort::Anders && lees_rij(map, &["ls-files", "-u", "-z"]).is_ok_and(|open| !open.is_empty()) {
        fout.soort = Soort::Conflict;
    }
    Err(fout)
}

pub fn haal_terug(map: &Path, branch: &str) -> Uitkomst {
    if tussenstand(&git_map(map)?).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    for (h, _) in stashes(map)?.iter().rev().filter(|(_, s)| geparkeerd_bij(s) == Some(branch)) {
        zet_terug(map, h, branch)?;
    }
    Ok(())
}

pub fn checkout(map: &Path, branch: &str) -> Uitkomst {
    if tussenstand(&git_map(map)?).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    let nu = zoek(map, &["symbolic-ref", "-q", "HEAD"])?.unwrap_or_default();
    let nu = nu.strip_prefix("refs/heads/").unwrap_or_default();
    let gewijzigd = !wijzigingen(map)?.is_empty();
    if nu.is_empty() && (gewijzigd || git(map, &["for-each-ref", "--count=1", "--contains=HEAD", "refs/heads", "refs/remotes", "refs/tags"])?.is_empty()) {
        return Err(Fout::new(Soort::Los, ""));
    }

    let volgt = if hash_van(map, &format!("refs/heads/{branch}"))?.is_some() { None } else { Some(format!("{}/{branch}", met_remote(map)?)) };
    let mijn_bericht = format!(": {}", parkeer_bericht(nu));
    let geparkeerd = || Ok(stashes(map)?.into_iter().filter(|(_, s)| s.ends_with(&mijn_bericht)).map(|(h, _)| h).collect::<Vec<_>>());
    let (parkeer, mijn) = if gewijzigd {
        op_branch(map, nu)?;
        let voor = geparkeerd()?;
        let parkeer = doe(map, &["stash", "push", "-q", "-u", "-m", &parkeer_bericht(nu)]);
        (parkeer, geparkeerd().map(|na| na.into_iter().find(|h| !voor.contains(h))))
    } else {
        (Ok(()), Ok(None))
    };
    if let Err(fout) = parkeer {
        if let Ok(Some(h)) = mijn {
            match wijzigingen(map) {
                Ok(lijst) if lijst.is_empty() => zet_terug(map, &h, nu)?,
                Ok(_) => hernoem_stash(map, &h, nu),
                Err(lees_fout) => draai::noteer("stand na parkeren", &lees_fout),
            }
        }
        return Err(fout);
    }
    let mijn = mijn?;
    let wissel = match &volgt {
        None => doe(map, &["switch", "-q", "--no-guess", "--no-overwrite-ignore", branch]),
        Some(daar) => doe(map, &["switch", "-q", "--no-overwrite-ignore", "-c", branch, "--track", daar]),
    };
    let Err(fout) = wissel else { return haal_terug(map, branch) };
    if op_branch(map, branch).is_ok() {
        haal_terug(map, branch)?;
        return Err(Fout::new(Soort::HookDaarna, fout.melding));
    }
    if let Some(h) = mijn.filter(|_| op_branch(map, nu).is_ok()) {
        zet_terug(map, &h, nu)?;
    }
    Err(fout)
}

pub struct Weg {
    pub naam: String,
    pub lokaal: Option<String>,
    pub op_remote: Option<String>,
}

pub fn verwijder(map: &Path, weg: &[Weg]) -> Uitkomst {
    alle(weg, |w| &w.naam, |w| verwijder_een(map, w))
}

fn verwijder_een(map: &Path, weg: &Weg) -> Uitkomst {
    let veranderd = || Err(Fout::new(Soort::Veranderd, ""));
    let naam = &weg.naam;
    let hier = format!("refs/heads/{naam}");
    if let Some(h) = &weg.lokaal {
        if hash_van(map, &hier)?.as_ref() != Some(h) {
            return veranderd();
        }
        let dubbel = git(map, &["for-each-ref", "--format=%(refname)", "refs/heads"])?.lines().any(|r| r != hier && r.to_lowercase() == hier.to_lowercase());
        if dubbel {
            return Err(Fout::new(Soort::Anders, t("er is een branch met dezelfde letters", "another branch differs only in case")));
        }
    }
    if let Some(h) = &weg.op_remote {
        let remote = met_remote(map)?;
        let daar = draai::vraag_remote(map, &["ls-remote", &remote, &hier])?;
        let daar = daar.lines().filter_map(|r| r.split_once('\t')).find(|(_, r)| *r == hier).map(|(h, _)| h.to_string());
        match daar {
            Some(d) if d != *h => return veranderd(),
            Some(_) => doe(map, &["push", "-q", &format!("--force-with-lease={hier}:{h}"), &remote, "--delete", &hier])?,
            None => doe(map, &["update-ref", "-d", &format!("refs/remotes/{remote}/{naam}")])?,
        }
    }
    if let Some(h) = &weg.lokaal {
        niet_in_gebruik(map, &hier)?;
        if let Err(fout) = doe(map, &["update-ref", "--no-deref", "-d", &hier, h]) {
            return if hash_van(map, &hier)?.as_ref() == Some(h) { Err(fout) } else { veranderd() };
        }
        if let Err(fout) = doe(map, &["config", "--remove-section", &format!("branch.{naam}")]) {
            if !fout.melding.contains("no such section") {
                draai::noteer("instellingen van een branch opruimen", &fout);
            }
        }
        logboek::noteer("git", &format!("branch verwijderd: {naam} {h}"));
    }
    Ok(())
}

fn niet_in_gebruik(map: &Path, hier: &str) -> Uitkomst {
    let zelfde = format!("{hier}:{hier}");
    doe(map, &["fetch", "-q", "--no-tags", "--no-prune", "--no-write-fetch-head", "--no-recurse-submodules", ".", &zelfde]).map_err(|fout| {
        match fout.melding.contains("refusing to fetch into") {
            true => Fout::new(Soort::Anders, t("branch is nog ergens uitgecheckt", "branch is still checked out somewhere")),
            false => fout,
        }
    })
}

pub fn gh_klaar() -> Uitkomst {
    if programma::vind("gh").is_none() {
        return Err(Fout::new(Soort::GeenGh, ""));
    }
    gh(&["auth", "status"], Loop::tot(OPHALEN))
}

fn gh(args: &[&str], loop_: Loop) -> Uitkomst {
    let mut cmd = crate::openen::gh();
    cmd.env("GH_PROMPT_DISABLED", "1").env("GIT_TERMINAL_PROMPT", "0").args(args);
    let uit = draai::draai(cmd, loop_)?;
    if uit.gelukt { Ok(()) } else { Err(Fout::new(draai::soort(&uit.fout), uit.fout.trim())) }
}

pub fn op_github(root: &Path, eigenaar: &str) -> Uitkomst {
    if programma::vind("gh").is_none() {
        return Err(Fout::new(Soort::GeenGh, ""));
    }
    let naam = format!("{eigenaar}/{}", root.file_name().unwrap_or_default().to_string_lossy());
    let bron = PathBuf::from(root).display().to_string();
    let mut args = vec!["repo", "create", &naam, "--private", "--remote", "origin", "--source", &bron];
    if hash_van(root, "HEAD")?.is_some() {
        args.push("--push");
    }
    gh(&args, Loop::tot(ACTIE))
}
