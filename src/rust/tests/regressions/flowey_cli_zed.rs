//! Flowey, flagship CLI/TUI, and Zed editor bring-up regression suites.

use super::super::run_rust_both;

#[test]
fn flowey_sema_and_track_caller() {
    run_rust_both(
        r#"
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::panic::Location;
use std::pin::Pin;

fn pin_unsized_sum(mut buf: [u8; 3]) -> u8 {
    let mut p: Pin<&mut [u8]> = Pin::new(&mut buf[..]);
    let p2 = p.as_mut();
    let s: &[u8] = p2.as_ref().get_ref();
    s[0] + s[1] + s[2]
}

fn join_os_strings(parts: &[OsString]) -> OsString {
    parts.join(OsStr::new(":"))
}

fn call_fnonce<F: FnOnce(u32) -> u32>(f: F, x: u32) -> u32 {
    f(x)
}

fn dyn_fn_box_ref() -> u32 {
    let f: Box<dyn Fn(u32) -> u32> = Box::new(|x| x + 7);
    call_fnonce(&f, 35)
}

fn btree_entry_and_cloned(flag: bool) -> (usize, Option<u32>, Option<u32>) {
    let mut m = BTreeMap::new();
    m.entry(1u32).or_insert(Vec::new()).push(10u32);
    let mut vmap = BTreeMap::new();
    vmap.insert(1u32, 42u32);
    let cloned = vmap.get(&1u32).cloned();
    let (a, b) = flag.then(|| (11u32, 22u32)).unzip();
    let name: Option<String> = Some(String::from("ok"));
    let mut shadow_len = 0usize;
    if let Some(name) = name {
        shadow_len = name.len();
    }
    (m[&1u32].len() + shadow_len, cloned, a.zip(b).map(|(x, y)| x + y))
}

#[track_caller]
fn tc_leaf() -> u32 {
    Location::caller().line()
}

#[track_caller]
fn tc_generic<T>(_x: T) -> u32 {
    tc_leaf()
}

fn tc_in_closure() -> u32 {
    let f = || tc_leaf();
    f()
}

fn main() -> i32 {
    let ps = pin_unsized_sum([10, 20, 12]);
    let joined = join_os_strings(&[OsString::from("a"), OsString::from("b")]);
    let df = dyn_fn_box_ref();
    let (n, cl, unz) = btree_entry_and_cloned(true);

    let l_direct = Location::caller().line();
    let l_leaf = tc_leaf();
    let l_gen = tc_generic(123u32);
    let l_clos = tc_in_closure();
    let l_after = tc_leaf();

    if ps == 42
        && joined == OsString::from("a:b")
        && df == 42
        && n == 3
        && cl == Some(42)
        && unz == Some(33)
        && l_leaf == l_direct + 1
        && l_gen == l_direct + 2
        && l_clos < l_direct
        && l_after == l_direct + 4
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
fn flowey_linux_and_windows_regressions() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::IpAddr;

#[derive(Copy, Clone, PartialEq, Eq)]
struct Handle(*mut core::ffi::c_void);
impl Handle {
    const NULL: Self = Self(core::ptr::null_mut());
    const INVALID: Self = Self(-1isize as _);
}

#[repr(C)]
struct FileTime {
    lo: u32,
    hi: u32,
}

struct Uid(u32);
struct UserInner {
    uid: Uid,
    name: String,
}
impl UserInner {
    fn new(uid: Uid, name: String) -> Self {
        Self { uid, name }
    }
}

unsafe fn read_ft(p: *mut FileTime) -> u32 {
    unsafe { (*p).lo }
}
unsafe fn write_count(out: *mut u32) -> Result<(), ()> {
    unsafe { *out = 7; }
    Ok(())
}
fn add_one(v: u32) -> u32 {
    v + 1
}

fn main() -> i32 {
    let data: &[u8] = b"123 (my (prog)) R";
    let mut it1 = data.splitn(2, |&b| b == b' ');
    let p0 = it1.next().unwrap();
    let mut it2 = it1.next().unwrap().rsplitn(2, |&b| b == b')');
    let tail = it2.next().unwrap();
    let head = it2.next().unwrap();

    let mut mut_buf = *b"a:b:c";
    let mut it3 = mut_buf.rsplitn_mut(2, |&b| b == b':');
    let m0 = it3.next().unwrap().len();
    let m1 = it3.next().unwrap().len();

    let br = BufReader::new(&b"one\ntwo\n"[..]);
    let lines: Vec<Vec<u8>> = br.split(b'\n').map(|r| r.unwrap()).collect();

    let mut users_map = HashMap::with_capacity(4);
    for raw in ["alice:1", "bob:2"] {
        let mut sp = raw.split(':');
        let name = sp.next().unwrap();
        let uid: u32 = sp.next().unwrap().parse().unwrap();
        users_map.insert(name.into(), Uid(uid));
    }
    let mut users = Vec::new();
    for (name, uid) in users_map {
        users.push(UserInner::new(uid, name));
    }

    let mut ft = unsafe { core::mem::zeroed() };
    let ft_lo = unsafe { read_ft(&mut ft as *mut FileTime) };

    let ip4 = IpAddr::from(0x01020304u32.to_ne_bytes());
    let ip6 = IpAddr::from([0u8; 16]);
    let ip6b = IpAddr::from([0u16; 8]);

    let mut hc = 0;
    let opt_hc: Option<usize> = unsafe {
        if let Err(_) = write_count(&mut hc) {
            None
        } else {
            Some(hc as _)
        }
    };

    let p = core::ptr::null_mut() as *mut u16;
    let raw_u32: u32 = 41;
    let bytes = raw_u32.to_ne_bytes();
    let from_raw = add_one(unsafe {
        core::slice::from_raw_parts(bytes.as_ptr() as *const _, 1)[0]
    });

    let m_inv = match Handle(-1isize as *mut core::ffi::c_void) {
        Handle::NULL | Handle::INVALID => 1,
        _ => 2,
    };
    let m_val = match Handle(16usize as *mut core::ffi::c_void) {
        Handle::NULL | Handle::INVALID => 1,
        _ => 2,
    };

    if p0 == b"123"
        && tail == b" R"
        && head == b"(my (prog)"
        && m0 == 1
        && m1 == 3
        && lines.len() == 2
        && lines[0] == b"one"
        && users.len() == 2
        && ft_lo == 0
        && ip4.is_ipv4()
        && ip6.is_ipv6()
        && ip6b.is_ipv6()
        && opt_hc == Some(7)
        && p.is_null()
        && from_raw == 42
        && m_inv == 1
        && m_val == 2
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
fn cli_tui_phase26_macos_regressions() {
    run_rust_both(
        r#"
use core::fmt;
use core::ops::Deref;
use std::cell::Cell;
use std::io::{Cursor, Write};
use std::sync::{Arc, Weak};

// 1. Display + Deref<Target = str> `.to_string()` must dispatch to Display, not str::to_string.
struct TaggedStr(String);
impl Deref for TaggedStr {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for TaggedStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0)
    }
}

// 2. pub use Trait as _; re-export.
mod trait_mod {
    pub trait Ext {
        fn doubled(&self) -> i32;
    }
    impl Ext for i32 {
        fn doubled(&self) -> i32 {
            *self * 2
        }
    }
}
mod reexport_mod {
    pub use super::trait_mod::Ext as _;
}

// 3. macro_rules! :expr hygiene with match-arm Err(e) shadowing (no double-free).
struct DropErr<'a>(&'a Cell<i32>);
impl<'a> Drop for DropErr<'a> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
macro_rules! alt_chain {
    ($err:expr, $next:expr) => {
        match $next {
            Ok(v) => Ok(v),
            Err(e) => {
                let _prev = $err;
                Err(e)
            }
        }
    };
}
fn run_alt_hygiene<'a>(c: &'a Cell<i32>) -> Result<i32, DropErr<'a>> {
    let first: Result<i32, DropErr<'a>> = Err(DropErr(c));
    match first {
        Ok(v) => Ok(v),
        Err(e) => alt_chain!(e, Err(DropErr(c))),
    }
}

// 4. Nested Result closure + .or_raise() + seeded/unseeded (_, u32) tuple.
struct Chunks;
struct Msg;
struct ErrWrap;
struct IoErr;
struct Handle;
impl Msg {
    fn raise(self) -> ErrWrap {
        ErrWrap
    }
}
trait OrRaise<T> {
    fn or_raise(self, f: impl FnOnce() -> Msg) -> Result<T, ErrWrap>;
}
impl<T, E> OrRaise<T> for Result<T, E> {
    fn or_raise(self, _f: impl FnOnce() -> Msg) -> Result<T, ErrWrap> {
        match self {
            Ok(v) => Ok(v),
            Err(_) => Err(ErrWrap),
        }
    }
}
impl Chunks {
    fn validated<T>(&self, f: impl FnOnce(usize) -> T) -> Result<T, ErrWrap> {
        Ok(f(12))
    }
}
impl Handle {
    fn write_all(&mut self, _d: &[u8]) -> Result<(), IoErr> {
        Ok(())
    }
    fn with_mut<T>(&mut self, f: impl FnOnce(&mut Handle) -> T) -> Result<T, IoErr> {
        Ok(f(self))
    }
}
fn nested_or_raise_checks(c: &Chunks, h: &mut Handle) -> Result<u32, ErrWrap> {
    let fan: usize = c
        .validated(|x| {
            if x == 0 {
                return Err(Msg.raise());
            }
            Ok(x)
        })?
        .or_raise(|| Msg)?;
    let (a, b): (_, u32) = c
        .validated(|x| {
            if x == 0 {
                return Err(Msg.raise());
            }
            Ok((x, x.try_into().expect("fit")))
        })?
        .or_raise(|| Msg)?;
    h.with_mut(|f| f.write_all(b"ok"))
        .or_raise(|| Msg)?
        .or_raise(|| Msg)?;
    Ok(fan as u32 + a as u32 + b)
}

// 5. RPIT early `return Err(e).with_context(...)` before `Ok(iter)`.
trait WithCtx<T> {
    fn with_context(self, f: impl FnOnce() -> &'static str) -> Result<T, &'static str>;
}
impl<T, E> WithCtx<T> for Result<T, E> {
    fn with_context(self, f: impl FnOnce() -> &'static str) -> Result<T, &'static str> {
        match self {
            Ok(v) => Ok(v),
            Err(_) => Err(f()),
        }
    }
}
fn rpit_early_ctx(fail: bool) -> Result<impl Iterator<Item = i32>, &'static str> {
    if fail {
        return Err(0u8).with_context(|| "failed");
    }
    Ok([1, 2, 3].into_iter())
}

// 6. `.collect::<AliasResult<Vec<_>>>().ok()?`
type AliasRes<T> = Result<T, &'static str>;
fn collect_alias_ok(xs: &[&str]) -> Option<Vec<u32>> {
    let parsed = xs
        .iter()
        .map(|s| s.parse::<u32>().map_err(|_| "bad"))
        .collect::<AliasRes<Vec<_>>>()
        .ok()?;
    Some(parsed)
}

fn static_ref_num() -> &'static i32 {
    &42
}

fn write_dyn(w: &mut dyn Write) -> usize {
    w.write(b"abc").unwrap()
}

fn main() -> i32 {
    use reexport_mod::*;

    let tagged = TaggedStr(String::from("hi"));
    let disp_s = tagged.to_string();

    let fptr = (|x: i32| x + 5) as fn(i32) -> i32;

    let drops = Cell::new(0);
    {
        let _r = run_alt_hygiene(&drops);
    }

    let utf8 = "a\u{00e9}b";
    let bad_slice = utf8.get(1..2);
    let ok_slice = utf8.get(1..3);

    let sep = '\u{27e6}';
    let joined = format!("foo{sep}bar{sep}baz");
    let sp: Vec<&str> = joined.split(sep).collect();
    let spn: Vec<&str> = joined.splitn(2, sep).collect();
    let rsp: Vec<&str> = joined.rsplit(sep).collect();
    let rspn: Vec<&str> = joined.rsplitn(2, sep).collect();

    let kana_alpha = '\u{30fc}'.is_alphabetic();

    let arc = Arc::new(99i32);
    let weak = Arc::downgrade(&arc);
    let raw = Weak::into_raw(weak);
    let weak2 = unsafe { Weak::from_raw(raw) };
    let upgraded = weak2.upgrade().map(|a| *a).unwrap_or(0);

    let big: u128 = 0x1234_5678_9abc_def0_0000_0000_0000_00ff;
    let hex_lo = format!("{:x}", big);
    let hex_hi = format!("{:X}", 255u128);
    let oct_s = format!("{:o}", 64u128);
    let bin_s = format!("{:b}", 10u128);

    let s_owned = String::from("deref_cast");
    let s_ref = &s_owned as &str;

    let mut cur = Cursor::new(Vec::<u8>::new());
    let wn = write_dyn(&mut cur);
    let mut v = Vec::new();
    v.extend(b"xyz");

    let mut opt_sum = 0i32;
    for (opt, k) in vec![(None, 1i32), (Some(10i32), 2i32)] {
        opt_sum += opt.unwrap_or(0) + k;
    }

    let c = Chunks;
    let mut h = Handle;
    let cg_sum = nested_or_raise_checks(&c, &mut h).unwrap_or(0);
    let rpit_sum: i32 = rpit_early_ctx(false).unwrap().sum();
    let rpit_err = rpit_early_ctx(true).is_err();
    let col_ok = collect_alias_ok(&["10", "20"]).unwrap_or_default();

    if disp_s == "[hi]"
        && 21i32.doubled() == 42
        && fptr(37) == 42
        && drops.get() == 2
        && bad_slice.is_none()
        && ok_slice == Some("\u{00e9}")
        && sp == vec!["foo", "bar", "baz"]
        && spn == vec!["foo", &format!("bar{sep}baz")]
        && rsp == vec!["baz", "bar", "foo"]
        && rspn == vec!["baz", &format!("foo{sep}bar")]
        && kana_alpha
        && upgraded == 99
        && hex_lo == "123456789abcdef000000000000000ff"
        && hex_hi == "FF"
        && oct_s == "100"
        && bin_s == "1010"
        && *static_ref_num() == 42
        && s_ref == "deref_cast"
        && wn == 3
        && cur.into_inner() == b"abc"
        && v == b"xyz"
        && opt_sum == 13
        && cg_sum == 36
        && rpit_sum == 6
        && rpit_err
        && col_ok == vec![10, 20]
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
fn cli_tui_phase26_cross_platform_regressions() {
    run_rust_both(
        r#"
use std::collections::{HashMap, VecDeque};
use std::error::Error;
use std::ffi::{CString, OsString};
use std::hash::{BuildHasherDefault, Hasher};
use std::marker::PhantomData;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

#[repr(align(128))]
struct CachePadded<T>(T);

trait Val {
    fn val(&self) -> u64;
}
impl Val for CachePadded<u64> {
    fn val(&self) -> u64 { self.0 }
}

// Competing foreign `Extend` impl on `Vec<u8>` (encode_unicode pattern).
struct ForeignChar(u8);
impl Extend<ForeignChar> for Vec<u8> {
    fn extend<T: IntoIterator<Item = ForeignChar>>(&mut self, iter: T) {
        for c in iter {
            self.push(c.0);
        }
    }
}

// Generic type alias trait impl specificity (ppv-lite86 MultiLane pattern).
trait MultiLane<L> {
    fn to_lanes(self) -> L;
}
#[derive(Copy, Clone)]
struct Pair<W, G>([W; 2], PhantomData<G>);
#[derive(Copy, Clone)]
struct Lane(u32);
#[derive(Copy, Clone)]
struct Half<NI>([Lane; 2], PhantomData<NI>);
#[derive(Copy, Clone)]
struct TagG0;
type Quad<NI> = Pair<Half<NI>, TagG0>;

impl<W: Copy, G> MultiLane<[W; 2]> for Pair<W, G> {
    fn to_lanes(self) -> [W; 2] { self.0 }
}
impl<NI: Copy> MultiLane<[Lane; 4]> for Quad<NI> {
    fn to_lanes(self) -> [Lane; 4] {
        [self.0[0].0[0], self.0[0].0[1], self.0[1].0[0], self.0[1].0[1]]
    }
}

// Unbound generic return in `match transmute(...)` inferred from sibling arm (rustix pattern).
fn fallback_fn(x: i32) -> i32 { x + 5 }
fn pick_fn(p: usize) -> i32 {
    let f = unsafe {
        match core::mem::transmute(p) {
            Some(callee) => callee,
            None => fallback_fn as fn(i32) -> i32,
        }
    };
    f(37)
}

// Early `let Ok(..) = .. else { return Vec::new() }` before tail `Vec` (sysinfo pattern).
fn fill_entries(x: i32, out: &mut Vec<i32>) {
    out.push(x * 2);
}
fn map_entries(xs: Vec<Result<i32, ()>>) -> Vec<i32> {
    xs.into_iter()
        .map(|entry| {
            let Ok(entry) = entry else { return Vec::new() };
            let mut entries = Vec::new();
            fill_entries(entry, &mut entries);
            entries
        })
        .flatten()
        .collect()
}

// Turbofish `.get::<Unit>()` inside closure must not be hijacked by `Cell::get`.
struct UnitW;
#[derive(Copy, Clone)]
struct Qty(f32);
impl Qty {
    fn get<U>(self) -> f32 { self.0 }
}

// `Vec::with_capacity` + `IntHashMap::default()` alias (bottom intel.rs pattern).
#[derive(Default)]
struct IntHasher<T>(PhantomData<T>);
impl<T> Hasher for IntHasher<T> {
    fn finish(&self) -> u64 { 0 }
    fn write(&mut self, _: &[u8]) {}
}
type IntHasherState<K> = BuildHasherDefault<IntHasher<K>>;
type IntHashMap<K, V> = HashMap<K, V, IntHasherState<K>>;

#[derive(Clone, Copy)]
struct Driver;
impl Driver {
    fn compute(&self) -> u32 { 7 }
}

fn build_int_maps() -> usize {
    let mut proc_vec = Vec::with_capacity(2);
    let devs = [(Driver, vec![1u8])];
    for (_k, driver) in devs.into_iter().flat_map(|(d, v)| v.into_iter().map(move |x| (x, d))) {
        let mut procs_map = IntHashMap::default();
        let gu = driver.compute();
        procs_map.insert(1i32, (9u64, gu));
        proc_vec.push(procs_map);
    }
    proc_vec.len()
}

// `Either::Left` / `Either::Right` bound to local then returned in tuple (bottom nvidia.rs pattern).
enum Either2<L, R> {
    Left(L),
    Right(R),
}
impl<L: Iterator<Item = i32>, R: Iterator<Item = i32>> Iterator for Either2<L, R> {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        match self {
            Either2::Left(l) => l.next(),
            Either2::Right(r) => r.next(),
        }
    }
}
fn pick_either_tuple(flag: bool) -> (impl Iterator<Item = i32>, usize) {
    let (it, n): (_, usize) = if flag {
        let devices = Either2::Left([10i32, 20].into_iter());
        (devices, 2usize)
    } else {
        let devices = Either2::Right([3i32, 4, 5].into_iter().map(|x| x * 2));
        (devices, 3usize)
    };
    (it, n)
}

fn box_err_from_fmt() -> Result<(), Box<dyn Error>> {
    let tag = "boom";
    Err(Box::from(format!("err: {tag}")))
}

fn uppercase_first(s: &mut str) {
    if let Some(r) = s.get_mut(0..1) {
        r.make_ascii_uppercase();
    }
}

fn main() -> i32 {
    // 1. Over-aligned 128-byte heap allocations across Box, Box<dyn>, Vec, VecDeque, Arc, Rc.
    let bx = Box::new(CachePadded(11u64));
    let bx_aligned = ((&*bx as *const CachePadded<u64>) as usize) % 128 == 0;
    let bx_dyn: Box<dyn Val> = Box::new(CachePadded(22u64));
    let dyn_ok = bx_dyn.val() == 22;
    let mut v_al: Vec<CachePadded<u64>> = Vec::with_capacity(2);
    v_al.push(CachePadded(1));
    v_al.push(CachePadded(2));
    v_al.push(CachePadded(3));
    v_al.shrink_to_fit();
    let vec_aligned = (v_al.as_ptr() as usize) % 128 == 0 && v_al.len() == 3;
    let mut dq: VecDeque<CachePadded<u64>> = VecDeque::with_capacity(2);
    dq.push_back(CachePadded(4));
    dq.push_back(CachePadded(5));
    let dq_aligned = ((&dq[0] as *const CachePadded<u64>) as usize) % 128 == 0;
    let arc_al = Arc::new(CachePadded(33u64));
    let arc_aligned = ((&*arc_al as *const CachePadded<u64>) as usize) % 128 == 0;
    let rc_al = Rc::new(CachePadded(44u64));
    let rc_aligned = ((&*rc_al as *const CachePadded<u64>) as usize) % 128 == 0;

    // 2. slice::as_rchunks / as_rchunks_mut.
    let mut nums = [1u32, 2, 3, 4, 5];
    let (rem, chunks) = nums.as_rchunks::<2>();
    let rchunks_ok = rem == &[1] && chunks == &[[2, 3], [4, 5]];
    let (rem_m, chunks_m) = nums.as_rchunks_mut::<2>();
    rem_m[0] = 9;
    chunks_m[1][1] = 8;
    let rchunks_mut_ok = nums == [9, 2, 3, 4, 8];

    // 3. str::get_mut, make_ascii_uppercase/lowercase, and &mut String -> &mut str coercion.
    let mut label = String::from("hello");
    uppercase_first(&mut label);
    let mut lower = String::from("AbC");
    lower.as_mut_str().make_ascii_lowercase();
    let str_ok = label == "Hello" && lower == "abc";

    // 4. PathBuf::as_mut_os_string, OsString::extend, From<CString> for Vec<u8>.
    let mut pb = PathBuf::from("dir");
    pb.as_mut_os_string().push("_ext");
    let mut os = OsString::from("a");
    os.extend([OsString::from("b"), OsString::from("c")]);
    let cs = CString::new("xyz").unwrap();
    let cbytes: Vec<u8> = cs.into();
    let ffi_ok = pb.to_str() == Some("dir_ext") && os == "abc" && cbytes == b"xyz";

    // 5. Box::from(format!(...)) -> Box<dyn Error>.
    let err_ok = box_err_from_fmt().unwrap_err().to_string() == "err: boom";

    // 6. Vec<u8>::extend with untyped repeat(0).
    let mut dst: Vec<u8> = vec![1];
    dst.extend(core::iter::repeat(0).take(3));
    let ext_ok = dst == vec![1, 0, 0, 0];

    // 7. Generic type alias trait impl specificity.
    let q: Quad<()> = Pair([Half([Lane(1), Lane(2)], PhantomData), Half([Lane(3), Lane(4)], PhantomData)], PhantomData);
    let lanes = q.to_lanes();
    let lane_sum = lanes[0].0 + lanes[1].0 + lanes[2].0 + lanes[3].0;

    // 8. match transmute(...) inferred from sibling arm.
    let fn_res = pick_fn(0);

    // 9. Early let-else return Vec::new() inside closure.
    let mapped = map_entries(vec![Err(()), Ok(5), Ok(6)]);

    // 10. Turbofish .get::<UnitW>() inside Option::map closure.
    let q_ok = Some(Qty(5.0f32))
        .map(|p| if p.get::<UnitW>() < 10.0 { Qty(0.0) } else { p })
        .unwrap()
        .0 == 0.0;

    // 11. Vec::with_capacity + IntHashMap::default().
    let im_len = build_int_maps();

    // 12. Either2::Left/Right bound in tuple branches.
    let (it0, n0) = pick_either_tuple(true);
    let (it1, n1) = pick_either_tuple(false);
    let e_ok = n0 == 2 && it0.sum::<i32>() == 30 && n1 == 3 && it1.sum::<i32>() == 24;

    if bx_aligned
        && dyn_ok
        && vec_aligned
        && dq_aligned
        && arc_aligned
        && rc_aligned
        && rchunks_ok
        && rchunks_mut_ok
        && str_ok
        && ffi_ok
        && err_ok
        && ext_ok
        && lane_sum == 10
        && fn_res == 42
        && mapped == vec![10, 12]
        && q_ok
        && im_len == 1
        && e_ok
    {
        42
    } else {
        1
    }
}
"#,
        42,
    );

    // Cross-target x86_64 Linux codegen: SIMD intrinsics + xacquire/xrelease inline asm.
    let x86_src = r#"
use core::arch::x86_64::*;

pub unsafe fn simd_and_hle(p: *mut usize, hi: *mut __m128i, lo: *mut __m128i) -> i32 {
    let v128 = _mm_set1_epi8(5);
    let sub = _mm_subs_epu8(v128, _mm_set1_epi8(2));
    let tz128 = _mm_testz_si128(sub, sub);
    let v256 = _mm256_set1_epi16(12);
    let tz256 = _mm256_testz_si256(v256, v256);
    let added = _mm256_add_epi16(v256, _mm256_slli_epi16(v256, 2));
    let sh = _mm256_srai_epi16(added, 1);
    let pk = _mm256_packus_epi16(sh, sh);
    let eq = _mm256_cmpeq_epi32(pk, pk);
    _mm256_storeu2_m128i(hi, lo, eq);
    let sd = _mm_sqrt_pd(_mm_set_sd(9.0));
    let ss = _mm_sqrt_ss(_mm_set_ss(4.0));
    let shuf = _mm_shuffle_pd(sd, sd, 1);
    let f16 = _mm_cvtps_ph(ss, _MM_FROUND_TO_NEAREST_INT);
    let f32v = _mm_cvtph_ps(f16);
    let f32v8 = _mm256_cvtph_ps(f16);
    let _f16_8 = _mm256_cvtps_ph(f32v8, _MM_FROUND_TO_NEAREST_INT);
    let mut old: usize = 0;
    core::arch::asm!(
        "xacquire lock cmpxchg [{}], {}",
        in(reg) p,
        in(reg) 1usize,
        inout("rax") old,
    );
    core::arch::asm!(
        "xrelease mov [{}], {}",
        in(reg) p,
        in(reg) 0usize,
    );
    tz128 + tz256 + (_mm_cvtsd_f64(shuf) as i32) + (_mm_cvtss_f32(f32v) as i32) + (old as i32)
}

fn main() {}
"#;
    // Cross-target Windows aarch64: over-aligned alloc + Path::components Prefix + Child AsRawHandle.
    let win_src = r#"
use std::path::{Component, Path, PathBuf, Prefix};
use std::os::windows::io::AsRawHandle;

#[repr(align(128))]
pub struct Aligned(pub u64);

pub fn win_checks(c: &std::process::Child) -> (usize, bool) {
    let b = Box::new(Aligned(7));
    let mut it = Path::new(r"C:\Users\demo").components();
    let has_c = matches!(
        it.next(),
        Some(Component::Prefix(p)) if p.kind() == Prefix::Disk(b'C')
    );
    let mut pb = PathBuf::from("C:");
    pb.push("\\");
    pb.push("Users");
    let _h = c.as_raw_handle();
    ((&*b as *const Aligned) as usize, has_c && pb.to_str() == Some(r"C:\Users"))
}

fn main() {}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        for (src, target) in [
            (x86_src, Target::LinuxX64),
            (win_src, Target::WindowsAarch64),
        ] {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(src, &opts).unwrap_or_else(|e| {
                panic!("compile failed for {target:?}:\n{}", format_errors(src, &e));
            });
            let mut nopts = NativeOptions::new().with_optimize();
            nopts.output_kind = OutputKind::Relocatable;
            nopts.verify_ssa = true;
            let obj = emit_native_with_options(&prog, target, nopts)
                .unwrap_or_else(|e| panic!("emit_native failed for {target:?}: {e}"));
            assert!(!obj.is_empty());
        }
    });
}

