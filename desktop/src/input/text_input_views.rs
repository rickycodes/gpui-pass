use crate::{
    PassApp, Type, Typography, i18n, icon, icons, space, text_input_state::SingleLineLayout,
};
use gpui::{
    Bounds, Context, ElementInputHandler, HighlightStyle, StyledText, Window, canvas, div, fill,
    point, prelude::*, px, rgb, size,
};

#[derive(Clone, Copy)]
enum SingleLine {
    Search,
    EntryName,
}

impl PassApp {
    pub(crate) fn composer_content_field(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focused = self.state.composer_content_focus.is_focused(window);
        self.state
            .theme
            .input_field("entry-editor-field", focused)
            .when(!focused && self.state.saving.is_none(), |field| {
                let border = rgb(self.state.theme.colors.muted);
                field.hover(move |style| style.border_color(border))
            })
            .debug_selector(|| "entry-editor-field".to_owned())
            // The editor can hold a complete decrypted entry. Never expose its value.
            .role(gpui::Role::PasswordInput)
            .when(window.is_a11y_active(), |field| {
                field.aria_label(i18n::label("custom-entry-contents"))
            })
            .track_focus(&self.state.composer_content_focus)
            .items_start()
            .py(px(self.state.theme.spacing.field_padding))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|app, event: &gpui::MouseDownEvent, window, cx| {
                    app.begin_edit_mouse_selection(event.position, event.click_count, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|app, event: &gpui::MouseMoveEvent, _, cx| {
                if event.dragging() {
                    app.drag_edit_mouse_selection(event.position, cx);
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|app, _, _, _| app.end_edit_mouse_selection()),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|app, _, _, _| app.end_edit_mouse_selection()),
            )
            .child(
                self.state
                    .theme
                    .secret_text("entry-editor-scroll")
                    .w_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .when(!self.state.navigation.composer_open(), |editor| {
                        editor.h_full().overflow_y_scroll()
                    })
                    .text_color(rgb(self.state.theme.colors.ink))
                    .child(crate::entry_editor::EntryTextElement {
                        editor: cx.entity(),
                        content: |app| {
                            if app.state.navigation.composer_open() {
                                app.state.composer_content.as_str()
                            } else {
                                app.visible_entry(std::time::Instant::now())
                                    .unwrap_or_default()
                            }
                        },
                        focus: self.state.composer_content_focus.clone(),
                        selection: self.state.composer_input.selection.clone(),
                        cursor: self.state.composer_input.cursor,
                        selection_color: gpui::rgba(self.state.theme.colors.selection),
                        cursor_color: rgb(self.state.theme.colors.accent),
                        set_layout: |app, layout| app.state.composer_editor_layout = Some(layout),
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn custom_entry_name_field(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        self.single_line_field(SingleLine::EntryName, window, cx)
    }

    pub(crate) fn search_field(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.single_line_field(SingleLine::Search, window, cx)
    }

    fn single_line_field(
        &self,
        field: SingleLine,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let state = &self.state;
        let theme = &state.theme;
        let search = matches!(field, SingleLine::Search);
        let (id, label, placeholder, focus, value, selection) = match field {
            SingleLine::Search => (
                "search-field",
                "search-entries",
                "search-placeholder",
                &state.search_focus,
                &state.query,
                &state.selection,
            ),
            SingleLine::EntryName => {
                let (id, label, placeholder) = if state.onboarding.is_some() {
                    (
                        "onboarding-recipient-field",
                        "gpg-recipients",
                        "onboarding-recipient-placeholder",
                    )
                } else if state.move_dialog.is_some() {
                    (
                        "custom-entry-name-field",
                        "move-entry-destination-path",
                        "move-entry-path-placeholder",
                    )
                } else {
                    (
                        "custom-entry-name-field",
                        "entry-name",
                        "composer-entry-name-placeholder",
                    )
                };
                (
                    id,
                    label,
                    placeholder,
                    &state.custom_entry_name_focus,
                    &state.custom_entry_name,
                    &state.custom_entry_name_input.selection,
                )
            }
        };
        let entity = cx.entity();
        let focus = focus.clone();
        let focused = focus.is_focused(window);
        let start = selection.start.min(value.len());
        let end = selection.end.min(value.len());
        let empty = value.is_empty();
        let value = gpui::SharedString::from(value.as_str());
        let mut text = StyledText::new(if empty {
            i18n::label(placeholder)
        } else {
            value.clone()
        });
        if start < end {
            text = text.with_highlights([(
                start..end,
                HighlightStyle {
                    background_color: Some(gpui::rgba(theme.colors.selection).into()),
                    ..Default::default()
                },
            )]);
        }
        let layout = text.layout().clone();
        let caret = (focused && start == end).then_some(rgb(theme.colors.accent));
        theme
            .input_field(id, focused)
            .role(if search {
                gpui::Role::SearchInput
            } else {
                gpui::Role::TextInput
            })
            .when(window.is_a11y_active(), |field| {
                field.aria_label(i18n::label(label)).aria_value(value)
            })
            .debug_selector(move || id.to_owned())
            .track_focus(&focus)
            .h(px(44.))
            .items_center()
            .when(search, |field| field.bg(rgb(theme.colors.surface)))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(move |app, event: &gpui::MouseDownEvent, window, cx| {
                    let state = &mut app.state;
                    let (focus, value, layout) = match field {
                        SingleLine::Search => {
                            (&state.search_focus, &state.query, &state.search_layout)
                        }
                        SingleLine::EntryName => (
                            &state.custom_entry_name_focus,
                            &state.custom_entry_name,
                            &state.custom_entry_name_input.layout,
                        ),
                    };
                    focus.focus(window, cx);
                    if let Some(layout) = layout {
                        let byte = layout.byte_at_x(value, event.position.x);
                        match field {
                            SingleLine::Search => state.selection = byte..byte,
                            SingleLine::EntryName => state.custom_entry_name_input.set_cursor(byte),
                        }
                    }
                    cx.notify();
                }),
            )
            .when(search, |view| {
                view.gap(px(space::SM))
                    .child(icon(icons::SEARCH, theme.colors.muted))
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .typography(theme, Type::INPUT)
                    .when(empty, |view| {
                        if search {
                            view.text_color(
                                gpui::Hsla::from(rgb(theme.colors.placeholder)).opacity(0.7),
                            )
                        } else {
                            view.text_color(rgb(theme.colors.muted))
                        }
                    })
                    .flex_1()
                    .min_w_0()
                    .h(px(Type::INPUT.line_height))
                    .overflow_hidden()
                    .child(text)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                let line = SingleLineLayout::from_rendered(&layout);
                                if let Some(color) = caret {
                                    let height = px(16.);
                                    let x = line
                                        .as_ref()
                                        .map_or(bounds.left(), |line| line.x_for_byte(start));
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(x, bounds.center().y - height / 2.),
                                            size(px(1.), height),
                                        ),
                                        color,
                                    ));
                                }
                                entity.update(cx, |app, _| match field {
                                    SingleLine::Search => app.state.search_layout = line,
                                    SingleLine::EntryName => {
                                        app.state.custom_entry_name_input.layout = line
                                    }
                                });
                                if focus.is_focused(window) {
                                    window.handle_input(
                                        &focus,
                                        ElementInputHandler::new(bounds, entity.clone()),
                                        cx,
                                    );
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
            .into_any_element()
    }
}
