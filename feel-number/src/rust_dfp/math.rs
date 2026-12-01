//! # Square root, exponential, natural logarithm and power functions
//!
//! The square root is computed exactly using integer square root.
//! The transcendental functions are evaluated using fixed-point arithmetic
//! on big integers with increasing working precision, until the rounded result
//! is guaranteed to be correctly rounded (Ziv's strategy).

use super::*;
use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed as _};

/// Initial working precision (number of fractional digits) of the fixed-point arithmetic.
const INITIAL_PRECISION: u64 = 50;

/// Maximum working precision, after reaching it the last approximation is rounded.
const MAX_PRECISION: u64 = 1600;

/// Additional digits used internally to keep the accumulated truncation errors negligible.
const GUARD: u64 = 12;

/// Magnitude of the argument of the exponential function, above which the result
/// certainly overflows (or underflows to zero for negative arguments).
const EXP_LIMIT: i64 = 15_000;

/// Maximum number of digits of an exact integer power computed directly.
const MAX_EXACT_POWER_DIGITS: f64 = 20_000.0;

/// Returns `10^n` as a big signed integer.
fn pow10_int(n: u64) -> BigInt {
  BigInt::from(pow10_big(n))
}

/// Returns `atanh(1/n)` in fixed-point representation with `p` fractional digits.
fn atanh_inv(n: u64, p: u64) -> BigInt {
  let n2 = BigInt::from(n * n);
  let mut power = pow10_int(p) / n; // 1/n^(2k+1)
  let mut sum = power.clone();
  let mut k = 1_u64;
  loop {
    power /= &n2;
    let term = &power / (2 * k + 1);
    if term.is_zero() {
      break;
    }
    sum += term;
    k += 1;
  }
  sum
}

/// Returns `ln(2)` in fixed-point representation with `p` fractional digits.
fn ln2(p: u64) -> BigInt {
  atanh_inv(3, p) * 2
}

/// Returns `ln(10)` in fixed-point representation with `p` fractional digits.
fn ln10(p: u64) -> BigInt {
  // ln(10) = 3 * ln(2) + ln(1.25), ln(1.25) = 2 * atanh(1/9)
  ln2(p) * 3 + atanh_inv(9, p) * 2
}

/// Returns the natural logarithm of `c * 10^e` (`c > 0`) in fixed-point representation
/// with `w` fractional digits; the absolute error is less than 3 units in the last place.
fn ln_fixed(c: &BigUint, e: i64, w: u64) -> BigInt {
  let p = w + GUARD;
  let one = pow10_int(p);
  let d = digits_big(c);
  // c * 10^e = m * 10^q, where 1 <= m < 10
  let q = e + d - 1;
  let mut m = if d - 1 <= p as i64 {
    BigInt::from(c * pow10_big(p - (d - 1) as u64))
  } else {
    BigInt::from(c / pow10_big((d - 1) as u64 - p))
  };
  // reduce m to the range [0.75, 1.5]
  let limit = &one * 3 / 2;
  let mut halvings = 0_u32;
  while m > limit {
    m /= 2;
    halvings += 1;
  }
  // ln(m) = 2 * atanh((m - 1) / (m + 1))
  let z = (&m - &one) * &one / (&m + &one);
  let z2 = &z * &z / &one;
  let mut power = z.clone();
  let mut sum = z;
  let mut k = 1_u64;
  loop {
    power = power * &z2 / &one;
    let term = &power / (2 * k + 1);
    if term.is_zero() {
      break;
    }
    sum += term;
    k += 1;
  }
  let result = sum * 2 + ln2(p) * halvings + ln10(p) * q;
  result / pow10_int(GUARD)
}

/// Approximation of a positive value: `(a ± err) * 10^exp`.
struct Approximation {
  a: BigUint,
  err: BigUint,
  exp: i64,
}

impl Approximation {
  /// Returns the rounded value when both ends of the error interval round to the same number.
  fn round(&self, neg: bool, mode: RndMode) -> Option<BID128> {
    if self.a <= self.err {
      return None;
    }
    let low = round_big(neg, &self.a - &self.err, self.exp, false, mode);
    let high = round_big(neg, &self.a + &self.err, self.exp, false, mode);
    (low == high).then_some(low)
  }
}

/// Returns `e^t`, where `t` is given in fixed-point representation with `w` fractional digits
/// and has an absolute error of at most `t_err` units in the last place. Requires `|t| < EXP_LIMIT`.
fn exp_fixed(t: &BigInt, t_err: u64, w: u64) -> Approximation {
  let p = w + GUARD;
  let one = pow10_int(p);
  let t = t * pow10_int(GUARD);
  let ln10 = ln10(p);
  // e^t = e^r * 10^n, where n = floor(t / ln(10)), 0 <= r < ln(10)
  let (n, r) = div_floor(&t, &ln10);
  // Taylor series of e^r
  let mut sum = one.clone();
  let mut term = one.clone();
  let mut i = 1_u64;
  loop {
    term = term * &r / &one / i;
    if term.is_zero() {
      break;
    }
    sum += &term;
    i += 1;
  }
  // error estimation (in units of 10^-p): truncation errors of the series (each term is accurate
  // within 2 * e^r < 21 units), the error of `n * ln(10)` (ln(10) is accurate within 100 units)
  // and the error of `t`, the last two magnified at most 11 times by the factor e^r < 10.1
  let n_abs = n.unsigned_abs();
  let err = BigUint::from(25 * (i + 1)) + (BigUint::from(n_abs * 100 + 2) + BigUint::from(t_err + 1) * pow10_big(GUARD)) * 11_u32;
  Approximation {
    a: sum.to_biguint().unwrap_or_default(),
    err,
    exp: n - p as i64,
  }
}

