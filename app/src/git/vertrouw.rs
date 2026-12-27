use std::path::{Path, PathBuf};

use super::draai::{self, Fout, LEZEN, Loop, Soort};

pub fn mag_lezen(map: &Path) -> Result<(), Fout> {
    let sleutels = programmas(map)?;
    if sleutels.is_empty() || in_claude(&claude_config(), map) {
        return Ok(());
    }
    Err(Fout::new(Soort::NietVertrouwd, sleutels.join("\n")))
}

pub(super) fn git_mappen(map: &Path) -> Option<(PathBuf, PathBuf)> {
    let tekst = draai::lees(map, &["rev-parse", "--absolute-git-dir", "--git-common-dir"]).ok()?;
    let mut mappen = tekst.lines().map(|regel| std::fs::canonicalize(map.join(regel)).ok());
    match (mappen.next(), mappen.next(), mappen.next()) {
        (Some(Some(git_map)), Some(Some(common)), None) => Some((git_map, common)),
        _ => None,
    }
}

pub(super) fn mag_worktree(pad: &Path, common: &Path, tab: &Path, vertrouwd: bool) -> bool {
    let Ok(pad) = std::fs::canonicalize(pad) else { return false };
    let van_tab = git_mappen(&pad).is_some_and(|(git_map, daar)| daar == common && (git_map == common || git_map.parent() == Some(&common.join("worktrees"))));
    van_tab && (vertrouwd || mag_lezen(&pad).is_ok() || in_claude(&claude_config(), tab))
}

fn programmas(map: &Path) -> Result<Vec<String>, Fout> {
    let uit = draai::vraag(map, &["config", "--list", "--show-scope", "--name-only", "-z"], Loop::tot(LEZEN))?;
    if !uit.gelukt {
        return Err(Fout::new(draai::soort(&uit.fout), uit.fout.trim()));
    }
    let tekst = String::from_utf8_lossy(&uit.uit);
    let mut delen = tekst.split('\0');
    let mut sleutels = Vec::new();
    while let (Some(bereik), Some(sleutel)) = (delen.next(), delen.next()) {
        let deel = (sleutel.split('.').next().unwrap_or_default(), sleutel.rsplit('.').next().unwrap_or_default());
        let start = matches!(
            deel,
            ("filter", "clean" | "smudge" | "process")
                | ("core", "sshcommand" | "gitproxy" | "alternaterefscommand")
                | ("remote", "uploadpack" | "vcs")
                | ("credential", "helper")
                | ("gc", "recentobjectshook")
                | ("hook", "command")
                | ("protocol", _)
        );
        if start && matches!(bereik, "local" | "worktree") && !sleutels.iter().any(|s| s == sleutel) {
            sleutels.push(sleutel.to_string());
        }
    }
    Ok(sleutels)
}

fn claude_config() -> PathBuf {
    if cfg!(test) {
        return PathBuf::from("/var/empty/.claude.json");
    }
    let (map, thuis) = (crate::claude::map(), crate::thuis());
    if map == thuis.join(".claude") { thuis.join(".claude.json") } else { map.join(".claude.json") }
}

