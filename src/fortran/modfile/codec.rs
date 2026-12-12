//! Wire-format encoders and decoders for types, constants, and spec expressions in `.mod` files.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::{
    ArrayCtorItem, BinaryOp, CallArg, CharLenSpec, DimSpec, Expr, ExprKind, TypeSpec, UnaryOp,
};
use super::super::lexer::lex;
use super::super::parser::decl::parse_dim_spec_list;
use super::super::parser::expr::{StmtCursor, parse_expr};
use super::super::span::Span;
use super::super::token::{KindSpec, SourceForm, Token, TokenKind};
use super::super::types::*;

pub(super) fn encode_base(b: BaseType) -> String {
    match b {
        BaseType::Void => String::from("V"),
        BaseType::Integer(k) => format!("I{k}"),
        BaseType::Real(k) => format!("R{k}"),
        BaseType::Complex(k) => format!("C{k}"),
        BaseType::Logical(k) => format!("L{k}"),
        BaseType::Character(CharLen::Const(n)) => format!("S{n}"),
        BaseType::Character(CharLen::Assumed) => String::from("S*"),
        BaseType::Character(CharLen::Deferred) => String::from("S:"),
        BaseType::Character(CharLen::Dynamic) => String::from("SD"),
        BaseType::Derived(id) => format!("T{}", id.0),
        BaseType::Procedure => String::from("P"),
        BaseType::CPtr => String::from("CP"),
    }
}

fn valid_int_kind(k: u8) -> Option<u8> {
    matches!(k, 1 | 2 | 4 | 8).then_some(k)
}

fn valid_real_kind(k: u8) -> Option<u8> {
    matches!(k, 4 | 8).then_some(k)
}

pub(super) fn decode_base(s: &str) -> Option<BaseType> {
    if s == "V" {
        return Some(BaseType::Void);
    }
    if s == "P" {
        return Some(BaseType::Procedure);
    }
    if s == "CP" {
        return Some(BaseType::CPtr);
    }
    let mut chars = s.chars();
    let first = chars.next()?;
    let tail = chars.as_str();
    match first {
        'I' => Some(BaseType::Integer(valid_int_kind(tail.parse().ok()?)?)),
        'R' => Some(BaseType::Real(valid_real_kind(tail.parse().ok()?)?)),
        'C' => Some(BaseType::Complex(valid_real_kind(tail.parse().ok()?)?)),
        'L' => Some(BaseType::Logical(valid_int_kind(tail.parse().ok()?)?)),
        'T' => Some(BaseType::Derived(DerivedId(tail.parse().ok()?))),
        'S' => match tail {
            "*" => Some(BaseType::Character(CharLen::Assumed)),
            ":" => Some(BaseType::Character(CharLen::Deferred)),
            "D" => Some(BaseType::Character(CharLen::Dynamic)),
            n => {
                let len: usize = n.parse().ok()?;
                if (len as u64) > crate::fortran::sema::MAX_STATIC_OBJECT_BYTES {
                    return None;
                }
                Some(BaseType::Character(CharLen::Const(len)))
            }
        },
        _ => None,
    }
}

pub(super) fn encode_ftype(ty: &FType) -> String {
    let mut s = encode_base(ty.base);
    if let Some(arr) = &ty.array {
        let kc = match arr.kind {
            ArrayKind::Explicit => 'E',
            ArrayKind::AssumedSize => 'Z',
            ArrayKind::AssumedShape => 'A',
            ArrayKind::Deferred => 'D',
            ArrayKind::AssumedRank => 'R',
        };
        s.push('@');
        s.push(kc);
        for (i, d) in arr.dims.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            match d {
                StaticDim::Const { lower, upper } => s.push_str(&format!("{lower}:{upper}")),
                StaticDim::Dynamic { lower_const } => match lower_const {
                    Some(lo) => s.push_str(&format!("d{lo}")),
                    None => s.push_str("d?"),
                },
                StaticDim::AssumedSize { lower_const } => match lower_const {
                    Some(lo) => s.push_str(&format!("*{lo}")),
                    None => s.push_str("*?"),
                },
                StaticDim::Deferred { lower_const } => match lower_const {
                    Some(lo) => s.push_str(&format!(":{lo}")),
                    None => s.push_str(":?"),
                },
            }
        }
    }
    s
}

