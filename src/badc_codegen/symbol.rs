use alloc::string::String;
use alloc::vec::Vec;

/// The typedef and explicit `const` / `restrict` qualifiers as written
/// in the declaration, before resolving the typedef and its qualifiers.
/// DWARF describes each with its own DIE
/// (DWARF 4 5.2, 5.3), so the debug-info writers read this to name a
/// type the way the source did instead of naming the type it resolves
/// to, as the Zig translation of a header does. `volatile` is absent
/// because the tag already records it at each derivation level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeclSpelling {
    /// Index in the unit's symbol table of the typedef the base type
    /// was named through. The slot keeps its name for the whole unit
    /// even where a block-scope binding reverts its class.
    pub typedef: Option<u32>,
    /// Qualifiers on the base type. Under a pointer declarator these
    /// are the pointee's (`const T *p`).
    pub base_const: bool,
    pub base_restrict: bool,
    /// Qualifiers on the declared object itself (`T *const p`), which
    /// C99 6.7.5.1p1 takes from the outermost derivation.
    pub outer_const: bool,
    pub outer_restrict: bool,
    /// Non-zero `N` from `__attribute__((address_space(N)))` and the
    /// pointer derivation level it qualifies (0 for the base type), for
    /// DWARF `DW_AT_address_class`.
    pub addr_space: u32,
    pub addr_space_level: u8,
}

/// Symbol table classes. The C lexer uses the same values for names
/// whose declarations change how the parser reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i64)]
pub enum SymbolClass {
    Num = 128,
    Fun,
    Sys,
    Glo,
    Loc,
    Typedef = 194,
}

#[derive(Clone, Debug, Default)]
pub struct Symbol {
    pub name: String,
    pub token: i64,
    pub class: i64,
    pub type_: i64,
    pub val: i64,
    /// For a file-scope object that reserved storage in the data
    /// segment, the byte count reserved at `val`. C99 6.9.2: a later
    /// defining declaration reuses a tentative definition's storage,
    /// but only when it fits -- a deferred-size tentative (`T x[];`)
    /// reserves one element, so a larger initializer must allocate
    /// fresh storage rather than overrun the following globals.
    pub reserved_data_bytes: i64,
    /// `(previous offset, previous reserved bytes)` for each move of the
    /// object out of the storage a tentative definition had reserved: to
    /// a defining declaration that did not fit it, or to the completed
    /// type at the end of the unit. C99 6.9.2 makes all of them denote one
    /// object, so references that baked an old offset -- identifier
    /// snapshots in the AST and pointer initializers already written into
    /// the data segment -- are rebased onto `val`.
    pub relocated_from: Vec<(i64, i64)>,
    /// For a defined file-scope object, its byte size, filled at unit
    /// finalize. The object writers emit it as the symbol size
    /// (`st_size`); 0 means unknown and keeps the size unset.
    pub data_byte_size: i64,
    /// Bytes the object occupies past `sizeof` for a flexible array
    /// member's initialized elements (C99 6.7.2.1p16 keeps the member
    /// out of `sizeof`). Added to `data_byte_size`, so the object's
    /// recorded size covers the tail and the named-section carve moves
    /// all of it.
    pub fam_init_bytes: i64,

    // ---- Function-only metadata ----
    /// The function type this symbol names, or the one a function-pointer
    /// object or typedef leads to: the parameters (for `SymbolClass::Fun` and
    /// `SymbolClass::Sys` symbols the declared ones in source order), the calling
    /// convention and the function type a call's result points to. The
    /// `i64` tag holds only the return type.
    pub fn_type: FnType,

    /// The flat index of the `#pragma binding` that names this identifier.
    /// A binding declares nothing: a file-scope function declaration of the
    /// name makes it a `SymbolClass::Sys` symbol that calls through the binding.
    pub binding_slot: Option<i64>,

    /// True for a function declared `_Noreturn` / `noreturn` (C11
    /// 6.7.4) or one of the built-in non-returning library functions
    /// (`exit`, `abort`, ...). The reachability analysis treats a call
    /// to such a function as not reaching its continuation, so a
    /// caller whose last statement is the call does not fall off its
    /// end.
    pub is_noreturn: bool,

    /// A function declared `__attribute__((returns_twice))`: a call to it
    /// marks the caller as a call to `setjmp` does.
    pub is_returns_twice: bool,

    /// Set on a `SymbolClass::Glo` symbol declared with the
    /// `_Thread_local` storage class (C11). Drives the TLS
    /// lowering paths in the per-target writers: ELF .tdata /
    /// .tbss + GOT slot, PE TLS directory + _tls_index, Mach-O
    /// __thread_data + __thread_vars. The VM treats the slot
    /// like a regular global (single-threaded execution).
    pub is_thread_local: bool,

    /// GNU explicit-register variable: `register T name asm("reg")`
    /// binds the local to a machine register. Stack- and frame-pointer
    /// bindings compile reads into direct register moves; a
    /// general-purpose binding keeps normal slot storage and pins the
    /// variable's inline-asm operands to the named register.
    pub asm_register: Option<AsmRegister>,

    /// File-scope `register T name asm("reg")` binding. Distinguishes
    /// the unit-wide `Loc` binding from a function's own local so a
    /// block-scope declaration of the same name shadows it instead of
    /// tripping the duplicate-local check.
    pub is_global_register: bool,

    /// GNU asm-label rename (`T name asm("label")`): the assembler
    /// symbol name emitted for this entity. `name` stays the C
    /// identifier -- it remains the lookup key, the redeclaration
    /// match and the spelling diagnostics use -- while every emitted
    /// symbol and relocation uses [`Symbol::link_name`].
    ///
    /// The label is the assembler name, taken as written, with no
    /// target user-label prefix. badc carries names undecorated through
    /// the compiler and the linker, so ELF and PE emit exactly the
    /// label. The Mach-O writer adds its leading underscore where it
    /// decorates today -- the `--shared` dynamic export table -- so a
    /// renamed symbol is exported there as `_<label>`; nothing else on
    /// that path decorates.
    pub asm_name: Option<String>,

    /// `__attribute__((weak))`: the symbol binds STB_WEAK in the
    /// object's symbol table, for a definition (a strong definition
    /// elsewhere overrides it) and for a declaration (an unresolved
    /// reference links to address 0 instead of failing).
    pub is_weak: bool,

