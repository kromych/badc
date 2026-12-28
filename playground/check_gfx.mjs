// The playground's graphics, run headless: the frames the module encodes
// for <playground.h> -- pixels and textures, 2D drawing, text and transforms,
// lit 3D meshes, shaders and render targets, controls and input -- its
// resource limits and pointer checks, the debugger across pg_frame(), a run
// in site/worker.js, site/gfx.js's renderers over mock contexts, and the
// other languages' bindings.
//   node playground/check_gfx.mjs
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  callExport,
  decodeJson,
  decodeRunReply,
  encodeDebugCmd,
  encodeDebugStart,
  encodeInputSnapshot,
  encodeRunRequest,
} from "./site/protocol.js";
import { ProgramHost } from "./site/program.js";
import { Playground, assertSameRun } from "./engines.mjs";
import { startSiteWorker } from "./worker_thread.mjs";
import {
  Canvas2DRenderer,
  ControlsStrip,
  InputTracker,
  OP,
  PGFX_MAGIC,
  PG_CAP_2D,
  PG_CAP_CONTROLS,
  PG_CAP_WEBGL2,
  SUSP_PRESENT,
  SUSP_WAIT_FRAME,
  WebGL2Renderer,
  mapDomKeyToPgKey,
  parsePgfx as parseSitePgfx,
} from "./site/gfx.js";

const SITE = new URL("./site/", import.meta.url);
const wasmBytes = await readFile(new URL("badc_playground.wasm", SITE));
const wasmModule = await WebAssembly.compile(wasmBytes);

export function parsePgfx(buf) {
  assert.ok(buf.byteLength >= 16, "PGFX frame shorter than header");
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  assert.equal(dv.getUint32(0, true), PGFX_MAGIC, "bad PGFX magic");
  assert.equal(dv.getUint16(4, true), 1, "bad PGFX version");
  const flags = dv.getUint16(6, true);
  const cmdCount = dv.getUint32(8, true);
  const totalBytes = dv.getUint32(12, true);
  assert.equal(totalBytes, buf.byteLength, "PGFX total_bytes mismatch");
  const cmds = [];
  let pos = 16;
  for (let i = 0; i < cmdCount; i++) {
    assert.ok(pos + 8 <= buf.byteLength, `truncated cmd header ${i}`);
    const op = dv.getUint16(pos, true);
    const cflags = dv.getUint16(pos + 2, true);
    const len = dv.getUint32(pos + 4, true);
    pos += 8;
    assert.ok(pos + len <= buf.byteLength, `truncated cmd payload ${i}`);
    const payload = buf.subarray(pos, pos + len);
    pos += len + ((4 - (len & 3)) & 3);
    cmds.push({ op, flags: cflags, payload });
  }
  assert.equal(pos, buf.byteLength, "trailing bytes after PGFX commands");
  return { flags, cmds };
}

let wasm;
const out = { 1: "", 2: "" };
let frames = [];
let decoders = null;
// The runs to repeat under the Wasm engine, with the inputs each was given.
const recorded = [];

function resetCapture() {
  out[1] = out[2] = "";
  frames = [];
  decoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
}

const instance = await WebAssembly.instantiate(wasmModule, {
  env: {
    ...new ProgramHost().moduleImports(),
    host_now_ms: () => performance.now(),
    host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
    host_write: (fd, ptr, len) => {
      const key = fd === 2 ? 2 : 1;
      out[key] += decoders[key].decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
    },
    host_gfx_submit: (ptr, len) => {
      frames.push(new Uint8Array(wasm.memory.buffer, ptr, len).slice());
    },
  },
});
wasm = instance.exports;

function startRun(src, flags = "-Wall -Wextra -Werror", mode = "run") {
  resetCapture();
  return startRequest({ mode, flags, files: [{ name: "main.c", content: src }] });
}

function startRequest({ mode = "run", flags, files }) {
  const request = { target: "linux-x64", flags, binaryKind: "exe", files };
  const req = encodeRunRequest({ mode, ...request, activeFile: files[0].name });
  const { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run_start, req));
  if (mode !== "run" || flags.includes("--track-pointers")) return meta;
  recorded.push({ request, inputs: [], frames });
  return noteRun(meta);
}

function noteRun(meta) {
  Object.assign(recorded.at(-1), { meta, stdout: out[1], stderr: out[2] });
  return meta;
}

function resumeRun(input) {
  const bytes = encodeInputSnapshot(input);
  recorded.at(-1).inputs.push(input);
  return noteRun(decodeRunReply(callExport(wasm, wasm.wasm_run_resume, bytes)).meta);
}

// Runs to the end, continuing each pg_present() as the page does at its next frame.
function runToExit(src, flags) {
  let meta = startRun(src, flags);
  while (meta.ok && meta.suspended && meta.suspend_tag === SUSP_PRESENT) meta = resumeRun({});
  return meta;
}

// 1. Pixel formats (RGBA8, XRGB8, RGB8, R8) + textures + scientific helpers
{
  const src = `
#include <playground.h>
#include <stdio.h>
int main(void) {
    pg_init_ex(128, 96, "pixels", PG_INIT_PIXELATED);
    uint32_t rgba[4] = { PG_PACK_RGBA(255,0,0,255), PG_PACK_RGBA(0,255,0,255),
                         PG_PACK_RGBA(0,0,255,255), pg_colormap_pixel(0.5f, PG_CMAP_VIRIDIS) };
    pg_blit(rgba, 2, 2);
    uint32_t xrgb[2] = { 0x00112233u, 0x00445566u };
    pg_blit_ex(xrgb, 2, 1, 8, PG_PIXFMT_XRGB8, 0, 0, 64, 48, PG_FILTER_LINEAR);
    uint8_t rgb[3] = { 10, 20, 30 };
    int32_t t1 = pg_tex_create(1, 1, PG_PIXFMT_RGB8, PG_FILTER_NEAREST, rgb);
    uint8_t gray[1] = { 128 };
    pg_tex_update(t1, 0, 0, 1, 1, PG_PIXFMT_R8, gray);
    pg_sprite(t1, 0, 0, 1, 1, 0, 0, 16, 16, 0xFFFFFFFFu);
    pg_tex_destroy(t1);
    float ys[4] = { 0.0f, 0.5f, 1.0f, 0.25f };
    pg_plot_axes(8, 20, 100, 60, 0, 3, 0, 1, "Wave", 0x333333FF, 0xAAAAAAFF, 0xFFFFFFFF);
    pg_plot_series(8, 20, 100, 60, NULL, ys, 4, 0, 3, 0, 1, 1.5f, 0x58A6FFFF);
    pg_plot_colorbar(112, 20, 8, 60, PG_CMAP_PLASMA, 0.0f, 1.0f, 0xFFFFFFFF);
    pg_present();
    printf("w=%d h=%d t=%d\\n", pg_width(), pg_height(), t1);
    return 0;
}
`;
  const meta = runToExit(src);
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.exit_code, 0);
  assert.equal(meta.suspended, false);
  assert.equal(meta.gfx_used, true);
  assert.equal(out[1], "w=128 h=96 t=1\n");
  assert.equal(frames.length, 1);
  const f = parsePgfx(frames[0]);
  assert.equal(f.flags, 0);
  const ops = f.cmds.map((c) => c.op);
  assert.ok(ops.includes(OP.INIT));
  assert.ok(ops.includes(OP.BLIT));
  assert.ok(ops.includes(OP.TEX_CREATE));
  assert.ok(ops.includes(OP.TEX_UPDATE));
  assert.ok(ops.includes(OP.SPRITE));
  assert.ok(ops.includes(OP.TEX_DESTROY));
  assert.ok(ops.includes(OP.LINE));
  assert.ok(ops.includes(OP.TEXT));
  // Verify XRGB8 conversion of 0x00112233 -> [0x11, 0x22, 0x33, 0xFF]
  const blits = f.cmds.filter((c) => c.op === OP.BLIT);
  assert.equal(blits.length, 2);
  const xrgbPixels = blits[1].payload.subarray(28);
  assert.deepEqual(Array.from(xrgbPixels), [0x11, 0x22, 0x33, 0xff, 0x44, 0x55, 0x66, 0xff]);
  console.log("1. Pixel formats, textures, colormaps, scientific plots: ok");
}

