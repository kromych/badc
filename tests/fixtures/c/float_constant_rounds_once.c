/* A decimal floating constant of type float is rounded once, from its
 * digits, to binary32 (C99 6.4.4.2p4, F.5: as strtof rounds it). Each
 * constant lies just off a binary32 midpoint that binary64 cannot tell
 * apart from it, so rounding to binary64 first and then to binary32 ties
 * to even on the wrong side. The bits are gcc's and clang's. */

#include <string.h>

static const float got[] = {
    1.000000178813934326171874999998999999821186066e+0f,
    7.038531000000000222816924506089739256694362266e-26f,
    4.904544625136859748233053541509801914855779937e-45f,
    1.701412138840836372091929396365908935381159164e+38f,
    1.677721549999999999999999999998322278450000000e+7f,
    4.235844140720868011840138933617111106390284991e-11f,
    1.000000298023223876953125000001000000298023224e+0f,
    -1.000000178813934326171874999998999999821186066e+0f,
    -7.038531000000000222816924506089739256694362266e-26f,
    -4.904544625136859748233053541509801914855779937e-45f,
};
static const unsigned want[] = {
    0x3f800001u,
    0x15ae43fdu,
    0x00000003u,
    0x7f000001u,
    0x4b7fffffu,
    0x2e3a4b5du,
    0x3f800003u,
    0xbf800001u,
    0x95ae43fdu,
    0x80000003u,
};

int main(void) {
    float local = 1.000000178813934326171874999998999999821186066e+0f;
    unsigned u;
    memcpy(&u, &local, sizeof u);
    if (u != 0x3f800001u)
        return 1;
    for (unsigned i = 0; i < sizeof want / sizeof want[0]; i++) {
        memcpy(&u, &got[i], sizeof u);
        if (u != want[i])
            return (int)(2 + i);
    }
    return 42;
}
