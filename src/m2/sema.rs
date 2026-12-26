use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{
    BinaryOp, BlockBody, CaseLabel, CompilationUnit, ConstructorElement, DeclId, DeclKind,
    DefinitionModule, Designator, ExprId, ExprKind, FieldList, FormalType, Import, LocalModule,
    ModuleBlock, ModuleUnit, ProcBody, ProcDecl, ProcHeading, QualIdent, Selector, StmtId,
    StmtKind, TypeId, TypeKind, UnaryOp, UnitKind,
};
use super::diag::{ErrorKind, ParseError};
use super::hir::{
    ByteHighInfo, Callee, ConstVal, ExternPrim, GlobalId, GlobalVar, LocalId, LocalVar,
    OpenArraySource, OpenDimLen, ParamId, ParamVar, ProcId, StaticLinkSource, TypedArg,
    TypedAsmArg, TypedBinaryOp, TypedCaseBranch, TypedExpr, TypedExprKind, TypedLValue,
    TypedLValueKind, TypedProc, TypedProgram, TypedSetElem, TypedStmt, TypedStmtKind, TypedUnaryOp,
    UpvalueTarget,
};
use super::span::{LineMap, Span};
use super::stdlib::STDLIB_UNIT;
use super::token::{Dialect, Pragma};
use super::types::{
    IntWidth, M2TypeId, M2TypeKind, ParamSig, ProcSig, RealWidth, RecordField, Relating, Taken,
    TypeTable, VariantArm, VariantPart,
};
use crate::badc_codegen::Target;

mod asm;
mod binary;
mod builtins;
mod calls;
mod declarations;
mod designators;
mod expressions;
mod fold;
mod statements;
mod types;

const MAX_SEMA_ERRORS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Builtin {
    Abs,
    Cap,
    Chr,
    Cmplx,
    Convert,
    Dec,
    Dispose,
    Excl,
    Float,
    FloatS,
    FloatL,
    Halt,
    High,
    Im,
    Inc,
    Incl,
    Int,
    Len,
    Length,
    LFloat,
    Max,
    Min,
    New,
    Odd,
    Ord,
    Re,
    Size,
    Trunc,
    Val,
    SysAdr,
    SysCast,
    SysTSize,
    SysTBitSize,
    SysAddAdr,
    SysSubAdr,
    SysDifAdr,
    SysMakeAdr,
    SysRotate,
    SysShift,
    SysNewProcess,
    SysTransfer,
    SysIOTransfer,
    SysListen,
    SysFill,
    SysFunc,
}

/// The class of value an operand of a standard procedure takes (ISO
/// 10514-1, the standard functions and procedures).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operand {
    Ordinal,
    /// An ordinal value or a set of one word, whose ORD is its bit pattern
    /// (GNU Modula-2).
    OrdinalOrSet,
    Whole,
    Real,
    Scalar,
    Number,
    Numeric,
    Char,
    Complex,
}

impl Operand {
    fn describe(self) -> &'static str {
        match self {
            Operand::Ordinal => "an ordinal value",
            Operand::OrdinalOrSet => "an ordinal value or a one-word set",
            Operand::Whole => "a whole number",
            Operand::Real => "a real number",
            Operand::Scalar => "an ordinal or real value",
            Operand::Number => "a whole or real number",
            Operand::Numeric => "a whole, real or complex number",
            Operand::Char => "a character",
            Operand::Complex => "a complex number",
        }
    }
}

impl Builtin {
    /// The class of the value operand at `idx`; `None` for a type operand,
    /// a designator, or an operand the procedure checks itself.
    fn operand(self, idx: usize, gm2: bool) -> Option<Operand> {
        Some(match (self, idx) {
            (Builtin::Inc | Builtin::Dec, 1) if gm2 => Operand::Ordinal,
            (Builtin::Abs, 0) => Operand::Numeric,
            (Builtin::Cap, 0) => Operand::Char,
            (Builtin::Chr | Builtin::Odd, 0) => Operand::Whole,
            (Builtin::Float | Builtin::LFloat, 0) => Operand::Number,
            (Builtin::FloatS | Builtin::FloatL, 0) => Operand::Scalar,
            (Builtin::Int, 0) => Operand::Scalar,
            (Builtin::Trunc, 0) => Operand::Real,
            (Builtin::Ord, 0) => Operand::OrdinalOrSet,
            (Builtin::Inc | Builtin::Dec, 1) => Operand::Whole,
            (Builtin::Re | Builtin::Im, 0) => Operand::Complex,
            (Builtin::Cmplx, 0 | 1) => Operand::Real,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Builtin::Abs => "ABS",
            Builtin::Cap => "CAP",
            Builtin::Chr => "CHR",
            Builtin::Cmplx => "CMPLX",
            Builtin::Convert => "CONVERT",
            Builtin::Dec => "DEC",
            Builtin::Float => "FLOAT",
            Builtin::FloatS => "FLOATS",
            Builtin::FloatL => "FLOATL",
            Builtin::Im => "IM",
            Builtin::Inc => "INC",
            Builtin::Int => "INT",
            Builtin::LFloat => "LFLOAT",
            Builtin::Odd => "ODD",
            Builtin::Ord => "ORD",
            Builtin::Re => "RE",
            Builtin::Trunc => "TRUNC",
            Builtin::Val => "VAL",
            _ => "the standard procedure",
        }
    }
}

#[derive(Debug, Clone)]
enum Sym {
    Type(M2TypeId),
    Const {
        val: ConstVal,
        ty: M2TypeId,
        /// The import named the enumeration type and omitted this member.
        implicit_variant: bool,
    },
    Global {
        id: GlobalId,
        ty: M2TypeId,
    },
    Local {
        proc: ProcId,
        id: LocalId,
        ty: M2TypeId,
    },
    Param {
        proc: ProcId,
        id: ParamId,
        is_var: bool,
        ty: M2TypeId,
    },
    Proc(ProcId),
    Extern(ExternPrim),
    Foreign {
        symbol: String,
        sig: ProcSig,
        is_variadic: bool,
        c_abi: bool,
        c_escapes: bool,
        default_arg: Option<ConstVal>,
    },
    Module(usize),
    SelfModule,
    Builtin(Builtin),
    /// A field of the record a WITH statement opens, addressed through the
    /// statement's saved designator address.
    WithField {
        base_local: LocalId,
        rec_ty: M2TypeId,
        index: usize,
    },
}

impl Sym {
    fn constant(val: ConstVal, ty: M2TypeId) -> Self {
        Self::Const {
            val,
            ty,
            implicit_variant: false,
        }
    }

    fn imported(mut self, implicit: bool) -> Self {
        if let Self::Const {
            implicit_variant, ..
        } = &mut self
        {
            *implicit_variant = implicit;
        }
        self
    }
}

#[derive(Debug, Clone, Default)]
struct ModuleExports {
    name: String,
    items: BTreeMap<String, Sym>,
    /// Every declaration of a definition module, exported or not, which its
    /// implementation module sees.
    def_decls: BTreeMap<String, Sym>,
    /// A definition module's imports, which its implementation module sees.
    def_imports: Vec<Import>,
    /// A definition module declared foreign: its procedures have C names.
    foreign: bool,
}

#[derive(Debug, Clone)]
struct ProcCtx {
    id: ProcId,
    depth: u32,
    return_type: Option<M2TypeId>,
    is_main: bool,
    in_except: bool,
    loop_depth: u32,
}

pub fn analyze_unit(unit: &CompilationUnit) -> Result<TypedProgram, Vec<ParseError>> {
    analyze_modules(&[], &[], unit)
}

pub fn analyze_modules(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    main: &CompilationUnit,
) -> Result<TypedProgram, Vec<ParseError>> {
    analyze_modules_opt(defs, impls, Some(main))
}

/// Where a list of declarations is bound. A procedure body or a local
/// module starts a new block even inside an implementation for C.
#[derive(Clone, Copy)]
enum DeclarationScope<'a> {
    Block,
    Implementation {
        declarations: &'a BTreeMap<String, Sym>,
        foreign: bool,
    },
    /// The definition has an implementation in this compilation.
    Definition {
        c_names: bool,
    },
    /// GNU Modula-2 reads constant string arguments to a FOR "C" procedure
    /// with C escape sequences.
    ForeignC {
        c_escapes: bool,
    },
    ExternM2,
}

impl DeclarationScope<'_> {
    fn is_definition(self) -> bool {
        matches!(
            self,
            Self::Definition { .. } | Self::ForeignC { .. } | Self::ExternM2
        )
    }

    fn external(self) -> bool {
        matches!(self, Self::ForeignC { .. } | Self::ExternM2)
    }
}

/// [`analyze_modules_for_target`] for the host target.
pub fn analyze_modules_opt(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    main: Option<&CompilationUnit>,
) -> Result<TypedProgram, Vec<ParseError>> {
    analyze_modules_for_target(defs, impls, main, Target::host())
}

