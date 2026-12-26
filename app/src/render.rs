//! De services van een project bij Render, met hun laatste deploy. Jera leest alleen, met de API van
//! Render (https://api-docs.render.com/reference/list-services en `/list-deploys`, gelezen 2026-12-25).
//! De sleutel van de gebruiker staat in de sleutelhanger van macOS, nooit in een bestand of het logboek.

use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use serde_json::Value;

use crate::taal::t;

/// Het adres van de API.
pub const ADRES: &str = "https://api.render.com/v1";
/// Waar iemand een sleutel maakt.
pub const SLEUTELS: &str = "https://dashboard.render.com/u/settings#api-keys";
/// Zo lang mag een vraag duren.
const WACHT: Duration = Duration::from_secs(10);
/// Meer services dan in zoveel bladzijden van honderd leest Jera niet.
const MAX_BLADEN: usize = 10;

/// De API-sleutel. Zonder `Debug`, zodat hij niet per ongeluk ergens in komt te staan.
#[derive(Clone, PartialEq)]
pub struct Sleutel(String);

impl Sleutel {
    /// Uit wat iemand invulde. Alleen letters, cijfers, `_` en `-`: hij gaat in een opdracht en een kop.
    pub fn uit(tekst: &str) -> Option<Self> {
        let tekst = tekst.trim();
        let goed = (8..=200).contains(&tekst.len()) && tekst.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        goed.then(|| Self(tekst.to_string()))
    }
}

/// Een service met de repo waar hij uit komt.
#[derive(Clone, PartialEq, Debug)]
pub struct Service {
    id: String,
    pub naam: String,
    /// Zoals `github.com/eigenaar/naam`, zie `repo`.
    repo: String,
    /// De live app. Een achtergrondproces heeft er geen.
    url: Option<String>,
    dashboard: String,
    gepauzeerd: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stand {
    Live,
    Bezig,
    Mislukt,
    Gepauzeerd,
    /// Er is nog geen deploy, of Render meldt iets wat Jera niet kent.
    Onbekend,
}

impl Stand {
    pub fn woord(self) -> &'static str {
        match self {
            Stand::Live => "live",
            Stand::Bezig => t("deploy bezig", "deploying"),
            Stand::Mislukt => t("deploy mislukt", "deploy failed"),
            Stand::Gepauzeerd => t("gepauzeerd", "suspended"),
            Stand::Onbekend => t("status onbekend", "status unknown"),
        }
    }
}

/// Een service zoals hij in de regel staat.
#[derive(Clone, PartialEq, Debug)]
pub struct Regel {
    pub id: String,
    pub naam: String,
    pub stand: Stand,
    /// De commit die live staat: het begin van zijn hash en de eerste regel van zijn bericht.
    pub live: Option<(String, String)>,
    /// Wat een klik opent: de app, of bij een mislukte deploy zijn logs.
    pub opent: String,
}

#[derive(PartialEq, Debug)]
pub enum Fout {
    /// Render kent de sleutel niet (meer), of hij mag dit niet lezen.
    Geweigerd,
    /// De service is er niet meer.
    Weg,
    /// Te veel vragen: zo lang wachten.
    Rustig(Duration),
    Anders(String),
}

/// Praat met de API.
#[derive(Clone)]
pub struct Render {
    agent: ureq::Agent,
    adres: String,
    sleutel: Sleutel,
}

