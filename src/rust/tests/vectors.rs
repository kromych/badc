//! The functions of `core::arch::x86_64` and `core::arch::aarch64`.

use super::*;
use crate::rust::library_files;
use core::fmt::Write;

/// The text in `text` up to the parenthesis that closes the one before it, and the rest.
fn in_parentheses(text: &str) -> (&str, &str) {
    let mut depth = 0;
    let end = text.find(|c| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        depth < 0
    });
    text.split_at(end.expect("a closing parenthesis"))
}

/// The least value of a constant for which `item` has a range.
fn least(item: &str, name: &str) -> Option<u32> {
    let ends = [(format!("{name}:"), "..="), (format!("{name} >= "), " ")];
    ends.iter().find_map(|(before, after)| {
        let mut places = item.split(before.as_str()).skip(1);
        places.find_map(|text| text.split_once(*after)?.0.parse().ok())
    })
}

/// A function that calls the one that `item` declares, with constants that it accepts.
fn wrapper(item: &str) -> Option<String> {
    let line = item.lines().find(|l| l.starts_with("pub "))?;
    let (head, rest) = line.split_once('(')?;
    let (before, name) = head.split_once("fn ")?;
    let (params, rest) = in_parentheses(rest);
    let ret = rest[1..].trim_end_matches([';', '}', '{', ' ']);
    let (name, constants) = name.split_once('<').unwrap_or((name, ""));
    let constants = constants.split("const ").skip(1);
    let values = constants.map(|constant| match constant.split(':').next() {
        Some("ROUNDING" | "SAE") => 8,
        _ if item.contains("even number") => 2,
        name => least(item, name.unwrap_or_default()).unwrap_or(1),
    });
    let given = match values.map(|n| n.to_string()).collect::<Vec<_>>() {
        values if values.is_empty() => String::new(),
        values => format!("::<{}>", values.join(", ")),
    };
    let mut names = Vec::new();
    let mut rest = params;
    while let Some((name, after)) = rest.split_once(": ") {
        names.push(name);
        rest = after.split_once(", ").map_or("", |(_, rest)| rest);
    }
    let names = names.join(", ");
    let is_feature = |l: &&str| l.starts_with("#[target_feature");
    let features = item.lines().find(is_feature).unwrap_or("");
    let mut text = String::new();
    writeln!(text, "{features}\n#[unsafe(no_mangle)]").unwrap();
    writeln!(text, "{before}fn w{name}({params}){ret} {{").unwrap();
    writeln!(text, "    unsafe {{ {name}{given}({names}) }}\n}}").unwrap();
    Some(text)
}

/// Compiles a call of each function of the module `arch` for the targets.
fn compiles(file: &str, count: usize, arch: &str, targets: &'static [Target]) {
    let mut files = library_files();
    let (_, text) = files.find(|(name, _)| *name == file).unwrap();
    let wrappers: Vec<String> = text.split("\n\n").filter_map(wrapper).collect();
    assert_eq!(wrappers.len(), count);
    let uses = format!("use std::arch::{arch}::*;\nuse std::sync::atomic::Ordering;");
    let program = format!("{uses}\n{}", wrappers.concat());
    let program = format!("#![crate_type = \"lib\"]\n#![allow(unused_unsafe)]\n{program}");
    compile_for(targets, program.leak());
}

#[test]
fn each_vector_function_of_x86_64_compiles() {
    compiles("core/arch_x86.rs", 6186, "x86_64", &[Target::LinuxX64]);
}

#[test]
fn each_vector_function_of_aarch64_compiles() {
    compiles(
        "core/arch_neon.rs",
        3933,
        "aarch64",
        &[Target::LinuxAarch64],
    );
}

/// Checks that the program has the error for the target.
fn rejects(target: Target, src: String, message: &'static str) {
    with_large_stack(move || {
        let options = CompileOptions::default().with_target(target);
        let result = compile_source_with_options(&src, &options);
        let error = result.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(error.contains(message), "{src}: {error}");
    });
}

/// The checks of the reference, with its messages.
#[test]
fn an_immediate_has_a_range() {
    let rejects = |call: &str, message| {
        let src = format!(
            "#![crate_type = \"lib\"]\nuse std::arch::x86_64::*;\n#[target_feature(enable = \
             \"avx2,f16c\")]\npub unsafe fn f(a: __m128i, b: __m256, p: *const i32) {{ unsafe {{ \
             {call}; }} }}"
        );
        rejects(Target::LinuxX64, src, message);
    };
    let bits = "evaluation panicked: IMM8 doesn't fit in 8 bits (unsigned)";
    rejects("_mm_slli_epi32::<256>(a)", bits);
    rejects("_mm_shuffle_epi32(a, -1)", bits);
    let bits = "evaluation panicked: IMM8 doesn't fit in 4 bits (unsigned)";
    rejects("_mm_extract_epi8::<16>(a)", bits);
    let mode = "evaluation panicked: Invalid IMM value";
    rejects("_mm256_cvtps_ph::<5>(b)", mode);
    let scale = "evaluation panicked: Invalid SCALE value";
    rejects("_mm_i32gather_epi32::<3>(p, a)", scale);
}
