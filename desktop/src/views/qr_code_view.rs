use super::*;
use gpui::{PathBuilder, point};

const QR_CODE_SIZE: f32 = 320.;
const QR_QUIET_ZONE: usize = 4;

impl PassApp {
    pub(super) fn qr_code_view(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (name, display) = match &self.state.qr {
            QrState::Hidden => return div().into_any_element(),
            QrState::PreparingEntry => (self.state.session.selected().map(Entry::name), None),
            QrState::Entry(display, _) => (
                self.state.session.selected().map(Entry::name),
                Some(display),
            ),
            QrState::Composer(display) => {
                (Some(self.state.custom_entry_name.trim()), Some(display))
            }
        };
        let Some(name) = name else {
            return div().into_any_element();
        };
        let title = if name.is_empty() {
            i18n::label("qr-code-generated-password")
        } else {
            entry_title(name).into()
        };
        let warning = i18n::label("qr-code-warning");
        let mut countdown = None;
        let code_view = match display.map(|d| (&d.image, d.seconds)) {
            Some((Ok(code), seconds)) => {
                let mut args = FluentArgs::new();
                args.set("seconds", seconds as i64);
                countdown = Some(
                    div()
                        .id("qr-code-countdown")
                        .debug_selector(|| "qr-code-countdown".to_owned())
                        .w_full()
                        .text_size(self.state.theme.font_size(12.))
                        .text_color(rgb(self.state.theme.colors.muted))
                        .child(i18n::text_with_args("qr-code-countdown", &args)),
                );
                qr_code_canvas(code)
            }
            Some((Err(QrCodeError::PayloadTooLarge), _)) => {
                status_text("qr-code-too-large", i18n::label("qr-code-too-large"), true)
                    .debug_selector(|| "qr-code-too-large".to_owned())
                    .size(px(QR_CODE_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(space::XL))
                    .text_size(self.state.theme.font_size(13.))
                    .line_height(px(20.))
                    .text_color(rgb(self.state.theme.colors.danger))
                    .into_any_element()
            }
            None => announcement("qr-code-preparing", i18n::label("qr-code-preparing"), false)
                .debug_selector(|| "qr-code-preparing".to_owned())
                .size(px(QR_CODE_SIZE))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(space::MD))
                .text_size(self.state.theme.font_size(13.))
                .text_color(rgb(self.state.theme.colors.muted))
                .child(loading_spinner(self.state.theme.colors.accent))
                .child(i18n::label("qr-code-preparing"))
                .into_any_element(),
        };

        centered_screen("qr-code-screen")
            .role(gpui::Role::Dialog)
            .aria_label(title.clone())
            .aria_description(warning.clone())
            .child(
                self.state
                    .theme
                    .panel()
                    .id("qr-code-panel")
                    .debug_selector(|| "qr-code-panel".to_owned())
                    .w(px(408.))
                    .max_w(px(408.))
                    .p(px(space::XL))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::LG))
                    .child(self.state.theme.panel_title(title))
                    .child(self.state.theme.help_text(warning).w_full())
                    .children(countdown)
                    .child(code_view)
                    .child(
                        self.state
                            .theme
                            .button("close-qr-code", i18n::label("cancel"), false)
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
        .role(gpui::Role::Image)
        .aria_label(i18n::label("qr-code-image"))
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
