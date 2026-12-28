use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::EventListener,
    grid::{Dimensions, Row, Scroll},
    index::{Column, Line, Point},
    term::{Term, cell::Cell},
};

use super::{Gemeld, Grid, config, tekenen::Beeld};
use crate::opslag::slot;

type Raster = alacritty_terminal::Grid<Cell>;

pub const HOOG: usize = 2000;
const STIL: Duration = Duration::from_millis(40);
const HOOGSTENS: Duration = Duration::from_secs(1);
const KOP: usize = 24;

pub struct Omloop {
    oud: Raster,
    pub beeld: Beeld,
    pub maat: Grid,
    sinds: Instant,
}

impl Omloop {
    pub fn begin<T: EventListener>(term: &mut Term<T>, beeld: Beeld, maat: Grid) -> Self {
        let mut leeg = Raster::new(term.screen_lines(), term.columns(), config().scrolling_history);
        leeg.cursor = term.grid().cursor.clone();
        leeg.cursor.point = Point::default();
        let oud = std::mem::replace(term.grid_mut(), leeg);
        term.resize(Grid { cols: maat.cols, rows: HOOG });
        Self { oud, beeld, maat, sinds: Instant::now() }
    }

    fn eind<T: EventListener>(self, term: &mut Term<T>) {
        let raster = voeg_samen(self.oud, term.grid(), self.maat);
        term.resize(self.maat);
        *term.grid_mut() = raster;
    }
}

pub fn andere_hoogte<T: EventListener>(term: &mut Term<T>, rows: usize) {
    let maat = Grid { cols: term.columns(), rows };
    let raster = op_maat(term.grid(), maat);
    term.resize(maat);
    *term.grid_mut() = raster;
}

pub fn probeer_eind<T: EventListener>(term: &mut Term<T>, gemeld: &Mutex<Gemeld>) -> Option<Grid> {
    let mut gemeld = slot(gemeld);
    let sinds = gemeld.omloop.as_ref()?.sinds;
    let getekend = gemeld.uitvoer.is_some_and(|uitvoer| uitvoer > sinds && uitvoer.elapsed() >= STIL);
    if !getekend && sinds.elapsed() < HOOGSTENS {
        return None;
    }
    let omloop = gemeld.omloop.take()?;
    let maat = omloop.maat;
    omloop.eind(term);
    Some(maat)
}

struct Letters {
    tekst: Vec<char>,
    plek: Vec<Point>,
}

impl Letters {
    fn lees(raster: &Raster) -> Self {
        let mut letters = Self { tekst: Vec::new(), plek: Vec::new() };
        for line in raster.topmost_line().0..raster.screen_lines() as i32 {
            for col in 0..raster.columns() {
                let teken = raster[Line(line)][Column(col)].c;
                if teken.is_alphanumeric() {
                    letters.tekst.push(teken);
                    letters.plek.push(Point::new(Line(line), Column(col)));
                }
            }
        }
        letters
    }

    fn vanaf(&self, line: Line) -> usize {
        self.plek.partition_point(|plek| plek.line < line)
    }

    fn stuk(&self, van: usize) -> &[char] {
        &self.tekst[van..self.tekst.len().min(van + KOP)]
    }

    fn zoek(&self, stuk: &[char], verwacht: usize) -> Option<usize> {
        if stuk.is_empty() {
            return None;
        }
        let gelijk = self.tekst.windows(stuk.len()).enumerate().filter(|(_, hier)| *hier == stuk);
        gelijk.map(|(i, _)| i).min_by_key(|i| i.abs_diff(verwacht))
    }
}

fn bovenaan(raster: &Raster) -> Option<(Vec<char>, usize)> {
    (raster.display_offset() > 0).then(|| {
        let letters = Letters::lees(raster);
        let van = letters.vanaf(Line(-(raster.display_offset() as i32)));
        (letters.stuk(van).to_vec(), van)
    })
}

