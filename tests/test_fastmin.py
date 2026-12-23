"""Tests for the installed fastmin package. Standard library only.

Run against an installed wheel, from outside the source tree:
    python -m unittest discover -s tests
"""

import json
import os
import sys
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor

import fastmin

ALL = {"minify_css": True, "minify_js": True}
# CPUs this process may run on (3.13+ respects affinity and cgroup pinning).
CPUS = getattr(os, "process_cpu_count", os.cpu_count)() or 1


class Api(unittest.TestCase):
    def test_str_in_str_out(self):
        self.assertEqual(fastmin.minify_html("<p>  a  </p>"), "<p>a")

    def test_bytes_in_bytes_out(self):
        self.assertEqual(fastmin.minify_html(b"<p>  a  </p>"), b"<p>a")
        self.assertEqual(fastmin.minify_html(bytearray(b"<p> a </p>")), b"<p>a")

    def test_empty(self):
        self.assertEqual(fastmin.minify_html(""), "")
        self.assertEqual(fastmin.minify_css(""), "")
        self.assertEqual(fastmin.minify_js(""), "")

    def test_rejects_unknown_option(self):
        with self.assertRaises(TypeError):
            fastmin.minify_html("<p>", keep_coments=True)

    def test_rejects_wrong_type(self):
        for fn in (fastmin.minify_html, fastmin.minify_css, fastmin.minify_js):
            with self.assertRaisesRegex(TypeError, "bytes-like object"):
                fn(123)

    def test_options_must_be_bool(self):
        # "no" is truthy: accepting it would turn the option on
        for value in ("no", 1, None):
            with self.assertRaisesRegex(TypeError, "must be True or False"):
                fastmin.minify_html("<p>", keep_comments=value)
        with self.assertRaises(TypeError):
            fastmin.minify_css("a{}", inline="no")
        with self.assertRaises(TypeError):
            fastmin.minify_js("x", module="no")
        self.assertEqual(fastmin.minify_html("<p>a<!--c-->", keep_comments=False), "<p>a")

    def test_every_option_is_accepted(self):
        opts = {name: True for name in fastmin._FLAGS}
        self.assertIsInstance(fastmin.minify_html("<p>a</p>", **opts), str)

    def test_options(self):
        src = "<p>a<!-- c --></p>"
        self.assertEqual(fastmin.minify_html(src), "<p>a")
        self.assertEqual(fastmin.minify_html(src, keep_comments=True), "<p>a<!-- c -->")
        self.assertEqual(fastmin.minify_html(src, keep_closing_tags=True), "<p>a</p>")


