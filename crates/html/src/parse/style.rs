use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::common::search::find_end_tag;
use crate::parse::content::ParsedContent;
use crate::parse::Code;

pub fn parse_style_content(code: &mut Code, lang: ScriptOrStyleLang) -> ParsedContent {
  let (len, closing_tag_omitted) = match find_end_tag(code.as_slice(), b"style") {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  ParsedContent {
    closing_tag_omitted,
    children: vec![NodeData::ScriptOrStyleContent {
      code: code.copy_and_shift(len),
      lang,
    }],
  }
}
