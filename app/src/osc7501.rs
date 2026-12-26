//! De statuscode OSC 7501: een programma in de terminal meldt zelf of het werkt, op mij wacht
//! of klaar is. Claude Code, Codex, Antigravity en Gebo (een fork van OpenCode) sturen haar.
//! De specificatie en de meting staan in `research/osc-7501.md`.

use crate::status::Gelezen;

/// Het antwoord op de vraag of de terminal de code kent. Zonder antwoord melden Claude Code
/// en Antigravity niets.
pub const ANTWOORD: &str = "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// Wat een reeks zegt.
#[derive(Debug, PartialEq)]
pub enum Bericht {
    /// Het programma vraagt of de terminal de code kent.
    Vraag,
    /// De stand van de sessie. Leeg: het programma trekt zijn melding in.
    Stand(Option<Gelezen>),
    /// Gebo werkt in dit gesprek, of wacht daarin op mij.
    Gesprek(String),
}

/// Leest wat tussen `OSC 7501 ;` en het einde staat: paren `sleutel=waarde` met een dubbele
/// punt ertussen. Een melding met een `id` gaat over een onderdeel van de sessie, zoals een
/// subagent, en telt niet mee voor de stand; bij Gebo is het id dat van het gesprek. Een onbekende
/// stand telt ook niet.
pub fn lees(tekst: &str) -> Option<Bericht> {
    if tekst.trim_start().starts_with('?') {
        return Some(Bericht::Vraag);
    }
    let (mut state, mut kind, mut id) = (None, None, None);
    for paar in tekst.split(':') {
        let Some((sleutel, waarde)) = paar.split_once('=') else { continue };
        match sleutel.trim() {
            "state" => state = Some(waarde.trim()),
            "kind" => kind = Some(waarde.trim()),
            "id" => id = Some(waarde.trim()),
            _ => {}
        }
    }
    if let Some(id) = id {
        let gesprek = id.starts_with("ses_") && matches!(state?, "working" | "blocked");
        return gesprek.then(|| Bericht::Gesprek(id.to_string()));
    }
    let stand = match state? {
        "working" => Some(Gelezen::Bezig),
        "blocked" if kind == Some("question") => Some(Gelezen::Antwoord),
        // Toestemming, inloggen, of zonder soort.
        "blocked" => Some(Gelezen::Toestemming),
        "idle" | "done" | "error" => Some(Gelezen::Klaar),
        "clear" => None,
        _ => return None,
    };
    Some(Bericht::Stand(stand))
}

const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
/// Hiermee begint een reeks, na ESC.
const KOP: &[u8] = b"]7501;";
/// Langer mag een reeks niet zijn; wat langer is, telt niet.
const MAX: usize = 4096;

#[derive(Clone, Copy, Default)]
enum Staat {
    #[default]
    Buiten,
    /// Na ESC: zoveel tekens van `KOP` kloppen al.
    Kop(usize),
    In,
    /// In de reeks, na ESC: met een backslash erna is ze uit.
    InEsc,
}

/// Zoekt de reeksen in de uitvoer van een programma. De uitvoer komt in stukken; een reeks
/// kan over twee stukken lopen.
#[derive(Default)]
pub struct Zoeker {
    staat: Staat,
    tekst: Vec<u8>,
}

impl Zoeker {
    /// Leest een stuk uitvoer en geeft elke hele reeks daarin aan `bij`.
    pub fn voer(&mut self, stuk: &[u8], mut bij: impl FnMut(Bericht)) {
        for &b in stuk {
            self.staat = match self.staat {
                Staat::Kop(n) if b == KOP[n] && n + 1 == KOP.len() => {
                    self.tekst.clear();
                    Staat::In
                }
                Staat::Kop(n) if b == KOP[n] => Staat::Kop(n + 1),
                Staat::In if b == ESC => Staat::InEsc,
                Staat::In if b != BEL && self.tekst.len() < MAX => {
                    self.tekst.push(b);
                    Staat::In
                }
                Staat::In if b == BEL => self.meld(&mut bij),
                Staat::InEsc if b == b'\\' => self.meld(&mut bij),
                // De reeks werd niet afgemaakt en er begint een nieuwe.
                Staat::InEsc if b == KOP[0] => Staat::Kop(1),
                _ if b == ESC => Staat::Kop(0),
                _ => Staat::Buiten,
            };
        }
    }

