//! Tekent het raster van de terminal. Eerst leest `lees` onder het slot wat er te tekenen is, daarna
//! tekent `teken` zonder slot, zodat het programma intussen door kan.

use alacritty_terminal::{
    event::EventListener,
    grid::Dimensions,
    index::{Column, Point as CellPoint},
    term::{Term, cell::Flags, color::Colors},
    vte::ansi::{Color, CursorShape, NamedColor, Rgb},
};
use gpui_kit::*;

use super::tekens::{self, Punt, Vorm};
use crate::thema::{self, Thema};

/// Tekst met dezelfde opmaak, die in één keer getekend wordt.
struct Tekst {
    row: i32,
    col: usize,
    cells: usize,
    /// De eerste cel na een los teken, met de cellen van wat er bij hem getekend wordt.
    eind: usize,
    text: String,
    color: Rgba,
    bold: bool,
    italic: bool,
    /// Eén teken dat zijn plek zelf krijgt: twee cellen breed, of uit meer dan één code.
    los: bool,
    /// Rechts ervan is een lege cel, waar het teken in mag uitlopen.
    ruim: bool,
}

/// Een rij cellen met dezelfde grond, of met dezelfde lijn eronder of erdoor.
#[derive(Debug, PartialEq)]
struct Strook<T> {
    row: i32,
    col: usize,
    cells: usize,
    wat: T,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Streep {
    Enkel,
    Dubbel,
    Gekruld,
    Gestippeld,
    Gestreept,
    Door,
}

/// Wat er in beeld staat, los van de terminal.
pub struct Beeld {
    gronden: Vec<Strook<Rgba>>,
    eigen: Vec<(i32, usize, char, Rgba)>,
    teksten: Vec<Tekst>,
    strepen: Vec<Strook<(Streep, Rgba)>>,
    /// De vorm van de cursor, zijn plek en hoeveel cellen hij breed is. Leeg als hij niet in beeld staat.
    cursor: Option<(CursorShape, i32, usize, usize)>,
}

/// Voegt een cel toe aan de laatste strook als die ervoor ligt en hetzelfde is.
fn voeg_toe<T: PartialEq>(stroken: &mut Vec<Strook<T>>, row: i32, col: usize, cells: usize, wat: T) {
    match stroken.last_mut() {
        Some(last) if last.row == row && last.col + last.cells == col && last.wat == wat => last.cells += cells,
        _ => stroken.push(Strook { row, col, cells, wat }),
    }
}

/// Leest wat er in beeld staat. Onder `link` komt een lijn.
pub fn lees<T: EventListener>(term: &Term<T>, thema: &Thema, link: Option<(CellPoint, CellPoint)>) -> Beeld {
    let content = term.renderable_content();
    let offset = content.display_offset as i32;
    let mut beeld = Beeld { gronden: Vec::new(), eigen: Vec::new(), teksten: Vec::new(), strepen: Vec::new(), cursor: None };
    // Dezelfde lijnen op één rij kunnen door elkaar lopen; per soort zijn ze wel op volgorde.
    let (mut onder, mut door) = (Vec::new(), Vec::new());
    for indexed in content.display_iter {
        let cell = indexed.cell;
        let flags = cell.flags;
        if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }
        let row = indexed.point.line.0 + offset;
        let col = indexed.point.column.0;
        let wide = flags.contains(Flags::WIDE_CHAR);
        let cells = if wide { 2 } else { 1 };

        let mut fg = resolve(cell.fg, content.colors, thema);
        let mut bg = resolve(cell.bg, content.colors, thema);
        let inverse = flags.contains(Flags::INVERSE);
        if inverse {
            std::mem::swap(&mut fg, &mut bg);
        }
        if flags.contains(Flags::DIM) {
            fg.a = 0.6;
        }
        let selected = content.selection.is_some_and(|range| range.contains(indexed.point));
        if selected {
            bg = rgb(thema.line_strong);
        }
        if selected || inverse || cell.bg != Color::Named(NamedColor::Background) {
            voeg_toe(&mut beeld.gronden, row, col, cells, bg);
        }
        if flags.contains(Flags::HIDDEN) {
            continue;
        }

        let in_link = link.is_some_and(|(start, end)| start <= indexed.point && indexed.point <= end);
        if let Some(streep) = onderstreping(flags).or(in_link.then_some(Streep::Enkel)) {
            let kleur = cell.underline_color().map_or(fg, |kleur| resolve(kleur, content.colors, thema));
            voeg_toe(&mut onder, row, col, cells, (streep, kleur));
        }
        if flags.contains(Flags::STRIKEOUT) {
            voeg_toe(&mut door, row, col, cells, (Streep::Door, fg));
        }

        let erbij = cell.zerowidth().unwrap_or_default();
        if (cell.c == ' ' && erbij.is_empty()) || cell.c == '\t' {
            continue;
        }
        if tekens::eigen(cell.c) {
            beeld.eigen.push((row, col, cell.c, fg));
            continue;
        }
        // Een huidskleur, of wat na een verbinder komt, hoort bij de emoji ervoor en wordt er één beeld mee.
        if let Some(last) = beeld.teksten.last_mut().filter(|last| wide && last.los && last.row == row && last.eind == col) {
            if last.text.ends_with('\u{200d}') || matches!(cell.c, '\u{1f3fb}'..='\u{1f3ff}') {
                last.text.push(cell.c);
                last.text.extend(erbij);
                last.eind += cells;
                continue;
            }
        }
        let (bold, italic) = (flags.contains(Flags::BOLD), flags.contains(Flags::ITALIC));
        let los = wide || !erbij.is_empty();
        match beeld.teksten.last_mut() {
            Some(last)
                if !los
                    && !last.los
                    && last.row == row
                    && last.col + last.cells == col
                    && last.color == fg
                    && (last.bold, last.italic) == (bold, italic) =>
            {
                last.text.push(cell.c);
                last.cells += 1;
            }
            _ => {
                let mut text = String::from(cell.c);
                text.extend(erbij);
                let naast = col + cells;
                let ruim = !wide && naast < term.columns() && term.grid()[indexed.point.line][Column(naast)].c == ' ';
                beeld.teksten.push(Tekst { row, col, cells, eind: naast, text, color: fg, bold, italic, los, ruim });
            }
        }
    }
    beeld.strepen = onder;
    beeld.strepen.append(&mut door);

