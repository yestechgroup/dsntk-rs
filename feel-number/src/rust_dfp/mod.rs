//! # Pure-Rust decimal floating-point backend
//!
//! Implementation of the IEEE 754-2008 **decimal128** arithmetic used by [FeelNumber](crate::FeelNumber),
//! written entirely in Rust, so that FEEL numbers work on targets where the
//! Intel(R) Decimal Floating-Point Math Library (wrapped by `dfp-number-sys`)
//! cannot be built, e.g. `wasm32-unknown-unknown`.
//!
//! The public items mirror the names and signatures of the `dfp-number-sys` bindings,
//! so the FEEL number implementation is shared by both backends unchanged.
//!
//! Values keep their cohort (coefficient and exponent are not normalized),
//! all operations round to 34 significant digits, and exponents are limited
//! to the decimal128 range, exactly like the Intel library.
//! Transcendental functions (`exp`, `log`, `pow`) are correctly rounded.

mod math;

pub use math::{bid128_exp, bid128_log, bid128_pow, bid128_sqrt};

use num_bigint::BigUint;
use num_traits::{ToPrimitive, Zero};
use std::cmp::Ordering;

/// Type of exception flags.
pub type ExcFlags = u32;

/// Type of rounding mode.
pub type RndMode = u32;

/// Signed integer type returned by some functions.
pub type Signed = i32;

/// No exceptions.
pub const EXE_CLEAR: u32 = 0;
/// Invalid operation exception.
pub const EXE_INVALID: u32 = 1;
/// Division by zero exception.
pub const EXE_ZERO_DIVIDE: u32 = 4;

/// Round to nearest, ties to even.
pub const RND_NEAREST_EVEN: u32 = 0;
/// Round toward negative infinity.
pub const RND_DOWNWARD: u32 = 1;
/// Round toward positive infinity.
pub const RND_UPWARD: u32 = 2;
/// Round toward zero.
pub const RND_TOWARD_ZERO: u32 = 3;
/// Round to nearest, ties away from zero.
pub const RND_NEAREST_AWAY: u32 = 4;

/// Number of significant digits of decimal128.
const PRECISION: i64 = 34;

/// Maximum exponent of the coefficient.
const EXP_MAX: i64 = 6111;

/// Minimum exponent of the coefficient.
const EXP_MIN: i64 = -6176;

/// Kind of decimal floating-point value.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Kind {
  Finite,
  Infinite,
  QuietNaN,
  SignalingNaN,
}

/// 128-bit decimal floating-point number.
///
/// The value of a finite number is `(-1)^neg * coeff * 10^exp`,
/// where `coeff < 10^34` and `EXP_MIN <= exp <= EXP_MAX`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct BID128 {
  kind: Kind,
  neg: bool,
  coeff: u128,
  exp: i32,
}

/// Creates a finite value (the arguments must be within the valid range).
const fn finite(neg: bool, coeff: u128, exp: i32) -> BID128 {
  BID128 {
    kind: Kind::Finite,
    neg,
    coeff,
    exp,
  }
}

/// Creates an infinity.
const fn infinity(neg: bool) -> BID128 {
  BID128 {
    kind: Kind::Infinite,
    neg,
    coeff: 0,
    exp: 0,
  }
}

/// Creates a quiet NaN.
const fn nan(neg: bool) -> BID128 {
  BID128 {
    kind: Kind::QuietNaN,
    neg,
    coeff: 0,
    exp: 0,
  }
}

/// Positive infinity.
pub const BID128_INF: BID128 = infinity(false);
/// Zero.
pub const BID128_ZERO: BID128 = finite(false, 0, 0);
/// One.
pub const BID128_ONE: BID128 = finite(false, 1, 0);
/// Minus one.
pub const BID128_MINUS_ONE: BID128 = finite(true, 1, 0);
/// Two.
pub const BID128_TWO: BID128 = finite(false, 2, 0);
/// One tenth.
pub const BID128_ONE_TENTH: BID128 = finite(false, 1, -1);
/// One billion.
pub const BID128_BILLION: BID128 = finite(false, 1_000_000_000, 0);

