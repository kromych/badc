//! The return a function takes ahead of its frame (`ssa::early_exit`): the
//! test at the entry and the return it branches to, after the body, both
//! evaluated from the argument registers. Temporaries are x9..x15 less
//! the `-ffixed-` ones: caller-saved, and neither an argument nor the
//! indirect-result register, so the frame path finds every argument where
//! the caller left it.

use super::super::ssa::early_exit::{EarlyExit, EarlyStep, ShadowExpr, ShadowRet, ShadowTest};
use super::encode::{RegShift, enc_rrr_shifted};
use super::*;

#[derive(Default)]
pub(super) struct EarlySites {
    pub(super) to_exit: Vec<usize>,
    pub(super) to_frame: Vec<usize>,
}

const TEMPS: [u8; 7] = [9, 10, 11, 12, 13, 14, 15];

/// `e` as the shifted second source of `op`: the shifted-register base
/// word, the shift, the shifted value and the amount.
fn shifted_operand(
    op: BinOp,
    e: &ShadowExpr,
) -> Option<(&'static super::table::Form, RegShift, &ShadowExpr, u32)> {
    let ShadowExpr::Binop {
        op: shift,
        lhs,
        rhs,
    } = e
    else {
        return None;
    };
    let ShadowExpr::Imm(k @ 1..=63) = **rhs else {
        return None;
    };
    let (base, kind) = shifted_reg_form(op, *shift, false)?;
    Some((base, kind, lhs, k as u32))
}

pub(super) struct EarlyRelocs<'a> {
    pub(super) extern_data_names: &'a alloc::collections::BTreeMap<u32, alloc::string::String>,
    pub(super) data_fixups: &'a mut Vec<DataFixup>,
    pub(super) user_extern_data_refs: &'a mut Vec<super::UserExternDataRef>,
}

struct Shadow<'a, 'b> {
    code: &'a mut CodeBuf,
    next: usize,
    fixed: FixedRegs,
    relocs: Option<&'a mut EarlyRelocs<'b>>,
}

impl Shadow<'_, '_> {
    fn temp(&mut self) -> Option<Reg> {
        while let Some(&r) = TEMPS.get(self.next) {
            self.next += 1;
            if !self.fixed.has_gpr(r) {
                return Some(Reg(r));
            }
        }
        None
    }

    /// The register a node computed from `rn` writes: `dst` when given, else
    /// `rn` itself when it is a temporary, which holds one operand read once.
    fn result_of(&mut self, rn: Reg, dst: Option<Reg>) -> Option<Reg> {
        match dst {
            Some(rd) => Some(rd),
            None if TEMPS.contains(&rn.0) => Some(rn),
            None => self.temp(),
        }
    }

    /// `e`'s 64-bit value in a register of the evaluation's choosing.
    fn reg(&mut self, e: &ShadowExpr) -> Option<Reg> {
        self.eval(e, None)
    }

