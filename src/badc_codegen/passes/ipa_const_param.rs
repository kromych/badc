//! Propagate what the call sites agree about an argument into the
//! parameter it initializes: the constant it is, and the range it lies
//! in.
//!
//! C99 6.9.1p10: the arguments of a call are the initial values of the
//! callee's parameters. A function with internal linkage (6.2.2) whose
//! address is never taken is reached only through the call sites of
//! this translation unit, so when every one of them passes the same
//! integer constant for a parameter, that constant is the parameter's
//! value on every entry.
//!
//! `Inst::ParamRef` is exactly the entry value of a parameter -- a
//! later assignment to the parameter object produces its own
//! definition -- so replacing it with the constant is correct
//! independently of what the body does with the parameter afterwards.
//! A parameter whose storage the body addresses is never seeded with a
//! `ParamRef` and is left alone.
//!
//! Runs after unrolling and before inlining: a callee a splice absorbs
//! gets the same constant by argument substitution, so what this
//! reaches is the bodies that stay out of line -- where a guard written
//! on the parameter would otherwise keep the call it guards.
//!
//! A rewritten `ParamRef` leaves the parameter's incoming register with
//! no reader; `FunctionSsa::const_params` records that so the prologue
//! drops the cell's entry spill as it does for a seeded one.
//!
//! The same admission test licenses a weaker fact for the parameters no
//! single constant reaches: the hull of the ranges the arguments carry,
//! returned for [`super::value_range`] to use as the callee's entry
//! facts. An argument's range is what the caller's definitions bound it
//! to ([`super::value_range::def_ranges`]), over the caller's own
//! parameters at the hull their call sites agree on: callers are visited
//! before their callees, so a forwarded parameter carries its caller's
//! bound. A function on a call-graph cycle is visited with its parameters
//! at their types' ranges -- one pass, no fixed point.
//! TODO: an argument that is a counted loop's induction variable stays
//! unbounded. Definition ranges do not close it -- the counter's phi
//! ascends, and widening sends the endpoint that moves to the register
//! limit, from where the increment's narrowing extend pushes the other
//! endpoint out too -- and the loop guard's own fact lands on the masked
//! comparison operand, not on the value the call passes. Complete
//! peeling of the loop does close it, and the counted loops that feed
//! such sites have a second exit, which `super::unroll` does not
//! expand.

use super::value_range::{Range, UNIVERSE};
use crate::badc_codegen::ir::CallOperands;
use crate::badc_codegen::ir::{FunctionSsa, Inst, LoadKind, NO_VALUE, ValueId};
use crate::badc_codegen::symbol::SymbolClass;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

/// The value a parameter read at `kind` yields for an argument whose
/// constant is `k`: the low bytes, canonically extended per C99
/// 6.3.1.3. `None` for a floating parameter, whose value an integer
/// immediate does not describe.
fn narrow_to_kind(k: i64, kind: LoadKind) -> Option<i64> {
    match kind {
        LoadKind::I64 => Some(k),
        LoadKind::I32 => Some(k as i32 as i64),
        LoadKind::U32 => Some(k as u32 as i64),
        LoadKind::I16 => Some(k as i16 as i64),
        LoadKind::U16 => Some(k as u16 as i64),
        LoadKind::I8 => Some(k as i8 as i64),
        LoadKind::U8 => Some(k as u8 as i64),
        LoadKind::F32
        | LoadKind::F64
        | LoadKind::F80
        | LoadKind::F128
        | LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => None,
    }
}

