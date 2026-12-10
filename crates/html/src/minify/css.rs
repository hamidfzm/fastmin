use crate::cfg::Cfg;
use crate::common::whitespace::trimmed;
use std::str::from_utf8;

pub fn minify_css(cfg: &Cfg, out: &mut Vec<u8>, code: &[u8]) {
  if cfg.minify_css && !cfg.has_template_syntax(code) {
    // Non-UTF-8 input is kept as is instead of panicking like upstream did.
    if let Some(min) = from_utf8(code)
      .ok()
      .and_then(fastmin_css::minify_stylesheet)
    {
      if min.len() < code.len() {
        out.extend_from_slice(min.as_bytes());
        return;
      };
    };
  }
  out.extend_from_slice(trimmed(code));
}
