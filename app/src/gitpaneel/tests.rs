use super::{Arc, BOCHT, Branch, Indeling, LIJN, PathBuf, RHMIN, RUIT, Repo, Staat, Tekening, Vorm, git, indeling::x, teken, thema};
use std::path::Path;

fn lees(map: &Path, diep: usize) -> Indeling {
    Indeling::new(Arc::new(git::Lezer::default().lees(map, diep).unwrap().unwrap()), &Staat::default())
}

fn g(map: &Path, minuut: i64, args: &[&str]) -> String {
    let datum = format!("@{} +0000", 1_700_000_000 + minuut * 60);
    let uit = crate::programma::git().env("GIT_AUTHOR_DATE", &datum).env("GIT_COMMITTER_DATE", &datum).arg("-C").arg(map).args(args).output().unwrap();
    assert!(uit.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&uit.stderr));
    String::from_utf8_lossy(&uit.stdout).trim().to_string()
}

fn commit(map: &Path, minuut: i64, naam: &str) {
    std::fs::write(map.join(naam), naam).unwrap();
    g(map, minuut, &["add", "-A"]);
    g(map, minuut, &["commit", "-q", "-m", naam]);
}

fn proef(naam: &str, merge: bool, dataveiligheid: bool) -> PathBuf {
    let wortel = std::env::temp_dir().join(format!("jera-gitpaneel-{naam}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&wortel);
    let map = wortel.join("werk");
    std::fs::create_dir_all(&map).unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"]] {
        g(&map, 0, args);
    }
    commit(&map, 0, "a");
    g(&map, 1, &["switch", "-q", "-c", "staging"]);
    commit(&map, 1, "s0");
    commit(&map, 2, "s1");
    g(&map, 3, &["switch", "-q", "-c", "tweestaps"]);
    commit(&map, 3, "t1");
    g(&map, 4, &["switch", "-q", "staging"]);
    commit(&map, 4, "s2");
    if merge {
        g(&map, 5, &["switch", "-q", "tweestaps"]);
        g(&map, 5, &["merge", "-q", "--no-ff", "-m", "Merge branch 'staging' into tweestaps", "staging"]);
    }
    if dataveiligheid {
        g(&map, 6, &["branch", "dataveiligheid", "tweestaps"]);
    }
    g(&map, 6, &["switch", "-q", "main"]);
    let origin = wortel.join("origin.git");
    g(&map, 6, &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    g(&map, 6, &["remote", "add", "origin", origin.to_str().unwrap()]);
    g(&map, 6, &["push", "-q", "origin", "main", "staging", "tweestaps"]);
    map
}

fn branch<'a>(repo: &'a Repo, naam: &str) -> &'a Branch {
    repo.branches.iter().find(|b| b.naam == naam).unwrap()
}

fn zijtakje(naam: &str, merge: bool, dataveiligheid: bool) {
    let map = proef(naam, merge, dataveiligheid);
    let ind = lees(&map, git::DIEP);
    let repo = ind.repo.clone();
    let y = |h: &str| ind.ys[ind.rij[h]];
    let door = |naam: &str| ind.l[ind.lane[naam]].door;
    let tek = teken(&ind, &Staat::default(), 0.0, ind.breed, ind.breed, 2000.0, &thema::DONKER);
    let lijnen: Vec<&Vec<(f32, f32)>> = tek.onder.iter().filter_map(|v| if let Vorm::Lijn { punten, .. } = v { Some(punten) } else { None }).collect();
    let tak = branch(&repo, "tweestaps");
    let (xs, xt, yt) = (x(ind.lane["staging"]), x(ind.lane["tweestaps"]), y(&tak.h));
    let aftak = g(&map, 0, &["rev-parse", "staging~1"]);

    assert_eq!(tak.basis.as_deref(), Some("staging"));
    assert_eq!(tak.mb.as_ref().unwrap().h, aftak);
    assert!(!door("tweestaps"));
    assert!(lijnen.contains(&&vec![(xs, y(&aftak)), (xt + LIJN / 2.0, y(&aftak))]));
    let bolletjes = tek.boven.iter().filter(|v| matches!(v, Vorm::Bol { x, .. } if *x == xt)).count();
    assert_eq!(bolletjes, usize::from(merge));
    let bocht = lijnen.iter().any(|p| p[0] == (xs, yt + BOCHT) && p.last().is_some_and(|e| (e.0 - xt).abs() < 0.01 && (e.1 - yt).abs() < 0.01));
    let ruit = tek.boven.iter().any(|v| matches!(v, Vorm::Ruit { x, y, r, .. } if (*x, *y, *r) == (xt, yt, RUIT)));
    assert_eq!((bocht, ruit), (merge, merge));
    if dataveiligheid {
        assert_eq!(branch(&repo, "dataveiligheid").basis.as_deref(), Some("tweestaps"));
        assert!(lijnen.contains(&&vec![(xt, yt), (x(ind.lane["dataveiligheid"]) + LIJN / 2.0, yt)]));
    }
    let _ = std::fs::remove_dir_all(map.parent().unwrap());
}

