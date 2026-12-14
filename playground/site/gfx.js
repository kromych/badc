// Browser-side PGFX v1 decoder, unified WebGL2 renderer (with Canvas2D
// fallback), keyboard/mouse input tracker, and declarative control strip
// for the badc playground graphics module.

export const PGFX_MAGIC = 0x50474658;
export const PGFX_VERSION = 1;
export const FRAME_FLAG_INTERACTIVE = 1;

export const PG_INIT_RESIZABLE = 1 << 0;
export const PG_INIT_PIXELATED = 1 << 1;

export const PG_CAP_2D = 1 << 0;
export const PG_CAP_WEBGL2 = 1 << 1;
export const PG_CAP_CONTROLS = 1 << 3;

export const PG_BLEND_ALPHA = 0;
export const PG_BLEND_ADD = 1;
export const PG_BLEND_MULTIPLY = 2;
export const PG_BLEND_NONE = 3;

export const PG_PRIM_TRIS = 0;
export const PG_PRIM_LINES = 1;
export const PG_PRIM_POINTS = 2;

export const PG_3D_DEPTH_TEST = 1 << 0;
export const PG_3D_DEPTH_WRITE = 1 << 1;
export const PG_3D_CULL_BACK = 1 << 2;
export const PG_3D_CULL_FRONT = 1 << 3;
export const PG_3D_WIREFRAME = 1 << 4;
export const PG_3D_LIT = 1 << 5;
export const PG_3D_BLEND = 1 << 6;

export const PG_CTRL_SLIDER_F = 0;
export const PG_CTRL_SLIDER_I = 1;
export const PG_CTRL_CHECKBOX = 2;
export const PG_CTRL_BUTTON = 3;
export const PG_CTRL_SELECT = 4;

export const OP = Object.freeze({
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
});

const textDecoder = new TextDecoder("utf-8", { fatal: false });

function unpackRgba(rgba) {
  return [
    ((rgba >>> 24) & 0xff) / 255,
    ((rgba >>> 16) & 0xff) / 255,
    ((rgba >>> 8) & 0xff) / 255,
    (rgba & 0xff) / 255,
  ];
}

function rgbaCss(rgba) {
  const r = (rgba >>> 24) & 0xff;
  const g = (rgba >>> 16) & 0xff;
  const b = (rgba >>> 8) & 0xff;
  const a = (rgba & 0xff) / 255;
  return `rgba(${r},${g},${b},${a.toFixed(4)})`;
}

// Parse a PGFX v1 frame buffer into a lightweight command descriptor array.
export function parsePgfx(buf) {
  const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  if (bytes.byteLength < 16) {
    throw new Error("PGFX buffer too short");
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const magic = view.getUint32(0, true);
  if (magic !== PGFX_MAGIC) {
    throw new Error(`Invalid PGFX magic: 0x${magic.toString(16)}`);
  }
  const version = view.getUint16(4, true);
  if (version !== PGFX_VERSION) {
    throw new Error(`Unsupported PGFX version: ${version}`);
  }
  const frameFlags = view.getUint16(6, true);
  const cmdCount = view.getUint32(8, true);
  const totalBytes = Math.min(view.getUint32(12, true), bytes.byteLength);

  const commands = [];
  let pos = 16;
  for (let i = 0; i < cmdCount && pos + 8 <= totalBytes; i++) {
    const op = view.getUint16(pos, true);
    const flags = view.getUint16(pos + 2, true);
    const payloadLen = view.getUint32(pos + 4, true);
    const payloadStart = pos + 8;
    const payloadEnd = payloadStart + payloadLen;
    if (payloadEnd > totalBytes) break;
    commands.push({ op, flags, offset: payloadStart, length: payloadLen });
    pos = payloadStart + payloadLen + ((4 - (payloadLen & 3)) & 3);
  }
  return { version, frameFlags, cmdCount, totalBytes, bytes, view, commands };
}

function decodeUtf8(bytes, start, len) {
  if (len <= 0 || start + len > bytes.byteLength) return "";
  return textDecoder.decode(bytes.subarray(start, start + len));
}

function readMat4(view, offset) {
  const out = new Float32Array(16);
  for (let i = 0; i < 16; i++) out[i] = view.getFloat32(offset + i * 4, true);
  return out;
}

function mulMat4(a, b) {
  const out = new Float32Array(16);
  for (let c = 0; c < 4; c++) {
    const b0 = b[c * 4];
    const b1 = b[c * 4 + 1];
    const b2 = b[c * 4 + 2];
    const b3 = b[c * 4 + 3];
    for (let r = 0; r < 4; r++) {
      out[c * 4 + r] = a[r] * b0 + a[4 + r] * b1 + a[8 + r] * b2 + a[12 + r] * b3;
    }
  }
  return out;
}

function normalMat3FromMat4(m) {
  const a00 = m[0], a01 = m[1], a02 = m[2];
  const a10 = m[4], a11 = m[5], a12 = m[6];
  const a20 = m[8], a21 = m[9], a22 = m[10];
  const b01 = a22 * a11 - a12 * a21;
  const b11 = -a22 * a10 + a12 * a20;
  const b21 = a21 * a10 - a11 * a20;
  let det = a00 * b01 + a01 * b11 + a02 * b21;
  if (Math.abs(det) < 1e-8) {
    return new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);
  }
  det = 1 / det;
  // Inverse-transpose in column-major order.
  return new Float32Array([
    b01 * det,
    b11 * det,
    b21 * det,
    (-a22 * a01 + a02 * a21) * det,
    (a22 * a00 - a02 * a20) * det,
    (-a21 * a00 + a01 * a20) * det,
    (a12 * a01 - a02 * a11) * det,
    (-a12 * a00 + a02 * a10) * det,
    (a11 * a00 - a01 * a10) * det,
  ]);
}

function cameraPosFromView(view) {
  // For orthonormal or general affine view matrix M = [R | t], camera pos = -R^-1 * t.
  const a00 = view[0], a01 = view[4], a02 = view[8];
  const a10 = view[1], a11 = view[5], a12 = view[9];
  const a20 = view[2], a21 = view[6], a22 = view[10];
  const tx = view[12], ty = view[13], tz = view[14];
  const c00 = a11 * a22 - a12 * a21;
  const c01 = -(a10 * a22 - a12 * a20);
  const c02 = a10 * a21 - a11 * a20;
  const det = a00 * c00 + a01 * c01 + a02 * c02;
  if (Math.abs(det) < 1e-8) return [0, 0, 0];
  const inv = -1 / det;
  const x = (c00 * tx + -(a01 * a22 - a02 * a21) * ty + (a01 * a12 - a02 * a11) * tz) * inv;
  const y = (c01 * tx + (a00 * a22 - a02 * a20) * ty + -(a00 * a12 - a02 * a10) * tz) * inv;
  const z = (c02 * tx + -(a00 * a21 - a01 * a20) * ty + (a00 * a11 - a01 * a10) * tz) * inv;
  return [x, y, z];
}

// Convert PgVert3D color bytes from little-endian 0xRRGGBBAA ([A,B,G,R]) to [R,G,B,A]
// so both built-in and custom GLSL ES 3.00 shaders read genuine RGBA in a_color.
function swizzleVert3DColors(srcBytes, vcount) {
  const out = new Uint8Array(vcount * 36);
  out.set(srcBytes.subarray(0, vcount * 36));
  for (let i = 0; i < vcount; i++) {
    const off = i * 36 + 32;
    const a = out[off];
    const b = out[off + 1];
    const g = out[off + 2];
    const r = out[off + 3];
    out[off] = r;
    out[off + 1] = g;
    out[off + 2] = b;
    out[off + 3] = a;
  }
  return out;
}

// Simple ear-clipping triangulator for 2D polygons with fan fallback.
function triangulatePolygon(pts) {
  const n = pts.length >> 1;
  if (n < 3) return [];
  if (n === 3) return [0, 1, 2];

  let area2 = 0;
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    area2 += pts[i * 2] * pts[j * 2 + 1] - pts[j * 2] * pts[i * 2 + 1];
  }
  const idx = [];
  if (area2 >= 0) {
    for (let i = 0; i < n; i++) idx.push(i);
  } else {
    for (let i = n - 1; i >= 0; i--) idx.push(i);
  }

  const cross = (ax, ay, bx, by, cx, cy) => (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
  const inTri = (px, py, ax, ay, bx, by, cx, cy) =>
    cross(ax, ay, bx, by, px, py) >= 0 &&
    cross(bx, by, cx, cy, px, py) >= 0 &&
    cross(cx, cy, ax, ay, px, py) >= 0;

  const tris = [];
  let guard = n * n;
  while (idx.length > 3 && guard-- > 0) {
    let clipped = false;
    const m = idx.length;
    for (let i = 0; i < m; i++) {
      const i0 = idx[(i + m - 1) % m];
      const i1 = idx[i];
      const i2 = idx[(i + 1) % m];
      const ax = pts[i0 * 2], ay = pts[i0 * 2 + 1];
      const bx = pts[i1 * 2], by = pts[i1 * 2 + 1];
      const cx = pts[i2 * 2], cy = pts[i2 * 2 + 1];
      if (cross(ax, ay, bx, by, cx, cy) <= 1e-6) continue;
      let contains = false;
      for (let k = 0; k < m; k++) {
        const ik = idx[k];
        if (ik === i0 || ik === i1 || ik === i2) continue;
        if (inTri(pts[ik * 2], pts[ik * 2 + 1], ax, ay, bx, by, cx, cy)) {
          contains = true;
          break;
        }
      }
      if (!contains) {
        tris.push(i0, i1, i2);
        idx.splice(i, 1);
        clipped = true;
        break;
      }
    }
    if (!clipped) break;
  }
  if (idx.length === 3) {
    tris.push(idx[0], idx[1], idx[2]);
    return tris;
  }
  // Degenerate or self-intersecting fallback: triangle fan.
  const fan = [];
  for (let i = 1; i + 1 < n; i++) fan.push(0, i, i + 1);
  return fan;
}

const VERT_2D_SRC = `#version 300 es
precision highp float;
layout(location=0) in vec2 a_pos;
layout(location=1) in vec2 a_uv;
layout(location=2) in vec4 a_color;
layout(location=3) in vec2 a_mode;
uniform vec2 u_viewport;
out vec2 v_uv;
out vec4 v_color;
out vec2 v_mode;
void main() {
  vec2 ndc = vec2((a_pos.x / u_viewport.x) * 2.0 - 1.0,
                  1.0 - (a_pos.y / u_viewport.y) * 2.0);
  gl_Position = vec4(ndc, 0.0, 1.0);
  v_uv = a_uv;
  v_color = a_color;
  v_mode = a_mode;
}
`;

const FRAG_2D_SRC = `#version 300 es
precision highp float;
in vec2 v_uv;
in vec4 v_color;
in vec2 v_mode;
uniform sampler2D u_tex;
out vec4 outColor;
void main() {
  float m = v_mode.x;
  if (m < 0.5) {
    outColor = v_color * texture(u_tex, v_uv);
  } else if (m < 1.5) {
    float d = length(v_uv);
    float aa = max(fwidth(d), 0.01);
    float alpha = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d);
    if (alpha <= 0.001) discard;
    outColor = vec4(v_color.rgb, v_color.a * alpha);
  } else {
    float d = length(v_uv);
    float aa = max(fwidth(d), 0.01);
    float inner = v_mode.y;
    float outerA = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d);
    float innerA = smoothstep(inner - aa, inner + aa, d);
    float alpha = outerA * innerA;
    if (alpha <= 0.001) discard;
    outColor = vec4(v_color.rgb, v_color.a * alpha);
  }
}
`;

const VERT_3D_SRC = `#version 300 es
precision highp float;
layout(location=0) in vec3 a_pos;
layout(location=1) in vec3 a_normal;
layout(location=2) in vec2 a_uv;
layout(location=3) in vec4 a_color;
uniform mat4 u_model;
uniform mat4 u_view;
uniform mat4 u_proj;
uniform mat4 u_mvp;
uniform mat3 u_normal_mat;
uniform float u_point_size;
out vec3 v_world_pos;
out vec3 v_normal;
out vec2 v_uv;
out vec4 v_color;
void main() {
  vec4 wp = u_model * vec4(a_pos, 1.0);
  v_world_pos = wp.xyz;
  vec3 n = u_normal_mat * a_normal;
  float nl = length(n);
  v_normal = (nl > 1e-6) ? (n / nl) : vec3(0.0, 1.0, 0.0);
  v_uv = a_uv;
  v_color = a_color;
  gl_Position = u_mvp * vec4(a_pos, 1.0);
  gl_PointSize = u_point_size;
}
`;

