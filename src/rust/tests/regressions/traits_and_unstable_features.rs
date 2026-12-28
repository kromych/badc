//! Traits, their associated types, and unstable features of the language.

use super::*;

#[test]
fn casts_by_traits_and_shadowed_methods() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

trait CastInto<T> {
    fn cast(self) -> T;
}
trait CastFrom<T> {
    fn cast_from(v: T) -> Self;
}
trait NumSuper: Copy + CastInto<usize> + CastInto<u16> + CastFrom<i64> + CastFrom<i8> {}

impl CastInto<usize> for u32 {
    fn cast(self) -> usize { self as usize }
}
impl CastInto<u16> for u32 {
    fn cast(self) -> u16 { self as u16 }
}
impl CastFrom<i64> for u32 {
    fn cast_from(v: i64) -> Self { (v + 100) as u32 }
}
impl CastFrom<i8> for u32 {
    fn cast_from(v: i8) -> Self { (v + 10) as u32 }
}
impl NumSuper for u32 {}

fn multi_supertrait_cast<N: NumSuper>(x: N) -> (usize, u16, N) {
    let a: usize = x.cast();
    let b: u16 = x.cast();
    let c: N = N::cast_from(2i8);
    (a, b, c)
}

#[derive(Clone, Copy)]
struct Stage(i32);
impl From<i32> for Stage {
    fn from(v: i32) -> Self { Stage(v) }
}
trait IntoVal {
    fn val(self) -> i32;
}
impl IntoVal for Stage {
    fn val(self) -> i32 { self.0 }
}
impl IntoVal for i32 {
    fn val(self) -> i32 { self }
}
fn inner_impl_tr(v: impl IntoVal) -> i32 { v.val() }
fn outer_impl_tr(stage: impl Into<Stage>) -> i32 {
    let stage = stage.into();
    inner_impl_tr(stage)
}

#[derive(Clone, Copy)]
struct DummyRange(i32, i32);
fn quotient(_a: DummyRange, _b: DummyRange, _f: bool) -> DummyRange {
    DummyRange(0, 0)
}
fn local_closure_shadows_fn(x: i32, y: i32) -> i32 {
    let quotient = |q: i32, by: i32| q / by;
    let r = DummyRange(1, 2);
    let _ = quotient(x, y);
    let _ = r.0;
    quotient(x, y)
}

mod hidden_push {
    pub trait ByteSink {
        fn push(&mut self, b: u8);
    }
}
fn inherent_push_not_hijacked(xs: &[i32]) -> Vec<i32> {
    let mut out = Vec::new();
    for &x in xs {
        out.push(x);
    }
    out
}

enum GArg {
    Type(i32),
    Other,
}
fn match_ergonomics_ref(opt: Option<&GArg>) -> i32 {
    if let Some(GArg::Type(v)) = opt {
        let p: &i32 = v;
        *p
    } else {
        0
    }
}

fn nested_if_let_tuple(a: Option<i32>, b: Option<i32>) -> (Option<i32>, i32) {
    if let Some(x) = a && x > 0 {
        (Some(x), 1)
    } else if let Some(y) = b {
        (None, y)
    } else {
        (None, 0)
    }
}

fn map_as_str_unwrap_or_ref_string<'a>(
    map: &'a HashMap<i32, String>,
    key: Option<i32>,
    fallback: &'a String,
) -> &'a str {
    key.and_then(|k| map.get(&k).map(String::as_str)).unwrap_or(fallback)
}

fn find_map_unwrap_or_default(xs: &[i32]) -> Vec<i32> {
    xs.iter()
        .find_map(|&x| if x > 10 { Some(vec![x, x + 1]) } else { None })
        .unwrap_or_default()
}

fn and_then_cloned(map: &HashMap<i32, Vec<i32>>, k: Option<i32>) -> Option<Vec<i32>> {
    k.and_then(|id| map.get(&id)).cloned()
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let a_slice: Arc<[u32]> = Default::default();
    let a_str: Arc<str> = Default::default();
    let r_slice: Rc<[u32]> = Default::default();
    let r_str: Rc<str> = Default::default();
    assert!(a_slice.is_empty() && a_str.is_empty() && r_slice.is_empty() && r_str.is_empty());

    let (u, s, c) = multi_supertrait_cast(7u32);
    assert_eq!(u, 7);
    assert_eq!(s, 7);
    assert_eq!(c, 12);

    assert_eq!(outer_impl_tr(33i32), 33);
    assert_eq!(local_closure_shadows_fn(84, 2), 42);
    assert_eq!(inherent_push_not_hijacked(&[3, 4, 5]), vec![3, 4, 5]);

    let g = GArg::Type(19);
    assert_eq!(match_ergonomics_ref(Some(&g)), 19);
    assert_eq!(nested_if_let_tuple(Some(5), None), (Some(5), 1));
    assert_eq!(nested_if_let_tuple(None, Some(9)), (None, 9));

    let mut smap: HashMap<i32, String> = HashMap::new();
    smap.insert(1, String::from("hit"));
    let fb = String::from("miss");
    assert_eq!(map_as_str_unwrap_or_ref_string(&smap, Some(1), &fb), "hit");
    assert_eq!(map_as_str_unwrap_or_ref_string(&smap, Some(2), &fb), "miss");

    assert_eq!(find_map_unwrap_or_default(&[1, 15, 2]), vec![15, 16]);
    assert_eq!(find_map_unwrap_or_default(&[1, 2]), Vec::<i32>::new());

    let mut vmap: HashMap<i32, Vec<i32>> = HashMap::new();
    vmap.insert(3, vec![7, 8]);
    assert_eq!(and_then_cloned(&vmap, Some(3)), Some(vec![7, 8]));

    42
}
"#,
        42,
    );
}

#[test]
fn macro_items_specialization_and_opaque_associated_types() {
    run_rust_both(
        r#"
#![feature(decl_macro, min_specialization, negative_impls, auto_traits, extern_types, const_trait_impl, pattern_types, pattern_type_macro, type_alias_impl_trait, impl_trait_in_assoc_type, ascii_char)]
use core::borrow::Borrow;

// 1. decl_macro: single-arm and multi-arm.
pub macro add_one($x:expr) {
    $x + 1
}

pub macro choose {
    (a) => { 10i32 },
    (b, $v:expr) => { $v * 2 },
}

// 2. min_specialization, negative_impls, auto trait, extern_types, const_trait_impl.
trait Describe {
    fn code(&self) -> i32;
}
impl<T> Describe for T {
    default fn code(&self) -> i32 { 1 }
}
impl Describe for i32 {
    fn code(&self) -> i32 { 7 }
}

unsafe auto trait SendLike {}
struct NoSendLike;
impl !SendLike for NoSendLike {}

unsafe extern "C" {
    pub type OpaqueHandle;
}

const trait TagVal {
    fn tag(&self) -> i32;
}
struct Tagged(i32);
const impl TagVal for Tagged {
    fn tag(&self) -> i32 { self.0 }
}

// 3. pattern_type! built-in type macro.
type SmallU32 = core::pattern_type!(u32 is 0..=255);

// 4. TAIT & impl_trait_in_assoc_type.
trait MakeSeq {
    type Seq: Iterator<Item = i32>;
    fn make(&self) -> Self::Seq;
}
struct Counter(i32);
impl MakeSeq for Counter {
    type Seq = impl Iterator<Item = i32>;
    fn make(&self) -> Self::Seq {
        (self.0..self.0 + 3).map(|x| x * 2)
    }
}

// 5. Equivalent/Borrow<Q> bound disambiguation with PartialEq::eq(self, key.borrow()).
trait Equiv2<K: ?Sized> {
    fn equiv2(&self, key: &K) -> bool;
}
impl<Q: ?Sized + Eq, K: ?Sized + Borrow<Q>> Equiv2<K> for Q {
    fn equiv2(&self, key: &K) -> bool {
        PartialEq::eq(self, key.borrow())
    }
}

fn check_if_let_chain(flag: bool, s: &str) -> i32 {
    if flag && let Ok(n) = s.parse() {
        let out: i32 = n;
        out + 1
    } else {
        0
    }
}

fn closure_unwrap_or_hint(flag: bool) -> i32 {
    let pick = || {
        let mut out = None;
        if flag {
            out = Some(11);
        }
        out
    };
    pick().unwrap_or(5)
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!(add_one!(5), 6);
    assert_eq!(choose!(a), 10);
    assert_eq!(choose!(b, 4), 8);

    assert_eq!(99i32.code(), 7);
    assert_eq!(true.code(), 1);
    assert_eq!(Tagged(13).tag(), 13);

    let _ptr: *const OpaqueHandle = core::ptr::null();
    let small: SmallU32 = 12;
    assert_eq!(unsafe { core::mem::transmute::<SmallU32, u32>(small) }, 12u32);

    let seq_sum: i32 = Counter(1).make().sum();
    assert_eq!(seq_sum, 2 + 4 + 6);

    let chars: Vec<char> = ('a'..='d').rev().collect();
    assert_eq!(chars, vec!['d', 'c', 'b', 'a']);

    let ascii = b"rust".as_ascii().unwrap();
    assert_eq!(ascii.as_str(), "rust");
    assert_eq!(ascii[0].to_u8(), b'r');

    let owned = String::from("hello");
    assert!("hello".equiv2(&owned));
    assert!(!"world".equiv2(&owned));

    assert_eq!(check_if_let_chain(true, "41"), 42);
    assert_eq!(check_if_let_chain(false, "41"), 0);

    let boxed_slice: Box<[i32]> = vec![1, 2, 3].into_boxed_slice();
    let s: &[_] = &boxed_slice;
    assert_eq!(s.len(), 3);

    assert_eq!(closure_unwrap_or_hint(true), 11);
    assert_eq!(closure_unwrap_or_hint(false), 5);

    42
}
"#,
        42,
    );
}

#[test]
fn metavariable_expressions_default_fields_and_deref_patterns() {
    run_rust_both(
        r#"
#![feature(iter_order_by, map_try_insert)]
#![feature(
    macro_metavar_expr,
    macro_metavar_expr_concat,
    default_field_values,
    decl_macro,
    deref_patterns,
    gen_blocks,
    final_associated_functions,
    macro_derive,
    const_option_ops,
    variant_count,
    new_range_api
)]

use std::collections::HashMap;
use std::num::NonZero;
use std::ops::Deref;

// 1. macro_metavar_expr & macro_metavar_expr_concat with leading-zero preservation.
macro_rules! mk_codes {
    ($($num:literal),* $(,)?) => {
        $(
            const ${concat(E, $num)}: i32 = $num + ${index()} as i32;
        )*
        const CODE_COUNT: usize = ${count($num)};
        const CODE_LEN: usize = {
            let mut n = 0usize;
            $(
                ${ignore($num)}
                n = ${len()};
            )*
            n
        };
    };
}
mk_codes!(0001, 0002, 0003);

// 2. Const partial fn(_) cast & NonZero::new in const.
const FN_PTR: fn(i32) -> i32 = (|x| x + 1) as fn(_) -> _;
const NZ_SEVEN: NonZero<u32> = NonZero::new(7).unwrap();

// 3. Default field values.
struct Config {
    base: i32 = 10,
    scale: i32 = 3,
}
const DEF_CFG: Config = Config { .. };

// 4. decl_macro definition-site import resolution + local macro inside block.
pub fn magic_seed() -> i32 { 19 }
mod helpers {
    use crate::magic_seed;
    pub macro get_seed() {
        magic_seed()
    }
}

// 5. dyn Trait: Deref supertrait + auto-deref through &dyn Trait.
trait NamedBox: Deref<Target = str> {
    fn tag(&self) -> i32;
}
struct MyNamed(String);
impl Deref for MyNamed {
    type Target = str;
    fn deref(&self) -> &str { &self.0 }
}
impl NamedBox for MyNamed {
    fn tag(&self) -> i32 { 5 }
}
fn inspect_dyn(b: &dyn NamedBox) -> usize {
    b.len() + (b.tag() as usize)
}

// 6. deref_patterns through Box<T>.
enum Node {
    Leaf(i32),
    Wrap(Box<Node>),
}
fn peel_node(n: &Node) -> i32 {
    match n {
        Node::Leaf(v) => *v,
        Node::Wrap(Node::Leaf(v)) => *v * 10,
        Node::Wrap(Node::Wrap(Node::Leaf(v))) => *v * 100,
        _ => -1,
    }
}

// 7. final associated function & macro_derive rule header.
trait FinalBase {
    final fn fixed(&self) -> i32 { 23 }
}
impl FinalBase for i32 {}

