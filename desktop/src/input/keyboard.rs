use super::*;

// GPUI retains implicit tab stops only while their elements are rendered.
// Keep explicit handles for controls that open a replacement screen.
macro_rules! focus_targets {
    ($($target:ident),+ $(,)?) => {
        pub(super) enum FocusTarget { $($target),+ }
        const TARGET_COUNT: usize = [$(FocusTarget::$target),+].len();
    };
}

focus_targets! {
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
    KeepEditing,
}

pub(super) struct Keyboard {
    handles: [FocusHandle; TARGET_COUNT],
    screen: Screen,
    confirming_discard: bool,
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
            confirming_discard: false,
            history: Vec::new(),
        }
    }

    pub fn remember(&mut self, window: &Window, cx: &App) {
        let Some(handle) = window.focused(cx) else {
            return;
        };
        // A failed request can leave us on the same screen.
        match self.history.last_mut() {
            Some((screen, previous)) if *screen == self.screen => *previous = handle,
            _ => self.history.push((self.screen, handle)),
        }
    }

    pub fn sync_focus(
        &mut self,
        screen: Screen,
        confirming_discard: bool,
        root: &FocusHandle,
        search: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let was_confirming = std::mem::replace(&mut self.confirming_discard, confirming_discard);
        if screen == self.screen {
            if screen == Screen::Entries && confirming_discard && !was_confirming {
                self[FocusTarget::KeepEditing].focus(window, cx);
            }
            return;
        }
        let previous = std::mem::replace(&mut self.screen, screen);
        if screen == Screen::Locked || screen == Screen::Onboarding {
            self.history.clear();
            root.focus(window, cx);
        } else if previous == Screen::Locked || previous == Screen::Onboarding {
            search.focus(window, cx);
        } else if let Some(index) = self.history.iter().rposition(|(page, _)| *page == screen) {
            // Ctrl+F and Home explicitly request search, even from nested screens.
            if !search.is_focused(window) {
                self.history[index].1.focus(window, cx);
            }
            self.history.truncate(index);
        }
    }
}
