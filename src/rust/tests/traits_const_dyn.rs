//! Traits, blanket impls, derives, `const fn`, associated types/consts,
//! type inference, const evaluation, `dyn Trait` vtables, and language surface tests.

use super::run_rust_both;

#[test]
fn traits_blanket_impls_defaults_derive_and_write() {
    run_rust_both(
        r#"
use core::fmt::{Display, Formatter, Result as FmtResult, Write};

struct Buf {
    data: [u8; 128],
    len: usize,
}

impl Buf {
    fn new() -> Self {
        Self { data: [0u8; 128], len: 0 }
    }

    fn eq_str(&self, expected: &str) -> bool {
        let eb = expected.as_bytes();
        if self.len != eb.len() {
            return false;
        }
        let mut i: usize = 0;
        while i < self.len {
            if self.data[i] != eb[i] {
                return false;
            }
            i += 1;
        }
        true
    }
}

impl Write for Buf {
    fn write_str(&mut self, s: &str) -> FmtResult {
        let sb = s.as_bytes();
        let mut i: usize = 0;
        while i < sb.len() && self.len < 128 {
            self.data[self.len] = sb[i];
            self.len += 1;
            i += 1;
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum OpKind {
    Add,
    Sub,
}

trait OpcodeLike {
    fn kind(&self) -> OpKind;
    fn raw(&self) -> u32;
}

struct DisplayAt<'a, O: OpcodeLike> {
    pc: u64,
    op: &'a O,
}

impl<O: OpcodeLike> Display for DisplayAt<'_, O> {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write_op(self.pc, f, self.op)
    }
}

trait OpcodeDisplay: OpcodeLike + Sized {
    fn display_at(&self, pc: u64) -> DisplayAt<'_, Self> {
        DisplayAt { pc, op: self }
    }
}

impl<O: OpcodeLike> OpcodeDisplay for O {}

fn write_op<O: OpcodeLike>(pc: u64, f: &mut impl Write, op: &O) -> FmtResult {
    let k = op.kind();
    let raw = op.raw();
    write!(f, "{k:?}@{pc:#x}({raw:#010x})={:.1}/{}", 0.0, 2.0)
}

#[derive(Copy, Clone, PartialEq, Eq)]
struct Inst {
    kind: OpKind,
    bits: u32,
}

impl OpcodeLike for Inst {
    fn kind(&self) -> OpKind {
        self.kind
    }
    fn raw(&self) -> u32 {
        self.bits
    }
}

impl Display for Inst {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        write_op(0, f, self)
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let inst = Inst { kind: OpKind::Add, bits: 0x11000000 };
    let mut b1 = Buf::new();
    write!(&mut b1, "{}", inst).unwrap();
    if !b1.eq_str("Add@0x0(0x11000000)=0.0/2") {
        return 1;
    }
    let mut b2 = Buf::new();
    write!(&mut b2, "{}", inst.display_at(0x1000)).unwrap();
    if !b2.eq_str("Add@0x1000(0x11000000)=0.0/2") {
        return 2;
    }
    let mut b3 = Buf::new();
    write!(&mut b3, ":{:?}:", OpKind::Sub).unwrap();
    if !b3.eq_str(":Sub:") {
        return 3;
    }
    42
}
"#,
        42,
    );
}

