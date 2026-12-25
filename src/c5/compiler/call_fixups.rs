//! Code-reloc backpatching and synthetic libc-trampoline emission.
//!
//! Two passes that close out compilation:
//!
//!   * [`Compiler::resolve_code_relocs`] rewrites every recorded
//!     static-initializer function-pointer slot
//!     (`code_relocs` and `tls_code_relocs`) to the originating
//!     symbol's post-body `Symbol::val` using the parallel
//!     `code_reloc_sym_idx` shadow. The native writers walk
//!     `Program::code_relocs` to lay down the per-target dynamic
//!     relocation for each slot.
//!
//!   * [`Compiler::ensure_sys_trampoline_sym`] +
//!     [`Compiler::emit_sys_trampolines`] handle the
//!     "address of a libc function" idiom: there's no compile-time
//!     libc address to fold in, so c5 synthesizes a tiny function
//!     whose body re-pushes its declared params and re-dispatches
//!     through an external call. The synthetic symbol is allocated
//!     lazily on first reference; the bodies are emitted in one
//!     batch after every real function has landed so they never
//!     split a caller mid-emission.

use alloc::format;
use alloc::vec::Vec;

use super::super::lexer;
use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::{is_double_ty, is_float_ty};

impl Compiler {
    /// The relocation of an 8-byte slot at `data_offset` holding `value`,
    /// a constant address of function `sym_idx`: its entry now, which
    /// [`Self::resolve_code_relocs`] updates, and the offset past it.
    fn code_reloc_at(
        &self,
        data_offset: u64,
        sym_idx: usize,
        value: i64,
    ) -> crate::badc_codegen::program::CodeReloc {
        let pc = self.symbols[sym_idx].val;
        crate::badc_codegen::program::CodeReloc {
            data_offset,
            target_ent_pc: pc as u64,
            addend: value.wrapping_sub(pc),
        }
    }

    /// Record the relocation of a static slot holding the address of the
    /// function the binding `sym_idx` denotes.
    pub(super) fn push_code_reloc(
        &mut self,
        tls: bool,
        data_offset: u64,
        sym_idx: usize,
        value: i64,
    ) {
        let sym_idx = self.fn_entity_of(sym_idx);
        let reloc = self.code_reloc_at(data_offset, sym_idx, value);
        let (relocs, syms) = if tls {
            (&mut self.tls_code_relocs, &mut self.tls_code_reloc_sym_idx)
        } else {
            (&mut self.code_relocs, &mut self.code_reloc_sym_idx)
        };
        relocs.push(reloc);
        syms.push(sym_idx);
    }

    /// Rewrite every `code_relocs[i].target_ent_pc` to the
    /// originating symbol's post-body `val`. Walker-tier
    /// `Inst::Call` / `Inst::ImmCode` references read the live
    /// `Symbol::val` directly through `live_fun_val` and need no
    /// post-parse fixup; only the data-segment function-pointer
    /// initializers reach this pass.
    pub(super) fn resolve_code_relocs(&mut self) -> Result<(), C5Error> {
        let symbols = &self.symbols;
        for (relocs, syms, what) in [
            (
                &mut self.code_relocs,
                &self.code_reloc_sym_idx,
                "code_relocs",
            ),
            (
                &mut self.tls_code_relocs,
                &self.tls_code_reloc_sym_idx,
                "tls_code_relocs",
            ),
        ] {
            if relocs.len() != syms.len() {
                return Err(C5Error::internal(format!(
                    "{what} ({}) and its symbol idx list ({}) length mismatch \
                     -- a CodeReloc emitter forgot to record its symbol idx",
                    relocs.len(),
                    syms.len()
                )));
            }
            // The placeholder bytes in `self.data` stay
            // unmodified: the VM and per-target writers walk
            // `code_relocs` and lay down their own bias
            // (`CODE_BASE + target_ent_pc` for the VM; native VA
            // for ELF / Mach-O / PE). They read
            // `target_ent_pc`, not the data bytes.
            for (reloc, &sym_idx) in relocs.iter_mut().zip(syms) {
                reloc.target_ent_pc = symbols[sym_idx].val as u64;
            }
        }
        // A function-pointer initializer (`fp tbl[] = { name };`) may name
        // a function declared `static` and never defined in this unit.
        // Internal linkage means no other unit can supply it, so the
        // reference cannot be resolved; warn rather than reject, with a
        // header hint when the name is known. A function with external
        // linkage is left alone: a prototype satisfies C99 6.7p7 and the
        // definition may live in another unit.
        let mut undeclared: Vec<usize> = Vec::new();
        for &sym_idx in self
            .code_reloc_sym_idx
            .iter()
            .chain(&self.tls_code_reloc_sym_idx)
        {
            let s = &self.symbols[sym_idx];
            if s.class == Token::Fun as i64
                && !s.defined_here
                && s.saw_static_decl
                && !s.is_alias
                && s.val == 0
                && !s.name.is_empty()
            {
                undeclared.push(sym_idx);
            }
        }
        undeclared.sort_unstable();
        undeclared.dedup();
        for sym_idx in undeclared {
            let name = self.symbols[sym_idx].name.clone();
            let at = self.symbols[sym_idx].binding.decl_site();
            let suggestion = self.include_hint(&name);
            self.warn_at(
                Code::UNDEFINED_FUNCTION,
                at,
                alloc::format!(
                    "`{name}` is declared `static` and used as a function in an initializer, but this unit does not define it{suggestion}"
                ),
            );
        }
        Ok(())
    }

