use super::rcdata::minify_rcdata;
use crate::ast::Attr;
use crate::ast::AttrMap;
use crate::ast::Doc;
use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::ast::Span;
use crate::cfg::Cfg;
use crate::common::pattern::Replacer;
use crate::common::search::MatchKind;
use crate::common::search::SearcherBuilder;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::whitespace::get_whitespace_minification_for_tag;
use crate::common::spec::tag::whitespace::is_block_level;
use crate::common::spec::tag::whitespace::WhitespaceMinification;
use crate::common::whitespace::collapse_whitespace;
use crate::common::whitespace::is_all_whitespace;
use crate::common::whitespace::left_trim;
use crate::common::whitespace::right_trim;
use crate::entity::encode::encode_entities;
use crate::entity::encode::encodes_as_is;
use crate::minify::bang::minify_bang;
use crate::minify::comment::minify_comment;
use crate::minify::css::minify_css;
use crate::minify::doctype::minify_doctype;
use crate::minify::element::minify_element;
use crate::minify::instruction::minify_instruction;
use crate::minify::js::minify_js;
use crate::minify::js::TopLevelMode;
use std::borrow::Cow;
use std::sync::LazyLock;

fn build_optimal_chevron_replacer() -> Replacer {
  let mut patterns = Vec::<Vec<u8>>::new();
  let mut replacements = Vec::<Vec<u8>>::new();

  // Replace all `<` with a `&LT` if it's followed by an ASCII letter, `/`, `!`, or `?`.
  for c in 0u8..128u8 {
    if c.is_ascii_alphabetic() || c == b'/' || c == b'!' || c == b'?' {
      patterns.push(vec![b'<', c]);
      replacements.push(vec![b'&', b'L', b'T', c]);
    };
  }

  Replacer::new(
    SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(patterns)
      .unwrap(),
    replacements,
  )
}

fn build_whatwg_chevron_replacer() -> Replacer {
  Replacer::new(
    SearcherBuilder::new().build(["<"]).unwrap(),
    vec!["&lt;".into()],
  )
}

static OPTIMAL_CHEVRON_REPLACER: LazyLock<Replacer> = LazyLock::new(build_optimal_chevron_replacer);
static WHATWG_CHEVRON_REPLACER: LazyLock<Replacer> = LazyLock::new(build_whatwg_chevron_replacer);

/// Whether `n` can render: text that is not only whitespace, or an element
/// that browsers draw. Whitespace on either side of anything else collapses
/// into one run.
fn renders(n: &NodeData, attrs: &[Attr]) -> bool {
  match n {
    NodeData::Text { value } => !is_all_whitespace(value),
    n => is_drawn_element(n, attrs),
  }
}

/// Elements the browser's own stylesheet does not hide (`display: none`).
fn is_drawn_element(n: &NodeData, attrs: &[Attr]) -> bool {
  let NodeData::Element {
    name,
    namespace,
    attributes,
    ..
  } = n
  else {
    return false;
  };
  let attributes = AttrMap(&attrs[attributes.range()]);
  *namespace != Namespace::Html
    || !(matches!(
      name.as_ref(),
      b"script" | b"style" | b"template" | b"link" | b"meta" | b"base" | b"title"
    ) || (**name == *b"dialog" && !attributes.contains_key(b"open".as_slice()))
      || attributes
        .get(b"hidden".as_slice())
        .is_some_and(|v| !v.as_slice().eq_ignore_ascii_case(b"until-found")))
}

/// Whether `n` is a comment-like node that will be written out. Browsers
/// put such a node where it appears, so an end tag next to it cannot be
/// omitted without moving it into another element.
pub fn is_kept_non_content(cfg: &Cfg, n: &NodeData) -> bool {
  match n {
    NodeData::Comment { code, .. } => {
      cfg.keep_comments || (code.starts_with(b"#") && cfg.keep_ssi_comments)
    }
    NodeData::Bang { .. } => !cfg.remove_bangs,
    NodeData::Instruction { .. } => !cfg.remove_processing_instructions,
    NodeData::Doctype { .. } | NodeData::Opaque { .. } => true,
    _ => false,
  }
}

