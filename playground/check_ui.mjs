// The debugger's page in a headless Chromium-based browser, driven over the
// DevTools protocol: keyboard operation and focus, the live region, the
// breakpoints a session starts with, the stop fallback, the editor lock, the
// coarse-pointer target sizes, forced colors, the 150% interface scale, the
// example menu, and a project saved in debug mode.
//   node playground/check_ui.mjs [--shots DIR]
// Needs Node 22 or later (WebSocket), site/badc_playground.wasm (build.py),
// and a browser: $CHROME, or one found in the usual places.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";

const SITE = new URL("./site/", import.meta.url);
const BROWSERS = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
];
const MIME = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".wasm": "application/wasm",
};
const shotsAt = process.argv.indexOf("--shots");
const SHOTS = shotsAt > 0 ? process.argv[shotsAt + 1] : null;

// Line numbers below refer to this program.
const PROGRAM = `#include <stdio.h>
struct pt { int x; int y; };
int scale(struct pt *p, int k) {
    int s = p->x * k;
    return s + p->y;
}
int main(void) {
    struct pt a = { 2, 3 };
    int r = 0;
    for (int i = 0; i < 3; i++)
        r += scale(&a, i);
    printf("%d\\n", r);
    return 0;
}
// end
`;
const SPIN = "int main(void) {\n    volatile int k = 0;\n    while (1) {\n        k++;\n    }\n}\n";

// Counts the workers the page makes, and drops its `stop` commands while
// `__dropStop` is set, to stand for a worker that does not answer.
const PAGE_HOOK = `
window.__workers = 0;
window.__dropStop = false;
const PageWorker = window.Worker;
window.Worker = class extends PageWorker {
  constructor(...args) {
    super(...args);
    window.__workers++;
  }
  postMessage(msg, transfer) {
    if (window.__dropStop && msg && msg.op === "stop") return;
    return super.postMessage(msg, transfer);
  }
};
`;

class Cdp {
  constructor(url) {
    this.ws = new WebSocket(url);
    this.next = 0;
    this.pending = new Map();
  }

  async open() {
    await new Promise((resolve, reject) => {
      this.ws.onopen = resolve;
      this.ws.onerror = () => reject(new Error("DevTools connection failed"));
    });
    this.ws.onmessage = (event) => {
      const msg = JSON.parse(event.data);
      const call = this.pending.get(msg.id);
      if (!call) return;
      this.pending.delete(msg.id);
      if (msg.error) call.reject(new Error(`${call.method}: ${msg.error.message}`));
      else call.resolve(msg.result);
    };
  }

  send(method, params = {}) {
    const id = ++this.next;
    this.ws.send(JSON.stringify({ id, method, params }));
    return new Promise((resolve, reject) => this.pending.set(id, { method, resolve, reject }));
  }

  async eval(expression) {
    const r = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    }
    return r.result.value;
  }

  async waitFor(expression, what, ms = 20000) {
    const deadline = Date.now() + ms;
    for (;;) {
      const value = await this.eval(expression);
      if (value) return value;
      if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  }

  async key(key, code, keyCode, text) {
    const base = { key, code, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode };
    await this.send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", ...base, text });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", ...base });
  }

  tab() {
    return this.key("Tab", "Tab", 9);
  }

  enter() {
    return this.key("Enter", "Enter", 13, "\r");
  }

  space() {
    return this.key(" ", "Space", 32, " ");
  }

  async shot(name) {
    if (!SHOTS) return;
    // The dots' color transitions end before the capture.
    await new Promise((resolve) => setTimeout(resolve, 250));
    const { data } = await this.send("Page.captureScreenshot", { format: "png" });
    const file = join(SHOTS, `${name}.png`);
    await writeFile(file, Buffer.from(data, "base64"));
    console.log(`   screenshot: ${file}`);
  }
}

function serveSite() {
  const server = createServer(async (req, res) => {
    let path = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
    if (path.endsWith("/")) path += "index.html";
    const file = new URL(`.${path}`, SITE);
    if (!file.href.startsWith(SITE.href)) {
      res.writeHead(403).end();
      return;
    }
    try {
      const body = await readFile(file);
      res.writeHead(200, { "content-type": MIME[extname(path)] || "application/octet-stream", "cache-control": "no-store" });
      res.end(body);
    } catch {
      res.writeHead(404).end();
    }
  });
  return new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server)));
}

