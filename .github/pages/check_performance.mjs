// Checks the performance page: the functions of data.js by themselves, and the page in a headless
// Chromium-based browser over the DevTools protocol, with the CI data answered from here.
//   node .github/pages/check_performance.mjs [--site DIR] [--style FILE] [--shots DIR] [--serve PORT]
// Without --site the page is put into the site's layout as Jekyll does; --style names a copy of the
// site's stylesheet. --serve only serves the page, with the real CI data, to look at it.
// Needs Node 22 or later (WebSocket) and a browser: $CHROME, or one found in the usual places.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as data from "./performance/data.js";

const HERE = fileURLToPath(new URL(".", import.meta.url));
const argument = (name) => {
  const at = process.argv.indexOf(name);
  return at > 0 ? process.argv[at + 1] : null;
};
const [SITE, STYLE, SHOTS, SERVE] = ["--site", "--style", "--shots", "--serve"].map(argument);
const BROWSERS = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
];
const MIME = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json" };
const CI_DATA = "https://raw.githubusercontent.com/kromych/badc-perf-data/main/";

const frontends = JSON.parse(await readFile(join(HERE, "performance/frontends.json"), "utf8"));
const findings = JSON.parse(await readFile(join(HERE, "performance/findings.json"), "utf8")).findings;

// ---- Two commits of CI on two runners ----

const SHA = { new: "a".repeat(40), old: "b".repeat(40) };
const ciRecord = (sha, factor) => ({
  schema: 3,
  taken: sha === SHA.new ? "2026-12-27T09:40:44Z" : "2026-12-20T09:40:44Z",
  commit: { sha, branch: "master" },
  machine: { system: "Linux", arch: "x86_64", cpu: "<b>Some CPU</b>" },
  compilers: [{ name: "badc -O", version: "badc 1" }, { name: "gcc -O2", version: "gcc 2" }, { name: "tcc", version: "tcc 3" }],
  fixtures: ["fib.c", "crc32.c"],
  results: ["fib.c", "crc32.c"].flatMap((fixture, i) => [
    { fixture, compiler: "gcc -O2", run_ms: 100, compile_ms: 40, binary_bytes: 20480 },
    { fixture, compiler: "badc -O", run_ms: (80 + 50 * i) * factor, compile_ms: 10, binary_bytes: 10240 },
    { fixture, compiler: "tcc", run_ms: 400, compile_ms: 2, binary_bytes: 5120 },
  ]),
  benches: [{ suite: "cpython", name: "microbench", compiler: "badc -O", run_ms: 300 }, { suite: "cpython", name: "microbench", compiler: "gcc -O2", run_ms: 200 }],
  provenance: { source: "measured", url: "https://github.com/kromych/badc/actions/runs/1" },
});
const ciFiles = new Map();
const ciIndex = { schema: 2, runs: [] };
for (const [name, sha] of Object.entries(SHA)) {
  for (const runner of ["linux-box", "arm-box"]) {
    const path = `runs/${sha}/${runner}.json`;
    const record = ciRecord(sha, name === "new" ? 1 : 2);
    ciFiles.set(path, record);
    ciIndex.runs.push({ sha, branch: name === "new" ? "topic/x" : "master", runner, taken: record.taken, path });
  }
}
ciFiles.set("index.json", ciIndex);

// ---- data.js ----

