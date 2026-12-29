//! Local-declaration handlers for function bodies.
//!
//! One declaration line at block scope: the specifiers, then each
//! declarator's storage and its initializer. A declarator resolves to
//! one of four allocators -- a frame slot, a variable-length array's
//! runtime carve, a `static` promoted to data-segment storage, or a
//! block-scope `extern` that reserves none -- and the initializer of
//! each takes the same aggregate walk as a file-scope object's, with
//! runtime stores standing in for constant bytes where an element's
//! value is not known until the program runs.

mod bindings;
mod runtime_init;
mod static_storage;

use crate::badc_codegen::diag::{Code, Site};
use alloc::format;

use super::super::token::Token;
use super::Compiler;
use super::initializer::{DataStore, InitTarget};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    is_float_ty, is_floating_scalar, is_long_double_ty, is_pointer_ty, is_struct_value_ty,
    is_vector_ty, remove_ptr_level, struct_id_of,
};

/// Alignment facts a block-scope declarator carries into its storage
/// allocation. Produced once per declarator by
/// [`Compiler::resolve_decl_align`].
pub(super) struct DeclAlign {
    /// The declarator's own `aligned(N)` / `_Alignas` request, 0 when absent.
    pub req_align: i64,
    /// The typedef-carried `aligned(N)` type attribute, 0 when absent or
    /// when the declared object is a pointer.
    pub type_align: i64,
    /// The object's declared alignment for `__alignof__`: the declarator
    /// request when present (it replaces a typedef-carried value, else
    /// raises the natural alignment), the typedef value otherwise (which
    /// alone may also lower). 0 when neither applies.
    pub obj_align: i64,
    /// Required alignment of the object when it has automatic storage.
    pub auto_align: i64,
    /// `auto_align` exceeds the 8-byte frame slot, so the object needs the
    /// over-aligned frame region.
    pub region_auto: bool,
    /// The request came from a variable-level GNU `aligned(N)`, which sets
    /// the alignment rather than raising it.
    pub gnu_set: bool,
}

/// A block-scope function declaration: its result type, parameters, the
/// function type its result leads to, the calling convention its type
/// names, and its result's fn-pointer lineage (`Symbol::fn_ptr_indirection`,
/// `Symbol::fn_ptr_ret_indirection`).
pub(super) struct BlockFunction {
    pub(super) ret: super::redeclaration::Spelled,
    pub(super) params: super::function::ParsedParams,
    pub(super) ret_fn: Option<(alloc::boxed::Box<crate::badc_codegen::symbol::FnType>, i64)>,
    pub(super) conv: Option<crate::badc_codegen::target::CallConv>,
    pub(super) lineage: (i64, i64),
}

/// One block-scope declarator as its binding step sees it: the symbol and
/// its type, the storage class the specifiers gave it, and the register
/// binding, spelling and alignment the declarator collected.
struct LocalDeclarator {
    name_at: Site,
    loc_idx: usize,
    ty: i64,
    enum_tag: Option<u32>,
    array_size: i64,
    /// `array_size` is -1 for a GNU zero-length `[0]`, not for `[]`.
    zero_len: bool,
    is_static: bool,
    is_extern: bool,
    is_thread_local: bool,
    is_constexpr: bool,
    /// A block-scope `extern` that rebinds the name for its scope: no
    /// file-scope object or function of the name is visible.
    convert_extern: bool,
    /// The declarator carries `__attribute__((uninitialized))`, which opts
    /// the object out of `-ftrivial-auto-var-init`.
    uninitialized: bool,
    asm_reg: Option<crate::badc_codegen::symbol::AsmRegister>,
    base_spelling: crate::badc_codegen::symbol::DeclSpelling,
    /// `None` for a block-scope `extern`, which reserves no storage.
    decl_align: Option<DeclAlign>,
}

impl Compiler {
    /// Drain the three pending local-initializer carriers into a single
    /// `LocalInit`: a scalar AST expression, a runtime per-element store
    /// list (over an optional aggregate zero-fill), an aggregate Mcpy
    /// source, or nothing. Takes the carriers, leaving them empty.
    pub(super) fn drain_pending_local_init(&mut self) -> super::super::ast::LocalInit {
        let scalar = self.pending_local_init_ast.take();
        let aggregate = self.pending_local_aggregate_ast.take();
        let (runtime_elements, unions) = self.pending_local_runtime_elements.take();
        if let Some(e) = scalar {
            super::super::ast::LocalInit::Scalar(e)
        } else if !runtime_elements.is_empty() {
            super::super::ast::LocalInit::Runtime {
                zero_init: aggregate,
                elements: runtime_elements,
                unions,
            }
        } else {
            match aggregate {
                Some(super::super::ast::LocalInitPrelude::Template {
                    src_data_off,
                    size_bytes,
                }) => super::super::ast::LocalInit::Aggregate {
                    src_data_off,
                    size_bytes,
                },
                Some(super::super::ast::LocalInitPrelude::Fill { byte, size_bytes }) => {
                    super::super::ast::LocalInit::Fill { byte, size_bytes }
                }
                None => super::super::ast::LocalInit::None,
            }
        }
    }

    /// Save the three pending local-initializer carriers and reset them to
    /// empty, returning the saved values. A declaration nested inside an
    /// enclosing aggregate's element initializer -- reached when an element
    /// is a statement expression that declares a local -- must not drain the
    /// outer aggregate's accumulated runtime elements when its own
    /// `finalize_local_init` runs; wrapping the inner declaration in
    /// take/restore keeps the carriers reentrant.
    #[allow(clippy::type_complexity)]
    pub(super) fn take_pending_local_carriers(
        &mut self,
    ) -> (
        Option<super::super::ast::ExprId>,
        Option<super::super::ast::LocalInitPrelude>,
        super::initializer::RuntimeInitStores,
    ) {
        (
            self.pending_local_init_ast.take(),
            self.pending_local_aggregate_ast.take(),
            core::mem::take(&mut self.pending_local_runtime_elements),
        )
    }

    pub(super) fn restore_pending_local_carriers(
        &mut self,
        saved: (
            Option<super::super::ast::ExprId>,
            Option<super::super::ast::LocalInitPrelude>,
            super::initializer::RuntimeInitStores,
        ),
    ) {
        self.pending_local_init_ast = saved.0;
        self.pending_local_aggregate_ast = saved.1;
        self.pending_local_runtime_elements = saved.2;
    }

    /// Assemble the pending initializer for a just-parsed declarator and
    /// emit its local declaration. A non-`Loc` binding (a redeclaration
    /// that resolved elsewhere) discards the carriers without emitting.
    pub(super) fn finalize_local_init(&mut self, loc_idx: usize) {
        // A VLA already emitted its `Decl::Vla` in `allocate_vla_local`.
        if self.symbols[loc_idx].is_vla {
            return;
        }
        if self.symbols[loc_idx].class == Token::Loc as i64 {
            let slot_off = self.symbols[loc_idx].val;
            let init = self.drain_pending_local_init();
            self.ast_emit_local_decl(loc_idx as u32, slot_off, init);
        } else {
            self.pending_local_init_ast = None;
            self.pending_local_aggregate_ast = None;
            self.pending_local_runtime_elements.clear();
        }
    }

