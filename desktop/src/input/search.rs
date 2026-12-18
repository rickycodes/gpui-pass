use super::*;
use gpui::{Context, Hsla, Pixels, Point, ShapedLine, TextRun, Window, font, px};
use std::ops::Range;

#[path = "search_layout.rs"]
mod search_layout;
#[path = "search_mouse.rs"]
mod search_mouse;
#[path = "search_navigation.rs"]
mod search_navigation;
#[path = "search_replacement.rs"]
mod search_replacement;

pub(super) use search_layout::{byte_at_utf16, input_byte_at_x, input_x_for_byte, utf16_at_byte};

impl PassApp {
    pub(crate) fn search_label(
        &self,
        label: &str,
        offset: usize,
        matches: &[Range<usize>],
    ) -> gpui::StyledText {
        let text = gpui::StyledText::new(label.to_owned());
        if matches.is_empty() {
            return text;
        }
        let style = gpui::HighlightStyle {
            color: Some(rgb(self.state.theme.colors.accent).into()),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        };
        text.with_highlights(matches.iter().filter_map(|range| {
            let start = range.start.max(offset);
            let end = range.end.min(offset + label.len());
            (start < end).then(|| (start - offset..end - offset, style))
        }))
    }
}