function checkData() {
  const { DEFAULTS, complete, parseHash, writeHash, select, frontendRuns } = data;
  assert.deepEqual(parseHash(""), DEFAULTS);
  assert.equal(writeHash(DEFAULTS), "#");
  const some = complete({ set: "ci", host: "ubuntu-latest", branch: "debt/release-0.6.1", find: "a b&c", sort: "kernel" });
  assert.equal(some.metric, "run_ms");
  assert.equal(some.against, "gcc -O2");
  assert.deepEqual(parseHash(writeHash(some)), some, writeHash(some));
  assert.deepEqual(parseHash("#set=nothing&metric=run_ms&sort=x&show=y&%=1"), DEFAULTS, "values that the page does not know are dropped");
  // The address of two runs that the page before this one wrote.
  const two = parseHash(`#a=${SHA.old.slice(0, 12)}/linux-box&b=${SHA.new.slice(0, 12)}/linux-box`);
  assert.equal([two.set, two.run, two.other, two.host, two.against].join(), ["ci", "a".repeat(12), "b".repeat(12), "linux-box", data.ANOTHER_RUN].join());

  // Newer runs hide the older results of the kernels that they have.
  const run = (taken, commit, badc, languages) => ({
    taken, commit, suite: "native", machine: { arch: "x86_64" }, compilers: { badc: "badc 1.2.3 (x)" },
    results: languages.map((language) => ({ language, kernel: "fib", reference: "cc", samples: { badc: { ms: badc, instructions: [600], cycles: [200] }, reference: { ms: [100, 100, 100] } } })),
  });
  const runs = frontendRuns({ runs: [run("2026-01-01", "1".repeat(40), [300, 300, 300], ["c", "zig"]), run("2026-01-02", "2".repeat(40), [50, 200, 60], ["c"]), { broken: true }] });
  const rows = (partial) => select({ runs }, complete(partial)).shown;
  assert.deepEqual(rows({}).map((r) => [r.language, r.badc, r.ratio]), [["zig", 300, 3], ["c", 60, 0.6]]);
  assert.deepEqual(rows({ sort: "ratio" }).map((r) => r.language), ["c", "zig"]);
  assert.deepEqual(rows({ show: "faster" }).map((r) => r.language), ["c"]);
  assert.deepEqual(rows({ find: "ZIG fib" }).map((r) => r.language), ["zig"]);
  assert.deepEqual(rows({ metric: "ipc" }).map((r) => [r.badc, r.reference, r.ratio]), [[3, null, null], [3, null, null]]);
  assert.deepEqual(rows({ against: data.ANOTHER_RUN, other: "1".repeat(12) }).map((r) => [r.language, r.ratio]), [["c", 0.2]]);
  assert.equal(data.spreadOf({ ms: [50, 200, 60] }, "ms"), 2.5);
  assert.equal(data.headline(data.overview(runs)), "The median kernel is faster for C and slower for Zig.");
  assert.equal(data.overview(runs).measured, `Measured with badc 1.2.3 (${"2".repeat(12)}) on 2026-01-02; Zig with badc 1.2.3 (${"1".repeat(12)}) on 2026-01-01.`);
  const row = (language, hostName, taken) => ({ language, hostName, run: { commit: taken.repeat(8), taken, version: taken } });
  assert.match(data.measuredWith([row("c", "A", "2"), row("c", "B", "2"), row("c3", "A", "1"), row("zig", "A", "2"), row("zig", "B", "1")]), /^Measured with badc 2 .+; Zig on B and C3 with badc 1 .+\.$/);
  assert.equal(data.measuredWith([]), "");
  assert.deepEqual([0, 0.0000089, 0.0123, 5.678, 123.45, 12345].map(data.number), ["0", "0.0000089", "0.0123", "5.68", "123.5", "12,345"]);
  assert.equal(data.number(null), "\u2014");

  // The published data: every result has rounds of both programs, a source, and a verdict.
  const published = frontendRuns(frontends);
  assert.ok(published.length > 0);
  for (const { results, machine, commit } of published) {
    assert.ok(machine.arch && data.isCommit(commit));
    for (const row of results) {
      const name = `${row.language} ${row.kernel}`;
      assert.ok(row.language in data.LANGUAGES, name);
      assert.ok(row.samples.badc.ms.length > 0 && row.samples.reference.ms.length > 0, name);
      assert.ok(["ms", "cycles", "instructions"].includes(row.verdict.by), name);
      const source = data.sourceOf(["crypto", "compress", "stb", "sqlite", "sqlite_bench", "quickjs_bench"].includes(row.kernel) ? "libraries" : "native", row.language, row.kernel);
      assert.ok(existsSync(join(HERE, "../..", source)), `${name}: no ${source}`);
    }
  }
  const all = select({ runs: published }, complete({})).all;
  for (const finding of findings) {
    assert.ok(finding.title && finding.why && finding.where.length, `a finding lacks a part: ${finding.title}`);
    assert.ok(all.some((row) => data.findingsFor([finding], row).length), `${finding.title}: explains no result`);
  }
  return all.length;
}

