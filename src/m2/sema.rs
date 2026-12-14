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
use super::token::Dialect;
use crate::c5::Target;

mod asm;
use super::types::{
    IntWidth, M2TypeId, M2TypeKind, ParamSig, ProcSig, RealWidth, RecordField, TypeTable,
};

const MAX_SEMA_ERRORS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Builtin {
    Abs,
    Cap,
    Chr,
    Cmplx,
    Dec,
    Dispose,
    Excl,
    Float,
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
    fn operand(self, idx: usize) -> Option<Operand> {
        Some(match (self, idx) {
            (Builtin::Abs, 0) => Operand::Numeric,
            (Builtin::Cap, 0) => Operand::Char,
            (Builtin::Chr | Builtin::Odd, 0) => Operand::Whole,
            (Builtin::Float | Builtin::LFloat, 0) => Operand::Number,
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
            Builtin::Dec => "DEC",
            Builtin::Float => "FLOAT",
            Builtin::Im => "IM",
            Builtin::Inc => "INC",
            Builtin::Int => "INT",
            Builtin::LFloat => "LFLOAT",
            Builtin::Odd => "ODD",
            Builtin::Ord => "ORD",
            Builtin::Re => "RE",
            Builtin::Trunc => "TRUNC",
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
    },
    Module(usize),
    SelfModule,
    Builtin(Builtin),
}

#[derive(Debug, Clone, Default)]
struct ModuleExports {
    name: String,
    items: BTreeMap<String, Sym>,
    /// A definition module's imports, which its implementation module sees.
    def_imports: Vec<Import>,
}

#[derive(Debug, Clone)]
struct WithScope {
    base_local: LocalId,
    rec_ty: M2TypeId,
}

#[derive(Debug, Clone)]
struct ProcCtx {
    id: ProcId,
    depth: u32,
    return_type: Option<M2TypeId>,
    is_main: bool,
    in_except: bool,
    loop_depth: u32,
    with_scopes: Vec<WithScope>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefBindingMode {
    Local,
    ForeignC,
    ExternM2,
}

/// [`analyze_modules_with_external`] for the host target.
pub fn analyze_modules_opt(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    main: Option<&CompilationUnit>,
) -> Result<TypedProgram, Vec<ParseError>> {
    analyze_modules_with_external(defs, impls, main, &BTreeSet::new(), Target::host())
}

/// Analyze the units for `target`, whose registers an ASM statement names.
pub fn analyze_modules_with_external(
    defs: &[&CompilationUnit],
    impls: &[&CompilationUnit],
    main: Option<&CompilationUnit>,
    external_m2_mods: &BTreeSet<String>,
    target: Target,
) -> Result<TypedProgram, Vec<ParseError>> {
    let mut sema = Sema::new(target);
    sema.dialect = (main.into_iter().chain(impls.iter().copied()))
        .chain(defs.iter().copied())
        .find(|u| u.span.unit != STDLIB_UNIT)
        .map_or(Dialect::default(), |u| u.dialect);
    sema.register_system_module();
    sema.register_runtime_module();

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
    for &u in impls {
        match &u.kind {
            UnitKind::Implementation(im) => {
                impl_names.insert(im.name.name.as_str());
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
        sema.def_binding_mode = if impl_names.contains(dm.name.name.as_str()) {
            DefBindingMode::Local
        } else if external_m2_mods.contains(dm.name.name.as_str()) {
            DefBindingMode::ExternM2
        } else {
            DefBindingMode::ForeignC
        };
        sema.check_definition_module(mid, u, dm);
        sema.def_binding_mode = DefBindingMode::Local;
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
    for idx in impl_order {
        let (u, im) = impl_list[idx];
        sema.check_implementation_module(u, im);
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

    if sema.errors.is_empty() {
        Ok(TypedProgram {
            types: sema.types,
            globals: sema.globals,
            procs: sema.procs,
            init_procs: sema.init_procs,
            finally_procs: sema.finally_procs,
            main_proc,
            uses_exceptions: sema.uses_exceptions,
            uses_args: sema.uses_args,
            uses_protection: sema.uses_protection,
            uses_termination: sema.uses_termination,
        })
    } else {
        Err(sema.errors)
    }
}

struct Sema {
    types: TypeTable,
    /// The names an implementation module sees through its definition
    /// module's imports; its own import of one rebinds it.
    def_import_names: BTreeSet<String>,
    globals: Vec<GlobalVar>,
    procs: Vec<TypedProc>,
    init_procs: Vec<ProcId>,
    finally_procs: Vec<ProcId>,
    modules: Vec<ModuleExports>,
    module_by_name: BTreeMap<String, usize>,
    scopes: Vec<BTreeMap<String, Sym>>,
    universe: BTreeMap<String, Sym>,
    proc_stack: Vec<ProcCtx>,
    errors: Vec<ParseError>,
    prefix_stack: Vec<String>,
    uses_exceptions: bool,
    uses_args: bool,
    uses_protection: bool,
    uses_termination: bool,
    current_module_priority: Option<i64>,
    def_binding_mode: DefBindingMode,
    defer_inline_pointers: bool,
    deferred_ptr_targets: Vec<(M2TypeId, TypeId, Span)>,
    layout_done: BTreeSet<M2TypeId>,
    /// The compilation's dialect: that of the units given, whose rules
    /// apply to the bundled library modules a program imports too.
    dialect: Dialect,
    /// The target an ASM statement's constraints and clobbers name.
    target: Target,
}

impl Sema {
    fn new(target: Target) -> Self {
        let types = TypeTable::for_target(target);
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
        universe.insert(String::from("SHORTREAL"), Sym::Type(types.ty_real));
        universe.insert(String::from("REAL"), Sym::Type(types.ty_real));
        universe.insert(String::from("LONGREAL"), Sym::Type(types.ty_longreal));
        universe.insert(String::from("COMPLEX"), Sym::Type(types.ty_complex));
        universe.insert(String::from("LONGCOMPLEX"), Sym::Type(types.ty_longcomplex));
        universe.insert(String::from("BITSET"), Sym::Type(types.ty_bitset));
        universe.insert(String::from("PROC"), Sym::Type(types.ty_proc));
        universe.insert(
            String::from("TRUE"),
            Sym::Const {
                val: ConstVal::Bool(true),
                ty: types.ty_boolean,
            },
        );
        universe.insert(
            String::from("FALSE"),
            Sym::Const {
                val: ConstVal::Bool(false),
                ty: types.ty_boolean,
            },
        );
        universe.insert(
            String::from("NIL"),
            Sym::Const {
                val: ConstVal::Nil,
                ty: types.ty_nil,
            },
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

        Self {
            types,
            globals: Vec::new(),
            procs: Vec::new(),
            init_procs: Vec::new(),
            finally_procs: Vec::new(),
            def_import_names: BTreeSet::new(),
            modules: Vec::new(),
            module_by_name: BTreeMap::new(),
            scopes: Vec::new(),
            universe,
            proc_stack: Vec::new(),
            errors: Vec::new(),
            prefix_stack: Vec::new(),
            uses_exceptions: false,
            uses_args: false,
            uses_protection: false,
            uses_termination: false,
            current_module_priority: None,
            def_binding_mode: DefBindingMode::Local,
            defer_inline_pointers: false,
            deferred_ptr_targets: Vec::new(),
            layout_done: BTreeSet::new(),
            dialect: Dialect::default(),
            target,
        }
    }

    fn register_system_module(&mut self) {
        let mid = self.alloc_module(String::from("SYSTEM"));
        let mut items = BTreeMap::new();
        items.insert(String::from("ADDRESS"), Sym::Type(self.types.ty_address));
        items.insert(String::from("PROCESS"), Sym::Type(self.types.ty_address));
        items.insert(String::from("WORD"), Sym::Type(self.types.ty_word));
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
        items.insert(String::from("REAL32"), Sym::Type(self.types.ty_real));
        items.insert(String::from("REAL64"), Sym::Type(self.types.ty_longreal));
        items.insert(String::from("COMPLEX32"), Sym::Type(self.types.ty_complex));
        items.insert(
            String::from("COMPLEX64"),
            Sym::Type(self.types.ty_longcomplex),
        );
        for (name, hi, width, sz) in [
            ("BITSET8", 7i128, IntWidth::I8, 1u64),
            ("BITSET16", 15i128, IntWidth::I16, 2u64),
            ("BITSET32", 31i128, IntWidth::I32, 4u64),
        ] {
            let sub = self.types.add(
                M2TypeKind::Subrange {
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
            Sym::Const {
                val: ConstVal::Int(8),
                ty: self.types.ty_int_lit,
            },
        );
        items.insert(
            String::from("LOCSPERWORD"),
            Sym::Const {
                val: ConstVal::Int(self.types.ptr_width as i128),
                ty: self.types.ty_int_lit,
            },
        );
        items.insert(
            String::from("LOCSPERBYTE"),
            Sym::Const {
                val: ConstVal::Int(1),
                ty: self.types.ty_int_lit,
            },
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
            ("SqrtF32", ExternPrim::SqrtF32),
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
            def_imports: Vec::new(),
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
        if self.errors.len() < MAX_SEMA_ERRORS {
            self.errors.push(ParseError::new(kind, span, msg));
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
            if let Some(from) = &imp.from {
                let target_mid = self.module_by_name.get(&from.name).copied().or_else(|| {
                    match enclosing.and_then(|e| e.get(&from.name)) {
                        Some(Sym::Module(mid)) => Some(*mid),
                        _ => None,
                    }
                });
                if let Some(mid) = target_mid {
                    let mut implicit_variants: BTreeSet<String> = BTreeSet::new();
                    for name in &imp.names {
                        if let Some(sym) = self.modules[mid].items.get(&name.name).cloned() {
                            if !implicit_variants.contains(&name.name) {
                                self.define(name.name.clone(), sym.clone(), name.span);
                            }
                            if let Sym::Type(tid) = sym
                                && let M2TypeKind::Enum { variants, .. } =
                                    self.types.get(tid).kind.clone()
                            {
                                for v in variants {
                                    if let Some(vsym) = self.modules[mid].items.get(&v).cloned()
                                        && let Some(top) = self.scopes.last_mut()
                                        && !top.contains_key(&v)
                                    {
                                        top.insert(v.clone(), vsym);
                                        implicit_variants.insert(v);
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
                    if let Some(&mid) = self.module_by_name.get(&name.name) {
                        self.define(name.name.clone(), Sym::Module(mid), name.span);
                    } else if let Some(sym) = enclosing.and_then(|e| e.get(&name.name)).cloned() {
                        self.define(name.name.clone(), sym.clone(), name.span);
                        if let Sym::Type(tid) = sym {
                            let resolved = self.types.resolve_opaque(tid);
                            if let M2TypeKind::Enum { variants, .. } =
                                self.types.get(resolved).kind.clone()
                                && let Some(top) = self.scopes.last_mut()
                            {
                                for (idx, v) in variants.into_iter().enumerate() {
                                    let vsym = enclosing
                                        .and_then(|e| e.get(&v))
                                        .cloned()
                                        .unwrap_or(Sym::Const {
                                            val: ConstVal::Int(idx as i128),
                                            ty: resolved,
                                        });
                                    top.entry(v).or_insert(vsym);
                                }
                            }
                        }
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
    ) {
        self.prefix_stack.push(dm.name.name.clone());
        self.push_scope();
        self.process_imports(&dm.imports, None);

        let mut declared_names: Vec<String> = Vec::new();
        self.register_decl_headers(unit, &dm.decls, true, &mut declared_names);
        self.resolve_decl_types_and_sigs(unit, &dm.decls, true, true, None);

        let scope = self.pop_scope();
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
            for name in declared_names {
                if let Some(sym) = scope.get(&name) {
                    exports.insert(name, sym.clone());
                    self.export_enum_variants(sym, &scope, &mut exports);
                }
            }
        }
        self.modules[mid].items = exports;
        self.modules[mid].def_imports = dm.imports.clone();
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
                    let vsym = scope.get(v).cloned().unwrap_or(Sym::Const {
                        val: ConstVal::Int(idx as i128),
                        ty: resolved,
                    });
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
        let span = unit.expr(pexpr).span;
        let (val, _) = self.eval_const_expr(unit, pexpr);
        let n = self.const_to_ord(&val, span) as i64;
        self.uses_protection = true;
        Some(n)
    }

    fn check_implementation_module(&mut self, unit: &CompilationUnit, im: &ModuleUnit) {
        let Some(&def_mid) = self.module_by_name.get(&im.name.name) else {
            self.error(
                ErrorKind::Name,
                im.name.span,
                format!(
                    "no matching DEFINITION MODULE for IMPLEMENTATION MODULE '{}'",
                    im.name.name
                ),
            );
            return;
        };
        let def_items = self.modules[def_mid].items.clone();
        let def_imports = self.modules[def_mid].def_imports.clone();
        self.prefix_stack.push(im.name.name.clone());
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
        let saved_prio = self.current_module_priority;
        self.current_module_priority = self.eval_module_priority(unit, im.priority);
        self.check_module_block(unit, &im.block, Some(&def_items), false);
        self.current_module_priority = saved_prio;
        self.pop_scope();
        self.prefix_stack.pop();
    }

    fn check_program_module(&mut self, unit: &CompilationUnit, pm: &ModuleUnit) -> ProcId {
        self.prefix_stack.push(pm.name.name.clone());
        self.push_scope();
        self.process_imports(&pm.imports, None);
        let saved_prio = self.current_module_priority;
        self.current_module_priority = self.eval_module_priority(unit, pm.priority);
        let main_id = self.check_module_block(unit, &pm.block, None, true);
        self.current_module_priority = saved_prio;
        self.pop_scope();
        self.prefix_stack.pop();
        main_id.expect("program module creates main")
    }

    fn check_module_block(
        &mut self,
        unit: &CompilationUnit,
        block: &ModuleBlock,
        def_items: Option<&BTreeMap<String, Sym>>,
        is_program: bool,
    ) -> Option<ProcId> {
        let mut declared = Vec::new();
        self.register_decl_headers(unit, &block.decls, false, &mut declared);
        self.resolve_decl_types_and_sigs(unit, &block.decls, false, false, def_items);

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
            });
            self.proc_stack.push(ProcCtx {
                id: main_id,
                depth: 0,
                return_type: Some(self.types.ty_integer),
                is_main: true,
                in_except: false,
                loop_depth: 0,
                with_scopes: Vec::new(),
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
        });
        self.proc_stack.push(ProcCtx {
            id: pid,
            depth,
            return_type: None,
            is_main: false,
            in_except: false,
            loop_depth: 0,
            with_scopes: Vec::new(),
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
        self.check_module_block(unit, &lm.block, None, false);
        self.current_module_priority = saved_prio;
        let local_scope = self.pop_scope();
        self.prefix_stack.pop();
        self.scopes = saved_scopes;

        if let Some(exp) = &lm.export {
            let mid = self.alloc_module(lm.name.name.clone());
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
                                    let vsym = local_scope.get(&v).cloned().unwrap_or(Sym::Const {
                                        val: ConstVal::Int(idx as i128),
                                        ty: resolved,
                                    });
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
            self.modules[mid].items = items;
            if exp.qualified {
                self.define(lm.name.name.clone(), Sym::Module(mid), lm.name.span);
            } else if let Some(top) = self.scopes.last_mut() {
                top.entry(lm.name.name.clone()).or_insert(Sym::Module(mid));
            }
        }
    }

    fn register_decl_headers(
        &mut self,
        unit: &CompilationUnit,
        decls: &[DeclId],
        is_def: bool,
        declared: &mut Vec<String>,
    ) {
        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Type(td) => {
                    let already_opaque = self
                        .scopes
                        .last()
                        .and_then(|s| s.get(&td.name.name))
                        .and_then(|s| match s {
                            Sym::Type(tid) => match &self.types.get(*tid).kind {
                                M2TypeKind::Opaque { concrete: None, .. } => Some(*tid),
                                _ => None,
                            },
                            _ => None,
                        });
                    if already_opaque.is_some() {
                        continue;
                    }
                    let tid = if td.ty.is_none() && is_def {
                        let mod_name = self.prefix_stack.last().cloned().unwrap_or_default();
                        let pw = self.types.ptr_width;
                        self.types.add(
                            M2TypeKind::Opaque {
                                module: mod_name,
                                name: td.name.name.clone(),
                                concrete: None,
                            },
                            pw,
                            pw,
                        )
                    } else {
                        self.types.add(M2TypeKind::ForwardPlaceholder, 0, 1)
                    };
                    declared.push(td.name.name.clone());
                    self.define(td.name.name.clone(), Sym::Type(tid), td.name.span);
                }
                DeclKind::Const(cd) if is_def => declared.push(cd.name.name.clone()),
                DeclKind::Var(vd) if is_def => {
                    for spec in &vd.vars {
                        declared.push(spec.name.name.clone());
                    }
                }
                DeclKind::Proc(pd) if is_def => declared.push(pd.heading.name.name.clone()),
                _ => {}
            }
        }
    }

    fn type_uses_pending(
        unit: &CompilationUnit,
        id: TypeId,
        pending_types: &BTreeSet<String>,
        pending_consts: &BTreeSet<String>,
    ) -> bool {
        Self::visit_type_names(unit, id, &mut |n, type_only| {
            pending_types.contains(n) || (!type_only && pending_consts.contains(n))
        })
    }

    /// Visit the names an expression reads, `f(name, type_only)` with
    /// `type_only` set where only a type may stand; true once `f` is.
    fn visit_expr_names(
        unit: &CompilationUnit,
        id: ExprId,
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        match &unit.expr(id).kind {
            ExprKind::Int { .. }
            | ExprKind::Real(_)
            | ExprKind::Char(_)
            | ExprKind::String { .. } => false,
            ExprKind::Paren(e) | ExprKind::Unary { operand: e, .. } => {
                Self::visit_expr_names(unit, *e, f)
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                Self::visit_expr_names(unit, *lhs, f) || Self::visit_expr_names(unit, *rhs, f)
            }
            ExprKind::Designator(d) => {
                f(&d.base.name, false)
                    || d.selectors.iter().any(|s| match s {
                        Selector::Index { indices, .. } => {
                            indices.iter().any(|&e| Self::visit_expr_names(unit, e, f))
                        }
                        _ => false,
                    })
            }
            ExprKind::Call { callee, args } => {
                f(&callee.base.name, false)
                    || args.iter().any(|&a| Self::visit_expr_names(unit, a, f))
            }
            ExprKind::Constructor { ty, elements } => {
                ty.as_ref()
                    .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
                    || elements.iter().any(|el| match el {
                        ConstructorElement::Single(e) => Self::visit_expr_names(unit, *e, f),
                        ConstructorElement::Range { low, high, .. } => {
                            Self::visit_expr_names(unit, *low, f)
                                || Self::visit_expr_names(unit, *high, f)
                        }
                        ConstructorElement::Repeated { value, count, .. } => {
                            Self::visit_expr_names(unit, *value, f)
                                || Self::visit_expr_names(unit, *count, f)
                        }
                    })
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                (elem_ty.parts.len() == 1 && f(&elem_ty.parts[0].name, true))
                    || elements.iter().any(|el| match el {
                        ConstructorElement::Single(e) => Self::visit_expr_names(unit, *e, f),
                        ConstructorElement::Range { low, high, .. } => {
                            Self::visit_expr_names(unit, *low, f)
                                || Self::visit_expr_names(unit, *high, f)
                        }
                        ConstructorElement::Repeated { value, count, .. } => {
                            Self::visit_expr_names(unit, *value, f)
                                || Self::visit_expr_names(unit, *count, f)
                        }
                    })
            }
        }
    }

    fn visit_fields_names(
        unit: &CompilationUnit,
        fields: &[FieldList],
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        fields.iter().any(|fl| match fl {
            FieldList::Fixed { ty, .. } => Self::visit_type_names(unit, *ty, f),
            FieldList::Variant {
                tag_type,
                variants,
                else_fields,
                ..
            } => {
                (tag_type.parts.len() == 1 && f(&tag_type.parts[0].name, true))
                    || variants.iter().any(|v| {
                        v.labels.iter().any(|l| match l {
                            CaseLabel::Single(e) => Self::visit_expr_names(unit, *e, f),
                            CaseLabel::Range { low, high, .. } => {
                                Self::visit_expr_names(unit, *low, f)
                                    || Self::visit_expr_names(unit, *high, f)
                            }
                        }) || Self::visit_fields_names(unit, &v.fields, f)
                    })
                    || else_fields
                        .as_ref()
                        .is_some_and(|ef| Self::visit_fields_names(unit, ef, f))
            }
        })
    }

    /// [`Self::visit_expr_names`] for a type; a name behind POINTER TO is
    /// not read, as a pointer may name a type declared after it.
    fn visit_type_names(
        unit: &CompilationUnit,
        id: TypeId,
        f: &mut dyn FnMut(&str, bool) -> bool,
    ) -> bool {
        match &unit.ty(id).kind {
            TypeKind::Pointer { .. } | TypeKind::Enum(_) => false,
            TypeKind::Named(q) => q.parts.len() == 1 && f(&q.parts[0].name, true),
            TypeKind::Subrange { base, low, high } => {
                base.as_ref()
                    .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
                    || Self::visit_expr_names(unit, *low, f)
                    || Self::visit_expr_names(unit, *high, f)
            }
            TypeKind::Array { indices, elem } => {
                indices.iter().any(|&i| Self::visit_type_names(unit, i, f))
                    || Self::visit_type_names(unit, *elem, f)
            }
            TypeKind::Set { base, .. } => Self::visit_type_names(unit, *base, f),
            TypeKind::Record { fields } => Self::visit_fields_names(unit, fields, f),
            TypeKind::Procedure {
                params,
                return_type,
                ..
            } => {
                params
                    .iter()
                    .any(|p| p.ty.base.parts.len() == 1 && f(&p.ty.base.parts[0].name, true))
                    || return_type
                        .as_ref()
                        .is_some_and(|q| q.parts.len() == 1 && f(&q.parts[0].name, true))
            }
        }
    }

    fn resolve_one_type_decl(
        &mut self,
        unit: &CompilationUnit,
        td: &super::ast::TypeDecl,
        is_def: bool,
    ) -> Option<(M2TypeId, Span)> {
        let ast_ty = td.ty?;
        let tid = match self.scopes.last().and_then(|s| s.get(&td.name.name)) {
            Some(Sym::Type(tid)) => *tid,
            _ => return None,
        };
        let resolved = self.resolve_type(unit, ast_ty);
        let is_opaque = matches!(self.types.get(tid).kind, M2TypeKind::Opaque { .. });
        if is_opaque {
            if let M2TypeKind::Opaque { concrete, .. } = &mut self.types.get_mut(tid).kind {
                *concrete = Some(resolved);
            }
            self.types.set_name(resolved, td.name.name.clone());
            let sz = self.types.get(resolved).size;
            let al = self.types.get(resolved).align;
            self.types.get_mut(tid).size = sz;
            self.types.get_mut(tid).align = al;
            self.layout_done.clear();
        } else if matches!(unit.ty(ast_ty).kind, TypeKind::Named(_)) && resolved != tid {
            let sz = self.types.get(resolved).size;
            let al = self.types.get(resolved).align;
            self.types.get_mut(tid).kind = M2TypeKind::Alias(resolved);
            self.types.get_mut(tid).size = sz;
            self.types.get_mut(tid).align = al;
            self.layout_done.clear();
            if let Some(top) = self.scopes.last_mut() {
                top.insert(td.name.name.clone(), Sym::Type(resolved));
            }
            let target_enum = self.types.resolve_opaque(resolved);
            if is_def
                && let M2TypeKind::Enum { variants, .. } = self.types.get(target_enum).kind.clone()
                && let Some(top) = self.scopes.last_mut()
            {
                for (idx, vname) in variants.iter().enumerate() {
                    top.entry(vname.clone()).or_insert(Sym::Const {
                        val: ConstVal::Int(idx as i128),
                        ty: target_enum,
                    });
                }
            }
        } else {
            let target = self.types.get(resolved).clone();
            *self.types.get_mut(tid) = target;
            self.types.set_name(tid, td.name.name.clone());
            if let M2TypeKind::Enum { variants, .. } = self.types.get(tid).kind.clone() {
                for (idx, vname) in variants.iter().enumerate() {
                    if let Some(top) = self.scopes.last_mut() {
                        top.insert(
                            vname.clone(),
                            Sym::Const {
                                val: ConstVal::Int(idx as i128),
                                ty: tid,
                            },
                        );
                    }
                }
            }
        }
        Some((tid, td.name.span))
    }

    fn resolve_decl_types_and_sigs(
        &mut self,
        unit: &CompilationUnit,
        decls: &[DeclId],
        is_def: bool,
        exported: bool,
        def_items: Option<&BTreeMap<String, Sym>>,
    ) {
        let mut defined_tids = Vec::new();
        let mut type_decls: Vec<(DeclId, bool)> = Vec::new();
        let mut const_decls: Vec<(DeclId, bool)> = Vec::new();
        let mut proc_consts: Vec<DeclId> = Vec::new();
        let mut pending_types: BTreeSet<String> = BTreeSet::new();
        let mut pending_consts: BTreeSet<String> = BTreeSet::new();
        let mut local_proc_names: BTreeSet<String> = BTreeSet::new();
        let mut local_mod_names: BTreeSet<String> = BTreeSet::new();
        let mut has_local_mods = false;

        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Proc(pd) => {
                    local_proc_names.insert(pd.heading.name.name.clone());
                }
                DeclKind::LocalModule(lm) => {
                    has_local_mods = true;
                    local_mod_names.insert(lm.name.name.clone());
                    if let Some(exp) = &lm.export {
                        for n in &exp.names {
                            local_mod_names.insert(n.name.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        for name in &local_mod_names {
            pending_types.insert(name.clone());
        }

        for &did in decls {
            match &unit.decl(did).kind {
                DeclKind::Type(td) if td.ty.is_some() => {
                    pending_types.insert(td.name.name.clone());
                    type_decls.push((did, false));
                }
                DeclKind::Const(cd) => {
                    let is_proc_alias = match &unit.expr(cd.value).kind {
                        ExprKind::Designator(d) => {
                            (d.selectors.is_empty() && local_proc_names.contains(&d.base.name))
                                || matches!(
                                    d.clone()
                                        .into_qual_ident()
                                        .ok()
                                        .and_then(|q| self.lookup_qual_silent(&q)),
                                    Some(
                                        Sym::Proc(_)
                                            | Sym::Foreign { .. }
                                            | Sym::Extern(_)
                                            | Sym::Builtin(_)
                                    )
                                )
                        }
                        _ => false,
                    };
                    if is_proc_alias {
                        proc_consts.push(did);
                    } else {
                        pending_consts.insert(cd.name.name.clone());
                        const_decls.push((did, false));
                    }
                }
                _ => {}
            }
        }

        let prev_defer_ptrs = self.defer_inline_pointers;
        let saved_ptr_targets = core::mem::take(&mut self.deferred_ptr_targets);
        self.defer_inline_pointers = true;

        // Pass 0: resolve enumeration TYPE declarations first so their variant
        // constants are visible to all other CONST and TYPE declarations.
        for (did, done) in &mut type_decls {
            if let DeclKind::Type(td) = &unit.decl(*did).kind
                && let Some(ast_ty) = td.ty
                && matches!(unit.ty(ast_ty).kind, TypeKind::Enum(_))
            {
                if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                    defined_tids.push(pair);
                }
                pending_types.remove(&td.name.name);
                *done = true;
            }
        }

        // Resolve TYPE and CONST declarations in dependency order (supporting
        // out-of-order TYPE/CONST/VAR within a block).
        self.resolve_types_and_consts_in_order(
            unit,
            &mut type_decls,
            &mut const_decls,
            &mut pending_types,
            &mut pending_consts,
            &mut defined_tids,
            is_def,
        );

        let in_proc = self.proc_stack.last().map(|p| p.id);
        let mut done_vars: BTreeSet<u32> = BTreeSet::new();
        let mut done_procs: BTreeSet<u32> = BTreeSet::new();

        if has_local_mods {
            // Register non-dependent VARs and PROCEDURE headings first so local
            // modules can IMPORT them from the enclosing scope.
            for &did in decls {
                if let DeclKind::Var(vd) = &unit.decl(did).kind
                    && !Self::type_uses_pending(unit, vd.ty, &pending_types, &pending_consts)
                {
                    self.register_var_decl(unit, vd, in_proc, exported);
                    done_vars.insert(did.0);
                }
            }
            for &did in decls {
                if let DeclKind::Proc(pd) = &unit.decl(did).kind {
                    let uses_pend = pd
                        .heading
                        .params
                        .iter()
                        .any(|sec| pending_types.contains(&sec.ty.base.parts[0].name))
                        || pd
                            .heading
                            .return_type
                            .as_ref()
                            .is_some_and(|r| pending_types.contains(&r.parts[0].name));
                    if !uses_pend {
                        self.register_proc_heading(unit, pd, is_def, exported, def_items);
                        done_procs.insert(did.0);
                    }
                }
            }
            for &did in decls {
                if let DeclKind::LocalModule(lm) = &unit.decl(did).kind {
                    self.check_local_module(unit, lm);
                }
            }
            for name in &local_mod_names {
                pending_types.remove(name);
            }
            self.resolve_types_and_consts_in_order(
                unit,
                &mut type_decls,
                &mut const_decls,
                &mut pending_types,
                &mut pending_consts,
                &mut defined_tids,
                is_def,
            );
        }

        // Resolve any remaining cyclic or unresolved TYPE declarations, so
        // their layout and diagnostics have a type to name.
        for (did, done) in &mut type_decls {
            if !*done && let DeclKind::Type(td) = &unit.decl(*did).kind {
                if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                    defined_tids.push(pair);
                }
                pending_types.remove(&td.name.name);
                *done = true;
            }
        }

        // Now resolve deferred inline POINTER TO <anonymous type> pointees
        // (allowing e.g. `List = POINTER TO RECORD ... sub ... END; sub = [3..9];`).
        self.defer_inline_pointers = false;
        while !self.deferred_ptr_targets.is_empty() {
            let batch = core::mem::take(&mut self.deferred_ptr_targets);
            for (placeholder, ast_ty, pspan) in batch {
                let resolved = self.resolve_type(unit, ast_ty);
                let target = self.types.get(resolved).clone();
                *self.types.get_mut(placeholder) = target;
                self.layout_done.clear();
                defined_tids.push((placeholder, pspan));
            }
        }
        self.defer_inline_pointers = prev_defer_ptrs;
        self.deferred_ptr_targets = saved_ptr_targets;

        for (tid, span) in defined_tids {
            let mut visiting = BTreeSet::new();
            self.compute_layout(tid, &mut visiting, span);
        }

        for (did, done) in &mut const_decls {
            if !*done && let DeclKind::Const(cd) = &unit.decl(*did).kind {
                let (val, ty) = self.eval_const_expr(unit, cd.value);
                self.define(cd.name.name.clone(), Sym::Const { val, ty }, cd.name.span);
                pending_consts.remove(&cd.name.name);
                *done = true;
            }
        }

        for &did in decls {
            if !done_vars.contains(&did.0)
                && let DeclKind::Var(vd) = &unit.decl(did).kind
            {
                self.register_var_decl(unit, vd, in_proc, exported);
            }
        }

        for &did in decls {
            if !done_procs.contains(&did.0)
                && let DeclKind::Proc(pd) = &unit.decl(did).kind
            {
                self.register_proc_heading(unit, pd, is_def, exported, def_items);
            }
        }
        for did in proc_consts {
            if let DeclKind::Const(cd) = &unit.decl(did).kind
                && let ExprKind::Designator(d) = &unit.expr(cd.value).kind
                && let Ok(q) = d.clone().into_qual_ident()
                && let Some(
                    sym @ (Sym::Proc(_) | Sym::Foreign { .. } | Sym::Extern(_) | Sym::Builtin(_)),
                ) = self.lookup_qual(&q)
            {
                self.define(cd.name.name.clone(), sym, cd.name.span);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve_types_and_consts_in_order(
        &mut self,
        unit: &CompilationUnit,
        type_decls: &mut [(DeclId, bool)],
        const_decls: &mut [(DeclId, bool)],
        pending_types: &mut BTreeSet<String>,
        pending_consts: &mut BTreeSet<String>,
        defined_tids: &mut Vec<(M2TypeId, Span)>,
        is_def: bool,
    ) {
        // Each declaration waits for the pending declarations whose names it
        // reads (Kahn's algorithm); one naming a pending name no declaration
        // here supplies, or caught in a cycle, stays unresolved as before.
        let declared_type = |did: DeclId| match &unit.decl(did).kind {
            DeclKind::Type(td) => td.ty.is_some(),
            _ => false,
        };
        let mut order: Vec<(DeclId, bool, usize)> = Vec::new();
        for (slot, d) in type_decls.iter().enumerate() {
            if !d.1 && declared_type(d.0) {
                order.push((d.0, true, slot));
            }
        }
        for (slot, d) in const_decls.iter().enumerate() {
            if !d.1 {
                order.push((d.0, false, slot));
            }
        }
        order.sort_by_key(|d| d.0.0);
        let name_of = |did: DeclId| match &unit.decl(did).kind {
            DeclKind::Type(td) => td.name.name.as_str(),
            DeclKind::Const(cd) => cd.name.name.as_str(),
            _ => "",
        };
        let mut index: BTreeMap<&str, usize> = BTreeMap::new();
        for (i, &(did, _, _)) in order.iter().enumerate() {
            index.entry(name_of(did)).or_insert(i);
        }
        let mut waiting = alloc::vec![0usize; order.len()];
        let mut dependents: Vec<Vec<usize>> = alloc::vec![Vec::new(); order.len()];
        for (i, &(did, is_type, _)) in order.iter().enumerate() {
            let mut used: BTreeSet<String> = BTreeSet::new();
            let mut note = |n: &str, type_only: bool| {
                if pending_types.contains(n) || (!type_only && pending_consts.contains(n)) {
                    used.insert(String::from(n));
                }
                false
            };
            match &unit.decl(did).kind {
                DeclKind::Type(td) if is_type => {
                    if let Some(t) = td.ty {
                        Self::visit_type_names(unit, t, &mut note);
                    }
                }
                DeclKind::Const(cd) => {
                    Self::visit_expr_names(unit, cd.value, &mut note);
                }
                _ => {}
            }
            for n in &used {
                match index.get(n.as_str()) {
                    Some(&j) => {
                        waiting[i] += 1;
                        dependents[j].push(i);
                    }
                    None => waiting[i] += 1,
                }
            }
        }
        let mut ready: alloc::collections::BinaryHeap<core::cmp::Reverse<usize>> = (0..order.len())
            .filter(|&i| waiting[i] == 0)
            .map(core::cmp::Reverse)
            .collect();
        while let Some(core::cmp::Reverse(i)) = ready.pop() {
            let (did, _, slot) = order[i];
            match &unit.decl(did).kind {
                DeclKind::Type(td) => {
                    if let Some(pair) = self.resolve_one_type_decl(unit, td, is_def) {
                        let mut visiting = BTreeSet::new();
                        self.compute_layout(pair.0, &mut visiting, pair.1);
                        defined_tids.push(pair);
                    }
                    pending_types.remove(&td.name.name);
                    type_decls[slot].1 = true;
                }
                DeclKind::Const(cd) => {
                    let (val, ty) = self.eval_const_expr(unit, cd.value);
                    self.define(cd.name.name.clone(), Sym::Const { val, ty }, cd.name.span);
                    pending_consts.remove(&cd.name.name);
                    const_decls[slot].1 = true;
                }
                _ => {}
            }
            for &k in &dependents[i] {
                waiting[k] -= 1;
                if waiting[k] == 0 {
                    ready.push(core::cmp::Reverse(k));
                }
            }
        }
    }

    fn register_var_decl(
        &mut self,
        unit: &CompilationUnit,
        vd: &super::ast::VarDecl,
        in_proc: Option<ProcId>,
        exported: bool,
    ) {
        let ty = self.resolve_type(unit, vd.ty);
        let mut visiting = BTreeSet::new();
        self.compute_layout(ty, &mut visiting, vd.vars[0].span);
        for spec in &vd.vars {
            let address = spec.address.map(|a| {
                let (val, _) = self.eval_const_expr(unit, a);
                match val {
                    ConstVal::Int(n) if n >= 0 => n as u64,
                    _ => {
                        self.error(
                            ErrorKind::Semantic,
                            spec.span,
                            "variable address must be a non-negative integer constant",
                        );
                        0
                    }
                }
            });
            if let Some(pid) = in_proc {
                let lid = LocalId(self.procs[pid.index()].locals.len() as u32);
                self.procs[pid.index()].locals.push(LocalVar {
                    name: spec.name.name.clone(),
                    ty,
                    captured: false,
                    span: spec.span,
                });
                self.define(
                    spec.name.name.clone(),
                    Sym::Local {
                        proc: pid,
                        id: lid,
                        ty,
                    },
                    spec.span,
                );
            } else {
                let gid = self.alloc_global(GlobalVar {
                    name: self.mangle(&spec.name.name),
                    qualified_name: self.qualify(&spec.name.name),
                    ty,
                    exported,
                    address,
                    span: spec.span,
                });
                self.define(
                    spec.name.name.clone(),
                    Sym::Global { id: gid, ty },
                    spec.span,
                );
            }
        }
    }

    fn register_proc_heading(
        &mut self,
        unit: &CompilationUnit,
        pd: &ProcDecl,
        is_def: bool,
        exported: bool,
        def_items: Option<&BTreeMap<String, Sym>>,
    ) {
        let sig = self.resolve_proc_sig(unit, &pd.heading);
        let mut params = Vec::new();
        for sec in &pd.heading.params {
            let fty = self.resolve_formal_type(unit, &sec.ty);
            for n in &sec.names {
                params.push(ParamVar {
                    name: n.name.clone(),
                    ty: fty,
                    is_var: sec.is_var,
                    allow_nil: sec.allow_nil,
                    captured: false,
                    span: n.span,
                });
            }
        }

        // A `["C"]` procedure is named by its identifier, which is what a C
        // caller or the platform binds to.
        let symbol = if pd.heading.c_name {
            pd.heading.name.name.clone()
        } else {
            self.mangle(&pd.heading.name.name)
        };
        if pd.heading.c_name && !self.proc_stack.is_empty() {
            self.error(
                ErrorKind::Semantic,
                pd.heading.span,
                format!(
                    "procedure '{}' carries the \"C\" language tag but is not declared at module level",
                    pd.heading.name.name
                ),
            );
        }
        let existing = self
            .scopes
            .last()
            .and_then(|s| s.get(&pd.heading.name.name))
            .cloned()
            .or_else(|| {
                def_items
                    .and_then(|d| d.get(&pd.heading.name.name))
                    .cloned()
            });

        if let Some(Sym::Proc(pid)) = existing {
            let (prev_defined, prev_sig) = {
                let prev = &self.procs[pid.index()];
                (
                    prev.defined,
                    ProcSig {
                        params: prev
                            .params
                            .iter()
                            .map(|p| ParamSig {
                                is_var: p.is_var,
                                allow_nil: p.allow_nil,
                                ty: p.ty,
                            })
                            .collect(),
                        return_type: prev.return_type,
                        optional_result: prev.optional_result,
                    },
                )
            };
            if !self.sigs_match(&prev_sig, &sig) {
                self.error(
                    ErrorKind::Type,
                    pd.heading.span,
                    format!(
                        "procedure '{}' signature does not match prior declaration",
                        pd.heading.name.name
                    ),
                );
            }
            if self.procs[pid.index()].name != symbol {
                self.error(
                    ErrorKind::Semantic,
                    pd.heading.span,
                    format!(
                        "procedure '{}' carries the \"C\" language tag in only one of its declarations",
                        pd.heading.name.name
                    ),
                );
            }
            if matches!(pd.body, ProcBody::Defined(_)) {
                if prev_defined {
                    self.error(
                        ErrorKind::Semantic,
                        pd.heading.name.span,
                        format!(
                            "duplicate definition of procedure '{}'",
                            pd.heading.name.name
                        ),
                    );
                } else {
                    self.procs[pid.index()].params = params;
                    self.procs[pid.index()].return_type = sig.return_type;
                    self.procs[pid.index()].optional_result |= sig.optional_result;
                    self.procs[pid.index()].defined = true;
                    self.procs[pid.index()].module_priority = self.current_module_priority;
                }
            }
            return;
        }

        if is_def && self.def_binding_mode != DefBindingMode::Local {
            let c_abi = self.def_binding_mode == DefBindingMode::ForeignC;
            let symbol = if c_abi {
                pd.heading.name.name.clone()
            } else {
                self.mangle(&pd.heading.name.name)
            };
            self.define(
                pd.heading.name.name.clone(),
                Sym::Foreign {
                    symbol,
                    sig,
                    is_variadic: c_abi && pd.heading.is_variadic,
                    c_abi,
                },
                pd.heading.name.span,
            );
            return;
        }

        let parent = self.proc_stack.last().map(|p| p.id);
        let depth = self.proc_stack.last().map_or(0, |p| p.depth + 1);
        let defined = matches!(pd.body, ProcBody::Defined(_)) && !is_def;
        let pid = self.alloc_proc(TypedProc {
            id: ProcId(0),
            name: symbol,
            params,
            return_type: sig.return_type,
            locals: Vec::new(),
            body: Vec::new(),
            except_body: None,
            defined,
            exported: exported || pd.heading.c_name,
            parent,
            depth,
            needs_static_link: false,
            has_capture_frame: false,
            is_main: false,
            module_priority: self.current_module_priority,
            span: pd.heading.span,
            optional_result: sig.optional_result,
        });
        self.define(
            pd.heading.name.name.clone(),
            Sym::Proc(pid),
            pd.heading.name.span,
        );
    }

    fn sigs_match(&self, a: &ProcSig, b: &ProcSig) -> bool {
        a.params.len() == b.params.len()
            && a.params
                .iter()
                .zip(&b.params)
                .all(|(x, y)| x.is_var == y.is_var && self.types.same_formal_type(x.ty, y.ty))
            && match (a.return_type, b.return_type) {
                (Some(ra), Some(rb)) => self.types.same_type(ra, rb),
                (None, None) => true,
                _ => false,
            }
    }

    fn resolve_proc_sig(&mut self, unit: &CompilationUnit, h: &ProcHeading) -> ProcSig {
        let mut params = Vec::new();
        for sec in &h.params {
            let ty = self.resolve_formal_type(unit, &sec.ty);
            for _ in &sec.names {
                params.push(ParamSig {
                    is_var: sec.is_var,
                    allow_nil: sec.allow_nil,
                    ty,
                });
            }
        }
        let return_type = h.return_type.as_ref().map(|q| self.resolve_named_type(q));
        ProcSig {
            params,
            return_type,
            optional_result: h.optional_return,
        }
    }

    fn resolve_formal_type(&mut self, _unit: &CompilationUnit, ft: &FormalType) -> M2TypeId {
        let base = self.resolve_named_type(&ft.base);
        if ft.open_array_dims == 0 {
            base
        } else {
            let pw = self.types.ptr_width;
            self.types.add(
                M2TypeKind::OpenArray {
                    dims: ft.open_array_dims,
                    elem: base,
                },
                pw,
                pw,
            )
        }
    }

    fn check_proc_body(&mut self, unit: &CompilationUnit, pd: &ProcDecl) {
        let ProcBody::Defined(block) = &pd.body else {
            return;
        };
        let Some(Sym::Proc(pid)) = self.lookup(&pd.heading.name.name) else {
            return;
        };
        let depth = self.procs[pid.index()].depth;
        let return_type = self.procs[pid.index()].return_type;
        let params = self.procs[pid.index()].params.clone();

        self.prefix_stack.push(pd.heading.name.name.clone());
        self.push_scope();
        self.proc_stack.push(ProcCtx {
            id: pid,
            depth,
            return_type,
            is_main: false,
            in_except: false,
            loop_depth: 0,
            with_scopes: Vec::new(),
        });

        for (i, p) in params.iter().enumerate() {
            self.define(
                p.name.clone(),
                Sym::Param {
                    proc: pid,
                    id: ParamId(i as u32),
                    is_var: p.is_var,
                    ty: p.ty,
                },
                p.span,
            );
        }

        let mut declared = Vec::new();
        let prev_inits = self.init_procs.len();
        self.register_decl_headers(unit, &block.decls, false, &mut declared);
        self.resolve_decl_types_and_sigs(unit, &block.decls, false, false, None);
        let local_inits: Vec<ProcId> = self.init_procs.drain(prev_inits..).collect();
        for &did in &block.decls {
            if let DeclKind::Proc(nested) = &unit.decl(did).kind {
                self.check_proc_body(unit, nested);
            }
        }
        for &did in &block.decls {
            if let DeclKind::Proc(nested) = &unit.decl(did).kind
                && matches!(nested.body, ProcBody::Forward)
                && let Some(Sym::Proc(npid)) = self
                    .scopes
                    .last()
                    .and_then(|s| s.get(&nested.heading.name.name))
                    .cloned()
                && !self.procs[npid.index()].defined
            {
                self.error(
                    ErrorKind::Semantic,
                    nested.heading.name.span,
                    format!(
                        "FORWARD procedure '{}' is never defined",
                        nested.heading.name.name
                    ),
                );
            }
        }

        let cur_depth = self.procs[pid.index()].depth;
        let mut stmts: Vec<TypedStmt> = local_inits
            .into_iter()
            .map(|init_pid| {
                let static_link = if self.procs[init_pid.index()].depth == cur_depth + 1 {
                    StaticLinkSource::CurrentFrame
                } else {
                    StaticLinkSource::None
                };
                TypedStmt {
                    kind: TypedStmtKind::Call {
                        callee: Callee::Direct {
                            proc: init_pid,
                            static_link,
                        },
                        args: Vec::new(),
                        return_ty: self.types.ty_void,
                    },
                    line: Self::line_of(&unit.line_map, block.span),
                    span: block.span,
                }
            })
            .collect();
        let mut except_body = None;
        if let Some(b) = &block.body {
            stmts.extend(self.check_stmts(unit, &b.normal));
            if let Some(ex_stmts) = &b.except {
                self.uses_exceptions = true;
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.in_except = true;
                }
                except_body = Some(self.check_stmts(unit, ex_stmts));
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.in_except = false;
                }
            }
        }

        self.proc_stack.pop();
        self.pop_scope();
        self.prefix_stack.pop();
        self.procs[pid.index()].body = stmts;
        self.procs[pid.index()].except_body = except_body;
    }

    fn resolve_named_type(&mut self, q: &QualIdent) -> M2TypeId {
        match self.lookup_qual(q) {
            Some(Sym::Type(tid)) => tid,
            Some(_) => {
                self.error(
                    ErrorKind::Type,
                    q.span,
                    format!("'{}' does not name a type", q.parts.last().unwrap().name),
                );
                self.types.ty_error
            }
            None => self.types.ty_error,
        }
    }

    fn resolve_type(&mut self, unit: &CompilationUnit, id: TypeId) -> M2TypeId {
        let ty = unit.ty(id);
        match &ty.kind {
            TypeKind::Named(q) => self.resolve_named_type(q),
            TypeKind::Enum(names) => {
                let width = if names.len() <= 256 {
                    IntWidth::I8
                } else if names.len() <= 65536 {
                    IntWidth::I16
                } else {
                    IntWidth::I32
                };
                let variants: Vec<String> = names.iter().map(|n| n.name.clone()).collect();
                let tid = self.types.add(
                    M2TypeKind::Enum { variants, width },
                    width.bytes(),
                    width.bytes(),
                );
                for (i, n) in names.iter().enumerate() {
                    self.define(
                        n.name.clone(),
                        Sym::Const {
                            val: ConstVal::Int(i as i128),
                            ty: tid,
                        },
                        n.span,
                    );
                }
                tid
            }
            TypeKind::Subrange { base, low, high } => {
                let (lo_val, lo_ty) = self.eval_const_expr(unit, *low);
                let (hi_val, hi_ty) = self.eval_const_expr(unit, *high);
                let lo = self.const_to_ord(&lo_val, unit.expr(*low).span);
                let hi = self.const_to_ord(&hi_val, unit.expr(*high).span);
                if lo > hi {
                    self.error(
                        ErrorKind::Semantic,
                        ty.span,
                        format!("subrange lower bound {lo} exceeds upper bound {hi}"),
                    );
                }
                let host = if let Some(q) = base {
                    self.resolve_named_type(q)
                } else if self.types.base_type(lo_ty) == self.types.ty_char
                    || self.types.base_type(hi_ty) == self.types.ty_char
                    || matches!(lo_val, ConstVal::Char(_))
                    || matches!(hi_val, ConstVal::Char(_))
                    || matches!(&lo_val, ConstVal::String(s) if s.len() == 1)
                    || matches!(&hi_val, ConstVal::String(s) if s.len() == 1)
                {
                    self.types.ty_char
                } else if self.types.base_type(lo_ty) == self.types.ty_boolean {
                    self.types.ty_boolean
                } else if matches!(
                    self.types.get(self.types.base_type(lo_ty)).kind,
                    M2TypeKind::Enum { .. }
                ) {
                    self.types.base_type(lo_ty)
                } else if lo < 0 {
                    if lo < i32::MIN as i128 || hi > i32::MAX as i128 {
                        self.types.ty_longint
                    } else {
                        self.types.ty_integer
                    }
                } else if hi > u32::MAX as i128 {
                    self.types.ty_longcard
                } else {
                    self.types.ty_cardinal
                };
                let sz = self.types.get(host).size;
                let al = self.types.get(host).align;
                self.types.add(
                    M2TypeKind::Subrange {
                        base: host,
                        low: lo,
                        high: hi,
                    },
                    sz,
                    al,
                )
            }
            TypeKind::Array { indices, elem } => {
                let mut cur_elem = self.resolve_type(unit, *elem);
                if indices.is_empty() {
                    let (dims, inner) = match self.types.get(cur_elem).kind {
                        M2TypeKind::OpenArray { dims, elem } => (dims + 1, elem),
                        _ => (1, cur_elem),
                    };
                    let pw = self.types.ptr_width;
                    return self
                        .types
                        .add(M2TypeKind::OpenArray { dims, elem: inner }, pw, pw);
                }
                for &idx_id in indices.iter().rev() {
                    let idx_ty = self.resolve_type(unit, idx_id);
                    let (low, len) = match self.types.ordinal_bounds(idx_ty) {
                        Some((lo, hi)) if hi >= lo => {
                            let count = hi.abs_diff(lo).checked_add(1);
                            match count.and_then(|c| u64::try_from(c).ok()) {
                                Some(n) if n <= (u64::MAX / 2) => (lo, n),
                                _ => {
                                    self.error(
                                        ErrorKind::Semantic,
                                        unit.ty(idx_id).span,
                                        "array length exceeds supported maximum",
                                    );
                                    (lo, 1)
                                }
                            }
                        }
                        _ => {
                            self.error(
                                ErrorKind::Type,
                                unit.ty(idx_id).span,
                                "array index type must be a finite ordinal type",
                            );
                            (0, 1)
                        }
                    };
                    let esz = self.types.get(cur_elem).size;
                    let eal = self.types.get(cur_elem).align.max(1);
                    let most = crate::c5::compiler::types::MAX_OBJECT_BYTES as u64;
                    let stride = esz.checked_next_multiple_of(eal).unwrap_or(u64::MAX);
                    let total = match stride.checked_mul(len) {
                        Some(t) if t <= most => t,
                        _ => {
                            self.error(
                                ErrorKind::Semantic,
                                ty.span,
                                "array byte size exceeds supported maximum",
                            );
                            0
                        }
                    };
                    cur_elem = self.types.add(
                        M2TypeKind::Array {
                            index: idx_ty,
                            low,
                            len,
                            elem: cur_elem,
                            elem_stride: stride,
                        },
                        total,
                        eal,
                    );
                }
                cur_elem
            }
            TypeKind::Record { fields } => {
                let mut seen = BTreeSet::new();
                let (flat_fields, size, align) =
                    self.layout_field_lists(unit, fields, 0, &mut seen);
                let align = align.max(1);
                let aligned_size = size.checked_next_multiple_of(align).unwrap_or_else(|| {
                    self.error(
                        ErrorKind::Semantic,
                        ty.span,
                        "record byte size exceeds supported maximum",
                    );
                    0
                });
                self.types.add(
                    M2TypeKind::Record {
                        fields: flat_fields,
                    },
                    aligned_size,
                    align,
                )
            }
            TypeKind::Set { packed, base } => {
                let base_ty = self.resolve_type(unit, *base);
                let (low, high) = match self.types.ordinal_bounds(base_ty) {
                    Some((lo, hi)) if hi >= lo && hi.abs_diff(lo) < 65_536 => (lo, hi),
                    Some((lo, hi)) => {
                        self.error(
                            ErrorKind::Semantic,
                            ty.span,
                            format!("set base range {lo}..{hi} exceeds 65536-element limit"),
                        );
                        (0, 63)
                    }
                    None => {
                        self.error(
                            ErrorKind::Type,
                            ty.span,
                            "set base type must be an ordinal type",
                        );
                        (0, 63)
                    }
                };
                let count = (high.abs_diff(low) + 1) as u64;
                let (width, words, size, align) = if count <= 64 {
                    let w = if *packed {
                        if count <= 8 {
                            IntWidth::I8
                        } else if count <= 16 {
                            IntWidth::I16
                        } else if count <= 32 {
                            IntWidth::I32
                        } else {
                            IntWidth::I64
                        }
                    } else {
                        IntWidth::I64
                    };
                    (w, 1u32, w.bytes(), w.bytes())
                } else {
                    let words = count.div_ceil(64) as u32;
                    (IntWidth::I64, words, words as u64 * 8, 8)
                };
                self.types.add(
                    M2TypeKind::Set {
                        base: base_ty,
                        low,
                        high,
                        packed: *packed,
                        width,
                        words,
                    },
                    size,
                    align,
                )
            }
            TypeKind::Pointer { target } => {
                let pw = self.types.ptr_width;
                if self.defer_inline_pointers
                    && !matches!(unit.ty(*target).kind, TypeKind::Named(_))
                {
                    let placeholder = self.types.add(M2TypeKind::ForwardPlaceholder, 0, 1);
                    self.deferred_ptr_targets
                        .push((placeholder, *target, unit.ty(*target).span));
                    return self.types.add(
                        M2TypeKind::Pointer {
                            target: placeholder,
                        },
                        pw,
                        pw,
                    );
                }
                let target_ty = self.resolve_type(unit, *target);
                self.types
                    .add(M2TypeKind::Pointer { target: target_ty }, pw, pw)
            }
            TypeKind::Procedure {
                params,
                return_type,
                optional_return,
            } => {
                let mut sig_params = Vec::new();
                for p in params {
                    let fty = self.resolve_formal_type(unit, &p.ty);
                    sig_params.push(ParamSig {
                        is_var: p.is_var,
                        allow_nil: p.allow_nil,
                        ty: fty,
                    });
                }
                let ret = return_type.as_ref().map(|q| self.resolve_named_type(q));
                let pw = self.types.ptr_width;
                self.types.add(
                    M2TypeKind::Procedure(ProcSig {
                        params: sig_params,
                        return_type: ret,
                        optional_result: *optional_return,
                    }),
                    pw,
                    pw,
                )
            }
        }
    }

    fn layout_field_lists(
        &mut self,
        unit: &CompilationUnit,
        fields: &[FieldList],
        start_offset: u64,
        seen: &mut BTreeSet<String>,
    ) -> (Vec<RecordField>, u64, u64) {
        let mut out = Vec::new();
        let mut cur = start_offset;
        let mut max_align = 1u64;
        for fl in fields {
            match fl {
                FieldList::Fixed { names, ty, .. } => {
                    let fty = self.resolve_type(unit, *ty);
                    let mut visiting = BTreeSet::new();
                    self.compute_layout(fty, &mut visiting, unit.ty(*ty).span);
                    let fsz = self.types.get(fty).size;
                    let fal = self.types.get(fty).align.max(1);
                    max_align = max_align.max(fal);
                    for n in names {
                        if !seen.insert(n.name.clone()) {
                            self.error(
                                ErrorKind::Semantic,
                                n.span,
                                format!("duplicate record field '{}'", n.name),
                            );
                        }
                        cur = cur.checked_next_multiple_of(fal).unwrap_or(u64::MAX / 2);
                        out.push(RecordField {
                            name: n.name.clone(),
                            ty: fty,
                            offset: cur,
                            span: n.span,
                        });
                        cur = cur.saturating_add(fsz);
                    }
                }
                FieldList::Variant {
                    tag,
                    tag_type,
                    variants,
                    else_fields,
                    ..
                } => {
                    let tag_ty = self.resolve_named_type(tag_type);
                    if let Some(tag_id) = tag {
                        let tsz = self.types.get(tag_ty).size;
                        let tal = self.types.get(tag_ty).align.max(1);
                        max_align = max_align.max(tal);
                        if !seen.insert(tag_id.name.clone()) {
                            self.error(
                                ErrorKind::Semantic,
                                tag_id.span,
                                format!("duplicate record field '{}'", tag_id.name),
                            );
                        }
                        cur = cur.next_multiple_of(tal);
                        out.push(RecordField {
                            name: tag_id.name.clone(),
                            ty: tag_ty,
                            offset: cur,
                            span: tag_id.span,
                        });
                        cur += tsz;
                    }

                    let mut arm_layouts: Vec<(Vec<RecordField>, u64, u64)> = Vec::new();
                    let mut union_align = 1u64;
                    let mut union_size = 0u64;
                    for v in variants {
                        let (af, asz, aal) = self.layout_field_lists(unit, &v.fields, 0, seen);
                        union_align = union_align.max(aal);
                        union_size = union_size.max(asz);
                        arm_layouts.push((af, asz, aal));
                    }
                    if let Some(ef) = else_fields {
                        let (af, asz, aal) = self.layout_field_lists(unit, ef, 0, seen);
                        union_align = union_align.max(aal);
                        union_size = union_size.max(asz);
                        arm_layouts.push((af, asz, aal));
                    }
                    max_align = max_align.max(union_align);
                    let union_start = cur
                        .checked_next_multiple_of(union_align)
                        .unwrap_or(u64::MAX / 2);
                    for (af, _, _) in arm_layouts {
                        for mut f in af {
                            f.offset = f.offset.saturating_add(union_start);
                            out.push(f);
                        }
                    }
                    cur = union_start.saturating_add(union_size);
                }
            }
        }
        (out, cur, max_align)
    }

    fn compute_layout(
        &mut self,
        tid: M2TypeId,
        visiting: &mut BTreeSet<M2TypeId>,
        span: Span,
    ) -> (u64, u64) {
        let resolved = self.types.resolve_opaque(tid);
        if self.layout_done.contains(&resolved) {
            let t = self.types.get(resolved);
            let res = (t.size, t.align.max(1));
            if tid != resolved {
                self.types.get_mut(tid).size = res.0;
                self.types.get_mut(tid).align = res.1;
            }
            return res;
        }
        if !visiting.insert(resolved) {
            self.error(ErrorKind::Semantic, span, "cyclic type definition");
            return (0, 1);
        }
        let kind = self.types.get(resolved).kind.clone();
        let is_placeholder = matches!(kind, M2TypeKind::ForwardPlaceholder);
        let (size, align) = match kind {
            M2TypeKind::Pointer { .. } | M2TypeKind::Procedure(_) | M2TypeKind::Address => {
                (self.types.ptr_width, self.types.ptr_width)
            }
            M2TypeKind::Subrange { base, .. } => self.compute_layout(base, visiting, span),
            M2TypeKind::Array {
                index,
                low,
                len,
                elem,
                ..
            } => {
                let (es, ea) = self.compute_layout(elem, visiting, span);
                let ea = ea.max(1);
                let stride = es.checked_next_multiple_of(ea).unwrap_or(u64::MAX / 2);
                let total = stride.saturating_mul(len).min(u64::MAX / 2);
                self.types.get_mut(resolved).kind = M2TypeKind::Array {
                    index,
                    low,
                    len,
                    elem,
                    elem_stride: stride,
                };
                (total, ea)
            }
            M2TypeKind::Record { fields } => {
                let mut cur = 0u64;
                let mut max_al = 1u64;
                for f in &fields {
                    let (fs, fa) = self.compute_layout(f.ty, visiting, f.span);
                    max_al = max_al.max(fa.max(1));
                    cur = cur.max(f.offset.saturating_add(fs));
                }
                let s = self.types.get(resolved).size;
                let a = self.types.get(resolved).align.max(max_al);
                let total = s
                    .max(cur)
                    .checked_next_multiple_of(a)
                    .unwrap_or(u64::MAX / 2);
                (total, a)
            }
            M2TypeKind::ForwardPlaceholder => {
                self.error(ErrorKind::Semantic, span, "incomplete type definition");
                (0, 1)
            }
            _ => {
                let t = self.types.get(resolved);
                (t.size, t.align.max(1))
            }
        };
        visiting.remove(&resolved);
        self.types.get_mut(resolved).size = size;
        self.types.get_mut(resolved).align = align;
        if tid != resolved {
            self.types.get_mut(tid).size = size;
            self.types.get_mut(tid).align = align;
        }
        if !is_placeholder {
            self.layout_done.insert(resolved);
        }
        (size, align)
    }

    fn const_to_ord(&mut self, val: &ConstVal, span: Span) -> i128 {
        match *val {
            ConstVal::Int(n) => n,
            ConstVal::Char(c) => c as i128,
            ConstVal::Bool(b) => i128::from(b),
            ConstVal::String(ref s) if s.len() <= 1 => {
                s.as_bytes().first().copied().unwrap_or(0) as i128
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "expected ordinal constant expression",
                );
                0
            }
        }
    }

    fn eval_const_expr(&mut self, unit: &CompilationUnit, id: ExprId) -> (ConstVal, M2TypeId) {
        let expr = unit.expr(id);
        match &expr.kind {
            ExprKind::Int { value, .. } => match i128::try_from(*value) {
                Ok(v) => (ConstVal::Int(v), self.types.ty_int_lit),
                Err(_) => {
                    self.error(
                        ErrorKind::Semantic,
                        expr.span,
                        "integer literal out of range",
                    );
                    (ConstVal::Int(0), self.types.ty_error)
                }
            },
            ExprKind::Real(v) => (ConstVal::Real(*v), self.types.ty_real_lit),
            ExprKind::Char(c) => (ConstVal::Char(*c), self.types.ty_char),
            ExprKind::String { value, .. } => {
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: value.len() as u64,
                    },
                    value.len() as u64 + 1,
                    1,
                );
                (ConstVal::String(value.clone()), ty)
            }
            ExprKind::Paren(inner) => self.eval_const_expr(unit, *inner),
            ExprKind::Designator(d) => {
                if let Ok(q) = d.clone().into_qual_ident() {
                    if let Some(sym) = self.lookup_qual_silent(&q) {
                        if let Sym::Const { val, ty } = sym {
                            return (val, ty);
                        }
                    } else if let Some(pair) = self.lookup_magic_const(unit, &q, expr.span) {
                        return pair;
                    } else {
                        let _ = self.lookup_qual(&q);
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                }
                self.error(
                    ErrorKind::Semantic,
                    expr.span,
                    "expression is not a compile-time constant",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
            ExprKind::Unary { op, operand } => {
                let (v, ty) = self.eval_const_expr(unit, *operand);
                match (op, v) {
                    (UnaryOp::Plus, ConstVal::Int(n)) => (ConstVal::Int(n), ty),
                    (UnaryOp::Plus, ConstVal::Real(r)) => (ConstVal::Real(r), ty),
                    (UnaryOp::Plus, ConstVal::Complex(re, im)) => (ConstVal::Complex(re, im), ty),
                    (UnaryOp::Minus, ConstVal::Int(n)) => match n.checked_neg() {
                        Some(neg) => (ConstVal::Int(neg), ty),
                        None => {
                            self.error(
                                ErrorKind::Semantic,
                                expr.span,
                                "integer overflow in constant negation",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    (UnaryOp::Minus, ConstVal::Real(r)) => (ConstVal::Real(-r), ty),
                    (UnaryOp::Minus, ConstVal::Complex(re, im)) => {
                        (ConstVal::Complex(-re, -im), ty)
                    }
                    (UnaryOp::Minus, ConstVal::Set(bits)) => {
                        let mask = match self.types.set_info(ty) {
                            Some((lo, hi, 1)) if (hi - lo + 1) < 64 => {
                                (1u64 << ((hi - lo + 1) as u32)) - 1
                            }
                            _ => u64::MAX,
                        };
                        (ConstVal::Set((!bits) & mask), ty)
                    }
                    (UnaryOp::Minus, ConstVal::WideSet(words)) => {
                        let (lo, hi, wcount) = self.types.set_info(ty).unwrap_or((
                            0,
                            (words.len() as i128) * 64 - 1,
                            words.len() as u32,
                        ));
                        let nbits = (hi - lo + 1) as u64;
                        let mut out: Vec<u64> = (0..wcount as usize)
                            .map(|i| !words.get(i).copied().unwrap_or(0))
                            .collect();
                        let rem = (nbits % 64) as u32;
                        if rem != 0
                            && let Some(last) = out.last_mut()
                        {
                            *last &= (1u64 << rem) - 1;
                        }
                        (ConstVal::WideSet(out), ty)
                    }
                    (UnaryOp::Not, ConstVal::Bool(b)) => {
                        (ConstVal::Bool(!b), self.types.ty_boolean)
                    }
                    (UnaryOp::BitNot, ConstVal::Int(n)) => {
                        let res = match self.types.get(self.types.base_type(ty)).kind {
                            M2TypeKind::Int {
                                width,
                                signed: false,
                            } => {
                                let bits = width.bytes() * 8;
                                if bits >= 64 {
                                    (!(n as u64)) as i128
                                } else {
                                    let mask = (1u64 << bits) - 1;
                                    ((!(n as u64)) & mask) as i128
                                }
                            }
                            // An untyped whole number is complemented in the
                            // narrowest unsigned word that holds it.
                            _ if n >= 0 && n <= u64::MAX as i128 => {
                                let bits = if n <= u32::MAX as i128 { 32 } else { 64 };
                                !n & ((1i128 << bits) - 1)
                            }
                            _ => !n,
                        };
                        (ConstVal::Int(res), ty)
                    }
                    (UnaryOp::BitNot, ConstVal::Set(bits)) => {
                        let mask = match self.types.set_info(ty) {
                            Some((lo, hi, 1)) if (hi - lo + 1) < 64 => {
                                (1u64 << ((hi - lo + 1) as u32)) - 1
                            }
                            _ => u64::MAX,
                        };
                        (ConstVal::Set((!bits) & mask), ty)
                    }
                    _ => {
                        self.error(ErrorKind::Type, expr.span, "invalid constant unary operand");
                        (ConstVal::Int(0), self.types.ty_error)
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let (lv, lt) = self.eval_const_expr(unit, *lhs);
                let (rv, rt) = self.eval_const_expr(unit, *rhs);
                self.eval_const_binop(*op, lv, lt, rv, rt, expr.span)
            }
            ExprKind::Constructor { ty, elements } => {
                self.eval_const_ctor(unit, ty.as_ref(), elements, None, expr.span)
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                let arr_ty =
                    self.synthesize_open_array_ctor_type(unit, elem_ty, elements, expr.span);
                self.eval_const_ctor(unit, None, elements, Some(arr_ty), expr.span)
            }
            ExprKind::Call { callee, args } => self.eval_const_call(unit, callee, args, expr.span),
        }
    }

    /// `v`, of type `ty`, when it lies in the type's range; a whole number
    /// outside it is diagnosed rather than wrapped.
    fn in_range(&mut self, v: i128, ty: M2TypeId, span: Span) -> bool {
        let Some((lo, hi)) = self.types.ordinal_bounds(self.types.resolve_opaque(ty)) else {
            return true;
        };
        if !self.types.is_integer(ty) || (lo..=hi).contains(&v) {
            return true;
        }
        self.error(
            ErrorKind::Semantic,
            span,
            format!("the constant {v} is outside the type's range {lo}..{hi}"),
        );
        false
    }

    fn eval_const_binop(
        &mut self,
        op: BinaryOp,
        lv: ConstVal,
        lt: M2TypeId,
        rv: ConstVal,
        rt: M2TypeId,
        span: Span,
    ) -> (ConstVal, M2TypeId) {
        match self.eval_const_binop_unranged(op, lv, lt, rv, rt, span) {
            (ConstVal::Int(v), ty) if !self.in_range(v, ty, span) => {
                (ConstVal::Int(0), self.types.ty_error)
            }
            r => r,
        }
    }

    /// The type of a constant operation on `lt` and `rt`: their common type
    /// when they are expression compatible (ISO/IEC 10514-1 6.4.1), an error
    /// for two number types that are not, and `lit` for other operands.
    fn const_operand_type(
        &mut self,
        lt: M2TypeId,
        rt: M2TypeId,
        lit: M2TypeId,
        span: Span,
    ) -> M2TypeId {
        if let Some(t) = self.types.common_numeric(lt, rt) {
            return t;
        }
        let number = |t| self.types.is_integer(t) || self.types.is_real(t);
        if number(lt) && number(rt) {
            self.error(ErrorKind::Type, span, "incompatible constant operand types");
            return self.types.ty_error;
        }
        lit
    }

    fn eval_const_binop_unranged(
        &mut self,
        op: BinaryOp,
        lv: ConstVal,
        lt: M2TypeId,
        rv: ConstVal,
        rt: M2TypeId,
        span: Span,
    ) -> (ConstVal, M2TypeId) {
        if lt == self.types.ty_error || rt == self.types.ty_error {
            return (ConstVal::Int(0), self.types.ty_error);
        }
        match (lv, rv) {
            (ConstVal::Int(a), ConstVal::Int(b)) => {
                let res_ty = self.const_operand_type(lt, rt, self.types.ty_int_lit, span);
                match op {
                    BinaryOp::Add => match a.checked_add(b) {
                        Some(v) => (ConstVal::Int(v), res_ty),
                        None => {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant addition",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    BinaryOp::Sub => match a.checked_sub(b) {
                        Some(v) => (ConstVal::Int(v), res_ty),
                        None => {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant subtraction",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    BinaryOp::Mul => match a.checked_mul(b) {
                        Some(v) => (ConstVal::Int(v), res_ty),
                        None => {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant multiplication",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    BinaryOp::IntDiv => match floor_div_mod(a, b) {
                        Some((q, _)) => (ConstVal::Int(q), res_ty),
                        None => {
                            self.error(ErrorKind::Semantic, span, "division by zero in constant");
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    BinaryOp::Mod => match floor_div_mod(a, b) {
                        Some((_, r)) => (ConstVal::Int(r), res_ty),
                        None => {
                            self.error(ErrorKind::Semantic, span, "modulo by zero in constant");
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    BinaryOp::RealDiv => {
                        if b == 0 {
                            self.error(ErrorKind::Semantic, span, "division by zero in constant");
                            (ConstVal::Int(0), self.types.ty_error)
                        } else if let Some(q) = a.checked_div(b) {
                            (ConstVal::Int(q), res_ty)
                        } else {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant division",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    }
                    BinaryOp::Rem => {
                        if b == 0 {
                            self.error(ErrorKind::Semantic, span, "remainder by zero in constant");
                            (ConstVal::Int(0), self.types.ty_error)
                        } else if let Some(r) = a.checked_rem(b) {
                            (ConstVal::Int(r), res_ty)
                        } else {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant remainder",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    }
                    BinaryOp::BitAnd => (ConstVal::Int(a & b), res_ty),
                    BinaryOp::BitOr => (ConstVal::Int(a | b), res_ty),
                    BinaryOp::BitXor => (ConstVal::Int(a ^ b), res_ty),
                    BinaryOp::Eq => (ConstVal::Bool(a == b), self.types.ty_boolean),
                    BinaryOp::Ne => (ConstVal::Bool(a != b), self.types.ty_boolean),
                    BinaryOp::Lt => (ConstVal::Bool(a < b), self.types.ty_boolean),
                    BinaryOp::Le => (ConstVal::Bool(a <= b), self.types.ty_boolean),
                    BinaryOp::Gt => (ConstVal::Bool(a > b), self.types.ty_boolean),
                    BinaryOp::Ge => (ConstVal::Bool(a >= b), self.types.ty_boolean),
                    _ => {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "invalid operator on integer constants",
                        );
                        (ConstVal::Int(0), self.types.ty_error)
                    }
                }
            }
            (ConstVal::Real(a), ConstVal::Real(b)) => {
                let res_ty = self.const_operand_type(lt, rt, self.types.ty_real_lit, span);
                match op {
                    BinaryOp::Add => (ConstVal::Real(a + b), res_ty),
                    BinaryOp::Sub => (ConstVal::Real(a - b), res_ty),
                    BinaryOp::Mul => (ConstVal::Real(a * b), res_ty),
                    BinaryOp::RealDiv => (ConstVal::Real(a / b), res_ty),
                    BinaryOp::Eq => (ConstVal::Bool(a == b), self.types.ty_boolean),
                    BinaryOp::Ne => (ConstVal::Bool(a != b), self.types.ty_boolean),
                    BinaryOp::Lt => (ConstVal::Bool(a < b), self.types.ty_boolean),
                    BinaryOp::Le => (ConstVal::Bool(a <= b), self.types.ty_boolean),
                    BinaryOp::Gt => (ConstVal::Bool(a > b), self.types.ty_boolean),
                    BinaryOp::Ge => (ConstVal::Bool(a >= b), self.types.ty_boolean),
                    _ => {
                        self.error(ErrorKind::Type, span, "invalid operator on real constants");
                        (ConstVal::Int(0), self.types.ty_error)
                    }
                }
            }
            (ConstVal::Bool(a), ConstVal::Bool(b)) => match op {
                BinaryOp::And => (ConstVal::Bool(a && b), self.types.ty_boolean),
                BinaryOp::Or => (ConstVal::Bool(a || b), self.types.ty_boolean),
                BinaryOp::Eq => (ConstVal::Bool(a == b), self.types.ty_boolean),
                BinaryOp::Ne => (ConstVal::Bool(a != b), self.types.ty_boolean),
                BinaryOp::Lt => (ConstVal::Bool(!a && b), self.types.ty_boolean),
                BinaryOp::Le => (ConstVal::Bool(!a || b), self.types.ty_boolean),
                BinaryOp::Gt => (ConstVal::Bool(a && !b), self.types.ty_boolean),
                BinaryOp::Ge => (ConstVal::Bool(a || !b), self.types.ty_boolean),
                _ => {
                    self.error(
                        ErrorKind::Type,
                        span,
                        "invalid operator on boolean constants",
                    );
                    (ConstVal::Int(0), self.types.ty_error)
                }
            },
            (ConstVal::Complex(ar, ai), ConstVal::Complex(br, bi)) => match op {
                BinaryOp::Add => (ConstVal::Complex(ar + br, ai + bi), lt),
                BinaryOp::Sub => (ConstVal::Complex(ar - br, ai - bi), lt),
                BinaryOp::Mul => (ConstVal::Complex(ar * br - ai * bi, ar * bi + ai * br), lt),
                BinaryOp::RealDiv => {
                    let denom = br * br + bi * bi;
                    (
                        ConstVal::Complex((ar * br + ai * bi) / denom, (ai * br - ar * bi) / denom),
                        lt,
                    )
                }
                BinaryOp::Eq => (ConstVal::Bool(ar == br && ai == bi), self.types.ty_boolean),
                BinaryOp::Ne => (ConstVal::Bool(ar != br || ai != bi), self.types.ty_boolean),
                _ => {
                    self.error(
                        ErrorKind::Type,
                        span,
                        "invalid operator on complex constants",
                    );
                    (ConstVal::Int(0), self.types.ty_error)
                }
            },
            (ConstVal::Set(a), ConstVal::Set(b)) => match op {
                BinaryOp::Add | BinaryOp::BitOr => (ConstVal::Set(a | b), lt),
                BinaryOp::Sub => (ConstVal::Set(a & !b), lt),
                BinaryOp::Mul | BinaryOp::BitAnd => (ConstVal::Set(a & b), lt),
                BinaryOp::RealDiv | BinaryOp::BitXor => (ConstVal::Set(a ^ b), lt),
                BinaryOp::Eq => (ConstVal::Bool(a == b), self.types.ty_boolean),
                BinaryOp::Ne => (ConstVal::Bool(a != b), self.types.ty_boolean),
                BinaryOp::Le => (ConstVal::Bool((a & !b) == 0), self.types.ty_boolean),
                BinaryOp::Ge => (ConstVal::Bool((b & !a) == 0), self.types.ty_boolean),
                BinaryOp::Lt => (
                    ConstVal::Bool((a & !b) == 0 && a != b),
                    self.types.ty_boolean,
                ),
                BinaryOp::Gt => (
                    ConstVal::Bool((b & !a) == 0 && a != b),
                    self.types.ty_boolean,
                ),
                _ => {
                    self.error(ErrorKind::Type, span, "invalid operator on set constants");
                    (ConstVal::Int(0), self.types.ty_error)
                }
            },
            (ConstVal::WideSet(a), ConstVal::WideSet(b)) => {
                let len = a.len().max(b.len());
                let get = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
                match op {
                    BinaryOp::Add | BinaryOp::BitOr => (
                        ConstVal::WideSet((0..len).map(|i| get(&a, i) | get(&b, i)).collect()),
                        lt,
                    ),
                    BinaryOp::Sub => (
                        ConstVal::WideSet((0..len).map(|i| get(&a, i) & !get(&b, i)).collect()),
                        lt,
                    ),
                    BinaryOp::Mul | BinaryOp::BitAnd => (
                        ConstVal::WideSet((0..len).map(|i| get(&a, i) & get(&b, i)).collect()),
                        lt,
                    ),
                    BinaryOp::RealDiv | BinaryOp::BitXor => (
                        ConstVal::WideSet((0..len).map(|i| get(&a, i) ^ get(&b, i)).collect()),
                        lt,
                    ),
                    BinaryOp::Eq => (
                        ConstVal::Bool((0..len).all(|i| get(&a, i) == get(&b, i))),
                        self.types.ty_boolean,
                    ),
                    BinaryOp::Ne => (
                        ConstVal::Bool((0..len).any(|i| get(&a, i) != get(&b, i))),
                        self.types.ty_boolean,
                    ),
                    BinaryOp::Le => (
                        ConstVal::Bool((0..len).all(|i| (get(&a, i) & !get(&b, i)) == 0)),
                        self.types.ty_boolean,
                    ),
                    BinaryOp::Ge => (
                        ConstVal::Bool((0..len).all(|i| (get(&b, i) & !get(&a, i)) == 0)),
                        self.types.ty_boolean,
                    ),
                    BinaryOp::Lt => (
                        ConstVal::Bool(
                            (0..len).all(|i| (get(&a, i) & !get(&b, i)) == 0)
                                && (0..len).any(|i| get(&a, i) != get(&b, i)),
                        ),
                        self.types.ty_boolean,
                    ),
                    BinaryOp::Gt => (
                        ConstVal::Bool(
                            (0..len).all(|i| (get(&b, i) & !get(&a, i)) == 0)
                                && (0..len).any(|i| get(&a, i) != get(&b, i)),
                        ),
                        self.types.ty_boolean,
                    ),
                    _ => {
                        self.error(ErrorKind::Type, span, "invalid operator on set constants");
                        (ConstVal::Int(0), self.types.ty_error)
                    }
                }
            }
            (lv, ConstVal::Set(bits)) if op == BinaryOp::In => {
                let ord = self.const_to_ord(&lv, span);
                let (low, high) = match self.types.get(self.types.resolve_opaque(rt)).kind {
                    M2TypeKind::Set { low, high, .. } => (low, high),
                    _ => (0, 63),
                };
                let member = ord >= low && ord <= high && ((bits >> (ord - low) as u32) & 1) != 0;
                (ConstVal::Bool(member), self.types.ty_boolean)
            }
            (lv, ConstVal::WideSet(words)) if op == BinaryOp::In => {
                let ord = self.const_to_ord(&lv, span);
                let (low, high) = match self.types.get(self.types.resolve_opaque(rt)).kind {
                    M2TypeKind::Set { low, high, .. } => (low, high),
                    _ => (0, 63),
                };
                let member = if ord >= low && ord <= high {
                    let idx = (ord - low) as usize;
                    let w = words.get(idx / 64).copied().unwrap_or(0);
                    ((w >> (idx % 64)) & 1) != 0
                } else {
                    false
                };
                (ConstVal::Bool(member), self.types.ty_boolean)
            }
            (ConstVal::Char(a), ConstVal::Char(b)) => {
                if op == BinaryOp::Add {
                    let mut s = String::new();
                    s.push(char::from_u32(a).unwrap_or('\0'));
                    s.push(char::from_u32(b).unwrap_or('\0'));
                    let ty = self.types.add(
                        M2TypeKind::StringLit {
                            len: s.len() as u64,
                        },
                        s.len() as u64 + 1,
                        1,
                    );
                    return (ConstVal::String(s), ty);
                }
                let res = match op {
                    BinaryOp::Eq => a == b,
                    BinaryOp::Ne => a != b,
                    BinaryOp::Lt => a < b,
                    BinaryOp::Le => a <= b,
                    BinaryOp::Gt => a > b,
                    BinaryOp::Ge => a >= b,
                    _ => {
                        self.error(ErrorKind::Type, span, "invalid operator on CHAR constants");
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                };
                (ConstVal::Bool(res), self.types.ty_boolean)
            }
            (ConstVal::String(a), ConstVal::String(b)) => {
                if op == BinaryOp::Add {
                    let mut s = a;
                    s.push_str(&b);
                    let ty = self.types.add(
                        M2TypeKind::StringLit {
                            len: s.len() as u64,
                        },
                        s.len() as u64 + 1,
                        1,
                    );
                    return (ConstVal::String(s), ty);
                }
                let res = match op {
                    BinaryOp::Eq => a == b,
                    BinaryOp::Ne => a != b,
                    BinaryOp::Lt => a < b,
                    BinaryOp::Le => a <= b,
                    BinaryOp::Gt => a > b,
                    BinaryOp::Ge => a >= b,
                    _ => {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "invalid operator on string constants",
                        );
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                };
                (ConstVal::Bool(res), self.types.ty_boolean)
            }
            (ConstVal::Char(a), ConstVal::String(b)) | (ConstVal::String(b), ConstVal::Char(a))
                if op == BinaryOp::Add =>
            {
                let mut s = String::with_capacity(b.len() + 1);
                let is_char_first = matches!(self.types.get(lt).kind, M2TypeKind::Char);
                let ch = char::from_u32(a).unwrap_or('\0');
                if is_char_first {
                    s.push(ch);
                    s.push_str(&b);
                } else {
                    s.push_str(&b);
                    s.push(ch);
                }
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: s.len() as u64,
                    },
                    s.len() as u64 + 1,
                    1,
                );
                (ConstVal::String(s), ty)
            }
            (ConstVal::Char(a), ConstVal::String(b)) if b.len() <= 1 => {
                let bc = b.as_bytes().first().copied().unwrap_or(0) as u32;
                let res = match op {
                    BinaryOp::Eq => a == bc,
                    BinaryOp::Ne => a != bc,
                    BinaryOp::Lt => a < bc,
                    BinaryOp::Le => a <= bc,
                    BinaryOp::Gt => a > bc,
                    BinaryOp::Ge => a >= bc,
                    _ => {
                        self.error(ErrorKind::Type, span, "invalid operator on CHAR constants");
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                };
                (ConstVal::Bool(res), self.types.ty_boolean)
            }
            (ConstVal::String(a), ConstVal::Char(b)) if a.len() <= 1 => {
                let ac = a.as_bytes().first().copied().unwrap_or(0) as u32;
                let res = match op {
                    BinaryOp::Eq => ac == b,
                    BinaryOp::Ne => ac != b,
                    BinaryOp::Lt => ac < b,
                    BinaryOp::Le => ac <= b,
                    BinaryOp::Gt => ac > b,
                    BinaryOp::Ge => ac >= b,
                    _ => {
                        self.error(ErrorKind::Type, span, "invalid operator on CHAR constants");
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                };
                (ConstVal::Bool(res), self.types.ty_boolean)
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "incompatible operand types in constant expression",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    fn synthesize_open_array_ctor_type(
        &mut self,
        unit: &CompilationUnit,
        elem_ty_ident: &QualIdent,
        elements: &[ConstructorElement],
        span: Span,
    ) -> M2TypeId {
        let elem = self.resolve_named_type(elem_ty_ident);
        if elem == self.types.ty_error {
            return self.types.ty_error;
        }
        let mut total: u64 = 0;
        for el in elements {
            match el {
                ConstructorElement::Single(_) => {
                    total = total.saturating_add(1);
                }
                ConstructorElement::Repeated { count, .. } => {
                    let (cv, _) = self.eval_const_expr(unit, *count);
                    let n = self.const_to_ord(&cv, unit.expr(*count).span);
                    if n > 0 {
                        total = total.saturating_add(n as u64);
                    }
                }
                ConstructorElement::Range { span: rspan, .. } => {
                    self.error(
                        ErrorKind::Type,
                        *rspan,
                        "range element is not allowed in array constructors",
                    );
                }
            }
        }
        let len = total.max(1);
        let idx_ty = self.types.add(
            M2TypeKind::Subrange {
                base: self.types.ty_cardinal,
                low: 0,
                high: (len - 1) as i128,
            },
            4,
            4,
        );
        let esz = self.types.get(elem).size;
        let eal = self.types.get(elem).align.max(1);
        let stride = esz.checked_next_multiple_of(eal).unwrap_or(u64::MAX / 2);
        let size = match stride.checked_mul(total) {
            Some(t) if t <= (u64::MAX / 2) => t,
            _ => {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "array constructor byte size exceeds supported maximum",
                );
                0
            }
        };
        self.types.add(
            M2TypeKind::Array {
                index: idx_ty,
                low: 0,
                len: total,
                elem,
                elem_stride: stride,
            },
            size,
            eal,
        )
    }

    fn eval_const_ctor(
        &mut self,
        unit: &CompilationUnit,
        ty: Option<&QualIdent>,
        elements: &[ConstructorElement],
        expected: Option<M2TypeId>,
        span: Span,
    ) -> (ConstVal, M2TypeId) {
        let target_ty = match ty {
            Some(q) => self.resolve_named_type(q),
            None => expected.unwrap_or(self.types.ty_bitset),
        };
        let resolved = self.types.resolve_opaque(target_ty);
        match self.types.get(resolved).kind.clone() {
            M2TypeKind::Set {
                low, high, words, ..
            } => {
                let mut wbuf = alloc::vec![0u64; words as usize];
                for el in elements {
                    match el {
                        ConstructorElement::Single(e) => {
                            let (v, _) = self.eval_const_expr(unit, *e);
                            let ord = self.const_to_ord(&v, unit.expr(*e).span);
                            if ord < low || ord > high {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*e).span,
                                    format!("set element {ord} outside range {low}..{high}"),
                                );
                            } else {
                                let idx = (ord - low) as usize;
                                wbuf[idx / 64] |= 1u64 << (idx % 64);
                            }
                        }
                        ConstructorElement::Range {
                            low: lo_e,
                            high: hi_e,
                            span: rspan,
                        } => {
                            let (lv, _) = self.eval_const_expr(unit, *lo_e);
                            let (hv, _) = self.eval_const_expr(unit, *hi_e);
                            let lo = self.const_to_ord(&lv, *rspan);
                            let hi = self.const_to_ord(&hv, *rspan);
                            if lo <= hi {
                                if lo < low || hi > high {
                                    self.error(
                                        ErrorKind::Semantic,
                                        *rspan,
                                        format!("set range {lo}..{hi} outside {low}..{high}"),
                                    );
                                } else {
                                    for x in lo..=hi {
                                        let idx = (x - low) as usize;
                                        wbuf[idx / 64] |= 1u64 << (idx % 64);
                                    }
                                }
                            }
                        }
                        ConstructorElement::Repeated { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "'BY' repetition is not allowed in set constructors",
                            );
                        }
                    }
                }
                if words == 1 {
                    (ConstVal::Set(wbuf[0]), target_ty)
                } else {
                    (ConstVal::WideSet(wbuf), target_ty)
                }
            }
            M2TypeKind::Record { fields } => {
                const MAX_CONST_AGG_BYTES: u64 = 16 * 1024 * 1024;
                let sz_u64 = self.types.get(resolved).size;
                if sz_u64 > MAX_CONST_AGG_BYTES {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        "constant record constructor exceeds maximum size",
                    );
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let sz = sz_u64 as usize;
                let mut bytes = alloc::vec![0u8; sz];
                if elements.len() != fields.len() {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!(
                            "record constructor expects {} field(s), got {}",
                            fields.len(),
                            elements.len()
                        ),
                    );
                }
                for (el, f) in elements.iter().zip(&fields) {
                    let ConstructorElement::Single(e) = el else {
                        self.error(ErrorKind::Type, span, "invalid record constructor element");
                        continue;
                    };
                    let (v, _) = match &unit.expr(*e).kind {
                        ExprKind::Constructor {
                            ty: None,
                            elements: inner,
                        } => {
                            self.eval_const_ctor(unit, None, inner, Some(f.ty), unit.expr(*e).span)
                        }
                        _ => self.eval_const_expr(unit, *e),
                    };
                    self.write_const_bytes(
                        &mut bytes,
                        f.offset as usize,
                        f.ty,
                        &v,
                        unit.expr(*e).span,
                    );
                }
                (ConstVal::Aggregate(bytes), target_ty)
            }
            M2TypeKind::Array {
                len,
                elem,
                elem_stride,
                ..
            } => {
                const MAX_CONST_AGG_BYTES: u64 = 16 * 1024 * 1024;
                let sz_u64 = self.types.get(resolved).size;
                if sz_u64 > MAX_CONST_AGG_BYTES {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        "constant array constructor exceeds maximum size",
                    );
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let sz = sz_u64 as usize;
                let mut bytes = alloc::vec![0u8; sz];
                let is_char_arr = self.types.base_type(elem) == self.types.ty_char;
                if is_char_arr
                    && elements.len() == 1
                    && let ConstructorElement::Single(e_id) = elements[0]
                {
                    let (v, _) = self.eval_const_expr(unit, e_id);
                    if let ConstVal::String(ref s) = v {
                        if (s.len() as u64) > len {
                            self.error(
                                ErrorKind::Semantic,
                                unit.expr(e_id).span,
                                format!(
                                    "string literal length {} exceeds array length {len}",
                                    s.len()
                                ),
                            );
                        } else {
                            let n = s.len().min(bytes.len());
                            bytes[..n].copy_from_slice(&s.as_bytes()[..n]);
                        }
                        return (ConstVal::Aggregate(bytes), target_ty);
                    }
                    self.write_const_bytes(&mut bytes, 0, elem, &v, unit.expr(e_id).span);
                    return (ConstVal::Aggregate(bytes), target_ty);
                }
                let mut idx = 0u64;
                for el in elements {
                    let (e_id, count) = match el {
                        ConstructorElement::Single(e) => (*e, 1u64),
                        ConstructorElement::Repeated { value, count, .. } => {
                            let (cv, _) = self.eval_const_expr(unit, *count);
                            let c = self.const_to_ord(&cv, unit.expr(*count).span);
                            if c < 0 {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count cannot be negative",
                                );
                                (*value, 0)
                            } else if let Ok(cu) = u64::try_from(c) {
                                (*value, cu)
                            } else {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count exceeds array length",
                                );
                                (*value, 0)
                            }
                        }
                        ConstructorElement::Range { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "range '..' is not allowed in array constructors",
                            );
                            continue;
                        }
                    };
                    let (v, _) = match &unit.expr(e_id).kind {
                        ExprKind::Constructor {
                            ty: None,
                            elements: inner,
                        } => self.eval_const_ctor(
                            unit,
                            None,
                            inner,
                            Some(elem),
                            unit.expr(e_id).span,
                        ),
                        _ => self.eval_const_expr(unit, e_id),
                    };
                    let step = if is_char_arr
                        && let ConstVal::String(ref s) = v
                        && !s.is_empty()
                    {
                        s.len() as u64
                    } else {
                        1
                    };
                    let added = count.checked_mul(step);
                    let remaining = len.saturating_sub(idx);
                    if added.is_none_or(|a| a > remaining) {
                        self.error(
                            ErrorKind::Semantic,
                            span,
                            format!("array constructor exceeds expected length {len}"),
                        );
                        return (ConstVal::Aggregate(bytes), target_ty);
                    }
                    for _ in 0..count {
                        if is_char_arr
                            && let ConstVal::String(ref s) = v
                            && !s.is_empty()
                        {
                            for &b in s.as_bytes() {
                                if idx < len {
                                    let at = (idx * elem_stride) as usize;
                                    if at < bytes.len() {
                                        bytes[at] = b;
                                    }
                                }
                                idx += 1;
                            }
                            continue;
                        }
                        if idx < len {
                            self.write_const_bytes(
                                &mut bytes,
                                (idx * elem_stride) as usize,
                                elem,
                                &v,
                                unit.expr(e_id).span,
                            );
                        }
                        idx += 1;
                    }
                }
                if idx > len || (!is_char_arr && idx != len) {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!("array constructor has {idx} element(s), expected {len}"),
                    );
                }
                (ConstVal::Aggregate(bytes), target_ty)
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "type does not support value constructors",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    fn write_const_bytes(
        &mut self,
        buf: &mut [u8],
        offset: usize,
        ty: M2TypeId,
        val: &ConstVal,
        span: Span,
    ) {
        let base = self.types.base_type(ty);
        match (self.types.get(base).kind.clone(), val) {
            (M2TypeKind::Boolean, ConstVal::Bool(b)) => {
                if offset < buf.len() {
                    buf[offset] = u8::from(*b);
                }
            }
            (M2TypeKind::Char, ConstVal::Char(c)) => {
                if offset < buf.len() {
                    buf[offset] = *c as u8;
                }
            }
            (M2TypeKind::Char, ConstVal::String(s)) if s.len() <= 1 => {
                if offset < buf.len() {
                    buf[offset] = s.as_bytes().first().copied().unwrap_or(0);
                }
            }
            (M2TypeKind::Array { elem, len, .. }, ConstVal::String(s))
                if self.types.base_type(elem) == self.types.ty_char =>
            {
                let copy_len = s
                    .len()
                    .min(len as usize)
                    .min(buf.len().saturating_sub(offset));
                buf[offset..offset + copy_len].copy_from_slice(&s.as_bytes()[..copy_len]);
                let total_len = (len as usize).min(buf.len().saturating_sub(offset));
                if copy_len < total_len {
                    buf[offset + copy_len..offset + total_len].fill(0);
                }
            }
            (M2TypeKind::Int { width, .. } | M2TypeKind::Enum { width, .. }, ConstVal::Int(n)) => {
                let bytes = (*n as i64).to_le_bytes();
                let w = width.bytes() as usize;
                if offset + w <= buf.len() {
                    buf[offset..offset + w].copy_from_slice(&bytes[..w]);
                }
            }
            (
                M2TypeKind::Set {
                    width, words: 1, ..
                },
                ConstVal::Set(bits),
            ) => {
                let bytes = bits.to_le_bytes();
                let w = width.bytes() as usize;
                if offset + w <= buf.len() {
                    buf[offset..offset + w].copy_from_slice(&bytes[..w]);
                }
            }
            (M2TypeKind::Set { words, .. }, ConstVal::WideSet(ws)) => {
                for i in 0..(words as usize) {
                    let bytes = ws.get(i).copied().unwrap_or(0).to_le_bytes();
                    let at = offset + i * 8;
                    if at + 8 <= buf.len() {
                        buf[at..at + 8].copy_from_slice(&bytes);
                    }
                }
            }
            (M2TypeKind::Real(RealWidth::F32), ConstVal::Real(r)) => {
                let bytes = (*r as f32).to_le_bytes();
                if offset + 4 <= buf.len() {
                    buf[offset..offset + 4].copy_from_slice(&bytes);
                }
            }
            (M2TypeKind::Real(RealWidth::F64), ConstVal::Real(r)) => {
                let bytes = r.to_le_bytes();
                if offset + 8 <= buf.len() {
                    buf[offset..offset + 8].copy_from_slice(&bytes);
                }
            }
            (M2TypeKind::Complex(RealWidth::F32), ConstVal::Complex(re, im)) => {
                if offset + 8 <= buf.len() {
                    buf[offset..offset + 4].copy_from_slice(&(*re as f32).to_le_bytes());
                    buf[offset + 4..offset + 8].copy_from_slice(&(*im as f32).to_le_bytes());
                }
            }
            (M2TypeKind::Complex(RealWidth::F64), ConstVal::Complex(re, im)) => {
                if offset + 16 <= buf.len() {
                    buf[offset..offset + 8].copy_from_slice(&re.to_le_bytes());
                    buf[offset + 8..offset + 16].copy_from_slice(&im.to_le_bytes());
                }
            }
            (
                M2TypeKind::Pointer { .. } | M2TypeKind::Address | M2TypeKind::Procedure(_),
                ConstVal::Nil,
            ) => {
                let pw = self.types.ptr_width as usize;
                if offset + pw <= buf.len() {
                    buf[offset..offset + pw].fill(0);
                }
            }
            (_, ConstVal::Aggregate(src)) => {
                let n = src.len().min(buf.len().saturating_sub(offset));
                buf[offset..offset + n].copy_from_slice(&src[..n]);
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "constant value does not match element type",
                );
            }
        }
    }

    fn eval_const_call(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
        args: &[ExprId],
        span: Span,
    ) -> (ConstVal, M2TypeId) {
        let Ok(q) = callee.clone().into_qual_ident() else {
            self.error(
                ErrorKind::Semantic,
                span,
                "call is not a constant expression",
            );
            return (ConstVal::Int(0), self.types.ty_error);
        };
        let Some(sym) = self.lookup_qual(&q) else {
            self.error(
                ErrorKind::Semantic,
                span,
                "call is not a constant expression",
            );
            return (ConstVal::Int(0), self.types.ty_error);
        };
        if let Sym::Type(dst) = sym {
            if args.len() != 1 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "type transfer expects 1 argument",
                );
                return (ConstVal::Int(0), dst);
            }
            let (v, _) = self.eval_const_expr(unit, args[0]);
            return self.eval_const_cast(dst, v, span);
        }
        let Sym::Builtin(b) = sym else {
            self.error(
                ErrorKind::Semantic,
                span,
                "call is not a constant expression",
            );
            return (ConstVal::Int(0), self.types.ty_error);
        };
        match b {
            Builtin::Min | Builtin::Max => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "MIN/MAX expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let tid = self.resolve_type_or_var_type(unit, args[0]);
                self.eval_min_max(tid, b == Builtin::Max, span)
            }
            Builtin::High => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "HIGH expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_cardinal);
                }
                let tid = self.resolve_type_or_var_type(unit, args[0]);
                let resolved = self.types.resolve_opaque(tid);
                match self.types.get(resolved).kind {
                    M2TypeKind::Array { len, .. } => {
                        return (
                            ConstVal::Int(len.saturating_sub(1) as i128),
                            self.types.ty_cardinal,
                        );
                    }
                    // A string constant carries the nul GNU Modula-2 appends.
                    M2TypeKind::StringLit { len } => {
                        return (ConstVal::Int(len as i128), self.types.ty_cardinal);
                    }
                    _ => {}
                }
                self.error(
                    ErrorKind::Type,
                    span,
                    "HIGH in constant expression requires fixed-size array",
                );
                (ConstVal::Int(0), self.types.ty_cardinal)
            }
            Builtin::Size | Builtin::SysTSize | Builtin::SysTBitSize => {
                if args.len() != 1 {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        "SIZE/TSIZE/TBITSIZE expects 1 argument",
                    );
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let tid = self.resolve_type_or_var_type(unit, args[0]);
                let mut sz = self.types.get(tid).size;
                if sz == 0 {
                    let mut visiting = BTreeSet::new();
                    sz = self.compute_layout(tid, &mut visiting, span).0;
                }
                let val = if b == Builtin::SysTBitSize {
                    sz * 8
                } else {
                    sz
                };
                (ConstVal::Int(val as i128), self.types.ty_cardinal)
            }
            Builtin::Ord => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "ORD expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                let n = self.const_to_ord(&v, span);
                (ConstVal::Int(n), self.types.ty_cardinal)
            }
            Builtin::Chr => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "CHR expects 1 argument");
                    return (ConstVal::Char(0), self.types.ty_char);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                let n = self.const_to_ord(&v, span);
                (ConstVal::Char(n as u32), self.types.ty_char)
            }
            Builtin::Cap => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "CAP expects 1 argument");
                    return (ConstVal::Char(0), self.types.ty_char);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                let c = self.const_to_ord(&v, span) as u8;
                let up = if c.is_ascii_lowercase() { c - 32 } else { c };
                (ConstVal::Char(up as u32), self.types.ty_char)
            }
            Builtin::Abs => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "ABS expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let (v, ty) = self.eval_const_operand(unit, b, 0, args[0]);
                match v {
                    ConstVal::Int(n) => match n.checked_abs() {
                        Some(v) => (ConstVal::Int(v), ty),
                        None => {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "integer overflow in constant ABS",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        }
                    },
                    ConstVal::Real(r) => (ConstVal::Real(r.abs()), ty),
                    ConstVal::Complex(re, im) => {
                        let rty = match self.types.complex_width(ty) {
                            Some(RealWidth::F32) => self.types.ty_real,
                            _ => self.types.ty_longreal,
                        };
                        (ConstVal::Real(libm::sqrt(re * re + im * im)), rty)
                    }
                    _ => {
                        self.error(ErrorKind::Type, span, "ABS expects numeric operand");
                        (ConstVal::Int(0), self.types.ty_error)
                    }
                }
            }
            Builtin::Cmplx => {
                let to_f64 = |v: ConstVal| match v {
                    ConstVal::Real(r) => r,
                    ConstVal::Int(n) => n as f64,
                    _ => 0.0,
                };
                if args.len() == 2 {
                    let (rv, rt) = self.eval_const_expr(unit, args[0]);
                    let (iv, it) = self.eval_const_expr(unit, args[1]);
                    let r_lit = matches!(
                        self.types.get(rt).kind,
                        M2TypeKind::IntLit | M2TypeKind::RealLit
                    );
                    let i_lit = matches!(
                        self.types.get(it).kind,
                        M2TypeKind::IntLit | M2TypeKind::RealLit
                    );
                    let cty = if r_lit && i_lit {
                        self.types.ty_complex_lit
                    } else if self.types.real_width(rt) == Some(RealWidth::F32)
                        || self.types.real_width(it) == Some(RealWidth::F32)
                    {
                        self.types.ty_complex
                    } else {
                        self.types.ty_longcomplex
                    };
                    (ConstVal::Complex(to_f64(rv), to_f64(iv)), cty)
                } else if args.len() == 3 {
                    let cty = self.resolve_type_arg(unit, args[0]);
                    if !self.types.is_complex(cty) {
                        self.error(
                            ErrorKind::Type,
                            unit.expr(args[0]).span,
                            "first argument of CMPLX must be COMPLEX or LONGCOMPLEX",
                        );
                        return (ConstVal::Int(0), self.types.ty_error);
                    }
                    let (rv, _) = self.eval_const_expr(unit, args[1]);
                    let (iv, _) = self.eval_const_expr(unit, args[2]);
                    (ConstVal::Complex(to_f64(rv), to_f64(iv)), cty)
                } else {
                    self.error(ErrorKind::Semantic, span, "CMPLX expects 2 or 3 arguments");
                    (ConstVal::Int(0), self.types.ty_error)
                }
            }
            Builtin::Re | Builtin::Im => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "RE/IM expects 1 argument");
                    return (ConstVal::Real(0.0), self.types.ty_error);
                }
                let (v, ty) = self.eval_const_expr(unit, args[0]);
                let rty = match self.types.complex_width(ty) {
                    Some(RealWidth::F32) => self.types.ty_real,
                    _ => self.types.ty_longreal,
                };
                match v {
                    ConstVal::Complex(re, im) => {
                        (ConstVal::Real(if b == Builtin::Re { re } else { im }), rty)
                    }
                    _ => {
                        self.error(ErrorKind::Type, span, "RE/IM expects complex operand");
                        (ConstVal::Real(0.0), self.types.ty_error)
                    }
                }
            }
            Builtin::Odd => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "ODD expects 1 argument");
                    return (ConstVal::Bool(false), self.types.ty_boolean);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                let n = self.const_to_ord(&v, span);
                (ConstVal::Bool((n & 1) != 0), self.types.ty_boolean)
            }
            Builtin::Trunc | Builtin::Int => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "TRUNC/INT expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_integer);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                match v {
                    ConstVal::Real(r) => {
                        if !r.is_finite() || r <= -2147483649.0 || r >= 2147483648.0 {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "real constant out of INTEGER range for TRUNC/INT",
                            );
                            (ConstVal::Int(0), self.types.ty_error)
                        } else {
                            (ConstVal::Int(r as i128), self.types.ty_integer)
                        }
                    }
                    ConstVal::Int(n) => (ConstVal::Int(n), self.types.ty_integer),
                    _ => {
                        self.error(ErrorKind::Type, span, "TRUNC/INT expects real operand");
                        (ConstVal::Int(0), self.types.ty_integer)
                    }
                }
            }
            Builtin::Float | Builtin::LFloat => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "FLOAT/LFLOAT expects 1 argument");
                    return (ConstVal::Real(0.0), self.types.ty_real);
                }
                let (v, _) = self.eval_const_operand(unit, b, 0, args[0]);
                let n = self.const_to_ord(&v, span);
                let ty = if b == Builtin::Float {
                    self.types.ty_real
                } else {
                    self.types.ty_longreal
                };
                (ConstVal::Real(n as f64), ty)
            }
            Builtin::Val | Builtin::SysCast => {
                if args.len() != 2 {
                    self.error(ErrorKind::Semantic, span, "VAL/CAST expects 2 arguments");
                    return (ConstVal::Int(0), self.types.ty_error);
                }
                let dst = self.resolve_type_arg(unit, args[0]);
                let (v, _) = self.eval_const_expr(unit, args[1]);
                self.eval_const_cast(dst, v, span)
            }
            Builtin::Len => {
                if args.is_empty() || args.len() > 2 {
                    self.error(ErrorKind::Semantic, span, "LEN expects 1 or 2 arguments");
                    return (ConstVal::Int(0), self.types.ty_cardinal);
                }
                let dim = if let Some(&d_id) = args.get(1) {
                    let (dv, _) = self.eval_const_expr(unit, d_id);
                    self.const_to_ord(&dv, unit.expr(d_id).span).max(0) as usize
                } else {
                    0
                };
                if let ExprKind::Designator(d) = &unit.expr(args[0]).kind
                    && let Ok(q) = d.clone().into_qual_ident()
                    && let Some(Sym::Type(tid)) = self.lookup_qual_silent(&q)
                {
                    let mut cur = self.types.resolve_opaque(tid);
                    for _ in 0..dim {
                        if let M2TypeKind::Array { elem, .. } = self.types.get(cur).kind {
                            cur = self.types.resolve_opaque(elem);
                        }
                    }
                    if let M2TypeKind::Array { len, .. } = self.types.get(cur).kind {
                        return (ConstVal::Int(len as i128), self.types.ty_cardinal);
                    }
                }
                let (v, ty) = self.eval_const_expr(unit, args[0]);
                match v {
                    ConstVal::String(s) => {
                        (ConstVal::Int(s.len() as i128 + 1), self.types.ty_cardinal)
                    }
                    _ => {
                        let mut cur = self.types.resolve_opaque(ty);
                        for _ in 0..dim {
                            if let M2TypeKind::Array { elem, .. } = self.types.get(cur).kind {
                                cur = self.types.resolve_opaque(elem);
                            }
                        }
                        if let M2TypeKind::Array { len, .. } = self.types.get(cur).kind {
                            (ConstVal::Int(len as i128), self.types.ty_cardinal)
                        } else {
                            self.error(
                                ErrorKind::Type,
                                span,
                                "LEN requires an array or string argument",
                            );
                            (ConstVal::Int(0), self.types.ty_cardinal)
                        }
                    }
                }
            }
            Builtin::Length => {
                if args.len() != 1 {
                    self.error(ErrorKind::Semantic, span, "LENGTH expects 1 argument");
                    return (ConstVal::Int(0), self.types.ty_cardinal);
                }
                let (v, _) = self.eval_const_expr(unit, args[0]);
                match v {
                    ConstVal::String(s) => (ConstVal::Int(s.len() as i128), self.types.ty_cardinal),
                    ConstVal::Char(c) => (
                        ConstVal::Int(if c == 0 { 0 } else { 1 }),
                        self.types.ty_cardinal,
                    ),
                    ConstVal::Aggregate(bytes) => {
                        let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                        (ConstVal::Int(len as i128), self.types.ty_cardinal)
                    }
                    _ => {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "LENGTH constant requires string literal",
                        );
                        (ConstVal::Int(0), self.types.ty_cardinal)
                    }
                }
            }
            Builtin::SysRotate | Builtin::SysShift => {
                if args.len() != 2 {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        "SYSTEM.ROTATE/SHIFT expects 2 arguments",
                    );
                    return (ConstVal::Set(0), self.types.ty_bitset);
                }
                let (sv, sty) = self.eval_const_expr(unit, args[0]);
                let (nv, _) = self.eval_const_expr(unit, args[1]);
                let shift = self.const_to_ord(&nv, span);
                let (lo, hi, words) = self.types.set_info(sty).unwrap_or((0, 63, 1));
                let nbits = (hi - lo + 1).max(1) as usize;
                let src_words: Vec<u64> = match sv {
                    ConstVal::Set(w) => alloc::vec![w],
                    ConstVal::WideSet(ws) => ws,
                    _ => {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "SYSTEM.ROTATE/SHIFT expects a SET constant",
                        );
                        return (ConstVal::Set(0), sty);
                    }
                };
                let mut out = alloc::vec![0u64; words as usize];
                let get_bit = |i: usize| -> bool {
                    ((src_words.get(i / 64).copied().unwrap_or(0) >> (i % 64)) & 1) != 0
                };
                let is_rot = b == Builtin::SysRotate;
                let m = nbits as i128;
                let rot_shift = shift.rem_euclid(m);
                for dst_i in 0..nbits {
                    let src_i = if is_rot {
                        ((dst_i as i128) - rot_shift).rem_euclid(m) as usize
                    } else {
                        let Some(s) = (dst_i as i128).checked_sub(shift) else {
                            continue;
                        };
                        if s < 0 || s >= m {
                            continue;
                        }
                        s as usize
                    };
                    if get_bit(src_i) {
                        out[dst_i / 64] |= 1u64 << (dst_i % 64);
                    }
                }
                if words == 1 {
                    (ConstVal::Set(out[0]), sty)
                } else {
                    (ConstVal::WideSet(out), sty)
                }
            }
            _ => {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "builtin is not a constant expression",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    fn eval_const_cast(&mut self, dst: M2TypeId, v: ConstVal, span: Span) -> (ConstVal, M2TypeId) {
        if self.types.is_real(dst) {
            let r = match v {
                ConstVal::Real(r) => r,
                ConstVal::Int(n) => n as f64,
                ConstVal::Set(bits) => {
                    if self.types.real_width(dst) == Some(RealWidth::F32) {
                        f32::from_bits(bits as u32) as f64
                    } else {
                        f64::from_bits(bits)
                    }
                }
                _ => 0.0,
            };
            (ConstVal::Real(r), dst)
        } else if self.types.base_type(dst) == self.types.ty_char {
            let n = match v {
                ConstVal::Set(bits) => bits as i128,
                other => self.const_to_ord(&other, span),
            };
            (ConstVal::Char(n as u32), dst)
        } else if self.types.base_type(dst) == self.types.ty_boolean {
            let n = match v {
                ConstVal::Set(bits) => bits as i128,
                other => self.const_to_ord(&other, span),
            };
            (ConstVal::Bool(n != 0), dst)
        } else if let Some((lo, hi, words)) = self.types.set_info(dst) {
            let bits = match v {
                ConstVal::Set(b) => b,
                ConstVal::Int(n) => n as u64,
                ConstVal::Char(c) => c as u64,
                ConstVal::Bool(b) => u64::from(b),
                ConstVal::Real(r) => {
                    if (hi - lo + 1) <= 32 {
                        (r as f32).to_bits() as u64
                    } else {
                        r.to_bits()
                    }
                }
                _ => 0,
            };
            if words == 1 {
                (ConstVal::Set(bits), dst)
            } else {
                let mut ws = alloc::vec![0u64; words as usize];
                ws[0] = bits;
                (ConstVal::WideSet(ws), dst)
            }
        } else if self.types.is_pointer(dst) {
            match v {
                ConstVal::Nil => (ConstVal::Nil, dst),
                ConstVal::Int(n) => (ConstVal::Int(n), dst),
                other => (ConstVal::Int(self.const_to_ord(&other, span)), dst),
            }
        } else {
            let n = match v {
                ConstVal::Real(r) => r as i128,
                ConstVal::Set(bits) => bits as i128,
                other => self.const_to_ord(&other, span),
            };
            (ConstVal::Int(n), dst)
        }
    }

    fn eval_min_max(&mut self, tid: M2TypeId, is_max: bool, span: Span) -> (ConstVal, M2TypeId) {
        let resolved = self.types.resolve_opaque(tid);
        if let Some((lo, hi)) = self.types.ordinal_bounds(resolved) {
            let v = if is_max { hi } else { lo };
            let base = self.types.base_type(resolved);
            let cv = if base == self.types.ty_boolean {
                ConstVal::Bool(v != 0)
            } else if base == self.types.ty_char {
                ConstVal::Char(v as u32)
            } else {
                ConstVal::Int(v)
            };
            return (cv, tid);
        }
        match self.types.get(resolved).kind {
            M2TypeKind::Set { base, .. } => self.eval_min_max(base, is_max, span),
            M2TypeKind::Real(RealWidth::F32) => {
                let v = if is_max {
                    f32::MAX as f64
                } else {
                    f32::MIN as f64
                };
                (ConstVal::Real(v), tid)
            }
            M2TypeKind::Real(RealWidth::F64) => {
                let v = if is_max { f64::MAX } else { f64::MIN };
                (ConstVal::Real(v), tid)
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "MIN/MAX requires ordinal, real, or set type",
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
        }
    }

    fn resolve_type_arg(&mut self, unit: &CompilationUnit, id: ExprId) -> M2TypeId {
        let expr = unit.expr(id);
        if let ExprKind::Designator(d) = &expr.kind
            && let Ok(q) = d.clone().into_qual_ident()
        {
            return self.resolve_named_type(&q);
        }
        self.error(ErrorKind::Type, expr.span, "expected type name");
        self.types.ty_error
    }

    fn resolve_type_or_var_type(&mut self, unit: &CompilationUnit, id: ExprId) -> M2TypeId {
        let expr = unit.expr(id);
        if let ExprKind::Designator(d) = &expr.kind
            && let Ok(q) = d.clone().into_qual_ident()
            && let Some(Sym::Type(tid)) = self.lookup_qual_silent(&q)
        {
            return tid;
        }
        let te = self.check_expr(unit, id, None);
        te.ty
    }

    fn check_stmts(&mut self, unit: &CompilationUnit, stmts: &[StmtId]) -> Vec<TypedStmt> {
        let mut out = Vec::with_capacity(stmts.len());
        for &sid in stmts {
            if let Some(ts) = self.check_stmt(unit, sid) {
                out.push(ts);
            }
        }
        out
    }

    fn check_stmt(&mut self, unit: &CompilationUnit, id: StmtId) -> Option<TypedStmt> {
        let stmt = unit.stmt(id);
        let line = Self::line_of(&unit.line_map, stmt.span);
        let kind = match &stmt.kind {
            StmtKind::Assign { target, value } => {
                let lval = self.check_lvalue(unit, target)?;
                let val = self.check_expr(unit, *value, Some(lval.ty));
                let val = self.coerce(val, lval.ty);
                TypedStmtKind::Assign {
                    target: lval,
                    value: val,
                }
            }
            StmtKind::Call {
                callee,
                args,
                discard_result,
                ..
            } => {
                return self.check_call_stmt(unit, callee, args, *discard_result, stmt.span, line);
            }
            StmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                let c = self.check_bool_expr(unit, *cond);
                let tb = self.check_stmts(unit, then_body);
                let mut efs = Vec::new();
                for ef in elsifs {
                    let ec = self.check_bool_expr(unit, ef.cond);
                    let eb = self.check_stmts(unit, &ef.body);
                    efs.push((ec, eb));
                }
                let eb = else_body.as_ref().map(|b| self.check_stmts(unit, b));
                TypedStmtKind::If {
                    cond: c,
                    then_body: tb,
                    elsifs: efs,
                    else_body: eb,
                }
            }
            StmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                let sel = self.check_expr(unit, *expr, None);
                let is_scalar_set = matches!(
                    self.types.get(self.types.resolve_opaque(sel.ty)).kind,
                    M2TypeKind::Set { words: 1, .. }
                );
                if !self.types.is_ordinal(sel.ty) && !is_scalar_set && sel.ty != self.types.ty_error
                {
                    self.error(
                        ErrorKind::Type,
                        sel.span,
                        "CASE selector expression must have ordinal type",
                    );
                }
                let mut tbranches = Vec::new();
                // The labels so far, as disjoint ranges by their low bound: a
                // value labels at most one branch (ISO 10514-1, case statements).
                let mut seen: BTreeMap<i128, i128> = BTreeMap::new();
                for br in branches {
                    let mut labels = Vec::new();
                    for lbl in &br.labels {
                        let (lo, hi, span) = match lbl {
                            CaseLabel::Single(e) => {
                                let span = unit.expr(*e).span;
                                let n =
                                    self.case_label_value(unit, *e, sel.ty, is_scalar_set, span);
                                (n, n, span)
                            }
                            CaseLabel::Range { low, high, span } => {
                                let lo =
                                    self.case_label_value(unit, *low, sel.ty, is_scalar_set, *span);
                                let hi = self.case_label_value(
                                    unit,
                                    *high,
                                    sel.ty,
                                    is_scalar_set,
                                    *span,
                                );
                                if lo > hi {
                                    self.error(
                                        ErrorKind::Semantic,
                                        *span,
                                        "CASE label range lower bound exceeds upper bound",
                                    );
                                }
                                (lo, hi, *span)
                            }
                        };
                        if seen
                            .range(..=hi)
                            .next_back()
                            .is_some_and(|(_, &end)| end >= lo)
                        {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                "a CASE label repeats a value of an earlier label",
                            );
                        } else if lo <= hi {
                            seen.insert(lo, hi);
                        }
                        labels.push((lo, hi));
                    }
                    let body = self.check_stmts(unit, &br.body);
                    tbranches.push(TypedCaseBranch { labels, body });
                }
                let eb = else_body.as_ref().map(|b| self.check_stmts(unit, b));
                TypedStmtKind::Case {
                    expr: sel,
                    branches: tbranches,
                    else_body: eb,
                }
            }
            StmtKind::While { cond, body } => {
                let c = self.check_bool_expr(unit, *cond);
                let b = self.check_stmts(unit, body);
                TypedStmtKind::While { cond: c, body: b }
            }
            StmtKind::Repeat { body, until } => {
                let b = self.check_stmts(unit, body);
                let u = self.check_bool_expr(unit, *until);
                TypedStmtKind::Repeat { body: b, until: u }
            }
            StmtKind::Loop { body } => {
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.loop_depth += 1;
                }
                let b = self.check_stmts(unit, body);
                if let Some(ctx) = self.proc_stack.last_mut() {
                    ctx.loop_depth -= 1;
                }
                TypedStmtKind::Loop { body: b }
            }
            StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let desig = Designator {
                    base: var.clone(),
                    selectors: Vec::new(),
                    span: var.span,
                };
                let lval = self.check_lvalue(unit, &desig)?;
                if !self.types.is_ordinal(lval.ty) && lval.ty != self.types.ty_error {
                    self.error(
                        ErrorKind::Type,
                        var.span,
                        "FOR control variable must have ordinal type",
                    );
                }
                let st = self.check_expr(unit, *start, Some(lval.ty));
                let st = self.coerce(st, lval.ty);
                let en = self.check_expr(unit, *end, Some(lval.ty));
                let en = self.coerce(en, lval.ty);
                let step_val = if let Some(sp) = step {
                    let (sv, _) = self.eval_const_expr(unit, *sp);
                    let n = self.const_to_ord(&sv, unit.expr(*sp).span);
                    if n == 0 {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*sp).span,
                            "FOR loop BY step cannot be zero",
                        );
                        1
                    } else {
                        n
                    }
                } else {
                    1
                };
                let b = self.check_stmts(unit, body);
                TypedStmtKind::For {
                    var_ty: lval.ty,
                    var: lval,
                    start: st,
                    end: en,
                    step: step_val,
                    body: b,
                }
            }
            StmtKind::With { target, body } => {
                let lval = self.check_lvalue(unit, target)?;
                let rec_ty = self.types.resolve_opaque(lval.ty);
                if !matches!(self.types.get(rec_ty).kind, M2TypeKind::Record { .. }) {
                    self.error(
                        ErrorKind::Type,
                        target.span,
                        "WITH designator must have RECORD type",
                    );
                    return None;
                }
                let cur_pid = self.proc_stack.last().expect("active proc").id;
                let base_local = LocalId(self.procs[cur_pid.index()].locals.len() as u32);
                self.procs[cur_pid.index()].locals.push(LocalVar {
                    name: String::from("__with"),
                    ty: self.types.ty_address,
                    captured: false,
                    span: target.span,
                });
                self.proc_stack
                    .last_mut()
                    .unwrap()
                    .with_scopes
                    .push(WithScope { base_local, rec_ty });
                let b = self.check_stmts(unit, body);
                self.proc_stack.last_mut().unwrap().with_scopes.pop();
                TypedStmtKind::With {
                    target: lval,
                    base_local,
                    body: b,
                }
            }
            StmtKind::Exit => {
                let in_loop = self.proc_stack.last().is_some_and(|c| c.loop_depth > 0);
                if !in_loop {
                    self.error(
                        ErrorKind::Semantic,
                        stmt.span,
                        "EXIT statement outside LOOP",
                    );
                }
                TypedStmtKind::Exit
            }
            StmtKind::Return(opt) => {
                let (ret_ty, is_main) = self
                    .proc_stack
                    .last()
                    .map(|c| (c.return_type, c.is_main))
                    .unwrap_or((None, false));
                match (ret_ty, is_main, opt) {
                    (_, true, None) => TypedStmtKind::Return(None),
                    (_, true, Some(e)) => {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*e).span,
                            "module body RETURN does not take a value (use HALT(code) for exit status)",
                        );
                        TypedStmtKind::Return(None)
                    }
                    (Some(rt), false, Some(e)) => {
                        let v = self.check_expr(unit, *e, Some(rt));
                        let v = self.coerce(v, rt);
                        TypedStmtKind::Return(Some(v))
                    }
                    (Some(_), false, None) => {
                        self.error(
                            ErrorKind::Semantic,
                            stmt.span,
                            "function procedure RETURN requires a value",
                        );
                        TypedStmtKind::Return(None)
                    }
                    (None, false, None) => TypedStmtKind::Return(None),
                    (None, false, Some(e)) => {
                        self.error(
                            ErrorKind::Semantic,
                            unit.expr(*e).span,
                            "proper procedure RETURN cannot take a value",
                        );
                        TypedStmtKind::Return(None)
                    }
                }
            }
            StmtKind::Asm(asm) => self.check_asm_stmt(unit, asm, stmt.span)?,
            StmtKind::Retry => {
                let in_except = self.proc_stack.last().is_some_and(|c| c.in_except);
                if !in_except {
                    self.error(
                        ErrorKind::Semantic,
                        stmt.span,
                        "RETRY is only valid inside an EXCEPT handler",
                    );
                    return None;
                }
                TypedStmtKind::Retry
            }
        };
        Some(TypedStmt {
            kind,
            line,
            span: stmt.span,
        })
    }

    fn check_call_stmt(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
        args: &[ExprId],
        discard_result: bool,
        span: Span,
        line: u32,
    ) -> Option<TypedStmt> {
        if let Ok(q) = callee.clone().into_qual_ident()
            && let Some(Sym::Builtin(b)) = self.lookup_qual_silent(&q)
        {
            return self.check_builtin_stmt(unit, b, args, span, line);
        }
        let (call_target, sig) = self.resolve_callee(unit, callee)?;
        let is_c_foreign = matches!(call_target, Callee::Foreign { c_abi: true, .. });
        if sig.return_type.is_some() && !discard_result && !is_c_foreign && !sig.optional_result {
            self.error(
                ErrorKind::Type,
                span,
                "function procedure result cannot be discarded in a statement",
            );
        }
        let is_variadic = matches!(
            call_target,
            Callee::Foreign {
                is_variadic: true,
                ..
            }
        );
        let targs = self.check_call_args(unit, &sig.params, is_variadic, is_c_foreign, args, span);
        Some(TypedStmt {
            kind: TypedStmtKind::Call {
                callee: call_target,
                args: targs,
                return_ty: sig.return_type.unwrap_or(self.types.ty_void),
            },
            line,
            span,
        })
    }

    /// Whether a value of type `ty` belongs to `class`. An operand that
    /// already failed (`ty_error`) does, so it is reported once.
    fn operand_fits(&self, class: Operand, ty: M2TypeId) -> bool {
        let t = &self.types;
        let one_char = matches!(t.get(ty).kind, M2TypeKind::StringLit { len: 0 | 1 });
        ty == t.ty_error
            || match class {
                Operand::Ordinal => t.is_ordinal(ty) || one_char,
                Operand::OrdinalOrSet => {
                    t.is_ordinal(ty) || one_char || t.set_info(ty).is_some_and(|(_, _, w)| w == 1)
                }
                Operand::Whole => t.is_integer(ty),
                Operand::Real => t.is_real(ty),
                Operand::Scalar => t.is_ordinal(ty) || t.is_real(ty) || one_char,
                Operand::Number => t.is_integer(ty) || t.is_real(ty),
                Operand::Numeric => t.is_integer(ty) || t.is_real(ty) || t.is_complex(ty),
                Operand::Char => t.base_type(ty) == t.ty_char || one_char,
                Operand::Complex => t.is_complex(ty),
            }
    }

    /// Operand `idx` of `b`, checked against the procedure's table entry.
    fn check_operand(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        idx: usize,
        arg: ExprId,
        expected: Option<M2TypeId>,
    ) -> TypedExpr {
        let e = self.check_expr(unit, arg, expected);
        match b.operand(idx) {
            Some(class) if !self.operand_fits(class, e.ty) => {
                self.error(
                    ErrorKind::Type,
                    e.span,
                    format!("{} takes {}", b.name(), class.describe()),
                );
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: self.types.ty_error,
                    line: e.line,
                    span: e.span,
                }
            }
            _ => e,
        }
    }

    /// [`Self::check_operand`] for a constant operand.
    fn eval_const_operand(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        idx: usize,
        arg: ExprId,
    ) -> (ConstVal, M2TypeId) {
        let (v, ty) = self.eval_const_expr(unit, arg);
        match b.operand(idx) {
            Some(class) if !self.operand_fits(class, ty) => {
                let span = unit.expr(arg).span;
                self.error(
                    ErrorKind::Type,
                    span,
                    format!("{} takes {}", b.name(), class.describe()),
                );
                (ConstVal::Int(0), self.types.ty_error)
            }
            _ => (v, ty),
        }
    }

    /// A set constructor's element or bound: a value of the set's base type
    /// (ISO 10514-1, set constructors), a one-character string being a CHAR.
    fn check_set_element(
        &mut self,
        unit: &CompilationUnit,
        e: ExprId,
        base: M2TypeId,
    ) -> TypedExpr {
        let te = self.check_expr(unit, e, Some(base));
        let te = match self.types.get(te.ty).kind {
            M2TypeKind::StringLit { len: 1 } => self.coerce(te, self.types.ty_char),
            _ => te,
        };
        if te.ty != self.types.ty_error
            && (!self.types.is_ordinal(te.ty) || !self.types.is_assignable(base, te.ty))
        {
            self.error(
                ErrorKind::Type,
                te.span,
                "a set element is not of the set's base type",
            );
        }
        te
    }

    /// A CASE label's value, checked against the selector's type; `None`
    /// for a label already diagnosed.
    fn case_label_value(
        &mut self,
        unit: &CompilationUnit,
        e: ExprId,
        selector: M2TypeId,
        scalar_set: bool,
        span: Span,
    ) -> i128 {
        let (v, ty) = self.eval_const_expr(unit, e);
        if let ConstVal::Set(bits) = v
            && scalar_set
        {
            return bits as i128;
        }
        if !scalar_set
            && selector != self.types.ty_error
            && ty != self.types.ty_error
            && !self.types.is_assignable(selector, ty)
        {
            self.error(
                ErrorKind::Type,
                unit.expr(e).span,
                "a CASE label is not of the selector's type",
            );
        }
        self.const_to_ord(&v, span)
    }

    fn check_builtin_stmt(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        args: &[ExprId],
        span: Span,
        line: u32,
    ) -> Option<TypedStmt> {
        let call = BuiltinCall {
            unit,
            b,
            args,
            expected: None,
            span,
            line,
        };
        let kind = match b {
            Builtin::Inc | Builtin::Dec => self.check_stmt_inc_dec(call)?,
            Builtin::Incl | Builtin::Excl => self.check_stmt_incl_excl(call)?,
            Builtin::Halt => self.check_stmt_halt(call)?,
            Builtin::New | Builtin::Dispose => self.check_stmt_new_dispose(call)?,
            Builtin::SysNewProcess => self.check_stmt_newprocess(call)?,
            Builtin::SysTransfer => self.check_stmt_transfer(call)?,
            Builtin::SysIOTransfer => self.check_stmt_iotransfer(call)?,
            Builtin::SysListen => self.check_stmt_listen(call)?,
            Builtin::SysFill => self.check_stmt_fill(call)?,
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "function builtin cannot be called as a statement",
                );
                return None;
            }
        };
        Some(TypedStmt { kind, line, span })
    }

    fn check_stmt_inc_dec(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            ..
        } = call;
        Some({
            if args.is_empty() || args.len() > 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "INC/DEC expects 1 or 2 arguments",
                );
                return None;
            }
            let target = self.check_arg_lvalue(unit, args[0])?;
            if !(self.operand_fits(Operand::Ordinal, target.ty) || self.types.is_pointer(target.ty))
            {
                self.error(
                    ErrorKind::Type,
                    target.span,
                    format!("{} takes an ordinal or address variable", b.name()),
                );
                return None;
            }
            // An address takes an address or a whole number of bytes.
            let pointer_target = self.types.is_pointer(target.ty);
            let amount = args.get(1).map(|&a| {
                let e = match pointer_target {
                    true => self.check_expr(unit, a, Some(self.types.ty_longint)),
                    false => self.check_operand(unit, b, 1, a, Some(self.types.ty_longint)),
                };
                if self.types.is_pointer(target.ty) && self.types.is_pointer(e.ty) {
                    let from = e.ty;
                    let line = e.line;
                    let span = e.span;
                    TypedExpr {
                        kind: TypedExprKind::Convert {
                            expr: Box::new(e),
                            from,
                            to: self.types.ty_longint,
                        },
                        ty: self.types.ty_longint,
                        line,
                        span,
                    }
                } else {
                    self.coerce(e, self.types.ty_longint)
                }
            });
            if b == Builtin::Inc {
                TypedStmtKind::Inc { target, amount }
            } else {
                TypedStmtKind::Dec { target, amount }
            }
        })
    }

    fn check_stmt_incl_excl(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            ..
        } = call;
        Some({
            if args.len() != 2 {
                self.error(ErrorKind::Semantic, span, "INCL/EXCL expects 2 arguments");
                return None;
            }
            let target = self.check_arg_lvalue(unit, args[0])?;
            let (base, low) = match self.types.get(self.types.resolve_opaque(target.ty)).kind {
                M2TypeKind::Set { base, low, .. } => (base, low),
                _ => {
                    self.error(
                        ErrorKind::Type,
                        target.span,
                        "first argument of INCL/EXCL must be a SET variable",
                    );
                    return None;
                }
            };
            let elem = self.check_expr(unit, args[1], Some(base));
            let elem = if matches!(
                self.types.get(elem.ty).kind,
                M2TypeKind::StringLit { len: 0 | 1 }
            ) {
                self.coerce(elem, self.types.ty_char)
            } else {
                elem
            };
            if elem.ty != self.types.ty_error
                && (!self.types.is_ordinal(elem.ty) || !self.types.is_assignable(base, elem.ty))
            {
                self.error(
                    ErrorKind::Type,
                    elem.span,
                    "INCL/EXCL element type is incompatible with SET base type",
                );
            }
            if b == Builtin::Incl {
                TypedStmtKind::Incl { target, elem, low }
            } else {
                TypedStmtKind::Excl { target, elem, low }
            }
        })
    }

    fn check_stmt_halt(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() > 1 {
                self.error(ErrorKind::Semantic, span, "HALT expects 0 or 1 argument");
                return None;
            }
            let code = args.first().map(|&a| {
                let e = self.check_expr(unit, a, Some(self.types.ty_integer));
                self.coerce(e, self.types.ty_integer)
            });
            TypedStmtKind::Halt(code)
        })
    }

    fn check_stmt_new_dispose(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            let is_new = b == Builtin::New;
            let op_name = if is_new { "NEW" } else { "DISPOSE" };
            let helper_name = if is_new { "ALLOCATE" } else { "DEALLOCATE" };
            if args.is_empty() {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    format!("{op_name} expects a pointer variable argument"),
                );
                return None;
            }
            let ptr_lval = self.check_arg_lvalue(unit, args[0])?;
            let resolved_ptr = self.types.resolve_opaque(ptr_lval.ty);
            let target_ty = match self.types.get(resolved_ptr).kind {
                M2TypeKind::Pointer { target } => self.types.resolve_opaque(target),
                M2TypeKind::Error => return None,
                _ => {
                    self.error(
                        ErrorKind::Type,
                        ptr_lval.span,
                        format!("{op_name} argument must have pointer type"),
                    );
                    return None;
                }
            };
            if matches!(self.types.get(target_ty).kind, M2TypeKind::Opaque { .. }) {
                self.error(
                    ErrorKind::Type,
                    ptr_lval.span,
                    format!("{op_name} cannot determine size of opaque target type"),
                );
                return None;
            }
            let open_elem = match self.types.get(target_ty).kind {
                M2TypeKind::OpenArray { dims: 1, elem } => Some(elem),
                M2TypeKind::OpenArray { .. } => {
                    self.error(
                        ErrorKind::Type,
                        ptr_lval.span,
                        format!("{op_name} only supports 1-dimensional POINTER TO ARRAY OF T"),
                    );
                    return None;
                }
                _ => None,
            };
            if open_elem.is_some() && is_new && args.len() != 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "NEW on POINTER TO ARRAY OF T expects 2 arguments (ptr, count)",
                );
                return None;
            }
            let target_size = self.types.get(target_ty).size;
            let Some((helper, sig)) = self
                .lookup(helper_name)
                .and_then(|sym| self.callee_of_sym(sym))
            else {
                self.error(
                    ErrorKind::Name,
                    span,
                    format!(
                        "{op_name} requires {helper_name} to be in scope \
                             (e.g. FROM Storage IMPORT {helper_name})"
                    ),
                );
                return None;
            };
            let p = &sig.params;
            let ok_sig = sig.return_type.is_none()
                && p.len() == 2
                && p[0].is_var
                && !p[1].is_var
                && self.types.is_assignable(p[0].ty, ptr_lval.ty)
                && self.types.is_integer(p[1].ty);
            let size_ty = if ok_sig {
                p[1].ty
            } else {
                self.types.ty_cardinal
            };
            if !ok_sig {
                self.error(
                    ErrorKind::Type,
                    span,
                    format!(
                        "{helper_name} in scope does not match \
                             PROCEDURE(VAR ADDRESS; CARDINAL)"
                    ),
                );
                return None;
            }
            let size_expr = if let Some(elem_ty) = open_elem {
                let et = self.types.get(self.types.resolve_opaque(elem_ty));
                let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                if let Some(&cnt_id) = args.get(1) {
                    let cnt = self.check_expr(unit, cnt_id, Some(size_ty));
                    let cnt = self.coerce(cnt, size_ty);
                    if elem_stride == 1 {
                        cnt
                    } else {
                        let stride_expr = TypedExpr {
                            kind: TypedExprKind::Int(elem_stride as i128),
                            ty: size_ty,
                            line,
                            span,
                        };
                        TypedExpr {
                            kind: TypedExprKind::Binary {
                                op: TypedBinaryOp::IntMul,
                                lhs: Box::new(cnt),
                                rhs: Box::new(stride_expr),
                            },
                            ty: size_ty,
                            line,
                            span,
                        }
                    }
                } else {
                    TypedExpr {
                        kind: TypedExprKind::Int(0),
                        ty: size_ty,
                        line,
                        span,
                    }
                }
            } else {
                TypedExpr {
                    kind: TypedExprKind::Int(target_size as i128),
                    ty: size_ty,
                    line,
                    span,
                }
            };
            TypedStmtKind::Call {
                callee: helper,
                args: alloc::vec![TypedArg::Var(ptr_lval), TypedArg::Value(size_expr)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_newprocess(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() != 4 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.NEWPROCESS expects 4 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.NEWPROCESS requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(pid)) = self.modules[coro_mid].items.get("NEWCOROUTINE").cloned()
            else {
                return None;
            };
            let p_expr = self.check_expr(unit, args[0], Some(self.types.ty_proc));
            let p_expr = self.coerce(p_expr, self.types.ty_proc);
            let a_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let a_expr = self.coerce(a_expr, self.types.ty_address);
            let n_expr = self.check_expr(unit, args[2], Some(self.types.ty_cardinal));
            let n_expr = self.coerce(n_expr, self.types.ty_cardinal);
            let cr_lval = self.check_arg_lvalue(unit, args[3])?;
            let prot_ty = self.procs[pid.index()]
                .params
                .get(4)
                .map_or(self.types.ty_cardinal, |p| p.ty);
            let zero_prot = TypedExpr {
                kind: TypedExprKind::Int(0),
                ty: prot_ty,
                line,
                span,
            };
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![
                    TypedArg::Value(p_expr),
                    TypedArg::Value(a_expr),
                    TypedArg::Value(n_expr),
                    TypedArg::Var(cr_lval),
                    TypedArg::Value(zero_prot),
                ],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_transfer(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() != 2 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.TRANSFER expects 2 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.TRANSFER requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(pid)) = self.modules[coro_mid].items.get("TRANSFER").cloned() else {
                return None;
            };
            let from_lv = self.check_arg_lvalue(unit, args[0])?;
            let to_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let to_expr = self.coerce(to_expr, self.types.ty_address);
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![TypedArg::Var(from_lv), TypedArg::Value(to_expr)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_iotransfer(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() != 3 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.IOTRANSFER expects 3 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.IOTRANSFER requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(attach_pid)) = self.modules[coro_mid].items.get("ATTACH").cloned()
            else {
                return None;
            };
            let Some(Sym::Proc(iot_pid)) = self.modules[coro_mid].items.get("IOTRANSFER").cloned()
            else {
                return None;
            };
            let from_lv = self.check_arg_lvalue(unit, args[0])?;
            let to_expr = self.check_expr(unit, args[1], Some(self.types.ty_address));
            let to_expr = self.coerce(to_expr, self.types.ty_address);
            let vec_expr = self.check_expr(unit, args[2], Some(self.types.ty_cardinal));
            let vec_expr = self.coerce(vec_expr, self.types.ty_cardinal);
            let attach_stmt = TypedStmt {
                kind: TypedStmtKind::Call {
                    callee: Callee::Direct {
                        proc: attach_pid,
                        static_link: StaticLinkSource::None,
                    },
                    args: alloc::vec![TypedArg::Value(vec_expr)],
                    return_ty: self.types.ty_void,
                },
                line,
                span,
            };
            let transfer_stmt = TypedStmt {
                kind: TypedStmtKind::Call {
                    callee: Callee::Direct {
                        proc: iot_pid,
                        static_link: StaticLinkSource::None,
                    },
                    args: alloc::vec![TypedArg::Var(from_lv), TypedArg::Value(to_expr)],
                    return_ty: self.types.ty_void,
                },
                line,
                span,
            };
            TypedStmtKind::Seq(alloc::vec![attach_stmt, transfer_stmt])
        })
    }

    fn check_stmt_listen(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        Some({
            if args.len() > 1 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.LISTEN expects 0 or 1 arguments",
                );
                return None;
            }
            let Some(coro_mid) = self.module_by_name.get("COROUTINES").copied() else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.LISTEN requires COROUTINES runtime support",
                );
                return None;
            };
            let Some(Sym::Proc(listen_pid)) = self.modules[coro_mid].items.get("LISTEN").cloned()
            else {
                return None;
            };
            let Some(prot_ty) = self.procs[listen_pid.index()].params.first().map(|p| p.ty) else {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "COROUTINES.LISTEN has invalid signature",
                );
                return None;
            };
            let prot_arg = if let Some(&arg_id) = args.first() {
                let e = self.check_expr(unit, arg_id, Some(prot_ty));
                self.coerce(e, prot_ty)
            } else {
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: prot_ty,
                    line,
                    span,
                }
            };
            TypedStmtKind::Call {
                callee: Callee::Direct {
                    proc: listen_pid,
                    static_link: StaticLinkSource::None,
                },
                args: alloc::vec![TypedArg::Value(prot_arg)],
                return_ty: self.types.ty_void,
            }
        })
    }

    fn check_stmt_fill(&mut self, call: BuiltinCall<'_>) -> Option<TypedStmtKind> {
        let BuiltinCall {
            unit, args, span, ..
        } = call;
        Some({
            if args.len() != 3 {
                self.error(
                    ErrorKind::Semantic,
                    span,
                    "SYSTEM.FILL expects 3 arguments (adr, val, len)",
                );
                return None;
            }
            let addr = self.check_expr(unit, args[0], Some(self.types.ty_address));
            let addr = self.coerce(addr, self.types.ty_address);
            let val_raw = self.check_expr(unit, args[1], Some(self.types.ty_byte));
            let val_ty = self.types.resolve_opaque(val_raw.ty);
            let val = if val_ty == self.types.ty_byte
                || self.types.base_type(val_ty) == self.types.ty_char
                || self.types.is_integer(val_ty)
            {
                if val_ty == self.types.ty_byte {
                    val_raw
                } else {
                    TypedExpr {
                        line: val_raw.line,
                        span: val_raw.span,
                        ty: self.types.ty_byte,
                        kind: TypedExprKind::Convert {
                            from: val_raw.ty,
                            to: self.types.ty_byte,
                            expr: Box::new(val_raw),
                        },
                    }
                }
            } else {
                self.coerce(val_raw, self.types.ty_byte)
            };
            let len = self.check_expr(unit, args[2], Some(self.types.ty_longcard));
            let len = self.coerce(len, self.types.ty_longcard);
            TypedStmtKind::MemFill { addr, val, len }
        })
    }

    fn extern_prim_sig(&self, prim: ExternPrim) -> ProcSig {
        let vp = |ty: M2TypeId| ParamSig {
            is_var: false,
            allow_nil: false,
            ty,
        };
        match prim {
            ExternPrim::Malloc => ProcSig {
                params: alloc::vec![vp(self.types.ty_longcard)],
                return_type: Some(self.types.ty_address),
                optional_result: false,
            },
            ExternPrim::Free => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::PutChar | ExternPrim::Exit => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::GetChar => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::Fflush => ProcSig {
                params: Vec::new(),
                return_type: None,
                optional_result: false,
            },
            ExternPrim::FOpen => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_address)],
                return_type: Some(self.types.ty_address),
                optional_result: false,
            },
            ExternPrim::FClose => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FGetC => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FPutC => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer), vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::FRead | ExternPrim::FWrite => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard),
                    vp(self.types.ty_longcard),
                    vp(self.types.ty_address),
                ],
                return_type: Some(self.types.ty_longcard),
                optional_result: false,
            },
            ExternPrim::FSeek => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_longint),
                    vp(self.types.ty_integer),
                ],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FTell => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_longint),
                optional_result: false,
            },
            ExternPrim::FflushStream => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::Sqrt => ProcSig {
                params: alloc::vec![vp(self.types.ty_longreal)],
                return_type: Some(self.types.ty_longreal),
                optional_result: false,
            },
            ExternPrim::SqrtF32 => ProcSig {
                params: alloc::vec![vp(self.types.ty_real)],
                return_type: Some(self.types.ty_real),
                optional_result: false,
            },
            ExternPrim::ExcAllocSource
            | ExternPrim::ExcCurrentNumber
            | ExternPrim::ExcCurrentSource
            | ExternPrim::ArgCount => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::ExcIsHandling => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_boolean),
                optional_result: false,
            },
            ExternPrim::ExcRaise => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_address),
                    vp(self.types.ty_cardinal),
                ],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ExcGetMessage => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_cardinal)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ArgGet => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_cardinal),
                    vp(self.types.ty_address),
                    vp(self.types.ty_cardinal),
                ],
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::CoroInit => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_address),
                    vp(self.types.ty_proc),
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard),
                ],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::CoroSwitch => ProcSig {
                params: alloc::vec![vp(self.types.ty_address), vp(self.types.ty_address)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::ProtGet => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::ProtSet => ProcSig {
                params: alloc::vec![vp(self.types.ty_integer)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::M2Trap => ProcSig {
                params: alloc::vec![vp(self.types.ty_cardinal)],
                return_type: None,
                optional_result: false,
            },
            ExternPrim::Time => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_longint),
                optional_result: false,
            },
            ExternPrim::TermIsTerminating | ExternPrim::TermHasHalted => ProcSig {
                params: Vec::new(),
                return_type: Some(self.types.ty_boolean),
                optional_result: false,
            },
            ExternPrim::StrLen => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_cardinal),
                optional_result: false,
            },
            ExternPrim::WriteFd => ProcSig {
                params: alloc::vec![
                    vp(self.types.ty_integer),
                    vp(self.types.ty_address),
                    vp(self.types.ty_longcard)
                ],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
            ExternPrim::FileNo => ProcSig {
                params: alloc::vec![vp(self.types.ty_address)],
                return_type: Some(self.types.ty_integer),
                optional_result: false,
            },
        }
    }

    /// The callee and signature of a procedure symbol: one declared in this
    /// compilation, called directly, or one a separately compiled module
    /// defines.
    fn callee_of_sym(&self, sym: Sym) -> Option<(Callee, ProcSig)> {
        match sym {
            Sym::Foreign {
                symbol,
                sig,
                is_variadic,
                c_abi,
            } => Some((
                Callee::Foreign {
                    symbol,
                    sig: sig.clone(),
                    is_variadic,
                    c_abi,
                },
                sig,
            )),
            Sym::Proc(pid) => {
                let p = &self.procs[pid.index()];
                let sig = ProcSig {
                    params: p
                        .params
                        .iter()
                        .map(|pv| ParamSig {
                            is_var: pv.is_var,
                            allow_nil: pv.allow_nil,
                            ty: pv.ty,
                        })
                        .collect(),
                    return_type: p.return_type,
                    optional_result: p.optional_result,
                };
                let target_depth = p.depth;
                let static_link = if target_depth == 0 {
                    StaticLinkSource::None
                } else {
                    let cur_depth = self.proc_stack.last().map_or(0, |c| c.depth);
                    if target_depth == cur_depth + 1 {
                        StaticLinkSource::CurrentFrame
                    } else if cur_depth >= target_depth {
                        StaticLinkSource::Walk(cur_depth - target_depth)
                    } else {
                        StaticLinkSource::None
                    }
                };
                Some((
                    Callee::Direct {
                        proc: pid,
                        static_link,
                    },
                    sig,
                ))
            }
            _ => None,
        }
    }

    fn resolve_callee(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
    ) -> Option<(Callee, ProcSig)> {
        if let Ok(q) = callee.clone().into_qual_ident() {
            match self.lookup_qual_silent(&q) {
                Some(Sym::Extern(prim)) => {
                    if matches!(
                        prim,
                        ExternPrim::ExcAllocSource
                            | ExternPrim::ExcRaise
                            | ExternPrim::ExcCurrentNumber
                            | ExternPrim::ExcCurrentSource
                            | ExternPrim::ExcIsHandling
                            | ExternPrim::ExcGetMessage
                    ) {
                        self.uses_exceptions = true;
                    }
                    if matches!(prim, ExternPrim::ArgCount | ExternPrim::ArgGet) {
                        self.uses_args = true;
                    }
                    if matches!(prim, ExternPrim::ProtGet | ExternPrim::ProtSet) {
                        self.uses_protection = true;
                    }
                    if matches!(
                        prim,
                        ExternPrim::TermIsTerminating | ExternPrim::TermHasHalted
                    ) {
                        self.uses_termination = true;
                    }
                    return Some((Callee::Extern(prim), self.extern_prim_sig(prim)));
                }
                Some(sym @ (Sym::Foreign { .. } | Sym::Proc(_))) => {
                    return self.callee_of_sym(sym);
                }
                _ => {}
            }
        }

        let lval = self.check_lvalue(unit, callee)?;
        let ty = self.types.resolve_opaque(lval.ty);
        if let M2TypeKind::Procedure(sig) = self.types.get(ty).kind.clone() {
            let expr = TypedExpr {
                line: lval.line,
                span: lval.span,
                ty: lval.ty,
                kind: TypedExprKind::Load(Box::new(lval)),
            };
            Some((Callee::Indirect(Box::new(expr)), sig))
        } else {
            self.error(ErrorKind::Type, callee.span, "callee is not a procedure");
            None
        }
    }

    fn check_call_args(
        &mut self,
        unit: &CompilationUnit,
        params: &[ParamSig],
        is_variadic: bool,
        is_c_foreign: bool,
        args: &[ExprId],
        span: Span,
    ) -> Vec<TypedArg> {
        let count_ok = if is_variadic {
            args.len() >= params.len()
        } else {
            args.len() == params.len()
        };
        if !count_ok {
            self.error(
                ErrorKind::Semantic,
                span,
                format!(
                    "expected {} argument(s), found {}",
                    params.len(),
                    args.len()
                ),
            );
        }
        let mut out = Vec::with_capacity(args.len());
        for (ps, &arg_id) in params.iter().zip(args) {
            let pty = self.types.resolve_opaque(ps.ty);
            let is_nil_arg = ps.allow_nil
                && matches!(
                    &unit.expr(arg_id).kind,
                    ExprKind::Designator(d)
                        if d.selectors.is_empty()
                            && matches!(
                                self.lookup(&d.base.name),
                                Some(Sym::Const {
                                    val: ConstVal::Nil,
                                    ..
                                })
                            )
                );
            if is_nil_arg
                && (!matches!(self.types.get(pty).kind, M2TypeKind::OpenArray { .. })
                    || is_c_foreign)
            {
                let e = unit.expr(arg_id);
                out.push(TypedArg::Value(TypedExpr {
                    kind: TypedExprKind::Nil,
                    ty: self.types.ty_address,
                    line: Self::line_of(&unit.line_map, e.span),
                    span: e.span,
                }));
            } else if let M2TypeKind::OpenArray { dims, elem } = self.types.get(pty).kind {
                out.push(self.check_open_array_arg(
                    unit,
                    arg_id,
                    dims,
                    elem,
                    ps.is_var,
                    is_c_foreign,
                ));
            } else if ps.is_var {
                if let Some(lv) = self.check_arg_lvalue(unit, arg_id) {
                    let lv_res = self.types.resolve_opaque(lv.ty);
                    let ps_res = self.types.resolve_opaque(ps.ty);
                    let lv_base = self.types.base_type(lv_res);
                    let ps_base = self.types.base_type(ps_res);
                    let lv_sz = self.types.get(lv_res).size;
                    let ps_sz = self.types.get(ps_res).size;
                    let ok = lv_res == self.types.ty_error
                        || ps_res == self.types.ty_error
                        || self.types.same_type(lv_res, ps_res)
                        || (self.types.same_type(lv_base, ps_base) && lv_sz == ps_sz)
                        || (ps_res == self.types.ty_address && self.types.is_pointer(lv_res))
                        || (lv_res == self.types.ty_address && self.types.is_pointer(ps_res))
                        || (ps_res == self.types.ty_word && lv_sz == self.types.ptr_width)
                        || (lv_res == self.types.ty_word && ps_sz == self.types.ptr_width)
                        || (ps_res == self.types.ty_byte && lv_sz == 1)
                        || (lv_res == self.types.ty_byte && ps_sz == 1);
                    if !ok {
                        self.error(
                            ErrorKind::Type,
                            lv.span,
                            "VAR argument type does not match parameter type",
                        );
                    }
                    out.push(TypedArg::Var(lv));
                }
            } else {
                let mut expr = self.check_expr(unit, arg_id, Some(ps.ty));
                if is_c_foreign
                    && matches!(
                        self.types.get(pty).kind,
                        M2TypeKind::Pointer { target }
                            if self.types.base_type(target) == self.types.ty_char
                    )
                    && let TypedExprKind::Load(lv) = &expr.kind
                    && matches!(
                        self.types.get(self.types.resolve_opaque(lv.ty)).kind,
                        M2TypeKind::Array { elem, .. } | M2TypeKind::OpenArray { dims: 1, elem }
                            if self.types.base_type(elem) == self.types.ty_char
                    )
                {
                    let lv = match expr.kind {
                        TypedExprKind::Load(lv) => lv,
                        _ => unreachable!(),
                    };
                    expr = TypedExpr {
                        kind: TypedExprKind::AddrOf(lv),
                        ty: ps.ty,
                        line: expr.line,
                        span: expr.span,
                    };
                }
                let expr = self.coerce(expr, ps.ty);
                out.push(TypedArg::Value(expr));
            }
        }
        if is_variadic && args.len() > params.len() {
            for &arg_id in &args[params.len()..] {
                let expr = self.check_expr(unit, arg_id, None);
                let expr = if self.types.real_width(expr.ty) == Some(RealWidth::F32) {
                    let from = expr.ty;
                    TypedExpr {
                        line: expr.line,
                        span: expr.span,
                        ty: self.types.ty_longreal,
                        kind: TypedExprKind::Convert {
                            from,
                            to: self.types.ty_longreal,
                            expr: Box::new(expr),
                        },
                    }
                } else {
                    expr
                };
                out.push(TypedArg::Value(expr));
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn check_open_array_arg(
        &mut self,
        unit: &CompilationUnit,
        arg_id: ExprId,
        expected_dims: u32,
        expected_elem: M2TypeId,
        is_var: bool,
        is_c_foreign: bool,
    ) -> TypedArg {
        let ast_expr = unit.expr(arg_id);
        let exp_res = self.types.resolve_opaque(expected_elem);
        if !is_var
            && expected_dims == 1
            && (self.types.base_type(expected_elem) == self.types.ty_char
                || exp_res == self.types.ty_byte
                || exp_res == self.types.ty_word)
        {
            let const_str = match &ast_expr.kind {
                ExprKind::String { value, .. } => Some(value.clone()),
                ExprKind::Char(c) if self.types.base_type(expected_elem) == self.types.ty_char => {
                    let mut s = String::new();
                    if let Some(ch) = char::from_u32(*c) {
                        s.push(ch);
                    }
                    Some(s)
                }
                ExprKind::Designator(d) => d.clone().into_qual_ident().ok().and_then(|q| {
                    if let Some(sym) = self.lookup_qual_silent(&q) {
                        match sym {
                            Sym::Const {
                                val: ConstVal::String(s),
                                ..
                            } => Some(s),
                            Sym::Const {
                                val: ConstVal::Char(c),
                                ..
                            } if self.types.base_type(expected_elem) == self.types.ty_char => {
                                let mut s = String::new();
                                if let Some(ch) = char::from_u32(c) {
                                    s.push(ch);
                                }
                                Some(s)
                            }
                            _ => None,
                        }
                    } else if let Some((ConstVal::String(s), _)) =
                        self.lookup_magic_const(unit, &q, d.span)
                    {
                        Some(s)
                    } else {
                        None
                    }
                }),
                _ => None,
            };
            if let Some(value) = const_str {
                return self.string_open_arg(value, expected_elem, is_var);
            }
        }
        let lval_opt = if is_var {
            self.check_arg_lvalue(unit, arg_id)
        } else if let ExprKind::Designator(d) = &ast_expr.kind {
            let is_scalar_const = d
                .clone()
                .into_qual_ident()
                .ok()
                .and_then(|q| self.lookup_qual_silent(&q))
                .is_some_and(|sym| {
                    matches!(
                        sym,
                        Sym::Const {
                            val: ConstVal::Int(_)
                                | ConstVal::Real(_)
                                | ConstVal::Char(_)
                                | ConstVal::Bool(_)
                                | ConstVal::Set(_)
                                | ConstVal::Nil,
                            ..
                        }
                    )
                });
            if is_scalar_const {
                None
            } else {
                self.check_lvalue(unit, d)
            }
        } else {
            None
        };
        if let Some(lv) = lval_opt {
            let lv_ty = self.types.resolve_opaque(lv.ty);
            match self.types.get(lv_ty).kind.clone() {
                M2TypeKind::OpenArray { dims, elem } => {
                    if !is_var && !is_c_foreign && matches!(lv.kind, TypedLValueKind::Deref(_)) {
                        self.error(
                            ErrorKind::Type,
                            lv.span,
                            "cannot pass dereferenced POINTER TO ARRAY OF T by value to a Modula-2 procedure",
                        );
                    }
                    let dim_lens = self.open_array_dims_of(&lv, dims);
                    if dims == expected_dims && self.types.same_type(elem, expected_elem) {
                        return TypedArg::OpenArray {
                            source: OpenArraySource::OpenParam(lv),
                            dims: dim_lens,
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    if expected_dims == 1
                        && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                    {
                        let et = self.types.get(self.types.resolve_opaque(elem));
                        let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                        let unit_size = self.types.get(expected_elem).size.max(1);
                        return TypedArg::OpenArray {
                            source: OpenArraySource::OpenParam(lv),
                            dims: alloc::vec![OpenDimLen::ByteHigh(Box::new(ByteHighInfo {
                                dims: dim_lens,
                                elem_stride,
                                unit_size,
                            }))],
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    self.error(
                        ErrorKind::Type,
                        lv.span,
                        "open array argument type mismatch",
                    );
                    return TypedArg::OpenArray {
                        source: OpenArraySource::OpenParam(lv),
                        dims: dim_lens,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                M2TypeKind::Array { .. } => {
                    let mut cur = lv_ty;
                    let mut dim_lens = Vec::new();
                    for _ in 0..expected_dims {
                        if let M2TypeKind::Array { len, elem, .. } = self.types.get(cur).kind {
                            dim_lens.push(OpenDimLen::Const(len.saturating_sub(1)));
                            cur = self.types.resolve_opaque(elem);
                        } else {
                            self.error(
                                ErrorKind::Type,
                                lv.span,
                                "array argument has fewer dimensions than open array parameter",
                            );
                            dim_lens.push(OpenDimLen::Const(0));
                            break;
                        }
                    }
                    if !self.types.same_type(cur, expected_elem) {
                        if expected_dims == 1
                            && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                        {
                            let unit_sz = self.types.get(expected_elem).size.max(1);
                            let count = (self.types.get(lv_ty).size / unit_sz).max(1);
                            dim_lens = alloc::vec![OpenDimLen::Const(count - 1)];
                        } else {
                            self.error(
                                ErrorKind::Type,
                                lv.span,
                                "array element type does not match open array parameter",
                            );
                        }
                    }
                    return TypedArg::OpenArray {
                        source: OpenArraySource::LValue(lv),
                        dims: dim_lens,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ => {
                    if expected_dims == 1
                        && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                    {
                        let unit_sz = self.types.get(expected_elem).size.max(1);
                        let count = (self.types.get(lv_ty).size / unit_sz).max(1);
                        return TypedArg::OpenArray {
                            source: OpenArraySource::LValue(lv),
                            dims: alloc::vec![OpenDimLen::Const(count - 1)],
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                    if expected_dims == 1
                        && self.types.base_type(expected_elem) == self.types.ty_char
                        && if is_var {
                            self.types.same_type(lv_ty, expected_elem)
                        } else {
                            self.types.base_type(lv_ty) == self.types.ty_char
                        }
                    {
                        return TypedArg::OpenArray {
                            source: OpenArraySource::LValue(lv),
                            dims: alloc::vec![OpenDimLen::Const(0)],
                            elem_ty: expected_elem,
                            is_var,
                        };
                    }
                }
            }
        } else if !is_var {
            let expr = self.check_expr(unit, arg_id, None);
            let mat_ty = self.types.materialize_lit(expr.ty);
            let expr = self.coerce(expr, mat_ty);
            let ety = self.types.resolve_opaque(expr.ty);
            if expected_dims == 1
                && (self.types.base_type(expected_elem) == self.types.ty_char
                    || exp_res == self.types.ty_byte
                    || exp_res == self.types.ty_word)
                && let TypedExprKind::String(value) = expr.kind
            {
                return self.string_open_arg(value, expected_elem, is_var);
            }
            match self.types.get(ety).kind.clone() {
                M2TypeKind::Array { .. } => {
                    let mut cur = ety;
                    let mut dim_lens = Vec::new();
                    for _ in 0..expected_dims {
                        if let M2TypeKind::Array { len, elem, .. } = self.types.get(cur).kind {
                            dim_lens.push(OpenDimLen::Const(len.saturating_sub(1)));
                            cur = self.types.resolve_opaque(elem);
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "array argument has fewer dimensions than open array parameter",
                            );
                            dim_lens.push(OpenDimLen::Const(0));
                            break;
                        }
                    }
                    if !self.types.same_type(cur, expected_elem) {
                        if expected_dims == 1
                            && (exp_res == self.types.ty_byte || exp_res == self.types.ty_word)
                        {
                            let unit_sz = self.types.get(expected_elem).size.max(1);
                            let count = (self.types.get(ety).size / unit_sz).max(1);
                            dim_lens = alloc::vec![OpenDimLen::Const(count - 1)];
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "array element type does not match open array parameter",
                            );
                        }
                    }
                    return TypedArg::OpenArray {
                        source: OpenArraySource::TempExpr(Box::new(expr)),
                        dims: dim_lens,
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ if expected_dims == 1
                    && (exp_res == self.types.ty_byte
                        || exp_res == self.types.ty_word
                        || (self.types.base_type(expected_elem) == self.types.ty_char
                            && self.types.base_type(ety) == self.types.ty_char)) =>
                {
                    let unit_sz = self.types.get(expected_elem).size.max(1);
                    let count = (self.types.get(ety).size / unit_sz).max(1);
                    return TypedArg::OpenArray {
                        source: OpenArraySource::TempExpr(Box::new(expr)),
                        dims: alloc::vec![OpenDimLen::Const(count - 1)],
                        elem_ty: expected_elem,
                        is_var,
                    };
                }
                _ => {}
            }
        }
        self.error(
            ErrorKind::Type,
            ast_expr.span,
            "argument is not compatible with ARRAY OF parameter",
        );
        TypedArg::OpenArray {
            source: OpenArraySource::StringLit(String::new()),
            dims: alloc::vec![OpenDimLen::Const(0); expected_dims as usize],
            elem_ty: expected_elem,
            is_var,
        }
    }

    fn open_array_dims_of(&self, lv: &TypedLValue, dims: u32) -> Vec<OpenDimLen> {
        match &lv.kind {
            TypedLValueKind::Param { id, .. } => (0..dims)
                .map(|d| OpenDimLen::ParamHigh { param: *id, dim: d })
                .collect(),
            TypedLValueKind::Upvalue {
                hops,
                owner,
                target: UpvalueTarget::Param { id, .. },
            } => (0..dims)
                .map(|d| OpenDimLen::UpvalueHigh {
                    hops: *hops,
                    owner: *owner,
                    param: *id,
                    dim: d,
                })
                .collect(),
            TypedLValueKind::OpenIndex { inner_dims, .. } => inner_dims.clone(),
            TypedLValueKind::Deref(_) => {
                alloc::vec![OpenDimLen::Const((i32::MAX - 1) as u64); dims as usize]
            }
            _ => alloc::vec![OpenDimLen::Const(0); dims as usize],
        }
    }

    fn check_arg_lvalue(&mut self, unit: &CompilationUnit, id: ExprId) -> Option<TypedLValue> {
        let expr = unit.expr(id);
        match &expr.kind {
            ExprKind::Designator(d) => self.check_lvalue(unit, d),
            ExprKind::Paren(_) => {
                self.error(
                    ErrorKind::Type,
                    expr.span,
                    "parenthesized expression is not a modifiable variable designator",
                );
                None
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    expr.span,
                    "expected a variable designator for VAR parameter",
                );
                None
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

    fn check_lvalue(&mut self, unit: &CompilationUnit, d: &Designator) -> Option<TypedLValue> {
        let line = Self::line_of(&unit.line_map, d.span);
        let mut sel_start = 0usize;
        let mut base_lv: Option<TypedLValue> = None;

        if let Some(ctx) = self.proc_stack.last() {
            for ws in ctx.with_scopes.iter().rev() {
                if let M2TypeKind::Record { fields } = &self.types.get(ws.rec_ty).kind
                    && let Some(f) = fields.iter().find(|f| f.name == d.base.name)
                {
                    let wb = TypedLValue {
                        kind: TypedLValueKind::WithBase(ws.base_local),
                        ty: ws.rec_ty,
                        line,
                        span: d.base.span,
                    };
                    base_lv = Some(TypedLValue {
                        kind: TypedLValueKind::Field {
                            base: Box::new(wb),
                            offset: f.offset,
                        },
                        ty: f.ty,
                        line,
                        span: d.base.span,
                    });
                    break;
                }
            }
        }

        if base_lv.is_none() {
            let mut sym = match self.lookup(&d.base.name) {
                Some(s) => s,
                None => {
                    self.error(
                        ErrorKind::Name,
                        d.base.span,
                        format!("undeclared identifier '{}'", d.base.name),
                    );
                    return None;
                }
            };
            while matches!(sym, Sym::Module(_) | Sym::SelfModule) {
                if let Some(Selector::Field(f)) = d.selectors.get(sel_start) {
                    sel_start += 1;
                    match sym {
                        Sym::Module(mid) => match self.modules[mid].items.get(&f.name) {
                            Some(next) => sym = next.clone(),
                            None => {
                                self.error(
                                    ErrorKind::Name,
                                    f.span,
                                    format!(
                                        "module '{}' does not export '{}'",
                                        self.modules[mid].name, f.name
                                    ),
                                );
                                return None;
                            }
                        },
                        Sym::SelfModule => match self.scopes.first().and_then(|s| s.get(&f.name)) {
                            Some(next) if !matches!(next, Sym::SelfModule) => sym = next.clone(),
                            _ => {
                                self.error(
                                    ErrorKind::Name,
                                    f.span,
                                    format!(
                                        "module '{}' does not declare '{}'",
                                        d.base.name, f.name
                                    ),
                                );
                                return None;
                            }
                        },
                        _ => unreachable!(),
                    }
                } else {
                    let mod_name = match sym {
                        Sym::Module(mid) => self.modules[mid].name.as_str(),
                        _ => d.base.name.as_str(),
                    };
                    self.error(
                        ErrorKind::Semantic,
                        d.span,
                        format!("module '{mod_name}' cannot be used as a variable"),
                    );
                    return None;
                }
            }
            if let Sym::Const { ref val, ty } = sym
                && let Some(Selector::Deref { span: deref_span }) = d.selectors.get(sel_start)
                && self.types.is_pointer(ty)
            {
                let deref_span = *deref_span;
                sel_start += 1;
                let ptr_expr = self.const_to_expr(val.clone(), ty, d.base.span, line);
                let target_ty = match self.types.get(self.types.resolve_opaque(ty)).kind {
                    M2TypeKind::Pointer { target } => target,
                    M2TypeKind::Address => self.types.ty_byte,
                    _ => self.types.ty_error,
                };
                base_lv = Some(TypedLValue {
                    kind: TypedLValueKind::Deref(Box::new(ptr_expr)),
                    ty: target_ty,
                    line,
                    span: d.base.span.merge(deref_span),
                });
            } else {
                base_lv = Some(self.sym_to_lvalue(sym, d.base.span, line)?);
            }
        }

        let mut lv = base_lv?;
        for sel in &d.selectors[sel_start..] {
            lv = self.apply_selector(unit, lv, sel, line)?;
        }
        Some(lv)
    }

    fn sym_to_lvalue(&mut self, sym: Sym, span: Span, line: u32) -> Option<TypedLValue> {
        match sym {
            Sym::Global { id, ty } => Some(TypedLValue {
                kind: TypedLValueKind::Global(id),
                ty,
                line,
                span,
            }),
            Sym::Local { proc, id, ty } => {
                let cur = self.proc_stack.last().map(|c| (c.id, c.depth));
                if let Some((cur_id, cur_depth)) = cur
                    && cur_id != proc
                {
                    let owner_depth = self.procs[proc.index()].depth;
                    self.mark_captured(cur_id, proc, UpvalueTarget::Local(id));
                    Some(TypedLValue {
                        kind: TypedLValueKind::Upvalue {
                            hops: cur_depth.saturating_sub(owner_depth),
                            owner: proc,
                            target: UpvalueTarget::Local(id),
                        },
                        ty,
                        line,
                        span,
                    })
                } else {
                    Some(TypedLValue {
                        kind: TypedLValueKind::Local(id),
                        ty,
                        line,
                        span,
                    })
                }
            }
            Sym::Param {
                proc,
                id,
                is_var,
                ty,
            } => {
                let cur = self.proc_stack.last().map(|c| (c.id, c.depth));
                if let Some((cur_id, cur_depth)) = cur
                    && cur_id != proc
                {
                    let owner_depth = self.procs[proc.index()].depth;
                    self.mark_captured(cur_id, proc, UpvalueTarget::Param { id, is_var });
                    Some(TypedLValue {
                        kind: TypedLValueKind::Upvalue {
                            hops: cur_depth.saturating_sub(owner_depth),
                            owner: proc,
                            target: UpvalueTarget::Param { id, is_var },
                        },
                        ty,
                        line,
                        span,
                    })
                } else {
                    Some(TypedLValue {
                        kind: TypedLValueKind::Param { id, is_var },
                        ty,
                        line,
                        span,
                    })
                }
            }
            _ => {
                self.error(ErrorKind::Type, span, "identifier is not a variable");
                None
            }
        }
    }

    fn mark_captured(&mut self, from: ProcId, owner: ProcId, target: UpvalueTarget) {
        match target {
            UpvalueTarget::Local(lid) => {
                self.procs[owner.index()].locals[lid.index()].captured = true;
            }
            UpvalueTarget::Param { id, .. } => {
                self.procs[owner.index()].params[id.index()].captured = true;
            }
        }
        self.procs[owner.index()].has_capture_frame = true;
        let mut cur = Some(from);
        while let Some(pid) = cur {
            if pid == owner {
                break;
            }
            self.procs[pid.index()].needs_static_link = true;
            if let Some(parent) = self.procs[pid.index()].parent {
                self.procs[parent.index()].has_capture_frame = true;
                cur = Some(parent);
            } else {
                break;
            }
        }
    }

    fn propagate_static_links(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            let n = self.procs.len();
            for i in 0..n {
                let mut callees = Vec::new();
                collect_direct_callees_stmts(&self.procs[i].body, &mut callees);
                if let Some(ex) = &self.procs[i].except_body {
                    collect_direct_callees_stmts(ex, &mut callees);
                }
                let cur_depth = self.procs[i].depth;
                for target in callees {
                    if !self.procs[target.index()].needs_static_link {
                        continue;
                    }
                    let t_depth = self.procs[target.index()].depth;
                    if t_depth == cur_depth + 1 {
                        if !self.procs[i].has_capture_frame {
                            self.procs[i].has_capture_frame = true;
                            changed = true;
                        }
                    } else if t_depth > 0 && t_depth <= cur_depth {
                        let hops = cur_depth - t_depth + 1;
                        let mut cur_id = i;
                        for _ in 0..hops {
                            if !self.procs[cur_id].needs_static_link {
                                self.procs[cur_id].needs_static_link = true;
                                changed = true;
                            }
                            if let Some(parent) = self.procs[cur_id].parent {
                                if !self.procs[parent.index()].has_capture_frame {
                                    self.procs[parent.index()].has_capture_frame = true;
                                    changed = true;
                                }
                                cur_id = parent.index();
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    fn apply_selector(
        &mut self,
        unit: &CompilationUnit,
        mut lv: TypedLValue,
        sel: &Selector,
        line: u32,
    ) -> Option<TypedLValue> {
        match sel {
            Selector::Field(f) => {
                let rec_ty = self.types.resolve_opaque(lv.ty);
                if let M2TypeKind::Record { fields } = &self.types.get(rec_ty).kind
                    && let Some(rf) = fields.iter().find(|rf| rf.name == f.name)
                {
                    let span = lv.span.merge(f.span);
                    return Some(TypedLValue {
                        kind: TypedLValueKind::Field {
                            base: Box::new(lv),
                            offset: rf.offset,
                        },
                        ty: rf.ty,
                        line,
                        span,
                    });
                }
                self.error(
                    ErrorKind::Name,
                    f.span,
                    format!("record has no field '{}'", f.name),
                );
                None
            }
            Selector::Index { indices, span } => {
                for &idx_expr in indices {
                    let cur_ty = self.types.resolve_opaque(lv.ty);
                    match self.types.get(cur_ty).kind.clone() {
                        M2TypeKind::Array {
                            index,
                            low,
                            len,
                            elem,
                            elem_stride,
                        } => {
                            let idx = self.check_expr(unit, idx_expr, Some(index));
                            let idx = if self.types.base_type(index) == self.types.ty_char {
                                self.coerce(idx, self.types.ty_char)
                            } else {
                                if !self.types.is_assignable(index, idx.ty) {
                                    self.error(
                                        ErrorKind::Type,
                                        idx.span,
                                        "array index expression is not compatible with index type",
                                    );
                                }
                                idx
                            };
                            let idx = if idx.ty == self.types.ty_longint {
                                idx
                            } else {
                                TypedExpr {
                                    line: idx.line,
                                    span: idx.span,
                                    ty: self.types.ty_longint,
                                    kind: TypedExprKind::Convert {
                                        from: idx.ty,
                                        to: self.types.ty_longint,
                                        expr: Box::new(idx),
                                    },
                                }
                            };
                            let new_span = lv.span.merge(*span);
                            lv = TypedLValue {
                                kind: TypedLValueKind::Index {
                                    base: Box::new(lv),
                                    index: Box::new(idx),
                                    low,
                                    len,
                                    elem_stride,
                                },
                                ty: elem,
                                line,
                                span: new_span,
                            };
                        }
                        M2TypeKind::OpenArray { dims, elem } => {
                            let idx = self.check_expr(unit, idx_expr, None);
                            let idx = self.coerce(idx, self.types.ty_longint);
                            let all_dims = self.open_array_dims_of(&lv, dims);
                            let bound = all_dims.first().cloned().unwrap_or(OpenDimLen::Const(0));
                            let inner_dims = if all_dims.len() > 1 {
                                all_dims[1..].to_vec()
                            } else {
                                Vec::new()
                            };
                            let esz = self.types.get(elem).size;
                            let eal = self.types.get(elem).align.max(1);
                            let elem_stride = esz.next_multiple_of(eal);
                            let res_ty = if dims > 1 {
                                let pw = self.types.ptr_width;
                                self.types.add(
                                    M2TypeKind::OpenArray {
                                        dims: dims - 1,
                                        elem,
                                    },
                                    pw,
                                    pw,
                                )
                            } else {
                                elem
                            };
                            let new_span = lv.span.merge(*span);
                            lv = TypedLValue {
                                kind: TypedLValueKind::OpenIndex {
                                    base: Box::new(lv),
                                    index: Box::new(idx),
                                    elem_stride,
                                    bound,
                                    inner_dims,
                                },
                                ty: res_ty,
                                line,
                                span: new_span,
                            };
                        }
                        _ => {
                            self.error(ErrorKind::Type, *span, "cannot index non-array type");
                            return None;
                        }
                    }
                }
                Some(lv)
            }
            Selector::Deref { span } => {
                let ptr_ty = self.types.resolve_opaque(lv.ty);
                let target_opt = match self.types.get(ptr_ty).kind {
                    M2TypeKind::Pointer { target } => Some(target),
                    M2TypeKind::Address => Some(self.types.ty_byte),
                    _ => None,
                };
                if let Some(target) = target_opt {
                    let new_span = lv.span.merge(*span);
                    let ptr_expr = TypedExpr {
                        line: lv.line,
                        span: lv.span,
                        ty: lv.ty,
                        kind: TypedExprKind::Load(Box::new(lv)),
                    };
                    Some(TypedLValue {
                        kind: TypedLValueKind::Deref(Box::new(ptr_expr)),
                        ty: target,
                        line,
                        span: new_span,
                    })
                } else {
                    self.error(
                        ErrorKind::Type,
                        *span,
                        "cannot dereference non-pointer type",
                    );
                    None
                }
            }
        }
    }

    fn check_expr(
        &mut self,
        unit: &CompilationUnit,
        id: ExprId,
        expected: Option<M2TypeId>,
    ) -> TypedExpr {
        let expr = unit.expr(id);
        let line = Self::line_of(&unit.line_map, expr.span);
        let err_expr = |ty: M2TypeId| TypedExpr {
            kind: TypedExprKind::Int(0),
            ty,
            line,
            span: expr.span,
        };
        match &expr.kind {
            ExprKind::Int { value, .. } => match i128::try_from(*value) {
                Ok(v) => TypedExpr {
                    kind: TypedExprKind::Int(v),
                    ty: self.types.ty_int_lit,
                    line,
                    span: expr.span,
                },
                Err(_) => {
                    self.error(
                        ErrorKind::Semantic,
                        expr.span,
                        "integer literal out of range",
                    );
                    err_expr(self.types.ty_error)
                }
            },
            ExprKind::Real(v) => TypedExpr {
                kind: TypedExprKind::Real(*v),
                ty: self.types.ty_real_lit,
                line,
                span: expr.span,
            },
            ExprKind::Char(c) => TypedExpr {
                kind: TypedExprKind::Char(*c),
                ty: self.types.ty_char,
                line,
                span: expr.span,
            },
            ExprKind::String { value, .. } => {
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: value.len() as u64,
                    },
                    value.len() as u64 + 1,
                    1,
                );
                TypedExpr {
                    kind: TypedExprKind::String(value.clone()),
                    ty,
                    line,
                    span: expr.span,
                }
            }
            ExprKind::Paren(inner) => self.check_expr(unit, *inner, expected),
            ExprKind::Designator(d) => self.check_designator_expr(unit, d, line),
            ExprKind::Call { callee, args } => {
                self.check_call_expr(unit, callee, args, expected, expr.span, line)
            }
            ExprKind::Constructor { ty, elements } => {
                self.check_constructor_expr(unit, ty.as_ref(), elements, expected, expr.span, line)
            }
            ExprKind::OpenArrayCtor { elem_ty, elements } => {
                let arr_ty =
                    self.synthesize_open_array_ctor_type(unit, elem_ty, elements, expr.span);
                self.check_constructor_expr(unit, None, elements, Some(arr_ty), expr.span, line)
            }
            ExprKind::Unary { op, operand } => {
                let inner = self.check_expr(unit, *operand, expected);
                match op {
                    UnaryOp::Plus => {
                        if !self.types.is_integer(inner.ty)
                            && !self.types.is_real(inner.ty)
                            && !self.types.is_complex(inner.ty)
                        {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "unary '+' requires numeric operand",
                            );
                        }
                        inner
                    }
                    UnaryOp::Minus => {
                        if self.types.is_integer(inner.ty) {
                            if let TypedExprKind::Int(n) = inner.kind {
                                return match n.checked_neg() {
                                    Some(neg) => TypedExpr {
                                        kind: TypedExprKind::Int(neg),
                                        ty: inner.ty,
                                        line,
                                        span: expr.span,
                                    },
                                    None => {
                                        self.error(
                                            ErrorKind::Semantic,
                                            expr.span,
                                            "integer overflow in negation",
                                        );
                                        err_expr(self.types.ty_error)
                                    }
                                };
                            }
                            let ty = self.types.materialize_lit(inner.ty);
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::IntNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_real(inner.ty) {
                            if let TypedExprKind::Real(r) = inner.kind {
                                return TypedExpr {
                                    kind: TypedExprKind::Real(-r),
                                    ty: inner.ty,
                                    line,
                                    span: expr.span,
                                };
                            }
                            let ty = self.types.materialize_lit(inner.ty);
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::RealNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_complex(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::ComplexNeg,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_set(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::SetComplement,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "unary '-' requires numeric operand",
                            );
                            err_expr(self.types.ty_error)
                        }
                    }
                    UnaryOp::Not => {
                        if !self.types.is_boolean(inner.ty) && inner.ty != self.types.ty_error {
                            self.error(ErrorKind::Type, expr.span, "NOT requires BOOLEAN operand");
                        }
                        TypedExpr {
                            kind: TypedExprKind::Unary {
                                op: TypedUnaryOp::BoolNot,
                                operand: Box::new(inner),
                            },
                            ty: self.types.ty_boolean,
                            line,
                            span: expr.span,
                        }
                    }
                    UnaryOp::BitNot => {
                        if self.types.is_integer(inner.ty) {
                            let ty = self.types.materialize_lit(inner.ty);
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::BitNot,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else if self.types.is_set(inner.ty) {
                            let ty = inner.ty;
                            TypedExpr {
                                kind: TypedExprKind::Unary {
                                    op: TypedUnaryOp::SetComplement,
                                    operand: Box::new(inner),
                                },
                                ty,
                                line,
                                span: expr.span,
                            }
                        } else {
                            self.error(
                                ErrorKind::Type,
                                expr.span,
                                "BNOT requires integer or SET operand",
                            );
                            err_expr(self.types.ty_error)
                        }
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                self.check_binary_expr(unit, *op, *lhs, *rhs, expected, expr.span, line)
            }
        }
    }

    fn check_designator_expr(
        &mut self,
        unit: &CompilationUnit,
        d: &Designator,
        line: u32,
    ) -> TypedExpr {
        let in_with = self.proc_stack.last().is_some_and(|ctx| {
            ctx.with_scopes.iter().any(|ws| {
                matches!(&self.types.get(ws.rec_ty).kind, M2TypeKind::Record { fields } if fields.iter().any(|f| f.name == d.base.name))
            })
        });
        if !in_with {
            if let Ok(q) = d.clone().into_qual_ident() {
                if let Some(sym) = self.lookup_qual_silent(&q) {
                    match sym {
                        Sym::Const { val, ty } => {
                            return self.const_to_expr(val, ty, d.span, line);
                        }
                        Sym::Proc(pid) => {
                            let (is_local, sig) = {
                                let p = &self.procs[pid.index()];
                                (
                                    p.depth > 0,
                                    ProcSig {
                                        params: p
                                            .params
                                            .iter()
                                            .map(|pv| ParamSig {
                                                is_var: pv.is_var,
                                                allow_nil: pv.allow_nil,
                                                ty: pv.ty,
                                            })
                                            .collect(),
                                        return_type: p.return_type,
                                        optional_result: false,
                                    },
                                )
                            };
                            if is_local {
                                self.error(
                                    ErrorKind::Semantic,
                                    d.span,
                                    "local procedure cannot be used as a procedure value",
                                );
                            }
                            let pw = self.types.ptr_width;
                            let pty = self.types.add(M2TypeKind::Procedure(sig), pw, pw);
                            return TypedExpr {
                                kind: TypedExprKind::ProcAddr(pid),
                                ty: pty,
                                line,
                                span: d.span,
                            };
                        }
                        _ => {}
                    }
                } else if let Some((val, ty)) = self.lookup_magic_const(unit, &q, d.span) {
                    return self.const_to_expr(val, ty, d.span, line);
                }
            }
            // Check for selectors applied to a CONST aggregate or CONST string
            // (e.g. `arrConst[i]`, `recConst.field`, `Mod.arrConst[i]`).
            if !d.selectors.is_empty()
                && let Some(mut sym) = self.lookup(&d.base.name)
            {
                let mut sel_start = 0usize;
                while matches!(sym, Sym::Module(_) | Sym::SelfModule) {
                    if let Some(Selector::Field(f)) = d.selectors.get(sel_start) {
                        let next_opt = match sym {
                            Sym::Module(mid) => self.modules[mid].items.get(&f.name).cloned(),
                            Sym::SelfModule => self
                                .scopes
                                .first()
                                .and_then(|s| s.get(&f.name))
                                .filter(|s| !matches!(s, Sym::SelfModule))
                                .cloned(),
                            _ => None,
                        };
                        if let Some(next) = next_opt {
                            sel_start += 1;
                            sym = next;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
                if let Sym::Const { val, ty } = sym
                    && sel_start < d.selectors.len()
                {
                    let base_lv = match val {
                        ConstVal::Aggregate(bytes) => Some(TypedLValue {
                            kind: TypedLValueKind::ConstData(bytes),
                            ty,
                            line,
                            span: d.base.span,
                        }),
                        ConstVal::String(s) => {
                            let mut bytes = s.into_bytes();
                            let len = bytes.len().max(1) as u64;
                            if bytes.is_empty() {
                                bytes.push(0);
                            }
                            let arr_ty = self.types.add(
                                M2TypeKind::Array {
                                    index: self.types.ty_cardinal,
                                    low: 0,
                                    len,
                                    elem: self.types.ty_char,
                                    elem_stride: 1,
                                },
                                len,
                                1,
                            );
                            Some(TypedLValue {
                                kind: TypedLValueKind::ConstData(bytes),
                                ty: arr_ty,
                                line,
                                span: d.base.span,
                            })
                        }
                        _ => None,
                    };
                    if let Some(mut lv) = base_lv {
                        for sel in &d.selectors[sel_start..] {
                            match self.apply_selector(unit, lv, sel, line) {
                                Some(next) => lv = next,
                                None => {
                                    return TypedExpr {
                                        kind: TypedExprKind::Int(0),
                                        ty: self.types.ty_error,
                                        line,
                                        span: d.span,
                                    };
                                }
                            }
                        }
                        return TypedExpr {
                            ty: lv.ty,
                            line: lv.line,
                            span: lv.span,
                            kind: TypedExprKind::Load(Box::new(lv)),
                        };
                    }
                }
            }
        }
        match self.check_lvalue(unit, d) {
            Some(lv) => TypedExpr {
                ty: lv.ty,
                line: lv.line,
                span: lv.span,
                kind: TypedExprKind::Load(Box::new(lv)),
            },
            None => TypedExpr {
                kind: TypedExprKind::Int(0),
                ty: self.types.ty_error,
                line,
                span: d.span,
            },
        }
    }

    fn lookup_qual_silent(&self, q: &QualIdent) -> Option<Sym> {
        let mut cur = self.lookup(&q.parts[0].name)?;
        for part in &q.parts[1..] {
            match cur {
                Sym::Module(mid) => cur = self.modules[mid].items.get(&part.name)?.clone(),
                Sym::SelfModule => {
                    let next = self.scopes.first()?.get(&part.name)?;
                    if matches!(next, Sym::SelfModule) {
                        return None;
                    }
                    cur = next.clone();
                }
                _ => return None,
            }
        }
        Some(cur)
    }

    fn lookup_magic_const(
        &mut self,
        unit: &CompilationUnit,
        q: &QualIdent,
        span: Span,
    ) -> Option<(ConstVal, M2TypeId)> {
        if q.parts.len() != 1 {
            return None;
        }
        match q.parts[0].name.as_str() {
            "__LINE__" => {
                let lc = unit.line_map.line_col_bytes(span.start);
                Some((ConstVal::Int(lc.line as i128), self.types.ty_cardinal))
            }
            "__COLUMN__" => {
                let lc = unit.line_map.line_col_bytes(span.start);
                Some((ConstVal::Int(lc.col as i128), self.types.ty_cardinal))
            }
            "__FILE__" => {
                let name = match &unit.kind {
                    UnitKind::Program(m) | UnitKind::Implementation(m) => m.name.name.clone(),
                    UnitKind::Definition(d) => d.name.name.clone(),
                };
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: name.len() as u64,
                    },
                    name.len() as u64 + 1,
                    1,
                );
                Some((ConstVal::String(name), ty))
            }
            "__FUNCTION__" => {
                let name = self
                    .proc_stack
                    .last()
                    .map(|p| self.procs[p.id.index()].name.clone())
                    .or_else(|| self.prefix_stack.last().cloned())
                    .unwrap_or_default();
                let ty = self.types.add(
                    M2TypeKind::StringLit {
                        len: name.len() as u64,
                    },
                    name.len() as u64 + 1,
                    1,
                );
                Some((ConstVal::String(name), ty))
            }
            _ => None,
        }
    }

    fn const_to_expr(&self, val: ConstVal, ty: M2TypeId, span: Span, line: u32) -> TypedExpr {
        let kind = match val {
            ConstVal::Int(n) => TypedExprKind::Int(n),
            ConstVal::Real(r) => TypedExprKind::Real(r),
            ConstVal::Complex(re, im) => {
                if ty == self.types.ty_complex_lit {
                    return TypedExpr {
                        kind: TypedExprKind::ComplexCtor {
                            re: Box::new(TypedExpr {
                                kind: TypedExprKind::Real(re),
                                ty: self.types.ty_real_lit,
                                line,
                                span,
                            }),
                            im: Box::new(TypedExpr {
                                kind: TypedExprKind::Real(im),
                                ty: self.types.ty_real_lit,
                                line,
                                span,
                            }),
                        },
                        ty,
                        line,
                        span,
                    };
                }
                let mut bytes = Vec::new();
                match self.types.complex_width(ty) {
                    Some(RealWidth::F32) => {
                        bytes.extend_from_slice(&(re as f32).to_le_bytes());
                        bytes.extend_from_slice(&(im as f32).to_le_bytes());
                    }
                    _ => {
                        bytes.extend_from_slice(&re.to_le_bytes());
                        bytes.extend_from_slice(&im.to_le_bytes());
                    }
                }
                TypedExprKind::ConstAggregate(bytes)
            }
            ConstVal::Char(c) => TypedExprKind::Char(c),
            ConstVal::Bool(b) => TypedExprKind::Bool(b),
            ConstVal::Set(bits) => TypedExprKind::Int(bits as i128),
            ConstVal::WideSet(words) => {
                let mut bytes = Vec::with_capacity(words.len() * 8);
                for w in words {
                    bytes.extend_from_slice(&w.to_le_bytes());
                }
                TypedExprKind::ConstAggregate(bytes)
            }
            ConstVal::String(s) => TypedExprKind::String(s),
            ConstVal::Nil => TypedExprKind::Nil,
            ConstVal::Aggregate(bytes) => TypedExprKind::ConstAggregate(bytes),
        };
        TypedExpr {
            kind,
            ty,
            line,
            span,
        }
    }

    fn check_call_expr(
        &mut self,
        unit: &CompilationUnit,
        callee: &Designator,
        args: &[ExprId],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if let Ok(q) = callee.clone().into_qual_ident() {
            match self.lookup_qual_silent(&q) {
                Some(Sym::Builtin(b)) => {
                    return self.check_builtin_expr(unit, b, args, expected, span, line);
                }
                Some(Sym::Type(to)) if args.len() == 1 => {
                    // PIM type-transfer function `T(x)`.
                    let e = self.check_expr(unit, args[0], None);
                    let from = self.types.materialize_lit(e.ty);
                    let e = self.coerce(e, from);
                    let to_res = self.types.resolve_opaque(to);
                    let from_res = self.types.resolve_opaque(from);
                    let same_size = self.types.get(to_res).size == self.types.get(from_res).size;
                    let structured =
                        self.types.is_structured(to_res) || self.types.is_structured(from_res);
                    let chars = self.types.base_type(from) == self.types.ty_char;
                    if structured && !same_size && !chars {
                        self.error(
                            ErrorKind::Type,
                            span,
                            "a type transfer to or from an array or record needs equal sizes",
                        );
                        return TypedExpr {
                            kind: TypedExprKind::Int(0),
                            ty: to,
                            line,
                            span,
                        };
                    }
                    let kind = if same_size
                        && (self.types.is_set(to_res)
                            || self.types.is_set(from_res)
                            || self.types.is_pointer(to_res)
                            || self.types.is_pointer(from_res)
                            || (structured && !chars))
                    {
                        TypedExprKind::BitCast {
                            expr: Box::new(e),
                            from,
                            to,
                        }
                    } else {
                        TypedExprKind::Convert {
                            expr: Box::new(e),
                            from,
                            to,
                        }
                    };
                    return TypedExpr {
                        kind,
                        ty: to,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        }
        let Some((call_target, sig)) = self.resolve_callee(unit, callee) else {
            return TypedExpr {
                kind: TypedExprKind::Int(0),
                ty: self.types.ty_error,
                line,
                span,
            };
        };
        let ret = match sig.return_type {
            Some(rt) => rt,
            None => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "proper procedure does not return a value",
                );
                self.types.ty_error
            }
        };
        let is_c_foreign = matches!(call_target, Callee::Foreign { c_abi: true, .. });
        let is_variadic = matches!(
            call_target,
            Callee::Foreign {
                is_variadic: true,
                ..
            }
        );
        let targs = self.check_call_args(unit, &sig.params, is_variadic, is_c_foreign, args, span);
        TypedExpr {
            kind: TypedExprKind::Call {
                callee: call_target,
                args: targs,
            },
            ty: ret,
            line,
            span,
        }
    }

    fn check_builtin_expr(
        &mut self,
        unit: &CompilationUnit,
        b: Builtin,
        args: &[ExprId],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let err = |ty: M2TypeId| TypedExpr {
            kind: TypedExprKind::Int(0),
            ty,
            line,
            span,
        };
        let call = BuiltinCall {
            unit,
            b,
            args,
            expected,
            span,
            line,
        };
        match b {
            Builtin::Abs => self.check_builtin_abs(call),
            Builtin::Cmplx => self.check_builtin_cmplx(call),
            Builtin::Re | Builtin::Im => self.check_builtin_re_im(call),
            Builtin::Cap => self.check_builtin_cap(call),
            Builtin::Chr => self.check_builtin_chr(call),
            Builtin::Ord => self.check_builtin_ord(call),
            Builtin::Odd => self.check_builtin_odd(call),
            Builtin::Min | Builtin::Max => self.check_builtin_min_max(call),
            Builtin::Size | Builtin::SysTSize | Builtin::SysTBitSize => {
                self.check_builtin_size(call)
            }
            Builtin::High => self.check_builtin_high(call),
            Builtin::Trunc | Builtin::Int => self.check_builtin_trunc_int(call),
            Builtin::Float | Builtin::LFloat => self.check_builtin_float(call),
            Builtin::Val => self.check_builtin_val(call),
            Builtin::Len => self.check_builtin_len(call),
            Builtin::Length => self.check_builtin_length(call),
            Builtin::SysAdr => self.check_builtin_adr(call),
            Builtin::SysCast => self.check_builtin_cast(call),
            Builtin::SysAddAdr | Builtin::SysSubAdr => self.check_builtin_add_sub_adr(call),
            Builtin::SysDifAdr => self.check_builtin_dif_adr(call),
            Builtin::SysMakeAdr => self.check_builtin_make_adr(call),
            Builtin::SysRotate | Builtin::SysShift => self.check_builtin_rotate_shift(call),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "proper procedure builtin cannot be used in an expression",
                );
                err(self.types.ty_error)
            }
        }
    }

    fn check_builtin_abs(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ABS expects 1 argument");
            return err(self.types.ty_error);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        if let Some(rw) = self.types.complex_width(e.ty) {
            let rty = match rw {
                RealWidth::F32 => self.types.ty_real,
                RealWidth::F64 => self.types.ty_longreal,
            };
            return TypedExpr {
                kind: TypedExprKind::Abs(Box::new(e)),
                ty: rty,
                line,
                span,
            };
        }
        let ty = self.types.materialize_lit(e.ty);
        let e = self.coerce(e, ty);
        TypedExpr {
            kind: TypedExprKind::Abs(Box::new(e)),
            ty,
            line,
            span,
        }
    }

    fn check_builtin_cmplx(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            expected,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        let (cty, comp_ty, re_arg, im_arg) = if args.len() == 2 {
            let exp_concrete =
                expected.and_then(
                    |t| match self.types.get(self.types.resolve_opaque(t)).kind {
                        M2TypeKind::Complex(w) => Some(w),
                        _ => None,
                    },
                );
            let hint = exp_concrete.map(|w| match w {
                RealWidth::F32 => self.types.ty_real,
                RealWidth::F64 => self.types.ty_longreal,
            });
            let re0 = self.check_expr(unit, args[0], hint);
            let im0 = self.check_expr(unit, args[1], hint);
            let r_lit = matches!(
                self.types.get(re0.ty).kind,
                M2TypeKind::IntLit | M2TypeKind::RealLit
            );
            let i_lit = matches!(
                self.types.get(im0.ty).kind,
                M2TypeKind::IntLit | M2TypeKind::RealLit
            );
            if exp_concrete.is_none() && r_lit && i_lit {
                return TypedExpr {
                    kind: TypedExprKind::ComplexCtor {
                        re: Box::new(re0),
                        im: Box::new(im0),
                    },
                    ty: self.types.ty_complex_lit,
                    line,
                    span,
                };
            }
            let w = if let Some(w) = exp_concrete {
                w
            } else if self.types.real_width(re0.ty) == Some(RealWidth::F32)
                || self.types.real_width(im0.ty) == Some(RealWidth::F32)
            {
                RealWidth::F32
            } else {
                RealWidth::F64
            };
            let (cty, comp_ty) = match w {
                RealWidth::F32 => (self.types.ty_complex, self.types.ty_real),
                RealWidth::F64 => (self.types.ty_longcomplex, self.types.ty_longreal),
            };
            let re = self.coerce(re0, comp_ty);
            let im = self.coerce(im0, comp_ty);
            return TypedExpr {
                kind: TypedExprKind::ComplexCtor {
                    re: Box::new(re),
                    im: Box::new(im),
                },
                ty: cty,
                line,
                span,
            };
        } else if args.len() == 3 {
            let cty = self.resolve_type_arg(unit, args[0]);
            let comp_ty = match self.types.complex_width(cty) {
                Some(RealWidth::F32) => self.types.ty_real,
                Some(RealWidth::F64) => self.types.ty_longreal,
                None => {
                    self.error(
                        ErrorKind::Type,
                        unit.expr(args[0]).span,
                        "first argument of CMPLX must be COMPLEX or LONGCOMPLEX",
                    );
                    return err(self.types.ty_error);
                }
            };
            (cty, comp_ty, args[1], args[2])
        } else {
            self.error(ErrorKind::Semantic, span, "CMPLX expects 2 or 3 arguments");
            return err(self.types.ty_error);
        };
        let re = self.check_expr(unit, re_arg, Some(comp_ty));
        let re = self.coerce(re, comp_ty);
        let im = self.check_expr(unit, im_arg, Some(comp_ty));
        let im = self.coerce(im, comp_ty);
        TypedExpr {
            kind: TypedExprKind::ComplexCtor {
                re: Box::new(re),
                im: Box::new(im),
            },
            ty: cty,
            line,
            span,
        }
    }

    fn check_builtin_re_im(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "RE/IM expects 1 argument");
            return err(self.types.ty_error);
        }
        let e = self.check_expr(unit, args[0], None);
        let rty = match self.types.complex_width(e.ty) {
            Some(RealWidth::F32) => self.types.ty_real,
            Some(RealWidth::F64) => self.types.ty_longreal,
            None => {
                self.error(ErrorKind::Type, e.span, "RE/IM expects complex operand");
                return err(self.types.ty_error);
            }
        };
        let kind = if b == Builtin::Re {
            TypedExprKind::ComplexRe(Box::new(e))
        } else {
            TypedExprKind::ComplexIm(Box::new(e))
        };
        TypedExpr {
            kind,
            ty: rty,
            line,
            span,
        }
    }

    fn check_builtin_cap(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "CAP expects 1 argument");
            return err(self.types.ty_char);
        }
        let e = self.check_operand(unit, b, 0, args[0], Some(self.types.ty_char));
        let e = self.coerce(e, self.types.ty_char);
        TypedExpr {
            kind: TypedExprKind::Cap(Box::new(e)),
            ty: self.types.ty_char,
            line,
            span,
        }
    }

    fn check_builtin_chr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "CHR expects 1 argument");
            return err(self.types.ty_char);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_char,
            },
            ty: self.types.ty_char,
            line,
            span,
        }
    }

    fn check_builtin_ord(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ORD expects 1 argument");
            return err(self.types.ty_cardinal);
        }
        let mut e = self.check_operand(unit, b, 0, args[0], None);
        if let M2TypeKind::StringLit { len: 1 } = self.types.get(e.ty).kind {
            e = self.coerce(e, self.types.ty_char);
        }
        let from = e.ty;
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_cardinal,
            },
            ty: self.types.ty_cardinal,
            line,
            span,
        }
    }

    fn check_builtin_odd(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "ODD expects 1 argument");
            return err(self.types.ty_boolean);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        TypedExpr {
            kind: TypedExprKind::Odd(Box::new(e)),
            ty: self.types.ty_boolean,
            line,
            span,
        }
    }

    fn check_builtin_min_max(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "MIN/MAX expects 1 argument");
            return err(self.types.ty_error);
        }
        let tid = self.resolve_type_or_var_type(unit, args[0]);
        let (v, ty) = self.eval_min_max(tid, b == Builtin::Max, span);
        self.const_to_expr(v, ty, span, line)
    }

    fn check_builtin_size(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SIZE/TSIZE/TBITSIZE expects 1 argument",
            );
            return err(self.types.ty_cardinal);
        }
        if b == Builtin::Size
            && let ExprKind::Designator(d) = &unit.expr(args[0]).kind
            && d.clone()
                .into_qual_ident()
                .ok()
                .and_then(|q| self.lookup_qual_silent(&q))
                .is_none_or(|sym| !matches!(sym, Sym::Type(_) | Sym::Const { .. }))
            && let Some(lv) = self.check_lvalue(unit, d)
        {
            let lv_ty = self.types.resolve_opaque(lv.ty);
            if let M2TypeKind::OpenArray { dims, elem } = self.types.get(lv_ty).kind {
                let dim_lens = self.open_array_dims_of(&lv, dims);
                let et = self.types.get(self.types.resolve_opaque(elem));
                let elem_stride = et.size.next_multiple_of(et.align.max(1)).max(1);
                let mut acc = TypedExpr {
                    kind: TypedExprKind::Int(elem_stride as i128),
                    ty: self.types.ty_cardinal,
                    line,
                    span,
                };
                for dim in dim_lens {
                    let hi = TypedExpr {
                        kind: TypedExprKind::OpenHigh(dim),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    let one = TypedExpr {
                        kind: TypedExprKind::Int(1),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    let len_e = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: TypedBinaryOp::IntAdd,
                            lhs: Box::new(hi),
                            rhs: Box::new(one),
                        },
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    acc = TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: TypedBinaryOp::IntMul,
                            lhs: Box::new(acc),
                            rhs: Box::new(len_e),
                        },
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                return acc;
            }
        }
        let tid = self.resolve_type_or_var_type(unit, args[0]);
        let sz = self.types.get(tid).size;
        let val = if b == Builtin::SysTBitSize {
            sz * 8
        } else {
            sz
        };
        TypedExpr {
            kind: TypedExprKind::Int(val as i128),
            ty: self.types.ty_cardinal,
            line,
            span,
        }
    }

    fn check_builtin_high(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "HIGH expects 1 array argument");
            return err(self.types.ty_cardinal);
        }
        let is_const_root = if let ExprKind::Designator(d) = &unit.expr(args[0]).kind {
            let mut sym = self.lookup(&d.base.name);
            let mut sel_idx = 0usize;
            while let Some(Sym::Module(mid)) = sym {
                if let Some(Selector::Field(f)) = d.selectors.get(sel_idx) {
                    sym = self.modules[mid].items.get(&f.name).cloned();
                    sel_idx += 1;
                } else {
                    break;
                }
            }
            matches!(sym, Some(Sym::Const { .. }))
        } else {
            true
        };
        if is_const_root {
            let e = self.check_expr(unit, args[0], None);
            let ety = self.types.resolve_opaque(e.ty);
            match self.types.get(ety).kind {
                M2TypeKind::Array { len, .. } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len.saturating_sub(1) as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                // A string constant carries the nul GNU Modula-2 appends.
                M2TypeKind::StringLit { len } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        } else if let Some(lv) = self.check_arg_lvalue(unit, args[0]) {
            let lv_ty = self.types.resolve_opaque(lv.ty);
            match self.types.get(lv_ty).kind {
                M2TypeKind::Array { len, .. } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(len.saturating_sub(1) as i128),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                M2TypeKind::OpenArray { dims, .. } => {
                    let dim_lens = self.open_array_dims_of(&lv, dims);
                    return TypedExpr {
                        kind: TypedExprKind::OpenHigh(dim_lens[0].clone()),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                _ => {}
            }
        }
        self.error(ErrorKind::Type, span, "HIGH requires an array designator");
        err(self.types.ty_cardinal)
    }

    fn check_builtin_trunc_int(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "TRUNC/INT expects 1 argument");
            return err(self.types.ty_integer);
        }
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = self.types.materialize_lit(e.ty);
        let e = self.coerce(e, from);
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_integer,
            },
            ty: self.types.ty_integer,
            line,
            span,
        }
    }

    fn check_builtin_float(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "FLOAT/LFLOAT expects 1 argument");
            return err(self.types.ty_real);
        }
        let to = if b == Builtin::Float {
            self.types.ty_real
        } else {
            self.types.ty_longreal
        };
        let e = self.check_operand(unit, b, 0, args[0], None);
        let from = self.types.materialize_lit(e.ty);
        let e = self.coerce(e, from);
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_val(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(ErrorKind::Semantic, span, "VAL expects 2 arguments");
            return err(self.types.ty_error);
        }
        let to = self.resolve_type_arg(unit, args[0]);
        let e = self.check_expr(unit, args[1], None);
        let from = self.types.materialize_lit(e.ty);
        // VAL converts a value; an array or record is no value it converts.
        if self.types.is_structured(to) || self.types.is_structured(from) {
            self.error(ErrorKind::Type, span, "VAL takes no array or record type");
            return err(to);
        }
        let e = self.coerce(e, from);
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_len(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.is_empty() || args.len() > 2 {
            self.error(ErrorKind::Semantic, span, "LEN expects 1 or 2 arguments");
            return err(self.types.ty_cardinal);
        }
        let dim = if let Some(&d_id) = args.get(1) {
            let (dv, _) = self.eval_const_expr(unit, d_id);
            self.const_to_ord(&dv, unit.expr(d_id).span).max(0) as u32
        } else {
            0
        };
        if let ExprKind::String { value, .. } = &unit.expr(args[0]).kind {
            return TypedExpr {
                kind: TypedExprKind::Int(value.len() as i128 + 1),
                ty: self.types.ty_cardinal,
                line,
                span,
            };
        }
        if let ExprKind::Designator(d) = &unit.expr(args[0]).kind
            && let Ok(q) = d.clone().into_qual_ident()
            && let Some(sym) = self.lookup_qual_silent(&q)
        {
            match sym {
                Sym::Const {
                    val: ConstVal::String(s),
                    ..
                } => {
                    return TypedExpr {
                        kind: TypedExprKind::Int(s.len() as i128 + 1),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                Sym::Const { ty: tid, .. } | Sym::Type(tid) => {
                    let mut cur = self.types.resolve_opaque(tid);
                    for _ in 0..dim {
                        if let M2TypeKind::Array { elem, .. } = self.types.get(cur).kind {
                            cur = self.types.resolve_opaque(elem);
                        }
                    }
                    if let M2TypeKind::Array { len, .. } = self.types.get(cur).kind {
                        return TypedExpr {
                            kind: TypedExprKind::Int(len as i128),
                            ty: self.types.ty_cardinal,
                            line,
                            span,
                        };
                    }
                }
                _ => {}
            }
        }
        if let Some(lv) = self.check_arg_lvalue(unit, args[0]) {
            let mut cur = self.types.resolve_opaque(lv.ty);
            match self.types.get(cur).kind {
                M2TypeKind::OpenArray { dims, .. } if dim < dims => {
                    let all = self.open_array_dims_of(&lv, dims);
                    let hi = all
                        .get(dim as usize)
                        .cloned()
                        .unwrap_or(OpenDimLen::Const(0));
                    let hi_expr = TypedExpr {
                        kind: TypedExprKind::OpenHigh(hi),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    let one = TypedExpr {
                        kind: TypedExprKind::Int(1),
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                    return TypedExpr {
                        kind: TypedExprKind::Binary {
                            op: TypedBinaryOp::IntAdd,
                            lhs: Box::new(hi_expr),
                            rhs: Box::new(one),
                        },
                        ty: self.types.ty_cardinal,
                        line,
                        span,
                    };
                }
                _ => {
                    for _ in 0..dim {
                        if let M2TypeKind::Array { elem, .. } = self.types.get(cur).kind {
                            cur = self.types.resolve_opaque(elem);
                        }
                    }
                    if let M2TypeKind::Array { len, .. } = self.types.get(cur).kind {
                        return TypedExpr {
                            kind: TypedExprKind::Int(len as i128),
                            ty: self.types.ty_cardinal,
                            line,
                            span,
                        };
                    }
                }
            }
        }
        self.error(
            ErrorKind::Type,
            span,
            "LEN requires an array or string argument",
        );
        err(self.types.ty_cardinal)
    }

    fn check_builtin_length(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "LENGTH expects 1 argument");
            return err(self.types.ty_cardinal);
        }
        let ast_arg = unit.expr(args[0]);
        if let ExprKind::String { value, .. } = &ast_arg.kind {
            return TypedExpr {
                kind: TypedExprKind::Int(value.len() as i128),
                ty: self.types.ty_cardinal,
                line,
                span,
            };
        }
        let TypedArg::OpenArray { source, dims, .. } =
            self.check_open_array_arg(unit, args[0], 1, self.types.ty_char, false, true)
        else {
            return err(self.types.ty_cardinal);
        };
        TypedExpr {
            kind: TypedExprKind::Length {
                source,
                high: dims[0].clone(),
            },
            ty: self.types.ty_cardinal,
            line,
            span,
        }
    }

    fn check_builtin_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(ErrorKind::Semantic, span, "SYSTEM.ADR expects 1 argument");
            return err(self.types.ty_address);
        }
        if let ExprKind::String { value, .. } = &unit.expr(args[0]).kind {
            return TypedExpr {
                kind: TypedExprKind::String(value.clone()),
                ty: self.types.ty_address,
                line,
                span,
            };
        }
        if let ExprKind::Designator(d) = &unit.expr(args[0]).kind
            && let Ok(q) = d.clone().into_qual_ident()
        {
            if let Some(sym) = self.lookup_qual_silent(&q) {
                match sym {
                    Sym::Proc(pid) => {
                        return TypedExpr {
                            kind: TypedExprKind::ProcAddr(pid),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    Sym::Const {
                        val: ConstVal::String(s),
                        ..
                    } => {
                        return TypedExpr {
                            kind: TypedExprKind::String(s),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    Sym::Const {
                        val: ConstVal::Aggregate(bytes),
                        ..
                    } => {
                        return TypedExpr {
                            kind: TypedExprKind::ConstAggregate(bytes),
                            ty: self.types.ty_address,
                            line,
                            span,
                        };
                    }
                    _ => {}
                }
            } else if let Some((ConstVal::String(s), _)) = self.lookup_magic_const(unit, &q, d.span)
            {
                return TypedExpr {
                    kind: TypedExprKind::String(s),
                    ty: self.types.ty_address,
                    line,
                    span,
                };
            }
        }
        match self.check_arg_lvalue(unit, args[0]) {
            Some(lv) => TypedExpr {
                kind: TypedExprKind::AddrOf(Box::new(lv)),
                ty: self.types.ty_address,
                line,
                span,
            },
            None => err(self.types.ty_address),
        }
    }

    fn check_builtin_cast(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(ErrorKind::Semantic, span, "SYSTEM.CAST expects 2 arguments");
            return err(self.types.ty_error);
        }
        let to = self.resolve_type_arg(unit, args[0]);
        let e = self.check_expr(unit, args[1], None);
        let from = self.types.materialize_lit(e.ty);
        let e = self.coerce(e, from);
        TypedExpr {
            kind: TypedExprKind::BitCast {
                expr: Box::new(e),
                from,
                to,
            },
            ty: to,
            line,
            span,
        }
    }

    fn check_builtin_add_sub_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.ADDADR/SUBADR expects 2 arguments",
            );
            return err(self.types.ty_address);
        }
        let a = self.check_expr(unit, args[0], Some(self.types.ty_address));
        let a = self.coerce(a, self.types.ty_address);
        let n = self.check_expr(unit, args[1], Some(self.types.ty_longcard));
        let n = self.coerce(n, self.types.ty_longcard);
        let op = if b == Builtin::SysAddAdr {
            TypedBinaryOp::IntAdd
        } else {
            TypedBinaryOp::IntSub
        };
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(a),
                rhs: Box::new(n),
            },
            ty: self.types.ty_address,
            line,
            span,
        }
    }

    fn check_builtin_dif_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.DIFADR expects 2 arguments",
            );
            return err(self.types.ty_longint);
        }
        let a = self.check_expr(unit, args[0], Some(self.types.ty_address));
        let a = self.coerce(a, self.types.ty_address);
        let rhs = self.check_expr(unit, args[1], Some(self.types.ty_address));
        let rhs = self.coerce(rhs, self.types.ty_address);
        TypedExpr {
            kind: TypedExprKind::Binary {
                op: TypedBinaryOp::IntSub,
                lhs: Box::new(a),
                rhs: Box::new(rhs),
            },
            ty: self.types.ty_longint,
            line,
            span,
        }
    }

    fn check_builtin_make_adr(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 1 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.MAKEADR expects 1 argument",
            );
            return err(self.types.ty_address);
        }
        let e = self.check_expr(unit, args[0], Some(self.types.ty_longcard));
        let from = self.types.materialize_lit(e.ty);
        let e = self.coerce(e, from);
        TypedExpr {
            kind: TypedExprKind::Convert {
                expr: Box::new(e),
                from,
                to: self.types.ty_address,
            },
            ty: self.types.ty_address,
            line,
            span,
        }
    }

    fn check_builtin_rotate_shift(&mut self, call: BuiltinCall<'_>) -> TypedExpr {
        let BuiltinCall {
            unit,
            b,
            args,
            span,
            line,
            ..
        } = call;
        let err = |ty: M2TypeId| BuiltinCall::fail(ty, span, line);
        if args.len() != 2 {
            self.error(
                ErrorKind::Semantic,
                span,
                "SYSTEM.ROTATE/SHIFT expects 2 arguments",
            );
            return err(self.types.ty_bitset);
        }
        let s = self.check_expr(unit, args[0], None);
        let shift = self.check_expr(unit, args[1], Some(self.types.ty_integer));
        let shift = self.coerce(shift, self.types.ty_integer);
        let sty = s.ty;
        let bits = match self.types.set_info(sty) {
            Some((lo, hi, _)) => (hi - lo + 1).max(1) as u32,
            _ => {
                self.error(
                    ErrorKind::Type,
                    s.span,
                    "SYSTEM.ROTATE/SHIFT expects a SET operand",
                );
                64
            }
        };
        TypedExpr {
            kind: TypedExprKind::SetShift {
                set: Box::new(s),
                shift: Box::new(shift),
                bits,
                rotate: b == Builtin::SysRotate,
            },
            ty: sty,
            line,
            span,
        }
    }

    fn check_constructor_expr(
        &mut self,
        unit: &CompilationUnit,
        ty: Option<&QualIdent>,
        elements: &[ConstructorElement],
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let target_ty = match ty {
            Some(q) => self.resolve_named_type(q),
            None => expected
                .filter(|&e| {
                    let r = self.types.resolve_opaque(e);
                    matches!(
                        self.types.get(r).kind,
                        M2TypeKind::Set { .. }
                            | M2TypeKind::Array { .. }
                            | M2TypeKind::Record { .. }
                    )
                })
                .unwrap_or(self.types.ty_bitset),
        };
        let resolved = self.types.resolve_opaque(target_ty);
        match self.types.get(resolved).kind.clone() {
            M2TypeKind::Set { base, low, .. } => {
                let mut tels = Vec::new();
                for el in elements {
                    match el {
                        ConstructorElement::Single(e) => {
                            let te = self.check_set_element(unit, *e, base);
                            tels.push(TypedSetElem::Single(te));
                        }
                        ConstructorElement::Range {
                            low: lo_e,
                            high: hi_e,
                            ..
                        } => {
                            let lo = self.check_set_element(unit, *lo_e, base);
                            let hi = self.check_set_element(unit, *hi_e, base);
                            tels.push(TypedSetElem::Range(lo, hi));
                        }
                        ConstructorElement::Repeated { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "'BY' repetition is not allowed in set constructors",
                            );
                        }
                    }
                }
                TypedExpr {
                    kind: TypedExprKind::SetCtor {
                        low,
                        elements: tels,
                    },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            M2TypeKind::Record { fields } => {
                if elements.len() != fields.len() {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!(
                            "record constructor expects {} field(s), got {}",
                            fields.len(),
                            elements.len()
                        ),
                    );
                }
                let mut tfields = Vec::new();
                for (el, f) in elements.iter().zip(&fields) {
                    let ConstructorElement::Single(e) = el else {
                        self.error(ErrorKind::Type, span, "invalid record constructor element");
                        continue;
                    };
                    let val = self.check_expr(unit, *e, Some(f.ty));
                    let val = self.coerce(val, f.ty);
                    tfields.push((f.offset, f.ty, val));
                }
                TypedExpr {
                    kind: TypedExprKind::RecordCtor { fields: tfields },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            M2TypeKind::Array {
                len,
                elem,
                elem_stride,
                ..
            } => {
                let is_char_arr = self.types.base_type(elem) == self.types.ty_char;
                if is_char_arr
                    && elements.len() == 1
                    && let ConstructorElement::Single(e_id) = elements[0]
                {
                    let val = self.check_expr(unit, e_id, None);
                    if matches!(self.types.get(val.ty).kind, M2TypeKind::StringLit { .. }) {
                        return self.coerce(val, target_ty);
                    }
                }
                let mut tels = Vec::new();
                let mut total = 0u64;
                for el in elements {
                    let (e_id, count) = match el {
                        ConstructorElement::Single(e) => (*e, 1u64),
                        ConstructorElement::Repeated { value, count, .. } => {
                            let (cv, _) = self.eval_const_expr(unit, *count);
                            let c = self.const_to_ord(&cv, unit.expr(*count).span);
                            if c < 0 {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count cannot be negative",
                                );
                                (*value, 0)
                            } else if let Ok(cu) = u64::try_from(c) {
                                (*value, cu)
                            } else {
                                self.error(
                                    ErrorKind::Semantic,
                                    unit.expr(*count).span,
                                    "repetition count exceeds array length",
                                );
                                (*value, 0)
                            }
                        }
                        ConstructorElement::Range { span: rspan, .. } => {
                            self.error(
                                ErrorKind::Type,
                                *rspan,
                                "range '..' is not allowed in array constructors",
                            );
                            continue;
                        }
                    };
                    let val = self.check_expr(unit, e_id, Some(elem));
                    if is_char_arr
                        && let TypedExprKind::String(ref s) = val.kind
                        && !s.is_empty()
                    {
                        let slen = s.len() as u64;
                        let added = count.checked_mul(slen);
                        if added.is_none_or(|a| a > len.saturating_sub(total)) {
                            self.error(
                                ErrorKind::Semantic,
                                span,
                                format!("array constructor exceeds expected length {len}"),
                            );
                            total = len.saturating_add(1);
                            break;
                        }
                        for _ in 0..count {
                            for &b in s.as_bytes() {
                                tels.push((
                                    TypedExpr {
                                        kind: TypedExprKind::Char(u32::from(b)),
                                        ty: elem,
                                        line: val.line,
                                        span: val.span,
                                    },
                                    1,
                                ));
                            }
                        }
                        total += added.unwrap();
                        continue;
                    }
                    let val = self.coerce(val, elem);
                    if count > len.saturating_sub(total) {
                        self.error(
                            ErrorKind::Semantic,
                            span,
                            format!("array constructor exceeds expected length {len}"),
                        );
                        total = len.saturating_add(1);
                        break;
                    }
                    tels.push((val, count));
                    total += count;
                }
                if is_char_arr && total < len {
                    tels.push((
                        TypedExpr {
                            kind: TypedExprKind::Char(0),
                            ty: elem,
                            line,
                            span,
                        },
                        len - total,
                    ));
                    total = len;
                }
                if total != len {
                    self.error(
                        ErrorKind::Semantic,
                        span,
                        format!("array constructor has {total} element(s), expected {len}"),
                    );
                }
                TypedExpr {
                    kind: TypedExprKind::ArrayCtor {
                        elem_ty: elem,
                        elem_stride,
                        elements: tels,
                    },
                    ty: target_ty,
                    line,
                    span,
                }
            }
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "type does not support value constructors",
                );
                TypedExpr {
                    kind: TypedExprKind::Int(0),
                    ty: self.types.ty_error,
                    line,
                    span,
                }
            }
        }
    }

    /// The typed form of `lhs op rhs`, by the class of its operands: BOOLEAN
    /// for AND and OR, a set for IN, then sets, complex numbers, reals, the
    /// identity relations of pointers and procedures, the other ordinals,
    /// and whole numbers.
    #[allow(clippy::too_many_arguments)]
    fn check_binary_expr(
        &mut self,
        unit: &CompilationUnit,
        op: BinaryOp,
        lhs_id: ExprId,
        rhs_id: ExprId,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            let lhs = self.check_bool_expr(unit, lhs_id);
            let rhs = self.check_bool_expr(unit, rhs_id);
            let top = if op == BinaryOp::And {
                TypedBinaryOp::BoolAnd
            } else {
                TypedBinaryOp::BoolOr
            };
            return self.binary(top, lhs, rhs, self.types.ty_boolean, span, line);
        }
        if op == BinaryOp::In {
            return self.check_set_membership(unit, lhs_id, rhs_id, span, line);
        }
        let mut lhs = self.check_expr(unit, lhs_id, expected);
        let mut rhs = self.check_expr(unit, rhs_id, Some(lhs.ty));
        if lhs.ty == self.types.ty_error || rhs.ty == self.types.ty_error {
            return self.error_expr(span, line);
        }
        if op == BinaryOp::Add
            && let Some(joined) = self.join_string_constants(&lhs, &rhs, span, line)
        {
            return joined;
        }
        let one_char =
            |t: &mut Self, ty| matches!(t.types.get(ty).kind, M2TypeKind::StringLit { len: 0 | 1 });
        if self.types.base_type(lhs.ty) == self.types.ty_char && one_char(self, rhs.ty) {
            rhs = self.coerce(rhs, self.types.ty_char);
        } else if self.types.base_type(rhs.ty) == self.types.ty_char && one_char(self, lhs.ty) {
            lhs = self.coerce(lhs, self.types.ty_char);
        }
        if self.types.is_set(lhs.ty) && self.types.is_set(rhs.ty) {
            return self.check_set_binary(op, lhs, rhs, span, line);
        }
        if self.types.is_complex(lhs.ty) && self.types.is_complex(rhs.ty) {
            return self.check_complex_binary(op, lhs, rhs, expected, span, line);
        }
        if self.types.is_real(lhs.ty) || self.types.is_real(rhs.ty) {
            return self.check_real_binary(op, lhs, rhs, expected, span, line);
        }
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) && self.identity_comparable(&lhs, &rhs) {
            let top = if op == BinaryOp::Eq {
                TypedBinaryOp::IntEq
            } else {
                TypedBinaryOp::IntNe
            };
            return self.binary(top, lhs, rhs, self.types.ty_boolean, span, line);
        }
        if self.is_address(lhs.ty) || self.is_address(rhs.ty) {
            return self.check_address_binary(op, lhs, rhs, span, line);
        }
        if is_relation(op)
            && !self.types.is_integer(lhs.ty)
            && self.types.is_ordinal(lhs.ty)
            && (self
                .types
                .same_type(self.types.base_type(lhs.ty), self.types.base_type(rhs.ty))
                || (self.types.is_boolean(lhs.ty) && self.types.is_boolean(rhs.ty)))
        {
            return self.check_ordinal_relation(op, lhs, rhs, span, line);
        }
        self.check_whole_binary(op, lhs, rhs, expected, span, line)
    }

    /// `x IN s`: `s` a set, `x` compatible with its base type.
    fn check_set_membership(
        &mut self,
        unit: &CompilationUnit,
        lhs_id: ExprId,
        rhs_id: ExprId,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let lhs = self.check_expr(unit, lhs_id, None);
        let rhs = self.check_expr(unit, rhs_id, None);
        let (base_ty, low, high) = match self.types.get(self.types.resolve_opaque(rhs.ty)).kind {
            M2TypeKind::Set {
                base, low, high, ..
            } => (Some(base), low, high),
            _ => {
                self.error(
                    ErrorKind::Type,
                    rhs.span,
                    "right operand of IN must be a SET",
                );
                (None, 0, 63)
            }
        };
        let lhs = if let M2TypeKind::StringLit { len: 0 | 1 } = self.types.get(lhs.ty).kind {
            self.coerce(lhs, self.types.ty_char)
        } else {
            lhs
        };
        if let Some(base) = base_ty
            && lhs.ty != self.types.ty_error
            && (!self.types.is_ordinal(lhs.ty) || !self.types.is_assignable(base, lhs.ty))
        {
            self.error(
                ErrorKind::Type,
                lhs.span,
                "left operand of IN is incompatible with SET base type",
            );
        }
        let top = TypedBinaryOp::SetIn { low, high };
        self.binary(top, lhs, rhs, self.types.ty_boolean, span, line)
    }

    /// `+` of two string or character constants, one of them a string: the
    /// concatenated constant.
    fn join_string_constants(
        &mut self,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        span: Span,
        line: u32,
    ) -> Option<TypedExpr> {
        let str_part = |e: &TypedExpr| -> Option<(String, bool)> {
            match &e.kind {
                TypedExprKind::String(s) => Some((s.clone(), true)),
                TypedExprKind::Char(c) => {
                    let mut s = String::new();
                    if let Some(ch) = char::from_u32(*c) {
                        s.push(ch);
                    }
                    Some((s, false))
                }
                _ => None,
            }
        };
        let (Some((mut combined, l_is_str)), Some((rs, r_is_str))) = (str_part(lhs), str_part(rhs))
        else {
            return None;
        };
        if !(l_is_str || r_is_str) {
            return None;
        }
        combined.push_str(&rs);
        let len = combined.len() as u64;
        let sty = self.types.add(M2TypeKind::StringLit { len }, len + 1, 1);
        Some(TypedExpr {
            kind: TypedExprKind::String(combined),
            ty: sty,
            line,
            span,
        })
    }

    /// Set operators and relations of two sets of the same type.
    fn check_set_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if !self.types.same_type(lhs.ty, rhs.ty) {
            self.error(ErrorKind::Type, span, "incompatible SET operand types");
            return self.error_expr(span, line);
        }
        let (top, res_ty) = match op {
            BinaryOp::Add | BinaryOp::BitOr => (TypedBinaryOp::SetUnion, lhs.ty),
            BinaryOp::Sub => (TypedBinaryOp::SetDiff, lhs.ty),
            BinaryOp::Mul | BinaryOp::BitAnd => (TypedBinaryOp::SetInter, lhs.ty),
            BinaryOp::RealDiv | BinaryOp::BitXor => (TypedBinaryOp::SetSymDiff, lhs.ty),
            BinaryOp::Eq => (TypedBinaryOp::SetEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::SetNe, self.types.ty_boolean),
            BinaryOp::Le => (TypedBinaryOp::SetSubset, self.types.ty_boolean),
            BinaryOp::Ge => (TypedBinaryOp::SetSuperset, self.types.ty_boolean),
            BinaryOp::Lt => (TypedBinaryOp::SetStrictSubset, self.types.ty_boolean),
            BinaryOp::Gt => (TypedBinaryOp::SetStrictSuperset, self.types.ty_boolean),
            _ => {
                self.error(ErrorKind::Type, span, "invalid operator on SET operands");
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// Operators and relations of two complex numbers of the same type; a
    /// complex constant takes the other operand's type.
    fn check_complex_binary(
        &mut self,
        op: BinaryOp,
        mut lhs: TypedExpr,
        mut rhs: TypedExpr,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let lit = self.types.ty_complex_lit;
        if lhs.ty == lit && rhs.ty != lit {
            lhs = self.coerce(lhs, rhs.ty);
        } else if rhs.ty == lit && lhs.ty != lit {
            rhs = self.coerce(rhs, lhs.ty);
        } else if lhs.ty == lit && rhs.ty == lit {
            let target = expected
                .filter(|&t| {
                    matches!(
                        self.types.get(self.types.resolve_opaque(t)).kind,
                        M2TypeKind::Complex(_)
                    )
                })
                .unwrap_or(self.types.ty_longcomplex);
            lhs = self.coerce(lhs, target);
            rhs = self.coerce(rhs, target);
        }
        if !self.types.same_type(lhs.ty, rhs.ty) {
            self.error(
                ErrorKind::Type,
                span,
                "incompatible COMPLEX/LONGCOMPLEX operand types",
            );
            return self.error_expr(span, line);
        }
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::ComplexAdd, lhs.ty),
            BinaryOp::Sub => (TypedBinaryOp::ComplexSub, lhs.ty),
            BinaryOp::Mul => (TypedBinaryOp::ComplexMul, lhs.ty),
            BinaryOp::RealDiv => (TypedBinaryOp::ComplexDiv, lhs.ty),
            BinaryOp::Eq => (TypedBinaryOp::ComplexEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::ComplexNe, self.types.ty_boolean),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on complex operands",
                );
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// Operators and relations with a real operand, in the operands'
    /// common real type.
    fn check_real_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let common = self
            .types
            .common_numeric(lhs.ty, rhs.ty)
            .map(|t| {
                if t == self.types.ty_real_lit {
                    if let Some(exp) = expected
                        && self.types.is_real(exp)
                    {
                        self.types.resolve_opaque(exp)
                    } else {
                        self.types.materialize_lit(t)
                    }
                } else {
                    t
                }
            })
            .unwrap_or_else(|| {
                self.error(ErrorKind::Type, span, "incompatible real operand types");
                self.types.ty_error
            });
        let lhs = self.coerce(lhs, common);
        let rhs = self.coerce(rhs, common);
        let boolean = self.types.ty_boolean;
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::RealAdd, common),
            BinaryOp::Sub => (TypedBinaryOp::RealSub, common),
            BinaryOp::Mul => (TypedBinaryOp::RealMul, common),
            BinaryOp::RealDiv => (TypedBinaryOp::RealDiv, common),
            BinaryOp::Eq => (TypedBinaryOp::RealEq, boolean),
            BinaryOp::Ne => (TypedBinaryOp::RealNe, boolean),
            BinaryOp::Lt => (TypedBinaryOp::RealLt, boolean),
            BinaryOp::Le => (TypedBinaryOp::RealLe, boolean),
            BinaryOp::Gt => (TypedBinaryOp::RealGt, boolean),
            BinaryOp::Ge => (TypedBinaryOp::RealGe, boolean),
            _ => {
                self.error(ErrorKind::Type, span, "invalid operator on real operands");
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    /// Whether `=` and `#` compare the operands by identity: pointers of
    /// one type or with NIL or ADDRESS, procedures of one type or with NIL,
    /// and two BYTE or two WORD values.
    fn identity_comparable(&self, lhs: &TypedExpr, rhs: &TypedExpr) -> bool {
        let lr = self.types.resolve_opaque(lhs.ty);
        let rr = self.types.resolve_opaque(rhs.ty);
        let l_is_proc = matches!(self.types.get(lr).kind, M2TypeKind::Procedure(_));
        let r_is_proc = matches!(self.types.get(rr).kind, M2TypeKind::Procedure(_));
        let ptr_compat = self.types.is_pointer(lr)
            && self.types.is_pointer(rr)
            && (self.types.same_type(lr, rr)
                || lr == self.types.ty_nil
                || rr == self.types.ty_nil
                || lr == self.types.ty_address
                || rr == self.types.ty_address);
        let proc_compat = (l_is_proc && r_is_proc && self.types.same_type(lr, rr))
            || (l_is_proc && rr == self.types.ty_nil)
            || (r_is_proc && lr == self.types.ty_nil);
        let raw_compat = (lr == self.types.ty_byte && rr == self.types.ty_byte)
            || (lr == self.types.ty_word && rr == self.types.ty_word);
        ptr_compat || proc_compat || raw_compat
    }

    /// A string constant passed for an ARRAY OF parameter. GNU Modula-2
    /// appends a nul to it, so HIGH of an n-character string is n and its
    /// element n is 0C ("Behavior of the high procedure function"; PIM and
    /// ISO leave the question open); an element wider than a byte takes as
    /// many as the bytes and the nul fill.
    fn string_open_arg(&self, value: String, elem: M2TypeId, is_var: bool) -> TypedArg {
        let unit_sz = self.types.get(elem).size.max(1);
        let count = ((value.len() as u64 + 1) / unit_sz).max(1);
        TypedArg::OpenArray {
            source: OpenArraySource::StringLit(value),
            dims: alloc::vec![OpenDimLen::Const(count - 1)],
            elem_ty: elem,
            is_var,
        }
    }

    fn is_address(&self, ty: M2TypeId) -> bool {
        self.types.base_type(ty) == self.types.ty_address
    }

    /// An operator with an ADDRESS operand, `=` and `#` with a pointer or
    /// NIL having been taken as identity relations. ISO/IEC 10514-1 makes
    /// ADDRESS a pointer type, with no arithmetic and no ordering (its
    /// SYSTEM has ADDADR, SUBADR and DIFADR). PIM makes ADDRESS
    /// compatible with CARDINAL; under PIM GNU Modula-2 mixes an ADDRESS
    /// with an ADDRESS, an INTEGER, a CARDINAL or a whole-number constant
    /// in every whole-number operator, the result an ADDRESS, and orders
    /// two addresses by their values.
    fn check_address_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if self.dialect.iso() {
            self.error(
                ErrorKind::Type,
                span,
                "ISO Modula-2 has no ADDRESS arithmetic or ordering: use SYSTEM.ADDADR, \
                 SUBADR or DIFADR, or compare with = or #",
            );
            return self.error_expr(span, line);
        }
        let mixes = |t: &Self, e: &TypedExpr| {
            let base = t.types.base_type(e.ty);
            base == t.types.ty_address
                || base == t.types.ty_integer
                || base == t.types.ty_cardinal
                || base == t.types.ty_int_lit
        };
        if !mixes(self, &lhs) || !mixes(self, &rhs) {
            self.error(
                ErrorKind::Type,
                span,
                "an ADDRESS mixes with an ADDRESS, INTEGER, CARDINAL or whole-number constant",
            );
            return self.error_expr(span, line);
        }
        let lhs = self.as_address(lhs);
        let rhs = self.as_address(rhs);
        let (top, ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::IntAdd, self.types.ty_address),
            BinaryOp::Sub => (TypedBinaryOp::IntSub, self.types.ty_address),
            BinaryOp::Mul => (TypedBinaryOp::IntMul, self.types.ty_address),
            BinaryOp::IntDiv => (TypedBinaryOp::UIntDiv, self.types.ty_address),
            BinaryOp::Mod => (TypedBinaryOp::UIntMod, self.types.ty_address),
            BinaryOp::Eq => (TypedBinaryOp::IntEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::IntNe, self.types.ty_boolean),
            BinaryOp::Lt => (TypedBinaryOp::UIntLt, self.types.ty_boolean),
            BinaryOp::Le => (TypedBinaryOp::UIntLe, self.types.ty_boolean),
            BinaryOp::Gt => (TypedBinaryOp::UIntGt, self.types.ty_boolean),
            BinaryOp::Ge => (TypedBinaryOp::UIntGe, self.types.ty_boolean),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on ADDRESS operands",
                );
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, ty, span, line)
    }

    /// `e`, an ADDRESS, INTEGER, CARDINAL or whole-number constant, as an
    /// ADDRESS: a whole number is extended to 64 bits by its signedness.
    fn as_address(&mut self, e: TypedExpr) -> TypedExpr {
        let address = self.types.ty_address;
        if self.is_address(e.ty) || matches!(e.kind, TypedExprKind::Int(_)) {
            return TypedExpr { ty: address, ..e };
        }
        let wide = if self.types.is_signed_int(e.ty) {
            self.types.ty_longint
        } else {
            self.types.ty_longcard
        };
        let wide = self.coerce(e, wide);
        TypedExpr {
            ty: address,
            ..wide
        }
    }

    /// A relation of two values of one ordinal type other than a whole
    /// number type, compared by ordinal number.
    fn check_ordinal_relation(
        &mut self,
        op: BinaryOp,
        mut lhs: TypedExpr,
        mut rhs: TypedExpr,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        if self.types.is_boolean(lhs.ty) && self.types.is_boolean(rhs.ty) {
            lhs = self.coerce(lhs, self.types.ty_boolean);
            rhs = self.coerce(rhs, self.types.ty_boolean);
        }
        let top = match op {
            BinaryOp::Eq => TypedBinaryOp::IntEq,
            BinaryOp::Ne => TypedBinaryOp::IntNe,
            BinaryOp::Lt => TypedBinaryOp::UIntLt,
            BinaryOp::Le => TypedBinaryOp::UIntLe,
            BinaryOp::Gt => TypedBinaryOp::UIntGt,
            BinaryOp::Ge => TypedBinaryOp::UIntGe,
            _ => unreachable!(),
        };
        self.binary(top, lhs, rhs, self.types.ty_boolean, span, line)
    }

    /// Operators and relations of whole numbers, in the operands' common
    /// type: DIV and MOD floor a signed quotient, `/` and REM truncate it.
    fn check_whole_binary(
        &mut self,
        op: BinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        expected: Option<M2TypeId>,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        let Some(common_raw) = self.types.common_numeric(lhs.ty, rhs.ty) else {
            self.error(ErrorKind::Type, span, "incompatible binary operand types");
            return self.error_expr(span, line);
        };
        // A constant expression of two whole number literals keeps the literal
        // type, which is expression compatible with every whole number type.
        if common_raw == self.types.ty_int_lit
            && let (TypedExprKind::Int(a), TypedExprKind::Int(b)) = (&lhs.kind, &rhs.kind)
        {
            let (lv, rv) = (ConstVal::Int(*a), ConstVal::Int(*b));
            let (val, ty) = self.eval_const_binop(op, lv, lhs.ty, rv, rhs.ty, span);
            return self.const_to_expr(val, ty, span, line);
        }
        let common = if common_raw == self.types.ty_int_lit {
            expected
                .filter(|&e| self.types.is_integer(e))
                .map(|e| self.types.base_type(e))
                .unwrap_or(self.types.ty_integer)
        } else {
            common_raw
        };
        // A relation between a literal outside a narrower type's range and a
        // value of that type compares exactly, in LONGINT.
        let outside = |e: &TypedExpr| match (&e.kind, self.types.ordinal_bounds(common)) {
            (TypedExprKind::Int(v), Some((lo, hi))) => {
                e.ty == self.types.ty_int_lit && !(lo..=hi).contains(v) && i64::try_from(*v).is_ok()
            }
            _ => false,
        };
        let relational = is_relation(op);
        let common =
            if relational && (outside(&lhs) || outside(&rhs)) && self.types.get(common).size < 8 {
                self.types.ty_longint
            } else {
                common
            };
        let signed = self.types.is_signed_int(common);
        let lhs = self.coerce(lhs, common);
        let rhs = self.coerce(rhs, common);
        let (top, res_ty) = match op {
            BinaryOp::Add => (TypedBinaryOp::IntAdd, common),
            BinaryOp::Sub => (TypedBinaryOp::IntSub, common),
            BinaryOp::Mul => (TypedBinaryOp::IntMul, common),
            BinaryOp::BitAnd => (TypedBinaryOp::BitAnd, common),
            BinaryOp::BitOr => (TypedBinaryOp::BitOr, common),
            BinaryOp::BitXor => (TypedBinaryOp::BitXor, common),
            BinaryOp::IntDiv => (
                if signed {
                    TypedBinaryOp::IntDivFloor
                } else {
                    TypedBinaryOp::UIntDiv
                },
                common,
            ),
            BinaryOp::Mod => (
                if signed {
                    TypedBinaryOp::IntModFloor
                } else {
                    TypedBinaryOp::UIntMod
                },
                common,
            ),
            BinaryOp::RealDiv => (
                if signed {
                    TypedBinaryOp::IntDivTrunc
                } else {
                    TypedBinaryOp::UIntDiv
                },
                common,
            ),
            BinaryOp::Rem => (
                if signed {
                    TypedBinaryOp::IntRem
                } else {
                    TypedBinaryOp::UIntMod
                },
                common,
            ),
            BinaryOp::Eq => (TypedBinaryOp::IntEq, self.types.ty_boolean),
            BinaryOp::Ne => (TypedBinaryOp::IntNe, self.types.ty_boolean),
            BinaryOp::Lt => (
                if signed {
                    TypedBinaryOp::IntLt
                } else {
                    TypedBinaryOp::UIntLt
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Le => (
                if signed {
                    TypedBinaryOp::IntLe
                } else {
                    TypedBinaryOp::UIntLe
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Gt => (
                if signed {
                    TypedBinaryOp::IntGt
                } else {
                    TypedBinaryOp::UIntGt
                },
                self.types.ty_boolean,
            ),
            BinaryOp::Ge => (
                if signed {
                    TypedBinaryOp::IntGe
                } else {
                    TypedBinaryOp::UIntGe
                },
                self.types.ty_boolean,
            ),
            _ => {
                self.error(
                    ErrorKind::Type,
                    span,
                    "invalid operator on integer operands",
                );
                return self.error_expr(span, line);
            }
        };
        self.binary(top, lhs, rhs, res_ty, span, line)
    }

    fn binary(
        &self,
        op: TypedBinaryOp,
        lhs: TypedExpr,
        rhs: TypedExpr,
        ty: M2TypeId,
        span: Span,
        line: u32,
    ) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty,
            line,
            span,
        }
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

    fn coerce(&mut self, expr: TypedExpr, dst: M2TypeId) -> TypedExpr {
        if expr.ty == dst || dst == self.types.ty_error || expr.ty == self.types.ty_error {
            return expr;
        }
        if !self.types.is_assignable(dst, expr.ty) {
            self.error(
                ErrorKind::Type,
                expr.span,
                "expression type is not assignment-compatible with target type",
            );
            return expr;
        }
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
        if dst_base == self.types.ty_char
            && let TypedExprKind::String(ref s) = expr.kind
            && s.len() <= 1
        {
            return TypedExpr {
                kind: TypedExprKind::Char(s.as_bytes().first().copied().unwrap_or(0) as u32),
                ty: dst,
                line: expr.line,
                span: expr.span,
            };
        }
        if expr.ty == self.types.ty_complex_lit
            && let Some(rw) = self.types.complex_width(dst)
        {
            let comp_ty = match rw {
                RealWidth::F32 => self.types.ty_real,
                RealWidth::F64 => self.types.ty_longreal,
            };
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
        if matches!(
            expr.kind,
            TypedExprKind::Int(_) | TypedExprKind::Real(_) | TypedExprKind::Nil
        ) {
            return TypedExpr { ty: dst, ..expr };
        }
        if self
            .types
            .same_type(self.types.base_type(expr.ty), dst_base)
        {
            return TypedExpr { ty: dst, ..expr };
        }
        if (self.types.is_integer(dst) && self.types.is_integer(expr.ty))
            || (self.types.is_real(dst)
                && self.types.is_real(expr.ty)
                && self.types.real_width(dst) != self.types.real_width(expr.ty))
            || (self.types.base_type(expr.ty) == self.types.ty_char
                && matches!(
                    self.types.get(dst_base).kind,
                    M2TypeKind::Array { elem, .. } if self.types.base_type(elem) == self.types.ty_char
                ))
        {
            let from = expr.ty;
            let line = expr.line;
            let span = expr.span;
            return TypedExpr {
                kind: TypedExprKind::Convert {
                    expr: Box::new(expr),
                    from,
                    to: dst,
                },
                ty: dst,
                line,
                span,
            };
        }
        TypedExpr { ty: dst, ..expr }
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
            for (_, _, v) in fields {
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
