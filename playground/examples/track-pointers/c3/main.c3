// A slice allocated with the bundled std::core::mem, read after it is
// freed.
module use_after_free;
import std::io;

fn int main()
{
    int[] buf = mem::alloc_array(int, 4);
    buf[0] = 42;
    io::printfn("before free: buf[0] = %d", buf[0]);
    mem::free(buf.ptr);

    // With --track-pointers, the SSA interpreter stops here:
    io::printfn("after free:  buf[0] = %d", buf[0]);
    return 0;
}
