//! What other programs can use of a crate without `main`, and the rest of its object.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{compile_ok, reference, with_large_stack};
use crate::Program;
use crate::badc_codegen::symbol::{Linkage, SymbolClass};
use crate::rust::{CompileOptions, compile_source_with_options};

/// The symbols of `program` that other objects see, in order.
fn external(program: &Program) -> Vec<String> {
    let symbols = program.symbols.iter();
    let symbols = symbols.filter(|s| s.defined_here && s.linkage == Linkage::External);
    let mut names: Vec<String> = symbols.map(|s| s.link_name().to_string()).collect();
    names.sort();
    names
}

/// Checks the symbols of the crate `src`. In `expected` they have no `_R`, and only `C` for the
/// crate.
fn has_symbols(src: &'static str, expected: &'static [&'static str]) {
    if reference::requested() {
        return;
    }
    with_large_stack(move || {
        let found = external(&compile_ok(src));
        let short = |s: &String| s.trim_start_matches("_R").replace("C5crate", "C");
        let found: Vec<String> = found.iter().map(short).collect();
        assert_eq!(found, expected);
    });
}

#[test]
fn a_library_has_the_functions_that_others_can_name() {
    has_symbols(
        r#"
        pub fn largest(x: &[f64]) -> f64 { x.iter().fold(f64::MIN, |m, &v| m.max(v)) }
        pub const fn constant() -> u32 { 1 }
        pub unsafe extern "C" fn with_abi(x: u32) -> u32 { x }
        pub fn of_lifetimes<'a>(x: &'a str) -> &'a str { x }
        #[inline(never)] pub fn apart() {}
        pub static COUNT: u32 = 1;
        #[unsafe(no_mangle)] fn named() {}
        #[unsafe(export_name = "other")] pub fn renamed() {}
        pub mod open { pub fn inside() {} fn hidden() {} pub(super) fn of_outer() {} }
        mod closed { pub fn exported() {} pub fn unreachable() {} pub mod deep { pub fn er() {} } }
        pub use closed::{deep, exported as public};

        pub fn generic<T>(_: T) {}
        pub fn of_impl(_: impl Copy) {}
        #[inline] pub fn inline() {}
        #[inline(always)] pub fn always() {}
        pub(crate) fn of_crate() {}
        fn private() {}
        static PRIVATE: u32 = 2;
        "#,
        &[
            "NvC12of_lifetimes",
            "NvC5COUNT",
            "NvC5apart",
            "NvC7largest",
            "NvC8constant",
            "NvC8with_abi",
            "NvNtC4open6inside",
            "NvNtC6closed8exported",
            "NvNtNtC6closed4deep2er",
            "named",
            "other",
        ],
    );
}

#[test]
fn a_library_has_the_methods_of_types_that_others_can_have() {
    has_symbols(
        r#"
        pub struct Point<T>(pub T);
        impl Point<u8> { pub fn first(&self) {} fn private(&self) {} }
        impl Point<[i64; 3]> { pub fn first(&self) {} }
        impl<T> Point<T> { pub fn generic(&self) {} }
        mod closed {
            pub struct Result; impl Result { pub fn of_result(&self) {} }
            pub struct Field; impl Field { pub fn of_field(&self) {} }
            pub struct Hidden; impl Hidden { pub fn of_hidden(&self) {} }
        }
        pub struct Holder { pub open: closed::Field, hidden: closed::Hidden }
        pub fn make() -> Option<closed::Result> { None }

        trait Shape { fn area(&self) -> u32; fn by_default(&self) {} }
        struct Square;
        impl Shape for Square { fn area(&self) -> u32 { 1 } }
        impl Shape for &(u32, str) { #[inline] fn area(&self) -> u32 { 1 } }
        #[derive(Clone, Debug)] pub struct Derived(u32);
        impl PartialEq<str> for Derived { fn eq(&self, _: &str) -> bool { true } }
        impl Shape for Derived { fn area(&self) -> u32 { 2 } }
        "#,
        &[
            "NvC4make",
            "NvMCINtC5PointhE5first",
            "NvMNtC6closedNtNtC6closed6Result9of_result",
            "NvMs_CINtC5PointAxj3_E5first",
            "NvMs_NtC6closedNtNtC6closed5Field8of_field",
            "NvXCNtC6SquareNtC5Shape4area",
            "NvXs0_CNtC7DerivedINtNtC4core3cmp9PartialEqeE2eq",
            "NvXs1_CNtC7DerivedNtC5Shape4area",
        ],
    );
}

/// The body of an `async` function is that of the future. An impl in a block has the path of the
/// function, and a number as the second one there.
#[test]
fn what_is_in_a_function_has_its_path() {
    has_symbols(
        r#"
        pub async fn later() -> u32 { 1 }
        pub trait Shape { fn area(&self) -> u32; }
        pub fn blocks() -> u32 {
            let one = { struct A; impl Shape for A { fn area(&self) -> u32 { 1 } } A.area() };
            one + { struct A; impl Shape for A { fn area(&self) -> u32 { 2 } } A.area() }
        }
        "#,
        &[
            "NCNvC5later0",
            "NvC5later",
            "NvC6blocks",
            "NvXNvC6blocksNtNvC6blocks1ANtC5Shape4area",
            "NvXs_NvC6blocksNtNvC6blocks1ANtC5Shape4area",
        ],
    );
}

/// What starts a program refers to its functions, and nothing else does.
#[test]
fn a_program_has_only_its_exports() {
    has_symbols(
        "pub fn open() {} #[unsafe(no_mangle)] pub fn named() {} fn main() {}",
        &["main", "named"],
    );
    has_symbols(
        "#![no_main] pub fn open() {} #[unsafe(no_mangle)] pub fn named() {}",
        &["named"],
    );
}

/// A function that cannot fail needs neither the message of a panic nor what unwinds.
#[test]
fn a_library_has_only_what_its_functions_need() {
    if reference::requested() {
        return;
    }
    with_large_stack(|| {
        let src = "#[unsafe(no_mangle)] pub fn square(num: i32) -> i32 { num * num }
            fn private() -> String { format!(\"{}\", 1) }";
        for unwinds in [false, true] {
            let opts = CompileOptions::default().with_debug_assertions(false);
            let opts = opts.with_unwinding(unwinds);
            let program = compile_source_with_options(src, &opts).unwrap();
            let fns = program.symbols.iter();
            let fns = fns.filter(|s| s.defined_here && s.class == SymbolClass::Fun as i64);
            let fns: Vec<&str> = fns.map(|s| s.link_name()).collect();
            assert_eq!(fns, ["square"], "unwinds: {unwinds}");
        }
    });
}

/// The errors in a function do not depend on whether something can use it.
#[test]
fn a_private_function_of_a_library_is_checked() {
    for src in [
        "fn private() -> u32 { const { panic!(\"evaluated\") } }",
        "fn private() { of(1u32) } fn of<T>(_: T) { const { panic!(\"evaluated\") } }",
    ] {
        super::expect_compile_err(src, "evaluated");
    }
}