    /// The link keeps any one unit's identical definition (MSVC's
    /// `IMAGE_COMDAT_SELECT_ANY`); the object states it by `is_weak`.
    pub pick_any: bool,

    /// A definition in its own COMDAT group, keyed by its link name.
    /// The link keeps one such definition and diagnoses an ordinary
    /// strong definition of the same name.
    pub link_once: bool,

    /// A pick-any definition the unit emits only when what it keeps
    /// references it, as MSVC emits an inline function.
    pub discardable: bool,

    /// `dllimport` on the declarations so far: references go through the
    /// import-address slot `__imp_<name>`.
    pub dllimport: bool,

    /// `__attribute__((used))`: keep the definition in the object even
    /// when nothing in the unit references it.
    pub is_used: bool,

    /// `__attribute__((visibility(...)))`, or the `#pragma GCC visibility`
    /// extent the declaration is in; `None` is default visibility. The
    /// object writer states it on the symbol: hidden and internal keep the
    /// name inside its component, protected exports it but binds the
    /// component's own references to it.
    pub visibility: Option<crate::badc_codegen::program::SymVisibility>,
    /// An attribute or a `#pragma GCC visibility` extent gave `visibility`.
    pub visibility_stated: bool,

    /// `__attribute__((section("name")))`: the named object section the
    /// symbol's bytes go to instead of the default `.text` / `.data` /
    /// `.bss` placement.
    pub section_name: Option<String>,
    /// The object has no bytes: its address is a place in its section, and what is reserved
    /// for it in the unit's data is not part of the section.
    pub is_zero_sized: bool,
    /// WebAssembly `__attribute__((import_module("...")))`.
    pub wasm_import_module: Option<String>,
    /// WebAssembly `__attribute__((import_name("...")))`.
    pub wasm_import_name: Option<String>,
    /// WebAssembly `__attribute__((export_name("...")))`.
    pub wasm_export_name: Option<String>,

    /// One bit per parameter whose subobject the body's `__builtin_object_size`
    /// measures; a caller's argument to it carries the subobject's bound.
    pub object_size_params: u32,
    /// `__attribute__((error("message")))` (`true`) or `((warning(...)))`:
    /// a call left in the emitted code is diagnosed with the message.
    pub call_diagnostic: Option<(bool, String)>,

    /// `__attribute__((patchable_function_entry(N, M)))` seen on any
    /// declaration of the name: `N` NOPs at the entry, `M` of them ahead
    /// of the symbol, in place of `-fpatchable-function-entry=`.
    pub patchable_function_entry: Option<(u32, u32)>,

    /// The `-fsanitize=function` hash of a defined function's type, which
    /// its entry carries ([`crate::badc_codegen::ir::FunctionSsa::type_hash`]).
    pub function_type_hash: Option<crate::badc_codegen::op::FunctionTypeHash>,

    /// `nonnull` on any declaration of the function or a parameter:
    /// `(parameter number, (file, line, column))`, 0 for every pointer
    /// parameter; the site is the attribute's, as a sanitizer note names it.
    pub nonnull: Vec<(u32, (u32, u32, u32))>,
    /// `returns_nonnull` on any declaration, at its site.
    pub returns_nonnull: Option<(u32, u32, u32)>,

    /// `__attribute__((aligned(N)))` on a function's declarations: the
    /// largest `N`, the boundary its first instruction takes; 0 for none.
    pub code_align: u32,

    /// `__attribute__((no_instrument_function))` seen on any declaration
    /// of the name: `-pg` emits no profiling call in the body.
    pub no_instrument_function: bool,

    /// `__attribute__((no_stack_protector))` seen on any declaration of
    /// the name: `-fstack-protector*` gives the body no canary.
    pub no_stack_protector: bool,

    /// A declaration opts the function out of shadow-call-stack.
    pub no_shadow_call_stack: bool,

    /// `__attribute__((noinline))` seen on any declaration of the name.
    /// Sticky like `is_constructor`: the attribute binds to the
    /// function, so a prototype carrying it holds the later definition
    /// out of line, and a declaration of one name never speaks for the
    /// next declaration in the file.
    pub is_noinline: bool,

    /// `__attribute__((constructor))` seen on any declaration of the
    /// name. Sticky like `is_weak`, so a prototype's attribute reaches
    /// the definition, which registers the `InitFunc` at body open.
    pub is_constructor: bool,
    /// `__attribute__((destructor))`, same carry as `is_constructor`.
    pub is_destructor: bool,
    /// Explicit `constructor(N)` / `destructor(N)` priority; `None`
    /// for the bare form.
    pub init_priority: Option<u32>,

    /// Placement alignment of a `SymbolClass::Glo` object with storage: the
    /// widest of the declarator's `aligned(N)` / `_Alignas` request, the
    /// type's natural alignment, and a typedef's `aligned(N)` type
    /// attribute. Zero when the object never went through storage
    /// allocation. The relocatable writer lays named sections out with
    /// it; the unified `.data` placement keeps its own 8-byte floor.
    pub data_align: i64,

    /// `__attribute__((alias("target")))`: this symbol is an additional
    /// name for its target; `val` carries the target's entry / offset.
    /// Excluded from the per-pc linkage join in the object writers so
    /// it cannot clobber the target's own linkage.
    pub is_alias: bool,

    /// For an array-typed local or global, the declared element
    /// count from `int xs[N]`. Zero means "not an array" (the
    /// symbol is a scalar, struct value, or pointer). The
    /// element type is in `type_`; the total byte storage is
    /// `array_size * size_of_type(type_)`. In expression
    /// position the symbol decays to a pointer-to-element --
    /// the load step is suppressed and `type_` is bumped by
    /// `Ty::Ptr`. Multi-dim arrays would extend this with a
    /// vector of dimensions; today only the single-dimension
    /// case lands.
    pub array_size: i64,

    /// Inner dimension of a 2D-or-greater array variable. For
    /// `T xs[N][M]` we record `array_size = N*M` and
    /// `inner_array_size = M` so subscripting `xs[i]` scales by
    /// `M * sizeof(T)` instead of `sizeof(T)` -- the first index
    /// strides over rows, the second over elements. For 3D
    /// `T xs[N][M][K]` this stays `M` (the size immediately
    /// below the outermost dim). Used by the 2D-init-padding
    /// path, which only needs the row size. Higher-dim indexing
    /// uses `array_dims` (below) for the full stride ladder. Zero
    /// for 1D arrays.
    pub inner_array_size: i64,

