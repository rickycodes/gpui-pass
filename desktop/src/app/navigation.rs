use super::{Entry, PathBuf, Range, Zeroizing};

// A rescan can reorder the sidebar while the warning is visible. Keep identities, not offsets.
pub(super) enum EditExit {
    Hide,
    Choose(Entry),
    Folder {
        path: String,
        toggle: bool,
    },
    Search {
        range: Range<usize>,
        text: Zeroizing<String>,
    },
    Create,
    Refresh,
    CardStatus,
    OpenStore,
    SwitchStore {
        path: PathBuf,
        preview: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Entries,
    CardDetails,
}

/// Keep the return page while the composer is open.
#[derive(Default)]
pub(crate) struct Navigation {
    page: Page,
    composer_open: bool,
}

impl Navigation {
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn go_to(&mut self, page: Page) {
        self.page = page;
    }

    pub fn composer_open(&self) -> bool {
        self.composer_open
    }

    pub fn open_composer(&mut self) {
        self.composer_open = true;
    }

    pub fn close_composer(&mut self) {
        self.composer_open = false;
    }

    pub fn card_unavailable(&mut self) {
        if self.page == Page::CardDetails {
            self.page = Page::Entries;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composer_returns_to_the_page_it_was_opened_from() {
        for page in [Page::Entries, Page::CardDetails] {
            let mut navigation = Navigation::default();
            navigation.go_to(page);
            navigation.open_composer();
            navigation.open_composer();
            assert!(navigation.composer_open());
            navigation.close_composer();
            assert!(!navigation.composer_open());
            assert_eq!(navigation.page(), page);
        }
    }

    #[test]
    fn removal_while_generating_returns_to_entries_on_close() {
        let mut navigation = Navigation::default();
        navigation.go_to(Page::CardDetails);
        navigation.open_composer();
        navigation.card_unavailable();
        assert!(navigation.composer_open());
        navigation.close_composer();
        assert_eq!(navigation.page(), Page::Entries);
    }

    #[test]
    fn removal_leaves_card_details_immediately() {
        let mut navigation = Navigation::default();
        navigation.go_to(Page::CardDetails);
        navigation.card_unavailable();
        assert_eq!(navigation.page(), Page::Entries);
    }
}