macro_rules! MyAttr {
    derive() ($($t:tt)*) => {};
}

// 8. variant_count, core::range, gen block / iter! macro.
enum Color { R, G, B }
const COLOR_COUNT: usize = core::mem::variant_count::<Color>();

fn gen_sum() -> i32 {
    let g = gen {
        yield 4i32;
        yield 6i32;
    };
    g.sum()
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!(E0001, 1);
    assert_eq!(E0002, 3);
    assert_eq!(E0003, 5);
    assert_eq!(CODE_COUNT, 3);
    assert_eq!(CODE_LEN, 3);
    assert_eq!(FN_PTR(9), 10);
    assert_eq!(NZ_SEVEN.get(), 7);

    let cfg = Config { base: 20, .. };
    assert_eq!(cfg.base + cfg.scale + DEF_CFG.base, 33);
    assert_eq!(helpers::get_seed!(), 19);

    macro local_add($x:expr) { $x + 2 }
    assert_eq!(local_add!(5), 7);

    let nb = MyNamed(String::from("abcd"));
    assert_eq!(inspect_dyn(&nb), 9);

    let tree = Node::Wrap(Box::new(Node::Wrap(Box::new(Node::Leaf(3)))));
    assert_eq!(peel_node(&tree), 300);

    assert_eq!(0i32.fixed(), 23);
    assert_eq!(COLOR_COUNT, 3);
    assert_eq!(gen_sum(), 10);

    let r = core::range::Range { start: 1i32, end: 4i32 };
    assert!(r.contains(&2));
    assert!(!r.contains(&4));

    assert!([1, 2, 3].iter().eq_by([2, 4, 6].iter(), |a, b| *a * 2 == *b));
    assert_eq!(b"a\nb".escape_ascii().to_string(), "a\\nb");
    assert_eq!("hello".floor_char_boundary(3), 3);
    assert_eq!("hello".ceil_char_boundary(3), 3);

    let mut map: HashMap<i32, i32> = HashMap::new();
    assert_eq!(*map.try_insert(1, 10).unwrap(), 10);
    assert!(map.try_insert(1, 20).is_err());

    let mut pairs = 0i32;
    for &[a, b] in [1i32, 2, 4].array_windows() {
        pairs += b - a;
    }
    assert_eq!(pairs, 3);

    42
}
"#,
        42,
    );
}

#[test]
fn try_blocks_trait_aliases_and_borrowed_buffers() {
    run_rust_both(
        r#"
#![feature(try_blocks, try_blocks_heterogeneous, yeet_expr, trait_alias, core_io_borrowed_buf, read_buf, const_trait_impl, const_option_ops)]
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::io::{BorrowedBuf, Read};
use std::mem::ManuallyDrop;
use std::num::NonZero;
use std::sync::Arc;

// 1. try_blocks + try bikeshed + yeet_expr + return/break escaping try block.
fn try_option(x: Option<i32>, y: Option<i32>) -> Option<i32> {
    try {
        let a = x?;
        let b = y?;
        if a < 0 {
            do yeet;
        }
        a + b
    }
}

fn try_bikeshed_result(ok: bool) -> Result<i32, &'static str> {
    let r = try bikeshed Result<i32, &'static str> {
        if !ok {
            do yeet "nope";
        }
        10
    };
    Ok(r? + 5)
}

fn try_return_escapes(early: bool) -> Result<i32, i32> {
    let _v: Result<i32, i32> = try {
        if early {
            return Ok(99);
        }
        7
    };
    _v
}

fn try_loop_break() -> i32 {
    let mut sum = 0i32;
    for i in 1i32..=5 {
        let r: Option<i32> = try {
            if i == 4 {
                break;
            }
            i
        };
        sum += r.unwrap_or(0);
    }
    sum
}

// 2. trait_alias.
trait ValLike = Copy + Clone + PartialEq;
fn dup_eq<T: ValLike>(x: T) -> bool {
    let y = x.clone();
    x == y
}

// 3. Const Option::or on None.
const OPT_OR: Option<i32> = None.or(Some(11));

// 4. Vec::into fn ref returning Arc<[u8]>.
fn vec_to_arc(v: Result<Vec<u8>, i32>) -> Result<Arc<[u8]>, i32> {
    v.map(Vec::into)
}

// 5. Box::new in map_err with dyn Display / generic Box.
fn map_err_box(r: Result<i32, i32>) -> Result<i32, Box<i32>> {
    r.map_err(Box::new)
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!(try_option(Some(3), Some(4)), Some(7));
    assert_eq!(try_option(Some(-1), Some(4)), None);
    assert_eq!(try_option(None, Some(4)), None);
    assert_eq!(try_bikeshed_result(true), Ok(15));
    assert_eq!(try_bikeshed_result(false), Err("nope"));
    assert_eq!(try_return_escapes(true), Ok(99));
    assert_eq!(try_return_escapes(false), Ok(7));
    assert_eq!(try_loop_break(), 6);
    assert!(dup_eq(12i32));
    assert_eq!(OPT_OR, Some(11));

    // ArrayWindows DoubleEndedIterator.
    let mut rev_acc = 0i32;
    for &[a, b] in [1i32, 3, 6].array_windows().rev() {
        rev_acc = rev_acc * 10 + (b - a);
    }
    assert_eq!(rev_acc, 32);

    // Arc::new_uninit_slice + BorrowedBuf + Read::read_buf_exact + assume_init.
    let mut bytes = Arc::new_uninit_slice(4);
    let mut buf = BorrowedBuf::from(Arc::get_mut(&mut bytes).unwrap());
    let mut src: &[u8] = b"rust";
    src.read_buf_exact(buf.unfilled()).unwrap();
    let bytes: Arc<[u8]> = unsafe { bytes.assume_init() };
    assert_eq!(&*bytes, b"rust");

    // Vec::into -> Arc<[u8]> and map_err(Box::new).
    let a = vec_to_arc(Ok(vec![1u8, 2, 3])).unwrap();
    assert_eq!(&*a, &[1u8, 2, 3]);
    assert_eq!(*map_err_box(Err(7)).unwrap_err(), 7);

    // Cow FromIterator, BTreeSet subset/superset/disjoint, NonZero<char>, mem::swap, ManuallyDrop.
    let cow_slice: Cow<[i32]> = [1i32, 2, 3].into_iter().collect();
    assert_eq!(&*cow_slice, &[1i32, 2, 3]);
    let mut s1 = BTreeSet::new();
    s1.insert(1i32);
    s1.insert(2i32);
    let mut s2 = BTreeSet::new();
    s2.insert(1i32);
    s2.insert(2i32);
    s2.insert(3i32);
    let mut s3 = BTreeSet::new();
    s3.insert(9i32);
    assert!(s1.is_subset(&s2));
    assert!(s2.is_superset(&s1));
    assert!(s1.is_disjoint(&s3));
    assert_eq!(NonZero::<char>::new('\0'), None);
    assert_eq!(NonZero::<char>::new('A').unwrap().get(), 'A');

    let mut prev = (0..=3usize).collect::<Vec<_>>();
    let mut cur = vec![0; 4];
    core::mem::swap(&mut prev, &mut cur);
    assert_eq!(cur[3], 3);

    let md: ManuallyDrop<Box<i32>> = ManuallyDrop::new(Box::new(5));
    assert_eq!(**md, 5);
    let _ = ManuallyDrop::into_inner(md);

    42
}
"#,
        42,
    );
}

