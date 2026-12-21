use crate::cfg::Cfg;
use crate::common::tests::create_common_css_test_data;
use crate::common::tests::create_common_js_test_data;
use crate::common::tests::create_common_noncompliant_test_data;
use crate::common::tests::create_common_test_data;
use crate::minify;
use std::str::from_utf8;

pub fn eval_with_cfg(src: &[u8], expected: &[u8], cfg: &Cfg) {
  let min = minify(src, cfg);
  assert_eq!(from_utf8(&min).unwrap(), from_utf8(expected).unwrap(),);
}

pub fn eval_with_noncompliant(src: &[u8], expected: &[u8]) {
  let mut cfg = Cfg::new();
  cfg.enable_possibly_noncompliant();
  eval_with_cfg(src, expected, &cfg)
}

pub fn eval_with_js_min(src: &[u8], expected: &[u8]) {
  let mut cfg = Cfg::new();
  cfg.minify_js = true;
  eval_with_cfg(src, expected, &cfg);
}

pub fn eval_with_css_min(src: &[u8], expected: &[u8]) {
  let mut cfg = Cfg::new();
  cfg.minify_css = true;
  eval_with_cfg(src, expected, &cfg);
}

pub fn eval(src: &[u8], expected: &[u8]) {
  let mut cfg = Cfg::new();
  // Most common tests assume the following minifications aren't done.
  cfg.keep_html_and_head_opening_tags = true;
  cfg.allow_optimal_entities = true;
  eval_with_cfg(src, expected, &cfg);
}

// NOTE: This is different to `eval` as that enables `keep_html_and_head_opening_tags`.
fn eval_without_keep_html_head(src: &[u8], expected: &[u8]) {
  eval_with_cfg(src, expected, &Cfg::new());
}

#[test]
fn test_common() {
  for (a, b) in create_common_test_data() {
    eval(a, b);
  }
  for (a, b) in create_common_noncompliant_test_data() {
    eval_with_noncompliant(a, b);
  }
  for (a, b) in create_common_css_test_data() {
    eval_with_css_min(a, b);
  }
  for (a, b) in create_common_js_test_data() {
    eval_with_js_min(a, b);
  }
}

#[test]
fn test_keep_ssi_comments() {
  eval(b"<!--#include >", b"");
  let cfg = Cfg {
    keep_ssi_comments: true,
    ..Cfg::default()
  };
  eval_with_cfg(b"<!--#include >", b"<!--#include >", &cfg);
}

#[test]
fn test_attributes_at_their_default_stay() {
  // `input[type=text]`, `form[method=get]` and `[class]` selectors match them.
  // Case is kept: `getAttribute` returns it.
  eval(b"<input type=\"TExt\">", b"<input type=TExt>");
  eval(b"<form method=get class=\"\">", b"<form class method=get>");
  eval(
    b"<button type=submit></button>",
    b"<button type=submit></button>",
  );
  // Script and style never render.
  eval(
    b"<script type=\"text/javascript\">a</script>",
    b"<script>a</script>",
  );
  eval(
    b"<style type=text/css media=all>a{}</style>",
    b"<style>a{}</style>",
  );
}

#[test]
fn test_preserve_template_brace_syntax() {
  eval_with_js_min(
    b"<p> {{   hello    world! %}  {%}{#} echo '  </p><P><script>  let x = 1; //'  }} </p>",
    b"<p>{{ hello world! %} {%}{#} echo '<p><script>let x=1;",
  );
  let cfg = Cfg {
    preserve_brace_template_syntax: true,
    ..Cfg::default()
  };
  eval_with_cfg(
    b"<p> {{   hello    world! %}  {%}{#} echo '  </p><P><script>  let x = 1; //'  }} </p>",
    b"<p>{{   hello    world! %}  {%}{#} echo '  </p><P><script>  let x = 1; //'  }}",
    &cfg,
  );
  eval_with_cfg(
    b"<p> {%   hello    world! %}  {%}{#} echo '  </p><P><script>  let x = 1; //'  %} </p>",
    b"<p>{%   hello    world! %} {%}{#} echo '  </p><P><script>  let x = 1; //'  %}",
    &cfg,
  );
  eval_with_cfg(
    b"<p> {#   hello    world! #}  {#}{# echo '  </p><P><script>  let x = 1; //'  #} </p>",
    b"<p>{#   hello    world! #} {#}{# echo '  </p><P><script>  let x = 1; //'  #}",
    &cfg,
  );
}

