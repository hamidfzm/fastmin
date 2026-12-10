"""HTML, CSS and JavaScript minifier written in Rust, with no dependencies.

The native library is loaded with ``ctypes``, which releases the GIL during
each call, so threads minify in parallel. Every call is independent: there is
no shared state, so the functions are safe to use from any thread.
"""

import ctypes
import sys
from pathlib import Path

__all__ = ["minify_html", "minify_css", "minify_js"]

# Bit order must match FLAGS in crates/ffi/src/lib.rs.
_FLAGS = (
    "allow_noncompliant_unquoted_attribute_values",
    "allow_optimal_entities",
    "allow_removing_spaces_between_attributes",
    "keep_closing_tags",
    "keep_comments",
    "keep_html_and_head_opening_tags",
    "keep_ssi_comments",
    "minify_css",
    "minify_doctype",
    "minify_js",
    "preserve_brace_template_syntax",
    "preserve_chevron_percent_template_syntax",
    "remove_bangs",
    "remove_processing_instructions",
)
_BITS = {name: 1 << i for i, name in enumerate(_FLAGS)}
_ABI_VERSION = 1


def _load():
    name = {"win32": "fastmin.dll", "darwin": "libfastmin.dylib"}.get(
        sys.platform, "libfastmin.so")
    lib = ctypes.CDLL(str(Path(__file__).with_name(name)))
    lib.fastmin_abi_version.restype = ctypes.c_uint32
    if lib.fastmin_abi_version() != _ABI_VERSION:
        raise ImportError("fastmin: native library does not match this package")
    sig = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_uint32,
           ctypes.POINTER(ctypes.c_size_t)]
    for fn in (lib.fastmin_minify_html, lib.fastmin_minify_css,
               lib.fastmin_minify_js):
        fn.argtypes = sig
        fn.restype = ctypes.c_void_p
    lib.fastmin_free.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
    lib.fastmin_free.restype = None
    return lib


_lib = _load()


def _call(fn, src, arg):
    is_str = isinstance(src, str)
    if is_str:
        data = src.encode()
    elif isinstance(src, (bytes, bytearray, memoryview)):
        data = bytes(src)
    else:
        raise TypeError(f"expected str or bytes, got {type(src).__name__}")
    n = ctypes.c_size_t()
    ptr = fn(data, len(data), arg, ctypes.byref(n))
    if not ptr:
        raise RuntimeError("fastmin: internal error while minifying")
    try:
        out = ctypes.string_at(ptr, n.value)
    finally:
        _lib.fastmin_free(ptr, n.value)
    return out.decode() if is_str else out


def minify_html(src, **options):
    """Minify an HTML document or fragment.

    ``src`` is ``str`` or UTF-8 bytes; the result is ``str`` for ``str``
    input and ``bytes`` otherwise.
    Options are keyword flags, all off by default: ``minify_css``,
    ``minify_js``, ``keep_comments``, ``keep_closing_tags``, and the rest of
    the names in ``fastmin._FLAGS``.
    """
    flags = 0
    for name, value in options.items():
        if name not in _BITS:
            raise TypeError(f"minify_html() got an unexpected option {name!r}")
        if value:
            flags |= _BITS[name]
    return _call(_lib.fastmin_minify_html, src, flags)


def minify_css(src, *, inline=False):
    """Minify a stylesheet, or a ``style`` attribute value when ``inline``.

    Input that cannot be minified safely is returned unchanged.
    """
    return _call(_lib.fastmin_minify_css, src, 1 if inline else 0)


def minify_js(src, *, module=False):
    """Remove comments and whitespace from JavaScript. ``module`` is for ES
    module code. Input that cannot be minified safely is returned unchanged.
    """
    return _call(_lib.fastmin_minify_js, src, 1 if module else 0)
