use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;
use crate::zig::hir::HirProgram;
use crate::zig::sema::comptime_val::{ComptimeVal, Elems, Shared};
use crate::zig::types::TypeId;
use crate::zig::{
    BuildMode, FileId, LineMap, OutputMode, SemaConfig, SourceFile, ZigError, analyze, parse,
};

extern crate std;

pub(super) fn analyze_source(src: &str) -> Result<HirProgram, Vec<ZigError>> {
    let file = SourceFile {
        name: "main".into(),
        path: "main.zig".into(),
        sub_path: "main.zig".into(),
        ast: parse(src)?,
        line_map: LineMap::new(src),
    };
    analyze(vec![file], config())
}

fn config() -> SemaConfig {
    SemaConfig {
        target: Target::host(),
        test_mode: false,
        test_filter: None,
        build_mode: BuildMode::Debug,
        output_mode: OutputMode::Exe,
        named_modules: BTreeMap::new(),
        module_deps: BTreeMap::new(),
        file_modules: BTreeMap::new(),
        relative_imports: BTreeMap::new(),
        embedded_files: BTreeMap::new(),
        embed_loader: None,
        main_module: None,
        upstream_std: false,
    }
}

/// A copy of a constant's elements costs nothing until one of the two is
/// written, and its elements are read without a list of them.
#[test]
fn copies_of_a_list_share_it_until_a_write() {
    let list: Shared<ComptimeVal> = (0..4).map(ComptimeVal::Int).collect();
    let mut copy = list.clone();
    assert!(core::ptr::eq(list.as_slice(), copy.as_slice()));
    copy[1] = ComptimeVal::Undef;
    assert!(matches!(
        (&list[1], &copy[1]),
        (ComptimeVal::Int(1), ComptimeVal::Undef)
    ));

    let part = Elems::of(list).part(1, 2);
    assert_eq!(part.len(), 2);
    assert!(matches!(part.get(1), Some(ComptimeVal::Int(2))));
    assert!(part.get(2).is_none());
    assert_eq!(Elems::of(Shared::from(vec![7u8])).part(3, 9).len(), 0);
}

/// `@intFromPtr` takes what is one address at run time, as Zig's
/// `isPtrAtRuntime` has it.
#[test]
fn int_from_ptr_takes_an_address() {
    let program = |ty| format!("export fn f(x: *const {ty}) usize {{ return @intFromPtr(x.*); }}");
    for ty in ["[]u8", "?[]u8", "?[*c]u8", "?*allowzero u8", "u32", "?u32"] {
        let errors = analyze_source(&program(ty)).unwrap_err();
        let message = format!("expected pointer, found `{ty}`");
        assert_eq!(errors[0].message, message);
    }
    for ty in [
        "*u8",
        "?*u8",
        "[*]u8",
        "?[*]u8",
        "[*c]u8",
        "*allowzero u8",
        "?*const fn () void",
    ] {
        assert!(analyze_source(&program(ty)).is_ok(), "{ty}");
    }
}

#[test]
fn binary_errors_name_the_operator_at_runtime_and_comptime() {
    for (src, op, message) in [
        (
            "export fn f(x: u8) u32 { return 1 << x; }",
            "<<",
            "LHS of shift",
        ),
        (
            "export fn f(x: i32) i32 { return 1 + (x * 2 / 3); }",
            "/",
            "signed integers must use",
        ),
        ("comptime { _ = 7 / 0; }", "/", "division by zero"),
        (
            "comptime { const z: f64 = @floor(1 + 1); _ = z; }",
            "+",
            "expected float or vector type",
        ),
        (
            "comptime { _ = @popCount(false and true); }",
            "and",
            "expected integer or vector",
        ),
        (
            "export fn f(x: bool) void { _ = @popCount(x and true); }",
            "and",
            "expected integer or vector",
        ),
        ("comptime { if (1 + 1) {} }", "+", "expected type `bool`"),
    ] {
        let errors = analyze_source(src).expect_err(src);
        let err = &errors[0];
        assert!(err.message.contains(message), "{err:?}");
        assert_eq!(err.span.start as usize, src.find(op).unwrap());
        assert_eq!(err.span.end as usize, src.find(op).unwrap() + op.len());
    }
}

#[test]
fn failed_container_coercions_note_the_source_and_destination_declarations() {
    for (kind, body, value) in [
        ("enum", "{ a }", ".a"),
        ("struct", "{ n: u8 }", ".{ .n = 5 }"),
        ("union", "{ n: u8 }", ".{ .n = 5 }"),
        ("opaque", "{}", "undefined"),
    ] {
        let src = format!(
            "const E = {kind} {body};\nconst F = {kind} {body};\n\
             pub fn main() void {{ const v: F = {value}; const e: E = v; _ = e; }}"
        );
        let errs = analyze_source(&src).expect_err(&src);
        let e = &errs[0];
        assert_eq!(e.message, "expected type `main.E`, found `main.F`");
        assert_eq!(e.notes.len(), 2, "{e:?}");
        let starts = [src.rfind(kind).unwrap(), src.find(kind).unwrap()];
        for (note, start) in e.notes.iter().zip(starts) {
            assert_eq!(note.file.as_deref(), Some("main.zig"));
            assert_eq!(note.span.start as usize, start);
            assert_eq!(note.message, format!("{kind} declared here"));
        }
    }
}

#[test]
fn slicing_a_non_array_names_the_operand_type() {
    for (src, ty) in [
        (
            "comptime { const t = .{ 1, true }; _ = t[0..1]; }",
            "struct { comptime comptime_int, comptime bool }",
        ),
        ("export fn f(x: u32) void { _ = x[0..]; }", "u32"),
    ] {
        let errs = analyze_source(src).expect_err(src);
        assert_eq!(errs[0].message, format!("slice of non-array type `{ty}`"));
    }
}

