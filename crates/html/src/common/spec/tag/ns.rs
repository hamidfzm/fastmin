#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Namespace {
  Html,
  Svg,
  MathMl,
}

impl Namespace {
  /// The namespace an element named `tag` gets when its start tag appears in
  /// content of namespace `self`.
  pub fn of_element(self, tag: &[u8]) -> Namespace {
    match (self, tag) {
      (Namespace::Html, b"math") => Namespace::MathMl,
      (_, b"svg") => Namespace::Svg,
      (ns, _) => ns,
    }
  }

  /// The namespace of the children of element `tag` in namespace `self`:
  /// HTML and MathML text integration points hold HTML.
  pub fn of_children(self, tag: &[u8]) -> Namespace {
    match (self, tag) {
      (Namespace::Svg, b"foreignobject" | b"desc" | b"title")
      | (Namespace::MathMl, b"mi" | b"mo" | b"mn" | b"ms" | b"mtext") => Namespace::Html,
      (ns, _) => ns,
    }
  }
}

/// Start tags that end foreign (SVG or MathML) content: browsers pop out to
/// the nearest HTML element and process the tag there.
pub fn breaks_out_of_foreign_content(tag: &[u8]) -> bool {
  matches!(
    tag,
    b"b"
      | b"big"
      | b"blockquote"
      | b"body"
      | b"br"
      | b"center"
      | b"code"
      | b"dd"
      | b"div"
      | b"dl"
      | b"dt"
      | b"em"
      | b"embed"
      | b"h1"
      | b"h2"
      | b"h3"
      | b"h4"
      | b"h5"
      | b"h6"
      | b"head"
      | b"hr"
      | b"i"
      | b"img"
      | b"li"
      | b"listing"
      | b"menu"
      | b"meta"
      | b"nobr"
      | b"ol"
      | b"p"
      | b"pre"
      | b"ruby"
      | b"s"
      | b"small"
      | b"span"
      | b"strong"
      | b"strike"
      | b"sub"
      | b"sup"
      | b"table"
      | b"tt"
      | b"u"
      | b"ul"
      | b"var"
  )
}
