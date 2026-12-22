extern crate cirru_edn;

use std::{sync::Arc, vec};

use cirru_edn::{Edn, EdnListView, EdnStructView, EdnTag};

#[test]
fn display_data() {
  let r = Edn::Struct(EdnStructView {
    name: Arc::from("Demo"),
    pairs: vec![
      (EdnTag::new("a"), Edn::Number(1.0)),
      (EdnTag::new("a"), Edn::Number(2.0)),
    ],
  });

  assert_eq!(format!("{r}"), "(%{} 'Demo (:a 1) (:a 2))");

  let t = Edn::from((Arc::from("t"), vec![]));
  assert_eq!(format!("{t}"), "(:: 't)");

  let t2 = Edn::from((Arc::from("t"), vec![Edn::Number(1.0), Edn::Number(2.0)]));
  assert_eq!(format!("{t2}"), "(:: 't 1 2)");
}

#[test]
fn display_with_cjk() {
  let r = Edn::List(EdnListView(vec![Edn::str("你好"), Edn::str("世界"), Edn::str("海 洋")]));

  assert_eq!(format!("{r}"), "([] |你好 |世界 \"|海 洋\")");
}

#[test]
fn display_buffer() {
  assert_eq!(format!("{}", Edn::Buffer(vec![])), "(buf)");
  assert_eq!(format!("{}", Edn::Buffer(vec![0x00, 0x0a, 0xff])), "(buf 00 0a ff)");
}
