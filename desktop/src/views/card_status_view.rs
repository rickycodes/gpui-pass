use super::card_detection::{CardOperation, yubikey_product_image};
use super::*;

const CARD_WIDTH: f32 = 760.;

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

fn info_row(theme: &Theme, key: &'static str, detail: String) -> gpui::Stateful<Div> {
    let label = SharedString::from(i18n::text(key));
    let detail = SharedString::from(detail);
    div()
        .id(key)
        .role(gpui::Role::Group)
        .aria_label(label.clone())
        .aria_description(detail.clone())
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
                .child(label),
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
            .aria_label(i18n::text("smartcard-status"))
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
                status_text("card-details-status", i18n::text(key), delayed)
                    .max_w(px(CARD_WIDTH))
                    .text_size(px(12.))
                    .text_color(rgb(color)),
            );
        }
        if let Some(record) = card.history.front() {
            let mut args = FluentArgs::new();
            args.set(
                "event",
                i18n::text(card_event_title(record.observation.event)),
            );
            args.set(
                "operation",
                i18n::text(card_operation_label(record.operation)),
            );
            page = page.child(
                status_text(
                    "card-activity",
                    i18n::text_with_args("smartcard-recent-activity", &args),
                    false,
                )
                .max_w(px(CARD_WIDTH))
                .text_size(px(11.))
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
                        .button("verify-device", i18n::text(label), true)
                        .on_click(cx.listener(|app, _, _, cx| app.verify_device(cx))),
                )
            })
            .when(running, |actions| {
                actions.child(
                    theme
                        .button("cancel-verification", i18n::text("cancel"), false)
                        .on_click(cx.listener(|app, _, _, cx| {
                            app.state.device_verification.cancel();
                            cx.notify();
                        })),
                )
            })
            .child(
                theme
                    .button("yubikey-back", i18n::text("back"), false)
                    .on_click(cx.listener(|app, _, _, cx| app.leave_card_status(cx))),
            );
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(theme.page_title(i18n::text("smartcard-status")))
            .child(actions)
    }

    fn device_summary(&self) -> Option<Div> {
        let theme = &self.state.theme;
        let info = self.state.yubikey_status.info.as_ref()?;
        let device_type = info.device_type.as_deref()?;
        let image = yubikey_product_image(device_type)?;
        let firmware = info
            .firmware_version
            .as_deref()
            .map(|version| {
                let mut args = FluentArgs::new();
                args.set("version", version);
                i18n::text_with_args("smartcard-firmware-version", &args)
            })
            .unwrap_or_else(|| i18n::text("smartcard-connected-to-computer"));
        Some(
            div()
                .w_full()
                .max_w(px(CARD_WIDTH))
                .p(px(20.))
                .border_1()
                .border_color(rgb(theme.colors.border))
                .rounded(px(theme.radii.panel))
                .bg(rgb(theme.colors.background))
                .flex()
                .items_center()
                .gap(px(28.))
                .child(
                    div()
                        .size(px(190.))
                        .rounded(px(theme.radii.panel))
                        .border_1()
                        .border_color(rgb(theme.colors.border))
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
                        .child(theme.status_badge(i18n::text("device-connected")))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme.colors.ink))
                                .child(device_type.to_owned()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme.colors.muted))
                                .child(firmware),
                        ),
                ),
        )
    }

    fn card_details(&self) -> Option<Div> {
        let theme = &self.state.theme;
        let mut rows = div().max_w(px(CARD_WIDTH)).flex().flex_col().gap(px(1.));
        let mut has_details = false;
        let mut add = |key, value| {
            rows.extend([info_row(theme, key, value).into_any_element()]);
            has_details = true;
        };
        if let Some(usb) = &self.state.yubikey_status.usb_reader {
            add(
                "smartcard-usb-device",
                format!(
                    "{} · {:04x}:{:04x}",
                    usb.product, usb.vendor_id, usb.product_id
                ),
            );
            add("smartcard-usb-location", usb.location.clone());
        }
        let info = self.state.yubikey_status.info.as_ref();
        let card = self.state.card_status.details.as_ref();
        for (key, value) in [
            (
                "smartcard-device",
                info.and_then(|i| i.device_type.as_ref()),
            ),
            (
                "smartcard-form-factor",
                info.and_then(|i| i.form_factor.as_ref()),
            ),
            (
                "smartcard-firmware",
                info.and_then(|i| i.firmware_version.as_ref()),
            ),
            ("smartcard-application", card.map(|c| &c.application)),
            ("smartcard-reader", card.and_then(|c| c.reader.as_ref())),
            (
                "smartcard-card-version",
                card.and_then(|c| c.version.as_ref()),
            ),
            (
                "smartcard-manufacturer",
                card.and_then(|c| c.manufacturer.as_ref()),
            ),
        ] {
            if let Some(value) = value {
                add(key, value.clone());
            }
        }
        if let Some(details) = card {
            if !details.key_attributes.is_empty() {
                add(
                    "smartcard-key-algorithms",
                    details.key_attributes.join(" · "),
                );
            }
            if let Some([user, reset, admin]) = details.pin_retries {
                add(
                    "smartcard-pin-retries",
                    format!("{user} · {reset} · {admin}"),
                );
            }
            if let Some(count) = details.signature_count {
                add("smartcard-signature-count", count.to_string());
            }
        }
        has_details.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(theme.label(i18n::text("card-details")))
                .child(rows)
        })
    }
}
