#![forbid(unsafe_code)]
//! JavaScript minifier. Standard library only.
//!
//! Removes comments and whitespace, nothing else. One linear pass tokenizes
//! the source while tracking just enough syntax (bracket kinds, statement
//! starts, declaration lists) to tell a regex from a division and to know
//! which line breaks automatic semicolon insertion depends on. Whatever it
//! cannot decide makes `minify` return `None`.

/// Minify a script. `module` is true for `<script type="module">`, where
/// HTML-like comments (`<!--`, `-->`) are not comments.
///
/// Returns `None` when the input cannot be minified safely; callers then
/// keep the original text.
pub fn minify(src: &str, module: bool) -> Option<String> {
  let mut m = Min {
    src,
    b: src.as_bytes(),
    module,
    i: 0,
    out: String::with_capacity(src.len()),
    levels: vec![Level::new(Frame::Program)],
    prev: None,
    pprev: None,
    pending_fn: None,
    after_class: false,
    kept_after: None,
  };
  m.run()?;
  // Would close the surrounding <script> element when inlined in HTML.
  if m
    .out
    .as_bytes()
    .windows(8)
    .any(|w| w.eq_ignore_ascii_case(b"</script"))
  {
    return None;
  }
  Some(m.out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
  Ident,
  Kw,
  Punct,
  Num,
  Str,
  Regex,
  Tpl,
  Priv,
}

/// What a `/` right after a token means.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slash {
  Div,
  Regex,
  Ambig,
}

/// Whether a line break after a token can matter for ASI.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Nl {
  /// No: the token cannot end a statement.
  Free,
  /// The token can end an expression: keep the break unless the next token continues it.
  Expr,
  /// The token ends a statement or starts a restricted production: keep unless a closer follows.
  Stmt,
}

/// What a `{` opened. The bool is "is an expression" for functions and classes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Brace {
  Block,
  Method,
  Fn(bool),
  Class(bool),
  Object,
  Arrow,
  /// `import {..}`, `export {..}`, `with {..}` import attributes.
  Module,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Frame {
  Program,
  /// `(` after `if`, `while`, `for`, `with`, `switch`, `catch`.
  Control,
  /// Function parameters; the bool is "is an expression".
  Params(bool),
  Paren,
  Bracket,
  Brace(Brace),
  /// Template substitution `${ .. }`.
  Tpl,
}

struct Level {
  frame: Frame,
  /// Open `?` waiting for their `:`.
  ternary: u32,
  /// A `class` keyword whose body has not opened yet (bool: is an expression).
  class: Option<bool>,
  /// Inside a `var`/`let`/`const` list: an identifier after `,` is a binding.
  decl: bool,
}

impl Level {
  fn new(frame: Frame) -> Self {
    Level {
      frame,
      ternary: 0,
      class: None,
      decl: false,
    }
  }
}

#[derive(Clone, Copy)]
struct Tok {
  kind: Kind,
  start: usize,
  end: usize,
  slash: Slash,
  nl: Nl,
  /// A statement could start at this token.
  stmt_start: bool,
  /// For a closing bracket: the frame it closed.
  closed: Option<Frame>,
  /// A `:` ending a label, `case` or `default`.
  label_colon: bool,
  /// Emitted first on its output line.
  line_start: bool,
}

struct Min<'a> {
  src: &'a str,
  b: &'a [u8],
  module: bool,
  i: usize,
  out: String,
  levels: Vec<Level>,
  prev: Option<Tok>,
  pprev: Option<Tok>,
  /// Set by `function` until its `(`; the bool is "is an expression".
  pending_fn: Option<bool>,
  after_class: bool,
  /// A kept comment was emitted since the last token; true once a line break followed it.
  kept_after: Option<bool>,
}

