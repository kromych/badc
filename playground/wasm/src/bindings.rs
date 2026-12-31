//! Built-in playground graphics module bindings for Modula-2, Hare, C3, Zig,
//! Fortran, and Rust. C uses `tools/libplayground/include/playground.h`
//! directly.

pub const PLAYGROUND_RUST: &str = include_str!("../rust/playground.rs");

pub const PLAYGROUND_MODULA2_DEF: &str = r#"DEFINITION MODULE FOR "C" Playground;

FROM SYSTEM IMPORT ADDRESS;

CONST
  PG_INIT_RESIZABLE       = 1;
  PG_INIT_PIXELATED       = 2;
  PG_INIT_ANTIALIAS       = 4;
  PG_INIT_DEPTH           = 8;
  PG_INIT_PRESERVE_BUFFER = 16;

  PG_CAP_2D       = 1;
  PG_CAP_WEBGL2   = 2;
  PG_CAP_HEADLESS = 4;
  PG_CAP_CONTROLS = 8;

  PG_PIXFMT_RGBA8 = 0;
  PG_PIXFMT_XRGB8 = 1;
  PG_PIXFMT_RGB8  = 2;
  PG_PIXFMT_R8    = 3;

  PG_FILTER_NEAREST = 0;
  PG_FILTER_LINEAR  = 1;

  PG_BLEND_ALPHA    = 0;
  PG_BLEND_ADD      = 1;
  PG_BLEND_MULTIPLY = 2;
  PG_BLEND_NONE     = 3;

  PG_USAGE_STATIC  = 0;
  PG_USAGE_DYNAMIC = 1;

  PG_PRIM_TRIS   = 0;
  PG_PRIM_LINES  = 1;
  PG_PRIM_POINTS = 2;

  PG_3D_DEPTH_TEST  = 1;
  PG_3D_DEPTH_WRITE = 2;
  PG_3D_CULL_BACK   = 4;
  PG_3D_CULL_FRONT  = 8;
  PG_3D_WIREFRAME   = 16;
  PG_3D_LIT         = 32;
  PG_3D_BLEND       = 64;

  PG_LIGHT_OFF   = 0;
  PG_LIGHT_DIR   = 1;
  PG_LIGHT_POINT = 2;

  PG_MOUSE_LEFT   = 1;
  PG_MOUSE_RIGHT  = 2;
  PG_MOUSE_MIDDLE = 4;

  PG_KEY_SPACE     = 32;
  PG_KEY_ESCAPE    = 256;
  PG_KEY_ENTER     = 257;
  PG_KEY_TAB       = 258;
  PG_KEY_BACKSPACE = 259;
  PG_KEY_LEFT      = 260;
  PG_KEY_RIGHT     = 261;
  PG_KEY_UP        = 262;
  PG_KEY_DOWN      = 263;
  PG_KEY_SHIFT     = 264;
  PG_KEY_CTRL      = 265;
  PG_KEY_ALT       = 266;
  PG_KEY_HOME      = 267;
  PG_KEY_END       = 268;
  PG_KEY_PAGE_UP   = 269;
  PG_KEY_PAGE_DOWN = 270;
  PG_KEY_F1        = 290;
  PG_KEY_F2        = 291;
  PG_KEY_F3        = 292;
  PG_KEY_F4        = 293;
  PG_KEY_F5        = 294;
  PG_KEY_F6        = 295;
  PG_KEY_F7        = 296;
  PG_KEY_F8        = 297;
  PG_KEY_F9        = 298;
  PG_KEY_F10       = 299;
  PG_KEY_F11       = 300;
  PG_KEY_F12       = 301;

  PG_MOD_SHIFT = 1;
  PG_MOD_CTRL  = 2;
  PG_MOD_ALT   = 4;
  PG_MOD_META  = 8;

  PG_EVT_NONE       = 0;
  PG_EVT_KEY_DOWN   = 1;
  PG_EVT_KEY_UP     = 2;
  PG_EVT_CHAR       = 3;
  PG_EVT_MOUSE_MOVE = 4;
  PG_EVT_MOUSE_DOWN = 5;
  PG_EVT_MOUSE_UP   = 6;
  PG_EVT_WHEEL      = 7;
  PG_EVT_RESIZE     = 8;

  PG_CMAP_VIRIDIS  = 0;
  PG_CMAP_PLASMA   = 1;
  PG_CMAP_INFERNO  = 2;
  PG_CMAP_TURBO    = 3;
  PG_CMAP_COOLWARM = 4;
  PG_CMAP_GRAY     = 5;

TYPE
  PgEvent = RECORD
    type, code, mods: INTEGER;
    codepoint: CARDINAL;
    x, y, dx, dy: REAL;
  END;

  PgVert2D = RECORD
    x, y, u, v: REAL;
    color: CARDINAL;
  END;

  PgVert3D = RECORD
    x, y, z, nx, ny, nz, u, v: REAL;
    color: CARDINAL;
  END;

(* Lifecycle & Timing *)
PROCEDURE pg_init(width, height: INTEGER; title: ARRAY OF CHAR): INTEGER;
PROCEDURE pg_init_ex(width, height: INTEGER; title: ARRAY OF CHAR; flags: CARDINAL): INTEGER;
PROCEDURE pg_frame(): INTEGER;
PROCEDURE pg_present();
PROCEDURE pg_width(): INTEGER;
PROCEDURE pg_height(): INTEGER;
PROCEDURE pg_time(): LONGREAL;
PROCEDURE pg_dt(): REAL;
PROCEDURE pg_caps(): CARDINAL;

(* Input & Events *)
PROCEDURE pg_key_down(key: INTEGER): INTEGER;
PROCEDURE pg_key_pressed(key: INTEGER): INTEGER;
PROCEDURE pg_key_released(key: INTEGER): INTEGER;
PROCEDURE pg_mouse(VAR x, y: REAL; VAR buttons: CARDINAL);
PROCEDURE pg_mouse_delta(VAR dx, dy, wheel: REAL);
PROCEDURE pg_poll_event(VAR out: PgEvent): INTEGER;

(* Interactive Controls *)
PROCEDURE pg_slider_f(id, label: ARRAY OF CHAR; minV, maxV, defV, step: REAL): REAL;
PROCEDURE pg_slider_i(id, label: ARRAY OF CHAR; minV, maxV, defV: INTEGER): INTEGER;
PROCEDURE pg_checkbox(id, label: ARRAY OF CHAR; defV: INTEGER): INTEGER;
PROCEDURE pg_button(id, label: ARRAY OF CHAR): INTEGER;
PROCEDURE pg_select(id, label, opts: ARRAY OF CHAR; defIdx: INTEGER): INTEGER;

(* Pixel buffers and textures *)
PROCEDURE pg_blit(pixels: ADDRESS; w, h: INTEGER);
PROCEDURE pg_blit_ex(pixels: ADDRESS; w, h, strideBytes, fmt: INTEGER;
                     dx, dy, dw, dh: REAL; filter: INTEGER);
PROCEDURE pg_tex_create(w, h, fmt, filter: INTEGER; pixels: ADDRESS): INTEGER;
PROCEDURE pg_tex_update(tex, x, y, w, h, fmt: INTEGER; pixels: ADDRESS);
PROCEDURE pg_tex_destroy(tex: INTEGER);

(* 2D drawing *)
PROCEDURE pg_clear(rgba: CARDINAL);
PROCEDURE pg_save();
PROCEDURE pg_restore();
PROCEDURE pg_translate(x, y: REAL);
PROCEDURE pg_rotate(radians: REAL);
PROCEDURE pg_scale(sx, sy: REAL);
PROCEDURE pg_clip(x, y, w, h: REAL);
PROCEDURE pg_unclip();
PROCEDURE pg_blend(mode: INTEGER);
PROCEDURE pg_rect(x, y, w, h: REAL; rgba: CARDINAL);
PROCEDURE pg_rect_stroke(x, y, w, h, lw: REAL; rgba: CARDINAL);
PROCEDURE pg_circle(cx, cy, r: REAL; rgba: CARDINAL);
PROCEDURE pg_circle_stroke(cx, cy, r, lw: REAL; rgba: CARDINAL);
PROCEDURE pg_line(x0, y0, x1, y1, lw: REAL; rgba: CARDINAL);
PROCEDURE pg_tri(x0, y0, x1, y1, x2, y2: REAL; rgba: CARDINAL);
PROCEDURE pg_poly(xy: ADDRESS; count: INTEGER; rgba: CARDINAL; strokeW: REAL);
PROCEDURE pg_quads_2d(verts: ADDRESS; vertCount, tex: INTEGER);
PROCEDURE pg_sprite(tex: INTEGER; sx, sy, sw, sh, dx, dy, dw, dh: REAL; tint: CARDINAL);
PROCEDURE pg_text(x, y, size: REAL; rgba: CARDINAL; text: ARRAY OF CHAR);

(* The built-in 3D pipeline *)
PROCEDURE pg_3d_begin(viewMat4, projMat4: ADDRESS);
PROCEDURE pg_3d_end();
PROCEDURE pg_3d_clear_depth();
PROCEDURE pg_3d_state(flags: CARDINAL);
PROCEDURE pg_3d_ambient(r, g, b: REAL);
PROCEDURE pg_3d_light(slot, ltype: INTEGER; x, y, z, r, g, b, intensity: REAL);
PROCEDURE pg_3d_material(baseRgba: CARDINAL; specular, shininess: REAL; tex: INTEGER);
PROCEDURE pg_mesh_create(verts: ADDRESS; vcount: INTEGER;
                         indices: ADDRESS; icount, usage: INTEGER): INTEGER;
PROCEDURE pg_mesh_update(mesh: INTEGER; verts: ADDRESS; vcount: INTEGER;
                         indices: ADDRESS; icount: INTEGER);
PROCEDURE pg_mesh_destroy(mesh: INTEGER);
PROCEDURE pg_draw_mesh(mesh: INTEGER; modelMat4: ADDRESS; prim: INTEGER);
PROCEDURE pg_draw_verts_3d(verts: ADDRESS; vcount: INTEGER; modelMat4: ADDRESS; prim: INTEGER);

(* Shaders and render targets *)
PROCEDURE pg_shader_create(vertGlsl: ADDRESS; fragGlsl: ARRAY OF CHAR): INTEGER;
PROCEDURE pg_shader_use(shader: INTEGER);
PROCEDURE pg_shader_destroy(shader: INTEGER);
PROCEDURE pg_draw_fullscreen();
PROCEDURE pg_uniform_f(shader: INTEGER; name: ARRAY OF CHAR; vals: ADDRESS; count: INTEGER);
PROCEDURE pg_uniform_i(shader: INTEGER; name: ARRAY OF CHAR; val: INTEGER);
PROCEDURE pg_uniform_tex(shader: INTEGER; name: ARRAY OF CHAR; slot, tex: INTEGER);
PROCEDURE pg_target_create(w, h, hasDepth: INTEGER): INTEGER;
PROCEDURE pg_target_bind(target: INTEGER);
PROCEDURE pg_target_tex(target: INTEGER): INTEGER;
PROCEDURE pg_target_destroy(target: INTEGER);

