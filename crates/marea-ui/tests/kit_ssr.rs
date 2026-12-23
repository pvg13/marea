//! SSR render tests for the UI kit additions: overlays, the extra form
//! controls, `Field` accessibility wiring, and the form/action hooks'
//! initial render state.

use dioxus::prelude::*;
use marea_ui::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

fn opts() -> Vec<(String, String)> {
    vec![
        ("a".to_string(), "Alpha".to_string()),
        ("b".to_string(), "Beta".to_string()),
    ]
}

// ── Modal / Sheet / ConfirmDialog ───────────────────────────────────────

#[test]
fn modal_closed_renders_nothing() {
    fn app() -> Element {
        rsx! {
            Modal { open: false, on_close: move |_| {}, title: "Hidden", "body" }
            Sheet { open: false, on_close: move |_| {}, "body" }
            ConfirmDialog { open: false, title: "Hidden", on_confirm: move |_| {}, on_cancel: move |_| {} }
        }
    }
    let html = render(app);
    assert!(!html.contains("modal"), "{html}");
    assert!(!html.contains("Hidden"), "{html}");
}

#[test]
fn modal_open_structure_and_aria() {
    fn app() -> Element {
        rsx! {
            Modal {
                open: true,
                on_close: move |_| {},
                title: "Edit item",
                class: "my-modal",
                footer: rsx! { Button { "Save" } },
                p { "Inside" }
            }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="modal-backdrop""#), "{html}");
    assert!(html.contains(r#"class="modal my-modal""#), "{html}");
    assert!(html.contains(r#"role="dialog""#), "{html}");
    assert!(html.contains(r#"aria-modal="true""#), "{html}");
    assert!(html.contains(r#"class="modal__title""#), "{html}");
    assert!(html.contains(r#"class="modal__body""#), "{html}");
    assert!(html.contains(r#"class="modal__footer""#), "{html}");
    assert!(html.contains("Inside"), "{html}");
    // labelled by its title
    let start = html.find(r#"aria-labelledby=""#).unwrap() + r#"aria-labelledby=""#.len();
    let id = &html[start..start + html[start..].find('"').unwrap()];
    assert!(id.starts_with("marea-dialog-"), "{html}");
    assert!(html.contains(&format!(r#"id="{id}""#)), "{html}");
}

#[test]
fn modal_without_title_has_no_labelledby() {
    fn app() -> Element {
        rsx! {
            Modal { open: true, on_close: move |_| {}, "x" }
        }
    }
    let html = render(app);
    assert!(!html.contains("aria-labelledby"), "{html}");
    assert!(!html.contains("modal__footer"), "{html}");
}

#[test]
fn sheet_has_modifiers_and_grip() {
    fn app() -> Element {
        rsx! {
            Sheet { open: true, on_close: move |_| {}, title: "Pick", "x" }
        }
    }
    let html = render(app);
    assert!(
        html.contains(r#"class="modal-backdrop modal-backdrop--sheet""#),
        "{html}"
    );
    assert!(html.contains(r#"class="modal modal--sheet""#), "{html}");
    assert!(html.contains(r#"class="modal__grip""#), "{html}");
}

#[test]
fn confirm_dialog_destructive() {
    fn app() -> Element {
        rsx! {
            ConfirmDialog {
                open: true,
                title: "Delete note?",
                message: "This cannot be undone.",
                confirm_label: "Delete",
                destructive: true,
                on_confirm: move |_| {},
                on_cancel: move |_| {},
            }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"role="alertdialog""#), "{html}");
    assert!(html.contains("modal confirm-dialog"), "{html}");
    assert!(html.contains(r#"class="modal__message""#), "{html}");
    assert!(html.contains("This cannot be undone."), "{html}");
    assert!(html.contains("btn-secondary"), "{html}");
    assert!(html.contains("btn-danger"), "{html}");
    assert!(html.contains("Cancel") && html.contains("Delete"), "{html}");
    // cancel comes before confirm
    assert!(html.find("Cancel").unwrap() < html.find(">Delete<").unwrap());
    assert!(!html.contains("disabled"), "{html}");
}

#[test]
fn confirm_dialog_default_and_pending() {
    fn app() -> Element {
        rsx! {
            ConfirmDialog {
                open: true,
                title: "Sure?",
                pending: true,
                on_confirm: move |_| {},
                on_cancel: move |_| {},
            }
        }
    }
    let html = render(app);
    assert!(html.contains("btn-primary"), "{html}");
    assert!(!html.contains("btn-danger"), "{html}");
    assert!(html.contains("Confirm"), "{html}");
    assert_eq!(html.matches("disabled").count(), 2, "{html}");
}

// ── Field wiring ────────────────────────────────────────────────────────

#[test]
fn field_wires_label_hint_error_into_input() {
    fn app() -> Element {
        rsx! {
            Field {
                label: "Email",
                id: "email",
                hint: "We never share it",
                error: "Not an email",
                required: true,
                Input { r#type: "email" }
            }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="field field--invalid""#), "{html}");
    assert!(html.contains(r#"for="email""#), "{html}");
    assert!(html.contains(r#"id="email""#), "{html}");
    assert!(html.contains(r#"class="field-required""#), "{html}");
    assert!(
        html.contains(r#"aria-describedby="email-hint email-error""#),
        "{html}"
    );
    assert!(html.contains(r#"aria-invalid="true""#), "{html}");
    assert!(html.contains("field-input field-input--error"), "{html}");
    assert!(html.contains(r#"id="email-hint""#), "{html}");
    assert!(html.contains(r#"id="email-error""#), "{html}");
    assert!(html.contains(r#"role="alert""#), "{html}");
}

#[test]
fn field_without_error_is_valid_and_autoids() {
    fn app() -> Element {
        rsx! {
            Field { label: "Notes", hint: "Optional",
                TextArea { value: "hello" }
            }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="field""#), "{html}");
    assert!(!html.contains("aria-invalid"), "{html}");
    assert!(!html.contains("field-error"), "{html}");
    assert!(html.contains("field-input field-textarea"), "{html}");
    let start = html.find(r#"for=""#).unwrap() + 5;
    let id = &html[start..start + html[start..].find('"').unwrap()];
    assert!(id.starts_with("marea-field-"), "{html}");
    assert!(
        html.contains(&format!(r#"aria-describedby="{id}-hint""#)),
        "{html}"
    );
}

#[test]
fn input_outside_field_has_no_aria_wiring() {
    fn app() -> Element {
        rsx! {
            Input { placeholder: "bare" }
        }
    }
    let html = render(app);
    assert!(!html.contains("aria-describedby"), "{html}");
    assert!(!html.contains("aria-invalid"), "{html}");
    assert!(!html.contains(" id="), "{html}");
}

// ── Controls ────────────────────────────────────────────────────────────

#[test]
fn textarea_standalone_with_label_and_error() {
    fn app() -> Element {
        rsx! {
            TextArea { label: "Bio", error: "Too long", rows: 6, value: "x" }
        }
    }
    let html = render(app);
    assert!(html.contains("<textarea"), "{html}");
    assert!(html.contains(r#"rows="6""#), "{html}");
    assert!(
        html.contains("field-input field-textarea field-input--error"),
        "{html}"
    );
    assert!(html.contains(r#"class="field-label""#), "{html}");
    assert!(html.contains("Too long"), "{html}");
}

#[test]
fn select_options_and_selection() {
    fn app() -> Element {
        rsx! {
            Select { options: opts(), value: "b", onchange: move |_| {} }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="select""#), "{html}");
    assert!(html.contains("field-input field-select"), "{html}");
    assert!(html.contains(r#"class="select__chevron""#), "{html}");
    assert!(html.contains(r#"stroke="currentColor""#), "{html}");
    assert!(html.contains("Alpha") && html.contains("Beta"), "{html}");
    assert_eq!(html.matches("selected").count(), 1, "{html}");
    let sel = html.find("selected").unwrap();
    assert!(sel > html.find("Alpha").unwrap(), "{html}");
}

#[test]
fn select_placeholder_selected_when_no_match() {
    fn app() -> Element {
        rsx! {
            Select { options: opts(), value: "", placeholder: "Choose…", onchange: move |_| {} }
        }
    }
    let html = render(app);
    assert!(html.contains("Choose…"), "{html}");
    assert_eq!(html.matches("selected").count(), 1, "{html}");
    assert!(html.find("selected").unwrap() < html.find("Choose…").unwrap());
}

#[test]
fn switch_on_and_off() {
    fn app() -> Element {
        rsx! {
            Switch { checked: true, label: "Dark mode", onchange: move |_| {} }
            Switch { checked: false, disabled: true, onchange: move |_| {} }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="switch switch--on""#), "{html}");
    assert!(
        html.contains(r#"class="switch switch--disabled""#),
        "{html}"
    );
    assert_eq!(html.matches(r#"role="switch""#).count(), 2, "{html}");
    assert!(html.contains(r#"aria-checked="true""#), "{html}");
    assert!(html.contains(r#"aria-checked="false""#), "{html}");
    assert!(html.contains(r#"class="switch__label""#), "{html}");
    assert!(html.contains("Dark mode"), "{html}");
}

#[test]
fn segmented_control_marks_active() {
    fn app() -> Element {
        rsx! {
            SegmentedControl { options: opts(), value: "a", aria_label: "View", block: true, onchange: move |_| {} }
        }
    }
    let html = render(app);
    assert!(
        html.contains(r#"class="segmented segmented--block""#),
        "{html}"
    );
    assert!(html.contains(r#"role="radiogroup""#), "{html}");
    assert!(html.contains(r#"aria-label="View""#), "{html}");
    assert_eq!(html.matches(r#"role="radio""#).count(), 2, "{html}");
    assert_eq!(
        html.matches("segmented__option segmented__option--active")
            .count(),
        1,
        "{html}"
    );
    let active = html.find("segmented__option--active").unwrap();
    assert!(active < html.find("Alpha").unwrap(), "{html}");
    assert!(html.find("Beta").unwrap() > active, "{html}");
}

#[test]
fn spinner_sizes_and_label() {
    fn app() -> Element {
        rsx! {
            Spinner {}
            Spinner { size: SpinnerSize::Sm, label: "Saving" }
            Spinner { size: SpinnerSize::Lg }
        }
    }
    let html = render(app);
    assert!(html.contains(r#"class="spinner""#), "{html}");
    assert!(html.contains(r#"class="spinner spinner--sm""#), "{html}");
    assert!(html.contains(r#"class="spinner spinner--lg""#), "{html}");
    assert!(html.contains(r#"aria-label="Loading""#), "{html}");
    assert!(html.contains(r#"aria-label="Saving""#), "{html}");
    assert_eq!(html.matches(r#"role="status""#).count(), 3, "{html}");
}

#[test]
fn search_input_clear_button_only_with_text() {
    fn empty() -> Element {
        rsx! {
            SearchInput { value: "", placeholder: "Search notes", oninput: move |_| {} }
        }
    }
    let html = render(empty);
    assert!(html.contains(r#"class="search-input""#), "{html}");
    assert!(html.contains(r#"type="search""#), "{html}");
    assert!(html.contains(r#"aria-label="Search notes""#), "{html}");
    assert!(!html.contains("search-input__clear"), "{html}");

    fn filled() -> Element {
        rsx! {
            SearchInput { value: "milk", oninput: move |_| {} }
        }
    }
    let html = render(filled);
    assert!(html.contains(r#"class="search-input__clear""#), "{html}");
    assert!(html.contains(r#"aria-label="Clear search""#), "{html}");
    assert!(html.contains(r#"aria-label="Search""#), "{html}");
}

#[test]
fn count_badge_variants() {
    fn app() -> Element {
        rsx! {
            CountBadge { count: 0 }
            CountBadge { count: 3, label: "3 unread" }
            CountBadge { count: 150 }
            CountBadge { dot: true }
        }
    }
    let html = render(app);
    assert_eq!(html.matches(r#"class="count-badge""#).count(), 2, "{html}");
    assert!(html.contains(r#"aria-label="3 unread""#), "{html}");
    assert!(html.contains(">3<"), "{html}");
    assert!(html.contains("99+"), "{html}");
    assert!(
        html.contains(r#"class="count-badge count-badge--dot""#),
        "{html}"
    );
    assert!(html.contains(r#"aria-hidden="true""#), "{html}");
    assert!(!html.contains(">0<"), "{html}");
}

// ── Hooks: initial render state ─────────────────────────────────────────

#[test]
fn form_field_hides_errors_until_touched() {
    fn app() -> Element {
        let name = use_form_field("", vec![Validator::required("Required")]);
        let email = use_form_field(
            "nope",
            vec![
                Validator::required("Required"),
                Validator::email("Bad email"),
            ],
        );
        let form = use_form([name, email]);
        rsx! {
            p { "shown:{name.error().unwrap_or_default()}" }
            p { "pending:{email.validate().unwrap_or_default()}" }
            p { "valid:{form.is_valid()}" }
            p { "dirty:{form.dirty()}" }
            p { "touched:{email.touched()}" }
        }
    }
    let html = render(app);
    assert!(html.contains("shown:<"), "{html}");
    assert!(html.contains("pending:Bad email"), "{html}");
    assert!(html.contains("valid:false"), "{html}");
    assert!(html.contains("dirty:false"), "{html}");
    assert!(html.contains("touched:false"), "{html}");
}

#[test]
fn action_starts_idle() {
    fn app() -> Element {
        let save = use_ui_action(|_: ()| async { Ok::<(), String>(()) }).with_success("ok");
        rsx! {
            p { "pending:{save.pending()}" }
            p { "error:{save.error().is_some()}" }
        }
    }
    let html = render(app);
    assert!(html.contains("pending:false"), "{html}");
    assert!(html.contains("error:false"), "{html}");
}

/// Drive a real `use_ui_action` run: start it twice in a row (the second call
/// must be dropped as a double submit), let the task finish, and check the
/// closure ran once and the failure landed in `error()` with `pending`
/// back to false.
#[tokio::test]
async fn action_runs_once_and_reports_error() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static RUNS: AtomicUsize = AtomicUsize::new(0);

    fn app() -> Element {
        let save = use_ui_action(|n: u32| async move {
            RUNS.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            Err::<(), String>(format!("boom {n}"))
        });
        use_hook(|| {
            save.call(1);
            save.call(2);
        });
        rsx! {
            p { "pending:{save.pending()}" }
            p { "error:{save.error().unwrap_or_default()}" }
        }
    }

    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    for _ in 0..5 {
        tokio::time::timeout(std::time::Duration::from_millis(200), dom.wait_for_work())
            .await
            .ok();
        dom.render_immediate_to_vec();
    }
    let html = dioxus_ssr::render(&dom);
    assert_eq!(RUNS.load(Ordering::SeqCst), 1);
    assert!(html.contains("pending:false"), "{html}");
    assert!(html.contains("error:boom 1"), "{html}");
}
