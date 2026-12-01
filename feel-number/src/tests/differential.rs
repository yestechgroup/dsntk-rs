//! Differential tests comparing the pure-Rust decimal floating-point backend
//! with the Intel(R) Decimal Floating-Point Math Library on pseudo-random operands.
//!
//! Arithmetic, rounding, comparison, conversion and square root functions must produce identical
//! results (including the exponent, i.e. the cohort of the result). The transcendental functions
//! of the pure-Rust backend are correctly rounded, while the Intel library is not always (it is
//! often off by one unit in the last place), so their results are compared within a small relative
//! tolerance; the correct rounding itself is verified against reference values in `oracle.rs`.

use crate::rust_dfp as r;
use dfp_number_sys::{bid128_000 as i, BID128, EXE_CLEAR, EXE_INVALID};

/// Number of random cases per test.
const CASES: usize = 20_000;

/// Simple deterministic pseudo-random number generator (xorshift64*).
struct Random(u64);

impl Random {
  fn next(&mut self) -> u64 {
    self.0 ^= self.0 >> 12;
    self.0 ^= self.0 << 25;
    self.0 ^= self.0 >> 27;
    self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
  }

  fn below(&mut self, n: u64) -> u64 {
    self.next() % n
  }

  fn range(&mut self, min: i64, max: i64) -> i64 {
    min + self.below((max - min + 1) as u64) as i64
  }

  fn digits_between(&mut self, min: i64, max: i64) -> String {
    let n = self.range(min, max) as usize;
    self.digits(n)
  }

  fn digits(&mut self, n: usize) -> String {
    let mut s = String::new();
    for _ in 0..n {
      s.push((b'0' + self.below(10) as u8) as char);
    }
    s
  }

  /// Generates a random number literal, biased toward values used in practice.
  fn number(&mut self) -> String {
    const SPECIAL: [&str; 16] = [
      "0",
      "-0",
      "1",
      "-1",
      "2",
      "0.5",
      "10",
      "0.1",
      "1.000",
      "0E-5",
      "9999999999999999999999999999999999",
      "1E+6111",
      "1E-6176",
      "123.456",
      "0.0001",
      "100",
    ];
    if self.below(8) == 0 {
      return SPECIAL[self.below(SPECIAL.len() as u64) as usize].to_string();
    }
    let sign = if self.below(3) == 0 { "-" } else { "" };
    let len = match self.below(4) {
      0 => self.range(1, 3),
      1 => self.range(1, 10),
      2 => self.range(1, 34),
      _ => self.range(30, 34),
    } as usize;
    let mut coefficient = self.digits(len);
    if self.below(5) == 0 {
      // trailing zeros
      let zeros = self.range(1, 5) as usize;
      coefficient.replace_range(len.saturating_sub(zeros).., &"0".repeat(zeros.min(len)));
    }
    let exponent = match self.below(10) {
      0 => self.range(-6176, 6111),
      1..=2 => self.range(-60, 60),
      _ => self.range(-12, 6),
    };
    format!("{sign}{coefficient}E{exponent}")
  }
}

fn ri(s: &str) -> BID128 {
  let mut flags = EXE_CLEAR;
  i::bid128_from_string(s, 0, &mut flags)
}

fn rr(s: &str) -> r::BID128 {
  let mut flags = EXE_CLEAR;
  r::bid128_from_string(s, 0, &mut flags)
}

fn si(x: BID128) -> String {
  let mut flags = EXE_CLEAR;
  i::bid128_to_string(x, &mut flags)
}

fn sr(x: r::BID128) -> String {
  let mut flags = EXE_CLEAR;
  r::bid128_to_string(x, &mut flags)
}

/// Asserts that both backends produce the same string representation.
macro_rules! same {
  ($context:expr, $intel:expr, $rust:expr) => {{
    let (a, b) = ($intel, $rust);
    assert_eq!(a, b, "{}", $context);
  }};
}

#[test]
fn _0001() {
  // conversion from string and back
  let mut rnd = Random(1);
  for _ in 0..CASES {
    let s = rnd.number();
    same!(&s, si(ri(&s)), sr(rr(&s)));
  }
  // longer and irregular literals
  for _ in 0..CASES {
    let s = format!("{}.{}E{}", rnd.digits_between(0, 40), rnd.digits_between(0, 40), rnd.range(-6300, 6300));
    same!(&s, si(ri(&s)), sr(rr(&s)));
  }
  for s in [
    "",
    " 1",
    "\t1",
    "1 ",
    "+",
    "-",
    "+.5",
    "-.5e2",
    ".",
    ".e1",
    "e5",
    "1e",
    "1e+",
    "1e5.5",
    "1.2.3",
    "1_0",
    "inf",
    "-Inf",
    "INFINITY",
    "Infinit",
    "nan",
    "-NaN",
    "SNaN",
    "nan(1)",
    "+-1",
    "--1",
    "00012",
    "0E9999",
    "0E-9999",
    "15E-6177",
    "5E-6177",
    "1E2147483648",
    "1E-2147483649",
    "1e99999999999999999999",
  ] {
    same!(s, si(ri(s)), sr(rr(s)));
  }
}

