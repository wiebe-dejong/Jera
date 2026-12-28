use std::{os::unix::fs::PermissionsExt, path::Path};

use super::acties::opnieuw_bij_slot;
use super::proef::*;
use super::*;

fn kies(map: &Path, paden: &[&str]) -> Vec<Wijziging> {
    let gekozen: Vec<_> = wijzigingen(map).unwrap().into_iter().filter(|w| paden.contains(&w.pad.as_str())).collect();
    assert_eq!(gekozen.len(), paden.len(), "{:?}", staat(map));
    gekozen
}

fn hook(map: &Path, naam: &str, tekst: &str) {
    let pad = map.join(".git/hooks").join(naam);
    schrijf(map, &format!(".git/hooks/{naam}"), &format!("#!/bin/sh\n{tekst}\n"));
    std::fs::set_permissions(pad, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn stashes(map: &Path) -> String {
    g(map, &["stash", "list", "--format=%gs"])
}

fn weg_met(r: &Repo, naam: &str) -> Vec<Weg> {
    let b = branch(r, naam);
    vec![Weg { naam: naam.into(), lokaal: Some(b.h.clone()), op_remote: b.origin.as_ref().map(|o| o.h.clone()) }]
}

#[test]
fn checkout_parkeert_wijzigingen_bij_hun_branch() {
    let map = repo("parkeer");
    g(&map, &["branch", "feat/x"]);
    schrijf(&map, "a.txt", "a\nwip\n");
    schrijf(&map, "nieuw.txt", "n\n");
    assert_eq!(branch(&lees(&map), "main").wijzigingen, 2);

    checkout(&map, "feat/x").unwrap();
    assert_eq!(inhoud(&map, "a.txt"), "a\n");
    assert!(!map.join("nieuw.txt").exists());
    let r = lees(&map);
    assert_eq!((branch(&r, "main").geparkeerd, branch(&r, "main").wijzigingen), (2, 0));
    assert!(branch(&r, "feat/x").hier && !branch(&r, "feat/x").gewijzigd);

    checkout(&map, "main").unwrap();
    assert_eq!(inhoud(&map, "a.txt"), "a\nwip\n");
    assert!(map.join("nieuw.txt").exists());
    let r = lees(&map);
    assert_eq!((branch(&r, "main").geparkeerd, branch(&r, "main").wijzigingen), (0, 2));
    weg(&map);
}

#[test]
fn checkout_houdt_wat_klaargezet_was() {
    let map = repo("index");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "klaargezet\n");
    g(&map, &["add", "a.txt"]);
    schrijf(&map, "a.txt", "verder\n");
    checkout(&map, "x").unwrap();
    checkout(&map, "main").unwrap();
    assert_eq!(inhoud(&map, "a.txt"), "verder\n");
    assert_eq!(g(&map, &["show", ":a.txt"]), "klaargezet");
    weg(&map);
}

#[test]
fn checkout_die_niet_lukt_laat_alles_staan() {
    let map = repo("wissel");
    schrijf(&map, "a.txt", "wip\n");
    schrijf(&map, "nieuw.txt", "n\n");
    assert!(checkout(&map, "bestaat-niet").is_err());
    assert_eq!(staat(&map), ["M a.txt", "A nieuw.txt"]);
    assert_eq!(stashes(&map), "");

    g(&map, &["stash", "-q", "-u"]);
    g(&map, &["switch", "-q", "-c", "x"]);
    schrijf(&map, "bouw", "van x\n");
    commit_pad(&map, "bouw", &["bouw"]);
    g(&map, &["switch", "-q", "main"]);
    g(&map, &["stash", "pop", "-q"]);
    std::fs::create_dir(map.join("bouw")).unwrap();
    schrijf(&map, "bouw/eigen", "van mij\n");
    schrijf(&map, ".git/info/exclude", "bouw/\n");
    assert!(checkout(&map, "x").is_err());
    assert_eq!((inhoud(&map, "a.txt"), inhoud(&map, "nieuw.txt"), inhoud(&map, "bouw/eigen")), ("wip\n".into(), "n\n".into(), "van mij\n".into()));
    assert_eq!(stashes(&map), "");
    weg(&map);
}

#[test]
fn terugzetten_met_een_conflict_bewaart_een_kopie() {
    let map = repo("terug");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "wip\n");
    schrijf(&map, "nieuw.txt", "van mij\n");
    checkout(&map, "x").unwrap();
    let boom = map.with_extension("ander");
    let _ = std::fs::remove_dir_all(&boom);
    g(&map, &["worktree", "add", "-q", boom.to_str().unwrap(), "main"]);
    schrijf(&boom, "a.txt", "ander\n");
    commit_pad(&boom, "ander", &["a.txt"]);
    g(&map, &["worktree", "remove", "--force", boom.to_str().unwrap()]);

    let fout = checkout(&map, "main").unwrap_err();
    assert_eq!(fout.soort, Soort::ConflictBewaard);
    assert!(inhoud(&map, "a.txt").contains("wip") && inhoud(&map, "a.txt").contains("ander"));
    assert_eq!(stashes(&map), "On main: jera conflict");
    assert_eq!(g(&map, &["show", "stash@{0}:a.txt"]), "wip");
    let r = lees(&map);
    assert_eq!(branch(&r, "main").geparkeerd, 0);
    assert!(checkout(&map, "x").is_err());
    assert_eq!(commit(&map, "main", "half", &kies(&map, &["a.txt"])).unwrap_err().soort, Soort::Conflict);
    assert_eq!(stashes(&map), "On main: jera conflict");
    weg(&map);
}

#[test]
fn terugzetten_over_een_bestand_dat_er_al_is() {
    let map = repo("bestaat");
    g(&map, &["branch", "x"]);
    schrijf(&map, "nieuw.txt", "van mij\n");
    checkout(&map, "x").unwrap();
    g(&map, &["switch", "-q", "main"]);
    schrijf(&map, "nieuw.txt", "van de branch\n");
    commit_pad(&map, "nieuw", &["nieuw.txt"]);
    g(&map, &["switch", "-q", "x"]);
    assert!(checkout(&map, "main").is_err());
    assert_eq!(inhoud(&map, "nieuw.txt"), "van de branch\n");
    assert!(stashes(&map).starts_with("On main: jera"));
    assert_eq!(g(&map, &["show", "stash@{0}^3:nieuw.txt"]), "van mij");
    weg(&map);
}

#[test]
fn geparkeerd_is_ook_los_terug_te_halen() {
    let map = repo("los-terug");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "wip\n");
    checkout(&map, "x").unwrap();
    g(&map, &["switch", "-q", "main"]);
    g(&map, &["branch", "-m", "main", "hoofd"]);
    let r = lees(&map);
    assert_eq!(r.wees, [("main".to_string(), 1)]);
    haal_terug(&map, "main").unwrap();
    assert_eq!(inhoud(&map, "a.txt"), "wip\n");
    assert_eq!(stashes(&map), "");
    weg(&map);
}

#[test]
fn checkout_vanaf_een_losse_commit() {
    let map = repo("detached");
    g(&map, &["switch", "-q", "--detach"]);
    let r = lees(&map);
    assert_eq!(r.los.as_deref(), Some(g(&map, &["rev-parse", "HEAD"]).as_str()));
    checkout(&map, "main").unwrap();
    g(&map, &["switch", "-q", "--detach"]);
    schrijf(&map, "a.txt", "los\n");
    assert_eq!(checkout(&map, "main").unwrap_err().soort, Soort::Los);
    commit_pad(&map, "los", &["a.txt"]);
    assert_eq!(checkout(&map, "main").unwrap_err().soort, Soort::Los);
    maak_branch(&map).unwrap();
    let r = lees(&map);
    assert!(r.los.is_none() && r.branches.iter().any(|b| b.hier && b.naam.starts_with("branch-")));
    checkout(&map, "main").unwrap();
    weg(&map);
}

