# badc 0.6.1 across six frontends

The 21 native kernels and six library drivers produced 324 compiler comparisons on two Linux hosts. All timed executions passed the result checks. A ratio above 1 means badc took longer. The reference is the upstream compiler for the same source in the same language.

[Interactive table](report.html) / [All measurements](results.csv) / [Reproduce the runs](tests/perf/frontends/README.md)

Download `report.html` and open it in a browser to filter and sort the results offline.

## Native kernels

The median gives each kernel one vote. The three counts use runtime ratios below 0.9, from 0.9 to 1.1, and above 1.1, respectively. These are descriptive thresholds.

| Host | Frontend | Median badc/ref | Faster | Within 10% | Slower |
|---|---|---:|---:|---:|---:|
| x86-64 | C | 1.01x | 2 | 14 | 5 |
| x86-64 | Fortran | 1.40x | 0 | 6 | 15 |
| x86-64 | C3 | 1.07x | 3 | 10 | 8 |
| x86-64 | Zig | 1.00x | 5 | 9 | 7 |
| x86-64 | Modula-2 | 1.04x | 6 | 8 | 7 |
| x86-64 | Hare | 0.66x | 18 | 3 | 0 |
| ARM64 | C | 1.00x | 4 | 14 | 3 |
| ARM64 | Fortran | 1.19x | 1 | 5 | 15 |
| ARM64 | C3 | 1.01x | 2 | 11 | 8 |
| ARM64 | Zig | 1.00x | 4 | 12 | 5 |
| ARM64 | Modula-2 | 0.99x | 7 | 9 | 5 |
| ARM64 | Hare | 0.63x | 19 | 2 | 0 |

## What to investigate first

1. **C3 matrix indexing.** The 360 by 360 DGEMM loop takes 3.92x c3c's time on x86-64 and 2.66x on ARM64. The C3 multiply helper accepts the size at runtime and uses signed 32-bit indices. badc emits a scalar load, multiply, add and store with sign extension in that inner loop. The x86-64 multiply uses `vmulsd`. The ARM64 multiply uses a single double. Widening the helper's loop counters and dimension to signed 64 bits, or passing column pointers into the innermost loop, restores packed floating-point arithmetic on both targets. A useful regression case would exercise the runtime dimension and establish when the intermediate signed index cannot overflow. Fortran DGEMM and stencil both remain within 8% of gfortran on both machines.
2. **Fortran packet filtering.** The full runs take 5.56x and 5.78x gfortran's time on x86-64 and ARM64. badc calls the general stream routine at both call sites, and the routine calls two configuration helpers. The optimized x86-64 gfortran object contains a single bench function. A local hit count saved time on both hosts. Disabling gfortran vectorization made little difference. Check promotion of by-reference accumulators and specialization on constant flags and strides before looking at SIMD.
3. **Fortran recursive calls.** For fib(38), every compiler returned 39,088,169. Both gfortran builds take roughly 0.04 ms per call versus 94 to 118 ms for badc. The reference argument is supplied at runtime. Changing the internal dummy argument to VALUE or disabling interprocedural scalar replacement changes the gfortran result by orders of magnitude while preserving the answer. Its optimized dump shows a specialized scalar-argument clone of the recursive function. This outlier depends on transformation of the recursive work. It does not measure the cost of a typical call.
4. **Vectorizing evaluations across inputs.** In the x86-64 Horner workload, turning off GCC vectorization moved C from 145 ms to 444 ms and Fortran from 146 ms to 438 ms. GCC reports vectorized input loops. badc emits scalar arithmetic in the Fortran evaluator. Each polynomial has a serial dependency, but separate input points can be evaluated in parallel. The ARM64 C and Fortran results differ enough to inspect the lowering of their input loops separately.
5. **Other repeatable differences.** Fortran's portable BLAKE2b, implicit ODE integration, and vibrational solver are slower than gfortran on both hosts. The scalar control leaves most of the solver gap and all of the ODE gap unexplained. Zig n-body takes 1.62x and 1.57x the upstream time. Modula-2 spectral norm takes 2.64x and 1.47x the GNU time. In the other direction, Hare beats harec/QBE on 18 of 21 x86-64 and 19 of 21 ARM64 native cases by more than 10%. Hare DGEMM still uses scalar arithmetic, so it is an example where a good ratio hides a missed optimization.

## Diagnostic runs

These are independent five-run medians in milliseconds, with one change at a time unless the row states otherwise. The altered programs stayed in the local analysis directory. The committed sources keep the original workloads.

| DGEMM helper | x86-64 badc | x86-64 c3c | ARM64 badc | ARM64 c3c |
|---|---:|---:|---:|---:|
| Runtime dimension, 32-bit indices | 101.08 | 25.74 | 58.55 | 21.97 |
| 64-bit dimension and indices | 23.91 | 25.63 | 19.76 | 22.98 |
| Hoisted input and output column pointers | 31.60 | 25.57 | 24.19 | 23.01 |
| Compile-time dimension | 23.87 | 25.59 | 19.73 | 22.95 |

| Fortran packet filter | x86-64 | ARM64 |
|---|---:|---:|
| badc, original | 418.48 | 387.07 |
| badc, accumulate hits in a local | 258.25 | 142.81 |
| badc, pass length, flags and stride by value | 391.72 | 374.11 |
| badc, both changes | 228.53 | 141.29 |
| gfortran, original | 75.35 | 67.02 |
| gfortran, no tree vectorization | 74.61 | 67.03 |
| gfortran, no inlining or interprocedural constant propagation | 307.06 | 248.32 |

