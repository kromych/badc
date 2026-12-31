//! The SSA VM's execution under the debugger and in the plain run: stepping
//! as gdb and lldb step, breakpoints, pauses, the program's phases, library
//! callbacks, coroutines and the memory bound, each checked on x86-64 Linux
//! and on the host's own target.

use crate::{
    CompileOptions, Compiler, DebugStop, Host, Overwrite, StepMode, StopReason, Target, Vm,
    VmDebugger,
};

use StepMode::{Continue, StartPaused, StepInto, StepOut, StepOver};
use StopReason::{Breakpoint, Entry, Pause, Step};

#[derive(Default)]
struct CaptureHost {
    stdout: String,
}

impl Host for CaptureHost {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn read(&mut self, _fd: i64, _buf: &mut [u8]) -> i64 {
        0
    }
    fn write(&mut self, _fd: i64, buf: &[u8]) -> i64 {
        self.stdout.push_str(&String::from_utf8_lossy(buf));
        buf.len() as i64
    }
    fn getenv(&mut self, _name: &str) -> Option<String> {
        None
    }
    fn setenv(&mut self, _name: &str, _value: &str, _overwrite: Overwrite) {}
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<String> {
        None
    }
}

/// x86-64 Linux, and the host's own target when it has another.
fn targets() -> Vec<Target> {
    let mut targets = vec![Target::LinuxX64];
    targets.extend(Target::native_host().filter(|&t| t != Target::LinuxX64));
    targets
}

/// `text` as the target's C library writes it to a text stream: CR before
/// each LF on Windows.
fn written(text: &str, target: Target) -> String {
    if target.is_windows() {
        text.replace('\n', "\r\n")
    } else {
        text.to_string()
    }
}

fn compile(src: &str, target: Target) -> crate::Program {
    let opts = CompileOptions::default().with_source_label("main.c");
    Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .expect("compile C test source")
}

fn debug_c(src: &str, target: Target) -> VmDebugger<CaptureHost> {
    VmDebugger::with_host(compile(src, target), CaptureHost::default()).with_user_files(["main.c"])
}

/// The plain run's result and output.
fn run_c(src: &str, target: Target) -> (Result<i64, String>, String) {
    let mut out = String::new();
    let res = Vm::with_host(compile(src, target), CaptureOut(&mut out)).run();
    (res.map_err(|e| e.to_string()), out)
}

/// A host that appends the program's output to a string.
struct CaptureOut<'a>(&'a mut String);

impl Host for CaptureOut<'_> {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn read(&mut self, _fd: i64, _buf: &mut [u8]) -> i64 {
        0
    }
    fn write(&mut self, _fd: i64, buf: &[u8]) -> i64 {
        self.0.push_str(&String::from_utf8_lossy(buf));
        buf.len() as i64
    }
    fn getenv(&mut self, _name: &str) -> Option<String> {
        None
    }
    fn setenv(&mut self, _name: &str, _value: &str, _overwrite: Overwrite) {}
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<String> {
        None
    }
}

/// A stop as the tests compare it: the reason, the line and the stack's
/// functions innermost first.
#[derive(Debug, PartialEq)]
enum Stop {
    Paused(StopReason, u32, Vec<String>),
    Yielded,
    Exited(i64),
    Faulted(String, Vec<String>),
}

fn paused(reason: StopReason, line: u32, stack: &[&str]) -> Stop {
    Stop::Paused(reason, line, stack.iter().map(|s| s.to_string()).collect())
}

fn stop<H: Host>(dbg: &VmDebugger<H>, stop: DebugStop) -> Stop {
    let stack = || dbg.stack_frames().into_iter().map(|f| f.function).collect();
    match stop {
        DebugStop::Paused {
            reason, location, ..
        } => Stop::Paused(reason, location.map_or(0, |l| l.line), stack()),
        DebugStop::Yielded { .. } | DebugStop::HostSuspended { .. } => Stop::Yielded,
        DebugStop::Exited { code, .. } => Stop::Exited(code),
        DebugStop::Faulted { error, .. } => Stop::Faulted(error, stack()),
    }
}

fn go<H: Host>(dbg: &mut VmDebugger<H>, mode: StepMode) -> Stop {
    run_for(dbg, mode, 1_000_000)
}

