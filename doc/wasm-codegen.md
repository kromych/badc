# WebAssembly (`wasm32`) Codegen Design & Roadmap

This document specifies the architecture, file-level changes, validation
strategy, and milestone roadmap for WebAssembly (`wasm32`) compilation, object
emission, linking, and WASI Preview 1 execution in `badc`.

## Milestone Status

| Milestone | Scope | Status | Last Updated |
| --- | --- | --- | --- |
| M0 | ILP32 data model, VM parity, `CallOperands` signatures, pipeline split | Complete | 2026-12-13 |
| M1 | Freestanding `wasm32` single-TU codegen & `-S` WAT listing | Complete | 2026-12-14 |
| M2 | Relocatable `.o` (`linking` v2), built-in Wasm linker & CLI | Complete | 2026-12-14 |
| M3 | Hosted `wasm32-wasi`, bundled runtime/libc, external sysroot & DWARF | Complete | 2026-12-14 |
| M4 | `i32` narrowing, stackification, local coalescing & `v128` SIMD | Complete | 2026-12-14 |
| M5 | Extended Wasm proposals (`memory64`/`wasm64`, EH `setjmp`, tail-call, atomics) | Complete | 2026-12-14 |
| M6 | Additional frontends (`c3`, `hare`, `m2`, `zig`, `fortran`) on `wasm32` / `wasm64` | Complete | 2026-12-14 |

---

## 1. Goals, Target Selection, and Architectural Fit

### 1.1 Why `wasm32` First (and How `wasm64` Stays Low-Cost)

Every existing target in `badc` (`MacOSAarch64`, `LinuxAarch64`, `LinuxX64`,
`WindowsX64`, `WindowsAarch64`) uses 64-bit pointers. Choosing `wasm32` (ILP32:
`sizeof(void *) == sizeof(long) == 4`) requires parameterizing pointer width
across `c5`, whereas `wasm64` (`memory64`, LP64) would avoid pointer-width
changes. `wasm32` is the primary target for four reasons:

1. **WASI Preview 1 compatibility**: WASI Preview 1 (`wasi_snapshot_preview1`)
   defines all guest pointers, `iovec` lengths, and buffer sizes as 32-bit
   offsets. Existing `wasm32-wasi` toolchains, `wasi-libc` sysroots, and
   prebuilt `.a` archives are 32-bit.
2. **Runtime and browser interoperability**: Every conformant WebAssembly 2.0
   runtime (V8/Node.js, SpiderMonkey, JavaScriptCore, Wasmtime, Wasmer,
   WasmEdge, wazero, WAMR) runs `wasm32` by default. At the JavaScript host
   boundary, `wasm32` `i32` pointers cross as native JS `Number` values rather
   than `BigInt` (`i64`).
3. **Engine execution speed**: Engines enforce `wasm32` linear-memory bounds via
   a 4 GiB+ virtual-memory guard region with zero explicit bounds branches,
   whereas `wasm64` requires explicit software bounds checks on memory accesses.
4. **Memory footprint**: Structs containing pointers and `long` fields occupy
   less linear memory.

Every pointer-width decision in the compiler, encoder, object writer, and linker
flows through `Target::ptr_width_bytes()` (`4` vs. `8`) rather than hardcoding
`4` in Wasm branches, keeping `Target::Wasm64` / `Target::Wasm64Wasi` a bounded
extension (M5).

### 1.2 Validation and Execution Oracle (Cross-Platform, Zero Extra CI Deps)

To keep validation widely available across Linux (x86-64 and ARM64), macOS, and
Windows CI runners and developer machines with minimal dependencies:

* **Primary validator & runtime: Node.js (`node`)**:
  * Preinstalled on GitHub Actions `ubuntu-*`, `macos-*`, and `windows-*`
    runners and standard developer environments with zero extra packages.
  * Powered by V8, supporting full WebAssembly 2.0 (sign-ext, bulk-memory,
    nontrapping-fptoint, `v128` SIMD, tail-call, exception-handling, `memory64`).
  * Validates `.wasm` modules via `WebAssembly.validate(bytes)` and
    `new WebAssembly.Module(bytes)` (which reports exact bytecode offset and
    section diagnostics on failure).
  * Executes freestanding `.wasm` binaries via `WebAssembly.instantiate(...)`.
  * Executes hosted WASI Preview 1 (`wasm32-wasi`) binaries directly via
    Node's built-in `node:wasi` module (`new WASI({ version: 'preview1', ... })`)
    with zero npm dependencies.
* **Built-in structural verifier**: `badc`'s own Wasm relocatable `.o` parser
  (`linker/wasm_object.rs`) validates `linking` v2 metadata, section ordering,
  and relocation bounds in Rust without external tools.
* **Optional cross-toolchain interop checks**: When installed in an environment,
  tests also cross-check against `wasm-ld`, `clang --target=wasm32`,
  `wasm-tools`, `wasm-objdump`, or `wasmtime`, gated cleanly on tool presence so
  base CI and local test suites never fail due to missing optional binaries.

### 1.3 Structural Differences from `badc`'s Native Pipeline

`badc`'s existing native pipeline targets register-based, 64-bit-pointer, Von
Neumann machines emitting flat machine code into ELF `ET_REL` objects:

```text
Program -> shadow::produce_ssa_funcs -> pipeline::O / O0
        -> reg_alloc::allocate -> LowerTarget::emit_function -> Build::text + fixups
        -> object::elf_reloc -> linker::link_native_objects -> ELF / Mach-O / PE
```

WebAssembly differs structurally in five ways:

1. **ILP32 data model**: `sizeof(void *) == sizeof(long) == 4`,
   `sizeof(size_t) == sizeof(ptrdiff_t) == 4`, `sizeof(long double) == 16`
   (IEEE binary128, 16-byte aligned).
2. **Typed stack machine with virtual locals**: Wasm has unlimited typed locals
   (`i32`, `i64`, `f32`, `f64`, `v128`) and no fixed register file.
   `ssa::reg_alloc::allocate` does not apply.
3. **Structured control flow**: Arbitrary jumps between basic blocks are
   forbidden. Every `FunctionSsa` CFG must be structurized into nested `block`,
   `loop`, `if`/`else`, `br`, `br_if`, and `br_table`.
4. **Strict static signatures and Harvard separation**: Every `call`,
   `call_indirect`, parameter, local, and return carries an exact Wasm type
   signature. Function pointers are 1-based indices into `table 0` (`funcref`);
   data and the C shadow stack live in linear memory (`memory 0`).
5. **Object and link container**: Standard relocatable Wasm `.o` files are valid
   `.wasm` modules with `linking` (version 2) and `reloc.*` custom sections
   using padded LEB128 relocations, not ELF `ET_REL`.

```text
C frontend (c5) -> Program -> ssa::pipeline::optimize_unit (shared)
                                 |-- DataLivenessProbe + compaction
                                 |-- Native: reg_alloc + LowerTarget -> Build
                                 |     -> object::elf_reloc -> native linker -> ELF / Mach-O / PE
                                 `-- Wasm: wasm::lower_unit (cfg + locals + emit) -> WasmBuild
                                       -> object::wasm (.o linking v2 / final .wasm)
                                       -> linker::wasm_link (badc or wasm-ld) -> .wasm
```

---

## 2. Targets, Data Model (ILP32), IR, and VM Adaptations

### 2.1 `Target`, `Arch`, `BinaryFormat`, and Cargo Feature

In [codegen/mod.rs](../src/c5/codegen/mod.rs) and [Cargo.toml](../Cargo.toml):

* Add `Target::Wasm32` (`wasm32`, `wasm32-unknown-unknown`) and
  `Target::Wasm32Wasi` (`wasm32-wasi`, `wasm32-wasip1`).
* Add `Arch::Wasm32` to `Arch`.
* Add `BinaryFormat::Wasm` (`name() -> "WebAssembly"`,
  `shared_lib_ext() -> "wasm"`).
* Add feature `target-wasm = []` in `Cargo.toml`, included in `full` and kept
  `no_std + alloc`-clean so `badc` as a library (including `playground/wasm`)
  compiles with `--no-default-features` and `--target wasm32-unknown-unknown`.
* Add target queries on `Target`:
  * `ptr_width_bytes(self) -> usize` (`4` on `Wasm32*`, `8` on 64-bit targets)
  * `is_wasm(self) -> bool`, `is_wasi(self) -> bool`, `is_ilp32(self) -> bool`
  * `long_width_bytes(self) -> usize` (`4` on `Windows*` and `Wasm32*`, `8` on
    LP64 targets)
  * `long_double(self)` returns `LongDoubleKind::Binary128` on `Wasm32*`
    (matching Clang's `wasm32` ABI and `wasi-libc`)
  * `wchar_type(self)` returns 32-bit signed `int` (`__WCHAR_TYPE__ = int`)

### 2.2 Pointer Width and `long` Width Parameterization

Replace `target.is_windows()` checks used as a proxy for 4-byte `long` with
`target.long_width_bytes() == 4`, and replace binary `if target.is_aarch64()
{ ... } else { /* x86 */ }` checks with exhaustive `Arch` matches.

| Area | Behavior on `wasm32` (`ptr_width == 4`, `long_width == 4`) |
| --- | --- |
| Type sizing & alignment | Pointers have size `4` and alignment `4` in `value_size`, `pointee_size_no_struct` (for pointer-to-pointer depth > 1), `pointee_size`, `align_of_type`, `flat_scalar_size`, `arg_width`, and `type_size_bytes`. |
| `size_t` / `ptrdiff_t` | `const_expr.rs` maps non-Windows `size_t` / `ptrdiff_t` to `unsigned long` / `long`, which automatically becomes 32-bit once `long_width_bytes() == 4`, matching Clang `wasm32`. |
| Pointer loads & stores | `compiler/types.rs` (`load_kind`) emits `LoadKind::U32` for 4-byte target pointers (unsigned zero-extension keeps addresses non-negative in 64-bit SSA). `irgen/access.rs` (`store_kind_for`) emits `StoreKind::I32`. |
| `long double` | `LongDoubleKind::Binary128` (16 bytes, 16-byte aligned). Reuses `softfp.rs` semantics; Wasm lowers `LoadKind::F128` / `StoreKind::F128` to synthesized module-local helper functions. |
| `__int128` | `irgen/int128.rs` already restricts `Inst::Udiv128` to `is_x86_64()` and uses portable Knuth Algorithm D elsewhere. |

### 2.3 Four High-Risk ILP32 Sites Fixed in M0

1. **Cast narrowing skipping pointer types** (`src/c5/compiler/expr.rs`): Cast
   narrowing guards on `!is_pointer_ty(t) && !is_pointer_ty(self.ty)`. On
   `wasm32`, casting `uint64_t` -> `void *` must mask to `0xffff_ffff` (32-bit
   unsigned), and casting `void *` -> `int` must sign-extend from 32 bits.
2. **Pointer extension signedness in `irgen`** (`src/c5/irgen/atomic.rs`
   `narrow_int_to_ty` and `src/c5/irgen/types.rs` `narrow_const_to_ty`): Both
   check `is_unsigned_ty(ty)` without `|| is_pointer_ty(ty)`. On `wasm32`
   (`target_size == 4`), casting to a pointer would sign-extend `0x8000_0000`
   into `0xffff_ffff_8000_0000` unless pointer types are treated as unsigned.
3. **Hardcoded 8-byte static and TLS pointer initializers**
   (`src/c5/compiler/global_init.rs` and `src/c5/irgen/expr/mod.rs`
   `addr_const_value`): `emit_addr_reloc`, function-pointer, string-literal, and
   TLS pointer initializers slice `off..off + 8` and pass `8` to
   `note_tls_init`. All must write `ptr_width` bytes, and `addr_const_value`
   must compare `< self.target.ptr_width_bytes()`.
4. **SSA VM 4-byte relocations and bit-62 code tag** (`src/c5/vm/ssa.rs`,
   `src/c5/vm/link.rs`, `src/c5/vm/debug.rs`): The SSA VM patches 8-byte static
   relocations and places `CODE_ADDR_TAG` in bit 62 (`0x4000_0000_0000_0000`),
   which a 32-bit `StoreKind::I32` + `LoadKind::U32` round-trip strips. When
   `ptr_width == 4`, the VM must patch 4-byte static relocations and place
   function/label addresses in the 32-bit-fitting `CODE_BASE` (`0x2000_0000`)
   range so `--interp --target=wasm32` remains an exact reference oracle.

### 2.4 Preprocessor Predefines and Wasm Attributes

* Generalize `ilp32` in `src/c5/preprocessor/mod.rs` (`install_data_model` /
  `install_stdint_model`) to activate on `target.is_ilp32()`.
* Predefine standard Clang Wasm macros:
  * `__wasm__`, `__wasm32__`, `__ILP32__`, `_ILP32`
  * `__SIZEOF_POINTER__=4`, `__SIZEOF_LONG__=4`, `__SIZEOF_LONG_DOUBLE__=16`,
    `__SIZE_TYPE__=unsigned long`, `__PTRDIFF_TYPE__=long`, `__WCHAR_TYPE__=int`
  * `__wasm_sign_ext__`, `__wasm_bulk_memory__`, `__wasm_nontrapping_fptoint__`
  * `__wasi__` on `Target::Wasm32Wasi`
  * `__wasm_simd128__` when `-msimd128` is enabled (M4)
* Support Clang's three Wasm function attributes in `src/c5/attr.rs` and
  `src/c5/compiler/decl_base.rs`:
  * `__attribute__((import_module("...")))`
  * `__attribute__((import_name("...")))`
  * `__attribute__((export_name("...")))`
* Keep `#pragma dylib(mod, "mod_name")`, `#pragma binding(mod::fn, "field_name")`,
  and `#pragma export(fn)` working directly for Wasm imports and exports.