/// Returns floor division and the remainder: `t = n * d + r`, `0 <= r < d` (`d > 0`).
fn div_floor(t: &BigInt, d: &BigInt) -> (i64, BigInt) {
  let mut n = t / d;
  let mut r = t - &n * d;
  if r.is_negative() {
    n -= 1;
    r += d;
  }
  (n.to_i64().unwrap_or(0), r)
}

/// Converts a finite value to fixed-point representation with `w` fractional digits (truncated).
fn to_fixed(x: &BID128, w: u64) -> BigInt {
  let c = BigInt::from(x.coeff);
  let shift = x.exp as i64 + w as i64;
  let v = if shift >= 0 { c * pow10_int(shift as u64) } else { c / pow10_int((-shift) as u64) };
  if x.neg {
    -v
  } else {
    v
  }
}

/// Returns `true` when the magnitude of the finite value is at least `10^n`.
fn magnitude_at_least(x: &BID128, n: i64) -> bool {
  x.coeff != 0 && x.msd() >= n
}

/// Runs the Ziv's loop: evaluates the approximation with increasing precision,
/// until it can be correctly rounded.
fn ziv(neg: bool, mode: RndMode, f: impl Fn(u64) -> Approximation) -> BID128 {
  let mut w = INITIAL_PRECISION;
  loop {
    let approximation = f(w);
    if let Some(result) = approximation.round(neg, mode) {
      return result;
    }
    if w >= MAX_PRECISION {
      return round_big(neg, approximation.a, approximation.exp, false, mode);
    }
    w *= 2;
  }
}

/// Returns the exponential of a finite value.
fn exp_finite(x: BID128, mode: RndMode) -> BID128 {
  if magnitude_at_least(&x, 5) {
    // |x| >= 10^5 > EXP_LIMIT
    return if x.neg { finite(false, 0, EXP_MIN as i32) } else { infinity(false) };
  }
  ziv(false, mode, |w| exp_fixed(&to_fixed(&x, w), 1, w))
}

/// Returns `e^x`.
pub fn bid128_exp(x: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() {
    return propagate_nan(x, x, flags);
  }
  if x.is_inf() {
    return if x.neg { BID128_ZERO } else { x };
  }
  if x.coeff == 0 || x.msd() < -PRECISION {
    // e^x rounds to one when |x| is tiny
    return BID128_ONE;
  }
  exp_finite(x, round)
}

/// Returns `true` when the finite value is exactly one.
fn is_one(x: &BID128) -> bool {
  !x.neg && x.exp <= 0 && x.coeff != 0 && x.coeff == *POW10.get((-x.exp) as usize).unwrap_or(&0)
}

/// Returns the natural logarithm of a positive finite value.
fn ln_positive(c: &BigUint, e: i64, mode: RndMode) -> BID128 {
  let mut w = INITIAL_PRECISION;
  loop {
    let l = ln_fixed(c, e, w);
    let approximation = Approximation {
      a: l.magnitude().clone(),
      err: BigUint::from(3_u32),
      exp: -(w as i64),
    };
    if let Some(result) = approximation.round(l.sign() == Sign::Minus, mode) {
      return result;
    }
    if w >= MAX_PRECISION {
      return round_big(l.sign() == Sign::Minus, approximation.a, approximation.exp, false, mode);
    }
    w *= 2;
  }
}

/// Returns the natural logarithm of `x`.
pub fn bid128_log(x: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() {
    return propagate_nan(x, x, flags);
  }
  if x.is_zero_value() {
    *flags |= EXE_ZERO_DIVIDE;
    return infinity(true);
  }
  if x.neg {
    return invalid(flags);
  }
  if x.is_inf() {
    return x;
  }
  if is_one(&x) {
    return BID128_ZERO;
  }
  ln_positive(&BigUint::from(x.coeff), x.exp as i64, round)
}

/// Returns the square root of `x`.
pub fn bid128_sqrt(x: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if x.is_nan() {
    return propagate_nan(x, x, flags);
  }
  let preferred = (x.exp as i64).div_euclid(2);
  if x.is_zero_value() {
    return finite(x.neg, 0, preferred as i32);
  }
  if x.neg {
    return invalid(flags);
  }
  if x.is_inf() {
    return x;
  }
  let mut c = BigUint::from(x.coeff);
  let mut e = x.exp as i64;
  if e.rem_euclid(2) == 1 {
    c *= 10_u32;
    e -= 1;
  }
  // scale the radicand, so that the square root has at least 36 digits
  let t = (PRECISION + 3 - digits_big(&c) / 2).max(0);
  let n = c * pow10_big(2 * t as u64);
  let mut r = n.sqrt();
  let mut exp = e / 2 - t;
  if &r * &r == n {
    let ten = BigUint::from(10_u32);
    while exp < preferred && (&r % &ten).is_zero() {
      r /= &ten;
      exp += 1;
    }
    round_big(false, r, exp, false, round)
  } else {
    round_big(false, r, exp, true, round)
  }
}