    let plek = content.cursor.point;
    let row = plek.line.0 + offset;
    if content.cursor.shape != CursorShape::Hidden && (0..term.screen_lines() as i32).contains(&row) {
        let wide = term.grid()[plek.line][plek.column].flags.contains(Flags::WIDE_CHAR);
        beeld.cursor = Some((content.cursor.shape, row, plek.column.0, if wide { 2 } else { 1 }));
    }
    beeld
}

fn onderstreping(flags: Flags) -> Option<Streep> {
    [
        (Flags::UNDERCURL, Streep::Gekruld),
        (Flags::DOUBLE_UNDERLINE, Streep::Dubbel),
        (Flags::DOTTED_UNDERLINE, Streep::Gestippeld),
        (Flags::DASHED_UNDERLINE, Streep::Gestreept),
        (Flags::UNDERLINE, Streep::Enkel),
    ]
    .into_iter()
    .find_map(|(vlag, streep)| flags.contains(vlag).then_some(streep))
}

/// De maat van een cel bij een lettergrootte, en waar de letter in de cel op staat.
#[derive(Clone, Copy)]
pub struct Letter {
    grootte: Pixels,
    pub cell_w: Pixels,
    pub cell_h: Pixels,
    grondlijn: Pixels,
}

/// De breedte van een cel volgt uit de letter, de hoogte uit de regelhoogte.
pub fn letter(grootte: f32, window: &Window) -> Letter {
    let grootte = px(grootte);
    let maat = window.text_system().shape_line("M".into(), grootte, &[text_run(1, rgb(0), false, false)], None);
    let cell_h = (grootte * thema::TERMINAL_REGEL).round();
    Letter { grootte, cell_w: maat.width, cell_h, grondlijn: (cell_h - maat.ascent - maat.descent) / 2.0 + maat.ascent }
}