fn rijen(raster: &Raster, van: Line) -> (Vec<Row<Cell>>, usize) {
    let cursor = raster.cursor.point.line;
    let laatste = (0..raster.screen_lines() as i32).rev().find(|line| !raster[Line(*line)].is_clear()).unwrap_or(0);
    let rijen = (van.0..=laatste.max(cursor.0)).map(|line| raster[Line(line)].clone()).collect();
    (rijen, (cursor.0 - van.0).max(0) as usize)
}

fn op_maat(oud: &Raster, maat: Grid) -> Raster {
    let (rijen, cursor) = rijen(oud, oud.topmost_line());
    bouw(rijen, cursor, oud, bovenaan(oud), maat)
}

fn voeg_samen(mut oud: Raster, hoog: &Raster, maat: Grid) -> Raster {
    let nieuw = Letters::lees(hoog);
    let bovenaan = bovenaan(&oud);
    oud.scroll_display(Scroll::Bottom);
    let regels = oud.screen_lines();
    oud.resize(true, regels, maat.cols);
    let Some(eerste) = nieuw.plek.first().map(|plek| plek.line) else {
        let (rijen, cursor) = rijen(&oud, oud.topmost_line());
        return bouw(rijen, cursor, &oud, bovenaan, maat);
    };

    let letters = Letters::lees(&oud);
    let naad = letters.zoek(nieuw.stuk(0), letters.tekst.len().saturating_sub(nieuw.tekst.len()));
    let mut samen: Vec<_> = {
        let tot = naad.map_or(Line(0), |i| letters.plek[i].line);
        (oud.topmost_line().0..tot.0).map(|line| oud[Line(line)].clone()).collect()
    };
    if let Some(i) = naad.filter(|i| *i > 0 && letters.plek[i - 1].line == letters.plek[*i].line) {
        let mut rij = oud[letters.plek[i].line].clone();
        for col in letters.plek[i].column.0..maat.cols {
            rij[Column(col)] = Cell::default();
        }
        samen.push(rij);
    }

    let (erbij, cursor) = rijen(hoog, eerste);
    let cursor = samen.len() + cursor;
    samen.extend(erbij);
    bouw(samen, cursor, hoog, bovenaan, maat)
}

