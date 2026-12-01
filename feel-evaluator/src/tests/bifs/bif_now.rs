use super::super::*;
use dsntk_feel::scope;

#[test]
fn _0001() {
  te_date_time_local_after(false, &scope!(), "now()", FeelDateTime::now(), 1);
}

#[test]
fn _0002() {
  te_null(
    false,
    &scope!(),
    r#"now(when: 1)"#,
    r#"[named::now] this function has no implementation with named parameters"#,
  );
}

#[test]
fn _0003() {
  // now() observes the clock pinned by the host
  let instant = chrono::DateTime::parse_from_rfc3339("2024-02-29T12:30:45+01:00").unwrap();
  dsntk_feel_temporal::with_now(instant, || {
    te_string(false, &scope!(), "string(now())", "2024-02-29T12:30:45");
    te_bool(false, &scope!(), r#"now() = date and time("2024-02-29T12:30:45")"#, true);
  });
}
