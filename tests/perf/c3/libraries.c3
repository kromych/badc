module libraries;

extern fn int perf_sha(char* buf);
extern fn int perf_deflate(char* src, char* dec);
extern fn float perf_noise(float x, float y, float z);
extern fn int perf_open();
extern fn int perf_insert(int k, int v);
extern fn int perf_total();
extern fn int perf_batch();
extern fn int perf_count(int table);
extern fn void perf_close();
extern fn int perf_eval();

fn int crypto()
{
    char[128] buf;
    for (int i = 0; i < 128; i++) buf[i] = (char)(i * 31 + 7);
    int sum = 0;
    for (int i = 0; i < 200000; i++)
    {
        int byte = perf_sha(&buf[0]);
        if (byte < 0) return -1;
        buf[i & 127] ^= (char)byte;
        sum += byte;
    }
    return sum;
}

fn int compress()
{
    char[16384] src, dec;
    for (int i = 0; i < 16384; i++) src[i] = (char)((i * 73) ^ (i >> 3));
    int sum = 0;
    for (int i = 0; i < 3000; i++)
    {
        int len = perf_deflate(&src[0], &dec[0]);
        if (len < 0) return -1;
        sum += len + dec[i];
        src[i] ^= (char)len;
    }
    return sum;
}

fn int perlin()
{
    int sum = 0;
    for (int f = 0; f < 300; f++)
    {
        float z = (float)f * 0.05f;
        for (int y = 0; y < 96; y++)
        {
            for (int x = 0; x < 96; x++)
            {
                float sample = perf_noise((float)x * 0.10f, (float)y * 0.10f, z);
                sum += (int)(sample * 256.0f);
            }
        }
    }
    return sum;
}

fn int rows()
{
    if (perf_open() != 0) return -1;
    for (int i = 0; i < 30000; i++)
    {
        int v = (int)(((uint)i * 2654435761u) >> 16);
        if (perf_insert(i, v) != 0) return -1;
    }
    return perf_total();
}

fn int batch()
{
    if (perf_batch() != 0) return -1;
    int a = perf_count(1);
    int b = perf_count(2);
    int c = perf_count(3);
    perf_close();
    if (a != 85715 || b != 10000 || c != 50000) return -1;
    return a + b + c;
}

fn double bench(int kind) @export("bench")
{
    switch (kind)
    {
        case 1: return (double)crypto();
        case 2: return (double)compress();
        case 3: return (double)perlin();
        case 4: return (double)rows();
        case 5: return (double)batch();
        case 6: return (double)perf_eval();
        default: return -1;
    }
}