fn decode_opt_lower(s: &str) -> Option<Option<i64>> {
    if s == "?" {
        Some(None)
    } else {
        Some(Some(s.parse().ok()?))
    }
}

pub(super) fn decode_ftype(s: &str) -> Option<FType> {
    let Some((bstr, astr)) = s.split_once('@') else {
        return Some(FType::scalar(decode_base(s)?));
    };
    let base = decode_base(bstr)?;
    if matches!(base, BaseType::Void | BaseType::Procedure) {
        return None;
    }
    let mut chars = astr.chars();
    let kc = chars.next()?;
    let kind = match kc {
        'E' => ArrayKind::Explicit,
        'Z' => ArrayKind::AssumedSize,
        'A' => ArrayKind::AssumedShape,
        'D' => ArrayKind::Deferred,
        'R' => ArrayKind::AssumedRank,
        _ => return None,
    };
    if kind == ArrayKind::AssumedRank {
        if !chars.as_str().is_empty() {
            return None;
        }
        return Some(FType {
            base,
            array: Some(ArrayType {
                kind: ArrayKind::AssumedRank,
                dims: Vec::new(),
            }),
        });
    }
    let mut dims = Vec::new();
    let mut const_elems: i128 = 1;
    let mut max_ext: i128 = 0;
    let mut all_const = true;
    let mut has_zero = false;
    for part in chars.as_str().split(',') {
        if dims.len() >= 15 {
            return None;
        }
        if let Some(lo) = part.strip_prefix('d') {
            all_const = false;
            dims.push(StaticDim::Dynamic {
                lower_const: decode_opt_lower(lo)?,
            });
        } else if let Some(lo) = part.strip_prefix('*') {
            all_const = false;
            dims.push(StaticDim::AssumedSize {
                lower_const: decode_opt_lower(lo)?,
            });
        } else if let Some(lo) = part.strip_prefix(':') {
            all_const = false;
            dims.push(StaticDim::Deferred {
                lower_const: decode_opt_lower(lo)?,
            });
        } else if let Some((l, u)) = part.split_once(':') {
            let lower: i64 = l.parse().ok()?;
            let upper: i64 = u.parse().ok()?;
            let ext = (i128::from(upper) - i128::from(lower) + 1).max(0);
            if ext > max_ext {
                max_ext = ext;
            }
            if ext == 0 {
                has_zero = true;
            } else if all_const && !has_zero {
                const_elems = const_elems.saturating_mul(ext);
            }
            dims.push(StaticDim::Const { lower, upper });
        } else {
            return None;
        }
    }
    let limit = i128::from(crate::fortran::sema::MAX_STATIC_OBJECT_BYTES);
    if dims.is_empty()
        || (!(all_const && has_zero) && (max_ext > limit || (all_const && const_elems > limit)))
    {
        return None;
    }
    let dims_match_kind = match kind {
        ArrayKind::Explicit => dims
            .iter()
            .all(|d| matches!(d, StaticDim::Const { .. } | StaticDim::Dynamic { .. })),
        ArrayKind::AssumedSize => {
            matches!(dims.last(), Some(StaticDim::AssumedSize { .. }))
                && dims[..dims.len() - 1]
                    .iter()
                    .all(|d| matches!(d, StaticDim::Const { .. } | StaticDim::Dynamic { .. }))
        }
        ArrayKind::AssumedShape => dims.iter().all(|d| matches!(d, StaticDim::Deferred { .. })),
        ArrayKind::Deferred => dims
            .iter()
            .all(|d| matches!(d, StaticDim::Deferred { lower_const: None })),
        ArrayKind::AssumedRank => dims.is_empty(),
    };
    if !dims_match_kind {
        return None;
    }
    Some(FType {
        base,
        array: Some(ArrayType { kind, dims }),
    })
}

