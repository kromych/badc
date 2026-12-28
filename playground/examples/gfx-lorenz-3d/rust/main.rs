//! The Lorenz attractor: the path of a point through a chaotic system, by the
//! Runge-Kutta method of the fourth order. The color shows its speed.

use playground::{self as pg, Color, Colormap, Primitive, State, Vertex, mat4};
use std::collections::VecDeque;
use std::ops::{Add, Mul};

#[derive(Clone, Copy)]
struct Vector([f32; 3]);

impl Add for Vector {
    type Output = Vector;
    fn add(self, other: Vector) -> Vector {
        Vector(std::array::from_fn(|i| self.0[i] + other.0[i]))
    }
}
impl Mul<Vector> for f32 {
    type Output = Vector;
    fn mul(self, v: Vector) -> Vector {
        Vector(v.0.map(|x| self * x))
    }
}

struct Lorenz {
    sigma: f32,
    rho: f32,
    beta: f32,
}

impl Lorenz {
    fn velocity(&self, Vector([x, y, z]): Vector) -> Vector {
        Vector([self.sigma * (y - x), x * (self.rho - z) - y, x * y - self.beta * z])
    }
}

/// The last points of the path, each with its speed.
struct Path {
    at: Vector,
    points: VecDeque<(Vector, f32)>,
}

impl Path {
    const LENGTH: usize = 1800;

    fn new() -> Self {
        Self { at: Vector([0.1, 0.0, 0.0]), points: VecDeque::with_capacity(Self::LENGTH) }
    }

    fn step(&mut self, system: &Lorenz, dt: f32) {
        let k1 = system.velocity(self.at);
        let k2 = system.velocity(self.at + 0.5 * dt * k1);
        let k3 = system.velocity(self.at + 0.5 * dt * k2);
        let k4 = system.velocity(self.at + dt * k3);
        self.at = self.at + dt / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        if self.points.len() == Self::LENGTH {
            self.points.pop_front();
        }
        let speed = k1.0.iter().map(|v| v * v).sum::<f32>().sqrt();
        self.points.push_back((self.at, speed));
    }

    /// The two ends of each line from a point to the next one.
    fn lines(&self, colors: Colormap) -> Vec<Vertex> {
        let vertex = |(Vector([x, y, z]), speed): &(Vector, f32)| Vertex {
            at: [*x, z - 25.0, *y],
            normal: [0.0, 1.0, 0.0],
            color: colors.color(speed / 260.0),
            ..Vertex::default()
        };
        let ends = self.points.iter().zip(self.points.iter().skip(1));
        ends.flat_map(|(from, to)| [vertex(from), vertex(to)]).collect()
    }
}

struct Camera {
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Camera {
    fn eye(&self) -> [f32; 3] {
        let ((yaw_sin, yaw_cos), (sin, cos)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        [cos * yaw_cos, sin, cos * yaw_sin].map(|x| x * self.distance)
    }

    /// Dragging turns the view, and the wheel brings it nearer.
    fn follow_mouse(&mut self, turns: bool) {
        let motion = pg::mouse_delta();
        if pg::mouse().is_down() {
            self.yaw += motion.dx * 0.008;
            self.pitch = (self.pitch + motion.dy * 0.008).clamp(-1.45, 1.45);
        } else if turns {
            self.yaw += pg::dt() * 0.45;
        }
        self.distance = (self.distance - motion.wheel * 4.0).clamp(28.0, 140.0);
    }
}

fn axes() -> Vec<Vertex> {
    let colors = [Color::rgb(180, 60, 60), Color::rgb(60, 180, 90), Color::rgb(70, 120, 220)];
    let end = |axis: usize, x: f32| {
        let mut at = [0.0; 3];
        at[axis] = x;
        Vertex { at, normal: [0.0, 1.0, 0.0], color: colors[axis], ..Vertex::default() }
    };
    (0..3).flat_map(|axis| [end(axis, -28.0), end(axis, 28.0)]).collect()
}

fn main() {
    pg::init(640, 480, "3D Lorenz Strange Attractor (Rust)");
    let mut path = Path::new();
    for _ in 0..400 {
        path.step(&Lorenz { sigma: 10.0, rho: 28.0, beta: 8.0 / 3.0 }, 0.006);
    }
    let mut camera = Camera { yaw: 0.6, pitch: 0.35, distance: 78.0 };
    let projection = mat4::perspective(0.9, 640.0 / 480.0, 0.5, 400.0);
    let axes = axes();

    while pg::frame() {
        let system = Lorenz {
            sigma: pg::slider("sigma", "sigma", 4.0..=20.0, 10.0, 0.2),
            rho: pg::slider("rho", "rho", 10.0..=45.0, 28.0, 0.5),
            beta: pg::slider("beta", "beta", 0.5..=5.0, 2.67, 0.05),
        };
        let turns = pg::checkbox("orbit", "Auto-Orbit", true);
        let chosen = pg::select("cmap", "Palette", &Colormap::NAMES, Colormap::Turbo as usize);
        if pg::button("reset", "Reset") {
            path = Path::new();
        }
        camera.follow_mouse(turns);
        for _ in 0..8 {
            path.step(&system, 0.005);
        }

        pg::clear(Color::rgb(10, 13, 20));
        let view = mat4::look_at(camera.eye(), [0.0; 3], [0.0, 1.0, 0.0]);
        pg::scene(&view, &projection, || {
            pg::state(State::DEPTH_TEST | State::DEPTH_WRITE);
            pg::material(Color::WHITE, 0.0, 1.0, None);
            pg::draw(&axes, &mat4::IDENTITY, Primitive::Lines);
            let lines = path.lines(Colormap::ALL[chosen]);
            pg::draw(&lines, &mat4::IDENTITY, Primitive::Lines);
        });

        let Lorenz { sigma, rho, beta } = system;
        let title = format!("Lorenz 3D (Rust) | drag, scroll | s={sigma:.1} r={rho:.1} b={beta:.2}");
        pg::rect(10.0, 10.0, 430.0, 24.0, Color::rgba(10, 14, 22, 195));
        pg::text(18.0, 15.0, 13.0, Color::rgb(235, 240, 250), &title);
    }
}
