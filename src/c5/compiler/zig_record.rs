//! A unit's file-scope declarations in source order, with the spellings the
//! type tags leave out, for the Zig translation of a header.

use crate::hash::{HashMap, HashSet};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::Compiler;
use crate::badc_codegen::diag::Site;
use crate::badc_codegen::symbol::{DeclSpelling, FnParams};
use crate::badc_codegen::types;
use crate::c5::ast::{CaseLabel, FinishedFunction, LocalInit};
use crate::c5::lexer::LexerSnapshot;
use crate::c5::preprocessor::MacroDef;

/// File, line and column.
pub(crate) type SrcAt = (String, u32, u32);

#[cfg_attr(not(feature = "zig"), allow(dead_code))]
#[derive(Debug, Clone)]
pub(crate) enum ZigItem {
    /// A tag a file-scope declaration first named outside a member list.
    Tag(usize),
    Typedef(usize, SrcAt),
    Function {
        sym: usize,
        params: Vec<ParamSpelling>,
        definition: bool,
        at: SrcAt,
    },
    /// `definition` unless `extern` without an initializer.
    Object {
        sym: usize,
        definition: bool,
        at: SrcAt,
    },
}

/// What a parameter declaration spelled beyond its type tag.
#[cfg_attr(not(feature = "zig"), allow(dead_code))]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ParamSpelling {
    pub sym: Option<u32>,
    pub spelling: DeclSpelling,
}

/// A declaration's parameter lists with the names and typedefs it spelled.
pub(crate) type Protos = Vec<(FnParams, Vec<ParamSpelling>)>;

/// The record a translated unit keeps, `None` on the compiler otherwise.
#[cfg_attr(not(feature = "zig"), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct ZigRecord {
    /// Emit linkable definitions when compiling a header as a Zig dependency.
    pub dependency: bool,
    pub items: Vec<ZigItem>,
    pub macros: Vec<MacroDef>,
    pub tag_sites: HashMap<usize, SrcAt>,
    /// By record and position.
    pub field_sites: HashMap<(usize, usize), SrcAt>,
    member_site: Option<SrcAt>,
    /// The tags a file-scope declaration named.
    rooted: HashSet<usize>,
    pub sym_protos: HashMap<usize, Protos>,
    pub field_protos: HashMap<(usize, usize), Protos>,
    /// What the declaration being parsed spelled so far.
    protos: Protos,
    /// File-scope objects' initializers as written, with their parse's nodes.
    pub inits: HashMap<usize, (FinishedFunction, LocalInit)>,
    body_depth: u32,
}

impl ZigRecord {
    pub(crate) fn new(macros: Vec<MacroDef>) -> Box<Self> {
        Box::new(ZigRecord {
            macros,
            ..Self::default()
        })
    }
}

impl Compiler {
    pub(super) fn zig_site(&self) -> Option<SrcAt> {
        self.zig.as_ref()?;
        let (line, col) = self.lex.position();
        Some((self.lex.file.clone(), line, col))
    }

    fn zig_src_at(&self, at: Site) -> SrcAt {
        let (line, col) = match at.offset {
            Some(offset) => self.lex.position_at(offset as usize),
            None => (at.line as u32, 1),
        };
        (self.lex.file.clone(), line, col)
    }

    fn zig_push(&mut self, item: ZigItem) {
        if !self.in_function_body()
            && let Some(z) = self.zig.as_mut()
            && z.body_depth == 0
        {
            let sym = match &item {
                ZigItem::Typedef(sym, _) | ZigItem::Function { sym, .. } => *sym,
                ZigItem::Object { sym, .. } => *sym,
                ZigItem::Tag(_) => {
                    z.items.push(item);
                    return;
                }
            };
            let protos = core::mem::take(&mut z.protos);
            if !protos.is_empty() {
                z.sym_protos.entry(sym).or_default().extend(protos);
            }
            z.items.push(item);
        }
    }

    /// A parameter list of the declaration being parsed.
    pub(super) fn zig_note_proto(&mut self, params: FnParams, spelled: &[ParamSpelling]) {
        if !self.in_function_body()
            && let Some(z) = self.zig.as_mut()
        {
            z.protos.push((params, spelled.to_vec()));
        }
    }

