//! Wiebes to-do's van vandaag, van de Hidde op de always on laptop: dezelfde als op de telefoon.
//! Alleen via Tailscale; de login van deze Mac geeft toegang. Het paneel staat in
//! `venster/vandaagpaneel.rs`.

use std::time::Duration;

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

const WACHT: Duration = Duration::from_secs(10);

/// Het adres staat als `hidde` in de instellingen; zonder adres is er geen paneel. De test-Jera (een debug-build) praat nooit met de echte server, alleen met die in `JERA_VANDAAG`.
pub fn server() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("JERA_VANDAAG").ok() } else { crate::instellingen::hidde() }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dag {
    pub dag_naam: String,
    pub agenda: Vec<Afspraak>,
    #[serde(default)]
    pub twijfel: Vec<Twijfel>,
    pub per_project: usize,
    pub fasen: Vec<Fase>,
}

#[derive(Debug, Deserialize)]
pub struct Afspraak {
    pub tijd: String,
    pub wat: String,
    pub soort: String,
}

/// Een to-do die waarschijnlijk al gedaan is, met waaruit dat blijkt.
#[derive(Debug, Deserialize)]
pub struct Twijfel {
    pub id: String,
    pub bestand: String,
    pub wat: String,
    pub bewijs: String,
}

#[derive(Debug, Deserialize)]
pub struct Fase {
    pub naam: String,
    pub projecten: Vec<Project>,
}

#[derive(Debug, Deserialize)]
pub struct Project {
    /// Leeg bij wat niet bij een project hoort, zoals in de fase Intern.
    pub naam: String,
    pub moment: Option<String>,
    pub taken: Vec<Taak>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Taak {
    pub id: String,
    pub bestand: String,
    pub wat: String,
    pub voor_tekst: Option<String>,
    #[serde(default)]
    pub te_laat: bool,
}

impl Project {
    /// De taken in beeld en hoeveel er nog achter zitten. Wat in `weg` staat is net afgetikt.
    pub fn in_beeld(&self, weg: &[String], max: usize) -> (Vec<&Taak>, usize) {
        let mut taken: Vec<&Taak> = self.taken.iter().filter(|taak| !weg.contains(&taak.id)).collect();
        let rest = taken.len().saturating_sub(max);
        taken.truncate(max);
        (taken, rest)
    }
}

#[derive(Debug, PartialEq)]
pub enum Fout {
    /// 403: deze login mag er niet bij.
    GeenToegang,
    /// 409: de to-do is intussen veranderd.
    Veranderd,
    Anders,
}

impl From<ureq::Error> for Fout {
    fn from(fout: ureq::Error) -> Self {
        match fout {
            ureq::Error::StatusCode(403) => Fout::GeenToegang,
            ureq::Error::StatusCode(409) => Fout::Veranderd,
            _ => Fout::Anders,
        }
    }
}

pub fn haal(server: &str) -> Result<Dag, Fout> {
    vraag(&format!("{server}/api/vandaag"), None)
}

/// `actie` is "klaar" of "niet-gedaan". Geeft het token waarmee `terug` hem ongedaan maakt.
pub fn doe(server: &str, actie: &str, id: &str, bestand: &str) -> Result<String, Fout> {
    let antwoord: Value = vraag(&format!("{server}/api/vandaag"), Some(json!({ "actie": actie, "id": id, "bestand": bestand })))?;
    antwoord["token"].as_str().map(str::to_string).ok_or(Fout::Anders)
}

pub fn terug(server: &str, token: &str) -> Result<(), Fout> {
    vraag::<Value>(&format!("{server}/api/vandaag/terug"), Some(json!({ "token": token }))).map(|_| ())
}

/// GET, of POST als er een body is.
fn vraag<T: DeserializeOwned>(url: &str, body: Option<Value>) -> Result<T, Fout> {
    let agent = ureq::Agent::new_with_config(ureq::Agent::config_builder().timeout_global(Some(WACHT)).build());
    let mut antwoord = match body {
        Some(body) => agent.post(url).header("content-type", "application/json").send(body.to_string())?,
        None => agent.get(url).call()?,
    };
    serde_json::from_str(&antwoord.body_mut().read_to_string()?).map_err(|_| Fout::Anders)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread::{self, JoinHandle},
    };

