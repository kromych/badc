# Rust Frontend: `rustc` UI Test Suite Progress & Roadmap

This document tracks `badc`'s standalone Rust frontend (`--features rust`) against `rust-lang/rust`'s official `tests/ui` `//@ run-pass` test suite and records progress in topological implementation order.

## Methodology

- **Corpus**: `rust-lang/rust` `tests/ui` (20,947 `.rs` files excluding `auxiliary/`; 3,804 `//@ run-pass`; 2,601 stable single-file `run-pass` excluding `#![feature]`, `aux-build`, `revisions`, `asm!`, `extern crate`, `--test`, and platform-incompatible tests; 2,579 containing `fn main`).
- **Slices**:
  - **Tier 0 (Pure Core Language)**: No `std::` paths, no `Box`/`Vec`/`String`/alloc types, no `println!`/`vec!`/`format!`/`dbg!`/`thread_local!`, no `async`, no special `compile-flags` (1,202 tests with `fn main`; 1,184 excluding 18 `abi/*` tests linking `rust_test_helpers.c`).
  - **Tier 1 (+ `std::*` core-equivalent)**: Tier 0 plus tests using core-equivalent `std::` modules (`mem`, `ptr`, `cmp`, `ops`, `fmt`, `marker`, `slice`, `str`, `iter`, `num`, `convert`, `hint`, `default`, `clone`, `option`, `result`, `array`, `char`, `cell`, primitives) (1,384 tests).
  - **All Stable Single-File `run-pass`**: All 2,579 stable single-file tests including `Box`/`Vec`/`String`/`std::*`.
  - **`-O --verify-ssa` Verification**: Every test that compiles, links, and executes cleanly at `-O0` is re-compiled with `-O --verify-ssa` and re-executed.
- **Host**: macOS `aarch64` (`badc` release binary with `--features full,rust`).

## Scoreboard History

| Milestone | Tier 0 (`-O0`) | Tier 1 (`-O0`) | All Stable (`-O0`) | `-O --verify-ssa` (of passing) | Panics | Tier 0 Runtime Fails |
| --- | --- | --- | --- | --- | ---: | ---: |
| **Baseline** (2026-12-09) | 738 / 1,202 (61.4%) | 775 / 1,384 (56.0%) | 974 / 2,579 (37.8%) | 973 / 974 (99.9%) | 2 | 33 |
| **After Phase 0** (2026-12-09) | 757 / 1,202 (63.0%) | 793 / 1,384 (57.3%) | 995 / 2,579 (38.6%) | 995 / 995 (100.0%) | 0 | 14 (8 Drop, 4 hygiene, 2 env) |
| **After Phase 1** (2026-12-09) | 771 / 1,202 (64.1%) | 838 / 1,384 (60.5%) | 1,064 / 2,579 (41.3%) | 1,064 / 1,064 (100.0%) | 0 | 15 (9 Drop, 4 hygiene, 2 env) |
| **After Phase 2** (2026-12-09) | 824 / 1,202 (68.6%) | 891 / 1,384 (64.4%) | 1,127 / 2,579 (43.7%) | 1,127 / 1,127 (100.0%) | 0 | 17 (10 Drop, 5 hygiene, 2 env) |
| **After Phase 3** (2026-12-09) | 865 / 1,202 (72.0%) | 937 / 1,384 (67.7%) | 1,179 / 2,579 (45.7%) | 1,179 / 1,179 (100.0%) | 0 | 17 (10 Drop, 5 hygiene, 2 env) |
| **After Phase 4** (2026-12-09) | 912 / 1,202 (75.9%) | 990 / 1,384 (71.5%) | 1,237 / 2,579 (48.0%) | 1,237 / 1,237 (100.0%) | 0 | 18 (11 Drop, 5 hygiene, 2 env) |
| **After Phase 5** (2026-12-09) | 942 / 1,202 (78.4%) | 1,022 / 1,384 (73.8%) | 1,272 / 2,579 (49.3%) | 1,272 / 1,272 (100.0%) | 0 | 13 (11 Drop, 2 env) |
| **After Phase 6** (2026-12-09) | 953 / 1,202 (79.3%) | 1,034 / 1,384 (74.7%) | 1,296 / 2,579 (50.3%) | 1,296 / 1,296 (100.0%) | 0 | 2 (2 env; 0 Drop!) |
| **After Phase 7** (2026-12-10) | 962 / 1,202 (80.0%) | 1,052 / 1,384 (76.0%) | 1,585 / 2,579 (61.5%) | 1,585 / 1,585 (100.0%) | 0 | 2 (2 env; 0 non-env!) |
| **After Phase 8** (2026-12-10) | 988 / 1,202 (82.2%) | 1,085 / 1,384 (78.4%) | 1,689 / 2,579 (65.5%) | 1,689 / 1,689 (100.0%) | 0 | 2 (2 env; 0 non-env!) |
| **After Phase 9** (2026-12-10) | 995 / 1,202 (82.8%) | 1,102 / 1,384 (79.6%) | 1,769 / 2,579 (68.6%) | 1,769 / 1,769 (100.0%) | 0 | 2 (2 env; 0 non-env!) |
| **After Phase 10** (2026-12-10) | 1,033 / 1,202 (85.9%) | 1,149 / 1,384 (83.0%) | 1,885 / 2,579 (73.1%) | 1,885 / 1,885 (100.0%) | 0 | 2 (2 env; 0 non-env!) |
| **After Phase 11** (2026-12-10) | 1,039 / 1,202 (86.4%) | 1,157 / 1,384 (83.6%) | 1,901 / 2,579 (73.7%) | 1,901 / 1,901 (100.0%) | 0 | 2 (2 env; 0 non-env!) |