    /// Full dimension list, outermost first. For `T xs[N][M][K]`
    /// this is `[N, M, K]`. Empty for non-array or 1D-array
    /// symbols (the 1D case is fully described by `array_size`).
    /// The indexing path reads this to compute strides for each
    /// `[i]` subscript level: stride at level `k` is
    /// `product(array_dims[k+1..]) * sizeof(elem)`, with the
    /// final innermost subscript falling through to the regular
    /// `sizeof(elem)` + decay path.
    pub array_dims: Vec<i64>,

    /// True for a C99 6.7.6.2 variable-length array local: the
    /// element count is a runtime expression, so the storage is
    /// allocated from the stack at runtime rather than a fixed
    /// frame slot. `type_` holds the element type; `array_size` stays
    /// 0 (it is not a constant array). `vla_ptr_slot` is the hidden
    /// frame slot holding the runtime base pointer; `vla_size_slot`
    /// holds the runtime byte count so `sizeof` reports `n *
    /// sizeof(elem)` per 6.5.3.4p2.
    pub is_vla: bool,
    pub vla_ptr_slot: i64,
    pub vla_size_slot: i64,

    /// True for a deferred-size array whose initializer resolved to zero
    /// elements (`T x[] = {}`, e.g. an element list left empty after all
    /// members are `#if`'d out). The element type is in `type_` but the
    /// count is 0, which collides with the `array_size == 0` scalar
    /// encoding. This flag keeps the array-ness so the symbol still decays
    /// to a pointer, `sizeof` reports 0, and `typeof(x)` stays distinct
    /// from `typeof(&x[0])` (C99 6.7.6.2 array vs pointer).
    pub is_zero_len_array: bool,

    /// True for a `const`-qualified plain integer object with static
    /// storage (`static const int N = ...`, a file-scope `const`). C99 6.6
    /// does not make it a constant expression, but common practice folds
    /// its value; the constant-expression evaluator reads the value
    /// back from the object's `.data` storage when this is set, so
    /// `char buf[N * 2 + 1]` is a fixed array rather than a VLA.
    pub is_const_qualified: bool,

    /// Folded initializer of a block-scope `const`-qualified scalar
    /// arithmetic object with automatic storage. A reference to it folds
    /// (GNU mode, at -O) where a case label or `static_assert` needs a
    /// constant, as C17 6.6p10 permits; the value is recorded at the
    /// declaration, already converted to the declared type, and consumed
    /// by the constant-expression evaluator only in those contexts.
    /// `None` for every other object shape (non-const, volatile,
    /// aggregate, pointer, missing or non-constant initializer).
    pub const_object_value: Option<ConstObjectValue>,

    /// True for a C23 6.7.1 `constexpr` object (or a CTFE `constexpr`
    /// function). Unlike ordinary `const`, a `constexpr` object folds
    /// unconditionally in every constant-expression context.
    pub is_constexpr: bool,

    /// Offset in `Compiler::data` of the staged constant initializer bytes
    /// for a block-scope automatic `constexpr` aggregate or array, so
    /// compile-time member/element reads fold without static storage.
    pub constexpr_image_offset: Option<usize>,

    /// True for a file-scope array whose element type is `const`-qualified
    /// (`static const T x[]`). Its elements -- and their members -- cannot
    /// be written (C99 6.7.3), so a relocation the initializer planted in
    /// the storage (a member holding another object's address) holds for
    /// the object's lifetime. The const-global fold reads this to prove a
    /// null comparison of such a member false.
    pub storage_is_const: bool,

    /// True once a `SymbolClass::Glo` symbol has been seen with an
    /// explicit initializer (`= ...`). Tentative-definition
    /// merges (C11 6.9.2): a forward `static T x;` (or the same
    /// translation unit's `extern T x;`) is allowed to be
    /// re-declared and the later defining initializer fills in
    /// the storage. A second declaration that *also* carries an
    /// initializer is a real duplicate.
    pub has_initializer: bool,
    /// A block-scope `static` record declared without an initializer: it
    /// reads as initialized, to zero (C17 6.7.9p10), but no initializer
    /// names the zero, which `-fno-zero-initialized-in-bss` tells apart.
    pub implicit_zero: bool,

    /// True when the object's initial value comes from stores emitted at
    /// its declaration point rather than from the data image, which is
    /// left zeroed (a static array mixing a `&&label` element with one
    /// that is not a link-time constant). A pass reading the image for
    /// the object's value must skip it.
    pub runtime_initialized: bool,

    /// Number of derefs from this variable's *loaded value* down
    /// to a function-pointer rvalue, plus 1, or 0 if the variable
    /// has no function-pointer lineage. Concretely:
    ///
    ///   * `int (*fp)(int)`        -> 1 (loaded value IS the fn ptr)
    ///   * `fn_t fp;` via typedef  -> 1 (same)
    ///   * `fn_t *pp;`             -> 2 (one more deref needed)
    ///   * `int x;`                -> 0 (no lineage)
    ///
    /// The `+1` lets a default-zero field encode "no lineage"
    /// distinctly from "value is direct fn ptr" (which would
    /// otherwise also be zero). Read by the identifier-load path
    /// to seed `Compiler::fn_ptr_chain_depth` and ultimately
    /// decide whether a unary `*` is a real deref or a C decay
    /// no-op. c5 doesn't carry the function-pointer
    /// distinction in the type tag itself, so this side-channel
    /// is the only durable trace.
    pub fn_ptr_indirection: i64,
    /// Fn-pointer lineage of the value a call through this variable
    /// returns, in `fn_ptr_indirection`'s plus-1 convention: 0 when the
    /// call result has no fn-pointer lineage, 1 when it IS a function
    /// pointer (`int (*(*p)(int))(int)`), 2 when one deref above one.
    /// The flat tag holds only the total pointer depth, which cannot
    /// separate `int (*(*)(int))(int)` from `int (**)(int)`; this field
    /// carries the split. The call arms read it to seed
    /// `fn_ptr_chain_depth` after an indirect call so a following
    /// unary `*` is the C99 6.3.2.1p4 decay no-op.
    pub fn_ptr_ret_indirection: i64,
    /// True for a typedef of a function TYPE (`typedef RET F(args)`),
    /// as opposed to a function POINTER (`typedef RET (*F)(args)`). The
    /// type encoding pre-decays both to a function pointer (`RET` plus
    /// one pointer level), so they are otherwise indistinguishable; a
    /// declarator needs the distinction because `F *p` over a function
    /// type forms the pointer-to-function (a function pointer) while
    /// `F *p` over a function pointer is a pointer to one.
    pub is_function_type: bool,

