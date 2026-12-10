//! CSS minifier. Standard library only.
//!
//! The input is tokenized per CSS Syntax Level 3, section 4, then written back
//! with only the whitespace that carries meaning. Every result is tokenized
//! again and compared with the token stream the minifier meant to produce; any
//! difference (or anything else that cannot be proven safe) yields `None`.
#![forbid(unsafe_code)]

/// Minify a stylesheet (the contents of a `<style>` element).
///
/// Returns `None` when the input cannot be minified safely; callers then
/// keep the original text.
pub fn minify_stylesheet(src: &str) -> Option<String> {
  let mut m = Min::new(src)?;
  m.rules(true)?;
  m.finish(src)
}

/// Minify a declaration list (the value of a `style="..."` attribute).
///
/// Returns `None` when the input cannot be minified safely.
pub fn minify_declarations(src: &str) -> Option<String> {
  let mut m = Min::new(src)?;
  m.decls(true)?;
  if m.it[m.i].k != K::Eof {
    return None; // stray `}`
  }
  m.finish(src)
}

// ---------------------------------------------------------------- tokenizer

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
  Ws,
  Comment,
  Ident,
  Function,
  AtKeyword,
  Hash,
  Str,
  BadStr,
  Url,
  BadUrl,
  Delim(u8),
  Number,
  Percentage,
  Dimension,
  Cdo,
  Cdc,
  Colon,
  Semi,
  Comma,
  LBracket,
  RBracket,
  LParen,
  RParen,
  LBrace,
  RBrace,
  Eof,
}

#[derive(Clone, Copy)]
struct Tok {
  k: K,
  e: usize,
}

fn at(b: &[u8], i: usize) -> Option<u8> {
  b.get(i).copied()
}
fn is_nl(c: Option<u8>) -> bool {
  matches!(c, Some(b'\n' | b'\r' | 0x0c))
}
fn is_ws(c: Option<u8>) -> bool {
  matches!(c, Some(b'\n' | b'\r' | 0x0c | b'\t' | b' '))
}
fn is_digit(c: Option<u8>) -> bool {
  matches!(c, Some(b'0'..=b'9'))
}
fn is_hex(c: Option<u8>) -> bool {
  matches!(c, Some(x) if x.is_ascii_hexdigit())
}
// NUL is replaced by U+FFFD during preprocessing, so it counts as non-ASCII.
fn name_start(c: Option<u8>) -> bool {
  matches!(c, Some(x) if x.is_ascii_alphabetic() || x == b'_' || x >= 0x80 || x == 0)
}
fn name_char(c: Option<u8>) -> bool {
  name_start(c) || matches!(c, Some(b'0'..=b'9' | b'-'))
}
fn valid_escape(c1: Option<u8>, c2: Option<u8>) -> bool {
  c1 == Some(b'\\') && !is_nl(c2)
}
fn starts_ident(b: &[u8], i: usize) -> bool {
  match at(b, i) {
    Some(b'-') => {
      name_start(at(b, i + 1))
        || at(b, i + 1) == Some(b'-')
        || valid_escape(at(b, i + 1), at(b, i + 2))
    }
    Some(b'\\') => valid_escape(at(b, i), at(b, i + 1)),
    c => name_start(c),
  }
}
fn starts_number(b: &[u8], i: usize) -> bool {
  match at(b, i) {
    Some(b'+' | b'-') => {
      is_digit(at(b, i + 1)) || (at(b, i + 1) == Some(b'.') && is_digit(at(b, i + 2)))
    }
    Some(b'.') => is_digit(at(b, i + 1)),
    c => is_digit(c),
  }
}
/// Skip one whitespace code point (CRLF counts as one).
fn skip_ws1(b: &[u8], i: usize) -> usize {
  if at(b, i) == Some(b'\r') && at(b, i + 1) == Some(b'\n') {
    i + 2
  } else if is_ws(at(b, i)) {
    i + 1
  } else {
    i
  }
}
/// `i` points just past a backslash that starts a valid escape.
fn escape_end(b: &[u8], mut i: usize) -> usize {
  if is_hex(at(b, i)) {
    let s = i;
    while i - s < 6 && is_hex(at(b, i)) {
      i += 1;
    }
    skip_ws1(b, i)
  } else {
    (i + 1).min(b.len())
  }
}
fn name_end(b: &[u8], mut i: usize) -> usize {
  loop {
    if name_char(at(b, i)) {
      i += 1;
    } else if valid_escape(at(b, i), at(b, i + 1)) {
      i = escape_end(b, i + 1);
    } else {
      return i;
    }
  }
}

