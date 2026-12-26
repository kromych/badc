//! Global / TLS initializer parser: the right-hand side of a
//! static-storage scalar's `=`.
//!
//! What the initializer is comes from `initializer.rs`'s
//! `parse_constant_init_value`, the constant-expression evaluator
//! aggregate elements take, so both contexts accept one grammar. How a
//! scalar slot stores the result stays here: the `.data` / `.tdata`
//! split, the slot width, which relocation list a slot's address
//! constant joins, and the type-mismatch warning.

use crate::badc_codegen::diag::Code;

use super::super::token::Token;
use super::Compiler;
use super::const_expr::ConstVal;
use super::initializer::{InitElemReloc, InitLeaf};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{is_pointer_ty, strip_unsigned};

/// A value's type and the function type it leads to, with its depth.
type TypedFn = (i64, (crate::badc_codegen::symbol::FnType, i64));

impl Compiler {
    /// True when the cast under the cursor applies to a
    /// relocation-bearing leaf (`&x`, a string literal, or a function /
    /// global-array name) rather than an arithmetic value: a reloc leaf
    /// keeps the address-folding path, an arithmetic cast reaches the
    /// const-expr evaluator, which narrows per C99 6.3.1.3. Entered just
    /// inside the cast paren; the lexer is restored before returning.
    pub(super) fn post_cast_is_reloc_leaf(&mut self) -> Result<bool, C5Error> {
        let snap = self.mark_parse();
        let mut depth: i64 = 1;
        while depth > 0 && self.lex.tk != 0 {
            if self.lex.tk == '(' {
                depth += 1;
            } else if self.lex.tk == ')' {
                depth -= 1;
                if depth == 0 {
                    self.next()?;
                    break;
                }
            }
            self.next()?;
        }
        // The leaf may sit behind grouping parens and further casts
        // (`(T)(((U)(fn)))`); skip both to reach it.
        loop {
            if self.lex.tk != '(' {
                break;
            }
            self.next()?;
            if self.lex_is_type_start() {
                let mut d: i64 = 1;
                while d > 0 && self.lex.tk != 0 {
                    if self.lex.tk == '(' {
                        d += 1;
                    } else if self.lex.tk == ')' {
                        d -= 1;
                        if d == 0 {
                            self.next()?;
                            break;
                        }
                    }
                    self.next()?;
                }
            }
        }
        let reloc = self.lex.tk == Token::AndOp
            || self.lex.tk == '"'
            || (self.lex.tk == Token::Id && {
                let c = self.symbols[self.lex.curr_id_idx].class;
                c == Token::Fun as i64
                    || c == Token::Sys as i64
                    || (c == Token::Glo as i64
                        && self.symbols[self.lex.curr_id_idx].array_size != 0)
            });
        self.rewind_parse(snap.clone());
        Ok(reloc)
    }

    /// The type and the function type of a scalar initializer whose whole
    /// form leads to a function: a function designator, `&` of one or of an
    /// object leading to one, or a cast to a type leading to one of a null
    /// pointer constant or such a designator (C99 6.5.4, 6.7.8p11), grouped
    /// in parentheses or not. The cursor and the data are left as they were.
    fn initializer_fn_form(&mut self) -> Result<Option<TypedFn>, C5Error> {
        let snap = self.mark_parse();
        let r = self.initializer_fn_form_at();
        self.rewind_parse(snap.clone());
        r
    }

