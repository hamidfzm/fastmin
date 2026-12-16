use crate::common::gen::entities::SHORTER_ENCODED_ENTITIES_DECODED;
use crate::common::tests::all_strings;
use crate::entity::encode::encode_entities;
use crate::entity::encode::encodes_as_is;

#[test]
fn test_encode_entities_encodes_ampersands_when_they_form_valid_entities() {
  let out = encode_entities(
    b"1 is < &than 2 Y&amp;&ClockwiseContourIntegral",
    false,
    false,
  );
  assert_eq!(
    std::str::from_utf8(&out).unwrap(),
    "1 is < &than 2 Y&ampamp;&ClockwiseContourIntegral"
  );
}

#[test]
fn test_encode_entities_does_not_encode_valid_named_entities_inside_an_attr_value_if_they_do_not_end_with_a_semicolon_but_are_followed_by_an_alphanumeric_or_equals_character(
) {
  let out = encode_entities(
    b"https://a.com/b?c  = d&param=123&param;&lt&mdash;",
    true,
    false,
  );
  assert_eq!(
    std::str::from_utf8(&out).unwrap(),
    // `&amp` before a letter is not decoded in an attribute, so `&amp;` stays.
    "https://a.com/b?c  = d&param=123&param;&amp;lt&amp;mdash;"
  );
}

#[test]
fn test_encode_entities_encodes_utf8_sequences_that_are_shorter_encoded() {
  let out = encode_entities("\u{226A}\u{20D2}".as_bytes(), false, false);
  assert_eq!(std::str::from_utf8(&out).unwrap(), "&nLt;");
}

#[test]
fn test_encodes_as_is_matches_encode_entities() {
  assert!(SHORTER_ENCODED_ENTITIES_DECODED
    .iter()
    .all(|d| d[0] == 0xE2));
  let symbols: [&[u8]; 9] = [
    b"a",
    b"&",
    b"amp",
    b";",
    b"#",
    b"\r",
    b"\xE2\x89\xAA",
    b"\xE2\x83\x92",
    b"\xC3\xA9",
  ];
  for s in all_strings(&symbols, 4) {
    let unchanged = [false, true]
      .iter()
      .flat_map(|&attr| [false, true].map(|semi| encode_entities(&s, attr, semi)))
      .all(|out| out == s);
    if encodes_as_is(&s) {
      assert!(unchanged, "{s:?}");
    };
  }
}
