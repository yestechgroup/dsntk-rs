use super::super::*;
use dsntk_feel::scope;

#[test]
fn _0001() {
  let (year, month, day) = FeelDate::today().as_tuple();
  te_date(false, &scope!(), "today()", year, month, day);
}

#[test]
fn _0002() {
  te_null(
    false,
    &scope!(),
    r#"today(when: 1)"#,
    r#"[named::today] this function has no implementation with named parameters"#,
  );
}

#[test]
fn _0003() {
  // today() observes the clock pinned by the host
  let instant = chrono::DateTime::parse_from_rfc3339("2024-02-29T23:59:59-08:00").unwrap();
  dsntk_feel_temporal::with_now(instant, || {
    te_date(false, &scope!(), "today()", 2024, 2, 29);
    te_bool(false, &scope!(), r#"today() + duration("P1D") = date("2024-03-01")"#, true);
  });
}
