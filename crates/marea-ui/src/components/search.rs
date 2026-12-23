//! [`SearchInput`] — a search box with a leading icon and a clear button.

use dioxus::prelude::*;

use super::{merge_class, use_field_ctx};

/// A controlled search field (`div.search-input`): magnifier icon,
/// `input[type=search].field-input`, and — while `value` is non-empty — a
/// `button.search-input__clear` that calls `oninput("")` (and `on_clear`,
/// if set).
///
/// Filter-as-you-type: keep `value` in a signal and filter on it. Escape
/// also clears, like a native search field.
#[component]
pub fn SearchInput(
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] placeholder: Option<String>,
    #[props(default)] on_clear: Option<EventHandler<()>>,
    /// Accessible name of the input (defaults to the placeholder, else
    /// "Search").
    #[props(default)]
    aria_label: Option<String>,
    #[props(default = "Clear search".to_string())] clear_label: String,
    #[props(default)] class: Option<String>,
) -> Element {
    let field = use_field_ctx();
    let cls = merge_class("search-input".to_string(), class.as_ref());
    let name = aria_label
        .or_else(|| placeholder.clone())
        .unwrap_or_else(|| "Search".to_string());
    // A Field supplies the label; don't also give the input its own name.
    let name = field.is_none().then_some(name);
    let clear = move || {
        oninput.call(String::new());
        if let Some(h) = &on_clear {
            h.call(());
        }
    };
    rsx! {
        div { class: "{cls}",
            svg {
                class: "search-input__icon",
                width: "16",
                height: "16",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                "aria-hidden": "true",
                circle { cx: "11", cy: "11", r: "7" }
                path { d: "M20 20l-3.5-3.5" }
            }
            input {
                class: "field-input search-input__field",
                r#type: "search",
                value: "{value}",
                placeholder,
                aria_label: name,
                id: field.as_ref().map(|f| f.id.clone()),
                aria_describedby: field.as_ref().and_then(|f| f.describedby.clone()),
                aria_invalid: field.as_ref().and_then(|f| f.aria_invalid()),
                oninput: move |e: FormEvent| oninput.call(e.value()),
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Escape {
                        clear();
                    }
                },
            }
            if !value.is_empty() {
                button {
                    class: "search-input__clear",
                    r#type: "button",
                    aria_label: "{clear_label}",
                    onclick: move |_| clear(),
                    svg {
                        width: "14",
                        height: "14",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        "aria-hidden": "true",
                        path { d: "M6 6l12 12M18 6L6 18" }
                    }
                }
            }
        }
    }
}
