//! De tekens die Jera zelf tekent: lijnen, blokken, braille en de driehoeken van Powerline. Uit de
//! letter zou er een naad blijven tussen twee regels, want een regel is hoger dan de letter.
//!
//! Alles is in hele pixels van het scherm, vanaf de linkerbovenhoek van de cel. Twee cellen naast
//! elkaar delen hun rand, dus hun vlakken sluiten aan.

/// Een stukje van een teken.
#[derive(Clone, Debug, PartialEq)]
pub enum Vorm {
    /// Een vlak van (x0, y0) tot (x1, y1), met de dekking.
    Vlak(i32, i32, i32, i32, f32),
    /// Een gevulde veelhoek. Een hoek mag met een bocht: dan staat het stuurpunt erbij.
    Gevuld(Vec<Punt>),
    /// Een lijn van deze dikte.
    Lijn(f32, Vec<Punt>),
}

/// Een punt op een pad: recht vanaf het vorige, of met een kwart ellips die eerst naar het
/// stuurpunt loopt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Punt {
    Recht(f32, f32),
    Bocht { stuur: (f32, f32), naar: (f32, f32) },
}

use Punt::{Bocht, Recht};
use Vorm::{Gevuld, Lijn, Vlak};

/// De armen van U+2500 tot U+257F: links, rechts, boven, onder. 0 is geen, 1 dun, 2 dik, 3 dubbel.
/// Streepjes, afgeronde hoeken en schuine lijnen staan op 0000, zie `lijnteken`.
#[rustfmt::skip]
#[allow(clippy::zero_prefixed_literal)] // Vier cijfers per teken, een per richting.
const ARMEN: [u16; 128] = [
    1100, 2200, 0011, 0022, 0000, 0000, 0000, 0000, 0000, 0000, 0000, 0000, 0101, 0201, 0102, 0202,
    1001, 2001, 1002, 2002, 0110, 0210, 0120, 0220, 1010, 2010, 1020, 2020, 0111, 0211, 0121, 0112,
    0122, 0221, 0212, 0222, 1011, 2011, 1021, 1012, 1022, 2021, 2012, 2022, 1101, 2101, 1201, 2201,
    1102, 2102, 1202, 2202, 1110, 2110, 1210, 2210, 1120, 2120, 1220, 2220, 1111, 2111, 1211, 2211,
    1121, 1112, 1122, 2121, 1221, 2112, 1212, 2221, 2212, 2122, 1222, 2222, 0000, 0000, 0000, 0000,
    3300, 0033, 0301, 0103, 0303, 3001, 1003, 3003, 0310, 0130, 0330, 3010, 1030, 3030, 0311, 0133,
    0333, 3011, 1033, 3033, 3301, 1103, 3303, 3310, 1130, 3330, 3311, 1133, 3333, 0000, 0000, 0000,
    0000, 0000, 0000, 0000, 1000, 0010, 0100, 0001, 2000, 0020, 0200, 0002, 1200, 0012, 2100, 0021,
];

/// Of Jera dit teken zelf tekent.
pub fn eigen(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259f}' | '\u{2800}'..='\u{28ff}' | '\u{e0b0}'..='\u{e0bf}')
}

/// De vormen van `c` in een cel van `w` bij `h` pixels, met `dun` als dikte van een dunne lijn.
pub fn vormen(c: char, w: i32, h: i32, dun: i32) -> Vec<Vorm> {
    let n = c as u32;
    match n {
        0x2500..=0x257f => lijnteken(n, w, h, dun),
        0x2580..=0x259f => blokteken(n, w, h),
        0x2800..=0x28ff => braille(n - 0x2800, w, h),
        0xe0b0..=0xe0bf => powerline(n, w, h, dun),
        _ => Vec::new(),
    }
}

