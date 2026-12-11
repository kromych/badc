// Interactive after-install trainer and native VS Code Walkthrough driver.
// Writes isolated lesson files into extension globalStorage (never modifying
// the user's workspace) and tracks lesson completion in `globalState`.
import { mkdirSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { readSettings } from "./config.mjs";

const WELCOME_STATE_KEY = "badc.welcomeShownVersion";
const COMPLETED_STATE_KEY = "badc.trainerCompleted";

export const TRAINER_LESSONS = [
  {
    id: "run",
    order: 1,
    title: "1. Run Now (C, Modula-2, Hare, C3)",
    summary: "Execute source files immediately in the embedded WASM SSA interpreter with live output.",
    cursorLine: 0,
    filesByLang: {
      c: [
        {
          name: "lesson1_run.c",
          content: [
            "/* Lesson 1: Run Now",
            " * Try clicking the `Run` CodeLens above main(), or press Ctrl+Alt+R / Cmd+Alt+R.",
            " * Notice you do not even need to save edits before re-running.",
            " */",
            "#include <stdio.h>",
            "",
            "static long fib(int n) {",
            "    long a = 0, b = 1;",
            "    for (int i = 0; i < n; i++) {",
            "        long t = a + b;",
            "        a = b;",
            "        b = t;",
            "    }",
            "    return a;",
            "}",
            "",
            "int main(void) {",
            '    printf("badc Run Now works!\\n");',
            "    for (int i = 0; i <= 8; i++) {",
            '        printf("fib(%d) = %ld\\n", i, fib(i));',
            "    }",
            "    return 0;",
            "}",
            "",
          ].join("\n"),
        },
      ],
      modula2: [
        {
          name: "Lesson1Run.mod",
          content: [
            "(* Lesson 1: Run Now (Modula-2)",
            " * Click the `Run` CodeLens above MODULE Lesson1Run, or press Ctrl+Alt+R / Cmd+Alt+R.",
            " *)",
            "MODULE Lesson1Run;",
            "",
            "FROM STextIO IMPORT WriteString, WriteLn;",
            "FROM SWholeIO IMPORT WriteCard;",
            "",
            "VAR i: CARDINAL;",
            "",
            "BEGIN",
            '  WriteString("Hello from Modula-2 in badc!");',
            "  WriteLn;",
            "  FOR i := 1 TO 6 DO",
            "    WriteCard(i * i, 4);",
            "  END;",
            "  WriteLn;",
            "END Lesson1Run.",
            "",
          ].join("\n"),
        },
      ],
      hare: [
        {
          name: "lesson1_run.ha",
          content: [
            "// Lesson 1: Run Now (Hare)",
            "// Click the `Run` CodeLens above `export fn main`, or press Ctrl+Alt+R / Cmd+Alt+R.",
            '@symbol("puts") fn puts(s: *const u8) int;',
            "",
            "export fn main() void = {",
            '\t_ = puts("Hello from Hare in badc!\\0": *const u8);',
            "};",
            "",
          ].join("\n"),
        },
      ],
      c3: [
        {
          name: "lesson1_run.c3",
          content: [
            "// Lesson 1: Run Now (C3)",
            "// Click the `Run` CodeLens above `fn int main`, or press Ctrl+Alt+R / Cmd+Alt+R.",
            "module lesson1;",
            "import std::io;",
            "",
            "fn int main() {",
            '    io::printn("Hello from C3 in badc!");',
            "    for (int i = 1; i <= 5; i++) {",
            '        io::printfn("%d^2 = %d", i, i * i);',
            "    }",
            "    return 0;",
            "}",
            "",
          ].join("\n"),
        },
      ],
    },
  },
  {
    id: "debug",
    order: 2,
    title: "2. SSA Debugger & --track-pointers",
    summary: "Set breakpoints, inspect pointers/structs, evaluate `p->val`, and catch use-after-free faults.",
    cursorLine: 15,
    files: [
      {
        name: "lesson2_debug.c",
        content: [
          "/* Lesson 2: Interactive SSA Debugger & Pointer Tracking",
          " * 1. Set a breakpoint on line 16 (`g_total += p->val;`) with F9.",
          " * 2. Press F5 (or click `Debug` above main).",
          " * 3. Expand `p` in Variables, or hover/Watch `p->val` and `p->next->val`.",
          " * 4. To test post-mortem memory fault debugging, change TRIGGER_UAF to 1",
          " *    and run `badc: Debug with Pointer Tracking (--track-pointers)`.",
          " */",
          "#include <stdio.h>",
          "#include <stdlib.h>",
          "",
          "#define TRIGGER_UAF 0",
          "",
          "struct Node { int val; struct Node *next; };",
          "int g_total = 0;",
          "",
          "int sum_list(struct Node *p) {",
          "    if (!p) return 0;",
          "    int sub = sum_list(p->next);",
          "    g_total += p->val; /* <-- Set a breakpoint here (F9) */",
          "    return p->val + sub;",
          "}",
          "",
          "int main(void) {",
          "    struct Node b = { 30, 0 };",
          "    struct Node a = { 12, &b };",
          "    int ans = sum_list(&a);",
          '    printf("sum = %d (g_total = %d)\\n", ans, g_total);',
          "#if TRIGGER_UAF",
          "    int *dangling = malloc(sizeof(int));",
          "    *dangling = 99;",
          "    free(dangling);",
          "    return *dangling; /* Caught post-mortem by --track-pointers */",
          "#endif",
          "    return 0;",
          "}",
          "",
        ].join("\n"),
      },
    ],
  },
  {
    id: "inspect",
    order: 3,
    title: "3. Live Assembly (-S), SSA IR & Target Switching",
    summary: "Move your cursor to highlight matching x86-64/AArch64 instructions and flip -O / -O0 live.",
    cursorLine: 10,
    files: [
      {
        name: "lesson3_inspect.c",
        content: [
          "/* Lesson 3: Live Assembly (-S) & SSA IR",
          " * Move the cursor across lines 11-16 and watch matching instructions highlight",
          " * in the Assembly pane on the right (and click assembly lines to jump back!).",
          " * Use the bottom-left status bar to toggle `-O` / `-O0` or switch targets",
          " * (linux-x64 <-> macos-aarch64) and see the listing update live.",
          " */",
          "#include <stddef.h>",
          "#include <stdint.h>",
          "",
          "uint64_t dot_product(const uint32_t *a, const uint32_t *b, size_t n) {",
          "    uint64_t sum = 0;",
          "    for (size_t i = 0; i < n; i++) {",
          "        sum += (uint64_t)a[i] * (uint64_t)b[i];",
          "    }",
          "    return sum;",
          "}",
          "",
          "int main(void) {",
          "    uint32_t x[4] = { 1, 2, 3, 4 };",
          "    uint32_t y[4] = { 10, 20, 30, 40 };",
          "    return (int)dot_product(x, y, 4);",
          "}",
          "",
        ].join("\n"),
      },
    ],
  },
  {
    id: "diagnostics",
    order: 4,
    title: "4. Live Diagnostics & --explain Quick Fixes",
    summary: "See badc diagnostic codes in Problems and open built-in `--explain` docs from the lightbulb.",
    cursorLine: 8,
    files: [
      {
        name: "lesson4_diagnostics.c",
        content: [
          "/* Lesson 4: Live Diagnostics & --explain",
          " * Place the cursor on the underlined warning below (`unused_value`),",
          " * press Cmd+. / Ctrl+. (Quick Fix), and select `Explain badc diagnostic B2001`.",
          " */",
          "#include <stdio.h>",
          "",
          "int main(void) {",
          "    int unused_value = 123;",
          '    printf("Diagnostics demo\\n");',
          "    return 0;",
          "}",
          "",
        ].join("\n"),
      },
    ],
  },
  {
    id: "build",
    order: 5,
    title: "5. Cross-Platform Native Build & -I / -L Paths",
    summary: "Emit ELF, Mach-O, or PE binaries, configure -I include paths and -L library paths, and sign outputs.",
    cursorLine: 7,
    files: [
      {
        name: "include/greeter.h",
        content: [
          "#ifndef LESSON5_GREETER_H",
          "#define LESSON5_GREETER_H",
          "",
          '#define LESSON5_MESSAGE "Built with badc!"',
          "",
          "#endif",
          "",
        ].join("\n"),
      },
      {
        name: "lesson5_build.c",
        content: [
          "/* Lesson 5: Cross-Platform Build, Include Paths (-I) & Library Paths (-L)",
          " * 1. Run `badc: Build Native Binary...` to cross-compile for Linux, macOS, or Windows.",
          " * 2. Pick Bundled WASM (zero toolchain) or Native CLI (`badc`) for host `-L` libraries.",
          " * 3. Use `badc: Configure Include Paths (-I)...` and `Configure Library Paths (-L)...`",
          " *    to add project header and library directories.",
          " */",
          "#include <stdio.h>",
          '#include "include/greeter.h"',
          "",
          "int main(void) {",
          '    printf("%s\\n", LESSON5_MESSAGE);',
          "    return 0;",
          "}",
          "",
        ].join("\n"),
      },
    ],
    leadFile: "lesson5_build.c",
  },
];

export class BadcTrainer {
  constructor({ vscode, context, diagnosticsManager, inspectManager }) {
    this.vscode = vscode;
    this.context = context;
    this.diagnosticsManager = diagnosticsManager;
    this.inspectManager = inspectManager;
  }

  #trainerBaseDir() {
    const storagePath = this.context?.globalStorageUri?.fsPath;
    if (storagePath) return path.join(storagePath, "trainer");
    return path.join(os.tmpdir(), "badc-vscode-trainer");
  }

  getCompletedLessons() {
    const raw = this.context?.globalState?.get(COMPLETED_STATE_KEY, []);
    return new Set(Array.isArray(raw) ? raw : []);
  }

  async markCompleted(lessonId) {
    if (!lessonId || !this.context?.globalState) return;
    const completed = this.getCompletedLessons();
    if (completed.has(lessonId)) return;
    completed.add(lessonId);
    await this.context.globalState.update(COMPLETED_STATE_KEY, [...completed]);
  }

  async resetProgress() {
    if (!this.context?.globalState) return;
    await this.context.globalState.update(COMPLETED_STATE_KEY, []);
    await this.context.globalState.update(WELCOME_STATE_KEY, undefined);
  }

  async openWalkthrough() {
    await this.vscode.commands.executeCommand(
      "workbench.action.openWalkthrough",
      "badc.badc-vscode#badc.gettingStarted",
      false
    );
  }

  async maybeShowWelcome(version) {
    const settings = readSettings(this.vscode);
    if (!settings.showWelcomeOnInstall) return false;
    const shown = this.context?.globalState?.get(WELCOME_STATE_KEY);
    if (shown === version) return false;
    await this.context?.globalState?.update(WELCOME_STATE_KEY, version);

    const choice = await this.vscode.window.showInformationMessage(
      "badc is ready (C, Modula-2, Hare, C3, Assembly -- zero toolchain needed). Start a 2-minute interactive tour?",
      "Start Interactive Trainer",
      "Open Walkthrough",
      "Don't Show Again"
    );
    if (choice === "Start Interactive Trainer") {
      await this.openMenu();
    } else if (choice === "Open Walkthrough") {
      await this.openWalkthrough();
    } else if (choice === "Don't Show Again") {
      const cfg = this.vscode.workspace.getConfiguration("badc");
      await cfg.update("showWelcomeOnInstall", false, this.vscode.ConfigurationTarget?.Global ?? 1);
    }
    return true;
  }

  async openMenu() {
    const completed = this.getCompletedLessons();
    const items = [
      ...TRAINER_LESSONS.map((lesson) => ({
        id: lesson.id,
        label: `${completed.has(lesson.id) ? "$(pass)" : "$(circle-outline)"} ${lesson.title}`,
        description: completed.has(lesson.id) ? "Completed" : "",
        detail: lesson.summary,
      })),
      {
        id: "__walkthrough__",
        label: "$(book) Open VS Code Getting Started Walkthrough",
        detail: "Visual side-by-side onboarding checklist in the Welcome view",
      },
      {
        id: "__reset__",
        label: "$(refresh) Reset Trainer Progress",
        detail: `${completed.size} of ${TRAINER_LESSONS.length} lessons completed`,
      },
    ];

    const pick = await this.vscode.window.showQuickPick(items, {
      title: `badc Interactive Trainer (${completed.size}/${TRAINER_LESSONS.length} completed)`,
      placeHolder: "Choose a hands-on lesson to open in a scratch sandbox",
    });
    if (!pick) return null;
    if (pick.id === "__walkthrough__") {
      await this.openWalkthrough();
      return "walkthrough";
    }
    if (pick.id === "__reset__") {
      await this.resetProgress();
      this.vscode.window.showInformationMessage("badc trainer progress has been reset.");
      return "reset";
    }
    return await this.startLesson(pick.id);
  }

  async startLesson(lessonId = "run", { lang = null } = {}) {
    const lesson = TRAINER_LESSONS.find((l) => l.id === lessonId) || TRAINER_LESSONS[0];
    let files = lesson.files;
    let chosenLang = lang || "c";

    if (lesson.filesByLang) {
      if (!lang) {
        const pick = await this.vscode.window.showQuickPick(
          [
            { id: "c", label: "C (C17)", description: "lesson1_run.c" },
            { id: "modula2", label: "Modula-2 (ISO)", description: "Lesson1Run.mod" },
            { id: "hare", label: "Hare", description: "lesson1_run.ha" },
            { id: "c3", label: "C3", description: "lesson1_run.c3" },
          ],
          { title: "Lesson 1: Pick a Language to Run" }
        );
        if (!pick) return null;
        chosenLang = pick.id;
      }
      files = lesson.filesByLang[chosenLang] || lesson.filesByLang.c;
    }

    const dir = path.join(
      this.#trainerBaseDir(),
      lesson.filesByLang ? `${lesson.id}-${chosenLang}` : lesson.id
    );
    mkdirSync(dir, { recursive: true });

    let leadPath = null;
    for (const f of files) {
      const full = path.join(dir, f.name);
      mkdirSync(path.dirname(full), { recursive: true });
      writeFileSync(full, f.content, "utf8");
      if (!leadPath || f.name === lesson.leadFile) {
        leadPath = full;
      }
    }

    const uri = this.vscode.Uri.file(leadPath);
    const doc = await this.vscode.workspace.openTextDocument(uri);
    const editor = await this.vscode.window.showTextDocument(doc, { preview: false });

    if (editor && lesson.cursorLine > 0 && typeof this.vscode.Selection === "function") {
      const ln = Math.min(lesson.cursorLine, Math.max(0, doc.lineCount - 1));
      const pos = new this.vscode.Position(ln, 0);
      editor.selection = new this.vscode.Selection(pos, pos);
    }

    const nextIdx = TRAINER_LESSONS.findIndex((l) => l.id === lesson.id) + 1;
    const nextLesson = nextIdx < TRAINER_LESSONS.length ? TRAINER_LESSONS[nextIdx] : null;
    const nextBtn = nextLesson ? `Next: ${nextLesson.title}` : "Done";

    // Run lesson-specific interactive setup and offer guided actions.
    if (lesson.id === "run") {
      const act = await this.vscode.window.showInformationMessage(
        "Lesson 1 ready: click Run Now (or Ctrl+Alt+R / Cmd+Alt+R) to execute in the embedded WASM VM.",
        "Run Now",
        nextBtn
      );
      if (act === "Run Now") {
        await this.vscode.commands.executeCommand("badc.runFile", uri);
      } else if (nextLesson && act === nextBtn) {
        await this.startLesson(nextLesson.id);
      }
    } else if (lesson.id === "debug") {
      const act = await this.vscode.window.showInformationMessage(
        "Lesson 2 ready: toggle a breakpoint on line 19 with F9, then Debug -- or try --track-pointers!",
        "Debug Now",
        "Debug (--track-pointers)",
        nextBtn
      );
      if (act === "Debug Now") {
        await this.vscode.commands.executeCommand("badc.debugFile", uri);
      } else if (act === "Debug (--track-pointers)") {
        await this.vscode.commands.executeCommand("badc.debugWithTrackPointers", uri);
      } else if (nextLesson && act === nextBtn) {
        await this.startLesson(nextLesson.id);
      }
    } else if (lesson.id === "inspect") {
      if (this.inspectManager) {
        await this.inspectManager.openView("asm", uri);
      }
      const act = await this.vscode.window.showInformationMessage(
        "Lesson 3: Live Assembly (-S) is open beside your code. Move the cursor to highlight matching instructions!",
        "Toggle -O / -O0",
        "Switch Target",
        nextBtn
      );
      if (act === "Toggle -O / -O0") {
        await this.vscode.commands.executeCommand("badc.toggleOptimize");
      } else if (act === "Switch Target") {
        await this.vscode.commands.executeCommand("badc.selectTarget");
      } else if (nextLesson && act === nextBtn) {
        await this.startLesson(nextLesson.id);
      }
    } else if (lesson.id === "diagnostics") {
      if (this.diagnosticsManager) {
        await this.diagnosticsManager.checkDocument(doc);
      }
      const act = await this.vscode.window.showInformationMessage(
        "Lesson 4: badc flagged `unused_value` with B2001. Open Quick Fix (Cmd+.) or click Explain B2001.",
        "Explain B2001",
        nextBtn
      );
      if (act === "Explain B2001") {
        await this.vscode.commands.executeCommand("badc.explainDiagnostic", "B2001");
      } else if (nextLesson && act === nextBtn) {
        await this.startLesson(nextLesson.id);
      }
    } else if (lesson.id === "build") {
      const act = await this.vscode.window.showInformationMessage(
        "Lesson 5: Cross-compile for any target, or add -I include paths and -L library paths for native builds.",
        "Build Native Binary...",
        "Configure -I Include Paths",
        "Configure -L Library Paths"
      );
      if (act === "Build Native Binary...") {
        await this.vscode.commands.executeCommand("badc.buildBinary", editor);
      } else if (act === "Configure -I Include Paths") {
        await this.vscode.commands.executeCommand("badc.configureIncludePaths");
      } else if (act === "Configure -L Library Paths") {
        await this.vscode.commands.executeCommand("badc.configureLibraryPaths");
      }
    }

    return { lessonId: lesson.id, dir, leadPath };
  }
}
