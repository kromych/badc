/* <playground.h> over SDL2 and OpenGL 3.3 core: GLSL ES 3.00 shaders are
   translated to GLSL 3.30, text is drawn with a 5x7 bitmap font, the controls
   in a strip along the canvas's bottom edge, and PG_HEADLESS=1 runs without
   a window. */

#define _POSIX_C_SOURCE 200809L
#define PG_NO_HELPERS
#include "playground.h"

#include <ctype.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef PG_HEADLESS_ONLY
#include <SDL.h>
#ifdef __APPLE__
#define GL_SILENCE_DEPRECATION
#include <OpenGL/gl3.h>
#else
#define GL_GLEXT_PROTOTYPES
#include <SDL_opengl.h>
#include <SDL_opengl_glext.h>
#endif
#endif

enum {
    PG_MAX_CANVAS_DIM = 2048,
    PG_MAX_TEXTURES = 128,
    PG_MAX_MESHES = 256,
    PG_MAX_MESH_VERTS = 1000000,
    PG_MAX_MESH_INDICES = 6000000,
    PG_MAX_POLY_VERTS = 65536,
    PG_MAX_SHADERS = 64,
    PG_MAX_TARGETS = 16,
    PG_MAX_CONTROLS = 64,
    PG_MAX_EVENTS = 256,
    PG_MAX_KEYS = 512,
    PG_MAX_STACK = 64,
    PG_MAX_UNIFORMS = 32,
    PG_BATCH_VERTS = 16384
};

enum {
    PG_CTRL_SLIDER_F = 0,
    PG_CTRL_SLIDER_I = 1,
    PG_CTRL_CHECKBOX = 2,
    PG_CTRL_BUTTON = 3,
    PG_CTRL_SELECT = 4
};

typedef struct PgControl {
    int used;
    int kind;
    char id[64];
    char label[128];
    char opts[256];
    double min_v, max_v, val, step;
    int clicked;
    int opt_count;
} PgControl;

typedef struct PgTexSlot {
    int used;
    int id;
    int w, h;
    int owned_by_target;
#ifndef PG_HEADLESS_ONLY
    GLuint gl_tex;
#endif
} PgTexSlot;

typedef struct PgMeshSlot {
    int used;
    int id;
    int vcount, icount;
#ifndef PG_HEADLESS_ONLY
    GLuint vao, vbo, ibo;
#endif
} PgMeshSlot;

typedef struct PgUniform {
    int used;
    int kind; /* 1=f, 2=i, 3=tex */
    char name[128];
    float fvals[16];
    int count;
    int ival;
    int slot;
    int tex_id;
} PgUniform;

typedef struct PgShaderSlot {
    int used;
    int id;
    PgUniform uniforms[PG_MAX_UNIFORMS];
#ifndef PG_HEADLESS_ONLY
    GLuint prog;
#endif
} PgShaderSlot;

typedef struct PgTargetSlot {
    int used;
    int id;
    int tex_id;
    int w, h;
#ifndef PG_HEADLESS_ONLY
    GLuint fbo, rbo;
#endif
} PgTargetSlot;

typedef struct PgState2D {
    float m[6];
    int has_clip;
    float clip[4];
    int blend;
} PgState2D;

typedef struct PgLight {
    int type;
    float pos[3];
    float color[3];
    float intensity;
} PgLight;

typedef struct PgCtx {
    int initialized;
    int headless;
    int width, height;
    uint32_t init_flags;
    uint32_t caps;
    double time_s;
    float dt_s;
    int frame_count;
    int max_frames;

    uint8_t key_down[PG_MAX_KEYS];
    uint8_t key_prev[PG_MAX_KEYS];
    float mouse_x, mouse_y, mouse_dx, mouse_dy, mouse_wheel;
    uint32_t mouse_buttons, prev_mouse_buttons;
    PgEvent events[PG_MAX_EVENTS];
    int ev_head, ev_tail, ev_count;

    PgControl controls[PG_MAX_CONTROLS];
    int drag_ctrl;

    int next_id;
    PgTexSlot textures[PG_MAX_TEXTURES];
    PgMeshSlot meshes[PG_MAX_MESHES];
    PgShaderSlot shaders[PG_MAX_SHADERS];
    PgTargetSlot targets[PG_MAX_TARGETS];

    PgState2D cur2d;
    PgState2D stack2d[PG_MAX_STACK];
    int stack2d_top;

    int in_3d;
    float view[16], proj[16];
    uint32_t state_3d;
    float ambient[3];
    PgLight lights[4];
    float mat_color[4], mat_spec, mat_shininess;
    int mat_tex;
    int active_shader;
    int active_target;
    int vp_w, vp_h;

#ifndef PG_HEADLESS_ONLY
    SDL_Window *window;
    SDL_GLContext gl_ctx;
    uint64_t perf_freq;
    uint64_t start_ticks;
    uint64_t last_ticks;

    GLuint prog_2d, vao_2d, vbo_2d;
    GLint loc_2d_vp, loc_2d_tex;
    float batch[PG_BATCH_VERTS * 10];
    int batch_n;
    GLuint batch_tex;

    GLuint prog_3d, vao_imm3d, vbo_imm3d, vao_fs;
    GLuint white_tex, blit_tex, font_tex;
    int blit_w, blit_h;
#endif
} PgCtx;

static PgCtx g_pg;

static double finite_or(double v, double fb) {
    return isfinite(v) ? v : fb;
}

static void unpack_rgba_f(uint32_t c, float out[4]) {
    out[0] = (float)((c >> 24) & 0xFFu) / 255.0f;
    out[1] = (float)((c >> 16) & 0xFFu) / 255.0f;
    out[2] = (float)((c >> 8) & 0xFFu) / 255.0f;
    out[3] = (float)(c & 0xFFu) / 255.0f;
}

static void identity_mat4(float out[16]) {
    memset(out, 0, sizeof(float) * 16);
    out[0] = out[5] = out[10] = out[15] = 1.0f;
}

static void copy_mat4_or_id(float out[16], const float *in) {
    if (in) memcpy(out, in, sizeof(float) * 16);
    else identity_mat4(out);
}

#ifndef PG_HEADLESS_ONLY
static void push_event(PgEvent ev) {
    if (g_pg.ev_count >= PG_MAX_EVENTS) {
        g_pg.ev_head = (g_pg.ev_head + 1) % PG_MAX_EVENTS;
        g_pg.ev_count--;
    }
    g_pg.events[g_pg.ev_tail] = ev;
    g_pg.ev_tail = (g_pg.ev_tail + 1) % PG_MAX_EVENTS;
    g_pg.ev_count++;
}
#endif

static uint8_t *convert_pixels_rgba8(const void *src_ptr, int w, int h, int stride_bytes, int fmt) {
    if (!src_ptr || w <= 0 || h <= 0 || w > PG_MAX_CANVAS_DIM || h > PG_MAX_CANVAS_DIM) return NULL;
    size_t bpp = (fmt == PG_PIXFMT_RGBA8 || fmt == PG_PIXFMT_XRGB8) ? 4
               : (fmt == PG_PIXFMT_RGB8) ? 3
               : (fmt == PG_PIXFMT_R8) ? 1 : 0;
    if (bpp == 0) return NULL;
    size_t row_bytes = (size_t)w * bpp;
    size_t stride = stride_bytes <= 0 ? row_bytes : (size_t)stride_bytes;
    if (stride < row_bytes) return NULL;
    uint8_t *out = (uint8_t *)malloc((size_t)w * (size_t)h * 4u);
    if (!out) return NULL;
    const uint8_t *src = (const uint8_t *)src_ptr;
    for (int y = 0; y < h; y++) {
        const uint8_t *rsrc = src + (size_t)y * stride;
        uint8_t *rdst = out + (size_t)y * (size_t)w * 4u;
        if (fmt == PG_PIXFMT_RGBA8) {
            memcpy(rdst, rsrc, (size_t)w * 4u);
        } else if (fmt == PG_PIXFMT_XRGB8) {
            for (int x = 0; x < w; x++) {
                uint32_t v;
                memcpy(&v, rsrc + (size_t)x * 4u, 4);
                rdst[x * 4 + 0] = (uint8_t)((v >> 16) & 0xFFu);
                rdst[x * 4 + 1] = (uint8_t)((v >> 8) & 0xFFu);
                rdst[x * 4 + 2] = (uint8_t)(v & 0xFFu);
                rdst[x * 4 + 3] = 255;
            }
        } else if (fmt == PG_PIXFMT_RGB8) {
            for (int x = 0; x < w; x++) {
                rdst[x * 4 + 0] = rsrc[x * 3 + 0];
                rdst[x * 4 + 1] = rsrc[x * 3 + 1];
                rdst[x * 4 + 2] = rsrc[x * 3 + 2];
                rdst[x * 4 + 3] = 255;
            }
        } else {
            for (int x = 0; x < w; x++) {
                uint8_t l = rsrc[x];
                rdst[x * 4 + 0] = l;
                rdst[x * 4 + 1] = l;
                rdst[x * 4 + 2] = l;
                rdst[x * 4 + 3] = 255;
            }
        }
    }
    return out;
}

static PgTexSlot *find_tex(int id) {
    for (int i = 0; i < PG_MAX_TEXTURES; i++) {
        if (g_pg.textures[i].used && g_pg.textures[i].id == id) return &g_pg.textures[i];
    }
    return NULL;
}

static PgMeshSlot *find_mesh(int id) {
    for (int i = 0; i < PG_MAX_MESHES; i++) {
        if (g_pg.meshes[i].used && g_pg.meshes[i].id == id) return &g_pg.meshes[i];
    }
    return NULL;
}

static PgShaderSlot *find_shader(int id) {
    for (int i = 0; i < PG_MAX_SHADERS; i++) {
        if (g_pg.shaders[i].used && g_pg.shaders[i].id == id) return &g_pg.shaders[i];
    }
    return NULL;
}

static PgTargetSlot *find_target(int id) {
    for (int i = 0; i < PG_MAX_TARGETS; i++) {
        if (g_pg.targets[i].used && g_pg.targets[i].id == id) return &g_pg.targets[i];
    }
    return NULL;
}

static int count_csv_opts(const char *s) {
    if (!s || !s[0]) return 1;
    int n = 1;
    for (const char *p = s; *p; p++) {
        if (*p == ',') n++;
    }
    return n;
}

static int alloc_id(void) {
    if (g_pg.next_id >= INT32_MAX) return 0;
    return g_pg.next_id++;
}

static void ensure_init_default(int w, int h);

static PgControl *get_or_reg_control(const char *id, const char *label, const char *opts,
                                     int kind, double min_v, double max_v, double def_v, double step) {
    if (!id || !id[0]) return NULL;
    ensure_init_default(640, 480);
    PgControl *slot = NULL;
    for (int i = 0; i < PG_MAX_CONTROLS; i++) {
        if (g_pg.controls[i].used && strcmp(g_pg.controls[i].id, id) == 0) {
            if (g_pg.controls[i].kind == kind) return &g_pg.controls[i];
            slot = &g_pg.controls[i];
            break;
        }
        if (!slot && !g_pg.controls[i].used) slot = &g_pg.controls[i];
    }
    if (!slot) return NULL;
    memset(slot, 0, sizeof(*slot));
    slot->used = 1;
    slot->kind = kind;
    snprintf(slot->id, sizeof(slot->id), "%s", id);
    snprintf(slot->label, sizeof(slot->label), "%s", (label && label[0]) ? label : id);
    snprintf(slot->opts, sizeof(slot->opts), "%s", opts ? opts : "");
    slot->min_v = min_v;
    slot->max_v = max_v;
    slot->val = def_v;
    slot->step = step;
    slot->opt_count = count_csv_opts(slot->opts);
    return slot;
}

#ifndef PG_HEADLESS_ONLY

static int gl_ready(void) {
    return g_pg.initialized && !g_pg.headless;
}

