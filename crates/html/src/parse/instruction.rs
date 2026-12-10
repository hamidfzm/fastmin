use crate::ast::NodeData;
use crate::common::search::memchr;
use crate::parse::Code;

pub fn parse_instruction(code: &mut Code) -> NodeData {
  debug_assert!(code.as_slice().starts_with(b"<?"));
  code.shift(2);
  // Browsers read `<?` as a bogus comment that ends at the first `>`, so
  // `code` keeps the `?` of a `?>` ending.
  let (len, matched) = match memchr(b'>', code.as_slice()) {
    Some(m) => (m, 1),
    None => (code.rem(), 0),
  };
  let data = code.copy_and_shift(len);
  // It might be EOF.
  code.shift(matched);
  NodeData::Instruction {
    code: data,
    ended: matched > 0,
  }
}