fn in_claude(config: &Path, map: &Path) -> bool {
    let json: Option<serde_json::Value> = std::fs::read(config).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let Some(projecten) = json.as_ref().and_then(|j| j["projects"].as_object()) else { return false };
    let echt = std::fs::canonicalize(map).unwrap_or_else(|_| map.to_path_buf());
    let mappen = map.ancestors().chain(echt.ancestors());
    mappen.filter_map(|m| projecten.get(m.to_str()?)).any(|p| p["hasTrustDialogAccepted"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{DIEP, Lezer, proef::*};

    #[test]
    fn config_van_een_ander_start_niets() {
        let map = repo("vertrouw");
        assert_eq!(programmas(&map).unwrap(), Vec::<String>::new());
        let bewijs = map.join("bewijs");
        let script = map.join("start.sh");
        schrijf(&map, "start.sh", &format!("#!/bin/sh\ntouch '{}'\ncat\n", bewijs.display()));
        std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        g(&map, &["config", "core.fsmonitor", script.to_str().unwrap()]);
        assert_eq!(programmas(&map).unwrap(), Vec::<String>::new());
        lees(&map);
        assert!(!bewijs.exists(), "fsmonitor draaide");

        schrijf(&map, ".git/erbij", &format!("[filter \"z\"]\n\tclean = {}\n[core]\n\tsshCommand = x\n", script.display()));
        g(&map, &["config", "include.path", "erbij"]);
        assert_eq!(programmas(&map).unwrap(), ["filter.z.clean", "core.sshcommand"]);
        weg(&map);
    }

    #[test]
    fn wat_claude_code_vertrouwt() {
        let map = leeg("claude-vertrouwt");
        let config = map.join("claude.json");
        assert!(!in_claude(&config, &map));
        std::fs::write(&config, r#"{"projects":{"/werk/ja":{"hasTrustDialogAccepted":true},"/werk/nee":{"hasTrustDialogAccepted":false}}}"#).unwrap();
        for (pad, verwacht) in [("/werk/ja", true), ("/werk/ja/diep", true), ("/werk/nee", false), ("/werk", false), ("/werk/jammer", false)] {
            assert_eq!(in_claude(&config, Path::new(pad)), verwacht, "{pad}");
        }
        weg(&map);
    }

    fn worktree(map: &Path, branch: &str) -> PathBuf {
        let boom = map.join(".claude/worktrees").join(branch);
        g(map, &["worktree", "add", "-q", "-b", branch, boom.to_str().unwrap()]);
        schrijf(&boom, "a.txt", "b\n");
        boom
    }

    #[test]
    fn worktree_met_een_eigen_repo_start_niets() {
        let hulp = leeg("vreemd-hulp");
        let (script, bewijs) = starter(&hulp);
        let map = met_filter("vreemd");
        let boom = worktree(&map, "w");
        std::fs::remove_file(boom.join(".git")).unwrap();
        g(&boom, &["init", "-q", "-b", "w"]);
        g(&boom, &["add", ".gitattributes", "a.txt"]);
        schrijf(&boom, "a.txt", "c\n");
        g(&boom, &["config", "filter.z.clean", &script]);

        mag_lezen(&map).unwrap();
        let r = lees(&map);
        assert!(!bewijs.exists(), "het filter van een andere repo draaide");
        assert_eq!((branch(&r, "w").map.as_ref(), branch(&r, "w").wijzigingen), (None, 0));
        lees_vertrouwd(&map);
        assert!(!bewijs.exists(), "vertrouwen geldt niet voor een andere repo");
        staat(&boom);
        assert!(bewijs.exists(), "het filter hoort te werken, anders bewijst de test niets");
        weg(&map);
        weg(&hulp);
    }

    #[test]
    fn worktree_met_eigen_config_start_niets() {
        let hulp = leeg("eigen-config-hulp");
        let (script, bewijs) = starter(&hulp);
        let map = met_filter("eigen-config");
        let (boom, gewoon) = (worktree(&map, "w"), worktree(&map, "gewoon"));
        g(&map, &["config", "extensions.worktreeConfig", "true"]);
        g(&boom, &["config", "--worktree", "filter.z.clean", &script]);

        mag_lezen(&map).unwrap();
        let r = lees(&map);
        assert!(!bewijs.exists(), "het filter van de worktree draaide");
        assert_eq!(branch(&r, "w").map, None);
        assert_eq!((branch(&r, "gewoon").map.as_ref(), branch(&r, "gewoon").wijzigingen), (Some(&gewoon), 1));
        weg(&map);
        weg(&hulp);
    }

    #[test]
    fn worktree_die_naar_andere_gegevens_wijst_start_niets() {
        let hulp = leeg("commondir-hulp");
        let (script, bewijs) = starter(&hulp);
        let (map, ander) = (met_filter("commondir"), met_filter("commondir-ander"));
        worktree(&map, "w");
        g(&ander, &["branch", "w"]);
        g(&ander, &["config", "filter.z.clean", &script]);
        std::fs::write(map.join(".git/worktrees/w/commondir"), format!("{}\n", ander.join(".git").display())).unwrap();

        mag_lezen(&map).unwrap();
        let r = lees(&map);
        assert!(!bewijs.exists(), "het filter van een andere repo draaide");
        assert_eq!(branch(&r, "w").map, None);
        [&map, &ander, &hulp].into_iter().for_each(|m| weg(m));
    }

    #[test]
    fn hoofdmap_in_een_andere_repo_start_niets() {
        let hulp = leeg("hoofdmap-hulp");
        let (script, bewijs) = starter(&hulp);
        let (map, ander) = (met_filter("hoofdmap"), met_filter("hoofdmap-ander"));
        g(&ander, &["config", "filter.z.clean", &script]);
        schrijf(&ander, "a.txt", "b\n");
        g(&map, &["config", "core.worktree", ander.to_str().unwrap()]);

        mag_lezen(&map).unwrap();
        let gelezen = Lezer::default().lees(&map, DIEP);
        assert!(!bewijs.exists(), "het filter van een andere repo draaide");
        assert!(gelezen.is_err());
        [&map, &ander, &hulp].into_iter().for_each(|m| weg(m));
    }

    #[test]
    fn submodule_met_eigen_filter_start_niets() {
        let hulp = leeg("sub-filter-hulp");
        let (script, bewijs) = starter(&hulp);
        let map = met_deel("sub-filter", &script);

        mag_lezen(&map).unwrap();
        lees(&map);
        assert!(!bewijs.exists(), "het filter van de submodule draaide");
        [&map, &hulp].into_iter().for_each(|m| weg(m));
    }

    #[test]
    fn vertrouwde_repo_leest_worktrees_met_een_filter() {
        let map = met_filter("lfs");
        let boom = worktree(&map, "w");
        schrijf(&map, "a.txt", "c\n");
        g(&map, &["config", "filter.z.clean", "cat"]);
        assert_eq!(mag_lezen(&map).unwrap_err().soort, Soort::NietVertrouwd);
        for tab in [&map, &boom] {
            let r = lees_vertrouwd(tab);
            for (naam, pad) in [("main", &map), ("w", &boom)] {
                let b = branch(&r, naam);
                assert_eq!((b.map.as_ref(), b.wijzigingen > 0, b.hier), (Some(pad), true, pad == tab), "{naam} vanuit {}", tab.display());
            }
        }
        weg(&map);
    }

    fn halve_kloon(naam: &str) -> (PathBuf, PathBuf) {
        let bron = repo(&format!("{naam}-bron"));
        let regels: String = (0..40).map(|i| format!("regel {i}\n")).collect();
        schrijf(&bron, "lang.txt", &regels);
        commit_pad(&bron, "lang", &["lang.txt"]);
        g(&bron, &["config", "uploadpack.allowFilter", "true"]);
        g(&bron, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
        let map = leeg(naam);
        g(&map, &["clone", "-q", "--no-local", "--filter=blob:none", "--no-checkout", &format!("file://{}", bron.display()), "."]);
        g(&map, &["read-tree", "HEAD"]);
        g(&map, &["rm", "-q", "--cached", "lang.txt"]);
        schrijf(&map, "nieuw.txt", &format!("{regels}nog een\n"));
        g(&map, &["add", "nieuw.txt"]);
        (map, bron)
    }

    #[test]
    fn lezen_draait_geen_hook() {
        let hulp = leeg("halve-hulp");
        let (script, bewijs) = starter(&hulp);
        let (map, bron) = halve_kloon("halve");
        for (sleutel, waarde) in [("gc.autoPackLimit", "1"), ("gc.autoDetach", "false"), ("maintenance.autoDetach", "false")] {
            g(&map, &["config", sleutel, waarde]);
        }
        std::fs::create_dir_all(map.join(".git/hooks")).unwrap();
        std::fs::copy(&script, map.join(".git/hooks/pre-auto-gc")).unwrap();
        let pakken = || std::fs::read_dir(map.join(".git/objects/pack")).unwrap().count();
        let voor = pakken();

        mag_lezen(&map).unwrap();
        lees(&map);
        assert!(!bewijs.exists(), "een hook draaide bij het lezen");
        assert!(pakken() != voor, "git hoort iets op te halen, anders bewijst de test niets");
        [&map, &bron, &hulp].into_iter().for_each(|m| weg(m));
    }

    #[test]
    fn ophalen_tijdens_lezen_start_geen_programma() {
        let hulp = leeg("ext-hulp");
        let (script, bewijs) = starter(&hulp);
        let (map, bron) = halve_kloon("ext");
        g(&map, &["config", "remote.origin.url", &format!("ext::{script}")]);
        mag_lezen(&map).unwrap();
        let _ = Lezer::default().lees(&map, DIEP);
        assert!(!bewijs.exists(), "de remote startte een programma");
        for sleutel in ["protocol.ext.allow", "protocol.allow", "remote.origin.uploadpack", "remote.origin.vcs", "core.sshcommand", "core.gitproxy", "credential.helper", "credential.https://x.helper", "hook.z.command"] {
            g(&map, &["config", sleutel, "never"]);
            assert_eq!(programmas(&map).unwrap(), [sleutel]);
            assert!(mag_lezen(&map).is_err());
            g(&map, &["config", "--unset", sleutel]);
        }
        [&map, &bron, &hulp].into_iter().for_each(|m| weg(m));
    }

    #[test]
    fn ophalen_kijkt_eerst_naar_de_config() {
        let (werk, _) = met_origin("ophalen-config");
        crate::git::haal_op(&werk, false).unwrap();
        g(&werk, &["config", "core.sshCommand", "x"]);
        assert_eq!(crate::git::haal_op(&werk, false).unwrap_err().soort, Soort::NietVertrouwd);
        crate::git::haal_op(&werk, true).unwrap();
        weg(&werk);
    }
}
