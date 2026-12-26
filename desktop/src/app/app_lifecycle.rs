use super::*;

#[path = "app_navigation.rs"]
mod app_navigation;
#[path = "app_runtime.rs"]
mod app_runtime;
#[path = "app_sidebar.rs"]
mod app_sidebar;
#[path = "app_tick.rs"]
mod app_tick;
#[path = "store_changes.rs"]
mod store_changes;

impl PassApp {
    // Locking and switching leave the current store context. Refreshing the
    // same store keeps its search and navigation state.
    pub(crate) fn clear_store_context(&mut self) {
        self.state.store_picker = None;
        self.state.load = None;
        self.state.onboarding = None;
        self.state.saving = None;
        self.state.move_dialog = None;
        self.state.pending_confirmation = None;
        self.state.entry_edit = Default::default();
        self.state.device_verification.invalidate();
        self.state.verification_notification_until = None;
        self.state.navigation = Navigation::default();
        self.clear_create_entry();
        self.state.query.zeroize();
        self.state.selection = 0..0;
        self.state.marked = None;
        self.state.search_layout = None;
        self.state.search_terms.clear();
        self.state.search_collapsed.clear();
    }

    pub(crate) fn clear_loaded_entries(&mut self) {
        self.state.store_changes.reset();
        self.state.session.select(None);
        self.state.reveal = None;
        self.state.revealed_revision = None;
        self.state.copy_pending = None;
        self.state.last_operation_status = None;
        self.state.seconds = 0;
        self.clear_message();
        self.state.entries.clear();
        self.state.filtered.clear();
        self.state.sidebar_rows.clear();
        self.state.sidebar_cursor = 0;
        self.state.expanded_folders.clear();
    }
}