/// Analyze the units for `target`, whose registers an ASM statement names.
pub fn analyze_modules_for_target(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    main: Option<&CompilationUnit>,
    target: Target,
) -> Result<TypedProgram, Vec<ParseError>> {
    analyze_modules_with_options(
        defs,
        impls,
        &[],
        main,
        &super::CompileOptions::for_target(target),
    )
}

/// Analyze already parsed units using the target and opaque-type policy in
/// `options`. Each unit already carries its own dialect. For separate
/// compilation `imported_types` supplies implementations that complete
/// opaque types without defining their procedures or globals here.
pub fn analyze_modules_with_options(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    imported_types: &[&CompilationUnit],
    main: Option<&CompilationUnit>,
    options: &super::CompileOptions,
) -> Result<TypedProgram, Vec<ParseError>> {
    let target = options.target;
    let dialect = (main.into_iter().chain(impls.iter().copied()))
        .chain(defs.iter().copied())
        .find(|u| u.span.unit != STDLIB_UNIT)
        .map_or(Dialect::default(), |u| u.dialect);
    // A definition may use an opaque type by value in a record, array,
    // or SIZE expression before we have seen its implementation. Recheck
    // those declarations if a completion changed the assumed layout.
    let mut layouts = BTreeMap::new();
    let mut pass = 0;
    let (mut sema, pending) = loop {
        let mut sema = Sema::new(target, dialect);
        sema.types.extended_opaque = options.extended_opaque;
        sema.opaque_layouts = layouts;
        let pending = prepare_modules(&mut sema, defs, impls, imported_types, main);
        if !options.extended_opaque || !sema.opaque_layout_changed(pass) {
            break (sema, pending);
        }
        layouts = sema.opaque_layouts;
        pass += 1;
    };
    for (u, im, scope) in pending {
        sema.check_implementation_body(u, im, scope);
    }

    let main_proc = match main {
        Some(m) => match &m.kind {
            UnitKind::Program(pm) => Some(sema.check_program_module(m, pm)),
            _ => {
                sema.error(
                    ErrorKind::Semantic,
                    m.span,
                    "entry compilation unit must be a program MODULE",
                );
                None
            }
        },
        None => None,
    };

    sema.propagate_static_links();
    sema.types.opaque_view = None;

    if sema.error_count == 0 {
        Ok(TypedProgram {
            types: sema.types,
            globals: sema.globals,
            procs: sema.procs,
            init_procs: sema.init_procs,
            defined_elsewhere: sema.defined_elsewhere,
            finally_procs: sema.finally_procs,
            main_proc,
            uses_exceptions: sema.uses_exceptions,
            uses_args: sema.uses_args,
            uses_protection: sema.uses_protection,
            uses_termination: sema.uses_termination,
            warnings: sema.diagnostics,
        })
    } else {
        Err(sema.diagnostics)
    }
}