fn next_tok(b: &[u8], p: usize) -> Tok {
  let c = b[p];
  let one = |k| Tok { k, e: p + 1 };
  match c {
    b'/' if at(b, p + 1) == Some(b'*') => {
      let e = b[p + 2..]
        .windows(2)
        .position(|w| w == b"*/")
        .map_or(b.len(), |x| p + 4 + x);
      Tok { k: K::Comment, e }
    }
    b'\n' | b'\r' | 0x0c | b'\t' | b' ' => {
      let mut i = p;
      while is_ws(at(b, i)) {
        i += 1;
      }
      Tok { k: K::Ws, e: i }
    }
    b'"' | b'\'' => string(b, p),
    b'#' if name_char(at(b, p + 1)) || valid_escape(at(b, p + 1), at(b, p + 2)) => Tok {
      k: K::Hash,
      e: name_end(b, p + 1),
    },
    b'(' => one(K::LParen),
    b')' => one(K::RParen),
    b'[' => one(K::LBracket),
    b']' => one(K::RBracket),
    b'{' => one(K::LBrace),
    b'}' => one(K::RBrace),
    b',' => one(K::Comma),
    b':' => one(K::Colon),
    b';' => one(K::Semi),
    b'+' | b'-' | b'.' if starts_number(b, p) => numeric(b, p),
    b'-' if b[p + 1..].starts_with(b"->") => Tok {
      k: K::Cdc,
      e: p + 3,
    },
    b'-' if starts_ident(b, p) => ident_like(b, p),
    b'<' if b[p + 1..].starts_with(b"!--") => Tok {
      k: K::Cdo,
      e: p + 4,
    },
    b'@' if starts_ident(b, p + 1) => Tok {
      k: K::AtKeyword,
      e: name_end(b, p + 1),
    },
    b'\\' if valid_escape(Some(c), at(b, p + 1)) => ident_like(b, p),
    b'0'..=b'9' => numeric(b, p),
    _ if name_start(Some(c)) => ident_like(b, p),
    _ => one(K::Delim(c)),
  }
}

fn string(b: &[u8], p: usize) -> Tok {
  let q = b[p];
  let mut i = p + 1;
  loop {
    match at(b, i) {
      // Unterminated at EOF is legal CSS, but nothing may follow it safely.
      None => return Tok { k: K::BadStr, e: i },
      Some(x) if x == q => {
        return Tok {
          k: K::Str,
          e: i + 1,
        }
      }
      Some(b'\n' | b'\r' | 0x0c) => return Tok { k: K::BadStr, e: i },
      Some(b'\\') => match at(b, i + 1) {
        None => i += 1,
        Some(b'\r') if at(b, i + 2) == Some(b'\n') => i += 3,
        Some(b'\n' | b'\r' | 0x0c) => i += 2,
        Some(_) => i = escape_end(b, i + 1),
      },
      Some(_) => i += 1,
    }
  }
}

fn numeric(b: &[u8], p: usize) -> Tok {
  let mut i = p;
  if matches!(at(b, i), Some(b'+' | b'-')) {
    i += 1;
  }
  while is_digit(at(b, i)) {
    i += 1;
  }
  if at(b, i) == Some(b'.') && is_digit(at(b, i + 1)) {
    i += 2;
    while is_digit(at(b, i)) {
      i += 1;
    }
  }
  if matches!(at(b, i), Some(b'e' | b'E')) {
    let j = if is_digit(at(b, i + 1)) {
      i + 1
    } else if matches!(at(b, i + 1), Some(b'+' | b'-')) && is_digit(at(b, i + 2)) {
      i + 2
    } else {
      i
    };
    if j > i {
      i = j;
      while is_digit(at(b, i)) {
        i += 1;
      }
    }
  }
  if starts_ident(b, i) {
    Tok {
      k: K::Dimension,
      e: name_end(b, i),
    }
  } else if at(b, i) == Some(b'%') {
    Tok {
      k: K::Percentage,
      e: i + 1,
    }
  } else {
    Tok { k: K::Number, e: i }
  }
}

