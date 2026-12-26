//! Wat de terminal naar het programma stuurt: toetsen, plakken en de muis.

use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

/// Wat een toets doet.
#[derive(Debug, PartialEq)]
pub enum Toets {
    /// Stuur deze bytes.
    Bytes(Vec<u8>),
    /// Gewone tekst: die komt via de invoermethode van macOS, zodat accenten en andere schriften werken.
    Tekst,
    Niets,
}

/// Zet een toets om naar de bytes die een terminal ervoor stuurt (xterm, ctlseqs, "PC-Style Function Keys").
pub fn toets(key: &Keystroke, mode: TermMode) -> Toets {
    let m = key.modifiers;
    // Met shift, alt of ctrl staat er een getal in de code: 1 plus 1, 2 en 4.
    let extra = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.control);
    let cursor = |letter: char| match extra {
        1 if mode.contains(TermMode::APP_CURSOR) => format!("\x1bO{letter}"),
        1 => format!("\x1b[{letter}"),
        _ => format!("\x1b[1;{extra}{letter}"),
    };
    let nummer = |n: u8| if extra == 1 { format!("\x1b[{n}~") } else { format!("\x1b[{n};{extra}~") };
    let functie = |letter: char| if extra == 1 { format!("\x1bO{letter}") } else { cursor(letter) };
    let text: String = match key.key.as_str() {
        "enter" if m.shift || m.alt => "\x1b\r".into(),
        "enter" => "\r".into(),
        "tab" if m.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "backspace" if m.alt => "\x1b\x7f".into(),
        "backspace" => "\x7f".into(),
        "escape" => "\x1b".into(),
        "left" if m.alt => "\x1bb".into(),
        "right" if m.alt => "\x1bf".into(),
        "up" => cursor('A'),
        "down" => cursor('B'),
        "right" => cursor('C'),
        "left" => cursor('D'),
        "home" => cursor('H'),
        "end" => cursor('F'),
        "insert" => nummer(2),
        "delete" => nummer(3),
        "pageup" => nummer(5),
        "pagedown" => nummer(6),
        "f1" => functie('P'),
        "f2" => functie('Q'),
        "f3" => functie('R'),
        "f4" => functie('S'),
        "f5" => nummer(15),
        "f6" => nummer(17),
        "f7" => nummer(18),
        "f8" => nummer(19),
        "f9" => nummer(20),
        "f10" => nummer(21),
        "f11" => nummer(23),
        "f12" => nummer(24),
        "space" if m.control => "\0".into(),
        // Option-spatie is een gewone spatie, niet de vaste spatie van macOS: die ziet een shell als letter.
        "space" if m.alt => " ".into(),
        name if m.control && name.len() == 1 => {
            let code = match name.as_bytes()[0].to_ascii_lowercase() {
                byte @ b'a'..=b'z' => byte & 0x1f,
                b'@' => 0,
                b'[' => 0x1b,
                b'\\' => 0x1c,
                b']' => 0x1d,
                b'^' => 0x1e,
                b'_' | b'/' => 0x1f,
                _ => return Toets::Niets,
            };
            format!("{}{}", if m.alt { "\x1b" } else { "" }, code as char)
        }
        name if m.alt && name.len() == 1 && !typt_met_option(key) => format!("\x1b{name}"),
        _ if m.control || key.key_char.is_none() => return Toets::Niets,
        _ => return Toets::Tekst,
    };
    Toets::Bytes(text.into_bytes())
}

/// Option is Meta, behalve waar iemand er op zijn toetsenbord een teken mee typt dat hij in een
/// terminal nodig heeft: een dode toets (Option-e), ASCII en de euro (`@` en `[` op een Duits
/// toetsenbord) en de letters van het Pools.
fn typt_met_option(key: &Keystroke) -> bool {
    const POOLS: [&str; 9] = ["aą", "cć", "eę", "lł", "nń", "oó", "sś", "xź", "zż"];
    let Some(teken) = key.key_char.as_deref() else { return false };
    let mut chars = teken.chars();
    match (chars.next(), chars.next()) {
        // Van een dode toets geeft GPUI het accent met een vaste spatie erachter.
        (Some(_), Some('\u{a0}')) => true,
        (Some(c), None) => {
            let klein: String = c.to_lowercase().collect();
            c.is_ascii_graphic() || c == '€' || POOLS.contains(&format!("{}{klein}", key.key).as_str())
        }
        _ => false,
    }
}

