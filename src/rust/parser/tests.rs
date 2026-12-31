//! Tests of module files, macro names, and macro expansion on crates in memory.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::bridge::program;
use super::{CfgContext, CrateEnv, Next, ParseEnv, ParseHost};
use crate::badc_codegen::target::Target;
use crate::rust::ast::*;
use crate::rust::macro_names::{MacroKind, MacroNames, ProcMacro};
use crate::rust::span::{Origin, SourceMap};
use crate::rust::{LibrarySources, RustError};

/// Files by path, one variable, and procedural macros.
struct Host<'a> {
    files: BTreeMap<&'a str, &'a [u8]>,
}

impl ParseHost for Host<'_> {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        match path {
            "locked.rs" => Err("permission denied".into()),
            _ => Ok(self.files.get(path).map(|text| text.to_vec())),
        }
    }

    fn env(&self, key: &str) -> Option<String> {
        (key == "KNOWN").then(|| "value".into())
    }

    fn expand(
        &self,
        mac: &ProcMacro,
        request: &[u8],
        reply: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String> {
        let (function, input, item) = program::read(request);
        assert_eq!(function, mac.function);
        let message = match (function.as_str(), mac.kind) {
            // Gives its input as a string.
            ("show", MacroKind::Bang) => program::done(&format!("{input:?}")),
            ("same", MacroKind::Bang) => program::same(request),
            ("fail", _) => return Err("no reason".into()),
            // Keeps the item and declares a constant with what it saw.
            ("note", MacroKind::Attr) => {
                let seen = format!("{input} | {item}");
                program::done(&format!("{item} const NOTE: &str = {seen:?};"))
            }
            ("same_item", MacroKind::Attr) => program::done(&item.to_string()),
            ("derive_note" | "derive_note2", MacroKind::Derive) => {
                program::done(&format!("const DERIVED: &str = {input:?};"))
            }
            _ => return Err(format!("unexpected request for `{function}`")),
        };
        assert!(matches!(reply(&message), Next::Done));
        Ok(())
    }
}

/// A crate of procedural macros, one of which has the name of a macro of the standard library.
const MACROS: &str = "
    #[proc_macro] pub fn show(input: TokenStream) -> TokenStream { input }
    #[proc_macro] pub fn same(input: TokenStream) -> TokenStream { input }
    #[proc_macro] pub fn fail(input: TokenStream) -> TokenStream { input }
    #[proc_macro] pub fn cfg(input: TokenStream) -> TokenStream { input }
    #[proc_macro_attribute] pub fn note(a: TokenStream, b: TokenStream) -> TokenStream { b }
    #[proc_macro_attribute] pub fn same_item(a: TokenStream, b: TokenStream) -> TokenStream { b }
    #[proc_macro_derive(Note, attributes(helper))] pub fn derive_note(a: TokenStream) -> TokenStream { a }
    #[proc_macro_derive(Marked, attributes(note))] pub fn derive_note2(a: TokenStream) -> TokenStream { a }
";

/// Parses `files`, of which `main.rs` is the root and `<name>/lib.rs` those of other crates,
/// after `pm`, the crate `MACROS`.
fn parse(files: &[(&str, &str)]) -> Result<Crate, Vec<String>> {
    let bytes = files.iter().map(|(path, text)| (*path, text.as_bytes()));
    parse_bytes(bytes.collect())
}

