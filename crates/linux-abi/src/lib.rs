#![no_std]

//! Minimal x86_64 Linux syscall ABI primitives for first-party OchreOS code.
//!
//! This crate deliberately does not provide libc, filesystem abstractions, or
//! POSIX compatibility. It exposes the raw Linux syscall boundary only.

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("ochre-linux-abi currently supports x86_64 Linux only");

/// Linux x86_64 syscall number for `read`.
pub const SYS_READ: usize = 0;
/// Linux x86_64 syscall number for `open`.
pub const SYS_OPEN: usize = 2;
/// Linux x86_64 syscall number for `poll`.
pub const SYS_POLL: usize = 7;
/// Linux x86_64 syscall number for `fork`.
pub const SYS_FORK: usize = 57;
/// Linux x86_64 syscall number for `execve`.
pub const SYS_EXECVE: usize = 59;
/// Linux x86_64 syscall number for `kill`.
pub const SYS_KILL: usize = 62;
/// Linux x86_64 syscall number for `getppid`.
pub const SYS_GETPPID: usize = 110;
/// Linux x86_64 syscall number for `wait4`.
pub const SYS_WAIT4: usize = 61;
/// Linux x86_64 syscall number for `nanosleep`.
pub const SYS_NANOSLEEP: usize = 35;
/// Linux x86_64 syscall number for `write`.
pub const SYS_WRITE: usize = 1;
/// Linux x86_64 syscall number for `close`.
pub const SYS_CLOSE: usize = 3;
/// Linux x86_64 syscall number for `rt_sigaction`.
pub const SYS_RT_SIGACTION: usize = 13;
/// Linux x86_64 syscall number for `rt_sigprocmask`.
pub const SYS_RT_SIGPROCMASK: usize = 14;
/// Linux x86_64 syscall number for `mmap`.
pub const SYS_MMAP: usize = 9;
/// Linux x86_64 syscall number for `munmap`.
pub const SYS_MUNMAP: usize = 11;
/// Linux x86_64 syscall number for `ioctl`.
pub const SYS_IOCTL: usize = 16;
/// Linux x86_64 syscall number for `getdents64`.
pub const SYS_GETDENTS64: usize = 217;
/// Linux x86_64 syscall number for `pause`.
pub const SYS_PAUSE: usize = 34;
/// Linux x86_64 syscall number for `uname`.
pub const SYS_UNAME: usize = 63;
/// Linux x86_64 syscall number for `reboot`.
pub const SYS_REBOOT: usize = 169;
/// Linux x86_64 syscall number for `mount`.
pub const SYS_MOUNT: usize = 165;
/// Linux x86_64 syscall number for `openat`.
pub const SYS_OPENAT: usize = 257;
/// Linux x86_64 syscall number for `signalfd4`.
pub const SYS_SIGNALFD4: usize = 289;
/// Linux x86_64 syscall number for `exit_group`.
pub const SYS_EXIT_GROUP: usize = 231;

/// Return whether a raw Linux syscall result encodes an error.
///
/// Linux reserves the signed return range `-1..=-4095` for errors.
#[must_use]
pub const fn is_error(result: i64) -> bool {
    result < 0 && result >= -4095
}

/// Convert a raw syscall result into a non-negative errno, if it is an error.
#[must_use]
pub const fn errno(result: i64) -> Option<i32> {
    if is_error(result) {
        Some((-result) as i32)
    } else {
        None
    }
}

/// Invoke an x86_64 Linux system call with six arguments.
///
/// # Safety
///
/// The caller must pass the argument values and pointed-to memory expected by
/// the selected syscall. Linux does not validate Rust pointer provenance or
/// buffer lifetimes. The syscall may read from or write to any supplied address
/// according to its kernel ABI. This function returns the raw kernel result;
/// callers must check [`errno`] before treating a negative value as success.
#[inline]
pub unsafe fn syscall6(
    number: usize,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
    arg6: u64,
) -> i64 {
    let result: i64;
    // SAFETY: The caller guarantees valid syscall arguments. Register mapping
    // follows the x86_64 Linux syscall ABI; rcx and r11 are clobbered by SYSCALL.
    unsafe {
        core::arch::asm!(
            "syscall",
            inlateout("rax") number as i64 => result,
            in("rdi") arg1,
            in("rsi") arg2,
            in("rdx") arg3,
            in("r10") arg4,
            in("r8") arg5,
            in("r9") arg6,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::{errno, is_error};

    #[test]
    fn identifies_the_linux_error_range() {
        assert!(!is_error(0));
        assert!(!is_error(4096));
        assert!(is_error(-1));
        assert!(is_error(-4095));
        assert!(!is_error(-4096));
    }

    #[test]
    fn converts_raw_errno_values() {
        assert_eq!(errno(-2), Some(2));
        assert_eq!(errno(-4095), Some(4095));
        assert_eq!(errno(0), None);
        assert_eq!(errno(-4096), None);
    }
}