// ---- The browser ----

class Browser {
  constructor(socket) {
    this.socket = socket;
    this.next = 0;
    this.waiting = new Map();
    this.problems = [];
    this.requests = [];
    this.isOffline = false;
    socket.addEventListener("message", ({ data: text }) => this.receive(JSON.parse(text)));
  }

  static async open(port) {
    for (let i = 0; i < 100; i += 1) {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = targets.find((t) => t.type === "page");
      if (page) {
        const socket = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          socket.addEventListener("open", resolve);
          socket.addEventListener("error", reject);
        });
        return new Browser(socket);
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error("the browser has no page");
  }

  send(method, params = {}) {
    const id = (this.next += 1);
    this.socket.send(JSON.stringify({ id, method, params }));
    return new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject, method }));
  }

  receive({ id, result, error, method, params }) {
    if (id) {
      const { resolve, reject, method: asked } = this.waiting.get(id);
      this.waiting.delete(id);
      if (error) reject(new Error(`${asked}: ${error.message}`));
      else resolve(result);
    } else if (method === "Runtime.exceptionThrown") {
      this.problems.push(params.exceptionDetails.exception?.description || params.exceptionDetails.text);
    } else if (method === "Network.requestWillBeSent") {
      this.requests.push(params.request.url);
    } else if (method === "Fetch.requestPaused") {
      this.answer(params);
    }
  }

  answer({ requestId, request }) {
    const file = ciFiles.get(request.url.slice(CI_DATA.length));
    if (this.isOffline) return this.send("Fetch.failRequest", { requestId, errorReason: "InternetDisconnected" });
    return this.send("Fetch.fulfillRequest", {
      requestId,
      responseCode: file ? 200 : 404,
      responseHeaders: [{ name: "access-control-allow-origin", value: "*" }],
      body: Buffer.from(file ? JSON.stringify(file) : "").toString("base64"),
    });
  }

  async eval(expression) {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(`${expression}: ${exceptionDetails.exception?.description}`);
    return result.value;
  }

  async until(expression, what) {
    for (let i = 0; i < 200; i += 1) {
      if (await this.eval(expression)) return;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw new Error(`${what} did not happen; the page says: ${await this.eval(`document.getElementById("status")?.textContent`)}`);
  }

  async press(key, code = key) {
    const text = key === "Enter" ? "\r" : undefined;
    await this.send("Input.dispatchKeyEvent", { type: "keyDown", key, code, text, windowsVirtualKeyCode: { Enter: 13, Tab: 9 }[key] });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", key, code });
  }

  async shot(name) {
    if (!SHOTS) return;
    const { data: image } = await this.send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });
    await writeFile(join(SHOTS, `${name}.png`), Buffer.from(image, "base64"));
  }
}

const rowsShown = `document.querySelectorAll("#rows .row").length`;
const status = `document.getElementById("status").textContent`;
const settled = `document.getElementById("results")?.getAttribute("aria-busy") === "false"`;
const choose = (id, value) => `(() => { const e = document.getElementById(${JSON.stringify(id)}); e.value = ${JSON.stringify(value)};
  e.dispatchEvent(new Event(e.tagName === "INPUT" ? "input" : "change")); return e.value === ${JSON.stringify(value)}; })()`;
