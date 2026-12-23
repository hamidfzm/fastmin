use fastmin_html::{minify, Cfg};

// rustc 1.91 to 1.98 (LLVM 21 and 22) can compile a recursive function as if
// one of its arguments never changed: https://github.com/llvm/llvm-project/issues/219503.
// In 0.1.0 that lost the parent of the open element, so `<rt>`, `<rp>` and
// `<optgroup>` nested instead of closing the one before. Only `--release`
// builds show it, and the standard test harness hides it, hence a plain `main`.
// This can still pass on an affected build: whether the bug shows depends on the
// code around it. The Python tests check the built module, and are the real guard.
fn main() {
  for (src, want) in [
    ("<ruby><rt><rt></rt>x</rt>e", "<ruby><rt><rt></rt>xe"),
    ("<ruby><rp><rp></rp>x</rp>e", "<ruby><rp><rp></rp>xe"),
    (
      "<select><optgroup><optgroup></optgroup>x</optgroup>e",
      "<select><optgroup><optgroup></optgroup>xe",
    ),
    (
      "<ruby><rt>a<rt>b</rt><rt>c</rt></ruby>",
      "<ruby><rt>a<rt>b<rt>c</ruby>",
    ),
    (
      "<ruby>x<rp>(<rp>)</rp><rt>y</rt></ruby>",
      "<ruby>x<rp>(<rp>)<rt>y</ruby>",
    ),
  ] {
    let got = minify(src.as_bytes(), &Cfg::new());
    assert_eq!(String::from_utf8_lossy(&got), want, "input: {src}");
  }
}