    /// Set on a `SymbolClass::Fun` symbol whose declared return type was bare
    /// `void`. Consumed by the `return` statement, which accepts a bare
    /// `return;` and diagnoses an operand of non-void type (C99 6.8.6.4p1),
    /// and by the fall-off diagnostic, which such a function never takes.
    pub returns_void: bool,

    /// Set on a function defined with an empty or identifier list and no
    /// prototype before it, whose type then has none (C99 6.9.1p7).
    pub unprototyped_def: bool,

    /// Set on a `SymbolClass::Typedef` symbol whose alias chain ends
    /// at the bare `void` keyword. Because `void` and
    /// `unsigned char` share the same type encoding, the
    /// function-parameter parser consults this flag to
    /// distinguish `int f(VOID)` (no parameters) from
    /// `int f(BYTE)` (one byte-typed parameter).
    pub is_void_typedef: bool,

    /// The enum tag `type_` was spelled through while the tag had no
    /// definition: `type_` holds the `int` placeholder, which the
    /// definition rewrites (C99 6.7.2.2p4).
    pub incomplete_enum_tag: Option<u32>,
    /// An enumeration constant's complete enumeration, a tag-registry id.
    pub enumeration: Option<u32>,

    /// Explicit alignment (bytes) a typedef's type carries from a GNU
    /// `__attribute__((aligned(N)))` type attribute, or 0 for the
    /// type's natural alignment. Unlike `_Alignas` on an object or
    /// member (raise-only), a type attribute sets the alignment and may
    /// lower it below the natural value (`typedef long long
    /// __attribute__((aligned(4))) t;`). The scalar type tag cannot
    /// record this, so a declaration through the typedef re-seeds
    /// `pending.type_align` from here for struct-field layout,
    /// `__alignof__`, and object placement.
    pub type_align: i64,

    /// C99 6.2.2 linkage class of a file-scope identifier.
    /// `Linkage::None` for block-scope names; `Linkage::Internal`
    /// for `static`-qualified file-scope names; `Linkage::External`
    /// for everything else at file scope. Used by the linker
    /// (when the `full` feature is enabled) to decide whether
    /// this symbol participates in the cross-translation-unit
    /// symbol table -- internal-linkage names stay private to the
    /// translation unit. Inside a single TU compile this field is
    /// informational only.
    pub linkage: Linkage,

    /// True for a function whose body is defined in this unit or a
    /// global whose storage is allocated in its data or TLS.
    /// False for forward prototypes (`int foo();`) and for
    /// `extern T x;` declarations whose definition lives in
    /// another translation unit -- those become undefined-symbol
    /// references in the link-unit symbol table.
    pub defined_here: bool,

    /// True for a `SymbolClass::Glo` this unit defined whose storage data
    /// compaction dropped because no live code reached it. The record
    /// stays so the AST's symbol indices hold; `defined_here` is
    /// cleared so no writer places it. The parse-time facts about the
    /// object stand: its address is still an address constant that is
    /// not null (C99 6.6), which is what folded away every reference
    /// to it in the first place.
    pub storage_dropped: bool,

    /// True for a file-scope declaration that explicitly carried
    /// the `extern` storage-class keyword. Combined with
    /// `defined_here == false`, it distinguishes an extern
    /// declaration (a forward reference satisfied by another TU)
    /// from a tentative definition that the parser is still
    /// waiting to resolve.
    pub is_extern_decl: bool,

    /// Per-name census of the file-scope declarations of a function in
    /// the translation unit, sticky across all of them. Each records
    /// that at least one declaration had the named shape:
    /// `saw_noninline_decl` no `inline`; `saw_static_decl` `static`;
    /// `saw_plain_inline_decl` `inline` without `extern`;
    /// `saw_extern_inline_decl` `inline` with `extern`. Together with
    /// `is_gnu_inline` they decide, per [`InlineModel`], whether the
    /// unit's definition is an inline definition; see
    /// [`inline_definition`].
    pub saw_noninline_decl: bool,
    /// A definition in this unit spelled without `inline`. Under the
    /// GNU89 model an `extern inline` body is inline-only, and the same
    /// unit may provide the ordinary definition; that definition is the
    /// external one.
    pub saw_noninline_def: bool,
    pub saw_static_decl: bool,
    pub saw_plain_inline_decl: bool,
    pub saw_extern_inline_decl: bool,
    /// A declaration spelled `extern`, `inline` or not: under the Microsoft
    /// model it keeps an inline function's definition unreferenced.
    pub saw_extern_decl: bool,

    /// `__attribute__((gnu_inline))` on any declaration of this
    /// function: the GNU89 inline model applies to it whatever the
    /// unit's default model is.
    pub is_gnu_inline: bool,

    /// The definition in this unit is an inline definition and provides
    /// no external definition (C99 6.7.4p6). Computed once per unit
    /// after the last declaration is in; drives internal linkage and
    /// suppresses the unused-function diagnostic.
    pub is_inline_definition: bool,

    /// Assembler name the inline definition's body is emitted under,
    /// distinct from the identifier so the identifier stays available as
    /// an undefined external reference. `None` for every other symbol.
    /// See [`Symbol::def_link_name`].
    pub inline_body_name: Option<String>,

    /// Placeholder `ent_pc` naming the identifier as an import, used by
    /// the address sites of an inline definition. `val` keeps the real
    /// `ent_pc`, so a direct call still reaches the body in this unit.
    pub inline_addr_pc: Option<i64>,

    /// True while a block-scope `extern` declaration that shadows an
    /// enclosing local (or other bound name) holds this slot. The slot
    /// is converted to `Glo` for the block so in-block references take
    /// the global path, but the prior binding is saved and restored at
    /// block exit (C99 6.2.1p4). Set on conversion, cleared on the
    /// block-exit restore. A reference emitted while it is set is
    /// recorded in `Ast::block_extern_refs` so the walker resolves it
    /// against the same-TU definition (if any) or a name-keyed extern,
    /// independent of the slot's restored class at walk time.
    pub block_extern_active: bool,

