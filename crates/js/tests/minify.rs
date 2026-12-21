use fastmin_js::minify;

/// Minifies a classic script, asserts the result and that minifying it again changes nothing.
#[track_caller]
fn check(src: &str, want: &str) {
  check_mode(src, want, false);
}

#[track_caller]
fn check_module(src: &str, want: &str) {
  check_mode(src, want, true);
}

#[track_caller]
fn check_mode(src: &str, want: &str, module: bool) {
  let got = minify(src, module).unwrap_or_else(|| panic!("returned None for {src:?}"));
  assert_eq!(got, want, "input: {src:?}");
  let again =
    minify(&got, module).unwrap_or_else(|| panic!("second pass returned None for {got:?}"));
  assert_eq!(again, got, "not idempotent for {src:?}");
}

#[track_caller]
fn none(src: &str) {
  assert_eq!(minify(src, false), None, "expected None for {src:?}");
}

#[track_caller]
fn none_module(src: &str) {
  assert_eq!(
    minify(src, true),
    None,
    "expected None (module) for {src:?}"
  );
}

// ---- ASI: restricted productions keep their line break ----

#[test]
fn asi_return_throw() {
  check("function f(){ return\nx }", "function f(){return\nx}");
  check("function f(){ return\n(x) }", "function f(){return\n(x)}");
  check("function f(){ return\n/re/ }", "function f(){return\n/re/}");
  check("function f(){ return\n}", "function f(){return}");
  check("function f(){ return\n; }", "function f(){return;}");
  check("function f(){ return x\n}", "function f(){return x}");
  check("throw\nnew Error()", "throw\nnew Error()");
  check("throw new Error()\n;", "throw new Error();");
}

#[test]
fn asi_break_continue_labels() {
  check("a: for (;;) { break\na }", "a:for(;;){break\na}");
  check("a: for (;;) { continue\na }", "a:for(;;){continue\na}");
  check("a: for (;;) { break a\n}", "a:for(;;){break a}");
  // A `/` after `break label` on the next line starts a regex statement.
  check(
    "a: for (;;) { break a\n/ x /.test(y) }",
    "a:for(;;){break a\n/ x /.test(y)}",
  );
}

#[test]
fn asi_yield_async_debugger() {
  check("function* g(){ yield\nx }", "function*g(){yield\nx}");
  check("function* g(){ yield\n(x) }", "function*g(){yield\n(x)}");
  check("async\nfunction f(){}", "async\nfunction f(){}");
  check("async function f(){}", "async function f(){}");
  check("x = async\n(y) => y", "x=async\n(y)=>y");
  check("debugger\nfoo()", "debugger\nfoo()");
}

#[test]
fn asi_postfix_update() {
  check("a\n++b", "a\n++b");
  check("a\n--b", "a\n--b");
  check("a++\nb", "a++\nb");
  check("a--\n;b", "a--;b");
  check("a = b\n++c", "a=b\n++c");
  // Prefix `++` keeps no break before its operand.
  check("++\na", "++a");
}

#[test]
fn asi_let_edge_cases() {
  check("let\nx = 1", "let\nx=1");
  check("let\n[a] = b", "let\n[a]=b");
  check("let x = 1\nlet y = 2", "let x=1\nlet y=2");
  none("if (a) let\n{}");
}

#[test]
fn asi_statement_boundaries() {
  check("a = 1\nb = 2", "a=1\nb=2");
  check("a()\nb()", "a()\nb()");
  check("'use strict'\nfoo()", "'use strict'\nfoo()");
  check("if (a) b()\nelse c()", "if(a)b()\nelse c()");
  check("do x++\nwhile (y)", "do x++\nwhile(y)");
  check("var a = 1;\nvar b = 2;\n", "var a=1;var b=2;");
  check("x = {}\n{}", "x={}\n{}");
  check("a\n{ b }", "a\n{b}");
  check("x = () => {}\n(y)", "x=()=>{}\n(y)");
  check("x = () => {}\n[1].map(f)", "x=()=>{}\n[1].map(f)");
  check("f(() => {}\n, b)", "f(()=>{},b)");
}

