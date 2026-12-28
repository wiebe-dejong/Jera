use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use crate::claude::{self, Stempel};
use crate::opslag::slot;

static KLAAR: Mutex<Option<HashMap<PathBuf, SystemTime>>> = Mutex::new(None);

type Gelezen = (Stand, Option<String>);

static GELEZEN: Mutex<BTreeMap<PathBuf, (Stempel, Gelezen)>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stand {
    Bezig,
    Klaar,
    Gestopt,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Agent {
    pub tekst: String,
    pub opdracht: String,
    pub kleur: Option<usize>,
    pub stand: Stand,
    pub bezig_met: Option<String>,
}

const KLEUREN: [&str; 8] = ["blue", "green", "yellow", "purple", "orange", "pink", "cyan", "red"];

const STAART: u64 = 16 << 10;

const STAART_TOOL: u64 = 64 << 10;

pub fn lees(id: &str, cwd: &Path) -> Vec<Agent> {
    let claude = claude::map();
    let map = claude.join("projects").join(claude::projectcode(cwd)).join(id).join("subagents");
    let Ok(bestanden) = std::fs::read_dir(&map) else { return Vec::new() };
    let mut teams: HashMap<String, Vec<String>> = HashMap::new();
    let mut uit: Vec<(SystemTime, Agent)> = Vec::new();
    for bestand in bestanden.flatten() {
        let pad = bestand.path();
        let Some(stam) = pad.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".meta.json")) else {
            continue;
        };
        let geschreven = bestand.metadata().and_then(|m| m.modified()).ok();
        if geschreven.is_some() && slot(&KLAAR).get_or_insert_default().get(&pad) == geschreven.as_ref() {
            continue;
        }
        let Ok(tekst) = std::fs::read_to_string(&pad) else { continue };
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&tekst) else { continue };
        let gesprek = map.join(format!("{stam}.jsonl"));
        let opdracht = meta["description"].as_str().unwrap_or_default().to_string();
        let tekst = meta["name"].as_str().map_or_else(|| opdracht.clone(), str::to_string);
        let (laatste, tool) = gelezen(&gesprek);
        let (kleur, stand) = match meta["teamName"].as_str() {
            Some(team) => {
                let leden = teams.entry(team.to_string()).or_insert_with(|| leden(&claude, team));
                if !leden.contains(&tekst) {
                    continue;
                }
                (meta["color"].as_str().and_then(|k| KLEUREN.iter().position(|c| *c == k)), laatste)
            }
            None => {
                if meta["finished"].as_bool() == Some(true) {
                    if let Some(tijd) = geschreven {
                        slot(&KLAAR).get_or_insert_default().insert(pad, tijd);
                    }
                    continue;
                }
                if laatste == Stand::Gestopt {
                    continue;
                }
                (None, Stand::Bezig)
            }
        };
        let bezig_met = (stand == Stand::Bezig).then_some(tool).flatten();
        let start = std::fs::metadata(&gesprek).and_then(|m| m.created()).unwrap_or(SystemTime::UNIX_EPOCH);
        uit.push((start, Agent { tekst, opdracht, kleur, stand, bezig_met }));
    }
    uit.sort_by_key(|(start, _)| *start);
    uit.into_iter().map(|(_, agent)| agent).collect()
}

