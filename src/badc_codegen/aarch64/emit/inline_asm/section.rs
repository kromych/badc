//! Encode assembly sections and resolve their symbols, relocations, and literal pools.

use super::*;
use crate::badc_codegen::aarch64::{Reg, asm, encode, table};

/// Encode instruction lines in an executable file-scope inline-asm section
/// (`.pushsection .text,"ax"`) to machine bytes. A file-scope block has no
/// operands, so every instruction must be register-concrete.
pub(crate) fn encode_a64_file_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    format: crate::badc_codegen::target::BinaryFormat,
) -> Result<(), crate::badc_codegen::asm::AsmErrors> {
    use asm::AsmOpndA64;
    use table::Opnd;
    let conv = |o: &AsmOpndA64| -> Result<Opnd, alloc::string::String> {
        if let Some(opnd) = concrete_opnd(o) {
            return Ok(opnd);
        }
        Ok(match *o {
            AsmOpndA64::Mem { base, off, pre } => match base {
                asm::MemBase::Reg(b) => Opnd::Mem { base: b, off, pre },
                asm::MemBase::Ref(_) => {
                    return Err(alloc::string::String::from(
                        "inline asm: operand reference in a file-scope section",
                    ));
                }
            },
            AsmOpndA64::MemReg {
                base,
                index,
                option,
                shift,
            } => match (base, index) {
                (asm::MemBase::Reg(b), asm::MemBase::Reg(i)) => Opnd::MemReg {
                    base: b,
                    index: i,
                    option,
                    shift,
                },
                _ => {
                    return Err(alloc::string::String::from(
                        "inline asm: operand reference in a file-scope section",
                    ));
                }
            },
            _ => {
                return Err(alloc::string::String::from(
                    "inline asm: unsupported operand in a file-scope section",
                ));
            }
        })
    };
    // File-scope asm has no `asm goto` labels.
    encode_a64_asm_section_code(blocks, &conv, &|_| None, format)
}

/// Encode the instruction lines of an executable inline-asm section to
/// bytes, replacing each `Code` item with `CodeBytes`. `conv` is the
/// enclosing template's converter for a function-body block and a
/// register-concrete one for a file-scope block; the literal pools, the
/// layout and the symbol relocations are the same in both.
pub(in super::super) fn encode_a64_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    format: crate::badc_codegen::target::BinaryFormat,
) -> Result<(), crate::badc_codegen::asm::AsmErrors> {
    let mut errors = Vec::new();
    assign_a64_literal_pools(blocks, &mut errors);
    // An operand expression over labels is folded before encoding: on A64
    // the value selects the form (scaled or unscaled offset, `movz` or
    // `movn`), which a relocation on a finished word cannot.
    let measured = match a64_section_operand_layout(blocks) {
        Ok(m) => m,
        Err(e) => {
            errors.extend(e.0);
            return crate::badc_codegen::asm::AsmErrors::check(errors);
        }
    };
    a64_for_each_section_item_mut(blocks, &mut |key, site, line, item| {
        use crate::badc_codegen::elf_reloc_types::R_AARCH64_TLSDESC_CALL;
        if let crate::badc_codegen::asm::AsmSectionItem::Reloc { rtype, .. } = item
            && *rtype == R_AARCH64_TLSDESC_CALL
            && format != crate::badc_codegen::target::BinaryFormat::Elf
        {
            errors.push(crate::badc_codegen::asm::AsmError::at(
                line,
                tls_format_error(),
            ));
        }
        crate::badc_codegen::asm::encode_code_item(item, line, &mut errors, |text| {
            encode_a64_section_insn(text, key, site, measured.as_ref(), conv, goto_block, format)
                .map(Into::into)
        });
    });
    crate::badc_codegen::asm::AsmErrors::check(errors)
}

