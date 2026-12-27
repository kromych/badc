module adler32;

const int SIZE = 65536;
char[SIZE] buf;

fn uint adler32(uint prior, char* p, int len)
{
    uint a = prior & 0xffff;
    uint b = prior >> 16;
    while (len > 0)
    {
        int n = len < 5536 ? len : 5536;
        len -= n;
        while (n-- > 0)
        {
            a += *p++;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    return a | (b << 16);
}

fn double bench(int reps) @export("bench")
{
    for (int i = 0; i < SIZE; i++) buf[i] = (char)(i * 131 + (i >> 9));
    uint sum = 1;
    for (int r = 0; r < reps; r++)
    {
        sum = adler32(sum, &buf[0], SIZE);
        buf[r & (SIZE - 1)] ^= (char)sum;
    }
    return (double)sum;
}
