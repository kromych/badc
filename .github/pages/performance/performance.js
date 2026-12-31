// The performance page: the controls, one table, and what a row shows when it is opened. What the
// table holds is decided in data.js. Everything from the data files goes into the page as text.

import {
  ANOTHER_RUN, EVERY, LANGUAGES, METRICS, SETS, SHOWS, branchesOf, ciEntries, ciPrograms, commitsOf, compilersOf,
  complete, day, decidedBy, entriesFor, findingsFor, frontendChoices, frontendRuns, headline, isCommit, kindOf,
  measured, measuredWith, median, number, overview, parseHash, select, shortSha, sourceOf, spreadOf, summarize, times, writeHash,
} from "./data.js";

const REPOSITORY = "https://github.com/kromych/badc";
// raw serves any branch with `access-control-allow-origin: *`, so the site keeps no copy.
const CI_DATA = "https://raw.githubusercontent.com/kromych/badc-perf-data/main/";

const $ = (id) => document.getElementById(id);

function el(tag, properties, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(properties || {})) {
    if (key in node && key !== "colSpan") node[key] = value;
    else node.setAttribute(key.toLowerCase(), value);
  }
  node.append(...children.filter((child) => child !== null && child !== undefined));
  return node;
}

const link = (text, href) => el("a", { href }, text);

const pending = new Map();
/** Loads a JSON file once. A failure is forgotten, so that the next request tries again. */
function load(url) {
  if (!pending.has(url)) {
    const loading = fetch(url).then((response) => {
      if (!response.ok) throw new Error(`${url} answered ${response.status}`);
      return response.json();
    });
    loading.catch(() => pending.delete(url));
    pending.set(url, loading);
  }
  return pending.get(url);
}

const sources = { runs: [], findings: [], entries: [], ci: { runs: [], others: [] } };
let selection = parseHash(location.hash);
/** Counts the updates, so that a late answer to an older selection is dropped. */
let current = 0;

// ---- The bar of a ratio ----

/** A bar from 1x to the ratio, on a logarithmic scale from 1/4x to 4x. The number is beside it. */
function bar(ratio, less = true) {
  if (ratio === null) return el("span", { className: "track", ariaHidden: "true" });
  const width = Math.min(50, 25 * Math.abs(Math.log2(ratio)));
  const mark = el("i", { className: !less ? "neither" : ratio > 1 ? "behind" : "ahead" });
  mark.style.width = `${width}%`;
  mark.style.left = `${ratio > 1 ? 50 : 50 - width}%`;
  return el("span", { className: "track", ariaHidden: "true" }, mark);
}

// ---- The summary ----

function drawOverview() {
  const view = overview(sources.runs);
  $("headline").textContent = headline(view);
  if (!view.languages.length) return;
  const head = el("tr", null, el("th", { scope: "col" }, "Language"),
    ...view.hosts.map(([, name]) => el("th", { scope: "col" }, name)));
  const rows = view.languages.map(({ language, cells }) => el("tr", null,
    el("th", { scope: "row" }, LANGUAGES[language]),
    ...cells.map((cell, i) => {
      if (!cell.rows) return el("td", null, "\u2014");
      const [host, name] = view.hosts[i];
      const button = el("button", { type: "button", title: `Show ${LANGUAGES[language]} on ${name}` },
        bar(cell.median), el("span", { className: "number" }, times(cell.median)));
      button.addEventListener("click", () => {
        change({ set: "native", language, host, kernel: "", find: "", show: "", against: "", run: "" });
        $("results").scrollIntoView({ block: "start" });
      });
      return el("td", null, button);
    })));
  $("overview").replaceChildren(
    el("caption", null, "Median time of the kernels as a multiple of the time under the language's own compiler. Below 1\u00d7, the code from badc is faster. ", view.measured),
    el("thead", null, head), el("tbody", null, ...rows));
}

// ---- The controls ----

// The languages of the results in the current view.
let viewLanguages = new Set();

