# Run

badc runs a program in its interpreter, the playground's module, inside
VS Code; nothing else is installed.

- **Run** above an entry point -- C's `main`, a Modula-2 program module,
  Hare's `export fn main`, C3's, Rust's, and Zig's `fn main`, a Fortran
  `program` -- or `Ctrl+Alt+R` (`Cmd+Alt+R` on macOS) runs the active
  file's project: the file and the sources beside it, unsaved text
  included. For Rust, that is the crate of the file.
- The program's output goes to the **badc Run** terminal; `Ctrl+C` in it,
  or **badc: Stop Run**, ends the program.
- The status bar chooses the target and `-O` or `-O0`.
- **badc: New Project from Playground Example** writes one of the
  playground's examples to a folder.