    /// The base type at the cursor, `ty`, is spelled by a name Aro
    /// declares as a typedef, which the translation then names: the name's
    /// symbol takes the type, as a typedef's does.
    pub(super) fn zig_spell_implicit_typedef(&mut self, ty: i64) {
        const IMPLICIT: [&str; 3] = ["__int128_t", "__uint128_t", "__builtin_va_list"];
        let idx = self.lex.curr_id_idx;
        if self.zig.is_none() || !IMPLICIT.contains(&self.symbols[idx].name.as_str()) {
            return;
        }
        let s = &mut self.symbols[idx];
        s.type_ = ty;
        s.array_size = self.pending.typedef_base_array_size;
        s.array_dims = self.pending.typedef_base_array_dims.clone();
        self.pending.spell_base_typedef = Some(idx as u32);
    }

    /// The node just built was spelled as `spelling`.
    pub(super) fn zig_spelling(&mut self, spelling: crate::c5::ast::Spelling) {
        if let (Some(_), Some(id)) = (&self.zig, self.ast_acc) {
            self.ast.spellings.insert(id, spelling);
        }
    }

    /// The node just built was written in parentheses.
    pub(super) fn zig_grouped(&mut self) {
        if let (Some(_), Some(id)) = (&self.zig, self.ast_acc) {
            self.ast.grouped.insert(id);
        }
    }

    /// The member node at the accumulator names entry `idx` of its
    /// record's fields.
    pub(super) fn zig_member(&mut self, idx: usize) {
        if let (Some(_), Some(id)) = (&self.zig, self.ast_acc) {
            self.ast.members.insert(id, idx as u32);
        }
    }

    /// How the current token, constant `id`, is spelled: a character
    /// constant, or one a macro gave, whose name stands for it
    /// (Translator.checkLiteralMacro).
    pub(super) fn zig_constant(&mut self, id: Option<crate::c5::ast::ExprId>) {
        let Some(id) = id.filter(|_| self.zig.is_some()) else {
            return;
        };
        if let Some(name) = self.lex.literal_macro() {
            self.ast.literal_macros.insert(id, String::from(name));
        }
        if self.lex.num_is_char {
            use crate::c5::lexer::StrPrefix::{None as Plain, Utf8};
            let wide = !matches!(self.lex.char_prefix, Plain | Utf8);
            (self.ast.spellings).insert(id, crate::c5::ast::Spelling::Char { wide });
        }
    }

    /// The negation of integer constant `val`, the current token, that the
    /// parse folded into the last node, as Aro keeps it: the operand a node
    /// of its own (Parser.unExpr).
    pub(super) fn zig_negated_constant(&mut self, val: i64) {
        let Some(folded) = self.ast_acc.filter(|_| self.zig.is_some()) else {
            return;
        };
        let (ty, pos) = (self.num_token_type(val), self.ast_src_pos());
        let child = self
            .ast
            .push_expr(crate::c5::ast::Expr::IntLit { val, ty }, pos);
        self.zig_constant(Some(child));
        let neg = crate::c5::ast::UnOp::Neg;
        (self.ast.source_forms).insert(
            folded,
            crate::c5::ast::Expr::Unary {
                op: neg,
                child,
                ty: self.ty,
            },
        );
    }

    /// `*p` of pointer to array `p`, node `pointer`, as a node of its own:
    /// the C parse builds none, the array's address being `p`'s value.
    pub(super) fn zig_pointee(&mut self, pointer: Option<crate::c5::ast::ExprId>) {
        let Some(p) = pointer.filter(|_| self.zig.is_some()) else {
            return;
        };
        self.ast_emit_cast(p, self.ty);
        self.zig_spelling(crate::c5::ast::Spelling::Pointee);
        if let (Some(id), Some((f, depth))) = (self.ast_acc, self.expr_fn(p)) {
            self.set_expr_fn(id, f, depth);
        }
    }

    /// `&a` of array `a`, the node just parsed, of type `ty`.
    pub(super) fn zig_array_address(&mut self, ty: i64) {
        use crate::c5::ast::Spelling;
        let at = self.ast_acc.and_then(|id| self.ast.spellings.get(&id));
        let row = matches!(at, Some(Spelling::Row { .. }));
        self.zig_spelling(Spelling::ArrayAddress { ty, row });
    }

