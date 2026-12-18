use super::*;

#[derive(Default)]
struct FolderTree {
    entries: Vec<usize>,
    children: BTreeMap<String, FolderTree>,
    first_entry: Option<usize>,
}

impl FolderTree {
    fn entry_count(&self) -> usize {
        self.entries.len()
            + self
                .children
                .values()
                .map(FolderTree::entry_count)
                .sum::<usize>()
    }
}

pub(super) fn matching_entry_indices(entries: &[Entry], terms: &[String]) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| entry.matches_terms(terms).then_some(index))
        .collect()
}

impl PassApp {
    pub(crate) fn filter(&mut self, cx: &mut Context<Self>) {
        self.state.sidebar_scroll.cancel();
        if self.state.saving.is_some() {
            return;
        }
        self.cancel_edit(cx);
        self.clear_qr();
        self.state.clear_delete_confirmation();
        self.state.session.hide();
        self.state.copy_pending = None;
        self.state.reveal = None;
        self.clear_message();
        self.state.search_terms = Entry::search_terms(&self.state.query);
        self.state.search_collapsed.clear();
        self.state.filtered = matching_entry_indices(&self.state.entries, &self.state.search_terms);
        self.state.sidebar_rows.clear();
        let first = self
            .state
            .filtered
            .first()
            .map(|index| self.state.entries[*index].clone());
        self.state.session.select(first);
        self.rebuild_sidebar_rows();
        self.state
            .list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
    }

    pub(crate) fn path_label(&self) -> String {
        if self.state.demo {
            return i18n::text("smartcard-fictional-entries-in-memory");
        }
        self.state.path.as_ref().map_or_else(
            || i18n::text("smartcard-no-store-selected"),
            |path| {
                path.to_string_lossy()
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect()
            },
        )
    }

    pub(crate) fn add_folder_paths(folder: &str, folders: &mut HashSet<String>) {
        let mut path = String::new();
        for part in folder.split('/').filter(|part| !part.is_empty()) {
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(part);
            folders.insert(path.clone());
        }
    }

    fn insert_entry(tree: &mut FolderTree, entry: &Entry, index: usize) {
        let mut node = tree;
        for part in entry.folder().split('/').filter(|part| !part.is_empty()) {
            node = node.children.entry(part.to_owned()).or_default();
            node.first_entry.get_or_insert(index);
        }
        node.entries.push(index);
    }

    fn flatten_sidebar_rows(
        tree: &FolderTree,
        prefix: &str,
        depth: usize,
        state: &AppState,
        rows: &mut Vec<SidebarRow>,
    ) {
        for index in &tree.entries {
            rows.push(SidebarRow::Entry {
                index: *index,
                depth,
            });
        }
        for (name, child) in &tree.children {
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            rows.push(SidebarRow::Folder {
                path: path.clone(),
                depth,
                count: child.entry_count(),
                first_entry: child.first_entry.expect("folder contains a matching entry"),
            });
            if state.folder_expanded(&path) {
                Self::flatten_sidebar_rows(child, &path, depth + 1, state, rows);
            }
        }
    }

    pub(super) fn rebuild_sidebar_rows(&mut self) {
        let mut tree = FolderTree::default();
        for index in &self.state.filtered {
            Self::insert_entry(&mut tree, &self.state.entries[*index], *index);
        }
        let previous = self
            .state
            .sidebar_rows
            .get(self.state.sidebar_cursor)
            .cloned();
        let mut rows = Vec::new();
        Self::flatten_sidebar_rows(&tree, "", 0, &self.state, &mut rows);
        self.state.sidebar_rows = rows;
        self.state.sidebar_cursor = previous
            .and_then(|row| {
                self.state
                    .sidebar_rows
                    .iter()
                    .position(|candidate| *candidate == row)
            })
            .or_else(|| {
                self.state.session.selected().and_then(|selected| {
                    self.state.sidebar_rows.iter().position(|row| {
                        matches!(
                            row,
                            SidebarRow::Entry { index, .. }
                                if self.state.entries[*index] == *selected
                        )
                    })
                })
            })
            .or_else(|| {
                self.state
                    .sidebar_rows
                    .iter()
                    .position(|row| matches!(row, SidebarRow::Entry { .. }))
            })
            .unwrap_or(0);
    }

    pub(crate) fn toggle_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        let folders = if self.state.search_terms.is_empty() {
            &mut self.state.expanded_folders
        } else {
            &mut self.state.search_collapsed
        };
        if !folders.remove(path) {
            folders.insert(path.to_owned());
        }
        self.rebuild_sidebar_rows();
        self.state.sidebar_cursor = self
            .state
            .sidebar_rows
            .iter()
            .position(
                |row| matches!(row, SidebarRow::Folder { path: row_path, .. } if row_path == path),
            )
            .unwrap_or(self.state.sidebar_cursor);
        cx.notify();
    }

    pub(crate) fn move_sidebar_horizontally(
        &mut self,
        delta: isize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.state.custom_entry_name_focus.is_focused(window)
            || self.state.composer_content_focus.is_focused(window)
            || !self.state.query.is_empty()
        {
            return false;
        }
        let Some(row) = self
            .state
            .sidebar_rows
            .get(self.state.sidebar_cursor)
            .cloned()
        else {
            return false;
        };
        let path = match row {
            SidebarRow::Folder { path, .. } => path,
            SidebarRow::Entry { index, .. } => self.state.entries[index].folder().to_owned(),
        };
        if path.is_empty() {
            return true;
        }
        if delta < 0 {
            self.state.expanded_folders.remove(&path);
        } else {
            self.state.expanded_folders.insert(path.clone());
        }
        self.rebuild_sidebar_rows();
        self.state.sidebar_cursor = self
            .state
            .sidebar_rows
            .iter()
            .position(|row| match row {
                SidebarRow::Folder { path: row_path, .. } => row_path == &path,
                SidebarRow::Entry { index, .. } => self.state.entries[*index].folder() == path,
            })
            .unwrap_or(self.state.sidebar_cursor);
        cx.notify();
        true
    }
}

impl AppState {
    pub(crate) fn folder_expanded(&self, path: &str) -> bool {
        if self.search_terms.is_empty() {
            self.expanded_folders.contains(path)
        } else {
            !self.search_collapsed.contains(path)
        }
    }
}
