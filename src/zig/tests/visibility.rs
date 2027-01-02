//! A declaration without `pub` is visible in its own file alone.

use super::*;

const LIB: &str = r#"const hidden = 5;
var state: u32 = 1;
fn secret() u32 {
    return hidden + S.inner + (S{}).get();
}
pub const S = struct {
    x: u32 = 1,
    const inner = 3;
    fn get(s: S) u32 {
        return s.x;
    }
    fn make() S {
        return .one;
    }
    const one: S = .{};
    pub const Open = struct {
        const deep = 4;
        pub const shown = 5;
    };
    pub fn seen(s: S) u32 {
        state += secret();
        return s.get() + make().x + inner + Open.deep;
    }
};
pub const E = enum {
    a,
    const first: E = .a;
};
pub fn G(comptime T: type) type {
    return struct {
        v: T,
        fn f(s: @This()) T {
            return s.v;
        }
    };
}
extern fn abs(x: c_int) c_int;
"#;

/// Compiles `root` with `LIB` as its module `lib`.
fn with_lib(root: &str, opts: &CompileOptions) -> Result<Program, Vec<ZigError>> {
    let mut graph = root_graph(root).expect("parse the root");
    let lib = add_module(
        &mut graph,
        "lib",
        "lib.zig",
        LIB,
        parse(LIB).expect("parse"),
    );
    add_dep(&mut graph, FileId(0), "lib", lib);
    compile_graph(graph, opts)
}

/// Each use names a declaration, and the error is at `^`: the use is checked
/// in code for the run time, and again in code for the compile time.
#[test]
fn a_declaration_without_pub_is_not_visible_from_another_file() {
    for (used, name, declared) in [
        ("_ = lib^.hidden;", "hidden", "const hidden"),
        ("lib^.state = 2;", "state", "var state"),
        ("_ = &lib^.state;", "state", "var state"),
        ("_ = lib^.secret();", "secret", "fn secret"),
        ("_ = &lib^.secret;", "secret", "fn secret"),
        ("_ = lib^.abs(1);", "abs", "fn abs"),
        ("_ = lib.S^.inner;", "inner", "const inner"),
        ("_ = lib.S.Open^.deep;", "deep", "const deep"),
        ("_ = lib.E^.first;", "first", "const first"),
        ("_ = (lib.S{})^.get();", "get", "fn get"),
        ("_ = (&lib.S{})^.get();", "get", "fn get"),
        ("_ = (lib.G(u8){ .v = 1 })^.f();", "f", "fn f"),
        ("const s: lib.S = .^make(); _ = s;", "make", "fn make"),
        ("const s: lib.S = .^one; _ = s;", "one", "const one"),
        ("const s: ?lib.S = .^one; _ = s;", "one", "const one"),
        ("const e: lib.E = .^first; _ = e;", "first", "const first"),
        ("_ = ^@field(lib, \"hidden\");", "hidden", "const hidden"),
        ("_ = ^@field(lib.S, \"inner\");", "inner", "const inner"),
        ("_ = @TypeOf(lib^.hidden);", "hidden", "const hidden"),
        ("_ = @call(.auto, lib^.secret, .{});", "secret", "fn secret"),
        ("_ = of(lib.S);", "inner", "const inner"),
    ] {
        for (open, close) in [("", ""), ("comptime {", "}")] {
            let text = format!(
                "const lib = @import(\"lib\");\nfn of(comptime T: type) u32 {{ return T{}.inner; }}\npub fn main() void {{ {open} {used} {close} }}\n",
                if used.contains('^') { "" } else { "^" }
            );
            let at = text.find('^').expect("a position");
            let errs = with_lib(&text.replace('^', ""), &CompileOptions::default())
                .expect_err("the declaration is private");
            let [e] = &errs[..] else {
                panic!("{used}: {errs:?}");
            };
            assert_eq!(e.message, format!("'{name}' is not marked 'pub'"), "{used}");
            assert_eq!(e.span.start as usize, at, "{used}");
            let note = &e.notes[0];
            assert_eq!(note.message, "declared here");
            assert_eq!(note.file.as_deref(), Some("lib.zig"));
            assert!(LIB[note.span.start as usize..].starts_with(declared));
        }
    }
}

/// The file of a container sees all of it, `@hasDecl` tells what is public,
/// and a value does not show a private declaration as a field.
#[test]
fn a_declaration_without_pub_is_visible_in_its_file() {
    let root = r#"const lib = @import("lib");
const Mine = struct {
    const inner = 2;
    const In = struct { const deep = 3; };
};
pub fn main() u8 {
    if (@hasDecl(lib, "hidden") or @hasDecl(lib.S, "inner") or !@hasDecl(lib.S, "seen")) return 1;
    if (@typeInfo(lib.S).@"struct".decl_names.len != 2) return 2;
    return @intCast(lib.S.seen(.{}) + lib.S.Open.shown + Mine.inner + Mine.In.deep);
}
"#;
    let prog = with_lib(root, &CompileOptions::default()).expect("compile");
    assert_eq!(vm(prog).run().expect("run"), 19);
    let root = "const lib = @import(\"lib\");\npub fn main() void { _ = (lib.S{}).inner; }\n";
    let errs = with_lib(root, &CompileOptions::default()).expect_err("no such field");
    assert!(errs[0].message.starts_with("no field named `inner`"));
}

/// The caller of `main` is in another file. An object can have a private
/// function of that name, and a module without a system needs no `main`.
#[test]
fn the_main_of_a_program_is_public() {
    for root in [
        "fn main() void {}\n",
        "export fn main() c_int { return 0; }\n",
        "fn main() callconv(.c) c_int { return 0; }\n",
    ] {
        let of = |target, mode| {
            let opts = CompileOptions::default();
            let opts = opts.with_target(target).with_output_mode(mode);
            with_lib(root, &opts).map(|_| ())
        };
        for target in [Target::LinuxX64, Target::WindowsAarch64, Target::Wasm32Wasi] {
            let errs = of(target, OutputMode::Exe).expect_err("a private main");
            assert_eq!(errs[0].message, "'main' is not marked 'pub'");
            assert!(root[errs[0].span.start as usize..].starts_with("fn main"));
        }
        of(Target::LinuxX64, OutputMode::Obj).expect("an object");
        of(Target::Wasm32, OutputMode::Exe).expect("a module");
    }
    let errs = with_lib(
        "pub const main = @import(\"lib\").secret;\n",
        &CompileOptions::default(),
    );
    assert_eq!(
        errs.expect_err("private")[0].message,
        "'secret' is not marked 'pub'"
    );
}