fn prepare_modules<'a>(
    sema: &mut Sema,
    defs: &[&CompilationUnit],
    impls: &[&'a CompilationUnit],
    imported_types: &[&'a CompilationUnit],
    main: Option<&CompilationUnit>,
) -> Vec<(&'a CompilationUnit, &'a ModuleUnit, ImplementationScope)> {
    sema.register_system_module();
    sema.register_runtime_module();
    for u in (main.into_iter().chain(impls.iter().copied())).chain(defs.iter().copied()) {
        for p in u.pragmas.iter().filter(|p| !p.evaluated) {
            sema.unknown_pragma(u.dialect, p);
        }
    }

    let mut def_mods: Vec<(usize, &CompilationUnit, &DefinitionModule)> = Vec::new();
    for &u in defs {
        match &u.kind {
            UnitKind::Definition(dm) => {
                let mid = sema.alloc_module(dm.name.name.clone());
                def_mods.push((mid, u, dm));
            }
            _ => sema.error(
                ErrorKind::Semantic,
                u.span,
                "expected a DEFINITION MODULE in definition list",
            ),
        }
    }

    let mut impl_list: Vec<(&CompilationUnit, &ModuleUnit)> = Vec::new();
    let mut impl_names: BTreeSet<&str> = BTreeSet::new();
    for (index, &u) in impls.iter().chain(imported_types).enumerate() {
        match &u.kind {
            UnitKind::Implementation(im) => {
                if index < impls.len() {
                    impl_names.insert(im.name.name.as_str());
                }
                impl_list.push((u, im));
            }
            _ => sema.error(
                ErrorKind::Semantic,
                u.span,
                "expected an IMPLEMENTATION MODULE in implementation list",
            ),
        }
    }

    let def_order = topo_order(
        def_mods.len(),
        |i| def_mods[i].2.name.name.as_str(),
        |i| import_names(&def_mods[i].2.imports),
    );
    for idx in def_order {
        let (mid, u, dm) = def_mods[idx];
        let scope = if impl_names.contains(dm.name.name.as_str()) {
            DeclarationScope::Definition {
                c_names: dm.foreign,
            }
        } else if dm.foreign {
            DeclarationScope::ForeignC {
                c_escapes: dm.for_c && sema.dialect.gm2(),
            }
        } else {
            DeclarationScope::ExternM2
        };
        sema.check_definition_module(mid, u, dm, scope);
    }

    let def_imports_by_name: BTreeMap<&str, Vec<&str>> = def_mods
        .iter()
        .map(|(_, _, dm)| (dm.name.name.as_str(), import_names(&dm.imports)))
        .collect();
    let impl_order = topo_order(
        impl_list.len(),
        |i| impl_list[i].1.name.name.as_str(),
        |i| {
            let mut deps = import_names(&impl_list[i].1.imports);
            if let Some(d) = def_imports_by_name.get(impl_list[i].1.name.name.as_str()) {
                deps.extend(d.iter().copied());
            }
            deps
        },
    );
    // An implementation may use an opaque type from another module in
    // the same import cycle. Complete all such types before any body
    // inspects them, retaining the original initialization order.
    let mut pending = Vec::new();
    for idx in impl_order {
        let (u, im) = impl_list[idx];
        if let Some(scope) = sema.prepare_implementation_module(u, im, idx >= impls.len()) {
            if sema.types.extended_opaque {
                pending.push((u, im, scope));
            } else {
                sema.check_implementation_body(u, im, scope);
            }
        }
    }
    pending
}

struct ImplementationScope {
    symbols: BTreeMap<String, Sym>,
    priority: Option<i64>,
}

struct Sema {
    types: TypeTable,
    opaque_layouts: BTreeMap<(String, String), (u64, u64)>,
    opaque_decls: Vec<(M2TypeId, Span)>,
    /// The names an implementation module sees through its definition
    /// module's imports; its own import of one rebinds it.
    def_import_names: BTreeSet<String>,
    globals: Vec<GlobalVar>,
    procs: Vec<TypedProc>,
    init_procs: Vec<ProcId>,
    defined_elsewhere: BTreeSet<String>,
    finally_procs: Vec<ProcId>,
    modules: Vec<ModuleExports>,
    module_by_name: BTreeMap<String, usize>,
    scopes: Vec<BTreeMap<String, Sym>>,
    universe: BTreeMap<String, Sym>,
    proc_stack: Vec<ProcCtx>,
    /// Errors and warnings in the order they were reported.
    diagnostics: Vec<ParseError>,
    error_count: usize,
    /// Nonzero while a constant expression is checked.
    forming_constant: u32,
    prefix_stack: Vec<String>,
    uses_exceptions: bool,
    uses_args: bool,
    uses_protection: bool,
    uses_termination: bool,
    current_module_priority: Option<i64>,
    defer_inline_pointers: bool,
    deferred_ptr_targets: Vec<(M2TypeId, TypeId, Span)>,
    layout_done: BTreeSet<M2TypeId>,
    /// gm2's subranges without a host type, and the results of their arithmetic.
    unhosted: BTreeSet<M2TypeId>,
    /// The unhosted subrange spanning all of each host type.
    unhosted_full: BTreeMap<M2TypeId, M2TypeId>,
    /// The compilation's dialect: that of the units given, whose rules
    /// apply to the bundled library modules a program imports too.
    dialect: Dialect,
    /// The target an ASM statement's constraints and clobbers name.
    target: Target,
}

impl Sema {
    fn new(target: Target, dialect: Dialect) -> Self {
        let types = TypeTable::for_dialect(target, dialect);
        let mut universe = BTreeMap::new();
        universe.insert(String::from("BOOLEAN"), Sym::Type(types.ty_boolean));
        universe.insert(String::from("CHAR"), Sym::Type(types.ty_char));
        universe.insert(String::from("SHORTINT"), Sym::Type(types.ty_shortint));
        universe.insert(String::from("INTEGER"), Sym::Type(types.ty_integer));
        universe.insert(String::from("LONGINT"), Sym::Type(types.ty_longint));
        universe.insert(String::from("SHORTCARD"), Sym::Type(types.ty_shortcard));
        universe.insert(String::from("CARDINAL"), Sym::Type(types.ty_cardinal));
        universe.insert(String::from("LONGCARD"), Sym::Type(types.ty_longcard));
        universe.insert(String::from("INTEGER8"), Sym::Type(types.ty_shortint));
        universe.insert(String::from("INTEGER16"), Sym::Type(types.ty_int16));
        universe.insert(String::from("INTEGER32"), Sym::Type(types.ty_integer));
        universe.insert(String::from("INTEGER64"), Sym::Type(types.ty_longint));
        universe.insert(String::from("CARDINAL8"), Sym::Type(types.ty_shortcard));
        universe.insert(String::from("CARDINAL16"), Sym::Type(types.ty_card16));
        universe.insert(String::from("CARDINAL32"), Sym::Type(types.ty_cardinal));
        universe.insert(String::from("CARDINAL64"), Sym::Type(types.ty_longcard));
        universe.insert(String::from("SHORTREAL"), Sym::Type(types.ty_shortreal));
        universe.insert(String::from("REAL"), Sym::Type(types.ty_real));
        universe.insert(String::from("LONGREAL"), Sym::Type(types.ty_longreal));
        universe.insert(
            String::from("SHORTCOMPLEX"),
            Sym::Type(types.ty_shortcomplex),
        );
        universe.insert(String::from("COMPLEX"), Sym::Type(types.ty_complex));
        universe.insert(String::from("LONGCOMPLEX"), Sym::Type(types.ty_longcomplex));
        universe.insert(String::from("BITSET"), Sym::Type(types.ty_bitset));
        universe.insert(String::from("PROC"), Sym::Type(types.ty_proc));
        universe.insert(
            String::from("TRUE"),
            Sym::constant(ConstVal::Bool(true), types.ty_boolean),
        );
        universe.insert(
            String::from("FALSE"),
            Sym::constant(ConstVal::Bool(false), types.ty_boolean),
        );
        universe.insert(
            String::from("NIL"),
            Sym::constant(ConstVal::Nil, types.ty_nil),
        );
        for (name, b) in [
            ("ABS", Builtin::Abs),
            ("CAP", Builtin::Cap),
            ("CHR", Builtin::Chr),
            ("CMPLX", Builtin::Cmplx),
            ("DEC", Builtin::Dec),
            ("DISPOSE", Builtin::Dispose),
            ("EXCL", Builtin::Excl),
            ("FLOAT", Builtin::Float),
            ("HALT", Builtin::Halt),
            ("HIGH", Builtin::High),
            ("IM", Builtin::Im),
            ("INC", Builtin::Inc),
            ("INCL", Builtin::Incl),
            ("INT", Builtin::Int),
            ("LEN", Builtin::Len),
            ("LENGTH", Builtin::Length),
            ("LFLOAT", Builtin::LFloat),
            ("MAX", Builtin::Max),
            ("MIN", Builtin::Min),
            ("NEW", Builtin::New),
            ("ODD", Builtin::Odd),
            ("ORD", Builtin::Ord),
            ("RE", Builtin::Re),
            ("SIZE", Builtin::Size),
            ("TRUNC", Builtin::Trunc),
            ("VAL", Builtin::Val),
        ] {
            universe.insert(String::from(name), Sym::Builtin(b));
        }
        if dialect.gm2() {
            universe.insert(String::from("CONVERT"), Sym::Builtin(Builtin::Convert));
            universe.insert(String::from("FLOATS"), Sym::Builtin(Builtin::FloatS));
            universe.insert(String::from("FLOATL"), Sym::Builtin(Builtin::FloatL));
        }

        Self {
            types,
            opaque_layouts: BTreeMap::new(),
            opaque_decls: Vec::new(),
            globals: Vec::new(),
            procs: Vec::new(),
            init_procs: Vec::new(),
            defined_elsewhere: BTreeSet::new(),
            finally_procs: Vec::new(),
            def_import_names: BTreeSet::new(),
            modules: Vec::new(),
            module_by_name: BTreeMap::new(),
            scopes: Vec::new(),
            universe,
            proc_stack: Vec::new(),
            diagnostics: Vec::new(),
            error_count: 0,
            forming_constant: 0,
            prefix_stack: Vec::new(),
            uses_exceptions: false,
            uses_args: false,
            uses_protection: false,
            uses_termination: false,
            current_module_priority: None,
            defer_inline_pointers: false,
            deferred_ptr_targets: Vec::new(),
            layout_done: BTreeSet::new(),
            unhosted: BTreeSet::new(),
            unhosted_full: BTreeMap::new(),
            dialect,
            target,
        }
    }

    fn register_system_module(&mut self) {
        let mid = self.alloc_module(String::from("SYSTEM"));
        let mut items = BTreeMap::new();
        items.insert(String::from("ADDRESS"), Sym::Type(self.types.ty_address));
        items.insert(String::from("PROCESS"), Sym::Type(self.types.ty_address));
        items.insert(String::from("WORD"), Sym::Type(self.types.ty_word));
        items.insert(String::from("WORD16"), Sym::Type(self.types.ty_word16));
        items.insert(String::from("WORD32"), Sym::Type(self.types.ty_word32));
        items.insert(String::from("WORD64"), Sym::Type(self.types.ty_word64));
        items.insert(String::from("BYTE"), Sym::Type(self.types.ty_byte));
        items.insert(String::from("LOC"), Sym::Type(self.types.ty_byte));
        items.insert(
            String::from("CARDINAL8"),
            Sym::Type(self.types.ty_shortcard),
        );
        items.insert(String::from("CARDINAL16"), Sym::Type(self.types.ty_card16));
        items.insert(
            String::from("CARDINAL32"),
            Sym::Type(self.types.ty_cardinal),
        );
        items.insert(
            String::from("CARDINAL64"),
            Sym::Type(self.types.ty_longcard),
        );
        items.insert(String::from("INTEGER8"), Sym::Type(self.types.ty_shortint));
        items.insert(String::from("INTEGER16"), Sym::Type(self.types.ty_int16));
        items.insert(String::from("INTEGER32"), Sym::Type(self.types.ty_integer));
        items.insert(String::from("INTEGER64"), Sym::Type(self.types.ty_longint));
        items.insert(String::from("REAL32"), Sym::Type(self.types.ty_real32));
        items.insert(String::from("REAL64"), Sym::Type(self.types.ty_real64));
        items.insert(
            String::from("COMPLEX32"),
            Sym::Type(self.types.ty_complex32),
        );
        items.insert(
            String::from("COMPLEX64"),
            Sym::Type(self.types.ty_complex64),
        );
        for (name, hi, width, sz) in [
            ("BITSET8", 7i128, IntWidth::I8, 1u64),
            ("BITSET16", 15i128, IntWidth::I16, 2u64),
            ("BITSET32", 31i128, IntWidth::I32, 4u64),
        ] {
            let sub = self.types.add(
                M2TypeKind::Subrange {
                    packed: false,
                    base: self.types.ty_cardinal,
                    low: 0,
                    high: hi,
                },
                4,
                4,
            );
            let set_ty = self.types.add(
                M2TypeKind::Set {
                    base: sub,
                    low: 0,
                    high: hi,
                    packed: true,
                    width,
                    words: 1,
                },
                sz,
                sz,
            );
            items.insert(String::from(name), Sym::Type(set_ty));
            if let Some(short) = name.strip_prefix("BIT") {
                items.insert(String::from(short), Sym::Type(set_ty));
            }
        }
        items.insert(String::from("BITSET64"), Sym::Type(self.types.ty_bitset));
        // C-interop SYSTEM type aliases (`int`, `unsigned`, `size_t`, `INTn`, `CARDn`, `BOOLn`).
        items.insert(String::from("int"), Sym::Type(self.types.ty_integer));
        items.insert(String::from("unsigned"), Sym::Type(self.types.ty_cardinal));
        items.insert(
            String::from("size_t"),
            Sym::Type(if self.types.ptr_width == 4 {
                self.types.ty_cardinal
            } else {
                self.types.ty_longcard
            }),
        );
        items.insert(String::from("CSIZE_T"), Sym::Type(self.types.ty_csize));
        items.insert(String::from("CSSIZE_T"), Sym::Type(self.types.ty_cssize));
        items.insert(String::from("INT8"), Sym::Type(self.types.ty_shortint));
        items.insert(String::from("INT16"), Sym::Type(self.types.ty_int16));
        items.insert(String::from("INT32"), Sym::Type(self.types.ty_integer));
        items.insert(String::from("INT64"), Sym::Type(self.types.ty_longint));
        items.insert(String::from("CARD8"), Sym::Type(self.types.ty_shortcard));
        items.insert(String::from("CARD16"), Sym::Type(self.types.ty_card16));
        items.insert(String::from("CARD32"), Sym::Type(self.types.ty_cardinal));
        items.insert(String::from("CARD64"), Sym::Type(self.types.ty_longcard));
        items.insert(String::from("BOOL8"), Sym::Type(self.types.ty_boolean));
        items.insert(String::from("BOOL16"), Sym::Type(self.types.ty_bool16));
        items.insert(String::from("BOOL32"), Sym::Type(self.types.ty_bool32));
        items.insert(
            String::from("BITSPERLOC"),
            Sym::constant(ConstVal::Int(8), self.types.ty_int_lit),
        );
        items.insert(
            String::from("LOCSPERWORD"),
            Sym::constant(
                ConstVal::Int(self.types.ptr_width as i128),
                self.types.ty_int_lit,
            ),
        );
        items.insert(
            String::from("LOCSPERBYTE"),
            Sym::constant(ConstVal::Int(1), self.types.ty_int_lit),
        );
        items.insert(String::from("ADR"), Sym::Builtin(Builtin::SysAdr));
        items.insert(String::from("CAST"), Sym::Builtin(Builtin::SysCast));
        items.insert(String::from("SIZE"), Sym::Builtin(Builtin::Size));
        items.insert(String::from("TSIZE"), Sym::Builtin(Builtin::SysTSize));
        items.insert(String::from("TBITSIZE"), Sym::Builtin(Builtin::SysTBitSize));
        items.insert(String::from("ADDADR"), Sym::Builtin(Builtin::SysAddAdr));
        items.insert(String::from("SUBADR"), Sym::Builtin(Builtin::SysSubAdr));
        items.insert(String::from("DIFADR"), Sym::Builtin(Builtin::SysDifAdr));
        items.insert(String::from("MAKEADR"), Sym::Builtin(Builtin::SysMakeAdr));
        items.insert(String::from("ROTATE"), Sym::Builtin(Builtin::SysRotate));
        items.insert(String::from("SHIFT"), Sym::Builtin(Builtin::SysShift));
        items.insert(
            String::from("NEWPROCESS"),
            Sym::Builtin(Builtin::SysNewProcess),
        );
        items.insert(String::from("TRANSFER"), Sym::Builtin(Builtin::SysTransfer));
        items.insert(
            String::from("IOTRANSFER"),
            Sym::Builtin(Builtin::SysIOTransfer),
        );
        items.insert(String::from("LISTEN"), Sym::Builtin(Builtin::SysListen));
        items.insert(String::from("FILL"), Sym::Builtin(Builtin::SysFill));
        items.insert(String::from("FUNC"), Sym::Builtin(Builtin::SysFunc));
        items.insert(String::from("VAL"), Sym::Builtin(Builtin::Val));
        items.insert(String::from("THROW"), Sym::Extern(ExternPrim::ExcThrow));
        self.modules[mid].items = items;
    }

    fn register_runtime_module(&mut self) {
        let mid = self.alloc_module(String::from("__M2RT"));
        let mut items = BTreeMap::new();
        for (name, prim) in [
            ("Malloc", ExternPrim::Malloc),
            ("Free", ExternPrim::Free),
            ("PutChar", ExternPrim::PutChar),
            ("GetChar", ExternPrim::GetChar),
            ("Flush", ExternPrim::Fflush),
            ("Exit", ExternPrim::Exit),
            ("FOpen", ExternPrim::FOpen),
            ("FClose", ExternPrim::FClose),
            ("FGetC", ExternPrim::FGetC),
            ("FPutC", ExternPrim::FPutC),
            ("FRead", ExternPrim::FRead),
            ("FWrite", ExternPrim::FWrite),
            ("FSeek", ExternPrim::FSeek),
            ("FTell", ExternPrim::FTell),
            ("FlushStream", ExternPrim::FflushStream),
            ("Sqrt", ExternPrim::Sqrt),
            ("ExcAllocSource", ExternPrim::ExcAllocSource),
            ("ExcRaise", ExternPrim::ExcRaise),
            ("ExcCurrentNumber", ExternPrim::ExcCurrentNumber),
            ("ExcCurrentSource", ExternPrim::ExcCurrentSource),
            ("ExcIsHandling", ExternPrim::ExcIsHandling),
            ("ExcGetMessage", ExternPrim::ExcGetMessage),
            ("ArgCount", ExternPrim::ArgCount),
            ("ArgGet", ExternPrim::ArgGet),
            ("CoroInit", ExternPrim::CoroInit),
            ("CoroSwitch", ExternPrim::CoroSwitch),
            ("ProtGet", ExternPrim::ProtGet),
            ("ProtSet", ExternPrim::ProtSet),
            ("M2Trap", ExternPrim::M2Trap),
            ("Time", ExternPrim::Time),
            ("TermIsTerminating", ExternPrim::TermIsTerminating),
            ("TermHasHalted", ExternPrim::TermHasHalted),
            ("WriteFd", ExternPrim::WriteFd),
            ("FileNo", ExternPrim::FileNo),
        ] {
            items.insert(String::from(name), Sym::Extern(prim));
        }
        self.modules[mid].items = items;
    }

    fn alloc_module(&mut self, name: String) -> usize {
        let id = self.modules.len();
        self.modules.push(ModuleExports {
            name: name.clone(),
            items: BTreeMap::new(),
            def_decls: BTreeMap::new(),
            def_imports: Vec::new(),
            foreign: false,
        });
        self.module_by_name.insert(name, id);
        id
    }

    fn alloc_proc(&mut self, mut p: TypedProc) -> ProcId {
        let id = ProcId(self.procs.len() as u32);
        p.id = id;
        self.procs.push(p);
        id
    }

    fn alloc_global(&mut self, g: GlobalVar) -> GlobalId {
        let id = GlobalId(self.globals.len() as u32);
        self.globals.push(g);
        id
    }

    /// The link name of a module-level `name`: bare when bound to C, else mangled.
    fn link_name(&self, name: &str, c_tagged: bool, scope: DeclarationScope<'_>) -> String {
        if c_tagged
            || matches!(
                scope,
                DeclarationScope::ForeignC { .. } | DeclarationScope::Definition { c_names: true }
            )
        {
            String::from(name)
        } else {
            self.mangle(name)
        }
    }

    /// A C caller passes no `HIGH`, so a foreign procedure takes no open array.
    fn refuse_open_arrays_for_c(&mut self, pd: &ProcDecl) {
        for sec in pd
            .heading
            .params
            .iter()
            .filter(|s| s.ty.open_array_dims > 0)
        {
            for n in &sec.names {
                self.error(
                    ErrorKind::Semantic,
                    n.span,
                    format!(
                        "parameter '{}' of '{}' is an open array, which a procedure of a \
                         foreign definition module written in Modula-2 cannot take: a C \
                         caller passes no HIGH",
                        n.name, pd.heading.name.name
                    ),
                );
            }
        }
    }

    fn mangle(&self, name: &str) -> String {
        if self.prefix_stack.is_empty() {
            String::from(name)
        } else {
            let mut out = String::new();
            for p in &self.prefix_stack {
                out.push_str(p);
                out.push_str("__");
            }
            out.push_str(name);
            out
        }
    }

    /// `name` qualified by the enclosing modules and procedures, as a
    /// qualified identifier spells it.
    fn qualify(&self, name: &str) -> String {
        let mut out = self.prefix_stack.join(".");
        if !out.is_empty() {
            out.push('.');
        }
        out.push_str(name);
        out
    }

    fn error(&mut self, kind: ErrorKind, span: Span, msg: impl Into<String>) {
        if self.error_count < MAX_SEMA_ERRORS {
            self.diagnostics.push(ParseError::new(kind, span, msg));
        }
        self.error_count += 1;
    }

    /// A pragma neither evaluated nor read, `LINK` and gm2's `noreturn` and
    /// `unused` aside: an error in the gm2 dialects, as in gm2, else a warning.
    fn unknown_pragma(&mut self, dialect: Dialect, p: &Pragma) {
        fn word(s: &str) -> &str {
            let s = s.trim_start();
            &s[..s
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(s.len())]
        }
        let text = p.text.trim();
        if text.is_empty() || word(text) == "LINK" {
            return;
        }
        let mut items = text.split(',').map(str::trim);
        let Some(item) = items.find(|i| !matches!(word(i), "noreturn" | "unused")) else {
            return;
        };
        let name = [word(item), item, text]
            .into_iter()
            .find(|n| !n.is_empty())
            .unwrap_or(text);
        if dialect.gm2() {
            let msg = format!("unknown pragma '{name}'");
            self.error(ErrorKind::Syntax, p.span, msg);
        } else {
            let msg = format!("unknown pragma '{name}' ignored");
            self.warn(ErrorKind::UnknownPragma, p.span, msg);
        }
    }

    fn warn(&mut self, kind: ErrorKind, span: Span, msg: impl Into<String>) {
        debug_assert!(kind.is_warning());
        if self.diagnostics.len() < 2 * MAX_SEMA_ERRORS {
            self.diagnostics.push(ParseError::new(kind, span, msg));
        }
    }

    fn line_of(lm: &LineMap, span: Span) -> u32 {
        lm.line_of(span.start)
    }

    fn push_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
    }

    fn pop_scope(&mut self) -> BTreeMap<String, Sym> {
        self.scopes.pop().unwrap_or_default()
    }

    fn define(&mut self, name: String, sym: Sym, span: Span) {
        if let Some(top) = self.scopes.last_mut() {
            if top.contains_key(&name) && !self.def_import_names.remove(&name) {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    format!("duplicate declaration of '{}'", name),
                );
                return;
            }
            top.insert(name, sym);
        }
    }

    fn lookup(&self, name: &str) -> Option<Sym> {
        for scope in self.scopes.iter().rev() {
            if let Some(sym) = scope.get(name) {
                return Some(sym.clone());
            }
        }
        self.universe.get(name).cloned()
    }

    fn lookup_qual(&mut self, q: &QualIdent) -> Option<Sym> {
        let mut cur = match self.lookup(&q.parts[0].name) {
            Some(s) => s,
            None => {
                self.error(
                    ErrorKind::Name,
                    q.parts[0].span,
                    format!("undeclared identifier '{}'", q.parts[0].name),
                );
                return None;
            }
        };
        for part in &q.parts[1..] {
            match cur {
                Sym::Module(mid) => match self.modules[mid].items.get(&part.name) {
                    Some(next) => cur = next.clone(),
                    None => {
                        self.error(
                            ErrorKind::Name,
                            part.span,
                            format!(
                                "module '{}' does not export '{}'",
                                self.modules[mid].name, part.name
                            ),
                        );
                        return None;
                    }
                },
                Sym::SelfModule => match self.scopes.first().and_then(|s| s.get(&part.name)) {
                    Some(next) if !matches!(next, Sym::SelfModule) => cur = next.clone(),
                    _ => {
                        self.error(
                            ErrorKind::Name,
                            part.span,
                            format!(
                                "module '{}' does not declare '{}'",
                                q.parts[0].name, part.name
                            ),
                        );
                        return None;
                    }
                },
                _ => {
                    self.error(
                        ErrorKind::Name,
                        part.span,
                        format!(
                            "'{}' cannot be qualified with '.{}'",
                            q.parts[0].name, part.name
                        ),
                    );
                    return None;
                }
            }
        }
        Some(cur)
    }

    fn process_imports(&mut self, imports: &[Import], enclosing: Option<&BTreeMap<String, Sym>>) {
        for imp in imports {
            let explicit: BTreeSet<_> = imp.names.iter().map(|n| n.name.as_str()).collect();
            if let Some(from) = &imp.from {
                let target_mid = match enclosing.and_then(|e| e.get(&from.name)) {
                    Some(Sym::Module(mid)) => Some(*mid),
                    _ => self.module_by_name.get(&from.name).copied(),
                };
                if let Some(mid) = target_mid {
                    for name in &imp.names {
                        if let Some(sym) = self.modules[mid].items.get(&name.name).cloned() {
                            self.define(name.name.clone(), sym.clone().imported(false), name.span);
                            if let Sym::Type(tid) = sym
                                && let M2TypeKind::Enum { variants, .. } =
                                    self.types.get(tid).kind.clone()
                            {
                                for v in variants {
                                    if !explicit.contains(v.as_str())
                                        && let Some(vsym) = self.modules[mid].items.get(&v).cloned()
                                        && let Some(top) = self.scopes.last_mut()
                                    {
                                        top.entry(v).or_insert_with(|| vsym.imported(true));
                                    }
                                }
                            }
                        } else {
                            self.error(
                                ErrorKind::Name,
                                name.span,
                                format!("module '{}' does not export '{}'", from.name, name.name),
                            );
                        }
                    }
                } else {
                    self.error(
                        ErrorKind::Name,
                        from.span,
                        format!("unknown module '{}'", from.name),
                    );
                }
            } else {
                for name in &imp.names {
                    if let Some(sym) = enclosing.and_then(|e| e.get(&name.name)).cloned() {
                        self.define(name.name.clone(), sym.clone().imported(false), name.span);
                        if let Sym::Type(tid) = sym {
                            let resolved = self.types.resolve_opaque(tid);
                            if let M2TypeKind::Enum { variants, .. } =
                                self.types.get(resolved).kind.clone()
                                && let Some(top) = self.scopes.last_mut()
                            {
                                for (idx, v) in variants.into_iter().enumerate() {
                                    if explicit.contains(v.as_str()) {
                                        continue;
                                    }
                                    let vsym =
                                        enclosing.and_then(|e| e.get(&v)).cloned().unwrap_or(
                                            Sym::constant(ConstVal::Int(idx as i128), resolved),
                                        );
                                    top.entry(v).or_insert_with(|| vsym.imported(true));
                                }
                            }
                        }
                    } else if let Some(&mid) = self.module_by_name.get(&name.name) {
                        self.define(name.name.clone(), Sym::Module(mid), name.span);
                    } else if self
                        .prefix_stack
                        .last()
                        .is_some_and(|cur| cur == &name.name)
                    {
                        self.define(name.name.clone(), Sym::SelfModule, name.span);
                    } else {
                        self.error(
                            ErrorKind::Name,
                            name.span,
                            format!("unknown import '{}'", name.name),
                        );
                    }
                }
            }
        }
    }

    fn check_definition_module(
        &mut self,
        mid: usize,
        unit: &CompilationUnit,
        dm: &DefinitionModule,
        binding: DeclarationScope<'_>,
    ) {
        self.prefix_stack.push(dm.name.name.clone());
        self.types.opaque_view = Some(dm.name.name.clone());
        self.push_scope();
        self.process_imports(&dm.imports, None);

        let mut declared_names: Vec<String> = Vec::new();
        self.register_decl_headers(unit, &dm.decls, true, &mut declared_names);
        self.resolve_decl_types_and_sigs(unit, &dm.decls, binding);

        let scope = self.pop_scope();
        let mut decls = BTreeMap::new();
        for name in &declared_names {
            if let Some(sym) = scope.get(name) {
                decls.insert(name.clone(), sym.clone());
                self.export_enum_variants(sym, &scope, &mut decls);
            }
        }
        let mut exports = BTreeMap::new();
        if let Some(exp) = &dm.export {
            for n in &exp.names {
                if let Some(sym) = scope.get(&n.name) {
                    exports.insert(n.name.clone(), sym.clone());
                    self.export_enum_variants(sym, &scope, &mut exports);
                } else {
                    self.error(
                        ErrorKind::Name,
                        n.span,
                        format!("exported identifier '{}' not declared", n.name),
                    );
                }
            }
        } else {
            exports = decls.clone();
        }
        self.modules[mid].items = exports;
        self.modules[mid].def_decls = decls;
        self.modules[mid].def_imports = dm.imports.clone();
        self.modules[mid].foreign = dm.foreign;
        self.prefix_stack.pop();
    }

    fn export_enum_variants(
        &self,
        sym: &Sym,
        scope: &BTreeMap<String, Sym>,
        exports: &mut BTreeMap<String, Sym>,
    ) {
        if let Sym::Type(tid) = *sym {
            let resolved = self.types.resolve_opaque(tid);
            if let M2TypeKind::Enum { variants, .. } = &self.types.get(resolved).kind {
                for (idx, v) in variants.iter().enumerate() {
                    let vsym = scope
                        .get(v)
                        .cloned()
                        .unwrap_or(Sym::constant(ConstVal::Int(idx as i128), resolved));
                    exports.insert(v.clone(), vsym);
                }
            }
        }
    }

    fn eval_module_priority(
        &mut self,
        unit: &CompilationUnit,
        prio: Option<ExprId>,
    ) -> Option<i64> {
        let pexpr = prio?;
        let n = self.const_ordinal(unit, pexpr)? as i64;
        self.uses_protection = true;
        Some(n)
    }

    fn opaque_layout_changed(&mut self, pass: usize) -> bool {
        let mut changed = false;
        for (tid, span) in core::mem::take(&mut self.opaque_decls) {
            let M2TypeKind::Opaque { module, name, .. } = &self.types.get(tid).kind else {
                continue;
            };
            let ty = self.types.get(self.types.resolve_opaque(tid));
            if matches!(ty.kind, M2TypeKind::Opaque { .. }) {
                self.error(
                    ErrorKind::Type,
                    span,
                    format!(
                        "-fextended-opaque requires a concrete implementation of '{module}.{name}'"
                    ),
                );
                continue;
            }
            let layout = (ty.size, ty.align);
            let previous = self
                .opaque_layouts
                .insert((module.clone(), name.clone()), layout);
            if previous != Some(layout) {
                // Each pass resolves at least one link in an acyclic
                // chain of by-value references. Stop on recursive layouts.
                if pass >= self.opaque_layouts.len() {
                    self.error(ErrorKind::Type, span, "cyclic extended opaque type layout");
                } else {
                    changed = true;
                }
            }
        }
        changed
    }

    fn prepare_implementation_module(
        &mut self,
        unit: &CompilationUnit,
        im: &ModuleUnit,
        types_only: bool,
    ) -> Option<ImplementationScope> {
        let Some(&def_mid) = self.module_by_name.get(&im.name.name) else {
            self.error(
                ErrorKind::Name,
                im.name.span,
                format!(
                    "no matching DEFINITION MODULE for IMPLEMENTATION MODULE '{}'",
                    im.name.name
                ),
            );
            return None;
        };
        // A pseudo-module such as SYSTEM has no definition module; its
        // declarations are its exports.
        let m = &self.modules[def_mid];
        let def_items = if m.def_decls.is_empty() {
            &m.items
        } else {
            &m.def_decls
        }
        .clone();
        let def_imports = self.modules[def_mid].def_imports.clone();
        self.prefix_stack.push(im.name.name.clone());
        self.types.opaque_view = Some(im.name.name.clone());
        self.push_scope();
        for (k, v) in &def_items {
            if let Some(top) = self.scopes.last_mut() {
                top.insert(k.clone(), v.clone());
            }
        }
        // What the definition module imports is visible here too, as GNU
        // Modula-2 reads an implementation module.
        let before: BTreeSet<String> = self
            .scopes
            .last()
            .map_or_else(BTreeSet::new, |s| s.keys().cloned().collect());
        self.process_imports(&def_imports, None);
        self.def_import_names = self.scopes.last().map_or_else(BTreeSet::new, |s| {
            s.keys().filter(|k| !before.contains(*k)).cloned().collect()
        });
        self.process_imports(&im.imports, None);
        self.def_import_names.clear();
        let declarations;
        let decls = if types_only {
            declarations = im
                .block
                .decls
                .iter()
                .copied()
                .filter(|&id| matches!(unit.decl(id).kind, DeclKind::Type(_) | DeclKind::Const(_)))
                .collect::<Vec<_>>();
            &declarations
        } else {
            self.current_module_priority = self.eval_module_priority(unit, im.priority);
            &im.block.decls
        };
        self.register_decl_headers(unit, decls, false, &mut Vec::new());
        self.resolve_decl_types_and_sigs(
            unit,
            decls,
            DeclarationScope::Implementation {
                declarations: &def_items,
                foreign: self.modules[def_mid].foreign,
            },
        );
        let scope = ImplementationScope {
            symbols: self.pop_scope(),
            priority: self.current_module_priority.take(),
        };
        self.prefix_stack.pop();
        (!types_only).then_some(scope)
    }

    fn check_implementation_body(
        &mut self,
        unit: &CompilationUnit,
        im: &ModuleUnit,
        scope: ImplementationScope,
    ) {
        self.prefix_stack.push(im.name.name.clone());
        self.types.opaque_view = Some(im.name.name.clone());
        self.current_module_priority = scope.priority;
        self.scopes.push(scope.symbols);
        self.check_module_body(unit, &im.block, false);
        self.current_module_priority = None;
        self.pop_scope();
        self.prefix_stack.pop();
    }

    fn check_program_module(&mut self, unit: &CompilationUnit, pm: &ModuleUnit) -> ProcId {
        self.prefix_stack.push(pm.name.name.clone());
        self.types.opaque_view = Some(pm.name.name.clone());
        self.push_scope();
        self.process_imports(&pm.imports, None);
        let saved_prio = self.current_module_priority;
        self.current_module_priority = self.eval_module_priority(unit, pm.priority);
        let main_id = self.check_module_block(unit, &pm.block, true);
        self.current_module_priority = saved_prio;
        self.pop_scope();
        self.prefix_stack.pop();
        main_id.expect("program module creates main")
    }

    fn check_module_block(
        &mut self,
        unit: &CompilationUnit,
        block: &ModuleBlock,
        is_program: bool,
    ) -> Option<ProcId> {
        let mut declared = Vec::new();
        self.register_decl_headers(unit, &block.decls, false, &mut declared);
        self.resolve_decl_types_and_sigs(unit, &block.decls, DeclarationScope::Block);
        self.check_module_body(unit, block, is_program)
    }

    fn check_module_body(
        &mut self,
        unit: &CompilationUnit,
        block: &ModuleBlock,
        is_program: bool,
    ) -> Option<ProcId> {
        for &did in &block.decls {
            if let DeclKind::Proc(pd) = &unit.decl(did).kind {
                self.check_proc_body(unit, pd);
            }
        }

        for &did in &block.decls {
            if let DeclKind::Proc(pd) = &unit.decl(did).kind
                && matches!(pd.body, ProcBody::Forward)
                && let Some(Sym::Proc(pid)) = self.lookup(&pd.heading.name.name)
                && !self.procs[pid.index()].defined
            {
                self.error(
                    ErrorKind::Semantic,
                    pd.heading.name.span,
                    format!(
                        "FORWARD procedure '{}' is never defined",
                        pd.heading.name.name
                    ),
                );
            }
        }

        if let Some(fin) = &block.finally {
            let fin_id = self.check_body_as_proc(unit, fin, self.mangle("__fini"), block.span);
            self.finally_procs.push(fin_id);
        }

        if is_program {
            let main_id = self.alloc_proc(TypedProc {
                id: ProcId(0),
                name: String::from("main"),
                source_name: None,
                params: Vec::new(),
                return_type: Some(self.types.ty_integer),
                locals: Vec::new(),
                body: Vec::new(),
                except_body: None,
                defined: true,
                exported: true,
                parent: None,
                depth: 0,
                needs_static_link: false,
                has_capture_frame: false,
                is_main: true,
                module_priority: self.current_module_priority,
                span: block.span,
                optional_result: false,
                default_arg: None,
            });
            self.proc_stack.push(ProcCtx {
                id: main_id,
                depth: 0,
                return_type: Some(self.types.ty_integer),
                is_main: true,
                in_except: false,
                loop_depth: 0,
            });
            let (body, except_body) = match &block.init {
                Some(init) => {
                    let normal = self.check_stmts(unit, &init.normal);
                    let ex = init.except.as_ref().map(|ex_stmts| {
                        self.uses_exceptions = true;
                        if let Some(ctx) = self.proc_stack.last_mut() {
                            ctx.in_except = true;
                        }
                        let s = self.check_stmts(unit, ex_stmts);
                        if let Some(ctx) = self.proc_stack.last_mut() {
                            ctx.in_except = false;
                        }
                        s
                    });
                    (normal, ex)
                }
                None => (Vec::new(), None),
            };
            self.proc_stack.pop();
            self.procs[main_id.index()].body = body;
            self.procs[main_id.index()].except_body = except_body;
            Some(main_id)
        } else {
            if let Some(init) = &block.init {
                let init_id =
                    self.check_body_as_proc(unit, init, self.mangle("__init"), block.span);
                self.init_procs.push(init_id);
            }
            None
        }
    }

    fn check_body_as_proc(
        &mut self,
        unit: &CompilationUnit,
        body: &BlockBody,
        name: String,
        span: Span,
    ) -> ProcId {
        let parent = self.proc_stack.last().map(|p| p.id);
        let depth = self.proc_stack.last().map_or(0, |p| p.depth + 1);
        let pid = self.alloc_proc(TypedProc {
            id: ProcId(0),
            name,
            source_name: None,
            params: Vec::new(),
            return_type: None,
            locals: Vec::new(),
            body: Vec::new(),
            except_body: None,
            defined: true,
            exported: false,
            parent,
            depth,
            needs_static_link: false,
            has_capture_frame: false,
            is_main: false,
            module_priority: self.current_module_priority,
            span,
            optional_result: false,
            default_arg: None,
        });
        self.proc_stack.push(ProcCtx {
            id: pid,
            depth,
            return_type: None,
            is_main: false,
            in_except: false,
            loop_depth: 0,
        });
        let stmts = self.check_stmts(unit, &body.normal);
        let except_body = body.except.as_ref().map(|ex_stmts| {
            self.uses_exceptions = true;
            if let Some(ctx) = self.proc_stack.last_mut() {
                ctx.in_except = true;
            }
            let s = self.check_stmts(unit, ex_stmts);
            if let Some(ctx) = self.proc_stack.last_mut() {
                ctx.in_except = false;
            }
            s
        });
        self.proc_stack.pop();
        self.procs[pid.index()].body = stmts;
        self.procs[pid.index()].except_body = except_body;
        pid
    }

    fn check_local_module(&mut self, unit: &CompilationUnit, lm: &LocalModule) {
        let mut enclosing_visible: BTreeMap<String, Sym> = BTreeMap::new();
        for scope in &self.scopes {
            for (k, v) in scope {
                enclosing_visible.insert(k.clone(), v.clone());
            }
        }

        let saved_scopes = core::mem::take(&mut self.scopes);
        self.prefix_stack.push(lm.name.name.clone());
        self.push_scope();
        self.process_imports(&lm.imports, Some(&enclosing_visible));
        let saved_prio = self.current_module_priority;
        self.current_module_priority = self.eval_module_priority(unit, lm.priority);
        self.check_module_block(unit, &lm.block, false);
        self.current_module_priority = saved_prio;
        let local_scope = self.pop_scope();
        self.prefix_stack.pop();
        self.scopes = saved_scopes;

        if let Some(exp) = &lm.export {
            let mut items = BTreeMap::new();
            for n in &exp.names {
                if let Some(sym) = local_scope.get(&n.name) {
                    items.insert(n.name.clone(), sym.clone());
                    self.export_enum_variants(sym, &local_scope, &mut items);
                    if !exp.qualified {
                        self.define(n.name.clone(), sym.clone(), n.span);
                        if let Sym::Type(tid) = *sym {
                            let resolved = self.types.resolve_opaque(tid);
                            if let M2TypeKind::Enum { variants, .. } =
                                self.types.get(resolved).kind.clone()
                            {
                                for (idx, v) in variants.into_iter().enumerate() {
                                    let vsym = local_scope.get(&v).cloned().unwrap_or(
                                        Sym::constant(ConstVal::Int(idx as i128), resolved),
                                    );
                                    if let Some(top) = self.scopes.last_mut() {
                                        top.entry(v).or_insert(vsym);
                                    }
                                }
                            }
                        }
                    }
                } else {
                    self.error(
                        ErrorKind::Name,
                        n.span,
                        format!(
                            "local module '{}' does not declare '{}'",
                            lm.name.name, n.name
                        ),
                    );
                }
            }
            // Only the enclosing scope can name this module. Registering it
            // globally would make it importable in unrelated procedures.
            let mid = self.modules.len();
            self.modules.push(ModuleExports {
                name: lm.name.name.clone(),
                items,
                ..ModuleExports::default()
            });
            if exp.qualified {
                self.define(lm.name.name.clone(), Sym::Module(mid), lm.name.span);
            } else if let Some(top) = self.scopes.last_mut() {
                top.entry(lm.name.name.clone()).or_insert(Sym::Module(mid));
            }
        }
    }

    fn check_bool_expr(&mut self, unit: &CompilationUnit, id: ExprId) -> TypedExpr {
        let e = self.check_expr(unit, id, Some(self.types.ty_boolean));
        if !self.types.is_boolean(e.ty) && e.ty != self.types.ty_error {
            self.error(ErrorKind::Type, e.span, "condition must have BOOLEAN type");
        }
        e
    }

    /// The expression standing for one a diagnostic refused.
    fn error_expr(&self, span: Span, line: u32) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Int(0),
            ty: self.types.ty_error,
            line,
            span,
        }
    }

    /// A string constant of length 0 or 1 where a scalar is expected is the
    /// CHAR it holds ([`short_string_char`]); any other operand is itself.
    fn scalar_operand(&self, e: TypedExpr) -> TypedExpr {
        match e.kind {
            TypedExprKind::String(ref s) if let Some(c) = short_string_char(s) => TypedExpr {
                kind: TypedExprKind::Char(c),
                ty: self.types.ty_char,
                ..e
            },
            _ => e,
        }
    }

    fn coerce(&mut self, expr: TypedExpr, dst: M2TypeId) -> TypedExpr {
        self.coerce_as(expr, dst, Relating::Assignment)
    }

    fn coerce_as(&mut self, expr: TypedExpr, dst: M2TypeId, at: Relating) -> TypedExpr {
        let expr = match self.types.get(self.types.base_type(dst)).kind {
            M2TypeKind::Array { .. }
            | M2TypeKind::OpenArray { .. }
            | M2TypeKind::Pointer { .. }
            | M2TypeKind::StringLit { .. } => expr,
            _ => self.scalar_operand(expr),
        };
        if expr.ty == dst || dst == self.types.ty_error || expr.ty == self.types.ty_error {
            return expr;
        }
        let Some(taken) = self.types.compatibility(dst, expr.ty, at) else {
            self.error(
                ErrorKind::Type,
                expr.span,
                "expression type is not assignment-compatible with target type",
            );
            return expr;
        };
        let dst_base = self.types.base_type(dst);
        if self.types.is_boolean(dst_base)
            && self.types.is_boolean(expr.ty)
            && self.types.get(dst_base).size < self.types.get(self.types.base_type(expr.ty)).size
        {
            let line = expr.line;
            let span = expr.span;
            let zero = TypedExpr {
                kind: TypedExprKind::Bool(false),
                ty: expr.ty,
                line,
                span,
            };
            return TypedExpr {
                kind: TypedExprKind::Binary {
                    op: TypedBinaryOp::IntNe,
                    lhs: Box::new(expr),
                    rhs: Box::new(zero),
                },
                ty: dst,
                line,
                span,
            };
        }
        if expr.ty == self.types.ty_complex_lit
            && let Some(comp_ty) = self.types.complex_component(dst)
        {
            let line = expr.line;
            let span = expr.span;
            return match expr.kind {
                TypedExprKind::ComplexCtor { re, im } => TypedExpr {
                    kind: TypedExprKind::ComplexCtor {
                        re: Box::new(self.coerce(*re, comp_ty)),
                        im: Box::new(self.coerce(*im, comp_ty)),
                    },
                    ty: dst,
                    line,
                    span,
                },
                TypedExprKind::Unary {
                    op: TypedUnaryOp::ComplexNeg,
                    operand,
                } => TypedExpr {
                    kind: TypedExprKind::Unary {
                        op: TypedUnaryOp::ComplexNeg,
                        operand: Box::new(self.coerce(*operand, dst)),
                    },
                    ty: dst,
                    line,
                    span,
                },
                TypedExprKind::Binary { op, lhs, rhs } => TypedExpr {
                    kind: TypedExprKind::Binary {
                        op,
                        lhs: Box::new(self.coerce(*lhs, dst)),
                        rhs: Box::new(self.coerce(*rhs, dst)),
                    },
                    ty: dst,
                    line,
                    span,
                },
                other => TypedExpr {
                    kind: other,
                    ty: dst,
                    line,
                    span,
                },
            };
        }
        if let TypedExprKind::Int(v) = expr.kind
            && !self.in_range(v, dst, expr.span)
        {
            return TypedExpr {
                ty: self.types.ty_error,
                ..expr
            };
        }
        let constant = matches!(
            expr.kind,
            TypedExprKind::Int(_) | TypedExprKind::Real(_) | TypedExprKind::Nil
        );
        let (from, line, span) = (expr.ty, expr.line, expr.span);
        let kind = match taken {
            Taken::AsIs => return TypedExpr { ty: dst, ..expr },
            Taken::Transferred
                if matches!(expr.kind, TypedExprKind::Int(_) | TypedExprKind::Nil) =>
            {
                return TypedExpr { ty: dst, ..expr };
            }
            Taken::Converted if constant => return TypedExpr { ty: dst, ..expr },
            Taken::Converted => TypedExprKind::Convert {
                expr: Box::new(expr),
                from,
                to: dst,
            },
            Taken::Transferred => {
                let expr = self.type_literal(expr, None);
                TypedExprKind::BitCast {
                    from: expr.ty,
                    expr: Box::new(expr),
                    to: dst,
                }
            }
        };
        TypedExpr {
            kind,
            ty: dst,
            line,
            span,
        }
    }
}

