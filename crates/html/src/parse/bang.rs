use crate::ast::NodeData;
use crate::common::search::memchr;
use crate::parse::Code;

pub fn parse_bang<'c>(code: &mut Code<'c>) -> NodeData<'c> {
  debug_assert!(code.as_slice().starts_with(b"<!"));
  code.shift(2);
  let (len, matched) = match memchr(b'>', code.as_slice()) {
    Some(m) => (m, 1),
    None => (code.rem(), 0),
  };
  let data = code.borrow_and_shift(len);
  // It might be EOF.
  code.shift(matched);
  NodeData::Bang {
    code: data,
    ended: matched > 0,
  }
}
