// Links C3 with cross-platform assembly (fast.S) into one native binary.
// Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build.
module main;
import std::io;

extern fn long add_scaled(long base, long index);

fn int main()
{
    for (long i = 0; i < 5; i++)
    {
        io::printfn("add_scaled(100, %d) = %d", i, add_scaled(100, i));
    }
    return 0;
}