fn collect_direct_callees_stmts(stmts: &[TypedStmt], out: &mut Vec<ProcId>) {
    for s in stmts {
        match &s.kind {
            TypedStmtKind::Assign { target, value } => {
                collect_direct_callees_lval(target, out);
                collect_direct_callees_expr(value, out);
            }
            TypedStmtKind::Call { callee, args, .. } => {
                collect_callee(callee, out);
                collect_args(args, out);
            }
            TypedStmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                collect_direct_callees_expr(cond, out);
                collect_direct_callees_stmts(then_body, out);
                for (c, b) in elsifs {
                    collect_direct_callees_expr(c, out);
                    collect_direct_callees_stmts(b, out);
                }
                if let Some(eb) = else_body {
                    collect_direct_callees_stmts(eb, out);
                }
            }
            TypedStmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                collect_direct_callees_expr(expr, out);
                for br in branches {
                    collect_direct_callees_stmts(&br.body, out);
                }
                if let Some(eb) = else_body {
                    collect_direct_callees_stmts(eb, out);
                }
            }
            TypedStmtKind::While { cond, body } => {
                collect_direct_callees_expr(cond, out);
                collect_direct_callees_stmts(body, out);
            }
            TypedStmtKind::Repeat { body, until } => {
                collect_direct_callees_stmts(body, out);
                collect_direct_callees_expr(until, out);
            }
            TypedStmtKind::Loop { body } => collect_direct_callees_stmts(body, out),
            TypedStmtKind::For {
                var,
                start,
                end,
                body,
                ..
            } => {
                collect_direct_callees_lval(var, out);
                collect_direct_callees_expr(start, out);
                collect_direct_callees_expr(end, out);
                collect_direct_callees_stmts(body, out);
            }
            TypedStmtKind::With { target, body, .. } => {
                collect_direct_callees_lval(target, out);
                collect_direct_callees_stmts(body, out);
            }
            TypedStmtKind::Return(Some(e)) | TypedStmtKind::Halt(Some(e)) => {
                collect_direct_callees_expr(e, out);
            }
            TypedStmtKind::Inc { target, amount } | TypedStmtKind::Dec { target, amount } => {
                collect_direct_callees_lval(target, out);
                if let Some(a) = amount {
                    collect_direct_callees_expr(a, out);
                }
            }
            TypedStmtKind::Incl { target, elem, .. } | TypedStmtKind::Excl { target, elem, .. } => {
                collect_direct_callees_lval(target, out);
                collect_direct_callees_expr(elem, out);
            }
            TypedStmtKind::MemFill { addr, val, len } => {
                collect_direct_callees_expr(addr, out);
                collect_direct_callees_expr(val, out);
                collect_direct_callees_expr(len, out);
            }
            TypedStmtKind::Seq(stmts) => {
                collect_direct_callees_stmts(stmts, out);
            }
            TypedStmtKind::Asm { args, .. } => {
                for a in args {
                    match a {
                        TypedAsmArg::Address(lv) => collect_direct_callees_lval(lv, out),
                        TypedAsmArg::Value(e) => collect_direct_callees_expr(e, out),
                    }
                }
            }
            TypedStmtKind::Exit
            | TypedStmtKind::Retry
            | TypedStmtKind::Return(None)
            | TypedStmtKind::Halt(None) => {}
        }
    }
}