END Playground.
"#;

pub const PLAYGROUND_HARE_TD: &str = r#"export def INIT_RESIZABLE: u32 = 1;
export def INIT_PIXELATED: u32 = 2;
export def INIT_ANTIALIAS: u32 = 4;
export def INIT_DEPTH: u32 = 8;
export def INIT_PRESERVE_BUFFER: u32 = 16;

export def CAP_2D: u32 = 1;
export def CAP_WEBGL2: u32 = 2;
export def CAP_HEADLESS: u32 = 4;
export def CAP_CONTROLS: u32 = 8;

export def PIXFMT_RGBA8: i32 = 0;
export def PIXFMT_XRGB8: i32 = 1;
export def PIXFMT_RGB8: i32 = 2;
export def PIXFMT_R8: i32 = 3;

export def FILTER_NEAREST: i32 = 0;
export def FILTER_LINEAR: i32 = 1;

export def BLEND_ALPHA: i32 = 0;
export def BLEND_ADD: i32 = 1;
export def BLEND_MULTIPLY: i32 = 2;
export def BLEND_NONE: i32 = 3;

export def USAGE_STATIC: i32 = 0;
export def USAGE_DYNAMIC: i32 = 1;

export def PRIM_TRIS: i32 = 0;
export def PRIM_LINES: i32 = 1;
export def PRIM_POINTS: i32 = 2;

export def D3_DEPTH_TEST: u32 = 1;
export def D3_DEPTH_WRITE: u32 = 2;
export def D3_CULL_BACK: u32 = 4;
export def D3_CULL_FRONT: u32 = 8;
export def D3_WIREFRAME: u32 = 16;
export def D3_LIT: u32 = 32;
export def D3_BLEND: u32 = 64;

export def LIGHT_OFF: i32 = 0;
export def LIGHT_DIR: i32 = 1;
export def LIGHT_POINT: i32 = 2;

export def MOUSE_LEFT: u32 = 1;
export def MOUSE_RIGHT: u32 = 2;
export def MOUSE_MIDDLE: u32 = 4;

export def KEY_SPACE: i32 = 32;
export def KEY_ESCAPE: i32 = 256;
export def KEY_ENTER: i32 = 257;
export def KEY_TAB: i32 = 258;
export def KEY_BACKSPACE: i32 = 259;
export def KEY_LEFT: i32 = 260;
export def KEY_RIGHT: i32 = 261;
export def KEY_UP: i32 = 262;
export def KEY_DOWN: i32 = 263;
export def KEY_SHIFT: i32 = 264;
export def KEY_CTRL: i32 = 265;
export def KEY_ALT: i32 = 266;
export def KEY_HOME: i32 = 267;
export def KEY_END: i32 = 268;
export def KEY_PAGE_UP: i32 = 269;
export def KEY_PAGE_DOWN: i32 = 270;
export def KEY_F1: i32 = 290;
export def KEY_F2: i32 = 291;
export def KEY_F3: i32 = 292;
export def KEY_F4: i32 = 293;
export def KEY_F5: i32 = 294;
export def KEY_F6: i32 = 295;
export def KEY_F7: i32 = 296;
export def KEY_F8: i32 = 297;
export def KEY_F9: i32 = 298;
export def KEY_F10: i32 = 299;
export def KEY_F11: i32 = 300;
export def KEY_F12: i32 = 301;

export def MOD_SHIFT: i32 = 1;
export def MOD_CTRL: i32 = 2;
export def MOD_ALT: i32 = 4;
export def MOD_META: i32 = 8;

export def EVT_NONE: i32 = 0;
export def EVT_KEY_DOWN: i32 = 1;
export def EVT_KEY_UP: i32 = 2;
export def EVT_CHAR: i32 = 3;
export def EVT_MOUSE_MOVE: i32 = 4;
export def EVT_MOUSE_DOWN: i32 = 5;
export def EVT_MOUSE_UP: i32 = 6;
export def EVT_WHEEL: i32 = 7;
export def EVT_RESIZE: i32 = 8;

export def CMAP_VIRIDIS: i32 = 0;
export def CMAP_PLASMA: i32 = 1;
export def CMAP_INFERNO: i32 = 2;
export def CMAP_TURBO: i32 = 3;
export def CMAP_COOLWARM: i32 = 4;
export def CMAP_GRAY: i32 = 5;

export type event = struct {
	kind: i32,
	code: i32,
	mods: i32,
	codepoint: u32,
	x: f32,
	y: f32,
	dx: f32,
	dy: f32,
};

export type vert2d = struct {
	x: f32,
	y: f32,
	u: f32,
	v: f32,
	color: u32,
};

export type vert3d = struct {
	x: f32,
	y: f32,
	z: f32,
	nx: f32,
	ny: f32,
	nz: f32,
	u: f32,
	v: f32,
	color: u32,
};

export @symbol("pg_init") fn init(w: i32, h: i32, title: nullable *const u8) i32;
export @symbol("pg_init_ex") fn init_ex(w: i32, h: i32, title: nullable *const u8, flags: u32) i32;
export @symbol("pg_frame") fn frame() i32;
export @symbol("pg_present") fn present() void;
export @symbol("pg_width") fn width() i32;
export @symbol("pg_height") fn height() i32;
export @symbol("pg_time") fn time() f64;
export @symbol("pg_dt") fn dt() f32;
export @symbol("pg_caps") fn caps() u32;

export @symbol("pg_key_down") fn key_down(key: i32) i32;
export @symbol("pg_key_pressed") fn key_pressed(key: i32) i32;
export @symbol("pg_key_released") fn key_released(key: i32) i32;
export @symbol("pg_mouse") fn mouse(x: nullable *f32, y: nullable *f32, buttons: nullable *u32) void;
export @symbol("pg_mouse_delta") fn mouse_delta(dx: nullable *f32, dy: nullable *f32, wheel: nullable *f32) void;
export @symbol("pg_poll_event") fn poll_event(out: *event) i32;

export @symbol("pg_slider_f") fn slider_f(id: *const u8, label: *const u8, min_v: f32, max_v: f32, def_v: f32, step: f32) f32;
export @symbol("pg_slider_i") fn slider_i(id: *const u8, label: *const u8, min_v: i32, max_v: i32, def_v: i32) i32;
export @symbol("pg_checkbox") fn checkbox(id: *const u8, label: *const u8, def_v: i32) i32;
export @symbol("pg_button") fn button(id: *const u8, label: *const u8) i32;
export @symbol("pg_select") fn select(id: *const u8, label: *const u8, opts: *const u8, def_idx: i32) i32;

export @symbol("pg_blit") fn blit(pixels: *const opaque, w: i32, h: i32) void;
export @symbol("pg_blit_ex") fn blit_ex(pixels: *const opaque, w: i32, h: i32, stride_bytes: i32, fmt: i32, dx: f32, dy: f32, dw: f32, dh: f32, filter: i32) void;
export @symbol("pg_tex_create") fn tex_create(w: i32, h: i32, fmt: i32, filter: i32, pixels: nullable *const opaque) i32;
export @symbol("pg_tex_update") fn tex_update(tex: i32, x: i32, y: i32, w: i32, h: i32, fmt: i32, pixels: *const opaque) void;
export @symbol("pg_tex_destroy") fn tex_destroy(tex: i32) void;

export @symbol("pg_clear") fn clear(rgba: u32) void;
export @symbol("pg_save") fn save() void;
export @symbol("pg_restore") fn restore() void;
export @symbol("pg_translate") fn translate(x: f32, y: f32) void;
export @symbol("pg_rotate") fn rotate(radians: f32) void;
export @symbol("pg_scale") fn scale(sx: f32, sy: f32) void;
export @symbol("pg_clip") fn clip(x: f32, y: f32, w: f32, h: f32) void;
export @symbol("pg_unclip") fn unclip() void;
export @symbol("pg_blend") fn blend(mode: i32) void;
export @symbol("pg_rect") fn rect(x: f32, y: f32, w: f32, h: f32, rgba: u32) void;
export @symbol("pg_rect_stroke") fn rect_stroke(x: f32, y: f32, w: f32, h: f32, lw: f32, rgba: u32) void;
export @symbol("pg_circle") fn circle(cx: f32, cy: f32, r: f32, rgba: u32) void;
export @symbol("pg_circle_stroke") fn circle_stroke(cx: f32, cy: f32, r: f32, lw: f32, rgba: u32) void;
export @symbol("pg_line") fn line(x0: f32, y0: f32, x1: f32, y1: f32, lw: f32, rgba: u32) void;
export @symbol("pg_tri") fn tri(x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, rgba: u32) void;
export @symbol("pg_poly") fn poly(xy: *const f32, count: i32, rgba: u32, stroke_w: f32) void;
export @symbol("pg_quads_2d") fn quads_2d(verts: *const vert2d, vert_count: i32, tex: i32) void;
export @symbol("pg_sprite") fn sprite(tex: i32, sx: f32, sy: f32, sw: f32, sh: f32, dx: f32, dy: f32, dw: f32, dh: f32, tint: u32) void;
export @symbol("pg_text") fn text(x: f32, y: f32, sz: f32, rgba: u32, utf8: *const u8) void;

export @symbol("pg_3d_begin") fn begin_3d(view: nullable *const f32, proj: nullable *const f32) void;
export @symbol("pg_3d_end") fn end_3d() void;
export @symbol("pg_3d_clear_depth") fn clear_depth_3d() void;
export @symbol("pg_3d_state") fn state_3d(flags: u32) void;
export @symbol("pg_3d_ambient") fn ambient_3d(r: f32, g: f32, b: f32) void;
export @symbol("pg_3d_light") fn light_3d(slot: i32, ltype: i32, x: f32, y: f32, z: f32, r: f32, g: f32, b: f32, intensity: f32) void;
export @symbol("pg_3d_material") fn material_3d(base_rgba: u32, spec: f32, shininess: f32, tex: i32) void;
export @symbol("pg_mesh_create") fn mesh_create(verts: *const vert3d, vcount: i32, indices: nullable *const u32, icount: i32, usage: i32) i32;
export @symbol("pg_mesh_update") fn mesh_update(mesh: i32, verts: *const vert3d, vcount: i32, indices: nullable *const u32, icount: i32) void;
export @symbol("pg_mesh_destroy") fn mesh_destroy(mesh: i32) void;
export @symbol("pg_draw_mesh") fn draw_mesh(mesh: i32, model: nullable *const f32, prim: i32) void;
export @symbol("pg_draw_verts_3d") fn draw_verts_3d(verts: *const vert3d, vcount: i32, model: nullable *const f32, prim: i32) void;