fn ident_like(b: &[u8], p: usize) -> Tok {
  let e = name_end(b, p);
  if at(b, e) != Some(b'(') {
    return Tok { k: K::Ident, e };
  }
  if name_lower(&b[p..e]) == b"url" {
    let mut j = e + 1;
    while is_ws(at(b, j)) && is_ws(at(b, j + 1)) {
      j += 1;
    }
    let quote = |c| matches!(c, Some(b'"' | b'\''));
    if !(quote(at(b, j)) || (is_ws(at(b, j)) && quote(at(b, j + 1)))) {
      return url(b, j);
    }
  }
  Tok {
    k: K::Function,
    e: e + 1,
  }
}

fn url(b: &[u8], mut i: usize) -> Tok {
  while is_ws(at(b, i)) {
    i += 1;
  }
  loop {
    match at(b, i) {
      Some(b')') => {
        return Tok {
          k: K::Url,
          e: i + 1,
        }
      }
      None => return Tok { k: K::BadUrl, e: i },
      c if is_ws(c) => {
        while is_ws(at(b, i)) {
          i += 1;
        }
        return match at(b, i) {
          Some(b')') => Tok {
            k: K::Url,
            e: i + 1,
          },
          None => Tok { k: K::BadUrl, e: i },
          _ => bad_url(b, i),
        };
      }
      Some(b'"' | b'\'' | b'(' | 0x01..=0x08 | 0x0b | 0x0e..=0x1f | 0x7f) => return bad_url(b, i),
      Some(b'\\') if valid_escape(Some(b'\\'), at(b, i + 1)) => i = escape_end(b, i + 1),
      Some(b'\\') => return bad_url(b, i),
      Some(_) => i += 1,
    }
  }
}

fn bad_url(b: &[u8], mut i: usize) -> Tok {
  loop {
    match at(b, i) {
      Some(b')') => {
        return Tok {
          k: K::BadUrl,
          e: i + 1,
        }
      }
      None => return Tok { k: K::BadUrl, e: i },
      c if valid_escape(c, at(b, i + 1)) => i = escape_end(b, i + 1),
      _ => i += 1,
    }
  }
}

/// The value of an ident sequence with escapes decoded, ASCII-lowercased.
/// Decoded non-ASCII code points become 0xFF: only ASCII keywords are compared.
fn name_lower(raw: &[u8]) -> Vec<u8> {
  let mut v = Vec::with_capacity(raw.len());
  let mut i = 0;
  while i < raw.len() {
    if raw[i] == b'\\' && i + 1 < raw.len() {
      let j = i + 1;
      if raw[j].is_ascii_hexdigit() {
        let mut k = j;
        while k < raw.len() && k - j < 6 && raw[k].is_ascii_hexdigit() {
          k += 1;
        }
        let cp = raw[j..k].iter().fold(0u32, |a, &d| {
          a * 16 + char::from(d).to_digit(16).unwrap_or(0)
        });
        v.push(match u8::try_from(cp) {
          Ok(x) if x != 0 && x < 0x80 => x.to_ascii_lowercase(),
          _ => 0xff,
        });
        i = skip_ws1(raw, k);
      } else {
        v.push(raw[j].to_ascii_lowercase());
        i = j + 1;
      }
    } else {
      v.push(raw[i].to_ascii_lowercase());
      i += 1;
    }
  }
  v
}

/// A significant token plus what sat between it and the previous one.
#[derive(Clone, Copy)]
struct It {
  k: K,
  s: usize,
  e: usize,
  ws: bool,
  cm: bool,
  /// `kept[k0..k1]` are the `/*! */` comments right before this token.
  k0: usize,
  k1: usize,
}

type Kept = Vec<(usize, usize)>;

