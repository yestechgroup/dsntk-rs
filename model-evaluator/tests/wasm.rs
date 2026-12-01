//! Smoke tests of FEEL and DMN evaluation, written to run on `wasm32-unknown-unknown`.
//!
//! On wasm32 these tests are executed by `wasm-bindgen-test-runner` (in Node.js):
//!
//! ```text
//! CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
//!   cargo test --target wasm32-unknown-unknown -p dsntk-model-evaluator --test wasm
//! ```
//!
//! On native targets they run as ordinary tests, so the expected values are checked
//! with both decimal floating-point backends.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use dsntk_feel::context::FeelContext;
use dsntk_feel::values::Value;
use dsntk_feel::FeelScope;
use dsntk_model::{DmnElement, NamedElement};
use dsntk_model_evaluator::ModelEvaluator;

/// Evaluates a FEEL textual expression and returns the result as text.
fn feel(expression: &str) -> String {
  let scope = FeelScope::default();
  let node = dsntk_feel_parser::parse_textual_expression(&scope, expression, false).unwrap();
  dsntk_feel_evaluator::evaluate(&scope, &node).to_string()
}

/// Evaluates a FEEL context literal.
fn context(input: &str) -> FeelContext {
  let scope = FeelScope::default();
  let node = dsntk_feel_parser::parse_context(&scope, input, false).unwrap();
  match dsntk_feel_evaluator::evaluate(&scope, &node) {
    Value::Context(ctx) => ctx,
    other => panic!("expected context, actual value is: {other}"),
  }
}

/// Evaluates a decision of a DMN model and returns the result as text.
fn decision(model: &str, decision_name: &str, input: &str) -> String {
  let definitions = dsntk_model::parse(model).unwrap();
  let (namespace, name) = (definitions.namespace().to_string(), definitions.name().to_string());
  let evaluator = ModelEvaluator::new(&[definitions]).unwrap();
  evaluator.evaluate_invocable(&namespace, &name, decision_name, &context(input)).to_string()
}

#[test]
fn _0001() {
  // decimal arithmetic and rounding
  assert_eq!("7", feel("1 + 2 * 3"));
  assert_eq!("2.5", feel("10 / 4"));
  assert_eq!("0.3333333333333333333333333333333333", feel("1 / 3"));
  assert_eq!("0.3", feel("0.1 + 0.2"));
  assert_eq!("2.35", feel("round half up(2.345, 2)"));
  assert_eq!("-3", feel("floor(-2.5)"));
  assert_eq!("1", feel("modulo(10, 3)"));
  assert_eq!("true", feel("even(1E+30)"));
  assert_eq!("9223372036854775807", feel("9223372036854775806 + 1"));
}

#[test]
fn _0002() {
  // square root and transcendental functions
  assert_eq!("1.414213562373095048801688724209698", feel("sqrt(2)"));
  assert_eq!("2.718281828459045235360287471352662", feel("exp(1)"));
  assert_eq!("2.302585092994045684017991454684364", feel("log(10)"));
  assert_eq!("1024", feel("2 ** 10"));
  assert_eq!("0.125", feel("2 ** -3"));
}

#[test]
fn _0003() {
  // temporal values and strings
  assert_eq!("2025-02-28", feel(r#"date("2024-02-29") + duration("P1Y")"#));
  assert_eq!("P1DT2H", feel(r#"date and time("2024-03-02T02:00:00") - date and time("2024-03-01T00:00:00")"#));
  assert_eq!(r#""HELLO WASM""#, feel(r#"upper case("hello " + "wasm")"#));
  assert_eq!("[1, 2, 3]", feel("sort([3, 1, 2], function(x, y) x < y)"));
}

#[test]
fn _0004() {
  // the clock pinned by the host is observed by now() and today()
  let instant = chrono::DateTime::parse_from_rfc3339("2024-02-29T12:30:45+01:00").unwrap();
  dsntk_feel_temporal::with_now(instant, || {
    assert_eq!("2024-02-29T12:30:45", feel("now()"));
    assert_eq!("2024-02-29", feel("today()"));
  });
  // without pinning, the system clock is available
  assert_eq!("true", feel(r#"today() > date("2020-01-01")"#));
}

#[test]
fn _0005() {
  // DMN models: literal expression, decision table, and arithmetic with exponentiation
  assert_eq!(
    r#""Hello John Doe""#,
    decision(dsntk_examples::DMN_2_0001, "Greeting Message", r#"{Full Name: "John Doe"}"#)
  );
  assert_eq!(
    r#""Approved""#,
    decision(dsntk_examples::DMN_2_0004, "Approval Status", r#"{Age: 18, RiskCategory: "Medium", isAffordable: true}"#)
  );
  let payment = decision(dsntk_examples::DMN_2_0008, "payment", r#"{loan: {principal: 600000, rate: 0.0375, termMonths: 360}}"#);
  let expected = if dsntk_feel_number::BACKEND == "rust" {
    "2778.693549432766768088520383236299"
  } else {
    "2778.693549432766768088520383236288"
  };
  assert_eq!(expected, payment);
}
