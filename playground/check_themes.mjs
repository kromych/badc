// Check the color schemes: each `html[data-theme=...]` block in style.css
// defines exactly the color variables `:root` does, the picker in index.html
// offers exactly those schemes, and the WCAG 2.x ratios hold. Text -- `--text`,
// muted, faint, syntax and status colors on the surfaces, the line bands, a
// highlighted row and the status tints, and `--on-accent` and `--on-err` on
// their fills -- is at least 4.5:1, and 7:1 except muted and faint text in a
// high-contrast scheme; icons and the focus ring are at least 3:1, and in a
// high-contrast scheme borders and the active-line marker too.
//   node playground/check_themes.mjs
import { readFile } from "node:fs/promises";

const SITE = new URL("./site/", import.meta.url);
const css = await readFile(new URL("style.css", SITE), "utf8");
const html = await readFile(new URL("index.html", SITE), "utf8");

const SURFACES = ["--bg", "--bg-elev", "--bg-panel", "--bg-input"];
const BANDS = ["--band-0", "--band-1", "--band-2", "--band-3", "--band-4", "--band-5", "--band-6", "--band-7", "--band-active"];
const STATUS = [["--accent", "--accent-soft"], ["--ok", "--ok-soft"], ["--warn", "--warn-soft"], ["--err", "--err-soft"]];
const HC_PREFIX = "high-contrast-";

function parseColor(v) {
  const s = v.trim().toLowerCase();
  let m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/.exec(s);
  if (m) {
    const h = m[1].length === 3 ? [...m[1]].map((c) => c + c).join("") : m[1];
    return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(1);
  }
  m = /^rgba?\(\s*([\d.]+)\s*,\s*([\d.]+)\s*,\s*([\d.]+)\s*(?:,\s*([\d.]+)\s*)?\)$/.exec(s);
  if (m) return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]];
  return null;
}

function over(fg, bg) {
  const a = fg[3];
  return [0, 1, 2].map((i) => fg[i] * a + bg[i] * (1 - a)).concat(1);
}

function luminance(c) {
  const lin = (v) => {
    const s = v / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
}

function ratio(a, b) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

function declarations(body) {
  const vars = new Map();
  for (const m of body.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/g)) vars.set(m[1], m[2].trim());
  return vars;
}

const blocks = new Map();
for (const m of css.matchAll(/^(:root|html\[data-theme="([a-z0-9-]+)"\])\s*\{([^}]*)\}/gm)) {
  const id = m[2] ?? ":root";
  if (blocks.has(id)) throw new Error(`style.css: ${id} is defined twice`);
  blocks.set(id, declarations(m[3]));
}
const root = blocks.get(":root");
if (!root) throw new Error("style.css: no :root block");
const colorVars = [...root].filter(([, v]) => parseColor(v)).map(([k]) => k);

const failures = [];
const fail = (msg) => failures.push(msg);

// The :root palette is the dark scheme; every other scheme is a block.
const schemes = new Map([["dark", root]]);
for (const [id, vars] of blocks) {
  if (id === ":root") continue;
  if (id === "dark") fail("dark: the :root block is the dark scheme; it has no block of its own");
  const missing = colorVars.filter((k) => !vars.has(k));
  const extra = [...vars.keys()].filter((k) => !colorVars.includes(k));
  if (missing.length) fail(`${id}: missing ${missing.join(", ")}`);
  if (extra.length) fail(`${id}: not a :root color variable: ${extra.join(", ")}`);
  schemes.set(id, vars);
}

const picker = /<select[^>]*id="set-theme"[^>]*>([\s\S]*?)<\/select>/.exec(html);
if (!picker) {
  fail('index.html: no <select id="set-theme">');
} else {
  const offered = [...picker[1].matchAll(/<option value="([a-z0-9-]+)"/g)].map((m) => m[1]);
  for (const id of offered) {
    if (id !== "system" && !schemes.has(id)) fail(`index.html offers "${id}", which style.css does not define`);
  }
  for (const id of schemes.keys()) {
    if (!offered.includes(id)) fail(`style.css defines "${id}", which the picker does not offer`);
  }
  if (!offered.includes("system")) fail("index.html: the picker does not offer system");
}