#[test]
fn cli_tui_phase26_batch9b_regressions() {
    let src = r#"
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

// 1. Rayon-style nested Consumer where FilterMapConsumer binds `U` only via where-clause Fn bound.
trait Consumer<Item>: Sized {
    type Result;
    fn full(&self) -> bool;
}
trait UnindexedConsumer<I>: Consumer<I> {}
struct ListVecConsumer;
impl<T> Consumer<T> for ListVecConsumer {
    type Result = Vec<T>;
    fn full(&self) -> bool { false }
}
impl<T> UnindexedConsumer<T> for ListVecConsumer {}
struct FilterMapConsumer<'p, C, P> { base: C, op: &'p P }
impl<'p, T, U, C, P> Consumer<T> for FilterMapConsumer<'p, C, P>
where
    C: Consumer<U>,
    P: Fn(T) -> Option<U> + Sync + 'p,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'p, T, U, C, P> UnindexedConsumer<T> for FilterMapConsumer<'p, C, P>
where
    C: UnindexedConsumer<U>,
    P: Fn(T) -> Option<U> + Sync + 'p,
{}
struct FilterConsumer<'p, C, P> { base: C, op: &'p P }
impl<'p, T, C, P: 'p> Consumer<T> for FilterConsumer<'p, C, P>
where
    C: Consumer<T>,
    P: Fn(&T) -> bool + Sync,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'p, T, C, P: 'p> UnindexedConsumer<T> for FilterConsumer<'p, C, P>
