use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

use gpui_kit::App;
use serde_json::Value;

use crate::claude;
use crate::poorten::Terminal;
use crate::venster::Soort;

#[derive(Clone, PartialEq, Debug)]
pub struct Artifact {
    pub url: String,
    pub titel: String,
    id: String,
}

#[derive(Default)]
struct Gesprek {
    pad: PathBuf,
    tot: u64,
    lijst: Vec<Artifact>,
    open: HashMap<String, (String, Value)>,
}

static GELEZEN: Mutex<Vec<Gesprek>> = Mutex::new(Vec::new());

pub fn lees(terminals: &[Terminal]) -> HashMap<String, Vec<Artifact>> {
    crate::crash::veilig(|| lees_alles(terminals)).unwrap_or_default()
}

fn lees_alles(terminals: &[Terminal]) -> HashMap<String, Vec<Artifact>> {
    let mut gelezen = crate::opslag::slot(&GELEZEN);
    let mut uit = HashMap::new();
    let mut nu = Vec::new();
    let mut volg = |sleutel: &str, pad: PathBuf| {
        let mut gesprek = match gelezen.iter().position(|g| g.pad == pad) {
            Some(i) => gelezen.swap_remove(i),
            None => Gesprek { pad, ..Gesprek::default() },
        };
        gesprek.lees_verder();
        uit.insert(sleutel.to_string(), gesprek.lijst.clone());
        nu.push(gesprek);
    };
    for json in claude::sessies() {
        let (Some(id), Some(cwd)) = (json["sessionId"].as_str(), json["cwd"].as_str()) else { continue };
        volg(id, claude::map().join("projects").join(claude::projectcode(cwd.as_ref())).join(format!("{id}.jsonl")));
    }
    let gesprekken = || terminals.iter().filter_map(|t| Some((t.soort, &t.kenmerk, t.gesprek.as_ref()?)));
    for (_, kenmerk, gesprek) in gesprekken().filter(|(soort, ..)| *soort == Soort::Codex) {
        if let Some(pad) = crate::codex::pad_in(&crate::thuis().join(".codex/sessions"), gesprek) {
            volg(kenmerk, pad);
        }
    }
    *gelezen = nu;
    for (soort, kenmerk, gesprek) in gesprekken() {
        let lijst = match soort {
            Soort::Gebo => gebo(&crate::gebo::database(), gesprek),
            Soort::Antigravity => antigravity(&crate::thuis().join(".gemini/antigravity-cli/brain").join(gesprek)),
            _ => continue,
        };
        uit.insert(kenmerk.clone(), lijst);
    }
    uit.retain(|_, lijst| !lijst.is_empty());
    uit
}

pub fn rijen(db: &Path, vraag: &str) -> Vec<Value> {
    lees_rijen(db, vraag).unwrap_or_default()
}

pub fn lees_rijen(db: &Path, vraag: &str) -> Option<Vec<Value>> {
    if !db.exists() {
        return Some(Vec::new());
    }
    let wal = PathBuf::from(format!("{}-wal", db.display()));
    let db = if wal.exists() { db.display().to_string() } else {
        let pad = db.display().to_string().replace('%', "%25").replace('?', "%3f").replace('#', "%23");
        format!("file:{pad}?immutable=1")
    };
    let fout = match Command::new("/usr/bin/sqlite3").args(["-readonly", "-json"]).arg(db).arg(vraag).output() {
        Ok(uit) if uit.status.success() && uit.stdout.is_empty() => return Some(Vec::new()),
        Ok(uit) if uit.status.success() => return serde_json::from_slice(&uit.stdout).ok(),
        Ok(uit) => String::from_utf8_lossy(&uit.stderr).into_owned(),
        Err(fout) => fout.to_string(),
    };
    crate::logboek::noteer("database", &fout);
    None
}

fn gebo(db: &Path, sessie: &str) -> Vec<Artifact> {
    if !sessie.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Vec::new();
    }
    let vraag = format!(
        "select id, url, title from artifact where session_id = '{sessie}' and url like 'http%' order by time_created"
    );
    let rijen = rijen(db, &vraag);
    let tekst = |rij: &Value, veld: &str| rij[veld].as_str().unwrap_or_default().to_string();
    rijen.iter().map(|rij| Artifact { url: tekst(rij, "url"), titel: tekst(rij, "title"), id: tekst(rij, "id") }).collect()
}

