// Proves minified HTML means the same as its source, in a real browser.
//
// Input: JSONL lines {id, src, min, module?} on stdin or a file argument.
// For each pair, both documents are loaded in sandboxed iframes (no scripts,
// no network) in headless Chromium and compared on: quirks mode, element
// tree with attributes, text nodes, rendered innerText, CSSOM of every
// <style> and style attribute (browser-normalized), and the computed style
// of every element (which catches attribute selectors and :empty). Every classic and module
// script is parsed with Node's bundled acorn and the ASTs must be equal,
// which also catches broken automatic semicolon insertion.
//
// Needs only Node 22+ (run with --expose-internals for acorn) and a Chromium
// headless shell (CHROME env var, or the Playwright cache).
//   node --expose-internals tools/verify/equiv.mjs pairs.jsonl > report.jsonl
//
// SCRIPTING=1 parses with scripting on, where <noscript> holds raw text: the
// way visitors see a page. Scripts then run, so use it on script-free inputs.

import { spawn } from "node:child_process";
import { createReadStream, readFileSync, readdirSync, existsSync } from "node:fs";
import { createRequire } from "node:module";
import { homedir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";

const require = createRequire(import.meta.url);
const acorn = require("internal/deps/acorn/acorn/dist/acorn");

function findChrome() {
  if (process.env.CHROME) return process.env.CHROME;
  const cache = join(homedir(), ".cache", "ms-playwright");
  const dirs = existsSync(cache) ? readdirSync(cache).filter((d) => d.startsWith("chromium_headless_shell-")).sort() : [];
  for (const d of dirs.reverse()) {
    for (const sub of readdirSync(join(cache, d))) {
      const p = join(cache, d, sub, "chrome-headless-shell");
      if (existsSync(p)) return p;
    }
  }
  throw new Error("set CHROME to a Chromium headless shell binary");
}

async function connect() {
  const proc = spawn(findChrome(), [
    "--remote-debugging-port=0", "--no-first-run", "--disable-gpu", "--no-sandbox",
    "--disable-background-timer-throttling", "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows",
    "about:blank",
  ], {
    stdio: ["ignore", "ignore", "pipe"],
  });
  const url = await new Promise((res, rej) => {
    let buf = "";
    proc.stderr.on("data", (d) => {
      buf += d;
      const m = buf.match(/DevTools listening on (ws:\/\/\S+)/);
      if (m) res(m[1]);
    });
    proc.on("exit", (c) => rej(new Error(`chrome exited ${c}: ${buf}`)));
  });
  const ws = new WebSocket(url);
  await new Promise((r) => (ws.onopen = r));
  let next = 0;
  const pending = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    const p = m.id && pending.get(m.id);
    if (!p) return;
    pending.delete(m.id);
    m.error ? p.rej(new Error(m.error.message)) : p.res(m.result);
  };
  const send = (method, params = {}, sessionId) =>
    new Promise((res, rej) => {
      const id = ++next;
      pending.set(id, { res, rej });
      ws.send(JSON.stringify({ id, method, params, sessionId }));
    });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  await send("Page.enable", {}, sessionId);
  await send("Page.bringToFront", {}, sessionId);
  await send("Emulation.setFocusEmulationEnabled", { enabled: true }, sessionId);
  await send("Network.enable", {}, sessionId);
  await send("Network.setBlockedURLs", { urls: ["http://*", "https://*", "ws://*", "wss://*", "file://*", "ftp://*"] }, sessionId);
  const evaluate = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }, sessionId);
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  return { evaluate, close: () => (ws.close(), proc.kill()) };
}