impl BID128 {
  fn is_nan(&self) -> bool {
    matches!(self.kind, Kind::QuietNaN | Kind::SignalingNaN)
  }

  fn is_inf(&self) -> bool {
    self.kind == Kind::Infinite
  }

  fn is_fin(&self) -> bool {
    self.kind == Kind::Finite
  }

  fn is_zero_value(&self) -> bool {
    self.is_fin() && self.coeff == 0
  }

  /// Position of the most significant digit (only for non-zero finite values).
  fn msd(&self) -> i64 {
    self.exp as i64 + digits(self.coeff) - 1
  }
}

//--------------------------------------------------------------------------------------------------
// Powers of ten and digit counting
//--------------------------------------------------------------------------------------------------

/// Powers of ten that fit into `u128`.
const POW10: [u128; 39] = {
  let mut table = [1_u128; 39];
  let mut i = 1;
  while i < 39 {
    table[i] = table[i - 1] * 10;
    i += 1;
  }
  table
};

/// Returns the number of decimal digits of `n` (zero has one digit).
fn digits(n: u128) -> i64 {
  let mut d = 1;
  while d < 39 && n >= POW10[d] {
    d += 1;
  }
  d as i64
}

/// Returns `10^n` as a big unsigned integer.
fn pow10_big(n: u64) -> BigUint {
  BigUint::from(10_u32).pow(n as u32)
}

/// Returns the number of decimal digits of `n` (zero has one digit).
fn digits_big(n: &BigUint) -> i64 {
  let bits = n.bits();
  if bits <= 127 {
    return digits(n.to_u128().unwrap());
  }
  // a number having `bits` bits has either `lower` or `lower + 1` decimal digits
  let lower = ((bits - 1) as f64 * std::f64::consts::LOG10_2) as u64 + 1;
  if *n >= pow10_big(lower) {
    lower as i64 + 1
  } else {
    lower as i64
  }
}

//--------------------------------------------------------------------------------------------------
// Rounding
//--------------------------------------------------------------------------------------------------

/// Returns `true` when the quotient must be incremented by one unit in the last place.
///
/// `half` compares the discarded part with one half of the unit in the last place,
/// `inexact` tells whether the discarded part is non-zero.
fn round_increment(neg: bool, odd: bool, half: Ordering, inexact: bool, mode: RndMode) -> bool {
  if !inexact {
    return false;
  }
  match mode {
    RND_NEAREST_EVEN => half == Ordering::Greater || (half == Ordering::Equal && odd),
    RND_NEAREST_AWAY => half != Ordering::Less,
    RND_DOWNWARD => neg,
    RND_UPWARD => !neg,
    _ => false,
  }
}

/// Divides `c` by `10^k` (k >= 1), returns the quotient and the rounding information
/// about the discarded digits. `sticky` tells that the exact value has non-zero digits below `c`.
fn split(c: u128, k: i64, sticky: bool) -> (u128, Ordering, bool) {
  debug_assert!(k >= 1);
  if k > 38 {
    // all digits are discarded, and they are less than one half
    return (0, Ordering::Less, c != 0 || sticky);
  }
  let p = POW10[k as usize];
  let (q, r) = (c / p, c % p);
  let mut half = r.cmp(&(p / 2));
  if half == Ordering::Equal && sticky {
    half = Ordering::Greater;
  }
  (q, half, r != 0 || sticky)
}

/// Same as [split] for big unsigned integers, the quotient must fit into `u128`.
fn split_big(c: &BigUint, k: i64, sticky: bool) -> (u128, Ordering, bool) {
  debug_assert!(k >= 1);
  if k > digits_big(c) {
    return (0, Ordering::Less, !c.is_zero() || sticky);
  }
  let p = pow10_big(k as u64);
  let q = c / &p;
  let r = c % &p;
  let mut half = (&r * 2_u32).cmp(&p);
  if half == Ordering::Equal && sticky {
    half = Ordering::Greater;
  }
  (q.to_u128().expect("quotient must fit into u128"), half, !r.is_zero() || sticky)
}