## Baseline Failure Breakdown (Tier 0 Pure Core Language)

| Category | Count | Share | Notes |
| --- | ---: | ---: | --- |
| `PASS` | 738 | 61.4% | Compiled, linked, executed with exit 0 |
| `SEMA_CONST_EVAL` | 70 | 5.8% | Structural const patterns (14), `const fn`/primitive const methods (17+), statics/unions/inline const |
| `SEMA_TYPE_INFERENCE` | 55 | 4.6% | Closure params (17), `_` placeholders (15), uninit `let` (6), generic enum variants (6), generic/const params (10) |
| `SEMA_NAME_RES_ASSOC` | 47 | 3.9% | Associated types/GATs, `drop`, `PhantomData`, supertrait paths |
| `PARSE_MACRO` | 45 | 3.7% | Let-chains / `if let` guards (6), destructuring assignment, inline `const {}`, macro edge cases |
| `LANG_TRAIT_OBJ_IMPL_TRAIT` | 43 | 3.6% | `dyn Trait` currently parsed as `ImplTrait` (blocks `&dyn Trait` fat pointers / vtables) |
| `SEMA_METHOD_RES` | 40 | 3.3% | Default trait method bound subst, `usize::cmp`, trait/inherent dispatch |
| `SEMA_INT_LITERAL_INFER` | 29 | 2.4% | Eager `i32` defaulting before unifying with expected `isize`/`usize`/`u8` etc. |
| `LINK_UNDEF_SYMBOL` | 18 | 1.5% | `abi/*` tests that compiled cleanly but require `rust_test_helpers.c` |
| `SEMA_REF_COERCION_DEREF` | 15 | 1.2% | Unsizing (`[T; N]` -> `[T]`), auto-ref/deref coercions |
| `RUNTIME_OTHER` | 14 | 1.2% | Miscompiles (large tuple ABI, or-pat guard, byte-slice pat, method order, repr PartialOrd, CTFE `&mut`) |
| `SEMA_TYPE_MISMATCH_OTHER` | 12 | 1.0% | Integer overflow/sign/coercion mismatches |
| `LANG_RANGE_VALUES` | 9 | 0.7% | First-class `Range` values outside `for`/slicing |
| `CLI_MODULE_PATH` | 8 | 0.7% | Non-`mod.rs` submodule paths (`non_modrs_mods`) |
| `RUNTIME_DROP` | 8 | 0.7% | Missing automatic `Drop::drop` glue |
| `STD_ALLOC_METHOD` | 8 | 0.7% | `&str::to_string` etc. |
| `LANG_BUILTIN_MACRO` | 6 | 0.5% | `core::mem::offset_of!` (5), core macros |
| `SEMA_PATTERNS` | 5 | 0.4% | Slice patterns on unsized `[T]` |
| `RUNTIME_HYGIENE` | 4 | 0.3% | Macro variable/label hygiene |
| `RUNTIME_REF_PAT` | 4 | 0.3% | `ref` / `ref mut` pattern bindings copying instead of borrowing in place |
| `RUNTIME_HARNESS_ENV` | 2 | 0.2% | Compiletest env assumptions (`env-macro/*`) |
| `RUNTIME_MAIN_RET` | 1 | 0.1% | `fn main() -> Result<...>` (`Termination`) ABI |

---

## Topological Implementation Plan

Phases are ordered so foundational correctness, module resolution, and type inference land before dependent features (`const` eval, `dyn Trait`, `Drop`, and minimal `alloc`/`std`).

### Phase 0: Correctness & Stability Foundation
- [x] **0.1 Compiler panics (2)**:
  - `imports/import-glob-crate.rs`: empty glob path `pub use *;` underflow in `src/rust/sema/mod.rs`
  - `macros/assert-format-lazy.rs`: diverging expr inside `assert!` format args -> `SsaBuilder: close called with no active block`
- [x] **0.2 `-O --verify-ssa` optimizer miscompile (1)**:
  - `macros/macro-pat-pattern-followed-by-or.rs` (`FragSpec::PatParam` before `|` + `PatKind::Or` binding type consistency check)
- [x] **0.3 `-O0` runtime miscompiles**:
  - Large aggregate/tuple by-value passing (`recompute_tuple_layouts` in `resolve_type_layouts`)
  - `ref` / `ref mut` pattern bindings borrowing place address in `match` & `let`, plus unsized fat-pointer `ref` bindings
  - Or-pattern + guard backtracking (`expand_or_pats` when arm has guard)
  - Array-ref to slice-ref unsizing cast (`&[T; N] as &[T]`) in `eval_cast`
  - Method resolution order (probe inherent + trait per auto-deref step) & `where` bound checking in non-blanket trait impl matching
  - `#[derive(PartialOrd)]` on explicit `#[repr(u64/i64)]` discriminants, FP NaN partial ordering, structural tuple/array/struct/enum `<`/`<=`/`>`/`>=`, and user `PartialEq`/`PartialOrd` dispatch
  - CTFE `&mut` place mutation, writable `.data` for `&mut` in `static mut`, and immutable `.rodata` blob deduplication
  - `fn main() -> Result<...>` `OutPtr`/`Indirect`/`Regs` return ABI + `Ok`/`Err` exit status in `emit_entry_wrapper`

