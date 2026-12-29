//! The functions of the library that are one instruction on vectors, or the vector with elements
//! that they get. Their attribute `rustc_intrinsic` says which, in one of three forms:
//!
//! - `pslldi128(a, IMM8:8)` is a row of the tables in `badc_codegen::simd`, whose names there have
//!   a prefix, with its operands: parameters of the function, and the immediate as a const
//!   parameter or as a number.
//! - `vpaddd {src}{{{k}}}, {a}, {b}` is a template of assembly. The type of a parameter gives the
//!   class of its register. The result is in `{r}` or, without that, in the first operand. `{&r}`
//!   is not in the register of another operand. `{a}` alone is the parameter as a value of the
//!   type of the result.
//! - `[e1, e0]`, `[a, 0]`, and `[a; 16]` are the elements of the result, in the order of memory.
//!
//! After the name of a const parameter comes what it can be: a number of bits, a range such as
//! `1..=8`, or one of the names in [`Constant::check`]. `{4 * N:0..=3}` is four times `N`.

use super::super::asm::Asm;
use super::super::registers::Class;
use super::super::typeck::ty::{Arg, Const};
use super::*;
use crate::badc_codegen::simd;

/// A const parameter in the attribute, with its value, and what multiplies it in the assembly.
struct Constant<'a> {
    name: &'a str,
    kind: &'a str,
    value: i128,
    factor: i128,
}

impl Constant<'_> {
    /// Why the value is not valid. The names stand for the checks of the reference.
    fn check(&self) -> Result<(), String> {
        let n = self.value;
        if let Some((low, high)) = self.kind.split_once("..=") {
            let is_valid = low.parse().is_ok_and(|low| n >= low);
            return match is_valid && high.parse().is_ok_and(|high| n <= high) {
                true => Ok(()),
                false => Err(alloc::format!("{} must be in {}", self.name, self.kind)),
            };
        }
        let is_valid = match self.kind {
            "mode" => matches!(n, 0..5),
            "rounding" => matches!(n, 4 | 8..=11),
            "sae" => matches!(n, 4 | 8),
            "wide_sae" => matches!(n, 4 | 8 | 12),
            "scale" => matches!(n, 1 | 2 | 4 | 8),
            "half" => matches!(n, 0..5 | 8..13),
            "count" => n >= 0,
            bits => bits.parse().is_ok_and(|bits: u32| n >> bits == 0),
        };
        match self.kind {
            _ if is_valid => Ok(()),
            "mode" | "rounding" | "sae" | "wide_sae" | "half" => Err("Invalid IMM value".into()),
            "scale" => Err("Invalid SCALE value".into()),
            bits => {
                let name = self.name;
                let bits = if bits == "count" { "8" } else { bits };
                let message = alloc::format!("{name} doesn't fit in {bits} bits (unsigned)");
                Err(message)
            }
        }
    }

    /// The operand in the assembly. The mode of rounding of the processor is the absence of one.
    fn text(&self) -> String {
        match (self.kind, self.value) {
            ("rounding" | "sae" | "wide_sae", 4) => String::new(),
            ("sae" | "wide_sae", _) => ", {sae}".into(),
            ("rounding", n) => {
                let mode = ["rn", "rd", "ru", "rz"][n as usize & 3];
                alloc::format!(", {{{mode}-sae}}")
            }
            // The conversion to half precision has its mode in the immediate.
            ("half", n @ 8..) => alloc::format!(", {{sae}}, {}", n & 7),
            ("half", n) => alloc::format!(", {n}"),
            // A count beyond the width is like any other one.
            ("count", n) => alloc::format!("{}", n.min(255)),
            (_, n) => alloc::format!("{}", n * self.factor),
        }
    }
}

/// The names that the attribute can use: the parameters with the names of their types, and the
/// const parameters with their values.
struct Names {
    params: Vec<(String, String)>,
    constants: Vec<(String, i128)>,
}

impl Names {
    fn constant<'a>(&self, operand: &'a str) -> Option<Constant<'a>> {
        let (name, kind) = operand.split_once(':')?;
        let (factor, name) = name.split_once(" * ").unwrap_or(("1", name));
        let found = self.constants.iter().find(|(n, _)| n == name)?;
        Some(Constant {
            name,
            kind,
            value: found.1,
            factor: factor.parse().ok()?,
        })
    }
}

