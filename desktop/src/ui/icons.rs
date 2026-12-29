use gpui::{AssetSource, SharedString, Svg, prelude::*, px, svg};
use std::borrow::Cow;

// Lucide 0.468.0. Keep the asset paths static so GPUI can reuse rasterized icons.
pub(crate) struct Icons;

macro_rules! icons {
    ($($name:ident: $file:literal),+ $(,)?) => {
        $(pub(crate) const $name: &str = concat!($file, ".svg");)+

        impl AssetSource for Icons {
            fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
                Ok(match path {
                    $($name => Some(Cow::Borrowed(include_bytes!(concat!("../../../assets/lucide/", $file, ".svg")))),)+
                    _ => None,
                })
            }

            fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
                Ok([$($name),+].into_iter().filter(|name| name.starts_with(path)).map(Into::into).collect())
            }
        }
    };
}

icons! {
    SEARCH: "search",
    PLUS: "plus",
    REFRESH: "refresh-cw",
    COLLAPSED: "chevron-right",
    EXPANDED: "chevron-down",
    CHECK: "check",
    BACK: "arrow-left",
    FORWARD: "arrow-right",
    EXTERNAL: "arrow-up-right",
    UP: "arrow-up",
    DOWN: "arrow-down",
    MINIMIZE: "minus",
    CLOSE: "x",
}

pub(crate) fn icon(path: &'static str, color: u32) -> Svg {
    svg()
        .path(path)
        .size(px(16.))
        .flex_shrink_0()
        .text_color(gpui::rgb(color))
}
