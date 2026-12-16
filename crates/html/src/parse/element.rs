use crate::ast::AttrMap;
use crate::ast::AttrVal;
use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::common::gen::codepoints::ATTR_QUOTE;
use crate::common::gen::codepoints::DOUBLE_QUOTE;
use crate::common::gen::codepoints::NOT_UNQUOTED_ATTR_VAL_CHAR;
use crate::common::gen::codepoints::SINGLE_QUOTE;
use crate::common::gen::codepoints::TAG_NAME_CHAR;
use crate::common::gen::codepoints::WHITESPACE;
use crate::common::gen::codepoints::WHITESPACE_OR_SLASH;
use crate::common::gen::codepoints::WHITESPACE_OR_SLASH_OR_EQUALS_OR_RIGHT_CHEVRON;
use crate::common::spec::script::JAVASCRIPT_MIME_TYPES;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::void::VOID_TAGS;
use crate::entity::decode::decode_entities;
use crate::parse::content::parse_content;
use crate::parse::content::ParsedContent;
use crate::parse::script::parse_raw_text_content;
use crate::parse::script::parse_script_content;
use crate::parse::style::parse_style_content;
use crate::parse::textarea::parse_textarea_content;
use crate::parse::title::parse_title_content;
use crate::parse::Code;
use std::borrow::Cow;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::str::from_utf8;

fn parse_tag_name(code: &mut Code) -> Vec<u8> {
  debug_assert!(code.as_slice().starts_with(b"<"));
  code.shift(1);
  code.shift_if_next(b'/');
  let mut name = code.copy_and_shift_while_in_lookup(TAG_NAME_CHAR);
  name.make_ascii_lowercase();
  name
}

/// The name of the tag at the cursor, lowercased, without moving the cursor.
/// Borrows the input unless the name has capitals.
pub fn peek_tag_name<'c>(code: &Code<'c>) -> Cow<'c, [u8]> {
  let s = code.as_slice();
  debug_assert!(s.starts_with(b"<"));
  let s = &s[1 + usize::from(s.get(1) == Some(&b'/'))..];
  let s = &s[..s.iter().position(|&c| !TAG_NAME_CHAR[c]).unwrap_or(s.len())];
  if s.iter().any(u8::is_ascii_uppercase) {
    s.to_ascii_lowercase().into()
  } else {
    s.into()
  }
}

// Derive Eq for testing.
#[derive(Eq, PartialEq)]
pub struct ParsedTag {
  pub attributes: AttrMap,
  pub name: Vec<u8>,
  pub self_closing: bool,
  pub raw_attributes: Option<Vec<u8>>,
  /// The input ended before the tag's `>`; browsers drop such a tag.
  pub truncated: bool,
}

impl Debug for ParsedTag {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    f.write_fmt(format_args!("<{}", from_utf8(&self.name).unwrap()))?;
    let mut attrs = self.attributes.iter().collect::<Vec<_>>();
    attrs.sort_unstable_by(|a, b| a.0.cmp(b.0));
    for (n, v) in attrs {
      f.write_fmt(format_args!(" {}={:?}", from_utf8(n).unwrap(), v))?;
    }
    if self.self_closing {
      f.write_str(" />")?;
    };
    std::fmt::Result::Ok(())
  }
}

