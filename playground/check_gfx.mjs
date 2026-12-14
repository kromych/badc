// End-to-end headless test suite for the playground graphics module:
// PGFX v1 binary framing, Tier 1 pixels/textures, Tier 2 2D/text/transforms,
// Tier 3A lit 3D meshes, Tier 3B custom shaders & FBO targets, interactive
// controls & input snapshots, scientific colormaps/plots, resource caps,
// --track-pointers enforcement, debugger stepping across pg_frame(), and
// site/worker.js worker-thread execution.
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
import { startSiteWorker } from "./worker_thread.mjs";

const SITE = new URL("./site/", import.meta.url);
const wasmBytes = await readFile(new URL("badc_playground.wasm", SITE));
const wasmModule = await WebAssembly.compile(wasmBytes);

const PGFX_MAGIC = 0x50474658;
const OP = {
  INIT: 0x0001,
  CLEAR: 0x0002,
  CLEAR_DEPTH: 0x0003,
  BLEND: 0x0004,
  CLIP: 0x0005,
  UNCLIP: 0x0006,
  SAVE: 0x0007,
  RESTORE: 0x0008,
  TRANSLATE: 0x0009,
  ROTATE: 0x000a,
  SCALE: 0x000b,
  BLIT: 0x0010,
  TEX_CREATE: 0x0011,
  TEX_UPDATE: 0x0012,
  TEX_DESTROY: 0x0013,
  RECT: 0x0020,
  RECT_STROKE: 0x0021,
  CIRCLE: 0x0022,
  CIRCLE_STROKE: 0x0023,
  LINE: 0x0024,
  TRI: 0x0025,
  POLY: 0x0026,
  QUADS_2D: 0x0027,
  SPRITE: 0x0028,
  TEXT: 0x0029,
  BEGIN_3D: 0x0030,
  END_3D: 0x0031,
  STATE_3D: 0x0032,
  AMBIENT_3D: 0x0033,
  LIGHT_3D: 0x0034,
  MATERIAL_3D: 0x0035,
  MESH_CREATE: 0x0036,
  MESH_UPDATE: 0x0037,
  MESH_DESTROY: 0x0038,
  DRAW_MESH: 0x0039,
  DRAW_VERTS_3D: 0x003a,
  SHADER_CREATE: 0x0040,
  SHADER_USE: 0x0041,
  SHADER_DESTROY: 0x0042,
  DRAW_FULLSCREEN: 0x0043,
  UNIFORM_F: 0x0044,
  UNIFORM_I: 0x0045,
  UNIFORM_TEX: 0x0046,
  TARGET_CREATE: 0x0047,
  TARGET_BIND: 0x0048,
  TARGET_DESTROY: 0x0049,
  CONTROL_SPEC: 0x0050,
};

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

function resetCapture() {
  out[1] = out[2] = "";
  frames = [];
  decoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
}

const instance = await WebAssembly.instantiate(wasmModule, {
  env: {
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
  const req = encodeRunRequest({
    mode,
    target: "linux-x64",
    flags,
    binaryKind: "exe",
    files: [{ name: "main.c", content: src }],
    activeFile: "main.c",
  });
  const reply = decodeRunReply(callExport(wasm, wasm.wasm_run_start, req));
  return reply.meta;
}

function resumeRun(input) {
  const bytes = encodeInputSnapshot(input);
  return decodeRunReply(callExport(wasm, wasm.wasm_run_resume, bytes)).meta;
}

// 1. Static Tier 1 pixel formats (RGBA8, XRGB8, RGB8, R8) + textures + scientific helpers
{
  const src = `
#include <playground.h>
#include <stdio.h>
int main(void) {
    pg_init_ex(128, 96, "Tier1", PG_INIT_PIXELATED);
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
  const meta = startRun(src);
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
  console.log("1. Tier 1 pixel formats, textures, colormaps, scientific plots: ok");
}

// 2. Tier 2 + Tier 3A (lit 3D meshes) + Tier 3B (custom shaders + FBO render targets)
{
  const src = `
#include <playground.h>
int main(void) {
    pg_init(320, 240, "Tier2+3");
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
  console.log("2. Tier 2 + Tier 3A/3B + exit auto-flush: ok");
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
  const meta = startRun(src, "-Wall");
  assert.equal(meta.ok, true, meta.error);
  assert.equal(meta.exit_code, 0);
  console.log("8. Adversarial NaN bounds, target-tex protection, OOB sub-rect, shader cap: ok");
}

console.log("all graphics runtime checks passed");
