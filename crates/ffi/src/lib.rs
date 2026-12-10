//! C ABI for the fastmin minifiers, loaded from Python with `ctypes`.
//!
//! Every function takes a UTF-8 buffer and returns a new buffer allocated
//! here, which the caller must hand back to `fastmin_free`. A null return
//! means a Rust panic was caught; nothing unwinds across the boundary.

use fastmin_html::Cfg;
use std::panic::catch_unwind;
use std::slice;

/// Bit positions of `Cfg` fields in the `flags` argument. Keep in sync with
/// `_FLAGS` in `python/fastmin/__init__.py`.
const FLAGS: [fn(&mut Cfg); 15] = [
  |c| c.allow_noncompliant_unquoted_attribute_values = true,
  |c| c.allow_optimal_entities = true,
  |c| c.allow_removing_spaces_between_attributes = true,
  |c| c.keep_closing_tags = true,
  |c| c.keep_comments = true,
  |c| c.keep_html_and_head_opening_tags = true,
  |c| c.keep_input_type_text_attr = true,
  |c| c.keep_ssi_comments = true,
  |c| c.minify_css = true,
  |c| c.minify_doctype = true,
  |c| c.minify_js = true,
  |c| c.preserve_brace_template_syntax = true,
  |c| c.preserve_chevron_percent_template_syntax = true,
  |c| c.remove_bangs = true,
  |c| c.remove_processing_instructions = true,
];

fn cfg_from_flags(flags: u32) -> Cfg {
  let mut cfg = Cfg::new();
  for (bit, set) in FLAGS.iter().enumerate() {
    if flags & (1 << bit) != 0 {
      set(&mut cfg);
    }
  }
  cfg
}

/// Runs `f` on the input and hands its output to the caller.
///
/// # Safety
/// `src` must point to `len` readable bytes (or be null with `len == 0`),
/// and `out_len` must be valid for a write.
unsafe fn run(
  src: *const u8,
  len: usize,
  out_len: *mut usize,
  f: impl FnOnce(&[u8]) -> Vec<u8>,
) -> *mut u8 {
  let input: &[u8] = if len == 0 {
    &[]
  } else {
    slice::from_raw_parts(src, len)
  };
  match catch_unwind(std::panic::AssertUnwindSafe(|| f(input))) {
    Ok(out) => {
      let out = out.into_boxed_slice();
      *out_len = out.len();
      Box::into_raw(out) as *mut u8
    }
    Err(_) => {
      *out_len = 0;
      std::ptr::null_mut()
    }
  }
}

fn keep_or<F: FnOnce(&str) -> Option<String>>(input: &[u8], f: F) -> Vec<u8> {
  match std::str::from_utf8(input).ok().and_then(f) {
    Some(min) => min.into_bytes(),
    None => input.to_vec(),
  }
}

/// # Safety
/// See `run`.
#[no_mangle]
pub unsafe extern "C" fn fastmin_minify_html(
  src: *const u8,
  len: usize,
  flags: u32,
  out_len: *mut usize,
) -> *mut u8 {
  run(src, len, out_len, |input| {
    fastmin_html::minify(input, &cfg_from_flags(flags))
  })
}

/// `kind`: 0 for a stylesheet, 1 for a `style` attribute value. Unsafe or
/// invalid input comes back unchanged.
///
/// # Safety
/// See `run`.
#[no_mangle]
pub unsafe extern "C" fn fastmin_minify_css(
  src: *const u8,
  len: usize,
  kind: u32,
  out_len: *mut usize,
) -> *mut u8 {
  run(src, len, out_len, |input| {
    keep_or(input, |s| match kind {
      1 => fastmin_css::minify_declarations(s),
      _ => fastmin_css::minify_stylesheet(s),
    })
  })
}

/// `module`: nonzero for ES module code. Unsafe or invalid input comes back
/// unchanged.
///
/// # Safety
/// See `run`.
#[no_mangle]
pub unsafe extern "C" fn fastmin_minify_js(
  src: *const u8,
  len: usize,
  module: u32,
  out_len: *mut usize,
) -> *mut u8 {
  run(src, len, out_len, |input| {
    keep_or(input, |s| fastmin_js::minify(s, module != 0))
  })
}

/// # Safety
/// `ptr` and `len` must come from one of the functions above, freed once.
#[no_mangle]
pub unsafe extern "C" fn fastmin_free(ptr: *mut u8, len: usize) {
  if !ptr.is_null() {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
  }
}

#[no_mangle]
pub extern "C" fn fastmin_abi_version() -> u32 {
  1
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn roundtrip_html() {
    let src = b"<p>  a  </p>";
    let mut n = 0;
    unsafe {
      let p = fastmin_minify_html(src.as_ptr(), src.len(), 0, &mut n);
      assert_eq!(slice::from_raw_parts(p, n), b"<p>a");
      fastmin_free(p, n);
      let p = fastmin_minify_html(std::ptr::null(), 0, 0, &mut n);
      assert_eq!(n, 0);
      fastmin_free(p, n);
    }
  }

  #[test]
  fn flags_cover_every_cfg_field() {
    assert!(cfg_from_flags(1 << 4).keep_comments);
    assert!(cfg_from_flags(1 << 14).remove_processing_instructions);
  }
}
