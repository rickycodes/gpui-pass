use gpui::{
    AnimationExt, AnyElement, App, Pixels, ScrollHandle, SpringAnimation, SpringConfig, Window,
    point, prelude::*, px,
};

// Critically damped at 11 rad/s.
const SCROLL_SPRING: SpringConfig = SpringConfig::new(121., 22., 1.);

#[track_caller]
pub(super) fn damped_scroll(
    list: impl InteractiveElement + Styled + IntoElement + 'static,
    scroll: ScrollHandle,
    jump_pending: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let target = window.use_state(cx, |_, _| None::<(Pixels, bool)>);
    let target_id = target.entity_id();
    let motion = target.update(cx, |target, _| {
        // Keyboard and search jumps take precedence over an unfinished glide.
        if jump_pending {
            *target = None;
        } else if let Some((y, _)) = target {
            *y = (*y).max(-scroll.max_offset().y);
        }
        *target
    });
    let input = scroll.clone();
    // Keep the tracked offset, but don't also apply GPUI's immediate wheel delta.
    let list = list.overflow_hidden().on_scroll(move |event, window, cx| {
        let delta = event.delta.pixel_delta(window.line_height()).y;
        if delta == px(0.) {
            return;
        }
        let down = delta < px(0.);
        let min = -input.max_offset().y;
        let previous = *target.read(cx);
        let start = match previous {
            Some((y, direction)) if direction == down => y.max(min),
            _ => input.offset().y,
        };
        let next = (start + delta).clamp(min, px(0.));
        if next != previous.map_or(start, |(y, _)| y) {
            target.write(cx, Some((next, down)));
        }
    });
    let Some((y, down)) = motion else {
        return list.into_any_element();
    };
    let spring = SpringAnimation::new(SCROLL_SPRING)
        .to(y)
        .from(scroll.offset().y)
        .with_epsilon(0.8);
    // A reversal starts at the visible row with no leftover velocity.
    let spring_id = if down { "scroll-down" } else { "scroll-up" };
    list.with_spring((spring_id, target_id), spring, move |list, y| {
        scroll.set_offset(point(px(0.), y));
        list
    })
    .into_any_element()
}
