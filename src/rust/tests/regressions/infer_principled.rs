use super::*;

#[test]
fn infer_principled_positive_suite() {
    run_rust_both(
        r#"
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

// 1. ?Sized generic params and rejection of Sized-only generic inherent impls on unsized wrappers.
mod unsized_wrap {
    use std::marker::PhantomData;
    pub struct Holder<S, D>(pub S, pub PhantomData<D>);
    impl<S, D> Holder<S, D> {
        pub const fn new(src: S) -> Self {
            Holder(src, PhantomData)
        }
    }
    impl<'a, S, D> Holder<&'a S, &'a D> {
        pub const fn convert(self) -> &'a D {
            loop {}
        }
    }
    pub trait ConvertSlice<'a> {
        type Out: ?Sized;
        fn convert(self) -> &'a Self::Out;
    }
    impl<'a, S: ?Sized, D: ?Sized> ConvertSlice<'a> for Holder<&'a S, &'a D> {
        type Out = D;
        fn convert(self) -> &'a D {
            unsafe { core::mem::transmute_copy::<&'a S, &'a D>(&self.0) }
        }
    }
    pub trait ConvertMutSlice<'a> {
        type Out: ?Sized;
        fn convert_mut(self) -> &'a mut Self::Out;
    }
    impl<'a, S: ?Sized, D: ?Sized> ConvertMutSlice<'a> for Holder<&'a mut S, &'a mut D> {
        type Out = D;
        fn convert_mut(self) -> &'a mut D {
            unsafe { core::mem::transmute_copy::<&'a mut S, &'a mut D>(&self.0) }
        }
    }
}

// 2. Local `use` trait-scope isolation and ABA cache invalidation across sibling functions.
fn sibling_mut(s: &mut [u16]) -> usize {
    let e: &mut _ = s;
    use unsized_wrap::ConvertMutSlice as _;
    let h = unsized_wrap::Holder::new(e);
    let out: &mut [u16] = h.convert_mut();
    out.len()
}

fn sibling_ref(s: &[u16]) -> usize {
    let e: &_ = s;
    if false {
        loop {}
    } else {
        use unsized_wrap::ConvertSlice;
        let h = unsized_wrap::Holder::new(e);
        let out: &[u16] = h.convert();
        out.len()
    }
}

// 3. Out-of-scope trait must not shadow an in-scope trait method with the same name.
mod shadow_ctx {
    pub trait OutOfScopeCtx {
        fn wrap_ctx(self, _msg: &str) -> Self;
    }
    impl<T> OutOfScopeCtx for T {
        fn wrap_ctx(self, _msg: &str) -> Self {
            self
        }
    }
}

struct AppErr;
struct RawErr;
trait InScopeCtx<T> {
    fn wrap_ctx(self, msg: &str) -> Result<T, AppErr>;
}
impl<T, E> InScopeCtx<T> for Result<T, E> {
    fn wrap_ctx(self, _msg: &str) -> Result<T, AppErr> {
        match self {
            Ok(v) => Ok(v),
            Err(_) => Err(AppErr),
        }
    }
}

fn test_in_scope_ctx(xs: &[&str]) -> Result<Vec<i32>, AppErr> {
    xs.iter()
        .map(|s| s.parse::<i32>())
        .collect::<Result<Vec<_>, _>>()
        .wrap_ctx("bad int")
}

// 4. Unique-trait multi-impl resolution on IntVar (`Ord::max`) + core::str/slice inference.
struct Table<K, V>(Vec<V>, PhantomData<K>);
impl<K, V: Clone> Table<K, V> {
    fn with_default(v: V) -> Self {
        Table(vec![v; 4], PhantomData)
    }
}
impl<V> std::ops::Index<usize> for Table<usize, V> {
    type Output = V;
    fn index(&self, i: usize) -> &V {
        &self.0[i]
    }
}
impl<V> std::ops::IndexMut<usize> for Table<usize, V> {
    fn index_mut(&mut self, i: usize) -> &mut V {
        &mut self.0[i]
    }
}

