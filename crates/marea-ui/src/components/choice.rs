//! Single-choice controls: [`Select`] (native dropdown) and
//! [`SegmentedControl`] (a row of mutually exclusive buttons).
//!
//! Both take options as `(value, label)` pairs and report the chosen
//! `value`.

use dioxus::prelude::*;

use super::{merge_class, use_field_ctx};

/// A styled native `<select>` (`field-input field-select`) inside
/// `div.select`, which draws the chevron.
///
/// `options` are `(value, label)` pairs; `value` is the selected one, and
/// `onchange` receives the newly chosen value. `placeholder` adds a leading
/// disabled option shown while `value` matches none of the options. Inside a
/// [`Field`](super::Field) it takes the field's id and aria wiring.
#[component]
pub fn Select(
    options: Vec<(String, String)>,
    value: String,
    onchange: EventHandler<String>,
    #[props(default)] placeholder: Option<String>,
    #[props(default)] disabled: bool,
    #[props(default)] error: bool,
    #[props(default)] class: Option<String>,
    #[props(extends = GlobalAttributes)]
    #[props(extends = select)]
    attributes: Vec<Attribute>,
) -> Element {
    let field = use_field_ctx();
    let mut cls = String::from("field-input field-select");
    if error || field.as_ref().is_some_and(|f| f.invalid) {
        cls.push_str(" field-input--error");
    }
    let cls = merge_class(cls, class.as_ref());
    let none_selected = !options.iter().any(|(v, _)| *v == value);

    rsx! {
        div { class: "select",
            select {
                class: "{cls}",
                disabled: if disabled { true },
                id: field.as_ref().map(|f| f.id.clone()),
                aria_describedby: field.as_ref().and_then(|f| f.describedby.clone()),
                aria_invalid: field.as_ref().and_then(|f| f.aria_invalid()),
                onchange: move |e: FormEvent| onchange.call(e.value()),
                ..attributes,
                if let Some(p) = &placeholder {
                    option { value: "", disabled: true, selected: none_selected, "{p}" }
                }
                for (v, l) in options.iter() {
                    option { key: "{v}", value: "{v}", selected: *v == value, "{l}" }
                }
            }
            svg {
                class: "select__chevron",
                width: "16",
                height: "16",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                "aria-hidden": "true",
                path { d: "M6 9l6 6 6-6" }
            }
        }
    }
}

/// A segmented single-choice control (`div.segmented`, `role="radiogroup"`):
/// one `button.segmented__option` per `(value, label)` pair, the selected
/// one marked `segmented__option--active` and `aria-checked="true"`.
///
/// Use it for small, always-visible choices (a view toggle, a filter). For
/// navigation between screens use [`NavShell`](crate::NavShell).
#[component]
pub fn SegmentedControl(
    options: Vec<(String, String)>,
    value: String,
    onchange: EventHandler<String>,
    /// Accessible name of the group.
    #[props(default)]
    aria_label: Option<String>,
    /// Stretch to the container width, options sharing it equally.
    #[props(default)]
    block: bool,
    #[props(default)] class: Option<String>,
) -> Element {
    let mut cls = String::from("segmented");
    if block {
        cls.push_str(" segmented--block");
    }
    let cls = merge_class(cls, class.as_ref());
    rsx! {
        div { class: "{cls}", role: "radiogroup", aria_label,
            for (v, l) in options.into_iter() {
                SegmentOption {
                    key: "{v}",
                    active: v == value,
                    label: l,
                    onclick: move |_| onchange.call(v.clone()),
                }
            }
        }
    }
}

#[component]
fn SegmentOption(active: bool, label: String, onclick: EventHandler<MouseEvent>) -> Element {
    let cls = if active {
        "segmented__option segmented__option--active"
    } else {
        "segmented__option"
    };
    rsx! {
        button {
            class: cls,
            r#type: "button",
            role: "radio",
            aria_checked: if active { "true" } else { "false" },
            onclick: move |e| onclick.call(e),
            "{label}"
        }
    }
}
