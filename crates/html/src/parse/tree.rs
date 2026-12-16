//! The parts of the HTML tree construction algorithm (WHATWG HTML, section
//! 13.2.6) that decide what an end tag or an implicitly closing start tag
//! does to the stack of open elements. The parser is recursive, so the stack
//! here mirrors its call stack.
//!
//! Upstream minify-html dropped every end tag that did not match the current
//! element. Browsers instead close ancestors (`<div><span>a</div>b`), create
//! elements (`</p>`, `</br>`), or run the adoption agency algorithm for
//! formatting elements. The first two are modelled; for the last, and for
//! the rarer cases, the document is reported as unsupported and served
//! unminified rather than changed.

use crate::common::spec::tag::ns::Namespace;
use std::borrow::Cow;

pub type OpenElements<'a> = Vec<(Cow<'a, [u8]>, Namespace)>;

pub enum Action {
  /// The browser ignores the tag.
  Ignore,
  /// The tag closes an open ancestor and everything above it.
  CloseAncestor,
  /// `</p>` with no `<p>` in scope: the browser inserts an empty `<p>`.
  EmptyP,
  /// `</br>` is treated as `<br>`.
  Br,
  /// Needs browser machinery this parser does not model.
  Unsupported,
}

fn is_formatting(name: &[u8]) -> bool {
  matches!(
    name,
    b"a"
      | b"b"
      | b"big"
      | b"code"
      | b"em"
      | b"font"
      | b"i"
      | b"nobr"
      | b"s"
      | b"small"
      | b"strike"
      | b"strong"
      | b"tt"
      | b"u"
  )
}

fn is_special(name: &[u8], ns: Namespace) -> bool {
  match ns {
    Namespace::Html => matches!(
      name,
      b"address"
        | b"applet"
        | b"area"
        | b"article"
        | b"aside"
        | b"base"
        | b"basefont"
        | b"bgsound"
        | b"blockquote"
        | b"body"
        | b"br"
        | b"button"
        | b"caption"
        | b"center"
        | b"col"
        | b"colgroup"
        | b"dd"
        | b"details"
        | b"dir"
        | b"div"
        | b"dl"
        | b"dt"
        | b"embed"
        | b"fieldset"
        | b"figcaption"
        | b"figure"
        | b"footer"
        | b"form"
        | b"frame"
        | b"frameset"
        | b"h1"
        | b"h2"
        | b"h3"
        | b"h4"
        | b"h5"
        | b"h6"
        | b"head"
        | b"header"
        | b"hgroup"
        | b"hr"
        | b"html"
        | b"iframe"
        | b"img"
        | b"input"
        | b"keygen"
        | b"li"
        | b"link"
        | b"listing"
        | b"main"
        | b"marquee"
        | b"menu"
        | b"meta"
        | b"nav"
        | b"noembed"
        | b"noframes"
        | b"noscript"
        | b"object"
        | b"ol"
        | b"p"
        | b"param"
        | b"plaintext"
        | b"pre"
        | b"script"
        | b"search"
        | b"section"
        | b"select"
        | b"source"
        | b"style"
        | b"summary"
        | b"table"
        | b"tbody"
        | b"td"
        | b"template"
        | b"textarea"
        | b"tfoot"
        | b"th"
        | b"thead"
        | b"title"
        | b"tr"
        | b"track"
        | b"ul"
        | b"wbr"
        | b"xmp"
    ),
    Namespace::Svg => matches!(name, b"foreignobject" | b"desc" | b"title"),
    Namespace::MathMl => matches!(
      name,
      b"mi" | b"mo" | b"mn" | b"ms" | b"mtext" | b"annotation-xml"
    ),
  }
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
  Default,
  ListItem,
  Button,
  Table,
}

fn is_scope_boundary(name: &[u8], ns: Namespace, scope: Scope) -> bool {
  match (ns, scope) {
    (Namespace::Html, Scope::Table) => matches!(name, b"html" | b"table" | b"template"),
    (Namespace::Html, _) => {
      matches!(
        name,
        b"applet"
          | b"caption"
          | b"html"
          | b"table"
          | b"td"
          | b"th"
          | b"marquee"
          | b"object"
          | b"template"
      ) || (scope == Scope::ListItem && matches!(name, b"ol" | b"ul"))
        || (scope == Scope::Button && name == b"button")
    }
    (_, Scope::Table) => false,
    (ns, _) => is_special(name, ns),
  }
}

/// Index of the topmost open HTML element accepted by `is_target`, if it is in scope.
fn in_scope(open: &OpenElements, scope: Scope, is_target: impl Fn(&[u8]) -> bool) -> Option<usize> {
  for (i, (n, ns)) in open.iter().enumerate().rev() {
    if *ns == Namespace::Html && is_target(n) {
      return Some(i);
    };
    if is_scope_boundary(n, *ns, scope) {
      return None;
    };
  }
  None
}