/// Whether a `style` attribute may change how the element is laid out
/// (`display`, `float`, `position`). Such an element is treated as inline,
/// which keeps the whitespace around and inside it: safe whatever the
/// layout turns out to be.
pub fn sets_display(attributes: AttrMap<'_, '_>) -> bool {
  attributes.get(b"style".as_slice()).is_some_and(|v| {
    let v = v.as_slice().to_ascii_lowercase();
    [&b"display"[..], b"float", b"position"]
      .iter()
      .any(|p| v.windows(p.len()).any(|w| w == *p))
  })
}

fn is_block_element(n: &NodeData, attrs: &[Attr]) -> bool {
  matches!(n, NodeData::Element { name, namespace: Namespace::Html, attributes, .. }
    if is_block_level(name) && !sets_display(AttrMap(&attrs[attributes.range()])))
}

pub fn minify_content<'c>(
  cfg: &Cfg,
  out: &mut Vec<u8>,
  doc: &mut Doc<'c>,
  ns: Namespace,
  descendant_of_pre: bool,
  // Use empty slice if none.
  parent: &'c [u8],
  children: Span,
) {
  // Elements being written, innermost last. Kept here rather than in
  // recursive calls, so deep input cannot overflow the call stack.
  let mut open = vec![siblings(
    cfg,
    doc,
    ns,
    descendant_of_pre,
    Cow::Borrowed(parent),
    false,
    false,
    children,
  )];
  while let Some(s) = open.last_mut() {
    let i = s.next;
    if i == s.children.len as usize {
      if s.close {
        out.extend_from_slice(b"</");
        out.extend_from_slice(&s.name);
        out.push(b'>');
      };
      open.pop();
      continue;
    };
    s.next += 1;
    let c = std::mem::replace(
      &mut doc.nodes[s.children.start as usize + i],
      NodeData::Text {
        value: Cow::Borrowed(b""),
      },
    );
    match c {
      NodeData::Bang { code, ended } => minify_bang(cfg, out, &code, ended),
      NodeData::Comment { code, ended } => minify_comment(cfg, out, &code, ended),
      NodeData::Doctype { legacy, ended } => minify_doctype(cfg, out, &legacy, ended),
      NodeData::Element {
        attributes,
        children,
        closing_tag,
        name,
        namespace: child_ns,
        raw_attributes,
      } => {
        if let Some(inner) = minify_element(
          cfg,
          out,
          doc,
          s.descendant_of_pre,
          child_ns,
          s.parent(),
          &s.next_sibling_element_name[i],
          (i as isize) == s.last,
          name,
          attributes,
          raw_attributes,
          closing_tag,
          children,
        ) {
          open.push(inner);
        };
      }
      NodeData::Instruction { code, ended } => minify_instruction(cfg, out, &code, ended),
      NodeData::RcdataContent { typ, text } => minify_rcdata(cfg, out, typ, &text),
      NodeData::ScriptOrStyleContent { code, lang: _ } if code.is_empty() => {}
      NodeData::ScriptOrStyleContent { code, lang } => match lang {
        ScriptOrStyleLang::CSS => minify_css(cfg, out, &code),
        ScriptOrStyleLang::Data => out.extend_from_slice(&code),
        ScriptOrStyleLang::JS => minify_js(cfg, TopLevelMode::Global, out, &code),
        ScriptOrStyleLang::JSModule => minify_js(cfg, TopLevelMode::Module, out, &code),
      },
      // Nothing to escape, even before template code.
      NodeData::Text { value } if encodes_as_is(&value) && !value.contains(&b'<') => {
        out.extend_from_slice(&value)
      }
      NodeData::Text { value } => {
        let encode = |text: &[u8]| {
          let min = encode_entities(text, false, !cfg.allow_optimal_entities);
          if cfg.allow_optimal_entities {
            OPTIMAL_CHEVRON_REPLACER.replace_all(&min)
          } else {
            WHATWG_CHEVRON_REPLACER.replace_all(&min)
          }
        };
        // Before template code, a final `&` that may still start a reference
        // and a final `<` are escaped in full.
        let open_ref = s.before_template[i]
          .then(|| value.iter().rposition(|&c| c == b'&'))
          .flatten()
          .filter(|&at| {
            value[at + 1..]
              .iter()
              .all(|c| c.is_ascii_alphanumeric() || *c == b'#')
          });
        let mut min = match open_ref {
          Some(at) => {
            let mut min = encode(&value[..at]);
            min.extend_from_slice(b"&amp;");
            min.extend_from_slice(&value[at + 1..]);
            min
          }
          None => encode(&value),
        };
        if s.before_template[i] && min.last() == Some(&b'<') {
          min.pop();
          min.extend_from_slice(b"&lt;");
        };
        out.extend_from_slice(&min);
      }
      NodeData::Opaque { raw_source } => out.extend_from_slice(&raw_source),
    };
  }
}

