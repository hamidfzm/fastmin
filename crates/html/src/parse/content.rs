use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::ast::Span;
use crate::common::search::MatchKind;
use crate::common::search::Searcher;
use crate::common::search::SearcherBuilder;
use crate::common::spec::tag::ns::breaks_out_of_foreign_content;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::omission::can_omit_as_before;
use crate::common::spec::tag::void::VOID_TAGS;
use crate::common::whitespace::is_all_whitespace;
use crate::entity::decode::decode_entities;
use crate::parse::bang::parse_bang;
use crate::parse::comment::parse_comment;
use crate::parse::content::ContentType::*;
use crate::parse::doctype::parse_doctype;
use crate::parse::element::finish_element;
use crate::parse::element::peek_tag_name;
use crate::parse::element::skip_tag;
use crate::parse::element::start_element;
use crate::parse::element::OpenElement;
use crate::parse::element::Started;
use crate::parse::instruction::parse_instruction;
use crate::parse::tree;
use crate::parse::Code;
use std::borrow::Cow;
use std::sync::LazyLock;

#[derive(Copy, Clone, Eq, PartialEq)]
enum ContentType {
  Bang,
  ClosingTag,
  Comment,
  Doctype,
  IgnoredTag,
  Instruction,
  MalformedLeftChevronSlash,
  OmittedClosingTag,
  OpeningTag,
  // `</p>` with no `<p>` in scope and `</br>`: browsers create elements.
  StrayP,
  StrayBr,
  Text,
  // Pebble, Mustache, Django, Go, Jinja, Twix, Nunjucks, Handlebars, Liquid.
  OpaqueBraceBrace,
  OpaqueBraceHash,
  OpaqueBracePercent,
  // Sailfish, JSP, EJS, ERB.
  OpaqueChevronPercent,
}

fn maybe_ignore_html_head_body(
  code: &mut Code,
  typ: ContentType,
  parent: &[u8],
  name: &[u8],
) -> ContentType {
  match (typ, name, parent) {
    (OpeningTag, b"html", _) => {
      if code.seen_html_open || code.seen_head_open || code.body_started {
        IgnoredTag
      } else {
        code.seen_html_open = true;
        typ
      }
    }
    (OpeningTag, b"head", _) => {
      if code.seen_head_open || code.body_started || !matches!(parent, b"" | b"html") {
        IgnoredTag
      } else {
        code.seen_head_open = true;
        typ
      }
    }
    (ClosingTag, b"head", _) => {
      if code.seen_head_close {
        IgnoredTag
      } else {
        code.seen_head_close = true;
        typ
      }
    }
    (OmittedClosingTag, _, b"head") => {
      code.seen_head_close = true;
      typ
    }
    (OpeningTag, b"body", _) => {
      if code.seen_body_open || code.body_started {
        IgnoredTag
      } else {
        code.seen_body_open = true;
        typ
      }
    }
    _ => typ,
  }
}

/// Whether a doctype named `html` with these public and system identifiers
/// selects no-quirks or limited-quirks mode, where `<table>` closes an open
/// `<p>`. Unknown identifiers count as quirks mode, which keeps the `</p>`.
fn table_closes_p(legacy: &[u8]) -> bool {
  let l = legacy.to_ascii_lowercase();
  let mut rest = l.trim_ascii();
  if rest.is_empty() {
    return true;
  };
  let public = rest.starts_with(b"public");
  if !public && !rest.starts_with(b"system") {
    return false;
  };
  // Closed quoted identifiers and nothing else; anything irregular (an
  // unclosed quote, trailing words) sets the force-quirks flag.
  rest = &rest[6..];
  let mut ids = Vec::new();
  loop {
    rest = rest.trim_ascii_start();
    let Some(&q) = rest.first() else { break };
    if q != b'"' && q != b'\'' {
      return false;
    };
    let Some(end) = rest[1..].iter().position(|&c| c == q) else {
      return false;
    };
    ids.push(&rest[1..1 + end]);
    rest = &rest[end + 2..];
  }
  let system = if public { ids.get(1) } else { ids.first() };
  if ids.is_empty()
    || ids.len() > if public { 2 } else { 1 }
    || system.is_some_and(|s| *s == b"http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd")
  {
    return false;
  };
  if !public {
    return true;
  };
  let public = ids[0];
  public.starts_with(b"-//w3c//dtd xhtml 1.0 ")
    || public == b"-//w3c//dtd xhtml 1.1//en"
    || public == b"-//w3c//dtd html 4.01//en"
    // Chromium treats an empty system identifier as missing here.
    || (ids.len() == 2
      && !ids[1].is_empty()
      && (public.starts_with(b"-//w3c//dtd html 4.01 transitional//")
        || public.starts_with(b"-//w3c//dtd html 4.01 frameset//")))
}

