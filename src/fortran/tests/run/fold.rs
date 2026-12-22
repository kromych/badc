//! Constant folding against run time. Each operation `fortran::arith` defines is folded in a
//! PARAMETER and evaluated again at run time on operands loaded through a subscript the
//! optimizer cannot know, over edge values of each kind it serves; the bits must be equal,
//! a NaN matching any NaN, in the VM and the JIT at -O0 and -O.

use super::*;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const CHECKS: &str = "module fold_chk
  implicit none
  integer :: bad = 0
contains
  subroutine c8(p, r, n)
    real(8), intent(in) :: p, r
    integer, intent(in) :: n
    if (bad /= 0 .or. (p /= p .and. r /= r)) return
    if (transfer(p, 0_8) /= transfer(r, 0_8)) bad = n
  end subroutine
  subroutine c4(p, r, n)
    real, intent(in) :: p, r
    integer, intent(in) :: n
    if (bad /= 0 .or. (p /= p .and. r /= r)) return
    if (transfer(p, 0) /= transfer(r, 0)) bad = n
  end subroutine
  subroutine z8(p, r, n)
    complex(8), intent(in) :: p, r
    integer, intent(in) :: n
    call c8(real(p, 8), real(r, 8), n)
    call c8(aimag(p), aimag(r), n)
  end subroutine
  subroutine z4(p, r, n)
    complex, intent(in) :: p, r
    integer, intent(in) :: n
    call c4(real(p), real(r), n)
    call c4(aimag(p), aimag(r), n)
  end subroutine
end module
";

#[derive(Clone, Copy)]
enum Ty {
    R4,
    R8,
    Z4,
    Z8,
}

impl Ty {
    fn decl(self) -> &'static str {
        match self {
            Ty::R4 => "real",
            Ty::R8 => "real(8)",
            Ty::Z4 => "complex",
            Ty::Z8 => "complex(8)",
        }
    }

    fn check(self) -> &'static str {
        match self {
            Ty::R4 => "c4",
            Ty::R8 => "c8",
            Ty::Z4 => "z4",
            Ty::Z8 => "z8",
        }
    }
}

/// One comparison: `fold` declares `k<n>` folded, `run` is the run-time expression, and
/// `pre` the statements computing it.
struct Case {
    ty: Ty,
    fold: String,
    pre: String,
    run: String,
}

/// Operand arrays and cases; an expression names operand `i` of array `a` as `a(s(i))`.
#[derive(Default)]
struct Group {
    decls: Vec<String>,
    cases: Vec<Case>,
}

type Sub<'a> = &'a dyn Fn(usize) -> String;

impl Group {
    fn array(&mut self, decl: &str, name: &str, elems: &[String]) {
        let body = elems.join(", &\n      ");
        self.decls.push(format!(
            "{decl}, parameter :: {name}({}) = [ &\n      {body}]",
            elems.len()
        ));
    }