fn collect_callee(callee: &Callee, out: &mut Vec<ProcId>) {
    match callee {
        Callee::Direct { proc, .. } => out.push(*proc),
        Callee::Indirect(e) => collect_direct_callees_expr(e, out),
        Callee::Extern(_) | Callee::Foreign { .. } => {}
    }
}

fn collect_args(args: &[TypedArg], out: &mut Vec<ProcId>) {
    for a in args {
        match a {
            TypedArg::Value(e) => collect_direct_callees_expr(e, out),
            TypedArg::Var(lv) => collect_direct_callees_lval(lv, out),
            TypedArg::OpenArray { source, .. } => match source {
                OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => {
                    collect_direct_callees_lval(lv, out);
                }
                OpenArraySource::TempExpr(e) => collect_direct_callees_expr(e, out),
                OpenArraySource::StringLit(_) => {}
            },
        }
    }
}

fn collect_direct_callees_lval(lv: &TypedLValue, out: &mut Vec<ProcId>) {
    match &lv.kind {
        TypedLValueKind::Field { base, .. } => collect_direct_callees_lval(base, out),
        TypedLValueKind::Index { base, index, .. }
        | TypedLValueKind::OpenIndex { base, index, .. } => {
            collect_direct_callees_lval(base, out);
            collect_direct_callees_expr(index, out);
        }
        TypedLValueKind::Deref(e) => collect_direct_callees_expr(e, out),
        _ => {}
    }
}

