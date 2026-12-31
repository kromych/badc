// The debugger's page in a headless Chromium-based browser, driven over the
// DevTools protocol: keyboard operation and focus, the live region, the
// breakpoints a session starts with, the stop fallback, the editor lock, the
// coarse-pointer target sizes, forced colors, the 150% interface scale, the
// example menu, a project saved in debug mode, the assistant's panel, the
// page's installability, the WebGL2 renderer's glyph atlas, the graphics
// frame clock and waits under both engines, the color-scheme menu, clearing
// the saved data, the links that name a bundled example, saved projects the
// page cannot open, edits to a large example, and what an example's
// downloaded data leaves to the next one.
//   node playground/check_ui.mjs [--shots DIR] [--example-projects]
// Needs Node 22 or later (WebSocket), site/badc_playground.wasm (build.py),
// and a browser: $CHROME, or one found in the usual places.
import assert from "node:assert/strict";
import "./check_projects.mjs";
import { spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { gzipSync } from "node:zlib";
import { EXAMPLE_SOURCES } from "./site/examples.js";
import { MAX_PROJECT_BYTES, MAX_SAVED_BYTES } from "./site/limits.js";
import { EXAMPLES, exampleLanguages, loadExampleVariant } from "./site/starters.js";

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
  ".webmanifest": "application/manifest+json",
  ".svg": "image/svg+xml",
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
const GFX_TICKS = `#include <playground.h>

int main(void) {
    pg_init(64, 48, "ticks");
    while (pg_frame())
        pg_clear(PG_RGB(0, 0, 0));
    return 0;
}
`;

// A graphics program that ends at a key, and one that draws and ends.
const GFX_KEY = `#include <playground.h>
int main(void) {
    pg_init(64, 48, "key");
    while (pg_frame())
        if (pg_key_down(PG_KEY_SPACE))
            return 7;
    return 1;
}
`;
const GFX_ONCE = `#include <playground.h>
int main(void) { /* GFX_ONCE */
    pg_init(64, 48, "once");
    pg_clear(PG_RGB(0, 90, 0));
    return 3;
}
`;

// Prints the keys pressed, until F10.
const GFX_KEYS = `#include <playground.h>
#include <stdio.h>
int main(void) {
    PgEvent e;
    pg_init(64, 48, "keys");
    while (pg_frame())
        while (pg_poll_event(&e))
            if (e.type == PG_EVT_KEY_DOWN) {
                printf("%d ", e.code);
                if (e.code == PG_KEY_F10) return 0;
            }
    return 1;
}
`;

// Draws frames for 2.5 s, and then takes no end over one.
const GFX_STUCK = `#include <playground.h>
#include <stdio.h>
int main(void) {
    pg_init(64, 48, "stuck");
    while (pg_frame())
        if (pg_time() > 2.5) {
            puts("2.5 s of frames");
            fflush(stdout);
            for (volatile int i = 0;; i++) {
            }
        }
    return 0;
}
`;

// Counts the workers the page makes, and drops its `stop` commands while
// `__dropStop` is set, to stand for a worker that does not answer. Records
// for each graphics tick whether a frame callback posted it, and whether a
// frame callback ran between the previous tick and the run's suspension.
// `__worker` is what a timed-out wait reports: the state of the page's worker
// as its messages show it, the request it has not answered, and its messages.
const PAGE_HOOK = `
window.__workers = 0;
window.__dropStop = false;
window.__delayTick = false;
window.__ticks = [];
window.__worker = { state: "none", since: 0, request: null, log: [] };
const enterState = (state) => {
  if (window.__worker.state === state) return;
  window.__worker.state = state;
  window.__worker.since = performance.now();
};
const logMessage = (from, msg) => {
  const { log } = window.__worker;
  const { type, op, event, mode } = msg;
  const id = msg.id ?? msg.sessionId;
  const what = [type, op, event, mode].filter((v) => typeof v === "string").join(" ");
  const last = log.at(-1);
  if (last && last.from === from && last.what === what && last.id === id) {
    last.count++;
    last.at = performance.now();
    return;
  }
  log.push({ from, what, id, count: 1, at: performance.now() });
  if (log.length > 12) log.shift();
};
// Compiling lasts until the first output, suspension or debugger event.
const sawPosted = (msg) => {
  if (msg.type === "gfx_tick") enterState("running");
  if (msg.type !== "run" && msg.type !== "debug_start") return;
  window.__worker.request = msg.id ?? msg.sessionId;
  enterState("compiling");
};
const sawReceived = (msg) => {
  if (msg.type === "result" || msg.type === "error") window.__worker.request = null;
  if (msg.type === "ready" || msg.type === "result" || msg.type === "error") enterState("idle");
  else if (msg.type === "run_suspended") enterState("suspended");
  else if (msg.type.startsWith("debug_")) enterState("debugging");
  else enterState("running");
};
let inFrame = false, framed = false, framedAtSuspend = false;
const pageRaf = window.requestAnimationFrame.bind(window);
window.requestAnimationFrame = (cb) => pageRaf((t) => {
  inFrame = framed = true;
  try { cb(t); } finally { inFrame = false; }
});
const PageWorker = window.Worker;
window.Worker = class extends PageWorker {
  constructor(...args) {
    super(...args);
    window.__workers++;
    window.__worker.request = null;
    enterState("loading");
    logMessage("page", { type: "new Worker" });
    this.addEventListener("message", (e) => {
      logMessage("worker", e.data);
      sawReceived(e.data);
      if (e.data && e.data.type === "run_suspended") framedAtSuspend = framed;
    });
  }
  postMessage(msg, transfer) {
    if (window.__dropStop && msg && msg.op === "stop") return;
    if (msg && msg.type === "gfx_tick") {
      window.__ticks.push({ inFrame, framedAtSuspend });
      framed = framedAtSuspend = false;
    }
    logMessage("page", msg);
    sawPosted(msg);
    // For a slow run, hold the tick until the next page frame. The worker
    // can then answer only after that frame, even on a slow display.
    if (window.__delayTick && msg.type === "gfx_tick") {
      pageRaf(() => super.postMessage(msg, transfer));
      return;
    }
    return super.postMessage(msg, transfer);
  }
};
`;

// The page's state for the report of a timed-out wait.
const PAGE_STATE = `(() => {
  const now = performance.now();
  const ago = (t) => Math.round(now - t) + " ms ago";
  const text = (id) => (document.getElementById(id)?.textContent || "").trim().slice(0, 300);
  const w = window.__worker;
  return {
    worker: w && w.state + ", entered " + ago(w.since) + ", worker " + window.__workers,
    request: w && w.request,
    status: text("status-pill"),
    error: text("run-error"),
    messages: w ? w.log.map((m) => m.from + ": " + m.what + (m.id === undefined ? "" : " #" + m.id) +
      (m.count > 1 ? " x" + m.count : "") + ", " + ago(m.at)) : [],
  };
})()`;

class Cdp {
  constructor(url) {
    this.passed = "none";
    this.sectionStart = Date.now();
    this.consoleErrors = [];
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
      this.noteConsole(msg);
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

  // Keeps the last errors the page logged and exceptions it did not catch.
  noteConsole({ method, params }) {
    let text = null;
    if (method === "Runtime.exceptionThrown") {
      const d = params.exceptionDetails;
      text = d.exception?.description || d.text;
    } else if (method === "Runtime.consoleAPICalled" && params.type === "error") {
      text = params.args.map((a) => a.description ?? String(a.value)).join(" ");
    }
    if (text === null) return;
    this.consoleErrors.push(text);
    if (this.consoleErrors.length > 10) this.consoleErrors.shift();
  }

  // Reports a section that passed; a timed-out wait names the last one.
  ok(line) {
    console.log(line);
    this.passed = line.split(":")[0];
    this.sectionStart = Date.now();
  }

  async timedOut(what, waited) {
    const page = await this.eval(PAGE_STATE).catch((err) => ({ unread: err.message }));
    return new Error(`timed out waiting for ${what}\n${JSON.stringify({
      lastPassed: this.passed,
      sectionMs: Date.now() - this.sectionStart,
      waitedMs: waited,
      ...page,
      consoleErrors: this.consoleErrors,
    }, null, 2)}`);
  }

  async waitFor(expression, what, ms = 20000) {
    const start = Date.now();
    for (;;) {
      try {
        const value = await this.eval(expression);
        if (value) return value;
      } catch (error) {
        // A reload can discard a pending poll. Check the new document on
        // the next poll, without repeating the action that caused the reload.
        if (error.message !== "Runtime.evaluate: Inspected target navigated or closed") throw error;
      }
      const waited = Date.now() - start;
      if (waited > ms) throw await this.timedOut(what, waited);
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

  // A left click at the center of the element `selector` names, scrolled into
  // view, or at (x, y).
  async click(selector, at = null) {
    const { x, y } =
      at ??
      (await this.eval(`(() => {
        const el = document.querySelector(${JSON.stringify(selector)});
        el.scrollIntoView({ block: "nearest" });
        const r = el.getBoundingClientRect();
        return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
      })()`));
    const base = { x, y, button: "left", clickCount: 1 };
    await this.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
    await this.send("Input.dispatchMouseEvent", { type: "mousePressed", ...base });
    await this.send("Input.dispatchMouseEvent", { type: "mouseReleased", ...base });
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

// Files served in place of the site's, by their path.
const overlay = new Map();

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
      const body = overlay.get(path) ?? await readFile(file);
      if (typeof body === "function") return void body(res);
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
      // A headless page's renderer gets background priority otherwise, and
      // hardly any processor time on a busy host.
      "--disable-renderer-backgrounding",
      // The glyph test needs WebGL2 on runners without a GPU. Give this
      // headless browser an explicit ANGLE driver instead of relying on
      // Chrome's automatic software fallback.
      ...(process.env.CI ? ["--use-gl=angle", "--use-angle=swiftshader"] : []),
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

function setRunLimit(cdp, seconds) {
  return cdp.eval(`(() => {
    const limit = document.getElementById("set-run-timeout");
    const before = Number(limit.value);
    limit.value = "${seconds}";
    limit.dispatchEvent(new Event("change"));
    return before;
  })()`);
}

async function run(cdp, origin) {
  await cdp.send("Page.enable");
  await cdp.send("Runtime.enable");
  await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: PAGE_HOOK });
  if (process.argv.includes("--example-projects")) return exampleProjects(cdp, origin);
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
  cdp.ok("1. F9 and the Breakpoint button by keyboard, pressed state, announcement: ok");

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
  cdp.ok("2. breakpoints edited while compiling apply; the stop is announced: ok");

  // The editor is locked while a session is active.
  await cdp.eval(`document.getElementById("code-editor").focus()`);
  await cdp.send("Input.insertText", { text: "zz" });
  assert.equal(await cdp.eval(`document.getElementById("code-editor").value`), PROGRAM);
  cdp.ok("3. editor lock during a session: ok");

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
  cdp.ok("4. Enter expands a variable; focus stays on its toggle: ok");

  // Enter on a caller frame selects it and keeps focus on it.
  await cdp.eval(`document.querySelector('.dbg-stack-row[data-frame-idx="1"]').focus()`);
  await cdp.enter();
  await cdp.waitFor(`document.querySelector('.dbg-stack-row[data-frame-idx="1"]').getAttribute("aria-current") === "true"`, "frame 1 selected");
  await cdp.waitFor(`[...document.querySelectorAll("#dbg-vars-body .dbg-var-name")].some((e) => e.textContent === "r")`, "main's locals");
  assert.equal(await focusKey(cdp), "frame:1");
  cdp.ok("5. Enter selects a frame; focus stays on it: ok");

  // Removing a breakpoint from the list moves focus to the next one's remove
  // button.
  await cdp.eval(`document.querySelector('.dbg-bp-rm[data-focus-key="bp-rm:main.c:4"]').focus()`);
  await cdp.enter();
  assert.equal(await focusKey(cdp), "bp-rm:main.c:9");
  assert.equal(await announced(cdp), "Breakpoint removed from main.c:4");
  cdp.ok("6. removing a breakpoint keeps focus in the list: ok");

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
  cdp.ok("7. forced colors: breakpoint states, changed variable, current line: ok");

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
  cdp.ok("8. coarse pointer: 44 px targets, a tap on a line number toggles its breakpoint: ok");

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
  cdp.ok("9. 150% scale: gutter and band aligned with the editor's lines: ok");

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
  cdp.ok("10. toolbar: Step Over, Continue and Pause keep the keyboard focus; Clear leaves it on the list: ok");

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
  cdp.ok(`11. stop fallback: answered stop keeps the worker; unanswered one replaces it after ${waited} ms: ok`);

  // The example menu is tested outside a debug session.
  await cdp.eval(`document.getElementById("dbg-stop-btn").click()`);
  await cdp.waitFor(`!document.getElementById("code-editor").readOnly`, "the editor unlocked after stop");

  // 12. The example menu: the groups (Cross-platform, Playground Graphics, the
  // OS groups and UEFI) and Windows -> Drivers, keys, selection, the
  // expansion of the selected example's groups on reopening, and touch sizes.
  await cdp.eval(`document.getElementById("example-select").focus()`);
  await cdp.enter();
  await cdp.waitFor(`!document.getElementById("example-menu").classList.contains("hidden")`, "example menu open");
  const treeInfo = await cdp.eval(`(() => {
    const menu = document.getElementById("example-menu");
    const rootItems = [...menu.querySelectorAll(":scope > .example-leaf > .example-item-row")].map((e) => e.dataset.exampleId);
    const rootGroups = [...menu.querySelectorAll(":scope > .example-group > .example-group-row")].map((e) => ({
      path: e.dataset.groupPath,
      expanded: e.getAttribute("aria-expanded"),
    }));
    return { rootItems, rootGroups };
  })()`);
  assert.deepEqual(treeInfo.rootItems, [], "every example is in a group");
  assert.deepEqual(
    treeInfo.rootGroups.map((g) => g.path),
    ["Cross-platform", "Playground Graphics", "Linux", "macOS", "Windows", "UEFI"]
  );
  assert.ok(treeInfo.rootGroups.every((g) => g.expanded === "false"), "groups start collapsed");
  const groupItems = await cdp.eval(`(() => {
    const ids = (path) => [...document.querySelectorAll('.example-group[data-group-path="' + path + '"] .example-item-row')]
      .map((e) => e.dataset.exampleId);
    return { cross: ids("Cross-platform"), gfx: ids("Playground Graphics"), uefi: ids("UEFI") };
  })()`);
  for (const id of ["hello-fib", "zig-comptime-errors", "nqueens", "shared-lib"]) {
    assert.ok(groupItems.cross.includes(id), `${id} in Cross-platform`);
  }
  assert.deepEqual(groupItems.gfx, ["gfx-wave-pde", "gfx-lorenz-3d", "gfx-2d-boids", "gfx-3d-shader"]);
  assert.deepEqual(groupItems.uefi, ["uefi-app"]);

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
    winDirect: [...document.querySelectorAll('.example-group[data-group-path="Windows"] > .example-group-children > .example-leaf > .example-item-row')].map((e) => e.dataset.exampleId),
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
  await cdp.eval(`document.activeElement.blur()`);
  await cdp.key("Escape", "Escape", 27);
  await cdp.waitFor(`document.getElementById("example-menu").classList.contains("hidden")`, "example menu closed by Escape");
  assert.equal(await cdp.eval(`document.activeElement?.id`), "example-select");
  cdp.ok("12. example menu: groups, keys, selection, touch, forced colors: ok");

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
  cdp.ok("13. a project saved in debug mode reopens outside a debug session: ok");

  // 14. The assistant against a mock OpenAI-compatible server: setup, the
  // model list, a streamed turn of tool calls (a file with an error, its
  // diagnostic, the fix, a run that exits 0), Markdown without markup
  // injection, touch sizes, Undo AI Edits, and Escape.
  const aiObserved = { sawDiagnostic: false, sawRunSuccess: false, requests: 0, received: 0 };
  const mockAi = createServer((req, res) => {
    aiObserved.received++;
    res.setHeader("access-control-allow-origin", "*");
    res.setHeader("access-control-allow-methods", "GET, POST, OPTIONS");
    res.setHeader("access-control-allow-headers", "content-type, authorization");
    if (req.method === "OPTIONS") {
      res.writeHead(204);
      res.end();
      return;
    }
    if (req.method === "GET" && req.url === "/v1/models") {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ data: [{ id: "mock-coder-7b" }, { id: "mock-coder-32b" }] }));
      return;
    }
    if (req.method === "POST" && req.url === "/v1/chat/completions") {
      let bodyStr = "";
      req.on("data", (chunk) => { bodyStr += chunk; });
      req.on("end", () => {
        aiObserved.requests++;
        const body = JSON.parse(bodyStr || "{}");
        const msgs = body.messages || [];
        const toolMsgs = msgs.filter((m) => m.role === "tool");
        res.writeHead(200, { "content-type": "text/event-stream; charset=utf-8" });
        const sendChunk = (delta) => {
          res.write(`data: ${JSON.stringify({ choices: [{ delta }] })}\n\n`);
        };
        const lastUserIdx = msgs.map((m) => m.role).lastIndexOf("user");
        const lastUser = lastUserIdx >= 0 ? String(msgs[lastUserIdx]?.content || "") : "";
        if (/debug/i.test(lastUser)) {
          const turnTools = msgs.slice(lastUserIdx + 1).filter((m) => m.role === "tool");
          if (turnTools.length === 0) {
            sendChunk({
              tool_calls: [
                {
                  index: 0,
                  id: "tc_se",
                  type: "function",
                  function: { name: "search_examples", arguments: JSON.stringify({ query: "fibonacci" }) },
                },
                {
                  index: 1,
                  id: "tc_le",
                  type: "function",
                  function: { name: "load_example", arguments: JSON.stringify({ query: "fibonacci", language: "modula2" }) },
                },
                {
                  index: 2,
                  id: "tc_ds",
                  type: "function",
                  function: {
                    name: "debug_start",
                    arguments: JSON.stringify({
                      breakpoints: [{ file: "Fibonacci.mod", line_text: "t := a + b;" }],
                      condition: "i == 9",
                    }),
                  },
                },
              ],
            });
          } else if (turnTools.length === 3) {
            const searchRes = JSON.parse(turnTools[0].content || "{}");
            const loadRes = JSON.parse(turnTools[1].content || "{}");
            const startRes = JSON.parse(turnTools[2].content || "{}");
            if (searchRes.ok && searchRes.examples?.[0]?.id === "hello-fib" && loadRes.ok && loadRes.id === "hello-fib" && loadRes.language === "modula2") {
              aiObserved.sawExampleSearchAndLoad = true;
            }
            if (
              startRes.ok &&
              startRes.status === "paused" &&
              startRes.condition_matched === true &&
              startRes.hits === 45 &&
              startRes.location?.line === 16 &&
              /Fib/i.test(startRes.frames?.[0]?.function || "") &&
              startRes.variables?.locals?.some((v) => v.name === "i" && v.value === "9") &&
              startRes.variables?.params?.some((p) => p.name === "n" && p.value === "9") &&
              startRes.variables?.globals?.some((g) => /k$/i.test(g.name))
            ) {
              aiObserved.sawDebugPausedInFib = true;
            }
            sendChunk({
              tool_calls: [
                { index: 0, id: "tc_so", type: "function", function: { name: "debug_step", arguments: JSON.stringify({ op: "step_over" }) } },
                { index: 1, id: "tc_fv", type: "function", function: { name: "debug_step", arguments: JSON.stringify({ op: "frame_vars", frame_index: 1 }) } },
                { index: 2, id: "tc_gs", type: "function", function: { name: "debug_get_state", arguments: "{}" } },
                { index: 3, id: "tc_st", type: "function", function: { name: "debug_step", arguments: JSON.stringify({ op: "stop" }) } },
              ],
            });
          } else {
            const fvRes = JSON.parse(turnTools[4]?.content || "{}");
            aiObserved.lastFrameVars = fvRes;
            if (fvRes.ok && fvRes.selected_frame === 1) aiObserved.sawCallerFrame = true;
            sendChunk({ content: "Paused in `fib(n=4)`, stepped over `g_calls++`, inspected caller frame `#1`, and stopped cleanly." });
          }
          res.write("data: [DONE]\n\n");
          res.end();
          return;
        }
        if (toolMsgs.length === 0) {
          sendChunk({
            tool_calls: [
              {
                index: 0,
                id: "tc_cfg",
                type: "function",
                function: { name: "set_config", arguments: JSON.stringify({ target: "linux-x64", binary_kind: "exe", mode: "run" }) },
              },
              {
                index: 1,
                id: "tc_w1",
                type: "function",
                function: {
                  name: "write_file",
                  arguments: JSON.stringify({
                    name: "main.c",
                    content: '#include <stdio.h>\nint main(void) {\n    int x = unknown_var;\n    printf("sum=%d\\n", x);\n    return 0;\n}\n',
                  }),
                },
              },
              {
                index: 2,
                id: "tc_d1",
                type: "function",
                function: { name: "delete_file", arguments: JSON.stringify({ name: "driver.c" }) },
              },
              {
                index: 3,
                id: "tc_r1",
                type: "function",
                function: { name: "compile_or_run", arguments: JSON.stringify({ mode: "run" }) },
              },
            ],
          });
        } else if (toolMsgs.length === 4) {
          const runRes = JSON.parse(toolMsgs[3].content || "{}");
          const diagText = JSON.stringify(runRes);
          if (runRes.ok === false && /unknown_var/i.test(diagText)) {
            aiObserved.sawDiagnostic = true;
          }
          sendChunk({
            tool_calls: [
              {
                index: 0,
                id: "tc_w2",
                type: "function",
                function: {
                  name: "edit_file",
                  arguments: JSON.stringify({
                    name: "main.c",
                    old_text: "int x = unknown_var;",
                    new_text: "int x = 42;",
                  }),
                },
              },
              {
                index: 1,
                id: "tc_r2",
                type: "function",
                function: { name: "compile_or_run", arguments: JSON.stringify({ mode: "run" }) },
              },
            ],
          });
        } else {
          const runRes = JSON.parse(toolMsgs[toolMsgs.length - 1].content || "{}");
          if (runRes.ok === true && runRes.exit_code === 0 && /sum=42/.test(runRes.stdout || "")) {
            aiObserved.sawRunSuccess = true;
          }
          sendChunk({ content: "Fixed **main.c** and verified with `badc` (`sum=42`).\n```c\nint x = 42;\n```\n<img src=x onerror=alert(1)>" });
          res.write(
            `data: ${JSON.stringify({
              choices: [],
              usage: { prompt_tokens: 412, prompt_tokens_details: { cached_tokens: 256 }, completion_tokens: 28, total_tokens: 440 },
              timings: { prompt_n: 412, prompt_ms: 120, prompt_per_second: 3433, predicted_n: 28, predicted_ms: 560, predicted_per_second: 50.0 },
            })}\n\n`
          );
        }
        res.write("data: [DONE]\n\n");
        res.end();
      });
      return;
    }
    res.writeHead(404);
    res.end();
  });
  await new Promise((resolve) => mockAi.listen(0, "127.0.0.1", resolve));
  const mockAiUrl = `http://127.0.0.1:${mockAi.address().port}/v1`;

  try {
    await cdp.eval(`document.getElementById("ai-toggle-btn").click()`);
    await cdp.waitFor(`!document.getElementById("ai-panel").classList.contains("hidden")`, "AI panel opened");
    assert.equal(await cdp.eval(`document.getElementById("ai-setup").classList.contains("hidden")`), false, "setup opens on first visit");

    // OpenRouter shows the sign-in button and needs setup until a key is given.
    await cdp.eval(`(() => {
      const s = document.getElementById("ai-provider-select");
      s.value = "openrouter";
      s.dispatchEvent(new Event("change"));
    })()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-pkce-btn").classList.contains("hidden")`), false, "OpenRouter PKCE shown");
    assert.equal(await cdp.eval(`document.getElementById("ai-mode-badge").textContent`), "Setup needed");

    // The Ollama provider, pointed at the mock server.
    await cdp.eval(`(() => {
      const s = document.getElementById("ai-provider-select");
      s.value = "ollama";
      s.dispatchEvent(new Event("change"));
      const ep = document.getElementById("ai-endpoint-input");
      ep.value = ${JSON.stringify(mockAiUrl)};
      ep.dispatchEvent(new Event("input"));
      const m = document.getElementById("ai-model-input");
      m.value = "";
      m.dispatchEvent(new Event("input"));
    })()`);
    // Opening the panel or choosing a provider sends nothing: only Test does.
    await cdp.eval(`document.getElementById("ai-toggle-btn").click()`);
    await cdp.eval(`document.getElementById("ai-toggle-btn").click()`);
    await cdp.waitFor(`!document.getElementById("ai-panel").classList.contains("hidden")`, "AI panel reopened");
    await new Promise((r) => setTimeout(r, 500));
    assert.equal(aiObserved.received, 0, "no request before Test connection");
    await cdp.eval(`document.getElementById("ai-test-btn").click()`);
    await cdp.waitFor(
      `document.getElementById("ai-test-status").classList.contains("is-ok")`,
      "AI test connection succeeded"
    );
    assert.equal(await cdp.eval(`document.getElementById("ai-model-input").value`), "mock-coder-32b");
    assert.equal(await cdp.eval(`document.getElementById("ai-mode-badge").textContent`), "Local");
    assert.equal(await cdp.eval(`document.getElementById("ai-model-list").options.length`), 2);

    // The state before the turn (the IOCTL driver on windows-x64).
    const preAi = await cdp.eval(`({
      code: document.getElementById("code-editor").value,
      target: document.getElementById("target-select").value,
      kind: document.getElementById("binary-select").value,
    })`);

    // A prompt, and the turn's failed compile, fix and passing run.
    await cdp.eval(`(() => {
      const inp = document.getElementById("ai-input");
      inp.value = "Write a sum demo and fix any errors";
      inp.dispatchEvent(new Event("input"));
      document.getElementById("ai-send-btn").click();
    })()`);
    await cdp.waitFor(`Boolean(document.querySelector(".ai-undo-btn"))`, "AI turn finished with Undo button", 15000);
    await cdp.shot("ai-assistant");

    assert.equal(aiObserved.requests, 3, "expected 3 model turns (bug -> diag -> fix -> pass)");
    assert.ok(aiObserved.sawDiagnostic, "model received real badc WASM diagnostic for unknown_var");
    assert.ok(aiObserved.sawRunSuccess, "model received real badc run exit 0 + sum=42");
    assert.ok((await cdp.eval(`document.getElementById("code-editor").value`)).includes("int x = 42;"));
    assert.ok((await cdp.eval(`document.getElementById("stdout-pre").textContent`)).includes("sum=42"));
    assert.equal(await cdp.eval(`document.getElementById("status-pill").textContent`), "exit 0");
    assert.equal(await cdp.eval(`document.querySelectorAll(".ai-tool-chip").length`), 6);
    assert.equal(await cdp.eval(`document.querySelectorAll(".ai-tool-err").length`), 1, "one failed compile tool chip");
    assert.equal(await cdp.eval(`document.getElementById("ai-setup").classList.contains("hidden")`), true, "setup auto-collapses on send");
    assert.equal(await cdp.eval(`document.querySelectorAll(".ai-code-block").length`), 1, "markdown code block rendered");
    assert.equal(await cdp.eval(`document.querySelectorAll("#ai-messages img").length`), 0, "raw HTML escaped (XSS-safe)");
    const aiMetricsText = await cdp.eval(`document.querySelector(".ai-msg-metrics")?.textContent || ""`);
    assert.ok(aiMetricsText.includes("tok/s") && aiMetricsText.includes("out") && aiMetricsText.includes("cached"), `AI metrics rendered: ${aiMetricsText}`);
    assert.equal(await cdp.eval(`document.querySelectorAll("#ai-quick-model-menu .ai-model-option").length`), 2, "1-click model switcher populated");
    // The model menu opens beneath its button, inside #ai-panel.
    await cdp.eval(`document.getElementById("ai-quick-model").click()`);
    const modelPop = await cdp.eval(`(() => {
      const btn = document.getElementById("ai-quick-model").getBoundingClientRect();
      const menu = document.getElementById("ai-quick-model-menu").getBoundingClientRect();
      const panel = document.getElementById("ai-panel").getBoundingClientRect();
      return {
        btnLeft: Math.round(btn.left), btnBottom: Math.round(btn.bottom),
        menuLeft: Math.round(menu.left), menuTop: Math.round(menu.top), menuRight: Math.round(menu.right),
        panelLeft: Math.round(panel.left), panelRight: Math.round(panel.right),
      };
    })()`);
    assert.ok(Math.abs(modelPop.menuLeft - modelPop.btnLeft) <= 2, `model menu left anchored to trigger: ${JSON.stringify(modelPop)}`);
    assert.ok(modelPop.menuTop >= modelPop.btnBottom && modelPop.menuTop <= modelPop.btnBottom + 10, `model menu directly below trigger: ${JSON.stringify(modelPop)}`);
    assert.ok(modelPop.menuRight <= modelPop.panelRight + 1, `model menu stays inside AI panel: ${JSON.stringify(modelPop)}`);
    await cdp.eval(`document.querySelectorAll("#ai-quick-model-menu .ai-model-option")[1].click()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-model-input").value`), "mock-coder-7b", "custom model popover switched model");
    assert.equal(await cdp.eval(`document.getElementById("ai-quick-model-menu").classList.contains("hidden")`), true, "model menu closed on select");
    assert.equal(await cdp.eval(`document.getElementById("ai-hud-stats").classList.contains("hidden")`), false, "Live telemetry HUD visible");
    assert.equal(await cdp.eval(`document.getElementById("ai-hud-verify").textContent`), "PASS \u00b7 exit 0", "HUD shows objective badc pass verdict");
    assert.equal(await cdp.eval(`document.getElementById("ai-bench-toggle-btn").textContent`), "Bench (1)", "Bench counter incremented");
    assert.equal(await cdp.eval(`document.getElementById("ai-replay-btn").classList.contains("hidden")`), false, "Replay button visible after turn");
    await cdp.eval(`document.getElementById("ai-bench-toggle-btn").click()`);
    assert.equal(await cdp.eval(`document.querySelectorAll("#ai-bench-body tbody tr").length`), 1, "Bench scoreboard row rendered");
    await cdp.eval(`document.getElementById("ai-bench-toggle-btn").click()`);

    // No horizontal overflow with the panel open; coarse pointer targets are 44 px.
    const aiOverflow = await cdp.eval(`document.documentElement.scrollWidth - document.documentElement.clientWidth`);
    assert.ok(aiOverflow <= 1, `AI drawer horizontal overflow: ${aiOverflow}px`);
    await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
    await cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "pointer", value: "coarse" }] });
    const aiTouch = await cdp.eval(`(() => ({
      input: Math.round(document.getElementById("ai-input").getBoundingClientRect().height),
      send: Math.round(document.getElementById("ai-send-btn").getBoundingClientRect().height),
      undo: Math.round(document.querySelector(".ai-undo-btn").getBoundingClientRect().height),
    }))()`);
    assert.ok(aiTouch.input >= 44 && aiTouch.send >= 44 && aiTouch.undo >= 44, `AI touch heights: ${JSON.stringify(aiTouch)}`);
    await cdp.send("Emulation.setEmulatedMedia", { features: [] });
    await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: false });

    // Undo AI Edits restores the files, the target and the binary kind.
    await cdp.eval(`document.querySelector(".ai-undo-btn").click()`);
    const postUndo = await cdp.eval(`({
      code: document.getElementById("code-editor").value,
      target: document.getElementById("target-select").value,
      kind: document.getElementById("binary-select").value,
      tabs: [...document.querySelectorAll(".file-tab-name")].map((e) => e.textContent),
      disabled: document.querySelector(".ai-undo-btn").disabled,
    })`);
    assert.equal(postUndo.code, preAi.code);
    assert.equal(postUndo.target, preAi.target);
    assert.equal(postUndo.kind, preAi.kind);
    assert.deepEqual(postUndo.tabs, ["driver.c", "ioctl_shared.h"]);
    assert.equal(postUndo.disabled, true);

    // 14b. A turn that debugs: a breakpoint by function name ("Fib"), step_over, frame_vars, stop.
    await cdp.eval(`(() => {
      document.getElementById("target-select").value = "linux-x64";
      document.getElementById("target-select").dispatchEvent(new Event("change"));
      const inp = document.getElementById("ai-input");
      inp.value = "Set a breakpoint on Fib and debug it";
      inp.dispatchEvent(new Event("input"));
      document.getElementById("ai-send-btn").click();
    })()`);
    await cdp.waitFor(
      `document.getElementById("ai-messages").textContent.includes("inspected caller frame")`,
      "AI debugger turn finished",
      15000
    );
    assert.equal(aiObserved.sawExampleSearchAndLoad, true, "AI searched and loaded Modula-2 Fibonacci example");
    assert.equal(aiObserved.sawDebugPausedInFib, true, "AI paused in Fib with params & globals");
    assert.equal(aiObserved.sawCallerFrame, true, "AI inspected caller frame_vars");
    assert.equal(await cdp.eval(`document.getElementById("example-trigger-text").textContent`), "Hello & Fibonacci", "example picker reflects AI-loaded example");
    assert.equal(await cdp.eval(`document.querySelector(".tab.active")?.dataset.mode`), "debug", "browser switched to Debug tab");
    assert.ok(
      await cdp.eval(`document.querySelectorAll(".ln.has-bp").length >= 1`),
      "breakpoint visible in editor gutter"
    );

    // 14c. Presets, the model switcher, keys kept per provider in memory, and a reload.
    const savedBeforeReload = await cdp.eval(`localStorage.getItem("badc_playground_projects_v4") || ""`);
    assert.ok(!savedBeforeReload.includes('"mode":"debug"'), "active debug session must not persist mode=debug to localStorage");

    await cdp.eval(`(() => {
      if (document.getElementById("ai-setup").classList.contains("hidden")) {
        document.getElementById("ai-setup-toggle-btn").click();
      }
      document.getElementById("ai-preset-new-btn").click();
      const inp = document.getElementById("ai-preset-name-input");
      inp.value = "Local Mock 7B";
      inp.dispatchEvent(new Event("input"));
      document.getElementById("ai-preset-confirm-btn").click();
    })()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-quick-model-text").textContent`), "Local Mock 7B");
    assert.equal(await cdp.eval(`document.getElementById("ai-preset-save-btn").disabled`), true, "clean preset Save button disabled");

    // A second preset with an API key: the key is not written to localStorage.
    const fakeSecret = "sk-or-secret-never-persist-999";
    await cdp.eval(`(() => {
      const s = document.getElementById("ai-provider-select");
      s.value = "openrouter";
      s.dispatchEvent(new Event("change"));
      const m = document.getElementById("ai-model-input");
      m.value = "anthropic/claude-sonnet-4";
      m.dispatchEvent(new Event("input"));
      const k = document.getElementById("ai-key-input");
      k.value = ${JSON.stringify(fakeSecret)};
      k.dispatchEvent(new Event("input"));
      const t = document.getElementById("ai-tools-check");
      t.checked = false;
      t.dispatchEvent(new Event("change"));
      document.getElementById("ai-preset-new-btn").click();
      const inp = document.getElementById("ai-preset-name-input");
      inp.value = "Cloud OpenRouter";
      inp.dispatchEvent(new Event("input"));
      document.getElementById("ai-preset-confirm-btn").click();
    })()`);
    const presetStorageRaw = await cdp.eval(`(localStorage.getItem("badc_playground_ai_presets_v1") || "") + (localStorage.getItem("badc_playground_ai_v1") || "")`);
    assert.ok(presetStorageRaw.includes("Local Mock 7B") && presetStorageRaw.includes("Cloud OpenRouter"), "presets persisted in localStorage");
    assert.ok(!presetStorageRaw.includes(fakeSecret), "API key must NEVER be stored in localStorage");

    // Back to Local Mock 7B through the switcher: the key is not sent to Ollama.
    await cdp.eval(`document.getElementById("ai-quick-model").click()`);
    assert.equal(await cdp.eval(`document.querySelectorAll("#ai-quick-model-menu .ai-preset-option").length`), 2, "2 saved presets in 1-click menu");
    await cdp.eval(`document.querySelectorAll("#ai-quick-model-menu .ai-preset-option")[1].click()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-provider-select").value`), "ollama");
    assert.equal(await cdp.eval(`document.getElementById("ai-model-input").value`), "mock-coder-7b");
    assert.equal(await cdp.eval(`document.getElementById("ai-tools-check").checked`), true);
    assert.equal(await cdp.eval(`document.getElementById("ai-key-input").value`), "", "cloud API key cleared when switching to local preset");

    // Back to Cloud OpenRouter through Setup: its key is restored from memory.
    await cdp.eval(`(() => {
      const sel = document.getElementById("ai-preset-select");
      const opt = [...sel.options].find((o) => o.textContent.startsWith("Cloud OpenRouter"));
      sel.value = opt.value;
      sel.dispatchEvent(new Event("change"));
    })()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-provider-select").value`), "openrouter");
    assert.equal(await cdp.eval(`document.getElementById("ai-key-input").value`), fakeSecret, "RAM keyRing restored cloud key");
    assert.equal(await cdp.eval(`document.getElementById("ai-tools-check").checked`), false);

    // A changed model marks the preset (modified); Save updates it.
    await cdp.eval(`(() => {
      const m = document.getElementById("ai-model-input");
      m.value = "anthropic/claude-opus-4";
      m.dispatchEvent(new Event("input"));
    })()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-preset-save-btn").disabled`), false, "Save enabled when preset modified");
    assert.ok(await cdp.eval(`document.getElementById("ai-preset-select").selectedOptions[0].textContent.includes("(modified)")`));
    await cdp.eval(`document.getElementById("ai-preset-save-btn").click()`);
    assert.equal(await cdp.eval(`document.getElementById("ai-preset-save-btn").disabled`), true, "Save disabled after updating preset");

    // After a reload the presets stay, without the key.
    await cdp.send("Page.reload");
    await cdp.waitFor(
      `document.getElementById("status-pill") && document.getElementById("status-pill").textContent !== "loading" && !document.getElementById("run-btn").disabled`,
      "playground booted after reload",
      15000
    );
    const afterReload = await cdp.eval(`({
      presetCount: JSON.parse(localStorage.getItem("badc_playground_ai_presets_v1") || "[]").length,
      activeModel: document.getElementById("ai-model-input").value,
      keyValue: document.getElementById("ai-key-input").value,
    })`);
    assert.equal(afterReload.presetCount, 2, "AI presets persisted across reload");
    assert.equal(afterReload.activeModel, "anthropic/claude-opus-4", "updated preset model persisted across reload");
    assert.equal(afterReload.keyValue, "", "API key did not persist across reload when Keep for tab is unchecked");

    // Deleting the active preset updates the storage.
    await cdp.eval(`(() => {
      if (document.getElementById("ai-panel").classList.contains("hidden")) {
        document.getElementById("ai-toggle-btn").click();
      }
      if (document.getElementById("ai-setup").classList.contains("hidden")) {
        document.getElementById("ai-setup-toggle-btn").click();
      }
      document.getElementById("ai-preset-delete-btn").click();
    })()`);
    assert.equal(
      await cdp.eval(`JSON.parse(localStorage.getItem("badc_playground_ai_presets_v1") || "[]").length`),
      1,
      "deleted preset removed from localStorage"
    );

    // Escape closes the setup and the panel and focuses the AI button.
    await cdp.eval(`document.getElementById("ai-input").focus()`);
    await cdp.key("Escape", "Escape", 27);
    if (!await cdp.eval(`document.getElementById("ai-panel").classList.contains("hidden")`)) {
      await cdp.key("Escape", "Escape", 27);
    }
    await cdp.waitFor(`document.getElementById("ai-panel").classList.contains("hidden")`, "AI panel closed by Escape");
    assert.equal(await cdp.eval(`document.activeElement?.id`), "ai-toggle-btn");
    cdp.ok("14. assistant: setup, streamed tool calls, debugging, presets, keys, touch, undo: ok");
  } finally {
    mockAi.close();
  }

  // Fortran and Rust frontend UI: radio switch, syntax highlighting, run output, Asm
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

  await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
  await cdp.eval(`document.querySelector('input[name="lang"][value="rust"]').click()`);
  await cdp.waitFor(`document.getElementById("editor-filename").textContent === "main.rs"`, "Rust starter loaded");
  await cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes("Hello from Rust!")`, "Rust stdout");
  const rustUi = await cdp.eval(`(() => {
    const hl = document.getElementById("code-highlight");
    const count = (kind) => hl.querySelectorAll(".tok-" + kind).length;
    return { kw: count("kw"), type: count("type"), macro: count("macro"), cmt: count("cmt"), str: count("str") };
  })()`);
  assert.ok(Object.values(rustUi).every((n) => n > 0) && rustUi.kw > 5, `Rust highlight: ${JSON.stringify(rustUi)}`);
  assert.ok((await cdp.eval(`document.getElementById("stdout-pre").textContent`)).includes("fib(10) = 55"));
  await cdp.eval(`document.querySelector('.tab[data-mode="asm"]').click()`);
  // The listing starts with functions of the library, the view with the program's.
  await cdp.waitFor(`document.querySelector('#asm-pre .asm-line[data-src-file="main.rs"]')`, "Rust mapped assembly");
  const rustAsm = await cdp.eval(`(() => {
    const pre = document.getElementById("asm-pre");
    const body = pre.closest(".output-body");
    const pane = body.getBoundingClientRect();
    const own = pre.querySelector('.asm-line[data-src-file="main.rs"]').getBoundingClientRect();
    return { first: pre.firstElementChild.textContent, scrolled: body.scrollTop > 0, own: own.top >= pane.top && own.bottom <= pane.bottom };
  })()`);
  assert.ok(rustAsm.scrolled && rustAsm.own, `Rust listing: ${JSON.stringify(rustAsm)}`);
  await cdp.shot("rust-asm");
  cdp.ok("15. Fortran and Rust UI: radio switch, syntax highlighting, run output, 150% wrap, Asm line tracking: ok");

  // The browser offers to install the page as an app.
  const { installabilityErrors } = await cdp.send("Page.getInstallabilityErrors");
  assert.deepEqual(installabilityErrors, [], JSON.stringify(installabilityErrors));
  const manifest = await cdp.send("Page.getAppManifest");
  assert.deepEqual(manifest.errors, [], JSON.stringify(manifest.errors));
  cdp.ok("16. install: the manifest and its icon make the page installable: ok");

  // 17. The WebGL2 renderer draws text from its glyph atlas: each glyph is
  // rasterized once, and a string's glyphs are laid out left to right.
  const glyphs = await cdp.eval(`(async () => {
    const m = await import("./gfx.js");
    const enc = new TextEncoder();
    const cmds = [];
    const push = (op, fill) => {
      const payload = new Uint8Array(64);
      const dv = new DataView(payload.buffer);
      const len = fill(dv, payload);
      cmds.push([op, payload.subarray(0, len)]);
    };
    push(m.OP.INIT, (dv, b) => {
      dv.setInt32(0, 160, true);
      dv.setInt32(4, 48, true);
      b.set(enc.encode("T"), 16);
      dv.setUint32(12, 1, true);
      return 17;
    });
    push(m.OP.CLEAR, (dv) => (dv.setUint32(0, 0x000000ff, true), 4));
    const text = enc.encode("Hello 123");
    push(m.OP.TEXT, (dv, b) => {
      dv.setFloat32(0, 8, true);
      dv.setFloat32(4, 8, true);
      dv.setFloat32(8, 16, true);
      dv.setUint32(12, 0xffffffff, true);
      dv.setUint32(16, text.length, true);
      b.set(text, 20);
      return 20 + text.length;
    });
    let total = 16;
    for (const [, p] of cmds) total += 8 + ((p.length + 3) & ~3);
    const frame = new Uint8Array(total);
    const fv = new DataView(frame.buffer);
    fv.setUint32(0, m.PGFX_MAGIC, true);
    fv.setUint16(4, m.PGFX_VERSION, true);
    fv.setUint32(8, cmds.length, true);
    fv.setUint32(12, total, true);
    let pos = 16;
    for (const [op, p] of cmds) {
      fv.setUint16(pos, op, true);
      fv.setUint32(pos + 4, p.length, true);
      frame.set(p, pos + 8);
      pos += 8 + ((p.length + 3) & ~3);
    }
    const canvas = document.createElement("canvas");
    const r = m.createRenderer(canvas);
    if (r.kind !== "webgl2") {
      r.dispose();
      return { kind: r.kind };
    }
    r.executeFrame(frame);
    r.executeFrame(frame);
    const gl = r.gl;
    const px = new Uint8Array(160 * 48 * 4);
    gl.readPixels(0, 0, 160, 48, gl.RGBA, gl.UNSIGNED_BYTE, px);
    let lit = 0, minX = 160, maxX = -1;
    for (let i = 0; i < 160 * 48; i++) {
      if (px[i * 4] > 128) {
        lit++;
        minX = Math.min(minX, i % 160);
        maxX = Math.max(maxX, i % 160);
      }
    }
    const out = { kind: r.kind, cached: r.glyphAtlas.glyphs.size, lit, minX, maxX };
    r.dispose();
    return out;
  })()`);
  assert.equal(glyphs.kind, "webgl2", `glyph atlas requires WebGL2, got ${glyphs.kind}`);
  assert.equal(glyphs.cached, 8, "one glyph per distinct character of 'Hello 123'");
  assert.ok(glyphs.lit > 40, `text pixels: ${JSON.stringify(glyphs)}`);
  assert.ok(glyphs.minX >= 6 && glyphs.maxX - glyphs.minX > 60, `text extent: ${JSON.stringify(glyphs)}`);
  cdp.ok("17. graphics: the WebGL2 renderer draws text from its glyph atlas: ok");

  // 18. A graphics run continues at the page's first frame after it suspends,
  // or at once when a page frame passed while it computed. Frames run only
  // while the page is visible.
  await cdp.send("Page.bringToFront");
  await cdp.waitFor(`document.visibilityState === "visible"`, "the page visible");
  await cdp.eval(`document.querySelector('input[name="lang"][value="c"]').click()`);
  await cdp.waitFor(`document.getElementById("editor-filename").textContent === "main.c"`, "the C starter");
  await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
  await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "the C starter's run");
  const ticks = async (delayTick) => {
    await loadProgram(cdp, GFX_TICKS);
    await cdp.eval(`(() => {
      window.__ticks = [];
      window.__delayTick = ${delayTick};
      document.getElementById("run-btn").click();
    })()`);
    await cdp.waitFor("window.__ticks.length >= 12", `12 ticks (delayed: ${delayTick})`, 60000);
    const got = await cdp.eval("window.__ticks.slice(2, 12)");
    await cdp.eval("window.__delayTick = false");
    await cdp.eval(`document.getElementById("stop-btn").click()`);
    await cdp.waitFor(`document.getElementById("stop-btn").classList.contains("hidden")`, "the run stopped", 30000);
    await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "the worker ready");
    return got;
  };
  const useEngine = (engine) =>
    cdp.eval(`(() => {
      const select = document.getElementById("set-run-engine");
      select.value = "${engine}";
      select.dispatchEvent(new Event("change"));
    })()`);
  const runNote = () => cdp.eval(`document.getElementById("run-note").textContent`);
  const runNotes = { interp: /^Ran in badc's SSA interpreter for linux-x64/, wasm: /^Ran as wasm32-wasi \(32-bit long and pointers\)/ };
  for (const engine of ["interp", "wasm"]) {
    await useEngine(engine);
    const fast = await ticks(false);
    assert.ok(fast.every((t) => t.inFrame || t.framedAtSuspend), `${engine}: a tick waits for a page frame: ${JSON.stringify(fast)}`);
    const slow = await ticks(true);
    assert.ok(slow.every((t) => t.framedAtSuspend && !t.inFrame), `${engine}: a run spanning a page frame continues at its suspension: ${JSON.stringify(slow)}`);
    assert.match(await runNote(), runNotes[engine]);
  }
  cdp.ok("18. graphics: a run waits for no page frame beyond the one that passed while it computed, under both engines: ok");

  // 18b. A program that waits for a key, one that draws without waiting, and
  // one that never waits and is stopped; then an engine the link names.
  const pill = `document.getElementById("status-pill").textContent`;
  const start = async (source) => {
    await loadProgram(cdp, source);
    await cdp.eval(`document.getElementById("run-btn").click()`);
  };
  for (const engine of ["interp", "wasm"]) {
    await useEngine(engine);
    await start(GFX_KEY);
    await cdp.waitFor(`${pill} === "running"`, "the program waiting for a key");
    await cdp.eval(`(() => {
      const canvas = document.getElementById("gfx-canvas");
      canvas.focus();
      canvas.dispatchEvent(new KeyboardEvent("keydown", { key: " ", code: "Space", bubbles: true }));
    })()`);
    await cdp.waitFor(`${pill} === "exit 7"`, `${engine}: the exit on the key`);
    await start(GFX_ONCE);
    await cdp.waitFor(`${pill} === "exit 3"`, `${engine}: the exit without a wait`);
    assert.equal(await cdp.eval(`document.getElementById("gfx-stage").classList.contains("hidden")`), false);
    assert.match(await runNote(), runNotes[engine]);
    await start(SPIN);
    await cdp.waitFor(`!document.getElementById("stop-btn").classList.contains("hidden")`, "the endless loop");
    await cdp.eval(`document.getElementById("stop-btn").click()`);
    await cdp.waitFor(`${pill} === "stopped"`, `${engine}: the endless loop stopped`);
    await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "the new worker");
  }
  await useEngine("auto");
  await start(GFX_ONCE);
  await cdp.waitFor(`${pill} === "exit 3"`, "the automatic choice");
  assert.match(await runNote(), runNotes.wasm);
  for (const [query, note] of [["?engine=interp", runNotes.interp], ["", runNotes.wasm]]) {
    await cdp.send("Page.navigate", { url: `${origin}/${query}` });
    await cdp.waitFor(`document.getElementById("version-badge")?.classList.contains("badge-ok")`, "the module to load", 60000);
    await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "the page ready");
    await start(GFX_ONCE);
    await cdp.waitFor(`${pill} === "exit 3"`, "the run of the linked page");
    assert.match(await runNote(), note);
  }

  // Tab and F1 to F10 go to the program while the canvas has the focus, and
  // to the browser when a modifier is held; Escape goes to both.
  await cdp.eval(`(() => {
    window.__kept = [];
    window.__keptEnd = new AbortController();
    window.addEventListener("keydown", (e) => {
      if (e.defaultPrevented) window.__kept.push(e.key);
      e.preventDefault();
    }, { signal: window.__keptEnd.signal });
  })()`);
  await start(GFX_KEYS);
  await cdp.waitFor(`${pill} === "running"`, "the program waiting for keys");
  const hint = () => cdp.eval(`getComputedStyle(document.getElementById("gfx-esc-hint")).visibility`);
  assert.equal(await hint(), "hidden");
  await cdp.eval(`document.getElementById("gfx-canvas").focus()`);
  assert.equal(await hint(), "visible");
  await cdp.tab();
  assert.equal(await focusKey(cdp), "gfx-canvas");
  await cdp.key("F5", "F5", 116);
  await cdp.key("F11", "F11", 122);
  await cdp.eval(`document.getElementById("gfx-canvas").dispatchEvent(new KeyboardEvent("keydown", { key: "F4", code: "F4", altKey: true, bubbles: true, cancelable: true }))`);
  assert.equal(await cdp.eval(`document.getElementById("gfx-canvas").getAttribute("aria-describedby")`), "gfx-esc-hint");
  await cdp.key("Escape", "Escape", 27);
  assert.equal(await focusKey(cdp), "BODY");
  assert.equal(await hint(), "hidden");
  assert.deepEqual(await cdp.eval("window.__keptEnd.abort(), window.__kept"), ["Tab", "F5"]);
  // The canvas is the page's last control: Tab goes to the browser's, and
  // then to the page's first.
  await cdp.tab();
  await cdp.tab();
  assert.ok(!["BODY", "gfx-canvas"].includes(await focusKey(cdp)), "Escape and Tab leave the canvas for other controls");
  // Which keys the page takes: the browser's own outside the canvas, and its
  // combinations inside, stay with the browser.
  const taken = (el, code, held = {}) => cdp.eval(`!document.${el}.dispatchEvent(new KeyboardEvent("keydown",
    { key: ${q(code)}, code: ${q(code)}, bubbles: true, cancelable: true, ...${JSON.stringify(held)} }))`);
  const canvas = `getElementById("gfx-canvas")`;
  assert.equal(await taken("activeElement", "F5"), false);
  for (const [code, held] of [["ArrowLeft", { metaKey: true }], ["PageDown", { ctrlKey: true }], ["F5", { ctrlKey: true }], ["Tab", { ctrlKey: true }], ["KeyW", { ctrlKey: true }], ["KeyR", { metaKey: true }]]) {
    assert.equal(await taken(canvas, code, held), false, `${JSON.stringify(held)} ${code}`);
  }
  for (const held of [{}, { ctrlKey: true }, { altKey: true }]) assert.equal(await taken(canvas, "ArrowUp", held), true);
  await cdp.eval(`document.getElementById("gfx-canvas").focus()`);
  await cdp.key("F10", "F10", 121);
  await cdp.waitFor(`${pill} === "exit 0"`, "the end on F10");
  const got = await cdp.eval(`document.getElementById("stdout-pre").textContent.trim()`);
  assert.ok(got.startsWith("258 294 300 293 256 ") && got.endsWith(" 299"), got);

  // The time limit is for one frame: a program outlives it, and is stopped
  // once a frame does not end.
  const previousLimit = await setRunLimit(cdp, 1);
  for (const engine of ["interp", "wasm"]) {
    await useEngine(engine);
    await start(GFX_STUCK);
    await cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes("2.5 s of frames")`, `${engine}: frames past the time limit`);
    await cdp.waitFor(`${pill} === "timed out"`, `${engine}: the endless frame stopped`);
    await cdp.waitFor(`!document.getElementById("run-btn").disabled`, "the new worker");
  }
  await setRunLimit(cdp, previousLimit);
  await useEngine("auto");
  cdp.ok("18b. suspension, the keys of a focused canvas, and the time limit of a frame: a key, no wait, an endless loop, and the choice of the engine: ok");

  // 19. The color-scheme menu button: mouse and keyboard, the choice applied,
  // shared with Settings and kept across a reload, the icon, a named scheme,
  // "More schemes...", and a narrow screen.
  const themeState = () =>
    cdp.eval(`(() => {
      const btn = document.getElementById("theme-btn");
      const shown = [...btn.querySelectorAll(".icon")].filter((i) => getComputedStyle(i).display !== "none");
      return {
        open: !document.getElementById("theme-menu").classList.contains("hidden"),
        expanded: btn.getAttribute("aria-expanded"),
        icon: btn.dataset.icon,
        shown: shown.map((i) => i.getAttribute("class")),
        iconFill: shown.length ? getComputedStyle(shown[0].querySelector("path")).fill : "",
        btnColor: getComputedStyle(btn).color,
        label: btn.getAttribute("aria-label"),
        theme: document.documentElement.dataset.theme,
        select: document.getElementById("set-theme").value,
        saved: JSON.parse(localStorage.getItem("badc_playground_settings_v1") || "{}").theme,
        checked: [...document.querySelectorAll('#theme-menu [aria-checked="true"]')].map((e) => e.textContent.trim().slice(1)),
        named: document.getElementById("theme-item-named").classList.contains("hidden") ? null : document.getElementById("theme-item-named-label").textContent,
        focus: document.activeElement?.dataset?.themeChoice || document.activeElement?.id || "",
      };
    })()`);
  const pickInSettings = (value) =>
    cdp.eval(`(() => {
      const sel = document.getElementById("set-theme");
      sel.value = ${q(value)};
      sel.dispatchEvent(new Event("change"));
    })()`);
  // The page runs the saved project after each reload: one whose run ends.
  await loadProgram(cdp, PROGRAM);
  await pickInSettings("system");
  let ts = await themeState();
  assert.equal(ts.icon, "system");
  assert.deepEqual(ts.shown, ["icon icon-system"]);
  assert.equal(ts.label, "Color scheme: System");
  await cdp.click("#theme-btn");
  ts = await themeState();
  assert.ok(ts.open && ts.expanded === "true", "a click opens the menu");
  assert.equal(ts.focus, "system", "the first item has the focus");
  assert.deepEqual(ts.checked, ["System"]);
  assert.equal(ts.named, null);
  await cdp.click('#theme-menu [data-theme-choice="light"]');
  ts = await themeState();
  assert.ok(!ts.open && ts.expanded === "false", "a choice closes the menu");
  assert.deepEqual(
    [ts.theme, ts.select, ts.saved, ts.icon, ts.shown, ts.focus],
    ["light", "light", "light", "sun", ["icon icon-sun"], "theme-btn"]
  );
  assert.equal(ts.iconFill, ts.btnColor, "the icon is drawn in the button's color");
  await cdp.click("#theme-btn");
  await cdp.click(null, { x: 700, y: 600 });
  ts = await themeState();
  assert.ok(!ts.open, "a click outside closes the menu");
  assert.equal(ts.theme, "light");

  await cdp.eval(`document.getElementById("theme-btn").focus()`);
  const nav = [];
  await cdp.enter();
  nav.push((await themeState()).focus);
  for (const [k, c, n] of [
    ["ArrowDown", "ArrowDown", 40],
    ["ArrowDown", "ArrowDown", 40],
    ["ArrowDown", "ArrowDown", 40],
    ["ArrowDown", "ArrowDown", 40],
    ["End", "End", 35],
    ["Home", "Home", 36],
    ["ArrowUp", "ArrowUp", 38],
  ]) {
    await cdp.key(k, c, n);
    nav.push((await themeState()).focus);
  }
  assert.deepEqual(nav, ["system", "light", "dark", "theme-item-more", "system", "theme-item-more", "system", "theme-item-more"]);
  await cdp.key("Escape", "Escape", 27);
  ts = await themeState();
  assert.ok(!ts.open && ts.focus === "theme-btn", "Escape closes the menu and returns the focus");
  await cdp.space();
  assert.ok((await themeState()).open, "Space opens the menu");
  await cdp.tab();
  ts = await themeState();
  assert.ok(!ts.open && ts.focus === "settings-btn", "Tab closes the menu and moves to the next control");
  await cdp.eval(`document.getElementById("theme-btn").focus()`);
  await cdp.key("ArrowDown", "ArrowDown", 40);
  assert.ok((await themeState()).open, "Down opens the menu");
  await cdp.key("ArrowDown", "ArrowDown", 40);
  await cdp.key("ArrowDown", "ArrowDown", 40);
  await cdp.enter();
  ts = await themeState();
  assert.deepEqual([ts.open, ts.theme, ts.select, ts.saved, ts.icon], [false, "dark", "dark", "dark", "moon"]);

  // A scheme chosen in Settings: the menu checks it by name.
  for (const [scheme, name, icon] of [
    ["nord", "Nord", "moon"],
    ["solarized-light", "Solarized Light", "sun"],
    ["high-contrast-dark", "High contrast dark", "moon"],
    ["high-contrast-light", "High contrast light", "sun"],
  ]) {
    await pickInSettings(scheme);
    await cdp.click("#theme-btn");
    ts = await themeState();
    assert.deepEqual([ts.icon, ts.named, ts.checked, ts.label], [icon, name, [name], `Color scheme: ${name}`], scheme);
    assert.equal(ts.iconFill, ts.btnColor, `${scheme}: the icon is drawn in the button's color`);
    if (scheme === "nord") await cdp.shot("theme-menu-dark");
    await cdp.key("Escape", "Escape", 27);
  }

  // "More schemes..." opens Settings on the color-scheme select.
  await cdp.eval(`document.getElementById("theme-btn").focus()`);
  await cdp.key("ArrowUp", "ArrowUp", 38);
  await cdp.enter();
  assert.equal(await cdp.eval(`document.getElementById("settings-dialog").open`), true);
  assert.equal((await themeState()).focus, "set-theme");
  await cdp.eval(`document.getElementById("settings-dialog").close()`);

  // A narrow screen: the menu stays within the viewport.
  const fullWidth = await cdp.eval("innerWidth");
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 360, height: 780, deviceScaleFactor: 1, mobile: false });
  await cdp.click("#theme-btn");
  const narrow = await cdp.eval(`(() => {
    const m = document.getElementById("theme-menu").getBoundingClientRect();
    return { left: m.left, right: m.right, width: innerWidth };
  })()`);
  assert.ok(narrow.left >= 0 && narrow.right <= narrow.width, `the menu at 360 px: ${JSON.stringify(narrow)}`);
  await cdp.key("Escape", "Escape", 27);
  await cdp.send("Emulation.clearDeviceMetricsOverride");
  await cdp.waitFor(`innerWidth === ${fullWidth}`, "the full width");

  // The menu's choice is the saved setting after a reload.
  await cdp.click("#theme-btn");
  await cdp.click('#theme-menu [data-theme-choice="light"]');
  await cdp.click("#theme-btn");
  await cdp.shot("theme-menu-light");
  await cdp.key("Escape", "Escape", 27);
  await cdp.eval("window.__beforeReload = true");
  await cdp.send("Page.reload");
  await cdp.waitFor(
    `!window.__beforeReload && document.getElementById("run-btn") && !document.getElementById("run-btn").disabled`,
    "the page after the reload",
    60000
  );
  ts = await themeState();
  assert.deepEqual([ts.theme, ts.select, ts.icon], ["light", "light", "sun"]);
  cdp.ok("19. color-scheme menu: mouse, keys, Settings, icon, named schemes, narrow screen, reload: ok");

  // 20. "Clear saved data" lists what is stored; Cancel deletes nothing; the
  // confirmation deletes the keys with the page's prefix in localStorage and
  // sessionStorage, and no other key, and the page reloads with the defaults.
  const storage = () =>
    cdp.eval(`(() => {
      const dump = (st) => Object.fromEntries(Array.from({ length: st.length }, (_, i) => st.key(i)).map((k) => [k, st.getItem(k)]));
      return { local: dump(localStorage), session: dump(sessionStorage) };
    })()`);
  const own = await storage();
  for (const key of [...Object.keys(own.local), ...Object.keys(own.session)]) {
    assert.ok(key.startsWith("badc_playground_"), `the page stored ${key}`);
  }
  await cdp.eval(`(() => {
    localStorage.setItem("unrelated_key", "kept");
    sessionStorage.setItem("unrelated_session_key", "kept");
    localStorage.setItem("badc_playground_theme_v1", "light");
    localStorage.setItem("badc_playground_ai_presets_v1", JSON.stringify([
      { id: "p1", name: "one", provider: "custom", model: "m" },
      { id: "p2", name: "two", provider: "custom", model: "m" },
    ]));
    sessionStorage.setItem("badc_playground_ai_keys_v1", JSON.stringify({ "custom|http://127.0.0.1:9": "k" }));
  })()`);
  await pickInSettings("dark");
  await cdp.eval(`(() => {
    const sel = document.getElementById("set-ui-scale");
    sel.value = "1.15";
    sel.dispatchEvent(new Event("change"));
  })()`);
  const projects = await cdp.eval(`JSON.parse(localStorage.getItem("badc_playground_projects_v4") ?? "null")?.projects.length ?? 0`);
  const listed = (id) => cdp.eval(`[...document.querySelectorAll("#${id} li")].map((li) => li.textContent)`);
  await cdp.click("#settings-btn");
  const expected = [
    "Settings: color scheme, interface scale, editor font, time limit",
    `${projects} project${projects === 1 ? "" : "s"}`,
    "Assistant settings and 2 presets",
    "1 API key kept for this tab, in sessionStorage",
  ];
  assert.deepEqual(await listed("saved-data-list"), expected);
  const stored = await storage();
  await cdp.click("#clear-data-btn");
  assert.equal(await cdp.eval(`document.getElementById("clear-data-dialog").open`), true);
  assert.equal(await focusKey(cdp), "clear-data-cancel");
  assert.deepEqual(await listed("clear-data-list"), expected);
  assert.equal(await cdp.eval(`document.getElementById("clear-data-mcp").classList.contains("hidden")`), true);
  await cdp.shot("clear-data-dialog");
  await cdp.click("#clear-data-cancel");
  assert.equal(await cdp.eval(`document.getElementById("clear-data-dialog").open`), false);
  assert.deepEqual(await storage(), stored, "Cancel deletes nothing");
  await cdp.click("#clear-data-btn");
  await cdp.key("Escape", "Escape", 27);
  assert.equal(await cdp.eval(`document.getElementById("clear-data-dialog").open`), false);
  assert.deepEqual(await storage(), stored, "Escape deletes nothing");

  await cdp.eval("window.__beforeClear = true");
  await cdp.click("#clear-data-btn");
  await cdp.click("#clear-data-ok");
  await cdp.waitFor(
    `!window.__beforeClear && document.getElementById("run-btn") && !document.getElementById("run-btn").disabled`,
    "the page reloaded after clearing",
    60000
  );
  const after = await storage();
  assert.equal(after.local.unrelated_key, "kept");
  assert.equal(after.session.unrelated_session_key, "kept");
  for (const key of ["badc_playground_theme_v1", "badc_playground_ai_presets_v1"]) {
    assert.ok(!(key in after.local), `${key} is deleted`);
  }
  assert.ok(!("badc_playground_ai_keys_v1" in after.session), "the tab's API keys are deleted");
  const fresh = await cdp.eval(`(() => ({
    settings: JSON.parse(localStorage.getItem("badc_playground_settings_v1")),
    theme: document.getElementById("set-theme").value,
    scale: document.getElementById("set-ui-scale").value,
    projects: [...document.getElementById("project-select").options].map((o) => o.textContent),
  }))()`);
  assert.deepEqual(fresh.settings, { theme: "system", uiScale: "1", editorFont: "system", editorFontSize: "13", runTimeoutSec: 20, runEngine: "auto", debugEngine: "interp" });
  assert.deepEqual([fresh.theme, fresh.scale, fresh.projects.length], ["system", "1", 1]);
  const prefixed = [...Object.keys(stored.local), ...Object.keys(stored.session)].filter((k) => k.startsWith("badc_playground_"));
  cdp.ok(`20. clear saved data: listed; Cancel and Escape keep; ${prefixed.length} keys deleted, 2 others kept; defaults: ok`);

  await exampleLinks(cdp, origin);
  await unopenedProjects(cdp, origin);
  await exampleProjects(cdp, origin);
}

