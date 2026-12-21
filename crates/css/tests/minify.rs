use fastmin_css::{minify_declarations, minify_stylesheet};

/// Minify a stylesheet, assert the result, and assert it is a fixed point.
#[track_caller]
fn css(src: &str, want: &str) {
  let got = minify_stylesheet(src).unwrap_or_else(|| panic!("None for {src:?}"));
  assert_eq!(got, want, "input: {src:?}");
  assert_eq!(
    minify_stylesheet(&got).as_deref(),
    Some(want),
    "not idempotent: {src:?}"
  );
}

#[track_caller]
fn decls(src: &str, want: &str) {
  let got = minify_declarations(src).unwrap_or_else(|| panic!("None for {src:?}"));
  assert_eq!(got, want, "input: {src:?}");
  assert_eq!(
    minify_declarations(&got).as_deref(),
    Some(want),
    "not idempotent: {src:?}"
  );
}

#[track_caller]
fn rejected(src: &str) {
  assert_eq!(minify_stylesheet(src), None, "input: {src:?}");
}

// ---------------------------------------------------------------- comments

#[test]
fn comments_are_removed() {
  css(
    "/* a */a/* b */{/* c */color/* d */:/* e */red/* f */}/* g */",
    "a{color:red}",
  );
  css("a { color: red } /* trailing", "a{color:red}");
}

#[test]
fn license_comments_are_kept() {
  css(
    "/*! MIT */\n/* drop */\na { color : red }",
    "/*! MIT */a{color:red}",
  );
  css("a{color:red}\n/*! end */", "a{color:red}/*! end */");
  css("a /*! x */ b{c:d}", "a/*! x */ b{c:d}");
}

#[test]
fn comment_between_tokens_that_would_merge() {
  css("a/**/b{x:1px/**/2px}", "a/**/b{x:1px/**/2px}");
  css("a{x:1/* c */px}", "a{x:1/**/px}");
  css("a{x:a /* c */ b}", "a{x:a b}");
  // A comment that separated nothing is just dropped.
  css("a/**/.b{x:y}", "a.b{x:y}");
  css("a{x:(1)/**/(2)}", "a{x:(1)(2)}");
}

#[test]
fn removal_never_builds_cdo_cdc_or_end_tag() {
  css("a{x:- -> y}", "a{x:- -> y}");
  css("a{x:</**//style}", "a{x:</**//style}");
  // No new `</` at all: it could also end a `<noscript>` read as raw text.
  css("a{x:< / style}", "a{x:< /style}");
  css("a{x:a--/**/>b}", "a{x:a--/**/>b}");
  css("a-- > b{c:d}", "a-- >b{c:d}");
}

// -------------------------------------------------------------- whitespace

#[test]
fn whitespace_in_selectors() {
  css("a  b\n\tc { x : y }", "a b c{x:y}");
  css("a > b ~ c + d , e { x : y }", "a>b~c+d,e{x:y}");
  css("a :hover , a:hover{x:y}", "a :hover,a:hover{x:y}");
  css("a: hover{x:y}", "a: hover{x:y}");
  css("a ::before{x:y}", "a ::before{x:y}");
  css(".a .b #c *{x:y}", ".a .b #c *{x:y}");
  css("a || b{x:y}", "a || b{x:y}");
  css("li:nth-child( 2n + 1 ){x:y}", "li:nth-child(2n + 1){x:y}");
  css("li:nth-child(2n+1){x:y}", "li:nth-child(2n+1){x:y}");
}

#[test]
fn whitespace_in_values() {
  css(
    "a{margin : 1px  2px\n3px ; border:1px solid red}",
    "a{margin:1px 2px 3px;border:1px solid red}",
  );
  css("a{font : 12px / 1.5 a , b}", "a{font:12px/1.5 a,b}");
  css("a{color : rgb( 1 , 2 , 3 )}", "a{color:rgb(1,2,3)}");
  css(
    "a{grid-template-columns:[ a ] 1fr [ b ]}",
    "a{grid-template-columns:[a] 1fr [b]}",
  );
}