#[test]
fn zijtakje_na_een_merge_van_de_basis_met_een_branch_eraan() {
    zijtakje("merge-branch", true, true);
}

#[test]
fn zijtakje_na_een_merge_van_de_basis() {
    zijtakje("merge", true, false);
}

#[test]
fn zijtakje_met_een_branch_eraan() {
    zijtakje("branch", false, true);
}

#[test]
fn zijtakje_zonder_meer() {
    zijtakje("kaal", false, false);
}

#[test]
fn eerder_afgetakt_dan_zijn_basis_loopt_door() {
    let map = proef("eerder", false, false);
    g(&map, 7, &["switch", "-q", "-c", "combinatie", "staging~2"]);
    commit(&map, 7, "c1");
    g(&map, 8, &["merge", "-q", "--no-ff", "-m", "Merge branch 'tweestaps' into combinatie", "tweestaps"]);
    g(&map, 8, &["switch", "-q", "main"]);
    let ind = lees(&map, git::DIEP);
    let repo = ind.repo.clone();
    let door = |naam: &str| ind.l[ind.lane[naam]].door;
    let combinatie = branch(&repo, "combinatie");

    assert_eq!(combinatie.basis.as_deref(), Some("tweestaps"));
    assert!(door("combinatie"));
    assert!(!door("tweestaps"));
    let _ = std::fs::remove_dir_all(map.parent().unwrap());
}