fn lex(src: &[u8]) -> Option<(Vec<It>, Kept)> {
  let mut its = Vec::new();
  let mut kept = Vec::new();
  let (mut ws, mut cm, mut k0) = (false, false, 0);
  let mut p = 0;
  while p < src.len() {
    let t = next_tok(src, p);
    match t.k {
      K::Ws => ws = true,
      K::Comment => {
        cm = true;
        if src[p..t.e].starts_with(b"/*!") {
          kept.push((p, t.e));
        }
      }
      K::BadStr | K::BadUrl | K::Delim(b'\\') => return None,
      k => {
        its.push(It {
          k,
          s: p,
          e: t.e,
          ws,
          cm,
          k0,
          k1: kept.len(),
        });
        (ws, cm, k0) = (false, false, kept.len());
      }
    }
    p = t.e;
  }
  // A token ending in an odd run of backslashes escapes EOF: anything
  // written after it would change it.
  if its.last().is_some_and(|t: &It| t.e == src.len())
    && src.iter().rev().take_while(|&&c| c == b'\\').count() % 2 == 1
  {
    return None;
  }
  its.push(It {
    k: K::Eof,
    s: p,
    e: p,
    ws,
    cm,
    k0,
    k1: kept.len(),
  });
  Some((its, kept))
}

/// True if writing `b` right after `out` would change its last token (which
/// starts at `ps`, kind `ka`), or would form `<!--`, `-->` or `</style` across
/// the junction (`follow` is the source text after `b`, for patterns longer
/// than `b`). Tokenizing only looks forward, so once that token ends where it
/// should, `b` starts exactly as it did before.
fn joins(out: &[u8], ps: usize, ka: K, b: &[u8], follow: &[u8], buf: &mut Vec<u8>) -> bool {
  let a = &out[ps..];
  buf.clear();
  buf.extend_from_slice(a);
  buf.extend_from_slice(b);
  let t = next_tok(buf, 0);
  if t.k != ka || t.e != a.len() {
    return true;
  }
  let lo = out.len().saturating_sub(6);
  buf.clear();
  buf.extend_from_slice(&out[lo..]);
  buf.extend(b.iter().chain(follow).take(6));
  let (w, cut) = (&buf[..], out.len() - lo);
  [&b"<!--"[..], b"-->", b"</style"].iter().any(|pat| {
    (0..cut).any(|s| {
      s + pat.len() > cut
        && s + pat.len() <= w.len()
        && w[s..s + pat.len()].eq_ignore_ascii_case(pat)
    })
  })
}

// ------------------------------------------------------------------ writer

const MAX_DEPTH: usize = 256;

/// At-rules whose block holds declarations (and maybe more at-rules).
const DECL_AT_RULES: &[&[u8]] = &[
  b"font-face",
  b"page",
  b"counter-style",
  b"property",
  b"font-palette-values",
  b"viewport",
  b"position-try",
  b"view-transition",
  b"color-profile",
  b"font-feature-values",
  b"swash",
  b"annotation",
  b"ornaments",
  b"stylistic",
  b"styleset",
  b"character-variant",
  b"historical-forms",
  b"top-left-corner",
  b"top-left",
  b"top-center",
  b"top-right",
  b"top-right-corner",
  b"bottom-left-corner",
  b"bottom-left",
  b"bottom-center",
  b"bottom-right",
  b"bottom-right-corner",
  b"left-top",
  b"left-middle",
  b"left-bottom",
  b"right-top",
  b"right-middle",
  b"right-bottom",
];

/// What kind of bracket we are inside, as far as whitespace rules care.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fc {
  Paren,
  Bracket,
  Brace,
  Math,
  SelList,
  Element,
  Other,
}

#[derive(Clone, Copy)]
enum Mode {
  /// Qualified rule prelude.
  Sel,
  /// At-rule prelude; `colon` drops spaces around `:` in `( )` (media features, supports).
  Pre { colon: bool },
  /// Declaration value of a regular property.
  Val { tweak: bool },
  /// Only collapse whitespace; `bang` still tightens a final `!important`.
  Raw { bang: bool },
}

enum Body {
  Rules,
  Decls(bool),
  Raw,
}

