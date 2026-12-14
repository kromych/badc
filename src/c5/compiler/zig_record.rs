//! A unit's file-scope declarations in source order, with the spellings the
//! type tags leave out, for the Zig translation of a header.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use hashbrown::{HashMap, HashSet};

use super::Compiler;
use super::types;
use crate::c5::preprocessor::MacroDef;
use crate::c5::symbol::{DeclSpelling, FnParams};

/// File, line and column.
pub(crate) type SrcAt = (String, u32, u32);

#[cfg_attr(not(feature = "zig"), allow(dead_code))]
#[derive(Debug, Clone)]
pub(crate) enum ZigItem {
    /// A struct, union or enum tag a file-scope declaration first named,
    /// outside any member list.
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

/// The parameter lists a declaration spelled with their parameters'
/// spellings: the names and typedefs the function types it holds drop.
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
    /// The typedefs whose type was spelled `__builtin_va_list`.
    pub va_list_typedefs: HashSet<usize>,
    /// What the declaration being parsed spelled so far.
    protos: Protos,
    va_list: bool,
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

    fn zig_sym_site(&self, sym: usize) -> SrcAt {
        let b = &self.symbols[sym].binding;
        let (line, col) = match b.decl_offset {
            Some(at) => self.lex.position_at(at as usize),
            None => (b.decl_line as u32, 1),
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
            if core::mem::take(&mut z.va_list) && matches!(item, ZigItem::Typedef(..)) {
                z.va_list_typedefs.insert(sym);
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

    /// The declaration being parsed spelled `__builtin_va_list`.
    pub(super) fn zig_note_va_list(&mut self) {
        if let Some(z) = self.zig.as_mut() {
            z.va_list = true;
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

    /// The member about to be appended to record `id` was named where the
    /// last member declarator was.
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
        z.va_list = false;
    }

    pub(super) fn zig_note_typedef(&mut self, sym: usize) {
        if self.zig.is_some() {
            let at = self.zig_sym_site(sym);
            self.zig_push(ZigItem::Typedef(sym, at));
        }
    }

    pub(super) fn zig_note_function(&mut self, sym: usize, params: &[ParamSpelling], def: bool) {
        if self.zig.is_some() {
            let at = self.zig_sym_site(sym);
            self.zig_push(ZigItem::Function {
                sym,
                params: params.to_vec(),
                definition: def,
                at,
            });
        }
    }

    pub(super) fn zig_note_object(&mut self, sym: usize, definition: bool) {
        if self.zig.is_some() {
            let at = self.zig_sym_site(sym);
            self.zig_push(ZigItem::Object {
                sym,
                definition,
                at,
            });
        }
    }
}