fn const_operand(func: &FunctionSsa, v: ValueId) -> Option<i64> {
    if v == NO_VALUE {
        return None;
    }
    match func.insts.get(v as usize)? {
        Inst::Imm(k) => Some(*k),
        _ => None,
    }
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
fn note_search(read: usize, rescan: usize) {
    crate::badc_codegen::ssa::thread_state::count(|w| {
        w.asm_name_search.0 += read as u64;
        w.asm_name_search.1 += rescan as u64;
    });
}

#[cfg(not(test))]
fn note_search(_read: usize, _rescan: usize) {}

/// The distinct maximal runs of identifier characters across `texts`.
fn identifier_runs<'a>(texts: &[&'a [u8]]) -> crate::hash::HashSet<&'a [u8]> {
    let mut seen: crate::hash::HashSet<&'a [u8]> = crate::hash::HashSet::default();
    for t in texts {
        let mut i = 0;
        while i < t.len() {
            if !is_ident_byte(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_ident_byte(t[i]) {
                i += 1;
            }
            seen.insert(&t[start..i]);
        }
    }
    seen
}

/// The pairs of bytes that follow one another somewhere in some texts, which
/// hold a name only if they hold all its pairs.
struct Pairs(Vec<bool>);

impl Pairs {
    fn of(texts: &[&[u8]]) -> Self {
        let mut held = alloc::vec![false; 1 << 16];
        for pair in texts.iter().flat_map(|t| t.windows(2)) {
            held[Self::at(pair)] = true;
        }
        Self(held)
    }

    fn at(pair: &[u8]) -> usize {
        usize::from(pair[0]) << 8 | usize::from(pair[1])
    }

    fn admit(&self, name: &[u8]) -> bool {
        name.windows(2).all(|pair| self.0[Self::at(pair)])
    }
}

/// Entry PCs whose function can be reached other than through the
/// `Inst::Call` sites in `funcs`: a body materializes the address, a
/// static or `_Thread_local` initializer holds it, an alias or the asm label
/// of another declaration gives it a second name, an asm template names it, a
/// scope table names it for the language handler, code outside the unit calls
/// it, or the `used` attribute says that something does. Any of those admits a
/// call the pass cannot see. Assembly names a function as `target` spells it.
pub(crate) fn escaping_functions(
    funcs: &[FunctionSsa],
    program: &crate::badc_codegen::program::Program,
    target: crate::badc_codegen::target::Target,
) -> BTreeSet<usize> {
    let used = (program.symbols.iter())
        .filter(|s| s.is_used && s.defined_here && s.class == SymbolClass::Fun as i64);
    let mut out: BTreeSet<usize> = (program.code_relocs.iter())
        .chain(&program.tls_code_relocs)
        .map(|r| r.target_ent_pc as usize)
        .chain(program.called_from_outside())
        .chain(used.map(|s| s.val as usize))
        .collect();
    // What refers to a symbol by name binds to the definition of that name.
    let relocs = (program.extern_data_relocs.iter()).chain(&program.tls_extern_data_relocs);
    let mut named: BTreeSet<&str> = (program.function_aliases.iter().map(|a| a.target.as_str()))
        .chain((program.extern_function_imports.iter()).map(|(_, name)| name.as_str()))
        .chain(relocs.map(|r| r.symbol_name.as_str()))
        .collect();
    // Assembly reaches a symbol by name, so any template mentioning one
    // is treated as a reference to it.
    let mut asm_texts: Vec<&[u8]> = program.file_asm.iter().map(|s| s.as_bytes()).collect();
    for f in funcs {
        out.extend(f.seh_scopes.iter().filter_map(|s| s.handler.funclet()));
        let addresses = (f.extern_imm_code_refs.iter()).chain(&f.extern_imm_data_refs);
        let refs = f.extern_call_refs.iter().chain(addresses);
        let symbols = refs.filter_map(|&(_, sym)| program.symbols.get(sym as usize));
        named.extend(symbols.filter(|s| !s.defined_here).map(|s| s.link_name()));
        for inst in &f.insts {
            match inst {
                Inst::ImmCode(pc) => {
                    out.insert(*pc);
                }
                Inst::InlineAsm { asm, .. } => asm_texts.push(&asm.template),
                _ => {}
            }
        }
    }
    // A C function name is a run of identifier characters, so a
    // template referencing one holds it as a whole maximal run; the
    // same name inside a longer identifier is a different symbol. The
    // distinct runs answer that by equality, over far fewer bytes than
    // re-scanning every template once per function.
    let runs = identifier_runs(&asm_texts);
    let pairs = Pairs::of(&asm_texts);
    let asm_bytes: usize = asm_texts.iter().map(|t| t.len()).sum();
    let format = target.binary_format();
    for f in funcs {
        let spelled = crate::badc_codegen::asm::asm_symbol_spelling(format, &f.name);
        let name = spelled.as_bytes();
        if name.is_empty() {
            continue;
        }
        note_search(0, asm_bytes);
        let hit = if name.iter().all(|&b| is_ident_byte(b)) {
            note_search(name.len(), 0);
            runs.contains(name)
        } else {
            pairs.admit(name)
                && asm_texts.iter().any(|t| {
                    note_search(t.len(), 0);
                    t.windows(name.len()).any(|w| w == name)
                })
        };
        if hit {
            named.insert(f.name.as_str());
        }
    }
    if !named.is_empty() {
        for f in funcs {
            if named.contains(f.name.as_str()) {
                out.insert(f.ent_pc);
            }
        }
    }
    out
}

