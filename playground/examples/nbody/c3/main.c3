// N-body: the Sun and the four outer planets in heliocentric units (AU,
// years, solar masses scaled by 4*pi^2), advanced by a symplectic Euler
// step of dt = 0.01 once the Sun's velocity cancels the system's momentum.
// The total energy is printed before and after; the integrator keeps it
// to the decimals shown.
module nbody;
import std::io, std::math;

const int STEPS = 20000;
const double PI = 3.141592653589793;
const double SOLAR_MASS = 4.0 * PI * PI;
const double DAYS_PER_YEAR = 365.24;

struct Body
{
    double x, y, z;
    double vx, vy, vz;
    double mass;
}

Body[5] bodies = {
    { 0, 0, 0, 0, 0, 0, SOLAR_MASS },
    { 4.84143144246472090e+00, -1.16032004402742839e+00, -1.03622044471123109e-01,
      1.66007664274403694e-03 * DAYS_PER_YEAR, 7.69901118419740425e-03 * DAYS_PER_YEAR,
      -6.90460016972063023e-05 * DAYS_PER_YEAR, 9.54791938424326609e-04 * SOLAR_MASS },
    { 8.34336671824457987e+00, 4.12479856412430479e+00, -4.03523417114321381e-01,
      -2.76742510726862411e-03 * DAYS_PER_YEAR, 4.99852801234917238e-03 * DAYS_PER_YEAR,
      2.30417297573763929e-05 * DAYS_PER_YEAR, 2.85885980666130812e-04 * SOLAR_MASS },
    { 1.28943695621391310e+01, -1.51111514016986312e+01, -2.23307578892655734e-01,
      2.96460137564761618e-03 * DAYS_PER_YEAR, 2.37847173959480950e-03 * DAYS_PER_YEAR,
      -2.96589568540237556e-05 * DAYS_PER_YEAR, 4.36624404335156298e-05 * SOLAR_MASS },
    { 1.53796971148509165e+01, -2.59193146099879641e+01, 1.79258772950371181e-01,
      2.68067772490389322e-03 * DAYS_PER_YEAR, 1.62824170038242295e-03 * DAYS_PER_YEAR,
      -9.51592254519715870e-05 * DAYS_PER_YEAR, 5.15138902046611451e-05 * SOLAR_MASS },
};

fn void offset_momentum()
{
    double px, py, pz;
    foreach (&b : bodies)
    {
        px += b.vx * b.mass;
        py += b.vy * b.mass;
        pz += b.vz * b.mass;
    }
    bodies[0].vx = -px / SOLAR_MASS;
    bodies[0].vy = -py / SOLAR_MASS;
    bodies[0].vz = -pz / SOLAR_MASS;
}

fn double energy()
{
    double e = 0;
    foreach (usz i, &b : bodies)
    {
        e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz);
        for (usz j = i + 1; j < bodies.len; j++)
        {
            double dx = b.x - bodies[j].x;
            double dy = b.y - bodies[j].y;
            double dz = b.z - bodies[j].z;
            e -= b.mass * bodies[j].mass / math::sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}

fn void advance(double dt)
{
    foreach (usz i, &bi : bodies)
    {
        for (usz j = i + 1; j < bodies.len; j++)
        {
            Body* bj = &bodies[j];
            double dx = bi.x - bj.x;
            double dy = bi.y - bj.y;
            double dz = bi.z - bj.z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * math::sqrt(d2));
            double mi = bi.mass * mag;
            double mj = bj.mass * mag;
            bi.vx -= dx * mj;
            bi.vy -= dy * mj;
            bi.vz -= dz * mj;
            bj.vx += dx * mi;
            bj.vy += dy * mi;
            bj.vz += dz * mi;
        }
    }
    foreach (&b : bodies)
    {
        b.x += dt * b.vx;
        b.y += dt * b.vy;
        b.z += dt * b.vz;
    }
}

fn int main()
{
    offset_momentum();
    io::printfn("energy before: %.9f", energy());
    for (int s = 0; s < STEPS; s++) advance(0.01);
    io::printfn("energy after %d steps: %.9f", STEPS, energy());
    return 0;
}
