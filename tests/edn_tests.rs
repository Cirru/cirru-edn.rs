extern crate cirru_edn;

use cirru_edn::EdnStructView;
use cirru_edn::{Edn, EdnListView, EdnTag};
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

#[test]
fn edn_parsing() {
  assert_eq!(Ok(Edn::Nil), cirru_edn::parse("do nil"));
  assert_eq!(Ok(Edn::Bool(true)), cirru_edn::parse("do true"));
  assert_eq!(Ok(Edn::Bool(false)), cirru_edn::parse("do false"));

  assert_eq!(Ok(Edn::sym("a")), cirru_edn::parse("do 'a"));
  assert_eq!(Ok(Edn::tag("k")), cirru_edn::parse("do :k"));
  assert_eq!(Ok(Edn::str("s")), cirru_edn::parse("do |s"));

  assert_eq!(Ok(Edn::str("a b\n c")), cirru_edn::parse(r#"do "|a b\n c""#));

  assert_eq!(Ok(Edn::Number(2.0)), cirru_edn::parse("do 2"));
  assert_eq!(Ok(Edn::Number(-2.2)), cirru_edn::parse("do -2.2"));

  assert_eq!(Ok(Edn::enum_value("a", vec![])), cirru_edn::parse(":: :a"));

  assert_eq!(
    Ok(Edn::enum_value("a", vec![Edn::Number(1.0)])),
    cirru_edn::parse(":: :a 1")
  );

  assert_eq!(
    Ok(Edn::enum_value("a", vec![Edn::Number(1.0), Edn::Number(2.0)])),
    cirru_edn::parse(":: :a 1 2")
  );

  assert_eq!(
    Ok(Edn::enum_value(
      "a",
      vec![Edn::Number(1.0), Edn::Number(2.0), Edn::str("b")]
    )),
    cirru_edn::parse(":: :a 1 2 |b")
  );

  assert_eq!(
    Ok(Edn::typed_enum("e", "a", vec![Edn::Number(1.0)])),
    cirru_edn::parse("%:: :e :a 1")
  );

  assert_eq!(Ok(Edn::str("中文")), cirru_edn::parse("do |中文"));

  assert_eq!(
    Ok(Edn::List(EdnListView(vec![Edn::Number(1.), Edn::Number(2.)]))),
    cirru_edn::parse("[] (; one) 1 (; two) 2 (; end)")
  );

  assert_eq!(Ok(Edn::Number(1.)), cirru_edn::parse("do (; number) 1 (; end)"));
}

#[test]
fn list_parsing() {
  assert_eq!(
    Ok(Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0),])),
    cirru_edn::parse("[] 1 2")
  );
  assert_eq!(
    Ok(Edn::from(vec![
      Edn::Number(1.0),
      Edn::Number(2.0),
      Edn::from(vec![Edn::Number(3.0)])
    ])),
    cirru_edn::parse("[] 1 2 $ [] 3")
  );
}

#[test]
fn set_parsing() {
  #[allow(clippy::mutable_key_type)]
  let mut v: HashSet<Edn> = HashSet::new();
  v.insert(Edn::tag("a"));
  v.insert(Edn::tag("b"));
  v.insert(Edn::tag("c"));
  assert_eq!(Ok(Edn::from(v)), cirru_edn::parse("#{} :a :b :c"));
}

const ORDER_DEMO: &str = r#"
{} (:a 1) (:c 2)
  :b $ [] 1 2
"#;

