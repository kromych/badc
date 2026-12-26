//! Modula-2 frontend with a lexer, arena-backed AST, recursive-descent parser,
//! semantic analyzer, and SSA lowering to `badc::Program` for native code
//! and WebAssembly.

mod abi;
pub mod ast;
pub mod diag;
pub mod dump;
mod dwarf;
pub mod hir;
pub mod irgen;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

#[cfg(all(test, feature = "std"))]
mod compile_tests;
#[cfg(all(test, feature = "std"))]
mod debug_tests;
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::diag::{Diagnostic, Loc};
use crate::{Program, Target};

pub use ast::{
    AsmElement, AsmStmt, AsmString, AstArena, BinaryOp, BlockBody, CaseBranch, CaseLabel,
    CompilationUnit, ConstDecl, ConstructorElement, Decl, DeclId, DeclKind, DefinitionModule,
    Designator, ElsifBranch, Export, Expr, ExprId, ExprKind, FieldList, FormalType, Ident, Import,
    LocalModule, ModuleBlock, ModuleUnit, ParamSection, ProcBlock, ProcBody, ProcDecl, ProcHeading,
    ProcTypeParam, QualIdent, Selector, Stmt, StmtId, StmtKind, Type, TypeDecl, TypeId, TypeKind,
    UnaryOp, UnitKind, VarDecl, VarSpec, Variant,
};
pub use diag::{ErrorKind, ParseError, to_c5_error};
pub use dump::dump_ast;
pub use hir::{TypedProc, TypedProgram};
pub use irgen::{lower_to_program, lower_to_program_named, lower_to_program_with_options};
pub use lexer::{LexOutput, lex, lex_for_target, lex_with_defines, lex_with_defines_and_undefines};
pub use parser::{
    DEFAULT_MAX_NESTING_DEPTH, ParseOptions, ParseOutput, parse, parse_recovering,
    parse_with_options,
};
pub use sema::{
    analyze_modules, analyze_modules_for_target, analyze_modules_opt, analyze_modules_with_options,
    analyze_unit,
};
pub use span::{LineCol, LineMap, Span};
pub use stdlib::{
    STDLIB_MODULE_NAMES, STDLIB_UNIT, is_stdlib_module, resolve_stdlib_modules,
    resolve_stdlib_modules_for_target, resolve_stdlib_modules_opt,
};
pub use token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};
pub use types::{IntWidth, M2Type, M2TypeId, M2TypeKind, ParamSig, ProcSig, RealWidth, TypeTable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileOptions {
    /// The target lowered for. [`Self::for_target`] also names it to the
    /// conditional-compilation pragmas, through [`ParseOptions::target`].
    pub target: Target,
    pub parse: ParseOptions,
    pub use_stdlib: bool,
    /// Resolve opaque types through their implementations, as with gm2's
    /// `-fextended-opaque`. Disabled in all dialects by default.
    pub extended_opaque: bool,
    pub runtime_checks: bool,
    /// The image has the C library, through which a failed run-time check
    /// reports before the program exits. A driver, an EFI or a freestanding
    /// image has none, and a failed check traps there.
    pub hosted: bool,
    /// Each parse unit's file name, by unit number
    /// ([`ParseOptions::with_unit`]), for the program's file table.
    pub source_names: Vec<(u32, String)>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            parse: ParseOptions::iso().with_target(Target::host()),
            use_stdlib: true,
            extended_opaque: false,
            runtime_checks: true,
            hosted: true,
            source_names: Vec::new(),
        }
    }
}

impl CompileOptions {
    pub const fn for_target(target: Target) -> Self {
        Self {
            target,
            parse: ParseOptions::iso().with_target(target),
            use_stdlib: true,
            extended_opaque: false,
            runtime_checks: true,
            hosted: !matches!(target, Target::Wasm32 | Target::Wasm64),
            source_names: Vec::new(),
        }
    }

    /// See [`Self::hosted`].
    pub const fn with_hosted(mut self, hosted: bool) -> Self {
        self.hosted = hosted;
        self
    }

    pub const fn with_dialect(mut self, dialect: Dialect) -> Self {
        self.parse.dialect = dialect;
        self
    }

    pub const fn with_stdlib(mut self, enabled: bool) -> Self {
        self.use_stdlib = enabled;
        self
    }

    pub const fn with_extended_opaque(mut self, enabled: bool) -> Self {
        self.extended_opaque = enabled;
        self
    }

    pub const fn with_runtime_checks(mut self, enabled: bool) -> Self {
        self.runtime_checks = enabled;
        self
    }

    /// Name each parse unit's file; see [`Self::source_names`].
    pub fn with_source_names(mut self, names: Vec<(u32, String)>) -> Self {
        self.source_names = names;
        self
    }

    pub fn with_define(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.parse.defines.push((name.into(), value.into()));
        self
    }

    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.parse.defines = defines;
        self
    }

    pub fn with_undefine(mut self, name: impl Into<String>) -> Self {
        self.parse.undefines.push(name.into());
        self
    }

    pub fn with_undefines(mut self, undefines: Vec<String>) -> Self {
        self.parse.undefines = undefines;
        self
    }
}