    /// A node for the object `idx` a `sizeof` names; the parse builds none.
    pub(super) fn zig_sizeof_object(&mut self, idx: usize) -> Option<crate::c5::ast::ExprId> {
        self.zig.as_ref()?;
        let s = &self.symbols[idx];
        if s.block_extern_active || s.array_size < 0 || s.is_zero_len_array {
            return None;
        }
        let ty = if s.array_size > 0 {
            self.ptr_level(s.type_)
        } else {
            s.type_
        };
        let ident = crate::c5::ast::Expr::Ident {
            sym: s.entity_record.unwrap_or(idx as u32),
            ty,
            class: s.class,
            val: s.val,
            is_thread_local: s.is_thread_local,
            array_size: s.array_size,
        };
        let pos = self.ast_src_pos();
        Some(self.ast.push_expr(ident, pos))
    }

    /// The `sizeof` operand just parsed unless a function, or an array other
    /// than a declared one, a member, a row of one, one a pointer points
    /// to, or a narrow string.
    pub(super) fn zig_sizeof_operand(
        &self,
        count: i64,
        bytes: i64,
        function: bool,
    ) -> Option<crate::c5::ast::Spelling> {
        use crate::c5::ast::Expr;
        let id = self.ast_acc.filter(|_| self.zig.is_some() && !function)?;
        let shaped = count != 0 || bytes > 0;
        let array = match *self.ast.expr(id) {
            Expr::Ident { array_size, .. } => array_size > 0,
            Expr::Member { array_size, .. } => array_size > 0,
            Expr::Binary { .. } | Expr::Cast { .. } => matches!(
                self.ast.spellings.get(&id),
                Some(crate::c5::ast::Spelling::Row { .. } | crate::c5::ast::Spelling::Pointee)
            ),
            Expr::StrLit { ty, .. } => self.size_of_type(types::remove_ptr_level(ty)) == 1,
            _ => false,
        };
        (array || !shaped).then_some(crate::c5::ast::Spelling::SizeofExpr(id))
    }

    /// The parse at a file-scope object's `=`, when a translation spells
    /// its initializer as written.
    pub(super) fn zig_init_from(&self) -> Option<LexerSnapshot> {
        (self.zig.is_some() && !self.in_function_body()).then(|| self.lex.snapshot())
    }

    /// File-scope object `idx`'s initializer as written, parsed again from
    /// its `=` at `from` ([`Self::zig_init_again`]) into a tree of its own.
    pub(super) fn zig_static_init(
        &mut self,
        idx: usize,
        ty: i64,
        from: LexerSnapshot,
        at: (i64, bool),
    ) {
        let init = self.zig_init_again(idx, ty, from, at);
        let mut ast = core::mem::take(&mut self.ast);
        ast.fn_types = core::mem::take(&mut self.expr_fns);
        if let Some(init) = init
            && let Some(z) = self.zig.as_mut()
        {
            let f = FinishedFunction {
                ast,
                ..FinishedFunction::default()
            };
            z.inits.insert(idx, (f, init));
        }
    }

    /// The parse at a block-scope static object's `=`, when a translation
    /// spells its initializer as written.
    pub(super) fn zig_block_init_from(&self) -> Option<LexerSnapshot> {
        let assign = self.lex.tk == crate::c5::token::Token::Assign;
        (self.zig.is_some() && assign).then(|| self.lex.snapshot())
    }

    /// Block-scope static object `idx`'s initializer as written, parsed
    /// again from its `=` at `from` into the function's tree.
    pub(super) fn zig_block_static_init(
        &mut self,
        idx: usize,
        ty: i64,
        from: Option<LexerSnapshot>,
    ) -> LocalInit {
        let at = (self.symbols[idx].val, self.symbols[idx].is_thread_local);
        (from.and_then(|from| self.zig_init_again(idx, ty, from, at))).unwrap_or(LocalInit::None)
    }

