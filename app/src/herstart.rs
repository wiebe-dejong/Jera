//! Wat Jera onthoudt voor na een herstart: de tabs met hun sessies, in `sessies.json` in de
//! gegevensmap. Hoe een sessie haar gesprek terugkrijgt staat in `commando` van `Soort`.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::opslag;
use crate::venster::Soort;

/// De tabs, en op welke plek de actieve staat.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Bewaard {
    pub actief: usize,
    pub tabs: Vec<Tab>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tab {
    pub root: PathBuf,
    pub gekozen: usize,
    pub sessies: Vec<Sessie>,
    pub naast: Option<Naast>,
}

/// De tweede terminal, naast die van de gekozen sessie.
#[derive(Clone, PartialEq, Debug)]
pub struct Naast {
    /// Welke sessie van de tab.
    pub sessie: usize,
    /// Ze staat links van de gekozen sessie.
    pub links: bool,
    /// Het deel van de breedte voor de linker terminal.
    pub deel: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sessie {
    pub map: PathBuf,
    pub soort: Soort,
    /// Het id van haar gesprek. Leeg zolang ze er geen heeft.
    pub gesprek: Option<String>,
    /// De naam die ik haar gaf.
    pub naam: Option<String>,
}

/// Hoe een soort in het bestand heet.
const SOORTEN: [(&str, Soort); 5] = [
    ("claude", Soort::Claude),
    ("terminal", Soort::Terminal),
    ("codex", Soort::Codex),
    ("antigravity", Soort::Antigravity),
    ("gebo", Soort::Gebo),
];

pub fn bestand() -> PathBuf {
    crate::gegevens().join("sessies.json")
}

pub fn bewaar(pad: &Path, bewaard: &Bewaard) -> io::Result<()> {
    let tabs: Vec<Value> = bewaard
        .tabs
        .iter()
        .map(|tab| {
            let sessies: Vec<Value> = tab
                .sessies
                .iter()
                .map(|s| {
                    let soort = SOORTEN.iter().find(|(_, soort)| *soort == s.soort).map(|(woord, _)| *woord);
                    json!({ "map": s.map, "soort": soort, "gesprek": s.gesprek, "naam": s.naam })
                })
                .collect();
            let mut json = json!({ "root": tab.root, "gekozen": tab.gekozen, "sessies": sessies });
            if let Some(naast) = &tab.naast {
                json["naast"] = json!({ "sessie": naast.sessie, "links": naast.links, "deel": naast.deel });
            }
            json
        })
        .collect();
    opslag::schrijf(pad, json!({ "actief": bewaard.actief, "tabs": tabs }).to_string().as_bytes())
}

/// Leest de tabs terug. Een map die er niet meer is, valt weg, en ook een sessie die niet te lezen
/// is. Zonder bestand is er niets; een kapot bestand gaat apart.
pub fn lees(pad: &Path) -> Bewaard {
    let json = opslag::lees_json(pad);
    let (tabs, actief) = over(&json["tabs"], &json["actief"], |tab| {
        let root = map(&tab["root"])?;
        let (sessies, gekozen) = over(&tab["sessies"], &tab["gekozen"], |s| {
            let tekst = |sleutel: &str| s[sleutel].as_str().map(String::from);
            let soort = SOORTEN.iter().find(|(woord, _)| s["soort"] == **woord)?.1;
            // Het id gaat mee in een commando voor de shell.
            let gesprek = tekst("gesprek").filter(|id| is_id(id));
            Some(Sessie { map: map(&s["map"])?, soort, gesprek, naam: tekst("naam") })
        });
        Some(Tab { root, gekozen, naast: naast(tab, gekozen), sessies })
    });
    Bewaard { actief, tabs }
}

/// De tweede terminal. Valt een van de twee sessies weg, dan is er geen tweede meer.
fn naast(tab: &Value, gekozen: usize) -> Option<Naast> {
    let json = &tab["naast"];
    let plek = json["sessie"].as_u64()? as usize;
    let sessies = tab["sessies"].as_array()?;
    let leesbaar = |s: &Value| map(&s["map"]).is_some() && SOORTEN.iter().any(|(woord, _)| s["soort"] == **woord);
    if !leesbaar(sessies.get(plek)?) || !leesbaar(sessies.get(tab["gekozen"].as_u64()? as usize)?) {
        return None;
    }
    let sessie = sessies[..plek].iter().filter(|s| leesbaar(s)).count();
    let deel = json["deel"].as_f64().filter(|deel| (0.0..=1.0).contains(deel)).unwrap_or(0.5) as f32;
    (sessie != gekozen).then(|| Naast { sessie, links: json["links"] == true, deel })
}

/// Wat er van een lijst te lezen is, en waar het gekozen onderdeel daarin nu staat.
fn over<T>(lijst: &Value, gekozen: &Value, lees: impl Fn(&Value) -> Option<T>) -> (Vec<T>, usize) {
    let gekozen = gekozen.as_u64().unwrap_or_default() as usize;
    let mut plek = 0;
    let mut uit = Vec::new();
    for (index, deel) in lijst.as_array().into_iter().flatten().enumerate() {
        let Some(deel) = lees(deel) else { continue };
        if index <= gekozen {
            plek = uit.len();
        }
        uit.push(deel);
    }
    (uit, plek)
}

fn map(json: &Value) -> Option<PathBuf> {
    json.as_str().map(PathBuf::from).filter(|map| map.is_dir())
}

/// Of dit het id van een gesprek kan zijn: alleen tekens die in de shell niets betekenen.
fn is_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Een lege map voor deze test, met daarin de mappen `a` en `b`.
    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-herstart-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        for deel in ["a", "b"] {
            std::fs::create_dir_all(map.join(deel)).unwrap();
        }
        map
    }

    fn sessie(map: PathBuf, soort: Soort, gesprek: Option<&str>) -> Sessie {
        Sessie { map, soort, gesprek: gesprek.map(String::from), naam: None }
    }

    #[test]
    fn elke_soort_komt_terug() {
        let map = proefmap("soorten");
        let mut sessies: Vec<Sessie> = Soort::ALLE.into_iter().map(|soort| sessie(map.join("a"), soort, Some("ses_1-a"))).collect();
        sessies[0].naam = Some("mijn \"naam\"".into());
        sessies[1].gesprek = None;
        let bewaard = Bewaard {
            actief: 1,
            tabs: vec![
                Tab { root: map.join("b"), gekozen: 0, sessies: vec![], naast: None },
                Tab { root: map.join("a"), gekozen: 3, sessies, naast: Some(Naast { sessie: 1, links: true, deel: 0.25 }) },
            ],
        };
        // De gegevensmap bestaat de eerste keer nog niet.
        let pad = map.join("gegevens/sessies.json");
        bewaar(&pad, &bewaard).unwrap();
        bewaar(&pad, &bewaard).unwrap();
        assert_eq!(lees(&pad), bewaard);
        assert!(!pad.with_extension("nieuw").exists());
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn verdwenen_map() {
        let map = proefmap("weg");
        let (a, b, weg) = (map.join("a"), map.join("b"), map.join("weg"));
        let pad = map.join("sessies.json");
        let claude = |map: &PathBuf| sessie(map.clone(), Soort::Claude, None);
        let tabs = vec![
            Tab { root: weg.clone(), gekozen: 0, sessies: vec![claude(&weg)], naast: None },
            // De gekozen sessie blijft gekozen als er een voor haar wegvalt.
            Tab { root: a.clone(), gekozen: 2, sessies: vec![claude(&a), claude(&weg), claude(&b)], naast: None },
            Tab { root: b.clone(), gekozen: 0, sessies: vec![claude(&weg)], naast: None },
        ];
        bewaar(&pad, &Bewaard { actief: 1, tabs }).unwrap();
        let verwacht = vec![
            Tab { root: a.clone(), gekozen: 1, sessies: vec![claude(&a), claude(&b)], naast: None },
            Tab { root: b, gekozen: 0, sessies: vec![], naast: None },
        ];
        assert_eq!(lees(&pad), Bewaard { actief: 0, tabs: verwacht });
        std::fs::remove_dir_all(map).unwrap();
    }

    /// Een oud bestand kent `naast` niet, en de tweede terminal schuift mee als er een sessie wegvalt.
    #[test]
    fn tweede_terminal() {
        let map = proefmap("naast");
        let (a, weg) = (map.join("a"), map.join("weg"));
        let pad = map.join("sessies.json");
        let regel = |map: &PathBuf| json!({ "map": map, "soort": "claude" });
        let lees_naast = |sessies: Vec<Value>, naast: Value| {
            let tab = json!({ "root": a, "gekozen": 2, "sessies": sessies, "naast": naast });
            std::fs::write(&pad, json!({ "actief": 0, "tabs": [tab] }).to_string()).unwrap();
            lees(&pad).tabs.remove(0).naast
        };
        let alle = vec![regel(&a), regel(&a), regel(&a)];
        assert_eq!(lees_naast(alle.clone(), Value::Null), None);
        assert_eq!(lees_naast(alle.clone(), json!({ "sessie": 2 })), None);
        assert_eq!(lees_naast(alle.clone(), json!({ "sessie": 9 })), None);
        assert_eq!(lees_naast(alle, json!({ "sessie": 0, "deel": 7 })), Some(Naast { sessie: 0, links: false, deel: 0.5 }));
        let eerste_weg = vec![regel(&weg), regel(&a), regel(&a)];
        assert_eq!(lees_naast(eerste_weg.clone(), json!({ "sessie": 1, "links": true })), Some(Naast { sessie: 0, links: true, deel: 0.5 }));
        assert_eq!(lees_naast(eerste_weg, json!({ "sessie": 0 })), None);
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn kapot_bestand() {
        let map = proefmap("kapot");
        let pad = map.join("sessies.json");
        assert_eq!(lees(&pad), Bewaard::default());
        for tekst in ["", "{\"tabs\":[{", "[]", "null", "{\"actief\":\"x\",\"tabs\":3}", "{\"tabs\":[null,{\"root\":4}]}"] {
            std::fs::write(&pad, tekst).unwrap();
            assert_eq!(lees(&pad), Bewaard::default(), "{tekst}");
        }
        // Wat wel te lezen is, blijft. Een id dat de shell iets zou laten doen, telt niet.
        let a = map.join("a");
        let regel = |soort: &str, id: &str| json!({ "map": a, "soort": soort, "gesprek": id });
        let sessies = [regel("onbekend", "x"), regel("claude", "x; rm -rf /"), regel("claude", "--last"), regel("codex", "01a2")];
        std::fs::write(&pad, json!({ "actief": 9, "tabs": [{ "root": a, "sessies": sessies }] }).to_string()).unwrap();
        let lijst = vec![
            sessie(a.clone(), Soort::Claude, None),
            sessie(a.clone(), Soort::Claude, None),
            sessie(a.clone(), Soort::Codex, Some("01a2")),
        ];
        assert_eq!(lees(&pad), Bewaard { actief: 0, tabs: vec![Tab { root: a, gekozen: 0, sessies: lijst, naast: None }] });
        std::fs::remove_dir_all(map).unwrap();
    }
}