// ---- Newlines before continuation tokens are dropped ----

#[test]
fn newline_before_continuation_dropped() {
  check("a\n(b)", "a(b)");
  check("a\n[b]", "a[b]");
  check("a\n`t`", "a`t`");
  check("a\n.b\n.c()", "a.b.c()");
  check("a\n?.b", "a?.b");
  check("a\n+ b", "a+b");
  check("a\n- b", "a-b");
  check("a\n= b", "a=b");
  check("a\n&& b\n|| c\n?? d", "a&&b||c??d");
  check("a\n? b\n: c", "a?b:c");
  check("a\nin b", "a in b");
  check("a\ninstanceof B", "a instanceof B");
  check("x = function(){}\n(a)", "x=function(){}(a)");
  check("function f(){}\n(a)", "function f(){}(a)");
  check("if (a)\nb()", "if(a)b()");
  check("var\nx = 1", "var x=1");
  check("x = typeof\ny", "x=typeof y");
  check("[a\n,b\n]", "[a,b]");
  check("f(\na,\nb\n)", "f(a,b)");
  check("1\n.toString()", "1 .toString()");
}

// ---- Regex vs division ----

#[test]
fn division_chains() {
  check("a = b / c / d", "a=b/c/d");
  check("f(a) / 2", "f(a)/2");
  check("a[0] / b", "a[0]/b");
  check("a++ / 2", "a++/2");
  check("x = a.return / 2 / b", "x=a.return/2/b");
  check("x = this / 2, y = null / 3", "x=this/2,y=null/3");
  check("x = 'a' / 2 / `b` / 1.5", "x='a'/2/`b`/1.5");
  check("x /= 2", "x/=2");
  check("x = `${a}` / 2", "x=`${a}`/2");
}

#[test]
fn regex_literals() {
  check("x = /re/g.test(s)", "x=/re/g.test(s)");
  check("x = / a b /g", "x=/ a b /g");
  check("if (x) /re/.test(y)", "if(x)/re/.test(y)");
  check("while (x) / a /.exec(y)", "while(x)/ a /.exec(y)");
  check("x = /[/]/.test(y)", "x=/[/]/.test(y)");
  check("x = /[\\]/ ]+/", "x=/[\\]/ ]+/");
  check("x = /\\/ a/", "x=/\\/ a/");
  check("x = /=/g", "x=/=/g");
  check(
    "return_ = [/a/, { k: /b/ }, c ? /d/ : /e/, !/f/]",
    "return_=[/a/,{k:/b/},c?/d/:/e/,!/f/]",
  );
  check("function f(){ return /re/ }", "function f(){return/re/}");
  check("x = typeof /re/", "x=typeof/re/");
  check("x = a => / b /", "x=a=>/ b /");
  check("x = `${ / a / }`", "x=`${/ a /}`");
  check("x = ++/ a /.lastIndex", "x=++/ a /.lastIndex");
  check("x = /re/ in o", "x=/re/ in o");
  check("x = /re/g in o", "x=/re/g in o");
  check("a = x / /re/.lastIndex", "a=x/ /re/.lastIndex");
  check("x = /re/ / 2", "x=/re/ /2");
  check("x = /a/ * 2", "x=/a/ *2");
}

#[test]
fn regex_after_newline_traps() {
  // Division continues the expression: no ASI before `/`.
  check("x = y\n/re/g.test(z)", "x=y/re/g.test(z)");
  check("x = y\n/ re /g", "x=y/re/g");
  // A binding without initializer cannot be divided: ASI, then a regex.
  check("var a\n/ b /.test(c)", "var a\n/ b /.test(c)");
  check("var a = 1, b\n/ c /.test(d)", "var a=1,b\n/ c /.test(d)");
  check("let a\n/ b /.test(c)", "let a\n/ b /.test(c)");
}