/* Minimal 5x7 ASCII glyph bitmap (32..126), packed 5 bytes per char (columns). */
static const uint8_t FONT5X7[95][5] = {
    {0x00,0x00,0x00,0x00,0x00},{0x00,0x00,0x5F,0x00,0x00},{0x00,0x07,0x00,0x07,0x00},{0x14,0x7F,0x14,0x7F,0x14},
    {0x24,0x2A,0x7F,0x2A,0x12},{0x23,0x13,0x08,0x64,0x62},{0x36,0x49,0x55,0x22,0x50},{0x00,0x05,0x03,0x00,0x00},
    {0x00,0x1C,0x22,0x41,0x00},{0x00,0x41,0x22,0x1C,0x00},{0x14,0x08,0x3E,0x08,0x14},{0x08,0x08,0x3E,0x08,0x08},
    {0x00,0x50,0x30,0x00,0x00},{0x08,0x08,0x08,0x08,0x08},{0x00,0x60,0x60,0x00,0x00},{0x20,0x10,0x08,0x04,0x02},
    {0x3E,0x51,0x49,0x45,0x3E},{0x00,0x42,0x7F,0x40,0x00},{0x42,0x61,0x51,0x49,0x46},{0x21,0x41,0x45,0x4B,0x31},
    {0x18,0x14,0x12,0x7F,0x10},{0x27,0x45,0x45,0x45,0x39},{0x3C,0x4A,0x49,0x49,0x30},{0x01,0x71,0x09,0x05,0x03},
    {0x36,0x49,0x49,0x49,0x36},{0x06,0x49,0x49,0x29,0x1E},{0x00,0x36,0x36,0x00,0x00},{0x00,0x56,0x36,0x00,0x00},
    {0x08,0x14,0x22,0x41,0x00},{0x14,0x14,0x14,0x14,0x14},{0x00,0x41,0x22,0x14,0x08},{0x02,0x01,0x51,0x09,0x06},
    {0x32,0x49,0x79,0x41,0x3E},{0x7E,0x11,0x11,0x11,0x7E},{0x7F,0x49,0x49,0x49,0x36},{0x3E,0x41,0x41,0x41,0x22},
    {0x7F,0x41,0x41,0x22,0x1C},{0x7F,0x49,0x49,0x49,0x41},{0x7F,0x09,0x09,0x09,0x01},{0x3E,0x41,0x49,0x49,0x7A},
    {0x7F,0x08,0x08,0x08,0x7F},{0x00,0x41,0x7F,0x41,0x00},{0x20,0x40,0x41,0x3F,0x01},{0x7F,0x08,0x14,0x22,0x41},
    {0x7F,0x40,0x40,0x40,0x40},{0x7F,0x02,0x0C,0x02,0x7F},{0x7F,0x04,0x08,0x10,0x7F},{0x3E,0x41,0x41,0x41,0x3E},
    {0x7F,0x09,0x09,0x09,0x06},{0x3E,0x41,0x51,0x21,0x5E},{0x7F,0x09,0x19,0x29,0x46},{0x46,0x49,0x49,0x49,0x31},
    {0x01,0x01,0x7F,0x01,0x01},{0x3F,0x40,0x40,0x40,0x3F},{0x1F,0x20,0x40,0x20,0x1F},{0x3F,0x40,0x38,0x40,0x3F},
    {0x63,0x14,0x08,0x14,0x63},{0x07,0x08,0x70,0x08,0x07},{0x61,0x51,0x49,0x45,0x43},{0x00,0x7F,0x41,0x41,0x00},
    {0x02,0x04,0x08,0x10,0x20},{0x00,0x41,0x41,0x7F,0x00},{0x04,0x02,0x01,0x02,0x04},{0x40,0x40,0x40,0x40,0x40},
    {0x00,0x01,0x02,0x04,0x00},{0x20,0x54,0x54,0x54,0x78},{0x7F,0x48,0x44,0x44,0x38},{0x38,0x44,0x44,0x44,0x20},
    {0x38,0x44,0x44,0x48,0x7F},{0x38,0x54,0x54,0x54,0x18},{0x08,0x7E,0x09,0x01,0x02},{0x0C,0x52,0x52,0x52,0x3E},
    {0x7F,0x08,0x04,0x04,0x78},{0x00,0x44,0x7D,0x40,0x00},{0x20,0x40,0x44,0x3D,0x00},{0x7F,0x10,0x28,0x44,0x00},
    {0x00,0x41,0x7F,0x40,0x00},{0x7C,0x04,0x18,0x04,0x78},{0x7C,0x08,0x04,0x04,0x78},{0x38,0x44,0x44,0x44,0x38},
    {0x7C,0x14,0x14,0x14,0x08},{0x08,0x14,0x14,0x18,0x7C},{0x7C,0x08,0x04,0x04,0x08},{0x48,0x54,0x54,0x54,0x20},
    {0x04,0x3F,0x44,0x40,0x20},{0x3C,0x40,0x40,0x20,0x7C},{0x1C,0x20,0x40,0x20,0x1C},{0x3C,0x40,0x30,0x40,0x3C},
    {0x44,0x28,0x10,0x28,0x44},{0x0C,0x50,0x50,0x50,0x3C},{0x44,0x64,0x54,0x4C,0x44},{0x00,0x08,0x36,0x41,0x00},
    {0x00,0x00,0x7F,0x00,0x00},{0x00,0x41,0x36,0x08,0x00},{0x10,0x08,0x08,0x10,0x08}
};

static const char *GL_VERT_2D =
    "#version 330 core\n"
    "layout(location=0) in vec2 a_pos;\n"
    "layout(location=1) in vec2 a_uv;\n"
    "layout(location=2) in vec4 a_color;\n"
    "layout(location=3) in vec2 a_mode;\n"
    "uniform vec2 u_viewport;\n"
    "out vec2 v_uv; out vec4 v_color; out vec2 v_mode;\n"
    "void main(){\n"
    "  vec2 ndc = vec2((a_pos.x / u_viewport.x) * 2.0 - 1.0, 1.0 - (a_pos.y / u_viewport.y) * 2.0);\n"
    "  gl_Position = vec4(ndc, 0.0, 1.0);\n"
    "  v_uv = a_uv; v_color = a_color; v_mode = a_mode;\n"
    "}\n";

static const char *GL_FRAG_2D =
    "#version 330 core\n"
    "in vec2 v_uv; in vec4 v_color; in vec2 v_mode;\n"
    "uniform sampler2D u_tex;\n"
    "out vec4 outColor;\n"
    "void main(){\n"
    "  float m = v_mode.x;\n"
    "  if (m < 0.5) { outColor = v_color * texture(u_tex, v_uv); }\n"
    "  else if (m < 1.5) {\n"
    "    float d = length(v_uv); float aa = max(fwidth(d), 0.01);\n"
    "    float a = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, d);\n"
    "    if (a <= 0.001) discard; outColor = vec4(v_color.rgb, v_color.a * a);\n"
    "  } else {\n"
    "    float d = length(v_uv); float aa = max(fwidth(d), 0.01);\n"
    "    float inner = v_mode.y;\n"
    "    float a = (1.0 - smoothstep(1.0 - aa, 1.0 + aa, d)) * smoothstep(inner - aa, inner + aa, d);\n"
    "    if (a <= 0.001) discard; outColor = vec4(v_color.rgb, v_color.a * a);\n"
    "  }\n"
    "}\n";

static const char *GL_VERT_3D =
    "#version 330 core\n"
    "layout(location=0) in vec3 a_pos;\n"
    "layout(location=1) in vec3 a_normal;\n"
    "layout(location=2) in vec2 a_uv;\n"
    "layout(location=3) in vec4 a_color;\n"
    "uniform mat4 u_model, u_view, u_proj, u_mvp;\n"
    "uniform mat3 u_normal_mat;\n"
    "out vec3 v_world_pos, v_normal; out vec2 v_uv; out vec4 v_color;\n"
    "void main(){\n"
    "  v_world_pos = (u_model * vec4(a_pos, 1.0)).xyz;\n"
    "  vec3 n = u_normal_mat * a_normal;\n"
    "  float nl = length(n); v_normal = (nl > 1e-6) ? (n / nl) : vec3(0,1,0);\n"
    "  v_uv = a_uv; v_color = a_color;\n"
    "  gl_Position = u_mvp * vec4(a_pos, 1.0);\n"
    "  gl_PointSize = 4.0;\n"
    "}\n";

static const char *GL_FRAG_3D =
    "#version 330 core\n"
    "in vec3 v_world_pos, v_normal; in vec2 v_uv; in vec4 v_color;\n"
    "uniform vec3 u_cam_pos, u_ambient;\n"
    "uniform vec4 u_mat_color;\n"
    "uniform float u_mat_spec, u_mat_shininess;\n"
    "uniform int u_has_tex, u_lit;\n"
    "uniform sampler2D u_tex;\n"
    "uniform int u_light_type[4];\n"
    "uniform vec3 u_light_pos[4], u_light_color[4];\n"
    "uniform float u_light_intensity[4];\n"
    "out vec4 outColor;\n"
    "void main(){\n"
    "  vec4 base = v_color * u_mat_color;\n"
    "  if (u_has_tex != 0) base *= texture(u_tex, v_uv);\n"
    "  if (u_lit == 0) { outColor = base; return; }\n"
    "  float nl = length(v_normal); vec3 N = (nl > 1e-6) ? (v_normal / nl) : vec3(0,1,0);\n"
    "  if (!gl_FrontFacing) N = -N;\n"
    "  vec3 vd = u_cam_pos - v_world_pos; float vl = length(vd);\n"
    "  vec3 V = (vl > 1e-6) ? (vd / vl) : vec3(0,0,1);\n"
    "  vec3 col = base.rgb * u_ambient;\n"
    "  for (int i = 0; i < 4; i++) {\n"
    "    int lt = u_light_type[i]; if (lt == 0) continue;\n"
    "    vec3 L; float atten = 1.0;\n"
    "    if (lt == 1) { float dl = length(u_light_pos[i]); L = (dl > 1e-6) ? (-u_light_pos[i] / dl) : vec3(0,1,0); }\n"
    "    else { vec3 d = u_light_pos[i] - v_world_pos; float d2 = max(dot(d,d), 0.0001); L = d * inversesqrt(d2); atten = 1.0 / (1.0 + 0.09*sqrt(d2) + 0.032*d2); }\n"
    "    float ndl = max(dot(N, L), 0.0);\n"
    "    vec3 lc = u_light_color[i] * (u_light_intensity[i] * atten);\n"
    "    col += base.rgb * lc * ndl;\n"
    "    if (ndl > 0.0 && u_mat_spec > 0.0) { vec3 hv = L + V; float hl = length(hv); if (hl > 1e-6) col += lc * (u_mat_spec * pow(max(dot(N, hv/hl), 0.0), max(u_mat_shininess, 1.0))); }\n"
    "  }\n"
    "  outColor = vec4(col, base.a);\n"
    "}\n";

static const char *GL_FULLSCREEN_VERT =
    "#version 330 core\n"
    "out vec2 v_uv;\n"
    "void main(){\n"
    "  vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);\n"
    "  v_uv = pos * 0.5 + 0.5;\n"
    "  gl_Position = vec4(pos, 0.0, 1.0);\n"
    "}\n";

/* Translate GLSL ES 3.00 preamble to OpenGL 3.30 Core so browser shaders run unmodified. */
static char *translate_glsl_es300(const char *src) {
    size_t len = strlen(src);
    char *out = (char *)malloc(len + 64);
    if (!out) return NULL;
    const char *p = src;
    while (*p && isspace((unsigned char)*p)) p++;
    char *dst = out;
    if (strncmp(p, "#version 300 es", 15) == 0 && (p[15] == '\0' || isspace((unsigned char)p[15]))) {
        memcpy(dst, "#version 330 core", 17);
        dst += 17;
        p += 15;
    } else if (strncmp(p, "#version", 8) != 0) {
        memcpy(dst, "#version 330 core\n", 18);
        dst += 18;
    }
    int at_word_start = 1;
    while (*p) {
        if (at_word_start && (
                strncmp(p, "precision highp ", 16) == 0 ||
                strncmp(p, "precision mediump ", 18) == 0 ||
                strncmp(p, "precision lowp ", 15) == 0)) {
            while (*p && *p != ';' && *p != '\n') p++;
            if (*p == ';') p++;
            at_word_start = 1;
            continue;
        }
        unsigned char ch = (unsigned char)*p;
        at_word_start = !(isalnum(ch) || ch == '_');
        *dst++ = *p++;
    }
    *dst = '\0';
    return out;
}

