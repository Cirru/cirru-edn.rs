mod any_ref;
mod list;
mod map;
mod record;
mod set;
mod tuple;

use std::{
  cmp::{
    Eq,
    Ordering::{self, *},
  },
  collections::{HashMap, HashSet},
  convert::{TryFrom, TryInto},
  fmt::{self, Write},
  hash::{Hash, Hasher},
  iter::FromIterator,
  ptr,
  sync::Arc,
};

use cirru_parser::Cirru;

pub use self::tuple::EdnEnumView;
pub use any_ref::{DynEq, EdnAnyRef};
pub use list::EdnListView;
pub use map::EdnMapView;
pub use record::EdnStructView;
pub use set::EdnSetView;

use crate::tag::EdnTag;

/// Extensible Data Notation (EDN) value representation.
///
/// This enum represents all possible EDN data types that can be expressed
/// in Cirru syntax. It provides a rich set of data types for representing
/// structured data, including primitives, collections, and special constructs.
///
/// # Data Types
///
/// - **Primitives**: `Nil`, `Bool`, `Number`, `Str`
/// - **Named values**: `Symbol`, `Tag` (similar to keywords in other EDN implementations)
/// - **Collections**: `List`, `Set`, `Map`, `Struct`
/// - **Special constructs**: `Quote`, `Enum`, `Buffer`, `Atom`
/// - **Runtime references**: `AnyRef` (for holding arbitrary Rust data)
///
/// # Examples
///
/// ```
/// use cirru_edn::Edn;
/// use std::collections::HashMap;
///
/// // Create primitive values
/// let nil_val = Edn::Nil;
/// let bool_val = Edn::Bool(true);
/// let num_val = Edn::Number(42.0);
/// let str_val = Edn::str("hello");
///
/// // Create named values
/// let symbol_val = Edn::sym("my-symbol");
/// let tag_val = Edn::tag("keyword");
///
/// // Create collections
/// let list_val = Edn::List(vec![
///     Edn::Number(1.0),
///     Edn::Number(2.0),
///     Edn::Number(3.0),
/// ].into());
///
/// let map_val = Edn::map_from_iter([
///     (Edn::tag("name"), Edn::str("Alice")),
///     (Edn::tag("age"), Edn::Number(30.0)),
/// ]);
///
/// // Create an enum value
/// let enum_value = Edn::enum_value(
///     "user",
///     vec![Edn::str("john"), Edn::Number(25.0)]
/// );
/// ```
#[derive(fmt::Debug, Clone)]
pub enum Edn {
  /// Represents null/nil value. Rendered as `nil` in Cirru syntax.
  Nil,
  /// Boolean value. Rendered as `true` or `false` in Cirru syntax.
  Bool(bool),
  /// Floating-point number. All numbers in EDN are represented as f64.
  Number(f64),
  /// Symbol - an identifier that can be used for variable names, function names, etc.
  /// Rendered with a leading single quote, e.g., `'my-symbol`.
  Symbol(Arc<str>),
  /// Tag (formerly called keyword) - a named constant often used as map keys or enums.
  /// Rendered with a leading colon, e.g., `:my-tag`.
  Tag(EdnTag),
  /// String value. Rendered with a leading pipe character for simple strings,
  /// or quoted with escape sequences for complex strings.
  Str(Arc<str>), // name collision
  /// Quoted Cirru code that is not evaluated. Used to represent code as data.
  Quote(Cirru),
  /// Enum - a tagged union type with a variant and optional extra values.
  /// Useful for discriminated unions and algebraic data types.
  Enum(EdnEnumView),
  /// Ordered sequence of values. Rendered as `([] item1 item2 ...)`.
  List(EdnListView),
  /// Unordered collection of unique values. Rendered as `(#{} item1 item2 ...)`.
  Set(EdnSetView),
  /// Key-value mapping. Rendered as `({} (key1 value1) (key2 value2) ...)`.
  Map(EdnMapView),
  /// Struct - a structured data type with a type name and named fields.
  /// Similar to structs in other languages.
  Struct(EdnStructView),
  /// Binary data buffer. Rendered as `(buf 01 ff a2 ...)` with hex values.
  Buffer(Vec<u8>),
  /// Reference to arbitrary Rust data that cannot be serialized to EDN.
  /// Useful for holding runtime objects and opaque handles.
  AnyRef(EdnAnyRef),
  /// Atomic reference to another EDN value. Used for mutable references
  /// and sharing data structures.
  Atom(Box<Edn>),
}

