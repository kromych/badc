//! Tests for generic [`Host::supplies_ext`] / [`Host::call_ext`], [`VmMemory`],
//! [`VmSession`] cooperative suspension, and [`VmDebugger`] host suspension.

use crate::{
    C5Error, CompileOptions, Compiler, DebugStop, Host, HostCall, Overwrite, StepMode, StopReason,
    Target, Vm, VmDebugger, VmMemory, VmStep, vm_arg_f32, vm_arg_f64, vm_ret_f32, vm_ret_f64,
};

#[derive(Default)]
struct TestHost {
    log: Vec<String>,
    frames: u32,
    f32_sum: f32,
    f64_sum: f64,
}

impl Host for TestHost {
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

    fn supplies_ext(&self, name: &str) -> bool {
        name.starts_with("ext_")
    }

    fn call_ext(
        &mut self,
        name: &str,
        args: &[i64],
        mem: &mut VmMemory<'_>,
    ) -> Option<Result<HostCall, C5Error>> {
        match name {
            "ext_add_f32" => {
                let a = vm_arg_f32(args[0]);
                let b = vm_arg_f32(args[1]);
                self.f32_sum = a + b;
                Some(Ok(HostCall::Return(vm_ret_f32(self.f32_sum))))
            }
            "ext_add_f64" => {
                let a = vm_arg_f64(args[0]);
                let b = vm_arg_f64(args[1]);
                self.f64_sum = a + b;
                Some(Ok(HostCall::Return(vm_ret_f64(self.f64_sum))))
            }
            "ext_inc" => Some(Ok(HostCall::Return(args[0] + 1))),
            "ext_log" => {
                let res = mem.read_cstring(args[0] as u64, 64).map(|bytes| {
                    self.log.push(String::from_utf8_lossy(&bytes).into_owned());
                    HostCall::Return(bytes.len() as i64)
                });
                Some(res)
            }
            "ext_sum_u32" => {
                let ptr = args[0] as u64;
                let count = args[1].max(0) as usize;
                let res = mem.read_bytes(ptr, count * 4).map(|bytes| {
                    let sum: u64 = bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|&c| u64::from(u32::from_le_bytes(c)))
                        .sum();
                    HostCall::Return(sum as i64)
                });
                Some(res)
            }
            "ext_read_len" => {
                let len = args[1] as u64 as usize;
                Some(
                    mem.read_bytes(args[0] as u64, len)
                        .map(|b| HostCall::Return(b.len() as i64)),
                )
            }
            "ext_fill_u32" => {
                let ptr = args[0] as u64;
                let val = (args[1] as u32).to_le_bytes();
                let res = mem.write_bytes(ptr, &val).map(|()| HostCall::Return(1));
                Some(res)
            }
            "ext_frame" => {
                self.frames += 1;
                Some(Ok(HostCall::Suspend(u64::from(self.frames))))
            }
            _ => None,
        }
    }
}

fn compile_c(src: &str) -> crate::Program {
    let opts = CompileOptions::default().with_source_label("main.c");
    Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .expect("compile")
}

#[test]
fn host_ext_scalars_floats_memory_and_fn_pointers() {
    let src = r#"
        extern float ext_add_f32(float a, float b);
        extern double ext_add_f64(double a, double b);
        extern int ext_inc(int x);
        extern int ext_log(const char *s);
        extern long ext_sum_u32(const unsigned int *p, int n);
        extern int ext_fill_u32(unsigned int *p, unsigned int v);

        static int (*const g_table[])(int) = { ext_inc };

        int main(void) {
            float f = ext_add_f32(1.25f, 2.5f);
            double d = ext_add_f64(10.5, 0.25);
            if (f != 3.75f || d != 10.75) return 1;

            int (*fp)(int) = ext_inc;
            if (fp(41) != 42) return 2;
            if (g_table[0](9) != 10) return 3;

            unsigned int buf[4] = { 10, 20, 30, 0 };
            ext_fill_u32(&buf[3], 40);
            if (ext_sum_u32(buf, 4) != 100) return 4;
            if (ext_log("hello") != 5) return 5;
            return 0;
        }
    "#;
    let vm = Vm::with_host(compile_c(src), TestHost::default()).with_pointer_tracking();
    let code = vm.run().expect("run");
    assert_eq!(code, 0);
}