export @symbol("pg_shader_create") fn shader_create(vert: nullable *const u8, frag: *const u8) i32;
export @symbol("pg_shader_use") fn shader_use(shader: i32) void;
export @symbol("pg_shader_destroy") fn shader_destroy(shader: i32) void;
export @symbol("pg_draw_fullscreen") fn draw_fullscreen() void;
export @symbol("pg_uniform_f") fn uniform_f(shader: i32, name: *const u8, vals: *const f32, count: i32) void;
export @symbol("pg_uniform_i") fn uniform_i(shader: i32, name: *const u8, val: i32) void;
export @symbol("pg_uniform_tex") fn uniform_tex(shader: i32, name: *const u8, slot: i32, tex: i32) void;
export @symbol("pg_target_create") fn target_create(w: i32, h: i32, has_depth: i32) i32;
export @symbol("pg_target_bind") fn target_bind(target: i32) void;
export @symbol("pg_target_tex") fn target_tex(target: i32) i32;
export @symbol("pg_target_destroy") fn target_destroy(target: i32) void;
"#;

pub const PLAYGROUND_C3: &str = r#"module playground;

extern fn double __pg_tan(double x) @cname("tan");
extern fn double __pg_sqrt(double x) @cname("sqrt");

const uint INIT_RESIZABLE       = 1;
const uint INIT_PIXELATED       = 2;
const uint INIT_ANTIALIAS       = 4;
const uint INIT_DEPTH           = 8;
const uint INIT_PRESERVE_BUFFER = 16;

const uint CAP_2D       = 1;
const uint CAP_WEBGL2   = 2;
const uint CAP_HEADLESS = 4;
const uint CAP_CONTROLS = 8;

const int PIXFMT_RGBA8 = 0;
const int PIXFMT_XRGB8 = 1;
const int PIXFMT_RGB8  = 2;
const int PIXFMT_R8    = 3;

const int FILTER_NEAREST = 0;
const int FILTER_LINEAR  = 1;

const int BLEND_ALPHA    = 0;
const int BLEND_ADD      = 1;
const int BLEND_MULTIPLY = 2;
const int BLEND_NONE     = 3;

const int USAGE_STATIC  = 0;
const int USAGE_DYNAMIC = 1;

const int PRIM_TRIS   = 0;
const int PRIM_LINES  = 1;
const int PRIM_POINTS = 2;

const uint D3_DEPTH_TEST  = 1;
const uint D3_DEPTH_WRITE = 2;
const uint D3_CULL_BACK   = 4;
const uint D3_CULL_FRONT  = 8;
const uint D3_WIREFRAME   = 16;
const uint D3_LIT         = 32;
const uint D3_BLEND       = 64;

const int LIGHT_OFF   = 0;
const int LIGHT_DIR   = 1;
const int LIGHT_POINT = 2;

const uint MOUSE_LEFT   = 1;
const uint MOUSE_RIGHT  = 2;
const uint MOUSE_MIDDLE = 4;

const int KEY_SPACE     = 32;
const int KEY_ESCAPE    = 256;
const int KEY_ENTER     = 257;
const int KEY_TAB       = 258;
const int KEY_BACKSPACE = 259;
const int KEY_LEFT      = 260;
const int KEY_RIGHT     = 261;
const int KEY_UP        = 262;
const int KEY_DOWN      = 263;
const int KEY_SHIFT     = 264;
const int KEY_CTRL      = 265;
const int KEY_ALT       = 266;
const int KEY_HOME      = 267;
const int KEY_END       = 268;
const int KEY_PAGE_UP   = 269;
const int KEY_PAGE_DOWN = 270;
const int KEY_F1        = 290;
const int KEY_F2        = 291;
const int KEY_F3        = 292;
const int KEY_F4        = 293;
const int KEY_F5        = 294;
const int KEY_F6        = 295;
const int KEY_F7        = 296;
const int KEY_F8        = 297;
const int KEY_F9        = 298;
const int KEY_F10       = 299;
const int KEY_F11       = 300;
const int KEY_F12       = 301;

const int MOD_SHIFT = 1;
const int MOD_CTRL  = 2;
const int MOD_ALT   = 4;
const int MOD_META  = 8;

const int EVT_NONE       = 0;
const int EVT_KEY_DOWN   = 1;
const int EVT_KEY_UP     = 2;
const int EVT_CHAR       = 3;
const int EVT_MOUSE_MOVE = 4;
const int EVT_MOUSE_DOWN = 5;
const int EVT_MOUSE_UP   = 6;
const int EVT_WHEEL      = 7;
const int EVT_RESIZE     = 8;

const int CMAP_VIRIDIS  = 0;
const int CMAP_PLASMA   = 1;
const int CMAP_INFERNO  = 2;
const int CMAP_TURBO    = 3;
const int CMAP_COOLWARM = 4;
const int CMAP_GRAY     = 5;

struct PgEvent {
    int type;
    int code;
    int mods;
    uint codepoint;
    float x;
    float y;
    float dx;
    float dy;
}

struct PgVert2D {
    float x;
    float y;
    float u;
    float v;
    uint color;
}

struct PgVert3D {
    float x;
    float y;
    float z;
    float nx;
    float ny;
    float nz;
    float u;
    float v;
    uint color;
}

extern fn int init(int w, int h, char* title) @cname("pg_init");
extern fn int init_ex(int w, int h, char* title, uint flags) @cname("pg_init_ex");
extern fn int frame() @cname("pg_frame");
extern fn void present() @cname("pg_present");
extern fn int width() @cname("pg_width");
extern fn int height() @cname("pg_height");
extern fn double time() @cname("pg_time");
extern fn float dt() @cname("pg_dt");
extern fn uint caps() @cname("pg_caps");

extern fn int key_down(int key) @cname("pg_key_down");
extern fn int key_pressed(int key) @cname("pg_key_pressed");
extern fn int key_released(int key) @cname("pg_key_released");
extern fn void mouse(float* x, float* y, uint* buttons) @cname("pg_mouse");
extern fn void mouse_delta(float* dx, float* dy, float* wheel) @cname("pg_mouse_delta");
extern fn int poll_event(PgEvent* out) @cname("pg_poll_event");

extern fn float slider_f(char* id, char* label, float min_v, float max_v, float def_v, float step) @cname("pg_slider_f");
extern fn int slider_i(char* id, char* label, int min_v, int max_v, int def_v) @cname("pg_slider_i");
extern fn int checkbox(char* id, char* label, int def_v) @cname("pg_checkbox");
extern fn int button(char* id, char* label) @cname("pg_button");
extern fn int select(char* id, char* label, char* opts, int def_idx) @cname("pg_select");

extern fn void blit(void* pixels, int w, int h) @cname("pg_blit");
extern fn void blit_ex(void* pixels, int w, int h, int stride, int fmt, float dx, float dy, float dw, float dh, int filter) @cname("pg_blit_ex");
extern fn int tex_create(int w, int h, int fmt, int filter, void* pixels) @cname("pg_tex_create");
extern fn void tex_update(int tex, int x, int y, int w, int h, int fmt, void* pixels) @cname("pg_tex_update");
extern fn void tex_destroy(int tex) @cname("pg_tex_destroy");

extern fn void clear(uint rgba) @cname("pg_clear");
extern fn void save() @cname("pg_save");
extern fn void restore() @cname("pg_restore");
extern fn void translate(float x, float y) @cname("pg_translate");
extern fn void rotate(float rad) @cname("pg_rotate");
extern fn void scale(float sx, float sy) @cname("pg_scale");
extern fn void clip(float x, float y, float w, float h) @cname("pg_clip");
extern fn void unclip() @cname("pg_unclip");
extern fn void blend(int mode) @cname("pg_blend");
extern fn void rect(float x, float y, float w, float h, uint rgba) @cname("pg_rect");
extern fn void rect_stroke(float x, float y, float w, float h, float lw, uint rgba) @cname("pg_rect_stroke");
extern fn void circle(float cx, float cy, float r, uint rgba) @cname("pg_circle");
extern fn void circle_stroke(float cx, float cy, float r, float lw, uint rgba) @cname("pg_circle_stroke");
extern fn void line(float x0, float y0, float x1, float y1, float lw, uint rgba) @cname("pg_line");
extern fn void tri(float x0, float y0, float x1, float y1, float x2, float y2, uint rgba) @cname("pg_tri");
extern fn void poly(float* xy, int count, uint rgba, float stroke_w) @cname("pg_poly");
extern fn void quads_2d(PgVert2D* verts, int count, int tex) @cname("pg_quads_2d");
extern fn void sprite(int tex, float sx, float sy, float sw, float sh, float dx, float dy, float dw, float dh, uint tint) @cname("pg_sprite");
extern fn void text(float x, float y, float size, uint rgba, char* utf8) @cname("pg_text");

extern fn void begin_3d(float* view, float* proj) @cname("pg_3d_begin");
extern fn void end_3d() @cname("pg_3d_end");
extern fn void clear_depth_3d() @cname("pg_3d_clear_depth");
extern fn void state_3d(uint flags) @cname("pg_3d_state");
extern fn void ambient_3d(float r, float g, float b) @cname("pg_3d_ambient");
extern fn void light_3d(int slot, int ltype, float x, float y, float z, float r, float g, float b, float intensity) @cname("pg_3d_light");
extern fn void material_3d(uint base_rgba, float spec, float shininess, int tex) @cname("pg_3d_material");
extern fn int mesh_create(PgVert3D* verts, int vcount, uint* indices, int icount, int usage) @cname("pg_mesh_create");
extern fn void mesh_update(int mesh, PgVert3D* verts, int vcount, uint* indices, int icount) @cname("pg_mesh_update");
extern fn void mesh_destroy(int mesh) @cname("pg_mesh_destroy");
extern fn void draw_mesh(int mesh, float* model, int prim) @cname("pg_draw_mesh");
extern fn void draw_verts_3d(PgVert3D* verts, int vcount, float* model, int prim) @cname("pg_draw_verts_3d");

extern fn int shader_create(char* vert, char* frag) @cname("pg_shader_create");
extern fn void shader_use(int shader) @cname("pg_shader_use");
extern fn void shader_destroy(int shader) @cname("pg_shader_destroy");
extern fn void draw_fullscreen() @cname("pg_draw_fullscreen");
extern fn void uniform_f(int shader, char* name, float* vals, int count) @cname("pg_uniform_f");
extern fn void uniform_i(int shader, char* name, int val) @cname("pg_uniform_i");
extern fn void uniform_tex(int shader, char* name, int slot, int tex) @cname("pg_uniform_tex");
extern fn int target_create(int w, int h, int has_depth) @cname("pg_target_create");
extern fn void target_bind(int target) @cname("pg_target_bind");
extern fn int target_tex(int target) @cname("pg_target_tex");
extern fn void target_destroy(int target) @cname("pg_target_destroy");

fn uint rgba(int r, int g, int b, int a) {
    uint rr = (uint)(r < 0 ? 0 : (r > 255 ? 255 : r));
    uint gg = (uint)(g < 0 ? 0 : (g > 255 ? 255 : g));
    uint bb = (uint)(b < 0 ? 0 : (b > 255 ? 255 : b));
    uint aa = (uint)(a < 0 ? 0 : (a > 255 ? 255 : a));
    return (rr << 24) | (gg << 16) | (bb << 8) | aa;
}

