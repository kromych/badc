//! Modula-2 frontend: lexer, arena-backed AST, recursive-descent parser,
//! semantic analyzer and the bundled standard library.

pub mod ast;
pub mod diag;
pub mod dump;
pub mod hir;
pub mod lexer;
pub mod parser;
pub mod sema;
pub mod span;
pub mod stdlib;
pub mod token;
pub mod types;

#[cfg(test)]
mod tests;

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
