use std::borrow::Cow;

/// Whitespace CSS collapses in text: space, tab, line feed and carriage
/// return. Form feed is HTML whitespace, but CSS draws it as a glyph, so
/// collapsing it into a space would change what renders.
fn is_space(c: u8) -> bool {
  matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

pub fn trimmed(val: &[u8]) -> &[u8] {
  let mut start = 0;
  while val.get(start).filter(|&&c| is_space(c)).is_some() {
    start += 1;
  }

  let mut end = val.len();
  while end > start && val.get(end - 1).filter(|&&c| is_space(c)).is_some() {
    end -= 1;
  }

  &val[start..end]
}

pub fn left_trim(val: &mut Cow<[u8]>) {
  let n = val.iter().take_while(|&&c| is_space(c)).count();
  match val {
    Cow::Borrowed(s) => *s = &s[n..],
    Cow::Owned(v) => {
      v.drain(..n);
    }
  };
}

pub fn right_trim(val: &mut Cow<[u8]>) {
  let keep = val.len() - val.iter().rev().take_while(|&&c| is_space(c)).count();
  match val {
    Cow::Borrowed(s) => *s = &s[..keep],
    Cow::Owned(v) => v.truncate(keep),
  };
}

pub fn collapse_whitespace(val: &mut Cow<[u8]>) {
  // Copy only when something changes: a run of spaces or a space that is not ` `.
  let collapsed = !val.iter().any(|&c| is_space(c) && c != b' ')
    && !val.windows(2).any(|w| w[0] == b' ' && w[1] == b' ');
  if collapsed {
    return;
  };
  let val = val.to_mut();
  let mut write = 0;
  let mut in_whitespace = false;
  for i in 0..val.len() {
    let mut c = val[i];
    if is_space(c) {
      if in_whitespace {
        // Skip this character.
        continue;
      };
      in_whitespace = true;
      c = b' ';
    } else {
      in_whitespace = false;
    };
    val[write] = c;
    write += 1;
  }
  val.truncate(write);
}

pub fn remove_all_whitespace(val: &mut Cow<[u8]>) {
  if val.iter().any(|&c| is_space(c)) {
    val.to_mut().retain(|&c| !is_space(c));
  };
}

pub fn is_all_whitespace(val: &[u8]) -> bool {
  for &c in val {
    if !is_space(c) {
      return false;
    };
  }
  true
}
