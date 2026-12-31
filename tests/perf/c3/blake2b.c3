module blake2b;

extern fn void* memcpy(void* dest, void* src, usz len);
const int SIZE = 65536;
char[SIZE] buf;

const ulong[8] IV = {
    0x6a09e667f3bcc908UL, 0xbb67ae8584caa73bUL, 0x3c6ef372fe94f82bUL, 0xa54ff53a5f1d36f1UL,
    0x510e527fade682d1UL, 0x9b05688c2b3e6c1fUL, 0x1f83d9abfb41bd6bUL, 0x5be0cd19137e2179UL,
};

const char[16][12] SIGMA = {
    {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
    {14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3},
    {11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4},
    {7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8},
    {9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13},
    {2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9},
    {12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11},
    {13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10},
    {6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5},
    {10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0},
    {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15},
    {14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3},
};

fn ulong rotr(ulong x, int n) => (x >> n) | (x << (64 - n));

fn void mix(ulong* v, int a, int b, int c, int d, ulong x, ulong y) @inline
{
    v[a] += v[b] + x;
    v[d] = rotr(v[d] ^ v[a], 32);
    v[c] += v[d];
    v[b] = rotr(v[b] ^ v[c], 24);
    v[a] += v[b] + y;
    v[d] = rotr(v[d] ^ v[a], 16);
    v[c] += v[d];
    v[b] = rotr(v[b] ^ v[c], 63);
}

fn void compress(ulong* h, char* block, ulong t, bool last)
{
    ulong[16] m, v;
    memcpy(&m[0], block, 128);
    for (int i = 0; i < 8; i++)
    {
        v[i] = h[i];
        v[i + 8] = IV[i];
    }
    v[12] ^= t;
    if (last) v[14] = ~v[14];
    for (int r = 0; r < 12; r++)
    {
        char* s = &SIGMA[r][0];
        mix(&v[0], 0, 4, 8, 12, m[s[0]], m[s[1]]);
        mix(&v[0], 1, 5, 9, 13, m[s[2]], m[s[3]]);
        mix(&v[0], 2, 6, 10, 14, m[s[4]], m[s[5]]);
        mix(&v[0], 3, 7, 11, 15, m[s[6]], m[s[7]]);
        mix(&v[0], 0, 5, 10, 15, m[s[8]], m[s[9]]);
        mix(&v[0], 1, 6, 11, 12, m[s[10]], m[s[11]]);
        mix(&v[0], 2, 7, 8, 13, m[s[12]], m[s[13]]);
        mix(&v[0], 3, 4, 9, 14, m[s[14]], m[s[15]]);
    }
    for (int i = 0; i < 8; i++) h[i] ^= v[i] ^ v[i + 8];
}

fn double bench(int reps) @export("bench")
{
    for (int i = 0; i < SIZE; i++) buf[i] = (char)(i * 131 + (i >> 9));
    char first = 0;
    for (int r = 0; r < reps; r++)
    {
        ulong[8] h = IV;
        h[0] ^= 0x01010040;
        for (usz i = 0; i < SIZE; i += 128)
        {
            compress(&h[0], &buf[i], i + 128, i + 128 == SIZE);
        }
        first = (char)h[0];
        buf[r] += first | 1;
    }
    return (double)first;
}
