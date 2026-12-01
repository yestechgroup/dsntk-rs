use dsntk_common::gen_id;

#[test]
fn _0001() {
  let id = gen_id();
  for (i, ch) in id.chars().enumerate() {
    if matches!(i, 8 | 13 | 18 | 23) {
      assert_eq!(ch, '-');
    } else {
      assert!(matches!(ch, 'a'..='f' | '0'..='9'))
    }
  }
}

#[test]
fn _0002() {
  let ids: std::collections::HashSet<String> = (0..1000).map(|_| gen_id()).collect();
  assert_eq!(1000, ids.len());
  assert!(ids.iter().all(|id| id.len() == 36));
}
