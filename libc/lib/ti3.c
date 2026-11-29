// The __int128 shift, multiply, negate, compare and bit-count helpers of
// libgcc and compiler-rt (`__ashlti3` and family), which gcc calls where
// badc computes inline: a variable 128-bit shift on AArch64. Offered on
// demand and apart from the division helpers, as those are apart from
// compiler_rt.c.

// TODO: Windows, with divti3.c.
#if defined(__SIZEOF_INT128__) && !defined(_WIN32)

typedef unsigned __int128 __bcrt_u128;
typedef __int128 __bcrt_s128;
typedef unsigned long long __bcrt_u64;

__bcrt_s128 __ashlti3(__bcrt_s128 a, int b) { return (__bcrt_s128)((__bcrt_u128)a << b); }
__bcrt_s128 __ashrti3(__bcrt_s128 a, int b) { return a >> b; }
__bcrt_s128 __lshrti3(__bcrt_s128 a, int b) { return (__bcrt_s128)((__bcrt_u128)a >> b); }

__bcrt_s128 __multi3(__bcrt_s128 a, __bcrt_s128 b) {
    return (__bcrt_s128)((__bcrt_u128)a * (__bcrt_u128)b);
}

__bcrt_s128 __negti2(__bcrt_s128 a) { return (__bcrt_s128)(0 - (__bcrt_u128)a); }

// 0, 1 or 2 for less, equal or greater.
int __cmpti2(__bcrt_s128 a, __bcrt_s128 b) { return (a > b) - (a < b) + 1; }
int __ucmpti2(__bcrt_u128 a, __bcrt_u128 b) { return (a > b) - (a < b) + 1; }

// Undefined for zero, as the 64-bit forms are.
int __clzti2(__bcrt_u128 a) {
    __bcrt_u64 high = (__bcrt_u64)(a >> 64);
    return high ? __builtin_clzll(high) : 64 + __builtin_clzll((__bcrt_u64)a);
}

int __ctzti2(__bcrt_u128 a) {
    __bcrt_u64 low = (__bcrt_u64)a;
    return low ? __builtin_ctzll(low) : 64 + __builtin_ctzll((__bcrt_u64)(a >> 64));
}

int __ffsti2(__bcrt_s128 a) { return a ? __ctzti2((__bcrt_u128)a) + 1 : 0; }

int __popcountti2(__bcrt_u128 a) {
    return __builtin_popcountll((__bcrt_u64)a) + __builtin_popcountll((__bcrt_u64)(a >> 64));
}

int __parityti2(__bcrt_u128 a) { return __popcountti2(a) & 1; }

#endif // __SIZEOF_INT128__ && !_WIN32