// Runs inside the page. Returns a comparable description of a document.
const PAGE = String.raw`
window.describe = async function (html) {
  const f = document.createElement("iframe");
  f.setAttribute("sandbox", "allow-same-origin" + (window.SCRIPTING ? " allow-scripts" : ""));
  f.style.cssText = "width:1024px;height:768px";
  const loaded = new Promise((r) => { f.onload = r; setTimeout(r, 3000); });
  f.srcdoc = html;
  document.body.appendChild(f);
  await loaded;
  const doc = f.contentDocument;
  const EXACT = new Set(["pre", "textarea", "listing", "plaintext", "xmp"]);
  const tree = [], styles = [], scripts = [];
  const PROPS = ["display", "visibility", "position", "float", "color", "background-color", "font-family", "font-size",
    "font-weight", "font-style", "text-decoration-line", "text-transform", "white-space", "list-style-type",
    "border-top-style", "border-top-width", "margin-top", "margin-left", "padding-top", "padding-left", "opacity", "content"];
  const computed = (c) => { const s = getComputedStyle(c); return PROPS.map((p) => s.getPropertyValue(p)).join("|"); };
  const cssOf = (sheet) => { try { return [...sheet.cssRules].map((r) => r.cssText).join("\n"); } catch (e) { return "ERR " + e; } };
  // Text split only by comments is one run of text once the comments go.
  const walk = (n, depth, exact) => {
    let text = null;
    const flush = () => {
      if (text === null) return;
      const t = exact ? text : text.replace(/[ \t\n\f\r]+/g, " ").trim();
      if (t && n.localName !== "style") tree.push({ d: depth, text: t });
      text = null;
    };
    for (const c of n.childNodes) {
      if (c.nodeType === 1) {
        flush();
        const viewport = c.localName === "meta" && (c.getAttribute("name") || "").toLowerCase() === "viewport";
        const attrs = [...c.attributes].filter((a) => a.name !== "style")
          .map((a) => [a.name,
            // The viewport parser treats whitespace as a separator.
            viewport && a.name === "content" ? a.value.replace(/[ \t\n\f\r]+/g, "") : a.value])
          // Attribute order carries no meaning and the minifier sorts them.
          .sort((p, q) => (p[0] < q[0] ? -1 : p[0] > q[0] ? 1 : 0));
        const style = c.getAttribute("style") === null ? null : (c.style ? c.style.cssText : c.getAttribute("style"));
        tree.push({ d: depth, tag: c.localName, ns: c.namespaceURI, attrs, style, cs: computed(c) });
        const name = c.localName;
        // With scripting on, a noscript holds raw text that is never drawn.
        if (window.SCRIPTING && name === "noscript") continue;
        if (name === "style" && c.sheet) styles.push(cssOf(c.sheet));
        if (name === "script") {
          scripts.push({ type: c.getAttribute("type"), text: c.textContent });
          continue;
        }
        if (name === "template" && c.content) walk(c.content, depth + 1, exact);
        walk(c, depth + 1, exact || EXACT.has(name));
      } else if (c.nodeType === 3) {
        text = (text ?? "") + c.data;
      }
    }
    flush();
  };
  walk(doc, 0, false);
  const parsed = new DOMParser().parseFromString(html, "text/html");
  const dt = parsed.doctype;
  const out = { mode: parsed.compatMode + (dt ? " " + [dt.name, dt.publicId, dt.systemId].join("|") : " none"), title: doc.title, text: !doc.body ? null
    // innerText of an unrendered body is its raw textContent, source whitespace included.
    : getComputedStyle(doc.body).display === "none" ? doc.body.textContent.replace(/[ \t\n\r]+/g, " ").trim()
    : doc.body.innerText, tree, styles, scripts };
  f.remove();
  return out;
};
`;

const JS_TYPES = new Set(["", "application/ecmascript", "application/javascript", "application/x-ecmascript", "application/x-javascript",
  "text/ecmascript", "text/javascript", "text/javascript1.0", "text/javascript1.1", "text/javascript1.2", "text/javascript1.3",
  "text/javascript1.4", "text/javascript1.5", "text/jscript", "text/livescript", "text/x-ecmascript", "text/x-javascript", "module"]);

function ast(text, module) {
  const strip = (n) => {
    if (Array.isArray(n)) return n.map(strip);
    if (n && typeof n === "object") {
      const o = {};
      for (const [k, v] of Object.entries(n)) if (k !== "start" && k !== "end" && k !== "raw") o[k] = k === "value" && typeof v === "bigint" ? String(v) : strip(v);
      return o;
    }
    return n;
  };
  try {
    return JSON.stringify(strip(acorn.parse(text, { ecmaVersion: "latest", sourceType: module ? "module" : "script", allowHashBang: true })));
  } catch (e) {
    return null;
  }
}