    const DAG: &str = r#"{"dag":"2026-12-07","dagNaam":"ma 7 dec","bronnen":[{"naam":"Git","tijd":"9:00","ok":null}],
        "agenda":[{"tijd":"11:00–12:00","wat":"Demo","soort":"Afspraak"}],
        "twijfel":[{"id":"t1","bestand":"wiebe.md","wat":"Offerte sturen","bewijs":"mail van 9:12"}],"perProject":3,
        "fasen":[{"naam":"Lopend","projecten":[{"naam":"webshop","moment":null,"taken":[
            {"id":"a","bestand":"wiebe.md","wat":"A","voorTekst":"vóór di 8 dec","teLaat":true},
            {"id":"b","bestand":"wiebe.md","wat":"B","voorTekst":null,"teLaat":false},
            {"id":"c","bestand":"wiebe.md","wat":"C","voorTekst":null,"teLaat":false}]}],"zonder":["x"]}],"besluiten":[]}"#;

    /// Een server die één verzoek beantwoordt en teruggeeft wat er binnenkwam.
    fn nep(status: &'static str, body: &'static str) -> (String, JoinHandle<String>) {
        let luister = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = format!("http://{}", luister.local_addr().unwrap());
        let klaar = thread::spawn(move || {
            let (mut lijn, _) = luister.accept().unwrap();
            let (mut binnen, mut buf) = (String::new(), [0; 4096]);
            // Een POST hier eindigt op de } van zijn json, een GET op een lege regel.
            while !(binnen.ends_with('}') || binnen.starts_with("GET") && binnen.ends_with("\r\n\r\n")) {
                let n = lijn.read(&mut buf).unwrap();
                assert!(n > 0, "verzoek afgebroken: {binnen}");
                binnen.push_str(std::str::from_utf8(&buf[..n]).unwrap());
            }
            write!(lijn, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            binnen
        });
        (adres, klaar)
    }

    #[test]
    fn haalt_de_dag() {
        let (adres, klaar) = nep("200 OK", DAG);
        let dag = haal(&adres).unwrap();
        assert!(klaar.join().unwrap().starts_with("GET /api/vandaag "));
        assert_eq!((dag.dag_naam.as_str(), dag.per_project, dag.twijfel.len()), ("ma 7 dec", 3, 1));
        let taak = &dag.fasen[0].projecten[0].taken[0];
        assert_eq!((taak.voor_tekst.as_deref(), taak.te_laat), (Some("vóór di 8 dec"), true));
    }

    #[test]
    fn toont_hooguit_max_en_niet_wat_weg_is() {
        let dag: Dag = serde_json::from_str(DAG).unwrap();
        let ids = |weg: &[String], max| {
            let (taken, rest) = dag.fasen[0].projecten[0].in_beeld(weg, max);
            (taken.iter().map(|t| t.id.as_str()).collect::<String>(), rest)
        };
        assert_eq!(ids(&[], 2), ("ab".into(), 1));
        assert_eq!(ids(&["a".into()], 2), ("bc".into(), 0));
        assert_eq!(ids(&[], usize::MAX), ("abc".into(), 0));
    }

    #[test]
    fn tikt_en_maakt_ongedaan() {
        let (adres, klaar) = nep("200 OK", r#"{"token":"x1"}"#);
        assert_eq!(doe(&adres, "klaar", "a", "wiebe.md"), Ok("x1".into()));
        let binnen = klaar.join().unwrap();
        assert!(binnen.starts_with("POST /api/vandaag "));
        assert!(binnen.to_lowercase().contains("content-type: application/json\r\n"));
        assert!(binnen.ends_with(r#"{"actie":"klaar","id":"a","bestand":"wiebe.md"}"#));

        let (adres, klaar) = nep("200 OK", r#"{"ok":true}"#);
        assert_eq!(terug(&adres, "x1"), Ok(()));
        let binnen = klaar.join().unwrap();
        assert!(binnen.starts_with("POST /api/vandaag/terug ") && binnen.ends_with(r#"{"token":"x1"}"#));
    }

    #[test]
    fn kent_de_fouten() {
        assert_eq!(haal(&nep("403 Forbidden", "{}").0).unwrap_err(), Fout::GeenToegang);
        assert_eq!(doe(&nep("409 Conflict", "{}").0, "klaar", "a", "wiebe.md"), Err(Fout::Veranderd));
        assert_eq!(haal(&nep("200 OK", "<html>").0).unwrap_err(), Fout::Anders);
        assert_eq!(haal("http://127.0.0.1:1").unwrap_err(), Fout::Anders);
    }
}
