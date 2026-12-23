//! A small, dependency-free form validation layer over Dioxus signals.
//!
//! - [`Validator`] — one rule over a field's text: `Some(message)` when it
//!   fails. Built-ins: [`required`](Validator::required),
//!   [`min_len`](Validator::min_len), [`max_len`](Validator::max_len),
//!   [`email`](Validator::email), [`custom`](Validator::custom). Messages are
//!   the caller's, so they go through the app's own translations.
//! - [`FormField`] — `Copy` handle on a field's value + touched flag
//!   ([`use_form_field`]). Its [`error`](FormField::error) is *derived* from
//!   the value on read (no stored error to keep in sync) and stays `None`
//!   until the field is touched — so a pristine form shows no red.
//! - [`Form`] — a group of fields ([`use_form`]): [`submit`](Form::submit)
//!   touches them all and reports whether everything passes.
//!
//! ```rust,ignore
//! let email = use_form_field("", vec![
//!     Validator::required("Required"),
//!     Validator::email("Not an email"),
//! ]);
//! let form = use_form([email]);
//! rsx! {
//!     Field { label: "Email", error: email.error(),
//!         Input { value: email.value(), oninput: email.oninput(), onblur: email.onblur() }
//!     }
//!     Button { disabled: !form.is_valid(), onclick: move |_| if form.submit() { /* save */ }, "Save" }
//! }
//! ```

use std::rc::Rc;

use dioxus::prelude::*;

/// One validation rule: returns `Some(message)` when `value` fails it.
/// Cheap to clone (an `Rc`).
#[derive(Clone)]
pub struct Validator(Rc<CheckFn>);

type CheckFn = dyn Fn(&str) -> Option<String>;

impl Validator {
    /// Any rule: `check` returns `Some(message)` on failure.
    pub fn custom(check: impl Fn(&str) -> Option<String> + 'static) -> Self {
        Validator(Rc::new(check))
    }

    /// Fails on empty or whitespace-only text.
    pub fn required(message: impl Into<String>) -> Self {
        let m = message.into();
        Self::custom(move |v| v.trim().is_empty().then(|| m.clone()))
    }

    /// Fails when non-empty text is shorter than `n` characters (not bytes).
    /// Empty passes — combine with [`required`](Self::required) to forbid it.
    pub fn min_len(n: usize, message: impl Into<String>) -> Self {
        let m = message.into();
        Self::custom(move |v| (!v.is_empty() && v.chars().count() < n).then(|| m.clone()))
    }

    /// Fails when the text is longer than `n` characters (not bytes).
    pub fn max_len(n: usize, message: impl Into<String>) -> Self {
        let m = message.into();
        Self::custom(move |v| (v.chars().count() > n).then(|| m.clone()))
    }

    /// Fails when non-empty text isn't shaped like an email address
    /// (`local@domain.tld`, no spaces). A sanity check for typos, not RFC
    /// 5322 — the server stays the authority. Empty passes.
    pub fn email(message: impl Into<String>) -> Self {
        let m = message.into();
        Self::custom(move |v| (!v.is_empty() && !looks_like_email(v.trim())).then(|| m.clone()))
    }

    /// Run the rule.
    pub fn check(&self, value: &str) -> Option<String> {
        (self.0)(value)
    }
}

impl PartialEq for Validator {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Validator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Validator(..)")
    }
}

fn looks_like_email(v: &str) -> bool {
    if v.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = v.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.contains('@') {
        return false;
    }
    let Some((host, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    !host.is_empty() && !host.starts_with('.') && tld.len() >= 2
}

/// The first failing rule's message, in order, or `None` if all pass.
pub fn validate(validators: &[Validator], value: &str) -> Option<String> {
    validators.iter().find_map(|v| v.check(value))
}

/// `Copy` handle on one form field's state. Obtain via [`use_form_field`].
#[derive(Clone, Copy, PartialEq)]
pub struct FormField {
    value: Signal<String>,
    touched: Signal<bool>,
    initial: CopyValue<String>,
    validators: CopyValue<Vec<Validator>>,
}

impl FormField {
    /// Current text (reactive).
    pub fn value(&self) -> String {
        (self.value)()
    }

    /// The underlying signal, for APIs that want one.
    pub fn signal(&self) -> Signal<String> {
        self.value
    }

    /// Replace the text.
    pub fn set(&mut self, value: impl Into<String>) {
        self.value.set(value.into());
    }

    /// Whether the user has left the field (or a submit was attempted).
    pub fn touched(&self) -> bool {
        (self.touched)()
    }

    /// Mark touched, so [`error`](Self::error) starts reporting.
    pub fn touch(&mut self) {
        if !*self.touched.peek() {
            self.touched.set(true);
        }
    }

    /// The message to *show*: the first failing rule, but only once the
    /// field is touched. Reactive on value and touched.
    pub fn error(&self) -> Option<String> {
        if !self.touched() {
            return None;
        }
        self.validate()
    }

    /// The first failing rule regardless of touched (reactive on value).
    pub fn validate(&self) -> Option<String> {
        validate(&self.validators.read(), &self.value.read())
    }

    /// `true` when every rule passes, touched or not.
    pub fn is_valid(&self) -> bool {
        self.validate().is_none()
    }

    /// Whether the text differs from the initial value.
    pub fn dirty(&self) -> bool {
        *self.value.read() != *self.initial.read()
    }

    /// Back to the initial value, untouched.
    pub fn reset(&mut self) {
        let initial = self.initial.read().clone();
        self.value.set(initial);
        self.touched.set(false);
    }

    /// An `oninput` handler for [`Input`](crate::Input)-style controls
    /// (they hand over a `FormEvent`).
    pub fn oninput(self) -> impl FnMut(FormEvent) + 'static {
        let mut me = self;
        move |e: FormEvent| me.set(e.value())
    }

    /// An `oninput` handler for controls that hand over the new text
    /// ([`TextArea`](crate::TextArea), [`SearchInput`](crate::SearchInput),
    /// [`Select`](crate::Select)'s `onchange`).
    pub fn on_text(self) -> impl FnMut(String) + 'static {
        let mut me = self;
        move |v: String| me.set(v)
    }

    /// An `onblur` handler that marks the field touched.
    pub fn onblur(self) -> impl FnMut(FocusEvent) + 'static {
        let mut me = self;
        move |_| me.touch()
    }
}

