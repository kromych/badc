//! Type-checking and template lowering for Rust `core::arch::asm!`.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

use super::super::const_eval::ConstVal;
use super::BodyChecker;

enum RustOpTarget {
    Out {
        out_idx: usize,
        is_fp: bool,
        ty_size: u64,
        explicit_view: Option<char>,
    },
    In {
        in_idx: usize,
        is_fp: bool,
        ty_size: u64,
        explicit_view: Option<char>,
    },
    Const(i128),
    Sym(String),
    Label(usize),
}

impl<'a> BodyChecker<'a> {
    pub(super) fn check_inline_asm(
        &mut self,
        templates: &[String],
        operands: &[AsmOperandSpec],
        clobber_abis: &[String],
        options: &AsmOptions,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let target = self.sema.config.target;
        let is_aarch64 = target.is_aarch64();
        let format = target.binary_format();

        let mut out_ops: Vec<HirAsmOperand> = Vec::new();
        let mut in_ops: Vec<HirAsmOperand> = Vec::new();
        let mut labels: Vec<HirBlock> = Vec::new();
        let mut sym_fns: Vec<FnId> = Vec::new();
        let mut sym_globals: Vec<GlobalId> = Vec::new();
        let mut rust_targets: Vec<RustOpTarget> = Vec::with_capacity(operands.len());
        let mut named_map: BTreeMap<String, usize> = BTreeMap::new();

        for (rust_idx, op) in operands.iter().enumerate() {
            if let Some(name) = &op.name {
                named_map.insert(name.clone(), rust_idx);
            }
            match &op.kind {
                AsmOperandKind::In { reg, expr } => {
                    let (hreg, explicit_view) = parse_asm_reg(reg, is_aarch64, op.span)?;
                    let is_fp = is_fp_reg(hreg);
                    let hint =
                        if !is_fp && matches!(expr.kind, ExprKind::IntLit { suffix: None, .. }) {
                            Some(TY_USIZE)
                        } else {
                            None
                        };
                    let hexpr = self.check_expr(expr, hint)?;
                    let ty_size = self.sema.types.size_of(hexpr.ty);
                    let in_idx = in_ops.len();
                    in_ops.push(HirAsmOperand::In {
                        reg: hreg,
                        expr: hexpr,
                    });
                    rust_targets.push(RustOpTarget::In {
                        in_idx,
                        is_fp,
                        ty_size,
                        explicit_view,
                    });
                }
                AsmOperandKind::Out { reg, late, expr } => {
                    let (hreg, explicit_view) = parse_asm_reg(reg, is_aarch64, op.span)?;
                    let is_fp = is_fp_reg(hreg);
                    let (place, ty) = if let Some(e) = expr {
                        let pe = self.check_expr(e, None)?;
                        let t = pe.ty;
                        (Some(pe), t)
                    } else {
                        let t = if is_fp {
                            TY_U128
                        } else if matches!(explicit_view, Some('l' | 'h')) {
                            TY_U8
                        } else if explicit_view == Some('x') {
                            TY_U16
                        } else if explicit_view == Some('e') {
                            TY_U32
                        } else {
                            TY_U64
                        };
                        (None, t)
                    };
                    let ty_size = self.sema.types.size_of(ty);
                    let out_idx = out_ops.len();
                    out_ops.push(HirAsmOperand::Out {
                        reg: hreg,
                        late: *late,
                        place,
                        ty,
                    });
                    rust_targets.push(RustOpTarget::Out {
                        out_idx,
                        is_fp,
                        ty_size,
                        explicit_view,
                    });
                }
                AsmOperandKind::InOut {
                    reg,
                    late,
                    in_expr,
                    out_expr,
                    is_split,
                } => {
                    let (hreg, explicit_view) = parse_asm_reg(reg, is_aarch64, op.span)?;
                    let is_fp = is_fp_reg(hreg);
                    let in_hir = self.check_expr(in_expr, None)?;
                    let (out_place, ty) = if *is_split {
                        if let Some(oe) = out_expr {
                            let oh = self.check_expr(oe, Some(in_hir.ty))?;
                            let t = oh.ty;
                            (Some(oh), t)
                        } else {
                            let t = in_hir.ty;
                            (None, t)
                        }
                    } else {
                        let t = in_hir.ty;
                        (Some(in_hir.clone()), t)
                    };
                    let ty_size = self.sema.types.size_of(ty);
                    let out_idx = out_ops.len();
                    out_ops.push(HirAsmOperand::InOut {
                        reg: hreg,
                        late: *late,
                        in_expr: in_hir,
                        out_place,
                        ty,
                    });
                    rust_targets.push(RustOpTarget::Out {
                        out_idx,
                        is_fp,
                        ty_size,
                        explicit_view,
                    });
                }
                AsmOperandKind::Const(expr) => {
                    let (cval, _) =
                        self.sema
                            .eval_const_expr(expr, None, self.mod_id, self.self_ty)?;
                    let val: i128 = match cval {
                        ConstVal::Int(v) => v,
                        ConstVal::Bool(b) => i128::from(b),
                        ConstVal::Char(c) => i128::from(c),
                        _ => {
                            return Err(RustError::new(
                                Phase::Sema,
                                op.span,
                                "asm!: `const` operand must evaluate to an integer constant",
                            ));
                        }
                    };
                    rust_targets.push(RustOpTarget::Const(val));
                }
                AsmOperandKind::Sym { path, ty_args } => {
                    let sym_expr = self.check_path_expr(path, &[], ty_args, None, op.span)?;
                    let raw_name = match sym_expr.kind {
                        HirExprKind::FnRef(fid) => {
                            sym_fns.push(fid);
                            self.sema.fn_sigs[fid.0 as usize].link_name.clone()
                        }
                        HirExprKind::ExternFnRef(efid) => {
                            self.sema.extern_fns[efid.0 as usize].link_name.clone()
                        }
                        HirExprKind::Global(gid) => {
                            sym_globals.push(gid);
                            self.sema.globals[gid.0 as usize].link_name.clone()
                        }
                        _ => {
                            return Err(RustError::new(
                                Phase::Sema,
                                op.span,
                                format!(
                                    "asm!: `sym {}` must resolve to a function or static",
                                    path.join("::")
                                ),
                            ));
                        }
                    };
                    let spelled =
                        crate::c5::asm::asm_symbol_spelling(format, &raw_name).into_owned();
                    rust_targets.push(RustOpTarget::Sym(spelled));
                }
                AsmOperandKind::Label(blk) => {
                    let hblk = self.check_block(blk, Some(TY_UNIT))?;
                    let label_idx = labels.len();
                    labels.push(hblk);
                    rust_targets.push(RustOpTarget::Label(label_idx));
                }
            }
        }

        let n_outputs = out_ops.len();
        let mut hir_operands = out_ops;
        hir_operands.extend(in_ops);

        let is_basic = hir_operands.is_empty() && labels.is_empty();
        let raw_template = templates.join("\n");
        let translated = translate_rust_asm_template(
            &raw_template,
            &rust_targets,
            &named_map,
            n_outputs,
            is_aarch64,
            is_basic,
            options,
            span,
        )?;

        let mut clobber_regs = 0u32;
        let mut clobber_fp_regs = 0u32;
        for abi in clobber_abis {
            let (gpr, fpr) = abi_clobbers(abi, target, span)?;
            clobber_regs |= gpr;
            clobber_fp_regs |= fpr;
        }

        let ty = if options.noreturn { TY_NEVER } else { TY_UNIT };
        Ok(HirExpr {
            kind: HirExprKind::InlineAsm(Box::new(HirInlineAsm {
                template: translated,
                operands: hir_operands,
                labels,
                sym_fns,
                sym_globals,
                clobber_regs,
                clobber_fp_regs,
                clobber_memory: !options.nomem && !options.readonly,
                volatile: !options.pure_asm,
                noreturn: options.noreturn,
            })),
            ty,
            span,
        })
    }

