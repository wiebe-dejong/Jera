//! De oude sessies van een tab. Die van Claude Code staan in `~/.claude/projects/<map>/<sessie-id>.jsonl`,
//! zie `research/sessies.md`; die van Codex, Antigravity en Gebo in hun database, zie
//! `research/codex-antigravity.md` en `research/opencode.md`.

use std::{
    collections::HashSet,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::artifacts::rijen;
use crate::claude;
use crate::documenten::ontcijfer;
use crate::venster::Soort;

pub struct Oud {
    pub soort: Soort,
    pub id: String,
    pub map: PathBuf,
    pub titel: String,
    /// Het laatste bericht.
    pub tijd: SystemTime,
}

/// Zo ver lees ik in een gesprek naar de titel en de map. Een gesprek kan tientallen MB zijn.
const KOP: u64 = 2 << 20;

/// Per programma zijn database onder de thuismap en de vraag naar de gesprekken die ik zelf voerde:
/// het id, de map, de titel en de tijd in milliseconden. Een gesprek zonder titel telt niet mee, een
/// subagent en wat ik archiveerde ook niet. Codex noemt een gesprek van `codex exec` in `source`;
/// Antigravity geeft er een van `agy -p` geen titel.
const DATABASES: [(Soort, &str, &str); 3] = [
    (
        Soort::Codex,
        ".codex/state_5.sqlite",
        "select id, cwd as map, name as titel, updated_at * 1000 as tijd from threads
         where source in ('cli', 'vscode') and archived = 0 and name <> ''",
    ),
    (
        Soort::Antigravity,
        ".gemini/antigravity-cli/conversation_summaries.db",
        "select conversation_id as id, json_extract(workspace_uris, '$[0]') as map, title as titel,
         cast(strftime('%s', last_modified_time) as integer) * 1000 as tijd from conversation_summaries
         where title <> '' and parent_conversation_id = '' and json_valid(workspace_uris)",
    ),
    (
        Soort::Gebo,
        ".local/share/opencode/opencode-fork.db",
        "select id, directory as map, title as titel, time_updated as tijd from session_v2
         where title <> '' and parent_id is null and time_archived is null",
    ),
];

/// De oude sessies onder `root`, de nieuwste eerst.
pub fn lees(root: &Path) -> Vec<Oud> {
    let mut uit = van_claude(root);
    // Onder de thuismap ligt elk project: daar tellen alleen de sessies in de map zelf.
    let thuis = root == crate::thuis();
    for (soort, db, vraag) in DATABASES {
        let oud = uit_database(soort, &crate::thuis().join(db), vraag);
        uit.extend(oud.into_iter().filter(|oud| if thuis { oud.map == root } else { oud.map.starts_with(root) }));
    }
    uit.sort_by_key(|oud| std::cmp::Reverse(oud.tijd));
    uit
}

fn uit_database(soort: Soort, db: &Path, vraag: &str) -> Vec<Oud> {
    let oud = |rij: &serde_json::Value| {
        let map = rij["map"].as_str()?;
        Some(Oud {
            soort,
            id: rij["id"].as_str()?.to_string(),
            // Antigravity bewaart de map als link.
            map: match map.strip_prefix("file://") {
                Some(pad) => PathBuf::from(ontcijfer(pad)),
                None => PathBuf::from(map),
            },
            titel: rij["titel"].as_str()?.to_string(),
            tijd: SystemTime::UNIX_EPOCH + Duration::from_millis(rij["tijd"].as_u64()?),
        })
    };
    rijen(db, vraag).iter().filter_map(oud).collect()
}

/// De oude sessies van Claude Code. Sessies die nu draaien en sessies zonder titel staan er niet in.
fn van_claude(root: &Path) -> Vec<Oud> {
    // De sessies die nu draaien, in Jera of elders.
    let draait: HashSet<String> =
        claude::sessies().iter().filter_map(|json| json["sessionId"].as_str().map(str::to_string)).collect();
    // De map van een submap begint met die van `root`; de map zelf staat in het gesprek.
    let code = claude::projectcode(root);
    // Onder de thuismap ligt elk project: daar tellen alleen de sessies in de map zelf.
    let thuis = root == crate::thuis();
    let mut uit = Vec::new();
    let Ok(projecten) = std::fs::read_dir(claude::map().join("projects")) else { return uit };
    for project in projecten.flatten() {
        let naam = project.file_name().to_string_lossy().into_owned();
        if !naam.starts_with(&code) || (thuis && naam != code) {
            continue;
        }
        let Ok(gesprekken) = std::fs::read_dir(project.path()) else { continue };
        for gesprek in gesprekken.flatten() {
            let pad = gesprek.path();
            if pad.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let id = pad.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if draait.contains(&id) {
                continue;
            }
            let Some((map, titel)) = kop(&pad) else { continue };
            if !map.starts_with(root) || (thuis && map != root) {
                continue;
            }
            let tijd = gesprek.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            uit.push(Oud { soort: Soort::Claude, id, map, titel, tijd });
        }
    }
    uit
}

/// De map en de titel uit het begin van een gesprek.
fn kop(pad: &Path) -> Option<(PathBuf, String)> {
    let bestand = std::fs::File::open(pad).ok()?;
    let (mut map, mut titel) = (None, None);
    for regel in BufReader::new(bestand.take(KOP)).lines() {
        let Ok(regel) = regel else { break };
        // Een regel met `cwd` als JSON lezen: in de tekst kan een pad escapes hebben.
        if map.is_none() && regel.contains("\"cwd\":") {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&regel) {
                map = json["cwd"].as_str().map(PathBuf::from);
            }
        }
        if titel.is_none() && regel.contains("\"ai-title\"") {
            let json: serde_json::Value = serde_json::from_str(&regel).ok()?;
            titel = json["aiTitle"].as_str().map(str::to_string);
        }
        if map.is_some() && titel.is_some() {
            break;
        }
    }
    Some((map?, titel?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Per programma één gesprek dat meetelt, en van elke soort die wegvalt een.
    #[test]
    fn uit_de_databases() {
        let tabellen = [
            "create table threads (id text, cwd text, name text, updated_at integer, source text, archived integer);
             insert into threads values ('goed', '/x/mijn map', 'Titel', 5, 'cli', 0), ('exec', '/x', 'Titel', 5, 'exec', 0),
             ('sub', '/x', 'Titel', 5, '{\"subagent\":{}}', 0), ('naamloos', '/x', null, 5, 'cli', 0), ('weg', '/x', 'Titel', 5, 'cli', 1);",
            "create table conversation_summaries (conversation_id text, workspace_uris text, title text, last_modified_time text, parent_conversation_id text);
             insert into conversation_summaries values ('goed', '[\"file:///x/mijn%20map\"]', 'Titel', '1970-01-01 00:00:05.957037+00:00', ''),
             ('print', '[\"file:///x\"]', '', '1970-01-01 00:00:05+00:00', ''), ('sub', '[\"file:///x\"]', 'Titel', '1970-01-01 00:00:05+00:00', 'goed'),
             ('zonder map', '[]', 'Titel', '1970-01-01 00:00:05+00:00', ''), ('kapot', '', 'Titel', '1970-01-01 00:00:05+00:00', '');",
            "create table session_v2 (id text, directory text, title text, time_updated integer, parent_id text, time_archived integer);
             insert into session_v2 values ('goed', '/x/mijn map', 'Titel', 5000, null, null), ('sub', '/x', 'Titel', 5000, 'goed', null),
             ('weg', '/x', 'Titel', 5000, null, 1), ('naamloos', '/x', null, 5000, null, null);",
        ];
        let map = std::env::temp_dir().join(format!("jera-oud-{}", std::process::id()));
        std::fs::create_dir_all(&map).unwrap();
        for ((soort, _, vraag), tabel) in DATABASES.into_iter().zip(tabellen) {
            let db = map.join(format!("{soort:?}.db"));
            assert!(std::process::Command::new("/usr/bin/sqlite3").arg(&db).arg(format!("pragma journal_mode = wal; {tabel}")).status().unwrap().success());
            // Netjes afgesloten staat er geen `-wal` naast. De sqlite3 van macOS laat die staan.
            for naast in ["wal", "shm"] {
                let _ = std::fs::remove_file(map.join(format!("{soort:?}.db-{naast}")));
            }
            let oud = uit_database(soort, &db, vraag);
            assert_eq!(oud.len(), 1, "{soort:?}");
            assert_eq!((oud[0].id.as_str(), oud[0].titel.as_str(), oud[0].map.as_path()), ("goed", "Titel", Path::new("/x/mijn map")));
            assert_eq!(oud[0].tijd, SystemTime::UNIX_EPOCH + Duration::from_secs(5));
        }
        std::fs::remove_dir_all(map).unwrap();
    }
}