#[test]
fn test_preserve_template_chevron_percent_syntax() {
  let cfg = Cfg {
    preserve_chevron_percent_template_syntax: true,
    ..Cfg::default()
  };
  eval_with_cfg(
    b"<p> <%   hello    world! #}  {#}{# echo '  </p><P><script>  let x = 1; //'  %> </p>",
    b"<p><%   hello    world! #}  {#}{# echo '  </p><P><script>  let x = 1; //'  %>",
    &cfg,
  );
}

#[test]
fn test_minification_of_doctype() {
  let mut cfg = Cfg::new();
  cfg.minify_doctype = true;
  eval_with_cfg(b"<!DOCTYPE html><div>", b"<!doctypehtml><div>", &cfg);
  eval_with_cfg(
    b"<!DOCTYPE html SYSTEM 'about:legacy-compat'><div>",
    b"<!doctypehtml SYSTEM 'about:legacy-compat'><div>",
    &cfg,
  );
}

#[test]
fn test_removal_of_empty_closing_tag() {
  eval(b"<body><p>1</><p>2</body>", b"<body><p>1<p>2");
}

#[test]
fn test_parsing_extra_head_tag() {
  // Extra `<head>` in `<label>` should be dropped, so whitespace around `<head>` should be joined and therefore trimmed due to `<label>` whitespace rules.
  eval(
    b"<html><head><meta><head><link><head><body><label>  <pre> </pre> <head>  </label>",
    b"<html><head><meta><link><body><label><pre> </pre></label>",
  );
  // Same as above except it's a `</head>`, which should get reinterpreted as a `<head>`.
  eval(
    b"<html><head><meta><head><link><head><body><label>  <pre> </pre> </head>  </label>",
    b"<html><head><meta><link><body><label><pre> </pre></label>",
  );
  // `<head>` gets implicitly closed by `<body>`, so any following `</head>` should be ignored. (They should be anyway, since `</head>` would not be a valid closing tag.)
  eval(
    b"<html><head><body><label> </head> </label>",
    // `<label>` is inline, so its whitespace-only content renders as a space.
    b"<html><head><body><label> </label>",
  );
}

#[test]
fn test_removal_of_html_and_head_opening_tags() {
  // Even though `<head>` is dropped, it's still parsed, so its content is still subject to `<head>` whitespace minification rules.
  eval_without_keep_html_head(
    b"<!DOCTYPE html><html><head>  <meta> <body>",
    b"<!doctype html><meta><body>",
  );
  // The tag should not be dropped if it has attributes.
  eval_without_keep_html_head(
    b"<!DOCTYPE html><html lang=en><head>  <meta> <body>",
    b"<!doctype html><html lang=en><meta><body>",
  );
  // The tag should be dropped if it has no attributes after minification.
  eval_without_keep_html_head(
    b"<!DOCTYPE html><html style='  '><head>  <meta> <body>",
    b"<!doctype html><html style><meta><body>",
  );
}

#[test]
fn test_unmatched_closing_tag() {
  // Browsers create an empty <p> for a stray </p> and treat </br> as <br>
  // (upstream dropped both). Every output here was checked in Chromium.
  eval(b"Hello</p>Goodbye", b"Hello<p></p>Goodbye");
  eval(b"Hello<br></br>Goodbye", b"Hello<br><br>Goodbye");
  eval(b"<div>Hello</p>Goodbye", b"<div>Hello<p></p>Goodbye");
  eval(b"<ul><li>a</p>", b"<ul><li>a<p>");
  eval(b"<ul><li><rt>a</p>", b"<ul><li><rt>a<p></p>");
  eval(
    b"<html><head><body><ul><li><rt>a</p>",
    b"<html><head><body><ul><li><rt>a<p></p>",
  );
  eval(b"<p><div>x</div></p>", b"<p><div>x</div><p>");
  // An end tag closes the open ancestor it names.
  eval(b"<div><span>a</div>b", b"<div><span>a</div>b");
  eval(b"<p><span>a<div>b</div>c", b"<p><span>a<div>b</div>c");
  eval(b"<ul><li><span>a<li>b</ul>", b"<ul><li><span>a<li>b</ul>");
  eval(
    b"<table><tr><td><b>x</td><td>y</td></tr></table>",
    b"<table><tr><td><b>x<td>y</table>",
  );
  // `<` only opens a tag before a letter, and tag names run to whitespace, `/` or `>`.
  eval(b"<p>1 <2 and 3> 4</p>", b"<p>1 <2 and 3> 4");
  eval(b"<my_tag a=1>x</my_tag>", b"<my_tag a=1>x</my_tag>");
}