impl Render {
    pub fn new(adres: &str, sleutel: Sleutel) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(WACHT))
            // De sleutel gaat alleen naar het adres hierboven.
            .max_redirects(0)
            .https_only(adres.starts_with("https://"))
            .http_status_as_error(false)
            .build()
            .into();
        Self { agent, adres: adres.to_string(), sleutel }
    }

    fn vraag(&self, pad: &str) -> Result<Value, Fout> {
        let anders = |fout: ureq::Error| Fout::Anders(fout.to_string());
        let mut antwoord = self
            .agent
            .get(format!("{}{pad}", self.adres))
            .header("Authorization", format!("Bearer {}", self.sleutel.0))
            .header("Accept", "application/json")
            .call()
            .map_err(anders)?;
        match antwoord.status().as_u16() {
            200 => {
                let tekst = antwoord.body_mut().read_to_string().map_err(anders)?;
                serde_json::from_str(&tekst).map_err(|fout| Fout::Anders(fout.to_string()))
            }
            401 | 403 => Err(Fout::Geweigerd),
            404 | 410 => Err(Fout::Weg),
            429 => {
                let wacht = antwoord.headers().get("retry-after").and_then(|w| w.to_str().ok()?.parse().ok()).unwrap_or(60);
                Err(Fout::Rustig(Duration::from_secs(wacht.clamp(1, 3600))))
            }
            nummer => Err(Fout::Anders(format!("HTTP {nummer}"))),
        }
    }

    /// Of Render de sleutel kent.
    pub fn probeer(&self) -> Result<(), Fout> {
        self.vraag("/services?limit=1").map(drop)
    }

    /// Alle services van de gebruiker die uit een repo komen, zonder previews.
    pub fn services(&self) -> Result<Vec<Service>, Fout> {
        let mut uit = Vec::new();
        let mut verder = String::new();
        for _ in 0..MAX_BLADEN {
            let blad = self.vraag(&format!("/services?limit=100&includePreviews=false{verder}"))?;
            let blad = blad.as_array().ok_or_else(onleesbaar)?;
            uit.extend(blad.iter().filter_map(|rij| service(&rij["service"])));
            let cursor = blad.last().and_then(|rij| rij["cursor"].as_str()).filter(|c| blad.len() == 100 && is_cursor(c));
            let Some(cursor) = cursor else { break };
            verder = format!("&cursor={cursor}");
        }
        Ok(uit)
    }

    /// De service met zijn laatste deploy.
    pub fn regel(&self, service: &Service) -> Result<Regel, Fout> {
        let deploys = self.vraag(&format!("/services/{}/deploys?limit=20", service.id))?;
        let deploys = deploys.as_array().ok_or_else(onleesbaar)?;
        Ok(regel(service, deploys.iter().map(|rij| &rij["deploy"]).collect()))
    }
}

fn onleesbaar() -> Fout {
    Fout::Anders("onverwacht antwoord".into())
}

/// Een cursor gaat terug in het adres. Staat er iets vreemds in, dan leest Jera niet verder.
fn is_cursor(cursor: &str) -> bool {
    !cursor.is_empty() && cursor.chars().all(|c| c.is_ascii_alphanumeric() || "_-.~=".contains(c))
}

fn service(json: &Value) -> Option<Service> {
    let id = json["id"].as_str().filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))?;
    Some(Service {
        id: id.to_string(),
        naam: json["name"].as_str()?.to_string(),
        repo: repo(json["repo"].as_str()?)?,
        url: web(&json["serviceDetails"]["url"]),
        dashboard: web(&json["dashboardUrl"])?,
        gepauzeerd: json["suspended"] == "suspended",
    })
}

/// Een adres dat Jera mag openen: alleen het web.
fn web(json: &Value) -> Option<String> {
    json.as_str().filter(|url| url.starts_with("https://")).map(str::to_string)
}