#[test]
fn const_impls_niches_and_default_generic_associated_types() {
    run_rust_both(
        r#"
#![feature(derive_const, f16, const_trait_impl, associated_type_defaults, const_default)]
use std::collections::{BTreeSet, HashMap};
use std::mem::size_of;
use std::ops::ControlFlow;

// 1. const impl Default + #[derive_const(Default)] enum with #[default].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[derive_const(Default)]
enum Mode {
    Fast,
    #[default]
    Balanced,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Cfg {
    flags: u32,
    mode: Mode,
}

const impl Default for Cfg {
    fn default() -> Self {
        Self { flags: 7, mode: Mode::default() }
    }
}

const DEFAULT_CFG: Cfg = Cfg::default();

// 2. Multi-field struct niche + 2-variant enum with non-empty niche-tagged variant.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pair<'a> {
    id: u64,
    r: &'a u8,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Args<'a> {
    base: &'a u8,
    extra: Option<Pair<'a>>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind<'a> {
    Small(&'a u8),
    Big(u64, Args<'a>),
}

const _: () = {
    assert!(size_of::<Option<Pair<'static>>>() == 16);
    assert!(size_of::<Args<'static>>() == 24);
    assert!(size_of::<Kind<'static>>() == 32);
};

// 3. Default GAT on trait.
trait KeyLike {
    type Cache<V> = Vec<V>;
}
struct SimpleKey;
impl KeyLike for SimpleKey {}

fn use_default_gat<K: KeyLike>(v: i32) -> K::Cache<i32>
where
    K::Cache<i32>: Default,
{
    let _ = v;
    Default::default()
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Verify const impl + derive_const.
    assert_eq!(DEFAULT_CFG.flags, 7);
    assert_eq!(DEFAULT_CFG.mode, Mode::Balanced);

    // Verify niche-packed 2-variant enum construction, pattern matching, Eq, and Ord.
    static A: u8 = 10;
    static B: u8 = 20;
    let k1 = Kind::Small(&A);
    let k2 = Kind::Small(&B);
    let k3 = Kind::Big(1, Args { base: &A, extra: None });
    let k4 = Kind::Big(1, Args { base: &A, extra: Some(Pair { id: 9, r: &B }) });
    assert!(k1 == Kind::Small(&A));
    assert!(k1 != k2);
    assert!(k1 != k3);
    assert!(k3 != k4);
    assert!(k1 < k3);
    assert!(k3 < k4);
    let v1 = match k1 {
        Kind::Small(p) => *p as u64,
        Kind::Big(n, _) => n,
    };
    let v4 = match k4 {
        Kind::Small(p) => *p as u64,
        Kind::Big(n, args) => n + args.extra.unwrap().id + *args.extra.unwrap().r as u64,
    };
    assert_eq!(v1, 10);
    assert_eq!(v4, 30);

    // Verify f16 IEEE-754 binary16 round-trip.
    let h = 1.5f32 as f16;
    assert_eq!(h.to_bits(), 0x3e00u16);
    assert_eq!(f16::from_bits(0x3e00u16) as f32, 1.5f32);

    // Verify mutable range-slice indexing (`table[next..][huff] = val`).
    let mut table = [0u32; 6];
    let slice: &mut [u32] = &mut table;
    slice[2..][3] = 99;
    assert_eq!(table[5], 99);

    // Verify keyword format arg, BTreeSet::get, HashMap::reserve, ControlFlow, default GAT.
    let s = format!("{trait}", trait = "rust");
    assert_eq!(s.as_str(), "rust");
    let mut set = BTreeSet::new();
    set.insert(11i32);
    assert_eq!(set.get(&11), Some(&11));
    assert_eq!(set.get(&12), None);
    let mut map: HashMap<u32, u32> = HashMap::new();
    map.reserve(16);
    map.insert(1, 2);
    assert_eq!(map.get(&1), Some(&2));
    let cf: ControlFlow<i32, i32> = ControlFlow::Break(5);
    assert!(cf.is_break());
    assert!(!cf.is_continue());
    assert_eq!(cf.break_value(), Some(5));
    let c: Vec<i32> = use_default_gat::<SimpleKey>(1);
    assert!(c.is_empty());

    42
}
"#,
        42,
    );
}

/// A number has the fewest digits that no other number of its type is closer to.
#[test]
fn numbers_of_half_precision_are_written_with_their_own_digits() {
    run_rust_both(
        r#"
#![feature(f16)]
fn main() -> std::process::ExitCode {
    let max = f16::from_bits(0x7bff);
    assert_eq!(format!("{max:?} {max} {max:e} {max:.3}"), "65500.0 65500 6.55e4 65504.000");
    let tenth = 0.1f32 as f16;
    assert_eq!(format!("{tenth:?} {tenth:+} {tenth:.6}"), "0.1 +0.1 0.099976");
    let least = f16::from_bits(0x8001);
    assert_eq!(format!("{least:?} {least} {least:.2E}"), "-6e-8 -0.00000006 -5.96E-8");
    let special = [0x8000, 0x7c00, 0xfe00].map(f16::from_bits);
    assert_eq!(format!("{special:?}"), "[-0.0, inf, NaN]");
    42.into()
}
"#,
        42,
    );
}

#[test]
fn auto_traits_opaque_aliases_and_macro_transparency() {
    run_rust_both(
        r#"
#![feature(auto_traits, type_alias_impl_trait, decl_macro, rustc_attrs, option_into_flat_iter, iter_intersperse)]
use std::borrow::Cow;
use std::collections::HashSet;
use std::io::Write as IoWrite;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;
use std::ptr;

// 1. #![feature(auto_traits)] + From<D> blanket bound.
pub unsafe auto trait MyAuto {}
struct AutoTarget(u32);
struct AutoPayload(u32);
trait FromAuto<T> { fn from_auto(_: T) -> Self; }
impl<T: MyAuto> FromAuto<T> for AutoTarget {
    fn from_auto(_: T) -> Self { AutoTarget(7) }
}

// 2. #![feature(type_alias_impl_trait)] + #[define_opaque].
#[derive(Copy, Clone)]
struct ErasedData<S: Copy> {
    data: MaybeUninit<S>,
}
trait Erasable: Copy {
    type Storage: Copy;
}
impl Erasable for u64 {
    type Storage = [u8; 8];
}
type Erased<T: Erasable> = ErasedData<impl Copy>;

#[define_opaque(Erased)]
fn erase_val<T: Erasable>(v: T) -> Erased<T> {
    ErasedData::<<T as Erasable>::Storage> {
        data: unsafe { core::mem::transmute_copy(&v) },
    }
}
#[define_opaque(Erased)]
fn restore_val<T: Erasable>(e: Erased<T>) -> T {
    let ErasedData { data }: ErasedData<<T as Erasable>::Storage> = e;
    unsafe { core::mem::transmute_copy(&data) }
}

// 3. Macro 2.0 #[rustc_macro_transparency = "semiopaque"] + same-module item capture.
struct LocalDefId(u32);
struct OwnerId(u32);
trait IntoKey<K> { fn into_key(self) -> K; }
impl IntoKey<LocalDefId> for OwnerId { fn into_key(self) -> LocalDefId { LocalDefId(self.0) } }
macro_rules! maybe_into_key {
    (LocalDefId) => { impl IntoKey<LocalDefId> };
    ($K:ty) => { $K };
}
#[rustc_macro_transparency = "semiopaque"]
pub macro emit_fn($name:ident, $k:tt) {
    fn $name(x: maybe_into_key!($k)) -> u32 { x.into_key().0 }
}
emit_fn!(accept_key, LocalDefId);

// 4. Specialized builder chain (`Builder::source(...).bump(...).patches(...)`).
struct Patch(u32);
struct Builder<T> { base: u32, items: Vec<T> }
impl<T> Builder<T> {
    fn source(base: u32) -> Self { Builder { base, items: Vec::new() } }
    fn bump(mut self, d: u32) -> Self { self.base += d; self }
}
impl Builder<Patch> {
    fn patches(mut self, ps: Vec<Patch>) -> Self { self.items = ps; self }
}

// 5. RPIT early return Ok(None) 2-pass recheck.
fn rpit_early(flag: bool) -> Result<Option<impl Iterator<Item = u32>>, ()> {
    if flag {
        return Ok(None);
    }
    Ok(Some([1u32, 2, 3].into_iter()))
}

// 6. const *const c_char from C-string literal.
const EMPTY_CSTR: *const core::ffi::c_char = c"".as_ptr();

// 7. Uninit or-pattern enum.
enum Tag { A, B }

// 8. Macro shadowing hygiene (exclude_outer_shadowed_idents).
macro_rules! div_shadow {
    ($v:expr) => {
        let mut divisor = $v;
        divisor += 1;
        let _ = divisor;
    };
}

// 9. dyn std::io::Write with write!.
fn write_to_dyn_io(w: &mut dyn IoWrite, n: u32) {
    let _ = write!(w, "n={n}");
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Auto trait.
    let at = AutoTarget::from_auto(AutoPayload(1));
    assert_eq!(at.0, 7);

    // TAIT + #[define_opaque].
    let erased = erase_val(12345u64);
    assert_eq!(restore_val::<u64>(erased), 12345u64);

    // Macro 2.0 semiopaque.
    assert_eq!(accept_key(OwnerId(9)), 9);

    // Specialized builder chain.
    let b = Builder::source(10).bump(5).patches(vec![Patch(3), Patch(4)]);
    assert_eq!(b.base, 15);
    assert_eq!(b.items.len(), 2);

    // RPIT early return.
    assert!(rpit_early(true).unwrap().is_none());
    let sum: u32 = rpit_early(false).unwrap().unwrap().sum();
    assert_eq!(sum, 6);

    // Const C-string ptr.
    assert!(!EMPTY_CSTR.is_null());

    // Uninit or-pattern.
    let (Tag::A | Tag::B);

    // Shadowing hygiene.
    let divisor = 10u32;
    div_shadow!(20u32);
    assert_eq!(divisor, 10u32);

    // dyn std::io::Write.
    let mut buf: Vec<u8> = Vec::new();
    write_to_dyn_io(&mut buf, 42);
    assert_eq!(buf.as_slice(), b"n=42");

    // slice::split_first_chunk / last_chunk + NonZero + ptr::hash.
    let data: &[u8] = &[1, 2, 3, 4, 5, 6, 7, 8];
    let mut rem = data;
    let mut acc = 0u32;
    while let Some((chunk, rest)) = rem.split_first_chunk() {
        acc += u32::from_le_bytes(*chunk);
        rem = rest;
    }
    assert_eq!(acc, u32::from_le_bytes([1, 2, 3, 4]) + u32::from_le_bytes([5, 6, 7, 8]));
    let last4: &[u8; 4] = data.last_chunk().unwrap();
    assert_eq!(last4, &[5, 6, 7, 8]);
    let nz: NonZeroU32 = "7".parse().unwrap();
    assert_eq!(nz.checked_add(3).unwrap().get(), 10);
    assert_eq!(nz.saturating_add(5).get(), 12);

    // Cow<'static, _> partial annotation .into() in match + alias HashSet + str::split.
    let msg: Cow<'static, _> = match 1u8 {
        0 => "zero".into(),
        _ => String::from("one").into(),
    };
    assert_eq!(&*msg, "one");
    type MySet<V> = HashSet<V>;
    let mut hs = MySet::default();
    let feats: Cow<'static, str> = Cow::Borrowed("+a,-b,+c");
    for f in feats.split(',') {
        if let Some(f) = f.strip_prefix("+") {
            hs.insert(f);
        }
    }
    assert_eq!(hs.len(), 2);

    // for x in x shadowing vec inference + [].iter().map(f).
    let mut xs = Vec::new();
    xs.push(10u32);
    let mut total = 0u32;
    for xs in xs {
        total += xs;
    }
    assert_eq!(total, 10);
    let f = |x: &u32| *x + 1;
    let m = match true {
        true => [1u32, 2].iter().map(f),
        false => [].iter().map(f),
    };
    assert_eq!(m.sum::<u32>(), 5);

    // Option::into_flat_iter + Iterator::intersperse + core::ptr::hash.
    let flat: Vec<u32> = Some([1u32, 2]).into_flat_iter().collect();
    assert_eq!(flat, vec![1, 2]);
    let isp: Vec<u32> = [1u32, 2, 3].into_iter().intersperse(0).collect();
    assert_eq!(isp, vec![1, 0, 2, 0, 3]);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ptr::hash(&total as *const u32, &mut hasher);

    42
}
"#,
        42,
    );
}

#[test]
fn visitors_small_vectors_and_interners() {
    run_rust_both(
        r#"
use std::ops::ControlFlow;

trait Visitor<'a> {
    type Result;
}
trait Visitable<'a, V: Visitor<'a>> {
    type Extra: Copy;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result;
}
struct MiniVec<T>(Option<T>);
struct MiniIter<'a, T>(Option<&'a T>);
impl<'a, T> Iterator for MiniIter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        self.0.take()
    }
}
impl<'a, T> IntoIterator for &'a MiniVec<T> {
    type Item = &'a T;
    type IntoIter = MiniIter<'a, T>;
    fn into_iter(self) -> MiniIter<'a, T> {
        MiniIter(self.0.as_ref())
    }
}
impl<'a, V: Visitor<'a>, T> Visitable<'a, V> for Option<T>
where
    T: Visitable<'a, V>,
{
    type Extra = T::Extra;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result {
        if let Some(this) = self {
            return this.visit(v, extra);
        }
        panic!()
    }
}
impl<'a, V: Visitor<'a>> Visitable<'a, V> for u32 {
    type Extra = ();
    fn visit(&'a self, _v: &mut V, _extra: Self::Extra) -> V::Result {
        panic!()
    }
}
impl<'a, V: Visitor<'a>, T1, T2> Visitable<'a, V> for (T1, T2)
where
    T1: Visitable<'a, V, Extra = ()>,
    T2: Visitable<'a, V, Extra = ()>,
{
    type Extra = ();
    fn visit(&'a self, _v: &mut V, _extra: Self::Extra) -> V::Result {
        panic!()
    }
}
impl<'a, V: Visitor<'a>, T> Visitable<'a, V> for MiniVec<(u32, u32)>
where
    &'a MiniVec<(u32, u32)>: IntoIterator<Item = &'a T>,
    T: 'a + Visitable<'a, V>,
{
    type Extra = <T as Visitable<'a, V>>::Extra;
    fn visit(&'a self, v: &mut V, extra: Self::Extra) -> V::Result {
        for i in self {
            let _ = i.visit(v, extra);
        }
        panic!()
    }
}
struct EmptyV;
impl<'a> Visitor<'a> for EmptyV {
    type Result = ();
}

trait Interner {}
struct Ctx;
impl Interner for Ctx {}
trait TypeVisitor<I: Interner> {
    type Result;
}
trait TypeVisitable<I: Interner> {
    fn visit_with<V: TypeVisitor<I>>(&self, visitor: &mut V) -> V::Result;
}
struct SpanMark(u32);
impl<I: Interner> TypeVisitable<I> for SpanMark {
    fn visit_with<V: TypeVisitor<I>>(&self, _visitor: &mut V) -> V::Result {
        panic!()
    }
}
struct FlagVisitor;
impl<I: Interner> TypeVisitor<I> for FlagVisitor {
    type Result = ControlFlow<u32, ()>;
}
fn forward_visit<I: Interner, V: TypeVisitor<I>>(s: &SpanMark, v: &mut V) -> V::Result {
    s.visit_with(v)
}

struct Holder<T, const A: bool, const B: bool>(T);
type HolderAlias<T, const A: bool, const B: bool> = Holder<T, A, B>;
impl<T, const A: bool, const B: bool> Holder<T, A, B> {
    fn new(v: T) -> Self {
        Holder(v)
    }
}
fn make_holder<const A: bool, const B: bool>(v: u32) -> u32 {
    let h = HolderAlias::<_, A, B>::new(v);
    h.0 + if A { 1 } else { 0 } + if B { 2 } else { 0 }
}

trait FixedEnc {
    type ByteArray;
    fn from_bytes(b: &Self::ByteArray) -> Self;
}
impl FixedEnc for u32 {
    type ByteArray = [u8; 4];
    fn from_bytes(b: &[u8; 4]) -> Self {
        u32::from_le_bytes(*b)
    }
}
fn decode_fixed<T: FixedEnc<ByteArray = [u8; 4]>>(bytes: &[u8]) -> T {
    if let Ok(fixed) = bytes.try_into() {
        FixedEnc::from_bytes(fixed)
    } else {
        let fixed = [0u8; 4];
        FixedEnc::from_bytes(&fixed)
    }
}

trait ProcessSlice<T> {
    fn process<F: FnOnce() -> u32>(self, fallback: F) -> u32;
}
impl ProcessSlice<u32> for &[u32] {
    fn process<F: FnOnce() -> u32>(self, fallback: F) -> u32 {
        if self.is_empty() { fallback() } else { self[0] }
    }
}

fn check_let_chain(x: Option<u32>) -> Result<u32, ()> {
    if let Some(x) = x && x > 0 {
        Ok(x)
    } else {
        Err(())
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    if false {
        let x: Option<MiniVec<(u32, u32)>> = None;
        let mut v = EmptyV;
        Visitable::visit(&x, &mut v, ());
        let mut fv = FlagVisitor;
        let _cf: ControlFlow<u32, ()> = forward_visit::<Ctx, FlagVisitor>(&SpanMark(1), &mut fv);
    }

    assert_eq!(make_holder::<true, false>(10), 11);
    assert_eq!(decode_fixed::<u32>(&[7, 0, 0, 0]), 7);

    let data: &[u32] = &[12, 34];
    let value = if false { &[] as &[_] } else { data };
    assert_eq!(value.process(|| 99), 12);

    assert_eq!(check_let_chain(Some(5)), Ok(5));
    assert_eq!(check_let_chain(Some(0)), Err(()));

    let chained: Vec<u32> = [1u32, 2].into_iter().chain(None).collect();
    assert_eq!(chained, vec![1, 2]);
    assert_eq!("abc".bytes().len(), 3);

    let mut n = 0u32;
    let from_fn_sum: u32 = std::iter::from_fn(|| {
        if n < 3 {
            n += 1;
            Some(n)
        } else {
            None
        }
    })
    .sum();
    assert_eq!(from_fn_sum, 6);

    42
}
"#,
        42,
    );
}

#[test]
fn reified_functions_bit_sets_and_double_indexing() {
    run_rust_both(
        r#"
use std::ops::Index;
use std::path::{Path, PathBuf};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ValueMatch {
    Bool(bool),
    Num(u64),
    Other,
}

fn parse_match(s: &str) -> ValueMatch {
    s.parse::<bool>()
        .map(ValueMatch::Bool)
        .or_else(|_| s.parse::<u64>().map(ValueMatch::Num))
        .unwrap_or_else(|_| ValueMatch::Other)
}

fn reify_zst<R, F: Fn(u32) -> R + Copy>(_f: F) -> fn(u32) -> R {
    const {
        assert!(core::mem::size_of::<F>() == 0);
    }
    fn wrapper<R, F: Fn(u32) -> R + Copy>(x: u32) -> R {
        let f = unsafe { core::mem::conjure_zst::<F>() };
        f(x)
    }
    wrapper::<R, F>
}

fn inc_one(x: u32) -> u32 {
    x + 1
}

fn resolve_into_path(path: impl Into<PathBuf>) -> PathBuf {
    let path = path.into();
    if path.is_absolute() {
        path
    } else {
        let mut base = PathBuf::from("/tmp");
        base.push(path);
        base
    }
}

fn pick_dir(opt: &Option<PathBuf>) -> usize {
    let dir = if let Some(d) = opt {
        d
    } else {
        Path::new(".")
    };
    dir.as_os_str().len()
}

struct Frame<G, S, A> {
    node: G,
    successors: Option<S>,
    ann: A,
}

fn partial_vec_frame<G: Copy>(initial: G) -> usize {
    let mut stack: Vec<Frame<G, _, _>> = vec![Frame {
        node: initial,
        successors: None,
        ann: (),
    }];
    if let Some(f) = stack.last_mut() {
        f.successors.get_or_insert(vec![initial]);
    }
    stack[0].successors.as_ref().map_or(0, |v| v.len())
}

trait IdxLike: Copy {
    fn new(v: usize) -> Self;
    fn index(self) -> usize;
}
impl IdxLike for u32 {
    fn new(v: usize) -> Self { v as u32 }
    fn index(self) -> usize { self as usize }
}

struct MixedBitSet<T>(Vec<T>);
impl<T> MixedBitSet<T> {
    fn new_empty(_size: usize) -> Self { Self(Vec::new()) }
    fn insert(&mut self, v: T) { self.0.push(v); }
}

fn fill_bitset<T: IdxLike>(n: usize) -> usize {
    let mut set = MixedBitSet::new_empty(n);
    for i in (0..n).map(T::new) {
        set.insert(i);
    }
    set.0.len()
}

fn local_from_does_not_hijack_u32_from(b: u8) -> u32 {
    struct LocalRank(u32);
    impl From<LocalRank> for u32 {
        fn from(r: LocalRank) -> u32 { r.0 }
    }
    let _r = u32::from(LocalRank(7));
    u32::from(b)
}

struct DualIndex(u32);
impl Index<core::ops::RangeFull> for DualIndex {
    type Output = [u32];
    fn index(&self, _: core::ops::RangeFull) -> &[u32] { &[] }
}
impl Index<&u32> for DualIndex {
    type Output = u32;
    fn index(&self, _: &u32) -> &u32 { &self.0 }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert_eq!(parse_match("true"), ValueMatch::Bool(true));
    assert_eq!(parse_match("7"), ValueMatch::Num(7));
    assert_eq!(parse_match("nope"), ValueMatch::Other);

    let fp = reify_zst(inc_one);
    assert_eq!(fp(41), 42);

    let p = resolve_into_path(Path::new("rel"));
    assert_eq!(p, Path::new("/tmp/rel"));
    assert_eq!(pick_dir(&None), 1);
    assert_eq!(pick_dir(&Some(PathBuf::from("abcd"))), 4);

    assert_eq!(partial_vec_frame(9u8), 1);
    assert_eq!(fill_bitset::<u32>(5), 5);
    assert_eq!(local_from_does_not_hijack_u32_from(19), 19);

    assert_eq!("hello_world".trim_prefix("hello_"), "world");
    assert_eq!("hello_world".trim_suffix("_world"), "hello");
    let chained: Vec<u32> = core::iter::chain([1u32, 2], [3u32, 4]).collect();
    assert_eq!(chained, vec![1, 2, 3, 4]);

    let di = DualIndex(55);
    let k = 0u32;
    let vals: Vec<u32> = [&k].into_iter().map(|kk| di[kk]).collect();
    assert_eq!(vals, vec![55]);

    42
}
"#,
        42,
    );
}

#[test]
fn goals_projections_and_associated_interners() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::ops::ControlFlow::{Break, Continue};

pub trait Interner: Copy {
    type Ty: Copy + Into<Self::Term> + Into<Self::GenericArg>;
    type Term: Copy;
    type GenericArg: Copy;
    type Predicate: Copy + UpcastFrom<Self, TraitRef<Self>>;
    type Clause: Copy + UpcastFrom<Self, ProjectionClause<Self>>;
}

pub trait SolverDelegate {
    type Interner: Interner;
}

pub trait Upcast<I, T> {
    fn upcast(self, cx: I) -> T;
}
pub trait UpcastFrom<I, T> {
    fn upcast_from(from: T, cx: I) -> Self;
}
impl<I, F, T: UpcastFrom<I, F>> Upcast<I, T> for F {
    fn upcast(self, cx: I) -> T { T::upcast_from(self, cx) }
}
impl<I, T> UpcastFrom<I, T> for T {
    fn upcast_from(from: T, _: I) -> T { from }
}

#[derive(Copy, Clone)]
pub struct Goal<I, P> {
    pub cx: I,
    pub pred: P,
}

impl<I: Copy, P> Goal<I, P> {
    pub fn with<Q>(self, cx: I, p: impl Upcast<I, Q>) -> Goal<I, Q> {
        Goal { cx, pred: p.upcast(cx) }
    }
}

#[derive(Copy, Clone)]
pub enum GoalSource {
    ImplWhereBound,
}

#[derive(Copy, Clone)]
pub struct TraitRef<I>(pub I, pub u32);

pub struct Alias<I: Interner, K>(pub I, pub K, pub u32);
#[derive(Copy, Clone)]
pub struct AliasTermKind<I>(pub I);
#[derive(Copy, Clone)]
pub struct AliasTyKind<I>(pub I);
pub type AliasTy<I> = Alias<I, AliasTyKind<I>>;
pub type AliasTerm<I> = Alias<I, AliasTermKind<I>>;

impl<I: Interner> AliasTy<I> {
    pub fn new(cx: I, kind: AliasTyKind<I>, _args: impl IntoIterator<Item: Into<I::GenericArg>>) -> AliasTy<I> {
        Alias(cx, kind, 1)
    }
}

impl<I: Interner> AliasTerm<I> {
    pub fn new(cx: I, kind: AliasTermKind<I>, _args: impl IntoIterator<Item: Into<I::GenericArg>>) -> AliasTerm<I> {
        Alias(cx, kind, 2)
    }
}

pub struct ProjectionClause<I: Interner> {
    pub projection_term: AliasTerm<I>,
    pub term: I::Term,
}

pub struct EvalCtxt<D>(pub D);

pub struct ReplaceProjectionWith<'a, I: Interner, D: SolverDelegate<Interner = I>> {
    pub ecx: &'a mut EvalCtxt<D>,
    pub mapping: &'a HashMap<u32, Vec<I::Term>>,
}