#[test]
fn edn_formatting() -> Result<(), String> {
  assert_eq!(cirru_edn::format(&Edn::Nil, true)?, "\ndo nil\n");
  assert_eq!(cirru_edn::format(&Edn::Bool(true), true)?, "\ndo true\n");
  assert_eq!(cirru_edn::format(&Edn::Bool(false), true)?, "\ndo false\n");

  assert_eq!(cirru_edn::format(&Edn::Number(1.0), true)?, "\ndo 1\n");
  assert_eq!(cirru_edn::format(&Edn::Number(1.1), true)?, "\ndo 1.1\n");
  assert_eq!(cirru_edn::format(&Edn::Number(-1.1), true)?, "\ndo -1.1\n");

  assert_eq!(cirru_edn::format(&Edn::sym("a"), true)?, "\ndo 'a\n");
  assert_eq!(cirru_edn::format(&Edn::tag("a"), true)?, "\ndo :a\n");
  assert_eq!(cirru_edn::format(&Edn::str("a"), true)?, "\ndo |a\n");

  assert_eq!(
    cirru_edn::format(&Edn::typed_enum("e", "a", vec![Edn::Number(1.0)]), true)?,
    "\n%:: 'e 'a 1\n"
  );

  assert_eq!(cirru_edn::format(&Edn::str("a b"), true)?, "\ndo \"|a b\"\n");
  assert_eq!(cirru_edn::format(&Edn::str("don't"), true)?, "\ndo |don't\n");
  assert_eq!(cirru_edn::format(&Edn::str("a'b c"), true)?, "\ndo \"|a'b c\"\n");

  assert_eq!(
    cirru_edn::format(
      &Edn::from(HashMap::from([
        (Edn::tag("b"), Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0)])),
        (Edn::tag("c"), Edn::Number(2.0)),
        (Edn::tag("a"), Edn::Number(1.0)),
      ])),
      true
    )?,
    ORDER_DEMO
  );

  assert_eq!(
    cirru_edn::format(&Edn::enum_value("a", vec![Edn::Number(1.0)]), true)?,
    "\n:: 'a 1\n"
  );

  assert_eq!(cirru_edn::format(&Edn::enum_value("a", vec![]), true)?, "\n:: 'a\n");

  assert_eq!(
    cirru_edn::format(
      &Edn::enum_value("a", vec![Edn::Number(1.0), Edn::tag("c"), Edn::Nil]),
      true
    )?,
    "\n:: 'a 1 :c nil\n"
  );

  Ok(())
}

#[test]
fn list_writing() -> Result<(), String> {
  assert_eq!(
    cirru_edn::format(
      &Edn::from(vec![
        Edn::Number(1.0),
        Edn::Number(2.0),
        Edn::from(vec![Edn::Number(3.0)])
      ]),
      true
    )?,
    "\n[] 1 2 $ [] 3\n"
  );

  Ok(())
}

#[test]
fn set_writing() -> Result<(), String> {
  #[allow(clippy::mutable_key_type)]
  let mut v = HashSet::new();
  v.insert(Edn::Number(1.0));
  v.insert(Edn::from(vec![Edn::Number(3.0)]));

  // TODO order is not stable
  let r = cirru_edn::format(&Edn::from(v), true)?;
  let r1 = "\n#{} ([] 3) 1\n";
  let r2 = "\n#{} 1 $ [] 3\n";

  assert!(r == r1 || r == r2);
  Ok(())
}

const RECORD_DEMO: &str = r#"
%{} :Demo (:a 1)
  :b 2
  :c $ [] 1 2 3
"#;

const DICT_DEMO: &str = r#"
{} (:a 1.0)
  :b $ [] 2.0 3.0 4.0
  :c $ {} (:d 4.0)
    :e true
    :f :g
    :h $ {} (|a 1.0)
      |b true
"#;

const DICT_DEMO2: &str = r#"
{}
  :b $ [] 2 3 4
  :a 1
  :c $ {}
    :h $ {} (|b true) (|a 1)
    :f :g
    :e true
    :d 4
"#;

const DICT_DEMO_COMMENT: &str = r#"
{}
  :b $ [] 2 3 4 (; "comment")
  :a 1
  ; "comment"
  :c $ {}
    :h $ {} (|b true) (|a 1)
    :f :g
    :e true
    :d 4
"#;

