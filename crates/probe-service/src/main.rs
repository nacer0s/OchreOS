#![no_std]
#![no_main]

use core::panic::PanicInfo;
use ochre_linux_abi::{SYS_EXIT_GROUP, SYS_PAUSE, SYS_WRITE, syscall6};

const ONLINE_MESSAGE: &[u8] = b"OchreOS: probe service online\n";
const PANIC_MESSAGE: &[u8] = b"OchreOS: probe service panic\n";

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "call ochre_probe_main",
    "ud2",
    ".size _start, .-_start",
);

/// The kernel transfers control here after `execve` of this service.
#[unsafe(no_mangle)]
pub extern "C" fn ochre_probe_main() -> ! {
    write_console(ONLINE_MESSAGE);
    loop {
        // SAFETY: pause has no pointer arguments. This prototype service has no
        // work to do; it remains alive for the PID 1 wait/reap test.
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

fn write_console(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        // SAFETY: fd 1 is inherited from PID 1, and this buffer remains valid
        // for the duration of the write syscall.
        let result = unsafe {
            syscall6(
                SYS_WRITE,
                1,
                bytes.as_ptr() as u64,
                bytes.len() as u64,
                0,
                0,
                0,
            )
        };
        if result <= 0 {
            break;
        }
        bytes = &bytes[result as usize..];
    }
}

// Rust's host core archive can retain this anchor for unwind metadata even
// though this binary is built with panic=abort and no unwinder.
#[unsafe(no_mangle)]
pub extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write_console(PANIC_MESSAGE);
    // SAFETY: exit_group does not dereference its status argument and never
    // returns. The loop is a defensive fallback for an impossible return.
    unsafe {
        syscall6(SYS_EXIT_GROUP, 127, 0, 0, 0, 0, 0);
    }
    loop {
        core::hint::spin_loop();
    }
}
