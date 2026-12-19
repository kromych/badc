/* The playground's graphics, input and page controls. The playground's
   module supplies these functions to the programs it runs, and
   tools/libplayground supplies them to a native build. */
#ifndef BADC_PLAYGROUND_H
#define BADC_PLAYGROUND_H

#include <math.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Init flags */
enum {
    PG_INIT_RESIZABLE       = 1 << 0,
    PG_INIT_PIXELATED       = 1 << 1,
    PG_INIT_ANTIALIAS       = 1 << 2,
    PG_INIT_DEPTH           = 1 << 3,
    PG_INIT_PRESERVE_BUFFER = 1 << 4
};

/* Runtime capability bits returned by pg_caps() */
enum {
    PG_CAP_2D       = 1 << 0,
    PG_CAP_WEBGL2   = 1 << 1,
    PG_CAP_HEADLESS = 1 << 2,
    PG_CAP_CONTROLS = 1 << 3
};

/* Pixel buffer formats for pg_blit_ex / pg_tex_create / pg_tex_update */
enum {
    PG_PIXFMT_RGBA8 = 0, /* [R, G, B, A] byte order */
    PG_PIXFMT_XRGB8 = 1, /* 0x00RRGGBB uint32_t (alpha forced 255) */
    PG_PIXFMT_RGB8  = 2, /* [R, G, B] byte order (alpha forced 255) */
    PG_PIXFMT_R8    = 3  /* single-channel grayscale [L] -> [L, L, L, 255] */
};

/* Texture / blit sampling filter */
enum {
    PG_FILTER_NEAREST = 0,
    PG_FILTER_LINEAR  = 1
};

/* 2D blend modes */
enum {
    PG_BLEND_ALPHA    = 0,
    PG_BLEND_ADD      = 1,
    PG_BLEND_MULTIPLY = 2,
    PG_BLEND_NONE     = 3
};

/* Mesh buffer usage hints */
enum {
    PG_USAGE_STATIC  = 0,
    PG_USAGE_DYNAMIC = 1
};

/* 3D draw primitive topologies */
enum {
    PG_PRIM_TRIS   = 0,
    PG_PRIM_LINES  = 1,
    PG_PRIM_POINTS = 2
};

/* 3D pipeline state bits for pg_3d_state() */
enum {
    PG_3D_DEPTH_TEST  = 1 << 0,
    PG_3D_DEPTH_WRITE = 1 << 1,
    PG_3D_CULL_BACK   = 1 << 2,
    PG_3D_CULL_FRONT  = 1 << 3,
    PG_3D_WIREFRAME   = 1 << 4,
    PG_3D_LIT         = 1 << 5,
    PG_3D_BLEND       = 1 << 6
};

/* 3D light types for pg_3d_light() */
enum {
    PG_LIGHT_OFF   = 0,
    PG_LIGHT_DIR   = 1,
    PG_LIGHT_POINT = 2
};

/* Mouse button bits */
enum {
    PG_MOUSE_LEFT   = 1 << 0,
    PG_MOUSE_RIGHT  = 1 << 1,
    PG_MOUSE_MIDDLE = 1 << 2
};

/* Keyboard modifier bits */
enum {
    PG_MOD_SHIFT = 1 << 0,
    PG_MOD_CTRL  = 1 << 1,
    PG_MOD_ALT   = 1 << 2,
    PG_MOD_META  = 1 << 3
};

/* Event types returned in PgEvent.type */
enum {
    PG_EVT_NONE       = 0,
    PG_EVT_KEY_DOWN   = 1,
    PG_EVT_KEY_UP     = 2,
    PG_EVT_CHAR       = 3,
    PG_EVT_MOUSE_MOVE = 4,
    PG_EVT_MOUSE_DOWN = 5,
    PG_EVT_MOUSE_UP   = 6,
    PG_EVT_WHEEL      = 7,
    PG_EVT_RESIZE     = 8
};

