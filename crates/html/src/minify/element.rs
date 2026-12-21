use crate::ast::Doc;
use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::ast::Span;
use crate::cfg::Cfg;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::omission::can_omit_as_before;
use crate::common::spec::tag::omission::can_omit_as_last_node;
use crate::common::whitespace::is_all_whitespace;
use crate::minify::attr::minify_attr;
use crate::minify::attr::AttrMinified;
use crate::minify::content::is_kept_non_content;
use crate::minify::content::sets_display;
use crate::minify::content::siblings;
use crate::minify::content::Siblings;
use std::borrow::Cow;

/// Writes the start tag, and returns the children to write next, or `None`
/// for an element that has none.
#[allow(clippy::too_many_arguments)]
pub fn minify_element<'c>(
  cfg: &Cfg,
  out: &mut Vec<u8>,
  doc: &mut Doc<'c>,
  descendant_of_pre: bool,
  ns: Namespace,
  // Use an empty slice if none.
  parent: &[u8],
  // Use an empty slice if the next element or text sibling node is not an element.
  next_sibling_as_element_tag_name: &[u8],
  // If the last node of the parent is an element and it's this one.
  is_last_child_text_or_element_node: bool,
  name: Cow<'c, [u8]>,
  attributes: Span,
  raw_attributes: Option<Box<Cow<'c, [u8]>>>,
  closing_tag: ElementClosingTag,
  children: Span,
) -> Option<Siblings<'c>> {
  let tag_name: &[u8] = &name;
  // Output quoted attributes, followed by unquoted, to optimise space omission between attributes.
  let mut quoted = Vec::new();
  let mut unquoted = Vec::new();

  let attrs = doc.attributes(attributes);
  let is_meta_viewport = tag_name == b"meta"
    && attrs
      .get(b"name".as_ref())
      .filter(|a| a.value.eq_ignore_ascii_case(b"viewport"))
      .is_some();

  let is_script_with_language = tag_name == b"script" && attrs.contains_key(b"language".as_ref());

  let inline_by_style = ns == Namespace::Html && sets_display(attrs);
  for (name, value) in &mut doc.attrs[attributes.range()] {
    match minify_attr(
      cfg,
      ns,
      tag_name,
      is_meta_viewport,
      is_script_with_language,
      name,
      std::mem::take(&mut value.value),
    ) {
      AttrMinified::Redundant => {}
      a @ AttrMinified::NoValue => unquoted.push((name.clone(), a)),
      AttrMinified::Value(v) => {
        debug_assert!(v.len() > 0);
        if v.quoted() {
          quoted.push((name.clone(), v));
        } else {
          unquoted.push((name.clone(), AttrMinified::Value(v)));
        }
      }
    };
  }

  // Determinism.
  quoted.sort_unstable_by(|a, b| a.0.cmp(&b.0));
  unquoted.sort_unstable_by(|a, b| a.0.cmp(&b.0));

  // Attributes list could become empty after minification, so check opening tag omission eligibility after attributes minification.
  // A kept comment as the first child would otherwise end up outside the element.
  let first_child = doc
    .children(children)
    .iter()
    .find(|c| !matches!(c, NodeData::Text { value } if is_all_whitespace(value)));
  // Omission rules are for HTML elements; SVG and MathML ones of the same name keep their tags.
  let can_omit_opening_tag = ns == Namespace::Html
    && (tag_name == b"html" || tag_name == b"head")
    && quoted.len() + unquoted.len() == 0
    && !cfg.keep_html_and_head_opening_tags
    && raw_attributes.is_none()
    && !first_child.is_some_and(|c| is_kept_non_content(cfg, c));
  let has_element_child = doc
    .children(children)
    .iter()
    .any(|c| matches!(c, NodeData::Element { .. }));
  let can_omit_closing_tag = ns == Namespace::Html
    && !cfg.keep_closing_tags
    && (can_omit_as_before(parent, tag_name, next_sibling_as_element_tag_name)
      || (is_last_child_text_or_element_node && can_omit_as_last_node(parent, tag_name)));

  if let Some(raw) = raw_attributes {
    out.push(b'<');
    out.extend_from_slice(tag_name);
    out.extend_from_slice(&raw);
    out.push(b'>');
  } else if !can_omit_opening_tag {
    out.push(b'<');
    out.extend_from_slice(tag_name);

    for (i, (name, value)) in quoted.iter().enumerate() {
      if i == 0 || !cfg.allow_removing_spaces_between_attributes {
        out.push(b' ');
      };
      out.extend_from_slice(name);
      out.push(b'=');
      debug_assert!(value.quoted());
      value.out(out);
    }
    for (i, (name, value)) in unquoted.iter().enumerate() {
      // Write a space between unquoted attributes,
      // or after the tag name if it wasn't written already during `quoted` processing,
      // or if forced by Cfg.
      if i > 0 || (i == 0 && quoted.is_empty()) || !cfg.allow_removing_spaces_between_attributes {
        out.push(b' ');
      };
      out.extend_from_slice(name);
      if let AttrMinified::Value(v) = value {
        out.push(b'=');
        v.out(out);
      };
    }

    if closing_tag == ElementClosingTag::SelfClosing {
      // Write a space only if the last attribute is unquoted.
      if !unquoted.is_empty() {
        out.push(b' ');
      };
      out.push(b'/');
    };
    out.push(b'>');
  }

  if closing_tag == ElementClosingTag::SelfClosing || closing_tag == ElementClosingTag::Void {
    debug_assert!(children.is_empty());
    return None;
  };

  let child_ns = ns.of_children(tag_name);
  let descendant_of_pre = descendant_of_pre
    || (ns == Namespace::Html
      && (matches!(tag_name, b"pre" | b"listing")
        // Browsers lay out an option's content inline, blocks included, so
        // an option with elements keeps its whitespace as written.
        || (tag_name == b"option" && has_element_child)));
  Some(siblings(
    cfg,
    doc,
    child_ns,
    descendant_of_pre,
    name,
    // A `style` that sets `display` makes the default rules for the tag
    // unreliable; `span` rules keep all rendered whitespace.
    inline_by_style,
    closing_tag == ElementClosingTag::Present && !can_omit_closing_tag,
    children,
  ))
}
