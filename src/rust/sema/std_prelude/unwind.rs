/// Leaves the frames between a panic and what catches it. In each of them it goes on in the
/// cleanup for the call that the panic leaves, which ends with [`resume`].
#[cfg(any(unix, windows))]
mod __unwind {
    use crate::__frames::{Registers, find, layout::PC};
    use crate::any::Any;
    use crate::arch::naked_asm;
    use crate::boxed::Box;
    use crate::cell::Cell;
    use crate::panicking;
    use crate::process;
    use crate::ptr;

    /// A panic that nothing has caught yet.
    #[repr(C)]
    struct Panic {
        frames: Frames,
        /// The one in whose cleanup this one began.
        outer: *mut Panic,
        payload: Box<dyn Any + Send>,
    }

    /// The addresses of the frames in which panics run cleanups. The interpreter, which leaves
    /// its own frames in place of [`enter`], knows the two fields.
    #[repr(C)]
    struct Frames {
        own: usize,
        /// That of the outer panic. The own one cannot leave it.
        outer: usize,
    }

    #[thread_local]
    static INNERMOST: Cell<*mut Panic> = Cell::new(ptr::null_mut());

    pub fn raise(payload: Box<dyn Any + Send>) -> ! {
        let outer = INNERMOST.get();
        let border = if outer.is_null() { 0 } else { unsafe { (*outer).frames.own } };
        let frames = Frames { own: 0, outer: border };
        INNERMOST.set(Box::into_raw(Box::new(Panic { frames, outer, payload })));
        resume()
    }

    /// Goes on with the innermost panic after a cleanup of the calling function.
    #[cold]
    #[inline(never)]
    pub fn resume() -> ! {
        unsafe { enter(&mut (*INNERMOST.get()).frames) }
    }

    /// Calls `f` with `data`. The result is whether a panic left the call.
    #[rustc_intrinsic]
    unsafe fn catch_panic(f: unsafe fn(*mut u8), data: *mut u8) -> bool;

    /// Calls `f` and returns what a panic that left it carries.
    pub unsafe fn catch(f: unsafe fn(*mut u8), data: *mut u8) -> Option<Box<dyn Any + Send>> {
        if !unsafe { catch_panic(f, data) } {
            return None;
        }
        let panic = unsafe { *Box::from_raw(INNERMOST.get()) };
        INNERMOST.set(panic.outer);
        Some(panic.payload)
    }

    /// Starts to leave frames with that of the caller.
    #[cfg(target_arch = "aarch64")]
    #[unsafe(naked)]
    unsafe extern "C-unwind" fn enter(frames: &mut Frames) -> ! {
        naked_asm!(
            "mov x9, sp",
            "sub sp, sp, #512",
            "stp x19, x20, [sp, #152]",
            "stp x21, x22, [sp, #168]",
            "stp x23, x24, [sp, #184]",
            "stp x25, x26, [sp, #200]",
            "stp x27, x28, [sp, #216]",
            "stp x29, x30, [sp, #232]",
            "str x9, [sp, #248]",
            "stp d8, d9, [sp, #320]",
            "stp d10, d11, [sp, #336]",
            "stp d12, d13, [sp, #352]",
            "stp d14, d15, [sp, #368]",
            "mov x1, x0",
            "mov x0, sp",
            "bl {walk}",
            walk = sym walk,
        )
    }

    /// Goes on at `address` with the registers.
    #[cfg(target_arch = "aarch64")]
    #[unsafe(naked)]
    unsafe extern "C" fn land(registers: &Registers, address: usize) -> ! {
        naked_asm!(
            "ldp x19, x20, [x0, #152]",
            "ldp x21, x22, [x0, #168]",
            "ldp x23, x24, [x0, #184]",
            "ldp x25, x26, [x0, #200]",
            "ldp x27, x28, [x0, #216]",
            "ldp x29, x30, [x0, #232]",
            "ldr x9, [x0, #248]",
            "ldp d8, d9, [x0, #320]",
            "ldp d10, d11, [x0, #336]",
            "ldp d12, d13, [x0, #352]",
            "ldp d14, d15, [x0, #368]",
            "mov sp, x9",
            "br x1",
        )
    }