fn fn_class(name: &[u8]) -> Fc {
  match name_lower(name).as_slice() {
    b"calc" | b"-webkit-calc" | b"-moz-calc" | b"min" | b"max" | b"clamp" | b"round" | b"mod"
    | b"rem" | b"sin" | b"cos" | b"tan" | b"asin" | b"acos" | b"atan" | b"atan2" | b"pow"
    | b"sqrt" | b"hypot" | b"log" | b"exp" | b"abs" | b"sign" => Fc::Math,
    b"is" | b"where" | b"not" | b"has" | b"matches" | b"-webkit-any" | b"-moz-any" | b"host"
    | b"host-context" | b"slotted" => Fc::SelList,
    // element(#id) takes an ID, not a color.
    b"element" | b"-moz-element" => Fc::Element,
    _ => Fc::Other,
  }
}

fn is_combinator(k: K) -> bool {
  matches!(k, K::Delim(b'>' | b'+' | b'~'))
}

fn unprefix(n: &[u8]) -> &[u8] {
  if n.first() == Some(&b'-') {
    if let Some(p) = n[1..].iter().position(|&c| c == b'-') {
      return &n[p + 2..];
    }
  }
  n
}

struct Min<'a> {
  src: &'a [u8],
  it: Vec<It>,
  kept: Kept,
  i: usize,
  out: Vec<u8>,
  /// Every piece written, as the tokenizer must see it again.
  pieces: Vec<(K, usize, usize)>,
  /// Last piece, if it is a token: its kind and start in `out`.
  prev: Option<(K, usize)>,
  /// Kind of the last token written.
  last: Option<K>,
  /// Whitespace / some token was removed since the last token written.
  gap_ws: bool,
  gap_any: bool,
  depth: usize,
  buf: Vec<u8>,
}

impl<'a> Min<'a> {
  fn new(src: &'a str) -> Option<Self> {
    let (it, kept) = lex(src.as_bytes())?;
    Some(Min {
      src: src.as_bytes(),
      it,
      kept,
      i: 0,
      out: Vec::with_capacity(src.len()),
      pieces: Vec::new(),
      prev: None,
      last: None,
      gap_ws: false,
      gap_any: false,
      depth: 0,
      buf: Vec::new(),
    })
  }

  fn finish(mut self, src: &str) -> Option<String> {
    self.kept_before(self.it.len() - 1);
    // Re-tokenize the output: it must be exactly the pieces we meant to write.
    let mut p = 0;
    for &(k, s, e) in &self.pieces {
      if p != s || p >= self.out.len() {
        return None;
      }
      let t = next_tok(&self.out, p);
      if t.k != k || t.e != e {
        return None;
      }
      p = e;
    }
    if p != self.out.len()
      || self
        .out
        .windows(7)
        .any(|w| w.eq_ignore_ascii_case(b"</style"))
    {
      return None;
    }
    let out = String::from_utf8(self.out).ok()?;
    for pat in ["<!--", "-->"] {
      if out.matches(pat).count() > src.matches(pat).count() {
        return None;
      }
    }
    Some(out)
  }