// Nesting browsers repair with the adoption agency algorithm and friends is
// not modelled, so the input comes back unchanged instead of changed.
#[test]
fn test_unsupported_nesting_is_kept_as_is() {
  for src in [
    &b"<p><b>a<div>b</div>c"[..],
    b"<div><b>a</div>b",
    b"<b>a<p>b</b>c</p>",
    b"<body><body class=x>y",
    b"<form><div></form>x",
    b"<h1>a</h2>b",
  ] {
    eval(src, src);
  }
}

#[test]
// NOTE: Keep inputs in sync with onepass variant. Outputs are different as main variant reorders attributes.
fn test_space_between_attrs_minification() {
  eval_with_noncompliant(
    b"<div a=\" \" b=\" \"></div>",
    b"<div a=\" \"b=\" \"></div>",
  );
  eval_with_noncompliant(b"<div a=' ' b=\" \"></div>", b"<div a=\" \"b=\" \"></div>");
  eval_with_noncompliant(
    b"<div a=&#x20 b=\" \"></div>",
    b"<div a=\" \"b=\" \"></div>",
  );
  eval_with_noncompliant(b"<div a=\"1\" b=\" \"></div>", b"<div b=\" \"a=1></div>");
  eval_with_noncompliant(b"<div a='1' b=\" \"></div>", b"<div b=\" \"a=1></div>");
  eval_with_noncompliant(b"<div a=\"a\"b=\"b\"></div>", b"<div a=a b=b></div>");
}