#[test]
fn whitespace_in_math_functions() {
  css(
        "a{width:calc( 100% - ( 2 * 10px ) ) ; height : min( 1px + 2px , 3px ) ; top:clamp(1px , 2px - 1px , 3px) ; left:max(1px  -  2px , 0px)}",
        "a{width:calc(100% - (2*10px));height:min(1px + 2px,3px);top:clamp(1px,2px - 1px,3px);left:max(1px - 2px,0px)}",
    );
  css("a{width:calc(1px+2px)}", "a{width:calc(1px+2px)}");
  css("a{width:calc(1px - -2px)}", "a{width:calc(1px - -2px)}");
}

#[test]
fn space_before_paren_that_would_make_a_function() {
  css(
    "@media screen and (max-width: 10px) { a { color: red } }",
    "@media screen and (max-width:10px){a{color:red}}",
  );
  css(
    "@media screen and/**/(max-width:10px){a{b:c}}",
    "@media screen and/**/(max-width:10px){a{b:c}}",
  );
  css("a{x:foo (1)}", "a{x:foo (1)}");
}

#[test]
fn semicolons() {
  css("a{color:red;}", "a{color:red}");
  css(
    "a{;;color:red;;;background:blue;;}",
    "a{color:red;background:blue}",
  );
  css("a{ ; }", "a{}");
  css("a{}", "a{}");
  css("a { }", "a{}");
}

#[test]
fn important() {
  css(
    "a{color:red !important;b:c ! important}",
    "a{color:red!important;b:c!important}",
  );
  css("a{color:red !IMPORTANT}", "a{color:red!IMPORTANT}");
  // `!ie` is an old hack, not `!important`.
  css("a{color:red !ie}", "a{color:red !ie}");
}

// ------------------------------------------------------- strings and urls

#[test]
fn quotes_regression() {
  css("p{quotes: ';' ';';}", "p{quotes:';' ';'}");
  css("p{quotes: '\"' \"'\";}", "p{quotes:'\"' \"'\"}");
}

#[test]
fn string_contents_regression() {
  css("a{content:\"a   b\"}", "a{content:\"a   b\"}");
  css("a{content : 'a /* b */ c'}", "a{content:'a /* b */ c'}");
  css("a{content:\"\\201C\\\n x\"}", "a{content:\"\\201C\\\n x\"}");
  css("a[title='a  b'] { x : y }", "a[title='a  b']{x:y}");
}

#[test]
fn urls_are_untouched() {
  css(
    "a{background:url( a.png ) , url( \"c  d.png\" ) , URL(e.png)}",
    "a{background:url( a.png ),url(\"c  d.png\"),URL(e.png)}",
  );
  css(
    "a{b:url(data:image/png;base64,iVBOR/**/w0KGgo=)}",
    "a{b:url(data:image/png;base64,iVBOR/**/w0KGgo=)}",
  );
  css(
    "a{b:url(#aabbcc) url(0.5.png)}",
    "a{b:url(#aabbcc) url(0.5.png)}",
  );
}

// ------------------------------------------------------ custom properties

#[test]
fn custom_properties_only_collapse() {
  css(
    ":root{ --x :  a ,  b /* c */  0.5  #aabbcc ; --y : calc( 1px  +  2px ) }",
    ":root{--x:a , b 0.5 #aabbcc;--y:calc( 1px + 2px )}",
  );
  css("a{--x:{ a : b }; --y: [ 1 ]}", "a{--x:{ a : b };--y:[ 1 ]}");
  css("a{--x: a !important}", "a{--x:a!important}");
  // An empty value keeps one space: `--x:;` is invalid in older browsers.
  css("a{--x: ;--y:;}", "a{--x: ;--y:}");
  css("a{--x: !important}", "a{--x: !important}");
  decls("--x: 1  2", "--x:1 2");
}

// ------------------------------------------------------------ value tweaks

#[test]
fn leading_zero() {
  css(
    "a{opacity:0.5;margin:-0.5em +0.25em 0.0 10.5px;width:0px;height:0;top:00.5px;left:0.5%}",
    "a{opacity:.5;margin:-.5em +.25em .0 10.5px;width:0px;height:0;top:00.5px;left:.5%}",
  );
  // `1e0` then `.5`: the second number has no leading zero to drop.
  css("a{x:1e0.5}", "a{x:1e0.5}");
}

