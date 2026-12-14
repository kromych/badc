const pg = @import("playground");

const FRAG_SRC: [*:0]const u8 =
    \\#version 300 es
    \\precision highp float;
    \\in vec2 v_uv;
    \\uniform float u_time;
    \\uniform vec2 u_resolution;
    \\uniform vec4 u_mouse;
    \\uniform float u_twist;
    \\uniform float u_glow;
    \\uniform int u_palette;
    \\out vec4 outColor;
    \\mat2 rot(float a){ float c=cos(a), s=sin(a); return mat2(c,-s,s,c); }
    \\float map(vec3 p){
    \\  p.xz *= rot(u_time * 0.45 + u_mouse.x * 0.004);
    \\  p.xy *= rot(u_time * 0.25 + u_twist * p.z * 0.35);
    \\  vec2 q = vec2(length(p.xz) - 1.15, p.y);
    \\  float torus = length(q) - 0.34;
    \\  float sphere = length(p) - (0.62 + 0.14 * sin(u_time * 2.0));
    \\  float h = clamp(0.5 + 0.5 * (sphere - torus) / 0.45, 0.0, 1.0);
    \\  return mix(sphere, torus, h) - 0.45 * h * (1.0 - h);
    \\}
    \\vec3 calcNormal(vec3 p){
    \\  vec2 e = vec2(0.0015, 0.0);
    \\  return normalize(vec3(map(p+e.xyy)-map(p-e.xyy), map(p+e.yxy)-map(p-e.yxy), map(p+e.yyx)-map(p-e.yyx)));
    \\}
    \\vec3 pal(float t){
    \\  if (u_palette == 1) return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.0, 0.12, 0.25)));
    \\  if (u_palette == 2) return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.5, 0.2, 0.25)));
    \\  return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.0, 0.33, 0.67)));
    \\}
    \\void main(){
    \\  vec2 uv = (v_uv * u_resolution - 0.5 * u_resolution) / u_resolution.y;
    \\  vec3 ro = vec3(0.0, 0.15, 3.1);
    \\  vec3 rd = normalize(vec3(uv, -1.55));
    \\  float t = 0.0, glow = 0.0;
    \\  bool hit = false;
    \\  for(int i = 0; i < 72; i++){
    \\    vec3 p = ro + rd * t;
    \\    float d = map(p);
    \\    glow += exp(-abs(d) * 9.0) * 0.018;
    \\    if(d < 0.0015){ hit = true; break; }
    \\    if(t > 12.0) break;
    \\    t += d;
    \\  }
    \\  vec3 col = mix(vec3(0.04, 0.06, 0.11), vec3(0.09, 0.13, 0.22), v_uv.y);
    \\  if(hit){
    \\    vec3 p = ro + rd * t;
    \\    vec3 n = calcNormal(p);
    \\    vec3 l = normalize(vec3(0.6, 0.8, 0.7));
    \\    float diff = max(dot(n, l), 0.0);
    \\    float spec = pow(max(dot(reflect(-l, n), -rd), 0.0), 28.0);
    \\    float fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);
    \\    vec3 base = pal(0.25 * p.y + 0.15 * u_time + 0.35 * fres);
    \\    col = base * (0.18 + 0.85 * diff) + vec3(0.95) * (0.45 * spec) + pal(0.6) * (0.35 * fres);
    \\  }
    \\  col += pal(0.45 + 0.08 * u_time) * (glow * u_glow);
    \\  outColor = vec4(pow(clamp(col, 0.0, 1.0), vec3(0.9)), 1.0);
    \\}
;

pub fn main() void {
    _ = pg.init(640, 480, "GLSL 3D Raymarching Shader (Zig)");
    const sh = pg.pg_shader_create(null, FRAG_SRC);

    while (pg.frame()) {
        var twist = [1]f32{pg.pg_slider_f("twist", "Twist", -2.5, 2.5, 0.9, 0.05)};
        var glow = [1]f32{pg.pg_slider_f("glow", "Glow", 0.0, 2.5, 0.9, 0.05)};
        const pal = pg.pg_select("pal", "Palette", "Iridescent,Sunset,Neon", 0);

        pg.clear(pg.rgb(10, 14, 22));
        pg.pg_uniform_f(sh, "u_twist", &twist, 1);
        pg.pg_uniform_f(sh, "u_glow", &glow, 1);
        pg.pg_uniform_i(sh, "u_palette", pal);
        pg.pg_shader_use(sh);
        pg.pg_draw_fullscreen();
        pg.pg_shader_use(0);

        pg.rect(10.0, 10.0, 380.0, 24.0, pg.rgba(10, 14, 22, 185));
        pg.text(18.0, 15.0, 13.0, pg.rgb(235, 240, 250), "GLSL ES 3.00 SDF Raymarcher (Zig)");
    }
    pg.pg_shader_destroy(sh);
}