    /// Object `idx`'s initializer parsed again from its `=` at `from`, as an
    /// automatic object's and unevaluated, for its elements as written. It
    /// ends where the parse that wrote the object's bytes at `base`, of the
    /// thread-local image where `tls`, did, and they agree; its reports go.
    fn zig_init_again(
        &mut self,
        idx: usize,
        ty: i64,
        from: LexerSnapshot,
        (base, tls): (i64, bool),
    ) -> Option<LocalInit> {
        let (end, reported, at) = (self.lex.snapshot(), self.sink.mark(), self.lex.tok_start());
        self.restore_lex(from);
        let carriers = self.take_pending_local_carriers();
        let walked = self.discard_operand(|c| c.zig_init_walk(idx, ty), |_| ());
        let init = self.drain_pending_local_init();
        self.restore_pending_local_carriers(carriers);
        let s = &self.symbols[idx];
        let count = if s.is_zero_len_array {
            0
        } else {
            s.array_size.max(1)
        };
        let bytes = self.size_of_type(ty) * count as usize;
        let whole = walked.is_ok()
            && self.lex.tok_start() == at
            && self.zig_init_agrees(&init, ty, (base as usize, tls), bytes);
        self.sink.rollback(reported);
        self.restore_lex(end);
        whole.then_some(init)
    }

    /// Whether elements `init` give the `bytes` bytes at `base`, in order:
    /// an integer literal or a zero range its value, a relocated slot an
    /// element that is neither, and a byte no element covers zero.
    fn zig_init_agrees(
        &self,
        init: &LocalInit,
        ty: i64,
        (base, tls): (usize, bool),
        bytes: usize,
    ) -> bool {
        use crate::c5::ast::{Expr, RuntimeInitElement, RuntimeInitValue as V};
        let one;
        let elements = match init {
            LocalInit::Runtime { elements, .. } => &elements[..],
            &LocalInit::Scalar(e) => {
                let value = V::Expr(e);
                let bitfield = None;
                one = [RuntimeInitElement {
                    offset: 0,
                    value,
                    ty,
                    bitfield,
                }];
                &one[..]
            }
            _ => return false,
        };
        let (data, relocs) = match tls {
            true => (&self.tls_data, &self.tls_data_relocs),
            false => (&self.data, &self.data_relocs),
        };
        let Some(image) = data.get(base..base + bytes) else {
            return false;
        };
        // Per byte: `None` untouched, `Some(None)` any value.
        let mut want: Vec<Option<Option<u8>>> = alloc::vec![None; bytes];
        for el in elements {
            let at = el.offset as usize;
            let (n, lit) = match el.value {
                V::Expr(id) => match *self.ast.expr(id) {
                    Expr::IntLit { val, .. } if el.bitfield.is_none() => {
                        (self.size_of_type(el.ty), Some(val))
                    }
                    _ => (self.size_of_type(el.ty), None),
                },
                V::Zero { bytes } => (bytes as usize, Some(0)),
                V::Copy { bytes, .. } => (bytes as usize, None),
            };
            let Some(span) = want.get_mut(at..at + n) else {
                return false;
            };
            let le = lit.map(|v| (v as i128).to_le_bytes());
            for (i, b) in span.iter_mut().enumerate() {
                *b = Some(le.map(|le| le.get(i).copied().unwrap_or(0)));
            }
        }
        let others = (self.code_relocs.iter().map(|r| r.data_offset))
            .chain(self.extern_data_relocs.iter().map(|r| r.data_offset))
            .filter(|_| !tls);
        let relocs = relocs.iter().map(|r| r.data_offset).chain(others);
        let mut slots =
            relocs.filter_map(|o| (o as usize).checked_sub(base).filter(|&o| o < bytes));
        let bytes_agree = (want.iter().zip(image)).all(|(w, &b)| match w {
            None => b == 0,
            Some(None) => true,
            Some(Some(v)) => b == *v,
        });
        bytes_agree && slots.all(|o| want[o] == Some(None))
    }

    fn zig_init_walk(
        &mut self,
        idx: usize,
        ty: i64,
    ) -> Result<(), crate::badc_codegen::error::C5Error> {
        let (size, inner) = (self.symbols[idx].array_size, self.inner_dims_of(idx));
        let name = self.symbols[idx].name.clone();
        self.next()?;
        if size > 0
            && inner.is_empty()
            && self.zig_string_stores(ty, Some(size as usize))?.is_some()
        {
            return Ok(());
        }
        if size > 0 {
            let elem_fn = self.elem_fn_type(idx);
            self.emit_local_array_init_runtime(0, 0, (ty, elem_fn), size, &inner, &name)?;
        } else if self.is_traversable_aggregate_ty(ty) && self.lex.tk == '{' {
            self.emit_struct_runtime_at(0, 0, types::struct_id_of(ty), true)?;
        } else {
            let target_fn = self.object_fn_type(idx);
            self.emit_local_init_store(0, ty, target_fn)?;
        }
        Ok(())
    }