/// Create a [`FormField`] starting at `initial`, checked by `validators` in
/// order. A hook — call it unconditionally at the component top. The rules
/// are fixed at first render.
pub fn use_form_field(initial: impl Into<String>, validators: Vec<Validator>) -> FormField {
    let initial: String = initial.into();
    let value = use_signal(|| initial.clone());
    let touched = use_signal(|| false);
    let initial = use_hook(|| CopyValue::new(initial));
    let validators = use_hook(|| CopyValue::new(validators));
    FormField {
        value,
        touched,
        initial,
        validators,
    }
}

/// `Copy` handle on a group of [`FormField`]s. Obtain via [`use_form`].
#[derive(Clone, Copy, PartialEq)]
pub struct Form {
    fields: CopyValue<Vec<FormField>>,
}

/// Group `fields` into a [`Form`]. A hook — call it unconditionally at the
/// component top, after the [`use_form_field`]s; the set of fields is fixed
/// at first render.
pub fn use_form(fields: impl IntoIterator<Item = FormField>) -> Form {
    let mut fields = Some(fields);
    let fields = use_hook(|| CopyValue::new(fields.take().into_iter().flatten().collect()));
    Form { fields }
}

impl Form {
    /// `true` when every field passes (touched or not) — e.g. to disable
    /// the submit button.
    pub fn is_valid(&self) -> bool {
        self.fields.read().iter().all(FormField::is_valid)
    }

    /// Whether any field differs from its initial value.
    pub fn dirty(&self) -> bool {
        self.fields.read().iter().any(FormField::dirty)
    }

    /// Touch every field (so all errors show) and report whether the form
    /// is valid. Call it first thing in the submit handler.
    pub fn submit(&self) -> bool {
        let fields = self.fields.read().clone();
        for mut f in fields.iter().copied() {
            f.touch();
        }
        fields.iter().all(|f| f.validate().is_none())
    }

    /// Reset every field to its initial value, untouched.
    pub fn reset(&self) {
        let fields = self.fields.read().clone();
        for mut f in fields {
            f.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_trims() {
        let r = Validator::required("req");
        assert_eq!(r.check(""), Some("req".into()));
        assert_eq!(r.check("   "), Some("req".into()));
        assert_eq!(r.check("x"), None);
    }

    #[test]
    fn length_rules_count_chars_and_skip_empty() {
        let min = Validator::min_len(3, "short");
        assert_eq!(min.check(""), None);
        assert_eq!(min.check("ab"), Some("short".into()));
        assert_eq!(min.check("ñañ"), None); // 3 chars, 6 bytes
        let max = Validator::max_len(3, "long");
        assert_eq!(max.check("ñañ"), None);
        assert_eq!(max.check("abcd"), Some("long".into()));
    }

    #[test]
    fn email_shape() {
        let e = Validator::email("bad");
        for ok in ["a@b.co", "first.last+tag@sub.example.es", ""] {
            assert_eq!(e.check(ok), None, "{ok}");
        }
        for bad in ["a", "a@b", "@b.co", "a@@b.co", "a b@c.de", "a@.co", "a@b.c"] {
            assert_eq!(e.check(bad), Some("bad".into()), "{bad}");
        }
    }

    #[test]
    fn first_failure_wins() {
        let rules = [
            Validator::required("req"),
            Validator::min_len(5, "short"),
            Validator::custom(|v| (v == "admin").then(|| "taken".to_string())),
        ];
        assert_eq!(validate(&rules, ""), Some("req".into()));
        assert_eq!(validate(&rules, "abc"), Some("short".into()));
        assert_eq!(validate(&rules, "admin"), Some("taken".into()));
        assert_eq!(validate(&rules, "admins"), None);
    }
}
