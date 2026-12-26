/// Leaves the frames between a panic and what catches it. In each of them it goes on in the
/// cleanup for the call that the panic leaves, which ends with [`resume`]. The compiler writes
/// the table of the frames; its form is described in `badc_codegen/ssa/frame_table.rs`.
#[cfg(any(unix, windows))]
mod __unwind {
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

    /// The table of the frames with this number, or null after the last one. Each section of
    /// code has one. The compiler writes the body.
    #[inline(never)]
    fn table(_number: usize) -> *const u32 {
        ptr::null()
    }

    /// What the caller of a function finds unchanged after the call: values by the numbers of
    /// their registers, and the address at which the caller goes on.
    #[repr(C)]
    struct Registers {
        values: [usize; COUNT],
    }

    #[cfg(target_arch = "aarch64")]
    mod layout {
        /// `x0` to `x30`, `sp`, and the low halves of `v0` to `v31`.
        pub const COUNT: usize = 64;
        pub const SP: usize = 31;
        /// The link register has the address at which the caller goes on.
        pub const PC: usize = 30;
        pub fn index(register: u32) -> usize {
            match register {
                64.. => register as usize - 32,
                _ => register as usize,
            }
        }
        pub const fn words(_index: usize) -> usize {
            1
        }
    }

    #[cfg(target_arch = "x86_64")]
    mod layout {
        /// `rax`, `rdx`, `rcx`, `rbx`, `rsi`, `rdi`, `rbp`, `rsp`, `r8` to `r15`, the return
        /// address, and from 18 on `xmm0` to `xmm15`.
        pub const COUNT: usize = 50;
        pub const SP: usize = 7;
        pub const PC: usize = 16;
        pub fn index(register: u32) -> usize {
            match register {
                17.. => 18 + 2 * (register as usize - 17),
                _ => register as usize,
            }
        }
        pub const fn words(index: usize) -> usize {
            if index >= 18 { 2 } else { 1 }
        }
    }

    use layout::{COUNT, PC, SP};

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

    /// The table of the frames.
    #[derive(Clone, Copy)]
    struct Table(*const u32);

    /// A function as the table describes it.
    struct Function {
        start: usize,
        /// Its landings, from the first one to the first one of the next function.
        landings: (usize, usize),
        rule: *const u32,
    }

    impl Table {
        fn word(self, at: usize) -> usize {
            unsafe { *self.0.add(at) as usize }
        }

        /// The function with the call before `address`.
        fn function(self, address: usize) -> Option<Function> {
            const NO_RULE: usize = u32::MAX as usize;
            let (count, base) = (self.word(0), self.0 as usize);
            let start = |i: usize| base - self.word(2 + 3 * i);
            // The first function that starts behind the call.
            let (mut low, mut high) = (0, count + 1);
            while low < high {
                let middle = low + (high - low) / 2;
                match start(middle) < address {
                    true => low = middle + 1,
                    false => high = middle,
                }
            }
            let i = low.checked_sub(1).filter(|&i| i < count)?;
            let at = 2 + 3 * i;
            let rule = Some(self.word(at + 1)).filter(|&rule| rule != NO_RULE)?;
            let rules = 2 + 3 * (count + 1) + 2 * self.word(1);
            Some(Function {
                start: start(i),
                landings: (self.word(at + 2), self.word(at + 5)),
                rule: unsafe { self.0.add(rules + rule) },
            })
        }

        /// Where a panic goes on in `f` that leaves the call before `address`.
        fn landing(self, f: &Function, address: usize) -> Option<usize> {
            let landings = 2 + 3 * (self.word(0) + 1);
            let offset = address - f.start;
            let (mut low, mut high) = f.landings;
            while low < high {
                let middle = low + (high - low) / 2;
                let at = landings + 2 * middle;
                match self.word(at) {
                    end if end == offset => return Some(f.start + self.word(at + 1)),
                    end if end < offset => low = middle + 1,
                    _ => high = middle,
                }
            }
            None
        }
    }

    impl Function {
        fn frame(&self, registers: &Registers) -> usize {
            let (register, distance) = unsafe { (*self.rule & 0xff, *self.rule.add(1)) };
            registers.values[layout::index(register)].wrapping_add(distance as i32 as usize)
        }

        /// Gives the registers the values that they have in the caller.
        fn leave(&self, registers: &mut Registers, frame: usize) {
            let count = unsafe { *self.rule >> 8 } as usize;
            for i in 0..count {
                let save = unsafe { *self.rule.add(2 + i) };
                let from = (frame - 8 * (save & 0xff_ffff) as usize) as *const usize;
                let to = layout::index(save >> 24);
                for word in 0..layout::words(to) {
                    registers.values[to + word] = unsafe { *from.add(word) };
                }
            }
            #[cfg(target_arch = "x86_64")]
            {
                registers.values[PC] = unsafe { *((frame - 8) as *const usize) };
            }
            registers.values[SP] = frame;
        }
    }

    /// The function with the call before `address`, and the table that describes it.
    fn find(address: usize) -> Option<(Table, Function)> {
        let tables = (0..).map(|number| Table(self::table(number)));
        let mut tables = tables.take_while(|table| !table.0.is_null());
        tables.find_map(|table| Some((table, table.function(address)?)))
    }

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
