use super::*;
use crate::card_detection::yubikey_product_image;

pub(super) const CARD_WIDTH: f32 = 760.;

fn info_row(theme: &Theme, key: &'static str, detail: &str) -> gpui::Stateful<Div> {
    let label = i18n::label(key);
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

impl PassApp {
    pub(super) fn device_summary(&self) -> Option<Div> {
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
                i18n::text_with_args("smartcard-firmware-version", &args).into()
            })
            .unwrap_or_else(|| i18n::label("smartcard-connected-to-computer"));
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
                        .child(theme.status_badge(i18n::label("device-connected")))
                        .child(
                            div()
                                .text_size(px(24.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme.colors.ink))
                                .child(SharedString::from(device_type)),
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

    pub(super) fn card_details(&self) -> Option<Div> {
        let theme = &self.state.theme;
        let mut rows = div().max_w(px(CARD_WIDTH)).flex().flex_col().gap(px(1.));
        let mut has_details = false;
        let mut add = |key, value: &str| {
            rows.extend([info_row(theme, key, value).into_any_element()]);
            has_details = true;
        };
        if let Some(usb) = &self.state.yubikey_status.usb_reader {
            let mut args = FluentArgs::new();
            args.set("product", usb.product.as_str());
            args.set(
                "id",
                format!("{:04x}:{:04x}", usb.vendor_id, usb.product_id),
            );
            add(
                "smartcard-usb-device",
                &i18n::text_with_args("smartcard-usb-device-value", &args),
            );
            add("smartcard-usb-location", &usb.location);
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
                add(key, value);
            }
        }
        if let Some(details) = card {
            if !details.key_attributes.is_empty() {
                add(
                    "smartcard-key-algorithms",
                    &details.key_attributes.join(" · "),
                );
            }
            if let Some([user, reset, admin]) = details.pin_retries {
                let mut args = FluentArgs::new();
                args.set("user", user);
                args.set("reset", reset);
                args.set("admin", admin);
                add(
                    "smartcard-pin-retries",
                    &i18n::text_with_args("smartcard-pin-retries-value", &args),
                );
            }
            if let Some(count) = details.signature_count {
                add("smartcard-signature-count", &count.to_string());
            }
        }
        has_details.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(theme.label(i18n::label("card-details")))
                .child(rows)
        })
    }
}
