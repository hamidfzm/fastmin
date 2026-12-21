use crate::ast::AttrMap;
use crate::ast::AttrVal;
use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::ast::Span;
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

/// `name` lowercased, borrowed when it has no capitals.
fn lowercase(name: &[u8]) -> Cow<'_, [u8]> {
  if name.iter().any(u8::is_ascii_uppercase) {
    name.to_ascii_lowercase().into()
  } else {
    name.into()
  }
}

fn parse_tag_name<'c>(code: &mut Code<'c>) -> Cow<'c, [u8]> {
  debug_assert!(code.as_slice().starts_with(b"<"));
  code.shift(1);
  code.shift_if_next(b'/');
  lowercase(code.slice_and_shift_while_in_lookup(TAG_NAME_CHAR))
}

/// The name of the tag at the cursor, lowercased, without moving the cursor.
/// Borrows the input unless the name has capitals.
pub fn peek_tag_name<'c>(code: &Code<'c>) -> Cow<'c, [u8]> {
  let s = code.as_slice();
  debug_assert!(s.starts_with(b"<"));
  let s = &s[1 + usize::from(s.get(1) == Some(&b'/'))..];
  lowercase(&s[..s.iter().position(|&c| !TAG_NAME_CHAR[c]).unwrap_or(s.len())])
}

// Derive Eq for testing.
#[derive(Eq, PartialEq)]
pub struct ParsedTag<'c> {
  /// In `code.doc.attrs`.
  pub attributes: Span,
  pub name: Cow<'c, [u8]>,
  pub self_closing: bool,
  pub raw_attributes: Option<Cow<'c, [u8]>>,
  /// The input ended before the tag's `>`; browsers drop such a tag.
  pub truncated: bool,
}

impl Debug for ParsedTag<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    f.write_fmt(format_args!(
      "<{} {:?}",
      from_utf8(&self.name).unwrap(),
      self.attributes
    ))?;
    if self.self_closing {
      f.write_str(" />")?;
    };
    std::fmt::Result::Ok(())
  }
}

// While not valid, attributes in closing tags still need to be parsed (and then discarded) as attributes e.g. `</div x=">">`, which is why this function is used for both opening and closing tags.
pub fn parse_tag<'c>(code: &mut Code<'c>) -> ParsedTag<'c> {
  let elem_name = parse_tag_name(code);
  if let Some(len) = templated_tag_len(code) {
    let raw = code.borrow_and_shift(len);
    code.shift(1);
    return ParsedTag {
      attributes: Span::default(),
      name: elem_name,
      self_closing: raw.ends_with(b"/"),
      raw_attributes: Some(raw),
      truncated: false,
    };
  };
  let attrs_start = code.doc.attrs.len();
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
    // An attribute name can start with `=`, but ends at the next whitespace, `=`, `/`, or `>`.
    let rest = code.as_slice();
    code.shift_if_next_not_in_lookup(WHITESPACE_OR_SLASH);
    code.slice_and_shift_while_not_in_lookup(WHITESPACE_OR_SLASH_OR_EQUALS_OR_RIGHT_CHEVRON);
    let attr_name = lowercase(&rest[..rest.len() - code.rem()]);
    debug_assert!(!attr_name.is_empty());
    // An attribute named `=…` would give a preceding valueless attribute a
    // value once written back; such tags are kept as written.
    if attr_name[0] == b'=' {
      code.unsupported = true;
    };
    // See comment for WHITESPACE_OR_SLASH in codepoints.ts for details of complex attr parsing.
    code.shift_while_in_lookup(WHITESPACE);
    let has_value = code.shift_if_next(b'=');
    code.shift_while_in_lookup(WHITESPACE);
    let attr_value = if !has_value {
      AttrVal {
        quote: None,
        value: Cow::Borrowed(b""),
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
    code.doc.attrs.push((attr_name, attr_value));
  }
  ParsedTag {
    attributes: code.doc.finish_attributes(attrs_start),
    name: elem_name,
    self_closing,
    raw_attributes: None,
    truncated,
  }
}