    /// Whether an automatic object's initializer is staged as the stores of
    /// its elements, which a translation spells as written.
    pub(super) fn zig_keeps_init(&self) -> bool {
        self.zig.is_some()
    }

    /// Element `first` begins the elements of type `elem_ty` that a string
    /// literal of `bytes` bytes staged at `start` initializes.
    pub(super) fn zig_string_init(
        &mut self,
        first: crate::c5::ast::ExprId,
        start: usize,
        bytes: usize,
        elem_ty: i64,
    ) {
        use crate::c5::ast::{Expr, Spelling};
        if self.zig.is_some() {
            let (pos, ty) = (self.ast_src_pos(), self.ptr_level(elem_ty));
            let lit = self.ast.push_expr(
                Expr::StrLit {
                    data_off: start as i64,
                    ty,
                },
                pos,
            );
            let bytes = bytes as u32;
            self.ast.spellings.insert(lit, Spelling::String { bytes });
            self.ast.spellings.insert(first, Spelling::StringInit(lit));
        }
    }

    /// The `case` label of `values` at `from` parsed again, unevaluated, as
    /// expressions; `None` unless it ends where the constant parse did.
    pub(super) fn zig_case_label(
        &mut self,
        from: LexerSnapshot,
        (lo_val, hi_val): (i128, Option<i128>),
    ) -> Option<(CaseLabel, Option<CaseLabel>)> {
        use crate::c5::token::Token;
        let (end, reported, at) = (self.lex.snapshot(), self.sink.mark(), self.lex.tok_start());
        self.restore_lex(from);
        let (mut lo, mut ranged) = (None, false);
        let hi = self.discard_operand(
            |c| {
                c.expr(Token::Cond as i64)?;
                lo = c.ast_acc;
                ranged = c.lex.tk == Token::Ellipsis;
                if ranged {
                    c.next()?;
                    c.expr(Token::Cond as i64)?;
                }
                Ok(())
            },
            |c| c.ast_acc,
        );
        let whole = hi.is_ok() && self.lex.tok_start() == at;
        self.sink.rollback(reported);
        self.restore_lex(end);
        let hi = hi.ok().flatten().filter(|_| ranged).zip(hi_val);
        lo.filter(|_| whole && hi.is_some() == ranged)
            .map(|lo| ((lo, lo_val), hi))
    }

    /// The function types the parse recorded for the body's nodes stay with
    /// its tree.
    pub(super) fn zig_keep_fn_types(&mut self) {
        if self.zig.is_some() {
            self.ast.fn_types = core::mem::take(&mut self.expr_fns);
        }
    }

    /// Block-scope object `sym`, declared by `decl`, is a function pointer
    /// or an array of them: its declaration names the function type.
    pub(super) fn zig_local_fn_type(&mut self, decl: crate::c5::ast::DeclId, sym: usize) {
        let depth = self.symbols[sym].fn_ptr_indirection;
        if self.zig.is_some() && depth > 0 {
            let f = self.symbol_fn_type(sym);
            self.ast.decl_fn_types.insert(decl, (f, depth));
        }
    }

    /// Tag `id` was defined here: in a function body, a translation
    /// declares it at this point of the body.
    pub(super) fn zig_block_tag(&mut self, id: usize) {
        use crate::c5::ast::{Decl, Stmt};
        if self.zig.is_some() && self.in_function_body() {
            let pos = self.ast_src_pos();
            let decl = self.ast.push_decl(Decl::Tag { id }, pos);
            self.ast.push_stmt(Stmt::Decl(decl), pos);
        }
    }

    /// Enter (`true`) or leave a member list.
    pub(super) fn zig_body(&mut self, enter: bool) {
        if let Some(z) = self.zig.as_mut() {
            match enter {
                true => z.body_depth += 1,
                false => z.body_depth -= 1,
            }
        }
    }