#[test]
fn branch_captures_select_the_condition_type() {
    let optional = "expected optional type, found `error{Bad}!u8`";
    let union = "expected error union type, found `?u8`";
    for (ty, body, msg) in [
        ("E!u8", "if (v) |x| { _ = x; }", optional),
        ("E!u8", "return if (v) |x| x else 0;", optional),
        ("?u8", "return if (v) |x| x else |_| 0;", union),
        (
            "E!u8",
            "return if (v) 1 else |_| 0;",
            "error union payload is ignored",
        ),
        (
            "E!u8",
            "return if (v) 1 else 0;",
            "expected type `bool`, found `error{Bad}!u8`",
        ),
        ("E!u8", "while (v) |x| { return x; }", optional),
        ("?u8", "while (v) |x| { return x; } else |_| {}", union),
        (
            "?u8",
            "while (v) { return 1; }",
            "expected type `bool`, found `?u8`",
        ),
    ] {
        let end = if body.starts_with("return") {
            ""
        } else {
            "return 0;"
        };
        let src = format!(
            "const E = error{{Bad}}; fn g(v: {ty}) u8 {{ {body} {end} }} \
             export fn f(x: u8) u8 {{ return g(x); }}"
        );
        let errs = analyze_source(&src).expect_err(&src);
        assert_eq!(errs[0].message, msg, "{src}: {errs:?}");
    }
    for body in ["if (v) |x| { _ = x; }", "while (v) |x| { _ = x; break; }"] {
        let src = format!("comptime {{ const v: error{{Bad}}!u8 = 1; {body} }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert_eq!(errs[0].message, optional, "{src}: {errs:?}");
    }
    analyze_source(
        "export fn f() void { const v: error{Bad}!u8 = error.Bad; \
         inline while (v) |_| { @compileError(\"unexpected payload\"); } \
         else |e| { if (e != error.Bad) @compileError(\"unexpected error\"); } }",
    )
    .expect("inline while binds the error on failure");
}

#[test]
fn a_cast_needs_a_result_type_even_when_its_operand_is_known() {
    for (name, arg) in [
        ("truncate", "x"),
        ("intCast", "x"),
        ("enumFromInt", "x"),
        ("intFromFloat", "1.0"),
        ("floatCast", "1.0"),
        ("floatFromInt", "x"),
        ("ptrFromInt", "x"),
        ("bitCast", "x"),
        ("fromBackingInt", "x"),
    ] {
        let src = format!(
            "const x: u32 = 300; export fn f() void {{ const a = @{name}({arg}); _ = a; }}"
        );
        let errs = analyze_source(&src).expect_err(&src);
        assert_eq!(
            errs[0].message,
            format!("@{name} must have a known result type"),
            "{src}: {errs:?}"
        );
        let src = format!("const x: u32 = 300; comptime {{ _ = @{name}({arg}); }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert_eq!(
            errs[0].message,
            format!("@{name} must have a known result type"),
            "{src}: {errs:?}"
        );
    }
    for (op, name) in [
        ("~@bitCast(b)", "bitCast"),
        ("!@bitCast(b)", "bitCast"),
        ("p + @intCast(b)", "intCast"),
        ("p - @intCast(b)", "intCast"),
    ] {
        let args = if op.starts_with('p') {
            "p: [*]u8, b: u8"
        } else {
            "b: u8"
        };
        let src = format!("export fn f({args}) void {{ _ = {op}; }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert_eq!(
            errs[0].message,
            format!("@{name} must have a known result type"),
            "{src}: {errs:?}"
        );
    }
    analyze_source(
        "export fn f(p: [*]u8, b: u8) u8 { var n = b; n <<= @intCast(b); \
         return (p + @as(usize, @intCast(n)))[0]; }",
    )
    .expect("explicit offsets and shift amount types");
}

#[test]
fn rounding_gives_an_operand_a_hint_without_converting_integer_values() {
    for name in ["floor", "ceil", "round", "trunc"] {
        for expr in ["2", "k", "1 + 1", "-2", "if (true) 2 else 3"] {
            for body in ["export fn f() void", "comptime"] {
                let src =
                    format!("const k = 2; {body} {{ const z: f64 = @{name}({expr}); _ = z; }}");
                let errs = analyze_source(&src).expect_err(&src);
                assert_eq!(
                    errs[0].message, "expected float or vector type, found `comptime_int`",
                    "{src}: {errs:?}"
                );
            }
        }
    }
    analyze_source(
        "comptime { const z: f64 = @round(if (true) @floatFromInt(2) else 1.5); \
         const f: f32 = @floor(1.99999999); \
         if (z != 2 or f != 1) @compileError(\"round\"); }",
    )
    .expect("a cast in the selected branch sees the hint");
}

/// A program analyzes into its functions: an exported one under its own
/// name, an internal one under a name of the unit's own.
#[test]
fn a_program_analyzes_into_its_functions() {
    let hir = analyze_source(
        "fn add(a: u32, b: u32) u32 { return a + b; }\n\
         export fn g() u32 { return add(1, 2); }",
    )
    .expect("analyze");
    let fns: Vec<_> = (hir.fns.iter())
        .map(|f| (f.name.as_str(), f.link_name == f.name, f.is_exported))
        .collect();
    assert_eq!(fns, [("g", true, true), ("add", false, false)]);
}

/// Inputs that once overflowed the stack or panicked end in a diagnostic:
/// a prototype with no body, a function whose type names itself, and
/// comptime recursion with no base case or past the nesting bound.
#[test]
fn inputs_that_ended_the_compiler_are_diagnosed() {
    let cases = [
        (
            "fn f(x: u32) u32;\nexport fn g() u32 { return f(1); }",
            "non-extern function has no body",
        ),
        (
            "fn bar(x: u16) bar { _ = x; return undefined; }\nexport fn g() void { _ = bar(1); }",
            "dependency loop: the type of `bar` names `bar`",
        ),
        (
            "fn Foo(comptime T: type) Foo(T) { return struct { x: T }; }\n\
             export fn g() void { const t = Foo(u32){ .x = 1 }; _ = t; }",
            "comptime calls nest deeper than 1000 levels",
        ),
        (
            "fn F(comptime n: usize) usize { return if (n == 0) 0 else 1 + F(n - 1); }\n\
             export fn g() usize { @setEvalBranchQuota(2000000); return comptime F(100000); }",
            "comptime calls nest deeper than 1000 levels",
        ),
        (
            "export fn g() void { asm (\"nop\"); }",
            "assembly expression with no output must be marked volatile",
        ),
        (
            "fn spin(x: u32) u32 { return s: switch (x) { else => |v| continue :s v + 1 }; }\n\
             export fn g() u32 { return comptime spin(0); }",
            "comptime evaluation exceeded branch quota",
        ),
    ];
    // The driver's reservation: a debug build's comptime frames are past the
    // 64 MiB a release build needs at the nesting bound.
    let run = move || {
        for (src, want) in cases {
            let errs = analyze_source(src).expect_err(src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    };
    let thread = std::thread::Builder::new().stack_size(1 << 30).spawn(run);
    thread
        .expect("spawn")
        .join()
        .expect("no case ends the compiler");
}

/// `@embedFile` reads the contents the graph holds for the embedding file
/// and the path written there; a path it holds none for is an error.
#[test]
fn an_embedded_file_is_found_by_its_embedding_file() {
    let src = "const data = @embedFile(\"data.bin\");\n\
               comptime { if (data.len != 3 or data[2] != 'c') @compileError(\"contents\"); }";
    let analyze_with = |embedded: BTreeMap<(FileId, String), Vec<u8>>| {
        let file = SourceFile {
            name: "main".into(),
            path: "main.zig".into(),
            sub_path: "main.zig".into(),
            ast: parse(src).expect("parse"),
            line_map: LineMap::new(src),
        };
        let mut config = config();
        config.embedded_files = embedded;
        analyze(vec![file], config)
    };
    let mut embedded = BTreeMap::new();
    embedded.insert((FileId(0), "data.bin".into()), b"abc".to_vec());
    analyze_with(embedded).expect("embedded");
    let mut elsewhere = BTreeMap::new();
    elsewhere.insert((FileId(1), "data.bin".into()), b"abc".to_vec());
    let errs = analyze_with(elsewhere).expect_err("not embedded from this file");
    assert_eq!(errs[0].message, "cannot embed `data.bin`: no such file");
}

/// A file raises the errors AstGen finds in it once analysis imports it,
/// as Zig generates a file's code then.
#[test]
fn a_file_raises_its_astgen_errors_once_imported() {
    let file = |name: &str, src: &str| SourceFile {
        name: name.into(),
        path: name.into(),
        sub_path: name.into(),
        ast: parse(src).expect("parse"),
        line_map: LineMap::new(src),
    };
    let analyze_root = |root: &str| {
        let other = file("other.zig", "const u100 = 1;\npub const x = 2;\n");
        let mut config = config();
        (config.relative_imports).insert((FileId(0), "other.zig".into()), FileId(1));
        config.file_modules.insert(FileId(1), FileId(0));
        analyze(vec![file("main.zig", root), other], config)
    };
    analyze_root("export fn f() u32 { return 1; }").expect("not imported");
    let uses = "const o = @import(\"other.zig\");\nexport fn f() u32 { return o.x; }";
    let errs = analyze_root(uses).expect_err("imported");
    assert_eq!(errs[0].message, "name shadows primitive 'u100'");
    assert_eq!(errs[0].file.as_deref(), Some("other.zig"));
}

/// A known index or count must fit before it selects an element, sizes
/// a type or controls a loop. Truncating the value may leave a valid index.
#[test]
fn indices_and_counts_coerce_to_their_operand_type() {
    for (stmt, ty) in [
        ("_ = a[i];", "usize"),
        ("_ = &a[i];", "usize"),
        ("var b = a; b[i] = 2;", "usize"),
        ("_ = .{1,2,3,4,5,6}[i];", "usize"),
        ("_ = a[i..];", "usize"),
        ("_ = a[0..i];", "usize"),
        ("for (i..i) |_| {}", "usize"),
        ("for (0..i) |_| {}", "usize"),
        ("_ = [i]u8;", "usize"),
        ("_ = @Int(.unsigned, i);", "u16"),
        ("var b: u8 align(i) = 0; _ = &b;", "u29"),
        ("_ = @Vector(i, u8);", "u32"),
        ("@setEvalBranchQuota(i);", "u32"),
    ] {
        for block in ["comptime", "export fn f() void"] {
            for (decl, val) in [
                (
                    "u128 = (1 << 127) + 5",
                    "170141183460469231731687303715884105733",
                ),
                ("i64 = -1", "-1"),
                ("u128 = 4", ""),
            ] {
                let src = format!(
                    "const a = [_]u8{{1,2,3,4,5,6}}; const i: {decl}; {block} {{ {stmt} }}"
                );
                let res = analyze_source(&src);
                if val.is_empty() {
                    res.unwrap_or_else(|e| panic!("{src}: {e:?}"));
                } else {
                    let errs = res.expect_err(&src);
                    let want = format!("type `{ty}` cannot represent integer value `{val}`");
                    assert!(
                        errs.iter().any(|e| e.message.contains(&want)),
                        "{src}: {errs:?}"
                    );
                }
            }
        }
    }
}

/// A comptime pointer retains its element type, qualifiers and sentinel.
#[test]
fn pointer_coercions_at_comptime_follow_the_runtime_rules() {
    let src = "fn h(_: u16) void {} comptime { const p: *const fn(u8) void = h; _ = p; }";
    let errs = analyze_source(src).expect_err(src);
    assert_eq!(
        errs[0].message,
        "expected type `*const fn (u8) void`, found `*const fn (u16) void`"
    );
    for dst in ["[*:0]const u8", "[]const u16", "*[3]u8"] {
        for block in ["comptime", "export fn f() void"] {
            let src =
                format!("{block} {{ const a = [_]u8{{1,2,3}}; const p: {dst} = &a; _ = p; }}");
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains("expected type")),
                "{src}: {errs:?}"
            );
        }
    }
    analyze_source("comptime { const a = [_:0]u8{1,2,3}; const p: [*:0]const u8 = &a; _ = p; }")
        .unwrap();
}

#[test]
fn builtin_operands_use_their_result_types() {
    for (body, dst, src) in [
        ("const x: @Vector(2,u8) = @splat(u); _ = x;", "u8", "u16"),
        ("var x: [4]u8 = undefined; @memset(&x,u);", "u8", "u16"),
        (
            "var x: u8 = 0; @atomicStore(u8,&x,u,.seq_cst);",
            "u8",
            "u16",
        ),
        (
            "_ = @mulAdd(f32,@as(f64,@floatFromInt(u)),1.0,2.0);",
            "f32",
            "f64",
        ),
        ("_ = @errorFromInt(@as(u32,u));", "u16", "u32"),
        (
            "var x: [4]u8 = undefined; const p: [*]u8 = &x; _ = p + @as(u128,u);",
            "usize",
            "u128",
        ),
    ] {
        let program = format!("export fn f(u: u16) void {{ {body} }}");
        let errs = analyze_source(&program).expect_err(&program);
        let want = format!("expected type `{dst}`, found `{src}`");
        assert!(
            errs.iter().any(|e| e.message == want),
            "{program}: {errs:?}"
        );
    }
}

/// An integer value outside its type is an error wherever it is known: in
/// a coercion, in comptime arithmetic and in a comptime shift.
#[test]
fn integer_values_outside_their_type_are_diagnosed() {
    let cases = [
        (
            "export fn f() u32 { const a: u8 = 300; return a; }",
            "type `u8` cannot represent integer value `300`",
        ),
        (
            "const c: u4 = 16; export fn f() u8 { return c; }",
            "type `u4` cannot represent integer value `16`",
        ),
        (
            "export fn f(x: u8) u8 { return x + 256; }",
            "type `u8` cannot represent integer value `256`",
        ),
        (
            "const a: u8 = 200; export fn f() u8 { return comptime a + a; }",
            "overflow of integer type `u8`",
        ),
        (
            "const b: i8 = -100; export fn f() i8 { return comptime b - 100; }",
            "overflow of integer type `i8`",
        ),
        (
            "const m: i8 = -128; export fn f() i8 { return comptime m / -1; }",
            "overflow of integer type `i8`",
        ),
        (
            "const a: u8 = 200; export fn f() u8 { return comptime a << 8; }",
            "type `u3` cannot represent integer value `8`",
        ),
    ];
    for (src, want) in cases {
        let errs = analyze_source(src).expect_err(src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
    for ok in [
        "export fn f() i8 { const m: i8 = -128; return m; }",
        "const a: u8 = 200; export fn f() u8 { return comptime a +% a; }",
        "export fn f() u128 { return 0xffee_0000_0000_0000_0000_0000_0000_0001; }",
    ] {
        analyze_source(ok).unwrap_or_else(|e| panic!("{ok}: {e:?}"));
    }
}

/// Each namespace is scanned once it exists: its comptime blocks run, its
/// exported functions are analyzed, and in test mode its tests join the suite.
#[test]
fn every_namespace_runs_its_comptime_blocks_exports_and_tests() {
    let src = "const S = struct {\n\
                   export fn inner() u32 { return 1; }\n\
                   test \"nested\" {}\n\
                   const T = struct { comptime { if (false) @compileError(\"x\"); } test \"deeper\" {} };\n\
                   comptime { _ = T; }\n\
               };\n\
               comptime { _ = S; }\n\
               test \"top\" {}";
    let hir = analyze_source(src).expect("analyze");
    assert!(hir.fns.iter().any(|f| f.name == "inner" && f.is_exported));
    let file = SourceFile {
        name: "main".into(),
        path: "main.zig".into(),
        sub_path: "main.zig".into(),
        ast: parse(src).expect("parse"),
        line_map: LineMap::new(src),
    };
    let mut config = config();
    config.test_mode = true;
    let hir = analyze(vec![file], config).expect("analyze tests");
    let mut names: Vec<_> = hir.tests.iter().map(|t| t.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["deeper", "nested", "top"]);
    let errs = analyze_source(
        "const S = struct { comptime { @compileError(\"ran\"); } };\ncomptime { _ = S; }",
    )
    .expect_err("nested comptime block");
    assert_eq!(errs[0].message, "ran");
}

/// Each analysis unit has its own branch quota: two declarations whose
/// evaluations together take more steps than one may are both analyzed.
#[test]
fn each_declaration_evaluates_under_its_own_branch_quota() {
    let src = "fn spin(n: u32) u32 { var i: u32 = 0; while (i < n) : (i += 1) {} return i; }\n\
               const a = spin(300_000);\n\
               const b = spin(300_001);\n\
               export fn g() u32 { return a + b; }";
    analyze_source(src).unwrap_or_else(|e| panic!("{e:?}"));
}

/// `@export` gives a function or a variable its name in the object, with
/// the binding, visibility, and section of its options; the section of a
/// further name is the definition's.
#[test]
fn export_names_a_function_or_variable_with_its_options() {
    let hir = analyze_source(
        "fn f() callconv(.c) u32 { return 1; }\n\
         fn g() callconv(.c) u32 { return 2; }\n\
         var v: u32 = 4;\n\
         comptime {\n\
             @export(&f, .{ .name = \"f_strong\" });\n\
             @export(&g, .{ .name = \"g_weak\", .linkage = .weak, .visibility = .hidden });\n\
             @export(&v, .{ .name = \"v\", .section = \"vsec\", .visibility = .protected });\n\
             @export(&v, .{ .name = \"v_also\", .linkage = .weak });\n\
         }",
    )
    .expect("analyze");
    use crate::zig::hir::{HirSymbolOptions, HirVisibility};
    let sym = |weak, visibility, section: Option<&str>| HirSymbolOptions {
        weak,
        visibility,
        section: section.map(alloc::string::String::from),
        dll_import: false,
    };
    let fns: Vec<_> = (hir.fns.iter())
        .map(|f| (f.link_name.as_str(), f.is_exported, f.sym.clone()))
        .collect();
    let def = HirVisibility::Default;
    assert_eq!(
        fns,
        [
            ("f_strong", true, sym(false, def, None)),
            ("g_weak", true, sym(true, HirVisibility::Hidden, None)),
        ]
    );
    let g = hir.globals.iter().find(|g| g.name == "v").expect("v");
    let protected = sym(false, HirVisibility::Protected, Some("vsec"));
    assert_eq!((g.link_name.as_str(), &g.sym), ("v", &protected));
    let alias = (hir.export_aliases.iter()).map(|a| (a.name.as_str(), a.sym.clone()));
    assert_eq!(
        alias.collect::<Vec<_>>(),
        [("v_also", sym(true, def, None))]
    );
}

/// A type's comptime-only answer is kept once every container it reaches has
/// its final fields, so a later query of it walks nothing.
#[test]
fn a_comptime_only_answer_is_kept_for_a_resolved_type() {
    let hir = analyze_source(
        "const Inner = struct { a: u32, t: [2]u8 };\n\
         const Outer = struct { inner: Inner, n: u64 };\n\
         fn take(o: Outer) u64 { return o.n + o.inner.a; }\n\
         export fn g() u64 {\n\
             var o: Outer = .{ .inner = .{ .a = 1, .t = .{ 2, 3 } }, .n = 4 };\n\
             _ = &o;\n\
             return take(o);\n\
         }",
    )
    .expect("analyze");
    let types = &hir.types;
    let named = |name: &str| {
        (0..types.len() as u32)
            .map(TypeId)
            .find(|&t| types.type_name(t) == name)
    };
    let outer = named("main.Outer").expect("no type main.Outer");
    assert_eq!(types.comptime_only_final(outer), Some(false));
}

/// A function body's `@enumFromInt` checks a comptime-known operand against
/// the tag type and, on an exhaustive enum, the declared values.
#[test]
fn enum_from_int_checks_known_operands_in_a_function() {
    for (decl, value, want) in [
        (
            "enum(u8) { a = 0, b = 9 }",
            "@as(u8, 3)",
            "has no tag with value `3`",
        ),
        (
            "enum(i8) { a = -2, b = 9 }",
            "-3",
            "has no tag with value `-3`",
        ),
        (
            "enum(u128) { a = 1 << 127, b = 9 }",
            "(1 << 127) + 3",
            "has no tag with value `170141183460469231731687303715884105731`",
        ),
        (
            "enum(i8) { a, _ }",
            "-129",
            "out of range of non-exhaustive enum",
        ),
    ] {
        let src = format!(
            "const E = {decl}; export fn f() u8 {{ const e: E = @enumFromInt({value}); \
             return @intFromBool(e == .a); }}"
        );
        let errs = analyze_source(&src).expect_err(&src);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{src}: {errs:?}"
        );
    }
    let src = "const E = enum(u8) { a, b = 9 }; const N = enum(u8) { a, _ };\n\
               export fn f(n: u8) u8 {const e: E = @enumFromInt(n); const b: N = @enumFromInt(3);\n\
               return @intFromBool(e == @as(E, @enumFromInt(9))) + @intFromEnum(b); }";
    analyze_source(src).expect(src);
}

#[test]
fn runtime_enum_compares_with_the_tag_of_a_comptime_union() {
    let src = r#"
        const Tag = @import("std").lang.TypeId;
        fn interpret(comptime T: type, tag: Tag) bool {
            return tag != @typeInfo(T);
        }
        fn uninterpret(value: anytype, tag: Tag) bool {
            const T = @TypeOf(value);
            return tag != @typeInfo(T);
        }
        const Kind = enum(u8) { data = 17, other = 4 };
        const U = union(Kind) { data: type, other: void };
        fn compare(tag: Kind) bool {
            const value = U{ .data = i32 };
            return value == tag;
        }
        fn bump(count: *u8) u8 {
            count.* += 1;
            return count.*;
        }
        pub fn main() u8 {
            if (interpret(u32, .int)) return 1;
            if (!uninterpret(true, .int)) return 2;
            if (!compare(.data)) return 3;
            if (compare(.other)) return 4;
            const Live = union(Kind) { data: u8, other: void };
            var count: u8 = 0;
            if ((Live{ .data = bump(&count) }) != Kind.data) return 5;
            if (count != 1) return 6;
            return 0;
        }
    "#;
    let program = crate::zig::compile_source(src).expect("lower enum comparisons");
    assert_eq!(crate::Vm::new(program).run().expect("VM"), 0);
}

/// Enum and tagged union tag values are values of the tag type: an explicit
/// one is coerced to it, an implicit one is the previous plus one, and no
/// value is taken twice. `@intFromEnum` and `@enumFromInt` read them exactly.
#[test]
fn tag_values_are_values_of_the_tag_type() {
    for src in [
        "const E = enum(u128) { a = (1 << 127) + 1, b, c = 3 };\n\
         comptime { if (@intFromEnum(E.b) != (1 << 127) + 2) @compileError(\"b\"); }",
        "const U = union(enum(u128)) { a: u8 = (1 << 127) + 1, b: u16 };\n\
         comptime { if (@intFromEnum(@as(U, .{ .b = 0 })) != (1 << 127) + 2) @compileError(\"b\"); }",
        "const E = enum(i128) { a = -(1 << 127), b };\n\
         comptime { if (@intFromEnum(E.b) != -(1 << 127) + 1) @compileError(\"b\"); }",
        "const E = enum(u128) { a = (1 << 128) - 2, b };\n\
         comptime { if (@intFromEnum(E.b) != (1 << 128) - 1) @compileError(\"b\"); }",
        "const E = enum(u128) { a = (1 << 127) + 1, b = 3 };\n\
         comptime { if (@as(E, @enumFromInt((1 << 127) + 1)) != E.a) @compileError(\"a\"); }",
        "const E = enum(u8) { a, b, _ };\n\
         comptime { if (@intFromEnum(@as(E, @enumFromInt(200))) != 200) @compileError(\"e\"); }",
        "const E = enum(u257) { a = ~@as(u257, 0) - 1, b, c = 0 };\n\
         comptime { if (@intFromEnum(E.b) != ~@as(u257, 0)) @compileError(\"b\"); }\n\
         comptime { if (@as(E, @enumFromInt(0)) != E.c) @compileError(\"c\"); }",
        "const U = union(enum(u257)) { a: u8 = ~@as(u257, 0), b: u16 = 0 };\n\
         comptime { if (@intFromEnum(@as(U, .{ .a = 1 })) != ~@as(u257, 0)) @compileError(\"a\"); }",
    ] {
        if let Err(errs) = analyze_source(src) {
            panic!(
                "{src}: {:?}",
                errs.iter().map(|e| &e.message).collect::<Vec<_>>()
            );
        }
    }
    let big = "340282366920938463463374607431768211456";
    let e128 = "const E = enum(u128) { a = (1 << 127) + 1, b = 3 };";
    for (src, want) in [
        (
            "const E = enum(u8) { a = 255, b };",
            "enum tag value `256` too large for type `u8`",
        ),
        (
            "const E = enum(u128) { a = (1 << 128) - 1, b };",
            &*format!("enum tag value `{big}` too large for type `u128`"),
        ),
        (
            "const E = enum(u8) { a = 300 };",
            "type `u8` cannot represent integer value `300`",
        ),
        (
            "const E = enum(u8) { a, b = 0 };",
            "enum tag value `0` for field `b` already taken",
        ),
        (
            "const E = enum(u128) { a = 1 << 127, b = 1 << 127 };",
            "enum tag value `170141183460469231731687303715884105728` for field `b` already taken",
        ),
        (
            "const E = union(enum(u8)) { a: u8 = 255, b: u16 };",
            "enum tag value `256` too large for type `u8`",
        ),
        (
            &*format!("{e128} comptime {{ _ = @as(E, @enumFromInt(4)); }}"),
            "enum `main.E` has no tag with value `4`",
        ),
        (
            "const E = enum(u8) { a, b, _ }; comptime { _ = @as(E, @enumFromInt(300)); }",
            "int value `300` out of range of non-exhaustive enum `main.E`",
        ),
        (
            &*format!("{e128} comptime {{ const x: i128 = @intFromEnum(E.a); _ = x; }}"),
            "type `i128` cannot represent integer value `170141183460469231731687303715884105729`",
        ),
        (
            "const E = enum(u257) { a = ~@as(u257, 0), b };",
            "enum tag value \
             `231584178474632390847141970017375815706539969331281128078915168015826259279872` \
             too large for type `u257`",
        ),
        (
            "const E = enum(u257) { a = ~@as(u257, 0), b = 0, c = (1 << 257) - 1 };",
            "enum tag value \
             `231584178474632390847141970017375815706539969331281128078915168015826259279871` \
             for field `c` already taken",
        ),
        (
            "const E = enum(u8) { a = undefined };",
            "use of undefined value here causes illegal behavior",
        ),
    ] {
        let src = format!("{src}\ncomptime {{ _ = @as(E, undefined); }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert!(errs.iter().any(|e| e.message == want), "{src}: {errs:?}");
    }
}

/// A union reached only through a pointer is resolved where a value of it is
/// loaded, so a `switch` on the load captures each payload with its type.
#[test]
fn a_union_behind_a_pointer_is_resolved_at_its_load() {
    let src = "const U = union(enum) { sdata: i64, udata: u64, rnglistx: u64 };\n\
               fn off(v: *const U, base: usize) usize {\n\
                   return switch (v.*) {\n\
                       .udata => |o| o,\n\
                       .rnglistx => |idx| base + 4 * idx,\n\
                       else => 0,\n\
                   };\n\
               }\n\
               export fn entry(p: [*]const *const U, base: usize) usize {\n\
                   return off(p[0], base);\n\
               }";
    if let Err(errs) = analyze_source(src) {
        panic!(
            "{:?}",
            errs.iter().map(|e| e.message.as_str()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn numeric_builtins_check_both_known_and_runtime_operands() {
    for (ty, value, call, want) in [
        ("u12", "1", "@byteSwap(x)", "evenly divisible by 8"),
        (
            "@Vector(2, u12)",
            "@splat(1)",
            "@byteSwap(x)",
            "evenly divisible by 8",
        ),
        (
            "bool",
            "true",
            "@bitReverse(x)",
            "expected integer or vector",
        ),
        ("bool", "true", "@clz(x)", "expected integer or vector"),
        (
            "*const u8",
            "&@as(u8, 1)",
            "@ctz(x)",
            "expected integer or vector",
        ),
        ("f32", "1.0", "@popCount(x)", "expected integer or vector"),
        (
            "f32",
            "1.0",
            "@addWithOverflow(x,x)",
            "expected vector of integers",
        ),
        ("u8", "4", "@sqrt(x)", "expected vector of floats"),
        ("bool", "true", "@abs(x)", "expected integer, float"),
        ("bool", "true", "@min(x, false)", "expected number"),
        ("bool", "true", "@max(false, x)", "expected number"),
        (
            "@Vector(2, bool)",
            "@splat(true)",
            "@abs(x)",
            "expected integer, float",
        ),
    ] {
        for src in [
            format!("comptime {{ const x: {ty} = {value}; _ = {call}; }}"),
            format!("fn f(x: {ty}) void {{ _ = {call}; }} export fn g() void {{ f({value}); }}"),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    }
}

#[test]
fn division_builtins_require_numeric_peers() {
    for op in ["divExact", "divFloor", "divCeil", "divTrunc", "mod", "rem"] {
        for (ty, value) in [
            ("bool", "true"),
            ("@Vector(2, bool)", "@splat(true)"),
            ("*const u8", "&@as(u8, 1)"),
        ] {
            let call = format!("@{op}(x, x)");
            for src in [
                format!("comptime {{ const x: {ty} = {value}; _ = {call}; }}"),
                format!("export fn g() void {{ const x: {ty} = {value}; _ = {call}; }}"),
                format!(
                    "fn f(x: {ty}) void {{ _ = {call}; }} export fn g() void {{ f({value}); }}"
                ),
                format!(
                    "fn f(x: {ty}) void {{ _ = @TypeOf({call}); }} export fn g() void {{ f({value}); }}"
                ),
            ] {
                let errors = analyze_source(&src).expect_err(&src);
                assert!(
                    errors[0]
                        .message
                        .starts_with("invalid operands to binary expression"),
                    "{src}: {errors:?}"
                );
                assert_eq!(errors[0].span.start as usize, src.find(&call).unwrap());
            }
        }
    }
}

#[test]
fn division_builtins_accept_integer_and_float_peers() {
    // Runtime floating-point remainders use the bundled compiler-rt module.
    use crate::zig::{CompileOptions, analyze_graph, root_graph};

    for op in ["divExact", "divFloor", "divCeil", "divTrunc", "mod", "rem"] {
        let src = format!(
            r#"
const V = @Vector(2, f32);
fn vector(x: V, y: V) V {{ return @{op}(x, y); }}
export fn scalar(x: i16, y: i32) i32 {{ return @{op}(x, y); }}
export fn lane(x: f32) f32 {{ return vector(.{{ x, x }}, @splat(2.0))[0]; }}
comptime {{
    _ = scalar(-6, 2);
    _ = vector(.{{ 8.0, -6.0 }}, @splat(2.0));
}}
"#
        );
        analyze_graph(root_graph(&src).expect("parse"), &CompileOptions::default())
            .unwrap_or_else(|errors| panic!("{src}: {errors:?}"));
    }
}

#[test]
fn shift_builtins_check_the_integer_and_the_count_before_folding() {
    for op in ["shlExact", "shrExact", "shlWithOverflow"] {
        for (ty, value, count, want) in [
            (
                "bool",
                "true",
                "1",
                "bit shifting operation expected integer type, found `bool`",
            ),
            (
                "f32",
                "1.0",
                "1",
                "bit shifting operation expected integer type, found `f32`",
            ),
            (
                "@Vector(2, f32)",
                ".{ 1, 2 }",
                "@splat(1)",
                "bit shifting operation expected integer type, found `f32`",
            ),
            ("u8", "2", "true", "expected type `u3`, found `bool`"),
            (
                "u8",
                "2",
                "8",
                "type `u3` cannot represent integer value `8`",
            ),
            (
                "u24",
                "2",
                "24",
                "shift amount `24` is too large for operand type `u24`",
            ),
            (
                "u200",
                "1",
                "200",
                "shift amount `200` is too large for operand type `u200`",
            ),
            (
                "@Vector(2, u8)",
                ".{ 2, 4 }",
                "@Vector(2, bool){ true, false }",
                "expected type `@Vector(2, u3)`",
            ),
            (
                "@Vector(2, u8)",
                ".{ 2, 4 }",
                "@Vector(1, u3){ 1 }",
                "expected type `@Vector(2, u3)`",
            ),
            (
                "@Vector(2, u24)",
                ".{ 2, 4 }",
                "@Vector(2, u5){ 1, 24 }",
                "shift amount `24` is too large for operand type `u24`",
            ),
        ] {
            let call = format!("@{op}(x, {count})");
            for src in [
                format!("comptime {{ const x: {ty} = {value}; _ = {call}; }}"),
                format!(
                    "fn f(x: {ty}) void {{ _ = {call}; }} export fn g() void {{ f({value}); }}"
                ),
                format!(
                    "fn f(x: {ty}) void {{ _ = @TypeOf({call}); }} export fn g() void {{ f({value}); }}"
                ),
            ] {
                let errors = analyze_source(&src).expect_err(&src);
                assert!(errors[0].message.contains(want), "{src}: {errors:?}");
                if count == "true" {
                    assert_eq!(errors[0].span.start as usize, src.rfind(count).unwrap());
                }
            }
        }
    }
}

#[test]
fn shift_builtins_coerce_counts_per_lane() {
    analyze_source(
        r#"
const V = @Vector(2, u8);
fn check(x: V, n: @Vector(2, u2)) V {
    const a = @shlExact(x, n);
    const b = @shrExact(a, @splat(1));
    return @shlWithOverflow(b, n)[0];
}
export fn f(x: u8) void {
    const n: u2 = @truncate(x);
    _ = check(.{ x, x }, .{ n, n });
    _ = @shlWithOverflow(x, n);
}
comptime {
    const v = check(.{ 2, 4 }, .{ 1, 2 });
    if (v[0] != 4 or v[1] != 32) @compileError("shift");
    const ov = @shlWithOverflow(V{ 128, 4 }, @splat(1));
    if (ov[0][1] != 8 or ov[1][0] != 1 or ov[1][1] != 0) @compileError("overflow");
    if (@shrExact(256, 2) != 64 or @shlExact(1, 80) != 1 << 80) @compileError("unbounded");
}
"#,
    )
    .expect("valid scalar and vector shift counts");
}

#[test]
fn mul_add_requires_a_float_or_vector_of_floats_before_folding_or_lowering() {
    for (ty, init) in [
        ("u32", "3"),
        ("bool", "true"),
        ("comptime_int", "1"),
        ("@Vector(2, u32)", ".{ 2, 3 }"),
        ("[2]f32", ".{ 2.0, 3.0 }"),
    ] {
        let want = format!("expected vector of floats or float type, found `{ty}`");
        for scope in ["comptime", "export fn f() void"] {
            let src = format!("{scope} {{ const x: {ty} = {init}; _ = @mulAdd({ty}, x, x, x); }}");
            let errors = analyze_source(&src).expect_err(&src);
            assert_eq!(errors[0].message, want, "{src}: {errors:?}");
            assert_eq!(errors[0].span.start as usize, src.find("@mulAdd").unwrap());
        }
        if ty != "comptime_int" {
            let src = format!(
                "fn f(x: {ty}) void {{ _ = @mulAdd({ty}, x, x, x); }} export fn g() void {{ f({init}); }}"
            );
            let errors = analyze_source(&src).expect_err(&src);
            assert_eq!(errors[0].message, want, "{src}: {errors:?}");
        }
    }
}

#[test]
fn mul_add_checks_later_operands_even_when_the_first_is_runtime_known() {
    for call in ["@mulAdd(f32, x, true, 1)", "@mulAdd(f32, x, 1, true)"] {
        for src in [
            format!("comptime {{ const x: f32 = 1; _ = {call}; }}"),
            format!("export fn f(x: f32) void {{ _ = {call}; }}"),
            format!("export fn f(x: f32) void {{ _ = @TypeOf({call}); }}"),
        ] {
            let errors = analyze_source(&src).expect_err(&src);
            assert_eq!(
                errors[0].message, "expected type `f32`, found `bool`",
                "{src}: {errors:?}"
            );
            assert_eq!(errors[0].span.start as usize, src.find("true").unwrap());
        }
    }
}

#[test]
fn an_unselected_runtime_operand_keeps_the_selected_constant_known() {
    analyze_source(
        r#"
        export fn run(x: u8) u8 {
            const action: enum { no, one, two } = choice: {
                if (false) {
                    if (x == 2) break :choice .two;
                    break :choice .one;
                }
                break :choice .no;
            };
            return switch (action) {
                .no => 42,
                .one => @compileError("unselected prong"),
                .two => 1,
            };
        }
        "#,
    )
    .unwrap();
}

#[test]
fn known_enum_integers_preserve_ranges_and_slice_lengths() {
    analyze_source(
        r#"
        const Index = enum(u8) { first = 1, end = 3, _ };
        fn start(v: u8) u7 {
            return switch (v) {
                @intFromEnum(Index.first)...@intFromEnum(Index.end) => @intFromEnum(Index.first),
                else => 0,
            };
        }
        export fn probe(buf: *[8]u8, v: u8) usize {
            const part = buf[@backingInt(Index.first)..@backingInt(Index.end)];
            var x: [part.len]u8 = undefined;
            _ = &x;
            return x.len + start(v);
        }
        "#,
    )
    .unwrap();
    let errors = analyze_source(
        "const E = enum(u8) { large = 128 };
         fn f() u7 { return @intFromEnum(E.large); }
         export fn probe() u8 { return f(); }",
    )
    .unwrap_err();
    assert!(errors[0].message.contains("u7"), "{errors:?}");
}

#[test]
fn a_known_tuple_is_wrapped_once_per_optional_or_error_union() {
    for (result, unwrap) in [
        ("?Pair", "f(flag) orelse return false"),
        ("error{Bad}!Pair", "f(flag) catch return false"),
        (
            "error{Bad}!?Pair",
            "(f(flag) catch return false) orelse return false",
        ),
    ] {
        let src = format!(
            "const A = enum(u8) {{ cat, dog }};
             const B = enum(u8) {{ red, blue }};
             const Pair = struct {{ A, B }};
             fn f(flag: bool) {result} {{
                 return if (flag) .{{ .dog, .blue }} else .{{ .cat, .red }};
             }}
             export fn probe(flag: bool) bool {{
                 const p = {unwrap};
                 return p[1] == .blue;
             }}"
        );
        analyze_source(&src).unwrap();
    }
}

#[test]
fn zero_bit_vector_operations_have_a_single_result() {
    analyze_source(
        r#"
        comptime {
            const p = @Vector(2, bool){ false, true };
            const a = @select(u0, p, undefined, undefined);
            const b = @shuffle(u0, a, a, @Vector(2, i32){ undefined, -1 });
            if (a[0] != 0 or a[1] != 0 or b[0] != 0 or b[1] != 0) unreachable;
        }
        export fn probe() void {
            var m = @Vector(0, i32){};
            _ = &m;
            const r = @select(i32, m, m, m);
            comptime if (@as(u0, @bitCast(r)) != 0) unreachable;
        }
        "#,
    )
    .unwrap();
    let errors = analyze_source(
        "comptime { const v = @Vector(1, u0){0}; _ = @shuffle(u0, v, v, [1]i32{1}); }",
    )
    .unwrap_err();
    assert!(errors[0].message.contains("out-of-bounds index"));
}

#[test]
fn an_integer_bitcast_retains_its_checked_value_for_later_coercions() {
    for (bits, accepted) in [("0x123456789a", true), ("0x8000000000", false)] {
        let src = format!(
            "fn take(comptime T: type, v: T) T {{ return @byteSwap(v); }}
             export fn probe() u64 {{
                return take(u40, @as(i40, @bitCast(@as(u40, {bits}))));
             }}"
        );
        let result = analyze_source(&src);
        if accepted {
            result.unwrap();
        } else {
            let errors = result.unwrap_err();
            assert!(errors[0].message.contains("u40"), "{errors:?}");
        }
    }
}

#[test]
fn vector_selection_checks_operands_at_comptime_and_runtime() {
    for (call, message) in [
        (
            "@select(u8, true, x, x)",
            "expected vector or array, found `bool`",
        ),
        ("@select(u8, x, x, x)", "expected type `@Vector(2, bool)`"),
        (
            "@TypeOf(@select(u8, x, x, x))",
            "expected type `@Vector(2, bool)`",
        ),
        (
            "@select(u8, [2]u8{ 1, 0 }, x, x)",
            "expected type `@Vector(2, bool)`",
        ),
        (
            "@select(u8, [1]bool{ true }, x, x)",
            "expected type `@Vector(1, u8)`",
        ),
        (
            "@select(u8, [2]bool{ true, true }, x, [1]u8{ 0 })",
            "expected type `@Vector(2, u8)`",
        ),
        (
            "@select(void, [2]bool{true, false}, x, x)",
            "for the vector element type",
        ),
        (
            "@shuffle(void, x, x, [1]i32{ 0 })",
            "for the vector element type",
        ),
        ("@shuffle(u8, x, x, 0)", "expected vector or array"),
        (
            "@shuffle(u8, x, x, [1]bool{ true })",
            "expected type `@Vector(1, i32)`",
        ),
        (
            "@shuffle(u8, x, false, [1]i32{ 0 })",
            "expected vector of `u8`",
        ),
        (
            "@TypeOf(@shuffle(u8, x, x, [1]i32{ 2 }))",
            "mask element at index `0` selects out-of-bounds index",
        ),
        (
            "@shuffle(u8, x, undefined, [1]i32{ -1 })",
            "mask element at index `0` selects out-of-bounds index",
        ),
        (
            "@shuffle(u8, x, x, [1]i32{ -2147483648 })",
            "mask element at index `0` selects out-of-bounds index",
        ),
    ] {
        for src in [
            format!("comptime {{ const x = @Vector(2, u8){{ 3, 4 }}; _ = {call}; }}"),
            format!(
                "fn f(x: @Vector(2, u8)) void {{ _ = {call}; }} export fn g() void {{ f(.{{ 3, 4 }}); }}"
            ),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(errs[0].message.contains(message), "{src}: {errs:?}");
        }
    }
}

#[test]
fn shuffle_checks_each_mask_lane_against_the_input_it_names() {
    for (raw, idx, src_arg, hint) in [(2, 2, "a", true), (3, 3, "a", false), (-4, 3, "b", false)] {
        let call = format!("@shuffle(u8, a, b, [3]i32{{ 1, -3, {raw} }})");
        for src in [
            format!(
                "comptime {{ const a = [2]u8{{ 1, 2 }}; const b = [3]u8{{ 3, 4, 5 }}; _ = {call}; }}"
            ),
            format!(
                "fn f(a: [2]u8, b: [3]u8) void {{ _ = {call}; }} export fn g() void {{ f(.{{1,2}}, .{{3,4,5}}); }}"
            ),
        ] {
            let errors = analyze_source(&src).expect_err(&src);
            let error = &errors[0];
            assert_eq!(
                error.message, "mask element at index `2` selects out-of-bounds index",
                "{src}: {error:?}"
            );
            let note = &error.notes[0];
            assert!(
                note.message
                    .contains(&format!("index `{idx}` exceeds bounds"))
            );
            assert_eq!(
                &src[note.span.start as usize..note.span.end as usize],
                src_arg
            );
            assert_eq!(
                error
                    .notes
                    .iter()
                    .any(|n| n.message.contains("index into second vector")),
                hint,
                "{src}: {error:?}"
            );
        }
    }
}

#[test]
fn shuffle_requires_a_comptime_known_mask() {
    let src = "fn f(m: [2]i32) void { _ = @shuffle(u8, [2]u8{ 1, 2 }, undefined, m); }
        export fn g() void { f(.{ 0, 1 }); }";
    let errors = analyze_source(src).expect_err(src);
    assert_eq!(errors[0].message, "unable to resolve comptime value");
    assert!(
        errors[0].notes[0]
            .message
            .contains("mask must be comptime-known")
    );
}

#[test]
fn reduce_checks_the_vector_and_operation_before_folding_or_lowering() {
    for (ty, value, op, want) in [
        ("u8", "3", "Add", "expected vector, found `u8`"),
        ("[2]u8", ".{ 1, 2 }", "Max", "expected vector"),
        (
            "@Vector(0, u8)",
            ".{}",
            "Add",
            "requires a vector with nonzero length",
        ),
        (
            "@Vector(2, bool)",
            ".{ true, false }",
            "Min",
            "requires integer or float operand",
        ),
        (
            "@Vector(2, f32)",
            ".{ 1.0, 2.0 }",
            "And",
            "requires integer or boolean operand",
        ),
    ] {
        for src in [
            format!("comptime {{ const x: {ty} = {value}; _ = @reduce(.{op}, x); }}"),
            format!(
                "fn f(x: {ty}) void {{ _ = @reduce(.{op}, x); }} export fn g() void {{ f({value}); }}"
            ),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    }
}

#[test]
fn cast_builtins_check_both_known_and_runtime_types() {
    for (ty, val, dst, call, want) in [
        (
            "u8",
            "1",
            "f32",
            "@floatCast(x)",
            "expected float or vector type",
        ),
        (
            "f32",
            "1.0",
            "u8",
            "@floatCast(x)",
            "expected float or vector type",
        ),
        (
            "f32",
            "1.0",
            "u8",
            "@intCast(x)",
            "expected integer or vector",
        ),
        (
            "u8",
            "1",
            "f32",
            "@intCast(x)",
            "expected integer or vector",
        ),
        ("u8", "1", "u8", "@enumFromInt(x)", "expected enum"),
        (
            "bool",
            "true",
            "enum { a, b }",
            "@enumFromInt(x)",
            "expected integer type",
        ),
    ] {
        for src in [
            format!("comptime {{ const x: {ty} = {val}; _ = @as({dst}, {call}); }}"),
            format!("export fn f(x: {ty}) void {{ _ = @as({dst}, {call}); }}"),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    }
}

#[test]
fn memset_needs_a_writable_sequence_of_known_length() {
    for src in [
        "comptime { var x: u32 = undefined; @memset(&x, 0); }",
        "export fn f() void { var x: u32 = undefined; @memset(&x, 0); }",
        "export fn f() void { comptime var x: u32 = undefined; @memset(&x, 0); }",
    ] {
        let errs = analyze_source(src).expect_err(src);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("not an indexable pointer")),
            "{src}: {errs:?}"
        );
    }
    let errs =
        analyze_source("export fn f(p: [*]u8) void { @memset(p, 0); }").expect_err("no length");
    assert!(
        errs.iter()
            .any(|e| e.message.contains("unknown @memset length")),
        "{errs:?}"
    );
    analyze_source("export fn f(p: *[4]u8) void { @memset(p, 1); @memset(p[1..], 0); }")
        .expect("array and slice");
}

#[test]
fn known_sized_arithmetic_rejects_illegal_results() {
    for (body, want) in [
        (
            "const a: u8 = 200; const b: u8 = 100; _ = a + b;",
            "overflow of integer type `u8` with value `300`",
        ),
        (
            "const v: @Vector(2, u8) = .{ 100, 100 }; _ = @reduce(.Add, v) + 100;",
            "overflow of integer type `u8` with value `300`",
        ),
        (
            "_ = @reduce(.Add, @Vector(2, u8){ 100, 100 }) + 100;",
            "overflow of integer type `u8` with value `300`",
        ),
        (
            "_ = @bitReverse(@as(u8, 1)) + 128;",
            "overflow of integer type `u8`",
        ),
        (
            "_ = @byteSwap(@as(u16, 255)) + 256;",
            "overflow of integer type `u16`",
        ),
        ("_ = @clz(@as(u8, 0)) + 8;", "overflow of integer type `u4`"),
        ("_ = @ctz(@as(u8, 0)) + 8;", "overflow of integer type `u4`"),
        (
            "_ = @popCount(@as(u8, 255)) + 8;",
            "overflow of integer type `u4`",
        ),
        (
            "_ = @reduce(.Add, @bitReverse(@Vector(2,u8){1,0})) + 128;",
            "overflow of integer type `u8`",
        ),
        (
            "_ = @intFromBool(@as(f32, 3) > @as(f32, 2)) + 1;",
            "overflow of integer type `u1`",
        ),
        (
            "_ = @intFromBool(@as(u160, 1) < @as(u160, 2)) + 1;",
            "overflow of integer type `u1`",
        ),
        (
            "const a: u8 = 10; const z: u8 = 0; _ = a / z;",
            "division by zero",
        ),
        (
            "const a: u16 = 300; _ = @as(u8, @intCast(a));",
            "cannot represent integer value `300`",
        ),
        ("const a: u8 = 0x81; _ = @shlExact(a, 1);", "shifted out"),
        ("const a: u8 = 3; _ = @mod(a, 0);", "division by zero"),
        (
            "const a: f32 = 7.0; _ = @divExact(a, 2.0);",
            "exact division produced remainder",
        ),
    ] {
        for src in [
            format!("comptime {{ {body} }}"),
            format!("export fn f() void {{ {body} }}"),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    }
}

#[test]
fn sized_arithmetic_keeps_runtime_and_wrapping_operations() {
    for body in [
        "return (a + b) / b;",
        "return @as(u8, @intCast(@as(u16, a) + b));",
        "return @shlExact(a, 1) +% @mod(a, b);",
        "return @bitReverse(a) +% @byteSwap(b) +% @popCount(a);",
        "const x: u8 = 200; const y: u8 = 100; return a +% b +% (x +% y) +% (x +| y);",
    ] {
        let src = format!("export fn f(a: u8, b: u8) u8 {{ {body} }}");
        analyze_source(&src).unwrap_or_else(|errs| panic!("{src}: {errs:?}"));
    }
    analyze_source("comptime { if (@divExact(-6.0, 2.0) != -3.0) @compileError(\"division\"); }")
        .expect("exact quotient");
}

#[test]
fn known_array_indices_are_checked_before_lowering() {
    for src in [
        "export fn f() void { const a = [_]u8{1,2,3}; const i: usize = 5; _ = a[i]; }",
        "export fn f() void { var a: [3]u8 = undefined; const i: u8 = 5; a[i] = 1; }",
        "comptime { const a = [_]u8{1, 2, 3}; _ = a[5]; }",
        "comptime { var a: [3]u8 = undefined; a[5] = 1; }",
    ] {
        let errs = analyze_source(src).expect_err(src);
        assert!(
            errs.iter()
                .any(|e| e.message.contains("index 5 outside array of length 3")),
            "{src}: {errs:?}"
        );
    }
    analyze_source("export fn f(a: *[3:0]u8) u8 { return a[3]; }").expect("sentinel");
}

#[test]
fn truncation_and_negation_observe_integer_signedness() {
    for (ty, init, operation, want) in [
        (
            "u16",
            "3",
            "@as(i8, @truncate(x))",
            "expected signed integer type",
        ),
        (
            "i16",
            "3",
            "@as(u8, @truncate(x))",
            "expected unsigned integer type",
        ),
        (
            "@Vector(2,u16)",
            "@splat(3)",
            "@as(@Vector(2,i8), @truncate(x))",
            "expected signed integer type",
        ),
        ("u8", "0", "-x", "negation of type `u8`"),
        ("@Vector(2,u8)", "@splat(1)", "-x", "negation of type"),
    ] {
        for src in [
            format!("comptime {{ const x: {ty} = {init}; _ = {operation}; }}"),
            format!(
                "fn f(x: {ty}) void {{ _ = {operation}; }} export fn g() void {{ f({init}); }}"
            ),
        ] {
            let errs = analyze_source(&src).expect_err(&src);
            assert!(
                errs.iter().any(|e| e.message.contains(want)),
                "{src}: {errs:?}"
            );
        }
    }
    analyze_source("export fn f(x: u16) u8 { return @truncate(-%x); }").expect("wrapping negation");
}

#[test]
fn branch_hints_are_first_statements_of_functions_or_branches() {
    for body in [
        "_ = 1; @branchHint(.likely);",
        "if (true) { _ = 1; @branchHint(.likely); }",
        "{ @branchHint(.cold); }",
        "@branchHint(.cold); @branchHint(.cold);",
        "_ = @branchHint(.cold);",
    ] {
        let src = format!("export fn f() void {{ {body} }}");
        let errs = analyze_source(&src).expect_err(&src);
        assert!(errs.iter().any(|e| e.message == "'@branchHint' must appear as the first statement in a function or conditional branch"), "{src}: {errs:?}");
    }
    for body in [
        "@branchHint(.cold);",
        "if (true) { @branchHint(.likely); } else { @branchHint(.unlikely); }",
        "switch (true) { true => { @branchHint(.likely); }, false => {} }",
        "while (false) { @branchHint(.unlikely); }",
    ] {
        let src = format!("export fn f() void {{ {body} }}");
        analyze_source(&src).unwrap_or_else(|errs| panic!("{src}: {errs:?}"));
    }
}

#[test]
fn empty_tuple_pointers_preserve_the_known_slice_length() {
    let source = r#"
        pub fn main() u8 {
            const ptr = &.{};
            const bytes: []const u8 = ptr;
            const empty: []const struct {} = ptr;
            const records: []align(64) const struct { x: u8 } = ptr;
            comptime if (bytes.len != 0 or empty.len != 0 or records.len != 0)
                @compileError("bad length");
            return 0;
        }
    "#;
    let program = crate::zig::compile_source(source).expect("empty slice coercions");
    assert_eq!(crate::Vm::new(program).run().expect("VM"), 0);
}

#[test]
fn a_labeled_switch_keeps_a_known_exit_after_runtime_dispatch() {
    let source = r#"
        const E = enum { a, b, c };
        const U = union(E) { a: u32, b: u16, c: u8 };
        fn dispatch(n: u8) bool {
            return s: switch (@as(u8, 0)) {
                0 => continue :s n,
                1 => break :s true,
                else => break :s false,
            };
        }
        pub fn main() u8 {
            if (!dispatch(1) or dispatch(2)) return 0;
            const selected = s: switch (@as(u32, 6)) {
                6...7 => break :s true,
                else => break :s false,
            };
            comptime if (!selected) @compileError("selection");
            var visits: u8 = 0;
            const ok = label: switch (U{ .a = 123 }) {
                else => |u| {
                    visits += 1;
                    const y: u32 = switch (u) { inline else => |n| n };
                    if (y == 456) break :label true;
                    continue :label .{ .b = 456 };
                },
            };
            comptime if (!ok) @compileError("result");
            return visits;
        }
    "#;
    let program = crate::zig::compile_source(source).expect("known exit");
    assert_eq!(crate::Vm::new(program).run().expect("VM"), 2);
}

#[test]
fn negating_inline_constants_preserves_effects_and_precision() {
    let source = r#"
        var calls: u32 = 0;
        inline fn bits() comptime_int {
            calls += 1;
            return 11;
        }
        inline fn maxExp() comptime_int {
            return (1 << (bits() - 1)) - 1;
        }
        fn convert(x: i32) i32 {
            const low = -maxExp() + 1;
            const bias = -(1 << (bits() - 1)) + 1;
            return x - low + bias;
        }
        pub fn main() u8 {
            const result = convert(43);
            if (calls != 2) return 1;
            return @intCast(result);
        }
    "#;
    let program = crate::zig::compile_source(source).expect("fold checked unary operands");
    assert_eq!(crate::Vm::new(program).run().expect("VM"), 42);
}

#[test]
fn memory_builtin_evaluates_a_comptime_destination_once() {
    let src = r#"
pub fn main() u8 {
    comptime var count: usize = 0;
    comptime var rows = [1][1]u8{.{ 0 }};
    @memset(&rows[blk: {
        count += 1;
        break :blk 0;
    }], 42);
    comptime if (count != 1 or rows[0][0] != 42) @compileError("wrong store");
    return rows[0][0];
}
"#;
    analyze_source(src).unwrap();
}

#[test]
fn an_inline_pointer_cannot_merge_comptime_storage_at_runtime() {
    let src = r#"
var byte: u8 = 0;
var flag: bool = false;
inline fn same(comptime p: *u8) *u8 {
    if (flag) return p;
    return &byte;
}
pub fn main() u8 {
    comptime var a: u8 = 0;
    same(&a).* = 42;
    return byte;
}
"#;
    let errors = analyze_source(src).unwrap_err();
    assert_eq!(
        errors[0].message,
        "runtime value contains reference to comptime var"
    );
    assert_eq!(errors[0].span.start as usize, src.find("p;").unwrap());
}
