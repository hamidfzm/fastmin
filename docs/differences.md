# Differences from minify-html

The HTML crate started as a port of minify-html 0.18.1 with every third-party crate replaced by the standard library. Before any behaviour change, the port's output was byte-identical to upstream's on 8,982 inputs. Every change listed here makes the output parse the way the input does in a browser. Numbers in parentheses refer to the bug report in [upstream-issues.md](upstream-issues.md). Each change has a test in `crates/html/src/tests/mod.rs` or `tools/verify/cases.jsonl`.

## Parsing

- An end tag closes the open element it names, with everything inside it, the way browsers do it: `<div><span>a</div>b` keeps `b` outside the `div` (#1). In the body a stray `</p>` becomes `<p></p>`; before the body exists browsers ignore it, and so does the minifier. `</br>` becomes `<br>` (#16). The rules live in `crates/html/src/parse/tree.rs`.
- When the input needs tree-building rules that are not modelled, the whole document is returned unchanged rather than changed. That covers:
  - formatting elements across blocks (`<p><b>a<div>b</div>c`, the adoption agency algorithm);
  - `</form>` with open children, and `</h2>` closing an `<h1>`;
  - a repeated `<html>` or `<body>` tag with attributes;
  - table end tags that may close a row the browser created itself;
  - `<font>` with attributes inside SVG or MathML;
  - text or elements after `</body>` or `</html>`, which browsers append to the body;
  - a `<table>` inside an open `<p>` in quirks mode (no doctype, or a legacy one), where the table does not close the paragraph;
  - a table-part start tag (`<td>`, `<tr>`, `<caption>` and so on) outside a table: a document parse ignores it, but a fragment parsed in a table keeps it (an HTMX response that swaps in a `<tr>`);
  - text other than whitespace directly inside a table, which browsers move in front of it;
  - MathML `annotation-xml` with an HTML `encoding`, where HTML tags do not end the MathML;
  - a `<noscript>` that would end in different places with scripting on and off (see below);
  - an attribute whose name starts with `=`;
  - nesting deeper than 256 elements, since Blink stops nesting at 512. The parser and minifier keep open elements on the heap rather than the call stack, so deep input cannot crash the process at any depth, in debug builds too (#20).
- `<` starts a tag only before an ASCII letter, and a tag name runs to whitespace, `/` or `>`: `1 <2 and 3>` stays text and `<my_tag>` stays one name (#7).
- `xmp`, `iframe`, `noembed`, `noframes` and `plaintext` are raw text, and `listing` keeps its whitespace like `pre` (#19). An end tag such as `</script` only ends raw text when whitespace, `/` or `>` follows it.
- `<script>` types follow "prepare the script element": the `type` is trimmed and compared case-insensitively, an empty `type` is JavaScript, `language` counts only without `type`, and anything else is data that is never minified (#18).
- SVG `foreignObject`, `desc` and `title`, and MathML `mi`, `mo`, `mn`, `ms` and `mtext`, hold HTML. MathML is foreign content, so `<mi/>` is self-closing (#13). Inside SVG or MathML an end tag closes the nearest foreign element of that name, and HTML start tags such as `<p>` or `<div>` end the foreign content (#14). SVG and MathML `<script>` and `<style>` contents are kept as written.
- Of duplicate attributes, the first wins (#15).
- Text that is not whitespace, or a start tag that does not belong in a head, ends the `<head>`. What follows is body content and gets body whitespace rules. Once the body exists, a later `<html>`, `<head>` or `<body>` start tag is ignored. Template contents, and a `<noscript>` in the head, do not start the body.
- A heading start tag closes an open heading, so `<h2>a<h3>b` gives two siblings.
- `<noscript>` is read two ways: as raw text up to the first `</noscript` with scripting on (what visitors get), and as markup with scripting off. A document where the two would end it in different places, or where a decoded `</noscript` in an attribute value or in `textarea` or `title` text inside it would be written back, is returned unchanged. The output is checked the same way, since minifying can form a `</noscript` that was not there (whitespace removed from a value or a style, an end tag written for an SVG element). Otherwise escaped data inside a noscript could become live markup.
- A leading byte-order mark is kept, and `</` at the end of the input is text.
- Text runs that become adjacent when a comment, bang or processing instruction between them is dropped are encoded as one text. Upstream encoded them apart, so `&lt;<!-- -->img onerror=…>` became a live `<img>` with `allow_optimal_entities`, and `&a<!-- -->mp` turned the text "&amp" into "&".
- With a template option, a `<` or an unfinished `&` reference that ends the text before template code is escaped in full (`&lt;{{ tag }}`), so a rendered value cannot complete it into a tag or a reference.
- Comments end at `-->` or `--!>`, and `<!-->` and `<!--->` are empty comments. `<?` starts a bogus comment that ends at the first `>`. `<![CDATA[` is text only inside SVG and MathML elements; elsewhere it is a bogus comment.
- A tag cut off by the end of the input is dropped, as browsers drop it.
- `&#0;` becomes U+FFFD and `&#x80;` to `&#x9F;` map through windows-1252, as browsers do. In attribute values, a reference without `;` followed by a letter, digit or `=` (`?a=1&amp=2`) is not decoded, and the minifier writes the `&` as `&amp;` there.
- A doctype whose name is not `html` (including `<!DOCTYPE>`) selects quirks mode and is kept as written. So does one that is cut off or irregular (an unclosed quote, trailing words), and one with the IBM system identifier. An empty system identifier counts as missing, as in Chromium.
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
- Elements that are not drawn (`script`, `style`, `template`, a `hidden` element other than `hidden=until-found`, a `dialog` without `open`, and so on) do not count as neighbours when deciding whether whitespace renders.
- An element whose content is only whitespace keeps one space, so it does not start matching `:empty`. `html` and `head` are the exception.
- An element whose `style` attribute mentions `display`, `float` or `position` is treated as inline: whitespace inside and around it is kept. So is `<dialog open>`, which browsers position out of the flow.
- `noscript` is inline, since it renders inline when scripting is off.
- Inside `pre` and `listing`, whitespace in SVG and MathML is kept too.

## Optional tags

- `</p>`, `</li>`, `</dd>` and `</dt>` are omitted only inside a parent whose end tag makes browsers close them, such as `div`, `section` or `td`. Inside a custom element, a `span` or an SVG `foreignObject` they are kept (#5).
- `</optgroup>` is omitted only inside `select`, and `</rt>` and `</rp>` only inside `ruby` or `rtc`.
- SVG and MathML elements that share a name with an HTML one (`html`, `option`, `td`) keep both tags. An SVG or MathML element that a later tag closed keeps an explicit end tag, since that tag may be one the minifier drops (`<math>…<head>`).
- With `keep_comments`, no end tag is omitted next to a kept comment, and `<html>` and `<head>` are kept when their first child is one, so comments stay where they were (#17).

## Attributes

- An attribute is never removed for being empty or at its default value, because CSS attribute selectors (`input[type=text]`, `[class]`) and scripts see it. Only `<script>` and `<style>`, which are never drawn, lose such attributes, and a `<script>` keeps `type` when it also has `language`, because browsers read `language` only when `type` is absent (#18). This also covers every case in #4, #10, #11 and #12. The `keep_input_type_text_attr` option is gone, since `type=text` now always stays.
- Values keep their case and their whitespace: `class=" a  b "` and `type=TEXT` are written as they are. Only `style` is trimmed (and minified with `minify_css`), and SVG path data `d` has its whitespace collapsed.
- A boolean attribute loses its value only when the value is empty or the attribute's own name (or `anonymous`, for `crossorigin`). `hidden=until-found`, `crossorigin=use-credentials` and `capture=user` keep their meaning (#9). Template bindings such as `hidden="[[x]]"` stay readable by the framework.

## CSS and JavaScript

Both engines are written for this project, standard library only, and never rename or restructure code. Whenever they cannot be sure (unbalanced brackets, unterminated strings, unknown characters, and so on), they give up and the input is kept. They never create a `</` or `<!--` that was not in the input, so minified code cannot end its `<script>`, `<style>` or `<noscript>` early (#2, #3).

- CSS keeps named colours (`yellow` is not rewritten to `#ff0`), drops comments except `/*!`, collapses whitespace, drops the last `;` in a block, and shortens `0.5` to `.5` and `#aabbcc` to `#abc`.
- JavaScript removes comments (except `/*!`, `@license` and `@preserve`) and whitespace. It keeps every token, and every newline that automatic semicolon insertion could depend on.

## Known limitations

- The minifier does not read CSS. Whitespace is handled by each element's default `display` and `white-space`. A stylesheet can make removed whitespace visible by setting `white-space: pre-line`, by turning an inline element into a block (or the reverse), or by adding `::before` content next to whitespace. minify-html has the same limitation. Use `<pre>`, or keep such pages unminified.
- Documents that need the unmodelled tree-building rules listed under Parsing are returned unminified.
- Template files with raw `{{ }}` or `{% %}` in `<script>` or `<style>` need the template option: without it those bodies are minified as JavaScript or CSS, which they are not until rendered.
- `minify_js` may still change a script that is not valid JavaScript. Neither version runs.
- Peak memory is about 4 to 14 times the input size for real pages, and up to about 40 times for very dense markup such as long runs of `<br>` (the document is held as a tree whose text and names point into the input). Input over 4 GiB is returned unchanged. CSS, JavaScript and plain text stay close to the input size.
- Not fixed from the triage, because they only cost bytes: JSON script bodies are not minified (#21), and whitespace is not collapsed across inline element boundaries (#23).

## Verification

- `tools/verify/equiv.mjs` loads each input and output in headless Chromium, in sandboxed frames with scripts and network off. It compares:
  - the DOM tree and attributes;
  - rendered `innerText`;
  - the CSSOM of every style sheet and `style` attribute;
  - the computed style of every element for 22 properties (display, visibility, colours, fonts, margins and so on), which catches attribute selectors and `:empty`;
  - quirks mode;
  - the JavaScript syntax tree of every script.

  With `SCRIPTING=1` it parses with scripting on instead, where `<noscript>` is raw text; that mode is for inputs without scripts, which would then run.

  The CSSOM keeps `var()` values and custom properties as written, so whitespace and leading zeros there are normalised before comparing.
- `tools/verify/cases.jsonl` holds 1,845 cases with outputs proven equivalent this way: every repro from the triage, every fix above, the inputs from an independent review and its fuzzing, and edge cases, under several option sets. Those with a `<noscript>` and no scripts also pass with `SCRIPTING=1`. The Python tests assert that the outputs do not change.
- `tools/verify/js_ast.mjs` checks that minified JavaScript parses to the same syntax tree as its source. There were no differences on 30,000 JavaScript files from this machine, nor on 2,651 copies of real files with newlines and comments inserted at random.