/// Returns `true` when the finite value is an integer.
fn is_integer(x: &BID128) -> bool {
  x.exp >= 0 || x.coeff == 0 || (-x.exp <= 38 && x.coeff.is_multiple_of(POW10[(-x.exp) as usize]))
}

/// Returns `true` when the finite integer value is odd.
fn is_odd_integer(x: &BID128) -> bool {
  match x.exp.cmp(&0) {
    Ordering::Greater => false,
    Ordering::Equal => x.coeff & 1 == 1,
    Ordering::Less => (x.coeff / POW10[(-x.exp) as usize]) & 1 == 1,
  }
}

/// Returns `x^y` for finite `x` (not zero and not one) and finite non-zero `y`.
fn pow_finite(x: BID128, y: BID128, mode: RndMode, flags: &mut ExcFlags) -> BID128 {
  let y_integer = is_integer(&y);
  if x.neg && !y_integer {
    return invalid(flags);
  }
  let neg = x.neg && is_odd_integer(&y);
  // estimated decimal logarithm of the result
  let log10_x = (x.coeff as f64).log10() + x.exp as f64;
  let y_f64 = bid128_to_string(y, flags).parse::<f64>().unwrap_or(f64::MAX);
  let estimate = log10_x * y_f64;
  if estimate > 6200.0 {
    return infinity(neg);
  }
  if estimate < -6250.0 {
    return finite(neg, 0, EXP_MIN as i32);
  }
  if y_integer {
    let n = y_f64.abs();
    if (x.coeff as f64).log10().max(1.0) * n <= MAX_EXACT_POWER_DIGITS {
      // exact power, rounded once
      let n = n as u32;
      let c = BigUint::from(x.coeff).pow(n);
      let e = x.exp as i64 * n as i64;
      return if y.neg {
        divide(neg, &BigUint::one(), 0, &c, e, mode)
      } else {
        round_big(neg, c, e, false, mode)
      };
    }
  }
  // x^y = e^(y * ln(x))
  let c = BigUint::from(x.coeff);
  let e = x.exp as i64;
  let y_extra = (y.msd() + 1).max(0) as u64 + 3;
  let y_coeff = BigInt::from(y.coeff);
  let limit = BigInt::from(EXP_LIMIT);
  let mut w = INITIAL_PRECISION;
  loop {
    let w2 = w + y_extra;
    // t = y * ln(x) with w2 fractional digits, the error is at most 3 * |y| + 1 units
    let mut t = ln_fixed(&c, e, w2) * &y_coeff;
    if y.exp >= 0 {
      t *= pow10_int(y.exp as u64);
    } else {
      t /= pow10_int((-y.exp) as u64);
    }
    if y.neg {
      t = -t;
    }
    // rescale to w fractional digits, the error is at most 3 units
    let t = t / pow10_int(y_extra);
    if t.abs() >= &limit * pow10_int(w) {
      return if t.is_negative() { finite(neg, 0, EXP_MIN as i32) } else { infinity(neg) };
    }
    let approximation = exp_fixed(&t, 3, w);
    if let Some(result) = approximation.round(neg, mode) {
      return result;
    }
    if w >= MAX_PRECISION {
      return round_big(neg, approximation.a, approximation.exp, false, mode);
    }
    w *= 2;
  }
}

/// Returns `x` raised to the power of `y`.
pub fn bid128_pow(x: BID128, y: BID128, round: RndMode, flags: &mut ExcFlags) -> BID128 {
  if y.is_zero_value() || (x.is_fin() && is_one(&x)) {
    return BID128_ONE;
  }
  if x.is_nan() || y.is_nan() {
    return propagate_nan(x, y, flags);
  }
  let y_odd = y.is_fin() && is_integer(&y) && is_odd_integer(&y);
  if y.is_inf() {
    if x.is_fin() && x.neg && x.coeff == 1 && x.exp == 0 {
      // (-1)^±Inf
      return BID128_ONE;
    }
    let x_abs_gt_one = x.is_inf() || compare(bid128_abs(x, flags), BID128_ONE) == Some(Ordering::Greater);
    return if x_abs_gt_one != y.neg { infinity(false) } else { BID128_ZERO };
  }
  let neg = x.neg && y_odd;
  if x.is_inf() {
    return if y.neg { finite(neg, 0, 0) } else { infinity(neg) };
  }
  if x.coeff == 0 {
    if y.neg {
      *flags |= EXE_ZERO_DIVIDE;
      return infinity(neg);
    }
    return finite(neg, 0, 0);
  }
  pow_finite(x, y, round, flags)
}