pub(super) const MAX_CONST_DEPTH: usize = 64;
const MAX_CONST_ELEMS: usize = 1_000_000;

pub(super) fn encode_const(cv: &ConstVal) -> Option<String> {
    let mut out = String::new();
    encode_const_into(cv, &mut out, 0)?;
    Some(out)
}

fn encode_const_into(cv: &ConstVal, out: &mut String, depth: usize) -> Option<()> {
    if depth > MAX_CONST_DEPTH {
        return None;
    }
    if !out.is_empty() {
        out.push(' ');
    }
    match cv {
        ConstVal::Int(v, k) => out.push_str(&format!("I {k} {v}")),
        ConstVal::Real(v, k) => out.push_str(&format!("R {k} {}", v.to_bits())),
        ConstVal::Complex(r, i, k) => {
            out.push_str(&format!("C {k} {} {}", r.to_bits(), i.to_bits()));
        }
        ConstVal::Logical(b, k) => out.push_str(&format!("L {k} {}", u8::from(*b))),
        ConstVal::Char(bytes) => {
            if bytes.is_empty() {
                out.push_str("S -");
            } else {
                out.push_str("S ");
                for b in bytes {
                    out.push_str(&format!("{b:02x}"));
                }
            }
        }
        ConstVal::Array {
            elem_base,
            dims,
            elems,
        } => {
            let mut dstr = String::new();
            if dims.is_empty() {
                dstr.push('-');
            } else {
                for (i, (lo, hi)) in dims.iter().enumerate() {
                    if i > 0 {
                        dstr.push(',');
                    }
                    dstr.push_str(&format!("{lo}:{hi}"));
                }
            }
            out.push_str(&format!(
                "A {} {} {}",
                encode_base(*elem_base),
                dstr,
                elems.len()
            ));
            for e in elems {
                encode_const_into(e, out, depth + 1)?;
            }
        }
        ConstVal::Struct { id, fields } => {
            out.push_str(&format!("U {} {}", id.0, fields.len()));
            for f in fields {
                encode_const_into(f, out, depth + 1)?;
            }
        }
        ConstVal::Null => out.push('N'),
    }
    Some(())
}

pub(super) fn decode_const(s: &str) -> Option<ConstVal> {
    let mut sp = s.split_whitespace();
    let mut mem_bytes = 0usize;
    let val = decode_const_from(&mut sp, 0, &mut mem_bytes)?;
    if sp.next().is_some() {
        return None;
    }
    Some(val)
}