#[test]
fn hex_colors() {
  css(
    "a{color:#aabbcc;background:#AABBCC;border-color:#AaBbCc #aabbcd #abc #aabbccdd}",
    "a{color:#abc;background:#ABC;border-color:#AaBbCc #aabbcd #abc #aabbccdd}",
  );
  css(
    "a{background:linear-gradient(#ffffff,#000000)}",
    "a{background:linear-gradient(#fff,#000)}",
  );
  // Selectors are IDs, element() takes an ID.
  css("#aabbcc,#ffffff a{x:y}", "#aabbcc,#ffffff a{x:y}");
  css(
    "a{background:-moz-element(#aabbcc) , element( #ffffff )}",
    "a{background:-moz-element(#aabbcc),element(#ffffff)}",
  );
  // Escaped or IE-hacked hashes are left alone.
  css("a{color:#aabbcc\\9}", "a{color:#aabbcc\\9}");
}

#[test]
fn no_tweaks_outside_regular_values() {
  css(
    "@media (min-resolution:0.5dppx){a{b:c}}",
    "@media (min-resolution:0.5dppx){a{b:c}}",
  );
  css(
    "@keyframes k{0.5%{opacity:0.5}}",
    "@keyframes k{0.5%{opacity:.5}}",
  );
  css(
    "@property --x{syntax:'*';initial-value: 0.5px , #aabbcc;inherits:false}",
    "@property --x{syntax:'*';initial-value:0.5px , #aabbcc;inherits:false}",
  );
}

// ----------------------------------------------------- html-related guards

#[test]
fn end_tag_in_output_is_rejected() {
  rejected("a{content:\"</style>\"}");
  rejected("a{content:'</STYLE'}");
}

#[test]
fn license_comment_with_end_tag_is_rejected() {
  rejected("/*! </style> */a{b:c}");
}

#[test]
fn cdo_cdc() {
  css("<!-- a{b:c} -->", "a{b:c}");
  css("a{x:\"<!-- -->\"}", "a{x:\"<!-- -->\"}");
}

// ---------------------------------------------------------- rejected input

#[test]
fn bad_tokens_are_rejected() {
  rejected("a{content:\"a\nb\"}");
  rejected("a{content:\"unterminated}");
  rejected("a{b:url(a b)}");
  rejected("a{b:url(a\"b)}");
  rejected("a{b:url(a}");
  rejected("a{b:c}\\");
  rejected("a{b:c \\\n}");
}

#[test]
fn unbalanced_input_is_rejected() {
  rejected("a{color:red");
  rejected("a{color:red}}");
  rejected("}");
  rejected("a{b:c(d}");
  rejected("a{b:c(d]}");
  rejected("a{b:c)}");
  rejected("a[b{c:d}");
  rejected("@media x{a{b:c}");
  assert_eq!(minify_declarations("a:b}"), None);
  assert_eq!(minify_declarations("a:b("), None);
}

#[test]
fn deep_nesting_is_rejected_without_overflow() {
  // On a small stack, so debug builds, whose frames are several times
  // larger, catch recursion that release builds would still fit.
  let run = || {
    let deep = "a{".repeat(5000) + &"}".repeat(5000);
    rejected(&deep);
    rejected(&"@media x{".repeat(100_000));
    let ok = "a{".repeat(200) + &"}".repeat(200);
    assert!(minify_stylesheet(&ok).is_some());
    let parens = format!("a{{b:{}{}}}", "(".repeat(100_000), ")".repeat(100_000));
    assert!(minify_stylesheet(&parens).is_some());
  };
  std::thread::Builder::new()
    .stack_size(256 << 10)
    .spawn(run)
    .unwrap()
    .join()
    .unwrap();
}

// ------------------------------------------------------------ modern css

#[test]
fn nesting() {
  css(
        ".a { color: red; &:hover { color: blue } & > .b { x: y } .c & { z: w } > p { q: r } a:hover { s: t } div { u: v } }",
        ".a{color:red;&:hover{color:blue}&>.b{x:y}.c &{z:w}>p{q:r}a:hover{s:t}div{u:v}}",
    );
  css(
    ".a{ @media (min-width: 1px) { color: green; } }",
    ".a{@media (min-width:1px){color:green}}",
  );
  // A `;` after a nested rule ends error recovery in pre-nesting browsers.
  css(".a{&:b{c:d};e:f}", ".a{&:b{c:d};e:f}");
  css(".a{&:b{c:d};}", ".a{&:b{c:d}}");
}