fn collect_direct_callees_expr(e: &TypedExpr, out: &mut Vec<ProcId>) {
    match &e.kind {
        TypedExprKind::Load(lv) | TypedExprKind::AddrOf(lv) => collect_direct_callees_lval(lv, out),
        TypedExprKind::Call { callee, args } => {
            collect_callee(callee, out);
            collect_args(args, out);
        }
        TypedExprKind::Unary { operand, .. }
        | TypedExprKind::Convert { expr: operand, .. }
        | TypedExprKind::BitCast { expr: operand, .. }
        | TypedExprKind::ComplexRe(operand)
        | TypedExprKind::ComplexIm(operand)
        | TypedExprKind::Abs(operand)
        | TypedExprKind::Cap(operand)
        | TypedExprKind::Odd(operand) => collect_direct_callees_expr(operand, out),
        TypedExprKind::ComplexCtor { re, im } => {
            collect_direct_callees_expr(re, out);
            collect_direct_callees_expr(im, out);
        }
        TypedExprKind::SetShift { set, shift, .. } => {
            collect_direct_callees_expr(set, out);
            collect_direct_callees_expr(shift, out);
        }
        TypedExprKind::Binary { lhs, rhs, .. } => {
            collect_direct_callees_expr(lhs, out);
            collect_direct_callees_expr(rhs, out);
        }
        TypedExprKind::SetCtor { elements, .. } => {
            for el in elements {
                match el {
                    TypedSetElem::Single(x) => collect_direct_callees_expr(x, out),
                    TypedSetElem::Range(a, b) => {
                        collect_direct_callees_expr(a, out);
                        collect_direct_callees_expr(b, out);
                    }
                }
            }
        }
        TypedExprKind::RecordCtor { fields } => {
            for (_, _, _, v) in fields {
                collect_direct_callees_expr(v, out);
            }
        }
        TypedExprKind::ArrayCtor { elements, .. } => {
            for (v, _) in elements {
                collect_direct_callees_expr(v, out);
            }
        }
        TypedExprKind::Length { source, .. } => match source {
            OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => {
                collect_direct_callees_lval(lv, out);
            }
            OpenArraySource::TempExpr(e) => collect_direct_callees_expr(e, out),
            OpenArraySource::StringLit(_) => {}
        },
        _ => {}
    }
}