/// Rounds the exact value `(-1)^neg * c * 10^exp` to the decimal128 format.
///
/// `sticky` tells that the exact value has non-zero digits below the last digit of `c`;
/// in that case `c` must have more than 34 digits (so at least one digit is discarded).
pub(crate) fn round_u128(neg: bool, c: u128, exp: i64, sticky: bool, mode: RndMode) -> BID128 {
  let k = (digits(c) - PRECISION).max(EXP_MIN - exp).max(0);
  if k == 0 {
    debug_assert!(!sticky);
    return pack(neg, c, exp);
  }
  let (q, half, inexact) = split(c, k, sticky);
  finish(neg, q, exp + k, half, inexact, mode)
}

/// Same as [round_u128] for big coefficients.
pub(crate) fn round_big(neg: bool, c: BigUint, exp: i64, sticky: bool, mode: RndMode) -> BID128 {
  if c.bits() <= 127 {
    return round_u128(neg, c.to_u128().unwrap(), exp, sticky, mode);
  }
  let k = (digits_big(&c) - PRECISION).max(EXP_MIN - exp).max(0);
  let (q, half, inexact) = split_big(&c, k, sticky);
  finish(neg, q, exp + k, half, inexact, mode)
}

/// Applies the rounding increment and packs the result.
fn finish(neg: bool, mut q: u128, mut exp: i64, half: Ordering, inexact: bool, mode: RndMode) -> BID128 {
  if round_increment(neg, q & 1 == 1, half, inexact, mode) {
    q += 1;
    if q == POW10[PRECISION as usize] {
      q = POW10[PRECISION as usize - 1];
      exp += 1;
    }
  }
  pack(neg, q, exp)
}

/// Packs a coefficient having at most 34 digits and an exponent not less than the minimum exponent,
/// handles exponents greater than the maximum (clamping or overflow).
fn pack(neg: bool, c: u128, exp: i64) -> BID128 {
  debug_assert!(exp >= EXP_MIN);
  if exp > EXP_MAX {
    if c == 0 {
      return finite(neg, 0, EXP_MAX as i32);
    }
    let pad = exp - EXP_MAX;
    if digits(c) + pad <= PRECISION {
      return finite(neg, c * POW10[pad as usize], EXP_MAX as i32);
    }
    return infinity(neg);
  }
  finite(neg, c, exp as i32)
}

/// Returns the quiet NaN resulting from NaN operand(s).
fn propagate_nan(x: BID128, y: BID128, flags: &mut ExcFlags) -> BID128 {
  if x.kind == Kind::SignalingNaN || y.kind == Kind::SignalingNaN {
    *flags |= EXE_INVALID;
  }
  if x.is_nan() {
    nan(x.neg)
  } else {
    nan(y.neg)
  }
}

/// Returns the result of an invalid operation.
fn invalid(flags: &mut ExcFlags) -> BID128 {
  *flags |= EXE_INVALID;
  nan(false)
}

//--------------------------------------------------------------------------------------------------
// Conversions
//--------------------------------------------------------------------------------------------------

/// Converts 32-bit signed integer to 128-bit decimal floating-point number.
pub fn bid128_from_int32(x: i32) -> BID128 {
  finite(x < 0, x.unsigned_abs() as u128, 0)
}

/// Converts 64-bit signed integer to 128-bit decimal floating-point number.
pub fn bid128_from_int64(x: i64) -> BID128 {
  finite(x < 0, x.unsigned_abs() as u128, 0)
}

/// Converts 32-bit unsigned integer to 128-bit decimal floating-point number.
pub fn bid128_from_uint32(x: u32) -> BID128 {
  finite(false, x as u128, 0)
}

/// Converts 64-bit unsigned integer to 128-bit decimal floating-point number.
pub fn bid128_from_uint64(x: u64) -> BID128 {
  finite(false, x as u128, 0)
}

