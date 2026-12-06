// Linux x86-64 Shared Library (.so): @export names the symbols the library
// exports.
module shared_lib;

fn long add_i64(long a, long b) @export("add_i64") => a + b;

fn uint fnv1a_32(char* data, usz len) @export("fnv1a_32")
{
    uint h = 2166136261;
    for (usz i = 0; i < len; i++)
    {
        h ^= data[i];
        h *= 16777619;
    }
    return h;
}
