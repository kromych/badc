// Check the color schemes: each `html[data-theme=...]` block in style.css
// defines exactly the color variables `:root` does, the picker in index.html
// offers exactly those schemes, and the WCAG 2.x ratios hold. Text on its
// grounds, every tint it is drawn on (`TINTED`) and the selection, and
// `--on-accent` and `--on-err` on their fills, is at least 4.5:1, and 7:1
// except muted and faint text in a high-contrast scheme; under the selection
// over a tint, a step lower: 3:1, and 4.5:1 for 7:1. Icons and the focus ring
// are at least 3:1, and in a high-contrast scheme borders and the active-line
// marker too.
//   node playground/check_themes.mjs
import { readFile } from "node:fs/promises";

const SITE = new URL("./site/", import.meta.url);
const css = await readFile(new URL("style.css", SITE), "utf8");
const html = await readFile(new URL("index.html", SITE), "utf8");

const SURFACES = ["--bg", "--bg-elev", "--bg-panel", "--bg-input"];
const BANDS = ["--band-0", "--band-1", "--band-2", "--band-3", "--band-4", "--band-5", "--band-6", "--band-7", "--band-active"];
const STATUS = [["--accent", "--accent-soft"], ["--ok", "--ok-soft"], ["--warn", "--warn-soft"], ["--err", "--err-soft"]];
const DIM = ["--syn-cmt", "--asm-comment", "--asm-hex"];
const EDITOR = ["--bg-input", "--bg-readonly"];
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

