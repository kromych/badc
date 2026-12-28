//! A freestanding x86-64 ELF executable: `_start` and the system calls of Linux,
//! without the standard library and the C library.
#![no_std]
#![no_main]

use core::arch::asm;

fn write(fd: usize, text: &str) {
    let (address, len) = (text.as_ptr(), text.len());
    unsafe {
        asm!("syscall", inlateout("rax") 1usize => _, in("rdi") fd, in("rsi") address,
            in("rdx") len, out("rcx") _, out("r11") _, options(nostack));
    }
}

fn exit(code: i32) -> ! {
    unsafe { asm!("syscall", in("rax") 60, in("edi") code, options(noreturn, nostack)) }
}

#[unsafe(no_mangle)]
extern "C" fn _start() -> ! {
    write(1, "Hello from freestanding x86-64 ELF!\n");
    exit(0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    exit(1)
}