#[test]
fn host_ext_vm_memory_enforces_pointer_tracking() {
    let uaf = r#"
        extern void *malloc(unsigned long);
        extern void free(void *);
        extern long ext_sum_u32(const unsigned int *p, int n);
        int main(void) {
            unsigned int *p = malloc(16);
            free(p);
            return (int)ext_sum_u32(p, 4);
        }
    "#;
    let err = Vm::with_host(compile_c(uaf), TestHost::default())
        .with_pointer_tracking()
        .run()
        .expect_err("expected UAF error");
    assert!(err.to_string().contains("use-after-free"), "{err}");

    let uaf_str = r#"
        extern void *malloc(unsigned long);
        extern void free(void *);
        extern int ext_log(const char *s);
        int main(void) {
            char *p = malloc(4);
            p[0] = 'a'; p[1] = 'b'; p[2] = 'c'; p[3] = 'd';
            free(p);
            return ext_log(p);
        }
    "#;
    let err = Vm::with_host(compile_c(uaf_str), TestHost::default())
        .with_pointer_tracking()
        .run()
        .expect_err("expected UAF cstring error");
    assert!(err.to_string().contains("use-after-free"), "{err}");

    let oob = r#"
        extern void *malloc(unsigned long);
        extern long ext_sum_u32(const unsigned int *p, int n);
        int main(void) {
            unsigned int *p = malloc(8);
            return (int)ext_sum_u32(p, 4);
        }
    "#;
    let err = Vm::with_host(compile_c(oob), TestHost::default())
        .with_pointer_tracking()
        .run()
        .expect_err("expected OOB error");
    assert!(err.to_string().contains("out-of-bounds"), "{err}");

    // A length whose end lies past the address space is past the allocation.
    let wrap = r#"
        extern void *malloc(unsigned long);
        extern long ext_read_len(const void *p, long n);
        int main(void) { return (int)ext_read_len(malloc(4), -1); }
    "#;
    let err = Vm::with_host(compile_c(wrap), TestHost::default())
        .with_pointer_tracking()
        .run()
        .expect_err("expected OOB error");
    assert!(err.to_string().contains("out-of-bounds"), "{err}");

    let null_str = r#"
        extern int ext_log(const char *s);
        int main(void) {
            return ext_log((const char *)0);
        }
    "#;
    let err = Vm::with_host(compile_c(null_str), TestHost::default())
        .with_pointer_tracking()
        .run()
        .expect_err("expected null error");
    assert!(err.to_string().contains("null pointer"), "{err}");
}

#[test]
fn vm_session_suspends_resumes_and_runs_lifecycle() {
    let src = r#"
        extern int ext_frame(void);
        extern int ext_log(const char *s);
        static int g_sum = 0;

        __attribute__((constructor)) static void on_init(void) {
            ext_log("init");
        }
        __attribute__((destructor)) static void on_fini(void) {
            ext_log("fini");
        }

        int main(void) {
            int r;
            while ((r = ext_frame()) != 0) {
                g_sum += r;
            }
            return g_sum;
        }
    "#;
    let mut sess = Vm::with_host(compile_c(src), TestHost::default()).into_session();
    assert_eq!(sess.start().expect("start"), VmStep::Suspended(1));
    assert_eq!(sess.suspended_tag(), Some(1));
    assert_eq!(sess.host().log, vec!["init"]);
    assert_eq!(sess.resume_with(10).expect("f2"), VmStep::Suspended(2));
    assert_eq!(sess.resume_with(20).expect("f3"), VmStep::Suspended(3));
    assert_eq!(sess.resume_with(0).expect("exit"), VmStep::Exited(30));
    assert!(sess.is_finished());
    assert_eq!(sess.host().log, vec!["init", "fini"]);
    assert!(sess.resume_with(0).is_err());
    assert!(sess.start().is_err());
}

#[test]
fn vm_session_supports_indirect_suspend_and_exit() {
    let src = r#"
        extern void exit(int);
        extern int ext_frame(void);
        int main(void) {
            int (*fp)(void) = ext_frame;
            int v = fp();
            exit(v + 5);
        }
    "#;
    let mut sess = Vm::with_host(compile_c(src), TestHost::default()).into_session();
    assert_eq!(sess.start().expect("start"), VmStep::Suspended(1));
    assert_eq!(sess.resume_with(37).expect("exit"), VmStep::Exited(42));
}

#[test]
fn non_resumable_vm_run_rejects_suspend() {
    let src = r#"
        extern int ext_frame(void);
        int main(void) { return ext_frame(); }
    "#;
    let err = Vm::with_host(compile_c(src), TestHost::default())
        .run()
        .expect_err("Vm::run must reject suspension");
    assert!(
        err.to_string()
            .contains("a suspendable run is a `VmSession`"),
        "{err}"
    );
}