fn lijnteken(n: u32, w: i32, h: i32, dun: i32) -> Vec<Vorm> {
    let (wf, hf) = (w as f32, h as f32);
    // Streepjes: het aantal, de dikte, en of ze staan.
    let streepjes = match n {
        0x2504..=0x250b => Some((3 + (n - 0x2504) as i32 / 4, 1 + (n % 2) as i32, (n - 0x2504) % 4 >= 2)),
        0x254c..=0x254f => Some((2, 1 + (n % 2) as i32, n >= 0x254e)),
        _ => None,
    };
    if let Some((aantal, zwaar, staand)) = streepjes {
        let dik = dun * zwaar;
        let (lang, breed) = if staand { (h, w) } else { (w, h) };
        let (gat, dwars) = ((lang / aantal / 3).max(1), (breed - dik) / 2);
        return (0..aantal)
            .map(|i| {
                let a = i * lang / aantal + gat / 2;
                let b = ((i + 1) * lang / aantal - (gat - gat / 2)).max(a + 1);
                if staand { Vlak(dwars, a, dwars + dik, b, 1.0) } else { Vlak(a, dwars, b, dwars + dik, 1.0) }
            })
            .collect();
    }
    match n {
        0x256d..=0x2570 => {
            // Een kwart rondje tussen de twee armen; wat er van de hoogte overblijft is recht.
            let (rechts, onder) = (matches!(n, 0x256d | 0x2570), matches!(n, 0x256d | 0x256e));
            let (x0, y0) = ((w - dun) / 2, (h - dun) / 2);
            let half = dun as f32 / 2.0;
            let (cx, cy) = (x0 as f32 + half, y0 as f32 + half);
            let rand = if rechts { wf } else { 0.0 };
            let straal = (rand - cx).abs().min(if onder { hf - cy } else { cy }).floor();
            let ry = if onder { cy + straal } else { cy - straal };
            let rx = if rechts { cx + straal } else { cx - straal };
            let mut uit = vec![Lijn(dun as f32, vec![Recht(rx, cy), Bocht { stuur: (cx, cy), naar: (cx, ry) }])];
            let (a, b) = if onder { (ry as i32, h) } else { (0, ry.ceil() as i32) };
            uit.push(Vlak(x0, a, x0 + dun, b, 1.0));
            let (a, b) = if rechts { (rx as i32, w) } else { (0, rx.ceil() as i32) };
            uit.push(Vlak(a, y0, b, y0 + dun, 1.0));
            uit.retain(|vorm| !matches!(vorm, Vlak(a, b, c, d, _) if a >= c || b >= d));
            return uit;
        }
        0x2571..=0x2573 => {
            let mut uit = Vec::new();
            if n != 0x2572 {
                uit.push(Lijn(dun as f32, vec![Recht(0.0, hf), Recht(wf, 0.0)]));
            }
            if n != 0x2571 {
                uit.push(Lijn(dun as f32, vec![Recht(0.0, 0.0), Recht(wf, hf)]));
            }
            return uit;
        }
        _ => {}
    }
    let armen = ARMEN[(n - 0x2500) as usize];
    let [l, r, b, o] = [armen / 1000, armen / 100 % 10, armen / 10 % 10, armen % 10].map(i32::from);
    let mut uit = Vec::new();
    for (van, tot, dwars, dik) in armen_langs(l, r, b, o, w, h, dun) {
        uit.push(Vlak(van, dwars, tot, dwars + dik, 1.0));
    }
    // De staande armen zijn dezelfde som, met breed en hoog omgewisseld.
    for (van, tot, dwars, dik) in armen_langs(b, o, l, r, h, w, dun) {
        uit.push(Vlak(dwars, van, dwars + dik, tot, 1.0));
    }
    uit
}

