use super::*;

impl PassApp {
    pub(super) fn form_window(
        &self,
        id: &'static str,
        form: gpui::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(self.titlebar("form-titlebar", None, cx))
            .child(form)
    }

    pub(super) fn titlebar(
        &self,
        id: &'static str,
        navigation: Option<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let logo = if self.can_focus_search() {
            self.state
                .theme
                .control("home-logo")
                .role(gpui::Role::Button)
                .aria_label(i18n::label("your-entries"))
                .hover(|style| style.bg(rgb(self.state.theme.colors.nav_hover)))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|app, _, window, cx| app.focus_search(window, cx)))
        } else {
            div().id("home-logo")
        };
        let right = div()
            .flex()
            .items_center()
            .gap(px(space::SM))
            .children(navigation)
            .child(self.window_control_button("minimize-window", false, cx))
            .child(self.window_control_button("close-window", true, cx));
        div()
            .id(id)
            .w_full()
            .h(px(self.state.theme.spacing.chrome_height))
            .flex_shrink_0()
            .px(px(space::SM))
            .flex()
            .items_center()
            .justify_between()
            .bg(rgb(self.state.theme.colors.nav_background))
            .on_mouse_down(gpui::MouseButton::Left, |event, window, cx| {
                if event.click_count == 2 {
                    window.toggle_fullscreen();
                } else {
                    window.start_window_move();
                }
                cx.stop_propagation();
            })
            .child(
                logo.rounded(px(self.state.theme.radii.control))
                    .flex()
                    .items_center()
                    .ml(px(space::LG))
                    .child(self.brand_logotype()),
            )
            .child(right)
            .into_any_element()
    }

    pub(super) fn navigation_links(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.state.theme;
        let create = !self.state.demo && self.state.store.is_some();
        let connected = self.state.card_status.connection == CardConnection::Connected;
        div()
            .flex()
            .items_center()
            .gap(px(space::SM))
            .when(create, |links| {
                links.child(
                    theme
                        .nav_link("open-create-entry", i18n::label("new-entry"), false)
                        .flex_row_reverse()
                        .gap(px(space::XS))
                        .child(icon(icons::PLUS, theme.colors.nav_foreground))
                        .track_focus(&self.state.keyboard[FocusTarget::Create])
                        .on_click(
                            cx.listener(|app, _, window, cx| app.open_create_entry(window, cx)),
                        ),
                )
            })
            .when(connected, |links| {
                links.child(
                    theme
                        .nav_link(
                            "open-yubikey-status",
                            i18n::label("card-status"),
                            self.state.navigation.page() == Page::CardDetails,
                        )
                        .track_focus(&self.state.keyboard[FocusTarget::Card])
                        .on_click(
                            cx.listener(|app, _, window, cx| app.show_card_status(window, cx)),
                        ),
                )
            })
            .child(
                theme
                    .nav_link("refresh", i18n::label("refresh"), false)
                    .flex_row_reverse()
                    .gap(px(space::XS))
                    .child(icon(icons::REFRESH, theme.colors.nav_foreground))
                    .on_click(cx.listener(|app, _, _, cx| app.refresh(cx))),
            )
            .when(self.can_lock(), |links| {
                links.child(
                    theme
                        .nav_link("lock", i18n::label("lock"), false)
                        .on_click(cx.listener(|app, _, _, cx| app.lock(cx))),
                )
            })
            .into_any_element()
    }

    fn window_control_button(
        &self,
        id: &'static str,
        close: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let colors = &self.state.theme.colors;
        let (border, hover) = if close {
            (colors.danger_border, colors.danger_surface_hover)
        } else {
            (colors.nav_border, colors.nav_hover)
        };
        let button = self
            .state
            .theme
            .control(id)
            .role(gpui::Role::Button)
            .aria_label(i18n::label(id))
            .size(px(theme::chrome::CONTROL))
            .rounded(px(self.state.theme.radii.control))
            .border_1()
            .border_color(gpui::transparent_black())
            .flex()
            .items_center()
            .justify_center()
            .hover(move |style| style.border_color(rgb(border)).bg(rgb(hover)))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                icon(
                    if close { icons::CLOSE } else { icons::MINIMIZE },
                    colors.nav_foreground,
                )
                .size(px(theme::chrome::ICON)),
            );
        if close {
            button
                .on_click(cx.listener(|_, _, _, cx| cx.quit()))
                .into_any_element()
        } else {
            button
                .on_click(cx.listener(|_, _, window, _| window.minimize_window()))
                .into_any_element()
        }
    }
}