### 2.5 Exact Call Signatures in `CallOperands`

In `src/c5/ir.rs`, `CallOperands` is already boxed (`Box<CallOperands>`), so
extending it preserves `size_of::<Inst>() == 40` (`an_instruction_is_five_words`):

* Add `ret_type_tag: Option<i64>` (matching `FunctionSsa::ret_type_tag` and
  `ResolvedImport::return_type_tag`, distinguishing `void` vs. `i32` vs. `i64`
  vs. `f32` vs. `f64` vs. `v128` at every call site).
* Add compact parameter-type metadata for calls with >64 arguments so wide-arity
  `call` / `call_indirect` signatures remain exact without bitmask overflow.
* Populate both fields in `src/c5/irgen/expr/postfix.rs` and
  `src/c5/irgen/function.rs`.

---

## 3. Shared SSA Pipeline Split and Wasm Pass Policy

### 3.1 Extracting `ssa::pipeline::optimize_unit`

`src/c5/codegen/ssa/emit_common.rs` currently couples target-neutral SSA
optimization with native register allocation (`allocate_unit`) and flat
machine-code emission (`LowerTarget`). Refactor `lower_unit` into:

1. **Shared front-half (`ssa::pipeline::optimize_unit`)**: runs
   `shadow::produce_ssa_funcs_on`, `pipeline::O` / `pipeline::O0` (plus any
   target pass slice), and handles `LowerMode::DataLivenessProbe` compaction
   retries. Returns `OptimizedUnit`.
2. **Backend back-half**:
   * Native (`x86_64` / `aarch64`): `prepare_for_allocation` -> `allocate_unit`
     -> `LowerTarget::emit_function` -> `Build`.
   * Wasm (`wasm32`): skips `reg_alloc`, runs `wasm::lower_unit` -> `WasmBuild`.

### 3.2 Wasm-Specific Pass Policy in `ssa/pipeline.rs`

| Pass | Policy on Wasm |
| --- | --- |
| `split_crit_edges` | Run at **both `-O0` and `-O`** so phi lowering on branch edges never needs synthetic blocks during structurization. |
| `inline::inline_self`, `sroa`, `cse` | Use a Wasm local-pressure budget (32/16) instead of querying `RegBanks::for_target`. |
| `passes::agg_parts` | Skip on Wasm (no multi-register struct returns). |
| `passes::fma` | Skip on Wasm (core Wasm 2.0 has no single-rounding scalar FMA opcode). |
| `passes::divmod_const` | Keep 32-bit strength reduction; skip 64-bit `Mulh`/`Mulhu` expansion. |
| `passes::index_fold` | Keep constant displacement folding into `Load`/`Store` (`memarg.offset`); skip scaled `LoadIndexed`/`StoreIndexed`. |
| `passes::layout` | Keep `thread_jumps` and `prune_unreachable`; skip block rotation. |
| `passes::narrow::mark_compares`, `drop_redundant_extend`, `tailrec` | Keep enabled. |
| `passes::vectorize` | Disabled in M0-M3; enabled for 16-byte `v128` under `-msimd128` in M4. |

---

## 4. WebAssembly Basic C ABI, Linear Memory, and `table 0`

`badc` implements the **WebAssembly Tool Conventions Basic C ABI**:

### 4.1 Scalar, Aggregate, and Variadic Conventions

* **Scalars**: `_Bool`, `char`, `short`, `int`, `long` (`wasm32`), pointers
  (`wasm32`) -> `i32`; `long long`, `int64_t` (and `long`/pointers on `wasm64`)
  -> `i64`; `float` -> `f32`; `double` -> `f64`; 16-byte vector -> `v128`;
  `void` -> `[]`.
