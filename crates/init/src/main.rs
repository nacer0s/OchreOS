#![no_std]
#![no_main]

use core::panic::PanicInfo;
use ochre_linux_abi::{SYS_EXIT_GROUP, SYS_MOUNT, SYS_PAUSE, SYS_WRITE, errno, syscall6};

const START_MESSAGE: &[u8] = b"OchreOS: Rust PID 1 starting\n";
const READY_MESSAGE: &[u8] = b"OchreOS: early mounts attempted; PID 1 idling\n";
const PANIC_MESSAGE: &[u8] = b"OchreOS: PID 1 panic\n";

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "call ochre_init_main",
    "ud2",
    ".size _start, .-_start",
);

/// The kernel transfers control through the assembly entrypoint when this
/// executable is PID 1. The trampoline establishes the SysV call alignment.
///
/// This bring-up version mounts the basic kernel filesystems and remains alive
/// as PID 1. Service supervision and child reaping are subsequent work.
#[unsafe(no_mangle)]
pub extern "C" fn ochre_init_main() -> ! {
    write_console(START_MESSAGE);
    mount_and_report(
        b"proc\0",
        b"/proc\0",
        b"proc\0",
        b"init: mount /proc failed\n",
    );
    mount_and_report(
        b"sysfs\0",
        b"/sys\0",
        b"sysfs\0",
        b"init: mount /sys failed\n",
    );
    mount_and_report(
        b"devtmpfs\0",
        b"/dev\0",
        b"devtmpfs\0",
        b"init: mount /dev failed\n",
    );
    write_console(READY_MESSAGE);

    loop {
        // SAFETY: pause has no pointer arguments. EINTR is expected when a
        // signal is delivered; PID 1 remains alive until a later supervisor
        // implementation defines signal and shutdown behavior.
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

fn mount_and_report(
    source: &'static [u8],
    target: &'static [u8],
    fs_type: &'static [u8],
    failure: &[u8],
) {
    // SAFETY: all string arguments are NUL-terminated static byte strings and
    // remain valid for the duration of the mount syscall. Flags and data are 0.
    let result = unsafe {
        syscall6(
            SYS_MOUNT,
            source.as_ptr() as u64,
            target.as_ptr() as u64,
            fs_type.as_ptr() as u64,
            0,
            0,
            0,
        )
    };
    if errno(result).is_some() {
        write_console(failure);
    }
}

fn write_console(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        // SAFETY: file descriptor 1 is the kernel-provided standard output for
        // init. The buffer points to bytes that remain valid during this call.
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

fn exit(status: u64) -> ! {
    // SAFETY: exit_group does not dereference its status argument and does not
    // return. The fallback loop handles an unexpected syscall failure.
    unsafe {
        syscall6(SYS_EXIT_GROUP, status, 0, 0, 0, 0, 0);
    }
    loop {
        core::hint::spin_loop();
    }
}

// Rust's Linux core library can retain a link-time reference to this symbol
// for unwind metadata even with panic=abort. OchreOS PID 1 never unwinds and
// links no unwinder, so provide the inert personality anchor locally.
#[unsafe(no_mangle)]
pub extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write_console(PANIC_MESSAGE);
    exit(127)
}