    /// `e`'s 64-bit value in `dst`, or in a register of the evaluation's
    /// choosing. Each node writes its register after reading its operands.
    fn eval(&mut self, e: &ShadowExpr, dst: Option<Reg>) -> Option<Reg> {
        let out = |sh: &mut Self| dst.or_else(|| sh.temp());
        Some(match e {
            ShadowExpr::Param { reg, kind } => {
                if dst.is_none() && !matches!(kind, LoadKind::I8 | LoadKind::I16 | LoadKind::I32) {
                    return Some(Reg(*reg));
                }
                let rd = out(self)?;
                emit_sign_extend(self.code, rd, Reg(*reg), *kind);
                rd
            }
            ShadowExpr::Imm(k) => {
                let rd = out(self)?;
                load_imm64(self.code, rd, *k as u64);
                rd
            }
            ShadowExpr::ImmData { val, offset } => {
                let rd = out(self)?;
                let instr_offset = self.code.len();
                emit_adrp_add(self.code, rd);
                if let Some(relocs) = &mut self.relocs {
                    if let Some(name) = relocs.extern_data_names.get(val) {
                        relocs.user_extern_data_refs.push(super::UserExternDataRef {
                            instr_offset,
                            symbol_name: name.clone(),
                            direct_pcrel: None,
                            import_slot: false,
                        });
                    } else {
                        relocs.data_fixups.push(DataFixup {
                            instr_offset,
                            data_offset: *offset as u64,
                            addend: 0,
                            part: AddrPart::Whole,
                        });
                    }
                }
                rd
            }
            ShadowExpr::Load {
                addr, disp, kind, ..
            } => {
                let op = super::mem::int_load_op(*kind)?;
                let base = self.reg(addr)?;
                let rd = self.result_of(base, dst)?;
                let disp = i64::from(*disp);
                if let Some(off) = op.offset(disp) {
                    emit(self.code, super::encode::enc_mem(op, rd.0, base, off));
                } else {
                    let t = self.temp()?;
                    super::mem::emit_mem(self.code, op, rd.0, base, disp, t);
                }
                rd
            }
            ShadowExpr::Neg(value) => {
                let rn = self.reg(value)?;
                let rd = self.result_of(rn, dst)?;
                emit(self.code, super::encode::enc_neg(rd, rn));
                rd
            }
            ShadowExpr::Extend { value, kind } => {
                let rn = self.reg(value)?;
                let rd = self.result_of(rn, dst)?;
                emit_sign_extend(self.code, rd, rn, *kind);
                rd
            }
            ShadowExpr::Binop { op, lhs, rhs } => {
                let commutes = matches!(op, BinOp::Add | BinOp::And | BinOp::Or | BinOp::Xor)
                    && !(lhs.has_load() && rhs.has_load());
                let (lhs, rhs) = match (shifted_operand(*op, lhs), shifted_operand(*op, rhs)) {
                    (Some(_), None) if commutes => (rhs, lhs),
                    _ => (lhs, rhs),
                };
                let rn = self.reg(lhs)?;
                let rd = self.result_of(rn, dst)?;
                if let Some((base, kind, x, k)) = shifted_operand(*op, rhs) {
                    let rm = self.reg(x)?;
                    emit(self.code, enc_rrr_shifted(base, rd, rn, rm, kind, k));
                    return Some(rd);
                }
                let word = match **rhs {
                    ShadowExpr::Imm(k) => binop_imm_peephole(*op, k, || false, rd, rn),
                    _ => None,
                };
                let word = match word {
                    Some(w) => w,
                    None => {
                        let rm = self.reg(rhs)?;
                        int_binop_word(*op, rd, rn, rm)?
                    }
                };
                emit(self.code, word);
                rd
            }
        })
    }

    /// A register whose low word is `e`'s: a 32-bit parameter's own, or a
    /// 32-bit `add` over low-word operands.
    fn low_word(&mut self, e: &ShadowExpr) -> Option<Reg> {
        match e {
            ShadowExpr::Param { reg, kind } if !matches!(kind, LoadKind::I8 | LoadKind::I16) => {
                Some(Reg(*reg))
            }
            ShadowExpr::Extend {
                value,
                kind: LoadKind::I32,
            } => self.low_word(value),
            ShadowExpr::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } if !matches!(**rhs, ShadowExpr::Imm(_)) => {
                let rn = self.low_word(lhs)?;
                let rm = self.low_word(rhs)?;
                let rd = self.result_of(rn, None)?;
                emit(self.code, super::encode::enc_add_reg(rd, rn, rm));
                Some(rd)
            }
            _ => self.reg(e),
        }
    }

    /// Set the flags for `lhs` against `rhs`, 32-bit when `narrow`.
    fn cmp(&mut self, lhs: &ShadowExpr, rhs: &ShadowExpr, narrow: bool) -> Option<()> {
        let rn = if narrow {
            self.low_word(lhs)?
        } else {
            self.reg(lhs)?
        };
        if let ShadowExpr::Imm(k) = *rhs
            && let Some(imm) = cmp_imm12(k)
        {
            let word = if narrow {
                super::encode::enc_subs_imm_w(Reg::XZR, rn, imm)
            } else {
                enc_subs_imm(Reg::XZR, rn, imm)
            };
            emit(self.code, word);
            return Some(());
        }
        let rm = if narrow {
            self.low_word(rhs)?
        } else {
            self.reg(rhs)?
        };
        let word = if narrow {
            super::encode::enc_cmp_reg_w(rn, rm)
        } else {
            enc_cmp_reg(rn, rm)
        };
        emit(self.code, word);
        Some(())
    }

    /// Emit one step of `exit.steps`, returning the offset of its branch word.
    fn step(&mut self, step: &EarlyStep, far: bool, predicted: bool) -> Option<usize> {
        self.next = 0;
        let inverted = far || predicted;
        let off = if far { 2 } else { 0 };
        let word = match &step.test {
            ShadowTest::Cmp {
                op,
                lhs,
                rhs,
                narrow,
            } => {
                self.cmp(lhs, rhs, *narrow)?;
                let holds = compare_cond(*op)?;
                let taken = if step.exit_when != inverted {
                    holds
                } else {
                    holds.flip()
                };
                enc_b_cond(taken, off)
            }
            ShadowTest::Value { value, low_word } => {
                let rt = if *low_word {
                    self.low_word(value)?
                } else {
                    self.reg(value)?
                };
                match (step.exit_when != inverted, low_word) {
                    (true, false) => enc_cbnz(rt, off),
                    (false, false) => enc_cbz(rt, off),
                    (true, true) => super::encode::enc_cbnz_w(rt, off),
                    (false, true) => super::encode::enc_cbz_w(rt, off),
                }
            }
        };
        emit(self.code, word);
        if far {
            emit(self.code, enc_b(0));
        }
        Some(self.code.len() - 4)
    }

    fn tests(&mut self, exit: &EarlyExit, far: bool) -> Option<EarlySites> {
        let mut sites = EarlySites::default();
        for step in &exit.steps {
            let step_far = far && step.to_exit && !exit.predicted;
            let site = self.step(step, step_far, exit.predicted)?;
            if exit.predicted || !step.to_exit {
                sites.to_frame.push(site);
            } else {
                sites.to_exit.push(site);
            }
        }
        Some(sites)
    }

    fn result(&mut self, ret: &ShadowRet) -> Option<()> {
        match ret {
            ShadowRet::Int(e) => {
                self.eval(e, Some(Reg(0)))?;
            }
            ShadowRet::FpImm(0) => {
                emit(self.code, super::encode::enc_movi_d_zero(0));
            }
            ShadowRet::FpImm(bits) => {
                let tmp = self.temp()?;
                load_imm64(self.code, tmp, *bits);
                emit(self.code, super::encode::enc_fmov_x_to_d(0, tmp));
            }
            ShadowRet::FpParam(r) => {
                if *r != 0 {
                    emit(self.code, super::encode::enc_fmov_d_d(0, *r));
                }
            }
        }
        Some(())
    }
}