trait GoalKind<D, I = <D as SolverDelegate>::Interner>: Sized
where
    D: SolverDelegate<Interner = I>,
    I: Interner,
{
    fn collect_reqs(
        _ecx: &mut EvalCtxt<D>,
        reqs: impl IntoIterator<Item = (GoalSource, Goal<I, I::Predicate>)>,
    ) -> usize {
        reqs.into_iter().count()
    }

    fn run_goal(
        ecx: &mut EvalCtxt<D>,
        cx: I,
        goal: Goal<I, Self>,
        tr: TraitRef<I>,
        nested: Vec<I::Predicate>,
    ) -> usize
    where
        I::Predicate: From<u32>;
}

#[derive(Copy, Clone)]
struct TraitGoal<I>(I);

impl<D, I> GoalKind<D> for TraitGoal<I>
where
    D: SolverDelegate<Interner = I>,
    I: Interner,
{
    fn run_goal(
        ecx: &mut EvalCtxt<D>,
        cx: I,
        goal: Goal<I, Self>,
        tr: TraitRef<I>,
        nested: Vec<I::Predicate>,
    ) -> usize
    where
        I::Predicate: From<u32>,
    {
        let mut map: HashMap<_, Vec<_>> = HashMap::default();
        let _folder = ReplaceProjectionWith { ecx, mapping: &map };
        let _ = &mut map;
        Self::collect_reqs(
            ecx,
            [goal.with(cx, tr)]
                .into_iter()
                .chain(nested.into_iter().map(|pred| goal.with(cx, pred)))
                .map(|goal| (GoalSource::ImplWhereBound, goal)),
        )
    }
}

fn build_projection<I: Interner>(
    cx: I,
    k: AliasTermKind<I>,
    t1: I::Ty,
    t2: I::Ty,
    mode: u32,
) -> I::Clause
where
    I::Clause: From<u32>,
{
    let (projection_term, term) = if mode == 0 {
        (AliasTerm::new(cx, k, [t1]), t1.into())
    } else if mode == 1 {
        (AliasTerm::new(cx, k, [t1]), t1.into())
    } else if mode == 2 {
        (AliasTerm::new(cx, k, [t2]), t2.into())
    } else {
        panic!("bad mode")
    };
    let pred = ProjectionClause { projection_term, term }.upcast(cx);
    pred
}

pub enum Reason<T> {
    BitIncompat,
    Other(T),
}

pub enum Answer<R, T> {
    Yes,
    No(Reason<T>),
    If(R),
}

impl<R, T> Answer<R, T> {
    fn and(self, rhs: Answer<R, T>) -> Answer<R, T> {
        match (self, rhs) {
            (Answer::Yes, other) | (other, Answer::Yes) => other,
            (lhs, _) => lhs,
        }
    }
    fn or(self, rhs: Answer<R, T>) -> Answer<R, T> {
        match (self, rhs) {
            (Answer::Yes, _) | (_, Answer::Yes) => Answer::Yes,
            (_, rhs) => rhs,
        }
    }
}

enum Quantifier {
    ThereExists,
    ForAll,
}

impl Quantifier {
    fn apply<R, T, I>(&self, iter: I) -> Answer<R, T>
    where
        I: IntoIterator<Item = Answer<R, T>>,
    {
        let (init, try_fold_f): (_, fn(_, _) -> _) = match self {
            Self::ThereExists => (Answer::No(Reason::BitIncompat), |accum: Answer<R, T>, next| {
                match accum.or(next) {
                    Answer::Yes => Break(Answer::Yes),
                    maybe => Continue(maybe),
                }
            }),
            Self::ForAll => (Answer::Yes, |accum: Answer<R, T>, next| {
                let answer = accum.and(next);
                match answer {
                    Answer::No(_) => Break(answer),
                    maybe => Continue(maybe),
                }
            }),
        };
        let (Continue(result) | Break(result)) = iter.into_iter().try_fold(init, try_fold_f);
        result
    }
}

#[derive(Copy, Clone)]
struct Ctx;
#[derive(Copy, Clone)]
struct MyTy(u32);
#[derive(Copy, Clone)]
struct MyTerm(u32);
#[derive(Copy, Clone)]
struct MyArg(u32);
#[derive(Copy, Clone)]
struct MyPred(u32);
#[derive(Copy, Clone)]
struct MyClause(u32);

