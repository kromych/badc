/// The frames of the program, which a panic leaves one after another and a backtrace lists. The
/// compiler writes the table of the frames; its form is described in
/// `badc_codegen/ssa/frame_table.rs`.
#[cfg(any(unix, windows))]
mod __frames {
    use crate::arch::naked_asm;
    use crate::ptr;

    /// The table of the frames with this number, or null after the last one. Each section of
    /// code has one. The compiler writes the body.
    #[inline(never)]
    fn table(_number: usize) -> *const u32 {
        ptr::null()
    }

    /// What the caller of a function finds unchanged after the call: values by the numbers of
    /// their registers, and the address at which the caller goes on.
    #[repr(C)]
    pub struct Registers {
        pub values: [usize; COUNT],
    }

    #[cfg(target_arch = "aarch64")]
    pub mod layout {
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
    pub mod layout {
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

    /// Numbers with seven bits in each byte, the lowest ones first, and texts behind their length.
    struct Bytes(*const u8);

    impl Bytes {
        fn number(&mut self) -> usize {
            let (mut value, mut shift) = (0, 0);
            loop {
                let byte = unsafe { *self.0 };
                self.0 = unsafe { self.0.add(1) };
                value |= usize::from(byte & 0x7f) << shift;
                if byte < 0x80 {
                    return value;
                }
                shift += 7;
            }
        }

        fn text(mut self) -> &'static str {
            let length = self.number();
            unsafe { crate::str::from_utf8_unchecked(crate::slice::from_raw_parts(self.0, length)) }
        }
    }

    /// The table of the frames.
    #[derive(Clone, Copy)]
    pub struct Table(*const u32);

    /// A function as the table describes it.
    pub struct Function {
        number: usize,
        start: usize,
        /// Its landings, from the first one to the first one of the next function.
        landings: (usize, usize),
        rule: *const u32,
    }

    /// The words before the functions: their number and that of the landings, and the distances
    /// of the names, the lines, and the files, in bytes.
    const HEAD: usize = 5;

    impl Table {
        fn word(self, at: usize) -> usize {
            unsafe { *self.0.add(at) as usize }
        }

        /// What the entry `number` of the list with this word of the head leads to.
        fn listed(self, head: usize, number: usize) -> Option<Bytes> {
            let list = self.word(head);
            let from = unsafe { self.0.byte_add(list).add(number) };
            let at = if list == 0 { 0 } else { unsafe { *from as usize } };
            (at != 0).then(|| Bytes(unsafe { self.0.cast::<u8>().add(at) }))
        }

        pub fn name(self, f: &Function) -> Option<&'static str> {
            Some(self.listed(2, f.number)?.text())
        }

        /// The place in the sources of the call before `address`: the file, the line, and the
        /// column, which can be 0.
        pub fn line(self, f: &Function, address: usize) -> Option<(&'static str, u32, u32)> {
            let mut rows = self.listed(3, f.number)?;
            let (mut at, mut file, mut line) = (f.start, 0, 0);
            let mut found = None;
            for _ in 0..rows.number() {
                at += rows.number();
                if at >= address {
                    break;
                }
                let change = rows.number();
                if change & 1 != 0 {
                    file = rows.number();
                }
                // The lowest bit of the difference is its sign.
                let (difference, is_less) = (change >> 2, change & 2 != 0);
                line = if is_less { line - difference } else { line + difference };
                found = Some((file, line, rows.number()));
            }
            let (file, line, column) = found?;
            Some((self.listed(4, file)?.text(), line as u32, column as u32))
        }

        /// The function with the call before `address`.
        fn function(self, address: usize) -> Option<Function> {
            const NO_RULE: usize = u32::MAX as usize;
            let (count, base) = (self.word(0), self.0 as usize);
            let start = |i: usize| base - self.word(HEAD + 3 * i);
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
            let at = HEAD + 3 * i;
            let rule = Some(self.word(at + 1)).filter(|&rule| rule != NO_RULE)?;
            let rules = HEAD + 3 * (count + 1) + 2 * self.word(1);
            Some(Function {
                number: i,
                start: start(i),
                landings: (self.word(at + 2), self.word(at + 5)),
                rule: unsafe { self.0.add(rules + rule) },
            })
        }