static GLuint compile_gl_shader(GLenum type, const char *src) {
    char *translated = translate_glsl_es300(src);
    if (!translated) return 0;
    GLuint sh = glCreateShader(type);
    const char *csrc = translated;
    glShaderSource(sh, 1, &csrc, NULL);
    glCompileShader(sh);
    free(translated);
    GLint ok = 0;
    glGetShaderiv(sh, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[512];
        glGetShaderInfoLog(sh, (GLsizei)sizeof(log), NULL, log);
        fprintf(stderr, "[libplayground shader] %s\n", log);
        glDeleteShader(sh);
        return 0;
    }
    return sh;
}

static GLuint compile_gl_program(const char *vsrc, const char *fsrc) {
    GLuint vs = compile_gl_shader(GL_VERTEX_SHADER, vsrc ? vsrc : GL_FULLSCREEN_VERT);
    if (!vs) return 0;
    GLuint fs = compile_gl_shader(GL_FRAGMENT_SHADER, fsrc);
    if (!fs) { glDeleteShader(vs); return 0; }
    GLuint p = glCreateProgram();
    glAttachShader(p, vs);
    glAttachShader(p, fs);
    glLinkProgram(p);
    glDeleteShader(vs);
    glDeleteShader(fs);
    GLint ok = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &ok);
    if (!ok) {
        char log[512];
        glGetProgramInfoLog(p, (GLsizei)sizeof(log), NULL, log);
        fprintf(stderr, "[libplayground link] %s\n", log);
        glDeleteProgram(p);
        return 0;
    }
    return p;
}

static void mul_mat4_gl(float out[16], const float a[16], const float b[16]) {
    for (int c = 0; c < 4; c++) {
        for (int r = 0; r < 4; r++) {
            out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1]
                           + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
        }
    }
}

static void normal_mat3_from_mat4(const float m[16], float out[9]) {
    float a00 = m[0], a01 = m[1], a02 = m[2];
    float a10 = m[4], a11 = m[5], a12 = m[6];
    float a20 = m[8], a21 = m[9], a22 = m[10];
    float b01 = a22 * a11 - a12 * a21;
    float b11 = -a22 * a10 + a12 * a20;
    float b21 = a21 * a10 - a11 * a20;
    float det = a00 * b01 + a01 * b11 + a02 * b21;
    if (fabsf(det) < 1e-8f) {
        out[0] = 1; out[1] = 0; out[2] = 0;
        out[3] = 0; out[4] = 1; out[5] = 0;
        out[6] = 0; out[7] = 0; out[8] = 1;
        return;
    }
    float inv = 1.0f / det;
    out[0] = b01 * inv;
    out[1] = b11 * inv;
    out[2] = b21 * inv;
    out[3] = (-a22 * a01 + a02 * a21) * inv;
    out[4] = (a22 * a00 - a02 * a20) * inv;
    out[5] = (-a21 * a00 + a01 * a20) * inv;
    out[6] = (a12 * a01 - a02 * a11) * inv;
    out[7] = (-a12 * a00 + a02 * a10) * inv;
    out[8] = (a11 * a00 - a01 * a10) * inv;
}

static void camera_pos_from_view(const float v[16], float out[3]) {
    float a00 = v[0], a01 = v[4], a02 = v[8];
    float a10 = v[1], a11 = v[5], a12 = v[9];
    float a20 = v[2], a21 = v[6], a22 = v[10];
    float tx = v[12], ty = v[13], tz = v[14];
    float c00 = a11 * a22 - a12 * a21;
    float c01 = -(a10 * a22 - a12 * a20);
    float c02 = a10 * a21 - a11 * a20;
    float det = a00 * c00 + a01 * c01 + a02 * c02;
    if (fabsf(det) < 1e-8f) { out[0] = out[1] = out[2] = 0.0f; return; }
    float inv = -1.0f / det;
    out[0] = (c00 * tx + -(a01 * a22 - a02 * a21) * ty + (a01 * a12 - a02 * a11) * tz) * inv;
    out[1] = (c01 * tx + (a00 * a22 - a02 * a20) * ty + -(a00 * a12 - a02 * a10) * tz) * inv;
    out[2] = (c02 * tx + -(a00 * a21 - a01 * a20) * ty + (a00 * a11 - a01 * a10) * tz) * inv;
}

static void bind_vert3d_attribs(void) {
    glEnableVertexAttribArray(0);
    glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, 36, (const void *)0);
    glEnableVertexAttribArray(1);
    glVertexAttribPointer(1, 3, GL_FLOAT, GL_FALSE, 36, (const void *)12);
    glEnableVertexAttribArray(2);
    glVertexAttribPointer(2, 2, GL_FLOAT, GL_FALSE, 36, (const void *)24);
    glEnableVertexAttribArray(3);
    glVertexAttribPointer(3, 4, GL_UNSIGNED_BYTE, GL_TRUE, 36, (const void *)32);
}

static uint8_t *swizzle_verts3d(const PgVert3D *verts, int vcount) {
    uint8_t *buf = (uint8_t *)malloc((size_t)vcount * 36u);
    if (!buf) return NULL;
    memcpy(buf, verts, (size_t)vcount * 36u);
    for (int i = 0; i < vcount; i++) {
        uint8_t *c = buf + (size_t)i * 36u + 32;
        uint8_t a = c[0], b = c[1], g = c[2], r = c[3];
        c[0] = r; c[1] = g; c[2] = b; c[3] = a;
    }
    return buf;
}

static void apply_blend_2d_gl(void) {
    if (g_pg.cur2d.blend == PG_BLEND_NONE) { glDisable(GL_BLEND); return; }
    glEnable(GL_BLEND);
    if (g_pg.cur2d.blend == PG_BLEND_ADD) glBlendFunc(GL_SRC_ALPHA, GL_ONE);
    else if (g_pg.cur2d.blend == PG_BLEND_MULTIPLY) glBlendFunc(GL_DST_COLOR, GL_ONE_MINUS_SRC_ALPHA);
    else glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
}

static void apply_scissor_gl(void) {
    if (!g_pg.cur2d.has_clip) { glDisable(GL_SCISSOR_TEST); return; }
    int sx = (int)floorf(g_pg.cur2d.clip[0]);
    int sy = (int)floorf((float)g_pg.vp_h - (g_pg.cur2d.clip[1] + g_pg.cur2d.clip[3]));
    int sw = (int)ceilf(g_pg.cur2d.clip[2]);
    int sh = (int)ceilf(g_pg.cur2d.clip[3]);
    if (sx < 0) sx = 0;
    if (sy < 0) sy = 0;
    if (sw < 0) sw = 0;
    if (sh < 0) sh = 0;
    glEnable(GL_SCISSOR_TEST);
    glScissor(sx, sy, sw, sh);
}

static void flush_2d_gl(void) {
    if (!gl_ready() || g_pg.batch_n <= 0) return;
    glDisable(GL_DEPTH_TEST);
    glDisable(GL_CULL_FACE);
    glPolygonMode(GL_FRONT_AND_BACK, GL_FILL);
    apply_blend_2d_gl();
    apply_scissor_gl();
    glViewport(0, 0, g_pg.vp_w, g_pg.vp_h);
    glUseProgram(g_pg.prog_2d);
    glUniform2f(g_pg.loc_2d_vp, (float)g_pg.vp_w, (float)g_pg.vp_h);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, g_pg.batch_tex ? g_pg.batch_tex : g_pg.white_tex);
    glUniform1i(g_pg.loc_2d_tex, 0);
    glBindVertexArray(g_pg.vao_2d);
    glBindBuffer(GL_ARRAY_BUFFER, g_pg.vbo_2d);
    glBufferSubData(GL_ARRAY_BUFFER, 0, (GLsizeiptr)(g_pg.batch_n * 10 * (int)sizeof(float)), g_pg.batch);
    glDrawArrays(GL_TRIANGLES, 0, g_pg.batch_n);
    g_pg.batch_n = 0;
}

static void ensure_batch_gl(GLuint tex, int need) {
    GLuint t = tex ? tex : g_pg.white_tex;
    if (g_pg.batch_tex != t || g_pg.batch_n + need > PG_BATCH_VERTS) {
        flush_2d_gl();
        g_pg.batch_tex = t;
    }
}

static void push_v2d(float x, float y, float u, float v, const float c[4], float mode, float extra) {
    float *d = &g_pg.batch[g_pg.batch_n * 10];
    d[0] = x; d[1] = y; d[2] = u; d[3] = v;
    d[4] = c[0]; d[5] = c[1]; d[6] = c[2]; d[7] = c[3];
    d[8] = mode; d[9] = extra;
    g_pg.batch_n++;
}

static void xf2d(float x, float y, float *ox, float *oy) {
    const float *m = g_pg.cur2d.m;
    *ox = m[0] * x + m[2] * y + m[4];
    *oy = m[1] * x + m[3] * y + m[5];
}

static void push_quad_gl(float x0, float y0, float x1, float y1, float x2, float y2, float x3, float y3,
                         float u0, float v0, float u1, float v1, uint32_t rgba, float mode, float extra, GLuint tex) {
    if (g_pg.headless) return;
    ensure_batch_gl(tex, 6);
    float c[4]; unpack_rgba_f(rgba, c);
    float p0x, p0y, p1x, p1y, p2x, p2y, p3x, p3y;
    xf2d(x0, y0, &p0x, &p0y); xf2d(x1, y1, &p1x, &p1y);
    xf2d(x2, y2, &p2x, &p2y); xf2d(x3, y3, &p3x, &p3y);
    push_v2d(p0x, p0y, u0, v0, c, mode, extra);
    push_v2d(p1x, p1y, u1, v0, c, mode, extra);
    push_v2d(p2x, p2y, u1, v1, c, mode, extra);
    push_v2d(p0x, p0y, u0, v0, c, mode, extra);
    push_v2d(p2x, p2y, u1, v1, c, mode, extra);
    push_v2d(p3x, p3y, u0, v1, c, mode, extra);
}

static void build_font_atlas_gl(void) {
    const int aw = 96 * 6, ah = 8;
    uint8_t *px = (uint8_t *)calloc((size_t)aw * (size_t)ah * 4u, 1);
    if (!px) return;
    for (int ch = 0; ch < 95; ch++) {
        for (int col = 0; col < 5; col++) {
            uint8_t bits = FONT5X7[ch][col];
            for (int row = 0; row < 7; row++) {
                if (bits & (1u << row)) {
                    int idx = (row * aw + ch * 6 + col) * 4;
                    px[idx] = px[idx + 1] = px[idx + 2] = px[idx + 3] = 255;
                }
            }
        }
    }
    glGenTextures(1, &g_pg.font_tex);
    glBindTexture(GL_TEXTURE_2D, g_pg.font_tex);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, aw, ah, 0, GL_RGBA, GL_UNSIGNED_BYTE, px);
    free(px);
}

static int map_sdl_key(SDL_Keycode sym) {
    if (sym >= 'a' && sym <= 'z') return (int)(sym - 'a' + 'A');
    if (sym >= '0' && sym <= '9') return (int)sym;
    switch (sym) {
        case SDLK_SPACE: return PG_KEY_SPACE;
        case SDLK_ESCAPE: return PG_KEY_ESCAPE;
        case SDLK_RETURN: case SDLK_KP_ENTER: return PG_KEY_ENTER;
        case SDLK_TAB: return PG_KEY_TAB;
        case SDLK_BACKSPACE: return PG_KEY_BACKSPACE;
        case SDLK_LEFT: return PG_KEY_LEFT;
        case SDLK_RIGHT: return PG_KEY_RIGHT;
        case SDLK_UP: return PG_KEY_UP;
        case SDLK_DOWN: return PG_KEY_DOWN;
        case SDLK_LSHIFT: case SDLK_RSHIFT: return PG_KEY_SHIFT;
        case SDLK_LCTRL: case SDLK_RCTRL: return PG_KEY_CTRL;
        case SDLK_LALT: case SDLK_RALT: return PG_KEY_ALT;
        case SDLK_HOME: return PG_KEY_HOME;
        case SDLK_END: return PG_KEY_END;
        case SDLK_PAGEUP: return PG_KEY_PAGE_UP;
        case SDLK_PAGEDOWN: return PG_KEY_PAGE_DOWN;
        default:
            if (sym >= SDLK_F1 && sym <= SDLK_F12) return PG_KEY_F1 + (int)(sym - SDLK_F1);
            return 0;
    }
}