/* Key codes (ASCII uppercase 'A'..'Z', '0'..'9', ' ' map to themselves) */
enum {
    PG_KEY_SPACE     = 32,
    PG_KEY_ESCAPE    = 256,
    PG_KEY_ENTER     = 257,
    PG_KEY_TAB       = 258,
    PG_KEY_BACKSPACE = 259,
    PG_KEY_LEFT      = 260,
    PG_KEY_RIGHT     = 261,
    PG_KEY_UP        = 262,
    PG_KEY_DOWN      = 263,
    PG_KEY_SHIFT     = 264,
    PG_KEY_CTRL      = 265,
    PG_KEY_ALT       = 266,
    PG_KEY_HOME      = 267,
    PG_KEY_END       = 268,
    PG_KEY_PAGE_UP   = 269,
    PG_KEY_PAGE_DOWN = 270,
    PG_KEY_F1        = 290,
    PG_KEY_F2        = 291,
    PG_KEY_F3        = 292,
    PG_KEY_F4        = 293,
    PG_KEY_F5        = 294,
    PG_KEY_F6        = 295,
    PG_KEY_F7        = 296,
    PG_KEY_F8        = 297,
    PG_KEY_F9        = 298,
    PG_KEY_F10       = 299,
    PG_KEY_F11       = 300,
    PG_KEY_F12       = 301
};

/* Scientific colormaps for pg_colormap() / pg_colormap_pixel() */
enum {
    PG_CMAP_VIRIDIS  = 0,
    PG_CMAP_PLASMA   = 1,
    PG_CMAP_INFERNO  = 2,
    PG_CMAP_TURBO    = 3,
    PG_CMAP_COOLWARM = 4,
    PG_CMAP_GRAY     = 5
};

/* Fixed-layout ABI structs (identical across all badc targets) */
typedef struct PgEvent {
    int32_t  type;
    int32_t  code;
    int32_t  mods;
    uint32_t codepoint;
    float    x;
    float    y;
    float    dx;
    float    dy;
} PgEvent;

typedef struct PgVert2D {
    float    x;
    float    y;
    float    u;
    float    v;
    uint32_t color; /* 0xRRGGBBAA */
} PgVert2D;

typedef struct PgVert3D {
    float    x;
    float    y;
    float    z;
    float    nx;
    float    ny;
    float    nz;
    float    u;
    float    v;
    uint32_t color; /* 0xRRGGBBAA */
} PgVert3D;

/* Color packing helpers */
#define PG_RGBA(r, g, b, a) \
    ((((uint32_t)(r) & 0xFFu) << 24) | (((uint32_t)(g) & 0xFFu) << 16) | \
     (((uint32_t)(b) & 0xFFu) << 8)  |  ((uint32_t)(a) & 0xFFu))
#define PG_RGB(r, g, b) PG_RGBA((r), (g), (b), 255u)

/* Little-endian [R, G, B, A] pixel word for PG_PIXFMT_RGBA8 uint32_t buffers */
#define PG_PACK_RGBA(r, g, b, a) \
    ((((uint32_t)(a) & 0xFFu) << 24) | (((uint32_t)(b) & 0xFFu) << 16) | \
     (((uint32_t)(g) & 0xFFu) << 8)  |  ((uint32_t)(r) & 0xFFu))

/* --- Lifecycle & Timing --- */
extern int32_t  pg_init(int32_t width, int32_t height, const char *title);
extern int32_t  pg_init_ex(int32_t width, int32_t height, const char *title, uint32_t flags);
extern int32_t  pg_frame(void);
extern void     pg_present(void);
extern int32_t  pg_width(void);
extern int32_t  pg_height(void);
extern double   pg_time(void);
extern float    pg_dt(void);
extern uint32_t pg_caps(void);

/* --- Input & Events --- */
extern int32_t pg_key_down(int32_t key);
extern int32_t pg_key_pressed(int32_t key);
extern int32_t pg_key_released(int32_t key);
extern void    pg_mouse(float *x, float *y, uint32_t *buttons);
extern void    pg_mouse_delta(float *dx, float *dy, float *wheel);
extern int32_t pg_poll_event(PgEvent *out);

/* --- Interactive Controls --- */
extern float   pg_slider_f(const char *id, const char *label, float min_v, float max_v, float def_v, float step);
extern int32_t pg_slider_i(const char *id, const char *label, int32_t min_v, int32_t max_v, int32_t def_v);
extern int32_t pg_checkbox(const char *id, const char *label, int32_t def_v);
extern int32_t pg_button(const char *id, const char *label);
extern int32_t pg_select(const char *id, const char *label, const char *options_csv, int32_t def_idx);