#[test]
fn const_fn_fat_slices_bitflags_and_bitfield() {
    run_rust_both(
        r#"
use core::fmt::{Result as FmtResult, Write};

macro_rules! flags {
    ($(#[$meta:meta])* $vis:vis struct $Name:ident: $Bits:ty { $(const $flag:ident = $value:expr;)* }) => {
        $(#[$meta])*
        $vis struct $Name($Bits);
        impl $Name {
            $(pub const $flag: $Name = $Name($value);)*
            const fn bits(&self) -> $Bits { self.0 }
            const fn empty() -> $Name { $Name(0) }
            const fn is_empty(&self) -> bool { self.0 == 0 }
            const fn contains(&self, other: $Name) -> bool { self.0 & other.0 == other.0 }
            const fn from_bits_retain(bits: $Bits) -> $Name { $Name(bits) }
        }
    };
}

flags! {
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Flags: u32 {
        const A = 1 << 0;
        const B = 1 << 2;
        const C = 1 << 5;
        const AB = Self::A.bits() | Self::B.bits();
    }
}

const fn encode_reg(op0: u8, op1: u8, crn: u8) -> u32 {
    ((op0 as u32) << 14) | ((op1 as u32) << 11) | ((crn as u32) << 7)
}

#[derive(Copy, Clone)]
struct Entry(u32, &'static str);

const TABLE: &[Entry] = &[
    Entry(encode_reg(2, 0, 1), "alpha"),
    Entry(encode_reg(3, 1, 4), "beta"),
    Entry(encode_reg(3, 3, 13), "gamma"),
];

fn extract_fields(w: &mut impl Write, bits: u32) -> FmtResult {
    struct LocalBits(u32);
    impl LocalBits {
        const fn from_bits(bits: u32) -> LocalBits { LocalBits(bits) }
        fn rd(&self) -> u32 { self.0 & 31 }
        fn rn(&self) -> u32 { self.0 >> 5 & 31 }
        fn imm3(&self) -> u32 { self.0 >> 10 & 7 }
        fn sf(&self) -> bool { self.0 >> 31 != 0 }
    }
    let lb = LocalBits::from_bits(bits);
    let prefix = if lb.sf() { "x" } else { "w" };
    write!(w, "{prefix}{}, #{}, rn={}", lb.rd(), lb.imm3(), lb.rn())
}

struct Sink(usize);
impl Write for Sink {
    fn write_str(&mut self, s: &str) -> FmtResult {
        self.0 += s.len();
        Ok(())
    }
}

struct Sink2(u32);
impl Write for Sink2 {
    fn write_str(&mut self, s: &str) -> FmtResult {
        self.0 += s.len() as u32;
        Ok(())
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let f = Flags::AB;
    assert!(f.contains(Flags::A));
    assert!(f.contains(Flags::B));
    assert!(!f.contains(Flags::C));
    assert!(Flags::empty().is_empty());
    let f2 = Flags::from_bits_retain(f.bits());
    assert_eq!(f, f2);

    let key = encode_reg(3, 1, 4);
    let hit = TABLE
        .binary_search_by_key(&key, |&Entry(k, _)| k)
        .ok()
        .map(|i| &TABLE[i])
        .unwrap();
    assert_eq!(hit.1, "beta");

    // Monomorphize `extract_fields` twice to verify that its local struct and impl are shared.
    let bits: u32 = (1u32 << 31) | (3u32 << 10) | (7u32 << 5) | 5u32;
    let mut s1 = Sink(0);
    extract_fields(&mut s1, bits).unwrap();
    let mut s2 = Sink2(0);
    extract_fields(&mut s2, bits).unwrap();
    // "x5, #3, rn=7" has length 12.
    assert_eq!(s1.0, 12);
    assert_eq!(s2.0, 12);
    42
}
"#,
        42,
    );
}

#[test]
fn core_prelude_try_iterators_inference_and_structural_eq() {
    run_rust_both(
        r#"
#[derive(Copy, Clone, PartialEq, Eq)]
enum Qual {
    V8B,
    V16B,
    X,
}

fn try_opt(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    let x = a?;
    let y = b?;
    x.checked_sub(y)
}

fn try_res(v: Result<i32, i32>) -> Result<i32, i32> {
    let x = v?;
    Ok(x + 10)
}

fn decode_like(n: u32, imms: u32) -> Option<u64> {
    let mut imm;
    let mask;
    let bit_count: u32;
    if n != 0 {
        bit_count = 64;
        mask = !0;
    } else {
        bit_count = match imms {
            0..=31 => 32,
            _ => return None,
        };
        mask = (1u64 << bit_count) - 1;
    }
    imm = (1u64 << (imms + 1)) - 1;
    let limm = !0 << 16 << 16;
    let limm = imm & mask & !limm;
    Some(limm)
}

fn block_stmt_and_match_arm(x: i32, pair: (u32, u32)) -> i32 {
    if x == 0 {
        return 99;
    }
    let neg = -1;
    let m = match pair {
        (7, 1) => {
            10
        }
        (2, _) => 20,
        _ => 30,
    };
    neg + m
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Structural equality on `Option<&Enum>` must compare pointees, not pointer addresses.
    const QS: &[Qual] = &[Qual::V8B, Qual::V16B];
    assert!(QS.first() == Some(&Qual::V8B));
    assert!(QS.last() == Some(&Qual::V16B));
    assert!(QS.get(5) == None);
    assert!(QS.iter().any(|q| matches!(q, Qual::V16B)));
    assert!(!QS.iter().all(|q| matches!(q, Qual::V8B)));

    // `iter().enumerate()` and `windows(2)` generic iterator `for` loops.
    let mut weighted: usize = 0;
    for (i, q) in QS.iter().enumerate() {
        if *q == Qual::V16B {
            weighted += i * 10;
        }
    }
    assert_eq!(weighted, 10);

    const NUMS: &[u32] = &[1, 3, 7, 15];
    let mut diffs: u32 = 0;
    for w in NUMS.windows(2) {
        assert!(w[0] < w[1]);
        diffs += w[1] - w[0];
    }
    assert_eq!(diffs, 14);

    // `rsplit_once`, range `.contains`, `f64::from_bits`, `.into()`, `?` operator.
    let stem = "b.c".rsplit_once('.').map_or("x", |(s, _)| s);
    assert_eq!(stem, "b");
    let sz: u32 = 2;
    assert!((1..=2).contains(&sz));
    assert!(!(1..2).contains(&sz));
    let f = f64::from_bits(0x4000_0000_0000_0000u64);
    assert!(f == 2.0);
    let b: u8 = 5;
    let wide: u32 = b.into();
    assert_eq!(wide, 5);

    assert_eq!(try_opt(Some(10), Some(3)).unwrap(), 7);
    assert!(try_opt(Some(3), Some(10)).is_none());
    assert_eq!(try_res(Ok(32)).unwrap(), 42);
    assert!(try_res(Err(-1)).is_err());

    // Deferred uninitialized `let`, shadowing with type change, untyped literal symmetry.
    assert_eq!(decode_like(0, 3).unwrap(), 15);
    let offset = 4u32;
    let offset = (offset as u64) << 2;
    assert_eq!(offset, 16u64);
    let scale = 64 - 10u32;
    assert_eq!(scale, 54u32);
    let mut sum_u32: u32 = 0;
    let cnt: u32 = 4;
    for i in 0..cnt {
        sum_u32 += i;
    }
    assert_eq!(sum_u32, 6u32);
    assert_eq!(6.min(NUMS.len() - 1), 3);

    assert_eq!(block_stmt_and_match_arm(1, (2, 9)), 19);
    42
}
"#,
        42,
    );
}

#[test]
fn assoc_types_consts_qualified_paths_ops_and_fat_reborrow() {
    run_rust_both(
        r#"
use core::ops::{BitAnd, BitOr, BitOrAssign, BitXor, Not, Sub, SubAssign};

// Nested `macro_rules!` inside `macro_rules!`.
macro_rules! define_helpers {
    () => {
        macro_rules! double_val {
            ($e:expr) => { ($e) + ($e) };
        }
    };
}
define_helpers!();

trait Bits {
    const EMPTY: Self;
    const ALL: Self;
}

impl Bits for u8 {
    const EMPTY: u8 = 0;
    const ALL: u8 = <u8>::MAX;
}

struct Flag<B> {
    name: &'static str,
    value: B,
}

impl<B> Flag<B> {
    const fn new(name: &'static str, value: B) -> Self {
        Flag { name, value }
    }
    const fn is_named(&self) -> bool {
        !self.name.is_empty()
    }
    const fn value(&self) -> &B {
        &self.value
    }
}

trait PublicFlags {
    type Internal;
}

trait Flags: Sized + 'static {
    type Bits: Bits;
    const FLAGS: &'static [Flag<Self>];
    fn bits(&self) -> Self::Bits;
    fn from_bits_retain(bits: Self::Bits) -> Self;
    fn union(self, other: Self) -> Self;
}

#[derive(Clone, Copy)]
struct Perms(<Perms as PublicFlags>::Internal);

const _: () = {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub struct InternalPerms(pub u8);

    impl PublicFlags for Perms {
        type Internal = InternalPerms;
    }

    impl Perms {
        pub const A: Self = Self(InternalPerms(1));
        pub const B: Self = Self(InternalPerms(2));
        pub const C: Self = Self(InternalPerms(4));

        pub const fn bits(&self) -> u8 {
            self.0.0
        }
        pub const fn from_bits_retain(b: u8) -> Self {
            Self(InternalPerms(b))
        }
        // Contextual keyword `union` as a method name.
        pub const fn union(self, other: Self) -> Self {
            Self(InternalPerms(self.0.0 | other.0.0))
        }
    }

    impl Flags for Perms {
        type Bits = u8;
        const FLAGS: &'static [Flag<Perms>] = {
            mod __names {
                pub const A: &'static str = "A";
                pub const B: &'static str = "B";
                pub const C: &'static str = "C";
            }
            &[
                Flag::new(__names::A, Perms::A),
                Flag::new(__names::B, Perms::B),
                Flag::new(__names::C, Perms::C),
            ]
        };
        fn bits(&self) -> u8 {
            Perms::bits(self)
        }
        fn from_bits_retain(b: u8) -> Self {
            Perms::from_bits_retain(b)
        }
        fn union(self, other: Self) -> Self {
            Perms::union(self, other)
        }
    }

    impl BitOr for Perms {
        type Output = Self;
        fn bitor(self, rhs: Self) -> Self {
            Self::from_bits_retain(self.bits() | rhs.bits())
        }
    }
    impl BitAnd for Perms {
        type Output = Self;
        fn bitand(self, rhs: Self) -> Self {
            Self::from_bits_retain(self.bits() & rhs.bits())
        }
    }
    impl BitXor for Perms {
        type Output = Self;
        fn bitxor(self, rhs: Self) -> Self {
            Self::from_bits_retain(self.bits() ^ rhs.bits())
        }
    }
    impl Sub for Perms {
        type Output = Self;
        fn sub(self, rhs: Self) -> Self {
            Self::from_bits_retain(self.bits() & !rhs.bits())
        }
    }
    impl Not for Perms {
        type Output = Self;
        fn not(self) -> Self {
            Self::from_bits_retain(!self.bits() & 0x7)
        }
    }
    impl BitOrAssign for Perms {
        fn bitor_assign(&mut self, rhs: Self) {
            *self = Self::from_bits_retain(self.bits() | rhs.bits());
        }
    }
    impl SubAssign for Perms {
        fn sub_assign(&mut self, rhs: Self) {
            *self = Self::from_bits_retain(self.bits() & !rhs.bits());
        }
    }
};

struct IterPair<T: 'static> {
    data: &'static [Flag<T>],
    idx: usize,
}

impl<T: Flags> core::iter::Iterator for IterPair<T> {
    type Item = &'static str;
    fn next(&mut self) -> Option<Self::Item> {
        if self.idx < self.data.len() {
            let n = self.data[self.idx].name;
            self.idx += 1;
            Some(n)
        } else {
            None
        }
    }
}

// Generic struct with `<<Self as Trait>::Assoc>` angle splitting.
struct Boxed<X>(X);

trait Wrap {
    type Inner;
    fn wrap_len(&self) -> usize;
}

impl Wrap for Perms {
    type Inner = Boxed<<Perms as Flags>::Bits>;
    fn wrap_len(&self) -> usize {
        <Perms as Flags>::FLAGS.len()
    }
}

// Unsized fat-pointer reborrow `&(**self)` through blanket `impl<T: ?Sized + Measure> Measure for &T`.
trait Measure {
    fn measure(&self) -> usize;
}

impl Measure for str {
    fn measure(&self) -> usize {
        self.len()
    }
}

impl<'a, T: ?Sized + Measure> Measure for &'a T {
    fn measure(&self) -> usize {
        (**self).measure()
    }
}

fn sum_all_named<F: Flags>() -> u8 {
    const ALL_MASK: u8 = {
        let mut acc = <u8 as Bits>::EMPTY;
        let mut i = 0;
        while i < 3 {
            let f = &<Perms as Flags>::FLAGS[i];
            if f.is_named() {
                acc = acc | f.value().bits();
            }
            i += 1;
        }
        acc
    };
    let _ = F::FLAGS.len();
    ALL_MASK
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. Nested macro_rules! + associated consts + const-eval slice indexing.
    assert_eq!(double_val!(5), 10);
    assert_eq!(sum_all_named::<Perms>(), 7u8);

    // 2. Contextual keyword `union` + overloaded operators + compound assign.
    let mut p = Perms::A.union(Perms::C);
    assert_eq!(p.bits(), 5);
    assert_eq!((Perms::A | Perms::B).bits(), 3);
    assert_eq!((p & Perms::C).bits(), 4);
    assert_eq!((p ^ Perms::A).bits(), 4);
    assert_eq!((p - Perms::A).bits(), 4);
    assert_eq!((!p).bits(), 2);
    p |= Perms::B;
    assert_eq!(p.bits(), 7);
    p -= Perms::C;
    assert_eq!(p.bits(), 3);
    assert_eq!(p.wrap_len(), 3);

    // 3. `for x in &mut iter` on `Iterator` trait impl.
    let mut it = IterPair::<Perms> {
        data: <Perms as Flags>::FLAGS,
        idx: 0,
    };
    let mut count: i32 = 0;
    for name in &mut it {
        count += name.len() as i32;
    }
    assert_eq!(count, 3);
    assert_eq!(it.idx, 3);

    // 4. `&str` helpers (`trim`, `split`, `strip_prefix`, `from_utf8`) + `<u8>::from_str_radix`.
    let mut parsed_bits: u8 = 0;
    for part in " A | 0x4 ".split('|') {
        let t = part.trim();
        if let Some(hex) = t.strip_prefix("0x") {
            parsed_bits |= <u8>::from_str_radix(hex, 16).unwrap();
        } else if t == "A" {
            parsed_bits |= 1;
        }
    }
    assert_eq!(parsed_bits, 5);
    assert_eq!(core::str::from_utf8(b"rust").unwrap(), "rust");
    assert!(core::str::from_utf8(&[0xffu8, 0xfeu8]).is_err());

    // 5. Blanket `impl<T: ?Sized + Measure> Measure for &T` fat-pointer reborrow `&(**self)`.
    let s: &str = "hello";
    assert_eq!(s.measure(), 5);

    42
}
"#,
        42,
    );
}

#[test]
fn projections_of_tuples_wide_discriminants_and_by_value_methods() {
    run_rust_both(
        r#"
#[derive(Copy, Clone)]
struct Point { x: isize, y: isize }
type Rect = (Point, Point);

fn rect_fst(r: Rect) -> Point {
    let (a, _) = r;
    a
}

#[derive(PartialEq, PartialOrd)]
#[repr(u64)]
enum BigDisc {
    Pos2 = 2,
    PosMax = !0,
    Pos1 = 1,
}

#[derive(PartialEq, PartialOrd)]
struct FloatWrap(f64);

struct Tag;
impl Tag {
    fn pick(self) -> i32 { 1 }
}
trait RefPick {
    fn pick(self) -> i32;
}
impl<'a, 'b> RefPick for &'a &'b Tag {
    fn pick(self) -> i32 { 2 }
}

trait Marker {}
trait Base {
    fn which(&self) -> i32 { 10 }
}
impl<T> Base for T {}
trait Sub: Base {
    fn which(&self) -> i32 { 20 }
}
struct Boxed<T>(T);
impl<T> Sub for Boxed<T> where T: Marker {}

macro_rules! match_or_split {
    ($e:expr, $( $( $p:pat_param )|+ => $b:expr ),+) => {
        match $e {
            $( $( $p => $b, )+ )+
        }
    };
}

static mut CTFE_ARR: i32 = {
    let x = &mut [10, 20, 30];
    x[0] += 5;
    x[0]
};

const CTFE_PTR: &u32 = {
    let mut a: u32 = 1;
    {
        let p: *mut u32 = &mut a;
        unsafe { *p = 7; }
    }
    &{ a }
};

struct MutRec { field: *mut i32 }
static mut MUT_STATIC: MutRec = MutRec { field: &mut [41] as *mut [i32] as *mut i32 };

const DEDUP_A: &[u64; 2] = &[11, 22];
struct PairRef { r: &'static [u64; 2] }
const DEDUP_B: &PairRef = &PairRef { r: DEDUP_A };

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Lazy assert format arg diverging expression must not panic in SSA builder.
    assert!(true, "{}", panic!("should not run"));

    // Large tuple behind type alias.
    let r: Rect = (Point { x: 3, y: 4 }, Point { x: 5, y: 6 });
    assert_eq!(rect_fst(r).x, 3);
    assert_eq!(rect_fst(r).y, 4);

    // `ref mut` in match and unsized `ref` binding.
    let mut p = Point { x: 10, y: 20 };
    match p {
        Point { ref mut x, .. } => *x += 2,
    }
    assert_eq!(p.x, 12);
    let mut opt = Some(5i32);
    match opt {
        Some(ref mut v) => *v += 3,
        None => {}
    }
    assert_eq!(opt, Some(8));
    let ref s_ref = *"abc";
    assert_eq!(s_ref, "abc");
    match *"xyz" {
        ref b => assert_eq!(b, "xyz"),
    }

    // Or-pattern with guard backtracking.
    let got = match Some((3i32, 42i32)) {
        Some((a, _) | (_, a)) if a > 10 => a,
        _ => 0,
    };
    assert_eq!(got, 42);

    // Array-to-slice cast `&[u8; N] as &[u8]`.
    let matched = match b".." as &[u8] {
        b"." if true => 1,
        b".." => 2,
        _ => 3,
    };
    assert_eq!(matched, 2);

    // `:pat` followed by `|` splits alternatives into separate arms.
    let res: Result<i64, i32> = Err(99);
    let widened: i64 = match_or_split!(res, Ok(v) | Err(v) => v as i64);
    assert_eq!(widened, 99);

    // Method resolution order & conditional where-bound filtering.
    let tt = &&Tag;
    assert_eq!(tt.pick(), 2);
    let b = Boxed(1i32);
    assert_eq!(b.which(), 10);

    // Discriminant PartialOrd, FP NaN PartialOrd, tuple ordering.
    assert!(BigDisc::Pos2 > BigDisc::Pos1);
    assert!(BigDisc::Pos2 < BigDisc::PosMax);
    let nan = 0.0 / 0.0;
    assert!(!(FloatWrap(nan) >= FloatWrap(0.0)));
    assert!((1i32, 2i32, 3i32) < (1i32, 2i32, 4i32));

    // CTFE `&mut`, writable `static mut`, and immutable const deduplication.
    assert_eq!(unsafe { CTFE_ARR }, 15);
    assert_eq!(*CTFE_PTR, 7);
    unsafe {
        *MUT_STATIC.field += 1;
        assert_eq!(*MUT_STATIC.field, 42);
    }
    assert_eq!(DEDUP_A as *const [u64; 2], DEDUP_B.r as *const [u64; 2]);

    42
}
"#,
        42,
    );
}

#[test]
fn type_inference_partial_annotations_and_coercions() {
    run_rust_both(
        r#"
const EMPTY_PTR: *const u8 = b"" as _;
const CHAR_LT: bool = 'A' < 'B';

fn take_u8_arr<const N: usize>(v: &[u8; N]) -> &[u8] { v }
fn fn_item(x: usize) -> usize { x + 1 }
fn apply_ref<T, F: Fn(T) -> T>(val: T, f: &F) -> T { f(val) }

fn shift_ret() -> isize {
    let a = 10;
    let b = 6;
    let s = 2usize;
    return (a + b) >> s;
}

fn match_ret_infer() -> u32 {
    let mut c = 0;
    match 1 {
        1 => { c += 7; c }
        _ => 0,
    }
}

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert!(!EMPTY_PTR.is_null());
    assert!(CHAR_LT);

    let x: _ = 12u16;
    let arr: [_; 3] = [1u8, 2, 3];
    assert_eq!(x, 12);
    assert_eq!(arr[2], 3);
    assert_eq!(take_u8_arr(&[4, 5]), &[4, 5]);
    assert_eq!(shift_ret(), 4);
    assert_eq!(match_ret_infer(), 7);

    // Closure inference via calls, fn-pointer coercion, match arms, and `&F` bounds.
    let f = { |i| i + 1 };
    assert_eq!(f(4), 5);
    let c = |v| v * 2;
    let fp: fn(usize) -> usize = c;
    assert_eq!(fp(9), 18);
    let picked = match 2 {
        2 => |_| 99,
        0 => fn_item,
        _ => unreachable!(),
    };
    assert_eq!(picked(1), 99);
    assert_eq!(apply_ref(5i32, &|n| n + 3), 8);

    // Uninitialized `let` and match guard binding inference.
    let uninit_int;
    uninit_int = { 1 + { 2 } * { 3 } };
    assert_eq!(7, uninit_int);
    let p;
    match 0 {
        ref mut z if { p = z as *const _; true } => assert_eq!(p, z as *const _),
        _ => unreachable!(),
    }

    // Fat-pointer `&ref` deref patterns on slices and `&str`.
    let &ref s_slice = &[10i32, 20] as &[_];
    assert_eq!(s_slice, &[10i32, 20] as &[_]);
    let &ref s_str = "hello";
    assert_eq!(s_str, "hello");

    // Reference auto-deref in numeric binary & compound assignment ops.
    let mut acc: i32 = 10;
    let d: i32 = 5;
    acc += &d;
    assert_eq!(acc + &d, 20);

    // Core `Option::as_ref` / `as_mut` and `transmute::<_, U>`.
    let mut opt = Some(3i32);
    *opt.as_mut().unwrap() += 4;
    assert_eq!(*opt.as_ref().unwrap(), 7);
    let bits: u32 = unsafe { core::mem::transmute::<_, u32>(1.0f32) };
    assert_eq!(bits, 0x3f80_0000);

    42
}
"#,
        42,
    );
}