* **Aggregates** (`abi_classify.rs` `Arch::Wasm32` and `type_layout.rs`):
  * Empty struct: omitted (0 params / 0 results).
  * Recursively single-field scalar or vector struct (non-bitfield, struct size
    equals the single field's size): unboxed and passed/returned directly as
    that single Wasm value.
  * All other structs/unions: passed indirectly via `AggClass::ByRef` and
    returned via `StructReturnAbi::OutPtr` (hidden first pointer parameter).
* **Variadic functions (`...`)**:
  * Fixed parameters pass as normal Wasm parameters, followed by one trailing
    pointer parameter (`i32` on `wasm32`) pointing to the caller's shadow-stack
    varargs buffer.
  * Caller writes promoted variadic arguments sequentially aligned to
    `max(4, alignof(T))` (matching Clang `wasm32`).
  * `__builtin_va_list` is `char *`: `VaStart` stores the trailing pointer
    parameter; `VaArg` aligns, loads, and advances; `VaCopy` copies the pointer;
    `VaEnd` is a no-op.

### 4.2 Linear Memory and Shadow Stack

Stack-first layout (matching `wasm-ld`) so stack overflow traps at address `0`:

```text
0x0000 .................................. [optional null guard]
       [ shadow stack (grows down) ] <--- $__stack_pointer (mut i32 global, 16-aligned)
       [ .rodata ]
       [ .data   ]                 (active Wasm data segments)
       [ .bss    ]                 (zero-initialized linear memory, 0 bytes on disk)
       ............................ <--- $__heap_base (16-aligned)
       [ heap (memory.grow) ]
```

* Leaf/register functions with zero surviving frame slots, no `alloca`, no
  outgoing `ByRef` struct temps, and no variadic calls emit no
  `$__stack_pointer` prologue or epilogue.
* Framed functions decrement `$__stack_pointer` by the 16-byte-aligned frame
  size into local `$__fp`, restoring it before every `return`. Over-aligned
  frames or `AllocaInit != 0` save `$__saved_sp` and mask `$__fp` down.
* `LoadLocal { off, disp }` and `StoreLocal { off, disp }` fold
  `slot_offset + disp` into Wasm's unsigned `memarg.offset`.

### 4.3 Indirect Function Table (`table 0`)

* `table 0` (`funcref`) holds every address-taken function (`ImmCode`,
  `CodeReloc`, `ImmExtCode`).
* Slot `0` is empty so calling a `NULL` function pointer traps cleanly.
* Every address-taken function has one unique slot across the linked module,
  preserving C17 6.5.9p6 function pointer equality.

---

## 5. Wasm Codegen Backend (`src/c5/codegen/wasm/`)

### 5.1 CFG Structurization (`cfg.rs`)

Use **Ramsey's dominator-tree translation ("Beyond Relooper", ICFP 2022)** built
on `badc`'s existing dominators (`ssa::mem2reg::dominators`), RPO, natural
loops, and `is_irreducible` (`passes/layout.rs`):

1. **Reducible CFGs**: Walk the dominator tree in RPO, wrapping loop headers in
   `loop` and enclosing dominated subtrees preceding each merge node in `block`.
   Lower `Bz`/`Bnz` as `if`/`else` or `br_if`, `JumpTable` as nested `block`s +
   `br_table`, and phi edge copies via `ssa::emit_common::edge_moves` with one
   temp local per `ValType` to break cycles.
2. **Irreducible CFGs & GNU C Computed Goto (`GotoIndirect` / `BlockAddr`)**:
   Enclose only the irreducible SCC (or computed-goto-reachable subgraph) in a
   `loop` + `br_table` state dispatcher keyed on an `i32` state local. Represent
   `Inst::BlockAddr(b)` and `LabelDataReloc` entries as dense `i32` target IDs
   (`1..=K`).

### 5.2 Value Typing, `i32` Narrowing, and Stackification (`locals.rs`)

* **Stage 1 (M1 correctness baseline -- `i64`-internal)**: Map integer SSA
  values to `i64`, `f32_values` to `f32`, other FP to `f64`, and 16-byte vectors
  to `v128`. Convert between ABI `i32` and internal `i64` at `ParamRef`,
  `Call*`, memory addresses (`i32.wrap_i64`), and `Return`; lower `cmp32`/`div32`
  directly as `i32`.
* **Stage 2 (M4 optimization)**: Use `drop_redundant_extend::compute_high_observed`
  to narrow unobserved high-32-bit SSA values to `ValType::I32`, stackify
  single-use same-block expressions (`local.tee`), and coalesce dead locals per
  `ValType` via `ssa::liveness`.

### 5.3 Instruction and Intrinsic Coverage Matrix

| IR / Feature | Wasm Lowering |
| --- | --- |
| `Binop` / `BinopI` / `Neg` / `Ror` / `Ror32` | Direct `i64.*` / `i32.*` (`rotr`, `div_s/u`, `rem_s/u`; shifts mask mod 64/32). |
| `Extend` | Wasm 2.0 sign-extension (`i64.extend8_s`, `16_s`, `32_s`, `i32.extend8_s`, `16_s`). |
| `BitCount` (`Clz`/`Ctz`/`Popcount`/`Clrsb`) | `i32/i64.clz`, `.ctz`, `.popcnt`; `Clrsb` via `clz((x ^ (x << 1)) \| 1)`. |
| `Bswap` | Compact shift/mask/or (or `i32.rotr` for 32-bit); 16-bit zero-extended. |
| `Fadd`..`Fdiv`, `Fneg`, `Sqrt`, `Fabs`, `Floor`, `Ceil`, `Trunc` | Direct `f32.*` / `f64.*`. |
| `FpCast` (`FpToInt`/`UFpToInt`) | Wasm 2.0 `trunc_sat` (`i64.trunc_sat_f64_s/u`, etc.). |
| `Fma` (`fma`/`fmaf`) | Software `compiler-rt` call (no `a*b+c` contraction). |
| `LoadKind::F128` / `StoreKind::F128` | Synthesized module-local `binary128 <-> f64` helpers mirroring `softfp.rs`. |
| `Select` | Direct `select` (`i32` condition). |
| `Mcpy` / `Mzero` | Wasm 2.0 bulk-memory `memory.copy` / `memory.fill` (unrolled for tiny const sizes). |
| `__int128` | Existing portable lowering (`irgen/int128.rs`) + `EMBEDDED_COMPILER_RT`. |
| `Alloca` / `AllocaSave` / `AllocaRestore` | Manipulate `$__stack_pointer` global (16-byte aligned). |
| `FrameAddress(0)` / `StackPointer` | `$__fp` local / `global.get $__stack_pointer`. |
| `Trap` / `Terminator::Unreachable` | `unreachable`. |
| `AtomicLoad`/`Store`/`Rmw`/`Cas`/`Cas16`/Fences | Single-threaded default: inline plain loads/stores + compare-and-store, no-op fences. `-matomics` (M5): `0xFE` atomic ops + shared memory. |
| `_Thread_local` (`TlsAddr`) | Single-threaded default: linear `.data`/`.bss`. `-matomics` (M5): `$__tls_base` + `__wasm_init_tls`. |
| `VecBinop`/`VecSplat`/`VecConst`/`VecInsert`/`VecExtract` | M4: Wasm 2.0 `0xFD` `v128` SIMD (`-msimd128`). |
| `InlineAsm` | Empty template (`asm volatile("" ::: "memory")`): no-op. Non-empty: `Code::UNSUPPORTED`. |
| `TailExt` / sibling calls | Default: `call` + epilogue + `return`; self-tail-recursion loops via `passes::tailrec`. `-mtail-call` (M5): `return_call` / `return_call_indirect`. |
| `setjmp` / `longjmp` | M1-M4: `Code::UNSUPPORTED`. M5: Wasm EH (`try_table`/`throw` on `__c_longjmp` tag). |
| `ReturnAddress`, `CoroInit`, `CoroSwitch`, `SegLoad/Store`, `Sve*`, SEH | `Code::UNSUPPORTED`. |

### 5.4 `-S` WAT Listing (`wat.rs`)

`codegen/wasm/wat.rs` renders structured `.wat` from `WasmBuild` with
source-line annotations and integrates into `NativeEmit::listing`.

---

## 6. Object Format, Built-in Linker, DWARF, and WASI Runtime

### 6.1 Relocatable `.o` (`linking` v2) and Direct `.wasm` (`object/wasm.rs`)

* **`OutputKind::Relocatable` (`-c`)**: Standard LLVM / `wasm-ld` relocatable
  WebAssembly (`linking` v2: `WASM_SEGMENT_INFO`, `WASM_INIT_FUNCS`,
  `WASM_SYMBOL_TABLE`, `reloc.CODE`, `reloc.DATA`) with 5-byte padded LEB128
  relocations (10-byte for `wasm64`).
* **Direct single-TU emit (`Executable` / `SharedLibrary`)**:
  `emit_native_reporting` emits a standalone `.wasm` directly via
  `object::wasm::write_wasm_module`.

### 6.2 Built-in Wasm Linker (`linker/wasm_object.rs`, `wasm_link.rs`)

* Parse relocatable `.wasm` `.o` files (both `badc` and `clang`/`wasi-libc`) and
  `\0asm` members inside `ar(5)` `.a` archives (`linker/archive.rs`).
* Resolve strong, weak, local, common, hidden, undefined, and import symbols;
  run `--gc-sections`; deduplicate `Type` signatures; merge `table 0`; lay out
  `[stack] -> .rodata -> .data -> .bss -> __heap_base`; synthesize
  `__stack_pointer`, `__data_end`, `__heap_base`, `__dso_handle`, and
  `__wasm_call_ctors`; patch `reloc.CODE` / `reloc.DATA`; emit final `.wasm`.

### 6.3 DWARF (`-g`) and `name` Section

* Emit the standard Wasm `name` custom section for readable runtime backtraces.
* Under `-g`, emit `.debug_info`, `.debug_abbrev`, `.debug_line`, and
  `.debug_str` custom sections with code-section-relative PCs and
  `DW_OP_WASM_location` (`0xED`), reusing `object/dwarf.rs` and `dwarf_reloc.rs`.

### 6.4 Runtime, WASI Preview 1, and Bundled Headers (`libc/`)

* **Freestanding (`--target=wasm32`)**: Widen `TargetSet` (`u8 -> u16`) in
  `src/c5/headers.rs`; serve `COMPILER_HEADERS`; compile `EMBEDDED_COMPILER_RT`
  on demand to Wasm `.o`.
* **Hosted WASI Preview 1 (`--target=wasm32-wasi`)**:
  * Add `lib/wasm32-wasi` and `include/wasm32-wasi` to `--sysroot` search paths
    in `src/cli/paths.rs`.
  * Add `#ifdef __wasi__` `_start` in `libc/lib/runtime.c`
    (`__wasm_call_ctors`, `args_sizes_get`/`args_get`,
    `environ_sizes_get`/`environ_get`, `main`, stdio flush, destructors,
    `proc_exit`).
  * Add minimal `libc/lib/wasi_libc.c` (`malloc`/`realloc`/`free` over
    `__heap_base` + `memory.grow`, `FILE *` streams over
    `fd_write`/`fd_read`/`fd_seek`/`fd_close`/`path_open`, `clock_time_get`,
    `random_get`), reusing existing `printf_ext.c`, `scanf_ext.c`,
    `string_ext.c`, `strtod_ext.c`, `ctype_ext.c`, `stdlib_ext.c`, and
    `pattern.c`.

---

## 7. File-by-File Change Inventory

### 7.1 Existing Files to Modify

* Build: `Cargo.toml`
* Targets & ABI: `src/c5/codegen/mod.rs`, `src/c5/codegen/abi_classify.rs`
* Preprocessor: `src/c5/preprocessor/mod.rs`
* Frontend (`c5`): `src/c5/compiler/{types,type_layout,expr,global_init,stmt,decl_base}.rs`, `src/c5/attr.rs`
* IR & IRGen: `src/c5/ir.rs`, `src/c5/irgen/{access,types,atomic,function}.rs`, `src/c5/irgen/expr/{mod,postfix}.rs`
* SSA VM: `src/c5/vm/{ssa,link,debug}.rs`
* SSA Pipeline: `src/c5/codegen/ssa/{emit_common,pipeline}.rs`
* Object & Linker: `src/c5/object/mod.rs`, `src/c5/linker/{mod,object,archive}.rs`
* Headers & Libc: `src/c5/headers.rs`, `src/c5/runtime.rs`, `libc/lib/runtime.c`
* CLI & Driver: `src/cli/{args,native_link,inputs,output,paths,driver,c3,hare,m2,zig,fortran}.rs`
* Tests & Scripts: `src/c5/tests/{fixture_manifest,fixture_tables}.rs`, `scripts/{snapshots,csmith_fuzz}.py`

### 7.2 New Modules

```text
src/c5/codegen/wasm/
  mod.rs          -- lower_unit, WasmBuild, WasmFunc, WasmReloc, WasmValType, WasmFuncType
  abi.rs          -- Basic C ABI classification, FunctionSsa/CallOperands -> WasmFuncType
  encode.rs       -- LEB128 (plain + 5/10-byte padded), Wasm 2.0 + SIMD opcode encoder
  cfg.rs          -- Dominator-tree structurizer (Beyond Relooper) + irreducible/GotoIndirect dispatcher
  locals.rs       -- Stage 1 i64 typing; Stage 2 i32 narrowing, stackification, liveness local reuse
  wat.rs          -- Structured WAT renderer for `-S` and snapshots
  emit/
    mod.rs        -- Emitter context, synthesized binary128 helpers
    function.rs   -- Shadow-stack frame layout, prologue/epilogue, structured body emission
    inst.rs       -- Instruction dispatch
    arith.rs      -- Integer/FP arithmetic, casts, bitcounts, bswap
    mem.rs        -- Linear memory load/store, memarg offset folding, bulk memory, atomics
    call.rs       -- Direct, indirect (`call_indirect`), external, struct/varargs marshaling
    intrinsic.rs  -- `alloca`, `va_*`, `trap`, `frame_address`, fences
    simd.rs       -- Wasm 128-bit `v128` lowering (M4)

src/c5/object/wasm.rs         -- Relocatable `.o` (`linking` v2) and final `.wasm` module writer
src/c5/linker/wasm_object.rs  -- Relocatable `.wasm` parser + archive symbol extractor
src/c5/linker/wasm_link.rs    -- Multi-TU Wasm linker (`--gc-sections`, memory/table layout, patching)
libc/lib/wasi_libc.c          -- Minimal WASI Preview 1 heap/IO/clock/random shim reusing `*_ext.c`
```

### 7.3 Additional Frontends (`c3`, `hare`, `m2`, `zig`, `fortran`)

Each of the five opt-in frontends emits `Program` + `FunctionSsa` directly and
duplicates four 64-bit / native-ABI surfaces: type layout + static pointer
relocations, per-frontend ABI classifiers, direct `CallOperands` construction,
and target/runtime tables. They return `Code::UNSUPPORTED` on Wasm in M0-M5 and
are migrated in M6.

---

## 8. Roadmap, Milestones, and Milestone Gates

### 8.1 Dependency Graph

```text
M0 (ILP32, VM, CallOperands, Pipeline Split)
  -> M1 (Freestanding wasm32 Single-TU Codegen & WAT)
    -> M2 (Relocatable .o linking v2, Built-in Linker & CLI)
      -> M3 (Hosted wasm32-wasi, Bundled Libc, Sysroot & DWARF)
        |-- M4 (i32 Narrowing, Stackification, Local Coalescing & v128 SIMD)
        |-- M5 (Wasm Proposals: memory64/wasm64, EH setjmp, tail-call, atomics)
        `-- M6 (Additional Frontends: c3, hare, m2, zig, fortran)
```

### 8.2 Repository-Wide Baseline Gate (Every Milestone)

Every milestone M0-M6 must satisfy these gates before closing, followed by
adversarial review and simplification passes run to a fixed point and an update
to this document:

* `python3 scripts/cargo_test.py --features full` passes (debug and `--release`;
  add `--all-features` when opt-in frontends are touched).
* `python3 scripts/feature_combos.py` passes with `-D warnings` (covering
  `--no-default-features`, `--features target-wasm`, `default`, and
  `--all-features`).
* `python3 scripts/snapshots.py --check` passes with zero unintended drift on
  existing native snapshots.
* `python3 scripts/diagnostics_doc.py` and `python3 scripts/long_functions.py`
  pass cleanly.
* `doc/std-conformance.md` and `doc/wasm-codegen.md` are updated; zero open
  critical, high-severity, or miscompile issues remain.

---

### Milestone M0: ILP32 Data Model, VM Parity, `CallOperands` Signatures & Pipeline Split

* **Deliverables**: `Target::Wasm32`/`Wasm32Wasi`, `Arch::Wasm32`,
  `BinaryFormat::Wasm`, `target-wasm` feature, `TargetSet` `u8 -> u16`;
  `ptr_width_bytes()` & `long_width_bytes()` parameterization across `c5` and
  all four ILP32 fixes (Section 2.3); Wasm preprocessor macros & import/export
  attributes; boxed `CallOperands` signature metadata; SSA VM 4-byte relocs +
  32-bit `CODE_BASE` tagging; `ssa::pipeline::optimize_unit(...)` extraction +
  Wasm pass policy; `Code::UNSUPPORTED` guards in `--jit` and non-C frontends.
* **Non-Goals**: No Wasm bytecode emission, no `.wasm` writer/linker, no WASI
  runtime.
* **Gates**:
  1. `an_instruction_is_five_words` (`size_of::<Inst>() == 40`) passes.
  2. Unit tests verify ILP32 `sizeof`/`_Alignof`/struct layouts,
     `size_t`/`ptrdiff_t`/`wchar_t`/`long double` (16B), preprocessor macros,
     4-byte static/TLS relocs, and pointer cast narrowing/zero-extension
     (including high-bit `0x8000_0000` addresses) on `Target::Wasm32`.
  3. SSA VM (`--interp`) runs the freestanding C fixture corpus compiled for
     `Target::Wasm32` with 100% exit-code parity against `fixture_manifest.rs`.
  4. Zero snapshot drift on all existing native targets.
  5. All Repository-Wide Baseline Gates pass, plus adversarial & simplify passes
     to fixed point.

* **Status**: **Complete** (2026-12-13).
  * **Commits**:
    * `6aa42fce86` -- `Target::Wasm32`/`Wasm32Wasi`, `Arch::Wasm32`, `BinaryFormat::Wasm`, `target-wasm` feature, `TargetSet` (`u8 -> u16`), predefines, import/export attributes, and `Code::UNSUPPORTED` guards in JIT and non-C frontends.
    * `f7c5e075d6` -- ILP32 pointer/long width parameterization across `c5`, WebAssembly Basic C ABI (`type_layout.rs`/`abi_classify.rs`), 4-byte static/TLS/UBSan relocations, `long double` out-pointer ABI, and Wasm inline/file-scope asm guards.
    * `3e086b7939` -- `CallOperands::{ret_type_tag, extra_arg_widths}` and `FunctionSsa::extra_param_widths` (preserving `size_of::<Inst>() == 40`), plus ILP32 SSA VM 4-byte relocs, 32-bit tagged code/import/label/return addresses, and `Memory::{ptr_width, read_ptr, write_ptr}` across all VM shims.
    * `9860f74a95` -- Shared `ssa::pipeline::optimize_unit(...)` extraction and Wasm SSA pass policy (`split_crit_edges` at `-O0`/`-O`, Wasm register budgets, skip `agg_parts`/`fma`, `avoid_mulh64` in `divmod_const`, `DispMode::Wasm` in `index_fold`, layout reordering disabled on Wasm).
    * `64c47df31d` -- ILP32 edge-case fixes (`limits.h`, `float128.c` on `__wasm__`, `on_demand.rs` freestanding Wasm compiler-rt filtering, `ZeroRegionPlacement::remap` anchor-based remapping, `object_size_fallback` 32-bit `(size_t)-1`, runtime `offsetof` 32-bit narrowing, unified 32-bit VM code positions, `Terminator::Return(None)` with `ret_agg`, `const_global_fold`/`ipsccp`/`const_expr` 4-byte relocation width) and M0 test suite (`src/c5/tests/wasm.rs`).
  * **Gate Outcomes**:
    * `an_instruction_is_five_words` (`size_of::<Inst>() == 40`): pass.
    * `c5::tests::wasm::`: 11/11 pass, including 1,208 freestanding fixtures running under the Wasm32 SSA VM with 0 mismatches.
    * `scripts/feature_combos.py`: all 23 feature combinations pass under `-D warnings` (`no-default-features`, `no std`, `target-wasm`, `default`, `full`, `all-features`).
    * `scripts/snapshots.py --check`: pass with 0 drift.
    * `scripts/diagnostics_doc.py` and `scripts/long_functions.py`: pass (0 functions past 500 lines).
    * Adversarial + simplify passes ran to fixed point (2 passes): pass 1 caught and fixed 4-byte relocation folding in `const_global_fold`/`ipsccp`/`const_expr`, hosted header filtering in `diag_cases`, and `--all-features --tests` frontend call shapes; pass 2 found 0 remaining issues.

### Milestone M1: Freestanding `wasm32` Single-TU Backend & WAT Listing

* **Deliverables**: `src/c5/codegen/wasm/{mod,abi,encode,cfg,locals,wat}.rs` and
  `emit/{mod,function,inst,arith,mem,call,intrinsic}.rs` (Stage 1
  `i64`-internal); `object/wasm.rs::write_wasm_module` (standalone `.wasm`,
  stack-first linear memory, `table 0` with null slot 0, `name` custom section);
  synthesized `binary128` helpers; `-S` WAT listing integration.
* **Non-Goals**: No multi-TU `.o`, no Wasm linker, no WASI libc, no DWARF, no
  `i32` narrowing or SIMD.
* **Gates**:
  1. **Node.js V8 validation**: 100% of emitted `.wasm` binaries (`-O0` and
     `-O`) pass `WebAssembly.validate` / `new WebAssembly.Module` under `node`
     with zero errors.
  2. **Freestanding execution parity**: `src/c5/tests/wasm32.rs` executes the
     freestanding C fixture corpus under `node` (`WebAssembly.instantiate`) at
     `-O0` and `-O`, matching `fixture_manifest.rs` and `--interp --target=wasm32`
     100%.
  3. **Edge-case suite under `node`**: irreducible CFGs, GNU C computed-goto
     dispatch tables, `NULL` function pointer trap (slot 0), function pointer
     equality, stack overflow trap at address 0, zero `$__stack_pointer`
     traffic in leaf functions (checked in WAT), variadic calls across mixed
     types, >64-arg calls, `__int128`, `long double` (`binary128`), and host
     imports/exports.
  4. **Determinism & WAT snapshots**: Byte-for-byte deterministic `.wasm`/`.wat`
     output; `.wasm32.wat` snapshots checked in and green under
     `scripts/snapshots.py --check`.
  5. All Repository-Wide Baseline Gates pass, plus adversarial & simplify passes
     to fixed point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `b88c3100ae` -- ILP32 pointer-arithmetic 32-bit masking in `compiler/expr.rs` (preserving `expr_fn` function-pointer lineage), 16-byte `VaArgDesc` alignment for `binary128` `long double`, and 4-byte variadic `arg_widths` for unboxed `<=4B` structs on Wasm32 in `irgen/expr/postfix.rs`.
    * `ff662d8feb` -- Complete `no_std + alloc` SSA-to-Wasm 2.0 backend (`src/c5/codegen/wasm/{mod,encode,abi,cfg,locals,wat}.rs`, `emit/{mod,function,inst,arith,mem,call,intrinsic}.rs`), on-demand freestanding `compiler-rt` linking (`divti3.c`, `ti3.c`, `float128.c`), standalone `.wasm` writer (`src/c5/object/wasm.rs`), and `emit_native_reporting` / `-S` WAT listing integration (`src/c5/object/mod.rs`).
    * `68803de136` -- Batched Node.js V8 validation/execution harness, edge-case suite, freestanding corpus parity tests at `-O0` and `-O` (`src/c5/tests/wasm32.rs`), and 6 curated `.wasm32.wat` golden snapshots (`tests/snapshots/wat/`).
  * **Gate Outcomes**:
    * `an_instruction_is_five_words` (`size_of::<Inst>() == 40`): pass.
    * `c5::codegen::wasm::`, `c5::tests::wasm::`, and `c5::tests::wasm32::`: 26/26 pass.
    * Node.js V8 validation (`WebAssembly.validate` + `new WebAssembly.Module`) and execution parity (`WebAssembly.Instance`): **1,182/1,182** freestanding fixtures pass at `-O0` and **1,172/1,172** pass at `-O` with 0 mismatches (alongside 1,208/1,208 under the Wasm32 SSA VM).
    * Edge-case suite under `node`: leaf zero-`$__stack_pointer`, determinism, irreducible CFGs, GNU C computed-goto dispatch tables, `NULL` function pointer slot-0 trap, function pointer equality, stack overflow trap at address 0, variadic mixed-type structs/scalars/`va_copy`, >64-arg (70-arg) calls, `__int128` + `long double` (`binary128`), host imports/exports/priority constructors, 63-bit bitfields, `_Alignas(64)` + `alloca`, 3-cycle parallel phi copies, `clrsb`, and `__builtin_frame_address(0)/(1)`.
    * Curated `.wasm32.wat` golden snapshots (`fib`, `duff_switch_into_loop`, `inline_switch_jump_table`, `computed_goto_const_static_table`, `struct_by_value_return`, `indirect_call_through_global_fn_ptr`): checked in, valid WAT syntax, and green under `scripts/snapshots.py --check` (0 drift across 1,864 native snapshots).
    * `scripts/feature_combos.py`: all 23 feature combinations pass under `-D warnings` (including `no default features`, `no std, every other feature`, `target-wasm`, `native-emit`, `listing`, `full`, and `all features`).
    * `cargo clippy --lib --tests --features full -- -D warnings`, `scripts/diagnostics_doc.py`, and `scripts/long_functions.py` (0 functions past 500 lines): all pass.
    * Adversarial + simplify passes ran to fixed point (2 passes): pass 1 fixed `has_indirect_call` empty-table emission, `v128.load`/`v128.store`/`v128.const 0` ABI vectors, single-precision `IntToFp`/`UIntToFp` conversion, `is_div32` sign-extension, backward pure-instruction liveness filtering for dead `-O` `ImmCode`s, 63-bit/0-bit bitfield overflow, `__builtin_frame_address(N > 0) -> 0`, computed-goto unreachable target retention, `resolve_binding_callee` fallback, LEB128 shift guards, and shared store/slot/div32 helpers; pass 2 eliminated dead store/call-result Wasm locals via `has_use`, fixed WAT `(data ...)` literal syntax, and cleaned all 12 lib + 13 test clippy lints; pass 3 verified 0 remaining issues.

### Milestone M2: Relocatable `.o` (`linking` v2), Built-in Wasm Linker & CLI

* **Deliverables**: `linking` v2 relocatable `.o` writer in `object/wasm.rs`
  (5-byte padded LEB128 relocs); `linker/wasm_object.rs` parser; `ar(5)` `\0asm`
  member indexing in `linker/archive.rs`; `linker/wasm_link.rs` (`--gc-sections`,
  type dedup, `table 0` merge, stack-first memory layout, `__wasm_call_ctors`,
  reloc patching); CLI flags (`--target=wasm32*`, `-c`, `.o`/`.a`, `--export`,
  `--export-all`, `--no-entry`, `--import-memory`, `--initial-memory`,
  `--max-memory`, `--stack-size`, `.wasm` extension without `chmod +x`);
  on-demand `EMBEDDED_COMPILER_RT` compilation to Wasm `.o`.
* **Non-Goals**: No WASI libc (`stdio`/heap) or DWARF `.debug_*`.
* **Gates**:
  1. Every `-c` `.o` validates under `node` (`WebAssembly.validate`) and round-trips
     through `linker/wasm_object.rs`.
  2. Multi-TU C + `.a` archive linking tests (`tests/cli_wasm_linker.rs`) build,
     validate, and execute under `node` covering strong/weak/common/local/hidden
     symbols, duplicate/undefined diagnostics, `--gc-sections` size reduction,
     `__wasm_call_ctors` priority order, and cross-TU function pointer equality.
  3. Optional cross-toolchain interop tests (when `wasm-ld` / `clang` are
     present) verify bidirectional linking (`badc .o` -> `wasm-ld` and
     `clang .o` -> `badc` linker).
  4. `tests/cli_reproducible_smoke.rs` extended for `wasm32` multi-TU builds.
  5. All Repository-Wide Baseline Gates pass, plus adversarial & simplify passes
     to fixed point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `31361d5b5e` -- Relocatable `linking` v2 `.o` emission (`src/c5/codegen/wasm/reloc.rs`, 5-byte padded LEB128 encoders/patchers in `encode.rs`, reloc-aware lowering in `mod.rs`/`emit/`, `write_wasm_relocatable` + `--import-memory`/`--max-memory` support in `object/wasm.rs`), `linking` v2 object parser & `ar(5)` symbol extractor (`src/c5/linker/wasm_object.rs`), built-in WebAssembly static linker (`src/c5/linker/wasm_link.rs`), and crate exports (`object.rs`, `linker/mod.rs`, `c5/mod.rs`, `lib.rs`).
    * `ed7505b9e0` -- CLI WebAssembly linking driver (`src/cli/native_link.rs`, `compile.rs`), `ar(5)` `\0asm` member indexing (`inputs.rs`), default `.wasm` output path without `+x` (`paths.rs`), and Wasm linker flags (`--export`, `--no-entry`, `--gc-sections`, `--import-memory`, `--initial-memory`, `--max-memory`, `--stack-size`, `-Wl,-z,stack-size=`, `--allow-undefined` in `args.rs`/`usage.rs`).
    * `7502e20e18` -- End-to-end Wasm linker, archive, CLI flag, Clang interop, and adversarial edge-case suite (`tests/cli_wasm_linker.rs`) plus multi-TU `wasm32` determinism test (`tests/cli_reproducible_smoke.rs`).
  * **Gate Outcomes**:
    * `tests/cli_wasm_linker.rs` (10/10 pass under Node.js V8): relocatable `-c` `.o` validation + `parse_wasm_object` round-trip + `wasm_archive_symbols`, multi-TU globals/statics/TLS/function-pointer equality at `-O0` and `-O`, `badc --ar rcs` + `--ar -o` + `-L`/`-l` + `--start-group`/`--end-group` + `--whole-archive`, strong/weak override + weak-undefined null/trap-stub + duplicate/undefined errors, cross-TU `__wasm_call_ctors` priority ordering, `--gc-sections` dead code & 8 KiB data removal, on-demand freestanding `compiler-rt` (`__int128` + `long double`), all CLI flags (`--export`, `--export-all` + `visibility("hidden")`, `--no-entry`, `--import-memory`, `--initial-memory`, `--max-memory`, `-Wl,-z,stack-size=`, `--allow-undefined`, `.wasm` extension without `+x`, ELF mismatch error), bidirectional `/usr/bin/clang --target=wasm32 -O1 -c` + `badc` linking and execution under Node.js V8, and adversarial edge cases (direct conditional weak-undef call, function alias, conflicting host imports, data-symbol `--entry`, truncated/count-overflow `.o` fuzz cases).
    * `tests/cli_reproducible_smoke.rs` (9/9 pass): multi-TU `wasm32` `-c` `.o`, `.a`, and `--gc-sections` `.wasm` builds are byte-for-byte identical across `-j1` and `-j4`.
    * `an_instruction_is_five_words` (`size_of::<Inst>() == 40`): pass; lib `wasm` + `wasm32` (25/25 pass, including 1,182 `-O0` and 1,172 `-O` freestanding corpus parity); CLI `--bin badc` unit tests (88/88 pass).
    * `cargo clippy --all-targets --features full -- -D warnings`: 0 warnings; `scripts/feature_combos.py`: all 23/23 feature combinations pass under `-D warnings`; `scripts/long_functions.py` (0 functions past 500 lines), `scripts/diagnostics_doc.py`, `scripts/snapshots.py --check` (0 drift), ASCII-only (0 non-ASCII), and comment-to-code ratio (0.0488 < 0.10): all pass.
    * Adversarial + simplify passes ran to fixed point: fixed `cfg.export_all` leaking `visibility("hidden")` functions into relocatable `.o` exports, eliminated `dummy_opts` in `assign_indices_and_table` / `patch_and_emit` so direct conditional calls to weak-undefined functions emit `unreachable` trap stubs instead of panicking on `import_map`, added conflicting host import signature rejection, added data-symbol `--entry` rejection, added count-vs-payload bounds and 5-byte LEB128 overflow guards in `wasm_object.rs`, removed unchecked map indexing in `wasm_link.rs`, and cleaned all 6 clippy lints.

### Milestone M3: Hosted `wasm32-wasi`, Bundled Libc, External Sysroot & DWARF

* **Deliverables**: `#ifdef __wasi__` `_start` in `libc/lib/runtime.c`;
  `libc/lib/wasi_libc.c` reusing existing `*_ext.c`; `--sysroot` `wasm32-wasi`
  paths in `src/cli/paths.rs`; Wasm DWARF custom sections (`.debug_info`,
  `.debug_abbrev`, `.debug_line`, `.debug_str`, `DW_OP_WASM_location`) under `-g`.
* **Non-Goals**: Non-WASI POSIX features (signals, fork, sockets), `setjmp`
  (M5), Wasm SIMD (M4).
* **Gates**:
  1. **Full hosted fixture parity via `node:wasi`**: Add `wasm32_wasi` runner
     to `fixture_manifest.rs` / `fixture_tables.rs`; run the full portable
     hosted C fixture corpus (`argv`, `environ`, `stdin`/`stdout`/`stderr`, file
     IO, `malloc`, `printf`/`scanf`, `qsort`, `strtod`, `c4.c`) under
     `node --no-warnings` (`node:wasi` Preview 1) at `-O0` and `-O`, matching
     expected exit codes 100%.
  2. **Differential fuzzing**: Extend `scripts/csmith_fuzz.py` with
     `--target=wasm32-wasi` running under `node:wasi` vs. native reference and
     `-O0` vs. `-O`; >= 500 clean csmith cases + `shape_fuzz.py` shapes with 0
     miscompiles, 0 validation failures, and 0 crashes.
  3. **DWARF gate**: `-g` output validates under `node`, passes structural DWARF
     checks (and `llvm-dwarfdump --verify` when installed), and maps traps to
     source file/line.
  4. **Docs & baseline gates**: Update `doc/native-compilation.md`,
     `doc/getting-started.md`, `doc/std-conformance.md`, and `doc/wasm-codegen.md`;
     all Repository-Wide Baseline Gates pass, plus adversarial & simplify passes
     to fixed point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `0d346f0da9` -- Bundled WASI headers (`src/c5/headers.rs`, `libc/include/*` with `__wasi__` layouts and guards) and WebAssembly memory builtins (`__builtin_wasm_memory_size`, `__builtin_wasm_memory_grow`).
    * `968cd478ef` -- Hosted WASI Preview 1 `_start` startup in `libc/lib/runtime.c`, modular bundled WASI Preview 1 libc (`libc/lib/wasi_{libc,stdio,math,time}.c`), widened portable `*_ext.c` / `pattern.c` helpers, and on-demand registration (`src/c5/runtime.rs`, `src/c5/linker/on_demand.rs`).
    * `3d01e66c97` -- DWARF 4 custom section emitter (`src/c5/codegen/wasm/debug.rs`), relocatable `.debug_*` emission/parsing/merging/tombstoning/`--strip-debug` (`object/wasm.rs`, `linker/wasm_object.rs`, `linker/wasm_link.rs`), hosted WASI & external `--sysroot` driver (`src/cli/native_link.rs`), cross-TU signature thunks, cached on-demand pools, WASI destructor registration, over-aligned `.bss`/`.tbss` padding, anchored negative-addend relocs, `TABLE_INDEX_I32_ADDEND`, `binary128` fallback signatures, and Clang `__main_argc_argv` / `__main_void` aliasing.
    * `972861eda4` -- Hosted WASI, DWARF trap-to-line, and `c4.c` self-host tests (`src/c5/tests/wasi.rs`), end-to-end CLI WASI tests (`tests/cli_wasi.rs`), `wasm32-wasi` determinism smoke test (`tests/cli_reproducible_smoke.rs`), and `--target=wasm32-wasi` support in `scripts/csmith_fuzz.py` and `scripts/shape_fuzz.py`.
  * **Gate Outcomes**:
    * Hosted fixture corpus parity under `node:wasi` (`src/c5/tests/wasi.rs`): **1,502/1,502** hosted fixtures pass at `-O0` and **1,503/1,503** pass at `-O` with 0 mismatches; `file_io.c`, `getenv_value.c`, and **`c4.c` self-hosting `c4_selfhost_hello.c`** pass at `-O0` and `-O`.
    * Differential fuzzing: `scripts/csmith_fuzz.py --target=wasm32-wasi` ran **650 cases** (559 clean vs. Clang `wasm32-wasi` reference under `node:wasi`, 91 non-terminating reference timeouts) with **0 findings, 0 miscompiles, 0 V8 validation errors, and 0 SSA failures**; `scripts/shape_fuzz.py --target=wasm32-wasi` ran all **11 generators** (including cross-compiler `clang` + `badc` `calls`) with **0 differences**.
    * DWARF 4 gate (`wasm_dwarf_standalone_reloc_linked_and_trap_line_mapping` and `wasi_cli_debug_info_and_strip_debug`): standalone and multi-TU `-g` `.wasm` modules validate under V8, parse cleanly via `dwarf_read::read` with `DW_OP_WASM_location` (`0xED 0x00`), strip cleanly under `--strip-debug`, and map a live V8 `RuntimeError: unreachable` trap PC back to exact source file and line.
    * CLI WASI & determinism (`tests/cli_wasi.rs` 6/6, `tests/cli_wasm_linker.rs` 10/10, `tests/cli_reproducible_smoke.rs` 10/10, `--bin badc` 88/88, lib Wasm/WASI/header tests 54/54): all pass; `an_instruction_is_five_words` (`size_of::<Inst>() == 40`) passes.
    * Docs & baseline gates: `doc/getting-started.md`, `doc/native-compilation.md`, `doc/std-conformance.md`, and `doc/wasm-codegen.md` updated; `cargo clippy --all-targets --features full -- -D warnings` (0 warnings), `scripts/feature_combos.py` (23/23 feature combinations under `-D warnings`), `scripts/long_functions.py` (0 functions past 500 lines), `scripts/diagnostics_doc.py`, `scripts/snapshots.py --check` (1,864 fixtures, 0 drift), ASCII-only, and per-file comment-to-code ratio (< 0.10): all pass.
    * Adversarial + simplify passes ran to fixed point: fixed `realloc`/`aligned_alloc` 32-bit `size_t` overflow and prefix sizing in `wasi_libc.c`, `fmt_hexfloat` `%.0a` tie-to-even and `fmt_decfloat` bounds in `wasi_stdio.c`, `-u` (`options.required`) GC root and `WasmLinkItem::Object(Box<WasmObject>)` boxing in `wasm_link.rs`, `TABLE_INDEX_I32_ADDEND` vs. Clang `TABLE_INDEX_I32` slot overwrite, DWARF dead/overridden function `u32::MAX` tombstone and overflow-safe reloc bounds check in `apply_debug_relocs`, `long double` 16-byte `DW_TAG_base_type` in `debug.rs`, and strict constant-0 memory index validation in `emit/intrinsic.rs`.

### Milestone M4: `i32` Narrowing, Stackification, Local Coalescing & `v128` SIMD

* **Deliverables**: Stage 2 `locals.rs` (`compute_high_observed` `i32`
  narrowing, single-use same-block stackification + `local.tee`, liveness local
  coalescing); `emit/simd.rs` for Wasm 2.0 `0xFD` `v128` SIMD under `-msimd128`;
  `passes::vectorize` hookup for 16-byte `v128`.
* **Gates**:
  1. Full `wasm32_wasi` fixture corpus + >= 1,000 csmith cases (`-O0` vs. `-O`
     vs. `-O -msimd128` vs. reference) pass under `node:wasi` with 0 miscompiles
     and 0 validation errors.
  2. Measured against M3 baseline on the fixture corpus and `tests/perf/`:
     * >= 25% reduction in emitted `.wasm` code section bytes at `-O`.
     * >= 40% reduction in declared function locals.
     * >= 20% runtime speedup in `node` on integer/pointer benchmarks, plus
       measurable SIMD speedup under `-msimd128`.
  3. Audited `.wasm32.wat` snapshot diffs; all Repository-Wide Baseline Gates +
     adversarial & simplify passes to fixed point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `cd76999c15` -- `-msimd128` / `-mno-simd128` CLI flag plumbing (defining `__wasm_simd128__ = 1`, rejected on non-Wasm targets), shared Wasm 2.0 `v128` SIMD op table (`src/c5/wasm_simd.rs`, 49 rows under `WASM_BASE = 3 << 16`), 16-byte `v128` vectorizer hookup (`passes/vectorize/{mod,loop_vec,target_ops}.rs`, `ssa/vector_slots.rs::run_for_target`, `ssa/pipeline.rs` gating), `ParamEntry::seed_param_refs` on Wasm (`irgen/function.rs`), and 32-bit `LoadKind::U32` pointer-aliasing fix (`ssa/alias.rs`).
    * `8fc07b6603` -- Stage 2 Wasm32 optimizations (`compute_wasm_high_observed` `i32` narrowing, direct read-only Wasm param reuse, expression-tree stackification, `BlockLiveness` interference-graph local coalescing with phi/copy/noop-extend/narrowed `And(-1)` coalescing, lazy on-demand scratch locals, `local.tee` peephole, `br_if` phi-move folding, comparison inversion, `i32.shl` power-of-two addressing, `i32.eqz`/`i64.eqz`), Wasm 2.0 `0xFD` `v128` SIMD lowering (`emit/simd.rs`) and WAT disassembly (`wat.rs`), and audited refreshed `.wasm32.wat` golden snapshots (`tests/snapshots/wat/`).
    * Follow-up test/docs commit -- M4 SIMD/autovec/SLP/GNU-vector/gating and nested-scratch adversarial tests (`src/c5/tests/wasm32.rs`), 3-mode (`-O0`, `-O`, `-O -msimd128`) freestanding and hosted WASI corpus sweeps (`src/c5/tests/{wasm32,wasi}.rs`), `scripts/csmith_fuzz.py --leg simd128`, `doc/native-compilation.md` updates, and this completion record.
  * **Gate Outcomes**:
    * **Corpus parity under Node.js V8 (`-O0`, `-O`, `-O -msimd128`)**: freestanding `wasm32` passed **1,197/1,197** (`-O0`), **1,197/1,197** (`-O`), and **1,197/1,197** (`-O -msimd128`) with 0 mismatches; hosted `wasm32-wasi` passed **1,520/1,520** (`-O0`), **1,534/1,534** (`-O`), and **1,534/1,534** (`-O -msimd128`) with 0 mismatches; `wasm32_simd128_autovec_slp_gnu_vectors_and_gating` verified zero `0xFD` opcodes without `-msimd128` and full `v128` auto-vectorization, SLP, and 8-/16-/32-byte GNU vectors with `-msimd128`.
    * **Differential fuzzing**: `scripts/csmith_fuzz.py --target=wasm32-wasi` ran **1,500 cases** (750 `default` + 750 `simd128`; **1,311 clean executions** against Apple clang 21.0.0 at `-O0`/`-O` with `--verify-ssa`, 189 non-terminating reference timeouts) with **0 findings, 0 miscompiles, and 0 V8 validation errors**; `scripts/shape_fuzz.py --target=wasm32-wasi --count 25` ran all **11 generators** (268 agree) with **0 differences**.
    * **Measured against M3 baseline (`wasm32-wasi -O`, Node.js V8)**:
      * Fixture corpus (279 compiled units from first 300 fixtures): `.wasm` code bytes `250,925 B -> 149,373 B` (**-40.5%**, gate >= 25%); declared locals `21,606 -> 1,526` (**-92.9%**, gate >= 40%). Under `-O -msimd128`: `149,061 B` (**-40.6%**), `1,542` locals (**-92.9%**).
      * `tests/perf/` suite (15 benchmarks): `.wasm` code bytes `36,617 B -> 20,556 B` (**-43.9%** at `-O`; `20,798 B`, **-43.2%** at `-O -msimd128`); declared locals `3,264 -> 290` (**-91.1%** at `-O`; `298`, **-90.9%** at `-O -msimd128`); runtime geomean speedup **1.50x (-33.5% time, gate >= 20%)** at `-O` with zero regressions (`horner` 2.90x, `nbody` 2.68x, `munchausen` 1.91x, `sudoku` 1.74x, `fannkuch` 1.66x, `crc32` 1.64x, `spectral_norm` 1.40x, `fib` 1.39x, `adler32` 1.26x, `blake2b` 1.25x, `binary_trees` 1.23x, `qsort` 1.20x, `sieve` 1.17x, `mandelbrot` 1.11x, `nqueens` 1.11x) and **1.53x (-34.5% time)** at `-O -msimd128` (`sieve` 1.51x, `fannkuch` 1.83x, `nbody` 2.99x).
      * Dedicated SIMD128 microbenchmarks (`-O -msimd128` vs. `-O`, identical V8 checksum): `saxpy_f32` **3.95x**, `sum_i32` **3.98x**, `blend_i32` **5.40x**, `sum_u8` **9.64x**.
    * **Baseline gates**: `an_instruction_is_five_words` (`size_of::<Inst>() == 40`), `cargo clippy --all-targets --features full -- -D warnings` (0 warnings), `scripts/feature_combos.py` (23/23 feature combinations including `no default features` and `no std, every other feature`), `scripts/long_functions.py` (0 functions past 500 lines), `scripts/diagnostics_doc.py`, `scripts/snapshots.py --check` (1,864 fixtures + 6 audited `.wasm32.wat` snapshots, 0 drift), `tests/cli_wasm_linker.rs` (10/10), `tests/cli_wasi.rs` (6/6), `tests/cli_reproducible_smoke.rs` (10/10), and `--bin badc` (88/88) all pass.
    * **Adversarial & simplify passes (to fixed point)**: fixed `simd.rs::sve_row` range check (`(SVE_BASE..WASM_BASE).contains(&op)`), fixed `i64x2.extend_low_i32x4_u` (`0xC9`) and `v128.bitselect` operand order verified live against V8, fixed tree-inlined scratch-local clobbering in `emit_mulh64`, `emit_udiv128`, `emit_atomic_rmw`, `emit_atomic_cas`, and `emit_atomic_cas16` (evaluate all operands onto the stack before writing scratch locals), added 8-byte `VecConst` (`ValType::F64`) and `vector_slots::run_for_target` Wasm guard eliminating all 8-byte vector skips, added `-O0 -msimd128` `Inst::Simd` lowering via shared `emit_simd_core`, audited all 6 WAT snapshots to catch and eliminate narrowed `i32.const -1; i32.and` self-masks, and cleaned all clippy lints.

### Milestone M5: Extended Wasm Proposals & `wasm64`

* **Deliverables**: `Target::Wasm64`/`Wasm64Wasi` (`memory64`, 10-byte relocs),
  `-mtail-call` (`return_call`/`return_call_indirect`), `-fwasm-exceptions`
  (`setjmp`/`longjmp` via `try_table`/`throw`), `-matomics` (`0xFE` atomics,
  shared memory, `$__tls_base` + `__wasm_init_tls`).
* **Gates**:
  1. Each flag-gated feature validates and executes under `node` (V8 supports
     `memory64`, `tail-call`, `exceptions`, and `threads`/`SharedArrayBuffer`),
     and never emits post-2.0 opcodes when its CLI flag is off.
  2. `setjmp`/`longjmp` fixtures, 1,000,000-step mutual tail-recursion test,
     atomic RMW/CAS + TLS init tests, and `wasm64` fixture corpus all pass.
  3. All Repository-Wide Baseline Gates + adversarial & simplify passes to fixed
     point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `79f023e4f5` -- `Target::Wasm64`/`Wasm64Wasi` (`Arch::Wasm64`, LP64 data model, `memory64` + `table64`, 10-byte padded LEB128 and 8-byte data relocs, 64-bit DWARF 4 with `R_WASM_FUNCTION_OFFSET_I64`, WASI Preview 1 32-bit host-ABI thunks in `libc/lib/{runtime,wasi_libc,wasi_time}.c`, `irgen` hidden-`sret` target fix), `-mtail-call` (`return_call`/`return_call_indirect` with multi-hop `-O` return-chain tracing), `-fwasm-exceptions` (`setjmp.h`, Tag section 13, `try_table`/`throw`, pre-split continuation blocks, cross-TU `EVENT` linking), `-matomics` (`0xFE` atomic ops/fence, shared memory limits, `$__tls_base`/`$__tls_size`/`$__tls_align`, passive `.tdata` template, synthesized `__wasm_init_tls(ptr)`), and CLI flag plumbing.
    * `befcac36a2` -- Extended Wasm & `wasm64` unit/corpus suites (`src/c5/tests/wasm_ext.rs`), end-to-end CLI integration tests (`tests/cli_wasm_ext.rs`), `wasm64-wasi` extended-flag determinism check (`tests/cli_reproducible_smoke.rs`), and documentation updates (`doc/getting-started.md`, `doc/native-compilation.md`, `doc/std-conformance.md`, and this completion record).
  * **Gate Outcomes**:
    * **Flag gating (`wasm_flag_gating_default_emits_pure_wasm2`)**: default `wasm32` emits pure WebAssembly 2.0 (no Tag section 13, no DataCount section 12, no `return_call`/`try_table`/`throw`/`atomic.*`/`shared`/`__tls_base`), `setjmp` without `-fwasm-exceptions` and lock-free 16-byte CAS under `-matomics` fail with `Code::UNSUPPORTED`, mixing `wasm32`/`wasm64` objects fails with `Code::LINK`, and non-Wasm targets reject `-mtail-call`, `-fwasm-exceptions`, and `-matomics`.
    * **Feature suites under Node.js V8**:
      * `-mtail-call`: 1,000,000-step direct mutual recursion, 400,000-step indirect `return_call_indirect`, `LocalAddr` safety guard, and 500,000-step multi-TU tail recursion pass at `-O0` and `-O` on `wasm32` and `wasm64`.
      * `-fwasm-exceptions`: adversarial suite (recursive frames, multi-site, `longjmp(env, 0) == 1`, negative codes widened to `long`, `alloca` SP restoration, Phi merges), 10 repository `setjmp`/`longjmp` fixtures (8 freestanding + 2 hosted WASI64), and multi-TU cross-object `setjmp`/`longjmp` pass at `-O0` and `-O` on `wasm32`, `wasm64`, and `wasm64-wasi`.
      * `-matomics`: all 1/2/4/8-byte `0xFE` atomic loads/stores/RMW/CAS + `atomic.fence`, standalone and multi-TU per-thread TLS isolation via `__wasm_init_tls(ptr)` and `$__tls_base` switching pass on `wasm32` and `wasm64`.
      * `wasm64` LP64 ABI, linking, DWARF & Clang interop: LP64 `sizeof`/varargs/`table64`/`alloca`/`memory.grow`/`v128` SIMD, multi-TU linking with `--gc-sections` and `ar(5)` archives, `long double` `%Lf`, `wasm64-wasi -g` DWARF verified by `llvm-dwarfdump --verify` and stripped cleanly by `--strip-debug`, all 5 extended flags combined (`-O -g -msimd128 -mtail-call -fwasm-exceptions -matomics`), and **Clang `--target=wasm64 -O2 -c` cross-object linking & execution under V8** all pass.
    * **Full `wasm64` & `wasm64-wasi` corpus parity under Node.js V8**:
      * Freestanding `wasm64`: **1,213/1,213** (`-O0`), **1,213/1,213** (`-O`), and **1,213/1,213** (`-O -msimd128`) with 0 mismatches.
      * Hosted `wasm64-wasi`: **1,549/1,549** (`-O0`) and **1,569/1,569** (`-O`) with 0 mismatches.
    * **Baseline gates**: `an_instruction_is_five_words` (`size_of::<Inst>() == 40`), `cargo clippy --all-targets --features full -- -D warnings` (0 warnings), `scripts/feature_combos.py` (23/23 feature combinations under `-D warnings`), `scripts/long_functions.py` (0 functions past 500 lines), `scripts/diagnostics_doc.py`, `scripts/snapshots.py --check` (1,864 fixtures + 6 `.wasm32.wat` snapshots, 0 drift), `tests/cli_wasm_ext.rs` (2/2), `tests/cli_wasi.rs` (6/6), `tests/cli_wasm_linker.rs` (10/10), `tests/cli_reproducible_smoke.rs` (11/11), and `--bin badc` (88/88) all pass.
    * **Adversarial & simplify passes (to fixed point)**: fixed `irgen/{function,expr/postfix}.rs` hidden-`sret` target match for `Wasm64`/`Wasm64Wasi`, added scalar <-> `v128` handling in `FuncEmitter::emit_convert` with dedicated non-overlapping `scratch_f32`/`scratch_f64` slots for forwarded scalar-to-vector inserts, added multi-hop `Phi`+`Jmp` return-chain tracing (`resolve_tail_return_target`) and shared `unwrap_tail_noop` helper in `emit/function.rs`, added `setjmp_sites.is_empty()` guard to `emit_tail_ext`, fixed signed `i64.extend_i32_s` widening of `setjmp` return values into `i64` locals, upgraded Wasm DWARF 4 (`debug.rs`, `object/wasm.rs`, `wasm_link.rs`) to 8-byte `addr_size`, LP64 `long`/pointer sizes, and `R_WASM_FUNCTION_OFFSET_I64` on `wasm64` (verified with `llvm-dwarfdump --verify`), and cleaned all clippy lints.

### Milestone M6: Additional Frontends (`c3`, `hare`, `m2`, `zig`, `fortran`) on `wasm32`

* **Deliverables**: Migrate all five frontends' four duplicated surfaces
  (Section 7.3) to `target.ptr_width_bytes()`, `Arch::Wasm32`, exact
  `CallOperands`, and WASI bindings; lift `Code::UNSUPPORTED` guards.
* **Gates**:
  1. Per-frontend Wasm smoke tests validate and run under `node` / `node:wasi`
     with stdout/exit-code parity against native runs.
  2. Cross-language linking tests link `c5` `.o` with each frontend's `.o` via
     `badc`'s Wasm linker and run under `node`.
  3. `doc/additional-frontends.md` updated; all Repository-Wide Baseline Gates
     pass under `--all-features`, plus adversarial & simplify passes to fixed
     point.

* **Status**: **Complete** (2026-12-14).
  * **Commits**:
    * `511ad3504e` -- Shared Wasm linker and CLI helpers (`sym_fallback_sig` 64-bit pointer width, external weak runtime global emission, `link_wasm_bytes_with_prebuilt`, `refuse_in_process_wasm_target`), direct mixed C + Hare CLI linking, and full `wasm32`/`wasm32-wasi`/`wasm64`/`wasm64-wasi` support for Hare (`src/hare/`, `src/cli/{hare,hare_build,args,inputs,options,compile}.rs`) and Modula-2 (`src/m2/`, `src/cli/m2.rs`).
    * `84ad3d3be9` -- Full `wasm32`/`wasm32-wasi`/`wasm64`/`wasm64-wasi` support for C3 (`src/c3/`, `src/cli/c3.rs`), Zig (`src/zig/`, `src/cli/zig.rs`), and Fortran (`src/fortran/`, `src/cli/fortran.rs`), including target-width types (`usz`/`usize`/`CLong`/`c_long`/`c_size_t`/`TYPE(C_PTR)`), WebAssembly Basic C ABI aggregate classification, exact `CallOperands` widths/overflow/return tags, WASI libc import lowering, DWARF pointer widths, and built-in Wasm static linking.
    * Follow-up test/docs commit -- Updated `src/c5/tests/wasm.rs` (`wasm_jit_rejects_and_frontends_emit_wasm_objects` across all 4 Wasm targets and all 5 frontends), comprehensive Node.js V8 / `node:wasi` integration suite (`tests/cli_wasm_frontends.rs`, 9 tests), `Cargo.toml` test manifest entries (`cli_wasm_ext`, `cli_wasm_frontends`), and documentation updates (`doc/additional-frontends.md`, `doc/native-compilation.md`, and this completion record).
  * **Gate Outcomes**:
    * **Per-frontend WebAssembly execution & C interop under Node.js (`tests/cli_wasm_frontends.rs`, 9/9 pass)**:
      * Freestanding `wasm32 --no-entry` modules validated and invoked directly via `WebAssembly.Instance` for all 5 frontends (`hare`, `m2`, `c3`, `zig`, `fortran`).
      * Hosted `wasm32-wasi` and `wasm64-wasi` executables (at both `-O0` and `-O --verify-ssa`) with bidirectional C + frontend `.o` cross-language linking across all 5 frontends: scalars, pointers, single-leaf vs. multi-field structs, `int128`/`i128`, `f128`, `extern union`, `COMPLEX(4)`/`COMPLEX(8)`, `TYPE(C_PTR)` in `BIND(C)` structs, `argv` stride, preopened WASI file I/O, constructors/destructors (`@init`/`@fini`/`FINALLY`), interfaces/`any`, `@errorName`/`@tagName`, `CONTAINS` static-link thunks, `NAMELIST`, custom Wasm host imports (`extern "myhost"`), `--c3-test` and `--zig-test` runners, `>64` parameter overflow, freestanding `@panic` traps, and `--jit`/`--interp` CLI rejections.
      * **6-language polyglot archive + DWARF + GC test**: C + Hare + Modula-2 + C3 + Zig + Fortran compiled with `-g` for `wasm32-wasi`, archived into `ar(5)` `libpoly.a`, linked with `-g -O --gc-sections`, executed under `node:wasi` (`all5=42`), and verified error-free by `llvm-dwarfdump --verify`.
    * **Baseline gates (`--all-features`)**:
      * `an_instruction_is_five_words` (`size_of::<Inst>() == 40`): pass.
      * `cargo clippy --all-targets --all-features -- -D warnings`: 0 warnings.
      * `scripts/feature_combos.py`: **23/23** feature combinations pass under `-D warnings` (including `no default features`, `no std, every other feature`, each frontend individually, and `all features`).
      * `scripts/long_functions.py`: 0 functions past 500 lines.
      * `scripts/diagnostics_doc.py`: clean.
      * `scripts/snapshots.py --check`: 1,864 fixtures, 0 drift.
      * Unit & CLI suites: `--all-features --lib` (1,002/1,002 across `an_instruction_is_five_words`, `c5::tests::wasm`, `hare`, `m2`, `c3`, `zig`, `fortran`), `--all-features --bin badc` (89/89), `cli_wasm_frontends` (9/9), `cli_wasi` (6/6), `cli_wasm_ext` (2/2), `cli_wasm_linker` (10/10), and all 5 native frontend CLI suites (`cli_c3` 19/19, `cli_fortran` 12/12, `cli_hare_smoke` 19/19, `cli_modula2` 22/22, `cli_zig` 22/22) all pass with zero regressions.
    * **Adversarial & simplify passes (to fixed point)**: fixed `wasm_export_name` propagation for exported functions in Hare (`src/hare/lower/data.rs`) and Modula-2 (`src/m2/irgen.rs`) so `--no-entry` modules export them cleanly; added `--interp` 32-bit target rejection in `src/cli/m2.rs`; fixed `parse_wasm_object(&bytes, first)` and `Target::id_str()`/`HareError::render_with_sources` in CLI drivers; replaced tuple type in Fortran `rewrite_wasm_libc_calls` with `ResolvedLibc` for `clippy::type_complexity`; deduplicated Wasm relocatable-object linking and `--jit`/`--interp` rejection across `src/cli/{native_link,m2,c3,zig,fortran}.rs` via `link_wasm_bytes_with_prebuilt` and `refuse_in_process_wasm_target`.

### Post-M6 Profiling & Optimization Pass

* **Scope**: Profiled emitted `wasm32-wasi` code quality, Node.js V8 runtime across all 19 `tests/perf/` benchmarks, and compiler/linker latency and scaling (`N = 50..500` functions, `M = 80` TUs, and multi-frontend links), then optimized the dominant inefficiencies and ran adversarial and simplify passes to fixed point.
* **Key Optimizations**:
  * **Backend `Ext32` + `Ranges` Narrowing & Peepholes (`src/c5/codegen/wasm/`)**: added forward optimistic 32-bit sign/zero-extension analysis (`compute_ext32`) with lazy `value_range::Ranges` enrichment (`order.len() <= 512`, skipped under `has_setjmp`) to narrow 32-bit shifts (`Shru`/`Shr`/`Shl`, `ShiftOp`), int-to-float casts (`f{32,64}.convert_i32_{s,u}`), `Bz`/`Bnz`/`Select` condition tests, and integer comparisons (`is_wasm_cmp32`); extended `emit_cond_i32` to drop redundant `i32.const 0; i32.ne` / `Ugt(x, 0)` and emit `i32.eqz` / `i64.eqz` for `Eq`/`Ule(x, 0)`; folded single-use `tree_inline` `LocalAddr` frame offsets into `memarg.offset`; propagated `direct_param_ref` through narrowed `And(-1)` masks; wired `--dump-ssa` for Wasm targets.
  * **Algorithmic Scaling (`locals.rs`, `wasm/mod.rs`, `emit/function.rs`)**: reduced `compute_tree_inline` from `O(B^2)` to `O(B)` via per-block live/mem-trap prefix sums, `try_coalesce` to `O(words + deg(rb))` via set-bit iteration, coloring to `O(1)` via `class_color`, jump-table deduplication to `BTreeMap`, symbol/variable/export lookups to pre-indexed `UnitSymIndex` and `vars_by_fn_pc`, and reused `FuncLiveness` across `collect_imports` and `build_layout`.
  * **Lazy Parallel On-Demand Linking & `float128` Decoupling (`linker/{on_demand,wasm_link}.rs`, `wasm/mod.rs`, `libc/lib/wasi_{libc,stdio,math}.c`)**: added conservative file-scope `CandidateSyms::scan` and per-member lazy compilation (`LazyOnDemandMember` with `std::thread::scope` parallel rounds, `LazyRtMember` thread-local pool for freestanding `pull_compiler_rt`, removing unused `compiler_rt.c` from Wasm pools), and replaced implicit `(double)` / `(long double)` compiler-rt calls in `wasi_stdio.c` and `wasi_math.c` with shared IEEE-754 binary128 <-> binary64 helpers (`__wasi_ldbl_to_f64` / `__wasi_f64_to_ldbl` in `wasi_libc.c`) so `printf` and `libm` no longer drag `float128.c` into every WASI executable.
* **Measured Before vs. After (`wasm32-wasi -O`, release `badc`, Node.js V8)**:
  * **Total `.wasm` code size (19 `tests/perf/` benchmarks)**: `2,549,718 B -> 1,541,241 B` (**-39.6%**, `-1,008,477 B`); declared locals `551 -> 542`.
  * **Conversion opcodes across 19 benchmarks**: `i32.wrap_i64` `261 -> 110` (**-57.9%**), `i64.extend_i32_u` `62 -> 18` (**-71.0%**), `i64.extend_i32_s` `26 -> 6` (**-76.9%**); `crc32` (`wrap 36->0`, `extU 8->0`, `i64 84->2`) **-6.8% to -7.3% runtime**, `nqueens` (`wrap 8->0`, `extU 8->0`, `i64 44->6`) **-8.1% to -9.4% runtime**, `h2o_rhf` (`wrap 38->0`, `extS 16->0`, locals `147->142`), `h2o_vib` (`-33.5%` bytes), `horner` (`-34.4%` bytes).
  * **WASI compile & link latency**: minimal `wasm32-wasi` compile+link `369.8 ms -> 83.9 ms` (**4.4x faster**); stdio benchmark links `334-349 ms -> 97-111 ms` (**3.2x-3.5x faster**); scaling stress links (`N=50/200/500`, `M=80`) `330-335 ms -> 81.2-87.3 ms` (**~4.0x faster**).
* **Verification (Fixed Point)**:
  * Differential fuzzing: **600 Csmith cases** (`300 wasm32-wasi default` + `200 wasm32-wasi simd128` + `100 wasm64-wasi default`, ~600-645 cases/min) with **0 findings**; **483 `shape_fuzz.py` cases** across all 11 generators with **0 differences**.
  * Targeted adversarial tests: `wasm32_ext32_narrowing_adversarial_edge_cases` (21 `Ext32` + `--dump-ssa` edge cases), `wasm_on_demand_candidate_index_covers_all_actual_definitions` (0 false negatives across all embedded Wasm sources on `wasm32-wasi` and `wasm64-wasi` plus multi-declarator/macro syntax checks), and `wasi_ldbl_f64_conversions_match_compiler_rt_edge_cases` (bit-exact parity against `__trunctfdf2` / `__extenddftf2` across 36 IEEE-754 edge cases and `float128.c` exclusion check).
  * Baseline gates (`--all-features`): 40/40 Wasm/WASI/`an_instruction_is_five_words` unit tests, 38/38 CLI integration tests (`cli_wasm_linker`, `cli_wasi`, `cli_wasm_ext`, `cli_wasm_frontends`, `cli_reproducible_smoke`), `cargo clippy --all-targets --all-features -- -D warnings` (0 warnings), `scripts/feature_combos.py` (23/23), `scripts/long_functions.py` (0 > 500 lines after extracting `layout_units_memory` and `emit_unit_data_segments`), `scripts/diagnostics_doc.py`, and `scripts/snapshots.py --check` (0 drift, 1 audited WAT improvement in `struct_by_value_return.wasm32.wat`).

---

## 9. Risk Register

| Risk | Mitigation | Retired By |
| --- | --- | --- |
| Residual 64-bit pointer assumption in `c5` | Fix all four sites in Section 2.3 before writing Wasm emission; test high-bit `0x8000_0000` pointers and `--interp --target=wasm32` corpus | M0 Gates 2-3 |
| `binary128` helper bloat or rounding drift | Synthesize helpers only when `F128` ops exist in unit; test against `softfp.rs` | M1 Gate 3 |
| `linking` v2 relocation incompatibility | Validate with `node` + `wasm_object.rs` round-trip + optional `wasm-ld`/`clang` bidirectional link tests | M2 Gates 1-3 |
| Stage 2 `i32` narrowing drops needed extension | Preserve Stage 1 at `-O0`; differential-fuzz `-O0` vs. `-O` over >= 1,000 csmith seeds | M4 Gate 1 |
| Scope creep in `wasi_libc.c` | Keep `wasi_libc.c` minimal (reusing `*_ext.c`) and support `--sysroot` for upstream `wasi-libc` | M3 Gate 1 |