/** Fills a list with [value, text] pairs. A chosen value that the data lacks stays visible. */
function fill(id, options, value) {
  const known = options.some(([v]) => v === value);
  const all = known ? options : [...options, [value, `${value} (no data)`]];
  $(id).replaceChildren(...all.map(([v, text]) => new Option(text, v, false, v === value)));
  $(id).value = value;
}

function drawControls(all) {
  const isCi = selection.set === "ci";
  const { entries, ci } = sources;
  fill("set", Object.entries(SETS), selection.set);
  const present = (key) => new Set(all.map((row) => row[key]));
  viewLanguages = present("language");
  fill("language", [["", "All"], ...Object.entries(LANGUAGES)], selection.language);
  const hosts = isCi
    ? [...new Set(entries.filter((e) => e.sha === ci.runs[0]?.entry.sha).map((e) => e.runner))].map((r) => [r, r])
    : [...new Map(all.map((row) => [row.host, row.hostName]))];
  fill("host", [["", "All"], ...hosts], selection.host);
  fill("kernel", [["", "All"], ...[...present("kernel")].sort().map((k) => [k, k])], selection.kernel);
  fill("metric", Object.entries(METRICS).filter(([, m]) => m.sets.includes(selection.set)).map(([key, m]) => [key, m.name]), selection.metric);

  const compilers = isCi ? compilersOf(ci.runs) : ["badc -O"];
  fill("compiler", [...compilers.map((c) => [c, c]), ...(isCi ? [[EVERY, "Every compiler"]] : [])], selection.compiler);
  const references = isCi
    ? [["", "Every other compiler"], ...compilers.filter((c) => c !== selection.compiler).map((c) => [c, c])]
    : [["", "Its own compiler"]];
  fill("against", [...references, [ANOTHER_RUN, "The same in another run"]], selection.against);

  fill("branch", [["", "All"], ...branchesOf(entries).map((b) => [b, b])], selection.branch);
  const runs = isCi
    ? commitsOf(entries, selection.branch).map((c) => [shortSha(c.sha), `${day(c.taken)}, ${shortSha(c.sha)}${selection.branch ? "" : ` on ${c.branch}`}`])
    : frontendChoices(sources.runs).map((c) => [c.id, `badc ${c.version}, ${day(c.taken).slice(0, 10)} (${[...c.languages].map((l) => LANGUAGES[l]).join(", ")})`]);
  fill("run", [["", "The latest"], ...runs], isCi ? shortSha(selection.run) : selection.run);
  fill("other", [["", "Choose a run"], ...runs], isCi ? shortSha(selection.other) : selection.other);
  fill("show", Object.entries(SHOWS), selection.show);
  if ($("find").value !== selection.find) $("find").value = selection.find;

  $("compiler").parentElement.hidden = !isCi;
  $("branch").parentElement.hidden = !isCi;
  $("other").parentElement.hidden = selection.against !== ANOTHER_RUN;
}

/** Takes over a change of the selection and puts it into the address. */
function change(values, replace = false) {
  // A set has its own kernels, metrics, hosts, and runs.
  const isOtherSet = values.set && values.set !== selection.set;
  selection = complete(isOtherSet ? values : { ...selection, ...values });
  const hash = writeHash(selection);
  if (replace) history.replaceState(null, "", hash);
  else if (hash !== (location.hash || "#")) history.pushState(null, "", hash);
  update();
}

// ---- The table ----

const COLUMNS = [
  { key: "kernel", name: () => (selection.set === "ci" ? "Program" : "Kernel") },
  { key: "language", name: () => "Language", wide: true },
  { key: "host", name: () => "Host", wide: true },
  { key: "against", name: () => "Compared with", wide: true },
  { key: "badc", name: () => (selection.compiler === EVERY ? "This run" : selection.compiler), isNumber: true },
  { key: "reference", name: () => (selection.against === ANOTHER_RUN ? "Other run" : "Reference"), isNumber: true },
  { key: "ratio", name: () => "Ratio", isNumber: true },
];