async function exampleProjects(cdp, origin) {
  await largeExample(cdp, origin);
  await exampleData(cdp, origin);
  await afterExampleData(cdp, origin);
  await manyFiles(cdp, origin);
  await buildDownloads(cdp, origin);
}

// The page with these examples beside the bundled ones, opened at `hash`.
async function openWithExamples(cdp, origin, examples, hash = "") {
  overlay.set("/examples.js", `export const EXAMPLE_SOURCES = ${JSON.stringify([...EXAMPLE_SOURCES, ...examples])};`);
  await cdp.send("Page.navigate", { url: "about:blank" });
  await cdp.send("Page.navigate", { url: `${origin}/?engine=auto${hash}` });
  await cdp.waitFor(`location.search === "?engine=auto" && document.getElementById("version-badge")?.classList.contains("badge-ok")`, "the page ready", 60000);
}

const pickExample = async (cdp, id) => {
  await cdp.eval(`document.getElementById("example-select").click()`);
  await cdp.eval(`document.querySelector('.example-item-row[data-example-id="${id}"]').click()`);
};

// 23. An edited large example survives a reload. Its link carries the edits
// and waits for Run. Reset restores the original files and link.
async function largeExample(cdp, origin) {
  const pad = `/* ${"x".repeat(MAX_SAVED_BYTES * 0.6)} */\n`;
  const files = [
    { name: "main.c", content: `#include <stdio.h>\n#include "a.h"\n#include "b.h"\nint main(void) { printf("large %d\\n", A + B); return 0; }\n` },
    { name: "a.h", content: `${pad}#define A 40\n` },
    { name: "b.h", content: `${pad}#define B 2\n` },
  ];
  const bytes = files.reduce((n, f) => n + f.content.length, 0);
  const example = (id, src) => ({ id, name: id, group: ["Cross-platform"], mode: "run", flags: "-O", variants: { c: { src, bytes } } });
  overlay.set("/examples/large-c.json", JSON.stringify(files));
  const text = (id) => cdp.eval(`document.getElementById("${id}").textContent`);
  const saved = () => cdp.eval(`JSON.parse(localStorage.getItem("badc_playground_projects_v4")).projects.map((p) => ({ name: p.name, files: p.files }))`);
  const pick = (id) => pickExample(cdp, id);
  const ran = (out) => cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes(${q(out)})`, `the output ${out}`);
  const share = async () => {
    await cdp.eval(`document.getElementById("share-btn").click()`);
    await cdp.waitFor(`!document.getElementById("share-bar").classList.contains("hidden")`, "the share link");
    return cdp.eval("location.hash");
  };
  const ready = `document.getElementById("run-btn")?.disabled === false`;
  await openWithExamples(cdp, origin, [example("large", "examples/large-c.json"), example("lost", "examples/lost-c.json")]);
  await cdp.waitFor(ready, "the first run to end");
  await loadProgram(cdp, "int main(void) { return 6; }\n");
  await cdp.waitFor(`localStorage.getItem("badc_playground_projects_v4")?.includes("return 6;")`, "the edit saved");
  const before = await saved();
  await pick("lost");
  await cdp.waitFor(`document.getElementById("editor-notice").textContent === "Could not load lost (HTTP 404)"`, "the missing source named");
  assert.equal(await cdp.eval(`document.getElementById("code-editor").value`), "int main(void) { return 6; }\n");
  await pick("large");
  await ran("large 42");
  assert.equal(await cdp.eval("location.hash"), "#ex=large");
  assert.equal(await cdp.eval(`document.getElementById("project-select").value`), "__shared__");
  assert.equal(await text("size-meter"), `${bytes} / ${MAX_PROJECT_BYTES} B`);
  assert.match(await text("editor-notice"), /Editing saves a new project$/);
  await cdp.shot("large-example");
  assert.equal(await share(), "#ex=large");
  assert.equal(await cdp.eval(`document.getElementById("share-save-project-btn").classList.contains("hidden")`), false);
  assert.deepEqual(await saved(), before, "opening the preview keeps the current project");

  await loadProgram(cdp, files[0].content.replace("large", "edited"));
  await cdp.eval(`document.getElementById("run-btn").click()`);
  await ran("edited 42");
  assert.equal(await cdp.eval("location.hash"), "");
  const reload = async () => {
    await cdp.eval("window.__left = true");
    await cdp.send("Page.reload");
    await cdp.waitFor(`!window.__left && ${ready}`, "the page after a reload", 60000);
  };
  await reload();
  await ran("edited 42");
  assert.match(await cdp.eval(`document.getElementById("project-select").selectedOptions[0].textContent`), /^large/);
  const record = await cdp.eval(`JSON.parse(localStorage.getItem("badc_playground_projects_v4")).projects[0]`);
  assert.equal(record.example.id, "large");
  assert.deepEqual(record.example.entries.slice(1), [1, 2]);
  const edited = await share();
  assert.match(edited, /^#v1[zu]=/);
  assert.ok(edited.length < 1000);
  await reload();
  assert.equal(await cdp.eval(`document.getElementById("shared-run-gate").checkVisibility()`), true);
  assert.equal(await text("stdout-pre"), "");
  await cdp.eval(`document.getElementById("shared-run-btn").click()`);
  await ran("edited 42");
  await cdp.eval(`(() => {
    const select = document.getElementById("project-select");
    select.value = ${q(record.id)};
    select.dispatchEvent(new Event("change"));
  })()`);
  await cdp.waitFor(`document.getElementById("reset-example-btn") && ${ready}`, "the saved project");
  await cdp.eval(`window.confirm = () => false; document.getElementById("reset-example-btn").click()`);
  assert.match(await cdp.eval(`document.getElementById("code-editor").value`), /edited/);
  await cdp.eval(`window.confirm = () => true; document.getElementById("reset-example-btn").click()`);
  assert.equal(await cdp.eval(`document.getElementById("code-editor").value`), files[0].content);
  assert.equal(await share(), "#ex=large");
  await reload();
  await ran("large 42");
  await pick("hello-fib");
  await ran("fib(10) = 55");
  const active = await cdp.eval(`document.getElementById("project-select").selectedOptions[0].textContent`);
  assert.ok(!active.includes("large") && !active.includes("unsaved"), active);
  await cdp.waitFor(`localStorage.getItem("badc_playground_projects_v4").includes("fib(")`, "the project saved");
  assert.deepEqual((await saved()).slice(2), before, "the previous projects are still there");
  overlay.set("/examples/large-c.json", JSON.stringify(files.slice(0, 2)));
  await reload();
  assert.match(await text("unopened-status"), /different version/);
  assert.ok(await cdp.eval(`localStorage.getItem("badc_playground_projects_v4").includes(${q(record.id)})`));
  overlay.clear();
  cdp.ok("23. large example edits, reload, share, reset and changed version: ok");
}

// 24. The data an example names is downloaded on its first run, before the
// time limit starts, and kept: a second run and a second visit do not fetch
// it. Missing or wrong data, a stopped download, the debugger, and a browser
// that cannot suspend a program say so, and the page stays usable.
async function exampleData(cdp, origin) {
  const raw = randomBytes(300000);
  const packed = gzipSync(raw);
  const entry = {
    path: "/data/blob.bin", url: "data/blob.bin.gz", label: "Blob", size: raw.length, downloadSize: packed.length,
    sha256: createHash("sha256").update(raw).digest("hex"),
    license: "data/blob-license.txt",
  };
  // Byte 7 of the data, read back from a file the program saves.
  const source = `#include <stdio.h>
int main(void) {
  FILE *f = fopen("/data/blob.bin", "rb");
  fseek(f, 7, SEEK_SET);
  int c = fgetc(f);
  fclose(f);
  f = fopen("/tmp/save", "wb");
  fputc(c, f);
  fclose(f);
  f = fopen("/tmp/save", "rb");
  printf("data run %d\\n", fgetc(f));
  return 0;
}
`;
  const example = {
    id: "data", name: "Data", group: ["Cross-platform"], mode: "run", flags: "-O", data: [entry],
    links: [{ label: "Source", url: "https://example.org/source" }, { label: "COPYING", url: "https://example.org/copying" }],
    variants: { c: { files: [{ name: "main.c", content: source }] } },
  };
  let fetched = 0;
  let held = null;
  const serve = (body) => overlay.set("/data/blob.bin.gz", (res) => {
    fetched++;
    res.writeHead(200, { "content-type": "application/gzip", "content-length": body.length });
    res.end(body);
  });
  const pill = `document.getElementById("status-pill").textContent`;
  const error = () => cdp.eval(`document.getElementById("run-error").textContent`);
  const click = (id) => cdp.eval(`document.getElementById("${id}").click()`);
  const ends = (text, what) => cdp.waitFor(`${pill} === ${q(text)} && !document.getElementById("run-btn").disabled`, what);

  // The example's links and its data's license, while its project is open.
  const bar = () => cdp.eval(`(() => {
    const el = document.getElementById("example-bar");
    const seen = el.checkVisibility() && el.getBoundingClientRect().bottom <= innerHeight;
    return seen ? { text: el.textContent, urls: [...el.querySelectorAll("a")].map((a) => a.href) } : null;
  })()`);
  const links = {
    text: "Data: Source, COPYINGBlob: license",
    urls: ["https://example.org/source", "https://example.org/copying", `${origin}/data/blob-license.txt`],
  };

  await openWithExamples(cdp, origin, [example], "#ex=data");
  await ends("no data", "the missing data named");
  assert.deepEqual(await bar(), links);
  assert.equal(await error(), "The program did not start: Blob is not available here (HTTP 404).");
  serve(gzipSync(raw.subarray(1)));
  await click("run-btn");
  await cdp.waitFor(`document.getElementById("run-error").textContent.includes("299999 bytes, not 300000")`, "the wrong size named");
  await ends("no data", "the page usable");
  const other = Buffer.from(raw);
  other[7] ^= 1;
  serve(gzipSync(other));
  await click("run-btn");
  await cdp.waitFor(`document.getElementById("run-error").textContent.includes("SHA-256")`, "the wrong contents named");

  // A download longer than the time limit, stopped, then finished.
  overlay.set("/data/blob.bin.gz", (res) => {
    fetched++;
    held = res;
    res.writeHead(200, { "content-type": "application/gzip" });
    res.write(packed.subarray(0, 100000));
  });
  const previousLimit = await setRunLimit(cdp, 1);
  const shown = `document.getElementById("run-download-text").textContent.startsWith("Downloading Blob: 97.7 KiB of ") && !document.getElementById("run-download").classList.contains("hidden")`;
  await click("run-btn");
  await cdp.waitFor(shown, "the progress");
  await cdp.shot("data-download");
  await click("stop-btn");
  await ends("stopped", "the stopped download");
  assert.equal(await error(), "The download was stopped; the program did not start.");
  assert.equal(await cdp.eval(`document.getElementById("run-download").classList.contains("hidden")`), true);
  fetched = 0;
  await click("run-btn");
  await cdp.waitFor(shown, "the progress of a new download");
  await new Promise((resolve) => setTimeout(resolve, 1500));
  assert.equal(await cdp.eval(shown), true, "the download outlives the run limit");
  await setRunLimit(cdp, previousLimit);
  // Another view meanwhile leaves the download running, and Run joins it.
  await cdp.eval(`document.querySelector('.tab[data-mode="asm"]').click()`);
  await cdp.waitFor(`document.getElementById("asm-pre").textContent.includes("main")`, "the assembly during the download");
  await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
  await cdp.waitFor(`${pill} === "loading data\u2026"`, "the run waiting again");
  held.end(packed.subarray(100000));
  await ends("exit 0", "the run after the download");
  assert.match(await cdp.eval(`document.getElementById("run-note").textContent`), /^Ran as wasm32-wasi.* saved games, last until it ends\.$/);
  assert.equal(await cdp.eval(`document.getElementById("stdout-pre").textContent`), `data run ${raw[7]}\n`);
  await cdp.eval(`document.getElementById("stdout-pre").textContent = ""`);
  await click("run-btn");
  await cdp.waitFor(`document.getElementById("stdout-pre").textContent === ${q(`data run ${raw[7]}\n`)}`, "the second run");
  await ends("exit 0", "the second run's end");
  assert.equal(fetched, 1, "the second run fetches nothing");
  await openWithExamples(cdp, origin, [example], "#ex=data");
  await ends("exit 0", "the run of a second visit");
  assert.equal(fetched, 1, "the second visit fetches nothing");

  await click("debug-btn");
  await cdp.waitFor(`document.getElementById("run-error").textContent === "This project needs downloaded files. In Settings, choose As WebAssembly under Debug programs."`, "the debugger's refusal");
  assert.deepEqual(await bar(), links, "beside the refusal");
  await cdp.shot("data-debugger");
  await click("run-btn");
  await ends("exit 0", "the run after the refusal");
  const debugEngine = (engine) => cdp.eval(`(() => {
    const select = document.getElementById("set-debug-engine");
    select.value = ${q(engine)};
    select.dispatchEvent(new Event("change"));
  })()`);
  await debugEngine("wasm");
  await click("debug-btn");
  await cdp.waitFor(pausedAt(3), "WebAssembly debugger at the call to fopen");
  await click("dbg-continue-btn");
  await cdp.waitFor(`${pill} === "exit 0"`, "the data-backed debug run");
  assert.equal(await cdp.eval('document.getElementById("dbg-stdout-pre").textContent'), `data run ${raw[7]}\n`);
  assert.equal(fetched, 1, "WebAssembly debugging uses the same cached data");
  await debugEngine("interp");
  await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
  await ends("exit 0", "the run after WebAssembly debugging");
  await loadProgram(cdp, source.replace("data run", "edited"));
  await click("share-btn");
  const edited = await cdp.waitFor(`location.hash.startsWith("#v1") && location.hash`, "the link to the edited example");
  assert.deepEqual((await bar()).urls, links.urls, "beside changed source");
  await openWithExamples(cdp, origin, [example], edited);
  assert.deepEqual(await bar(), links);
  assert.equal(await cdp.eval(`document.getElementById("shared-run-gate").checkVisibility()`), true);
  await click("shared-run-btn");
  await ends("exit 0", "the edited example with data");
  assert.equal(await cdp.eval(`document.getElementById("stdout-pre").textContent`), `edited ${raw[7]}\n`);
  await pickExample(cdp, "hello-fib");
  await cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes("fib(10) = 55")`, "another example");
  assert.equal(await bar(), null);

  const lists = (id) => cdp.eval(`document.getElementById("${id}").textContent.includes("1 downloaded data file")`);
  await click("settings-btn");
  await cdp.waitFor(`document.getElementById("saved-data-list").textContent.includes("1 downloaded data file")`, "the data listed");
  await click("clear-data-btn");
  await cdp.eval("window.__left = true");
  assert.equal(await lists("saved-data-list"), true);
  await click("clear-data-ok");
  await cdp.waitFor(`!window.__left && document.getElementById("run-btn")?.disabled === false`, "the page after clearing", 60000);
  assert.deepEqual(await cdp.eval("caches.keys()"), []);

  const { identifier } = await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: "delete WebAssembly.Suspending;" });
  await openWithExamples(cdp, origin, [example], "#ex=data");
  await ends("cannot run", "the browser named");
  assert.match(await error(), /it has no WebAssembly\.Suspending\.$/);
  assert.equal(fetched, 1, "nothing is fetched for a run that cannot start");
  await cdp.send("Page.removeScriptToEvaluateOnNewDocument", { identifier });
  overlay.clear();
  cdp.ok("24. example data is verified, reused for WebAssembly debugging and cleared. The interpreter and a browser without suspension explain the limitation: ok");
}

