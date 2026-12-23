//! [`Spinner`] — an indeterminate progress indicator.

use dioxus::prelude::*;

use super::merge_class;

/// Size of a [`Spinner`]. `Md` is the bare `.spinner`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SpinnerSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl SpinnerSize {
    fn class(self) -> &'static str {
        match self {
            SpinnerSize::Sm => " spinner--sm",
            SpinnerSize::Md => "",
            SpinnerSize::Lg => " spinner--lg",
        }
    }
}

/// A spinning ring (`span.spinner`, `role="status"`) in the current text
/// color, so it sits inside a button or a line of text alike. `label` is
/// the accessible name (default "Loading"). For whole-block placeholders
/// prefer [`LoadingSkeleton`](super::LoadingSkeleton).
#[component]
pub fn Spinner(
    #[props(default)] size: SpinnerSize,
    #[props(default = "Loading".to_string())] label: String,
    #[props(default)] class: Option<String>,
) -> Element {
    let cls = merge_class(format!("spinner{}", size.class()), class.as_ref());
    rsx! {
        span { class: "{cls}", role: "status", aria_label: "{label}" }
    }
}