fn decode_const_from(
    sp: &mut core::str::SplitWhitespace<'_>,
    depth: usize,
    mem_bytes: &mut usize,
) -> Option<ConstVal> {
    if depth > MAX_CONST_DEPTH {
        return None;
    }
    *mem_bytes = mem_bytes.saturating_add(24);
    if *mem_bytes > crate::fortran::sema::const_eval::MAX_CONST_BYTES {
        return None;
    }
    match sp.next()? {
        "I" => {
            let k = valid_int_kind(sp.next()?.parse().ok()?)?;
            let v = sp.next()?.parse().ok()?;
            Some(ConstVal::Int(v, k))
        }
        "R" => {
            let k = valid_real_kind(sp.next()?.parse().ok()?)?;
            let bits: u64 = sp.next()?.parse().ok()?;
            Some(ConstVal::Real(f64::from_bits(bits), k))
        }
        "C" => {
            let k = valid_real_kind(sp.next()?.parse().ok()?)?;
            let rb: u64 = sp.next()?.parse().ok()?;
            let ib: u64 = sp.next()?.parse().ok()?;
            Some(ConstVal::Complex(f64::from_bits(rb), f64::from_bits(ib), k))
        }
        "L" => {
            let k = valid_int_kind(sp.next()?.parse().ok()?)?;
            let b = sp.next()? == "1";
            Some(ConstVal::Logical(b, k))
        }
        "S" => {
            let hex = sp.next()?;
            if hex == "-" {
                return Some(ConstVal::Char(Vec::new()));
            }
            let hb = hex.as_bytes();
            if !hb.len().is_multiple_of(2) {
                return None;
            }
            let nbytes = hb.len() / 2;
            if nbytes > crate::fortran::sema::MAX_CONST_CHAR_LEN {
                return None;
            }
            *mem_bytes = mem_bytes.saturating_add(nbytes);
            if *mem_bytes > crate::fortran::sema::const_eval::MAX_CONST_BYTES {
                return None;
            }
            let mut bytes = Vec::with_capacity(nbytes);
            let mut i = 0;
            while i + 1 < hb.len() {
                let pair = core::str::from_utf8(&hb[i..i + 2]).ok()?;
                bytes.push(u8::from_str_radix(pair, 16).ok()?);
                i += 2;
            }
            Some(ConstVal::Char(bytes))
        }
        "A" => {
            let elem_base = decode_base(sp.next()?)?;
            match elem_base {
                BaseType::Void | BaseType::Procedure => return None,
                BaseType::Character(CharLen::Const(w))
                    if w > crate::fortran::sema::MAX_CONST_CHAR_LEN =>
                {
                    return None;
                }
                BaseType::Character(cl) if !matches!(cl, CharLen::Const(_)) => return None,
                _ => {}
            }
            let dstr = sp.next()?;
            if dstr == "-" {
                return None;
            }
            let mut dims = Vec::new();
            for part in dstr.split(',') {
                if dims.len() >= 15 {
                    return None;
                }
                let (l, u) = part.split_once(':')?;
                dims.push((l.parse::<i64>().ok()?, u.parse::<i64>().ok()?));
            }
            if dims.is_empty() {
                return None;
            }
            let count: usize = sp.next()?.parse().ok()?;
            if count > MAX_CONST_ELEMS {
                return None;
            }
            let mut prod_opt: Option<i128> = Some(1);
            let mut has_zero = false;
            for &(lo, hi) in &dims {
                let ext = (i128::from(hi) - i128::from(lo) + 1).max(0);
                if ext == 0 {
                    has_zero = true;
                } else {
                    prod_opt = prod_opt.and_then(|p| p.checked_mul(ext));
                }
            }
            let prod = if has_zero { 0 } else { prod_opt? };
            if usize::try_from(prod).ok()? != count {
                return None;
            }
            let min_elem_bytes: u128 = match elem_base {
                BaseType::Integer(k) | BaseType::Real(k) | BaseType::Logical(k) => {
                    u128::from(k.max(1))
                }
                BaseType::Complex(k) => u128::from(k.max(1)) * 2,
                BaseType::Character(CharLen::Const(n)) => (n as u128).max(1),
                _ => 1,
            };
            if (count as u128).saturating_mul(min_elem_bytes)
                > u128::from(crate::fortran::sema::MAX_STATIC_OBJECT_BYTES)
            {
                return None;
            }
            let mut elems = Vec::with_capacity(count.min(1024));
            for _ in 0..count {
                let el = decode_const_from(sp, depth + 1, mem_bytes)?;
                let elem_ok = match (elem_base, &el) {
                    (BaseType::Integer(k), ConstVal::Int(_, ek)) => *ek == k,
                    (BaseType::Real(k), ConstVal::Real(_, ek)) => *ek == k,
                    (BaseType::Complex(k), ConstVal::Complex(_, _, ek)) => *ek == k,
                    (BaseType::Logical(k), ConstVal::Logical(_, ek)) => *ek == k,
                    (BaseType::Character(CharLen::Const(w)), ConstVal::Char(b)) => b.len() == w,
                    (BaseType::CPtr, ConstVal::Null) => true,
                    (BaseType::Derived(id), ConstVal::Struct { id: eid, .. }) => *eid == id,
                    _ => false,
                };
                if !elem_ok {
                    return None;
                }
                elems.push(el);
            }
            Some(ConstVal::Array {
                elem_base,
                dims,
                elems,
            })
        }
        "U" => {
            let id = DerivedId(sp.next()?.parse().ok()?);
            let count: usize = sp.next()?.parse().ok()?;
            if count > MAX_CONST_ELEMS {
                return None;
            }
            let mut fields = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                fields.push(decode_const_from(sp, depth + 1, mem_bytes)?);
            }
            Some(ConstVal::Struct { id, fields })
        }
        "N" => Some(ConstVal::Null),
        _ => None,
    }
}

