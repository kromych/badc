const fast = 0x01;
const strict_align = 0x02;
const trace = 0x04;
const slow_crc = 0x08;
const tag_a = 0x10;
const tag_b = 0x20;

const FilterConfig = struct {
    poly: u32 = 0xedb88320,
    mix_rounds: u32 = 16,
    tag_mask: u32 = 0x00ff00ff,
    lane_shift: u5 = 5,
    threshold: u32 = 0x10000000,
};

const default_cfg: FilterConfig = .{};
var stream: [32768]u32 = undefined;
var seed: u32 = 0x13579bdf;

fn deriveMixKey(cfg: *const FilterConfig) u32 {
    var acc = 0x811c9dc5 ^ cfg.tag_mask;
    var r: u32 = 0;
    while (r < cfg.mix_rounds) : (r += 1) {
        acc ^= (r + 1) *% 0x9e3779b1;
        for (0..8) |_| {
            const mask = 0 -% (acc & 1);
            acc = (acc >> 1) ^ (cfg.poly & mask);
        }
    }
    return acc;
}

fn deriveClassMask(cfg: *const FilterConfig) u32 {
    var m = cfg.tag_mask;
    const s = cfg.lane_shift;
    for (0..4) |_| {
        m ^= (m << s) | (m >> (0 -% s));
        m +%= 0x10203040;
    }
    return m;
}

fn slowCrcWord(word: u32, poly: u32) u32 {
    var x = word;
    for (0..32) |_| {
        const mask = 0 -% (x & 1);
        x = (x >> 1) ^ (poly & mask);
    }
    return x;
}

fn processStream(words: []const u32, cfg: *const FilterConfig, flags: u32, stride: usize, initial: u64, hits_out: *u64) u64 {
    if (stride == 0 or stride & 3 != 0) return 0;
    const mix_key = deriveMixKey(cfg);
    const class_mask = deriveClassMask(cfg);
    const shift = cfg.lane_shift;
    var hash = initial;
    var hits: u64 = 0;
    var i: usize = 0;
    while (i + 4 <= words.len) : (i += stride) {
        var w0 = words[i];
        const w1 = words[i + 1];
        const w2 = words[i + 2];
        const w3 = words[i + 3];
        if (flags & trace != 0) hash ^= @as(u64, i) *% 0x9e3779b97f4a7c15;
        if (stride & 3 != 0) w0 ^= w3;
        var lane: u32 = undefined;
        if (flags & slow_crc != 0 or flags & fast == 0) {
            lane = slowCrcWord(w0 ^ w1, cfg.poly) ^ slowCrcWord(w2 ^ w3, cfg.poly);
        } else {
            const a = (w0 ^ mix_key) +% (w1 >> shift);
            const b = (w2 +% mix_key) ^ (w3 << shift);
            lane = (a ^ b) *% 0x27d4eb2d;
        }
        if (flags & tag_a != 0) {
            lane ^= class_mask;
        } else {
            lane +%= class_mask;
        }
        if ((lane & class_mask) > cfg.threshold) hits += 1;
        hash = (hash ^ lane) *% 0x100000001b3;
    }
    hits_out.* = hits;
    return hash;
}

export fn bench(reps: c_int) f64 {
    var state = @as(*volatile u32, &seed).*;
    for (&stream) |*word| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        word.* = state;
    }
    var hash: u64 = 0xcbf29ce484222325;
    var hits: u64 = 0;
    var r: i32 = 0;
    while (r < reps) : (r += 1) {
        var ha: u64 = 0;
        var hb: u64 = 0;
        hash = processStream(&stream, &default_cfg, fast | strict_align | tag_a, 4, hash, &ha);
        hash = processStream(&stream, &default_cfg, fast | strict_align | tag_b, 8, hash, &hb);
        hits += ha + hb;
    }
    if (hash != 0xeb87c314c51d8025 or hits != 24252000) return -1;
    return @floatFromInt((hash & 0xffffffff) + hits);
}
