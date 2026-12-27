//! Reusing a neighbor vector requires the previous store to leave it intact.

const SOURCE: &str = "
    __attribute__((noinline)) void sums(double *out, const double *src, int n) {
        for (int i = 0; i < n; ++i)
            out[i] = src[i] + src[i+2] + src[i+1] + src[i+3];
    }
    __attribute__((noinline)) void chain(double *buf, const double *other, int n) {
        for (int i = 0; i < n; ++i)
            buf[i+2] = buf[i] + buf[i+2] + other[i] + other[i+1];
    }
    int main(void) {
        double x[68], y[68];
        sums(0, 0, -1);
        sums(0, 0, 0);
        for (int n = 1; n <= 65; ++n) {
            for (int i = 0; i < 68; ++i) { x[i] = i; y[i] = -1; }
            sums(y, x, n);
            for (int i = 0; i < 68; ++i)
                if (y[i] != (i < n ? 4*i+6 : -1)) return 1;
            sums(x+2, x, n);
            double a = 0, b = 1;
            for (int i = 0; i < n; ++i) {
                double next = a + (i+2) + b + (i+3);
                if (x[i+2] != next) return 2;
                a = b;
                b = next;
            }
            for (int i = 0; i < 68; ++i) { x[i] = 1; y[i] = 1; }
            chain(x, y, n);
            for (int i = 0; i < 68; ++i)
                if (x[i] != (i < n+2 ? 1+3*(i/2) : 1)) return 3;
        }
        return 0;
    }";

#[test]
fn carry_a_neighbor_only_when_the_store_cannot_change_it() {
    for (name, carry) in [("sums", true), ("chain", false)] {
        let s = super::ssa_dump_for(SOURCE, name, crate::Target::LinuxAarch64, true);
        assert!(
            s.lines()
                .any(|l| l.contains("Store") && l.contains("kind=V128")),
            "{s}"
        );
        assert_eq!(
            s.lines()
                .any(|l| l.contains("Phi") && l.contains("kind=V128")),
            carry,
            "{s}",
        );
    }
}

#[cfg(all(
    feature = "std",
    target_arch = "aarch64",
    any(target_os = "linux", target_os = "macos")
))]
#[test]
fn guarded_neighbor_reuse_preserves_empty_loops_overlap_and_tails() {
    let program = crate::Compiler::with_options(
        SOURCE.into(),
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
