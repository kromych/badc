use crate::{CStd, CompileOptions, Compiler, Target, diag::Code};

fn compile(src: &str) -> crate::Program {
    let opts = CompileOptions::default()
        .with_std(CStd(Some(202311)))
        .with_no_entry_point(true);
    Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn c23_namespaces_select_the_attribute_before_reading_its_operands() {
    let p = compile(
        r#"[[section("psec")]] int a = 1;
[[gnu::section("qsec")]] int b = 2;
[[vendor::section("rsec")]] int c = 3;
[[__gnu__::__section__("ssec")]] int d = 4;
[[clang::section("tsec")]] int e = 5;
[[section::unused, gnu::section("usec")]] int f = 6;
__attribute__((section("vsec"))) int g = 7;
[[gnu::unknown((1, 2), section("wsec")), maybe_unused]] int h = 8;"#,
    );
    for (name, section) in [
        ("a", None),
        ("b", Some("qsec")),
        ("c", None),
        ("d", Some("ssec")),
        ("e", None),
        ("f", Some("usec")),
        ("g", Some("vsec")),
        ("h", None),
    ] {
        let sym = p.symbols.iter().find(|s| s.name == name).unwrap();
        assert_eq!(sym.section_name.as_deref(), section, "{name}");
    }
    let expected = [
        (1, "section"),
        (3, "vendor::section"),
        (5, "clang::section"),
        (6, "section::unused"),
        (8, "gnu::unknown"),
    ];
    assert_eq!(p.warnings.len(), expected.len(), "{:?}", p.warnings);
    for (w, (line, name)) in p.warnings.iter().zip(expected) {
        assert_eq!(w.code, Code::ATTRIBUTES);
        assert_eq!(w.loc.as_ref().unwrap().line, line);
        assert_eq!(w.text, format!("unknown attribute `{name}` ignored"));
    }
}

#[test]
fn c23_unknown_statement_attribute_warns_once_and_skips_its_arguments() {
    for prefix in ["", "if (x)", "while (x)", "for (;;)"] {
        let p = compile(&format!(
            "int f(int x) {{ {prefix}\n[[unknown(hot, unused)]]\nx++; return x; }}"
        ));
        assert_eq!(p.warnings.len(), 1, "{:?}", p.warnings);
        assert_eq!(p.warnings[0].code, Code::ATTRIBUTES);
        assert_eq!(p.warnings[0].text, "unknown attribute `unknown` ignored");
    }
}

#[test]
fn c23_standard_attributes_have_no_prefix() {
    let p = compile(
        "[[deprecated(\"old\")]] int x;\n\
         [[__maybe_unused__]] static int y;\n\
         [[noreturn]] void halt(void);\n\
         [[nodiscard, unsequenced, reproducible]] int get(void);\n\
         [[clang::unavailable(\"message\")]] void removed(void);",
    );
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
}

#[test]
fn c23_attribute_prefix_requires_a_double_colon_and_name() {
    for spec in ["gnu:packed", "gnu::", "::packed", "gnu::other::packed"] {
        let src =
            format!("struct [[{spec}]] S {{ char x; int y; }}; int main(void) {{ return 0; }}");
        let err = Compiler::new(src).compile().err().expect(spec);
        assert!(
            err.diagnostics().iter().any(|d| d.code == Code::SYNTAX),
            "{spec}: {err}"
        );
    }
}
