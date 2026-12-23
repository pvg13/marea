//! marea showcase — a real app exercising the framework end-to-end:
//! AppShell (auth gate against the shared PocketBase), NavShell with three
//! tabs, the full component gallery, toasts and the theme toggle.
//!
//! Run from this directory:
//!   dx serve --platform desktop
//!   dx serve --platform web

use dioxus::prelude::*;
use marea_auth::AuthConfig;
use marea_ui::{
    AppShell, Avatar, AvatarSize, Button, ButtonVariant, Card, CardPad, Checkbox, ConfirmDialog,
    CountBadge, Divider, EmptyState, Eyebrow, Field, InfoRow, Input, LoadingSkeleton, MAREA_CSS,
    Modal, NavItem, NavShell, Pill, PillTone, Row, ScreenHeader, SearchInput, SectionHeader,
    SegmentedControl, Select, Sheet, Spinner, SpinnerSize, Switch, TextArea, ThemeMode, TopBar,
    Validator, relative_time_tag, use_form, use_form_field, use_persisted, use_theme, use_toasts,
    use_ui_action,
};

static AUTH: AuthConfig = AuthConfig {
    pocketbase_url: "https://admin.almares.es",
    psk_domain: b"marea-showcase.psk.v1|",
    session_storage_key: "marea_showcase_session",
};

const TOKENS_CSS: Asset = asset!("/assets/tokens.css");

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    dioxus_sdk_storage::set_dir!(dioxus_sdk_storage::data_directory().join("MareaShowcase"));
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Stylesheet { href: MAREA_CSS }
        document::Stylesheet { href: TOKENS_CSS }
        AppShell {
            auth: &AUTH,
            login: rsx! {
                marea_ui::LoginScreen {
                    title: "marea showcase",
                    subtitle: "Log in with any account on the shared PocketBase — or create a throwaway one.",
                    logo: rsx! { WaveLogo {} },
                }
            },
            Router::<Route> {}
        }
    }
}

#[derive(Clone, Routable, PartialEq, Debug)]
enum Route {
    #[layout(Shell)]
    #[route("/")]
    Gallery {},
    #[route("/forms")]
    Forms {},
    #[route("/kit")]
    Kit {},
    #[route("/pairing")]
    PairingDemo {},
    #[route("/settings")]
    SettingsPage {},
}

fn nav_items() -> Vec<NavItem<Route>> {
    vec![
        NavItem::new("Gallery", rsx! { GridIcon {} }, Route::Gallery {}),
        NavItem::new("Forms", rsx! { InputIcon {} }, Route::Forms {}),
        NavItem::new("Kit", rsx! { LayersIcon {} }, Route::Kit {}),
        NavItem::new("Pairing", rsx! { QrIcon {} }, Route::PairingDemo {}),
        NavItem::new("Settings", rsx! { GearIcon {} }, Route::SettingsPage {}),
    ]
}

#[component]
fn Shell() -> Element {
    rsx! {
        // Android back gesture → router. Must sit inside `Router` (it reads
        // the navigator and the route) and inside the authed subtree, so it
        // resets on logout. Renders nothing anywhere, and does nothing off
        // Android — no `cfg` needed at the call site.
        marea_ui::back_gesture::GlobalBackHandler {}

        NavShell {
            items: nav_items(),
            brand: rsx! { "marea" },
            footer: rsx! { ThemeToggle {} SignOut {} },
            Outlet::<Route> {}
        }
    }
}

#[component]
fn ThemeToggle() -> Element {
    let mut theme = use_theme();
    let label = match theme.mode() {
        ThemeMode::Light => "Dark mode",
        ThemeMode::Dark => "Light mode",
    };
    rsx! {
        Button {
            variant: ButtonVariant::Ghost,
            small: true,
            onclick: move |_| theme.toggle(),
            "{label}"
        }
    }
}

#[component]
fn SignOut() -> Element {
    let auth = marea_auth::use_auth();
    rsx! {
        Button {
            variant: ButtonVariant::Outline,
            small: true,
            onclick: move |_| auth.logout(),
            "Sign out"
        }
    }
}