    pub(super) fn check_naked_asm(
        &mut self,
        templates: &[String],
        operands: &[AsmOperandSpec],
        options: &AsmOptions,
        span: Span,
    ) -> Result<HirExpr, RustError> {
        let target = self.sema.config.target;
        let is_aarch64 = target.is_aarch64();
        let format = target.binary_format();

        let mut sym_fns: Vec<FnId> = Vec::new();
        let mut sym_globals: Vec<GlobalId> = Vec::new();
        let mut rust_targets: Vec<RustOpTarget> = Vec::with_capacity(operands.len());
        let mut named_map: BTreeMap<String, usize> = BTreeMap::new();

        for (rust_idx, op) in operands.iter().enumerate() {
            if let Some(name) = &op.name {
                named_map.insert(name.clone(), rust_idx);
            }
            match &op.kind {
                AsmOperandKind::Const(expr) => {
                    let (cval, _) =
                        self.sema
                            .eval_const_expr(expr, None, self.mod_id, self.self_ty)?;
                    let val: i128 = match cval {
                        ConstVal::Int(v) => v,
                        ConstVal::Bool(b) => i128::from(b),
                        ConstVal::Char(c) => i128::from(c),
                        _ => {
                            return Err(RustError::new(
                                Phase::Sema,
                                op.span,
                                "naked_asm!: `const` operand must evaluate to an integer constant",
                            ));
                        }
                    };
                    rust_targets.push(RustOpTarget::Const(val));
                }
                AsmOperandKind::Sym { path, ty_args } => {
                    let sym_expr = self.check_path_expr(path, &[], ty_args, None, op.span)?;
                    let raw_name = match sym_expr.kind {
                        HirExprKind::FnRef(fid) => {
                            sym_fns.push(fid);
                            self.sema.fn_sigs[fid.0 as usize].link_name.clone()
                        }
                        HirExprKind::ExternFnRef(efid) => {
                            self.sema.extern_fns[efid.0 as usize].link_name.clone()
                        }
                        HirExprKind::Global(gid) => {
                            sym_globals.push(gid);
                            self.sema.globals[gid.0 as usize].link_name.clone()
                        }
                        _ => {
                            return Err(RustError::new(
                                Phase::Sema,
                                op.span,
                                format!(
                                    "naked_asm!: `sym {}` must resolve to a function or static",
                                    path.join("::")
                                ),
                            ));
                        }
                    };
                    let spelled =
                        crate::c5::asm::asm_symbol_spelling(format, &raw_name).into_owned();
                    rust_targets.push(RustOpTarget::Sym(spelled));
                }
                _ => {
                    return Err(RustError::new(
                        Phase::Sema,
                        op.span,
                        "naked_asm!: only `const` and `sym` operands are allowed",
                    ));
                }
            }
        }

        let raw_template = templates.join("\n");
        let translated = translate_rust_asm_template(
            &raw_template,
            &rust_targets,
            &named_map,
            0,
            is_aarch64,
            true,
            options,
            span,
        )?;
        Ok(HirExpr {
            kind: HirExprKind::NakedAsm(Box::new(HirNakedAsm {
                template: translated,
                sym_fns,
                sym_globals,
            })),
            ty: TY_NEVER,
            span,
        })
    }
}

