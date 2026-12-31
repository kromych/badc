//! The x86-64 frame, decoded from emitted functions: what the prologue
//! reserves and pushes, and that every exit restores it in mirror order with
//! rsp where the pops expect it.
//!
//! On System V the frame's bottom holds the callee-saved registers, pushed
//! after the `sub`. An exit is: the return value staged, the canary check,
//! `lea rsp` in a frame whose rsp moves, the pops, `leave` (or `pop rbp`
//! when the pushes were the whole frame), `ret` or the tail `jmp`. A frame
//! with no pointer is `sub rsp` (`push rax` for 8 bytes), the pushes and a
//! `sub rsp` for the outgoing-argument area, or in a body that makes no call
//! the pushes alone, and its exits are the outgoing area's `add rsp`, the
//! pops, the `add rsp` (`pop r11`) and `ret` or the tail `jmp`. Win64
//! pushes them right after rbp, ahead of the xmm saves and `lea rbp`, and
//! an exit takes `lea rsp` onto the last push, the pops and `pop rbp`. No
//! rsp-relative access and no call may sit between the first pop and the
//! exit.

#[cfg(feature = "optimizer")]
use super::codegen::text_relocs;
use super::codegen::{elf_func_symbols, function_bytes};
use super::perf_codegen::{X64Insn, x64_insns};
#[cfg(feature = "optimizer")]
use crate::badc_codegen::PrologueStep;
#[cfg(feature = "optimizer")]
use crate::{Hardening, PatchableEntry, Profiling, StackProtect, StackProtector};
use crate::{NativeOptions, Target};

/// The relocatable object of `src`.
fn object(
    src: &str,
    target: Target,
    optimize: bool,
    caps: (usize, usize),
    opts: NativeOptions,
) -> Vec<u8> {
    use crate::{CompileOptions, Compiler, OutputKind, emit_native_with_options};
    // The perf fixtures include `bench_clock.h` beside them.
    let perf = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/perf").to_string();
    let program = Compiler::with_options(
        src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(optimize)
            .with_quote_include_paths(vec![perf]),
    )
    .compile()
    .unwrap_or_else(|e| panic!("compile ({target:?}): {e}"));
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        optimize,
        ..opts
    };
    crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(caps.0, caps.1, || {
        emit_native_with_options(&program, target, opts)
    })
    .unwrap_or_else(|e| panic!("emit ({target:?}): {e}"))
}

const FULL: (usize, usize) = (usize::MAX, usize::MAX);

/// `-fno-omit-frame-pointer` (`Some(false)`) and the `-O` default, which
/// leaves a System V frame without one where the body admits it.
const FORMS: [Option<bool>; 2] = [Some(false), None];

fn with_form(omit_frame_pointer: Option<bool>) -> NativeOptions {
    NativeOptions {
        omit_frame_pointer,
        ..NativeOptions::new()
    }
}

/// `src` under `-O` with the frame pointer.
fn optimized(src: &str, target: Target) -> Vec<u8> {
    object(src, target, true, FULL, with_form(Some(false)))
}

fn insns_of(obj: &[u8], name: &str) -> Vec<X64Insn> {
    x64_insns(&function_bytes(obj, name))
}

/// The registers the target's convention has the callee preserve: rbp is
/// one where a frame with no pointer saves it as such.
fn callee_saved(target: Target) -> &'static [u8] {
    match target {
        Target::WindowsX64 => &[3, 5, 6, 7, 12, 13, 14, 15],
        _ => &[3, 5, 12, 13, 14, 15],
    }
}

/// The register of a `push` (`0x50`) or `pop` (`0x58`) of a callee-saved one.
fn stack_op(i: &X64Insn, base: u16, target: Target) -> Option<u8> {
    let r = (i.op.checked_sub(base)? as u8) | ((i.rex & 1) << 3);
    (i.op < base + 8 && callee_saved(target).contains(&r)).then_some(r)
}

/// `sub rsp, imm` / `add rsp, imm` by ModRM byte (`0xEC` / `0xC4`), and the
/// 8-byte pad a frame with no pointer takes as `push rax` / `pop r11`.
fn rsp_adjust(i: &X64Insn, modrm: u8) -> Option<u32> {
    let pad = match modrm {
        0xEC => i.op == 0x50 && i.rex == 0,
        _ => i.op == 0x5B && i.rex == 0x41,
    };
    if pad {
        return Some(8);
    }
    (matches!(i.op, 0x81 | 0x83) && i.rex_w() && i.modrm == Some(modrm)).then_some(i.imm as u32)
}

/// What a framed function's prologue reserves: the bytes of its `sub` steps
/// and the callee-saved registers it pushes, in push order, with the index
/// of the first instruction past them. `early` is the index of the return
/// the entry's test branches to ahead of the frame. A Win64 save block adds
/// its xmm saves, `(xmm, offset from rsp)`, and its size, rbp's distance
/// above the rsp it was set from (0 without the block). A frame with no
/// pointer has its `sub` take the 8 bytes `push rbp` would; on Win64 the
/// `sub` follows the pushes and the xmm saves follow it (`saves_first`), at
/// their offsets from the body's rsp.
#[derive(Debug)]
struct Frame {
    alloc: u32,
    pushes: Vec<u8>,
    xmm_saves: Vec<(u8, i64)>,
    block: i64,
    body: usize,
    early: Option<usize>,
    pointerless: bool,
    /// A frame with no pointer's outgoing-argument area, below the pushes.
    out: u32,
    saves_first: bool,
}

impl Frame {
    /// What the frame reserves below where `push rbp` leaves rsp.
    fn bytes(&self) -> u32 {
        (self.alloc + 8 * self.pushes.len() as u32 + self.out)
            .saturating_sub(8 * u32::from(self.pointerless))
    }
}