impl From<MyTy> for MyTerm {
    fn from(t: MyTy) -> Self { Self(t.0) }
}
impl From<MyTy> for MyArg {
    fn from(t: MyTy) -> Self { Self(t.0) }
}
impl From<u32> for MyPred {
    fn from(x: u32) -> Self { Self(x) }
}
impl From<u32> for MyClause {
    fn from(x: u32) -> Self { Self(x) }
}
impl UpcastFrom<Ctx, TraitRef<Ctx>> for MyPred {
    fn upcast_from(from: TraitRef<Ctx>, _: Ctx) -> MyPred { MyPred(from.1) }
}
impl UpcastFrom<Ctx, ProjectionClause<Ctx>> for MyClause {
    fn upcast_from(from: ProjectionClause<Ctx>, _: Ctx) -> MyClause { MyClause(from.projection_term.2) }
}
impl Interner for Ctx {
    type Ty = MyTy;
    type Term = MyTerm;
    type GenericArg = MyArg;
    type Predicate = MyPred;
    type Clause = MyClause;
}

struct Del;
impl SolverDelegate for Del {
    type Interner = Ctx;
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let mut ecx = EvalCtxt(Del);
    let n = <TraitGoal<Ctx> as GoalKind<Del>>::run_goal(
        &mut ecx,
        Ctx,
        Goal { cx: Ctx, pred: TraitGoal(Ctx) },
        TraitRef(Ctx, 1),
        vec![MyPred(2), MyPred(3)],
    );
    assert_eq!(n, 3);

    let c = build_projection(Ctx, AliasTermKind(Ctx), MyTy(10), MyTy(20), 2);
    assert_eq!(c.0, 2);

    let mut args: Vec<MyArg> = Vec::new();
    let opt_ty: Option<MyTy> = Some(MyTy(7));
    args.extend([MyArg(1)].into_iter().chain(opt_ty.map(|t| t.into())));
    assert_eq!(args.len(), 2);
    assert_eq!(args[1].0, 7);

    let items: Vec<Answer<u32, u64>> = vec![Answer::No(Reason::BitIncompat), Answer::Yes];
    let ans = Quantifier::ThereExists.apply(items.into_iter().map(|x| x));
    assert!(matches!(ans, Answer::Yes));

    42
}
"#,
        42,
    );
}

#[test]
fn merged_references_and_collected_results() {
    run_rust_both(
        r#"
#![feature(control_flow_into_value, try_blocks)]
#![feature(deref_patterns, iterator_try_collect, new_range_api, try_blocks)]

use core::cell::RefCell;
use core::marker::PhantomData;
use core::ops::{ControlFlow, Deref};
use core::range::RangeToInclusive;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Tag(u32);

struct IndexVec<I, T> {
    raw: Vec<T>,
    _m: PhantomData<I>,
}

impl<I, T> IndexVec<I, T> {
    fn new() -> Self {
        Self { raw: Vec::new(), _m: PhantomData }
    }
    fn with_capacity(n: usize) -> Self {
        Self { raw: Vec::with_capacity(n), _m: PhantomData }
    }
    fn push(&mut self, v: T) {
        self.raw.push(v);
    }
    fn len(&self) -> usize {
        self.raw.len()
    }
}

impl<I, T> FromIterator<T> for IndexVec<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(iter: It) -> Self {
        Self { raw: iter.into_iter().collect(), _m: PhantomData }
    }
}

struct DerefWrap<T>(Vec<T>);
impl<T> Deref for DerefWrap<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.raw_slice()
    }
}
impl<T> DerefWrap<T> {
    fn raw_slice(&self) -> &[T] {
        &self.0
    }
}

trait Score {
    fn score(&self) -> i32;
}
struct Item(i32);
impl Score for Item {
    fn score(&self) -> i32 {
        self.0
    }
}

fn check_nested_ref_lub<'a>(flag: bool, a: &'a &'a DerefWrap<i32>, b: &'a [i32]) -> &'a [i32] {
    if flag { a } else { b }
}

fn check_try_collect() -> Result<IndexVec<Tag, IndexVec<u32, i32>>, &'static str> {
    let groups: &[&[i32]] = &[&[1, 2], &[3, 4]];
    let out = groups
        .iter()
        .map(|g| g.iter().map(|&x| Ok::<i32, &'static str>(x * 2)).try_collect::<IndexVec<_, _>>())
        .try_collect::<IndexVec<Tag, _>>()?;
    Ok(out)
}

fn check_result_idxvec_collect() -> Result<IndexVec<Tag, i32>, &'static str> {
    let vals: &[i32] = &[5, 6];
    let out = vals
        .iter()
        .map(|&x| Ok::<i32, &'static str>(x + 1))
        .collect::<Result<IndexVec<Tag, _>, _>>()?;
    Ok(out)
}

fn check_tuple_block_coercion(flag: bool) -> (Box<dyn Score>, i32) {
    if flag {
        let b = Box::new(Item(7));
        (b, 1)
    } else {
        (Box::new(Item(9)), 2)
    }
}

fn check_guard_shadow_and_err_assign(opt: Option<u32>, xs: &[u32]) -> i32 {
    let mut picked = None;
    match xs {
        [a] if let Some(opt) = opt => {
            picked = Some((opt, *a));
        }
        _ => {}
    }

    struct LocalErr;
    let mut acc = if xs.is_empty() { Err(LocalErr) } else { Ok(None) };
    for &x in xs {
        if let Ok(cur) = acc {
            if let Some(prev) = cur {
                if prev != x {
                    acc = Err(LocalErr);
                }
            } else {
                acc = Ok(Some(x));
            }
        }
    }
    let a_val = match acc {
        Ok(Some(v)) => v as i32,
        _ => 0,
    };
    let p_val = match picked {
        Some((p, q)) => (p + q) as i32,
        None => 0,
    };
    a_val + p_val
}

fn check_try_block_deferred_init(v: Option<i32>) -> i32 {
    let slot;
    let res: Option<i32> = try {
        slot = v?;
        slot + 10
    };
    res.unwrap_or(0)
}

fn check_closure_ref_deref_merge(a: Option<Box<i32>>, b: &[i32]) -> i32 {
    let mut sum = 0;
    let mut visit = |p: &i32, acc: &mut i32| {
        *acc += *p;
    };
    match 0u32 {
        0 => {
            if let Some(r) = a.as_ref() {
                visit(r, &mut sum);
            }
        }
        _ => {
            for r in b.iter() {
                visit(r, &mut sum);
            }
        }
    }
    sum
}

macro_rules! assign_status {
    ($st:ident = $v:expr) => {
        $st = $v;
    };
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let r = RangeToInclusive { last: 9u128 };
    assert_eq!(r.last, 9);

    let cf: ControlFlow<i32, i32> = ControlFlow::Continue(4);
    assert_eq!(cf.map_continue(|x| x + 1).into_value(), 5);
    assert_eq!(true.ok_or(7i32), Ok(()));
    assert_eq!(false.ok_or_else(|| 7i32), Err(7i32));

    let rc = RefCell::new(3i32);
    let old = rc.replace_with(|v| *v + 4);
    assert_eq!(old, 3);
    assert_eq!(*rc.borrow(), 7);

    let bx: Box<[i32]> = vec![10, 20].into_boxed_slice();
    let bsum = match bx {
        [x, y] => x + y,
        _ => 0,
    };
    assert_eq!(bsum, 30);

    let w = DerefWrap(vec![1, 2, 3]);
    let wr = &w;
    let sl = check_nested_ref_lub(true, &wr, &[9]);
    assert_eq!(sl.len(), 3);

    let nested = check_try_collect().unwrap();
    assert_eq!(nested.len(), 2);
    assert_eq!(nested.raw[1].raw[1], 8);

    let flat = check_result_idxvec_collect().unwrap();
    assert_eq!(flat.raw[0], 6);

    let mut vinfo = IndexVec::<Tag, _>::with_capacity(2);
    vinfo.push(11u32);
    assert_eq!(vinfo.raw[0], 11);

    let (sc, n) = check_tuple_block_coercion(true);
    assert_eq!(sc.score() + n, 8);

    assert_eq!(check_guard_shadow_and_err_assign(Some(5), &[4]), 13);

    let cnt: Option<u64> = Some(0);
    assert!(Some(0) == cnt);

    assert_eq!(check_try_block_deferred_init(Some(12)), 22);
    assert_eq!(check_closure_ref_deref_merge(Some(Box::new(3)), &[4, 5]), 3);

    let mut st = 0i32;
    assign_status!(st = 42);
    st
}
"#,
        42,
    );
}

#[test]
fn elaborated_clauses_and_upcasts() {
    run_rust_both(
        r#"
use std::collections::VecDeque;
use core::marker::PhantomData;
use core::ops::Deref;

#[derive(Copy, Clone)]
struct Ctx;
#[derive(Copy, Clone)]
struct Clause(i32);
#[derive(Copy, Clone)]
struct Pred(i32);

trait UpcastFrom<I, T> {
    fn upcast_from(from: T, cx: I) -> Self;
}
trait Upcast<I, T> {
    fn upcast(self, cx: I) -> T;
}
impl<I, T, U: UpcastFrom<I, T>> Upcast<I, U> for T {
    fn upcast(self, cx: I) -> U {
        U::upcast_from(self, cx)
    }
}
impl UpcastFrom<Ctx, Clause> for Pred {
    fn upcast_from(c: Clause, _: Ctx) -> Self {
        Pred(c.0)
    }
}
impl UpcastFrom<Ctx, Clause> for Clause {
    fn upcast_from(c: Clause, _: Ctx) -> Self {
        c
    }
}

struct Oblig<O> {
    pred: O,
}
impl<O> Oblig<O> {
    fn new(cx: Ctx, p: impl Upcast<Ctx, O>) -> Oblig<O> {
        Oblig { pred: p.upcast(cx) }
    }
}
type PredOblig = Oblig<Pred>;

trait Elab<I> {}
impl Elab<Ctx> for PredOblig {}
impl Elab<Ctx> for Clause {}

struct ElabIter<I, O> {
    items: Vec<O>,
    idx: usize,
    _m: PhantomData<I>,
}
impl<I, O: Elab<I>> Iterator for ElabIter<I, O> {
    type Item = O;
    fn next(&mut self) -> Option<O> {
        if self.idx < self.items.len() {
            let v = core::mem::replace(&mut self.items[self.idx], unsafe { core::mem::zeroed() });
            self.idx += 1;
            Some(v)
        } else {
            None
        }
    }
}
fn elaborate<I, O: Elab<I>>(_cx: I, obs: impl IntoIterator<Item = O>) -> ElabIter<I, O> {
    ElabIter {
        items: obs.into_iter().collect(),
        idx: 0,
        _m: PhantomData,
    }
}

struct InnerCtxt;
impl InnerCtxt {
    fn register_obligations(&self, obs: impl IntoIterator<Item = PredOblig>) -> i32 {
        let mut s = 0;
        for o in obs {
            s += o.pred.0;
        }
        s
    }
}
struct OuterCtxt(InnerCtxt);
impl Deref for OuterCtxt {
    type Target = InnerCtxt;
    fn deref(&self) -> &InnerCtxt {
        &self.0
    }
}

#[derive(Clone)]
struct SmallBuf<A> {
    val: i32,
    _m: PhantomData<A>,
}
impl<A> SmallBuf<A> {
    fn new() -> Self {
        SmallBuf { val: 0, _m: PhantomData }
    }
    fn push(&mut self, v: i32) {
        self.val += v;
    }
}

fn check_queue_pat_scan(xs: impl IntoIterator<Item = (i32, i32)>) -> Vec<(i32, SmallBuf<[i32; 1]>)> {
    let mut out = vec![];
    let mut q: VecDeque<_> = xs
        .into_iter()
        .map(|(k, v)| {
            (k, {
                let mut b = SmallBuf::new();
                b.push(v);
                b
            })
        })
        .collect();
    while let Some((k, spans)) = q.pop_front() {
        if false {
            q.extend([(0, 1)].into_iter().map(|(nk, nv)| {
                let mut spans = spans.clone();
                spans.push(nv);
                (nk, spans)
            }));
        } else {
            out.push((k, spans));
        }
    }
    out
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let cx = Ctx;
    let ocx = OuterCtxt(InnerCtxt);
    let clauses = [Clause(10), Clause(15)];

    let fm_obs: Vec<_> = clauses
        .iter()
        .copied()
        .filter_map(|c| Some(c).map(|c2| Oblig::new(cx, c2)))
        .collect();
    let el_obs: Vec<_> = elaborate(cx, clauses.iter().copied().map(|c| Oblig::new(cx, c))).collect();
    let mut ext = None;
    if false {
        ext = Some(Oblig::new(cx, Clause(1)));
    }
    let all: Vec<_> = el_obs.into_iter().chain(fm_obs).chain(ext).collect();
    let sum = ocx.register_obligations(all);

    let qres = check_queue_pat_scan([(1, 2), (3, 5)]);
    let qsum = qres[0].1.val + qres[1].1.val;

    struct Wrap(i32);
    let raw_boxes = vec![Box::new(10i32), Box::new(20i32)];
    let mapped_wraps: Vec<Wrap> = raw_boxes
        .iter()
        .map(|item| {
            let item = Wrap(**item + 1);
            item
        })
        .collect();
    let msum = mapped_wraps[0].0 + mapped_wraps[1].0;
    if sum == 50 && qsum == 7 && msum == 32 { 42 } else { 1 }
}
"#,
        42,
    );
}

