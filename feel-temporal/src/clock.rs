//! # Clock
//!
//! Source of the current date and time used by FEEL temporal values
//! (`now()`, `today()`, and time zone offsets resolved for "today").
//!
//! By default the system clock is used. A host can pin the clock to a fixed instant
//! for the duration of an evaluation using [with_now]. This makes evaluation deterministic,
//! which is required e.g. when a workflow engine replays a step and expects identical results.

use chrono::{DateTime, FixedOffset, Local};
use std::cell::Cell;

thread_local! {
  /// Instant the clock is pinned to on the current thread, if any.
  static PINNED_NOW: Cell<Option<DateTime<FixedOffset>>> = const { Cell::new(None) };
}

/// Returns the current date and time: the pinned instant (see [with_now]) when set,
/// otherwise the current date and time of the system clock in the local time zone.
pub fn now() -> DateTime<FixedOffset> {
  PINNED_NOW.with(|pinned| pinned.get()).unwrap_or_else(|| Local::now().fixed_offset())
}

/// Evaluates `f` with the clock pinned to the instant `now` on the current thread.
///
/// Every FEEL evaluation performed by `f` on this thread observes `now` as the current
/// date and time, e.g. FEEL `now()` returns `now` and FEEL `today()` returns its date.
/// The previous state of the clock is restored when `f` returns (or panics), so calls can be nested.
///
/// # Example
///
/// ```
/// use dsntk_feel_temporal::{with_now, FeelDate};
///
/// let instant = chrono::DateTime::parse_from_rfc3339("2024-02-29T12:30:00+01:00").unwrap();
/// let today = with_now(instant, FeelDate::today);
/// assert_eq!("2024-02-29", today.to_string());
/// ```
pub fn with_now<R>(now: DateTime<FixedOffset>, f: impl FnOnce() -> R) -> R {
  /// Restores the previous state of the clock when dropped.
  struct Restore(Option<DateTime<FixedOffset>>);

  impl Drop for Restore {
    fn drop(&mut self) {
      PINNED_NOW.with(|pinned| pinned.set(self.0));
    }
  }

  let _restore = Restore(PINNED_NOW.with(|pinned| pinned.replace(Some(now))));
  f()
}