impl Min<'_> {
  fn run(&mut self) -> Option<()> {
    if self.src.starts_with("#!") {
      self.i = line_end(self.b, 0);
      self.out.push_str(&self.src[..self.i]);
      self.kept_after = Some(false);
    }
    loop {
      let nl = self.trivia()?;
      if self.i == self.b.len() {
        break;
      }
      let mut t = self.scan(nl)?;
      let sep = self.sep(&t, nl);
      self.classify(&mut t, nl)?;
      self.out.push_str(sep);
      t.line_start = self.out.is_empty() || self.out.ends_with('\n');
      self.out.push_str(&self.src[t.start..t.end]);
      self.pprev = self.prev.replace(t);
    }
    (self.levels.len() == 1).then_some(())
  }

  fn top(&self) -> &Level {
    self.levels.last().expect("program level is never popped")
  }

  fn top_mut(&mut self) -> &mut Level {
    self
      .levels
      .last_mut()
      .expect("program level is never popped")
  }

  /// Skips whitespace and comments, emitting the comments we keep.
  /// Returns whether a line terminator was crossed (or this is the start of input).
  fn trivia(&mut self) -> Option<bool> {
    let (b, src) = (self.b, self.src);
    let mut nl = self.prev.is_none();
    let mut fresh = false; // line break since the last emitted item
    while let Some(&c) = b.get(self.i) {
      let start = self.i;
      match c {
        b' ' | b'\t' | 0x0b | 0x0c => self.i += 1,
        b'\n' | b'\r' => {
          self.i += 1;
          self.line_break(&mut nl, &mut fresh);
        }
        b'/' if matches!(b.get(start + 1), Some(b'/' | b'*')) => {
          let line = b[start + 1] == b'/';
          self.i = if line {
            line_end(b, start)
          } else {
            start + 2 + src[start + 2..].find("*/")? + 2
          };
          let text = &src[start..self.i];
          let has_nl = !line && text.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
          if text.starts_with("/*!") || text.contains("@license") || text.contains("@preserve") {
            self.keep_comment(start, fresh);
            fresh = false;
            nl |= has_nl;
          } else if has_nl {
            self.line_break(&mut nl, &mut fresh);
          }
        }
        _ if c >= 0x80 => {
          let ch = src[start..].chars().next()?;
          if is_line_term(ch) {
            self.line_break(&mut nl, &mut fresh);
          } else if !is_space(ch) {
            break;
          }
          self.i += ch.len_utf8();
        }
        _ => break,
      }
    }
    Some(nl)
  }

  fn line_break(&mut self, nl: &mut bool, fresh: &mut bool) {
    *nl = true;
    *fresh = true;
    if let Some(k) = &mut self.kept_after {
      *k = true;
    }
  }

  /// Emits the comment ending at `self.i`, keeping a line break before it if the source had one.
  fn keep_comment(&mut self, start: usize, fresh: bool) {
    if fresh && !self.out.is_empty() {
      self.out.push('\n');
    } else if self.out.ends_with('/') {
      self.out.push(' ');
    }
    self.out.push_str(&self.src[start..self.i]);
    self.kept_after = Some(false);
  }

  fn scan(&mut self, nl: bool) -> Option<Tok> {
    let (b, s) = (self.b, self.i);
    let (kind, end) = match b[s] {
      b'"' | b'\'' => (Kind::Str, self.string(s)?),
      b'`' => (Kind::Tpl, self.template(s + 1)?),
      b'}' if self.top().frame == Frame::Tpl => (Kind::Tpl, self.template(s + 1)?),
      b'0'..=b'9' => (Kind::Num, self.number(s)?),
      b'.' if b.get(s + 1).is_some_and(u8::is_ascii_digit) => (Kind::Num, self.number(s)?),
      b'#' if b.get(s + 1).is_some_and(|&c| is_ident_start(c)) => {
        let e = self.ident(s + 1)?;
        (e > s + 1).then_some(())?;
        (Kind::Priv, e)
      }
      b'/' => match self.prev.map_or(Slash::Regex, |p| p.slash) {
        Slash::Regex => (Kind::Regex, self.regex(s)?),
        Slash::Div => (Kind::Punct, s + punct_len(&b[s..])),
        Slash::Ambig => return None,
      },
      c if is_ident_start(c) => (Kind::Ident, self.ident(s)?),
      _ => {
        let n = punct_len(&b[s..]);
        let html =
          (s..s + n).any(|p| b[p..].starts_with(b"<!--")) || nl && b[s..].starts_with(b"-->");
        if n == 0 || html && !self.module {
          return None;
        }
        (Kind::Punct, s + n)
      }
    };
    self.i = end;
    Some(Tok {
      kind,
      start: s,
      end,
      slash: Slash::Regex,
      nl: Nl::Free,
      stmt_start: false,
      closed: None,
      label_colon: false,
      line_start: false,
    })
  }

  fn string(&self, s: usize) -> Option<usize> {
    let (b, q) = (self.b, self.b[s]);
    let mut i = s + 1;
    loop {
      match *b.get(i)? {
        c if c == q => return Some(i + 1),
        b'\\' if b.get(i + 1) == Some(&b'\r') && b.get(i + 2) == Some(&b'\n') => i += 3,
        b'\\' => i += 2,
        b'\n' | b'\r' => return None,
        _ => i += 1,
      }
    }
  }

  /// Scans template characters after `` ` `` or `}`; ends after `` ` `` or `${`.
  fn template(&self, mut i: usize) -> Option<usize> {
    let b = self.b;
    loop {
      match *b.get(i)? {
        b'`' => return Some(i + 1),
        b'\\' => i += 2,
        b'$' if b.get(i + 1) == Some(&b'{') => return Some(i + 2),
        _ => i += 1,
      }
    }
  }

  fn regex(&self, s: usize) -> Option<usize> {
    let b = self.b;
    let (mut i, mut class) = (s + 1, false);
    loop {
      match *b.get(i)? {
        b'\n' | b'\r' => return None,
        b'\\' => {
          i += 1;
          if matches!(b.get(i)?, b'\n' | b'\r') {
            return None;
          }
        }
        b'[' => class = true,
        b']' => class = false,
        b'/' if !class => return self.ident(i + 1),
        _ => {}
      }
      if b[i] < 0x80 {
        i += 1;
      } else {
        let ch = self.src[i..].chars().next()?;
        if is_line_term(ch) {
          return None;
        }
        i += ch.len_utf8();
      }
    }
  }

  fn number(&self, s: usize) -> Option<usize> {
    let b = self.b;
    if b[s] == b'0' && matches!(b.get(s + 1), Some(b'x' | b'X' | b'o' | b'O' | b'b' | b'B')) {
      return self.ident(s);
    }
    let (mut i, mut dot, mut exp) = (s, false, false);
    loop {
      match b.get(i) {
        Some(b'0'..=b'9' | b'_') => i += 1,
        Some(b'.') if !dot && !exp => {
          dot = true;
          i += 1;
        }
        Some(b'e' | b'E') if !exp => {
          exp = true;
          i += 1;
          if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
          }
        }
        _ => break,
      }
    }
    // BigInt `n`, or junk that stays glued to the number verbatim.
    self.ident(i)
  }

  /// Scans identifier characters (including `\u` escapes) from `i`.
  fn ident(&self, mut i: usize) -> Option<usize> {
    let b = self.b;
    while let Some(&c) = b.get(i) {
      if c.is_ascii_alphanumeric() || c == b'$' || c == b'_' {
        i += 1;
      } else if c == b'\\' {
        if b.get(i + 1) != Some(&b'u') {
          return None;
        }
        i += 2;
        let hex = if b.get(i) == Some(&b'{') {
          let close = i + 1 + b[i + 1..].iter().position(|&c| c == b'}')?;
          let h = &b[i + 1..close];
          i = close + 1;
          h
        } else {
          let h = b.get(i..i + 4)?;
          i += 4;
          h
        };
        if hex.is_empty() || !hex.iter().all(u8::is_ascii_hexdigit) {
          return None;
        }
      } else if c >= 0x80 {
        let ch = self.src[i..].chars().next()?;
        if is_space(ch) || is_line_term(ch) {
          break;
        }
        i += ch.len_utf8();
      } else {
        break;
      }
    }
    Some(i)
  }

  /// Separator between the previous token and `b`: nothing, a space or a line break.
  fn sep(&mut self, b: &Tok, nl: bool) -> &'static str {
    if let Some(brk) = self.kept_after.take() {
      return if brk { "\n" } else { "" };
    }
    let Some(a) = self.prev else { return "" };
    let (at, bt) = (&self.src[a.start..a.end], &self.src[b.start..b.end]);
    if nl && self.breaks(&a, b, bt) {
      "\n"
    } else if self.needs_space(&a, at, b, bt) || html_join(self.out.as_bytes(), bt.as_bytes()) {
      " "
    } else {
      ""
    }
  }

  /// Must the source line break between `a` and `b` survive?
  fn breaks(&self, a: &Tok, b: &Tok, bt: &str) -> bool {
    let punct = |set: &[&str]| b.kind == Kind::Punct && set.contains(&bt);
    match a.nl {
      Nl::Free => false,
      Nl::Stmt => {
        !(punct(&[",", ")", "]", ";", "}", ":"]) || b.kind == Kind::Tpl && bt.starts_with('}'))
      }
      // Class fields end by ASI before anything a field name cannot be followed by.
      Nl::Expr if matches!(self.top().frame, Frame::Brace(Brace::Class(_))) => {
        !punct(&[";", "}", "=", "("])
      }
      Nl::Expr => !cont(b.kind, bt),
    }
  }

  fn needs_space(&self, a: &Tok, at: &str, b: &Tok, bt: &str) -> bool {
    let word = |k| matches!(k, Kind::Ident | Kind::Kw | Kind::Num | Kind::Priv);
    // Regex flags would swallow a following word.
    (word(a.kind) || a.kind == Kind::Regex) && word(b.kind)
            || a.kind == Kind::Num && bt.starts_with('.') && !at.contains('.')
            || at.ends_with('/') && (bt.starts_with('/') || bt.starts_with('*'))
            || a.kind == Kind::Punct && b.kind == Kind::Punct && merges(at, bt)
            // `-->` at a line start is a comment in classic scripts.
            || !self.module && a.line_start && at == "--" && bt.starts_with('>')
  }

  fn stmt_start(&self, nl: bool) -> bool {
    if !block_like(self.top().frame) {
      return false;
    }
    let Some(p) = self.prev else { return true };
    let pt = &self.src[p.start..p.end];
    p.kind == Kind::Punct && matches!(pt, ";" | "{" | "}")
      || p.kind == Kind::Kw
        && matches!(
          pt,
          "else" | "do" | "try" | "finally" | "catch" | "export" | "default"
        )
      || p.closed == Some(Frame::Control)
      || p.label_colon
      || nl && p.nl != Nl::Free
  }

  fn push(&mut self, f: Frame) {
    self.levels.push(Level::new(f));
  }

  /// Updates the syntax context with `t` and sets what may follow it.
  fn classify(&mut self, t: &mut Tok, nl: bool) -> Option<()> {
    let (src, module, prev, pprev) = (self.src, self.module, self.prev, self.pprev);
    let text = &src[t.start..t.end];
    let ptext = prev.map_or("", |p| &src[p.start..p.end]);
    let is_prev = |k: Kind, s: &str| prev.is_some_and(|p| p.kind == k) && ptext == s;
    let pprev_kw = |s: &str| pprev.is_some_and(|p| p.kind == Kind::Kw && &src[p.start..p.end] == s);
    let pending_fn = self.pending_fn.take();
    let after_class = std::mem::take(&mut self.after_class);
    let ss = self.stmt_start(nl);
    let frame = self.top().frame;
    let in_class = matches!(frame, Frame::Brace(Brace::Class(_)));
    let prop = is_prev(Kind::Punct, ".") || is_prev(Kind::Punct, "?.");
    if t.kind == Kind::Ident && !prop && is_keyword(text) {
      t.kind = Kind::Kw;
    }
    if ss && !cont(t.kind, text) {
      self.top_mut().decl = false;
    }
    if after_class && !(t.kind == Kind::Ident || text == "extends" || text == "{") {
      self.top_mut().class = None; // `class` was a property name
    }
    t.stmt_start = ss;
    let (mut slash, mut nlc) = (Slash::Regex, Nl::Free);
    match t.kind {
      Kind::Kw => {
        // `await` is an operator or an identifier depending on the enclosing function.
        if nl && is_prev(Kind::Ident, "await") && !module && matches!(text, "function" | "class") {
          return None;
        }
        match text {
          "break" | "continue" | "return" | "throw" | "debugger" => nlc = Nl::Stmt,
          "var" | "const" => self.top_mut().decl = true,
          "function" => {
            let decl = match prev {
              Some(p) if !nl && p.kind == Kind::Ident && ptext == "async" => p.stmt_start,
              _ => ss,
            };
            self.pending_fn = Some(!decl);
          }
          "class" => {
            self.top_mut().class = Some(!ss);
            self.after_class = true;
          }
          _ => {}
        }
        if in_class && nlc == Nl::Free {
          nlc = Nl::Expr; // a keyword directly in a class body is a member name
        }
      }
      Kind::Ident => {
        let binding = is_prev(Kind::Kw, "var")
          || is_prev(Kind::Kw, "const")
          || is_prev(Kind::Ident, "let")
          || is_prev(Kind::Punct, ",") && self.top().decl;
        (slash, nlc) = match text {
          _ if prop => (Slash::Div, Nl::Expr),
          // Nothing can follow a binding name but `=`, `,`, `;` or ASI.
          _ if binding => (Slash::Regex, Nl::Expr),
          _ if !nl && (is_prev(Kind::Kw, "break") || is_prev(Kind::Kw, "continue")) => {
            (Slash::Regex, Nl::Stmt)
          }
          "yield" if module => (Slash::Regex, Nl::Stmt),
          "yield" => (Slash::Ambig, Nl::Stmt),
          "await" if module => (Slash::Regex, Nl::Free),
          "await" => (Slash::Ambig, Nl::Expr),
          "async" => (Slash::Div, Nl::Stmt),
          "let" => {
            self.top_mut().decl = true;
            (Slash::Div, Nl::Stmt)
          }
          "of" if frame == Frame::Control => (Slash::Ambig, Nl::Expr),
          _ => (Slash::Div, Nl::Expr),
        };
        self.pending_fn = pending_fn; // function name
      }
      Kind::Punct => match text {
        "(" => {
          let control = prev.is_some_and(|p| p.kind == Kind::Kw)
            && matches!(ptext, "if" | "while" | "for" | "with" | "switch" | "catch")
            || is_prev(Kind::Ident, "await") && pprev_kw("for");
          self.push(match pending_fn {
            Some(e) => Frame::Params(e),
            None if control => Frame::Control,
            None => Frame::Paren,
          });
        }
        "[" => self.push(Frame::Bracket),
        "{" => {
          let class = self.top().class;
          let k = if let Some(Frame::Params(e)) = prev.and_then(|p| p.closed) {
            Brace::Fn(e)
          } else if let (Some(e), false) = (class, is_prev(Kind::Kw, "extends")) {
            self.top_mut().class = None;
            Brace::Class(e)
          } else if is_prev(Kind::Punct, "=>") {
            Brace::Arrow
          } else if is_prev(Kind::Kw, "import")
            || is_prev(Kind::Kw, "export")
            || is_prev(Kind::Kw, "with")
          {
            Brace::Module
          } else if is_prev(Kind::Kw, "default") && pprev_kw("export") {
            Brace::Object
          } else if in_class && is_prev(Kind::Ident, "static") {
            Brace::Block
          } else if (in_class || frame == Frame::Brace(Brace::Object)) && is_prev(Kind::Punct, ")")
          {
            Brace::Method
          } else if nl && (is_prev(Kind::Ident, "await") && !module || is_prev(Kind::Ident, "let"))
          {
            return None; // block after ASI, or object literal / destructuring
          } else if ss {
            Brace::Block
          } else {
            Brace::Object
          };
          self.push(Frame::Brace(k));
        }
        ")" | "]" | "}" => {
          if self.levels.len() == 1 {
            return None;
          }
          let f = self.levels.pop()?.frame;
          (slash, nlc) = match (text, f) {
            (")", Frame::Control) => (Slash::Regex, Nl::Free),
            (")", Frame::Params(_)) => (Slash::Div, Nl::Free),
            (")", Frame::Paren) | ("]", Frame::Bracket) => (Slash::Div, Nl::Expr),
            ("}", Frame::Brace(Brace::Object | Brace::Fn(true) | Brace::Class(true))) => {
              (Slash::Div, Nl::Expr)
            }
            // An arrow body cannot be continued: the next line is a new statement.
            ("}", Frame::Brace(Brace::Arrow | Brace::Module)) => (Slash::Regex, Nl::Stmt),
            ("}", Frame::Brace(_)) => (Slash::Regex, Nl::Free),
            _ => return None,
          };
          t.closed = Some(f);
        }
        "?" => self.top_mut().ternary += 1,
        ":" => {
          let top = self.top_mut();
          t.label_colon = block_like(top.frame) && top.ternary == 0;
          top.ternary = top.ternary.saturating_sub(1);
        }
        ";" => self.top_mut().decl = false,
        "++" | "--" => {
          // Postfix only without a line break after something that ends an expression.
          if let Some(p) = prev.filter(|p| !nl && p.slash != Slash::Regex) {
            (slash, nlc) = (p.slash, Nl::Expr);
          }
        }
        "*" => self.pending_fn = pending_fn, // `function*`
        _ => {}
      },
      Kind::Tpl => {
        if text.starts_with('}') {
          self.levels.pop();
        }
        if text.ends_with("${") {
          self.push(Frame::Tpl);
        } else {
          (slash, nlc) = (Slash::Div, Nl::Expr);
        }
      }
      // A module specifier ends its import/export statement.
      Kind::Str if is_prev(Kind::Kw, "import") || is_prev(Kind::Ident, "from") => {
        (slash, nlc) = (Slash::Regex, Nl::Stmt)
      }
      Kind::Str | Kind::Num | Kind::Regex | Kind::Priv => (slash, nlc) = (Slash::Div, Nl::Expr),
    }
    (t.slash, t.nl) = (slash, nlc);
    Some(())
  }
}

