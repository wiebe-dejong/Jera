use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime},
};

use crate::artifacts::rijen;
use crate::claude;
use crate::documenten::ontcijfer;
use crate::opslag::slot;
use crate::venster::Soort;

pub struct Oud {
    pub soort: Soort,
    pub id: String,
    pub map: PathBuf,
    pub titel: String,
    pub tijd: SystemTime,
}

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

pub fn lees(root: &Path) -> Vec<Oud> {
    let mut uit = van_claude(root);
    let thuis = root == crate::thuis();
    for (soort, db, vraag) in DATABASES {
        let oud = uit_database(soort, &crate::thuis().join(db), vraag);
        uit.extend(oud.into_iter().filter(|oud| if thuis { oud.map == root } else { oud.map.starts_with(root) }));
    }
    let mut mappen: HashMap<PathBuf, bool> = HashMap::new();
    uit.retain(|oud| *mappen.entry(oud.map.clone()).or_insert_with(|| oud.map.is_dir()));
    uit.sort_by_key(|oud| std::cmp::Reverse(oud.tijd));
    uit
}

fn uit_database(soort: Soort, db: &Path, vraag: &str) -> Vec<Oud> {
    let oud = |rij: &serde_json::Value| {
        let map = rij["map"].as_str()?;
        Some(Oud {
            soort,
            id: rij["id"].as_str()?.to_string(),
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

fn van_claude(root: &Path) -> Vec<Oud> {
    let draait: HashSet<String> =
        claude::sessies().iter().filter_map(|json| json["sessionId"].as_str().map(str::to_string)).collect();
    let code = claude::projectcode(root);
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
            let Ok(info) = gesprek.metadata() else { continue };
            let (Some(map), Some(titel)) = kop(&pad, info.len()) else { continue };
            if !map.starts_with(root) || (thuis && map != root) {
                continue;
            }
            let tijd = info.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            uit.push(Oud { soort: Soort::Claude, id, map, titel, tijd });
        }
    }
    uit
}

type Kop = (Option<PathBuf>, Option<String>);

pub fn kop(pad: &Path, lengte: u64) -> Kop {
    static GELEZEN: Mutex<Option<HashMap<PathBuf, (u64, Kop)>>> = Mutex::new(None);
    let lengte = lengte.min(claude::KOP);
    if let Some((toen, kop)) = slot(&GELEZEN).get_or_insert_default().get(pad) {
        if *toen == lengte || (kop.0.is_some() && kop.1.is_some()) {
            return kop.clone();
        }
    }
    let kop = claude::kop(pad, true);
    slot(&GELEZEN).get_or_insert_default().insert(pad.to_path_buf(), (lengte, kop.clone()));
    kop
}

#[cfg(test)]
mod tests {
    use super::*;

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
