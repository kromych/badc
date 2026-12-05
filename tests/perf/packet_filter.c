// Streaming packet-filter and checksum kernel for the perf table.
//
// Exercises interprocedural constant propagation (IPSCCP), KnownBits and
// Range tracking across multiple call sites, const-aggregate reads, and
// opportunistic CTFE of pure parameter-derivation helpers without allowing
// the timed computation to fold into a single compile-time constant.
//
// A runtime-seeded buffer of 32-bit packet words is scanned REPS times by
// two call sites to `process_stream` with distinct `flags` and `stride`
// values:
//   * `cfg` is the same `static const struct FilterConfig` at both sites,
//     so its fields fold as const data and pure helpers derived from `cfg`
//     (`derive_mix_key`, `derive_class_mask`) fold at compile time.
//   * `flags` differs between the two sites (FLAG_TAG_A vs FLAG_TAG_B),
//     so it is not a single scalar constant, but its known-1 bits
//     (FLAG_FAST, FLAG_STRICT_ALIGN) and known-0 bits (FLAG_TRACE,
//     FLAG_SLOW_CRC) eliminate the trace and slow-path branches.
//   * `stride` differs between the two sites (4 vs 8), so it is not a
//     single scalar constant, but its low two bits are known zero and its
//     range is [4, 8], eliminating zero-stride and unaligned-tail guards.
//
// The runtime buffer is seeded through a `volatile` read so no compiler
// can constant-fold the stream or the final digest. Both specialized
// passes are checked against an unspecialized reference pass.

#include <stdint.h>
#include <stdio.h>
#include "bench_clock.h"

#define N_WORDS 32768
#define REPS 4000

#define FLAG_FAST         0x01u
#define FLAG_STRICT_ALIGN 0x02u
#define FLAG_TRACE        0x04u
#define FLAG_SLOW_CRC     0x08u
#define FLAG_TAG_A        0x10u
#define FLAG_TAG_B        0x20u

struct FilterConfig {
    uint32_t poly;
    uint32_t mix_rounds;
    uint32_t tag_mask;
    uint32_t lane_shift;
    uint32_t threshold;
};

static const struct FilterConfig DEFAULT_CFG = {
    0xEDB88320u,
    16u,
    0x00FF00FFu,
    5u,
    0x10000000u,
};

static uint32_t stream[N_WORDS];

// Pure helper: derives a 32-bit mixing constant from the polynomial and
// round count in `cfg` via bit-serial CRC steps.
static uint32_t derive_mix_key(const struct FilterConfig *cfg)
{
    uint32_t acc = 0x811C9DC5u ^ cfg->tag_mask;
    uint32_t poly = cfg->poly;
    uint32_t rounds = cfg->mix_rounds;
    for (uint32_t r = 0; r < rounds; r++) {
        acc ^= (r + 1u) * 0x9E3779B1u;
        for (int b = 0; b < 8; b++) {
            uint32_t mask = (uint32_t)-(int32_t)(acc & 1u);
            acc = (acc >> 1) ^ (poly & mask);
        }
    }
    return acc;
}

// Pure helper: derives the classification mask from `cfg`.
static uint32_t derive_class_mask(const struct FilterConfig *cfg)
{
    uint32_t m = cfg->tag_mask;
    uint32_t s = cfg->lane_shift;
    for (uint32_t i = 0; i < 4; i++) {
        m ^= (m << s) | (m >> (32u - s));
        m += 0x10203040u;
    }
    return m;
}

// Slow bit-serial CRC path, only reachable when FLAG_SLOW_CRC is set.
static uint32_t slow_crc_word(uint32_t x, uint32_t poly)
{
    for (int b = 0; b < 32; b++) {
        uint32_t mask = (uint32_t)-(int32_t)(x & 1u);
        x = (x >> 1) ^ (poly & mask);
    }
    return x;
}