/// `None` for a function that builds no frame -- `push rbp; mov rbp, rsp`,
/// or `sub rsp` or a callee-saved push with no frame pointer -- at its
/// entry or past the test of an early return, which ends in a `jcc`.
fn frame_of(insns: &[X64Insn], target: Target) -> Option<Frame> {
    // `endbr64`, the patchable NOPs, the `-mfentry` call or its NOP.
    let entry = insns
        .iter()
        .position(|x| !matches!(x.op, 0x0F1E | 0x0F1F | 0x90 | 0xE8))?;
    // The frame record: `push rbp; mov rbp, rsp`, or Win64's `push rbp` and
    // the save block that ends in `lea rbp, [rsp + d]`.
    let record = |k: usize| {
        let sets_rbp = |m: &X64Insn| m.op == 0x89 && m.rex_w() && m.modrm == Some(0xE5);
        let lea_rbp = |m: &X64Insn| m.op == 0x8D && m.rex_w() && m.regs().0 == 5;
        let in_block = |m: &&X64Insn| {
            stack_op(m, 0x50, target).is_some()
                || rsp_adjust(m, 0xEC).is_some()
                || (m.op == 0x0F11 && m.mem_base() == Some(4))
        };
        let block = || {
            let mut rest = insns[k + 1..].iter().skip_while(in_block);
            rest.next().is_some_and(|m| sets_rbp(m) || lea_rbp(m))
        };
        insns[k].op == 0x55
            && insns[k].rex == 0
            && (insns.get(k + 1).is_some_and(sets_rbp) || target == Target::WindowsX64 && block())
    };
    let opens = |k: usize| {
        record(k)
            || rsp_adjust(&insns[k], 0xEC).is_some()
            || stack_op(&insns[k], 0x50, target).is_some()
    };
    let mut i = entry;
    let mut early = None;
    if !opens(i) {
        let test = insns[i..]
            .iter()
            .position(|x| x.op == 0xC3 || x.is_jmp() || x.is_jcc())?
            + i;
        i = test + 1;
        if !(insns[test].is_jcc() && i < insns.len() && opens(i)) {
            return None;
        }
        let to = insns[test].target();
        early = Some(
            insns
                .iter()
                .position(|x| x.at == to)
                .expect("the early return"),
        );
    }
    let sub = rsp_adjust(&insns[i], 0xEC);
    if !record(i) && target == Target::WindowsX64 {
        let mut pushes = Vec::new();
        while let Some(r) = stack_op(&insns[i], 0x50, target) {
            pushes.push(r);
            i += 1;
        }
        let alloc = rsp_adjust(&insns[i], 0xEC).unwrap_or(0);
        i += usize::from(alloc > 0);
        let mut xmm_saves = Vec::new();
        while insns[i].op == 0x0F11 && insns[i].mem_base() == Some(4) {
            xmm_saves.push((insns[i].regs().0, insns[i].disp));
            i += 1;
        }
        return Some(Frame {
            alloc,
            pushes,
            xmm_saves,
            block: 0,
            body: i,
            early,
            pointerless: true,
            out: 0,
            saves_first: true,
        });
    }
    if !record(i) {
        let alloc = sub.unwrap_or(0);
        let mut pushes = Vec::new();
        i += usize::from(sub.is_some());
        while let Some(r) = stack_op(&insns[i], 0x50, target) {
            pushes.push(r);
            i += 1;
        }
        let out = rsp_adjust(&insns[i], 0xEC).unwrap_or(0);
        return Some(Frame {
            alloc,
            pushes,
            xmm_saves: Vec::new(),
            block: 0,
            body: i + usize::from(out > 0),
            early,
            pointerless: true,
            out,
            saves_first: false,
        });
    }
    let mov = insns[i + 1];
    let (mut alloc, mut pushes, mut xmm_saves, mut block) = (0, Vec::new(), Vec::new(), 0);
    if mov.op == 0x89 && mov.rex_w() && mov.modrm == Some(0xE5) {
        i += 2;
    } else {
        // The Win64 save block.
        i += 1;
        while let Some(r) = stack_op(&insns[i], 0x50, target) {
            pushes.push(r);
            i += 1;
        }
        if let Some(n) = rsp_adjust(&insns[i], 0xEC) {
            alloc += n;
            i += 1;
        }
        while insns[i].op == 0x0F11 && insns[i].mem_base() == Some(4) {
            xmm_saves.push((insns[i].regs().0, insns[i].disp));
            i += 1;
        }
        let lea = insns[i];
        assert!(
            target == Target::WindowsX64
                && lea.op == 0x8D
                && lea.rex_w()
                && lea.regs().0 == 5
                && lea.mem_base() == Some(4),
            "push rbp without mov rbp, rsp or the Win64 block: {insns:x?}"
        );
        block = lea.disp;
        i += 1;
    }
    loop {
        let x = &insns[i];
        if let Some(n) = rsp_adjust(x, 0xEC) {
            alloc += n;
        } else if !(
            // The probe store, the register save areas stored through rbp,
            // and the `test al, al; je` around the System V vector half.
            x.op == 0xC7 && x.mem_base() == Some(4)
                || matches!(x.op, 0x89 | 0x0F11) && x.mem_base() == Some(5)
                || x.op == 0x84 && x.modrm == Some(0xC0)
                || x.op == 0x0F84
        ) {
            break;
        }
        i += 1;
    }
    while let Some(r) = stack_op(&insns[i], 0x50, target).filter(|_| block == 0) {
        pushes.push(r);
        i += 1;
    }
    Some(Frame {
        alloc,
        pushes,
        xmm_saves,
        block,
        body: i,
        early,
        pointerless: false,
        out: 0,
        saves_first: false,
    })
}

/// Indices of the instructions that leave the function: every `ret`, and a
/// `jmp` that directly follows the frame teardown, `add rsp` in a frame
/// with no pointer.
fn exits(insns: &[X64Insn], pointerless: bool) -> Vec<usize> {
    let teardown = |x: &X64Insn| match pointerless {
        true => rsp_adjust(x, 0xC4).is_some() || matches!(x.op, 0x58..=0x5F),
        false => x.op == 0xC9 || (x.op == 0x5D && x.rex == 0),
    };
    (0..insns.len())
        .filter(|&i| insns[i].op == 0xC3 || (insns[i].is_jmp() && i > 0 && teardown(&insns[i - 1])))
        .collect()
}