/// `resume(mode)` with a budget of `steps`.
fn run_for<H: Host>(dbg: &mut VmDebugger<H>, mode: StepMode, steps: usize) -> Stop {
    let s = dbg.resume(mode, steps).expect("resume");
    stop(dbg, s)
}

fn pause<H: Host>(dbg: &mut VmDebugger<H>) -> Stop {
    let s = dbg.pause_now().expect("pause");
    stop(dbg, s)
}

fn breakpoints<H: Host>(dbg: &mut VmDebugger<H>, lines: &[u32]) {
    let bps: Vec<_> = lines.iter().map(|&l| ("main.c".to_string(), l)).collect();
    let res = dbg.set_breakpoints(&bps);
    assert!(res.iter().all(|r| r.verified), "{res:?}");
}

fn var<H: Host>(dbg: &VmDebugger<H>, frame: usize, name: &str) -> String {
    let vars = dbg.frame_variables(frame);
    let all = vars.params.iter().chain(&vars.locals).chain(&vars.globals);
    all.into_iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no `{name}` in frame {frame}"))
        .value
        .clone()
}

const CALLS: &str = "\
int inner(int x) {
    int y = x + 1;
    return y;
}
int outer(int x) {
    return inner(x);
}
int add(int a, int b) {
    return a + b;
}
int main(void) {
    int r = add(outer(10), inner(20));
    return r;
}
";

#[test]
fn step_over_a_callees_last_line_stops_where_it_returns_to() {
    for target in targets() {
        let mut dbg = debug_c(CALLS, target);
        breakpoints(&mut dbg, &[3]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 3, &["inner", "outer", "main"])
        );
        assert_eq!(var(&dbg, 0, "x"), "10");
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 6, &["outer", "main"]));
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 12, &["main"]));
        // The sibling call on the line stops only at its breakpoint.
        assert_eq!(
            go(&mut dbg, StepOver),
            paused(Breakpoint, 3, &["inner", "main"])
        );
        assert_eq!(var(&dbg, 0, "x"), "20");
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 12, &["main"]));
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 13, &["main"]));
        assert_eq!(var(&dbg, 0, "r"), "32");
        assert_eq!(go(&mut dbg, StepOver), Stop::Exited(32));
    }
}

#[test]
fn step_over_runs_every_call_on_the_line() {
    for target in targets() {
        let mut dbg = debug_c(CALLS, target);
        assert_eq!(go(&mut dbg, StartPaused), paused(Entry, 12, &["main"]));
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 13, &["main"]));
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(32));
    }
}

#[test]
fn step_into_enters_each_call_and_returns_to_the_caller() {
    for target in targets() {
        let mut dbg = debug_c(CALLS, target);
        assert_eq!(go(&mut dbg, StartPaused), paused(Entry, 12, &["main"]));
        let mut seen = Vec::new();
        loop {
            match go(&mut dbg, StepInto) {
                Stop::Paused(Step, line, stack) => seen.push((line, stack.join("<"))),
                Stop::Exited(code) => {
                    assert_eq!(code, 32);
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        let want = [
            (6, "outer<main"),
            (2, "inner<outer<main"),
            (3, "inner<outer<main"),
            (6, "outer<main"),
            (12, "main"),
            (2, "inner<main"),
            (3, "inner<main"),
            (12, "main"),
            (9, "add<main"),
            (12, "main"),
            (13, "main"),
        ];
        let want: Vec<_> = want.iter().map(|&(l, s)| (l, s.to_string())).collect();
        assert_eq!(seen, want, "{target:?}");
    }
}

#[test]
fn step_out_stops_where_the_frame_returns_to() {
    for target in targets() {
        let mut dbg = debug_c(CALLS, target);
        breakpoints(&mut dbg, &[2]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 2, &["inner", "outer", "main"])
        );
        dbg.set_breakpoints(&[]);
        assert_eq!(go(&mut dbg, StepOut), paused(Step, 6, &["outer", "main"]));
        assert_eq!(go(&mut dbg, StepOut), paused(Step, 12, &["main"]));
        assert_eq!(go(&mut dbg, StepOut), Stop::Exited(32));
    }
}

const FACT: &str = "\
int fact(int n) {
    if (n <= 1)
        return 1;
    int sub = fact(n - 1);
    return n * sub;
}
int main(void) {
    int x = fact(3);
    return x;
}
";

#[test]
fn step_out_of_recursion_stops_in_each_caller() {
    for target in targets() {
        let mut dbg = debug_c(FACT, target);
        breakpoints(&mut dbg, &[3]);
        let base = paused(Breakpoint, 3, &["fact", "fact", "fact", "main"]);
        assert_eq!(go(&mut dbg, Continue), base);
        dbg.set_breakpoints(&[]);
        // Each stop is right after the return, before the result is stored.
        assert_eq!(
            go(&mut dbg, StepOut),
            paused(Step, 4, &["fact", "fact", "main"])
        );
        assert_eq!(var(&dbg, 0, "n"), "2");
        assert_eq!(
            go(&mut dbg, StepOver),
            paused(Step, 5, &["fact", "fact", "main"])
        );
        assert_eq!(var(&dbg, 0, "sub"), "1");
        assert_eq!(go(&mut dbg, StepOut), paused(Step, 4, &["fact", "main"]));
        assert_eq!(var(&dbg, 0, "n"), "3");
        assert_eq!(go(&mut dbg, StepOut), paused(Step, 8, &["main"]));
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 9, &["main"]));
        assert_eq!(var(&dbg, 0, "x"), "6");
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(6));
    }
}