where
    C: UnindexedConsumer<T>,
    P: Fn(&T) -> bool + Sync,
{}
struct FlattenConsumer<C> { base: C }
impl<T, C> Consumer<T> for FlattenConsumer<C>
where
    C: UnindexedConsumer<T::Item>,
    T: IntoIterator,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<T, C> UnindexedConsumer<T> for FlattenConsumer<C>
where
    C: UnindexedConsumer<T::Item>,
    T: IntoIterator,
{}
struct MapConsumer<'f, C, F> { base: C, op: &'f F }
impl<'f, T, R, C, F> Consumer<T> for MapConsumer<'f, C, F>
where
    C: Consumer<F::Output>,
    F: Fn(T) -> R + Sync,
    R: Send,
{
    type Result = C::Result;
    fn full(&self) -> bool { self.base.full() }
}
impl<'f, T, R, C, F> UnindexedConsumer<T> for MapConsumer<'f, C, F>
where
    C: UnindexedConsumer<F::Output>,
    F: Fn(T) -> R + Sync,
    R: Send,
{}
trait UnindexedProducer { type Item; }
struct Prod;
impl UnindexedProducer for &Prod { type Item = i32; }
fn bridge<P, C>(_p: P, c: C) -> bool
where
    P: UnindexedProducer,
    C: UnindexedConsumer<P::Item>,
{
    c.full()
}