#[test]
fn _0002() {
  // addition, subtraction, multiplication and division
  let mut rnd = Random(2);
  for _ in 0..CASES {
    let (a, b) = (rnd.number(), rnd.number());
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    let ctx = format!("{a} {b}");
    same!(
      format!("add {ctx}"),
      si(i::bid128_add(ri(&a), ri(&b), 0, &mut f1)),
      sr(r::bid128_add(rr(&a), rr(&b), 0, &mut f2))
    );
    same!(
      format!("sub {ctx}"),
      si(i::bid128_sub(ri(&a), ri(&b), 0, &mut f1)),
      sr(r::bid128_sub(rr(&a), rr(&b), 0, &mut f2))
    );
    same!(
      format!("mul {ctx}"),
      si(i::bid128_mul(ri(&a), ri(&b), 0, &mut f1)),
      sr(r::bid128_mul(rr(&a), rr(&b), 0, &mut f2))
    );
    same!(
      format!("div {ctx}"),
      si(i::bid128_div(ri(&a), ri(&b), 0, &mut f1)),
      sr(r::bid128_div(rr(&a), rr(&b), 0, &mut f2))
    );
  }
}

#[test]
fn _0003() {
  // remainder, quantize and rounding to integral values
  let mut rnd = Random(3);
  for _ in 0..CASES {
    let (a, b) = (rnd.number(), rnd.number());
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    // limit the magnitude difference, to keep the exact remainder computation fast
    let (xa, xb) = (rr(&a), rr(&b));
    let mut fx = EXE_CLEAR;
    let span = (r::bid128_ilogb(xa, &mut fx) as i64 - r::bid128_ilogb(xb, &mut fx) as i64).abs();
    if fx != EXE_CLEAR || span < 200 {
      same!(format!("rem {a} {b}"), si(i::bid128_rem(ri(&a), ri(&b), &mut f1)), sr(r::bid128_rem(xa, xb, &mut f2)));
    }
    let q = format!("1E{}", rnd.range(-40, 10));
    same!(
      format!("quantize {a} {q}"),
      si(i::bid128_quantize(ri(&a), ri(&q), 0, &mut f1)),
      sr(r::bid128_quantize(rr(&a), rr(&q), 0, &mut f2))
    );
    same!(
      format!("rip {a}"),
      si(i::bid128_round_integral_positive(ri(&a), &mut f1)),
      sr(r::bid128_round_integral_positive(rr(&a), &mut f2))
    );
    same!(
      format!("rin {a}"),
      si(i::bid128_round_integral_negative(ri(&a), &mut f1)),
      sr(r::bid128_round_integral_negative(rr(&a), &mut f2))
    );
    same!(
      format!("riz {a}"),
      si(i::bid128_round_integral_zero(ri(&a), &mut f1)),
      sr(r::bid128_round_integral_zero(rr(&a), &mut f2))
    );
    same!(
      format!("ria {a}"),
      si(i::bid128_round_integral_nearest_away(ri(&a), &mut f1)),
      sr(r::bid128_round_integral_nearest_away(rr(&a), &mut f2))
    );
  }
}

#[test]
fn _0004() {
  // comparison, classification, sign, scaling, conversions to integers
  let mut rnd = Random(4);
  for _ in 0..CASES {
    let (a, b) = (rnd.number(), rnd.number());
    let (xi, yi, xr, yr) = (ri(&a), ri(&b), rr(&a), rr(&b));
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    let ctx = format!("{a} {b}");
    same!(format!("eq {ctx}"), i::bid128_quiet_equal(xi, yi, &mut f1), r::bid128_quiet_equal(xr, yr, &mut f2));
    same!(format!("gt {ctx}"), i::bid128_quiet_greater(xi, yi, &mut f1), r::bid128_quiet_greater(xr, yr, &mut f2));
    same!(
      format!("ge {ctx}"),
      i::bid128_quiet_greater_equal(xi, yi, &mut f1),
      r::bid128_quiet_greater_equal(xr, yr, &mut f2)
    );
    same!(format!("lt {ctx}"), i::bid128_quiet_less(xi, yi, &mut f1), r::bid128_quiet_less(xr, yr, &mut f2));
    same!(
      format!("le {ctx}"),
      i::bid128_quiet_less_equal(xi, yi, &mut f1),
      r::bid128_quiet_less_equal(xr, yr, &mut f2)
    );
    same!(format!("eq self {a}"), i::bid128_quiet_equal(xi, xi, &mut f1), r::bid128_quiet_equal(xr, xr, &mut f2));
    same!(format!("is_zero {a}"), i::bid128_is_zero(xi), r::bid128_is_zero(xr));
    same!(format!("is_finite {a}"), i::bid128_is_finite(xi), r::bid128_is_finite(xr));
    same!(format!("is_signed {a}"), i::bid128_is_signed(xi), r::bid128_is_signed(xr));
    same!(format!("negate {a}"), si(i::bid128_negate(xi)), sr(r::bid128_negate(xr)));
    same!(format!("abs {a}"), si(i::bid128_abs(xi, &mut f1)), sr(r::bid128_abs(xr, &mut f2)));
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    same!(format!("ilogb {a}"), i::bid128_ilogb(xi, &mut f1), r::bid128_ilogb(xr, &mut f2));
    same!(format!("ilogb flags {a}"), f1 & EXE_INVALID, f2 & EXE_INVALID);
    // the Intel binding of scalbn does not pass the flags, so only exact in-range scaling is compared
    let n = rnd.range(-20, 20) as i32;
    let mut f = EXE_CLEAR;
    let e = r::bid128_ilogb(xr, &mut f);
    if f == EXE_CLEAR && (-6100..6100).contains(&(e + n)) && (-6100..6100).contains(&e) {
      same!(format!("scalbn {a} {n}"), si(i::bid128_scalbn(xi, n)), sr(r::bid128_scalbn(xr, n)));
    }
  }
}