#[test]
fn competing_take_methods_and_the_arity_of_closures() {
    run_rust_both(
        r#"
#![feature(default_field_values, option_reference_flattening)]
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CStr;
use std::fmt::Debug;
use std::iter;
use std::marker::PhantomData;

enum OutputKind {
    Human {
        color: bool = true,
        width: usize = 80,
    },
    Json,
}
impl Default for OutputKind {
    fn default() -> Self { OutputKind::Human { .. } }
}

#[derive(Default)]
struct ConfigDefaults {
    retries: u32 = 3,
    kind: OutputKind,
}

const CSTR_HELLO: &CStr = unsafe { CStr::from_bytes_with_nul_unchecked(b"hello\0") };

unsafe extern "C-unwind" fn add_unwind(a: i32, b: i32) -> i32 {
    a + b
}

trait IntoCb<F: ?Sized> {
    fn invoke(self, x: i32) -> i32;
}
impl<F: Fn(i32) -> i32> IntoCb<dyn Fn(i32) -> i32> for F {
    fn invoke(self, x: i32) -> i32 {
        self(x)
    }
}
impl<F: Fn(i32, i32) -> i32> IntoCb<dyn Fn(i32, i32) -> i32> for F {
    fn invoke(self, x: i32) -> i32 {
        self(x, 1)
    }
}
fn run_cb<F: ?Sized, A>(f: A, x: i32) -> i32
where
    A: IntoCb<F>,
{
    f.invoke(x)
}

#[derive(Clone)]
struct MiniIdxVec<I, T> {
    raw: Vec<T>,
    _m: PhantomData<I>,
}
impl<I, T> MiniIdxVec<I, T> {
    fn new() -> Self {
        MiniIdxVec {
            raw: Vec::new(),
            _m: PhantomData,
        }
    }
    fn len(&self) -> usize {
        self.raw.len()
    }
}
impl<I, T> FromIterator<T> for MiniIdxVec<I, T> {
    fn from_iter<It: IntoIterator<Item = T>>(it: It) -> Self {
        MiniIdxVec {
            raw: it.into_iter().collect(),
            _m: PhantomData,
        }
    }
}

// Competing generic `take(&mut self, h: Handle) -> T` must not shadow `Iterator::take`.
struct FakeHandle(u32);
struct FakeOwnedStore<T>(Vec<T>);
impl<T> FakeOwnedStore<T> {
    fn take(&mut self, _h: FakeHandle) -> T {
        self.0.pop().unwrap()
    }
}

fn with_cx<R>(f: impl FnOnce(i32) -> R) -> R {
    f(7)
}
fn dbg_fmt(d: &dyn Debug) -> bool {
    format!("{d:?}").len() > 0
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // Default field values in derive(Default)
    let cfg = ConfigDefaults::default();
    let cfg_ok = match cfg.kind {
        OutputKind::Human { color, width } => cfg.retries == 3 && color && width == 80,
        OutputKind::Json => false,
    };

    // Option::flatten_ref / flatten_mut + SplitWhitespace::rev
    let nested: Option<Option<i32>> = Some(Some(9));
    let flat_r = nested.as_ref().flatten_ref();
    let mut nested_m: Option<Option<i32>> = Some(Some(4));
    let flat_m = nested_m.as_mut().flatten_mut();
    let words: Vec<&str> = "one two three".split_whitespace().rev().collect();
    let opt_str_ok = flat_r == Some(&9) && flat_m == Some(&mut 4) && words == vec!["three", "two", "one"];

    // CStr const eval + extern "C-unwind" transmute
    let fp: unsafe extern "C-unwind" fn(i32, i32) -> i32 = add_unwind;
    let raw_ptr: *const () = fp as *const ();
    let fp2: unsafe extern "C-unwind" fn(i32, i32) -> i32 = unsafe { std::mem::transmute(raw_ptr) };
    let ffi_ok = CSTR_HELLO.to_bytes() == b"hello" && unsafe { fp2(10, 5) } == 15;

    // Arity-sensitive trait-bound closure inference
    let cb_ok = run_cb::<dyn Fn(i32) -> i32, _>(|x| x + 2, 5) == 7;

    // Entry or_insert_with tuple-container inference
    let mut map = HashMap::new();
    let entry = map.entry(1i32).or_insert_with(|| (HashSet::new(), Vec::new()));
    entry.0.insert(10u32);
    entry.1.push(20u32);
    let map_ok = map.get(&1).is_some_and(|(s, v)| s.contains(&10) && v.len() == 1);

    // &with_cx(|x| ...) coerced to &dyn Debug without forcing closure return to dyn Debug
    let dbg_ok = dbg_fmt(&with_cx(|x| x * 3));

    // Binary op closure return hint + slice::from_raw_parts hint
    let depth = || 2 * 3;
    let arr = [10u8, 20, 30];
    let sl: &[u8] = unsafe { std::slice::from_raw_parts(arr.as_ptr(), 3) };
    let bin_sl_ok = sl.len() < depth();

    // iter::repeat(MiniIdxVec::new()).take(N).collect() with competing OwnedStore::take
    #[derive(Clone)]
    struct VarIdx;
    #[derive(Clone)]
    struct FieldIdx;
    let nested_iv: MiniIdxVec<VarIdx, MiniIdxVec<FieldIdx, u32>> =
        iter::repeat(MiniIdxVec::new()).take(3usize).collect();
    let mut fake = FakeOwnedStore(vec![1i32]);
    let iv_ok = nested_iv.len() == 3 && fake.take(FakeHandle(0)) == 1;

    // BTreeMap entry + or_insert_with(Default::default).insert
    let mut bm = BTreeMap::new();
    bm.entry(2u32).or_insert_with(HashSet::<i32>::default).insert(99i32);
    let bm_ok = bm.get(&2).is_some_and(|s| s.contains(&99));

    if cfg_ok && opt_str_ok && ffi_ok && cb_ok && map_ok && dbg_ok && bin_sl_ok && iv_ok && bm_ok {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn scrutinee_temporaries_promotion_and_forwarding_impls() {
    run_rust_both(
        r#"
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::fmt;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

// 1. ArenaAllocatable<IsCopy> vs concrete IsNotCopy disambiguation
struct IsCopy;
struct IsNotCopy;
trait Allocatable<C = IsNotCopy> {
    fn tag(&self) -> u32;
}
impl<T: Copy> Allocatable<IsCopy> for T {
    fn tag(&self) -> u32 { 1 }
}
struct Features {
    items: Vec<u32>,
}
impl Allocatable<IsNotCopy> for Features {
    fn tag(&self) -> u32 { 2 + self.items.len() as u32 }
}
fn alloc_one<T: Allocatable<C>, C>(v: T) -> u32 {
    v.tag()
}

// 2. Concrete trait impl forwarding to inherent method via Deref coercion
struct RawSlice {
    data: Vec<i32>,
}
impl std::ops::Deref for RawSlice {
    type Target = [i32];
    fn deref(&self) -> &[i32] { &self.data }
}
trait InternerLike {
    fn check_args(&self, args: &RawSlice) -> i32;
}
struct MyCtxt {
    bias: i32,
}
impl MyCtxt {
    fn check_args(&self, args: &[i32]) -> i32 {
        let mut s = self.bias;
        for x in args { s += *x; }
        s
    }
}
impl InternerLike for MyCtxt {
    fn check_args(&self, args: &RawSlice) -> i32 {
        self.check_args(args)
    }
}

// 3. Scrutinee temp drops before `else` in `if let`, and `extend_scope` across `if`/`match`
struct MiniLock {
    held: Cell<bool>,
}
struct MiniGuard<'a> {
    lock: &'a MiniLock,
    val: i32,
}
impl<'a> Drop for MiniGuard<'a> {
    fn drop(&mut self) {
        self.lock.held.set(false);
    }
}
impl MiniLock {
    fn lock(&self, v: i32) -> MiniGuard<'_> {
        assert!(!self.held.get(), "lock already held");
        self.held.set(true);
        MiniGuard { lock: self, val: v }
    }
}
impl<'a> MiniGuard<'a> {
    fn get(&self) -> Option<i32> {
        if self.val > 0 { Some(self.val) } else { None }
    }
}

// 4. Static rvalue promotion of `&[Cow::Borrowed(...)]`
fn static_cows() -> &'static [Cow<'static, str>] {
    &[Cow::Borrowed("alpha"), Cow::Borrowed("beta")]
}

// 5. Prelim const eval deferral on enum array before layout resolution
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum AsciiByte {
    A = 65,
    B = 66,
    C = 67,
    D = 68,
}
const BASE_4: [AsciiByte; 4] = [AsciiByte::A, AsciiByte::B, AsciiByte::C, AsciiByte::D];

// 7. BufWriter::drop flush into shared sink
#[derive(Debug)]
struct SharedSink(Rc<RefCell<Vec<u8>>>);
impl Write for SharedSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// 8. Enclosing impl Trait in scope (`impl fmt::Display` picks `Display::fmt` over `Debug::fmt`)
struct Sym(&'static str);
impl fmt::Debug for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DEBUG:")?;
        f.write_str(self.0)
    }
}
impl fmt::Display for Sym {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
struct SymPrinter(Sym);
impl fmt::Display for SymPrinter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = Sym(self.0.0);
        s.fmt(f)
    }
}

// 9. No auto-deref move of droppable type out of &T into by-value trait method
trait ConsumeVal {
    fn consume_tag(self) -> i32;
}
impl ConsumeVal for Vec<i32> {
    fn consume_tag(self) -> i32 { 10 + self.len() as i32 }
}
impl ConsumeVal for &Vec<i32> {
    fn consume_tag(self) -> i32 { 20 + self.len() as i32 }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. Cow From impls + no deref-move of droppable Vec
    let pb = PathBuf::from("/tmp/x");
    let cp: Cow<'_, Path> = Cow::from(&pb);
    let os = OsString::from("hello");
    let co: Cow<'_, OsStr> = Cow::from(&os);
    let cs = CString::new("abc").unwrap();
    let cc: Cow<'_, CStr> = Cow::from(&cs);
    let v = vec![1, 2, 3];
    let r = &v;
    let cow_ok = cp.to_str() == Some("/tmp/x")
        && co.to_str() == Some("hello")
        && cc.to_bytes() == b"abc"
        && r.consume_tag() == 23
        && v.len() == 3;

    // 2. ArenaAllocatable<IsCopy> vs IsNotCopy
    let arena_ok = alloc_one(7u32) == 1 && alloc_one(Features { items: vec![1, 2, 3] }) == 5;

    // 3. Concrete trait impl forwarding to inherent method with Deref coercion
    let cx = MyCtxt { bias: 10 };
    let raw = RawSlice { data: vec![1, 2, 3] };
    let deref_fwd_ok = <MyCtxt as InternerLike>::check_args(&cx, &raw) == 16;

    // 4. Static rvalue promotion of &[Cow::Borrowed(...)]
    let sc = static_cows();
    let promo_ok = sc.len() == 2 && &*sc[0] == "alpha" && &*sc[1] == "beta";

    // 5. if let drops guard before else + extend_scope across if
    let lk = MiniLock { held: Cell::new(false) };
    let lock_ok = if let Some(x) = lk.lock(0).get() {
        x == 99
    } else {
        let g2 = lk.lock(5);
        g2.val == 5
    };
    let rc = RefCell::new(vec![10i32, 20, 30]);
    let borrowed_ref: &Vec<i32> = if lock_ok { &rc.borrow() } else { &rc.borrow() };
    let ext_ok = borrowed_ref.len() == 3 && borrowed_ref[2] == 30;

    // 6. Array destructuring assignment with droppable elements (no double-free)
    let mut a = vec![1usize, 2];
    let mut b = vec![3usize, 4, 5];
    let mut c = vec![6usize];
    [a, b, c] = [b, c, a];
    let arr_ok = a == vec![3, 4, 5] && b == vec![6] && c == vec![1, 2];

    // 7. Box<dyn DoubleEndedIterator>::by_ref() vtable ABI
    let mut boxed_it: Box<dyn DoubleEndedIterator<Item = i32>> = Box::new(vec![10, 20, 30].into_iter());
    let mut sum = 0;
    for x in boxed_it.by_ref().rev().take(2) {
        sum += x;
    }
    let dyn_it_ok = sum == 50 && boxed_it.next() == Some(10);

    // 8. Prelim const eval deferral on enum array
    let const_ok = BASE_4[0] as u8 == 65 && BASE_4[3] as u8 == 68;

    // 9. BufWriter::drop flush + into_inner
    let sink = Rc::new(RefCell::new(Vec::new()));
    {
        let mut bw = BufWriter::new(SharedSink(sink.clone()));
        bw.write_all(b"hello ").unwrap();
    }
    {
        let mut bw2 = BufWriter::new(SharedSink(sink.clone()));
        bw2.write_all(b"world").unwrap();
        let _inner = bw2.into_inner().unwrap();
    }
    let bw_ok = sink.borrow().as_slice() == b"hello world";

    // 10. Enclosing impl Display in scope
    let disp = format!("{}", SymPrinter(Sym("swap")));
    let disp_ok = disp == "swap";

    if cow_ok
        && arena_ok
        && deref_fwd_ok
        && promo_ok
        && lock_ok
        && ext_ok
        && arr_ok
        && dyn_it_ok
        && const_ok
        && bw_ok
        && disp_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn guards_of_match_arms_packed_objects_and_wide_discriminants() {
    run_rust_both(
        r#"
use std::cell::Cell;
use std::mem::{self, ManuallyDrop};
use std::ptr::addr_of;

// 1. Guard temp drop scope (lock released before arm body)
struct GuardLock { held: Cell<bool> }
struct GuardToken<'a>(&'a GuardLock, bool);
impl<'a> Drop for GuardToken<'a> {
    fn drop(&mut self) { self.0.held.set(false); }
}
impl GuardLock {
    fn lock(&self) -> GuardToken<'_> {
        assert!(!self.held.get(), "guard temp leaked into arm body");
        self.held.set(true);
        GuardToken(self, true)
    }
}

// 2. #[repr(i128)] enum with discriminant > u64::MAX
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(i128)]
enum BigDisc {
    A(Box<u64>) = 0,
    B(usize) = u64::MAX as i128 + 1,
}

// 3. DST struct destructuring & packed(2) dyn Trait
struct DstFoo<T: ?Sized> { a: u16, b: T }
trait DstBar { fn get(&self) -> usize; }
impl DstBar for usize { fn get(&self) -> usize { *self } }

#[repr(C, packed(2))]
struct PackedDyn<T: ?Sized>(u8, ManuallyDrop<T>);

struct NestedP<T: ?Sized>([u8; 32], T);
type NestedAck<T> = NestedP<NestedP<T>>;

// 4. Multiple repr(align), packed(4) reordering, niches, tagless 1-variant enum
#[repr(align(4))]
#[repr(align(16))]
#[repr(align(8))]
struct AlignMax16(i32);

#[repr(packed(4))]
struct Pack4Reorder { a: u8, b: f32, c: i64, d: u16 }
#[repr(C, packed(4))]
struct Pack4C { a: u8, b: f32, c: i64, d: u16 }

#[repr(packed)]
struct Pack1<T: Copy>(T);

enum SmallE { A = 1, B = 2, C = 3 }
enum SingleWrap<T> { V(T) }
#[repr(u8)]
enum SingleWrapU8<T> { V(T) }
#[derive(Copy, Clone)]
enum ZstBig { Tag = 0xDEADBEE }
const ZST_VAL: usize = ZstBig::Tag as usize;

#[repr(align(16))]
enum AlignEnum16 { Foo { x: u32 }, Bar { y: u32 } }
#[repr(align(4))]
enum AlsoAlignEnum16 { Foo { inner: AlignEnum16 }, Bar }

fn f32_exact() -> f32 { 9007199791611905.0 }

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. Match guard temp drop
    let gl = Some(GuardLock { held: Cell::new(false) });
    let guard_ok = match gl {
        Some(ref z) if z.lock().1 => z.lock().1,
        _ => false,
    };

    // 2. let-else closure capture with Copy field on non-Copy enum (no double-free)
    enum CEnum { One, Two(usize), Three(String, isize) }
    let ce = CEnum::Three(String::from("three"), 42);
    let c1 = || { let CEnum::One = ce else { return true; }; false };
    let c2 = || { let CEnum::Two(_x) = ce else { return true; }; false };
    let c3 = || { let CEnum::Three(s, _) = &ce else { return false; }; s == "three" };
    let closure_ok = c1() && c2() && c3();

    // 3. #[repr(i128)] enum eq, ord, and match
    let ba = BigDisc::A(Box::new(7));
    let bb = BigDisc::B(0);
    let i128_ok = ba != bb && ba < bb && matches!(bb, BigDisc::B(0));

    // 4. Identity cast is rvalue (not lvalue)
    let mut lv = 0i32;
    let rv = &(lv as i32);
    lv = 1;
    let cast_ok = (&lv as *const i32 != rv as *const i32) && *rv == 0;

    // 5. ASCII whitespace excludes \x0b + escape_unicode + concat! + exact f32 + cast_unsigned
    let ws: Vec<&str> = "a\x0Bb c".split_ascii_whitespace().collect();
    let esc: String = '\u{10401}'.escape_unicode().collect();
    let f32_s = f32_exact().to_string();
    let cat = concat!(1, 2, 3, 4f32, 4.0, 'a', true);
    let cu: u128 = i128::cast_unsigned(-1i128);
    let str_ok = ws == vec!["a\x0Bb", "c"]
        && esc == "\\u{10401}"
        && f32_s == "9007200000000000"
        && cat == "12344.0atrue"
        && cu == u128::MAX;

    // 6. RangeInclusive size_hint + Range Debug
    let mut ri = 0u8..=255u8;
    let ri_ok = ri.size_hint() == (256, Some(256))
        && ri.next() == Some(0)
        && ri.size_hint() == (255, Some(255))
        && format!("{:?}", 0..=10) == "0..=10"
        && format!("{:?}", ..=10) == "..=10";

    // 7. DST struct destructuring + packed(2) dyn Trait + turbofish Box deref size_of_val
    let df = DstFoo { a: 0, b: 11usize };
    let df_ref: &DstFoo<dyn DstBar> = &df;
    let &DstFoo { a: _, b: ref bar } = df_ref;
    let pd = PackedDyn(0, ManuallyDrop::new(1usize));
    let pd_s: &PackedDyn<usize> = &pd;
    let pd_u: &PackedDyn<dyn Send> = pd_s;
    let off_s = unsafe { addr_of!(pd_s.1).cast::<u8>().offset_from(addr_of!(pd_s.0)) };
    let off_u = unsafe { addr_of!(pd_u.1).cast::<u8>().offset_from(addr_of!(pd_u.0)) };
    let bx: Box<NestedAck<[u8; 0]>> = Box::new(NestedP([0; 32], NestedP([0; 32], [0; 0])));
    let sz_s = mem::size_of_val::<NestedAck<_>>(&bx);
    let by: Box<NestedAck<[u8]>> = bx;
    let sz_u = mem::size_of_val::<NestedAck<_>>(&by);
    let dst_ok = bar.get() == 11
        && mem::size_of_val(pd_s) == mem::size_of_val(pd_u)
        && mem::align_of_val(pd_s) == mem::align_of_val(pd_u)
        && off_s == off_u
        && sz_s == 64
        && sz_u == 64;

    // 8. Align/packed/niche/zst-enum layouts
    let z = ZstBig::Tag;
    let layout_ok = mem::align_of::<AlignMax16>() == 16
        && mem::size_of::<Pack4Reorder>() == 16
        && mem::size_of::<Pack4C>() == 20
        && mem::size_of::<Option<SmallE>>() == 1
        && mem::size_of::<Option<(Pack1<&()>, bool)>>() == 9
        && mem::align_of::<Option<(Pack1<&()>, bool)>>() == 1
        && mem::size_of::<SingleWrap<i32>>() == 4
        && mem::size_of::<SingleWrapU8<i32>>() > 4
        && mem::size_of::<AlsoAlignEnum16>() == 16
        && ZST_VAL == 0xDEADBEE
        && (z as usize) == 0xDEADBEE;

    // 9. Thin-ref fixed-size array rest binding (`ref tail @ ..` -> `&[T; 2]`)
    let arr = ["foo", "bar", "baz"];
    let rest_ok = match arr {
        [ref first, ref tail @ ..] => {
            *first == "foo" && tail.len() == 2 && tail[0] == "bar" && tail[1] == "baz"
        }
    };

    if guard_ok
        && closure_ok
        && i128_ok
        && cast_ok
        && str_ok
        && ri_ok
        && dst_ok
        && layout_ok
        && rest_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}