pub(super) fn encode_dim_specs(dims: &[DimSpec]) -> Option<String> {
    if dims.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (i, d) in dims.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match d {
            DimSpec::Explicit { lower, upper } => {
                if let Some(lo) = lower {
                    out.push_str(&encode_ast_expr(lo, 0)?);
                    out.push(':');
                }
                out.push_str(&encode_ast_expr(upper, 0)?);
            }
            DimSpec::AssumedSize { lower } => {
                if let Some(lo) = lower {
                    out.push_str(&encode_ast_expr(lo, 0)?);
                    out.push(':');
                }
                out.push('*');
            }
            DimSpec::Deferred { lower } => {
                if let Some(lo) = lower {
                    out.push_str(&encode_ast_expr(lo, 0)?);
                }
                out.push(':');
            }
            DimSpec::AssumedRank => out.push_str(".."),
        }
    }
    Some(out)
}

fn lex_wrapped_spec_tokens(s: &str) -> Option<Vec<Token>> {
    if s.contains(['\n', '\r']) {
        return None;
    }
    let wrapped = format!("({s})");
    let mut stmts = lex(&wrapped, SourceForm::Free).ok()?;
    if stmts.len() != 1 || stmts[0].label.is_some() {
        return None;
    }
    let toks = core::mem::take(&mut stmts[0].tokens);
    let first = toks.first()?;
    let last = toks.last()?;
    if toks.len() < 2
        || !matches!(first.kind, TokenKind::LParen)
        || !matches!(last.kind, TokenKind::RParen)
        || first.span.start != 0
        || last.span.end as usize != wrapped.len()
    {
        return None;
    }
    Some(toks[1..toks.len() - 1].to_vec())
}

pub(super) fn decode_dim_specs(s: &str) -> Option<Vec<DimSpec>> {
    let toks = lex_wrapped_spec_tokens(s.trim())?;
    let mut c = StmtCursor::new(&toks, Span::DUMMY);
    let dims = parse_dim_spec_list(&mut c).ok()?;
    c.expect_eof().ok()?;
    Some(dims)
}

pub(super) fn encode_char_len_spec(cl: &CharLenSpec) -> Option<String> {
    match cl {
        CharLenSpec::Assumed => Some(String::from("*")),
        CharLenSpec::Deferred => Some(String::from(":")),
        CharLenSpec::Expr(e) => encode_ast_expr(e, 0),
    }
}

pub(super) fn decode_char_len_spec(s: &str) -> Option<CharLenSpec> {
    let trimmed = s.trim();
    if trimmed == "*" {
        return Some(CharLenSpec::Assumed);
    }
    if trimmed == ":" {
        return Some(CharLenSpec::Deferred);
    }
    let toks = lex_wrapped_spec_tokens(trimmed)?;
    let mut c = StmtCursor::new(&toks, Span::DUMMY);
    let expr = parse_expr(&mut c).ok()?;
    c.expect_eof().ok()?;
    Some(CharLenSpec::Expr(Box::new(expr)))
}

fn push_kind_suffix(out: &mut String, kind: &Option<KindSpec>) {
    if let Some(k) = kind {
        match k {
            KindSpec::Int(n) => out.push_str(&format!("_{n}")),
            KindSpec::Name(name) => out.push_str(&format!("_{name}")),
        }
    }
}