/// Truncates the value toward zero, returns the sign and the magnitude,
/// or `None` when the value is not finite or the magnitude does not fit into `u128`.
fn truncate(x: BID128) -> Option<(bool, u128)> {
  if !x.is_fin() {
    return None;
  }
  if x.coeff == 0 {
    return Some((x.neg, 0));
  }
  if x.exp >= 0 {
    if x.exp > 38 {
      return None;
    }
    x.coeff.checked_mul(POW10[x.exp as usize]).map(|m| (x.neg, m))
  } else if -x.exp > 38 {
    Some((x.neg, 0))
  } else {
    Some((x.neg, x.coeff / POW10[(-x.exp) as usize]))
  }
}

/// Converts the truncated value to a signed integer within `min..=max`.
fn to_signed(x: BID128, max: u128, flags: &mut ExcFlags) -> Option<i128> {
  match truncate(x) {
    Some((true, m)) if m <= max + 1 => Some(-(m as i128)),
    Some((false, m)) if m <= max => Some(m as i128),
    _ => {
      *flags |= EXE_INVALID;
      None
    }
  }
}

/// Converts the truncated value to an unsigned integer within `0..=max`.
fn to_unsigned(x: BID128, max: u128, flags: &mut ExcFlags) -> Option<u128> {
  match truncate(x) {
    Some((_, 0)) => Some(0),
    Some((false, m)) if m <= max => Some(m),
    _ => {
      *flags |= EXE_INVALID;
      None
    }
  }
}

/// Converts to 32-bit signed integer, rounding toward zero.
pub fn bid128_to_int32_int(x: BID128, flags: &mut ExcFlags) -> i32 {
  to_signed(x, i32::MAX as u128, flags).map(|n| n as i32).unwrap_or(i32::MIN)
}

/// Converts to 64-bit signed integer, rounding toward zero.
pub fn bid128_to_int64_int(x: BID128, flags: &mut ExcFlags) -> i64 {
  to_signed(x, i64::MAX as u128, flags).map(|n| n as i64).unwrap_or(i64::MIN)
}

/// Converts to 32-bit unsigned integer, rounding toward zero.
pub fn bid128_to_uint32_int(x: BID128, flags: &mut ExcFlags) -> u32 {
  to_unsigned(x, u32::MAX as u128, flags).map(|n| n as u32).unwrap_or(0x8000_0000)
}

/// Converts to 64-bit unsigned integer, rounding toward zero.
pub fn bid128_to_uint64_int(x: BID128, flags: &mut ExcFlags) -> u64 {
  to_unsigned(x, u64::MAX as u128, flags).map(|n| n as u64).unwrap_or(0x8000_0000_0000_0000)
}

/// Converts a decimal floating-point value to its string representation,
/// e.g. `+5050E-2`, `-0E+0`, `+Inf`, `+NaN`.
pub fn bid128_to_string(x: BID128, _flags: &mut ExcFlags) -> String {
  let sign = if x.neg { '-' } else { '+' };
  match x.kind {
    Kind::Finite => {
      let exp_sign = if x.exp < 0 { '-' } else { '+' };
      format!("{sign}{}E{exp_sign}{}", x.coeff, x.exp.unsigned_abs())
    }
    Kind::Infinite => format!("{sign}Inf"),
    Kind::QuietNaN => format!("{sign}NaN"),
    Kind::SignalingNaN => format!("{sign}SNaN"),
  }
}