#[test]
fn slash_after_closing_brace() {
  // Block statement: regex.
  check("{}\n/ a /.test(x)", "{}/ a /.test(x)");
  check("if (a) {} / b /.test(c)", "if(a){}/ b /.test(c)");
  check(
    "function f(){}\n/ a /.test(x)",
    "function f(){}/ a /.test(x)",
  );
  check("class A {}\n/ a /.test(x)", "class A{}/ a /.test(x)");
  check("x = () => {}\n/ a /.test(y)", "x=()=>{}\n/ a /.test(y)");
  check(
    "switch (a) { case 1: {} / b /.test(c) }",
    "switch(a){case 1:{}/ b /.test(c)}",
  );
  check("a: {} / b /.test(c)", "a:{}/ b /.test(c)");
  // Expression: division.
  check("x = {} / 2", "x={}/2");
  check("x = {}\n/ 2 / y", "x={}/2/y");
  check("x = { a: 1 } / b / c", "x={a:1}/b/c");
  check("x = function(){} / 2", "x=function(){}/2");
  check("x = class {} / 2", "x=class{}/2");
  check("x = a ? {} / 2 : b", "x=a?{}/2:b");
  check("f({} / 2)", "f({}/2)");
  check("x = `${ {} / 2 }`", "x=`${{}/2}`");
}

#[test]
fn ambiguous_slash_returns_none() {
  // `yield`/`await` are operators or identifiers depending on the enclosing function.
  none("function* g(){ yield / 2 }");
  none("x = await / 2");
  none("for (const x of /re/g.exec(s)) {}");
  // In modules they are always operators.
  check_module(
    "async function f(){ await / a /.exec(b) }",
    "async function f(){await/ a /.exec(b)}",
  );
  check_module("function* g(){ yield / a / }", "function*g(){yield/ a /}");
}

// ---- Templates ----

#[test]
fn templates() {
  check("x = `a  ${ b } c`", "x=`a  ${b} c`");
  check("x = `a${ `b${ c }d` }e`", "x=`a${`b${c}d`}e`");
  check("x = `${ { a: 1 }.a }`", "x=`${{a:1}.a}`");
  check("x = `${ \"}\" + '`' }`", "x=`${\"}\"+'`'}`");
  check(
    "x = `${ function () { return { a: `}` } }() }`",
    "x=`${function(){return{a:`}`}}()}`",
  );
  check("x = `line1\n  line2`", "x=`line1\n  line2`");
  check("x = `\\`${a}\\${b}`", "x=`\\`${a}\\${b}`");
  check("x = tag `a ${ b }`", "x=tag`a ${b}`");
  check("x = `${a}${b}`\n(c)", "x=`${a}${b}`(c)");
  none("x = `abc");
  none("x = `a${ b `");
  none("x = `a${ b");
  none_module("x = `a${ b");
}

// ---- Strings ----

#[test]
fn strings() {
  check(
    "x = 'it\\'s'  +  \"a \\\"b\\\"\"",
    "x='it\\'s'+\"a \\\"b\\\"\"",
  );
  check("x = 'a\\\nb'", "x='a\\\nb'");
  check("x = 'a\\\r\nb'", "x='a\\\r\nb'");
  check("x = '  //  /* */  '", "x='  //  /* */  '");
  check("x = \"\\\\\" + y", "x=\"\\\\\"+y");
  check("x = 'a\u{2028}b'", "x='a\u{2028}b'");
  none("x = 'abc");
  none("x = 'ab\nc'");
  none("x = \"abc\\\"");
}

// ---- Comments ----