/// Index of the first restore pop of the exit at `e`, after checking the
/// exit's shape against `frame`.
fn check_exit(insns: &[X64Insn], e: usize, frame: &Frame, target: Target, what: &str) -> usize {
    let ctx = || format!("{what}: exit at {:#x}: {insns:x?}", insns[e].at);
    let mut t = e - 1;
    if frame.pointerless {
        // The pops leave rsp where the `sub` did; with none, or on Win64, the
        // pops end the exit.
        if frame.alloc == 0 || frame.saves_first {
            t = e;
        } else {
            assert_eq!(
                rsp_adjust(&insns[t], 0xC4),
                Some(frame.alloc),
                "teardown: {}",
                ctx()
            );
        }
    } else {
        let leave = insns[t].op == 0xC9;
        assert!(
            leave || (insns[t].op == 0x5D && insns[t].rex == 0),
            "no teardown: {}",
            ctx()
        );
        // `pop rbp` alone is right only where the pops return rsp to rbp: on
        // System V the pushes are the whole frame, past the Win64 block's pops.
        let want_leave = if frame.block > 0 {
            frame.pushes.is_empty()
        } else {
            frame.alloc > 0
        };
        assert_eq!(leave, want_leave, "teardown form: {}", ctx());
    }
    // Between the pops and the teardown: no rsp-relative operand, no stack
    // operation, no call, no branch.
    let mut j = t;
    while j > frame.body && stack_op(&insns[j - 1], 0x58, target).is_none() {
        let x = &insns[j - 1];
        if x.op == 0xC3 || x.is_jmp() || frame.pushes.is_empty() {
            break;
        }
        assert!(
            x.mem_base() != Some(4) && !matches!(x.op, 0x50..=0x5F | 0xE8),
            "rsp used after the restore: {}",
            ctx()
        );
        j -= 1;
    }
    let mut pops = Vec::new();
    while j > frame.body
        && let Some(r) = stack_op(&insns[j - 1], 0x58, target)
    {
        pops.push(r);
        j -= 1;
    }
    // Collected from the teardown backwards, the pops read as the pushes.
    assert_eq!(pops, frame.pushes, "restore order: {}", ctx());
    if frame.saves_first && frame.alloc > 0 {
        assert_eq!(
            rsp_adjust(&insns[j - 1], 0xC4),
            Some(frame.alloc),
            "teardown: {}",
            ctx()
        );
        j -= 1;
    }
    // The outgoing area goes first.
    if frame.out > 0 {
        assert_eq!(
            rsp_adjust(&insns[j - 1], 0xC4),
            Some(frame.out),
            "outgoing area: {}",
            ctx()
        );
        j -= 1;
    }
    j
}

/// Check every exit of every framed function of `obj`. Returns how many
/// functions push a callee-saved register.
fn check_object(obj: &[u8], target: Target, what: &str) -> usize {
    let mut saving = 0;
    for (name, _) in elf_func_symbols(obj) {
        let insns = insns_of(obj, &name);
        let what = format!("{what} {name}");
        let Some(frame) = frame_of(&insns, target) else {
            let pushes = insns.iter().any(|x| stack_op(x, 0x50, target).is_some());
            assert!(!pushes, "{what}: a frameless function pushes: {insns:x?}");
            continue;
        };
        saving += usize::from(!frame.pushes.is_empty());
        // An early return leaves without the frame, with nothing to restore.
        let exits: Vec<usize> = exits(&insns, frame.pointerless)
            .into_iter()
            .filter(|&e| frame.early.is_none_or(|at| e < at))
            .collect();
        for &e in &exits {
            check_exit(&insns, e, &frame, target, &what);
        }
        // Every pop of a callee-saved register belongs to an exit; a frame
        // record's rbp is no such register.
        let pops = insns[frame.body..]
            .iter()
            .filter_map(|x| stack_op(x, 0x58, target))
            .filter(|&r| r != 5 || frame.pointerless)
            .count();
        assert_eq!(pops, exits.len() * frame.pushes.len(), "{what}: {insns:x?}");
    }
    saving
}

const SOURCES: &[&str] = &[
    include_str!("../../../tests/perf/qsort.c"),
    include_str!("../../../tests/perf/sieve.c"),
    include_str!("../../../tests/perf/munchausen.c"),
    include_str!("../../../tests/fixtures/c/fib.c"),
    include_str!("../../../tests/fixtures/c/perf_loop_shapes.c"),
];

/// Every exit of every function restores what the prologue pushed, on both
/// conventions, at both levels, with and without the frame pointer, and
/// with the banks capped so that values, return values among them, spill.
#[test]
fn every_exit_mirrors_the_prologue() {
    let mut saving = 0;
    for target in [Target::LinuxX64, Target::WindowsX64] {
        for (optimize, form) in [(true, Some(false)), (true, None), (false, None)] {
            if optimize && !cfg!(feature = "optimizer") {
                continue;
            }
            for caps in [FULL, (2, 2), (1, 1)] {
                for (n, src) in SOURCES.iter().enumerate() {
                    let obj = object(src, target, optimize, caps, with_form(form));
                    let what =
                        format!("{target:?} -O={optimize} {form:?} caps={caps:?} source {n}");
                    saving += check_object(&obj, target, &what);
                }
            }
        }
    }
    // Without the optimizer only the default unoptimized frame is exercised.
    let minimum = if cfg!(feature = "optimizer") { 100 } else { 50 };
    assert!(
        saving > minimum,
        "{saving} functions with saves: the corpus is too thin"
    );
}

/// Win64 grants no red zone: a frame with no pointer keeps a register its
/// lowering borrows -- rax and rdx around a division here -- in a slot
/// inside the frame, which the store and the reload around the borrow
/// share, and no instruction addresses below rsp. With the banks full and
/// capped, so that more values are live across each borrow.
#[test]
#[cfg(feature = "optimizer")]
fn win64_keeps_borrowed_registers_inside_the_frame() {
    let src = include_str!("../../../tests/fixtures/c/frame_without_pointer_borrows.c");
    let target = Target::WindowsX64;
    let mut kept = 0;
    for caps in [FULL, (2, 2)] {
        let obj = object(src, target, true, caps, NativeOptions::new());
        for (name, _) in elf_func_symbols(&obj) {
            let insns = insns_of(&obj, &name);
            let Some(frame) = frame_of(&insns, target) else {
                continue;
            };
            for x in &insns {
                let below = x.mem_base() == Some(4) && x.disp < 0;
                assert!(!below, "{name} {caps:?}: below rsp: {insns:x?}");
            }
            if !frame.saves_first {
                continue;
            }
            // `mov [rsp + d], r` and `mov r, [rsp + d]` of rax or rdx around
            // a `div` or `idiv`.
            let slot = |x: &X64Insn, op: u16| {
                (x.op == op && x.rex_w() && x.mem_base() == Some(4) && x.regs().0 & !2 == 0)
                    .then_some((x.regs().0, x.disp))
            };
            for (i, x) in insns.iter().enumerate() {
                let divides = |y: &X64Insn| y.op == 0xF7 && y.regs().0 >= 6;
                let Some(at) = slot(x, 0x89) else { continue };
                let rest = &insns[i + 1..];
                let Some(d) = rest.iter().position(divides) else {
                    continue;
                };
                kept += usize::from(rest[d..].iter().any(|y| slot(y, 0x8B) == Some(at)));
            }
        }
    }
    assert!(
        kept > 0,
        "no register kept around a division in a frame slot"
    );
}