    /// Look up (or lazily allocate) the synthetic-symbol idx that
    /// names the Sys-binding's per-call trampoline. Two clients
    /// reach for this:
    ///
    /// * Static initializers that take the address of a libc fn
    ///   (a `dispatch_table[7].pCurrent = fcntl`-style table).
    /// * Bare expression-position references (`fp = readlink;`).
    ///
    /// Both want a callable c5 function-pointer value with the
    /// same call shape as the libc fn. We synthesize it lazily
    /// in [`Self::emit_sys_trampolines`]; here we only ensure a
    /// stable symbol exists that downstream fixups can reference.
    pub(super) fn ensure_sys_trampoline_sym(&mut self, sys_sym_idx: usize) -> usize {
        if let Some(&idx) = self.sys_trampoline_sym.get(&sys_sym_idx) {
            return idx;
        }
        let name = format!("__c5_sys_trampoline_{sys_sym_idx}");
        let hash = lexer::hash_name(name.as_bytes());
        let sym = crate::badc_codegen::symbol::Symbol {
            name,
            token: Token::Id as i64,
            class: Token::Fun as i64,
            type_: self.symbols[sys_sym_idx].type_,
            fn_type: crate::badc_codegen::symbol::FnType {
                params: crate::badc_codegen::symbol::FnParams {
                    types: self.symbols[sys_sym_idx].params().to_vec(),
                    variadic: self.symbols[sys_sym_idx].is_variadic(),
                    ..Default::default()
                },
                ..Default::default()
            },
            val: 0,
            ..Default::default()
        };
        let idx = self.symbols.len();
        self.symbols.push(sym);
        // SymbolIndex must stay in sync with `symbols` -- even
        // for synthetic names that real source code can't reach
        // for. Without this the next user identifier the lexer
        // tries to register lands at a stale `idx` and chains
        // get crossed (and unrelated identifiers vanish). The
        // synthetic name is uniquely numbered so it can't shadow
        // anything user-visible.
        self.symbol_index.record(hash);
        self.sys_trampoline_sym.insert(sys_sym_idx, idx);
        idx
    }