impl super::super::Sema {
    pub(crate) fn lower_global_asms(&mut self) {
        let pending = core::mem::take(&mut self.pending_global_asms);
        for item in pending {
            let fpath = self.files[item.file.0 as usize].path.clone();
            let mut bc = BodyChecker::new_minimal(self, item.mod_id, item.file);
            match bc.check_naked_asm(&item.templates, &item.operands, &item.options, item.span) {
                Ok(HirExpr {
                    kind: HirExprKind::NakedAsm(na),
                    ..
                }) => {
                    let HirNakedAsm {
                        template,
                        sym_fns,
                        sym_globals,
                    } = *na;
                    self.file_asm.push(HirGlobalAsm {
                        template,
                        sym_fns,
                        sym_globals,
                    });
                }
                Ok(_) => {}
                Err(mut e) => {
                    if e.file.is_none() {
                        e.file = Some(fpath);
                    }
                    self.errors.push(e);
                }
            }
        }
    }
}

fn is_fp_reg(r: HirAsmReg) -> bool {
    matches!(
        r,
        HirAsmReg::Fp | HirAsmReg::FpLimit(_) | HirAsmReg::FixedFp(_)
    )
}

fn parse_asm_reg(
    reg: &str,
    is_aarch64: bool,
    span: Span,
) -> Result<(HirAsmReg, Option<char>), RustError> {
    if is_aarch64 {
        match reg {
            "reg" => return Ok((HirAsmReg::Reg, None)),
            "vreg" => return Ok((HirAsmReg::Fp, None)),
            "vreg_low16" => return Ok((HirAsmReg::FpLimit(16), None)),
            "fp" => return Ok((HirAsmReg::FixedGp(29), Some('x'))),
            "lr" => return Ok((HirAsmReg::FixedGp(30), Some('x'))),
            _ => {}
        }
        if let Some(rest) = reg.strip_prefix('x')
            && let Ok(n) = rest.parse::<u8>()
            && n <= 30
        {
            return Ok((HirAsmReg::FixedGp(n), Some('x')));
        }
        if let Some(rest) = reg.strip_prefix('w')
            && let Ok(n) = rest.parse::<u8>()
            && n <= 30
        {
            return Ok((HirAsmReg::FixedGp(n), Some('w')));
        }
        for (pfx, view) in [
            ('v', 'v'),
            ('q', 'q'),
            ('d', 'd'),
            ('s', 's'),
            ('h', 'h'),
            ('b', 'b'),
        ] {
            if let Some(rest) = reg.strip_prefix(pfx)
                && let Ok(n) = rest.parse::<u8>()
                && n <= 31
            {
                return Ok((HirAsmReg::FixedFp(n), Some(view)));
            }
        }
    } else {
        match reg {
            "reg" | "reg_abcd" => return Ok((HirAsmReg::Reg, None)),
            "reg_byte" => return Ok((HirAsmReg::Reg, Some('l'))),
            "xmm_reg" | "ymm_reg" | "zmm_reg" | "vreg" => return Ok((HirAsmReg::Fp, None)),
            "rax" => return Ok((HirAsmReg::FixedGp(0), Some('r'))),
            "eax" => return Ok((HirAsmReg::FixedGp(0), Some('e'))),
            "ax" => return Ok((HirAsmReg::FixedGp(0), Some('x'))),
            "al" => return Ok((HirAsmReg::FixedGp(0), Some('l'))),
            "ah" => return Ok((HirAsmReg::FixedGp(0), Some('h'))),
            "rcx" => return Ok((HirAsmReg::FixedGp(1), Some('r'))),
            "ecx" => return Ok((HirAsmReg::FixedGp(1), Some('e'))),
            "cx" => return Ok((HirAsmReg::FixedGp(1), Some('x'))),
            "cl" => return Ok((HirAsmReg::FixedGp(1), Some('l'))),
            "ch" => return Ok((HirAsmReg::FixedGp(1), Some('h'))),
            "rdx" => return Ok((HirAsmReg::FixedGp(2), Some('r'))),
            "edx" => return Ok((HirAsmReg::FixedGp(2), Some('e'))),
            "dx" => return Ok((HirAsmReg::FixedGp(2), Some('x'))),
            "dl" => return Ok((HirAsmReg::FixedGp(2), Some('l'))),
            "dh" => return Ok((HirAsmReg::FixedGp(2), Some('h'))),
            "rbx" => return Ok((HirAsmReg::FixedGp(3), Some('r'))),
            "ebx" => return Ok((HirAsmReg::FixedGp(3), Some('e'))),
            "bx" => return Ok((HirAsmReg::FixedGp(3), Some('x'))),
            "bl" => return Ok((HirAsmReg::FixedGp(3), Some('l'))),
            "bh" => return Ok((HirAsmReg::FixedGp(3), Some('h'))),
            "rsp" => return Ok((HirAsmReg::FixedGp(4), Some('r'))),
            "esp" => return Ok((HirAsmReg::FixedGp(4), Some('e'))),
            "sp" => return Ok((HirAsmReg::FixedGp(4), Some('x'))),
            "spl" => return Ok((HirAsmReg::FixedGp(4), Some('l'))),
            "rbp" => return Ok((HirAsmReg::FixedGp(5), Some('r'))),
            "ebp" => return Ok((HirAsmReg::FixedGp(5), Some('e'))),
            "bp" => return Ok((HirAsmReg::FixedGp(5), Some('x'))),
            "bpl" => return Ok((HirAsmReg::FixedGp(5), Some('l'))),
            "rsi" => return Ok((HirAsmReg::FixedGp(6), Some('r'))),
            "esi" => return Ok((HirAsmReg::FixedGp(6), Some('e'))),
            "si" => return Ok((HirAsmReg::FixedGp(6), Some('x'))),
            "sil" => return Ok((HirAsmReg::FixedGp(6), Some('l'))),
            "rdi" => return Ok((HirAsmReg::FixedGp(7), Some('r'))),
            "edi" => return Ok((HirAsmReg::FixedGp(7), Some('e'))),
            "di" => return Ok((HirAsmReg::FixedGp(7), Some('x'))),
            "dil" => return Ok((HirAsmReg::FixedGp(7), Some('l'))),
            _ => {}
        }
        if let Some(rest) = reg.strip_prefix('r') {
            let (digits, view) = if let Some(d) = rest.strip_suffix('d') {
                (d, 'e')
            } else if let Some(d) = rest.strip_suffix('w') {
                (d, 'x')
            } else if let Some(d) = rest.strip_suffix('b') {
                (d, 'l')
            } else {
                (rest, 'r')
            };
            if let Ok(n) = digits.parse::<u8>()
                && (8..=15).contains(&n)
            {
                return Ok((HirAsmReg::FixedGp(n), Some(view)));
            }
        }
        for (pfx, view) in [("xmm", 'x'), ("ymm", 'y'), ("zmm", 'z')] {
            if let Some(rest) = reg.strip_prefix(pfx)
                && let Ok(n) = rest.parse::<u8>()
                && n <= 31
            {
                return Ok((HirAsmReg::FixedFp(n), Some(view)));
            }
        }
    }
    Err(RustError::new(
        Phase::Sema,
        span,
        format!("asm!: unsupported register class or register `{reg}`"),
    ))
}

