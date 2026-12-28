use super::card_details::CARD_WIDTH;
use super::card_detection::CardOperation;
use super::*;

fn card_event_title(event: CardEvent) -> &'static str {
    match event {
        CardEvent::PinentryOpened => "card-event-pinentry-opened",
        CardEvent::CardDetected => "card-event-detected",
        CardEvent::InsertionRequested => "card-event-insertion-requested",
        CardEvent::NoCardAvailable => "card-event-no-card-available",
        CardEvent::NoReaderAvailable => "card-event-no-reader-available",
        CardEvent::CardBusy => "card-event-card-busy",
        CardEvent::AgentBusy => "card-event-agent-busy",
    }
}

fn card_operation_label(operation: CardOperation) -> &'static str {
    match operation {
        CardOperation::Reveal => "reveal-entry",
        CardOperation::Copy => "copy-entry",
        CardOperation::SaveEdited => "save-edited-entry",
        CardOperation::SaveGenerated => "save-generated-entry",
    }
}

impl PassApp {
    pub(super) fn card_status_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let card = &self.state.card_status;
        let mut page = div()
            .id("yubikey-status-page")
            .role(gpui::Role::Region)
            .aria_label(i18n::label("smartcard-status"))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(theme.spacing.content_horizontal))
            .py(px(theme.spacing.content_vertical))
            .flex()
            .flex_col()
            .gap(px(26.))
            .bg(rgb(theme.colors.surface))
            .child(self.card_header(cx))
            .children(self.device_summary())
            .children(self.card_details());
        if card.connection == CardConnection::Connected && card.details.is_none() {
            let probe = &self.state.card_probe_state.gpg;
            let loading = probe.check.is_some()
                || probe.detail_retry_at.is_some()
                || probe.retry_at.is_some();
            let delayed = self.state.yubikey_usb_watcher.present == Some(true)
                && self.state.card_refresh.details_delayed();
            let (key, color) = if delayed {
                ("smartcard-gnupg-delayed", theme.colors.danger)
            } else if loading {
                ("smartcard-loading-card-details", theme.colors.muted)
            } else {
                ("smartcard-no-additional-details", theme.colors.muted)
            };
            page = page.child(
                status_text("card-details-status", i18n::label(key), delayed)
                    .max_w(px(CARD_WIDTH))
                    .text_size(theme.font_size(12.))
                    .text_color(rgb(color)),
            );
        }
        if let Some(record) = card.history.front() {
            let mut args = FluentArgs::new();
            let event = i18n::label(card_event_title(record.observation.event));
            let operation = i18n::label(card_operation_label(record.operation));
            args.set("event", event.as_str());
            args.set("operation", operation.as_str());
            page = page.child(
                status_text(
                    "card-activity",
                    i18n::text_with_args("smartcard-recent-activity", &args),
                    false,
                )
                .max_w(px(CARD_WIDTH))
                .text_size(theme.font_size(11.))
                .text_color(rgb(theme.colors.muted)),
            );
        }
        page.into_any_element()
    }

    fn card_header(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.state.theme;
        let key = &self.state.yubikey_status;
        let is_yubikey = key.usb_product_id().is_some()
            || key.info.is_some()
            || self
                .state
                .card_status
                .details
                .as_ref()
                .and_then(|details| details.manufacturer.as_deref())
                .is_some_and(|name| name.eq_ignore_ascii_case("Yubico"));
        let running = self.state.device_verification.running();
        let actions = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .when(is_yubikey, |actions| {
                let label = if running { "verifying" } else { "verify" };
                actions.child(
                    theme
                        .button("verify-device", i18n::label(label), true)
                        .on_click(cx.listener(|app, _, _, cx| app.verify_device(cx))),
                )
            })
            .when(running, |actions| {
                actions.child(
                    theme
                        .button("cancel-verification", i18n::label("cancel"), false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.state.device_verification.cancel();
                            cx.notify();
                        })),
                )
            })
            .child(
                theme
                    .button("yubikey-back", i18n::label("back"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.leave_card_status(cx))),
            );
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(theme.page_title(i18n::label("smartcard-status")))
            .child(actions)
    }
}
