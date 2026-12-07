use super::*;
use gpui::{PathBuilder, point};

const QR_CODE_SIZE: f32 = 320.;
const QR_QUIET_ZONE: usize = 4;

impl PassApp {
    pub(super) fn qr_code_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(source) = self.state.qr_source else {
            return div().into_any_element();
        };
        let title = match source {
            QrSource::Entry => self
                .state
                .session
                .selected()
                .map(|entry| entry_title(entry.name())),
            QrSource::Composer
                if self.state.composer_mode == ComposerMode::Memorable
                    && !self.state.composer_content.is_empty() =>
            {
                let name = self.state.custom_entry_name.trim();
                Some(if name.is_empty() {
                    i18n::text("qr-code-generated-password")
                } else {
                    entry_title(name)
                })
            }
            QrSource::Composer => None,
        };
        let Some(title) = title else {
            return div().into_any_element();
        };
        let code_view = match self.state.qr_image.as_ref() {
            Some(Ok(code)) => qr_code_canvas(code),
            Some(Err(QrCodeError::PayloadTooLarge)) => div()
                .id("qr-code-too-large")
                .debug_selector(|| "qr-code-too-large".to_owned())
                .size(px(QR_CODE_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(rgb(self.state.theme.colors.danger))
                .child(i18n::text("qr-code-too-large"))
                .into_any_element(),
            None => div()
                .id("qr-code-preparing")
                .debug_selector(|| "qr-code-preparing".to_owned())
                .size(px(QR_CODE_SIZE))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.))
                .text_size(px(13.))
                .text_color(rgb(self.state.theme.colors.muted))
                .child(loading_spinner(self.state.theme.colors.accent))
                .child(i18n::text("qr-code-preparing"))
                .into_any_element(),
        };
        let countdown_view = self
            .state
            .qr_remaining_seconds
            .filter(|_| {
                self.state
                    .qr_image
                    .as_ref()
                    .is_some_and(|image| image.is_ok())
            })
            .map(|seconds| {
                let mut args = FluentArgs::new();
                args.set("seconds", seconds.min(i64::MAX as u64) as i64);
                div()
                    .id("qr-code-countdown")
                    .debug_selector(|| "qr-code-countdown".to_owned())
                    .w_full()
                    .text_size(px(12.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::text_with_args("qr-code-countdown", &args))
                    .into_any_element()
            });

        div()
            .id("qr-code-modal")
            .debug_selector(|| "qr-code-modal".to_owned())
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom(px(self.state.theme.spacing.chrome_height))
            .cursor(gpui::CursorStyle::Arrow)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(self.state.theme.colors.background))
            .child(
                self.state
                    .theme
                    .panel()
                    .id("qr-code-panel")
                    .debug_selector(|| "qr-code-panel".to_owned())
                    .w(px(408.))
                    .max_w(px(408.))
                    .p(px(24.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(16.))
                    .child(self.state.theme.panel_title(title))
                    .child(
                        div()
                            .w_full()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(rgb(self.state.theme.colors.muted))
                            .child(i18n::text("qr-code-warning")),
                    )
                    .when(countdown_view.is_some(), |view| {
                        view.child(countdown_view.expect("QR countdown is available"))
                    })
                    .child(code_view)
                    .child(
                        self.state
                            .theme
                            .button("close-qr-code", i18n::text("cancel"), false)
                            .debug_selector(|| "close-qr-code".to_owned())
                            .on_click(cx.listener(|app, _, _, cx| app.hide(cx))),
                    ),
            )
            .into_any_element()
    }
}

fn entry_title(name: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("entry", name);
    i18n::text_with_args("qr-code-for-entry", &args)
}

fn qr_code_canvas(code: &QrCodeImage) -> gpui::AnyElement {
    let size = code.size;
    let modules = Arc::clone(&code.modules);
    div()
        .id("qr-code-image")
        .debug_selector(|| "qr-code-image".to_owned())
        .size(px(QR_CODE_SIZE))
        .bg(rgb(0x00ff_ffff))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let width = f32::from(bounds.size.width);
                    let height = f32::from(bounds.size.height);
                    let side = width.min(height);
                    let module_count = (size + QR_QUIET_ZONE * 2) as f32;
                    let module_size = side / module_count;
                    let origin_x = f32::from(bounds.origin.x)
                        + (width - side) / 2.0
                        + module_size * QR_QUIET_ZONE as f32;
                    let origin_y = f32::from(bounds.origin.y)
                        + (height - side) / 2.0
                        + module_size * QR_QUIET_ZONE as f32;
                    let mut path = PathBuilder::fill();
                    for y in 0..size {
                        for x in 0..size {
                            if modules[y * size + x] == 0 {
                                continue;
                            }
                            let left = origin_x + x as f32 * module_size;
                            let top = origin_y + y as f32 * module_size;
                            let right = left + module_size;
                            let bottom = top + module_size;
                            path.move_to(point(px(left), px(top)));
                            path.line_to(point(px(right), px(top)));
                            path.line_to(point(px(right), px(bottom)));
                            path.line_to(point(px(left), px(bottom)));
                            path.close();
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(0x000000));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