#[test]
fn vm_debugger_steps_and_breaks_across_host_suspension() {
    let src = "\
extern int ext_frame(void);
int main(void) {
    int count = 0;
    while (ext_frame()) {
        count += 1;
    }
    return count;
}
";
    let mut dbg =
        VmDebugger::with_host(compile_c(src), TestHost::default()).with_user_files(["main.c"]);
    let bps = dbg.set_breakpoints(&[("main.c".to_string(), 5)]);
    assert!(bps[0].verified);

    // Run to first ext_frame() suspension (before hitting line 5).
    let s1 = dbg.resume(StepMode::Continue, 100_000).expect("run");
    assert!(
        matches!(s1, DebugStop::HostSuspended { tag: 1, .. }),
        "{s1:?}"
    );

    // Resuming with 1 enters the loop body and hits the breakpoint on line 5.
    let s2 = dbg.resume_after_host(1, None, 100_000).expect("resume");
    match s2 {
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(loc),
            ..
        } => assert_eq!(loc.line, 5),
        other => panic!("expected breakpoint on line 5, got {other:?}"),
    }

    // StepOver line 5 -> back to line 4 -> suspend on second frame.
    let s3 = dbg.resume(StepMode::StepOver, 100_000).expect("step");
    assert!(
        matches!(
            s3,
            DebugStop::Paused {
                reason: StopReason::Step,
                ..
            }
        ),
        "{s3:?}"
    );
    let s4 = dbg.resume(StepMode::Continue, 100_000).expect("cont");
    assert!(
        matches!(s4, DebugStop::HostSuspended { tag: 2, .. }),
        "{s4:?}"
    );

    // Pause while host-suspended -> resume_after_host with 1 lands immediately.
    let p = dbg.pause_now().expect("pause_now");
    assert!(
        matches!(p, DebugStop::HostSuspended { tag: 2, .. }),
        "{p:?}"
    );
    let s5 = dbg.resume_after_host(1, None, 100_000).expect("land");
    assert!(matches!(s5, DebugStop::Paused { .. }), "{s5:?}");

    // Clear breakpoints and finish on frame 3 with return 0.
    dbg.set_breakpoints(&[]);
    let s6 = dbg.resume(StepMode::Continue, 100_000).expect("cont");
    assert!(
        matches!(s6, DebugStop::HostSuspended { tag: 3, .. }),
        "{s6:?}"
    );
    let done = dbg.resume_after_host(0, None, 100_000).expect("done");
    assert!(
        matches!(done, DebugStop::Exited { code: 2, .. }),
        "{done:?}"
    );
}

#[test]
fn aligned_function_addresses_match_calls_and_static_initializers() {
    let src = r#"
        typedef int (*fn)(void);
        int first(void) { return 1; }
        static int over(void) __attribute__((aligned(4096)));
        static int over(void) { return 2; }
        __attribute__((aligned(16))) int next(void) { return 3; }
        static fn volatile slot = over;
        static fn volatile tail = next;
        int main(void) {
            if (slot != over || tail != next || slot == tail || slot == first) return 1;
            unsigned long long bits = (unsigned long long)slot;
            if ((bits & 4095) || ((unsigned long long)tail & 15)) return 2;
            volatile unsigned long long tagged = bits | 7;
            fn p = (fn)(tagged & ~7ULL);
            if (p() != 2 || tail() != 3 || first() + over() + next() != 6) return 3;
            return 0;
        }
    "#;
    for target in Target::ALL {
        let opts = CompileOptions::default().with_source_label("main.c");
        let program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .expect("compile");
        let code = Vm::with_host(program, TestHost::default()).run();
        assert_eq!(code.expect("run"), 0, "{target:?}");
    }
}

#[test]
fn aligned_function_addresses_cannot_wrap_into_the_tag() {
    let src = "int f(void) { return 1; } int main(void) { return f(); }";
    let opts = CompileOptions::default().with_source_label("main.c");
    let mut program = Compiler::with_options(src.to_string(), Target::Wasm32Wasi, opts)
        .compile()
        .expect("compile");
    let entry = program
        .symbols
        .iter_mut()
        .find(|s| s.name == "main")
        .unwrap();
    entry.code_align = 1 << 29;
    let err = Vm::with_host(program, TestHost::default())
        .run()
        .unwrap_err();
    assert!(err.to_string().contains("code address space"), "{err}");
}

