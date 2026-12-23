//! The marea-ui component library.
//!
//! Every component emits only the semantic classes defined in
//! `assets/marea.css` — no utility classes, no inline styles (the sole
//! exception is [`LoadingSkeleton`]'s per-line widths, which are inherently
//! dynamic). Each component accepts an optional `class` prop appended after
//! its base classes so callers can attach app-specific hooks.

use dioxus::prelude::use_hook;

mod avatar;
mod badge;
mod button;
mod card;
mod checkbox;
mod choice;
mod dialog;
mod display;
mod feedback;
mod field;
mod header;
mod input;
mod pill;
mod row;
mod search;
mod spinner;
mod switch;
mod textarea;

pub use avatar::{Avatar, AvatarSize};
pub use badge::CountBadge;
pub use button::{Button, ButtonVariant, IconButton};
pub use card::{Card, CardPad};
pub use checkbox::Checkbox;
pub use choice::{SegmentedControl, Select};
pub use dialog::{ConfirmDialog, Modal, Sheet};
pub use display::{Divider, Eyebrow};
pub use feedback::{EmptyState, GatePending, LoadingSkeleton};
pub use field::{Field, FieldCtx, use_field_ctx};
pub use header::{ScreenHeader, SectionHeader, TopBar};
pub use input::Input;
pub use pill::{Pill, PillTone};
pub use row::{InfoRow, Row};
pub use search::SearchInput;
pub use spinner::{Spinner, SpinnerSize};
pub use switch::Switch;
pub use textarea::TextArea;

/// Append the caller-supplied `class` prop (if any) after the base classes.
pub(crate) fn merge_class(base: String, extra: Option<&String>) -> String {
    match extra {
        Some(c) if !c.is_empty() => format!("{base} {c}"),
        _ => base,
    }
}

/// A DOM id unique to this component instance, stable across re-renders
/// (`{prefix}-{n}`). Used to wire `aria-labelledby` / `aria-describedby`.
pub(crate) fn use_unique_id(prefix: &'static str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    use_hook(|| format!("{prefix}-{}", NEXT.fetch_add(1, Ordering::Relaxed)))
}