/// Children of an element (or of the document) being written, with what is
/// worked out for them before the first is written.
pub struct Siblings<'c> {
  /// The element's name, written as the end tag after the children.
  name: Cow<'c, [u8]>,
  /// Whether the element's `style` sets `display`; then its whitespace
  /// follows `span` rules.
  inline_by_style: bool,
  close: bool,
  descendant_of_pre: bool,
  children: Span,
  /// Index of the next child to write.
  next: usize,
  next_sibling_element_name: Vec<Cow<'c, [u8]>>,
  last: isize,
  before_template: Vec<bool>,
}

impl<'c> Siblings<'c> {
  /// The name the whitespace and tag omission rules go by.
  fn parent(&self) -> &[u8] {
    if self.inline_by_style {
      b"span"
    } else {
      &self.name
    }
  }
}

/// Trims and collapses the whitespace in `children` before they are
/// written. `close` says whether `</name>` follows them.
#[allow(clippy::too_many_arguments)]
pub fn siblings<'c>(
  cfg: &Cfg,
  doc: &mut Doc<'c>,
  ns: Namespace,
  descendant_of_pre: bool,
  name: Cow<'c, [u8]>,
  inline_by_style: bool,
  close: bool,
  children: Span,
) -> Siblings<'c> {
  let parent: &[u8] = if inline_by_style { b"span" } else { &name };
  let Doc { nodes, attrs } = doc;
  let attrs = attrs.as_slice();
  let nodes = &mut nodes[children.range()];
  let &WhitespaceMinification {
    collapse,
    destroy_whole,
    trim,
  } = get_whitespace_minification_for_tag(ns, parent, descendant_of_pre);

  // Whitespace-only text keeps an element from matching `:empty`, so an
  // element whose content would vanish keeps one space.
  let had_whitespace = !matches!(parent, b"" | b"html" | b"head")
    && nodes
      .iter()
      .any(|n| matches!(n, NodeData::Text { value } if !value.is_empty()));

  // TODO Document or fix: even though bangs/comments/etc. don't affect layout, we don't collapse/destroy-whole/trim combined text nodes across bangs/comments/etc., as that's too complex and is ambiguous about which nodes should whitespace be deleted from.
  // The nearest rendering sibling on each side of every node, computed up
  // front so long runs of comments stay linear: whether one exists, and
  // whether it is a block-level element. Text only loses whitespace below,
  // so whether a node renders does not change.
  let mut prev_rendering = Vec::with_capacity(nodes.len());
  let mut last = None;
  for n in nodes.iter() {
    prev_rendering.push(last);
    if renders(n, attrs) {
      last = Some(is_block_element(n, attrs));
    };
  }
  let mut next_rendering = vec![None; nodes.len()];
  last = None;
  for (i, n) in nodes.iter().enumerate().rev() {
    next_rendering[i] = last;
    if renders(n, attrs) {
      last = Some(is_block_element(n, attrs));
    };
  }
  // Whether the nearest earlier non-empty text or drawn element is text
  // ending in a space.
  let mut after_space = false;

  let mut found_first_text_or_elem = false;
  let mut index_of_last_nonempty_text_or_elem: isize = -1;
  // For each element, the name of the next sibling if that is an element and
  // no text or kept comment comes between them; empty otherwise.
  let mut next_sibling_element_name = vec![Cow::Borrowed(&b""[..]); nodes.len()];
  for i in 0..nodes.len() {
    let n = &mut nodes[i];
    match n {
      NodeData::Element { name, .. } => {
        if index_of_last_nonempty_text_or_elem > -1 {
          let prev = index_of_last_nonempty_text_or_elem as usize;
          next_sibling_element_name[prev] = name.clone();
        };
        found_first_text_or_elem = true;
        index_of_last_nonempty_text_or_elem = i as isize;
        if is_drawn_element(n, attrs) {
          after_space = false;
        };
      }
      NodeData::Text { value } => {
        if !found_first_text_or_elem {
          // This is the first element or text node, and it's a text node.
          if trim {
            left_trim(value);
          };
          // Keep trimming past comments until something renders.
          found_first_text_or_elem = !value.is_empty();
        };
        // Our parser is guaranteed to output contiguous text as a single node,
        // so the adjacent nodes to a text node (not counting comments/bangs/etc.) should be elements.
        // TODO debug_assert this and add tests.
        // Whitespace between two inline siblings renders as a space, so only
        // drop it at the container's edges or next to a block-level sibling.
        // Upstream dropped it whenever the container was block-level, which
        // turned `<div><a>x</a> <a>y</a></div>` into "xy".
        // Next to a block-level sibling it sits at a line edge, where CSS never
        // renders it, whatever the container.
        let (prev, next) = (prev_rendering[i], next_rendering[i]);
        // Whitespace runs separated only by comments or unrendered elements
        // collapse into one, so only the first is needed.
        if is_all_whitespace(value)
          && ((destroy_whole && (ns != Namespace::Html || prev.is_none() || next.is_none()))
            || (collapse && (after_space || prev == Some(true) || next == Some(true))))
        {
          *value = Cow::Borrowed(b"");
        } else if collapse {
          collapse_whitespace(value);
        };
        if !value.is_empty() {
          index_of_last_nonempty_text_or_elem = i as isize;
          after_space = value.ends_with(b" ");
        };
      }
      n if is_kept_non_content(cfg, n) => index_of_last_nonempty_text_or_elem = -1,
      _ => {}
    };
  }
  if trim {
    // Trim the end, past comments, until something renders.
    for n in nodes.iter_mut().rev() {
      match n {
        NodeData::Text { value } => {
          right_trim(value);
          if !value.is_empty() {
            break;
          };
        }
        NodeData::Element { .. } => break,
        _ => {}
      };
    }
  }

  if had_whitespace
    && nodes.iter().all(|n| match n {
      NodeData::Text { value } => value.is_empty(),
      n => !matches!(n, NodeData::Element { .. } | NodeData::Opaque { .. }),
    })
  {
    if let Some(NodeData::Text { value }) = nodes
      .iter_mut()
      .find(|n| matches!(n, NodeData::Text { .. }))
    {
      value.to_mut().push(b' ');
    };
  };

  // Text runs that become adjacent once dropped comments, bangs or
  // instructions are gone are encoded as one, so a `<` or `&` ending one run
  // cannot join the next into a tag or a character reference.
  let mut last_text = None;
  for i in 0..nodes.len() {
    match &nodes[i] {
      NodeData::Text { value } if value.is_empty() => {}
      NodeData::Text { .. } => match last_text {
        None => last_text = Some(i),
        Some(j) => {
          let moved = std::mem::replace(
            &mut nodes[i],
            NodeData::Text {
              value: Cow::Borrowed(b""),
            },
          );
          if let (NodeData::Text { value: tail }, NodeData::Text { value }) = (moved, &mut nodes[j])
          {
            value.to_mut().extend_from_slice(&tail);
          };
        }
      },
      n @ (NodeData::Comment { .. } | NodeData::Bang { .. } | NodeData::Instruction { .. })
        if !is_kept_non_content(cfg, n) => {}
      _ => last_text = None,
    }
  }

  // Text runs that template code follows: a rendered value could complete a
  // `<` or `&` that ends them into a tag or a character reference.
  let mut before_template = vec![false; nodes.len()];
  let mut template_next = false;
  for i in (0..nodes.len()).rev() {
    match &nodes[i] {
      NodeData::Text { value } if value.is_empty() => {}
      NodeData::Text { .. } => {
        before_template[i] = template_next;
        template_next = false;
      }
      NodeData::Opaque { .. } => template_next = true,
      n @ (NodeData::Comment { .. } | NodeData::Bang { .. } | NodeData::Instruction { .. })
        if !is_kept_non_content(cfg, n) => {}
      _ => template_next = false,
    }
  }

  Siblings {
    name,
    inline_by_style,
    close,
    descendant_of_pre,
    children,
    next: 0,
    next_sibling_element_name,
    last: index_of_last_nonempty_text_or_elem,
    before_template,
  }
}