/// The entry's test chain of `exit`, branching to the early return, through a
/// `B` when `far`, or past a predicted one. The branch offsets, or `None`,
/// with nothing emitted, where a test needs more temporaries than it has.
pub(super) fn emit_early_test(
    code: &mut CodeBuf,
    exit: &EarlyExit,
    far: bool,
    fixed: FixedRegs,
    mut relocs: Option<&mut EarlyRelocs<'_>>,
) -> Option<EarlySites> {
    let start = code.len();
    let marks = relocs
        .as_ref()
        .map(|r| (r.data_fixups.len(), r.user_extern_data_refs.len()));
    let sites = Shadow {
        code,
        next: 0,
        fixed,
        relocs: relocs.as_deref_mut(),
    }
    .tests(exit, far);
    if sites.is_none() {
        code.truncate(start);
        if let (Some(r), Some((df, ud))) = (relocs, marks) {
            r.data_fixups.truncate(df);
            r.user_extern_data_refs.truncate(ud);
        }
    }
    sites
}

/// The early return of `exit`: the returned value into x0 or d0, then `ret`.
/// `false`, with nothing emitted, where it needs more temporaries than it has.
pub(super) fn emit_early_return(
    code: &mut CodeBuf,
    exit: &EarlyExit,
    fixed: FixedRegs,
    mut relocs: Option<&mut EarlyRelocs<'_>>,
) -> bool {
    let start = code.len();
    let marks = relocs
        .as_ref()
        .map(|r| (r.data_fixups.len(), r.user_extern_data_refs.len()));
    let ok = {
        let mut sh = Shadow {
            code,
            next: 0,
            fixed,
            relocs: relocs.as_deref_mut(),
        };
        exit.ret.as_ref().is_none_or(|ret| sh.result(ret).is_some())
    };
    if !ok {
        code.truncate(start);
        if let (Some(r), Some((df, ud))) = (relocs, marks) {
            r.data_fixups.truncate(df);
            r.user_extern_data_refs.truncate(ud);
        }
        return false;
    }
    emit(code, enc_ret(Reg(30)));
    true
}

/// Point the test's branch at `site` to `target`; `false` when a
/// conditional branch does not reach. The branch's text reads the field.
pub(super) fn patch_early_branch(code: &mut [u8], site: usize, target: usize, far: bool) -> bool {
    let words = (target - site) / 4;
    let word = u32::from_le_bytes(code[site..site + 4].try_into().expect("a branch word"));
    let word = if far {
        word | (words as u32 & 0x03FF_FFFF)
    } else if words < 1 << 18 {
        word | ((words as u32) << 5)
    } else {
        return false;
    };
    code[site..site + 4].copy_from_slice(&word.to_le_bytes());
    true
}