static void draw_controls_hud_gl(void) {
    int count = 0;
    for (int i = 0; i < PG_MAX_CONTROLS; i++) if (g_pg.controls[i].used) count++;
    if (count == 0) return;

    PgState2D saved = g_pg.cur2d;
    g_pg.cur2d.m[0] = 1; g_pg.cur2d.m[1] = 0; g_pg.cur2d.m[2] = 0;
    g_pg.cur2d.m[3] = 1; g_pg.cur2d.m[4] = 0; g_pg.cur2d.m[5] = 0;
    g_pg.cur2d.has_clip = 0;
    g_pg.cur2d.blend = PG_BLEND_ALPHA;

    float bar_h = 28.0f;
    float by = (float)g_pg.height - bar_h;
    pg_rect(0.0f, by, (float)g_pg.width, bar_h, PG_RGBA(14, 18, 28, 215));
    float cx = 8.0f;
    int left_down = (g_pg.mouse_buttons & PG_MOUSE_LEFT) != 0;
    int just_clicked = left_down && ((g_pg.prev_mouse_buttons & PG_MOUSE_LEFT) == 0);
    if (!left_down) g_pg.drag_ctrl = -1;

    for (int i = 0; i < PG_MAX_CONTROLS; i++) {
        PgControl *c = &g_pg.controls[i];
        if (!c->used) continue;
        float cw = (c->kind == PG_CTRL_SLIDER_F || c->kind == PG_CTRL_SLIDER_I) ? 136.0f : 96.0f;
        if (cx + cw > (float)g_pg.width - 4.0f) break;
        int over = (g_pg.mouse_x >= cx && g_pg.mouse_x <= cx + cw &&
                    g_pg.mouse_y >= by + 3.0f && g_pg.mouse_y <= by + bar_h - 3.0f);
        pg_rect(cx, by + 3.0f, cw, bar_h - 6.0f, over ? PG_RGB(38, 48, 68) : PG_RGB(24, 30, 44));
        if (c->kind == PG_CTRL_SLIDER_F || c->kind == PG_CTRL_SLIDER_I) {
            if (just_clicked && over) g_pg.drag_ctrl = i;
            if (g_pg.drag_ctrl == i && left_down && c->max_v > c->min_v) {
                double frac = ((double)g_pg.mouse_x - (double)cx) / (double)cw;
                if (frac < 0.0) frac = 0.0;
                if (frac > 1.0) frac = 1.0;
                c->val = c->min_v + frac * (c->max_v - c->min_v);
                if (c->kind == PG_CTRL_SLIDER_I) c->val = floor(c->val + 0.5);
            }
            double frac = (c->max_v > c->min_v) ? (c->val - c->min_v) / (c->max_v - c->min_v) : 0.0;
            pg_rect(cx, by + bar_h - 6.0f, cw * (float)frac, 3.0f, PG_RGB(76, 141, 255));
            char txt[64];
            if (c->kind == PG_CTRL_SLIDER_I) snprintf(txt, sizeof(txt), "%s:%d", c->label, (int)llround(c->val));
            else snprintf(txt, sizeof(txt), "%s:%.2f", c->label, c->val);
            pg_text(cx + 4.0f, by + 7.0f, 10.0f, PG_RGB(230, 236, 248), txt);
        } else if (c->kind == PG_CTRL_CHECKBOX) {
            if (just_clicked && over) c->val = (c->val == 0.0) ? 1.0 : 0.0;
            char txt[64];
            snprintf(txt, sizeof(txt), "[%c]%s", c->val != 0.0 ? 'x' : ' ', c->label);
            pg_text(cx + 4.0f, by + 7.0f, 10.0f, PG_RGB(230, 236, 248), txt);
        } else if (c->kind == PG_CTRL_BUTTON) {
            if (just_clicked && over) c->clicked = 1;
            pg_text(cx + 6.0f, by + 7.0f, 10.0f, PG_RGB(120, 200, 255), c->label);
        } else if (c->kind == PG_CTRL_SELECT) {
            if (just_clicked && over) c->val = (double)(((int)llround(c->val) + 1) % (c->opt_count > 0 ? c->opt_count : 1));
            char txt[64];
            snprintf(txt, sizeof(txt), "%s:#%d", c->label, (int)llround(c->val));
            pg_text(cx + 4.0f, by + 7.0f, 10.0f, PG_RGB(230, 236, 248), txt);
        }
        cx += cw + 6.0f;
    }
    flush_2d_gl();
    g_pg.cur2d = saved;
}

static void bind_3d_pipeline_gl(const float model[16]) {
    float vp[16], mvp[16];
    mul_mat4_gl(vp, g_pg.proj, g_pg.view);
    mul_mat4_gl(mvp, vp, model);

    GLuint prog = g_pg.prog_3d;
    PgShaderSlot *custom = g_pg.active_shader ? find_shader(g_pg.active_shader) : NULL;
    if (custom && custom->prog) prog = custom->prog;
    glUseProgram(prog);

    GLint l;
    if ((l = glGetUniformLocation(prog, "u_model")) >= 0) glUniformMatrix4fv(l, 1, GL_FALSE, model);
    if ((l = glGetUniformLocation(prog, "u_view")) >= 0) glUniformMatrix4fv(l, 1, GL_FALSE, g_pg.view);
    if ((l = glGetUniformLocation(prog, "u_proj")) >= 0) glUniformMatrix4fv(l, 1, GL_FALSE, g_pg.proj);
    if ((l = glGetUniformLocation(prog, "u_mvp")) >= 0) glUniformMatrix4fv(l, 1, GL_FALSE, mvp);
    if ((l = glGetUniformLocation(prog, "u_normal_mat")) >= 0) {
        float nmat[9];
        normal_mat3_from_mat4(model, nmat);
        glUniformMatrix3fv(l, 1, GL_FALSE, nmat);
    }
    if ((l = glGetUniformLocation(prog, "u_time")) >= 0) glUniform1f(l, (float)g_pg.time_s);
    if ((l = glGetUniformLocation(prog, "u_resolution")) >= 0) glUniform2f(l, (float)g_pg.vp_w, (float)g_pg.vp_h);
    if ((l = glGetUniformLocation(prog, "u_mouse")) >= 0) glUniform4f(l, g_pg.mouse_x, g_pg.mouse_y, (float)g_pg.mouse_buttons, g_pg.mouse_wheel);

    if (custom && custom->prog) {
        for (int i = 0; i < PG_MAX_UNIFORMS; i++) {
            PgUniform *u = &custom->uniforms[i];
            if (!u->used) continue;
            GLint ul = glGetUniformLocation(prog, u->name);
            if (ul < 0) continue;
            if (u->kind == 1) {
                if (u->count == 1) glUniform1f(ul, u->fvals[0]);
                else if (u->count == 2) glUniform2fv(ul, 1, u->fvals);
                else if (u->count == 3) glUniform3fv(ul, 1, u->fvals);
                else if (u->count == 4) glUniform4fv(ul, 1, u->fvals);
                else if (u->count == 16) glUniformMatrix4fv(ul, 1, GL_FALSE, u->fvals);
            } else if (u->kind == 2) {
                glUniform1i(ul, u->ival);
            } else if (u->kind == 3) {
                PgTexSlot *ts = find_tex(u->tex_id);
                glActiveTexture((GLenum)(GL_TEXTURE0 + u->slot));
                glBindTexture(GL_TEXTURE_2D, ts ? ts->gl_tex : g_pg.white_tex);
                glUniform1i(ul, u->slot);
            }
        }
        return;
    }

    if ((l = glGetUniformLocation(prog, "u_mat_color")) >= 0) glUniform4fv(l, 1, g_pg.mat_color);
    if ((l = glGetUniformLocation(prog, "u_mat_spec")) >= 0) glUniform1f(l, g_pg.mat_spec);
    if ((l = glGetUniformLocation(prog, "u_mat_shininess")) >= 0) glUniform1f(l, g_pg.mat_shininess);
    PgTexSlot *mt = g_pg.mat_tex ? find_tex(g_pg.mat_tex) : NULL;
    if ((l = glGetUniformLocation(prog, "u_has_tex")) >= 0) glUniform1i(l, mt ? 1 : 0);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, mt ? mt->gl_tex : g_pg.white_tex);
    if ((l = glGetUniformLocation(prog, "u_tex")) >= 0) glUniform1i(l, 0);
    if ((l = glGetUniformLocation(prog, "u_lit")) >= 0) glUniform1i(l, (g_pg.state_3d & PG_3D_LIT) ? 1 : 0);
    if ((l = glGetUniformLocation(prog, "u_ambient")) >= 0) glUniform3fv(l, 1, g_pg.ambient);
    if ((l = glGetUniformLocation(prog, "u_cam_pos")) >= 0) {
        float cam[3];
        camera_pos_from_view(g_pg.view, cam);
        glUniform3fv(l, 1, cam);
    }
    int lt[4]; float lp[12], lc[12], li[4];
    for (int i = 0; i < 4; i++) {
        lt[i] = g_pg.lights[i].type;
        memcpy(&lp[i * 3], g_pg.lights[i].pos, sizeof(float) * 3);
        memcpy(&lc[i * 3], g_pg.lights[i].color, sizeof(float) * 3);
        li[i] = g_pg.lights[i].intensity;
    }
    if ((l = glGetUniformLocation(prog, "u_light_type")) >= 0) glUniform1iv(l, 4, lt);
    if ((l = glGetUniformLocation(prog, "u_light_pos")) >= 0) glUniform3fv(l, 4, lp);
    if ((l = glGetUniformLocation(prog, "u_light_color")) >= 0) glUniform3fv(l, 4, lc);
    if ((l = glGetUniformLocation(prog, "u_light_intensity")) >= 0) glUniform1fv(l, 4, li);
}

static void apply_3d_state_gl(void) {
    uint32_t f = g_pg.state_3d;
    if (f & PG_3D_DEPTH_TEST) { glEnable(GL_DEPTH_TEST); glDepthFunc(GL_LEQUAL); }
    else glDisable(GL_DEPTH_TEST);
    glDepthMask((f & PG_3D_DEPTH_WRITE) ? GL_TRUE : GL_FALSE);
    if (f & (PG_3D_CULL_BACK | PG_3D_CULL_FRONT)) {
        glEnable(GL_CULL_FACE);
        glCullFace((f & PG_3D_CULL_FRONT) ? GL_FRONT : GL_BACK);
    } else glDisable(GL_CULL_FACE);
    glPolygonMode(GL_FRONT_AND_BACK, (f & PG_3D_WIREFRAME) ? GL_LINE : GL_FILL);
    if (f & PG_3D_BLEND) { glEnable(GL_BLEND); glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA); }
    else glDisable(GL_BLEND);
    apply_scissor_gl();
    glViewport(0, 0, g_pg.vp_w, g_pg.vp_h);
}

static GLenum gl_prim_mode(int prim) {
    if (prim == PG_PRIM_LINES) return GL_LINES;
    if (prim == PG_PRIM_POINTS) return GL_POINTS;
    return GL_TRIANGLES;
}

#endif /* !PG_HEADLESS_ONLY */

static int g_atexit_registered = 0;

static void pg_shutdown(void) {
    if (!g_pg.initialized) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        for (int i = 0; i < PG_MAX_TARGETS; i++) {
            if (g_pg.targets[i].used) pg_target_destroy(g_pg.targets[i].id);
        }
        for (int i = 0; i < PG_MAX_TEXTURES; i++) {
            if (g_pg.textures[i].used) pg_tex_destroy(g_pg.textures[i].id);
        }
        for (int i = 0; i < PG_MAX_MESHES; i++) {
            if (g_pg.meshes[i].used) pg_mesh_destroy(g_pg.meshes[i].id);
        }
        for (int i = 0; i < PG_MAX_SHADERS; i++) {
            if (g_pg.shaders[i].used) pg_shader_destroy(g_pg.shaders[i].id);
        }
        if (g_pg.prog_2d) glDeleteProgram(g_pg.prog_2d);
        if (g_pg.prog_3d) glDeleteProgram(g_pg.prog_3d);
        if (g_pg.vao_2d) glDeleteVertexArrays(1, &g_pg.vao_2d);
        if (g_pg.vbo_2d) glDeleteBuffers(1, &g_pg.vbo_2d);
        if (g_pg.vao_imm3d) glDeleteVertexArrays(1, &g_pg.vao_imm3d);
        if (g_pg.vbo_imm3d) glDeleteBuffers(1, &g_pg.vbo_imm3d);
        if (g_pg.vao_fs) glDeleteVertexArrays(1, &g_pg.vao_fs);
        if (g_pg.white_tex) glDeleteTextures(1, &g_pg.white_tex);
        if (g_pg.blit_tex) glDeleteTextures(1, &g_pg.blit_tex);
        if (g_pg.font_tex) glDeleteTextures(1, &g_pg.font_tex);
        if (g_pg.gl_ctx) SDL_GL_DeleteContext(g_pg.gl_ctx);
        if (g_pg.window) SDL_DestroyWindow(g_pg.window);
        SDL_Quit();
    }
