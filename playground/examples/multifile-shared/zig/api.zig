// A shared library built from two modules: api.zig imports hash.zig, and
// each exports a C ABI function with `export fn`.
const hash = @import("hash.zig");

pub export fn checksum_tagged(tag: u32, data: [*]const u8, len: usize) u32 {
    return (tag *% 2654435761) ^ hash.fnv1a_32(data, len);
}