/// `-mno-red-zone` stores nothing below rsp. A frame with no pointer keeps
/// a register its lowering borrows in a keep slot inside the frame, as with
/// the red zone the function keeps no frame pointer.
#[test]
#[cfg(feature = "optimizer")]
fn no_red_zone_keeps_borrowed_registers_inside_the_frame() {
    const SRC: &str = "long h(long);\n\
        long one(long a, long b) { long t = h(a); return t / b + t % (a | 1) + (a << (b & 7)); }\n";
    let target = Target::LinuxX64;
    let below = |i: &X64Insn| i.mem_base() == Some(4) && i.disp < 0;
    let moves_rsp = |i: &X64Insn| i.op == 0x8D && i.regs().0 == 4;
    let opts = NativeOptions {
        red_zone: false,
        ..with_form(None)
    };
    let obj = object(SRC, target, true, FULL, opts);
    let insns = insns_of(&obj, "one");
    let frame = frame_of(&insns, target).expect("a frame");
    assert!(frame.pointerless, "{insns:x?}");
    let off = |i: &X64Insn| below(i) || moves_rsp(i);
    assert!(!insns.iter().any(off), "{insns:x?}");
}

/// A call that passes arguments in memory -- past the six integer
/// registers, or a `long double`, which System V passes in memory, to a
/// variadic library function -- stores them at the bottom of its caller's
/// outgoing-argument area, rsp unmoved; a frame with no such call has none.
#[test]
#[cfg(feature = "optimizer")]
fn memory_arguments_go_to_the_outgoing_area() {
    const SRC: &str = "#include <stdio.h>\n\
        long seven(long, long, long, long, long, long, long);\n\
        long many(long a) { return seven(a, a, a, a, a, a, a) + 1; }\n\
        void ld(long double x) { fprintf(stderr, \"%Lg\", x); fflush(stderr); }\n\
        void d(double x) { fprintf(stderr, \"%g\", x); fflush(stderr); }\n";
    let target = Target::LinuxX64;
    let obj = object(SRC, target, true, FULL, NativeOptions::new());
    for (name, out) in [("many", 16), ("ld", 16), ("d", 0)] {
        let insns = insns_of(&obj, name);
        let frame = frame_of(&insns, target).expect("a frame");
        assert!(frame.pointerless, "{name}: {insns:x?}");
        assert_eq!(frame.out, out, "{name}: {insns:x?}");
        let call = (insns.iter()).position(|i| i.op == 0xE8).expect("a call");
        let moves = |i: &X64Insn| rsp_adjust(i, 0xEC).is_some() || rsp_adjust(i, 0xC4).is_some();
        assert!(
            !insns[frame.body..call].iter().any(moves),
            "{name}: {insns:x?}"
        );
        if out > 0 {
            let stores_at_rsp = |i: &X64Insn| i.mem_base() == Some(4) && i.disp == 0;
            assert!(
                insns[frame.body..call].iter().any(stores_at_rsp),
                "{name}: {insns:x?}"
            );
        }
    }
}

/// A frame with no pointer that holds its pushes alone reads the first
/// stack parameter just past them and the return address, whatever their
/// count, the save area's rounding to 16 aside.
#[test]
#[cfg(feature = "optimizer")]
fn stack_parameters_are_read_past_the_pushes_alone() {
    const SRC: &str = "long seven(long a0, long a1, long a2, long a3, long a4, long a5, long a6,\n\
        long a7, signed char c, short s, int i) {\n\
        long t = c > 0 ? s * 3 : i - 1;\n\
        long u = a6 * a7, w = a6 ^ a7;\n\
        return a6 + t * 5 + c + a0 + a1 + a2 + a3 + a4 + a5 + a7 + u * (w + t) + (u ^ a0); }\n";
    let target = Target::LinuxX64;
    let obj = object(SRC, target, true, FULL, NativeOptions::new());
    let insns = insns_of(&obj, "seven");
    let frame = frame_of(&insns, target).expect("a frame");
    assert!(frame.pointerless && frame.alloc == 0, "{insns:x?}");
    let first = (insns.iter())
        .filter(|i| i.op == 0x8B && i.mem_base() == Some(4))
        .map(|i| i.disp)
        .min();
    assert_eq!(first, Some(8 * frame.pushes.len() as i64 + 8), "{insns:x?}");
}

/// A frame with no pointer gives rbp out as a sixth callee-saved register,
/// which its prologue pushes and each exit pops as any other; with the
/// frame pointer, rbp holds the frame record alone.
#[test]
#[cfg(feature = "optimizer")]
fn a_frame_with_no_pointer_gives_rbp_out() {
    const SRC: &str = "long leaf6(long, long, long, long, long, long);\n\
        long mid6(long a, long b, long c, long d, long e, long f) {\n\
        long x = leaf6(f, e, d, c, b, a);\n\
        return x + a * 3 + b * 5 + c * 7 + d * 11 + e * 13 + f * 17; }\n";
    let target = Target::LinuxX64;
    for (form, saves_rbp) in [(None, true), (Some(false), false)] {
        let insns = insns_of(&object(SRC, target, true, FULL, with_form(form)), "mid6");
        let frame = frame_of(&insns, target).expect("a frame");
        assert_eq!(frame.pointerless, saves_rbp, "{form:?}: {insns:x?}");
        assert_eq!(frame.pushes.contains(&5), saves_rbp, "{form:?}: {insns:x?}");
        for e in exits(&insns, frame.pointerless) {
            check_exit(&insns, e, &frame, target, "mid6");
        }
    }
}