/// Start tags the "in head" insertion mode keeps in the head.
fn belongs_in_head(name: &[u8]) -> bool {
  matches!(
    name,
    b"base"
      | b"basefont"
      | b"bgsound"
      | b"link"
      | b"meta"
      | b"title"
      | b"noscript"
      | b"noframes"
      | b"style"
      | b"script"
      | b"template"
      | b"head"
      | b"html"
  )
}

fn build_content_type_matcher(
  with_opaque_brace: bool,
  with_opaque_chevron_percent: bool,
) -> (Searcher, Vec<ContentType>) {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut types = Vec::<ContentType>::new();

  // Like browsers, only `<` followed by an ASCII letter opens a tag; `<1` or
  // `<_` is text.
  for c in 0u8..128u8 {
    if c.is_ascii_alphabetic() {
      patterns.push(vec![b'<', c]);
      types.push(ContentType::OpeningTag);
    };
  }

  patterns.push(b"</".to_vec());
  types.push(ContentType::ClosingTag);

  patterns.push(b"<?".to_vec());
  types.push(ContentType::Instruction);

  patterns.push(b"<!doctype".to_vec());
  types.push(ContentType::Doctype);

  patterns.push(b"<!".to_vec());
  types.push(ContentType::Bang);

  patterns.push(b"<!--".to_vec());
  types.push(ContentType::Comment);

  if with_opaque_brace {
    patterns.push(b"{{".to_vec());
    types.push(ContentType::OpaqueBraceBrace);

    patterns.push(b"{#".to_vec());
    types.push(ContentType::OpaqueBraceHash);

    patterns.push(b"{%".to_vec());
    types.push(ContentType::OpaqueBracePercent);
  };

  if with_opaque_chevron_percent {
    patterns.push(b"<%".to_vec());
    types.push(ContentType::OpaqueChevronPercent);
  };

  (
    SearcherBuilder::new()
      .ascii_case_insensitive(true)
      .match_kind(MatchKind::LeftmostLongest)
      // Keep in sync with order of CONTENT_TYPE_FROM_PATTERN.
      .build(patterns)
      .unwrap(),
    types,
  )
}

static CONTENT_TYPE_MATCHER: LazyLock<(Searcher, Vec<ContentType>)> =
  LazyLock::new(|| build_content_type_matcher(false, false));
static CONTENT_TYPE_MATCHER_OPAQUE_BRACE: LazyLock<(Searcher, Vec<ContentType>)> =
  LazyLock::new(|| build_content_type_matcher(true, false));
static CONTENT_TYPE_MATCHER_OPAQUE_CP: LazyLock<(Searcher, Vec<ContentType>)> =
  LazyLock::new(|| build_content_type_matcher(false, true));
static CONTENT_TYPE_MATCHER_OPAQUE_BRACE_CP: LazyLock<(Searcher, Vec<ContentType>)> =
  LazyLock::new(|| build_content_type_matcher(true, true));

static CLOSING_BRACE_BRACE: LazyLock<Searcher> =
  LazyLock::new(|| SearcherBuilder::new().build(["}}"]).unwrap());
static CLOSING_BRACE_HASH: LazyLock<Searcher> =
  LazyLock::new(|| SearcherBuilder::new().build(["#}"]).unwrap());