fn antigravity(map: &Path) -> Vec<Artifact> {
    let mut uit: Vec<Artifact> = std::fs::read_dir(map)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|bestand| {
            let titel = bestand.file_name().to_str()?.strip_suffix(".metadata.json")?.to_string();
            let json: Value = serde_json::from_slice(&std::fs::read(bestand.path()).ok()?).ok()?;
            let pad = map.join(&titel);
            (json["userFacing"] == true && pad.is_file())
                .then(|| Artifact { url: pad.to_string_lossy().into_owned(), titel, id: String::new() })
        })
        .collect();
    uit.sort_by(|a, b| a.titel.cmp(&b.titel));
    uit
}

impl Gesprek {
    fn lees_verder(&mut self) {
        let Ok(mut bestand) = std::fs::File::open(&self.pad) else { return };
        if bestand.metadata().map(|m| m.len()).unwrap_or(0) < self.tot {
            *self = Self { pad: std::mem::take(&mut self.pad), ..Self::default() };
        }
        let mut tekst = Vec::new();
        if bestand.seek(SeekFrom::Start(self.tot)).is_err() || bestand.read_to_end(&mut tekst).is_err() {
            return;
        }
        let Some(einde) = tekst.iter().rposition(|b| *b == b'\n') else { return };
        for regel in String::from_utf8_lossy(&tekst[..einde]).lines() {
            self.voeg_toe(regel);
        }
        self.tot += einde as u64 + 1;
    }

    fn voeg_toe(&mut self, regel: &str) {
        let wacht = self.open.keys().any(|id| regel.contains(id.as_str()));
        let mcp = regel.contains("\"McpToolCall\"") || (regel.contains("\"tool_use\"") && regel.contains("\"mcp__"));
        if !wacht && !mcp && !regel.contains("\"toolUseResult\"") {
            return;
        }
        let Ok(json) = serde_json::from_str::<Value>(regel) else { return };

        let item = &json["payload"]["item"];
        if item["type"] == "McpToolCall" {
            if let (Some(tool), Some(tekst)) = (item["tool"].as_str(), item["result"]["content"][0]["text"].as_str()) {
                self.mcp(tool, &item["arguments"], tekst);
            }
            return;
        }

        for deel in json["message"]["content"].as_array().into_iter().flatten() {
            match deel["type"].as_str() {
                Some("tool_use") => {
                    let tool = deel["name"].as_str().and_then(|n| n.strip_prefix("mcp__")?.rsplit("__").next());
                    if let (Some(tool), Some(id)) = (tool.filter(|t| PUBLICEERT.contains(t) || *t == VERWIJDERT), deel["id"].as_str()) {
                        self.open.insert(id.to_string(), (tool.to_string(), deel["input"].clone()));
                    }
                }
                Some("tool_result") => {
                    let Some((tool, invoer)) = deel["tool_use_id"].as_str().and_then(|id| self.open.remove(id)) else { continue };
                    let inhoud = &deel["content"];
                    if let Some(tekst) = inhoud[0]["text"].as_str().or(inhoud.as_str()) {
                        self.mcp(&tool, &invoer, tekst);
                    }
                }
                _ => {}
            }
        }

        let r = &json["toolUseResult"];
        if let (Some(url), Some(titel), None) = (r["url"].as_str(), r["title"].as_str(), r.get("read")) {
            self.neem_op(url, Some(titel), r["artifact_id"].as_str().unwrap_or_default());
        }
    }

    fn mcp(&mut self, tool: &str, invoer: &Value, tekst: &str) {
        let Ok(json) = serde_json::from_str::<Value>(tekst) else { return };
        let id = json["slug"].as_str().unwrap_or_default();
        if tool == VERWIJDERT && json["deleted"] == true {
            self.lijst.retain(|a| a.id != id);
        } else if let (true, Some(url)) = (PUBLICEERT.contains(&tool), json["url"].as_str()) {
            let titel = [&json["title"], &invoer["title"], &invoer["artifact_title"]].into_iter().find_map(|t| t.as_str());
            self.neem_op(url, titel, id);
        }
    }