fn uint rgb(int r, int g, int b) => rgba(r, g, b, 255);

fn uint pack_rgba(uint rrggbbaa) {
    uint r = (rrggbbaa >> 24) & 0xFF;
    uint g = (rrggbbaa >> 16) & 0xFF;
    uint b = (rrggbbaa >> 8) & 0xFF;
    uint a = rrggbbaa & 0xFF;
    return (a << 24) | (b << 16) | (g << 8) | r;
}

fn uint colormap(float t, int cmap) {
    if (cmap == CMAP_GRAY) {
        float c = !(t > 0.0f) ? 0.0f : (t > 1.0f ? 1.0f : t);
        int v = (int)(c * 255.0f + 0.5f);
        return rgb(v, v, v);
    }
    int[15] s;
    if (cmap == CMAP_PLASMA) {
        s = { 13,8,135, 126,3,168, 204,71,120, 248,149,64, 240,249,33 };
    } else if (cmap == CMAP_INFERNO) {
        s = { 0,0,4, 87,16,110, 188,55,84, 249,142,9, 252,255,164 };
    } else if (cmap == CMAP_TURBO) {
        s = { 48,18,59, 40,188,235, 164,252,60, 251,126,33, 122,4,3 };
    } else if (cmap == CMAP_COOLWARM) {
        s = { 59,76,192, 141,176,254, 221,221,221, 244,154,123, 180,4,38 };
    } else {
        s = { 68,1,84, 59,82,139, 33,145,140, 94,201,98, 253,231,37 };
    }
    if (!(t > 0.0f)) return rgb(s[0], s[1], s[2]);
    if (t >= 1.0f) return rgb(s[12], s[13], s[14]);
    float pos = t * 4.0f;
    int i = (int)pos;
    if (i > 3) i = 3;
    float f = pos - (float)i;
    int k = i * 3;
    int r = (int)((float)s[k] + ((float)s[k + 3] - (float)s[k]) * f + 0.5f);
    int g = (int)((float)s[k + 1] + ((float)s[k + 4] - (float)s[k + 1]) * f + 0.5f);
    int b = (int)((float)s[k + 2] + ((float)s[k + 5] - (float)s[k + 2]) * f + 0.5f);
    return rgb(r, g, b);
}

fn void mat4_identity(float* m) {
    for (int i = 0; i < 16; i++) m[i] = 0.0f;
    m[0] = 1.0f; m[5] = 1.0f; m[10] = 1.0f; m[15] = 1.0f;
}

fn void mat4_perspective(float* m, float fov_rad, float aspect, float znear, float zfar) {
    float t = (float)__pg_tan((double)fov_rad * 0.5);
    if (t == 0.0f || aspect == 0.0f || znear == zfar) {
        mat4_identity(m);
        return;
    }
    for (int i = 0; i < 16; i++) m[i] = 0.0f;
    float f = 1.0f / t;
    float nf = 1.0f / (znear - zfar);
    m[0] = f / aspect;
    m[5] = f;
    m[10] = (zfar + znear) * nf;
    m[11] = -1.0f;
    m[14] = (2.0f * zfar * znear) * nf;
}

fn void mat4_look_at(float* m, float ex, float ey, float ez, float tx, float ty, float tz, float ux, float uy, float uz) {
    float fx = tx - ex; float fy = ty - ey; float fz = tz - ez;
    float fl = (float)__pg_sqrt((double)(fx * fx + fy * fy + fz * fz));
    if (fl > 1e-6f) { fx /= fl; fy /= fl; fz /= fl; }
    float rx = fy * uz - fz * uy;
    float ry = fz * ux - fx * uz;
    float rz = fx * uy - fy * ux;
    float rl = (float)__pg_sqrt((double)(rx * rx + ry * ry + rz * rz));
    if (rl > 1e-6f) { rx /= rl; ry /= rl; rz /= rl; }
    float vx = ry * fz - rz * fy;
    float vy = rz * fx - rx * fz;
    float vz = rx * fy - ry * fx;
    m[0] = rx; m[4] = ry; m[8]  = rz; m[12] = -(rx * ex + ry * ey + rz * ez);
    m[1] = vx; m[5] = vy; m[9]  = vz; m[13] = -(vx * ex + vy * ey + vz * ez);
    m[2] = -fx; m[6] = -fy; m[10] = -fz; m[14] = (fx * ex + fy * ey + fz * ez);
    m[3] = 0.0f; m[7] = 0.0f; m[11] = 0.0f; m[15] = 1.0f;
}
"#;

pub const PLAYGROUND_ZIG: &str = r#"extern "c" fn tan(x: f64) f64;

pub const INIT_RESIZABLE: u32 = 1 << 0;
pub const INIT_PIXELATED: u32 = 1 << 1;
pub const INIT_ANTIALIAS: u32 = 1 << 2;
pub const INIT_DEPTH: u32 = 1 << 3;
pub const INIT_PRESERVE_BUFFER: u32 = 1 << 4;

pub const CAP_2D: u32 = 1 << 0;
pub const CAP_WEBGL2: u32 = 1 << 1;
pub const CAP_HEADLESS: u32 = 1 << 2;
pub const CAP_CONTROLS: u32 = 1 << 3;

pub const PIXFMT_RGBA8: i32 = 0;
pub const PIXFMT_XRGB8: i32 = 1;
pub const PIXFMT_RGB8: i32 = 2;
pub const PIXFMT_R8: i32 = 3;

pub const FILTER_NEAREST: i32 = 0;
pub const FILTER_LINEAR: i32 = 1;

pub const BLEND_ALPHA: i32 = 0;
pub const BLEND_ADD: i32 = 1;
pub const BLEND_MULTIPLY: i32 = 2;
pub const BLEND_NONE: i32 = 3;

pub const USAGE_STATIC: i32 = 0;
pub const USAGE_DYNAMIC: i32 = 1;

pub const PRIM_TRIS: i32 = 0;
pub const PRIM_LINES: i32 = 1;
pub const PRIM_POINTS: i32 = 2;

pub const D3_DEPTH_TEST: u32 = 1 << 0;
pub const D3_DEPTH_WRITE: u32 = 1 << 1;
pub const D3_CULL_BACK: u32 = 1 << 2;
pub const D3_CULL_FRONT: u32 = 1 << 3;
pub const D3_WIREFRAME: u32 = 1 << 4;
pub const D3_LIT: u32 = 1 << 5;
pub const D3_BLEND: u32 = 1 << 6;

pub const LIGHT_OFF: i32 = 0;
pub const LIGHT_DIR: i32 = 1;
pub const LIGHT_POINT: i32 = 2;

pub const MOUSE_LEFT: u32 = 1 << 0;
pub const MOUSE_RIGHT: u32 = 1 << 1;
pub const MOUSE_MIDDLE: u32 = 1 << 2;

pub const KEY_SPACE: i32 = 32;
pub const KEY_ESCAPE: i32 = 256;
pub const KEY_ENTER: i32 = 257;
pub const KEY_TAB: i32 = 258;
pub const KEY_BACKSPACE: i32 = 259;
pub const KEY_LEFT: i32 = 260;
pub const KEY_RIGHT: i32 = 261;
pub const KEY_UP: i32 = 262;
pub const KEY_DOWN: i32 = 263;
pub const KEY_SHIFT: i32 = 264;
pub const KEY_CTRL: i32 = 265;
pub const KEY_ALT: i32 = 266;
pub const KEY_HOME: i32 = 267;
pub const KEY_END: i32 = 268;
pub const KEY_PAGE_UP: i32 = 269;
pub const KEY_PAGE_DOWN: i32 = 270;
pub const KEY_F1: i32 = 290;
pub const KEY_F2: i32 = 291;
pub const KEY_F3: i32 = 292;
pub const KEY_F4: i32 = 293;
pub const KEY_F5: i32 = 294;
pub const KEY_F6: i32 = 295;
pub const KEY_F7: i32 = 296;
pub const KEY_F8: i32 = 297;
pub const KEY_F9: i32 = 298;
pub const KEY_F10: i32 = 299;
pub const KEY_F11: i32 = 300;
pub const KEY_F12: i32 = 301;

pub const MOD_SHIFT: i32 = 1 << 0;
pub const MOD_CTRL: i32 = 1 << 1;
pub const MOD_ALT: i32 = 1 << 2;
pub const MOD_META: i32 = 1 << 3;

pub const EVT_NONE: i32 = 0;
pub const EVT_KEY_DOWN: i32 = 1;
pub const EVT_KEY_UP: i32 = 2;
pub const EVT_CHAR: i32 = 3;
pub const EVT_MOUSE_MOVE: i32 = 4;
pub const EVT_MOUSE_DOWN: i32 = 5;
pub const EVT_MOUSE_UP: i32 = 6;
pub const EVT_WHEEL: i32 = 7;
pub const EVT_RESIZE: i32 = 8;

pub const CMAP_VIRIDIS: i32 = 0;
pub const CMAP_PLASMA: i32 = 1;
pub const CMAP_INFERNO: i32 = 2;
pub const CMAP_TURBO: i32 = 3;
pub const CMAP_COOLWARM: i32 = 4;
pub const CMAP_GRAY: i32 = 5;

pub const Event = extern struct {
    kind: i32,
    code: i32,
    mods: i32,
    codepoint: u32,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
};

pub const Vert2D = extern struct {
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    color: u32,
};

pub const Vert3D = extern struct {
    x: f32,
    y: f32,
    z: f32,
    nx: f32,
    ny: f32,
    nz: f32,
    u: f32,
    v: f32,
    color: u32,
};

pub extern fn pg_init(w: i32, h: i32, title: ?[*:0]const u8) i32;
pub extern fn pg_init_ex(w: i32, h: i32, title: ?[*:0]const u8, flags: u32) i32;
pub extern fn pg_frame() i32;
pub extern fn pg_present() void;
pub extern fn pg_width() i32;
pub extern fn pg_height() i32;
pub extern fn pg_time() f64;
pub extern fn pg_dt() f32;
pub extern fn pg_caps() u32;

pub extern fn pg_key_down(key: i32) i32;
pub extern fn pg_key_pressed(key: i32) i32;
pub extern fn pg_key_released(key: i32) i32;
pub extern fn pg_mouse(x: ?*f32, y: ?*f32, buttons: ?*u32) void;
pub extern fn pg_mouse_delta(dx: ?*f32, dy: ?*f32, wheel: ?*f32) void;
pub extern fn pg_poll_event(out: *Event) i32;

pub extern fn pg_slider_f(id: [*:0]const u8, label: [*:0]const u8, min_v: f32, max_v: f32, def_v: f32, step: f32) f32;
pub extern fn pg_slider_i(id: [*:0]const u8, label: [*:0]const u8, min_v: i32, max_v: i32, def_v: i32) i32;
pub extern fn pg_checkbox(id: [*:0]const u8, label: [*:0]const u8, def_v: i32) i32;
pub extern fn pg_button(id: [*:0]const u8, label: [*:0]const u8) i32;
pub extern fn pg_select(id: [*:0]const u8, label: [*:0]const u8, opts: [*:0]const u8, def_idx: i32) i32;