#[test]
fn vector_lanes_and_transitive_supertrait_bounds() {
    run_rust_both(
        r#"
#[cfg(target_arch = "x86_64")]
use core::arch::x86_64::*;
use core::marker::PhantomData;
use core::ops::Add;

trait MultiLane<Lanes> {
    fn to_lanes(self) -> Lanes;
    fn from_lanes(lanes: Lanes) -> Self;
}

trait Vec4Bound<M: Machine>: MultiLane<[M::Lane; 4]> + Copy {}

trait Machine: Copy {
    type Lane: Copy + MultiLane<[u32; 4]> + Add<Output = Self::Lane>;
    type Wide: Vec4Bound<Self>;

    fn vec<V, A>(self, a: A) -> V
    where
        V: MultiLane<A>,
    {
        V::from_lanes(a)
    }
}

#[derive(Copy, Clone)]
struct TagA;

#[derive(Copy, Clone)]
struct LaneVec<T>([u32; 4], PhantomData<T>);

impl<T: Copy> Add for LaneVec<T> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        LaneVec(
            [
                self.0[0] + rhs.0[0],
                self.0[1] + rhs.0[1],
                self.0[2] + rhs.0[2],
                self.0[3] + rhs.0[3],
            ],
            PhantomData,
        )
    }
}

impl<T: Copy> MultiLane<[u32; 4]> for LaneVec<T> {
    fn to_lanes(self) -> [u32; 4] {
        self.0
    }
    fn from_lanes(x: [u32; 4]) -> Self {
        LaneVec(x, PhantomData)
    }
}

#[derive(Copy, Clone)]
struct Pair2<W>([W; 2]);

// Competing 2-lane MultiLane impl.
impl<W: Copy> MultiLane<[W; 2]> for Pair2<W> {
    fn to_lanes(self) -> [W; 2] {
        self.0
    }
    fn from_lanes(x: [W; 2]) -> Self {
        Pair2(x)
    }
}

type WideAvx<T> = Pair2<Pair2<LaneVec<T>>>;

impl<T: Copy> MultiLane<[LaneVec<T>; 4]> for WideAvx<T> {
    fn to_lanes(self) -> [LaneVec<T>; 4] {
        [self.0[0].0[0], self.0[0].0[1], self.0[1].0[0], self.0[1].0[1]]
    }
    fn from_lanes(x: [LaneVec<T>; 4]) -> Self {
        Pair2([Pair2([x[0], x[1]]), Pair2([x[2], x[3]])])
    }
}

#[derive(Copy, Clone)]
struct AvxMach<T>(PhantomData<T>);

impl<T: Copy> Vec4Bound<AvxMach<T>> for WideAvx<T> {}

impl<T: Copy> Machine for AvxMach<T> {
    type Lane = LaneVec<T>;
    type Wide = WideAvx<T>;
}

fn make_wide<Mach: Machine>(a: Mach::Lane, b: Mach::Lane) -> Mach::Wide {
    Mach::Wide::from_lanes([a, b, a, b])
}

fn run_mach<Mach: Machine>(m: Mach, base: Mach::Lane) -> u32 {
    // 1. Generic Add default Rhs=Self rhs_has inference (`base + incr`).
    let incr = m.vec([1u32, 2, 3, 4]);
    let sum = base + incr;

    // 2. Transitive supertrait bound args on associated type (`Mach::Wide: MultiLane<[Mach::Lane; 4]>`),
    //    including local initialized from helper returning `Mach::Wide` (`sd.to_lanes()[0]`).
    let k = m.vec([10u32, 20, 30, 40]);
    let sd = make_wide::<Mach>(sum, k);
    let lane0: Mach::Lane = sd.to_lanes()[0];
    let lanes = sd.to_lanes();
    lane0.to_lanes()[0] + lanes[1].to_lanes()[1]
}

