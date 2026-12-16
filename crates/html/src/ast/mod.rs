use crate::common::spec::tag::ns::Namespace;
use std::borrow::Cow;
#[cfg(test)]
use std::collections::HashMap;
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

/// An element's attributes, sorted by name, so lookups are binary searches
/// and a tag with many attributes stays fast.
#[derive(Default, Eq, PartialEq)]
pub struct AttrMap<'a>(Vec<(Cow<'a, [u8]>, AttrVal<'a>)>);

impl<'a> AttrMap<'a> {
  /// Takes attributes in source order. Browsers keep the first of duplicate
  /// attributes and drop the rest, and so does this.
  pub fn from_source(mut attrs: Vec<(Cow<'a, [u8]>, AttrVal<'a>)>) -> AttrMap<'a> {
    // A stable sort keeps duplicates in source order, and dedup keeps the first.
    attrs.sort_by(|a, b| a.0.cmp(&b.0));
    attrs.dedup_by(|later, first| later.0 == first.0);
    AttrMap(attrs)
  }

  pub fn get(&self, name: &[u8]) -> Option<&AttrVal<'a>> {
    let i = self.0.binary_search_by(|a| a.0.as_ref().cmp(name)).ok()?;
    Some(&self.0[i].1)
  }

  pub fn contains_key(&self, name: &[u8]) -> bool {
    self.get(name).is_some()
  }

  pub fn is_empty(&self) -> bool {
    self.0.is_empty()
  }

  pub fn values(&self) -> impl Iterator<Item = &AttrVal<'a>> {
    self.0.iter().map(|a| &a.1)
  }

  pub fn iter(&self) -> impl Iterator<Item = (&[u8], &AttrVal<'a>)> {
    self.0.iter().map(|a| (a.0.as_ref(), &a.1))
  }
}

impl<'a> IntoIterator for AttrMap<'a> {
  type Item = (Cow<'a, [u8]>, AttrVal<'a>);
  type IntoIter = std::vec::IntoIter<(Cow<'a, [u8]>, AttrVal<'a>)>;

  fn into_iter(self) -> Self::IntoIter {
    self.0.into_iter()
  }
}

#[cfg(test)]
impl<'a, S> From<HashMap<Vec<u8>, AttrVal<'a>, S>> for AttrMap<'a> {
  fn from(m: HashMap<Vec<u8>, AttrVal<'a>, S>) -> AttrMap<'a> {
    AttrMap::from_source(m.into_iter().map(|(k, v)| (k.into(), v)).collect())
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
    attributes: AttrMap<'a>,
    children: Vec<NodeData<'a>>,
    // If the source doesn't have a closing tag, then we can't add one, as otherwise output could be longer than source.
    closing_tag: ElementClosingTag,
    name: Cow<'a, [u8]>,
    namespace: Namespace,
    // With template syntax preserved, a start tag holding template code keeps
    // everything between its name and `>` here, byte for byte, and
    // `attributes` is empty.
    raw_attributes: Option<Cow<'a, [u8]>>,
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
        .field("tag", &{
          let mut out = format!("{:?}:{}", namespace, from_utf8(name).unwrap());
          for (n, v) in attributes.iter() {
            out.push_str(format!(" {}={:?}", from_utf8(n).unwrap(), v).as_str());
          }
          out
        })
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
