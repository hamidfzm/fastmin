use crate::ast::NodeData;
use crate::ast::ScriptOrStyleLang;
use crate::common::search::find_end_tag;
use crate::parse::content::ParsedContent;
use crate::parse::Code;

pub fn parse_style_content<'c>(code: &mut Code<'c>, lang: ScriptOrStyleLang) -> ParsedContent {
  let (len, closing_tag_omitted) = match find_end_tag(code.as_slice(), b"style") {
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
