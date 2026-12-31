// Keep the trip count independent of the address index. In particular, both
// values must be correct on entry to the scalar remainder and on return.
const SRC: &str = "
    __attribute__((noinline)) int update(double *dst, const double *src, int left) {
        int i = 1;
        while (left > 0) {
            dst[i] = src[i - 1] * 2.0 + src[i + 1];
            ++i;
            --left;
        }
        return i + 100 * left;
    }
    __attribute__((noinline)) int fixed(double *dst, const double *src) {
        int i = 5;
        for (int left = 31; left != 0; --left, ++i)
            dst[i] = src[i] + 7.0;
        return i;
    }
    __attribute__((noinline)) void counted(int *dst, int left) {
        for (int i = 0; left > 0; ++i, --left) dst[i] = left;
    }
    __attribute__((noinline)) int checked(double *dst, const double *src) {
        unsigned i = 1;
        for (unsigned left = 63; left; --left, ++i) {
            if (i + 1 >= 65) return -1;
            dst[i] = src[i + 1] + 1.0;
        }
        return i;
    }
    __attribute__((noinline)) int masked(double *dst, const double *src) {
        unsigned i = 1;
        for (unsigned left = 63; left; --left, ++i) dst[i] = src[i + 1] + 1.0;
        return i;
    }
    __attribute__((noinline)) unsigned wraps(double *dst, const double *src) {
        unsigned i = -20u;
        for (unsigned left = 63; left; --left, ++i) dst[i + 20] = src[i + 21] + 1.0;
        return i;
    }
    __attribute__((noinline)) int stops(double *dst, const double *src) {
        unsigned i = 1;
        for (unsigned left = 63; left; --left, ++i) {
            if (i + 1 >= 57) return i;
            dst[i] = src[i + 1] + 1.0;
        }
        return -1;
    }
    int main(void) {
        double a[70], b[70];
        int c[70];
        if (update(0, 0, -3) != -299 || update(0, 0, 0) != 1) return 1;
        for (int n = 0; n <= 65; ++n) {
            for (int j = 0; j < 70; ++j) { a[j] = j; b[j] = -1; c[j] = -1; }
            if (update(b, a, n) != n + 1) return 2;
            counted(c, n);
            for (int j = 0; j < 70; ++j) {
                if (b[j] != (j > 0 && j <= n ? 3*j - 1 : -1)) return 3;
                if (c[j] != (j < n ? n - j : -1)) return 4;
            }
        }
        if (fixed(b, a) != 36) return 5;
        for (int j = 5; j < 36; ++j) if (b[j] != j + 7) return 6;
        if (stops(b, a) != 56 || b[56] != 167) return 7;
        if (checked(b, a) != 64 || b[63] != 65) return 8;
        if (masked(b, a) != 64 || b[1] != 3 || b[63] != 65) return 11;
        if (wraps(b, a) != 43 || b[0] != 2 || b[62] != 64) return 12;
        if (update(a, a, 33) != 34) return 9;
        double prev = 0;
        for (int j = 1; j <= 33; ++j) {
            prev = prev * 2.0 + (j + 1);
            if (a[j] != prev) return 10;
        }
        return 0;
    }";

#[test]
fn countdown_vectorizes_bounded_loops_and_preserves_reachable_exits() {
    for &target in super::super::ELF_TARGETS {
        for name in ["update", "fixed", "checked", "masked", "wraps", "stops"] {
            let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
                usize::MAX,
                usize::MAX,
                || super::ssa_dump_for(SRC, name, target, true),
            );
            assert_eq!(
                dump.lines()
                    .any(|l| l.contains("Store {") && l.contains("kind=V")),
                !matches!(name, "stops" | "wraps"),
                "{target:?} {name}: {dump}"
            );
        }
    }
}

#[cfg(all(
    feature = "std",
    any(
        all(
            target_os = "linux",
            any(target_arch = "aarch64", target_arch = "x86_64")
        ),
        all(target_os = "macos", target_arch = "aarch64"),
    )
))]
#[test]
fn countdown_preserves_tails_aliasing_and_live_indices() {
    let program = crate::Compiler::with_options(
        SRC.into(),
        crate::Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .unwrap();
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new().with_optimize(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(status, 0);
}