/// What the call sites of one function agree about its parameters.
struct Agreed {
    /// The constant every site seen so far passes, cleared as soon as
    /// one site disagrees.
    consts: Vec<Option<i64>>,
    /// The hull of the ranges the arguments carry. The first site
    /// assigns; every later one joins.
    ranges: Vec<Range>,
}

/// Every function once, each candidate after all the functions that call
/// it, paired with whether that held: a candidate on a call-graph cycle
/// is taken before some caller of its, when nothing else is ready.
fn caller_first(funcs: &[FunctionSsa], candidates: &BTreeMap<usize, usize>) -> Vec<(usize, bool)> {
    let index: BTreeMap<usize, usize> = (funcs.iter().enumerate())
        .filter(|(_, f)| candidates.contains_key(&f.ent_pc))
        .map(|(i, f)| (f.ent_pc, i))
        .collect();
    let callees: Vec<BTreeSet<usize>> = (funcs.iter())
        .map(|f| {
            (f.insts.iter())
                .filter_map(|inst| match inst {
                    Inst::Call { target_pc, .. } => index.get(target_pc).copied(),
                    _ => None,
                })
                .collect()
        })
        .collect();
    let mut pending = alloc::vec![0usize; funcs.len()];
    for &c in callees.iter().flatten() {
        pending[c] += 1;
    }
    let mut ready: Vec<usize> = (0..funcs.len())
        .rev()
        .filter(|&i| pending[i] == 0)
        .collect();
    let mut done = alloc::vec![false; funcs.len()];
    let mut order = Vec::with_capacity(funcs.len());
    let mut stalled = 0;
    loop {
        let (fi, settled) = match ready.pop() {
            Some(fi) => (fi, true),
            None => {
                while stalled < funcs.len() && done[stalled] {
                    stalled += 1;
                }
                if stalled == funcs.len() {
                    break;
                }
                (stalled, false)
            }
        };
        if done[fi] {
            continue;
        }
        done[fi] = true;
        order.push((fi, settled));
        for &c in &callees[fi] {
            pending[c] -= 1;
            if pending[c] == 0 && !done[c] {
                ready.push(c);
            }
        }
    }
    order
}

