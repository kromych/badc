# Live Assembly (-S), SSA IR & Target Switching

Inspect code generation side-by-side without leaving VS Code:

- Run **`badc: Show Assembly (-S)`** (`Ctrl+Alt+S` / `Cmd+Alt+S`), **`Show SSA IR`**, or **`Show Preprocessed (-E)`**
- Move your cursor in source code to highlight all generated instructions in the split view (and click an assembly line to jump back to the source line)
- Click the **`badc: linux-x64`** and **`-O` / `-O0`** status bar pills to switch between x86-64 and AArch64 targets and watch the listing update live