// 26. An example, a link, and a saved project opened after an example with
// downloaded data, which the debugger refuses, are debugged, run, and saved
// as on a fresh page. During a session each opens once a question is answered.
async function afterExampleData(cdp, origin) {
  const raw = randomBytes(1000);
  const source = `#include <playground.h>
int main(void) { /* reads data */
    pg_init(64, 48, "data");
    while (pg_frame()) {
    }
    return 9;
}
`;
  const served = gzipSync(raw);
  const example = {
    id: "data", name: "Data", group: ["Cross-platform"], mode: "run", flags: "-O",
    data: [{ path: "/data/blob.bin", url: "data/blob.bin.gz", label: "Blob", size: raw.length,
      downloadSize: served.length, sha256: createHash("sha256").update(raw).digest("hex") }],
    variants: { c: { files: [{ name: "main.c", content: source }] } },
  };
  let fetched = 0;
  overlay.set("/data/blob.bin.gz", (res) => {
    fetched++;
    res.writeHead(200, { "content-type": "application/gzip" });
    res.end(served);
  });
  const outputs = { "hello-fib": "fib(10) = 55", nqueens: " 8 queens: 92\n" };
  const pill = `document.getElementById("status-pill").textContent`;
  const refused = `["run-error", "dbg-error"].some((id) => {
    const banner = document.getElementById(id);
    return !banner.classList.contains("hidden") && banner.textContent === "This project needs downloaded files. In Settings, choose As WebAssembly under Debug programs.";
  })`;
  const question = `document.getElementById("dbg-confirm-dialog").open`;
  const click = (id) => cdp.eval(`document.getElementById("${id}").click()`);
  const store = () => cdp.eval(`localStorage.getItem("badc_playground_projects_v4")`);
  const saved = async () => JSON.parse(await store()).projects;
  const editor = () => cdp.eval(`document.getElementById("code-editor").value`);
  const link = (id) => cdp.eval(`location.hash = "#ex=${id}&l=c"`);
  const ran = async (text, what) => {
    await cdp.waitFor(`document.getElementById("stdout-pre").textContent.includes(${q(text)}) && ${pill} === "exit 0" && !document.getElementById("run-btn").disabled`, what);
  };
  // Stop between frames so pg_frame can return false. During a tick the
  // page can only terminate the worker, which never reaches return 9.
  const stopAtFrame = async (what) => {
    await click("gfx-pause-btn");
    await cdp.waitFor(`${pill} === "paused"`, "a pause before stopping");
    await click("stop-btn");
    await cdp.waitFor(`${pill} === "exit 9" && !document.getElementById("debug-btn").disabled`, what);
  };
  // The example with data runs, is stopped, and is refused by the debugger;
  // the main button then runs it.
  const refuse = async () => {
    await cdp.waitFor(`${pill} === "running"`, "the example with data");
    await stopAtFrame("its end");
    await click("debug-btn");
    await cdp.waitFor(refused, "the debugger's refusal");
    await click("run-btn");
    await cdp.waitFor(`${pill} === "running" && !${refused}`, "a run from the main button");
    await stopAtFrame("the end of that run");
    await click("debug-btn");
    await cdp.waitFor(refused, "the debugger's second refusal");
  };
  // The debugger stops at the entry of the open program's main.
  const paused = async (how) => {
    assert.equal(await cdp.eval(refused), false, `${how}: the refusal is gone`);
    await click("debug-btn");
    await cdp.waitFor(`${pill} === "paused (entry)" || ${refused}`, `${how}: the debugger`);
    assert.equal(await cdp.eval(refused), false, `${how}: the debugger starts`);
    const main = (await editor()).split("\n").findIndex((line) => line.startsWith("int main(")) + 1;
    const at = await cdp.eval(`document.getElementById("dbg-loc-text").textContent`);
    const line = Number(/^main\(\) at main\.c:(\d+)/.exec(at)?.[1]);
    assert.ok(main > 0 && line >= main && line <= main + 3, `${how}: paused at ${at}, main is on line ${main}`);
  };
  // A run of the open program asks for no data.
  const runs = async (how, text) => {
    await click("dbg-stop-btn");
    await cdp.eval("caches.keys().then((names) => Promise.all(names.map((name) => caches.delete(name))))");
    fetched = 0;
    await cdp.eval(`document.getElementById("stdout-pre").textContent = ""`);
    await cdp.eval(`document.querySelector('.tab[data-mode="run"]').click()`);
    await click("run-btn");
    await ran(text, `${how}: the run`);
    assert.equal(fetched, 0, `${how}: the run asks for no data`);
  };
  // `open` asks during a session: Cancel keeps it, the other button opens.
  const asks = async (how, open) => {
    const state = async () => [await editor(), await cdp.eval(pill), await cdp.eval("location.href")];
    const before = await state();
    await open();
    await cdp.waitFor(question, `${how}: the question`);
    await click("dbg-confirm-cancel");
    await cdp.waitFor(`!${question} && location.href === ${q(before[2])}`, `${how}: Cancel restores the address`);
    assert.deepEqual(await state(), before, `${how}: Cancel keeps the session and the address`);
    await open();
    await cdp.waitFor(question, `${how}: the question again`);
    await click("dbg-confirm-ok");
    await cdp.waitFor(`!${question}`, `${how}: the question answered`);
  };

  await openWithExamples(cdp, origin, [example]);
  await cdp.waitFor(`document.getElementById("run-btn")?.disabled === false`, "the first run to end");
  await pickExample(cdp, "nqueens");
  await ran(outputs.nqueens, "an example ahead of the one with data");
  const before = await saved();
  await pickExample(cdp, "data");
  await refuse();

  await pickExample(cdp, "hello-fib");
  await ran(outputs["hello-fib"], "the example after the refusal");
  await paused("the menu");
  await asks("the menu", () => pickExample(cdp, "nqueens"));
  await ran(outputs.nqueens, "the next example");
  await paused("the menu again");
  await runs("the menu again", outputs.nqueens);
  const now = await saved();
  assert.deepEqual([now.length, now[0].name], [before.length + 1, EXAMPLES.find((e) => e.id === "hello-fib").name],
    "the examples chosen after the one with data are one project");
  const kept = (projects) => projects.map((p) => [p.id, p.name, p.files]);
  assert.deepEqual(kept(now.slice(1)), kept(before), "the project open before is kept");

  const edited = "int main(void) { return 5; }\n";
  await loadProgram(cdp, edited);
  await cdp.waitFor(`localStorage.getItem("badc_playground_projects_v4").includes("return 5;")`, "the edit saved");
  await cdp.eval("window.__left = true");
  await cdp.send("Page.reload");
  await cdp.waitFor(`!window.__left && document.getElementById("run-btn")?.disabled === false`, "the page after a reload", 60000);
  assert.equal(await editor(), edited);

  await link("data");
  await refuse();
  await link("hello-fib");
  await ran(outputs["hello-fib"], "the link after the refusal");
  await paused("a link");
  await asks("a link", () => link("nqueens"));
  await ran(outputs.nqueens, "the next link");
  await paused("the next link");
  await runs("the next link", outputs.nqueens);

  await link("data");
  await refuse();
  const project = () => cdp.eval(`(() => {
    const select = document.getElementById("project-select");
    select.value = ${q(before[0].id)};
    select.dispatchEvent(new Event("change"));
  })()`);
  await project();
  await ran(outputs.nqueens, "the saved project after the refusal");
  await paused("a saved project");
  await runs("a saved project", outputs.nqueens);
  assert.ok(!(await store()).includes("reads data"), "the example with data is not saved");
  overlay.clear();
  cdp.ok("26. after an example with data that the debugger refused, the menu, a link, and a saved project: paused in the new program, run without the data, one saved project, an edit kept, a question during a session: ok");
}