    fn initializer_fn_form_at(&mut self) -> Result<Option<TypedFn>, C5Error> {
        let mut parens = 0;
        let mut cast = None;
        while self.lex.tk == '(' {
            self.next()?;
            if cast.is_none() && self.lex_is_type_start() {
                let name = self.parse_const_type_name()?;
                if self.lex.tk != ')' {
                    return Ok(None);
                }
                self.next()?;
                cast = Some((name.ty, name.fn_ty));
            } else {
                parens += 1;
            }
        }
        let addr = self.lex.tk == Token::AndOp;
        if addr {
            self.next()?;
        }
        let operand = if self.lex.tk == Token::Id {
            Some(self.lex.curr_id_idx)
        } else if self.lex.tk == Token::Num && cast.is_some() && !addr && self.lex.ival == 0 {
            None
        } else {
            return Ok(None);
        };
        self.next()?;
        while parens > 0 && self.lex.tk == ')' {
            parens -= 1;
            self.next()?;
        }
        if parens != 0 || !self.at_initializer_end() {
            return Ok(None);
        }
        if let Some((ty, f)) = cast {
            return Ok(f.map(|f| (ty, f)));
        }
        let Some(idx) = operand else {
            return Ok(None);
        };
        let s = &self.symbols[idx];
        // A library binding's declaration approximates the platform's.
        if s.class == Token::Sys as i64 {
            return Ok(None);
        }
        let function = s.class == Token::Fun as i64;
        let ty = self.ptr_level(s.type_);
        Ok(match self.symbol_fn(idx) {
            Some((f, _)) if function => Some((ty, (f, 1))),
            Some((f, depth)) if addr => Some((ty, (f, depth + 1))),
            _ => None,
        })
    }

    /// An initializer leading to a function and initializing an object
    /// that leads to one compares the function types (C99 6.7.8p11,
    /// 6.5.16.1p1), which the tags do not record. Returns whether it
    /// compared; the cursor is left where it was.
    pub(super) fn check_designator_initializer(
        &mut self,
        var_ty: i64,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
        at: crate::badc_codegen::diag::Site,
    ) -> Result<bool, C5Error> {
        if target_fn.is_none() {
            return Ok(false);
        }
        let Some((init_ty, init_fn)) = self.initializer_fn_form()? else {
            return Ok(false);
        };
        let what = ("initializer", "declared", "init");
        self.check_fn_pointer_conversion((var_ty, target_fn), (init_ty, &Some(init_fn)), at, what)?;
        Ok(true)
    }

    pub(super) fn id_ends_initializer(&mut self) -> Result<bool, C5Error> {
        let snap = self.lex.snapshot();
        self.next()?;
        let ends = self.at_initializer_end();
        self.restore_lex(snap);
        Ok(ends)
    }

    /// True when the cursor sits on a token that ends a scalar
    /// initializer: the declarator list's `,` / `;`, the `}` of a
    /// `{ value }` wrapper, or the `)` of a parenthesized initializer.
    /// Anything else means the value parsed so far is a sub-operand of a
    /// larger expression.
    pub(super) fn at_initializer_end(&self) -> bool {
        self.lex.tk == ';' || self.lex.tk == ',' || self.lex.tk == '}' || self.lex.tk == ')'
    }

    /// Whether the object `idx` names resolves by name: an `extern` one this
    /// unit has not defined, a block-scope one included (C99 6.2.2p4).
    pub(super) fn names_extern_object(&self, idx: usize) -> bool {
        let t = &self.symbols[idx];
        t.block_extern_active
            || t.is_extern_decl
                && t.linkage == crate::badc_codegen::symbol::Linkage::External
                && !t.has_initializer
    }