fn leden(claude: &Path, naam: &str) -> Vec<String> {
    let Ok(tekst) = std::fs::read_to_string(claude.join("teams").join(naam).join("config.json")) else {
        return Vec::new();
    };
    let Ok(config) = serde_json::from_str::<serde_json::Value>(&tekst) else { return Vec::new() };
    config["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|lid| lid["name"].as_str())
        .filter(|naam| *naam != "team-lead")
        .map(str::to_string)
        .collect()
}

fn staart(gesprek: &Path, lengte: u64) -> String {
    let Ok(mut bestand) = std::fs::File::open(gesprek) else { return String::new() };
    let totaal = bestand.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = bestand.seek(SeekFrom::Start(totaal.saturating_sub(lengte)));
    let mut staart = Vec::new();
    let _ = bestand.read_to_end(&mut staart);
    String::from_utf8_lossy(&staart).into_owned()
}

fn gelezen(gesprek: &Path) -> Gelezen {
    let Some(stempel) = claude::stempel(gesprek) else { return (Stand::Bezig, None) };
    if let Some((_, uit)) = slot(&GELEZEN).get(gesprek).filter(|(toen, _)| *toen == stempel) {
        return uit.clone();
    }
    let uit = (laatste(gesprek), tool(&staart(gesprek, STAART_TOOL)));
    slot(&GELEZEN).insert(gesprek.to_path_buf(), (stempel, uit.clone()));
    uit
}

fn laatste(gesprek: &Path) -> Stand {
    let staart = staart(gesprek, STAART);
    let regel = staart.trim_end().rsplit('\n').next().unwrap_or_default();
    if regel.contains("\"type\":\"assistant\"") && regel.contains("\"stop_reason\":\"end_turn\"") {
        Stand::Klaar
    } else if regel.contains("\"type\":\"user\"") && regel.contains("[Request interrupted by user") {
        Stand::Gestopt
    } else {
        Stand::Bezig
    }
}

fn tool(staart: &str) -> Option<String> {
    staart.lines().rev().find_map(|regel| {
        let regel: serde_json::Value = serde_json::from_str(regel).ok()?;
        if regel["type"] != "assistant" {
            return None;
        }
        let gebruik = regel["message"]["content"].as_array()?.iter().rev().find(|c| c["type"] == "tool_use")?;
        let naam = gebruik["name"].as_str()?;
        let invoer = &gebruik["input"];
        let doel = match naam {
            "Read" | "Edit" | "Write" | "NotebookEdit" => invoer["file_path"]
                .as_str()
                .or(invoer["notebook_path"].as_str())
                .map(|pad| Path::new(pad).file_name().map_or(pad.into(), |n| n.to_string_lossy())),
            "Bash" => invoer["description"].as_str().or(invoer["command"].as_str()).map(Into::into),
            "Grep" | "Glob" => invoer["pattern"].as_str().map(Into::into),
            "WebFetch" => invoer["url"].as_str().map(Into::into),
            "WebSearch" => invoer["query"].as_str().map(Into::into),
            "Agent" | "Task" => invoer["description"].as_str().map(Into::into),
            _ => None,
        };
        Some(match doel {
            Some(doel) => format!("{naam} {}", doel.lines().next().unwrap_or_default()),
            None => naam.to_string(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{Stand, gelezen, tool};

    #[test]
    fn leest_een_gesprek_pas_opnieuw_als_het_veranderde() {
        let map = crate::opslag::testmap("agents-gelezen");
        let pad = map.join("a.jsonl");
        assert_eq!(gelezen(&pad), (Stand::Bezig, None));
        let regel = |naam: &str| format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","name":"{naam}","input":{{}}}}]}}}}"#);
        std::fs::write(&pad, regel("een")).unwrap();
        assert_eq!(gelezen(&pad), (Stand::Bezig, Some("een".into())));
        let toen = std::fs::metadata(&pad).unwrap().modified().unwrap();
        std::fs::write(&pad, regel("nog")).unwrap();
        std::fs::File::options().write(true).open(&pad).unwrap().set_modified(toen).unwrap();
        assert_eq!(gelezen(&pad), (Stand::Bezig, Some("een".into())), "zelfde tijd en maat");
        std::fs::write(&pad, format!("{}\n{}", regel("twee"), r#"{"type":"user","message":"[Request interrupted by user]"}"#)).unwrap();
        assert_eq!(gelezen(&pad), (Stand::Gestopt, Some("twee".into())));
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn tool_met_doel() {
        let staart = concat!(
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"/a/b/agents.rs"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"..."}]}}"#,
            "\n",
            r#"{"type":"api-request"}"#,
        );
        assert_eq!(tool(staart).as_deref(), Some("Read agents.rs"));
    }

    #[test]
    fn laatste_tool_telt() {
        let staart = concat!(
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Grep","input":{"pattern":"status"}}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"cargo test\necho klaar","description":"Run tests"}}]}}"#,
        );
        assert_eq!(tool(staart).as_deref(), Some("Bash Run tests"));
    }

    #[test]
    fn afgekapte_regel_en_onbekende_tool() {
        let staart = concat!(
            r#"nt":[{"type":"tool_use","name":"Read","input":{"file_path":"x"}}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"mcp__x__y","input":{}}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Klaar."}]}}"#,
        );
        assert_eq!(tool(staart).as_deref(), Some("mcp__x__y"));
        assert_eq!(tool(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hoi"}]}}"#), None);
    }
}