// A value's color: a literal, a var() reference, or a two-color
// color-mix(in srgb, ...) mixed with premultiplied alpha (CSS Color 5).
function resolve(value, vars, depth = 0) {
  const v = (value ?? "").trim();
  if (v === "transparent") return [0, 0, 0, 0];
  const lit = parseColor(v);
  if (lit || depth > 8) return lit;
  let m = /^var\((--[a-z0-9-]+)\)$/.exec(v);
  if (m) return resolve(vars.get(m[1]) ?? root.get(m[1]), vars, depth + 1);
  m = /^color-mix\(in srgb,\s*(.+?)(?:\s+([\d.]+)%)?,\s*(.+?)(?:\s+([\d.]+)%)?\)$/.exec(v);
  if (!m) return null;
  const [a, b] = [resolve(m[1], vars, depth + 1), resolve(m[3], vars, depth + 1)];
  if (!a || !b) return null;
  const p = m[2] !== undefined ? m[2] / 100 : m[4] !== undefined ? 1 - m[4] / 100 : 0.5;
  const alpha = a[3] * p + b[3] * (1 - p);
  if (alpha === 0) return [0, 0, 0, 0];
  return [0, 1, 2].map((i) => (a[i] * a[3] * p + b[i] * b[3] * (1 - p)) / alpha).concat(alpha);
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

const SYNTAX = colorVars.filter((k) => k.startsWith("--syn-") || k.startsWith("--asm-"));
const CODE = ["--text", ...SYNTAX];
// Code is on EDITOR: --syn-* in the editor, --asm-* in the listings; PANEL_CODE also on surfaces.
const [EDITOR_CODE, LISTING] = ["--asm-", "--syn-"].map((p) => CODE.filter((k) => !k.startsWith(p)));
const PANEL_CODE = ["--syn-fn", "--syn-type", "--syn-num", "--syn-str", "--syn-kw", "--asm-reg"];
const groundsOf = (f) =>
  !CODE.includes(f) ? SURFACES : f === "--text" || PANEL_CODE.includes(f) ? SURFACES.concat("--bg-readonly") : EDITOR;
// The tints text is drawn on: [tint, grounds, text colors, where]. The editor's
// selection is above the text, the page's under it, and the gutter has none.
const TINTED = [
  ...["--dbg-pc-bg", "--dbg-caller-bg", ...BANDS].map((t) => [t, EDITOR, EDITOR_CODE, "editor"]),
  ...BANDS.map((t) => [t, ["--bg-input"], LISTING, "page"]),
  ["--band-active", ["--bg-panel"], ["--accent"], "gutter"],
  ["--dbg-pc-bg", ["--bg-panel"], ["--warn"], "gutter"],
  ["--dbg-caller-bg", ["--bg-panel"], ["--accent"], "gutter"],
  ["--accent-soft", SURFACES, ["--text", "--text-muted", "--text-faint", "--syn-fn", "--accent"], "page"],
  ["--ok-soft", SURFACES, ["--text", "--text-muted", "--ok"], "page"],
  ["--warn-soft", SURFACES, ["--text", "--warn"], "page"],
  ["--err-soft", SURFACES, ["--text", "--text-muted", "--err"], "page"],
  ["--dbg-changed-bg", SURFACES, ["--text", "--text-muted", "--text-faint", "--syn-fn", "--syn-type", "--syn-num", "--syn-str", "--syn-kw", "--asm-reg"], "page"],
];

// Every translucent background a rule paints is measured or carries no text.
const NO_TEXT = ["--dbg-bp-ghost"];
const covered = new Set([...TINTED.map(([t]) => t), "--selection", ...NO_TEXT]);
for (const [, sel, decls] of css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
  for (const [, v] of decls.matchAll(/(?<![-\w])background(?:-color)?\s*:\s*([^;]+?)\s*(?:!important)?\s*(?:;|$)/g)) {
    const k = /^var\((--[a-z0-9-]+)\)$/.exec(v)?.[1];
    const c = resolve(v, root);
    if (c && c[3] > 0 && c[3] < 1 && !covered.has(k) && !sel.includes("::backdrop")) {
      fail(`style.css: ${sel.trim()} paints ${v}, which no measured pair covers`);
    }
  }
}

// The weakest pair of the colors `fgs` on their grounds, tints and the
// selection; or, `selected`, under the selection over each tint. The editor's
// selection is a veil over text and ground (the third member).
function weakest(vars, fgs, selected = false) {
  const color = (k) => resolve(vars.get(k) ?? root.get(k), vars) ?? fail(`${k} is not a color`) ?? [0, 0, 0, 1];
  const sel = color("--selection");
  let best = { r: Infinity, fg: "", bg: "" };
  for (const f of fgs) {
    const grounds = [];
    if (!selected) {
      for (const k of groundsOf(f)) {
        grounds.push([k, color(k)]);
        if (k !== "--bg-readonly") grounds.push([`--selection over ${k}`, over(sel, color(k))]);
      }
      if (EDITOR_CODE.includes(f)) for (const k of EDITOR) grounds.push([`the editor's --selection over ${k}`, color(k), sel]);
    }
    for (const [tint, under, on, where] of TINTED) {
      if (!on.includes(f) || (selected && where === "gutter")) continue;
      for (const k of under) {
        const g = over(color(tint), color(k));
        if (!selected) {
          grounds.push([`${tint} over ${k}`, g]);
          continue;
        }
        if (where === "page") grounds.push([`--selection over ${tint} over ${k}`, over(sel, g)]);
        else grounds.push([`the editor's --selection over ${tint} over ${k}`, g, sel]);
      }
    }
    for (const [bgName, bg, veil] of grounds) {
      const fg = over(color(f), bg);
      const r = veil ? ratio(over(veil, fg), over(veil, bg)) : ratio(fg, bg);
      if (r < best.r) best = { r, fg: f, bg: bgName };
    }
  }
  return best;
}

function minOver(vars, fgNames, bgColors) {
  let best = { r: Infinity, fg: "", bg: "" };
  for (const f of fgNames) {
    const fg = resolve(vars.get(f) ?? root.get(f), vars);
    for (const [bgName, bg] of bgColors) {
      const r = ratio(over(fg, bg), bg);
      if (r < best.r) best = { r, fg: f, bg: bgName };
    }
  }
  return best;
}

const rows = [];
for (const [id, vars] of schemes) {
  const color = (k) => resolve(vars.get(k) ?? root.get(k), vars);
  const hc = id.startsWith(HC_PREFIX);
  const surfaces = SURFACES.map((k) => [k, color(k)]);
  const input = color("--bg-input");
  // [name, colors, floor in a high-contrast scheme]
  const kinds = [
    ["text", ["--text"], 7],
    ["muted text", ["--text-muted"], 4.5],
    ["faint text", ["--text-faint"], 4.5],
    ["syntax", SYNTAX.filter((k) => !DIM.includes(k)), 7],
    ["comments and hex", DIM, 7],
    ["status", STATUS.map(([k]) => k), 7],
  ];
  const selected = kinds.map(([what, fgs, hcMin]) => [what, weakest(vars, fgs, true), hc && hcMin === 7 ? 4.5 : 3]);
  const text = [
    ...kinds.map(([what, fgs, hcMin]) => [what, weakest(vars, fgs), hcMin]),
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
  rows.push({ id, text, graphics, selected });
  const need = (what, got, min) => {
    if (got.r < min) fail(`${id}: ${what} ${got.fg} on ${got.bg} is ${got.r.toFixed(2)}:1, under ${min}:1`);
  };
  for (const [what, got, hcMin] of text) need(what, got, hc ? hcMin : 4.5);
  for (const [what, got, checked] of graphics) if (checked) need(what, got, 3);
  for (const [what, got, min] of selected) need(`${what} under the selection`, got, min);
}

const fmt = (x) => x.r.toFixed(2);
for (const pick of [(r) => r.text.concat(r.graphics), (r) => r.selected]) {
  const cols = pick(rows[0]).map(([what]) => what);
  console.log(`| scheme | ${cols.join(" | ")} |`);
  console.log(`|---|${cols.map(() => "---|").join("")}`);
  for (const r of rows) {
    const cells = pick(r).map(([, got]) => (got.fg.startsWith("--syn-") || got.fg.startsWith("--asm-") ? `${fmt(got)} ${got.fg}` : fmt(got)));
    console.log(`| ${r.id} | ${cells.join(" | ")} |`);
  }
}
if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`${schemes.size} schemes, ${colorVars.length} color variables each`);