async function launchBrowser(profile) {
  const path = BROWSERS.find((p) => p && existsSync(p));
  if (!path) throw new Error("no browser found; set CHROME to a Chromium-based browser");
  const proc = spawn(
    path,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--window-size=1400,1000",
      // A CI runner's kernel may refuse the sandbox's user namespaces.
      ...(process.env.CI ? ["--no-sandbox"] : []),
      "about:blank",
    ],
    { stdio: ["ignore", "ignore", "pipe"] }
  );
  const endpoint = await new Promise((resolve, reject) => {
    let err = "";
    const timer = setTimeout(() => reject(new Error(`browser did not start: ${err}`)), 30000);
    proc.stderr.on("data", (chunk) => {
      err += chunk;
      const m = /DevTools listening on (ws:\/\/[^\s]+)/.exec(err);
      if (m) {
        clearTimeout(timer);
        resolve(m[1]);
      }
    });
    proc.on("exit", (code) => reject(new Error(`browser exited with ${code}: ${err}`)));
  });
  return { proc, port: new URL(endpoint).port };
}

async function pageTarget(port) {
  for (let i = 0; i < 100; i++) {
    const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = list.find((t) => t.type === "page");
    if (page) return page.webSocketDebuggerUrl;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error("no page target");
}

const q = JSON.stringify;
const status = (cdp) => cdp.eval(`document.getElementById("status-pill").textContent`);
const focusKey = (cdp) => cdp.eval(`document.activeElement?.dataset?.focusKey || document.activeElement?.id || document.activeElement?.tagName`);
const announced = (cdp) => cdp.eval(`document.getElementById("dbg-announce").textContent.trim()`);

async function setCaretLine(cdp, line) {
  await cdp.eval(`(() => {
    const ed = document.getElementById("code-editor");
    const lines = ed.value.split("\\n");
    let at = 0;
    for (let i = 0; i < ${line} - 1; i++) at += lines[i].length + 1;
    ed.focus();
    ed.setSelectionRange(at, at);
    ed.dispatchEvent(new KeyboardEvent("keyup", { key: "ArrowDown" }));
  })()`);
}

async function loadProgram(cdp, source) {
  await cdp.eval(`(() => {
    const ed = document.getElementById("code-editor");
    ed.value = ${q(source)};
    ed.dispatchEvent(new Event("input"));
  })()`);
}

const gutterClick = (line) => `document.querySelector('#line-numbers .ln[data-line="${line}"]').click()`;
const pausedAt = (line) => `document.getElementById("status-pill").textContent.startsWith("paused") && document.getElementById("dbg-loc-text").textContent.includes("main.c:${line}")`;

async function run(cdp, origin) {
  await cdp.send("Page.enable");
  await cdp.send("Runtime.enable");
  await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: PAGE_HOOK });
  await cdp.send("Page.navigate", { url: `${origin}/` });
  await cdp.waitFor(`document.getElementById("version-badge")?.classList.contains("badge-ok")`, "the module to load", 60000);
  await cdp.waitFor(`!document.getElementById("debug-btn").disabled`, "the first run to end");
  await loadProgram(cdp, PROGRAM);
  // Entering Debug mode starts a session; it is stopped at its entry.
  await cdp.eval(`document.querySelector('.tab[data-mode="debug"]').click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "paused (entry)"`, "the entry stop");
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await cdp.waitFor(`!document.getElementById("code-editor").readOnly`, "the editor unlocked");

  // F9 in the editor and the Breakpoint button, reached with Tab, toggle the
  // caret line's breakpoint; the button's pressed state and the live region
  // report it.
  await setCaretLine(cdp, 5);
  await cdp.key("F9", "F9", 120);
  assert.equal(await announced(cdp), "Breakpoint set at main.c:5");
  await cdp.eval(`document.getElementById("add-file-btn").focus()`);
  await cdp.tab();
  assert.equal(await focusKey(cdp), "bp-toggle-btn");
  assert.equal(await cdp.eval(`document.getElementById("bp-toggle-btn").getAttribute("aria-pressed")`), "true");
  await cdp.space();
  assert.equal(await announced(cdp), "Breakpoint removed from main.c:5");
  assert.equal(await cdp.eval(`document.getElementById("bp-toggle-btn").getAttribute("aria-pressed")`), "false");
  await cdp.enter();
  assert.equal(await announced(cdp), "Breakpoint set at main.c:5");
  assert.equal(await cdp.eval(`document.getElementById("line-numbers").getAttribute("aria-hidden")`), "true");
  console.log("1. F9 and the Breakpoint button by keyboard, pressed state, announcement: ok");

  // Breakpoints edited while the program compiles are the ones it starts
  // with: line 5's is removed and line 9's added in the task that starts it.
  await cdp.eval(`(() => {
    document.getElementById("debug-btn").click();
    if (document.getElementById("dbg-loc-text").textContent !== "compiling\\u2026") throw new Error("not compiling");
    ${gutterClick(5)};
    ${gutterClick(9)};
  })()`);
  await cdp.waitFor(pausedAt(9), "the stop at line 9");
  assert.equal(await announced(cdp), "Paused, breakpoint, in main() at main.c:9");
  assert.equal(await cdp.eval(`document.getElementById("code-editor").readOnly`), true);
  console.log("2. breakpoints edited while compiling apply; the stop is announced: ok");

  // The editor is locked while a session is active.
  await cdp.eval(`document.getElementById("code-editor").focus()`);
  await cdp.send("Input.insertText", { text: "zz" });
  assert.equal(await cdp.eval(`document.getElementById("code-editor").value`), PROGRAM);
  console.log("3. editor lock during a session: ok");

  // Enter on a variable's toggle expands it and keeps focus on the toggle.
  await cdp.eval(gutterClick(4));
  await cdp.eval(`document.getElementById("dbg-continue-btn").click()`);
  await cdp.waitFor(pausedAt(4), "the stop at line 4");
  await cdp.eval(`document.querySelector('.dbg-var-toggle[data-var-path="params:p"]').focus()`);
  assert.equal(await cdp.eval(`document.activeElement.getAttribute("aria-label")`), "p");
  await cdp.enter();
  await cdp.waitFor(`[...document.querySelectorAll("#dbg-vars-body .dbg-var-name")].some((e) => e.textContent === "x")`, "p's members");
  assert.equal(await focusKey(cdp), "var:params:p");
  assert.equal(await cdp.eval(`document.activeElement.getAttribute("aria-expanded")`), "true");
  console.log("4. Enter expands a variable; focus stays on its toggle: ok");

  // Enter on a caller frame selects it and keeps focus on it.
  await cdp.eval(`document.querySelector('.dbg-stack-row[data-frame-idx="1"]').focus()`);
  await cdp.enter();
  await cdp.waitFor(`document.querySelector('.dbg-stack-row[data-frame-idx="1"]').getAttribute("aria-current") === "true"`, "frame 1 selected");
  await cdp.waitFor(`[...document.querySelectorAll("#dbg-vars-body .dbg-var-name")].some((e) => e.textContent === "r")`, "main's locals");
  assert.equal(await focusKey(cdp), "frame:1");
  console.log("5. Enter selects a frame; focus stays on it: ok");

  // Removing a breakpoint from the list moves focus to the next one's remove
  // button.
  await cdp.eval(`document.querySelector('.dbg-bp-rm[data-focus-key="bp-rm:main.c:4"]').focus()`);
  await cdp.enter();
  assert.equal(await focusKey(cdp), "bp-rm:main.c:9");
  assert.equal(await announced(cdp), "Breakpoint removed from main.c:4");
  console.log("6. removing a breakpoint keeps focus in the list: ok");

  // A step that changes a variable marks it; an unverified breakpoint and a
  // verified one, in forced colors, differ by more than the background.
  await cdp.eval(`document.querySelector('.dbg-stack-row[data-frame-idx="0"]').click()`);
  await cdp.eval(gutterClick(15));
  await cdp.waitFor(`document.querySelector('#line-numbers .ln[data-line="15"]').classList.contains("bp-unverified")`, "line 15 unverified");
  await cdp.eval(gutterClick(4));
  await cdp.eval(`document.getElementById("dbg-continue-btn").click()`);
  await cdp.waitFor(pausedAt(4), "the second stop at line 4");
  // Step Over by keyboard: the button is disabled while the step runs and
  // has the focus again once it stops.
  await cdp.eval(`document.getElementById("dbg-step-over-btn").focus()`);
  await cdp.enter();
  await cdp.waitFor(pausedAt(5), "the step to line 5");
  assert.equal(await focusKey(cdp), "dbg-step-over-btn");
  await cdp.waitFor(`document.querySelector(".dbg-var-changed")`, "a changed variable");
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
  const forced = await cdp.eval(`(() => {
    const cs = (sel) => getComputedStyle(document.querySelector(sel));
    const ok = cs('#line-numbers .ln.has-bp:not(.bp-unverified) .ln-bp');
    const un = cs('#line-numbers .ln.bp-unverified .ln-bp');
    const dot = cs('.dbg-bp-dot:not(.unverified)');
    const undot = cs('.dbg-bp-dot.unverified');
    return {
      matches: matchMedia("(forced-colors: active)").matches,
      gutter: [ok.backgroundColor, ok.borderTopStyle, un.backgroundColor, un.borderTopStyle, ok.borderTopColor, un.borderTopColor],
      list: [dot.backgroundColor, dot.borderTopStyle, undot.backgroundColor, undot.borderTopStyle, dot.borderTopColor, undot.borderTopColor],
      changed: cs(".dbg-var-changed").borderLeftStyle,
      current: cs("#line-numbers .ln.dbg-current").outlineStyle,
    };
  })()`);
  assert.equal(forced.matches, true);
  for (const [fill, style, unfill, unstyle, edge, unedge] of [forced.gutter, forced.list]) {
    assert.notEqual(fill, unfill);
    assert.equal(style, "solid");
    assert.equal(unstyle, "dashed");
    assert.equal(edge, unedge, "both rings in the text color");
  }
  assert.equal(forced.changed, "double");
  assert.equal(forced.current, "solid");
  await cdp.shot("forced-colors");
  await cdp.send("Emulation.setEmulatedMedia", { features: [] });
  console.log("7. forced colors: breakpoint states, changed variable, current line: ok");

  // With a coarse pointer the debugger's controls are 44 by 44 px targets
  // (WCAG 2.5.5).
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }] });
  const coarse = await cdp.eval(`(() => {
    const sizes = {};
    for (const sel of [".dbg-var-toggle", ".dbg-bp-rm", ".dbg-stack-row", ".dbg-bp-jump", ".dbg-scope-head", "#bp-toggle-btn", "#dbg-step-over-btn", "#dbg-bp-clear-btn"]) {
      const r = document.querySelector(sel).getBoundingClientRect();
      sizes[sel] = [Math.round(r.width), Math.round(r.height)];
    }
    return { matches: matchMedia("(pointer: coarse)").matches, sizes };
  })()`);
  assert.equal(coarse.matches, true);
  for (const [sel, [w, h]] of Object.entries(coarse.sizes)) {
    assert.ok(w >= 44 && h >= 44, `${sel} is ${w}x${h}`);
  }
  await cdp.shot("coarse-pointer");
  // In Asm mode a tap on a line number toggles its breakpoint, where a mouse
  // click selects the line to track.
  await cdp.eval(`document.querySelector('.tab[data-mode="asm"]').click()`);
  await cdp.waitFor(`document.querySelector("#asm-pre .asm-line.asm-mapped")`, "the mapped listing");
  await cdp.eval(`document.querySelector('#line-numbers .ln[data-line="12"]').click()`);
  assert.equal(await cdp.eval(`document.querySelector('#line-numbers .ln[data-line="12"]').classList.contains("has-bp")`), true);
  await cdp.eval(gutterClick(12));
  await cdp.eval(`document.querySelector('.tab[data-mode="debug"]').click()`);
  assert.equal(await status(cdp), "paused (step)");
  await cdp.send("Emulation.setEmulatedMedia", { features: [] });
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: false });
  console.log("8. coarse pointer: 44 px targets, a tap on a line number toggles its breakpoint: ok");

  // At 150% the gutter's rows and the stopped line's band stay on the
  // editor's lines.
  await cdp.eval(`(() => {
    const sel = document.getElementById("set-ui-scale");
    sel.value = "1.5";
    sel.dispatchEvent(new Event("change"));
  })()`);
  const scaled = await cdp.eval(`(() => {
    const ed = document.getElementById("code-editor");
    const cs = getComputedStyle(ed);
    const lineTop = (n) => ed.getBoundingClientRect().top + parseFloat(cs.paddingTop) + (n - 1) * parseFloat(cs.lineHeight) - ed.scrollTop;
    const ln = document.querySelector('#line-numbers .ln[data-line="5"]').getBoundingClientRect().top;
    const band = document.querySelector(".dbg-current-band").getBoundingClientRect().top;
    return { root: getComputedStyle(document.documentElement).fontSize, ln, band, line: lineTop(5) };
  })()`);
  assert.equal(scaled.root, "24px");
  assert.ok(Math.abs(scaled.ln - scaled.line) < 1, `gutter row ${scaled.ln} vs line ${scaled.line}`);
  assert.ok(Math.abs(scaled.band - scaled.line) < 1, `band ${scaled.band} vs line ${scaled.line}`);
  await cdp.shot("scale-150");
  await cdp.eval(`(() => {
    const sel = document.getElementById("set-ui-scale");
    sel.value = "1";
    sel.dispatchEvent(new Event("change"));
  })()`);
  console.log("9. 150% scale: gutter and band aligned with the editor's lines: ok");

  // Clear by keyboard leaves the focus on the emptied list.
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await loadProgram(cdp, SPIN);
  await cdp.eval(gutterClick(4));
  await cdp.eval(`document.getElementById("dbg-bp-clear-btn").focus()`);
  await cdp.enter();
  assert.equal(await focusKey(cdp), "dbg-bp-list");

  // Continue and Pause by keyboard hand the focus to each other as they swap.
  await cdp.eval(`document.getElementById("debug-btn").click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "paused (entry)"`, "the entry stop");
  await cdp.eval(`document.getElementById("dbg-continue-btn").focus()`);
  await cdp.enter();
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "running\\u2026"`, "the running session");
  await cdp.waitFor(`document.activeElement.id === "dbg-pause-btn"`, "the focus on Pause");
  await cdp.enter();
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "paused (pause)"`, "the pause");
  assert.equal(await focusKey(cdp), "dbg-continue-btn");
  console.log("10. toolbar: Step Over, Continue and Pause keep the keyboard focus; Clear leaves it on the list: ok");

  // A stop that is answered keeps the worker.
  await cdp.eval(`document.getElementById("dbg-continue-btn").click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "running\\u2026"`, "the running session");
  const before = await cdp.eval("window.__workers");
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await new Promise((resolve) => setTimeout(resolve, 1500));
  assert.equal(await cdp.eval("window.__workers"), before, "an answered stop keeps the worker");
  assert.equal(await cdp.eval(`document.getElementById("code-editor").readOnly`), false);

  // A stop that is not answered within the bound replaces the worker, and a
  // session started meanwhile runs on the replacement.
  await cdp.eval(`document.getElementById("debug-btn").click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "paused (entry)"`, "the second entry stop");
  await cdp.eval(`document.getElementById("dbg-continue-btn").click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "running\\u2026"`, "the second running session");
  await cdp.eval("window.__dropStop = true");
  const t0 = Date.now();
  await cdp.eval(`(() => {
    document.getElementById("dbg-stop-btn").click();
    document.getElementById("debug-btn").click();
  })()`);
  assert.equal(await cdp.eval(`document.getElementById("code-editor").readOnly`), false);
  await cdp.waitFor(`window.__workers === ${before + 1}`, "the replacement worker", 5000);
  const waited = Date.now() - t0;
  assert.ok(waited >= 700, `replaced after ${waited} ms`);
  await cdp.eval("window.__dropStop = false");
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "paused (entry)"`, "the session on the replacement");
  assert.match(await announced(cdp), /^Paused, entry, in main\(\) at main\.c:2/);
  console.log(`11. stop fallback: answered stop keeps the worker; unanswered one replaces it after ${waited} ms: ok`);

  // The example menu is tested outside a debug session.
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await cdp.waitFor(`!document.getElementById("code-editor").readOnly`, "the editor unlocked after stop");

  // 12. The example menu: the examples at the root, the OS groups (Linux,
  // macOS, Windows) and Windows -> Drivers, keys, selection, the expansion of
  // the selected example's groups on reopening, and touch sizes.
  await cdp.eval(`document.getElementById("example-select").focus()`);
  await cdp.enter();
  await cdp.waitFor(`!document.getElementById("example-menu").classList.contains("hidden")`, "example menu open");
  const treeInfo = await cdp.eval(`(() => {
    const menu = document.getElementById("example-menu");
    const rootItems = [...menu.querySelectorAll(":scope > .example-item-row")].map((e) => e.dataset.exampleId);
    const rootGroups = [...menu.querySelectorAll(":scope > .example-group > .example-group-row")].map((e) => ({
      path: e.dataset.groupPath,
      expanded: e.getAttribute("aria-expanded"),
    }));
    return { rootItems, rootGroups };
  })()`);
  assert.ok(treeInfo.rootItems.includes("hello-fib"), "hello-fib stays in root");
  assert.ok(treeInfo.rootItems.includes("uefi-app"), "uefi-app stays in root");
  assert.ok(!treeInfo.rootItems.includes("linux-x11"), "linux-x11 moved out of root");
  assert.ok(!treeInfo.rootItems.includes("macos-cocoa"), "macos-cocoa moved out of root");
  assert.ok(!treeInfo.rootItems.includes("win-gui"), "win-gui moved out of root");
  assert.ok(!treeInfo.rootItems.includes("win-driver"), "win-driver moved out of root");
  assert.deepEqual(
    treeInfo.rootGroups.map((g) => g.path),
    ["Linux", "macOS", "Windows"]
  );
  assert.ok(treeInfo.rootGroups.every((g) => g.expanded === "false"), "OS groups start collapsed");

  // Expand Linux and macOS to verify their OS-specific demos.
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Linux"]').click()`);
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="macOS"]').click()`);
  const osItems = await cdp.eval(`(() => ({
    linux: [...document.querySelectorAll('.example-group[data-group-path="Linux"] .example-item-row')].map((e) => e.dataset.exampleId),
    macos: [...document.querySelectorAll('.example-group[data-group-path="macOS"] .example-item-row')].map((e) => e.dataset.exampleId),
  }))()`);
  assert.deepEqual(osItems.linux, ["linux-x11", "freestanding-elf"]);
  assert.deepEqual(osItems.macos, ["macos-cocoa", "macos-bundle"]);

  // Collapse Linux/macOS, then expand Windows and Windows/Drivers by keyboard ArrowRight.
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Linux"]').click()`);
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="macOS"]').click()`);
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Windows"]').focus()`);
  await cdp.key("ArrowRight", "ArrowRight", 39);
  assert.equal(await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Windows"]').getAttribute("aria-expanded")`), "true");
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Windows/Drivers"]').focus()`);
  await cdp.key("ArrowRight", "ArrowRight", 39);
  assert.equal(await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Windows/Drivers"]').getAttribute("aria-expanded")`), "true");
  const winTree = await cdp.eval(`(() => ({
    winDirect: [...document.querySelectorAll('.example-group[data-group-path="Windows"] > .example-group-children > .example-item-row')].map((e) => e.dataset.exampleId),
    drivers: [...document.querySelectorAll('.example-group[data-group-path="Windows/Drivers"] .example-item-row')].map((e) => e.dataset.exampleId),
  }))()`);
  assert.deepEqual(winTree.winDirect, ["win-gui"]);
  assert.deepEqual(winTree.drivers, [
    "win-driver",
    "win-driver-pnp",
    "win-driver-minifilter",
    "win-driver-ioctl",
    "win-driver-ioctl-ctl",
    "win-driver-registry",
    "win-driver-process",
    "win-driver-wfp",
  ]);
  await cdp.shot("example-hierarchy");

  // Coarse pointer: trigger and rows inside the open menu meet 44px height.
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }] });
  const pickerTouch = await cdp.eval(`(() => {
    const t = document.getElementById("example-select").getBoundingClientRect();
    const g = document.querySelector('.example-group-row[data-group-path="Windows/Drivers"]').getBoundingClientRect();
    const i = document.querySelector('.example-item-row[data-example-id="win-driver-minifilter"]').getBoundingClientRect();
    return { t: Math.round(t.height), g: Math.round(g.height), i: Math.round(i.height) };
  })()`);
  assert.ok(pickerTouch.t >= 44 && pickerTouch.g >= 44 && pickerTouch.i >= 44, `picker touch heights: ${JSON.stringify(pickerTouch)}`);
  await cdp.send("Emulation.setEmulatedMedia", { features: [] });
  await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: false });

  // Select a nested driver example via keyboard Enter; menu closes and loads it.
  await cdp.eval(`document.querySelector('.example-item-row[data-example-id="win-driver-ioctl"]').focus()`);
  // ArrowLeft from a depth-2 leaf moves focus up to its parent group (Windows/Drivers).
  await cdp.key("ArrowLeft", "ArrowLeft", 37);
  assert.equal(await cdp.eval(`document.activeElement?.dataset?.groupPath`), "Windows/Drivers");
  // Type-ahead: repeated letter cycles matching items ('p' -> PnP -> Process).
  await cdp.key("p", "KeyP", 80, "p");
  assert.equal(await cdp.eval(`document.activeElement?.dataset?.exampleId`), "win-driver-pnp");
  await cdp.key("p", "KeyP", 80, "p");
  assert.equal(await cdp.eval(`document.activeElement?.dataset?.exampleId`), "win-driver-process");
  await cdp.eval(`document.querySelector('.example-item-row[data-example-id="win-driver-ioctl"]').focus()`);
  await cdp.enter();
  await cdp.waitFor(`document.getElementById("example-menu").classList.contains("hidden")`, "example menu closed");
  assert.equal(await cdp.eval(`document.getElementById("example-trigger-text").textContent`), "IOCTL Device Driver (.sys)");
  assert.equal(await cdp.eval(`document.getElementById("target-select").value`), "windows-x64");
  assert.equal(await cdp.eval(`document.getElementById("binary-select").value`), "win-driver");
  await cdp.waitFor(`document.getElementById("status-pill").textContent.startsWith("built")`, "IOCTL driver built");
  const sehTokens = await cdp.eval(`[...document.querySelectorAll("#code-highlight .tok-kw")].map((e) => e.textContent)`);
  for (const kw of ["__try", "__except", "__finally", "__leave"]) {
    assert.ok(sehTokens.includes(kw), `SEH keyword ${kw} highlighted as tok-kw`);
  }

  // Reopening auto-expands ancestors and focuses the selected example; forced-colors
  // renders the selected row with distinct foreground/background; Escape closes even
  // after focus leaves a row and returns focus to the trigger.
  await cdp.eval(`document.getElementById("example-select").click()`);
  await cdp.waitFor(`!document.getElementById("example-menu").classList.contains("hidden")`, "example menu reopened");
  assert.equal(await cdp.eval(`document.activeElement?.dataset?.exampleId`), "win-driver-ioctl");
  await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
  const forcedPicker = await cdp.eval(`(() => {
    const row = document.querySelector('.example-item-row.is-selected');
    const cs = getComputedStyle(row);
    const lbl = getComputedStyle(row.querySelector('.example-row-label'));
    return { bg: cs.backgroundColor, fg: lbl.color, fca: cs.forcedColorAdjust };
  })()`);
  assert.equal(forcedPicker.fca, "none");
  assert.notEqual(forcedPicker.bg, forcedPicker.fg, "selected item remains legible in forced colors");
  await cdp.send("Emulation.setEmulatedMedia", { features: [] });
  await cdp.eval(`document.querySelector('.example-divider').click()`);
  await cdp.key("Escape", "Escape", 27);
  await cdp.waitFor(`document.getElementById("example-menu").classList.contains("hidden")`, "example menu closed by Escape");
  assert.equal(await cdp.eval(`document.activeElement?.id`), "example-select");
  console.log("12. example menu: groups, keys, selection, touch, forced colors: ok");

  // 13. A project saved with mode "debug" opens outside a debug session.
  await cdp.eval(`(() => {
    const raw = JSON.parse(localStorage.getItem("badc_playground_projects_v4"));
    for (const p of raw.projects) p.mode = "debug";
    localStorage.setItem("badc_playground_projects_v4", JSON.stringify(raw));
  })()`);
  await cdp.send("Page.reload");
  await cdp.waitFor(
    `document.getElementById("status-pill") && document.getElementById("status-pill").textContent !== "loading" && !document.getElementById("run-btn").disabled`,
    "playground booted after reload",
    15000
  );
  const afterDebugReload = await cdp.eval(`({
    mode: document.querySelector(".tab.active")?.dataset.mode,
    readOnly: document.getElementById("code-editor").readOnly,
    roHidden: document.getElementById("editor-readonly-bar").classList.contains("hidden"),
  })`);
  assert.notEqual(afterDebugReload.mode, "debug", "the reloaded page is not in a debug session");
  assert.equal(afterDebugReload.readOnly, false, "the editor is writable after the reload");
  assert.equal(afterDebugReload.roHidden, true, "the read-only bar is hidden after the reload");
  console.log("13. a project saved in debug mode reopens outside a debug session: ok");

  // Fortran frontend UI: radio switch, syntax highlighting, run output, Asm
  // line tracking, and no horizontal overflow of the language switcher.
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await cdp.waitFor(`!document.getElementById("code-editor").readOnly`, "the editor unlocked after stop");
  await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
  await cdp.eval(`document.getElementById("example-select").click()`);
  await cdp.waitFor(`!document.getElementById("example-menu").classList.contains("hidden")`, "example menu open");
  await cdp.eval(`document.querySelector('.example-item-row[data-example-id="hello-fib"]').click()`);
  await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "hello-fib C run");
  await cdp.eval(`(() => {
    const r = document.querySelector('input[name="lang"][value="fortran"]');
    r.click();
  })()`);
  await cdp.waitFor(`document.getElementById("editor-filename").textContent === "main.f90"`, "Fortran starter loaded");
  await cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes("fib(10) = 55")`, "Fortran stdout");
  const f90Ui = await cdp.eval(`(() => {
    const hl = document.getElementById("code-highlight");
    const pane = document.getElementById("pane-left").getBoundingClientRect();
    const sw = document.querySelector(".lang-switch").getBoundingClientRect();
    const fn = document.getElementById("editor-filename").getBoundingClientRect();
    const sm = document.getElementById("size-meter").getBoundingClientRect();
    return {
      kw: hl.querySelectorAll(".tok-kw").length,
      ty: hl.querySelectorAll(".tok-type").length,
      cmt: hl.querySelectorAll(".tok-cmt").length,
      str: hl.querySelectorAll(".tok-str").length,
      fits:
        sw.right <= pane.right + 1 &&
        sw.left >= pane.left - 1 &&
        sm.right <= pane.right + 1 &&
        fn.width >= 40,
    };
  })()`);
  assert.ok(f90Ui.kw > 5 && f90Ui.ty > 2 && f90Ui.cmt > 0 && f90Ui.str > 0, `Fortran highlight: ${JSON.stringify(f90Ui)}`);
  assert.equal(f90Ui.fits, true, "lang-switch, filename, and size-meter fit inside left pane at 100%");
  await cdp.eval(`(() => {
    const sel = document.getElementById("set-ui-scale");
    sel.value = "1.5";
    sel.dispatchEvent(new Event("change"));
  })()`);
  const fits150 = await cdp.eval(`(() => {
    const pane = document.getElementById("pane-left").getBoundingClientRect();
    const sw = document.querySelector(".lang-switch").getBoundingClientRect();
    const fn = document.getElementById("editor-filename").getBoundingClientRect();
    const sm = document.getElementById("size-meter").getBoundingClientRect();
    return {
      ok:
        sw.right <= pane.right + 1 &&
        sw.left >= pane.left - 1 &&
        sm.right <= pane.right + 1 &&
        fn.width >= 40,
      paneRight: pane.right,
      swRight: sw.right,
      smRight: sm.right,
      fnWidth: fn.width,
    };
  })()`);
  assert.equal(fits150.ok, true, `header overflow at 150%: ${JSON.stringify(fits150)}`);
  await cdp.eval(`(() => {
    const sel = document.getElementById("set-ui-scale");
    sel.value = "1";
    sel.dispatchEvent(new Event("change"));
  })()`);
  await cdp.eval(`document.querySelector('.tab[data-mode="asm"]').click()`);
  await cdp.waitFor(`document.querySelector("#asm-pre .asm-line.asm-mapped")`, "Fortran mapped assembly");
  await cdp.shot("fortran-asm");
  console.log("14. Fortran UI: radio switch, syntax highlighting, run output, 150% wrap, Asm line tracking: ok");
}

const profile = await mkdtemp(join(tmpdir(), "badc-check-ui-"));
const server = await serveSite();
let browser = null;
try {
  browser = await launchBrowser(profile);
  const cdp = new Cdp(await pageTarget(browser.port));
  await cdp.open();
  await run(cdp, `http://127.0.0.1:${server.address().port}`);
  console.log("all playground UI checks passed");
} finally {
  if (browser) {
    browser.proc.kill();
    await new Promise((resolve) => (browser.proc.exitCode !== null ? resolve() : browser.proc.once("exit", resolve)));
  }
  server.close();
  await rm(profile, { recursive: true, force: true });
}
process.exit(0);
