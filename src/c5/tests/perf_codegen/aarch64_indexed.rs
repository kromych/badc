//! Register-offset transfers in an AArch64 vector loop.

const SOURCE: &str = "
    __attribute__((noinline)) void stencil(double *dst, const double *src) {
        for (int i = 0; i < 640; ++i)
            dst[i] = src[i] + src[i+1] + src[i+2];
    }
    __attribute__((noinline)) void update(double *dst, const double *src) {
        for (int i = 0; i < 640; ++i)
            dst[i] = dst[i] + 2.0 * src[i];
    }
    int main(void) {
        double a[642], b[642];
        for (int i = 0; i < 642; ++i) { a[i] = i; b[i] = -1; }
        stencil(b+1, a);
        update(b+1, a+1);
        if (b[0] != -1 || b[641] != -1) return 1;
        for (int i = 1; i <= 640; ++i)
            if (b[i] != 5*i) return 2;
        return 0;
    }";

#[test]
fn vector_transfers_use_a_byte_index() {
    let words = super::a64(SOURCE, "stencil");
    // LDR Qt, [Xn, Xm] and STR Qt, [Xn, Xm], both unscaled.
    for opcode in [0x3ce0_6800, 0x3ca0_6800] {
        assert!(
            words.iter().any(|w| w & 0xffe0_fc00 == opcode),
            "{words:x?}"
        );
    }
}

#[cfg(all(
    feature = "std",
    target_arch = "aarch64",
    any(target_os = "linux", target_os = "macos")
))]
#[test]
fn shared_vector_addresses_survive_the_update() {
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
