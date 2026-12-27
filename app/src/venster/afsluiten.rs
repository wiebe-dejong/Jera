use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

use super::*;
use crate::documenten;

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
        self.tabs.iter().flat_map(|tab| &tab.sessies).filter(|s| {
            let wacht = matches!(s.status, Status::Bezig | Status::Antwoord | Status::Toestemming);
            s.laptop.is_none() && !self.wacht_op_claude(s) && (wacht || s.loopt)
        })
    }

    fn vraag_stoppen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let vraagt = self.niet_klaar().count() > 0;
        self.stoppen = vraagt;
        if vraagt {
            self.sluiten = None;
            window.activate_window();
            crate::naar_voren(cx);
        }
        cx.notify();
        vraagt
    }

    pub(super) fn stop_vraag(&self, th: &Thema, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let rijen: Vec<_> = self.niet_klaar().filter(|_| self.stoppen).map(|sessie| kolom::vraag_rij(sessie, true, cx)).collect();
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
        if std::mem::take(&mut self.stoppen) {
            if ja {
                cx.defer(|cx| {
                    if !documenten::houd_tegen(cx) {
                        stop_echt(cx);
                    }
                });
            }
        } else if let Some(root) = self.sluiten.clone() {
            if ja {
                self.sluit_tab(root, window, cx);
            } else {
                self.sluiten = None;
            }
        } else if let Some(sessie) = self.buiten.beantwoord().filter(|_| ja) {
            self.neem_over(sessie, true, window, cx);
        }
    }
}