fn find_tools_patterns(arch: u8, emu: bool, raw: &str) -> i32 {
    // 3. Match arm array-ref vs slice-ref LUB coercion.
    let hosts = match arch {
        0 => &["X86"],
        1 => &["X64"],
        2 => {
            if emu {
                &["ARM64", "X64", "X86"][..]
            } else {
                &["ARM64", "X86"]
            }
        }
        _ => return 0,
    };
    // 4. core::iter::once_with + flatten chained onto typed iterator inferring nested `None`.
    let extra: Vec<(usize, Option<u32>)> = core::iter::once((hosts.len(), Some(1u32)))
        .chain(core::iter::once_with(|| Some((hosts.len() + 1, None))).flatten())
        .collect();
    // 5. Shadowing `let Some(val) = val else { ... }` propagating `val > max_vers` back to `.parse().ok()`.
    let mut max_vers = 10;
    for s in [raw] {
        let val = Some(s).and_then(|x| x.trim_start_matches('v').replace('.', "").parse().ok());
        let Some(val) = val else { continue };
        if val > max_vers {
            max_vers = val;
        }
    }
    max_vers + (extra[0].0 as i32) + if extra.len() == 2 && extra[1].1.is_none() { 0 } else { 100 }
}

fn partial_array_from_fn<const N: usize>(xs: &[u32]) -> u32 {
    let mut it = xs.iter().copied();
    let mut input: [_; N] = core::array::from_fn(|_| it.next().unwrap());
    let mut sum = 0u32;
    for s in input[..N].iter() {
        sum += *s;
    }
    input[0] = sum;
    input[0]
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let m: AvxMach<TagA> = AvxMach(PhantomData);
    let base: LaneVec<TagA> = m.vec([11u32, 0, 0, 0]);
    let mach_res = run_mach(m, base); // (11 + 1) + 20 = 32
    let ft_ok = find_tools_patterns(2, false, "v1.4") == 16
        && find_tools_patterns(2, true, "v2.0") == 23
        && find_tools_patterns(0, false, "v0.5") == 11;

    #[cfg(not(target_arch = "x86_64"))]
    let simd_ok = true;
    #[cfg(target_arch = "x86_64")]
    let simd_ok = unsafe {
        _mm256_zeroupper();
        let a = _mm_set_epi32(4, 3, 2, 1);
        let ins = _mm_insert_epi32(a, 99, 2);
        let mv = _mm_move_epi64(ins);
        let eq64 = _mm_cmpeq_epi64(_mm_set_epi64x(7, 5), _mm_set_epi64x(9, 5));
        let eq16 = _mm_cmpeq_epi16(_mm_set_epi16(1, 2, 3, 4, 5, 6, 7, 8), _mm_set_epi16(1, 0, 3, 0, 5, 0, 7, 8));
        let pk = _mm_packus_epi16(
            _mm_set_epi16(300, -5, 10, 20, 30, 40, 50, 60),
            _mm_set_epi16(0, 1, 2, 3, 4, 5, 6, 7),
        );
        let shl = _mm_shufflelo_epi16(_mm_set_epi16(8, 7, 6, 5, 4, 3, 2, 1), 0b00_01_10_11);
        let shh = _mm_shufflehi_epi16(_mm_set_epi16(8, 7, 6, 5, 4, 3, 2, 1), 0b00_01_10_11);
        let ulo32 = _mm_unpacklo_epi32(_mm_set_epi32(4, 3, 2, 1), _mm_set_epi32(40, 30, 20, 10));
        let uhi32 = _mm_unpackhi_epi32(_mm_set_epi32(4, 3, 2, 1), _mm_set_epi32(40, 30, 20, 10));
        let avx_a = _mm256_set_epi32(8, 7, 6, 5, 4, 3, 2, 1);
        let avx_b = _mm256_set_epi32(80, 70, 60, 50, 40, 30, 20, 10);
        let avx_ulo32 = _mm256_unpacklo_epi32(avx_a, avx_b);
        let avx_uhi32 = _mm256_unpackhi_epi32(avx_a, avx_b);
        let avx_ulo64 = _mm256_unpacklo_epi64(
            _mm256_set_epi64x(4, 3, 2, 1),
            _mm256_set_epi64x(40, 30, 20, 10),
        );
        let avx_uhi64 = _mm256_unpackhi_epi64(
            _mm256_set_epi64x(4, 3, 2, 1),
            _mm256_set_epi64x(40, 30, 20, 10),
        );
        _mm_extract_epi32(ins, 2) == 99
            && _mm_extract_epi32(mv, 1) == 2
            && _mm_extract_epi32(mv, 2) == 0
            && _mm_extract_epi64(eq64, 0) == -1
            && _mm_extract_epi64(eq64, 1) == 0
            && _mm_extract_epi16(eq16, 0) == 0xFFFF
            && _mm_extract_epi16(eq16, 2) == 0
            && _mm_extract_epi8(pk, 6) == 0
            && _mm_extract_epi8(pk, 7) == 255
            && _mm_extract_epi8(pk, 8) == 7
            && _mm_extract_epi16(shl, 0) == 4
            && _mm_extract_epi16(shl, 4) == 5
            && _mm_extract_epi16(shh, 4) == 8
            && _mm_extract_epi16(shh, 0) == 1
            && _mm_extract_epi32(ulo32, 1) == 10
            && _mm_extract_epi32(uhi32, 3) == 40
            && _mm256_extract_epi32(avx_ulo32, 5) == 50
            && _mm256_extract_epi32(avx_uhi32, 7) == 80
            && _mm256_extract_epi64(avx_ulo64, 3) == 30
            && _mm256_extract_epi64(avx_uhi64, 3) == 40
            && _mm256_extract_epi64(_mm256_mul_epu32(avx_a, avx_b), 0) == 10
            && _mm256_extract_epi32(_mm256_zextsi128_si256(a), 0) == 1
            && _mm256_extract_epi32(_mm256_zextsi128_si256(a), 4) == 0
            && (!is_x86_feature_detected!("avx512bw")
                || !is_x86_feature_detected!("avx512vl")
                || !is_x86_feature_detected!("avx512vnni")
                || _mm_cmpeq_epu8_mask(_mm_set1_epi8(7), _mm_set1_epi8(7)) == 0xFFFF
            && {
                let z0 = _mm512_set4_epi32(4, 3, 2, 1);
                let z1 = _mm512_setr_epi32(
                    10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
                );
                let z_ins = _mm512_inserti32x4(_mm512_zextsi128_si512(a), a, 2);
                let z_hi = _mm512_extracti64x4_epi64(z_ins, 1);
                let z_lo = _mm512_castsi512_si256(z1);
                let z_perm = _mm512_permutexvar_epi32(z0, z1);
                let z_tern = _mm512_ternarylogic_epi32(z0, z1, z0, 0x96);
                let z_vnni = _mm512_dpbusd_epi32(
                    _mm512_setzero_si512(),
                    _mm512_set_epi8(
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 4, 5,
                    ),
                    _mm512_set_epi8(
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                        1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 10, 10, 10, 10,
                    ),
                );
                let mut buf512 = [0u8; 64];
                _mm512_storeu_si512(buf512.as_mut_ptr().cast::<__m512i>(), z_vnni);
                let reloaded = _mm512_loadu_si512(buf512.as_ptr().cast::<__m512i>());
                let eq64m = _mm512_cmpeq_epu8_mask(z_vnni, reloaded);
                _mm256_extract_epi32(z_hi, 0) == 1
                    && _mm256_extract_epi32(z_lo, 0) == 10
                    && _mm256_extract_epi32(_mm512_castsi512_si256(z_perm), 0) == 11
                    && _mm256_extract_epi32(_mm512_castsi512_si256(z_tern), 0) == 10
                    && _mm256_extract_epi32(_mm512_castsi512_si256(reloaded), 0) == 140
                    && eq64m == u64::MAX
            })
    };
    let mut asm_ref = 0u64;
    if false {
        unsafe {
            core::arch::asm!("/* {} */", in(reg) &mut asm_ref, options(nostack, nomem));
        }
    }
    let arr_ok = partial_array_from_fn::<3>(&[10, 20, 12]) == 42;

    if mach_res == 32 && ft_ok && simd_ok && arr_ok && asm_ref == 0 { 42 } else { 1 }
}
"#,
        42,
    );
}

#[test]
fn conditional_borrows_and_shadowed_getters() {
    run_rust_both(
        r#"
use std::collections::BTreeMap;

struct Stamped<T>(T);
impl<T> From<T> for Stamped<T> {
    fn from(v: T) -> Self { Stamped(v) }
}
struct Wrap { f32s: Stamped<Vec<bool>> }
struct Out { f32: Vec<bool> }
fn f_stamped_if(out: Out, empty: bool) -> Wrap {
    let out_f32 = if empty && out.f32.iter().all(|&b| !b) {
        Vec::new()
    } else {
        let mut f = out.f32;
        if f.capacity() > f.len() + (f.len() >> 3) {
            f.shrink_to_fit();
        }
        f
    };
    Wrap { f32s: out_f32.into() }
}

fn sum_slice(s: &[i64]) -> i64 {
    let mut acc = 0i64;
    for &x in s { acc += x; }
    acc
}
fn f_take_slice(mut v: Vec<i64>) -> i64 {
    sum_slice(&core::mem::take(&mut v))
}

fn fn_rename(s: &String) -> Option<(&str, &String)> { Some((s.as_str(), s)) }
fn emit<'p>(m: &BTreeMap<&str, &'p String>, k: &'p str) -> &'p str {
    m.get(k).map_or(k, |&n| n.as_str())
}
fn f_btreemap_extend_non_copy(v: &[String]) -> usize {
    let mut renamed = BTreeMap::new();
    for s in v {
        renamed.extend(fn_rename(s));
    }
    emit(&renamed, "hi").len()
}

fn f_map_untyped_eq(image: &[u8]) -> Option<u32> {
    let u32_at =
        |o: usize| (image.get(o..o + 4)).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if u32_at(0) == Some(0xfeed_facf) {
        return Some(1);
    }
    u32_at(0)
}

struct Sec { name: String, offset: u64 }
fn f_closure_ref_add(sections: &[Sec], text_carve: &[(u64, u64, u64, String)]) -> u64 {
    let base = |name: &str| {
        (sections.iter())
            .find(|s| s.name == name)
            .map_or(0, |s| s.offset)
    };
    let carve: Vec<(u64, u64, u64)> = (text_carve.iter())
        .map(|(lo, hi, at, name)| (*lo, *hi, base(name) + at))
        .collect();
    base(".text") + carve[0].2
}

fn get(op: u32) -> i128 { op as i128 }
fn f_shadowed_get(w: u8, bytes: u8) -> i128 {
    let get = |i: usize| (i as i128) + i128::from(w);
    let lanes = (0..usize::from(bytes / w)).map(get);
    lanes.sum()
}

fn chain(_x: u32) -> Option<Vec<u32>> { None }
struct Layout { chain_of: Vec<u32> }
impl Layout {
    fn new(n: usize) -> Self {
        let mut chain_of = vec![0; n];
        let mut chain = 0;
        for b in 0..n {
            chain += 1;
            chain_of[b] = chain;
        }
        Layout { chain_of }
    }
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let w = f_stamped_if(Out { f32: vec![true, false] }, false);
    let s1 = f_take_slice(vec![10, 20, 12]);
    let names = vec![String::from("hi")];
    let s2 = f_btreemap_extend_non_copy(&names);
    let bytes = 0xfeed_facfu32.to_le_bytes();
    let s3 = f_map_untyped_eq(&bytes).unwrap_or(0);
    let secs = vec![Sec { name: String::from(".text"), offset: 100 }];
    let carves = vec![(0u64, 4u64, 5u64, String::from(".text"))];
    let s4 = f_closure_ref_add(&secs, &carves);
    let s5 = f_shadowed_get(2, 8);
    let lay = Layout::new(3);
    if w.f32s.0.len() == 2 && s1 == 42 && s2 == 2 && s3 == 1 && s4 == 205 && s5 == 14 && lay.chain_of[2] == 3 {
        42
    } else {
        1
    }
}
"#,
        42,
    );
}
