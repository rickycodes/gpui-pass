use super::*;

// GPUI retains implicit tab stops only while their elements are rendered.
// Keep explicit handles for controls that open a replacement screen.
pub(super) enum FocusTarget {
    Sidebar,
    Folders,
    Strength,
    Create,
    EmptyCreate,
    Card,
    Delete,
    MoveEntry,
    Duplicate,
    EntryQr,
    GeneratedQr,
    Save,
    Edit,
}

pub(super) struct Keyboard {
    handles: [FocusHandle; FocusTarget::Edit as usize + 1],
    screen: Screen,
    editing: bool,
    history: Vec<(Screen, FocusHandle)>,
}

impl std::ops::Index<FocusTarget> for Keyboard {
    type Output = FocusHandle;

    fn index(&self, target: FocusTarget) -> &FocusHandle {
        &self.handles[target as usize]
    }
}

impl Keyboard {
    pub fn new(cx: &App) -> Self {
        Self {
            handles: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            screen: Screen::Entries,
            editing: false,
            history: Vec::new(),
        }
    }

    pub fn remember(&mut self, window: &Window, cx: &App) {
        if let Some(handle) = window.focused(cx) {
            // A failed request can leave us on the same screen.
            if self
                .history
                .last()
                .is_some_and(|(page, _)| *page == self.screen)
            {
                self.history.pop();
            }
            self.history.push((self.screen, handle));
        }
    }
    pub fn sync_focus(
        &mut self,
        screen: Screen,
        editing: bool,
        root: &FocusHandle,
        search: &FocusHandle,
        window: &mut Window,
    ) {
        let was_editing = std::mem::replace(&mut self.editing, editing);
        if screen == self.screen {
            if screen == Screen::Entries && was_editing && !self.editing {
                self[FocusTarget::Edit].focus(window);
            }
            return;
        }
        let previous = std::mem::replace(&mut self.screen, screen);
        if screen == Screen::Locked || screen == Screen::Onboarding {
            self.history.clear();
            root.focus(window);
        } else if previous == Screen::Locked || previous == Screen::Onboarding {
            search.focus(window);
        } else if let Some(index) = self.history.iter().rposition(|(page, _)| *page == screen) {
            // Ctrl+F and Home explicitly request search, even from nested screens.
            if !search.is_focused(window) {
                self.history[index].1.focus(window);
            }
            self.history.truncate(index);
        }
    }
}
