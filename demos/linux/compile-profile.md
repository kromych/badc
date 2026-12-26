# Compile profile for 0.6.1

This follow-up to #608 measures the compiler at `289c9ed023` on an
Apple M1 Ultra running macOS ARM64. Both inputs target Linux x86-64 at
`-O`. The first is the SQLite 3.54.1 amalgamation from the large-unit
profile. The second reproduces the section and label pattern from the
kernel export-table regression test. A configured kernel tree was unavailable
for this run. The results describe these inputs only.

## SQLite

The middle end and register allocation together account for 80.3% of
elapsed time with a single backend thread. The largest individual cost is
register allocation. The next two are interprocedural sparse conditional
constant propagation (`passes::ipsccp::run`, 0.719 s) and branch
simplification (`passes::simplify_branches::run`, 0.486 s).

| Phase | Seconds | % of elapsed time |
|---|---:|---:|
| Middle end | 2.481 | 47.5 |
| Register allocation | 1.712 | 32.8 |
| Native emission | 0.321 | 6.1 |
| SSA construction | 0.256 | 4.9 |
| Parse and AST | 0.176 | 3.4 |
| Preprocessing | 0.117 | 2.2 |
| Other timed work | 0.072 | 1.4 |
| Uninstrumented | 0.071 | 1.4 |
| Object writing | 0.007 | 0.1 |
| Post-parse | 0.005 | 0.1 |

The compile took 5.218 s elapsed and 5.189 s CPU. Peak RSS was 256 MiB.
An independent `-E` run used 0.133 s CPU. With the default backend thread
count the compile took 4.576 s elapsed and 7.406 s CPU. The pass timers
covered 4.429 s of that elapsed time, leaving 0.147 s outside the timers.

The distinction matters when comparing older reports. On the single-thread
record, subtracting elapsed pass times from CPU time and counting the two
liveness timers twice gave a negative remainder of 34 ms. The report now
subtracts top-level elapsed times from invocation wall time. Liveness
timers run inside allocation and appear only in the detailed ranking.
With parallel lowering these nested timers can overlap across workers.

## Kernel export-table pattern

Each generated C macro invocation emits file-scope assembly with a shared
string section and one section per symbol. The generator follows
`export_table_templates` in [the assembler tests](../../src/badc_codegen/asm/tests.rs).
It omits the kernel's other headers and symbol flags.

| Exports | Preprocessed bytes | Compile CPU (s) |
|---:|---:|---:|
| 4,096 | 1,127,958 | 0.183 |
| 8,192 | 2,262,550 | 0.408 |
| 12,961 | 3,601,330 | 0.647 |

Doubling from 4,096 to 8,192 symbols cost 2.23 times as much CPU.
At 12,961 symbols the largest timers were parse and AST (0.278 s) and
relocatable object writing (0.160 s). Of 0.819 s elapsed, 0.281 s fell
outside the timers. Attribute this remainder before selecting more
optimizations. A full kernel profile should also sample ordinary units
separately using the [recorded-command replay](README.md#cost-of-a-compile-timingpy-timing_reportpy)
and `--exclude .vmlinux.export.c`.

## Work since the original profile

| Original lead | Changes on this branch |
|---|---|
| Repeat preprocessing (#543) | `5058fe76b6` skips guarded repeat inclusions and `0e31e4e98b` reuses an unaffected source pass on an auto-include retry. |
| File-scope assembler (#668, #900) | `6759e791e5`, `39dbb839f7` and `366bf8e9a6` index sections and labels. The assembler tests count sink walks at two sizes. |
| Diagnostic line lookup (#901) | `aa47410704` indexes source markers and memoizes resolved spans. |
| Data compaction (#904) | `fe05f69278` shares the SSA build, `598ee53256` reuses its bodies and `8e86a32954` shares the reachability graph. |
| Label cost (#554, #893) | `a8ece1d8cd` keys function labels and `4c552feece` keys block-scoped `__label__` bindings. |
| Liveness (#364, #553) | `5339e44ab4` shares block liveness and `4e18a199ca` chooses sparse or dense sets by function shape. |
| Repeated analysis (#2343) | `32fecedc13` caches inline candidacy, `22cd8fd719` retains use counts and `24b50bdc66` reuses value ranges. Rewritten bodies can still require new analysis. |
| Allocation traffic (#880) | `48e1ff9d64` pools macro hidesets. The pass timers cannot isolate allocator self time. A fresh symbol profile is needed to rank the remaining calls. |

## Reproduce

Run from the repository root. `--reps 3` selects the lowest CPU cost of
three invocations for each of `-E` and `-c`. Pass and wall times come
from the selected compile. The host was shared, so use the results to
rank costs within a run. These numbers set no pass or fail threshold.

```sh
cargo build --release --locked --features full,codegen_test --bin badc
python3 demos/sqlite3/setup.py
mkdir -p target/profile
python3 - <<'PY'
from pathlib import Path
header = r'''#define EXPORT(s) __asm__( \
 ".section \"__ksymtab_strings\",\"aMS\",%progbits,1\n" \
 "__kstrtab_" #s ":\n.asciz \"" #s "\"\n.previous\n" \
 ".section \"___ksymtab+" #s "\",\"a\"\n.balign 4\n" \
 "__ksymtab_" #s ":\n.long " #s "- .\n.long __kstrtab_" #s "- .\n.previous\n")
'''
for count in (4096, 8192, 12961):
    path = Path(f"target/profile/exports-{count}.c")
    path.write_text(header + ''.join(f'EXPORT(s{i});\n' for i in range(count)))
PY
for src in demos/sqlite3/sqlite3.c target/profile/exports-*.c
do
    out="target/profile/$(basename "$src").json"
    python3 demos/linux/timing.py --source "$src" --arch x86_64 \
        --badc target/release/badc --mode both --opt O --reps 3 \
        --time-passes --backend-threads 1 -j1 --out "$out"
    python3 demos/linux/timing_report.py "$out"
done
```

Omit `--backend-threads 1` for the default worker count.