impl fmt::Display for Edn {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Nil => f.write_str("nil"),
      Self::Bool(v) => f.write_fmt(format_args!("{v}")),
      Self::Number(n) => f.write_fmt(format_args!("{n}")),
      Self::Symbol(s) => f.write_fmt(format_args!("'{s}")),
      Self::Tag(s) => f.write_fmt(format_args!(":{s}")),
      Self::Str(s) => {
        if is_simple_token(s) {
          f.write_fmt(format_args!("|{s}"))
        } else {
          f.write_str("\"|")?;
          for c in s.chars() {
            if is_simple_char(c) {
              f.write_char(c)?;
            } else {
              f.write_str(&c.escape_default().to_string())?;
            }
          }
          f.write_char('"')
        }
      }
      Self::Quote(v) => f.write_fmt(format_args!("(quote {v})")),
      Self::Enum(EdnEnumView {
        variant,
        type_name,
        extra,
      }) => {
        let mut extra_str = String::new();
        for item in extra {
          extra_str.push(' ');
          extra_str.push_str(&item.to_string());
        }

        if let Some(et) = type_name {
          f.write_fmt(format_args!("(%:: '{et} '{variant}{extra_str})"))
        } else {
          f.write_fmt(format_args!("(:: '{variant}{extra_str})"))
        }
      }
      Self::List(EdnListView(xs)) => {
        f.write_str("([]")?;
        for x in xs {
          f.write_fmt(format_args!(" {x}"))?;
        }
        f.write_str(")")
      }
      Self::Set(xs) => {
        f.write_str("(#{}")?;
        for x in &xs.0 {
          f.write_fmt(format_args!(" {x}"))?;
        }
        f.write_str(")")
      }
      Self::Map(xs) => {
        f.write_str("({}")?;
        for (k, v) in &xs.0 {
          f.write_fmt(format_args!(" ({k} {v})"))?;
        }
        f.write_str(")")
      }
      Self::Struct(EdnStructView { name, pairs: entries }) => {
        f.write_fmt(format_args!("(%{{}} '{name}"))?;

        for entry in entries {
          f.write_fmt(format_args!(" ({} {})", Edn::Tag(entry.0.to_owned()), entry.1))?;
        }

        f.write_str(")")
      }
      Self::Buffer(buf) => {
        f.write_str("(buf")?;
        for b in buf {
          write!(f, " {b:02x}")?;
        }
        f.write_str(")")
      }
      Self::AnyRef(_r) => f.write_str("(any-ref ...)"),
      Self::Atom(a) => f.write_fmt(format_args!("(atom {a})")),
    }
  }
}

/// check if a char is simple enough to be printed without quotes
pub fn is_simple_char(c: char) -> bool {
  matches!(c, '0'..='9' | 'A'..='Z' | 'a'..='z' | '-' | '?' | '.' | '$' | ',' | '\'') || cjk::is_cjk_codepoint(c)
}

fn is_simple_token(tok: &str) -> bool {
  for s in tok.chars() {
    if !is_simple_char(s) {
      return false;
    }
  }
  true
}

/// Return canonical IEEE-754 bits for `f64` so `Hash` and `Eq` stay consistent:
/// both `-0.0` and `+0.0` map to `0u64`, and all NaN payloads map to a single canonical bit pattern.
#[inline]
fn canonical_f64_bits(n: f64) -> u64 {
  if n == 0.0 {
    0u64
  } else if n.is_nan() {
    f64::NAN.to_bits()
  } else {
    n.to_bits()
  }
}

impl Hash for Edn {
  fn hash<H>(&self, _state: &mut H)
  where
    H: Hasher,
  {
    match self {
      Self::Nil => "nil:".hash(_state),
      Self::Bool(v) => {
        "bool:".hash(_state);
        v.hash(_state);
      }
      Self::Number(n) => {
        "number:".hash(_state);
        canonical_f64_bits(*n).hash(_state);
      }
      Self::Symbol(s) => {
        "symbol:".hash(_state);
        s.hash(_state);
      }
      Self::Tag(s) => {
        "tag:".hash(_state);
        s.hash(_state);
      }
      Self::Str(s) => {
        "string:".hash(_state);
        s.hash(_state);
      }
      Self::Quote(v) => {
        "quote:".hash(_state);
        v.hash(_state);
      }
      Self::Enum(EdnEnumView {
        variant: pair,
        type_name,
        extra,
      }) => {
        "tuple".hash(_state);
        pair.hash(_state);
        type_name.hash(_state);
        extra.hash(_state);
      }
      Self::List(v) => {
        "list:".hash(_state);
        v.hash(_state);
      }
      Self::Set(v) => {
        "set:".hash(_state);
        // TODO order for set is stable
        for x in &v.0 {
          x.hash(_state)
        }
      }
      Self::Map(v) => {
        "map:".hash(_state);
        // TODO order for map is not stable
        for x in &v.0 {
          x.hash(_state)
        }
      }
      Self::Struct(EdnStructView { name, pairs: entries }) => {
        "record:".hash(_state);
        name.hash(_state);
        entries.hash(_state);
      }
      Self::Buffer(buf) => {
        "buffer:".hash(_state);
        for b in buf {
          b.hash(_state);
        }
      }
      Self::AnyRef(h) => {
        "any-ref:".hash(_state);
        ptr::hash(h, _state);
      }
      Self::Atom(a) => {
        "atom:".hash(_state);
        a.hash(_state);
      }
    }
  }
}

