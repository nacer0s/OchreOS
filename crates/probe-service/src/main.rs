#![no_std]
#![no_main]

use core::panic::PanicInfo;
use ochre_linux_abi::{SYS_EXIT_GROUP, SYS_PAUSE, SYS_WRITE, syscall6};
#[cfg(feature = "shutdown-test")]
use ochre_linux_abi::{SYS_GETPPID, SYS_KILL, errno};

const ONLINE_MESSAGE: &[u8] = b"OchreOS: probe service online\n";
#[cfg(feature = "shutdown-test")]
const SHUTDOWN_REQUEST_MESSAGE: &[u8] = b"OchreOS: requesting PID 1 shutdown for test\n";
#[cfg(feature = "shutdown-test")]
const SHUTDOWN_REQUEST_FAILURE_MESSAGE: &[u8] = b"OchreOS: test shutdown signal failed\n";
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
    #[cfg(feature = "shutdown-test")]
    request_parent_shutdown();
    loop {
        // SAFETY: pause has no pointer arguments. This prototype service has no
        // work to do; it remains alive for the PID 1 wait/reap test.
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

#[cfg(feature = "shutdown-test")]
fn request_parent_shutdown() {
    const SIGTERM: u64 = 15;

    // SAFETY: getppid has no arguments and returns the PID 1 parent.
    let parent = unsafe { syscall6(SYS_GETPPID, 0, 0, 0, 0, 0, 0) };
    if errno(parent).is_some() {
        write_console(SHUTDOWN_REQUEST_FAILURE_MESSAGE);
        return;
    }

    write_console(SHUTDOWN_REQUEST_MESSAGE);
    // SAFETY: signal PID 1 with SIGTERM to exercise its signalfd shutdown path.
    let result = unsafe { syscall6(SYS_KILL, parent as u64, SIGTERM, 0, 0, 0, 0) };
    if errno(result).is_some() {
        write_console(SHUTDOWN_REQUEST_FAILURE_MESSAGE);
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