/// Closing elements above `k` is only safe when none of them is a formatting
/// element, which the browser would recreate later. Closing a cell or
/// caption clears them, so those are fine.
fn close_above(open: &OpenElements, k: usize) -> Action {
  let clears_formatting = matches!(
    open[k].0.as_ref(),
    b"td" | b"th" | b"caption" | b"applet" | b"marquee" | b"object" | b"template"
  );
  if !clears_formatting
    && open[k + 1..]
      .iter()
      .any(|(n, ns)| *ns == Namespace::Html && is_formatting(n))
  {
    Action::Unsupported
  } else {
    Action::CloseAncestor
  }
}

/// What a browser does with `</name>` when the current node is not `name`.
pub fn end_tag(open: &OpenElements, name: &[u8]) -> Action {
  // Inside SVG or MathML, the end tag closes the nearest foreign element of
  // that name; reaching an HTML element hands it to the HTML rules below.
  for (i, (n, ns)) in open.iter().enumerate().rev() {
    if *ns == Namespace::Html {
      break;
    };
    if **n == *name {
      return close_above(open, i);
    };
  }
  let is_open = || {
    open
      .iter()
      .any(|(n, ns)| *ns == Namespace::Html && **n == *name)
  };
  let target = match name {
    b"br" => return Action::Br,
    // Switch insertion modes but never pop anything.
    b"body" | b"html" => return Action::Ignore,
    b"p" => match in_scope(open, Scope::Button, |n| n == b"p") {
      None => return Action::EmptyP,
      k => k,
    },
    b"li" => in_scope(open, Scope::ListItem, |n| n == b"li"),
    b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6" => {
      match in_scope(open, Scope::Default, |n| {
        matches!(n, b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6")
      }) {
        // `</h2>` closes an open `<h1>`.
        Some(k) if open[k].0 != name => return Action::Unsupported,
        k => k,
      }
    }
    // `</form>` takes the form off the stack but leaves its open children
    // there, which a recursive parser cannot express.
    b"form" => {
      return if is_open() {
        Action::Unsupported
      } else {
        Action::Ignore
      }
    }
    // Pops up to the nearest template, whatever scope is in between.
    b"template" => open
      .iter()
      .rposition(|(n, ns)| *ns == Namespace::Html && **n == *b"template"),
    b"td" | b"th" | b"tr" | b"tbody" | b"thead" | b"tfoot" | b"table" | b"caption"
    | b"colgroup" => {
      match in_scope(open, Scope::Table, |n| n == name) {
        // Inside a table this may close a `tr` or `tbody` the browser
        // created itself (`<table><td>a</tr><td>b`), which is not tracked.
        None
          if open
            .iter()
            .any(|(n, ns)| *ns == Namespace::Html && **n == *b"table") =>
        {
          return Action::Unsupported
        }
        k => k,
      }
    }
    _ if is_formatting(name) => {
      return if is_open() {
        Action::Unsupported
      } else {
        Action::Ignore
      }
    }
    // The "in body" end tags closed by scope. Other special elements, such as
    // `noscript`, fall to "any other end tag" below.
    b"address" | b"applet" | b"article" | b"aside" | b"blockquote" | b"button" | b"center"
    | b"dd" | b"details" | b"dialog" | b"dir" | b"div" | b"dl" | b"dt" | b"fieldset"
    | b"figcaption" | b"figure" | b"footer" | b"header" | b"hgroup" | b"listing" | b"main"
    | b"marquee" | b"menu" | b"nav" | b"object" | b"ol" | b"pre" | b"search" | b"section"
    | b"summary" | b"ul" => in_scope(open, Scope::Default, |n| n == name),
    _ => {
      // "Any other end tag": the nearest match, unless a special element comes first.
      let mut found = None;
      for (i, (n, ns)) in open.iter().enumerate().rev() {
        if *ns == Namespace::Html && **n == *name {
          found = Some(i);
          break;
        };
        if is_special(n, *ns) {
          break;
        };
      }
      found
    }
  };
  match target {
    None => Action::Ignore,
    Some(k) => close_above(open, k),
  }
}

fn closes_p(name: &[u8]) -> bool {
  matches!(
    name,
    b"address"
      | b"article"
      | b"aside"
      | b"blockquote"
      | b"center"
      | b"details"
      | b"dialog"
      | b"dir"
      | b"div"
      | b"dl"
      | b"fieldset"
      | b"figcaption"
      | b"figure"
      | b"footer"
      | b"header"
      | b"hgroup"
      | b"main"
      | b"menu"
      | b"nav"
      | b"ol"
      | b"p"
      | b"search"
      | b"section"
      | b"summary"
      | b"ul"
      | b"h1"
      | b"h2"
      | b"h3"
      | b"h4"
      | b"h5"
      | b"h6"
      | b"pre"
      | b"listing"
      | b"form"
      | b"li"
      | b"dd"
      | b"dt"
      | b"plaintext"
      | b"hr"
      | b"xmp"
      | b"table"
  )
}

