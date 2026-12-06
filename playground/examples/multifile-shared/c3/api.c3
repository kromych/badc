// A shared library built from two modules: api imports hash, and each
// exports a function under the name @export gives it.
module api;
import hash;

fn uint checksum_tagged(uint tag, char* data, usz len) @export("checksum_tagged")
{
    return (tag * 2654435761) ^ hash::fnv1a_32(data, len);
}