// 2. Vec<u8>::extend(enclosing.take()) with untyped `None` and foreign `Extend<ForeignChar> for Vec<u8>`.
struct ForeignChar(u8);
impl core::iter::Extend<ForeignChar> for Vec<u8> {
    fn extend<T: IntoIterator<Item = ForeignChar>>(&mut self, iter: T) {
        for c in iter { self.push(c.0); }
    }
}
fn test_extend_untyped_option() -> Vec<u8> {
    let mut scratch: Vec<u8> = Vec::new();
    let mut enclosing = None;
    scratch.extend(enclosing.take());
    enclosing = Some(b'[');
    scratch.extend(enclosing.take());
    scratch
}

// 3. windows_core::Param<T> where-clause inference for bare `None` inside `fn -> Option<Connection>`.
struct IWbemContext(u32);
struct Connection(u32);
trait Param<T> {
    fn is_some(&self) -> bool;
}
impl<T> Param<T> for Option<&T> {
    fn is_some(&self) -> bool { Option::is_some(self) }
}
fn connect_server<P5>(pctx: P5) -> Result<u32, ()>
where
    P5: Param<IWbemContext>,
{
    Ok(if pctx.is_some() { 1 } else { 7 })
}
fn open_connection() -> Option<Connection> {
    let v = connect_server(None).ok()?;
    Some(Connection(v))
}

// 4. Bare trait object `Box<Iterator<Item = PathBuf>>` with `iter::empty()`.
#[allow(bare_trait_objects)]
fn bare_iter(empty: bool) -> Box<Iterator<Item = PathBuf>> {
    if empty {
        return Box::new(core::iter::empty());
    }
    Box::new(vec![PathBuf::from("alpha"), PathBuf::from("beta")].into_iter())
}

// 5. Shadowed `let mut path = PathBuf::from(path);` inside `Option::and_then(...).map(|path| ...)`.
struct RegKey;
impl RegKey {
    fn open(&self, _k: &OsStr) -> Result<RegKey, ()> { Ok(RegKey) }
    fn query_str(&self, _name: &str) -> Result<OsString, ()> { Ok(OsString::from("bin")) }
}
fn max_ver(_k: &RegKey) -> Option<(OsString, RegKey)> { Some((OsString::from("1"), RegKey)) }
struct Tool { tool: PathBuf, env: Vec<(OsString, OsString)> }
fn find_tool() -> Option<Tool> {
    let key = "root";
    RegKey
        .open(key.as_ref())
        .ok()
        .and_then(|key| max_ver(&key).and_then(|(_v, key)| key.query_str("p").ok()))
        .map(|path| {
            let mut path = PathBuf::from(path);
            path.push("tool.exe");
            let mut tool = Tool { tool: path, env: Vec::new() };
            tool.env.push(("K".into(), "V".into()));
            tool
        })
}

// 6. `let v: Vec<_> = input.into();` via unique `From<BStrOwned> for Vec<u8>`.
struct BStrOwned(Vec<u8>);
impl From<BStrOwned> for Vec<u8> {
    fn from(b: BStrOwned) -> Vec<u8> { b.0 }
}
fn convert_bstr(input: BStrOwned) -> usize {
    let v: Vec<_> = input.into();
    v.len()
}

fn main() -> i32 {
    let f1 = |x: i32| -> Vec<u32> { vec![x as u32] };
    let f2 = |x: &u32| -> bool { *x > 0 };
    let f3 = |x: u32| -> Option<u64> { Some(x as u64) };
    let c = MapConsumer {
        base: FlattenConsumer {
            base: FilterConsumer {
                base: FilterMapConsumer { base: ListVecConsumer, op: &f3 },
                op: &f2,
            },
        },
        op: &f1,
    };
    let p = Prod;
    assert!(!bridge(&p, c));

    assert_eq!(test_extend_untyped_option(), vec![b'[']);

    let os = OsString::from("hello");
    let bs = os.into_encoded_bytes();
    assert_eq!(bs.len(), 5);
    let os2 = unsafe { OsString::from_encoded_bytes_unchecked(bs) };
    assert_eq!(os2.to_str(), Some("hello"));

    assert_eq!(open_connection().unwrap().0, 7);

    let names: Vec<PathBuf> = bare_iter(false).filter_map(|p| Some(p)).collect();
    assert_eq!(names.len(), 2);
    assert_eq!(bare_iter(true).count(), 0);

    let t = find_tool().unwrap();
    assert_eq!(t.env.len(), 1);
    assert_eq!(convert_bstr(BStrOwned(vec![1, 2, 3, 4])), 4);
    0
}
"#;
    run_rust_both(src, 0);

    let win_src = r#"
use std::io::IsTerminal;
use std::os::windows::io::{BorrowedHandle, OwnedHandle};
use std::path::Path;

pub fn win_batch9b(bh: BorrowedHandle<'_>, oh: &OwnedHandle) -> bool {
    let p1 = Path::new("C:").parent().is_none();
    let p2 = Path::new("\\").parent().is_none();
    let p3 = Path::new("C:foo").parent() == Some(Path::new("C:"));
    let p4 = Path::new("C:foo").file_name().and_then(|s| s.to_str()) == Some("foo");
    let _ = bh.is_terminal();
    let _ = oh.is_terminal();
    p1 && p2 && p3 && p4
}