    /// Emit the body of every requested Sys trampoline. Called
    /// after every real function body has been parsed so the
    /// synthesized SSA lands after the user code without
    /// splitting a caller mid-build. Each trampoline is the
    /// shortest possible "re-push args, CallExt, return" sequence:
    ///
    /// ```text
    /// Ent 0
    /// Lea 2  ; first arg slot
    /// Li
    /// Psh
    /// Lea 3  ; second arg slot
    /// Li
    /// Psh
    /// ...    ; one more pair per declared param
    /// JsrExt <binding-idx>
    /// Adj N  ; only if N > 0
    /// Lev
    /// ```
    ///
    /// Variadic bindings take the frameless tail-jump shape
    /// instead: the caller marshalled the tail per the variadic
    /// convention (stack region and, on System V, `al`), which a
    /// forwarding body of fixed arity cannot repack; a `jmp`
    /// passes every register class and the stack through
    /// unchanged.
    pub(super) fn emit_sys_trampolines(&mut self) {
        use crate::badc_codegen::ir::{LoadKind, NO_VALUE};
        use crate::badc_codegen::ssa::build::SsaBuilder;

        let entries: Vec<(usize, usize)> = self
            .sys_trampoline_sym
            .iter()
            .map(|(&sys_idx, &tr_idx)| (sys_idx, tr_idx))
            .collect();
        for (sys_idx, tr_idx) in entries {
            // The unit defined the binding's name after the trampoline
            // was requested: the name is the unit's own function, so the
            // trampoline resolves to its entry instead of a body of its
            // own.
            if self.symbols[sys_idx].class == Token::Fun as i64 {
                self.symbols[tr_idx].val = self.symbols[sys_idx].val;
                self.symbols[tr_idx].defined_here = self.symbols[sys_idx].defined_here;
                continue;
            }
            let ent_pc = self.next_ent_pc;
            self.symbols[tr_idx].val = ent_pc as i64;
            self.sys_trampolines
                .push((ent_pc as u64, self.symbols[sys_idx].val));
            // C99 6.9 has no notion of synthetic helpers, but
            // a trampoline body is emitted into this TU's text,
            // so its symbol is `defined here` for the linker
            // concat: the rebase loop in `linker::link` shifts
            // every `Token::Fun` sym with `defined_here = true`
            // by `text_base[i]` so post-link callers find the
            // body at the post-link ent_pc.
            self.symbols[tr_idx].defined_here = true;

            let fixed_nargs = self.symbols[sys_idx].params().len();
            let is_variadic = self.symbols[sys_idx].is_variadic();
            let binding_idx = self.symbols[sys_idx].val;

            // A trampoline whose libc callee takes or returns a
            // floating-point scalar forwards control with a frameless
            // tail jump rather than the integer forwarding body below.
            // The trampoline is reached only through a function
            // pointer, so the indirect call already placed each
            // argument in the host-ABI register its declared type
            // names (integer and FP alike) and reads the result from
            // the register class the pointer's type names. A
            // `jmp/br [iat]` forwards every register class unchanged.
            // The integer forwarding body routes the libc result
            // through c5's integer return register; for a `float`
            // return that runs a widening `fcvt d0,s0`, and since `s0`
            // and `d0` alias `v0`, the widened double's zero low half
            // overwrites the `s0` the caller reads (C99 6.2.5p10 /
            // AAPCS64 6.4.2: a `float` result occupies `s0`).
            //
            // A variadic binding takes the same tail jump: the caller
            // marshalled the tail per the variadic convention (the
            // stack region on AAPCS64-Darwin, `al` on System V), and
            // only a frameless jump carries that through -- a
            // forwarding body of fixed arity would drop everything
            // past its declared prefix.
            let ret_ty = self.symbols[sys_idx].type_;
            let touches_fp = is_float_ty(ret_ty)
                || is_double_ty(ret_ty)
                || self.symbols[sys_idx]
                    .params()
                    .iter()
                    .any(|&p| is_float_ty(p) || is_double_ty(p));
            if is_variadic || touches_fp {
                let mut sb = SsaBuilder::hand_built(ent_pc, 0, false);
                sb.set_name(alloc::format!("__c5_sys_{}", self.symbols[sys_idx].name));
                sb.alloca_init(0);
                sb.tail_ext(binding_idx);
                let mut func = sb.finish();
                func.end_pc = ent_pc;
                self.synthetic_ssa_funcs.push(func);
                let synth_idx = self.synthetic_ssa_funcs.len() - 1;
                self.next_ent_pc += 1;
                self.synthetic_ssa_funcs[synth_idx].end_pc = self.next_ent_pc;
                continue;
            }

            // Forwarded arg count (variadic bindings took the tail
            // jump above).
            let nargs_ssa = fixed_nargs;
            // The synthesized trampoline's own signature is a
            // fixed-arg host-ABI function: callers reach it via
            // function pointer through `(sys_ptr)open`, which the
            // SysV / AAPCS / win64 ABIs deliver in the integer
            // arg registers regardless of whether the underlying
            // libc callee is variadic. The `is_variadic` flag on
            // the SSA function controls the prologue's arg-pickup
            // shape (c5 stack slots vs host ABI registers) -- the
            // trampoline always wants host ABI. The callee's
            // variadicness is encoded on the binding and
            // re-derived by `Inst::CallExt` lowering, so flipping
            // the trampoline's flag to `false` leaves the libc-
            // side `al = xmm_count` setup intact.
            let mut sb = SsaBuilder::hand_built(ent_pc, nargs_ssa, false);
            // Synthetic trampoline body forwarding to the libc
            // binding `self.symbols[sys_idx].name`; tag the
            // FunctionSsa with a deterministic name so the symbol
            // table and DWARF subprogram DIEs identify it.
            sb.set_name(alloc::format!("__c5_sys_{}", self.symbols[sys_idx].name));
            if self.symbols[sys_idx].is_returns_twice_callee() {
                sb.mark_returns_twice();
            }
            let _alloca = sb.alloca_init(0);
            // Zero-arg and arg-forwarding shapes both flow through
            // the standard `call_ext + return` pair so the codegen
            // emits a matching prologue / epilogue. A bare
            // `Terminator::TailExt` would skip the epilogue --
            // libc's `ret` then pops the trampoline's saved rbp as
            // its return address and the next instruction lands in
            // stack memory.
            let arg_vals: alloc::vec::Vec<_> = (0..nargs_ssa)
                .map(|i| sb.load_local((i + 2) as i64, LoadKind::I64))
                .collect();
            // This forwarding body is reached only for non-FP-touching
            // bindings (the `touches_fp` shapes take the `tail_ext` path
            // above), so the result is integer-classed.
            let r = sb.call_ext(
                binding_idx,
                arg_vals,
                crate::badc_codegen::ir::FpMask::EMPTY,
                false,
            );
            sb.return_(r);
            let mut func = sb.finish();
            // SsaBuilder doesn't know the ent_pc until the
            // PC reservation below runs. Patch `end_pc` after
            // the reservation so the DWARF emitter's per-
            // function range covers the trampoline body.
            func.end_pc = ent_pc; // patched after the reservation
            let _ = NO_VALUE; // keep import non-warning
            self.synthetic_ssa_funcs.push(func);
            let synth_idx = self.synthetic_ssa_funcs.len() - 1;

            // SSA body fully built by SsaBuilder above. Reserve a
            // single PC unit so the trampoline's `end_pc` is
            // strictly greater than `ent_pc`, satisfying the
            // linker / DWARF range invariant.
            self.next_ent_pc += 1;
            self.synthetic_ssa_funcs[synth_idx].end_pc = self.next_ent_pc;
        }
    }
}