#[test]
fn demo_parsing() -> Result<(), String> {
  // println!("{:?}", cirru_edn::parse(RECORD_DEMO));
  // println!("{:?}", cirru_edn::parse(DICT_DEMO));

  assert_eq!(
    cirru_edn::parse(RECORD_DEMO),
    Ok(Edn::Struct(EdnStructView {
      name: Arc::from("Demo"),
      pairs: vec![
        (EdnTag::new("a"), Edn::Number(1.0),),
        (EdnTag::new("b"), Edn::Number(2.0)),
        (
          EdnTag::new("c"),
          Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0), Edn::Number(3.0)])
        )
      ],
    }))
  );

  let v1 = cirru_edn::parse(DICT_DEMO).unwrap();
  let v2 = cirru_edn::parse(DICT_DEMO2).unwrap();
  let v_comment = cirru_edn::parse(DICT_DEMO_COMMENT).unwrap();
  assert_eq!(cirru_edn::parse(&cirru_edn::format(&v1, true)?), Ok(v1.to_owned()));
  assert_eq!(v1, v2);
  assert_eq!(v2, v_comment);

  assert_eq!(
    cirru_edn::format(
      &Edn::Struct(EdnStructView {
        name: Arc::from("Demo"),
        pairs: vec![
          (EdnTag::new("a"), Edn::Number(1.0),),
          (EdnTag::new("b"), Edn::Number(2.0)),
          (
            EdnTag::new("c"),
            Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0), Edn::Number(3.0)])
          )
        ],
      }),
      false
    ),
    Ok(String::from("\n%{} 'Demo (:a 1)\n  :b 2\n  :c $ [] 1 2 3\n"))
  );

  Ok(())
}

#[test]
fn debug_format() {
  // TODO order for hashmap is unstable

  // let DICT_INLINE2: &str =
  //   r#"({} (:a 1) (:b ([] 2 3 4)) (:c ({} (:h ({} (|b true) (|a 1)) (:e true) (:d 4) (:f :g))"#;

  // let data = cirru_edn::parse(String::from(DICT_DEMO2))?;
  // assert_eq!(format!("{}", data), DICT_INLINE2);

  #[allow(clippy::mutable_key_type)]
  let empty: HashMap<Edn, Edn> = HashMap::new();
  assert_eq!(format!("{}", Edn::from(empty)), "({})");

  #[allow(clippy::mutable_key_type)]
  let mut singleton: HashMap<Edn, Edn> = HashMap::new();
  singleton.insert(Edn::tag("a"), Edn::str("b"));
  assert_eq!(format!("{}", Edn::from(singleton)), "({} (:a |b))");

  #[allow(clippy::mutable_key_type)]
  let mut singleton_set: HashSet<Edn> = HashSet::new();
  singleton_set.insert(Edn::sym("a"));
  assert_eq!(format!("{}", Edn::from(singleton_set)), "(#{} 'a)");

  let singleton_vec = vec![Edn::Bool(false)];
  assert_eq!(format!("{}", Edn::from(singleton_vec)), "([] false)");

  let code = Edn::from(vec![Edn::Quote(vec!["a", "b"].into())]);

  assert_eq!(format!("{code}"), "([] (quote (a b)))");
}

#[test]
fn test_reader() -> Result<(), String> {
  assert!(Edn::Bool(true).read_bool()?);
  assert_eq!(Edn::str("a").read_string()?, String::from("a"));
  assert_eq!(Edn::sym("a").read_symbol_string()?, String::from("a"));
  assert_eq!(Edn::tag("a").read_tag_str()?, "a".into());
  assert!((Edn::Number(1.1).read_number()? - 1.1).abs() < f64::EPSILON);
  assert_eq!(
    Edn::from(vec![Edn::Number(1.0)]).view_list()?.get_or_nil(0),
    Edn::Number(1.0)
  );
  assert_eq!(Edn::from(vec![Edn::Number(1.0)]).view_list()?.get_or_nil(1), Edn::Nil);

  #[allow(clippy::mutable_key_type)]
  let mut dict = HashMap::new();
  dict.insert(Edn::tag("k"), Edn::Number(1.1));
  assert!((Edn::from(dict.to_owned()).view_map()?.get_or_nil("k").read_number()? - 1.1).abs() < f64::EPSILON);
  assert_eq!(Edn::from(dict).view_map()?.get_or_nil("k2"), Edn::Nil);
  Ok(())
}