    /// A tag specifier of type `ty` that began at `at`.
    pub(super) fn zig_note_tag(&mut self, ty: i64, at: Option<SrcAt>) {
        let Some(at) = at else {
            return;
        };
        let id = match types::enum_id_of(ty) {
            Some(id) => id,
            None if types::is_struct_ty(ty) && types::struct_ptr_depth(ty) == 0 => {
                types::struct_id_of(ty)
            }
            None => return,
        };
        let in_body = self.in_function_body();
        let Some(z) = self.zig.as_mut() else {
            return;
        };
        if in_body {
            return;
        }
        z.tag_sites.entry(id).or_insert(at);
        if z.body_depth == 0 && z.rooted.insert(id) {
            z.items.push(ZigItem::Tag(id));
        }
    }

    /// The current token names a member declarator.
    pub(super) fn zig_member_name(&mut self) {
        if self.zig.is_some() {
            let at = self.zig_site();
            if let Some(z) = self.zig.as_mut() {
                z.member_site = at;
            }
        }
    }

    /// The member next appended to record `id` was named at the last declarator.
    pub(super) fn zig_note_field(&mut self, id: usize) {
        let at = self.structs[id].fields.len();
        let Some(z) = self.zig.as_mut() else {
            return;
        };
        if let Some(site) = z.member_site.take() {
            z.field_sites.insert((id, at), site);
        }
        let protos = core::mem::take(&mut z.protos);
        if !protos.is_empty() {
            z.field_protos.insert((id, at), protos);
        }
    }

    pub(super) fn zig_note_typedef(&mut self, sym: usize, at: Site) {
        if self.zig.is_some() {
            let at = self.zig_src_at(at);
            self.zig_push(ZigItem::Typedef(sym, at));
        }
    }

    pub(super) fn zig_note_function(
        &mut self,
        sym: usize,
        params: &[ParamSpelling],
        def: bool,
        at: Site,
    ) {
        if self.zig.is_some() {
            let at = self.zig_src_at(at);
            self.zig_push(ZigItem::Function {
                sym,
                params: params.to_vec(),
                definition: def,
                at,
            });
        }
    }

    pub(super) fn zig_note_object(&mut self, sym: usize, definition: bool, at: Site) {
        if self.zig.is_some() {
            let at = self.zig_src_at(at);
            self.zig_push(ZigItem::Object {
                sym,
                definition,
                at,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Compiler;
    use crate::badc_codegen::types::Ty;
    use crate::c5::ast::{Expr, LocalInit, RuntimeInitElement, RuntimeInitValue};

    /// A file-scope initializer's elements are kept for its translation
    /// only where they give the bytes the object's own parse wrote.
    #[test]
    fn static_initializer_elements_must_give_the_object_bytes() {
        let mut c = Compiler::new(alloc::string::String::new());
        c.data = alloc::vec![1, 0, 0, 0, 2, 0, 0, 0];
        let int = Ty::Int as i64;
        let pos = c.ast_src_pos();
        let one = c.ast.push_expr(Expr::IntLit { val: 1, ty: int }, pos);
        let two = c.ast.push_expr(Expr::IntLit { val: 2, ty: int }, pos);
        let el = |offset, e| RuntimeInitElement {
            offset,
            value: RuntimeInitValue::Expr(e),
            ty: int,
            bitfield: None,
        };
        let agree = |c: &Compiler, elements| {
            let init = LocalInit::Runtime {
                zero_init: None,
                elements,
                unions: Default::default(),
            };
            c.zig_init_agrees(&init, int, (0, false), 8)
        };
        assert!(agree(&c, alloc::vec![el(0, one), el(4, two)]));
        assert!(agree(&c, alloc::vec![el(0, two), el(4, two), el(0, one)]));
        assert!(!agree(&c, alloc::vec![el(0, one), el(4, one)]));
        assert!(!agree(&c, alloc::vec![el(0, one)]));
        assert!(!agree(&c, alloc::vec![el(4, two), el(4, one)]));
        let s = c.ast.push_expr(
            Expr::StrLit {
                data_off: 0,
                ty: int,
            },
            pos,
        );
        c.data_relocs.push(crate::badc_codegen::program::DataReloc {
            data_offset: 4,
            target_offset: 0,
            target_anchor: 0,
            target_sym: None,
        });
        assert!(agree(&c, alloc::vec![el(0, one), el(4, s)]));
        assert!(!agree(&c, alloc::vec![el(0, one), el(4, two)]));
    }
}