  fn text(&self, i: usize) -> &'a [u8] {
    let src = self.src;
    &src[self.it[i].s..self.it[i].e]
  }

  fn piece(&mut self, k: K, text: &[u8]) {
    let s = self.out.len();
    self.out.extend_from_slice(text);
    self.pieces.push((k, s, self.out.len()));
    self.prev = None;
  }

  fn kept_before(&mut self, i: usize) {
    let src = self.src;
    for n in self.it[i].k0..self.it[i].k1 {
      let (s, e) = self.kept[n];
      self.piece(K::Comment, &src[s..e]);
    }
  }

  /// Write token `i`. `keep`: whitespace before it is meaningful if there was any.
  fn put(&mut self, i: usize, keep: bool, alt: Option<&[u8]>) {
    let t = self.it[i];
    let text = alt.unwrap_or(self.text(i));
    let ws = t.ws || self.gap_ws;
    let removed = ws || t.cm || self.gap_any;
    (self.gap_ws, self.gap_any) = (false, false);
    self.kept_before(i);
    if keep && ws {
      self.piece(K::Ws, b" ");
    } else if let (true, Some((pk, ps))) = (removed, self.prev) {
      let follow = &self.src[t.e..self.src.len().min(t.e + 6)];
      if joins(&self.out, ps, pk, text, follow, &mut self.buf) {
        // Keep the tokens apart the way the source did.
        if ws {
          self.piece(K::Ws, b" ");
        } else {
          self.piece(K::Comment, b"/**/");
        }
      }
    }
    let s = self.out.len();
    self.out.extend_from_slice(text);
    self.pieces.push((t.k, s, self.out.len()));
    self.prev = Some((t.k, s));
    self.last = Some(t.k);
  }

  fn drop_tok(&mut self, i: usize) {
    self.kept_before(i);
    self.gap_ws |= self.it[i].ws;
    self.gap_any = true;
  }

  fn important(&self, i: usize) -> bool {
    self.it[i].k == K::Delim(b'!')
      && self.it[i + 1].k == K::Ident
      && name_lower(self.text(i + 1)) == b"important"
      && matches!(self.it[i + 2].k, K::Semi | K::RBrace | K::Eof)
  }

  /// Whether whitespace between tokens `ci - 1` and `ci` must stay.
  fn keep_ws(&self, m: Mode, st: &[Fc], ci: usize) -> bool {
    let (p, c) = (self.it[ci - 1].k, self.it[ci].k);
    let top = st.last().copied();
    let bang = matches!(m, Mode::Val { .. } | Mode::Raw { bang: true });
    if bang
      && st.is_empty()
      && (self.important(ci) || (p == K::Delim(b'!') && self.important(ci - 1)))
    {
      return false;
    }
    let edge = matches!(p, K::Comma | K::LParen | K::Function | K::LBracket)
      || matches!(c, K::Comma | K::RParen | K::RBracket);
    match m {
      Mode::Raw { .. } => true,
      Mode::Sel => {
        let attr_eq = top == Some(Fc::Bracket)
          && (p == K::Delim(b'=') || (c == K::Delim(b'=') && !matches!(p, K::Delim(_))));
        let comb =
          matches!(top, None | Some(Fc::SelList)) && (is_combinator(p) || is_combinator(c));
        !(edge || attr_eq || comb)
      }
      Mode::Pre { colon } => {
        !(edge || (colon && top == Some(Fc::Paren) && (p == K::Colon || c == K::Colon)))
      }
      Mode::Val { .. } => {
        let slash = p == K::Delim(b'/') || c == K::Delim(b'/');
        let star = top == Some(Fc::Math) && (p == K::Delim(b'*') || c == K::Delim(b'*'));
        !(edge || slash || star)
      }
    }
  }

  fn tweak(&self, i: usize) -> Option<Vec<u8>> {
    let t = self.text(i);
    match self.it[i].k {
      K::Number | K::Percentage | K::Dimension => {
        let j = usize::from(matches!(t[0], b'+' | b'-'));
        (t.len() > j + 2 && t[j] == b'0' && t[j + 1] == b'.' && t[j + 2].is_ascii_digit())
          .then(|| [&t[..j], &t[j + 1..]].concat())
      }
      K::Hash
        if t.len() == 7
          && t[1..].iter().all(u8::is_ascii_hexdigit)
          && t[1] == t[2]
          && t[3] == t[4]
          && t[5] == t[6] =>
      {
        Some(vec![b'#', t[1], t[3], t[5]])
      }
      _ => None,
    }
  }

  /// Write a run of component values until a stop token at bracket depth 0
  /// (`}` and EOF always stop). The stop token is left for the caller.
  fn seq(&mut self, m: Mode, stop_brace: bool, stop_semi: bool, first_keep: bool) -> Option<()> {
    let mut st: Vec<Fc> = Vec::new();
    let mut elem = 0usize;
    let mut first = true;
    loop {
      let c = self.it[self.i];
      if st.is_empty()
        && (matches!(c.k, K::Eof | K::RBrace)
          || (stop_brace && c.k == K::LBrace)
          || (stop_semi && c.k == K::Semi))
      {
        return Some(());
      }
      let keep = if first {
        first_keep
      } else {
        self.keep_ws(m, &st, self.i)
      };
      first = false;
      match c.k {
        K::Eof => return None, // unclosed bracket
        K::RParen | K::RBracket | K::RBrace => {
          let want = match st.pop()? {
            Fc::Bracket => K::RBracket,
            Fc::Brace => K::RBrace,
            Fc::Element => {
              elem -= 1;
              K::RParen
            }
            _ => K::RParen,
          };
          if want != c.k {
            return None;
          }
        }
        _ => {}
      }
      let alt = match m {
        Mode::Val { tweak: true } if elem == 0 => self.tweak(self.i),
        _ => None,
      };
      self.put(self.i, keep, alt.as_deref());
      match c.k {
        K::LParen => st.push(if st.last() == Some(&Fc::Math) {
          Fc::Math
        } else {
          Fc::Paren
        }),
        K::LBracket => st.push(Fc::Bracket),
        K::LBrace => st.push(Fc::Brace),
        K::Function => {
          let f = fn_class(&self.text(self.i)[..c.e - c.s - 1]);
          elem += usize::from(f == Fc::Element);
          st.push(f);
        }
        _ => {}
      }
      self.i += 1;
    }
  }

  /// Write `{`, the block contents, and the matching `}`.
  fn block(&mut self, body: Body) -> Option<()> {
    self.put(self.i, false, None);
    self.i += 1;
    self.depth += 1;
    if self.depth > MAX_DEPTH {
      return None;
    }
    match body {
      Body::Rules => self.rules(false)?,
      Body::Decls(in_style) => self.decls(in_style)?,
      Body::Raw => self.seq(Mode::Raw { bang: false }, false, false, false)?,
    }
    self.depth -= 1;
    if self.it[self.i].k != K::RBrace {
      return None;
    }
    self.put(self.i, false, None);
    self.i += 1;
    Some(())
  }

  /// A list of rules: the stylesheet, or a top-level group rule's block.
  /// `;` here belongs to the next rule's prelude, so it is never dropped.
  fn rules(&mut self, top: bool) -> Option<()> {
    loop {
      match self.it[self.i].k {
        K::Eof => return top.then_some(()),
        K::RBrace => return (!top).then_some(()),
        K::Cdo | K::Cdc if top => {
          self.drop_tok(self.i);
          self.i += 1;
        }
        K::AtKeyword => {
          self.at_rule(false)?;
          if self.it[self.i].k == K::Semi {
            self.put(self.i, false, None);
            self.i += 1;
          }
        }
        _ => {
          // A prelude cut off by EOF is dropped by browsers; keep it as is.
          self.seq(Mode::Sel, true, false, false)?;
          if self.it[self.i].k == K::LBrace {
            self.block(Body::Decls(true))?;
          }
        }
      }
    }
  }

  /// Declarations mixed with nested rules (CSS Syntax "block contents").
  fn decls(&mut self, in_style: bool) -> Option<()> {
    loop {
      match self.it[self.i].k {
        K::Eof | K::RBrace => return Some(()),
        K::Semi => {
          let mut j = self.i;
          while self.it[j].k == K::Semi {
            j += 1;
          }
          // A `;` after a nested rule ends error recovery in browsers
          // without nesting, so only drop it when it is surely empty.
          let keep_one = !matches!(self.it[j].k, K::RBrace | K::Eof)
            && !matches!(self.last, None | Some(K::Semi | K::LBrace));
          for x in self.i..j {
            if keep_one && x == self.i {
              self.put(x, false, None);
            } else {
              self.drop_tok(x);
            }
          }
          self.i = j;
        }
        K::AtKeyword => self.at_rule(in_style)?,
        _ => self.item()?,
      }
    }
  }

  fn item(&mut self) -> Option<()> {
    let i = self.i;
    if self.it[i].k == K::Ident && self.it[i + 1].k == K::Colon {
      if let Some(raw) = self.scan_decl(i) {
        return self.decl(raw, true, false);
      }
    }
    if self.scan_rule(i) {
      self.seq(Mode::Sel, true, true, false)?;
      return self.block(Body::Decls(true));
    }
    // Not valid CSS. Old IE reads `*zoom:1` as a declaration, so write it as one.
    if matches!(self.it[i].k, K::Delim(_))
      && self.it[i + 1].k == K::Ident
      && self.it[i + 2].k == K::Colon
    {
      self.put(i, false, None);
      self.i += 1;
      let raw = self.scan_decl(i + 1).unwrap_or(true);
      return self.decl(raw, false, true);
    }
    self.seq(Mode::Raw { bang: false }, false, true, false)
  }

  /// For `ident :` at `i`, check the value the way CSS Syntax does: a `{}`
  /// block mixed with anything else means this is a rule, not a declaration.
  /// Returns whether the value must be written with whitespace collapsing only.
  fn scan_decl(&self, i: usize) -> Option<bool> {
    if name_lower(self.text(i)).starts_with(b"--") {
      return Some(true);
    }
    let (mut d, mut block, mut other, mut raw) = (0usize, false, false, false);
    let mut j = i + 2;
    loop {
      let k = self.it[j].k;
      if k == K::Eof || (d == 0 && matches!(k, K::Semi | K::RBrace)) {
        return Some(raw || block);
      }
      if d == 0 {
        if k == K::LBrace {
          if other {
            return None;
          }
          block = true;
        } else {
          if block {
            return None;
          }
          other = true;
        }
        // `progid:...` filters are IE syntax, not CSS.
        raw |= k == K::Colon;
      }
      if k == K::Function {
        let n = self.text(j);
        raw |= name_lower(&n[..n.len() - 1]) == b"expression";
      }
      match k {
        K::LParen | K::LBracket | K::LBrace | K::Function => d += 1,
        K::RParen | K::RBracket | K::RBrace => d = d.saturating_sub(1),
        _ => {}
      }
      j += 1;
    }
  }

  /// Does the item at `j` reach a `{` before `;` or `}`?
  fn scan_rule(&self, mut j: usize) -> bool {
    let mut d = 0usize;
    loop {
      match self.it[j].k {
        K::Eof => return false,
        K::LBrace if d == 0 => return true,
        K::Semi | K::RBrace if d == 0 => return false,
        K::LParen | K::LBracket | K::LBrace | K::Function => d += 1,
        K::RParen | K::RBracket | K::RBrace => d = d.saturating_sub(1),
        _ => {}
      }
      j += 1;
    }
  }

  fn decl(&mut self, raw: bool, tweak: bool, name_keep: bool) -> Option<()> {
    let name = name_lower(self.text(self.i));
    self.put(self.i, name_keep, None);
    self.put(self.i + 1, false, None);
    self.i += 2;
    let custom = name.starts_with(b"--");
    let t = self.it[self.i];
    if custom && t.ws && (matches!(t.k, K::Semi | K::RBrace | K::Eof) || self.important(self.i)) {
      // `--x: ;` is valid in every browser, `--x:;` only in recent ones.
      self.piece(K::Ws, b" ");
    }
    // `@property` initial-value is raw tokens when its syntax is `*`.
    let m = if custom || raw || name == b"initial-value" {
      Mode::Raw { bang: true }
    } else {
      Mode::Val {
        tweak: tweak && name != b"unicode-range",
      }
    };
    self.seq(m, false, true, false)
  }

  fn at_rule(&mut self, in_style: bool) -> Option<()> {
    let name = name_lower(&self.text(self.i)[1..]);
    let base = unprefix(&name);
    self.put(self.i, false, None);
    self.i += 1;
    let colon = matches!(
      base,
      b"media" | b"supports" | b"container" | b"import" | b"custom-media"
    );
    self.seq(Mode::Pre { colon }, true, true, true)?;
    if self.it[self.i].k != K::LBrace {
      return Some(());
    }
    let body = match base {
      // Group rules: rule lists at the top, declarations allowed when nested.
      b"media" | b"supports" | b"layer" | b"container" | b"document" | b"scope"
      | b"starting-style" => {
        if in_style {
          Body::Decls(true)
        } else {
          Body::Rules
        }
      }
      b"keyframes" => Body::Rules,
      _ if DECL_AT_RULES.contains(&base) => Body::Decls(false),
      _ => Body::Raw,
    };
    self.block(body)
  }
}