// 2. 2D drawing, lit 3D meshes, custom shaders and render targets
{
  const src = `
#include <playground.h>
int main(void) {
    pg_init(320, 240, "draw");
    pg_clear(0x10141EFF);
    pg_save();
    pg_translate(10, 20); pg_rotate(0.5f); pg_scale(1.5f, 1.5f);
    pg_blend(PG_BLEND_ADD);
    pg_rect(0, 0, 20, 10, 0xFF0000FF);
    pg_rect_stroke(0, 0, 20, 10, 2.0f, 0x00FF00FF);
    pg_circle(10, 10, 5, 0x0000FFFF);
    pg_circle_stroke(10, 10, 8, 1.5f, 0xFFFFFFFF);
    pg_tri(0, 0, 10, 0, 5, 10, 0xFFFF00FF);
    float pts[6] = { 0, 0, 10, 0, 5, 10 };
    pg_poly(pts, 3, 0xFF00FFFF, 0.0f);
    PgVert2D q[3] = { {0,0,0,0,0xFFFFFFFF}, {10,0,1,0,0xFFFFFFFF}, {0,10,0,1,0xFFFFFFFF} };
    pg_quads_2d(q, 3, 0);
    pg_restore();

    int32_t rt = pg_target_create(128, 128, 1);
    int32_t rt_tex = pg_target_tex(rt);
    pg_target_bind(rt);
    float view[16], proj[16], model[16];
    pg_mat4_look_at(view, 0, 1, 3, 0, 0, 0, 0, 1, 0);
    pg_mat4_perspective(proj, 1.0f, 1.0f, 0.1f, 50.0f);
    pg_mat4_rotate_y(model, 0.7f);
    pg_3d_begin(view, proj);
    pg_3d_clear_depth();
    pg_3d_state(PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT);
    pg_3d_ambient(0.2f, 0.2f, 0.2f);
    pg_3d_light(0, PG_LIGHT_DIR, 1, 1, 1, 1, 1, 1, 1.0f);
    pg_3d_material(0x58A6FFFF, 0.5f, 32.0f, 0);
    PgVert3D verts[3] = {
        { 0, 1, 0, 0, 0, 1, 0.5f, 1, 0xFFFFFFFF },
        { -1, -1, 0, 0, 0, 1, 0, 0, 0xFFFFFFFF },
        { 1, -1, 0, 0, 0, 1, 1, 0, 0xFFFFFFFF }
    };
    uint32_t idx[3] = { 0, 1, 2 };
    int32_t mesh = pg_mesh_create(verts, 3, idx, 3, PG_USAGE_DYNAMIC);
    pg_mesh_update(mesh, verts, 3, idx, 3);
    pg_draw_mesh(mesh, model, PG_PRIM_TRIS);
    pg_draw_verts_3d(verts, 3, NULL, PG_PRIM_LINES);
    pg_3d_end();
    pg_target_bind(0);

    int32_t sh = pg_shader_create(NULL, "#version 300 es\\nprecision highp float; out vec4 c; void main(){c=vec4(1);}");
    pg_shader_use(sh);
    pg_uniform_f1(sh, "u_gain", 1.5f);
    pg_uniform_i(sh, "u_mode", 2);
    pg_uniform_tex(sh, "u_tex", 0, rt_tex);
    pg_draw_fullscreen();
    pg_shader_use(0);
    pg_shader_destroy(sh);
    pg_mesh_destroy(mesh);
    pg_target_destroy(rt);
    return (rt > 0 && rt_tex > 0 && mesh > 0 && sh > 0) ? 0 : 1;
}
`;
  const meta = startRun(src);
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.exit_code, 0);
  // Program did not call pg_present(); exit flush should submit its frame.
  assert.equal(frames.length, 1);
  const f = parsePgfx(frames[0]);
  const ops = new Set(f.cmds.map((c) => c.op));
  for (const required of [
    OP.CLEAR, OP.SAVE, OP.TRANSLATE, OP.ROTATE, OP.SCALE, OP.BLEND,
    OP.RECT, OP.RECT_STROKE, OP.CIRCLE, OP.CIRCLE_STROKE, OP.TRI, OP.POLY, OP.QUADS_2D, OP.RESTORE,
    OP.TARGET_CREATE, OP.TARGET_BIND, OP.BEGIN_3D, OP.CLEAR_DEPTH, OP.STATE_3D, OP.AMBIENT_3D,
    OP.LIGHT_3D, OP.MATERIAL_3D, OP.MESH_CREATE, OP.MESH_UPDATE, OP.DRAW_MESH, OP.DRAW_VERTS_3D,
    OP.END_3D, OP.SHADER_CREATE, OP.SHADER_USE, OP.UNIFORM_F, OP.UNIFORM_I, OP.UNIFORM_TEX,
    OP.DRAW_FULLSCREEN, OP.SHADER_DESTROY, OP.MESH_DESTROY, OP.TARGET_DESTROY,
  ]) {
    assert.ok(ops.has(required), `missing opcode 0x${required.toString(16)}`);
  }
  console.log("2. 2D, 3D, shaders, targets and the flush at exit: ok");
}

// 3. Interactive pg_frame() loop, keyboard/mouse/event input, and declarative controls
{
  const src = `
#include <playground.h>
#include <stdio.h>
int main(void) {
    pg_init(400, 300, "Interactive");
    int f = 0;
    while (pg_frame()) {
        float freq = pg_slider_f("freq", "Freq", 1.0f, 10.0f, 2.5f, 0.5f);
        int32_t n = pg_slider_i("n", "Count", 1, 20, 5);
        int32_t chk = pg_checkbox("grid", "Grid", 1);
        int32_t btn = pg_button("reset", "Reset");
        int32_t sel = pg_select("cmap", "Colormap", "Viridis,Plasma,Turbo", 0);
        float mx = 0, my = 0, dx = 0, dy = 0, wh = 0;
        uint32_t btns = 0;
        pg_mouse(&mx, &my, &btns);
        pg_mouse_delta(&dx, &dy, &wh);
        int ev_count = 0;
        PgEvent ev;
        while (pg_poll_event(&ev)) ev_count++;
        printf("f=%d freq=%.1f n=%d chk=%d btn=%d sel=%d k=%d/%d/%d m=%.0f,%.0f:%u ev=%d dt=%.3f\\n",
               f, freq, n, chk, btn, sel,
               pg_key_down(PG_KEY_SPACE), pg_key_pressed(PG_KEY_SPACE), pg_key_released(PG_KEY_SPACE),
               mx, my, btns, ev_count, pg_dt());
        pg_clear(0x161922FF);
        f++;
    }
    printf("bye=%d\\n", f);
    return 0;
}
`;
  let meta = startRun(src);
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.suspended, true);
  assert.equal(frames.length, 1);
  assert.equal(parsePgfx(frames[0]).flags, 1);

  // Frame 0 -> press SPACE, move mouse, send event, update controls + click button
  meta = resumeRun({
    width: 400, height: 300, dt: 0.016, time: 0.016,
    mouseX: 120, mouseY: 80, mouseButtons: 1,
    keysDown: [32],
    events: [{ type: 1, code: 32, mods: 0, codepoint: 32, x: 0, y: 0, dx: 0, dy: 0 }],
    controls: [
      { id: "freq", kind: 0, value: 7.5 },
      { id: "n", kind: 1, value: 12 },
      { id: "grid", kind: 2, value: 0 },
      { id: "reset", kind: 3, value: 1 },
      { id: "cmap", kind: 4, value: 2 },
    ],
  });
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.suspended, true);
  assert.equal(frames.length, 2);
  // Frame 1 emitted OP_CONTROL_SPEC for all 5 controls on first registration
  const specs = parsePgfx(frames[1]).cmds.filter((c) => c.op === OP.CONTROL_SPEC);
  assert.equal(specs.length, 5);

  // Frame 1 -> release SPACE, button should NOT stay latched
  meta = resumeRun({
    width: 400, height: 300, dt: 0.020, time: 0.036,
    mouseX: 125, mouseY: 85, mouseButtons: 0,
    keysDown: [],
    controls: [],
  });
  assert.equal(meta.ok, true);
  assert.equal(meta.suspended, true);

  // Frame 2 -> request graceful stop (pg_frame returns 0)
  meta = resumeRun({ stop: true });
  assert.equal(meta.ok, true);
  assert.equal(meta.suspended, false);
  assert.equal(meta.exit_code, 0);
  const lines = out[1].trim().split("\n");
  assert.equal(lines[0], "f=0 freq=7.5 n=12 chk=0 btn=1 sel=2 k=1/1/0 m=120,80:1 ev=1 dt=0.016");
  assert.equal(lines[1], "f=1 freq=7.5 n=12 chk=0 btn=0 sel=2 k=0/0/1 m=125,85:0 ev=0 dt=0.020");
  assert.equal(lines[2], "bye=2");
  console.log("3. Interactive pg_frame, input transitions, events, controls, graceful stop: ok");
}

