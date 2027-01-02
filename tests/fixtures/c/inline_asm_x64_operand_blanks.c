// GNU as does not count the blanks beside the punctuation of an operand:
// `(% rdi)` is `(%rdi)`. In a template with operands `%%` prints `%`, also
// for the remainder operator, and `%{` and `%}` print the braces.
//
// Returns 42 on success, a scenario id on the first mismatch.

__asm__(".text\n"
        "blanks_at_file_scope:\n"
        "\tleaq 0x1a8 (% rdi, % rsi, 2), % r8\n"
        "\tmovq % r8, %\trax\n"
        "\tret\n");
__attribute__((sysv_abi)) long long at_file_scope(long long a, long long b) __asm__("blanks_at_file_scope");

static long long in_a_function(long long p) {
    long long r;
    __asm__("leaq 0x1a8 (%% rdi), %% r8\n\t"
            "addq $ 7 %% 4, %% r8\n\t"
            "movq %% r8, %0"
            : "=r"(r) : "D"(p) : "r8", "cc");
    return r;
}

static double swapped(double top, double below) {
    double r;
    __asm__("fldl %1\n\tfldl %2\n\tfxch %% st (1)\n\tfstpl %0\n\tfstp %% st(0)"
            : "=m"(r) : "m"(below), "m"(top));
    return r;
}

// Assembled and not called: a processor may be without AVX-512.
void masked(void) {
    __asm__("vmovups %%zmm1, %%zmm2 %{%%k1%} %{z%}" : : : "xmm2");
}

int main(void) {
    if (at_file_scope(1, 2) != 0x1ad)
        return 1;
    if (in_a_function(1) != 0x1ac)
        return 2;
    if (swapped(3, 5) != 5)
        return 3;
    return 42;
}
