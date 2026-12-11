# Source-Level SSA Debugging & Pointer Tracking

Debug C, Modula-2, Hare, and C3 with zero `launch.json` setup:

- Press **`F9`** on any executable line to set a breakpoint
- Press **`F5`** (or click the **`Debug`** CodeLens) to launch the built-in SSA debugger
- Step Over (`F10`), Step Into (`F11`), Step Out (`Shift+F11`), and inspect call stack frames
- Expand structs, arrays, and pointers lazily in the **Variables** view, or hover / watch expressions like `p->val`, `p->next->val`, `arr[2]`, and `&x`
- Run **`badc: Debug with Pointer Tracking (--track-pointers)`** to stop post-mortem on use-after-free and out-of-bounds bugs with the full call stack intact