/// The class of the registers for the operand `name` of the template, whose type has the name `ty`.
fn register_of(template: &str, name: &str, ty: &str, is_arm: bool) -> Class {
    let is_float = matches!(ty, "f32" | "f64");
    match ty {
        _ if is_arm && !is_float && !ty.ends_with("_t") => Class::Reg,
        // An instruction takes a lane of 16 bits from the first sixteen registers.
        _ if is_arm && template.contains(&alloc::format!("{{{name}:v}}.h[")) => Class::VregLow16,
        _ if is_arm => Class::Vreg,
        _ if ty.starts_with("__mmask") => Class::Kreg,
        _ if ty.starts_with("__m256") => Class::Ymm,
        _ if ty.starts_with("__m512") => Class::Zmm,
        _ if ty.starts_with("__m128") || is_float => Class::Xmm,
        _ => Class::Reg,
    }
}

impl Lowerer<'_> {
    fn names_of(&self, def: DefId, given: &Args) -> Names {
        let mut names = Names {
            params: Vec::new(),
            constants: Vec::new(),
        };
        let Some(decl) = self.sema.fn_decl(self.sema.def(def)) else {
            return names;
        };
        for param in decl.params.iter() {
            if let FnParam::Typed { pat, ty, .. } = param
                && let PatKind::Ident { name, .. } = &pat.kind
            {
                let ty = ty.as_ident().unwrap_or_default();
                names.params.push((name.clone(), ty.into()));
            }
        }
        for (param, arg) in decl.generics.iter().zip(given.iter()) {
            if let Arg::Const(Const::Value(n)) = arg {
                names.constants.push((param.name().into(), *n));
            }
        }
        names
    }

    fn checked(&mut self, constant: &Constant<'_>, span: Span) -> Res<()> {
        let result = constant.check();
        result.or_else(|why| self.err(span, alloc::format!("evaluation panicked: {why}")))
    }

    /// Puts the values into variables if their order matters, and returns the statements for that.
    fn settled(&mut self, values: &mut [HirExpr]) -> Vec<HirStmt> {
        let mut stmts = Vec::new();
        if values.iter().any(HirExpr::may_write) {
            for v in values {
                let id = self.temp("operand", v.ty, v.span);
                let value = core::mem::replace(v, local(id, v.ty, v.span));
                stmts.push(let_local(id, value));
            }
        }
        stmts
    }

    /// A call of `def`, which makes the vector with the elements that `text` lists.
    pub(super) fn elements(
        &mut self,
        def: DefId,
        text: &str,
        given: &Args,
        mut values: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let names = self.names_of(def, given);
        let stmts = self.settled(&mut values);
        let elem = values.first().map_or(TY_UNIT, |v| v.ty);
        let zero = match self.sema.types.get(elem) {
            TypeKind::Float(_) => HirExprKind::FloatLit(0.0),
            _ => HirExprKind::IntLit(0),
        };
        let value = |name: &str| {
            let at = names.params.iter().position(|(n, _)| n == name);
            let found = at.and_then(|i| values.get(i)).cloned();
            found.or_else(|| (name == "0").then(|| hir(zero.clone(), elem, span)))
        };
        let (kind, len) = match text.split_once("; ") {
            Some((name, len)) => {
                let len = len.parse().unwrap_or(0);
                let repeat = value(name).map(|value| HirExprKind::ArrayRepeat {
                    value: Box::new(value),
                    len,
                });
                (repeat, len)
            }
            None => {
                let list: Option<Vec<HirExpr>> = text.split(", ").map(value).collect();
                let len = list.as_ref().map_or(0, |list| list.len() as u64);
                (list.map(HirExprKind::ArrayInit), len)
            }
        };
        let Some(kind) = kind else {
            return self.err(span, alloc::format!("`{text}` are no elements"));
        };
        let array = hir(kind, self.sema.types.intern_array(elem, len), span);
        // Different constants are in memory.
        let constant = match &array.kind {
            HirExprKind::ArrayInit(_) => self.sema.promoted(&array, false),
            _ => None,
        };
        let array = Box::new(constant.unwrap_or(array));
        let vector = hir(HirExprKind::Transmute(array), ret, span);
        Ok(match stmts.is_empty() {
            true => vector,
            false => block(stmts, vector),
        })
    }

    /// A call of `def`, which is the instruction `row` with `operands`.
    pub(super) fn instruction(
        &mut self,
        def: DefId,
        (row, operands): (&str, &str),
        given: &Args,
        values: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let is_arm = self.sema.config.target.is_aarch64();
        let prefix = if is_arm { "neon" } else { "ia32" };
        let Some(op) = simd::lookup(&alloc::format!("__builtin_{prefix}_{row}")) else {
            return self.err(span, alloc::format!("there is no instruction `{row}`"));
        };
        let names = self.names_of(def, given);
        let (mut order, mut imm) = (Vec::new(), None);
        for operand in operands.split(", ") {
            if let Some(i) = names.params.iter().position(|(name, _)| name == operand) {
                order.push(i as u8);
            } else if let Some(constant) = names.constant(operand) {
                self.checked(&constant, span)?;
                imm = Some(constant.value as u8);
            } else if let Ok(n) = operand.parse() {
                imm = Some(n);
            } else {
                return self.err(span, alloc::format!("`{operand}` is no operand"));
            }
        }
        let simd = HirSimd {
            op,
            imm,
            args: values,
            order,
        };
        Ok(hir(HirExprKind::Simd(Box::new(simd)), ret, span))
    }

    /// A call of `def`, which is the assembly `template`.
    pub(super) fn assembly(
        &mut self,
        def: DefId,
        template: &str,
        given: &Args,
        mut values: Vec<HirExpr>,
        ret: TypeId,
        span: Span,
    ) -> Res<HirExpr> {
        let names = self.names_of(def, given);
        let is_arm = self.sema.config.target.is_aarch64();
        let alone = template.strip_prefix('{').and_then(|t| t.strip_suffix('}'));
        if let Some(i) = names.params.iter().position(|(n, _)| Some(&**n) == alone) {
            let value = Box::new(values.swap_remove(i));
            return Ok(hir(HirExprKind::Transmute(value), ret, span));
        }
        // The first operand that is a register, and whether it is one of its own.
        let mut first: Option<(&str, bool)> = None;
        let (mut pieces, mut code, mut rest) = (Vec::new(), String::new(), template);
        while let Some(at) = rest.find(['{', '}']) {
            code.push_str(&rest[..at]);
            let (brace, after) = rest[at..].split_at(1);
            if let Some(after) = after.strip_prefix(brace) {
                code.push_str(brace);
                rest = after;
                continue;
            }
            let Some((operand, after)) = after.split_once('}') else {
                break;
            };
            rest = after;
            if let Some(constant) = names.constant(operand) {
                self.checked(&constant, span)?;
                code.push_str(&constant.text());
                continue;
            }
            let register = operand.trim_start_matches('&');
            let (name, modifier) = register.split_once(':').unwrap_or((register, ""));
            first = first.or(Some((name, operand.starts_with('&'))));
            let index = match names.params.iter().position(|(n, _)| n == name) {
                Some(index) => index,
                None if name == "r" => names.params.len(),
                None => return self.err(span, alloc::format!("`{name}` is no operand")),
            };
            pieces.push(AsmPiece::Text(core::mem::take(&mut code)));
            pieces.push(AsmPiece::Operand {
                index,
                modifier: modifier.chars().next(),
                span,
            });
        }
        code.push_str(rest);
        pieces.push(AsmPiece::Text(code));
        let (first, is_own) = first.unwrap_or(("", false));

        let mut stmts = self.settled(&mut values);
        let result = (ret != TY_UNIT).then(|| self.temp("asm_out", ret, span));
        stmts.extend(result.map(|id| HirStmt::Let {
            pat: Box::new(binding(id, false, ret, span)),
            init: None,
            span,
        }));
        let place = result.map(|id| local(id, ret, span));
        let is_pointer = |v: &HirExpr| self.sema.types.deref_inner(v.ty).is_some();
        let in_memory = values.iter().any(is_pointer);
        let mut asm = Asm::new(self.sema.config.target, core::iter::empty());
        for ((name, ty), value) in names.params.iter().zip(values) {
            let bytes = self.sema.types.size_of(value.ty);
            let reg = asm.any(register_of(template, name, ty, is_arm), bytes, span)?;
            match place.clone().filter(|_| name == first) {
                Some(place) => {
                    asm.in_out(reg, !is_own, value, Some(place));
                }
                None => asm.input(reg, value),
            }
        }
        let is_tied = names.params.iter().any(|(name, _)| name == first);
        if place.is_some() && !is_tied {
            let decl = self.sema.fn_decl(self.sema.def(def));
            let ty = decl.and_then(|d| d.ret.as_ref()?.as_ident());
            let class = register_of(template, "r", ty.unwrap_or_default(), is_arm);
            let reg = asm.any(class, self.sema.types.size_of(ret), span)?;
            asm.output(reg, !is_own, place.clone());
        }
        let options = AsmOptions {
            pure_asm: place.is_some(),
            nomem: !in_memory,
            readonly: place.is_some(),
            preserves_flags: true,
            nostack: true,
            ..AsmOptions::default()
        };
        let asm = asm.inline(&pieces, &[], &options, span)?;
        let asm = hir(HirExprKind::InlineAsm(Box::new(asm)), TY_UNIT, span);
        let Some(place) = place else {
            stmts.push(stmt(asm));
            return Ok(block(stmts, unit(span)));
        };
        stmts.push(stmt(asm));
        Ok(block(stmts, place))
    }
}
