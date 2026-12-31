mod common;

use dsntk_common::Jsonify;
use dsntk_feel_number::FeelNumber;

#[test]
fn test_jsonify_001() {
  eqs!("12345.6789", num!(12345.6789).jsonify());
}

#[test]
fn test_jsonify_002() {
  eqs!("0", num!(0E+1).jsonify());
  eqs!("0", (num!(0) / num!(52.0)).jsonify());
  eqs!("-0", num!(-0E+1).jsonify());
}
