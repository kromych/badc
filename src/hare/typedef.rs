//! Emit Hare `.td` typedef files for a type-checked [`HirUnit`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::ast::Variadism;
use super::hir::{ConstVal, HirUnit, SliceBase, SymId, SymKind, Symbol};
use super::types::{ArrayKind, FieldLayout, FuncSig, TyKind, TypeId, TypeStore};

/// The types and symbols a typedef names, and the first constant it could
/// not write as source.
struct Cx<'a> {
    ts: &'a TypeStore,
    syms: &'a [Symbol],
    error: RefCell<Option<String>>,
}

impl<'a> Cx<'a> {
    fn new(ts: &'a TypeStore, syms: &'a [Symbol]) -> Self {
        Cx {
            ts,
            syms,
            error: RefCell::new(None),
        }
    }

    fn fail(&self, message: String) -> String {
        self.error.borrow_mut().get_or_insert(message);
        String::new()
    }

    fn result(self, text: String) -> Result<String, String> {
        match self.error.into_inner() {
            Some(e) => Err(e),
            None => Ok(text),
        }
    }
}

/// `val`, a constant of type `ty`, as source another module evaluates to
/// the same value, or why it has none.
pub(crate) fn const_source(
    ts: &TypeStore,
    syms: &[Symbol],
    val: &ConstVal,
    ty: TypeId,
) -> Result<String, String> {
    let cx = Cx::new(ts, syms);
    let text = emit_const(&cx, val, ty);
    cx.result(text)
}

pub fn emit_typedefs(unit: &HirUnit) -> Result<String, String> {
    let cx = Cx::new(&unit.types, &unit.symbols);
    let mut out = String::new();
    for imp in &unit.imports {
        out.push_str(&format!("use {};\n", imp.unparse()));
    }
    for sym in &unit.symbols {
        if !sym.exported || sym.imported {
            continue;
        }
        let name = sym.ident.unparse();
        match &sym.kind {
            SymKind::Type(tid) => match &unit.types.get(*tid).kind {
                TyKind::Enum {
                    storage, variants, ..
                } => {
                    out.push_str(&format!(
                        "export type {name} = enum {} {{\n",
                        emit_type(&cx, *storage)
                    ));
                    for (vname, val) in variants {
                        if *storage == TypeId::RUNE {
                            out.push_str(&format!("\t{vname} = {},\n", emit_rune(*val as u32)));
                        } else if *storage == TypeId::UINTPTR {
                            out.push_str(&format!("\t{vname} = {}u64: uintptr,\n", *val as u64));
                        } else {
                            out.push_str(&format!("\t{vname} = {val},\n"));
                        }
                    }
                    out.push_str("};\n");
                }
                TyKind::Alias {
                    target: Some(t), ..
                } => {
                    out.push_str(&format!("export type {name} = {};\n", emit_type(&cx, *t)));
                }
                _ => {}
            },
            SymKind::Const { ty, val } => {
                if unit.types.is_flexible(*ty) || *ty == TypeId::NULL {
                    out.push_str(&format!(
                        "export def {name} = {};\n",
                        emit_const(&cx, val, *ty)
                    ));
                } else {
                    out.push_str(&format!(
                        "export def {name}: {} = {};\n",
                        emit_type(&cx, *ty),
                        emit_const(&cx, val, *ty)
                    ));
                }
            }
            SymKind::Global {
                ty,
                is_const,
                threadlocal,
                ..
            } => {
                let kw = if *is_const { "const" } else { "let" };
                let tl = if *threadlocal { "@threadlocal " } else { "" };
                out.push_str(&format!(
                    "export @symbol({}) {tl}{kw} {name}: {};\n",
                    escape_str_literal(sym.link_name.as_bytes()),
                    emit_type(&cx, *ty)
                ));
            }
            SymKind::Func { ty, .. } => {
                let sig = match &unit.types.get(*ty).kind {
                    TyKind::Func(s) => s,
                    _ => continue,
                };
                out.push_str(&format!(
                    "export @symbol({}) fn {name}(",
                    escape_str_literal(sym.link_name.as_bytes())
                ));
                emit_func_params(&cx, sig, true, &mut out);
                out.push_str(&format!(") {};\n", emit_type(&cx, sig.result)));
            }
        }
    }
    cx.result(out)
}