#[test]
fn comments_removed() {
  check("a/**/-/**/-b", "a- -b");
  check("a/**/+/**/+b", "a+ +b");
  check("a /* x */ b", "a b");
  check("a // x\nb", "a\nb");
  check("a = 1 // x\n+ 2", "a=1+2");
  check("return_ /* no newline */ (x)", "return_(x)");
  check("function f(){ return /*\n*/ x }", "function f(){return\nx}");
  check("a /*\n*/ ++b", "a\n++b");
  check("x = 1 /* a */ / 2", "x=1/2");
  check("// only a comment", "");
  none("a /* unterminated");
}

#[test]
fn comments_kept() {
  check("/*! keep me */\nvar a = 1", "/*! keep me */\nvar a=1");
  check(
    "/** @license MIT */ var a = 1",
    "/** @license MIT */var a=1",
  );
  check("// @preserve this\nvar a = 1", "// @preserve this\nvar a=1");
  check("var a = 1 /*! mid */ + 2", "var a=1/*! mid */+2");
  check("x = a / /*! c */ /re/", "x=a/ /*! c *//re/");
  check(
    "function f(){ return /*! c */\nx }",
    "function f(){return/*! c */\nx}",
  );
  check(
    "#!/usr/bin/env node\n// drop\nfoo()",
    "#!/usr/bin/env node\nfoo()",
  );
  check("#!/usr/bin/env node", "#!/usr/bin/env node");
}

// ---- HTML-like comments ----

#[test]
fn html_comments_classic() {
  none("a <!-- b");
  none("x = 1;\n<!-- hidden");
  none("x = 1\n--> hidden");
  none("x = 1\n  /* c */ --> hidden");
  none("--> at start");
  // Not at a line start: a decrement and a comparison.
  check("while (n --> 0) f()", "while(n-->0)f()");
  // Inside strings, templates, regexes and comments they are fine.
  check(
    "x = '<!--' + `-->` + /<!--/.source // <!--",
    "x='<!--'+`-->`+/<!--/.source",
  );
}

#[test]
fn html_comments_module() {
  check_module("a < ! --b", "a<! --b");
  check_module("a <!-- b", "a<! --b");
  check_module("x = y\n--> z", "x=y\n-->z");
}

#[test]
fn never_emits_script_close() {
  check("x = a < /script/i.test(b)", "x=a< /script/i.test(b)");
  check("x = a < /SCRIPT>/.source", "x=a< /SCRIPT>/.source");
  // No new `</` of any kind: it could end a `<noscript>` read as raw text.
  check("x = a < /noscript>/.source", "x=a< /noscript>/.source");
  none("x = '</script>'");
  none("x = `</SCRIPT>`");
  none("/*! </script> */");
  none_module("x = '</ScRiPt>'");
}

// ---- Numbers, identifiers, punctuators ----

#[test]
fn numbers() {
  check("x = 1..toString()", "x=1..toString()");
  check("x = 1 .toString()", "x=1 .toString()");
  check("x = 1.5.toFixed()", "x=1.5.toFixed()");
  check("x = 0x1F .toString()", "x=0x1F .toString()");
  check(
    "x = 1e-5 + 1E+5 + 1_000 + 1n + .5 + 0b10n + 0o7",
    "x=1e-5+1E+5+1_000+1n+.5+0b10n+0o7",
  );
  check("x = a ? .5 : 1", "x=a?.5:1");
  check("x = 1 in y", "x=1 in y");
  check("x = a - -1", "x=a- -1");
}

#[test]
fn identifiers() {
  check("var café = 1, ünï = café", "var café=1,ünï=café");
  check(
    "var \\u0061bc = 1; \\u{62} = 2",
    "var \\u0061bc=1;\\u{62}=2",
  );
  check("var a\\u{62} in c", "var a\\u{62} in c");
  check("x\u{a0}=\u{3000}y", "x=y");
  check("a\u{2028}b", "a\nb");
  check(
    "class A { #x; has(o) { return #x in o } static #y = 1 }",
    "class A{#x;has(o){return #x in o}static #y=1}",
  );
  check("x = this.#x", "x=this.#x");
  none("x = \\x41");
}

