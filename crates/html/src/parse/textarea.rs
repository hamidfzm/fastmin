use crate::ast::NodeData;
use crate::ast::RcdataContentType;
use crate::common::search::find_end_tag;
use crate::entity::decode::decode_entities;
use crate::parse::content::ParsedContent;
use crate::parse::Code;

pub fn parse_textarea_content<'c>(code: &mut Code<'c>) -> ParsedContent<'c> {
  let (len, closing_tag_omitted) = match find_end_tag(code.as_slice(), b"textarea") {
    Some(m) => (m, false),
    None => (code.rem(), true),
  };
  ParsedContent {
    closing_tag_omitted,
    children: vec![NodeData::RcdataContent {
      typ: RcdataContentType::Textarea,
      text: decode_entities(code.slice_and_shift(len), false),
    }],
  }
}