/// Of six register parameters only the one whose address the body takes
/// is read from memory: it alone keeps a cell, and the others' debug
/// locations name no home.
#[test]
#[cfg(feature = "optimizer")]
fn only_a_parameter_read_from_memory_keeps_a_cell() {
    use crate::{CompileOptions, Compiler, OutputKind};
    const SRC: &str = "void sink(long *);\n\
        long six(long a, long b, long c, long d, long e, long g) {\n\
        sink(&a); return a + b + c + d + e + g; }\n";
    let target = Target::LinuxX64;
    let program = Compiler::with_options(
        SRC.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_optimize(true),
    )
    .compile()
    .expect("compile");
    let opts = NativeOptions {
        output_kind: OutputKind::Relocatable,
        frame_larger_than: Some(0),
        ..NativeOptions::new().with_optimize()
    };
    let build = crate::badc_codegen::lower_for(&program, target, opts).expect("lower");
    let report = (build.diagnostics.iter())
        .find(|d| d.text.contains("function `six`"))
        .expect("a frame report");
    assert!(
        report.text.contains("16 in parameter cells"),
        "{}",
        report.text
    );
    let homes: Vec<bool> = (build.param_frame_offsets.values().next())
        .expect("homes")
        .iter()
        .map(Option::is_some)
        .collect();
    assert_eq!(homes, [true, false, false, false, false, false]);
}

/// Kept out of its own recursive calls, which would add levels to its frame.
const FIB: &str = "__attribute__((noinline)) long fib(int n) { if (n < 2) return n; return fib(n - 1) + fib(n - 2); }\n";

/// The pushes are the whole frame of `fib`: no `sub`, and `pop rbp` in place
/// of `leave`.
#[test]
#[cfg(feature = "optimizer")]
fn pushes_alone_make_the_frame() {
    let insns = insns_of(&optimized(FIB, Target::LinuxX64), "fib");
    let frame = frame_of(&insns, Target::LinuxX64).expect("a frame");
    assert_eq!((frame.alloc, frame.pushes.len()), (0, 2), "{insns:x?}");
    let early = frame
        .early
        .expect("the base case returns ahead of the frame");
    let e = *exits(&insns, false)
        .iter()
        .rfind(|&&e| e < early)
        .expect("an exit");
    assert_eq!(insns[e - 1].op, 0x5D, "{insns:x?}");
    check_exit(&insns, e, &frame, Target::LinuxX64, "fib");
}

/// An odd number of pushes keeps the frame a multiple of 16: the `sub`
/// carries the pad.
#[test]
#[cfg(feature = "optimizer")]
fn an_odd_push_count_keeps_the_frame_aligned() {
    const SRC: &str = "long h(long);\nlong one(long a) { return h(a) + a; }\n";
    for (target, form) in [
        (Target::LinuxX64, Some(false)),
        (Target::LinuxX64, None),
        (Target::WindowsX64, None),
    ] {
        let insns = insns_of(&object(SRC, target, true, FULL, with_form(form)), "one");
        let frame = frame_of(&insns, target).expect("a frame");
        assert_eq!(frame.pushes.len(), 1, "{target:?}: {insns:x?}");
        assert_eq!(frame.bytes() % 16, 0, "{target:?}: {frame:?}");
    }
}

/// A framed Win64 frame keeps its calls' windows -- the home area and the
/// stack arguments -- in an outgoing area its prologue reserves, as a frame
/// with no pointer does: no instruction past the prologue moves rsp by an
/// immediate, at -O0 and with the frame pointer kept under -O. A frame a VLA
/// moves rsp in opens a window around each call.
#[test]
fn a_framed_win64_frame_reserves_its_outgoing_area() {
    const SRC: &str = "long h(long); long six(long, long, long, long, long, long);\n\
        long calls(long a, long b) {\n\
            long t = h(a), u = six(a, b, t, a, b, t);\n\
            return h(t + u) + a + b;\n\
        }\n\
        long vla(long n) { long a[n]; a[0] = n; return h(a[0]) + h(n); }\n";
    let target = Target::WindowsX64;
    let moves = |x: &X64Insn| {
        matches!(x.op, 0x81 | 0x83) && x.rex_w() && matches!(x.modrm, Some(0xEC | 0xC4))
    };
    for (optimize, form) in [(false, None), (true, Some(false))] {
        if optimize && !cfg!(feature = "optimizer") {
            continue;
        }
        let obj = object(SRC, target, optimize, FULL, with_form(form));
        let insns = insns_of(&obj, "calls");
        let frame = frame_of(&insns, target).expect("a frame");
        assert!(!frame.pointerless, "{insns:x?}");
        assert!(
            !insns[frame.body..].iter().any(moves),
            "-O={optimize}: {insns:x?}"
        );
        // The home area and `six`'s two stack arguments.
        assert!(frame.alloc >= 48, "-O={optimize}: {frame:?}");
        let insns = insns_of(&obj, "vla");
        let frame = frame_of(&insns, target).expect("a frame");
        assert!(
            insns[frame.body..].iter().any(moves),
            "-O={optimize}: {insns:x?}"
        );
    }
}

/// A frame whose rsp moves re-establishes rsp ahead of the pops: on System V
/// `rsp = rbp - frame`, the `sub` plus the pushes below rbp; on Win64 the
/// last push, `rbp - 8 * pushes`, as every Win64 exit does.
#[test]
#[cfg(feature = "optimizer")]
fn a_dynamic_frame_resets_rsp_ahead_of_the_pops() {
    const SRC: &str = "long h(long *, long);\n\
        long vla(long n, long m) { long a[n]; a[0] = m; return h(a, n) + m + n; }\n";
    for target in [Target::LinuxX64, Target::WindowsX64] {
        let insns = insns_of(&optimized(SRC, target), "vla");
        let frame = frame_of(&insns, target).expect("a frame");
        assert!(!frame.pushes.is_empty(), "{target:?}: {insns:x?}");
        let below = match target {
            Target::WindowsX64 => 8 * frame.pushes.len() as i64,
            _ => i64::from(frame.bytes()),
        };
        for e in exits(&insns, frame.pointerless) {
            let first_pop = check_exit(&insns, e, &frame, target, "vla");
            let lea = insns[first_pop - 1];
            // `lea rsp, [rbp + disp]`.
            assert!(
                lea.op == 0x8D && lea.rex == 0x48 && lea.regs().0 == 4 && lea.mem_base() == Some(5),
                "{target:?}: no lea rsp ahead of the pops: {insns:x?}"
            );
            assert_eq!(lea.disp, -below, "{target:?}: {insns:x?}");
        }
    }
}