fn abi_clobbers(
    abi: &str,
    target: crate::c5::codegen::Target,
    span: Span,
) -> Result<(u32, u32), RustError> {
    if target.is_aarch64() {
        match abi {
            "C" | "C-unwind" | "aapcs" | "system" | "system-unwind" => {
                // Caller-saved GPRs x0..=x17 + lr(x30); leave x18 alone on Darwin.
                let gpr = if target.binary_format() == crate::c5::codegen::BinaryFormat::MachO {
                    0x4003_FFFF
                } else {
                    0x4007_FFFF
                };
                // Conservatively clobber v0..=v7 and v16..=v31 (plus high halves of v8..v15).
                let fpr = 0xFFFF_FFFF;
                Ok((gpr, fpr))
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                format!("asm!: unsupported clobber_abi `{abi}` for aarch64"),
            )),
        }
    } else {
        match abi {
            "C" | "C-unwind" | "sysv64" | "sysv64-unwind" | "system" | "system-unwind" => {
                // rax(0), rcx(1), rdx(2), rsi(6), rdi(7), r8..=r11(8..=11)
                let gpr = (1 << 0)
                    | (1 << 1)
                    | (1 << 2)
                    | (1 << 6)
                    | (1 << 7)
                    | (1 << 8)
                    | (1 << 9)
                    | (1 << 10)
                    | (1 << 11);
                let fpr = 0xFFFF;
                Ok((gpr, fpr))
            }
            "win64" | "win64-unwind" => {
                let gpr =
                    (1 << 0) | (1 << 1) | (1 << 2) | (1 << 8) | (1 << 9) | (1 << 10) | (1 << 11);
                let fpr = 0x003F;
                Ok((gpr, fpr))
            }
            _ => Err(RustError::new(
                Phase::Sema,
                span,
                format!("asm!: unsupported clobber_abi `{abi}` for x86_64"),
            )),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn translate_rust_asm_template(
    raw: &str,
    rust_targets: &[RustOpTarget],
    named_map: &BTreeMap<String, usize>,
    n_outputs: usize,
    is_aarch64: bool,
    is_basic: bool,
    options: &AsmOptions,
    span: Span,
) -> Result<String, RustError> {
    let mut out = String::with_capacity(raw.len() + 32);
    if !is_aarch64 && !options.att_syntax && !raw.trim().is_empty() {
        out.push_str(".intel_syntax noprefix\n");
    }
    if options.raw {
        if is_basic {
            out.push_str(raw);
        } else {
            for ch in raw.chars() {
                if ch == '%' {
                    out.push_str("%%");
                } else {
                    out.push(ch);
                }
            }
        }
        return Ok(out);
    }

    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut next_pos = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if is_basic {
                    out.push('%');
                } else {
                    out.push_str("%%");
                }
                i += 1;
            }
            b'{' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'{' {
                    out.push('{');
                    i += 2;
                    continue;
                }
                let start = i + 1;
                let mut end = start;
                while end < bytes.len() && bytes[end] != b'}' {
                    end += 1;
                }
                if end >= bytes.len() {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "asm!: unclosed `{` in template",
                    ));
                }
                let spec = &raw[start..end];
                let next_is_dot = bytes.get(end + 1) == Some(&b'.');
                let (arg_ref, modifier) = match spec.split_once(':') {
                    Some((a, m)) => (a.trim(), Some(m.trim())),
                    None => (spec.trim(), None),
                };
                let rust_idx = if arg_ref.is_empty() {
                    let idx = next_pos;
                    next_pos += 1;
                    idx
                } else if arg_ref.bytes().all(|b| b.is_ascii_digit()) {
                    arg_ref.parse::<usize>().map_err(|_| {
                        RustError::new(
                            Phase::Sema,
                            span,
                            format!("asm!: invalid operand index `{arg_ref}`"),
                        )
                    })?
                } else if let Some(&idx) = named_map.get(arg_ref) {
                    idx
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("asm!: unknown operand `{arg_ref}`"),
                    ));
                };
                let Some(target_op) = rust_targets.get(rust_idx) else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        format!("asm!: operand index `{rust_idx}` out of bounds"),
                    ));
                };
                match target_op {
                    RustOpTarget::Const(v) => {
                        out.push_str(&v.to_string());
                    }
                    RustOpTarget::Sym(s) => {
                        out.push_str(s);
                    }
                    RustOpTarget::Label(k) => {
                        out.push_str(&format!("%l{k}"));
                    }
                    RustOpTarget::Out {
                        out_idx: c5_idx,
                        is_fp,
                        ty_size,
                        explicit_view,
                    } => {
                        format_machine_ref(
                            &mut out,
                            *c5_idx,
                            *is_fp,
                            *ty_size,
                            *explicit_view,
                            modifier,
                            next_is_dot,
                            is_aarch64,
                        );
                    }
                    RustOpTarget::In {
                        in_idx,
                        is_fp,
                        ty_size,
                        explicit_view,
                    } => {
                        let c5_idx = n_outputs + *in_idx;
                        format_machine_ref(
                            &mut out,
                            c5_idx,
                            *is_fp,
                            *ty_size,
                            *explicit_view,
                            modifier,
                            next_is_dot,
                            is_aarch64,
                        );
                    }
                }
                i = end + 1;
            }
            b'}' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'}' {
                    out.push('}');
                    i += 2;
                } else {
                    return Err(RustError::new(
                        Phase::Sema,
                        span,
                        "asm!: unmatched `}` in template",
                    ));
                }
            }
            _ => {
                let ch = raw[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn format_machine_ref(
    out: &mut String,
    c5_idx: usize,
    is_fp: bool,
    ty_size: u64,
    explicit_view: Option<char>,
    modifier: Option<&str>,
    next_is_dot: bool,
    is_aarch64: bool,
) {
    if is_aarch64 {
        if is_fp {
            match modifier {
                Some("q") => out.push_str(&format!("%q{c5_idx}")),
                Some("d") => out.push_str(&format!("%d{c5_idx}")),
                Some("s") => out.push_str(&format!("%s{c5_idx}")),
                Some("h") => out.push_str(&format!("%h{c5_idx}")),
                Some("b") => out.push_str(&format!("%b{c5_idx}")),
                Some("v") => out.push_str(&format!("%{c5_idx}")),
                _ => {
                    if next_is_dot {
                        out.push_str(&format!("%{c5_idx}"));
                    } else if let Some(v) = explicit_view {
                        match v {
                            'q' | 'd' | 's' | 'h' | 'b' => out.push_str(&format!("%{v}{c5_idx}")),
                            _ => out.push_str(&format!("%{c5_idx}")),
                        }
                    } else if ty_size == 4 {
                        out.push_str(&format!("%s{c5_idx}"));
                    } else if ty_size == 8 {
                        out.push_str(&format!("%d{c5_idx}"));
                    } else {
                        out.push_str(&format!("%q{c5_idx}"));
                    }
                }
            }
        } else {
            match modifier {
                Some("w") => out.push_str(&format!("%w{c5_idx}")),
                Some("x") => out.push_str(&format!("%x{c5_idx}")),
                _ => {
                    if explicit_view == Some('w') {
                        out.push_str(&format!("%w{c5_idx}"));
                    } else {
                        out.push_str(&format!("%{c5_idx}"));
                    }
                }
            }
        }
    } else if is_fp {
        out.push_str(&format!("%{c5_idx}"));
    } else {
        match modifier {
            Some("r" | "q") => out.push_str(&format!("%q{c5_idx}")),
            Some("e") => out.push_str(&format!("%k{c5_idx}")),
            Some("x") => out.push_str(&format!("%w{c5_idx}")),
            Some("l") => out.push_str(&format!("%b{c5_idx}")),
            Some("h") => out.push_str(&format!("%h{c5_idx}")),
            _ => match explicit_view {
                Some('e') => out.push_str(&format!("%k{c5_idx}")),
                Some('x') => out.push_str(&format!("%w{c5_idx}")),
                Some('l') => out.push_str(&format!("%b{c5_idx}")),
                Some('h') => out.push_str(&format!("%h{c5_idx}")),
                _ => out.push_str(&format!("%{c5_idx}")),
            },
        }
    }
}
