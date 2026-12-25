use gpui::{Pixels, Point, px};
use std::ops::Range;
use std::sync::Arc;

pub(crate) struct SingleLineLayout {
    origin: Point<Pixels>,
    line: Arc<gpui::LineLayout>,
}

impl SingleLineLayout {
    pub(crate) fn from_rendered(layout: &gpui::TextLayout) -> Option<Self> {
        let line = layout.line_layout_for_index(0)?;
        Some(Self {
            origin: layout.bounds().origin,
            line: Arc::clone(&line.unwrapped_layout),
        })
    }

    pub(crate) fn byte_at_x(&self, text: &str, x: Pixels) -> usize {
        // A placeholder has glyphs but no editable bytes. Input may also have
        // changed since the last paint, so never split a UTF-8 character.
        let byte = self
            .line
            .closest_index_for_x((x - self.origin.x).max(px(0.)));
        text.floor_char_boundary(byte)
    }

    pub(crate) fn x_for_byte(&self, byte: usize) -> Pixels {
        self.origin.x + self.line.x_for_index(byte)
    }
}

#[derive(Default)]
pub(super) struct TextInputState {
    pub(super) selection: Range<usize>,
    pub(super) anchor: Option<usize>,
    pub(super) cursor: usize,
    pub(super) marked: Option<Range<usize>>,
    pub(super) layout: Option<SingleLineLayout>,
}

impl TextInputState {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn select_all(&mut self, len: usize) {
        self.selection = 0..len;
        self.anchor = Some(0);
        self.cursor = len;
    }

    pub(super) fn set_cursor(&mut self, byte: usize) {
        self.selection = byte..byte;
        self.anchor = None;
        self.cursor = byte;
    }

    pub(super) fn move_to_end(&mut self, len: usize) {
        self.set_cursor(len);
        self.marked = None;
        self.layout = None;
    }
}