fn main() {}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        let opts = CompileOptions::default().with_target(Target::WindowsAarch64);
        let prog = compile_source_with_options(win_src, &opts).unwrap_or_else(|e| {
            panic!(
                "compile failed for WindowsAarch64:\n{}",
                format_errors(win_src, &e)
            );
        });
        let mut nopts = NativeOptions::new().with_optimize();
        nopts.output_kind = OutputKind::Relocatable;
        nopts.verify_ssa = true;
        let obj = emit_native_with_options(&prog, Target::WindowsAarch64, nopts)
            .unwrap_or_else(|e| panic!("emit_native failed for WindowsAarch64: {e}"));
        assert!(!obj.is_empty());
    });
}

#[test]
fn cli_tui_phase26_batch9c_regressions() {
    let src = r#"
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// 1. FnOnce::Output associated type on closure in `where` clause (rayon-1.12.0 MapConsumer).
trait Consumer<T> {
    fn full(&self) -> bool { false }
}
struct Sink;
impl Consumer<u64> for Sink {
    fn full(&self) -> bool { true }
}
struct MapC<'f, C, F> { base: C, op: &'f F }
impl<'f, T, R, C, F> Consumer<T> for MapC<'f, C, F>
where
    C: Consumer<F::Output>,
    F: Fn(T) -> R,
{
    fn full(&self) -> bool { self.base.full() }
}
fn check_consumer<C: Consumer<u32>>(c: C) -> bool {
    c.full()
}

// 2. `&Default::default()` passed to `P: Param<BSTR>` (windows-0.57.0 ConnectServer).
mod wc {
    pub trait TypeKind { type TypeKind; }
    pub struct CloneType;
    pub trait Type<T>: Sized {}
    pub struct Bstr(pub u32);
    impl Default for Bstr { fn default() -> Self { Bstr(11) } }
    impl TypeKind for Bstr { type TypeKind = CloneType; }
    impl Type<Bstr> for Bstr {}
    pub trait Param<T: TypeKind, C = <T as TypeKind>::TypeKind>: Sized where T: Type<T> {
        fn param(self) -> u32;
    }
    impl<T: TypeKind<TypeKind = CloneType> + Type<T>> Param<T, CloneType> for &T {
        fn param(self) -> u32 { 7 }
    }
    impl<T: TypeKind + Type<T>> Param<T> for Option<&T> {
        fn param(self) -> u32 { 0 }
    }
}
struct Loc;
impl Loc {
    fn connect<P0, P1>(&self, user: P0, ctx: P1) -> Result<u32, ()>
    where
        P0: wc::Param<wc::Bstr>,
        P1: wc::Param<wc::Bstr>,
    {
        Ok(user.param() + ctx.param())
    }
}
struct Conn(u32);
fn open_conn(l: &Loc) -> Option<Conn> {
    let v = l.connect(&Default::default(), None).ok()?;
    Some(Conn(v))
}

// 3. In-scope trait preference for primitive assoc fn (two versions of encode_unicode::CharExt).
mod v1 {
    pub enum OldErr { Bad }
    pub trait CharExt {
        fn from_pair(x: u16) -> Result<char, OldErr>;
    }
    impl CharExt for char {
        fn from_pair(_x: u16) -> Result<char, OldErr> { Err(OldErr::Bad) }
    }
}
mod v2 {
    pub enum NewErr { MissingSecond }
    pub trait CharExt {
        fn from_pair(x: u16) -> Result<char, NewErr>;
    }
    impl CharExt for char {
        fn from_pair(x: u16) -> Result<char, NewErr> {
            if x == 0 { Err(NewErr::MissingSecond) } else { Ok('A') }
        }
    }
}
mod consumer_v2 {
    use super::v2::{CharExt, NewErr};
    pub fn check() -> bool {
        matches!(char::from_pair(0), Err(NewErr::MissingSecond))
    }
}

// 4. Untyped RangeFrom with `.take_while(|&i| *ptr.offset(i) != 0).count()` (sysinfo-0.29.11).
unsafe fn wide_len(ptr: *const u16) -> usize {
    (0..).take_while(|&i| *ptr.offset(i) != 0).count()
}

fn main() -> i32 {
    let f = |x: u32| -> u64 { x as u64 + 1 };
    assert!(check_consumer(MapC { base: Sink, op: &f }));

    let l = Loc;
    assert_eq!(open_conn(&l).unwrap().0, 7);

    assert!(consumer_v2::check());

    let buf: [u16; 4] = [65, 66, 67, 0];
    assert_eq!(unsafe { wide_len(buf.as_ptr()) }, 3);

    // 5. Component-based Path / PathBuf PartialEq, Ord, and Hash.
    assert_eq!(Path::new("/a/b/"), Path::new("/a/./b"));
    assert_eq!(PathBuf::from("/a/b/"), PathBuf::from("/a//b"));
    let mut set = HashSet::new();
    set.insert(PathBuf::from("/x/y/"));
    assert!(set.contains(&PathBuf::from("/x/./y")));

    // 6. proc_macro TokenStream trailing-dot float literal (`256.,`).
    let ts: proc_macro::TokenStream = "x / 256., y".parse().unwrap();
    let rendered = ts.to_string();
    assert!(rendered.contains("256."));
    assert!(!rendered.contains("256 ."));

    // 7. x86_64 AVX2/SSE pure-Rust intrinsics used by zune-jpeg / moxcms.
    unsafe {
        use core::arch::x86_64::*;
        let a = _mm256_set1_epi32(10);
        let b = _mm256_set1_epi32(20);
        let bl = _mm256_blend_epi32::<0b1010_1010>(a, b);
        assert_eq!(_mm256_extract_epi32(bl, 0), 10);
        assert_eq!(_mm256_extract_epi32(bl, 1), 20);
        let sh = _mm256_srai_epi32::<2>(_mm256_set1_epi32(-16));
        assert_eq!(_mm256_extract_epi32(sh, 0), -4);
        let f = 3.5f32;
        let bf = _mm_broadcast_ss(&f);
        assert_eq!(f32::from_bits(_mm_extract_ps::<2>(bf) as u32), 3.5f32);
        let lo = _mm256_unpacklo_epi16(_mm256_set1_epi16(1), _mm256_set1_epi16(2));
        let packed = _mm256_packs_epi32(_mm256_set1_epi32(40000), _mm256_set1_epi32(-40000));
        assert_eq!(_mm256_extract_epi32(lo, 0), 0x0002_0001);
        assert_eq!(_mm256_extract_epi32(packed, 0), 0x7fff_7fff);
    }

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn cli_tui_phase26_batch9d_regressions() {
    let src = r#"
use std::any::Any;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::marker::PhantomData;

// 1. VecDeque binary_search / binary_search_by_key / partition_point.
fn test_vecdeque_search() {
    let mut dq = VecDeque::new();
    dq.push_back((10u32, "a"));
    dq.push_back((20u32, "b"));
    dq.push_back((30u32, "c"));
    dq.pop_front();
    dq.push_back((40u32, "d"));
    assert_eq!(dq.binary_search_by_key(&30u32, |x| x.0), Ok(1));
    assert_eq!(dq.binary_search_by_key(&25u32, |x| x.0), Err(1));
    assert_eq!(dq.partition_point(|x| x.0 < 30), 1);
    let mut nums = VecDeque::new();
    for v in [1i32, 3, 5, 7] {
        nums.push_back(v);
    }
    assert_eq!(nums.binary_search(&5), Ok(2));
    assert_eq!(nums.binary_search(&4), Err(2));
}

// 2. `.collect::<SmallVec<[_; INLINE_ARGS]>>()` array infer element.
const INLINE_ARGS: usize = 4;
struct SmallVec<A> {
    data: Vec<u32>,
    _m: PhantomData<A>,
}
impl<const N: usize> FromIterator<u32> for SmallVec<[u32; N]> {
    fn from_iter<I: IntoIterator<Item = u32>>(iter: I) -> Self {
        SmallVec { data: iter.into_iter().collect(), _m: PhantomData }
    }
}
fn test_smallvec_collect() {
    let sv: SmallVec<[u32; INLINE_ARGS]> = [1u32, 2, 3]
        .into_iter()
        .map(|x| x * 2)
        .collect::<SmallVec<[_; INLINE_ARGS]>>();
    assert_eq!(sv.data, vec![2, 4, 6]);
}

// 3. `Option<impl Iterator<Item = u8> + '_>` returning `Some(PropIter::new(&self.val))`.
struct PropIter<'a, T> {
    data: &'a [u8],
    _m: PhantomData<T>,
}
impl<'a, T> PropIter<'a, T> {
    fn new(data: &'a [u8]) -> Self {
        PropIter { data, _m: PhantomData }
    }
}
impl<'a> Iterator for PropIter<'a, u8> {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        let (&first, rest) = self.data.split_first()?;
        self.data = rest;
        Some(first)
    }
}
struct Reply {
    fmt: u8,
    val: Vec<u8>,
}
impl Reply {
    fn value8(&self) -> Option<impl Iterator<Item = u8> + '_> {
        if self.fmt == 8 {
            Some(PropIter::new(&self.val))
        } else {
            None
        }
    }
}