pub extern fn pg_blit(pixels: *const anyopaque, w: i32, h: i32) void;
pub extern fn pg_blit_ex(pixels: *const anyopaque, w: i32, h: i32, stride_bytes: i32, fmt: i32, dx: f32, dy: f32, dw: f32, dh: f32, filter: i32) void;
pub extern fn pg_tex_create(w: i32, h: i32, fmt: i32, filter: i32, pixels: ?*const anyopaque) i32;
pub extern fn pg_tex_update(tex: i32, x: i32, y: i32, w: i32, h: i32, fmt: i32, pixels: *const anyopaque) void;
pub extern fn pg_tex_destroy(tex: i32) void;

pub extern fn pg_clear(color: u32) void;
pub extern fn pg_save() void;
pub extern fn pg_restore() void;
pub extern fn pg_translate(x: f32, y: f32) void;
pub extern fn pg_rotate(rad: f32) void;
pub extern fn pg_scale(sx: f32, sy: f32) void;
pub extern fn pg_clip(x: f32, y: f32, w: f32, h: f32) void;
pub extern fn pg_unclip() void;
pub extern fn pg_blend(mode: i32) void;
pub extern fn pg_rect(x: f32, y: f32, w: f32, h: f32, color: u32) void;
pub extern fn pg_rect_stroke(x: f32, y: f32, w: f32, h: f32, lw: f32, color: u32) void;
pub extern fn pg_circle(cx: f32, cy: f32, r: f32, color: u32) void;
pub extern fn pg_circle_stroke(cx: f32, cy: f32, r: f32, lw: f32, color: u32) void;
pub extern fn pg_line(x0: f32, y0: f32, x1: f32, y1: f32, lw: f32, color: u32) void;
pub extern fn pg_tri(x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, color: u32) void;
pub extern fn pg_poly(xy: [*]const f32, count: i32, color: u32, stroke_w: f32) void;
pub extern fn pg_quads_2d(verts: [*]const Vert2D, vert_count: i32, tex: i32) void;
pub extern fn pg_sprite(tex: i32, sx: f32, sy: f32, sw: f32, sh: f32, dx: f32, dy: f32, dw: f32, dh: f32, tint: u32) void;
pub extern fn pg_text(x: f32, y: f32, size: f32, color: u32, utf8: [*:0]const u8) void;

pub extern fn pg_3d_begin(view: ?[*]const f32, proj: ?[*]const f32) void;
pub extern fn pg_3d_end() void;
pub extern fn pg_3d_clear_depth() void;
pub extern fn pg_3d_state(flags: u32) void;
pub extern fn pg_3d_ambient(r: f32, g: f32, b: f32) void;
pub extern fn pg_3d_light(slot: i32, ltype: i32, x: f32, y: f32, z: f32, r: f32, g: f32, b: f32, intensity: f32) void;
pub extern fn pg_3d_material(base_rgba: u32, spec: f32, shininess: f32, tex: i32) void;
pub extern fn pg_mesh_create(verts: [*]const Vert3D, vcount: i32, indices: ?[*]const u32, icount: i32, usage: i32) i32;
pub extern fn pg_mesh_update(mesh: i32, verts: [*]const Vert3D, vcount: i32, indices: ?[*]const u32, icount: i32) void;
pub extern fn pg_mesh_destroy(mesh: i32) void;
pub extern fn pg_draw_mesh(mesh: i32, model: ?[*]const f32, prim: i32) void;
pub extern fn pg_draw_verts_3d(verts: [*]const Vert3D, vcount: i32, model: ?[*]const f32, prim: i32) void;

pub extern fn pg_shader_create(vert: ?[*:0]const u8, frag: [*:0]const u8) i32;
pub extern fn pg_shader_use(shader: i32) void;
pub extern fn pg_shader_destroy(shader: i32) void;
pub extern fn pg_draw_fullscreen() void;
pub extern fn pg_uniform_f(shader: i32, name: [*:0]const u8, vals: [*]const f32, count: i32) void;
pub extern fn pg_uniform_i(shader: i32, name: [*:0]const u8, val: i32) void;
pub extern fn pg_uniform_tex(shader: i32, name: [*:0]const u8, slot: i32, tex: i32) void;
pub extern fn pg_target_create(w: i32, h: i32, has_depth: i32) i32;
pub extern fn pg_target_bind(target: i32) void;
pub extern fn pg_target_tex(target: i32) i32;
pub extern fn pg_target_destroy(target: i32) void;

pub fn init(w: i32, h: i32, title: [*:0]const u8) bool { return pg_init(w, h, title) != 0; }
pub fn frame() bool { return pg_frame() != 0; }
pub fn present() void { pg_present(); }
pub fn clear(color: u32) void { pg_clear(color); }
pub fn rect(x: f32, y: f32, w: f32, h: f32, color: u32) void { pg_rect(x, y, w, h, color); }
pub fn circle(cx: f32, cy: f32, r: f32, color: u32) void { pg_circle(cx, cy, r, color); }
pub fn line(x0: f32, y0: f32, x1: f32, y1: f32, lw: f32, color: u32) void { pg_line(x0, y0, x1, y1, lw, color); }
pub fn tri(x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, color: u32) void { pg_tri(x0, y0, x1, y1, x2, y2, color); }
pub fn text(x: f32, y: f32, size: f32, color: u32, utf8: [*:0]const u8) void { pg_text(x, y, size, color, utf8); }

pub fn rgba(r: i32, g: i32, b: i32, a: i32) u32 {
    const rr: u32 = @intCast(if (r < 0) 0 else if (r > 255) 255 else r);
    const gg: u32 = @intCast(if (g < 0) 0 else if (g > 255) 255 else g);
    const bb: u32 = @intCast(if (b < 0) 0 else if (b > 255) 255 else b);
    const aa: u32 = @intCast(if (a < 0) 0 else if (a > 255) 255 else a);
    return (rr << 24) | (gg << 16) | (bb << 8) | aa;
}

pub fn rgb(r: i32, g: i32, b: i32) u32 { return rgba(r, g, b, 255); }

pub fn packRgba(c: u32) u32 {
    const r = (c >> 24) & 0xFF;
    const g = (c >> 16) & 0xFF;
    const b = (c >> 8) & 0xFF;
    const a = c & 0xFF;
    return (a << 24) | (b << 16) | (g << 8) | r;
}

pub fn colormap(t: f32, cmap: i32) u32 {
    if (cmap == CMAP_GRAY) {
        const c: f32 = if (!(t > 0.0)) 0.0 else if (t > 1.0) 1.0 else t;
        const v: i32 = @intFromFloat(c * 255.0 + 0.5);
        return rgb(v, v, v);
    }
    const stops: [5][3]i32 = switch (cmap) {
        CMAP_PLASMA => .{ .{13, 8, 135}, .{126, 3, 168}, .{204, 71, 120}, .{248, 149, 64}, .{240, 249, 33} },
        CMAP_INFERNO => .{ .{0, 0, 4}, .{87, 16, 110}, .{188, 55, 84}, .{249, 142, 9}, .{252, 255, 164} },
        CMAP_TURBO => .{ .{48, 18, 59}, .{40, 188, 235}, .{164, 252, 60}, .{251, 126, 33}, .{122, 4, 3} },
        CMAP_COOLWARM => .{ .{59, 76, 192}, .{141, 176, 254}, .{221, 221, 221}, .{244, 154, 123}, .{180, 4, 38} },
        else => .{ .{68, 1, 84}, .{59, 82, 139}, .{33, 145, 140}, .{94, 201, 98}, .{253, 231, 37} },
    };
    if (!(t > 0.0)) return rgb(stops[0][0], stops[0][1], stops[0][2]);
    if (t >= 1.0) return rgb(stops[4][0], stops[4][1], stops[4][2]);
    const pos = t * 4.0;
    const idx: usize = @min(@as(usize, @intFromFloat(pos)), 3);
    const f = pos - @as(f32, @floatFromInt(idx));
    const lerp = struct {
        fn call(a: i32, b: i32, u: f32) i32 {
            const af: f32 = @floatFromInt(a);
            const bf: f32 = @floatFromInt(b);
            return @intFromFloat(af + (bf - af) * u + 0.5);
        }
    }.call;
    return rgb(
        lerp(stops[idx][0], stops[idx + 1][0], f),
        lerp(stops[idx][1], stops[idx + 1][1], f),
        lerp(stops[idx][2], stops[idx + 1][2], f),
    );
}

pub fn mat4Identity() [16]f32 {
    return .{ 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1 };
}

pub fn mat4Perspective(fov_rad: f32, aspect: f32, znear: f32, zfar: f32) [16]f32 {
    const t: f32 = @floatCast(tan(@as(f64, fov_rad) * 0.5));
    if (t == 0.0 or aspect == 0.0 or znear == zfar) return mat4Identity();
    const f: f32 = 1.0 / t;
    const nf = 1.0 / (znear - zfar);
    return .{
        f / aspect, 0, 0, 0,
        0, f, 0, 0,
        0, 0, (zfar + znear) * nf, -1,
        0, 0, (2.0 * zfar * znear) * nf, 0,
    };
}

pub fn mat4LookAt(ex: f32, ey: f32, ez: f32, tx: f32, ty: f32, tz: f32, ux: f32, uy: f32, uz: f32) [16]f32 {
    var fx = tx - ex;
    var fy = ty - ey;
    var fz = tz - ez;
    const fl = @sqrt(fx * fx + fy * fy + fz * fz);
    if (fl > 1e-6) { fx /= fl; fy /= fl; fz /= fl; }
    var sx = fy * uz - fz * uy;
    var sy = fz * ux - fx * uz;
    var sz = fx * uy - fy * ux;
    const sl = @sqrt(sx * sx + sy * sy + sz * sz);
    if (sl > 1e-6) { sx /= sl; sy /= sl; sz /= sl; }
    const vx = sy * fz - sz * fy;
    const vy = sz * fx - sx * fz;
    const vz = sx * fy - sy * fx;
    return .{
        sx, vx, -fx, 0,
        sy, vy, -fy, 0,
        sz, vz, -fz, 0,
        -(sx * ex + sy * ey + sz * ez),
        -(vx * ex + vy * ey + vz * ez),
        fx * ex + fy * ey + fz * ez,
        1,
    };
}
"#;