| Fortran Fibonacci | x86-64 | ARM64 |
|---|---:|---:|
| badc, original | 115.46 | 94.37 |
| badc, VALUE argument | 102.61 | 88.10 |
| gfortran, original | 0.036 | 0.038 |
| gfortran, VALUE argument | 61.35 | 47.21 |
| gfortran, no inlining | 107.56 | 122.46 |
| gfortran, no interprocedural scalar replacement | 42.94 | 32.32 |

| Kernel | Host | badc | GCC family, optimized | GCC family, no tree vectorization |
|---|---|---:|---:|---:|
| C Horner | x86-64 | 447.04 | 144.75 | 443.73 |
| C Horner | ARM64 | 151.72 | 225.16 | 271.97 |
| Fortran Horner | x86-64 | 510.04 | 145.60 | 437.61 |
| Fortran Horner | ARM64 | 293.59 | 148.04 | 271.60 |
| Fortran water vibration | x86-64 | 232.01 | 98.29 | 129.30 |
| Fortran water vibration | ARM64 | 160.64 | 87.00 | 97.97 |
| Fortran implicit Runge-Kutta | x86-64 | 229.82 | 101.69 | 81.55 |
| Fortran implicit Runge-Kutta | ARM64 | 195.96 | 95.80 | 95.98 |

**GNU Modula-2 outlier.** On the portable BLAKE2b test, the GNU objects use the wide-set runtime for rotations and symmetric differences. The reference takes 96.1 s on x86-64 and 60.2 s on ARM64, compared with about 0.33 s and 0.32 s for badc. This is highly specific to the representation of 64-bit sets. The per-language summaries use a median to reduce the influence of extreme ratios.

## Timing stability

The first ARM64 run had more than 10% spread in 103 of 126 native rows. The ARM64 tables here use a complete rerun with clock control. One native case and one library case still had more than 10% spread. Separate nine-run checks confirmed both medians. C3 electronic structure took 186.81 ms versus 159.65 ms for c3c (1.17x, 1.9% spread), and C SQLite took 5.68 ms versus 5.69 ms for GCC (1.00x, 1.2% spread). The table retains the full rerun's original five samples per compiler. All x86-64 comparisons had less than 10% spread.


## Method

- Compiler sources at `ddb480519a59`, kernels at `ac63ac1c1dc4`, final harness at `ad37c7b9f5ff`. The x86-64 suite ran before the display and clock-control changes. Its governor does not trigger clock control. A repeated six-case check passed with the final harness. Both hosts used the release build with all six frontends enabled. All paired runs used the same source and fixed inputs.
- Fedora Linux on an Intel Core i7-8700 (x86-64, CPU 11) and an Apple M2 performance core (ARM64, CPU 7). The runner pinned the processes, discarded a warm-up, shuffled compiler order in five rounds, and measured elapsed process time. The x86-64 host used its normal governor. On ARM64 the existing C benchmark runner held the schedutil core active with a preemptible idle-class loop. Spread is the larger of the two ranges divided by the corresponding median.
- GCC, GNU Fortran and GNU Modula-2 16.2.1 with `-O3 -march=native -ffp-contract=off`. The Fortran reference uses `-fwrapv`. Both Modula-2 builds have runtime checks disabled. GNU Modula-2 foreign names were mapped to C symbols after compilation. This may affect recognition of math builtins.
- C3 0.8.7 with LLVM, `-O3`, strict floating point and native x86 CPU selection. Zig 0.17.1 uses ReleaseFast, LLVM and the native CPU. Hare uses harec 0.26.3 with QBE 1.3. badc uses `-O`, plus `-march=native -ffp-contract=off` for drivers accepting those flags.
- The native C programs use their own checks and matched output after timer removal. The ports check integer results exactly and floating-point results within explicit absolute tolerances. The portable hash and checksum workloads use identical repetition counts on both architectures. Rows include launch and validation overhead. For sub-10 ms Fibonacci warm-ups the driver checks 256 calls and divides by 256. Each language/compiler pairing is meaningful on its own. Language-specific setup and safety checks vary.
- The library suite uses one shared object per host, built by GCC, to exercise TweetNaCl, miniz, stb, SQLite and QuickJS. Its times include shared library work. Differences near one are expected and do not indicate equal code generation.

## Native measurements