/// De laatste deploy telt voor de stand. Een geannuleerde of vervangen deploy veranderde niets, dus
/// dan telt die ervoor.
fn regel(service: &Service, mut deploys: Vec<&Value>) -> Regel {
    deploys.sort_by_key(|deploy| std::cmp::Reverse(deploy["createdAt"].as_str()));
    let status = |deploy: &Value| deploy["status"].as_str().unwrap_or_default().to_string();
    let laatste = deploys.iter().find(|deploy| !matches!(status(deploy).as_str(), "canceled" | "deactivated"));
    let stand = match laatste.map(|deploy| status(deploy)).as_deref() {
        _ if service.gepauzeerd => Stand::Gepauzeerd,
        Some("live") => Stand::Live,
        Some("created" | "queued" | "build_in_progress" | "update_in_progress" | "pre_deploy_in_progress") => Stand::Bezig,
        Some("build_failed" | "update_failed" | "pre_deploy_failed") => Stand::Mislukt,
        _ => Stand::Onbekend,
    };
    let live = deploys.iter().find(|deploy| status(deploy) == "live").and_then(|deploy| {
        let hash = deploy["commit"]["id"].as_str()?;
        let bericht = deploy["commit"]["message"].as_str().unwrap_or_default().lines().next().unwrap_or_default();
        Some((hash.chars().take(7).collect(), bericht.to_string()))
    });
    let logs = laatste.and_then(|deploy| deploy["id"].as_str()).map(|id| format!("{}/deploys/{id}", service.dashboard));
    let opent = match stand {
        Stand::Mislukt => logs,
        _ => service.url.clone(),
    };
    Regel {
        id: service.id.clone(),
        naam: service.naam.clone(),
        stand,
        live: live.filter(|_| !service.gepauzeerd),
        opent: opent.unwrap_or_else(|| service.dashboard.clone()),
    }
}

/// Het adres van een repo zonder wat per manier van klonen verschilt: `github.com/eigenaar/naam`.
fn repo(adres: &str) -> Option<String> {
    let rest = match adres.split_once("://") {
        Some((soort, rest)) => {
            if soort == "file" {
                return None;
            }
            rest.to_string()
        }
        // Zoals `git@github.com:eigenaar/naam`. Een pad op deze Mac heeft geen dubbele punt.
        None => adres.split_once(':').map(|(host, pad)| format!("{host}/{pad}"))?,
    };
    let (host, pad) = rest.split_once('/')?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    let pad = pad.trim_matches('/');
    let pad = pad.strip_suffix(".git").unwrap_or(pad);
    (!host.is_empty() && pad.contains('/')).then(|| format!("{host}/{pad}").to_lowercase())
}

/// De services die uit de repo in `root` komen.
pub fn van_project(root: &Path, services: &[Service]) -> Vec<Service> {
    let uit = crate::programma::git().arg("-C").arg(root).args(["remote", "-v"]).output();
    let uit = uit.map(|uit| String::from_utf8_lossy(&uit.stdout).into_owned()).unwrap_or_default();
    let remotes: Vec<String> = uit.lines().filter_map(|regel| repo(regel.split_whitespace().nth(1)?)).collect();
    let mut van: Vec<Service> = services.iter().filter(|service| remotes.contains(&service.repo)).cloned().collect();
    van.sort_by(|a, b| a.naam.cmp(&b.naam));
    van
}

/// De naam van de sleutel in de sleutelhanger. `verwijder.sh` kent hem ook.
const DIENST: &str = "Jera: Render";

/// Een test-Jera en een proef hebben hun eigen.
fn dienst() -> &'static str {
    match (crate::proefmap().is_some(), cfg!(debug_assertions)) {
        (true, _) => "Jera proef: Render",
        (false, true) => "Jera test: Render",
        (false, false) => DIENST,
    }
}

const ACCOUNT: &str = "api";

/// De bewaarde sleutel, of niets. Kan wachten op de sleutelhanger, dus nooit op de main thread.
pub fn lees_sleutel() -> Option<Sleutel> {
    let uit = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-a", ACCOUNT, "-s", dienst(), "-w"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    Sleutel::uit(&String::from_utf8_lossy(&uit.stdout)).filter(|_| uit.status.success())
}

