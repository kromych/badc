//! Modula-2 frontend: lexer, arena-backed AST, recursive-descent parser,
//! semantic analyzer, and SSA IR lowering onto `badc::Program`.

pub mod ast;
pub mod diag;
pub mod dump;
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
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::{Program, Target};

pub use ast::{
    AstArena, BinaryOp, BlockBody, CaseBranch, CaseLabel, CompilationUnit, ConstDecl,
    ConstructorElement, Decl, DeclId, DeclKind, DefinitionModule, Designator, ElsifBranch, Export,
    Expr, ExprId, ExprKind, FieldList, FormalType, Ident, Import, LocalModule, ModuleBlock,
    ModuleUnit, ParamSection, ProcBlock, ProcBody, ProcDecl, ProcHeading, ProcTypeParam, QualIdent,
    Selector, Stmt, StmtId, StmtKind, Type, TypeDecl, TypeId, TypeKind, UnaryOp, UnitKind, VarDecl,
    VarSpec, Variant,
};
pub use diag::{ErrorKind, ParseError, to_c5_error};
pub use dump::dump_ast;
pub use hir::{TypedProc, TypedProgram};
pub use irgen::{lower_to_program, lower_to_program_named, lower_to_program_with_options};
pub use lexer::{LexOutput, lex, lex_with_defines, lex_with_defines_and_undefines};
pub use parser::{
    DEFAULT_MAX_NESTING_DEPTH, ParseOptions, ParseOutput, parse, parse_recovering,
    parse_with_options,
};
pub use sema::{analyze_modules, analyze_modules_opt, analyze_modules_with_external, analyze_unit};
pub use span::{LineCol, LineMap, Span};
pub use stdlib::{
    STDLIB_MODULE_NAMES, STDLIB_UNIT, is_stdlib_module, resolve_stdlib_modules,
    resolve_stdlib_modules_opt,
};
pub use token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};
pub use types::{IntWidth, M2Type, M2TypeId, M2TypeKind, ParamSig, ProcSig, RealWidth, TypeTable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileOptions {
    pub target: Target,
    pub parse: ParseOptions,
    pub use_stdlib: bool,
    pub runtime_checks: bool,
    /// Each parse unit's file name, by unit number
    /// ([`ParseOptions::with_unit`]), for the program's file table.
    pub source_names: Vec<(u32, String)>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            target: Target::host(),
            parse: ParseOptions::default(),
            use_stdlib: true,
            runtime_checks: true,
            source_names: Vec::new(),
        }
    }
}

impl CompileOptions {
    pub const fn for_target(target: Target) -> Self {
        Self {
            target,
            parse: ParseOptions::iso(),
            use_stdlib: true,
            runtime_checks: true,
            source_names: Vec::new(),
        }
    }

    pub const fn with_dialect(mut self, dialect: Dialect) -> Self {
        self.parse.dialect = dialect;
        self
    }

    pub const fn with_stdlib(mut self, enabled: bool) -> Self {
        self.use_stdlib = enabled;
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

pub fn compile_parsed_modules(
    def_units: &[CompilationUnit],
    impl_units: &[CompilationUnit],
    main_unit: &CompilationUnit,
    options: CompileOptions,
) -> Result<Program, Vec<ParseError>> {
    let (std_defs, std_impls) = if options.use_stdlib {
        resolve_stdlib_modules(def_units, impl_units, main_unit)?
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
    let typed = analyze_modules(&def_refs, &impl_refs, main_unit)?;
    Ok(lower_to_program_named(
        &typed,
        options.target,
        options.runtime_checks,
        &options.source_names,
    ))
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
    compile_parsed_modules(&def_units, &impl_units, &main_unit, options)
}