fn test_intvar_ord_and_str_slice() -> Result<usize, AppErr> {
    let mut counts = Table::with_default(0);
    counts[0] = 3;
    let m = counts[0].max(2);
    let parsed: usize = "10".parse().wrap_ctx("parse")?;
    let trimmed = ["-a-", "-b-"]
        .iter()
        .find_map(|p| "-b-ok".strip_prefix(*p))
        .unwrap_or("x");
    let data = [1i32, 3, 5, 7];
    let idx = data.partition_point(|x| *x < 5);
    let mut sum = 0i32;
    for chunk in data.chunks_exact(2) {
        sum += chunk[0] + chunk[1];
    }
    Ok(m + parsed + trimmed.len() + idx + sum as usize)
}

// 5. Self::Assoc disambiguation via subst.self_trait_id.
trait FirstAssoc {
    type Inner;
}
trait SecondAssoc {
    type Inner;
    fn from_inner(v: Self::Inner) -> Self;
}
struct PtrWrap(*const i32);
impl FirstAssoc for PtrWrap {
    type Inner = i32;
}
impl SecondAssoc for PtrWrap {
    type Inner = *const i32;
    fn from_inner(v: *const i32) -> Self {
        PtrWrap(v)
    }
}
fn test_assoc_disambig(x: &i32) -> i32 {
    let f: fn(*const i32) -> PtrWrap = PtrWrap::from_inner;
    let w = f(x as *const i32);
    unsafe { *w.0 }
}

// 6. dyn Trait method lookup does not collapse Option<Arc<dyn Trait>> to sole concrete impl.
trait Resolver {
    fn resolve(&self, x: i32) -> Option<i32>;
}
struct OnlyResolver;
impl Resolver for OnlyResolver {
    fn resolve(&self, x: i32) -> Option<i32> {
        Some(x + 1)
    }
}
trait Provider {
    fn resolver(&self) -> Option<Arc<dyn Resolver>>;
}
struct Lang(Option<Arc<dyn Provider>>);
impl Lang {
    fn provider(&self) -> Option<Arc<dyn Provider>> {
        self.0.clone()
    }
}
fn test_dyn_trait_method(lang: &Lang) -> i32 {
    let Some(res) = lang.provider().and_then(|p| p.resolver()) else {
        return 7;
    };
    res.resolve(1).unwrap_or(0)
}

// 7. Generic type alias RHS args vs expression-position generic defaults + QualifiedPath calls.
struct TagA;
struct TagB;
struct Tagged<M, E>(i32, PhantomData<(M, E)>);
impl<M, E> Tagged<M, E> {
    fn zero() -> Self {
        Tagged(0, PhantomData)
    }
}
type FixedTagged<E = TagA> = Tagged<TagA, E>;
fn consume_tag_b(_: &Tagged<TagA, TagB>) -> i32 {
    1
}

struct Fallback;
struct ItemVal(i32);
struct BoxedList<T = Fallback>(Vec<T>);
impl<T> BoxedList<T> {
    fn from_vec(v: Vec<T>) -> Self {
        BoxedList(v)
    }
}
trait ConvertRet<R> {
    fn into_ret(val: R) -> i32;
}
struct Marker;
impl ConvertRet<BoxedList<ItemVal>> for Marker {
    fn into_ret(val: BoxedList<ItemVal>) -> i32 {
        val.0.len() as i32
    }
}
fn run_cb<F: FnOnce()>(f: F) {
    f();
}
fn test_alias_defaults_and_qpath() -> i32 {
    let t = FixedTagged::zero();
    let a = consume_tag_b(&t);
    let r = {
        let mut items = vec![];
        run_cb(|| {
            items.push(ItemVal(1));
        });
        BoxedList::from_vec(items)
    };
    a + <Marker as ConvertRet<BoxedList<ItemVal>>>::into_ret(r)
}

// 8. Smart-pointer unsizing coercion to dyn FnOnce propagates closure param types.
struct Sender<T>(PhantomData<T>);
struct Receiver<T>(PhantomData<T>);
impl<T> Sender<T> {
    fn send(&self, _v: T) {}
}
fn make_chan<T>() -> (Sender<T>, Receiver<T>) {
    (Sender(PhantomData), Receiver(PhantomData))
}
fn test_box_dyn_fn_unsize() -> i32 {
    let mut handlers: HashMap<i32, Box<dyn FnOnce(i32)>> = HashMap::new();
    let (tx, _rx) = make_chan();
    let _: Option<()> = Some(&mut handlers).map(|h| {
        h.insert(
            1,
            Box::new(move |val| {
                tx.send(val);
            }),
        );
    });
    handlers.len() as i32
}

