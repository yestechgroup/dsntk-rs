//! Implementation of the `FEEL` number type.
//!
//! The decimal floating-point arithmetic is provided by one of two backends:
//!
//! - the **Intel(R) Decimal Floating-Point Math Library** (via `dfp-number-sys`),
//!   used by default on native targets,
//! - a pure-Rust implementation, used on `wasm32` targets
//!   and on native targets when the `pure-rust` feature is enabled.

#[macro_use]
extern crate dsntk_macros;

mod dfp_number;
mod errors;

#[cfg(any(test, feature = "pure-rust", target_arch = "wasm32"))]
#[cfg_attr(not(any(feature = "pure-rust", target_arch = "wasm32")), allow(dead_code))]
mod rust_dfp;

#[cfg(test)]
mod tests;

/// Decimal floating-point backend used by [FeelNumber].
mod backend {
  #[cfg(not(any(feature = "pure-rust", target_arch = "wasm32")))]
  pub use dfp_number_sys::{bid128_000::*, *};

  #[cfg(any(feature = "pure-rust", target_arch = "wasm32"))]
  pub use crate::rust_dfp::*;
}

pub use dfp_number::FeelNumber;

/// Name of the decimal floating-point backend used by [FeelNumber]: `"intel"` or `"rust"`.
///
/// Both backends implement IEEE 754-2008 decimal128 arithmetic and give identical results
/// for arithmetic, rounding, comparison and conversions. The pure-Rust backend computes
/// `exp`, `ln` and power correctly rounded, while the Intel library may differ
/// in the last digit(s) of these results.
#[cfg(not(any(feature = "pure-rust", target_arch = "wasm32")))]
pub const BACKEND: &str = "intel";

/// Name of the decimal floating-point backend used by [FeelNumber]: `"intel"` or `"rust"`.
///
/// Both backends implement IEEE 754-2008 decimal128 arithmetic and give identical results
/// for arithmetic, rounding, comparison and conversions. The pure-Rust backend computes
/// `exp`, `ln` and power correctly rounded, while the Intel library may differ
/// in the last digit(s) of these results.
#[cfg(any(feature = "pure-rust", target_arch = "wasm32"))]
pub const BACKEND: &str = "rust";