impl Ord for Edn {
  fn cmp(&self, other: &Self) -> Ordering {
    match (self, other) {
      (Self::Nil, Self::Nil) => Equal,
      (Self::Nil, _) => Less,
      (_, Self::Nil) => Greater,

      (Self::Bool(a), Self::Bool(b)) => a.cmp(b),
      (Self::Bool(_), _) => Less,
      (_, Self::Bool(_)) => Greater,

      (Self::Number(a), Self::Number(b)) => match (a.is_nan(), b.is_nan()) {
        (true, true) => Equal,
        (true, false) => Greater,
        (false, true) => Less,
        (false, false) => {
          if a < b {
            Less
          } else if a > b {
            Greater
          } else {
            Equal
          }
        }
      },
      (Self::Number(_), _) => Less,
      (_, Self::Number(_)) => Greater,

      (Self::Symbol(a), Self::Symbol(b)) => a.cmp(b),
      (Self::Symbol(_), _) => Less,
      (_, Self::Symbol(_)) => Greater,

      (Self::Tag(a), Self::Tag(b)) => a.cmp(b),
      (Self::Tag(_), _) => Less,
      (_, Self::Tag(_)) => Greater,

      (Self::Str(a), Self::Str(b)) => a.cmp(b),
      (Self::Str(_), _) => Less,
      (_, Self::Str(_)) => Greater,

      (Self::Quote(a), Self::Quote(b)) => a.cmp(b),
      (Self::Quote(_), _) => Less,
      (_, Self::Quote(_)) => Greater,

      (Self::Enum(a), Self::Enum(b)) => a.cmp(b),
      (Self::Enum(..), _) => Less,
      (_, Self::Enum(..)) => Greater,

      (Self::List(a), Self::List(b)) => a.cmp(b),
      (Self::List(_), _) => Less,
      (_, Self::List(_)) => Greater,

      (Self::Buffer(a), Self::Buffer(b)) => a.cmp(b),
      (Self::Buffer(_), _) => Less,
      (_, Self::Buffer(_)) => Greater,

      (Self::Set(a), Self::Set(b)) => match a.len().cmp(&b.len()) {
        Equal => unreachable!("TODO sets are not cmp ed"), // TODO
        a => a,
      },
      (Self::Set(_), _) => Less,
      (_, Self::Set(_)) => Greater,

      (Self::Map(a), Self::Map(b)) => {
        match a.len().cmp(&b.len()) {
          Equal => unreachable!("TODO maps are not cmp ed {:?} {:?}", a, b), // TODO
          a => a,
        }
      }
      (Self::Map(_), _) => Less,
      (_, Self::Map(_)) => Greater,

      (
        Self::Struct(EdnStructView {
          name: name1,
          pairs: entries1,
        }),
        Self::Struct(EdnStructView {
          name: name2,
          pairs: entries2,
        }),
      ) => name1.cmp(name2).then_with(|| entries1.cmp(entries2)),

      (Self::Struct(..), _) => Less,
      (_, Self::Struct(..)) => Greater,

      (Self::Atom(a), Self::Atom(b)) => a.cmp(b),
      (Self::Atom(_), _) => Less,
      (_, Self::Atom(_)) => Greater,

      (Self::AnyRef(a), Self::AnyRef(b)) => {
        if ptr::eq(a, b) {
          Equal
        } else {
          unreachable!("anyref are not cmp ed {:?} {:?}", a, b)
        }
      }
    }
  }
}

impl PartialOrd for Edn {
  fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
    Some(self.cmp(other))
  }
}

impl Eq for Edn {}

impl PartialEq for Edn {
  fn eq(&self, other: &Self) -> bool {
    match (self, other) {
      (Self::Nil, Self::Nil) => true,
      (Self::Bool(a), Self::Bool(b)) => a == b,
      (Self::Number(a), Self::Number(b)) => canonical_f64_bits(*a) == canonical_f64_bits(*b),
      (Self::Symbol(a), Self::Symbol(b)) => a == b,
      (Self::Tag(a), Self::Tag(b)) => a == b,
      (Self::Str(a), Self::Str(b)) => a == b,
      (Self::Quote(a), Self::Quote(b)) => a == b,
      (Self::Enum(a), Self::Enum(b)) => a == b,
      (Self::List(a), Self::List(b)) => a == b,
      (Self::Buffer(a), Self::Buffer(b)) => a == b,
      (Self::Set(a), Self::Set(b)) => a == b,
      (Self::Map(a), Self::Map(b)) => a == b,
      (Self::Struct(a), Self::Struct(b)) => a == b,
      (Self::AnyRef(a), Self::AnyRef(b)) => a == b,
      (Self::Atom(a), Self::Atom(b)) => a == b,
      (_, _) => false,
    }
  }
}