    /// True for a binding made at the function-body top level whose
    /// class no longer reads as `Loc`, so the function-exit cleanup
    /// cannot infer it: a block-scope `static` (promoted to `Glo`), a
    /// typedef, an enumerator, or a block-scope / C89-implicit function
    /// declaration (C99 6.2.1p4: all have block scope). The cleanup
    /// restores the shadowed outer binding. Cleared on restore.
    pub is_scope_bound: bool,

    /// True once a block-scope or C89-implicit function declaration
    /// bound this symbol. Scope exit unbinds the name (`class` returns
    /// to 0), but the entity -- prototype, linkage, asm rename -- stays
    /// on the slot for call lowering and the extern-import scan (C99
    /// 6.2.2p4: every declaration with external linkage denotes the
    /// same function). Never cleared.
    pub scoped_fn_decl: bool,

    /// True for a slot name lookup skips: it holds a function of block-scope
    /// declarations past a file-scope binding without linkage. Never cleared.
    pub detached: bool,

    /// True once a block-scope `extern` declared an object of this name.
    /// Scope exit restores the binding, but the declared attributes (weak,
    /// visibility) stay for the symbol table. Never cleared.
    pub scoped_obj_decl: bool,

    /// ent_pc of the enclosing function for a block-scope static's
    /// emission record (the persistent `name.N` symbol; the scoped
    /// binding itself is restored at function exit). A block-scope
    /// static exists only in an emitted instance of its function, so
    /// static DCE honors `is_used` on such a record only while the
    /// owner survives. `None` for file-scope symbols.
    pub owner_ent_pc: Option<u64>,

    /// Index of the symbol holding the entity this slot's live binding
    /// denotes when it is not the slot: a block-scope static's emission
    /// record, or a function held apart from its name. Reference-capture
    /// sites resolve the name to it, whose state outlives the scope-exit
    /// restore of the slot. Set at the declaration, cleared at scope exit.
    pub entity_record: Option<u32>,

    /// True for the synthetic internal symbol of an anonymous compound
    /// literal staged in the data segment. Its initializer bytes are
    /// final at parse time, so a constant subscript of the literal may
    /// fold by reading them back (which is not extended to named
    /// objects: `const int t[3]` indexed is not an integer constant
    /// expression).
    pub is_compound_literal: bool,

    /// Set beside `is_compound_literal` for the array of a string literal,
    /// which has static storage duration wherever it appears (C99 6.4.5p5).
    pub is_string_literal: bool,

    /// A symbol the front end synthesizes that is no source-level object: a
    /// literal's storage, a predefined identifier's array, a run-time
    /// support object. Debuggers do not list it; object writers ignore it.
    pub artificial: bool,

    /// The current binding's declaration site and uses.
    pub binding: BindingInfo,
    /// The enclosing scope's binding of the name while a declaration in
    /// the function body holds the slot; scope exit restores it.
    pub outer: ScopedBinding,
    /// A parameter named like the function its declarator declares is
    /// bound here and parked in `outer`, which holds the parameter while
    /// the live fields hold the function, for the rest of the declarator
    /// (C99 6.2.1p4: the parameter is in scope from its own declarator
    /// on, the function is what the declarator describes).
    pub parked_param: bool,
    /// The front end's note on a reference it leaves undefined.
    pub undefined_note: Option<String>,
}

/// Declares [`ScopedBinding`] over the [`Symbol`] fields it lists, so that
/// saving, restoring and exchanging a binding cover one list.
macro_rules! scoped_binding {
    ($($field:ident: $ty:ty,)*) => {
        /// The fields one declaration of a name sets on the name's
        /// [`Symbol`]: what the name denotes in the scope that declares it.
        /// A declaration in an inner scope saves the enclosing binding here
        /// and the scope's exit restores it (C99 6.2.1p4).
        #[derive(Clone, Debug, Default)]
        pub struct ScopedBinding {
            $(pub $field: $ty,)*
            pub binding: BindingInfo,
        }

        impl ScopedBinding {
            /// The binding `s` holds, its [`BindingInfo`] moved out.
            pub fn take(s: &mut Symbol) -> Self {
                let binding = core::mem::take(&mut s.binding);
                Self { $($field: s.$field.clone(),)* binding }
            }

            /// A copy of the binding `s` holds.
            pub fn of(s: &Symbol) -> Self {
                Self { $($field: s.$field.clone(),)* binding: s.binding.clone() }
            }

            /// Make `self` the binding `s` holds; returns the uses of the
            /// one it replaces.
            pub fn install(self, s: &mut Symbol) -> BindingInfo {
                $(s.$field = self.$field;)*
                core::mem::replace(&mut s.binding, self.binding)
            }

            /// Exchange `self` with the binding `s` holds.
            pub fn exchange(&mut self, s: &mut Symbol) {
                $(core::mem::swap(&mut self.$field, &mut s.$field);)*
                core::mem::swap(&mut self.binding, &mut s.binding);
            }

            /// Whether `s` holds this binding, its uses aside.
            #[cfg(debug_assertions)]
            pub fn held_by(&self, s: &Symbol) -> bool {
                true $(&& self.$field == s.$field)*
            }
        }
    };
}

scoped_binding! {
    class: i64,
    type_: i64,
    val: i64,
    fn_ptr_indirection: i64,
    fn_ptr_ret_indirection: i64,
    fn_type: FnType,
    incomplete_enum_tag: Option<u32>,
    enumeration: Option<u32>,
    array_size: i64,
    type_align: i64,
    inner_array_size: i64,
    array_dims: Vec<i64>,
    is_vla: bool,
    vla_ptr_slot: i64,
    vla_size_slot: i64,
    is_zero_len_array: bool,
    reserved_data_bytes: i64,
    fam_init_bytes: i64,
    data_align: i64,
    is_thread_local: bool,
    is_const_qualified: bool,
    storage_is_const: bool,
    runtime_initialized: bool,
    is_extern_decl: bool,
    asm_register: Option<AsmRegister>,
    is_global_register: bool,
    asm_name: Option<String>,
    const_object_value: Option<ConstObjectValue>,
    is_constexpr: bool,
    constexpr_image_offset: Option<usize>,
    entity_record: Option<u32>,
    is_function_type: bool,
    is_void_typedef: bool,
}