fn parse_bytes(files: BTreeMap<&str, &[u8]>) -> Result<Crate, Vec<String>> {
    let sources = Rc::new(SourceMap::default());
    let show = |errors: Vec<RustError>| -> Vec<String> {
        let place = |e: &RustError| sources.place(e.span).unwrap_or_default();
        errors
            .iter()
            .map(|e| format!("{}: {}", place(e), e.message))
            .collect()
    };
    sources
        .add_library(&LibrarySources::default(), Target::host())
        .map_err(|e| show(e.into()))?;
    let names = MacroNames::new(&sources).map_err(|e| show(e.into()))?;
    let names = Rc::new(RefCell::new(names));
    let cfg = CfgContext::for_target(Target::LinuxAarch64);
    let host = Host { files };
    let parse_crate = |name: &str, path: &str, text: &str, origin: Origin| {
        let source = sources.add(path, text, origin)?;
        let mut env = CrateEnv::new(&sources, &names, cfg.clone());
        env.crate_name = Some(name.into());
        env.part = origin.into();
        if origin != Origin::Own {
            env.root = names.borrow_mut().crate_root(name);
            env.leaves_parts = true;
        }
        ParseEnv::new(env, Some(&host)).parse(&source)
    };
    let text = |path: &str| core::str::from_utf8(host.files[path]).unwrap();
    parse_crate("pm", "pm/lib.rs", MACROS, Origin::Extern).map_err(show)?;
    for path in host.files.keys().filter(|path| path.ends_with("/lib.rs")) {
        let name = path.trim_end_matches("/lib.rs");
        parse_crate(name, path, text(path), Origin::Extern).map_err(show)?;
    }
    parse_crate("main", "main.rs", text("main.rs"), Origin::Own).map_err(show)
}

/// The string and integer constants of a crate, with the names of their modules.
fn constants(items: &[Item], prefix: &str, out: &mut Vec<String>) {
    for item in items {
        match &item.kind {
            ItemKind::Const(c) => {
                let value = match &c.init.get().unwrap().kind {
                    ExprKind::StrLit(text) => format!("{text:?}"),
                    ExprKind::IntLit { value, .. } => format!("{value}"),
                    ExprKind::ByteStrLit(bytes) => format!("{bytes:?}"),
                    ExprKind::BoolLit(value) => format!("{value}"),
                    _ => "..".into(),
                };
                out.push(format!("{prefix}{} = {value}", c.name));
            }
            ItemKind::Mod(m) => constants(&m.items, &format!("{prefix}{}::", m.name), out),
            _ => {}
        }
        for block in &item.blocks {
            constants(&block.items, &format!("{prefix}{{}}::"), out);
        }
    }
}

#[track_caller]
fn check(files: &[(&str, &str)], expected: &[&str]) {
    let mut found = Vec::new();
    let parsed = parse(files).unwrap_or_else(|e| panic!("{e:#?}"));
    constants(&parsed.items, "", &mut found);
    assert_eq!(found, expected);
}

#[track_caller]
fn check_errors(files: &[(&str, &str)], expected: &[&str]) {
    assert_eq!(parse(files).err().unwrap_or_default(), expected);
}

#[test]
fn files_of_modules() {
    let c = "const C: &str = file!();";
    let files = [
        (
            "main.rs",
            "mod a; mod b; mod c { mod d; #[path = \"o.rs\"] mod e; }
             #[path = \"x/y.rs\"] mod p; #[path = \"dir\"] mod i { mod j; }",
        ),
        (
            "a.rs",
            "mod f; mod g { mod h; #[path = \"z.rs\"] mod z; } #[path = \"k.rs\"] mod k;",
        ),
        ("a/f.rs", c),
        ("a/g/h.rs", c),
        ("a/g/z.rs", c),
        ("k.rs", c),
        ("b/mod.rs", "mod f; mod g { mod h; }"),
        ("b/f.rs", c),
        ("b/g/h.rs", c),
        ("c/d.rs", c),
        ("c/o.rs", c),
        ("x/y.rs", "mod q;"),
        ("x/q.rs", c),
        ("dir/j.rs", c),
    ];
    let expected = [
        "a::f::C = \"a/f.rs\"",
        "a::g::h::C = \"a/g/h.rs\"",
        "a::g::z::C = \"a/g/z.rs\"",
        "a::k::C = \"k.rs\"",
        "b::f::C = \"b/f.rs\"",
        "b::g::h::C = \"b/g/h.rs\"",
        "c::d::C = \"c/d.rs\"",
        "c::e::C = \"c/o.rs\"",
        "p::q::C = \"x/q.rs\"",
        "i::j::C = \"dir/j.rs\"",
    ];
    check(&files, &expected);
}

