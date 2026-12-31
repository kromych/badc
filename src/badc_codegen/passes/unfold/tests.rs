use super::*;
use crate::badc_codegen::ir::eval;
use crate::badc_codegen::passes::{narrow, simplify_branches};
use crate::badc_codegen::ssa::{mem2reg, shadow};
use alloc::string::String;

/// The functions of `src` with their locals as values, before and after the pass.
fn unfolded(src: &str) -> [Vec<FunctionSsa>; 2] {
    let target = crate::Target::LinuxX64;
    let program = crate::Compiler::with_target(
        alloc::format!("{src}int main(void) {{ return 0; }}"),
        target,
    )
    .compile()
    .expect("compile");
    let mut funcs = shadow::produce_ssa_funcs(&program, target, false, true).expect("ssa");
    for f in &mut funcs {
        mem2reg::run(f);
        simplify_branches::run_in_line(f);
    }
    let before = funcs.clone();
    run(&mut funcs, &program, |_| true);
    [before, funcs]
}

/// Runs the function at `entry`, and counts the calls that it makes.
fn call(funcs: &[FunctionSsa], entry: usize, args: &[i64], calls: &mut usize) -> i64 {
    let f = funcs
        .iter()
        .find(|f| f.ent_pc == entry)
        .expect("a function");
    let mut values = alloc::vec![0i64; f.insts.len()];
    let (mut from, mut at) = (0, 0);
    loop {
        let block = &f.blocks[at as usize];
        for v in block.inst_range.clone() {
            let of = |v: ValueId| values[v as usize];
            values[v as usize] = match &f.insts[v as usize] {
                Inst::Imm(k) => *k,
                Inst::ParamRef { idx, kind } => match kind {
                    LoadKind::I64 => args[*idx as usize],
                    kind => eval::eval_extend(args[*idx as usize], *kind),
                },
                Inst::Extend { value, kind, .. } => eval::eval_extend(of(*value), *kind),
                Inst::BinopI { op, lhs, rhs_imm } => {
                    narrow::fold_at_width(*op, of(*lhs), *rhs_imm, false).expect("a number")
                }
                Inst::Binop { op, lhs, rhs } => {
                    narrow::fold_at_width(*op, of(*lhs), of(*rhs), false).expect("a number")
                }
                Inst::Phi { incoming, .. } => of(incoming
                    .iter()
                    .find(|(b, _)| *b == from)
                    .expect("an edge")
                    .1),
                Inst::Call { target_pc, call: c } => {
                    *calls += 1;
                    let args: Vec<i64> = c.args.iter().map(|&a| of(a)).collect();
                    call(funcs, *target_pc, &args, calls)
                }
                _ => 0,
            };
        }
        let to = match block.terminator {
            Terminator::Jmp(to) => to,
            Terminator::Bz {
                cond,
                target,
                fall_through,
            } => [fall_through, target][usize::from(values[cond as usize] == 0)],
            Terminator::Bnz {
                cond,
                target,
                fall_through,
            } => [fall_through, target][usize::from(values[cond as usize] != 0)],
            Terminator::Return(v) => return v.map_or(0, |v| values[v as usize]),
            _ => panic!("no such end"),
        };
        (from, at) = (at, to);
    }
}

fn code(func: &FunctionSsa) -> String {
    alloc::format!("{:?} {:?}", func.insts, func.blocks)
}

/// The calls that `name` makes with `args` before and after the pass, if it changes the
/// function. The values are the same.
fn calls_of(src: &str, name: &str, args: &[i64]) -> Option<(usize, usize)> {
    let [before, after] = unfolded(src);
    let at = before
        .iter()
        .position(|f| f.name == name)
        .expect("the function");
    let mut calls = [0, 0];
    let entry = before[at].ent_pc;
    let was = call(&before, entry, args, &mut calls[0]);
    assert_eq!(
        call(&after, entry, args, &mut calls[1]),
        was,
        "{name} {args:?}"
    );
    (code(&before[at]) != code(&after[at])).then_some((calls[0], calls[1]))
}

/// Recursions whose calls overlap make a call for some levels, and not two for each,
/// with operands in either order, at each width, and with an argument that stays.
#[test]
fn a_recursion_that_repeats_its_calls_makes_few() {
    const SRC: &str = "\
        int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
        long turned(long n) { if (n < 2) return n; return turned(n - 2) + turned(n - 1); }
        unsigned wraps(unsigned n) { if (n < 2) return n; return wraps(n - 1) * 3 - wraps(n - 2); }
        unsigned char byte(unsigned char n) { if (n < 2) return n; return byte(n - 1) + byte(n - 2); }
        short half(short n) { short r = n; if (n > 1) r = half(n - 1) ^ half(n - 2); return r; }
        long three(long n) { if (n < 3) return n; return three(n - 1) + three(n - 2) + three(n - 3); }
        long kept(long n, long k) { if (n < 2) return k; return kept(n - 1, k) + kept(n - 2, k) * 5; }
        long moved(long n, long k) { if (n < 2) return k; return moved(n - 1, k + 2) + moved(n - 2, k + 4); }
        long choose(int n, int k) { if (k == 0 || k == n) return 1; return choose(n - 1, k - 1) + choose(n - 1, k); }\n";
    for (name, args, most) in [
        ("fib", &[20][..], 400),
        ("turned", &[20], 400),
        ("wraps", &[20], 400),
        ("byte", &[20], 400),
        ("half", &[20], 400),
        ("three", &[16], 1200),
        ("kept", &[20, 7], 400),
        ("moved", &[20, 7], 400),
        ("choose", &[16, 6], 6000),
    ] {
        let (before, after) = calls_of(SRC, name, args).unwrap_or_else(|| panic!("{name} stays"));
        assert!(
            before > 9 * most && after <= most || name == "choose" && 2 * after < before,
            "{name}: {before} -> {after}"
        );
        for n in 0..12 {
            let mut args = args.to_vec();
            args[0] = n;
            let fits = name != "choose" || n >= 6;
            assert!(!fits || calls_of(SRC, name, &args).is_some());
        }
    }
}

/// A recursion stays as it is if none of its calls repeat, if it does more than give a
/// value, or if what repeats is no sum of a parameter and a constant.
#[test]
fn other_recursions_stay() {
    const SRC: &str = "\
        int state; int cells[64];
        long once(long n) { return n < 2 ? n : once(n - 1) + n; }
        long halves(long n) { return n < 2 ? n : halves(n / 2) + halves(n / 2 + 1); }
        long apart(long n, long k) { return n < 2 ? k : apart(n - 1, k * 2) + apart(n - 2, k * 3); }
        int writes(int n) { state++; return n < 2 ? n : writes(n - 1) + writes(n - 2); }
        int reads(int n) { return n < 2 ? state : reads(n - 1) + reads(n - 2); }
        int looks(int n) { return n < 2 ? cells[n & 63] : looks(n - 1) + looks(n - 2); }
        int loops(int n) { for (int i = 9; i < n; i++) n -= i; return n < 2 ? n : loops(n - 1) + loops(n - 2); }\n";
    for (name, args) in [
        ("once", &[9][..]),
        ("halves", &[9]),
        ("apart", &[9, 1]),
        ("writes", &[9]),
        ("reads", &[9]),
        ("looks", &[9]),
        ("loops", &[9]),
    ] {
        let [before, after] = unfolded(SRC);
        let of = |funcs: &[FunctionSsa]| {
            let f = funcs.iter().find(|f| f.name == name);
            code(f.expect("the function"))
        };
        assert_eq!(of(&before), of(&after), "{name} {args:?}");
    }
}