/// The CHAR a string constant of length 0 or 1 stands for where a scalar is
/// expected: its character, 0C for the empty string.
fn short_string_char(s: &[u8]) -> Option<u32> {
    (s.len() <= 1).then(|| u32::from(s.first().copied().unwrap_or(0)))
}

fn floor_div_mod(a: i128, b: i128) -> Option<(i128, i128)> {
    let mut q = a.checked_div(b)?;
    let mut r = a.checked_rem(b)?;
    if r != 0 && (r < 0) != (b < 0) {
        q = q.checked_sub(1)?;
        r = r.checked_add(b)?;
    }
    Some((q, r))
}

fn import_names(imports: &[Import]) -> Vec<&str> {
    let mut out = Vec::new();
    for imp in imports {
        if let Some(from) = &imp.from {
            out.push(from.name.as_str());
        } else {
            for n in &imp.names {
                out.push(n.name.as_str());
            }
        }
    }
    out
}

fn topo_order<'a, FName, FDeps>(count: usize, name_of: FName, deps_of: FDeps) -> Vec<usize>
where
    FName: Fn(usize) -> &'a str,
    FDeps: Fn(usize) -> Vec<&'a str>,
{
    let mut idx_by_name: BTreeMap<&'a str, usize> = BTreeMap::new();
    for i in 0..count {
        idx_by_name.entry(name_of(i)).or_insert(i);
    }
    let mut adj: Vec<Vec<usize>> = Vec::with_capacity(count);
    for i in 0..count {
        let mut deps = Vec::new();
        for dep_name in deps_of(i) {
            if let Some(&dep_idx) = idx_by_name.get(dep_name)
                && dep_idx != i
                && !deps.contains(&dep_idx)
            {
                deps.push(dep_idx);
            }
        }
        adj.push(deps);
    }
    // 0 = unvisited, 1 = visiting, 2 = done
    let mut state = alloc::vec![0u8; count];
    let mut order = Vec::with_capacity(count);

    fn dfs(u: usize, adj: &[Vec<usize>], state: &mut [u8], order: &mut Vec<usize>) {
        state[u] = 1;
        for &v in &adj[u] {
            if state[v] == 0 {
                dfs(v, adj, state, order);
            }
        }
        state[u] = 2;
        order.push(u);
    }

    for i in 0..count {
        if state[i] == 0 {
            dfs(i, &adj, &mut state, &mut order);
        }
    }
    order
}