#[test]
fn const_eval_structural_patterns_and_inline_const_blocks() {
    run_rust_both(
        r#"
#[derive(PartialEq, Eq)]
struct Pair { a: u16, b: u8 }

union Bits { a: u64, b: u64 }
const UNION_C: Bits = Bits { b: 0x1234 };

const ARR_PAT: [u8; 4] = [1, 2, 3, 4];
const U16_SLICE: &[u16] = &[10, 20, 30];
const BYTE_SLICE: &[u8] = b"hello";
const BYTE_ARR_REF: &[u8; 3] = b"foo";
const PAIR_PAT: Pair = Pair { a: 7, b: 9 };

trait ConstRefTrait {
    const DEFAULT_REF: &'static [u8; 3] = b"bar";
    const ITEM_REF: &'static [u8; 3];
}
impl ConstRefTrait for i32 {
    const ITEM_REF: &'static [u8; 3] = b"baz";
}

const S_TXT: &str = "abcd";
const S_BYTES: &[u8] = S_TXT.as_bytes();
const S_LEN: usize = S_BYTES.len();
const S_FIRST: u8 = S_BYTES[0];

const fn id_const<const N: u32>() -> u32 { N }
const fn match_const(x: i32) -> i32 {
    match x {
        0..=5 => 10,
        6.. => 20,
        _ => 30,
    }
}

const WRAP_RES: u8 = 250u8.wrapping_add(10);
const SAT_RES: u8 = 250u8.saturating_add(10);
const ROT_RES: u16 = 0x1234u16.rotate_left(4);
const POP_RES: u32 = 0b10110u32.count_ones();
const FROM_LE: u16 = u16::from_le_bytes([0x34, 0x12]);

enum E1 { A = 19 as isize }
enum E2 { B = E1::A as isize }

static STAT_A: usize = 77;
static STAT_B: usize = STAT_A;

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Structural const patterns (array, typed slice, byte slice, byte-array ref, struct, assoc ref).
    assert!(matches!([1u8, 2, 3, 4], ARR_PAT));
    assert!(!matches!([1u8, 2, 3, 5], ARR_PAT));
    assert!(matches!(&[10u16, 20, 30][..], U16_SLICE));
    assert!(matches!(b"hello" as &[u8], BYTE_SLICE));
    assert!(matches!(b"foo", BYTE_ARR_REF));
    assert!(matches!(Pair { a: 7, b: 9 }, PAIR_PAT));
    assert!(matches!((b"bar", b"baz"), (i32::DEFAULT_REF, i32::ITEM_REF)));

    // Inline `const { ... }` and promoted `&const { ... }`.
    let cval = const {
        let k = 6;
        k * 7
    };
    assert_eq!(cval, 42);
    let cref: &'static i32 = &const { match_const(9) };
    assert_eq!(*cref, 20);

    // Local `const` in array lengths and repeats.
    const LOCAL_N: usize = 3;
    let buf: [u8; LOCAL_N * 2] = [5; LOCAL_N * 2];
    assert_eq!(buf[5], 5);

    // Generic const fn, union const, static-to-static, enum disc, str/int const methods.
    assert_eq!(const { id_const::<11>() }, 11);
    assert_eq!(unsafe { UNION_C.a }, 0x1234);
    assert_eq!(STAT_B, 77);
    assert_eq!(E2::B as isize, 19);
    assert_eq!(S_LEN, 4);
    assert_eq!(S_FIRST, b'a');
    assert_eq!(WRAP_RES, 4);
    assert_eq!(SAT_RES, 255);
    assert_eq!(ROT_RES, 0x2341);
    assert_eq!(POP_RES, 3);
    assert_eq!(FROM_LE, 0x1234);

    42
}
"#,
        42,
    );
}