    /// C11 6.7.5 alignment of a block-scope declarator, shared by the
    /// function-body-top and inside-block declaration paths. A static
    /// local's `.data` slot honors the request like a file-scope object; an
    /// automatic object lives in 8-byte frame slots, so a wider requirement
    /// goes to the over-aligned frame region. Consumes `pending.attrs.align`
    /// either way, so a request cannot leak onto the next declarator.
    pub(super) fn resolve_decl_align(
        &mut self,
        ty: i64,
        is_static: bool,
        base_type_align: i64,
    ) -> Result<DeclAlign, C5Error> {
        let req_align = core::mem::take(&mut self.pending.attrs.align);
        let alignas_align = core::mem::take(&mut self.pending.attrs.alignas);
        if req_align > 8 && !(req_align as usize).is_power_of_two() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!("requested alignment {req_align} is not a power of two"),
            ));
        }
        self.check_alignas_not_weaker(ty, alignas_align)?;
        let gnu_set = req_align > alignas_align;
        // An over-alignment attribute in the type-specifier position
        // (`struct {...} __attribute__((aligned(16))) *p`) raises the pointee
        // type's alignment; a pointer object holds its own pointer-aligned
        // value, so neither it nor a typedef-carried alignment applies.
        let obj_is_pointer = is_pointer_ty(ty);
        let type_align = if obj_is_pointer {
            0
        } else {
            base_type_align.max(0)
        };
        // A variable-level GNU `aligned(N)` sets the declared alignment,
        // replacing both a typedef-carried value and the type's own; an
        // `_Alignas` request raises the natural alignment only. The typedef
        // value alone stands as given, raising or lowering.
        let obj_align = if req_align == 0 {
            type_align
        } else if gnu_set || type_align > 0 {
            req_align
        } else {
            req_align.max(self.align_of_type(ty) as i64)
        };
        // Placement keeps the type's attribute-free alignment as a floor
        // even where the declared alignment is lower.
        let floor = if gnu_set {
            self.unattributed_align_of(ty)
        } else {
            self.align_of_type(ty)
        } as i64;
        let auto_align = if is_static || obj_is_pointer {
            0
        } else {
            core::cmp::max(obj_align, floor)
        };
        // Any alignment above the 8-byte frame slot -- requested or derived
        // from the type, `__int128` and 16-aligned aggregates included --
        // goes to the over-aligned region. `auto_align` is 0 for a static
        // local and for a pointer object, so neither reaches it however wide
        // the attribute.
        // TODO: fp is 16-aligned on every target, so a 16-aligned object
        // could take an even fp-relative slot instead; the region costs it
        // the inliner's frame pooling and the coalescer's slot sharing.
        let region_auto = auto_align > 8;
        if auto_align > super::MAX_FRAME_ALIGN {
            return Err(self.compile_err(
                Code::LIMIT,
                format!(
                    "requested alignment {auto_align} exceeds the maximum for an \
                 automatic object ({}); use static storage",
                    super::MAX_FRAME_ALIGN
                ),
            ));
        }
        // A static local, or the pointee alignment a type-position attribute
        // carries, is placed like a file-scope object.
        if req_align.max(type_align) > crate::badc_codegen::target::MAX_STATIC_ALIGN as i64 {
            return Err(self.compile_err(
                Code::LIMIT,
                format!(
                    "requested alignment {} exceeds the supported maximum of {}",
                    req_align.max(type_align),
                    crate::badc_codegen::target::MAX_STATIC_ALIGN
                ),
            ));
        }
        Ok(DeclAlign {
            req_align,
            type_align,
            obj_align,
            auto_align,
            region_auto,
            gnu_set,
        })
    }

    /// C11 6.7.5p4: an `_Alignas` specifier weaker than the declared type's
    /// alignment is a constraint violation. A variable-level GNU
    /// `aligned(N)` carries no such rule and is not checked here.
    pub(super) fn check_alignas_not_weaker(
        &mut self,
        ty: i64,
        alignas_align: i64,
    ) -> Result<(), C5Error> {
        let natural = self.align_of_type(ty) as i64;
        if alignas_align > 0 && alignas_align < natural {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                format!(
                    "requested alignment {alignas_align} is less than the minimum \
                 alignment {natural} of the declared type"
                ),
            ));
        }
        Ok(())
    }

    /// Placement alignment of a block-scope static: the widest of the
    /// declarator request, the type's natural alignment, and an
    /// `aligned(N)` type attribute on the base. Records it on the symbol
    /// and raises the unit's `.data` alignment to match.
    /// Run the byte-count stores of the variable-length arrays the type
    /// `idx` was just declared with points to, where the declaration is
    /// reached. C99 6.7.5.2p2 gives a variably modified type only to an
    /// identifier with no linkage, so an `extern` one is refused.
    pub(super) fn emit_vm_bound_stores(
        &mut self,
        idx: usize,
        is_extern: bool,
    ) -> Result<(), C5Error> {
        let stores = core::mem::take(&mut self.pending.vm_bound_stores);
        if stores.is_empty() {
            return Ok(());
        }
        if is_extern {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "an object with linkage cannot have a variably modified type",
            ));
        }
        let pos = self.ast_src_pos();
        for store in stores {
            self.ast
                .push_stmt(super::super::ast::Stmt::Expr(store), pos);
        }
        self.note_jump_barrier(idx, super::jumps::VM_TYPE);
        Ok(())
    }

    /// Record an over-aligned automatic object's frame slot so it is placed
    /// in the over-aligned frame region. A variable-length array's storage is
    /// carved by a 16-byte-rounded sp move, so an alignment up to 16 is
    /// already met; above it the `Decl::Vla` just pushed carries it.
    pub(super) fn record_over_aligned_local(
        &mut self,
        loc_idx: usize,
        ty: i64,
        auto_align: i64,
    ) -> Result<(), C5Error> {
        if self.symbols[loc_idx].is_vla {
            let vla = self.ast.decls.iter_mut().rev().find_map(|d| match d {
                super::super::ast::Decl::Vla { sym, align, .. } if *sym as usize == loc_idx => {
                    Some(align)
                }
                _ => None,
            });
            if let Some(align) = vla.filter(|_| auto_align > 16) {
                *align = auto_align as u32;
            }
            return Ok(());
        }
        let slot = self.symbols[loc_idx].val;
        let asz = self.symbols[loc_idx].array_size;
        let size = self.local_storage_slots(ty, asz) * 8;
        self.func_over_aligned.push((slot, auto_align, size));
        Ok(())
    }

    /// Reserve the frame slots of an automatic object no declarator names:
    /// a compound literal (C99 6.5.2.5p5) or the body's copy of a by-value
    /// aggregate parameter. A type alignment above the 8-byte slot places
    /// it in the over-aligned frame region as a named declarator's object.
    pub(super) fn reserve_object_slots(&mut self, ty: i64, slots: i64) -> Result<i64, C5Error> {
        let slots = slots.max(1);
        let slot = self.reserve_slots(slots);
        let align = self.align_of_type(ty) as i64;
        if align > 8 {
            if align > super::MAX_FRAME_ALIGN {
                return Err(self.compile_err(
                    Code::LIMIT,
                    format!(
                        "requested alignment {align} exceeds the maximum for an \
                     automatic object ({}); use static storage",
                        super::MAX_FRAME_ALIGN
                    ),
                ));
            }
            self.func_over_aligned.push((slot, align, slots * 8));
        }
        Ok(slot)
    }

    pub(super) fn record_multi_cell_temp(&mut self, slot: i64, cells: i64, ty: i64) {
        self.multi_cell_temps.push((slot, cells));
        let facts = crate::badc_codegen::types::ssp_classify(&self.structs, ty, 0, false, &|t| {
            self.size_of_type(t)
        });
        if facts.has_array && !self.array_temps.contains(&slot) {
            self.array_temps.push(slot);
        }
        if self.is_register_vector(ty) && !self.vector_temps.contains(&slot) {
            self.vector_temps.push(slot);
        }
    }

    /// Whether `ty` is a vector that a register of the target holds.
    pub(super) fn is_register_vector(&self, ty: i64) -> bool {
        crate::badc_codegen::types::is_vector_ty(&self.structs, ty)
            && self.size_of_type(ty) <= self.target.vector_register_bytes() as usize
    }

    /// Parse one declaration inside a function body: the declaration
    /// specifiers, then a comma-separated declarator list each with an
    /// optional initializer. The innermost open scope -- `block_scopes`
    /// when a nested block or `for`-init level is open, the
    /// function-body scope (shared with the parameters, C99 6.2.1p4)
    /// otherwise -- receives the bindings and the saved outer state its
    /// exit restores. The attributes the item led with are already on
    /// `pending.attrs`.
    pub(super) fn parse_local_decl(&mut self) -> Result<(), C5Error> {
        let decays = self.register_decays.len();
        self.parse_local_declarators()?;
        self.check_register_decays(decays)
    }

    fn parse_local_declarators(&mut self) -> Result<(), C5Error> {
        let mut is_static = false;
        let mut is_extern = false;
        let mut is_thread_local = false;
        let mut is_constexpr = false;
        let mut saw_specifier = false;
        let mut qual_bits: i64 = 0;
        self.pending.base_is_const = false;
        let _ = self.take_base_spelling();
        self.pending.saw_register_storage = false;
        saw_specifier |= self.consume_local_decl_specifiers(
            &mut is_static,
            &mut is_extern,
            &mut is_thread_local,
            &mut is_constexpr,
            &mut qual_bits,
        )?;
        // C11 6.7.1: a block-scope thread-local has static storage duration.
        if is_thread_local && !is_extern {
            is_static = true;
        }
        // Implicit int (`register n = ...;`), gated on an explicit specifier
        // so a mistyped type name still surfaces as an error.
        let (base, implicit_int) = if !self.lex_is_type_start() && saw_specifier {
            (Ty::Int as i64, true)
        } else {
            let base = self.parse_decl_base_type()?;
            (base, core::mem::take(&mut self.pending.base_implicit_int))
        };
        // C99 6.7.1: specifiers may also trail the type (`int const y;`).
        self.consume_local_decl_specifiers(
            &mut is_static,
            &mut is_extern,
            &mut is_thread_local,
            &mut is_constexpr,
            &mut qual_bits,
        )?;
        if is_constexpr {
            self.validate_constexpr_storage_classes(is_extern, is_thread_local, false)?;
        }
        if is_thread_local && !is_extern {
            is_static = true;
        }
        // A dllimport object is declared, never defined, here.
        if self.pending.attrs.dllimport.is_some()
            && !is_static
            && self.target.binary_format() == crate::badc_codegen::target::BinaryFormat::Pe
        {
            is_extern = true;
        }
        self.check_atomic_base(qual_bits, base)?;
        let lbt = self.quals.apply_qual_bits(base, qual_bits);
        self.record_atomic_type(lbt);
        self.adopt_base_addr_space(lbt);
        let base_spelling = self.take_base_spelling();
        let base_enum_tag = self.pending.base_enum_tag.take();
        // A typedef-carried type alignment applies to every declarator of
        // this declaration; an initializer's own type parses (casts,
        // `sizeof`) reset the pending carrier, so capture it once here.
        let base_type_align = self.pending.type_align;
        // A function-pointer typedef base type contributes its lineage to
        // every declarator (`fn_t a, b;`), but per-declarator symbol
        // creation consumes the carriers, so re-seed them each iteration.
        let base_fn_ptr_indirection = self.pending.fn_ptr_indirection;
        let base_fn_ptr_ret_indirection = self.pending.fn_ptr_ret_indirection;
        let base_is_function_type = self.pending.base_is_function_type;
        let base_fn_type = self.pending.fn_ptr_type.clone();
        let spec_attrs = self.pending.attrs.clone();
        // An initializer may hold declarations of its own (a statement
        // expression), so the declaration takes the flag before any.
        let single_declarator = core::mem::take(&mut self.pending.auto_type_single_declarator);
        while self.lex.tk != ';' {
            self.pending.attrs = spec_attrs.clone();
            self.pending.fn_ptr_indirection = base_fn_ptr_indirection;
            self.pending.fn_ptr_ret_indirection = base_fn_ptr_ret_indirection;
            self.pending.base_is_function_type = base_is_function_type;
            self.pending.fn_ptr_type = base_fn_type.clone();
            // Any declarator of the list may declare a function (C99 6.7p1).
            let base = super::redeclaration::Spelled {
                ty: lbt,
                enum_tag: base_enum_tag,
            };
            let declarator_at = self.site();
            if let Some(fn_idx) = self.try_parse_block_fn_prototype(base, is_static)? {
                if is_constexpr {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "`constexpr` is not permitted on a block-scope function declaration",
                    ));
                }
                if implicit_int {
                    let what = super::decl_base::ImplicitInt::Declarator(fn_idx);
                    self.report_implicit_int(what, declarator_at)?;
                }
                self.accept_declarator_separator()?;
                continue;
            }
            // C99 6.7.6.2: a non-constant dimension here is a VLA. Save
            // and restore rather than set and clear: evaluating an outer
            // dimension can parse a nested block declaration (a statement
            // expression inside the dimension), and that inner declarator
            // must not clear the outer one's flag.
            let saved_vla = core::mem::replace(&mut self.pending.vla_allowed, true);
            // Filled by a declarator group holding its entity's own list.
            self.pending.fn_params = None;
            let (loc_idx, ty, mut array_size, mut zero_len) = self.parse_named_declarator(lbt)?;
            let name_at = self
                .pending
                .declarator_name_at
                .unwrap_or_else(|| self.site());
            self.pending.vla_allowed = saved_vla;
            self.emit_vm_bound_stores(loc_idx, is_extern)?;
            let (mut ty, array_size_vla) = self.vla_typed_object(ty, array_size)?;
            array_size = array_size_vla;
            if is_constexpr {
                ty = self.quals.add_object_const(ty);
            }
            if implicit_int {
                let what = super::decl_base::ImplicitInt::Declarator(loc_idx);
                self.report_implicit_int(what, declarator_at)?;
            }
            self.pending.attrs.transparent_union = false;
            // C99 6.7.1p5 + 6.9.1: a declarator of bare function type (a
            // function-TYPE typedef with no pointer level) declares a
            // function, not an object; classifying it as data would make a
            // use of the name load code bytes. Bind it as
            // `try_parse_block_fn_prototype` binds the `name(params)` form.
            let spelled = super::redeclaration::Spelled {
                ty,
                enum_tag: base_enum_tag,
            };
            if self.bind_bare_function_declarator(loc_idx, spelled, is_static)?
                || self.bind_grouped_function_declarator(loc_idx, spelled, is_static)?
            {
                continue;
            }
            let (asm_reg, asm_label) =
                self.parse_register_asm_binding(loc_idx, is_static, is_extern)?;
            let cleanup_fn = self.pending.attrs.cleanup.take();
            let uninitialized = core::mem::take(&mut self.pending.attrs.uninitialized);
            // Take the fn-pointer carriers before any initializer is parsed:
            // an initializer cast runs a base-type parse that clears them,
            // which would drop a variadic fn-pointer's prototype.
            let fn_type = self.take_decl_fn_type()?;
            let fn_ptr_indirection = self.pending.fn_ptr_indirection.take().unwrap_or(0);
            let fn_ptr_ret_indirection = core::mem::take(&mut self.pending.fn_ptr_ret_indirection);
            // C99 6.7.7p3: an array typedef contributes its dimension only
            // when no derivation of the declarator applied to it; `A *p`
            // points to the array. Peek without clearing so the rest of the
            // comma list keeps it. An alias of unknown size (`-1`) leaves
            // the size to the initializer, and a zero-length one is empty.
            let typedef_dim = self.pending.typedef_base_array_size;
            self.check_array_elem_align(array_size, ty, typedef_dim, base_type_align)?;
            if typedef_dim != 0 && array_size == 0 && !self.pending.base_array_taken {
                array_size = typedef_dim;
                zero_len = self.pending.typedef_base_zero_len;
                self.apply_typedef_array_dims(loc_idx);
            }
            self.ty = ty;

            // C99 6.2.1p4 / 6.2.2p4: a block-scope `extern` names the
            // file-scope entity. An existing `Glo`/`Fun` binding is that
            // entity already; any other state of the name (unbound, local,
            // parameter, enum constant, typedef) is saved and restored, with
            // in-scope references routed through `block_extern_refs`.
            let prior_class = self.symbols[loc_idx].class;
            let convert_extern =
                is_extern && prior_class != Token::Glo as i64 && prior_class != Token::Fun as i64;

            // An extern naming an existing entity declares nothing new, so
            // none of the per-declarator writes below apply to it.
            let rebinds_slot = !is_extern || convert_extern;

            // C99 6.7p3: an identifier with no linkage is declared once per
            // scope. An `extern` redeclaration has linkage and is exempt.
            if !is_extern && self.binds_in_current_scope(loc_idx) {
                return Err(Self::error_at_loc(
                    Code::INVALID_DECLARATION,
                    self.loc_of(&self.lex.file, name_at),
                    "duplicate local definition",
                ));
            }
            // Save the outer binding of any name this declarator rebinds; an
            // extern naming an existing entity writes nothing to restore.
            if rebinds_slot {
                self.save_scope_binding(loc_idx);
                self.symbols[loc_idx].binding.register_storage = self.pending.saw_register_storage;
            }
            // A block-scope `extern` that hides a binding without linkage
            // names the entity outside, with its assembler name.
            if convert_extern {
                self.symbols[loc_idx].asm_name = self.linked_asm_name(loc_idx);
            }
            if let Some(label) = asm_label {
                self.set_asm_label(loc_idx, label)?;
                if convert_extern {
                    self.keep_linked_asm_name(loc_idx);
                }
            }
            if self.pending.attrs.maybe_unused {
                self.symbols[loc_idx].binding.maybe_unused = true;
            }
            self.settle_deprecated(Some(loc_idx));

            // C99 6.7p7: an object declared with no linkage must have a
            // complete type by the end of its declarator; an enum used
            // before its definition is incomplete (6.7.2.3p2). A block-scope
            // `extern` has linkage and declares no object, so it is exempt.
            let sve = self.sve_type_of(ty).is_some();
            if sve && (is_static || is_extern) {
                let name = self.symbols[loc_idx].name.clone();
                return Err(self.sizeless_object_err("object", &name, ty, true));
            }
            if !sve && !is_extern && self.incomplete_aggregate_tag(ty).is_some() {
                let name = self.symbols[loc_idx].name.clone();
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("object `{name}` has incomplete type"),
                ));
            }
            // An array of unknown size is completed by its initializer
            // (C99 6.7.8p22) and by nothing else.
            if !is_extern && array_size == -1 && !zero_len && self.lex.tk != Token::Assign {
                let name = self.symbols[loc_idx].name.clone();
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("array `{name}` has no size and no initializer to complete it"),
                ));
            }

            // C99 6.7.5.2p2: an object of variable-length array type has no
            // linkage and automatic storage duration.
            if array_size == super::VLA_ARRAY_SIZE && (is_static || is_extern) {
                let name = self.symbols[loc_idx].name.clone();
                let what = if is_extern {
                    "linkage"
                } else {
                    "static storage duration"
                };
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    format!("variable-length array `{name}` may not have {what}"),
                ));
            }
            if is_extern {
                let bounds = self.declared_bounds(loc_idx, array_size, zero_len);
                let spelled = super::redeclaration::Spelled {
                    ty,
                    enum_tag: base_enum_tag,
                };
                let leads_to = fn_type.clone().filter(|_| fn_ptr_indirection > 0);
                let declared = super::redeclaration::DeclaredType::Object(
                    spelled,
                    bounds,
                    leads_to.map(|f| (f, fn_ptr_indirection)),
                );
                let claim = super::redeclaration::LinkClaim::Prior;
                self.declare_linked(loc_idx, declared, self.lex.line, is_thread_local, claim)?;
            }
            // A block-scope `extern` allocates no storage (C11 6.7.5).
            let decl_align = if is_extern {
                None
            } else {
                Some(self.resolve_decl_align(ty, is_static, base_type_align)?)
            };

            // The function type the object points to is part of its type,
            // which the initializer reads: it may name the object (C99
            // 6.2.1p7) and converts to it. Written unconditionally, so a
            // reused slot leaks no stale lineage from an outer binding.
            if rebinds_slot {
                self.symbols[loc_idx].fn_ptr_indirection = fn_ptr_indirection;
                self.symbols[loc_idx].fn_ptr_ret_indirection = fn_ptr_ret_indirection;
                self.symbols[loc_idx].fn_type = fn_type.unwrap_or_default();
            }
            self.bind_local_declarator(&LocalDeclarator {
                name_at,
                loc_idx,
                ty,
                enum_tag: base_enum_tag,
                array_size,
                zero_len,
                is_static,
                is_extern,
                is_thread_local,
                is_constexpr,
                convert_extern,
                uninitialized,
                asm_reg,
                base_spelling,
                decl_align,
            })?;
            // `T x[]` whose initializer resolved to zero elements keeps its
            // array-ness; written after the initializer fixed the count.
            if rebinds_slot {
                self.symbols[loc_idx].is_zero_len_array =
                    array_size == -1 && self.symbols[loc_idx].array_size == 0;
            }

            // After the binding is final (the automatic branch reset
            // `was_referenced`). The attribute requires automatic storage,
            // so a static / extern declarator's cleanup is inert.
            if let Some(fn_sym) = cleanup_fn
                && !is_static
                && !is_extern
            {
                self.register_cleanup_var(loc_idx, fn_sym);
            }

            if single_declarator && self.lex.tk == ',' {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    "`__auto_type` declaration takes a single declarator",
                ));
            }
            self.accept_declarator_separator()?;
        }
        self.next()?;
        Ok(())
    }

    pub(super) fn set_decl_site(&mut self, idx: usize, at: Site) {
        let (file, in_user) = (self.intern_source_file() as u32, self.in_user_source());
        self.decl_count += 1;
        let b = &mut self.symbols[idx].binding;
        b.set_decl_site(at);
        (b.decl_file, b.decl_in_user_source) = (file, in_user);
        b.decl_seq = self.decl_count;
    }

    /// Bind one block-scope declarator to storage: a block-scope `extern`
    /// names an entity and reserves nothing (C11 6.7.5), a `static` takes a
    /// `.data` or thread-local slot, and an automatic object takes a frame
    /// slot and its initializer.
    fn bind_local_declarator(&mut self, d: &LocalDeclarator) -> Result<(), C5Error> {
        if d.is_extern {
            if d.convert_extern {
                self.symbols[d.loc_idx].class = Token::Glo as i64;
                self.symbols[d.loc_idx].type_ = d.ty;
                self.symbols[d.loc_idx].incomplete_enum_tag = d.enum_tag;
                self.symbols[d.loc_idx].binding.decl_spelling = self.decl_spelling(d.base_spelling);
                self.set_decl_site(d.loc_idx, d.name_at);
                // Record the dimension so a subscript sees an array
                // (6.7.6.2). `-1` (unsized `extern T name[];`) is kept as
                // at file scope: an incomplete array still decays to a
                // pointer, while 0 would read the name as a scalar.
                self.symbols[d.loc_idx].array_size = d.array_size;
                // Carry no in-unit offset and leave `is_extern_decl` /
                // `linkage` untouched so the restore is exact.
                self.symbols[d.loc_idx].val = 0;
                self.symbols[d.loc_idx].block_extern_active = true;
                self.symbols[d.loc_idx].scoped_obj_decl = true;
                self.symbols[d.loc_idx].is_thread_local = d.is_thread_local;
            }
            // `weak` / `visibility("hidden")` are not part of the shadow
            // snapshot, so they reach the symbol table past the scope.
            self.apply_symbol_attributes(d.loc_idx)?;
            self.apply_dllimport(d.loc_idx, Default::default())?;
        } else if d.is_static {
            let internal = super::dllimport::DllImportDecl {
                internal: true,
                ..Default::default()
            };
            self.apply_dllimport(d.loc_idx, internal)?;
            self.symbols[d.loc_idx].class = Token::Glo as i64;
            self.symbols[d.loc_idx].type_ = d.ty;
            self.symbols[d.loc_idx].incomplete_enum_tag = d.enum_tag;
            self.symbols[d.loc_idx].binding.decl_spelling = self.decl_spelling(d.base_spelling);
            self.set_decl_site(d.loc_idx, d.name_at);
            self.symbols[d.loc_idx].is_thread_local = d.is_thread_local;
            // C99 6.2.2p6: the block-scope object has no linkage; an
            // outer extern declaration's mark must not classify it.
            self.symbols[d.loc_idx].is_extern_decl = false;
            // C99 6.2.4p3: static storage, block scope. The function-body
            // scope's restore pass is gated on class `Loc`, which a
            // static local no longer carries, so mark it; a nested block
            // unbinds it from its own shadow stack instead.
            self.symbols[d.loc_idx].is_scope_bound |= self.block_scopes.is_empty();
            // A `static const` integer folds its `.data` value into a
            // later constant expression, so `char buf[N * 2 + 1]` is a
            // fixed array rather than a VLA. Static storage plus a const
            // object type also makes the initializer the value for the
            // whole execution, as at file scope.
            let object_const = d.is_constexpr || self.declared_object_is_const(d.ty);
            self.symbols[d.loc_idx].is_constexpr = d.is_constexpr;
            self.symbols[d.loc_idx].is_const_qualified = object_const
                && d.array_size == 0
                && (crate::badc_codegen::types::is_integer_scalar_ty(d.ty)
                    || (d.is_constexpr
                        && (crate::badc_codegen::types::is_floating_scalar(d.ty)
                            || crate::badc_codegen::types::is_pointer_ty(d.ty))));
            self.symbols[d.loc_idx].storage_is_const = object_const;
            if d.is_constexpr {
                let restrict_qual = d.base_spelling.base_restrict || d.base_spelling.outer_restrict;
                self.validate_constexpr_object_type(d.ty, d.array_size, restrict_qual)?;
                if self.lex.tk != Token::Assign {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "`constexpr` object declaration requires an initializer",
                    ));
                }
            }
            if let Some(a) = &d.decl_align {
                self.apply_static_local_align(d.loc_idx, d.ty, a);
                // Declared object alignment for `__alignof__` on the
                // name; distinct from the placement above, which never
                // drops below the natural alignment.
                self.symbols[d.loc_idx].type_align = a.obj_align.max(0);
            }
            use crate::c5::segment_pragma::SegKind;
            let initialized = self.lex.tk == Token::Assign;
            let kind = match initialized {
                true if object_const => SegKind::Const,
                true => SegKind::Data,
                false => SegKind::Bss,
            };
            self.static_duration_init += 1;
            if d.is_constexpr {
                self.constexpr_init += 1;
            }
            let zig_from = self.zig_block_init_from();
            let r = self.allocate_static_local(d.loc_idx, d.ty, d.array_size);
            if d.is_constexpr {
                self.constexpr_init -= 1;
            }
            self.static_duration_init -= 1;
            r?;
            self.push_block_static_record(d.loc_idx, d.ty, initialized)?;
            if let Some(record) = self.symbols[d.loc_idx].entity_record
                && !self.symbols[d.loc_idx].is_thread_local
            {
                self.place_by_segment_pragma(record as usize, kind);
            }
            let init = self.zig_block_static_init(d.loc_idx, d.ty, zig_from);
            self.ast_emit_static_local_decl(d.loc_idx as u32, init);
        } else {
            // TR 18037 5.1.2 (GNU C named address spaces): an object
            // in `__seg_gs` / `__seg_fs` needs static storage; a
            // frame slot has no segment.
            if crate::badc_codegen::types::segment_of_object_ty(d.ty).is_some() {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "a named address space requires static storage",
                ));
            }
            self.symbols[d.loc_idx].class = Token::Loc as i64;
            self.symbols[d.loc_idx].type_ = d.ty;
            self.symbols[d.loc_idx].incomplete_enum_tag = d.enum_tag;
            self.symbols[d.loc_idx].binding.decl_spelling = self.decl_spelling(d.base_spelling);
            self.set_decl_site(d.loc_idx, d.name_at);
            // Unconditional write so a reused symbol slot does not leak
            // a stale binding from an outer name.
            self.symbols[d.loc_idx].asm_register = d.asm_reg;
            // Declared object alignment for `__alignof__` on the name.
            // Unconditional for the same slot-reuse reason; written
            // before the initializer parse, which may itself take
            // `__alignof__` of the name.
            self.symbols[d.loc_idx].type_align = d
                .decl_align
                .as_ref()
                .map(|a| a.obj_align.max(0))
                .unwrap_or(0);
            self.check_register_asm_init(d.asm_reg)?;
            // A `const` scalar arithmetic auto local with a constant
            // initializer records its value for the case-label /
            // `static_assert` fold (see `const_object_fold`).
            // Unconditional write so a reused slot leaks no stale
            // value from an outer binding.
            self.symbols[d.loc_idx].const_object_value = None;
            self.symbols[d.loc_idx].is_constexpr = d.is_constexpr;
            self.symbols[d.loc_idx].constexpr_image_offset = None;
            if d.is_constexpr {
                let restrict_qual = d.base_spelling.base_restrict || d.base_spelling.outer_restrict;
                self.validate_constexpr_object_type(d.ty, d.array_size, restrict_qual)?;
                if self.lex.tk != Token::Assign {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "`constexpr` object declaration requires an initializer",
                    ));
                }
                if d.array_size == 0
                    && !crate::badc_codegen::types::is_struct_value_ty(d.ty)
                    && (crate::badc_codegen::types::is_integer_scalar_ty(d.ty)
                        || crate::badc_codegen::types::is_floating_scalar(d.ty)
                        || crate::badc_codegen::types::is_pointer_ty(d.ty))
                {
                    self.symbols[d.loc_idx].const_object_value =
                        Some(self.fold_constexpr_local_scalar(d.ty)?);
                }
            } else if self.declared_object_is_const(d.ty)
                && d.array_size == 0
                && d.asm_reg.is_none()
                && !crate::badc_codegen::types::is_volatile_ty(d.ty)
                && (crate::badc_codegen::types::is_integer_scalar_ty(d.ty)
                    || crate::badc_codegen::types::is_floating_scalar(d.ty))
                && self.lex.tk == Token::Assign
            {
                self.symbols[d.loc_idx].const_object_value =
                    self.try_fold_const_object_init(d.ty)?;
            }
            // `-ftrivial-auto-var-init` covers the object unless the
            // program opted it out or bound it to a register.
            let fill = if d.uninitialized || d.asm_reg.is_some() {
                None
            } else {
                self.auto_var_init.fill_byte()
            };
            // This declaration can sit inside an enclosing aggregate's
            // element initializer (an element that is a statement
            // expression), so keep the carriers reentrant.
            let saved = self.take_pending_local_carriers();
            if d.is_constexpr {
                self.constexpr_init += 1;
            }
            let r = self.allocate_local_with_init(d.loc_idx, d.ty, d.array_size, d.zero_len, fill);
            if d.is_constexpr {
                self.constexpr_init -= 1;
            }
            let r = if r.is_ok()
                && d.is_constexpr
                && (d.array_size != 0 || crate::badc_codegen::types::is_struct_value_ty(d.ty))
            {
                if !self.pending_local_runtime_elements.is_empty() {
                    Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` initializer must be a constant expression",
                    ))
                } else {
                    match self.pending_local_aggregate_ast {
                        Some(super::super::ast::LocalInitPrelude::Template {
                            src_data_off,
                            ..
                        }) => {
                            self.symbols[d.loc_idx].constexpr_image_offset =
                                Some(src_data_off as usize);
                        }
                        Some(super::super::ast::LocalInitPrelude::Fill { byte, size_bytes }) => {
                            let n = size_bytes as usize;
                            let off = self.stage_template_bytes(n);
                            if byte != 0 {
                                self.data[off..off + n].fill(byte);
                            }
                            self.symbols[d.loc_idx].constexpr_image_offset = Some(off);
                        }
                        None => {}
                    }
                    Ok(())
                }
            } else {
                r
            };
            if r.is_ok() {
                self.finalize_local_init(d.loc_idx);
            }
            self.restore_pending_local_carriers(saved);
            r?;
            // C11 6.7.5: an automatic object aligned past the 8-byte
            // frame slot goes in the over-aligned frame region, recorded
            // now that its slot is assigned.
            if let Some(a) = d.decl_align.as_ref().filter(|a| a.region_auto) {
                self.record_over_aligned_local(d.loc_idx, d.ty, a.auto_align)?;
            }
        }
        Ok(())
    }

    /// Consume a run of storage-class specifiers, function specifiers and
    /// type qualifiers, folding them into the declaration's accumulators.
    /// C99 6.7.1 lets them appear before or after the type specifier, so
    /// the caller runs this on both sides of the base-type parse. Returns
    /// whether the run consumed anything.
    fn consume_local_decl_specifiers(
        &mut self,
        is_static: &mut bool,
        is_extern: &mut bool,
        is_thread_local: &mut bool,
        is_constexpr: &mut bool,
        qual_bits: &mut i64,
    ) -> Result<bool, C5Error> {
        let mut saw = false;
        while self.lex.tk == Token::Extern
            || self.lex.tk == Token::Static
            || self.lex.tk == Token::ThreadLocal
            || self.lex.tk == Token::Constexpr
            || self.lex.tk == Token::FuncSpec
            || self.lex.tk == Token::Noreturn
            || self.lex.tk == Token::TypeQual
        {
            if self.lex.tk == Token::Noreturn {
                self.pending.attrs.noreturn = true;
            }
            if self.lex.tk == Token::Static {
                *is_static = true;
            }
            if self.lex.tk == Token::Extern {
                *is_extern = true;
            }
            if self.lex.tk == Token::ThreadLocal {
                *is_thread_local = true;
            }
            if self.lex.tk == Token::Constexpr {
                *is_constexpr = true;
            }
            if self.lex_is_register_storage() {
                self.pending.saw_register_storage = true;
            }
            // `volatile` qualifies the type (C99 6.7.3); `const` is recorded
            // out of band for value folding.
            *qual_bits |= self.lex_qualifier_bits();
            self.pending.base_is_const |= self.lex_is_const_qual();
            self.pending.spell_base_restrict |= self.lex_is_restrict_qual();
            self.pending.spell_base_const |= self.lex_is_const_qual();
            saw = true;
            self.next()?;
        }
        Ok(saw)
    }

    /// An object declared with a variable-length array type (through a
    /// variably modified typedef, C99 6.7.7p3) is a variable-length array
    /// of the type's length: its element type and the `VLA_ARRAY_SIZE`
    /// marker, the element count read back from the byte count the type's
    /// slot holds. Any other declarator passes through.
    fn vla_typed_object(&mut self, ty: i64, array_size: i64) -> Result<(i64, i64), C5Error> {
        use super::super::ast::Expr;
        let Some(slot) = self.vla_value_slot(ty) else {
            return Ok((ty, array_size));
        };
        // An array of such elements is itself a variable-length array: its
        // declarator gave the count, which scales the elements' byte count.
        if array_size == super::VLA_ARRAY_SIZE {
            return Ok((ty, array_size));
        }
        if array_size != 0 {
            if array_size < 0 {
                return Err(self.unknown_size_element_err());
            }
            let pos = self.ast_src_pos();
            let size_t = self.size_t_ty();
            let count = Expr::IntLit {
                val: array_size,
                ty: size_t,
            };
            self.pending.vla_dim_expr = Some(self.ast.push_expr(count, pos));
            return Ok((ty, super::VLA_ARRAY_SIZE));
        }
        let elem = self.structs[crate::badc_codegen::types::struct_id_of(ty)].fields[0].ty;
        let size_t = self.size_t_ty();
        let pos = self.ast_src_pos();
        let bytes = self.ast.push_expr(Expr::VlaSizeof { size_slot: slot }, pos);
        let elem_size = self.element_bytes(elem);
        let count = self.ast.push_expr(
            Expr::Binary {
                op: crate::badc_codegen::ir::BinOp::Divu,
                lhs: bytes,
                rhs: elem_size,
                ty: size_t,
            },
            pos,
        );
        self.pending.vla_dim_expr = Some(count);
        Ok((elem, super::VLA_ARRAY_SIZE))
    }

    /// C99 6.7.6.2 variable-length array local. Reserves two hidden
    /// frame slots -- the runtime base pointer and the runtime byte
    /// count -- and records a `Decl::Vla`; the walker allocates the
    /// storage from the per-frame alloca arena. The array is not
    /// promotable and its storage is reclaimed on block exit by the
    /// scope bracket `parse_block_stmt` emits.
    fn allocate_vla_local(
        &mut self,
        loc_idx: usize,
        elem_ty: i64,
        fill: Option<u8>,
    ) -> Result<(), C5Error> {
        // C99 6.7.8p3: a VLA declaration may not carry an initializer.
        if self.lex.tk == Token::Assign {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "a variable-length array may not have an initializer",
            ));
        }
        let dim = match self.pending.vla_dim_expr.take() {
            Some(d) => d,
            None => {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "variable-length array has no dimension",
                ));
            }
        };
        let ptr_slot = self.reserve_slots(1);
        let size_slot = self.reserve_slots(1);
        // An element of variable-length array type has the byte count its
        // slot holds, so the count of bytes is what the dimension scales.
        let (dim, elem_size) = match self.vla_value_slot(elem_ty) {
            Some(_) => {
                let bytes = self.element_bytes(elem_ty);
                let ty = self.size_t_ty();
                let pos = self.ast_src_pos();
                let op = crate::badc_codegen::ir::BinOp::Mul;
                let mul = super::super::ast::Expr::Binary {
                    op,
                    lhs: dim,
                    rhs: bytes,
                    ty,
                };
                let dim = self.ast.push_expr(mul, pos);
                (dim, 1)
            }
            None => (dim, self.size_of_type(elem_ty) as i64),
        };
        self.check_vla_bound(dim, elem_size as u64);
        let s = &mut self.symbols[loc_idx];
        s.is_vla = true;
        s.type_ = elem_ty;
        s.array_size = 0;
        s.vla_ptr_slot = ptr_slot;
        s.vla_size_slot = size_slot;
        s.binding.was_written = true;
        s.binding.address_escaped = true;
        self.func_vla_decls += 1;
        self.note_jump_barrier(loc_idx, super::jumps::VM_TYPE);
        // The VLA storage comes from the per-frame alloca arena, so the
        // function reserves the arena and its bookkeeping slot.
        self.uses_alloca_in_current_fn = true;
        self.ast_emit_vla_decl(super::super::ast::Decl::Vla {
            sym: loc_idx as u32,
            elem_size,
            ptr_slot,
            size_slot,
            dim,
            fill,
            align: 0,
        });
        Ok(())
    }

    /// An automatic object of an SVE type: storage of the vector length
    /// (an eighth of it for a predicate) from the alloca arena, as a
    /// variable-length array's, its base in a hidden slot. An initializer
    /// is an SVE value of the same type, assigned after the allocation.
    fn allocate_sve_local(
        &mut self,
        loc_idx: usize,
        ty: i64,
        sve: crate::badc_codegen::types::SveType,
    ) -> Result<(), C5Error> {
        use super::super::ast::Expr;
        use crate::badc_codegen::op::Intrinsic;
        let ptr_slot = self.reserve_slots(1);
        let size_slot = self.reserve_slots(1);
        let kind = match sve {
            crate::badc_codegen::types::SveType::Predicate => Intrinsic::SvePlBytes,
            crate::badc_codegen::types::SveType::Vector { .. } => Intrinsic::SveVlBytes,
        };
        let pos = self.ast_src_pos();
        let size_ty = self.size_t_ty();
        let dim = self.ast.push_expr(
            Expr::Intrinsic {
                kind: kind as i64,
                args: alloc::vec::Vec::new(),
                ty: size_ty,
            },
            pos,
        );
        let s = &mut self.symbols[loc_idx];
        s.is_vla = true;
        s.type_ = ty;
        s.array_size = 0;
        s.vla_ptr_slot = ptr_slot;
        s.vla_size_slot = size_slot;
        s.binding.was_written = true;
        s.binding.address_escaped = true;
        self.func_vla_decls += 1;
        // The storage is allocated where the declaration runs, so no jump
        // may skip it.
        self.note_jump_barrier(loc_idx, "an SVE type");
        self.uses_alloca_in_current_fn = true;
        self.ast_emit_vla_decl(super::super::ast::Decl::Vla {
            sym: loc_idx as u32,
            elem_size: 1,
            ptr_slot,
            size_slot,
            dim,
            fill: None,
            align: 0,
        });
        if self.lex.tk != Token::Assign {
            return Ok(());
        }
        self.next()?;
        let lhs = self.ast_emit_vla_base(ptr_slot, ty);
        let rhs = self.parse_sve_operand(ty, "initializer")?;
        let pos = self.ast_src_pos();
        self.ast_acc = Some(self.ast.push_expr(Expr::Assign { lhs, rhs, ty }, pos));
        self.ast_emit_expr_stmt();
        Ok(())
    }

    /// The rows of `inner_dims` an array of unknown size of `elem_ty` takes
    /// from the brace list at the current `{`: as many as its fill reaches
    /// (C99 6.7.8p20-p22). The fill skips the values over a scratch data
    /// tail with a row for each entry and is rolled back with what it
    /// reported and the literals it named; a list it rejects keeps that bound.
    pub(super) fn struct_array_init_rows(
        &mut self,
        elem_ty: i64,
        inner_dims: &[i64],
    ) -> Result<i64, C5Error> {
        debug_assert!(self.lex.tk == '{');
        let items = self.lex.count_top_level_items_in_array() as i64;
        let bound = self.designated_array_count(items, 1, None)?.max(items);
        let span = inner_dims.iter().product::<i64>().max(1);
        let cp = self.mark_parse();
        let measuring = core::mem::replace(&mut self.measuring_init, true);
        let scratch = self.data.len();
        let bytes = (bound * span) as usize * self.size_of_type(elem_ty);
        self.data.resize(scratch + bytes, 0);
        let mut dims = alloc::vec![bound];
        dims.extend_from_slice(inner_dims);
        let reached = self
            .next()
            .and_then(|()| self.collect_struct_array_entries(elem_ty, scratch as i64, &dims));
        self.measuring_init = measuring;
        self.rewind_parse(cp);
        Ok(reached.map_or(bound, |high| (high + span - 1) / span))
    }

    /// Stage the constant image of an array-of-aggregate compound literal
    /// over `rows` outer elements and Mcpy its `bytes` into frame slot
    /// `slot`. The block is reserved before the list is parsed: an
    /// element's string-literal field appends to the data segment and
    /// would otherwise shift the elements after it. Omitted positions
    /// keep the zero fill (C99 6.7.8p21).
    fn stage_struct_array_literal(
        &mut self,
        slot: i64,
        elem_ty: i64,
        rows: i64,
        inner_dims: &[i64],
        bytes: usize,
    ) -> Result<(), C5Error> {
        let staged = self.stage_template_bytes(bytes);
        let mut dims = alloc::vec::Vec::with_capacity(inner_dims.len() + 1);
        dims.push(rows);
        dims.extend_from_slice(inner_dims);
        self.collect_struct_array_data(elem_ty, staged as i64, &dims)?;
        self.emit_local_array_init(slot, staged, bytes);
        Ok(())
    }

    /// Try to fold a `const` scalar arithmetic auto local's initializer
    /// to a constant of the declared type, the value the case-label /
    /// `static_assert` fold reads. The lexer is at the `=`;
    /// the parse is speculative and fully rolled back so the normal
    /// initializer path re-parses and emits the store. `None` when the
    /// initializer is not a constant arithmetic expression (a runtime
    /// value, an address, a string literal).
    fn try_fold_const_object_init(
        &mut self,
        ty: i64,
    ) -> Result<Option<crate::badc_codegen::symbol::ConstObjectValue>, C5Error> {
        use super::const_expr::ConstVal;
        use crate::badc_codegen::symbol::ConstObjectValue;
        let cp = self.mark_parse();
        self.next()?; // `=`
        // C99 6.7.8p11: a scalar initializer may be brace-wrapped.
        let braced = self.lex.tk == '{';
        if braced {
            self.next()?;
        }
        // Chains fold too (`const unsigned a = 5; const unsigned b = a;`),
        // so the recording parse runs with the object fold enabled.
        self.const_object_fold += 1;
        let v = self.parse_const_expr_cond_val();
        self.const_object_fold -= 1;
        let mut ended = v.is_ok();
        if ended && braced {
            if self.lex.tk == ',' {
                ended = self.next().is_ok();
            }
            ended = ended && self.lex.tk == '}' && self.next().is_ok();
        }
        ended = ended && (self.lex.tk == ',' || self.lex.tk == ';');
        let rec = match v {
            Ok(val) if ended => match val {
                // An `Int` carrying a pointer type is a staged address
                // (a string literal's data offset), not a value.
                ConstVal::Int { ty: vty, .. } if is_pointer_ty(vty) => None,
                ConstVal::Int { .. } | ConstVal::Float { .. } => {
                    if crate::badc_codegen::types::is_floating_scalar(ty) {
                        Some(ConstObjectValue::FloatBits(self.float_image(val, ty)))
                    } else {
                        // Convert to the declared type (C99 6.7.8p11).
                        let bytes = self.size_of_type(ty);
                        let is_bool =
                            crate::badc_codegen::types::strip_unsigned(ty) == Ty::Bool as i64;
                        Some(ConstObjectValue::Int(
                            crate::badc_codegen::types::narrow_const_int(
                                bytes,
                                crate::badc_codegen::types::is_unsigned_ty(ty),
                                is_bool,
                                val.as_i128(),
                            ) as i64,
                        ))
                    }
                }
                _ => None,
            },
            _ => None,
        };
        self.pending.const_expr_nonconst = false;
        self.rewind_parse(cp);
        Ok(rec)
    }

    /// Fold a block-scope `constexpr` scalar initializer, enforcing C23
    /// 6.7.10 constant-expression and representability constraints. Restores
    /// the lexer checkpoint so the normal initializer path still emits the
    /// automatic frame store.
    fn fold_constexpr_local_scalar(
        &mut self,
        ty: i64,
    ) -> Result<crate::badc_codegen::symbol::ConstObjectValue, C5Error> {
        use crate::badc_codegen::symbol::ConstObjectValue;
        let cp = self.mark_parse();
        self.next()?; // `=`
        let braced = self.lex.tk == '{';
        if braced {
            self.next()?;
        }
        let v = self.parse_const_expr_cond_val();
        let val = match v {
            Ok(val) => {
                if braced {
                    if self.lex.tk == ',' {
                        self.next()?;
                    }
                    if self.lex.tk != '}' {
                        self.rewind_parse(cp);
                        return Err(self.compile_err(
                            Code::CONSTANT_EXPRESSION,
                            "`constexpr` scalar initializer must be a single constant expression",
                        ));
                    }
                    self.next()?;
                }
                if self.lex.tk != ',' && self.lex.tk != ';' {
                    self.rewind_parse(cp);
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        "`constexpr` initializer must be a constant expression",
                    ));
                }
                val
            }
            Err(e) => {
                self.rewind_parse(cp);
                return Err(e);
            }
        };
        if let Err(e) = self.check_constexpr_representable(&val, ty) {
            self.rewind_parse(cp);
            return Err(e);
        }
        let rec = if is_pointer_ty(ty) {
            ConstObjectValue::Int(0)
        } else if crate::badc_codegen::types::is_floating_scalar(ty) {
            ConstObjectValue::FloatBits(self.float_image(val, ty))
        } else {
            let bytes = self.size_of_type(ty);
            let is_bool = crate::badc_codegen::types::strip_unsigned(ty) == Ty::Bool as i64;
            ConstObjectValue::Int(crate::badc_codegen::types::narrow_const_int(
                bytes,
                crate::badc_codegen::types::is_unsigned_ty(ty),
                is_bool,
                val.as_i128(),
            ) as i64)
        };
        self.pending.const_expr_nonconst = false;
        self.rewind_parse(cp);
        Ok(rec)
    }

    /// Reserve frame storage for a local declarator and emit any
    /// initializer that follows, in three shapes: a non-array object of
    /// `slots_of_type(ty)` slots, a known-size array, and a
    /// deferred-size array whose initializer settles the dimension
    /// before the storage is reserved. C99 6.7.8p21 zero-fills the
    /// positions an initializer leaves; an uninitialized object keeps
    /// whatever the frame held, subject to
    /// `-ftrivial-auto-var-init`.
    pub(super) fn allocate_local_with_init(
        &mut self,
        loc_idx: usize,
        ty: i64,
        declared_array_size: i64,
        zero_len: bool,
        fill: Option<u8>,
    ) -> Result<(), C5Error> {
        if declared_array_size == super::VLA_ARRAY_SIZE {
            return self.allocate_vla_local(loc_idx, ty, fill);
        }
        if let Some(sve) = self.sve_type_of(ty) {
            return self.allocate_sve_local(loc_idx, ty, sve);
        }
        // C99 6.7.9: an initializer at the declaration site counts
        // as a store from the perspective of the dead-store
        // analysis. Mark before parsing the initializer so
        // every shape below (scalar, array, struct, deferred-
        // size) routes through the same flag without per-branch
        // bookkeeping.
        if self.lex.tk == Token::Assign {
            self.symbols[loc_idx].binding.was_written = true;
            self.record_local_store(loc_idx, self.site());
        }
        if declared_array_size == -1 {
            return self.allocate_deferred_size_local(loc_idx, ty, zero_len, fill);
        }

        self.symbols[loc_idx].array_size = declared_array_size;
        self.symbols[loc_idx].val =
            self.reserve_slots(self.local_storage_slots(ty, declared_array_size));

        if self.lex.tk == Token::Assign {
            self.next()?;
            let local_val = self.symbols[loc_idx].val;
            if declared_array_size > 0 {
                let var_name = self.symbols[loc_idx].name.clone();
                // Known-size local array of structs:
                // `struct T xs[N] = { {...}, ... };`. C99 6.7.8p18
                // lets each element be a brace-enclosed
                // initializer; the `collect_array_initializer`
                // path handles scalar / string elements, not
                // nested struct braces. Stage each element's
                // bytes in `self.data` and Mcpy the block into
                // the local slot.
                if self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{' {
                    return self.init_local_struct_array(
                        loc_idx,
                        ty,
                        declared_array_size,
                        local_val,
                        &var_name,
                    );
                }
                // C99 6.7.8 lets auto-storage local arrays carry
                // initializers with non-constant expressions
                // ("dynamic initialization"). The pre-scan looks
                // for any identifier referring to a Loc symbol or
                // any indexed / called / address-taken shape that
                // can't fold at compile time; if found, switch to
                // the per-element runtime store path. Pure-constant
                // initializers keep the Mcpy-from-data fast path
                // and the staged on-disk image stays compact.
                let elem_size = self.size_of_type(ty);
                let full_bytes = elem_size * declared_array_size as usize;
                if self.zig_keeps_init()
                    && self.inner_dims_of(loc_idx).is_empty()
                    && self
                        .zig_string_stores(ty, Some(declared_array_size as usize))?
                        .is_some()
                {
                    return Ok(());
                }
                if self.lex.tk == '{'
                    && (self.zig_keeps_init() || self.array_init_needs_runtime()?)
                {
                    // C99 6.7.9p21: trailing positions in a
                    // partially-initialized array receive
                    // static-storage zero-init. Seed the slot
                    // with a Mcpy from a staged zero block
                    // before the per-element runtime stores
                    // overlay the explicit prefix.
                    let zero_off = self.stage_template_bytes(full_bytes);
                    self.emit_local_array_init(local_val, zero_off, full_bytes);
                    let inner = self.inner_dims_of(loc_idx);
                    self.emit_local_array_init_runtime(
                        local_val,
                        0,
                        (ty, self.elem_fn_type(loc_idx)),
                        declared_array_size,
                        &inner,
                        &var_name,
                    )?;
                    return Ok(());
                }
                self.pending.init_inner_dims = self.inner_dims_of(loc_idx);
                self.pending.init_target_array_size = declared_array_size;
                let elements = self.collect_array_initializer(ty, self.elem_fn_type(loc_idx))?;
                let init_count = elements.len();
                let max = declared_array_size as usize;
                if init_count > max {
                    return Err(self.compile_err(
                        Code::INVALID_INITIALIZER,
                        format!(
                            "too many initializers for array `{}` ({} > {})",
                            var_name, init_count, max
                        ),
                    ));
                }
                let (start_addr, packed_bytes) = self.pack_initializer_into_data(ty, &elements)?;
                // C99 6.7.9p21: when the brace list specifies
                // fewer elements than the declared dimension, the
                // remaining positions receive static-storage
                // zero-init. Pad the staged block with zeros so
                // the single Mcpy covers the entire array.
                let total_bytes = if packed_bytes < full_bytes {
                    for _ in 0..(full_bytes - packed_bytes) {
                        self.data.push(0);
                    }
                    full_bytes
                } else {
                    packed_bytes
                };
                self.emit_local_array_init(local_val, start_addr, total_bytes);
            } else if self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{' {
                // Local struct value with brace-list initializer.
                // C99 6.7.8p13: every entry may be a non-constant
                // expression. Pre-scan the brace list; if all
                // entries fold to compile-time constants, stage
                // the bytes in `self.data` and Mcpy them into the
                // local slot (fast, single transfer). Otherwise
                // first Mcpy zeros into the slot to implement the
                // "omitted fields are zero" rule (6.7.8p19), then
                // emit per-field runtime stores for each entry.
                let sid = struct_id_of(ty);
                let needs_runtime = self.zig_keeps_init() || self.struct_init_needs_runtime()?;
                let elem_size = self.size_of_type(ty);
                let staged_off = self.stage_template_bytes(elem_size);
                if needs_runtime {
                    self.emit_local_array_init(local_val, staged_off, elem_size);
                    self.emit_struct_runtime_at(local_val, 0, sid, true)?;
                } else {
                    self.collect_struct_initializer(sid, staged_off as i64)?;
                    self.emit_local_array_init(local_val, staged_off, elem_size);
                }
            } else {
                let target_fn = self.object_fn_type(loc_idx);
                self.emit_local_init_store(local_val, ty, target_fn)?;
            }
        } else {
            self.emit_auto_var_fill(loc_idx, ty, declared_array_size > 0, fill);
        }
        Ok(())
    }

    /// A deferred-size automatic array (`T x[] = ...`): the element count
    /// comes from the initializer, so the frame slot is reserved after it is
    /// parsed (C99 6.7.8p22). Also covers the GNU `T x[0]` and the
    /// initializer-less `T x[]` a declarator completes to one element;
    /// `zero_len` tells the first from the second.
    fn allocate_deferred_size_local(
        &mut self,
        loc_idx: usize,
        ty: i64,
        zero_len: bool,
        fill: Option<u8>,
    ) -> Result<(), C5Error> {
        if self.lex.tk != Token::Assign {
            debug_assert!(
                zero_len,
                "`T x[]` with no initializer is rejected at its declarator"
            );
            // GNU C zero-length array `T x[0]`: a complete type holding no
            // elements, so `sizeof` is 0. Used by compile-time-assert
            // idioms such as `char ok[-offsetof(type, f)]` and by
            // conditionally-empty buffers whose guards read
            // `sizeof(buf) != 0`. Recorded with the same zero-count
            // encoding `T x[] = {}` uses; a slot is still reserved so
            // the object has an address of its own. `T x[]` with no
            // initializer was rejected at its declarator.
            self.symbols[loc_idx].array_size = 0;
            self.symbols[loc_idx].is_zero_len_array = true;
            self.symbols[loc_idx].val = self.reserve_slots(self.local_storage_slots(ty, 1));
            self.emit_auto_var_fill(loc_idx, ty, true, fill);
            return Ok(());
        }
        self.next()?;
        // Deferred-size local array of structs: `struct T xs[] = { {...}, ... };`.
        // Stage each element in self.data, count them, then
        // reserve one stack frame slot block and Mcpy the
        // staged bytes into it.
        if self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{' {
            // Local deferred-size struct array. Same
            // scan-then-pre-allocate sequence as the
            // file-scope path so an element's string-literal
            // field doesn't shift the next element off its
            // expected offset.
            let elem_size = self.size_of_type(ty);
            // C99 6.7.8p13: an automatic-storage struct array may
            // carry non-constant element initializers (`&local`, a
            // call, an indexed read). The constant stage-into-data +
            // Mcpy path below cannot represent those, so route to the
            // per-element runtime store path the known-size branch
            // uses. Mirrors the `struct V xs[N] = { ... }` handling.
            // Elements below a deferred outer dimension: for `T xs[][M]`
            // the list fills rows of `inner_dim` elements, as many as it
            // reaches (C99 6.7.8p22), within the storage of a bound.
            let inner_dims: alloc::vec::Vec<i64> = self.symbols[loc_idx]
                .array_dims
                .get(1..)
                .map(|s| s.to_vec())
                .unwrap_or_default();
            let inner_dim: i64 = inner_dims.iter().product::<i64>().max(1);
            let bound = self.struct_array_init_rows(ty, &inner_dims)?;
            let total = bound * inner_dim;
            let rows_of = |reached: i64| (reached + inner_dim - 1) / inner_dim;
            if self.zig_keeps_init() || self.struct_init_needs_runtime()? {
                self.symbols[loc_idx].val = self.reserve_slots(self.local_storage_slots(ty, total));
                let local_val = self.symbols[loc_idx].val;
                let var_name = self.symbols[loc_idx].name.clone();
                // Zero the whole slot (6.7.8p19 omitted-entries rule),
                // then overlay each element's explicit fields through
                // the shared runtime walker.
                let zero_off = self.stage_template_bytes(total as usize * elem_size);
                self.emit_local_array_init(local_val, zero_off, total as usize * elem_size);
                let reached = self.emit_local_array_init_runtime(
                    local_val,
                    0,
                    (ty, None),
                    total,
                    &inner_dims,
                    &var_name,
                )?;
                let rows = rows_of(reached);
                self.symbols[loc_idx].array_size = rows * inner_dim;
                if let Some(first) = self.symbols[loc_idx].array_dims.first_mut()
                    && *first == 0
                {
                    *first = rows;
                }
                return Ok(());
            }
            // Reserve the staged block before consuming `{`: lexing the
            // first element token may append a string literal's bytes,
            // whose parser-added NUL must land right after them, not
            // inside or past the block.
            let staged_off = self.stage_template_bytes((total * elem_size as i64) as usize);
            let mut dims = alloc::vec::Vec::with_capacity(inner_dims.len() + 1);
            dims.push(bound);
            dims.extend_from_slice(&inner_dims);
            self.consume(b'{', "array initializer must start with `{`")?;
            let rows = rows_of(self.collect_struct_array_entries(ty, staged_off as i64, &dims)?);
            let total = rows * inner_dim;
            self.symbols[loc_idx].array_size = total;
            self.symbols[loc_idx].val = self.reserve_slots(self.local_storage_slots(ty, total));
            let local_val = self.symbols[loc_idx].val;
            self.emit_local_array_init(local_val, staged_off, elem_size * total as usize);
            if let Some(first) = self.symbols[loc_idx].array_dims.first_mut()
                && *first == 0
            {
                *first = rows;
            }
            return Ok(());
        }
        // Deferred-size local scalar / pointer array. Pre-scan
        // the brace list to learn the element count (so storage
        // can be reserved before parsing each element) and
        // whether any element is non-constant. The latter
        // routes through the per-element runtime store path
        // required by C99 6.7.8p13 -- automatic-storage
        // arrays may carry non-constant initializers, with
        // each element initialized as if by assignment in
        // declaration order.
        if self.zig_keeps_init()
            && self.inner_dims_of(loc_idx).is_empty()
            && let Some(n) = self.zig_string_stores(ty, None)?
        {
            self.symbols[loc_idx].array_size = n as i64;
            self.symbols[loc_idx].val = self.reserve_slots(self.local_storage_slots(ty, n as i64));
            return Ok(());
        }
        if self.lex.tk == '{' {
            let (scan_count, needs_runtime) = self.scan_array_init()?;
            if needs_runtime || self.zig_keeps_init() {
                // C99 6.7.8p22: `[N]` / `[lo ... hi]` designators can
                // push the size past the positional entry count; a row
                // of a multi-dimensional array counts once per entry.
                let inner = self.inner_dims_of(loc_idx);
                let inner_span: i64 = inner.iter().product::<i64>().max(1);
                let fallback = if inner_span > 1 { 0 } else { scan_count };
                let string_rows = self.string_rows(ty, &inner);
                let rows = self.designated_array_count(fallback, inner_span, string_rows)?;
                let final_size = rows * inner_span;
                self.symbols[loc_idx].array_size = final_size;
                self.symbols[loc_idx].val =
                    self.reserve_slots(self.local_storage_slots(ty, final_size));
                let local_val = self.symbols[loc_idx].val;
                let var_name = self.symbols[loc_idx].name.clone();
                // C99 6.7.8p21: positions a designator skips receive
                // static-storage zero-init. Seed the slot from a staged
                // zero block before the per-element stores.
                let full_bytes = self.size_of_type(ty) * final_size.max(0) as usize;
                let zero_off = self.stage_template_bytes(full_bytes);
                self.emit_local_array_init(local_val, zero_off, full_bytes);
                self.emit_local_array_init_runtime(
                    local_val,
                    0,
                    (ty, self.elem_fn_type(loc_idx)),
                    final_size,
                    &inner,
                    &var_name,
                )?;
                return Ok(());
            }
            // Constant path: keep matching the legacy flow
            // exactly -- allocate from the parsed element count
            // (mirrors `let final_size = elements.len()` below)
            // rather than the pre-scanned count, so behavior is
            // identical to before this fix when no runtime
            // expressions are present.
        }
        let inner_dims = self.inner_dims_of(loc_idx);
        self.pending.init_inner_dims = inner_dims.clone();
        let mut elements = self.collect_array_initializer(ty, self.elem_fn_type(loc_idx))?;
        let final_size = Self::deferred_array_count(&mut elements, &inner_dims);
        self.symbols[loc_idx].array_size = final_size;
        self.symbols[loc_idx].val = self.reserve_slots(self.local_storage_slots(ty, final_size));
        let local_val = self.symbols[loc_idx].val;
        let (start_addr, total_bytes) = self.pack_initializer_into_data(ty, &elements)?;
        self.emit_local_array_init(local_val, start_addr, total_bytes);
        Ok(())
    }

    /// A known-size automatic array of aggregates:
    /// `struct T xs[N] = { {...}, ... };`. C99 6.7.8p18 lets each element be
    /// brace-enclosed and 6.7.8p20 lets the braces be elided; the staged
    /// template is copied into the frame slot, with per-element stores where
    /// an entry is not a constant.
    fn init_local_struct_array(
        &mut self,
        loc_idx: usize,
        ty: i64,
        declared_array_size: i64,
        local_val: i64,
        var_name: &str,
    ) -> Result<(), C5Error> {
        let elem_size = self.size_of_type(ty);
        // Pre-scan each element's brace list: if any
        // value isn't a compile-time constant, take
        // the per-field runtime store path. Mirrors
        // the single-struct branch below.
        // The struct-init scan walks balanced braces
        // with a depth counter, so a `{ {...}, {...} }`
        // outer brace list works the same way as a
        // single-struct `{ ... }` initializer.
        let needs_runtime = self.zig_keeps_init() || self.struct_init_needs_runtime()?;
        let staged_off = self.stage_template_bytes(declared_array_size as usize * elem_size);
        if needs_runtime {
            // Zero the entire array slot in one Mcpy
            // (the "omitted entries are zero" rule of
            // 6.7.8p19), then walk the brace list and
            // emit per-element runtime stores into
            // `&local + i*elem_size + field.offset`.
            self.emit_local_array_init(
                local_val,
                staged_off,
                elem_size * declared_array_size as usize,
            );
            // The shared runtime walker recurses per inner
            // dimension and dispatches struct elements, so a
            // multi-dimensional struct array fills row by row.
            let inner = self.inner_dims_of(loc_idx);
            self.emit_local_array_init_runtime(
                local_val,
                0,
                (ty, None),
                declared_array_size,
                &inner,
                var_name,
            )?;
            return Ok(());
        }
        // The constant image goes through the static walker: a
        // multi-dimensional array's dimensions, designators and brace
        // elision are laid out as for a static object (C99 6.7.8).
        let mut dims = self.inner_dims_of(loc_idx);
        let inner_product: i64 = dims.iter().product::<i64>().max(1);
        dims.insert(0, declared_array_size / inner_product);
        self.next()?; // consume outer `{`
        self.collect_struct_array_entries(ty, staged_off as i64, &dims)?;
        self.emit_local_array_init(
            local_val,
            staged_off,
            elem_size * declared_array_size as usize,
        );
        Ok(())
    }

    /// Supply the initializer `-ftrivial-auto-var-init` gives an object
    /// declared without one: `fill` repeated over every byte. A scalar
    /// that fits a register takes it as a literal of its own type, so the
    /// slot stays as promotable as under a written initializer; an array,
    /// an aggregate, a vector or a `long double` wider than f64 takes the
    /// byte fill of `LocalInit::Fill`.
    fn emit_auto_var_fill(&mut self, loc_idx: usize, ty: i64, is_array: bool, fill: Option<u8>) {
        use super::super::ast::{Expr, LocalInitPrelude};
        let Some(byte) = fill else {
            return;
        };
        let elem_size = self.size_of_type(ty) as i64;
        let size = if is_array {
            elem_size * self.symbols[loc_idx].array_size
        } else {
            elem_size
        };
        if size <= 0 {
            return;
        }
        let repeat =
            |width: i64| -> u64 { (0..width).fold(0u64, |acc, _| (acc << 8) | u64::from(byte)) };
        let wide_long_double = is_long_double_ty(ty)
            && self.target.long_double() != crate::badc_codegen::target::LongDoubleKind::F64;
        let scalar = !is_array
            && size <= 8
            && !is_struct_value_ty(ty)
            && !is_vector_ty(&self.structs, ty)
            && !wide_long_double;
        if !scalar {
            self.mark_emit_other();
            self.pending_local_aggregate_ast = Some(LocalInitPrelude::Fill {
                byte,
                size_bytes: size,
            });
            return;
        }
        let expr = if is_float_ty(ty) {
            // The walker narrows the f64 image back to f32; a bit pattern
            // that is a finite f32 round-trips exactly.
            let bits = (f32::from_bits(repeat(4) as u32) as f64).to_bits();
            Expr::FloatLit { bits, ty }
        } else if is_floating_scalar(ty) {
            Expr::FloatLit {
                bits: repeat(8),
                ty,
            }
        } else {
            Expr::IntLit {
                val: repeat(size) as i64,
                ty,
            }
        };
        let pos = self.ast_src_pos();
        self.pending_local_init_ast = Some(self.ast.push_expr(expr, pos));
    }

    /// Parse a C99 6.5.2.5 block-scope compound literal `(type){ init }`
    /// with the cursor on the `{` and the `(type)` already parsed: `t` is
    /// the element, scalar or struct type and `array_dims` the bracket
    /// counts outermost first, empty for a non-array literal and
    /// `array_dims[0] == -1` for the size-from-initializer form. The
    /// literal is an unnamed object with automatic storage (6.5.2.5p5),
    /// so it takes an anonymous frame slot; the emitted
    /// `Expr::CompoundLiteral` yields its address for an array or struct
    /// (6.3.2.1p3) and the loaded value for a scalar.
    // The literal's three outputs come from one multi-branch decision;
    // binding them to its value folds that chain into a tuple expression.
    #[allow(clippy::needless_late_init)]
    pub(super) fn parse_block_compound_literal(
        &mut self,
        (t, elem_fn): (i64, Option<(crate::badc_codegen::symbol::FnType, i64)>),
        array_dims: &[i64],
    ) -> Result<(), C5Error> {
        // A compound literal reuses the three pending-init carriers as
        // scratch for its own initializer (drained below). When it appears
        // as a field / element value of an enclosing aggregate that is
        // itself accumulating runtime stores (`T t = { .a = v, .p =
        // &(P){...} }`), the enclosing declaration's carriers must survive:
        // save them here and restore before returning so the fields
        // written before the literal are not dropped. C99 6.5.2.5: the
        // literal is a distinct object, not part of the enclosing one.
        let saved_carriers = self.take_pending_local_carriers();
        self.pending.init_inner_dims = alloc::vec::Vec::new();

        // A compound literal yields its value through `ast_acc` (the
        // `Expr::CompoundLiteral` built below) and its element AST
        // through `pending_local_runtime_elements`; it must not net
        // change the parser-side vstack. The runtime field fill uses
        // transient `ast_psh`/`ast_assign` pairs whose dual-emit
        // bookkeeping can leave residual entries. When the literal is
        // parsed as a sub-expression (e.g. the right operand of a
        // binary operator), those residual entries would otherwise sit
        // on top of the caller's pushed left operand, so the wrapping
        // operator would pop the wrong vstack slot. Restore the depth
        // before returning.
        let vstack_depth = self.ast_vstack.len();

        let value_ty;
        let final_array_size;
        let slot;

        if !array_dims.is_empty() {
            let elem_ty = t;
            let elem_size = self.size_of_type(elem_ty);
            let inner_dims = &array_dims[1..];
            let inner_span: i64 = inner_dims.iter().product::<i64>().max(1);
            // C99 6.5.2.5p3: the literal is an unnamed object with the
            // initializer semantics of a named one, so an aggregate element
            // type takes the declaration's struct-array walk, which counts
            // and fills by element rather than by scalar leaf.
            let elem_is_aggregate = self.is_traversable_aggregate_ty(elem_ty);
            let mut count;
            let mut rows;
            if array_dims[0] == -1 {
                if self.lex.tk != '{' {
                    return Err(self.compile_err(Code::SYNTAX, "`{` expected in compound literal"));
                }
                let needs_runtime;
                if elem_is_aggregate {
                    rows = self.struct_array_init_rows(elem_ty, inner_dims)?;
                    needs_runtime = self.struct_init_needs_runtime()?;
                } else {
                    (rows, needs_runtime) = self.array_literal_rows(elem_ty, inner_dims)?;
                }
                count = rows * inner_span;
                slot =
                    self.reserve_object_slots(elem_ty, self.local_storage_slots(elem_ty, count))?;
                let full = elem_size * count as usize;
                if needs_runtime || self.zig_keeps_init() {
                    let zero_off = self.stage_template_bytes(full);
                    self.emit_local_array_init(slot, zero_off, full);
                    if !self.zig_literal_string(elem_ty, inner_dims, count)? {
                        let reached = self.emit_local_array_init_runtime(
                            slot,
                            0,
                            (elem_ty, elem_fn.clone()),
                            count,
                            inner_dims,
                            "<compound literal>",
                        )?;
                        if elem_is_aggregate {
                            rows = (reached + inner_span - 1) / inner_span;
                            count = rows * inner_span;
                        }
                    }
                } else if elem_is_aggregate {
                    self.stage_struct_array_literal(slot, elem_ty, rows, inner_dims, full)?;
                } else {
                    self.pending.init_inner_dims = inner_dims.to_vec();
                    let elements = self.collect_array_initializer(elem_ty, elem_fn.clone())?;
                    self.store_literal_elements(slot, elem_ty, &elements, count, full)?;
                }
            } else {
                rows = array_dims[0];
                count = rows * inner_span;
                let full = elem_size * count as usize;
                slot =
                    self.reserve_object_slots(elem_ty, self.local_storage_slots(elem_ty, count))?;
                let needs_runtime = self.lex.tk == '{'
                    && (self.zig_keeps_init()
                        || if elem_is_aggregate {
                            self.struct_init_needs_runtime()?
                        } else {
                            self.array_init_needs_runtime()?
                        });
                if needs_runtime {
                    let zero_off = self.stage_template_bytes(full);
                    self.emit_local_array_init(slot, zero_off, full);
                    if !self.zig_literal_string(elem_ty, inner_dims, count)? {
                        self.emit_local_array_init_runtime(
                            slot,
                            0,
                            (elem_ty, elem_fn.clone()),
                            count,
                            inner_dims,
                            "<compound literal>",
                        )?;
                    }
                } else if elem_is_aggregate {
                    // The fill holds the entries to the bound, dropping a
                    // surplus and refusing a designator past it.
                    self.stage_struct_array_literal(slot, elem_ty, rows, inner_dims, full)?;
                } else {
                    self.pending.init_target_array_size = count;
                    self.pending.init_inner_dims = inner_dims.to_vec();
                    let elements = self.collect_array_initializer(elem_ty, elem_fn.clone())?;
                    self.store_literal_elements(slot, elem_ty, &elements, count, full)?;
                }
            }
            final_array_size = count;
            // C99 6.3.2.1p3: an array compound literal used as a value
            // decays to a pointer to its first element -- a row for a
            // multi-dimensional literal.
            value_ty = if inner_dims.is_empty() {
                self.ptr_level(elem_ty)
            } else {
                let rows = self.array_agg_type(elem_ty, inner_dims);
                self.ptr_level(rows)
            };
        } else if self.is_traversable_aggregate_ty(t) {
            let sid = struct_id_of(t);
            let elem_size = self.size_of_type(t);
            let cl_slots = self.slots_of_type(t);
            slot = self.reserve_object_slots(t, cl_slots)?;
            if cl_slots >= 1 {
                self.record_multi_cell_temp(slot, cl_slots, t);
            }
            let needs_runtime = self.zig_keeps_init() || self.struct_init_needs_runtime()?;
            let staged = self.stage_template_bytes(elem_size);
            if needs_runtime {
                self.emit_local_array_init(slot, staged, elem_size);
                self.emit_struct_runtime_at(slot, 0, sid, true)?;
            } else {
                self.collect_struct_initializer(sid, staged as i64)?;
                self.emit_local_array_init(slot, staged, elem_size);
            }
            final_array_size = 0;
            value_ty = t;
        } else {
            // Scalar compound literal `(T){ expr }`.
            slot = self.reserve_object_slots(t, self.slots_of_type(t))?;
            if self.lex.tk != '{' {
                return Err(self.compile_err(Code::SYNTAX, "`{` expected in compound literal"));
            }
            self.next()?;
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            self.check_initializer_expr(t, 0, at)?;
            self.convert_assign_rhs(t);
            self.pending_local_init_ast = self.ast_acc;
            self.accept(',')?;
            if self.lex.tk != '}' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`}` expected to close compound literal")
                );
            }
            self.next()?;
            final_array_size = 0;
            value_ty = t;
        }

        let init = self.drain_pending_local_init();

        // C99 6.5.2.5p5: the literal's storage lasts to the end of the
        // enclosing block. When it is evaluated inside a call argument, an
        // enclosing call's staging recycle must not reclaim its cells.
        self.commit_block_slot(slot);

        self.ast_vstack.truncate(vstack_depth);
        self.ast_emit_compound_literal(slot, t, final_array_size, init);
        // Restore the enclosing declaration's carriers (the literal's own
        // carriers were just drained into `init`).
        self.restore_pending_local_carriers(saved_carriers);
        // C99 6.3.2.1p3 exempts a `sizeof` / `typeof` operand from
        // array-to-pointer conversion, so publish the undecayed extent the
        // way a string literal does; `-1` marks a genuine zero count. A
        // multi-dimensional literal publishes the byte width and dims (the
        // element-count form cannot spell a row-typed pointee).
        if array_dims.len() > 1 {
            self.pending.last_array_decay_bytes = final_array_size * self.size_of_type(t) as i64;
            let inner_span: i64 = array_dims[1..].iter().product::<i64>().max(1);
            let mut dims = alloc::vec::Vec::with_capacity(array_dims.len());
            dims.push(final_array_size / inner_span);
            dims.extend_from_slice(&array_dims[1..]);
            self.pending.last_array_decay_dims = dims;
        } else if !array_dims.is_empty() {
            self.pending.last_array_decay_size = if final_array_size > 0 {
                final_array_size
            } else {
                -1
            };
        } else {
            // A non-array literal is no decayed array, whatever it was initialized from.
            self.drop_operand_array_decay();
        }
        self.ty = value_ty;
        Ok(())
    }

    /// For a translation, a string literal that initializes a
    /// one-dimensional array literal of `count` elements of `elem_ty`, as
    /// the stores of its elements; whether one did.
    fn zig_literal_string(
        &mut self,
        elem_ty: i64,
        inner_dims: &[i64],
        count: i64,
    ) -> Result<bool, C5Error> {
        Ok(self.zig_keeps_init()
            && inner_dims.is_empty()
            && self
                .zig_string_stores(elem_ty, Some(count as usize))?
                .is_some())
    }

    /// Copy a constant array literal's `elements` into its `count`-element
    /// slot at `slot`, zero-padded to `full` bytes (C99 6.7.8p21).
    fn store_literal_elements(
        &mut self,
        slot: i64,
        elem_ty: i64,
        elements: &[(i128, super::initializer::InitElemReloc)],
        count: i64,
        full: usize,
    ) -> Result<(), C5Error> {
        if elements.len() as i64 > count {
            let n = elements.len();
            let text = format!("too many initializers for compound literal ({n} > {count})");
            return Err(self.compile_err(Code::INVALID_INITIALIZER, text));
        }
        let (start, packed) = self.pack_initializer_into_data(elem_ty, elements)?;
        if packed < full {
            self.data.resize(self.data.len() + full - packed, 0);
        }
        self.emit_local_array_init(slot, start, packed.max(full));
        Ok(())
    }

    /// GNU C cast to a union, `(union U)v`: the compound literal `(union
    /// U){ .m = v }` of the member `m` of `v`'s type, the operand just parsed.
    pub(super) fn union_cast_literal(
        &mut self,
        t: i64,
        m: crate::badc_codegen::types::StructField,
    ) -> Result<(), C5Error> {
        use super::super::ast::{
            LocalInit, LocalInitPrelude, RuntimeInitElement, RuntimeInitValue,
        };
        let slots = self.slots_of_type(t);
        let slot = self.reserve_object_slots(t, slots)?;
        self.record_multi_cell_temp(slot, slots.max(1), t);
        self.convert_assign_rhs(m.ty);
        let Some(value) = self.ast_acc else {
            return Err(self.compile_err(Code::INTERNAL, "cast to a union has no operand"));
        };
        let element = RuntimeInitElement {
            offset: m.offset as i64,
            value: RuntimeInitValue::Expr(value),
            ty: m.ty,
            bitfield: None,
        };
        let size_bytes = self.size_of_type(t) as i64;
        let init = LocalInit::Runtime {
            zero_init: Some(LocalInitPrelude::Fill {
                byte: 0,
                size_bytes,
            }),
            elements: alloc::vec![element],
            unions: Default::default(),
        };
        self.commit_block_slot(slot);
        self.ast_emit_compound_literal(slot, t, 0, init);
        // A cast yields a value, which no lvalue path takes.
        self.ast_apply_assign_conv(t);
        self.drop_operand_array_decay();
        self.pending.object_ref = None;
        self.ty = t;
        Ok(())
    }

    /// Number of 8-byte stack slots a local declaration consumes,
    /// honoring an array dimension if present. For non-arrays this
    /// is just `slots_of_type(ty)`; for an array of N Ts the
    /// allocation is rounded up to 8-byte alignment so subsequent
    /// stack frame entries stay aligned.
    pub(super) fn local_storage_slots(&self, ty: i64, array_size: i64) -> i64 {
        if array_size > 0 {
            // The declarator bounded the product at `PTRDIFF_MAX`.
            let bytes = (self.size_of_type(ty) as i64) * array_size;
            bytes / 8 + i64::from(bytes % 8 != 0)
        } else {
            self.slots_of_type(ty)
        }
    }

    /// Inner dimensions (below the outermost) of array symbol `idx`,
    /// for the multi-dim initializer padding path. Empty for scalar /
    /// 1D arrays. The outermost dimension is dropped because the
    /// initializer fills it positionally; the remaining dims size each
    /// nested brace's sub-array.
    pub(super) fn inner_dims_of(&self, idx: usize) -> alloc::vec::Vec<i64> {
        self.symbols[idx]
            .array_dims
            .get(1..)
            .map(|s| s.to_vec())
            .unwrap_or_default()
    }
}

/// Tracks whether the token just consumed can end an operand, which is what
/// tells the binary `&&` from the `&&label` block-address prefix in an
/// initializer pre-scan. A closing `)` ends an operand unless it closed a
/// cast's type name, so paren groups are classified as they open.
struct OperandScan {
    ends: bool,
    /// One flag per open paren: whether the group is a cast's type name.
    parens: alloc::vec::Vec<bool>,
    /// The most recent `(` still needs its group classified.
    unclassified: bool,
    prev_was_sizeof: bool,
}

impl OperandScan {
    fn new() -> Self {
        Self {
            ends: false,
            parens: alloc::vec::Vec::new(),
            unclassified: false,
            prev_was_sizeof: false,
        }
    }

    fn ends_operand(&self) -> bool {
        self.ends
    }

    /// Consume the token at the scan cursor. `typedef_name` is true when it is
    /// an identifier bound to a typedef, which only the symbol table knows.
    fn advance(&mut self, tk: super::super::token::Tok, typedef_name: bool) {
        if self.unclassified {
            if let Some(last) = self.parens.last_mut() {
                *last = crate::c5::token::is_type_start_token(tk) || typedef_name;
            }
            self.unclassified = false;
        }
        if tk == '(' {
            // `sizeof (T)` parenthesises a type name but yields a value, so
            // its `)` ends an operand.
            self.parens.push(false);
            self.unclassified = !self.prev_was_sizeof;
            self.ends = false;
        } else if tk == ')' {
            self.ends = !self.parens.pop().unwrap_or(false);
        } else {
            self.ends = super::super::token::ends_operand(tk);
        }
        self.prev_was_sizeof = tk == Token::Sizeof || tk == Token::Alignof;
    }
}
