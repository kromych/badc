# Modula-2 sources through badc's Modula-2 front end

`smoke.py` runs two bodies of Modula-2 code through the opt-in Modula-2
front end (`--features modula2`) and fails when a count drops below its
floor:

- gcc 14.2.0's gm2 testsuite (`gcc/testsuite/gm2`) and the PIM and ISO
  libraries gm2 ships (`gm2-libs`, `gm2-libs-iso`);
- the Amsterdam Compiler Kit 6.0pre5's Modula-2 library (`lang/m2/libm2`)
  and test programs (`lang/m2/test`).

`setup.py` fetches both as packed subsets from the vendor-deps mirror
(`scripts/vendor_deps/build_m2_subset.py` packs them) into `src/`.

```sh
cargo build --release --features "full modula2"
python3 demos/modula2/setup.py
python3 demos/modula2/smoke.py          # BADC=<path> picks another badc
```

Each check counts the files that do what the suite expects:

| Kind | Expected |
|---|---|
| `lib` | an implementation module compiles with `badc -c`, its definition modules found through `-I` |
| `syntax` | a program the suite expects to compile passes `-fsyntax-only` |
| `refuse` | a program the suite expects to be rejected is refused |
| `run` | a program the suite expects to run exits 0 under `--jit` within 30 s |

The gm2 libraries are compiled in the plain dialects and in the gm2
dialects (`--m2-dialect=gm2-iso`, `gm2-pim`); the testsuite runs in the
gm2 dialect of its directory, and ACK's sources in PIM. The floors in
`CHECKS` are the counts measured when they were set; the smoke prints each
count beside its floor. Without the sources, or with a badc built without
`modula2`, it prints a skip and exits 0.
