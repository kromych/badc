module packet_filter;

const uint FAST = 1;
const uint STRICT_ALIGN = 2;
const uint TRACE = 4;
const uint SLOW_CRC = 8;
const uint TAG_A = 16;
const uint TAG_B = 32;

struct FilterConfig
{
    uint poly, mix_rounds, tag_mask, lane_shift, threshold;
}

const FilterConfig DEFAULT_CFG = { 0xEDB88320u, 16, 0x00FF00FFu, 5, 0x10000000 };
uint[32768] stream;

fn uint derive_mix_key(FilterConfig* cfg)
{
    uint acc = 0x811C9DC5u ^ cfg.tag_mask;
    for (uint r = 0; r < cfg.mix_rounds; r++)
    {
        acc ^= (r + 1u) * 0x9E3779B1u;
        for (int b = 0; b < 8; b++) acc = (acc >> 1) ^ (cfg.poly & -(acc & 1u));
    }
    return acc;
}

fn uint derive_class_mask(FilterConfig* cfg)
{
    uint m = cfg.tag_mask;
    uint s = cfg.lane_shift;
    for (int i = 0; i < 4; i++)
    {
        m ^= (m << s) | (m >> (32u - s));
        m += 0x10203040u;
    }
    return m;
}

fn uint slow_crc_word(uint x, uint poly)
{
    for (int b = 0; b < 32; b++) x = (x >> 1) ^ (poly & -(x & 1u));
    return x;
}

fn ulong process_stream(uint* words, usz len, FilterConfig* cfg, uint flags, usz stride,
                        ulong hash, ulong* hits_out)
{
    if (stride == 0 || (stride & 3u) != 0) return 0;
    uint mix_key = derive_mix_key(cfg);
    uint class_mask = derive_class_mask(cfg);
    uint shift = cfg.lane_shift;
    uint threshold = cfg.threshold;
    ulong hits = 0;

    for (usz i = 0; i + 4 <= len; i += stride)
    {
        uint w0 = words[i];
        uint w1 = words[i + 1];
        uint w2 = words[i + 2];
        uint w3 = words[i + 3];
        if ((flags & TRACE) != 0) hash ^= i * 0x9E3779B97F4A7C15UL;
        if ((stride & 3u) != 0) w0 ^= w3;
        uint lane;
        if ((flags & SLOW_CRC) != 0 || (flags & FAST) == 0)
        {
            lane = slow_crc_word(w0 ^ w1, cfg.poly) ^ slow_crc_word(w2 ^ w3, cfg.poly);
        }
        else
        {
            uint a = (w0 ^ mix_key) + (w1 >> shift);
            uint b = (w2 + mix_key) ^ (w3 << shift);
            lane = (a ^ b) * 0x27D4EB2Du;
        }
        if ((flags & TAG_A) != 0) { lane ^= class_mask; }
        else { lane += class_mask; }
        if ((lane & class_mask) > threshold) hits++;
        hash = (hash ^ lane) * 0x100000001B3UL;
    }
    *hits_out = hits;
    return hash;
}

fn double bench(int reps) @export("bench")
{
    uint seed = 0x13579BDFu;
    foreach (&word : stream)
    {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        *word = seed;
    }
    ulong total_hash = 0xCBF29CE484222325UL;
    ulong total_hits = 0;
    for (int r = 0; r < reps; r++)
    {
        ulong ha, hb;
        ulong hash = process_stream(&stream[0], stream.len, &DEFAULT_CFG, FAST | STRICT_ALIGN | TAG_A,
                                    4, total_hash, &ha);
        total_hash = process_stream(&stream[0], stream.len, &DEFAULT_CFG, FAST | STRICT_ALIGN | TAG_B,
                                    8, hash, &hb);
        total_hits += ha + hb;
    }
    if (total_hash != 0xeb87c314c51d8025UL || total_hits != 24252000) return -1.0;
    return (double)(uint)total_hash + (double)total_hits;
}