// 9. Try (?) error inference for unconstrained vars vs assoc-type constrained error vars,
//    plus explicit-return closure isolation with multiple From impls, plus Parser::take().map().
trait Stream {
    type Token;
    type Slice;
}
impl<'a> Stream for &'a [u8] {
    type Token = u8;
    type Slice = &'a [u8];
}
struct WrapInput<I>(I, i32);
impl<'a> Stream for WrapInput<&'a [u8]> {
    type Token = u8;
    type Slice = &'a [u8];
}
trait MyParser<I, O, E> {
    fn parse_next(&mut self, input: &mut I) -> Result<O, E>;
    fn take(self) -> TakeP<Self, I, O, E>
    where
        Self: Sized,
        I: Stream,
    {
        TakeP(self, PhantomData)
    }
    fn map<G, O2>(self, f: G) -> MapP<Self, G, I, O, O2, E>
    where
        Self: Sized,
        G: FnMut(O) -> O2,
    {
        MapP(self, f, PhantomData)
    }
}
impl<I, O, E, F: FnMut(&mut I) -> Result<O, E>> MyParser<I, O, E> for F {
    fn parse_next(&mut self, input: &mut I) -> Result<O, E> {
        self(input)
    }
}
struct TakeP<F, I, O, E>(F, PhantomData<(I, O, E)>);
impl<I: Stream, O, E, F: MyParser<I, O, E>> MyParser<I, <I as Stream>::Slice, E>
    for TakeP<F, I, O, E>
{
    fn parse_next(&mut self, _input: &mut I) -> Result<<I as Stream>::Slice, E> {
        loop {}
    }
}
struct MapP<F, G, I, O, O2, E>(F, G, PhantomData<(I, O, O2, E)>);
impl<I, O, O2, E, F: MyParser<I, O, E>, G: FnMut(O) -> O2> MyParser<I, O2, E>
    for MapP<F, G, I, O, O2, E>
{
    fn parse_next(&mut self, _input: &mut I) -> Result<O2, E> {
        loop {}
    }
}
impl<I, O1, O2, E, P1: MyParser<I, O1, E>, P2: MyParser<I, O2, E>> MyParser<I, (O1, O2), E>
    for (P1, P2)
{
    fn parse_next(&mut self, input: &mut I) -> Result<(O1, O2), E> {
        let a = self.0.parse_next(input)?;
        let b = self.1.parse_next(input)?;
        Ok((a, b))
    }
}
fn any_tok<I: Stream, E>(_i: &mut I) -> Result<I::Token, E> {
    loop {}
}
fn peek_p<I, O, E, P: MyParser<I, O, E>>(mut p: P) -> impl MyParser<I, O, E> {
    move |i: &mut I| p.parse_next(i)
}
fn trace_p<I, O, E, P: MyParser<I, O, E>>(_n: &str, p: P) -> impl MyParser<I, O, E> {
    p
}
fn ok_unit<I, E>(_i: &mut I) -> Result<(), E> {
    Ok(())
}
fn test_dispatch_and_take(i: &mut WrapInput<&[u8]>) -> Result<(), i32> {
    if false {
        let _ = trace_p::<_, (), i32, _>("d", move |i: &mut _| {
            let tok = peek_p(any_tok::<WrapInput<&[u8]>, i32>).parse_next(i)?;
            match tok {
                b'a' => ok_unit.parse_next(i),
                _ => ok_unit.parse_next(i),
            }
        })
        .parse_next(i)?;
        let _ = (peek_p(any_tok::<_, i32>), any_tok)
            .take()
            .map(|b: &[u8]| b.len())
            .parse_next(i)?;
    }
    Ok(())
}

// 10. Explicit-return closure does not inherit outer try_err_hint (multiple From impls).
struct SubErr;
struct MainErr;
struct AltErr;
impl From<SubErr> for MainErr {
    fn from(_: SubErr) -> Self {
        MainErr
    }
}
impl From<SubErr> for AltErr {
    fn from(_: SubErr) -> Self {
        AltErr
    }
}
fn test_explicit_ret_closure_into(xs: &[usize]) -> Result<usize, MainErr> {
    let total = xs.iter().try_fold(0usize, |acc, &x| -> Result<usize, MainErr> {
        acc.checked_add(x).ok_or_else(|| SubErr.into())
    })?;
    Ok(total)
}