/// Whether `<name>` closes open elements first, per the "in body" rules for
/// `li`, `dd`/`dt` and the start tags that close a `<p>`.
/// `no_quirks` is false when the document may be in quirks mode, where
/// `<table>` nests inside an open `<p>` instead.
pub fn start_tag(open: &OpenElements, name: &[u8], no_quirks: bool) -> Option<Action> {
  let item: &[&[u8]] = match name {
    b"li" => &[b"li"],
    b"dd" | b"dt" => &[b"dd", b"dt"],
    _ => &[],
  };
  if !item.is_empty() {
    for (i, (n, ns)) in open.iter().enumerate().rev() {
      if *ns == Namespace::Html && item.contains(&n.as_ref()) {
        return Some(close_above(open, i));
      };
      if is_special(n, *ns) && !matches!(n.as_ref(), b"address" | b"div" | b"p") {
        break;
      };
    }
  };
  if closes_p(name) {
    if let Some(k) = in_scope(open, Scope::Button, |n| n == b"p") {
      if name == b"table" && !no_quirks {
        return Some(Action::Unsupported);
      };
      return Some(close_above(open, k));
    };
  };
  let heading = |n: &[u8]| matches!(n, b"h1" | b"h2" | b"h3" | b"h4" | b"h5" | b"h6");
  if heading(name)
    && open
      .last()
      .is_some_and(|(n, ns)| *ns == Namespace::Html && heading(n))
  {
    return Some(close_above(open, open.len() - 1));
  };
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  fn open<'a>(names: &[&'a str]) -> OpenElements<'a> {
    names
      .iter()
      .map(|n| (n.as_bytes().into(), Namespace::Html))
      .collect()
  }

  #[test]
  fn end_tags() {
    assert!(matches!(
      end_tag(&open(&["div", "span"]), b"div"),
      Action::CloseAncestor
    ));
    assert!(matches!(
      end_tag(&open(&["div", "b"]), b"div"),
      Action::Unsupported
    ));
    assert!(matches!(end_tag(&open(&["div"]), b"p"), Action::EmptyP));
    assert!(matches!(
      end_tag(&open(&["p", "button"]), b"p"),
      Action::EmptyP
    ));
    assert!(matches!(
      end_tag(&open(&["p", "span"]), b"p"),
      Action::CloseAncestor
    ));
    assert!(matches!(
      end_tag(&open(&["div", "p"]), b"span"),
      Action::Ignore
    ));
    assert!(matches!(
      end_tag(&open(&["span", "div"]), b"span"),
      Action::Ignore
    ));
    assert!(matches!(
      end_tag(&open(&["table", "tr", "td", "b"]), b"td"),
      Action::CloseAncestor
    ));
    assert!(matches!(
      end_tag(&open(&["table", "tr", "td", "span"]), b"tr"),
      Action::CloseAncestor
    ));
    assert!(matches!(end_tag(&open(&["div"]), b"br"), Action::Br));
    assert!(matches!(
      end_tag(&open(&["table", "td"]), b"tr"),
      Action::Unsupported
    ));
    assert!(matches!(end_tag(&open(&["div"]), b"tr"), Action::Ignore));
    assert!(matches!(
      end_tag(&open(&["template", "b", "icon"]), b"template"),
      Action::CloseAncestor
    ));
    assert!(matches!(
      end_tag(&open(&["div"]), b"template"),
      Action::Ignore
    ));
    assert!(matches!(
      end_tag(&open(&["form", "div"]), b"form"),
      Action::Unsupported
    ));
    assert!(matches!(end_tag(&open(&["p", "b"]), b"i"), Action::Ignore));
    assert!(matches!(
      end_tag(&open(&["b", "p"]), b"b"),
      Action::Unsupported
    ));
  }

  #[test]
  fn foreign_end_tags() {
    let svg = vec![
      (b"svg"[..].into(), Namespace::Svg),
      (b"g"[..].into(), Namespace::Svg),
    ];
    assert!(matches!(end_tag(&svg, b"svg"), Action::CloseAncestor));
    let math = vec![
      (b"math"[..].into(), Namespace::MathMl),
      (b"mi"[..].into(), Namespace::MathMl),
    ];
    assert!(matches!(end_tag(&math, b"math"), Action::CloseAncestor));
  }

  #[test]
  fn start_tags() {
    assert!(matches!(
      start_tag(&open(&["p", "span"]), b"div", true),
      Some(Action::CloseAncestor)
    ));
    assert!(matches!(
      start_tag(&open(&["p", "b"]), b"div", true),
      Some(Action::Unsupported)
    ));
    assert!(start_tag(&open(&["p", "button"]), b"div", true).is_none());
    assert!(matches!(
      start_tag(&open(&["ul", "li", "span"]), b"li", true),
      Some(Action::CloseAncestor)
    ));
    assert!(start_tag(&open(&["li", "ul"]), b"li", true).is_none());
    assert!(start_tag(&open(&["p"]), b"span", true).is_none());
    assert!(matches!(
      start_tag(&open(&["p"]), b"table", true),
      Some(Action::CloseAncestor)
    ));
    assert!(matches!(
      start_tag(&open(&["p"]), b"table", false),
      Some(Action::Unsupported)
    ));
  }
}
