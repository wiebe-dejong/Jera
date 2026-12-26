//! Of Jera een repo vanzelf mag lezen. Wie een map met `.git` erin krijgt, krijgt ook de config van een ander, en
//! daarin kan een programma staan dat al bij `git status` of `git fetch` start.

use std::path::{Path, PathBuf};

use super::draai::{self, Fout, LEZEN, Loop, Soort};

/// In orde als de repo zelf geen programma's laat starten, of als ik in Claude Code al zei dat ik de map vertrouw.
pub fn mag_lezen(map: &Path) -> Result<(), Fout> {
    let sleutels = programmas(map)?;
    if sleutels.is_empty() || in_claude(&claude_config(), map) {
        return Ok(());
    }
    Err(Fout::new(Soort::NietVertrouwd, sleutels.join("\n")))
}

/// De instellingen uit de config van de repo die bij het lezen of ophalen een programma starten. `core.fsmonitor` en
/// hooks horen er niet bij: die zet `draai` uit.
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
                | ("protocol", _)
        );
        if start && matches!(bereik, "local" | "worktree") && !sleutels.iter().any(|s| s == sleutel) {
            sleutels.push(sleutel.to_string());
        }
    }
    Ok(sleutels)
}

/// Waar Claude Code bewaart welke mappen ik vertrouw: naast `~/.claude`, of in de verlegde map.
fn claude_config() -> PathBuf {
    let (map, thuis) = (crate::claude::map(), crate::thuis());
    if map == thuis.join(".claude") { thuis.join(".claude.json") } else { map.join(".claude.json") }
}

/// Of deze map, of een map erboven, in Claude Code vertrouwd is.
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
    use crate::git::proef::*;

    /// Een repo als zip krijgen en openen mag niets van een ander starten, ook niet via een ander configbestand.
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
}