/// Converts a decimal string to a 128-bit decimal floating-point number.
///
/// Accepted syntax (leading whitespace is skipped):
/// `[+|-] ( digits [. digits] | . digits ) [(e|E) [+|-] digits]`, or `inf`, `infinity`, `nan`, `snan`
/// (case-insensitive). Invalid strings are converted to NaN.
pub fn bid128_from_string(s: &str, round: RndMode, _flags: &mut ExcFlags) -> BID128 {
  let bytes = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b').as_bytes();
  let mut pos = 0;
  let mut neg = false;
  if let Some(&b) = bytes.first() {
    if b == b'+' || b == b'-' {
      neg = b == b'-';
      pos = 1;
    }
  }
  let rest = &bytes[pos..];
  if rest.eq_ignore_ascii_case(b"inf") || rest.eq_ignore_ascii_case(b"infinity") {
    return infinity(neg);
  }
  if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case(b"nan") {
    return nan(neg);
  }
  if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(b"snan") {
    return BID128 {
      kind: Kind::SignalingNaN,
      neg,
      coeff: 0,
      exp: 0,
    };
  }
  // coefficient
  let mut coeff_digits: Vec<u8> = vec![];
  let mut frac_len: i64 = 0;
  let mut seen_point = false;
  let mut seen_digit = false;
  while pos < bytes.len() {
    match bytes[pos] {
      b @ b'0'..=b'9' => {
        seen_digit = true;
        if !(coeff_digits.is_empty() && b == b'0') {
          coeff_digits.push(b);
        }
        if seen_point {
          frac_len += 1;
        }
      }
      b'.' if !seen_point => seen_point = true,
      _ => break,
    }
    pos += 1;
  }
  if !seen_digit && !seen_point {
    return nan(neg);
  }
  // exponent
  let mut exponent: i64 = 0;
  if pos < bytes.len() {
    if bytes[pos] != b'e' && bytes[pos] != b'E' {
      return nan(neg);
    }
    pos += 1;
    let mut exp_neg = false;
    if pos < bytes.len() && (bytes[pos] == b'+' || bytes[pos] == b'-') {
      exp_neg = bytes[pos] == b'-';
      pos += 1;
    }
    let start = pos;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
      exponent = (exponent * 10 + (bytes[pos] - b'0') as i64).min(1_000_000_000);
      pos += 1;
    }
    if pos == start {
      return nan(neg);
    }
    if exp_neg {
      exponent = -exponent;
    }
  }
  let exp = exponent - frac_len;
  if coeff_digits.len() <= 38 {
    let c = coeff_digits.iter().fold(0_u128, |acc, d| acc * 10 + (d - b'0') as u128);
    round_u128(neg, c, exp, false, round)
  } else {
    let c = BigUint::parse_bytes(&coeff_digits, 10).unwrap_or_default();
    round_big(neg, c, exp, false, round)
  }
}

//--------------------------------------------------------------------------------------------------
// Classification and sign
//--------------------------------------------------------------------------------------------------

/// Returns `true` when the value is finite.
pub fn bid128_is_finite(x: BID128) -> bool {
  x.is_fin()
}

/// Returns `true` when the value is zero (of any sign and exponent).
pub fn bid128_is_zero(x: BID128) -> bool {
  x.is_zero_value()
}

/// Returns `true` when the sign bit is set.
pub fn bid128_is_signed(x: BID128) -> bool {
  x.neg
}

/// Returns the value with the inverted sign.
pub fn bid128_negate(x: BID128) -> BID128 {
  BID128 { neg: !x.neg, ..x }
}

/// Returns the absolute value.
pub fn bid128_abs(x: BID128, _flags: &mut ExcFlags) -> BID128 {
  BID128 { neg: false, ..x }
}

//--------------------------------------------------------------------------------------------------
// Comparison
//--------------------------------------------------------------------------------------------------

/// Compares the magnitudes of non-zero finite values.
fn cmp_magnitude(x: &BID128, y: &BID128) -> Ordering {
  match x.msd().cmp(&y.msd()) {
    Ordering::Equal => {
      // both coefficients padded to 34 digits fit into u128
      let a = x.coeff * POW10[(PRECISION - digits(x.coeff)) as usize];
      let b = y.coeff * POW10[(PRECISION - digits(y.coeff)) as usize];
      a.cmp(&b)
    }
    other => other,
  }
}

