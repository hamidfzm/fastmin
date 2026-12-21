use crate::ast::ElementClosingTag;
use crate::ast::NodeData;
use crate::ast::Span;
use crate::common::spec::tag::ns::Namespace;
use crate::common::spec::tag::EMPTY_SLICE;
use crate::parse::content::parse_content;
use crate::parse::element::parse_tag;
use crate::parse::Code;

/// The attributes in `s`, sorted by name.
fn attrs(code: &Code, s: Span) -> Vec<(Vec<u8>, Vec<u8>)> {
  code
    .doc
    .attributes(s)
    .iter()
    .map(|(n, v)| (n.to_vec(), v.as_slice().to_vec()))
    .collect()
}

#[test]
fn test_parse_tag() {
  let mut code = Code::new(
    br###"<input type


				 =
			"password"  "a"  = "  b  "   :cd  /e /=fg 	= /\h /i/ /j/k/l m=n=o q==\r/s/ / t] = /u  / w=//>"###,
  );
  let tag = parse_tag(&mut code);
  assert_eq!(&*tag.name, b"input");
  assert!(!tag.self_closing && !tag.truncated && tag.raw_attributes.is_none());
  let mut expected: Vec<(Vec<u8>, Vec<u8>)> = [
    (&b"type"[..], &b"password"[..]),
    (b"\"a\"", b"  b  "),
    (b":cd", b""),
    (b"e", b""),
    (b"=fg", b"/\\h"),
    (b"i", b""),
    (b"j", b""),
    (b"k", b""),
    (b"l", b""),
    (b"m", b"n=o"),
    (b"q", b"=\\r/s/"),
    (b"t]", b"/u"),
    (b"w", b"//"),
  ]
  .iter()
  .map(|(n, v)| (n.to_vec(), v.to_vec()))
  .collect();
  expected.sort();
  assert_eq!(attrs(&code, tag.attributes), expected);
}

#[test]
fn test_parse_element() {
  let mut code = Code::new(br#"<a b=\"c\"></a>"#);
  let content = parse_content(&mut code, Namespace::Html, EMPTY_SLICE, EMPTY_SLICE);
  let [elem] = code.doc.children(content.children) else {
    panic!("{:?}", code.doc.children(content.children));
  };
  let NodeData::Element {
    attributes,
    children,
    closing_tag,
    name,
    namespace,
    raw_attributes,
  } = elem
  else {
    panic!("{elem:?}");
  };
  assert_eq!(&**name, b"a");
  assert_eq!(
    (
      *closing_tag,
      *namespace,
      children.len,
      raw_attributes.is_none()
    ),
    (ElementClosingTag::Present, Namespace::Html, 0, true)
  );
  assert_eq!(
    attrs(&code, *attributes),
    vec![(b"b".to_vec(), br#"\"c\""#.to_vec())]
  );
}

#[test]
fn test_parse_tag_keeps_the_first_duplicate_attribute() {
  let mut code = Code::new(b"<a b=1 a=2 B=3 c b=4 A=5>");
  let tag = parse_tag(&mut code);
  let pair = |n: &[u8], v: &[u8]| (n.to_vec(), v.to_vec());
  assert_eq!(
    attrs(&code, tag.attributes),
    vec![pair(b"a", b"2"), pair(b"b", b"1"), pair(b"c", b"")]
  );
}