// 11. Generic assoc fn and enum variant fn items seeded from try_err_hint / ret_ty::Err.
struct CustomErr<T>(T);
impl<T> CustomErr<T> {
    fn custom<E: Into<T>>(e: E) -> Self {
        CustomErr(e.into())
    }
}
enum SendErr<B> {
    Closed(i32),
    Full(B),
}
fn test_err_fn_items<B>(a: Result<(), SubErr>, b: Result<(), i32>) -> Result<i32, i32> {
    let f1 = |r: Result<(), SubErr>| -> Result<(), CustomErr<MainErr>> {
        r.map_err(CustomErr::custom)?;
        Ok(())
    };
    let f2 = |r: Result<(), i32>| -> Result<(), SendErr<B>> {
        r.map_err(SendErr::Closed)?;
        Ok(())
    };
    let _ = f1(a);
    let _ = f2(b);
    Ok(1)
}

// 12. Assoc-type constrained Try (?) error preserves From conversion.
struct LowErr;
struct HighErr;
impl From<LowErr> for HighErr {
    fn from(_: LowErr) -> Self {
        HighErr
    }
}
#[derive(Clone, Copy)]
struct Ctx;
trait Decode<C, S: ?Sized = [u8]>: Sized {
    type Error;
    fn decode(s: &S, c: C) -> Result<Self, Self::Error>;
}
impl Decode<Ctx, [u8]> for u32 {
    type Error = LowErr;
    fn decode(_s: &[u8], _c: Ctx) -> Result<Self, Self::Error> {
        Ok(5)
    }
}
trait Reader<C: Copy, E: From<LowErr>> {
    fn read_val<N: Decode<C, Self, Error = E>>(&self, c: C) -> Result<N, E>;
}
impl<C: Copy, E: From<LowErr>> Reader<C, E> for [u8] {
    fn read_val<N: Decode<C, Self, Error = E>>(&self, c: C) -> Result<N, E> {
        N::decode(self, c)
    }
}
fn test_assoc_err_try(buf: &[u8]) -> Result<u32, HighErr> {
    let v: u32 = buf.read_val(Ctx)?;
    Ok(v)
}

// 13. Strict trait scope edge cases: child-module `use super::*` inherits private `use Trait as _`,
//     by-value `Iterator::eq` beats `&self` `PartialEq::eq`, `RefCell<dyn Trait>::borrow_mut`,
//     `f32::is_normal`/`to_radians`/`to_degrees`/`total_cmp`, and `NonZeroU32` `LowerHex`.
mod glob_anon_parent {
    mod inner {
        pub trait TagExt {
            fn tag_val(&self) -> i32;
        }
        impl TagExt for i32 {
            fn tag_val(&self) -> i32 {
                *self + 10
            }
        }
    }
    use inner::TagExt as _;
    pub mod child {
        use super::*;
        pub fn run(x: i32) -> i32 {
            x.tag_val()
        }
    }
}

trait DynHandler {
    fn bump(&mut self) -> i32;
}
struct Counter(i32);
impl DynHandler for Counter {
    fn bump(&mut self) -> i32 {
        self.0 += 1;
        self.0
    }
}

fn test_strict_scope_and_std_methods() -> i32 {
    let a = glob_anon_parent::child::run(5);
    let rc: std::rc::Rc<std::cell::RefCell<dyn DynHandler>> =
        std::rc::Rc::new(std::cell::RefCell::new(Counter(2)));
    let b = rc.borrow_mut().bump();
    let f = 180.0f32;
    let c = if f.is_normal() && f.to_radians().to_degrees() > 179.0 {
        1
    } else {
        0
    };
    let h = &1.0f32;
    let d = if h.total_cmp(&2.0f32) == std::cmp::Ordering::Less {
        1
    } else {
        0
    };
    let nz = std::num::NonZeroU32::new(26).unwrap();
    let hex = format!("{:x}", nz);
    let e = if hex == "1a" { 1 } else { 0 };
    let eq_ok = if [1i32, 2].into_iter().eq([1i32, 2].into_iter()) {
        1
    } else {
        0
    };
    a + b + c + d + e + eq_ok
}

