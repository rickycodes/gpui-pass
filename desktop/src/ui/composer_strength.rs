use super::*;

const SLIDER_WIDTH: f32 = 360.;
const SLIDER_HEIGHT: f32 = 26.;
const TRACK_HEIGHT: f32 = 3.;
const THUMB_SIZE: f32 = 15.;

fn memorable_word_count(count: usize) -> String {
    let mut args = FluentArgs::new();
    args.set("count", count as i64);
    i18n::text_with_args("memorable-word-count", &args)
}

impl PassApp {
    pub(super) fn composer_strength(&self, cx: &mut Context<Self>) -> Div {
        let options = self.composer_options();
        let strength_summary: SharedString = {
            let mut args = FluentArgs::new();
            args.set("words", options.words as i64);
            args.set("bits", format!("{:.0}", options.entropy_bits()));
            i18n::text_with_args("memorable-strength-summary", &args).into()
        };
        let track = self.strength_track(options.words, strength_summary.clone(), cx);
        let slider = div()
            .w(px(SLIDER_WIDTH))
            .flex()
            .flex_col()
            .gap(px(space::XXS))
            .child(track)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .typography(&self.state.theme, Type::COUNTER)
                    .text_color(rgb(self.state.theme.colors.muted))
                    .child(memorable_word_count(MIN_MEMORABLE_WORDS))
                    .child(memorable_word_count(MAX_MEMORABLE_WORDS)),
            );
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(self.state.theme.spacing.section_gap))
            .child(slider)
            .child(
                div()
                    .min_w(px(126.))
                    .typography(&self.state.theme, Type::METADATA)
                    .text_color(rgb(self.state.theme.colors.accent))
                    .child(strength_summary),
            )
    }

    fn strength_track(
        &self,
        words: usize,
        summary: SharedString,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let slider_left = ((words - MIN_MEMORABLE_WORDS) as f32
            / (MAX_MEMORABLE_WORDS - MIN_MEMORABLE_WORDS) as f32)
            * SLIDER_WIDTH;
        let centered = |size: f32| px(((SLIDER_HEIGHT - size) / 2.).floor());
        let track = || {
            div()
                .absolute()
                .left_0()
                .top(centered(TRACK_HEIGHT))
                .h(px(TRACK_HEIGHT))
        };
        let entity = cx.entity();
        let mut slider_track = self
            .state
            .theme
            .control("composer-strength-slider")
            .role(gpui::Role::Slider)
            .aria_label(i18n::label("memorable-strength"))
            .aria_orientation(gpui::Orientation::Horizontal)
            .aria_min_numeric_value(MIN_MEMORABLE_WORDS as f64)
            .aria_max_numeric_value(MAX_MEMORABLE_WORDS as f64)
            .aria_numeric_value_step(1.)
            .aria_numeric_value(words as f64)
            .aria_value(summary)
            .track_focus(&self.state.keyboard[FocusTarget::Strength])
            .relative()
            .w(px(SLIDER_WIDTH))
            .h(px(SLIDER_HEIGHT))
            .group("strength-track")
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|app, event: &gpui::MouseDownEvent, _, cx| {
                    app.set_composer_strength_from_x(event.position.x, cx);
                }),
            )
            .on_mouse_move(cx.listener(|app, event: &gpui::MouseMoveEvent, _, cx| {
                if event.dragging() {
                    app.set_composer_strength_from_x(event.position.x, cx);
                }
            }))
            .child(track().right_0().bg(rgb(self.state.theme.colors.border)))
            .child(
                track()
                    .w(px(slider_left))
                    .bg(rgb(self.state.theme.colors.accent)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(slider_left - (THUMB_SIZE / 2.).floor()))
                    .top(centered(THUMB_SIZE))
                    .size(px(THUMB_SIZE))
                    .rounded(px(self.state.theme.radii.control))
                    .border_1()
                    .border_color(rgb(self.state.theme.colors.accent))
                    .bg(rgb(self.state.theme.colors.surface))
                    .group_hover("strength-track", |style| {
                        style.bg(rgb(self.state.theme.colors.accent))
                    }),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), _, cx| {
                        entity.update(cx, |app, _| app.state.composer_slider_bounds = Some(bounds));
                    },
                )
                .absolute()
                .size_full(),
            );
        let entity = cx.entity();
        slider_track =
            slider_track.on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                if let Some(accesskit::ActionData::NumericValue(value)) = data {
                    entity.update(cx, |app, cx| {
                        app.set_composer_strength(value.round() as usize, cx)
                    });
                }
            });
        for (action, delta) in [
            (gpui::AccessibleAction::Increment, 1),
            (gpui::AccessibleAction::Decrement, -1),
        ] {
            let entity = cx.entity();
            slider_track = slider_track.on_a11y_action(action, move |_, _, cx| {
                entity.update(cx, |app, cx| app.adjust_composer_strength(delta, cx));
            });
        }
        slider_track
    }
}
