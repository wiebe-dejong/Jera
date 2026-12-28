use std::sync::Arc;

use gpui_kit::*;

use crate::thema;

const MAX_TEKENS: usize = 2000;

pub fn lees(bytes: &[u8]) -> Vec<SharedString> {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(|regel| match regel.char_indices().nth(MAX_TEKENS) {
            Some((i, _)) => format!("{}…", &regel[..i]).into(),
            None => regel.replace('\t', "    ").into(),
        })
        .collect()
}

pub(super) fn toon(id: usize, regels: &Arc<Vec<SharedString>>, greep: &UniformListScrollHandle) -> AnyElement {
    let regels = regels.clone();
    uniform_list(("regels", id), regels.len(), move |bereik, _, _| {
        bereik.map(|i| div().id(i).role(Role::Paragraph).aria_label(regels[i].clone()).h(px(thema::TEKST * thema::TERMINAL_REGEL)).px(px(thema::PAD)).child(regels[i].clone())).collect()
    })
    .track_scroll(greep)
    .size_full()
    .py(px(8.0))
    .into_any_element()
}