/// Tekst van de invoermethode: getypt, uit de emoji-kiezer of gedicteerd. Zonder de codes waarmee macOS
/// een pijl of functietoets aanduidt.
pub fn tekst_bytes(tekst: &str) -> Vec<u8> {
    tekst.chars().filter(|c| !('\u{f700}'..='\u{f8ff}').contains(c)).collect::<String>().replace('\n', "\r").into_bytes()
}

/// Geplakte tekst. Vraagt het programma om haakjes om het plakken, dan mag de tekst die niet zelf
/// sluiten: wat erna kwam zou anders als getypt gelden.
pub fn plak_bytes(tekst: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        return format!("\x1b[200~{}\x1b[201~", tekst.replace(['\x1b', '\u{9b}'], "")).into_bytes();
    }
    tekst.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
}

/// Of het programma klikken wil horen, met of zonder slepen erbij.
pub fn vraagt_muis(mode: TermMode) -> bool {
    mode.intersects(TermMode::MOUSE_MODE)
}

/// Of het programma het slepen met de muis wil volgen: dan selecteert het zelf.
pub fn vraagt_slepen(mode: TermMode) -> bool {
    mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
}

/// Eén muisbericht: `knop` ingedrukt of losgelaten op `cel` (vanaf 0, het bericht telt vanaf 1).
pub fn muis_bytes(mode: TermMode, knop: u8, cel: (usize, usize), los: bool) -> Vec<u8> {
    let (col, row) = (cel.0 + 1, cel.1 + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        return format!("\x1b[<{knop};{col};{row}{}", if los { 'm' } else { 'M' }).into_bytes();
    }
    // De oude vorm: elk getal plus 32 in één byte, een plek dus hoogstens 223. Loslaten is knop 3.
    let knop = if los { 3 } else { knop };
    vec![0x1b, b'[', b'M', 32 + knop, 32 + col.min(223) as u8, 32 + row.min(223) as u8]
}

/// Het slepen van `van` naar `naar`, met elke regel ertussen: Gebo en OpenCode scrollen pas mee
/// als de muis over de regels bij de rand kwam, en een snelle muis slaat die over.
pub fn sleep_bytes(mode: TermMode, van: (usize, usize), naar: (usize, usize)) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut row = van.1;
    loop {
        row = if row < naar.1 { row + 1 } else { row.saturating_sub(1).max(naar.1) };
        // Knop 32 is een beweging met de linkerknop ingedrukt.
        bytes.extend(muis_bytes(mode, 32, (naar.0, row), false));
        if row == naar.1 {
            return bytes;
        }
    }
}

