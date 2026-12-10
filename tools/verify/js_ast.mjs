// Proves minified JavaScript parses to the same AST as its source.
//
// Input: JSONL {id, src, min_script, min_module}. Each source is parsed with
// Node's bundled acorn as a classic script, or as a module if that fails, and
// the minified text for that mode must give an identical AST (positions and
// raw text ignored). Unparseable sources are counted and skipped.
//   node --expose-internals tools/verify/js_ast.mjs pairs.jsonl

import { createReadStream } from "node:fs";
import { createRequire } from "node:module";
import { createInterface } from "node:readline";

const acorn = createRequire(import.meta.url)("internal/deps/acorn/acorn/dist/acorn");

function ast(text, module) {
  const strip = (n) => {
    if (Array.isArray(n)) return n.map(strip);
    if (n && typeof n === "object") {
      const o = {};
      for (const [k, v] of Object.entries(n)) {
        if (k === "start" || k === "end" || k === "raw") continue;
        o[k] = typeof v === "bigint" ? String(v) : v instanceof RegExp ? String(v) : strip(v);
      }
      return o;
    }
    return n;
  };
  return JSON.stringify(strip(acorn.parse(text, { ecmaVersion: "latest", sourceType: module ? "module" : "script", allowHashBang: true })));
}

let total = 0, skipped = 0, same = 0, unchanged = 0, failed = 0, saved = 0, size = 0;
for await (const line of createInterface({ input: createReadStream(process.argv[2]) })) {
  if (!line.trim()) continue;
  const p = JSON.parse(line);
  total++;
  let module = false, before;
  try { before = ast(p.src, false); } catch {
    try { before = ast(p.src, true); module = true; } catch { skipped++; continue; }
  }
  const min = module ? p.min_module : p.min_script;
  if (min === p.src) unchanged++;
  size += p.src.length;
  saved += p.src.length - min.length;
  let after;
  try { after = ast(min, module); } catch (e) { after = "PARSE ERROR " + e.message; }
  if (after === before) { same++; continue; }
  failed++;
  // Locate the first differing token region for the report.
  let i = 0;
  while (i < before.length && before[i] === after[i]) i++;
  console.log(JSON.stringify({ id: p.id, module, at: i, before: before.slice(Math.max(0, i - 150), i + 150), after: after.slice(Math.max(0, i - 150), i + 150) }));
}
console.error(`files=${total} unparseable=${skipped} same_ast=${same} DIFFERENT=${failed} returned_unchanged=${unchanged} bytes_saved=${(100 * saved / size).toFixed(1)}%`);
