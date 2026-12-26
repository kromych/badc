//! Block-scope function declarations and bindings for linked names.

use super::super::stmt::BindingExt;
use alloc::format;

use super::{BlockFunction, C5Error, Code, Compiler, Token, remove_ptr_level};

/// Where a name's binding from outside the current function is kept.
#[derive(Clone, Copy)]
enum SavedAt {
    /// The function-top save, the slot's `outer` record.
    Top,
    /// The outermost block's save: level, position.
    Block(usize, usize),
    /// The slot itself: no scope of the function binds the name.
    Current,
}

impl Compiler {
    /// A declarator of bare function type -- a function-TYPE typedef with no
    /// pointer level -- declares a function, not an object (C99 6.7.1p5,
    /// 6.9.1); classifying it as data would make a use of the name load code
    /// bytes. Binds it as the `name(params)` form is bound. Returns true when
    /// the declarator was one, its separator consumed.
    pub(super) fn bind_bare_function_declarator(
        &mut self,
        loc_idx: usize,
        ty: crate::c5::compiler::redeclaration::Spelled,
        is_static: bool,
    ) -> Result<bool, C5Error> {
        if !core::mem::take(&mut self.pending.bare_function_type_declarator) {
            return Ok(false);
        }
        let base = self.pending.fn_ptr_type.take().unwrap_or_default();
        self.pending.fn_ptr_indirection = None;
        self.pending.fn_ptr_ret_indirection = 0;
        if loc_idx == usize::MAX {
            self.accept_declarator_separator()?;
            return Ok(true);
        }
        // Undo the typedef's pre-decay to pointer-to-function.
        let conv = self.add_conv(base.named_conv(), self.pending.attrs.call_conv)?;
        let f = BlockFunction {
            ret: crate::c5::compiler::redeclaration::Spelled {
                ty: remove_ptr_level(ty.ty),
                ..ty
            },
            params: crate::c5::compiler::function::ParsedParams::of_type(base.params),
            ret_fn: base.ret,
            conv,
            lineage: (0, 0),
        };
        self.bind_block_function(loc_idx, f, is_static)
    }

    /// A declarator whose group holds its entity's own parameter list
    /// (`int (*f(void))[3];`, `void (*g(int))(int);`) declares a function
    /// returning the type the group's derivations give (C99 6.7.5.3p1); the
    /// list has prototype scope (6.2.1p4). Returns true when the declarator
    /// was one, its separator consumed.
    pub(super) fn bind_grouped_function_declarator(
        &mut self,
        loc_idx: usize,
        ty: crate::c5::compiler::redeclaration::Spelled,
        is_static: bool,
    ) -> Result<bool, C5Error> {
        let Some(params) = self.pending.fn_params.take() else {
            return Ok(false);
        };
        for &p in &params.indices {
            Self::restore_shadowed_symbol(&mut self.symbols[p]);
        }
        let ret_fn = self.take_decl_ret_fn(true);
        let fpi = self.pending.fn_ptr_indirection.take().unwrap_or(0);
        let fpri = core::mem::take(&mut self.pending.fn_ptr_ret_indirection);
        self.pending.fn_ptr_type = None;
        let f = BlockFunction {
            ret: ty,
            params,
            ret_fn,
            conv: self.pending.attrs.call_conv,
            lineage: (fpi, fpri),
        };
        self.bind_block_function(loc_idx, f, is_static)
    }

    /// Bind a block-scope function declaration and consume its separator.
    fn bind_block_function(
        &mut self,
        loc_idx: usize,
        f: BlockFunction,
        is_static: bool,
    ) -> Result<bool, C5Error> {
        self.bind_block_function_decl(loc_idx, f, is_static, None)?;
        self.accept_declarator_separator()?;
        Ok(true)
    }

