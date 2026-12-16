use crate::ast::NodeData;
use crate::common::gen::codepoints::WHITESPACE;
use crate::common::search::memchr;
use crate::parse::Code;

pub fn parse_doctype<'c>(code: &mut Code<'c>) -> NodeData<'c> {
  debug_assert!(code.as_slice()[..9].eq_ignore_ascii_case(b"<!doctype"));
  let start = code.take_checkpoint();
  code.shift(9);
  code.shift_while_in_lookup(WHITESPACE);
  let named_html = code.shift_if_next_seq_case_insensitive(b"html")
    && matches!(
      code.as_slice().first(),
      None | Some(b'\t' | b'\n' | b'\x0c' | b'\r' | b' ' | b'>')
    );
  if !named_html {
    // Any other name (or none, as in `<!DOCTYPE>`) selects quirks mode, so
    // keep the doctype exactly as written.
    code.restore_checkpoint(start);
    let len = memchr(b'>', code.as_slice()).map_or(code.rem(), |m| m + 1);
    return NodeData::Opaque {
      raw_source: code.borrow_and_shift(len),
    };
  };
  code.shift_while_in_lookup(WHITESPACE);
  let (len, matched) = match memchr(b'>', code.as_slice()) {
    Some(m) => (m, 1),
    None => (code.rem(), 0),
  };
  let data = code.borrow_and_shift(len);
  // It might be EOF.
  code.shift(matched);
  NodeData::Doctype {
    legacy: data,
    ended: matched > 0,
  }
}
