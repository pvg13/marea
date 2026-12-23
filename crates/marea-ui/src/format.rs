//! Locale-aware display formatting that needs no date library.
//!
//! [`relative_time`] turns a pair of unix timestamps into "just now",
//! "5 min ago", "yesterday", "in 3 days"… in English or Spanish, keyed by
//! the app's [`Locale`] tag (anything starting `es` is Spanish; every other
//! tag falls back to English). [`now_unix_secs`] supplies "now" on every
//! target, wasm included.
//!
//! Day boundaries are elapsed-time buckets (24–48 h is "yesterday"), not
//! calendar days — there is no timezone here. Show an absolute date when
//! the distinction matters.

use crate::i18n::Locale;

/// Current unix time in seconds. `Date.now()` on wasm32 (where
/// `SystemTime::now` panics), the system clock elsewhere.
pub fn now_unix_secs() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0) as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

/// How long ago (or until) `then` is, seen from `now` (both unix seconds),
/// in `locale`'s language.
pub fn relative_time<L: Locale>(locale: L, then: i64, now: i64) -> String {
    relative_time_tag(locale.as_tag(), then, now)
}

/// [`relative_time`] for `then` against the current clock.
pub fn relative_time_now<L: Locale>(locale: L, then: i64) -> String {
    relative_time(locale, then, now_unix_secs())
}

/// [`relative_time`] keyed by a raw language tag (`"en"`, `"es"`,
/// `"es-ES"`…).
pub fn relative_time_tag(tag: &str, then: i64, now: i64) -> String {
    let lang = if tag.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("es")) {
        Lang::Es
    } else {
        Lang::En
    };
    let diff = now.saturating_sub(then);
    let future = diff < 0;
    let secs = diff.unsigned_abs();
    render(lang, future, bucket(secs))
}

#[derive(Clone, Copy)]
enum Lang {
    En,
    Es,
}

#[derive(Debug, PartialEq)]
enum Bucket {
    Now,
    Minutes(u64),
    Hours(u64),
    OneDay,
    Days(u64),
    Weeks(u64),
    Months(u64),
    Years(u64),
}

const MIN: u64 = 60;
const HOUR: u64 = 60 * MIN;
const DAY: u64 = 24 * HOUR;

fn bucket(secs: u64) -> Bucket {
    match secs {
        s if s < 45 => Bucket::Now,
        s if s < HOUR => Bucket::Minutes((s + 30) / MIN).max_minutes(),
        s if s < DAY => Bucket::Hours(s / HOUR),
        s if s < 2 * DAY => Bucket::OneDay,
        s if s < 7 * DAY => Bucket::Days(s / DAY),
        s if s < 30 * DAY => Bucket::Weeks(s / (7 * DAY)),
        s if s < 365 * DAY => Bucket::Months((s / (30 * DAY)).max(1)),
        s => Bucket::Years(s / (365 * DAY)),
    }
}

impl Bucket {
    /// 59.5+ minutes rounds to 60 — still say "59 min", hours start at 60.
    fn max_minutes(self) -> Self {
        match self {
            Bucket::Minutes(m) => Bucket::Minutes(m.clamp(1, 59)),
            b => b,
        }
    }
}

fn render(lang: Lang, future: bool, b: Bucket) -> String {
    use Bucket::*;
    match lang {
        Lang::En => {
            let span = match b {
                Now => return "just now".into(),
                OneDay => return if future { "tomorrow" } else { "yesterday" }.into(),
                Minutes(n) => format!("{n} min"),
                Hours(n) => plural_en(n, "hour"),
                Days(n) => plural_en(n, "day"),
                Weeks(n) => plural_en(n, "week"),
                Months(n) => plural_en(n, "month"),
                Years(n) => plural_en(n, "year"),
            };
            if future {
                format!("in {span}")
            } else {
                format!("{span} ago")
            }
        }
        Lang::Es => {
            let span = match b {
                Now => return "ahora mismo".into(),
                OneDay => return if future { "mañana" } else { "ayer" }.into(),
                Minutes(n) => format!("{n} min"),
                Hours(n) => plural_es(n, "hora", "horas"),
                Days(n) => plural_es(n, "día", "días"),
                Weeks(n) => plural_es(n, "semana", "semanas"),
                Months(n) => plural_es(n, "mes", "meses"),
                Years(n) => plural_es(n, "año", "años"),
            };
            if future {
                format!("en {span}")
            } else {
                format!("hace {span}")
            }
        }
    }
}

fn plural_en(n: u64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit}")
    } else {
        format!("{n} {unit}s")
    }
}

fn plural_es(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn en(ago: i64) -> String {
        relative_time_tag("en", NOW - ago, NOW)
    }
    fn es(ago: i64) -> String {
        relative_time_tag("es", NOW - ago, NOW)
    }

    #[test]
    fn english_past() {
        assert_eq!(en(0), "just now");
        assert_eq!(en(44), "just now");
        assert_eq!(en(45), "1 min ago");
        assert_eq!(en(5 * 60), "5 min ago");
        assert_eq!(en(3599), "59 min ago");
        assert_eq!(en(3600), "1 hour ago");
        assert_eq!(en(5 * 3600), "5 hours ago");
        assert_eq!(en(30 * 3600), "yesterday");
        assert_eq!(en(3 * 86_400), "3 days ago");
        assert_eq!(en(7 * 86_400), "1 week ago");
        assert_eq!(en(20 * 86_400), "2 weeks ago");
        assert_eq!(en(30 * 86_400), "1 month ago");
        assert_eq!(en(200 * 86_400), "6 months ago");
        assert_eq!(en(365 * 86_400), "1 year ago");
        assert_eq!(en(800 * 86_400), "2 years ago");
    }

    #[test]
    fn english_future() {
        assert_eq!(en(-10), "just now");
        assert_eq!(en(-5 * 60), "in 5 min");
        assert_eq!(en(-30 * 3600), "tomorrow");
        assert_eq!(en(-3 * 86_400), "in 3 days");
    }

    #[test]
    fn spanish() {
        assert_eq!(es(10), "ahora mismo");
        assert_eq!(es(5 * 60), "hace 5 min");
        assert_eq!(es(3600), "hace 1 hora");
        assert_eq!(es(2 * 3600), "hace 2 horas");
        assert_eq!(es(30 * 3600), "ayer");
        assert_eq!(es(-30 * 3600), "mañana");
        assert_eq!(es(4 * 86_400), "hace 4 días");
        assert_eq!(es(60 * 86_400), "hace 2 meses");
        assert_eq!(es(400 * 86_400), "hace 1 año");
        assert_eq!(es(-3 * 86_400), "en 3 días");
    }

    #[test]
    fn tag_matching() {
        assert_eq!(relative_time_tag("es-ES", NOW - 10, NOW), "ahora mismo");
        assert_eq!(relative_time_tag("ES", NOW - 10, NOW), "ahora mismo");
        assert_eq!(relative_time_tag("fr", NOW - 10, NOW), "just now");
        assert_eq!(relative_time_tag("", NOW - 10, NOW), "just now");
    }

    #[test]
    fn via_locale_trait() {
        #[derive(Clone, Copy, PartialEq, Default)]
        struct Es;
        impl Locale for Es {
            fn as_tag(&self) -> &'static str {
                "es"
            }
            fn from_tag(_: &str) -> Option<Self> {
                Some(Es)
            }
        }
        assert_eq!(relative_time(Es, NOW - 120, NOW), "hace 2 min");
    }

    #[test]
    fn clock_is_sane() {
        assert!(now_unix_secs() > 1_700_000_000);
    }
}
