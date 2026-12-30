// What the performance page shows, without the page itself: the two data sources as rows of one
// kind, the choice and the order of the rows, and the selection as the fragment of the address.
//
// `frontends.json` holds the runs of tests/perf/frontend_bench.py: each kernel in each language,
// compiled by badc and by the language's own compiler. badc-perf-data holds a file per commit and
// CI runner with the C programs under every compiler that the runner has.

export const LANGUAGES = {
  c: "C",
  c3: "C3",
  fortran: "Fortran",
  hare: "Hare",
  modula2: "Modula-2",
  rust: "Rust",
  zig: "Zig",
};
const SUFFIX = { c: "c", c3: "c3", fortran: "f90", hare: "ha", modula2: "mod", rust: "rs", zig: "zig" };

export const SETS = {
  native: "Kernels in each language",
  libraries: "C libraries called from each language",
  ci: "C programs on CI, against other C compilers",
};

// `less` says whether a smaller number is the better one; without it a number is neither.
export const METRICS = {
  ms: { name: "Time", unit: "ms", scale: 1, less: true, sets: ["native", "libraries"] },
  instructions: { name: "Instructions", unit: "millions", scale: 1e6, less: true, sets: ["native", "libraries"] },
  cycles: { name: "Cycles", unit: "millions", scale: 1e6, less: true, sets: ["native", "libraries"] },
  ipc: { name: "Instructions per cycle", unit: "", scale: 1, sets: ["native", "libraries"] },
  branch_misses: { name: "Branch misses", unit: "thousands", scale: 1e3, less: true, sets: ["native", "libraries"] },
  l1d_misses: { name: "L1 data cache misses", unit: "thousands", scale: 1e3, less: true, sets: ["native", "libraries"] },
  run_ms: { name: "Run time", unit: "ms", scale: 1, less: true, sets: ["ci"] },
  compile_ms: { name: "Compile time", unit: "ms", scale: 1, less: true, sets: ["ci"] },
  binary_bytes: { name: "Binary size", unit: "KiB", scale: 1024, less: true, sets: ["ci"] },
};

export const ANOTHER_RUN = "another run";
export const EVERY = "*";
export const SHOWS = {
  "": "Every result",
  slower: "badc over 10% behind",
  faster: "badc over 10% ahead",
  even: "Within 10%",
};
const SORTS = ["kernel", "language", "host", "against", "badc", "reference", "ratio"];

/** The selection the page starts with. An empty value leaves its rows unrestricted. */
export const DEFAULTS = {
  set: "native",
  language: "",
  host: "",
  kernel: "",
  metric: "ms",
  compiler: "badc -O",
  against: "",
  branch: "",
  run: "",
  other: "",
  show: "",
  find: "",
  sort: "-ratio",
};

const isNumber = (v) => typeof v === "number" && Number.isFinite(v);

export function median(values) {
  const sorted = [...values].sort((x, y) => x - y);
  const n = sorted.length;
  return n === 0 ? null : (sorted[(n - 1) >> 1] + sorted[n >> 1]) / 2;
}

export const shortSha = (sha) => String(sha || "").slice(0, 12);

/** A commit that can go into a link: the records are written elsewhere. */
export const isCommit = (sha) => /^[0-9a-f]{7,40}$/i.test(String(sha));

// ---- The selection and the address ----

/** The metric and the reference that a set starts with. */
function setDefaults(set) {
  return set === "ci" ? { metric: "run_ms", against: "gcc -O2" } : {};
}

/** A selection in which every value is one that the page knows. */
export function complete(partial) {
  const set = partial.set in SETS ? partial.set : DEFAULTS.set;
  const full = { ...DEFAULTS, ...setDefaults(set) };
  for (const key of Object.keys(DEFAULTS)) {
    if (typeof partial[key] === "string") full[key] = partial[key];
  }
  full.set = set;
  if (!METRICS[full.metric]?.sets.includes(set)) full.metric = { ...DEFAULTS, ...setDefaults(set) }.metric;
  if (!SORTS.includes(full.sort.replace(/^-/, ""))) full.sort = DEFAULTS.sort;
  if (!(full.show in SHOWS)) full.show = "";
  return full;
}