    /// Emit the link-time relocation for a data object's address stored
    /// into the 8-byte slot at `var_offset`, where `target_offset` is the
    /// object's byte address plus any constant addend. An undefined
    /// extern resolves by name (`ExternDataReloc`); a defined object
    /// writes its data-segment offset plus a `DataReloc` the writer
    /// patches to the runtime address. `is_thread_local` puts the slot in
    /// the initialization template; the relocation is the same.
    fn emit_addr_reloc(
        &mut self,
        var_offset: i64,
        target_idx: usize,
        target_offset: i64,
        is_thread_local: bool,
    ) -> Result<(), C5Error> {
        if self.constexpr_init > 0 {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "`constexpr` pointer initializer must be a null pointer constant",
            ));
        }
        // `is_thread_local` is the slot's storage, not the target's.
        self.reject_load_time_addr_const(target_idx)?;
        // A block-scope static's address anchors to its emission record;
        // the binding slot is restored at scope exit (see `ast_emit_ident`).
        let target_idx = self.symbols[target_idx]
            .entity_record
            .map_or(target_idx, |r| r as usize);
        self.symbols[target_idx].binding.was_referenced = true;
        if !is_thread_local {
            self.note_init_reloc(var_offset as usize);
        }
        if self.names_extern_object(target_idx) {
            let name = self.symbols[target_idx].link_name().into();
            let reloc = crate::badc_codegen::program::ExternDataReloc {
                data_offset: var_offset as u64,
                symbol_name: name,
                // The symbol's own `val` is a parse-time tentative slot
                // cleared at finalize; the addend is the byte offset alone.
                addend: target_offset - self.symbols[target_idx].val,
            };
            if is_thread_local {
                self.tls_extern_data_relocs.push(reloc);
            } else {
                self.extern_data_relocs.push(reloc);
            }
            return Ok(());
        }
        let bytes = (target_offset as u64).to_le_bytes();
        let pw = self.target.ptr_width_bytes();
        let reloc = crate::badc_codegen::program::DataReloc {
            data_offset: var_offset as u64,
            target_offset: target_offset as u64,
            target_anchor: self.symbols[target_idx].val as u64,
            target_sym: Some(target_idx as u32),
        };
        if is_thread_local {
            self.tls_data[var_offset as usize..var_offset as usize + pw]
                .copy_from_slice(&bytes[..pw]);
            self.tls_data_relocs.push(reloc);
        } else {
            self.data[var_offset as usize..var_offset as usize + pw].copy_from_slice(&bytes[..pw]);
            self.data_relocs.push(reloc);
        }
        Ok(())
    }

    /// Mark `tls_data[..off + 8]` as part of the loader's initialization
    /// template: a relocated slot must be file-backed `.tdata`, never
    /// `.tbss`.
    fn note_tls_init(&mut self, off: i64, bytes: usize) {
        let end = off as usize + bytes;
        if end > self.tls_init_size {
            self.tls_init_size = end;
        }
    }

    /// Store the shared constant-initializer evaluator's result into the
    /// `_Thread_local` template at `off`, routing the relocation, if any,
    /// to the TLS lists. Mirrors `write_init_value` for `.data`.
    fn write_tls_init_value(
        &mut self,
        line: usize,
        off: i64,
        value: i128,
        reloc: InitElemReloc,
        var_ty: i64,
    ) -> Result<(), C5Error> {
        let kept = self.init_reloc_for(reloc, var_ty)?;
        let bits = self.to_storage_bits(value, reloc, var_ty);
        let at = off as usize;
        let width = self.size_of_type(var_ty).clamp(1, 16);
        self.tls_data[at..at + width].copy_from_slice(&bits.to_le_bytes()[..width]);
        self.note_tls_init(off, width);
        match kept {
            InitElemReloc::None | InitElemReloc::FloatBits => {}
            InitElemReloc::Data(src_sym) => match src_sym {
                Some(sym_idx) => self.emit_addr_reloc(off, sym_idx, value as i64, true)?,
                // A string literal owns no symbol; the target is its own
                // staged offset in `data`.
                None => {
                    self.tls_data_relocs
                        .push(crate::badc_codegen::program::DataReloc {
                            data_offset: off as u64,
                            target_offset: value as u64,
                            target_anchor: value as u64,
                            target_sym: None,
                        });
                }
            },
            InitElemReloc::Code(sym_idx) => {
                self.symbols[sym_idx].binding.was_referenced = true;
                self.push_code_reloc(true, off as u64, sym_idx, value as i64);
            }
            // `&&label` names a block in the function being parsed; a
            // file-scope `_Thread_local` has no enclosing function.
            InitElemReloc::Label(_) => {
                return Err(self.compile_err_at(
                    Code::INVALID_INITIALIZER,
                    line,
                    "`&&label` initializer for `_Thread_local` is not an address constant \
                     at file scope",
                ));
            }
        }
        Ok(())
    }

    /// Parse a global / TLS initializer's right-hand side and stash the
    /// bytes into [`Self::data`] / [`Self::tls_data`] at `var_offset`.
    /// An address constant (C99 6.6p9) comes from the shared
    /// constant-initializer evaluator; the arithmetic paths below fold
    /// the integer and floating cases.
    /// `target_fn` is the function type a pointer-to-function object points
    /// to, which a designator initializing it must be compatible with.
    pub(super) fn parse_global_initializer(
        &mut self,
        var_ty: i64,
        var_offset: i64,
        is_thread_local: bool,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<(), C5Error> {
        // A block-scope `const` scalar object folds into a static
        // object's initializer (6.6p10). No-op at file scope.
        self.const_object_fold += 1;
        let r = self.with_nesting("initializer", |c| {
            c.with_initializer_target(var_ty, |c| {
                c.parse_global_initializer_inner(var_ty, var_offset, is_thread_local, target_fn)
            })
        });
        self.const_object_fold -= 1;
        r
    }

    fn parse_global_initializer_inner(
        &mut self,
        var_ty: i64,
        var_offset: i64,
        is_thread_local: bool,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<(), C5Error> {
        let at = self.site();
        // C11 6.5.1.1 generic selection as a static initializer element:
        // select the association, initialize this slot from the winning
        // expression, then resume past the `_Generic(...)`.
        if self.lex.tk == Token::Generic {
            let after = self.generic_select_to_winner()?;
            self.parse_global_initializer_inner(var_ty, var_offset, is_thread_local, target_fn)?;
            return self.resume_after_generic(after);
        }
        // C99 6.7.8p11: a scalar initializer may be enclosed in one
        // pair of braces. Strip the wrapper and recurse.
        if self.lex.tk == '{' {
            self.next()?;
            self.parse_global_initializer(var_ty, var_offset, is_thread_local, target_fn)?;
            // A trailing `,` before `}` is allowed in C99.
            self.accept(',')?;
            if self.lex.tk != '}' {
                self.drop_excess_initializers("scalar")?;
            }
            self.next()?; // consume `}`
            return Ok(());
        }
        // A 32-bit pointer holding an address takes a 32-bit relocation,
        // which the data writers do not emit. TODO: `IMAGE_REL_*_ADDR32`.
        if crate::badc_codegen::types::is_ptr32_ty(var_ty) {
            let cp = self.mark_parse();
            let leaf = self.parse_constant_init_value();
            if let Ok(InitLeaf { reloc, .. }) = leaf
                && !matches!(reloc, InitElemReloc::None)
            {
                let text = "a `__ptr32` pointer's static initializer is not an integer constant";
                return Err(self.compile_err_at(Code::UNSUPPORTED, at.line, text));
            }
            self.rewind_parse(cp);
        }
        let fn_checked = self.check_designator_initializer(var_ty, target_fn, at)?;
        // C99 6.6p9 address constant, decided by the shared
        // constant-initializer evaluator, which sees the initializer
        // whole because a leading cast sets the stride of a trailing
        // `+ n` (6.5.6p8). Anything else rewinds to the arithmetic paths
        // below. Thread storage duration takes the same forms (6.7.8p4)
        // with the relocation on the initialization template.
        let mut arithmetic = false;
        {
            let cp = self.mark_parse();
            match self.parse_constant_init_value() {
                Ok(InitLeaf {
                    value, reloc, ty, ..
                }) if !matches!(reloc, InitElemReloc::None | InitElemReloc::FloatBits)
                    && self.at_initializer_end() =>
                {
                    if !fn_checked {
                        self.check_constant_init_conversion(
                            var_ty,
                            target_fn,
                            ty,
                            (false, false),
                            at,
                        )?;
                    }
                    if is_thread_local {
                        self.write_tls_init_value(at.line, var_offset, value, reloc, var_ty)?;
                    } else {
                        let width = self.size_of_type(var_ty);
                        self.write_init_value(var_offset as usize, width, value, reloc, var_ty)?;
                    }
                    return Ok(());
                }
                Ok(leaf) => {
                    arithmetic = leaf.arith().is_some() && self.at_initializer_end();
                    self.rewind_parse(cp);
                }
                Err(_) => self.rewind_parse(cp),
            }
        }
        // A leading `(` is a cast prefix, a compound literal or a
        // parenthesized constant expression; an arithmetic one takes the
        // scalar tail.
        if self.lex.tk == '('
            && !arithmetic
            && self.write_global_paren_initializer(
                var_ty,
                var_offset,
                is_thread_local,
                target_fn,
            )?
        {
            return Ok(());
        }
        // A bare function name (`static int (*fp)() = func;`) is its
        // ent_pc plus a CodeReloc. A libc-bound name takes a trampoline
        // symbol first, then the same path.
        if self.lex.tk == Token::Id
            && (self.symbols[self.lex.curr_id_idx].class == Token::Fun as i64
                || self.symbols[self.lex.curr_id_idx].class == Token::Sys as i64)
            && self.id_ends_initializer()?
        {
            let mut sym_idx = self.lex.curr_id_idx;
            self.warn_deprecated_use(sym_idx);
            if self.symbols[sym_idx].class == Token::Sys as i64 {
                sym_idx = self.ensure_sys_trampoline_sym(sym_idx);
            }
            self.symbols[sym_idx].binding.was_referenced = true;
            let ent_pc = self.symbols[sym_idx].val;
            self.next()?;
            let reloc = InitElemReloc::Code(sym_idx);
            if matches!(self.init_reloc_for(reloc, var_ty)?, InitElemReloc::None) {
                let value = self.to_storage_bits(ent_pc as i128, reloc, var_ty);
                return if is_thread_local {
                    self.write_tls_init_value(
                        at.line,
                        var_offset,
                        value,
                        InitElemReloc::None,
                        var_ty,
                    )
                } else {
                    self.write_init_value(
                        var_offset as usize,
                        self.size_of_type(var_ty),
                        value,
                        InitElemReloc::None,
                        var_ty,
                    )
                };
            }
            let bytes = (ent_pc as u64).to_le_bytes();
            let pw = self.target.ptr_width_bytes();
            if is_thread_local {
                self.tls_data[var_offset as usize..var_offset as usize + pw]
                    .copy_from_slice(&bytes[..pw]);
                self.note_tls_init(var_offset, pw);
            } else {
                self.data[var_offset as usize..var_offset as usize + pw]
                    .copy_from_slice(&bytes[..pw]);
                self.note_init_reloc(var_offset as usize);
            }
            self.push_code_reloc(is_thread_local, var_offset as u64, sym_idx, ent_pc);
            return Ok(());
        }
        // C99 6.3.2.1p3: an array lvalue decays to a pointer to its
        // first element, here as the `&arr[0]` relocation shape -- the
        // slot holds the data-segment offset the writer patches.
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].class == Token::Glo as i64
            && self.symbols[self.lex.curr_id_idx].array_size != 0
            && is_pointer_ty(var_ty)
        {
            let target_idx = self.lex.curr_id_idx;
            self.next()?;
            // An extern array (`extern T a[]`) decays to a link-time
            // reference resolved by name; a local array decays to its own
            // data-segment offset. Both shapes are the address of the
            // symbol itself, so the addend is zero.
            let target_offset = self.symbols[target_idx].val;
            if is_thread_local {
                self.note_tls_init(var_offset, self.target.ptr_width_bytes());
            }
            self.emit_addr_reloc(var_offset, target_idx, target_offset, is_thread_local)?;
            return Ok(());
        }
        // `T *p = g.arr;` / `T *p = g.member.arr[i];` -- a bare designation of
        // a global's array sub-object decays to the address of its first
        // element (C99 6.3.2.1p3), an address constant. The whole-array case
        // above and the `&`-forms below cover their shapes; here the base is
        // any global (a union or a struct) reached through a `.`/`[` chain. A
        // chain ending in a non-array sub-object is a non-constant load and
        // falls through to the diagnostic below.
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].class == Token::Glo as i64
            && is_pointer_ty(var_ty)
        {
            let snap = self.mark_parse();
            if let Some(a) = self.parse_const_address()?
                && a.is_array
                && (self.lex.tk == ';' || self.lex.tk == ',')
            {
                self.check_constant_init_conversion(var_ty, target_fn, a.ty, (false, false), at)?;
                if is_thread_local {
                    self.note_tls_init(var_offset, self.target.ptr_width_bytes());
                }
                self.emit_addr_reloc(var_offset, a.sym_idx, a.off, is_thread_local)?;
                return Ok(());
            }
            self.rewind_parse(snap.clone());
        }
        // A string literal is the slot's value only when it is the whole
        // initializer; a trailing `[i]` or operator makes it an operand
        // the evaluator tail folds.
        if self.lex.tk == '"' && is_pointer_ty(var_ty) {
            let cp = self.mark_parse();
            let addr = self.lex.ival;
            self.next()?;
            while self.lex.tk == '"' {
                self.next()?;
            }
            self.push_literal_nul();
            if !self.at_initializer_end() {
                self.rewind_parse(cp);
            } else {
                let bytes = (addr as u64).to_le_bytes();
                let pw = self.target.ptr_width_bytes();
                let reloc = crate::badc_codegen::program::DataReloc {
                    data_offset: var_offset as u64,
                    target_offset: addr as u64,
                    target_anchor: addr as u64,
                    target_sym: None,
                };
                if is_thread_local {
                    self.tls_data[var_offset as usize..var_offset as usize + pw]
                        .copy_from_slice(&bytes[..pw]);
                    self.note_tls_init(var_offset, pw);
                    self.tls_data_relocs.push(reloc);
                } else {
                    self.data[var_offset as usize..var_offset as usize + pw]
                        .copy_from_slice(&bytes[..pw]);
                    self.note_init_reloc(var_offset as usize);
                    self.data_relocs.push(reloc);
                }
                return Ok(());
            }
        }
        // `&`-rooted address constant (C99 6.6p9). What the operand is --
        // an object, a sub-object, a compound literal, or a function
        // designator, at any depth of parentheses (6.5.1p5) -- is decided by
        // the shared constant-initializer evaluator, the same one aggregate
        // elements take, so both contexts accept the same grammar. Only the
        // scalar storage rules stay here.
        if self.lex.tk == Token::AndOp {
            // The address may instead be the operand of a larger constant
            // expression (`&s.b - &s.a` folds to an integer, C99 6.5.6p9);
            // an incomplete parse rewinds to the arithmetic evaluator below.
            let cp = self.mark_parse();
            match self.parse_constant_init_value() {
                Ok(leaf) if self.at_initializer_end() => {
                    let InitLeaf {
                        value, reloc, ty, ..
                    } = leaf;
                    let flags = (leaf.is_zero_int(), false);
                    self.check_constant_init_conversion(var_ty, target_fn, ty, flags, at)?;
                    if is_thread_local {
                        self.write_tls_init_value(at.line, var_offset, value, reloc, var_ty)?;
                    } else {
                        let width = self.size_of_type(var_ty);
                        self.write_init_value(var_offset as usize, width, value, reloc, var_ty)?;
                    }
                    return Ok(());
                }
                _ => self.rewind_parse(cp),
            }
        }

        self.write_global_scalar_initializer(var_ty, var_offset, is_thread_local, target_fn, at)
    }

    /// The conversion check of a constant initializer of type `init_ty`
    /// into an object of type `var_ty`, a pointer to the function
    /// `target_fn` names when it is one. The constant records no function
    /// type, so beside `void *` the tags decide. TODO: a designator or an
    /// address constant carries the function type it leads to.
    pub(super) fn check_constant_init_conversion(
        &mut self,
        var_ty: i64,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
        init_ty: i64,
        flags: (bool, bool),
        at: crate::badc_codegen::diag::Site,
    ) -> Result<(), C5Error> {
        let what = ("initializer", "declared", "init");
        let (declared, init) = ((var_ty, target_fn), (init_ty, &None));
        if !self.check_function_conversion(declared, init, true, at, what)? {
            self.check_initializer_conversion(declared, init, flags, at)?;
        }
        Ok(())
    }

    /// A parenthesized scalar initializer: a `(T)expr` cast, an array or
    /// struct compound literal whose address the slot takes, or a
    /// parenthesized constant expression (C99 6.6).
    fn write_global_paren_initializer(
        &mut self,
        var_ty: i64,
        var_offset: i64,
        is_thread_local: bool,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
    ) -> Result<bool, C5Error> {
        let pre_paren = self.lex.snapshot();
        self.next()?;
        if self.lex_is_type_start() {
            // A cast over a relocation leaf consumed whole took the leaf
            // parser in the caller; any other cast goes to the const-expr
            // evaluator, which applies it (C99 6.3.1.3).
            self.restore_lex(pre_paren);
        } else {
            // A parenthesized expression. An operator past the matching
            // `)` makes it a sub-operand of a larger constant expression
            // (`(1) << 5`), which the evaluator below folds with full
            // precedence; a complete value keeps the local recursion,
            // which handles the address and function-reference forms.
            let after_open = self.lex.snapshot();
            let mut depth: i64 = 1;
            let mut commas = 0usize;
            while depth > 0 && self.lex.tk != 0 {
                if self.lex.tk == '(' {
                    depth += 1;
                } else if self.lex.tk == ')' {
                    depth -= 1;
                } else if self.lex.tk == ',' && depth == 1 {
                    commas += 1;
                }
                self.next()?;
            }
            let trailing_operator = !(self.lex.tk == ','
                || self.lex.tk == ';'
                || self.lex.tk == '}'
                || self.lex.tk == ')'
                || self.lex.tk == 0);
            if trailing_operator {
                // Re-parse the whole initializer through the float / integer
                // constant-expression path below.
                self.restore_lex(pre_paren);
            } else {
                self.restore_lex(after_open);
                // `(a, b)` takes the value of `b`; see `parse_const_expr_comma_val`.
                for _ in 0..commas {
                    self.parse_const_expr_discarded()?;
                    self.accept(',')?;
                }
                self.parse_global_initializer(var_ty, var_offset, is_thread_local, target_fn)?;
                self.accept(')')?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The scalar tail: fold the initializer as an arithmetic or address
    /// constant expression and write it into the object's slot.
    fn write_global_scalar_initializer(
        &mut self,
        var_ty: i64,
        var_offset: i64,
        is_thread_local: bool,
        target_fn: &Option<(crate::badc_codegen::symbol::FnType, i64)>,
        at: crate::badc_codegen::diag::Site,
    ) -> Result<(), C5Error> {
        // A floating destination takes the f64 folder: the integer
        // constant evaluator does not fold arithmetic on float
        // operands. The result fills the 8 bytes the slot was sized for.
        let var_is_float = {
            let stripped = strip_unsigned(var_ty);
            stripped == Ty::Float as i64 || stripped == Ty::Double as i64
        };
        // C99 6.6 constant expression, which converts to the object's type
        // as if by assignment (6.7.8p11).
        let cv = self.parse_const_expr_cond_val()?;
        if self.constexpr_init > 0 {
            self.check_constexpr_representable(&cv, var_ty)?;
        }
        let zero = matches!(cv, ConstVal::Int { val: 0, .. });
        self.check_constant_init_conversion(var_ty, target_fn, cv.expr_ty(), (zero, false), at)?;
        if let ConstVal::Int { val, ty, .. } = cv {
            self.check_constant_conversion(val, ty, var_ty, 0, at);
            if !self.initializes_as_is(ty, var_ty) {
                self.check_enum_conversion(cv.enumeration().or(Some(ty)), var_ty, 0, at);
            }
        }
        // C99 6.6 / 6.3.2.3: an address constant in a pointer-width
        // integer slot is a link-time relocation, and takes the one a
        // pointer-typed slot would. Restricted to a bare designator, whose
        // offset is the symbol's own address: a const-expr addend is not
        // scaled by the pointee size here, so it stays rejected rather than
        // stored at a wrong offset.
        let pw = self.target.ptr_width_bytes();
        if let ConstVal::Addr(a) = cv
            && let Some(sym_idx) = a.root.sym()
            && a.value == self.symbols[sym_idx].val
            && !var_is_float
            && self.size_of_type(var_ty) >= pw
        {
            if matches!(a.root, super::const_expr::ConstRoot::Code(_)) {
                self.symbols[sym_idx].binding.was_referenced = true;
                let ent_pc = self.symbols[sym_idx].val;
                let bytes = (ent_pc as u64).to_le_bytes();
                if is_thread_local {
                    self.tls_data[var_offset as usize..var_offset as usize + pw]
                        .copy_from_slice(&bytes[..pw]);
                    self.note_tls_init(var_offset, pw);
                } else {
                    self.data[var_offset as usize..var_offset as usize + pw]
                        .copy_from_slice(&bytes[..pw]);
                    self.note_init_reloc(var_offset as usize);
                }
                self.push_code_reloc(is_thread_local, var_offset as u64, sym_idx, ent_pc);
            } else {
                if is_thread_local {
                    self.note_tls_init(var_offset, pw);
                }
                self.emit_addr_reloc(var_offset, sym_idx, a.value, is_thread_local)?;
            }
            return Ok(());
        }
        // A bare symbol address in a narrower-than-pointer integer slot is
        // not a relocation-bearing initializer; reject it rather than store
        // the addend with no relocation.
        let cv = self.reject_symbolic_addr(cv)?;

        // C99 6.7.9p11 initializes as if by assignment, so the constant
        // converts to the declared type. A floating constant keeps its
        // floating form to here: an `as_int` first would truncate the
        // fraction of `3 * 0.5`, and 6.3.1.2 has a `_Bool` destination
        // test the value against 0 rather than truncate it.
        let value = if var_is_float || cv.is_float() {
            let cv = if var_is_float {
                self.const_convert(cv, var_ty)
            } else {
                cv
            };
            self.to_storage_bits(
                cv.as_f128().to_bits() as i128,
                InitElemReloc::FloatBits,
                var_ty,
            )
        } else {
            self.to_storage_bits(cv.as_i128(), InitElemReloc::None, var_ty)
        };
        let write_size = self.size_of_type(var_ty).clamp(1, 16);

        let bytes = value.to_le_bytes();
        let segment = if is_thread_local {
            &mut self.tls_data
        } else {
            &mut self.data
        };
        let off = var_offset as usize;
        debug_assert!(off + write_size <= segment.len());
        segment[off..off + write_size].copy_from_slice(&bytes[..write_size]);

        if is_thread_local {
            // A written slot has to be file-backed `.tdata`, so move
            // the boundary past it.
            let end = off + write_size;
            if end > self.tls_init_size {
                self.tls_init_size = end;
            }
        }
        Ok(())
    }
}