// 25. An example of one module per file, 401 of them: it runs, the main file's
// tab and the buttons after the tabs stay in view, the open file's tab is
// scrolled to, the arrow keys move along the tabs, and a key typed or a file
// opened does not build them anew.
async function manyFiles(cdp, origin) {
  const files = [];
  for (let i = 0; i < 200; i++) {
    const [name, next] = [`Unit${i}`, `Unit${i + 1}`];
    const [use, sum] = i < 199 ? [`IMPORT ${next};\n`, ` + ${next}.Sum()`] : ["", ""];
    files.push({ name: `${name}.def`, content: `DEFINITION MODULE ${name};\nPROCEDURE Sum(): INTEGER;\nEND ${name}.\n` });
    files.push({ name: `${name}.mod`, content: `IMPLEMENTATION MODULE ${name};\n${use}PROCEDURE Sum(): INTEGER;\nBEGIN\n  RETURN ${i}${sum}\nEND Sum;\nEND ${name}.\n` });
  }
  files.unshift({ name: "Main.mod", content: "MODULE Main;\nFROM Unit0 IMPORT Sum;\nFROM SWholeIO IMPORT WriteInt;\nBEGIN\n  WriteInt(Sum(), 0)\nEND Main.\n" });
  const example = { id: "many", name: "Many", group: ["Cross-platform"], mode: "run", flags: "-O", variants: { modula2: { files } } };
  const inStrip = (name) => cdp.eval(`(() => {
    const strip = document.getElementById("file-tabs").getBoundingClientRect();
    const tab = document.querySelector('.file-tab[data-file="${name}"]').getBoundingClientRect();
    return tab.left >= strip.left - 1 && tab.right <= strip.right + 1;
  })()`);
  const inPane = (id) => cdp.eval(`document.getElementById("${id}").getBoundingClientRect().right <= document.getElementById("pane-left").getBoundingClientRect().right`);
  const open = () => cdp.eval(`document.getElementById("editor-filename").textContent`);

  await openWithExamples(cdp, origin, [example], "#ex=many");
  await cdp.waitFor(`document.getElementById("stdout-pre").textContent.trim() === "19900"`, "the run of 401 files", 60000);
  assert.equal(await cdp.eval(`document.querySelectorAll(".file-tab").length`), 401);
  assert.ok(await inPane("add-file-btn") && await inPane("bp-toggle-btn"));
  assert.match(await cdp.eval(`document.getElementById("size-meter").title`), /^Total size of 401 files/);
  await cdp.eval(`(() => {
    window.__built = 0;
    new MutationObserver((l) => { window.__built += l.length; }).observe(document.getElementById("file-tabs"), { childList: true });
    document.querySelector('.file-tab[data-file="Unit150.mod"]').click();
  })()`);
  assert.equal(await open(), "Unit150.mod");
  assert.ok(await inStrip("Unit150.mod") && await inStrip("Main.mod"), "the open and the main file's tabs in view");
  await cdp.shot("many-files");
  await cdp.eval(`document.querySelector('.file-tab[data-file="Unit150.mod"]').focus()`);
  await cdp.key("ArrowRight", "ArrowRight", 39);
  await cdp.enter();
  assert.equal(await open(), "Unit151.def");
  await cdp.key("Home", "Home", 36);
  await cdp.enter();
  assert.equal(await open(), "Main.mod");
  assert.equal(await cdp.eval(`document.querySelectorAll('.file-tab[tabindex="0"]').length`), 1);
  // The median time the page's own handlers take for a key.
  const ms = await cdp.eval(`(() => {
    const ed = document.getElementById("code-editor");
    const took = [];
    for (let i = 0; i < 30; i++) {
      ed.value += " ";
      const t = performance.now();
      ed.dispatchEvent(new Event("input"));
      took.push(performance.now() - t);
    }
    return took.sort((a, b) => a - b)[15];
  })()`);
  assert.equal(await cdp.eval("window.__built"), 0, "the tabs are not built anew");
  assert.ok(ms < 16, `a key takes ${ms} ms`);
  await cdp.eval(`document.getElementById("run-btn").click()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "exit 0"`, "the edited program's run", 60000);
  overlay.clear();
  cdp.ok(`25. an example of 401 files: runs, tabs and buttons in view, arrow keys, ${ms.toFixed(1)} ms for a key without new tabs: ok`);
}

