// A module importing another: math_utils.c3 defines the functions and the
// call counter.
module main;
import std::io;
import math_utils;

fn int main()
{
    io::printfn("gcd(84, 30)   = %d", math_utils::gcd(84, 30));
    io::printfn("pow(2, 16)    = %d", math_utils::ipow(2, 16));
    io::printfn("calls so far  = %d", math_utils::calls);
    return 0;
}