const FRAG_3D_SRC = `#version 300 es
precision highp float;
in vec3 v_world_pos;
in vec3 v_normal;
in vec2 v_uv;
in vec4 v_color;
uniform vec3 u_cam_pos;
uniform vec4 u_mat_color;
uniform float u_mat_spec;
uniform float u_mat_shininess;
uniform int u_has_tex;
uniform sampler2D u_tex;
uniform int u_lit;
uniform vec3 u_ambient;
uniform int u_light_type[4];
uniform vec3 u_light_pos[4];
uniform vec3 u_light_color[4];
uniform float u_light_intensity[4];
out vec4 outColor;
void main() {
  vec4 base = v_color * u_mat_color;
  if (u_has_tex != 0) {
    base *= texture(u_tex, v_uv);
  }
  if (u_lit == 0) {
    outColor = base;
    return;
  }
  float nl = length(v_normal);
  vec3 N = (nl > 1e-6) ? (v_normal / nl) : vec3(0.0, 1.0, 0.0);
  if (!gl_FrontFacing) N = -N;
  vec3 viewDir = u_cam_pos - v_world_pos;
  float vl = length(viewDir);
  vec3 V = (vl > 1e-6) ? (viewDir / vl) : vec3(0.0, 0.0, 1.0);
  vec3 col = base.rgb * u_ambient;
  for (int i = 0; i < 4; i++) {
    int lt = u_light_type[i];
    if (lt == 0) continue;
    vec3 L;
    float atten = 1.0;
    if (lt == 1) {
      float dl = length(u_light_pos[i]);
      L = (dl > 1e-6) ? (-u_light_pos[i] / dl) : vec3(0.0, 1.0, 0.0);
    } else {
      vec3 d = u_light_pos[i] - v_world_pos;
      float dist2 = max(dot(d, d), 0.0001);
      L = d * inversesqrt(dist2);
      atten = 1.0 / (1.0 + 0.09 * sqrt(dist2) + 0.032 * dist2);
    }
    float ndl = max(dot(N, L), 0.0);
    vec3 lc = u_light_color[i] * (u_light_intensity[i] * atten);
    col += base.rgb * lc * ndl;
    if (ndl > 0.0 && u_mat_spec > 0.0) {
      vec3 hv = L + V;
      float hl = length(hv);
      if (hl > 1e-6) {
        float sp = pow(max(dot(N, hv / hl), 0.0), max(u_mat_shininess, 1.0));
        col += lc * (u_mat_spec * sp);
      }
    }
  }
  outColor = vec4(col, base.a);
}
`;

const FULLSCREEN_VERT_SRC = `#version 300 es
precision highp float;
out vec2 v_uv;
void main() {
  vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
  v_uv = pos * 0.5 + 0.5;
  gl_Position = vec4(pos, 0.0, 1.0);
}
`;

const IDENTITY_MAT4 = new Float32Array([
  1, 0, 0, 0,
  0, 1, 0, 0,
  0, 0, 1, 0,
  0, 0, 0, 1,
]);

// Compact LRU text cache rasterizing UTF-8 strings to RGBA textures for WebGL2.
class TextTextureCache {
  constructor(gl, maxEntries = 192) {
    this.gl = gl;
    this.maxEntries = maxEntries;
    this.entries = new Map();
    this.canvas = typeof document !== "undefined" ? document.createElement("canvas") : null;
    this.ctx = this.canvas ? this.canvas.getContext("2d") : null;
  }

  get(text, sizePx) {
    if (!this.ctx) return null;
    const sz = Math.max(6, Math.min(256, Math.round(sizePx)));
    const key = `${sz}|${text}`;
    const hit = this.entries.get(key);
    if (hit) {
      this.entries.delete(key);
      this.entries.set(key, hit);
      return hit;
    }
    const ctx = this.ctx;
    const font = `${sz}px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`;
    ctx.font = font;
    const m = ctx.measureText(text);
    const pad = 2;
    const w = Math.max(2, Math.min(2048, Math.ceil(m.width) + pad * 2));
    const h = Math.max(2, Math.min(512, Math.ceil(sz * 1.3) + pad * 2));
    this.canvas.width = w;
    this.canvas.height = h;
    ctx.clearRect(0, 0, w, h);
    ctx.font = font;
    ctx.fillStyle = "#ffffff";
    ctx.textBaseline = "top";
    ctx.fillText(text, pad, pad);

    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, this.canvas);

    const entry = { tex, w, h, pad };
    this.entries.set(key, entry);
    if (this.entries.size > this.maxEntries) {
      const oldestKey = this.entries.keys().next().value;
      const oldest = this.entries.get(oldestKey);
      this.entries.delete(oldestKey);
      gl.deleteTexture(oldest.tex);
    }
    return entry;
  }

  dispose() {
    for (const e of this.entries.values()) {
      this.gl.deleteTexture(e.tex);
    }
    this.entries.clear();
  }
}

export class WebGL2Renderer {
  constructor(canvas, gl, opts = {}) {
    this.canvas = canvas;
    this.gl = gl;
    this.kind = "webgl2";
    this.caps = PG_CAP_2D | PG_CAP_WEBGL2 | PG_CAP_CONTROLS;
    this.onInit = opts.onInit || null;
    this.onControlSpec = opts.onControlSpec || null;
    this.onError = opts.onError || null;

    this.width = canvas.width || 640;
    this.height = canvas.height || 480;
    this.initFlags = 0;
    this.title = "";
    this.activeTarget = 0;
    this.viewportW = this.width;
    this.viewportH = this.height;
    this.frameTime = 0;
    this.mouseState = [0, 0, 0, 0];

    this.textures = new Map();
    this.meshes = new Map();
    this.shaders = new Map();
    this.targets = new Map();

    // 2D state & batching (10 floats/vert = x, y, u, v, r, g, b, a, mode, extra)
    this.maxBatchVerts = 24576;
    this.batchData = new Float32Array(this.maxBatchVerts * 10);
    this.batchVerts = 0;
    this.batchTex = null;
    this.blendMode = PG_BLEND_ALPHA;
    this.clipRect = null;
    this.xform = [1, 0, 0, 1, 0, 0];
    this.stateStack = [];

    // 3D state
    this.in3D = false;
    this.viewMat = new Float32Array(IDENTITY_MAT4);
    this.projMat = new Float32Array(IDENTITY_MAT4);
    this.state3D = PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT;
    this.ambient = [0.18, 0.18, 0.2];
    this.lights = [
      { type: 1, pos: [-0.4, -0.8, -0.5], color: [1, 1, 1], intensity: 1.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
    ];
    this.material = { color: [1, 1, 1, 1], spec: 0.35, shininess: 32.0, tex: 0 };
    this.activeShader = 0;
    this.lightTypes = new Int32Array(4);
    this.lightPos = new Float32Array(12);
    this.lightCol = new Float32Array(12);
    this.lightInt = new Float32Array(4);

    this.initGlResources();
  }

  initGlResources() {
    const gl = this.gl;
    this.prog2D = this.compileProgram(VERT_2D_SRC, FRAG_2D_SRC, "builtin-2d");
    this.loc2DViewport = gl.getUniformLocation(this.prog2D, "u_viewport");
    this.loc2DTex = gl.getUniformLocation(this.prog2D, "u_tex");

    this.vao2D = gl.createVertexArray();
    this.vbo2D = gl.createBuffer();
    gl.bindVertexArray(this.vao2D);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo2D);
    gl.bufferData(gl.ARRAY_BUFFER, this.batchData.byteLength, gl.DYNAMIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 40, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 40, 8);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 4, gl.FLOAT, false, 40, 16);
    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(3, 2, gl.FLOAT, false, 40, 32);

    this.prog3D = this.compileProgram(VERT_3D_SRC, FRAG_3D_SRC, "builtin-3d");
    this.loc3D = {
      model: gl.getUniformLocation(this.prog3D, "u_model"),
      view: gl.getUniformLocation(this.prog3D, "u_view"),
      proj: gl.getUniformLocation(this.prog3D, "u_proj"),
      mvp: gl.getUniformLocation(this.prog3D, "u_mvp"),
      normalMat: gl.getUniformLocation(this.prog3D, "u_normal_mat"),
      pointSize: gl.getUniformLocation(this.prog3D, "u_point_size"),
      camPos: gl.getUniformLocation(this.prog3D, "u_cam_pos"),
      matColor: gl.getUniformLocation(this.prog3D, "u_mat_color"),
      matSpec: gl.getUniformLocation(this.prog3D, "u_mat_spec"),
      matShininess: gl.getUniformLocation(this.prog3D, "u_mat_shininess"),
      hasTex: gl.getUniformLocation(this.prog3D, "u_has_tex"),
      tex: gl.getUniformLocation(this.prog3D, "u_tex"),
      lit: gl.getUniformLocation(this.prog3D, "u_lit"),
      ambient: gl.getUniformLocation(this.prog3D, "u_ambient"),
      lightType: gl.getUniformLocation(this.prog3D, "u_light_type"),
      lightPos: gl.getUniformLocation(this.prog3D, "u_light_pos"),
      lightColor: gl.getUniformLocation(this.prog3D, "u_light_color"),
      lightIntensity: gl.getUniformLocation(this.prog3D, "u_light_intensity"),
    };

