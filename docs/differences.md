# Differences from minify-html

The HTML crate started as a port of minify-html 0.18.1 with every third-party crate replaced by the standard library. Before any behaviour change, the port's output was byte-identical to upstream's on 8,982 inputs. Every change listed here makes the output parse the way the input does in a browser. Numbers in parentheses refer to the bug report in [upstream-issues.md](upstream-issues.md). Each change has a test in `crates/html/src/tests/mod.rs` or `tools/verify/cases.jsonl`.

## Parsing

- An end tag closes the open element it names, with everything inside it, the way browsers do it: `<div><span>a</div>b` keeps `b` outside the `div` (#1). A stray `</p>` becomes `<p></p>` and `</br>` becomes `<br>` (#16). The rules live in `crates/html/src/parse/tree.rs`.
- When the input needs tree-building rules that are not modelled, the whole document is returned unchanged rather than changed. That covers:
  - formatting elements across blocks (`<p><b>a<div>b</div>c`, the adoption agency algorithm);
  - `</form>` with open children, and `</h2>` closing an `<h1>`;
  - a repeated `<html>` or `<body>` tag with attributes;
  - table end tags that may close a row the browser created itself;
  - `<font>` with attributes inside SVG or MathML;
  - text or elements after `</body>` or `</html>`, which browsers append to the body;
  - nesting deeper than 256 elements. Blink stops nesting at 512, and the limit keeps the recursion within about 300 KiB of stack, so deep input cannot crash the process (#20).
- `<` starts a tag only before an ASCII letter, and a tag name runs to whitespace, `/` or `>`: `1 <2 and 3>` stays text and `<my_tag>` stays one name (#7).
- `xmp`, `iframe`, `noembed`, `noframes` and `plaintext` are raw text, and `listing` keeps its whitespace like `pre` (#19). An end tag such as `</script` only ends raw text when whitespace, `/` or `>` follows it.
- `<script>` types follow "prepare the script element": the `type` is trimmed and compared case-insensitively, an empty `type` is JavaScript, `language` counts only without `type`, and anything else is data that is never minified (#18).
- SVG `foreignObject`, `desc` and `title`, and MathML `mi`, `mo`, `mn`, `ms` and `mtext`, hold HTML. MathML is foreign content, so `<mi/>` is self-closing (#13). Inside SVG or MathML an end tag closes the nearest foreign element of that name, and HTML start tags such as `<p>` or `<div>` end the foreign content (#14). SVG and MathML `<script>` and `<style>` contents are kept as written.
- Of duplicate attributes, the first wins (#15).
- Text that is not whitespace, or a start tag that does not belong in a head, ends the `<head>`. What follows is body content and gets body whitespace rules.
- A doctype whose name is not `html` (including `<!DOCTYPE>`) selects quirks mode and is kept as written.
- Line endings are normalised the way browsers do it (CRLF and CR become LF). A carriage return from a character reference is written back as `&#13;`.

## Template syntax

With `preserve_brace_template_syntax` or `preserve_chevron_percent_template_syntax`:

- a start tag that contains template code is kept byte for byte, because its attributes cannot be sorted or unquoted around template code without changing it (#6);
- a `<script>` or `<style>` body that contains template code is not minified, because it is not JavaScript or CSS until the template is rendered. Whitespace there can matter after rendering: `{{ a }}\n{{ b }}` may become two statements.

Without these options, template files are minified as plain HTML. Render templates first, or turn the option on.

## Whitespace

- Whitespace between inline siblings is kept, so `<div><a>x</a> <a>y</a></div>` still shows "x y". It is removed at the edges of a container and next to a block-level element. It is also removed when another whitespace run already comes before it, with only comments or unrendered elements (`script`, `style`, `template`, `link`, `meta`, `base`, `title`) in between (#8, #22).
- `label`, `output`, `slot`, `picture` and `map` are inline, so their edges are not trimmed (#8).
- SVG element names are matched in lower case, so the rules for `textPath` and `foreignObject` apply (#14).
- Form feed is not collapsed. HTML treats it as whitespace, but CSS draws it.

## Optional tags

- `</p>`, `</li>`, `</dd>` and `</dt>` are omitted only inside a parent whose end tag makes browsers close them, such as `div`, `section` or `td`. Inside a custom element, a `span` or an SVG `foreignObject` they are kept (#5).
- With `keep_comments`, no end tag is omitted next to a kept comment, and `<html>` and `<head>` are kept when their first child is one, so comments stay where they were (#17).

## Attributes

- These are not removed when empty, because empty and absent mean different things:
  - `iframe sandbox` (security, #4), `srcdoc` and `src`;
  - `input value` and `progress value` (#10);
  - `lang`, `title`, `pattern`, `form`, `for`, `formaction`, `formenctype`, `formmethod` and `formtarget` (#12);
  - `target` on `a`, `area`, `base` and `form` (#11);
  - `iframe frameborder`, `preload`, `source type`, `time datetime`, `track kind` and `autocapitalize`.
- These are not removed at their default value: `formenctype`, `referrerpolicy` and `target=_self` (#11, #12).
- A boolean attribute loses its value only when the value is empty or the attribute's own name (or `anonymous`, for `crossorigin`). `hidden=until-found`, `crossorigin=use-credentials` and `capture=user` keep their meaning (#9). Template bindings such as `hidden="[[x]]"` stay readable by the framework.
- `type` is kept on a `<script>` that also has `language`, because browsers read `language` only when `type` is absent (#18).
- `button type` is not trimmed: `" reset "` is an invalid value, which means submit.

## CSS and JavaScript

Both engines are written for this project, standard library only, and never rename or restructure code. Whenever they cannot be sure (unbalanced brackets, unterminated strings, unknown characters, and so on), they give up and the input is kept. Their output never contains `</style`, `</script` or a new `<!--` (#2, #3).

- CSS keeps named colours (`yellow` is not rewritten to `#ff0`), drops comments except `/*!`, collapses whitespace, drops the last `;` in a block, and shortens `0.5` to `.5` and `#aabbcc` to `#abc`.
- JavaScript removes comments (except `/*!`, `@license` and `@preserve`) and whitespace. It keeps every token, and every newline that automatic semicolon insertion could depend on.

## Known limitations

- The minifier does not read CSS. Whitespace is handled by each element's default `display` and `white-space`. A stylesheet can make removed whitespace visible by setting `white-space: pre-line`, by turning an inline element into a block (or the reverse), or by adding `::before` content next to whitespace. minify-html has the same limitation. Use `<pre>`, or keep such pages unminified.
- Documents that need the unmodelled tree-building rules listed under Parsing are returned unminified.
- Not fixed from the triage, because they only cost bytes: JSON script bodies are not minified (#21), and whitespace is not collapsed across inline element boundaries (#23).

## Verification

- `tools/verify/equiv.mjs` loads each input and output in headless Chromium, in sandboxed frames with scripts and network off. It compares:
  - the DOM tree and attributes;
  - rendered `innerText`;
  - the CSSOM of every style sheet and `style` attribute;
  - quirks mode;
  - the JavaScript syntax tree of every script.

  The CSSOM keeps `var()` values and custom properties as written, so whitespace and leading zeros there are normalised before comparing.
- `tools/verify/cases.jsonl` holds 267 cases with outputs proven equivalent this way: every repro from the triage, every fix above, and edge cases under three option sets. The Python tests assert that the outputs do not change.
- `tools/verify/js_ast.mjs` checks that minified JavaScript parses to the same syntax tree as its source. There were no differences on 30,000 JavaScript files from this machine, nor on 2,651 copies of real files with newlines and comments inserted at random.