// 4. `let padding0 = &[0; 3][..n]; ([req.into(), data, padding0.into()], vec![])` with Cow<[u8]>.
fn build_req<'a>(data: Cow<'a, [u8]>) -> ([Cow<'a, [u8]>; 3], Vec<u8>) {
    let req: [u8; 2] = [1, 2];
    let n = (4 - ((req.len() + data.len()) % 4)) % 4;
    let padding0 = &[0; 3][..n];
    ([Cow::Owned(req.to_vec()), data, padding0.into()], vec![])
}

// 5. `TryParse::try_parse(event)?.0` + `<$t>::from_ne_bytes(bytes)` via try_into.
#[derive(Debug, PartialEq)]
struct ParseErr;
trait TryParse: Sized {
    fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr>;
}
macro_rules! impl_tp {
    ($t:ty) => {
        impl TryParse for $t {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let len = core::mem::size_of::<$t>();
                let bytes = value.get(..len).ok_or(ParseErr)?.try_into().unwrap();
                Ok((<$t>::from_ne_bytes(bytes), &value[len..]))
            }
        }
    };
}
impl_tp!(u16);
impl_tp!(u32);
struct BtnEv(u16);
impl TryParse for BtnEv {
    fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
        let (v, r) = u16::try_parse(value)?;
        Ok((BtnEv(v), r))
    }
}
enum Ev {
    Btn(BtnEv),
}
fn parse_ev(raw: &[u8]) -> Result<Ev, ParseErr> {
    Ok(Ev::Btn(TryParse::try_parse(raw)?.0))
}

// 6. `let msg = msg.map_fd(|v| match v {});` diverging closure inferring target from later use.
enum Void {}
struct Msg<Fd> {
    id: u32,
    fd: Option<Fd>,
}
impl<Fd> Msg<Fd> {
    fn map_fd<G, F: FnMut(Fd) -> G>(self, mut f: F) -> Msg<G> {
        Msg { id: self.id, fd: self.fd.map(|x| f(x)) }
    }
}
fn consume_msg(m: Msg<i32>) -> u32 {
    m.id + m.fd.unwrap_or(0) as u32
}
fn test_map_fd_never() -> u32 {
    let m: Msg<Void> = Msg { id: 9, fd: None };
    let m = m.map_fd(|v| match v {});
    consume_msg(m)
}

// 7. nom-8 style `super::be_uint(bound).parse_complete(input)` returning `impl Parser<I, Output = Uint, Error = E>`.
mod nom8 {
    use std::marker::PhantomData;
    pub enum Err<E> { Error(E) }
    pub struct Error<I>(pub I);
    pub type IResult<I, O, E> = Result<(I, O), Err<E>>;
    pub trait Parser<I> {
        type Output;
        type Error;
        fn parse_complete(&mut self, input: I) -> IResult<I, Self::Output, Self::Error>;
    }
    struct BeUint<Uint, E> {
        bound: usize,
        _u: PhantomData<Uint>,
        _e: PhantomData<E>,
    }
    impl<Uint: From<u8>, E> Parser<&[u8]> for BeUint<Uint, E> {
        type Output = Uint;
        type Error = E;
        fn parse_complete(&mut self, input: &[u8]) -> IResult<&[u8], Uint, E> {
            Ok((&input[self.bound..], Uint::from(input[0])))
        }
    }
    fn be_uint_inner<Uint: From<u8>, E>(bound: usize) -> impl Parser<&[u8], Output = Uint, Error = E> {
        BeUint { bound, _u: PhantomData, _e: PhantomData }
    }
    pub fn be_u16_c(input: &[u8]) -> IResult<&[u8], u16, Error<&[u8]>> {
        be_uint_inner(1).parse_complete(input)
    }
}

// 8. `let map_malformed = |_| malformed();` with unhinted `.parse().map_err(map_malformed)?`.
#[derive(Debug, PartialEq)]
struct BadDisp;
struct ParsedDisp {
    display: u16,
    screen: u16,
}
fn parse_disp(d: &str, s: &str) -> Result<ParsedDisp, BadDisp> {
    let malformed = || BadDisp;
    let map_malformed = |_| malformed();
    let (display, screen) = (
        d.parse().map_err(map_malformed)?,
        s.parse().map_err(map_malformed)?,
    );
    Ok(ParsedDisp { display, screen })
}

// 9. QualifiedPath `trait_args` in `downcast_ref()` hint + `subst_stack` `State` isolation.
mod wl_sim {
    use std::any::Any;
    pub struct Seat(pub u32);
    pub trait Dispatch<I, U, State = Self> {
        fn event(state: &mut State, iface: &I, data: &U);
    }
    pub struct Obj(Box<dyn Any>);
    impl Obj {
        pub fn data_as_any(&self) -> &dyn Any { &*self.0 }
    }
    pub fn queue_cb<I, U: 'static, State: Dispatch<I, U, State>>(
        data: &mut State,
        iface: &I,
        obj: &Obj,
    ) {
        let udata = obj.data_as_any().downcast_ref().expect("bad udata");
        <State as Dispatch<I, U, State>>::event(data, iface, udata);
    }
    pub mod common {
        use super::{Dispatch, Seat};
        pub struct State { pub seen: u32 }
        impl<S> Dispatch<Seat, (), S> for State
        where
            S: Dispatch<Seat, ()> + AsMut<State>,
        {
            fn event(parent: &mut S, seat: &Seat, _data: &()) {
                parent.as_mut().seen = seat.0;
            }
        }
    }
    pub mod watch {
        use super::{common, Dispatch, Obj, Seat};
        pub struct Dev;
        pub struct State {
            pub common: common::State,
            pub dev_seat: u32,
        }
        impl Dispatch<Seat, ()> for State {
            fn event(state: &mut Self, seat: &Seat, data: &()) {
                <common::State as Dispatch<Seat, (), Self>>::event(state, seat, data);
            }
        }
        impl Dispatch<Dev, Seat> for State {
            fn event(state: &mut Self, _dev: &Dev, seat: &Seat) {
                state.dev_seat = seat.0;
            }
        }
        impl AsMut<common::State> for State {
            fn as_mut(&mut self) -> &mut common::State { &mut self.common }
        }
        pub fn run() -> (u32, u32) {
            let mut st = State { common: common::State { seen: 0 }, dev_seat: 0 };
            let obj_unit = Obj(Box::new(()));
            let obj_seat = Obj(Box::new(Seat(77)));
            super::queue_cb::<Seat, (), State>(&mut st, &Seat(11), &obj_unit);
            super::queue_cb::<Dev, Seat, State>(&mut st, &Dev, &obj_seat);
            (st.common.seen, st.dev_seat)
        }
    }
}

fn main() -> i32 {
    test_vecdeque_search();
    test_smallvec_collect();
    let r = Reply { fmt: 8, val: vec![3, 4, 5] };
    let got: Vec<u8> = r.value8().unwrap().collect();
    assert_eq!(got, vec![3, 4, 5]);
    let (parts, _) = build_req(Cow::Borrowed(&[9u8]));
    assert_eq!(parts[2].len(), 1);
    let raw = 0x1234u16.to_ne_bytes();
    let Ev::Btn(b) = parse_ev(&raw).unwrap();
    assert_eq!(b.0, 0x1234);
    assert_eq!(test_map_fd_never(), 9);
    let (_, v) = nom8::be_u16_c(&[42u8, 99]).ok().unwrap();
    assert_eq!(v, 42u16);
    let pd = parse_disp("12", "3").unwrap();
    assert_eq!((pd.display, pd.screen), (12, 3));
    assert_eq!(wl_sim::watch::run(), (11, 77));

    // 10. Nested tuple pattern with `TryParse::try_parse` (`x11rb` `properties.rs:224`).
    {
        impl<A: TryParse, B: TryParse> TryParse for (A, B) {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let (a, rem) = A::try_parse(value)?;
                let (b, rem) = B::try_parse(rem)?;
                Ok(((a, b), rem))
            }
        }
        struct Aspect {
            num: u16,
            den: u16,
        }
        impl Aspect {
            fn new(num: u16, den: u16) -> Self {
                Aspect { num, den }
            }
        }
        impl TryParse for Aspect {
            fn try_parse(value: &[u8]) -> Result<(Self, &[u8]), ParseErr> {
                let ((numerator, denominator), remaining) = TryParse::try_parse(value)?;
                let result = Aspect::new(numerator, denominator);
                Ok((result, remaining))
            }
        }
        let mut buf = Vec::new();
        buf.extend_from_slice(&16u16.to_ne_bytes());
        buf.extend_from_slice(&9u16.to_ne_bytes());
        let (asp, rem) = Aspect::try_parse(&buf).unwrap();
        assert_eq!((asp.num, asp.den, rem.len()), (16, 9, 0));
    }

    // 11. Component-based cross-type `PartialEq` between `Cow<OsStr>`/`OsStr`/`Cow<Path>` and `Path`/`PathBuf`.
    {
        use std::ffi::{OsStr, OsString};
        use std::path::{Path, PathBuf};
        let cow_os: Cow<'_, OsStr> = Cow::Borrowed(OsStr::new("/a/./b/"));
        let pb = PathBuf::from("/a/b");
        assert_eq!(cow_os, pb);
        assert_eq!(pb, cow_os);
        assert_eq!(cow_os, Path::new("/a//b"));
        assert_eq!(OsStr::new("/a/./b/"), pb);
        assert_eq!(OsString::from("/a/./b/"), Path::new("/a/b"));
        let cow_p: Cow<'_, Path> = Cow::Borrowed(Path::new("/a/./b/"));
        assert_eq!(cow_p, pb);
    }

    0
}
"#;
    run_rust_both(src, 0);

    // Cross-target Windows check: `snprintf` and `printf` stay unbound external
    // symbols (satisfied from `libc/lib/printf_ext.c` -> `ucrtbase.dll`) rather
    // than binding directly to `msvcrt.dll`, and `fmaf` binds to `ucrtbase.dll`.
    let win_src = r#"