| Host | Language | Kernel | badc ms | Reference ms | badc/ref | Spread |
|---|---|---|---:|---:|---:|---:|
| x86-64 | C | fib | 48.94 | 50.05 | 0.98x | 1.9% |
| x86-64 | C | qsort | 138.70 | 205.25 | 0.68x | 2.7% |
| x86-64 | C | sieve | 136.72 | 146.55 | 0.93x | 1.4% |
| x86-64 | C | munchausen | 158.28 | 213.80 | 0.74x | 0.5% |
| x86-64 | C | packet_filter | 68.23 | 71.94 | 0.95x | 2.0% |
| x86-64 | C | nbody | 351.06 | 277.45 | 1.27x | 1.3% |
| x86-64 | C | spectral_norm | 146.60 | 145.32 | 1.01x | 0.7% |
| x86-64 | C | mandelbrot | 303.41 | 295.61 | 1.03x | 0.6% |
| x86-64 | C | horner | 453.24 | 146.45 | 3.09x | 1.1% |
| x86-64 | C | stencil | 120.83 | 111.75 | 1.08x | 1.7% |
| x86-64 | C | dgemm | 21.77 | 22.63 | 0.96x | 2.4% |
| x86-64 | C | rk_implicit | 95.68 | 102.38 | 0.93x | 1.1% |
| x86-64 | C | h2o_rhf | 208.12 | 175.24 | 1.19x | 2.8% |
| x86-64 | C | h2o_vib | 123.27 | 112.33 | 1.10x | 2.1% |
| x86-64 | C | fannkuch | 158.77 | 150.66 | 1.05x | 0.8% |
| x86-64 | C | nqueens | 193.42 | 198.90 | 0.97x | 1.7% |
| x86-64 | C | sudoku | 221.16 | 218.79 | 1.01x | 1.1% |
| x86-64 | C | binary_trees | 378.28 | 369.46 | 1.02x | 1.1% |
| x86-64 | C | blake2b | 409.02 | 238.95 | 1.71x | 0.8% |
| x86-64 | C | adler32 | 123.22 | 97.71 | 1.26x | 0.8% |
| x86-64 | C | crc32 | 488.14 | 498.11 | 0.98x | 2.0% |
| x86-64 | Fortran | fib | 117.81 | 0.0375 | 3142.91x | 1.4% |
| x86-64 | Fortran | qsort | 157.77 | 163.81 | 0.96x | 2.8% |
| x86-64 | Fortran | sieve | 134.76 | 136.70 | 0.99x | 2.5% |
| x86-64 | Fortran | munchausen | 224.39 | 170.78 | 1.31x | 0.7% |
| x86-64 | Fortran | packet_filter | 419.06 | 75.34 | 5.56x | 2.0% |
| x86-64 | Fortran | nbody | 473.79 | 274.08 | 1.73x | 2.3% |
| x86-64 | Fortran | spectral_norm | 147.16 | 145.63 | 1.01x | 0.9% |
| x86-64 | Fortran | mandelbrot | 281.31 | 275.83 | 1.02x | 1.8% |
| x86-64 | Fortran | horner | 510.25 | 146.07 | 3.49x | 0.8% |
| x86-64 | Fortran | stencil | 115.69 | 112.17 | 1.03x | 4.9% |
| x86-64 | Fortran | dgemm | 22.96 | 21.80 | 1.05x | 2.8% |
| x86-64 | Fortran | rk_implicit | 233.19 | 102.29 | 2.28x | 1.8% |
| x86-64 | Fortran | h2o_rhf | 307.21 | 191.19 | 1.61x | 0.5% |
| x86-64 | Fortran | h2o_vib | 234.26 | 99.53 | 2.35x | 0.7% |
| x86-64 | Fortran | fannkuch | 225.35 | 140.83 | 1.60x | 4.1% |
| x86-64 | Fortran | nqueens | 241.96 | 173.33 | 1.40x | 1.1% |
| x86-64 | Fortran | sudoku | 305.78 | 247.58 | 1.24x | 0.8% |
| x86-64 | Fortran | binary_trees | 431.34 | 372.84 | 1.16x | 1.1% |
| x86-64 | Fortran | blake2b | 1009.91 | 258.71 | 3.90x | 1.6% |
| x86-64 | Fortran | adler32 | 147.39 | 98.12 | 1.50x | 0.4% |
| x86-64 | Fortran | crc32 | 616.38 | 501.22 | 1.23x | 0.2% |
| x86-64 | Zig | fib | 48.51 | 93.48 | 0.52x | 2.6% |
| x86-64 | Zig | qsort | 142.92 | 145.21 | 0.98x | 1.4% |
| x86-64 | Zig | sieve | 137.11 | 141.38 | 0.97x | 1.3% |
| x86-64 | Zig | munchausen | 187.98 | 245.50 | 0.77x | 1.1% |
| x86-64 | Zig | packet_filter | 131.58 | 91.28 | 1.44x | 0.5% |
| x86-64 | Zig | nbody | 348.59 | 214.94 | 1.62x | 1.0% |
| x86-64 | Zig | spectral_norm | 181.10 | 146.02 | 1.24x | 0.4% |
| x86-64 | Zig | mandelbrot | 282.51 | 279.50 | 1.01x | 1.8% |
| x86-64 | Zig | horner | 524.22 | 407.23 | 1.29x | 1.2% |
| x86-64 | Zig | stencil | 126.77 | 173.81 | 0.73x | 3.0% |
| x86-64 | Zig | dgemm | 23.92 | 55.18 | 0.43x | 4.5% |
| x86-64 | Zig | rk_implicit | 129.37 | 76.54 | 1.69x | 1.0% |
| x86-64 | Zig | h2o_rhf | 233.38 | 201.24 | 1.16x | 1.7% |
| x86-64 | Zig | h2o_vib | 121.72 | 119.84 | 1.02x | 1.7% |
| x86-64 | Zig | fannkuch | 154.45 | 157.50 | 0.98x | 4.3% |
| x86-64 | Zig | nqueens | 191.92 | 236.02 | 0.81x | 1.2% |
| x86-64 | Zig | sudoku | 212.33 | 219.99 | 0.97x | 3.2% |
| x86-64 | Zig | binary_trees | 385.89 | 396.85 | 0.97x | 5.1% |
| x86-64 | Zig | blake2b | 346.43 | 233.52 | 1.48x | 0.9% |
| x86-64 | Zig | adler32 | 99.42 | 91.15 | 1.09x | 0.4% |
| x86-64 | Zig | crc32 | 499.32 | 500.31 | 1.00x | 0.9% |
| x86-64 | C3 | fib | 63.69 | 84.29 | 0.76x | 0.8% |
| x86-64 | C3 | qsort | 138.96 | 153.95 | 0.90x | 1.2% |
| x86-64 | C3 | sieve | 152.67 | 141.93 | 1.08x | 1.6% |
| x86-64 | C3 | munchausen | 157.30 | 217.64 | 0.72x | 1.1% |
| x86-64 | C3 | packet_filter | 130.90 | 122.62 | 1.07x | 1.3% |
| x86-64 | C3 | nbody | 376.66 | 293.62 | 1.28x | 1.3% |
| x86-64 | C3 | spectral_norm | 206.45 | 168.18 | 1.23x | 0.9% |
| x86-64 | C3 | mandelbrot | 284.39 | 279.39 | 1.02x | 1.9% |
| x86-64 | C3 | horner | 456.93 | 455.06 | 1.00x | 0.9% |
| x86-64 | C3 | stencil | 119.63 | 108.22 | 1.11x | 1.1% |
| x86-64 | C3 | dgemm | 100.37 | 25.58 | 3.92x | 1.1% |
| x86-64 | C3 | rk_implicit | 124.41 | 115.21 | 1.08x | 1.6% |
| x86-64 | C3 | h2o_rhf | 233.72 | 197.67 | 1.18x | 0.9% |
| x86-64 | C3 | h2o_vib | 118.33 | 105.49 | 1.12x | 2.4% |
| x86-64 | C3 | fannkuch | 185.84 | 186.44 | 1.00x | 3.5% |
| x86-64 | C3 | nqueens | 190.02 | 213.52 | 0.89x | 1.2% |
| x86-64 | C3 | sudoku | 243.73 | 245.36 | 0.99x | 1.5% |
| x86-64 | C3 | binary_trees | 397.37 | 388.78 | 1.02x | 1.5% |
| x86-64 | C3 | blake2b | 299.82 | 256.29 | 1.17x | 1.8% |
| x86-64 | C3 | adler32 | 122.31 | 88.14 | 1.39x | 0.8% |
| x86-64 | C3 | crc32 | 492.24 | 495.35 | 0.99x | 1.1% |
| x86-64 | Hare | fib | 64.13 | 198.20 | 0.32x | 0.7% |
| x86-64 | Hare | qsort | 143.06 | 205.86 | 0.69x | 1.0% |
| x86-64 | Hare | sieve | 141.03 | 160.27 | 0.88x | 2.9% |
| x86-64 | Hare | munchausen | 160.72 | 1201.53 | 0.13x | 0.8% |
| x86-64 | Hare | packet_filter | 206.81 | 314.50 | 0.66x | 1.5% |
| x86-64 | Hare | nbody | 394.14 | 632.04 | 0.62x | 1.9% |
| x86-64 | Hare | spectral_norm | 211.30 | 1050.89 | 0.20x | 9.2% |
| x86-64 | Hare | mandelbrot | 284.68 | 353.89 | 0.80x | 1.7% |
| x86-64 | Hare | horner | 509.27 | 1506.25 | 0.34x | 1.2% |
| x86-64 | Hare | stencil | 131.12 | 606.85 | 0.22x | 1.8% |
| x86-64 | Hare | dgemm | 112.54 | 167.92 | 0.67x | 1.3% |
| x86-64 | Hare | rk_implicit | 139.05 | 185.61 | 0.75x | 1.5% |
| x86-64 | Hare | h2o_rhf | 278.42 | 445.39 | 0.63x | 4.7% |
| x86-64 | Hare | h2o_vib | 130.09 | 187.88 | 0.69x | 2.0% |
| x86-64 | Hare | fannkuch | 153.86 | 248.52 | 0.62x | 1.0% |
| x86-64 | Hare | nqueens | 248.32 | 226.58 | 1.10x | 2.2% |
| x86-64 | Hare | sudoku | 200.71 | 571.47 | 0.35x | 0.8% |
| x86-64 | Hare | binary_trees | 379.47 | 414.01 | 0.92x | 1.2% |
| x86-64 | Hare | blake2b | 644.08 | 1836.39 | 0.35x | 0.6% |
| x86-64 | Hare | adler32 | 123.69 | 185.53 | 0.67x | 1.0% |
| x86-64 | Hare | crc32 | 492.36 | 508.94 | 0.97x | 0.7% |
| x86-64 | Modula-2 | fib | 48.64 | 50.69 | 0.96x | 1.5% |
| x86-64 | Modula-2 | qsort | 143.42 | 191.82 | 0.75x | 1.2% |
| x86-64 | Modula-2 | sieve | 154.67 | 144.39 | 1.07x | 1.6% |
| x86-64 | Modula-2 | munchausen | 167.39 | 188.60 | 0.89x | 0.7% |
| x86-64 | Modula-2 | packet_filter | 258.03 | 2707.83 | 0.0953x | 1.3% |
| x86-64 | Modula-2 | nbody | 386.36 | 305.23 | 1.27x | 0.6% |
| x86-64 | Modula-2 | spectral_norm | 391.23 | 148.34 | 2.64x | 0.6% |
| x86-64 | Modula-2 | mandelbrot | 292.66 | 280.15 | 1.04x | 4.6% |
| x86-64 | Modula-2 | horner | 457.83 | 447.81 | 1.02x | 1.4% |
| x86-64 | Modula-2 | stencil | 118.82 | 112.64 | 1.05x | 2.7% |
| x86-64 | Modula-2 | dgemm | 23.72 | 32.12 | 0.74x | 3.0% |
| x86-64 | Modula-2 | rk_implicit | 161.85 | 110.61 | 1.46x | 3.9% |
| x86-64 | Modula-2 | h2o_rhf | 224.38 | 195.38 | 1.15x | 0.9% |
| x86-64 | Modula-2 | h2o_vib | 148.02 | 116.66 | 1.27x | 1.5% |
| x86-64 | Modula-2 | fannkuch | 156.50 | 143.39 | 1.09x | 2.1% |
| x86-64 | Modula-2 | nqueens | 201.20 | 178.26 | 1.13x | 1.0% |
| x86-64 | Modula-2 | sudoku | 230.43 | 267.96 | 0.86x | 1.2% |
| x86-64 | Modula-2 | binary_trees | 377.38 | 368.61 | 1.02x | 1.2% |
| x86-64 | Modula-2 | blake2b | 327.95 | 96073.64 | 0.0034x | 4.0% |
| x86-64 | Modula-2 | adler32 | 123.60 | 98.77 | 1.25x | 1.4% |
| x86-64 | Modula-2 | crc32 | 498.03 | 500.04 | 1.00x | 1.1% |
| ARM64 | C | fib | 42.45 | 44.74 | 0.95x | 0.3% |
| ARM64 | C | qsort | 130.36 | 184.64 | 0.71x | 1.9% |
| ARM64 | C | sieve | 65.21 | 73.08 | 0.89x | 4.2% |
| ARM64 | C | munchausen | 137.17 | 192.34 | 0.71x | 1.6% |
| ARM64 | C | packet_filter | 66.67 | 66.82 | 1.00x | 0.7% |
| ARM64 | C | nbody | 218.38 | 214.67 | 1.02x | 1.5% |
| ARM64 | C | spectral_norm | 151.06 | 98.69 | 1.53x | 3.2% |
| ARM64 | C | mandelbrot | 256.47 | 253.79 | 1.01x | 1.2% |
| ARM64 | C | horner | 151.73 | 222.35 | 0.68x | 2.0% |
| ARM64 | C | stencil | 86.04 | 93.47 | 0.92x | 3.5% |
| ARM64 | C | dgemm | 19.30 | 20.46 | 0.94x | 4.9% |
| ARM64 | C | rk_implicit | 106.04 | 93.51 | 1.13x | 3.2% |
| ARM64 | C | h2o_rhf | 173.95 | 135.07 | 1.29x | 2.2% |
| ARM64 | C | h2o_vib | 91.53 | 89.66 | 1.02x | 2.3% |
| ARM64 | C | fannkuch | 154.15 | 170.29 | 0.91x | 0.2% |
| ARM64 | C | nqueens | 187.26 | 183.27 | 1.02x | 1.8% |
| ARM64 | C | sudoku | 183.19 | 190.29 | 0.96x | 1.8% |
| ARM64 | C | binary_trees | 246.92 | 235.62 | 1.05x | 1.4% |
| ARM64 | C | blake2b | 216.66 | 217.19 | 1.00x | 1.5% |
| ARM64 | C | adler32 | 107.69 | 118.34 | 0.91x | 1.9% |
| ARM64 | C | crc32 | 673.20 | 676.22 | 1.00x | 0.6% |
| ARM64 | Fortran | fib | 94.33 | 0.0388 | 2433.60x | 0.7% |
| ARM64 | Fortran | qsort | 154.30 | 137.57 | 1.12x | 2.3% |
| ARM64 | Fortran | sieve | 65.68 | 68.76 | 0.96x | 4.4% |
| ARM64 | Fortran | munchausen | 170.17 | 192.35 | 0.88x | 1.6% |
| ARM64 | Fortran | packet_filter | 386.61 | 66.92 | 5.78x | 0.8% |
| ARM64 | Fortran | nbody | 283.10 | 214.05 | 1.32x | 1.1% |
| ARM64 | Fortran | spectral_norm | 151.76 | 120.46 | 1.26x | 2.0% |
| ARM64 | Fortran | mandelbrot | 237.97 | 238.40 | 1.00x | 1.3% |
| ARM64 | Fortran | horner | 292.62 | 147.92 | 1.98x | 2.0% |
| ARM64 | Fortran | stencil | 86.38 | 92.84 | 0.93x | 0.1% |
| ARM64 | Fortran | dgemm | 20.14 | 19.49 | 1.03x | 0.3% |
| ARM64 | Fortran | rk_implicit | 195.70 | 95.90 | 2.04x | 3.2% |
| ARM64 | Fortran | h2o_rhf | 223.16 | 143.35 | 1.56x | 0.7% |
| ARM64 | Fortran | h2o_vib | 160.51 | 87.05 | 1.84x | 2.1% |
| ARM64 | Fortran | fannkuch | 172.51 | 147.25 | 1.17x | 2.1% |
| ARM64 | Fortran | nqueens | 250.25 | 186.11 | 1.34x | 1.8% |
| ARM64 | Fortran | sudoku | 220.90 | 191.89 | 1.15x | 1.5% |
| ARM64 | Fortran | binary_trees | 282.25 | 237.30 | 1.19x | 1.2% |
| ARM64 | Fortran | blake2b | 853.64 | 204.33 | 4.18x | 0.2% |
| ARM64 | Fortran | adler32 | 125.67 | 120.96 | 1.04x | 2.4% |
| ARM64 | Fortran | crc32 | 844.02 | 760.27 | 1.11x | 0.4% |
| ARM64 | Zig | fib | 42.65 | 112.16 | 0.38x | 0.3% |
| ARM64 | Zig | qsort | 131.70 | 130.65 | 1.01x | 2.4% |
| ARM64 | Zig | sieve | 65.62 | 74.04 | 0.89x | 2.6% |
| ARM64 | Zig | munchausen | 156.83 | 145.90 | 1.07x | 1.9% |
| ARM64 | Zig | packet_filter | 95.41 | 83.53 | 1.14x | 3.2% |
| ARM64 | Zig | nbody | 214.79 | 136.57 | 1.57x | 2.3% |
| ARM64 | Zig | spectral_norm | 150.05 | 151.98 | 0.99x | 2.0% |
| ARM64 | Zig | mandelbrot | 237.85 | 237.00 | 1.00x | 1.3% |
| ARM64 | Zig | horner | 237.45 | 239.68 | 0.99x | 1.6% |
| ARM64 | Zig | stencil | 86.19 | 138.55 | 0.62x | 2.2% |
| ARM64 | Zig | dgemm | 19.24 | 48.15 | 0.40x | 0.2% |
| ARM64 | Zig | rk_implicit | 110.19 | 82.12 | 1.34x | 0.1% |
| ARM64 | Zig | h2o_rhf | 181.54 | 150.39 | 1.21x | 1.7% |
| ARM64 | Zig | h2o_vib | 92.93 | 95.51 | 0.97x | 2.1% |
| ARM64 | Zig | fannkuch | 150.17 | 162.41 | 0.92x | 2.1% |
| ARM64 | Zig | nqueens | 185.97 | 182.04 | 1.02x | 1.7% |
| ARM64 | Zig | sudoku | 183.91 | 190.05 | 0.97x | 1.7% |
| ARM64 | Zig | binary_trees | 255.47 | 267.84 | 0.95x | 3.6% |
| ARM64 | Zig | blake2b | 217.12 | 197.94 | 1.10x | 1.5% |
| ARM64 | Zig | adler32 | 123.21 | 107.41 | 1.15x | 2.4% |
| ARM64 | Zig | crc32 | 678.87 | 681.75 | 1.00x | 0.5% |
| ARM64 | C3 | fib | 42.42 | 114.24 | 0.37x | 2.7% |
| ARM64 | C3 | qsort | 130.31 | 131.47 | 0.99x | 2.8% |
| ARM64 | C3 | sieve | 76.80 | 67.98 | 1.13x | 1.6% |
| ARM64 | C3 | munchausen | 137.09 | 191.52 | 0.72x | 1.6% |
| ARM64 | C3 | packet_filter | 95.04 | 81.27 | 1.17x | 0.2% |
| ARM64 | C3 | nbody | 275.72 | 198.67 | 1.39x | 1.2% |
| ARM64 | C3 | spectral_norm | 151.49 | 151.17 | 1.00x | 2.0% |
| ARM64 | C3 | mandelbrot | 238.02 | 235.00 | 1.01x | 1.6% |
| ARM64 | C3 | horner | 150.06 | 142.04 | 1.06x | 2.0% |
| ARM64 | C3 | stencil | 86.21 | 91.63 | 0.94x | 2.4% |
| ARM64 | C3 | dgemm | 58.50 | 21.96 | 2.66x | 0.1% |
| ARM64 | C3 | rk_implicit | 139.71 | 96.78 | 1.44x | 3.1% |
| ARM64 | C3 | h2o_rhf | 186.60 | 159.59 | 1.17x | 17.0% |
| ARM64 | C3 | h2o_vib | 93.12 | 91.12 | 1.02x | 3.2% |
| ARM64 | C3 | fannkuch | 154.14 | 156.24 | 0.99x | 2.1% |
| ARM64 | C3 | nqueens | 182.85 | 182.96 | 1.00x | 1.7% |
| ARM64 | C3 | sudoku | 181.02 | 179.95 | 1.01x | 2.1% |
| ARM64 | C3 | binary_trees | 256.86 | 266.94 | 0.96x | 1.4% |
| ARM64 | C3 | blake2b | 292.83 | 204.57 | 1.43x | 1.5% |
| ARM64 | C3 | adler32 | 134.92 | 118.21 | 1.14x | 1.5% |
| ARM64 | C3 | crc32 | 675.66 | 675.57 | 1.00x | 0.5% |
| ARM64 | Hare | fib | 42.44 | 169.21 | 0.25x | 1.8% |
| ARM64 | Hare | qsort | 132.46 | 184.72 | 0.72x | 1.8% |
| ARM64 | Hare | sieve | 65.08 | 101.08 | 0.64x | 2.7% |
| ARM64 | Hare | munchausen | 136.24 | 359.46 | 0.38x | 2.3% |
| ARM64 | Hare | packet_filter | 124.89 | 337.30 | 0.37x | 1.4% |
| ARM64 | Hare | nbody | 277.60 | 342.14 | 0.81x | 1.1% |
| ARM64 | Hare | spectral_norm | 152.37 | 298.33 | 0.51x | 2.0% |
| ARM64 | Hare | mandelbrot | 239.25 | 242.59 | 0.99x | 1.3% |
| ARM64 | Hare | horner | 281.93 | 473.56 | 0.60x | 1.1% |
| ARM64 | Hare | stencil | 86.15 | 440.32 | 0.20x | 0.7% |
| ARM64 | Hare | dgemm | 93.53 | 195.79 | 0.48x | 1.6% |
| ARM64 | Hare | rk_implicit | 152.89 | 225.59 | 0.68x | 1.4% |
| ARM64 | Hare | h2o_rhf | 199.91 | 315.27 | 0.63x | 1.7% |
| ARM64 | Hare | h2o_vib | 95.43 | 144.59 | 0.66x | 2.1% |
| ARM64 | Hare | fannkuch | 153.88 | 222.34 | 0.69x | 1.4% |
| ARM64 | Hare | nqueens | 190.70 | 210.76 | 0.90x | 1.6% |
| ARM64 | Hare | sudoku | 187.40 | 397.67 | 0.47x | 2.2% |
| ARM64 | Hare | binary_trees | 246.95 | 289.34 | 0.85x | 1.2% |
| ARM64 | Hare | blake2b | 408.65 | 1503.04 | 0.27x | 0.9% |
| ARM64 | Hare | adler32 | 122.51 | 155.40 | 0.79x | 2.0% |
| ARM64 | Hare | crc32 | 676.02 | 1096.75 | 0.62x | 0.5% |
| ARM64 | Modula-2 | fib | 42.31 | 45.93 | 0.92x | 0.6% |
| ARM64 | Modula-2 | qsort | 134.27 | 180.92 | 0.74x | 1.8% |
| ARM64 | Modula-2 | sieve | 73.60 | 74.15 | 0.99x | 4.3% |
| ARM64 | Modula-2 | munchausen | 138.56 | 189.95 | 0.73x | 2.2% |
| ARM64 | Modula-2 | packet_filter | 149.69 | 1910.73 | 0.0783x | 0.2% |
| ARM64 | Modula-2 | nbody | 275.90 | 241.16 | 1.14x | 1.4% |
| ARM64 | Modula-2 | spectral_norm | 221.60 | 151.26 | 1.47x | 1.4% |
| ARM64 | Modula-2 | mandelbrot | 240.53 | 236.50 | 1.02x | 1.5% |
| ARM64 | Modula-2 | horner | 150.40 | 272.81 | 0.55x | 2.1% |
| ARM64 | Modula-2 | stencil | 86.23 | 93.00 | 0.93x | 3.5% |
| ARM64 | Modula-2 | dgemm | 19.66 | 30.18 | 0.65x | 0.9% |
| ARM64 | Modula-2 | rk_implicit | 129.73 | 116.48 | 1.11x | 2.6% |
| ARM64 | Modula-2 | h2o_rhf | 171.04 | 151.23 | 1.13x | 2.1% |
| ARM64 | Modula-2 | h2o_vib | 101.42 | 91.46 | 1.11x | 4.3% |
| ARM64 | Modula-2 | fannkuch | 152.47 | 159.28 | 0.96x | 1.9% |
| ARM64 | Modula-2 | nqueens | 185.22 | 176.54 | 1.05x | 1.8% |
| ARM64 | Modula-2 | sudoku | 195.43 | 242.52 | 0.81x | 1.6% |
| ARM64 | Modula-2 | binary_trees | 253.48 | 234.41 | 1.08x | 1.5% |
| ARM64 | Modula-2 | blake2b | 320.10 | 60211.94 | 0.0053x | 1.4% |
| ARM64 | Modula-2 | adler32 | 122.70 | 121.09 | 1.01x | 1.7% |
| ARM64 | Modula-2 | crc32 | 675.87 | 674.01 | 1.00x | 0.5% |

