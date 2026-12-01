use super::*;

from_examples!(DMN_3_0040);

#[test]
fn _0001() {
  let ctx = context(r#"{Principal: 600000,Term: 360}"#);
  assert_decision(
    &MODEL_EVALUATOR,
    &MODEL_NAMESPACE,
    &MODEL_NAME,
    "Boxed Context",
    &ctx,
    by_backend(r#"2878.693549432766768088520383236288"#, r#"2878.693549432766768088520383236299"#),
  );
}

#[test]
fn _0002() {
  let ctx = context(r#"{Principal: 30000,Term: 60}"#);
  assert_decision(
    &MODEL_EVALUATOR,
    &MODEL_NAMESPACE,
    &MODEL_NAME,
    "Boxed Context",
    &ctx,
    by_backend(r#"649.1175498364002934927000148859422"#, r#"649.117549836400293492700014885945"#),
  );
}

#[test]
fn _0003() {
  let ctx = context(r#"{Principal: 600000,Term: 365}"#);
  assert_decision(
    &MODEL_EVALUATOR,
    &MODEL_NAMESPACE,
    &MODEL_NAME,
    "Boxed Context",
    &ctx,
    by_backend(r#"2858.11609989659140087141889328903"#, r#"2858.116099896591400871418893289041"#),
  );
}