/// Support reading from EDN
impl Edn {
  /// create new string
  pub fn str<T: Into<Arc<str>>>(s: T) -> Self {
    Edn::Str(s.into())
  }
  /// create new tag
  pub fn tag<T: Into<Arc<str>>>(s: T) -> Self {
    Edn::Tag(EdnTag::new(s.into()))
  }
  /// create new symbol
  pub fn sym<T: Into<Arc<str>>>(s: T) -> Self {
    Edn::Symbol(s.into())
  }
  /// Create an enum value without a nominal enum type.
  pub fn enum_value(variant: impl Into<Arc<str>>, extra: Vec<Self>) -> Self {
    Edn::Enum(EdnEnumView {
      variant: variant.into(),
      type_name: None,
      extra,
    })
  }
  /// Create a nominal enum value from a type and variant symbol.
  pub fn typed_enum(type_name: impl Into<Arc<str>>, variant: impl Into<Arc<str>>, extra: Vec<Self>) -> Self {
    Edn::Enum(EdnEnumView {
      variant: variant.into(),
      type_name: Some(type_name.into()),
      extra,
    })
  }
  /// create any-ref
  pub fn any_ref<T: ToOwned + DynEq + 'static>(d: T) -> Self {
    Edn::AnyRef(EdnAnyRef::new(d))
  }
  pub fn is_literal(&self) -> bool {
    matches!(
      self,
      Self::Nil | Self::Bool(_) | Self::Number(_) | Self::Symbol(_) | Self::Tag(_) | Self::Str(_)
    )
  }

  /// Create a map from an iterator of key-value pairs
  pub fn map_from_iter<T: IntoIterator<Item = (Edn, Edn)>>(pairs: T) -> Self {
    Self::Map(EdnMapView(HashMap::from_iter(pairs)))
  }

  /// Create a struct from a symbol name and field pairs.
  pub fn struct_from_pairs(name: impl Into<Arc<str>>, pairs: &[(EdnTag, Edn)]) -> Self {
    Self::Struct(EdnStructView {
      name: name.into(),
      pairs: pairs.to_vec(),
    })
  }

  /// Extract the string value, returning an owned String
  pub fn read_string(&self) -> Result<String, String> {
    match self {
      Edn::Str(s) => Ok((**s).to_owned()),
      a => Err(format!("failed to convert to string: {a}")),
    }
  }

  /// Extract the symbol value as an owned String
  pub fn read_symbol_string(&self) -> Result<String, String> {
    match self {
      Edn::Symbol(s) => Ok((**s).to_owned()),
      a => Err(format!("failed to convert to symbol: {a}")),
    }
  }

  /// Extract the string value as an Arc<str>
  pub fn read_str(&self) -> Result<Arc<str>, String> {
    match self {
      Edn::Str(s) => Ok(s.to_owned()),
      a => Err(format!("failed to convert to string: {a}")),
    }
  }

  /// Extract the symbol value as an Arc<str>
  pub fn read_symbol_str(&self) -> Result<Arc<str>, String> {
    match self {
      Edn::Symbol(s) => Ok(s.to_owned()),
      a => Err(format!("failed to convert to symbol: {a}")),
    }
  }

  /// Extract the tag value as an Arc<str>
  pub fn read_tag_str(&self) -> Result<Arc<str>, String> {
    match self {
      Edn::Tag(s) => Ok(s.arc_str()),
      a => Err(format!("failed to convert to tag: {a}")),
    }
  }

  /// Extract the boolean value
  pub fn read_bool(&self) -> Result<bool, String> {
    match self {
      Edn::Bool(b) => Ok(*b),
      a => Err(format!("failed to convert to bool: {a}")),
    }
  }

  /// Maximum integer representable losslessly in IEEE-754 `f64` (`2^53 - 1`).
  pub const MAX_SAFE_INT: i64 = (1_i64 << 53) - 1;

  /// Minimum integer representable losslessly in IEEE-754 `f64` (`-(2^53 - 1)`).
  pub const MIN_SAFE_INT: i64 = -Self::MAX_SAFE_INT;

  /// Create an `Edn::Number` from an `i64` only if it fits losslessly within
  /// the IEEE-754 safe integer range `-(2^53 - 1)..=(2^53 - 1)`.
  pub fn from_i64_exact(n: i64) -> Result<Self, String> {
    if !(Self::MIN_SAFE_INT..=Self::MAX_SAFE_INT).contains(&n) {
      return Err(format!(
        "integer {n} is outside exact IEEE-754 safe integer range {}..={}",
        Self::MIN_SAFE_INT,
        Self::MAX_SAFE_INT
      ));
    }
    Ok(Edn::Number(n as f64))
  }

  /// Create an `Edn::Number` from a `u64` only if it fits losslessly within
  /// the IEEE-754 safe integer range `0..=(2^53 - 1)`.
  pub fn from_u64_exact(n: u64) -> Result<Self, String> {
    if n > Self::MAX_SAFE_INT as u64 {
      return Err(format!(
        "unsigned integer {n} is outside exact IEEE-754 safe integer range 0..={}",
        Self::MAX_SAFE_INT
      ));
    }
    Ok(Edn::Number(n as f64))
  }

  /// Extract the numeric value
  pub fn read_number(&self) -> Result<f64, String> {
    match self {
      Edn::Number(n) => Ok(*n),
      a => Err(format!("failed to convert to number: {a}")),
    }
  }

  /// Extract an exact `i64` from an `Edn::Number`, rejecting non-numbers,
  /// non-finite values, fractional values, and integers outside `-(2^53 - 1)..=(2^53 - 1)`.
  pub fn read_i64_exact(&self) -> Result<i64, String> {
    match self {
      Edn::Number(n) => {
        if !n.is_finite() {
          return Err(format!("cannot convert non-finite number to exact i64: {n}"));
        }
        if n.fract() != 0.0 {
          return Err(format!("cannot convert fractional number to exact i64: {n}"));
        }
        if *n < Self::MIN_SAFE_INT as f64 || *n > Self::MAX_SAFE_INT as f64 {
          return Err(format!(
            "number {n} is outside exact IEEE-754 safe integer range {}..={}",
            Self::MIN_SAFE_INT,
            Self::MAX_SAFE_INT
          ));
        }
        Ok(*n as i64)
      }
      a => Err(format!("failed to convert to exact i64: {a}")),
    }
  }

  /// Extract an exact `u64` from an `Edn::Number`, rejecting non-numbers,
  /// non-finite values, negative values, fractional values, and integers above `2^53 - 1`.
  pub fn read_u64_exact(&self) -> Result<u64, String> {
    match self {
      Edn::Number(n) => {
        if !n.is_finite() {
          return Err(format!("cannot convert non-finite number to exact u64: {n}"));
        }
        if n.fract() != 0.0 {
          return Err(format!("cannot convert fractional number to exact u64: {n}"));
        }
        if *n < 0.0 || *n > Self::MAX_SAFE_INT as f64 {
          return Err(format!(
            "number {n} is outside exact IEEE-754 safe integer range 0..={}",
            Self::MAX_SAFE_INT
          ));
        }
        Ok(*n as u64)
      }
      a => Err(format!("failed to convert to exact u64: {a}")),
    }
  }

  /// Extract quoted Cirru code
  pub fn read_quoted_cirru(&self) -> Result<Cirru, String> {
    match self {
      Edn::Quote(c) => Ok(c.to_owned()),
      a => Err(format!("failed to convert to cirru code: {a}")),
    }
  }

  // viewers

  /// get List variant in struct
  pub fn view_list(&self) -> Result<EdnListView, String> {
    match self {
      Edn::List(xs) => Ok((*xs).to_owned()),
      Edn::Nil => Ok(EdnListView::default()),
      a => Err(format!("failed to convert to list: {a}")),
    }
  }

  /// get Map variant in struct
  pub fn view_map(&self) -> Result<EdnMapView, String> {
    match self {
      Edn::Map(xs) => Ok(xs.to_owned()),
      Edn::Nil => Ok(EdnMapView::default()),
      a => Err(format!("failed to convert to map: {a}")),
    }
  }

  /// get Set variant in struct
  pub fn view_set(&self) -> Result<EdnSetView, String> {
    match self {
      Edn::Set(xs) => Ok(xs.to_owned()),
      Edn::Nil => Ok(EdnSetView::default()),
      a => Err(format!("failed to convert to set: {a}")),
    }
  }

  /// Get the struct view.
  pub fn view_struct(&self) -> Result<EdnStructView, String> {
    match self {
      Edn::Struct(EdnStructView { name, pairs }) => Ok(EdnStructView {
        name: name.to_owned(),
        pairs: pairs.to_owned(),
      }),
      value => Err(format!("failed to convert to struct: {value}")),
    }
  }

  /// Get the enum view.
  pub fn view_enum(&self) -> Result<EdnEnumView, String> {
    match self {
      Edn::Enum(EdnEnumView {
        variant,
        type_name,
        extra,
      }) => Ok(EdnEnumView {
        variant: variant.to_owned(),
        type_name: type_name.to_owned(),
        extra: extra.to_owned(),
      }),
      value => Err(format!("failed to convert to enum: {value}")),
    }
  }

  // Additional convenience methods for better Rust API style

  /// Check if the value is nil
  pub fn is_nil(&self) -> bool {
    matches!(self, Edn::Nil)
  }

  /// Check if the value is a boolean
  pub fn is_bool(&self) -> bool {
    matches!(self, Edn::Bool(_))
  }

  /// Check if the value is a number
  pub fn is_number(&self) -> bool {
    matches!(self, Edn::Number(_))
  }

  /// Check if the value is a string
  pub fn is_string(&self) -> bool {
    matches!(self, Edn::Str(_))
  }

  /// Check if the value is a symbol
  pub fn is_symbol(&self) -> bool {
    matches!(self, Edn::Symbol(_))
  }

  /// Check if the value is a tag
  pub fn is_tag(&self) -> bool {
    matches!(self, Edn::Tag(_))
  }

  /// Check if the value is a list
  pub fn is_list(&self) -> bool {
    matches!(self, Edn::List(_))
  }

  /// Check if the value is a set
  pub fn is_set(&self) -> bool {
    matches!(self, Edn::Set(_))
  }

  /// Check if the value is a map
  pub fn is_map(&self) -> bool {
    matches!(self, Edn::Map(_))
  }

  /// Check if the value is a struct.
  pub fn is_struct(&self) -> bool {
    matches!(self, Edn::Struct(_))
  }

  /// Check if the value is an enum.
  pub fn is_enum(&self) -> bool {
    matches!(self, Edn::Enum(_))
  }

  /// Check if the value is a buffer
  pub fn is_buffer(&self) -> bool {
    matches!(self, Edn::Buffer(_))
  }

  /// Check if the value is an atom
  pub fn is_atom(&self) -> bool {
    matches!(self, Edn::Atom(_))
  }

  /// Check if the value is an any-ref
  pub fn is_any_ref(&self) -> bool {
    matches!(self, Edn::AnyRef(_))
  }

  /// Get the type name as a string for debugging/display purposes
  pub fn type_name(&self) -> &'static str {
    match self {
      Edn::Nil => "nil",
      Edn::Bool(_) => "bool",
      Edn::Number(_) => "number",
      Edn::Symbol(_) => "symbol",
      Edn::Tag(_) => "tag",
      Edn::Str(_) => "string",
      Edn::Quote(_) => "quote",
      Edn::Enum(_) => "enum",
      Edn::List(_) => "list",
      Edn::Set(_) => "set",
      Edn::Map(_) => "map",
      Edn::Struct(_) => "struct",
      Edn::Buffer(_) => "buffer",
      Edn::AnyRef(_) => "any-ref",
      Edn::Atom(_) => "atom",
    }
  }

  /// Create an empty list
  pub fn empty_list() -> Self {
    Edn::List(EdnListView::default())
  }

  /// Create an empty map
  pub fn empty_map() -> Self {
    Edn::Map(EdnMapView::default())
  }

  /// Create an empty set
  pub fn empty_set() -> Self {
    Edn::Set(EdnSetView::default())
  }

  /// Try to access list item by index (returns None for non-lists or out-of-bounds)
  pub fn get_list_item(&self, index: usize) -> Option<&Edn> {
    match self {
      Edn::List(list) => list.0.get(index),
      _ => None,
    }
  }

  /// Try to access map value by key (returns None for non-maps or missing keys)
  pub fn get_map_value(&self, key: &Edn) -> Option<&Edn> {
    match self {
      Edn::Map(map) => map.0.get(key),
      _ => None,
    }
  }

  /// Try to access a struct field by tag (returns None for non-structs or missing fields).
  pub fn get_struct_field(&self, field: &EdnTag) -> Option<&Edn> {
    match self {
      Edn::Struct(record) => {
        for (tag, value) in &record.pairs {
          if tag == field {
            return Some(value);
          }
        }
        None
      }
      _ => None,
    }
  }
}