/// Parses a tag whose attributes are not kept: an end tag or an ignored one.
pub fn skip_tag<'c>(code: &mut Code<'c>) -> ParsedTag<'c> {
  let attrs = code.doc.attrs.len();
  let tag = parse_tag(code);
  code.doc.attrs.truncate(attrs);
  tag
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
fn script_lang(attributes: AttrMap<'_, '_>) -> ScriptOrStyleLang {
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
/// limit of 512, and keeps the tree-building checks, which scan the open
/// elements, from going quadratic on deep input.
pub const MAX_DEPTH: usize = 256;

/// Parses a start tag, and the content too unless it is markup: that is left
/// to `parse_content`, which keeps open elements on the heap, so deep input
/// cannot overflow the call stack.
pub fn start_element<'c>(code: &mut Code<'c>, ns: Namespace, parent: &[u8]) -> Started<'c> {
  let ParsedTag {
    name: elem_name,
    attributes,
    self_closing,
    raw_attributes,
    truncated,
  } = parse_tag(code);
  let raw_attributes = raw_attributes.map(Box::new);
  if truncated {
    code.doc.attrs.truncate(attributes.start as usize);
    return Started::Done(NodeData::Text {
      value: Cow::Borrowed(b""),
    });
  };

  let ns = ns.of_element(&elem_name);

  // Only foreign elements can be self closed.
  if self_closing && ns != Namespace::Html {
    return Started::Done(NodeData::Element {
      attributes,
      children: Span::default(),
      closing_tag: ElementClosingTag::SelfClosing,
      name: elem_name,
      namespace: ns,
      raw_attributes,
    });
  };
  if VOID_TAGS.contains(elem_name.as_ref()) {
    return Started::Done(NodeData::Element {
      attributes,
      children: Span::default(),
      closing_tag: ElementClosingTag::Void,
      name: elem_name,
      namespace: ns,
      raw_attributes,
    });
  };

  if code.open.len() >= MAX_DEPTH {
    // Browsers cap nesting (Blink at 512 levels, putting deeper elements
    // beside the deepest one), which this parser does not model.
    code.unsupported = true;
    code.shift(code.rem());
    return Started::Done(NodeData::Text {
      value: Cow::Borrowed(b""),
    });
  };
  // With scripting on (the usual case) browsers read a noscript's content as
  // raw text up to the first `</noscript`; with it off, as markup. Both
  // readings must end the element in the same place.
  let noscript_end = (ns == Namespace::Html && *elem_name == *b"noscript").then(|| {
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
    && *elem_name == *b"annotation-xml"
    && code
      .doc
      .attributes(attributes)
      .get(b"encoding")
      .is_some_and(|v| {
        let v = v.as_slice().trim_ascii();
        v.eq_ignore_ascii_case(b"text/html") || v.eq_ignore_ascii_case(b"application/xhtml+xml")
      })
  {
    code.unsupported = true;
  };
  let body_started = code.body_started;
  code.open.push((elem_name.clone(), ns));
  let content = match (ns, elem_name.as_ref()) {
    // In SVG and MathML these are parsed as markup, so keep their bytes as they are.
    (Namespace::Svg | Namespace::MathMl, b"script") => {
      Some(parse_script_content(code, ScriptOrStyleLang::Data))
    }
    (Namespace::Svg | Namespace::MathMl, b"style") => {
      Some(parse_style_content(code, ScriptOrStyleLang::Data))
    }
    (_, b"script") => {
      let lang = script_lang(code.doc.attributes(attributes));
      Some(parse_script_content(code, lang))
    }
    (_, b"style") => Some(parse_style_content(code, ScriptOrStyleLang::CSS)),
    (Namespace::Html, b"xmp" | b"iframe" | b"noembed" | b"noframes" | b"plaintext") => {
      Some(parse_raw_text_content(code, &elem_name))
    }
    (Namespace::Html, b"textarea") => Some(parse_textarea_content(code)),
    (Namespace::Html, b"title") => Some(parse_title_content(code)),
    _ => None,
  };
  let e = OpenElement {
    name: elem_name,
    ns,
    attributes,
    raw_attributes,
    noscript_end,
    body_started,
  };
  match content {
    Some(content) => Started::Done(finish_element(code, e, parent, content)),
    None => Started::Open(e),
  }
}

/// An element whose content is markup, still to be parsed.
pub struct OpenElement<'c> {
  pub name: Cow<'c, [u8]>,
  pub ns: Namespace,
  attributes: Span,
  raw_attributes: Option<Box<Cow<'c, [u8]>>>,
  noscript_end: Option<usize>,
  body_started: bool,
}

pub enum Started<'c> {
  Done(NodeData<'c>),
  Open(OpenElement<'c>),
}

/// Ends an element once its content is parsed. `parent` is the name of the
/// element it is in, or empty.
pub fn finish_element<'c>(
  code: &mut Code<'c>,
  e: OpenElement<'c>,
  parent: &[u8],
  content: ParsedContent,
) -> NodeData<'c> {
  let OpenElement {
    name: elem_name,
    ns,
    attributes,
    raw_attributes,
    noscript_end,
    body_started,
  } = e;
  let ParsedContent {
    closing_tag_omitted,
    children,
  } = content;

  code.open.pop();
  // Template contents are a separate fragment, and with scripting on a
  // noscript in the head holds raw text: neither starts the body.
  if ns == Namespace::Html
    && (*elem_name == *b"template" || (*elem_name == *b"noscript" && parent == b"head"))
  {
    code.body_started = body_started;
  };
  if noscript_end.is_some_and(|end| code.rem() != end) {
    code.unsupported = true;
    code.noscript_mismatch = true;
  };

  if !closing_tag_omitted {
    let closing_tag = skip_tag(code);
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
    raw_attributes,
  }
}