pub const PLAYGROUND_FORTRAN: &str = r#"module playground
  use, intrinsic :: iso_c_binding
  implicit none

  integer(c_int), parameter :: PG_INIT_RESIZABLE       = 1
  integer(c_int), parameter :: PG_INIT_PIXELATED       = 2
  integer(c_int), parameter :: PG_INIT_ANTIALIAS       = 4
  integer(c_int), parameter :: PG_INIT_DEPTH           = 8
  integer(c_int), parameter :: PG_INIT_PRESERVE_BUFFER = 16

  integer(c_int), parameter :: PG_CAP_2D       = 1
  integer(c_int), parameter :: PG_CAP_WEBGL2   = 2
  integer(c_int), parameter :: PG_CAP_HEADLESS = 4
  integer(c_int), parameter :: PG_CAP_CONTROLS = 8

  integer(c_int), parameter :: PG_PIXFMT_RGBA8 = 0
  integer(c_int), parameter :: PG_PIXFMT_XRGB8 = 1
  integer(c_int), parameter :: PG_PIXFMT_RGB8  = 2
  integer(c_int), parameter :: PG_PIXFMT_R8    = 3

  integer(c_int), parameter :: PG_FILTER_NEAREST = 0
  integer(c_int), parameter :: PG_FILTER_LINEAR  = 1

  integer(c_int), parameter :: PG_BLEND_ALPHA    = 0
  integer(c_int), parameter :: PG_BLEND_ADD      = 1
  integer(c_int), parameter :: PG_BLEND_MULTIPLY = 2
  integer(c_int), parameter :: PG_BLEND_NONE     = 3

  integer(c_int), parameter :: PG_USAGE_STATIC  = 0
  integer(c_int), parameter :: PG_USAGE_DYNAMIC = 1

  integer(c_int), parameter :: PG_PRIM_TRIS   = 0
  integer(c_int), parameter :: PG_PRIM_LINES  = 1
  integer(c_int), parameter :: PG_PRIM_POINTS = 2

  integer(c_int), parameter :: PG_3D_DEPTH_TEST  = 1
  integer(c_int), parameter :: PG_3D_DEPTH_WRITE = 2
  integer(c_int), parameter :: PG_3D_CULL_BACK   = 4
  integer(c_int), parameter :: PG_3D_CULL_FRONT  = 8
  integer(c_int), parameter :: PG_3D_WIREFRAME   = 16
  integer(c_int), parameter :: PG_3D_LIT         = 32
  integer(c_int), parameter :: PG_3D_BLEND       = 64

  integer(c_int), parameter :: PG_LIGHT_OFF   = 0
  integer(c_int), parameter :: PG_LIGHT_DIR   = 1
  integer(c_int), parameter :: PG_LIGHT_POINT = 2

  integer(c_int), parameter :: PG_MOUSE_LEFT   = 1
  integer(c_int), parameter :: PG_MOUSE_RIGHT  = 2
  integer(c_int), parameter :: PG_MOUSE_MIDDLE = 4

  integer(c_int), parameter :: PG_KEY_SPACE     = 32
  integer(c_int), parameter :: PG_KEY_ESCAPE    = 256
  integer(c_int), parameter :: PG_KEY_ENTER     = 257
  integer(c_int), parameter :: PG_KEY_TAB       = 258
  integer(c_int), parameter :: PG_KEY_BACKSPACE = 259
  integer(c_int), parameter :: PG_KEY_LEFT      = 260
  integer(c_int), parameter :: PG_KEY_RIGHT     = 261
  integer(c_int), parameter :: PG_KEY_UP        = 262
  ! Fortran names ignore case: PG_KEY_DOWN would name the function pg_key_down.
  integer(c_int), parameter :: PG_KEY_ARROW_DOWN = 263
  integer(c_int), parameter :: PG_KEY_SHIFT     = 264
  integer(c_int), parameter :: PG_KEY_CTRL      = 265
  integer(c_int), parameter :: PG_KEY_ALT       = 266
  integer(c_int), parameter :: PG_KEY_HOME      = 267
  integer(c_int), parameter :: PG_KEY_END       = 268
  integer(c_int), parameter :: PG_KEY_PAGE_UP   = 269
  integer(c_int), parameter :: PG_KEY_PAGE_DOWN = 270
  integer(c_int), parameter :: PG_KEY_F1        = 290
  integer(c_int), parameter :: PG_KEY_F2        = 291
  integer(c_int), parameter :: PG_KEY_F3        = 292
  integer(c_int), parameter :: PG_KEY_F4        = 293
  integer(c_int), parameter :: PG_KEY_F5        = 294
  integer(c_int), parameter :: PG_KEY_F6        = 295
  integer(c_int), parameter :: PG_KEY_F7        = 296
  integer(c_int), parameter :: PG_KEY_F8        = 297
  integer(c_int), parameter :: PG_KEY_F9        = 298
  integer(c_int), parameter :: PG_KEY_F10       = 299
  integer(c_int), parameter :: PG_KEY_F11       = 300
  integer(c_int), parameter :: PG_KEY_F12       = 301

  integer(c_int), parameter :: PG_MOD_SHIFT = 1
  integer(c_int), parameter :: PG_MOD_CTRL  = 2
  integer(c_int), parameter :: PG_MOD_ALT   = 4
  integer(c_int), parameter :: PG_MOD_META  = 8

  integer(c_int), parameter :: PG_EVT_NONE       = 0
  integer(c_int), parameter :: PG_EVT_KEY_DOWN   = 1
  integer(c_int), parameter :: PG_EVT_KEY_UP     = 2
  integer(c_int), parameter :: PG_EVT_CHAR       = 3
  integer(c_int), parameter :: PG_EVT_MOUSE_MOVE = 4
  integer(c_int), parameter :: PG_EVT_MOUSE_DOWN = 5
  integer(c_int), parameter :: PG_EVT_MOUSE_UP   = 6
  integer(c_int), parameter :: PG_EVT_WHEEL      = 7
  integer(c_int), parameter :: PG_EVT_RESIZE     = 8

  integer(c_int), parameter :: PG_K_SPACE  = 32
  integer(c_int), parameter :: PG_K_ESCAPE = 256
  integer(c_int), parameter :: PG_K_LEFT   = 260
  integer(c_int), parameter :: PG_K_RIGHT  = 261
  integer(c_int), parameter :: PG_K_UP     = 262
  integer(c_int), parameter :: PG_K_DOWN   = 263

  integer(c_int), parameter :: PG_CMAP_VIRIDIS  = 0
  integer(c_int), parameter :: PG_CMAP_PLASMA   = 1
  integer(c_int), parameter :: PG_CMAP_INFERNO  = 2
  integer(c_int), parameter :: PG_CMAP_TURBO    = 3
  integer(c_int), parameter :: PG_CMAP_COOLWARM = 4
  integer(c_int), parameter :: PG_CMAP_GRAY     = 5

  type, bind(c) :: pg_event
    integer(c_int32_t) :: kind, code, mods, codepoint
    real(c_float)      :: x, y, dx, dy
  end type pg_event

  type, bind(c) :: pg_vert2d
    real(c_float)      :: x, y, u, v
    integer(c_int32_t) :: color
  end type pg_vert2d

  type, bind(c) :: pg_vert3d
    real(c_float)      :: x, y, z, nx, ny, nz, u, v
    integer(c_int32_t) :: color
  end type pg_vert3d

  interface
    function pg_init_c(w, h, title) bind(c, name="pg_init") result(ok)
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: w, h
      type(c_ptr), value :: title
      integer(c_int32_t) :: ok
    end function pg_init_c

    function pg_init_ex_c(w, h, title, flags) bind(c, name="pg_init_ex") result(ok)
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: w, h, flags
      type(c_ptr), value :: title
      integer(c_int32_t) :: ok
    end function pg_init_ex_c

    function pg_frame() bind(c, name="pg_frame") result(cont)
      import :: c_int32_t
      integer(c_int32_t) :: cont
    end function pg_frame

    subroutine pg_present() bind(c, name="pg_present")
    end subroutine pg_present

    function pg_width() bind(c, name="pg_width") result(w)
      import :: c_int32_t
      integer(c_int32_t) :: w
    end function pg_width

    function pg_height() bind(c, name="pg_height") result(h)
      import :: c_int32_t
      integer(c_int32_t) :: h
    end function pg_height

    function pg_time() bind(c, name="pg_time") result(t)
      import :: c_double
      real(c_double) :: t
    end function pg_time

    function pg_dt() bind(c, name="pg_dt") result(dt)
      import :: c_float
      real(c_float) :: dt
    end function pg_dt

    function pg_caps() bind(c, name="pg_caps") result(caps)
      import :: c_int32_t
      integer(c_int32_t) :: caps
    end function pg_caps

    function pg_key_down(key) bind(c, name="pg_key_down") result(v)
      import :: c_int32_t
      integer(c_int32_t), value :: key
      integer(c_int32_t) :: v
    end function pg_key_down

    function pg_key_pressed(key) bind(c, name="pg_key_pressed") result(v)
      import :: c_int32_t
      integer(c_int32_t), value :: key
      integer(c_int32_t) :: v
    end function pg_key_pressed

    subroutine pg_mouse(x, y, buttons) bind(c, name="pg_mouse")
      import :: c_float, c_int32_t
      real(c_float), intent(out) :: x, y
      integer(c_int32_t), intent(out) :: buttons
    end subroutine pg_mouse

    subroutine pg_mouse_delta(dx, dy, wheel) bind(c, name="pg_mouse_delta")
      import :: c_float
      real(c_float), intent(out) :: dx, dy, wheel
    end subroutine pg_mouse_delta

    function pg_slider_f_c(id, label, min_v, max_v, def_v, step) bind(c, name="pg_slider_f") result(v)
      import :: c_ptr, c_float
      type(c_ptr), value :: id, label
      real(c_float), value :: min_v, max_v, def_v, step
      real(c_float) :: v
    end function pg_slider_f_c

    function pg_slider_i_c(id, label, min_v, max_v, def_v) bind(c, name="pg_slider_i") result(v)
      import :: c_ptr, c_int32_t
      type(c_ptr), value :: id, label
      integer(c_int32_t), value :: min_v, max_v, def_v
      integer(c_int32_t) :: v
    end function pg_slider_i_c

    function pg_checkbox_c(id, label, def_v) bind(c, name="pg_checkbox") result(v)
      import :: c_ptr, c_int32_t
      type(c_ptr), value :: id, label
      integer(c_int32_t), value :: def_v
      integer(c_int32_t) :: v
    end function pg_checkbox_c

    function pg_button_c(id, label) bind(c, name="pg_button") result(v)
      import :: c_ptr, c_int32_t
      type(c_ptr), value :: id, label
      integer(c_int32_t) :: v
    end function pg_button_c

    function pg_select_c(id, label, opts, def_idx) bind(c, name="pg_select") result(v)
      import :: c_ptr, c_int32_t
      type(c_ptr), value :: id, label, opts
      integer(c_int32_t), value :: def_idx
      integer(c_int32_t) :: v
    end function pg_select_c

    subroutine pg_blit(pixels, w, h) bind(c, name="pg_blit")
      import :: c_int32_t
      integer(c_int32_t), intent(in) :: pixels(*)
      integer(c_int32_t), value :: w, h
    end subroutine pg_blit

    subroutine pg_blit_ex(pixels, w, h, stride_bytes, fmt, dx, dy, dw, dh, filter) bind(c, name="pg_blit_ex")
      import :: c_int32_t, c_float
      integer(c_int32_t), intent(in) :: pixels(*)
      integer(c_int32_t), value :: w, h, stride_bytes, fmt, filter
      real(c_float), value :: dx, dy, dw, dh
    end subroutine pg_blit_ex

    subroutine pg_clear(rgba) bind(c, name="pg_clear")
      import :: c_int32_t
      integer(c_int32_t), value :: rgba
    end subroutine pg_clear

    subroutine pg_save() bind(c, name="pg_save")
    end subroutine pg_save

    subroutine pg_restore() bind(c, name="pg_restore")
    end subroutine pg_restore

    subroutine pg_translate(x, y) bind(c, name="pg_translate")
      import :: c_float
      real(c_float), value :: x, y
    end subroutine pg_translate

    subroutine pg_rotate(rad) bind(c, name="pg_rotate")
      import :: c_float
      real(c_float), value :: rad
    end subroutine pg_rotate

    subroutine pg_scale(sx, sy) bind(c, name="pg_scale")
      import :: c_float
      real(c_float), value :: sx, sy
    end subroutine pg_scale

    subroutine pg_clip(x, y, w, h) bind(c, name="pg_clip")
      import :: c_float
      real(c_float), value :: x, y, w, h
    end subroutine pg_clip

    subroutine pg_unclip() bind(c, name="pg_unclip")
    end subroutine pg_unclip

    subroutine pg_blend(mode) bind(c, name="pg_blend")
      import :: c_int32_t
      integer(c_int32_t), value :: mode
    end subroutine pg_blend

    subroutine pg_rect(x, y, w, h, rgba) bind(c, name="pg_rect")
      import :: c_float, c_int32_t
      real(c_float), value :: x, y, w, h
      integer(c_int32_t), value :: rgba
    end subroutine pg_rect

    subroutine pg_rect_stroke(x, y, w, h, lw, rgba) bind(c, name="pg_rect_stroke")
      import :: c_float, c_int32_t
      real(c_float), value :: x, y, w, h, lw
      integer(c_int32_t), value :: rgba
    end subroutine pg_rect_stroke

    subroutine pg_circle(cx, cy, r, rgba) bind(c, name="pg_circle")
      import :: c_float, c_int32_t
      real(c_float), value :: cx, cy, r
      integer(c_int32_t), value :: rgba
    end subroutine pg_circle

    subroutine pg_circle_stroke(cx, cy, r, lw, rgba) bind(c, name="pg_circle_stroke")
      import :: c_float, c_int32_t
      real(c_float), value :: cx, cy, r, lw
      integer(c_int32_t), value :: rgba
    end subroutine pg_circle_stroke

    subroutine pg_line(x0, y0, x1, y1, lw, rgba) bind(c, name="pg_line")
      import :: c_float, c_int32_t
      real(c_float), value :: x0, y0, x1, y1, lw
      integer(c_int32_t), value :: rgba
    end subroutine pg_line

    subroutine pg_tri(x0, y0, x1, y1, x2, y2, rgba) bind(c, name="pg_tri")
      import :: c_float, c_int32_t
      real(c_float), value :: x0, y0, x1, y1, x2, y2
      integer(c_int32_t), value :: rgba
    end subroutine pg_tri

    subroutine pg_text_c(x, y, sz, rgba, utf8) bind(c, name="pg_text")
      import :: c_float, c_int32_t, c_ptr
      real(c_float), value :: x, y, sz
      integer(c_int32_t), value :: rgba
      type(c_ptr), value :: utf8
    end subroutine pg_text_c

    subroutine pg_3d_begin(view, proj) bind(c, name="pg_3d_begin")
      import :: c_float
      real(c_float), intent(in) :: view(16), proj(16)
    end subroutine pg_3d_begin

    subroutine pg_3d_end() bind(c, name="pg_3d_end")
    end subroutine pg_3d_end

    subroutine pg_3d_clear_depth() bind(c, name="pg_3d_clear_depth")
    end subroutine pg_3d_clear_depth

    subroutine pg_3d_state(flags) bind(c, name="pg_3d_state")
      import :: c_int32_t
      integer(c_int32_t), value :: flags
    end subroutine pg_3d_state

    subroutine pg_3d_ambient(r, g, b) bind(c, name="pg_3d_ambient")
      import :: c_float
      real(c_float), value :: r, g, b
    end subroutine pg_3d_ambient

    subroutine pg_3d_light(slot, ltype, x, y, z, r, g, b, intensity) bind(c, name="pg_3d_light")
      import :: c_int32_t, c_float
      integer(c_int32_t), value :: slot, ltype
      real(c_float), value :: x, y, z, r, g, b, intensity
    end subroutine pg_3d_light

    subroutine pg_3d_material(base_rgba, spec, shininess, tex) bind(c, name="pg_3d_material")
      import :: c_int32_t, c_float
      integer(c_int32_t), value :: base_rgba, tex
      real(c_float), value :: spec, shininess
    end subroutine pg_3d_material

    subroutine pg_draw_verts_3d(verts, vcount, model, prim) bind(c, name="pg_draw_verts_3d")
      import :: pg_vert3d, c_int32_t, c_float
      type(pg_vert3d), intent(in) :: verts(*)
      integer(c_int32_t), value :: vcount, prim
      real(c_float), intent(in) :: model(16)
    end subroutine pg_draw_verts_3d

    function pg_shader_create_c(vert, frag) bind(c, name="pg_shader_create") result(sh)
      import :: c_ptr, c_int32_t
      type(c_ptr), value :: vert, frag
      integer(c_int32_t) :: sh
    end function pg_shader_create_c

    subroutine pg_shader_use(shader) bind(c, name="pg_shader_use")
      import :: c_int32_t
      integer(c_int32_t), value :: shader
    end subroutine pg_shader_use

    subroutine pg_shader_destroy(shader) bind(c, name="pg_shader_destroy")
      import :: c_int32_t
      integer(c_int32_t), value :: shader
    end subroutine pg_shader_destroy

    subroutine pg_draw_fullscreen() bind(c, name="pg_draw_fullscreen")
    end subroutine pg_draw_fullscreen

    function pg_key_released(key) bind(c, name="pg_key_released") result(v)
      import :: c_int32_t
      integer(c_int32_t), value :: key
      integer(c_int32_t) :: v
    end function pg_key_released

    function pg_poll_event(ev) bind(c, name="pg_poll_event") result(got)
      import :: pg_event, c_int32_t
      type(pg_event), intent(out) :: ev
      integer(c_int32_t) :: got
    end function pg_poll_event

    function pg_tex_create(w, h, fmt, filter, pixels) bind(c, name="pg_tex_create") result(tex)
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: w, h, fmt, filter
      type(c_ptr), value :: pixels
      integer(c_int32_t) :: tex
    end function pg_tex_create

    subroutine pg_tex_update(tex, x, y, w, h, fmt, pixels) bind(c, name="pg_tex_update")
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: tex, x, y, w, h, fmt
      type(c_ptr), value :: pixels
    end subroutine pg_tex_update

    subroutine pg_tex_destroy(tex) bind(c, name="pg_tex_destroy")
      import :: c_int32_t
      integer(c_int32_t), value :: tex
    end subroutine pg_tex_destroy

    subroutine pg_sprite(tex, sx, sy, sw, sh, dx, dy, dw, dh, tint_rgba) bind(c, name="pg_sprite")
      import :: c_int32_t, c_float
      integer(c_int32_t), value :: tex, tint_rgba
      real(c_float), value :: sx, sy, sw, sh, dx, dy, dw, dh
    end subroutine pg_sprite

    subroutine pg_poly(xy, count, rgba, stroke_w) bind(c, name="pg_poly")
      import :: c_int32_t, c_float
      real(c_float), intent(in) :: xy(*)
      integer(c_int32_t), value :: count, rgba
      real(c_float), value :: stroke_w
    end subroutine pg_poly

    subroutine pg_quads_2d(verts, vert_count, tex) bind(c, name="pg_quads_2d")
      import :: pg_vert2d, c_int32_t
      type(pg_vert2d), intent(in) :: verts(*)
      integer(c_int32_t), value :: vert_count, tex
    end subroutine pg_quads_2d

    function pg_mesh_create(verts, vert_count, indices, index_count, usage) &
        bind(c, name="pg_mesh_create") result(mesh)
      import :: pg_vert3d, c_int32_t, c_ptr
      type(pg_vert3d), intent(in) :: verts(*)
      integer(c_int32_t), value :: vert_count, index_count, usage
      type(c_ptr), value :: indices
      integer(c_int32_t) :: mesh
    end function pg_mesh_create

    subroutine pg_mesh_update(mesh, verts, vert_count, indices, index_count) bind(c, name="pg_mesh_update")
      import :: pg_vert3d, c_int32_t, c_ptr
      integer(c_int32_t), value :: mesh, vert_count, index_count
      type(pg_vert3d), intent(in) :: verts(*)
      type(c_ptr), value :: indices
    end subroutine pg_mesh_update

    subroutine pg_mesh_destroy(mesh) bind(c, name="pg_mesh_destroy")
      import :: c_int32_t
      integer(c_int32_t), value :: mesh
    end subroutine pg_mesh_destroy

    subroutine pg_draw_mesh(mesh, model, prim) bind(c, name="pg_draw_mesh")
      import :: c_int32_t, c_float
      integer(c_int32_t), value :: mesh, prim
      real(c_float), intent(in) :: model(16)
    end subroutine pg_draw_mesh

    subroutine pg_uniform_f_c(shader, name, vals, count) bind(c, name="pg_uniform_f")
      import :: c_int32_t, c_float, c_ptr
      integer(c_int32_t), value :: shader, count
      type(c_ptr), value :: name
      real(c_float), intent(in) :: vals(*)
    end subroutine pg_uniform_f_c

    subroutine pg_uniform_i_c(shader, name, val) bind(c, name="pg_uniform_i")
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: shader, val
      type(c_ptr), value :: name
    end subroutine pg_uniform_i_c

    subroutine pg_uniform_tex_c(shader, name, slot, tex) bind(c, name="pg_uniform_tex")
      import :: c_int32_t, c_ptr
      integer(c_int32_t), value :: shader, slot, tex
      type(c_ptr), value :: name
    end subroutine pg_uniform_tex_c

    function pg_target_create(w, h, has_depth) bind(c, name="pg_target_create") result(target)
      import :: c_int32_t
      integer(c_int32_t), value :: w, h, has_depth
      integer(c_int32_t) :: target
    end function pg_target_create

    function pg_target_tex(target) bind(c, name="pg_target_tex") result(tex)
      import :: c_int32_t
      integer(c_int32_t), value :: target
      integer(c_int32_t) :: tex
    end function pg_target_tex

    subroutine pg_target_bind(target) bind(c, name="pg_target_bind")
      import :: c_int32_t
      integer(c_int32_t), value :: target
    end subroutine pg_target_bind

    subroutine pg_target_destroy(target) bind(c, name="pg_target_destroy")
      import :: c_int32_t
      integer(c_int32_t), value :: target
    end subroutine pg_target_destroy
  end interface

