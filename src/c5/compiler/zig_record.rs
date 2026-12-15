//! A unit's file-scope declarations in source order, with the spellings the
//! type tags leave out, for the Zig translation of a header.

use crate::hash::{HashMap, HashSet};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::types;
use super::{Compiler, Site};
use crate::c5::preprocessor::MacroDef;
use crate::c5::symbol::{DeclSpelling, FnParams};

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
    /// than a declared one, a one-dimensional member, or a narrow string.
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
            Expr::Member { array_size, .. } => {
                array_size > 0 && self.pending.last_array_decay_dims.len() < 2
            }
            Expr::StrLit { ty, .. } => self.size_of_type(types::remove_ptr_level(ty)) == 1,
            _ => false,
        };
        (array || !shaped).then_some(crate::c5::ast::Spelling::SizeofExpr(id))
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
