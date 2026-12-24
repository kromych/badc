// Linux x86-64 Shared Library (.so): `export fn` names the symbols the
// library exports with the C ABI.
pub export fn add_i64(a: i64, b: i64) i64 {
    return a + b;
}

pub export fn fnv1a_32(data: [*]const u8, len: usize) u32 {
    var h: u32 = 2166136261;
    var i: usize = 0;
    while (i < len) : (i += 1) {
        h ^= data[i];
        h *%= 16777619;
    }
    return h;
}