// The ZIP pairs the original input hashes and options with the downloaded
// bytes, even when the editor changes before the worker answers.
async function buildDownloads(cdp, origin) {
  await openWithExamples(cdp, origin, [], "#ex=hello-fib");
  await cdp.waitFor(`document.getElementById("run-btn")?.disabled === false`, "the initial run");
  const source = "int main(void) { return 7; }\n";
  await loadProgram(cdp, source);
  const flags = `-O '-DTEXT="two words"' -- private`;
  await cdp.eval(`(() => {
    const field = document.getElementById("flags-input");
    field.value = ${q(flags)};
    field.dispatchEvent(new Event("input"));
    document.getElementById("run-btn").click();
    field.value = "-O0";
    field.dispatchEvent(new Event("input"));
    const create = URL.createObjectURL;
    URL.createObjectURL = (blob) => { window.__file = blob; return create.call(URL, blob); };
    HTMLAnchorElement.prototype.click = () => {};
  })()`);
  await cdp.waitFor(`document.getElementById("status-pill").textContent === "exit 7"`, "the module to run");
  const read = async (button) => {
    await cdp.eval(`window.__file = null; document.getElementById("${button}").click()`);
    await cdp.waitFor("!!window.__file", button);
    const data = await cdp.eval(`new Promise((resolve) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.readAsDataURL(window.__file);
    })`);
    return Buffer.from(data, "base64");
  };
  const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
  const check = async (button, bytes) => {
    const zip = await read(button);
    const entries = new Map();
    let at = 0;
    while (zip.readUInt32LE(at) === 0x04034b50) {
      const n = zip.readUInt32LE(at + 18);
      const start = at + 30 + zip.readUInt16LE(at + 26);
      entries.set(zip.toString("utf8", at + 30, start), zip.subarray(start, start + n));
      at = start + n;
    }
    assert.equal(entries.size, 2);
    const meta = JSON.parse(entries.get("badc-build.json"));
    assert.deepEqual(entries.get(meta.output.name), bytes);
    assert.equal(meta.output.sha256, sha256(bytes));
    assert.equal(meta.output.size, bytes.length);
    assert.equal(meta.compiler, await cdp.eval(`document.getElementById("version-badge").title`));
    assert.equal(meta.sources[0].sha256, sha256(source));
    assert.equal(meta.kind, "exe");
    return meta;
  };
  assert.ok(await cdp.eval(`document.getElementById("wasm-download-btn").checkVisibility()`));
  const wasm = await read("wasm-download-btn");
  const run = await check("wasm-zip-btn", wasm);
  assert.deepEqual(run.imports, WebAssembly.Module.imports(new WebAssembly.Module(wasm)).map((i) => `${i.module}.${i.name}`));
  assert.deepEqual(run.flags, ["-O", '-DTEXT="two words"']);
  assert.equal(run.target, "wasm32-wasi");
  await cdp.eval(`document.querySelector('.tab[data-mode="build"]').click()`);
  await cdp.waitFor(`document.getElementById("build-card-download").checkVisibility()`, "a native executable");
  const binary = await read("build-card-download");
  const native = await check("build-card-zip", binary);
  assert.deepEqual(native.flags, ["-O0"]);
  assert.equal(native.target, "linux-x64");
  assert.equal(native.signing, "off");
  assert.equal(binary.toString("ascii", 1, 4), "ELF");
  await cdp.eval(`document.getElementById("flags-input").value = "--interp";
    document.querySelector('.tab[data-mode="run"]').click()`);
  await cdp.waitFor(`document.getElementById("run-note").textContent.startsWith("Ran in badc")`, "interpreter fallback");
  assert.equal(await cdp.eval(`document.getElementById("wasm-download-btn").checkVisibility()`), false);
  overlay.clear();
  cdp.ok("27. downloaded WASM module and native binary match their manifests: ok");
}