#[component]
fn Gallery() -> Element {
    rsx! {
        div { class: "page",
            TopBar {
                title: "Component gallery",
                actions: rsx! { ThemeToggle {} },
            }
            div { style: "padding: 16px; display: flex; flex-direction: column; gap: 16px;",
                ScreenHeader {
                    eyebrow: "marea-ui",
                    title: "Everything themable",
                    subtitle: "Swap the token file and all of this reskins.",
                }

                SectionHeader { title: "Buttons" }
                Card { pad: CardPad::Md,
                    div { style: "display:flex;flex-wrap:wrap;gap:8px;",
                        Button { "Primary" }
                        Button { variant: ButtonVariant::Secondary, "Secondary" }
                        Button { variant: ButtonVariant::Soft, "Soft" }
                        Button { variant: ButtonVariant::Ghost, "Ghost" }
                        Button { variant: ButtonVariant::Outline, "Outline" }
                        Button { variant: ButtonVariant::Danger, "Danger" }
                        Button { small: true, "Small" }
                        Button { disabled: true, "Disabled" }
                    }
                }

                SectionHeader { title: "Pills" }
                Card { pad: CardPad::Md,
                    div { style: "display:flex;flex-wrap:wrap;gap:8px;",
                        Pill { "Neutral" }
                        Pill { tone: PillTone::Primary, "Primary" }
                        Pill { tone: PillTone::Accent, "Accent" }
                        Pill { tone: PillTone::Success, "Success" }
                        Pill { tone: PillTone::Warning, "Warning" }
                        Pill { tone: PillTone::Danger, "Danger" }
                        Pill { tone: PillTone::Ghost, "Ghost" }
                    }
                }

                SectionHeader { title: "Rows & lists" }
                Card { pad: CardPad::Md,
                    Row {
                        icon: rsx! { Avatar { name: "Pablo Vazquez", size: AvatarSize::Sm } },
                        title: "Pablo Vazquez",
                        subtitle: "pablo@almares.es",
                        trailing: rsx! { Pill { tone: PillTone::Success, "online" } },
                        onclick: move |_| {},
                    }
                    Row {
                        title: "Plain row",
                        subtitle: "No icon, not interactive",
                    }
                    Divider {}
                    InfoRow { label: "Version", value: "0.1.0" }
                    InfoRow { label: "Crates", value: "auth · sync · ui" }
                }

                SectionHeader { title: "States" }
                Card { pad: CardPad::Md,
                    Eyebrow { "Loading" }
                    LoadingSkeleton { lines: 3 }
                    Divider {}
                    EmptyState {
                        title: "Nothing here yet",
                        description: "This is the shared empty state. The icon slot takes any element.",
                        action: rsx! { Button { small: true, "Do something" } },
                    }
                }
            }
        }
    }
}