#[test]
fn step_over_a_recursive_call_stops_only_at_breakpoints_inside_it() {
    for target in targets() {
        let mut dbg = debug_c(FACT, target);
        breakpoints(&mut dbg, &[4]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 4, &["fact", "main"])
        );
        dbg.set_breakpoints(&[]);
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 5, &["fact", "main"]));
        assert_eq!(var(&dbg, 0, "sub"), "2");

        let mut dbg = debug_c(FACT, target);
        breakpoints(&mut dbg, &[4]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 4, &["fact", "main"])
        );
        breakpoints(&mut dbg, &[3]);
        let base = paused(Breakpoint, 3, &["fact", "fact", "fact", "main"]);
        assert_eq!(go(&mut dbg, StepOver), base);
    }
}

#[test]
fn step_into_recursion_enters_the_next_level() {
    for target in targets() {
        let mut dbg = debug_c(FACT, target);
        breakpoints(&mut dbg, &[4]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 4, &["fact", "main"])
        );
        dbg.set_breakpoints(&[]);
        assert_eq!(
            go(&mut dbg, StepInto),
            paused(Step, 2, &["fact", "fact", "main"])
        );
        assert_eq!(var(&dbg, 0, "n"), "2");
        assert_eq!(
            go(&mut dbg, StepInto),
            paused(Step, 4, &["fact", "fact", "main"])
        );
        assert_eq!(
            go(&mut dbg, StepInto),
            paused(Step, 2, &["fact", "fact", "fact", "main"])
        );
        assert_eq!(
            go(&mut dbg, StepInto),
            paused(Step, 3, &["fact", "fact", "fact", "main"])
        );
        assert_eq!(
            go(&mut dbg, StepInto),
            paused(Step, 4, &["fact", "fact", "main"])
        );
    }
}

#[test]
fn a_breakpoint_on_a_single_line_loop_stops_at_each_iteration() {
    let src = "\
int main(void) {
    int sum = 0;
    for (int i = 0; i < 4; i++) sum += i;
    return sum;
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        breakpoints(&mut dbg, &[3]);
        let mut sums = Vec::new();
        loop {
            match go(&mut dbg, Continue) {
                Stop::Paused(Breakpoint, 3, _) => sums.push(var(&dbg, 0, "sum")),
                Stop::Exited(code) => {
                    assert_eq!(code, 6);
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        // The line's entry, then each jump back to its condition.
        assert_eq!(sums, ["0", "0", "1", "3", "6"]);
    }
}

#[test]
fn a_breakpoint_in_an_unknown_file_is_unverified_and_never_stops() {
    let src = "\
int main(void) {
    int a = 1;
    int b = a + 1;
    return b;
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        let res = dbg.set_breakpoints(&[("other.c".to_string(), 2), ("main.c".to_string(), 3)]);
        assert!(!res[0].verified);
        assert_eq!(res[0].resolved_line, None);
        assert!(res[1].verified);
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 3, &["main"]));
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(2));
    }
}