// While not valid, attributes in closing tags still need to be parsed (and then discarded) as attributes e.g. `</div x=">">`, which is why this function is used for both opening and closing tags.
pub fn parse_tag(code: &mut Code) -> ParsedTag {
  let elem_name = parse_tag_name(code);
  if let Some(len) = templated_tag_len(code) {
    let raw = code.copy_and_shift(len);
    code.shift(1);
    return ParsedTag {
      attributes: Default::default(),
      name: elem_name,
      self_closing: raw.ends_with(b"/"),
      raw_attributes: Some(raw),
      truncated: false,
    };
  };
  let mut attributes = Vec::new();
  let self_closing;
  let truncated;
  loop {
    // At the beginning of this loop, the last parsed unit was either the tag name or an attribute (including its value, if it had one).
    let last = code.shift_while_in_lookup(WHITESPACE_OR_SLASH);
    let at_end = code.at_end();
    if at_end || code.shift_if_next(b'>') {
      truncated = at_end;
      self_closing = last.filter(|&c| c == b'/').is_some();
      // End of tag.
      break;
    };
    let mut attr_name = Vec::new();
    // An attribute name can start with `=`, but ends at the next whitespace, `=`, `/`, or `>`.
    if let Some(c) = code.shift_if_next_not_in_lookup(WHITESPACE_OR_SLASH) {
      attr_name.push(c);
    };
    attr_name.extend_from_slice(
      code.slice_and_shift_while_not_in_lookup(WHITESPACE_OR_SLASH_OR_EQUALS_OR_RIGHT_CHEVRON),
    );
    debug_assert!(!attr_name.is_empty());
    // An attribute named `=…` would give a preceding valueless attribute a
    // value once written back; such tags are kept as written.
    if attr_name[0] == b'=' {
      code.unsupported = true;
    };
    attr_name.make_ascii_lowercase();
    // See comment for WHITESPACE_OR_SLASH in codepoints.ts for details of complex attr parsing.
    code.shift_while_in_lookup(WHITESPACE);
    let has_value = code.shift_if_next(b'=');
    code.shift_while_in_lookup(WHITESPACE);
    let attr_value = if !has_value {
      AttrVal {
        quote: None,
        value: Vec::new(),
      }
    } else {
      // TODO Replace ATTR_QUOTE with direct comparison.
      let attr_delim = code.shift_if_next_in_lookup(ATTR_QUOTE);
      // It seems that for unquoted attribute values, if it's the last value in a tag and is immediately followed by `>`, any trailing `/` is NOT interpreted as a self-closing indicator and is always included as part of the value, even for SVG self-closable elements.
      let attr_delim_pred = match attr_delim {
        Some(b'"') => DOUBLE_QUOTE,
        Some(b'\'') => SINGLE_QUOTE,
        None => NOT_UNQUOTED_ATTR_VAL_CHAR,
        _ => unreachable!(),
      };
      let attr_value = decode_entities(
        code.slice_and_shift_while_not_in_lookup(attr_delim_pred),
        true,
      );
      if let Some(c) = attr_delim {
        // It might not be next if EOF (i.e. attribute value not closed).
        code.shift_if_next(c);
      };
      AttrVal {
        quote: attr_delim,
        value: attr_value,
      }
    };
    attributes.push((attr_name, attr_value));
  }
  ParsedTag {
    attributes: AttrMap::from_source(attributes),
    name: elem_name,
    self_closing,
    raw_attributes: None,
    truncated,
  }
}

/// With a template syntax option on, the length of the rest of a start tag
/// (up to, not including, its `>`) if it holds template code. Template
/// blocks are skipped whole, so quotes and `>` inside them do not count, and
/// so are quoted values. Such a tag is kept as written: attributes cannot be
/// reordered or unquoted around template code without changing it.
fn templated_tag_len(code: &Code) -> Option<usize> {
  let (brace, chevron) = (
    code.opts.treat_brace_as_opaque,
    code.opts.treat_chevron_percent_as_opaque,
  );
  if !brace && !chevron {
    return None;
  };
  let rest = code.as_slice();
  let (mut i, mut quote, mut templated) = (0, None, false);
  while i < rest.len() {
    let close: &[u8] = match &rest[i..] {
      [b'{', b'{', ..] if brace => b"}}",
      [b'{', b'%', ..] if brace => b"%}",
      [b'{', b'#', ..] if brace => b"#}",
      [b'<', b'%', ..] if chevron => b"%>",
      _ => b"",
    };
    if !close.is_empty() {
      templated = true;
      i += 2 + rest[i + 2..].windows(2).position(|w| w == close)? + 2;
      continue;
    };
    match (quote, rest[i]) {
      (Some(q), c) if c == q => quote = None,
      (Some(_), _) => {}
      (None, b'=') => {
        while rest.get(i + 1).is_some_and(|c| c.is_ascii_whitespace()) {
          i += 1;
        }
        if let Some(&q @ (b'"' | b'\'')) = rest.get(i + 1) {
          quote = Some(q);
          i += 1;
        };
      }
      (None, b'>') => return templated.then_some(i),
      (None, _) => {}
    };
    i += 1;
  }
  None
}

fn trimmed_lowercase(v: &[u8]) -> Vec<u8> {
  v.trim_ascii().to_ascii_lowercase()
}

/// How a browser treats a `<script>`, per the HTML spec's "prepare the script
/// element": an empty `type` (or none, and no `language`) is JavaScript, the
/// value is trimmed and compared case-insensitively, and anything that is not
/// a JavaScript MIME type or `module` is data that never runs.
fn script_lang(attributes: &AttrMap) -> ScriptOrStyleLang {
  let typ = match (
    attributes.get(b"type".as_ref()),
    attributes.get(b"language".as_ref()),
  ) {
    (Some(t), _) if t.as_slice().is_empty() => return ScriptOrStyleLang::JS,
    (Some(t), _) => trimmed_lowercase(t.as_slice()),
    (None, Some(l)) if !l.as_slice().is_empty() => {
      [b"text/".as_ref(), &l.as_slice().to_ascii_lowercase()].concat()
    }
    (None, _) => return ScriptOrStyleLang::JS,
  };
  if typ == b"module" {
    ScriptOrStyleLang::JSModule
  } else if JAVASCRIPT_MIME_TYPES.contains(typ.as_slice()) {
    ScriptOrStyleLang::JS
  } else {
    ScriptOrStyleLang::Data
  }
}

// `<` must be next. `parent` should be an empty slice if it doesn't exist.
/// Open elements allowed before the input is kept as is. Far below Blink's
/// limit of 512, and keeps the release build's recursion near 300 KiB of
/// stack, which fits every default thread stack Python uses (1 MiB on musl).
pub const MAX_DEPTH: usize = 256;