fn encode_ast_expr(e: &Expr, depth: usize) -> Option<String> {
    if depth > MAX_CONST_DEPTH {
        return None;
    }
    match &e.kind {
        ExprKind::IntLit { value, kind } => {
            let mut s = format!("{value}");
            push_kind_suffix(&mut s, kind);
            Some(s)
        }
        ExprKind::RealLit {
            text,
            is_double,
            kind,
        } => {
            if text.contains('\n') || text.contains('\r') {
                return None;
            }
            let mut s = if *is_double {
                if text.contains(['e', 'E']) {
                    text.replace(['e', 'E'], "d")
                } else {
                    format!("{text}d0")
                }
            } else {
                text.clone()
            };
            push_kind_suffix(&mut s, kind);
            Some(s)
        }
        ExprKind::LogicalLit { value, kind } => {
            let mut s = String::from(if *value { ".true." } else { ".false." });
            push_kind_suffix(&mut s, kind);
            Some(s)
        }
        ExprKind::StringLit { value, .. } => {
            if value.contains('\n') || value.contains('\r') {
                return None;
            }
            let escaped = value.replace('\'', "''");
            Some(format!("'{escaped}'"))
        }
        ExprKind::Var(name) => Some(name.clone()),
        ExprKind::Paren(inner) => Some(format!("({})", encode_ast_expr(inner, depth + 1)?)),
        ExprKind::Member { base, field } => {
            Some(format!("{}%{field}", encode_ast_expr(base, depth + 1)?))
        }
        ExprKind::Unary { op, expr } => {
            let inner = encode_ast_expr(expr, depth + 1)?;
            match op {
                UnaryOp::Plus => Some(format!("(+{inner})")),
                UnaryOp::Minus => Some(format!("(-{inner})")),
                UnaryOp::Not => Some(format!("(.not. {inner})")),
                UnaryOp::Defined(s) => Some(format!("(.{s}. {inner})")),
            }
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let ls = encode_ast_expr(lhs, depth + 1)?;
            let rs = encode_ast_expr(rhs, depth + 1)?;
            match op {
                BinaryOp::Defined(s) => Some(format!("({ls} .{s}. {rs})")),
                _ => {
                    let op_s = match op {
                        BinaryOp::Power => "**",
                        BinaryOp::Mul => "*",
                        BinaryOp::Div => "/",
                        BinaryOp::Add => "+",
                        BinaryOp::Sub => "-",
                        BinaryOp::Concat => "//",
                        BinaryOp::Eq => "==",
                        BinaryOp::Ne => "/=",
                        BinaryOp::Lt => "<",
                        BinaryOp::Le => "<=",
                        BinaryOp::Gt => ">",
                        BinaryOp::Ge => ">=",
                        BinaryOp::And => ".and.",
                        BinaryOp::Or => ".or.",
                        BinaryOp::Eqv => ".eqv.",
                        BinaryOp::Neqv => ".neqv.",
                        BinaryOp::Defined(_) => unreachable!(),
                    };
                    Some(format!("({ls} {op_s} {rs})"))
                }
            }
        }
        ExprKind::CallOrIndex { base, args } => {
            let mut out = format!("{}(", encode_ast_expr(base, depth + 1)?);
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match a {
                    CallArg::Value { keyword, expr } => {
                        if let Some(kw) = keyword {
                            out.push_str(kw);
                            out.push('=');
                        }
                        out.push_str(&encode_ast_expr(expr, depth + 1)?);
                    }
                    CallArg::Triplet { start, end, stride } => {
                        if let Some(s) = start {
                            out.push_str(&encode_ast_expr(s, depth + 1)?);
                        }
                        out.push(':');
                        if let Some(en) = end {
                            out.push_str(&encode_ast_expr(en, depth + 1)?);
                        }
                        if let Some(st) = stride {
                            out.push(':');
                            out.push_str(&encode_ast_expr(st, depth + 1)?);
                        }
                    }
                    CallArg::AltReturn(_) => return None,
                }
            }
            out.push(')');
            Some(out)
        }
        ExprKind::Substring { base, start, end } => {
            let mut out = format!("{}(", encode_ast_expr(base, depth + 1)?);
            if let Some(s) = start {
                out.push_str(&encode_ast_expr(s, depth + 1)?);
            }
            out.push(':');
            if let Some(en) = end {
                out.push_str(&encode_ast_expr(en, depth + 1)?);
            }
            out.push(')');
            Some(out)
        }
        ExprKind::BozLit { radix, digits } => {
            if digits.contains(['\n', '\r', '\'']) {
                return None;
            }
            let pfx = match *radix {
                2 => 'b',
                8 => 'o',
                16 => 'z',
                _ => return None,
            };
            Some(format!("{pfx}'{digits}'"))
        }
        ExprKind::ComplexLit { re, im } => Some(format!(
            "({},{})",
            encode_ast_expr(re, depth + 1)?,
            encode_ast_expr(im, depth + 1)?
        )),
        ExprKind::ArrayCtor { type_spec, items } => {
            let mut out = String::from("[");
            if let Some(ts) = type_spec {
                out.push_str(&encode_type_spec(ts, depth + 1)?);
                out.push_str("::");
            }
            out.push_str(&encode_ac_items(items, depth + 1)?);
            out.push(']');
            Some(out)
        }
    }
}