#[test]
fn punctuators() {
  check("a ?. b ?? c", "a?.b??c");
  check("a ??= b; c ||= d; e &&= f", "a??=b;c||=d;e&&=f");
  check("a **= 2 ** b", "a**=2**b");
  check("f = ( a , b ) => a >>> b", "f=(a,b)=>a>>>b");
  check("x = [ ...a, ...b ]", "x=[...a,...b]");
  check(
    "a + +b; a - -b; a+ ++b; a - --b; a++ + b; a-- - b",
    "a+ +b;a- -b;a+ ++b;a- --b;a+++b;a---b",
  );
  check("a = b ! == c", "a=b! ==c");
  check("a = > b", "a= >b");
  check("x = a < < b", "x=a< <b");
  check("x = a ? . b : c", "x=a? .b:c");
  none("@decorator class A {}");
}

// ---- Brackets ----

#[test]
fn unbalanced_brackets() {
  none("f(a");
  none("f(a))");
  none("{ a");
  none("a }");
  none("[a");
  none("a]");
  none("f(a]");
  none("x = { a: (1 }");
  none("x = `${ (a }`");
}

// ---- Context tracking ----

#[test]
fn classes_and_objects() {
  check(
    "class A {\n  a = 1\n  b\n  [c] = 2\n  m() {}\n  n() {}\n}",
    "class A{a=1\nb\n[c]=2\nm(){}n(){}}",
  );
  check(
    "class A {\n  static\n  x\n  static {\n  }\n}",
    "class A{static\nx\nstatic{}}",
  );
  check(
    "class A extends B {\n  get x() { return 1 }\n  set x(v) {}\n}",
    "class A extends B{get x(){return 1}set x(v){}}",
  );
  check(
    "x = { get a() { return 1 }, set a(v) {}, async *b() {}, [c]: 1 }",
    "x={get a(){return 1},set a(v){},async*b(){},[c]:1}",
  );
  check(
    "x = { if: 1, class: 2, function: 3, return: 4 }\n/ 2 / y",
    "x={if:1,class:2,function:3,return:4}/2/y",
  );
  check(
    "class A extends mix({ a: 1 }) {}\n/ a /.test(b)",
    "class A extends mix({a:1}){}/ a /.test(b)",
  );
}

#[test]
fn modules() {
  check_module("import a from \"a\"\n(b)()", "import a from\"a\"\n(b)()");
  check_module("import \"a\"\n[b].map(c)", "import\"a\"\n[b].map(c)");
  check_module("export { a, b }\n(c)()", "export{a,b}\n(c)()");
  check_module("export default { a }\n/ b / c", "export default{a}/b/c");
  check_module(
    "export default function () {}\n/ a /.test(b)",
    "export default function(){}/ a /.test(b)",
  );
  check_module(
    "import j from \"./j.json\" with { type: \"json\" }\n(c)()",
    "import j from\"./j.json\"with{type:\"json\"}\n(c)()",
  );
}

// ---- Realistic script ----

