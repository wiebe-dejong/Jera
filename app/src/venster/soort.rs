//! Wat er in een sessie draait: het commando, het woord en het icoon per programma.

use crate::antigravity;
use crate::claude;
use crate::codex;
use crate::taal::t;

/// Het commando waarmee elke sessie start, via de eigen shell.
pub(super) const STARTCOMMANDO: &str = "claude";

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
    /// Een terminal is de shell zelf.
    pub(super) fn commando(self, gesprek: Option<&str>) -> String {
        let verder = |vlag: &str| gesprek.map(|id| format!(" {vlag} {id}")).unwrap_or_default();
        match self {
            Soort::Claude => format!("{STARTCOMMANDO}{}", verder("--resume")),
            Soort::Terminal => String::new(),
            // Zonder `--no-daemon` werkt de gedeelde server na het sluiten door aan de beurt.
            // De titel is de standaard van Codex met het id van het gesprek erachter, zie `codex.rs`.
            Soort::Codex => format!(
                r#"codex --no-daemon -c 'tui.terminal_title=["activity","thread-name","project-name","thread-id"]'{}"#,
                verder("resume")
            ),
            // `agy` zet alleen een titel met een eigen `title`-commando. `--settings` geldt voor
            // deze sessie en laat `settings.json` met rust. Zie `antigravity.rs`.
            Soort::Antigravity => {
                let titel = r#"j=$(cat); v() { printf %s \"$j\" | /usr/bin/plutil -extract $1 raw -o - -- - 2>/dev/null; }; echo \"$(v conversation_id) $(v conversation_title)\""#;
                format!(r#"agy --settings '{{"title":{{"type":"command","command":"{titel}"}}}}'{}"#, verder("--resume"))
            }
            // Met `--standalone` stopt de server mee met de sessie; de gedeelde server werkt na het
            // sluiten door aan de beurt. Houd de melding zichtbaar tot de gebruiker de sessie sluit.
            Soort::Gebo => format!(
                "if command -v gebo >/dev/null; then gebo --standalone{}; else print '{}'; read -r; fi",
                verder("--session"),
                t(
                    "Gebo niet gevonden. Bouw het met gebo.sh in de map van Gebo en start een nieuwe sessie. Druk op Enter om te sluiten.",
                    "Gebo not found. Build it with gebo.sh in the Gebo folder and start a new session. Press Enter to close.",
                ),
            ),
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
