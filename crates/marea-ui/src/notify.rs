//! Local scheduled reminders (`local-notify` feature).
//!
//! A reminder here is a notification **the device posts to itself**, at a time
//! the app asked for, with nothing on the network. It is the opposite end of
//! the problem from [`crate::push`]: a push token exists so a *server* can
//! reach the device, and everything in this module exists so an app that has
//! no server can still reach the person.
//!
//! That distinction is the reason this is a separate capability rather than a
//! corner of the push one. An app whose data never leaves the household — see
//! marea's own consumers — can use every line of this and still have nothing
//! to send anywhere.
//!
//! # The shape of the API
//!
//! One call, [`replace_all`], which arms exactly the set it is given and
//! forgets everything armed before it. The caller owns the schedule; this
//! module owns the arming. That makes the call idempotent, which is what lets
//! an app recompute its reminders on every launch and after every edit without
//! keeping a diff, and it removes the failure mode where the OS holds an alarm
//! for a chore that was deleted a week ago.
//!
//! ```ignore
//! use marea_ui::notify::{Reminder, replace_all};
//!
//! replace_all(&[Reminder {
//!     id: "chore:abc123:2026-09-22".into(),
//!     at_epoch_ms: 1_758_528_000_000,
//!     title: "Poner una lavadora".into(),
//!     body: "Tiéndela esta mañana y estará seca esta tarde".into(),
//!     deeplink: "roommates://chore/abc123".into(),
//! }])?;
//! ```
//!
//! # What it does on each platform
//!
//! **Android** — `AlarmManager.setAndAllowWhileIdle` per reminder, posted by a
//! broadcast receiver, persisted so a reboot does not lose them. The alarms are
//! deliberately **inexact**: exact ones need `SCHEDULE_EXACT_ALARM` /
//! `USE_EXACT_ALARM`, which Play restricts to alarm clocks and calendars. A
//! reminder that arrives at 09:04 instead of 09:00 is the same reminder; an app
//! rejected from the store is not. The Kotlin half ships with this crate and
//! reaches the app through `#[manganis::ffi]`, so enabling the feature is the
//! whole integration — no file to copy, no manifest entry to add.
//!
//! **Everywhere else** — inert. Every function returns `Ok` and logs, so a
//! screen can call it unconditionally. iOS wants `UNUserNotificationCenter` and
//! is deliberately not faked here: a call that silently does nothing on a
//! platform that *could* have done something is worse than one that is
//! documented not to exist yet.
//!
//! # What it is not
//!
//! Not a scheduler. It arms a list of instants and posts what it was given;
//! everything about *which* instants — recurrence, quiet hours, what the copy
//! says — belongs to the app, where it can be tested without a device.

use serde::{Deserialize, Serialize};

/// One notification to post at one instant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    /// Stable key for this reminder. Arming the same id twice replaces the
    /// first, so an id that encodes *what* and *when* — rather than a fresh
    /// uuid — is what makes [`replace_all`] idempotent across launches.
    pub id: String,
    /// When to post, in milliseconds since the Unix epoch, UTC.
    ///
    /// Epoch milliseconds rather than a `DateTime` on purpose: it is what the
    /// platform layer needs, and it keeps a date-time library out of a
    /// framework crate that would otherwise have to agree with every app's.
    #[serde(rename = "at")]
    pub at_epoch_ms: i64,
    pub title: String,
    pub body: String,
    /// Opaque URL the app routes when the notification is tapped. Empty just
    /// opens the app.
    pub deeplink: String,
}

/// Why a set of reminders could not be armed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotifyError {
    /// The platform bridge could not be reached — no JVM, no Android context,
    /// or the Kotlin half is missing because the feature was enabled without
    /// a rebuild.
    Unavailable(String),
}

impl std::fmt::Display for NotifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NotifyError::Unavailable(why) => write!(f, "reminders unavailable: {why}"),
        }
    }
}

impl std::error::Error for NotifyError {}

/// Serialise a set for the platform layer.
///
/// Split out from [`replace_all`] so the payload can be tested on every
/// target, including the ones where arming does nothing. It is also the part
/// that has to be right: a chore's title is a person's own words, and a
/// hand-rolled JSON string would break on the first apostrophe.
pub(crate) fn payload(items: &[Reminder]) -> String {
    serde_json::to_string(items).unwrap_or_else(|_| "[]".to_string())
}

/// Arm exactly these reminders, replacing every one armed before.
///
/// Reminders already in the past are dropped rather than fired: a phone that
/// spent the morning off should not wake up to a burst of notifications about
/// moments that have passed.
pub fn replace_all(items: &[Reminder]) -> Result<(), NotifyError> {
    imp::replace_all(items)
}

/// Forget every reminder this app armed.
pub fn cancel_all() -> Result<(), NotifyError> {
    imp::cancel_all()
}