static uint64_t process_stream(const uint32_t *words, size_t n_words,
                               const struct FilterConfig *cfg,
                               uint32_t flags, size_t stride,
                               uint64_t init_hash,
                               uint64_t *hits_out)
{
    if (stride == 0 || (stride & 3u) != 0) {
        return 0;
    }

    uint32_t mix_key = derive_mix_key(cfg);
    uint32_t class_mask = derive_class_mask(cfg);
    uint32_t shift = cfg->lane_shift;
    uint32_t threshold = cfg->threshold;

    uint64_t hash = init_hash;
    uint64_t hits = 0;

    for (size_t i = 0; i + 4 <= n_words; i += stride) {
        uint32_t w0 = words[i];
        uint32_t w1 = words[i + 1];
        uint32_t w2 = words[i + 2];
        uint32_t w3 = words[i + 3];

        if ((flags & FLAG_TRACE) != 0) {
            hash ^= (uint64_t)i * 0x9E3779B97F4A7C15ULL;
        }

        if ((stride & 3u) != 0) {
            w0 ^= w3;
        }

        uint32_t lane;
        if ((flags & FLAG_SLOW_CRC) != 0 || (flags & FLAG_FAST) == 0) {
            lane = slow_crc_word(w0 ^ w1, cfg->poly) ^ slow_crc_word(w2 ^ w3, cfg->poly);
        } else {
            uint32_t a = (w0 ^ mix_key) + (w1 >> shift);
            uint32_t b = (w2 + mix_key) ^ (w3 << shift);
            lane = (a ^ b) * 0x27D4EB2Du;
        }

        if ((flags & FLAG_TAG_A) != 0) {
            lane ^= class_mask;
        } else {
            lane += class_mask;
        }

        if ((lane & class_mask) > threshold) {
            hits++;
        }
        hash = (hash ^ (uint64_t)lane) * 0x100000001B3ULL;
    }

    *hits_out = hits;
    return hash;
}

static void fill_stream(uint32_t seed)
{
    uint32_t s = seed;
    for (size_t i = 0; i < N_WORDS; i++) {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        stream[i] = s;
    }
}

int main(void)
{
    volatile uint32_t seed = 0x13579BDFu;
    fill_stream(seed);

    // Reference check using volatile-masked flags/stride through a separate
    // loop that cannot be specialized away.
    volatile uint32_t ref_flags_a = FLAG_FAST | FLAG_STRICT_ALIGN | FLAG_TAG_A;
    volatile uint32_t ref_flags_b = FLAG_FAST | FLAG_STRICT_ALIGN | FLAG_TAG_B;
    volatile size_t ref_stride_a = 4;
    volatile size_t ref_stride_b = 8;
    uint32_t ref_mix = derive_mix_key(&DEFAULT_CFG);
    uint32_t ref_mask = derive_class_mask(&DEFAULT_CFG);

    uint64_t ref_hash = 0xCBF29CE484222325ULL;
    uint64_t ref_hits = 0;
    for (int pass = 0; pass < 2; pass++) {
        uint32_t fl = pass == 0 ? ref_flags_a : ref_flags_b;
        size_t st = pass == 0 ? ref_stride_a : ref_stride_b;
        uint64_t h = ref_hash;
        uint64_t hits = 0;
        for (size_t i = 0; i + 4 <= N_WORDS; i += st) {
            uint32_t a = (stream[i] ^ ref_mix) + (stream[i + 1] >> DEFAULT_CFG.lane_shift);
            uint32_t b = (stream[i + 2] + ref_mix) ^ (stream[i + 3] << DEFAULT_CFG.lane_shift);
            uint32_t lane = (a ^ b) * 0x27D4EB2Du;
            if ((fl & FLAG_TAG_A) != 0) {
                lane ^= ref_mask;
            } else {
                lane += ref_mask;
            }
            if ((lane & ref_mask) > DEFAULT_CFG.threshold) {
                hits++;
            }
            h = (h ^ (uint64_t)lane) * 0x100000001B3ULL;
        }
        ref_hash = h;
        ref_hits += hits;
    }

    double t0 = bench_ms();
    uint64_t total_hash = 0xCBF29CE484222325ULL;
    uint64_t first_hash = 0;
    uint64_t total_hits = 0;
    for (int r = 0; r < REPS; r++) {
        uint64_t ha = 0, hb = 0;
        uint64_t da = process_stream(stream, N_WORDS, &DEFAULT_CFG,
                                     FLAG_FAST | FLAG_STRICT_ALIGN | FLAG_TAG_A,
                                     4, total_hash, &ha);
        uint64_t db = process_stream(stream, N_WORDS, &DEFAULT_CFG,
                                     FLAG_FAST | FLAG_STRICT_ALIGN | FLAG_TAG_B,
                                     8, da, &hb);
        if (r == 0) {
            first_hash = db;
        }
        total_hash = db;
        total_hits += ha + hb;
    }
    double t1 = bench_ms();

    printf("packet_filter %d words x %d reps hash=%016llx hits=%llu in %.2f ms\n",
           N_WORDS, REPS, (unsigned long long)total_hash,
           (unsigned long long)total_hits, t1 - t0);

    uint64_t expect_hits = (uint64_t)REPS * ref_hits;
    if (first_hash != ref_hash || total_hits != expect_hits || total_hits == 0) {
        printf("WRONG: first_hash=%016llx (expect %016llx) hits=%llu (expect %llu)\n",
               (unsigned long long)first_hash, (unsigned long long)ref_hash,
               (unsigned long long)total_hits, (unsigned long long)expect_hits);
        return 1;
    }
    return 0;
}