/// The canary check can call `__stack_chk_fail`, so it runs ahead of the
/// pops, where rsp is 16-aligned: each exit is check, scratch clear, pops.
#[test]
#[cfg(feature = "optimizer")]
fn the_canary_is_checked_ahead_of_the_pops() {
    const SRC: &str = "void snk(char *); long h(long);\n\
        long guarded(long a) { char b[24]; snk(b); return h(a) + a + b[0]; }\n";
    for form in FORMS {
        let opts = NativeOptions {
            stack_protect: StackProtect {
                mode: StackProtector::Strong,
                ..StackProtect::OFF
            },
            ..with_form(form)
        };
        let target = Target::LinuxX64;
        let obj = object(SRC, target, true, FULL, opts);
        let insns = insns_of(&obj, "guarded");
        let frame = frame_of(&insns, target).expect("a frame");
        assert_eq!(frame.pushes.len() % 2, 1, "an odd push count: {insns:x?}");
        let fails: Vec<u64> = text_relocs(&obj)
            .into_iter()
            .filter(|(_, n, _)| n == "__stack_chk_fail")
            .map(|(at, _, _)| at)
            .collect();
        let exits = exits(&insns, frame.pointerless);
        assert_eq!(fails.len(), exits.len(), "one check per exit");
        for e in exits {
            let first_pop = check_exit(&insns, e, &frame, target, "guarded");
            // `xor r11d, r11d`, the scratch clear that ends the check.
            let clear = insns[first_pop - 1];
            assert!(
                clear.op == 0x31 && clear.rex == 0x45 && clear.modrm == Some(0xDB),
                "{form:?}: the check does not end at the pops: {insns:x?}"
            );
        }
    }
}

/// Win64 saves the non-volatile xmms the allocator assigned at the bottom
/// of the save block: the `movups` stores follow the pushes and the pad,
/// at `16 * k` from rsp, ahead of `lea rbp`, which puts rbp `block` above
/// that rsp; every exit reloads them through rbp from the same slots
/// ahead of the pops.
#[test]
#[cfg(feature = "optimizer")]
fn win64_xmm_saves_sit_in_the_save_block() {
    const SRC: &str = "double g(double); long h(long);\n\
        double mixed(double a, long n) { long t = h(n); return g(a) * a + (double)(t + n); }\n";
    let target = Target::WindowsX64;
    let insns = insns_of(&optimized(SRC, target), "mixed");
    let frame = frame_of(&insns, target).expect("a frame");
    assert!(!frame.pushes.is_empty(), "{insns:x?}");
    let saves = &frame.xmm_saves;
    assert!(!saves.is_empty(), "no xmm save in the block: {insns:x?}");
    for (k, &(r, disp)) in saves.iter().enumerate() {
        assert!((6..=15).contains(&r), "{insns:x?}");
        assert_eq!(disp, 16 * k as i64, "{insns:x?}");
    }
    let pushed = 8 * frame.pushes.len() as i64;
    assert_eq!(
        frame.block,
        ((pushed + 15) & !15) + 16 * saves.len() as i64,
        "{frame:?}"
    );
    let reload = |x: &X64Insn| {
        (x.op == 0x0F10 && x.mem_base() == Some(5)).then_some((x.regs().0, x.disp + frame.block))
    };
    for e in exits(&insns, frame.pointerless) {
        let first_pop = check_exit(&insns, e, &frame, target, "mixed");
        // `lea rsp`, and the reloads ahead of it.
        let at = first_pop - 1;
        let loads: Vec<(u8, i64)> = insns[at - saves.len()..at]
            .iter()
            .filter_map(reload)
            .collect();
        assert_eq!(&loads, saves, "{insns:x?}");
    }
    // System V has no non-volatile xmm: the same source saves none.
    let sysv = insns_of(&optimized(SRC, Target::LinuxX64), "mixed");
    let frame = frame_of(&sysv, Target::LinuxX64).expect("a frame");
    assert!(frame.xmm_saves.is_empty() && frame.block == 0, "{sysv:x?}");
    assert!(sysv[frame.body].op != 0x0F11, "{sysv:x?}");
}

/// A Win64 function whose FP values live across calls holds them in
/// xmm6..xmm15, one `movups` save per register; a leaf FP function whose
/// values fit xmm0..xmm3 builds no frame.
#[test]
#[cfg(feature = "optimizer")]
fn win64_fp_values_live_across_calls_take_the_callee_saved_xmms() {
    const SRC: &str = "double g(double);\n\
        double f(double a, double b, double c) {\n\
            double s = a + b + c;\n\
            double t = g(a) + b;\n\
            return s + g(t) + c;\n\
        }\n\
        double leaf(double a, double b) { return a * b + a + b; }\n\
        double sink;\n\
        double leaf4(double a, double b, double c, double d) {\n\
            double t = a * b + c;\n\
            sink = t;\n\
            return t * d;\n\
        }\n";
    let target = Target::WindowsX64;
    let saves = |name: &str| -> Vec<(u8, i64)> {
        let insns = insns_of(&optimized(SRC, target), name);
        frame_of(&insns, target).map_or(Vec::new(), |f| f.xmm_saves)
    };
    let f_saves = saves("f");
    assert!(!f_saves.is_empty(), "f spills its live-across-call values");
    assert!(
        f_saves.iter().all(|&(r, _)| (6..=15).contains(&r)),
        "f saves a volatile xmm: {f_saves:?}"
    );
    for leaf in ["leaf", "leaf4"] {
        let leaf_insns = insns_of(&optimized(SRC, target), leaf);
        assert!(
            frame_of(&leaf_insns, target).is_none(),
            "{leaf} builds a frame: {leaf_insns:x?}"
        );
    }
}

/// A tail call marshals its arguments, then restores and tears the frame
/// down as a return does, and leaves through `jmp`.
#[test]
#[cfg(feature = "optimizer")]
fn a_tail_jump_pops_what_the_prologue_pushed() {
    const SRC: &str = "long h(long);\n\
        __attribute__((noinline)) long g(long a, long b) { return h(a) + b; }\n\
        long tail(long a, long b) { long t = h(a); return g(t + b, b); }\n";
    for (target, form) in [
        (Target::LinuxX64, Some(false)),
        (Target::LinuxX64, None),
        (Target::WindowsX64, None),
    ] {
        let insns = insns_of(&object(SRC, target, true, FULL, with_form(form)), "tail");
        let frame = frame_of(&insns, target).expect("a frame");
        assert!(!frame.pushes.is_empty(), "{target:?}: {insns:x?}");
        let exits = exits(&insns, frame.pointerless);
        // Win64 lowers no tail call here; its exits are returns.
        assert!(
            target == Target::WindowsX64 || exits.iter().any(|&e| insns[e].is_jmp()),
            "{target:?}: no tail jump: {insns:x?}"
        );
        for e in exits {
            check_exit(&insns, e, &frame, target, "tail");
        }
    }
}