/// Why a use is diagnosed: `deprecated` warns, unavailable is an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disuse {
    pub unavailable: bool,
    pub message: alloc::boxed::Box<str>,
}

/// One binding of a name: its declaration site and its uses. Each binding
/// starts with a fresh one and gives it up at its scope's exit.
#[derive(Clone, Debug, Default)]
pub struct BindingInfo {
    /// `deprecated` or unavailable on the target.
    pub deprecated: Option<Disuse>,

    /// How the declaration spelled the type; see [`DeclSpelling`].
    /// Debug info only.
    pub decl_spelling: DeclSpelling,

    /// For an object declared in a block: the closing line of the block in
    /// `decl_file`, where its scope ends. 0 for function or file scope.
    pub scope_end_line: u32,

    /// True once the parser has emitted any reference to this
    /// symbol after its declaration -- a read, a write, an
    /// address-of, or a decay. Set by the expression parser's
    /// identifier resolution path; consulted at block / function
    /// exit to emit a C99-style "unused variable" diagnostic for
    /// block-scope locals and parameters that were never
    /// mentioned in the body.
    pub was_referenced: bool,

    /// True once a scalar load (`LoadKind::I64` / `LoadKind::U8` / ...) of
    /// this symbol's value survives in the parser's recent-emit
    /// ring -- i.e., the runtime would actually read the stored
    /// value. Distinct from `was_referenced`: the identifier-
    /// rvalue path tentatively sets `was_read` when it tags the
    /// load, and the assignment / address-of helpers retract the
    /// bit if they remove the load before the parse closes.
    /// Consulted alongside `was_written` to emit the "value
    /// assigned but never used" diagnostic for dead stores.
    pub was_read: bool,

    /// True once a scalar store of this symbol's lvalue surface
    /// has been emitted, or a declaration
    /// initializer wrote the storage. Set by the assignment /
    /// compound-assignment / increment paths in the expression
    /// parser and by `allocate_local_with_init` for declarations
    /// with `= ...`. Consulted alongside `was_read` to emit the
    /// dead-store diagnostic.
    pub was_written: bool,

    /// True once the symbol's address has been taken (`&local`
    /// or array decay). The address might escape to an unknown
    /// callee that reads or writes the storage, so the
    /// unused-symbol diagnostics suppress themselves
    /// conservatively when this flag is set.
    pub address_escaped: bool,

    /// Source lines of stores to this symbol that have not yet
    /// been followed by a read. Pushed by the assignment paths
    /// in the expression parser and by
    /// `allocate_local_with_init` for declarations with `= ...`.
    /// Cleared when an identifier-rvalue load of the symbol
    /// tags the trailing scalar load. Branches and function calls
    /// also clear the list (conservatively; the analysis is
    /// intra-segment to avoid flow-sensitivity false positives).
    /// Drained at function exit to emit the dead-store
    /// diagnostic for any store still present.
    pub pending_stores: Vec<crate::badc_codegen::diag::Site>,

    /// Source line where this declaration was parsed. Captured at
    /// declaration time so unused-variable diagnostics can point
    /// at the declaration rather than the surrounding block's
    /// closing brace.
    pub decl_line: usize,
    /// Unit offset of the declaration, where the diagnostic pragmas
    /// governing its diagnostics resolve.
    pub decl_offset: Option<u32>,

    /// The declaration's index in the program's source file table,
    /// captured at declaration time alongside
    /// `decl_line`. Surfaces as `DW_AT_decl_file` in the DWARF
    /// variable / formal_parameter DIE after mapping to the
    /// DWARF file_names index. Zero means the primary source.
    pub decl_file: u32,

    /// True if the declaration was parsed in the primary source or a
    /// header its directory, `-iquote` or `-I` supplied; false in a
    /// bundled or system header, whose bindings the unused-symbol
    /// diagnostics do not report.
    pub decl_in_user_source: bool,

    /// The declaration's position among the unit's declarations, the order
    /// a scope's unused-symbol diagnostics come in.
    pub decl_seq: u32,

    /// True when the declaration carried a `maybe_unused` /
    /// `unused` attribute (C23 6.7.12.4 `[[maybe_unused]]` or GNU
    /// `__attribute__((unused))`). Suppresses the unused-variable
    /// and dead-store diagnostics for this symbol, matching the
    /// documented effect of the attribute.
    pub maybe_unused: bool,

    /// The object was declared `register` (C99 6.7.1): its address may
    /// not be taken (6.5.3.2p1), nor an array of it converted (6.3.2.1p3).
    pub register_storage: bool,
}

impl BindingInfo {
    pub fn absorb_uses(&mut self, inner: &BindingInfo) {
        self.was_referenced |= inner.was_referenced;
        self.was_read |= inner.was_read;
        self.was_written |= inner.was_written;
        self.address_escaped |= inner.address_escaped;
    }

    pub fn decl_site(&self) -> crate::badc_codegen::diag::Site {
        crate::badc_codegen::diag::Site {
            line: self.decl_line,
            offset: self.decl_offset,
        }
    }

    pub fn set_decl_site(&mut self, at: crate::badc_codegen::diag::Site) {
        (self.decl_line, self.decl_offset) = (at.line, at.offset);
    }
}

/// A function type's parameter information (C99 6.7.5.3p14).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct FnParams {
    /// Parameter types, empty when the type declares none.
    pub types: Vec<i64>,
    pub variadic: bool,
    /// The type includes a prototype (C99 6.7.5.3p14). An old-style
    /// definition has none (6.9.1p7), yet `types` lists the promoted types
    /// a call passes; a type no declaration gave a list has none either.
    pub prototyped: bool,
    /// Positions an enum tag with no definition yet spelled: their types
    /// hold the `int` placeholder, which the definition rewrites.
    pub enum_tags: Vec<(usize, u32)>,
    /// Positions of the parameters that lead to a function, with its type
    /// and the pointer levels above it, which the tag does not spell.
    pub fn_types: Vec<(usize, FnType, i64)>,
}

impl FnParams {
    /// The function type parameter `pos` leads to and its depth.
    pub fn fn_type(&self, pos: usize) -> Option<(&FnType, i64)> {
        let (_, f, depth) = self.fn_types.iter().find(|(p, ..)| *p == pos)?;
        Some((f, *depth))
    }
}