#endif
    memset(&g_pg, 0, sizeof(g_pg));
}

static void ensure_init_default(int w, int h) {
    if (!g_pg.initialized) pg_init_ex(w, h, "badc playground", 0);
}

int32_t pg_init_ex(int32_t width, int32_t height, const char *title, uint32_t flags) {
    if (g_pg.initialized) pg_shutdown();
    if (!g_atexit_registered) {
        g_atexit_registered = 1;
        atexit(pg_shutdown);
    }
    memset(&g_pg, 0, sizeof(g_pg));
    g_pg.width = width <= 0 ? 640 : (width > PG_MAX_CANVAS_DIM ? PG_MAX_CANVAS_DIM : width);
    g_pg.height = height <= 0 ? 480 : (height > PG_MAX_CANVAS_DIM ? PG_MAX_CANVAS_DIM : height);
    g_pg.vp_w = g_pg.width;
    g_pg.vp_h = g_pg.height;
    g_pg.init_flags = flags;
    g_pg.dt_s = 1.0f / 60.0f;
    g_pg.next_id = 1;
    g_pg.drag_ctrl = -1;
    g_pg.cur2d.m[0] = 1.0f; g_pg.cur2d.m[3] = 1.0f;
    g_pg.state_3d = PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT;
    g_pg.ambient[0] = 0.18f; g_pg.ambient[1] = 0.18f; g_pg.ambient[2] = 0.20f;
    g_pg.lights[0].type = PG_LIGHT_DIR;
    g_pg.lights[0].pos[0] = -0.4f; g_pg.lights[0].pos[1] = -0.8f; g_pg.lights[0].pos[2] = -0.5f;
    g_pg.lights[0].color[0] = g_pg.lights[0].color[1] = g_pg.lights[0].color[2] = 1.0f;
    g_pg.lights[0].intensity = 1.0f;
    g_pg.mat_color[0] = g_pg.mat_color[1] = g_pg.mat_color[2] = g_pg.mat_color[3] = 1.0f;
    g_pg.mat_spec = 0.35f; g_pg.mat_shininess = 32.0f;
    identity_mat4(g_pg.view);
    identity_mat4(g_pg.proj);

    const char *env_max = getenv("PG_MAX_FRAMES");
    if (env_max && env_max[0]) g_pg.max_frames = atoi(env_max);

    const char *env_hl = getenv("PG_HEADLESS");
#ifdef PG_HEADLESS_ONLY
    (void)title;
    (void)env_hl;
    g_pg.headless = 1;
#else
    g_pg.headless = (env_hl && strcmp(env_hl, "1") == 0);
    if (!g_pg.headless) {
        if (SDL_Init(SDL_INIT_VIDEO) != 0) {
            fprintf(stderr, "[libplayground] SDL_Init failed (%s); falling back to headless\n", SDL_GetError());
            g_pg.headless = 1;
        } else {
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 3);
            SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK, SDL_GL_CONTEXT_PROFILE_CORE);
            SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);
            SDL_GL_SetAttribute(SDL_GL_DEPTH_SIZE, 24);
            Uint32 wflags = SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN;
            if (flags & PG_INIT_RESIZABLE) wflags |= SDL_WINDOW_RESIZABLE;
            g_pg.window = SDL_CreateWindow(
                (title && title[0]) ? title : "badc playground",
                SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED,
                g_pg.width, g_pg.height, wflags);
            if (!g_pg.window || !(g_pg.gl_ctx = SDL_GL_CreateContext(g_pg.window))) {
                fprintf(stderr, "[libplayground] GL window init failed (%s); falling back to headless\n", SDL_GetError());
                if (g_pg.window) { SDL_DestroyWindow(g_pg.window); g_pg.window = NULL; }
                SDL_Quit();
                g_pg.headless = 1;
            } else {
                SDL_GL_SetSwapInterval(1);
                g_pg.perf_freq = SDL_GetPerformanceFrequency();
                g_pg.start_ticks = SDL_GetPerformanceCounter();
                g_pg.last_ticks = g_pg.start_ticks;
                g_pg.prog_2d = compile_gl_program(GL_VERT_2D, GL_FRAG_2D);
                g_pg.loc_2d_vp = glGetUniformLocation(g_pg.prog_2d, "u_viewport");
                g_pg.loc_2d_tex = glGetUniformLocation(g_pg.prog_2d, "u_tex");
                glGenVertexArrays(1, &g_pg.vao_2d);
                glGenBuffers(1, &g_pg.vbo_2d);
                glBindVertexArray(g_pg.vao_2d);
                glBindBuffer(GL_ARRAY_BUFFER, g_pg.vbo_2d);
                glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)sizeof(g_pg.batch), NULL, GL_DYNAMIC_DRAW);
                glEnableVertexAttribArray(0); glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 40, (const void *)0);
                glEnableVertexAttribArray(1); glVertexAttribPointer(1, 2, GL_FLOAT, GL_FALSE, 40, (const void *)8);
                glEnableVertexAttribArray(2); glVertexAttribPointer(2, 4, GL_FLOAT, GL_FALSE, 40, (const void *)16);
                glEnableVertexAttribArray(3); glVertexAttribPointer(3, 2, GL_FLOAT, GL_FALSE, 40, (const void *)32);

                g_pg.prog_3d = compile_gl_program(GL_VERT_3D, GL_FRAG_3D);
                glGenVertexArrays(1, &g_pg.vao_imm3d);
                glGenBuffers(1, &g_pg.vbo_imm3d);
                glBindVertexArray(g_pg.vao_imm3d);
                glBindBuffer(GL_ARRAY_BUFFER, g_pg.vbo_imm3d);
                bind_vert3d_attribs();
                glGenVertexArrays(1, &g_pg.vao_fs);
                glBindVertexArray(0);

                uint8_t white[4] = {255, 255, 255, 255};
                glGenTextures(1, &g_pg.white_tex);
                glBindTexture(GL_TEXTURE_2D, g_pg.white_tex);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, white);
                glGenTextures(1, &g_pg.blit_tex);
                glBindTexture(GL_TEXTURE_2D, g_pg.blit_tex);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                build_font_atlas_gl();
                glEnable(GL_PROGRAM_POINT_SIZE);
                g_pg.caps = PG_CAP_2D | PG_CAP_WEBGL2 | PG_CAP_CONTROLS;
            }
        }
    }
#endif

    if (g_pg.headless) {
        g_pg.caps = PG_CAP_2D | PG_CAP_HEADLESS | PG_CAP_CONTROLS;
        if (g_pg.max_frames <= 0) g_pg.max_frames = 3;
    }
    g_pg.initialized = 1;
    return 1;
}

int32_t pg_init(int32_t width, int32_t height, const char *title) {
    return pg_init_ex(width, height, title, 0);
}

void pg_present(void) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless && g_pg.window) {
        flush_2d_gl();
        draw_controls_hud_gl();
        SDL_GL_SwapWindow(g_pg.window);
    }
#endif
}

int32_t pg_frame(void) {
    ensure_init_default(640, 480);
    if (g_pg.frame_count > 0) pg_present();
    g_pg.frame_count++;
    if (g_pg.max_frames > 0 && g_pg.frame_count > g_pg.max_frames) return 0;

    memcpy(g_pg.key_prev, g_pg.key_down, sizeof(g_pg.key_down));
    g_pg.prev_mouse_buttons = g_pg.mouse_buttons;
    g_pg.mouse_dx = 0.0f;
    g_pg.mouse_dy = 0.0f;
    g_pg.mouse_wheel = 0.0f;

    if (g_pg.headless) {
        g_pg.dt_s = 1.0f / 60.0f;
        g_pg.time_s += (double)g_pg.dt_s;
        return 1;
    }

#ifndef PG_HEADLESS_ONLY
    uint64_t now = SDL_GetPerformanceCounter();
    double dt = g_pg.perf_freq ? (double)(now - g_pg.last_ticks) / (double)g_pg.perf_freq : (1.0 / 60.0);
    if (dt < 0.0 || dt > 0.1) dt = 1.0 / 60.0;
    g_pg.dt_s = (float)dt;
    g_pg.time_s = g_pg.perf_freq ? (double)(now - g_pg.start_ticks) / (double)g_pg.perf_freq : g_pg.time_s + dt;
    g_pg.last_ticks = now;

    SDL_Event e;
    while (SDL_PollEvent(&e)) {
        if (e.type == SDL_QUIT) return 0;
        if (e.type == SDL_KEYDOWN || e.type == SDL_KEYUP) {
            if (e.type == SDL_KEYDOWN && e.key.keysym.sym == SDLK_ESCAPE) return 0;
            int k = map_sdl_key(e.key.keysym.sym);
            if (k > 0 && k < PG_MAX_KEYS) g_pg.key_down[k] = (e.type == SDL_KEYDOWN) ? 1 : 0;
            PgEvent pev = { e.type == SDL_KEYDOWN ? PG_EVT_KEY_DOWN : PG_EVT_KEY_UP, k, 0, 0, g_pg.mouse_x, g_pg.mouse_y, 0, 0 };
            push_event(pev);
        } else if (e.type == SDL_MOUSEMOTION) {
            g_pg.mouse_dx += (float)e.motion.xrel;
            g_pg.mouse_dy += (float)e.motion.yrel;
            g_pg.mouse_x = (float)e.motion.x;
            g_pg.mouse_y = (float)e.motion.y;
            PgEvent pev = { PG_EVT_MOUSE_MOVE, 0, 0, 0, g_pg.mouse_x, g_pg.mouse_y, (float)e.motion.xrel, (float)e.motion.yrel };
            push_event(pev);
        } else if (e.type == SDL_MOUSEBUTTONDOWN || e.type == SDL_MOUSEBUTTONUP) {
            uint32_t bit = e.button.button == SDL_BUTTON_LEFT ? PG_MOUSE_LEFT
                         : e.button.button == SDL_BUTTON_RIGHT ? PG_MOUSE_RIGHT
                         : e.button.button == SDL_BUTTON_MIDDLE ? PG_MOUSE_MIDDLE : 0;
            if (e.type == SDL_MOUSEBUTTONDOWN) g_pg.mouse_buttons |= bit;
            else g_pg.mouse_buttons &= ~bit;
            g_pg.mouse_x = (float)e.button.x;
            g_pg.mouse_y = (float)e.button.y;
            PgEvent pev = { e.type == SDL_MOUSEBUTTONDOWN ? PG_EVT_MOUSE_DOWN : PG_EVT_MOUSE_UP, (int32_t)bit, 0, 0, g_pg.mouse_x, g_pg.mouse_y, 0, 0 };
            push_event(pev);
        } else if (e.type == SDL_MOUSEWHEEL) {
            g_pg.mouse_wheel += (float)e.wheel.y;
            PgEvent pev = { PG_EVT_WHEEL, 0, 0, 0, g_pg.mouse_x, g_pg.mouse_y, (float)e.wheel.x, (float)e.wheel.y };
            push_event(pev);
        } else if (e.type == SDL_WINDOWEVENT && e.window.event == SDL_WINDOWEVENT_SIZE_CHANGED) {
            g_pg.width = e.window.data1;
            g_pg.height = e.window.data2;
            if (g_pg.active_target == 0) { g_pg.vp_w = g_pg.width; g_pg.vp_h = g_pg.height; }
            PgEvent pev = { PG_EVT_RESIZE, 0, 0, 0, (float)g_pg.width, (float)g_pg.height, 0, 0 };
            push_event(pev);
        }
    }
#endif
    return 1;
}

int32_t pg_width(void) { return g_pg.initialized ? g_pg.width : 640; }
int32_t pg_height(void) { return g_pg.initialized ? g_pg.height : 480; }
double pg_time(void) { return g_pg.time_s; }
float pg_dt(void) { return g_pg.dt_s > 0.0f ? g_pg.dt_s : (1.0f / 60.0f); }
uint32_t pg_caps(void) { return g_pg.caps; }

