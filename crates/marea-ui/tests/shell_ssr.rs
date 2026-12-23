//! SSR structure tests for the shell-layer pieces that don't need a router.

use dioxus::prelude::*;
use marea_auth::{AuthConfig, provide_auth_state};

static TEST_AUTH: AuthConfig = AuthConfig {
    pocketbase_url: "http://localhost:8090",
    psk_domain: b"test.psk.v1|",
    session_storage_key: "test_session",
};

/// AppShell persists the session via dioxus-sdk-storage, which needs a data
/// dir before first access — and accepts it only once per process.
fn storage_dir() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let dir = std::env::temp_dir().join(format!("marea-ui-shell-ssr-{}", std::process::id()));
        dioxus_sdk_storage::set_directory(dir);
    });
}

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[component]
fn LoginFixture() -> Element {
    // LoginScreen reads AuthState from context; provide it with an
    // in-memory (non-persistent) session signal.
    let session = use_signal(|| None);
    provide_auth_state(&TEST_AUTH, session);
    rsx! {
        marea_ui::LoginScreen {
            title: "Welcome to TestApp",
            subtitle: "Log in to sync.",
            logo: rsx! { span { "LOGO" } },
        }
    }
}

#[test]
fn login_screen_renders_branded_structure() {
    let html = render(LoginFixture);
    assert!(html.contains("auth-screen"), "{html}");
    assert!(html.contains("auth-screen__logo") && html.contains("LOGO"));
    assert!(html.contains("Welcome to TestApp"));
    assert!(html.contains("Log in to sync."));
    assert!(html.contains(r#"type="email""#));
    assert!(html.contains(r#"type="password""#));
    assert!(html.contains("btn-primary"));
    assert!(
        html.contains("Create account"),
        "register enabled by default"
    );
    assert!(!html.contains("error-banner"), "no error initially");
}

#[component]
fn LoginNoRegisterFixture() -> Element {
    let session = use_signal(|| None);
    provide_auth_state(&TEST_AUTH, session);
    rsx! {
        marea_ui::LoginScreen { allow_register: false }
    }
}

#[test]
fn login_screen_can_hide_register() {
    let html = render(LoginNoRegisterFixture);
    assert!(!html.contains("Create account"));
}

#[component]
fn ShellFixture() -> Element {
    rsx! {
        marea_ui::AppShell {
            auth: &TEST_AUTH,
            phone_frame: true,
            div { "AUTHED CONTENT" }
        }
    }
}

#[test]
fn app_shell_unauthenticated_shows_login_in_phone_frame() {
    storage_dir();

    // No persisted session in the test environment → login screen. The
    // phone-frame wrapper and toast host must be present either way.
    let html = render(ShellFixture);
    assert!(html.contains("app-frame--phone"), "{html}");
    assert!(html.contains("toast-host"));
    assert!(html.contains("auth-screen"));
    assert!(!html.contains("AUTHED CONTENT"));
}

// ── account switch ───────────────────────────────────────────────────────

static SWITCH_AUTH: AuthConfig = AuthConfig {
    pocketbase_url: "http://localhost:8090",
    psk_domain: b"test.psk.v1|",
    session_storage_key: "test_session_switch",
};

static PROBE_MOUNTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    static SESSION: std::cell::Cell<Option<Signal<Option<marea_auth::AuthSession>>>> =
        const { std::cell::Cell::new(None) };
}

/// Rendered as the login slot, only to hand the test AppShell's session
/// signal.
#[component]
fn GrabSession() -> Element {
    let auth = marea_auth::use_auth();
    SESSION.with(|s| s.set(Some(auth.session)));
    rsx! { "LOGIN" }
}

/// Counts its mounts: per-user state lives in components like this one.
#[component]
fn Probe() -> Element {
    use_hook(|| PROBE_MOUNTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    let auth = marea_auth::use_auth();
    let uid = auth.session.read().as_ref().map(|s| s.user_id.clone());
    rsx! { "PROBE {uid:?}" }
}

#[component]
fn SwitchFixture() -> Element {
    rsx! {
        marea_ui::AppShell {
            auth: &SWITCH_AUTH,
            login: rsx! { GrabSession {} },
            Probe {}
        }
    }
}

fn session(uid: &str) -> Option<marea_auth::AuthSession> {
    Some(marea_auth::AuthSession {
        user_id: uid.into(),
        email: format!("{uid}@example.com"),
        token: "t".into(),
        psk: "p".into(),
    })
}

#[test]
fn app_shell_remounts_the_authed_subtree_on_account_switch() {
    storage_dir();
    // A signed-in AppShell starts its session-refresh loop, which (like every
    // native marea app) runs on Tokio. The SSR harness has no runtime of its
    // own, so provide one for the spawned task to start on.
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _guard = rt.enter();

    let mut dom = VirtualDom::new(SwitchFixture);
    dom.rebuild_in_place();
    let sig = SESSION.with(|s| s.get()).expect("login slot rendered");

    let set = |dom: &mut VirtualDom, uid: &str| {
        dom.in_runtime(|| {
            let mut sig = sig;
            sig.set(session(uid));
        });
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        dioxus_ssr::render(dom)
    };

    let html = set(&mut dom, "alice");
    assert!(html.contains("PROBE"), "{html}");
    assert_eq!(PROBE_MOUNTS.load(std::sync::atomic::Ordering::SeqCst), 1);

    let html = set(&mut dom, "bob");
    assert!(html.contains("bob"), "{html}");
    assert_eq!(
        PROBE_MOUNTS.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "switching accounts must remount the authed subtree"
    );
}