// 4. --track-pointers catches freed framebuffer pointer passed to pg_blit
{
  const src = `
#include <playground.h>
#include <stdlib.h>
int main(void) {
    uint32_t *fb = malloc(16);
    free(fb);
    pg_blit(fb, 2, 2);
    return 0;
}
`;
  const meta = startRun(src, "--track-pointers");
  assert.equal(meta.ok, false);
  assert.match(meta.error, /use-after-free/);
  console.log("4. --track-pointers enforces guest buffer safety in pg_blit: ok");
}

// 5. Passive modes (-S, -E, check) compile cleanly with <playground.h>
{
  const src = `
#include <playground.h>
int main(void) {
    pg_init(320, 240, "AsmCheck");
    pg_clear(0x112233FF);
    pg_present();
    return 0;
}
`;
  for (const mode of ["check", "asm", "ssa", "pp"]) {
    const meta = startRun(src, "-O -Wall -Wextra -Werror", mode);
    assert.equal(meta.ok, true, `${mode} failed: ${meta.error}`);
  }
  console.log("5. Passive modes (check, asm, ssa, pp) with <playground.h>: ok");
}

// 6. Debugger stepping & breakpoints across pg_frame()
{
  const src = `\
#include <playground.h>
int main(void) {
    pg_init(64, 64, "Dbg");
    int n = 0;
    while (pg_frame()) {
        pg_clear(0x000000FF);
        n += 1;
    }
    return n;
}
`;
  resetCapture();
  const ready = decodeJson(callExport(wasm, wasm.wasm_debug_start, encodeDebugStart({
    target: "linux-x64",
    flags: "-Wall",
    files: [{ name: "main.c", content: src }],
  })));
  assert.equal(ready.ok, true, ready.error);

  let st = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd({
    op: "begin",
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 7 }],
  })));
  assert.equal(st.ok, true, st.error);
  assert.equal(st.status, "host_suspended");
  assert.equal(frames.length, 1);

  st = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd({
    op: "resume_frame",
    input: { dt: 0.016 },
  })));
  assert.equal(st.status, "paused");
  assert.equal(st.reason, "breakpoint");
  assert.equal(st.location.line, 7);

  st = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd({ op: "continue" })));
  assert.equal(st.status, "host_suspended");
  assert.equal(frames.length, 2);

  st = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd({
    op: "resume_frame",
    input: { stop: true },
  })));
  assert.equal(st.status, "exited");
  assert.equal(st.exit_code, 1);
  console.log("6. Debugger breakpoints & resume_frame across pg_frame(): ok");
}

// 7. site/worker.js worker-thread interactive graphics round-trip
{
  const worker = startSiteWorker();
  const msgs = [];
  let waiter = null;
  worker.on("message", (m) => {
    msgs.push(m);
    if (waiter) {
      const fn = waiter;
      waiter = null;
      fn();
    }
  });
  worker.on("error", (err) => {
    msgs.push({ type: "thread_error", err });
    if (waiter) {
      const fn = waiter;
      waiter = null;
      fn();
    }
  });
  async function nextMsg(pred, what, ms = 10000) {
    const deadline = Date.now() + ms;
    for (;;) {
      const terr = msgs.find((m) => m.type === "thread_error");
      if (terr) throw terr.err;
      const err = msgs.find((m) => m.type === "error");
      if (err) throw new Error(`worker error: ${err.message}`);
      const idx = msgs.findIndex(pred);
      if (idx >= 0) return msgs.splice(idx, 1)[0];
      const left = deadline - Date.now();
      if (left <= 0) {
        throw new Error(`timed out waiting for ${what}; queued=${JSON.stringify(msgs.map((m) => m.type))}`);
      }
      await new Promise((r) => {
        const t = setTimeout(r, left);
        waiter = () => { clearTimeout(t); r(); };
      });
      waiter = null;
    }
  }
  await nextMsg((m) => m.type === "loaded", "loaded");
  worker.postMessage({ type: "init", module: wasmModule });
  await nextMsg((m) => m.type === "ready", "ready");
  const src = `
#include <playground.h>
int main(void) {
    pg_init(160, 120, "Worker");
    int frames = 0;
    while (pg_frame()) {
        pg_clear(0x223344FF);
        frames++;
    }
    return frames;
}
`;
  worker.postMessage({
    type: "run",
    id: 1,
    mode: "run",
    target: "linux-x64",
    flags: "-Wall",
    binaryKind: "exe",
    activeFile: "main.c",
    files: [{ name: "main.c", content: src }],
  });
  const f0 = await nextMsg((m) => m.type === "gfx_frame", "gfx_frame 0");
  assert.equal(parsePgfx(new Uint8Array(f0.cmdBuf)).cmds[0].op, OP.INIT);
  await nextMsg((m) => m.type === "run_suspended", "run_suspended 0");
  worker.postMessage({ type: "gfx_tick", id: 1, input: { dt: 0.016 } });
  await nextMsg((m) => m.type === "gfx_frame", "gfx_frame 1");
  await nextMsg((m) => m.type === "run_suspended", "run_suspended 1");
  worker.postMessage({ type: "gfx_tick", id: 1, input: { stop: true } });
  const res = await nextMsg((m) => m.type === "result", "result");
  assert.equal(res.meta.ok, true);
  assert.equal(res.meta.exit_code, 1);
  await worker.terminate();
  console.log("7. site/worker.js worker-thread interactive graphics session: ok");
}

// 8. Adversarial edge cases: NaN control bounds, NaN colormaps, target-owned tex destroy, OOB tex update, resource caps
{
  const src = `
#include <playground.h>
int main(void) {
    pg_init(64, 64, "Adv");
    float z = 0.0f;
    float nan_v = z / z;
    float s = pg_slider_f("nan", "NaN", nan_v, nan_v, nan_v, nan_v);
    if (!(s == s)) return 1;
    uint32_t c1 = pg_colormap(nan_v, PG_CMAP_VIRIDIS);
    uint32_t c2 = pg_hsv(nan_v, nan_v, nan_v, nan_v);
    if (c1 == 0 || c2 != 0x00000000u) return 2;

    int32_t rt = pg_target_create(16, 16, 0);
    int32_t rtex = pg_target_tex(rt);
    pg_tex_destroy(rtex); // must be ignored (owned by target)
    if (pg_target_tex(rt) != rtex) return 3;

    uint32_t px[4] = { 0, 0, 0, 0 };
    int32_t t = pg_tex_create(2, 2, PG_PIXFMT_RGBA8, PG_FILTER_NEAREST, px);
    pg_tex_update(t, 1, 1, 2, 2, PG_PIXFMT_RGBA8, px); // OOB sub-rect -> ignored cleanly
    if (pg_shader_create(NULL, NULL) != 0) return 4;
    for (int i = 0; i < 70; i++) {
        int32_t sh = pg_shader_create(NULL, "#version 300 es\\nprecision highp float; out vec4 c; void main(){c=vec4(1);}");
        if (i < 64 && sh == 0) return 5;
        if (i >= 64 && sh != 0) return 6;
    }
    pg_target_destroy(rt);
    pg_tex_destroy(t);
    pg_present();
    return 0;
}
`;
  const meta = runToExit(src, "-Wall");
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.exit_code, 0);
  console.log("8. Adversarial NaN bounds, target-tex protection, OOB sub-rect, shader cap: ok");
}

