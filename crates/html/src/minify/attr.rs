use crate::common::gen::attrs::ATTRS;
use crate::common::gen::codepoints::DIGIT;
use crate::common::pattern::Replacer;
use crate::common::search::MatchKind;
use crate::common::search::SearcherBuilder;
use crate::common::spec::script::JAVASCRIPT_MIME_TYPES;
use crate::common::spec::tag::ns::Namespace;
use crate::common::whitespace::collapse_whitespace;
use crate::common::whitespace::left_trim;
use crate::common::whitespace::remove_all_whitespace;
use crate::common::whitespace::right_trim;
use crate::entity::encode::encode_entities;
use crate::entity::encode::encodes_as_is;
use crate::Cfg;
use std::borrow::Cow;
use std::str::from_utf8;
use std::sync::LazyLock;

fn build_double_quoted_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all `"` with `&#34`, unless the quote is followed by a digit or semicolon,
  // in which case add a semicolon to the encoded entity.
  for c in "0123456789;".bytes() {
    patterns.push(vec![b'"', c]);
    replacements.push(vec![b'&', b'#', b'3', b'4', b';', c]);
  }
  patterns.push(b"\"".to_vec());
  replacements.push(b"&#34".to_vec());

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

// To pass validation, entities MUST end with a semicolon.
fn build_whatwg_double_quoted_replacer() -> Replacer {
  Replacer::new(
    SearcherBuilder::new().build([b"\""]).unwrap(),
    vec![b"&#34;".to_vec()],
  )
}

fn build_single_quoted_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all `'` with `&#39`, unless the quote is followed by a digit or semicolon,
  // in which case add a semicolon to the encoded entity.
  for c in "0123456789;".bytes() {
    patterns.push(vec![b'\'', c]);
    replacements.push(vec![b'&', b'#', b'3', b'9', b';', c]);
  }
  patterns.push(b"'".to_vec());
  replacements.push(b"&#39".to_vec());

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

// To pass validation, entities MUST end with a semicolon.
fn build_whatwg_single_quoted_replacer() -> Replacer {
  Replacer::new(
    SearcherBuilder::new().build([b"'"]).unwrap(),
    vec![b"&#39;".to_vec()],
  )
}

// TODO Sync with WHITESPACE definition.
static WS: &[(u8, &[u8])] = &[
  (b'\x09', b"&#9"),
  (b'\x0a', b"&#10"),
  (b'\x0c', b"&#12"),
  (b'\x0d', b"&#13"),
  (b'\x20', b"&#32"),
];

fn build_unquoted_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all whitespace with a numeric entity, unless the whitespace is followed by a digit or semicolon,
  // in which case add a semicolon to the encoded entity.
  for c in "0123456789;".bytes() {
    for &(ws, rep) in WS {
      patterns.push(vec![ws, c]);
      replacements.push({
        let mut ent = rep.to_vec();
        ent.push(b';');
        ent.push(c);
        ent
      });
    }
  }
  for &(ws, rep) in WS {
    patterns.push(vec![ws]);
    replacements.push(rep.to_vec());
  }

  // Replace all `>` with `&GT`, unless the chevron is followed by a semicolon,
  // in which case add a semicolon to the encoded entity.
  // Use `&GT` instead of `&gt` as `&gt` has more conflicting entities e.g. `&gtcc;`, `&gtdot;`.
  patterns.push(b">;".to_vec());
  replacements.push(b"&GT;;".to_vec());
  patterns.push(b">".to_vec());
  replacements.push(b"&GT".to_vec());

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

// If spec compliance is required, these characters must also be encoded in an unquoted attr value,
// as well as whitespace, `<`, and `>`.
static WHATWG_UNQUOTED: &[(u8, &[u8])] = &[
  (b'"', b"&#34"),
  (b'\'', b"&#39"),
  (b'=', b"&#61"),
  (b'`', b"&#96"),
];