/** Reads a fragment. `#a=<sha>/<runner>&b=<sha>/<runner>` is how the page used to name two runs. */
export function parseHash(hash) {
  const given = {};
  for (const part of String(hash).replace(/^#/, "").split("&")) {
    const at = part.indexOf("=");
    if (at <= 0) continue;
    try {
      given[decodeURIComponent(part.slice(0, at))] = decodeURIComponent(part.slice(at + 1));
    } catch {
      // Not an address that this page wrote.
    }
  }
  if (given.a && given.b) {
    const [before] = given.a.split("/");
    const [after, runner] = given.b.split("/");
    return complete({
      set: "ci", run: after, other: before, host: runner || "", against: ANOTHER_RUN, compiler: EVERY,
    });
  }
  return complete(given);
}

/** The fragment that `parseHash` reads as this selection: only what differs from the start. */
export function writeHash(selection) {
  const start = { ...DEFAULTS, ...setDefaults(selection.set) };
  const parts = Object.keys(DEFAULTS)
    .filter((key) => selection[key] !== start[key])
    .map((key) => `${key}=${encodeURIComponent(selection[key]).replace(/%2F/g, "/").replace(/%20/g, "+")}`);
  return parts.length ? `#${parts.join("&").replace(/\+/g, "%20")}` : "#";
}

// ---- The runs of the frontends ----

const ARCH = { x86_64: "x86-64", aarch64: "ARM64" };

export function frontendRuns(doc) {
  const runs = Array.isArray(doc?.runs) ? doc.runs : [];
  return runs
    .filter((run) => run && Array.isArray(run.results) && run.machine)
    .map((run) => ({ ...run, version: /\d+\.\d+\.\d+/.exec(run.compilers?.badc || "")?.[0] || "" }))
    .sort((x, y) => String(y.taken).localeCompare(String(x.taken)));
}

/** The runs to choose from: a run on each host with the same compiler counts as one. */
export function frontendChoices(runs) {
  const choices = new Map();
  for (const run of runs) {
    const id = shortSha(run.commit);
    const known = choices.get(id) || { id, taken: run.taken, version: run.version, languages: new Set() };
    for (const row of run.results) known.languages.add(row.language);
    choices.set(id, known);
  }
  return [...choices.values()];
}

const sampled = (leg, name) => (Array.isArray(leg?.[name]) ? leg[name].filter(isNumber) : []);

/** The median of a metric over the rounds of one program. */
export function measured(leg, metric) {
  if (metric === "ipc") {
    const [instructions, cycles] = [measured(leg, "instructions"), measured(leg, "cycles")];
    return cycles ? instructions / cycles : null;
  }
  return median(sampled(leg, metric));
}

/** How far the rounds are apart, as a share of the median. */
export function spreadOf(leg, metric) {
  const values = sampled(leg, metric);
  const middle = median(values);
  return middle ? (Math.max(...values) - Math.min(...values)) / middle : 0;
}

function frontendRows(runs, selection) {
  const { metric, set } = selection;
  const from = (id) => runs.filter((run) => run.suite === set && (!id || shortSha(run.commit) === shortSha(id)));
  // The newest result of each kernel, as a run need not cover every language.
  const newest = (id) => {
    const found = new Map();
    for (const run of from(id)) {
      for (const row of run.results) {
        const key = `${run.machine.arch}/${row.language}/${row.kernel}`;
        if (!found.has(key)) found.set(key, { run, row });
      }
    }
    return found;
  };
  const others = selection.against === ANOTHER_RUN ? newest(selection.other) : null;
  const rows = [];
  for (const [key, { run, row }] of newest(selection.run)) {
    const other = others?.get(key);
    if (others && (!other || other.run === run)) continue;
    rows.push({
      kernel: row.kernel,
      language: row.language,
      host: run.machine.arch,
      hostName: ARCH[run.machine.arch] || run.machine.arch,
      compiler: "badc -O",
      against: others ? runName(other.run) : row.reference,
      badc: measured(row.samples?.badc, metric),
      reference: measured(others ? other.row.samples?.badc : row.samples?.reference, metric),
      run,
      row,
      other,
    });
  }
  return rows;
}

const runName = (run) => [run.version && `badc ${run.version}`, shortSha(run.commit)].filter(Boolean).join(", ");

/** The file with the source of a kernel, below the root of the repository. */
export function sourceOf(set, language, kernel) {
  if (set === "ci") return `tests/perf/${kernel}`;
  if (set === "libraries") return language === "c" ? "tests/perf/frontends/libraries.c" : `tests/perf/${language}/libraries.${SUFFIX[language]}`;
  if (language === "c") return `tests/perf/${kernel}.c`;
  const loops = language === "fortran" && ["stencil", "dgemm"].includes(kernel) ? "loops/" : "";
  return `tests/perf/${language}/${loops}${kernel}.${SUFFIX[language]}`;
}

// ---- The runs of CI ----

export function ciEntries(index) {
  const runs = Array.isArray(index?.runs) ? index.runs : [];
  return runs
    .filter((entry) => entry?.sha && entry.path)
    .sort((x, y) => String(y.taken).localeCompare(String(x.taken)));
}

export const branchesOf = (entries) => [...new Set(entries.map((entry) => entry.branch).filter(Boolean))];

/** The measured commits of a branch, or of all, the newest first. */
export function commitsOf(entries, branch) {
  const commits = new Map();
  for (const entry of entries) {
    if (branch && entry.branch !== branch) continue;
    if (!commits.has(entry.sha)) commits.set(entry.sha, { sha: entry.sha, taken: entry.taken, branch: entry.branch });
  }
  return [...commits.values()];
}

/** The files that a selection needs: those of one commit, by any prefix of its name. */
export function entriesFor(entries, branch, sha, runner) {
  const wanted = String(sha || "").toLowerCase();
  const commit = commitsOf(entries, sha ? "" : branch).find(({ sha: full }) => full.toLowerCase().startsWith(wanted));
  if (!commit) return [];
  const seen = new Set();
  return entries.filter((entry) => {
    const isNew = entry.sha === commit.sha && (!runner || entry.runner === runner) && !seen.has(entry.runner);
    if (isNew) seen.add(entry.runner);
    return isNew;
  });
}

// badc first, then the others in the order that a record lists them.
const compilerOrder = (names) => [...names].sort((x, y) => y.startsWith("badc") - x.startsWith("badc"));

/** The programs of a CI record, with what each compiler measured. */
export function ciPrograms(record) {
  const programs = new Map();
  const add = (kernel, isProgram, result) => {
    if (!kernel || !result?.compiler) return;
    if (!programs.has(kernel)) programs.set(kernel, { kernel, isProgram, results: new Map() });
    programs.get(kernel).results.set(result.compiler, result);
  };
  for (const result of record?.results || []) add(result?.fixture, true, result);
  for (const bench of record?.benches || []) add(bench?.suite && `${bench.suite} ${bench.name}`, false, bench);
  return [...programs.values()];
}

export function compilersOf(records) {
  const names = new Set();
  for (const { record } of records) {
    for (const { results } of ciPrograms(record)) for (const name of results.keys()) names.add(name);
  }
  return compilerOrder(names);
}

function ciRows(loaded, selection) {
  const { metric, compiler, against } = selection;
  const rows = [];
  for (const { entry, record } of loaded.runs) {
    const host = entry.runner || "";
    const other = loaded.others.find((o) => o.entry.runner === entry.runner);
    const others = new Map(ciPrograms(other?.record).map((program) => [program.kernel, program]));
    for (const program of ciPrograms(record)) {
      const add = (name, reference, label) => rows.push({
        kernel: program.kernel,
        language: "c",
        host,
        hostName: host,
        compiler: name,
        against: label,
        badc: program.results.get(name)?.[metric] ?? null,
        reference: reference?.[metric] ?? null,
        run: { entry, record },
        program,
        other,
      });
      const subjects = compiler === EVERY ? compilerOrder(program.results.keys()) : [compiler];
      for (const name of subjects) {
        if (against === ANOTHER_RUN) {
          if (other) add(name, others.get(program.kernel)?.results.get(name), shortSha(other.entry.sha));
        } else if (against) {
          if (name !== against) add(name, program.results.get(against), against);
        } else {
          for (const [label, result] of program.results) if (label !== name) add(name, result, label);
        }
      }
    }
  }
  return rows.filter((row) => isNumber(row.badc) && isNumber(row.reference));
}

// ---- Rows ----

/** Whether the rounds of a frontend row agree so little that the counters decide. */
export function decidedBy(item) {
  const verdict = item.row?.verdict;
  return verdict && !item.other ? verdict : null;
}

/** Every row of the set, and those that the selection leaves, in its order. */
export function select(sources, selection) {
  const all = (selection.set === "ci" ? ciRows(sources.ci, selection) : frontendRows(sources.runs, selection))
    .map((item) => ({ ...item, ratio: item.reference > 0 && isNumber(item.badc) ? item.badc / item.reference : null }));
  const words = selection.find.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = all.filter((item) => {
    if (selection.language && item.language !== selection.language) return false;
    if (selection.host && item.host !== selection.host) return false;
    if (selection.kernel && item.kernel !== selection.kernel) return false;
    if (selection.show && kindOf(item.ratio) !== selection.show) return false;
    const text = [item.kernel, LANGUAGES[item.language], item.hostName, item.compiler, item.against].join(" ").toLowerCase();
    return words.every((word) => text.includes(word));
  });
  return { all, shown: sorted(shown, selection.sort) };
}

/** On which side of the reference a ratio is, with 10% to either side counting as even. */
export function kindOf(ratio) {
  if (ratio === null) return "";
  return ratio > 1.1 ? "slower" : ratio < 0.9 ? "faster" : "even";
}

function sorted(rows, sort) {
  const key = sort.replace(/^-/, "");
  const sign = sort.startsWith("-") ? -1 : 1;
  const value = (row) => (key === "language" ? LANGUAGES[row.language] : key === "host" ? row.hostName : row[key]);
  const tie = (x, y) => x.kernel.localeCompare(y.kernel) || x.language.localeCompare(y.language) || x.host.localeCompare(y.host);
  return [...rows].sort((x, y) => {
    const [a, b] = [value(x), value(y)];
    // A row without a number stays at the end in both directions.
    if (a === null || b === null) return (a === null) - (b === null) || tie(x, y);
    const order = typeof a === "string" ? a.localeCompare(b) : a - b;
    return sign * order || tie(x, y);
  });
}

/** The numbers above the table. */
export function summarize(rows) {
  const ratios = rows.map((row) => row.ratio).filter((ratio) => ratio !== null);
  const count = (kind) => ratios.filter((ratio) => kindOf(ratio) === kind).length;
  return { rows: rows.length, median: median(ratios), slower: count("slower"), faster: count("faster") };
}

/** The median time ratio of each language on each host, over the kernels of the newest results. */
export function overview(runs) {
  const rows = select({ runs }, complete({ set: "native" })).all;
  const hosts = [...new Map(rows.map((row) => [row.host, row.hostName]))];
  const languages = Object.keys(LANGUAGES).filter((language) => rows.some((row) => row.language === language));
  return {
    hosts,
    measured: measuredWith(rows),
    languages: languages.map((language) => ({
      language,
      cells: hosts.map(([host]) => summarize(rows.filter((row) => row.language === language && row.host === host))),
    })),
  };
}

const list = (names) => (names.length < 3 ? names.join(" and ") : `${names.slice(0, -1).join(", ")}, and ${names.at(-1)}`);

/**
 * Which badc measured the rows, as a sentence. A run need not have every language on every host, so
 * the newest results can come from several runs.
 */
export function measuredWith(rows) {
  const runs = new Map();
  const hosts = new Map();
  const add = (map, key, value) => map.set(key, (map.get(key) || new Set()).add(value));
  for (const { run, language, hostName } of rows) {
    const id = shortSha(run.commit);
    if (!runs.has(id)) runs.set(id, { run, languages: new Map() });
    add(runs.get(id).languages, language, hostName);
    add(hosts, language, hostName);
  }
  const [newest, ...older] = [...runs.values()].sort((x, y) => String(y.run.taken).localeCompare(String(x.run.taken)));
  if (!newest) return "";
  const badc = ({ run }) => `badc ${run.version} (${shortSha(run.commit)}) on ${day(run.taken).slice(0, 10)}`;
  const names = ({ languages }) => {
    const isPart = ([language, on]) => on.size < hosts.get(language).size;
    // What has a host goes first, so that the host is not read as that of the whole list.
    return list([...languages].sort((x, y) => isPart(y) - isPart(x) || x[0].localeCompare(y[0]))
      .map((entry) => (isPart(entry) ? `${LANGUAGES[entry[0]]} on ${list([...entry[1]])}` : LANGUAGES[entry[0]])));
  };
  return `Measured with ${[badc(newest), ...older.map((o) => `${names(o)} with ${badc(o)}`)].join("; ")}.`;
}

/** One sentence about the languages, by the median of each on every host. */
export function headline({ languages }) {
  const groups = { even: [], faster: [], slower: [], mixed: [] };
  for (const { language, cells } of languages) {
    const kinds = new Set(cells.filter((cell) => cell.rows).map((cell) => kindOf(cell.median)));
    if (kinds.size) groups[kinds.size === 1 ? [...kinds][0] : "mixed"].push(LANGUAGES[language]);
  }
  const parts = [
    [groups.even, "within 10% of the language's own compiler for"],
    [groups.faster, "faster for"],
    [groups.slower, "slower for"],
    [groups.mixed, "different from host to host for"],
  ].filter(([names]) => names.length);
  if (!parts.length) return "";
  return `The median kernel is ${list(parts.map(([names, text]) => `${text} ${list(names)}`))}.`;
}

// ---- Text ----

export function number(value) {
  if (!isNumber(value)) return "\u2014";
  const size = Math.abs(value);
  // Two digits that count, however small the number is.
  const tiny = () => Math.min(20, 1 - Math.floor(Math.log10(size)));
  const digits = size === 0 || size >= 1000 ? 0 : size >= 100 ? 1 : size >= 0.1 ? 2 : size >= 0.001 ? 4 : tiny();
  return value.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

export const times = (ratio) => (ratio === null ? "\u2014" : `${number(ratio)}\u00d7`);

export const day = (taken) => String(taken || "").slice(0, 16).replace("T", " ");

/** The findings that explain a row. */
export function findingsFor(findings, item) {
  const matches = (listed, value) => !listed || listed.includes(value);
  return findings.filter((finding) => finding.where.some((where) =>
    matches(where.languages, item.language) && matches(where.kernels, item.kernel) && matches(where.hosts, item.host)));
}
