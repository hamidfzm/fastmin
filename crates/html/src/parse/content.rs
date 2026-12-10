use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::common::search::MatchKind;
use crate::common::search::Searcher;
use crate::common::search::SearcherBuilder;
use crate::common::spec::tag::ns::breaks_out_of_foreign_content;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::omission::can_omit_as_before;
use crate::common::spec::tag::void::VOID_TAGS;
use crate::entity::decode::decode_entities;
use crate::parse::bang::parse_bang;
use crate::parse::comment::parse_comment;
use crate::parse::content::ContentType::*;
use crate::parse::doctype::parse_doctype;
use crate::parse::element::parse_element;
use crate::parse::element::parse_tag;
use crate::parse::element::peek_tag_name;
use crate::parse::instruction::parse_instruction;
use crate::parse::tree;
use crate::parse::Code;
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
      if code.seen_html_open {
        IgnoredTag
      } else {
        code.seen_html_open = true;
        typ
      }
    }
    (OpeningTag, b"head", _) => {
      if code.seen_head_open {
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
      if code.seen_body_open {
        IgnoredTag
      } else {
        code.seen_body_open = true;
        typ
      }
    }
    _ => typ,
  }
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
  pub children: Vec<NodeData>,
  pub closing_tag_omitted: bool,
}

// Use empty slice for `grandparent` or `parent` if none.
pub fn parse_content(
  code: &mut Code,
  ns: Namespace,
  _grandparent: &[u8],
  parent: &[u8],
) -> ParsedContent {
  // We assume the closing tag has been omitted until we see one explicitly before EOF (or it has been omitted as per the spec).
  let mut closing_tag_omitted = true;
  let mut nodes = Vec::<NodeData>::new();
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
      match nodes.last_mut() {
        Some(NodeData::Text { value }) => value.extend_from_slice(&text),
        _ => nodes.push(NodeData::Text { value: text }),
      };
    };
    // Check using Parsing.md tag rules.
    #[allow(clippy::if_same_then_else)] // For readability.
    if typ == OpeningTag || typ == ClosingTag {
      let name = peek_tag_name(code);
      if typ == OpeningTag && ns != Namespace::Html {
        if breaks_out_of_foreign_content(&name) {
          // Close foreign elements until the parse is back in HTML content.
          typ = OmittedClosingTag;
        } else if name.as_slice() == b"font" {
          // Breaks out only with a color, face or size attribute.
          code.unsupported = true;
        };
      } else if typ == OpeningTag && parent == b"head" && !belongs_in_head(&name) {
        // Browsers close the head first.
        typ = OmittedClosingTag;
      } else if typ == OpeningTag {
        debug_assert!(!name.is_empty());
        match tree::start_tag(&code.open, &name) {
          // Closes the current element; ancestors are closed as the parse unwinds.
          Some(tree::Action::CloseAncestor) => typ = OmittedClosingTag,
          Some(_) => code.unsupported = true,
          None => {
            if can_omit_as_before(parent, &name) {
              // The upcoming opening tag implicitly closes the current element e.g. `<tr><td>(current position)<td>`.
              typ = OmittedClosingTag;
            };
          }
        };
      } else if name.is_empty() || !name[0].is_ascii_alphabetic() {
        // `</>` is dropped and `</1>` is a comment to browsers; drop until and including the next `>`.
        // Malformed code, drop until and including next `>`.
        typ = MalformedLeftChevronSlash;
      } else if name.as_slice() == b"br" {
        typ = StrayBr;
      } else if VOID_TAGS.contains(name.as_slice()) {
        // Closing tag for void element, drop.
        typ = IgnoredTag;
      } else if parent != name.as_slice() {
        typ = match tree::end_tag(&code.open, &name) {
          tree::Action::Ignore => IgnoredTag,
          // Close the current element; the parent levels see the same tag again.
          tree::Action::CloseAncestor => OmittedClosingTag,
          tree::Action::EmptyP => StrayP,
          tree::Action::Br => StrayBr,
          tree::Action::Unsupported => {
            code.unsupported = true;
            IgnoredTag
          }
        };
      };
      typ = maybe_ignore_html_head_body(code, typ, parent, &name);
    };
    match typ {
      Text => break,
      OpeningTag => nodes.push(parse_element(code, ns, parent)),
      ClosingTag => {
        closing_tag_omitted = false;
        break;
      }
      Instruction => nodes.push(parse_instruction(code)),
      Bang => nodes.push(parse_bang(code)),
      Comment => nodes.push(parse_comment(code)),
      Doctype => nodes.push(parse_doctype(code)),
      MalformedLeftChevronSlash => {
        code.shift(match crate::common::search::memchr(b'>', code.as_slice()) {
          Some(m) => m + 1,
          None => code.rem(),
        })
      }
      OmittedClosingTag => {
        closing_tag_omitted = true;
        break;
      }
      IgnoredTag => {
        let tag = parse_tag(code);
        // Browsers copy a repeated <html> or <body> tag's attributes onto the element.
        if !tag.attributes.is_empty() && matches!(tag.name.as_slice(), b"html" | b"body") {
          code.unsupported = true;
        };
      }
      StrayP | StrayBr => {
        parse_tag(code);
        let p = typ == StrayP;
        nodes.push(NodeData::Element {
          attributes: Default::default(),
          children: Vec::new(),
          closing_tag: if p {
            ElementClosingTag::Present
          } else {
            ElementClosingTag::Void
          },
          name: if p { b"p".to_vec() } else { b"br".to_vec() },
          namespace: Namespace::Html,
          next_sibling_element_name: Vec::new(),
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
        nodes.push(NodeData::Opaque {
          raw_source: code.copy_and_shift(len),
        });
      }
    };
  }
  ParsedContent {
    children: nodes,
    closing_tag_omitted,
  }
}
