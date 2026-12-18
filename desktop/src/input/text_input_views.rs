use crate::{PassApp, i18n, search::input_byte_at_x};
use gpui::{Context, ElementInputHandler, Window, canvas, div, prelude::*, px, rgb};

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
                div()
                    .id("entry-editor-scroll")
                    .w_full()
                    .min_w_0()
                    .overflow_x_scroll()
                    .font_family(self.state.theme.mono_font)
                    .text_size(px(18.))
                    .line_height(px(26.))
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
        let (id, placeholder, focus, value, selection) = match field {
            SingleLine::Search => (
                "search-field",
                "search-entries",
                &state.search_focus,
                &state.query,
                &state.selection,
            ),
            SingleLine::EntryName => {
                let (id, placeholder) = if state.onboarding.is_some() {
                    (
                        "onboarding-recipient-field",
                        "onboarding-recipient-placeholder",
                    )
                } else if state.move_dialog.is_some() {
                    ("custom-entry-name-field", "move-entry-path-placeholder")
                } else {
                    ("custom-entry-name-field", "composer-entry-name-placeholder")
                };
                (
                    id,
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
        let text = self.single_line_text(value, start..end, focused, placeholder);
        div()
            .id(id)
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
                    let (focus, value, bounds) = match field {
                        SingleLine::Search => {
                            (&state.search_focus, &state.query, state.input_bounds)
                        }
                        SingleLine::EntryName => (
                            &state.custom_entry_name_focus,
                            &state.custom_entry_name,
                            state.custom_entry_name_input.bounds,
                        ),
                    };
                    focus.focus(window);
                    if let Some(bounds) = bounds {
                        let byte = input_byte_at_x(
                            window,
                            value,
                            event.position.x,
                            bounds.origin.x,
                            state.theme.mono_font,
                        );
                        match field {
                            SingleLine::Search => state.selection = byte..byte,
                            SingleLine::EntryName => state.custom_entry_name_input.set_cursor(byte),
                        }
                    }
                    cx.notify();
                }),
            )
            .when(search, |view| {
                view.gap(px(10.)).child(
                    div()
                        .text_size(px(16.))
                        .text_color(rgb(theme.colors.muted))
                        .child("⌕"),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(20.))
                    .overflow_hidden()
                    .child(text)
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, cx| {
                                entity.update(cx, |app, _| match field {
                                    SingleLine::Search => app.state.input_bounds = Some(bounds),
                                    SingleLine::EntryName => {
                                        app.state.custom_entry_name_input.bounds = Some(bounds)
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

    fn single_line_text(
        &self,
        value: &str,
        selection: std::ops::Range<usize>,
        focused: bool,
        placeholder: &'static str,
    ) -> gpui::Div {
        let theme = &self.state.theme;
        let mut text = div()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .font_family(theme.mono_font)
            .text_size(px(13.));
        if selection.start > 0 {
            text = text.child(value[..selection.start].to_owned());
        }
        if !selection.is_empty() {
            text = text.child(
                div()
                    .bg(rgb(theme.colors.accent_surface))
                    .child(value[selection.clone()].to_owned()),
            );
        } else if focused {
            text = text.child(div().w(px(1.)).h(px(16.)).bg(rgb(theme.colors.accent)));
        }
        if value.is_empty() {
            text = text.child(
                div()
                    .text_color(rgb(theme.colors.muted))
                    .child(i18n::text(placeholder)),
            );
        } else if selection.end < value.len() {
            text = text.child(value[selection.end..].to_owned());
        }
        text
    }
}
