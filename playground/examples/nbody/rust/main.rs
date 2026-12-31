//! N-body: the Sun and the four outer planets in heliocentric units (AU,
//! years, solar masses scaled by 4*pi^2), advanced by a symplectic Euler step
//! of 0.01 once the Sun's velocity cancels the momentum of the system. The
//! integrator keeps the total energy to the decimals shown.

use std::f64::consts::PI;

const STEPS: u32 = 20_000;
const SOLAR_MASS: f64 = 4.0 * PI * PI;
const DAYS_PER_YEAR: f64 = 365.24;

type Vector = [f64; 3];

fn difference(a: Vector, b: Vector) -> Vector {
    std::array::from_fn(|i| a[i] - b[i])
}

fn squared(v: Vector) -> f64 {
    v[0] * v[0] + v[1] * v[1] + v[2] * v[2]
}

struct Body {
    position: Vector,
    velocity: Vector,
    mass: f64,
}

impl Body {
    /// A planet with its velocity per day, and its mass as a part of the Sun's.
    fn planet(position: Vector, velocity: Vector, mass: f64) -> Self {
        Self {
            position,
            velocity: velocity.map(|v| v * DAYS_PER_YEAR),
            mass: mass * SOLAR_MASS,
        }
    }

    fn kinetic_energy(&self) -> f64 {
        0.5 * self.mass * squared(self.velocity)
    }
}

struct System {
    bodies: [Body; 5],
}

impl System {
    fn new(planets: [Body; 4]) -> Self {
        let mut momentum = [0.0; 3];
        for planet in &planets {
            for (sum, v) in momentum.iter_mut().zip(planet.velocity) {
                *sum += v * planet.mass;
            }
        }
        let sun = Body {
            position: [0.0; 3],
            velocity: momentum.map(|p| -p / SOLAR_MASS),
            mass: SOLAR_MASS,
        };
        let [a, b, c, d] = planets;
        Self { bodies: [sun, a, b, c, d] }
    }

    fn energy(&self) -> f64 {
        let mut energy = 0.0;
        let mut rest = &self.bodies[..];
        while let [body, others @ ..] = rest {
            energy += body.kinetic_energy();
            for other in others {
                let distance = squared(difference(body.position, other.position)).sqrt();
                energy -= body.mass * other.mass / distance;
            }
            rest = others;
        }
        energy
    }

    fn advance(&mut self, dt: f64) {
        let mut rest = &mut self.bodies[..];
        while let [body, others @ ..] = rest {
            for other in &mut *others {
                let d = difference(body.position, other.position);
                let d2 = squared(d);
                let magnitude = dt / (d2 * d2.sqrt());
                let (own, its) = (body.mass * magnitude, other.mass * magnitude);
                for i in 0..3 {
                    body.velocity[i] -= d[i] * its;
                    other.velocity[i] += d[i] * own;
                }
            }
            rest = others;
        }
        for body in &mut self.bodies {
            for (x, v) in body.position.iter_mut().zip(body.velocity) {
                *x += dt * v;
            }
        }
    }
}

fn main() {
    let jupiter = Body::planet(
        [4.84143144246472090e+00, -1.16032004402742839e+00, -1.03622044471123109e-01],
        [1.66007664274403694e-03, 7.69901118419740425e-03, -6.90460016972063023e-05],
        9.54791938424326609e-04,
    );
    let saturn = Body::planet(
        [8.34336671824457987e+00, 4.12479856412430479e+00, -4.03523417114321381e-01],
        [-2.76742510726862411e-03, 4.99852801234917238e-03, 2.30417297573763929e-05],
        2.85885980666130812e-04,
    );
    let uranus = Body::planet(
        [1.28943695621391310e+01, -1.51111514016986312e+01, -2.23307578892655734e-01],
        [2.96460137564761618e-03, 2.37847173959480950e-03, -2.96589568540237556e-05],
        4.36624404335156298e-05,
    );
    let neptune = Body::planet(
        [1.53796971148509165e+01, -2.59193146099879641e+01, 1.79258772950371181e-01],
        [2.68067772490389322e-03, 1.62824170038242295e-03, -9.51592254519715870e-05],
        5.15138902046611451e-05,
    );
    let mut system = System::new([jupiter, saturn, uranus, neptune]);
    println!("energy before: {:.9}", system.energy());
    for _ in 0..STEPS {
        system.advance(0.01);
    }
    println!("energy after {STEPS} steps: {:.9}", system.energy());
}