static CLOSING_BRACE_PERCENT: LazyLock<Searcher> =
  LazyLock::new(|| SearcherBuilder::new().build(["%}"]).unwrap());
static CLOSING_CHEVRON_PERCENT: LazyLock<Searcher> =
  LazyLock::new(|| SearcherBuilder::new().build(["%>"]).unwrap());

pub struct ParsedContent {
  pub children: Span,
  pub closing_tag_omitted: bool,
}

// Use empty slice for `grandparent` or `parent` if none.
pub fn parse_content<'c>(
  code: &mut Code<'c>,
  ns: Namespace,
  grandparent: &[u8],
  parent: &[u8],
) -> ParsedContent {
  // Elements whose content is being parsed, innermost last, each with where
  // its children start on `code.stack`. Kept here rather than in recursive
  // calls, so deep input cannot overflow the call stack.
  let mut open: Vec<(OpenElement<'c>, usize)> = Vec::new();
  let top = code.stack.len();
  loop {
    let n = open.len();
    let step = match open.last() {
      None => parse_siblings(code, ns, grandparent, parent, top),
      Some((e, base)) => {
        let gp = if n > 1 { &open[n - 2].0.name } else { parent };
        parse_siblings(code, e.ns.of_children(&e.name), gp, &e.name, *base)
      }
    };
    match step {
      Step::Child(e) => open.push((e, code.stack.len())),
      Step::End {
        closing_tag_omitted,
      } => {
        let base = open.last().map_or(top, |(_, base)| *base);
        let content = ParsedContent {
          children: code.finish_children(base),
          closing_tag_omitted,
        };
        let Some((e, _)) = open.pop() else {
          return content;
        };
        let parent = open.last().map_or(parent, |(e, _)| &e.name);
        let element = finish_element(code, e, parent, content);
        code.stack.push(element);
      }
    }
  }
}

enum Step<'c> {
  /// A child element whose content is markup, to be parsed next.
  Child(OpenElement<'c>),
  End {
    closing_tag_omitted: bool,
  },
}

/// Parses content into `code.stack` from `base` on until it ends or a child
/// element's content must be parsed.
fn parse_siblings<'c>(
  code: &mut Code<'c>,
  ns: Namespace,
  grandparent: &[u8],
  parent: &[u8],
  base: usize,
) -> Step<'c> {
  let matcher = match (
    code.opts.treat_brace_as_opaque,
    code.opts.treat_chevron_percent_as_opaque,
  ) {
    (false, false) => &CONTENT_TYPE_MATCHER,
    (true, false) => &CONTENT_TYPE_MATCHER_OPAQUE_BRACE,
    (false, true) => &CONTENT_TYPE_MATCHER_OPAQUE_CP,
    (true, true) => &CONTENT_TYPE_MATCHER_OPAQUE_BRACE_CP,
  };
  loop {
    let (text_len, mut typ) = match matcher.0.find(code.as_slice()) {
      Some(m) => (m.start(), matcher.1[m.pattern()]),
      None => (code.rem(), Text),
    };
    // Due to dropped malformed code, it's possible for two or more text nodes to be contiguous. Ensure they always get merged into one.
    // NOTE: Even though bangs/comments/etc. have no effect on layout, they still split text (e.g. `&am<!-- -->p`).
    // Text that is not whitespace ends the head: browsers close it and put
    // the text in the body (common in template files).
    let head_ends_at = (ns == Namespace::Html && parent == b"head")
      .then(|| {
        code.as_slice()[..text_len]
          .iter()
          .position(|c| !c.is_ascii_whitespace())
      })
      .flatten();
    let text_len = head_ends_at.unwrap_or(text_len);
    if head_ends_at.is_some() {
      typ = OmittedClosingTag;
      code.seen_head_close = true;
    };
    if text_len > 0 {
      let text = decode_entities(code.slice_and_shift(text_len), false);
      if !is_all_whitespace(&text) {
        code.body_started = true;
        // Browsers move such text out in front of the table (foster
        // parenting), which is not modelled.
        if ns == Namespace::Html
          && matches!(parent, b"table" | b"tbody" | b"thead" | b"tfoot" | b"tr")
        {
          code.unsupported = true;
        };
      };
      match code.stack[base..].last_mut() {
        Some(NodeData::Text { value }) => value.to_mut().extend_from_slice(&text),
        _ => code.stack.push(NodeData::Text { value: text }),
      };
    };
    // Check using Parsing.md tag rules.
    #[allow(clippy::if_same_then_else)] // For readability.
    if typ == OpeningTag || typ == ClosingTag {
      let name_c = peek_tag_name(code);
      let name: &[u8] = &name_c;
      if typ == OpeningTag && ns != Namespace::Html {
        if breaks_out_of_foreign_content(name) {
          // Close foreign elements until the parse is back in HTML content.
          typ = OmittedClosingTag;
        } else if name == b"font" {
          // Breaks out only with a color, face or size attribute.
          code.unsupported = true;
        };
      } else if typ == OpeningTag && parent == b"head" && !belongs_in_head(name) {
        // Browsers close the head first.
        typ = OmittedClosingTag;
      } else if typ == OpeningTag
        && matches!(
          name,
          b"caption"
            | b"col"
            | b"colgroup"
            | b"tbody"
            | b"td"
            | b"tfoot"
            | b"th"
            | b"thead"
            | b"tr"
        )
        && !code
          .open
          .iter()
          .any(|(n, ns)| *ns == Namespace::Html && matches!(n.as_ref(), b"table" | b"template"))
      {
        // Outside a table, a document parse ignores table-part start tags,
        // but a fragment parsed in a table context (HTMX swaps a `<tr>`)
        // keeps them, so the input is kept as is.
        code.unsupported = true;
      } else if typ == OpeningTag {
        debug_assert!(!name.is_empty());
        match tree::start_tag(&code.open, name, code.no_quirks) {
          // Closes the current element; ancestors are closed as the parse unwinds.
          Some(tree::Action::CloseAncestor) => typ = OmittedClosingTag,
          Some(_) => code.unsupported = true,
          None => {
            if can_omit_as_before(grandparent, parent, name) {
              // The upcoming opening tag implicitly closes the current element e.g. `<tr><td>(current position)<td>`.
              typ = OmittedClosingTag;
            };
          }
        };
      } else if name.is_empty() || !name[0].is_ascii_alphabetic() {
        // `</>` is dropped and `</1>` is a comment to browsers; drop until and including the next `>`.
        // Malformed code, drop until and including next `>`.
        typ = MalformedLeftChevronSlash;
      } else if name == b"br" {
        typ = StrayBr;
      } else if VOID_TAGS.contains(name) {
        // Closing tag for void element, drop.
        typ = IgnoredTag;
      } else if parent != name {
        typ = match tree::end_tag(&code.open, name) {
          tree::Action::Ignore => IgnoredTag,
          // Close the current element; the parent levels see the same tag again.
          tree::Action::CloseAncestor => OmittedClosingTag,
          // Before the body exists, browsers ignore end tags, `</br>` aside.
          tree::Action::EmptyP if !code.body_started => IgnoredTag,
          tree::Action::EmptyP => StrayP,
          tree::Action::Br => StrayBr,
          tree::Action::Unsupported => {
            code.unsupported = true;
            IgnoredTag
          }
        };
      };
      // In SVG and MathML these are ordinary foreign elements.
      if ns == Namespace::Html {
        typ = maybe_ignore_html_head_body(code, typ, parent, name);
      };
      if typ == OpeningTag && !belongs_in_head(name) {
        code.body_started = true;
      };
    };
    match typ {
      // The input ended before a closing tag, so it is omitted.
      Text => {
        return Step::End {
          closing_tag_omitted: true,
        }
      }
      OpeningTag => match start_element(code, ns, parent) {
        Started::Done(element) => code.stack.push(element),
        Started::Open(e) => return Step::Child(e),
      },
      ClosingTag => {
        return Step::End {
          closing_tag_omitted: false,
        }
      }
      Instruction => {
        let node = parse_instruction(code);
        code.stack.push(node);
      }
      // In SVG and MathML, CDATA is text that runs to `]]>`; in HTML it is a bogus comment.
      Bang
        if code
          .open
          .last()
          .is_some_and(|(_, ns)| *ns != Namespace::Html)
          && code.as_slice().starts_with(b"<![CDATA[") =>
      {
        let len = code
          .as_slice()
          .windows(3)
          .position(|w| w == b"]]>")
          .map_or(code.rem(), |m| m + 3);
        let node = NodeData::Opaque {
          raw_source: code.borrow_and_shift(len),
        };
        code.stack.push(node);
      }
      Bang => {
        let node = parse_bang(code);
        code.stack.push(node);
      }
      Comment => {
        let node = parse_comment(code);
        code.stack.push(node);
      }
      Doctype => {
        let doctype = parse_doctype(code);
        // Browsers read only a doctype that comes before any content.
        if parent.is_empty()
          && code.stack[base..].iter().all(|n| match n {
            NodeData::Text { value } => value.iter().all(|c| c.is_ascii_whitespace()),
            n => matches!(
              n,
              NodeData::Comment { .. } | NodeData::Bang { .. } | NodeData::Instruction { .. }
            ),
          })
        {
          // A doctype cut off by the end of input forces quirks mode.
          code.no_quirks =
            matches!(&doctype, NodeData::Doctype { legacy, ended: true } if table_closes_p(legacy));
        };
        code.stack.push(doctype);
      }
      // `</` at the end of the input is text to browsers.
      MalformedLeftChevronSlash if code.rem() == 2 => {
        let text = code.borrow_and_shift(2);
        code.body_started = true;
        match code.stack[base..].last_mut() {
          Some(NodeData::Text { value }) => value.to_mut().extend_from_slice(&text),
          _ => code.stack.push(NodeData::Text { value: text }),
        };
      }
      MalformedLeftChevronSlash => {
        code.shift(match crate::common::search::memchr(b'>', code.as_slice()) {
          Some(m) => m + 1,
          None => code.rem(),
        })
      }
      OmittedClosingTag => {
        return Step::End {
          closing_tag_omitted: true,
        }
      }
      IgnoredTag => {
        let tag = skip_tag(code);
        // Browsers copy a repeated <html> or <body> tag's attributes onto the element.
        if !tag.attributes.is_empty() && matches!(tag.name.as_ref(), b"html" | b"body") {
          code.unsupported = true;
        };
      }
      StrayP | StrayBr => {
        skip_tag(code);
        code.body_started = true;
        let p = typ == StrayP;
        code.stack.push(NodeData::Element {
          attributes: Span::default(),
          children: Span::default(),
          closing_tag: if p {
            ElementClosingTag::Present
          } else {
            ElementClosingTag::Void
          },
          name: Cow::Borrowed(if p { b"p" } else { b"br" }),
          namespace: Namespace::Html,
          raw_attributes: None,
        });
      }
      e @ (OpaqueBraceBrace | OpaqueBraceHash | OpaqueBracePercent | OpaqueChevronPercent) => {
        let closing_matcher = match e {
          OpaqueBraceBrace => &CLOSING_BRACE_BRACE,
          OpaqueBraceHash => &CLOSING_BRACE_HASH,
          OpaqueBracePercent => &CLOSING_BRACE_PERCENT,
          OpaqueChevronPercent => &CLOSING_CHEVRON_PERCENT,
          _ => unreachable!(),
        };
        // We must skip past opening as otherwise something like `{%}` matches both opening and closing delimiters.
        let len = match closing_matcher.find(&code.as_slice()[2..]) {
          // It's probably safer to assume it's implicitly closed by EOF instead of reinterpreting as literal HTML text and possibly mangling template code.
          Some(m) => m.end(),
          None => code.rem(),
        };
        let node = NodeData::Opaque {
          raw_source: code.borrow_and_shift(len),
        };
        code.stack.push(node);
      }
    };
  }
}
