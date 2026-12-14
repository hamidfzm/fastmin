//! The `fastmin._fastmin` Python module.
//!
//! Each function takes `str` or bytes-like input and returns the same kind:
//! `str` for `str`, `bytes` otherwise. The GIL is released while minifying,
//! and the functions share no state, so threads minify in parallel.

use fastmin_html::Cfg;
use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyByteArray, PyBytes, PyDict, PyMemoryView, PyString};
use pyo3::PyTypeInfo;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The `minify_html` options, all off by default.
type SetOption = fn(&mut Cfg);

const OPTIONS: [(&str, SetOption); 14] = [
  ("allow_noncompliant_unquoted_attribute_values", |c| {
    c.allow_noncompliant_unquoted_attribute_values = true
  }),
  ("allow_optimal_entities", |c| {
    c.allow_optimal_entities = true
  }),
  ("allow_removing_spaces_between_attributes", |c| {
    c.allow_removing_spaces_between_attributes = true
  }),
  ("keep_closing_tags", |c| c.keep_closing_tags = true),
  ("keep_comments", |c| c.keep_comments = true),
  ("keep_html_and_head_opening_tags", |c| {
    c.keep_html_and_head_opening_tags = true
  }),
  ("keep_ssi_comments", |c| c.keep_ssi_comments = true),
  ("minify_css", |c| c.minify_css = true),
  ("minify_doctype", |c| c.minify_doctype = true),
  ("minify_js", |c| c.minify_js = true),
  ("preserve_brace_template_syntax", |c| {
    c.preserve_brace_template_syntax = true
  }),
  ("preserve_chevron_percent_template_syntax", |c| {
    c.preserve_chevron_percent_template_syntax = true
  }),
  ("remove_bangs", |c| c.remove_bangs = true),
  ("remove_processing_instructions", |c| {
    c.remove_processing_instructions = true
  }),
];

/// Runs `f` on the input's bytes without the GIL and wraps the result.
fn run(
  py: Python<'_>,
  src: &Bound<'_, PyAny>,
  f: impl FnOnce(&[u8]) -> Vec<u8> + Send,
) -> PyResult<Py<PyAny>> {
  let owned;
  let (input, is_str): (&[u8], bool) = if let Ok(s) = src.cast::<PyString>() {
    (s.to_str()?.as_bytes(), true)
  } else if let Ok(b) = src.cast::<PyBytes>() {
    (b.as_bytes(), false)
  } else if src.is_instance_of::<PyByteArray>() || src.is_instance_of::<PyMemoryView>() {
    // Copied, since another thread may change it once the GIL is released.
    owned = PyBytes::type_object(py)
      .call1((src,))?
      .cast_into::<PyBytes>()?;
    (owned.as_bytes(), false)
  } else {
    let name = src.get_type().name()?;
    return Err(PyTypeError::new_err(format!(
      "expected str or a bytes-like object (bytes, bytearray, memoryview), got {name}"
    )));
  };
  let internal = || PyRuntimeError::new_err("fastmin: internal error while minifying");
  let out = py
    .detach(|| catch_unwind(AssertUnwindSafe(|| f(input))))
    .map_err(|_| internal())?;
  Ok(if is_str {
    // Text in gives text out; anything else is a bug.
    let text = std::str::from_utf8(&out).map_err(|_| internal())?;
    PyString::new(py, text).into_any().unbind()
  } else {
    PyBytes::new(py, &out).into_any().unbind()
  })
}

fn keep_or(input: &[u8], f: impl FnOnce(&str) -> Option<String>) -> Vec<u8> {
  match std::str::from_utf8(input).ok().and_then(f) {
    Some(min) => min.into_bytes(),
    None => input.to_vec(),
  }
}

#[pymodule(gil_used = false)]
mod _fastmin {
  use super::*;

  #[pymodule_init]
  fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("_FLAGS", OPTIONS.map(|(name, _)| name))
  }

  /// Minify an HTML document or fragment.
  ///
  /// `src` is `str` or UTF-8 bytes; the result is `str` for `str` input and
  /// `bytes` otherwise. Options are keyword flags, all off by default:
  /// `minify_css`, `minify_js`, `keep_comments`, `keep_closing_tags`, and the
  /// rest of the names in `fastmin._FLAGS`.
  #[pyfunction]
  #[pyo3(signature = (src, **options))]
  fn minify_html(
    py: Python<'_>,
    src: &Bound<'_, PyAny>,
    options: Option<&Bound<'_, PyDict>>,
  ) -> PyResult<Py<PyAny>> {
    let mut cfg = Cfg::new();
    for (name, value) in options.into_iter().flatten() {
      let name = name.cast::<PyString>()?.to_str()?;
      let Some((_, set)) = OPTIONS.iter().find(|(n, _)| *n == name) else {
        return Err(PyTypeError::new_err(format!(
          "minify_html() got an unexpected option '{name}'"
        )));
      };
      // Strict like `inline` and `module`: a truthy "no" must not turn it on.
      let Ok(on) = value.cast::<PyBool>() else {
        let kind = value.get_type().name()?;
        return Err(PyTypeError::new_err(format!(
          "minify_html() option '{name}' must be True or False, got {kind}"
        )));
      };
      if on.is_true() {
        set(&mut cfg);
      }
    }
    run(py, src, |input| fastmin_html::minify(input, &cfg))
  }

  /// Minify a stylesheet, or a `style` attribute value when `inline`.
  ///
  /// Input that cannot be minified safely is returned unchanged.
  #[pyfunction]
  #[pyo3(signature = (src, *, inline = false))]
  fn minify_css(py: Python<'_>, src: &Bound<'_, PyAny>, inline: bool) -> PyResult<Py<PyAny>> {
    run(py, src, |input| {
      keep_or(input, |s| {
        if inline {
          fastmin_css::minify_declarations(s)
        } else {
          fastmin_css::minify_stylesheet(s)
        }
      })
    })
  }

  /// Remove comments and whitespace from JavaScript. `module` is for ES
  /// module code. Input that cannot be minified safely is returned unchanged.
  #[pyfunction]
  #[pyo3(signature = (src, *, module = false))]
  fn minify_js(py: Python<'_>, src: &Bound<'_, PyAny>, module: bool) -> PyResult<Py<PyAny>> {
    run(py, src, |input| {
      keep_or(input, |s| fastmin_js::minify(s, module))
    })
  }
}