/// The Reference: modules accept inner attributes, and `path` is one that has a meaning there.
#[test]
fn a_path_inside_of_a_module() {
    let main = "
        mod a { #![path = \"x\"] mod b; #[path = \"c.rs\"] mod d; mod e { mod f; } }
        #[path = \"y\"] mod g { #![path = \"unused\"] mod h; }
        mod i { #![cfg_attr(all(), path = \"z\")] mod j; }";
    let text = "const C: &str = file!();";
    let paths = ["x/b.rs", "x/c.rs", "x/e/f.rs", "y/h.rs", "z/j.rs"];
    let mut files = Vec::from(paths.map(|path| (path, text)));
    files.push(("main.rs", main));
    let expected = [
        "a::b::C = \"x/b.rs\"",
        "a::d::C = \"x/c.rs\"",
        "a::e::f::C = \"x/e/f.rs\"",
        "g::h::C = \"y/h.rs\"",
        "i::j::C = \"z/j.rs\"",
    ];
    check(&files, &expected);
}

#[test]
fn modules_without_one_readable_file() {
    let missing =
        "main.rs:1:1: file not found for module `a`: neither `a.rs` nor `a/mod.rs` exists";
    check_errors(&[("main.rs", "mod a;")], &[missing]);
    check_errors(
        &[("main.rs", "mod a;"), ("a.rs", ""), ("a/mod.rs", "")],
        &["main.rs:1:1: ambiguous file for module `a`: both `a.rs` and `a/mod.rs` exist"],
    );
    check_errors(
        &[("main.rs", "#[path = \"b.rs\"] mod a;")],
        &["main.rs:1:18: cannot read `b.rs`: there is no such file"],
    );
    check_errors(
        &[("main.rs", "mod locked;")],
        &["main.rs:1:1: cannot read `locked.rs`: permission denied"],
    );
    check_errors(
        &[("main.rs", "mod a;"), ("a.rs", "#[path = \"a.rs\"] mod b;")],
        &["a.rs:1:18: circular modules: a.rs -> a.rs"],
    );
    check_errors(
        &[
            ("main.rs", "mod a;"),
            ("a.rs", "\n#[path = \"b.rs\"] mod b;"),
            ("b.rs", "#[path = \"a.rs\"] mod a;"),
        ],
        &["b.rs:1:18: circular modules: a.rs -> b.rs -> a.rs"],
    );
    let bytes = BTreeMap::from([("main.rs", &b"mod a;"[..]), ("a.rs", b"\xff")]);
    let error = "main.rs:1:1: cannot read `a.rs`: it is not valid UTF-8";
    assert_eq!(parse_bytes(bytes).err().unwrap_or_default(), [error]);
}

#[test]
fn a_module_in_a_function_body_needs_a_path() {
    let files = [
        (
            "main.rs",
            "fn f() { #[path = \"a.rs\"] mod a; mod b { #[path = \"b.rs\"] mod c; } }",
        ),
        ("a.rs", "const C: &str = module_path!();"),
        ("b/b.rs", "const C: &str = module_path!();"),
    ];
    check(
        &files,
        &["{}::a::C = \"main::a\"", "{}::b::c::C = \"main::b::c\""],
    );
    check_errors(
        &[("main.rs", "fn f() { mod a; }"), ("a.rs", "")],
        &["main.rs:1:10: a module in a function body needs a `#[path]` to be in a file of its own"],
    );
}

#[test]
fn errors_name_the_file_that_has_them() {
    let files = [
        ("main.rs", "mod a;\nmod b;\nfn f() { 1 2 }"),
        ("a.rs", "\nfn f() -> {}"),
        ("b.rs", "fn f() { \"open }"),
    ];
    let errors = parse(&files).err().unwrap_or_default();
    let places: Vec<_> = errors
        .iter()
        .map(|e| e.split(": ").next().unwrap())
        .collect();
    assert_eq!(
        places,
        ["main.rs:3:12", "a.rs:2:11", "b.rs:1:10"],
        "{errors:#?}"
    );
}

#[test]
fn an_inner_attribute_disables_a_module() {
    let files = [
        (
            "main.rs",
            "mod a; mod b { #![cfg(any())] const C: u8 = 1; mod c; } const D: u8 = 2;",
        ),
        ("a.rs", "#![cfg(any())]\nmod missing;\nunknown!();"),
    ];
    check(&files, &["D = 2"]);
}

#[test]
fn included_files() {
    let files = [
        (
            "main.rs",
            "include!(\"gen/items.rs\"); mod a; const L: u32 = include!(\"gen/line.rs\");",
        ),
        (
            "gen/items.rs",
            "\nmod x; macro_rules! made { () => { 7 } }\nconst I: u32 = line!();",
        ),
        ("gen/x.rs", "const X: &str = file!();"),
        ("gen/line.rs", "\n\nline!()"),
        (
            "a.rs",
            "const M: u8 = made!(); const S: &str = include_str!(\"text\");
             const B: &[u8] = include_bytes!(\"text\");",
        ),
        ("text", "hi"),
    ];
    let expected = [
        "x::X = \"gen/x.rs\"",
        "I = 3",
        "a::M = 7",
        "a::S = \"hi\"",
        "a::B = [104, 105]",
        "L = 3",
    ];
    check(&files, &expected);
    for name in ["include", "include_str", "include_bytes"] {
        let text = format!("const C: &str = {name}!(\"none\");");
        let error = "main.rs:1:17: cannot read `none`: there is no such file";
        check_errors(&[("main.rs", &text)], &[error]);
    }
}

#[test]
fn environment_variables() {
    check(
        &[("main.rs", "const A: &str = env!(\"KNOWN\");")],
        &["A = \"value\""],
    );
    let missing = [
        (
            "env!(\"OTHER\")",
            "environment variable `OTHER` not defined at compile time",
        ),
        ("env!(\"OTHER\", \"set it\")", "set it"),
    ];
    for (call, message) in missing {
        let text = format!("const A: &str = {call};");
        check_errors(
            &[("main.rs", &text)],
            &[&format!("main.rs:1:17: {message}")],
        );
    }
}

#[test]
fn places_of_invocations() {
    let files = [
        (
            "main.rs",
            "macro_rules! at { () => { concat!(file!(), ':', line!(), ':', column!()) } }
macro_rules! of { ($e:expr) => { $e } }
\tconst A: &str = at!(); const \u{e9}: u32 = column!();
const B: u32 = of!(
    line!()); mod a { mod b { pub const P: &str = module_path!(); } } mod c;",
        ),
        ("c.rs", "const C: &str =\n at!();"),
    ];
    let expected = [
        "A = \"main.rs:3:18\"",
        "\u{e9} = 40",
        "B = 5",
        "a::b::P = \"main::a::b\"",
        "c::C = \"c.rs:2:2\"",
    ];
    check(&files, &expected);
}

/// A crate that exports macros in several ways.
const TOOLS: &str = "
    #[macro_export] macro_rules! exported { () => { $crate::helper!() } }
    #[macro_export] macro_rules! helper { () => { \"tools\" } }
    #[macro_export(local_inner_macros)] macro_rules! outer { () => { inner!() } }
    #[macro_export] macro_rules! inner { () => { \"tools::inner\" } }
    macro_rules! private { () => { \"private\" } }
    pub mod sub { pub use crate::exported as renamed; pub use pm::show; }
";

#[test]
fn macros_of_other_crates() {
    let text = "
        macro_rules! inner { () => { \"main::inner\" } }
        const A: &str = tools::exported!();
        const B: &str = tools::outer!();
        mod m { use tools::sub::renamed; const C: &str = renamed!(); }
        mod n { use tools::*; const D: &str = helper!(); }
        const E: &str = ::tools::sub::show!(a);
        const F: &str = inner!();";
    let expected = [
        "A = \"tools\"",
        "B = \"tools::inner\"",
        "m::C = \"tools\"",
        "n::D = \"tools\"",
        "E = \"a\"",
        "F = \"main::inner\"",
    ];
    check(&[("main.rs", text), ("tools/lib.rs", TOOLS)], &expected);
    for name in ["helper", "tools::private"] {
        let text = format!("const A: &str = {name}!();");
        let error = format!("main.rs:1:17: cannot find macro `{name}` in this scope");
        check_errors(&[("main.rs", &text), ("tools/lib.rs", TOOLS)], &[&error]);
    }
}

/// A group in a `use` without a path before it names other crates.
#[test]
fn a_macro_imported_through_a_reexported_crate() {
    let files = [
        ("facade/lib.rs", "pub use {pm, tools}; pub use {tools as other};"),
        ("tools/lib.rs", TOOLS),
        (
            "main.rs",
            "use facade::tools::{helper, sub}; use facade::other::inner;
             const A: &str = helper!(); const B: &str = facade::pm::show!(x); const C: &str = inner!();",
        ),
    ];
    check(
        &files,
        &["A = \"tools\"", "B = \"x\"", "C = \"tools::inner\""],
    );
}

#[test]
fn macro_use_of_a_crate() {
    let tools = ("tools/lib.rs", TOOLS);
    let main = "#[macro_use] extern crate tools; mod m { const A: &str = helper!(); }";
    check(&[("main.rs", main), tools], &["m::A = \"tools\""]);
    let main = "#[macro_use(inner)] extern crate tools; const A: &str = inner!();";
    check(&[("main.rs", main), tools], &["A = \"tools::inner\""]);
    let main = "#[macro_use(inner)] extern crate tools; const A: &str = helper!();";
    check_errors(
        &[("main.rs", main), tools],
        &["main.rs:1:57: cannot find macro `helper` in this scope"],
    );
}

#[test]
fn textual_scope() {
    let text = "
        macro_rules! m { () => { 1 } }
        const A: u8 = m!();
        mod inner {
            const B: u8 = m!();
            macro_rules! m { () => { 2 } }
            const C: u8 = m!();
        }
        const D: u8 = m!();
        #[macro_use] mod open { macro_rules! m { () => { 3 } } }
        const E: u8 = m!();
        mod file;
        const F: u8 = m!();
        fn f() { macro_rules! m { () => { 4 } } const G: u8 = 0; }
        const H: u8 = m!();";
    let file = "#![macro_use]\nmacro_rules! m { () => { 5 } }";
    let expected = [
        "A = 1",
        "inner::B = 1",
        "inner::C = 2",
        "D = 1",
        "E = 3",
        "F = 5",
        "{}::G = 0",
        "H = 5",
    ];
    check(&[("main.rs", text), ("file.rs", file)], &expected);
    // One module does not see the macros of another.
    let text = "mod a { macro_rules! m { () => { 1 } } } mod b { const A: u8 = m!(); }";
    check_errors(
        &[("main.rs", text)],
        &["main.rs:1:64: cannot find macro `m` in this scope"],
    );
}

#[test]
fn names_that_macros_of_the_standard_library_have() {
    let text = "
        mod a { macro_rules! concat { () => { 1 } } const A: u8 = concat!(); }
        mod b { const B: &str = concat!('x', 1, -2.5, true); }
        const C: &str = std::concat!(\"s\"); const D: &str = ::core::stringify!(a b);";
    check(
        &[("main.rs", text)],
        &[
            "a::A = 1",
            "b::B = \"x1-2.5true\"",
            "C = \"s\"",
            "D = \"a b\"",
        ],
    );
    // `cfg` of the crate `pm` is not in scope, `ready` needs an import, and a module that no
    // file belongs to does not count.
    check(
        &[("main.rs", "const A: bool = f(cfg!(all()), 1);")],
        &["A = .."],
    );
    let files = [
        ("main.rs", "const A: u8 = ready!(1);"),
        ("ready.rs", "macro_rules! ready {}"),
    ];
    check_errors(
        &files,
        &["main.rs:1:15: cannot find macro `ready` in this scope"],
    );
}

#[test]
fn items_that_macros_make() {
    let text = "
        late!(SECOND);
        macro_rules! define { ($name:ident, $value:expr) => {
            macro_rules! $name { () => { $value } }
        } }
        define!(made, \"made\");
        const A: &str = made!();
        mod m { use crate::exports::late; late!(late_item); }
        mod exports {
            macro_rules! late { ($n:ident) => { const L: &str = stringify!($n); } }
            pub(crate) use late;
        }
        #[macro_export] macro_rules! early { ($n:ident) => { const $n: &str = \"early\"; } }
        crate::define_late!();
        const B: &str = made_late!();
        #[macro_export] macro_rules! define_late { () => {
            macro_rules! made_late { () => { \"late\" } }
        } }";
    // Only modules, blocks, and exported macros have names that precede their definition.
    let error = "main.rs:2:9: cannot find macro `late` in this scope";
    check_errors(&[("main.rs", text)], &[error]);
    let text = text.replace("late!(SECOND);", "early!(FIRST);");
    let expected = [
        "FIRST = \"early\"",
        "A = \"made\"",
        "m::L = \"late_item\"",
        "B = \"late\"",
    ];
    check(&[("main.rs", &text)], &expected);
}

#[test]
fn imports_and_modules_in_blocks() {
    let text = "
        fn f() {
            const A: &str = helper!();
            use tools::helper;
            mod m { use tools::inner; pub const B: &str = inner!(); }
            macro_rules! import { () => { use tools::exported; const C: &str = exported!(); } }
            import!();
        }
        fn g() { const D: &str = helper!(); }";
    let files = [("main.rs", text), ("tools/lib.rs", TOOLS)];
    check_errors(
        &files,
        &["main.rs:9:34: cannot find macro `helper` in this scope"],
    );
    let text = text.replace("const D: &str = helper!();", "");
    let expected = [
        "{}::A = \"tools\"",
        "{}::m::B = \"tools::inner\"",
        "{}::C = \"tools\"",
    ];
    check(&[("main.rs", &text), ("tools/lib.rs", TOOLS)], &expected);
}

#[test]
fn a_macro_in_a_function_body_can_be_exported() {
    let text = "
        const A: u8 = crate::hidden!();
        mod m { impl T { fn f() { #[macro_export] macro_rules! hidden { () => { 9 } } } } }";
    check(&[("main.rs", text)], &["A = 9"]);
}

#[test]
fn procedural_macros_in_every_place() {
    let text = "
        use pm::{same, show};
        same! { const A: u8 = 1; mod m { const B: u8 = 2; macro_rules! late { () => { 3 } } } }
        const C: &str = show!(a::b => $x, >>= 'c' \"s\\n\" 0x1F_u8 r#type 'life);
        macro_rules! through { ($e:expr, $t:ty) => { show!($e $t) } }
        const D: &str = through!(1+2, Vec<u8>);
        type T = same!(u8);
        fn f(v: u8) { let same!(x) = v; same!(let y = 1; const E: u8 = 4;); same!(y); }";
    let expected = [
        "A = 1",
        "m::B = 2",
        "C = \"a :: b => $ x , >>= 'c' \\\"s\\\\n\\\" 0x1F_u8 r#type 'life\"",
        "D = \"\u{ab} 1 + 2 \u{bb} \u{ab} Vec < u8 > \u{bb}\"",
        "{}::E = 4",
    ];
    check(&[("main.rs", text)], &expected);
    check_errors(
        &[("main.rs", "const A: u8 = 1 + pm::fail!();")],
        &["main.rs:1:19: procedural macro `fail`: no reason"],
    );
}

/// An attribute sees the item as it is written, and a derive sees it without the derives up to
/// its own and without what `#[cfg]` disables.
#[test]
fn order_of_attributes_and_derives() {
    let text = "
        use pm::{Marked, Note, note};
        macro_rules! f { ($($t:tt)*) => { 1 } }
        mod a { use super::*; #[note(x y)] #[derive(Note, Clone)] #[repr(C)] struct S { #[cfg(any())] a: u8, b: u8 } }
        mod b { use super::*; #[derive(Clone, Note)] #[cfg_attr(all(), repr(C), note(z))] struct S; }
        mod c { use super::*; #[derive(Copy)] #[derive(Note)] #[derive(Clone)] #[repr(C)] struct S; }
        mod d { use super::*; #[derive(Note)] enum E { A = f!(#[$x] #[cfg(any())] 1) } }
        mod e { use super::*; #[derive(Note)] struct S<T: Into<u8>>(Vec<Vec<T>>, &'static &'static u8) where Vec<Vec<T>>: Sized; }
        mod f { use super::*; #[derive(Note)] struct S<T, #[cfg(any())] U: Into<Vec<u8>>>(T); }
        mod g { use super::*; #[derive(Clone, Marked)] #[note(q)] struct S; }
        macro_rules! derived { () => { #[derive($crate::Note)] struct S; #[derive(::pm::Marked)] struct T; } }
        mod i { derived!(); }
        mod h { use super::*; use pm::same_item; #[derive(Marked)] #[note(q)] #[same_item] struct S; }";
    let expected = [
        "a::DERIVED = \"# [ repr ( C ) ] struct S { b : u8 }\"",
        "a::NOTE = \"x y | # [ derive ( Note , Clone ) ] # [ repr ( C ) ] struct S { # [ cfg ( any ( ) ) ] a : u8 , b : u8 }\"",
        "b::NOTE = \"z | # [ repr ( C ) ] struct S ;\"",
        "b::DERIVED = \"# [ repr ( C ) ] # [ note ( z ) ] struct S ;\"",
        "c::DERIVED = \"# [ derive ( Clone ) ] # [ repr ( C ) ] struct S ;\"",
        "d::DERIVED = \"enum E { A = f ! ( # [ $ x ] # [ cfg ( any ( ) ) ] 1 ) }\"",
        "e::DERIVED = \"struct S < T : Into < u8 >> ( Vec < Vec < T >>, & 'static & 'static u8 ) where Vec < Vec < T >>: Sized ;\"",
        "f::DERIVED = \"struct S < T , > ( T ) ;\"",
        // The attribute belongs to the derive before it.
        "g::DERIVED = \"# [ note ( q ) ] struct S ;\"",
        "i::DERIVED = \"struct S ;\"",
        "i::DERIVED = \"struct T ;\"",
        "h::DERIVED = \"# [ note ( q ) ] # [ same_item ] struct S ;\"",
    ];
    check(&[("main.rs", text)], &expected);
    let text = "#[derive(Missing)] struct S;";
    check_errors(
        &[("main.rs", text)],
        &["main.rs:1:10: cannot find derive macro `Missing` in this scope"],
    );
}

#[test]
fn keywords_in_attributes() {
    let text = "
        #[cfg(true)] const A: u8 = 1;
        #[cfg(any(false, not(true)))] const B: u8 = 2;
        #[cfg_attr(true, unsafe(export_name = \"c\"))] static C: u8 = 3;";
    check(&[("main.rs", text)], &["A = 1"]);
    let parsed = parse(&[("main.rs", text)]).unwrap();
    assert_eq!(parsed.items[1].attrs[0].path, ["export_name"]);
}

#[test]
fn generic_arguments_after_a_separator() {
    let text = "
        trait T<A> { type B; }
        struct S<A: ::core::convert::Into::<u8>>(A) where A: T::<u8, B = u8>;
        impl T::<u8> for u8 { type B = u8; }
        fn f<A>(a: &dyn T::<u8, B = A>, b: &dyn Fn::(u8) -> u8) -> impl T::<u8> { 0 }";
    parse(&[("main.rs", text)]).unwrap();
}

#[test]
fn elements_that_a_macro_or_an_attribute_disables() {
    let text = "
        macro_rules! off { () => { #[cfg(any())] 5 } }
        const A: &[u8] = f(1, off!(), #[cfg(any())] 2, #[cfg(all())] 3);
        const B: u8 = cfg_select! { any() => 1, _ => { 2 } };
        cfg_select! { all() => { const C: u8 = 3; } _ => { missing!(); } }";
    check(&[("main.rs", text)], &["A = ..", "B = 2", "C = 3"]);
    let parsed = parse(&[("main.rs", text)]).unwrap();
    let ItemKind::Const(a) = &parsed.items[0].kind else {
        panic!("the first item is a constant");
    };
    let ExprKind::Call { args, .. } = &a.init.get().unwrap().kind else {
        panic!("the value is a call");
    };
    assert_eq!(args.len(), 2);
    let error = "main.rs:1:15: none of the predicates in this `cfg_select` evaluated to true";
    check_errors(
        &[("main.rs", "const A: u8 = cfg_select! { any() => 1 };")],
        &[error],
    );
}

#[test]
fn endless_expansions_end() {
    let checks = || {
        let text = "macro_rules! m { () => { m!(); } } m!();";
        let error = "main.rs:1:36: recursion limit reached while expanding `m!`";
        check_errors(&[("main.rs", text)], &[error]);
        let error = "main.rs:1:1: recursion limit reached while expanding `include!`";
        check_errors(&[("main.rs", "include!(\"main.rs\");")], &[error]);
    };
    let thread = std::thread::Builder::new().stack_size(64 << 20);
    thread.spawn(checks).unwrap().join().unwrap();
}

/// `<` and `<<` after the type of a cast begin its generic arguments, unless the type is a
/// substituted one.
#[test]
fn shifts_and_comparisons_after_a_cast() {
    let text = "macro_rules! m { ($t:ty) => { 1u8 as $t << 3 < 9 } } const A: bool = m!(u32);";
    check(&[("main.rs", text)], &["A = .."]);
    for operator in ["<", "<<"] {
        let text = format!("const A: bool = 3u8 as usize {operator} 5;");
        assert!(parse(&[("main.rs", &text)]).is_err(), "{operator}");
    }
}

#[test]
fn a_type_fragment_does_not_begin_a_path() {
    let rejected = [
        "$t::new()",
        "$t::A(1)",
        "$t { a: 1 }",
        "$t(1)",
        "{ let x: $t::X = 1; }",
        "match 1 { $t(x) => x }",
        "match 1 { $t { a } => a }",
    ];
    for body in rejected {
        let text = format!("macro_rules! m {{ ($t:ty) => {{ {body} }} }} const A: u8 = m!(P);");
        assert!(parse(&[("main.rs", &text)]).is_err(), "{body}");
    }
    let accepted = [
        "<$t>::B",
        "<$t as Tr>::f()",
        "<$t>::A(1)",
        "{ let x: <$t as Tr>::X = 1; }",
    ];
    for body in accepted {
        let text = format!("macro_rules! m {{ ($t:ty) => {{ {body} }} }} const A: u8 = m!(P);");
        check(&[("main.rs", &text)], &["A = .."]);
    }
}

#[test]
fn malformed_patterns() {
    let rejected = [
        "1..=",
        "P { .., }",
        "P { a: 1, .., }",
        "-(3)",
        "box x",
        "G<u8>(x)",
        "<u8 as T>::X(x)",
        "-K",
        "f(1).a",
    ];
    for pattern in rejected {
        let text = format!("fn f() {{ match 1 {{ {pattern} => 1, _ => 2 }}; }}");
        assert!(parse(&[("main.rs", &text)]).is_err(), "{pattern}");
    }
    let accepted = [
        // The syntax has `..` at each place.
        "..",
        "(.., ..)",
        "[.., a, ..]",
        "x @ ..",
        "n @ 1..=K",
        "n @ (5 | 6)",
        "ref n @ 7..",
        "mut n @ 1..",
        "S::<>(a, b)",
        "H::<u8> { a }",
        "G::<u8>::K",
        "<G<u8>>::K..=G::<u8>::L",
        "P { a: 1.. }",
        "(1.., 2)",
        "&(1..=3)",
        "P { #[cfg(any())] a: 1, b, .. }",
        "[a, .., b]",
        "[a, rest @ .., b]",
        "| 1 | 2",
    ];
    for pattern in accepted {
        let text = format!("fn f() {{ match 1 {{ {pattern} => 1, _ => 2 }}; }}");
        check(&[("main.rs", &text)], &[]);
    }
}

/// Each line of the file is a program, under the first error of its parse. The number before it is
/// the column of the error, `*` if the reference reports another place.
#[test]
fn verdicts_on_syntax() {
    let (mut wanted, mut wrong) = ("ok", Vec::new());
    for line in include_str!("syntax.txt").lines() {
        let Some(case) = line.strip_prefix(' ') else {
            wanted = line;
            continue;
        };
        let (column, program) = match wanted {
            "ok" => ("", case.trim_start()),
            _ => case.trim_start().split_once(' ').unwrap(),
        };
        let found = match parse(&[("main.rs", program)]) {
            Ok(_) => String::from("ok"),
            Err(errors) => {
                let (place, message) = errors[0].split_once(": ").unwrap();
                let is_there = column == "*" || place == format!("main.rs:1:{column}");
                match is_there {
                    true => format!("error: {message}"),
                    false => format!("{place}: {message}"),
                }
            }
        };
        if found != wanted {
            wrong.push(format!("{program}\n    {found}, not {wanted}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