// 9. site/gfx.js WebGL2Renderer end-to-end execution on real compiled PGFX frames
{
  function makeMockWebGL2(opts = {}) {
    let nextObj = 1;
    const live = { tex: new Set(), buf: new Set(), vao: new Set(), prog: new Set(), fbo: new Set(), rbo: new Set() };
    const calls = { drawArrays: [], drawElements: [], texImage2D: 0, texSubImage2D: 0, swizzledColors: null };
    const gl = {
      VERTEX_SHADER: 0x8b31, FRAGMENT_SHADER: 0x8b30, COMPILE_STATUS: 0x8b81, LINK_STATUS: 0x8b82,
      ARRAY_BUFFER: 0x8892, ELEMENT_ARRAY_BUFFER: 0x8893, STATIC_DRAW: 0x88e4, DYNAMIC_DRAW: 0x88e8, STREAM_DRAW: 0x88e0,
      FLOAT: 0x1406, UNSIGNED_BYTE: 0x1401, UNSIGNED_INT: 0x1405,
      TEXTURE_2D: 0x0de1, TEXTURE0: 0x84c0, RGBA: 0x1908, NEAREST: 0x2600, LINEAR: 0x2601, CLAMP_TO_EDGE: 0x812f,
      TEXTURE_MIN_FILTER: 0x2801, TEXTURE_MAG_FILTER: 0x2800, TEXTURE_WRAP_S: 0x2802, TEXTURE_WRAP_T: 0x2803,
      UNPACK_ALIGNMENT: 0x0cf5,
      BLEND: 0x0be2, SRC_ALPHA: 0x0302, ONE_MINUS_SRC_ALPHA: 0x0303, ONE: 1, DST_COLOR: 0x0306,
      DEPTH_TEST: 0x0b71, LEQUAL: 0x0203, CULL_FACE: 0x0b44, BACK: 0x0405, FRONT: 0x0404, SCISSOR_TEST: 0x0c11,
      COLOR_BUFFER_BIT: 0x4000, DEPTH_BUFFER_BIT: 0x0100,
      TRIANGLES: 4, LINES: 1, POINTS: 0,
      FRAMEBUFFER: 0x8d40, RENDERBUFFER: 0x8d41, COLOR_ATTACHMENT0: 0x8ce0, DEPTH_ATTACHMENT: 0x8d00, DEPTH_COMPONENT16: 0x81a5,
      createShader(t) { return { id: nextObj++, t, src: "" }; },
      shaderSource(s, src) { s.src = src; },
      compileShader(s) { s.ok = !(opts.failFrag && s.src.includes("BAD_SHADER")); },
      getShaderParameter(s, p) { return p === gl.COMPILE_STATUS ? s.ok : true; },
      getShaderInfoLog() { return "syntax error: BAD_SHADER"; },
      deleteShader() {},
      createProgram() { const p = { id: nextObj++ }; live.prog.add(p.id); return p; },
      attachShader() {},
      linkProgram(p) { p.ok = true; },
      getProgramParameter(p, k) { return k === gl.LINK_STATUS ? p.ok : true; },
      getProgramInfoLog() { return ""; },
      deleteProgram(p) { live.prog.delete(p.id); },
      useProgram() {},
      getUniformLocation(_p, name) { return { name }; },
      uniform1f() {}, uniform2f() {}, uniform3f() {}, uniform4f() {}, uniform1i() {},
      uniform1iv() {}, uniform1fv() {}, uniform2fv() {}, uniform3fv() {}, uniform4fv() {},
      uniformMatrix3fv() {}, uniformMatrix4fv() {},
      createVertexArray() { const v = { id: nextObj++ }; live.vao.add(v.id); return v; },
      deleteVertexArray(v) { live.vao.delete(v.id); },
      bindVertexArray() {},
      createBuffer() { const b = { id: nextObj++ }; live.buf.add(b.id); return b; },
      deleteBuffer(b) { live.buf.delete(b.id); },
      bindBuffer() {},
      bufferData(target, data) {
        if (target === gl.ARRAY_BUFFER && data instanceof Uint8Array && data.byteLength === 108) {
          calls.swizzledColors = [data[32], data[33], data[34], data[35]];
        }
      },
      bufferSubData() {},
      enableVertexAttribArray() {},
      vertexAttribPointer() {},
      createTexture() { const t = { id: nextObj++ }; live.tex.add(t.id); return t; },
      deleteTexture(t) { live.tex.delete(t.id); },
      activeTexture() {},
      bindTexture() {},
      texParameteri() {},
      pixelStorei() {},
      texImage2D() { calls.texImage2D++; },
      texSubImage2D() { calls.texSubImage2D++; },
      createFramebuffer() { const f = { id: nextObj++ }; live.fbo.add(f.id); return f; },
      deleteFramebuffer(f) { live.fbo.delete(f.id); },
      bindFramebuffer() {},
      framebufferTexture2D() {},
      createRenderbuffer() { const r = { id: nextObj++ }; live.rbo.add(r.id); return r; },
      deleteRenderbuffer(r) { live.rbo.delete(r.id); },
      bindRenderbuffer() {},
      renderbufferStorage() {},
      framebufferRenderbuffer() {},
      enable() {}, disable() {}, blendFunc() {}, depthFunc() {}, depthMask() {}, cullFace() {},
      viewport() {}, scissor() {}, clearColor() {}, clear() {},
      drawArrays(mode, first, count) { calls.drawArrays.push({ mode, first, count }); },
      drawElements(mode, count) { calls.drawElements.push({ mode, count }); },
    };
    return { gl, live, calls };
  }

  const src = `
#include <playground.h>
int main(void) {
    pg_init(256, 192, "GL2Mock");
    pg_clear(PG_RGB(10, 20, 30));
    uint32_t px[4] = { PG_PACK_RGBA(255, 0, 0, 255), 0, 0, 0 };
    pg_blit(px, 2, 2);
    int32_t tex = pg_tex_create(2, 2, PG_PIXFMT_RGBA8, PG_FILTER_LINEAR, px);
    pg_tex_update(tex, 0, 0, 1, 1, PG_PIXFMT_RGBA8, px);
    pg_save();
    pg_translate(10.0f, 10.0f);
    pg_rotate(0.25f);
    pg_scale(1.5f, 1.5f);
    pg_clip(0, 0, 200, 150);
    pg_blend(PG_BLEND_ADD);
    pg_rect(0, 0, 20, 10, PG_RGB(255, 0, 0));
    pg_rect_stroke(2, 2, 16, 8, 2.0f, PG_RGB(0, 255, 0));
    pg_circle(30, 30, 12, PG_RGB(0, 0, 255));
    pg_circle_stroke(30, 30, 16, 2.0f, PG_RGB(255, 255, 0));
    pg_line(0, 0, 40, 20, 2.0f, PG_RGB(255, 255, 255));
    pg_tri(0, 0, 10, 0, 5, 10, PG_RGB(128, 128, 255));
    /* Concave arrowhead polygon to exercise ear clipping */
    float arrow[8] = { 0, 0, 30, 15, 0, 30, 10, 15 };
    pg_poly(arrow, 4, PG_RGB(200, 100, 50), 0.0f);
    pg_poly(arrow, 4, PG_RGB(255, 255, 255), 1.5f);
    PgVert2D q[4] = {
        {0, 0, 0, 0, PG_RGB(255, 255, 255)}, {10, 0, 1, 0, PG_RGB(255, 255, 255)},
        {10, 10, 1, 1, PG_RGB(255, 255, 255)}, {0, 10, 0, 1, PG_RGB(255, 255, 255)},
    };
    pg_quads_2d(q, 4, tex);
    pg_sprite(tex, 0, 0, 2, 2, 4, 4, 16, 16, PG_RGB(255, 255, 255));
    pg_unclip();
    pg_restore();

    float view[16], proj[16], model[16];
    pg_mat4_look_at(view, 0, 0, 4, 0, 0, 0, 0, 1, 0);
    pg_mat4_perspective(proj, 1.0f, 256.0f / 192.0f, 0.1f, 50.0f);
    pg_mat4_identity(model);
    pg_3d_begin(view, proj);
    pg_3d_state(PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT | PG_3D_WIREFRAME);
    pg_3d_ambient(0.2f, 0.2f, 0.2f);
    pg_3d_light(0, PG_LIGHT_DIR, -1, -1, -1, 1, 1, 1, 1.0f);
    pg_3d_material(PG_RGB(255, 255, 255), 0.5f, 32.0f, tex);
    PgVert3D tri3[3] = {
        {0, 0, 0, 0, 0, 1, 0, 0, 0x11223344u},
        {1, 0, 0, 0, 0, 1, 1, 0, 0x11223344u},
        {0, 1, 0, 0, 0, 1, 0, 1, 0x11223344u},
    };
    uint32_t idx[3] = { 0, 1, 2 };
    int32_t mesh = pg_mesh_create(tri3, 3, idx, 3, PG_USAGE_DYNAMIC);
    pg_draw_mesh(mesh, model, PG_PRIM_TRIS);
    pg_mesh_update(mesh, tri3, 3, idx, 3);
    pg_draw_verts_3d(tri3, 3, model, PG_PRIM_TRIS);
    pg_3d_end();

    int32_t rt = pg_target_create(64, 64, 1);
    pg_target_bind(rt);
    int32_t sh = pg_shader_create(NULL, "#version 300 es\\nprecision highp float; out vec4 c; void main(){c=vec4(1);}");
    int32_t bad = pg_shader_create(NULL, "BAD_SHADER");
    float uval = 0.5f;
    pg_uniform_f(sh, "u_k", &uval, 1);
    pg_uniform_i(sh, "u_n", 2);
    pg_uniform_tex(sh, "u_t", 0, pg_target_tex(rt));
    pg_shader_use(sh);
    pg_draw_fullscreen();
    pg_shader_use(0);
    pg_target_bind(0);
    (void)pg_slider_f("k", "K", 0.0f, 1.0f, 0.5f, 0.1f);
    pg_shader_destroy(sh);
    pg_shader_destroy(bad);
    pg_target_destroy(rt);
    pg_mesh_destroy(mesh);
    pg_tex_destroy(tex);
    pg_present();
    return 0;
}
`;
  const meta = runToExit(src, "-Wall");
  assert.equal(meta.ok, true, meta.error);
  assert.equal(frames.length, 1);
  const parsed = parseSitePgfx(frames[0]);
  assert.ok(parsed.commands.length >= 30);

  const canvas = { width: 0, height: 0 };
  const { gl, live, calls } = makeMockWebGL2({ failFrag: true });
  const errors = [];
  const specs = [];
  let initInfo = null;
  const renderer = new WebGL2Renderer(canvas, gl, {
    onInit: (info) => { initInfo = info; },
    onControlSpec: (spec) => { specs.push(spec); },
    onError: (msg) => { errors.push(msg); },
  });
  assert.equal(renderer.caps, PG_CAP_2D | PG_CAP_WEBGL2 | PG_CAP_CONTROLS);
  renderer.executeFrame(frames[0]);
  assert.deepEqual(initInfo, { width: 256, height: 192, flags: 0, title: "GL2Mock" });
  assert.equal(canvas.width, 256);
  assert.equal(canvas.height, 192);
  // Color 0x11223344 must be swizzled from LE [0x44, 0x33, 0x22, 0x11] -> RGBA [0x11, 0x22, 0x33, 0x44]
  assert.deepEqual(calls.swizzledColors, [0x11, 0x22, 0x33, 0x44]);
  // Wireframe triangle must expand 3 indices -> 6 line indices drawn with gl.LINES
  assert.ok(calls.drawElements.some((d) => d.mode === gl.LINES && d.count === 6));
  // Fullscreen shader draw emits 3 vertices
  assert.ok(calls.drawArrays.some((d) => d.mode === gl.TRIANGLES && d.count === 3));
  // Bad shader reported error via onError
  assert.ok(errors.some((e) => e.includes("BAD_SHADER")));
  // Control spec decoded cleanly
  assert.equal(specs.length, 1);
  assert.equal(specs[0].id, "k");
  assert.equal(specs[0].label, "K");
  // Truncated BLIT command must not throw
  const badBlit = new Uint8Array(16 + 8 + 28);
  const bdv = new DataView(badBlit.buffer);
  bdv.setUint32(0, PGFX_MAGIC, true);
  bdv.setUint16(4, 1, true);
  bdv.setUint32(8, 1, true);
  bdv.setUint32(12, badBlit.length, true);
  bdv.setUint16(16, OP.BLIT, true);
  bdv.setUint32(20, 28, true);
  bdv.setInt32(24, 64, true);
  bdv.setInt32(28, 64, true);
  renderer.executeFrame(badBlit);
  // Destroy + dispose leaves zero leaked GL objects
  renderer.resetSession();
  renderer.dispose();
  assert.equal(live.tex.size, 0);
  assert.equal(live.buf.size, 0);
  assert.equal(live.vao.size, 0);
  assert.equal(live.prog.size, 0);
  assert.equal(live.fbo.size, 0);
  assert.equal(live.rbo.size, 0);
  console.log("9. site/gfx.js WebGL2Renderer (pixels, 2D, 3D, shaders, wireframe, color swizzle, cleanup): ok");
}