// This encodes more characters in the value but may not end those entities with semicolons.
fn build_semi_whatwg_unquoted_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all whitespace with a numeric entity, unless the whitespace is followed by a digit or semicolon,
  // in which case add a semicolon to the encoded entity.
  for c in "0123456789;".bytes() {
    for &(ws, rep) in WS {
      patterns.push(vec![ws, c]);
      replacements.push({
        let mut ent = rep.to_vec();
        ent.push(b';');
        ent.push(c);
        ent
      });
    }
  }
  for &(ws, rep) in WS {
    patterns.push(vec![ws]);
    replacements.push(rep.to_vec());
  }

  // Replace WHATWG-disallowed characters with a numeric entity, unless they're followed by a digit or semicolon,
  // in which case add a semicolon to the encoded entity.
  for c in "0123456789;".bytes() {
    for &(ws, rep) in WHATWG_UNQUOTED {
      patterns.push(vec![ws, c]);
      replacements.push({
        let mut ent = rep.to_vec();
        ent.push(b';');
        ent.push(c);
        ent
      });
    }
  }
  for &(ws, rep) in WHATWG_UNQUOTED {
    patterns.push(vec![ws]);
    replacements.push(rep.to_vec());
  }

  // Replace all `<` with `&LT`, unless the chevron is followed by a semicolon,
  // in which case add a semicolon to the encoded entity.
  // Use `&GT` instead of `&lt` as `&lt` has more conflicting entities e.g. `&ltcc;`, `&ltdot;`.
  patterns.push(b"<;".to_vec());
  replacements.push(b"&LT;;".to_vec());
  patterns.push(b"<".to_vec());
  replacements.push(b"&LT".to_vec());

  // Replace all `>` with `&GT`, unless the chevron is followed by a semicolon,
  // in which case add a semicolon to the encoded entity.
  // Use `&GT` instead of `&gt` as `&gt` has more conflicting entities e.g. `&gtcc;`, `&gtdot;`.
  patterns.push(b">;".to_vec());
  replacements.push(b"&GT;;".to_vec());
  patterns.push(b">".to_vec());
  replacements.push(b"&GT".to_vec());

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

// To pass validation, entities MUST end with a semicolon.
fn build_whatwg_unquoted_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all whitespace with a numeric entity.
  for &(ws, rep) in WS {
    patterns.push(vec![ws]);
    replacements.push({
      let mut ent = rep.to_vec();
      ent.push(b';');
      ent
    });
  }

  // Replace WHATWG-disallowed characters with a numeric entity
  for &(ws, rep) in WHATWG_UNQUOTED {
    patterns.push(vec![ws]);
    replacements.push({
      let mut ent = rep.to_vec();
      ent.push(b';');
      ent
    });
  }

  // Replace all `<` with `&lt;`.
  patterns.push(b"<".to_vec());
  replacements.push(b"&lt;".to_vec());

  // Replace all `>` with `&gt;`.
  patterns.push(b">".to_vec());
  replacements.push(b"&gt;".to_vec());

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

static DOUBLE_QUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(build_double_quoted_replacer);
static SINGLE_QUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(build_single_quoted_replacer);
static UNQUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(build_unquoted_replacer);
static SEMI_WHATWG_UNQUOTED_REPLACER: LazyLock<Replacer> =
  LazyLock::new(build_semi_whatwg_unquoted_replacer);
static WHATWG_DOUBLE_QUOTED_REPLACER: LazyLock<Replacer> =
  LazyLock::new(build_whatwg_double_quoted_replacer);
static WHATWG_SINGLE_QUOTED_REPLACER: LazyLock<Replacer> =
  LazyLock::new(build_whatwg_single_quoted_replacer);
static WHATWG_UNQUOTED_REPLACER: LazyLock<Replacer> = LazyLock::new(build_whatwg_unquoted_replacer);

pub struct AttrMinifiedValue<'a> {
  quoted: bool,
  prefix: &'static [u8],
  data: Cow<'a, [u8]>,
  start: usize,
  suffix: &'static [u8],
}

impl AttrMinifiedValue<'_> {
  pub fn quoted(&self) -> bool {
    self.quoted
  }

  pub fn len(&self) -> usize {
    self.prefix.len() + (self.data.len() - self.start) + self.suffix.len()
  }

  pub fn out(&self, out: &mut Vec<u8>) {
    out.extend_from_slice(self.prefix);
    out.extend_from_slice(&self.data[self.start..]);
    out.extend_from_slice(self.suffix);
  }

  #[cfg(test)]
  pub fn str(&self) -> String {
    let mut out = Vec::with_capacity(self.len());
    self.out(&mut out);
    String::from_utf8(out).unwrap()
  }
}