#[test]
fn dyn_trait_objects_vtables_supertraits_and_default_methods() {
    run_rust_both(
        r#"
trait Base {
    fn base_val(&self) -> i32;
}
trait Sub: Base {
    fn sub_val(&self) -> i32;
    fn bump(&mut self, delta: i32) -> i32;
}

struct Counter { v: i32 }
impl Base for Counter {
    fn base_val(&self) -> i32 { self.v }
}
impl Sub for Counter {
    fn sub_val(&self) -> i32 { self.v * 2 }
    fn bump(&mut self, delta: i32) -> i32 {
        self.v += delta;
        self.v
    }
}

impl dyn Base {
    fn doubled(&self) -> i32 { self.base_val() * 2 }
}

trait HasAssoc {
    type Output;
    fn get(&self) -> Self::Output;
}
impl HasAssoc for i32 {
    type Output = i32;
    fn get(&self) -> i32 { *self + 1 }
}
fn read_assoc<T: HasAssoc<Output = i32> + ?Sized>(x: &T) -> i32 {
    x.get()
}

trait DefaultSubst<T> {
    fn echo(&self, x: T) -> T { x }
}
impl DefaultSubst<isize> for isize {}
fn call_subst<T, V: DefaultSubst<T>>(v: V, x: T) -> T { v.echo(x) }

trait Cat {
    fn meow(&self) -> i32 { self.purr() + 1 }
    fn purr(&self) -> i32 { 10 }
}
impl Cat for isize {}

trait FromInt {
    fn from_int(x: isize) -> Self;
}
struct Wrap(isize);
impl FromInt for Wrap {
    fn from_int(x: isize) -> Self { Wrap(x) }
}
fn make_one<T: FromInt>() -> T { FromInt::from_int(7) }

fn call_base(b: &(dyn Base + 'static)) -> i32 {
    Base::base_val(b) + b.doubled()
}
fn call_fn_obj(f: &dyn Fn(i32) -> i32, x: i32) -> i32 {
    f(x)
}

static STATIC_COUNTER: Counter = Counter { v: 15 };
static STATIC_DYN: &'static (dyn Base + Sync) = &STATIC_COUNTER;

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // `&mut dyn Sub`, supertrait call, `&mut dyn -> &dyn` coercion, upcasting `&dyn Sub -> &dyn Base`.
    let mut c = Counter { v: 5 };
    let sub_mut: &mut dyn Sub = &mut c;
    assert_eq!(sub_mut.base_val(), 5);
    assert_eq!(sub_mut.sub_val(), 10);
    assert_eq!(sub_mut.bump(4), 9);
    assert_eq!(call_base(sub_mut), 27);
    assert_eq!(core::mem::size_of_val(sub_mut), 4);
    assert_eq!(core::mem::align_of_val(sub_mut), 4);

    // Static `&'static dyn Base`.
    assert_eq!(STATIC_DYN.base_val(), 15);

    // Associated type bindings on `dyn Trait` + `?Sized` generic instantiation.
    let n = 41i32;
    let obj: &dyn HasAssoc<Output = i32> = &n;
    assert_eq!(read_assoc(obj), 42);

    // Capturing closure coerced to `&dyn Fn(i32) -> i32`.
    let k = 10i32;
    let f: &dyn Fn(i32) -> i32 = &|x| x + k;
    assert_eq!(call_fn_obj(f, 3), 13);

    // Default method generic substitution, untyped int method dispatch, static trait method.
    assert_eq!(call_subst(0, 99), 99);
    assert_eq!(5.meow(), 11);
    let w: Wrap = make_one();
    assert_eq!(w.0, 7);

    42
}
"#,
        42,
    );
}

