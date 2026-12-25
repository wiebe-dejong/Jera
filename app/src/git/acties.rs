//! Wat het paneel met een repo doet. Niets hier gooit werk weg: wat niet gecommit is blijft in de map of
//! in `git stash`, en een branch gaat alleen weg als hij nog precies is wat het paneel liet zien.

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use super::draai::{self, ACTIE, Fout, Loop, OPHALEN, Soort, doe, doe_met, lees as git};
use super::lezen::{git_map, remote, tussenstand};
use super::*;
use crate::{logboek, programma, taal::t};

type Uitkomst = Result<(), Fout>;

fn met_remote(map: &Path) -> Result<String, Fout> {
    remote(map).ok_or_else(|| Fout::new(Soort::Onbereikbaar, "no remote"))
}

/// Haalt op bij de remote.
pub fn haal_op(map: &Path) -> Uitkomst {
    let remote = met_remote(map)?;
    draai::vraag_remote(map, &["fetch", "-q", "--no-recurse-submodules", &remote]).map(|_| ())
}

/// Voor een commando dat ophaalt. Haalt er tegelijk iets anders op in dezelfde repo (het paneel zelf, een sessie in
/// de terminal), dan laat git één van de twee mislukken met "cannot lock ref": de ander heeft de ref dan al
/// bijgewerkt, dus nog een keer proberen lukt.
pub(super) fn opnieuw_bij_slot(mut doe: impl FnMut() -> Uitkomst) -> Uitkomst {
    match doe() {
        Err(fout) if fout.melding.contains("cannot lock ref") => doe(),
        uitkomst => uitkomst,
    }
}

/// Maakt een repo van een map.
pub fn begin(map: &Path) -> Uitkomst {
    if git(map, &["config", "--get", "init.defaultBranch"]).is_empty() {
        doe(map, &["init", "-q", "-b", "main"])
    } else {
        doe(map, &["init", "-q"])
    }
}

/// Zet losse commits, met wat er nog niet gecommit is, op een nieuwe branch.
pub fn maak_branch(map: &Path) -> Uitkomst {
    let h = git(map, &["rev-parse", "--short", "HEAD"]);
    let naam = (1..)
        .map(|n| if n == 1 { format!("branch-{h}") } else { format!("branch-{h}-{n}") })
        .find(|n| hash_van(map, &format!("refs/heads/{n}")).is_none())
        .unwrap_or_default();
    doe(map, &["switch", "-q", "-c", &naam])
}

/// De naam en het mailadres die git bij een commit zet, voor zover ingesteld.
pub fn naam_en_mail(map: &Path) -> (Option<String>, Option<String>) {
    let ingesteld = git(map, &["config", "--get-regexp", "^(user|author)\\.(name|email)$"]);
    let zoek = |wat: &str| {
        ingesteld.lines().find_map(|r| r.split_once(' ').filter(|(k, v)| k.ends_with(wat) && !v.trim().is_empty()).map(|(_, v)| v.trim().to_string()))
    };
    (zoek(".name"), zoek(".email"))
}

/// Stelt de naam en het mailadres in voor alle repo's.
pub fn zet_naam_en_mail(map: &Path, naam: &str, mail: &str) -> Uitkomst {
    doe(map, &["config", "--global", "user.name", naam])?;
    doe(map, &["config", "--global", "user.email", mail])
}

