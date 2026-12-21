# fastmin

Fast HTML, CSS and JavaScript minifier written in Rust, for Python. No runtime dependencies. The minifiers use only the Rust standard library; the Python module is built with PyO3 and maturin, and on musl (Alpine) it links mimalloc, because musl's allocator makes threads wait on each other.

```python
import fastmin

fastmin.minify_html("<p>  Hello,   world!  </p>", minify_css=True, minify_js=True)
fastmin.minify_css("a { color : red ; }")
fastmin.minify_js("let  x = 1; // note")
```

`minify_html` accepts `str` or UTF-8 bytes (`bytes`, `bytearray` or `memoryview`). It returns `str` for `str` input and `bytes` otherwise. All options are keyword flags, `True` or `False`, and off by default. `minify_css` and `minify_js` return their input unchanged when it cannot be minified safely.

The GIL is released while minifying, so threads minify in parallel. Calls share no state and are thread safe. Wheels cover Python 3.11+ on Linux (glibc and musl), macOS and Windows, and the free-threaded build of Python 3.14.

## Options

| Option | Effect |
|---|---|
| `minify_css` | Minify `<style>` contents and `style` attributes. |
| `minify_js` | Minify `<script>` contents (JavaScript and modules). |
| `keep_comments` | Keep HTML comments. |
| `keep_ssi_comments` | Keep `<!--# ... -->` server-side include comments. |
| `keep_closing_tags` | Keep end tags that HTML allows to omit. |
| `keep_html_and_head_opening_tags` | Keep `<html>` and `<head>` start tags. |
| `minify_doctype` | Write the doctype as `<!doctypehtml>`, which browsers accept but validators reject. |
| `remove_bangs` | Remove `<!...>` declarations other than the doctype. |
| `remove_processing_instructions` | Remove `<?...?>`. |
| `preserve_brace_template_syntax` | Leave `{{ }}`, `{% %}` and `{# #}` template code alone. |
| `preserve_chevron_percent_template_syntax` | Leave `<% %>` template code alone. |
| `allow_optimal_entities` | Use the shortest character references, even where the spec calls them a parse error. |
| `allow_noncompliant_unquoted_attribute_values` | Unquote attribute values that browsers accept but the spec does not allow, such as `a=b`. Takes effect only together with `allow_optimal_entities`. |
| `allow_removing_spaces_between_attributes` | Drop the space between attributes where browsers still split them. |

The `allow_*` options produce output that browsers read correctly but validators reject. What the minifier changes, and where it deliberately differs from minify-html, is listed in [docs/differences.md](https://github.com/hamidfzm/fastmin/blob/main/docs/differences.md).

## How it works

- `crates/html`: the HTML minifier, ported from [minify-html](https://github.com/wilsonzlin/minify-html) 0.18.1 (MIT, see `LICENSE-minify-html`) with every third-party crate replaced by the standard library.
- `crates/css`: a CSS Syntax Level 3 tokenizer that removes comments and whitespace and applies a few safe value rewrites.
- `crates/js`: a JavaScript tokenizer that removes comments and whitespace while keeping automatic semicolon insertion intact. It does not rename or rewrite code.
- `crates/python`: the Python module, built with [PyO3](https://pyo3.rs) and packaged with [maturin](https://www.maturin.rs).

## Development

```bash
cargo test --workspace
python -m venv .venv && .venv/bin/pip install .
.venv/bin/python -m unittest discover -s tests
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for the conventions and how to send a change.

## License

MIT. Portions are copied from minify-html, also MIT; its notice is kept in `LICENSE-minify-html`.
