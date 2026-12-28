//! `is_x86_feature_detected!` and `is_aarch64_feature_detected!`.

use super::*;

/// Checks that the program has the error for the target.
fn rejects(target: Target, src: String, message: &'static str) {
    with_large_stack(move || {
        let options = CompileOptions::default().with_target(target);
        let result = compile_source_with_options(&src, &options);
        let error = result.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(error.contains(message), "{src}: {error}");
    });
}

fn asks(arch: &str, feature: &str) -> String {
    format!("fn main() {{ std::arch::is_{arch}_feature_detected!(\"{feature}\"); }}")
}

/// The errors of the reference.
#[test]
fn the_macros_know_the_names_of_their_architecture() {
    let (x86, arm) = (Target::LinuxX64, Target::LinuxAarch64);
    rejects(x86, asks("x86", "avx3"), "unknown x86 target feature: avx3");
    rejects(
        arm,
        asks("aarch64", "sve9"),
        "unknown aarch64 target feature: sve9",
    );
    let untold = "\"v8.2a\" feature cannot be detected at run-time";
    rejects(arm, asks("aarch64", "v8.2a"), untold);
    let unstable = "use of unstable library feature `x86_amx_intrinsics`";
    rejects(x86, asks("x86", "amx-tile"), unstable);
    let unstable = "use of unstable library feature `stdarch_aarch64_feature_detection`";
    rejects(arm, asks("aarch64", "sme"), unstable);
    let elsewhere = "This macro cannot be used on the current target.";
    rejects(arm, asks("x86", "avx2"), elsewhere);
    rejects(x86, asks("aarch64", "neon"), elsewhere);
}

/// An interpreted program has the features that all code for the target can use, whatever the
/// processor of the host is.
#[test]
fn the_interpreter_describes_no_processor() {
    for (target, arch, present, absent) in [
        (Target::LinuxX64, "x86", "sse2", "avx2"),
        (Target::WindowsX64, "x86", "sse3", "popcnt"),
        (Target::LinuxAarch64, "aarch64", "neon", "aes"),
        (Target::WindowsAarch64, "aarch64", "asimd", "crc"),
        (Target::MacOSAarch64, "aarch64", "sha3", "lse2"),
    ] {
        let has = |name| format!("std::arch::is_{arch}_feature_detected!(\"{name}\")");
        let src = format!(
            "fn main() -> std::process::ExitCode {{ \
             std::process::ExitCode::from(u8::from({}) * 2 + u8::from({})) }}",
            has(present),
            has(absent)
        );
        with_large_stack(move || {
            let options = CompileOptions::default().with_target(target);
            let program = compile_source_with_options(&src, &options).expect("it compiles");
            assert_eq!(Vm::new(program).run().expect("it runs"), 2, "{target:?}");
        });
    }
}

/// The processor that runs the compiler is not that of the program.
#[test]
fn an_answer_is_no_constant() {
    let src = "const HAS: bool = std::arch::is_aarch64_feature_detected!(\"sve\");\n\
               fn main() { println!(\"{HAS}\"); }";
    rejects(Target::LinuxAarch64, src.into(), "non-const");
}
