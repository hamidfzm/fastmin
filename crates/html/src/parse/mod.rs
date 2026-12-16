use crate::ast::span;
use crate::ast::Doc;
use crate::ast::NodeData;
use crate::ast::Span;
use crate::common::gen::codepoints::Lookup;
use std::borrow::Cow;

pub mod bang;
pub mod comment;
pub mod content;
pub mod doctype;
pub mod element;
pub mod instruction;
pub mod script;
pub mod style;
#[cfg(test)]
mod tests;
pub mod textarea;
pub mod title;
pub mod tree;

#[derive(Default, Clone, Debug)]
pub struct ParseOpts {
  pub treat_brace_as_opaque: bool,
  pub treat_chevron_percent_as_opaque: bool,
}

pub struct Code<'c> {
  code: &'c [u8],
  next: usize,
  pub(crate) opts: ParseOpts,

  pub seen_html_open: bool,
  pub seen_head_open: bool,
  pub seen_head_close: bool,
  pub seen_body_open: bool,

  /// Open elements, innermost last; mirrors the recursive parse.
  pub open: tree::OpenElements<'c>,
  /// Set when the input needs tree-building rules this parser does not
  /// model; the caller then keeps the input as is.
  pub unsupported: bool,
  /// Whether a leading doctype selects a mode where `<table>` closes `<p>`.
  pub no_quirks: bool,
  /// Set once text or a start tag has made browsers create the body, after
  /// which `<html>`, `<head>` and `<body>` start tags are ignored.
  pub body_started: bool,
  /// Set when a `<noscript>` would end in different places with scripting
  /// on (raw text) and off (markup).
  pub noscript_mismatch: bool,
  /// The nodes and attributes parsed so far.
  pub doc: Doc<'c>,
  /// Children of the elements being parsed, innermost last, until each
  /// element ends and its children move to `doc` as one run.
  pub stack: Vec<NodeData<'c>>,
}

#[derive(Copy, Clone)]
pub struct Checkpoint(usize);

impl<'c> Code<'c> {
  pub fn new_with_opts(code: &[u8], opts: ParseOpts) -> Code<'_> {
    Code {
      code,
      next: 0,
      opts,
      seen_html_open: false,
      seen_head_open: false,
      seen_head_close: false,
      seen_body_open: false,
      open: Vec::new(),
      no_quirks: false,
      body_started: false,
      noscript_mismatch: false,
      unsupported: false,
      doc: Doc {
        // Most pages have a node per 20 to 40 bytes; reserving for that
        // avoids copying the arrays as they grow.
        nodes: Vec::with_capacity(code.len() / 32),
        attrs: Vec::with_capacity(code.len() / 64),
      },
      stack: Vec::new(),
    }
  }

  /// Moves the nodes pushed to `stack` since `base` into `doc`, as one run
  /// of siblings.
  pub fn finish_children(&mut self, base: usize) -> Span {
    let start = self.doc.nodes.len();
    self.doc.nodes.extend(self.stack.drain(base..));
    span(start, self.doc.nodes.len())
  }

  /// Adds `node` to `doc` as the only child of an element.
  pub fn only_child(&mut self, node: NodeData<'c>) -> Span {
    self.doc.nodes.push(node);
    span(self.doc.nodes.len() - 1, self.doc.nodes.len())
  }

  pub fn new(code: &[u8]) -> Code<'_> {
    Code::new_with_opts(code, ParseOpts::default())
  }

  pub fn as_slice(&self) -> &'c [u8] {
    &self.code[self.next..]
  }

  pub fn take_checkpoint(&self) -> Checkpoint {
    Checkpoint(self.next)
  }

  pub fn restore_checkpoint(&mut self, cp: Checkpoint) {
    self.next = cp.0;
  }

  pub fn at_end(&self) -> bool {
    debug_assert!(self.next <= self.code.len());
    self.next == self.code.len()
  }

  pub fn shift_if_next(&mut self, c: u8) -> bool {
    if self.code.get(self.next).filter(|&&n| n == c).is_some() {
      self.next += 1;
      true
    } else {
      false
    }
  }

  pub fn shift_if_next_seq_case_insensitive(&mut self, seq: &[u8]) -> bool {
    if self
      .code
      .get(self.next..self.next + seq.len())
      .filter(|n| n.eq_ignore_ascii_case(seq))
      .is_some()
    {
      self.next += seq.len();
      true
    } else {
      false
    }
  }

  pub fn shift_if_next_in_lookup(&mut self, lookup: &'static Lookup) -> Option<u8> {
    let c = self.code.get(self.next).filter(|&&n| lookup[n]).copied();
    if c.is_some() {
      self.next += 1;
    };
    c
  }

  pub fn shift_if_next_not_in_lookup(&mut self, lookup: &'static Lookup) -> Option<u8> {
    let c = self.code.get(self.next).filter(|&&n| !lookup[n]).copied();
    if c.is_some() {
      self.next += 1;
    };
    c
  }

  pub fn shift(&mut self, n: usize) {
    self.next += n;
  }

  pub fn slice_and_shift(&mut self, n: usize) -> &'c [u8] {
    let str = &self.code[self.next..self.next + n];
    self.next += n;
    str
  }

  /// The next `n` bytes, borrowed from the input.
  pub fn borrow_and_shift(&mut self, n: usize) -> Cow<'c, [u8]> {
    Cow::Borrowed(self.slice_and_shift(n))
  }

  pub fn slice_and_shift_while_in_lookup(&mut self, lookup: &'static Lookup) -> &'c [u8] {
    let mut len = 0;
    loop {
      match self.code.get(self.next + len) {
        Some(&c) if lookup[c] => len += 1,
        _ => break,
      };
    }
    self.slice_and_shift(len)
  }

  pub fn slice_and_shift_while_not_in_lookup(&mut self, lookup: &'static Lookup) -> &'c [u8] {
    let mut len = 0;
    loop {
      match self.code.get(self.next + len) {
        Some(&c) if !lookup[c] => len += 1,
        _ => break,
      };
    }
    self.slice_and_shift(len)
  }

  // Returns the last character matched.
  pub fn shift_while_in_lookup(&mut self, lookup: &'static Lookup) -> Option<u8> {
    let mut last: Option<u8> = None;
    loop {
      match self.code.get(self.next) {
        Some(&c) if lookup[c] => {
          self.next += 1;
          last = Some(c);
        }
        _ => break,
      };
    }
    last
  }

  pub fn rem(&self) -> usize {
    self.code.len() - self.next
  }
}