#[test]
fn scrollen_naar_het_verleden() {
    let map = std::env::temp_dir().join(format!("jera-gitpaneel-scroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&map);
    std::fs::create_dir_all(&map).unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"]] {
        g(&map, 0, args);
    }
    for dag in 0..40 {
        commit(&map, dag * 24 * 60, &format!("c{dag}"));
    }
    let hh = 400.0;
    let teken_op = |ind: &Indeling, schuif: f32| teken(ind, &Staat::default(), schuif, 270.0, 270.0, hh, &thema::DONKER);
    let kop = |tek: &Tekening| tek.kop.iter().filter_map(|v| if let Vorm::Tekst { x, y, tekst, .. } = v { Some((*x, *y, tekst.clone())) } else { None }).collect::<Vec<_>>();

    let repo = lees(&map, 20);
    assert!(repo.repo.branches[0].meer);
    let boven = teken_op(&repo, 0.0);
    assert!(!boven.lees_verder);
    assert_eq!((boven.schuif, boven.vanaf), (0.0, 0.0));
    let onder = teken_op(&repo, 1e6);
    assert!(onder.lees_verder);
    assert!(onder.schuif > 0.0 && onder.schuif < 1e6);
    assert_eq!(kop(&onder), kop(&boven));

    let repo = lees(&map, 80);
    assert!(!repo.repo.branches[0].meer);
    let eind = teken_op(&repo, 1e6);
    assert!(!eind.lees_verder);
    assert!(eind.schuif > onder.schuif);
    let laagste = eind.boven.iter().filter_map(|v| if let Vorm::Bol { y, .. } = v { Some(*y) } else { None }).fold(0.0, f32::max);
    assert!(laagste > hh - 3.0 * RHMIN && laagste < hh, "{laagste}");
    let _ = std::fs::remove_dir_all(&map);
}

#[test]
fn honderden_branches_met_lange_namen() {
    let map = std::env::temp_dir().join(format!("jera-gitpaneel-veel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&map);
    std::fs::create_dir_all(&map).unwrap();
    for args in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"]] {
        g(&map, 0, args);
    }
    commit(&map, 0, "m0");
    let lang = "x".repeat(100);
    for i in 0..200 {
        g(&map, i, &["switch", "-q", "-c", &format!("feat/{i}-{lang}"), "main"]);
        commit(&map, i, &format!("w{i}"));
    }
    let ind = lees(&map, git::DIEP);
    assert_eq!(ind.repo.branches.len(), 201);
    assert!(ind.l.len() <= 16, "{}", ind.l.len());
    assert_eq!(ind.verborgen, 201 - ind.l.len());
    assert!(ind.vanzelf() <= 560.0);
    assert!(ind.lane.contains_key("main") && ind.lane.keys().any(|n| n.starts_with("feat/199-")));

    let staat = Staat { alles: true, ..Staat::default() };
    let alles = Indeling::new(ind.repo.clone(), &staat);
    assert_eq!((alles.l.len(), alles.verborgen), (201, ind.verborgen));
    for schuif in [0.0, 1000.0, 1e6] {
        let tek = teken(&alles, &staat, schuif, alles.breed, 300.0, 600.0, &thema::DONKER);
        assert!(tek.doelen.iter().any(|d| matches!(d.klik, super::Klik::Meer)) || tek.schuif > 0.0);
        assert!(tek.kop.iter().filter(|v| matches!(v, Vorm::Tekst { .. })).count() < 80, "alleen de namen in beeld");
    }
    let _ = std::fs::remove_dir_all(&map);
}

#[test]
fn pijlen_door_de_graaf() {
    use super::{Doel, Klik, stap, volgorde};
    let doel = |x: f32, y: f32, punt: bool, lijn: Option<usize>, klik: Klik| Doel { x, y, rx: 9.0, ry: 9.0, punt, lijn, klik };
    let branch = |naam: &str| Klik::Branch(naam.into());
    let doelen = [
        doel(22.0, 90.0, true, Some(0), branch("main")),
        doel(65.0, 70.0, true, Some(1), Klik::Groep("b".into())),
        doel(65.0, 50.0, true, Some(1), Klik::Commit("b".into())),
        doel(40.0, 8.0, false, Some(0), branch("main")),
        doel(80.0, 26.0, false, Some(1), branch("b")),
        doel(200.0, 16.0, false, None, Klik::Agents),
        doel(150.0, 16.0, false, None, Klik::Meer),
    ];
    let rij = volgorde(&doelen);
    assert_eq!(rij, [6, 5, 3, 4, 2, 1]);
    let naar = |nu, toets| stap(&doelen, &rij, nu, toets);
    assert_eq!(["up", "down", "left", "right"].map(|toets| naar(3, toets)), [Some(2), Some(4), Some(2), Some(3)]);
    assert_eq!([naar(0, "right"), naar(2, "right"), naar(5, "left"), naar(5, "down"), naar(0, "up")], [Some(1), Some(3), Some(3), Some(5), Some(0)]);
    assert_eq!((naar(4, "x"), stap(&[], &[], 0, "down")), (None, None));
}

#[test]
fn dieper_lezen_houdt_op() {
    let stappen: Vec<usize> = std::iter::successors(Some(git::DIEP), |d| super::dieper(*d)).take(50).collect();
    assert!(stappen.len() < 10 && stappen.is_sorted());
    assert_eq!(stappen.last(), Some(&git::MEEST));
}

#[test]
#[ignore = "meting"]
fn meet_tekenen() {
    let ind = lees(Path::new(&std::env::var("MEET").unwrap()), git::DIEP);
    for alles in [false, true] {
        let staat = Staat { alles, ..Staat::default() };
        let nu = std::time::Instant::now();
        let ind = Indeling::new(ind.repo.clone(), &staat);
        let uit = nu.elapsed();
        let nu = std::time::Instant::now();
        let tek = teken(&ind, &staat, 2000.0, ind.breed, 300.0, 900.0, &thema::DONKER);
        println!("alles {alles}: {} lijnen, uitrekenen {uit:?}, tekenen {:?}, {} vormen", ind.l.len(), nu.elapsed(), tek.onder.len() + tek.boven.len() + tek.kop.len());
    }
}
