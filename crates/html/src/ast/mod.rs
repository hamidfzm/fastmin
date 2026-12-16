use crate::common::spec::tag::ns::Namespace;
use std::borrow::Cow;
use std::fmt::Debug;
use std::fmt::Formatter;
use std::str::from_utf8;

pub mod c14n;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ElementClosingTag {
  Omitted,
  Present,
  SelfClosing,
  Void,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[allow(clippy::upper_case_acronyms)]
pub enum ScriptOrStyleLang {
  CSS,
  Data,
  JS,
  JSModule,
}

/// A run of nodes or attributes in a [`Doc`].
#[derive(Copy, Clone, Default, Debug, Eq, PartialEq)]
pub struct Span {
  pub start: u32,
  pub len: u32,
}

impl Span {
  pub fn range(self) -> std::ops::Range<usize> {
    self.start as usize..(self.start + self.len) as usize
  }

  pub fn is_empty(self) -> bool {
    self.len == 0
  }
}

pub type Attr<'a> = (Cow<'a, [u8]>, AttrVal<'a>);

/// Every node and attribute of a parsed document, in two arrays. An element
/// holds its children and attributes as spans of them, so a document costs
/// two allocations instead of a few per element.
#[derive(Default)]
pub struct Doc<'a> {
  pub nodes: Vec<NodeData<'a>>,
  pub attrs: Vec<Attr<'a>>,
}

impl<'a> Doc<'a> {
  pub fn children(&self, s: Span) -> &[NodeData<'a>] {
    &self.nodes[s.range()]
  }

  pub fn attributes(&self, s: Span) -> AttrMap<'_, 'a> {
    AttrMap(&self.attrs[s.range()])
  }

  /// Sorts the attributes from `start` on, given in source order, by name.
  /// Browsers keep the first of duplicate attributes and drop the rest, and
  /// so does this.
  pub fn finish_attributes(&mut self, start: usize) -> Span {
    // A stable sort keeps duplicates in source order.
    self.attrs[start..].sort_by(|a, b| a.0.cmp(&b.0));
    let mut kept = start;
    for i in start..self.attrs.len() {
      if kept == start || self.attrs[kept - 1].0 != self.attrs[i].0 {
        self.attrs.swap(kept, i);
        kept += 1;
      };
    }
    self.attrs.truncate(kept);
    span(start, kept)
  }
}

pub fn span(start: usize, end: usize) -> Span {
  Span {
    start: start as u32,
    len: (end - start) as u32,
  }
}

/// An element's attributes, sorted by name, so lookups are binary searches
/// and a tag with many attributes stays fast.
#[derive(Copy, Clone)]
pub struct AttrMap<'s, 'a>(pub &'s [Attr<'a>]);

impl<'s, 'a> AttrMap<'s, 'a> {
  pub fn get(self, name: &[u8]) -> Option<&'s AttrVal<'a>> {
    let i = self.0.binary_search_by(|a| a.0.as_ref().cmp(name)).ok()?;
    Some(&self.0[i].1)
  }

  pub fn contains_key(self, name: &[u8]) -> bool {
    self.get(name).is_some()
  }

  pub fn values(self) -> impl Iterator<Item = &'s AttrVal<'a>> {
    self.0.iter().map(|a| &a.1)
  }

  pub fn iter(self) -> impl Iterator<Item = (&'s [u8], &'s AttrVal<'a>)> {
    self.0.iter().map(|a| (a.0.as_ref(), &a.1))
  }
}

pub struct AttrVal<'a> {
  // For serialisation only, not used for equality or value.
  pub quote: Option<u8>,
  pub value: Cow<'a, [u8]>,
}

impl AttrVal<'_> {
  pub fn as_slice(&self) -> &[u8] {
    &self.value
  }
}

impl Debug for AttrVal<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    f.write_str(from_utf8(&self.value).unwrap())
  }
}

impl PartialEq for AttrVal<'_> {
  fn eq(&self, other: &Self) -> bool {
    self.value == other.value
  }
}

