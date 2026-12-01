mod common;

use dsntk_feel_number::FeelNumber;

#[test]
fn test_pow_001() {
  eqs!("1", num!(0).pow(&num!(0)).unwrap());
}

#[test]
fn test_pow_002() {
  // the Intel(R) library is not correctly rounded here, the pure-Rust backend is
  if dsntk_feel_number::BACKEND == "rust" {
    eqs!("41959.85737359436186095331070746801", num!(12.2384283).pow(&num!(4.25)).unwrap());
  } else {
    eqs!("41959.857373594361860953310707468", num!(12.2384283).pow(&num!(4.25)).unwrap());
  }
}

#[test]
fn test_pow_003() {
  assert!(num!(9999).pow(&num!(9999)).is_none());
}