fn encode_type_spec(ts: &TypeSpec, depth: usize) -> Option<String> {
    if depth > MAX_CONST_DEPTH {
        return None;
    }
    match ts {
        TypeSpec::Integer { kind: None } => Some(String::from("integer")),
        TypeSpec::Integer { kind: Some(k) } => {
            Some(format!("integer(kind={})", encode_ast_expr(k, depth + 1)?))
        }
        TypeSpec::Real { kind: None } => Some(String::from("real")),
        TypeSpec::Real { kind: Some(k) } => {
            Some(format!("real(kind={})", encode_ast_expr(k, depth + 1)?))
        }
        TypeSpec::DoublePrecision => Some(String::from("double precision")),
        TypeSpec::Complex { kind: None, .. } => Some(String::from("complex")),
        TypeSpec::Complex {
            kind: Some(k),
            is_byte_star,
        } => {
            let ks = encode_ast_expr(k, depth + 1)?;
            if *is_byte_star {
                Some(format!("complex(kind=({ks})/2)"))
            } else {
                Some(format!("complex(kind={ks})"))
            }
        }
        TypeSpec::DoubleComplex => Some(String::from("double complex")),
        TypeSpec::Logical { kind: None } => Some(String::from("logical")),
        TypeSpec::Logical { kind: Some(k) } => {
            Some(format!("logical(kind={})", encode_ast_expr(k, depth + 1)?))
        }
        TypeSpec::Character { len, kind } => {
            if len.is_none() && kind.is_none() {
                return Some(String::from("character"));
            }
            let mut parts = Vec::new();
            if let Some(cl) = len {
                let ls = match cl {
                    CharLenSpec::Assumed => String::from("*"),
                    CharLenSpec::Deferred => String::from(":"),
                    CharLenSpec::Expr(e) => encode_ast_expr(e, depth + 1)?,
                };
                parts.push(format!("len={ls}"));
            }
            if let Some(k) = kind {
                parts.push(format!("kind={}", encode_ast_expr(k, depth + 1)?));
            }
            Some(format!("character({})", parts.join(",")))
        }
        TypeSpec::Derived(name) => {
            if name.contains(['\n', '\r']) {
                return None;
            }
            Some(format!("type({name})"))
        }
    }
}

fn encode_ac_items(items: &[ArrayCtorItem], depth: usize) -> Option<String> {
    if depth > MAX_CONST_DEPTH {
        return None;
    }
    let mut out = String::new();
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        match it {
            ArrayCtorItem::Expr(e) => out.push_str(&encode_ast_expr(e, depth + 1)?),
            ArrayCtorItem::ImpliedDo {
                items: inner,
                var,
                start,
                end,
                step,
            } => {
                if var.contains(['\n', '\r']) {
                    return None;
                }
                let inner_s = encode_ac_items(inner, depth + 1)?;
                let ss = encode_ast_expr(start, depth + 1)?;
                let es = encode_ast_expr(end, depth + 1)?;
                out.push('(');
                out.push_str(&inner_s);
                out.push(',');
                out.push_str(var);
                out.push('=');
                out.push_str(&ss);
                out.push(',');
                out.push_str(&es);
                if let Some(st) = step {
                    out.push(',');
                    out.push_str(&encode_ast_expr(st, depth + 1)?);
                }
                out.push(')');
            }
        }
    }
    Some(out)
}