    #[cfg(target_arch = "x86_64")]
    macro_rules! naked_x86_64 {
        ([$($walk:literal,)*], [$($land:literal,)*], [$($save:literal,)*], [$($load:literal,)*]) => {
            /// Starts to leave frames with that of the caller.
            #[unsafe(naked)]
            unsafe extern "C-unwind" fn enter(frames: &mut Frames) -> ! {
                naked_asm!(
                    "pop rax",
                    "mov r11, rsp",
                    // Aligned as for a call, with the 32 bytes that the callee may use on Windows.
                    "sub rsp, 432",
                    "and rsp, -16",
                    "lea r10, [rsp + 32]",
                    "mov [r10 + 24], rbx",
                    "mov [r10 + 48], rbp",
                    "mov [r10 + 56], r11",
                    "mov [r10 + 96], r12",
                    "mov [r10 + 104], r13",
                    "mov [r10 + 112], r14",
                    "mov [r10 + 120], r15",
                    "mov [r10 + 128], rax",
                    $($save,)*
                    $($walk,)*
                    "call {walk}",
                    walk = sym walk,
                )
            }

            /// Goes on at `address` with the registers.
            #[unsafe(naked)]
            unsafe extern "C" fn land(registers: &Registers, address: usize) -> ! {
                naked_asm!(
                    $($land,)*
                    "mov rbx, [r10 + 24]",
                    "mov rbp, [r10 + 48]",
                    "mov r12, [r10 + 96]",
                    "mov r13, [r10 + 104]",
                    "mov r14, [r10 + 112]",
                    "mov r15, [r10 + 120]",
                    $($load,)*
                    "mov rsp, [r10 + 56]",
                    "jmp r11",
                )
            }
        };
    }

    #[cfg(all(target_arch = "x86_64", unix))]
    naked_x86_64!(
        ["mov rsi, rdi", "mov rdi, r10",],
        ["mov r10, rdi", "mov r11, rsi",],
        [],
        []
    );

    #[cfg(all(target_arch = "x86_64", windows))]
    naked_x86_64!(
        ["mov rdx, rcx", "mov rcx, r10",],
        ["mov r10, rcx", "mov r11, rdx",],
        [
            "mov [r10 + 32], rsi",
            "mov [r10 + 40], rdi",
            "movups [r10 + 240], xmm6",
            "movups [r10 + 256], xmm7",
            "movups [r10 + 272], xmm8",
            "movups [r10 + 288], xmm9",
            "movups [r10 + 304], xmm10",
            "movups [r10 + 320], xmm11",
            "movups [r10 + 336], xmm12",
            "movups [r10 + 352], xmm13",
            "movups [r10 + 368], xmm14",
            "movups [r10 + 384], xmm15",
        ],
        [
            "mov rsi, [r10 + 32]",
            "mov rdi, [r10 + 40]",
            "movups xmm6, [r10 + 240]",
            "movups xmm7, [r10 + 256]",
            "movups xmm8, [r10 + 272]",
            "movups xmm9, [r10 + 288]",
            "movups xmm10, [r10 + 304]",
            "movups xmm11, [r10 + 320]",
            "movups xmm12, [r10 + 336]",
            "movups xmm13, [r10 + 352]",
            "movups xmm14, [r10 + 368]",
            "movups xmm15, [r10 + 384]",
        ]
    );

    unsafe extern "C" fn walk(registers: &mut Registers, frames: &mut Frames) -> ! {
        loop {
            let address = registers.values[PC];
            let Some((table, function)) = find(address) else {
                crate::__std_panicking::report(format_args!(
                    "fatal runtime error: failed to initiate panic, error 5, aborting\n"
                ));
                process::abort();
            };
            let frame = function.frame(registers);
            if let Some(landing) = table.landing(&function, address) {
                frames.own = frame;
                unsafe { land(registers, landing) }
            }
            if frames.outer == frame {
                panicking::panic_in_cleanup();
            }
            function.leave(registers, frame);
        }
    }
}