/// Compares two values numerically, returns `None` when any of them is NaN.
fn compare(x: BID128, y: BID128) -> Option<Ordering> {
  if x.is_nan() || y.is_nan() {
    return None;
  }
  // signum: -2 = -Inf, -1 = negative, 0 = zero, 1 = positive, 2 = +Inf
  let class = |v: &BID128| -> i8 {
    let s = if v.is_inf() {
      2
    } else if v.coeff == 0 {
      0
    } else {
      1
    };
    if v.neg {
      -s
    } else {
      s
    }
  };
  let (cx, cy) = (class(&x), class(&y));
  if cx != cy || cx.abs() != 1 {
    return Some(cx.cmp(&cy));
  }
  let ordering = cmp_magnitude(&x, &y);
  Some(if x.neg { ordering.reverse() } else { ordering })
}

/// Returns `true` when `x == y`.
pub fn bid128_quiet_equal(x: BID128, y: BID128, _flags: &mut ExcFlags) -> bool {
  compare(x, y) == Some(Ordering::Equal)
}

/// Returns `true` when `x > y`.
pub fn bid128_quiet_greater(x: BID128, y: BID128, _flags: &mut ExcFlags) -> bool {
  compare(x, y) == Some(Ordering::Greater)
}

/// Returns `true` when `x >= y`.
pub fn bid128_quiet_greater_equal(x: BID128, y: BID128, _flags: &mut ExcFlags) -> bool {
  matches!(compare(x, y), Some(Ordering::Greater | Ordering::Equal))
}

/// Returns `true` when `x < y`.
pub fn bid128_quiet_less(x: BID128, y: BID128, _flags: &mut ExcFlags) -> bool {
  compare(x, y) == Some(Ordering::Less)
}

/// Returns `true` when `x <= y`.
pub fn bid128_quiet_less_equal(x: BID128, y: BID128, _flags: &mut ExcFlags) -> bool {
  matches!(compare(x, y), Some(Ordering::Less | Ordering::Equal))
}

//--------------------------------------------------------------------------------------------------
// Arithmetic
//--------------------------------------------------------------------------------------------------

/// Aligned operand used in addition.
struct Operand {
  neg: bool,
  coeff: u128,
  exp: i64,
}

/// Returns `x + y`.
pub fn bid128_add(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  match (x.is_inf(), y.is_inf()) {
    (true, true) if x.neg != y.neg => return invalid(flags),
    (true, _) => return x,
    (_, true) => return y,
    _ => {}
  }
  let exp_min = x.exp.min(y.exp) as i64;
  if x.coeff == 0 && y.coeff == 0 {
    let neg = if round == RND_DOWNWARD { x.neg || y.neg } else { x.neg && y.neg };
    return finite(neg, 0, exp_min as i32);
  }
  let mut a = Operand {
    neg: x.neg,
    coeff: x.coeff,
    exp: x.exp as i64,
  };
  let mut b = Operand {
    neg: y.neg,
    coeff: y.coeff,
    exp: y.exp as i64,
  };
  let mut exp_min = exp_min;
  if a.coeff != 0 && b.coeff != 0 {
    // When one operand is far below the precision of the other, it influences only the rounding
    // (as a sticky digit), so it is replaced by a small value having the same effect.
    let (msd_a, msd_b) = (x.msd(), y.msd());
    if msd_b < msd_a - 37 {
      b = Operand {
        neg: b.neg,
        coeff: 1,
        exp: msd_a - 38,
      };
    } else if msd_a < msd_b - 37 {
      a = Operand {
        neg: a.neg,
        coeff: 1,
        exp: msd_b - 38,
      };
    }
    exp_min = a.exp.min(b.exp);
  }
  let shift_a = a.exp - exp_min;
  let shift_b = b.exp - exp_min;
  if a.coeff == 0 || b.coeff == 0 {
    // when one operand is zero, the result is the other operand aligned to the preferred exponent
    let (op, shift) = if a.coeff == 0 { (&b, shift_b) } else { (&a, shift_a) };
    return if digits(op.coeff) + shift <= 38 {
      round_u128(op.neg, op.coeff * POW10[shift as usize], exp_min, false, round)
    } else {
      round_big(op.neg, BigUint::from(op.coeff) * pow10_big(shift as u64), exp_min, false, round)
    };
  }
  if digits(a.coeff) + shift_a <= 38 && digits(b.coeff) + shift_b <= 38 {
    let va = a.coeff * POW10[shift_a as usize];
    let vb = b.coeff * POW10[shift_b as usize];
    if a.neg == b.neg {
      // the sum of two numbers below 10^38 fits into u128
      round_u128(a.neg, va + vb, exp_min, false, round)
    } else {
      match va.cmp(&vb) {
        Ordering::Greater => round_u128(a.neg, va - vb, exp_min, false, round),
        Ordering::Less => round_u128(b.neg, vb - va, exp_min, false, round),
        Ordering::Equal => finite(round == RND_DOWNWARD, 0, exp_min.max(EXP_MIN) as i32),
      }
    }
  } else {
    let va = BigUint::from(a.coeff) * pow10_big(shift_a as u64);
    let vb = BigUint::from(b.coeff) * pow10_big(shift_b as u64);
    if a.neg == b.neg {
      round_big(a.neg, va + vb, exp_min, false, round)
    } else {
      match va.cmp(&vb) {
        Ordering::Greater => round_big(a.neg, va - vb, exp_min, false, round),
        Ordering::Less => round_big(b.neg, vb - va, exp_min, false, round),
        Ordering::Equal => finite(round == RND_DOWNWARD, 0, exp_min.max(EXP_MIN) as i32),
      }
    }
  }
}