/// De strepen van de twee armen `voor` en `na` langs een as van `lang`, met `boven` en `onder` als de
/// armen die er dwars op staan: van, tot, de plek dwars op de as, en de dikte.
fn armen_langs(voor: i32, na: i32, boven: i32, onder: i32, lang: i32, breed: i32, dun: i32) -> Vec<(i32, i32, i32, i32)> {
    let dwars = boven.max(onder);
    // Het midden waar de armen elkaar raken; bij een dubbele lijn de twee strepen apart.
    let vak = match dwars {
        3 => dun * 3,
        dik => dun * dik,
    };
    let (v0, v3) = ((lang - vak) / 2, (lang - vak) / 2 + vak);
    let dubbel = dwars == 3;
    let mut uit = Vec::new();
    for (soort, begin, ander) in [(voor, true, na), (na, false, voor)] {
        // Waar de arm ophoudt: bij de eerste streep die hij tegenkomt, of bij de verste.
        let einde = |dichtbij: bool| match (begin, dubbel && dichtbij) {
            (true, true) => v0 + dun,
            (true, false) => v3,
            (false, true) => v3 - dun,
            (false, false) => v0,
        };
        let strepen = match soort {
            0 => continue,
            3 => {
                let y = (breed - dun * 3) / 2;
                vec![(einde(boven != 0), y, dun), (einde(onder != 0), y + dun * 2, dun)]
            }
            dik => {
                let dik = dun * dik;
                vec![(einde(boven != 0 && onder != 0 && ander == 0), (breed - dik) / 2, dik)]
            }
        };
        for (punt, y, dik) in strepen {
            uit.push(if begin { (0, punt, y, dik) } else { (punt, lang, y, dik) });
        }
    }
    uit
}

fn blokteken(n: u32, w: i32, h: i32) -> Vec<Vorm> {
    let deel = |lang: i32, achtsten: u32| (lang as f32 * achtsten as f32 / 8.0).round() as i32;
    let (mx, my) = (deel(w, 4), deel(h, 4));
    let vlak = |x0, y0, x1, y1| vec![Vlak(x0, y0, x1, y1, 1.0)];
    match n {
        0x2580 => vlak(0, 0, w, my),
        // Van onder een achtste tot vol.
        0x2581..=0x2588 => vlak(0, h - deel(h, n - 0x2580), w, h),
        // Van links zeven achtste tot een achtste.
        0x2589..=0x258f => vlak(0, 0, deel(w, 0x2590 - n), h),
        0x2590 => vlak(mx, 0, w, h),
        0x2591..=0x2593 => vec![Vlak(0, 0, w, h, (n - 0x2590) as f32 / 4.0)],
        0x2594 => vlak(0, 0, w, deel(h, 1)),
        0x2595 => vlak(w - deel(w, 1), 0, w, h),
        _ => {
            // De kwarten: linksboven 1, rechtsboven 2, linksonder 4, rechtsonder 8.
            const KWARTEN: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
            let welke = KWARTEN[(n - 0x2596) as usize];
            [(1, 0, 0, mx, my), (2, mx, 0, w, my), (4, 0, my, mx, h), (8, mx, my, w, h)]
                .into_iter()
                .filter(|(bit, ..)| welke & bit != 0)
                .map(|(_, x0, y0, x1, y1)| Vlak(x0, y0, x1, y1, 1.0))
                .collect()
        }
    }
}

fn braille(punten: u32, w: i32, h: i32) -> Vec<Vorm> {
    // De acht punten: links 1 2 3, rechts 4 5 6, en de onderste rij 7 8.
    const PLEK: [(i32, i32); 8] = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)];
    let maat = (w / 4).min(h / 8).max(1);
    (0..8)
        .filter(|bit| punten >> bit & 1 == 1)
        .map(|bit| {
            let (kolom, rij) = PLEK[bit as usize];
            let (x, y) = ((2 * kolom + 1) * w / 4 - maat / 2, (2 * rij + 1) * h / 8 - maat / 2);
            Vlak(x, y, x + maat, y + maat, 1.0)
        })
        .collect()
}

