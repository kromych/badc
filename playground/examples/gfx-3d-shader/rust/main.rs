//! A scene drawn by a fragment shader, which follows a ray for each pixel up to
//! the surface that a distance function describes. The program is in shader.glsl,
//! which `include_str!` makes a part of this one.

use playground::{self as pg, Color, Shader};

const FRAGMENT: &str = include_str!("shader.glsl");

fn main() {
    pg::init(640, 480, "GLSL 3D Raymarching Shader (Rust)");
    let shader = Shader::new(None, FRAGMENT);

    while pg::frame() {
        let twist = pg::slider("twist", "Twist", -2.5..=2.5, 0.9, 0.05);
        let glow = pg::slider("glow", "Glow", 0.0..=2.5, 0.9, 0.05);
        let palette = pg::select("pal", "Palette", &["Iridescent", "Sunset", "Neon"], 0);

        pg::clear(Color::rgb(10, 14, 22));
        if let Some(shader) = &shader {
            shader.set("u_twist", &[twist]);
            shader.set("u_glow", &[glow]);
            shader.set_int("u_palette", palette as i32);
            shader.with(pg::draw_fullscreen);
        }

        let title = format!("GLSL ES 3.00 SDF Raymarcher (Rust) | twist={twist:.2} glow={glow:.2}");
        pg::rect(10.0, 10.0, 470.0, 24.0, Color::rgba(10, 14, 22, 185));
        pg::text(18.0, 15.0, 13.0, Color::rgb(235, 240, 250), &title);
    }
}