const REALISTIC: &str = r#"/*! widget v1.2 | MIT */
(function (global) {
  'use strict'

  // Default options.
  var defaults = {
    selector: '.widget',
    delay: 250,   // ms
    pattern: /^\s*(\d+)\s*px$/i,
    template: `<div class="w">${'x'}</div>`
  }

  /**
   * Merge plain objects.
   */
  function extend(target) {
    for (var i = 1; i < arguments.length; i++) {
      var src = arguments[i]
      for (var key in src) {
        if (Object.prototype.hasOwnProperty.call(src, key)) target[key] = src[key]
      }
    }
    return target
  }

  function parsePx(value) {
    var m = defaults.pattern.exec(value)
    return m ? +m[1] : NaN
  }

  class Widget {
    #timer = null
    count = 0

    constructor(el, opts) {
      this.el = el
      this.opts = extend({}, defaults, opts)
      this.ratio = this.el.offsetWidth / this.el.offsetHeight / 2
    }

    schedule(fn) {
      clearTimeout(this.#timer)
      this.#timer = setTimeout(() => {
        this.count++
        fn(this)
      }, this.opts.delay)
    }

    render(items = []) {
      const html = items
        .filter(item => item && !item.hidden)
        .map((item, i) => `<li data-i="${i}">${item.label ?? '?'}</li>`)
        .join('')
      this.el.innerHTML = `<ul>${html}</ul>`
      return html.length > 0
    }

    static create(sel) {
      return [...document.querySelectorAll(sel)].map(el => new Widget(el))
    }
  }

  async function load(url) {
    try {
      const res = await fetch(url)
      if (!res.ok) throw new Error(`HTTP ${res.status}`)
      return await res.json()
    } catch (err) {
      console.warn('load failed:', err.message)
      return null
    } finally {
      i = 0
    }
  }

  var i = 0
  global.Widget = Widget
  global.parsePx = parsePx
  global.load = load
})(typeof window !== 'undefined' ? window : this)
"#;

#[test]
fn realistic_script() {
  assert!(REALISTIC.lines().count() >= 80);
  check(
        REALISTIC,
        "/*! widget v1.2 | MIT */\n(function(global){'use strict'\nvar defaults={selector:'.widget',delay:250,pattern:/^\\s*(\\d+)\\s*px$/i,template:`<div class=\"w\">${'x'}</div>`}\nfunction extend(target){for(var i=1;i<arguments.length;i++){var src=arguments[i]\nfor(var key in src){if(Object.prototype.hasOwnProperty.call(src,key))target[key]=src[key]}}return target}function parsePx(value){var m=defaults.pattern.exec(value)\nreturn m?+m[1]:NaN}class Widget{#timer=null\ncount=0\nconstructor(el,opts){this.el=el\nthis.opts=extend({},defaults,opts)\nthis.ratio=this.el.offsetWidth/this.el.offsetHeight/2}schedule(fn){clearTimeout(this.#timer)\nthis.#timer=setTimeout(()=>{this.count++\nfn(this)},this.opts.delay)}render(items=[]){const html=items.filter(item=>item&&!item.hidden).map((item,i)=>`<li data-i=\"${i}\">${item.label??'?'}</li>`).join('')\nthis.el.innerHTML=`<ul>${html}</ul>`\nreturn html.length>0}static create(sel){return[...document.querySelectorAll(sel)].map(el=>new Widget(el))}}async function load(url){try{const res=await fetch(url)\nif(!res.ok)throw new Error(`HTTP ${res.status}`)\nreturn await res.json()}catch(err){console.warn('load failed:',err.message)\nreturn null}finally{i=0}}var i=0\nglobal.Widget=Widget\nglobal.parsePx=parsePx\nglobal.load=load})(typeof window!=='undefined'?window:this)",
    );
}

#[test]
fn large_input_is_linear() {
  let big = REALISTIC.repeat(300); // ~500 KB
  let start = std::time::Instant::now();
  let out = minify(&big, false).expect("minifies");
  assert!(out.len() < big.len());
  assert!(
    start.elapsed() < std::time::Duration::from_secs(5),
    "took {:?}",
    start.elapsed()
  );
}

#[test]
fn deep_input_fits_a_small_thread_stack() {
  // Nesting is kept on the heap, so any depth fits a small stack, in debug
  // builds too, whose frames are several times larger.
  let n = 100_000;
  let run = move || {
    for src in [
      "(".repeat(n),
      "[".repeat(n) + &"]".repeat(n),
      "{".repeat(n),
      "`${".repeat(n),
      "f(function(){".repeat(5000),
    ] {
      let _ = minify(&src, false);
    }
  };
  std::thread::Builder::new()
    .stack_size(64 << 10)
    .spawn(run)
    .unwrap()
    .join()
    .unwrap();
}
