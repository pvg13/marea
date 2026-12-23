//! [`TextArea`] — the multi-line sibling of [`Input`](super::Input).

use dioxus::prelude::*;

use super::{merge_class, use_field_ctx};

/// A styled `<textarea>` (`field-input field-textarea`). Same contract as
/// [`Input`](super::Input): optional `label`/`error` wrap it in `div.field`,
/// and inside a [`Field`](super::Field) it takes the field's id and aria
/// wiring instead.
///
/// `value` is the controlled text; `oninput` receives the new text. All
/// global and `<textarea>` attributes pass through (`placeholder`, `name`,
/// `maxlength`, …).
#[component]
pub fn TextArea(
    #[props(default)] value: String,
    #[props(default = 4)] rows: u32,
    #[props(default)] label: Option<String>,
    #[props(default)] error: Option<String>,
    #[props(default)] oninput: Option<EventHandler<String>>,
    #[props(default)] onblur: Option<EventHandler<FocusEvent>>,
    #[props(default)] class: Option<String>,
    #[props(extends = GlobalAttributes)]
    #[props(extends = textarea)]
    attributes: Vec<Attribute>,
) -> Element {
    let field = use_field_ctx();
    let mut cls = String::from("field-input field-textarea");
    if error.is_some() || field.as_ref().is_some_and(|f| f.invalid) {
        cls.push_str(" field-input--error");
    }
    let cls = merge_class(cls, class.as_ref());

    let el = rsx! {
        textarea {
            class: "{cls}",
            rows: "{rows}",
            value: "{value}",
            id: field.as_ref().map(|f| f.id.clone()),
            aria_describedby: field.as_ref().and_then(|f| f.describedby.clone()),
            aria_invalid: field.as_ref().and_then(|f| f.aria_invalid()),
            oninput: move |e: FormEvent| {
                if let Some(h) = &oninput {
                    h.call(e.value());
                }
            },
            onblur: move |e| {
                if let Some(h) = &onblur {
                    h.call(e);
                }
            },
            ..attributes,
        }
    };

    if label.is_none() && error.is_none() {
        return el;
    }
    rsx! {
        div { class: "field",
            if let Some(l) = &label {
                span { class: "field-label", "{l}" }
            }
            {el}
            if let Some(err) = &error {
                span { class: "field-error", "{err}" }
            }
        }
    }
}