/// A promoted aggregate's lifetime marker after the call keeps the tail jump.
#[test]
#[cfg(feature = "optimizer")]
fn a_lifetime_marker_after_the_call_keeps_the_tail_jump() {
    const SRC: &str = "struct p { long a, b; };\n\
        __attribute__((noinline)) long g(long v) { return v * 3; }\n\
        long f(long x) { struct p q = { x, x + 1 }; return g(q.a + q.b); }\n";
    let insns = insns_of(&optimized(SRC, Target::LinuxX64), "f");
    // With no other call, the function keeps no frame to tear down first.
    assert!(
        insns.last().is_some_and(X64Insn::is_jmp)
            || exits(&insns, false).iter().any(|&e| insns[e].is_jmp()),
        "{insns:x?}"
    );
}

/// A frame realigned for an over-aligned object has rsp below the saves, so
/// a tail jump out of it resets rsp as a return does. The object is
/// volatile, which keeps it in memory, and its address is not taken, which
/// is what admits the tail call.
#[test]
#[cfg(feature = "optimizer")]
fn a_tail_jump_out_of_a_realigned_frame_resets_rsp() {
    const SRC: &str = "long h(long);\n\
        __attribute__((noinline)) long g(long a) { return h(a) * 3; }\n\
        long f(long a) { _Alignas(64) volatile long x = a; x += h(a); return g(x + a); }\n";
    let target = Target::LinuxX64;
    let insns = insns_of(&optimized(SRC, target), "f");
    let frame = frame_of(&insns, target).expect("a frame");
    assert!(!frame.pushes.is_empty(), "{insns:x?}");
    // `and rsp, -64`.
    let realigns = |x: &X64Insn| x.op == 0x83 && x.modrm == Some(0xE4) && x.imm == -64;
    assert!(insns.iter().any(realigns), "{insns:x?}");
    let exits = exits(&insns, frame.pointerless);
    assert!(exits.iter().any(|&e| insns[e].is_jmp()), "{insns:x?}");
    for e in exits {
        let first_pop = check_exit(&insns, e, &frame, target, "f");
        let lea = insns[first_pop - 1];
        assert!(
            lea.op == 0x8D && lea.regs().0 == 4 && lea.mem_base() == Some(5),
            "no lea rsp ahead of the pops: {insns:x?}"
        );
        assert_eq!(lea.disp, -i64::from(frame.bytes()), "{insns:x?}");
    }
    // Not volatile, the object is promoted: nothing is left in the region
    // and the frame is not realigned.
    let promoted = SRC.replace("volatile ", "");
    let insns = insns_of(&optimized(&promoted, target), "f");
    assert!(!insns.iter().any(realigns), "{insns:x?}");
}

/// At a call rsp has the alignment of the most aligned stack argument (System
/// V AMD64 3.2.3), so a frame with a call that needs more than 16 bytes aligns
/// rsp once, in its prologue.
#[test]
fn a_call_aligns_rsp_to_its_stack_arguments() {
    let target = Target::LinuxX64;
    let aligned_to = |src: &str, optimize: bool| {
        let insns = insns_of(
            &object(src, target, optimize, FULL, NativeOptions::new()),
            "f",
        );
        // `and rsp, imm8`.
        let ands = insns
            .iter()
            .filter(|x| x.op == 0x83 && x.modrm == Some(0xE4));
        ands.map(|x| -x.imm).collect::<Vec<_>>()
    };
    const BOX: &str = "typedef struct { _Alignas(N) long long v[16]; } box;\n\
        void take(long long, box);\n\
        void f(const box *p) { take(1, *p); }\n";
    for optimize in [false, true] {
        for align in [8, 16, 32, 64, 128] {
            let src = BOX.replace('N', &align.to_string());
            let want: &[i64] = if align > 16 { &[align] } else { &[] };
            assert_eq!(aligned_to(&src, optimize), want, "{align} {optimize}");
        }
    }
    // The ninth 32-byte vector goes on the stack; eight are in registers.
    const VECTORS: &str = "typedef float v8f __attribute__((vector_size(32)));\n\
        void eight(v8f, v8f, v8f, v8f, v8f, v8f, v8f, v8f);\n\
        void nine(v8f, v8f, v8f, v8f, v8f, v8f, v8f, v8f, v8f);\n\
        void any(int, ...);\n\
        void f(const v8f *p) { CALL; }\n";
    for (call, want) in [
        ("eight(*p, *p, *p, *p, *p, *p, *p, *p)", &[] as &[i64]),
        ("nine(*p, *p, *p, *p, *p, *p, *p, *p, *p)", &[32]),
        ("any(1, *p)", &[32]),
    ] {
        let src = VECTORS.replace("CALL", call);
        assert_eq!(aligned_to(&src, true), want, "{call}");
    }
}

/// A return value that spilled is read through rsp, so ahead of the pops.
/// With the banks capped, `r` lives across the loop's calls with nothing
/// reading it there, and is returned from its slot.
#[test]
#[cfg(feature = "optimizer")]
fn a_spilled_return_value_is_read_ahead_of_the_pops() {
    const SRC: &str = "long h(long);\n\
        long keep(long a, long b) { long x = h(a); long y = h(b); h(x + y); return y; }\n\
        long cold(long a, long n) { long r = h(a); long s = 0;\n\
            for (long i = 0; i < n; i++) s += h(i + s) + i;\n\
            h(s); return r; }\n";
    let target = Target::LinuxX64;
    let mut from_a_slot = 0;
    for (caps, form) in [(1, 1), (2, 2)]
        .into_iter()
        .flat_map(|c| FORMS.map(|f| (c, f)))
    {
        let obj = object(SRC, target, true, caps, with_form(form));
        for name in ["keep", "cold"] {
            let insns = insns_of(&obj, name);
            let frame = frame_of(&insns, target).expect("a frame");
            assert!(!frame.pushes.is_empty(), "{name}: {insns:x?}");
            for e in exits(&insns, frame.pointerless) {
                let first_pop = check_exit(&insns, e, &frame, target, name);
                // `mov rax, [rsp + disp]` directly ahead of the pops.
                let load = insns[first_pop - 1];
                from_a_slot += usize::from(
                    load.op == 0x8B && load.regs().0 == 0 && load.mem_base() == Some(4),
                );
            }
        }
    }
    assert!(from_a_slot > 0, "no configuration returned a spilled value");
}