    // Immediate 3D VAO/VBO, reusable wireframe IBO, and empty fullscreen VAO
    this.vaoImm3D = gl.createVertexArray();
    this.vboImm3D = gl.createBuffer();
    this.iboImmWire = gl.createBuffer();
    gl.bindVertexArray(this.vaoImm3D);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vboImm3D);
    this.bindVert3DAttribs();

    this.vaoFullscreen = gl.createVertexArray();
    gl.bindVertexArray(null);

    // 1x1 white texture for untextured 2D shapes
    this.whiteTex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.whiteTex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));

    // Reusable texture for OP_BLIT
    this.blitTex = gl.createTexture();
    this.blitW = 0;
    this.blitH = 0;
    gl.bindTexture(gl.TEXTURE_2D, this.blitTex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

    this.textCache = new TextTextureCache(gl);
    this.batchTex = this.whiteTex;
  }

  bindVert3DAttribs() {
    const gl = this.gl;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 36, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 36, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 36, 24);
    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, 36, 32);
  }

  compileShader(type, source, label) {
    const gl = this.gl;
    const sh = gl.createShader(type);
    gl.shaderSource(sh, source);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      const log = gl.getShaderInfoLog(sh) || "shader compile error";
      gl.deleteShader(sh);
      if (this.onError) this.onError(`[playground shader ${label}] ${log.trim()}\n`);
      return null;
    }
    return sh;
  }

  compileProgram(vertSrc, fragSrc, label) {
    const gl = this.gl;
    const vs = this.compileShader(gl.VERTEX_SHADER, vertSrc, `${label}:vert`);
    if (!vs) return null;
    const fs = this.compileShader(gl.FRAGMENT_SHADER, fragSrc, `${label}:frag`);
    if (!fs) {
      gl.deleteShader(vs);
      return null;
    }
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      const log = gl.getProgramInfoLog(prog) || "shader link error";
      gl.deleteProgram(prog);
      if (this.onError) this.onError(`[playground shader ${label}] ${log.trim()}\n`);
      return null;
    }
    return prog;
  }

  applyBlend2D() {
    const gl = this.gl;
    if (this.blendMode === PG_BLEND_NONE) {
      gl.disable(gl.BLEND);
      return;
    }
    gl.enable(gl.BLEND);
    if (this.blendMode === PG_BLEND_ADD) {
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE);
    } else if (this.blendMode === PG_BLEND_MULTIPLY) {
      gl.blendFunc(gl.DST_COLOR, gl.ONE_MINUS_SRC_ALPHA);
    } else {
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    }
  }

  applyScissor() {
    const gl = this.gl;
    if (!this.clipRect) {
      gl.disable(gl.SCISSOR_TEST);
      return;
    }
    const [x, y, w, h] = this.clipRect;
    const sx = Math.max(0, Math.floor(x));
    const sy = Math.max(0, Math.floor(this.viewportH - (y + h)));
    const sw = Math.max(0, Math.min(this.viewportW - sx, Math.ceil(w)));
    const sh = Math.max(0, Math.min(this.viewportH - sy, Math.ceil(h)));
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(sx, sy, sw, sh);
  }

  flush2D() {
    if (this.batchVerts === 0) return;
    const gl = this.gl;
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    this.applyBlend2D();
    this.applyScissor();
    gl.viewport(0, 0, this.viewportW, this.viewportH);
    gl.useProgram(this.prog2D);
    gl.uniform2f(this.loc2DViewport, this.viewportW, this.viewportH);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.batchTex || this.whiteTex);
    gl.uniform1i(this.loc2DTex, 0);
    gl.bindVertexArray(this.vao2D);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo2D);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, this.batchData.subarray(0, this.batchVerts * 10));
    gl.drawArrays(gl.TRIANGLES, 0, this.batchVerts);
    this.batchVerts = 0;
  }

  ensureBatch(tex, neededVerts) {
    const t = tex || this.whiteTex;
    if (this.batchTex !== t || this.batchVerts + neededVerts > this.maxBatchVerts) {
      this.flush2D();
      this.batchTex = t;
    }
  }

  xf(x, y) {
    const m = this.xform;
    return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
  }

  pushVert2D(x, y, u, v, r, g, b, a, mode = 0, extra = 0) {
    const o = this.batchVerts * 10;
    const d = this.batchData;
    d[o] = x;
    d[o + 1] = y;
    d[o + 2] = u;
    d[o + 3] = v;
    d[o + 4] = r;
    d[o + 5] = g;
    d[o + 6] = b;
    d[o + 7] = a;
    d[o + 8] = mode;
    d[o + 9] = extra;
    this.batchVerts++;
  }

  pushQuad2D(x0, y0, x1, y1, x2, y2, x3, y3, u0, v0, u1, v1, rgba, mode = 0, extra = 0, tex = null) {
    this.ensureBatch(tex, 6);
    const [r, g, b, a] = unpackRgba(rgba);
    const [p0x, p0y] = this.xf(x0, y0);
    const [p1x, p1y] = this.xf(x1, y1);
    const [p2x, p2y] = this.xf(x2, y2);
    const [p3x, p3y] = this.xf(x3, y3);
    this.pushVert2D(p0x, p0y, u0, v0, r, g, b, a, mode, extra);
    this.pushVert2D(p1x, p1y, u1, v0, r, g, b, a, mode, extra);
    this.pushVert2D(p2x, p2y, u1, v1, r, g, b, a, mode, extra);
    this.pushVert2D(p0x, p0y, u0, v0, r, g, b, a, mode, extra);
    this.pushVert2D(p2x, p2y, u1, v1, r, g, b, a, mode, extra);
    this.pushVert2D(p3x, p3y, u0, v1, r, g, b, a, mode, extra);
  }

  pushLine2D(x0, y0, x1, y1, lw, rgba) {
    const dx = x1 - x0;
    const dy = y1 - y0;
    const len = Math.hypot(dx, dy);
    if (len < 1e-6) return;
    const half = Math.max(lw, 0.5) * 0.5;
    const nx = (-dy / len) * half;
    const ny = (dx / len) * half;
    this.pushQuad2D(
      x0 + nx, y0 + ny,
      x1 + nx, y1 + ny,
      x1 - nx, y1 - ny,
      x0 - nx, y0 - ny,
      0, 0, 1, 1, rgba, 0, 0, this.whiteTex
    );
  }

  applyState3D() {
    const gl = this.gl;
    const f = this.state3D;
    if (f & PG_3D_DEPTH_TEST) {
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
    } else {
      gl.disable(gl.DEPTH_TEST);
    }
    gl.depthMask(Boolean(f & PG_3D_DEPTH_WRITE));
    if (f & (PG_3D_CULL_BACK | PG_3D_CULL_FRONT)) {
      gl.enable(gl.CULL_FACE);
      gl.cullFace((f & PG_3D_CULL_FRONT) ? gl.FRONT : gl.BACK);
    } else {
      gl.disable(gl.CULL_FACE);
    }
    if (f & PG_3D_BLEND) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    } else {
      gl.disable(gl.BLEND);
    }
    this.applyScissor();
    gl.viewport(0, 0, this.viewportW, this.viewportH);
  }

  getUniformLoc(shObj, name) {
    if (shObj.locCache.has(name)) return shObj.locCache.get(name);
    const loc = this.gl.getUniformLocation(shObj.prog, name);
    shObj.locCache.set(name, loc);
    return loc;
  }

  bindStandardUniforms(shObj, model) {
    const gl = this.gl;
    const vp = mulMat4(this.projMat, this.viewMat);
    const mvp = mulMat4(vp, model);
    const uModel = this.getUniformLoc(shObj, "u_model");
    if (uModel) gl.uniformMatrix4fv(uModel, false, model);
    const uView = this.getUniformLoc(shObj, "u_view");
    if (uView) gl.uniformMatrix4fv(uView, false, this.viewMat);
    const uProj = this.getUniformLoc(shObj, "u_proj");
    if (uProj) gl.uniformMatrix4fv(uProj, false, this.projMat);
    const uMvp = this.getUniformLoc(shObj, "u_mvp");
    if (uMvp) gl.uniformMatrix4fv(uMvp, false, mvp);
    const uTime = this.getUniformLoc(shObj, "u_time");
    if (uTime) gl.uniform1f(uTime, this.frameTime);
    const uRes = this.getUniformLoc(shObj, "u_resolution");
    if (uRes) gl.uniform2f(uRes, this.viewportW, this.viewportH);
    const uMouse = this.getUniformLoc(shObj, "u_mouse");
    if (uMouse) gl.uniform4f(uMouse, this.mouseState[0], this.mouseState[1], this.mouseState[2], this.mouseState[3]);
    return mvp;
  }

  bindCustomShaderUniforms(shObj) {
    const gl = this.gl;
    for (const [name, u] of shObj.uniforms) {
      const loc = this.getUniformLoc(shObj, name);
      if (!loc) continue;
      if (u.kind === "f") {
        if (u.vals.length === 1) gl.uniform1f(loc, u.vals[0]);
        else if (u.vals.length === 2) gl.uniform2fv(loc, u.vals);
        else if (u.vals.length === 3) gl.uniform3fv(loc, u.vals);
        else if (u.vals.length === 4) gl.uniform4fv(loc, u.vals);
        else if (u.vals.length === 16) gl.uniformMatrix4fv(loc, false, u.vals);
      } else if (u.kind === "i") {
        gl.uniform1i(loc, u.val);
      } else if (u.kind === "tex") {
        const texEntry = this.textures.get(u.texId);
        gl.activeTexture(gl.TEXTURE0 + u.slot);
        gl.bindTexture(gl.TEXTURE_2D, texEntry ? texEntry.tex : this.whiteTex);
        gl.uniform1i(loc, u.slot);
      }
    }
  }

  bindPipelineFor3D(model) {
    const gl = this.gl;
    if (this.activeShader !== 0) {
      const sh = this.shaders.get(this.activeShader);
      if (!sh || !sh.prog) return false;
      gl.useProgram(sh.prog);
      this.bindStandardUniforms(sh, model);
      this.bindCustomShaderUniforms(sh);
      return true;
    }
    gl.useProgram(this.prog3D);
    const vp = mulMat4(this.projMat, this.viewMat);
    const mvp = mulMat4(vp, model);
    const L = this.loc3D;
    gl.uniformMatrix4fv(L.model, false, model);
    gl.uniformMatrix4fv(L.view, false, this.viewMat);
    gl.uniformMatrix4fv(L.proj, false, this.projMat);
    gl.uniformMatrix4fv(L.mvp, false, mvp);
    gl.uniformMatrix3fv(L.normalMat, false, normalMat3FromMat4(model));
    gl.uniform1f(L.pointSize, 4.0);
    const cam = cameraPosFromView(this.viewMat);
    gl.uniform3f(L.camPos, cam[0], cam[1], cam[2]);
    const mc = this.material.color;
    gl.uniform4f(L.matColor, mc[0], mc[1], mc[2], mc[3]);
    gl.uniform1f(L.matSpec, this.material.spec);
    gl.uniform1f(L.matShininess, this.material.shininess);
    const matTex = this.material.tex ? this.textures.get(this.material.tex) : null;
    gl.uniform1i(L.hasTex, matTex ? 1 : 0);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, matTex ? matTex.tex : this.whiteTex);
    gl.uniform1i(L.tex, 0);
    gl.uniform1i(L.lit, (this.state3D & PG_3D_LIT) ? 1 : 0);
    gl.uniform3f(L.ambient, this.ambient[0], this.ambient[1], this.ambient[2]);
    const lTypes = this.lightTypes;
    const lPos = this.lightPos;
    const lCol = this.lightCol;
    const lInt = this.lightInt;
    for (let i = 0; i < 4; i++) {
      const lt = this.lights[i];
      lTypes[i] = lt.type;
      lPos[i * 3] = lt.pos[0];
      lPos[i * 3 + 1] = lt.pos[1];
      lPos[i * 3 + 2] = lt.pos[2];
      lCol[i * 3] = lt.color[0];
      lCol[i * 3 + 1] = lt.color[1];
      lCol[i * 3 + 2] = lt.color[2];
      lInt[i] = lt.intensity;
    }
    gl.uniform1iv(L.lightType, lTypes);
    gl.uniform3fv(L.lightPos, lPos);
    gl.uniform3fv(L.lightColor, lCol);
    gl.uniform1fv(L.lightIntensity, lInt);
    return true;
  }

  ensureWireframeIbo(mesh) {
    if (mesh.wireIbo) return;
    const gl = this.gl;
    const srcIdx = mesh.indices;
    const triCount = srcIdx ? Math.floor(srcIdx.length / 3) : Math.floor(mesh.vcount / 3);
    const lines = new Uint32Array(triCount * 6);
    for (let t = 0; t < triCount; t++) {
      const a = srcIdx ? srcIdx[t * 3] : t * 3;
      const b = srcIdx ? srcIdx[t * 3 + 1] : t * 3 + 1;
      const c = srcIdx ? srcIdx[t * 3 + 2] : t * 3 + 2;
      lines[t * 6] = a;
      lines[t * 6 + 1] = b;
      lines[t * 6 + 2] = b;
      lines[t * 6 + 3] = c;
      lines[t * 6 + 4] = c;
      lines[t * 6 + 5] = a;
    }
    mesh.wireIbo = gl.createBuffer();
    mesh.wireCount = lines.length;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.wireIbo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, lines, gl.STATIC_DRAW);
  }

  glPrim(prim) {
    const gl = this.gl;
    if (prim === PG_PRIM_LINES) return gl.LINES;
    if (prim === PG_PRIM_POINTS) return gl.POINTS;
    return gl.TRIANGLES;
  }

  resize(w, h) {
    const rw = Math.max(1, Math.min(2048, Math.round(w)));
    const rh = Math.max(1, Math.min(2048, Math.round(h)));
    this.width = rw;
    this.height = rh;
    if (this.canvas.width !== rw || this.canvas.height !== rh) {
      this.canvas.width = rw;
      this.canvas.height = rh;
    }
    if (this.activeTarget === 0) {
      this.viewportW = rw;
      this.viewportH = rh;
    }
  }

  setFrameMeta(timeSec, mouseX, mouseY, mouseButtons, mouseWheel) {
    this.frameTime = timeSec || 0;
    this.mouseState[0] = mouseX || 0;
    this.mouseState[1] = mouseY || 0;
    this.mouseState[2] = mouseButtons || 0;
    this.mouseState[3] = mouseWheel || 0;
  }

  executeFrame(cmdBuf) {
    const parsed = parsePgfx(cmdBuf);
    const { bytes, view, commands } = parsed;
    const gl = this.gl;

    for (const cmd of commands) {
      const o = cmd.offset;
      const len = cmd.length;
      switch (cmd.op) {
        case OP.INIT: {
          if (len < 16) break;
          this.flush2D();
          const w = Math.max(1, Math.min(2048, view.getInt32(o, true)));
          const h = Math.max(1, Math.min(2048, view.getInt32(o + 4, true)));
          const flags = view.getUint32(o + 8, true);
          const tlen = view.getUint32(o + 12, true);
          const title = tlen <= len - 16 ? decodeUtf8(bytes, o + 16, tlen) : "";
          this.width = w;
          this.height = h;
          this.initFlags = flags;
          this.title = title;
          if (this.canvas.width !== w || this.canvas.height !== h) {
            this.canvas.width = w;
            this.canvas.height = h;
          }
          if (this.activeTarget === 0) {
            this.viewportW = w;
            this.viewportH = h;
          }
          if (this.onInit) this.onInit({ width: w, height: h, flags, title });
          break;
        }
        case OP.CLEAR: {
          if (len < 4) break;
          this.flush2D();
          const [r, g, b, a] = unpackRgba(view.getUint32(o, true));
          gl.disable(gl.SCISSOR_TEST);
          gl.depthMask(true);
          gl.clearColor(r, g, b, a);
          gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
          this.applyScissor();
          break;
        }
        case OP.CLEAR_DEPTH:
          this.flush2D();
          gl.depthMask(true);
          gl.clear(gl.DEPTH_BUFFER_BIT);
          break;
        case OP.BLEND:
          if (len < 4) break;
          this.flush2D();
          this.blendMode = view.getInt32(o, true);
          break;
        case OP.CLIP:
          if (len < 16) break;
          this.flush2D();
          this.clipRect = [
            view.getFloat32(o, true),
            view.getFloat32(o + 4, true),
            view.getFloat32(o + 8, true),
            view.getFloat32(o + 12, true),
          ];
          break;
        case OP.UNCLIP:
          this.flush2D();
          this.clipRect = null;
          break;
        case OP.SAVE:
          if (this.stateStack.length < 64) {
            this.stateStack.push({
              xform: this.xform.slice(),
              clipRect: this.clipRect ? this.clipRect.slice() : null,
              blendMode: this.blendMode,
            });
          }
          break;
        case OP.RESTORE: {
          const prev = this.stateStack.pop();
          if (prev) {
            this.flush2D();
            this.xform = prev.xform;
            this.clipRect = prev.clipRect;
            this.blendMode = prev.blendMode;
          }
          break;
        }
        case OP.TRANSLATE: {
          if (len < 8) break;
          const tx = view.getFloat32(o, true);
          const ty = view.getFloat32(o + 4, true);
          const m = this.xform;
          m[4] += m[0] * tx + m[2] * ty;
          m[5] += m[1] * tx + m[3] * ty;
          break;
        }
        case OP.ROTATE: {
          if (len < 4) break;
          const rad = view.getFloat32(o, true);
          const c = Math.cos(rad), s = Math.sin(rad);
          const [a, b, cc, d, e, f] = this.xform;
          this.xform = [a * c + cc * s, b * c + d * s, cc * c - a * s, d * c - b * s, e, f];
          break;
        }
        case OP.SCALE: {
          if (len < 8) break;
          const sx = view.getFloat32(o, true);
          const sy = view.getFloat32(o + 4, true);
          const m = this.xform;
          m[0] *= sx;
          m[1] *= sx;
          m[2] *= sy;
          m[3] *= sy;
          break;
        }
        case OP.BLIT: {
          if (len < 28) break;
          this.flush2D();
          const w = view.getInt32(o, true);
          const h = view.getInt32(o + 4, true);
          const filter = view.getInt32(o + 8, true);
          const dx = view.getFloat32(o + 12, true);
          const dy = view.getFloat32(o + 16, true);
          const dw = view.getFloat32(o + 20, true);
          const dh = view.getFloat32(o + 24, true);
          if (w <= 0 || h <= 0 || w > 2048 || h > 2048 || len < 28 + w * h * 4) break;
          const pix = bytes.subarray(o + 28, o + 28 + w * h * 4);
          const glFilter = filter ? gl.LINEAR : gl.NEAREST;
          gl.bindTexture(gl.TEXTURE_2D, this.blitTex);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, glFilter);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, glFilter);
          gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
          if (this.blitW === w && this.blitH === h) {
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pix);
          } else {
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, pix);
            this.blitW = w;
            this.blitH = h;
          }
          const saved = this.xform;
          this.xform = [1, 0, 0, 1, 0, 0];
          this.pushQuad2D(dx, dy, dx + dw, dy, dx + dw, dy + dh, dx, dy + dh, 0, 0, 1, 1, 0xffffffff, 0, 0, this.blitTex);
          this.flush2D();
          this.xform = saved;
          break;
        }
        case OP.TEX_CREATE: {
          if (len < 20) break;
          const id = view.getInt32(o, true);
          const w = view.getInt32(o + 4, true);
          const h = view.getInt32(o + 8, true);
          const filter = view.getInt32(o + 12, true);
          const hasPixels = view.getUint32(o + 16, true);
          if (id <= 0 || w <= 0 || h <= 0 || w > 2048 || h > 2048 || (hasPixels && len < 20 + w * h * 4)) break;
          const prev = this.textures.get(id);
          if (prev && !prev.isTarget) gl.deleteTexture(prev.tex);
          const pix = hasPixels ? bytes.subarray(o + 20, o + 20 + w * h * 4) : null;
          const glFilter = filter ? gl.LINEAR : gl.NEAREST;
          const tex = gl.createTexture();
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, glFilter);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, glFilter);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
          gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, pix);
          this.textures.set(id, { tex, w, h, isTarget: false });
          break;
        }
        case OP.TEX_UPDATE: {
          if (len < 20) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          const entry = this.textures.get(id);
          if (!entry) break;
          const x = view.getInt32(o + 4, true);
          const y = view.getInt32(o + 8, true);
          const w = view.getInt32(o + 12, true);
          const h = view.getInt32(o + 16, true);
          if (x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > entry.w || y + h > entry.h || len < 20 + w * h * 4) break;
          const pix = bytes.subarray(o + 20, o + 20 + w * h * 4);
          gl.bindTexture(gl.TEXTURE_2D, entry.tex);
          gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pix);
          break;
        }
        case OP.TEX_DESTROY: {
          if (len < 4) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          const entry = this.textures.get(id);
          if (entry && !entry.isTarget) {
            gl.deleteTexture(entry.tex);
            this.textures.delete(id);
          }
          break;
        }
        case OP.RECT: {
          if (len < 20) break;
          const x = view.getFloat32(o, true);
          const y = view.getFloat32(o + 4, true);
          const w = view.getFloat32(o + 8, true);
          const h = view.getFloat32(o + 12, true);
          const rgba = view.getUint32(o + 16, true);
          this.pushQuad2D(x, y, x + w, y, x + w, y + h, x, y + h, 0, 0, 1, 1, rgba, 0, 0, this.whiteTex);
          break;
        }
        case OP.RECT_STROKE: {
          if (len < 24) break;
          const x = view.getFloat32(o, true);
          const y = view.getFloat32(o + 4, true);
          const w = view.getFloat32(o + 8, true);
          const h = view.getFloat32(o + 12, true);
          const lw = Math.max(view.getFloat32(o + 16, true), 0.5);
          const rgba = view.getUint32(o + 20, true);
          const hw = lw * 0.5;
          this.pushQuad2D(x - hw, y - hw, x + w + hw, y - hw, x + w + hw, y + hw, x - hw, y + hw, 0, 0, 1, 1, rgba, 0, 0, this.whiteTex);
          this.pushQuad2D(x - hw, y + h - hw, x + w + hw, y + h - hw, x + w + hw, y + h + hw, x - hw, y + h + hw, 0, 0, 1, 1, rgba, 0, 0, this.whiteTex);
          this.pushQuad2D(x - hw, y + hw, x + hw, y + hw, x + hw, y + h - hw, x - hw, y + h - hw, 0, 0, 1, 1, rgba, 0, 0, this.whiteTex);
          this.pushQuad2D(x + w - hw, y + hw, x + w + hw, y + hw, x + w + hw, y + h - hw, x + w - hw, y + h - hw, 0, 0, 1, 1, rgba, 0, 0, this.whiteTex);
          break;
        }
        case OP.CIRCLE: {
          if (len < 16) break;
          const cx = view.getFloat32(o, true);
          const cy = view.getFloat32(o + 4, true);
          const r = view.getFloat32(o + 8, true);
          const rgba = view.getUint32(o + 12, true);
          if (r <= 0) break;
          const pad = r + 1.0;
          const uv = pad / r;
          this.pushQuad2D(cx - pad, cy - pad, cx + pad, cy - pad, cx + pad, cy + pad, cx - pad, cy + pad, -uv, -uv, uv, uv, rgba, 1, 0, this.whiteTex);
          break;
        }
        case OP.CIRCLE_STROKE: {
          if (len < 20) break;
          const cx = view.getFloat32(o, true);
          const cy = view.getFloat32(o + 4, true);
          const r = view.getFloat32(o + 8, true);
          const lw = Math.max(view.getFloat32(o + 12, true), 0.5);
          const rgba = view.getUint32(o + 16, true);
          if (r <= 0) break;
          const outer = r + lw * 0.5;
          const inner = Math.max(0, (r - lw * 0.5) / outer);
          const pad = outer + 1.0;
          const uv = pad / outer;
          this.pushQuad2D(cx - pad, cy - pad, cx + pad, cy - pad, cx + pad, cy + pad, cx - pad, cy + pad, -uv, -uv, uv, uv, rgba, 2, inner, this.whiteTex);
          break;
        }
        case OP.LINE: {
          if (len < 24) break;
          const x0 = view.getFloat32(o, true);
          const y0 = view.getFloat32(o + 4, true);
          const x1 = view.getFloat32(o + 8, true);
          const y1 = view.getFloat32(o + 12, true);
          const lw = view.getFloat32(o + 16, true);
          const rgba = view.getUint32(o + 20, true);
          this.pushLine2D(x0, y0, x1, y1, lw, rgba);
          break;
        }
        case OP.TRI: {
          if (len < 28) break;
          this.ensureBatch(this.whiteTex, 3);
          const [r, g, b, a] = unpackRgba(view.getUint32(o + 24, true));
          const [p0x, p0y] = this.xf(view.getFloat32(o, true), view.getFloat32(o + 4, true));
          const [p1x, p1y] = this.xf(view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          const [p2x, p2y] = this.xf(view.getFloat32(o + 16, true), view.getFloat32(o + 20, true));
          this.pushVert2D(p0x, p0y, 0, 0, r, g, b, a, 0, 0);
          this.pushVert2D(p1x, p1y, 0, 0, r, g, b, a, 0, 0);
          this.pushVert2D(p2x, p2y, 0, 0, r, g, b, a, 0, 0);
          break;
        }
        case OP.POLY: {
          if (len < 12) break;
          const count = view.getUint32(o, true);
          if (count < 2 || count * 8 > len - 12) break;
          const rgba = view.getUint32(o + 4, true);
          const strokeW = view.getFloat32(o + 8, true);
          const pts = new Float32Array(count * 2);
          for (let i = 0; i < count * 2; i++) {
            pts[i] = view.getFloat32(o + 12 + i * 4, true);
          }
          if (strokeW > 0) {
            for (let i = 0; i < count; i++) {
              const j = (i + 1) % count;
              this.pushLine2D(pts[i * 2], pts[i * 2 + 1], pts[j * 2], pts[j * 2 + 1], strokeW, rgba);
            }
          } else if (count >= 3) {
            const tris = triangulatePolygon(pts);
            const [r, g, b, a] = unpackRgba(rgba);
            for (let i = 0; i + 2 < tris.length; i += 3) {
              this.ensureBatch(this.whiteTex, 3);
              for (let k = 0; k < 3; k++) {
                const idx = tris[i + k];
                const [px, py] = this.xf(pts[idx * 2], pts[idx * 2 + 1]);
                this.pushVert2D(px, py, 0, 0, r, g, b, a, 0, 0);
              }
            }
          }
          break;
        }
        case OP.QUADS_2D: {
          if (len < 8) break;
          const vcount = view.getUint32(o, true);
          if (vcount * 20 > len - 8) break;
          const texId = view.getInt32(o + 4, true);
          const entry = texId ? this.textures.get(texId) : null;
          const glTex = entry ? entry.tex : this.whiteTex;
          const flipV = Boolean(entry && entry.isTarget);
          const quadCount = Math.floor(vcount / 4);
          const readV = (idx) => {
            const vo = o + 8 + idx * 20;
            const [px, py] = this.xf(view.getFloat32(vo, true), view.getFloat32(vo + 4, true));
            const u = view.getFloat32(vo + 8, true);
            const vRaw = view.getFloat32(vo + 12, true);
            const v = flipV ? 1.0 - vRaw : vRaw;
            const [r, g, b, a] = unpackRgba(view.getUint32(vo + 16, true));
            return [px, py, u, v, r, g, b, a];
          };
          for (let q = 0; q < quadCount; q++) {
            this.ensureBatch(glTex, 6);
            const v0 = readV(q * 4);
            const v1 = readV(q * 4 + 1);
            const v2 = readV(q * 4 + 2);
            const v3 = readV(q * 4 + 3);
            this.pushVert2D(v0[0], v0[1], v0[2], v0[3], v0[4], v0[5], v0[6], v0[7]);
            this.pushVert2D(v1[0], v1[1], v1[2], v1[3], v1[4], v1[5], v1[6], v1[7]);
            this.pushVert2D(v2[0], v2[1], v2[2], v2[3], v2[4], v2[5], v2[6], v2[7]);
            this.pushVert2D(v0[0], v0[1], v0[2], v0[3], v0[4], v0[5], v0[6], v0[7]);
            this.pushVert2D(v2[0], v2[1], v2[2], v2[3], v2[4], v2[5], v2[6], v2[7]);
            this.pushVert2D(v3[0], v3[1], v3[2], v3[3], v3[4], v3[5], v3[6], v3[7]);
          }
          break;
        }
        case OP.SPRITE: {
          if (len < 40) break;
          const texId = view.getInt32(o, true);
          const entry = this.textures.get(texId);
          if (!entry) break;
          const sx = view.getFloat32(o + 4, true);
          const sy = view.getFloat32(o + 8, true);
          const sw = view.getFloat32(o + 12, true);
          const sh = view.getFloat32(o + 16, true);
          const dx = view.getFloat32(o + 20, true);
          const dy = view.getFloat32(o + 24, true);
          const dw = view.getFloat32(o + 28, true);
          const dh = view.getFloat32(o + 32, true);
          const tint = view.getUint32(o + 36, true);
          const u0 = sx / entry.w;
          const u1 = (sx + sw) / entry.w;
          const v0Raw = sy / entry.h;
          const v1Raw = (sy + sh) / entry.h;
          const v0 = entry.isTarget ? 1.0 - v0Raw : v0Raw;
          const v1 = entry.isTarget ? 1.0 - v1Raw : v1Raw;
          this.pushQuad2D(dx, dy, dx + dw, dy, dx + dw, dy + dh, dx, dy + dh, u0, v0, u1, v1, tint, 0, 0, entry.tex);
          break;
        }
        case OP.TEXT: {
          if (len < 20) break;
          const x = view.getFloat32(o, true);
          const y = view.getFloat32(o + 4, true);
          const size = view.getFloat32(o + 8, true);
          const rgba = view.getUint32(o + 12, true);
          const tlen = view.getUint32(o + 16, true);
          if (tlen > len - 20) break;
          const text = decodeUtf8(bytes, o + 20, tlen);
          const cached = this.textCache.get(text, size);
          if (cached) {
            const gx = x - cached.pad;
            const gy = y - cached.pad;
            this.pushQuad2D(gx, gy, gx + cached.w, gy, gx + cached.w, gy + cached.h, gx, gy + cached.h, 0, 0, 1, 1, rgba, 0, 0, cached.tex);
          }
          break;
        }
        case OP.BEGIN_3D:
          if (len < 128) break;
          this.flush2D();
          this.in3D = true;
          this.viewMat = readMat4(view, o);
          this.projMat = readMat4(view, o + 64);
          break;
        case OP.END_3D:
          this.in3D = false;
          gl.disable(gl.DEPTH_TEST);
          gl.disable(gl.CULL_FACE);
          break;
        case OP.STATE_3D:
          if (len < 4) break;
          this.state3D = view.getUint32(o, true);
          break;
        case OP.AMBIENT_3D:
          if (len < 12) break;
          this.ambient = [view.getFloat32(o, true), view.getFloat32(o + 4, true), view.getFloat32(o + 8, true)];
          break;
        case OP.LIGHT_3D: {
          if (len < 36) break;
          const slot = view.getInt32(o, true);
          if (slot >= 0 && slot < 4) {
            this.lights[slot] = {
              type: view.getInt32(o + 4, true),
              pos: [view.getFloat32(o + 8, true), view.getFloat32(o + 12, true), view.getFloat32(o + 16, true)],
              color: [view.getFloat32(o + 20, true), view.getFloat32(o + 24, true), view.getFloat32(o + 28, true)],
              intensity: view.getFloat32(o + 32, true),
            };
          }
          break;
        }
        case OP.MATERIAL_3D:
          if (len < 16) break;
          this.material = {
            color: unpackRgba(view.getUint32(o, true)),
            spec: view.getFloat32(o + 4, true),
            shininess: view.getFloat32(o + 8, true),
            tex: view.getInt32(o + 12, true),
          };
          break;
        case OP.MESH_CREATE: {
          if (len < 16) break;
          const id = view.getInt32(o, true);
          const usage = view.getInt32(o + 4, true);
          const vcount = view.getUint32(o + 8, true);
          const icount = view.getUint32(o + 12, true);
          if (id <= 0 || vcount === 0 || vcount * 36 + icount * 4 > len - 16) break;
          const prev = this.meshes.get(id);
          if (prev) {
            gl.deleteVertexArray(prev.vao);
            gl.deleteBuffer(prev.vbo);
            if (prev.ibo) gl.deleteBuffer(prev.ibo);
            if (prev.wireIbo) gl.deleteBuffer(prev.wireIbo);
          }
          const vbytes = swizzleVert3DColors(bytes.subarray(o + 16, o + 16 + vcount * 36), vcount);
          const glUsage = usage ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW;
          const vao = gl.createVertexArray();
          const vbo = gl.createBuffer();
          gl.bindVertexArray(vao);
          gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
          gl.bufferData(gl.ARRAY_BUFFER, vbytes, glUsage);
          this.bindVert3DAttribs();
          let ibo = null;
          let indices = null;
          if (icount > 0) {
            indices = new Uint32Array(icount);
            const ibOff = o + 16 + vcount * 36;
            for (let i = 0; i < icount; i++) indices[i] = view.getUint32(ibOff + i * 4, true);
            ibo = gl.createBuffer();
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
            gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, glUsage);
          }
          gl.bindVertexArray(null);
          this.meshes.set(id, { vao, vbo, ibo, vcount, icount, indices, usage: glUsage, wireIbo: null, wireCount: 0 });
          break;
        }
        case OP.MESH_UPDATE: {
          if (len < 12) break;
          const id = view.getInt32(o, true);
          const mesh = this.meshes.get(id);
          if (!mesh) break;
          const vcount = view.getUint32(o + 4, true);
          const icount = view.getUint32(o + 8, true);
          if (vcount === 0 || vcount * 36 + icount * 4 > len - 12) break;
          const vbytes = swizzleVert3DColors(bytes.subarray(o + 12, o + 12 + vcount * 36), vcount);
          gl.bindVertexArray(mesh.vao);
          gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbo);
          gl.bufferData(gl.ARRAY_BUFFER, vbytes, gl.DYNAMIC_DRAW);
          mesh.vcount = vcount;
          if (mesh.wireIbo) {
            gl.deleteBuffer(mesh.wireIbo);
            mesh.wireIbo = null;
            mesh.wireCount = 0;
          }
          if (icount > 0) {
            const indices = new Uint32Array(icount);
            const ibOff = o + 12 + vcount * 36;
            for (let i = 0; i < icount; i++) indices[i] = view.getUint32(ibOff + i * 4, true);
            if (!mesh.ibo) mesh.ibo = gl.createBuffer();
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.ibo);
            gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indices, gl.DYNAMIC_DRAW);
            mesh.indices = indices;
            mesh.icount = icount;
          } else {
            if (mesh.ibo) {
              gl.deleteBuffer(mesh.ibo);
              mesh.ibo = null;
            }
            mesh.indices = null;
            mesh.icount = 0;
          }
          gl.bindVertexArray(null);
          break;
        }
        case OP.MESH_DESTROY: {
          if (len < 4) break;
          const id = view.getInt32(o, true);
          const mesh = this.meshes.get(id);
          if (mesh) {
            gl.deleteVertexArray(mesh.vao);
            gl.deleteBuffer(mesh.vbo);
            if (mesh.ibo) gl.deleteBuffer(mesh.ibo);
            if (mesh.wireIbo) gl.deleteBuffer(mesh.wireIbo);
            this.meshes.delete(id);
          }
          break;
        }
        case OP.DRAW_MESH: {
          if (len < 72) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          const mesh = this.meshes.get(id);
          if (!mesh) break;
          const prim = view.getInt32(o + 4, true);
          const model = readMat4(view, o + 8);
          this.applyState3D();
          if (!this.bindPipelineFor3D(model)) break;
          gl.bindVertexArray(mesh.vao);
          if ((this.state3D & PG_3D_WIREFRAME) && prim === PG_PRIM_TRIS) {
            this.ensureWireframeIbo(mesh);
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.wireIbo);
            gl.drawElements(gl.LINES, mesh.wireCount, gl.UNSIGNED_INT, 0);
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.ibo || null);
          } else if (mesh.icount > 0 && mesh.ibo) {
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.ibo);
            gl.drawElements(this.glPrim(prim), mesh.icount, gl.UNSIGNED_INT, 0);
          } else {
            gl.drawArrays(this.glPrim(prim), 0, mesh.vcount);
          }
          gl.bindVertexArray(null);
          break;
        }
        case OP.DRAW_VERTS_3D: {
          if (len < 72) break;
          this.flush2D();
          const prim = view.getInt32(o, true);
          const vcount = view.getUint32(o + 4, true);
          if (vcount === 0 || vcount * 36 > len - 72) break;
          const model = readMat4(view, o + 8);
          const vbytes = swizzleVert3DColors(bytes.subarray(o + 72, o + 72 + vcount * 36), vcount);
          this.applyState3D();
          if (!this.bindPipelineFor3D(model)) break;
          gl.bindVertexArray(this.vaoImm3D);
          gl.bindBuffer(gl.ARRAY_BUFFER, this.vboImm3D);
          gl.bufferData(gl.ARRAY_BUFFER, vbytes, gl.STREAM_DRAW);
          if ((this.state3D & PG_3D_WIREFRAME) && prim === PG_PRIM_TRIS) {
            const triCount = Math.floor(vcount / 3);
            const lines = new Uint32Array(triCount * 6);
            for (let t = 0; t < triCount; t++) {
              lines[t * 6] = t * 3;
              lines[t * 6 + 1] = t * 3 + 1;
              lines[t * 6 + 2] = t * 3 + 1;
              lines[t * 6 + 3] = t * 3 + 2;
              lines[t * 6 + 4] = t * 3 + 2;
              lines[t * 6 + 5] = t * 3;
            }
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.iboImmWire);
            gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, lines, gl.STREAM_DRAW);
            gl.drawElements(gl.LINES, lines.length, gl.UNSIGNED_INT, 0);
            gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, null);
          } else {
            gl.drawArrays(this.glPrim(prim), 0, vcount);
          }
          gl.bindVertexArray(null);
          break;
        }
        case OP.SHADER_CREATE: {
          if (len < 16) break;
          const id = view.getInt32(o, true);
          const hasVert = view.getUint32(o + 4, true);
          const vlen = view.getUint32(o + 8, true);
          const flen = view.getUint32(o + 12, true);
          if (id <= 0 || vlen + flen > len - 16) break;
          const prev = this.shaders.get(id);
          if (prev && prev.prog) gl.deleteProgram(prev.prog);
          const vertSrc = hasVert ? decodeUtf8(bytes, o + 16, vlen) : FULLSCREEN_VERT_SRC;
          const fragSrc = decodeUtf8(bytes, o + 16 + vlen, flen);
          const prog = this.compileProgram(vertSrc, fragSrc, `#${id}`);
          this.shaders.set(id, { prog, uniforms: new Map(), locCache: new Map() });
          break;
        }
        case OP.SHADER_USE:
          if (len < 4) break;
          this.flush2D();
          this.activeShader = view.getInt32(o, true);
          break;
        case OP.SHADER_DESTROY: {
          if (len < 4) break;
          const id = view.getInt32(o, true);
          const sh = this.shaders.get(id);
          if (sh) {
            if (sh.prog) gl.deleteProgram(sh.prog);
            this.shaders.delete(id);
          }
          if (this.activeShader === id) this.activeShader = 0;
          break;
        }
        case OP.DRAW_FULLSCREEN: {
          this.flush2D();
          const sh = this.shaders.get(this.activeShader);
          if (!sh || !sh.prog) break;
          gl.disable(gl.DEPTH_TEST);
          gl.disable(gl.CULL_FACE);
          this.applyBlend2D();
          this.applyScissor();
          gl.viewport(0, 0, this.viewportW, this.viewportH);
          gl.useProgram(sh.prog);
          this.bindStandardUniforms(sh, IDENTITY_MAT4);
          this.bindCustomShaderUniforms(sh);
          gl.bindVertexArray(this.vaoFullscreen);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
          gl.bindVertexArray(null);
          break;
        }
        case OP.UNIFORM_F: {
          if (len < 12) break;
          const shaderId = view.getInt32(o, true);
          const count = view.getUint32(o + 4, true);
          if (!(count === 1 || count === 2 || count === 3 || count === 4 || count === 16)) break;
          const nOff = o + 8 + count * 4;
          if (12 + count * 4 > len) break;
          const nlen = view.getUint32(nOff, true);
          if (nlen > len - (12 + count * 4)) break;
          const vals = new Float32Array(count);
          for (let i = 0; i < count; i++) vals[i] = view.getFloat32(o + 8 + i * 4, true);
          const name = decodeUtf8(bytes, nOff + 4, nlen);
          const sh = this.shaders.get(shaderId);
          if (sh && name) sh.uniforms.set(name, { kind: "f", vals });
          break;
        }
        case OP.UNIFORM_I: {
          if (len < 12) break;
          const shaderId = view.getInt32(o, true);
          const val = view.getInt32(o + 4, true);
          const nlen = view.getUint32(o + 8, true);
          if (nlen > len - 12) break;
          const name = decodeUtf8(bytes, o + 12, nlen);
          const sh = this.shaders.get(shaderId);
          if (sh && name) sh.uniforms.set(name, { kind: "i", val });
          break;
        }
        case OP.UNIFORM_TEX: {
          if (len < 16) break;
          const shaderId = view.getInt32(o, true);
          const slot = view.getInt32(o + 4, true);
          const texId = view.getInt32(o + 8, true);
          const nlen = view.getUint32(o + 12, true);
          if (slot < 0 || slot >= 8 || nlen > len - 16) break;
          const name = decodeUtf8(bytes, o + 16, nlen);
          const sh = this.shaders.get(shaderId);
          if (sh && name) sh.uniforms.set(name, { kind: "tex", slot, texId });
          break;
        }
        case OP.TARGET_CREATE: {
          if (len < 20) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          const texId = view.getInt32(o + 4, true);
          const w = view.getInt32(o + 8, true);
          const h = view.getInt32(o + 12, true);
          const hasDepth = view.getInt32(o + 16, true) !== 0;
          if (id <= 0 || texId <= 0 || w <= 0 || h <= 0 || w > 2048 || h > 2048) break;
          const prevTgt = this.targets.get(id);
          if (prevTgt) {
            if (this.activeTarget === id) this.activeTarget = 0;
            gl.deleteFramebuffer(prevTgt.fbo);
            if (prevTgt.rbo) gl.deleteRenderbuffer(prevTgt.rbo);
            const oldTex = this.textures.get(prevTgt.texId);
            if (oldTex) {
              gl.deleteTexture(oldTex.tex);
              this.textures.delete(prevTgt.texId);
            }
          }
          const prevTex = this.textures.get(texId);
          if (prevTex && !prevTex.isTarget) gl.deleteTexture(prevTex.tex);
          const tex = gl.createTexture();
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
          gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
          const fbo = gl.createFramebuffer();
          gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
          gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
          let rbo = null;
          if (hasDepth) {
            rbo = gl.createRenderbuffer();
            gl.bindRenderbuffer(gl.RENDERBUFFER, rbo);
            gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, w, h);
            gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, rbo);
          }
          const prevFbo = this.activeTarget ? (this.targets.get(this.activeTarget)?.fbo || null) : null;
          gl.bindFramebuffer(gl.FRAMEBUFFER, prevFbo);
          this.textures.set(texId, { tex, w, h, isTarget: true });
          this.targets.set(id, { fbo, rbo, texId, w, h });
          break;
        }
        case OP.TARGET_BIND: {
          if (len < 4) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          if (id === 0) {
            this.activeTarget = 0;
            this.viewportW = this.width;
            this.viewportH = this.height;
            gl.bindFramebuffer(gl.FRAMEBUFFER, null);
          } else {
            const tgt = this.targets.get(id);
            if (tgt) {
              this.activeTarget = id;
              this.viewportW = tgt.w;
              this.viewportH = tgt.h;
              gl.bindFramebuffer(gl.FRAMEBUFFER, tgt.fbo);
            }
          }
          gl.viewport(0, 0, this.viewportW, this.viewportH);
          break;
        }
        case OP.TARGET_DESTROY: {
          if (len < 4) break;
          this.flush2D();
          const id = view.getInt32(o, true);
          const tgt = this.targets.get(id);
          if (tgt) {
            if (this.activeTarget === id) {
              this.activeTarget = 0;
              this.viewportW = this.width;
              this.viewportH = this.height;
              gl.bindFramebuffer(gl.FRAMEBUFFER, null);
            }
            gl.deleteFramebuffer(tgt.fbo);
            if (tgt.rbo) gl.deleteRenderbuffer(tgt.rbo);
            const texEntry = this.textures.get(tgt.texId);
            if (texEntry) {
              gl.deleteTexture(texEntry.tex);
              this.textures.delete(tgt.texId);
            }
            this.targets.delete(id);
          }
          break;
        }
        case OP.CONTROL_SPEC: {
          if (this.onControlSpec) {
            const spec = decodeControlSpec(bytes, view, o, len);
            if (spec) this.onControlSpec(spec);
          }
          break;
        }
        default:
          break;
      }
    }
    this.flush2D();
    return parsed;
  }

  deleteSessionResources() {
    const gl = this.gl;
    for (const e of this.textures.values()) gl.deleteTexture(e.tex);
    this.textures.clear();
    for (const m of this.meshes.values()) {
      gl.deleteVertexArray(m.vao);
      gl.deleteBuffer(m.vbo);
      if (m.ibo) gl.deleteBuffer(m.ibo);
      if (m.wireIbo) gl.deleteBuffer(m.wireIbo);
    }
    this.meshes.clear();
    for (const s of this.shaders.values()) {
      if (s.prog) gl.deleteProgram(s.prog);
    }
    this.shaders.clear();
    for (const t of this.targets.values()) {
      gl.deleteFramebuffer(t.fbo);
      if (t.rbo) gl.deleteRenderbuffer(t.rbo);
    }
    this.targets.clear();
  }

  resetSession() {
    const gl = this.gl;
    this.flush2D();
    this.deleteSessionResources();
    this.activeTarget = 0;
    this.activeShader = 0;
    this.viewportW = this.width;
    this.viewportH = this.height;
    this.blendMode = PG_BLEND_ALPHA;
    this.clipRect = null;
    this.xform = [1, 0, 0, 1, 0, 0];
    this.stateStack.length = 0;
    this.in3D = false;
    this.state3D = PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT;
    this.ambient = [0.18, 0.18, 0.2];
    this.lights = [
      { type: 1, pos: [-0.4, -0.8, -0.5], color: [1, 1, 1], intensity: 1.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
      { type: 0, pos: [0, 0, 0], color: [1, 1, 1], intensity: 0.0 },
    ];
    this.material = { color: [1, 1, 1, 1], spec: 0.35, shininess: 32.0, tex: 0 };
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.disable(gl.SCISSOR_TEST);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(0, 0, 0, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  dispose() {
    const gl = this.gl;
    this.deleteSessionResources();
    if (this.textCache) this.textCache.dispose();
    if (this.prog2D) gl.deleteProgram(this.prog2D);
    if (this.prog3D) gl.deleteProgram(this.prog3D);
    if (this.vao2D) gl.deleteVertexArray(this.vao2D);
    if (this.vbo2D) gl.deleteBuffer(this.vbo2D);
    if (this.vaoImm3D) gl.deleteVertexArray(this.vaoImm3D);
    if (this.vboImm3D) gl.deleteBuffer(this.vboImm3D);
    if (this.iboImmWire) gl.deleteBuffer(this.iboImmWire);
    if (this.vaoFullscreen) gl.deleteVertexArray(this.vaoFullscreen);
    if (this.whiteTex) gl.deleteTexture(this.whiteTex);
    if (this.blitTex) gl.deleteTexture(this.blitTex);
  }
}

function decodeControlSpec(bytes, view, o, len) {
  if (len < 48) return null;
  const kind = view.getUint32(o, true);
  const minV = view.getFloat64(o + 4, true);
  const maxV = view.getFloat64(o + 12, true);
  const value = view.getFloat64(o + 20, true);
  const step = view.getFloat64(o + 28, true);
  const idLen = view.getUint32(o + 36, true);
  const labelLen = view.getUint32(o + 40, true);
  const optsLen = view.getUint32(o + 44, true);
  if (idLen + labelLen + optsLen > len - 48) return null;
  const id = decodeUtf8(bytes, o + 48, idLen);
  const label = decodeUtf8(bytes, o + 48 + idLen, labelLen);
  const opts = decodeUtf8(bytes, o + 48 + idLen + labelLen, optsLen);
  return { kind, minV, maxV, value, step, id, label, opts };
}

// Canvas2D fallback renderer for Tier 1 + Tier 2 when WebGL2 is unavailable.
export class Canvas2DRenderer {
  constructor(canvas, ctx, opts = {}) {
    this.canvas = canvas;
    this.ctx = ctx;
    this.kind = "canvas2d";
    this.caps = PG_CAP_2D | PG_CAP_CONTROLS;
    this.onInit = opts.onInit || null;
    this.onControlSpec = opts.onControlSpec || null;
    this.onError = opts.onError || null;
    this.width = canvas.width || 640;
    this.height = canvas.height || 480;
    this.initFlags = 0;
    this.title = "";
    this.textures = new Map();
    this.blitOff = null;
    this.warned3D = false;
    this.clipDepth = 0;
    this.clipStack = [];
  }

  resize(w, h) {
    const rw = Math.max(1, Math.min(2048, Math.round(w)));
    const rh = Math.max(1, Math.min(2048, Math.round(h)));
    this.width = rw;
    this.height = rh;
    if (this.canvas.width !== rw || this.canvas.height !== rh) {
      this.canvas.width = rw;
      this.canvas.height = rh;
    }
  }

  setFrameMeta() {}

  makeOffscreen(w, h) {
    if (typeof document !== "undefined") {
      const c = document.createElement("canvas");
      c.width = w;
      c.height = h;
      return { canvas: c, ctx: c.getContext("2d") };
    }
    return null;
  }

  getBlitOffscreen(w, h) {
    if (!this.blitOff) {
      this.blitOff = this.makeOffscreen(w, h);
    } else if (this.blitOff.canvas.width !== w || this.blitOff.canvas.height !== h) {
      this.blitOff.canvas.width = w;
      this.blitOff.canvas.height = h;
    }
    return this.blitOff;
  }

  putPixelsOn(off, x, y, w, h, pix) {
    if (!off || !off.ctx) return;
    const img = off.ctx.createImageData(w, h);
    img.data.set(pix);
    off.ctx.putImageData(img, x, y);
  }

  executeFrame(cmdBuf) {
    const parsed = parsePgfx(cmdBuf);
    const { bytes, view, commands } = parsed;
    const ctx = this.ctx;

    for (const cmd of commands) {
      const o = cmd.offset;
      const len = cmd.length;
      switch (cmd.op) {
        case OP.INIT: {
          if (len < 16) break;
          const w = Math.max(1, Math.min(2048, view.getInt32(o, true)));
          const h = Math.max(1, Math.min(2048, view.getInt32(o + 4, true)));
          const flags = view.getUint32(o + 8, true);
          const tlen = view.getUint32(o + 12, true);
          const title = tlen <= len - 16 ? decodeUtf8(bytes, o + 16, tlen) : "";
          this.width = w;
          this.height = h;
          this.initFlags = flags;
          this.title = title;
          if (this.canvas.width !== w || this.canvas.height !== h) {
            this.canvas.width = w;
            this.canvas.height = h;
            this.clipDepth = 0;
            this.clipStack.length = 0;
          }
          if (this.onInit) this.onInit({ width: w, height: h, flags, title });
          break;
        }
        case OP.CLEAR: {
          if (len < 4) break;
          ctx.save();
          ctx.setTransform(1, 0, 0, 1, 0, 0);
          ctx.globalCompositeOperation = "copy";
          ctx.fillStyle = rgbaCss(view.getUint32(o, true));
          ctx.fillRect(0, 0, this.width, this.height);
          ctx.restore();
          break;
        }
        case OP.BLEND: {
          if (len < 4) break;
          const m = view.getInt32(o, true);
          ctx.globalCompositeOperation =
            m === PG_BLEND_ADD ? "lighter" :
            m === PG_BLEND_MULTIPLY ? "multiply" :
            m === PG_BLEND_NONE ? "copy" : "source-over";
          break;
        }
        case OP.CLIP: {
          if (len < 16) break;
          ctx.save();
          this.clipDepth++;
          ctx.beginPath();
          ctx.rect(view.getFloat32(o, true), view.getFloat32(o + 4, true), view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          ctx.clip();
          break;
        }
        case OP.UNCLIP: {
          const floor = this.clipStack.length > 0 ? this.clipStack[this.clipStack.length - 1] : 0;
          while (this.clipDepth > floor) {
            ctx.restore();
            this.clipDepth--;
          }
          break;
        }
        case OP.SAVE:
          if (this.clipStack.length < 64) {
            this.clipStack.push(this.clipDepth);
            ctx.save();
          }
          break;
        case OP.RESTORE:
          if (this.clipStack.length > 0) {
            const prevDepth = this.clipStack.pop();
            while (this.clipDepth > prevDepth) {
              ctx.restore();
              this.clipDepth--;
            }
            ctx.restore();
          }
          break;
        case OP.TRANSLATE:
          if (len < 8) break;
          ctx.translate(view.getFloat32(o, true), view.getFloat32(o + 4, true));
          break;
        case OP.ROTATE:
          if (len < 4) break;
          ctx.rotate(view.getFloat32(o, true));
          break;
        case OP.SCALE:
          if (len < 8) break;
          ctx.scale(view.getFloat32(o, true), view.getFloat32(o + 4, true));
          break;
        case OP.BLIT: {
          if (len < 28) break;
          const w = view.getInt32(o, true);
          const h = view.getInt32(o + 4, true);
          const filter = view.getInt32(o + 8, true);
          const dx = view.getFloat32(o + 12, true);
          const dy = view.getFloat32(o + 16, true);
          const dw = view.getFloat32(o + 20, true);
          const dh = view.getFloat32(o + 24, true);
          if (w <= 0 || h <= 0 || w > 2048 || h > 2048 || len < 28 + w * h * 4) break;
          const pix = bytes.subarray(o + 28, o + 28 + w * h * 4);
          const off = this.getBlitOffscreen(w, h);
          if (off) {
            this.putPixelsOn(off, 0, 0, w, h, pix);
            ctx.save();
            ctx.setTransform(1, 0, 0, 1, 0, 0);
            ctx.imageSmoothingEnabled = Boolean(filter);
            ctx.drawImage(off.canvas, 0, 0, w, h, dx, dy, dw, dh);
            ctx.restore();
          }
          break;
        }
        case OP.TEX_CREATE: {
          if (len < 20) break;
          const id = view.getInt32(o, true);
          const w = view.getInt32(o + 4, true);
          const h = view.getInt32(o + 8, true);
          const filter = view.getInt32(o + 12, true);
          const hasPixels = view.getUint32(o + 16, true);
          if (id <= 0 || w <= 0 || h <= 0 || w > 2048 || h > 2048 || (hasPixels && len < 20 + w * h * 4)) break;
          const off = this.makeOffscreen(w, h);
          if (off && hasPixels) {
            this.putPixelsOn(off, 0, 0, w, h, bytes.subarray(o + 20, o + 20 + w * h * 4));
          }
          this.textures.set(id, { off, w, h, filter });
          break;
        }
        case OP.TEX_UPDATE: {
          if (len < 20) break;
          const id = view.getInt32(o, true);
          const entry = this.textures.get(id);
          if (!entry || !entry.off) break;
          const x = view.getInt32(o + 4, true);
          const y = view.getInt32(o + 8, true);
          const w = view.getInt32(o + 12, true);
          const h = view.getInt32(o + 16, true);
          if (x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > entry.w || y + h > entry.h || len < 20 + w * h * 4) break;
          this.putPixelsOn(entry.off, x, y, w, h, bytes.subarray(o + 20, o + 20 + w * h * 4));
          break;
        }
        case OP.TEX_DESTROY:
          if (len < 4) break;
          this.textures.delete(view.getInt32(o, true));
          break;
        case OP.RECT:
          if (len < 20) break;
          ctx.fillStyle = rgbaCss(view.getUint32(o + 16, true));
          ctx.fillRect(view.getFloat32(o, true), view.getFloat32(o + 4, true), view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          break;
        case OP.RECT_STROKE:
          if (len < 24) break;
          ctx.strokeStyle = rgbaCss(view.getUint32(o + 20, true));
          ctx.lineWidth = Math.max(view.getFloat32(o + 16, true), 0.5);
          ctx.strokeRect(view.getFloat32(o, true), view.getFloat32(o + 4, true), view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          break;
        case OP.CIRCLE: {
          if (len < 16) break;
          const r = view.getFloat32(o + 8, true);
          if (r <= 0) break;
          ctx.fillStyle = rgbaCss(view.getUint32(o + 12, true));
          ctx.beginPath();
          ctx.arc(view.getFloat32(o, true), view.getFloat32(o + 4, true), r, 0, Math.PI * 2);
          ctx.fill();
          break;
        }
        case OP.CIRCLE_STROKE: {
          if (len < 20) break;
          const r = view.getFloat32(o + 8, true);
          if (r <= 0) break;
          ctx.strokeStyle = rgbaCss(view.getUint32(o + 16, true));
          ctx.lineWidth = Math.max(view.getFloat32(o + 12, true), 0.5);
          ctx.beginPath();
          ctx.arc(view.getFloat32(o, true), view.getFloat32(o + 4, true), r, 0, Math.PI * 2);
          ctx.stroke();
          break;
        }
        case OP.LINE:
          if (len < 24) break;
          ctx.strokeStyle = rgbaCss(view.getUint32(o + 20, true));
          ctx.lineWidth = Math.max(view.getFloat32(o + 16, true), 0.5);
          ctx.beginPath();
          ctx.moveTo(view.getFloat32(o, true), view.getFloat32(o + 4, true));
          ctx.lineTo(view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          ctx.stroke();
          break;
        case OP.TRI:
          if (len < 28) break;
          ctx.fillStyle = rgbaCss(view.getUint32(o + 24, true));
          ctx.beginPath();
          ctx.moveTo(view.getFloat32(o, true), view.getFloat32(o + 4, true));
          ctx.lineTo(view.getFloat32(o + 8, true), view.getFloat32(o + 12, true));
          ctx.lineTo(view.getFloat32(o + 16, true), view.getFloat32(o + 20, true));
          ctx.closePath();
          ctx.fill();
          break;
        case OP.POLY: {
          if (len < 12) break;
          const count = view.getUint32(o, true);
          if (count < 2 || count * 8 > len - 12) break;
          const rgba = view.getUint32(o + 4, true);
          const sw = view.getFloat32(o + 8, true);
          ctx.beginPath();
          ctx.moveTo(view.getFloat32(o + 12, true), view.getFloat32(o + 16, true));
          for (let i = 1; i < count; i++) {
            ctx.lineTo(view.getFloat32(o + 12 + i * 8, true), view.getFloat32(o + 16 + i * 8, true));
          }
          ctx.closePath();
          if (sw > 0) {
            ctx.strokeStyle = rgbaCss(rgba);
            ctx.lineWidth = sw;
            ctx.stroke();
          } else {
            ctx.fillStyle = rgbaCss(rgba);
            ctx.fill();
          }
          break;
        }
        case OP.QUADS_2D: {
          if (len < 8) break;
          const vcount = view.getUint32(o, true);
          if (vcount * 20 > len - 8) break;
          const quadCount = Math.floor(vcount / 4);
          for (let q = 0; q < quadCount; q++) {
            const vo = o + 8 + q * 80;
            ctx.fillStyle = rgbaCss(view.getUint32(vo + 16, true));
            ctx.beginPath();
            ctx.moveTo(view.getFloat32(vo, true), view.getFloat32(vo + 4, true));
            ctx.lineTo(view.getFloat32(vo + 20, true), view.getFloat32(vo + 24, true));
            ctx.lineTo(view.getFloat32(vo + 40, true), view.getFloat32(vo + 44, true));
            ctx.lineTo(view.getFloat32(vo + 60, true), view.getFloat32(vo + 64, true));
            ctx.closePath();
            ctx.fill();
          }
          break;
        }
        case OP.SPRITE: {
          if (len < 40) break;
          const entry = this.textures.get(view.getInt32(o, true));
          if (!entry || !entry.off) break;
          ctx.imageSmoothingEnabled = Boolean(entry.filter);
          ctx.drawImage(
            entry.off.canvas,
            view.getFloat32(o + 4, true), view.getFloat32(o + 8, true),
            view.getFloat32(o + 12, true), view.getFloat32(o + 16, true),
            view.getFloat32(o + 20, true), view.getFloat32(o + 24, true),
            view.getFloat32(o + 28, true), view.getFloat32(o + 32, true)
          );
          break;
        }
        case OP.TEXT: {
          if (len < 20) break;
          const x = view.getFloat32(o, true);
          const y = view.getFloat32(o + 4, true);
          const size = Math.max(6, view.getFloat32(o + 8, true));
          const rgba = view.getUint32(o + 12, true);
          const tlen = view.getUint32(o + 16, true);
          if (tlen > len - 20) break;
          const text = decodeUtf8(bytes, o + 20, tlen);
          ctx.fillStyle = rgbaCss(rgba);
          ctx.font = `${Math.round(size)}px ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`;
          ctx.textBaseline = "top";
          ctx.fillText(text, x, y);
          break;
        }
        case OP.CONTROL_SPEC: {
          if (this.onControlSpec) {
            const spec = decodeControlSpec(bytes, view, o, len);
            if (spec) this.onControlSpec(spec);
          }
          break;
        }
        case OP.BEGIN_3D:
        case OP.SHADER_CREATE:
        case OP.TARGET_CREATE:
          if (!this.warned3D) {
            this.warned3D = true;
            if (this.onError) {
              this.onError("[playground] WebGL2 is unavailable; 3D and custom shader commands are skipped\n");
            }
          }
          break;
        default:
          break;
      }
    }
    return parsed;
  }

  resetSession() {
    this.textures.clear();
    this.warned3D = false;
    while (this.clipStack.length > 0) {
      const prevDepth = this.clipStack.pop();
      while (this.clipDepth > prevDepth) {
        this.ctx.restore();
        this.clipDepth--;
      }
      this.ctx.restore();
    }
    while (this.clipDepth > 0) {
      this.ctx.restore();
      this.clipDepth--;
    }
    this.ctx.setTransform(1, 0, 0, 1, 0, 0);
    this.ctx.globalCompositeOperation = "source-over";
    this.ctx.clearRect(0, 0, this.width, this.height);
  }

  dispose() {
    this.textures.clear();
    this.blitOff = null;
  }
}

export function createRenderer(canvas, opts = {}) {
  const glAttrs = {
    alpha: false,
    depth: true,
    antialias: opts.antialias !== false,
    preserveDrawingBuffer: true,
    powerPreference: "high-performance",
  };
  let gl = null;
  try {
    gl = canvas.getContext("webgl2", glAttrs);
  } catch {
    gl = null;
  }
  if (gl) {
    return new WebGL2Renderer(canvas, gl, opts);
  }
  const ctx = canvas.getContext("2d");
  if (ctx) {
    return new Canvas2DRenderer(canvas, ctx, opts);
  }
  throw new Error("Could not acquire WebGL2 or Canvas2D context");
}

// Map DOM KeyboardEvent.code / key to canonical PG_KEY_* codes from playground.h.
export function mapDomKeyToPgKey(code, key) {
  if (code) {
    if (code.startsWith("Key") && code.length === 4) return code.charCodeAt(3);
    if (code.startsWith("Digit") && code.length === 6) return code.charCodeAt(5);
    switch (code) {
      case "Space": return 32;
      case "Escape": return 256;
      case "Enter": case "NumpadEnter": return 257;
      case "Tab": return 258;
      case "Backspace": return 259;
      case "ArrowLeft": return 260;
      case "ArrowRight": return 261;
      case "ArrowUp": return 262;
      case "ArrowDown": return 263;
      case "ShiftLeft": case "ShiftRight": return 264;
      case "ControlLeft": case "ControlRight": return 265;
      case "AltLeft": case "AltRight": return 266;
      case "Home": return 267;
      case "End": return 268;
      case "PageUp": return 269;
      case "PageDown": return 270;
      default:
        if (/^F([1-9]|1[0-2])$/.test(code)) {
          return 289 + Number(code.slice(1));
        }
    }
  }
  if (typeof key === "string" && key.length === 1) {
    const ch = key.toUpperCase().charCodeAt(0);
    if (ch >= 32 && ch <= 126) return ch;
  }
  return 0;
}

function eventMods(e) {
  return (e.shiftKey ? 1 : 0) | (e.ctrlKey ? 2 : 0) | (e.altKey ? 4 : 0) | (e.metaKey ? 8 : 0);
}

// Tracks keyboard, mouse, wheel, and resize input for an interactive canvas.
export class InputTracker {
  constructor(canvas) {
    this.canvas = canvas;
    this.keysDown = new Set();
    this.events = [];
    this.mouseX = 0;
    this.mouseY = 0;
    this.hasMousePos = false;
    this.mouseDx = 0;
    this.mouseDy = 0;
    this.mouseWheel = 0;
    this.mouseButtons = 0;
    this.resizable = false;
    this.resizeWidth = 0;
    this.resizeHeight = 0;
    this.attached = false;
    this.bindHandlers();
  }

  bindHandlers() {
    const pushEv = (ev) => {
      if (this.events.length >= 256) this.events.shift();
      this.events.push(ev);
    };
    const canvasCoords = (e) => {
      const rect = this.canvas.getBoundingClientRect();
      const sx = rect.width > 0 ? this.canvas.width / rect.width : 1;
      const sy = rect.height > 0 ? this.canvas.height / rect.height : 1;
      return [(e.clientX - rect.left) * sx, (e.clientY - rect.top) * sy];
    };
    const mapButtons = (b) => ((b & 1) ? 1 : 0) | ((b & 2) ? 2 : 0) | ((b & 4) ? 4 : 0);

    this.onKeyDown = (e) => {
      const code = mapDomKeyToPgKey(e.code, e.key);
      if (code === 256) {
        // Escape releases canvas keyboard focus back to the playground; emit the event without latching keysDown.
        pushEv({ type: 1, code, mods: eventMods(e), codepoint: 0, x: this.mouseX, y: this.mouseY, dx: 0, dy: 0 });
        this.canvas.blur();
        return;
      }
      if (code === 32 || (code >= 260 && code <= 263) || code === 269 || code === 270) {
        e.preventDefault();
      }
      if (code) {
        this.keysDown.add(code);
        pushEv({ type: 1, code, mods: eventMods(e), codepoint: 0, x: this.mouseX, y: this.mouseY, dx: 0, dy: 0 });
      }
      if (e.key && e.key.length === 1 && !e.ctrlKey && !e.metaKey) {
        pushEv({ type: 3, code, mods: eventMods(e), codepoint: e.key.codePointAt(0) || 0, x: this.mouseX, y: this.mouseY, dx: 0, dy: 0 });
      }
    };
    this.onKeyUp = (e) => {
      const code = mapDomKeyToPgKey(e.code, e.key);
      if (code) {
        this.keysDown.delete(code);
        pushEv({ type: 2, code, mods: eventMods(e), codepoint: 0, x: this.mouseX, y: this.mouseY, dx: 0, dy: 0 });
      }
    };
    this.onBlur = () => {
      this.keysDown.clear();
      this.mouseButtons = 0;
      this.hasMousePos = false;
    };
    this.onMouseMove = (e) => {
      const [x, y] = canvasCoords(e);
      const dx = this.hasMousePos ? x - this.mouseX : 0;
      const dy = this.hasMousePos ? y - this.mouseY : 0;
      this.mouseX = x;
      this.mouseY = y;
      this.hasMousePos = true;
      this.mouseDx += dx;
      this.mouseDy += dy;
      this.mouseButtons = mapButtons(e.buttons);
      pushEv({ type: 4, code: 0, mods: eventMods(e), codepoint: 0, x, y, dx, dy });
    };
    this.onMouseDown = (e) => {
      this.canvas.focus({ preventScroll: true });
      const [x, y] = canvasCoords(e);
      this.mouseX = x;
      this.mouseY = y;
      this.hasMousePos = true;
      this.mouseButtons = mapButtons(e.buttons);
      const btn = e.button === 0 ? 1 : e.button === 2 ? 2 : e.button === 1 ? 4 : 0;
      pushEv({ type: 5, code: btn, mods: eventMods(e), codepoint: 0, x, y, dx: 0, dy: 0 });
    };
    this.onMouseUp = (e) => {
      if (this.mouseButtons === 0) return;
      const [x, y] = canvasCoords(e);
      this.mouseX = x;
      this.mouseY = y;
      this.mouseButtons = mapButtons(e.buttons);
      const btn = e.button === 0 ? 1 : e.button === 2 ? 2 : e.button === 1 ? 4 : 0;
      pushEv({ type: 6, code: btn, mods: eventMods(e), codepoint: 0, x, y, dx: 0, dy: 0 });
    };
    this.onWheel = (e) => {
      e.preventDefault();
      const dy = -Math.sign(e.deltaY || 0);
      this.mouseWheel += dy;
      pushEv({ type: 7, code: 0, mods: eventMods(e), codepoint: 0, x: this.mouseX, y: this.mouseY, dx: 0, dy });
    };
    this.onContextMenu = (e) => {
      e.preventDefault();
    };
    this.onResize = (w, h) => {
      const rw = Math.max(64, Math.min(2048, Math.round(w)));
      const rh = Math.max(64, Math.min(2048, Math.round(h)));
      if (rw === this.resizeWidth && rh === this.resizeHeight) return;
      this.resizeWidth = rw;
      this.resizeHeight = rh;
      pushEv({ type: 8, code: 0, mods: 0, codepoint: 0, x: rw, y: rh, dx: 0, dy: 0 });
    };
  }

  attach() {
    if (this.attached || !this.canvas) return;
    this.attached = true;
    this.canvas.addEventListener("keydown", this.onKeyDown);
    this.canvas.addEventListener("keyup", this.onKeyUp);
    this.canvas.addEventListener("blur", this.onBlur);
    this.canvas.addEventListener("mousemove", this.onMouseMove);
    this.canvas.addEventListener("mousedown", this.onMouseDown);
    window.addEventListener("mouseup", this.onMouseUp);
    this.canvas.addEventListener("wheel", this.onWheel, { passive: false });
    this.canvas.addEventListener("contextmenu", this.onContextMenu);
  }

  detach() {
    if (!this.attached || !this.canvas) return;
    this.attached = false;
    this.canvas.removeEventListener("keydown", this.onKeyDown);
    this.canvas.removeEventListener("keyup", this.onKeyUp);
    this.canvas.removeEventListener("blur", this.onBlur);
    this.canvas.removeEventListener("mousemove", this.onMouseMove);
    this.canvas.removeEventListener("mousedown", this.onMouseDown);
    window.removeEventListener("mouseup", this.onMouseUp);
    this.canvas.removeEventListener("wheel", this.onWheel);
    this.canvas.removeEventListener("contextmenu", this.onContextMenu);
  }

  reset() {
    this.keysDown.clear();
    this.events.length = 0;
    this.hasMousePos = false;
    this.mouseDx = 0;
    this.mouseDy = 0;
    this.mouseWheel = 0;
    this.mouseButtons = 0;
    this.resizable = false;
    this.resizeWidth = 0;
    this.resizeHeight = 0;
  }

  drainSnapshot({ caps, dt, time, stop = false, controls = [] }) {
    const snap = {
      stop,
      caps,
      width: this.resizable ? this.resizeWidth : 0,
      height: this.resizable ? this.resizeHeight : 0,
      dt,
      time,
      mouseX: this.mouseX,
      mouseY: this.mouseY,
      mouseDx: this.mouseDx,
      mouseDy: this.mouseDy,
      mouseWheel: this.mouseWheel,
      mouseButtons: this.mouseButtons,
      keysDown: Array.from(this.keysDown),
      events: this.events.splice(0, this.events.length),
      controls,
    };
    this.mouseDx = 0;
    this.mouseDy = 0;
    this.mouseWheel = 0;
    return snap;
  }
}

// Declarative interactive controls strip backed by OP_CONTROL_SPEC commands.
export class ControlsStrip {
  constructor(container) {
    this.container = container;
    this.items = new Map();
    this.pendingClicks = new Set();
  }

  clear() {
    this.items.clear();
    this.pendingClicks.clear();
    if (this.container) {
      this.container.innerHTML = "";
      this.container.classList.add("hidden");
    }
  }

  registerSpec(spec) {
    if (!spec || !spec.id) return;
    const prev = this.items.get(spec.id);
    if (prev) {
      if (prev.kind === spec.kind) return;
      if (prev.el && prev.el.remove) prev.el.remove();
      this.pendingClicks.delete(spec.id);
    }
    const state = {
      id: spec.id,
      kind: spec.kind,
      value: spec.value,
      minV: spec.minV,
      maxV: spec.maxV,
      step: spec.step,
      el: null,
    };
    this.items.set(spec.id, state);
    if (!this.container) return;
    this.container.classList.remove("hidden");

    const wrap = document.createElement("div");
    wrap.className = "gfx-ctrl";
    wrap.dataset.ctrlId = spec.id;
    state.el = wrap;

    if (spec.kind === PG_CTRL_SLIDER_F || spec.kind === PG_CTRL_SLIDER_I) {
      const lbl = document.createElement("label");
      lbl.className = "gfx-ctrl-label";
      const title = document.createElement("span");
      title.className = "gfx-ctrl-name";
      title.textContent = spec.label || spec.id;
      const valEl = document.createElement("span");
      valEl.className = "gfx-ctrl-val";
      const fmt = (v) =>
        spec.kind === PG_CTRL_SLIDER_I
          ? String(Math.round(v))
          : Number(v).toFixed(spec.step > 0 && spec.step < 0.01 ? 3 : 2);
      valEl.textContent = fmt(spec.value);
      const input = document.createElement("input");
      input.type = "range";
      input.className = "gfx-ctrl-range";
      input.min = String(spec.minV);
      input.max = String(spec.maxV);
      input.step = String(spec.kind === PG_CTRL_SLIDER_I ? 1 : (spec.step > 0 ? spec.step : "any"));
      input.value = String(spec.value);
      input.addEventListener("input", () => {
        const v = Number(input.value);
        state.value = v;
        valEl.textContent = fmt(v);
      });
      lbl.append(title, input, valEl);
      wrap.append(lbl);
    } else if (spec.kind === PG_CTRL_CHECKBOX) {
      const lbl = document.createElement("label");
      lbl.className = "gfx-ctrl-check";
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = spec.value !== 0;
      input.addEventListener("change", () => {
        state.value = input.checked ? 1 : 0;
      });
      const title = document.createElement("span");
      title.textContent = spec.label || spec.id;
      lbl.append(input, title);
      wrap.append(lbl);
    } else if (spec.kind === PG_CTRL_BUTTON) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-xs btn-secondary gfx-ctrl-btn";
      btn.textContent = spec.label || spec.id;
      btn.addEventListener("click", () => {
        this.pendingClicks.add(spec.id);
      });
      wrap.append(btn);
    } else if (spec.kind === PG_CTRL_SELECT) {
      const lbl = document.createElement("label");
      lbl.className = "gfx-ctrl-label";
      const title = document.createElement("span");
      title.className = "gfx-ctrl-name";
      title.textContent = spec.label || spec.id;
      const sel = document.createElement("select");
      sel.className = "gfx-ctrl-select";
      const opts = (spec.opts || "").split(",");
      opts.forEach((optText, idx) => {
        const o = document.createElement("option");
        o.value = String(idx);
        o.textContent = optText.trim() || `#${idx}`;
        sel.append(o);
      });
      sel.value = String(Math.round(spec.value));
      sel.addEventListener("change", () => {
        state.value = Number(sel.value) || 0;
      });
      lbl.append(title, sel);
      wrap.append(lbl);
    }

    this.container.append(wrap);
  }

  drainUpdates() {
    const out = [];
    for (const st of this.items.values()) {
      if (st.kind === PG_CTRL_BUTTON) {
        if (this.pendingClicks.delete(st.id)) {
          out.push({ id: st.id, kind: PG_CTRL_BUTTON, value: 1 });
        }
      } else {
        out.push({ id: st.id, kind: st.kind, value: st.value });
      }
    }
    return out;
  }
}