function drawHead() {
  const { unit } = METRICS[selection.metric];
  const [sort, isDown] = [selection.sort.replace(/^-/, ""), selection.sort.startsWith("-")];
  $("head").replaceChildren(...COLUMNS.map(({ key, name, wide, isNumber }) => {
    const label = unit && ["badc", "reference"].includes(key) ? `${name()}, ${unit}` : name();
    const button = el("button", { type: "button" }, label,
      el("span", { ariaHidden: "true", className: "arrow" }, sort === key ? (isDown ? "\u2193" : "\u2191") : ""));
    button.addEventListener("click", () => {
      // Numbers start with the largest, names with the first.
      change({ sort: sort === key ? (isDown ? key : `-${key}`) : isNumber ? `-${key}` : key }, true);
      $("head").querySelectorAll("button")[COLUMNS.findIndex((c) => c.key === key)].focus();
    });
    const th = el("th", { scope: "col", className: [wide && "wide", isNumber && "number"].filter(Boolean).join(" ") }, button);
    th.setAttribute("aria-sort", sort !== key ? "none" : isDown ? "descending" : "ascending");
    return th;
  }));
}

let opened = 0;
function drawRow(item) {
  const id = `more${(opened += 1)}`;
  const toggle = el("button", { type: "button", className: "toggle" }, item.kernel);
  toggle.setAttribute("aria-expanded", "false");
  toggle.setAttribute("aria-controls", id);
  const metric = METRICS[selection.metric];
  const place = [LANGUAGES[item.language], item.hostName, item.against].join(", ");
  const decided = selection.metric === "ms" ? decidedBy(item) : null;
  const isLoose = decided && decided.by !== "ms";
  const note = isLoose ? el("span", { className: "loose", title: `The times of the rounds are too far apart. The ${decided.by} decide: ${times(decided.ratio)}` }, "*") : null;
  const row = el("tr", { className: "row" },
    el("th", { scope: "row" }, toggle, el("span", { className: "narrow" }, place)),
    el("td", { className: "wide" }, LANGUAGES[item.language]),
    el("td", { className: "wide" }, item.hostName),
    el("td", { className: "wide" }, selection.compiler === EVERY ? `${item.compiler} in ${item.against}` : item.against),
    el("td", { className: "number" }, number(item.badc / metric.scale)),
    el("td", { className: "number" }, number(item.reference / metric.scale)),
    el("td", { className: "number ratio" }, bar(item.ratio, metric.less), el("span", null, times(item.ratio), note)));
  const more = el("tr", { id, className: "more", hidden: true }, el("td", { colSpan: COLUMNS.length }));
  toggle.addEventListener("click", () => {
    more.hidden = !more.hidden;
    toggle.setAttribute("aria-expanded", String(!more.hidden));
    if (!more.hidden && !more.firstChild.hasChildNodes()) more.firstChild.append(...details(item));
  });
  return [row, more];
}

function drawTable(shown) {
  drawHead();
  opened = 0;
  $("rows").replaceChildren(...shown.flatMap(drawRow));
  $("table").hidden = shown.length === 0;
}

// ---- What a row shows when it is opened ----

function table(caption, head, rows) {
  return el("table", { className: "small" }, el("caption", null, caption),
    el("thead", null, el("tr", null, ...head.map((text) => el("th", { scope: "col" }, text)))),
    el("tbody", null, ...rows.map(([first, ...rest]) => el("tr", null, el("th", { scope: "row" }, first),
      ...rest.map((text) => el("td", null, text))))));
}

function sourceLinks(item, sha) {
  const at = isCommit(sha) ? sha : "master";
  const files = [[`The program in ${LANGUAGES[item.language]}`, sourceOf(selection.set, item.language, item.kernel)]];
  if (selection.set === "native" && item.language !== "c") files.push(["The C original", sourceOf("native", "c", item.kernel)]);
  return el("p", null, ...files.flatMap(([text, path], i) => [i ? ", " : "", link(text, `${REPOSITORY}/blob/${at}/${path}`)]));
}