/// Encode one statement of a section; `site` places it in `measured`.
fn encode_a64_section_insn(
    text: &str,
    key: &str,
    site: Option<(usize, usize)>,
    measured: Option<&crate::badc_codegen::asm::SectionLabelOffsets>,
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    format: crate::badc_codegen::target::BinaryFormat,
) -> Result<crate::badc_codegen::asm::AsmSectionItem, alloc::string::String> {
    use crate::badc_codegen::asm::AsmSectionItem;
    use table::Opnd;
    let mut insns = asm::parse_template(text.as_bytes())?;
    if let Some(measured) = measured {
        let mut here = site.and_then(|s| measured.place(s));
        for insn in &mut insns {
            fold_a64_layout_operands(insn, key, here, measured)?;
            here = here.map(|h| h + a64_insn_placeholder_len(insn) as i64);
        }
    }
    let mut bytes: Vec<u8> = Vec::new();
    let mut relocs: Vec<crate::badc_codegen::asm::AsmSectionReloc> = Vec::new();
    for insn in &insns {
        if !insn.bytes.is_empty() {
            bytes.extend_from_slice(&insn.bytes);
            continue;
        }
        if insn.label_def.is_some() {
            return Err(alloc::string::String::from(
                "inline asm: a label definition in a section needs a relocation",
            ));
        }
        // A branch or `adr` to an `asm goto` label leaves the section: a zero
        // displacement and a relocation naming the block, rewritten after
        // layout.
        if let Some(&asm::AsmOpndA64::GotoLabel(k)) = insn.operands.last() {
            let bid = goto_block(k)
                .ok_or_else(|| alloc::format!("inline asm: `%l{k}` names no `asm goto` label"))?;
            let branch = build_label_branch(insn, conv)?;
            let (word, kind) = a64_label_branch_reloc(&branch)?;
            relocs.push(crate::badc_codegen::asm::AsmSectionReloc {
                offset: bytes.len() as u32,
                width: 4,
                kind,
                pcrel: false,
                branch: false,
                signed: false,
                target: crate::badc_codegen::asm::AsmSectionTarget::TextBlock(bid),
                addend: 0,
            });
            bytes.extend_from_slice(&word.word.to_le_bytes());
            continue;
        }
        if let Some((word, kind, expr)) = encode_a64_sym_insn(insn, conv, format)? {
            // An empty expression marks a `.`-relative form resolved
            // in place: the word is final, no relocation.
            if !expr.is_empty() {
                relocs.push(crate::badc_codegen::asm::AsmSectionReloc {
                    offset: bytes.len() as u32,
                    width: 4,
                    kind,
                    pcrel: false,
                    branch: false,
                    signed: false,
                    target: crate::badc_codegen::asm::AsmSectionTarget::Expr(expr),
                    addend: 0,
                });
            }
            bytes.extend_from_slice(&word.word.to_le_bytes());
            continue;
        }
        let mut ops: Vec<Opnd> = Vec::with_capacity(insn.operands.len());
        for o in &insn.operands {
            ops.push(conv(o)?);
        }
        let word = table::encode(&insn.mnemonic, &ops)?;
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    Ok(AsmSectionItem::CodeBytes {
        bytes,
        relocs,
        short: None,
    })
}

/// Visitor of [`a64_for_each_section_item_mut`]: the section identity key,
/// the item's `(block, item)` index where it has one, its line, the item.
type A64SectionItemFn<'a> = dyn FnMut(&str, Option<(usize, usize)>, u32, &mut crate::badc_codegen::asm::AsmSectionItem)
    + 'a;

/// Apply `f` to every item with the identity key of its section,
/// descending into `.rept` bodies; `site` is the item's `(block, item)`
/// index, `None` inside a `.rept` body, whose items take the `.rept` line.
fn a64_for_each_section_item_mut(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    f: &mut A64SectionItemFn<'_>,
) {
    fn walk(
        key: &str,
        site: Option<(usize, usize)>,
        line: u32,
        it: &mut crate::badc_codegen::asm::AsmSectionItem,
        f: &mut A64SectionItemFn<'_>,
    ) {
        match it {
            crate::badc_codegen::asm::AsmSectionItem::Rept { items, .. } => {
                for it in items {
                    walk(key, None, line, it, f);
                }
            }
            _ => f(key, site, line, it),
        }
    }
    for (bi, b) in blocks.iter_mut().enumerate() {
        let key = crate::badc_codegen::asm::section_key(b);
        for (ii, li) in b.items.iter_mut().enumerate() {
            walk(&key, Some((bi, ii)), li.line, &mut li.item, f);
        }
    }
}

/// The label layout an operand expression folds against, or `None` when
/// none needs one. Each code statement measures as its assembled length
/// (one word per A64 instruction); sections start at zero, which the
/// values served do not depend on.
fn a64_section_operand_layout(
    blocks: &[crate::badc_codegen::asm::AsmSectionBlock],
) -> Result<
    Option<crate::badc_codegen::asm::SectionLabelOffsets>,
    crate::badc_codegen::asm::AsmErrors,
> {
    use crate::badc_codegen::asm::AsmSectionItem;
    use asm::AsmOpndA64;
    let mut sized = blocks.to_vec();
    let mut needs = false;
    a64_for_each_section_item_mut(&mut sized, &mut |_, _, _, item| {
        let AsmSectionItem::Code(text) = item else {
            return;
        };
        // An unparsed statement measures a word; the encoding reports it.
        let len = match asm::parse_template(text.as_bytes()) {
            Ok(insns) => {
                needs |= insns
                    .iter()
                    .flat_map(|i| &i.operands)
                    .any(|o| matches!(o, AsmOpndA64::ImmExpr(_) | AsmOpndA64::MemExpr { .. }));
                insns.iter().map(a64_insn_placeholder_len).sum()
            }
            Err(_) => 4,
        };
        *item = AsmSectionItem::CodeBytes {
            bytes: alloc::vec![0u8; len],
            relocs: Vec::new(),
            short: None,
        };
    });
    if !needs {
        return Ok(None);
    }
    crate::badc_codegen::asm::measure_asm_section_offsets(
        &sized,
        &|_| None,
        true,
        &crate::badc_codegen::asm::AsmSectionSink::default(),
    )
    .map(Some)
}

/// The bytes a parsed statement occupies: none for a label definition,
/// one word for an instruction, its own length for a statement the
/// parse resolved to bytes.
fn a64_insn_placeholder_len(i: &asm::AsmInsnA64) -> usize {
    match i {
        i if i.label_def.is_some() => 0,
        i if i.bytes.is_empty() => 4,
        i => i.bytes.len(),
    }
}

/// Replace each operand the section layout values with its constant, so
/// the encoder selects the form from the value; `here` is
/// the instruction's section offset.
fn fold_a64_layout_operands(
    insn: &mut asm::AsmInsnA64,
    key: &str,
    here: Option<i64>,
    measured: &crate::badc_codegen::asm::SectionLabelOffsets,
) -> Result<(), alloc::string::String> {
    use asm::AsmOpndA64;
    let fold = |e: &str| crate::badc_codegen::asm::fold_asm_operand_expr(e, key, here, measured);
    for o in &mut insn.operands {
        let folded = match o {
            AsmOpndA64::ImmExpr(expr) => AsmOpndA64::Imm(fold(expr)?),
            AsmOpndA64::MemExpr { base, expr, pre } => AsmOpndA64::Mem {
                base: *base,
                off: fold(expr)?,
                pre: *pre,
            },
            _ => continue,
        };
        *o = folded;
    }
    Ok(())
}

/// The zero-immediate `add Rd, Rn, <op>sym{, lsl #s}` a relocation of an
/// address's low or high 12 bits fills, of X or W registers (31 being SP),
/// or `None` for another shape. The shift has to be the one the operator
/// implies, `lsl #12` for a high-12 one and none otherwise: clang and GNU
/// as take the other amount too, ignoring it for a high-12 operator and
/// moving a low-12 one's bits out of place.
fn a64_add_reloc_placeholder(
    insn: &asm::AsmInsnA64,
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
    hi12: bool,
) -> Result<Option<Insn>, alloc::string::String> {
    use table::Opnd;
    let shift = match insn.operands.get(3) {
        None => hi12,
        Some(&asm::AsmOpndA64::Lsl(n)) if insn.operands.len() == 4 => {
            if n != 12 * u32::from(hi12) {
                return Err(alloc::string::String::from(
                    "inline asm: a high-12 `add` operator takes `lsl #12` and a low-12 one \
                     no shift",
                ));
            }
            hi12
        }
        Some(_) => return Ok(None),
    };
    let [rd, rn] = [0, 1].map(|i| insn.operands.get(i).map(conv).transpose());
    let (rd, rn, is64) = match (rd?, rn?) {
        (
            Some(Opnd::Reg {
                num: rd,
                is64,
                sp: sd,
            }),
            Some(Opnd::Reg {
                num: rn,
                is64: n64,
                sp: sn,
            }),
        ) if is64 == n64 && (rd != 31 || sd) && (rn != 31 || sn) => (Reg(rd), Reg(rn), is64),
        _ => return Ok(None),
    };
    let word = 0x1100_0000 | u32::from(is64) << 31 | u32::from(shift) << 22;
    let word = word | (rn.0 as u32) << 5 | rd.0 as u32;
    let reg = if is64 { text::xsp } else { text::wsp };
    Ok(Some(insn!(
        word,
        "add",
        [
            reg(rd),
            reg(rn),
            text::lo12(0),
            text::lsl(12 * u32::from(shift))
        ]
    )))
}

/// The `movz` / `movk` word an `:abs_gN:` operand relocates: zero
/// immediate, the group's shift. A 32-bit destination admits only the
/// two groups that fit it.
pub(super) fn a64_movw_placeholder(
    rd: u8,
    is64: bool,
    movk: bool,
    group: u8,
) -> Result<Insn, alloc::string::String> {
    if !is64 && group > 1 {
        return Err(alloc::format!(
            "inline asm: `:abs_g{group}` is not allowed for a 32-bit register"
        ));
    }
    let word = if movk {
        encode::enc_movk(Reg(rd), 0, group).word
    } else {
        encode::enc_movz(Reg(rd), 0, group).word
    };
    let word = if is64 { word } else { word & !(1 << 31) };
    let shift = 16 * group;
    let field = text::Op::At(crate::badc_codegen::listing::A64Field::Imm16 { shift }, 0);
    Ok(insn!(
        word,
        if movk { "movk" } else { "movz" },
        [text::r(Reg(rd), is64), field]
    ))
}

/// The register shape of `o` after operand-reference resolution, for
/// the helpers that select an encoding from the register class.
pub(super) fn concrete_reg_shape(
    o: &asm::AsmOpndA64,
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
) -> asm::AsmOpndA64 {
    use asm::AsmOpndA64 as A;
    use table::Opnd;
    if matches!(o, A::Ref { .. } | A::RefQ(_)) {
        match conv(o) {
            Ok(Opnd::Reg { num, is64, sp }) => return A::Reg { num, is64, sp },
            Ok(Opnd::VReg { num, is_d }) => return A::VReg { num, is_d },
            Ok(Opnd::QReg(n)) => return A::QReg(n),
            _ => {}
        }
    }
    o.clone()
}

/// Encode a section or function-body instruction that references a symbol to
/// its placeholder word plus the relocation kind and symbol expression: `b` /
/// `bl` / `b.cond` / `cbz` / `cbnz` / `tbz` / `tbnz` / `adr` to a symbol,
/// `adrp`, `add ..., :lo12:`, a load/store with a `:lo12:` immediate, and the
/// `ldr` literal form. `Ok(None)` when the instruction references no symbol.
pub(super) fn encode_a64_sym_insn(
    insn: &asm::AsmInsnA64,
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
    format: crate::badc_codegen::target::BinaryFormat,
) -> A64SymInsn {
    use asm::{AsmOpndA64, SymSpec};
    if let Some(AsmOpndA64::Sym { spec, .. } | AsmOpndA64::MemSymLo12 { spec, .. }) =
        insn.operands.last()
        && matches!(spec, SymSpec::Tls(_))
        && format != crate::badc_codegen::target::BinaryFormat::Elf
    {
        return Err(tls_format_error());
    }
    use crate::badc_codegen::asm::AsmRelocKind as K;
    use table::Opnd;
    // `b sym` / `bl sym` carry the name on the instruction, not an operand.
    if let Some(name) = &insn.sym_target {
        if name.contains('%') {
            return Err(alloc::string::String::from(
                "inline asm: operand reference in a file-scope branch target",
            ));
        }
        let link = insn.mnemonic == "bl";
        let word = if link {
            encode::enc_bl(0)
        } else {
            encode::enc_b(0)
        };
        return Ok(Some((word, K::A64Branch26 { link }, name.clone())));
    }
    // A load/store whose immediate is `:lo12:sym`: encode with a zero
    // offset; the access size names the LDST reloc width.
    if let Some(AsmOpndA64::MemSymLo12 { base, expr, spec }) = insn.operands.last() {
        let rt = insn.operands.first().map(|o| concrete_reg_shape(o, conv));
        let size = a64_access_size(&insn.mnemonic, rt.as_ref())?;
        let got = *spec == asm::SymSpec::Got;
        // A GOT slot holds a 64-bit address (LP64), which only `ldr Xt` reads.
        if got && (insn.mnemonic != "ldr" || size != 8 || insn.operands.len() != 2) {
            return Err(alloc::string::String::from(
                "inline asm: `:got_lo12:` operand outside `ldr Xt, [Xn, :got_lo12:sym]`",
            ));
        }
        let tls = match *spec {
            asm::SymSpec::Tls(op) => Some(
                op.rtype(asm::TlsSite::Ldst(size))
                    .filter(|_| insn.operands.len() == 2)
                    .ok_or_else(|| tls_site_error(insn))?,
            ),
            _ => None,
        };
        let mut ops: Vec<Opnd> = Vec::with_capacity(insn.operands.len());
        for o in &insn.operands[..insn.operands.len() - 1] {
            ops.push(conv(o)?);
        }
        ops.push(conv(&AsmOpndA64::Mem {
            base: *base,
            off: 0,
            pre: false,
        })?);
        let word = table::encode(&insn.mnemonic, &ops)?;
        let kind = match (tls, got) {
            (Some(rtype), _) => K::Explicit(rtype),
            (None, true) => K::A64GotLo12,
            (None, false) => K::A64LdstLo12(size),
        };
        // The offset field the relocation fills reads in the memory operand;
        // `a64_access_size` admits the one-register forms alone.
        let (rt, base, scale) = match ops[..] {
            [rt, Opnd::Mem { base, .. }] => (rt, base, size.trailing_zeros() as u8),
            _ => {
                return Err(alloc::string::String::from(
                    "inline asm: `:lo12:` load/store takes one register",
                ));
            }
        };
        let mnem = ldst_mnemonic(&insn.mnemonic);
        let insn = insn!(
            word,
            mnem,
            [text::Op::T(rt), text::mem_lo12(Reg(base), scale)]
        );
        return Ok(Some((insn, kind, expr.clone())));
    }
    // A numeric-label reference (`b 1b`) is carried as a symbol reference
    // and resolves at materialize time; `.`-relative branches encode
    // directly.
    let named;
    let (name, spec) = match a64_sym_operand(insn) {
        Some(AsmOpndA64::Sym { expr, spec }) => (expr, *spec),
        Some(&AsmOpndA64::Label { num, forward }) => {
            named = alloc::format!("{num}{}", if forward { 'f' } else { 'b' });
            (&named, asm::SymSpec::Addr)
        }
        Some(&AsmOpndA64::Here(off)) => {
            let kind = build_label_branch(insn, conv)?;
            let word = match kind {
                LabelBranch::Adr { rd } => encode::enc_adr(Reg(rd), off),
                _ => label_branch_word(&kind, off as i64)?,
            };
            return Ok(Some((word, K::Data, alloc::string::String::new())));
        }
        _ => return Ok(None),
    };
    match spec {
        asm::SymSpec::Tls(op) => return encode_a64_tls_insn(insn, op, name, conv),
        asm::SymSpec::Addr => {}
        asm::SymSpec::Got if insn.mnemonic == "adrp" => {}
        asm::SymSpec::Got => {
            return Err(alloc::string::String::from(
                "inline asm: `:got:` operand outside `adrp`",
            ));
        }
        asm::SymSpec::Lo12 => {
            let word = (insn.mnemonic == "add")
                .then(|| a64_add_reloc_placeholder(insn, conv, false))
                .transpose()?
                .flatten()
                .ok_or_else(|| {
                    alloc::string::String::from(
                        "inline asm: `:lo12:` takes an `add` of two registers of one width or \
                         a load/store",
                    )
                })?;
            return Ok(Some((word, K::A64AddLo12, name.clone())));
        }
        asm::SymSpec::MovwAbs {
            group,
            signed,
            check,
        } => {
            let movk = match insn.mnemonic.as_str() {
                "movz" => false,
                "movk" => true,
                _ => {
                    return Err(alloc::string::String::from(
                        "inline asm: `:abs_g` operand outside `movz` or `movk`",
                    ));
                }
            };
            // `movk` has no `movn` counterpart, so it cannot carry a group
            // whose negative values need one.
            if movk && signed {
                return Err(alloc::string::String::from(
                    "inline asm: `:abs_g<n>_s:` is not allowed on `movk`",
                ));
            }
            let (rd, is64) = match conv(&insn.operands[0])? {
                Opnd::Reg { num, is64, .. } => (num, is64),
                _ => {
                    return Err(alloc::string::String::from(
                        "inline asm: `:abs_g` destination must be a register",
                    ));
                }
            };
            let word = a64_movw_placeholder(rd, is64, movk, group)?;
            return Ok(Some((
                word,
                K::A64MovwAbs {
                    group,
                    signed,
                    check,
                },
                name.clone(),
            )));
        }
    }
    match insn.mnemonic.as_str() {
        "adrp" => {
            let rd = match conv(&insn.operands[0])? {
                Opnd::Reg {
                    num, is64: true, ..
                } => num,
                _ => {
                    return Err(alloc::string::String::from(
                        "inline asm: `adrp` destination must be a 64-bit register",
                    ));
                }
            };
            let kind = if spec == asm::SymSpec::Got {
                K::A64GotPage21
            } else {
                K::A64AdrpPage21
            };
            Ok(Some((encode::enc_adrp(Reg(rd), 0), kind, name.clone())))
        }
        // `ldr Rt, sym` / `ldrsw Xt, sym`: a PC-relative literal load.
        "ldr" | "ldrsw" | "prfm" if insn.operands.len() == 2 => {
            let rt = concrete_reg_shape(&insn.operands[0], conv);
            let (word, _) = a64_ldr_literal_word(&insn.mnemonic, &rt).ok_or_else(|| {
                alloc::string::String::from(
                    "inline asm: `ldr` literal needs a register destination",
                )
            })?;
            let rt = conv(&insn.operands[0])?;
            let mnem = ldst_mnemonic(&insn.mnemonic);
            let word = insn!(word, mnem, [text::Op::T(rt), text::target(5, 19)]);
            Ok(Some((word, K::A64LdrLit19, name.clone())))
        }
        _ => {
            // The branch shapes share the label-branch classifier.
            let kind = build_label_branch(insn, conv)?;
            let (word, k) = a64_label_branch_reloc(&kind)?;
            Ok(Some((word, k, name.clone())))
        }
    }
}

/// The operand a symbol reference takes: the last one, or an `add`'s
/// before its `lsl #12`.
pub(super) fn a64_sym_operand(insn: &asm::AsmInsnA64) -> Option<&asm::AsmOpndA64> {
    use asm::AsmOpndA64;
    match insn.operands.as_slice() {
        [.., s @ AsmOpndA64::Sym { .. }, AsmOpndA64::Lsl(_)] if insn.mnemonic == "add" => Some(s),
        ops => ops.last(),
    }
}

/// An instruction with a symbol operand: its placeholder word, the
/// relocation that fills it and the operand's expression.
type A64SymInsn = Result<
    Option<(
        Insn,
        crate::badc_codegen::asm::AsmRelocKind,
        alloc::string::String,
    )>,
    alloc::string::String,
>;

/// A thread-local operator or `.tlsdesccall` outside ELF: Mach-O and COFF
/// reach a thread-local variable through their own sequences, which take
/// none of the AAELF64 relocations.
pub(super) fn tls_format_error() -> alloc::string::String {
    alloc::string::String::from(
        "inline asm: a thread-local relocation operator needs an ELF target",
    )
}

/// The instruction a thread-local operator does not take.
fn tls_site_error(insn: &asm::AsmInsnA64) -> alloc::string::String {
    alloc::format!(
        "inline asm: `{}` takes no thread-local operator in this form",
        insn.mnemonic
    )
}

/// `adrp`, `add`, `movz` or `movk` with a thread-local operator: the
/// instruction with a zero immediate, the `lsl #12` of a high-12 `add` or
/// the operator's `movz` / `movk` group in place, and the relocation the
/// operator takes there, which the link resolves.
fn encode_a64_tls_insn(
    insn: &asm::AsmInsnA64,
    op: asm::TlsOp,
    name: &str,
    conv: &dyn Fn(&asm::AsmOpndA64) -> Result<table::Opnd, alloc::string::String>,
) -> A64SymInsn {
    use asm::TlsSite;
    use table::Opnd;
    let reg = |i: usize| match insn.operands.get(i).map(conv).transpose()? {
        Some(Opnd::Reg { num, is64, .. }) => Ok((num, is64)),
        _ => Err(tls_site_error(insn)),
    };
    let (site, word) = match (insn.mnemonic.as_str(), insn.operands.len()) {
        ("adrp", 2) => match reg(0)? {
            (rd, true) => (TlsSite::Adrp, encode::enc_adrp(Reg(rd), 0)),
            _ => return Err(tls_site_error(insn)),
        },
        ("add", _) => match a64_add_reloc_placeholder(insn, conv, op.hi12())? {
            Some(word) => (TlsSite::Add, word),
            None => return Err(tls_site_error(insn)),
        },
        (m @ ("movz" | "movk"), 2) => {
            let (rd, is64) = reg(0)?;
            let movk = m == "movk";
            let site = if movk { TlsSite::Movk } else { TlsSite::Movz };
            (site, a64_movw_placeholder(rd, is64, movk, op.group())?)
        }
        _ => return Err(tls_site_error(insn)),
    };
    let rtype = op.rtype(site).ok_or_else(|| tls_site_error(insn))?;
    let kind = crate::badc_codegen::asm::AsmRelocKind::Explicit(rtype);
    Ok(Some((word, kind, alloc::string::String::from(name))))
}

/// Placeholder word (zero displacement) and relocation kind of a branch or
/// `adr` classified by [`build_label_branch`]; the relocation fills the
/// displacement field.
pub(super) fn a64_label_branch_reloc(
    kind: &LabelBranch,
) -> Result<(Insn, crate::badc_codegen::asm::AsmRelocKind), alloc::string::String> {
    use crate::badc_codegen::asm::AsmRelocKind as K;
    Ok(match *kind {
        LabelBranch::B => (label_branch_word(kind, 0)?, K::A64Branch26 { link: false }),
        LabelBranch::Bl => (label_branch_word(kind, 0)?, K::A64Branch26 { link: true }),
        LabelBranch::BCond(_) | LabelBranch::Cb { .. } => {
            (label_branch_word(kind, 0)?, K::A64Condbr19)
        }
        LabelBranch::Tb { .. } => (label_branch_word(kind, 0)?, K::A64Tstbr14),
        LabelBranch::Adr { rd } => (encode::enc_adr(Reg(rd), 0), K::A64Adr21),
        LabelBranch::Literal { .. } => (label_branch_word(kind, 0)?, K::A64LdrLit19),
    })
}

/// Assign the literal pools of a statement's sections: each
/// `ldr Rt, =value` takes an entry of its section and subsection's
/// pending pool (shared with an earlier request of the same width and
/// value) and becomes a literal load of the entry's label; `.ltorg` and
/// the end of the subsection's content flush.
fn assign_a64_literal_pools(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    errors: &mut Vec<crate::badc_codegen::asm::AsmError>,
) {
    use crate::badc_codegen::asm::{
        AsmPoolEntry, AsmSectionItem, literal_pool_key, subsection_order,
    };
    if !blocks
        .iter()
        .flat_map(|b| &b.items)
        .any(|it| matches!(&it.item, AsmSectionItem::Code(t) if t.contains('=')))
    {
        return;
    }
    let order = subsection_order(blocks);
    // Where each pool's last block sits in the layout order: the flush point
    // for whatever `.ltorg` left pending.
    let mut last_of: alloc::collections::BTreeMap<alloc::string::String, usize> =
        alloc::collections::BTreeMap::new();
    for (pos, &bi) in order.iter().enumerate() {
        last_of.insert(literal_pool_key(&blocks[bi]), pos);
    }
    let uniq = crate::badc_codegen::asm::next_asm_instance();
    let mut seq = 0u32;
    let mut pending: alloc::collections::BTreeMap<alloc::string::String, Vec<AsmPoolEntry>> =
        alloc::collections::BTreeMap::new();
    for (pos, &bi) in order.iter().enumerate() {
        let key = literal_pool_key(&blocks[bi]);
        for li in &mut blocks[bi].items {
            match &mut li.item {
                AsmSectionItem::LiteralPool(entries) => {
                    *entries = pending.remove(&key).unwrap_or_default();
                }
                AsmSectionItem::Code(text) if text.contains('=') => {
                    let Some(eq) = text.find('=') else { continue };
                    let (size, value) = match a64_pool_request(text) {
                        Ok(Some(r)) => r,
                        Ok(None) => continue,
                        Err(m) => {
                            crate::badc_codegen::asm::encode_code_item(
                                &mut li.item,
                                li.line,
                                errors,
                                |_| Err(m),
                            );
                            continue;
                        }
                    };
                    let entries = pending.entry(key.clone()).or_default();
                    let label = match entries.iter().find(|e| e.size == size && e.value == value) {
                        Some(e) => e.label.clone(),
                        None => {
                            let label = alloc::format!(".Lc5_ltorg_{uniq}_{seq}");
                            seq += 1;
                            entries.push(AsmPoolEntry {
                                size,
                                label: label.clone(),
                                value,
                            });
                            label
                        }
                    };
                    text.truncate(eq);
                    text.push_str(&label);
                }
                _ => {}
            }
        }
        if last_of.get(&key) == Some(&pos)
            && let Some(entries) = pending.remove(&key)
            && !entries.is_empty()
        {
            blocks[bi].push(0, AsmSectionItem::LiteralPool(entries));
        }
    }
}

/// The entry width and value a `ldr Rt, =value` statement requests.
fn a64_pool_request(
    text: &str,
) -> Result<Option<(u8, crate::badc_codegen::asm::AsmPoolValue)>, alloc::string::String> {
    let insns = asm::parse_template(text.as_bytes())?;
    let pool_ops = insns
        .iter()
        .flat_map(|i| &i.operands)
        .filter(|o| matches!(o, asm::AsmOpndA64::LitPool(_)))
        .count();
    if pool_ops == 0 {
        return Ok(None);
    }
    let not_a_load = || alloc::string::String::from("inline asm: not a literal-pool load");
    if insns.len() != 1 || pool_ops != 1 || insns[0].operands.len() != 2 {
        return Err(not_a_load());
    }
    let asm::AsmOpndA64::LitPool(expr) = &insns[0].operands[1] else {
        return Err(not_a_load());
    };
    let (_, size) = a64_ldr_literal_word(&insns[0].mnemonic, &insns[0].operands[0])
        .ok_or_else(|| alloc::string::String::from("inline asm: no literal-pool load form"))?;
    Ok(Some((size, a64_pool_value(expr, size)?)))
}

/// The value a `ldr Rt, =value` deposits: a constant truncated to the entry
/// width, or a link-time address the entry relocates to. AAELF64 has no
/// 16-byte data relocation, so only the 4- and 8-byte entries take a symbol.
fn a64_pool_value(
    expr: &str,
    size: u8,
) -> Result<crate::badc_codegen::asm::AsmPoolValue, alloc::string::String> {
    use crate::badc_codegen::asm::AsmPoolValue;
    if let Some(v) = crate::badc_codegen::asm::eval_const_expr_wide(expr) {
        return Ok(AsmPoolValue::Const(v));
    }
    // The pool is assigned before layout, so a value here reduces to one
    // symbol and a constant; a label difference has nothing to fold against.
    let (name, addend) = asm::split_sym_addend(expr)
        .and_then(crate::badc_codegen::asm::asm_expr_sym_addend)
        .ok_or_else(|| alloc::format!("inline asm: bad literal-pool value `{expr}`"))?;
    if size == 16 {
        return Err(alloc::format!(
            "inline asm: literal-pool symbol `{name}` needs a 4- or 8-byte load"
        ));
    }
    Ok(AsmPoolValue::Sym { name, addend })
}

/// The LDR (literal) word for a destination register view, with the number
/// of bytes the load reads. `None` for a mnemonic or operand class that has
/// no literal form.
pub(super) fn a64_ldr_literal_word(mnem: &str, rt: &asm::AsmOpndA64) -> Option<(u32, u8)> {
    use asm::AsmOpndA64 as O;
    Some(match (mnem, rt) {
        (
            "ldr",
            &O::Reg {
                num, is64: false, ..
            },
        ) => (0x1800_0000 | num as u32, 4),
        (
            "ldr",
            &O::Reg {
                num, is64: true, ..
            },
        ) => (0x5800_0000 | num as u32, 8),
        (
            "ldrsw",
            &O::Reg {
                num, is64: true, ..
            },
        ) => (0x9800_0000 | num as u32, 4),
        ("ldr", &O::VReg { num, is_d: false }) => (0x1C00_0000 | num as u32, 4),
        ("ldr", &O::VReg { num, is_d: true }) => (0x5C00_0000 | num as u32, 8),
        ("ldr", &O::QReg(num)) => (0x9C00_0000 | num as u32, 16),
        // PRFM (literal): the prefetch operation in the Rt field; it reads no
        // bytes into a register.
        ("prfm", &O::Imm(op @ 0..=31)) => (0xD800_0000 | op as u32, 0),
        _ => return None,
    })
}

/// The access size in bytes of a load/store mnemonic, from the mnemonic's
/// width suffix or the register operand's class.
/// The `'static` spelling of a single-register load or store mnemonic.
pub(super) fn ldst_mnemonic(mnem: &str) -> &'static str {
    match mnem {
        "ldrb" => "ldrb",
        "strb" => "strb",
        "ldrsb" => "ldrsb",
        "ldrh" => "ldrh",
        "strh" => "strh",
        "ldrsh" => "ldrsh",
        "ldrsw" => "ldrsw",
        "prfm" => "prfm",
        "str" => "str",
        _ => "ldr",
    }
}

fn a64_access_size(mnem: &str, rt: Option<&asm::AsmOpndA64>) -> Result<u8, alloc::string::String> {
    use asm::AsmOpndA64;
    Ok(match mnem {
        "ldrb" | "strb" | "ldrsb" => 1,
        "ldrh" | "strh" | "ldrsh" => 2,
        "ldrsw" => 4,
        "ldr" | "str" => match rt {
            Some(AsmOpndA64::Reg { is64, .. }) => {
                if *is64 {
                    8
                } else {
                    4
                }
            }
            Some(AsmOpndA64::VReg { is_d, .. }) => {
                if *is_d {
                    8
                } else {
                    4
                }
            }
            Some(AsmOpndA64::QReg(_)) => 16,
            _ => {
                return Err(alloc::string::String::from(
                    "inline asm: `:lo12:` load/store needs a register operand",
                ));
            }
        },
        _ => {
            return Err(alloc::format!(
                "inline asm: `:lo12:` immediate on unsupported mnemonic `{mnem}`"
            ));
        }
    })
}