#[test]
fn test_buffer() -> Result<(), String> {
  assert_eq!(Edn::Buffer(vec![]), cirru_edn::parse("buf").unwrap());
  assert_eq!(Edn::Buffer(vec![]), cirru_edn::parse("buf |").unwrap());
  assert_eq!(Edn::Buffer(vec![]), cirru_edn::parse("buf (; empty) |").unwrap());
  assert_eq!(Edn::Buffer(vec![1]), cirru_edn::parse("buf 01").unwrap());
  assert_eq!(Edn::Buffer(vec![255]), cirru_edn::parse("buf ff").unwrap());
  assert_eq!(Edn::Buffer(vec![10]), cirru_edn::parse("buf 0a").unwrap());

  // Legacy multi-token and uppercase hex
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf 01 ff a2").unwrap()
  );
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf 01 FF A2").unwrap()
  );

  // Compact single-node hex (bare and pipe-prefixed, lowercase and uppercase)
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf 01ffa2").unwrap()
  );
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf |01ffa2").unwrap()
  );
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf 01FFA2").unwrap()
  );
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf |01FFA2").unwrap()
  );
  assert_eq!(
    Edn::Buffer(vec![0x01, 0xff, 0xa2]),
    cirru_edn::parse("buf (; comment) |01ffa2").unwrap()
  );

  // Invalid buffer inputs: odd length, invalid hex, nested list
  assert!(cirru_edn::parse("buf 01f").is_err());
  assert!(cirru_edn::parse("buf |01f").is_err());
  assert!(cirru_edn::parse("buf zz").is_err());
  assert!(cirru_edn::parse("buf |zz").is_err());
  assert!(cirru_edn::parse("buf 01 zz").is_err());
  assert!(cirru_edn::parse("buf 01 ffa2").is_err());
  assert!(cirru_edn::parse("buf (01)").is_err());

  // Default format() stays compatible with <= 0.8.2 readers
  assert_eq!(
    cirru_edn::format(&Edn::Buffer(vec![]), true).unwrap().trim(),
    String::from("buf")
  );
  assert_eq!(
    cirru_edn::format(&Edn::Buffer(vec![1]), true).unwrap().trim(),
    String::from("buf 01")
  );
  assert_eq!(
    cirru_edn::format(&Edn::Buffer(vec![255]), true).unwrap().trim(),
    String::from("buf ff")
  );
  assert_eq!(
    cirru_edn::format(&Edn::Buffer(vec![10]), true).unwrap().trim(),
    String::from("buf 0a")
  );
  assert_eq!(
    cirru_edn::format(&Edn::Buffer(vec![0x01, 0xff, 0xa2]), true)
      .unwrap()
      .trim(),
    String::from("buf 01 ff a2")
  );

  // Opt-in compact format_compact() / cirru_compact()
  assert_eq!(
    cirru_edn::format_compact(&Edn::Buffer(vec![]), true).unwrap().trim(),
    String::from("buf")
  );
  assert_eq!(
    cirru_edn::format_compact(&Edn::Buffer(vec![0x01, 0xff, 0xa2]), true)
      .unwrap()
      .trim(),
    String::from("buf 01ffa2")
  );

  // Nested compact buffer round-trip
  let nested = Edn::map_from_iter([(
    Edn::tag("payload"),
    Edn::Buffer(vec![0x00, 0x0a, 0xde, 0xad, 0xbe, 0xef]),
  )]);
  let compact_str = cirru_edn::format_compact(&nested, true)?;
  assert!(compact_str.contains("000adeadbeef"));
  assert_eq!(cirru_edn::parse(&compact_str).unwrap(), nested);

  // Default format round-trip
  let legacy_str = cirru_edn::format(&nested, true)?;
  assert!(legacy_str.contains("00 0a de ad be ef"));
  assert_eq!(cirru_edn::parse(&legacy_str).unwrap(), nested);

  Ok(())
}