// 10. site/gfx.js Canvas2DRenderer fallback, key mapping, and ControlsStrip
{
  const ops = [];
  const ctx = {
    fillStyle: "", strokeStyle: "", lineWidth: 1, font: "", textBaseline: "", globalCompositeOperation: "source-over",
    save() { ops.push("save"); }, restore() { ops.push("restore"); }, setTransform() {},
    translate() {}, rotate() {}, scale() {}, beginPath() {}, closePath() {},
    rect() {}, clip() {}, moveTo() {}, lineTo() {}, arc() {},
    fill() { ops.push("fill"); }, stroke() { ops.push("stroke"); },
    fillRect() { ops.push("fillRect"); }, strokeRect() { ops.push("strokeRect"); },
    clearRect() {}, fillText(t) { ops.push(`text:${t}`); },
  };
  const canvas = { width: 0, height: 0 };
  const warnings = [];
  const c2d = new Canvas2DRenderer(canvas, ctx, { onError: (m) => warnings.push(m) });
  assert.equal(c2d.caps, PG_CAP_2D | PG_CAP_CONTROLS);
  const src = `
#include <playground.h>
int main(void) {
    pg_init(120, 80, "C2D");
    pg_clear(PG_RGB(0, 0, 0));
    pg_rect(1, 2, 10, 10, PG_RGB(255, 0, 0));
    pg_circle(20, 20, 5, PG_RGB(0, 255, 0));
    pg_text(4, 4, 12.0f, PG_RGB(255, 255, 255), "Hi");
    pg_3d_begin(NULL, NULL);
    pg_3d_end();
    pg_present();
    return 0;
}
`;
  const meta = runToExit(src, "-Wall");
  assert.equal(meta.ok, true, meta.error);
  c2d.executeFrame(frames[0]);
  assert.equal(canvas.width, 120);
  assert.ok(ops.includes("fillRect"));
  assert.ok(ops.includes("fill"));
  assert.ok(ops.includes("text:Hi"));
  assert.equal(warnings.length, 1);

  assert.equal(mapDomKeyToPgKey("KeyA", "a"), 65);
  assert.equal(mapDomKeyToPgKey("Digit9", "9"), 57);
  assert.equal(mapDomKeyToPgKey("Space", " "), 32);
  assert.equal(mapDomKeyToPgKey("ArrowUp", "ArrowUp"), 262);
  assert.equal(mapDomKeyToPgKey("Escape", "Escape"), 256);
  assert.equal(mapDomKeyToPgKey("F12", "F12"), 301);

  const strip = new ControlsStrip(null);
  strip.registerSpec({ id: "speed", kind: 0, minV: 0, maxV: 5, value: 1.5, step: 0.1, label: "Speed", opts: "" });
  strip.registerSpec({ id: "go", kind: 3, minV: 0, maxV: 1, value: 0, step: 1, label: "Go", opts: "" });
  strip.pendingClicks.add("go");
  const u1 = strip.drainUpdates();
  assert.equal(u1.length, 2);
  const u2 = strip.drainUpdates();
  assert.equal(u2.length, 1); // button click consumed once
  console.log("10. site/gfx.js Canvas2DRenderer fallback, key mapping, and ControlsStrip: ok");
}

