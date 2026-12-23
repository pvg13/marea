//! Overlays: [`Modal`] (centered dialog), [`Sheet`] (bottom sheet) and
//! [`ConfirmDialog`] (the in-app replacement for `window.confirm()`, which
//! is blocked or unstyled in most webviews — never use it).
//!
//! All three are controlled: the caller owns an `open` signal and flips it
//! back in `on_close`. Closed, they render nothing.

use dioxus::prelude::*;

use super::{Button, ButtonVariant, merge_class, use_unique_id};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Modal,
    Sheet,
}

/// Backdrop + panel shared by [`Modal`] and [`Sheet`]. The panel takes
/// focus on mount so Escape reaches its key handler; clicks inside it stop
/// at the panel, so only a backdrop click dismisses.
#[component]
fn Overlay(
    kind: Kind,
    on_close: EventHandler<()>,
    title: Option<String>,
    footer: Option<Element>,
    dismissible: bool,
    alert: bool,
    class: Option<String>,
    children: Element,
) -> Element {
    let title_id = use_unique_id("marea-dialog");
    let (backdrop, panel) = match kind {
        Kind::Modal => ("modal-backdrop", "modal"),
        Kind::Sheet => ("modal-backdrop modal-backdrop--sheet", "modal modal--sheet"),
    };
    let panel = merge_class(panel.to_string(), class.as_ref());
    let labelledby = title.as_ref().map(|_| title_id.clone());

    rsx! {
        div {
            class: backdrop,
            onclick: move |_| {
                if dismissible {
                    on_close.call(());
                }
            },
            div {
                class: "{panel}",
                role: if alert { "alertdialog" } else { "dialog" },
                aria_modal: "true",
                aria_labelledby: labelledby,
                tabindex: "-1",
                onmounted: move |e: MountedEvent| async move {
                    let _ = e.set_focus(true).await;
                },
                onclick: move |e: MouseEvent| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    if dismissible && e.key() == Key::Escape {
                        e.stop_propagation();
                        on_close.call(());
                    }
                },
                if kind == Kind::Sheet {
                    div { class: "modal__grip", aria_hidden: "true" }
                }
                if let Some(t) = &title {
                    h2 { class: "modal__title", id: "{title_id}", "{t}" }
                }
                div { class: "modal__body", {children} }
                if let Some(f) = footer {
                    div { class: "modal__footer", {f} }
                }
            }
        }
    }
}

/// A centered dialog (`div.modal-backdrop > div.modal`, `role="dialog"`,
/// `aria-modal`). Escape and a backdrop click call `on_close` unless
/// `dismissible` is `false` (for flows that must be finished or explicitly
/// cancelled). `title` becomes the `h2.modal__title` the dialog is labelled
/// by; `footer` goes in `div.modal__footer` (typically the action buttons).
///
/// ```rust,ignore
/// let mut open = use_signal(|| false);
/// Modal { open: open(), on_close: move |_| open.set(false), title: "Edit",
///     p { "…" }
/// }
/// ```
#[component]
pub fn Modal(
    open: bool,
    on_close: EventHandler<()>,
    #[props(default)] title: Option<String>,
    #[props(default)] footer: Option<Element>,
    #[props(default = true)] dismissible: bool,
    #[props(default)] class: Option<String>,
    children: Element,
) -> Element {
    if !open {
        return rsx! {};
    }
    rsx! {
        Overlay {
            kind: Kind::Modal,
            on_close,
            title,
            footer,
            dismissible,
            alert: false,
            class,
            {children}
        }
    }
}

/// A bottom sheet (`div.modal.modal--sheet`): same contract as [`Modal`],
/// but anchored to the bottom edge with a grab handle — the mobile-native
/// shape for pickers and contextual actions. On wide screens it stays a
/// bottom-anchored panel capped to the content width.
#[component]
pub fn Sheet(
    open: bool,
    on_close: EventHandler<()>,
    #[props(default)] title: Option<String>,
    #[props(default)] footer: Option<Element>,
    #[props(default = true)] dismissible: bool,
    #[props(default)] class: Option<String>,
    children: Element,
) -> Element {
    if !open {
        return rsx! {};
    }
    rsx! {
        Overlay {
            kind: Kind::Sheet,
            on_close,
            title,
            footer,
            dismissible,
            alert: false,
            class,
            {children}
        }
    }
}

/// A yes/no confirmation (`role="alertdialog"`): `title`, `message`, and a
/// cancel + confirm button pair. `destructive` turns the confirm button
/// into [`ButtonVariant::Danger`]. `pending` disables both buttons and
/// blocks dismissal while the confirmed action runs (pair it with
/// [`use_ui_action`](crate::use_ui_action)'s `pending()`).
///
/// `on_confirm` does **not** close the dialog — the caller decides
/// (usually after the action succeeds); Escape, the backdrop and the cancel
/// button call `on_cancel`.
#[component]
pub fn ConfirmDialog(
    open: bool,
    title: String,
    on_confirm: EventHandler<()>,
    on_cancel: EventHandler<()>,
    #[props(default)] message: Option<String>,
    #[props(default = "Confirm".to_string())] confirm_label: String,
    #[props(default = "Cancel".to_string())] cancel_label: String,
    #[props(default)] destructive: bool,
    #[props(default)] pending: bool,
    #[props(default)] class: Option<String>,
) -> Element {
    if !open {
        return rsx! {};
    }
    let cls = merge_class("confirm-dialog".to_string(), class.as_ref());
    let variant = if destructive {
        ButtonVariant::Danger
    } else {
        ButtonVariant::Primary
    };
    rsx! {
        Overlay {
            kind: Kind::Modal,
            on_close: on_cancel,
            title: Some(title),
            dismissible: !pending,
            alert: true,
            class: Some(cls),
            footer: rsx! {
                Button {
                    variant: ButtonVariant::Secondary,
                    disabled: pending,
                    onclick: move |_| on_cancel.call(()),
                    "{cancel_label}"
                }
                Button {
                    variant,
                    disabled: pending,
                    onclick: move |_| on_confirm.call(()),
                    "{confirm_label}"
                }
            },
            if let Some(m) = &message {
                p { class: "modal__message", "{m}" }
            }
        }
    }
}