#[test]
fn test_number_hash_and_eq_consistency() {
  use std::collections::hash_map::DefaultHasher;
  use std::hash::{Hash, Hasher};

  fn hash_edn(v: &Edn) -> u64 {
    let mut hasher = DefaultHasher::new();
    v.hash(&mut hasher);
    hasher.finish()
  }

  // -0.0 and +0.0 must be equal and hash identically
  let pos_zero = Edn::Number(0.0);
  let neg_zero = Edn::Number(-0.0);
  assert_eq!(pos_zero, neg_zero);
  assert_eq!(hash_edn(&pos_zero), hash_edn(&neg_zero));

  let mut map = cirru_edn::EdnMapView::default();
  map.insert(pos_zero.clone(), Edn::str("zero"));
  assert_eq!(map.0.get(&neg_zero), Some(&Edn::str("zero")));

  let mut set = cirru_edn::EdnSetView::default();
  set.insert(pos_zero);
  set.insert(neg_zero);
  assert_eq!(set.len(), 1);

  // Negative and fractional numbers must not collide on hash(0)
  let samples = [
    -1000.0, -2.5, -1.0, -0.5, -0.001, 0.0, 0.001, 0.25, 0.5, 0.75, 0.99, 1.0, 42.0,
  ];
  let mut hashes = HashSet::new();
  #[allow(clippy::mutable_key_type)]
  let mut num_map: HashMap<Edn, Edn> = HashMap::new();
  for &n in &samples {
    let key = Edn::Number(n);
    hashes.insert(hash_edn(&key));
    num_map.insert(key, Edn::str(format!("v:{n}")));
  }
  assert_eq!(hashes.len(), samples.len());
  assert_eq!(num_map.len(), samples.len());
  for &n in &samples {
    assert_eq!(num_map.get(&Edn::Number(n)), Some(&Edn::str(format!("v:{n}"))));
  }

  // NaN and infinities satisfy Eq/Hash reflexivity
  let nan_a = Edn::Number(f64::NAN);
  let nan_b = Edn::Number(f64::from_bits(f64::NAN.to_bits() | 1));
  assert_eq!(nan_a, nan_b);
  assert_eq!(hash_edn(&nan_a), hash_edn(&nan_b));
  assert_eq!(Edn::Number(f64::INFINITY), Edn::Number(f64::INFINITY));
  assert_eq!(Edn::Number(f64::NEG_INFINITY), Edn::Number(f64::NEG_INFINITY));
  assert_ne!(Edn::Number(f64::INFINITY), Edn::Number(f64::NEG_INFINITY));
}

#[test]
fn test_exact_safe_integer_helpers() {
  // Valid i64 boundaries
  for n in [0_i64, 1, -1, 42, -42, Edn::MAX_SAFE_INT, Edn::MIN_SAFE_INT] {
    let edn = Edn::from_i64_exact(n).expect("in-range i64 should succeed");
    assert_eq!(edn.read_i64_exact().expect("round-trip i64 should succeed"), n);
  }
  assert_eq!(Edn::Number(-0.0).read_i64_exact(), Ok(0));

  // Out-of-range i64 rejected
  assert!(Edn::from_i64_exact(Edn::MAX_SAFE_INT + 1).is_err());
  assert!(Edn::from_i64_exact(Edn::MIN_SAFE_INT - 1).is_err());
  assert!(Edn::from_i64_exact(i64::MAX).is_err());
  assert!(Edn::from_i64_exact(i64::MIN).is_err());

  // Out-of-range, fractional, non-finite, and non-number Edn values rejected by read_i64_exact
  assert!(Edn::Number((Edn::MAX_SAFE_INT + 1) as f64).read_i64_exact().is_err());
  assert!(Edn::Number((Edn::MIN_SAFE_INT - 1) as f64).read_i64_exact().is_err());
  assert!(Edn::Number(1.5).read_i64_exact().is_err());
  assert!(Edn::Number(-0.25).read_i64_exact().is_err());
  assert!(Edn::Number(f64::NAN).read_i64_exact().is_err());
  assert!(Edn::Number(f64::INFINITY).read_i64_exact().is_err());
  assert!(Edn::Number(f64::NEG_INFINITY).read_i64_exact().is_err());
  assert!(Edn::str("42").read_i64_exact().is_err());

  // Valid u64 boundaries
  for n in [0_u64, 1, 42, Edn::MAX_SAFE_INT as u64] {
    let edn = Edn::from_u64_exact(n).expect("in-range u64 should succeed");
    assert_eq!(edn.read_u64_exact().expect("round-trip u64 should succeed"), n);
  }
  assert_eq!(Edn::Number(-0.0).read_u64_exact(), Ok(0));

  // Out-of-range / negative u64 rejected
  assert!(Edn::from_u64_exact(Edn::MAX_SAFE_INT as u64 + 1).is_err());
  assert!(Edn::from_u64_exact(u64::MAX).is_err());
  assert!(Edn::Number(-1.0).read_u64_exact().is_err());
  assert!(Edn::Number((Edn::MAX_SAFE_INT + 1) as f64).read_u64_exact().is_err());
  assert!(Edn::Number(1.5).read_u64_exact().is_err());
  assert!(Edn::Number(f64::NAN).read_u64_exact().is_err());
  assert!(Edn::Number(f64::INFINITY).read_u64_exact().is_err());
  assert!(Edn::Nil.read_u64_exact().is_err());
}

