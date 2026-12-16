use crate::ast::NodeData;
use crate::common::search::Searcher;
use crate::common::search::SearcherBuilder;
use crate::parse::Code;
use std::sync::LazyLock;

static COMMENT_END: LazyLock<Searcher> =
  LazyLock::new(|| SearcherBuilder::new().build(["-->", "--!>"]).unwrap());

pub fn parse_comment<'c>(code: &mut Code<'c>) -> NodeData<'c> {
  debug_assert!(code.as_slice().starts_with(b"<!--"));
  code.shift(4);
  // `<!-->` and `<!--->` are empty comments to browsers, and `--!>` also ends one.
  let (len, matched) = match code.as_slice() {
    [b'>', ..] => (0, 1),
    [b'-', b'>', ..] => (0, 2),
    rest => match COMMENT_END.find(rest) {
      Some(m) => (m.start(), m.end() - m.start()),
      None => (code.rem(), 0),
    },
  };
  let data = code.borrow_and_shift(len);
  // It might be EOF.
  code.shift(matched);
  NodeData::Comment {
    code: data,
    ended: matched > 0,
  }
}