/// The part of a function type its `i64` tag, the return type's, leaves
/// out: what a call converts its arguments to (C99 6.5.2.2p7) and passes
/// them by, and the function type a returned pointer points to.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct FnType {
    pub params: FnParams,
    pub conv: crate::badc_codegen::target::CallConv,
    /// An attribute named `conv`; a declaration of a type naming none takes
    /// the function's convention.
    pub conv_named: bool,
    /// The function type the returned value points to, and the pointer
    /// levels from the value down to it (1 for a pointer to function).
    pub ret: Option<(alloc::boxed::Box<FnType>, i64)>,
    /// The level above the function is a block pointer (`^`, clang's
    /// blocks), which only a Zig translation parses, as an unsupported type.
    pub block: bool,
}

impl FnType {
    /// The convention an attribute named for this type, if one did.
    pub fn named_conv(&self) -> Option<crate::badc_codegen::target::CallConv> {
        self.conv_named.then_some(self.conv)
    }
}

/// Recorded initializer value of a block-scope `const` scalar arithmetic
/// object (see `Symbol::const_object_value`). Floats carry their storage
/// image so the type stays `Copy + Eq` for the scope save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstObjectValue {
    Int(i64),
    FloatBits(u128),
}

/// The machine register a `register T name asm("reg")` declaration
/// names, resolved against the compile target. The stack and frame
/// pointers are singled out because reading them is the pervasive use
/// and needs no allocator involvement; any other general-purpose
/// register carries its architectural number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsmRegister {
    /// rsp / esp (x86-64), sp (aarch64).
    StackPointer,
    /// rbp / ebp (x86-64), x29 / fp (aarch64).
    FramePointer,
    /// Any other bindable general-purpose register, by architectural
    /// number.
    Gp(u8),
    /// A SIMD register (`xmmN`, `vN`) by number. The local variable keeps
    /// its storage and pins the SIMD operands it is passed to.
    Simd(u8),
}

/// C99 6.2.2 linkage class. `None` is the default for block-scope
/// declarations and for the symbol-table predefines; file-scope
/// declarations resolve to one of `Internal` (`static`) or
/// `External` (everything else, including bare declarations and
/// `extern T x;`). Materialized onto every symbol so the linker
/// can decide whether to surface the name in the cross-TU symbol
/// table or keep it private.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Linkage {
    /// No linkage -- block-scope names, function parameters,
    /// per-target header predefines, and any symbol the linker
    /// has no business looking at. The default for a freshly-
    /// constructed `Symbol`.
    #[default]
    None,
    /// `static` file-scope identifiers. Visible only within the
    /// containing translation unit; never emitted into the
    /// link-unit symbol table.
    Internal,
    /// Unqualified file-scope identifiers and `extern T x;`
    /// references. Visible to other translation units through
    /// the link-unit symbol table.
    External,
}

/// Which set of rules decides whether a unit's `inline` definition
/// also provides that function's external definition. The two are
/// inverted with respect to each other, so the model in force has to
/// be explicit at every decision point.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InlineModel {
    /// C99 6.7.4p6-p7. If every file-scope declaration of the function
    /// includes `inline` and none includes `extern`, the definition is
    /// an inline definition and provides no external definition;
    /// otherwise it provides one. badc's default, reported to headers
    /// as `__GNUC_STDC_INLINE__`.
    #[default]
    C99,
    /// GNU89, selected by `-fgnu89-inline` for the whole unit or by
    /// `__attribute__((gnu_inline))` per function. `extern inline` is
    /// inline-only and never provides an external definition; a plain
    /// `inline` does provide one. Reported as `__GNUC_GNU_INLINE__`.
    Gnu89,
}

/// True when this function's definition is an inline definition -- it
/// provides no external definition for the name in this unit.
/// `static` never reaches here: internal linkage is decided first and
/// is orthogonal to both models.
pub fn inline_definition(sym: &Symbol, model: InlineModel) -> bool {
    if !sym.saw_plain_inline_decl && !sym.saw_extern_inline_decl {
        return false;
    }
    let gnu89 = sym.is_gnu_inline || model == InlineModel::Gnu89;
    if gnu89 {
        // The GNU89 `gnu_inline` rules: `extern inline` is used only for
        // inlining, a declaration spelling `inline` without `extern`
        // cancels that back to a standalone definition, and an ordinary
        // definition in the same unit is the external one.
        sym.saw_extern_inline_decl && !sym.saw_plain_inline_decl && !sym.saw_noninline_def
    } else {
        // C99 6.7.4p6: every declaration `inline`, none `extern`. A
        // non-inline declaration sets `saw_noninline_decl`, so only the
        // `extern inline` shape needs its own term.
        !sym.saw_noninline_decl && !sym.saw_extern_inline_decl
    }
}

