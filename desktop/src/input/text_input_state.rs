use gpui::{Bounds, Pixels};
use std::ops::Range;

#[derive(Default)]
pub(super) struct TextInputState {
    pub(super) selection: Range<usize>,
    pub(super) anchor: Option<usize>,
    pub(super) cursor: usize,
    pub(super) marked: Option<Range<usize>>,
    pub(super) bounds: Option<Bounds<Pixels>>,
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
        self.bounds = None;
    }
}