fn emit_rune(r: u32) -> String {
    if char::from_u32(r).is_some() {
        format!("'\\U{r:08x}'")
    } else {
        format!("{r}u32: rune")
    }
}

fn escape_str_literal(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() + 2);
    s.push('"');
    for &b in bytes {
        match b {
            b'\\' => s.push_str("\\\\"),
            b'"' => s.push_str("\\\""),
            b'\n' => s.push_str("\\n"),
            b'\r' => s.push_str("\\r"),
            b'\t' => s.push_str("\\t"),
            0x20..=0x7E => s.push(b as char),
            _ => s.push_str(&format!("\\x{b:02x}")),
        }
    }
    s.push('"');
    s
}

fn emit_func_params(cx: &Cx<'_>, sig: &FuncSig, named: bool, out: &mut String) {
    let ts = cx.ts;
    for (i, p) in sig.params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let is_hare_var = sig.variadism == Variadism::Hare && i + 1 == sig.params.len();
        let pty = if is_hare_var {
            match ts.get(ts.dealias(p.ty)).kind {
                TyKind::Slice(e) => e,
                _ => p.ty,
            }
        } else {
            p.ty
        };
        let pname = if named && !p.name.is_empty() {
            p.name.as_str()
        } else {
            "_"
        };
        out.push_str(&format!("{pname}: {}", emit_type(cx, pty)));
        if let Some(def) = &p.default_val {
            out.push_str(&format!(" = {}", emit_const(cx, def, pty)));
        }
        if is_hare_var {
            out.push_str("...");
        }
    }
    if sig.variadism == Variadism::C {
        if !sig.params.is_empty() {
            out.push_str(", ");
        }
        out.push_str("...");
    }
}

fn emit_record_fields(cx: &Cx<'_>, prefix: &str, fields: &[FieldLayout]) -> String {
    let mut s = String::from(prefix);
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        if let Some(n) = &f.name {
            s.push_str(&format!("{n}: {}", emit_type(cx, f.ty)));
        } else {
            s.push_str(&emit_type(cx, f.ty));
        }
    }
    s.push_str(" }");
    s
}

fn emit_type(cx: &Cx<'_>, ty: TypeId) -> String {
    let ts = cx.ts;
    match &ts.get(ty).kind {
        TyKind::Prim(p) => String::from(p.as_str()),
        TyKind::Alias {
            ident,
            exported,
            target,
        } => {
            if *exported {
                ident.unparse()
            } else if let Some(t) = target {
                emit_type(cx, *t)
            } else {
                ident.unparse()
            }
        }
        TyKind::Enum { ident, .. } => ident.unparse(),
        TyKind::Error(inner) => format!("!{}", emit_type(cx, *inner)),
        TyKind::Pointer { nullable, referent } => {
            if *nullable {
                format!("nullable *{}", emit_type(cx, *referent))
            } else {
                format!("*{}", emit_type(cx, *referent))
            }
        }
        TyKind::Slice(e) => format!("[]{}", emit_type(cx, *e)),
        TyKind::Array { elem, kind } => match kind {
            ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                format!("[{n}]{}", emit_type(cx, *elem))
            }
            ArrayKind::Unbounded => format!("[*]{}", emit_type(cx, *elem)),
        },
        TyKind::Struct { packed, fields } => emit_record_fields(
            cx,
            if *packed {
                "struct @packed { "
            } else {
                "struct { "
            },
            fields,
        ),
        TyKind::Union { fields } => emit_record_fields(cx, "union { ", fields),
        TyKind::Tuple(elems) => {
            let parts: Vec<String> = elems.iter().map(|e| emit_type(cx, e.ty)).collect();
            format!("({})", parts.join(", "))
        }
        TyKind::Tagged(ms) => {
            let parts: Vec<String> = ms.iter().map(|&m| emit_type(cx, m)).collect();
            format!("({})", parts.join(" | "))
        }
        TyKind::Func(sig) => {
            let mut s = String::from("fn(");
            emit_func_params(cx, sig, false, &mut s);
            s.push_str(&format!(") {}", emit_type(cx, sig.result)));
            s
        }
        TyKind::IconConst { .. } => String::from("int"),
        TyKind::Fconst => String::from("f64"),
        TyKind::Rconst(_) => String::from("rune"),
        TyKind::Undefined | TyKind::Invalid => String::from("void"),
    }
}

