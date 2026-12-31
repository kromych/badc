# Debug

- `F9` sets a breakpoint. `F5` debugs the active file's project without a
  `launch.json`, as does **Debug** above an entry point.
- `F10`, `F11` and `Shift+F11` step over, into and out of a call. The
  Variables view expands structures, arrays and pointers; hovers and
  watches take a name with members, elements, `*` and `&`, as in
  `p->next->val`, `arr[1]` and `&x`.
- **badc: Debug with Pointer Tracking** runs with `--track-pointers`: a
  heap access out of bounds or after a free, or a bad `free`, stops the
  program, its stack intact.
- C, C3, Fortran, Hare, Modula-2, Rust, and Zig programs debug; assembly
  does not run in the interpreter.
