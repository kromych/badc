//! Drop glue, atomics, `Box`/`Vec`/`String`/`Rc`/`Deref`, core surface,
//! and `std` collections, sync, I/O, path, TLS, and macro tests.

use super::*;

/// A function that can be left at many places, with more values at each, drops them in code that
/// grows with their number and not with its square.
#[test]
fn ways_out_share_their_drops() {
    use crate::badc_codegen::ssa::shadow::produce_ssa_funcs;
    if reference::requested() {
        return;
    }
    let size = |step: &str, values: usize| {
        let steps = (0..values).map(|i| step.replace('@', &i.to_string()));
        let steps: alloc::string::String = steps.collect();
        let src = format!(
            "fn part(i: u32) -> Result<Box<u32>, u32> {{
                if i < 1000 {{ Ok(Box::new(i)) }} else {{ Err(i) }}
            }}
            #[unsafe(no_mangle)]
            pub fn work(turns: u32) -> Result<u32, u32> {{
                for _ in 0..turns {{ {steps} }}
                Ok(1)
            }}
            fn main() {{ let _ = work(2); }}"
        );
        let opts = CompileOptions::default().with_target(Target::LinuxX64);
        let prog = compile_source_with_options(&src, &opts).expect("compiles");
        let funcs = produce_ssa_funcs(&prog, Target::LinuxX64, false, true).expect("ssa");
        let work = funcs.iter().find(|f| f.name == "work");
        work.expect("the function").insts.len()
    };
    with_large_stack(move || {
        for step in [
            "let v@ = part(@)?; ",
            "let v@ = part(@)?; if *v@ == 70 { break; } ",
            "let v@ = part(@); if v@.is_err() { continue; } ",
        ] {
            let (few, many) = (size(step, 40), size(step, 80));
            assert!(many < few * 5 / 2, "{step}: {few} and {many}");
        }
    });
}