#[test]
fn at_rules() {
  css(
    "@supports (display: grid) and (not (display: inline-grid)) { .a { display: grid } }",
    "@supports (display:grid) and (not (display:inline-grid)){.a{display:grid}}",
  );
  css(
    "@supports selector(a :hover) { a{b:c} }",
    "@supports selector(a :hover){a{b:c}}",
  );
  css(
    "@layer base , components;\n@layer base { a { b : c } }",
    "@layer base,components;@layer base{a{b:c}}",
  );
  css(
    "@container sidebar (min-width: 400px) { .card { display: grid } }",
    "@container sidebar (min-width:400px){.card{display:grid}}",
  );
  css(
        "@font-face { font-family: \"F\" ; src: url(f.woff2) format( \"woff2\" ) , url( 'f.woff' ) format('woff') ; unicode-range: U+0025-00FF, u+4?? ; }",
        "@font-face{font-family:\"F\";src:url(f.woff2) format(\"woff2\"),url('f.woff') format('woff');unicode-range:U+0025-00FF,u+4??}",
    );
  css(
    "@import url(x) screen;\n@import \"y.css\" print , tv ;",
    "@import url(x) screen;@import \"y.css\" print,tv;",
  );
  css("@charset \"UTF-8\";\na{b:c}", "@charset \"UTF-8\";a{b:c}");
  css(
    "@namespace svg url(http://www.w3.org/2000/svg);",
    "@namespace svg url(http://www.w3.org/2000/svg);",
  );
  css(
    "@page :first { margin : 1in ; @top-left { content : 'x' } }",
    "@page :first{margin:1in;@top-left{content:'x'}}",
  );
  css(
    "@-webkit-keyframes k { from { opacity : 0 } 50% , 60% { opacity : 0.5 } to { opacity : 1 } }",
    "@-webkit-keyframes k{from{opacity:0}50%,60%{opacity:.5}to{opacity:1}}",
  );
  css(
    "@scope (.a :hover) to (.b) { img { x : y } }",
    "@scope (.a :hover) to (.b){img{x:y}}",
  );
  // Unknown at-rules only get whitespace collapsed.
  css("@foo bar { a : 0.5 ;  b : c }", "@foo bar{a : 0.5 ; b : c}");
  css(".a{ @foo { a : 0.5 } }", ".a{@foo{a : 0.5}}");
  css(
    "@media \\0screen { a { b : c } }",
    "@media \\0screen{a{b:c}}",
  );
}

#[test]
fn top_level_semicolon_stays_in_prelude() {
  // `; b` is an invalid prelude, so `b{}` must stay disabled.
  css("a{} ; b{c:d}", "a{}; b{c:d}");
  css("@media x{a{} ; b{c:d}}", "@media x{a{}; b{c:d}}");
}

#[test]
fn attribute_selectors() {
  css(
    "input[ type = \"text\" i ] , a[href ^= 'http'] , a[ data-x ] , [lang|=en]{x:y}",
    "input[type=\"text\" i],a[href ^='http'],a[data-x],[lang|=en]{x:y}",
  );
}

#[test]
fn functional_pseudo_classes() {
  css(
    ":is( .a , .b ) > p:not( .c ) , :where( a > b ) , a:has( > img ){x:y}",
    ":is(.a,.b)>p:not(.c),:where(a>b),a:has(>img){x:y}",
  );
}

#[test]
fn ie_hacks() {
  css(
    ".a { *zoom : 1 ; _height : 1px ; width : 100px\\9 ; color : red\\0/ ; *display:inline }",
    // The space after `\\9` belongs to the escape, so it stays.
    ".a{*zoom:1;_height:1px;width:100px\\9 ;color:red\\0/;*display:inline}",
  );
  css(
        "a{filter: progid:DXImageTransform.Microsoft.gradient( startColorstr='#80000000', endColorstr='#80000000',GradientType=0 ) ; zoom: 1}",
        "a{filter:progid:DXImageTransform.Microsoft.gradient( startColorstr='#80000000', endColorstr='#80000000',GradientType=0 );zoom:1}",
    );
  css(
    "*+html .a , * html .b { x : y }",
    "*+html .a,* html .b{x:y}",
  );
  css(
    "a{width:expression( a > 0.5 ? 1 : 2 )}",
    "a{width:expression( a > 0.5 ? 1 : 2 )}",
  );
  css(
    "a{filter:alpha(opacity = 50)}",
    "a{filter:alpha(opacity = 50)}",
  );
}

