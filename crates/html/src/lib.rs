#![deny(unsafe_code)]

use crate::ast::c14n::c14n_serialise_ast;
pub use crate::cfg::Cfg;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::EMPTY_SLICE;
use crate::minify::content::minify_content;
use crate::parse::content::parse_content;
use crate::parse::Code;
use parse::ParseOpts;
use std::io::Write;

mod ast;
mod cfg;
mod common;
mod entity;
mod minify;
mod parse;
mod tag;
#[cfg(test)]
mod tests;

/// Minifies UTF-8 HTML code, represented as an array of bytes.
///
/// # Arguments
///
/// * `code` - A slice of bytes representing the source code to minify.
/// * `cfg` - Configuration object to adjust minification approach.
///
/// # Examples
///
/// ```
/// use fastmin_html::{Cfg, minify};
///
/// let mut code: &[u8] = b"<p>  Hello, world!  </p>";
/// let mut cfg = Cfg::new();
/// cfg.keep_comments = true;
/// let minified = minify(&code, &cfg);
/// assert_eq!(minified, b"<p>Hello, world!".to_vec());
/// ```
pub fn minify(src: &[u8], cfg: &Cfg) -> Vec<u8> {
  // Browsers drop a leading byte-order mark before parsing. Leading ones are
  // written back as they are, since the first also selects the encoding.
  let mut rest = src;
  while let Some(r) = rest.strip_prefix(b"\xEF\xBB\xBF") {
    rest = r;
  }
  if rest.len() < src.len() {
    let mut out = src[..src.len() - rest.len()].to_vec();
    out.extend(minify(rest, cfg));
    return out;
  };
  // Browsers turn CRLF and lone CR into LF before parsing; so does this, and
  // a carriage return left in a decoded value then marks a `&#13;`.
  let normalized;
  let input = if src.contains(&b'\r') {
    normalized = normalize_newlines(src);
    &normalized
  } else {
    src
  };
  // Spans into the document's arrays are 32-bit; each node or attribute
  // takes at least a byte of input, so this bound keeps them in range.
  if input.len() > u32::MAX as usize {
    return src.to_vec();
  };
  let mut code = Code::new_with_opts(
    input,
    ParseOpts {
      treat_brace_as_opaque: cfg.preserve_brace_template_syntax,
      treat_chevron_percent_as_opaque: cfg.preserve_chevron_percent_template_syntax,
    },
  );
  let parsed = parse_content(&mut code, Namespace::Html, EMPTY_SLICE, EMPTY_SLICE);
  if code.unsupported
    || content_after_closed_body(&code.doc, parsed.children)
    || noscript_could_end_early(&code.doc, parsed.children, false)
  {
    // Malformed nesting that browsers repair with machinery this parser does
    // not model (see parse/tree.rs): unminified is better than different.
    return src.to_vec();
  }
  let mut out = Vec::with_capacity(src.len());
  minify_content(
    cfg,
    &mut out,
    &mut code.doc,
    Namespace::Html,
    false,
    EMPTY_SLICE,
    parsed.children,
  );
  // Minifying can form a `</noscript` that was not there (whitespace
  // removed from a value, an end tag written for an SVG element), so the
  // output must pass the same noscript checks as the input.
  let opts = code.opts.clone();
  drop(code);
  if out.windows(9).any(|w| w.eq_ignore_ascii_case(b"<noscript")) {
    let mut check = Code::new_with_opts(&out, opts);
    let reparsed = parse_content(&mut check, Namespace::Html, EMPTY_SLICE, EMPTY_SLICE);
    if check.noscript_mismatch || noscript_could_end_early(&check.doc, reparsed.children, false) {
      return src.to_vec();
    };
  };
  out.shrink_to_fit();
  out
}

pub fn canonicalise<T: Write>(out: &mut T, src: &[u8]) -> std::io::Result<()> {
  let mut code = Code::new(src);
  let parsed = parse_content(&mut code, Namespace::Html, EMPTY_SLICE, EMPTY_SLICE);
  for c in code.doc.children(parsed.children) {
    c14n_serialise_ast(out, &code.doc, c)?;
  }
  Ok(())
}

/// Browsers keep the body open after `</body>` and `</html>`: text and
/// elements that follow are appended to it, next to its last text. This
/// parser closes it instead, so such documents are not modelled.
fn content_after_closed_body(doc: &ast::Doc, root: ast::Span) -> bool {
  let nodes = doc.children(root);
  use ast::{ElementClosingTag, NodeData};
  let closed = |n: &NodeData, tag: &[u8]| matches!(n, NodeData::Element { name, closing_tag: ElementClosingTag::Present, namespace: Namespace::Html, .. } if **name == *tag);
  let content = |n: &NodeData| match n {
    NodeData::Text { value } => value.iter().any(|c| !c.is_ascii_whitespace()),
    NodeData::Element { .. } | NodeData::Opaque { .. } => true,
    _ => false,
  };
  let after = |nodes: &[NodeData], tag: &[u8]| {
    nodes
      .iter()
      .position(|n| closed(n, tag))
      .is_some_and(|i| nodes[i + 1..].iter().any(content))
  };
  after(nodes, b"html")
    || after(nodes, b"body")
    || nodes.iter().any(|n| match n {
      NodeData::Element {
        name,
        children,
        namespace: Namespace::Html,
        ..
      } if **name == *b"html" => after(doc.children(*children), b"body"),
      _ => false,
    })
}

/// With scripting on, a noscript's content is raw text up to the first
/// `</noscript`. Text is written back with `<` escaped, but attribute values
/// and `textarea` or `title` text keep a decoded `<`, so `&lt;/noscript&gt;`
/// there would end the element early and turn what follows into markup.
fn noscript_could_end_early(doc: &ast::Doc, nodes: ast::Span, inside: bool) -> bool {
  use ast::NodeData;
  let ends = |v: &[u8]| v.windows(10).any(|w| w.eq_ignore_ascii_case(b"</noscript"));
  // Runs of siblings left to check, kept here rather than in recursive
  // calls, so deep input cannot overflow the call stack.
  let mut todo = vec![(nodes, inside)];
  while let Some((nodes, inside)) = todo.pop() {
    for n in doc.children(nodes) {
      match n {
        NodeData::Element {
          name,
          namespace,
          attributes,
          children,
          ..
        } => {
          let inside = inside || (*namespace == Namespace::Html && **name == *b"noscript");
          if inside
            && doc
              .attributes(*attributes)
              .values()
              .any(|v| ends(v.as_slice()))
          {
            return true;
          };
          todo.push((*children, inside));
        }
        NodeData::RcdataContent { text, .. } if inside && ends(text) => return true,
        _ => {}
      }
    }
  }
  false
}

fn normalize_newlines(src: &[u8]) -> Vec<u8> {
  let mut out = Vec::with_capacity(src.len());
  let mut i = 0;
  while i < src.len() {
    if src[i] == b'\r' {
      out.push(b'\n');
      if src.get(i + 1) == Some(&b'\n') {
        i += 1;
      };
    } else {
      out.push(src[i]);
    };
    i += 1;
  }
  out
}