unsafe extern "C" {
    fn fmaf(a: f32, b: f32, c: f32) -> f32;
}
fn main() {
    let s = format!("{:.1}", 111.05f64);
    println!("{} {:.1}", s, 1.5f64);
    eprintln!("err {:.1}", 2.5f64);
    let _ = unsafe { fmaf(1.0, 2.0, 3.0) };
}
"#;
    super::with_large_stack(move || {
        use super::format_errors;
        use crate::rust::{CompileOptions, compile_source_with_options};
        use crate::{NativeOptions, OutputKind, Target, emit_native_with_options};

        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let opts = CompileOptions::default().with_target(target);
            let prog = compile_source_with_options(win_src, &opts).unwrap_or_else(|e| {
                panic!(
                    "compile failed for {target:?}:\n{}",
                    format_errors(win_src, &e)
                );
            });
            for dylib in &prog.dylibs {
                for b in &dylib.bindings {
                    assert!(
                        !matches!(
                            b.real_symbol.as_str(),
                            "snprintf" | "_snprintf" | "printf" | "fprintf" | "sprintf"
                        ),
                        "{target:?}: unexpected direct DLL binding {} -> {}",
                        dylib.path,
                        b.real_symbol
                    );
                }
            }
            assert!(
                prog.dylibs.iter().any(|d| d.path.contains("ucrtbase")
                    && d.bindings.iter().any(|b| b.real_symbol == "fmaf")),
                "{target:?}: expected fmaf bound to ucrtbase"
            );
            assert!(
                prog.extern_function_imports
                    .iter()
                    .any(|(_, n)| n == "snprintf"),
                "{target:?}: expected unbound external snprintf for printf_ext.c"
            );
            assert!(
                prog.extern_function_imports
                    .iter()
                    .any(|(_, n)| n == "printf"),
                "{target:?}: expected unbound external printf for printf_ext.c"
            );
            let mut nopts = NativeOptions::new().with_optimize();
            nopts.output_kind = OutputKind::Relocatable;
            nopts.verify_ssa = true;
            let obj = emit_native_with_options(&prog, target, nopts)
                .unwrap_or_else(|e| panic!("emit_native failed for {target:?}: {e}"));
            assert!(!obj.is_empty());
        }
    });
}

