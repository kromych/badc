module hash;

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