### Phase 1: Module Resolution & Core/Std Namespace Polish
- [x] Non-`mod.rs` submodule discovery & inline `#[path = "..."]` directory resolution (`non_modrs_mods/*`, `modules/mod_dir_*`)
- [x] `std::` -> `core::` namespace alias for core-equivalent paths in `resolve_module_path`
- [x] Missing core library items & macros: `core::cmp` (`Ordering`, `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `min`, `max`, primitive `.cmp`/`.partial_cmp`), `core::mem` (`drop`, `forget`, `swap`, `replace`, `take`, `transmute`, `transmute_copy`, `zeroed`, `size_of_val`, `align_of_val`, `needs_drop`, `ManuallyDrop`, `MaybeUninit`, `offset_of!`), `core::ptr` (`NonNull`, `read`, `write`, `copy*`, `write_bytes`, `eq`, `from_ref`/`from_mut`), `core::cell` (`UnsafeCell`, `Cell`, `RefCell`, `Ref`, `RefMut`), `core::pin::Pin`, `core::marker::PhantomPinned`, `core::num` (`Wrapping`, `Saturating`, `NonZero*`), `core::sync::atomic::*`, `core::ops` (`Drop`, `Deref*`, `Index*`, `Range*`, `Bound`, `ControlFlow`), `core::hint`, `Default` impls, `include_bytes!`, and prelude `drop`/cmp/`Drop` re-exports

### Phase 2: Type Inference, Literal Unification & Coercions
- [x] Forward literal & local type inference across bindings, binary/shift ops, `match`/`if` return context, `assert_eq!`, struct literals, tuple fields, and `hint_env` match/let bindings (`SEMA_INT_LITERAL_INFER` 37 -> 13 Tier 0)
- [x] Explicit & partial `_` type placeholders (`let x: _`, `[_; N]`, `as *const _`, `transmute::<_, U>`, const casts `b"" as _`, closure param `_`)
- [x] Closure parameter type inference from call sites, fn-pointer assignments, `match`/`if` fn-item branches, body usage, and `&|x| ...` under `Fn` bounds (Tier 0 closure param errors 15 -> 4)
- [x] Uninitialized `let x; ... x = v;` deferred type inference with untyped-literal fallback and match-guard binding tracking
- [x] Generic array element inference (`&[1, 2]` -> `&[u8; N]`), `Option::as_ref`/`as_mut`, `Result::as_ref`/`as_mut`, and fat-pointer `&ref` deref pattern codegen
- [x] Reference auto-deref in numeric binary/compound-assign ops, `&&T -> &T` / `&[T; N] -> *const [T]` coercions, and non-forced hint checking on unannotated `let` bindings

### Phase 3: Const Evaluation & Structural-Eq Patterns
- [x] Structural-equality aggregate constants (arrays, typed slices, byte slices/arrays, tuples, structs, enums, ZSTs, references, and trait associated const refs) in `match` patterns (`const_bytes_to_pat` + RFC 2005 ref-depth matching + thin-array `emit_str_lit_eq`)
- [x] Standalone generic `const fn` calls, generic tuple/named struct & enum constructors in const, `&str::as_bytes`/`.len`/`.is_empty`, slice/array `.len`/`.is_empty`, and integer const methods (`wrapping_*`, `saturating_*`, `rotate_*`, `count_ones`/`zeros`, `leading`/`trailing_zeros`, `swap_bytes`, `reverse_bits`, `to/from_le/be_bytes`, `abs`, `pow`)
- [x] Static-to-static value reads (`static_vals` with 2-pass retry), forward/earlier enum discriminant refs, `union` literals & field reads in const, const `match` with half-open ranges, const byte-string indexing, local `const` scopes visible to type/array-length const eval, and inline `const { ... }` / `&const { ... }` block expressions (`SEMA_CONST_EVAL` 70 -> 32 Tier 0)

### Phase 4: Trait Objects (`dyn Trait` + Vtables) & Trait Method Dispatch
- [x] Separate `TypeExprKind::DynTrait` (with generic args, associated type bindings, and `Fn`/`FnMut`/`FnOnce` bounds) from `ImplTrait` in AST, parser, types (`TypeKind::DynTrait`), and sema (`LANG_TRAIT_OBJ_IMPL_TRAIT` 45 -> 12 Tier 0)
- [x] Fat-pointer representation `(data_ptr, vtable_ptr)` (16 bytes) for `&dyn Trait` / `&mut dyn Trait` / `*const dyn Trait` / `*mut dyn Trait` plus runtime `size_of_val` / `align_of_val` from vtable header
- [x] Per-`(ConcreteType, DynTrait)` static vtable emission (`HirVtable` + `HirReloc::Vtable`), unsizing coercions (`&T`/`&mut T`/`*const T`/static -> `&dyn Trait`), single-inheritance prefix upcasting (`&dyn Sub -> &dyn Super`), dynamic method calls (`HirExprKind::DynMethodCall`), UFCS `Trait::method(obj)`, `impl dyn Trait`, and callable `&dyn Fn(...)`
- [x] Default trait method generic-argument substitution (`bind_trait_impl_type_args`), trait-bound generic argument unification (`propagate_trait_bound_args`), untyped integer literal trait-method/trait-bound inference, and static trait method `Self` inference from expected return type (`traits/` 51 -> 79)

### Phase 5: First-Class Language Features
- [x] First-class `Range` / `RangeInclusive` / `RangeFrom` / `RangeTo` / `RangeToInclusive` / `RangeFull` values in expressions & consts, `Range*` methods (`.contains`, `.is_empty`, `.start`, `.end`), `for x in range_val` / `start..`, slicing `&arr[range_val]`, and lexer fix for float ranges (`0.5..2.5`)
- [x] Destructuring assignment (`(a, b) = ...`, `(..) = ...`, `_ = ...`, `[a, .., b] = ...`, `Struct { a, .. } = ...`, `TupleStruct(a, .., b) = ...`, `Enum::V(...)` & generic type alias variants, uninitialized `let (mut a, mut b);` inference)
- [x] Let-chains & `if let` match guards (`if let P = e && ...`, `while let P = e && ...`, `x if let P = e => ...`)
- [x] Slice patterns on unsized `[T]` / `&[T]`, union destructuring patterns (`PatKind::Struct` + exhaustiveness + IRGen), float associated constants (`f32`/`f64::MIN`/`MAX`/`INFINITY`/`NAN`/etc.), legacy `...` range patterns, immediately-invoked closure inference, and `&fn(...)` auto-deref calls
- [x] Macro hygiene (per-expansion renaming of macro-defined labels, `let`/`for`/`match` bindings, and closure parameters in `macro_rules!`; all 5 Tier 0 hygiene failures & timeouts resolved)

### Phase 6: Destructors / `Drop` Glue
- [x] Per-type recursive `drop_in_place` glue synthesis (`src/rust/sema/drops.rs`) running `<T as Drop>::drop` before declaration-order field/tuple/array/enum-variant drops, aligned copy before dropping `#[repr(packed)]` fields, vtable word 0 `drop_fn` population, real `core::mem::needs_drop::<T>()`, `core::ptr::drop_in_place::<T>()`, `ManuallyDrop::drop`, `core::mem::forget`, and local `impl Trait for LocalStruct` registration
- [x] HIR drop elaborator with boolean drop flags (including per-field partial-move drop flags), reverse-order scope-exit drops across blocks, loops, `match` arms, early `return`/`break`/`continue`, reassignment overwrite drops, borrowed macro args (`println!`/`assert_eq!`/`panic!`), and RFC 66 temporary lifetime extension (`let x = &rvalue`, `let ref x = rvalue`, `for _ in &[rvalue]`) vs statement-end temporaries (`let _ = rvalue`)
- [x] Interior-mutability `static` placement (`UnsafeCell`/`Atomic*`/`Cell`/`RefCell`) in writable `.data` rather than `.rodata` (0 `RUNTIME_DROP` failures across the entire 2,579-test suite; `drop/` 8 -> 21)

### Phase 7: Minimal `alloc` / `std` Surface
- [x] `alloc::` crate alias + libc-backed `Box<T: ?Sized>` (including `Box<dyn Trait>`, `Box<dyn Fn>`, `Box<[T]>`, supertrait upcasting, `DerefMove`, `into_raw`/`from_raw`/`leak`), `Vec<T>` (`VecIntoIter`, `iter_mut`, `IntoIterator`, slicing, indexing, `for` loops), `vec!`, `String`, `format!`, `dbg!`, `addr_of!`/`addr_of_mut!`, `to_string()`/`to_owned()`/`to_vec()`/`into()`, `Rc<T>`, `Arc<T>`, and `std::prelude::*` re-exports (`All Stable` 1,296 -> 1,585, +289 tests; `drop/` 21 -> 33; `match/` 31 -> 34)
- [x] Structural value equality for `Vec`/`String`/`Box`/`Rc`/`Arc` with synthesized recursive `__rust_eq_ty_N` helpers for cyclic/recursive types, deep structural `.clone()` fallback for `#[derive(Clone)]` Drop types, user `Deref`/`DerefMut` dispatch & coercions, fixed-point layout convergence across all monomorphized generic aggregates, rvalue static promotion (`&(42,).0`, `&CONST_ARR[i]`), non-aliasing fresh-temp `ref mut` rvalue bindings, `let-else` & field-match drop tracking, and slice/pointer indexing treated as places in drop elaboration

### Phase 8: Remaining Core Language Surface (Non-Borrowck / Non-Lifetime)
- [x] Full `#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]` synthesis (`src/rust/sema/derive.rs`) for concrete, generic, and function-local structs & enums (including `#[default]` enum variants, C-like `#[repr(int)]` discriminant ordering, `DebugStruct`/`DebugTuple`/`DebugList`/`DebugSet`/`DebugMap`), plus primitive/std `PartialEq`/`Eq`/`PartialOrd`/`Ord`/`Clone`/`Default`/`Debug`/`Display`/`Hash` impls (`derives/` 12/29 -> 21/29)
- [x] Associated type projections (`F::Output` on closures/`FnPtr`/`dyn Fn`, GATs `Self::Assoc<N>`, `Deref::Target`, primitive `Output`, defaulted trait type args `Rhs = Self`), `impl Trait` across return/nested/argument/`let` positions (`impl Trait` errors 15 -> 3), typed `(mut)? self: Type` receivers, RFC 202 trait-method receiver order, and UFCS `&self` peeling
- [x] Overloaded `Index`/`IndexMut` dispatch, `Iterator` combinators (`map`, `filter`, `filter_map`, `enumerate`, `zip`, `take`, `skip`, `chain`, `rev`, `fuse`, `step_by`, `fold`, `for_each`, `count`, `last`, `nth`, `any`, `all`, `find`, `position`, `collect::<Vec<_>>`, `sum`, `product`, `cloned`, `copied`, `peekable`, `max`, `min`, `reduce`, `find_map`, `Range*` as `Iterator`/`DoubleEndedIterator`), `&str::parse`/`FromStr`, `slice` helpers (`chunks`, `swap`, `reverse`, `contains`, `starts_with`, `ends_with`, `copy_from_slice`, `fill`, `split_at`, `sort`, `sort_by`), and `core::hash`/`core::future`/`core::task`/`core::time::Duration`/`core::error::Error`
- [x] `async fn` / `async { ... }` / `async move { ... }` / `.await` lazy synchronous `Future` lowering, float range patterns, `\r\n` string/raw/byte/C-string normalization + `\u{...}` C-strings, named C-variadic parameter parsing, source-order struct literal evaluation, closure move-capture for consumed `Drop` vars + smart-pointer `Deref` closure calls, `fmod`/`fmodf` FP return-tag fix, `__vec_lit` nested `vec!` inference, and 140x macro-expansion speedup (`O(N^2) -> O(N)` in `macros.rs` & `Parser::sub_parser_slice`, plus merged scalar `Or`-pattern ranges)

### Phase 9: Expanded `alloc` / `std` Collections & Runtime Surface
- [x] Added `src/rust/sema/std_prelude.rs` + `core_prelude.rs` extensions: `collections::{HashMap, HashSet, BTreeMap, BTreeSet, VecDeque, BinaryHeap, LinkedList, TryReserveError}` (with `Entry` API & `Borrow<Q>` lookups), `borrow::{Borrow, BorrowMut, Cow}`, `cell::OnceCell`, `sync::{Mutex, RwLock, Once, OnceLock, Weak, Barrier, Condvar, mpsc}`, `io::{Read, Write, BufRead, Seek, Cursor, BufReader, BufWriter, Error, ErrorKind, Result, stdout, stderr, stdin, sink, empty, copy}`, `path::{Path, PathBuf}`, `fs::{File, OpenOptions, read, read_to_string, write, remove_file, create_dir, exists}`, `env::{args, args_os, var, var_os, set_var, remove_var, current_dir, temp_dir, vars, consts}` (with real `argc`/`argv` capture in `emit_main_wrapper`), `process::{Command, ExitStatus, Output, exit, abort, id}`, `thread::{LocalKey, JoinHandle, Builder, spawn, sleep, current}`, `panic::{AssertUnwindSafe, Location, catch_unwind}`, `any::{TypeId, Any, type_name, type_name_of_val}`, `ffi::{CStr, CString, OsStr, OsString}` (DST struct layout + `c"..."` as `&CStr`), `alloc::{Layout, GlobalAlloc, System}`, `net::*`, `char::*`, `cmp::Reverse`, `ops::{Bound, RangeBounds}`, `convert::identity`, and legacy primitive constant modules
- [x] Added built-in `thread_local!` (module-level & function-local, `const { ... }` init) and `module_path!()` macros, local `static` items in function bodies, unsized DST struct `is_unsized` + method dispatch, generic `Index<Idx>` & `<T as Trait<Args>>::method` trait-arg unification, unannotated generic trait assoc fn calls (`VecDeque::from([..])`), collection/channel constructor lookahead inference (`mpsc::channel()`, `HashMap::new()`, `Vec::with_capacity()`), and HIR reachability pruning in `irgen` (`match/` 36/36 = 100.0%, `All Stable` 1,689 -> 1,769, +80 tests; 100.0% `-O --verify-ssa`)

### Phase 10: Multi-Crate Compilation & Top 25 `crates.io` Crates
- [x] Multi-crate dependency resolution (`--extern`, `--extern-cfg`, `--extern-env`, `--crate-name`, cross-crate `#[macro_export]` + `$crate::` + `#[macro_use] extern crate` + `use crate::...` macro imports, `include!`/`include_str!`/`include_bytes!`/`env!`/`option_env!`, `build.rs` cfg/env execution, `proc_macro` stub module)
- [x] Compiled all **25 / 25 (100.0%)** top `crates.io` crates cleanly under BOTH `-O0` AND `-O --verify-ssa` (0 panics, 0 timeouts, 100.0% SSA verification), plus **13 / 13** end-to-end native `aarch64` execution smoke tests calling public crate APIs (`itoa`, `unicode-ident`, `cfg-if`, `bitflags`, `base64`, `memchr`, `hashbrown`, `indexmap`, `itertools`, `rand_chacha`, `regex-syntax`, `serde_json`, `syn+quote`) passing under BOTH `-O0` AND `-O --verify-ssa`
- [x] Critical compiler/codegen/runtime bugs uncovered and fixed via real crate execution: consuming `HirExprKind::Transmute` (fixing `Box<[u8]> -> Box<str>` double-free), exact `&str`/`&&str` ABI matching in `try_dispatch_cmp_trait`, unsized `str == str` / `[T] == [T]` normalization in `normalize_eq_operands`, non-moving `_ = place;` wildcard assignment, full 128-bit `BuiltinIntOp` lowering (`eval_builtin_int128`, fixing `foldhash` 128-bit `wrapping_mul` in `hashbrown`), prelude-before-parent generic type resolution, generic associated `const fn` on concrete structs (`TableLayout::new::<T>()`/`Layout::new::<T>()`), `match slice[i..] { [a, b, ..] => ... }` unsized slice scrutinees, `Equivalent<K>` ref-param probing, `DeserializeSeed` `require_self` disambiguation, and `TokenKind::RawStrLit` for `///` doc comments (`All Stable` 1,769 -> 1,885, +116 tests; `Tier 0` 82.8% -> 85.9%; `match/` 36/36 = 100.0%)

#### Top 25 `crates.io` Scoreboard (Release `badc`, macOS `aarch64`)

| # | Crate | Version | `-O0` | `-O --verify-ssa` | `-O0` Obj | Native Smoke |
| ---: | --- | --- | ---: | ---: | ---: | --- |
| 1 | `hashbrown` | 0.17.2 | PASS (0.28s) | PASS (0.36s) | 92 KB | PASS (`-O0` & `-O`) |
| 2 | `syn` | 3.0.10 | PASS (4.30s) | PASS (6.14s) | 1.7 MB | PASS (`syn+quote`) |
| 3 | `getrandom` | 0.4.4 | PASS (1.43s) | PASS (1.45s) | 47 KB | -- |
| 4 | `bitflags` | 2.13.2 | PASS (0.14s) | PASS (0.15s) | 7.0 KB | PASS (`-O0` & `-O`) |
| 5 | `rand_core` | 0.10.1 | PASS (0.13s) | PASS (0.14s) | 7.2 KB | via `rand_chacha` |
| 6 | `rand` | 0.10.5 | PASS (1.65s) | PASS (1.80s) | 200 KB | -- |
| 7 | `base64` | 0.23.1 | PASS (0.17s) | PASS (0.22s) | 99 KB | PASS (`-O0` & `-O`) |
| 8 | `libc` | 0.2.191 | PASS (1.17s) | PASS (1.19s) | 23 KB | -- |
| 9 | `quote` | 1.0.47 | PASS (0.43s) | PASS (0.73s) | 287 KB | PASS (`syn+quote`) |
| 10 | `proc-macro2` | 1.0.107 | PASS (0.27s) | PASS (0.51s) | 234 KB | via `syn+quote` |
| 11 | `windows-sys` | 0.101.0 | PASS (0.13s) | PASS (0.14s) | 12 KB | -- |
| 12 | `indexmap` | 2.14.2 | PASS (0.27s) | PASS (0.33s) | 63 KB | PASS (`-O0` & `-O`) |
| 13 | `thiserror-impl` | 2.0.21 | PASS (15.11s) | PASS (17.59s) | 2.4 MB | -- |
| 14 | `thiserror` | 2.0.21 | PASS (15.59s) | PASS (17.83s) | 2.4 MB | -- |
| 15 | `itertools` | 0.15.0 | PASS (0.32s) | PASS (0.35s) | 34 KB | PASS (`-O0` & `-O`) |
| 16 | `cfg-if` | 1.0.5 | PASS (0.13s) | PASS (0.14s) | 6.8 KB | PASS (`-O0` & `-O`) |
| 17 | `memchr` | 2.8.4 | PASS (0.41s) | PASS (0.81s) | 379 KB | PASS (`-O0` & `-O`) |
| 18 | `unicode-ident` | 1.0.27 | PASS (0.17s) | PASS (0.14s) | 22 KB | PASS (`-O0` & `-O`) |
| 19 | `serde` | 1.0.230 | PASS (0.76s) | PASS (0.72s) | 41 KB | via `serde_json` |
| 20 | `regex-syntax` | 0.8.12 | PASS (1.96s) | PASS (3.06s) | 1.5 MB | PASS (`-O0` & `-O`) |
| 21 | `itoa` | 1.0.19 | PASS (0.15s) | PASS (0.14s) | 11 KB | PASS (`-O0` & `-O`) |
| 22 | `rand_chacha` | 1.0.0 | PASS (2.82s) | PASS (19.22s) | 1.6 MB | PASS (`-O0` & `-O`) |
| 23 | `serde_derive` | 1.0.230 | PASS (17.33s) | PASS (22.91s) | 3.4 MB | -- |
| 24 | `serde_json` | 1.0.157 | PASS (1.29s) | PASS (1.73s) | 543 KB | PASS (`-O0` & `-O`) |
| 25 | `autocfg` | 1.5.1 | PASS (0.23s) | PASS (0.52s) | 167 KB | -- |

### Phase 11: Adversarial Testing & Simplification Passes to Fixed Point
- [x] **3 adversarial differential & fuzz rounds (58/58 passing, 0 panics, 0 hangs)**: 17 cross-backend differential suites checking `--interp == -O0 == -O --verify-ssa` (drops/transmute/wildcards, `IntoIterator` & `Vec` drops, exhaustive `i128`/`u128` ops & saturating float casts, DST `Box<NoDrop<dyn Sub>>` + large-struct ABI, unsized slice matches, CTFE/packed/unions/labeled loops/`offset_of!`, closures/provisional `?`/RPIT/`fn` coercion/match guards, `Box<dyn Iterator>` + `ExactSizeIterator` + `Box<dyn FnMut>`, `@`/Or/backtracking guards/middle-rest slices/const aggregate patterns, exact drop ordering across `break`/`let..else`/`ManuallyDrop`/`replace`/`swap`/`take`/`Vec::retain_mut`/`dedup_by`/`BTreeMap::entry`, numeric edge cases & `f32`/`f64::total_cmp`, TT-muncher macros & builtins, operator overloading/`Deref`/`Index`/ZST `Drop` stress, default generic params/assoc consts/local items, raw pointer overlapping `ptr::copy` + generic `union` + SSA optimizer stress), 1 native POSIX `std::process::Command` differential suite (`-O0 == -O --verify-ssa`), and 40 malformed/crash-safety fuzz tests
- [x] **Real bugs caught and fixed structurally**: exact & RFC 2484 saturating `i128`/`u128` <-> `f32`/`f64` casts (`eval_cast` in `irgen/expr.rs`); fat-pointer deref & DST field projection (`eval_fat_place_ptr`, DST struct auto-deref, `peel_to_dyn_ref` on bare `dyn Trait` fields, bare `[T]`/`str` indexing in `unwrap_indexable_container`, multi-field DST unsizing coercion via generalized `peel_matching_transparent_wrappers`, and `!(is_unsized(exp) && is_unsized(tid))` seeding guard + `unsized_slice_field_hint`); `RangeBounds<usize>` inference for `Vec::drain(..1)`; method-level turbofish binding in `call_core_helper` (`first_chunk::<N>`/`last_chunk::<N>`); provisional `?` seeding in closure return expressions; `infer_collection_ctor_hint` honoring block expected collection types for `vec![Box::new(A), Box::new(B)]`; coercive expected-type propagation across `if`/`else` branches (`is_coercive_branch_expected`); full labeled `loop`/`while`/`break value`/`continue`/block-break support in `const_eval.rs`; real POSIX `fork`/`execvp`/`waitpid`/`kill`/`pipe`/`dup2`/`read`/`setenv`/`chdir` in `std::process::Command` + `#[link_name]` fix for `std::process::exit`/`abort` self-recursion; typed `::core::option::Option::<&str>` expansion in `option_env!`; and signed `overflowing_*`/`saturating_neg`/`abs`/`div_euclid`/`rem_euclid` + IEEE 754 `f32`/`f64::total_cmp` in `core_prelude.rs`
- [x] **2 simplification passes & fixed-point verification**: deduplicated `scan_stmts_for_single_method_arg`/`scan_expr_for_single_method_arg` into `scan_stmts_for_method_args` (-311 LOC), unified enum & union layout into `Sema::layout_enum` & `TypeTable::layout_union` across `sema/mod.rs`/`generics.rs`/`body.rs`, extracted `bind_const_call_generics_and_args` across all 3 generic `const` call paths in `const_eval.rs`, extracted `maybe_deref_slice_scrutinee`, `find_ref_aware_trait_method`, `unsized_slice_field_hint`, `is_coercive_branch_expected`, `f64_const`, `store_signed_mag_i128`, and shared `load_scrut` in `eval_match`, and resolved all 29 Clippy diagnostics (`0` warnings under `cargo clippy --features full,rust --all-targets -- -D warnings`, 0.97% comment ratio, 0 non-ASCII non-test lines)
- [x] **Fixed-point regression matrix (all green)**: `41/41` unit tests (`phase11_adversarial_regressions` added), `10/10` CLI integration tests, all feature builds (`--no-default-features`, `--features full`, `--features full,modula2,hare,c3,zig,rust`), `58/58` adversarial tests, `25/25` Top `crates.io` crates under BOTH `-O0` & `-O --verify-ssa`, `13/13` native `aarch64` crate smoke tests under BOTH `-O0` & `-O --verify-ssa`, and `1,901 / 2,579` (`73.7%`, `1,904` at `-O --verify-ssa`, `100.0%` SSA parity, `0` panics, `0` Tier 0 non-env runtime fails, `36/36` `match/`) on the `rustc` UI suite

### Phase 12: Upstream Test Suites Inside Top 25 `crates.io` Crates (`--rust-test`)
- [x] **Upstream test execution**: Discovered `107` upstream unit (`src/lib.rs --rust-test`) and integration (`tests/*.rs --rust-test`) test targets across all `25` crates (`2` crates -- `windows-sys`, `thiserror-impl` -- ship zero `#[test]` targets). Progressed from `14 / 107` (`72` individual `#[test]` functions) at baseline to **`38 / 107` passing test binaries (`375` individual `#[test]` functions executed & passed natively on macOS `aarch64`, `0` compiler panics)**, with **`38 / 38` (`100.0%`) identical `-O --verify-ssa` optimization parity** (`375 / 375` tests)
- [x] **100%-passing upstream crate test suites**: `regex-syntax` (`1/1`, `149` tests -- full AST parser, HIR translator, literal extractor, Unicode tables, UTF-8 automata, and printer), `rand_core` (`3/3`, `11` tests), `rand_chacha` (`1/1`, `12` tests), `itoa` (`1/1`, `11` tests), `cfg-if` (`2/2`, `3` tests), `serde_derive` (`1/1`, `2` tests), `serde` (`1/1`), plus `proc-macro2` (`5/6`, `66` tests; only `test_size` fails asserting rustc niche-optimized `size_of`), `quote` (`1/2`, `41` tests; only `compiletest` needs `trybuild`), `autocfg` (`3/4`, `21` tests; only `rustflags` invokes `rustc --extern autocfg`), `syn` (`4/28`, `20` tests), `base64` (`2/3`, `13` tests), `itertools` (`2/14`, `13` tests), `hashbrown` (`4/7`, `6` tests), `indexmap` (`2/5`, `4` tests), `serde_json` (`1/7`, `3` tests), `thiserror` (`2/12`), `getrandom` (`1/2`), `libc` (`1/2`)
- [x] **Real memory-safety, semantic, and performance bugs uncovered & fixed**:
  - `Box<T>` field `DerefMove` (`return *rep.sub;` in `regex-syntax`) double-free fixed in `drops.rs` (`extract_local_field_path` + `set_field_path_live_stmts`)
  - Owned-array `for x in [DropType; N]` double-free fixed in `body.rs` (`check_for_loop` routing `type_needs_drop(elem)` through `core::array::IntoIter`)
  - `&DropType::into()` deref-copy double-free (`&PathBuf -> PathBuf` in `autocfg::tests::probe_cleanup`) fixed in `try_emit_into_expr`
  - `FnOnce` move-capture & nested-field partial-move double-free (`HashSet::into_iter`) fixed in `drops.rs` / `closures.rs`
  - `&mut dyn Sub` supertrait vtable dispatch prioritized over blanket `impl<R: DerefMut> Super for R` (fixing stack overflow in `rand_chacha::unit::test_trait_objects`)
  - `assert_eq!` and `==` on references/tuples/arrays/slices now dispatch through `PartialEq` instead of raw structural field equality (fixing custom `PartialEq` like `regex-syntax`'s `IntervalSet`), `#[derive(PartialEq)]` no longer skips types with heterogeneous `impl PartialEq<Other> for Self`, and UFCS/comparison lookups fill default trait type args (`PartialEq<Rhs = Self>`)
  - `0u8..=255u8` `RangeInclusive` exhaustion, macro `@tag` TT-muncher hygiene, raw identifier/lifetime `stringify!` (`r#raw_id`, `'r#async`), UTF-8 `core::fmt::__write_char`, shortest round-trip `f32`/`f64` formatting, `{:#?}` pretty-debug & `:o`/`:b` formatting, `VecIntoIter`/`array::IntoIter::size_hint` & `ExactSizeIterator`, `Iterator::{eq, ne, cmp, partial_cmp, lt, le, gt, ge, cycle}`, `Clone` for `SliceIter`/`Cloned`/`Copied`, `PartialEq` for `Rc`/`Arc`/`Result`/`[T; N]`/`fmt::Error`/`ParseIntError`, and full `--rust-test` support for `#[should_panic(expected = "...")]`, `#[ignore]`, and `-> Result`
  - Compile-time speedups: lazy `resolved_target` caching & skip-before-clone in `generics.rs`, plus `is_irrefutable_pat` and all-wildcard row early exit in `exhaustiveness.rs` (`syn` `-O0`: `15.9s -> 1.83s`; `serde_derive` `-O`: `37.5s -> 11.0s`)
- [x] **Remaining `69` non-passing upstream test binaries (honest breakdown)**: `36` blocked by undownloaded external dev-dependencies (`insta`, `quickcheck`, `trybuild`, `anyhow`, `indoc`, `automod`, `fnv`, `fst`, `ref-cast`, `rand 0.8` API skew), `4` blocked by unexecuted proc-macro derives (`#[derive(thiserror::Error)]`), `2` blocked by rustc layout/Cargo environment assumptions (`proc-macro2::test_size`, `autocfg::rustflags`), and `27` remaining `badc` compiler/inference/stdlib gaps (e.g. `bitflags::unit` local `bitflags!` const eval, `indexmap::unit` array-ref loop inference, `rand::unit` compile time, `itertools` macro/GAT/inference tests, `serde_json` `test`/`stream`/`lexical`)
- [x] **Updated verification matrix**: `42/42` Rust unit tests (`phase12_crates25_test_runner_regressions`), `11/11` `cli_rust` integration tests (`rust_test_should_panic_ignore_and_result`), `0` Clippy warnings (`--features full,rust --all-targets -- -D warnings`), `25/25` Top `crates.io` crates (`-O0` & `-O --verify-ssa`), `13/13` native `aarch64` crate smoke tests (`-O0` & `-O --verify-ssa`), `58/58` adversarial tests, and `38/107` upstream crate test binaries (`375` individual `#[test]` functions, `38/38` `-O --verify-ssa` parity)

### Module Architecture Refactoring (Interface & Contract Seams)
- [x] **Decomposed all 10 large Rust frontend files (`> 2,500` LOC)** into cohesive modules along interface/contract boundaries (`27,018` max LOC -> `2,453` max LOC across `80` files under `src/rust/`, `0` non-ASCII lines, `0` Clippy warnings):
  - `src/rust/sema/body.rs` (`27,018` LOC) -> `src/rust/sema/body/` (`17` modules, `662`--`2,453` LOC each, minimal `pub(super)` / `pub(in crate::rust::sema)` seam visibility): `mod.rs` (driver/scopes/blocks), `expr.rs`, `paths.rs`, `ops.rs`, `coercion.rs`, `calls.rs`, `generic_calls.rs`, `methods.rs`, `builtins.rs`, `structs.rs`, `loops.rs`, `patterns.rs`, `local_items.rs`, `infer.rs`, `infer_scan.rs`, `format.rs`, and pure leaf `ast_util.rs`
  - `src/rust/sema/core_prelude.rs` (`11,319` LOC) -> `src/rust/sema/core_prelude/` (`12` Rust core/alloc module files assembled byte-identically via `concat!(include_str!(...))`)
  - `src/rust/sema/std_prelude.rs` (`4,223` LOC) -> `src/rust/sema/std_prelude/` (`4` Rust std module files assembled byte-identically via `concat!(include_str!(...))`)
  - `src/rust/irgen/expr.rs` (`4,678` LOC) -> `irgen/expr.rs` (`2,085` LOC), `irgen/pat.rs`, `irgen/cmp.rs`, `irgen/builtins.rs`, `irgen/call.rs`
  - `src/rust/sema/drops.rs` (`4,438` LOC) -> `src/rust/sema/drops/{mod,glue,elaborate,places}.rs`
  - `src/rust/sema/const_eval.rs` (`4,026` LOC) -> `src/rust/sema/const_eval/{mod,expr,fn_eval}.rs`
  - `src/rust/tests.rs` (`3,807` LOC) -> `src/rust/tests/{mod,core_lang,generics_closures,traits_const_dyn,drops_alloc_std,regressions}.rs`
  - `src/rust/parser/mod.rs` (`3,188` LOC) -> `parser/mod.rs`, `parser/ty.rs`, `parser/builtin_macros.rs`
  - `src/rust/sema/mod.rs` (`3,114` LOC) -> `sema/mod.rs`, `sema/collect.rs`, `sema/resolve.rs`
  - `src/rust/sema/generics.rs` (`2,854` LOC) -> `src/rust/sema/generics/{mod,traits}.rs`
