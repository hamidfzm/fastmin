use crate::common::gen::codepoints::ALPHANUMERIC_OR_EQUALS;
use crate::common::gen::entities::EntityType;
use crate::common::gen::entities::ENTITY;
use crate::common::gen::entities::SHORTER_ENCODED_ENTITIES_DECODED;
use crate::common::gen::entities::SHORTER_ENCODED_ENTITIES_ENCODED;
use crate::common::pattern::TrieNodeMatch;
use crate::common::search::memchr;
use crate::common::search::MatchKind;
use crate::common::search::Searcher;
use crate::common::search::SearcherBuilder;
use std::sync::LazyLock;

static SHORTER_ENCODED_ENTITIES_ENCODED_SEARCHER: LazyLock<Searcher> = LazyLock::new(|| {
  SearcherBuilder::new()
    .match_kind(MatchKind::LeftmostLongest)
    .build(SHORTER_ENCODED_ENTITIES_DECODED)
    .unwrap()
});

/// Whether `encode_entities` returns `code` unchanged: it has no `&`, no
/// carriage return, and no 0xE2 byte, which starts every sequence that is
/// shorter encoded.
pub fn encodes_as_is(code: &[u8]) -> bool {
  !code.iter().any(|&c| matches!(c, b'&' | b'\r' | 0xE2))
}

// Encodes ampersands when necessary, as well as UTF-8 sequences that are shorter encoded.
// Does not handle context-specific escaping e.g. `>`, `'`, `"`.
// Set {@param must_end_with_semicolon} to true to pass validation.
pub fn encode_entities(
  mut code: &[u8],
  in_attr_val: bool,
  must_end_with_semicolon: bool,
) -> Vec<u8> {
  let mut res = Vec::<u8>::new();
  while !code.is_empty() {
    let (before, matched) = match memchr(b'&', code) {
      None => (code.len(), false),
      Some(n) => (n, true),
    };
    res.extend_from_slice(&code[..before]);
    code = &code[before..];
    if matched {
      let (start, end) = match ENTITY.longest_matching_prefix(code) {
        // Entity is malformed, so we can just ignore it.
        TrieNodeMatch::NotFound { reached } => (0, reached),
        TrieNodeMatch::Found { len, value } => (
          match value {
            EntityType::Named(_)
              if in_attr_val
                && code[len - 1] != b';'
                && code.get(len).is_some_and(|&c| ALPHANUMERIC_OR_EQUALS[c]) =>
            {
              // A named entity inside an attribute value that doesn't end with semicolon but is followed by an alphanumeric or `=` character is not decoded, so we don't need to encode.
              // https://html.spec.whatwg.org/multipage/parsing.html#named-character-reference-state.
              0
            }
            _ => {
              // The entity's own name follows, and in an attribute value
              // browsers leave `&amp` before a letter, digit or `=` as is.
              if must_end_with_semicolon
                || (in_attr_val && code.get(1).is_some_and(|&c| ALPHANUMERIC_OR_EQUALS[c]))
              {
                res.extend_from_slice(b"&amp;");
              } else {
                res.extend_from_slice(b"&amp");
              };
              // Skip the leading ampersand, as it will be replaced by `&amp`.
              1
            }
          },
          len,
        ),
      };
      res.extend_from_slice(&code[start..end]);
      code = &code[end..];
    };
  }
  let res = SHORTER_ENCODED_ENTITIES_ENCODED_SEARCHER
    .replace_all_bytes(&res, SHORTER_ENCODED_ENTITIES_ENCODED);
  // The input's line endings are normalised before parsing, so a carriage
  // return here came from a character reference; written raw, a browser
  // would read it as a line feed.
  if !res.contains(&b'\r') {
    return res;
  };
  let mut out = Vec::with_capacity(res.len() + 8);
  for c in res {
    match c {
      b'\r' => out.extend_from_slice(b"&#13;"),
      c => out.push(c),
    };
  }
  out
}