#[test]
fn _0005() {
  // conversions to integers, including the invalid flag
  let mut rnd = Random(5);
  for k in 0..CASES {
    let a = if k % 2 == 0 {
      rnd.number()
    } else {
      format!("{}{}.{}", if rnd.below(2) == 0 { "-" } else { "" }, rnd.digits_between(1, 21), rnd.digits_between(0, 3))
    };
    let (xi, xr) = (ri(&a), rr(&a));
    macro_rules! conv {
      ($fi:path, $fr:path) => {{
        let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
        let (vi, vr) = ($fi(xi, &mut f1), $fr(xr, &mut f2));
        same!(format!("{} {a}", stringify!($fr)), (vi, f1 & EXE_INVALID), (vr, f2 & EXE_INVALID));
      }};
    }
    conv!(i::bid128_to_int32_int, r::bid128_to_int32_int);
    conv!(i::bid128_to_uint32_int, r::bid128_to_uint32_int);
    conv!(i::bid128_to_int64_int, r::bid128_to_int64_int);
    conv!(i::bid128_to_uint64_int, r::bid128_to_uint64_int);
  }
  for n in [0, 1, -1, i64::MIN, i64::MAX, 1_000_000_007] {
    same!(n, si(i::bid128_from_int64(n)), sr(r::bid128_from_int64(n)));
    same!(n, si(i::bid128_from_uint64(n as u64)), sr(r::bid128_from_uint64(n as u64)));
    same!(n, si(i::bid128_from_int32(n as i32)), sr(r::bid128_from_int32(n as i32)));
    same!(n, si(i::bid128_from_uint32(n as u32)), sr(r::bid128_from_uint32(n as u32)));
  }
}

#[test]
fn _0006() {
  // square root is correctly rounded in both libraries
  let mut rnd = Random(6);
  for _ in 0..CASES {
    let a = rnd.number();
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    same!(format!("sqrt {a}"), si(i::bid128_sqrt(ri(&a), 0, &mut f1)), sr(r::bid128_sqrt(rr(&a), 0, &mut f2)));
  }
}

/// Checks that the results are equal, or both finite and relatively close.
fn close(context: &str, intel: BID128, rust: r::BID128, tolerance: &str) {
  let (si, sr) = (si(intel), sr(rust));
  if si == sr {
    return;
  }
  let mut f = EXE_CLEAR;
  let a = rr(&si);
  assert!(r::bid128_is_finite(a) && r::bid128_is_finite(rust), "{context}: intel = {si}, rust = {sr}");
  let diff = r::bid128_abs(r::bid128_sub(a, rust, 0, &mut f), &mut f);
  if r::bid128_is_zero(diff) {
    // the same value, different cohort
    return;
  }
  let relative = r::bid128_div(diff, r::bid128_abs(rust, &mut f), 0, &mut f);
  assert!(r::bid128_quiet_less_equal(relative, rr(tolerance), &mut f), "{context}: intel = {si}, rust = {sr}");
}

#[test]
fn _0007() {
  // exponential and natural logarithm
  let mut rnd = Random(7);
  for _ in 0..CASES / 4 {
    let a = rnd.number();
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    close(&format!("exp {a}"), i::bid128_exp(ri(&a), 0, &mut f1), r::bid128_exp(rr(&a), 0, &mut f2), "1E-32");
    close(&format!("log {a}"), i::bid128_log(ri(&a), 0, &mut f1), r::bid128_log(rr(&a), 0, &mut f2), "1E-32");
  }
}

#[test]
fn _0008() {
  // power
  let mut rnd = Random(8);
  for k in 0..CASES / 4 {
    let a = rnd.number();
    let b = if k % 2 == 0 {
      rnd.range(-40, 40).to_string()
    } else {
      format!("{}.{}", rnd.range(-30, 30), rnd.digits_between(1, 6))
    };
    let (mut f1, mut f2) = (EXE_CLEAR, EXE_CLEAR);
    close(
      &format!("pow {a} {b}"),
      i::bid128_pow(ri(&a), ri(&b), 0, &mut f1),
      r::bid128_pow(rr(&a), rr(&b), 0, &mut f2),
      "1E-28",
    );
  }
}