#[test]
fn checkout_van_een_branch_die_alleen_op_origin_staat() {
    let (werk, ander) = met_origin("alleen");
    g(&ander, &["push", "-q", "origin", "main:refs/heads/staging"]);
    haal_op(&werk, false).unwrap();
    assert!(branch(&lees(&werk), "staging").alleen_origin);
    checkout(&werk, "staging").unwrap();
    let r = lees(&werk);
    assert!(branch(&r, "staging").hier && !branch(&r, "staging").alleen_origin);
    weg(&werk);
}

#[test]
fn geen_checkout_en_geen_halve_commit_tijdens_een_merge() {
    let map = repo("merge");
    g(&map, &["switch", "-q", "-c", "x"]);
    schrijf(&map, "x.txt", "x\n");
    commit_pad(&map, "x", &["x.txt"]);
    g(&map, &["switch", "-q", "main"]);
    schrijf(&map, "a.txt", "ook\n");
    commit_pad(&map, "ook", &["a.txt"]);
    g(&map, &["merge", "-q", "--no-commit", "x"]);
    schrijf(&map, "a.txt", "nog iets\n");
    assert_eq!(lees(&map).tussen, Some(Tussen::Merge));
    assert_eq!(checkout(&map, "x").unwrap_err().soort, Soort::Bezig);
    assert_eq!(commit(&map, "main", "deel", &kies(&map, &["a.txt"])).unwrap_err().soort, Soort::Deel);
    commit(&map, "main", "samen", &kies(&map, &["a.txt", "x.txt"])).unwrap();
    assert_eq!(g(&map, &["rev-list", "--parents", "-n1", "HEAD"]).split(' ').count(), 3);
    assert!(staat(&map).is_empty());
    weg(&map);
}

#[test]
fn commit_neemt_alleen_de_gekozen_bestanden_mee() {
    let map = repo("gekozen");
    schrijf(&map, "b.txt", "b\n");
    commit_pad(&map, "b", &["b.txt"]);
    schrijf(&map, "a.txt", "a\nwip\n");
    std::fs::remove_file(map.join("b.txt")).unwrap();
    schrijf(&map, "app/[id]/nieuw.txt", "n\n");
    schrijf(&map, "blijft.txt", "x\n");
    assert_eq!(staat(&map), ["M a.txt", "D b.txt", "A app/[id]/nieuw.txt", "A blijft.txt"]);

    commit(&map, "main", "deel", &kies(&map, &["a.txt", "b.txt", "app/[id]/nieuw.txt"])).unwrap();
    assert_eq!(staat(&map), ["A blijft.txt"]);
    assert_eq!(g(&map, &["show", "--name-status", "--format=", "HEAD"]), "M\ta.txt\nA\tapp/[id]/nieuw.txt\nD\tb.txt");
    weg(&map);
}

#[test]
fn commit_met_vreemde_namen() {
    let map = kaal("namen");
    let namen = ["-vooraan", "met spatie.txt", "nieuwe\nregel", "*.ster", "\"aanhaling\"", "é \u{1f600}.txt", ":(top)x"];
    for naam in namen {
        schrijf(&map, naam, naam);
    }
    schrijf(&map, "gewoon.ster", "blijft\n");
    commit(&map, "main", "--amend", &kies(&map, &namen)).unwrap();
    assert_eq!(staat(&map), ["A gewoon.ster"]);
    commit(&map, "main", "#12 rest", &kies(&map, &["gewoon.ster"])).unwrap();
    assert_eq!(g(&map, &["log", "--format=%s"]), "#12 rest\n--amend");
    weg(&map);
}

#[test]
fn commit_van_hernoemde_bestanden() {
    let map = repo("hernoemd");
    schrijf(&map, "klein.txt", "een heel eigen inhoud\n");
    commit_pad(&map, "klein", &["klein.txt"]);
    g(&map, &["mv", "a.txt", "b.txt"]);
    commit(&map, "main", "naam", &kies(&map, &["b.txt"])).unwrap();
    assert!(staat(&map).is_empty());
    g(&map, &["mv", "klein.txt", "Klein.txt"]);
    schrijf(&map, "b.txt", "blijft\n");
    commit(&map, "main", "hoofdletter", &kies(&map, &["Klein.txt"])).unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), "Klein.txt\nb.txt");
    assert_eq!(staat(&map), ["M b.txt"]);
    weg(&map);
}

#[test]
fn commit_zet_niet_terug_wat_uit_git_gehaald_is() {
    let map = repo("uitgit");
    schrijf(&map, ".env", "SLEUTEL=oud\nB=2\nC=3\nD=4\n");
    schrijf(&map, "b.txt", "b\n");
    commit_pad(&map, "geheim", &[".env", "b.txt"]);
    g(&map, &["rm", "-q", "--cached", ".env"]);
    schrijf(&map, ".env", "SLEUTEL=nieuw\n");
    assert_eq!(staat(&map), ["D .env"]);
    schrijf(&map, ".gitignore", ".env\n");
    schrijf(&map, "a.txt", "wip\n");
    schrijf(&map, "b.txt", "klaargezet\n");
    g(&map, &["add", "b.txt"]);
    assert_eq!(commit(&map, "main", "weg", &kies(&map, &[".env", ".gitignore"])).unwrap_err().soort, Soort::Deel);
    commit(&map, "main", "weg", &kies(&map, &[".env", ".gitignore", "b.txt"])).unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), ".gitignore\na.txt\nb.txt");
    assert_eq!((inhoud(&map, ".env"), staat(&map)), ("SLEUTEL=nieuw\n".into(), vec!["M a.txt".to_string()]));
    g(&map, &["rm", "-q", "--cached", "b.txt"]);
    commit(&map, "main", "b", &kies(&map, &["b.txt"])).unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), ".gitignore\na.txt");
    assert_eq!(staat(&map), ["M a.txt", "A b.txt"]);
    weg(&map);
}

#[test]
fn commit_zet_ook_een_hernoemd_geheim_niet_terug() {
    let map = repo("uitgit-naam");
    schrijf(&map, ".env", "SLEUTEL=oud\nB=2\nC=3\nD=4\n");
    commit_pad(&map, "geheim", &[".env"]);
    schrijf(&map, ".env.voorbeeld", "SLEUTEL=oud\nB=2\nC=3\nD=4\n");
    g(&map, &["rm", "-q", "--cached", ".env"]);
    g(&map, &["add", ".env.voorbeeld"]);
    assert_eq!(staat(&map), ["R .env.voorbeeld"]);
    commit(&map, "main", "voorbeeld", &kies(&map, &[".env.voorbeeld"])).unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), ".env.voorbeeld\na.txt");
    assert!(map.join(".env").exists());
    weg(&map);
}

#[test]
fn commit_met_een_hook_die_bestanden_aanpast() {
    let map = repo("opmaak");
    schrijf(&map, "b.txt", "b\n");
    commit_pad(&map, "b", &["b.txt"]);
    hook(&map, "pre-commit", "git diff --cached --name-only -- '*.txt' > .git/gezien\necho mooi > a.txt\necho lijst > lijst.md\ngit add a.txt lijst.md");
    schrijf(&map, "a.txt", "lelijk\n");
    schrijf(&map, "b.txt", "klaargezet\n");
    g(&map, &["add", "b.txt"]);
    commit(&map, "main", "x", &kies(&map, &["a.txt"])).unwrap();
    assert_eq!(inhoud(&map, ".git/gezien"), "a.txt\n");
    assert_eq!(g(&map, &["show", "HEAD:a.txt"]), "mooi");
    assert_eq!(g(&map, &["status", "--porcelain"]), "M  b.txt");
    weg(&map);
}

