"""Write (source, minified) pairs as JSONL for equiv.mjs.

    python tools/verify/pairs.py fastmin|minify_html FILES_LIST [OPTIONS_JSON] > pairs.jsonl

FILES_LIST holds one HTML path per line. OPTIONS_JSON defaults to CSS and JS
minification on.
"""

import json
import sys

engine, listing = sys.argv[1], sys.argv[2]
options = json.loads(sys.argv[3]) if len(sys.argv) > 3 else {"minify_css": True, "minify_js": True}
if engine == "fastmin":
    from fastmin import minify_html as minify
else:
    from minify_html import minify

for path in filter(None, open(listing).read().split("\n")):
    try:
        src = open(path, encoding="utf-8").read()
    except (UnicodeDecodeError, OSError):
        continue
    try:
        out = minify(src, **options)
    except BaseException as e:  # upstream raises PanicException on Rust panics
        print(f"{path}: {type(e).__name__}: {e}", file=sys.stderr)
        continue
    print(json.dumps({"id": path, "src": src, "min": out}))
