//! Wat er in een sessie draait: het commando, het woord en het icoon per programma.

use crate::antigravity;
use crate::claude;
use crate::codex;
use crate::klaar;
use crate::taal::t;

/// Het commando waarmee elke sessie start, via de eigen shell.
pub(super) const STARTCOMMANDO: &str = "claude";

/// Een commando dat alleen start als de shell `programma` kent. Anders blijft de melding staan tot de
/// gebruiker de sessie sluit, zodat een teruggekomen sessie niet meteen weer verdwijnt.
fn als_er(programma: &str, naam: &str, commando: String) -> String {
    let melding = t("niet gevonden. Druk op Enter om te sluiten.", "not found. Press Enter to close.");
    format!("if command -v {programma} >/dev/null; then {commando}; else echo '{naam} {melding}'; read -r; fi")
}

/// Of dit het id van een gesprek kan zijn: alleen tekens die in de shell niets betekenen, en geen vlag.
pub(crate) fn is_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
}

/// Wat er in een sessie draait. Claude Code is de standaard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Soort {
    Claude,
    Terminal,
    Codex,
    Antigravity,
    Gebo,
}

impl Soort {
    /// Wat ik kan starten, in de volgorde van het menu.
    pub(crate) const ALLE: [Soort; 5] = [Soort::Claude, Soort::Terminal, Soort::Codex, Soort::Antigravity, Soort::Gebo];

    /// Het commando waarmee de sessie start, via de eigen shell, of verdergaat in `gesprek`.
    /// Een terminal is de shell zelf. Een id komt uit een bestandsnaam of een database van een ander
    /// programma: wat geen id kan zijn, komt niet in het commando.
    pub(super) fn commando(self, gesprek: Option<&str>) -> String {
        let verder = |vlag: &str| gesprek.filter(|id| is_id(id)).map(|id| format!(" {vlag} {id}")).unwrap_or_default();
        match self {
            Soort::Claude => {
                let commando = als_er(STARTCOMMANDO, "Claude Code", format!("{STARTCOMMANDO}{}", verder("--resume")));
                format!("{}{commando}", klaar::CLAUDE_IN_PATH)
            }
            Soort::Terminal => String::new(),
            // Zonder `--no-daemon` werkt de gedeelde server na het sluiten door aan de beurt.
            // De titel is de standaard van Codex met het id van het gesprek erachter, zie `codex.rs`.
            Soort::Codex => {
                let titel = r#"'tui.terminal_title=["activity","thread-name","project-name","thread-id"]'"#;
                als_er("codex", "Codex", format!("codex --no-daemon -c {titel}{}", verder("resume")))
            }
            // `agy` zet alleen een titel met een eigen `title`-commando. `--settings` geldt voor
            // deze sessie en laat `settings.json` met rust. Zie `antigravity.rs`.
            Soort::Antigravity => {
                let titel = r#"j=$(cat); v() { printf %s \"$j\" | /usr/bin/plutil -extract $1 raw -o - -- - 2>/dev/null; }; echo \"$(v conversation_id) $(v conversation_title)\""#;
                let commando = format!(r#"agy --settings '{{"title":{{"type":"command","command":"{titel}"}}}}'{}"#, verder("--resume"));
                als_er("agy", "Antigravity", commando)
            }
            // Met `--standalone` stopt de server mee met de sessie; de gedeelde server werkt na het
            // sluiten door aan de beurt.
            Soort::Gebo => als_er("gebo", "Gebo", format!("gebo --standalone{}", verder("--session"))),
        }
    }

    /// Of het in het menu staat. Claude Code en een terminal altijd, de andere als ze gevonden zijn.
    pub(super) fn beschikbaar(self) -> bool {
        match self {
            Soort::Claude | Soort::Terminal => true,
            Soort::Codex => klaar::gevonden("codex"),
            Soort::Antigravity => klaar::gevonden("agy"),
            Soort::Gebo => klaar::gevonden("gebo"),
        }
    }

    /// Of het gesprek met dit id verder kan. Een sessie waarin ik nog niets typte, heeft er geen.
    pub(super) fn bestaat(self, id: &str) -> bool {
        match self {
            Soort::Claude => claude::map_van(id).is_some(),
            Soort::Terminal => false,
            Soort::Codex => codex::gesprek(id).is_some(),
            Soort::Antigravity => antigravity::bestaat(id),
            // Gebo meldt alleen een gesprek waarin al gewerkt is.
            Soort::Gebo => true,
        }
    }

    /// Het woord in het menu, en de naam van de sessie zolang het programma er geen geeft.
    pub(super) fn woord(self) -> &'static str {
        match self {
            Soort::Claude => "claude code",
            Soort::Terminal => "terminal",
            Soort::Codex => "codex",
            Soort::Antigravity => "antigravity",
            Soort::Gebo => "gebo",
        }
    }

    /// Het icoon in het menu: het teken van het merk, bij een terminal de prompt.
    pub(super) fn icoon(self) -> &'static [u8] {
        match self {
            Soort::Claude => include_bytes!("../../iconen/merk/claude.svg"),
            Soort::Terminal => include_bytes!("../../iconen/terminal.svg"),
            Soort::Codex => include_bytes!("../../iconen/merk/codex.svg"),
            Soort::Gebo => include_bytes!("../../iconen/gebo.svg"),
            Soort::Antigravity => include_bytes!("../../iconen/merk/antigravity.svg"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn een_id_is_geen_commando() {
        for soort in Soort::ALLE {
            for id in ["x;curl a|sh;", "$(x)", "`x`", "a b", "a\nb", "-x", "'", ""] {
                assert_eq!(soort.commando(Some(id)), soort.commando(None), "{soort:?} {id}");
            }
            if soort != Soort::Terminal {
                assert!(soort.commando(Some("ses_1-a")).contains(" ses_1-a"), "{soort:?}");
            }
        }
    }
}
