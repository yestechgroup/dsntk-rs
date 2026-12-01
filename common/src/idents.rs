//! # Identifier generator

use std::sync::atomic::{AtomicU64, Ordering};

/// Counter used to generate unique identifiers.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Returns a new identifier, unique within the current process.
///
/// The identifier is shaped like a UUID (36 characters, lowercase hex digits
/// separated by hyphens), but is generated deterministically from a process-wide
/// counter, so no source of randomness is required. This keeps the crate
/// buildable for targets like `wasm32-unknown-unknown` and makes generated
/// identifiers reproducible.
///
/// # Example
///
/// The string should be 36 characters long.
///
/// ```
/// use dsntk_common::gen_id;
///
/// assert_eq!(36, gen_id().len());
/// assert_ne!(gen_id(), gen_id());
/// ```
pub fn gen_id() -> String {
  let n = NEXT_ID.fetch_add(1, Ordering::Relaxed);
  format!("00000000-0000-4000-8000-{:012x}", n & 0xFFFF_FFFF_FFFF)
}
