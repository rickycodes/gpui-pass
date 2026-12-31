use super::*;

#[derive(Default)]
struct FolderTree<'a> {
    entries: Vec<usize>,
    children: BTreeMap<&'a str, FolderTree<'a>>,
    first_entry: Option<usize>,
    count: usize,
}

fn folder_paths(folder: &str) -> impl Iterator<Item = &str> {
    folder
        .match_indices('/')
        .map(|(end, _)| &folder[..end])
        .chain((!folder.is_empty()).then_some(folder))
}

impl PassApp {
    pub(crate) fn apply_search(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        let cursor = range.start + text.len();
        self.state.query.replace_range(range, text);
        self.state.selection = cursor..cursor;
        self.state.marked = None;
        self.filter(cx);
    }

    pub(crate) fn filter(&mut self, cx: &mut Context<Self>) {
        if self.state.saving.is_some() {
            return;
        }
        self.clear_edit();
        self.clear_qr();
        self.state.clear_delete_confirmation();
        self.state.copy_pending = None;
        self.state.reveal = None;
        self.clear_message();
        self.state.search_terms = Entry::search_terms(&self.state.query);
        self.state.search_collapsed.clear();
        self.state.update_filtered();
        let first = self
            .state
            .filtered
            .first()
            .map(|index| self.state.entries[*index].clone());
        self.state.session.select(first);
        self.reset_sidebar_rows();
        self.state
            .list_scroll
            .scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub(crate) fn path_label(&self) -> SharedString {
        if self.state.demo {
            return i18n::label("smartcard-fictional-entries-in-memory");
        }
        let Some(path) = &self.state.path else {
            return i18n::label("smartcard-no-store-selected");
        };
        let mut path = path.to_string_lossy();
        if path.contains(char::is_control) {
            path.to_mut().retain(|c| !c.is_control());
        }
        path.into()
    }

    pub(crate) fn add_folder_paths(folder: &str, folders: &mut HashSet<String>) {
        for path in folder_paths(folder) {
            if !folders.contains(path) {
                folders.insert(path.to_owned());
            }
        }
    }

    fn flatten_sidebar_rows(
        tree: &FolderTree<'_>,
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
        for (&path, child) in &tree.children {
            rows.push(SidebarRow::Folder {
                path: path.to_owned(),
                depth,
                count: child.count,
                first_entry: child.first_entry.expect("folder contains a matching entry"),
            });
            if state.folder_expanded(path) {
                Self::flatten_sidebar_rows(child, depth + 1, state, rows);
            }
        }
    }

    fn rebuild_sidebar_rows(&mut self) {
        let mut tree = FolderTree::default();
        for &index in &self.state.filtered {
            let mut node = &mut tree;
            for path in folder_paths(self.state.entries[index].folder()) {
                node = node.children.entry(path).or_default();
                node.first_entry.get_or_insert(index);
                node.count += 1;
            }
            node.entries.push(index);
        }
        let mut rows = std::mem::take(&mut self.state.sidebar_rows);
        rows.clear();
        Self::flatten_sidebar_rows(&tree, 0, &self.state, &mut rows);
        self.state.sidebar_rows = rows;
    }

    pub(super) fn reset_sidebar_rows(&mut self) {
        self.rebuild_sidebar_rows();
        let selected = self.state.session.selected();
        let mut first = None;
        for (position, row) in self.state.sidebar_rows.iter().enumerate() {
            if let SidebarRow::Entry { index, .. } = row {
                first.get_or_insert(position);
                if selected == Some(&self.state.entries[*index]) {
                    self.state.sidebar_cursor = position;
                    return;
                }
            }
        }
        self.state.sidebar_cursor = first.unwrap_or(0);
    }

    pub(crate) fn toggle_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        if let Some(position) = self.state.sidebar_rows.iter().position(
            |row| matches!(row, SidebarRow::Folder { path: folder, .. } if folder == path),
        ) {
            self.toggle_folder_at(position, cx);
        }
    }

    pub(crate) fn toggle_folder_at(&mut self, position: usize, cx: &mut Context<Self>) {
        let SidebarRow::Folder { path, .. } = &self.state.sidebar_rows[position] else {
            return;
        };
        if self.state.entry_edit.dirty {
            self.defer_edit_exit(
                EditExit::Folder {
                    path: path.clone(),
                    toggle: true,
                },
                cx,
            );
            return;
        }
        let folders = if self.state.search_terms.is_empty() {
            &mut self.state.expanded_folders
        } else {
            &mut self.state.search_collapsed
        };
        if !folders.remove(path) {
            folders.insert(path.clone());
        }
        // Only descendants change, so the folder keeps its row position.
        self.rebuild_sidebar_rows();
        self.state.sidebar_cursor = position;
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
        let cursor = self.state.sidebar_cursor;
        let rows = &self.state.sidebar_rows;
        let Some(row) = rows.get(cursor) else {
            return false;
        };
        let path = match row {
            SidebarRow::Folder { path, .. } => path.as_str(),
            SidebarRow::Entry { index, .. } => self.state.entries[*index].folder(),
        };
        if path.is_empty() {
            return true;
        }
        // The parent precedes its entries, so search backwards from the cursor.
        if let Some(position) = rows[..=cursor].iter().rposition(
            |row| matches!(row, SidebarRow::Folder { path: folder, .. } if folder == path),
        ) {
            if self.state.folder_expanded(path) != (delta >= 0) {
                self.toggle_folder_at(position, cx);
            } else if cursor != position {
                if self.state.entry_edit.dirty {
                    self.defer_edit_exit(
                        EditExit::Folder {
                            path: path.to_owned(),
                            toggle: false,
                        },
                        cx,
                    );
                } else {
                    self.state.sidebar_cursor = position;
                    cx.notify();
                }
            }
        }
        true
    }
}

impl AppState {
    // Writable stores start in Store::entries order. Replacing ciphertext
    // doesn't change the name-derived metadata already in the list.
    pub(crate) fn insert_entry(&mut self, entry: Entry) -> usize {
        match self.entries.binary_search_by(|item| item.cmp_name(&entry)) {
            Ok(index) => index,
            Err(index) => {
                self.entries.insert(index, entry);
                index
            }
        }
    }

    pub(super) fn update_filtered(&mut self) {
        self.filtered.clear();
        self.filtered.extend(
            self.entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| {
                    entry.matches_terms(&self.search_terms).then_some(index)
                }),
        );
    }

    pub(crate) fn folder_expanded(&self, path: &str) -> bool {
        if self.search_terms.is_empty() {
            self.expanded_folders.contains(path)
        } else {
            !self.search_collapsed.contains(path)
        }
    }
}
