module crc32;

const int SIZE = 65536;
char[SIZE] buf;
uint[256] table;

fn uint crc32(uint prior, char* p, int len)
{
    uint crc = ~prior;
    while (len-- > 0) crc = table[(crc ^ *p++) & 0xff] ^ (crc >> 8);
    return ~crc;
}

fn double bench(int reps) @export("bench")
{
    for (uint i = 0; i < 256; i++)
    {
        uint c = i;
        for (int k = 0; k < 8; k++)
        {
            c = (c & 1) != 0 ? 0xEDB88320u ^ (c >> 1) : c >> 1;
        }
        table[i] = c;
    }
    for (int i = 0; i < SIZE; i++) buf[i] = (char)(i * 131 + (i >> 9));
    uint crc = 0;
    for (int r = 0; r < reps; r++)
    {
        crc = crc32(crc, &buf[0], SIZE);
        buf[r & (SIZE - 1)] ^= (char)crc;
    }
    return (double)crc;
}