    /// Bind a block-scope function declaration (C99 6.2.1p4): in the block the
    /// name denotes the function, whatever binding it hides, with the
    /// composite type of the visible declarations (6.2.7p4). The function is
    /// the entity a file-scope binding of the name denotes, a library one
    /// included; with none the declaration starts one, which the scope exits
    /// leave on the slot for the rest of the unit (6.2.2p4), or past a
    /// file-scope binding without linkage hold apart (`entity_record`).
    pub(in crate::c5::compiler) fn bind_block_function_decl(
        &mut self,
        idx: usize,
        f: BlockFunction,
        is_static: bool,
        label: Option<alloc::string::String>,
    ) -> Result<(), C5Error> {
        let c = self.symbols[idx].class;
        let apart = self.names_fn_apart(idx, c);
        let ent = if apart {
            self.detached_fn_slot(idx)
        } else {
            self.fn_entity_of(idx)
        };
        let (conv, conv_named) = self.declared_conv(ent, f.conv, self.lex.line)?;
        let listed = crate::c5::compiler::redeclaration::Params::of(&f.params, false);
        let ret_fn = f.ret_fn.clone().map(|(r, d)| (*r, d));
        let declared = crate::c5::compiler::redeclaration::DeclaredType::Function(
            f.ret, listed, f.conv, ret_fn,
        );
        let claim = if is_static {
            crate::c5::compiler::redeclaration::LinkClaim::Internal
        } else {
            crate::c5::compiler::redeclaration::LinkClaim::Prior
        };
        self.declare_linked(ent, declared, self.lex.line, false, claim)?;
        let prototyped = f.params.form == crate::c5::compiler::function::ParamForm::Prototype;
        let fresh = crate::c5::compiler::stmt::FnEntity {
            class: Token::Fun as i64,
            type_: f.ret.ty,
            incomplete_enum_tag: f.ret.enum_tag,
            val: 0,
            fn_type: crate::badc_codegen::symbol::FnType {
                params: f.params.fn_params(),
                conv,
                conv_named,
                ret: f.ret_fn,
                block: false,
            },
            lineage: f.lineage,
            is_extern_decl: true,
            // The assembler name of the function the slot already holds.
            asm_name: (self.symbols[ent].is_fun_entity())
                .then(|| self.symbols[ent].asm_name.clone())
                .flatten(),
        };
        let mut keep_at = None;
        if apart {
            if !self.symbols[ent].scoped_fn_decl {
                self.set_fn_entity(ent, &fresh, is_static);
                self.symbols[ent].class = 0;
            }
            let held = self.live_fn_entity(ent);
            self.rebind_scoped(idx)?;
            self.adopt_fn_entity(idx, held);
            self.symbols[idx].entity_record = Some(ent as u32);
        } else if c == Token::Fun as i64 {
            if !self.binds_in_current_scope(idx) {
                let s = &self.symbols[idx];
                let (outer_record, label) = (s.entity_record, s.asm_name.clone());
                self.rebind_scoped(idx)?;
                (self.symbols[idx].entity_record, self.symbols[idx].asm_name) =
                    (outer_record, label);
            }
        } else if c == 0 {
            self.rebind_scoped(idx)?;
            self.set_fn_entity(idx, &fresh, is_static);
            keep_at = Some(self.file_scope_state(idx));
        } else if c != Token::Sys as i64 {
            // Hiding a binding of another kind: the entity is the file-scope one.
            let at = self.file_scope_state(idx);
            let outer = self.saved_fn_entity(idx, at);
            self.rebind_scoped(idx)?;
            match outer {
                Some(Some(e)) => self.adopt_fn_entity(idx, e),
                Some(None) => {
                    self.set_fn_entity(idx, &fresh, is_static);
                    keep_at = Some(at);
                }
                None => {
                    let name = &self.symbols[idx].name;
                    let msg = format!("`{name}` redeclared as a function");
                    return Err(self.compile_err(Code::INVALID_DECLARATION, msg));
                }
            }
        }
        let slots = if ent == idx {
            &[idx][..]
        } else {
            &[ent, idx][..]
        };
        for &slot in slots {
            let sym = &mut self.symbols[slot];
            if c != 0 && c != Token::Sys as i64 && prototyped && !sym.fn_type.params.prototyped {
                sym.fn_type.params = fresh.fn_type.params.clone();
            }
            if sym.is_fun_entity() {
                (sym.fn_type.conv, sym.fn_type.conv_named) = (conv, conv_named);
            }
            sym.is_noreturn |= self.pending.attrs.noreturn;
            sym.is_returns_twice |= self.pending.attrs.returns_twice;
        }
        self.apply_symbol_attributes(ent)?;
        self.apply_dllimport(ent, Default::default())?;
        if let Some(label) = label {
            self.set_asm_label(ent, label)?;
            if ent == idx {
                self.keep_linked_asm_name(idx);
            }
        }
        if let Some(at) = keep_at {
            self.keep_fn_entity(idx, at, &fresh);
        }
        Ok(())
    }