/// Can `kind`/`text` continue an expression across a line break (so no ASI before it)?
fn cont(kind: Kind, text: &str) -> bool {
  match kind {
    Kind::Punct => !matches!(text, "++" | "--" | "=>" | "!" | "~" | "{" | "..."),
    Kind::Ident | Kind::Kw => matches!(text, "in" | "instanceof"),
    Kind::Tpl => true,
    _ => false,
  }
}

fn block_like(f: Frame) -> bool {
  matches!(
    f,
    Frame::Program | Frame::Brace(Brace::Block | Brace::Method | Brace::Fn(_) | Brace::Arrow)
  )
}

/// Reserved words after which a `/` starts a regex. `this`, `super`, `null`,
/// `true` and `false` end expressions and are treated as identifiers.
fn is_keyword(s: &str) -> bool {
  matches!(
    s,
    "break"
      | "case"
      | "catch"
      | "class"
      | "const"
      | "continue"
      | "debugger"
      | "default"
      | "delete"
      | "do"
      | "else"
      | "enum"
      | "export"
      | "extends"
      | "finally"
      | "for"
      | "function"
      | "if"
      | "import"
      | "in"
      | "instanceof"
      | "new"
      | "return"
      | "switch"
      | "throw"
      | "try"
      | "typeof"
      | "var"
      | "void"
      | "while"
      | "with"
  )
}