#[test]
fn escaped_identifiers() {
  css(".\\31 23 { color : red }", ".\\31 23{color:red}");
  css(".a\\:b , .\\@x{c:d}", ".a\\:b,.\\@x{c:d}");
  css("a{c\\olor : r\\65 d}", "a{c\\olor:r\\65 d}");
  // An escaped `url` still makes a url token.
  css("a{b:u\\72l( x )}", "a{b:u\\72l( x )}");
}

#[test]
fn line_endings_and_non_ascii() {
  css(
    ".café ,\r\n.日本 {\r\n\tcontent : \"→  ←\" ;\x0c}\r\n",
    ".café,.日本{content:\"→  ←\"}",
  );
  css("a{content:\"a\\\r\nb\"}", "a{content:\"a\\\r\nb\"}");
}

// ------------------------------------------------------- declaration lists

#[test]
fn declaration_lists() {
  decls("color: red; ", "color:red");
  decls(
    ";;color : red ;; background : #ffffff ;;",
    "color:red;background:#fff",
  );
  decls("margin: 0.5em !important", "margin:.5em!important");
  decls("", "");
  decls("  /* x */  ", "");
  decls("*zoom: 1; _height: 1px", "*zoom:1;_height:1px");
  decls(
    "font: 12px / 1.5 'a  b' , serif",
    "font:12px/1.5 'a  b',serif",
  );
  decls(
    "color: red; &:hover { color: blue; }",
    "color:red;&:hover{color:blue}",
  );
  assert_eq!(minify_declarations("content:\"a\nb\""), None);
  assert_eq!(minify_declarations("background:url(a b)"), None);
}

// -------------------------------------------------------------- realistic