/* Pixel buffers and textures */
extern void    pg_blit(const void *rgba_pixels, int32_t w, int32_t h);
extern void    pg_blit_ex(const void *pixels, int32_t w, int32_t h, int32_t stride_bytes,
                          int32_t fmt, float dx, float dy, float dw, float dh, int32_t filter);
extern int32_t pg_tex_create(int32_t w, int32_t h, int32_t fmt, int32_t filter, const void *pixels);
extern void    pg_tex_update(int32_t tex, int32_t x, int32_t y, int32_t w, int32_t h,
                             int32_t fmt, const void *pixels);
extern void    pg_tex_destroy(int32_t tex);

/* 2D drawing */
extern void pg_clear(uint32_t rgba);
extern void pg_save(void);
extern void pg_restore(void);
extern void pg_translate(float x, float y);
extern void pg_rotate(float radians);
extern void pg_scale(float sx, float sy);
extern void pg_clip(float x, float y, float w, float h);
extern void pg_unclip(void);
extern void pg_blend(int32_t mode);
extern void pg_rect(float x, float y, float w, float h, uint32_t rgba);
extern void pg_rect_stroke(float x, float y, float w, float h, float line_w, uint32_t rgba);
extern void pg_circle(float cx, float cy, float r, uint32_t rgba);
extern void pg_circle_stroke(float cx, float cy, float r, float line_w, uint32_t rgba);
extern void pg_line(float x0, float y0, float x1, float y1, float line_w, uint32_t rgba);
extern void pg_tri(float x0, float y0, float x1, float y1, float x2, float y2, uint32_t rgba);
extern void pg_poly(const float *xy, int32_t count, uint32_t rgba, float stroke_w);
extern void pg_quads_2d(const PgVert2D *verts, int32_t vert_count, int32_t tex);
extern void pg_sprite(int32_t tex, float sx, float sy, float sw, float sh,
                      float dx, float dy, float dw, float dh, uint32_t tint_rgba);
extern void pg_text(float x, float y, float size, uint32_t rgba, const char *utf8);

/* 3D: the built-in lit, unlit and wireframe pipeline */
extern void    pg_3d_begin(const float *view_mat4, const float *proj_mat4);
extern void    pg_3d_end(void);
extern void    pg_3d_clear_depth(void);
extern void    pg_3d_state(uint32_t flags);
extern void    pg_3d_ambient(float r, float g, float b);
extern void    pg_3d_light(int32_t slot, int32_t type, float x, float y, float z,
                           float r, float g, float b, float intensity);
extern void    pg_3d_material(uint32_t base_rgba, float specular, float shininess, int32_t tex);
extern int32_t pg_mesh_create(const PgVert3D *verts, int32_t vert_count,
                              const uint32_t *indices, int32_t index_count, int32_t usage);
extern void    pg_mesh_update(int32_t mesh, const PgVert3D *verts, int32_t vert_count,
                              const uint32_t *indices, int32_t index_count);
extern void    pg_mesh_destroy(int32_t mesh);
extern void    pg_draw_mesh(int32_t mesh, const float *model_mat4, int32_t prim);
extern void    pg_draw_verts_3d(const PgVert3D *verts, int32_t vert_count,
                                const float *model_mat4, int32_t prim);

/* GLSL ES 3.00 shaders and offscreen render targets */
extern int32_t pg_shader_create(const char *vert_glsl, const char *frag_glsl);
extern void    pg_shader_use(int32_t shader);
extern void    pg_shader_destroy(int32_t shader);
extern void    pg_draw_fullscreen(void);
extern void    pg_uniform_f(int32_t shader, const char *name, const float *vals, int32_t count);
extern void    pg_uniform_i(int32_t shader, const char *name, int32_t val);
extern void    pg_uniform_tex(int32_t shader, const char *name, int32_t slot, int32_t tex);
extern int32_t pg_target_create(int32_t w, int32_t h, int32_t has_depth);
extern void    pg_target_bind(int32_t target);
extern int32_t pg_target_tex(int32_t target);
extern void    pg_target_destroy(int32_t target);

/* --- Header-Only Inline Helpers --- */
#ifndef PG_NO_HELPERS