impl TryFrom<Edn> for EdnTag {
  type Error = String;
  fn try_from(x: Edn) -> Result<EdnTag, String> {
    match x {
      Edn::Tag(k) => Ok(k),
      _ => Err(format!("failed to convert to tag: {x}")),
    }
  }
}

impl From<EdnTag> for Edn {
  fn from(k: EdnTag) -> Edn {
    Edn::Tag(k)
  }
}

impl From<&EdnTag> for Edn {
  fn from(k: &EdnTag) -> Edn {
    Edn::Tag(k.to_owned())
  }
}

impl TryFrom<Edn> for String {
  type Error = String;
  fn try_from(x: Edn) -> Result<String, Self::Error> {
    match x {
      Edn::Str(s) => Ok((*s).to_owned()),
      Edn::Symbol(s) => Err(format!("cannot convert symbol {s} into string")),
      Edn::Tag(s) => Ok(s.to_string()),
      a => Err(format!("failed to convert to string: {a}")),
    }
  }
}

impl TryFrom<&Edn> for String {
  type Error = String;
  fn try_from(x: &Edn) -> Result<String, Self::Error> {
    match x {
      Edn::Str(s) => Ok((**s).to_owned()),
      Edn::Symbol(s) => Err(format!("cannot convert symbol {s} into string")),
      Edn::Tag(s) => Ok(s.to_string()),
      a => Err(format!("failed to convert to string: {a}")),
    }
  }
}