// Attribute removed by the minifier because it equals the spec default. Only
// <script> and <style> lose such attributes: they never render, so no
// selector can style them differently. Anywhere else a dropped attribute is
// a difference.
const DEFAULTS = JSON.parse(readFileSync(new URL("../../crates/html/data/html-data_2023013104.0.0.json", import.meta.url)));
function redundant(tag, ns, name, value) {
  if (ns !== "http://www.w3.org/1999/xhtml" || (tag !== "script" && tag !== "style")) return false;
  // Browsers strip whitespace from `type` before matching it.
  const type = value.trim().toLowerCase();
  if (tag === "script" && name === "type" && JS_TYPES.has(type) && type !== "module") return true;
  const space = ns === "http://www.w3.org/2000/svg" ? "svg" : "html";
  const byTag = DEFAULTS.attributes[name]?.[space];
  const cfg = byTag && (byTag["*"] || byTag[tag]);
  if (!cfg) return false;
  const v = cfg.caseInsensitive ? value.toLowerCase() : value;
  return (cfg.redundantIfEmpty && v.trim() === "") || (cfg.defaultValue !== undefined && v.trim() === cfg.defaultValue);
}

// Values the spec gives the same meaning.
const BOOLEAN = new Set(Object.entries(DEFAULTS.attributes)
  .filter(([, nss]) => Object.values(nss).some((tags) => Object.values(tags).some((c) => c.boolean)))
  .map(([name]) => name).concat(["hidden", "crossorigin"]));
function sameValue(ns, name, v, w) {
  if (v === w) return true;
  if (BOOLEAN.has(name) && w === "") {
    const l = v.toLowerCase();
    return l === "" || l === name || (name === "crossorigin" && l === "anonymous");
  }
  // SVG path data: whitespace runs are separators, leading and trailing ones are ignored.
  const path = (s) => s.replace(/[ \t\n\r]+/g, " ").trim();
  return ns === "http://www.w3.org/2000/svg" && name === "d" && path(v) === path(w);
}

function diffTree(a, b) {
  if (a.length !== b.length) {
    const i = a.findIndex((x, k) => JSON.stringify(x) !== JSON.stringify(b[k]));
    return `node count ${a.length} vs ${b.length}; first difference at ${i}: ${JSON.stringify(a[i])} vs ${JSON.stringify(b[i])}`;
  }
  for (let i = 0; i < a.length; i++) {
    const x = a[i], y = b[i];
    if (x.text !== undefined || y.text !== undefined) {
      if (x.text !== y.text || x.d !== y.d) return `text ${JSON.stringify(x)} vs ${JSON.stringify(y)}`;
      continue;
    }
    if (x.tag !== y.tag || x.ns !== y.ns || x.d !== y.d) return `element ${JSON.stringify(x)} vs ${JSON.stringify(y)}`;
    if (normCss(x.style) !== normCss(y.style)) return `style attr on <${x.tag}>: ${JSON.stringify(x.style)} vs ${JSON.stringify(y.style)}`;
    if (x.cs !== y.cs) return `computed style of <${x.tag}> at ${i}: ${x.cs} vs ${y.cs}`;
    const ma = new Map(x.attrs), mb = new Map(y.attrs);
    for (const [k, v] of ma) {
      if (!mb.has(k)) {
        if (!redundant(x.tag, x.ns, k, v)) return `attr ${k}=${JSON.stringify(v)} dropped from <${x.tag}>`;
      } else if (!sameValue(x.ns, k, v, mb.get(k))) {
        return `attr ${k} on <${x.tag}>: ${JSON.stringify(v)} vs ${JSON.stringify(mb.get(k))}`;
      }
    }
    for (const k of mb.keys()) if (!ma.has(k)) return `attr ${k} added to <${x.tag}>`;
  }
  return null;
}

// The CSSOM keeps some text as written: values that use var(), custom
// properties, and unknown media features. Once used they are tokens again,
// so these differences carry no meaning and are normalised away (outside
// strings only): whitespace runs, whitespace next to `,` `(` `)`, around `*`
// and `/` inside brackets (calc), around `:` in at-rule preludes, and the
// leading zero of `0.5`. Whitespace between two tokens that would merge
// still counts.
function normCss(s) {
  if (s === null) return s;
  // An array and the last two characters in variables: reading the end of a
  // growing string flattens it every time, which is quadratic.
  const out = [];
  let depth = 0, prelude = false, space = false, prev = "", prev2 = "";
  const push = (t) => { out.push(t); prev2 = t.length > 1 ? t[t.length - 2] : prev; prev = t[t.length - 1]; };
  const identChar = /[A-Za-z0-9_\u0080-￿]/;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '"' || c === "'") {
      if (space && out.length && !",()".includes(prev)) push(" ");
      space = false;
      let j = i + 1;
      while (j < s.length && s[j] !== c) j += s[j] === "\\" ? 2 : 1;
      push(s.slice(i, j + 1));
      i = j;
      continue;
    }
    if (/\s/.test(c)) { space = true; continue; }
    if (c === "\\") {
      // An escape such as `\'` in a selector is part of an identifier, not a quote.
      if (space && out.length) push(" ");
      space = false;
      push(s.slice(i, i + 2));
      i++;
      continue;
    }
    if (c === "@") prelude = /^@(media|supports|container|import)\b/.test(s.slice(i, i + 12));
    if (c === "{" || c === ";") prelude = false;
    // A space before `(` matters after an identifier: `a (b)` is not the function `a(b)`.
    const tight = ",()".includes(prev) || ",)".includes(c) || (c === "(" && !identChar.test(prev) && prev !== "-")
      || (depth > 0 && ("*/".includes(prev) || "*/".includes(c)))
      || (prelude && depth > 0 && (prev === ":" || c === ":"));
    if (space && out.length && !tight) push(" ");
    space = false;
    if (c === "(") depth++;
    if (c === ")") depth = Math.max(0, depth - 1);
    if (c === "0" && s[i + 1] === "." && /\d/.test(s[i + 2] ?? "")
      && !identChar.test(prev) && prev !== "." && !(prev === "-" && identChar.test(prev2))) continue;
    push(c);
  }
  return out.join("");
}