/// The operands and context of a standard procedure called in an expression.
#[derive(Clone, Copy)]
struct BuiltinCall<'a> {
    unit: &'a CompilationUnit,
    b: Builtin,
    args: &'a [ExprId],
    expected: Option<M2TypeId>,
    span: Span,
    line: u32,
}

impl BuiltinCall<'_> {
    /// The value of a call that failed to check, of type `ty`.
    fn fail(ty: M2TypeId, span: Span, line: u32) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Int(0),
            ty,
            line,
            span,
        }
    }
}

/// `=`, `#`, `<`, `<=`, `>` and `>=`.
fn is_relation(op: BinaryOp) -> bool {
    matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    )
}

/// The bytes of a string constant read with C's escape sequences, as GNU
/// Modula-2 reads them: `\a \b \e \f \n \r \t`, up to three octal or two
/// hex digits, and any other character for itself. An escape of value 0 and
/// a trailing backslash give no byte.
fn c_escaped(s: &[u8]) -> Vec<u8> {
    let digits = |i: &mut usize, radix: u32, max: usize| {
        let (mut v, start) = (0u32, *i);
        while *i - start < max
            && let Some(d) = s.get(*i).and_then(|&b| char::from(b).to_digit(radix))
        {
            v = v * radix + d;
            *i += 1;
        }
        (*i > start).then_some(v as u8)
    };
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while let Some(&c) = s.get(i) {
        i += 1;
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let Some(&e) = s.get(i) else { break };
        i += 1;
        let v = match e {
            b'a' => 7,
            b'b' => 8,
            b'e' => 27,
            b'f' => 12,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'0'..=b'7' => {
                i -= 1;
                digits(&mut i, 8, 3).unwrap_or(0)
            }
            b'x' => digits(&mut i, 16, 2).unwrap_or(b'x'),
            other => other,
        };
        if v != 0 {
            out.push(v);
        }
    }
    out
}