static inline uint32_t pg_rgba(int32_t r, int32_t g, int32_t b, int32_t a) {
    uint32_t rr = (uint32_t)(r < 0 ? 0 : (r > 255 ? 255 : r));
    uint32_t gg = (uint32_t)(g < 0 ? 0 : (g > 255 ? 255 : g));
    uint32_t bb = (uint32_t)(b < 0 ? 0 : (b > 255 ? 255 : b));
    uint32_t aa = (uint32_t)(a < 0 ? 0 : (a > 255 ? 255 : a));
    return PG_RGBA(rr, gg, bb, aa);
}

static inline uint32_t pg_pack_rgba(uint32_t rrggbbaa) {
    uint32_t r = (rrggbbaa >> 24) & 0xFFu;
    uint32_t g = (rrggbbaa >> 16) & 0xFFu;
    uint32_t b = (rrggbbaa >> 8) & 0xFFu;
    uint32_t a = rrggbbaa & 0xFFu;
    return PG_PACK_RGBA(r, g, b, a);
}

static inline uint32_t pg_hsv(float h, float s, float v, float a) {
    if (!(h == h)) h = 0.0f;
    h = h - floorf(h);
    if (!(h >= 0.0f && h < 1.0f)) h = 0.0f;
    if (!(s > 0.0f)) s = 0.0f; else if (s > 1.0f) s = 1.0f;
    if (!(v > 0.0f)) v = 0.0f; else if (v > 1.0f) v = 1.0f;
    if (!(a > 0.0f)) a = 0.0f; else if (a > 1.0f) a = 1.0f;
    float h6 = h * 6.0f;
    int i = ((int)h6) % 6;
    if (i < 0) i += 6;
    float f = h6 - (float)i;
    float p = v * (1.0f - s);
    float q = v * (1.0f - s * f);
    float t = v * (1.0f - s * (1.0f - f));
    float r = 0.0f, g = 0.0f, b = 0.0f;
    switch (i % 6) {
        case 0: r = v; g = t; b = p; break;
        case 1: r = q; g = v; b = p; break;
        case 2: r = p; g = v; b = t; break;
        case 3: r = p; g = q; b = v; break;
        case 4: r = t; g = p; b = v; break;
        default: r = v; g = p; b = q; break;
    }
    return pg_rgba((int32_t)(r * 255.0f + 0.5f), (int32_t)(g * 255.0f + 0.5f),
                   (int32_t)(b * 255.0f + 0.5f), (int32_t)(a * 255.0f + 0.5f));
}

static inline uint32_t pg__lerp_stops(float t, const uint8_t stops[][3], int32_t n) {
    if (!(t > 0.0f)) return PG_RGB(stops[0][0], stops[0][1], stops[0][2]);
    if (t >= 1.0f) return PG_RGB(stops[n - 1][0], stops[n - 1][1], stops[n - 1][2]);
    float pos = t * (float)(n - 1);
    int32_t i = (int32_t)pos;
    if (i >= n - 1) i = n - 2;
    float f = pos - (float)i;
    int32_t r = (int32_t)((float)stops[i][0] + ((float)stops[i + 1][0] - (float)stops[i][0]) * f + 0.5f);
    int32_t g = (int32_t)((float)stops[i][1] + ((float)stops[i + 1][1] - (float)stops[i][1]) * f + 0.5f);
    int32_t b = (int32_t)((float)stops[i][2] + ((float)stops[i + 1][2] - (float)stops[i][2]) * f + 0.5f);
    return pg_rgba(r, g, b, 255);
}

static inline uint32_t pg_colormap(float t, int32_t cmap) {
    static const uint8_t viridis[5][3] = {
        {68, 1, 84}, {59, 82, 139}, {33, 145, 140}, {94, 201, 98}, {253, 231, 37}
    };
    static const uint8_t plasma[5][3] = {
        {13, 8, 135}, {126, 3, 168}, {204, 71, 120}, {248, 149, 64}, {240, 249, 33}
    };
    static const uint8_t inferno[5][3] = {
        {0, 0, 4}, {87, 16, 110}, {188, 55, 84}, {249, 142, 9}, {252, 255, 164}
    };
    static const uint8_t turbo[5][3] = {
        {48, 18, 59}, {40, 188, 235}, {164, 252, 60}, {251, 126, 33}, {122, 4, 3}
    };
    static const uint8_t coolwarm[5][3] = {
        {59, 76, 192}, {141, 176, 254}, {221, 221, 221}, {244, 154, 123}, {180, 4, 38}
    };
    switch (cmap) {
        case PG_CMAP_PLASMA:   return pg__lerp_stops(t, plasma, 5);
        case PG_CMAP_INFERNO:  return pg__lerp_stops(t, inferno, 5);
        case PG_CMAP_TURBO:    return pg__lerp_stops(t, turbo, 5);
        case PG_CMAP_COOLWARM: return pg__lerp_stops(t, coolwarm, 5);
        case PG_CMAP_GRAY: {
            float c = !(t > 0.0f) ? 0.0f : (t > 1.0f ? 1.0f : t);
            int32_t v = (int32_t)(c * 255.0f + 0.5f);
            return pg_rgba(v, v, v, 255);
        }
        default: return pg__lerp_stops(t, viridis, 5);
    }
}