int32_t pg_key_down(int32_t key) { return (key >= 0 && key < PG_MAX_KEYS && g_pg.key_down[key]) ? 1 : 0; }
int32_t pg_key_pressed(int32_t key) { return (key >= 0 && key < PG_MAX_KEYS && g_pg.key_down[key] && !g_pg.key_prev[key]) ? 1 : 0; }
int32_t pg_key_released(int32_t key) { return (key >= 0 && key < PG_MAX_KEYS && !g_pg.key_down[key] && g_pg.key_prev[key]) ? 1 : 0; }

void pg_mouse(float *x, float *y, uint32_t *buttons) {
    if (x) *x = g_pg.mouse_x;
    if (y) *y = g_pg.mouse_y;
    if (buttons) *buttons = g_pg.mouse_buttons;
}

void pg_mouse_delta(float *dx, float *dy, float *wheel) {
    if (dx) *dx = g_pg.mouse_dx;
    if (dy) *dy = g_pg.mouse_dy;
    if (wheel) *wheel = g_pg.mouse_wheel;
}

int32_t pg_poll_event(PgEvent *out) {
    if (g_pg.ev_count <= 0) {
        if (out) memset(out, 0, sizeof(*out));
        return 0;
    }
    if (out) *out = g_pg.events[g_pg.ev_head];
    g_pg.ev_head = (g_pg.ev_head + 1) % PG_MAX_EVENTS;
    g_pg.ev_count--;
    return 1;
}

float pg_slider_f(const char *id, const char *label, float min_v, float max_v, float def_v, float step) {
    double a = finite_or(min_v, 0.0), b = finite_or(max_v, 1.0);
    double lo = a <= b ? a : b, hi = a <= b ? b : a;
    double dv = finite_or(def_v, lo);
    if (dv < lo) dv = lo;
    if (dv > hi) dv = hi;
    double st = finite_or(step, 0.01);
    if (st < 0.0) st = 0.0;
    PgControl *c = get_or_reg_control(id, label, "", PG_CTRL_SLIDER_F, lo, hi, dv, st);
    double v = c ? finite_or(c->val, dv) : dv;
    if (v < lo) v = lo;
    if (v > hi) v = hi;
    return (float)v;
}

int32_t pg_slider_i(const char *id, const char *label, int32_t min_v, int32_t max_v, int32_t def_v) {
    int32_t lo = min_v <= max_v ? min_v : max_v;
    int32_t hi = min_v <= max_v ? max_v : min_v;
    int32_t dv = def_v < lo ? lo : (def_v > hi ? hi : def_v);
    PgControl *c = get_or_reg_control(id, label, "", PG_CTRL_SLIDER_I, (double)lo, (double)hi, (double)dv, 1.0);
    int32_t iv = c ? (int32_t)llround(finite_or(c->val, (double)dv)) : dv;
    return iv < lo ? lo : (iv > hi ? hi : iv);
}

int32_t pg_checkbox(const char *id, const char *label, int32_t def_v) {
    double dv = def_v ? 1.0 : 0.0;
    PgControl *c = get_or_reg_control(id, label, "", PG_CTRL_CHECKBOX, 0.0, 1.0, dv, 1.0);
    return (c && c->val != 0.0) ? 1 : 0;
}

int32_t pg_button(const char *id, const char *label) {
    PgControl *c = get_or_reg_control(id, label, "", PG_CTRL_BUTTON, 0.0, 1.0, 0.0, 1.0);
    if (!c) return 0;
    int clicked = c->clicked;
    c->clicked = 0;
    return clicked;
}

int32_t pg_select(const char *id, const char *label, const char *options_csv, int32_t def_idx) {
    int n = count_csv_opts(options_csv);
    int32_t dv = def_idx < 0 ? 0 : (def_idx >= n ? n - 1 : def_idx);
    PgControl *c = get_or_reg_control(id, label, options_csv ? options_csv : "", PG_CTRL_SELECT, 0.0, (double)(n - 1), (double)dv, 1.0);
    int32_t iv = c ? (int32_t)llround(finite_or(c->val, (double)dv)) : dv;
    return iv < 0 ? 0 : (iv >= n ? n - 1 : iv);
}

void pg_blit_ex(const void *pixels, int32_t w, int32_t h, int32_t stride_bytes,
                int32_t fmt, float dx, float dy, float dw, float dh, int32_t filter) {
    uint8_t *rgba = convert_pixels_rgba8(pixels, w, h, stride_bytes, fmt);
    if (!rgba) return;
    ensure_init_default(w, h);
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        flush_2d_gl();
        GLint glf = filter ? GL_LINEAR : GL_NEAREST;
        glBindTexture(GL_TEXTURE_2D, g_pg.blit_tex);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, glf);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, glf);
        glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
        if (g_pg.blit_w == w && g_pg.blit_h == h) {
            glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
        } else {
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
            g_pg.blit_w = w; g_pg.blit_h = h;
        }
        float saved[6];
        memcpy(saved, g_pg.cur2d.m, sizeof(saved));
        g_pg.cur2d.m[0] = 1; g_pg.cur2d.m[1] = 0; g_pg.cur2d.m[2] = 0;
        g_pg.cur2d.m[3] = 1; g_pg.cur2d.m[4] = 0; g_pg.cur2d.m[5] = 0;
        push_quad_gl(dx, dy, dx + dw, dy, dx + dw, dy + dh, dx, dy + dh, 0, 0, 1, 1, 0xFFFFFFFFu, 0, 0, g_pg.blit_tex);
        flush_2d_gl();
        memcpy(g_pg.cur2d.m, saved, sizeof(saved));
    }
#else
    (void)dx; (void)dy; (void)dw; (void)dh; (void)filter;
#endif
    free(rgba);
}

void pg_blit(const void *rgba_pixels, int32_t w, int32_t h) {
    ensure_init_default(w > 0 ? w : 640, h > 0 ? h : 480);
    pg_blit_ex(rgba_pixels, w, h, 0, PG_PIXFMT_RGBA8, 0.0f, 0.0f, (float)g_pg.width, (float)g_pg.height, PG_FILTER_NEAREST);
}

int32_t pg_tex_create(int32_t w, int32_t h, int32_t fmt, int32_t filter, const void *pixels) {
    ensure_init_default(640, 480);
    if (w <= 0 || h <= 0 || w > PG_MAX_CANVAS_DIM || h > PG_MAX_CANVAS_DIM) return 0;
    uint8_t *rgba = NULL;
    if (pixels) {
        rgba = convert_pixels_rgba8(pixels, w, h, 0, fmt);
        if (!rgba) return 0;
    }
    for (int i = 0; i < PG_MAX_TEXTURES; i++) {
        if (!g_pg.textures[i].used) {
            int id = alloc_id();
            if (!id) break;
            PgTexSlot *s = &g_pg.textures[i];
            memset(s, 0, sizeof(*s));
            s->used = 1;
            s->id = id;
            s->w = w; s->h = h;
#ifndef PG_HEADLESS_ONLY
            if (!g_pg.headless) {
                GLint glf = filter ? GL_LINEAR : GL_NEAREST;
                glGenTextures(1, &s->gl_tex);
                glBindTexture(GL_TEXTURE_2D, s->gl_tex);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, glf);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, glf);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
                glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
                glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
                glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
            }
#else
            (void)filter;
#endif
            free(rgba);
            return s->id;
        }
    }
    free(rgba);
    return 0;
}

void pg_tex_update(int32_t tex, int32_t x, int32_t y, int32_t w, int32_t h, int32_t fmt, const void *pixels) {
    PgTexSlot *s = find_tex(tex);
    if (!s || !pixels || x < 0 || y < 0 || w <= 0 || h <= 0 || w > s->w - x || h > s->h - y) return;
    uint8_t *rgba = convert_pixels_rgba8(pixels, w, h, 0, fmt);
    if (!rgba) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        flush_2d_gl();
        glBindTexture(GL_TEXTURE_2D, s->gl_tex);
        glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
        glTexSubImage2D(GL_TEXTURE_2D, 0, x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    }
#endif
    free(rgba);
}

void pg_tex_destroy(int32_t tex) {
    PgTexSlot *s = find_tex(tex);
    if (!s || s->owned_by_target) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless && s->gl_tex) { flush_2d_gl(); glDeleteTextures(1, &s->gl_tex); }
#endif
    memset(s, 0, sizeof(*s));
}

void pg_clear(uint32_t rgba) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        flush_2d_gl();
        float c[4]; unpack_rgba_f(rgba, c);
        glDisable(GL_SCISSOR_TEST);
        glDepthMask(GL_TRUE);
        glClearColor(c[0], c[1], c[2], c[3]);
        glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        apply_scissor_gl();
    }
#else
    (void)rgba;
#endif
}

void pg_save(void) {
    ensure_init_default(640, 480);
    if (g_pg.stack2d_top < PG_MAX_STACK) g_pg.stack2d[g_pg.stack2d_top++] = g_pg.cur2d;
}

void pg_restore(void) {
    ensure_init_default(640, 480);
    if (g_pg.stack2d_top > 0) {
#ifndef PG_HEADLESS_ONLY
        flush_2d_gl();
#endif
        g_pg.cur2d = g_pg.stack2d[--g_pg.stack2d_top];
    }
}

void pg_translate(float x, float y) {
    ensure_init_default(640, 480);
    float *m = g_pg.cur2d.m;
    m[4] += m[0] * x + m[2] * y;
    m[5] += m[1] * x + m[3] * y;
}

void pg_rotate(float radians) {
    ensure_init_default(640, 480);
    float c = cosf(radians), s = sinf(radians);
    float *m = g_pg.cur2d.m;
    float a = m[0], b = m[1], cc = m[2], d = m[3];
    m[0] = a * c + cc * s; m[1] = b * c + d * s;
    m[2] = cc * c - a * s; m[3] = d * c - b * s;
}

void pg_scale(float sx, float sy) {
    ensure_init_default(640, 480);
    g_pg.cur2d.m[0] *= sx; g_pg.cur2d.m[1] *= sx;
    g_pg.cur2d.m[2] *= sy; g_pg.cur2d.m[3] *= sy;
}

void pg_clip(float x, float y, float w, float h) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    g_pg.cur2d.has_clip = 1;
    g_pg.cur2d.clip[0] = x; g_pg.cur2d.clip[1] = y; g_pg.cur2d.clip[2] = w; g_pg.cur2d.clip[3] = h;
}

void pg_unclip(void) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    g_pg.cur2d.has_clip = 0;
}

void pg_blend(int32_t mode) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    g_pg.cur2d.blend = mode;
}

void pg_rect(float x, float y, float w, float h, uint32_t rgba) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    push_quad_gl(x, y, x + w, y, x + w, y + h, x, y + h, 0, 0, 1, 1, rgba, 0, 0, g_pg.white_tex);
#else
    (void)x; (void)y; (void)w; (void)h; (void)rgba;
#endif
}

void pg_rect_stroke(float x, float y, float w, float h, float lw, uint32_t rgba) {
    float t = lw > 0.5f ? lw : 0.5f;
    float hw = t * 0.5f;
    pg_rect(x - hw, y - hw, w + t, t, rgba);
    pg_rect(x - hw, y + h - hw, w + t, t, rgba);
    pg_rect(x - hw, y + hw, t, h - t > 0.0f ? h - t : 0.0f, rgba);
    pg_rect(x + w - hw, y + hw, t, h - t > 0.0f ? h - t : 0.0f, rgba);
}

void pg_circle(float cx, float cy, float r, uint32_t rgba) {
    ensure_init_default(640, 480);
    if (r <= 0.0f) return;
#ifndef PG_HEADLESS_ONLY
    float pad = r + 1.0f, uv = pad / r;
    push_quad_gl(cx - pad, cy - pad, cx + pad, cy - pad, cx + pad, cy + pad, cx - pad, cy + pad,
                 -uv, -uv, uv, uv, rgba, 1.0f, 0.0f, g_pg.white_tex);
#else
    (void)cx; (void)cy; (void)rgba;
#endif
}

