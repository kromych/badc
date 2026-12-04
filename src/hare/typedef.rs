//! Emit Hare `.td` typedef files for a type-checked [`HirUnit`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::Variadism;
use super::hir::{ConstVal, HirUnit, SliceBase, SymKind};
use super::types::{ArrayKind, FieldLayout, FuncSig, TyKind, TypeId, TypeStore};

pub fn emit_typedefs(unit: &HirUnit) -> String {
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
                        emit_type(&unit.types, *storage)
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
                    out.push_str(&format!(
                        "export type {name} = {};\n",
                        emit_type(&unit.types, *t)
                    ));
                }
                _ => {}
            },
            SymKind::Const { ty, val } => {
                if unit.types.is_flexible(*ty) || *ty == TypeId::NULL {
                    out.push_str(&format!(
                        "export def {name} = {};\n",
                        emit_const(&unit.types, val, *ty)
                    ));
                } else {
                    out.push_str(&format!(
                        "export def {name}: {} = {};\n",
                        emit_type(&unit.types, *ty),
                        emit_const(&unit.types, val, *ty)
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
                    emit_type(&unit.types, *ty)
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
                emit_func_params(&unit.types, sig, true, &mut out);
                out.push_str(&format!(") {};\n", emit_type(&unit.types, sig.result)));
            }
        }
    }
    out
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

fn emit_func_params(ts: &TypeStore, sig: &FuncSig, named: bool, out: &mut String) {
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
        out.push_str(&format!("{pname}: {}", emit_type(ts, pty)));
        if let Some(def) = &p.default_val {
            out.push_str(&format!(" = {}", emit_const(ts, def, pty)));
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

fn emit_record_fields(ts: &TypeStore, prefix: &str, fields: &[FieldLayout]) -> String {
    let mut s = String::from(prefix);
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        if let Some(n) = &f.name {
            s.push_str(&format!("{n}: {}", emit_type(ts, f.ty)));
        } else {
            s.push_str(&emit_type(ts, f.ty));
        }
    }
    s.push_str(" }");
    s
}

fn emit_type(ts: &TypeStore, ty: TypeId) -> String {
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
                emit_type(ts, *t)
            } else {
                ident.unparse()
            }
        }
        TyKind::Enum { ident, .. } => ident.unparse(),
        TyKind::Error(inner) => format!("!{}", emit_type(ts, *inner)),
        TyKind::Pointer { nullable, referent } => {
            if *nullable {
                format!("nullable *{}", emit_type(ts, *referent))
            } else {
                format!("*{}", emit_type(ts, *referent))
            }
        }
        TyKind::Slice(e) => format!("[]{}", emit_type(ts, *e)),
        TyKind::Array { elem, kind } => match kind {
            ArrayKind::Bounded(n) | ArrayKind::Expandable(n) => {
                format!("[{n}]{}", emit_type(ts, *elem))
            }
            ArrayKind::Unbounded => format!("[*]{}", emit_type(ts, *elem)),
        },
        TyKind::Struct { packed, fields } => emit_record_fields(
            ts,
            if *packed {
                "struct @packed { "
            } else {
                "struct { "
            },
            fields,
        ),
        TyKind::Union { fields } => emit_record_fields(ts, "union { ", fields),
        TyKind::Tuple(elems) => {
            let parts: Vec<String> = elems.iter().map(|e| emit_type(ts, e.ty)).collect();
            format!("({})", parts.join(", "))
        }
        TyKind::Tagged(ms) => {
            let parts: Vec<String> = ms.iter().map(|&m| emit_type(ts, m)).collect();
            format!("({})", parts.join(" | "))
        }
        TyKind::Func(sig) => {
            let mut s = String::from("fn(");
            emit_func_params(ts, sig, false, &mut s);
            s.push_str(&format!(") {}", emit_type(ts, sig.result)));
            s
        }
        TyKind::IconConst { .. } => String::from("int"),
        TyKind::Fconst => String::from("f64"),
        TyKind::Rconst(_) => String::from("rune"),
        TyKind::Undefined | TyKind::Invalid => String::from("void"),
    }
}

fn emit_const(ts: &TypeStore, val: &ConstVal, ty: TypeId) -> String {
    match val {
        ConstVal::Bool(b) => String::from(if *b { "true" } else { "false" }),
        ConstVal::Int(n) => format!("{n}"),
        ConstVal::Uint(n) => {
            let d = ts.dealias(ty);
            if matches!(ts.get(d).kind, TyKind::Pointer { .. }) {
                if *n == 0 {
                    format!("null: {}", emit_type(ts, ty))
                } else {
                    format!("{n}u64: uintptr: {}", emit_type(ts, ty))
                }
            } else if d == TypeId::UINTPTR {
                format!("{n}u64: uintptr")
            } else if ts.is_enum(d) && *n > i64::MAX as u64 {
                format!("{n}u64: {}", emit_type(ts, ty))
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
                format!("null: {}", emit_type(ts, ty))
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
                _ => TypeId::INT,
            };
            let parts: Vec<String> = arr.elems.iter().map(|e| emit_const(ts, e, ety)).collect();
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
                _ => TypeId::INT,
            };
            let s = (*start as usize).min(elems.len());
            let e = s.saturating_add(*len as usize).min(elems.len());
            let parts: Vec<String> = elems[s..e]
                .iter()
                .map(|el| emit_const(ts, el, ety))
                .collect();
            format!("[{}]", parts.join(", "))
        }
        ConstVal::Tuple(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|(_, t, v)| emit_const(ts, v, *t))
                .collect();
            format!("({})", parts.join(", "))
        }
        ConstVal::Tagged { tag, val } => {
            format!("({}: {})", emit_const(ts, val, *tag), emit_type(ts, *tag))
        }
        ConstVal::Struct(items) => {
            let d = ts.dealias(ty);
            match &ts.get(d).kind {
                TyKind::Struct { fields, .. } => {
                    let is_alias = matches!(ts.get(ty).kind, TyKind::Alias { exported: true, .. });
                    let mut s = if is_alias {
                        format!("{} {{ ", emit_type(ts, ty))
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
                                s.push_str(&format!("{name} = {}", emit_const(ts, val, f.ty)));
                            } else {
                                s.push_str(&format!(
                                    "{name}: {} = {}",
                                    emit_type(ts, f.ty),
                                    emit_const(ts, val, f.ty)
                                ));
                            }
                        } else {
                            s.push_str(&emit_const(ts, val, f.ty));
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
                                emit_type(ts, ty),
                                emit_const(ts, val, f.ty)
                            )
                        } else {
                            format!(
                                "union {{ {name}: {} = {} }}",
                                emit_type(ts, f.ty),
                                emit_const(ts, val, f.ty)
                            )
                        }
                    } else {
                        String::from("@undefined")
                    }
                }
                _ => String::from("@undefined"),
            }
        }
        ConstVal::Slice { .. } | ConstVal::Addr { .. } => String::from("@undefined"),
    }
}
