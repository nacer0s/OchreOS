#![no_std]
#![no_main]

use core::panic::PanicInfo;
use ochre_linux_abi::{
    SYS_EXECVE, SYS_EXIT_GROUP, SYS_FORK, SYS_MOUNT, SYS_NANOSLEEP, SYS_WAIT4, SYS_WRITE, errno,
    syscall6,
};

const START_MESSAGE: &[u8] = b"OchreOS: Rust PID 1 starting\n";
const READY_MESSAGE: &[u8] = b"OchreOS: early mounts complete\n";
const SUPERVISOR_MESSAGE: &[u8] = b"OchreOS: PID 1 supervising probe service\n";
const RESTART_MESSAGE: &[u8] = b"OchreOS: probe service exited; restarting\n";
const FORK_FAILURE_MESSAGE: &[u8] = b"OchreOS: fork failed; retrying\n";
const WAIT_FAILURE_MESSAGE: &[u8] = b"OchreOS: wait4 failed; retrying\n";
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
/// This bring-up version mounts the basic kernel filesystems, forks an embedded
/// probe service, and restarts it if it exits. External service execution,
/// signal policy, and controlled shutdown are subsequent work.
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
    supervise_probe_service()
}

fn supervise_probe_service() -> ! {
    loop {
        // SAFETY: fork takes no arguments. This PID 1 is single-threaded, and
        // the child immediately enters its own service loop.
        let child_pid = unsafe { syscall6(SYS_FORK, 0, 0, 0, 0, 0, 0) };
        if child_pid == 0 {
            exec_probe_service();
        }
        if errno(child_pid).is_some() {
            write_console(FORK_FAILURE_MESSAGE);
            sleep_briefly();
            continue;
        }

        write_console(SUPERVISOR_MESSAGE);
        let mut status = 0_i32;
        loop {
            // SAFETY: status points to writable stack storage. wait4 blocks on
            // this child, the options are zero, and rusage is not requested.
            let waited = unsafe {
                syscall6(
                    SYS_WAIT4,
                    child_pid as u64,
                    (&mut status as *mut i32) as u64,
                    0,
                    0,
                    0,
                    0,
                )
            };
            if waited == child_pid {
                break;
            }
            if errno(waited) == Some(4) {
                continue;
            }
            if errno(waited).is_some() {
                write_console(WAIT_FAILURE_MESSAGE);
                break;
            }
        }
        write_console(RESTART_MESSAGE);
        sleep_briefly();
    }
}

fn exec_probe_service() -> ! {
    let path = b"/sbin/ochre-probe\0";
    let argv: [*const u8; 2] = [path.as_ptr(), core::ptr::null()];
    let envp: [*const u8; 1] = [core::ptr::null()];
    // SAFETY: path, argv, and envp are NUL-terminated static/local arrays that
    // remain valid during execve. The kernel copies them before replacing this
    // process image. The executable is included in the initramfs.
    let result = unsafe {
        syscall6(
            SYS_EXECVE,
            path.as_ptr() as u64,
            argv.as_ptr() as u64,
            envp.as_ptr() as u64,
            0,
            0,
            0,
        )
    };
    if errno(result).is_some() {
        write_console(b"OchreOS: execve /sbin/ochre-probe failed\n");
    }
    exit(127)
}

#[repr(C)]
struct KernelTimespec {
    seconds: i64,
    nanoseconds: i64,
}

fn sleep_briefly() {
    let delay = KernelTimespec {
        seconds: 0,
        nanoseconds: 250_000_000,
    };
    // SAFETY: delay points to a valid kernel timespec for the duration of the
    // call; the remainder pointer is null and may be ignored on interruption.
    unsafe {
        syscall6(
            SYS_NANOSLEEP,
            (&delay as *const KernelTimespec) as u64,
            0,
            0,
            0,
            0,
            0,
        );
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