pub fn parse_element(code: &mut Code, ns: Namespace, parent: &[u8]) -> NodeData {
  let ParsedTag {
    name: elem_name,
    attributes,
    self_closing,
    raw_attributes,
    truncated,
  } = parse_tag(code);
  if truncated {
    return NodeData::Text { value: Vec::new() };
  };

  let ns = ns.of_element(&elem_name);

  // Only foreign elements can be self closed.
  if self_closing && ns != Namespace::Html {
    return NodeData::Element {
      attributes,
      children: Vec::new(),
      closing_tag: ElementClosingTag::SelfClosing,
      name: elem_name,
      namespace: ns,
      next_sibling_element_name: Vec::new(),
      raw_attributes,
    };
  };
  if VOID_TAGS.contains(elem_name.as_slice()) {
    return NodeData::Element {
      attributes,
      children: Vec::new(),
      closing_tag: ElementClosingTag::Void,
      name: elem_name,
      namespace: ns,
      next_sibling_element_name: Vec::new(),
      raw_attributes,
    };
  };

  if code.open.len() >= MAX_DEPTH {
    // Browsers cap nesting (Blink at 512 levels, putting deeper elements
    // beside the deepest one), which this parser does not model. Giving up
    // also bounds the recursion, so deep input cannot overflow the stack.
    code.unsupported = true;
    code.shift(code.rem());
    return NodeData::Text { value: Vec::new() };
  };
  // With scripting on (the usual case) browsers read a noscript's content as
  // raw text up to the first `</noscript`; with it off, as markup. Both
  // readings must end the element in the same place.
  let noscript_end = (ns == Namespace::Html && elem_name == b"noscript").then(|| {
    let s = code.as_slice();
    s.windows(11)
      .position(|w| {
        w[..10].eq_ignore_ascii_case(b"</noscript")
          && matches!(w[10], b'\t' | b'\n' | b'\x0c' | b'\r' | b' ' | b'/' | b'>')
      })
      .map_or(0, |i| code.rem() - i)
  });
  // MathML `annotation-xml` holding HTML is an integration point, where HTML
  // start tags do not end the foreign content; that is not modelled.
  if ns == Namespace::MathMl
    && elem_name == b"annotation-xml"
    && attributes.get(b"encoding".as_slice()).is_some_and(|v| {
      let v = v.as_slice().trim_ascii();
      v.eq_ignore_ascii_case(b"text/html") || v.eq_ignore_ascii_case(b"application/xhtml+xml")
    })
  {
    code.unsupported = true;
  };
  let body_started = code.body_started;
  code.open.push((elem_name.clone(), ns));
  let ParsedContent {
    closing_tag_omitted,
    children,
  } = match (ns, elem_name.as_slice()) {
    // In SVG and MathML these are parsed as markup, so keep their bytes as they are.
    (Namespace::Svg | Namespace::MathMl, b"script") => {
      parse_script_content(code, ScriptOrStyleLang::Data)
    }
    (Namespace::Svg | Namespace::MathMl, b"style") => {
      parse_style_content(code, ScriptOrStyleLang::Data)
    }
    (_, b"script") => parse_script_content(code, script_lang(&attributes)),
    (_, b"style") => parse_style_content(code, ScriptOrStyleLang::CSS),
    (Namespace::Html, b"xmp" | b"iframe" | b"noembed" | b"noframes" | b"plaintext") => {
      parse_raw_text_content(code, &elem_name)
    }
    (Namespace::Html, b"textarea") => parse_textarea_content(code),
    (Namespace::Html, b"title") => parse_title_content(code),
    _ => parse_content(code, ns.of_children(&elem_name), parent, &elem_name),
  };

  code.open.pop();
  // Template contents are a separate fragment, and with scripting on a
  // noscript in the head holds raw text: neither starts the body.
  if ns == Namespace::Html
    && (elem_name == b"template" || (elem_name == b"noscript" && parent == b"head"))
  {
    code.body_started = body_started;
  };
  if noscript_end.is_some_and(|end| code.rem() != end) {
    code.unsupported = true;
    code.noscript_mismatch = true;
  };

  if !closing_tag_omitted {
    let closing_tag = parse_tag(code);
    debug_assert_eq!(closing_tag.name, elem_name);
  };

  NodeData::Element {
    attributes,
    children,
    // A foreign element closed implicitly before the end of input keeps an
    // end tag: the tag that closed it may be one the minifier drops
    // (`<math>…<head>`). At the end of input nothing is appended, since it
    // could land in a raw text element or an unclosed comment.
    closing_tag: if closing_tag_omitted && (ns == Namespace::Html || code.at_end()) {
      ElementClosingTag::Omitted
    } else {
      ElementClosingTag::Present
    },
    name: elem_name,
    namespace: ns,
    next_sibling_element_name: Vec::new(),
    raw_attributes,
  }
}
