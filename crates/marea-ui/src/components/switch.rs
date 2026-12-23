//! [`Switch`] — an on/off toggle (`role="switch"`).

use dioxus::prelude::*;

use super::merge_class;

/// A toggle switch: `label.switch` holding `button.switch__track`
/// (`role="switch"`, `aria-checked`) and the optional label text, so a
/// click on the text toggles too. `onchange` receives the *new* state.
///
/// Prefer it over [`Checkbox`](super::Checkbox) for settings that take
/// effect immediately; keep checkboxes for choices submitted with a form.
#[component]
pub fn Switch(
    checked: bool,
    onchange: EventHandler<bool>,
    #[props(default)] label: Option<String>,
    #[props(default)] disabled: bool,
    #[props(default)] class: Option<String>,
) -> Element {
    let mut cls = String::from("switch");
    if checked {
        cls.push_str(" switch--on");
    }
    if disabled {
        cls.push_str(" switch--disabled");
    }
    let cls = merge_class(cls, class.as_ref());
    rsx! {
        label { class: "{cls}",
            button {
                class: "switch__track",
                r#type: "button",
                role: "switch",
                aria_checked: if checked { "true" } else { "false" },
                disabled: if disabled { true },
                onclick: move |_| onchange.call(!checked),
                span { class: "switch__thumb" }
            }
            if let Some(l) = &label {
                span { class: "switch__label", "{l}" }
            }
        }
    }
}
