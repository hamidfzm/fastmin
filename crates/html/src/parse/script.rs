use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::common::search::find_end_tag;
use crate::parse::content::ParsedContent;
use crate::parse::Code;

pub fn parse_script_content<'c>(code: &mut Code<'c>, lang: ScriptOrStyleLang) -> ParsedContent<'c> {
  let (len, closing_tag_omitted) = match find_end_tag(code.as_slice(), b"script") {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  ParsedContent {
    closing_tag_omitted,
    children: vec![NodeData::ScriptOrStyleContent {
      code: code.borrow_and_shift(len),
      lang,
    }],
  }
}

/// Raw text up to `</name`, or to the end for `plaintext`, kept byte for byte.
pub fn parse_raw_text_content<'c>(code: &mut Code<'c>, name: &[u8]) -> ParsedContent<'c> {
  let end = if name == b"plaintext" {
    None
  } else {
    find_end_tag(code.as_slice(), name)
  };
  let (len, closing_tag_omitted) = match end {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  ParsedContent {
    closing_tag_omitted,
    children: vec![NodeData::ScriptOrStyleContent {
      code: code.borrow_and_shift(len),
      lang: ScriptOrStyleLang::Data,
    }],
  }
}
