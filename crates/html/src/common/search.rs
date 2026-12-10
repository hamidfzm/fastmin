//! Multi-pattern byte search, standard library only.
//!
//! Replaces the `aho-corasick` and `memchr` crates for the small, fixed
//! pattern sets this crate uses. Patterns are stored in a byte trie and
//! matched leftmost-longest, which is what every multi-pattern caller asks
//! for and is identical to leftmost-first for the single-pattern callers.

use std::convert::Infallible;

pub fn memchr(needle: u8, haystack: &[u8]) -> Option<usize> {
  haystack.iter().position(|&c| c == needle)
}

/// Start of the first `</name` end tag in raw text, matched ASCII
/// case-insensitively. Like browsers, the name must be followed by
/// whitespace, `/` or `>`: `</scriptx>` does not end a script.
pub fn find_end_tag(hay: &[u8], name: &[u8]) -> Option<usize> {
  let mut from = 0;
  while let Some(i) = hay[from..].windows(2).position(|w| w == b"</") {
    let at = from + i;
    let after = at + 2 + name.len();
    if hay.len() > after
      && hay[at + 2..after].eq_ignore_ascii_case(name)
      && matches!(
        hay[after],
        b'\t' | b'\n' | b'\x0c' | b'\r' | b' ' | b'/' | b'>'
      )
    {
      return Some(at);
    }
    from = at + 2;
  }
  None
}

#[derive(Clone, Copy)]
pub enum MatchKind {
  LeftmostLongest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
  start: usize,
  end: usize,
  pattern: usize,
}

impl Match {
  pub fn start(&self) -> usize {
    self.start
  }

  pub fn end(&self) -> usize {
    self.end
  }

  pub fn pattern(&self) -> usize {
    self.pattern
  }
}

#[derive(Default)]
pub struct SearcherBuilder {
  case_insensitive: bool,
}

impl SearcherBuilder {
  pub fn new() -> Self {
    Self::default()
  }

  pub fn ascii_case_insensitive(&mut self, yes: bool) -> &mut Self {
    self.case_insensitive = yes;
    self
  }

  pub fn match_kind(&mut self, _kind: MatchKind) -> &mut Self {
    self
  }

  /// Never fails; returns `Result` so call sites read like the crate it replaces.
  pub fn build<I, P>(&self, patterns: I) -> Result<Searcher, Infallible>
  where
    I: IntoIterator<Item = P>,
    P: AsRef<[u8]>,
  {
    let mut s = Searcher {
      case_insensitive: self.case_insensitive,
      nodes: vec![Node::new()],
    };
    for (id, p) in patterns.into_iter().enumerate() {
      let mut cur = 0;
      for &b in p.as_ref() {
        let b = s.fold(b) as usize;
        cur = match s.nodes[cur].next[b] {
          0 => {
            s.nodes.push(Node::new());
            let n = (s.nodes.len() - 1) as u32;
            s.nodes[cur].next[b] = n;
            n as usize
          }
          n => n as usize,
        };
      }
      // Like aho-corasick, an earlier duplicate pattern wins.
      s.nodes[cur].pattern.get_or_insert(id);
    }
    Ok(s)
  }
}

struct Node {
  next: [u32; 256],
  pattern: Option<usize>,
}

impl Node {
  fn new() -> Self {
    Node {
      next: [0; 256],
      pattern: None,
    }
  }
}

pub struct Searcher {
  case_insensitive: bool,
  nodes: Vec<Node>,
}

impl Searcher {
  #[inline]
  fn fold(&self, b: u8) -> u8 {
    if self.case_insensitive {
      b.to_ascii_lowercase()
    } else {
      b
    }
  }

  /// Longest pattern starting exactly at `at`, as `(end, pattern)`.
  #[inline]
  fn longest_at(&self, hay: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut cur = 0;
    let mut best = None;
    for (i, &b) in hay[at..].iter().enumerate() {
      match self.nodes[cur].next[self.fold(b) as usize] {
        0 => break,
        n => cur = n as usize,
      };
      if let Some(p) = self.nodes[cur].pattern {
        best = Some((at + i + 1, p));
      };
    }
    best
  }

  pub fn find(&self, hay: &[u8]) -> Option<Match> {
    self.find_from(hay, 0)
  }

  fn find_from(&self, hay: &[u8], from: usize) -> Option<Match> {
    let root = &self.nodes[0].next;
    let mut at = from;
    while at < hay.len() {
      if root[self.fold(hay[at]) as usize] != 0 {
        if let Some((end, pattern)) = self.longest_at(hay, at) {
          return Some(Match {
            start: at,
            end,
            pattern,
          });
        };
      };
      at += 1;
    }
    None
  }

  pub fn replace_all_bytes<R: AsRef<[u8]>>(&self, hay: &[u8], replacements: &[R]) -> Vec<u8> {
    let mut out = Vec::with_capacity(hay.len());
    let mut last = 0;
    while let Some(m) = self.find_from(hay, last) {
      out.extend_from_slice(&hay[last..m.start]);
      out.extend_from_slice(replacements[m.pattern].as_ref());
      last = m.end;
    }
    out.extend_from_slice(&hay[last..]);
    out
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn leftmost_longest() {
    let s = SearcherBuilder::new()
      .match_kind(MatchKind::LeftmostLongest)
      .build(["<!", "<!--", "<!doctype", "</"])
      .unwrap();
    let m = s.find(b"ab<!-- x").unwrap();
    assert_eq!((m.start(), m.end(), m.pattern()), (2, 6, 1));
    let m = s.find(b"<!-x").unwrap();
    assert_eq!((m.start(), m.end(), m.pattern()), (0, 2, 0));
    assert!(s.find(b"plain <text>").is_none());
  }

  #[test]
  fn case_insensitive() {
    let s = SearcherBuilder::new()
      .ascii_case_insensitive(true)
      .build(["</script"])
      .unwrap();
    assert_eq!(s.find(b"x</SCRIPT>").map(|m| m.start()), Some(1));
    assert_eq!(s.find(b"x</scrip"), None);
  }

  #[test]
  fn end_tag_needs_terminator() {
    assert_eq!(find_end_tag(b"a</scriptx></SCRIPT >", b"script"), Some(11));
    assert_eq!(find_end_tag(b"</script/>", b"script"), Some(0));
    assert_eq!(find_end_tag(b"</script", b"script"), None);
    assert_eq!(find_end_tag(b"x</style", b"script"), None);
  }

  #[test]
  fn replace_all() {
    let s = SearcherBuilder::new().build(["&", "<"]).unwrap();
    assert_eq!(
      s.replace_all_bytes(b"a<b&&c", &[&b"&amp;"[..], &b"&lt;"[..]]),
      b"a&lt;b&amp;&amp;c"
    );
  }
}
