//! What the compiler makes does not depend on the number of its threads.

use alloc::vec::Vec;

use super::with_large_stack;
use crate::badc_codegen::ir::Inst;
use crate::badc_codegen::ssa::pool::with_threads;
use crate::rust::{CompileOptions, compile_source_with_options};
use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

/// Functions that need constants, some of them the same ones, functions of the C library, and the
/// places of panics.
const SOURCE: &str = r#"
    use std::collections::HashMap;
    use std::fmt::{Debug, Display};

    static NAMES: [&str; 3] = ["one", "two", "three"];
    static mut COUNT: usize = 0;
    const TABLE: [u16; 40] = [7; 40];

    trait Shape { fn area(&self) -> f64; fn name(&self) -> &'static str { "shape" } }
    struct Square(f64);
    struct Circle(f64);
    impl Shape for Square { fn area(&self) -> f64 { self.0 * self.0 } }
    impl Shape for Circle {
        fn area(&self) -> f64 { self.0 % 3.25 }
        fn name(&self) -> &'static str { "circle" }
    }

    fn show<T: Debug + Display + ?Sized>(value: &T, at: usize) -> String {
        format!("{value:?} {value} {} {}", NAMES[at % 3], TABLE[at])
    }

    fn find(words: &[&str], word: &str) -> Option<usize> {
        words.iter().position(|w| *w == word)
    }

    fn checked(a: i32, b: i32) -> i32 { (a / b).checked_mul(3).expect("too large") + a % b }

    fn main() {
        let shapes: [Box<dyn Shape>; 2] = [Box::new(Square(1.5)), Box::new(Circle(9.0))];
        let mut seen: HashMap<String, f64> = HashMap::new();
        for shape in &shapes {
            seen.insert(shape.name().to_string(), shape.area());
        }
        unsafe { COUNT += seen.len() };
        println!("{} {}", show("three", 1), show(&'x', find(&NAMES, "two").unwrap()));
        assert_eq!(checked(20, 3), 20, "{:?}", seen.get("circle"));
    }
"#;

#[test]
fn a_program_is_the_same_on_one_thread_and_on_four() {
    if super::reference::requested() {
        return;
    }
    with_large_stack(|| {
        let targets = [
            Target::MacOSAarch64,
            Target::LinuxX64,
            Target::WindowsAarch64,
            Target::Wasm32Wasi,
        ];
        for (target, debug_info) in targets.into_iter().flat_map(|t| [(t, false), (t, true)]) {
            let object = || {
                let mut opts = CompileOptions::default().with_target(target);
                opts.debug_info = debug_info;
                let program = compile_source_with_options(SOURCE, &opts).expect("it compiles");
                let mut opts = NativeOptions::new();
                opts.output_kind = OutputKind::Relocatable;
                opts.debug_info = debug_info;
                emit_native_with_options(&program, target, opts).expect("it has an object")
            };
            let [one, four] = [1, 4].map(|n| with_threads(n, object));
            assert!(one == four, "{target:?}, debug information: {debug_info}");
        }
    });
}

/// A constant has the place of a static with the same value. A function that needs both loads the
/// address once.
#[test]
fn a_place_in_the_data_has_one_value_in_a_block() {
    if super::reference::requested() {
        return;
    }
    let source = "
        fn is_part(first: &[u8; 1024]) -> bool {
            const SIGNATURE: &[u8] = b\"EFI PART\";
            const OFFSET: usize = 512;
            SIGNATURE == &first[OFFSET..OFFSET + SIGNATURE.len()]
        }
        fn main() { std::process::exit(is_part(&[0; 1024]) as i32) }
    ";
    with_large_stack(move || {
        let program = compile_source_with_options(source, &CompileOptions::default());
        let functions = program.expect("it compiles").bodies.take();
        let functions = functions.expect("the functions are in SSA");
        let mut found = functions.iter().filter(|f| f.name.starts_with("is_part"));
        let f = found.next().expect("the function is there");
        for block in &f.blocks {
            let insts = &f.insts[block.inst_range.start as usize..block.inst_range.end as usize];
            let mut places: Vec<i64> = Vec::new();
            for inst in insts {
                if let Inst::ImmData(place) = *inst {
                    assert!(!places.contains(&place), "{place} twice in {:?}", f.name);
                    places.push(place);
                }
            }
        }
    });
}
