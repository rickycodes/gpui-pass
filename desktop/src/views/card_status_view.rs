use super::card_detection::{CardOperation, yubikey_product_image};
use super::*;

fn card_event_title(event: CardEvent) -> String {
    i18n::text(match event {
        CardEvent::PinentryOpened => "card-event-pinentry-opened",
        CardEvent::CardDetected => "card-event-detected",
        CardEvent::InsertionRequested => "card-event-insertion-requested",
        CardEvent::NoCardAvailable => "card-event-no-card-available",
        CardEvent::NoReaderAvailable => "card-event-no-reader-available",
        CardEvent::CardBusy => "card-event-card-busy",
        CardEvent::AgentBusy => "card-event-agent-busy",
    })
}

fn yubi_info_row(theme: &Theme, title: String, detail: impl Into<SharedString>) -> gpui::Div {
    let detail: SharedString = detail.into();
    div()
        .flex()
        .items_start()
        .gap(px(18.))
        .border_b_1()
        .border_color(rgb(theme.colors.border))
        .py(px(13.))
        .child(
            div()
                .w(px(140.))
                .flex_shrink_0()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .child(
            div()
                .max_w(px(560.))
                .text_size(px(12.))
                .line_height(px(19.))
                .text_color(rgb(theme.colors.muted))
                .child(detail),
        )
}

fn card_operation_label(operation: CardOperation) -> String {
    match operation {
        CardOperation::Reveal => i18n::text("reveal-entry"),
        CardOperation::Copy => i18n::text("copy-entry"),
        CardOperation::SaveEdited => i18n::text("save-edited-entry"),
        CardOperation::SaveGenerated => i18n::text("save-generated-entry"),
    }
}

impl PassApp {
    pub(super) fn verify_device(&mut self, cx: &mut Context<Self>) {
        if self.state.device_verification.running() {
            return;
        }
        self.clear_message();
        self.state.verification_state_seen = VerificationState::Idle;
        self.state.verification_notification_until = None;
        let card_activity_in_progress = self.state.reveal.is_some()
            || self.state.copy_pending.is_some()
            || self.state.saving.is_some()
            || self.state.card_probe_state.yubikey.check.is_some()
            || self.state.card_probe_state.gpg.check.is_some();
        if card_activity_in_progress {
            self.state.device_verification.busy();
        } else if let Some(usb) = self
            .state
            .yubikey_status
            .usb_reader
            .as_ref()
            .filter(|usb| usb.vendor_id == 0x1050)
        {
            self.state
                .device_verification
                .start(self.state.card_refresh.generation(), usb.product_id);
        } else {
            self.state.device_verification.unavailable();
        }
        cx.notify();
    }

    pub(super) fn leave_card_status(&mut self, cx: &mut Context<Self>) {
        self.state.device_verification.cancel();
        self.state.verification_state_seen = self.state.device_verification.state();
        self.state.verification_notification_until = None;
        self.state.navigation.go_to(Page::Entries);
        cx.notify();
    }

    pub(super) fn card_status_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let latest = self.state.card_status.history.front().copied();
        let is_yubikey = self
            .state
            .yubikey_status
            .usb_reader
            .as_ref()
            .is_some_and(|usb| usb.vendor_id == 0x1050)
            || self.state.yubikey_status.info.is_some()
            || self
                .state
                .card_status
                .details
                .as_ref()
                .and_then(|details| details.manufacturer.as_ref())
                .is_some_and(|manufacturer| manufacturer.eq_ignore_ascii_case("Yubico"));
        let mut page = div()
            .id("yubikey-status-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(self.state.theme.spacing.content_horizontal))
            .py(px(self.state.theme.spacing.content_vertical))
            .flex()
            .flex_col()
            .gap(px(26.))
            .bg(rgb(self.state.theme.colors.surface))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.page_title(i18n::text("smartcard-status")))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .when(is_yubikey, |actions| {
                                actions.child(
                                    self.state
                                        .theme
                                        .button(
                                            "verify-device",
                                            if self.state.device_verification.running() {
                                                i18n::text("verifying")
                                            } else {
                                                i18n::text("verify")
                                            },
                                            true,
                                        )
                                        .on_click(
                                            cx.listener(|app, _, _, cx| app.verify_device(cx)),
                                        ),
                                )
                            })
                            .when(self.state.device_verification.running(), |actions| {
                                actions.child(
                                    self.state
                                        .theme
                                        .button("cancel-verification", i18n::text("cancel"), false)
                                        .on_click(cx.listener(|app, _, _, cx| {
                                            app.state.device_verification.cancel();
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                self.state
                                    .theme
                                    .button("yubikey-back", i18n::text("back"), false)
                                    .on_click(
                                        cx.listener(|app, _, _, cx| app.leave_card_status(cx)),
                                    ),
                            ),
                    ),
            );

        if let Some(info) = &self.state.yubikey_status.info
            && let (Some(device_type), Some(image)) = (
                info.device_type.as_deref(),
                yubikey_product_image(info.device_type.as_deref()),
            )
        {
            let firmware = info
                .firmware_version
                .as_deref()
                .map(|version| {
                    let mut args = FluentArgs::new();
                    args.set("version", version);
                    i18n::text_with_args("smartcard-firmware-version", &args)
                })
                .unwrap_or_else(|| i18n::text("smartcard-connected-to-computer"));
            page = page.child(
                div()
                    .w_full()
                    .max_w(px(760.))
                    .p(px(20.))
                    .border_1()
                    .border_color(rgb(self.state.theme.colors.border))
                    .rounded(px(self.state.theme.radii.panel))
                    .bg(rgb(self.state.theme.colors.background))
                    .flex()
                    .items_center()
                    .gap(px(28.))
                    .child(
                        div()
                            .size(px(190.))
                            .rounded(px(self.state.theme.radii.panel))
                            .border_1()
                            .border_color(rgb(self.state.theme.colors.border))
                            .bg(rgb(0xf2f0eb))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(img(image).size(px(176.))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                self.state
                                    .theme
                                    .status_badge(i18n::text("device-connected")),
                            )
                            .child(
                                div()
                                    .text_size(px(24.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(self.state.theme.colors.ink))
                                    .child(device_type.to_owned()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(self.state.theme.colors.muted))
                                    .child(firmware),
                            ),
                    ),
            );
        }

        let mut rows = div().max_w(px(760.)).flex().flex_col().gap(px(1.));
        let mut has_details = false;
        if let Some(usb) = &self.state.yubikey_status.usb_reader {
            rows = rows
                .child(yubi_info_row(
                    &self.state.theme,
                    i18n::text("smartcard-usb-device"),
                    format!(
                        "{} · {:04x}:{:04x}",
                        usb.product, usb.vendor_id, usb.product_id
                    ),
                ))
                .child(yubi_info_row(
                    &self.state.theme,
                    i18n::text("smartcard-usb-location"),
                    usb.location.clone(),
                ));
            has_details = true;
        }
        if let Some(info) = &self.state.yubikey_status.info {
            for (value, key) in [
                (info.device_type.as_ref(), "smartcard-device"),
                (info.form_factor.as_ref(), "smartcard-form-factor"),
                (info.firmware_version.as_ref(), "smartcard-firmware"),
            ] {
                if let Some(value) = value {
                    rows = rows.child(yubi_info_row(
                        &self.state.theme,
                        i18n::text(key),
                        value.clone(),
                    ));
                    has_details = true;
                }
            }
        }
        if let Some(details) = &self.state.card_status.details {
            rows = rows.child(yubi_info_row(
                &self.state.theme,
                i18n::text("smartcard-application"),
                details.application.clone(),
            ));
            has_details = true;
            for (value, key) in [
                (details.reader.as_ref(), "smartcard-reader"),
                (details.version.as_ref(), "smartcard-card-version"),
                (details.manufacturer.as_ref(), "smartcard-manufacturer"),
            ] {
                if let Some(value) = value {
                    rows = rows.child(yubi_info_row(
                        &self.state.theme,
                        i18n::text(key),
                        value.clone(),
                    ));
                }
            }
            if !details.key_attributes.is_empty() {
                rows = rows.child(yubi_info_row(
                    &self.state.theme,
                    i18n::text("smartcard-key-algorithms"),
                    details.key_attributes.join(" · "),
                ));
            }
            if let Some(retries) = details.pin_retries {
                rows = rows.child(yubi_info_row(
                    &self.state.theme,
                    i18n::text("smartcard-pin-retries"),
                    format!("{} · {} · {}", retries[0], retries[1], retries[2]),
                ));
            }
            if let Some(count) = details.signature_count {
                rows = rows.child(yubi_info_row(
                    &self.state.theme,
                    i18n::text("smartcard-signature-count"),
                    count.to_string(),
                ));
            }
        }
        if has_details {
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(self.state.theme.label(i18n::text("card-details")))
                    .child(rows),
            );
        }
        if self.state.card_status.connection == CardConnection::Connected
            && self.state.card_status.details.is_none()
        {
            page = page.child(
                div()
                    .max_w(px(760.))
                    .text_size(px(12.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(
                        if self.state.card_probe_state.gpg.check.is_some()
                            || self.state.card_probe_state.gpg.detail_retry_at.is_some()
                            || self.state.card_probe_state.gpg.retry_at.is_some()
                        {
                            i18n::text("smartcard-loading-card-details")
                        } else {
                            i18n::text("smartcard-no-additional-details")
                        },
                    ),
            );
        }
        if let Some(record) = latest {
            page = page.child(
                div()
                    .max_w(px(760.))
                    .text_size(px(11.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child({
                        let mut args = FluentArgs::new();
                        args.set("event", card_event_title(record.observation.event));
                        args.set("operation", card_operation_label(record.operation));
                        i18n::text_with_args("smartcard-recent-activity", &args)
                    }),
            );
        }
        page.into_any_element()
    }
    pub(super) fn path_label(&self) -> String {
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
}
