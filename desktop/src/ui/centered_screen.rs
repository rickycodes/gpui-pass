use gpui::{Div, Stateful, div, prelude::*};

pub(super) fn centered_screen(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex_1()
        .min_h_0()
        .flex()
        .items_center()
        .justify_center()
}