#[test]
fn test_attr_whatwg_unquoted_value_minification() {
  eval(b"<a b==></a>", br#"<a b="="></a>"#);
  eval(br#"<a b=`'"<<==/`/></a>"#, br#"<a b="`'&#34<<==/`/"></a>"#);
}

#[test]
fn test_alt_attr_minification() {
  eval(br#"<img alt="  ">"#, br#"<img alt="  ">"#);
  eval(br#"<img alt=" ">"#, br#"<img alt=" ">"#);
  eval(br#"<img alt="">"#, br#"<img alt>"#);
  eval(br#"<img alt=''>"#, br#"<img alt>"#);
  eval(br#"<img alt>"#, br#"<img alt>"#);
  eval(br#"<x-any-tag alt>"#, br#"<x-any-tag alt>"#);
}

#[test]
fn test_viewport_attr_minification() {
  eval_with_noncompliant(
    b"<meta name=viewport content='width=device-width, initial-scale=1'>",
    b"<meta content=width=device-width,initial-scale=1 name=viewport>",
  );
  eval(
    b"<meta name=viewport content='width=device-width, initial-scale=1'>",
    br#"<meta content="width=device-width,initial-scale=1" name=viewport>"#,
  );
}

#[test]
fn test_style_attr_minification() {
  eval_with_css_min(
    br#"<div style="color: yellow;"></div>"#,
    // Named colors are kept; upstream's lightningcss rewrote them.
    br#"<div style=color:yellow></div>"#,
  );
  // An empty `style` stays: `[style]` selectors match it.
  eval_with_css_min(
    br#"<div style="  /*  */   "></div>"#,
    br#"<div style></div>"#,
  );
}

// Upstream minify-html 0.18.1 changed the meaning of these attributes; each
// case was reproduced against the published package before fixing.
#[test]
fn test_attribute_meaning_is_kept() {
  for (src, expected) in [
    // An empty sandbox applies every restriction; dropping it unsandboxes the frame.
    (&b"<iframe sandbox src=x></iframe>"[..], &b"<iframe sandbox src=x></iframe>"[..]),
    (b"<iframe sandbox=\"\" src=x></iframe>", b"<iframe sandbox src=x></iframe>"),
    (b"<script crossorigin=use-credentials src=a.js></script>", b"<script crossorigin=use-credentials src=a.js></script>"),
    (b"<div hidden=until-found>x</div>", b"<div hidden=until-found>x</div>"),
    (b"<input type=file capture=environment>", b"<input capture=environment type=file>"),
    (b"<input type=checkbox name=a value=\"\">", b"<input name=a type=checkbox value>"),
    (b"<img referrerpolicy=no-referrer-when-downgrade src=a>", b"<img referrerpolicy=no-referrer-when-downgrade src=a>"),
    (b"<base target=_blank><a href=x target=_self>x</a>", b"<base target=_blank><a href=x target=_self>x</a>"),
    (b"<form action=/x><button formaction=\"\">go</button></form>", b"<form action=/x><button formaction>go</button></form>"),
    (
      b"<form enctype=multipart/form-data><button formenctype=application/x-www-form-urlencoded>go</button></form>",
      b"<form enctype=multipart/form-data><button formenctype=application/x-www-form-urlencoded>go</button></form>",
    ),
    (b"<form id=f><input form=\"\" name=q></form>", b"<form id=f><input form name=q></form>"),
    (b"<label for=\"\">x <input></label>", b"<label for>x <input></label>"),
    (b"<input pattern=\"\">", b"<input pattern>"),
    (b"<p lang=\"\">x</p>", b"<p lang>x"),
    (b"<p title=\"\">x</p>", b"<p title>x"),
    (b"<script src=\"\">alert(1)</script>", b"<script src>alert(1)</script>"),
    (b"<iframe srcdoc=\"\" src=x></iframe>", b"<iframe src=x srcdoc></iframe>"),
    // Whitespace between inline siblings renders; next to a block it does not.
    (b"<div><span>a</span> <span>b</span></div>", b"<div><span>a</span> <span>b</span></div>"),
    (b"<body><a>x</a>\n<a>y</a></body>", b"<body><a>x</a> <a>y</a>"),
    (b"<form><input> <input></form>", b"<form><input> <input></form>"),
    (b"<div> <p>a</p> <span>b</span> </div>", b"<div><p>a</p><span>b</span></div>"),
    (b"<span>a <div>b</div> c</span>", b"<span>a <div>b</div> c</span>"),
    (b"x<label> y </label>z", b"x<label> y </label>z"),
    (b"<a>x</a> <script></script> <a>y</a>", b"<a>x</a> <script></script><a>y</a>"),
    // Whitespace runs split by comments collapse into one; trimming crosses comments.
    // The whitespace keeps the `p` from matching `:empty`.
    (b"<p><!----> <!----> <!----> <!----></p>", b"<p> "),
    (b"<p>a <!----> b</p>", b"<p>a  b"),
    (b"<svg><text>a <textPath> b </textPath></text></svg>", b"<svg><text>a <textpath> b </textpath></text></svg>"),
    (b"<svg><foreignObject><p>a <b>b</b> c</p></foreignObject></svg>", // `</foreignObject>` does not close an open <p>, so `</p>` stays.
    b"<svg><foreignobject><p>a <b>b</b> c</p></foreignobject></svg>"),
    // Browsers keep the first of duplicate attributes.
    (b"<a href=first href=second>x</a>", b"<a href=first>x</a>"),
    (b"<p class=a CLASS=b>x</p>", b"<p class=a>x"),
    // Boolean values still collapse; default-valued attributes stay.
    (b"<input type=text disabled=disabled>", b"<input disabled type=text>"),
    (b"<div hidden=hidden crossorigin=anonymous></div>", b"<div crossorigin hidden></div>"),
    (b"<div hidden=UNTIL-FOUND></div>", b"<div hidden=UNTIL-FOUND></div>"),
    (b"<img crossorigin=USE-CREDENTIALS>", b"<img crossorigin=USE-CREDENTIALS>"),
    (b"<form method=get></form>", b"<form method=get></form>"),
  ] {
    eval_with_cfg(src, expected, &Cfg::new());
  }
}

// Parsing differences from browsers that upstream minify-html 0.18.1 had.
#[test]
fn test_parses_like_a_browser() {
  let mut cfg = Cfg::new();
  cfg.minify_js = true;
  cfg.minify_css = true;
  for (src, expected) in [
    // Raw text: kept byte for byte, entities and tags included.
    (
      &b"<xmp> <b>  a &amp; </b> </xmp>"[..],
      &b"<xmp> <b>  a &amp; </b> </xmp>"[..],
    ),
    (
      b"<iframe> a  &amp; </iframe>",
      b"<iframe> a  &amp; </iframe>",
    ),
    (
      b"<noembed> <b>x</b> </noembed>",
      b"<noembed> <b>x</b> </noembed>",
    ),
    (
      b"<plaintext> a </b>  &amp; b",
      b"<plaintext> a </b>  &amp; b",
    ),
    (
      b"<listing>\n\n a   b</listing>",
      b"<listing>\n\n a   b</listing>",
    ),
    // An end tag needs whitespace, `/` or `>` after its name.
    (
      b"<script type=text/plain>x='</scriptx>'</script>",
      b"<script type=text/plain>x='</scriptx>'</script>",
    ),
    (
      b"<textarea></textareax> a</textarea>",
      b"<textarea>&lt;/textareax> a</textarea>",
    ),
    // Script types: trimmed, case-insensitive, `language`, and non-JS types kept verbatim.
    (
      b"<script type=\" TEXT/JavaScript \">let  a = 1</script>",
      b"<script>let a=1</script>",
    ),
    (
      b"<script type=\"text/javascript; charset=utf-8\">let  a</script>",
      b"<script type=\"text/javascript; charset=utf-8\">let  a</script>",
    ),
    (
      b"<script language=vbscript>a  b</script>",
      b"<script language=vbscript>a  b</script>",
    ),
    (
      b"<script type=\"  \">a  b</script>",
      b"<script type=\"  \">a  b</script>",
    ),
    // SVG <script> and <style> contents are markup to the browser: keep them.
    (
      b"<svg><script>if (a < b) f()</script></svg>",
      b"<svg><script>if (a < b) f()</script></svg>",
    ),
    (
      b"<svg><style>a { b : c }</style></svg>",
      b"<svg><style>a { b : c }</style></svg>",
    ),
  ] {
    eval_with_cfg(src, expected, &cfg);
  }
}

#[test]
fn test_deep_nesting_is_kept_as_is() {
  use crate::parse::element::MAX_DEPTH;
  // Upstream overflowed the stack around 11k levels and killed the process.
  // Nesting is kept on the heap, so any depth fits a small stack, in debug
  // builds too, whose frames are several times larger.
  let run = || {
    for depth in [MAX_DEPTH, 100_000] {
      let src = [&b"<div>".repeat(depth)[..], b"x"].concat();
      eval(&src, &src);
    }
    let src = [&b"<div>".repeat(MAX_DEPTH - 1)[..], b" x "].concat();
    let expected = [&b"<div>".repeat(MAX_DEPTH - 1)[..], b"x"].concat();
    eval(&src, &expected);
    // Each leading byte-order mark is written back as is.
    let boms = b"\xEF\xBB\xBF".repeat(100_000);
    eval(
      &[&boms[..], b"<p> x </p>"].concat(),
      &[&boms[..], b"<p>x"].concat(),
    );
  };
  std::thread::Builder::new()
    .stack_size(64 << 10)
    .spawn(run)
    .unwrap()
    .join()
    .unwrap();
}

#[test]
fn test_doctype_that_selects_quirks_mode_is_kept() {
  // Upstream wrote `<!doctype html>` for these, switching quirks mode off.
  for src in [
    &b"<!DOCTYPE>x"[..],
    b"<!doctype html5>x",
    b"<!DOCTYPE htmlx>x",
    b"<!DOCTYPE>",
  ] {
    eval(src, src);
  }
  eval(b"<!DOCTYPE HTML >x", b"<!doctype html>x");
}

#[test]
fn test_boolean_attribute_values_are_dropped_only_when_empty_or_own_name() {
  eval(
    b"<input checked=CHECKED disabled=\"\">",
    b"<input checked disabled>",
  );
  eval(
    b"<script crossorigin=anonymous></script>",
    b"<script crossorigin></script>",
  );
  // Framework bindings read these values.
  eval(
    b"<div hidden=\"[[tabsHidden]]\"></div>",
    b"<div hidden=[[tabsHidden]]></div>",
  );
  eval(
    b"<select disabled=\"{{ locked }}\"></select>",
    b"<select disabled=\"{{ locked }}\"></select>",
  );
}

#[test]
fn test_text_that_css_does_not_collapse() {
  // CSS draws a form feed; it is not collapsible whitespace.
  eval(b"<p>a \x0c\n b</p>", b"<p>a \x0c b");
  // Line endings are normalised as browsers do; a CR from a character
  // reference must stay a reference, or it would be read back as LF.
  eval(b"<pre>a\r\nb\rc</pre>", b"<pre>a\nb\nc</pre>");
  eval(b"<pre>&#13;x</pre>", b"<pre>&#13;x</pre>");
  eval(
    b"<div title=\"a&#13;b\"></div>",
    b"<div title=a&#13;b></div>",
  );
}

#[test]
fn test_table_rows_the_browser_creates_are_kept_as_is() {
  // `</tr>` closes the row the browser made for the first `<td>`.
  let src = b"<table><td>a</td></tr><td>b</td></table>";
  eval(src, src);
}

#[test]
fn test_head_ends_where_browsers_end_it() {
  // Text or a body element in the head closes it; what follows is body
  // content, so whitespace between inline elements there is kept.
  eval(
    b"<html><head><title>t</title>{% a %} <b>x</b> <i>y</i></head><body>z",
    // The text started the body, so browsers ignore the later `<body>`.
    b"<html><head><title>t</title>{% a %} <b>x</b> <i>y</i>z",
  );
  eval(
    b"<html><head><meta charset=utf-8><div>a</div> <span>b</span></head>",
    b"<html><head><meta charset=utf-8><div>a</div><span>b</span>",
  );
  eval(
    b"<html><head> <title>t</title> </head>",
    b"<html><head><title>t</title>",
  );
}

#[test]
fn test_template_code_in_script_and_style_is_kept() {
  let cfg = Cfg {
    minify_js: true,
    minify_css: true,
    preserve_brace_template_syntax: true,
    ..Cfg::default()
  };
  eval_with_cfg(
    b"<script>var a = {{ x | tojson }};</script>",
    b"<script>var a = {{ x | tojson }};</script>",
    &cfg,
  );
  eval_with_cfg(
    b"<style>a { color: {{ c }} }</style>",
    b"<style>a { color: {{ c }} }</style>",
    &cfg,
  );
  eval_with_cfg(
    b"<script>var a = 1 ;</script>",
    b"<script>var a=1;</script>",
    &cfg,
  );
}

#[test]
fn test_content_after_closed_body_is_kept_as_is() {
  // Browsers append it to the body, so the space before it must stay.
  for src in [
    &b"<html><body>a\n</body></html>\nb"[..],
    b"<html><body>a\n</body>\nb</html>",
    b"<body>a </body><p>b",
    b"<html><body>a</body></html><script>x()</script>",
  ] {
    eval(src, src);
  }
  // Comments and whitespace there are fine.
  eval(
    b"<html><body>a</body></html>\n<!-- c -->\n",
    b"<html><body>a",
  );
  eval(b"<html><body>a </body> </html> ", b"<html><body>a");
}

#[test]
fn test_whitespace_only_content_keeps_empty_from_matching() {
  // `div:empty` and `p:empty` must not start matching.
  eval(b"<div> </div><span>x</span>", b"<div> </div><span>x</span>");
  eval(b"<div><p> <!-- c --> </p></div>", b"<div><p> </div>");
}

#[test]
fn test_foreign_elements_keep_tags_html_would_omit() {
  eval(b"<svg><html /><rect /></svg>", b"<svg><html/><rect/></svg>");
  eval(
    b"<svg><option>a</option><option>b</option><td>c</td><td>d</td></svg>",
    b"<svg><option>a</option><option>b</option><td>c</td><td>d</td></svg>",
  );
}

#[test]
fn test_tags_browsers_ignore_before_or_after_the_body_starts() {
  // Before the body exists, browsers ignore a stray `</p>`.
  eval_without_keep_html_head(b"<title>t</title></p><p>y", b"<title>t</title><p>y");
  eval_without_keep_html_head(b"<!doctype html></p><p>a", b"<!doctype html><p>a");
  // Once it exists, `<head>` is ignored and the whitespace stays body text.
  eval_without_keep_html_head(b"<b>a</b> <head></head> <b>b</b>", b"<b>a</b> <b>b</b>");
}

#[test]
fn test_whitespace_stays_where_display_may_differ() {
  // A style that sets `display` may make a block inline.
  eval(
    b"<span>a</span> <p style=\"display:inline\">b</p> <span>c</span>",
    b"<span>a</span> <p style=display:inline>b</p> <span>c</span>",
  );
  // `noscript` renders inline when scripting is off.
  eval(
    b"<span>a</span> <noscript><b>x</b></noscript> <span>b</span>",
    b"<span>a</span> <noscript><b>x</b></noscript> <span>b</span>",
  );
  // An option lays out its content inline, blocks included.
  eval(
    b"<option>a<section>b </section>c</option>",
    b"<option>a<section>b </section>c",
  );
  // `white-space: pre` inherits into SVG.
  eval(
    b"<pre><svg><text>a    b</text></svg></pre>",
    b"<pre><svg><text>a    b</text></svg></pre>",
  );
}

#[test]
fn test_attribute_named_equals_is_kept_as_is() {
  eval(b"<p 1 x=2 = y>t</p>", b"<p 1 x=2 = y>t</p>");
}

#[test]
fn test_noscript_ends_in_the_same_place_with_scripting_on_or_off() {
  // A normal noscript is minified.
  eval(
    b"<noscript><img src=\"a\"></noscript>",
    b"<noscript><img src=a></noscript>",
  );
  // With scripting off, `</noscript>` under an open `li` is ignored; with it
  // on, the raw text ends there. The readings disagree, so nothing changes.
  for src in [
    b"<noscript><li> x </noscript> y".as_slice(),
    b"<noscript><!-- </noscript> --></noscript>",
    b"<div><noscript><p>a</div> b",
  ] {
    eval(src, src);
  }
}

#[test]
fn test_escaped_noscript_end_in_noscript_is_kept_as_is() {
  // With scripting on, a decoded `</noscript>` written back into an
  // attribute or textarea would end the noscript and make the rest markup.
  for src in [
    b"<noscript><img src=/p alt=\"&lt;/noscript&gt;&lt;img src=x onerror=alert(1)&gt;\"></noscript><p>y</p>".as_slice(),
    b"<noscript><a title='&lt;/NOSCRIPT '>a</a></noscript>",
    b"<noscript><textarea>&lt;/noscript&gt;</textarea></noscript>",
  ] {
    eval(src, src);
  }
  // Text is written with `<` escaped, so it is minified as usual.
  eval(
    b"<noscript><b>&lt;/noscript&gt;</b></noscript>",
    b"<noscript><b>&LT/noscript></b></noscript>",
  );
}

#[test]
fn test_review_round_three_parsing() {
  // A heading start tag closes an open heading.
  eval_without_keep_html_head(
    b"<!doctype html><span><h2>a<h3>b</h3> c</span> d",
    // `<h3>` closes the `h2` again, so `</h2>` may be omitted.
    b"<!doctype html><span><h2>a<h3>b</h3> c</span> d",
  );
  // Table parts outside a table: a fragment parsed in a table keeps them.
  for src in [
    b"<p id=msg>Saved</p><tr id=row1><td>x</td></tr>".as_slice(),
    b"<div><td>b</div><p>c",
    // Text in a table moves in front of it (foster parenting).
    b"<div>a<table> b <tr><td>c</td></tr></table></div>",
    // Irregular doctypes force quirks mode, where a table stays in a `p`.
    b"<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN><p>a<table><tr><td>x</table> b</p>c",
    b"<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" foo><p>a<table><tr><td>x</table> b</p>c",
    b"<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\" \"http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd\"><p>a<table><tr><td>x</table> b</p>c",
  ] {
    eval(src, src);
  }
  // `<head>` ends MathML content even though it is then ignored.
  eval_without_keep_html_head(
    b"<!doctype html><math><mi>a</mi><head>b</math>c",
    b"<!doctype html><math><mi>a</mi></math>bc",
  );
  // `</` at the end of the input is text.
  eval_without_keep_html_head(b"<p>x</p></", b"<p>x</p>&lt;/");
  // Template contents and a head noscript do not start the body, so the
  // body's attributes stay where they are and the page is minified.
  eval_without_keep_html_head(
    b"<html><head><template><div>x</div></template><noscript><img src=a></noscript></head> <body class=a> <p>y</p>",
    b"<template><div>x</div></template><noscript><img src=a></noscript><body class=a><p>y",
  );
  // A leading byte-order mark is written back.
  eval_without_keep_html_head(
    b"\xEF\xBB\xBF<!doctype html><html lang=en> <p>x",
    b"\xEF\xBB\xBF<!doctype html><html lang=en><p>x",
  );
}

#[test]
fn test_out_of_flow_elements_keep_whitespace_around_them() {
  eval(
    b"<span>a</span> <dialog open>d</dialog> <span>c</span>",
    b"<span>a</span> <dialog open>d</dialog> <span>c</span>",
  );
  eval(
    b"<span>a</span> <div style=\"float:left\">d</div> <span>c</span>",
    b"<span>a</span> <div style=float:left>d</div> <span>c</span>",
  );
}

#[test]
fn test_foreign_content_edges_are_kept() {
  for src in [
    // An HTML integration point: `<div>` stays inside `annotation-xml`.
    b"<math><annotation-xml encoding=\"text/html\"><div>x</div></annotation-xml></math>".as_slice(),
    // Still open at the end of input: an end tag would land inside the
    // CDATA section or the textarea.
    b"<!doctype html><svg><![CDATA[a</svg>b",
    b"<!doctype html><svg><foreignobject><textarea>abc",
  ] {
    eval_without_keep_html_head(src, src);
  }
}

#[test]
fn test_minified_noscript_still_ends_where_it_did() {
  // Each would form `</noscript` only once minified; the output is checked
  // with the same rules as the input, so the input comes back as is.
  let ours = [
    // Whitespace removed from a viewport value.
    b"<noscript><meta name=viewport content=\"&lt;/ noscript&gt;&lt;svg/onload=alert(1)&gt;\"></noscript><p>y</p>".as_slice(),
    // An end tag written for an SVG element named noscript.
    b"<noscript><svg><noscript>a<p>b</p></noscript>x",
  ];
  for src in ours {
    eval_without_keep_html_head(src, src);
  }
  // CSS minification of a style attribute or element.
  for src in [
    b"<noscript><p style=\"x:&lt;/ noscript&gt;&lt;svg/onload=alert(1)&gt;\">a</p></noscript><p>y</p>".as_slice(),
    b"<noscript><style>a{x:</ noscript><svg/onload=alert(1)>}</style></noscript><p>y</p>",
  ] {
    eval_with_css_min(src, src);
  }
}

#[test]
fn test_text_split_by_a_dropped_comment_is_encoded_as_one() {
  // `<` and `&` at the end of one run must not join the next.
  eval(
    b"<p>a &lt;<!-- -->img src=x onerror=alert(1)&gt; c</p>",
    b"<p>a &LTimg src=x onerror=alert(1)> c",
  );
  eval(
    b"<noscript>&lt;<!-- -->/noscript&gt;&lt;svg/onload=alert(1)&gt;</noscript><p>y</p>",
    b"<noscript>&LT/noscript>&LTsvg/onload=alert(1)></noscript><p>y",
  );
  eval_without_keep_html_head(
    b"<p>&amp;<!-- -->lt;b&gt; &#38;<!-- -->amp;</p>",
    b"<p>&amp;lt;b> &amp;amp;",
  );
}

#[test]
fn test_empty_system_identifier_counts_as_missing() {
  let src = b"<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\" ''><p>a<table><tr><td>x</table> b</p>c";
  eval(src, src);
}

#[test]
fn test_text_before_template_code_stays_text() {
  // A rendered value must not complete a `<` or `&` that ends the text.
  for optimal in [false, true] {
    let cfg = Cfg {
      preserve_brace_template_syntax: true,
      preserve_chevron_percent_template_syntax: true,
      allow_optimal_entities: optimal,
      ..Cfg::default()
    };
    for (src, expected) in [
      (
        b"<p>Use &lt;{{ tag }}&gt; here</p>".as_slice(),
        b"<p>Use &lt;{{ tag }}> here".as_slice(),
      ),
      (b"<p>&lt;{# note #}img</p>", b"<p>&lt;{# note #}img"),
      (
        b"<p>&lt;{% if a %}b{% endif %}</p>",
        b"<p>&lt;{% if a %}b{% endif %}",
      ),
      (b"<p>&lt;<!-- -->{{ x }}</p>", b"<p>&lt;{{ x }}"),
      (b"<p>&lt;<%= z %></p>", b"<p>&lt;<%= z %>"),
      (b"<p>&amp;{{ e }}</p>", b"<p>&amp;{{ e }}"),
      (b"<p>&amp;am{{ e }}</p>", b"<p>&amp;am{{ e }}"),
      (b"<p>&amp;#{{ e }}</p>", b"<p>&amp;#{{ e }}"),
      (b"<p>&amp; a{{ e }}</p>", b"<p>& a{{ e }}"),
    ] {
      eval_with_cfg(src, expected, &cfg);
    }
  }
}
