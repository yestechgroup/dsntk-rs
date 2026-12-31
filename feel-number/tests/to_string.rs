mod common;

use dsntk_feel_number::FeelNumber;

#[test]
fn test_to_string_001() {
  eqs!("49", num!(49));
}

#[test]
fn test_to_string_002() {
  eqs!("49.0", FeelNumber::new(490, 1).to_string());
}

#[test]
fn test_to_string_003() {
  eqs!("4900", FeelNumber::new(4900, 0).to_string());
}

#[test]
fn test_to_string_004() {
  eqs!("50", FeelNumber::new(50, 0).to_string());
}

#[test]
fn test_to_string_005() {
  eqs!("50", num!(50));
}

#[test]
fn test_to_string_006() {
  eqs!("50.5", FeelNumber::new(505, 1).to_string());
}

#[test]
fn test_to_string_007() {
  eqs!("50.50", FeelNumber::new(5050, 2).to_string());
}

#[test]
fn test_to_string_008() {
  assert_eq!("50.10", format!("{:.2}", num!(50.1)));
}

#[test]
fn test_to_string_009() {
  assert_eq!("50.123456", format!("{:.6}", num!(50.123456789)));
}

#[test]
fn test_to_string_010() {
  assert_eq!("  50.1", format!("{:>6}", num!(50.1)));
}

#[test]
fn test_to_string_011() {
  // Zero with a positive exponent has no additional zeros.
  eqs!("0", num!(0E+1));
  eqs!("0", num!(0E+2));
  eqs!("0", num!(0E+6111));
  eqs!("0", num!(0) / num!(52.0));
}

#[test]
fn test_to_string_012() {
  // Zero with a negative exponent keeps its scale.
  eqs!("0.00", num!(0.00));
  eqs!("0.00", FeelNumber::new(0, 2));
}

#[test]
fn test_to_string_013() {
  // Non-zero number with a positive exponent keeps all its zeros.
  eqs!("100", num!(1E+2));
  eqs!("-100", num!(-1E+2));
  eqs!("1000", num!(10E+2));
}

#[test]
fn test_to_string_014() {
  // The sign of the negative zero is deliberately preserved.
  eqs!("-0", num!(-0));
  eqs!("-0", num!(-0E+1));
  eqs!("-0", num!(0) / num!(-52.0));
}

#[test]
fn test_to_string_015() {
  // Precision and width are applied to zero with a positive exponent.
  assert_eq!("0.00", format!("{:.2}", num!(0E+1)));
  assert_eq!("   0", format!("{:>4}", num!(0E+1)));
}