function finding(entry) {
  const parts = [el("p", null, entry.why)];
  for (const { title, code } of entry.listings || []) parts.push(el("figure", null, el("figcaption", null, title), el("pre", { tabIndex: 0 }, code)));
  if (/^https:\/\/github\.com\//.test(entry.issue || "")) parts.push(el("p", null, link("The issue", entry.issue)));
  return parts;
}

function frontendDetails({ row, run, other }) {
  const badc = row.samples.badc;
  const reference = other ? other.row.samples.badc : row.samples.reference;
  const names = other ? [`badc ${run.version}`, `badc ${other.run.version}`] : ["badc -O", row.reference];
  const metrics = Object.entries(METRICS).filter(([key, m]) => m.sets.includes("native") && measured(badc, key) !== null);
  const parts = [table("Medians of the rounds", ["Metric", ...names, "Ratio"], metrics.map(([key, m]) => {
    const [a, b] = [measured(badc, key), measured(reference, key)];
    return [m.unit ? `${m.name}, ${m.unit}` : m.name, number(a / m.scale), b === null ? "\u2014" : number(b / m.scale), times(b ? a / b : null)];
  }))];
  const rounds = (leg) => (leg?.ms || []).map(number).join(", ");
  parts.push(el("p", null, `Rounds in ms: ${names[0]} ${rounds(badc)}; ${names[1]} ${rounds(reference)}. The farthest are ${Math.round(1000 * Math.max(spreadOf(badc, "ms"), spreadOf(reference, "ms"))) / 10}% apart.`));
  const verdict = other ? null : row.verdict;
  if (verdict && verdict.by !== "ms") {
    parts.push(el("p", null, `The times are more than ${100 * (run.spread_limit || 0.05)}% apart, so the ${verdict.by} decide: ${times(verdict.ratio)}.`));
  }
  const { machine, compilers } = run;
  const hasCounters = measured(badc, "instructions") !== null;
  parts.push(el("p", null, `Measured ${day(run.taken)} on ${machine.cpu || machine.arch}, CPU ${machine.pinned_cpu}, with ${compilers.badc}${compilers[row.language] ? ` and ${compilers[row.language]}` : ""}.${hasCounters ? "" : " This run has no counters."}`));
  return parts;
}

function ciDetails({ program, run }) {
  const { record } = run;
  const reference = program.results.get("badc -O") || [...program.results.values()][0];
  const cell = (value, scale) => (typeof value === "number" ? number(value / scale) : "\u2014");
  const rows = compilersOf([{ record }]).filter((name) => program.results.has(name)).map((name) => {
    const r = program.results.get(name);
    return [name, cell(r.run_ms, 1), times(r.run_ms && reference.run_ms ? r.run_ms / reference.run_ms : null), cell(r.compile_ms, 1), cell(r.binary_bytes, 1024)];
  });
  const { machine = {}, provenance = {} } = record;
  const versions = new Map();
  for (const { name, version } of record.compilers || []) if (version) versions.set(version, [...(versions.get(version) || []), name]);
  const measuredBy = /^https:\/\//.test(provenance.url || "") ? link("the CI run", provenance.url) : "CI";
  return [
    table("Every compiler on this runner", ["Compiler", "Run, ms", "Over badc -O", "Compile, ms", "Size, KiB"], rows),
    el("p", null, `Measured ${day(record.taken)} by `, measuredBy, ` on ${[machine.cpu, machine.system, machine.image].filter(Boolean).join(", ")}.`),
    versions.size ? el("ul", null, ...[...versions].map(([version, names]) => el("li", null, `${names.join(", ")}: ${version}`))) : null,
  ].filter(Boolean);
}

function details(item) {
  const isCi = selection.set === "ci";
  const sha = isCi ? item.run.entry.sha : item.run.commit;
  const parts = isCi ? ciDetails(item) : frontendDetails(item);
  const causes = selection.set === "native" && !item.other ? findingsFor(sources.findings, item) : [];
  if (causes.length) {
    parts.unshift(el("h3", null, "Why"), ...causes.flatMap((entry) => [el("h4", null, entry.title), ...finding(entry)]));
  }
  if (!isCi || item.program.isProgram) parts.push(sourceLinks(item, sha));
  if (isCommit(sha)) parts.push(el("p", null, "badc at ", link(shortSha(sha), `${REPOSITORY}/commit/${sha}`), "."));
  return parts;
}

function drawFindings() {
  $("causes").hidden = sources.findings.length === 0;
  $("findings").replaceChildren(...sources.findings.map((entry) => el("details", null, el("summary", null, entry.title), ...finding(entry))));
}

// ---- Loading and drawing ----

function say(text, retry = false) {
  $("status").replaceChildren(text);
  $("retry").hidden = !retry;
}

function draw() {
  const { all, shown } = select(sources, selection);
  drawControls(all);
  drawTable(shown);
  // A row of CI's names its commit in the list of runs.
  $("measured").textContent = selection.set === "ci" ? "" : measuredWith(shown);
  const { median: middle, slower, faster } = summarize(shown);
  if (shown.length) {
    const { less } = METRICS[selection.metric];
    const sides = less ? ` ${slower} over 10% behind, ${faster} over 10% ahead.` : "";
    say(`${shown.length} ${shown.length === 1 ? "result" : "results"}, median ratio ${times(middle)}.${sides}`);
  } else if (selection.against === ANOTHER_RUN && !selection.other) {
    say("Choose the run to compare with.");
  } else if (all.length) {
    say("No result matches. Reset the selection to see all of them.");
  } else {
    say("This run has no such measurement.");
  }
}

/** Loads what the selection needs, and draws it. */
async function update() {
  const mine = (current += 1);
  $("results").setAttribute("aria-busy", "true");
  try {
    if (selection.set === "ci") {
      if (!sources.entries.length) {
        say("Loading the list of CI runs.");
        sources.entries = ciEntries(await load(`${CI_DATA}index.json`));
        if (!sources.entries.length) throw new Error("the list of CI runs is empty");
      }
      const { branch, run, other, host, against } = selection;
      const fetched = (entries) => Promise.all(entries.map(async (entry) => ({ entry, record: await load(CI_DATA + entry.path) })));
      const [runs, others] = await Promise.all([
        fetched(entriesFor(sources.entries, branch, run, host)),
        fetched(against === ANOTHER_RUN && other ? entriesFor(sources.entries, "", other, host) : []),
      ]);
      if (mine !== current) return;
      sources.ci = { runs, others };
    } else if (!sources.runs.length) {
      sources.runs = frontendRuns(await load("frontends.json"));
      if (!sources.runs.length) throw new Error("the file has no runs");
      if (mine !== current) return;
      drawOverview();
    }
    draw();
  } catch (error) {
    if (mine !== current) return;
    drawControls([]);
    drawTable([]);
    $("measured").textContent = "";
    say(`The measurements did not load: ${error.message}.`, true);
  } finally {
    if (mine === current) $("results").setAttribute("aria-busy", "false");
  }
}

for (const id of ["set", "language", "host", "kernel", "metric", "compiler", "against", "branch", "run", "other", "show"]) {
  $(id).addEventListener("change", (event) => {
    let values = { [id]: event.target.value };
    if (id === "branch") values.run = "";
    // CI measures C only, and a run may lack a language: the latest kernels have them all.
    if (id === "language" && values.language && !viewLanguages.has(values.language)) values = complete(values);
    change(values);
  });
}
$("find").addEventListener("input", (event) => change({ find: event.target.value }, true));
$("filters").addEventListener("submit", (event) => event.preventDefault());
$("reset").addEventListener("click", () => change({ ...complete({ set: selection.set }) }));
$("retry").addEventListener("click", update);
window.addEventListener("popstate", () => {
  selection = parseHash(location.hash);
  update();
});

// The findings are an addition: without them the table is still complete.
load("findings.json").then((doc) => {
  sources.findings = Array.isArray(doc?.findings) ? doc.findings.filter((f) => f?.title && Array.isArray(f.where)) : [];
  drawFindings();
}).catch(() => drawFindings());
$("app").hidden = false;
update();
// The summary is about the languages, also if the address asks for the C programs.
if (selection.set === "ci") {
  load("frontends.json").then((doc) => {
    sources.runs = frontendRuns(doc);
    drawOverview();
  }).catch(() => {});
}