impl From<String> for Edn {
  fn from(x: String) -> Self {
    Edn::Str(x.into())
  }
}

impl From<&str> for Edn {
  fn from(x: &str) -> Self {
    Edn::Str(x.into())
  }
}

impl From<Box<str>> for Edn {
  fn from(x: Box<str>) -> Self {
    Edn::Str(x.into())
  }
}

impl From<&Box<str>> for Edn {
  fn from(x: &Box<str>) -> Self {
    Edn::Str((**x).into())
  }
}

impl TryFrom<Edn> for Arc<str> {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Str(s) => Ok((*s).into()),
      Edn::Tag(s) => Ok(s.arc_str()),
      a => Err(format!("failed to convert to arc str: {a}")),
    }
  }
}

impl From<Arc<str>> for Edn {
  fn from(x: Arc<str>) -> Self {
    Edn::Str((*x).into())
  }
}

impl From<&Arc<str>> for Edn {
  fn from(x: &Arc<str>) -> Self {
    Edn::Str((**x).into())
  }
}

impl TryFrom<Edn> for bool {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Bool(s) => Ok(s),
      a => Err(format!("failed to convert to bool: {a}")),
    }
  }
}

impl From<bool> for Edn {
  fn from(x: bool) -> Self {
    Edn::Bool(x)
  }
}

