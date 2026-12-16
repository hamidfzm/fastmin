use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::common::search::find_end_tag;
use crate::parse::content::ParsedContent;
use crate::parse::Code;

pub fn parse_script_content<'c>(code: &mut Code<'c>, lang: ScriptOrStyleLang) -> ParsedContent {
  let (len, closing_tag_omitted) = match find_end_tag(code.as_slice(), b"script") {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  let node = NodeData::ScriptOrStyleContent {
    code: code.borrow_and_shift(len),
    lang,
  };
  ParsedContent {
    closing_tag_omitted,
    children: code.only_child(node),
  }
}

/// Raw text up to `</name`, or to the end for `plaintext`, kept byte for byte.
pub fn parse_raw_text_content<'c>(code: &mut Code<'c>, name: &[u8]) -> ParsedContent {
  let end = if name == b"plaintext" {
    None
  } else {
    find_end_tag(code.as_slice(), name)
  };
  let (len, closing_tag_omitted) = match end {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  let node = NodeData::ScriptOrStyleContent {
    code: code.borrow_and_shift(len),
    lang: ScriptOrStyleLang::Data,
  };
  ParsedContent {
    closing_tag_omitted,
    children: code.only_child(node),
  }
}