class Safety(unittest.TestCase):
    def test_unicode_round_trip(self):
        src = "<p>  سلام   دنیا 🌍  &amp; 日本語 </p>"
        self.assertEqual(fastmin.minify_html(src), "<p>سلام دنیا 🌍 & 日本語")

    def test_invalid_utf8_bytes_do_not_crash(self):
        out = fastmin.minify_html(b"<p>\xff\xfe  x</p><style>a{b:c}\xff</style>", **ALL)
        self.assertIsInstance(out, bytes)
        self.assertIn(b"\xff", out)
        self.assertEqual(fastmin.minify_css(b"a{\xff}"), b"a{\xff}")
        self.assertEqual(fastmin.minify_js(b"x\xff"), b"x\xff")

    def test_nul_bytes(self):
        self.assertIn("\x00", fastmin.minify_html("<p>a\x00b</p>"))

    def test_large_input(self):
        src = "<div>  <p class='a  b'> text  </p>\n</div>" * 20000
        out = fastmin.minify_html(src, **ALL)
        self.assertLess(len(out), len(src))

    def test_long_comment_runs_take_linear_time(self):
        # Whitespace decisions look past comments to the nearest rendered
        # sibling; doing that per node made this input quadratic. Compare two
        # sizes, not a wall-clock bound, so a slow runner cannot fail it.
        def best_time(n):
            src = "<div>" + "<!-- c -->\n" * n + "</div>"
            times = []
            for _ in range(5):
                start = time.perf_counter()
                fastmin.minify_html(src)
                times.append(time.perf_counter() - start)
            return min(times)

        # 32x the input costs 32x when linear, up to ~100x once it outgrows
        # the CPU cache, and ~1000x when quadratic.
        ratio = best_time(32_000) / best_time(1_000)
        self.assertLess(ratio, 300)

    def test_deep_input_fits_a_small_thread_stack(self):
        # A stack overflow kills the process, so every engine must bound its
        # recursion. 512 KiB is below every default thread stack Python uses.
        n = 100_000
        cases = [
            (fastmin.minify_html, "<div>" * n + "x"),
            (fastmin.minify_html, "<div style='a:" + "(" * n + "'>x</div>"),
            (fastmin.minify_html, "\ufeff" * n + "<p>x</p>"),
            (fastmin.minify_css, "a{" * n),
            (fastmin.minify_css, "a{b:" + "(" * n + "}"),
            (fastmin.minify_css, "@media x{" * n),
            (fastmin.minify_js, "(" * n),
            (fastmin.minify_js, "[" * n + "]" * n),
            (fastmin.minify_js, "{" * n),
            (fastmin.minify_js, "`${" * n),
            (fastmin.minify_js, "f(function(){" * 5000),
        ]
        errors = []

        def run():
            for fn, src in cases:
                try:
                    fn(src, **ALL) if fn is fastmin.minify_html else fn(src)
                except Exception as e:  # noqa: BLE001
                    errors.append(e)

        old = threading.stack_size(512 * 1024)
        try:
            t = threading.Thread(target=run)
            t.start()
            t.join()
        finally:
            threading.stack_size(old)
        self.assertEqual(errors, [])

    def test_textarea_and_pre_keep_whitespace(self):
        src = "<textarea>  a   b\n</textarea><pre>  a   b\n</pre>"
        out = fastmin.minify_html(src, **ALL)
        self.assertIn("  a   b\n</textarea>", out)
        self.assertIn("  a   b\n</pre>", out)


    def test_ruby_and_optgroup_end_tags_are_omitted(self):
        # Release builds of 0.1.0 made with rustc 1.91 to 1.98 fail most of
        # these: https://github.com/llvm/llvm-project/issues/219503
        cases = [
            ("<ruby><rt><rt></rt>x</rt>e", "<ruby><rt><rt></rt>xe"),
            ("<ruby><rp><rp></rp>x</rp>e", "<ruby><rp><rp></rp>xe"),
            ("<select><optgroup><optgroup></optgroup>x</optgroup>e",
             "<select><optgroup><optgroup></optgroup>xe"),
            ("<ruby><rt>a<rt>b</rt><rt>c</rt></ruby>",
             "<ruby><rt>a<rt>b<rt>c</ruby>"),
            ("<ruby>x<rp>(<rp>)</rp><rt>y</rt></ruby>",
             "<ruby>x<rp>(<rp>)<rt>y</ruby>"),
            ("<ruby>x<rp>(</rp><rt>y<rp>)</rp></ruby>",
             "<ruby>x<rp>(<rt>y<rp>)</ruby>"),
            ("<select><optgroup><option>a</optgroup><optgroup><option>b"
             "</optgroup></select>",
             "<select><optgroup><option>a<optgroup><option>b</select>"),
        ]
        for src, want in cases:
            self.assertEqual(fastmin.minify_html(src), want, src)


class FlaskHtmlminRegressions(unittest.TestCase):
    """Corruptions the regex CSS step in Flask-HTMLmin 4.0 caused."""

    def test_style_tag_text_inside_script_strings(self):
        src = ("<script>var a='<style>'; // note\nrun();\n"
               "var b='</style>';</script>")
        out = fastmin.minify_html(src, **ALL)
        self.assertNotIn("// note run()", out)
        self.assertIn("run()", out)
        self.assertIn("var b='</style>'", out.replace(" ", "").replace("varb", "var b"))

    def test_data_style_attribute_untouched(self):
        out = fastmin.minify_html('<div data-style="a ; b : c ;"></div>', **ALL)
        self.assertIn("a ; b : c ;", out)

    def test_semicolons_inside_quoted_css_strings(self):
        out = fastmin.minify_html("<p style=\"quotes: ';' ';';\"></p>", **ALL)
        self.assertIn("';' ';'", out.replace("&#39;", "'"))

    def test_spaces_inside_css_strings(self):
        out = fastmin.minify_html('<style>p{content:"a   b"}</style>', **ALL)
        self.assertIn('"a   b"', out)

    def test_style_text_inside_textarea_untouched(self):
        src = "<textarea><style>a  {  b : c }</style></textarea>"
        out = fastmin.minify_html(src, **ALL)
        self.assertIn("<style>a  {  b : c }</style>", out)

    def test_unclosed_style(self):
        out = fastmin.minify_html("<p>x</p><style>a { b: c }", **ALL)
        self.assertIn("<p>x", out)


