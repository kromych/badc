// Check the page's color schemes: every `html[data-theme=...]` block in
// site/style.css defines each color variable `:root` defines and nothing
// else, the theme picker in site/index.html offers exactly those schemes, and
// the WCAG 2.x contrast ratios hold: `--text` at least 4.5:1 on every surface
// in every scheme; in a high-contrast scheme, text, syntax, assembly and
// status colors at least 7:1 on every surface and on the line bands,
// `--text-muted` and `--text-faint` at least 4.5:1, and borders and the
// active-line marker at least 3:1. In every scheme the header's icon buttons
// (`--text-muted` on `--bg-elev`) and the color-scheme menu's focus ring
// (`--accent` on `--bg-elev` and `--bg-input`) are at least 3:1, the WCAG
// 1.4.11 floor for graphics. Prints the minimum ratios per scheme.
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
  const banded = BANDS.map((k) => [`${k} on --bg-input`, over(color(k), input)]);
  const syntax = colorVars.filter((k) => k.startsWith("--syn-") || k.startsWith("--asm-"));
  const dim = ["--syn-cmt", "--asm-comment", "--asm-hex"];
  const codeBgs = hc ? surfaces.concat(banded) : surfaces;

  const text = minOver(vars, ["--text"], surfaces);
  const muted = minOver(vars, ["--text-muted"], surfaces);
  const faint = minOver(vars, ["--text-faint"], surfaces);
  const tokens = minOver(vars, syntax.filter((k) => !dim.includes(k)), codeBgs);
  const comments = minOver(vars, dim, codeBgs);
  const syn = tokens.r < comments.r ? tokens : comments;
  const status = minOver(vars, STATUS.map(([k]) => k), surfaces);
  const border = minOver(vars, ["--border"], surfaces);
  const onAccent = ratio(color("--on-accent"), color("--accent"));
  const onErr = ratio(color("--on-err"), color("--err"));
  const header = [["--bg-elev", color("--bg-elev")]];
  const icons = minOver(vars, ["--text-muted"], header);
  const ring = minOver(vars, ["--accent"], header.concat([["--bg-input", input]]));
  rows.push({ id, text, muted, faint, tokens, comments, status, border, icons, ring, onAccent, onErr });

  const need = (what, got, min) => {
    if (got.r < min) fail(`${id}: ${what} ${got.fg} on ${got.bg} is ${got.r.toFixed(2)}:1, under ${min}:1`);
  };
  need("text", text, 4.5);
  need("header icon", icons, 3);
  need("menu focus ring", ring, 3);
  if (!hc) continue;
  need("text", text, 7);
  need("syntax", syn, 7);
  need("status", status, 7);
  need("muted text", muted, 4.5);
  need("faint text", faint, 4.5);
  need("border", border, 3);
  need("text", minOver(vars, ["--text"], banded), 7);
  need("active-line marker", minOver(vars, ["--band-active-border"], [["--bg-input", input]]), 3);
  for (const [fgName, softName] of STATUS) {
    for (const [bgName, bg] of surfaces) {
      const tint = over(color(softName), bg);
      need("status on its tint", { r: ratio(color(fgName), tint), fg: fgName, bg: `${softName} over ${bgName}` }, 7);
    }
  }
  if (onAccent < 7) fail(`${id}: --on-accent on --accent is ${onAccent.toFixed(2)}:1, under 7:1`);
  if (onErr < 7) fail(`${id}: --on-err on --err is ${onErr.toFixed(2)}:1, under 7:1`);
}

const fmt = (x) => x.r.toFixed(2);
const weakest = (x) => `${fmt(x)} ${x.fg}`;
console.log("| scheme | text | muted | faint | syntax and asm tokens | comments and hex | status | border | icons | focus ring | on-accent | on-err |");
console.log("|---|---|---|---|---|---|---|---|---|---|---|---|");
for (const r of rows) {
  console.log(
    `| ${r.id} | ${fmt(r.text)} | ${fmt(r.muted)} | ${fmt(r.faint)} | ${weakest(r.tokens)} | ${weakest(r.comments)} | ` +
      `${fmt(r.status)} | ${fmt(r.border)} | ${fmt(r.icons)} | ${fmt(r.ring)} | ${r.onAccent.toFixed(2)} | ${r.onErr.toFixed(2)} |`
  );
}
if (failures.length) {
  console.error(failures.join("\n"));
  process.exit(1);
}
console.log(`${schemes.size} schemes, ${colorVars.length} color variables each`);