#[component]
fn Forms() -> Element {
    let mut name = use_signal(String::new);
    let mut agreed = use_signal(|| false);
    let toasts = use_toasts();
    rsx! {
        div { class: "page",
            TopBar { title: "Forms & feedback" }
            div { style: "padding: 16px; display: flex; flex-direction: column; gap: 16px;",
                Card { pad: CardPad::Lg,
                    div { style: "display:flex;flex-direction:column;gap:12px;",
                        Input {
                            label: "Name",
                            placeholder: "Your name",
                            oninput: move |e: FormEvent| name.set(e.value()),
                        }
                        Input {
                            label: "With an error",
                            error: "This field is having a bad day.",
                            placeholder: "Anything",
                        }
                        Checkbox {
                            label: "I agree to be showcased",
                            checked: agreed(),
                            onchange: move |_| agreed.set(!agreed()),
                        }
                        div { style: "display:flex;gap:8px;",
                            Button {
                                onclick: move |_| toasts.success(format!("Saved, {}!", name())),
                                "Success toast"
                            }
                            Button {
                                variant: ButtonVariant::Danger,
                                onclick: move |_| toasts.error("Something broke (on purpose)."),
                                "Error toast"
                            }
                            Button {
                                variant: ButtonVariant::Secondary,
                                onclick: move |_| toasts.info("Just so you know."),
                                "Info toast"
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Every UI-kit addition, wired the way an app would wire it: a validated
/// form driving `use_ui_action`, a confirm-before-delete flow, persisted
/// settings, overlays and the small controls.
#[component]
fn Kit() -> Element {
    // Validated form.
    let email = use_form_field(
        "",
        vec![
            Validator::required("Email is required"),
            Validator::email("That doesn't look like an email"),
        ],
    );
    let bio = use_form_field("", vec![Validator::max_len(140, "Keep it under 140")]);
    let mut role = use_signal(String::new);
    let form = use_form([email, bio]);

    // Async action: a fake 1 s save that fails when the email says so.
    let save = use_ui_action(move |addr: String| async move {
        sleep_ms(1000).await;
        if addr.starts_with("fail") {
            Err(format!("Server rejected {addr}"))
        } else {
            Ok(())
        }
    })
    .with_success("Profile saved");

    // Confirm-before-delete.
    let mut confirm_open = use_signal(|| false);
    let delete = use_ui_action(move |_: ()| async move {
        sleep_ms(800).await;
        confirm_open.set(false);
        Ok::<(), String>(())
    })
    .with_success("Deleted");

    // Persisted settings (survive a restart).
    let mut compact = use_persisted("marea_showcase.compact", || false);
    let mut view = use_persisted("marea_showcase.view", || "list".to_string());

    // Overlays + small controls.
    let mut modal_open = use_signal(|| false);
    let mut sheet_open = use_signal(|| false);
    let mut query = use_signal(String::new);
    let fruits = ["Apple", "Banana", "Cherry", "Grape", "Mango", "Orange"];
    let matches: Vec<&str> = fruits
        .iter()
        .copied()
        .filter(|f| f.to_lowercase().contains(&query().to_lowercase()))
        .collect();
    let now = marea_ui::now_unix_secs();

    let roles = vec![
        ("dev".to_string(), "Developer".to_string()),
        ("design".to_string(), "Designer".to_string()),
        ("pm".to_string(), "Product".to_string()),
    ];
    let views = vec![
        ("list".to_string(), "List".to_string()),
        ("grid".to_string(), "Grid".to_string()),
        ("map".to_string(), "Map".to_string()),
    ];

    rsx! {
        div { class: "page",
            TopBar { title: "UI kit" }
            div { style: "padding: 16px; display: flex; flex-direction: column; gap: 16px;",
                SectionHeader { title: "Validated form + async action" }
                Card { pad: CardPad::Lg,
                    div { style: "display:flex;flex-direction:column;gap:12px;",
                        Field {
                            label: "Email",
                            hint: "Type an address starting with \"fail\" to see an error toast.",
                            error: email.error(),
                            required: true,
                            Input {
                                r#type: "email",
                                value: email.value(),
                                oninput: email.oninput(),
                                onblur: email.onblur(),
                            }
                        }
                        Field { label: "Role",
                            Select {
                                options: roles,
                                value: role(),
                                placeholder: "Choose one…",
                                onchange: move |v| role.set(v),
                            }
                        }
                        Field { label: "Bio", hint: "Up to 140 characters.", error: bio.error(),
                            TextArea {
                                value: bio.value(),
                                oninput: bio.on_text(),
                                onblur: bio.onblur(),
                            }
                        }
                        div { style: "display:flex;gap:8px;align-items:center;",
                            Button {
                                disabled: save.pending(),
                                onclick: move |_| {
                                    if form.submit() {
                                        save.call(email.value());
                                    }
                                },
                                if save.pending() {
                                    Spinner { size: SpinnerSize::Sm, label: "Saving" }
                                    " Saving…"
                                } else {
                                    "Save profile"
                                }
                            }
                            Button {
                                variant: ButtonVariant::Ghost,
                                disabled: !form.dirty(),
                                onclick: move |_| form.reset(),
                                "Reset"
                            }
                        }
                    }
                }

                SectionHeader { title: "Confirm dialog" }
                Card { pad: CardPad::Md,
                    Button {
                        variant: ButtonVariant::Danger,
                        onclick: move |_| confirm_open.set(true),
                        "Delete something"
                    }
                }

                SectionHeader { title: "Persisted settings" }
                Card { pad: CardPad::Md,
                    div { style: "display:flex;flex-direction:column;gap:12px;",
                        Switch {
                            checked: compact(),
                            label: "Compact mode (persisted)",
                            onchange: move |v| compact.set(v),
                        }
                        SegmentedControl {
                            options: views,
                            value: view(),
                            aria_label: "View",
                            onchange: move |v| view.set(v),
                        }
                    }
                }

                SectionHeader { title: "Search" }
                Card { pad: CardPad::Md,
                    SearchInput {
                        value: query(),
                        placeholder: "Filter fruit",
                        oninput: move |v| query.set(v),
                    }
                    for f in matches {
                        Row { key: "{f}", title: "{f}" }
                    }
                }

                SectionHeader { title: "Overlays, spinner, badges" }
                Card { pad: CardPad::Md,
                    div { style: "display:flex;flex-wrap:wrap;gap:12px;align-items:center;",
                        Button { variant: ButtonVariant::Secondary, onclick: move |_| modal_open.set(true), "Open modal" }
                        Button { variant: ButtonVariant::Secondary, onclick: move |_| sheet_open.set(true), "Open sheet" }
                        Spinner {}
                        Spinner { size: SpinnerSize::Lg }
                        CountBadge { count: 3, label: "3 unread" }
                        CountBadge { count: 250 }
                        CountBadge { dot: true }
                    }
                }

                SectionHeader { title: "Relative time" }
                Card { pad: CardPad::Md,
                    for (label, ago) in [("30 s", 30), ("5 min", 300), ("3 h", 10_800), ("30 h", 108_000), ("10 d", 864_000)] {
                        InfoRow {
                            key: "{label}",
                            label: "{label}",
                            value: format!("{} · {}", relative_time_tag("en", now - ago, now), relative_time_tag("es", now - ago, now)),
                        }
                    }
                }
            }

            ConfirmDialog {
                open: confirm_open(),
                title: "Delete this item?",
                message: "This cannot be undone.",
                confirm_label: "Delete",
                destructive: true,
                pending: delete.pending(),
                on_confirm: move |_| delete.call(()),
                on_cancel: move |_| confirm_open.set(false),
            }
            Modal {
                open: modal_open(),
                on_close: move |_| modal_open.set(false),
                title: "A modal",
                footer: rsx! {
                    Button { onclick: move |_| modal_open.set(false), "Done" }
                },
                p { "Escape or a click on the backdrop closes it." }
            }
            Sheet {
                open: sheet_open(),
                on_close: move |_| sheet_open.set(false),
                title: "A bottom sheet",
                Row { title: "Share", onclick: move |_| sheet_open.set(false) }
                Row { title: "Duplicate", onclick: move |_| sheet_open.set(false) }
            }
        }
    }
}

/// Cross-target sleep for the fake saves (tokio isn't on wasm).
async fn sleep_ms(ms: u32) {
    #[cfg(not(target_arch = "wasm32"))]
    tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
}

#[component]
fn SettingsPage() -> Element {
    let auth = marea_auth::use_auth();
    let email = auth
        .session
        .read()
        .as_ref()
        .map(|s| s.email.clone())
        .unwrap_or_default();
    rsx! {
        div { class: "page",
            TopBar { title: "Settings" }
            div { style: "padding: 16px; display: flex; flex-direction: column; gap: 16px;",
                Card { pad: CardPad::Md,
                    InfoRow { label: "Signed in as", value: "{email}" }
                    InfoRow { label: "PocketBase", value: "admin.almares.es" }
                }
                Card { pad: CardPad::Md,
                    div { style: "display:flex;gap:8px;",
                        ThemeToggle {}
                        SignOut {}
                    }
                }
            }
        }
    }
}

// ── Pairing demo ─────────────────────────────────────────────────────────────

static PAIRING: marea_auth::PairingConfig = marea_auth::PairingConfig {
    url_scheme: "mareashowcase",
    mailbox_collection: "pairing_mailboxes",
    ttl_secs: 300,
};

/// Renders the pairing screen in every state, plus the scan overlay.
///
/// A **render demo, not a live pairing**: the QR below encodes a throwaway key
/// that no phone is waiting on. A real handoff needs two devices running the
/// *same* app — the sealed payload carries that app's session and PSK, so
/// pairing across apps is meaningless even though they share a PocketBase.
/// The live driver is `marea_ui::pairing::PairScreen`, and it only exists on
/// the web build.
#[component]
fn PairingDemo() -> Element {
    use marea_ui::pairing::{PairScreenView, PairState};

    // Generated once so the QR doesn't churn on every state change.
    let keys = use_hook(marea_auth::WebPairingKeys::generate);
    let code = use_hook(marea_auth::generate_code);
    let payload = marea_auth::pair_url(&PAIRING, &code, &keys.pubkey_b64());

    let mut state = use_signal(|| PairState::Waiting);
    let mut scanning = use_signal(|| false);
    // Hooks run at the component top, never inside a handler.
    let toasts = use_toasts();

    let states = [
        ("Creating", PairState::Creating),
        ("Waiting", PairState::Waiting),
        ("Decrypting", PairState::Decrypting),
        ("Success", PairState::Success),
        ("Expired", PairState::Expired),
        ("Failed", PairState::Failed),
    ];

    rsx! {
        div { class: "page",
            TopBar { title: "Pairing" }
            div { style: "padding: 16px; display: flex; flex-direction: column; gap: 16px;",
                Card { pad: CardPad::Md,
                    Eyebrow { "Render demo" }
                    p { style: "margin:8px 0 12px;",
                        "This draws every state of the pairing screen. It is not a live pairing — no phone is waiting on this code, and pairing only ever works between two devices running the same app."
                    }
                    div { style: "display:flex;flex-wrap:wrap;gap:8px;",
                        for (label, s) in states {
                            Button {
                                small: true,
                                variant: if state() == s { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                onclick: move |_| state.set(s),
                                "{label}"
                            }
                        }
                        Button {
                            small: true,
                            variant: ButtonVariant::Outline,
                            onclick: move |_| scanning.set(true),
                            "Open scanner"
                        }
                    }
                }

                PairScreenView {
                    state: state(),
                    payload,
                    code,
                    brand: "marea showcase".to_string(),
                    logo: rsx! { WaveLogo {} },
                    error: if state() == PairState::Failed {
                        Some("Couldn't start pairing: connection refused".to_string())
                    } else {
                        None
                    },
                }
            }

            if scanning() {
                marea_ui::scanner::QrScanOverlay {
                    title: "Scan a pairing code".to_string(),
                    hint: "Point the camera at the code on the other screen".to_string(),
                    on_close: move |_| scanning.set(false),
                    on_detect: move |scanned: String| {
                        scanning.set(false);
                        toasts.info(format!("Scanned: {scanned}"));
                    },
                }
            }
        }
    }
}

// ── currentColor SVG icons ───────────────────────────────────────────────────

#[component]
fn WaveLogo() -> Element {
    rsx! {
        svg {
            width: "48", height: "48", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round",
            path { d: "M2 12c2.5-3 5-3 7.5 0s5 3 7.5 0 3.5-2 5 0M2 17c2.5-3 5-3 7.5 0s5 3 7.5 0 3.5-2 5 0M2 7c2.5-3 5-3 7.5 0s5 3 7.5 0 3.5-2 5 0" }
        }
    }
}

#[component]
fn GridIcon() -> Element {
    rsx! {
        svg {
            width: "22", height: "22", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round",
            rect { x: "3", y: "3", width: "7", height: "7", rx: "1.5" }
            rect { x: "14", y: "3", width: "7", height: "7", rx: "1.5" }
            rect { x: "3", y: "14", width: "7", height: "7", rx: "1.5" }
            rect { x: "14", y: "14", width: "7", height: "7", rx: "1.5" }
        }
    }
}

#[component]
fn InputIcon() -> Element {
    rsx! {
        svg {
            width: "22", height: "22", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round",
            rect { x: "3", y: "7", width: "18", height: "10", rx: "2" }
            path { d: "M7 12h.01" }
        }
    }
}

#[component]
fn LayersIcon() -> Element {
    rsx! {
        svg {
            width: "22", height: "22", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round", stroke_linejoin: "round",
            path { d: "M12 3l9 5-9 5-9-5 9-5zM3 13l9 5 9-5M3 17.5l9 5 9-5" }
        }
    }
}

#[component]
fn QrIcon() -> Element {
    rsx! {
        svg {
            width: "22", height: "22", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round",
            rect { x: "3", y: "3", width: "7", height: "7", rx: "1.5" }
            rect { x: "3", y: "14", width: "7", height: "7", rx: "1.5" }
            rect { x: "14", y: "3", width: "7", height: "7", rx: "1.5" }
            path { d: "M14 14h3v3h-3zM20 14v3M14 20h3M20 20h1" }
        }
    }
}

#[component]
fn GearIcon() -> Element {
    rsx! {
        svg {
            width: "22", height: "22", view_box: "0 0 24 24", fill: "none",
            stroke: "currentColor", stroke_width: "1.8", stroke_linecap: "round",
            circle { cx: "12", cy: "12", r: "3" }
            path { d: "M12 2v3m0 14v3M4.9 4.9l2.1 2.1m10 10l2.1 2.1M2 12h3m14 0h3M4.9 19.1l2.1-2.1m10-10l2.1-2.1" }
        }
    }
}