static inline uint32_t pg_colormap_pixel(float t, int32_t cmap) {
    return pg_pack_rgba(pg_colormap(t, cmap));
}

static inline void pg_uniform_f1(int32_t sh, const char *name, float x) {
    pg_uniform_f(sh, name, &x, 1);
}
static inline void pg_uniform_f2(int32_t sh, const char *name, float x, float y) {
    float v[2] = { x, y };
    pg_uniform_f(sh, name, v, 2);
}
static inline void pg_uniform_f3(int32_t sh, const char *name, float x, float y, float z) {
    float v[3] = { x, y, z };
    pg_uniform_f(sh, name, v, 3);
}
static inline void pg_uniform_f4(int32_t sh, const char *name, float x, float y, float z, float w) {
    float v[4] = { x, y, z, w };
    pg_uniform_f(sh, name, v, 4);
}
static inline void pg_uniform_m4(int32_t sh, const char *name, const float *m16) {
    pg_uniform_f(sh, name, m16, 16);
}

/* Column-major 4x4 matrix math */
static inline void pg_mat4_identity(float *m) {
    for (int i = 0; i < 16; i++) m[i] = 0.0f;
    m[0] = m[5] = m[10] = m[15] = 1.0f;
}

static inline void pg_mat4_mul(float *out, const float *a, const float *b) {
    float r[16];
    for (int col = 0; col < 4; col++) {
        for (int row = 0; row < 4; row++) {
            r[col * 4 + row] =
                a[0 * 4 + row] * b[col * 4 + 0] +
                a[1 * 4 + row] * b[col * 4 + 1] +
                a[2 * 4 + row] * b[col * 4 + 2] +
                a[3 * 4 + row] * b[col * 4 + 3];
        }
    }
    for (int i = 0; i < 16; i++) out[i] = r[i];
}

static inline void pg_mat4_translate(float *m, float tx, float ty, float tz) {
    pg_mat4_identity(m);
    m[12] = tx; m[13] = ty; m[14] = tz;
}

static inline void pg_mat4_scale(float *m, float sx, float sy, float sz) {
    pg_mat4_identity(m);
    m[0] = sx; m[5] = sy; m[10] = sz;
}

static inline void pg_mat4_rotate_x(float *m, float rad) {
    float c = cosf(rad), s = sinf(rad);
    pg_mat4_identity(m);
    m[5] = c; m[6] = s; m[9] = -s; m[10] = c;
}

static inline void pg_mat4_rotate_y(float *m, float rad) {
    float c = cosf(rad), s = sinf(rad);
    pg_mat4_identity(m);
    m[0] = c; m[2] = -s; m[8] = s; m[10] = c;
}

static inline void pg_mat4_rotate_z(float *m, float rad) {
    float c = cosf(rad), s = sinf(rad);
    pg_mat4_identity(m);
    m[0] = c; m[1] = s; m[4] = -s; m[5] = c;
}

static inline void pg_mat4_perspective(float *m, float fovy_rad, float aspect, float near_z, float far_z) {
    float t = tanf(fovy_rad * 0.5f);
    if (fabsf(t) < 1e-8f || fabsf(aspect) < 1e-8f || fabsf(near_z - far_z) < 1e-8f) {
        pg_mat4_identity(m);
        return;
    }
    for (int i = 0; i < 16; i++) m[i] = 0.0f;
    float f = 1.0f / t;
    float nf = 1.0f / (near_z - far_z);
    m[0] = f / aspect;
    m[5] = f;
    m[10] = (far_z + near_z) * nf;
    m[11] = -1.0f;
    m[14] = (2.0f * far_z * near_z) * nf;
}

