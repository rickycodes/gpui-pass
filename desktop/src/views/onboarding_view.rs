use super::*;

impl PassApp {
    pub(super) fn onboarding_view(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some(onboarding) = self.state.onboarding.as_ref() else {
            return div().into_any_element();
        };
        let pending = onboarding.pending.is_some();
        let preview = onboarding.preview;
        let initialize_label = if pending {
            i18n::label("initializing")
        } else {
            i18n::label("initialize-store")
        };
        let recipient_hint = i18n::label("gpg-recipient-setup-hint");
        let choices_open = onboarding.recipient_picker_open;
        let choice_count = onboarding.recipient_choices.len();
        let picker_width = px(260.);
        let recipient_picker_label = if choices_open {
            i18n::label("gpg-recipient-hide-choices")
        } else {
            let mut args = FluentArgs::new();
            args.set("count", choice_count as i64);
            i18n::text_with_args("gpg-recipient-choices", &args).into()
        };
        let picker_entity = cx.entity().clone();
        let recipient_picker_button = self
            .state
            .theme
            .button("onboarding-recipient-picker", recipient_picker_label, false)
            .aria_expanded(choices_open)
            .w(picker_width)
            .on_click(cx.listener(|app, _, _, cx| {
                if let Some(onboarding) = app.state.onboarding.as_mut() {
                    onboarding.recipient_picker_open = !onboarding.recipient_picker_open;
                }
                cx.notify();
            }));
        let recipient_picker = div()
            .w_full()
            .relative()
            .flex()
            .items_center()
            .justify_start()
            .child(recipient_picker_button)
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        picker_entity.update(cx, |app, _| {
                            if let Some(onboarding) = app.state.onboarding.as_mut()
                                && onboarding.recipient_picker_bounds != Some(bounds)
                            {
                                onboarding.recipient_picker_bounds = Some(bounds);
                                if onboarding.recipient_picker_open {
                                    // This frame's menu already used the previous bounds.
                                    window.request_animation_frame();
                                }
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            );
        let menu = onboarding
            .recipient_picker_bounds
            .filter(|_| choices_open && choice_count > 0)
            .map(|bounds| {
                let trigger = Bounds::new(bounds.origin, size(picker_width, bounds.size.height));
                let scroll = window
                    .use_state(cx, |_, _| gpui::ScrollHandle::new())
                    .read(cx)
                    .clone();
                let mut recipient_choices = div()
                    .id("onboarding-recipient-choices")
                    .role(gpui::Role::Menu)
                    .aria_label(i18n::label("gpg-recipients"))
                    .w(bounds.size.width)
                    .occlude()
                    .on_mouse_down_out(cx.listener(
                        move |app, event: &gpui::MouseDownEvent, _, cx| {
                            // The button handles its own toggle on click, after mouse-down.
                            if !trigger.contains(&event.position)
                                && let Some(onboarding) = app.state.onboarding.as_mut()
                            {
                                onboarding.recipient_picker_open = false;
                                cx.notify();
                            }
                        },
                    ))
                    .max_h(px(240.))
                    .track_scroll(&scroll)
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .rounded(px(self.state.theme.radii.control))
                    .border_1()
                    .border_color(rgb(self.state.theme.colors.border))
                    .bg(rgb(self.state.theme.colors.surface));
                for (index, choice) in onboarding.recipient_choices.iter().enumerate() {
                    let label = SharedString::from(&choice.label);
                    let fingerprint = SharedString::from(&choice.fingerprint);
                    let hover_color = self.state.theme.colors.hover;
                    let surface_color = self.state.theme.colors.surface;
                    let border_color = self.state.theme.colors.border;
                    let muted_color = self.state.theme.colors.muted;
                    let row = div()
                        .id(("onboarding-recipient-choice", index))
                        .role(gpui::Role::MenuItem)
                        .aria_label(label.clone())
                        .aria_description(fingerprint.clone())
                        .aria_position_in_set(index)
                        .aria_size_of_set(choice_count)
                        .tab_index(0)
                        .focus_visible(|style| self.state.theme.list_focus(style))
                        .w_full()
                        .p(px(space::SM))
                        .bg(rgb(surface_color))
                        .cursor_pointer()
                        .hover(move |style| style.bg(rgb(hover_color)))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.select_onboarding_recipient(index, cx)
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(space::XXS))
                                .child(label)
                                .child(
                                    div()
                                        .font_family(self.state.theme.mono_font.clone())
                                        .text_size(self.state.theme.font_size(10.))
                                        .text_color(rgb(muted_color))
                                        .child(fingerprint),
                                ),
                        )
                        .when(index + 1 < choice_count, |row| {
                            row.border_b_1().border_color(rgb(border_color))
                        });
                    recipient_choices = recipient_choices.child(row);
                }
                gpui::anchored()
                    .attach(trigger, gpui::Anchor::BottomLeft)
                    .offset(gpui::point(px(0.), px(4.)))
                    .child(crate::scroll::damped_scroll(
                        recipient_choices,
                        scroll,
                        false,
                        window,
                        cx,
                    ))
            });
        let mode = i18n::label(if preview { "dry-run" } else { "local-only" });
        let panel = self
            .state
            .theme
            .form_panel()
            .pb_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        self.state
                            .theme
                            .panel_title(i18n::label("setup-store-title")),
                    )
                    .child(self.state.theme.status_badge(mode.clone())),
            )
            .child(
                div()
                    .text_size(self.state.theme.font_size(14.))
                    .line_height(px(22.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::label("onboarding-store-description")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(self.state.theme.label(i18n::label("store-location")))
                    .child(
                        self.state
                            .theme
                            .button(
                                "onboarding-choose-location",
                                i18n::label("choose-store-location"),
                                false,
                            )
                            .on_click(cx.listener(|app, _, window, cx| {
                                app.choose_store_location(window, cx)
                            })),
                    ),
            )
            .child(
                status_text(
                    "store-location",
                    onboarding.path.display().to_string(),
                    false,
                )
                .w_full()
                .p(px(self.state.theme.spacing.field_padding))
                .rounded(px(self.state.theme.radii.field))
                .border_1()
                .border_color(rgb(self.state.theme.colors.border))
                .bg(rgb(self.state.theme.colors.background))
                .font_family(self.state.theme.mono_font.clone())
                .text_size(self.state.theme.font_size(12.))
                .text_color(rgb(self.state.theme.colors.ink)),
            )
            .child(
                div()
                    .text_size(self.state.theme.font_size(12.))
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(i18n::label("store-location-help")),
            )
            .child(self.state.theme.label(i18n::label("gpg-recipients")))
            .child(self.custom_entry_name_field(window, cx))
            .when(choice_count > 0, |panel| panel.child(recipient_picker))
            .child(self.state.theme.help_text(recipient_hint))
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        self.state
                            .theme
                            .button(
                                "onboarding-open-store",
                                i18n::label("open-existing-store"),
                                false,
                            )
                            .on_click(cx.listener(|app, _, window, cx| app.open_store(window, cx))),
                    )
                    .child(
                        self.state
                            .theme
                            .button("onboarding-initialize", initialize_label, true)
                            .on_click(cx.listener(|app, _, _, cx| app.initialize_onboarding(cx))),
                    ),
            )
            .child(
                div()
                    .h(px(self.state.theme.spacing.panel_padding))
                    .flex_shrink_0(),
            );

        div()
            .id("onboarding-window")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(self.state.theme.colors.background))
            .child(self.titlebar("onboarding-titlebar", None, cx))
            .child(
                self.state
                    .theme
                    .form_scroll("onboarding-content-scroll")
                    .role(gpui::Role::Form)
                    .aria_label(i18n::label("setup-store-title"))
                    .aria_description(mode)
                    .child(panel),
            )
            .children(menu)
            .into_any_element()
    }
}