## C library drivers

| Host | Language | Kernel | badc ms | Reference ms | badc/ref | Spread |
|---|---|---|---:|---:|---:|---:|
| x86-64 | C | crypto | 150.46 | 150.25 | 1.00x | 0.6% |
| x86-64 | C | compress | 242.08 | 242.09 | 1.00x | 1.3% |
| x86-64 | C | stb | 48.18 | 47.39 | 1.02x | 0.7% |
| x86-64 | C | sqlite | 8.53 | 8.53 | 1.00x | 8.5% |
| x86-64 | C | sqlite_bench | 324.40 | 324.93 | 1.00x | 0.9% |
| x86-64 | C | quickjs_bench | 71.95 | 71.87 | 1.00x | 2.7% |
| x86-64 | Fortran | crypto | 150.79 | 151.07 | 1.00x | 1.7% |
| x86-64 | Fortran | compress | 241.67 | 242.75 | 1.00x | 1.5% |
| x86-64 | Fortran | stb | 49.72 | 47.53 | 1.05x | 0.7% |
| x86-64 | Fortran | sqlite | 8.58 | 8.78 | 0.98x | 1.3% |
| x86-64 | Fortran | sqlite_bench | 323.70 | 324.52 | 1.00x | 1.2% |
| x86-64 | Fortran | quickjs_bench | 72.08 | 71.70 | 1.01x | 1.7% |
| x86-64 | Modula-2 | crypto | 150.98 | 152.06 | 0.99x | 1.0% |
| x86-64 | Modula-2 | compress | 237.52 | 238.19 | 1.00x | 2.7% |
| x86-64 | Modula-2 | stb | 54.42 | 53.64 | 1.01x | 2.1% |
| x86-64 | Modula-2 | sqlite | 8.44 | 9.25 | 0.91x | 1.3% |
| x86-64 | Modula-2 | sqlite_bench | 318.23 | 318.78 | 1.00x | 0.5% |
| x86-64 | Modula-2 | quickjs_bench | 71.46 | 72.37 | 0.99x | 2.0% |
| x86-64 | C3 | crypto | 148.03 | 148.07 | 1.00x | 0.6% |
| x86-64 | C3 | compress | 241.83 | 241.83 | 1.00x | 3.0% |
| x86-64 | C3 | stb | 93.99 | 47.58 | 1.98x | 1.8% |
| x86-64 | C3 | sqlite | 8.58 | 8.56 | 1.00x | 3.3% |
| x86-64 | C3 | sqlite_bench | 325.09 | 324.45 | 1.00x | 0.7% |
| x86-64 | C3 | quickjs_bench | 72.27 | 71.59 | 1.01x | 2.0% |
| x86-64 | Hare | crypto | 149.93 | 150.96 | 0.99x | 2.2% |
| x86-64 | Hare | compress | 241.78 | 241.97 | 1.00x | 1.1% |
| x86-64 | Hare | stb | 50.62 | 63.55 | 0.80x | 1.7% |
| x86-64 | Hare | sqlite | 8.54 | 8.57 | 1.00x | 4.6% |
| x86-64 | Hare | sqlite_bench | 322.80 | 322.29 | 1.00x | 2.3% |
| x86-64 | Hare | quickjs_bench | 70.47 | 70.45 | 1.00x | 1.6% |
| x86-64 | Zig | crypto | 148.00 | 148.17 | 1.00x | 0.8% |
| x86-64 | Zig | compress | 237.53 | 238.14 | 1.00x | 2.7% |
| x86-64 | Zig | stb | 49.59 | 48.25 | 1.03x | 1.9% |
| x86-64 | Zig | sqlite | 8.55 | 8.63 | 0.99x | 5.1% |
| x86-64 | Zig | sqlite_bench | 323.47 | 324.24 | 1.00x | 2.9% |
| x86-64 | Zig | quickjs_bench | 70.77 | 70.99 | 1.00x | 1.8% |
| ARM64 | C | crypto | 117.77 | 117.74 | 1.00x | 2.6% |
| ARM64 | C | compress | 215.16 | 214.81 | 1.00x | 5.4% |
| ARM64 | C | stb | 32.13 | 31.70 | 1.01x | 0.2% |
| ARM64 | C | sqlite | 5.72 | 5.68 | 1.01x | 24.6% |
| ARM64 | C | sqlite_bench | 213.45 | 213.89 | 1.00x | 1.6% |
| ARM64 | C | quickjs_bench | 46.43 | 46.47 | 1.00x | 0.5% |
| ARM64 | Fortran | crypto | 117.73 | 117.78 | 1.00x | 1.7% |
| ARM64 | Fortran | compress | 214.81 | 214.88 | 1.00x | 5.6% |
| ARM64 | Fortran | stb | 33.07 | 31.85 | 1.04x | 0.2% |
| ARM64 | Fortran | sqlite | 5.71 | 5.77 | 0.99x | 1.7% |
| ARM64 | Fortran | sqlite_bench | 213.55 | 214.66 | 0.99x | 1.8% |
| ARM64 | Fortran | quickjs_bench | 46.51 | 46.70 | 1.00x | 0.5% |
| ARM64 | Modula-2 | crypto | 117.92 | 118.43 | 1.00x | 2.5% |
| ARM64 | Modula-2 | compress | 215.03 | 215.43 | 1.00x | 6.6% |
| ARM64 | Modula-2 | stb | 41.48 | 41.67 | 1.00x | 0.2% |
| ARM64 | Modula-2 | sqlite | 5.69 | 6.24 | 0.91x | 0.8% |
| ARM64 | Modula-2 | sqlite_bench | 213.74 | 214.76 | 1.00x | 1.6% |
| ARM64 | Modula-2 | quickjs_bench | 46.42 | 47.14 | 0.98x | 0.4% |
| ARM64 | C3 | crypto | 117.76 | 117.67 | 1.00x | 2.6% |
| ARM64 | C3 | compress | 214.78 | 214.90 | 1.00x | 1.6% |
| ARM64 | C3 | stb | 38.59 | 31.19 | 1.24x | 0.1% |
| ARM64 | C3 | sqlite | 5.67 | 5.69 | 1.00x | 2.1% |
| ARM64 | C3 | sqlite_bench | 213.41 | 213.58 | 1.00x | 1.5% |
| ARM64 | C3 | quickjs_bench | 46.56 | 46.44 | 1.00x | 6.5% |
| ARM64 | Hare | crypto | 117.86 | 117.73 | 1.00x | 2.6% |
| ARM64 | Hare | compress | 214.73 | 214.74 | 1.00x | 1.5% |
| ARM64 | Hare | stb | 32.62 | 32.38 | 1.01x | 9.2% |
| ARM64 | Hare | sqlite | 5.68 | 5.67 | 1.00x | 0.7% |
| ARM64 | Hare | sqlite_bench | 213.67 | 213.62 | 1.00x | 1.7% |
| ARM64 | Hare | quickjs_bench | 46.46 | 46.45 | 1.00x | 6.7% |
| ARM64 | Zig | crypto | 117.76 | 117.75 | 1.00x | 2.7% |
| ARM64 | Zig | compress | 214.80 | 217.55 | 0.99x | 4.9% |
| ARM64 | Zig | stb | 32.64 | 31.13 | 1.05x | 0.2% |
| ARM64 | Zig | sqlite | 5.68 | 5.69 | 1.00x | 1.3% |
| ARM64 | Zig | sqlite_bench | 213.71 | 213.47 | 1.00x | 1.6% |
| ARM64 | Zig | quickjs_bench | 46.46 | 46.47 | 1.00x | 0.4% |