    fn neem_op(&mut self, url: &str, titel: Option<&str>, id: &str) {
        if !url.starts_with("https://claude.ai/") {
            return;
        }
        match (self.lijst.iter_mut().find(|a| a.url == url), titel) {
            (Some(a), Some(titel)) => a.titel = titel.to_string(),
            (Some(_), None) => {}
            (None, titel) => {
                self.lijst.push(Artifact { url: url.to_string(), titel: titel.unwrap_or(url).to_string(), id: id.to_string() })
            }
        }
    }
}

const PUBLICEERT: [&str; 4] = ["publish_files", "publish_version", "edit_version", "create_from_type"];
const VERWIJDERT: &str = "delete_artifact";

pub fn open(url: &str, cx: &mut App) {
    if url.starts_with("https://") || url.starts_with("http://") {
        cx.open_url(url);
    } else {
        crate::documenten::open_pad(Path::new(url), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lijst(regels: &[&str]) -> Vec<Artifact> {
        let mut uit = Gesprek::default();
        regels.iter().for_each(|r| uit.voeg_toe(r));
        uit.lijst
    }

    fn namen(lijst: &[Artifact]) -> Vec<(&str, &str)> {
        lijst.iter().map(|a| (a.url.as_str(), a.titel.as_str())).collect()
    }

    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-{naam}-{}", std::process::id()));
        std::fs::create_dir_all(&map).unwrap();
        map
    }

    #[test]
    fn gepubliceerd_en_geopend_tellen_gelezen_niet() {
        let uit = lijst(&[
            r#"{"type":"user","toolUseResult":{"url":"https://claude.ai/artifact/A","title":"Uitnodigingsmail","updated":false,"artifact_id":"x"}}"#,
            r#"{"type":"user","toolUseResult":{"url":"https://claude.ai/artifact/A","title":"Uitnodigingsmail, ronde 2","updated":true}}"#,
            r#"{"type":"user","toolUseResult":{"opened":true,"url":"https://claude.ai/artifact/B","title":"Stand"}}"#,
            r#"{"type":"user","toolUseResult":{"read":{"code":200,"url":"https://claude.ai/artifact/C"}}}"#,
            r#"{"type":"user","toolUseResult":null}"#,
            r#"{"type":"assistant","message":{"content":"https://claude.ai/artifact/D"}}"#,
        ]);
        assert_eq!(
            namen(&uit),
            [("https://claude.ai/artifact/A", "Uitnodigingsmail, ronde 2"), ("https://claude.ai/artifact/B", "Stand")]
        );
    }

    #[test]
    fn claude_met_de_mcp_server() {
        let aanroep = |id: &str, tool: &str, invoer: Value| {
            serde_json::json!({"type":"assistant","message":{"content":[
                {"type":"tool_use","id":id,"name":format!("mcp__claude-artifacts__{tool}"),"input":invoer}]}})
            .to_string()
        };
        let resultaat = |id: &str, tekst: &str| {
            let inhoud = serde_json::json!([{"type":"text","text":tekst},{"type":"text","text":"toelichting"}]);
            serde_json::json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":id,"content":inhoud}]},"toolUseResult":inhoud})
                .to_string()
        };
        let regels = [
            aanroep("t1", "publish_files", serde_json::json!({"title":"Bord"})),
            resultaat("t1", r#"{"slug":"a","title":"Bord","url":"https://claude.ai/artifact/A"}"#),
            aanroep("t2", "publish_files", serde_json::json!({"slug":"a"})),
            resultaat("t2", r#"{"slug":"a","url":"https://claude.ai/artifact/A"}"#),
            aanroep("t3", "get_artifact", serde_json::json!({"slug":"b"})),
            resultaat("t3", r#"{"slug":"b","title":"Van een ander","url":"https://claude.ai/artifact/B"}"#),
            aanroep("t4", "publish_files", serde_json::json!({"title":"C"})),
            resultaat("t4", "publish_files failed (HTTP 422)"),
            aanroep("t5", "create_from_type", serde_json::json!({"title":"Stuk"})),
            resultaat("t5", r#"{"slug":"d","title":"Stuk","url":"https://claude.ai/artifact/D"}"#),
        ];
        let mut regels: Vec<&str> = regels.iter().map(String::as_str).collect();
        assert_eq!(
            namen(&lijst(&regels)),
            [("https://claude.ai/artifact/A", "Bord"), ("https://claude.ai/artifact/D", "Stuk")]
        );
        let weg = [aanroep("t6", "delete_artifact", serde_json::json!({"slug":"a"})), resultaat("t6", r#"{"deleted":true,"slug":"a"}"#)];
        regels.extend(weg.iter().map(String::as_str));
        assert_eq!(namen(&lijst(&regels)), [("https://claude.ai/artifact/D", "Stuk")]);
    }

    #[test]
    fn codex_met_de_mcp_server() {
        let regel = |tool: &str, tekst: &str| {
            serde_json::json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"McpToolCall",
                "server":"claude-artifacts","tool":tool,"arguments":{"title":"Bord"},"status":"completed",
                "result":{"content":[{"type":"text","text":tekst}],"isError":false}}}})
            .to_string()
        };
        let regels = [
            regel("publish_files", r#"{"slug":"a","url":"https://claude.ai/artifact/A"}"#),
            regel("get_artifact", r#"{"slug":"b","title":"B","url":"https://claude.ai/artifact/B"}"#),
            regel("js", "{}"),
        ];
        assert_eq!(namen(&lijst(&regels.each_ref().map(String::as_str))), [("https://claude.ai/artifact/A", "Bord")]);
    }

    #[test]
    fn gebo_uit_zijn_database() {
        let map = proefmap("gebo");
        let db = map.join("proef.db");
        let tabel = "create table artifact (id text, session_id text, title text, url text, time_created integer);
            insert into artifact values ('art_2', 'ses_1', 'Tweede', 'https://voorbeeld.nl/2', 2), ('art_1', 'ses_1', 'Eerste', 'https://voorbeeld.nl/1', 1),
            ('art_3', 'ses_2', 'Van een ander', 'https://voorbeeld.nl/3', 3), ('art_4', 'ses_1', 'Alleen hier', '/api/experimental/artifacts/art_4/view/', 4);";
        assert!(Command::new("/usr/bin/sqlite3").arg(&db).arg(tabel).status().unwrap().success());
        assert_eq!(namen(&gebo(&db, "ses_1")), [("https://voorbeeld.nl/1", "Eerste"), ("https://voorbeeld.nl/2", "Tweede")]);
        assert_eq!(gebo(&db, "ses_9"), []);
        assert_eq!(gebo(&db, "' or 1=1 --"), []);
        assert_eq!(gebo(&map.join("weg.db"), "ses_1"), []);
        let _ = std::fs::remove_dir_all(&map);
    }

    #[test]
    fn antigravity_uit_de_map_van_het_gesprek() {
        let map = proefmap("agy");
        let zet = |naam: &str, tekst: &str| std::fs::write(map.join(naam), tekst).unwrap();
        zet("walkthrough.md", "# Proef");
        zet("walkthrough.md.metadata.json", r#"{"summary":"Proef","updatedAt":"2026-12-24T16:08:09Z","userFacing":true}"#);
        zet("kladblok.md", "");
        zet("kladblok.md.metadata.json", r#"{"userFacing":false}"#);
        zet("los.md", "");
        zet("weg.md.metadata.json", r#"{"userFacing":true}"#);
        let pad = map.join("walkthrough.md");
        assert_eq!(namen(&antigravity(&map)), [(pad.to_str().unwrap(), "walkthrough.md")]);
        let _ = std::fs::remove_dir_all(&map);
    }

    #[test]
    fn leest_alleen_hele_regels_en_daarna_het_nieuwe() {
        let pad = std::env::temp_dir().join(format!("jera-artifacts-{}.jsonl", std::process::id()));
        let a = r#"{"toolUseResult":{"url":"https://claude.ai/artifact/A","title":"A"}}"#;
        let b = r#"{"toolUseResult":{"url":"https://claude.ai/artifact/B","title":"B"}}"#;
        std::fs::write(&pad, format!("{a}\n{}", &b[..20])).unwrap();
        let mut uit = Gesprek { pad: pad.clone(), ..Gesprek::default() };
        uit.lees_verder();
        assert_eq!(uit.lijst.len(), 1);
        std::fs::write(&pad, format!("{a}\n{b}\n")).unwrap();
        uit.lees_verder();
        assert_eq!(uit.lijst.iter().map(|a| a.titel.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        let _ = std::fs::remove_file(&pad);
    }
}