function firstDiff(x, y) {
  let i = 0;
  while (i < x.length && x[i] === y[i]) i++;
  return `at ${i}:\n  ${JSON.stringify(x.slice(Math.max(0, i - 80), i + 80))}\n  ${JSON.stringify(y.slice(Math.max(0, i - 80), i + 80))}`;
}

function compare(a, b) {
  const problems = [];
  if (a.mode !== b.mode) problems.push(`compatMode ${a.mode} vs ${b.mode}`);
  if (a.title !== b.title) problems.push(`title ${JSON.stringify(a.title)} vs ${JSON.stringify(b.title)}`);
  if (a.text !== b.text) {
    const i = [...a.text ?? ""].findIndex((c, k) => c !== [...b.text ?? ""][k]);
    problems.push(`innerText differs at ${i}: ${JSON.stringify((a.text ?? "").slice(Math.max(0, i - 40), i + 40))} vs ${JSON.stringify((b.text ?? "").slice(Math.max(0, i - 40), i + 40))}`);
  }
  const t = diffTree(a.tree, b.tree);
  if (t) problems.push(t);
  if (a.styles.length !== b.styles.length) problems.push(`style element count ${a.styles.length} vs ${b.styles.length}`);
  else a.styles.forEach((s, i) => { if (normCss(s) !== normCss(b.styles[i])) problems.push(`CSSOM of <style> #${i} differs ${firstDiff(normCss(s), normCss(b.styles[i]))}`); });
  if (a.scripts.length !== b.scripts.length) problems.push(`script count ${a.scripts.length} vs ${b.scripts.length}`);
  else a.scripts.forEach((s, i) => {
    const y = b.scripts[i];
    const type = (s.type ?? "").trim().toLowerCase();
    if (JS_TYPES.has(type)) {
      const before = ast(s.text, type === "module");
      if (before === null) { if (y.text.trim() !== s.text.trim()) problems.push(`script #${i} does not parse but was changed`); return; }
      if (ast(y.text, type === "module") !== before) problems.push(`script #${i} AST differs:\n  ${s.text.slice(0, 200)}\n  ${y.text.slice(0, 200)}`);
    } else if (y.text !== s.text && y.text !== s.text.trim()) {
      problems.push(`non-JS script #${i} (type ${s.type}) changed`);
    }
  });
  return problems;
}

const browser = await connect();
await browser.evaluate(PAGE);
await browser.evaluate(`window.SCRIPTING = ${Boolean(process.env.SCRIPTING)}`);
// Created only now: lines emitted before iteration starts would be lost.
const input = createInterface({ input: process.argv[2] ? createReadStream(process.argv[2]) : process.stdin });
let total = 0, failed = 0;
for await (const line of input) {
  if (!line.trim()) continue;
  const pair = JSON.parse(line);
  total++;
  let problems;
  try {
    const a = await browser.evaluate(`describe(${JSON.stringify(pair.src)})`);
    const b = await browser.evaluate(`describe(${JSON.stringify(pair.min)})`);
    problems = compare(a, b);
  } catch (e) {
    problems = ["harness error: " + e.message];
  }
  if (problems.length) {
    failed++;
    process.stdout.write(JSON.stringify({ id: pair.id, problems }) + "\n");
  }
}
process.stderr.write(`checked=${total} not_equivalent=${failed}\n`);
browser.close();
