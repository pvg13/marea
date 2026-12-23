//! [`CountBadge`] — a numeric counter or a bare dot, for unread counts on
//! icons and nav tabs. Text chips are [`Pill`](super::Pill).

use dioxus::prelude::*;

use super::merge_class;

/// Text shown for `count` capped at `max`: `"7"`, or `"99+"` past the cap.
pub(crate) fn count_label(count: u32, max: u32) -> String {
    if count > max {
        format!("{max}+")
    } else {
        count.to_string()
    }
}

/// `span.count-badge` showing `count` (capped as `"{max}+"`, default 99),
/// or — with `dot` — an empty `count-badge--dot` marker. Renders nothing
/// when `count` is 0, unless `show_zero` (or `dot`) is set.
///
/// `label` is the accessible text (e.g. "3 unread"); without it the number
/// itself is read, and a dot is hidden from screen readers.
#[component]
pub fn CountBadge(
    #[props(default)] count: u32,
    #[props(default = 99)] max: u32,
    #[props(default)] dot: bool,
    #[props(default)] show_zero: bool,
    #[props(default)] label: Option<String>,
    #[props(default)] class: Option<String>,
) -> Element {
    if !dot && count == 0 && !show_zero {
        return rsx! {};
    }
    if dot {
        let cls = merge_class("count-badge count-badge--dot".to_string(), class.as_ref());
        let hidden = label.is_none().then_some("true");
        return rsx! {
            span { class: "{cls}", aria_hidden: hidden, aria_label: label, role: "img" }
        };
    }
    let cls = merge_class("count-badge".to_string(), class.as_ref());
    let text = count_label(count, max);
    rsx! {
        span { class: "{cls}", aria_label: label, "{text}" }
    }
}

#[cfg(test)]
mod tests {
    use super::count_label;

    #[test]
    fn caps_at_max() {
        assert_eq!(count_label(0, 99), "0");
        assert_eq!(count_label(99, 99), "99");
        assert_eq!(count_label(100, 99), "99+");
        assert_eq!(count_label(12, 9), "9+");
    }
}