/// Returns `x - y`.
pub fn bid128_sub(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  bid128_add(x, bid128_negate(y), round, flags)
}

/// Returns `x * y`.
pub fn bid128_mul(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  let neg = x.neg != y.neg;
  if x.is_inf() || y.is_inf() {
    if x.is_zero_value() || y.is_zero_value() {
      return invalid(flags);
    }
    return infinity(neg);
  }
  let exp = x.exp as i64 + y.exp as i64;
  match x.coeff.checked_mul(y.coeff) {
    Some(c) => round_u128(neg, c, exp, false, round),
    None => round_big(neg, BigUint::from(x.coeff) * y.coeff, exp, false, round),
  }
}

/// Divides non-zero coefficients: `(a * 10^ea) / (b * 10^eb)`, the exact quotient is represented
/// with the exponent as close as possible to the preferred exponent `ea - eb`.
pub(crate) fn divide(neg: bool, a: &BigUint, ea: i64, b: &BigUint, eb: i64, round: RndMode) -> BID128 {
  let preferred = ea - eb;
  let shift = (PRECISION + 2 + digits_big(b) - digits_big(a)).max(0);
  let n = a * pow10_big(shift as u64);
  let mut q = &n / b;
  let r = &n % b;
  let mut exp = preferred - shift;
  if r.is_zero() {
    let ten = BigUint::from(10_u32);
    while exp < preferred && (&q % &ten).is_zero() {
      q /= &ten;
      exp += 1;
    }
    round_big(neg, q, exp, false, round)
  } else {
    round_big(neg, q, exp, true, round)
  }
}

/// Returns `x / y`.
pub fn bid128_div(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  let neg = x.neg != y.neg;
  match (x.is_inf(), y.is_inf()) {
    (true, true) => return invalid(flags),
    (true, false) => return infinity(neg),
    (false, true) => return finite(neg, 0, EXP_MIN as i32),
    _ => {}
  }
  if y.coeff == 0 {
    if x.coeff == 0 {
      return invalid(flags);
    }
    *flags |= EXE_ZERO_DIVIDE;
    return infinity(neg);
  }
  if x.coeff == 0 {
    let exp = (x.exp as i64 - y.exp as i64).clamp(EXP_MIN, EXP_MAX);
    return finite(neg, 0, exp as i32);
  }
  divide(neg, &BigUint::from(x.coeff), x.exp as i64, &BigUint::from(y.coeff), y.exp as i64, round)
}