impl Symbol {
    pub fn named(name: String) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }

    /// The declared parameter types of the function type this symbol names
    /// or points to.
    pub fn params(&self) -> &[i64] {
        &self.fn_type.params.types
    }

    pub fn is_variadic(&self) -> bool {
        self.fn_type.params.variadic
    }

    pub fn prototyped(&self) -> bool {
        self.fn_type.params.prototyped
    }

    /// The parameter information of the function type this symbol names or
    /// points to.
    pub fn fn_params(&self) -> FnParams {
        self.fn_type.params.clone()
    }

    pub fn set_fn_params(&mut self, p: FnParams) {
        self.fn_type.params = p;
    }

    /// Assembler symbol name: the GNU asm label when the declaration
    /// set one, otherwise the C identifier. Every emitted symbol,
    /// relocation and export uses this; `name` is the identifier.
    pub fn link_name(&self) -> &str {
        self.asm_name.as_deref().unwrap_or(&self.name)
    }

    /// The element count the debug info records, in `array_size`'s encoding:
    /// a zero-length array (GNU) counts as one of unknown length.
    pub fn debug_array_size(&self) -> i64 {
        if self.is_zero_len_array {
            -1
        } else {
            self.array_size
        }
    }

    /// Whether a call may return more than once into the caller's frame:
    /// the function is declared `returns_twice`, or its C name or `asm`
    /// label is one `returns_twice_fn_name` lists.
    pub fn is_returns_twice_callee(&self) -> bool {
        self.is_returns_twice
            || crate::badc_codegen::ir::returns_twice_fn_name(&self.name)
            || self
                .asm_name
                .as_deref()
                .is_some_and(crate::badc_codegen::ir::returns_twice_fn_name)
    }

    /// Assembler name of the definition this unit emits. Equals
    /// [`Self::link_name`] except for an inline definition, whose body is
    /// private to the unit while the identifier stays an external
    /// reference (C99 6.2.2p2). Consumers naming the body -- the emitted
    /// function symbol, the per-function attribute lookups keyed on it --
    /// use this; consumers naming the entity across units use
    /// `link_name`.
    pub fn def_link_name(&self) -> &str {
        match self.inline_body_name.as_deref() {
            Some(n) => n,
            None => self.link_name(),
        }
    }

    /// A definition a strong one in another unit overrides at link time.
    pub fn is_weak_definition(&self) -> bool {
        self.is_weak && self.defined_here && self.linkage == Linkage::External
    }

    /// A definition another component's may preempt (System V gABI, symbol
    /// visibility): a function or an object of external linkage and default
    /// visibility this unit defines, other than an alias or a thread-local.
    pub fn is_interposable_definition(&self) -> bool {
        self.defined_here
            && self.linkage == Linkage::External
            && self.visibility.is_none()
            && !self.is_alias
            && !self.is_thread_local
            && !self.name.is_empty()
            && (self.is_fun_entity()
                || self.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64)
    }

    /// Whether the slot denotes a function entity: a live `SymbolClass::Fun`
    /// binding, or a scoped function declaration whose name binding was
    /// unwound at scope exit (`class` back to 0) while `val`, the
    /// prototype and the linkage stayed on the slot. Consumers reading
    /// the entity (call lowering, import scans) use this; name lookup
    /// keys on `class` alone.
    pub fn is_fun_entity(&self) -> bool {
        self.class == crate::badc_codegen::symbol::SymbolClass::Fun as i64
            || (self.class == 0 && self.scoped_fn_decl)
    }

    /// Whether the slot's name has a symbol of this unit's symbol table: a
    /// function entity, a file-scope object, or an object a block-scope
    /// `extern` declared, whatever binds the name now.
    /// C99 6.9.2: an object with external linkage declared only `extern`,
    /// with no initializer, is defined by another unit.
    pub fn declares_no_storage(&self) -> bool {
        self.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
            && self.linkage == Linkage::External
            && self.is_extern_decl
            && !self.has_initializer
    }

    pub fn is_link_entity(&self) -> bool {
        self.is_fun_entity()
            || self.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
            || self.scoped_obj_decl
    }
}

impl crate::badc_codegen::layout::DataOffsets for Symbol {
    /// `val` is a `Program::data` byte offset only for a file-scope object
    /// this unit defines: a function symbol's `val` is an `ent_pc`, a
    /// `_Thread_local` symbol's indexes the TLS image, and an undefined
    /// `extern` reserves no storage here.
    fn remap_data_offsets(&mut self, r: &dyn crate::badc_codegen::layout::DataRemap) {
        let Self {
            name: _,
            token: _,
            class,
            type_: _,
            val,
            reserved_data_bytes: _, // a byte count, not an offset
            relocated_from: _,      // spans the finalize rebase consumed
            data_byte_size: _,      // a byte count
            fam_init_bytes: _,      // a byte count
            fn_type: _,
            binding_slot: _,
            is_noreturn: _,
            is_returns_twice: _,
            is_thread_local,
            asm_register: _,
            is_global_register: _,
            asm_name: _, // an assembler symbol name, not an offset
            is_weak: _,
            pick_any: _,
            link_once: _,
            discardable: _,
            dllimport: _,
            is_used,
            visibility: _,
            visibility_stated: _,
            section_name,
            is_zero_sized: _,
            wasm_import_module: _,
            wasm_import_name: _,
            wasm_export_name: _,
            object_size_params: _,
            call_diagnostic: _,
            patchable_function_entry: _,
            function_type_hash: _,
            nonnull: _,
            returns_nonnull: _,
            code_align: _,
            no_instrument_function: _,
            no_stack_protector: _,
            no_shadow_call_stack: _,
            is_noinline: _,
            is_constructor: _,
            is_destructor: _,
            init_priority: _,
            data_align: _, // an alignment, not an offset
            is_alias: _,
            array_size: _,
            inner_array_size: _,
            array_dims: _,
            is_vla: _,
            vla_ptr_slot: _,  // frame slot
            vla_size_slot: _, // frame slot
            is_zero_len_array: _,
            is_const_qualified: _,
            const_object_value: _,
            is_constexpr: _,
            constexpr_image_offset: _,
            storage_is_const: _,
            has_initializer: _,
            implicit_zero: _,
            runtime_initialized: _,
            fn_ptr_indirection: _,
            fn_ptr_ret_indirection: _,
            is_function_type: _,
            returns_void: _,
            unprototyped_def: _,
            is_void_typedef: _,
            incomplete_enum_tag: _,
            enumeration: _,
            type_align: _,
            linkage: _,
            defined_here,
            storage_dropped,
            is_extern_decl: _,
            saw_noninline_decl: _,
            saw_noninline_def: _,
            saw_plain_inline_decl: _,  // linkage model input, not an offset
            saw_extern_inline_decl: _, // linkage model input, not an offset
            saw_extern_decl: _,        // linkage model input, not an offset
            is_gnu_inline: _,          // linkage model selector
            is_inline_definition: _,   // linkage model result
            inline_body_name: _,       // assembler name, not an offset
            inline_addr_pc: _,         // code address space
            saw_static_decl: _,
            block_extern_active: _,
            is_scope_bound: _,
            scoped_fn_decl: _,
            detached: _,
            scoped_obj_decl: _,
            owner_ent_pc: _, // code address space
            entity_record: _,
            is_compound_literal: _,
            is_string_literal: _,
            artificial: _,
            binding: _, // declaration site and uses, not an offset
            outer: _,   // scope-restore record; every scope is unwound before a `Program` exists
            parked_param: _,
            undefined_note: _,
        } = self;
        if *class != crate::badc_codegen::symbol::SymbolClass::Glo as i64
            || !*defined_here
            || *is_thread_local
            || !r.in_data(*val)
        {
            return;
        }
        match r.remap(*val, *val) {
            Some(new) => *val = new,
            // The object was dropped. Retire the record in place -- removing
            // it would shift the indices the AST references -- so no writer
            // places or carves it.
            None => {
                *defined_here = false;
                *storage_dropped = true;
                *is_used = false;
                *section_name = None;
                *val = 0;
            }
        }
    }
}