/// Bewaart de sleutel in de sleutelhanger. Hij gaat via de invoer van `security`: wat in de
/// argumenten van een programma staat, kan elk ander programma lezen.
pub fn bewaar_sleutel(sleutel: &Sleutel) -> Result<(), String> {
    let mislukt = || t("De sleutelhanger bewaart de sleutel niet.", "The keychain does not store the key.").to_string();
    let mut kind = Command::new("/usr/bin/security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| mislukt())?;
    if let Some(mut invoer) = kind.stdin.take() {
        let opdracht = format!("add-generic-password -U -a {ACCOUNT} -s \"{}\" -w {}\n", dienst(), sleutel.0);
        let _ = invoer.write_all(opdracht.as_bytes());
    }
    let _ = kind.wait();
    // `security -i` meldt een mislukte opdracht niet, dus Jera leest de sleutel terug.
    if lees_sleutel().as_ref() == Some(sleutel) {
        return Ok(());
    }
    crate::logboek::noteer("render", "de sleutelhanger bewaart de sleutel niet");
    Err(mislukt())
}

/// Haalt de sleutel uit de sleutelhanger.
pub fn vergeet_sleutel() -> Result<(), String> {
    let uit = Command::new("/usr/bin/security")
        .args(["delete-generic-password", "-a", ACCOUNT, "-s", dienst()])
        .stdin(Stdio::null())
        .output()
        .map_err(|fout| fout.to_string())?;
    // 44: hij was er al niet meer.
    if uit.status.success() || uit.status.code() == Some(44) {
        return Ok(());
    }
    let fout = String::from_utf8_lossy(&uit.stderr).trim().to_string();
    crate::logboek::noteer("render", &format!("sleutel verwijderen: {fout}"));
    Err(fout)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    use serde_json::json;

    use super::*;

    /// Een nagemaakte API: geeft per pad een antwoord, en onthoudt wat er gevraagd is.
    fn server(antwoorden: Vec<(&'static str, &'static str, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let luister = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = format!("http://{}", luister.local_addr().unwrap());
        let gevraagd: Arc<Mutex<Vec<String>>> = Arc::default();
        let onthoud = gevraagd.clone();
        std::thread::spawn(move || {
            for lijn in luister.incoming() {
                let mut lijn = lijn.unwrap();
                let mut regels = BufReader::new(lijn.try_clone().unwrap()).lines().map_while(Result::ok);
                let pad = regels.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_string();
                let koppen: Vec<String> = regels.take_while(|regel| !regel.is_empty()).map(|r| r.to_lowercase()).collect();
                let bekend = koppen.contains(&"authorization: bearer rnd_goedgoed".to_string());
                let (kop, tekst) = match antwoorden.iter().find(|(p, _, _)| *p == pad) {
                    _ if !bekend => ("401 Unauthorized", "{}"),
                    Some((_, kop, tekst)) => (*kop, tekst.as_str()),
                    None => ("404 Not Found", "{}"),
                };
                onthoud.lock().unwrap().push(pad);
                let _ = write!(lijn, "HTTP/1.1 {kop}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{tekst}", tekst.len());
            }
        });
        (adres, gevraagd)
    }

    fn api(adres: &str, sleutel: &str) -> Render {
        Render::new(adres, Sleutel::uit(sleutel).unwrap())
    }

    fn rij(id: &str, repo: &str) -> Value {
        json!({ "cursor": format!("na-{id}"), "service": { "id": id, "name": id, "repo": repo, "type": "web_service", "suspended": "not_suspended",
            "dashboardUrl": format!("https://dashboard.render.com/web/{id}"), "serviceDetails": { "url": format!("https://{id}.onrender.com") } } })
    }

    #[test]
    fn leest_alle_bladen_en_de_laatste_deploy() {
        let blad: Vec<Value> = (0..100).map(|i| rij(&format!("srv-{i}"), "https://github.com/a/b")).collect();
        let deploys = json!([
            { "deploy": { "id": "dep-3", "status": "build_failed", "createdAt": "2026-12-03T00:00:00Z", "commit": { "id": "cccccccccc", "message": "Kapot" } } },
            { "deploy": { "id": "dep-2", "status": "live", "createdAt": "2026-12-02T00:00:00Z", "commit": { "id": "bbbbbbbbbb", "message": "Goed\n\nmeer" } } },
        ]);
        let (adres, gevraagd) = server(vec![
            ("/services?limit=100&includePreviews=false", "200 OK", Value::from(blad).to_string()),
            ("/services?limit=100&includePreviews=false&cursor=na-srv-99", "200 OK", json!([rij("srv-x", "git@github.com:A/C.git"), { "service": {} }]).to_string()),
            ("/services/srv-x/deploys?limit=20", "200 OK", deploys.to_string()),
        ]);
        let api = api(&adres, "rnd_goedgoed");
        let services = api.services().unwrap();
        assert_eq!((services.len(), gevraagd.lock().unwrap().len()), (101, 2));
        let regel = api.regel(&services[100]).unwrap();
        assert_eq!((regel.stand, regel.live), (Stand::Mislukt, Some(("bbbbbbb".into(), "Goed".into()))));
        assert_eq!(regel.opent, "https://dashboard.render.com/web/srv-x/deploys/dep-3");
        assert_eq!(api.regel(&services[0]), Err(Fout::Weg));
    }

    #[test]
    fn fouten_van_de_api() {
        let druk = "429 Too Many Requests\r\nRetry-After: 7";
        let (adres, _) = server(vec![("/services?limit=1", druk, "{}".into()), ("/services?limit=100&includePreviews=false", "200 OK", "<html>".into())]);
        assert_eq!(api(&adres, "rnd_foutfout").probeer(), Err(Fout::Geweigerd));
        assert_eq!(api(&adres, "rnd_goedgoed").probeer(), Err(Fout::Rustig(Duration::from_secs(7))));
        assert!(matches!(api(&adres, "rnd_goedgoed").services(), Err(Fout::Anders(_))));
        assert!(matches!(api("http://127.0.0.1:1", "rnd_goedgoed").probeer(), Err(Fout::Anders(_))));
    }

    #[test]
    fn verwijder_sh_kent_de_sleutel() {
        let script = include_str!("../verwijder.sh");
        assert!(script.contains(&format!("security delete-generic-password -a {ACCOUNT} -s '{DIENST}'")));
    }

    #[test]
    fn stand_van_een_service() {
        let van = |statussen: &[&str], gepauzeerd: bool| {
            let service = Service { gepauzeerd, ..service(&rij("srv-1", "https://github.com/a/b")["service"]).unwrap() };
            let deploys: Vec<Value> = statussen.iter().enumerate().map(|(i, s)| json!({ "id": "dep", "status": s, "createdAt": format!("2026-12-{:02}", 20 - i) })).collect();
            let regel = regel(&service, deploys.iter().collect());
            (regel.stand, regel.opent)
        };
        let app = "https://srv-1.onrender.com".to_string();
        assert_eq!(van(&["live"], false), (Stand::Live, app.clone()));
        assert_eq!(van(&["build_in_progress", "live"], false), (Stand::Bezig, app.clone()));
        assert_eq!(van(&["canceled", "live"], false), (Stand::Live, app.clone()));
        assert_eq!(van(&["live"], true).0, Stand::Gepauzeerd);
        assert_eq!(van(&["iets_nieuws", "live"], false).0, Stand::Onbekend);
        assert_eq!(van(&[], false).0, Stand::Onbekend);
    }

    #[test]
    fn een_repo_heeft_een_naam() {
        for adres in [
            "https://github.com/Eigenaar/Naam",
            "https://github.com/eigenaar/naam.git",
            "https://jan:geheim@github.com/eigenaar/naam/",
            "git@github.com:eigenaar/naam.git",
            "ssh://git@github.com:22/eigenaar/naam.git",
        ] {
            assert_eq!(repo(adres).as_deref(), Some("github.com/eigenaar/naam"), "{adres}");
        }
        for adres in ["/x/remotes/naam.git", "file:///x/a/b.git", "../naam", ""] {
            assert_eq!(repo(adres), None, "{adres}");
        }
    }

    #[test]
    fn een_sleutel_is_geen_opdracht() {
        assert!(Sleutel::uit(" rnd_AbC123def456\n").is_some());
        for tekst in ["", "kort", "rnd_abc\nlist-keychains", "rnd_abc\" -A", "rnd abcdefgh"] {
            assert!(Sleutel::uit(tekst).is_none(), "{tekst}");
        }
    }
}
