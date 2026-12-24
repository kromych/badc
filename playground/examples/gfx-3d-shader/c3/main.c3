module shader3d;
import playground;

const char* FRAG_SRC =
    "#version 300 es\n"
    "precision highp float;\n"
    "in vec2 v_uv;\n"
    "uniform float u_time;\n"
    "uniform vec2 u_resolution;\n"
    "uniform vec4 u_mouse;\n"
    "uniform float u_twist;\n"
    "uniform float u_glow;\n"
    "uniform int u_palette;\n"
    "out vec4 outColor;\n"
    "mat2 rot(float a){ float c=cos(a), s=sin(a); return mat2(c,-s,s,c); }\n"
    "float map(vec3 p){\n"
    "  p.xz *= rot(u_time * 0.45 + u_mouse.x * 0.004);\n"
    "  p.xy *= rot(u_time * 0.25 + u_twist * p.z * 0.35);\n"
    "  vec2 q = vec2(length(p.xz) - 1.15, p.y);\n"
    "  float torus = length(q) - 0.34;\n"
    "  float sphere = length(p) - (0.62 + 0.14 * sin(u_time * 2.0));\n"
    "  float h = clamp(0.5 + 0.5 * (sphere - torus) / 0.45, 0.0, 1.0);\n"
    "  return mix(sphere, torus, h) - 0.45 * h * (1.0 - h);\n"
    "}\n"
    "vec3 calcNormal(vec3 p){\n"
    "  vec2 e = vec2(0.0015, 0.0);\n"
    "  return normalize(vec3(map(p+e.xyy)-map(p-e.xyy), map(p+e.yxy)-map(p-e.yxy), map(p+e.yyx)-map(p-e.yyx)));\n"
    "}\n"
    "vec3 pal(float t){\n"
    "  if (u_palette == 1) return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.0, 0.12, 0.25)));\n"
    "  if (u_palette == 2) return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.5, 0.2, 0.25)));\n"
    "  return 0.5 + 0.5 * cos(6.2831 * (t + vec3(0.0, 0.33, 0.67)));\n"
    "}\n"
    "void main(){\n"
    "  vec2 uv = (v_uv * u_resolution - 0.5 * u_resolution) / u_resolution.y;\n"
    "  vec3 ro = vec3(0.0, 0.15, 3.1);\n"
    "  vec3 rd = normalize(vec3(uv, -1.55));\n"
    "  float t = 0.0, glow = 0.0;\n"
    "  bool hit = false;\n"
    "  for(int i = 0; i < 72; i++){\n"
    "    vec3 p = ro + rd * t;\n"
    "    float d = map(p);\n"
    "    glow += exp(-abs(d) * 9.0) * 0.018;\n"
    "    if(d < 0.0015){ hit = true; break; }\n"
    "    if(t > 12.0) break;\n"
    "    t += d;\n"
    "  }\n"
    "  vec3 col = mix(vec3(0.04, 0.06, 0.11), vec3(0.09, 0.13, 0.22), v_uv.y);\n"
    "  if(hit){\n"
    "    vec3 p = ro + rd * t;\n"
    "    vec3 n = calcNormal(p);\n"
    "    vec3 l = normalize(vec3(0.6, 0.8, 0.7));\n"
    "    float diff = max(dot(n, l), 0.0);\n"
    "    float spec = pow(max(dot(reflect(-l, n), -rd), 0.0), 28.0);\n"
    "    float fres = pow(1.0 - max(dot(n, -rd), 0.0), 3.0);\n"
    "    vec3 base = pal(0.25 * p.y + 0.15 * u_time + 0.35 * fres);\n"
    "    col = base * (0.18 + 0.85 * diff) + vec3(0.95) * (0.45 * spec) + pal(0.6) * (0.35 * fres);\n"
    "  }\n"
    "  col += pal(0.45 + 0.08 * u_time) * (glow * u_glow);\n"
    "  outColor = vec4(pow(clamp(col, 0.0, 1.0), vec3(0.9)), 1.0);\n"
    "}\n";

fn int main() {
    playground::init(640, 480, "GLSL 3D Raymarching Shader (C3)");
    int sh = playground::shader_create(null, FRAG_SRC);

    while (playground::frame() != 0) {
        float twist = playground::slider_f("twist", "Twist", -2.5f, 2.5f, 0.9f, 0.05f);
        float glow = playground::slider_f("glow", "Glow", 0.0f, 2.5f, 0.9f, 0.05f);
        int pal = playground::select("pal", "Palette", "Iridescent,Sunset,Neon", 0);

        playground::clear(playground::rgb(10, 14, 22));
        playground::uniform_f(sh, "u_twist", &twist, 1);
        playground::uniform_f(sh, "u_glow", &glow, 1);
        playground::uniform_i(sh, "u_palette", pal);
        playground::shader_use(sh);
        playground::draw_fullscreen();
        playground::shader_use(0);

        playground::rect(10.0f, 10.0f, 380.0f, 24.0f, playground::rgba(10, 14, 22, 185));
        playground::text(18.0f, 15.0f, 13.0f, playground::rgb(235, 240, 250), "GLSL ES 3.00 SDF Raymarcher (C3)");
    }
    playground::shader_destroy(sh);
    return 0;
}