#[test]
fn bootstrap_like() {
  let src = r#"/*!
 * Bootstrap-like v1.0
 */
:root {
  --bs-blue: #0d6efd;
  --bs-font-sans-serif: system-ui, -apple-system, "Segoe UI", Roboto;
  --bs-gradient: linear-gradient(180deg, rgba(255, 255, 255, 0.15), rgba(255, 255, 255, 0));
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

body {
  margin: 0;
  font-family: var(--bs-font-sans-serif);
  font-size: 1rem;
  line-height: 1.5;
  color: #212529;
  background-color: #ffffff;
  -webkit-text-size-adjust: 100%;
}

hr {
  margin: 1rem 0;
  color: inherit;
  border: 0;
  border-top: 1px solid;
  opacity: 0.25;
}

h1, .h1 {
  font-size: calc(1.375rem + 1.5vw);
}

@media (min-width: 1200px) {
  h1, .h1 {
    font-size: 2.5rem;
  }
}

abbr[title] {
  -webkit-text-decoration: underline dotted;
  text-decoration: underline dotted;
  cursor: help;
}

.btn:not(:disabled):not(.disabled) {
  cursor: pointer; /* pointer */
}

.btn-primary:focus, .btn-primary.focus {
  box-shadow: 0 0 0 0.25rem rgba(49, 132, 253, 0.5);
}

.form-control::-webkit-file-upload-button {
  padding: 0.375rem 0.75rem;
  margin: -0.375rem -0.75rem;
}

.table > :not(caption) > * > * {
  padding: 0.5rem 0.5rem;
  border-bottom-width: 1px;
}

.clearfix::after {
  display: block;
  clear: both;
  content: "";
}

@supports ((position: -webkit-sticky) or (position: sticky)) {
  .sticky-top { position: -webkit-sticky; position: sticky; top: 0; z-index: 1020; }
}
"#;
  let want = concat!(
        "/*!\n * Bootstrap-like v1.0\n */",
        ":root{--bs-blue:#0d6efd;--bs-font-sans-serif:system-ui, -apple-system, \"Segoe UI\", Roboto;",
        "--bs-gradient:linear-gradient(180deg, rgba(255, 255, 255, 0.15), rgba(255, 255, 255, 0))}",
        "*,*::before,*::after{box-sizing:border-box}",
        "body{margin:0;font-family:var(--bs-font-sans-serif);font-size:1rem;line-height:1.5;color:#212529;",
        "background-color:#fff;-webkit-text-size-adjust:100%}",
        "hr{margin:1rem 0;color:inherit;border:0;border-top:1px solid;opacity:.25}",
        "h1,.h1{font-size:calc(1.375rem + 1.5vw)}",
        "@media (min-width:1200px){h1,.h1{font-size:2.5rem}}",
        "abbr[title]{-webkit-text-decoration:underline dotted;text-decoration:underline dotted;cursor:help}",
        ".btn:not(:disabled):not(.disabled){cursor:pointer}",
        ".btn-primary:focus,.btn-primary.focus{box-shadow:0 0 0 .25rem rgba(49,132,253,.5)}",
        ".form-control::-webkit-file-upload-button{padding:.375rem .75rem;margin:-.375rem -.75rem}",
        ".table>:not(caption)>*>*{padding:.5rem .5rem;border-bottom-width:1px}",
        ".clearfix::after{display:block;clear:both;content:\"\"}",
        "@supports ((position:-webkit-sticky) or (position:sticky)){.sticky-top{position:-webkit-sticky;position:sticky;top:0;z-index:1020}}",
    );
  css(src, want);
}

#[test]
fn modern_stylesheet() {
  let src = r#"
@layer reset, base;
@import url("theme.css") layer(base) supports(display: grid) screen;
@layer base {
  .card {
    container-type: inline-size;
    color: oklch(70% 0.1 200 / 0.5);
    inset: 0 auto auto 0;
    & .title { font: bold 1.25rem / 1.2 "Inter", sans-serif; }
    &:is(:hover, :focus-visible) { outline: 2px solid #336699; }
    @container (width > 30em) { padding: clamp(1rem, 2vw + 0.5rem, 3rem); }
  }
  :where(ul, ol)[role="list"] li:has(> a:only-child) { list-style: none; }
}
@starting-style { .card { opacity: 0 } }
"#;
  let want = concat!(
    "@layer reset,base;",
    "@import url(\"theme.css\") layer(base) supports(display: grid) screen;",
    "@layer base{.card{container-type:inline-size;color:oklch(70% .1 200/.5);inset:0 auto auto 0;",
    "& .title{font:bold 1.25rem/1.2 \"Inter\",sans-serif}",
    "&:is(:hover,:focus-visible){outline:2px solid #369}",
    "@container (width > 30em){padding:clamp(1rem,2vw + .5rem,3rem)}}",
    ":where(ul,ol)[role=\"list\"] li:has(>a:only-child){list-style:none}}",
    "@starting-style{.card{opacity:0}}",
  );
  css(src, want);
}

#[test]
fn large_input_is_fast() {
  let rule =
    ".a-1 > .b:hover , .c { margin : 0.5em auto ; color : #ffffff ; background : url( x.png ) }\n";
  let src = rule.repeat(5000);
  assert!(src.len() > 400_000);
  let start = std::time::Instant::now();
  let out = minify_stylesheet(&src).unwrap();
  assert!(start.elapsed().as_secs() < 5);
  assert_eq!(
    out,
    ".a-1>.b:hover,.c{margin:.5em auto;color:#fff;background:url( x.png )}".repeat(5000)
  );
}

/// Random token soup: never panics, and whatever is minified is a fixed point.
#[test]
fn random_input_is_idempotent() {
  let atoms = [
    "a",
    "-",
    "--x",
    "+",
    ".",
    "0.5",
    "1",
    "e",
    "px",
    "#aabbcc",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ";",
    ":",
    ",",
    ">",
    "~",
    "*",
    "/",
    "/**/",
    "/*!x*/",
    " ",
    "\n",
    "\\",
    "\\9",
    "'",
    "\"s\"",
    "url(",
    "url(x)",
    "calc(",
    "!",
    "important",
    "@media",
    "<",
    "!--",
    "-->",
    "&",
    "=",
    "%",
    "not",
    "U+0",
    "é",
    "\r\n",
  ];
  let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
  let mut next = || {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    seed as usize
  };
  for _ in 0..20_000 {
    let src: String = (0..next() % 20)
      .map(|_| atoms[next() % atoms.len()])
      .collect();
    for f in [minify_stylesheet, minify_declarations] {
      if let Some(out) = f(&src) {
        assert_eq!(f(&out).as_deref(), Some(out.as_str()), "input: {src:?}");
      }
    }
  }
}