// 11. Truncated frames, drawing before pg_init, the Canvas2D clip and save stack,
// a control whose kind changes, and Escape releasing the canvas
{
  const src = `
#include <playground.h>
int main(void) {
  pg_translate(12.0f, 16.0f);
  pg_save();
  pg_clip(0.0f, 0.0f, 50.0f, 50.0f);
  pg_rect(0.0f, 0.0f, 20.0f, 20.0f, PG_RGB(255, 0, 0));
  pg_restore();
  pg_unclip();
  pg_restore(); /* unbalanced extra restore -> must be ignored safely */
  pg_present();
  return 0;
}
`;
  const meta = runToExit(src, "-Wall");
  assert.equal(meta.ok, true, meta.error);
  assert.equal(frames.length, 1);
  const parsed = parsePgfx(frames[0]);
  assert.equal(parsed.cmds[0].op, OP.INIT, "OP.INIT must precede OP.TRANSLATE on implicit init");
  assert.equal(parsed.cmds[1].op, OP.TRANSLATE);

  // Canvas2DRenderer must keep save/restore strictly balanced across save+clip+restore+unclip+extra-restore
  let depth = 0;
  let minDepth = 0;
  const ctx2d = {
    fillStyle: "", strokeStyle: "", lineWidth: 1, font: "", textBaseline: "", globalCompositeOperation: "source-over",
    save() { depth++; },
    restore() { depth--; if (depth < minDepth) minDepth = depth; },
    setTransform() {}, translate() {}, rotate() {}, scale() {},
    beginPath() {}, closePath() {}, rect() {}, clip() {},
    moveTo() {}, lineTo() {}, arc() {}, fill() {}, stroke() {},
    fillRect() {}, strokeRect() {}, clearRect() {}, fillText() {},
  };
  const c2d = new Canvas2DRenderer({ width: 0, height: 0 }, ctx2d);
  c2d.executeFrame(frames[0]);
  assert.equal(depth, 0, `Canvas2D save/restore unbalanced: depth=${depth}`);
  assert.equal(minDepth, 0, `Canvas2D over-restored: minDepth=${minDepth}`);

  // Truncated payload fuzzing across every single PGFX opcode for both WebGL2Renderer & Canvas2DRenderer
  const buildTruncFrame = (op, payloadLen) => {
    const padded = (payloadLen + 3) & ~3;
    const buf = new Uint8Array(16 + 8 + padded);
    const dv = new DataView(buf.buffer);
    dv.setUint32(0, PGFX_MAGIC, true);
    dv.setUint16(4, 1, true);
    dv.setUint32(8, 1, true);
    dv.setUint32(12, buf.length, true);
    dv.setUint16(16, op, true);
    dv.setUint32(20, payloadLen, true);
    return buf;
  };
  const mockGlCanvas = { width: 64, height: 64 };
  const noop = () => {};
  let objId = 1;
  const stubGl = new Proxy({}, {
    get(_t, prop) {
      if (typeof prop === "string" && prop === prop.toUpperCase()) return 1;
      if (prop.startsWith("create")) return () => ({ id: objId++ });
      if (prop === "getShaderParameter" || prop === "getProgramParameter") return () => true;
      if (prop === "getUniformLocation") return () => ({ loc: 1 });
      return noop;
    },
  });
  const glr = new WebGL2Renderer(mockGlCanvas, stubGl);
  for (const op of Object.values(OP)) {
    for (const truncLen of [0, 4, 8]) {
      const fbuf = buildTruncFrame(op, truncLen);
      glr.executeFrame(fbuf);
      c2d.executeFrame(fbuf);
    }
  }
  glr.dispose();

  // ControlsStrip replaces an existing control when its kind changes
  const strip = new ControlsStrip(null);
  strip.registerSpec({ id: "x", kind: 0, minV: 0, maxV: 1, value: 0.5, step: 0.1, label: "X", opts: "" });
  strip.registerSpec({ id: "x", kind: 2, minV: 0, maxV: 1, value: 1, step: 1, label: "X", opts: "" });
  assert.equal(strip.items.get("x").kind, 2);
  assert.equal(strip.items.get("x").value, 1);

  // InputTracker Escape releases focus without sticking key 256 in keysDown
  let blurred = false;
  const fakeCanvas = {
    width: 100, height: 100,
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 100, height: 100 }),
    blur() { blurred = true; tracker.onBlur(); },
    focus() {},
    addEventListener() {},
    removeEventListener() {},
  };
  const tracker = new InputTracker(fakeCanvas);
  tracker.onKeyDown({ code: "Escape", key: "Escape", preventDefault() {} });
  assert.equal(blurred, true);
  assert.equal(tracker.keysDown.has(256), false, "Escape must not latch in keysDown after blur");
  assert.equal(tracker.events.length, 1);
  assert.equal(tracker.events[0].code, 256);

  console.log("11. Adversarial PGFX truncation fuzz, implicit init, C2D stack, controls, Escape blur: ok");
}


// 12. The bindings of Modula-2, Hare, C3, Zig, Fortran, and Rust compile and draw frames
{
  const langs = [
    {
      name: "Modula-2",
      file: "Demo.mod",
      src: `MODULE Demo;
FROM Playground IMPORT pg_init, pg_frame, pg_clear, pg_rect, pg_text, pg_slider_f;
VAR s: REAL;
BEGIN
  IF pg_init(160, 120, "M2") # 0 THEN
    WHILE pg_frame() # 0 DO
      s := pg_slider_f("s", "Scale", 0.5, 2.0, 1.0, 0.1);
      pg_clear(101420FFH);
      pg_rect(4.0, 4.0, 32.0 * s, 24.0, 4C8DFFFFH);
      pg_text(8.0, 8.0, 12.0, 0FFFFFFFFH, "M2");
    END;
  END;
END Demo.
`,
    },
    {
      name: "Hare",
      file: "main.ha",
      src: `use playground;
fn cstr(s: str) *const u8 = *(&s: **const u8);
export fn main() void = {
	playground::init(160, 120, cstr("Hare\\0"));
	for (playground::frame() != 0) {
		const s = playground::slider_f(cstr("s\\0"), cstr("Scale\\0"), 0.5f32, 2.0f32, 1.0f32, 0.1f32);
		playground::clear(0x101420FFu32);
		playground::circle(80.0f32, 60.0f32, 20.0f32 * s, 0x36C98CFFu32);
		playground::text(8.0f32, 8.0f32, 12.0f32, 0xFFFFFFFFu32, cstr("Hare\\0"));
	};
};
`,
    },
    {
      name: "C3",
      file: "main.c3",
      src: `module demo;
import playground;
fn int main() {
    playground::init(160, 120, "C3");
    while (playground::frame() != 0) {
        float s = playground::slider_f("s", "Scale", 0.5f, 2.0f, 1.0f, 0.1f);
        playground::clear(playground::rgb(16, 20, 32));
        playground::rect(10.0f, 10.0f, 40.0f * s, 30.0f, playground::colormap(0.75f, playground::CMAP_VIRIDIS));
        playground::text(8.0f, 8.0f, 12.0f, playground::rgb(255, 255, 255), "C3");
    }
    return 0;
}
`,
    },
    {
      name: "Zig",
      file: "main.zig",
      src: `const pg = @import("playground");
pub fn main() void {
    _ = pg.init(160, 120, "Zig");
    while (pg.frame()) {
        const s = pg.pg_slider_f("s", "Scale", 0.5, 2.0, 1.0, 0.1);
        pg.clear(pg.rgb(16, 20, 32));
        pg.circle(80.0, 60.0, 20.0 * s, pg.colormap(0.6, pg.CMAP_PLASMA));
        pg.text(8.0, 8.0, 12.0, pg.rgb(255, 255, 255), "Zig");
    }
}
`,
    },
    {
      name: "Fortran",
      file: "main.f90",
      src: `program demo
  use playground
  implicit none
  integer(c_int32_t) :: ok
  real(c_float) :: s
  real(c_float) :: tri(6) = [10.0, 10.0, 50.0, 10.0, 30.0, 40.0]
  type(pg_event) :: ev
  ok = pg_init(160, 120, 'Fortran')
  do while (pg_frame() /= 0)
    do while (pg_poll_event(ev) /= 0)
      if (ev%kind == PG_EVT_KEY_DOWN .and. iand(ev%mods, PG_MOD_SHIFT) /= 0) ok = 0
    end do
    if (pg_key_released(PG_KEY_F1) /= 0) ok = 0
    call pg_poly(tri, 3, pg_rgb(200, 80, 40), 0.0)
    s = pg_slider_f('s', 'Scale', 0.5, 2.0, 1.0, 0.1)
    call pg_clear(pg_rgb(16, 20, 32))
    call pg_rect(10.0, 10.0, 40.0 * s, 30.0, pg_colormap(0.5, PG_CMAP_TURBO))
    call pg_text(8.0, 8.0, 12.0, pg_rgb(255, 255, 255), 'Fortran')
  end do
end program demo
`,
    },
    {
      name: "Rust",
      file: "main.rs",
      src: `use playground::{self as pg, Color, Colormap};
fn main() {
    assert!(pg::init(160, 120, "Rust"));
    while pg::frame() {
        let s = pg::slider("s", "Scale", 0.5..=2.0, 1.0, 0.1);
        pg::clear(Color::rgb(16, 20, 32));
        pg::circle(80.0, 60.0, 20.0 * s, Colormap::Plasma.color(0.6));
        pg::polygon(&[[10.0, 10.0], [50.0, 10.0], [30.0, 40.0]], Color::rgb(200, 80, 40));
        pg::text(8.0, 8.0, 12.0, Color::rgb(255, 255, 255), "Rust");
    }
}
`,
    },
  ];
  for (const l of langs) {
    resetCapture();
    const m0 = startRequest({ flags: "-O", files: [{ name: l.file, content: l.src }] });
    assert.equal(m0.ok, true, `${l.name} start failed: ${m0.error}`);
    assert.equal(m0.suspended, true, `${l.name} expected suspend`);
    const m1 = resumeRun({ dt: 0.016, time: 0.016 });
    assert.equal(m1.ok, true, `${l.name} frame 1 failed: ${m1.error}`);
    assert.equal(m1.suspended, true);
    const m2 = resumeRun({ stop: true, dt: 0.016, time: 0.032 });
    assert.equal(m2.ok, true, `${l.name} stop failed: ${m2.error}`);
    assert.equal(m2.exit_code, 0, `${l.name} exit code`);
    assert.ok(frames.length >= 2, `${l.name} expected >= 2 frames`);
    const parsed0 = parsePgfx(frames[0]);
    const parsed1 = parsePgfx(frames[1]);
    assert.equal(parsed0.cmds[0].op, OP.INIT, `${l.name} INIT`);
    assert.ok(parsed1.cmds.some((c) => c.op === OP.CONTROL_SPEC), `${l.name} CONTROL_SPEC`);
    assert.ok(parsed1.cmds.some((c) => c.op === OP.CLEAR), `${l.name} CLEAR`);
    assert.ok(parsed1.cmds.some((c) => c.op === OP.TEXT), `${l.name} TEXT`);
  }
  console.log("12. Multi-language bindings (Modula-2, Hare, C3, Zig, Fortran, Rust): ok");
}

