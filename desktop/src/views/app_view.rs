use super::*;

const RESIZE_EDGE_SIZE: f32 = 8.;
const RESIZE_CORNER_SIZE: f32 = 14.;

impl Render for PassApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render_sample = diagnostics::measure_render();
        let screen = self.active_screen();
        self.state.keyboard.sync_focus(
            screen,
            self.state.entry_edit.pending_exit.is_some(),
            &self.state.focus,
            &self.state.search_focus,
            window,
            cx,
        );
        let main_content = match screen {
            Screen::Locked => self.lock_view(cx),
            Screen::MoveEntry => self.move_entry_view(window, cx),
            Screen::QrCode => self.qr_code_view(cx),
            Screen::Confirmation => self.confirmation_view(cx),
            Screen::Onboarding => self.onboarding_view(window, cx),
            Screen::Composer => self.composer_view(window, cx),
            Screen::CardStatus => self.card_status_view(cx),
            Screen::Entries => div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.sidebar(window, cx))
                .child(self.details(window, cx))
                .into_any_element(),
        };
        Self::bind_actions(
            div().size_full().key_context("Pass"),
            screen == Screen::Locked,
            cx,
        )
        .when(
            self.state.lock.idle_timeout.is_some() && screen != Screen::Locked,
            |view| {
                view.capture_any_mouse_down(cx.listener(|app, _, _, cx| app.record_activity(cx)))
                    .on_mouse_move(cx.listener(|app, _, _, cx| app.record_activity(cx)))
                    .on_scroll(cx.listener(|app, _, _, cx| app.record_activity(cx)))
            },
        )
        .child(
            div()
                .id("pass-app")
                .role(gpui::Role::Application)
                .aria_label("gpui-pass")
                .size_full()
                .flex()
                .flex_col()
                .bg(rgb(self.state.theme.colors.background))
                .text_color(rgb(self.state.theme.colors.ink))
                .typography(&self.state.theme, Type::BODY)
                .when(screen == Screen::Entries, |view| {
                    view.key_context("Entries")
                })
                .when(screen == Screen::Locked, |view| view.key_context("Locked"))
                .track_focus(&self.state.focus)
                .child(self.titlebar(screen, cx))
                .child(main_content)
                .when(
                    !matches!(
                        screen,
                        Screen::Locked | Screen::MoveEntry | Screen::Confirmation
                    ),
                    |view| view.child(self.footer(window, cx)),
                ),
        )
        .when(!window.is_maximized() && !window.is_fullscreen(), |view| {
            // Keep the frame out of layout and behind the resize targets.
            view.child(
                div()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_color(self.state.theme.colors.divider()),
            )
        })
        .children(resize_handles())
    }
}

fn resize_handles() -> [gpui::Stateful<Div>; 8] {
    use ResizeEdge::*;

    let edge = px(RESIZE_EDGE_SIZE);
    let corner = px(RESIZE_CORNER_SIZE);
    let handle = |id: &'static str, direction: ResizeEdge| {
        let cursor = match direction {
            Top | Bottom => CursorStyle::ResizeUpDown,
            Left | Right => CursorStyle::ResizeLeftRight,
            TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
            TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
        };
        div().id(id).absolute().cursor(cursor).on_mouse_down(
            gpui::MouseButton::Left,
            move |_, window, cx| {
                window.start_window_resize(direction);
                cx.stop_propagation();
            },
        )
    };

    // Draw corners last so they win hit testing where they overlap the edges.
    [
        handle("resize-top", Top)
            .top_0()
            .left(edge)
            .right(edge)
            .h(edge),
        handle("resize-bottom", Bottom)
            .bottom_0()
            .left(edge)
            .right(edge)
            .h(edge),
        handle("resize-left", Left)
            .left_0()
            .top(edge)
            .bottom(edge)
            .w(edge),
        handle("resize-right", Right)
            .right_0()
            .top(edge)
            .bottom(edge)
            .w(edge),
        handle("resize-top-left", TopLeft)
            .top_0()
            .left_0()
            .size(corner),
        handle("resize-top-right", TopRight)
            .top_0()
            .right_0()
            .size(corner),
        handle("resize-bottom-left", BottomLeft)
            .bottom_0()
            .left_0()
            .size(corner),
        handle("resize-bottom-right", BottomRight)
            .bottom_0()
            .right_0()
            .size(corner),
    ]
}
