# Modula-2 sources through badc's Modula-2 front end

`smoke.py` runs two bodies of Modula-2 code through the opt-in Modula-2
front end (`--features modula2`) and fails when a file listed in
`expected/<host>.txt` misses what its suite expects:

- gcc 14.2.0's gm2 testsuite (`gcc/testsuite/gm2`) and the PIM and ISO
  libraries gm2 ships (`gm2-libs`, `gm2-libs-iso`);
- the Amsterdam Compiler Kit 6.0pre5's Modula-2 library (`lang/m2/libm2`)
  and test programs (`lang/m2/test`).

The smoke runs `setup.py` first, which fetches both, sha256-checked, as
packed subsets from the vendor-deps mirror
(`scripts/vendor_deps/build_m2_subset.py` packs them) into `src/`.

```sh
cargo build --release --features "full modula2"
python3 demos/modula2/smoke.py          # BADC=<path> picks another badc
python3 demos/modula2/smoke.py --record # writes expected/<host>.txt
```

Each check gives each file a verdict, whether it does what the suite
expects:

| Kind | Expected |
|---|---|
| `lib` | an implementation module compiles with `badc -c`, its definition modules found through `-I` |
| `syntax` | a program the suite expects to compile passes `-fsyntax-only` |
| `refuse` | a program the suite expects to be rejected is refused under `-Werror` |
| `run` | a program the suite expects to run exits 0 under `--jit` within 30 s |

The gm2 libraries are compiled in the plain dialects and in the gm2
dialects (`--m2-dialect=gm2-iso`, `gm2-pim`); the testsuite runs in the
gm2 dialect of its directory, and ACK's sources in PIM. Each file's key
is its check's name and its path under the check's directory, and
`expected/<host>.txt`, `<host>` the badc target of the machine, lists the
keys that pass there, one per line, sorted. A listed file that misses fails
the smoke and is named; a file that passes and is not listed is printed as
newly passing, and the commit that made it pass adds it; a host without a
list fails the smoke. A file that passed in over half the 30 s limit is printed,
so a verdict the host's load decides is visible. The smoke prints each
check's passed/total. `--record` writes the host's list from the run. A
failed fetch, or a badc built without `modula2`, fails it.
