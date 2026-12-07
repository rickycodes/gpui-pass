use super::*;
use std::time::Duration;

const QR_CODE_DISPLAY_DURATION: Duration = Duration::from_secs(60);

impl PassApp {
    pub(super) fn clear_qr(&mut self) {
        if self.state.qr_source == Some(QrSource::Entry) && self.state.reveal.is_some() {
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
        }
        self.state.qr_source = None;
        self.state.qr_image = None;
        self.state.qr_revision = None;
        self.state.qr_deadline = None;
        self.state.qr_remaining_seconds = None;
    }

    fn set_qr_source(
        &mut self,
        source: QrSource,
        image: Result<QrCodeImage, QrCodeError>,
        now: Instant,
    ) {
        self.state.qr_source = Some(source);
        self.state.qr_image = Some(image);
        self.state.qr_revision = None;
        self.state.qr_deadline = Some(now + QR_CODE_DISPLAY_DURATION);
        self.state.qr_remaining_seconds = Some(QR_CODE_DISPLAY_DURATION.as_secs());
    }

    pub(super) fn start_qr_timeout(&mut self) {
        if self.state.qr_source.is_some() {
            self.state.qr_deadline = Some(Instant::now() + QR_CODE_DISPLAY_DURATION);
            self.state.qr_remaining_seconds = Some(QR_CODE_DISPLAY_DURATION.as_secs());
        }
    }

    pub(super) fn show_entry_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.session.selected().is_none() {
            return;
        }
        let now = Instant::now();
        let image = self
            .state
            .session
            .revealed(now)
            .map(|secret| QrCodeImage::for_entry(secret.expose()));
        if let Some(image) = image {
            let revision = self.state.revealed_revision;
            self.state.session.hide();
            self.state.reveal = None;
            self.state.revealed_revision = None;
            self.set_qr_source(QrSource::Entry, image, now);
            self.state.qr_revision = revision;
            self.state.focus.focus(window);
            cx.notify();
            return;
        }

        self.state.qr_source = Some(QrSource::Entry);
        self.state.qr_image = None;
        self.state.qr_revision = None;
        self.state.qr_deadline = None;
        self.state.qr_remaining_seconds = None;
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
        self.set_qr_source(QrSource::Composer, image, Instant::now());
        self.state.focus.focus(window);
        cx.notify();
    }
}