    /// A case whose folded and run-time values are `expr` with operands subscripted.
    fn expr(&mut self, ty: Ty, expr: impl Fn(Sub<'_>) -> String) {
        let n = self.cases.len() + 1;
        let fold = format!(
            "{}, parameter :: k{n} = {}",
            ty.decl(),
            expr(&|i| i.to_string())
        );
        let run = expr(&|i| format!("{i}+nz"));
        self.cases.push(Case {
            ty,
            fold,
            pre: String::new(),
            run,
        });
    }

    fn source(&self, from: usize, to: usize) -> String {
        let mut s = format!("{CHECKS}program p\n  use fold_chk\n  implicit none\n");
        s.push_str("  integer :: nz\n  real :: r4\n  real(8) :: r8\n  character(len=48) :: t\n");
        for d in &self.decls {
            s.push_str(&format!("  {d}\n"));
        }
        for c in &self.cases[from..to] {
            s.push_str(&format!("  {}\n", c.fold));
        }
        s.push_str("  nz = 0\n  if (command_argument_count() < 0) nz = 1\n");
        for (i, c) in self.cases[from..to].iter().enumerate() {
            let n = from + i + 1;
            if !c.pre.is_empty() {
                s.push_str(&format!("  {}\n", c.pre));
            }
            s.push_str(&format!(
                "  call {}(k{n}, {}, {})\n",
                c.ty.check(),
                c.run,
                i + 1
            ));
        }
        s.push_str("  if (bad /= 0) stop bad\nend program\n");
        s
    }

    /// Runs the cases in programs of at most 250, each stopping with its first mismatch.
    fn run(&self, what: &str) {
        let mut from = 0;
        while from < self.cases.len() {
            let to = (from + 250).min(self.cases.len());
            let bad = run_all(&self.source(from, to));
            if bad != 0 {
                let c = &self.cases[from + bad as usize - 1];
                panic!(
                    "{what}: folded `{}` differs from run time `{}`",
                    c.fold, c.run
                );
            }
            from = to;
        }
    }
}

fn r8(v: f64) -> String {
    match v.to_bits() as i64 {
        i64::MIN => String::from("transfer(-9223372036854775807_8 - 1_8, 0d0)"),
        b => format!("transfer({b}_8, 0d0)"),
    }
}

fn r4(v: f32) -> String {
    match v.to_bits() as i32 {
        i32::MIN => String::from("transfer(-2147483647 - 1, 0.0)"),
        b => format!("transfer({b}, 0.0)"),
    }
}

fn i8lit(v: i64) -> String {
    if v == i64::MIN {
        String::from("(-9223372036854775807_8 - 1_8)")
    } else {
        format!("{v}_8")
    }
}

const SUB8: f64 = 5e-324;
const SUB4: f32 = 1e-45;

fn reals8() -> Vec<f64> {
    [
        0.0,
        -0.0,
        SUB8,
        -SUB8,
        f64::MIN_POSITIVE,
        1.0,
        -1.0,
        2.0,
        3.0,
        0.1,
        10.0,
        -524.0707458162173,
        -3.762556148825985,
        1e20,
        5e-301,
        2e300,
        -3e300,
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ]
    .to_vec()
}

fn reals4() -> Vec<f32> {
    [
        0.0,
        -0.0,
        SUB4,
        -SUB4,
        f32::MIN_POSITIVE,
        1.0,
        -1.0,
        2.0,
        3.0,
        0.1,
        1.000_244_1,
        -524.070_7,
        5.5,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ]
    .to_vec()
}

fn complexes8() -> Vec<(f64, f64)> {
    let (inf, max) = (f64::INFINITY, f64::MAX);
    [
        (0.0, 0.0),
        (-0.0, 0.0),
        (1.0, 1.0),
        (1.0, -2.0),
        (3.0, -0.5),
        (0.5, -0.25),
        (2e300, 1.0),
        (1.0, 2e300),
        (1e300, 1e300),
        (5e-301, 5e-301),
        (1e-200, 1e-200),
        (SUB8, 0.0),
        (0.0, SUB8),
        (max, max),
        (inf, 0.0),
        (0.0, -inf),
        (f64::NAN, 0.0),
    ]
    .to_vec()
}

fn complexes4() -> Vec<(f32, f32)> {
    let (inf, max) = (f32::INFINITY, f32::MAX);
    [
        (0.0, 0.0),
        (-0.0, 0.0),
        (1.0, 1.0),
        (1.000_244_1, 1.0),
        (1.0, -2.0),
        (3.0, -0.5),
        (0.1, 0.2),
        (1e20, 1e20),
        (1e-20, 1e-20),
        (SUB4, 0.0),
        (max, max),
        (inf, 0.0),
        (f32::NAN, 1.0),
    ]
    .to_vec()
}

const POWERS: [i64; 16] = [
    0,
    1,
    -1,
    2,
    -2,
    3,
    -3,
    5,
    300,
    -310,
    1023,
    -1022,
    -1074,
    1074,
    2147483647,
    -2147483648,
];

fn real8_operands(g: &mut Group) {
    let v: Vec<String> = reals8().into_iter().map(r8).collect();
    g.array("real(8)", "a", &v);
    let z: Vec<String> = complexes8()
        .into_iter()
        .map(|(re, im)| format!("cmplx({}, {}, 8)", r8(re), r8(im)))
        .collect();
    g.array("complex(8)", "z", &z);
}

fn real4_operands(g: &mut Group) {
    let v: Vec<String> = reals4().into_iter().map(r4).collect();
    g.array("real", "a", &v);
    let z: Vec<String> = complexes4()
        .into_iter()
        .map(|(re, im)| format!("cmplx({}, {})", r4(re), r4(im)))
        .collect();
    g.array("complex", "z", &z);
}

fn powers(g: &mut Group) {
    let p: Vec<String> = POWERS
        .iter()
        .map(|&n| match n {
            -2147483648 => String::from("-2147483647 - 1"),
            n => n.to_string(),
        })
        .collect();
    g.array("integer", "n", &p);
}

#[test]
#[cfg(feature = "std")]
fn folded_modulo_matches_run_time() {
    for (ty, na) in [(Ty::R8, reals8().len()), (Ty::R4, reals4().len())] {
        let mut g = Group::default();
        if matches!(ty, Ty::R8) {
            real8_operands(&mut g);
        } else {
            real4_operands(&mut g);
        }
        for i in 1..=na {
            for j in 1..=na {
                g.expr(ty, |s| format!("modulo(a({}), a({}))", s(i), s(j)));
            }
        }
        g.run("MODULO");
    }
}

#[test]
#[cfg(feature = "std")]
fn folded_max_and_min_match_run_time() {
    // Zeros of both signs, 1, -1, the infinities, and NaN.
    for (ty, picks) in [
        (Ty::R8, [1, 2, 6, 7, 20, 21, 22]),
        (Ty::R4, [1, 2, 6, 7, 16, 17, 18]),
    ] {
        let mut g = Group::default();
        if matches!(ty, Ty::R8) {
            real8_operands(&mut g);
        } else {
            real4_operands(&mut g);
        }
        for i in picks {
            for j in picks {
                g.expr(ty, |s| format!("max(a({}), a({}))", s(i), s(j)));
                g.expr(ty, |s| format!("min(a({}), a({}))", s(i), s(j)));
                g.expr(ty, |s| {
                    format!("max(a({}), a({}), a({}))", s(i), s(j), s(i))
                });
            }
        }
        g.run("MAX and MIN");
    }
}

#[test]
#[cfg(feature = "std")]
fn folded_complex_multiply_and_divide_match_run_time() {
    for (ty, nz) in [(Ty::Z8, complexes8().len()), (Ty::Z4, complexes4().len())] {
        let mut g = Group::default();
        if matches!(ty, Ty::Z8) {
            real8_operands(&mut g);
        } else {
            real4_operands(&mut g);
        }
        for i in 1..=nz {
            for j in 1..=nz {
                g.expr(ty, |s| format!("z({}) * z({})", s(i), s(j)));
                g.expr(ty, |s| format!("z({}) / z({})", s(i), s(j)));
            }
        }
        g.run("COMPLEX * and /");
    }
}

#[test]
#[cfg(feature = "std")]
fn folded_integer_powers_match_run_time() {
    let cases = [
        (Ty::R8, reals8().len()),
        (Ty::R4, reals4().len()),
        (Ty::Z8, complexes8().len()),
        (Ty::Z4, complexes4().len()),
    ];
    for (ty, nb) in cases {
        let mut g = Group::default();
        if matches!(ty, Ty::R8 | Ty::Z8) {
            real8_operands(&mut g);
        } else {
            real4_operands(&mut g);
        }
        powers(&mut g);
        let base = if matches!(ty, Ty::R8 | Ty::R4) {
            "a"
        } else {
            "z"
        };
        for i in 1..=nb {
            for j in 1..=POWERS.len() {
                g.expr(ty, |s| format!("{base}({}) ** n({})", s(i), s(j)));
            }
        }
        if matches!(ty, Ty::R8) {
            let wide = [(1i64 << 40) | 1, -(1i64 << 62), i64::MIN];
            g.array("integer(8)", "w", &wide.map(i8lit));
            for i in 1..=nb {
                for j in 1..=wide.len() {
                    g.expr(ty, |s| format!("a({}) ** w({})", s(i), s(j)));
                }
            }
        }
        g.run("** INTEGER");
    }
}

#[test]
#[cfg(feature = "std")]
fn folded_integer_to_real_and_literals_match_run_time() {
    let ints = [
        0,
        1,
        -1,
        (1 << 24) + 1,
        -(1 << 24) - 1,
        (1 << 53) + 1,
        (1 << 60) + (1 << 36) + 1,
        -(1 << 60) - (1 << 36) - 1,
        i64::MAX,
        i64::MIN,
        i32::MAX as i64,
        i32::MIN as i64,
        3 * ((1 << 24) + 1),
    ];
    let mut g = Group::default();
    g.array("integer(8)", "i", &ints.map(i8lit));
    for j in 1..=ints.len() {
        g.expr(Ty::R4, |s| format!("real(i({}), 4)", s(j)));
        g.expr(Ty::R4, |s| format!("0.5 + i({})", s(j)));
        g.expr(Ty::R8, |s| format!("real(i({}), 8)", s(j)));
        g.expr(Ty::Z4, |s| format!("cmplx(i({}), 1, 4)", s(j)));
        let n = g.cases.len() + 1;
        g.cases.push(Case {
            ty: Ty::R4,
            fold: format!("real :: k{n}\n  data k{n} /{}/", i8lit(ints[j - 1])),
            pre: format!("r4 = i({j}+nz)"),
            run: String::from("r4"),
        });
    }
    let literals = [
        ("1.0000000596046448", Ty::R4),
        ("1.00000005960464477539062500001", Ty::R4),
        ("1.4012984643e-45", Ty::R4),
        ("7.006492321624085e-46", Ty::R4),
        ("16777217.0", Ty::R4),
        ("0.1", Ty::R4),
        ("2.5e-38", Ty::R4),
        ("0.1d0", Ty::R8),
        ("2.2250738585072011d-308", Ty::R8),
        ("2.4703282292062328d-324", Ty::R8),
        ("1.7976931348623157d308", Ty::R8),
        ("9007199254740993d0", Ty::R8),
    ];
    for (text, ty) in literals {
        let n = g.cases.len() + 1;
        let var = if matches!(ty, Ty::R4) { "r4" } else { "r8" };
        g.cases.push(Case {
            ty,
            fold: format!("{}, parameter :: k{n} = {text}", ty.decl()),
            pre: format!("t = '{text}'\n  read (t, *) {var}"),
            run: String::from(var),
        });
    }
    g.run("INTEGER to REAL and REAL literals");
}
