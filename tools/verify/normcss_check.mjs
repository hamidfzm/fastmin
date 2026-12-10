// Checks the CSS text normaliser in equiv.mjs: it must hide only differences
// that carry no meaning. Run: node tools/verify/normcss_check.mjs
import { readFileSync } from "node:fs";
const src = readFileSync(process.argv[2] ?? new URL("equiv.mjs", import.meta.url), "utf8");
const normCss = new Function(src.match(/function normCss[\s\S]*?\n}\n/)[0] + "return normCss;")();
let bad = 0;
const t = (a, b, want) => {
  if ((normCss(a) === normCss(b)) !== want) { bad++; console.log("FAIL", JSON.stringify([a, b, normCss(a), normCss(b)])); }
};
t("f(a , b)", "f(a,b)", true);
t("a b", "ab", false);
t('content: "a , b"', 'content: "a,b"', false);
t("x:  1px   2px", "x: 1px 2px", true);
t("x: 1px 2px", "x: 1px2px", false);
t('u: "a\\" , b"', 'u: "a\\",b"', false);
t("g( var(--a) 0 1px , transparent )", "g(var(--a) 0 1px,transparent)", true);

t("@media (x: 3/2)", "@media (x:3/2)", true);
t("a :hover", "a:hover", false);
t("font: 0.75rem/1 var(--f)", "font: .75rem/1 var(--f)", true);
t("calc(var(--a)* .8)", "calc(var(--a)*.8)", true);
t("calc(var(--a)/ 100 * 6)", "calc(var(--a)/100*6)", true);
t("calc(1px + 2px)", "calc(1px+2px)", false);
t("x: 10.5px", "x: 1.5px", false);
t("x: a0.5", "x: a.5", false);
t('content: "0.5"', 'content: ".5"', false);
t("width: -0.5em", "width: -.5em", true);
t("a{b:c}", "a{b: c}", false);

t('var(--a, "x")', 'var(--a,"x")', true);
t('"x" , b', '"x",b', true);

t(".a\\'x { b: c , d }", ".a\\'x{b:c,d}", false);
t(".a\\'x { b: f( c , d ) }", ".a\\'x { b: f(c,d) }", true);
t(".a\\'x .b", ".a\\'x.b", false);

t("a (b)", "a(b)", false);
t("and (x)", "and(x)", false);
t("calc(1px + (2px))", "calc(1px +(2px))", true);
t("f(a) (b)", "f(a)(b)", true);

if (bad) process.exit(1);
console.log("normCss checks passed");
