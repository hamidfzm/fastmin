use crate::cfg::Cfg;
use crate::common::whitespace::trimmed;
use std::str::from_utf8;

/// Represents the mode in which JavaScript should be parsed and minified
#[derive(Debug, Clone, Copy)]
pub enum TopLevelMode {
  /// Parse as a global script
  Global,
  /// Parse as an ES module
  Module,
}

pub fn minify_js(cfg: &Cfg, mode: TopLevelMode, out: &mut Vec<u8>, code: &[u8]) {
  if cfg.minify_js && !cfg.has_template_syntax(code) {
    let module = matches!(mode, TopLevelMode::Module);
    if let Some(min) = from_utf8(code)
      .ok()
      .and_then(|src| fastmin_js::minify(src, module))
    {
      if min.len() < code.len() {
        out.extend_from_slice(min.as_bytes());
        return;
      }
    }
  }
  // Fall back to trimmed original code
  out.extend_from_slice(trimmed(code));
}
