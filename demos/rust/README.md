# Popular Rust crates with badc

Two kinds of checks of badc's [Rust frontend](../../src/rust/README.md), with
crates as crates.io publishes them:

* **A program that uses 24 crates** (`app/`). It computes measurements of some
  stations with `rayon`, `rand_chacha`, and `sha2`; sends them over TCP with
  `tokio` as JSON that `serde_json` writes and `flate2` compresses; and sums
  them up with `itertools`, `indexmap`, `dashmap`, `crossbeam-channel`, and
  `parking_lot`. Settings come from `toml`, `semver`, `url`, and `chrono`, the
  command line from `clap`, log lines go through `regex`, and errors through
  `thiserror` and `anyhow`. badc compiles it at `-O0` and `-O`. The output must be
  `app/expected.txt`, which the program prints when rustc compiles it.
* **The test suites of eleven crates**: `aho-corasick`, `bytes`, `csv`,
  `hashbrown`, `indexmap`, `memchr`, `num-bigint`, `rayon`, `regex-syntax`,
  `semver`, and `smallvec`, compiled at `-O`.

badc compiles each program from the sources of all crates in it, procedural
macros included. No code that rustc compiled is linked. Cargo and rustc
are needed for the plan of the build: `scripts/badr_cargo.py` asks Cargo for the
crates, their features, and the results of build scripts, and Cargo runs
`cargo check` for that.

## Running it

```sh
cargo build --release --features "full rust"
python3 demos/rust/smoke.py
```

`--filter rayon` runs only what has that text in its name. `setup.py` unpacks
the crates of the suites into `src/`, checked against their sha256; Cargo
fetches the others, which `Cargo.lock` pins. All builds go to `build/`.

`expected/<host>.txt` lists the tests that pass on each host. A listed test
that fails, or that does not run, fails the run. `--record` writes the list, and
`--record-output` the expected text of the program, from rustc's build.

## Building a program by hand

```sh
cd demos/rust && python3 setup.py
python3 ../../scripts/badr_cargo.py build --badc ../../target/release/badc \
    --manifest-path src/Cargo.toml -p stations --bin stations -o stations -- -O
./stations report --form json
```

## What the setup changes

The manifests of some crates name dependencies that only benchmarks,
documentation tests, or the build of Rust's standard library need. `setup.py`
removes these (`drop` in its list), and the features that need them. The
sources stay as they are.