static inline void pg_mat4_ortho(float *m, float l, float r, float b, float t, float n, float f) {
    if (fabsf(r - l) < 1e-8f || fabsf(t - b) < 1e-8f || fabsf(f - n) < 1e-8f) {
        pg_mat4_identity(m);
        return;
    }
    for (int i = 0; i < 16; i++) m[i] = 0.0f;
    m[0] = 2.0f / (r - l);
    m[5] = 2.0f / (t - b);
    m[10] = -2.0f / (f - n);
    m[12] = -(r + l) / (r - l);
    m[13] = -(t + b) / (t - b);
    m[14] = -(f + n) / (f - n);
    m[15] = 1.0f;
}

static inline void pg_mat4_look_at(float *m,
                                   float ex, float ey, float ez,
                                   float cx, float cy, float cz,
                                   float ux, float uy, float uz) {
    float fx = cx - ex, fy = cy - ey, fz = cz - ez;
    float fl = sqrtf(fx * fx + fy * fy + fz * fz);
    if (fl > 1e-8f) { fx /= fl; fy /= fl; fz /= fl; }
    float sx = fy * uz - fz * uy;
    float sy = fz * ux - fx * uz;
    float sz = fx * uy - fy * ux;
    float sl = sqrtf(sx * sx + sy * sy + sz * sz);
    if (sl > 1e-8f) { sx /= sl; sy /= sl; sz /= sl; }
    float vx = sy * fz - sz * fy;
    float vy = sz * fx - sx * fz;
    float vz = sx * fy - sy * fx;
    m[0] = sx;  m[4] = sy;  m[8]  = sz;  m[12] = -(sx * ex + sy * ey + sz * ez);
    m[1] = vx;  m[5] = vy;  m[9]  = vz;  m[13] = -(vx * ex + vy * ey + vz * ez);
    m[2] = -fx; m[6] = -fy; m[10] = -fz; m[14] =   fx * ex + fy * ey + fz * ez;
    m[3] = 0.0f; m[7] = 0.0f; m[11] = 0.0f; m[15] = 1.0f;
}

/* Scientific 2D plotting helpers */
static inline void pg__fmt_short(char *out, float v) {
    if (!(v >= -99999.0f && v <= 99999.0f)) {
        out[0] = '?'; out[1] = '\0';
        return;
    }
    int pos = 0;
    int neg = v < 0.0f;
    if (neg) v = -v;
    int32_t scaled = (int32_t)(v * 100.0f + 0.5f);
    if (neg && scaled > 0) out[pos++] = '-';
    int32_t whole = scaled / 100;
    int32_t frac = scaled % 100;
    char tmp[12];
    int tn = 0;
    do { tmp[tn++] = (char)('0' + (whole % 10)); whole /= 10; } while (whole > 0);
    while (tn > 0) out[pos++] = tmp[--tn];
    if (frac != 0) {
        out[pos++] = '.';
        out[pos++] = (char)('0' + (frac / 10));
        if (frac % 10 != 0) out[pos++] = (char)('0' + (frac % 10));
    }
    out[pos] = '\0';
}

static inline void pg_plot_axes(float x, float y, float w, float h,
                                float xmin, float xmax, float ymin, float ymax,
                                const char *title,
                                uint32_t grid_rgba, uint32_t axis_rgba, uint32_t text_rgba) {
    char buf[24];
    for (int i = 1; i < 4; i++) {
        float gx = x + w * ((float)i * 0.25f);
        float gy = y + h * ((float)i * 0.25f);
        pg_line(gx, y, gx, y + h, 1.0f, grid_rgba);
        pg_line(x, gy, x + w, gy, 1.0f, grid_rgba);
    }
    pg_rect_stroke(x, y, w, h, 1.5f, axis_rgba);
    if (title && title[0]) pg_text(x + 4.0f, y - 16.0f, 12.0f, text_rgba, title);
    pg__fmt_short(buf, ymin); pg_text(x + 4.0f, y + h - 14.0f, 10.0f, text_rgba, buf);
    pg__fmt_short(buf, ymax); pg_text(x + 4.0f, y + 4.0f, 10.0f, text_rgba, buf);
    pg__fmt_short(buf, xmin); pg_text(x, y + h + 4.0f, 10.0f, text_rgba, buf);
    pg__fmt_short(buf, xmax); pg_text(x + w - 32.0f, y + h + 4.0f, 10.0f, text_rgba, buf);
}

