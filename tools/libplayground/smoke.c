/* Native parity smoke test for libplayground covering Tier 1, Tier 2,
   Tier 3A, Tier 3B, interactive controls, colormaps, and plotting helpers. */
#include <playground.h>
#include <assert.h>
#include <stdio.h>

int main(void) {
    /* Pre-init calls that reset state must be safe no-ops without an active GL context. */
    pg_3d_end();
    pg_shader_use(0);
    pg_target_bind(0);

    assert(pg_init(320, 240, "libplayground smoke") == 1);
    assert(pg_width() == 320);
    assert(pg_height() == 240);
    assert((pg_caps() & (PG_CAP_2D | PG_CAP_CONTROLS)) == (PG_CAP_2D | PG_CAP_CONTROLS));

    uint32_t px[16];
    for (int i = 0; i < 16; i++) px[i] = pg_colormap_pixel((float)i / 15.0f, PG_CMAP_VIRIDIS);
    int32_t tex = pg_tex_create(4, 4, PG_PIXFMT_RGBA8, PG_FILTER_LINEAR, px);
    assert(tex > 0);
    pg_tex_update(tex, 0, 0, 2, 2, PG_PIXFMT_RGBA8, px);

    PgVert3D tri[3] = {
        {0, 0, 0, 0, 0, 1, 0, 0, PG_RGB(255, 80, 80)},
        {1, 0, 0, 0, 0, 1, 1, 0, PG_RGB(80, 255, 80)},
        {0, 1, 0, 0, 0, 1, 0, 1, PG_RGB(80, 80, 255)},
    };
    uint32_t idx[3] = {0, 1, 2};
    int32_t mesh = pg_mesh_create(tri, 3, idx, 3, PG_USAGE_DYNAMIC);
    assert(mesh > 0);

    int32_t rt = pg_target_create(64, 64, 1);
    assert(rt > 0);
    int32_t rtex = pg_target_tex(rt);
    assert(rtex > 0);
    pg_tex_destroy(rtex); /* owned by target -> must be ignored */
    assert(pg_target_tex(rt) == rtex);

    int32_t sh = pg_shader_create(
        NULL,
        "#version 300 es\nprecision highp float;\nin vec2 v_uv;\n"
        "uniform float u_k;\nout vec4 outColor;\n"
        "void main(){ outColor = vec4(v_uv, u_k, 1.0); }\n");
    assert(sh > 0);

    float view[16], proj[16], model[16];
    pg_mat4_look_at(view, 0, 0, 3, 0, 0, 0, 0, 1, 0);
    pg_mat4_perspective(proj, 1.0f, 320.0f / 240.0f, 0.1f, 50.0f);
    pg_mat4_identity(model);

    float z = 0.0f;
    float nan_v = z / z;
    float safe_slider = pg_slider_f("nan", "NaN", nan_v, nan_v, nan_v, nan_v);
    assert(safe_slider == safe_slider);
    /* Degenerate projection/ortho must fall back cleanly without NaN */
    float deg_m[16];
    pg_mat4_perspective(deg_m, 1.0f, 0.0f, 0.1f, 50.0f);
    assert(deg_m[0] == 1.0f && deg_m[15] == 1.0f);
    pg_mat4_ortho(deg_m, 0.0f, 0.0f, 0.0f, 1.0f, -1.0f, 1.0f);
    assert(deg_m[0] == 1.0f && deg_m[15] == 1.0f);
    /* Concave polygon ear-clipping */
    float arrow[8] = { 0, 0, 30, 15, 0, 30, 10, 15 };
    pg_poly(arrow, 4, PG_RGB(200, 100, 50), 0.0f);
    /* Mesh update removing indices must succeed cleanly */
    pg_mesh_update(mesh, tri, 3, NULL, 0);
    pg_mesh_update(mesh, tri, 3, idx, 3);

    int frames = 0;
    while (pg_frame()) {
        float k = pg_slider_f("k", "K", 0.0f, 1.0f, 0.5f, 0.1f);
        int32_t n = pg_slider_i("n", "N", 1, 10, 4);
        int32_t chk = pg_checkbox("c", "Check", 1);
        int32_t sel = pg_select("s", "Sel", "A,B,C", 1);
        (void)pg_button("b", "Go");
        assert(k >= 0.0f && k <= 1.0f);
        assert(n == 4 && chk == 1 && sel == 1);

        pg_clear(PG_RGB(12, 16, 24));
        pg_blit(px, 4, 4);
        pg_save();
        pg_translate(10.0f, 10.0f);
        pg_rotate(0.1f);
        pg_scale(1.0f, 1.0f);
        pg_clip(0, 0, 300, 220);
        pg_rect(0, 0, 40, 20, PG_RGB(200, 80, 60));
        pg_rect_stroke(2, 2, 36, 16, 1.5f, PG_RGB(255, 255, 255));
        pg_circle(80, 50, 14, PG_RGB(60, 200, 140));
        pg_circle_stroke(80, 50, 18, 2.0f, PG_RGB(255, 220, 90));
        pg_line(0, 0, 50, 50, 2.0f, PG_RGB(255, 255, 255));
        pg_tri(10, 80, 40, 80, 25, 110, PG_RGB(100, 160, 255));
        pg_sprite(tex, 0, 0, 4, 4, 120, 20, 32, 32, PG_RGB(255, 255, 255));
        pg_text(8, 8, 12.0f, PG_RGB(255, 255, 255), "Native OK");
        pg_unclip();
        pg_restore();

        float ys[4] = {0.1f, 0.5f, 0.9f, 0.4f};
        pg_plot_axes(20, 130, 120, 70, 0, 3, 0, 1, "Plot", PG_RGBA(120,120,120,80), PG_RGB(200,200,200), PG_RGB(230,230,230));
        pg_plot_series(20, 130, 120, 70, NULL, ys, 4, 0, 3, 0, 1, 2.0f, PG_RGB(80, 220, 255));
        pg_plot_colorbar(290, 20, 12, 100, PG_CMAP_PLASMA, 0.0f, 1.0f, PG_RGB(230, 230, 230));

        pg_3d_begin(view, proj);
        pg_3d_state(PG_3D_DEPTH_TEST | PG_3D_DEPTH_WRITE | PG_3D_LIT);
        pg_3d_ambient(0.2f, 0.2f, 0.2f);
        pg_3d_light(0, PG_LIGHT_DIR, -1, -1, -1, 1, 1, 1, 1.0f);
        pg_3d_material(PG_RGB(255, 255, 255), 0.4f, 24.0f, tex);
        pg_draw_mesh(mesh, model, PG_PRIM_TRIS);
        pg_draw_verts_3d(tri, 3, model, PG_PRIM_TRIS);
        pg_3d_end();

        pg_target_bind(rt);
        pg_uniform_f(sh, "u_k", &k, 1);
        pg_shader_use(sh);
        pg_draw_fullscreen();
        pg_shader_use(0);
        pg_target_bind(0);
        frames++;
    }
    assert(frames == 4);

    pg_shader_destroy(sh);
    pg_target_destroy(rt);
    pg_mesh_destroy(mesh);
    pg_tex_destroy(tex);
    printf("libplayground smoke: %d frames ok\n", frames);
    return 0;
}