fn text_run(len: usize, color: Rgba, bold: bool, italic: bool) -> TextRun {
    TextRun {
        len,
        font: Font {
            weight: if bold { FontWeight::BOLD } else { FontWeight::NORMAL },
            style: if italic { FontStyle::Italic } else { FontStyle::Normal },
            ..font(thema::LETTER)
        },
        color: color.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// Rekent cellen om naar het scherm. De randen liggen op hele pixels van het scherm.
struct Raster {
    origin: Point<Pixels>,
    letter: Letter,
    schaal: f32,
}

impl Raster {
    /// De linkerrand van kolom `col`, in pixels van het scherm.
    fn x(&self, col: usize) -> i32 {
        (f32::from(self.origin.x + self.letter.cell_w * col as f32) * self.schaal).round() as i32
    }

    fn y(&self, row: i32) -> i32 {
        (f32::from(self.origin.y + self.letter.cell_h * row as f32) * self.schaal).round() as i32
    }

    /// Een vlak in pixels van het scherm.
    fn vlak(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Bounds<Pixels> {
        let p = |n: i32| px(n as f32 / self.schaal);
        Bounds::from_corners(point(p(x0), p(y0)), point(p(x1), p(y1)))
    }

    fn cellen(&self, row: i32, col: usize, cells: usize) -> Bounds<Pixels> {
        self.vlak(self.x(col), self.y(row), self.x(col + cells), self.y(row + 1))
    }

    /// De dikte van een dunne lijn in pixels van het scherm.
    fn dun(&self) -> i32 {
        ((f32::from(self.letter.grootte) * self.schaal * 0.08).round() as i32).max(1)
    }
}

/// Tekst die een invoermethode nog aan het maken is, op de plek van de cursor.
pub struct InWording<'a>(pub &'a str);

/// Hoe de cursor eruitziet.
#[derive(Clone, Copy, PartialEq)]
pub enum Cursor {
    Weg,
    /// In de vorm die het programma vraagt.
    Vol,
    /// Zonder focus.
    Open,
}

/// Tekent `beeld` met de linkerbovenhoek op `origin`. Geeft de plek van de cursor.
#[allow(clippy::too_many_arguments)]
pub fn teken(
    beeld: Beeld,
    bounds: Bounds<Pixels>,
    origin: Point<Pixels>,
    letter: Letter,
    thema: &Thema,
    cursor: Cursor,
    in_wording: Option<InWording>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Bounds<Pixels>> {
    let raster = Raster { origin, letter, schaal: window.scale_factor() };
    for grond in &beeld.gronden {
        window.paint_quad(fill(raster.cellen(grond.row, grond.col, grond.cells), grond.wat));
    }
    for &(row, col, c, kleur) in &beeld.eigen {
        teken_eigen(&raster, row, col, c, kleur, window);
    }
    // Een lijn eronder ligt onder de letter, een lijn erdoor erop.
    for strook in beeld.strepen.iter().filter(|s| s.wat.0 != Streep::Door) {
        teken_streep(&raster, strook, window);
    }
    for tekst in beeld.teksten {
        let plek = point(origin.x + letter.cell_w * tekst.col as f32, origin.y + letter.cell_h * tekst.row as f32);
        let run = [text_run(tekst.text.len(), tekst.color, tekst.bold, tekst.italic)];
        let tekst_in = SharedString::from(tekst.text);
        if !tekst.los {
            // Elk teken krijgt precies één cel, ook als het uit een ander lettertype komt.
            let line = window.text_system().shape_line(tekst_in, letter.grootte, &run, Some(letter.cell_w));
            let _ = line.paint(plek, letter.cell_h, TextAlign::Left, None, window, cx);
            continue;
        }
        let vak = letter.cell_w * tekst.cells as f32;
        let ruimte = if tekst.ruim { vak + letter.cell_w } else { vak };
        let mut line = window.text_system().shape_line(tekst_in.clone(), letter.grootte, &run, None);
        if line.width > ruimte * 1.01 {
            // Een emoji is breder dan zijn cellen; kleiner past hij.
            let past = letter.grootte * (ruimte / line.width);
            line = window.text_system().shape_line(tekst_in, past, &run, None);
        }
        let midden = ((vak - line.width) / 2.0).max(px(0.0));
        let _ = line.paint(point(plek.x + midden, plek.y), letter.cell_h, TextAlign::Left, None, window, cx);
    }
    for strook in beeld.strepen.iter().filter(|s| s.wat.0 == Streep::Door) {
        teken_streep(&raster, strook, window);
    }

    let (vorm, row, col, cells) = beeld.cursor?;
    let vak = raster.cellen(row, col, cells);
    if let Some(InWording(tekst)) = in_wording {
        teken_in_wording(tekst, vak.origin, bounds, letter, thema, window, cx);
        return Some(vak);
    }
    let ink = rgb(thema.ink);
    let dik = px(raster.dun() as f32 / raster.schaal);
    match (cursor, vorm) {
        (Cursor::Weg, _) => {}
        (Cursor::Open, _) | (_, CursorShape::HollowBlock) => window.paint_quad(outline(vak, ink, BorderStyle::Solid).border_widths(dik)),
        (_, CursorShape::Beam) => window.paint_quad(fill(Bounds::new(vak.origin, size(dik, vak.size.height)), ink)),
        (_, CursorShape::Underline) => {
            let y = vak.bottom() - dik;
            window.paint_quad(fill(Bounds::new(point(vak.left(), y), size(vak.size.width, dik)), ink));
        }
        _ => window.paint_quad(fill(vak, Rgba { a: 0.5, ..ink })),
    }
    Some(vak)
}

/// De tekst die nog in wording is, met een lijn eronder. Past hij niet, dan schuift hij naar links.
fn teken_in_wording(
    tekst: &str,
    plek: Point<Pixels>,
    bounds: Bounds<Pixels>,
    letter: Letter,
    thema: &Thema,
    window: &mut Window,
    cx: &mut App,
) {
    let ink = rgb(thema.ink);
    let mut run = text_run(tekst.len(), ink, false, false);
    run.underline = Some(UnderlineStyle { thickness: px(thema::LIJN), color: Some(ink.into()), wavy: false });
    let line = window.text_system().shape_line(tekst.to_string().into(), letter.grootte, &[run], None);
    let x = plek.x.min(bounds.right() - line.width).max(bounds.left());
    window.paint_quad(fill(Bounds::new(point(x, plek.y), size(line.width, letter.cell_h)), rgb(thema.bg)));
    let _ = line.paint(point(x, plek.y), letter.cell_h, TextAlign::Left, None, window, cx);
}

fn teken_eigen(raster: &Raster, row: i32, col: usize, c: char, kleur: Rgba, window: &mut Window) {
    let (x0, y0) = (raster.x(col), raster.y(row));
    let (w, h) = (raster.x(col + 1) - x0, raster.y(row + 1) - y0);
    let plek = |x: f32, y: f32| point(px((x0 as f32 + x) / raster.schaal), px((y0 as f32 + y) / raster.schaal));
    for vorm in tekens::vormen(c, w, h, raster.dun()) {
        let (bouwer, punten) = match vorm {
            Vorm::Vlak(a, b, c, d, dekking) => {
                let kleur = Rgba { a: kleur.a * dekking, ..kleur };
                window.paint_quad(fill(raster.vlak(x0 + a, y0 + b, x0 + c, y0 + d), kleur));
                continue;
            }
            Vorm::Gevuld(punten) => (PathBuilder::fill(), punten),
            Vorm::Lijn(dik, punten) => (PathBuilder::stroke(px(dik / raster.schaal)), punten),
        };
        if let Some(pad) = pad(bouwer, &punten, plek) {
            // Een schuine lijn steekt met zijn hoeken buiten de cel; die horen er niet bij.
            let vak = raster.vlak(x0, y0, x0 + w, y0 + h);
            window.with_content_mask(Some(ContentMask { bounds: vak }), |window| window.paint_path(pad, kleur));
        }
    }
}

fn pad(mut bouwer: PathBuilder, punten: &[Punt], plek: impl Fn(f32, f32) -> Point<Pixels>) -> Option<Path<Pixels>> {
    // Zo ver staan de stuurpunten van een kwart ellips.
    const KWART: f32 = 0.5523;
    let mut vorige = None;
    for punt in punten {
        let (x, y) = match (*punt, vorige) {
            (Punt::Recht(x, y), None) => {
                bouwer.move_to(plek(x, y));
                (x, y)
            }
            (Punt::Recht(x, y), Some(_)) => {
                bouwer.line_to(plek(x, y));
                (x, y)
            }
            (Punt::Bocht { .. }, None) => return None,
            (Punt::Bocht { stuur, naar }, Some((vx, vy))) => {
                let naar_stuur = |x: f32, y: f32| plek(x + (stuur.0 - x) * KWART, y + (stuur.1 - y) * KWART);
                bouwer.cubic_bezier_to(plek(naar.0, naar.1), naar_stuur(vx, vy), naar_stuur(naar.0, naar.1));
                naar
            }
        };
        vorige = Some((x, y));
    }
    bouwer.build().ok()
}

fn teken_streep(raster: &Raster, strook: &Strook<(Streep, Rgba)>, window: &mut Window) {
    let (streep, kleur) = strook.wat;
    let (x0, x1) = (raster.x(strook.col), raster.x(strook.col + strook.cells));
    let (boven, onder) = (raster.y(strook.row), raster.y(strook.row + 1));
    let dun = raster.dun();
    let grond = boven + (f32::from(raster.letter.grondlijn) * raster.schaal).round() as i32;
    // Net onder de letters, en altijd binnen de regel.
    let y = (grond + dun).min(onder - dun * 3);
    let mut vlak = |x0: i32, y: i32, x1: i32| window.paint_quad(fill(raster.vlak(x0, y, x1, y + dun), kleur));
    match streep {
        Streep::Enkel => vlak(x0, y, x1),
        Streep::Dubbel => {
            vlak(x0, y, x1);
            vlak(x0, y + dun * 2, x1);
        }
        Streep::Gestippeld | Streep::Gestreept => {
            let lang = if streep == Streep::Gestreept { dun * 3 } else { dun };
            let mut x = x0;
            while x < x1 {
                vlak(x, y, (x + lang).min(x1));
                x += lang + dun;
            }
        }
        Streep::Gekruld => {
            let p = |n: i32| px(n as f32 / raster.schaal);
            let stijl = UnderlineStyle { thickness: p(dun), color: Some(kleur.into()), wavy: true };
            window.paint_underline(point(p(x0), p(y)), p(x1 - x0), &stijl);
        }
        Streep::Door => {
            // Door het midden van de kleine letters.
            let omhoog = f32::from(raster.letter.grootte) * raster.schaal * 0.275;
            vlak(x0, grond - omhoog.round() as i32 - dun / 2, x1);
        }
    }
}

fn resolve(color: Color, colors: &Colors, thema: &Thema) -> Rgba {
    to_rgba(match color {
        Color::Spec(rgb) => rgb,
        Color::Named(name) => colors[name].unwrap_or_else(|| default_rgb(name as usize, thema)),
        Color::Indexed(index) => {
            colors[index as usize].unwrap_or_else(|| default_rgb(index as usize, thema))
        }
    })
}

fn to_rgba(rgb: Rgb) -> Rgba {
    Rgba { r: rgb.r as f32 / 255.0, g: rgb.g as f32 / 255.0, b: rgb.b as f32 / 255.0, a: 1.0 }
}

/// De kleur bij een index als het programma die niet zelf heeft gezet.
/// 0-15 ANSI, 16-231 kleurkubus, 232-255 grijs, daarna de benoemde kleuren.
pub fn default_rgb(index: usize, thema: &Thema) -> Rgb {
    let hex = match index {
        0..=15 => thema.ansi[index],
        16..=231 => {
            let i = (index - 16) as u32;
            let level = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
            level(i / 36) << 16 | level(i / 6 % 6) << 8 | level(i % 6)
        }
        232..=255 => {
            let v = 8 + 10 * (index - 232) as u32;
            v << 16 | v << 8 | v
        }
        257 => thema.bg,
        259..=266 => thema.ansi[index - 259],
        _ => thema.ink,
    };
    Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

#[cfg(test)]
mod tests {
    use super::super::tests::term;
    use super::*;

    fn beeld(tekst: &str) -> Beeld {
        lees(&term(tekst, 20), &thema::DONKER, None)
    }

    #[::core::prelude::v1::test]
    fn samengestelde_tekens() {
        // e met een los accent, een emoji met een variant, en een gezin met verbinders.
        let b = beeld("ae\u{301}b ❤\u{fe0f} 👨\u{200d}👩");
        let teksten: Vec<_> = b.teksten.iter().map(|t| (t.col, t.cells, t.text.as_str(), t.los)).collect();
        assert_eq!(
            teksten,
            [(0, 1, "a", false), (1, 1, "e\u{301}", true), (2, 1, "b", false), (4, 1, "❤\u{fe0f}", true), (6, 2, "👨\u{200d}👩", true)]
        );
        assert!(b.teksten[3].ruim && !b.teksten[1].ruim);
    }

    #[::core::prelude::v1::test]
    fn eigen_tekens_gaan_niet_naar_de_letter() {
        let b = beeld("a─█b");
        assert_eq!(b.eigen.iter().map(|e| (e.1, e.2)).collect::<Vec<_>>(), [(1, '─'), (2, '█')]);
        assert_eq!(b.teksten.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[::core::prelude::v1::test]
    fn strepen_met_hun_soort_en_kleur() {
        let rood = to_rgba(Rgb { r: 255, g: 0, b: 0 });
        let ink = rgb(thema::DONKER.ink);
        let b = beeld("\x1b[4ma b\x1b[4:3;58;2;255;0;0mc\x1b[0;9md\x1b[4:2me\x1b[0;4:4mf\x1b[4:5mg");
        let strook = |col, cells, streep, kleur| Strook { row: 0, col, cells, wat: (streep, kleur) };
        // De spatie tussen a en b heeft ook een lijn.
        assert_eq!(
            b.strepen,
            [
                strook(0, 3, Streep::Enkel, ink),
                strook(3, 1, Streep::Gekruld, rood),
                strook(5, 1, Streep::Dubbel, ink),
                strook(6, 1, Streep::Gestippeld, ink),
                strook(7, 1, Streep::Gestreept, ink),
                strook(4, 2, Streep::Door, ink),
            ]
        );
    }

    #[::core::prelude::v1::test]
    fn verborgen_en_dim() {
        let b = beeld("\x1b[8mgeheim\x1b[0m \x1b[2mzacht");
        assert_eq!(b.teksten.len(), 1);
        assert_eq!((b.teksten[0].text.as_str(), b.teksten[0].color.a), ("zacht", 0.6));
    }

    #[::core::prelude::v1::test]
    fn cursor_volgt_het_programma() {
        assert_eq!(beeld("ab").cursor, Some((CursorShape::Block, 0, 2, 1)));
        assert_eq!(beeld("ab\x1b[6 q").cursor, Some((CursorShape::Beam, 0, 2, 1)));
        assert_eq!(beeld("ab\x1b[4 q").cursor, Some((CursorShape::Underline, 0, 2, 1)));
        assert_eq!(beeld("ab\x1b[?25l").cursor, None);
        assert_eq!(beeld("漢\r").cursor, Some((CursorShape::Block, 0, 0, 2)));
        // Teruggescrold valt de cursor onder het beeld.
        let mut t = term(&"x\r\n".repeat(20), 20);
        t.scroll_display(alacritty_terminal::grid::Scroll::Delta(3));
        assert_eq!(lees(&t, &thema::DONKER, None).cursor, None);
    }
}