// 22. A saved project the page cannot open is named, stays stored as it was
// when the page saves, downloads unchanged, and is deleted only on request;
// text that is no project store is kept the same way.
async function unopenedProjects(cdp, origin) {
  const KEY = "badc_playground_projects_v4";
  const stored = () => cdp.eval(`localStorage.getItem("${KEY}")`);
  const bar = () => cdp.eval(`(() => {
    const el = document.getElementById("unopened-bar");
    return el.classList.contains("hidden") ? null : document.getElementById("unopened-status").textContent;
  })()`);
  const saveAnEdit = (source) => loadProgram(cdp, source).then(() =>
    cdp.waitFor(`localStorage.getItem("${KEY}").includes(${q(JSON.stringify(source).slice(1, -1))})`, "the edit saved"));
  // The page saves when it is left: the store is replaced from a page
  // without scripts of the same origin.
  const openWith = async (text) => {
    await cdp.send("Page.navigate", { url: `${origin}/icon.svg` });
    await cdp.waitFor(`location.pathname === "/icon.svg" && document.readyState === "complete"`, "the page left");
    await cdp.eval(`localStorage.setItem("${KEY}", ${q(text)})`);
    await cdp.send("Page.navigate", { url: `${origin}/` });
    await cdp.waitFor(`location.pathname === "/" && document.getElementById("run-btn")?.disabled === false`, "the page ready", 60000);
  };
  const project = (id, name, content) => ({
    id, name, files: [{ name: "main.c", content }], activeFile: "main.c",
    target: "linux-x64", binaryKind: "exe", mode: "run", flags: "-O", lang: "c", updatedAt: 1,
  });
  const large = project("p_large", "Large", `int main(void) { return 0; }\n${"/* filler */\n".repeat(24000)}`);
  const small = project("p_small", "Small", "int main(void) { return 3; }\n");
  await openWith(JSON.stringify({ version: 4, activeProjectId: "p_large", projects: [large, small] }));
  assert.equal(await bar(), `A saved project did not open: "Large" is larger than 256 KiB. It stays in this browser's storage.`);
  assert.deepEqual(await cdp.eval(`[...document.getElementById("project-select").options].map((o) => o.textContent.includes("Small"))`), [true]);
  await saveAnEdit("int main(void) { return 4; }\n");
  assert.deepEqual(JSON.parse(await stored()).unopened, [large], "a save keeps the record");
  await cdp.eval(`(() => {
    const create = URL.createObjectURL;
    URL.createObjectURL = (blob) => { window.__download = blob; return create.call(URL, blob); };
    document.getElementById("unopened-download-btn").click();
  })()`);
  assert.deepEqual(JSON.parse(await cdp.eval("window.__download.text()")).projects, [large]);
  await cdp.shot("unopened-bar");
  await cdp.eval(`document.getElementById("unopened-delete-btn").click()`);
  assert.equal(await bar(), null);
  assert.equal(JSON.parse(await stored()).unopened, undefined);

  await openWith('{"version":4,"projects":[');
  assert.equal(await bar(), `A saved project did not open: "Untitled" cannot be read. It stays in this browser's storage.`);
  await saveAnEdit("int main(void) { return 5; }\n");
  assert.deepEqual(JSON.parse(await stored()).unopened, ['{"version":4,"projects":[']);
  cdp.ok("22. saved projects that cannot open: named, kept by a save, downloaded, deleted on request: ok");
}