const cells = `[...document.querySelectorAll("#rows .row")].map((r) => [...r.children].map((c) => c.innerText.trim()))`;

/** Text without enough contrast to what is behind it (WCAG 2.1, 1.4.3). */
const FAINT = `(() => {
  const parse = (c) => c.match(/[\\d.]+/g).map(Number);
  const light = ([r, g, b]) => [r, g, b].map((v) => v / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
  const behind = (e) => { for (let n = e; n; n = n.parentElement) { const c = parse(getComputedStyle(n).backgroundColor); if (c.length < 4 || c[3] > 0) return c; } return [255, 255, 255]; };
  const faint = new Set();
  const walker = document.createTreeWalker(document.getElementById("perf"), NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const e = walker.currentNode.parentElement;
    if (!walker.currentNode.textContent.trim() || !e.checkVisibility() || e.closest("option")) continue;
    const [a, b] = [light(parse(getComputedStyle(e).color)), light(behind(e))].sort((x, y) => y - x);
    if ((a + 0.05) / (b + 0.05) < 4.5) faint.add(e.tagName + "." + e.className + ": " + walker.currentNode.textContent.trim().slice(0, 30));
  }
  return [...faint];
})()`;

async function checkPage(browser, origin, count) {
  const open = async (hash) => {
    await browser.send("Page.navigate", { url: "about:blank" });
    await browser.send("Page.navigate", { url: `${origin}/performance/${hash}` });
    await browser.until(settled, `loading ${hash || "the page"}`);
  };
  await browser.send("Page.enable");
  await browser.send("Runtime.enable");
  await browser.send("Network.enable");
  await browser.send("Fetch.enable", { patterns: [{ urlPattern: `${CI_DATA}*` }] });
  const size = (width, height, mobile = false) => browser.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile });
  const scheme = (value) => browser.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value }] });

  // The start: a sentence and a table of medians, then every newest kernel, the slowest first.
  await size(1280, 900);
  await scheme("light");
  await open("");
  assert.equal(await browser.eval(rowsShown), count);
  assert.match(await browser.eval(`document.getElementById("headline").textContent`), /^The median kernel is .+\.$/);
  assert.ok((await browser.eval(`document.querySelectorAll("#overview tbody tr").length`)) >= 6);
  assert.match(await browser.eval(status), new RegExp(`^${count} results, median ratio .+ over 10% behind, .+ ahead\\.$`));
  assert.ok(await browser.eval(`document.getElementById("table").getBoundingClientRect().top < 900`), "the table starts on the first screen");
  const measured = `document.getElementById("measured").textContent`;
  assert.match(await browser.eval(measured), /^Measured with badc \d.+ on 20.+\.$/);
  assert.ok((await browser.eval(`document.querySelector("#overview caption").textContent`)).endsWith(await browser.eval(measured)), "the summary names the same runs");
  await browser.shot("start-light");

  // The mark of a time that does not decide leaves the number in its column.
  const edges = `[...document.querySelectorAll("#rows td.ratio > span:last-child")].map((e) => { const r = document.createRange(); r.selectNodeContents(e.firstChild); return Math.round(r.getBoundingClientRect().right); })`;
  assert.equal(new Set(await browser.eval(edges)).size, 1, "the ratios end at one line");

  // A list narrows the table and goes into the address; the browser's back undoes it.
  assert.ok(await browser.eval(choose("language", "fortran")));
  await browser.until(`location.hash === "#language=fortran"`, "the language in the address");
  assert.ok((await browser.eval(cells)).every((row) => row[1] === "Fortran"));
  assert.ok(await browser.eval(choose("kernel", "horner")));
  await browser.until(`location.hash === "#language=fortran&kernel=horner"`, "the kernel in the address");
  assert.equal(await browser.eval(rowsShown), 2);
  await browser.eval("history.back()");
  await browser.until(`document.getElementById("kernel").value === "" && ${rowsShown} > 2`, "going back");
  await browser.eval(`document.getElementById("reset").click()`);
  await browser.until(`${rowsShown} === ${count}`, "the reset");

  // A cell of the summary selects its language and host.
  await browser.eval(`document.querySelector("#overview tbody button").click()`);
  await browser.until(`document.getElementById("language").value === "c" && document.getElementById("host").value !== ""`, "the choice from the summary");

  // The search takes several words, and the live region tells the number of results.
  await open("");
  await browser.eval(choose("find", "fortran dgemm"));
  assert.match(await browser.eval(status), /^2 results/);
  await browser.eval(choose("find", "no such kernel"));
  assert.equal(await browser.eval(status), "No result matches. Reset the selection to see all of them.");
  assert.ok(await browser.eval(`document.getElementById("table").hidden`));

  // Sorting by the keyboard: the button keeps the focus, the header tells the order.
  await open("");
  const header = (i) => `document.querySelectorAll("#head button")[${i}]`;
  await browser.eval(`${header(0)}.focus()`);
  await browser.press("Enter");
  assert.equal(await browser.eval(`document.querySelectorAll("#head th")[0].getAttribute("aria-sort")`), "ascending");
  assert.ok(await browser.eval(`document.activeElement === ${header(0)}`));
  assert.equal((await browser.eval(cells))[0][0], "adler32");
  await browser.press("Enter");
  assert.equal(await browser.eval("location.hash"), "#sort=-kernel");

  // A row opens by the keyboard, and shows its metrics and its sources.
  await open("#kernel=dgemm&language=c3&host=x86_64");
  await browser.eval(`document.querySelector("#rows .toggle").focus()`);
  await browser.press("Enter");
  const more = `document.getElementById(document.querySelector("#rows .toggle").getAttribute("aria-controls"))`;
  assert.equal(await browser.eval(`document.querySelector("#rows .toggle").getAttribute("aria-expanded")`), "true");
  assert.match(await browser.eval(`${more}.innerText`), /Time, ms[\s\S]*Rounds in ms[\s\S]*Measured 20/);
  const sources = await browser.eval(`[...${more}.querySelectorAll("a")].map((a) => a.href)`);
  assert.ok(sources.some((href) => /\/blob\/[0-9a-f]{40}\/tests\/perf\/c3\/dgemm\.c3$/.test(href)), sources.join(" "));
  await browser.shot("details-light");

  // C programs: the newest commit on every runner, and only then is its data asked for.
  assert.ok(!browser.requests.some((url) => url.startsWith(CI_DATA)), "the first view asks for no CI data");
  await browser.eval(choose("set", "ci"));
  await browser.until(`${rowsShown} === 6`, "the CI results");
  assert.equal(await browser.eval(measured), "");
  const sorted = (await browser.eval(cells)).map((row) => [row[0], row[2], row[3], row[6]]);
  assert.deepEqual(sorted.filter((row) => row[1] === "arm-box"), [["cpython microbench", "arm-box", "gcc -O2", "1.50\u00d7"], ["crc32.c", "arm-box", "gcc -O2", "1.30\u00d7"], ["fib.c", "arm-box", "gcc -O2", "0.80\u00d7"]]);
  await browser.eval(choose("metric", "binary_bytes"));
  await browser.until(`${rowsShown} === 4`, "the sizes");
  assert.deepEqual((await browser.eval(cells))[0].slice(4, 7), ["10.00", "20.00", "0.50\u00d7"]);
  await browser.eval(`document.querySelector("#rows .toggle").click()`);
  assert.equal(await browser.eval(`${more}.querySelectorAll("table > tbody > tr").length`), 3, "a row lists every compiler");
  assert.equal(await browser.eval(`${more}.querySelectorAll("b").length`), 0, "text of a record stays text");
  await browser.shot("ci-light");

  // Every view offers every language. One that CI does not measure opens the kernels.
  const languages = `[...document.getElementById("language").options].map((o) => o.text)`;
  assert.deepEqual(await browser.eval(languages), ["All", ...Object.values(data.LANGUAGES)]);
  assert.ok(await browser.eval(choose("language", "rust")));
  await browser.until(`location.hash === "#language=rust"`, "the kernels in a language that CI lacks");
  assert.ok((await browser.eval(cells)).every((row) => row[1] === "Rust"));

  // Two runs, by the lists and by an address of the page before this one.
  await open("#set=ci");
  await browser.eval(choose("against", data.ANOTHER_RUN));
  await browser.until(`${status} === "Choose the run to compare with."`, "the question for the other run");
  await browser.eval(choose("other", SHA.old.slice(0, 12)));
  await browser.until(`${rowsShown} === 6`, "the comparison of two runs");
  await open(`#a=${SHA.old.slice(0, 12)}/linux-box&b=${SHA.new.slice(0, 12)}/linux-box`);
  const compared = await browser.eval(cells);
  assert.equal(compared.length, 8, "every compiler of three programs on one runner");
  assert.ok(compared.some((row) => row[0] === "fib.c" && row[6] === "0.50\u00d7"));

  // Without the network: a message, and another try.
  browser.isOffline = true;
  await open("#set=ci");
  assert.match(await browser.eval(status), /^The measurements did not load: .+\.$/);
  await browser.shot("failure-light");
  browser.isOffline = false;
  await browser.eval(`document.getElementById("retry").click()`);
  await browser.until(`${rowsShown} === 6`, "the second try");
  ciFiles.delete(`runs/${SHA.new}/arm-box.json`);
  await open("#set=ci");
  assert.match(await browser.eval(status), /did not load: .+ answered 404\.$/);
  ciFiles.set(`runs/${SHA.new}/arm-box.json`, ciRecord(SHA.new, 1));

  // Names for assistive technology: each control has a label, each table its headers.
  await open("");
  assert.deepEqual(await browser.eval(`[...document.querySelectorAll("#perf :is(select, input)")].filter((e) => !e.labels?.length).map((e) => e.id)`), []);
  assert.deepEqual(await browser.eval(`[...document.querySelectorAll("#perf th:not([scope])")].length`), 0);
  assert.deepEqual(await browser.eval(`[...document.querySelectorAll("#perf table")].filter((t) => !t.caption).length`), 0);
  assert.equal(await browser.eval(`document.getElementById("status").getAttribute("role")`), "status");

  // Both color schemes, wide and on a phone, with a row and the notes open.
  for (const [name, width, height] of [["wide", 1280, 900], ["phone", 360, 740]]) {
    for (const colors of ["light", "dark"]) {
      await size(width, height, name === "phone");
      await scheme(colors);
      await open("#language=rust");
      if (!(await browser.eval(rowsShown))) await open("#language=c");
      await browser.eval(`document.querySelector("#rows .toggle").click(); document.querySelectorAll("#perf details").forEach((d) => { d.open = true; });`);
      assert.deepEqual(await browser.eval(FAINT), [], `${name}, ${colors}: faint text`);
      // A phone widens its window to what does not fit, so the width asked for is the measure.
      const outside = await browser.eval(`document.documentElement.scrollWidth <= ${width} ? [] : [...document.querySelectorAll("#perf *")]
        .filter((e) => e.checkVisibility() && e.getBoundingClientRect().right > ${width})
        .map((e) => [e.tagName, e.id, e.className, Math.round(e.getBoundingClientRect().right), e.textContent.slice(0, 30)].join(" "))`);
      assert.deepEqual(outside.slice(0, 12), [], `${name}, ${colors}: wider than ${width} px`);
      const luminance = await browser.eval(`getComputedStyle(document.body).backgroundColor`);
      assert.equal(luminance, colors === "dark" ? "rgb(25, 25, 25)" : "rgb(255, 255, 255)");
      await browser.eval(`document.querySelectorAll("#perf details").forEach((d) => { d.open = false; }); scrollTo(0, 0)`);
      await browser.shot(`${name}-${colors}`);
      await browser.eval(`document.getElementById("table").scrollIntoView()`);
      await browser.shot(`${name}-${colors}-table`);
    }
  }
  const small = await browser.eval(`[...document.querySelectorAll("#perf :is(button, select, input)")].filter((e) => e.checkVisibility() && e.getBoundingClientRect().height < 24).map((e) => e.outerHTML.slice(0, 60))`);
  assert.deepEqual(small, [], "targets under 24 px (WCAG 2.2, 2.5.8)");

  assert.deepEqual(browser.problems, []);
  const foreign = browser.requests.filter((url) => !url.startsWith(origin) && !url.startsWith(CI_DATA) && !/^(data|about):/.test(url));
  assert.deepEqual(foreign, [], "requests to other sites");
}