#[test]
fn a_pause_before_start_stops_at_the_entry_and_a_second_pause_runs_nothing() {
    let src = "\
int main(void) {
    int a = 1;
    int b = a + 1;
    return b;
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        assert_eq!(pause(&mut dbg), paused(Entry, 2, &["main"]));
        let steps = dbg.total_steps();
        assert_eq!(pause(&mut dbg), paused(Pause, 2, &["main"]));
        assert_eq!(dbg.total_steps(), steps);
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 3, &["main"]));
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(2));
    }
}

#[test]
fn a_step_after_a_pause_leaves_the_line_the_pause_reported() {
    let src = "\
int main(void) {
    volatile int n = 0;
    for (;;) {
        n++;
        n++;
    }
    return n;
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        for budget in 1..40 {
            let mut dbg2 = debug_c(src, target);
            assert_eq!(run_for(&mut dbg2, Continue, budget), Stop::Yielded);
            let Stop::Paused(Pause, line, _) = pause(&mut dbg2) else {
                panic!("pause");
            };
            let Stop::Paused(Step, next, _) = go(&mut dbg2, StepOver) else {
                panic!("step");
            };
            assert_ne!(line, next, "{target:?} budget {budget}");
        }
        assert_eq!(run_for(&mut dbg, Continue, 100), Stop::Yielded);
        assert!(matches!(pause(&mut dbg), Stop::Paused(Pause, 3..=5, _)));
    }
}

#[test]
fn a_main_whose_frame_cannot_be_entered_faults_as_the_plain_run_fails() {
    let src = "\
int main(void) {
    char big[9000000];
    big[0] = 1;
    return big[0];
}
";
    for target in targets() {
        let (res, _) = run_c(src, target);
        let err = res.expect_err("the stack holds 8 MiB");
        assert!(err.contains("stack overflow"), "{err}");
        let mut dbg = debug_c(src, target);
        for mode in [StartPaused, Continue, StepOver] {
            assert_eq!(go(&mut dbg, mode), Stop::Faulted(err.clone(), Vec::new()));
        }
        assert_eq!(pause(&mut dbg), Stop::Faulted(err.clone(), Vec::new()));
        assert!(dbg.is_finished());
    }
}

#[test]
fn a_constructor_that_cannot_run_faults_before_main() {
    let enter = "\
__attribute__((constructor)) static void init(void) {
    char big[9000000];
    big[0] = 1;
}
int main(void) {
    return 5;
}
";
    let fault = "\
static int *p;
__attribute__((constructor)) static void init(void) {
    *p = 1;
}
int main(void) {
    return 5;
}
";
    for target in targets() {
        for (src, stack) in [(enter, vec![]), (fault, vec!["init".to_string()])] {
            let (res, _) = run_c(src, target);
            let err = res.expect_err("the constructor fails");
            let mut dbg = debug_c(src, target);
            breakpoints(&mut dbg, &[6]);
            assert_eq!(
                go(&mut dbg, Continue),
                Stop::Faulted(err.clone(), stack.clone())
            );
            assert_eq!(go(&mut dbg, Continue), Stop::Faulted(err, stack));
        }
    }
}

#[cfg(feature = "linker")]
#[test]
fn constructors_main_and_destructors_run_in_order_under_the_debugger() {
    let src = "\
#include <stdio.h>
static int order;
__attribute__((constructor)) static void first(void) {
    order = order * 10 + 1;
}
__attribute__((destructor)) static void last(void) {
    printf(\"%d\\n\", order);
}
int main(void) {
    order = order * 10 + 2;
    return order;
}
";
    for target in targets() {
        assert_eq!(run_c(src, target), (Ok(12), written("12\n", target)));
        let mut dbg = debug_c(src, target);
        breakpoints(&mut dbg, &[4, 7, 10]);
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 4, &["first"]));
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 10, &["main"]));
        // Stepping out of main runs to the destructor's breakpoint.
        assert_eq!(go(&mut dbg, StepOut), paused(Breakpoint, 7, &["last"]));
        assert_eq!(dbg.host().stdout, "");
        // The destructor's last line returns to no caller.
        assert_eq!(go(&mut dbg, StepOver), Stop::Exited(12));
        assert_eq!(dbg.host().stdout, written("12\n", target));

        let mut dbg = debug_c(src, target);
        assert_eq!(go(&mut dbg, StartPaused), paused(Entry, 4, &["first"]));
    }
}