function minOver(vars, fgNames, bgColors) {
  let best = { r: Infinity, fg: "", bg: "" };
  for (const f of fgNames) {
    const fg = parseColor(vars.get(f) ?? root.get(f));
    for (const [bgName, bg] of bgColors) {
      const r = ratio(over(fg, bg), bg);
      if (r < best.r) best = { r, fg: f, bg: bgName };
    }
  }
  return best;
}

const rows = [];
for (const [id, vars] of schemes) {
  const color = (k) => parseColor(vars.get(k) ?? root.get(k));
  const hc = id.startsWith(HC_PREFIX);
  const surfaces = SURFACES.map((k) => [k, color(k)]);
  const input = color("--bg-input");
  const code = surfaces.concat(BANDS.map((k) => [`${k} on --bg-input`, over(color(k), input)]));
  const tinted = (soft) => surfaces.map(([k, c]) => [`${soft} over ${k}`, over(color(soft), c)]);
  const syntax = colorVars.filter((k) => k.startsWith("--syn-") || k.startsWith("--asm-"));
  const dim = ["--syn-cmt", "--asm-comment", "--asm-hex"];
  const onTint = STATUS.map(([fg, soft]) => minOver(vars, [fg], tinted(soft))).reduce((x, y) => (y.r < x.r ? y : x));
  // [name, weakest pair, floor in a high-contrast scheme]
  const text = [
    ["text", minOver(vars, ["--text"], code), 7],
    ["highlighted row", minOver(vars, ["--text"], tinted("--accent-soft")), 7],
    ["muted text", minOver(vars, ["--text-muted"], surfaces), 4.5],
    ["faint text", minOver(vars, ["--text-faint"], surfaces), 4.5],
    ["syntax", minOver(vars, syntax.filter((k) => !dim.includes(k)), code), 7],
    ["comments and hex", minOver(vars, dim, code), 7],
    ["status", minOver(vars, STATUS.map(([k]) => k), surfaces), 7],
    ["status on its tint", onTint, 7],
    ["on-accent", minOver(vars, ["--on-accent"], [["--accent", color("--accent")]]), 7],
    ["on-err", minOver(vars, ["--on-err"], [["--err", color("--err")]]), 7],
  ];
  const header = [["--bg-elev", color("--bg-elev")]];
  const graphics = [
    ["header icon", minOver(vars, ["--text-muted"], header), true],
    ["focus ring", minOver(vars, ["--accent"], header.concat([["--bg-input", input]])), true],
    ["border", minOver(vars, ["--border"], surfaces), hc],
    ["active-line marker", minOver(vars, ["--band-active-border"], [["--bg-input", input]]), hc],
  ];
  rows.push({ id, text, graphics });
  const need = (what, got, min) => {
    if (got.r < min) fail(`${id}: ${what} ${got.fg} on ${got.bg} is ${got.r.toFixed(2)}:1, under ${min}:1`);
  };
  for (const [what, got, hcMin] of text) need(what, got, hc ? hcMin : 4.5);
  for (const [what, got, checked] of graphics) if (checked) need(what, got, 3);
}

const fmt = (x) => x.r.toFixed(2);
const cols = rows[0].text.concat(rows[0].graphics).map(([what]) => what);
console.log(`| scheme | ${cols.join(" | ")} |`);
console.log(`|---|${cols.map(() => "---|").join("")}`);
for (const r of rows) {
  const cells = r.text.concat(r.graphics).map(([, got]) => (got.fg.startsWith("--syn-") || got.fg.startsWith("--asm-") ? `${fmt(got)} ${got.fg}` : fmt(got)));
  console.log(`| ${r.id} | ${cells.join(" | ")} |`);
}
if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`${schemes.size} schemes, ${colorVars.length} color variables each`);