// 13. A frame's work on the page is bounded: pg_present() waits for the page's
// next frame in a resumable run, polygon fills and text have a budget per
// frame, and the WebGL2 renderer draws text from a glyph atlas, rasterizing at
// most 512 new glyphs a frame.
{
  const presents = `
#include <playground.h>
#include <stdio.h>
int main(void) {
    pg_init(64, 48, "Present");
    for (int i = 0; i < 3; i++) {
        pg_clear(0x102030FFu + (uint32_t)i);
        pg_present();
    }
    printf("done\\n");
    return 0;
}
`;
  let meta = startRun(presents, "-Wall");
  for (let i = 1; i <= 3; i++) {
    assert.equal(meta.ok, true, meta.error);
    assert.equal(meta.suspended, true, `present ${i} waits for the page`);
    assert.equal(meta.suspend_tag, SUSP_PRESENT);
    assert.equal(frames.length, i);
    meta = resumeRun({});
  }
  assert.equal(meta.exit_code, 0);
  assert.equal(out[1], "done\n");
  assert.notEqual(SUSP_PRESENT, SUSP_WAIT_FRAME);
  resetCapture();
  const once = encodeRunRequest({
    mode: "run",
    target: "linux-x64",
    flags: "-Wall",
    binaryKind: "exe",
    files: [{ name: "main.c", content: presents }],
    activeFile: "main.c",
  });
  const direct = decodeRunReply(callExport(wasm, wasm.wasm_run, once)).meta;
  assert.equal(direct.exit_code, 0, "a run that cannot suspend presents and continues");
  assert.equal(frames.length, 3);

  const budgets = `
#include <playground.h>
#include <string.h>
static float pts[2 * 4096];
static char line[4097];
int main(void) {
    pg_init(64, 48, "Budget");
    for (int i = 0; i < 4096; i++) {
        pts[2 * i] = (float)(i % 64);
        pts[2 * i + 1] = (float)(i * 7 % 48);
    }
    pg_poly(pts, 2048, 0xFFFFFFFFu, 0.0f);
    pg_poly(pts, 3, 0xFFFFFFFFu, 0.0f);
    pg_poly(pts, 4096, 0xFFFFFFFFu, 1.0f);
    pg_present();
    pg_poly(pts, 2048, 0xFFFFFFFFu, 0.0f);
    memset(line, 'x', 4096);
    for (int i = 0; i < 17; i++) pg_text(0.0f, 0.0f, 12.0f, 0xFFFFFFFFu, line);
    pg_present();
    return 0;
}
`;
  meta = runToExit(budgets, "-Wall");
  assert.equal(meta.exit_code, 0, meta.error);
  assert.equal(frames.length, 2);
  const count = (f, op) => parsePgfx(f).cmds.filter((c) => c.op === op).length;
  assert.equal(count(frames[0], OP.POLY), 2, "the fill past 2^22 is dropped; the stroke is kept");
  assert.equal(count(frames[1], OP.POLY), 1, "the next frame has its own budget");
  assert.equal(count(frames[1], OP.TEXT), 16, "64 KiB of text a frame");
  assert.equal(out[2].split("exceed its budget").length - 1, 1, out[2]);

  const glyphs = `
#include <playground.h>
static char s[2 * 600 + 1];
static void distinct(int n) {
    int k = 0;
    for (int i = 0; i < n; i++) {
        int cp = 0x100 + i;
        s[k++] = (char)(0xC0 | (cp >> 6));
        s[k++] = (char)(0x80 | (cp & 0x3F));
    }
    s[k] = 0;
}
int main(void) {
    pg_init(64, 48, "Glyphs");
    distinct(600);
    pg_text(0.0f, 0.0f, 12.0f, 0xFFFFFFFFu, s);
    pg_present();
    distinct(100);
    pg_text(0.0f, 0.0f, 256.0f, 0xFFFFFFFFu, s);
    pg_present();
    return 0;
}
`;
  meta = runToExit(glyphs, "-Wall");
  assert.equal(meta.exit_code, 0, meta.error);
  assert.equal(frames.length, 2);
  let objId = 1;
  const calls = {};
  const gl = new Proxy({}, {
    get(_t, prop) {
      if (typeof prop !== "string") return undefined;
      if (prop === prop.toUpperCase()) return 1;
      if (prop.startsWith("create")) return () => ({ id: objId++ });
      if (prop === "getShaderParameter" || prop === "getProgramParameter") return () => true;
      if (prop === "getUniformLocation") return () => ({ loc: 1 });
      return () => {
        calls[prop] = (calls[prop] || 0) + 1;
      };
    },
  });
  const drawn = [];
  const createCanvas = () => {
    const ctx = {
      font: "12px mono",
      measureText: () => ({ width: 0.6 * parseInt(ctx.font, 10) }),
      clearRect() {},
      fillText: (ch) => drawn.push(ch),
    };
    return { width: 0, height: 0, getContext: () => ctx };
  };
  const r = new WebGL2Renderer({ width: 64, height: 48 }, gl, { createCanvas });
  const uploads = () => calls.texSubImage2D || 0;
  r.executeFrame(frames[0]);
  assert.equal(drawn.length, 512, "a frame rasterizes at most 512 new glyphs");
  assert.equal(uploads(), 512);
  r.executeFrame(frames[0]);
  assert.equal(drawn.length, 600, "the rest follow in the next frame");
  r.executeFrame(frames[0]);
  assert.equal(drawn.length, 600, "a drawn glyph is not rasterized again");
  const drawsBefore = calls.drawArrays || 0;
  r.executeFrame(frames[1]);
  assert.equal(drawn.length, 700, "100 glyphs of 256 px rasterize past a full atlas");
  assert.ok((calls.drawArrays || 0) - drawsBefore >= 2, "the batch is drawn before the atlas is reused");
  r.dispose();
  console.log("13. pg_present waits for the page; fill and text budgets; the glyph atlas: ok");
}