pub fn compile(source: &str) -> Result<Program, Vec<ParseError>> {
    compile_with_options(source, CompileOptions::default())
}

pub fn compile_with_options(
    source: &str,
    options: CompileOptions,
) -> Result<Program, Vec<ParseError>> {
    compile_modules(&[], &[], source, options)
}

/// Compile parsed units into one program. Without a program module the
/// result is a library: the implementation modules' exported procedures and
/// their initializers, for a shared object, a bundle, an object file or an
/// image whose entry point a `["C"]` procedure names.
pub fn compile_parsed_modules(
    def_units: &[CompilationUnit],
    impl_units: &[CompilationUnit],
    main_unit: Option<&CompilationUnit>,
    options: CompileOptions,
) -> Result<Program, Vec<ParseError>> {
    let (std_defs, std_impls) = if options.use_stdlib {
        resolve_stdlib_modules_for_target(def_units, impl_units, main_unit, options.target)?
    } else {
        (Vec::new(), Vec::new())
    };
    let mut def_refs: Vec<&CompilationUnit> = Vec::with_capacity(std_defs.len() + def_units.len());
    for u in &std_defs {
        def_refs.push(u);
    }
    for u in def_units {
        def_refs.push(u);
    }
    let mut impl_refs: Vec<&CompilationUnit> =
        Vec::with_capacity(std_impls.len() + impl_units.len());
    for u in &std_impls {
        impl_refs.push(u);
    }
    for u in impl_units {
        impl_refs.push(u);
    }
    let typed = analyze_modules_with_options(&def_refs, &impl_refs, &[], main_unit, &options)?;
    let units: Vec<&CompilationUnit> = (def_refs.iter().chain(&impl_refs).copied())
        .chain(main_unit)
        .collect();
    let default_libs = link_pragmas(units.iter().copied())?;
    let mut program = lower_to_program_named(
        &typed,
        options.target,
        options.runtime_checks,
        options.hosted,
        &options.source_names,
    );
    program.default_libs = default_libs;
    program.warnings = warning_diagnostics(&typed, &units, &options.source_names);
    Ok(program)
}

/// `typed`'s warnings as diagnostics, each in the file `names` gives its unit.
fn warning_diagnostics(
    typed: &TypedProgram,
    units: &[&CompilationUnit],
    names: &[(u32, String)],
) -> Vec<Diagnostic> {
    let diagnostic = |w: &ParseError| {
        let unit = w.span.unit;
        let line = (units.iter().find(|u| u.span.unit == unit))
            .map_or(0, |u| u.line_map.line_of(w.span.start));
        let file = (names.iter().find(|(n, _)| *n == unit)).map_or("<modula2>", |(_, f)| f);
        let code = w.kind.diag_code();
        let loc = Loc::in_unit(file, line, w.span.start);
        Diagnostic::new(code, code.default_level(), Some(loc), w.message.clone())
    };
    typed.warnings.iter().map(diagnostic).collect()
}

/// The libraries the `<* LINK "name" {, "name"} *>` pragmas of the compiled
/// modules request, in order: an ISO 10514-1 pragma whose meaning the
/// standard leaves to the implementation, which a foreign definition module
/// uses to name the library its procedures come from. One in a skipped
/// conditional group does not count.
pub fn link_pragmas<'a>(
    units: impl Iterator<Item = &'a CompilationUnit>,
) -> Result<Vec<String>, Vec<ParseError>> {
    let mut out: Vec<String> = Vec::new();
    for p in units.flat_map(|u| &u.pragmas) {
        let Some(rest) = p.text.trim().strip_prefix("LINK") else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let bad = || {
            alloc::vec![ParseError::new(
                ErrorKind::Syntax,
                p.span,
                "`<* LINK *>` takes library names in quotes, separated by commas",
            )]
        };
        let names: Vec<&str> = rest.split(',').map(str::trim).collect();
        for n in names {
            let q = n
                .chars()
                .next()
                .filter(|&c| c == '"' || c == '\'')
                .ok_or_else(bad)?;
            let name = (n.strip_prefix(q).and_then(|s| s.strip_suffix(q)))
                .filter(|s| !s.is_empty() && !s.contains(q))
                .ok_or_else(bad)?;
            if !out.iter().any(|o| o == name) {
                out.push(String::from(name));
            }
        }
    }
    Ok(out)
}

pub fn compile_modules(
    defs: &[&str],
    impls: &[&str],
    main_source: &str,
    options: CompileOptions,
) -> Result<Program, Vec<ParseError>> {
    let mut def_units = Vec::with_capacity(defs.len());
    for &src in defs {
        def_units.push(parse_with_options(src, options.parse.clone())?);
    }
    let mut impl_units = Vec::with_capacity(impls.len());
    for &src in impls {
        impl_units.push(parse_with_options(src, options.parse.clone())?);
    }
    let main_unit = parse_with_options(main_source, options.parse.clone())?;
    compile_parsed_modules(&def_units, &impl_units, Some(&main_unit), options)
}