#[test]
fn test_string_order() -> Result<(), String> {
  #[allow(clippy::mutable_key_type)]
  let mut data: HashMap<Edn, Edn> = HashMap::new();
  data.insert(Edn::tag("a"), Edn::Number(1.0));
  data.insert(Edn::tag("c"), Edn::Number(2.0));
  data.insert(Edn::tag("b"), Edn::Number(3.0));
  data.insert(Edn::tag("Z"), Edn::Number(4.0));
  assert_eq!(
    cirru_edn::format(&Edn::from(data), true).unwrap().trim(),
    "{} (:Z 4) (:a 1) (:b 3) (:c 2)".to_owned()
  );

  #[allow(clippy::mutable_key_type)]
  let mut data2: HashMap<Edn, Edn> = HashMap::new();
  data2.insert(Edn::str("a"), Edn::Number(1.0));
  data2.insert(Edn::str("c"), Edn::Number(2.0));
  data2.insert(Edn::str("b"), Edn::Number(3.0));
  data2.insert(Edn::str("Z"), Edn::Number(4.0));
  assert_eq!(
    cirru_edn::format(&Edn::from(data2), true).unwrap().trim(),
    "{} (|Z 4) (|a 1) (|b 3) (|c 2)".to_owned()
  );

  #[allow(clippy::mutable_key_type)]
  let mut v: HashSet<Edn> = HashSet::new();
  v.insert(Edn::tag("a"));
  v.insert(Edn::tag("1"));
  v.insert(Edn::tag("z"));
  assert_eq!(Ok(Edn::from(v)), cirru_edn::parse("#{} :z :a :1"));
  Ok(())
}

#[test]
fn test_format_record() -> Result<(), String> {
  let record = Edn::Struct(EdnStructView {
    name: Arc::from("Demo"),
    pairs: vec![
      (EdnTag::new("a"), Edn::Number(1.0)),
      (
        EdnTag::new("c"),
        Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0), Edn::Number(3.0)]),
      ),
      (EdnTag::new("b"), Edn::Number(2.0)),
      (EdnTag::new("d"), Edn::Number(3.0)),
    ],
  });
  assert_eq!(
    cirru_edn::format(&record, true)?,
    "\n%{} 'Demo (:a 1) (:b 2) (:d 3)\n  :c $ [] 1 2 3\n"
  );

  let record_unstable_order = Edn::Struct(EdnStructView {
    name: Arc::from("Demo"),
    pairs: vec![
      (
        EdnTag::new("c"),
        Edn::from(vec![Edn::Number(1.0), Edn::Number(2.0), Edn::Number(3.0)]),
      ),
      (EdnTag::new("d"), Edn::Number(3.0)),
      (EdnTag::new("b"), Edn::Number(2.0)),
      (EdnTag::new("a"), Edn::Number(1.0)),
    ],
  });

  assert_eq!(
    cirru_edn::format(&record_unstable_order, true)?,
    "\n%{} 'Demo (:a 1) (:b 2) (:d 3)\n  :c $ [] 1 2 3\n"
  );

  Ok(())
}

#[test]
fn test_iter() -> Result<(), String> {
  let xs = vec![
    Edn::from(1u8),
    2u8.into(),
    3u8.into(),
    4u8.into(),
    5u8.into(),
    6u8.into(),
    7u8.into(),
    8u8.into(),
    9u8.into(),
  ];
  let data = Edn::from(xs);
  for item in &data.view_list()? {
    println!("{item:?}");
  }
  Ok(())
}
