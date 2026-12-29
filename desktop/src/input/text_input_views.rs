use crate::{PassApp, i18n, space, text_input_state::SingleLineLayout};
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
        div()
            .id("entry-editor-field")
            // The editor can hold a complete decrypted entry. Never expose its value.
            .role(gpui::Role::PasswordInput)
            .when(window.is_a11y_active(), |field| {
                field.aria_label(i18n::label("custom-entry-contents"))
            })
            .track_focus(&self.state.composer_content_focus)
            .rounded(px(self.state.theme.radii.field))
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .border_1()
            .border_color(rgb(if focused {
                self.state.theme.colors.accent
            } else {
                self.state.theme.colors.border
            }))
            .bg(rgb(self.state.theme.colors.background))
            .cursor_text()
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
                    .text_color(rgb(self.state.theme.colors.ink))
                    .child(crate::entry_editor::EntryTextElement {
                        editor: cx.entity(),
                        content: |app| app.state.composer_content.as_str(),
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
                "search-entries",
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
                    background_color: Some(rgb(theme.colors.accent_surface).into()),
                    ..Default::default()
                },
            )]);
        }
        let layout = text.layout().clone();
        let caret = (focused && start == end).then_some(rgb(theme.colors.accent));
        div()
            .id(id)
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
            .rounded(px(theme.radii.field))
            .h(px(if search { 42. } else { 44. }))
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .px(px(theme.spacing.field_padding))
            .border_1()
            .border_color(rgb(if focused {
                theme.colors.accent
            } else {
                theme.colors.border
            }))
            .bg(rgb(theme.colors.surface))
            .cursor_text()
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
                view.gap(px(space::SM)).child(
                    div()
                        .text_size(px(16.))
                        .text_color(rgb(theme.colors.muted))
                        .child("⌕"),
                )
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .font_family(theme.mono_font.clone())
                    .text_size(theme.font_size(13.))
                    .when(empty, |view| view.text_color(rgb(theme.colors.muted)))
                    .flex_1()
                    .min_w_0()
                    .h(px(20.))
                    .overflow_hidden()
                    .child(text)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                let line = SingleLineLayout::from_rendered(&layout);
                                if let Some(color) = caret {
                                    let x = line
                                        .as_ref()
                                        .map_or(bounds.left(), |line| line.x_for_byte(start));
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            point(x, bounds.center().y - px(8.)),
                                            size(px(1.), px(16.)),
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