fn heeft_hook(map: &Path, namen: &[&str]) -> bool {
    let hooks = map.join(git(map, &["rev-parse", "--git-path", "hooks"]));
    namen.iter().any(|n| std::fs::metadata(hooks.join(n)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// Of er in dit bestand nog een conflict open staat.
fn open_conflict(pad: &Path) -> bool {
    std::fs::read(pad).is_ok_and(|b| b.split(|&b| b == b'\n').any(|r| r.starts_with(b"<<<<<<< ")))
}

/// Commit deze wijzigingen. Wat er niet bij staat blijft zoals het was, ook als het mislukt.
pub fn commit(map: &Path, bericht: &str, gekozen: &[Wijziging]) -> Uitkomst {
    let paden: Vec<&str> = gekozen.iter().flat_map(|w| [Some(w.pad.as_str()), w.oud.as_deref()]).flatten().collect();
    if paden.is_empty() {
        return Ok(());
    }
    if gekozen.iter().any(|w| w.soort == 'U' && open_conflict(&map.join(&w.pad))) {
        return Err(Fout::new(Soort::Conflict, ""));
    }
    let tussen = tussenstand(&git_map(map));
    if matches!(tussen, Some(Tussen::Rebase)) {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    // een merge gaat als geheel, en bij alleen andere hoofdletters kan git geen deel committen
    let hoofdletters = gekozen.iter().any(|w| w.oud.as_ref().is_some_and(|o| o.to_lowercase() == w.pad.to_lowercase()));
    let heel = tussen.is_some() || hoofdletters || gekozen.iter().any(|w| w.soort == 'U');
    let klaargezet = |w: &Wijziging| w.klaargezet || w.soort == 'U';
    if heel && wijzigingen(map)?.iter().any(|w| klaargezet(w) && !paden.contains(&w.pad.as_str())) {
        return Err(Fout::new(Soort::Deel, ""));
    }

    let basis = ["commit", "-q", "--cleanup=whitespace", "-m", bericht];
    let nieuw: Vec<&str> = gekozen.iter().filter(|w| w.nieuw).map(|w| w.pad.as_str()).collect();
    let uitkomst = if heel {
        let nu: Vec<&str> = gekozen.iter().map(|w| w.pad.as_str()).collect();
        doe_met(map, &["add", "-A"], Some(&nu)).and_then(|_| doe(map, &basis))
    } else {
        // git commit zelf de inhoud uit de map; een nieuw bestand moet het alleen eerst kennen
        let ken = if nieuw.is_empty() { Ok(()) } else { doe_met(map, &["add", "-N"], Some(&nieuw)) };
        ken.and_then(|_| doe_met(map, &basis, Some(&paden)))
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

/// Pusht een branch; een branch die nog niet op GitHub staat krijgt daar een upstream.
pub fn push(map: &Path, branch: &str, nieuw: bool) -> Uitkomst {
    let remote = met_remote(map)?;
    // voluit, want een tag kan net zo heten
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

/// Haalt binnen wat op GitHub verder is. Staat de branch uitgecheckt, dan met een rebase in die map, die bij een
/// conflict wordt teruggedraaid. Anders alleen als het zonder samenvoegen kan.
pub fn update(root: &Path, branch: &str, map: Option<&Path>) -> Uitkomst {
    let remote = met_remote(root)?;
    let refs = format!("refs/heads/{branch}");
    opnieuw_bij_slot(|| doe(root, &["fetch", "-q", "--no-recurse-submodules", &remote, &refs]))?;
    werk_bij(root, &remote, branch, map)
}

/// Werkt een branch bij met wat al opgehaald is.
fn werk_bij(root: &Path, remote: &str, branch: &str, map: Option<&Path>) -> Uitkomst {
    let daar = format!("refs/remotes/{remote}/{branch}");
    let Some(map) = map else {
        return opnieuw_bij_slot(|| doe(root, &["fetch", "-q", "--no-recurse-submodules", ".", &format!("{daar}:refs/heads/{branch}")]));
    };
    let gegevens = git_map(map);
    if tussenstand(&gegevens).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    // git schrijft zonder iets te zeggen over een genegeerd bestand heen, zoals een eigen `.env`
    let nieuw = git(map, &["diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", &format!("HEAD...{daar}")]);
    let in_de_weg: Vec<&str> = nieuw.split('\0').filter(|p| !p.is_empty() && map.join(p).symlink_metadata().is_ok()).collect();
    if !in_de_weg.is_empty() {
        let uitleg = "untracked working tree files would be overwritten by update:";
        return Err(Fout::new(Soort::InDeWeg, format!("{uitleg}\n{}", in_de_weg.join("\n"))));
    }
    let voor = stash_kop(map);
    let uitkomst = doe(map, &["pull", "-q", "--rebase=merges", "--autostash", "--no-recurse-submodules", ".", &daar]);
    if tussenstand(&gegevens) == Some(Tussen::Rebase) {
        // terug naar hoe het was, ook met wat nog niet gecommit is
        doe(map, &["rebase", "--abort"])?;
        let melding = uitkomst.err().map(|f| f.melding).unwrap_or_default();
        return Err(Fout::new(Soort::Conflict, melding));
    }
    uitkomst?;
    // gelukt, maar wat nog niet gecommit was past er niet meer op: git zegt dat alleen in woorden
    if stash_kop(map) != voor {
        return Err(Fout::new(Soort::ConflictBewaard, git(map, &["status", "--short"])));
    }
    Ok(())
}

/// Doet iets met een rij branches. Mislukt er een, dan gaat het door met de rest; de fout is de eerste die mislukte,
/// met zijn naam en hoeveel er nog meer mislukten.
fn alle<T>(rij: &[T], naam: impl Fn(&T) -> &str, doe: impl Fn(&T) -> Uitkomst) -> Uitkomst {
    let mislukt: Vec<(&str, Fout)> = rij.iter().filter_map(|b| doe(b).err().map(|fout| (naam(b), fout))).collect();
    let meer = mislukt.len().saturating_sub(1);
    let Some((naam, mut fout)) = mislukt.into_iter().next() else { return Ok(()) };
    fout.bij = Some(if meer == 0 { naam.to_string() } else { format!("{naam} {}", t("en {} meer", "and {} more").replace("{}", &meer.to_string())) });
    Err(fout)
}

/// Haalt op en werkt dan elke branch bij die `update` kan bijwerken.
pub fn update_alles(root: &Path) -> Uitkomst {
    let remote = met_remote(root)?;
    opnieuw_bij_slot(|| doe(root, &["fetch", "-q", "--no-recurse-submodules", &remote]))?;
    let Some(repo) = Lezer::default().lees(root, 1)? else { return Ok(()) };
    let bij: Vec<&Branch> = repo.branches.iter().filter(|b| b.bij_te_werken()).collect();
    alle(&bij, |b| &b.naam, |b| werk_bij(root, &remote, &b.naam, b.map.as_deref()))
}

fn hash_van(map: &Path, naam: &str) -> Option<String> {
    Some(git(map, &["rev-parse", "--verify", "-q", naam])).filter(|h| !h.is_empty())
}

/// De bovenste stash.
fn stash_kop(map: &Path) -> Option<String> {
    hash_van(map, "refs/stash")
}

/// De stashes, de nieuwste eerst: de commit en het bericht.
fn stashes(map: &Path) -> Vec<(String, String)> {
    git(map, &["stash", "list", "--format=%H %gs"]).lines().filter_map(|r| r.split_once(' ')).map(|(h, s)| (h.to_string(), s.to_string())).collect()
}

/// Geeft een stash een naam die Jera niet meer vanzelf terugzet. De inhoud blijft bewaard.
fn hernoem_stash(map: &Path, h: &str, branch: &str) {
    let Some(i) = stashes(map).iter().position(|(s, _)| s == h) else { return };
    // staat hij straks toch nergens meer, dan is hij met deze regel nog terug te halen
    logboek::noteer("git", &format!("stash {h} bewaard als kopie"));
    if doe(map, &["stash", "drop", "-q", &format!("stash@{{{i}}}")]).is_ok() {
        if let Err(fout) = doe(map, &["stash", "store", "-q", "-m", &format!("On {branch}{PARKEER} conflict"), h]) {
            draai::noteer("stash store", &fout);
        }
    }
}

/// Zet één stash terug, ook wat al klaargezet was. Past hij niet, dan blijft hij bewaard.
fn zet_terug(map: &Path, h: &str, branch: &str) -> Uitkomst {
    let pop = |index: bool| {
        let Some(i) = stashes(map).iter().position(|(s, _)| s == h) else { return Ok(()) };
        let plek = format!("stash@{{{i}}}");
        let args: &[&str] = if index { &["stash", "pop", "-q", "--index", &plek] } else { &["stash", "pop", "-q", &plek] };
        doe(map, args)
    };
    let stand = || git(map, &["status", "--porcelain", "-uall"]);
    let voor = stand();
    let mut uitkomst = pop(true);
    if uitkomst.as_ref().is_err_and(|f| f.melding.contains("without --index")) {
        uitkomst = pop(false);
    }
    let Err(fout) = uitkomst else { return Ok(()) };
    if stand() == voor {
        return Err(fout);
    }
    // een deel staat er al, met de conflicten erin; nog een keer terugzetten zou het dubbel doen
    hernoem_stash(map, h, branch);
    Err(Fout::new(Soort::ConflictBewaard, fout.melding))
}

/// Zet terug wat bij een branch geparkeerd staat, het oudste eerst.
pub fn haal_terug(map: &Path, branch: &str) -> Uitkomst {
    if tussenstand(&git_map(map)).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    for (h, _) in stashes(map).iter().rev().filter(|(_, s)| geparkeerd_bij(s) == Some(branch)) {
        zet_terug(map, h, branch)?;
    }
    Ok(())
}

/// Zet de map op een andere branch. Wat in de map niet gecommit is, blijft geparkeerd bij zijn branch;
/// wat bij de nieuwe branch geparkeerd stond, komt terug.
pub fn checkout(map: &Path, branch: &str) -> Uitkomst {
    if tussenstand(&git_map(map)).is_some() {
        return Err(Fout::new(Soort::Bezig, ""));
    }
    let nu = git(map, &["symbolic-ref", "-q", "HEAD"]);
    let nu = nu.strip_prefix("refs/heads/").unwrap_or_default();
    let gewijzigd = !wijzigingen(map)?.is_empty();
    // zonder branch is er niets om bij te parkeren, en verdwijnt een losse commit uit beeld
    if nu.is_empty() && (gewijzigd || !git(map, &["rev-list", "-n1", "HEAD", "--not", "--branches", "--remotes", "--tags"]).is_empty()) {
        return Err(Fout::new(Soort::Los, ""));
    }

    let voor = stash_kop(map);
    let parkeer = if gewijzigd { doe(map, &["stash", "push", "-q", "-u", "-m", "jera"]) } else { Ok(()) };
    let mijn = stash_kop(map).filter(|h| Some(h) != voor.as_ref());
    if let Err(fout) = parkeer {
        // halverwege mislukt: staat er al een kopie, dan de map weer zoals hij was
        if let Some(h) = mijn {
            if wijzigingen(map)?.is_empty() {
                zet_terug(map, &h, nu)?;
            } else {
                hernoem_stash(map, &h, nu);
            }
        }
        return Err(fout);
    }
    let wissel = if hash_van(map, &format!("refs/heads/{branch}")).is_some() {
        doe(map, &["switch", "-q", "--no-guess", "--no-overwrite-ignore", branch])
    } else {
        met_remote(map).and_then(|r| doe(map, &["switch", "-q", "--no-overwrite-ignore", "-c", branch, "--track", &format!("{r}/{branch}")]))
    };
    if let Err(fout) = wissel {
        if let Some(h) = mijn {
            zet_terug(map, &h, nu)?;
        }
        return Err(fout);
    }
    haal_terug(map, branch)
}

/// Een branch die weg mag, met de commit waar hij hier en op GitHub op stond toen het paneel hem liet zien.
pub struct Weg {
    pub naam: String,
    pub lokaal: Option<String>,
    pub op_remote: Option<String>,
}

/// Verwijdert gemergde branches, hier en op GitHub.
pub fn verwijder(map: &Path, weg: &[Weg]) -> Uitkomst {
    alle(weg, |w| &w.naam, |w| verwijder_een(map, w))
}

fn verwijder_een(map: &Path, weg: &Weg) -> Uitkomst {
    let veranderd = || Err(Fout::new(Soort::Veranderd, ""));
    let naam = &weg.naam;
    let hier = format!("refs/heads/{naam}");
    if let Some(h) = &weg.lokaal {
        if hash_van(map, &hier).as_ref() != Some(h) {
            return veranderd();
        }
        // op een schijf zonder verschil tussen hoofdletters kan `Feat` het bestand van `feat` zijn
        let dubbel = git(map, &["for-each-ref", "--format=%(refname)", "refs/heads"]).lines().any(|r| r != hier && r.to_lowercase() == hier.to_lowercase());
        if dubbel {
            return Err(Fout::new(Soort::Anders, t("er is een branch met dezelfde letters", "another branch differs only in case")));
        }
    }
    // eerst op GitHub: mislukt dat, dan staat hier alles nog
    if let Some(h) = &weg.op_remote {
        let remote = met_remote(map)?;
        let daar = draai::vraag_remote(map, &["ls-remote", &remote, &hier])?;
        let daar = daar.lines().filter_map(|r| r.split_once('\t')).find(|(_, r)| *r == hier).map(|(h, _)| h.to_string());
        match daar {
            Some(d) if d != *h => return veranderd(),
            Some(_) => doe(map, &["push", "-q", &remote, "--delete", &hier])?,
            // GitHub haalde hem zelf al weg na de merge
            None => doe(map, &["update-ref", "-d", &format!("refs/remotes/{remote}/{naam}")])?,
        }
    }
    if let Some(h) = &weg.lokaal {
        // -D: een squash-merge ziet git niet als gemerged
        doe(map, &["branch", "-q", "-D", "--", naam])?;
        // zo is hij terug te halen: git branch <naam> <commit>
        logboek::noteer("git", &format!("branch verwijderd: {naam} {h}"));
    }
    Ok(())
}

/// Of `gh` er is en ingelogd is.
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

/// Maakt een privé repo op GitHub bij deze eigenaar en zet de code erop.
pub fn op_github(root: &Path, eigenaar: &str) -> Uitkomst {
    if programma::vind("gh").is_none() {
        return Err(Fout::new(Soort::GeenGh, ""));
    }
    let naam = format!("{eigenaar}/{}", root.file_name().unwrap_or_default().to_string_lossy());
    let bron = PathBuf::from(root).display().to_string();
    let mut args = vec!["repo", "create", &naam, "--private", "--remote", "origin", "--source", &bron];
    if hash_van(root, "HEAD").is_some() {
        args.push("--push");
    }
    gh(&args, Loop::tot(ACTIE))
}
