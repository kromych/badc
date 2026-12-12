# badc for VS Code

The extension gives VS Code the languages badc compiles.

## Languages

| Language | Id | Files |
|---|---|---|
| C | `c` (VS Code's) | `.c`, `.h` |
| Modula-2 | `badc-modula2` | `.mod`, `.def`, `.m2`, `.mi` |
| Hare | `badc-hare` | `.ha` |
| C3 | `badc-c3` | `.c3`, `.c3i` |
| Zig | `badc-zig` | `.zig` |
| Fortran, free form | `badc-fortran` | `.f90`, `.f95`, `.f03`, `.f08` |
| Fortran, fixed form | `badc-fortran-fixed` | `.f`, `.for`, `.f77`, `.ftn` |
| Assembly | `badc-asm` | `.s`, `.S`, `.sx`, `.asm` |
| badc SSA | `badc-ssa` | `.ssa` |

Each has a TextMate grammar and a language configuration (comments,
brackets, auto-closing pairs, and for free-form Fortran the indentation of
its block constructs). The upper-case Fortran extensions, which badc
preprocesses, map to the same languages. The fixed-form grammar follows
badc's reading of a line: `C`, `c`, `*`, `!` or `D` in column 1 make a
comment line, columns 1-5 hold the label, a character in column 6 continues
the previous line, and text past column 72 is a comment;
`-ffixed-line-length-N` does not reach the grammar.

Snippets cover C (`#pragma dylib`, `binding`, `entrypoint` and `subsystem`),
Modula-2, Hare, C3, Zig and Fortran.

## Building

    python3 vscode/build.py          # check the manifest
    python3 vscode/build.py --vsix   # and write vscode/dist/badc-vscode-<version>.vsix
    code --install-extension vscode/dist/badc-vscode-0.5.3.vsix

`vscode/.vscode/launch.json` starts an Extension Development Host on the
`vscode/` directory.

## Tests

    node vscode/test/run_tests.mjs [group...]

Each `test/<group>.test.mjs` is a group; the runner prints each test and
the counts. The manifest group checks the files the manifest names, that
every grammar and configuration regex compiles, that each extension maps to
the language the playground's highlighter gives it, and the scopes of a
sample line in each language.
