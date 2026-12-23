//! [`Field`] — label + hint + error wrapper around any form control, with
//! the accessibility wiring (`for`/`id`, `aria-describedby`, `aria-invalid`)
//! handed to the control through context.

use dioxus::prelude::*;

use super::{merge_class, use_unique_id};

/// What a [`Field`] tells the control inside it. marea's own controls
/// ([`Input`](super::Input), [`TextArea`](super::TextArea),
/// [`Select`](super::Select), [`SearchInput`](super::SearchInput)) pick it
/// up automatically; an app's custom control reads it with
/// [`use_field_ctx`] and sets the three attributes itself.
#[derive(Clone, PartialEq, Debug)]
pub struct FieldCtx {
    /// The control's DOM id — the `<label for>` target.
    pub id: String,
    /// Space-separated ids of the hint and/or error text, if any.
    pub describedby: Option<String>,
    /// `true` while the field shows an error.
    pub invalid: bool,
}

impl FieldCtx {
    /// `aria-invalid` value: `Some("true")` when invalid, else omitted.
    pub fn aria_invalid(&self) -> Option<&'static str> {
        self.invalid.then_some("true")
    }
}

/// The enclosing [`Field`]'s wiring, if this component renders inside one.
/// Reactive: the caller re-renders when the field's error appears or clears.
/// A hook — call it unconditionally at the component top.
pub fn use_field_ctx() -> Option<FieldCtx> {
    try_use_context::<Signal<FieldCtx>>().map(|s| s())
}

/// A labelled form row (`div.field`): `label.field-label` (pointing at the
/// control), the control itself (`children`), then `span.field-hint` and/or
/// `span.field-error`. `error` also adds `field--invalid`.
///
/// `id` is the control's DOM id; omit it and a unique one is generated.
/// marea controls inside take `id`, `aria-describedby` and `aria-invalid`
/// from the field, so don't also give them their own `label`/`error`.
///
/// ```rust,ignore
/// Field { label: "Email", hint: "We never share it", error: email.error(),
///     Input { r#type: "email", value: email.value(), oninput: email.oninput() }
/// }
/// ```
#[component]
pub fn Field(
    label: String,
    #[props(default)] id: Option<String>,
    #[props(default)] hint: Option<String>,
    #[props(default)] error: Option<String>,
    /// Appends a `*` marker (`span.field-required`, hidden from screen
    /// readers — mark the control itself `required` for them).
    #[props(default)]
    required: bool,
    #[props(default)] class: Option<String>,
    children: Element,
) -> Element {
    let auto_id = use_unique_id("marea-field");
    let id = id.unwrap_or(auto_id);
    let hint_id = format!("{id}-hint");
    let error_id = format!("{id}-error");

    let describedby = match (hint.is_some(), error.is_some()) {
        (false, false) => None,
        (true, false) => Some(hint_id.clone()),
        (false, true) => Some(error_id.clone()),
        (true, true) => Some(format!("{hint_id} {error_id}")),
    };
    let next = FieldCtx {
        id: id.clone(),
        describedby,
        invalid: error.is_some(),
    };

    // Props are not reactive, so mirror them into a signal the control can
    // subscribe to — the same peek-compare-set that `use_reactive` does.
    let mut ctx = use_signal(|| next.clone());
    if *ctx.peek() != next {
        ctx.set(next);
    }
    use_context_provider(|| ctx);

    let mut cls = String::from("field");
    if error.is_some() {
        cls.push_str(" field--invalid");
    }
    let cls = merge_class(cls, class.as_ref());

    rsx! {
        div { class: "{cls}",
            label { class: "field-label", r#for: "{id}",
                "{label}"
                if required {
                    span { class: "field-required", aria_hidden: "true", " *" }
                }
            }
            {children}
            if let Some(h) = &hint {
                span { class: "field-hint", id: "{hint_id}", "{h}" }
            }
            if let Some(err) = &error {
                span { class: "field-error", id: "{error_id}", role: "alert", "{err}" }
            }
        }
    }
}
