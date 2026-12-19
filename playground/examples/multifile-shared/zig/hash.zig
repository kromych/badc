pub export fn fnv1a_32(data: [*]const u8, len: usize) u32 {
    var h: u32 = 2166136261;
    var i: usize = 0;
    while (i < len) : (i += 1) {
        h ^= data[i];
        h *%= 16777619;
    }
    return h;
}