class BrowserVerifiedCases(unittest.TestCase):
    """Outputs in tools/verify/cases.jsonl were proven equivalent to their
    inputs in Chromium (tools/verify/equiv.mjs). A changed output needs that
    proof again before the file is updated."""

    def test_outputs_are_unchanged(self):
        path = os.path.join(os.path.dirname(__file__), "..", "tools", "verify", "cases.jsonl")
        with open(path, encoding="utf-8") as f:
            cases = [json.loads(line) for line in f if line.strip()]
        self.assertGreater(len(cases), 200)
        for c in cases:
            with self.subTest(c["id"], src=c["src"], opts=c["opts"]):
                self.assertEqual(fastmin.minify_html(c["src"], **c["opts"]), c["min"])


class Threads(unittest.TestCase):
    PAGE = ("<html><head><style>a { color : red ; }</style></head><body>"
            + "<div class='x'>  <p>  hello   world  </p>  </div>\n" * 3000
            + "<script>let  x = 1; // c\n</script></body></html>")

    def test_concurrent_results_match_sequential(self):
        pages = [self.PAGE.replace("hello", f"hello{i}") for i in range(16)]
        expected = [fastmin.minify_html(p, **ALL) for p in pages]
        with ThreadPoolExecutor(16) as pool:
            for _ in range(5):
                got = list(pool.map(lambda p: fastmin.minify_html(p, **ALL), pages))
                self.assertEqual(got, expected)

    @unittest.skipIf(CPUS < 2, "needs 2+ usable CPUs")
    def test_gil_is_released(self):
        # This thread must keep running Python while another thread is inside
        # minify_html; holding the GIL would stop it for the whole call. It
        # takes a clock sample about every millisecond, and the test checks
        # that samples land inside the other thread's calls. That depends on
        # when this thread runs, not how fast, so slow, few or shared CPUs
        # cannot fail it.
        # Each call must be long next to the edges ignored below, so grow the
        # page until a warm call takes 60 ms on this machine.
        page = self.PAGE * 8
        fastmin.minify_html(self.PAGE, **ALL)
        while True:
            t = time.perf_counter()
            fastmin.minify_html(page, **ALL)
            if time.perf_counter() - t >= 0.06:
                break
            page *= 2
        calls = []
        stop = threading.Event()

        def native():
            while not stop.is_set():
                t = time.perf_counter()
                fastmin.minify_html(page, **ALL)
                calls.append((t, time.perf_counter()))

        worker = threading.Thread(target=native)
        worker.start()
        samples = [time.perf_counter()]
        end = samples[0] + 0.6
        while (now := time.perf_counter()) < end:
            if now - samples[-1] >= 0.001:
                samples.append(now)
        stop.set()
        worker.join()

        # A held GIL can still let this thread run up to a switch interval at
        # either end of a call, so only the middle of each call counts.
        edge = 2 * sys.getswitchinterval()
        first, last = samples[0], samples[-1]
        middles = [(max(a + edge, first), min(b - edge, last)) for a, b in calls]
        middles = [(a, b) for a, b in middles if b > a]
        covered = sum(b - a for a, b in middles)
        self.assertGreater(covered, 0.05, ("calls too short to judge", calls))
        hits = sum(1 for s in samples if any(a < s < b for a, b in middles))
        # Released: about one sample per millisecond of call. Held: none.
        self.assertGreater(hits, covered / 0.001 * 0.25, (hits, covered))

if __name__ == "__main__":
    unittest.main()