impl Eq for AttrVal<'_> {}

#[derive(Eq, PartialEq, Debug)]
pub enum RcdataContentType {
  Textarea,
  Title,
}

// Derive Eq for testing.
#[derive(Eq, PartialEq)]
pub enum NodeData<'a> {
  Bang {
    code: Cow<'a, [u8]>,
    // If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
    ended: bool,
  },
  Comment {
    code: Cow<'a, [u8]>,
    // If the source unexpectedly ended before `-->`, we can't add it, as otherwise output could be longer than source.
    ended: bool,
  },
  Doctype {
    legacy: Cow<'a, [u8]>,
    // If the source unexpectedly ended before `>`, we can't add it, as otherwise output could be longer than source.
    ended: bool,
  },
  Element {
    attributes: Span,
    children: Span,
    // If the source doesn't have a closing tag, then we can't add one, as otherwise output could be longer than source.
    closing_tag: ElementClosingTag,
    name: Cow<'a, [u8]>,
    namespace: Namespace,
    // With template syntax preserved, a start tag holding template code keeps
    // everything between its name and `>` here, byte for byte, and
    // `attributes` is empty.
    raw_attributes: Option<Box<Cow<'a, [u8]>>>,
  },
  Instruction {
    code: Cow<'a, [u8]>,
    // If the source unexpectedly ended before `?>`, we can't add it, as otherwise output could be longer than source.
    ended: bool,
  },
  // <title> or <textarea> element contents.
  RcdataContent {
    typ: RcdataContentType,
    text: Cow<'a, [u8]>,
  },
  // Entities should not be decoded in ScriptOrStyleContent.
  ScriptOrStyleContent {
    code: Cow<'a, [u8]>,
    lang: ScriptOrStyleLang,
  },
  Text {
    value: Cow<'a, [u8]>,
  },
  // Usually templating syntax, including any opening and closing delimiters.
  Opaque {
    raw_source: Cow<'a, [u8]>,
  },
}

impl Debug for NodeData<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
    match self {
      NodeData::Bang { code, ended } => f
        .debug_struct("Bang")
        .field("code", &from_utf8(code).unwrap().to_string())
        .field("ended", ended)
        .finish(),
      NodeData::Comment { code, ended } => f
        .debug_struct("Comment")
        .field("code", &from_utf8(code).unwrap().to_string())
        .field("ended", ended)
        .finish(),
      NodeData::Doctype { legacy, ended } => f
        .debug_struct("Doctype")
        .field("legacy", &from_utf8(legacy).unwrap().to_string())
        .field("ended", ended)
        .finish(),
      NodeData::Element {
        attributes,
        children,
        closing_tag,
        name,
        namespace,
        ..
      } => f
        .debug_struct("Element")
        .field(
          "tag",
          &format!("{:?}:{}", namespace, from_utf8(name).unwrap()),
        )
        .field("attributes", attributes)
        .field("children", children)
        .field("closing_tag", closing_tag)
        .finish(),
      NodeData::Instruction { code, ended } => f
        .debug_struct("Instruction")
        .field("code", &from_utf8(code).unwrap().to_string())
        .field("ended", ended)
        .finish(),
      NodeData::RcdataContent { typ, text } => f
        .debug_struct("RcdataContent")
        .field("typ", typ)
        .field("text", &from_utf8(text).unwrap().to_string())
        .finish(),
      NodeData::ScriptOrStyleContent { code, lang } => f
        .debug_struct("ScriptOrStyleContent")
        .field("code", &from_utf8(code).unwrap().to_string())
        .field("lang", lang)
        .finish(),
      NodeData::Text { value } => f.write_str(from_utf8(value).unwrap()),
      NodeData::Opaque { raw_source } => f
        .debug_struct("Opaque")
        .field("raw_source", &from_utf8(raw_source).unwrap().to_string())
        .finish(),
    }
  }
}