    fn meld(&self, bij: &mut impl FnMut(Bericht)) -> Staat {
        if let Some(bericht) = std::str::from_utf8(&self.tekst).ok().and_then(lees) {
            bij(bericht);
        }
        Staat::Buiten
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berichten(stukken: &[&[u8]]) -> Vec<Bericht> {
        let (mut zoeker, mut uit) = (Zoeker::default(), Vec::new());
        for stuk in stukken {
            zoeker.voer(stuk, |bericht| uit.push(bericht));
        }
        uit
    }

    /// De reeksen die Claude Code 2.1.333, Codex 0.172.0 en Antigravity 1.5.20 stuurden.
    #[test]
    fn gemeten_reeksen() {
        let stand = |g| Bericht::Stand(Some(g));
        let gemeten: [(&[u8], Bericht); 9] = [
            (b"\x1b]7501;?\x07", Bericht::Vraag),
            (b"\x1b]7501;state=idle:app=claude-code\x07", stand(Gelezen::Klaar)),
            (b"\x1b]7501;state=working:app=claude-code:msg=MSBzaGVsbCBzdGlsbCBydW5uaW5n\x07", stand(Gelezen::Bezig)),
            (
                b"\x1b]7501;state=blocked:app=claude-code:kind=question:msg=YW5zd2VyOiByb29kIG9mIGJsYXV3PyAoUm9vZCDCtyBCbGF1dyk=\x07",
                stand(Gelezen::Antwoord),
            ),
            (
                b"\x1b]7501;state=blocked:app=claude-code:kind=permission:msg=YXBwcm92ZSBCYXNoOiB0b3VjaCBwcm9lZi1jbGF1ZGUudHh0\x07",
                stand(Gelezen::Toestemming),
            ),
            (b"\x1b]7501;state=done:app=claude-code\x07", stand(Gelezen::Klaar)),
            (b"\x1b]7501;state=blocked:app=codex:kind=permission\x1b\\", stand(Gelezen::Toestemming)),
            (b"\x1b]7501;state=done:app=codex\x1b\\", stand(Gelezen::Klaar)),
            (b"\x1b]7501;state=blocked:kind=auth:app=antigravity:msg=U2lnbiBpbiByZXF1aXJlZA==\x07", stand(Gelezen::Toestemming)),
        ];
        for (reeks, bericht) in gemeten {
            assert_eq!(berichten(&[reeks]), [bericht], "{}", String::from_utf8_lossy(reeks));
        }
    }

    /// Een subagent of een shell op de achtergrond heeft een eigen `id`: dat is niet de sessie.
    #[test]
    fn onderdeel_telt_niet() {
        let reeksen: [&[u8]; 2] = [
            b"\x1b]7501;state=working:app=claude-code:id=a1f2190350858dd92:title=U2xlZXAgMjUgc2Vjb25kZW4=\x07",
            b"\x1b]7501;state=clear:id=a1f2190350858dd92\x07",
        ];
        assert_eq!(berichten(&reeksen), []);
        assert_eq!(berichten(&[b"\x1b]7501;state=clear\x07"]), [Bericht::Stand(None)]);
        assert_eq!(berichten(&[b"\x1b]7501;state=onbekend\x07"]), []);
    }

    /// De reeksen die OpenCode 2.6.6 stuurde: één melding voor het geheel en een met `id` per
    /// sessie in zijn tabs. Een subagent valt onder zijn sessie en krijgt geen eigen melding.
    #[test]
    fn opencode() {
        let stand = |g| Bericht::Stand(Some(g));
        let reeksen: [(&[u8], Option<Bericht>); 7] = [
            (b"\x1b]7501;?\x1b\\", Some(Bericht::Vraag)),
            (b"\x1b]7501;state=idle:app=opencode\x1b\\", Some(stand(Gelezen::Klaar))),
            (b"\x1b]7501;state=working:app=opencode:title=Q3JlYXRlIHByb2VmLnR4dCBmaWxl\x1b\\", Some(stand(Gelezen::Bezig))),
            (b"\x1b]7501;state=working:id=ses_d67e3cd80ffeMdD8Wm71bQIDYw:app=opencode:title=Q3JlYXRlIHByb2VmLnR4dCBmaWxl\x1b\\", Some(Bericht::Gesprek("ses_d67e3cd80ffeMdD8Wm71bQIDYw".into()))),
            (
                b"\x1b]7501;state=blocked:kind=permission:app=opencode:title=Q3JlYXRlIHByb2VmLnR4dCBmaWxl:msg=UGVybWlzc2lvbiBuZWVkcyBpbnB1dA==\x1b\\",
                Some(stand(Gelezen::Toestemming)),
            ),
            (b"\x1b]7501;state=blocked:kind=question:app=opencode:title=UmVkIG9yIGJsdWUgcHJlZmVyZW5jZQ==:msg=SW5wdXQgbmVlZHMgcmVzcG9uc2U=\x1b\\", Some(stand(Gelezen::Antwoord))),
            (b"\x1b]7501;state=clear:id=ses_d67e3cd80ffeMdD8Wm71bQIDYw\x1b\\", None),
        ];
        for (reeks, bericht) in reeksen {
            assert_eq!(berichten(&[reeks]), bericht.into_iter().collect::<Vec<_>>(), "{}", String::from_utf8_lossy(reeks));
        }
    }

    /// Een programma dat halverwege een reeks stopt, verstopt de volgende niet. Wat te lang is, telt niet.
    #[test]
    fn afgebroken_of_te_lang() {
        let klaar = [Bericht::Stand(Some(Gelezen::Klaar))];
        assert_eq!(berichten(&[b"\x1b]7501;state=wor\x1b]7501;state=idle\x07"]), klaar);
        let lang = [b"\x1b]7501;state=working:msg=", &[b'a'; 2 * MAX][..], b"\x07\x1b]7501;state=idle\x07"].concat();
        assert_eq!(berichten(&[&lang]), klaar);
    }

    /// Tussen andere uitvoer, en in stukken geknipt op elke plek.
    #[test]
    fn in_stukken() {
        let uitvoer = b"tekst\x1b]0;\xe2\xa0\xb9 naam | map\x07\x1b[2K\x1b]7501;state=working:app=codex\x1b\\meer\x1b]7501;state=idle:app=codex\x1b\\";
        let verwacht = [Bericht::Stand(Some(Gelezen::Bezig)), Bericht::Stand(Some(Gelezen::Klaar))];
        for knip in 0..=uitvoer.len() {
            assert_eq!(berichten(&[&uitvoer[..knip], &uitvoer[knip..]]), verwacht, "geknipt op {knip}");
        }
    }
}