/// C17 7.22.4.4: `exit` calls the functions `atexit` registered, latest
/// first, a function registered meanwhile next; then the destructors run.
/// `abort` ends the program where it is (C17 7.22.4.1).
#[cfg(feature = "linker")]
#[test]
fn an_exit_runs_the_atexit_functions_then_the_destructors() {
    let in_init = "\
#include <stdlib.h>
__attribute__((constructor)) static void init(void) {
    exit(7);
}
int main(void) {
    return 5;
}
";
    let in_main = "\
#include <stdio.h>
#include <stdlib.h>
static void late(void) {
    puts(\"late\");
}
static void bye(void) {
    puts(\"bye\");
    atexit(late);
}
__attribute__((destructor)) static void last(void) {
    puts(\"fini\");
}
static void deep(int n) {
    if (n)
        deep(n - 1);
    exit(4);
}
int main(void) {
    atexit(bye);
    deep(3);
}
";
    let aborted = "\
#include <stdio.h>
#include <stdlib.h>
static void bye(void) {
    puts(\"bye\");
}
int main(void) {
    atexit(bye);
    abort();
}
";
    for target in targets() {
        assert_eq!(run_c(in_init, target), (Ok(7), String::new()));
        let mut dbg = debug_c(in_init, target);
        breakpoints(&mut dbg, &[6]);
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(7));

        let output = written("bye\nlate\nfini\n", target);
        assert_eq!(run_c(in_main, target), (Ok(4), output.clone()));
        let mut dbg = debug_c(in_main, target);
        breakpoints(&mut dbg, &[4, 7, 11]);
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 7, &["bye"]));
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 4, &["late"]));
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 11, &["last"]));
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(4));
        assert_eq!(dbg.host().stdout, output);

        let status = if target.is_windows() { 3 } else { 134 };
        assert_eq!(run_c(aborted, target), (Ok(status), String::new()));
    }
}

/// [`super::ATEXIT_BY_ADDRESS`] on every native target, `atexit` the
/// interpreter's.
#[cfg(feature = "headers")]
#[test]
fn atexit_is_a_function_on_every_target() {
    for target in Target::NATIVE {
        let run = run_c(super::ATEXIT_BY_ADDRESS, target);
        assert_eq!(run, (Ok(0), String::new()), "{target:?}");
    }
}