fn main() -> std::process::ExitCode { (status() as u8).into() }
fn status() -> i32 {
    let mut arr = [1u16, 2u16, 3u16];
    let a = sibling_mut(&mut arr);
    let b = sibling_ref(&arr);
    let c = test_in_scope_ctx(&["4", "5"]).map(|v| v.len()).unwrap_or(0);
    let d = test_intvar_ord_and_str_slice().unwrap_or(0);
    let x = 9i32;
    let e = test_assoc_disambig(&x);
    let f = test_dyn_trait_method(&Lang(None));
    let g = test_alias_defaults_and_qpath();
    let h = test_box_dyn_fn_unsize();
    let mut wi = WrapInput(&b"a"[..], 0);
    let _ = test_dispatch_and_take(&mut wi);
    let i = test_explicit_ret_closure_into(&[2, 3]).unwrap_or(0);
    let j = test_err_fn_items::<u8>(Ok(()), Ok(())).unwrap_or(0);
    let k = test_assoc_err_try(&[0u8; 4]).unwrap_or(0) as i32;
    let l = test_strict_scope_and_std_methods();
    (a + b + c + d + i) as i32 + e + f + g + h + j + k + l
}
"#,
        3 + 3 + 2 + (3 + 10 + 2 + 2 + 16) + 5 + 9 + 7 + 2 + 1 + 1 + 5 + (15 + 3 + 1 + 1 + 1 + 1),
    );
}

#[test]
fn infer_principled_must_not_compile_suite() {
    // 1. Out-of-scope trait method must not be resolved.
    expect_compile_err(
        r#"
mod hidden {
    pub trait Secret {
        fn secret_op(&self) -> i32;
    }
    impl Secret for i32 {
        fn secret_op(&self) -> i32 { *self + 1 }
    }
}
fn main() {
    let x = 1i32;
    let _ = x.secret_op();
}
"#,
        "no method named `secret_op`",
    );

    // 2. Local `use Trait` in one function must not leak into a sibling function.
    expect_compile_err(
        r#"
mod m {
    pub trait LocalOnly {
        fn local_ping(&self) -> i32;
    }
    impl LocalOnly for i32 {
        fn local_ping(&self) -> i32 { 1 }
    }
}
fn f1(x: i32) -> i32 {
    use m::LocalOnly;
    x.local_ping()
}
fn f2(x: i32) -> i32 {
    x.local_ping()
}
fn main() { let _ = f1(1) + f2(2); }
"#,
        "no method named `local_ping`",
    );

    // 3. Ambiguous `.into()` without expected type must fail to compile.
    expect_compile_err(
        r#"
struct Src;
struct DstA;
struct DstB;
impl From<Src> for DstA { fn from(_: Src) -> Self { DstA } }
impl From<Src> for DstB { fn from(_: Src) -> Self { DstB } }
fn main() {
    let _x = Src.into();
}
"#,
        match crate::rust::next() {
            true => "type annotations needed",
            false => "no method named `into`",
        },
    );

    // 4. `Try` (?) without a matching `From<InnerErr> for OuterErr` must fail to compile.
    expect_compile_err(
        r#"
struct ErrA;
struct ErrB;
fn inner() -> Result<i32, ErrA> { Ok(1) }
fn outer() -> Result<i32, ErrB> {
    let v = inner()?;
    Ok(v)
}
fn main() { let _ = outer(); }
"#,
        "error:",
    );

    // 5. Type mismatch between `Option<Arc<dyn Trait>>` and concrete implementor must fail.
    expect_compile_err(
        r#"
use std::sync::Arc;
trait Foo { fn ping(&self) -> i32; }
struct ConcreteFoo;
impl Foo for ConcreteFoo { fn ping(&self) -> i32 { 1 } }
fn get_dyn() -> Option<Arc<dyn Foo>> { None }
fn main() {
    let _x: Option<ConcreteFoo> = get_dyn();
}
"#,
        "mismatched types",
    );

    // 6. Sized-only inherent impl on generic wrapper must not satisfy unsized receiver.
    expect_compile_err(
        r#"
use std::marker::PhantomData;
struct Boxed<S, D>(S, PhantomData<D>);
impl<S, D> Boxed<S, D> {
    fn new(s: S) -> Self { Boxed(s, PhantomData) }
}
impl<'a, S, D> Boxed<&'a S, &'a D> {
    fn sized_only(self) -> &'a D { loop {} }
}
fn f(s: &[u16]) -> &[u16] {
    let b = Boxed::new(s);
    b.sized_only()
}
fn main() { let _ = f(&[1]); }
"#,
        "error:",
    );
}