/// Replace every parameter read that every call site agrees on with
/// the constant it agrees on, and report the range each parameter's
/// argument stays inside. `escaping` names the functions with a
/// reachable path the call sites do not describe.
pub(crate) fn run(
    funcs: &mut [FunctionSsa],
    escaping: &BTreeSet<usize>,
) -> BTreeMap<usize, Vec<Range>> {
    // Candidates keyed by entry PC. A variadic list has no fixed
    // parameter positions, and a naked body is machine code the pass
    // does not model.
    let params: BTreeMap<usize, usize> = funcs
        .iter()
        .filter(|f| {
            f.is_internal
                && !f.is_variadic
                && !f.is_naked
                && f.n_params > 0
                && !escaping.contains(&f.ent_pc)
        })
        .map(|f| (f.ent_pc, f.n_params))
        .collect();
    if params.is_empty() {
        return BTreeMap::new();
    }

    let mut agreed: BTreeMap<usize, Agreed> = params
        .iter()
        .map(|(&pc, &n)| {
            (
                pc,
                Agreed {
                    consts: alloc::vec![None; n],
                    ranges: alloc::vec![UNIVERSE; n],
                },
            )
        })
        .collect();
    // Parameters read from the whole register, whose upper half a low-word
    // argument (`Inst::Call::low_word_args`) leaves unspecified.
    let raw_reads: BTreeMap<usize, u64> = funcs
        .iter()
        .filter(|f| params.contains_key(&f.ent_pc))
        .map(|f| {
            let raw = f.insts.iter().fold(0u64, |m, inst| match inst {
                Inst::ParamRef {
                    idx,
                    kind: LoadKind::I64,
                } if *idx < 64 => m | 1 << idx,
                _ => m,
            });
            (f.ent_pc, raw)
        })
        .collect();
    let mut called: BTreeSet<usize> = BTreeSet::new();
    for (fi, settled) in caller_first(funcs, &params) {
        let f = &funcs[fi];
        let own: Vec<Range> = match agreed.get(&f.ent_pc) {
            Some(a) if settled && called.contains(&f.ent_pc) => a.ranges.clone(),
            _ => Vec::new(),
        };
        let mut defs: Option<Vec<Range>> = None;
        for inst in &f.insts {
            let Inst::Call {
                target_pc, call, ..
            } = inst
            else {
                continue;
            };
            let CallOperands {
                args,
                low_word_args,
                ..
            } = &**call;
            let unbounded = low_word_args & raw_reads.get(target_pc).copied().unwrap_or(0);
            let Some(n) = agreed.get(target_pc).map(|a| a.consts.len()) else {
                continue;
            };
            // A site whose argument list does not match the declared
            // one leaves the parameter positions undetermined.
            if args.len() != n {
                agreed.remove(target_pc);
                continue;
            }
            let first = called.insert(*target_pc);
            let slots = agreed.get_mut(target_pc).expect("looked up above");
            for (i, &arg) in args.iter().enumerate() {
                match (const_operand(f, arg), slots.consts[i]) {
                    (Some(k), None) if first => slots.consts[i] = Some(k),
                    (Some(k), Some(prev)) if k == prev => {}
                    _ => slots.consts[i] = None,
                }
                let r = if i < 64 && unbounded >> i & 1 != 0 {
                    UNIVERSE
                } else {
                    let shape = super::value_range::arg_range(f.insts.as_slice(), arg);
                    let defs = defs.get_or_insert_with(|| super::value_range::def_ranges(f, &own));
                    defs.get(arg as usize).map_or(shape, |d| d.meet(shape))
                };
                slots.ranges[i] = if first { r } else { slots.ranges[i].hull(r) };
            }
        }
    }
    agreed.retain(|pc, _| called.contains(pc));

    for f in funcs.iter_mut() {
        let Some(slots) = agreed.get(&f.ent_pc).map(|a| &a.consts) else {
            continue;
        };
        // A `ParamRef` still feeding its own cell's entry spill is the
        // record that the cell holds that argument, which the inliner
        // reads to resolve the cell at a splice. Leave those; the
        // splice substitutes the same constant from the call site.
        let pinned: BTreeSet<ValueId> = f
            .insts
            .iter()
            .filter_map(|inst| match inst {
                Inst::StoreLocal { off, value, .. } => match f.insts.get(*value as usize) {
                    Some(Inst::ParamRef { idx, .. }) if *idx as i64 + 2 == *off => Some(*value),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let mut folded: u64 = 0;
        for v in 0..f.insts.len() {
            if pinned.contains(&(v as ValueId)) {
                continue;
            }
            let Inst::ParamRef { idx, kind } = &f.insts[v] else {
                continue;
            };
            if *idx >= 64 {
                continue;
            }
            let Some(Some(k)) = slots.get(*idx as usize) else {
                continue;
            };
            let Some(c) = narrow_to_kind(*k, *kind) else {
                continue;
            };
            folded |= 1u64 << *idx;
            f.insts[v] = Inst::Imm(c);
        }
        f.const_params |= folded;
    }

    // Only the functions some parameter is bounded for are worth
    // carrying; an all-unbounded row says nothing the callee's own
    // parameter widths do not.
    agreed
        .into_iter()
        .filter(|(_, a)| a.ranges.iter().any(|r| !r.is_universe()))
        .map(|(pc, a)| (pc, a.ranges))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{BinOp, Block, FpMask, Terminator};

    fn one_block(ent_pc: usize, insts: Vec<Inst>, ret: ValueId) -> FunctionSsa {
        let n = insts.len() as u32;
        FunctionSsa {
            ent_pc,
            insts: insts.into(),
            blocks: alloc::vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..n,
                terminator: Terminator::Return(Some(ret)),
            }]
            .into(),
            ..Default::default()
        }
    }

    /// A name with characters that are of no identifier is found in a text
    /// wherever it stands, and none is looked for in a text without its pairs.
    #[test]
    fn a_text_holds_a_name_only_with_all_its_pairs() {
        let texts: [&[u8]; 2] = [b"call a$b.c", b"jmp x.y"];
        let pairs = Pairs::of(&texts);
        for (name, admitted) in [
            ("a$b.c", true),
            ("x.y", true),
            ("$", true),
            ("b$a", false),
            // Each pair is somewhere, the whole name nowhere.
            ("a$b.y", true),
            // The end of one text and the start of the next are no pair.
            ("cj", false),
        ] {
            assert_eq!(pairs.admit(name.as_bytes()), admitted, "{name}");
        }
    }

    /// A low-word argument's range bounds a narrow signed parameter read,
    /// which derives the value from the low word, and not a whole-register
    /// one.
    #[test]
    fn a_low_word_argument_bounds_only_a_narrow_read() {
        for (kind, low_word_args, bounded) in [
            (LoadKind::I64, 0, true),
            (LoadKind::I64, 1, false),
            (LoadKind::I32, 1, true),
        ] {
            let mut callee = one_block(7, alloc::vec![Inst::ParamRef { idx: 0, kind }], 0);
            callee.is_internal = true;
            callee.n_params = 1;
            let caller = one_block(
                1,
                alloc::vec![
                    Inst::ParamRef {
                        idx: 0,
                        kind: LoadKind::I64,
                    },
                    Inst::BinopI {
                        op: BinOp::And,
                        lhs: 0,
                        rhs_imm: 0xffff,
                    },
                    Inst::Call {
                        target_pc: 7,
                        call: CallOperands {
                            args: alloc::vec![1],
                            fixed_args: 1,
                            callee_variadic: false,
                            fp_return: false,
                            fp_arg_mask: FpMask::EMPTY,
                            low_word_args,
                            arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                            callee_conv: crate::badc_codegen::target::CallConv::Target,
                            arg_aggs: Default::default(),
                            ret_agg: None,
                            ret_slot_local: 0,
                            parts: Vec::new(),
                            pack: false,
                            extra_arg_widths: Default::default(),
                            ret_type_tag: None,
                            must_tail: false,
                            on_panic: Default::default(),
                            cells_around: 0,
                        }
                        .into()
                    },
                ],
                2,
            );
            let mut funcs = alloc::vec![caller, callee];
            let ranges = run(&mut funcs, &BTreeSet::new());
            assert_eq!(
                ranges.contains_key(&7),
                bounded,
                "{kind:?}, low_word_args {low_word_args}: {ranges:?}"
            );
        }
    }
}