void pg_circle_stroke(float cx, float cy, float r, float lw, uint32_t rgba) {
    ensure_init_default(640, 480);
    if (r <= 0.0f) return;
#ifndef PG_HEADLESS_ONLY
    float t = lw > 0.5f ? lw : 0.5f;
    float outer = r + t * 0.5f;
    float inner = (r - t * 0.5f) / outer;
    if (inner < 0.0f) inner = 0.0f;
    float pad = outer + 1.0f, uv = pad / outer;
    push_quad_gl(cx - pad, cy - pad, cx + pad, cy - pad, cx + pad, cy + pad, cx - pad, cy + pad,
                 -uv, -uv, uv, uv, rgba, 2.0f, inner, g_pg.white_tex);
#else
    (void)cx; (void)cy; (void)lw; (void)rgba;
#endif
}

void pg_line(float x0, float y0, float x1, float y1, float lw, uint32_t rgba) {
    ensure_init_default(640, 480);
    float dx = x1 - x0, dy = y1 - y0;
    float len = sqrtf(dx * dx + dy * dy);
    if (len < 1e-6f) return;
#ifndef PG_HEADLESS_ONLY
    float half = (lw > 0.5f ? lw : 0.5f) * 0.5f;
    float nx = (-dy / len) * half, ny = (dx / len) * half;
    push_quad_gl(x0 + nx, y0 + ny, x1 + nx, y1 + ny, x1 - nx, y1 - ny, x0 - nx, y0 - ny,
                 0, 0, 1, 1, rgba, 0, 0, g_pg.white_tex);
#else
    (void)lw; (void)rgba;
#endif
}

void pg_tri(float x0, float y0, float x1, float y1, float x2, float y2, uint32_t rgba) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    if (g_pg.headless) return;
    ensure_batch_gl(g_pg.white_tex, 3);
    float c[4]; unpack_rgba_f(rgba, c);
    float p0x, p0y, p1x, p1y, p2x, p2y;
    xf2d(x0, y0, &p0x, &p0y); xf2d(x1, y1, &p1x, &p1y); xf2d(x2, y2, &p2x, &p2y);
    push_v2d(p0x, p0y, 0, 0, c, 0, 0);
    push_v2d(p1x, p1y, 0, 0, c, 0, 0);
    push_v2d(p2x, p2y, 0, 0, c, 0, 0);
#else
    (void)x0; (void)y0; (void)x1; (void)y1; (void)x2; (void)y2; (void)rgba;
#endif
}

static float poly_cross2d(float ax, float ay, float bx, float by, float cx, float cy) {
    return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
}

void pg_poly(const float *xy, int32_t count, uint32_t rgba, float stroke_w) {
    ensure_init_default(640, 480);
    if (!xy || count < 2 || count > PG_MAX_POLY_VERTS) return;
    if (stroke_w > 0.0f) {
        for (int32_t i = 0; i < count; i++) {
            int32_t j = (i + 1) % count;
            pg_line(xy[i * 2], xy[i * 2 + 1], xy[j * 2], xy[j * 2 + 1], stroke_w, rgba);
        }
        return;
    }
    if (count < 3) return;
    if (count <= 2048) {
        int32_t *idx = (int32_t *)malloc((size_t)count * sizeof(int32_t));
        int32_t *tris = (int32_t *)malloc((size_t)(count - 2) * 3u * sizeof(int32_t));
        if (idx && tris) {
            float area2 = 0.0f;
            for (int32_t i = 0; i < count; i++) {
                int32_t j = (i + 1) % count;
                area2 += xy[i * 2] * xy[j * 2 + 1] - xy[j * 2] * xy[i * 2 + 1];
            }
            for (int32_t i = 0; i < count; i++) idx[i] = area2 >= 0.0f ? i : (count - 1 - i);
            int32_t m = count, tcount = 0, guard = count * count;
            while (m > 3 && guard-- > 0) {
                int clipped = 0;
                for (int32_t i = 0; i < m; i++) {
                    int32_t i0 = idx[(i + m - 1) % m], i1 = idx[i], i2 = idx[(i + 1) % m];
                    float ax = xy[i0 * 2], ay = xy[i0 * 2 + 1];
                    float bx = xy[i1 * 2], by = xy[i1 * 2 + 1];
                    float cx = xy[i2 * 2], cy = xy[i2 * 2 + 1];
                    if (poly_cross2d(ax, ay, bx, by, cx, cy) <= 1e-6f) continue;
                    int contains = 0;
                    for (int32_t k = 0; k < m; k++) {
                        int32_t ik = idx[k];
                        if (ik == i0 || ik == i1 || ik == i2) continue;
                        float px = xy[ik * 2], py = xy[ik * 2 + 1];
                        if (poly_cross2d(ax, ay, bx, by, px, py) >= 0.0f &&
                            poly_cross2d(bx, by, cx, cy, px, py) >= 0.0f &&
                            poly_cross2d(cx, cy, ax, ay, px, py) >= 0.0f) {
                            contains = 1;
                            break;
                        }
                    }
                    if (!contains) {
                        tris[tcount++] = i0; tris[tcount++] = i1; tris[tcount++] = i2;
                        memmove(&idx[i], &idx[i + 1], (size_t)(m - i - 1) * sizeof(int32_t));
                        m--;
                        clipped = 1;
                        break;
                    }
                }
                if (!clipped) break;
            }
            if (m == 3) {
                tris[tcount++] = idx[0]; tris[tcount++] = idx[1]; tris[tcount++] = idx[2];
                for (int32_t t = 0; t + 2 < tcount; t += 3) {
                    int32_t a = tris[t], b = tris[t + 1], c = tris[t + 2];
                    pg_tri(xy[a * 2], xy[a * 2 + 1], xy[b * 2], xy[b * 2 + 1], xy[c * 2], xy[c * 2 + 1], rgba);
                }
                free(idx);
                free(tris);
                return;
            }
        }
        free(idx);
        free(tris);
    }
    for (int32_t i = 1; i + 1 < count; i++) {
        pg_tri(xy[0], xy[1], xy[i * 2], xy[i * 2 + 1], xy[(i + 1) * 2], xy[(i + 1) * 2 + 1], rgba);
    }
}

void pg_quads_2d(const PgVert2D *verts, int32_t vert_count, int32_t tex) {
    ensure_init_default(640, 480);
    if (!verts || vert_count < 4) return;
#ifndef PG_HEADLESS_ONLY
    if (g_pg.headless) return;
    PgTexSlot *ts = tex ? find_tex(tex) : NULL;
    GLuint glt = ts ? ts->gl_tex : g_pg.white_tex;
    for (int32_t q = 0; q + 3 < vert_count; q += 4) {
        ensure_batch_gl(glt, 6);
        int idx[6] = {0, 1, 2, 0, 2, 3};
        for (int k = 0; k < 6; k++) {
            const PgVert2D *v = &verts[q + idx[k]];
            float px, py, c[4];
            xf2d(v->x, v->y, &px, &py);
            unpack_rgba_f(v->color, c);
            push_v2d(px, py, v->u, ts && ts->owned_by_target ? 1.0f - v->v : v->v, c, 0, 0);
        }
    }
#else
    (void)tex;
#endif
}

void pg_sprite(int32_t tex, float sx, float sy, float sw, float sh,
               float dx, float dy, float dw, float dh, uint32_t tint_rgba) {
    ensure_init_default(640, 480);
    PgTexSlot *ts = find_tex(tex);
    if (!ts || ts->w <= 0 || ts->h <= 0) return;
#ifndef PG_HEADLESS_ONLY
    float u0 = sx / (float)ts->w, u1 = (sx + sw) / (float)ts->w;
    float v0 = sy / (float)ts->h, v1 = (sy + sh) / (float)ts->h;
    if (ts->owned_by_target) { v0 = 1.0f - v0; v1 = 1.0f - v1; }
    push_quad_gl(dx, dy, dx + dw, dy, dx + dw, dy + dh, dx, dy + dh, u0, v0, u1, v1, tint_rgba, 0, 0, ts->gl_tex);
#else
    (void)sx; (void)sy; (void)sw; (void)sh; (void)dx; (void)dy; (void)dw; (void)dh; (void)tint_rgba;
#endif
}

void pg_text(float x, float y, float size, uint32_t rgba, const char *utf8) {
    ensure_init_default(640, 480);
    if (!utf8 || !utf8[0]) return;
#ifndef PG_HEADLESS_ONLY
    if (g_pg.headless) return;
    float scale = (size > 6.0f ? size : 6.0f) / 7.0f;
    float cw = 5.0f * scale, ch = 7.0f * scale, adv = 6.0f * scale;
    float cx = x;
    for (const unsigned char *p = (const unsigned char *)utf8; *p; p++) {
        if ((*p & 0xC0u) == 0x80u) continue;
        int code = (*p >= 32 && *p <= 126) ? (*p - 32) : ('?' - 32);
        float u0 = (float)(code * 6) / (float)(96 * 6);
        float u1 = (float)(code * 6 + 5) / (float)(96 * 6);
        push_quad_gl(cx, y, cx + cw, y, cx + cw, y + ch, cx, y + ch, u0, 0.0f, u1, 7.0f / 8.0f, rgba, 0, 0, g_pg.font_tex);
        cx += adv;
    }
#else
    (void)x; (void)y; (void)size; (void)rgba;
#endif
}

void pg_3d_begin(const float *view_mat4, const float *proj_mat4) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    g_pg.in_3d = 1;
    copy_mat4_or_id(g_pg.view, view_mat4);
    copy_mat4_or_id(g_pg.proj, proj_mat4);
}

void pg_3d_end(void) {
    if (!g_pg.initialized) return;
    g_pg.in_3d = 0;
#ifndef PG_HEADLESS_ONLY
    if (gl_ready()) {
        glDisable(GL_DEPTH_TEST);
        glDisable(GL_CULL_FACE);
        glPolygonMode(GL_FRONT_AND_BACK, GL_FILL);
    }
#endif
}

void pg_3d_clear_depth(void) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    if (gl_ready()) { flush_2d_gl(); glDepthMask(GL_TRUE); glClear(GL_DEPTH_BUFFER_BIT); }
#endif
}

void pg_3d_state(uint32_t flags) { ensure_init_default(640, 480); g_pg.state_3d = flags; }
void pg_3d_ambient(float r, float g, float b) { ensure_init_default(640, 480); g_pg.ambient[0] = r; g_pg.ambient[1] = g; g_pg.ambient[2] = b; }

void pg_3d_light(int32_t slot, int32_t type, float x, float y, float z, float r, float g, float b, float intensity) {
    ensure_init_default(640, 480);
    if (slot < 0 || slot >= 4) return;
    g_pg.lights[slot].type = type;
    g_pg.lights[slot].pos[0] = x; g_pg.lights[slot].pos[1] = y; g_pg.lights[slot].pos[2] = z;
    g_pg.lights[slot].color[0] = r; g_pg.lights[slot].color[1] = g; g_pg.lights[slot].color[2] = b;
    g_pg.lights[slot].intensity = intensity;
}

void pg_3d_material(uint32_t base_rgba, float specular, float shininess, int32_t tex) {
    ensure_init_default(640, 480);
    unpack_rgba_f(base_rgba, g_pg.mat_color);
    g_pg.mat_spec = specular;
    g_pg.mat_shininess = shininess;
    g_pg.mat_tex = tex;
}

int32_t pg_mesh_create(const PgVert3D *verts, int32_t vert_count, const uint32_t *indices, int32_t index_count, int32_t usage) {
    ensure_init_default(640, 480);
    if (!verts || vert_count <= 0 || vert_count > PG_MAX_MESH_VERTS ||
        index_count < 0 || index_count > PG_MAX_MESH_INDICES) return 0;
    for (int i = 0; i < PG_MAX_MESHES; i++) {
        if (!g_pg.meshes[i].used) {
            int id = alloc_id();
            if (!id) return 0;
            PgMeshSlot *m = &g_pg.meshes[i];
            memset(m, 0, sizeof(*m));
            m->used = 1;
            m->id = id;
            m->vcount = vert_count;
            m->icount = (indices && index_count > 0) ? index_count : 0;
#ifndef PG_HEADLESS_ONLY
            if (!g_pg.headless) {
                uint8_t *sw = swizzle_verts3d(verts, vert_count);
                if (!sw) { memset(m, 0, sizeof(*m)); return 0; }
                GLenum gl_use = usage ? GL_DYNAMIC_DRAW : GL_STATIC_DRAW;
                glGenVertexArrays(1, &m->vao);
                glGenBuffers(1, &m->vbo);
                glBindVertexArray(m->vao);
                glBindBuffer(GL_ARRAY_BUFFER, m->vbo);
                glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)((size_t)vert_count * 36u), sw, gl_use);
                bind_vert3d_attribs();
                free(sw);
                if (m->icount > 0) {
                    glGenBuffers(1, &m->ibo);
                    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, m->ibo);
                    glBufferData(GL_ELEMENT_ARRAY_BUFFER, (GLsizeiptr)((size_t)m->icount * 4u), indices, gl_use);
                }
                glBindVertexArray(0);
            }