#[test]
fn ranges_destructuring_let_chains_hygiene_and_unions() {
    run_rust_both(
        r#"
use core::ops::{Range, RangeInclusive};

#[derive(Copy, Clone, PartialEq, Eq)]
struct Named { a: i32, b: i32 }

#[derive(Copy, Clone)]
struct TuplePair<S, T>(S, T);

enum WrapEnum<S, T> {
    Only(S, T),
}

type WrapAlias<S> = WrapEnum<S, i32>;

union RawU {
    a: i32,
    b: [u8; 4],
}

macro_rules! hyg_loop {
    ($e:expr) => {{
        let x = 100i32;
        'blk: loop {
            let mut sum = 0i32;
            for v in 0..3 {
                sum += v;
            }
            break 'blk ($e + sum + x - 103);
        }
    }};
}

macro_rules! hyg_lambda {
    ($e:expr) => {
        (|_x| { $e })(99)
    };
}

fn check_guard(x: Option<i32>) -> i32 {
    match x {
        Some(v) if let true = v > 5 => v * 2,
        _ => 0,
    }
}

fn match_slice(s: &[i32]) -> i32 {
    match s {
        &[0, x, 0, 0] => x,
        &[first, .., last] => first + last,
        _ => -1,
    }
}

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // First-class Range* values, const range, methods, for-in, and range slicing.
    const CR: Range<i32> = 2..5;
    let rf = 0.5..2.5;
    assert!(rf.contains(&1.5));
    assert!(!rf.contains(&2.5));
    let ri: RangeInclusive<i32> = 1..=4;
    assert!(ri.contains(&4));
    let mut rsum = 0i32;
    for i in CR {
        rsum += i;
    }
    assert_eq!(rsum, 9);
    let mut isum = 0i32;
    for i in ri {
        isum += i;
    }
    assert_eq!(isum, 10);
    let arr = [10, 20, 30, 40, 50];
    let rslice = 1..4;
    assert_eq!(&arr[rslice], &[20, 30, 40]);

    // Destructuring assignment (uninit tuple, swaps, rest, structs, tuple structs, enum alias, (..)).
    let (mut a, mut b);
    (a, b) = (1, 2);
    (b, a) = (a, b);
    assert_eq!((a, b), (2, 1));
    (a, .., b) = (10, 20, 30);
    assert_eq!((a, b), (10, 30));
    (..) = (7, 8);
    _ = 99;
    let n = Named { a: 3, b: 4 };
    Named { a: b, b: a } = n;
    assert_eq!((a, b), (4, 3));
    Named { a, .. } = Named { a: 11, b: 22 };
    assert_eq!(a, 11);
    TuplePair(a, b) = TuplePair(5, 6);
    assert_eq!((a, b), (5, 6));
    WrapAlias::Only(a, b) = WrapAlias::Only(7, 8);
    assert_eq!((a, b), (7, 8));
    [a, .., b] = [100, 200, 300, 400];
    assert_eq!((a, b), (100, 400));

    // Let-chains (`if let && let`, `while let &&`, match `if let` guard).
    let oa = Some(10i32);
    let ob = Some(20i32);
    let mut lc = 0i32;
    if let Some(x) = oa && let Some(y) = ob && x < y {
        lc = x + y;
    }
    assert_eq!(lc, 30);
    let mut cur = Some(3i32);
    let mut wsum = 0i32;
    while let Some(v) = cur && v > 0 {
        wsum += v;
        cur = Some(v - 1);
    }
    assert_eq!(wsum, 6);
    assert_eq!(check_guard(Some(7)), 14);
    assert_eq!(check_guard(Some(2)), 0);

    // Slice patterns on `&[T]`.
    assert_eq!(match_slice(&[0, 42, 0, 0]), 42);
    assert_eq!(match_slice(&[3, 9, 9, 4]), 7);

    // Macro hygiene: labels, locals, and closure params.
    let x = 15i32;
    let h1 = 'blk: loop {
        break 'blk hyg_loop!(x);
    };
    assert_eq!(h1, 15);
    let _x = 8i32;
    assert_eq!(hyg_lambda!(_x), 8);

    // Union destructuring pattern, float associated consts, range pattern.
    let u = RawU { a: 77 };
    unsafe {
        let RawU { a: ua } = u;
        assert_eq!(ua, 77);
    }
    assert!(f64::INFINITY > f64::MAX);
    assert!(f32::NAN != f32::NAN);
    let rpat = match 5i32 {
        1..=10 => 1,
        _ => 0,
    };
    assert_eq!(rpat, 1);

    // Auto-deref calling `&fn(i32) -> i32`.
    fn inc(v: i32) -> i32 { v + 1 }
    let fp: fn(i32) -> i32 = inc;
    let rfp: &fn(i32) -> i32 = &fp;
    assert_eq!(rfp(41), 42);

    42
}
"#,
        42,
    );
}