impl From<&bool> for Edn {
  fn from(x: &bool) -> Self {
    Edn::Bool(*x)
  }
}

impl TryFrom<Edn> for f64 {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Number(s) => Ok(s),
      a => Err(format!("failed to convert to number: {a}")),
    }
  }
}

impl From<f64> for Edn {
  fn from(x: f64) -> Self {
    Edn::Number(x)
  }
}

impl From<&f64> for Edn {
  fn from(x: &f64) -> Self {
    Edn::Number(*x)
  }
}

impl TryFrom<Edn> for f32 {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Number(s) => Ok(s as f32),
      a => Err(format!("failed to convert to number: {a}")),
    }
  }
}

impl From<f32> for Edn {
  fn from(x: f32) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&f32> for Edn {
  fn from(x: &f32) -> Self {
    Edn::Number(*x as f64)
  }
}

impl TryFrom<Edn> for i64 {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Number(s) => Ok(s as i64),
      a => Err(format!("failed to convert to number: {a}")),
    }
  }
}

impl From<i64> for Edn {
  fn from(x: i64) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&i64> for Edn {
  fn from(x: &i64) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<u8> for Edn {
  fn from(x: u8) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&u8> for Edn {
  fn from(x: &u8) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<usize> for Edn {
  fn from(x: usize) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<i32> for Edn {
  fn from(x: i32) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&i32> for Edn {
  fn from(x: &i32) -> Self {
    Edn::Number(*x as f64)
  }
}

impl TryFrom<Edn> for u8 {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Number(s) => {
        if s >= u8::MIN as f64 && s <= u8::MAX as f64 && s.fract().abs() <= f64::EPSILON {
          Ok(s as u8)
        } else {
          Err(format!("invalid u8 value: {s}"))
        }
      }
      a => Err(format!("failed to convert to u8: {a}")),
    }
  }
}

impl From<i8> for Edn {
  fn from(x: i8) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&i8> for Edn {
  fn from(x: &i8) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<&[Edn]> for Edn {
  fn from(xs: &[Edn]) -> Self {
    Edn::List(EdnListView(xs.to_vec()))
  }
}

impl TryFrom<Edn> for i8 {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Number(s) => {
        if s >= i8::MIN as f64 && s <= i8::MAX as f64 && s.fract().abs() <= f64::EPSILON {
          Ok(s as i8)
        } else {
          Err(format!("invalid i8 value: {s}"))
        }
      }
      a => Err(format!("failed to convert to i8: {a}")),
    }
  }
}

impl From<Cirru> for Edn {
  fn from(x: Cirru) -> Self {
    Edn::Quote(x)
  }
}

impl From<&Cirru> for Edn {
  fn from(x: &Cirru) -> Self {
    Edn::Quote(x.to_owned())
  }
}

impl TryFrom<Edn> for Cirru {
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Quote(s) => Ok(s),
      a => Err(format!("failed to convert to cirru code: {a}")),
    }
  }
}

impl<T> TryFrom<Edn> for Vec<T>
where
  T: TryFrom<Edn, Error = String>,
{
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::List(xs) => {
        let mut ys = Vec::new();
        for x in xs.0 {
          let y = x.try_into()?;
          ys.push(y);
        }
        Ok(ys)
      }
      Edn::Nil => Ok(vec![]),
      a => Err(format!("failed to convert to vec: {a}")),
    }
  }
}

/// `Option<T>` is a special case to convert since it has it's own implementation in core.
/// To handle `Edn::Nil` which is dynamically typed, some code like this is required:
/// ```ignore
/// {
///   let v = value.map_get("<FIELD_NAME>")?;
///   if v == Edn::Nil {
///     None
///   } else {
///     Some(v.try_into()?)
///   }
/// }
/// ```
impl<T> From<Option<T>> for Edn
where
  T: Into<Edn>,
{
  fn from(xs: Option<T>) -> Self {
    match xs {
      Some(x) => x.into(),
      None => Edn::Nil,
    }
  }
}

impl<'a, T> From<&'a Option<&'a T>> for Edn
where
  T: Into<Edn> + Clone,
{
  fn from(xs: &'a Option<&'a T>) -> Self {
    match xs {
      Some(x) => (*x).to_owned().into(),
      None => Edn::Nil,
    }
  }
}

impl<T> From<Vec<T>> for Edn
where
  T: Into<Edn>,
{
  fn from(xs: Vec<T>) -> Self {
    Edn::List(EdnListView(xs.into_iter().map(|x| x.into()).collect()))
  }
}