fn bouw(rijen: Vec<Row<Cell>>, cursor: usize, van: &Raster, bovenaan: Option<(Vec<char>, usize)>, maat: Grid) -> Raster {
    let mut raster = Raster::new(maat.rows, maat.cols, config().scrolling_history);
    let weg = rijen.len().saturating_sub(maat.rows);
    for (i, rij) in rijen.into_iter().enumerate() {
        if i >= maat.rows {
            raster.scroll_up(&(Line(0)..Line(maat.rows as i32)), 1);
        }
        raster[Line(i.min(maat.rows - 1) as i32)] = rij;
    }
    raster.cursor = van.cursor.clone();
    raster.cursor.point.line = Line(cursor.saturating_sub(weg) as i32);
    if let Some((stuk, van)) = bovenaan {
        let letters = Letters::lees(&raster);
        if let Some(i) = letters.zoek(&stuk, van) {
            raster.scroll_display(Scroll::Delta(-letters.plek[i].line.0));
        }
    }
    raster
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    use super::super::shell::Proxy;
    use super::*;

    const ROWS: usize = 12;

    fn schrijf(term: &mut Term<Proxy>, tekst: &str) {
        Processor::<StdSyncHandler>::new().advance(term, tekst.as_bytes());
    }

    fn gesprek(cols: usize, alineas: std::ops::Range<usize>) -> Vec<String> {
        let mut regels = Vec::new();
        for alinea in alineas {
            let mut regel = String::from(" ");
            for woord in (0..40).map(|i| format!("woord{}", alinea * 100 + i)) {
                if regel.len() + 1 + woord.len() > cols {
                    regels.push(std::mem::replace(&mut regel, String::from(" ")));
                }
                regel = format!("{regel} {woord}");
            }
            regels.extend([regel, String::new()]);
        }
        regels.extend(["─".repeat(cols), "❯".into(), "─".repeat(cols), "  model".into()]);
        regels
    }

    fn teken(term: &mut Term<Proxy>, regels: &[String]) {
        let van = regels.len().saturating_sub(term.screen_lines());
        schrijf(term, &format!("\x1b[H\x1b[J{}\x1b[2A\r", regels[van..].join("\r\n")));
    }

    fn alles(term: &Term<Proxy>) -> Vec<String> {
        let grid = term.grid();
        let rij = |line| (0..grid.columns()).map(|col| grid[Line(line)][Column(col)].c).collect::<String>().trim_end().to_string();
        (grid.topmost_line().0..grid.screen_lines() as i32).map(rij).collect()
    }

    fn begin(cols: usize, tekst: &str) -> Term<Proxy> {
        let mut term = Term::new(config(), &Grid { cols, rows: ROWS }, Proxy::new(flume::unbounded().0));
        schrijf(&mut term, &format!("{tekst}\x1b[2A\r"));
        term
    }

    fn wissel(term: &mut Term<Proxy>, cols: usize, rows: usize, hoog: &[String], na: &[String]) {
        let omloop = Omloop::begin(term, Beeld::default(), Grid { cols, rows });
        teken(term, hoog);
        omloop.eind(term);
        teken(term, na);
    }

    #[test]
    fn smal_en_weer_breed_geeft_dezelfde_tekst() {
        let breed = gesprek(80, 0..9);
        let smal = gesprek(38, 0..9);
        let mut term = begin(80, &breed.join("\r\n"));
        assert_eq!(alles(&term), breed);
        for _ in 0..3 {
            wissel(&mut term, 38, ROWS, &smal, &smal);
            assert_eq!(alles(&term), smal);
            wissel(&mut term, 80, ROWS + 7, &breed, &breed);
            assert_eq!(alles(&term), breed);
        }
    }

    #[test]
    fn lager_en_weer_hoger_houdt_elke_regel() {
        let breed = gesprek(80, 0..9);
        let mut term = begin(80, &breed.join("\r\n"));
        for rows in [5, 9, 30, 6, 70, ROWS] {
            andere_hoogte(&mut term, rows);
            assert_eq!((term.screen_lines(), term.grid().screen_lines()), (rows, rows));
            let regels: Vec<_> = alles(&term).into_iter().take(breed.len()).collect();
            assert_eq!(regels, breed, "{rows}");
        }
    }

    #[test]
    fn wat_claude_niet_opnieuw_tekent_blijft_staan() {
        let breed = gesprek(80, 0..9);
        let mut term = begin(80, &breed.join("\r\n"));
        let staart = gesprek(38, 6..9);
        wissel(&mut term, 38, ROWS, &staart, &staart);
        let letters = |regels: Vec<String>| regels.concat().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        assert_eq!(letters(alles(&term)), letters(breed));
    }

    #[test]
    fn zonder_antwoord_blijft_alles_staan() {
        let breed = gesprek(80, 0..9);
        let mut term = begin(80, &breed.join("\r\n"));
        Omloop::begin(&mut term, Beeld::default(), Grid { cols: 90, rows: ROWS }).eind(&mut term);
        assert_eq!(alles(&term), breed);
    }

    #[test]
    fn wie_omhoog_gescrold_is_blijft_bij_zijn_tekst() {
        let breed = gesprek(80, 0..9);
        let smal = gesprek(38, 0..9);
        let mut term = begin(80, &breed.join("\r\n"));
        let doel = breed.iter().position(|regel| regel.contains("woord400")).unwrap();
        term.grid_mut().scroll_display(Scroll::Delta((breed.len() - ROWS - doel) as i32));
        wissel(&mut term, 38, ROWS, &smal, &smal);
        let boven = smal.len() - ROWS - term.grid().display_offset();
        assert!(smal[boven].contains("woord400"), "{}", smal[boven]);
    }
}