fn powerline(n: u32, w: i32, h: i32, dun: i32) -> Vec<Vorm> {
    let (w, h, dik) = (w as f32, h as f32, dun as f32);
    let kap = |rug: f32, top: f32| {
        vec![
            Recht(rug, 0.0),
            Bocht { stuur: (top, 0.0), naar: (top, h / 2.0) },
            Bocht { stuur: (top, h), naar: (rug, h) },
        ]
    };
    let schuin = |a: (f32, f32), b: (f32, f32)| Lijn(dik, vec![Recht(a.0, a.1), Recht(b.0, b.1)]);
    let hoek = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| Gevuld(vec![Recht(a.0, a.1), Recht(b.0, b.1), Recht(c.0, c.1)]);
    let (lb, rb, lo, ro) = ((0.0, 0.0), (w, 0.0), (0.0, h), (w, h));
    vec![match n {
        0xe0b0 => hoek(lb, (w, h / 2.0), lo),
        0xe0b1 => Lijn(dik, vec![Recht(0.0, 0.0), Recht(w - dik / 2.0, h / 2.0), Recht(0.0, h)]),
        0xe0b2 => hoek(rb, (0.0, h / 2.0), ro),
        0xe0b3 => Lijn(dik, vec![Recht(w, 0.0), Recht(dik / 2.0, h / 2.0), Recht(w, h)]),
        0xe0b4 => Gevuld(kap(0.0, w)),
        0xe0b5 => Lijn(dik, kap(0.0, w - dik / 2.0)),
        0xe0b6 => Gevuld(kap(w, 0.0)),
        0xe0b7 => Lijn(dik, kap(w, dik / 2.0)),
        0xe0b8 => hoek(lb, ro, lo),
        0xe0ba => hoek(rb, ro, lo),
        0xe0bc => hoek(lb, rb, lo),
        0xe0be => hoek(lb, rb, ro),
        0xe0b9 | 0xe0bf => schuin(lb, ro),
        _ => schuin(lo, rb),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: i32 = 15;
    const H: i32 = 38;

    /// Het teken als raster van pixels; alleen de vlakken.
    fn raster(c: char) -> Vec<Vec<bool>> {
        let mut uit = vec![vec![false; W as usize]; H as usize];
        for vorm in vormen(c, W, H, 2) {
            let Vlak(x0, y0, x1, y1, _) = vorm else { continue };
            assert!(0 <= x0 && x0 < x1 && x1 <= W && 0 <= y0 && y0 < y1 && y1 <= H, "{c}: {vorm:?}");
            for rij in &mut uit[y0 as usize..y1 as usize] {
                rij[x0 as usize..x1 as usize].fill(true);
            }
        }
        uit
    }

    /// Welke pixels een teken op zijn vier randen raakt: links, rechts, boven, onder.
    fn randen(c: char) -> [Vec<bool>; 4] {
        let r = raster(c);
        let kolom = |x: usize| r.iter().map(|rij| rij[x]).collect::<Vec<_>>();
        [kolom(0), kolom(W as usize - 1), r[0].clone(), r[H as usize - 1].clone()]
    }

    #[::core::prelude::v1::test]
    fn elke_arm_sluit_aan_op_een_rechte_lijn() {
        let dik = |n: u16| ["", "─", "━", "═"][n as usize];
        let hoog = |n: u16| ["", "│", "┃", "║"][n as usize];
        for (i, armen) in ARMEN.iter().enumerate().filter(|(_, armen)| **armen != 0) {
            let c = char::from_u32(0x2500 + i as u32).unwrap();
            let kanten = randen(c);
            let plek = [armen / 1000, armen / 100 % 10, armen / 10 % 10, armen % 10];
            for (kant, soort) in plek.into_iter().enumerate() {
                let lijn = if kant < 2 { dik(soort) } else { hoog(soort) };
                match lijn.chars().next() {
                    Some(lijn) => assert_eq!(kanten[kant], randen(lijn)[kant], "{c} kant {kant}"),
                    None => assert!(!kanten[kant].contains(&true), "{c} kant {kant} is leeg"),
                }
            }
        }
    }

    #[::core::prelude::v1::test]
    fn hoeken_zijn_heel() {
        // Alle pixels van een teken hangen aan elkaar, behalve bij dubbele lijnen.
        for c in "┌┐└┘├┤┬┴┼┏┓┗┛┣┫┳┻╋┍┒┕┚╼╽".chars() {
            let mut r = raster(c);
            let begin = r.iter().enumerate().find_map(|(y, rij)| Some((y, rij.iter().position(|p| *p)?))).unwrap();
            let mut open = vec![begin];
            while let Some((y, x)) = open.pop() {
                if y < H as usize && x < W as usize && std::mem::take(&mut r[y][x]) {
                    open.extend([(y + 1, x), (y, x + 1), (y.wrapping_sub(1), x), (y, x.wrapping_sub(1))]);
                }
            }
            assert!(!r.iter().flatten().any(|p| *p), "{c} valt uiteen");
        }
        // Een dubbele hoek: buiten en binnen sluiten, en het gat ertussen blijft open.
        let r = raster('╔');
        let (x, y) = ((W as usize - 6) / 2, (H as usize - 6) / 2);
        assert!(r[y][x] && r[y + 4][x + 4] && !r[y + 2][x + 2] && !r[y + 2][W as usize - 1] && !r[y + 5][x + 2]);
        let r = raster('╬');
        assert!(!r[y + 2][x + 2] && !r[y][x + 2] && !r[y + 2][x]);
    }

    #[::core::prelude::v1::test]
    fn blokken_vullen_de_cel() {
        let vol = |c| raster(c).iter().flatten().filter(|p| **p).count() as i32;
        assert_eq!(vol('█'), W * H);
        for (a, b) in [('▀', '▄'), ('▌', '▐'), ('▘', '▟'), ('▝', '▙'), ('▖', '▜'), ('▗', '▛'), ('▚', '▞')] {
            assert_eq!(vol(a) + vol(b), W * H, "{a}{b}");
            assert!(raster(a).iter().flatten().zip(raster(b).iter().flatten()).all(|(a, b)| a != b), "{a}{b}");
        }
        for (i, c) in "▁▂▃▄▅▆▇█".chars().enumerate() {
            assert_eq!(vol(c), W * (H as f32 * (i + 1) as f32 / 8.0).round() as i32, "{c}");
        }
        assert_eq!(vormen('▒', W, H, 2), vec![Vlak(0, 0, W, H, 0.5)]);
    }

    #[::core::prelude::v1::test]
    fn elk_eigen_teken_heeft_een_vorm() {
        for c in ('\u{2500}'..='\u{28ff}').chain('\u{e0b0}'..='\u{e0bf}').filter(|c| eigen(*c) && *c != '\u{2800}') {
            for (w, h, dun) in [(W, H, 2), (7, 19, 1), (8, 19, 1), (5, 12, 1), (37, 94, 4)] {
                let vormen = vormen(c, w, h, dun);
                assert!(!vormen.is_empty(), "{c}");
                for vorm in vormen {
                    if let Vlak(x0, y0, x1, y1, _) = vorm {
                        assert!(0 <= x0 && x0 < x1 && x1 <= w && 0 <= y0 && y0 < y1 && y1 <= h, "{c} {w}x{h}: {vorm:?}");
                    }
                }
            }
        }
        assert!(vormen('\u{2800}', W, H, 2).is_empty());
        assert_eq!(vormen('⣿', W, H, 2).len(), 8);
        assert!(!eigen('a') && !eigen('■'));
    }

    #[::core::prelude::v1::test]
    fn ronde_hoek_komt_uit_op_de_lijn() {
        let midden = ((W - 2) / 2) as f32 + 1.0;
        let Some(Lijn(_, punten)) = vormen('╭', W, H, 2).into_iter().next() else { panic!() };
        assert_eq!(punten[0], Recht(midden + (W as f32 - midden).floor(), 19.0));
        assert!(matches!(punten[1], Bocht { stuur, .. } if stuur == (midden, 19.0)));
        assert_eq!(randen('╭')[3], randen('│')[3]);
        assert_eq!(randen('╯')[2], randen('│')[2]);
    }
}
