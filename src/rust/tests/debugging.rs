//! What the debug information says about the variables of a program.

use crate::Target;
use crate::badc_backend::debug_model::Location;
use crate::rust::{CompileOptions, compile_source_with_options};

/// Variables that are never in use at the same time do not share a slot in code that is not
/// optimized: the debugger shows each one until the function returns.
#[test]
fn each_variable_has_a_place_without_optimization() {
    let src = "
        #[inline(never)]
        fn next(x: i32) -> i32 { x + 1 }
        fn work(a: i32, b: i32) -> i32 {
            let sum = next(a + b);
            let x = next(sum);
            let y = [next(x); 4];
            {
                let z = (next(y[1]), 2u8);
                next(z.0);
            }
            a
        }
        fn main() { std::process::exit(work(1, 2) - 1) }
    ";
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).expect("compile");
        let info = crate::badc_backend::elf_debug_info(&prog, target);
        let mut functions = info.units[0].functions.iter();
        let work = functions
            .find(|f| f.name.starts_with("work"))
            .expect("work");
        let mut places: Vec<(&str, i64)> = Vec::new();
        for v in &work.scope.variables {
            let Location::RegisterRelative { offset, .. } = v.location else {
                panic!("{target:?}: {v:?}");
            };
            places.push((v.name.as_str(), offset));
        }
        let names: Vec<&str> = places.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["a", "b", "sum", "x", "y", "z"], "{target:?}");
        places.sort_by_key(|(_, offset)| *offset);
        places.dedup_by_key(|(_, offset)| *offset);
        assert_eq!(places.len(), names.len(), "{target:?}: {places:?}");
    }
}