fn emit_const(cx: &Cx<'_>, val: &ConstVal, ty: TypeId) -> String {
    let ts = cx.ts;
    match val {
        ConstVal::Bool(b) => String::from(if *b { "true" } else { "false" }),
        ConstVal::Int(n) => format!("{n}"),
        ConstVal::Uint(n) => {
            let d = ts.dealias(ty);
            if matches!(ts.get(d).kind, TyKind::Pointer { .. }) {
                if *n == 0 {
                    format!("null: {}", emit_type(cx, ty))
                } else {
                    format!("{n}u64: uintptr: {}", emit_type(cx, ty))
                }
            } else if d == TypeId::UINTPTR {
                format!("{n}u64: uintptr")
            } else if ts.is_enum(d) && *n > i64::MAX as u64 {
                format!("{n}u64: {}", emit_type(cx, ty))
            } else {
                format!("{n}")
            }
        }
        ConstVal::Float(f) => {
            let d = ts.dealias(ty);
            let suffix = if d == TypeId::F32 {
                "f32"
            } else if d == TypeId::F64 {
                "f64"
            } else {
                ""
            };
            if f.is_nan() {
                format!("0.0{suffix} / 0.0{suffix}")
            } else if f.is_infinite() {
                let sign = if f.is_sign_negative() { "-" } else { "" };
                format!("{sign}1.0{suffix} / 0.0{suffix}")
            } else {
                let mut repr = format!("{f:?}");
                // Rust `f64::Debug` omits `.0` for `|f| >= 1e16` (`1e16`), which
                // re-parses as an integer literal when `suffix` is empty.
                if !repr.contains('.') {
                    if let Some(ep) = repr.find(['e', 'E']) {
                        repr.insert_str(ep, ".0");
                    } else {
                        repr.push_str(".0");
                    }
                }
                format!("{repr}{suffix}")
            }
        }
        ConstVal::Rune(r) => emit_rune(*r),
        ConstVal::Str(bytes) => escape_str_literal(bytes),
        ConstVal::Null => {
            let d = ts.dealias(ty);
            if matches!(ts.get(d).kind, TyKind::Pointer { .. }) {
                format!("null: {}", emit_type(cx, ty))
            } else {
                String::from("null")
            }
        }
        ConstVal::Void => String::from("void"),
        ConstVal::Done => String::from("done"),
        ConstVal::Nomem => String::from("nomem"),
        ConstVal::Undefined => String::from("@undefined"),
        ConstVal::Array(arr) => {
            let ety = match ts.get(ts.dealias(ty)).kind {
                TyKind::Array { elem, .. } => elem,
                _ => return cx.fail(format!("array constant of '{}'", ts.format_type(ty))),
            };
            let parts: Vec<String> = arr.elems.iter().map(|e| emit_const(cx, e, ety)).collect();
            // The repeated elements are written as the expansion of the last.
            let more = if arr.len > arr.elems.len() as u64 {
                "..."
            } else {
                ""
            };
            format!("[{}{more}]", parts.join(", "))
        }
        ConstVal::Slice {
            base: SliceBase::Inline(elems),
            start,
            len,
            ..
        } => {
            let ety = match ts.get(ts.dealias(ty)).kind {
                TyKind::Slice(e) => e,
                _ => return cx.fail(format!("slice constant of '{}'", ts.format_type(ty))),
            };
            let s = (*start as usize).min(elems.len());
            let e = s.saturating_add(*len as usize).min(elems.len());
            let parts: Vec<String> = elems[s..e]
                .iter()
                .map(|el| emit_const(cx, el, ety))
                .collect();
            format!("[{}]", parts.join(", "))
        }
        ConstVal::Tuple(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|(_, t, v)| emit_const(cx, v, *t))
                .collect();
            format!("({})", parts.join(", "))
        }
        ConstVal::Tagged { tag, val } => {
            format!("({}: {})", emit_const(cx, val, *tag), emit_type(cx, *tag))
        }
        ConstVal::Struct(items) => {
            let d = ts.dealias(ty);
            match &ts.get(d).kind {
                TyKind::Struct { fields, .. } => {
                    let is_alias = matches!(ts.get(ty).kind, TyKind::Alias { exported: true, .. });
                    let mut s = if is_alias {
                        format!("{} {{ ", emit_type(cx, ty))
                    } else {
                        String::from("struct { ")
                    };
                    let mut first = true;
                    let mut omitted_named = false;
                    for f in fields {
                        let matched = items
                            .iter()
                            .find(|(off, ity, _)| {
                                *off == f.offset && ts.dealias(*ity) == ts.dealias(f.ty)
                            })
                            .or_else(|| {
                                (ts.size_of(f.ty) > 0)
                                    .then(|| items.iter().find(|(off, _, _)| *off == f.offset))
                                    .flatten()
                            })
                            .map(|(_, _, v)| v);
                        let Some(val) = matched else {
                            if f.name.as_deref().is_some_and(|n| n != "_") {
                                omitted_named = true;
                            }
                            continue;
                        };
                        if !first {
                            s.push_str(", ");
                        }
                        first = false;
                        if let Some(name) = &f.name {
                            if is_alias {
                                s.push_str(&format!("{name} = {}", emit_const(cx, val, f.ty)));
                            } else {
                                s.push_str(&format!(
                                    "{name}: {} = {}",
                                    emit_type(cx, f.ty),
                                    emit_const(cx, val, f.ty)
                                ));
                            }
                        } else {
                            s.push_str(&emit_const(cx, val, f.ty));
                        }
                    }
                    if is_alias && omitted_named {
                        if !first {
                            s.push_str(", ");
                        }
                        s.push_str("... }");
                    } else {
                        s.push_str(" }");
                    }
                    s
                }
                TyKind::Union { fields } => {
                    let is_alias = matches!(ts.get(ty).kind, TyKind::Alias { exported: true, .. });
                    if let Some((_, ity, val)) = items.first()
                        && let Some(f) =
                            fields.iter().find(|f| ts.dealias(f.ty) == ts.dealias(*ity))
                        && let Some(name) = &f.name
                    {
                        if is_alias {
                            format!(
                                "{} {{ {name} = {} }}",
                                emit_type(cx, ty),
                                emit_const(cx, val, f.ty)
                            )
                        } else {
                            format!(
                                "union {{ {name}: {} = {} }}",
                                emit_type(cx, f.ty),
                                emit_const(cx, val, f.ty)
                            )
                        }
                    } else {
                        cx.fail(format!(
                            "union constant of '{}' holds none of its members",
                            ts.format_type(ty)
                        ))
                    }
                }
                _ => cx.fail(format!("struct constant of type '{}'", ts.format_type(ty))),
            }
        }
        ConstVal::Addr { sym, offset } => {
            let (name, oty) = match object_name(cx, *sym) {
                Ok(named) => named,
                Err(e) => return cx.fail(e),
            };
            let Ok(at) = u64::try_from(*offset) else {
                return cx.fail(format!("address before the start of '{name}'"));
            };
            let referent = match ts.get(ts.dealias(ty)).kind {
                TyKind::Pointer { referent, .. } => Some(ts.dealias(referent)),
                _ => None,
            };
            let exact = referent.and_then(|r| designate(ts, oty, at, &|t| ts.dealias(t) == r));
            if let Some(path) = exact {
                format!("&{name}{path}")
            } else if let Some(path) = designate(ts, oty, at, &|_| true) {
                format!("&{name}{path}: {}", emit_type(cx, ty))
            } else {
                cx.fail(format!("no expression designates the address in '{name}'"))
            }
        }
        ConstVal::Slice {
            base: SliceBase::Global { sym, offset },
            start,
            len,
            cap,
        } => {
            let (name, oty) = match object_name(cx, *sym) {
                Ok(named) => named,
                Err(e) => return cx.fail(e),
            };
            let TyKind::Slice(elem) = ts.get(ts.dealias(ty)).kind else {
                return cx.fail(format!("slice constant of type '{}'", ts.format_type(ty)));
            };
            // The constant slices an array of `start + cap` elements.
            let whole = start + cap;
            let array = |t: TypeId| match ts.get(ts.dealias(t)).kind {
                TyKind::Array {
                    elem: e,
                    kind: ArrayKind::Bounded(n),
                } => n == whole && ts.dealias(e) == ts.dealias(elem),
                _ => false,
            };
            match designate(ts, oty, *offset, &array) {
                Some(path) => format!("{name}{path}[{start}..{}]", start + len),
                None => cx.fail(format!("no expression designates the array in '{name}'")),
            }
        }
    }
}