#[test]
fn niets_op_een_andere_branch_dan_het_paneel_toont() {
    let (werk, ander) = met_origin("andere-branch");
    commit_op(&ander, "main", "m.txt", "m\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    g(&werk, &["switch", "-q", "-c", "nieuw"]);
    schrijf(&werk, "f.txt", "f\n");
    commit_pad(&werk, "f", &["f.txt"]);
    schrijf(&werk, "a.txt", "wip\n");
    let voor = g(&werk, &["rev-parse", "HEAD", "main"]);
    assert_eq!(update(&werk, "main", Some(&werk)).unwrap_err().soort, Soort::AndereBranch);
    assert_eq!(commit(&werk, "main", "x", &kies(&werk, &["a.txt"])).unwrap_err().soort, Soort::AndereBranch);
    assert_eq!((g(&werk, &["rev-parse", "HEAD", "main"]), staat(&werk)), (voor, vec!["M a.txt".to_string()]));
    weg(&werk);
}

#[test]
fn merge_die_een_bestand_verwijdert() {
    let map = repo("merge-weg");
    schrijf(&map, "b.txt", "b\n");
    commit_pad(&map, "b", &["b.txt"]);
    g(&map, &["switch", "-q", "-c", "x"]);
    g(&map, &["rm", "-q", "b.txt"]);
    g(&map, &["commit", "-q", "-m", "weg"]);
    g(&map, &["switch", "-q", "main"]);
    commit_op(&map, "main", "a.txt", "ook\n");
    g(&map, &["merge", "-q", "--no-commit", "x"]);
    commit(&map, "main", "samen", &kies(&map, &["b.txt"])).unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), "a.txt");
    weg(&map);
}

#[test]
fn conflict_zonder_tekens_is_nog_open() {
    let map = repo("binair");
    schrijf(&map, "logo.png", "\0een");
    schrijf(&map, "weg.txt", "een\n");
    commit_pad(&map, "logo", &["logo.png", "weg.txt"]);
    g(&map, &["switch", "-q", "-c", "x"]);
    schrijf(&map, "logo.png", "\0van x");
    g(&map, &["rm", "-q", "weg.txt"]);
    commit_pad(&map, "x", &["logo.png"]);
    g(&map, &["switch", "-q", "main"]);
    schrijf(&map, "logo.png", "\0van main");
    schrijf(&map, "weg.txt", "van main\n");
    commit_pad(&map, "main", &["logo.png", "weg.txt"]);
    let _ = draai::doe(&map, &["merge", "-q", "x"]);
    assert_eq!(staat(&map), ["U logo.png", "U weg.txt"]);
    let samen = || commit(&map, "main", "samen", &wijzigingen(&map).unwrap());
    assert_eq!(samen().unwrap_err().soort, Soort::Conflict);
    schrijf(&map, "logo.png", "\0samen");
    assert_eq!(samen().unwrap_err().soort, Soort::Conflict);
    std::fs::remove_file(map.join("weg.txt")).unwrap();
    samen().unwrap();
    assert_eq!(g(&map, &["ls-tree", "--name-only", "HEAD"]), "a.txt\nlogo.png");
    weg(&map);
}

#[test]
fn checkout_met_een_hook_die_daarna_mislukt() {
    let map = repo("post-checkout");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "van x\n");
    g(&map, &["switch", "-q", "x"]);
    hook(&map, "post-checkout", "echo git-lfs ontbreekt >&2; exit 1");
    assert_eq!(checkout(&map, "main").unwrap_err().soort, Soort::HookDaarna);
    schrijf(&map, "a.txt", "van main\n");
    let fout = checkout(&map, "x").unwrap_err();
    assert_eq!((fout.soort, fout.melding.as_str()), (Soort::HookDaarna, "git-lfs ontbreekt"));
    assert_eq!(g(&map, &["branch", "--show-current"]), "x");
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("van x\n".into(), "On main: jera refs/heads/main".into()));
    weg(&map);
}

#[test]
fn commit_die_niet_lukt_verandert_niets() {
    let map = repo("hook");
    hook(&map, "pre-commit", "echo te lang >&2; exit 1");
    schrijf(&map, "a.txt", "klaargezet\n");
    g(&map, &["add", "a.txt"]);
    schrijf(&map, "a.txt", "verder\n");
    schrijf(&map, "nieuw.txt", "n\n");
    let voor = g(&map, &["status", "--porcelain"]);
    let fout = commit(&map, "main", "x", &kies(&map, &["a.txt", "nieuw.txt"])).unwrap_err();
    assert_eq!((fout.soort, fout.melding.as_str()), (Soort::Hook, "te lang"));
    assert_eq!(g(&map, &["status", "--porcelain"]), voor);
    assert_eq!(g(&map, &["show", ":a.txt"]), "klaargezet");
    weg(&map);
}

#[test]
fn commit_wacht_even_op_een_slot() {
    let map = repo("slot");
    schrijf(&map, "a.txt", "wip\n");
    let slot = map.join(".git/index.lock");
    std::fs::write(&slot, "").unwrap();
    let gekozen = kies(&map, &["a.txt"]);
    let los = {
        let slot = slot.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(600));
            std::fs::remove_file(slot).unwrap();
        })
    };
    commit(&map, "main", "x", &gekozen).unwrap();
    los.join().unwrap();
    schrijf(&map, "a.txt", "weer\n");
    std::fs::write(&slot, "").unwrap();
    assert_eq!(commit(&map, "main", "y", &gekozen).unwrap_err().soort, Soort::Slot);
    g(&map, &["branch", "x"]);
    assert_eq!(checkout(&map, "x").unwrap_err().soort, Soort::Slot);
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("weer\n".into(), String::new()));
    weg(&map);
}

#[test]
fn repo_in_de_repo_blijft_heel() {
    let map = repo("nest");
    g(&map, &["branch", "x"]);
    let los = map.join(".claude/worktrees/w");
    g(&map, &["worktree", "add", "-q", "-b", "w", los.to_str().unwrap()]);
    schrijf(&los, "werk.txt", "van claude\n");
    assert!(staat(&map).is_empty(), "{:?}", staat(&map));
    schrijf(&map, "a.txt", "wip\n");
    schrijf(&map, "nieuw.txt", "n\n");
    checkout(&map, "x").unwrap();
    assert_eq!(inhoud(&los, "werk.txt"), "van claude\n");
    checkout(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), inhoud(&los, "werk.txt")), ("wip\n".into(), "van claude\n".into()));
    let r = lees(&map);
    assert_eq!((branch(&r, "w").wijzigingen, branch(&r, "w").hier), (1, false));
    weg(&map);
}