/// Whether this build can schedule a reminder at all.
///
/// Distinct from [`can_post`], and the distinction is the difference between
/// two sentences a person reads: *"reminders only work on the phone"*, which
/// is a fact about the build and nothing anyone can act on, and *"notifications
/// are switched off for this app"*, which is a setting they can go and change.
/// Collapsing the two is how someone ends up being told to fix something that
/// does not exist on their platform.
pub const fn supported() -> bool {
    cfg!(target_os = "android")
}

/// Whether the OS will actually show what this module posts.
///
/// `false` when the person declined the notification permission, **or** turned
/// the app's notifications off in system settings afterwards — two independent
/// switches, either of which drops a notification silently, and this answers
/// for both. A screen offering reminders should ask before promising one
/// rather than arming something that will never appear.
pub fn can_post() -> bool {
    imp::can_post()
}

/// Ask the person for permission to post notifications.
///
/// Returns whether a prompt was actually raised. `false` means there was
/// nothing to ask — already granted, a platform with no such permission, or an
/// Android that has stopped showing the prompt because it was refused twice —
/// and a screen should keep saying where the setting lives rather than treating
/// `false` as a refusal.
///
/// Worth calling even though [`can_post`] exists: on Android 13+ the
/// permission is **only** grantable through this prompt, so an app that never
/// asks is an app whose reminders never work for anybody who installs it.
pub fn request_permission() -> bool {
    imp::request_permission()
}

#[cfg(target_os = "android")]
mod imp {
    use super::{NotifyError, Reminder, payload};
    use jni::objects::{JClass, JObject, JValue};

    const CLASS: &str = "dev.dioxus.main.MareaReminders";

    /// Run `f` with an attached JNI environment, the app's `Context`, and the
    /// `MareaReminders` class.
    ///
    /// The class is resolved through the **Context's own classloader** rather
    /// than with `FindClass`. `FindClass` on a thread Rust created resolves
    /// against the system classloader, which cannot see app classes, and fails
    /// with a `ClassNotFoundException` that surfaces only as "Java exception
    /// was thrown" — the same trap WaveSyncDB's notification helper documents.
    fn with_class<F>(f: F) -> Result<(), NotifyError>
    where
        F: FnOnce(&mut jni::JNIEnv, &JClass, &JObject) -> Result<(), jni::errors::Error>,
    {
        // `android_context()` **panics** when the context has not been
        // installed yet — `.expect("android context was not initialized")`,
        // not a null one to check. A screen that asks whether it may post
        // notifications can plausibly render before the activity glue has run,
        // and "not ready yet" is a state rather than a reason to take the
        // process down. Defensive: this has not been observed in the wild,
        // and the guard is here because the failure it prevents is a crash
        // rather than a wrong answer.
        let Ok(ctx) = std::panic::catch_unwind(ndk_context::android_context) else {
            return Err(NotifyError::Unavailable(
                "the Android context is not installed yet".into(),
            ));
        };
        if ctx.vm().is_null() || ctx.context().is_null() {
            return Err(NotifyError::Unavailable("no Android context".into()));
        }
        // SAFETY: `ndk_context` hands out the process's real JavaVM and the
        // Activity's Context, both valid for the life of the process.
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }
            .map_err(|e| NotifyError::Unavailable(e.to_string()))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| NotifyError::Unavailable(e.to_string()))?;
        let context = unsafe { JObject::from_raw(ctx.context().cast()) };

        /// Which step failed, so the error names the class when it is the
        /// class that is missing.
        enum Fail {
            Resolve(jni::errors::Error),
            Call(jni::errors::Error),
        }
        impl From<jni::errors::Error> for Fail {
            fn from(e: jni::errors::Error) -> Self {
                Fail::Call(e)
            }
        }

        // A local frame frees the loader, class and string references when
        // it pops. This thread stays attached for the life of the process, so
        // without it every call leaked a handful of local refs.
        let out = env.with_local_frame(16, |env| -> Result<(), Fail> {
            let resolved = (|| -> Result<JClass, jni::errors::Error> {
                let loader = env
                    .call_method(&context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
                    .l()?;
                let name = env.new_string(CLASS)?;
                let class = env
                    .call_method(
                        &loader,
                        "loadClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        &[JValue::Object(&name)],
                    )?
                    .l()?;
                Ok(JClass::from(class))
            })()
            .map_err(Fail::Resolve)?;
            f(env, &resolved, &context).map_err(Fail::Call)
        });

        // jni-rs reports a thrown Java exception as `Err(JavaException)` but
        // leaves it *pending*. The next JNI call on this thread — from wry,
        // WaveSyncDB, or the next `can_post()` — then runs with an exception
        // pending, which CheckJNI aborts on and release builds leave undefined.
        // The expected case (the Kotlin half missing → ClassNotFoundException)
        // hit this every time.
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }

        out.map_err(|e| match e {
            Fail::Resolve(e) => NotifyError::Unavailable(format!("{CLASS}: {e}")),
            Fail::Call(e) => NotifyError::Unavailable(e.to_string()),
        })
    }

    pub(super) fn replace_all(items: &[Reminder]) -> Result<(), NotifyError> {
        let json = payload(items);
        with_class(|env, class, context| {
            let json = env.new_string(&json)?;
            env.call_static_method(
                class,
                "replaceAll",
                "(Landroid/content/Context;Ljava/lang/String;)V",
                &[JValue::Object(context), JValue::Object(&json)],
            )?;
            Ok(())
        })
    }

    pub(super) fn cancel_all() -> Result<(), NotifyError> {
        with_class(|env, class, context| {
            env.call_static_method(
                class,
                "cancelAll",
                "(Landroid/content/Context;)V",
                &[JValue::Object(context)],
            )?;
            Ok(())
        })
    }

    pub(super) fn can_post() -> bool {
        call_bool("canPost")
    }

    pub(super) fn request_permission() -> bool {
        call_bool("requestPermission")
    }

    /// Call a `static boolean f(Context)` on the Kotlin half.
    ///
    /// `false` on any failure, which is the safe direction for both callers:
    /// "cannot post" and "nothing was asked" are the answers that make a
    /// screen tell the truth rather than promise something.
    fn call_bool(method: &str) -> bool {
        let mut answer = false;
        let _ = with_class(|env, class, context| {
            answer = env
                .call_static_method(
                    class,
                    method,
                    "(Landroid/content/Context;)Z",
                    &[JValue::Object(context)],
                )?
                .z()?;
            Ok(())
        });
        answer
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    use super::{NotifyError, Reminder, payload};

    /// Serialises the set and logs it, which is not busywork: it is the only
    /// way to see what an app *would* arm while developing on desktop, where
    /// the dev loop actually is, and it keeps the payload on every platform's
    /// compile path rather than only Android's.
    pub(super) fn replace_all(items: &[Reminder]) -> Result<(), NotifyError> {
        log::debug!(
            "local-notify: this platform arms nothing; {} reminder(s) would have been: {}",
            items.len(),
            payload(items)
        );
        Ok(())
    }

    pub(super) fn cancel_all() -> Result<(), NotifyError> {
        Ok(())
    }

    /// `false`, and deliberately not `true`: a screen that asks this is
    /// deciding whether to promise someone a notification, and on a platform
    /// that cannot post one the honest answer is no.
    pub(super) fn can_post() -> bool {
        false
    }

    /// Nothing to ask for where nothing can be posted.
    pub(super) fn request_permission() -> bool {
        false
    }
}

