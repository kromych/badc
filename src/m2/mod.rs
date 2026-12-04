//! Modula-2 frontend: lexer, arena-backed AST and recursive-descent parser.

pub mod ast;
pub mod diag;
pub mod dump;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod token;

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
pub use lexer::{LexOutput, lex, lex_with_defines, lex_with_defines_and_undefines};
pub use parser::{
    DEFAULT_MAX_NESTING_DEPTH, ParseOptions, ParseOutput, parse, parse_recovering,
    parse_with_options,
};
pub use span::{LineCol, LineMap, Span};
pub use token::{Dialect, IntRadix, Pragma, QuoteKind, Token, TokenKind};