pub fn encode_using_double_quotes(
  val: &[u8],
  must_end_with_semicolon: bool,
) -> AttrMinifiedValue<'static> {
  AttrMinifiedValue {
    quoted: true,
    prefix: b"\"",
    data: if must_end_with_semicolon {
      WHATWG_DOUBLE_QUOTED_REPLACER.replace_all(val).into()
    } else {
      DOUBLE_QUOTED_REPLACER.replace_all(val).into()
    },
    start: 0,
    suffix: b"\"",
  }
}

pub fn encode_using_single_quotes(
  val: &[u8],
  must_end_with_semicolon: bool,
) -> AttrMinifiedValue<'static> {
  AttrMinifiedValue {
    quoted: true,
    prefix: b"'",
    data: if must_end_with_semicolon {
      WHATWG_SINGLE_QUOTED_REPLACER.replace_all(val).into()
    } else {
      SINGLE_QUOTED_REPLACER.replace_all(val).into()
    },
    start: 0,
    suffix: b"'",
  }
}

pub fn encode_unquoted(
  val: &[u8],
  must_end_with_semicolon: bool,
  no_illegal_chars: bool,
) -> AttrMinifiedValue<'static> {
  if must_end_with_semicolon {
    AttrMinifiedValue {
      quoted: false,
      prefix: b"",
      data: WHATWG_UNQUOTED_REPLACER.replace_all(val).into(),
      start: 0,
      suffix: b"",
    }
  } else if no_illegal_chars {
    AttrMinifiedValue {
      quoted: false,
      prefix: b"",
      data: SEMI_WHATWG_UNQUOTED_REPLACER.replace_all(val).into(),
      start: 0,
      suffix: b"",
    }
  } else {
    let data = UNQUOTED_REPLACER.replace_all(val);
    let prefix: &'static [u8] = match data.first() {
      Some(b'"') => match data.get(1) {
        Some(&c2) if DIGIT[c2] || c2 == b';' => b"&#34;",
        _ => b"&#34",
      },
      Some(b'\'') => match data.get(1) {
        Some(&c2) if DIGIT[c2] || c2 == b';' => b"&#39;",
        _ => b"&#39",
      },
      _ => b"",
    };
    let start = if !prefix.is_empty() { 1 } else { 0 };
    AttrMinifiedValue {
      quoted: false,
      prefix,
      data: data.into(),
      start,
      suffix: b"",
    }
  }
}

pub enum AttrMinified<'a> {
  Redundant,
  NoValue,
  Value(AttrMinifiedValue<'a>),
}