// 21. A link to a bundled example: every example opens by link in every
// language it comes in and compiles; an invalid link says why and changes
// nothing, at load too; a link opens a preview, which an edit saves as a new
// project; Share gives the example's link while the files are the example's,
// and a #v1 link after an edit; the example menu copies an example's link.
async function exampleLinks(cdp, origin) {
  const savedProjects = () => cdp.eval(`localStorage.getItem("badc_playground_projects_v4")`);
  const view = () =>
    cdp.eval(`(() => ({
      source: document.getElementById("code-editor").value,
      lang: document.querySelector('input[name="lang"]:checked')?.value,
      target: document.getElementById("target-select").value,
      flags: document.getElementById("flags-input").value,
      mode: document.querySelector(".tab.active")?.dataset.mode,
      hash: location.hash,
      notice: document.getElementById("editor-notice").textContent,
      example: document.getElementById("example-trigger-text").textContent,
    }))()`);
  // The status a link's compile ends with.
  const open = async (hash) => {
    await cdp.eval(`(() => {
      document.getElementById("status-pill").textContent = "__wait";
      location.hash = ${q(hash)};
    })()`);
    return cdp.waitFor(`(() => {
      const p = document.getElementById("status-pill");
      return p.textContent !== "__wait" && /badge-(ok|warn|err)/.test(p.className) && p.className + " " + p.textContent;
    })()`, `${hash} to compile`, 150000);
  };

  // A compile of 0.4 s at load 35 has passed the default 20 s limit at load 90.
  await setRunLimit(cdp, 120);
  const before = await savedProjects();
  let opened = 0;
  for (const ex of EXAMPLES) {
    const target = ex.target || "linux-x64";
    for (const lang of exampleLanguages(ex)) {
      const v = await loadExampleVariant(ex, lang, target);
      // Asm compiles and links nothing; check_examples builds and runs each version.
      const hash = `#ex=${ex.id}&l=${lang}${v.mode === "asm" ? "" : "&m=asm"}`;
      const result = await open(hash);
      assert.ok(result.startsWith("badge badge-ok"), `${hash}: ${result}`);
      const now = await view();
      assert.equal(now.source, v.files[0].content, `${hash} opens the example's first file`);
      assert.deepEqual([now.target, now.flags, now.example], [target, v.flags, ex.name], hash);
      opened++;
    }
  }
  assert.equal(await savedProjects(), before, "a link's preview is not saved");

  for (const [hash, reason] of [
    ["#ex=no-such-example", 'no example "no-such-example"'],
    ["#ex=nbody&l=cobol", 'unknown language "cobol"'],
    ["#ex=nbody&x=1", 'unknown key "x"'],
    ["#ex=nbody&b=win-driver", "a win-driver binary does not build for Linux x86-64"],
    ["#ex=modula2-modules&l=zig", "Modula-2 Modules (Main.mod + Stack.def + Stack.mod) has no Zig version"],
  ]) {
    const was = await view();
    await cdp.eval(`location.hash = ${q(hash)}`);
    await cdp.waitFor(`document.getElementById("editor-notice").textContent.startsWith("Invalid example link")`, `${hash} rejected`);
    const now = await view();
    assert.equal(now.notice, `Invalid example link: ${reason}`);
    assert.deepEqual({ ...now, notice: "", hash: "" }, { ...was, notice: "", hash: "" }, `${hash} changes nothing`);
  }
  assert.equal(await savedProjects(), before, "an invalid link saves nothing");

  // Opened at load, a program runs as the example menu runs it. A link
  // differing from the page's address only in the fragment would not reload.
  await cdp.send("Page.navigate", { url: "about:blank" });
  await cdp.send("Page.navigate", { url: `${origin}/#ex=nqueens&l=hare` });
  await cdp.waitFor(`document.getElementById("status-pill")?.textContent === "exit 0"`, "the linked example to run", 150000);
  assert.match(await cdp.eval(`document.getElementById("stdout-pre").textContent`), /total: 1225/);
  assert.equal(await cdp.eval(`document.getElementById("share-status").textContent`), 'Viewing example "N-Queens (bit masks)" in Hare');
  assert.equal(await savedProjects(), before);
  // An invalid link at load says why once the saved project is open.
  for (const [hash, message] of [
    ["#ex=nqueens&l=klingon", 'Invalid example link: unknown language "klingon"'],
    ["#v1u=!", "Invalid share link: invalid base64url characters"],
  ]) {
    await cdp.send("Page.navigate", { url: "about:blank" });
    await cdp.send("Page.navigate", { url: `${origin}/${hash}` });
    await cdp.waitFor(`document.getElementById("editor-notice")?.textContent === ${q(message)}`, `${hash} rejected at load`, 60000);
    assert.equal(await cdp.eval(`document.getElementById("share-bar").classList.contains("hidden")`), true);
    assert.equal(await savedProjects(), before);
  }

  // Share: the example's link with the settings that differ from its own,
  // then a #v1 link once the source is edited; an edit saves the preview.
  const copied = [];
  await cdp.eval(`window.__copied = []; navigator.clipboard.writeText = async (t) => { window.__copied.push(t); };`);
  const share = async () => {
    await cdp.eval(`document.getElementById("share-url-input").value = ""`);
    await cdp.click("#share-btn");
    return cdp.waitFor(`(() => { const v = document.getElementById("share-url-input").value; return v.includes("#ex=") || v.includes("#v1") ? v : ""; })()`, "the share link");
  };
  await open("#ex=nbody&l=zig&m=asm");
  assert.equal(await share(), `${origin}/#ex=nbody&l=zig&m=asm`);
  await cdp.eval(`(() => {
    const f = document.getElementById("flags-input");
    f.value = "-O0";
    f.dispatchEvent(new Event("input"));
  })()`);
  assert.equal(await share(), `${origin}/#ex=nbody&l=zig&m=asm&f=-O0`);
  const projects = await cdp.eval(`[...document.getElementById("project-select").options].map((o) => o.textContent)`);
  assert.ok(projects.includes("N-Body Simulation"), `an edit saves the preview as a project: ${projects}`);
  assert.ok(projects.length === 2, "the user's project is kept");
  await loadProgram(cdp, "pub fn main() void {}\n");
  assert.equal(await cdp.eval("location.hash"), "", "an edit drops the link from the URL");
  assert.match(await share(), /#v1[zu]=/);

  // The example menu copies an example's link in the current language, or in
  // the example's own when it has no version in it, by button or Ctrl+C.
  await cdp.click("#example-select");
  await cdp.waitFor(`!document.getElementById("example-menu").classList.contains("hidden")`, "example menu open");
  await cdp.eval(`document.querySelector('.example-group-row[data-group-path="Cross-platform"]').click()`);
  await cdp.click('.example-copy-link[data-example-id="nqueens"]');
  await cdp.eval(`document.querySelector('.example-item-row[data-example-id="modula2-modules"]').focus()`);
  await cdp.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "c", code: "KeyC", windowsVirtualKeyCode: 67, modifiers: 2 });
  await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key: "c", code: "KeyC", windowsVirtualKeyCode: 67, modifiers: 2 });
  copied.push(...(await cdp.eval("window.__copied")));
  assert.deepEqual(copied.slice(-2), [`${origin}/#ex=nqueens&l=zig`, `${origin}/#ex=modula2-modules`]);
  assert.equal(await cdp.eval(`document.getElementById("example-menu").classList.contains("hidden")`), false, "copying keeps the menu open");
  await cdp.key("Escape", "Escape", 27);

  // An example from the menu has its link in the address, which follows the
  // language. A reload opens the project again; an edit drops the link.
  const address = () => cdp.eval("location.hash");
  const projectNames = () => cdp.eval(`[...document.getElementById("project-select").options].map((o) => o.textContent)`);
  const reload = async () => {
    await cdp.eval("window.__left = true");
    await cdp.send("Page.reload");
    await cdp.waitFor(`!window.__left && document.getElementById("run-btn")?.disabled === false`, "the page after a reload", 60000);
  };
  await pickExample(cdp, "nqueens");
  await cdp.waitFor(`document.getElementById("example-trigger-text").textContent === "N-Queens (bit masks)"`, "the example from the menu");
  assert.equal(await address(), "#ex=nqueens&l=zig");
  await cdp.eval(`document.querySelector('input[name="lang"][value="hare"]').click()`);
  await cdp.waitFor(`location.hash === "#ex=nqueens&l=hare"`, "the link in the other language");
  const names = await projectNames();
  await cdp.waitFor(`JSON.parse(localStorage.getItem("badc_playground_projects_v4")).projects.some((p) =>
    p.files?.some((f) => f.content === document.getElementById("code-editor").value))`, "the example saved");
  await reload();
  assert.deepEqual([await address(), await projectNames()], ["#ex=nqueens&l=hare", names], "a reload opens no second project");
  assert.equal((await view()).example, "N-Queens (bit masks)");
  assert.equal(await cdp.eval(`document.getElementById("share-bar").classList.contains("hidden")`), true);
  await loadProgram(cdp, "export fn main() void = void;\n");
  assert.equal(await address(), "", "an edit drops the link of the example");
  await cdp.waitFor(`localStorage.getItem("badc_playground_projects_v4").includes("main() void = void")`, "the edit saved");
  await reload();
  assert.equal((await view()).source, "export fn main() void = void;\n");
  // A preview that is saved unchanged keeps the link.
  await open("#ex=nbody&l=fortran");
  await cdp.click("#share-save-project-btn");
  assert.equal(await address(), "#ex=nbody&l=fortran");
  await reload();
  assert.equal(await address(), "#ex=nbody&l=fortran");
  assert.ok(!(await cdp.eval(`document.getElementById("project-select").value`)).startsWith("__"), "the saved project is open");

  // One language's own flags come with its link and with the switch to it,
  // and the example's with the switch back; neither is written in the link.
  const flags = () => cdp.eval(`document.getElementById("flags-input").value`);
  await open("#ex=inline-asm&l=modula2");
  assert.equal(await flags(), "-O -Wall --m2-dialect=gm2-iso");
  for (const [lang, own] of [["c", "-O -Wall"], ["modula2", "-O -Wall --m2-dialect=gm2-iso"]]) {
    await cdp.eval(`document.querySelector('input[name="lang"][value="${lang}"]').click()`);
    await cdp.waitFor(`document.getElementById("flags-input").value === ${q(own)}`, `the flags of ${lang}`);
    assert.equal(await share(), `${origin}/#ex=inline-asm${lang === "c" ? "" : `&l=${lang}`}`);
  }
  cdp.ok(`21. example links: ${opened} example versions open by link and compile; invalid links change nothing; Share and Copy link: ok`);
}

const profile = await mkdtemp(join(tmpdir(), "badc-check-ui-"));
const server = await serveSite();
let browser = null;
try {
  browser = await launchBrowser(profile);
  const cdp = new Cdp(await pageTarget(browser.port));
  await cdp.open();
  await run(cdp, `http://127.0.0.1:${server.address().port}`);
  console.log(process.argv.includes("--example-projects") ? "example project checks passed" : "all playground UI checks passed");
} catch (error) {
  // Report the original failure even if browser cleanup also fails.
  console.error(error);
  process.exitCode = 1;
} finally {
  if (browser) {
    browser.proc.kill();
    await new Promise((resolve) => (browser.proc.exitCode !== null ? resolve() : browser.proc.once("exit", resolve)));
  }
  server.close();
  // Chrome's helpers can still write to Default just after the browser exits.
  await rm(profile, { recursive: true, force: true, maxRetries: 5 });
}
process.exit();