/// Constructors and destructors of three priorities, each constructor
/// registering an `atexit` handler.
const PRIORITIES: &str = "\
#include <stdio.h>
#include <stdlib.h>
static void h1(void) { puts(\"h1\"); }
static void h2(void) { puts(\"h2\"); }
static void h3(void) { puts(\"h3\"); }
__attribute__((constructor(101))) static void c1(void) { puts(\"c1\"); atexit(h1); }
__attribute__((destructor(101))) static void d1(void) { puts(\"d1\"); }
__attribute__((destructor(200))) static void d2(void) { puts(\"d2\"); }
__attribute__((constructor(200))) static void c2(void) { puts(\"c2\"); atexit(h2); }
__attribute__((destructor)) static void d3(void) { puts(\"d3\"); }
__attribute__((destructor)) static void d4(void) { puts(\"d4\"); }
__attribute__((constructor)) static void c3(void) { puts(\"c3\"); atexit(h3); }
int main(void) { puts(\"main\"); return 0; }
";

/// [`PRIORITIES`] on every native target. On Mach-O each destructor is registered
/// after its priority's constructors, as Apple clang registers them, so it
/// runs before the handlers those registered; elsewhere every destructor
/// runs after the handlers, as the C library walks `.fini_array` last.
#[cfg(feature = "linker")]
#[test]
fn destructors_run_where_the_targets_runtime_registers_them() {
    for target in Target::NATIVE {
        let order = if target.binary_format() == crate::badc_codegen::target::BinaryFormat::MachO {
            "c1 c2 c3 main d4 d3 h3 d2 h2 d1 h1"
        } else {
            "c1 c2 c3 main h3 h2 h1 d4 d3 d2 d1"
        };
        let (status, out) = run_c(PRIORITIES, target);
        assert_eq!(status, Ok(0), "{target:?}");
        assert_eq!(
            out.split_whitespace().collect::<Vec<_>>().join(" "),
            order,
            "{target:?}"
        );
    }
}

const SORT: &str = "\
#include <stdlib.h>
static int calls;
static int cmp(const void *a, const void *b) {
    int x = *(const int *)a, y = *(const int *)b;
    calls++;
    return (x > y) - (x < y);
}
int main(void) {
    int v[6] = {4, 2, 6, 5, 1, 3};
    qsort(v, 6, sizeof v[0], cmp);
    int k = 5;
    int *p = bsearch(&k, v, 6, sizeof v[0], cmp);
    return calls * 100 + v[0] * 10 + (int)(p - v);
}
";

#[cfg(feature = "headers")]
#[test]
fn breakpoints_stop_in_a_comparison_function_the_library_calls() {
    for target in targets() {
        let (res, _) = run_c(SORT, target);
        let code = res.expect("run");
        let calls = code / 100;
        assert_eq!(code % 100, 14);
        let mut dbg = debug_c(SORT, target);
        breakpoints(&mut dbg, &[5]);
        let mut hits = 0;
        loop {
            match go(&mut dbg, Continue) {
                Stop::Paused(Breakpoint, 5, stack) => {
                    assert_eq!(stack, ["cmp", "main"]);
                    let caller = &dbg.stack_frames()[1];
                    assert!(caller.line == 10 || caller.line == 12, "{caller:?}");
                    hits += 1;
                }
                Stop::Exited(c) => {
                    assert_eq!(c, code);
                    break;
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(hits, calls, "{target:?}");
    }
}

#[cfg(feature = "headers")]
#[test]
fn a_step_in_a_comparison_function_returns_past_the_library_call() {
    for target in targets() {
        let mut dbg = debug_c(SORT, target);
        breakpoints(&mut dbg, &[6]);
        assert_eq!(
            go(&mut dbg, Continue),
            paused(Breakpoint, 6, &["cmp", "main"])
        );
        dbg.set_breakpoints(&[]);
        assert_eq!(go(&mut dbg, StepOver), paused(Step, 11, &["main"]));
        assert_eq!(go(&mut dbg, StepInto), paused(Step, 12, &["main"]));
        // Step into steps over the library function, as over one without
        // line information.
        assert_eq!(go(&mut dbg, StepInto), paused(Step, 13, &["main"]));
    }
}

#[cfg(feature = "headers")]
#[test]
fn a_comparison_function_that_never_returns_yields_and_pauses() {
    let src = "\
#include <stdlib.h>
static int spin(const void *a, const void *b) {
    volatile int n = 0;
    for (;;)
        n++;
    return 0;
}
int main(void) {
    int v[2] = {2, 1};
    qsort(v, 2, sizeof v[0], spin);
    return v[0];
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        assert_eq!(run_for(&mut dbg, Continue, 1000), Stop::Yielded);
        let s = dbg.resume_slice(1000).expect("slice");
        assert_eq!(stop(&dbg, s), Stop::Yielded);
        let Stop::Paused(Pause, line, stack) = pause(&mut dbg) else {
            panic!("pause");
        };
        assert!((4..=5).contains(&line), "{line}");
        assert_eq!(stack, ["spin", "main"]);
        let Stop::Paused(Step, next, stack) = go(&mut dbg, StepOver) else {
            panic!("step");
        };
        assert_ne!(line, next);
        assert_eq!(stack, ["spin", "main"]);
    }
}

#[cfg(feature = "headers")]
#[test]
fn the_library_calls_back_through_nested_and_imported_comparisons() {
    let src = "\
#include <stdlib.h>
#include <string.h>
static int depth;
static int by_value(const void *a, const void *b) {
    return *(const int *)a - *(const int *)b;
}
static int nested(const void *a, const void *b) {
    int va = *(const int *)a, vb = *(const int *)b;
    int x[2] = {vb, va};
    depth++;
    qsort(x, 2, sizeof x[0], by_value);
    return va == vb ? 0 : x[0] == va ? -1 : 1;
}
int main(void) {
    int v[5] = {5, 3, 4, 1, 2};
    qsort(v, 5, sizeof v[0], nested);
    int (*cmp)(const char *, const char *) = strcmp;
    char w[3][6] = {\"pear\", \"fig\", \"apple\"};
    qsort(w, 3, sizeof w[0], (int (*)(const void *, const void *))cmp);
    int ok = 1;
    for (int i = 0; i < 5; i++)
        ok &= v[i] == i + 1;
    return ok * 100 + (w[0][0] == 'a') * 10 + (depth > 0);
}
";
    for target in targets() {
        assert_eq!(run_c(src, target), (Ok(111), String::new()), "{target:?}");
        let mut dbg = debug_c(src, target);
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(111));
        let mut dbg = debug_c(src, target);
        breakpoints(&mut dbg, &[5]);
        let stack = ["by_value", "nested", "main"];
        assert_eq!(go(&mut dbg, Continue), paused(Breakpoint, 5, &stack));
    }
}

#[test]
fn a_stack_deeper_than_the_frame_cap_keeps_both_ends_and_steps_out() {
    let src = "\
int down(int n) {
    if (n == 0)
        return 7;
    return down(n - 1) + 1;
}
int main(void) {
    return down(200);
}
";
    for target in targets() {
        let mut dbg = debug_c(src, target);
        breakpoints(&mut dbg, &[3]);
        assert!(matches!(
            go(&mut dbg, Continue),
            Stop::Paused(Breakpoint, 3, _)
        ));
        let frames = dbg.stack_frames();
        let indices: Vec<usize> = frames.iter().map(|f| f.index).collect();
        let want: Vec<usize> = (0..120).chain(194..202).collect();
        assert_eq!(indices, want);
        assert_eq!(frames.last().unwrap().function, "main");
        let mut ids: Vec<u64> = frames.iter().map(|f| f.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 128);
        dbg.set_breakpoints(&[]);
        assert!(matches!(go(&mut dbg, StepOut), Stop::Paused(Step, 4, _)));
        let frames = dbg.stack_frames();
        assert_eq!(frames.len(), 128);
        assert_eq!((frames[0].function.as_str(), frames[0].line), ("down", 4));
        assert_eq!(frames.last().unwrap().index, 200);
        assert_eq!(var(&dbg, 0, "n"), "1");
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(207));
    }
}

#[cfg(feature = "modula2")]
#[test]
fn coroutines_switch_under_the_debugger_as_in_the_plain_run() {
    use crate::m2;
    let src = "\
MODULE Main;
IMPORT COROUTINES, SYSTEM;
VAR
  mainCr, prodCr: COROUTINES.COROUTINE;
  ws: ARRAY [0..16383] OF SYSTEM.LOC;
  shared, total: INTEGER;
PROCEDURE Producer;
  VAR i: INTEGER;
BEGIN
  FOR i := 1 TO 3 DO
    shared := i * 10;
    COROUTINES.TRANSFER(prodCr, mainCr)
  END;
  LOOP COROUTINES.TRANSFER(prodCr, mainCr) END
END Producer;
BEGIN
  total := 0;
  COROUTINES.NEWCOROUTINE(Producer, SYSTEM.ADR(ws), SIZE(ws), prodCr, 0);
  COROUTINES.TRANSFER(mainCr, prodCr);
  INC(total, shared);
  COROUTINES.TRANSFER(mainCr, prodCr);
  INC(total, shared);
  COROUTINES.TRANSFER(mainCr, prodCr);
  INC(total, shared);
  HALT(total)
END Main.
";
    for target in targets() {
        let compile = || {
            let mut opts = m2::CompileOptions {
                target,
                ..Default::default()
            };
            opts.source_names.push((1, "Main.mod".to_string()));
            let parse = opts.parse.clone().with_unit(1);
            let unit = m2::parse_with_options(src, parse).expect("parse");
            m2::compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile")
        };
        assert_eq!(Vm::new(compile()).run().expect("run"), 60);
        let new = || {
            VmDebugger::with_host(compile(), CaptureHost::default()).with_user_files(["Main.mod"])
        };
        let mut dbg = new();
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(60));

        let mut dbg = new();
        let bps = [("Main.mod".to_string(), 11), ("Main.mod".to_string(), 20)];
        assert!(dbg.set_breakpoints(&bps).iter().all(|b| b.verified));
        // The producer runs on its own stack, which the stack view shows.
        let Stop::Paused(Breakpoint, 11, stack) = go(&mut dbg, Continue) else {
            panic!("the producer's breakpoint");
        };
        assert_eq!(stack[0], "Producer");
        let frames = dbg.stack_frames();
        assert!(frames[1..].iter().all(|f| !f.is_user), "{frames:?}");
        let Stop::Paused(Breakpoint, 20, main) = go(&mut dbg, Continue) else {
            panic!("the body's breakpoint");
        };
        assert!(!main.iter().any(|f| f == "Producer"), "{main:?}");
        dbg.set_breakpoints(&[]);
        // A switch away and back is stepped over as a call is.
        assert!(matches!(go(&mut dbg, StepOver), Stop::Paused(Step, 21, ref s) if *s == main));
        assert!(matches!(go(&mut dbg, StepOver), Stop::Paused(Step, 22, ref s) if *s == main));
        assert!(matches!(go(&mut dbg, StepOver), Stop::Paused(Step, 23, ref s) if *s == main));
        assert!(matches!(go(&mut dbg, StepInto), Stop::Paused(Step, 24, ref s) if *s == main));
        let bps = [("Main.mod".to_string(), 11)];
        assert!(dbg.set_breakpoints(&bps)[0].verified);
        assert_eq!(go(&mut dbg, Continue), Stop::Exited(60));
    }
}

/// The memory limit bounds the static storage, the stack and the heap: a
/// program whose static storage and stack fit starts, with the heap the
/// rest allows, in the plain run and under the debugger alike.
#[cfg(feature = "headers")]
#[test]
fn a_program_starts_when_its_static_storage_and_stack_fit_the_memory_limit() {
    let src = "\
#include <stdlib.h>
int main(void) {
    void *small = malloc(1024);
    void *big = malloc(100 * 1024);
    return (small != 0) + 2 * (big == 0);
}
";
    for target in targets() {
        let run = |limit: u64| {
            let vm = Vm::with_host(compile(src, target), CaptureHost::default());
            vm.with_memory_limit(limit).run().map_err(|e| e.to_string())
        };
        let debug = |limit: u64| {
            let mut dbg = debug_c(src, target).with_memory_limit(limit);
            dbg.resume(Continue, 100_000)
                .map(|s| stop(&dbg, s))
                .map_err(|e| e.to_string())
        };
        assert_eq!(run(300 << 10), Ok(3));
        assert_eq!(debug(300 << 10), Ok(Stop::Exited(3)));
        let err = run(128 << 10).expect_err("the stack does not fit");
        assert!(err.contains("exceed the memory limit"), "{err}");
        assert_eq!(debug(128 << 10), Err(err));
    }
}

/// A program has the stack that Linux and macOS give it. Under a low memory limit
/// the stack is half of what the static storage leaves.
#[test]
fn a_program_has_a_stack_of_eight_mebibytes() {
    let src = "\
static int f(int n) {
    char a[1 << 20];
    a[n] = (char)n;
    return n ? f(n - 1) + a[n] : 0;
}
int main(void) { return f(6); }
";
    for target in targets() {
        let run = |limit: u64| {
            let vm = Vm::with_host(compile(src, target), CaptureHost::default());
            vm.with_memory_limit(limit).run().map_err(|e| e.to_string())
        };
        assert_eq!(run(1 << 30), Ok(21), "{target:?}");
        let err = run(12 << 20).expect_err("6 MiB of stack");
        assert!(err.contains("stack overflow"), "{target:?}: {err}");
    }
}

/// An evaluation at translation time over a static image the interpreter's
/// memory cannot hold is skipped: the call stays, and compiling succeeds.
#[test]
fn a_translation_time_evaluation_past_the_memory_limit_is_skipped() {
    let src = "\
static char big[1LL << 32];
__attribute__((noinline)) static int sq(int x) { return x * x; }
int main(void) { big[0] = 1; return sq(7) + big[0]; }
";
    use crate::badc_codegen::{passes::ipsccp, ssa};
    for target in targets() {
        let opts = CompileOptions::default().with_optimize(true);
        let prog = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .expect("compile");
        assert!(prog.image_len() >= 1 << 32);
        let mut funcs = ssa::shadow::produce_ssa_funcs(&prog, target, false, true).expect("lift");
        for f in &mut funcs {
            ssa::mem2reg::run(f);
        }
        ipsccp::run(
            crate::badc_backend::vm::run_ctfe_call,
            &mut funcs,
            &prog,
            target,
            &Default::default(),
            Default::default(),
        );
        let sq = funcs.iter().find(|f| f.name == "sq").expect("sq").ent_pc;
        let main = funcs.iter().find(|f| f.name == "main").expect("main");
        let calls_sq = (main.insts.iter())
            .any(|i| matches!(i, crate::badc_codegen::ir::Inst::Call { target_pc, .. } if *target_pc == sq));
        assert!(calls_sq, "{target:?}");
    }
}