#[test]
fn submodule_houdt_zijn_werk() {
    let (map, _) = met_origin("sub");
    let bron = map.with_extension("git");
    g(&map, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", bron.to_str().unwrap(), "deel"]);
    g(&map, &["commit", "-q", "-m", "deel"]);
    g(&map, &["branch", "x"]);
    let deel = map.join("deel");
    schrijf(&deel, "los.txt", "los\n");
    assert!(staat(&map).is_empty());
    g(&deel, &["config", "user.email", "t@t"]);
    g(&deel, &["config", "user.name", "t"]);
    schrijf(&deel, "a.txt", "nieuw\n");
    commit_pad(&deel, "in deel", &["a.txt"]);
    let h = g(&deel, &["rev-parse", "HEAD"]);
    assert_eq!(staat(&map), ["M deel"]);
    schrijf(&map, "a.txt", "wip\n");
    let _ = checkout(&map, "x");
    let _ = checkout(&map, "main");
    assert_eq!((g(&deel, &["rev-parse", "HEAD"]), inhoud(&deel, "los.txt"), inhoud(&map, "a.txt")), (h, "los\n".into(), "wip\n".into()));
    assert_eq!(stashes(&map), "");
    let r = lees(&deel);
    let b = r.branches.iter().find(|b| b.hier).unwrap();
    assert_eq!((b.wijzigingen, b.map.as_deref()), (1, Some(deel.as_path())));
    weg(&map);
}

#[test]
fn update_alles_werkt_uitgecheckt_en_niet_uitgecheckt_bij() {
    let (werk, ander) = met_origin("alles");
    g(&ander, &["switch", "-q", "feat/a"]);
    commit_op(&ander, "main", "m.txt", "m\n");
    commit_op(&ander, "feat/a", "f.txt", "f\n");
    g(&ander, &["push", "-q", "origin", "main", "feat/a"]);
    haal_op(&werk, false).unwrap();
    let r = lees(&werk);
    assert!(branch(&r, "main").bij_te_werken() && branch(&r, "feat/a").bij_te_werken());
    schrijf(&werk, "a.txt", "wip\n");

    update_alles(&werk, false).unwrap();
    for tak in ["main", "feat/a"] {
        assert_eq!(g(&werk, &["rev-parse", tak]), g(&werk, &["rev-parse", &format!("origin/{tak}")]));
    }
    assert!(werk.join("m.txt").exists());
    assert_eq!((inhoud(&werk, "a.txt"), stashes(&werk)), ("wip\n".into(), String::new()));
    weg(&werk);
}

#[test]
fn update_alles_haalt_eerst_op() {
    let (werk, ander) = met_origin("ophalen");
    commit_op(&ander, "main", "m.txt", "m\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    assert!(!branch(&lees(&werk), "main").bij_te_werken());

    update_alles(&werk, false).unwrap();
    assert_eq!(g(&werk, &["rev-parse", "main"]), g(&ander, &["rev-parse", "main"]));
    weg(&werk);
}

#[test]
fn update_alles_slaat_een_branch_over_die_aan_beide_kanten_verder_is() {
    let (werk, ander) = met_origin("beide");
    commit_op(&ander, "feat/a", "f.txt", "van ander\n");
    g(&ander, &["push", "-q", "origin", "feat/a"]);
    commit_op(&werk, "feat/a", "g.txt", "van werk\n");
    let voor = g(&werk, &["rev-parse", "feat/a"]);

    update_alles(&werk, false).unwrap();
    assert_eq!(g(&werk, &["rev-parse", "feat/a"]), voor);
    let r = lees(&werk);
    let o = branch(&r, "feat/a").origin.as_ref().unwrap();
    assert_eq!((o.ahead, o.behind), (1, 1));
    weg(&werk);
}

#[test]
fn update_alles_gaat_door_na_een_conflict() {
    let (werk, ander) = met_origin("conflict");
    commit_op(&ander, "main", "a.txt", "van ander\n");
    commit_op(&ander, "feat/a", "f.txt", "f\n");
    g(&ander, &["push", "-q", "origin", "main", "feat/a"]);
    commit_op(&werk, "main", "a.txt", "van werk\n");
    schrijf(&werk, "wip.txt", "wip\n");
    schrijf(&werk, "a.txt", "ook niet gecommit\n");
    let voor = g(&werk, &["rev-parse", "main"]);

    let fout = update_alles(&werk, false).unwrap_err();
    assert_eq!((fout.soort, fout.bij.as_deref()), (Soort::Conflict, Some("main")));
    assert_eq!(g(&werk, &["rev-parse", "feat/a"]), g(&werk, &["rev-parse", "origin/feat/a"]));
    assert_eq!(g(&werk, &["rev-parse", "main"]), voor);
    assert_eq!(lees(&werk).tussen, None);
    assert_eq!((inhoud(&werk, "a.txt"), inhoud(&werk, "wip.txt")), ("ook niet gecommit\n".into(), "wip\n".into()));
    weg(&werk);
}

#[test]
fn update_schrijft_niet_over_een_genegeerd_bestand() {
    let (werk, ander) = met_origin("genegeerd");
    commit_op(&ander, "main", ".env", "van ander\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    schrijf(&werk, ".git/info/exclude", ".env\n");
    schrijf(&werk, ".env", "van mij\n");
    assert_eq!(update(&werk, "main", Some(&werk)).unwrap_err().soort, Soort::InDeWeg);
    assert_eq!(inhoud(&werk, ".env"), "van mij\n");
    weg(&werk);
}

#[test]
fn update_over_een_bestand_dat_git_al_kent() {
    let (werk, ander) = met_origin("kent");
    commit_op(&ander, "main", "Lees.md", "een\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    update(&werk, "main", Some(&werk)).unwrap();
    g(&ander, &["mv", "Lees.md", "LEES.md"]);
    g(&ander, &["commit", "-q", "-m", "naam"]);
    commit_op(&ander, "main", "x.txt", "x\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    commit_op(&werk, "main", "x.txt", "x\n");
    update(&werk, "main", Some(&werk)).unwrap();
    assert_eq!(g(&werk, &["ls-files"]), "LEES.md\na.txt\nx.txt");
    assert_eq!(g(&werk, &["rev-parse", "main"]), g(&ander, &["rev-parse", "main"]));
    weg(&werk);
}

#[test]
fn ophalen_ruimt_een_branch_in_de_weg_op() {
    let (werk, ander) = met_origin("botsing");
    let op_origin = || g(&werk, &["for-each-ref", "--format=%(refname:lstrip=3)", "refs/remotes"]).replace("HEAD\n", "");
    haal_op(&werk, false).unwrap();
    g(&ander, &["push", "-q", "origin", "--delete", "feat/a"]);
    g(&ander, &["push", "-q", "origin", "main:refs/heads/feat"]);
    haal_op(&werk, false).unwrap();
    assert_eq!(op_origin(), "feat\nmain");
    g(&ander, &["push", "-q", "origin", "--delete", "feat"]);
    g(&ander, &["push", "-q", "origin", "main:refs/heads/feat/b"]);
    update_alles(&werk, false).unwrap();
    assert_eq!(op_origin(), "feat/b
main");
    g(&werk, &["branch", "-m", "feat/a", "feat"]);
    assert_eq!(checkout(&werk, "feat/b").unwrap_err().soort, Soort::Botsing);
    weg(&werk);
}

#[test]
fn ssh_blijft_niet_hangen() {
    let map = repo("ssh");
    schrijf(&map, "bin/ssh", "#!/bin/sh\necho \"$@\" > \"$(dirname \"$0\")/args\"\nexit 255\n");
    std::fs::set_permissions(map.join("bin/ssh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    g(&map, &["config", "core.sshCommand", map.join("bin/ssh").to_str().unwrap()]);
    g(&map, &["remote", "add", "origin", "ssh://bestaat.niet/x"]);
    assert_eq!(haal_op(&map, true).unwrap_err().soort, Soort::Onbereikbaar);
    let args = inhoud(&map, "bin/args");
    assert!(args.contains("BatchMode=yes") && args.contains("ServerAliveInterval=30"), "{args}");
    weg(&map);
}

#[test]
fn update_zegt_het_als_niet_gecommit_werk_botst() {
    let (werk, ander) = met_origin("autostash");
    commit_op(&ander, "main", "a.txt", "van ander\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    schrijf(&werk, "a.txt", "wip\n");
    let fout = update(&werk, "main", Some(&werk)).unwrap_err();
    assert_eq!(fout.soort, Soort::ConflictBewaard);
    assert!(inhoud(&werk, "a.txt").contains("wip"));
    assert_eq!(g(&werk, &["show", "stash@{0}:a.txt"]), "wip");
    weg(&werk);
}

#[test]
fn update_houdt_een_eigen_merge_heel() {
    let (werk, ander) = met_origin("eigenmerge");
    commit_op(&werk, "feat/a", "f.txt", "f\n");
    g(&werk, &["merge", "-q", "--no-ff", "-m", "Merge branch 'feat/a'", "feat/a"]);
    commit_op(&ander, "main", "m.txt", "m\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    update(&werk, "main", Some(&werk)).unwrap();
    assert_eq!(g(&werk, &["rev-list", "--merges", "--count", "main"]), "1");
    assert!(werk.join("m.txt").exists() && werk.join("f.txt").exists());
    weg(&werk);
}

#[test]
fn alleen_een_slot_probeert_het_opnieuw() {
    let fout = |tekst: &str| Err(Fout::new(draai::soort(tekst), tekst));
    let slot = "error: cannot lock ref 'refs/remotes/origin/main': is at 1 but expected 2";
    let mut keren = 0;
    assert_eq!(opnieuw_bij_slot(|| { keren += 1; if keren == 1 { fout(slot) } else { Ok(()) } }), Ok(()));
    assert_eq!(keren, 2);
    let mut keren = 0;
    assert!(opnieuw_bij_slot(|| { keren += 1; fout(slot) }).is_err());
    assert_eq!(keren, 2);
    let mut keren = 0;
    assert!(opnieuw_bij_slot(|| { keren += 1; fout("fatal: unable to access") }).is_err());
    assert_eq!(keren, 1);
}

#[test]
fn update_alles_tegelijk_met_ophalen() {
    let (werk, ander) = met_origin("tegelijk");
    for i in 0..8 {
        commit_op(&ander, "main", "m.txt", &format!("{i}\n"));
        g(&ander, &["push", "-q", "origin", "main"]);
        let paneel = {
            let werk = werk.clone();
            std::thread::spawn(move || haal_op(&werk, false))
        };
        update_alles(&werk, false).unwrap();
        let _ = paneel.join().unwrap();
        assert_eq!(g(&werk, &["rev-parse", "main"]), g(&ander, &["rev-parse", "main"]));
    }
    weg(&werk);
}

#[test]
fn push_en_wat_er_mis_kan_gaan() {
    let (werk, ander) = met_origin("push");
    g(&werk, &["tag", "main"]);
    commit_op(&werk, "main", "w.txt", "w\n");
    push(&werk, "main", false).unwrap();
    commit_op(&ander, "feat/a", "f.txt", "f\n");
    g(&ander, &["push", "-q", "origin", "feat/a"]);
    commit_op(&werk, "feat/a", "g.txt", "g\n");
    assert_eq!(push(&werk, "feat/a", false).unwrap_err().soort, Soort::Achter);
    hook(&werk, "pre-push", "echo tests stuk >&2; exit 1");
    schrijf(&werk, "x.txt", "x\n");
    commit_pad(&werk, "x", &["x.txt"]);
    assert_eq!(push(&werk, "main", false).unwrap_err().soort, Soort::Hook);
    haal_op(&werk, false).unwrap();
    let mut lezer = Lezer::default();
    let toen = lezer.lees(&werk, DIEP).unwrap().unwrap().opgehaald;
    assert!(toen.is_some());
    g(&werk, &["remote", "set-url", "origin", "/bestaat/niet"]);
    assert_eq!(haal_op(&werk, false).unwrap_err().soort, Soort::Onbereikbaar);
    assert_eq!(lezer.lees(&werk, DIEP).unwrap().unwrap().opgehaald, toen);
    g(&werk, &["remote", "remove", "origin"]);
    assert_eq!(lees(&werk).remote, None);
    weg(&werk);
}

fn gemerged(map: &Path, naam: &str) {
    g(map, &["switch", "-q", "-c", naam]);
    schrijf(map, "y.txt", "y\n");
    commit_pad(map, "y", &["y.txt"]);
    g(map, &["switch", "-q", "main"]);
    g(map, &["merge", "-q", "--no-ff", "-m", &format!("Merge branch '{naam}'"), naam]);
}

#[test]
fn verwijder_haalt_een_gemergde_branch_weg() {
    let map = repo("verwijder");
    gemerged(&map, "feat/y");
    let r = lees(&map);
    assert!(branch(&r, "feat/y").merged_into.is_some() && branch(&r, "feat/y").alles_erin);
    verwijder(&map, &weg_met(&r, "feat/y")).unwrap();
    assert!(!lees(&map).branches.iter().any(|b| b.naam == "feat/y"));
    weg(&map);
}

#[test]
fn verder_na_de_merge_is_niet_weg_te_gooien() {
    let map = repo("verder");
    gemerged(&map, "feat/y");
    let eerder = lees(&map);
    commit_op(&map, "feat/y", "z.txt", "z\n");
    let r = lees(&map);
    assert!(branch(&r, "feat/y").merged_into.is_some() && !branch(&r, "feat/y").alles_erin);
    assert_eq!(verwijder(&map, &weg_met(&eerder, "feat/y")).unwrap_err().soort, Soort::Veranderd);
    assert!(lees(&map).branches.iter().any(|b| b.naam == "feat/y"));
    weg(&map);
}

#[test]
fn verwijder_kijkt_ook_op_github() {
    let (werk, ander) = met_origin("weg");
    gemerged(&werk, "feat/y");
    g(&werk, &["push", "-q", "origin", "main", "feat/y"]);
    let r = lees(&werk);
    g(&ander, &["fetch", "-q"]);
    commit_op(&ander, "feat/y", "z.txt", "z\n");
    g(&ander, &["push", "-q", "origin", "feat/y"]);
    assert_eq!(verwijder(&werk, &weg_met(&r, "feat/y")).unwrap_err().soort, Soort::Veranderd);
    assert!(lees(&werk).branches.iter().any(|b| b.naam == "feat/y"));
    let origin = g(&werk, &["remote", "get-url", "origin"]);
    g(&werk, &["remote", "set-url", "origin", "/bestaat/niet"]);
    assert!(verwijder(&werk, &weg_met(&r, "feat/y")).is_err());
    assert!(lees(&werk).branches.iter().any(|b| b.naam == "feat/y"));
    g(&werk, &["remote", "set-url", "origin", &origin]);
    g(&ander, &["push", "-q", "origin", "--delete", "feat/y"]);
    verwijder(&werk, &weg_met(&r, "feat/y")).unwrap();
    assert_eq!(g(&werk, &["branch", "-a", "--list", "*feat/y"]), "");
    weg(&werk);
}

#[test]
fn verwijder_laat_werk_staan_dat_er_tijdens_het_verwijderen_bij_komt() {
    let (werk, _) = met_origin("tijdens");
    gemerged(&werk, "feat/y");
    g(&werk, &["push", "-q", "-u", "origin", "main", "feat/y"]);
    let r = lees(&werk);
    let nieuw = g(&werk, &["commit-tree", "feat/y^{tree}", "-p", "feat/y", "-m", "later"]);
    let origin = g(&werk, &["remote", "get-url", "origin"]);
    g(&werk, &["push", "-q", "origin", &format!("{nieuw}:refs/heads/anders")]);

    let na_het_kijken = werk.join(".git/na-het-kijken");
    schrijf(&werk, ".git/na-het-kijken", &format!("#!/bin/sh\ngit-upload-pack \"$@\"\ngit -C '{origin}' update-ref refs/heads/feat/y {nieuw}\n"));
    std::fs::set_permissions(&na_het_kijken, std::fs::Permissions::from_mode(0o755)).unwrap();
    g(&werk, &["config", "remote.origin.uploadpack", na_het_kijken.to_str().unwrap()]);
    assert_eq!(verwijder(&werk, &weg_met(&r, "feat/y")).unwrap_err().soort, Soort::Veranderd);
    assert_eq!(g(Path::new(&origin), &["rev-parse", "feat/y"]), nieuw);
    g(&werk, &["config", "--unset", "remote.origin.uploadpack"]);

    g(Path::new(&origin), &["update-ref", "refs/heads/feat/y", &branch(&r, "feat/y").h]);
    hook(&werk, "pre-push", &format!("git update-ref refs/heads/feat/y {nieuw}"));
    assert_eq!(verwijder(&werk, &weg_met(&r, "feat/y")).unwrap_err().soort, Soort::Veranderd);
    assert_eq!(g(&werk, &["rev-parse", "refs/heads/feat/y"]), nieuw);
    assert_eq!(g(&werk, &["config", "branch.feat/y.remote"]), "origin");
    weg(&werk);
}

#[test]
fn verwijder_ruimt_de_instellingen_op_en_laat_een_branch_in_gebruik_staan() {
    let map = repo("gebruik");
    gemerged(&map, "feat/y");
    let r = lees(&map);
    let boom = map.with_extension("ander");
    let _ = std::fs::remove_dir_all(&boom);
    g(&map, &["worktree", "add", "-q", boom.to_str().unwrap(), "feat/y"]);
    assert!(verwijder(&map, &weg_met(&r, "feat/y")).is_err());
    g(&boom, &["switch", "-q", "--detach"]);
    let bezig = std::fs::read_dir(map.join(".git/worktrees")).unwrap().flatten().next().unwrap().path().join("rebase-merge");
    std::fs::create_dir_all(&bezig).unwrap();
    std::fs::write(bezig.join("head-name"), "refs/heads/feat/y\n").unwrap();
    assert!(verwijder(&map, &weg_met(&r, "feat/y")).is_err());
    assert!(lees(&map).branches.iter().any(|b| b.naam == "feat/y"));
    g(&map, &["worktree", "remove", "--force", boom.to_str().unwrap()]);

    g(&map, &["config", "branch.feat/y.description", "x"]);
    verwijder(&map, &weg_met(&r, "feat/y")).unwrap();
    assert!(!inhoud(&map, ".git/config").contains("feat/y"));
    weg(&map);
}

#[test]
fn squash_en_losse_kopie_tellen_als_gemerged_werk() {
    let map = repo("squash");
    for (tak, bestand) in [("s", "s.txt"), ("k", "k.txt"), ("bin", "b.bin")] {
        g(&map, &["switch", "-q", "-c", tak, "main"]);
        schrijf(&map, bestand, if tak == "bin" { "\0een" } else { "1\n" });
        commit_pad(&map, "een", &[bestand]);
        if tak == "s" {
            schrijf(&map, bestand, "1\n2\n");
            commit_pad(&map, "twee", &[bestand]);
        }
        g(&map, &["switch", "-q", "main"]);
    }
    schrijf(&map, "a.txt", "tussendoor\n");
    commit_pad(&map, "tussendoor", &["a.txt"]);
    g(&map, &["merge", "-q", "--squash", "s"]);
    g(&map, &["commit", "-q", "-m", "s in één keer (#1)"]);
    g(&map, &["cherry-pick", "k"]);
    schrijf(&map, "b.bin", "\0twee");
    commit_pad(&map, "bin (#2)", &["b.bin"]);

    let r = lees(&map);
    assert!(branch(&r, "s").merged_into.is_some() && branch(&r, "s").alles_erin);
    assert_eq!((branch(&r, "k").merged_into.is_some(), branch(&r, "k").uniek), (false, 0));
    assert_eq!((branch(&r, "bin").merged_into.is_some(), branch(&r, "bin").uniek), (false, 1));
    weg(&map);
}

#[test]
fn staten_van_een_map() {
    let map = leeg("staten");
    assert!(Lezer::default().lees(&map, DIEP).unwrap().is_none());
    begin(&map).unwrap();
    let r = lees(&map);
    assert!(r.branches.is_empty() && r.remote.is_none());
    assert_eq!(r.ongeboren.as_ref().unwrap().1, 0);
    schrijf(&map, "x", "x");
    assert_eq!(lees(&map).ongeboren.unwrap().1, 1);
    let bare = map.join("bare.git");
    g(&map, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    assert!(Lezer::default().lees(&bare, DIEP).is_err());
    assert!(Lezer::default().lees(Path::new("/bestaat/niet"), DIEP).is_err());
    weg(&map);
}

fn stuk(map: &Path, pad: &str) -> impl Fn() + use<> {
    let pad = map.join(pad);
    let heel = std::fs::read(&pad).ok();
    std::fs::write(&pad, "1234567890123456789012345678901234567890\n").unwrap();
    move || match &heel {
        Some(heel) => std::fs::write(&pad, heel).unwrap(),
        None => std::fs::remove_file(&pad).unwrap(),
    }
}

#[test]
fn geen_antwoord_is_iets_anders_dan_een_fout() {
    let map = repo("antwoord");
    let zoek = |args: &[&str]| draai::zoek(&map, args);
    assert_eq!(zoek(&["config", "--get", "jera.niets"]), Ok(None));
    assert_eq!(zoek(&["config", "--get", "user.name"]), Ok(Some("t".into())));
    assert_eq!(zoek(&["rev-parse", "--verify", "-q", "refs/stash"]), Ok(None));
    assert_eq!(draai::lees(&map, &["stash", "list"]), Ok(String::new()));
    assert!(draai::lees(&map, &["rev-parse", "--verify", "-q", "refs/stash"]).is_err());
    let heel = stuk(&map, ".git/config");
    assert!(zoek(&["config", "--get", "jera.niets"]).is_err());
    assert!(naam_en_mail(&map).is_err());
    heel();
    weg(&map);
}

#[test]
fn terugzetten_zonder_leesbare_stash_is_een_fout() {
    let map = repo("stash-stuk");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "wip\n");
    checkout(&map, "x").unwrap();
    let heel = stuk(&map, ".git/refs/stash");
    assert!(haal_terug(&map, "main").is_err());
    assert!(checkout(&map, "main").is_err());
    assert!(Lezer::default().lees(&map, DIEP).is_err());
    heel();
    assert_eq!(stashes(&map), "On main: jera refs/heads/main");
    haal_terug(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("wip\n".into(), String::new()));
    weg(&map);
}

#[test]
fn terugzetten_met_een_onleesbare_stand_laat_de_stash_staan() {
    let map = repo("stand-stuk");
    schrijf(&map, "b.txt", "b\n");
    commit_pad(&map, "b", &["b.txt"]);
    schrijf(&map, "a.txt", "wip\n");
    g(&map, &["stash", "push", "-q", "-m", "jera"]);
    commit_op(&map, "main", "a.txt", "ander\n");
    schrijf(&map, "b.txt", "ook wip\n");
    schrijf(&map, ".git/info/attributes", "a.txt merge=stuk\n");
    g(&map, &["config", "merge.stuk.driver", "git config status.showUntrackedFiles kapot; exit 1"]);
    assert_eq!(haal_terug(&map, "main").unwrap_err().soort, Soort::Conflict);
    assert!(wijzigingen(&map).is_err());
    assert_eq!(stashes(&map), "On main: jera");
    weg(&map);
}

#[test]
fn onleesbare_refs_zijn_geen_lege_repo() {
    let map = repo("refs-stuk");
    let mut lezer = Lezer::default();
    assert_eq!(lezer.lees(&map, DIEP).unwrap().unwrap().branches.len(), 1);
    let heel = stuk(&map, ".git/packed-refs");
    assert!(lezer.lees(&map, DIEP).is_err());
    schrijf(&map, "a.txt", "wip\n");
    assert!(checkout(&map, "x").is_err());
    heel();
    assert_eq!((stashes(&map), inhoud(&map, "a.txt")), (String::new(), "wip\n".into()));
    assert_eq!(lezer.lees(&map, DIEP).unwrap().unwrap().branches.len(), 1);
    weg(&map);
}

#[test]
fn alleen_de_eigen_worktree_moet_leesbaar_zijn() {
    let map = repo("boom-stuk");
    let boom = map.with_extension("ander");
    let _ = std::fs::remove_dir_all(&boom);
    g(&map, &["worktree", "add", "-q", "-b", "w", boom.to_str().unwrap()]);
    let index = g(&boom, &["rev-parse", "--git-path", "index"]);
    let _ = stuk(&map, &index);
    schrijf(&map, "a.txt", "wip\n");
    let r = lees(&map);
    assert_eq!((branch(&r, "main").wijzigingen, branch(&r, "w").wijzigingen), (1, 0));
    assert!(branch(&r, "w").map.is_some());
    assert!(Lezer::default().lees(&boom, DIEP).is_err());
    weg(&map);
}

#[test]
fn een_onleesbare_stash_telt_als_een_tot_hij_leesbaar_is() {
    let map = repo("stash-telt");
    schrijf(&map, "a.txt", "wip\n");
    schrijf(&map, "nieuw.txt", "n\n");
    g(&map, &["stash", "push", "-q", "-u", "-m", "jera"]);
    let boom = g(&map, &["rev-parse", "stash@{0}^{tree}"]);
    let pad = map.join(format!(".git/objects/{}/{}", &boom[..2], &boom[2..]));
    let apart = map.join(".git/apart");
    std::fs::rename(&pad, &apart).unwrap();
    let mut lezer = Lezer::default();
    let mut geparkeerd = || branch(&lezer.lees(&map, DIEP).unwrap().unwrap(), "main").geparkeerd;
    assert_eq!(geparkeerd(), 1);
    std::fs::rename(&apart, &pad).unwrap();
    assert_eq!(geparkeerd(), 2);
    weg(&map);
}

#[test]
fn update_zonder_gedeelde_commit_let_ook_op_eigen_bestanden() {
    let (werk, ander) = met_origin("los-van-elkaar");
    g(&ander, &["switch", "-q", "--orphan", "nieuw"]);
    schrijf(&ander, ".env", "van ander\n");
    commit_pad(&ander, "nieuw begin", &[".env"]);
    g(&ander, &["push", "-q", "-f", "origin", "nieuw:main"]);
    schrijf(&werk, ".git/info/exclude", ".env\n");
    schrijf(&werk, ".env", "van mij\n");
    assert_eq!(update(&werk, "main", Some(&werk)).unwrap_err().soort, Soort::InDeWeg);
    assert_eq!(inhoud(&werk, ".env"), "van mij\n");
    std::fs::remove_file(werk.join(".env")).unwrap();
    update(&werk, "main", Some(&werk)).unwrap();
    weg(&werk);
}

#[test]
fn een_spatie_vooraan_hoort_bij_de_naam() {
    let map = repo("spatie");
    for naam in [" s.txt", "s.txt"] {
        schrijf(&map, naam, "oud\n");
    }
    commit_pad(&map, "s", &[" s.txt", "s.txt"]);
    hook(&map, "pre-commit", "echo mooi > ' s.txt'\ngit add ' s.txt'");
    schrijf(&map, " s.txt", "lelijk\n");
    schrijf(&map, "s.txt", "klaargezet\n");
    g(&map, &["add", "s.txt"]);
    commit(&map, "main", "x", &kies(&map, &[" s.txt"])).unwrap();
    assert_eq!(g(&map, &["show", "HEAD: s.txt"]), "mooi");
    assert_eq!(g(&map, &["status", "--porcelain"]), "M  s.txt");
    weg(&map);
}

#[test]
fn update_ziet_een_eigen_bestand_met_een_spatie_vooraan() {
    let (werk, ander) = met_origin("spatie-weg");
    commit_op(&ander, "main", " s.txt", "van ander\n");
    g(&ander, &["push", "-q", "origin", "main"]);
    schrijf(&werk, ".git/info/exclude", "*s.txt\n");
    schrijf(&werk, " s.txt", "van mij\n");
    assert_eq!(update(&werk, "main", Some(&werk)).unwrap_err().soort, Soort::InDeWeg);
    assert_eq!(inhoud(&werk, " s.txt"), "van mij\n");
    weg(&werk);
}

fn met_submodule(naam: &str) -> std::path::PathBuf {
    let (map, _) = met_origin(naam);
    let bron = map.with_extension("git");
    g(&map, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", bron.to_str().unwrap(), "deel"]);
    g(&map, &["commit", "-q", "-m", "deel"]);
    map
}

#[test]
fn terugzetten_naast_een_kapotte_submodule() {
    let map = met_submodule("sub-stuk");
    schrijf(&map, "a.txt", "wip\n");
    g(&map, &["stash", "push", "-q", "-m", "jera"]);
    let _ = stuk(&map, ".git/modules/deel/index");
    lees(&map);
    haal_terug(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("wip\n".into(), String::new()));

    g(&map, &["checkout", "-q", "a.txt"]);
    let _ = std::fs::remove_file(map.join(".git/modules/deel/index"));
    g(&map, &["-C", "deel", "reset", "-q"]);
    schrijf(&map, "a.txt", "weer wip\n");
    g(&map, &["stash", "push", "-q", "-m", "jera"]);
    commit_op(&map, "main", "a.txt", "ander\n");
    let _ = stuk(&map, ".git/modules/deel/index");
    assert_eq!(haal_terug(&map, "main").unwrap_err().soort, Soort::ConflictBewaard);
    assert_eq!(stashes(&map), "On main: jera conflict");
    weg(&map);
}

#[test]
fn checkout_vanaf_een_losse_commit_met_een_kapotte_ref() {
    let map = repo("los-kapot");
    g(&map, &["switch", "-q", "--detach"]);
    schrijf(&map, ".git/refs/remotes/origin/HEAD", "");
    checkout(&map, "main").unwrap();
    g(&map, &["switch", "-q", "--detach"]);
    schrijf(&map, "a.txt", "los\n");
    commit_pad(&map, "los", &["a.txt"]);
    let los = g(&map, &["rev-parse", "HEAD"]);
    assert_eq!(checkout(&map, "main").unwrap_err().soort, Soort::Los);
    let _ = stuk(&map, ".git/refs/remotes/origin/weg");
    g(&map, &["tag", "geen-commit", "HEAD:a.txt"]);
    assert_eq!(checkout(&map, "main").unwrap_err().soort, Soort::Los);
    assert_eq!(g(&map, &["rev-parse", "HEAD"]), los);
    g(&map, &["tag", "bewaard"]);
    checkout(&map, "main").unwrap();
    weg(&map);
}

#[test]
fn geparkeerd_werk_blijft_bij_zijn_branch_naast_een_submodule() {
    let map = met_submodule("sub-naam");
    g(&map, &["switch", "-q", "-c", "x"]);
    schrijf(&map, "a.txt", "van x\n");
    g(&map, &["add", "a.txt"]);
    schrijf(&map, "a.txt", "van x, verder\n");
    schrijf(&map, "nieuw.txt", "n\n");
    checkout(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), map.join("nieuw.txt").exists()), ("a\n".into(), false));
    assert_eq!(stashes(&map).split_once(": ").unwrap().1, "jera refs/heads/x");
    let r = lees(&map);
    assert_eq!((branch(&r, "x").geparkeerd, branch(&r, "main").geparkeerd), (2, 0));
    checkout(&map, "x").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), inhoud(&map, "nieuw.txt")), ("van x, verder\n".into(), "n\n".into()));
    assert_eq!((g(&map, &["show", ":a.txt"]), stashes(&map)), ("van x".into(), String::new()));
    weg(&map);
}

fn stash_van_een_ander(map: &Path, bericht: &str) -> String {
    schrijf(map, "a.txt", "van een ander\n");
    let h = g(map, &["stash", "create", "ander"]);
    g(map, &["checkout", "-q", "a.txt"]);
    let klaar = map.join(".git/klaar");
    let tekst = "[ \"$1\" = committed ] && [ ! -e 'KLAAR' ] && grep -q refs/stash && touch 'KLAAR' && git stash store -m 'BERICHT' HASH; exit 0";
    hook(map, "reference-transaction", &tekst.replace("KLAAR", klaar.to_str().unwrap()).replace("BERICHT", bericht).replace("HASH", &h));
    h
}

#[test]
fn de_stash_van_een_ander_blijft_staan() {
    for (n, bericht) in ["On main: van een ander", "On main: jera"].into_iter().enumerate() {
        let map = repo(&format!("ander-{n}"));
        g(&map, &["branch", "x"]);
        let h = stash_van_een_ander(&map, bericht);
        schrijf(&map, "a.txt", "van mij\n");
        checkout(&map, "x").unwrap();
        assert_eq!(stashes(&map), format!("{bericht}\nOn main: jera refs/heads/main"));
        assert_eq!(g(&map, &["rev-parse", "stash@{0}"]), h);
        weg(&map);
    }
}

#[test]
fn een_mislukte_wissel_zet_alleen_mijn_stash_terug() {
    let map = repo("ander-wissel");
    g(&map, &["switch", "-q", "-c", "x"]);
    schrijf(&map, "bouw", "van x\n");
    commit_pad(&map, "bouw", &["bouw"]);
    g(&map, &["switch", "-q", "main"]);
    schrijf(&map, "bouw", "genegeerd\n");
    schrijf(&map, ".git/info/exclude", "bouw\n");
    let h = stash_van_een_ander(&map, "On main: van een ander");
    schrijf(&map, "a.txt", "van mij\n");
    assert_eq!(checkout(&map, "x").unwrap_err().soort, Soort::InDeWeg);
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("van mij\n".into(), "On main: van een ander".into()));
    assert_eq!(g(&map, &["rev-parse", "stash@{0}"]), h);
    weg(&map);
}

#[test]
fn een_stash_die_er_tijdens_het_terugzetten_bij_komt_blijft() {
    let map = repo("ander-tijdens");
    schrijf(&map, "a.txt", "van een ander\n");
    let h = g(&map, &["stash", "create", "ander"]);
    schrijf(&map, "a.txt", "van mij\n");
    g(&map, &["stash", "push", "-q", "-m", "jera"]);
    commit_op(&map, "main", "a.txt", "verder\n");
    schrijf(&map, ".git/info/attributes", "a.txt merge=erbij\n");
    g(&map, &["config", "merge.erbij.driver", &format!("git stash store -m 'On main: van een ander' {h} && cp %B %A")]);
    haal_terug(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("van mij\n".into(), "On main: van een ander".into()));
    assert_eq!(g(&map, &["rev-parse", "stash@{0}"]), h);
    weg(&map);
}

#[test]
fn een_stash_van_een_eerdere_versie_komt_nog_terug() {
    let map = repo("oude-vorm");
    g(&map, &["branch", "x"]);
    schrijf(&map, "a.txt", "wip\n");
    g(&map, &["stash", "push", "-q", "-m", "jera"]);
    g(&map, &["switch", "-q", "x"]);
    assert_eq!(branch(&lees(&map), "main").geparkeerd, 1);
    checkout(&map, "main").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("wip\n".into(), String::new()));
    weg(&map);
}

#[test]
fn een_branch_die_conflict_heet() {
    let map = repo("heet-conflict");
    g(&map, &["branch", "conflict"]);
    schrijf(&map, "a.txt", "kopie\n");
    let kopie = g(&map, &["stash", "create"]);
    g(&map, &["checkout", "-q", "a.txt"]);
    g(&map, &["stash", "store", "-m", "On main: jera conflict", &kopie]);
    g(&map, &["switch", "-q", "conflict"]);
    schrijf(&map, "a.txt", "wip\n");
    checkout(&map, "main").unwrap();
    assert_eq!(stashes(&map), "On conflict: jera refs/heads/conflict\nOn main: jera conflict");
    let r = lees(&map);
    assert_eq!((branch(&r, "conflict").geparkeerd, branch(&r, "main").geparkeerd), (1, 0));
    checkout(&map, "conflict").unwrap();
    assert_eq!((inhoud(&map, "a.txt"), stashes(&map)), ("wip\n".into(), "On main: jera conflict".into()));
    weg(&map);
}

#[test]
fn alleen_het_eigen_bericht_is_geparkeerd() {
    for (bericht, verwacht) in [
        ("On main: jera", Some("main")),
        ("On main: jera refs/heads/feat/x", Some("feat/x")),
        ("On (no branch): jera refs/heads/x", Some("x")),
        ("On main: jera conflict", None),
        ("On main: jera: klein ding", None),
        ("On main: iets: jera", None),
        ("On main: jera2", None),
        ("WIP on main: 1234567 jera", None),
        ("autostash", None),
    ] {
        assert_eq!(geparkeerd_bij(bericht), verwacht, "{bericht}");
    }
}

#[test]
fn opnieuw_lezen_ziet_wat_er_veranderde() {
    let map = repo("lezer");
    let mut lezer = Lezer::default();
    let mut kort = |map: &Path| {
        let kort = |r: Repo| -> Vec<_> {
            r.branches.iter().map(|b| (b.naam.clone(), b.h.clone(), b.basis.clone(), b.uniek, b.eigen.len(), b.oud.len(), b.wijzigingen)).collect()
        };
        let (oud, nieuw) = (kort(lezer.lees(map, DIEP).unwrap().unwrap()), kort(lees(map)));
        assert_eq!(oud, nieuw);
        nieuw
    };
    kort(&map);
    gemerged(&map, "x");
    schrijf(&map, "a.txt", "wip\n");
    let voor = kort(&map);
    g(&map, &["stash", "-q"]);
    g(&map, &["commit", "-q", "--amend", "-m", "anders"]);
    g(&map, &["branch", "-q", "-D", "x"]);
    g(&map, &["reflog", "expire", "--expire=now", "--all"]);
    g(&map, &["stash", "clear"]);
    g(&map, &["gc", "-q", "--prune=now"]);
    schrijf(&map, "a.txt", "b\n");
    commit_pad(&map, "b", &["a.txt"]);
    assert_ne!(kort(&map), voor);
    weg(&map);
}

#[test]
#[ignore]
fn meet() {
    for map in std::env::var("MEET").unwrap().split(':') {
        let mut lezer = Lezer::default();
        for keer in ["eerste", "tweede", "derde"] {
            let t = std::time::Instant::now();
            let r = lezer.lees(Path::new(map), DIEP).unwrap().unwrap();
            eprintln!("{map}: {keer} keer {:?}, {} branches, {} gemerged", t.elapsed(), r.branches.len(), r.branches.iter().filter(|b| b.merged_into.is_some()).count());
        }
    }
}
