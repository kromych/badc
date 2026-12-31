//! The wave equation in two dimensions, solved with finite differences. A click
//! on the canvas drops a stone.

use playground::{self as pg, Color, Colormap, Filter, Rect};
use std::collections::VecDeque;

const WIDTH: usize = 128;
const HEIGHT: usize = 96;
const CANVAS: Rect = Rect::new(0.0, 0.0, 640.0, 480.0);

type Field = Vec<[f32; WIDTH]>;

struct Wave {
    before: Field,
    now: Field,
}

impl Wave {
    fn new() -> Self {
        let field = vec![[0.0; WIDTH]; HEIGHT];
        let mut wave = Self { before: field.clone(), now: field };
        wave.drop_stone(WIDTH / 3, HEIGHT / 2, 1.35);
        wave.drop_stone(2 * WIDTH / 3, HEIGHT / 2, -1.35);
        wave
    }

    fn drop_stone(&mut self, x: usize, y: usize, height: f32) {
        let around = |at: usize, end: usize| at.saturating_sub(6).max(2)..(at + 7).min(end - 2);
        for row in around(y, HEIGHT) {
            for column in around(x, WIDTH) {
                let (dx, dy) = (column as f32 - x as f32, row as f32 - y as f32);
                let h = height * (-(dx * dx + dy * dy) / 7.5).exp();
                self.now[row][column] += h;
                self.before[row][column] += 0.92 * h;
            }
        }
    }

    /// One step in time. The edges stay at rest. Returns the energy.
    fn step(&mut self, speed: f32, damping: f32) -> f32 {
        let mut energy = 0.0;
        let c2 = speed * speed;
        for y in 1..HEIGHT - 1 {
            let [above, row, below] = [y - 1, y, y + 1].map(|y| &self.now[y]);
            let next = &mut self.before[y];
            for x in 1..WIDTH - 1 {
                let u = row[x];
                let laplacian = row[x - 1] + row[x + 1] + above[x] + below[x] - 4.0 * u;
                let v = (2.0 * u - next[x] + c2 * laplacian) * damping;
                energy += (v - u) * (v - u) + 0.25 * v * v;
                next[x] = v;
            }
        }
        std::mem::swap(&mut self.before, &mut self.now);
        energy
    }

    fn pixels(&self, colors: Colormap) -> Vec<[u8; 4]> {
        let cells = self.now.iter().flatten();
        cells.map(|h| colors.color(0.5 + 0.75 * h).pixel()).collect()
    }
}

/// Draws the values from left to right.
fn plot(values: &VecDeque<f32>, area: Rect) {
    let max = values.iter().copied().fold(1.0, f32::max);
    let step = area.w / values.capacity().max(2) as f32;
    let point = |(i, value): (usize, &f32)| {
        [area.x + i as f32 * step, area.y + area.h * (1.0 - value / max)]
    };
    let points: Vec<_> = values.iter().enumerate().map(point).collect();
    let (dark, light) = (Color::rgba(10, 14, 22, 210), Color::rgb(220, 230, 245));
    pg::rect(area.x - 10.0, area.y - 22.0, area.w + 20.0, area.h + 32.0, dark);
    pg::text(area.x, area.y - 18.0, 11.0, light, &format!("Energy, up to {max:.1}"));
    pg::path(&points, 2.0, Color::rgb(90, 220, 255));
}

fn main() {
    pg::init(CANVAS.w as i32, CANVAS.h as i32, "2D Wave Equation PDE (Rust)");
    let mut wave = Wave::new();
    let mut energies = VecDeque::with_capacity(128);

    let mut frame = 0;
    while pg::frame() {
        let speed = pg::slider("speed", "Wave c", 0.10..=0.65, 0.44, 0.01);
        let damping = pg::slider("damp", "Damping", 0.960..=0.999, 0.992, 0.001);
        let chosen = pg::select("cmap", "Colormap", &Colormap::NAMES, Colormap::Coolwarm as usize);
        let has_plot = pg::checkbox("plot", "Energy Plot", true);
        if pg::button("drop", "Drop Wave") {
            wave.drop_stone(20 + frame * 37 % (WIDTH - 40), 18 + frame * 53 % (HEIGHT - 36), 1.4);
        }
        if pg::button("reset", "Reset") {
            wave = Wave::new();
            energies.clear();
        }
        let mouse = pg::mouse();
        if mouse.is_down() {
            let x = mouse.x / CANVAS.w * WIDTH as f32;
            let y = mouse.y / CANVAS.h * HEIGHT as f32;
            wave.drop_stone(x as usize, y as usize, 0.85);
        }

        wave.step(speed, damping);
        let energy = wave.step(speed, damping);
        if energies.len() == energies.capacity() {
            energies.pop_front();
        }
        energies.push_back(energy);

        let pixels = wave.pixels(Colormap::ALL[chosen]);
        pg::blit(&pixels, WIDTH as i32, HEIGHT as i32, CANVAS, Filter::Linear);
        if has_plot {
            plot(&energies, Rect::new(24.0, 362.0, 224.0, 88.0));
        }
        pg::rect(10.0, 10.0, 380.0, 24.0, Color::rgba(10, 14, 22, 190));
        let title = format!("2D Wave PDE (Rust) | click for ripples | E={energy:.1}");
        pg::text(18.0, 15.0, 13.0, Color::rgb(235, 240, 250), &title);
        frame += 1;
    }
}