// ---- The site ----

/** The page as Jekyll makes it: in the layout that its front matter names, with the Liquid tags of
 *  the layout filled in. Jekyll has a default layout for Markdown pages only. */
async function rendered() {
  const [, front, body] = (await readFile(join(HERE, "performance/index.html"), "utf8")).split(/^---$/m);
  if (!/^layout: default$/m.test(front)) return body;
  const layout = await readFile(join(HERE, "layout.html"), "utf8");
  return layout
    .replace("{% seo %}", "<title>Performance | badc</title>")
    .replace(/\{\{ site\.lang[^}]*\}\}/, "en-US")
    .replace(/\{\{ site\.description[^}]*\}\}/, '""')
    .replace(/\{\{ '([^']*)' \| relative_url \}\}/g, "$1")
    .replace(/\{\{ content \}\}/, () => body);
}

function serve(port) {
  const server = createServer(async (request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://localhost").pathname).replace(/\/$/, "/index.html");
    try {
      if (path.includes("..")) throw new Error("outside of the site");
      const body = SITE ? await readFile(join(SITE, path))
        : path === "/performance/index.html" ? await rendered()
          : path === "/assets/css/style.css" ? await readFile(STYLE)
            : await readFile(join(HERE, path));
      response.writeHead(200, { "content-type": MIME[extname(path)] || "application/octet-stream", "cache-control": "no-store" });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  return new Promise((resolve) => server.listen(port, "127.0.0.1", () => resolve(server)));
}

async function launch(profile) {
  const path = BROWSERS.find((p) => p && existsSync(p));
  if (!path) throw new Error("no browser found; set CHROME to a Chromium-based browser");
  const flags = ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check"];
  // A CI runner's kernel may refuse the sandbox's user namespaces.
  if (process.env.CI) flags.push("--no-sandbox");
  const process_ = spawn(path, [...flags, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  const port = await new Promise((resolve, reject) => {
    let text = "";
    const timer = setTimeout(() => reject(new Error(`the browser did not start: ${text}`)), 30000);
    process_.stderr.on("data", (chunk) => {
      const found = /DevTools listening on ws:\/\/[^:]+:(\d+)/.exec((text += chunk));
      if (found) {
        clearTimeout(timer);
        resolve(found[1]);
      }
    });
  });
  return { process: process_, port };
}

const server = await serve(Number(SERVE) || 0);
const origin = `http://127.0.0.1:${server.address().port}`;
if (SERVE) {
  console.log(`${origin}/performance/`);
} else {
  const count = checkData();
  const profile = await mkdtemp(join(tmpdir(), "badc-performance-"));
  const chrome = await launch(profile);
  try {
    await checkPage(await Browser.open(chrome.port), origin, count);
    console.log("performance page: ok");
  } finally {
    const ended = new Promise((resolve) => chrome.process.once("exit", resolve));
    chrome.process.kill();
    await ended;
    await rm(profile, { recursive: true, force: true, maxRetries: 5 });
    server.close();
  }
}
