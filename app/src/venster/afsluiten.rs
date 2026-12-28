use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

use super::*;
use crate::buiten::Buiten;
use crate::dialoog::Dialoog;
use crate::documenten;

#[derive(Debug, PartialEq)]
enum Vraag<'a> {
    Stoppen,
    Sluiten(&'a Path),
    Overnemen(&'a Buiten),
}

fn open_vraag<'a>(stoppen: bool, sluiten: Option<&'a Path>, overnemen: Option<&'a Buiten>) -> Option<Vraag<'a>> {
    if stoppen {
        return Some(Vraag::Stoppen);
    }
    sluiten.map(Vraag::Sluiten).or(overnemen.map(Vraag::Overnemen))
}

struct Hoofd(AnyWindowHandle, WeakEntity<Jera>);

impl Global for Hoofd {}

static MAG: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<AsyncApp>> = const { RefCell::new(None) };
}

pub(crate) fn stop(cx: &mut App) {
    cx.defer(|cx| {
        if !houd_tegen(cx) {
            stop_echt(cx);
        }
    });
}

pub(crate) fn stop_echt(cx: &mut App) {
    MAG.store(true, Ordering::Relaxed);
    cx.quit();
}

fn houd_tegen(cx: &mut App) -> bool {
    let Some(Hoofd(venster, jera)) = cx.try_global::<Hoofd>() else { return false };
    let (venster, jera) = (*venster, jera.clone());
    let vraagt = venster.update(cx, |_, window, cx| jera.update(cx, |jera, cx| jera.vraag_stoppen(window, cx)).unwrap_or(false));
    vraagt.unwrap_or(false) || documenten::houd_tegen(cx)
}

extern "C-unwind" fn mag_stoppen(_: *mut objc2::runtime::AnyObject, _: objc2::runtime::Sel, _: *mut objc2::runtime::AnyObject) -> usize {
    let app = APP.with(|app| app.borrow().clone());
    let vraagt = !MAG.load(Ordering::Relaxed) && app.is_some_and(|app| app.update(houd_tegen));
    usize::from(!vraagt)
}

fn luister_naar_macos(cx: &mut App) {
    APP.with(|app| *app.borrow_mut() = Some(cx.to_async()));
    let Some(klasse) = objc2::runtime::AnyClass::get(c"GPUIApplicationDelegate") else { return };
    unsafe {
        let imp: objc2::runtime::Imp = std::mem::transmute(
            mag_stoppen as extern "C-unwind" fn(*mut objc2::runtime::AnyObject, objc2::runtime::Sel, *mut objc2::runtime::AnyObject) -> usize,
        );
        objc2::ffi::class_addMethod(
            std::ptr::from_ref(klasse).cast_mut(),
            objc2::sel!(applicationShouldTerminate:),
            imp,
            c"Q@:@".as_ptr(),
        );
    }
}

impl Jera {
    pub(super) fn volg_afsluiten(window: &mut Window, cx: &mut Context<Self>) {
        cx.set_global(Hoofd(window.window_handle(), cx.weak_entity()));
        luister_naar_macos(cx);
        let jera = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let vraagt = !MAG.load(Ordering::Relaxed)
                && (jera.update(cx, |jera, cx| jera.vraag_stoppen(window, cx)).unwrap_or(false) || documenten::houd_tegen(cx));
            MAG.fetch_or(!vraagt, Ordering::Relaxed);
            !vraagt
        });
    }

    pub(super) fn niet_klaar(&self) -> impl Iterator<Item = &Sessie> {
        self.sessies().filter(|s| {
            let wacht = matches!(s.status, Status::Bezig | Status::Antwoord | Status::Toestemming);
            s.laptop.is_none() && !self.wacht_op_claude(s) && (wacht || s.loopt)
        })
    }

    fn vraag_stoppen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let vraagt = self.niet_klaar().count() > 0;
        self.bovenop.stoppen = vraagt;
        if vraagt {
            self.bovenop.sluiten = None;
            window.activate_window();
            crate::naar_voren(cx);
        }
        cx.notify();
        vraagt
    }

    fn open_vraag(&self) -> Option<Vraag<'_>> {
        open_vraag(self.bovenop.stoppen, self.bovenop.sluiten.as_deref(), self.buiten.vraag.as_ref())
    }

    pub(super) fn vraag(&self, th: &Thema, cx: &mut Context<Self>) -> Option<Dialoog> {
        match self.open_vraag()? {
            Vraag::Stoppen => self.stop_vraag(th, cx),
            Vraag::Sluiten(root) => self.sluit_vraag(root, th, cx),
            Vraag::Overnemen(sessie) => Some(self.neem_over_vraag(sessie, th, cx)),
        }
    }

    fn stop_vraag(&self, th: &Thema, cx: &mut Context<Self>) -> Option<Dialoog> {
        let rijen: Vec<_> = self.niet_klaar().map(|sessie| kolom::vraag_rij(sessie, true, cx)).collect();
        let kop = match (rijen.len(), crate::taal::engels()) {
            (0, _) => return None,
            (1, false) => "Jera stoppen? 1 sessie is niet klaar".to_string(),
            (n, false) => format!("Jera stoppen? {n} sessies zijn niet klaar"),
            (1, true) => "Quit Jera? 1 session is not done".to_string(),
            (n, true) => format!("Quit Jera? {n} sessions are not done"),
        };
        Some(self.vraag_vak(kop, rijen, t("Toch stoppen", "Quit anyway"), th, cx))
    }

    pub(super) fn antwoord(&mut self, ja: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        match self.open_vraag() {
            Some(Vraag::Stoppen) => {
                self.bovenop.stoppen = false;
                if ja {
                    cx.defer(|cx| {
                        if !documenten::houd_tegen(cx) {
                            stop_echt(cx);
                        }
                    });
                }
            }
            Some(Vraag::Sluiten(root)) => {
                let root = root.to_path_buf();
                if ja {
                    self.sluit_tab(root, window, cx);
                } else {
                    self.bovenop.sluiten = None;
                }
            }
            Some(Vraag::Overnemen(sessie)) => {
                let sessie = sessie.clone();
                self.buiten.vraag = None;
                if ja {
                    self.neem_over(sessie, true, window, cx);
                }
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{Buiten, Vraag, open_vraag};
    use crate::claude::Proces;

    #[test]
    fn een_vraag_tegelijk_en_stoppen_gaat_voor() {
        let root = Path::new("/project");
        let sessie = Buiten {
            pid: 1,
            proces: Proces { ouder: 0, start: (0, 0), terminal: true, naam: "claude".into() },
            root: PathBuf::new(),
            map: PathBuf::new(),
            titel: String::new(),
            stand: None,
            rust: false,
            over: true,
        };
        assert_eq!(open_vraag(true, Some(root), Some(&sessie)), Some(Vraag::Stoppen));
        assert_eq!(open_vraag(false, Some(root), Some(&sessie)), Some(Vraag::Sluiten(root)));
        assert_eq!(open_vraag(false, None, Some(&sessie)), Some(Vraag::Overnemen(&sessie)));
        assert_eq!(open_vraag(false, None, None), None);
    }
}