/// A function the interpreter supplies, which the unit declares itself rather
/// than through a header's binding, has an address, as a host function does:
/// the one a load gives and a static initializer holds are the same, and a
/// call through either runs the function.
#[test]
fn a_supplied_functions_address_is_the_function() {
    let src = "unsigned long strlen(const char *s);\nint ext_inc(int x);\n\
               static unsigned long (*const held)(const char *) = strlen;\n\
               int main(void) {\n\
                   unsigned long (*p)(const char *) = strlen;\n\
                   int (*q)(int) = ext_inc;\n\
                   if (p(\"abc\") != 3 || held(\"ab\") != 2 || q(1) != 2) return 1;\n\
                   return p == held ? 0 : 2;\n\
               }\n";
    for target in Target::ALL {
        let opts = CompileOptions::default().with_source_label("main.c");
        let program =
            (Compiler::with_options(src.to_string(), target, opts).compile()).expect("compile");
        let code = Vm::with_host(program, TestHost::default()).run();
        assert_eq!(code.expect("run"), 0, "{target:?}");
    }
}

/// `dlsym` gives a function the interpreter or the host supplies the address
/// `&f` gives, under any handle, but on a PE target, where `&f` and a static
/// initializer give the image's import thunk; a call through either runs the
/// function. A name neither supplies gives the host's lookup, here 0.
#[test]
fn a_lookup_by_name_gives_the_functions_address() {
    let src = "unsigned long strlen(const char *s);\nint ext_inc(int x);\n\
               void *dlopen(const char *path, int flags);\n\
               void *dlsym(void *handle, const char *name);\n\
               static unsigned long (*s)(const char *) = strlen;\n\
               #if defined(_WIN32) || defined(__UEFI__)\n\
               enum { thunk = 1 };\n\
               #else\n\
               enum { thunk = 0 };\n\
               #endif\n\
               int main(void) {\n\
                   void *h = dlopen(0, 2);\n\
                   unsigned long (*p)(const char *) =\n\
                       (unsigned long (*)(const char *))dlsym(h, \"strlen\");\n\
                   int (*q)(int) = (int (*)(int))dlsym(h, \"ext_inc\");\n\
                   if ((p == strlen) == thunk || (q == ext_inc) == thunk || s != strlen) return 1;\n\
                   if (dlsym(h, \"no_such_function\")) return 4;\n\
                   if (p != (unsigned long (*)(const char *))dlsym(h, \"strlen\")) return 2;\n\
                   return p(\"abc\") == 3 && q(1) == 2 ? 0 : 3;\n\
               }\n";
    for target in Target::ALL {
        let opts = CompileOptions::default().with_source_label("main.c");
        let program =
            (Compiler::with_options(src.to_string(), target, opts).compile()).expect("compile");
        let code = Vm::with_host(program, TestHost::default()).run();
        assert_eq!(code.expect("run"), 0, "{target:?}");
    }
}

/// A call through a `#pragma binding` runs the export the binding names, as a call naming
/// that export does: one the interpreter supplies, glibc's `__isoc99_sscanf`, the host's, and
/// on Mach-O the C spelling of the underscored symbol.
#[test]
fn a_bound_call_runs_the_export_it_binds() {
    for (target, sym) in [
        (Target::LinuxX64, ""),
        (Target::WindowsX64, ""),
        (Target::MacOSAarch64, "_"),
    ] {
        let src = format!(
            "#pragma dylib(lib, \"lib\")\n#pragma binding(lib::my_strlen, \"{sym}strlen\")\n\
             #pragma binding(lib::my_inc, \"{sym}ext_inc\")\n\
             unsigned long my_strlen(const char *s);\nint my_inc(int x);\n\
             #ifdef __linux__\n#pragma binding(lib::my_sscanf, \"__isoc99_sscanf\")\n\
             int my_sscanf(const char *s, const char *f, ...);\n#else\n\
             #define my_sscanf(s, f, p) (*(p) = 7, 1)\n#endif\n\
             int main(void) {{ int n = 0; return my_strlen(\"abcd\") == 4 && my_inc(41) == 42 \
             && my_sscanf(\"7\", \"%d\", &n) == 1 && n == 7 ? 0 : 1; }}\n"
        );
        let opts = CompileOptions::default().with_source_label("main.c");
        let program = Compiler::with_options(src, target, opts)
            .compile()
            .expect("compile");
        let code = Vm::with_host(program, TestHost::default()).run();
        assert_eq!(code.expect("run"), 0, "{target:?}");
    }
}