impl<'a, T> From<&'a Vec<&'a T>> for Edn
where
  T: Into<Edn> + Clone,
{
  fn from(xs: &'a Vec<&'a T>) -> Self {
    Edn::List(EdnListView(xs.iter().map(|x| (*x).to_owned().into()).collect()))
  }
}

impl<'a, T> From<&'a [&'a T]> for Edn
where
  T: Into<Edn> + Clone,
{
  fn from(xs: &'a [&'a T]) -> Self {
    Edn::List(EdnListView(xs.iter().map(|x| (*x).to_owned().into()).collect()))
  }
}

impl<T> TryFrom<Edn> for HashSet<T>
where
  T: TryFrom<Edn, Error = String> + Eq + Hash,
{
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Set(xs) => {
        let mut ys = HashSet::new();
        for x in xs.0 {
          let y = x.try_into()?;
          ys.insert(y);
        }
        Ok(ys)
      }
      Edn::Nil => Ok(HashSet::new()),
      a => Err(format!("failed to convert to vec: {a}")),
    }
  }
}

impl<T> From<HashSet<T>> for Edn
where
  T: Into<Edn>,
{
  fn from(xs: HashSet<T>) -> Self {
    Edn::Set(EdnSetView(xs.into_iter().map(|x| x.into()).collect()))
  }
}

impl<'a, T> From<&'a HashSet<&'a T>> for Edn
where
  T: Into<Edn> + Clone,
{
  fn from(xs: &'a HashSet<&'a T>) -> Self {
    Edn::Set(EdnSetView(xs.iter().map(|x| (*x).to_owned().into()).collect()))
  }
}

impl<T, K> TryFrom<Edn> for HashMap<K, T>
where
  T: TryFrom<Edn, Error = String>,
  K: TryFrom<Edn, Error = String> + Eq + Hash,
{
  type Error = String;
  fn try_from(x: Edn) -> Result<Self, Self::Error> {
    match x {
      Edn::Map(xs) => {
        let mut ys = HashMap::new();
        for (k, v) in &xs.0 {
          let k = k.to_owned().try_into()?;
          let v = v.to_owned().try_into()?;
          ys.insert(k, v);
        }
        Ok(ys)
      }
      Edn::Nil => Ok(HashMap::new()),
      a => Err(format!("failed to convert to vec: {a}")),
    }
  }
}

impl<T, K> From<HashMap<K, T>> for Edn
where
  T: Into<Edn>,
  K: Into<Edn>,
{
  fn from(xs: HashMap<K, T>) -> Self {
    Edn::Map(EdnMapView(xs.into_iter().map(|(k, v)| (k.into(), v.into())).collect()))
  }
}

impl<'a, T, K> From<&'a HashMap<&'a K, &'a T>> for Edn
where
  T: Into<Edn> + Clone,
  K: Into<Edn> + Clone,
{
  fn from(xs: &'a HashMap<&'a K, &'a T>) -> Self {
    Edn::Map(EdnMapView(
      xs.iter()
        .map(|(k, v)| ((*k).to_owned().into(), (*v).to_owned().into()))
        .collect(),
    ))
  }
}

impl From<(Arc<str>, Vec<Edn>)> for Edn {
  fn from((variant, extra): (Arc<str>, Vec<Edn>)) -> Edn {
    Edn::Enum(EdnEnumView {
      variant,
      type_name: None,
      extra,
    })
  }
}

impl From<(Arc<str>, Arc<str>, Vec<Edn>)> for Edn {
  fn from((type_name, variant, extra): (Arc<str>, Arc<str>, Vec<Edn>)) -> Edn {
    Edn::Enum(EdnEnumView {
      variant,
      type_name: Some(type_name),
      extra,
    })
  }
}

// Additional From implementations for common integer types
impl From<u32> for Edn {
  fn from(x: u32) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&u32> for Edn {
  fn from(x: &u32) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<u64> for Edn {
  fn from(x: u64) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&u64> for Edn {
  fn from(x: &u64) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<i16> for Edn {
  fn from(x: i16) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&i16> for Edn {
  fn from(x: &i16) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<u16> for Edn {
  fn from(x: u16) -> Self {
    Edn::Number(x as f64)
  }
}

impl From<&u16> for Edn {
  fn from(x: &u16) -> Self {
    Edn::Number(*x as f64)
  }
}

impl From<&usize> for Edn {
  fn from(x: &usize) -> Self {
    Edn::Number(*x as f64)
  }
}

// Helpful conversion from Cow<str>
impl From<std::borrow::Cow<'_, str>> for Edn {
  fn from(x: std::borrow::Cow<'_, str>) -> Self {
    Edn::Str(x.into_owned().into())
  }
}

impl From<&std::borrow::Cow<'_, str>> for Edn {
  fn from(x: &std::borrow::Cow<'_, str>) -> Self {
    Edn::Str(x.to_string().into())
  }
}
