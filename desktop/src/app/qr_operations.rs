use super::*;

const QR_CODE_DISPLAY_DURATION: Duration = Duration::from_secs(60);

pub(super) struct QrDisplay {
    pub(super) image: Result<QrCodeImage, QrCodeError>,
    pub(super) deadline: Instant,
    pub(super) seconds: u64,
}

pub(super) enum QrState {
    Hidden,
    PreparingEntry,
    Entry(QrDisplay, Option<EntryRevision>),
    Composer(QrDisplay),
}

impl QrDisplay {
    fn new(image: Result<QrCodeImage, QrCodeError>) -> Self {
        Self {
            image,
            deadline: Instant::now() + QR_CODE_DISPLAY_DURATION,
            seconds: QR_CODE_DISPLAY_DURATION.as_secs(),
        }
    }
}

impl QrState {
    pub(super) fn is_open(&self) -> bool {
        !matches!(self, Self::Hidden)
    }

    pub(super) fn entry_revision(&self) -> Option<EntryRevision> {
        match self {
            Self::Entry(_, revision) => *revision,
            _ => None,
        }
    }

    pub(super) fn is_composer(&self) -> bool {
        matches!(self, Self::Composer(_))
    }

    /// Report only visible changes; pinentry time does not count against display time.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        let display = match self {
            Self::Entry(display, _) | Self::Composer(display) => display,
            Self::Hidden | Self::PreparingEntry => return false,
        };
        if now >= display.deadline {
            *self = Self::Hidden;
            return true;
        }
        let remaining = display.deadline - now;
        let next = remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0);
        if display.image.is_err() || display.seconds == next {
            return false;
        }
        display.seconds = next;
        true
    }
}

impl PassApp {
    pub(super) fn clear_qr(&mut self) {
        if matches!(self.state.qr, QrState::PreparingEntry) {
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
        }
        self.state.qr = QrState::Hidden;
    }

    pub(super) fn display_entry_qr(
        &mut self,
        image: Result<QrCodeImage, QrCodeError>,
        revision: Option<EntryRevision>,
    ) {
        self.state.session.hide();
        self.state.reveal = None;
        self.state.revealed_revision = None;
        self.state.qr = QrState::Entry(QrDisplay::new(image), revision);
    }

    pub(super) fn show_entry_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.session.selected().is_none() {
            return;
        }
        if let Some(secret) = self.state.session.revealed(Instant::now()) {
            let image = QrCodeImage::for_entry(secret.expose());
            self.display_entry_qr(image, self.state.revealed_revision);
            self.state.focus.focus(window);
            cx.notify();
            return;
        }

        self.state.qr = QrState::PreparingEntry;
        cx.notify();
        self.reveal(window, cx);
        if self.state.reveal.is_none() && !self.state.session.is_pending() {
            self.clear_qr();
            cx.notify();
        }
    }

    pub(super) fn show_composer_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.composer_mode != ComposerMode::Memorable
            || self.state.composer_content.is_empty()
        {
            return;
        }
        let image = QrCodeImage::for_generated(&self.state.composer_content);
        self.state.qr = QrState::Composer(QrDisplay::new(image));
        self.state.focus.focus(window);
        cx.notify();
    }
}
