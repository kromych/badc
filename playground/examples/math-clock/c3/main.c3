// Sums sin(x) cos(x) + exp(-x) + sqrt(x) over x = 0.01 .. 2.00 with the
// bundled std::math and times the loop. The bundled library has no erf and
// no clock, so they are the C library's.
module mathclock;
import std::io, std::math;

struct Timespec
{
    long sec;
    long nsec;
}

extern fn double erf(double x);
extern fn int clock_gettime(int id, Timespec* ts);

// Linux's and the Windows C library's number for the clock.
const int CLOCK_MONOTONIC = 1;

fn double now_ms()
{
    Timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return 0;
    return ts.sec * 1000.0 + ts.nsec / 1e6;
}

fn int main()
{
    double t0 = now_ms();
    double sum = 0;
    for (int i = 1; i <= 200; i++)
    {
        double x = i * 0.01;
        sum += math::sin(x) * math::cos(x) + math::exp(-x) + math::sqrt(x);
    }
    double t1 = now_ms();
    io::printfn("sum = %.9f (erf(1.0) = %.9f)", sum, erf(1.0));
    io::printfn("elapsed: %.2f ms", t1 - t0);
    return 0;
}