/// Returns the IEEE remainder `x - y * n`, where `n` is the integer nearest to `x / y` (ties to even).
pub fn bid128_rem(x: BID128, y: BID128, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  if x.is_inf() || y.is_zero_value() {
    return invalid(flags);
  }
  if y.is_inf() {
    return x;
  }
  let exp = x.exp.min(y.exp) as i64;
  let a = BigUint::from(x.coeff) * pow10_big((x.exp as i64 - exp) as u64);
  let b = BigUint::from(y.coeff) * pow10_big((y.exp as i64 - exp) as u64);
  let n = &a / &b;
  let r = &a - &n * &b;
  let twice = &r * 2_u32;
  let (neg, r) = if twice > b || (twice == b && n.bit(0)) { (!x.neg, &b - r) } else { (x.neg, r) };
  round_big(neg, r, exp, false, RND_NEAREST_EVEN)
}

/// Returns `x` rounded to the exponent of `y`.
pub fn bid128_quantize(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  if x.is_inf() || y.is_inf() {
    return if x.is_inf() && y.is_inf() { x } else { invalid(flags) };
  }
  let (ex, ey) = (x.exp as i64, y.exp as i64);
  if ex >= ey {
    let shift = ex - ey;
    if x.coeff == 0 {
      return finite(x.neg, 0, y.exp);
    }
    if digits(x.coeff) + shift > PRECISION {
      return invalid(flags);
    }
    finite(x.neg, x.coeff * POW10[shift as usize], y.exp)
  } else {
    let (q, half, inexact) = split(x.coeff, ey - ex, false);
    let q = if round_increment(x.neg, q & 1 == 1, half, inexact, round) { q + 1 } else { q };
    if digits(q) > PRECISION {
      return invalid(flags);
    }
    finite(x.neg, q, y.exp)
  }
}

/// Returns `x * 10^n`.
pub fn bid128_scalbn(x: BID128, n: i32) -> BID128 {
  if !x.is_fin() {
    return if x.is_nan() { nan(x.neg) } else { x };
  }
  round_u128(x.neg, x.coeff, x.exp as i64 + n.clamp(-6176, 6144) as i64, false, RND_NEAREST_EVEN)
}

/// Returns the exponent of the most significant digit of `x`.
pub fn bid128_ilogb(x: BID128, flags: &mut ExcFlags) -> Signed {
  if x.is_inf() {
    *flags |= EXE_INVALID;
    return i32::MAX;
  }
  if x.is_nan() || x.coeff == 0 {
    *flags |= EXE_INVALID;
    return i32::MIN;
  }
  x.msd() as i32
}

/// Rounds the value to an integral value using the specified rounding mode.
fn round_integral(x: BID128, mode: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() {
    return propagate_nan(x, x, flags);
  }
  if x.is_inf() || x.exp >= 0 {
    return x;
  }
  let (q, half, inexact) = split(x.coeff, -x.exp as i64, false);
  let q = if round_increment(x.neg, q & 1 == 1, half, inexact, mode) { q + 1 } else { q };
  finite(x.neg, q, 0)
}

/// Rounds to integral value, ties away from zero.
pub fn bid128_round_integral_nearest_away(x: BID128, flags: &mut ExcFlags) -> BID128 {
  round_integral(x, RND_NEAREST_AWAY, flags)
}

/// Rounds to integral value toward negative infinity.
pub fn bid128_round_integral_negative(x: BID128, flags: &mut ExcFlags) -> BID128 {
  round_integral(x, RND_DOWNWARD, flags)
}

/// Rounds to integral value toward positive infinity.
pub fn bid128_round_integral_positive(x: BID128, flags: &mut ExcFlags) -> BID128 {
  round_integral(x, RND_UPWARD, flags)
}

/// Rounds to integral value toward zero.
pub fn bid128_round_integral_zero(x: BID128, flags: &mut ExcFlags) -> BID128 {
  round_integral(x, RND_TOWARD_ZERO, flags)
}