#else
            (void)usage;
#endif
            return m->id;
        }
    }
    return 0;
}

void pg_mesh_update(int32_t mesh, const PgVert3D *verts, int32_t vert_count, const uint32_t *indices, int32_t index_count) {
    PgMeshSlot *m = find_mesh(mesh);
    if (!m || !verts || vert_count <= 0 || vert_count > PG_MAX_MESH_VERTS ||
        index_count < 0 || index_count > PG_MAX_MESH_INDICES) return;
    int new_icount = (indices && index_count > 0) ? index_count : 0;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        uint8_t *sw = swizzle_verts3d(verts, vert_count);
        if (!sw) return;
        glBindVertexArray(m->vao);
        glBindBuffer(GL_ARRAY_BUFFER, m->vbo);
        glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)((size_t)vert_count * 36u), sw, GL_DYNAMIC_DRAW);
        free(sw);
        if (new_icount > 0) {
            if (!m->ibo) glGenBuffers(1, &m->ibo);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, m->ibo);
            glBufferData(GL_ELEMENT_ARRAY_BUFFER, (GLsizeiptr)((size_t)new_icount * 4u), indices, GL_DYNAMIC_DRAW);
        } else if (m->ibo) {
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
            glDeleteBuffers(1, &m->ibo);
            m->ibo = 0;
        }
        glBindVertexArray(0);
    }
#endif
    m->vcount = vert_count;
    m->icount = new_icount;
}

void pg_mesh_destroy(int32_t mesh) {
    PgMeshSlot *m = find_mesh(mesh);
    if (!m) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        if (m->vao) glDeleteVertexArrays(1, &m->vao);
        if (m->vbo) glDeleteBuffers(1, &m->vbo);
        if (m->ibo) glDeleteBuffers(1, &m->ibo);
    }
#endif
    memset(m, 0, sizeof(*m));
}

void pg_draw_mesh(int32_t mesh, const float *model_mat4, int32_t prim) {
    PgMeshSlot *m = find_mesh(mesh);
    if (!m) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        flush_2d_gl();
        float model[16]; copy_mat4_or_id(model, model_mat4);
        apply_3d_state_gl();
        bind_3d_pipeline_gl(model);
        glBindVertexArray(m->vao);
        if (m->icount > 0 && m->ibo) glDrawElements(gl_prim_mode(prim), m->icount, GL_UNSIGNED_INT, NULL);
        else glDrawArrays(gl_prim_mode(prim), 0, m->vcount);
        glBindVertexArray(0);
    }
#else
    (void)model_mat4; (void)prim;
#endif
}

void pg_draw_verts_3d(const PgVert3D *verts, int32_t vert_count, const float *model_mat4, int32_t prim) {
    ensure_init_default(640, 480);
    if (!verts || vert_count <= 0 || vert_count > PG_MAX_MESH_VERTS) return;
#ifndef PG_HEADLESS_ONLY
    if (gl_ready()) {
        flush_2d_gl();
        uint8_t *sw = swizzle_verts3d(verts, vert_count);
        if (!sw) return;
        float model[16]; copy_mat4_or_id(model, model_mat4);
        apply_3d_state_gl();
        bind_3d_pipeline_gl(model);
        glBindVertexArray(g_pg.vao_imm3d);
        glBindBuffer(GL_ARRAY_BUFFER, g_pg.vbo_imm3d);
        glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)((size_t)vert_count * 36u), sw, GL_STREAM_DRAW);
        free(sw);
        glDrawArrays(gl_prim_mode(prim), 0, vert_count);
        glBindVertexArray(0);
    }
#else
    (void)model_mat4; (void)prim;
#endif
}

int32_t pg_shader_create(const char *vert_glsl, const char *frag_glsl) {
    ensure_init_default(640, 480);
    if (!frag_glsl) return 0;
    for (int i = 0; i < PG_MAX_SHADERS; i++) {
        if (!g_pg.shaders[i].used) {
            int id = alloc_id();
            if (!id) return 0;
            PgShaderSlot *s = &g_pg.shaders[i];
            memset(s, 0, sizeof(*s));
            s->used = 1;
            s->id = id;
#ifndef PG_HEADLESS_ONLY
            if (!g_pg.headless) s->prog = compile_gl_program(vert_glsl, frag_glsl);
#else
            (void)vert_glsl;
#endif
            return s->id;
        }
    }
    return 0;
}

void pg_shader_use(int32_t shader) {
    if (!g_pg.initialized) return;
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    if (shader == 0 || find_shader(shader)) g_pg.active_shader = shader;
}

void pg_shader_destroy(int32_t shader) {
    PgShaderSlot *s = find_shader(shader);
    if (!s) return;
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless && s->prog) glDeleteProgram(s->prog);
#endif
    if (g_pg.active_shader == shader) g_pg.active_shader = 0;
    memset(s, 0, sizeof(*s));
}

void pg_draw_fullscreen(void) {
    ensure_init_default(640, 480);
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless && g_pg.active_shader) {
        PgShaderSlot *s = find_shader(g_pg.active_shader);
        if (!s || !s->prog) return;
        flush_2d_gl();
        glDisable(GL_DEPTH_TEST);
        glDisable(GL_CULL_FACE);
        glPolygonMode(GL_FRONT_AND_BACK, GL_FILL);
        apply_blend_2d_gl();
        apply_scissor_gl();
        glViewport(0, 0, g_pg.vp_w, g_pg.vp_h);
        float id[16]; identity_mat4(id);
        bind_3d_pipeline_gl(id);
        glBindVertexArray(g_pg.vao_fs);
        glDrawArrays(GL_TRIANGLES, 0, 3);
        glBindVertexArray(0);
    }
#endif
}

static PgUniform *find_or_alloc_uniform(PgShaderSlot *s, const char *name) {
    for (int i = 0; i < PG_MAX_UNIFORMS; i++) {
        if (s->uniforms[i].used && strcmp(s->uniforms[i].name, name) == 0) return &s->uniforms[i];
    }
    for (int i = 0; i < PG_MAX_UNIFORMS; i++) {
        if (!s->uniforms[i].used) {
            s->uniforms[i].used = 1;
            snprintf(s->uniforms[i].name, sizeof(s->uniforms[i].name), "%s", name);
            return &s->uniforms[i];
        }
    }
    return NULL;
}

void pg_uniform_f(int32_t shader, const char *name, const float *vals, int32_t count) {
    PgShaderSlot *s = find_shader(shader);
    if (!s || !name || !name[0] || !vals) return;
    if (!(count == 1 || count == 2 || count == 3 || count == 4 || count == 16)) return;
    PgUniform *u = find_or_alloc_uniform(s, name);
    if (!u) return;
    u->kind = 1;
    u->count = count;
    memcpy(u->fvals, vals, sizeof(float) * (size_t)count);
}

void pg_uniform_i(int32_t shader, const char *name, int32_t val) {
    PgShaderSlot *s = find_shader(shader);
    if (!s || !name || !name[0]) return;
    PgUniform *u = find_or_alloc_uniform(s, name);
    if (!u) return;
    u->kind = 2;
    u->ival = val;
}

void pg_uniform_tex(int32_t shader, const char *name, int32_t slot, int32_t tex) {
    PgShaderSlot *s = find_shader(shader);
    if (!s || !name || !name[0] || slot < 0 || slot >= 8) return;
    PgUniform *u = find_or_alloc_uniform(s, name);
    if (!u) return;
    u->kind = 3;
    u->slot = slot;
    u->tex_id = tex;
}

int32_t pg_target_create(int32_t w, int32_t h, int32_t has_depth) {
    ensure_init_default(640, 480);
    if (w <= 0 || h <= 0 || w > PG_MAX_CANVAS_DIM || h > PG_MAX_CANVAS_DIM) return 0;
    PgTexSlot *ts = NULL;
    for (int i = 0; i < PG_MAX_TEXTURES; i++) if (!g_pg.textures[i].used) { ts = &g_pg.textures[i]; break; }
    PgTargetSlot *tgt = NULL;
    for (int i = 0; i < PG_MAX_TARGETS; i++) if (!g_pg.targets[i].used) { tgt = &g_pg.targets[i]; break; }
    if (!ts || !tgt) return 0;

    int tid = alloc_id();
    int tex_id = tid ? alloc_id() : 0;
    if (!tid || !tex_id) return 0;
    memset(ts, 0, sizeof(*ts));
    memset(tgt, 0, sizeof(*tgt));
    tgt->used = 1; tgt->id = tid; tgt->w = w; tgt->h = h;
    ts->used = 1; ts->id = tex_id; ts->w = w; ts->h = h; ts->owned_by_target = 1;
    tgt->tex_id = ts->id;

#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        flush_2d_gl();
        glGenTextures(1, &ts->gl_tex);
        glBindTexture(GL_TEXTURE_2D, ts->gl_tex);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
        glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
        glGenFramebuffers(1, &tgt->fbo);
        glBindFramebuffer(GL_FRAMEBUFFER, tgt->fbo);
        glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, ts->gl_tex, 0);
        if (has_depth) {
            glGenRenderbuffers(1, &tgt->rbo);
            glBindRenderbuffer(GL_RENDERBUFFER, tgt->rbo);
            glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT16, w, h);
            glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, tgt->rbo);
        }
        GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
        PgTargetSlot *cur = g_pg.active_target ? find_target(g_pg.active_target) : NULL;
        glBindFramebuffer(GL_FRAMEBUFFER, cur ? cur->fbo : 0);
        if (status != GL_FRAMEBUFFER_COMPLETE) {
            glDeleteFramebuffers(1, &tgt->fbo);
            if (tgt->rbo) glDeleteRenderbuffers(1, &tgt->rbo);
            glDeleteTextures(1, &ts->gl_tex);
            memset(ts, 0, sizeof(*ts));
            memset(tgt, 0, sizeof(*tgt));
            return 0;
        }
    }
#else
    (void)has_depth;
#endif
    return tgt->id;
}

void pg_target_bind(int32_t target) {
    if (!g_pg.initialized) return;
#ifndef PG_HEADLESS_ONLY
    flush_2d_gl();
#endif
    if (target == 0) {
        g_pg.active_target = 0;
        g_pg.vp_w = g_pg.width; g_pg.vp_h = g_pg.height;
#ifndef PG_HEADLESS_ONLY
        if (gl_ready()) { glBindFramebuffer(GL_FRAMEBUFFER, 0); glViewport(0, 0, g_pg.vp_w, g_pg.vp_h); }
#endif
        return;
    }
    PgTargetSlot *t = find_target(target);
    if (!t) return;
    g_pg.active_target = target;
    g_pg.vp_w = t->w; g_pg.vp_h = t->h;
#ifndef PG_HEADLESS_ONLY
    if (gl_ready()) { glBindFramebuffer(GL_FRAMEBUFFER, t->fbo); glViewport(0, 0, g_pg.vp_w, g_pg.vp_h); }
#endif
}

int32_t pg_target_tex(int32_t target) {
    PgTargetSlot *t = find_target(target);
    return t ? t->tex_id : 0;
}

void pg_target_destroy(int32_t target) {
    PgTargetSlot *t = find_target(target);
    if (!t) return;
    if (g_pg.active_target == target) pg_target_bind(0);
    PgTexSlot *ts = find_tex(t->tex_id);
#ifndef PG_HEADLESS_ONLY
    if (!g_pg.headless) {
        if (t->fbo) glDeleteFramebuffers(1, &t->fbo);
        if (t->rbo) glDeleteRenderbuffers(1, &t->rbo);
        if (ts && ts->gl_tex) glDeleteTextures(1, &ts->gl_tex);
    }
#endif
    if (ts) memset(ts, 0, sizeof(*ts));
    memset(t, 0, sizeof(*t));
}