pub fn minify_attr<'a>(
  cfg: &Cfg,
  ns: Namespace,
  tag: &[u8],
  // True if element is <meta> and has an attribute `name` equal to `viewport`.
  is_meta_viewport: bool,
  // True if element is <script> and has a `language` attribute, which
  // browsers consult only when `type` is absent.
  is_script_with_language: bool,
  name: &[u8],
  mut value_raw: Cow<'a, [u8]>,
) -> AttrMinified<'a> {
  let attr_cfg = ATTRS.get(ns, tag, name);

  // An attribute at its default value, or empty where empty means the
  // default, is still seen by CSS attribute selectors (`input[type=text]`)
  // and scripts, so it stays. Only `<script>` and `<style>`, which never
  // render, lose theirs, except a script `type` that keeps browsers from
  // reading `language`.
  let may_omit = ns == Namespace::Html
    && matches!(tag, b"script" | b"style")
    && !(is_script_with_language && name == b"type");

  // A class value stays as written: `[class="a  b"]`, `[class^=x]` and
  // `getAttribute` all see its spaces.
  let should_collapse = name != b"class" && attr_cfg.filter(|attr| attr.collapse).is_some();
  let should_trim = name != b"class" && attr_cfg.filter(|attr| attr.trim).is_some();
  let should_lowercase = attr_cfg.filter(|attr| attr.case_insensitive).is_some();
  // Drop the value only when it carries nothing: empty or the attribute's own
  // name (and `anonymous`, the empty value's meaning, for `crossorigin`).
  // Other values matter: `hidden=until-found`, `crossorigin=use-credentials`,
  // and template bindings frameworks read, such as `hidden="[[x]]"`.
  let is_boolean = (attr_cfg.filter(|attr| attr.boolean).is_some()
    || (ns == Namespace::Html && name == b"hidden")
    || name == b"crossorigin")
    && (value_raw.is_empty()
      || value_raw.eq_ignore_ascii_case(name)
      || (name == b"crossorigin" && value_raw.eq_ignore_ascii_case(b"anonymous")));
  // An attribute can have both redundant_if_empty and default_value, which means it has two default values: "" and default_value.
  let redundant_if_empty = attr_cfg.filter(|attr| attr.redundant_if_empty).is_some();
  let default_value = attr_cfg.and_then(|attr| attr.default_value);

  if is_meta_viewport {
    remove_all_whitespace(&mut value_raw);
  } else {
    // Trim before checking is_boolean as the entire attribute could be redundant post-minification.
    if should_trim {
      right_trim(&mut value_raw);
      left_trim(&mut value_raw);
    };
    if should_collapse {
      collapse_whitespace(&mut value_raw);
    };
  };

  if name == b"style" && cfg.minify_css {
    if let Some(min) = from_utf8(&value_raw)
      .ok()
      .and_then(fastmin_css::minify_declarations)
    {
      value_raw = Cow::Owned(min.into_bytes());
    };
  }

  // Compare case-insensitively where browsers do, but a kept value keeps its
  // case, which `getAttribute` returns.
  let cmp = if should_lowercase {
    value_raw.to_ascii_lowercase()
  } else {
    Vec::new()
  };
  let cmp: &[u8] = if should_lowercase { &cmp } else { &value_raw };

  if may_omit
    && ((value_raw.is_empty() && redundant_if_empty)
      || default_value.filter(|dv| *dv == cmp).is_some()
      || (tag == b"script"
        && name == b"type"
        // Browsers strip whitespace before matching; a blank type is not JavaScript.
        && JAVASCRIPT_MIME_TYPES.contains(cmp.trim_ascii())))
  {
    return AttrMinified::Redundant;
  };

  if is_boolean || value_raw.is_empty() {
    return AttrMinified::NoValue;
  };

  if !cfg.allow_optimal_entities {
    if let Some(quote) = quote_as_is(&value_raw) {
      return AttrMinified::Value(AttrMinifiedValue {
        quoted: !quote.is_empty(),
        prefix: quote,
        data: value_raw,
        start: 0,
        suffix: quote,
      });
    };
  };
  AttrMinified::Value(encode_value(cfg, &value_raw))
}

/// The quote that writes `value` shortest under the WHATWG rules
/// (`!allow_optimal_entities`), if that form needs no escape: none when
/// nothing must be escaped unquoted, else `"` or `'` when the value has none.
/// Most values qualify, and this skips building every candidate.
pub(crate) fn quote_as_is(value: &[u8]) -> Option<&'static [u8]> {
  let escaped_unquoted = |c: &u8| {
    matches!(
      c,
      b'\t' | b'\n' | b'\x0c' | b' ' | b'"' | b'\'' | b'=' | b'`' | b'<' | b'>'
    )
  };
  if !encodes_as_is(value) {
    None
  } else if !value.iter().any(escaped_unquoted) {
    Some(b"")
  } else if !value.contains(&b'"') {
    Some(b"\"")
  } else if !value.contains(&b'\'') {
    Some(b"'")
  } else {
    None
  }
}

pub(crate) fn encode_value(cfg: &Cfg, value_raw: &[u8]) -> AttrMinifiedValue<'static> {
  let must_end_with_semicolon = !cfg.allow_optimal_entities;
  let encoded = encode_entities(value_raw, true, must_end_with_semicolon);

  // When lengths are equal, prefer double quotes to all and single quotes to unquoted.
  let mut min = encode_using_double_quotes(&encoded, must_end_with_semicolon);
  let sq = encode_using_single_quotes(&encoded, must_end_with_semicolon);
  if sq.len() < min.len() {
    min = sq;
  };
  let uq = encode_unquoted(
    &encoded,
    must_end_with_semicolon,
    !cfg.allow_noncompliant_unquoted_attribute_values,
  );
  if uq.len() < min.len() {
    min = uq;
  };
  min
}
