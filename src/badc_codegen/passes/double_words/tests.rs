use super::*;
use crate::badc_codegen::ir::{BinOp, Block, Terminator};

fn load(addr: ValueId, disp: i32) -> Inst {
    Inst::Load {
        addr,
        disp,
        kind: LoadKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

fn store(addr: ValueId, value: ValueId) -> Inst {
    Inst::Store {
        addr,
        disp: 0,
        value,
        kind: StoreKind::I64,
        volatile: false,
        align: 0,
        pc_rel: false,
    }
}

fn phi(incoming: &[(BlockId, ValueId)]) -> Inst {
    Inst::Phi {
        incoming: incoming.to_vec(),
        kind: LoadKind::I64,
    }
}

fn param(idx: u32, kind: LoadKind) -> Inst {
    Inst::ParamRef { idx, kind }
}

fn cast(kind: FpCastKind, value: ValueId) -> Inst {
    Inst::FpCast { kind, value }
}

fn binop(op: BinOp, lhs: ValueId, rhs: ValueId) -> Inst {
    Inst::Binop { op, lhs, rhs }
}

/// An entry of `entry` instructions, a loop of one block, and an exit.
fn looping(insts: Vec<Inst>, entry: u32, body: u32, result: ValueId) -> FunctionSsa {
    let n = insts.len() as u32;
    let block = |inst_range, terminator| Block {
        start_pc: 0,
        term_src: Default::default(),
        inst_range,
        terminator,
    };
    let again = Terminator::Bnz {
        cond: body - 1,
        target: 1,
        fall_through: 2,
    };
    FunctionSsa {
        inst_src: vec![Default::default(); insts.len()],
        f32_values: vec![false; insts.len()].into(),
        blocks: vec![
            block(0..entry, Terminator::Jmp(1)),
            block(entry..body, again),
            block(body..n, Terminator::Return(Some(result))),
        ]
        .into(),
        insts: insts.into(),
        ..Default::default()
    }
}

fn casts(func: &FunctionSsa, want: FpCastKind) -> usize {
    let read = compute_use_counts(func);
    (0..func.insts.len())
        .filter(|&v| read[v] > 0 && cast_of(func, v as ValueId, want).is_some())
        .count()
}

/// The word that a loop hands on is the bits of a double: the phi and the
/// load that starts it take the double.
#[test]
fn a_phi_of_the_bits_of_doubles_holds_the_double() {
    let insts = vec![
        param(0, LoadKind::I64),     // v0
        load(0, 8),                  // v1
        phi(&[(0, 1), (1, 5)]),      // v2
        cast(FpCastKind::BitsFp, 2), // v3
        binop(BinOp::Fadd, 3, 3),    // v4
        cast(FpCastKind::FpBits, 4), // v5
        load(0, 16),                 // v6
        cast(FpCastKind::BitsFp, 2), // v7
    ];
    let mut f = looping(insts, 2, 7, 7);
    assert!(run_one(&mut f));
    let phi = &f.insts[2];
    assert!(
        matches!(phi, Inst::Phi { kind: LoadKind::F64, incoming } if incoming[..] == [(0, 1), (1, 4)])
    );
    assert!(matches!(
        f.insts[1],
        Inst::Load {
            kind: LoadKind::F64,
            ..
        }
    ));
    assert!(matches!(f.insts[4], Inst::Binop { lhs: 2, rhs: 2, .. }));
    // Nothing reads this one as a double.
    assert!(matches!(
        f.insts[6],
        Inst::Load {
            kind: LoadKind::I64,
            ..
        }
    ));
    assert_eq!(f.blocks[2].terminator, Terminator::Return(Some(2)));
    assert_eq!(
        casts(&f, FpCastKind::BitsFp) + casts(&f, FpCastKind::FpBits),
        0
    );
    assert!(!run_one(&mut f));
}

/// A store of the word stores the double, and the reader that computes with
/// the integer gets one conversion behind the phi.
#[test]
fn the_readers_of_the_integer_share_one_conversion() {
    let insts = vec![
        param(0, LoadKind::I64),      // v0
        param(1, LoadKind::I64),      // v1
        phi(&[(0, 1), (1, 5)]),       // v2
        cast(FpCastKind::BitsFp, 2),  // v3
        binop(BinOp::Fmul, 3, 3),     // v4
        cast(FpCastKind::FpBits, 4),  // v5
        store(0, 2),                  // v6
        load(0, 8),                   // v7
        binop(BinOp::Xor, 2, 7),      // v8
        cast(FpCastKind::IntToFp, 2), // v9
        binop(BinOp::Fadd, 9, 3),     // v10
        store(0, 10),                 // v11
        load(0, 24),                  // v12
    ];
    let mut f = looping(insts, 2, 13, 8);
    assert!(run_one(&mut f));
    assert_eq!(casts(&f, FpCastKind::FpBits), 1);
    // The parameter arrives in an integer register.
    assert_eq!(casts(&f, FpCastKind::BitsFp), 1);
    let at = (f.insts.iter())
        .position(|i| matches!(i, Inst::Phi { .. }))
        .unwrap() as ValueId;
    assert_eq!(cast_of(&f, at + 1, FpCastKind::FpBits), Some(at));
    let reads = |want: fn(&Inst) -> bool, of: ValueId| {
        let inst = f.insts.iter().find(|i| want(i)).unwrap();
        let mut found = false;
        inst.for_each_operand(|v| found |= v == of);
        found
    };
    assert!(reads(
        |i| matches!(i, Inst::Binop { op: BinOp::Xor, .. }),
        at + 1
    ));
    assert!(reads(
        |i| matches!(
            i,
            Inst::FpCast {
                kind: FpCastKind::IntToFp,
                ..
            }
        ),
        at + 1
    ));
    assert!(reads(
        |i| matches!(
            i,
            Inst::Store {
                kind: StoreKind::F64,
                ..
            }
        ),
        at
    ));
}

/// A generator's state is computed as an integer in each step and read as a
/// double once.
#[test]
fn a_phi_of_computed_integers_stays_in_an_integer_register() {
    let insts = vec![
        param(0, LoadKind::I64),     // v0
        phi(&[(0, 0), (1, 2)]),      // v1
        binop(BinOp::Mul, 1, 1),     // v2
        load(2, 0),                  // v3
        cast(FpCastKind::BitsFp, 1), // v4
    ];
    let mut f = looping(insts, 1, 4, 4);
    assert!(!run_one(&mut f));
    assert!(matches!(
        f.insts[1],
        Inst::Phi {
            kind: LoadKind::I64,
            ..
        }
    ));
}