#[test]
fn drop_glue_order_flags_temporaries_and_atomics() {
    run_rust_both(
        r#"
use core::mem::{self, ManuallyDrop};
use core::sync::atomic::{AtomicUsize, Ordering};

static mut LOG: [i32; 32] = [0; 32];
static mut LOG_LEN: usize = 0;
static ATOMIC_DROPS: AtomicUsize = AtomicUsize::new(0);

fn push_log(v: i32) {
    unsafe {
        LOG[LOG_LEN] = v;
        LOG_LEN += 1;
    }
}

struct Trace(i32);
impl Drop for Trace {
    fn drop(&mut self) {
        push_log(self.0);
        ATOMIC_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

struct Pair {
    first: Trace,
    second: Trace,
}

impl Drop for Pair {
    fn drop(&mut self) {
        push_log(self.first.0 * 100);
    }
}

enum Holder {
    One(Trace),
    Empty,
}

struct NonDropPair(Trace, Trace);

fn early_return_test(early: bool) -> i32 {
    let _a = Trace(10);
    let _b = Trace(20);
    if early {
        return 7;
    }
    let _c = Trace(30);
    9
}

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    assert!(mem::needs_drop::<Trace>());
    assert!(mem::needs_drop::<[Trace; 3]>());
    assert!(!mem::needs_drop::<[Trace; 0]>());
    assert!(!mem::needs_drop::<i32>());
    assert!(!mem::needs_drop::<ManuallyDrop<Trace>>());

    // Reverse local order + struct Drop runs before fields in declaration order.
    {
        let _p = Pair { first: Trace(1), second: Trace(2) };
        let _t = Trace(3);
    }
    // Expected: _t (3), then _p.drop (100), _p.first (1), _p.second (2).
    unsafe {
        assert_eq!(LOG_LEN, 4);
        assert_eq!(LOG[0], 3);
        assert_eq!(LOG[1], 100);
        assert_eq!(LOG[2], 1);
        assert_eq!(LOG[3], 2);
        LOG_LEN = 0;
    }

    // Loop reinit drop flag + break vs drop(x).
    for i in 0..2 {
        let t = Trace(40 + i);
        if i == 1 {
            break;
        }
        drop(t);
    }
    unsafe {
        assert_eq!(LOG_LEN, 2);
        assert_eq!(LOG[0], 40);
        assert_eq!(LOG[1], 41);
        LOG_LEN = 0;
    }

    // Reassignment drops old value, forget suppresses drop, ManuallyDrop::drop runs explicitly.
    {
        let mut x = Trace(50);
        x = Trace(51);
        let y = Trace(52);
        mem::forget(y);
        let mut md = ManuallyDrop::new(Trace(53));
        unsafe { ManuallyDrop::drop(&mut md); }
        let _ = x; // place wildcard does NOT drop `x` early
        unsafe {
            assert_eq!(LOG_LEN, 2);
            assert_eq!(LOG[0], 50);
            assert_eq!(LOG[1], 53);
        }
    }
    unsafe {
        assert_eq!(LOG_LEN, 3);
        assert_eq!(LOG[2], 51);
        LOG_LEN = 0;
    }

    // Temporary lifetime extension vs statement-end drop + enum + partial move + early return.
    {
        let _ = Trace(60);
        unsafe { assert_eq!(LOG_LEN, 1); }
        let _r = &Trace(61);
        unsafe { assert_eq!(LOG_LEN, 1); }
        let e = Holder::One(Trace(62));
        drop(e);
        let np = NonDropPair(Trace(63), Trace(64));
        drop(np.0);
        unsafe { assert_eq!(LOG_LEN, 3); }
    }
    unsafe {
        assert_eq!(LOG_LEN, 5);
        assert_eq!(LOG[0], 60);
        assert_eq!(LOG[1], 62);
        assert_eq!(LOG[2], 63);
        assert_eq!(LOG[3], 64);
        assert_eq!(LOG[4], 61);
        LOG_LEN = 0;
    }

    assert_eq!(early_return_test(true), 7);
    unsafe {
        assert_eq!(LOG_LEN, 2);
        assert_eq!(LOG[0], 20);
        assert_eq!(LOG[1], 10);
    }
    assert_eq!(ATOMIC_DROPS.load(Ordering::SeqCst), 15);
    42
}
"#,
        42,
    );
}

#[test]
fn alloc_std_box_vec_string_format_rc_and_deref() {
    run_rust_both(
        r#"
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

static DROPS: AtomicUsize = AtomicUsize::new(0);

struct Track(i32);
impl Drop for Track {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

trait Base {
    fn base_val(&self) -> i32;
}
trait Sub: Base {
    fn sub_val(&self) -> i32;
}
impl Base for Track {
    fn base_val(&self) -> i32 { self.0 }
}
impl Sub for Track {
    fn sub_val(&self) -> i32 { self.0 * 10 }
}

#[derive(Clone, Debug, PartialEq)]
struct Holder {
    o: Option<String>,
    nums: Vec<i32>,
}

#[derive(PartialEq)]
enum Tree {
    Leaf(i32),
    Node(Box<Tree>, Box<Tree>),
}

#[derive(Debug, PartialEq)]
enum Chain {
    End(usize),
    Next(Rc<Chain>),
}

struct Wrap<T>(T);
impl<T> Deref for Wrap<T> {
    type Target = T;
    fn deref(&self) -> &T { &self.0 }
}
impl<T> DerefMut for Wrap<T> {
    fn deref_mut(&mut self) -> &mut T { &mut self.0 }
}

fn static_tuple_ref() -> &'static u32 {
    &(42,).0
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. Box<T>, DerefMove without double-drop, Box::into_raw/from_raw, Box eq.
    {
        let b = Box::new(Track(7));
        assert_eq!(b.0, 7);
        let moved = *b;
        assert_eq!(moved.0, 7);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 1);

    let b1 = Box::new(10i32);
    let b2 = Box::new(10i32);
    assert_eq!(b1, b2);
    let raw = Box::into_raw(Box::new(99i32));
    let b3 = unsafe { Box::from_raw(raw) };
    assert_eq!(*b3, 99);

    // 2. Box<dyn Trait>, supertrait upcast, Box<dyn Fn>, Box<[T]>.
    {
        let sub: Box<dyn Sub> = Box::new(Track(5));
        assert_eq!(sub.sub_val(), 50);
        let base: Box<dyn Base> = sub;
        assert_eq!(base.base_val(), 5);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 2);

    let f: Box<dyn Fn(i32) -> i32> = Box::new(|x| x + 3);
    assert_eq!(f(4), 7);

    {
        let bs: Box<[Track]> = Box::new([Track(1), Track(2), Track(3)]);
        assert_eq!(bs.len(), 3);
        assert_eq!(bs[1].0, 2);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 5);

    // 3. Vec<T>, vec! macro, inference, slicing, iter/iter_mut/into_iter, value eq.
    let mut v = Vec::new();
    v.push(10);
    v.push(20);
    v.push(30);
    assert_eq!(v, [10, 20, 30]);
    assert_eq!(&v[1..3], &[20, 30][..]);
    for x in &mut v {
        *x += 1;
    }
    assert_eq!(v, vec![11, 21, 31]);
    let mut sum = 0;
    for x in v {
        sum += x;
    }
    assert_eq!(sum, 63);

    let bv = vec![Box::new(10), Box::new(20)];
    assert_eq!(*bv[0] + *bv[1], 30);

    // 4. String, format!, to_string, into, deep derived Clone, match field reassign, let-else.
    let mut s = String::from("hi");
    s.push(' ');
    s.push_str("rust");
    assert_eq!(s, "hi rust");
    let s2: String = "abc".into();
    assert_eq!(format!("{}={} {:x}", s2, static_tuple_ref(), 255), "abc=42 ff");
    assert_eq!(static_tuple_ref().to_string(), "42");

    let mut h = Holder { o: Some("right".to_string()), nums: vec![1, 2] };
    let h_clone = h.clone();
    assert_eq!(h, h_clone);
    let moved_str = match h.o {
        Some(val) => {
            h.o = Some("wrong".to_string());
            val
        }
        None => String::new(),
    };
    assert_eq!(moved_str, "right");
    let Some(cur) = h.o else {
        panic!("expected Some");
    };
    assert_eq!(cur, "wrong");

    // 5. Rc/Arc with r.clone() and Rc::clone(&r), recursive structural eq, custom Deref/DerefMut.
    {
        let r1 = Rc::new(Track(9));
        let r2 = r1.clone();
        let r3 = Rc::clone(&r2);
        assert_eq!(Rc::strong_count(&r1), 3);
        assert_eq!(r3.0, 9);
        drop(r1);
        drop(r2);
        assert_eq!(DROPS.load(Ordering::SeqCst), 5);
    }
    assert_eq!(DROPS.load(Ordering::SeqCst), 6);

    let a1 = Arc::new(123i32);
    let a2 = a1.clone();
    assert_eq!(Arc::strong_count(&a1), 2);
    assert_eq!(*a2, 123);

    let t1 = Tree::Node(Box::new(Tree::Leaf(1)), Box::new(Tree::Leaf(2)));
    let t2 = Tree::Node(Box::new(Tree::Leaf(1)), Box::new(Tree::Leaf(2)));
    let t3 = Tree::Node(Box::new(Tree::Leaf(1)), Box::new(Tree::Leaf(3)));
    assert!(t1 == t2);
    assert!(t1 != t3);

    let c1 = Rc::new(Chain::Next(Rc::new(Chain::End(44))));
    let c2 = Rc::new(Chain::Next(Rc::new(Chain::End(44))));
    assert_eq!(&*c1, &*c2);

    let mut w = Wrap(String::from("wrap"));
    assert_eq!(&**w, "wrap");
    w.push_str("!");
    assert_eq!(&*w, "wrap!");

    let outer: &'static str = "keep";
    {
        let tmp = "overwrite".to_string();
        let ref mut inner = &*outer;
        *inner = &*tmp;
    }
    assert_eq!(outer, "keep");

    42
}
"#,
        42,
    );
}

#[test]
fn core_surface_derives_iterators_async_and_rpit() {
    run_rust_both(
        r#"
use std::cmp::Ordering;
use std::hash::{Hash, Hasher, DefaultHasher};
use std::ops::{Index, IndexMut};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
struct Record<T> {
    tag: u8,
    val: T,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Choice {
    #[default]
    Empty,
    Pair(i32, i32),
    Named { label: &'static str, score: u32 },
}

struct Bag {
    items: [i32; 4],
}
impl Index<usize> for Bag {
    type Output = i32;
    fn index(&self, idx: usize) -> &i32 { &self.items[idx] }
}
impl IndexMut<usize> for Bag {
    fn index_mut(&mut self, idx: usize) -> &mut i32 { &mut self.items[idx] }
}

trait AssocFn {
    type Out<const N: usize>;
}
impl AssocFn for u32 {
    type Out<const N: usize> = [u32; N];
}

struct CallOut<F: FnOnce() -> T, T>(F::Output);

fn make_call_out<T, F: FnOnce() -> T>(f: F) -> CallOut<F, T> {
    CallOut(f())
}

fn make_result_rpit(x: i32) -> Result<impl std::fmt::Debug, ()> {
    Ok(x + 1)
}

async fn async_add(a: i32, b: i32) -> i32 {
    let part = async move { a * 2 }.await;
    part + b
}

struct EvalOrder {
    a: i32,
    b: i32,
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. Full #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default, Hash)] on generic & enum & local types.
    let r0: Record<i32> = Record::default();
    let r1 = Record { tag: 1, val: 10i32 };
    let r2 = Record { tag: 1, val: 20i32 };
    assert_eq!(r0, Record { tag: 0, val: 0 });
    assert_eq!(r1.cmp(&r2), Ordering::Less);
    assert_eq!(format!("{:?}", r1), "Record { tag: 1, val: 10 }");

    let mut h1 = DefaultHasher::new();
    let mut h2 = DefaultHasher::new();
    r1.hash(&mut h1);
    r1.clone().hash(&mut h2);
    assert_eq!(h1.finish(), h2.finish());

    assert_eq!(Choice::default(), Choice::Empty);
    assert_eq!(format!("{:?}", Choice::Pair(3, 4)), "Pair(3, 4)");
    assert_eq!(
        format!("{:?}", Choice::Named { label: "ok", score: 7 }),
        "Named { label: \"ok\", score: 7 }"
    );

    #[derive(Debug, PartialEq)]
    struct Local(i32);
    assert_eq!(format!("{:?}", Local(9)), "Local(9)");

    // 2. Iterator combinators, Range as Iterator, collect::<Vec<_>>, cloned, str::parse.
    let squares: Vec<_> = (1i32..=5).filter(|x| *x % 2 == 1).map(|x| x * x).collect();
    assert_eq!(squares, vec![1, 9, 25]);
    let ssum: i32 = squares.iter().cloned().sum();
    assert_eq!(ssum, 35);
    assert_eq!("12345".parse::<i32>().unwrap(), 12345);
    assert_eq!("-77".parse::<i64>().unwrap(), -77);
    assert_eq!(vec![vec![1u32, 2u32]][0][1], 2);

    // 3. Overloaded Index/IndexMut, GATs, F::Output, nested RPIT, let impl Trait.
    let mut bag = Bag { items: [10, 20, 30, 40] };
    bag[2] += 5;
    assert_eq!(bag[2], 35);

    let arr: <u32 as AssocFn>::Out<3> = [7, 8, 9];
    assert_eq!(arr[2], 9);

    let co = make_call_out(|| 19i32);
    assert_eq!(co.0, 19);
    let Ok(rpit_v) = make_result_rpit(41) else { panic!("bad") };
    assert_eq!(format!("{:?}", rpit_v), "42");

    // 4. async fn / async move block / .await.
    let fut = async {
        let fut = async_add(15, 12);
        fut.await
    };
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    assert_eq!(std::pin::pin!(fut).as_mut().poll(&mut cx), std::task::Poll::Ready(42));

    // 5. Float range patterns, fmod signum under -O, struct source-order eval.
    let bucket = match 2.5f64 {
        0.0..1.0 => 1,
        1.0..=3.0 => 2,
        _ => 3,
    };
    assert_eq!(bucket, 2);
    let neg_zero = std::hint::black_box(-1.0f64) % std::hint::black_box(-1.0f64);
    assert_eq!(neg_zero.signum(), (-1.0f64 % -1.0f64).signum());

    let mut step = 0i32;
    let eo = EvalOrder {
        b: { step += 1; step },
        a: { step += 1; step },
    };
    assert_eq!(eo.b, 1);
    assert_eq!(eo.a, 2);

    42
}
"#,
        42,
    );
}

#[test]
fn std_collections_sync_io_path_tls_and_macros() {
    run_rust_both(
        r#"
use std::any::{TypeId, type_name, type_name_of_val};
use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, LinkedList, VecDeque};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::io::{BufRead, BufReader, BufWriter, Cursor, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, OnceLock, RwLock, mpsc};

thread_local! {
    static TLS_COUNT: Cell<i32> = const { Cell::new(10) };
    static TLS_LOG: RefCell<Vec<i32>> = RefCell::new(Vec::new());
}

mod nested {
    pub fn where_am_i() -> &'static str {
        module_path!()
    }
}

pub fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    // 1. HashMap + Borrow<str> lookup + entry API + swap-remove bucket repair + Clone/Eq.
    let mut hm: HashMap<String, i32> = HashMap::new();
    for i in 0..24 {
        let k = format!("k{}", i);
        assert_eq!(hm.insert(k, i * 10), None);
    }
    assert_eq!(hm.len(), 24);
    assert_eq!(hm.get("k5"), Some(&50));
    assert_eq!(hm["k12"], 120);
    *hm.entry(String::from("k5")).and_modify(|v| *v += 7).or_insert(0) += 3;
    assert_eq!(hm.get("k5"), Some(&60));
    assert_eq!(*hm.entry(String::from("fresh")).or_insert(99), 99);
    assert_eq!(hm.remove("k0"), Some(0));
    assert_eq!(hm.remove("k12"), Some(120));
    assert_eq!(hm.get("k12"), None);
    assert_eq!(hm.get("k23"), Some(&230));
    assert_eq!(hm.len(), 23);
    let hm2 = hm.clone();
    assert_eq!(hm, hm2);

    // 2. HashSet.
    let mut hs: HashSet<String> = HashSet::new();
    assert!(hs.insert(String::from("a")));
    assert!(!hs.insert(String::from("a")));
    assert!(hs.insert(String::from("b")));
    assert!(hs.contains("a"));
    assert!(hs.remove("a"));
    assert!(!hs.contains("a"));
    assert_eq!(hs.len(), 1);

    // 3. BTreeMap / BTreeSet sorted ordering + pop_first/pop_last + entry.
    let mut bm: BTreeMap<i32, &str> = BTreeMap::new();
    bm.insert(30, "c");
    bm.insert(10, "a");
    bm.insert(20, "b");
    assert_eq!(bm.first_key_value(), Some((&10, &"a")));
    assert_eq!(bm.last_key_value(), Some((&30, &"c")));
    let keys: Vec<i32> = bm.keys().copied().collect();
    assert_eq!(keys.as_slice(), &[10, 20, 30]);
    *bm.entry(20).or_insert("z") = "B";
    assert_eq!(bm.get(&20), Some(&"B"));
    assert_eq!(bm.pop_first(), Some((10, "a")));
    assert_eq!(bm.pop_last(), Some((30, "c")));

    let mut bs: BTreeSet<i32> = BTreeSet::new();
    bs.insert(5);
    bs.insert(1);
    bs.insert(3);
    assert_eq!(bs.first(), Some(&1));
    assert_eq!(bs.last(), Some(&5));

    // 4. VecDeque wrap-around growth + BinaryHeap + LinkedList.
    let mut dq = VecDeque::from([10, 20, 30]);
    dq.push_front(5);
    dq.push_front(1);
    assert_eq!(dq.pop_back(), Some(30));
    assert_eq!(dq.pop_front(), Some(1));
    for i in 0..10 {
        dq.push_back(100 + i);
    }
    assert_eq!(dq[0], 5);
    assert_eq!(dq[1], 10);
    assert_eq!(dq.len(), 13);

    let mut bh: BinaryHeap<i32> = BinaryHeap::new();
    bh.push(3);
    bh.push(9);
    bh.push(1);
    bh.push(7);
    assert_eq!(bh.peek(), Some(&9));
    assert_eq!(bh.pop(), Some(9));
    assert_eq!(bh.into_sorted_vec().as_slice(), &[1, 3, 7]);

    let mut ll: LinkedList<i32> = LinkedList::new();
    ll.push_back(2);
    ll.push_front(1);
    assert_eq!(ll.pop_front(), Some(1));
    assert_eq!(ll.pop_back(), Some(2));

    // 5. Cow<str> + Borrow + Reverse + convert::identity.
    let mut cow: Cow<str> = Cow::Borrowed("hello");
    assert!(matches!(cow, Cow::Borrowed(_)));
    assert_eq!(format!("{}", cow), "hello");
    cow.to_mut().push_str(" world");
    assert!(matches!(cow, Cow::Owned(_)));
    assert_eq!(cow.into_owned().as_str(), "hello world");
    assert!(Reverse(1) > Reverse(5));
    assert_eq!(std::convert::identity(77), 77);

    // 6. Sync primitives: Mutex, RwLock, Once, OnceLock, OnceCell, mpsc::channel.
    let m = Mutex::new(vec![1i32, 2]);
    {
        let mut g = m.lock().unwrap();
        g.push(3);
    }
    assert_eq!(m.lock().unwrap().len(), 3);

    let rw = RwLock::new(10i32);
    *rw.write().unwrap() += 5;
    assert_eq!(*rw.read().unwrap(), 15);

    let once = Once::new();
    let mut init_hits = 0i32;
    once.call_once(|| init_hits += 1);
    once.call_once(|| init_hits += 1);
    assert_eq!(init_hits, 1);
    assert!(once.is_completed());

    let ol: OnceLock<i32> = OnceLock::new();
    assert_eq!(*ol.get_or_init(|| 123), 123);
    assert_eq!(ol.set(456), Err(456));
    let oc: OnceCell<i32> = OnceCell::new();
    assert_eq!(*oc.get_or_init(|| 321), 321);

    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    tx.send(10i32).unwrap();
    tx2.send(20i32).unwrap();
    drop(tx);
    drop(tx2);
    let mut csum = 0i32;
    for v in rx {
        csum += v;
    }
    assert_eq!(csum, 30);

    // 7. io: Cursor, BufReader, BufWriter, Read, Write, Seek, copy.
    let mut cur = Cursor::new(Vec::<u8>::new());
    cur.write_all(b"line1\nline2\n").unwrap();
    cur.seek(SeekFrom::Start(0)).unwrap();
    let mut br = BufReader::new(cur);
    let mut line = String::new();
    assert_eq!(br.read_line(&mut line).unwrap(), 6);
    assert_eq!(line.as_str(), "line1\n");
    let mut bw = BufWriter::new(Vec::<u8>::new());
    let copied = std::io::copy(&mut br, &mut bw).unwrap();
    assert_eq!(copied, 6);
    let written = bw.into_inner().unwrap();
    assert_eq!(written.as_slice(), b"line2\n");

    // 8. Path, PathBuf, OsStr, OsString, CStr, CString, c"..." literals.
    let mut pb = PathBuf::from("/usr/local");
    pb.push("bin/badc.rs");
    assert_eq!(pb.file_name().and_then(|s| s.to_str()), Some("badc.rs"));
    assert_eq!(pb.extension().and_then(|s| s.to_str()), Some("rs"));
    assert_eq!(pb.file_stem().and_then(|s| s.to_str()), Some("badc"));
    assert_eq!(pb.parent(), Some(std::path::Path::new("/usr/local/bin")));
    let mut pmap: HashMap<PathBuf, i32> = HashMap::new();
    pmap.insert(PathBuf::from("foo/bar"), 55);
    assert_eq!(pmap.get(Path::new(&"foo/bar")), Some(&55));

    let cs: &CStr = c"hello";
    assert_eq!(cs.to_bytes(), b"hello");
    assert_eq!(cs.to_bytes_with_nul(), b"hello\0");
    assert_eq!(cs.to_str().unwrap(), "hello");
    let owned_c = CString::new("world").unwrap();
    assert_eq!(owned_c.as_c_str().to_bytes_with_nul(), b"world\0");
    let os = OsString::from("abc");
    assert_eq!(OsStr::new(&os).len(), 3);

    // 9. thread_local! (module-level + function-local) & module_path!().
    TLS_COUNT.set(TLS_COUNT.get() + 5);
    assert_eq!(TLS_COUNT.get(), 15);
    TLS_LOG.with_borrow_mut(|v| v.push(7));
    TLS_LOG.with_borrow(|v| assert_eq!(v.as_slice(), &[7]));
    thread_local! {
        static LOCAL_TLS: Cell<i32> = Cell::new(2);
    }
    LOCAL_TLS.set(LOCAL_TLS.get() * 3);
    assert_eq!(LOCAL_TLS.get(), 6);
    assert!(nested::where_am_i().ends_with("::nested"));

    // 10. any::TypeId / type_name / thread::spawn / panic::catch_unwind / net.
    assert_eq!(TypeId::of::<i32>(), TypeId::of::<i32>());
    assert_ne!(TypeId::of::<i32>(), TypeId::of::<u32>());
    assert_eq!(type_name::<u32>(), "u32");
    let sample = 1i64;
    assert_eq!(type_name_of_val(&sample), "i64");
    let unw = std::panic::catch_unwind(|| 99i32).unwrap();
    assert_eq!(unw, 99);
    let sa = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);
    assert_eq!(sa.port(), 8080);

    42
}
"#,
        42,
    );
}