    /// Whether a block-scope declaration of function `idx`, bound now as
    /// `class`, follows a file-scope typedef or enumerator, which has no
    /// linkage (C99 6.2.2p4, p6).
    fn names_fn_apart(&self, idx: usize, class: i64) -> bool {
        let not_fn = class != 0 && class != Token::Fun as i64 && class != Token::Sys as i64;
        let at = self.file_scope_state(idx);
        let outer = self.saved_binding(idx, at).map_or(class, |b| b.class);
        not_fn && (outer == Token::Typedef as i64 || outer == Token::Num as i64)
    }

    /// The name's detached function slot: an earlier declaration's, or new.
    fn detached_fn_slot(&mut self, idx: usize) -> usize {
        let name = self.symbols[idx].name.clone();
        let hash = crate::c5::lexer::hash_name(name.as_bytes());
        if let Some(home) = self
            .symbol_index
            .lookup_detached(&self.symbols, hash, name.as_bytes())
        {
            return home;
        }
        let home = self.fresh_name_slot(idx);
        self.symbols[home].detached = true;
        home
    }

    /// The slot a file-scope typedef or enumerator binds for the name of
    /// `idx`: a fresh one, with the declarator's shape, when `idx` holds a
    /// block-scope declaration's function past its scope (C99 6.2.2p4).
    pub(in crate::c5::compiler) fn claim_file_scope_name(&mut self, idx: usize) -> usize {
        let s = &self.symbols[idx];
        if self.in_function_body() || s.class != 0 || !s.scoped_fn_decl {
            return idx;
        }
        let fresh = self.fresh_name_slot(idx);
        let held = &mut self.symbols[idx];
        held.detached = true;
        let shape = (held.inner_array_size, core::mem::take(&mut held.array_dims));
        (
            self.symbols[fresh].inner_array_size,
            self.symbols[fresh].array_dims,
        ) = shape;
        fresh
    }

    fn fresh_name_slot(&mut self, idx: usize) -> usize {
        let name = self.symbols[idx].name.clone();
        let hash = crate::c5::lexer::hash_name(name.as_bytes());
        self.symbols.push(crate::badc_codegen::symbol::Symbol {
            name,
            token: Token::Id as i64,
            ..Default::default()
        });
        self.symbol_index.record(hash);
        self.symbols.len() - 1
    }

    fn live_fn_entity(&self, idx: usize) -> crate::c5::compiler::stmt::FnEntity {
        let s = &self.symbols[idx];
        crate::c5::compiler::stmt::FnEntity {
            class: s.class,
            type_: s.type_,
            incomplete_enum_tag: s.incomplete_enum_tag,
            val: s.val,
            fn_type: s.fn_type.clone(),
            lineage: (s.fn_ptr_indirection, s.fn_ptr_ret_indirection),
            is_extern_decl: s.is_extern_decl,
            asm_name: s.asm_name.clone(),
        }
    }

    fn set_fn_entity(
        &mut self,
        idx: usize,
        e: &crate::c5::compiler::stmt::FnEntity,
        is_static: bool,
    ) {
        self.adopt_fn_entity(idx, e.clone());
        let sym = &mut self.symbols[idx];
        sym.scoped_fn_decl = true;
        sym.linkage = if is_static {
            crate::badc_codegen::symbol::Linkage::Internal
        } else {
            crate::badc_codegen::symbol::Linkage::External
        };
    }

    /// Bind `idx` to the function entity `e`; its val is the entity's entry.
    fn adopt_fn_entity(&mut self, idx: usize, e: crate::c5::compiler::stmt::FnEntity) {
        let sym = &mut self.symbols[idx];
        sym.class = if e.class == 0 {
            Token::Fun as i64
        } else {
            e.class
        };
        sym.type_ = e.type_;
        sym.incomplete_enum_tag = e.incomplete_enum_tag;
        sym.val = e.val;
        sym.fn_type = e.fn_type;
        (sym.fn_ptr_indirection, sym.fn_ptr_ret_indirection) = e.lineage;
        sym.is_extern_decl = e.is_extern_decl;
        sym.asm_name = e.asm_name;
    }

