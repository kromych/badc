const COPY: &str = "
    __attribute__((noinline)) int copy(double *dst, const double *src, int n) {
        int i;
        for (i = 0; i < n; ++i) dst[i] = src[i];
        return i;
    }
    __attribute__((noinline)) void chain(double *p) {
        for (int i = 0; i < 62; ++i) p[i+4] = p[i];
    }
    __attribute__((noinline)) void row(double *dst, const double *src) {
        for (int i = 1; i < 63; ++i) dst[i] = src[i];
    }
    __attribute__((noinline)) void io(volatile double *dst, const double *src, int n) {
        for (int i = 0; i < n; ++i) dst[i] = src[i];
    }
    int main(void) {
        double a[96], b[96];
        if (copy(0, 0, -1) || copy(0, 0, 0)) return 1;
        for (int n = 0; n <= 65; ++n) {
            for (int j = 0; j < 96; ++j) { a[j] = j; b[j] = -1; }
            if (copy(b+1, a+2, n) != n) return 2;
            for (int j = 0; j < 96; ++j)
                if (b[j] != (j >= 1 && j <= n ? j+1 : -1)) return 3;
            copy(a+1, a, n);
            for (int j = 0; j < 96; ++j)
                if (a[j] != (j <= n ? 0 : j)) return 4;
        }
        for (int j = 0; j < 96; ++j) { a[j] = j; b[j] = -1; }
        row(b, a);
        for (int j = 0; j < 96; ++j)
            if (b[j] != (j >= 1 && j < 63 ? j : -1)) return 5;
        row(b+1, b);
        for (int j = 0; j < 96; ++j)
            if (b[j] != (j >= 1 && j <= 63 ? 1 : -1)) return 6;
        chain(a);
        for (int j = 0; j < 96; ++j)
            if (a[j] != (j < 66 ? j%4 : j)) return 7;
        return 0;
    }";

#[test]
fn contiguous_copies_use_multiple_vectors_per_iteration() {
    for &target in super::super::ELF_TARGETS {
        let dump = |name| {
            crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
                usize::MAX,
                usize::MAX,
                || super::ssa_dump_for(COPY, name, target, true),
            )
        };
        for name in ["copy", "chain", "row"] {
            let s = dump(name);
            let step = if s.contains("kind=V256") { 64 } else { 32 };
            assert!(
                s.contains(&format!("rhs_imm={step} ")),
                "{target:?} {name}: {s}"
            );
            // Both fixed trips have an odd number of whole vectors,
            // so one more load/store pair belongs in the preheader.
            assert_eq!(
                s.lines()
                    .filter(|l| l.contains("Store") && l.contains("kind=V"))
                    .count(),
                if name == "copy" { 2 } else { 3 },
                "{target:?} {name}: {s}"
            );
        }
        assert!(!dump("io").contains("kind=V"));
    }
}

#[cfg(feature = "std")]
#[cfg(any(
    all(
        target_os = "linux",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ),
    all(target_os = "macos", target_arch = "aarch64"),
))]
#[test]
fn contiguous_copies_preserve_overlap_tails_and_final_index() {
    let program = crate::Compiler::with_options(
        COPY.into(),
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
