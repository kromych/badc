#[test]
fn two_column_updates_share_the_destination_load_and_store() {
    for &target in super::super::ELF_TARGETS {
        let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || super::ssa_dump_for(super::LOOP_REUSE, "columns", target, true),
        );
        // A jammed group reads the destination and two sources per store.
        // Ordinary unrolling still reads two vectors per store.
        assert!(
            dump.split("\n  block ").any(|block| {
                let count = |op: &str| {
                    block
                        .lines()
                        .filter(|l| l.contains(op) && l.contains("kind=V"))
                        .count()
                };
                let stores = count("Store {");
                stores > 0 && count("Load {") == 3 * stores
            }),
            "{target:?}: {dump}"
        );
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
fn paired_updates_preserve_scalar_order_across_tails_and_aliases() {
    // The destination is shared across columns. Each column has its own
    // coefficient and source, and both loops count down independently.
    const UPDATE: &str = "
    __attribute__((noinline)) void update(double *d, const double *src,
                                         const double *scale, int m, int k) {
        for (int j = 0, left = k; left > 0; ++j, --left) {
            double x = scale[j];
            for (int i = 0, n = m; n > 0; ++i, --n)
                d[i] += src[j*64+i] * x;
        }
    }";
    const MAIN: &str = "
    __attribute__((noinline)) int check(int dst, int coeff, int m, int k) {
        double a[456];
        volatile double ref[456];
        for (int i = 0; i < 456; ++i) a[i] = ref[i] = i % 7 + 1;
        for (int j = 0; j < k; ++j) {
            double x = ref[coeff+j];
            for (int i = 0; i < m; ++i)
                ref[dst+i] = ref[dst+i] + ref[64*j+i] * x;
        }
        update(a+dst, a, a+coeff, m, k);
        for (int i = 0; i < 456; ++i)
            if (a[i] != ref[i]) return 0;
        return 1;
    }
    int main(void) {
        update(0, 0, 0, 64, 0);
        for (int k = 0; k <= 5; ++k)
            for (int m = 0; m <= 64; ++m)
                if (!check(384, 448, m, k)) return 1;

        // Shift the destination one element from each source in a pair.
        if (!check(1, 448, 32, 2)) return 2;
        if (!check(65, 448, 32, 2)) return 3;
        if (!check(63, 448, 32, 2)) return 4;
        // The next coefficient is the first element just written.
        if (!check(384, 383, 32, 2)) return 5;
        if (!check(384, 381, 32, 5)) return 6;

        // The first update cancels exactly. Reassociating loses the one.
        double d[32], src[128], scale[2] = {1, 1};
        for (int i = 0; i < 32; ++i) {
            d[i] = 0x1p60;
            src[i] = -0x1p60;
            src[64+i] = 1;
        }
        update(d, src, scale, 32, 2);
        for (int i = 0; i < 32; ++i) if (d[i] != 1) return 7;
        return 0;
    }";
    let program = crate::Compiler::with_options(
        format!("{UPDATE}{MAIN}"),
        crate::Target::host(),
        crate::CompileOptions::default().with_optimize(true),
    )
    .compile()
    .unwrap();
    let status = crate::jit_run_with_options(
        &program,
        &[],
        crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(status, 0);
}