// Bundles the Kotlin half (MareaReminders, the two receivers, and the manifest
// entries they need) as a Gradle submodule. dx reads it out of the compiled
// binary's symbol table, so an app that enables `local-notify` gets all of it
// without copying a file — the same mechanism WaveSyncDB ships its FCM service
// with.
#[cfg(all(target_os = "android", feature = "local-notify"))]
#[manganis::ffi("src/android")]
unsafe extern "Kotlin" {}

#[cfg(test)]
mod tests {
    use super::*;

    fn reminder(id: &str, at: i64) -> Reminder {
        Reminder {
            id: id.to_string(),
            at_epoch_ms: at,
            title: "Poner una lavadora".to_string(),
            body: "Tiéndela esta mañana".to_string(),
            deeplink: "roommates://chore/abc".to_string(),
        }
    }

    /// The Kotlin half reads `at`, not `at_epoch_ms`. They are one contract
    /// across two languages and nothing but this test holds them together.
    #[test]
    fn the_payload_uses_the_field_names_the_kotlin_half_reads() {
        let json = payload(&[reminder("a", 1_758_528_000_000)]);
        for key in ["\"id\"", "\"at\"", "\"title\"", "\"body\"", "\"deeplink\""] {
            assert!(json.contains(key), "{key} missing from {json}");
        }
        assert!(
            !json.contains("at_epoch_ms"),
            "the Rust field name leaked into the payload: {json}"
        );
    }

    /// A chore's title is a person's own words. Hand-rolling this JSON is the
    /// obvious shortcut and it breaks on the first quotation mark.
    #[test]
    fn a_title_with_quotes_in_it_survives_the_trip() {
        let mut awkward = reminder("b", 1);
        awkward.title = "Fregar los \"platos\" del almuerzo".to_string();
        awkward.body = "Línea 1\nLínea 2".to_string();

        let json = payload(&[awkward.clone()]);
        let back: Vec<Reminder> = serde_json::from_str(&json).expect("valid JSON");

        assert_eq!(back, vec![awkward]);
    }

    #[test]
    fn an_empty_set_is_an_empty_array_rather_than_nothing() {
        assert_eq!(payload(&[]), "[]");
    }

    /// A platform that cannot schedule must not report that it merely lacks
    /// permission — the two produce different copy, and only one of them is
    /// something a person can do anything about.
    #[test]
    fn a_platform_that_cannot_schedule_can_never_post() {
        if !supported() {
            assert!(!can_post());
        }
    }
}