/// A small aggregate returned in registers is read through its address
/// ahead of the epilogue, whose rsp reset and pops leave an object in the
/// alloca region below rsp. The forms the epilogue itself gathers (an x87
/// long double, two floats in one eightbyte, a union, a float beside an
/// int) and those the tape gathers (a double beside a long, twelve bytes).
#[test]
#[cfg(feature = "optimizer")]
fn a_returned_aggregate_is_read_ahead_of_the_epilogue() {
    const SRC: &str = "struct L { long double x; };\n\
        struct F2 { float a, b; };\n\
        union U { long l; double d; };\n\
        struct FI { float f; int i; };\n\
        struct M { double d; long l; };\n\
        struct C { char c[12]; };\n\
        void init(void *p, long n);\n\
        #define BODY(T) T *p = (T *)__builtin_alloca(sizeof *p * (unsigned long)n); \\\n\
            long x = n * 3; init(p, n); init(p, x); return p[n - 1];\n\
        struct L fl(long n) { BODY(struct L) }\n\
        struct F2 ff(long n) { BODY(struct F2) }\n\
        union U fu(long n) { BODY(union U) }\n\
        struct FI fi(long n) { BODY(struct FI) }\n\
        struct M fm(long n) { BODY(struct M) }\n\
        struct C fc(long n) { BODY(struct C) }\n";
    let in_registers: [(Target, &[&str]); 2] = [
        (Target::LinuxX64, &["fl", "ff", "fu", "fi", "fm", "fc"]),
        (Target::WindowsX64, &["fl", "ff", "fu", "fi"]),
    ];
    for (target, names) in in_registers {
        let obj = optimized(SRC, target);
        for name in names {
            let insns = insns_of(&obj, name);
            let frame = frame_of(&insns, target).expect("a frame");
            assert!(!frame.pushes.is_empty(), "{target:?} {name}: {insns:x?}");
            for e in exits(&insns, frame.pointerless) {
                let reset = check_exit(&insns, e, &frame, target, name) - 1;
                // `lea rsp, [rbp + disp]`, then nothing reads through another base.
                let late = insns[reset..e]
                    .iter()
                    .filter(|x| x.mem_base().is_some_and(|b| b != 4 && b != 5))
                    .count();
                assert!(
                    insns[reset].op == 0x8D && insns[reset].regs().0 == 4 && late == 0,
                    "{target:?} {name}: {late} reads past the reset: {insns:x?}"
                );
            }
        }
    }
}

/// The link path's decoder over `name` of `obj`, with the window the
/// structured record implies.
fn decoded(obj: &[u8], name: &str) -> (crate::badc_codegen::FnUnwind, Vec<u8>) {
    let code = function_bytes(obj, name);
    let n = code.len() as u32;
    let uw = crate::badc_codegen::decode_x86_64_prologue_unwind(&code, 0, n, n, 0);
    (uw, code)
}

/// The entry instructions that precede `push rbp` -- `endbr64`, the
/// patchable NOPs, the `-mfentry` call -- and the `-pg` call that follows
/// the pushes leave the prologue readable by the link path's decoder.
#[test]
#[cfg(feature = "optimizer")]
fn the_prologue_decoder_reads_a_frame_with_pushes_behind_every_entry_form() {
    const SRC: &str = "long h(long); void snk(char *);\n\
        long one(long a) { char b[40]; snk(b); return h(a) + a + b[0]; }\n";
    let profiling = |fentry| Profiling {
        enabled: true,
        fentry,
        record_mcount: false,
        nop_mcount: false,
    };
    let forms = [
        ("plain", with_form(Some(false))),
        ("no frame pointer", NativeOptions::new()),
        (
            "patchable + endbr64",
            NativeOptions {
                patchable_function_entry: PatchableEntry { nops: 3, before: 1 },
                hardening: Hardening {
                    cf_protection_branch: true,
                    ..Hardening::NONE
                },
                ..with_form(Some(false))
            },
        ),
        (
            "-pg -mfentry",
            NativeOptions {
                profiling: profiling(true),
                ..with_form(Some(false))
            },
        ),
        (
            "-pg",
            NativeOptions {
                profiling: profiling(false),
                ..with_form(Some(false))
            },
        ),
    ];
    for target in [Target::LinuxX64, Target::WindowsX64] {
        for (what, opts) in forms.clone() {
            // PE/COFF has no patchable entries and no profiling calls.
            if target == Target::WindowsX64 && !matches!(what, "plain" | "no frame pointer") {
                continue;
            }
            let obj = object(SRC, target, true, FULL, opts);
            let (uw, code) = decoded(&obj, "one");
            let insns = x64_insns(&code);
            let frame = frame_of(&insns, target).expect("a frame");
            assert!(!uw.leaf, "{target:?} {what}: {code:02x?}");
            assert!(!frame.pushes.is_empty());
            let allocs: Vec<(u32, u32)> = (uw.steps.iter())
                .filter_map(|&(at, s)| match s {
                    PrologueStep::Alloc(n) => Some((at, n)),
                    _ => None,
                })
                .collect();
            let alloc: u32 = allocs.iter().map(|a| a.1).sum();
            assert_eq!(alloc, frame.alloc, "{target:?} {what}: {code:02x?}");
            if frame.block == 0 && !frame.saves_first {
                // The described allocation ends where the System V pushes begin.
                let push = insns[frame.body - frame.pushes.len()];
                assert_eq!(allocs[0].0 as usize, push.at, "{target:?} {what}");
            } else {
                let pushes: Vec<u8> = (uw.steps.iter())
                    .filter_map(|&(_, s)| match s {
                        PrologueStep::Push(r) if r != 5 => Some(r),
                        _ => None,
                    })
                    .collect();
                assert_eq!(pushes, frame.pushes, "{target:?} {what}: {code:02x?}");
            }
            for e in exits(&insns, frame.pointerless) {
                check_exit(&insns, e, &frame, target, what);
            }
            if what == "-pg" {
                // `call mcount` with the frame complete: rsp is 16-aligned.
                assert_eq!(insns[frame.body].op, 0xE8, "{target:?}: {insns:x?}");
                assert_eq!(frame.bytes() % 16, 0);
            }
        }
    }
}