// 14. Each language's binding declares every function and constant of
// <playground.h>, the constants with the header's values.
{
  const header = (await readFile(new URL("../tools/libplayground/include/playground.h", import.meta.url), "utf8"))
    .replace(/\/\*[\s\S]*?\*\//g, "");
  const rs = await readFile(new URL("./wasm/src/bindings.rs", import.meta.url), "utf8");
  const intValue = (text) => {
    const t = text.trim();
    const shift = /^(\d+)\s*<<\s*(\d+)$/.exec(t);
    if (shift) return Number(shift[1]) << Number(shift[2]);
    assert.match(t, /^(0x[0-9a-fA-F]+|\d+)$/, `constant value ${t}`);
    return Number(t);
  };
  const consts = new Map();
  for (const body of header.matchAll(/enum\s*\{([^}]*)\}/g)) {
    for (const m of body[1].matchAll(/PG_(\w+)\s*=\s*([^,\n]+)/g)) consts.set(m[1], intValue(m[2]));
  }
  const functions = [...header.matchAll(/^extern\s[^(;]*\b(pg_\w+)\s*\(/gm)].map((m) => m[1]);
  assert.ok(consts.size > 80 && functions.length > 60, `${consts.size} constants, ${functions.length} functions`);
  const rust = await readFile(new URL("./wasm/rust/playground.rs", import.meta.url), "utf8");
  const binding = (name) => {
    if (name === "PLAYGROUND_RUST") return rust;
    const m = new RegExp(`pub const ${name}: &str = r#"([\\s\\S]*?)"#;`).exec(rs);
    assert.ok(m, name);
    return m[1];
  };
  // Fortran ignores case, so a constant that spells a function's name is renamed.
  const fortranNames = new Map([["KEY_DOWN", "KEY_ARROW_DOWN"]]);
  const clashes = [...consts.keys()].filter((n) => functions.includes(`pg_${n.toLowerCase()}`));
  assert.deepEqual(clashes, [...fortranNames.keys()], "every Fortran clash has a name");
  // A name that would start with a digit takes the digits after the letters.
  const bare = (n) => n.replace(/^(\d+)([A-Z]+)/, "$2$1");
  const langs = [
    ["Modula-2", "PLAYGROUND_MODULA2_DEF", /^\s*PG_(\w+)\s*=\s*([^;]+);/gm, (n) => n],
    ["Hare", "PLAYGROUND_HARE_TD", /^export def (\w+):\s*\w+\s*=\s*([^;]+);/gm, bare],
    ["C3", "PLAYGROUND_C3", /^const \w+ (\w+)\s*=\s*([^;]+);/gm, bare],
    ["Zig", "PLAYGROUND_ZIG", /^pub const (\w+):\s*\w+\s*=\s*([^;]+);/gm, bare],
    ["Fortran", "PLAYGROUND_FORTRAN", /parameter :: PG_(\w+)\s*=\s*(\S+)/gm, (n) => fortranNames.get(n) || n],
    ["Rust", "PLAYGROUND_RUST", /^\s+PG_(\w+) = ([^,;]+),$/gm, (n) => n],
  ];
  const gaps = [];
  for (const [lang, name, constRe, spell] of langs) {
    const text = binding(name);
    const defined = new Map([...text.matchAll(constRe)].map((m) => [m[1], m[2]]));
    for (const [c, v] of consts) {
      const got = defined.get(spell(c));
      if (got === undefined) gaps.push(`${lang}: no ${spell(c)}`);
      else if (intValue(got) !== v) gaps.push(`${lang}: ${spell(c)} = ${got}, the header's is ${v}`);
    }
    for (const f of functions) {
      if (!new RegExp(`\\b${f}\\b`).test(text)) gaps.push(`${lang}: no ${f}`);
    }
  }
  assert.deepEqual(gaps, [], gaps.join("\n"));
  console.log(`14. Bindings declare the header's ${functions.length} functions and ${consts.size} constants: ok`);
}

// 15. The colormaps of the C3, Zig, Fortran, and Rust bindings are the header's:
// each map at t = i/40 for i from -2 to 42, as 32-bit values.
{
  const runFile = (file, src) => {
    resetCapture();
    const meta = startRequest({ flags: "-O", files: [{ name: file, content: src }] });
    assert.equal(meta.exit_code, 0, `${file}: ${meta.error} ${out[2]}`);
    return out[1];
  };
  const c = runFile("main.c", `#include <playground.h>
#include <stdio.h>
int main(void) {
    for (int m = 0; m < 6; m++)
        for (int i = -2; i <= 42; i++) printf("%d\\n", (int)pg_colormap((float)i / 40.0f, m));
    return 0;
}
`);
  assert.equal(c.split("\n").length, 6 * 45 + 1);
  const others = {
    "main.c3": `module demo;
import playground;
extern fn int printf(char* fmt, ...);
fn int main() {
    for (int m = 0; m < 6; m++) {
        for (int i = -2; i <= 42; i++) printf("%d\\n", (int)playground::colormap((float)i / 40.0f, m));
    }
    return 0;
}
`,
    "main.zig": `const pg = @import("playground");
extern fn printf(fmt: [*:0]const u8, ...) c_int;
pub fn main() void {
    var m: i32 = 0;
    while (m < 6) : (m += 1) {
        var i: i32 = -2;
        while (i <= 42) : (i += 1) {
            const t = @as(f32, @floatFromInt(i)) / 40.0;
            _ = printf("%d\\n", @as(c_int, @bitCast(pg.colormap(t, m))));
        }
    }
}
`,
    "main.f90": `program cm
  use playground
  implicit none
  integer :: m, i
  do m = 0, 5
    do i = -2, 42
      print '(I0)', pg_colormap(real(i, c_float) / 40.0_c_float, m)
    end do
  end do
end program cm
`,
    "main.rs": `use playground::Colormap::{Coolwarm, Gray, Inferno, Plasma, Turbo, Viridis};
fn main() {
    for map in [Viridis, Plasma, Inferno, Turbo, Coolwarm, Gray] {
        for i in -2..=42 {
            println!("{}", map.color(i as f32 / 40.0).0 as i32);
        }
    }
}
`,
  };
  for (const [file, src] of Object.entries(others)) {
    assert.equal(runFile(file, src), c, `${file}'s colormaps differ from the header's`);
  }
  console.log("15. The C3, Zig, Fortran, and Rust colormaps are the header's: ok");
}

// 16. Every run above, repeated by the Wasm engine with the same inputs, sends
// the same frames byte for byte, and ends the same way.
{
  const pg = await Playground.load(wasmModule);
  for (const run of recorded) {
    const { name, content } = run.request.files[0];
    const wasmRun = await pg.runWasm(run.request, (n) => run.inputs[n] || null);
    assertSameRun(`${name}: ${content.trim().slice(0, 60)}`, run, wasmRun);
  }
  console.log(`16. The Wasm engine repeats ${recorded.length} runs frame for frame: ok`);

  // 17. The Rust crate checks the size of a picture, also where `usize` has 32
  // bits. A panic aborts under the Wasm engine, so its exit status is another.
  const content = `use playground::{self as pg, Filter, Rect};
fn main() {
    pg::init(16, 16, "Rust");
    pg::blit(&[], 65536, 65536, Rect::new(0.0, 0.0, 1.0, 1.0), Filter::Nearest);
}
`;
  const request = { flags: "-O", files: [{ name: "main.rs", content }] };
  for (const [run, code] of [[pg.runInterp(request), 101], [await pg.runWasm(request), 134]]) {
    assert.equal(run.meta.exit_code, code);
    assert.match(run.stderr, /at main\.rs:4:5:\n.*a picture of 65536 by 65536 pixels/);
  }
  console.log("17. The Rust crate refuses a picture without its pixels, under both engines: ok");
}

console.log("all graphics runtime checks passed");
