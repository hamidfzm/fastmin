"""HTML, CSS and JavaScript minifier written in Rust, with no dependencies.

The GIL is released while minifying, so threads minify in parallel. Every
call is independent: there is no shared state, so the functions are safe to
use from any thread.
"""

from ._fastmin import _FLAGS as _FLAGS  # option names, documented in minify_html
from ._fastmin import minify_css, minify_html, minify_js

__all__ = ["minify_html", "minify_css", "minify_js"]
