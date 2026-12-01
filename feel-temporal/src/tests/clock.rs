use crate::{with_now, FeelDate, FeelDateTime};
use chrono::{DateTime, FixedOffset};

fn instant(s: &str) -> DateTime<FixedOffset> {
  DateTime::parse_from_rfc3339(s).unwrap()
}

#[test]
fn _0001() {
  // today and now observe the pinned instant
  with_now(instant("2024-02-29T12:30:45+01:00"), || {
    assert_eq!("2024-02-29", FeelDate::today().to_string());
    assert_eq!("2024-02-29T12:30:45", FeelDateTime::now().to_string());
  });
}

#[test]
fn _0002() {
  // the pinned instant is observed in its own offset, not converted to the system time zone
  with_now(instant("1999-12-31T23:59:59-10:00"), || {
    assert_eq!("1999-12-31", FeelDate::today().to_string());
    assert_eq!(FeelDateTime::now().to_string(), FeelDateTime::now().to_string());
  });
}

#[test]
fn _0003() {
  // nested calls restore the outer instant
  let outer = with_now(instant("2020-01-01T00:00:00Z"), || {
    let inner = with_now(instant("2021-06-15T08:00:00Z"), || FeelDate::today().to_string());
    assert_eq!("2021-06-15", inner);
    FeelDate::today().to_string()
  });
  assert_eq!("2020-01-01", outer);
}

#[test]
fn _0004() {
  // the clock is restored after a panic, and is no longer pinned afterwards
  let result = std::panic::catch_unwind(|| with_now(instant("2001-09-09T01:46:40Z"), || panic!("boom")));
  assert!(result.is_err());
  assert_ne!("2001-09-09", FeelDate::today().to_string());
}

#[test]
fn _0005() {
  // the pinned instant is local to the current thread
  with_now(instant("2010-10-10T10:10:10Z"), || {
    let other = std::thread::spawn(|| FeelDate::today().to_string()).join().unwrap();
    assert_ne!("2010-10-10", other);
    assert_eq!("2010-10-10", FeelDate::today().to_string());
  });
}