/// The name another module gives the object or function `sym`, and its type.
fn object_name(cx: &Cx<'_>, sym: SymId) -> Result<(String, TypeId), String> {
    let s = &cx.syms[sym.0 as usize];
    let (ty, named) = match &s.kind {
        SymKind::Global {
            ty,
            artificial,
            owner_fn,
            ..
        } => (*ty, !*artificial && owner_fn.is_none()),
        SymKind::Func { ty, .. } => (*ty, true),
        _ => return Err(format!("address of '{}'", s.ident.unparse())),
    };
    if !named {
        Err(String::from(
            "exported constant holds the address of an unnamed object",
        ))
    } else if !s.exported && !s.imported {
        let name = s.ident.unparse();
        Err(format!(
            "exported constant refers to '{name}', which is not exported"
        ))
    } else {
        Ok((s.ident.unparse(), ty))
    }
}

/// The designator, after an object of type `ty`, of its subobject at byte
/// `at` for which `want` holds: array indexes, field names and tuple
/// positions, the outermost such subobject first.
fn designate(ts: &TypeStore, ty: TypeId, at: u64, want: &dyn Fn(TypeId) -> bool) -> Option<String> {
    if at == 0 && want(ty) {
        return Some(String::new());
    }
    let within = |off: u64, fty: TypeId| {
        at.checked_sub(off)
            .filter(|r| *r == 0 || *r < ts.size_of(fty))
            .and_then(|r| designate(ts, fty, r, want))
    };
    match &ts.get(ts.dealias(ty)).kind {
        TyKind::Array { elem, .. } => {
            let esz = ts.size_of(*elem);
            if esz == 0 || esz == super::types::SIZE_UNDEFINED {
                return None;
            }
            let rest = designate(ts, *elem, at % esz, want)?;
            Some(format!("[{}]{rest}", at / esz))
        }
        TyKind::Struct { fields, .. } | TyKind::Union { fields } => fields.iter().find_map(|f| {
            let rest = within(f.offset, f.ty)?;
            Some(match &f.name {
                Some(n) => format!(".{n}{rest}"),
                None => rest,
            })
        }),
        TyKind::Tuple(elems) => elems
            .iter()
            .enumerate()
            .find_map(|(i, e)| Some(format!(".{i}{}", within(e.offset, e.ty)?))),
        _ => None,
    }
}