static inline void pg_plot_series(float x, float y, float w, float h,
                                  const float *xs, const float *ys, int32_t n,
                                  float xmin, float xmax, float ymin, float ymax,
                                  float line_w, uint32_t rgba) {
    if (!ys || n < 2) return;
    float dx = xmax - xmin;
    float dy = ymax - ymin;
    if (fabsf(dx) < 1e-12f || fabsf(dy) < 1e-12f) return;
    pg_clip(x, y, w, h);
    float px = 0.0f, py = 0.0f;
    for (int32_t i = 0; i < n; i++) {
        float xv = xs ? xs[i] : (xmin + dx * ((float)i / (float)(n - 1)));
        float sx = x + ((xv - xmin) / dx) * w;
        float sy = y + h - ((ys[i] - ymin) / dy) * h;
        if (i > 0) pg_line(px, py, sx, sy, line_w, rgba);
        px = sx; py = sy;
    }
    pg_unclip();
}

static inline void pg_plot_scatter(float x, float y, float w, float h,
                                   const float *xs, const float *ys, int32_t n,
                                   float xmin, float xmax, float ymin, float ymax,
                                   float radius, uint32_t rgba) {
    if (!xs || !ys || n <= 0) return;
    float dx = xmax - xmin;
    float dy = ymax - ymin;
    if (fabsf(dx) < 1e-12f || fabsf(dy) < 1e-12f) return;
    pg_clip(x, y, w, h);
    for (int32_t i = 0; i < n; i++) {
        float sx = x + ((xs[i] - xmin) / dx) * w;
        float sy = y + h - ((ys[i] - ymin) / dy) * h;
        pg_circle(sx, sy, radius, rgba);
    }
    pg_unclip();
}

static inline void pg_plot_quiver(float x, float y, float w, float h,
                                  int32_t cols, int32_t rows,
                                  const float *vx, const float *vy,
                                  float scale, uint32_t rgba) {
    if (!vx || !vy || cols <= 0 || rows <= 0) return;
    float cw = w / (float)cols;
    float ch = h / (float)rows;
    pg_clip(x, y, w, h);
    for (int32_t r = 0; r < rows; r++) {
        for (int32_t c = 0; c < cols; c++) {
            int32_t idx = r * cols + c;
            float ox = x + ((float)c + 0.5f) * cw;
            float oy = y + ((float)r + 0.5f) * ch;
            float dx = vx[idx] * scale;
            float dy = -vy[idx] * scale;
            float ex = ox + dx, ey = oy + dy;
            pg_line(ox, oy, ex, ey, 1.25f, rgba);
            float len = sqrtf(dx * dx + dy * dy);
            if (len > 3.0f) {
                float hx = (dx / len) * 4.5f;
                float hy = (dy / len) * 4.5f;
                pg_line(ex, ey, ex - hx - hy * 0.5f, ey - hy + hx * 0.5f, 1.25f, rgba);
                pg_line(ex, ey, ex - hx + hy * 0.5f, ey - hy - hx * 0.5f, 1.25f, rgba);
            }
        }
    }
    pg_unclip();
}

static inline void pg_plot_colorbar(float x, float y, float w, float h,
                                    int32_t cmap, float vmin, float vmax, uint32_t text_rgba) {
    const int32_t bands = 32;
    float bh = h / (float)bands;
    for (int32_t i = 0; i < bands; i++) {
        float t = 1.0f - ((float)i + 0.5f) / (float)bands;
        pg_rect(x, y + (float)i * bh, w, bh + 0.5f, pg_colormap(t, cmap));
    }
    pg_rect_stroke(x, y, w, h, 1.0f, text_rgba);
    char buf[24];
    pg__fmt_short(buf, vmax); pg_text(x + w + 5.0f, y, 10.0f, text_rgba, buf);
    pg__fmt_short(buf, (vmin + vmax) * 0.5f); pg_text(x + w + 5.0f, y + h * 0.5f - 5.0f, 10.0f, text_rgba, buf);
    pg__fmt_short(buf, vmin); pg_text(x + w + 5.0f, y + h - 10.0f, 10.0f, text_rgba, buf);
}

#endif /* PG_NO_HELPERS */

#ifdef __cplusplus
}
#endif

#endif /* BADC_PLAYGROUND_H */
