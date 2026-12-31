//! Flocking: each boid follows the mean direction and place of the boids that it
//! sees, and keeps away from those that are too near.

use playground::{self as pg, Color, Colormap};
use std::f32::consts::TAU;

const WIDTH: f32 = 640.0;
const HEIGHT: f32 = 480.0;
const COUNT: usize = 80;

/// Pseudo-random numbers from 0 to 1, by xorshift.
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

#[derive(Clone)]
struct Boid {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

struct Rules {
    separation: f32,
    cohesion: f32,
    max_speed: f32,
}

impl Boid {
    fn random(random: &mut Random) -> Self {
        let (vy, vx) = (random.next() * TAU).sin_cos();
        Self {
            x: 40.0 + random.next() * (WIDTH - 80.0),
            y: 40.0 + random.next() * (HEIGHT - 80.0),
            vx: vx * 110.0,
            vy: vy * 110.0,
        }
    }

    /// Changes the velocity by what the boid sees of the flock.
    fn steer(&mut self, flock: &[Boid], rules: &Rules, dt: f32) {
        let mut away = (0.0, 0.0);
        let mut mean = Boid { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0 };
        let mut count = 0.0;
        for other in flock {
            let (dx, dy) = (other.x - self.x, other.y - self.y);
            let d2 = dx * dx + dy * dy;
            if !(1.0..2600.0).contains(&d2) {
                continue;
            }
            if d2 < 480.0 {
                away.0 -= dx / d2.sqrt();
                away.1 -= dy / d2.sqrt();
            }
            mean.x += other.x;
            mean.y += other.y;
            mean.vx += other.vx;
            mean.vy += other.vy;
            count += 1.0;
        }
        if count > 0.0 {
            let force = |velocity: f32, own: f32, place: f32, at: f32, away: f32| {
                (velocity / count - own) * 1.4
                    + (place / count - at) * 0.9 * rules.cohesion
                    + away * 55.0 * rules.separation
            };
            self.vx += force(mean.vx, self.vx, mean.x, self.x, away.0) * dt;
            self.vy += force(mean.vy, self.vy, mean.y, self.y, away.1) * dt;
        }
        let speed = self.vx.hypot(self.vy);
        if speed > rules.max_speed {
            self.vx *= rules.max_speed / speed;
            self.vy *= rules.max_speed / speed;
        }
    }

    /// Moves on; what leaves the canvas comes back on the other side.
    fn fly(&mut self, dt: f32) {
        self.x = (self.x + self.vx * dt).rem_euclid(WIDTH);
        self.y = (self.y + self.vy * dt).rem_euclid(HEIGHT);
    }

    fn draw(&self, color: Color) {
        let speed = self.vx.hypot(self.vy).max(0.001);
        let (c, s) = (self.vx / speed, self.vy / speed);
        let corner = |ahead: f32, aside: f32| {
            [self.x + c * ahead - s * aside, self.y + s * ahead + c * aside]
        };
        pg::triangle([corner(9.0, 0.0), corner(-6.0, 4.5), corner(-6.0, -4.5)], color);
    }
}

fn main() {
    pg::init(WIDTH as i32, HEIGHT as i32, "2D Flocking Boids (Rust)");
    let mut random = Random(2_463_534_242);
    let mut scatter = || -> Vec<Boid> { (0..COUNT).map(|_| Boid::random(&mut random)).collect() };
    let mut flock = scatter();

    while pg::frame() {
        let rules = Rules {
            separation: pg::slider("sep", "Separation", 0.0..=3.0, 1.4, 0.1),
            cohesion: pg::slider("coh", "Cohesion", 0.0..=3.0, 1.0, 0.1),
            max_speed: pg::slider("spd", "Max Speed", 60.0..=260.0, 155.0, 5.0),
        };
        if pg::button("scatter", "Scatter") {
            flock = scatter();
        }
        let dt = Some(pg::dt()).filter(|dt| (0.001..0.05).contains(dt)).unwrap_or(1.0 / 60.0);

        let before = flock.clone();
        for boid in &mut flock {
            boid.steer(&before, &rules, dt);
            boid.fly(dt);
        }

        pg::clear(Color::rgb(11, 15, 24));
        for (i, boid) in flock.iter().enumerate() {
            boid.draw(Colormap::Turbo.color(i as f32 / COUNT as f32));
        }
        pg::rect(10.0, 10.0, 340.0, 24.0, Color::rgba(10, 14, 22, 195));
        let title = "2D Boids (Rust) | tune sliders below";
        pg::text(18.0, 15.0, 13.0, Color::rgb(235, 240, 250), title);
    }
}