    /// Where the binding `idx` had outside the current function is kept.
    fn file_scope_state(&self, idx: usize) -> SavedAt {
        let s = &self.symbols[idx];
        let outer = self
            .block_scopes
            .iter()
            .enumerate()
            .find_map(|(level, saves)| {
                saves
                    .iter()
                    .position(|b| b.idx == idx)
                    .map(|at| (level, at))
            });
        let (class, global_register) = match outer {
            Some((level, at)) => {
                let b = self.block_scopes[level][at].outer();
                (b.class, b.is_global_register)
            }
            None => (s.class, s.is_global_register),
        };
        let top = (class == Token::Loc as i64 && !global_register) || s.is_scope_bound;
        match outer {
            _ if top => SavedAt::Top,
            Some((level, at)) => SavedAt::Block(level, at),
            None => SavedAt::Current,
        }
    }

    /// The assembler name of the entity with linkage a block-scope
    /// declaration of `idx` denotes: its binding outside the current
    /// function's (C99 6.2.2p4).
    pub(super) fn linked_asm_name(&self, idx: usize) -> Option<alloc::string::String> {
        let at = self.file_scope_state(idx);
        match self.saved_binding(idx, at) {
            Some(b) => b.asm_name.clone(),
            None => self.symbols[idx].asm_name.clone(),
        }
    }

    /// Give the binding of `idx` outside the current function the assembler
    /// name its block-scope declaration with linkage set, so that it
    /// outlives the scope: one entity has one name throughout the unit.
    pub(super) fn keep_linked_asm_name(&mut self, idx: usize) {
        let label = self.symbols[idx].asm_name.clone();
        let at = self.file_scope_state(idx);
        if let Some(b) = self.saved_binding_mut(idx, at)
            && (b.class == 0 || b.class == Token::Glo as i64 || b.class == Token::Fun as i64)
        {
            b.asm_name = label;
        }
    }

    /// The binding of `idx` saved at `at`; `None` for the live slot.
    fn saved_binding(
        &self,
        idx: usize,
        at: SavedAt,
    ) -> Option<&crate::badc_codegen::symbol::ScopedBinding> {
        match at {
            SavedAt::Top => Some(&self.symbols[idx].outer),
            SavedAt::Block(level, at) => Some(self.block_scopes[level][at].outer()),
            SavedAt::Current => None,
        }
    }

    fn saved_binding_mut(
        &mut self,
        idx: usize,
        at: SavedAt,
    ) -> Option<&mut crate::badc_codegen::symbol::ScopedBinding> {
        match at {
            SavedAt::Top => Some(&mut self.symbols[idx].outer),
            SavedAt::Block(level, at) => Some(self.block_scopes[level][at].outer_mut()),
            SavedAt::Current => None,
        }
    }

    /// The binding saved at `at`: `Some(Some(entity))` for a function or
    /// library binding, `Some(None)` for none, `None` for another kind.
    fn saved_fn_entity(
        &self,
        idx: usize,
        at: SavedAt,
    ) -> Option<Option<crate::c5::compiler::stmt::FnEntity>> {
        let e = self.saved_binding(idx, at)?.fn_entity();
        let s = &self.symbols[idx];
        if e.class == Token::Fun as i64
            || e.class == Token::Sys as i64
            || (e.class == 0 && s.scoped_fn_decl)
        {
            Some(Some(e))
        } else if e.class == 0 {
            Some(None)
        } else {
            None
        }
    }

    /// Leave the function entity `e` started by a declaration that hid
    /// another binding in the state the scope exits restore at `at`.
    fn keep_fn_entity(&mut self, idx: usize, at: SavedAt, e: &crate::c5::compiler::stmt::FnEntity) {
        let unbound = crate::c5::compiler::stmt::FnEntity {
            class: 0,
            ..e.clone()
        };
        let label = self.symbols[idx].asm_name.clone();
        if let Some(b) = self.saved_binding_mut(idx, at) {
            b.set_fn_entity(&unbound);
            b.asm_name = label;
        }
    }
}
