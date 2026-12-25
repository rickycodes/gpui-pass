use accesskit::Live;
use gpui::{Div, Role, SharedString, Stateful, div, prelude::*};

// Live regions inherit down the tree. Keep them on the message itself, never
// on a form, a secret preview or a container with a ticking countdown.
pub(super) fn announcement(
    id: &'static str,
    label: impl Into<SharedString>,
    error: bool,
) -> Stateful<Div> {
    let (role, live) = if error {
        (Role::Alert, Live::Assertive)
    } else {
        (Role::Status, Live::Polite)
    };
    div()
        .id(id)
        .role(role)
        .aria_label(label)
        .a11y_synthetic_children(move |tree| tree.parent_node().set_live(live))
}

pub(super) fn status_text(
    id: &'static str,
    message: impl Into<SharedString>,
    error: bool,
) -> Stateful<Div> {
    let message = message.into();
    announcement(id, message.clone(), error).child(message)
}