fn is_ident_start(c: u8) -> bool {
  c.is_ascii_alphabetic() || c == b'$' || c == b'_' || c == b'\\' || c >= 0x80
}

fn is_space(ch: char) -> bool {
  matches!(
    ch,
    '\u{a0}' | '\u{feff}' | '\u{1680}' | '\u{2000}'
      ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
  )
}

fn is_line_term(ch: char) -> bool {
  matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Index of the next line terminator at or after `i`, or the end.
fn line_end(b: &[u8], mut i: usize) -> usize {
  while i < b.len()
    && !matches!(b[i], b'\n' | b'\r')
    && !(b[i] == 0xe2 && b.get(i + 1) == Some(&0x80) && matches!(b.get(i + 2), Some(0xa8 | 0xa9)))
  {
    i += 1;
  }
  i
}

/// Length of the longest punctuator at the start of `b` (0 if none). `/` is included.
fn punct_len(b: &[u8]) -> usize {
  const LONG: [&[u8]; 33] = [
    b">>>=", b"...", b"===", b"!==", b"**=", b"<<=", b">>=", b">>>", b"&&=", b"||=", b"??=", b"=>",
    b"==", b"!=", b"<=", b">=", b"&&", b"||", b"??", b"?.", b"++", b"--", b"+=", b"-=", b"*=",
    b"/=", b"%=", b"&=", b"|=", b"^=", b"<<", b">>", b"**",
  ];
  for p in LONG {
    if b.starts_with(p) {
      // `a?.5:1` is a conditional, not optional chaining.
      return if p == b"?." && b.get(2).is_some_and(u8::is_ascii_digit) {
        1
      } else {
        p.len()
      };
    }
  }
  match b.first() {
    Some(
      b'{' | b'}' | b'(' | b')' | b'[' | b']' | b';' | b',' | b'<' | b'>' | b'+' | b'-' | b'*'
      | b'/' | b'%' | b'&' | b'|' | b'^' | b'!' | b'~' | b'?' | b':' | b'=' | b'.',
    ) => 1,
    _ => 0,
  }
}

/// Would punctuators `a` and `b` lex differently when written together?
fn merges(a: &str, b: &str) -> bool {
  let mut buf = [0u8; 8];
  let n = a.len() + b.len().min(4);
  buf[..a.len()].copy_from_slice(a.as_bytes());
  buf[a.len()..n].copy_from_slice(&b.as_bytes()[..n - a.len()]);
  punct_len(&buf[..n]) > a.len()
}

/// Would appending `next` to `out` form `<!--` or `</` across the joint? A
/// new `</` could end the surrounding `<script>`, or a `<noscript>` read as
/// raw text.
fn html_join(out: &[u8], next: &[u8]) -> bool {
  let tail = &out[out.len().saturating_sub(7)..];
  let head = &next[..next.len().min(7)];
  let mut w = [0u8; 14];
  let n = tail.len() + head.len();
  w[..tail.len()].copy_from_slice(tail);
  w[tail.len()..n].copy_from_slice(head);
  [&b"<!--"[..], b"</"].iter().any(|p| {
    (0..tail.len()).any(|s| {
      s + p.len() > tail.len() && s + p.len() <= n && w[s..s + p.len()].eq_ignore_ascii_case(p)
    })
  })
}
