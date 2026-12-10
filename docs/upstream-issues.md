# Upstream minify-html issue triage (0.18.1)

Triage of the [wilsonzlin/minify-html](https://github.com/wilsonzlin/minify-html) tracker as of 2026-12-10, done so the port of its HTML core does not inherit its bugs. Scope: all 64 open issues, all 168 closed issues (only one is closed as "not planned"; almost none link a fixing commit, so every HTML-relevant closed issue was re-checked), and the 14 open pull requests (only #277 touches HTML-core behaviour).

Method: every repro below was run against `minify-html==0.18.1` from PyPI via `minify_html.minify(code, **cfg)` under `python -I`. html5lib 1.1 (a spec-following HTML parser) was used as the reference: an "expected" output is only proposed if it parses to the same DOM as the input (checked for every test case below, except where a section says the difference is intentional, e.g. minified script text or rendering-equivalent whitespace). Source pointers refer to the extracted 0.18.1 crates `minify-html/src` and `minify-html-common/src`.

Severity: **1** output renders or behaves differently from the input, or is invalid HTML; **2** crash or panic; **3** missed or poor minification. Issues tagged "no upstream issue" were found while reproducing neighbouring reports or reading the code; they are listed because the port would otherwise copy them.

Test cases are `(input, cfg, expected)`. `cfg` lists the `Cfg` fields set to `true` (everything else default). Expected strings follow minify-html's own output conventions (attributes sorted, quoted ones first, unquoted when shorter, optional tags omitted), so they can be dropped into a string-equality test; where the JS/CSS engine output cannot be predicted, the test is stated as a property.

## Summary of confirmed bugs

| # | Bug | Sev | Upstream | Area |
|--:|-----|:---:|----------|------|
| 1 | End tag that matches an ancestor is dropped, so later siblings get nested inside an unclosed element | 1 | [#115](https://github.com/wilsonzlin/minify-html/issues/115), [#281](https://github.com/wilsonzlin/minify-html/issues/281), [#158](https://github.com/wilsonzlin/minify-html/issues/158) (closed), [#257](https://github.com/wilsonzlin/minify-html/issues/257) | parser |
| 2 | JS output pasted raw: `<!--` + `<script` re-enter the double-escaped state and swallow the page; SVG `<script>` treated as raw text | 1 | [#32](https://github.com/wilsonzlin/minify-html/issues/32) (closed, variant) | JS handoff |
| 3 | CSS output can contain `</style` and end the element early | 1 | no upstream issue | CSS handoff |
| 4 | `<iframe sandbox="">` loses `sandbox` (sandbox disabled) | 1 | [#269](https://github.com/wilsonzlin/minify-html/issues/269) | attributes |
| 5 | `</p>` omitted where the parent's end tag cannot close a `p` (custom elements, inline parents, `foreignObject`) | 1 | no upstream issue (same symptom as #115) | tag omission |
| 6 | Template syntax inside tags is split into fake attributes and reordered; quoted values cut at inner quotes; templated values unquoted | 1 (template users) | [#183](https://github.com/wilsonzlin/minify-html/issues/183), [#232](https://github.com/wilsonzlin/minify-html/issues/232), [#290](https://github.com/wilsonzlin/minify-html/issues/290), [#198](https://github.com/wilsonzlin/minify-html/issues/198), [#280](https://github.com/wilsonzlin/minify-html/issues/280), [#171](https://github.com/wilsonzlin/minify-html/issues/171), [#233](https://github.com/wilsonzlin/minify-html/issues/233) | parser, attributes |
| 7 | `<` followed by a digit, `-` or `:` is parsed as a tag; tag names cut at `_` and other chars | 1 | [#193](https://github.com/wilsonzlin/minify-html/issues/193) (closed) | tokenizer |
| 8 | Whitespace between inline siblings destroyed in "layout" parents (`div`, `body`, ...); inline `label`/`output`/`slot` trimmed | 1 (by design upstream) | [#76](https://github.com/wilsonzlin/minify-html/issues/76), [#196](https://github.com/wilsonzlin/minify-html/issues/196), [#207](https://github.com/wilsonzlin/minify-html/issues/207) (closed), [#210](https://github.com/wilsonzlin/minify-html/issues/210) (closed) | whitespace |
| 9 | Enumerated attributes treated as boolean: `hidden="until-found"`, `crossorigin="use-credentials"`, `capture="user"` lose their value | 1 | [#292](https://github.com/wilsonzlin/minify-html/issues/292) | attributes |
| 10 | `value=""` removed on radio/checkbox, submit/reset and `progress`, where absence means something else | 1 | [#194](https://github.com/wilsonzlin/minify-html/issues/194) | attributes |
| 11 | `target="_self"` / `target=""` removed although a `<base target>` changes the default | 1 | [#218](https://github.com/wilsonzlin/minify-html/issues/218) | attributes |
| 12 | Other meaningful empty or "default" attributes removed: `script src=""`, `iframe srcdoc=""`, `lang=""`, `title=""`, `formaction=""`, `pattern=""`, `referrerpolicy` | 1 | no upstream issue | attributes |
| 13 | MathML is not a foreign namespace: `<mi/>`, `<mspace/>` self-closing ignored, `</math>` dropped | 1 | [#181](https://github.com/wilsonzlin/minify-html/issues/181), [#192](https://github.com/wilsonzlin/minify-html/issues/192) | parser |
| 14 | SVG camelCase element rules never match (`textPath`, `foreignObject`, ...) and `foreignObject` content is never switched back to HTML | 1 | no upstream issue | whitespace, namespaces |
| 15 | Duplicate attributes: last one wins, browsers keep the first | 1 | no upstream issue | parser |
| 16 | Stray `</p>` and `</br>` are dropped; browsers turn them into `<p></p>` and `<br>` | 1 | [#86](https://github.com/wilsonzlin/minify-html/issues/86) (closed), [#188](https://github.com/wilsonzlin/minify-html/issues/188) | parser |
| 17 | With `keep_comments`, optional-tag omission ignores an adjacent comment, moving the comment into another element | 1 | [#102](https://github.com/wilsonzlin/minify-html/issues/102), related [#72](https://github.com/wilsonzlin/minify-html/issues/72) | tag omission |
| 18 | `<script>`/`<style>` type handling: `type` removed while `language` is set; `language=vbscript` minified as JS; non-CSS `<style type>` minified as CSS; case/whitespace variants of JS types not minified | 1 (and 3) | no upstream issue | JS/CSS handoff |
| 19 | Raw-text elements `xmp`, `iframe`, `noembed`, `noframes` parsed as markup: entities decoded, whitespace collapsed | 1 (obsolete elements) | no upstream issue | parser |
| 20 | Stack overflow (SIGSEGV) on deeply nested input, about 11k levels with an 8 MiB stack | 2 | [#159](https://github.com/wilsonzlin/minify-html/issues/159), [#108](https://github.com/wilsonzlin/minify-html/issues/108) (closed) | parser, minifier |
| 21 | JSON `<script>` bodies (`application/ld+json`, `importmap`, `speculationrules`) passed through untouched | 3 | [#291](https://github.com/wilsonzlin/minify-html/issues/291) | JS handoff |
| 22 | Whitespace between comments is kept (`<p><!----> <!---->` keeps spaces) | 3 | [#72](https://github.com/wilsonzlin/minify-html/issues/72) | whitespace |
| 23 | Whitespace is not collapsed across inline element boundaries (`<i> x </i> y`) | 3 | [#80](https://github.com/wilsonzlin/minify-html/issues/80) | whitespace |

## 1. End tag that matches an ancestor is dropped

Upstream: [#115](https://github.com/wilsonzlin/minify-html/issues/115), [#281](https://github.com/wilsonzlin/minify-html/issues/281), [#158](https://github.com/wilsonzlin/minify-html/issues/158) (closed as "the parser ignores closing tags"), the corruption described in [#257](https://github.com/wilsonzlin/minify-html/issues/257), and the dropped `</math>` in [#192](https://github.com/wilsonzlin/minify-html/issues/192). Still reproduces in 0.18.1.

Repro: `<div><x-a>a</div><p>b</p>` with `keep_closing_tags`. Also `<div class=grid><div class=content><frog><p>frog1</p></div><div class=sidebar>frog 2</div></div>` (default cfg) and `<div><esi:include src="/a" /><span>after</span></div><p>next</p>`.

Actual: `<div><x-a>a<p>b</p>`; `<div class=grid><div class=content><frog><p>frog1<div class=sidebar>frog 2</div>`; `<div><esi:include src=/a><span>after</span><p>next`. In every case the following sibling becomes a child of the unclosed element (html5lib confirms: `.sidebar` ends up inside `<frog>`, `<p>next` inside `<esi:include>`).

Expected: `<div><x-a>a</div><p>b</p>` etc. Per the "in body" insertion mode, `</div>` generates implied end tags and pops the stack up to the `div`, and "any other end tag" walks the stack of open elements and pops up to the matching element unless a special element is in the way. Browsers therefore close `x-a`/`frog`/`esi:include` implicitly. `</template>` likewise pops everything up to the `template`.

Suspected cause: `parse_content` in `minify-html/src/parse/content.rs` (lines 213-226). A closing tag is only accepted if it matches `parent`, or matches `grandparent` and `can_omit_as_last_node(grandparent, parent)` holds. Anything else becomes `IgnoredTag` and is discarded; there is no stack walk, so the element stays open until EOF. The self-closing `/` on non-void HTML elements (correctly ignored) is the usual trigger.

Test cases:
```rust
(r##"<div><x-a>a</div><p>b</p>"##, &["keep_closing_tags"], r##"<div><x-a>a</div><p>b</p>"##),
(r##"<div class=grid><div class=content><frog><p>frog1</p></div><div class=sidebar>frog 2</div></div>"##, &[], r##"<div class=grid><div class=content><frog><p>frog1</p></div><div class=sidebar>frog 2</div></div>"##),
(r##"<div><esi:include src="/a" /><span>after</span></div><p>next</p>"##, &[], r##"<div><esi:include src=/a><span>after</span></div><p>next"##),
(r##"<template><icon name=info /></template><template><h3>N</h3></template>"##, &["keep_closing_tags"], r##"<template><icon name=info></template><template><h3>N</h3></template>"##),
```

## 2. JS output can re-enter the script double-escaped state; SVG scripts handled as raw text

Upstream: [#32](https://github.com/wilsonzlin/minify-html/issues/32) (closed after `</script` escaping was added; the `<!--` variant was never covered). No issue for the SVG case.

Repro A: `<script>var s = "\x3C!-- <script>"; f();</script><p>after</p>` with `minify_js`.

Actual A: ``<script>var s=`<!-- <script>`;f();</script><p>after``. html5lib: the script text runs to EOF, the rest of the document is swallowed.

Repro B: `<svg><script>var s = "\x3Cg>x";</script></svg><p>after</p>` with `minify_js`.

Actual B: ``<svg><script>var s=`<g>x`;</script></svg><p>after``, which creates a real `<svg:g>` element inside the script. Likewise `"\u0026amp;"` is emitted as `&amp;`, which the browser decodes to `&`, changing the string value.

Expected: script text that the HTML tokenizer reads back unchanged. In script data, `<!--` followed by `<script` enters the "script data double escaped" state, where `</script>` no longer ends the element; the input avoided that with `\x3C`. Inside `<svg>` a `script` element is foreign content: tags and character references are live, so `<` and `&` emitted by a JS minifier change the tree.

Suspected cause: `minify_js` in `minify-html/src/minify/js.rs` appends the engine output verbatim and relies on the engine to escape `</script`; nothing escapes `<!--` or `<script`. `parse_element` in `minify-html/src/parse/element.rs` (line 174) matches `(_, b"script")` for every namespace, so SVG scripts are parsed as raw text and sent to the JS engine.

Test cases:
```rust
// property: the minified script text must not contain "<!--", "<script" or "</script" (ASCII case-insensitive),
// and "<p>after" must still follow "</script>" as markup
(r##"<script>var s = "\x3C!-- <script>"; f();</script><p>after</p>"##, &["minify_js"], /* property */),
// SVG script: do not minify (or re-escape '<' and '&'); passthrough shown
(r##"<svg><script>var s = "\x3Cg>x";</script></svg><p>after</p>"##, &["minify_js"], r##"<svg><script>var s = "\x3Cg>x";</script></svg><p>after"##),
```

## 3. CSS output can contain `</style`

Upstream: no upstream issue.

Repro: `<style>a::after{content:"<\/style><p>x"}</style>` with `minify_css` (also `content:"\3c/style>"`).

Actual: `<style>a:after{content:"</style><p>x"}</style>`. html5lib: the style ends at the first `</style>`, `<p>x"}` becomes body content.

Expected: any output whose style text contains no `</style` (ASCII case-insensitive), e.g. keep `<\/style>`. `</style` ends a raw-text element regardless of CSS string quoting.

Suspected cause: `minify_css` in `minify-html/src/minify/css.rs` writes the lightningcss result as-is (the engine unescapes `\/` and `\3c`). SVG `<style>` is foreign content and has the same exposure as SVG `<script>` (bug 2).

Test case:
```rust
// property: the style text must not contain "</style" (ASCII case-insensitive)
(r##"<style>a::after{content:"<\/style><p>x"}</style>"##, &["minify_css"], /* property */),
```

## 4. Empty `sandbox` removed from `<iframe>`

Upstream: [#269](https://github.com/wilsonzlin/minify-html/issues/269). Still reproduces.

Repro: `<iframe sandbox=""></iframe>` (also bare `<iframe sandbox></iframe>`), default cfg.

Actual: `<iframe></iframe>`.

Expected: `<iframe sandbox></iframe>`. An empty `sandbox` applies every restriction; no `sandbox` applies none. This is a security regression.

Suspected cause: `minify-html-common/html-data_2023013104.0.0.json` marks `iframe@sandbox` as `redundantIfEmpty`; `minify_attr` (`minify-html/src/minify/attr.rs` line 431) then returns `AttrMinified::Redundant`.

Test case:
```rust
(r##"<iframe sandbox=""></iframe>"##, &[], r##"<iframe sandbox></iframe>"##),
```

## 5. `</p>` omitted where the parent's end tag cannot close it

Upstream: no upstream issue (it produces the same symptom as #115).

Repro: `<div><my-el><p>x</p></my-el><span>y</span></div>`; `<div><span><p>x</p></span>y</div>`; `<svg><foreignObject><p>a</p></foreignObject></svg><p>b</p>` (default cfg).

Actual: `<div><my-el><p>x</my-el><span>y</span></div>` (the `span` ends up inside the `p`); `<div><span><p>x</span>y</div>` (`y` moves into the `p`); `<svg><foreignobject><p>a</foreignobject></svg><p>b` (the second `p` moves into the `foreignObject`).

Expected: keep `</p>`: `<div><my-el><p>x</p></my-el><span>y</span></div>` etc. The omission rule excludes autonomous custom elements explicitly, and in the parser an end tag like `</span>` or `</my-el>` reaching a current `p` (a special element) is ignored, so the `p` stays open. Only parents whose end tag generates implied end tags (`div`, `section`, `li`, `td`, `body`, ...) close a `p`.

Suspected cause: `P_CLOSING_TAG_OMISSION_RULE` in `minify-html-common/src/spec/tag/omission.rs` (lines 84-130) is a denylist (`a`, `audio`, `del`, `ins`, `map`, `noscript`, `video`) consumed by `can_omit_as_last_node`; it should be an allowlist of parents whose end tag closes `p`, and never apply to custom/unknown or foreign parents. Used from `minify_element` (`minify-html/src/minify/element.rs` lines 63-65).

Test cases:
```rust
(r##"<div><my-el><p>x</p></my-el><span>y</span></div>"##, &[], r##"<div><my-el><p>x</p></my-el><span>y</span></div>"##),
(r##"<div><span><p>x</p></span>y</div>"##, &[], r##"<div><span><p>x</p></span>y</div>"##),
(r##"<svg><foreignObject><p>a</p></foreignObject></svg><p>b</p>"##, &[], r##"<svg><foreignobject><p>a</p></foreignobject></svg><p>b"##),
```

## 6. Template syntax inside tags is scrambled

Upstream: [#183](https://github.com/wilsonzlin/minify-html/issues/183), [#232](https://github.com/wilsonzlin/minify-html/issues/232), [#290](https://github.com/wilsonzlin/minify-html/issues/290), [#198](https://github.com/wilsonzlin/minify-html/issues/198), [#280](https://github.com/wilsonzlin/minify-html/issues/280), [#171](https://github.com/wilsonzlin/minify-html/issues/171), the unquoting part of [#233](https://github.com/wilsonzlin/minify-html/issues/233). Open PR [#277](https://github.com/wilsonzlin/minify-html/pull/277) tries to read a template block as one attribute name; it does not stop the attribute sort, does not handle quotes inside template tags (#290) and still unquotes templated values. Still reproduces.

Repro and actual (cfg `preserve_brace_template_syntax`, or `preserve_chevron_percent_template_syntax` for `<% %>`):
- `<body class="{% block body_class %}{% endblock %}" {% block body_attrs %}{% endblock %}></body>` gives `<body class="{% block body_class %}{% endblock %}" %} %}{% block body_attrs endblock {%>`.
- `<link rel="stylesheet" href="{% static "css/b.css" %}"/>` gives `<link href="{% static " %}" b.css" css rel=stylesheet>` (same without the option).
- `<ul class="l" {{#if oob}}hx-swap-oob="true"{{/if}}><li>a</li></ul>` gives `<ul class=l if}} oob}}hx-swap-oob=true {{ {{#if><li>a</ul>`.
- `<div title="{{v}}"></div>` gives `<div title={{v}}></div>`, which breaks once `v` renders with a space.
- `<select><option value="first" <% if c {%>selected<% }%>>First</option></select>` gives `<select><option <% c if value=first {%>selected<% }%>>First</select>`.

Expected: template spans inside a tag are copied byte for byte and in source order; quoted attribute values containing template syntax keep their quotes and are not cut at quotes inside the template delimiters (see test cases). The option's contract is that template code is "piped through untouched"; the output is no longer a valid template.

Suspected cause: `parse_tag` in `minify-html/src/parse/element.rs` (lines 70-131) knows nothing about template delimiters (only `parse_content` does, `minify-html/src/parse/content.rs` lines 249-266), so `{%`, `block`, ... become attribute names; `minify_element` (`minify-html/src/minify/element.rs` lines 55-57) then sorts attributes alphabetically, and `minify_attr` picks the unquoted form.

Test cases:
```rust
(r##"<body class="{% block body_class %}{% endblock %}" {% block body_attrs %}{% endblock %}></body>"##, &["preserve_brace_template_syntax"], r##"<body class="{% block body_class %}{% endblock %}" {% block body_attrs %}{% endblock %}>"##),
(r##"<link rel="stylesheet" href="{% static "css/b.css" %}"/>"##, &["preserve_brace_template_syntax"], r##"<link href="{% static "css/b.css" %}" rel=stylesheet>"##),
(r##"<ul class="l" {{#if oob}}hx-swap-oob="true"{{/if}}><li>a</li></ul>"##, &["preserve_brace_template_syntax"], r##"<ul class=l {{#if oob}}hx-swap-oob="true"{{/if}}><li>a</ul>"##),
(r##"<div title="{{v}}"></div>"##, &["preserve_brace_template_syntax"], r##"<div title="{{v}}"></div>"##),
(r##"<select><option value="first" <% if c {%>selected<% }%>>First</option></select>"##, &["preserve_chevron_percent_template_syntax"], r##"<select><option value=first <% if c {%>selected<% }%>>First</select>"##),
```

## 7. `<` followed by a digit, `-` or `:` starts a tag; tag names are truncated

Upstream: [#193](https://github.com/wilsonzlin/minify-html/issues/193) (closed without a fix). Still reproduces.

Repro: `<a><- H</a>`; `<p>1<2 and 3>2</p>`; `<my_el>x</my_el>` (default cfg).

Actual: `<a><- a h<>`; `<p>1<2 3 and>2` (the text is reordered); `<my _el>x</my>` (element renamed, bogus attribute `_el`).

Expected: `<a>&lt;- H</a>`; `<p>1&lt;2 and 3>2`; `<my_el>x</my_el>`. In the tokenizer's tag open state only an ASCII alpha starts a tag name (anything else emits `<` as text), and the tag name state consumes everything up to whitespace, `/` or `>`.

Suspected cause: `build_content_type_matcher` in `minify-html/src/parse/content.rs` (lines 98-103) treats `<` plus any `TAG_NAME_CHAR` as an opening tag, and `parse_tag_name` (`minify-html/src/parse/element.rs` line 33) stops at the first non-`TAG_NAME_CHAR`; `TAG_NAME_CHAR` is `[A-Za-z0-9:-]` (`minify-html-common/build.rs` line 317).

Test cases:
```rust
(r##"<a><- H</a>"##, &[], r##"<a>&lt;- H</a>"##),
(r##"<p>1<2 and 3>2</p>"##, &[], r##"<p>1&lt;2 and 3>2"##),
(r##"<my_el>x</my_el>"##, &[], r##"<my_el>x</my_el>"##),
```

## 8. Inter-element whitespace destroyed in "layout" parents; inline content elements trimmed

Upstream: [#76](https://github.com/wilsonzlin/minify-html/issues/76), [#196](https://github.com/wilsonzlin/minify-html/issues/196), [#207](https://github.com/wilsonzlin/minify-html/issues/207) and [#210](https://github.com/wilsonzlin/minify-html/issues/210) (both closed as intended). Upstream documents this as an assumption (README "Whitespace"); it still changes rendering of valid HTML.

Repro: `<div><span>a</span> <b>b</b></div>`; `<body>\n  <span>Hello</span>\n  <span>World</span>\n</body>`; `<p>Hi<label> there</label>!</p>`; `<p>Sum:<output> 42 </output>units</p>` (default cfg).

Actual: `<div><span>a</span><b>b</b></div>` ("ab" instead of "a b"); `<body><span>Hello</span><span>World</span>`; `<p>Hi<label>there</label>!` ("Hithere!"); `<p>Sum:<output>42</output>units`.

Expected: `<div><span>a</span> <b>b</b></div>`; `<p>Hi<label> there</label>!`. With `white-space: normal`, a run of whitespace between two inline boxes renders as one space; only whitespace adjacent to block boundaries may be dropped. `div` content is flow content, so inline children are valid there; `label`, `output` and `slot` are inline, so trimming inside them changes the text next to them.

Suspected cause: `get_whitespace_minification_for_tag` / `HTML_TAG_WHITESPACE_MINIFICATION` in `minify-html-common/src/spec/tag/whitespace.rs` (lines 61-175) applies `destroy_whole` to every whitespace-only text node in `LAYOUT` parents and `trim` to `CONTENT_FIRST` tags such as `label`, `output`, `slot`; executed in `minify_content` (`minify-html/src/minify/content.rs` lines 96-125). A safe rule: drop a whitespace-only node only if a neighbour is block-level (or missing), and never trim inside inline elements.

Test cases:
```rust
(r##"<div><span>a</span> <b>b</b></div>"##, &[], r##"<div><span>a</span> <b>b</b></div>"##),
(r##"<p>Hi<label> there</label>!</p>"##, &[], r##"<p>Hi<label> there</label>!"##),
```

## 9. Enumerated attributes collapsed to a bare boolean

Upstream: [#292](https://github.com/wilsonzlin/minify-html/issues/292). Still reproduces; the `crossorigin` and `capture` cases have no upstream issue.

Repro: `<p hidden="until-found" id=a>x</p>`; `<script src=a.js crossorigin="use-credentials"></script>`; `<input type=file capture="user">` (default cfg).

Actual: `<p hidden id=a>x`; `<script crossorigin src=a.js></script>`; `<input capture type=file>`.

Expected: `<p hidden=until-found id=a>x`; `<script crossorigin=use-credentials src=a.js></script>`; `<input capture=user type=file>`. `hidden` has two states (hidden, until-found); `crossorigin` is enumerated (empty means anonymous, so `use-credentials` collapsing to bare drops credentials); `capture` selects user/environment camera.

Suspected cause: html-data marks `hidden`, `crossorigin` and `input@capture` as `boolean`, and `minify_attr` (`minify-html/src/minify/attr.rs` lines 440-442) drops the value of any boolean attribute. Only drop a value that is empty or equals the attribute name (ASCII case-insensitive), and do not treat enumerated attributes as boolean.

Test cases:
```rust
(r##"<p hidden="until-found" id=a>x</p>"##, &[], r##"<p hidden=until-found id=a>x"##),
(r##"<script src=a.js crossorigin="use-credentials"></script>"##, &[], r##"<script crossorigin=use-credentials src=a.js></script>"##),
(r##"<input type=file capture="user">"##, &[], r##"<input capture=user type=file>"##),
```

## 10. `value=""` removed where absence means something else

Upstream: [#194](https://github.com/wilsonzlin/minify-html/issues/194). Still reproduces; submit/reset and `progress` have no upstream issue.

Repro: `<input type="radio" name=r value="">`; `<input type=submit value="">`; `<progress value="" max=10></progress>` (default cfg).

Actual: `<input name=r type=radio>`; `<input type=submit>`; `<progress max=10></progress>`.

Expected: `<input name=r type=radio value>`; `<input type=submit value>`; `<progress max=10 value></progress>`. A radio/checkbox without `value` submits `on`; a submit/reset button without `value` shows the default label ("Submit"/"Reset") instead of an empty one; a `progress` without `value` is indeterminate.

Suspected cause: `input@value` and `progress@value` are `redundantIfEmpty` in html-data; `minify_attr` (`minify-html/src/minify/attr.rs` line 431) removes them without looking at `type`.

Test cases:
```rust
(r##"<input type="radio" name=r value="">"##, &[], r##"<input name=r type=radio value>"##),
(r##"<input type=submit value="">"##, &[], r##"<input type=submit value>"##),
(r##"<progress value="" max=10></progress>"##, &[], r##"<progress max=10 value></progress>"##),
```

## 11. `target` removed although `<base target>` changes the default

Upstream: [#218](https://github.com/wilsonzlin/minify-html/issues/218). Still reproduces.

Repro: `<base target="_parent"><a href="/x" target="_self">x</a>`; `<base target=_blank><form target=""></form>` (default cfg).

Actual: `<base target=_parent><a href=/x>x</a>`; `<base target=_blank><form></form>`.

Expected: `<base target=_parent><a href=/x target=_self>x</a>`; `<base target=_blank><form target></form>`. "Get an element's target" uses the element's own `target` if present and only otherwise the first `<base target>` in the document (which may appear anywhere in tree order, so a single pass cannot prove it absent).

Suspected cause: html-data gives `a@target` and `form@target` a `defaultValue` of `_self`, and `form/area/base@target` `redundantIfEmpty`; applied in `minify_attr` (`minify-html/src/minify/attr.rs` lines 430-438).

Test cases:
```rust
(r##"<base target="_parent"><a href="/x" target="_self">x</a>"##, &[], r##"<base target=_parent><a href=/x target=_self>x</a>"##),
(r##"<base target=_blank><form target=""></form>"##, &[], r##"<base target=_blank><form target></form>"##),
```

## 12. Other meaningful empty or "default" attributes removed

Upstream: no upstream issue (found by auditing the `redundantIfEmpty`/`defaultValue` entries in `minify-html-common/html-data_2023013104.0.0.json`). All verified in 0.18.1.

| Input | Actual | Why it changes behaviour |
|-------|--------|--------------------------|
| `<script src="">alert(1)</script>` | `<script>alert(1)</script>` | `src` present (even empty) means the inline text is never run; removing it executes the inline code |
| `<iframe srcdoc="" src="/page"></iframe>` | `<iframe src=/page></iframe>` | a present `srcdoc` wins over `src`; removing it loads `/page` |
| `<html lang=en><p lang="">x</p>` | `<html lang=en><p>x` | `lang=""` means "unknown language"; absent inherits `en` |
| `<div title="tip"><span title="">x</span></div>` | `<div title=tip><span>x</span></div>` | `title=""` stops tooltip inheritance |
| `<form action=/x><button formaction="">go</button></form>` | `<form action=/x><button>go</button></form>` | empty `formaction` submits to the document URL, absent uses `/x` |
| `<input pattern="">` | `<input>` | `pattern=""` only accepts an empty value |
| `<img src=a.png referrerpolicy="no-referrer-when-downgrade">` | `<img src=a.png>` | the platform default is now `strict-origin-when-cross-origin`, and an explicit value also overrides `<meta name=referrer>` |

Expected: keep the attribute (empty attributes as bare names). Suspected cause: the html-data table (`redundantIfEmpty` for `script@src`, `iframe@srcdoc`, `*@lang`, `*@title`, `button/input@formaction`, `input@pattern`; stale `defaultValue` for `img/iframe@referrerpolicy`), applied in `minify_attr` (`minify-html/src/minify/attr.rs` lines 430-438). For the port: only remove an attribute when its absence is provably identical in every context; treat the table as an allowlist that needs a justification per entry.

Test cases:
```rust
(r##"<script src="">alert(1)</script>"##, &[], r##"<script src>alert(1)</script>"##),
(r##"<iframe srcdoc="" src="/page"></iframe>"##, &[], r##"<iframe src=/page srcdoc></iframe>"##),
(r##"<html lang=en><p lang="">x</p>"##, &[], r##"<html lang=en><p lang>x"##),
(r##"<div title="tip"><span title="">x</span></div>"##, &[], r##"<div title=tip><span title>x</span></div>"##),
(r##"<form action=/x><button formaction="">go</button></form>"##, &[], r##"<form action=/x><button formaction>go</button></form>"##),
(r##"<input pattern="">"##, &[], r##"<input pattern>"##),
(r##"<img src=a.png referrerpolicy="no-referrer-when-downgrade">"##, &[], r##"<img referrerpolicy=no-referrer-when-downgrade src=a.png>"##),
```

## 13. MathML is not treated as foreign content

Upstream: [#181](https://github.com/wilsonzlin/minify-html/issues/181), MathML part of [#192](https://github.com/wilsonzlin/minify-html/issues/192). Still reproduces. (The HTML part of #192, `<span/>`, is browser-equivalent: `/` is ignored on HTML elements.)

Repro: `<math><mi>A</mi><mi/><mi>B</mi></math><p>after</p>`; `<math><mrow><mspace width="2em"/></mrow><mi>x</mi></math>` (default cfg).

Actual: `<math><mi>A</mi><mi><mi>B</mi><p>after` (`</math>` dropped too, bug 1; the `p` ends up inside an `mi`); `<math><mrow><mspace width=2em><mi>x</mi>`.

Expected: `<math><mi>A</mi><mi/><mi>B</mi></math><p>after`; `<math><mrow><mspace width=2em /></mrow><mi>x</mi></math>`. In foreign content the self-closing flag is acknowledged for MathML elements just like SVG.

Suspected cause: `Namespace` in `minify-html-common/src/spec/tag/ns.rs` only has `Html` and `Svg`; `parse_element` (`minify-html/src/parse/element.rs` lines 141-158) only switches namespace on `svg`, so self-closing is honoured for SVG only.

Test cases:
```rust
(r##"<math><mi>A</mi><mi/><mi>B</mi></math><p>after</p>"##, &[], r##"<math><mi>A</mi><mi/><mi>B</mi></math><p>after"##),
(r##"<math><mrow><mspace width="2em"/></mrow><mi>x</mi></math>"##, &[], r##"<math><mrow><mspace width=2em /></mrow><mi>x</mi></math>"##),
```

## 14. SVG camelCase element rules never match; `foreignObject` content stays in SVG mode

Upstream: no upstream issue.

Repro: `<svg><text><textPath href="#p"><tspan>a</tspan> <tspan>b</tspan></textPath></text></svg>`; `<svg><foreignObject><p><span>a</span> <span>b</span></p></foreignObject></svg>` (default cfg).

Actual: `<svg><text><textpath href=#p><tspan>a</tspan><tspan>b</tspan></textpath></text></svg>`; `<svg><foreignobject><p><span>a</span><span>b</span></foreignobject></svg>`. Both render "ab" instead of "a b".

Expected: `<svg><text><textpath href=#p><tspan>a</tspan> <tspan>b</tspan></textpath></text></svg>`; `<svg><foreignobject><p><span>a</span> <span>b</span></p></foreignobject></svg>`. `textPath` is a text-content (formatting) element; `foreignObject` is an HTML integration point whose children are HTML elements with HTML whitespace rules (and the `</p>` must stay, bug 5). Lowercase output names are fine: the parser re-adjusts SVG tag case.

Suspected cause: `parse_tag_name` lowercases names (`minify-html/src/parse/element.rs` line 34) but `SVG_TAG_WHITESPACE_MINIFICATION` (`minify-html-common/src/spec/tag/whitespace.rs` lines 177-275) is keyed by camelCase (`textPath`, `foreignObject`, `clipPath`, `linearGradient`, ...), so lookups fall back to `DEFAULT_SVG` (destroy whitespace). The namespace never switches back to `Html` below `foreignObject` (`parse_element` lines 141-146, `minify_element` lines 109-116).

Test cases:
```rust
(r##"<svg><text><textPath href="#p"><tspan>a</tspan> <tspan>b</tspan></textPath></text></svg>"##, &[], r##"<svg><text><textpath href=#p><tspan>a</tspan> <tspan>b</tspan></textpath></text></svg>"##),
(r##"<svg><foreignObject><p><span>a</span> <span>b</span></p></foreignObject></svg>"##, &[], r##"<svg><foreignobject><p><span>a</span> <span>b</span></p></foreignobject></svg>"##),
```

## 15. Duplicate attributes: last wins

Upstream: no upstream issue.

Repro: `<a href="/first" href="/second">x</a>` (default cfg).

Actual: `<a href=/second>x</a>`.

Expected: `<a href=/first>x</a>`. The tokenizer drops a repeated attribute and keeps the first.

Suspected cause: `parse_tag` in `minify-html/src/parse/element.rs` line 124, `attributes.insert(attr_name, attr_value)` overwrites; it should skip names already present.

Test case:
```rust
(r##"<a href="/first" href="/second">x</a>"##, &[], r##"<a href=/first>x</a>"##),
```

## 16. Stray `</p>` and `</br>` dropped

Upstream: [#86](https://github.com/wilsonzlin/minify-html/issues/86) (closed; the behaviour changed from "reinterpret as opening tag" to "drop", still wrong), [#188](https://github.com/wilsonzlin/minify-html/issues/188) (filed against the onepass crate; the main crate shows this bug instead of an error). `</br>` has no upstream issue.

Repro: `A <a href=https://e.com>nice </p>example</a> is here!`; `<p><dl></dl></p>`; `<p>a</br>b</p>` (default cfg).

Actual: `A <a href=https://e.com>nice example</a> is here!`; `<p><dl></dl>`; `<p>ab`.

Expected: `A <a href=https://e.com>nice </p>example</a> is here!` (an empty block `p` breaks the line); `<p><dl></dl></p>`; `<p>a<br>b`. A `</p>` with no `p` in button scope inserts an empty `p` element; `</br>` is handled as a `<br>` start tag.

Suspected cause: `parse_content` (`minify-html/src/parse/content.rs` lines 220-225) turns both into `IgnoredTag`: `</br>` hits the `VOID_TAGS` branch, an unmatched `</p>` the mismatch branch.

Test cases:
```rust
(r##"A <a href=https://e.com>nice </p>example</a> is here!"##, &[], r##"A <a href=https://e.com>nice </p>example</a> is here!"##),
(r##"<p><dl></dl></p>"##, &[], r##"<p><dl></dl></p>"##),
(r##"<p>a</br>b</p>"##, &[], r##"<p>a<br>b"##),
```

## 17. Optional-tag omission moves adjacent comments

Upstream: [#102](https://github.com/wilsonzlin/minify-html/issues/102) ("Investigate closing `</head>` tag omission", no body); related to the comment handling in [#72](https://github.com/wilsonzlin/minify-html/issues/72).

Repro (cfg `keep_comments`): `<ul><li>a</li><!--c--><li>b</li></ul>`; `<html><head><title>a</title></head><!--x--><body>b`; also `<div><p>a</p><!--c--><p>b</p></div>`, `<html><body>x</body><!--c--></html>`, `<html><!--c--><head>...`.

Actual: `<ul><li>a<!--c--><li>b</ul>`; `<title>a</title><!--x--><body>b`. html5lib: the comment moves into the previous `li`/`p`/`head`/`body`, or out of `html`.

Expected: `<ul><li>a</li><!--c--><li>b</ul>`; `<title>a</title></head><!--x--><body>b`. The omission rules say "immediately followed by" an element, and the `html`/`head`/`body` rules explicitly forbid omission next to a comment. Comment position matters for SSR hydration markers (`<!--[-->`), Knockout containerless bindings, SSI/ESI processors.

Suspected cause: `minify_content` (`minify-html/src/minify/content.rs` lines 74-125) only tracks text and element nodes when computing `next_sibling_element_name` and `is_last_child_text_or_element_node`, so comments and bangs are invisible to `can_omit_as_before`/`can_omit_as_last_node`; the opening-tag omission in `minify_element` (lines 60-62) has the same blind spot.

Test cases:
```rust
(r##"<ul><li>a</li><!--c--><li>b</li></ul>"##, &["keep_comments"], r##"<ul><li>a</li><!--c--><li>b</ul>"##),
(r##"<html><head><title>a</title></head><!--x--><body>b"##, &["keep_comments"], r##"<title>a</title></head><!--x--><body>b"##),
```

## 18. `<script>` and `<style>` type handling

Upstream: no upstream issue. Related open request [#291](https://github.com/wilsonzlin/minify-html/issues/291) touches the same classifier (bug 21).

Repro and actual:
- `<script type="text/javascript" language="vbscript">x = 1</script>` (default) gives `<script language=vbscript>x = 1</script>`: with `type` gone the `language` attribute decides, the type becomes `text/vbscript` and the script no longer runs. Severity 1.
- `<script language="vbscript">  x  =  1  </script>` (`minify_js`) gives `<script language=vbscript>x=1;</script>`: a data block is rewritten by the JS minifier. Severity 1.
- `<style type="text/less">@c: red;\na { color: @c }</style>` (`minify_css`) gives `<style type=text/less>@c : red;a{color:@c}</style>`: a non-CSS style block is rewritten by the CSS minifier. Severity 1.
- `<script type="TEXT/JAVASCRIPT">  var  a = 1 ;  </script>` (`minify_js`) gives `<script>  var  a = 1 ;  </script>`: the `type` is recognised as JS when removed but the body is classified as data and not minified (same for `type="Module"`, `type=""`, `type=" text/javascript "`). Severity 3.

Expected: classify exactly like "prepare the script element": an empty or missing `type` (with no `language`, or an empty one) is JS; otherwise strip whitespace and do an ASCII case-insensitive JavaScript MIME type essence match (`module` also case-insensitive); with no `type` but a non-empty `language`, the type is `text/` + language. Never remove `type` while a `language` attribute is present. Only minify `<style>` when `type` is missing, empty, or `text/css` (case-insensitive).

Suspected cause: `parse_element` (`minify-html/src/parse/element.rs` lines 174-183) compares the raw `type` value case-sensitively, ignores `language`, and sends every `<style>` to the CSS path; `minify_attr` (`minify-html/src/minify/attr.rs` lines 426-438) lowercases and trims before its own JS check, so the two disagree.

Test cases:
```rust
(r##"<script type="text/javascript" language="vbscript">x = 1</script>"##, &[], r##"<script language=vbscript type=text/javascript>x = 1</script>"##),
(r##"<script language="vbscript">  x  =  1  </script>"##, &["minify_js"], r##"<script language=vbscript>  x  =  1  </script>"##),
("<style type=\"text/less\">@c: red;\na { color: @c }</style>", &["minify_css"], "<style type=text/less>@c: red;\na { color: @c }</style>"),
// property: body is handed to the JS minifier (output body shorter than the trimmed input body)
(r##"<script type="TEXT/JAVASCRIPT">  var  a = 1 ;  </script>"##, &["minify_js"], /* property */),
```

## 19. Raw-text elements parsed as markup

Upstream: no upstream issue. Low impact (`xmp`, `noembed`, `noframes` are obsolete; `iframe` fallback content is not rendered).

Repro: `<xmp>a &amp; b  c</xmp>` (default cfg); also `<noembed>a &amp; b</noembed>`, `<noframes>a &amp; <b>b</b></noframes>`.

Actual: `<xmp>a & b c</xmp>`, `<noembed>a & b</noembed>`, `<noframes>a & <b>b</b></noframes>`. The visible `xmp` text changes from "a &amp; b  c" (preformatted) to "a & b c".

Expected: `<xmp>a &amp; b  c</xmp>` (content copied verbatim). These elements are raw text: no character references, no tags, and `xmp` is rendered preformatted.

Suspected cause: `parse_element` (`minify-html/src/parse/element.rs` lines 173-187) only special-cases `script`, `style`, `textarea`, `title`; everything else goes through `parse_content`, which decodes entities and lets `minify_content` collapse whitespace.

Test case:
```rust
(r##"<xmp>a &amp; b  c</xmp>"##, &[], r##"<xmp>a &amp; b  c</xmp>"##),
```

## 20. Stack overflow on deep nesting

Upstream: [#159](https://github.com/wilsonzlin/minify-html/issues/159), [#108](https://github.com/wilsonzlin/minify-html/issues/108) (closed). Still reproduces.

Repro: `"<div>" * N + "x" + "</div>" * N` (also with `span`), default cfg, Python main thread with the default 8 MiB stack.

Actual: N = 10000 works; N = 12000, 14000, 16000, 20000, 50000 all crash the process with SIGSEGV (exit 139). Nothing is catchable from Python.

Expected: no crash at any depth; output equals the input here (no optional tags to drop).

Suspected cause: mutual recursion `parse_content` -> `parse_element` -> `parse_content` (`minify-html/src/parse/content.rs`, `minify-html/src/parse/element.rs`) and `minify_content` -> `minify_element` -> `minify_content` (`minify-html/src/minify/content.rs`, `minify-html/src/minify/element.rs`), one or more frames per nesting level with no depth limit. The port should use an explicit stack (or an iterative tree walk), not a depth cap that silently changes output.

Test case:
```rust
// (input, cfg, expected): no panic, no stack overflow
{ let n = 100_000; let s = format!("{}x{}", "<div>".repeat(n), "</div>".repeat(n)); (s.clone(), &[], s) }
```

## 21. JSON `<script>` bodies not minified

Upstream: [#291](https://github.com/wilsonzlin/minify-html/issues/291). Still reproduces.

Repro: `<script type="application/ld+json">\n{\n  "a": 1\n}\n</script>` with `minify_js`.

Actual: `<script type=application/ld+json>\n{\n  "a": 1\n}\n</script>` (byte for byte, not even trimmed).

Expected: `<script type=application/ld+json>{"a":1}</script>`. Strip whitespace outside strings only; never re-serialise (the issue documents re-serialisation turning escaped `<\/script>` into a live `</script>` and changing big integers). Applies to `application/json`, `application/ld+json`, `importmap`, `speculationrules`.

Suspected cause: `minify_content` (`minify-html/src/minify/content.rs` line 157) writes `ScriptOrStyleLang::Data` verbatim; `minify-html-common/src/spec/script.rs` only knows JS MIME types.

Test case:
```rust
("<script type=\"application/ld+json\">\n{\n  \"a\": 1\n}\n</script>", &["minify_js"], "<script type=application/ld+json>{\"a\":1}</script>"),
```

## 22. Whitespace between comments is kept

Upstream: [#72](https://github.com/wilsonzlin/minify-html/issues/72). Still reproduces.

Repro: `<p><!----> <!----> <!----> <!----> <!----> <!----> <!----></p>`, default cfg and `keep_comments`.

Actual: `<p>    ` (four spaces left); with `keep_comments`: `<p><!----><!----> <!----> <!----> <!----> <!----><!---->`.

Expected: `<p>`; with `keep_comments`: `<p><!----><!----><!----><!----><!----><!----><!---->`. Whitespace-only content of a `p` renders nothing.

Suspected cause: `minify_content` (`minify-html/src/minify/content.rs` line 73, a TODO) does not trim/collapse text across comment and bang nodes, and `parse_content` keeps the text pieces separated by comments.

Test cases:
```rust
(r##"<p><!----> <!----> <!----> <!----> <!----> <!----> <!----></p>"##, &[], r##"<p>"##),
(r##"<p><!----> <!----> <!----> <!----> <!----> <!----> <!----></p>"##, &["keep_comments"], r##"<p><!----><!----><!----><!----><!----><!----><!---->"##),
```

## 23. Whitespace not collapsed across inline element boundaries

Upstream: [#80](https://github.com/wilsonzlin/minify-html/issues/80). Still reproduces.

Repro: `<h1>  I  am <i>  italic  </i> and  <a href=x>  link  </a>  ! </h1>` (default cfg).

Actual: `<h1>I am <i> italic </i> and <a href=x> link </a> !</h1>`.

Expected: `<h1>I am <i>italic </i>and <a href=x>link </a>!</h1>`. CSS removes a space that follows another collapsible space even across inline element boundaries, so the rendering is identical (the DOM text differs, which is the point of the optimisation).

Suspected cause: `minify_content` (`minify-html/src/minify/content.rs` lines 96-111) collapses each text node in isolation and `FORMATTING` tags never trim; there is no "previous output ended in a space" state carried across siblings and into children.

Test case:
```rust
(r##"<h1>  I  am <i>  italic  </i> and  <a href=x>  link  </a>  ! </h1>"##, &[], r##"<h1>I am <i>italic </i>and <a href=x>link </a>!</h1>"##),
```

## Not reproducible in 0.18.1

- [#169](https://github.com/wilsonzlin/minify-html/issues/169): `&copy_s` in an attribute becomes `©_s`, but browsers decode it the same way (the legacy no-semicolon rule only blocks decoding before an alphanumeric or `=`); html5lib gives identical DOMs. Not a bug.
- [#182](https://github.com/wilsonzlin/minify-html/issues/182): default output is now `&lt;`; `&LT` without semicolon only appears with `allow_optimal_entities` (opt-in since 0.16).
- [#221](https://github.com/wilsonzlin/minify-html/issues/221): both the reduced and the full input finish instantly with every option on; the hang was in the previous JS engine.
- [#188](https://github.com/wilsonzlin/minify-html/issues/188) as filed (onepass `SyntaxError`): onepass is not being ported; the main crate shows bug 16 instead.
- [#32](https://github.com/wilsonzlin/minify-html/issues/32) as filed: `\u003c/script\u003e` now comes out as `<\/script>`; the `<!--` variant is bug 2.
- Closed HTML-core issues re-run and fixed: [#4](https://github.com/wilsonzlin/minify-html/issues/4), [#7](https://github.com/wilsonzlin/minify-html/issues/7), [#9](https://github.com/wilsonzlin/minify-html/issues/9), [#22](https://github.com/wilsonzlin/minify-html/issues/22), [#31](https://github.com/wilsonzlin/minify-html/issues/31), [#33](https://github.com/wilsonzlin/minify-html/issues/33), [#34](https://github.com/wilsonzlin/minify-html/issues/34), [#35](https://github.com/wilsonzlin/minify-html/issues/35), [#37](https://github.com/wilsonzlin/minify-html/issues/37), [#41](https://github.com/wilsonzlin/minify-html/issues/41), [#44](https://github.com/wilsonzlin/minify-html/issues/44), [#55](https://github.com/wilsonzlin/minify-html/issues/55), [#71](https://github.com/wilsonzlin/minify-html/issues/71), [#81](https://github.com/wilsonzlin/minify-html/issues/81), [#93](https://github.com/wilsonzlin/minify-html/issues/93), [#99](https://github.com/wilsonzlin/minify-html/issues/99), [#104](https://github.com/wilsonzlin/minify-html/issues/104), [#130](https://github.com/wilsonzlin/minify-html/issues/130), [#155](https://github.com/wilsonzlin/minify-html/issues/155), [#164](https://github.com/wilsonzlin/minify-html/issues/164), [#199](https://github.com/wilsonzlin/minify-html/issues/199), [#264](https://github.com/wilsonzlin/minify-html/issues/264), [#271](https://github.com/wilsonzlin/minify-html/issues/271).

## Out of scope

- B, CSS engine internals (engine being replaced): [#170](https://github.com/wilsonzlin/minify-html/issues/170) (`background-image` to `background` shorthand), [#253](https://github.com/wilsonzlin/minify-html/issues/253) (engine options); closed #110, #121, #132, #154, #173, #243. The handoff problems are bugs 3 and 18.
- C, JS engine internals: [#285](https://github.com/wilsonzlin/minify-html/issues/285) (comments kept by oxc); closed #20, #114, #128, #177, #185, #197, #225, #228, #236, #237, #242, #250, #251. The handoff problems are bugs 2, 18 and 21.
- D, bindings and packaging: #30, #97, #107, #113, #135, #150, #168, #176, #178, #227, #244, #245, #255, #268, #273, #282, #287.
- E, features, questions, by design: #124 and #146 (onepass crate), #131 (HEEx `<.tag>`, browsers treat `<.` as text), #167, #175, #184, #208, #211, #219, #229, #233 (force-quote option; its template part is bug 6), #241 (`<head>` omission is valid; option exists), #246 (attribute names are lowercased by every HTML parser anyway), #257 and #281 (keeping `/>` on non-foreign elements is an XML/ESI feature; the structural damage is bug 1), #263, #265, #274 (Thymeleaf), #190 and #279 (and closed #69, #95, #152): removing default-valued attributes and normalising `class` is browser-equivalent but breaks attribute selectors (`[type=submit]`, `input[type=text]`) and SSR hydration; consider making that whole class of rewrites opt-in.

## Unclear

- Non-UTF-8 input ([#157](https://github.com/wilsonzlin/minify-html/issues/157), closed): `minify_css` (`minify-html/src/minify/css.rs` line 14) and the `style` attribute path (`minify-html/src/minify/attr.rs` line 404) call `from_utf8(..).expect(..)`, so the Rust API (`minify(&[u8], ..)`) panics on non-UTF-8 bytes inside `<style>` or `style=""` when `minify_css` is on. Not reproducible through Python: `minify()` only accepts `str` (bytes give `TypeError`, lone surrogates `UnicodeEncodeError` before Rust runs). The port's byte API should pass such content through unchanged instead of panicking; the JS path already falls back.
- Second comment on [#169](https://github.com/wilsonzlin/minify-html/issues/169) (a JS file with UTF-8 characters that "cannot be decoded"): no input given, could not reproduce.
- [#115](https://github.com/wilsonzlin/minify-html/issues/115) reporter's full Zola site: only the reduced snippet was tested (it reproduces as bug 1).
