//! Emit Hare `.td` typedef files for a type-checked [`HirUnit`].

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{PrimType, Variadism};
use super::hir::{ConstVal, HirUnit, SliceBase, SymKind};
use super::types::{ArrayKind, TyKind, TypeId, TypeStore};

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
                            out.push_str(&format!("\t{vname} = '\\U{:08x}',\n", *val as u32));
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
                    "export @symbol(\"{}\") {tl}{kw} {name}: {};\n",
                    sym.link_name,
                    emit_type(&unit.types, *ty)
                ));
            }
            SymKind::Func { ty, .. } => {
                let sig = match &unit.types.get(*ty).kind {
                    TyKind::Func(s) => s,
                    _ => continue,
                };
                out.push_str(&format!("export @symbol(\"{}\") fn {name}(", sym.link_name));
                for (i, p) in sig.params.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let is_hare_var = sig.variadism == Variadism::Hare && i + 1 == sig.params.len();
                    let pty = if is_hare_var {
                        match unit.types.get(unit.types.dealias(p.ty)).kind {
                            TyKind::Slice(e) => e,
                            _ => p.ty,
                        }
                    } else {
                        p.ty
                    };
                    let pname = if p.name.is_empty() { "_" } else { &p.name };
                    out.push_str(&format!("{pname}: {}", emit_type(&unit.types, pty)));
                    if let Some(def) = &p.default_val {
                        out.push_str(&format!(" = {}", emit_const(&unit.types, def, pty)));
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
                out.push_str(&format!(") {};\n", emit_type(&unit.types, sig.result)));
            }
        }
    }
    out
}

fn emit_type(ts: &TypeStore, ty: TypeId) -> String {
    match &ts.get(ty).kind {
        TyKind::Prim(p) => String::from(match p {
            PrimType::Bool => "bool",
            PrimType::Done => "done",
            PrimType::F32 => "f32",
            PrimType::F64 => "f64",
            PrimType::I8 => "i8",
            PrimType::I16 => "i16",
            PrimType::I32 => "i32",
            PrimType::I64 => "i64",
            PrimType::Int => "int",
            PrimType::Never => "never",
            PrimType::Nomem => "nomem",
            PrimType::Null => "null",
            PrimType::Opaque => "opaque",
            PrimType::Rune => "rune",
            PrimType::Size => "size",
            PrimType::Str => "str",
            PrimType::U8 => "u8",
            PrimType::U16 => "u16",
            PrimType::U32 => "u32",
            PrimType::U64 => "u64",
            PrimType::Uint => "uint",
            PrimType::Uintptr => "uintptr",
            PrimType::Valist => "valist",
            PrimType::Void => "void",
        }),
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
        TyKind::Struct { packed, fields } => {
            let mut s = String::from(if *packed {
                "struct @packed { "
            } else {
                "struct { "
            });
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
        TyKind::Union { fields } => {
            let mut s = String::from("union { ");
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
            for (i, p) in sig.params.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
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
                s.push_str(&format!("_: {}", emit_type(ts, pty)));
                if let Some(def) = &p.default_val {
                    s.push_str(&format!(" = {}", emit_const(ts, def, pty)));
                }
                if is_hare_var {
                    s.push_str("...");
                }
            }
            if sig.variadism == Variadism::C {
                if !sig.params.is_empty() {
                    s.push_str(", ");
                }
                s.push_str("...");
            }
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
                format!("{f:?}{suffix}")
            }
        }
        ConstVal::Rune(r) => format!("'\\U{:08x}'", r),
        ConstVal::Str(bytes) => {
            let mut s = String::from("\"");
            for &b in bytes {
                match b {
                    b'\\' => s.push_str("\\\\"),
                    b'"' => s.push_str("\\\""),
                    b'\n' => s.push_str("\\n"),
                    b'\r' => s.push_str("\\r"),
                    b'\t' => s.push_str("\\t"),
                    0x20..=0x7E => s.push(b as char),
                    _ => s.push_str(&format!("\\x{:02x}", b)),
                }
            }
            s.push('"');
            s
        }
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
        ConstVal::Array(elems) => {
            let ety = match ts.get(ts.dealias(ty)).kind {
                TyKind::Array { elem, .. } => elem,
                _ => TypeId::INT,
            };
            let parts: Vec<String> = elems.iter().map(|e| emit_const(ts, e, ety)).collect();
            format!("[{}]", parts.join(", "))
        }
        ConstVal::Slice {
            base: SliceBase::Inline(elems),
            ..
        } => {
            let ety = match ts.get(ts.dealias(ty)).kind {
                TyKind::Slice(e) => e,
                _ => TypeId::INT,
            };
            let parts: Vec<String> = elems.iter().map(|e| emit_const(ts, e, ety)).collect();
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
            if let TyKind::Struct { fields, .. } = &ts.get(d).kind {
                let is_alias = matches!(ts.get(ty).kind, TyKind::Alias { exported: true, .. });
                let mut s = if is_alias {
                    format!("{} {{ ", emit_type(ts, ty))
                } else {
                    String::from("struct { ")
                };
                let mut first = true;
                for f in fields {
                    let Some(val) = items
                        .iter()
                        .find(|(off, _, _)| *off == f.offset)
                        .map(|(_, _, v)| v)
                    else {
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
                if is_alias {
                    if !first {
                        s.push_str(", ");
                    }
                    s.push_str("... }");
                } else {
                    s.push_str(" }");
                }
                s
            } else {
                String::from("@undefined")
            }
        }
        ConstVal::Slice { .. } | ConstVal::Addr { .. } => String::from("@undefined"),
    }
}