#[test]
fn zed_util_async_drops_and_generics() {
    let src = r#"
use std::collections::HashMap;
use std::future::Future;
use std::mem;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

struct YieldOnce(bool);
impl Future for YieldOnce {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

fn block_on_simple<F: Future>(mut fut: F) -> F::Output {
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker { RawWaker::new(p, &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(core::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = unsafe { Pin::new_unchecked(&mut fut) };
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

struct Tracked {
    drops: Arc<AtomicUsize>,
    val: i32,
}
impl Drop for Tracked {
    fn drop(&mut self) {
        self.drops.fetch_add(1, Ordering::SeqCst);
    }
}
struct Holder {
    opt: Option<Tracked>,
}

async fn async_mutex_and_match_ref(m: &Mutex<Vec<i32>>, drops: Arc<AtomicUsize>) -> i32 {
    let mut sum = 0;
    for _ in 0..2 {
        YieldOnce(false).await;
        // Temporary MutexGuard inside `mem::take(&mut *m.lock().unwrap())` must drop at `;`.
        let mut taken = mem::take(&mut *m.lock().unwrap());
        sum += taken.iter().copied().sum::<i32>();
        taken.push(10);
        // Second lock in the same loop iteration must not self-deadlock.
        m.lock().unwrap().append(&mut taken);
    }
    let mut holder = Holder {
        opt: Some(Tracked { drops, val: 7 }),
    };
    if let Some(ref mut t) = holder.opt {
        YieldOnce(false).await;
        t.val += 5;
    }
    let taken_val = holder.opt.take().unwrap().val;
    sum + taken_val
}

struct RecNode<T> {
    val: T,
    next: Option<Box<RecNode<T>>>,
}

struct OrFut<A, B>(A, B);
impl<A: Future, B: Future<Output = A::Output>> Future for OrFut<A, B> {
    type Output = A::Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        unsafe {
            let this = self.get_unchecked_mut();
            if let Poll::Ready(v) = Pin::new_unchecked(&mut this.0).poll(cx) {
                return Poll::Ready(v);
            }
            match Pin::new_unchecked(&mut this.1).poll(cx) {
                Poll::Ready(v) => Poll::Ready(v),
                Poll::Pending => Poll::Pending,
            }
        }
    }
}

async fn never_finishes() -> ! {
    loop {
        YieldOnce(false).await;
    }
}

fn main() -> i32 {
    let m = Mutex::new(vec![1, 2, 3]);
    let drops = Arc::new(AtomicUsize::new(0));
    let res = block_on_simple(async_mutex_and_match_ref(&m, drops.clone()));
    assert_eq!(res, 6 + 16 + 12);
    assert_eq!(drops.load(Ordering::SeqCst), 1);

    // QualifiedPath with wildcards.
    let mut map = <HashMap<_, Vec<_>>>::new();
    map.insert("k", vec![1i32, 2]);
    assert_eq!(map.get("k").unwrap().len(), 2);

    // str::match_indices with char array and slice::select_nth_unstable.
    let hits: Vec<(usize, &str)> = "a-b+c".match_indices(&['-', '+']).collect();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0], (1, "-"));
    assert_eq!(hits[1], (3, "+"));

    let mut nums = [9i32, 2, 7, 1, 5];
    let (_, med, _) = nums.select_nth_unstable(2);
    assert_eq!(*med, 5);

    // Recursive generic ADT layout.
    let n = RecNode {
        val: 10u64,
        next: Some(Box::new(RecNode { val: 20u64, next: None })),
    };
    assert_eq!(n.val + n.next.unwrap().val, 30);

    // Future<Output = !> satisfies Future<Output = i32>.
    let v = block_on_simple(OrFut(async { 42i32 }, never_finishes()));
    assert_eq!(v, 42);

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn zed_rope_gpui_bringup_regressions() {
    let src = r#"
use std::marker::PhantomData;
use std::mem;

trait BaseCollect {
    type Item;
}
trait SubHomogeneous: BaseCollect {}
impl<A> BaseCollect for (A, A) {
    type Item = A;
}
impl<A> SubHomogeneous for (A, A) {}

trait UnrelatedPair {
    type Item;
}
impl<A, B> UnrelatedPair for (A, B) {
    type Item = u8;
}

struct PairWin<I, T> {
    iter: I,
    _t: PhantomData<T>,
}
impl<I, T> Iterator for PairWin<I, T>
where
    I: Iterator<Item = T::Item>,
    T: SubHomogeneous + Clone,
    T::Item: Clone,
{
    type Item = T;
    fn next(&mut self) -> Option<T> {
        let _ = self.iter.next()?;
        None
    }
}

trait SeekT<S, D> {
    fn hit(&self) -> i32;
}
struct EndMark<D>(PhantomData<D>);
impl<D> EndMark<D> {
    fn new() -> Self {
        Self(PhantomData)
    }
}
impl<S, D> SeekT<S, D> for EndMark<D> {
    fn hit(&self) -> i32 {
        7
    }
}
struct Cur<S, D>(PhantomData<(S, D)>);
impl<S, D> Cur<S, D> {
    fn slice<Target>(&mut self, end: &Target) -> i32
    where
        Target: SeekT<S, D>,
    {
        end.hit()
    }
    fn suffix(&mut self) -> i32 {
        self.slice(&EndMark::new())
    }
}

trait Domain {
    fn ordered() -> i32;
}
struct IntSet<T>(PhantomData<T>);
impl<T: Domain> IntSet<T> {
    fn iter(&self) -> impl Iterator<Item = T> + '_ {
        let _ = T::ordered();
        core::iter::empty()
    }
    fn first(&self) -> Option<T> {
        self.iter().next()
    }
}
#[derive(Clone, Copy, PartialEq)]
enum SampleFmt {
    Uint,
    Float,
}
fn sample_from_u16(v: u16) -> SampleFmt {
    if v == 1 { SampleFmt::Uint } else { SampleFmt::Float }
}
fn find_uint_vec<T: TryFrom<u64>>() -> Result<Option<Vec<T>>, ()> {
    Ok(Some(vec![T::try_from(1u64).ok().unwrap()]))
}
fn decode_sample_fmt() -> Result<SampleFmt, ()> {
    let fmt = match find_uint_vec()? {
        Some(vals) => {
            let fmts: Vec<_> = vals.into_iter().map(sample_from_u16).collect();
            let Some(first) = fmts.first().copied() else {
                return Err(());
            };
            if !fmts.iter().all(|&s| s == first) {
                return Err(());
            }
            first
        }
        None => SampleFmt::Uint,
    };
    Ok(fmt)
}

struct M1;
struct M2;
struct Prov;
trait DataProv<M> {
    type Out;
    fn load(&self) -> Self::Out;
}
impl DataProv<M1> for Prov {
    type Out = i32;
    fn load(&self) -> i32 {
        11
    }
}
impl DataProv<M2> for Prov {
    type Out = u64;
    fn load(&self) -> u64 {
        22
    }
}

fn rpit_match_none(inp: Option<i32>) -> Result<Option<impl Fn() -> i32>, ()> {
    let val = match inp {
        None => return Ok(None),
        Some(v) => v,
    };
    Ok(Some(move || val + 1))
}

fn main() -> i32 {
    // 1. Default for core::slice::Iter and IterMut via mem::take.
    let arr = [10i32, 20];
    let mut it = arr.iter();
    let taken = mem::take(&mut it);
    assert_eq!(taken.count(), 2);
    assert_eq!(it.count(), 0);
    let mut arr_m = [3i32, 4];
    let mut it_m = arr_m.iter_mut();
    let taken_m = mem::take(&mut it_m);
    assert_eq!(taken_m.count(), 2);
    assert_eq!(it_m.count(), 0);

    // 2. Supertrait assoc type bound in satisfies_param_bounds.
    let v: Vec<(usize, usize)> = vec![(1, 2)];
    let pw = PairWin {
        iter: v.into_iter(),
        _t: PhantomData::<((usize, usize), (usize, usize))>,
    };
    assert_eq!(pw.filter_map(|p| Some(p.0.0)).count(), 0);

    // 3. Ref-wrapped trait-bound-arg ctor inference (&EndMark::new()).
    let mut c: Cur<u32, u64> = Cur(PhantomData);
    assert_eq!(c.suffix(), 7);

    // 4. Reverse generic impl method scan respects impl trait bounds.
    assert!(decode_sample_fmt().unwrap() == SampleFmt::Uint);

    // 5. Multi-impl generic trait disambiguation by expected return type.
    let p = Prov;
    let a: i32 = p.load();
    let b: u64 = p.load();
    assert_eq!(a, 11);
    assert_eq!(b, 22);

    // 6. Match arm bare None does not shadow local in hint_env + RPIT closure.
    assert!(rpit_match_none(None).unwrap().is_none());
    let f = rpit_match_none(Some(41)).unwrap().unwrap();
    assert_eq!(f(), 42);

    0
}
"#;
    run_rust_both(src, 0);
}

#[test]
fn zed_settings_waves_21_to_43_regressions() {
    let src = r#"
use core::future::Future;
use core::mem::ManuallyDrop;
use core::ops::{Deref, DerefMut};
use core::pin::Pin;
use core::sync::atomic::{AtomicI32, Ordering};
use core::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::borrow::Borrow;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

// 1. `core::mem::transmute` used via fn-item / generic ref-cast wrapper.
#[repr(transparent)]
struct WrapU32(u32);
fn ref_cast_mut(x: &mut u32) -> &mut WrapU32 {
    let f: unsafe fn(&mut u32) -> &mut WrapU32 = core::mem::transmute;
    unsafe { f(x) }
}

// 2. `Arc::new_cyclic` refcount invariant when `T` holds `Weak<T>` and another `Arc`.
struct CyclicNode {
    this: Weak<CyclicNode>,
    payload: Arc<String>,
}

// 3. Async `if let ... && ...` chains and `let ... else` with `Drop` values.
struct YieldOnce<T> {
    yielded: bool,
    val: Option<T>,
}
impl<T> YieldOnce<T> {
    fn new(v: T) -> Self {
        Self {
            yielded: false,
            val: Some(v),
        }
    }
}
impl<T> Unpin for YieldOnce<T> {}
impl<T> Future for YieldOnce<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        if !self.yielded {
            self.yielded = true;
            return Poll::Pending;
        }
        Poll::Ready(self.val.take().unwrap())
    }
}

fn block_on<F: Future>(fut: F) -> F::Output {
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(core::ptr::null(), &VTABLE)
    }
    fn noop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(core::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(fut);
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
    }
}

async fn async_let_chains() -> (Vec<String>, Vec<String>, usize, String) {
    let mut out1 = Vec::new();
    if let Ok(s) = YieldOnce::new(Ok::<String, ()>(String::from("alpha"))).await
        && !s.is_empty()
    {
        out1.push(s);
    }

    let mut out2 = Vec::new();
    if out1.len() == 1
        && let Ok(s) = YieldOnce::new(Ok::<String, ()>(String::from("beta"))).await
    {
        out2.push(s);
    }

    let mut ref_len = 0usize;
    if let Ok(ref s) = YieldOnce::new(Ok::<String, ()>(String::from("gamma"))).await
        && s.starts_with('g')
    {
        ref_len = s.len();
    }

    let Ok(le) = YieldOnce::new(Ok::<String, ()>(String::from("delta"))).await else {
        return (out1, out2, ref_len, String::new());
    };
    (out1, out2, ref_len, le)
}

// 4. `#[used] #[link_section]` constructor static inside an uncalled function.
static CTOR_RAN: AtomicI32 = AtomicI32::new(0);
#[allow(dead_code)]
fn __uncalled_ctor_holder() {
    extern "C" fn init_fn() {
        CTOR_RAN.fetch_add(1, Ordering::SeqCst);
    }
    const _: () = {
        #[cfg(target_os = "macos")]
        #[used]
        #[link_section = "__DATA,__mod_init_func"]
        static CTOR: extern "C" fn() = init_fn;

        #[cfg(target_os = "linux")]
        #[used]
        #[link_section = ".init_array"]
        static CTOR: extern "C" fn() = init_fn;

        #[cfg(target_os = "windows")]
        #[used]
        #[link_section = ".CRT$XCU"]
        static CTOR: extern "C" fn() = init_fn;
    };
}

// 5. `Borrow<Q>` through `Deref::Target`, `ManuallyDrop<Box<...>>` tuple struct init.
#[derive(Hash, PartialEq, Eq)]
struct KeyInner(u32);
#[derive(Hash, PartialEq, Eq)]
struct KeyWrap(KeyInner);
impl Deref for KeyWrap {
    type Target = KeyInner;
    fn deref(&self) -> &KeyInner {
        &self.0
    }
}
impl Borrow<KeyInner> for KeyWrap {
    fn borrow(&self) -> &KeyInner {
        &self.0
    }
}

struct StoreInner<T>(T);
struct Store<T> {
    inner: ManuallyDrop<Box<StoreInner<T>>>,
}
struct StoreCtxMut<'a, T>(&'a mut StoreInner<T>);
impl<T> Store<T> {
    fn ctx_mut(&mut self) -> StoreCtxMut<'_, T> {
        StoreCtxMut(&mut self.inner)
    }
}

fn rpit_early_ok(flag: bool) -> Result<impl Iterator<Item = i32>, &'static str> {
    if flag {
        return Ok([1, 2].into_iter());
    }
    Err("nope")
}

fn main() -> i32 {
    // 1. transmute via fn item
    let mut n = 10u32;
    let w = ref_cast_mut(&mut n);
    w.0 += 32;
    assert_eq!(n, 42);

    // 2. Arc::new_cyclic drop without UAF
    let shared = Arc::new(String::from("alive"));
    {
        let node: Arc<CyclicNode> = Arc::new_cyclic(|w| CyclicNode {
            this: w.clone(),
            payload: shared.clone(),
        });
        assert!(node.this.upgrade().is_some());
        assert_eq!(Arc::strong_count(&shared), 2);
    }
    assert_eq!(Arc::strong_count(&shared), 1);
    assert_eq!(shared.as_str(), "alive");

    // 3. Async let-chains & let-else
    let (o1, o2, rlen, le) = block_on(async_let_chains());
    assert_eq!(o1, vec![String::from("alpha")]);
    assert_eq!(o2, vec![String::from("beta")]);
    assert_eq!(rlen, 5);
    assert_eq!(le, "delta");

    // 4. Uncalled-fn link_section constructor ran before main
    assert_eq!(CTOR_RAN.load(Ordering::SeqCst), 1);

    // 5. Deref-through Borrow lookup & ManuallyDrop<Box<...>> tuple struct init & RPIT Ok
    let mut map: HashMap<KeyWrap, i32> = HashMap::new();
    map.insert(KeyWrap(KeyInner(7)), 99);
    let probe = KeyWrap(KeyInner(7));
    assert_eq!(map.get(&*probe), Some(&99));

    let mut st = Store {
        inner: ManuallyDrop::new(Box::new(StoreInner(41i32))),
    };
    st.ctx_mut().0 .0 += 1;
    assert_eq!(st.inner.0, 42);
    unsafe { ManuallyDrop::drop(&mut st.inner) };

    let sum: i32 = rpit_early_ok(true).unwrap().sum();
    assert_eq!(sum, 3);
    assert!(rpit_early_ok(false).is_err());

    0
}
"#;
    run_rust_both(src, 0);
}