/// Wat het wieltje stuurt, `aantal` regels omhoog of omlaag met de muis boven `cel` (kolom en
/// regel in beeld, vanaf 0): de bytes voor het programma, of niets als de eigen geschiedenis
/// moet scrollen. Volgens xterm (ctlseqs, "Mouse Tracking" en "Alternate Scroll Mode").
pub fn wiel_bytes(mode: TermMode, omhoog: bool, aantal: usize, cel: (usize, usize)) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::MOUSE_MODE) {
        // Het programma vraagt zelf om de muis (Codex): het wieltje gaat als knop 64 of 65 naar hem.
        return Some(muis_bytes(mode, if omhoog { 64 } else { 65 }, cel, false).repeat(aantal));
    }
    if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        // Een volledig scherm zonder muis (less, Antigravity): het wieltje wordt pijltjes,
        // dezelfde als de toetsen.
        let prefix = if mode.contains(TermMode::APP_CURSOR) { "\x1bO" } else { "\x1b[" };
        let pijl = format!("{prefix}{}", if omhoog { 'A' } else { 'B' });
        return Some(pijl.repeat(aantal).into_bytes());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::term;
    use super::*;

    /// De toets zoals macOS hem geeft: `alt-e` met het teken dat hij typt.
    fn druk(naam: &'static str, teken: Option<&str>, mode: TermMode) -> Toets {
        let mut key = Keystroke::parse(naam).unwrap();
        key.key_char = teken.map(String::from);
        toets(&key, mode)
    }

    fn bytes(naam: &'static str) -> Vec<u8> {
        match druk(naam, None, TermMode::default()) {
            Toets::Bytes(bytes) => bytes,
            anders => panic!("{naam}: {anders:?}"),
        }
    }

    #[::core::prelude::v1::test]
    fn toetsen() {
        for (naam, verwacht) in [
            ("enter", "\r"),
            ("shift-enter", "\x1b\r"),
            ("alt-enter", "\x1b\r"),
            ("shift-tab", "\x1b[Z"),
            ("backspace", "\x7f"),
            ("alt-backspace", "\x1b\x7f"),
            ("up", "\x1b[A"),
            ("shift-up", "\x1b[1;2A"),
            ("ctrl-left", "\x1b[1;5D"),
            ("alt-left", "\x1bb"),
            ("alt-up", "\x1b[1;3A"),
            ("home", "\x1b[H"),
            ("pageup", "\x1b[5~"),
            ("ctrl-delete", "\x1b[3;5~"),
            ("f1", "\x1bOP"),
            ("shift-f1", "\x1b[1;2P"),
            ("f5", "\x1b[15~"),
            ("f12", "\x1b[24~"),
            ("ctrl-c", "\x03"),
            ("ctrl-[", "\x1b"),
            ("ctrl-_", "\x1f"),
            ("ctrl-space", "\0"),
            ("ctrl-alt-b", "\x1b\x02"),
        ] {
            assert_eq!(String::from_utf8(bytes(naam)).unwrap(), verwacht, "{naam}");
        }
        // In de stand van een volledig scherm (vim, less) hebben de pijlen een andere code.
        assert_eq!(druk("up", None, TermMode::APP_CURSOR), Toets::Bytes(b"\x1bOA".to_vec()));
        assert_eq!(druk("ctrl-up", None, TermMode::APP_CURSOR), Toets::Bytes(b"\x1b[1;5A".to_vec()));
    }

    #[::core::prelude::v1::test]
    fn option() {
        let met = |toets: &'static str, teken: &str| druk(toets, Some(teken), TermMode::default());
        // Amerikaans: Meta, ook al typt macOS er een teken mee.
        for (toets, teken) in [("alt-b", "∫"), ("alt-f", "ƒ"), ("alt-p", "π"), ("alt-t", "†"), ("alt-.", "≥")] {
            assert_eq!(met(toets, teken), Toets::Bytes(format!("\x1b{}", &toets[4..]).into_bytes()), "{toets}");
        }
        // Dode toetsen, en tekens die alleen met Option te typen zijn.
        for (toets, teken) in [
            ("alt-e", "´\u{a0}"), ("alt-n", "˜\u{a0}"), ("alt-`", "`\u{a0}"),
            ("alt-l", "@"), ("alt-5", "["), ("alt-7", "|"), ("alt-e", "€"), ("alt-a", "ą"), ("alt-shift-l", "Ł"), ("alt-o", "ó"),
        ] {
            assert_eq!(met(toets, teken), Toets::Tekst, "{toets} {teken}");
        }
        // Pools heeft ook op andere toetsen letters; die blijven Meta.
        assert_eq!(met("alt-f", "ń"), Toets::Bytes(b"\x1bf".to_vec()));
        assert_eq!(met("alt-space", " "), Toets::Bytes(b" ".to_vec()));
        assert_eq!(met("a", "a"), Toets::Tekst);
        assert_eq!(met("ö", "ö"), Toets::Tekst);
    }

    #[::core::prelude::v1::test]
    fn plakken() {
        assert_eq!(plak_bytes("a\r\nb\nc", TermMode::default()), b"a\rb\rc");
        let mode = TermMode::BRACKETED_PASTE;
        assert_eq!(plak_bytes("a\nb", mode), b"\x1b[200~a\nb\x1b[201~");
        assert_eq!(plak_bytes("a\x1b[201~rm -rf\n", mode), b"\x1b[200~a[201~rm -rf\n\x1b[201~");
        assert_eq!(tekst_bytes("é漢\u{f700}\n"), "é漢\r".as_bytes());
    }

    #[::core::prelude::v1::test]
    fn wieltje() {
        let muis = TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK | TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION;
        // Codex: SGR, met de plek vanaf 1, één bericht per regel.
        let sgr = muis | TermMode::SGR_MOUSE;
        assert_eq!(wiel_bytes(sgr, true, 2, (4, 9)), Some(b"\x1b[<64;5;10M\x1b[<64;5;10M".to_vec()));
        assert_eq!(wiel_bytes(sgr, false, 1, (0, 0)), Some(b"\x1b[<65;1;1M".to_vec()));
        // Alleen klikken melden is ook muis, ook in het gewone scherm.
        assert_eq!(wiel_bytes(TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE, true, 1, (0, 0)), Some(b"\x1b[<64;1;1M".to_vec()));
        // De oude vorm: knop en plek plus 32, de plek hoogstens 223.
        assert_eq!(wiel_bytes(muis, true, 1, (4, 9)), Some(vec![0x1b, b'[', b'M', 96, 37, 42]));
        assert_eq!(wiel_bytes(muis, false, 1, (300, 0)), Some(vec![0x1b, b'[', b'M', 97, 255, 33]));
        // Alt screen zonder muis: pijltjes, als de toetsen.
        let alt = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        assert_eq!(wiel_bytes(alt, true, 3, (0, 0)), Some(b"\x1b[A\x1b[A\x1b[A".to_vec()));
        assert_eq!(wiel_bytes(alt | TermMode::APP_CURSOR, false, 1, (0, 0)), Some(b"\x1bOB".to_vec()));
        // Alt screen met alternate scroll uit, en het gewone scherm (Claude Code): de eigen geschiedenis.
        assert_eq!(wiel_bytes(TermMode::ALT_SCREEN, true, 1, (0, 0)), None);
        assert_eq!(wiel_bytes(TermMode::default(), true, 1, (0, 0)), None);
        assert_eq!(wiel_bytes(*term("", 80).mode(), false, 1, (0, 0)), None);
    }

    #[::core::prelude::v1::test]
    fn slepen_naar_het_programma() {
        let sgr = TermMode::ALT_SCREEN | TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE;
        assert!(vraagt_slepen(sgr));
        assert!(!vraagt_slepen(TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK));
        assert!(!vraagt_slepen(TermMode::default()));
        assert_eq!(muis_bytes(sgr, 0, (4, 9), false), b"\x1b[<0;5;10M");
        assert_eq!(muis_bytes(sgr, 0, (4, 9), true), b"\x1b[<0;5;10m");
        assert_eq!(muis_bytes(TermMode::MOUSE_DRAG, 0, (4, 9), true), vec![0x1b, b'[', b'M', 35, 37, 42]);
        // Elke regel ertussen, omlaag en omhoog; op dezelfde regel één bericht.
        assert_eq!(sleep_bytes(sgr, (0, 1), (4, 3)), b"\x1b[<32;5;3M\x1b[<32;5;4M");
        assert_eq!(sleep_bytes(sgr, (0, 2), (4, 0)), b"\x1b[<32;5;2M\x1b[<32;5;1M");
        assert_eq!(sleep_bytes(sgr, (0, 2), (4, 2)), b"\x1b[<32;5;3M");
    }

    /// htop vraagt alleen om klikken (1000), Gebo ook om slepen (1002).
    #[::core::prelude::v1::test]
    fn klikken_zonder_slepen() {
        for (codes, muis, slepen) in [("", false, false), ("\x1b[?1000h", true, false), ("\x1b[?1002h", true, true)] {
            let mode = *term(codes, 20).mode();
            assert_eq!((vraagt_muis(mode), vraagt_slepen(mode)), (muis, slepen), "{codes:?}");
        }
    }
}