        /// Where a panic goes on in `f` that leaves the call before `address`.
        pub fn landing(self, f: &Function, address: usize) -> Option<usize> {
            let landings = HEAD + 3 * (self.word(0) + 1);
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
        pub fn frame(&self, registers: &Registers) -> usize {
            let (register, distance) = unsafe { (*self.rule & 0xff, *self.rule.add(1)) };
            registers.values[layout::index(register)].wrapping_add(distance as i32 as usize)
        }

        /// Gives the registers the values that they have in the caller.
        pub fn leave(&self, registers: &mut Registers, frame: usize) {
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
    pub fn find(address: usize) -> Option<(Table, Function)> {
        let tables = (0..).map(|number| Table(self::table(number)));
        let mut tables = tables.take_while(|table| !table.0.is_null());
        tables.find_map(|table| Some((table, table.function(address)?)))
    }

    /// A call that has not returned.
    pub struct Frame {
        /// The address behind the call.
        pub address: usize,
        table: Table,
        function: Function,
    }

    impl Frame {
        /// Where the code of the function starts.
        pub fn start(&self) -> usize {
            self.function.start
        }

        /// The frame with the call before `address`.
        pub fn at(address: usize) -> Option<Self> {
            let (table, function) = find(address)?;
            Some(Self { address, table, function })
        }

        pub fn name(&self) -> Option<&'static str> {
            self.table.name(&self.function)
        }

        pub fn line(&self) -> Option<(&'static str, u32, u32)> {
            self.table.line(&self.function, self.address)
        }
    }

    /// Stores what the caller finds unchanged after this call. The interpreter, which has
    /// frames of its own, stores nothing.
    #[cfg(target_arch = "aarch64")]
    #[unsafe(naked)]
    unsafe extern "C" fn save(registers: &mut Registers) {
        naked_asm!(
            "mov x9, sp",
            "stp x19, x20, [x0, #152]",
            "stp x21, x22, [x0, #168]",
            "stp x23, x24, [x0, #184]",
            "stp x25, x26, [x0, #200]",
            "stp x27, x28, [x0, #216]",
            "stp x29, x30, [x0, #232]",
            "str x9, [x0, #248]",
            "ret",
        )
    }

    #[cfg(all(target_arch = "x86_64", unix))]
    #[unsafe(naked)]
    unsafe extern "C" fn save(registers: &mut Registers) {
        naked_asm!(
            "lea r11, [rsp + 8]",
            "mov rax, [rsp]",
            "mov [rdi + 24], rbx",
            "mov [rdi + 48], rbp",
            "mov [rdi + 56], r11",
            "mov [rdi + 96], r12",
            "mov [rdi + 104], r13",
            "mov [rdi + 112], r14",
            "mov [rdi + 120], r15",
            "mov [rdi + 128], rax",
            "ret",
        )
    }

    #[cfg(all(target_arch = "x86_64", windows))]
    #[unsafe(naked)]
    unsafe extern "C" fn save(registers: &mut Registers) {
        naked_asm!(
            "lea r11, [rsp + 8]",
            "mov rax, [rsp]",
            "mov [rcx + 24], rbx",
            "mov [rcx + 32], rsi",
            "mov [rcx + 40], rdi",
            "mov [rcx + 48], rbp",
            "mov [rcx + 56], r11",
            "mov [rcx + 96], r12",
            "mov [rcx + 104], r13",
            "mov [rcx + 112], r14",
            "mov [rcx + 120], r15",
            "mov [rcx + 128], rax",
            "ret",
        )
    }

    /// Whether the frames of the program are in the table: not those of the interpreter.
    pub fn are_known() -> bool {
        let mut registers = Registers { values: [0; COUNT] };
        unsafe { save(&mut registers) };
        registers.values[PC] != 0
    }

    /// Gives `f` the address behind the call in each frame, from that of the caller on, until it
    /// returns `false` or a frame is not one of the program.
    #[inline(never)]
    pub fn trace(f: &mut dyn FnMut(usize) -> bool) {
        let mut registers = Registers { values: [0; COUNT] };
        unsafe { save(&mut registers) };
        let mut last = 0;
        while registers.values[PC] != 0 {
            let Some((_, function)) = find(registers.values[PC]) else { break };
            let frame = function.frame(&registers);
            // The first one is that of this function. The stack grows down.
            if frame <= last || last != 0 && !f(registers.values[PC]) {
                break;
            }
            last = frame;
            function.leave(&mut registers, frame);
        }
    }
}

/// A program that does not know its frames.
#[cfg(not(any(unix, windows)))]
mod __frames {
    pub enum Frame {}

    impl Frame {
        pub fn at(_address: usize) -> Option<Self> {
            None
        }

        pub fn start(&self) -> usize {
            match *self {}
        }

        pub fn name(&self) -> Option<&'static str> {
            match *self {}
        }

        pub fn line(&self) -> Option<(&'static str, u32, u32)> {
            match *self {}
        }
    }

    pub fn trace(_f: &mut dyn FnMut(usize) -> bool) {}
}