contains

  subroutine pg_fill_cstr(src, dst)
    character(len=*), intent(in) :: src
    character(len=1, kind=c_char), intent(out) :: dst(:)
    integer :: i, n
    n = min(len_trim(src), size(dst) - 1)
    do i = 1, n
      dst(i) = src(i:i)
    end do
    dst(n + 1) = c_null_char
  end subroutine pg_fill_cstr

  integer(c_int32_t) function pg_init(w, h, title)
    integer(c_int32_t), intent(in) :: w, h
    character(len=*), intent(in) :: title
    character(len=1, kind=c_char), target :: buf(256)
    call pg_fill_cstr(title, buf)
    pg_init = pg_init_c(w, h, c_loc(buf(1)))
  end function pg_init

  subroutine pg_text(x, y, sz, rgba, utf8)
    real(c_float), intent(in) :: x, y, sz
    integer(c_int32_t), intent(in) :: rgba
    character(len=*), intent(in) :: utf8
    character(len=1, kind=c_char), target :: buf(512)
    call pg_fill_cstr(utf8, buf)
    call pg_text_c(x, y, sz, rgba, c_loc(buf(1)))
  end subroutine pg_text

  real(c_float) function pg_slider_f(id, label, min_v, max_v, def_v, step)
    character(len=*), intent(in) :: id, label
    real(c_float), intent(in) :: min_v, max_v, def_v, step
    character(len=1, kind=c_char), target :: bid(64), blbl(128)
    call pg_fill_cstr(id, bid)
    call pg_fill_cstr(label, blbl)
    pg_slider_f = pg_slider_f_c(c_loc(bid(1)), c_loc(blbl(1)), min_v, max_v, def_v, step)
  end function pg_slider_f

  integer(c_int32_t) function pg_slider_i(id, label, min_v, max_v, def_v)
    character(len=*), intent(in) :: id, label
    integer(c_int32_t), intent(in) :: min_v, max_v, def_v
    character(len=1, kind=c_char), target :: bid(64), blbl(128)
    call pg_fill_cstr(id, bid)
    call pg_fill_cstr(label, blbl)
    pg_slider_i = pg_slider_i_c(c_loc(bid(1)), c_loc(blbl(1)), min_v, max_v, def_v)
  end function pg_slider_i

  integer(c_int32_t) function pg_checkbox(id, label, def_v)
    character(len=*), intent(in) :: id, label
    integer(c_int32_t), intent(in) :: def_v
    character(len=1, kind=c_char), target :: bid(64), blbl(128)
    call pg_fill_cstr(id, bid)
    call pg_fill_cstr(label, blbl)
    pg_checkbox = pg_checkbox_c(c_loc(bid(1)), c_loc(blbl(1)), def_v)
  end function pg_checkbox

  integer(c_int32_t) function pg_button(id, label)
    character(len=*), intent(in) :: id, label
    character(len=1, kind=c_char), target :: bid(64), blbl(128)
    call pg_fill_cstr(id, bid)
    call pg_fill_cstr(label, blbl)
    pg_button = pg_button_c(c_loc(bid(1)), c_loc(blbl(1)))
  end function pg_button

  integer(c_int32_t) function pg_select(id, label, opts, def_idx)
    character(len=*), intent(in) :: id, label, opts
    integer(c_int32_t), intent(in) :: def_idx
    character(len=1, kind=c_char), target :: bid(64), blbl(128), bopt(512)
    call pg_fill_cstr(id, bid)
    call pg_fill_cstr(label, blbl)
    call pg_fill_cstr(opts, bopt)
    pg_select = pg_select_c(c_loc(bid(1)), c_loc(blbl(1)), c_loc(bopt(1)), def_idx)
  end function pg_select

  integer(c_int32_t) function pg_rgba(r, g, b, a)
    integer, intent(in) :: r, g, b, a
    integer(c_int32_t) :: rr, gg, bb, aa
    rr = max(0, min(255, r))
    gg = max(0, min(255, g))
    bb = max(0, min(255, b))
    aa = max(0, min(255, a))
    pg_rgba = ior(ior(ishft(rr, 24), ishft(gg, 16)), ior(ishft(bb, 8), aa))
  end function pg_rgba

  integer(c_int32_t) function pg_rgb(r, g, b)
    integer, intent(in) :: r, g, b
    pg_rgb = pg_rgba(r, g, b, 255)
  end function pg_rgb

  integer(c_int32_t) function pg_pack_rgba(c)
    integer(c_int32_t), intent(in) :: c
    integer(c_int32_t) :: r, g, b, a
    r = iand(ishft(c, -24), 255)
    g = iand(ishft(c, -16), 255)
    b = iand(ishft(c, -8), 255)
    a = iand(c, 255)
    pg_pack_rgba = ior(ior(ishft(a, 24), ishft(b, 16)), ior(ishft(g, 8), r))
  end function pg_pack_rgba

  integer(c_int32_t) function pg_colormap(t, cmap)
    real(c_float), intent(in) :: t
    integer, intent(in) :: cmap
    integer :: s(15), idx, k, r, g, b
    real(c_float) :: pos, f
    if (cmap == PG_CMAP_GRAY) then
      if (.not. (t > 0.0_c_float)) then
        r = 0
      else if (t > 1.0_c_float) then
        r = 255
      else
        r = int(t * 255.0_c_float + 0.5_c_float)
      end if
      pg_colormap = pg_rgb(r, r, r)
      return
    end if
    if (cmap == PG_CMAP_PLASMA) then
      s = [13,8,135, 126,3,168, 204,71,120, 248,149,64, 240,249,33]
    else if (cmap == PG_CMAP_INFERNO) then
      s = [0,0,4, 87,16,110, 188,55,84, 249,142,9, 252,255,164]
    else if (cmap == PG_CMAP_TURBO) then
      s = [48,18,59, 40,188,235, 164,252,60, 251,126,33, 122,4,3]
    else if (cmap == PG_CMAP_COOLWARM) then
      s = [59,76,192, 141,176,254, 221,221,221, 244,154,123, 180,4,38]
    else
      s = [68,1,84, 59,82,139, 33,145,140, 94,201,98, 253,231,37]
    end if
    if (.not. (t > 0.0_c_float)) then
      pg_colormap = pg_rgb(s(1), s(2), s(3))
      return
    end if
    if (t >= 1.0_c_float) then
      pg_colormap = pg_rgb(s(13), s(14), s(15))
      return
    end if
    pos = t * 4.0_c_float
    idx = min(int(pos), 3)
    f = pos - real(idx, c_float)
    k = idx * 3 + 1
    r = int(real(s(k), c_float) + real(s(k + 3) - s(k), c_float) * f + 0.5_c_float)
    g = int(real(s(k + 1), c_float) + real(s(k + 4) - s(k + 1), c_float) * f + 0.5_c_float)
    b = int(real(s(k + 2), c_float) + real(s(k + 5) - s(k + 2), c_float) * f + 0.5_c_float)
    pg_colormap = pg_rgb(r, g, b)
  end function pg_colormap

  subroutine pg_mat4_identity(m)
    real(c_float), intent(out) :: m(16)
    m = 0.0_c_float
    m(1) = 1.0_c_float
    m(6) = 1.0_c_float
    m(11) = 1.0_c_float
    m(16) = 1.0_c_float
  end subroutine pg_mat4_identity

  subroutine pg_mat4_perspective(m, fov_rad, aspect, znear, zfar)
    real(c_float), intent(out) :: m(16)
    real(c_float), intent(in) :: fov_rad, aspect, znear, zfar
    real(c_float) :: t, f, nf
    t = tan(fov_rad * 0.5_c_float)
    if (abs(t) < 1.0e-8_c_float .or. abs(aspect) < 1.0e-8_c_float .or. abs(znear - zfar) < 1.0e-8_c_float) then
      call pg_mat4_identity(m)
      return
    end if
    m = 0.0_c_float
    f = 1.0_c_float / t
    nf = 1.0_c_float / (znear - zfar)
    m(1) = f / aspect
    m(6) = f
    m(11) = (zfar + znear) * nf
    m(12) = -1.0_c_float
    m(15) = (2.0_c_float * zfar * znear) * nf
  end subroutine pg_mat4_perspective

  subroutine pg_mat4_look_at(m, ex, ey, ez, tx, ty, tz, ux, uy, uz)
    real(c_float), intent(out) :: m(16)
    real(c_float), intent(in) :: ex, ey, ez, tx, ty, tz, ux, uy, uz
    real(c_float) :: fx, fy, fz, fl, sx, sy, sz, sl, vx, vy, vz
    fx = tx - ex; fy = ty - ey; fz = tz - ez
    fl = sqrt(fx * fx + fy * fy + fz * fz)
    if (fl > 1.0e-6_c_float) then
      fx = fx / fl; fy = fy / fl; fz = fz / fl
    end if
    sx = fy * uz - fz * uy
    sy = fz * ux - fx * uz
    sz = fx * uy - fy * ux
    sl = sqrt(sx * sx + sy * sy + sz * sz)
    if (sl > 1.0e-6_c_float) then
      sx = sx / sl; sy = sy / sl; sz = sz / sl
    end if
    vx = sy * fz - sz * fy
    vy = sz * fx - sx * fz
    vz = sx * fy - sy * fx
    m(1) = sx;  m(5) = sy;  m(9)  = sz;  m(13) = -(sx * ex + sy * ey + sz * ez)
    m(2) = vx;  m(6) = vy;  m(10) = vz;  m(14) = -(vx * ex + vy * ey + vz * ez)
    m(3) = -fx; m(7) = -fy; m(11) = -fz; m(15) =  (fx * ex + fy * ey + fz * ez)
    m(4) = 0.0_c_float; m(8) = 0.0_c_float; m(12) = 0.0_c_float; m(16) = 1.0_c_float
  end subroutine pg_mat4_look_at
  subroutine pg_uniform_f(shader, name, vals, count)
    integer(c_int32_t), intent(in) :: shader, count
    character(len=*), intent(in) :: name
    real(c_float), intent(in) :: vals(*)
    character(len=1, kind=c_char), target :: buf(256)
    call pg_fill_cstr(name, buf)
    call pg_uniform_f_c(shader, c_loc(buf(1)), vals, count)
  end subroutine pg_uniform_f

  subroutine pg_uniform_i(shader, name, val)
    integer(c_int32_t), intent(in) :: shader, val
    character(len=*), intent(in) :: name
    character(len=1, kind=c_char), target :: buf(256)
    call pg_fill_cstr(name, buf)
    call pg_uniform_i_c(shader, c_loc(buf(1)), val)
  end subroutine pg_uniform_i

  subroutine pg_uniform_tex(shader, name, slot, tex)
    integer(c_int32_t), intent(in) :: shader, slot, tex
    character(len=*), intent(in) :: name
    character(len=1, kind=c_char), target :: buf(256)
    call pg_fill_cstr(name, buf)
    call pg_uniform_tex_c(shader, c_loc(buf(1)), slot, tex)
  end subroutine pg_uniform_tex

end module playground
"#;
