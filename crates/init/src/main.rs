#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use ochre_linux_abi::{
    SYS_EXECVE, SYS_EXIT_GROUP, SYS_FORK, SYS_KILL, SYS_MOUNT, SYS_NANOSLEEP, SYS_PAUSE, SYS_POLL,
    SYS_REBOOT, SYS_RT_SIGACTION, SYS_RT_SIGPROCMASK, SYS_SIGNALFD4, SYS_WAIT4, SYS_WRITE, errno,
    syscall6,
};

const START_MESSAGE: &[u8] = b"OchreOS: Rust PID 1 starting\n";
const READY_MESSAGE: &[u8] = b"OchreOS: early mounts complete\n";
const SUPERVISOR_MESSAGE: &[u8] = b"OchreOS: PID 1 supervising probe service\n";
const RESTART_MESSAGE: &[u8] = b"OchreOS: probe service exited; restarting\n";
const FORK_FAILURE_MESSAGE: &[u8] = b"OchreOS: fork failed; retrying\n";
const WAIT_FAILURE_MESSAGE: &[u8] = b"OchreOS: wait4 failed; retrying\n";
const SIGNAL_SETUP_FAILURE_MESSAGE: &[u8] = b"OchreOS: signal setup failed; using wait4 fallback\n";
const SIGNAL_MASK_FAILURE_MESSAGE: &[u8] = b"OchreOS: rt_sigprocmask failed\n";
const SIGNAL_ACTION_FAILURE_MESSAGE: &[u8] = b"OchreOS: rt_sigaction failed\n";
const SIGNAL_FD_FAILURE_MESSAGE: &[u8] = b"OchreOS: signalfd4 failed\n";
const SIGNAL_READY_MESSAGE: &[u8] = b"OchreOS: lifecycle signal handling ready\n";
const SHUTDOWN_MESSAGE: &[u8] = b"OchreOS: shutdown requested\n";
const POWEROFF_FAILURE_MESSAGE: &[u8] = b"OchreOS: poweroff syscall failed\n";
const PANIC_MESSAGE: &[u8] = b"OchreOS: PID 1 panic\n";

const SIGINT: u32 = 2;
const SIGCHLD: u32 = 17;
const SIGTERM: u32 = 15;
const EINTR: i32 = 4;
const ECHILD: i32 = 10;
const WNOHANG: u64 = 1;
const SIG_BLOCK: u64 = 0;
const SIG_UNBLOCK: u64 = 1;
const KERNEL_SIGSET_SIZE: u64 = 8;
const SIGNAL_SET: u64 = (1 << (SIGINT - 1)) | (1 << (SIGTERM - 1)) | (1 << (SIGCHLD - 1));
const SIGNALFD_FLAGS: u64 = 0x800 | 0x80000; // SFD_NONBLOCK | SFD_CLOEXEC
const SA_RESTORER: u64 = 0x0400_0000;
const POLLIN: i16 = 0x001;
const SIGNAL_INFO_SIZE: usize = 128;
const REBOOT_MAGIC1: u64 = 0xfee1_dead;
const REBOOT_MAGIC2: u64 = 672_274_793;
const REBOOT_CMD_POWER_OFF: u64 = 0x4321_fedc;

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "call ochre_init_main",
    "ud2",
    ".size _start, .-_start",
    ".global ochre_signal_restorer",
    ".type ochre_signal_restorer, @function",
    "ochre_signal_restorer:",
    "mov rax, 15",
    "syscall",
    "ud2",
    ".size ochre_signal_restorer, .-ochre_signal_restorer",
);

unsafe extern "C" {
    fn ochre_signal_restorer();
}

/// The kernel transfers control through the assembly entrypoint when this
/// executable is PID 1. The trampoline establishes the SysV call alignment.
///
/// This bring-up version mounts the basic kernel filesystems, blocks lifecycle
/// signals into signalfd, and supervises one exec'd Rust service. Configurable
/// service policy and hardware shutdown integration remain subsequent work.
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
    let signal_fd = setup_signal_fd();
    if errno(signal_fd).is_some() {
        write_console(SIGNAL_SETUP_FAILURE_MESSAGE);
        supervise_probe_with_wait4();
    }

    write_console(SIGNAL_READY_MESSAGE);
    let mut child_pid = spawn_probe_service();
    write_console(SUPERVISOR_MESSAGE);
    loop {
        match wait_for_signal(signal_fd as i32) {
            SIGCHLD => {
                if reap_if_exited(child_pid) {
                    write_console(RESTART_MESSAGE);
                    sleep_briefly();
                    child_pid = spawn_probe_service();
                }
            }
            SIGTERM | SIGINT => shutdown(child_pid),
            _ => {}
        }
    }
}

fn setup_signal_fd() -> i64 {
    // Block the signals before forking so the parent can consume them through
    // signalfd rather than racing an asynchronous signal handler.
    let result = unsafe {
        syscall6(
            SYS_RT_SIGPROCMASK,
            SIG_BLOCK,
            (&SIGNAL_SET as *const u64) as u64,
            0,
            KERNEL_SIGSET_SIZE,
            0,
            0,
        )
    };
    if errno(result).is_some() {
        write_console(SIGNAL_MASK_FAILURE_MESSAGE);
        return result;
    }

    // Linux restricts signals sent to PID 1 unless it has installed a handler
    // for them. The signals stay blocked, so signalfd consumes them normally.
    for signal in [SIGINT, SIGTERM, SIGCHLD] {
        let result = install_signal_handler(signal);
        if errno(result).is_some() {
            write_console(SIGNAL_ACTION_FAILURE_MESSAGE);
            return result;
        }
    }

    // SAFETY: the signal mask is a valid kernel sigset_t of eight bytes; flags
    // are SFD_NONBLOCK | SFD_CLOEXEC. The returned descriptor is owned by PID 1.
    let fd = unsafe {
        syscall6(
            SYS_SIGNALFD4,
            u64::MAX,
            (&SIGNAL_SET as *const u64) as u64,
            KERNEL_SIGSET_SIZE,
            SIGNALFD_FLAGS,
            0,
            0,
        )
    };
    if errno(fd).is_some() {
        write_console(SIGNAL_FD_FAILURE_MESSAGE);
    }
    fd
}

#[repr(C)]
struct KernelSigAction {
    handler: u64,
    flags: u64,
    restorer: u64,
    mask: u64,
}

extern "C" fn signal_noop(_signal: i32) {}

fn install_signal_handler(signal: u32) -> i64 {
    let action = KernelSigAction {
        handler: signal_noop as *const () as usize as u64,
        flags: SA_RESTORER,
        // The assembly restorer invokes the x86_64 rt_sigreturn syscall.
        restorer: ochre_signal_restorer as *const () as usize as u64,
        mask: 0,
    };
    // SAFETY: action matches Linux x86_64 kernel_sigaction layout and remains
    // valid for the duration of rt_sigaction; sigsetsize is eight bytes.
    unsafe {
        syscall6(
            SYS_RT_SIGACTION,
            signal as u64,
            (&action as *const KernelSigAction) as u64,
            0,
            KERNEL_SIGSET_SIZE,
            0,
            0,
        )
    }
}

fn spawn_probe_service() -> i64 {
    loop {
        // SAFETY: fork takes no arguments. PID 1 is single-threaded; the child
        // immediately unblocks signals and execs the service image.
        let child_pid = unsafe { syscall6(SYS_FORK, 0, 0, 0, 0, 0, 0) };
        if child_pid == 0 {
            exec_probe_service();
        }
        if errno(child_pid).is_some() {
            write_console(FORK_FAILURE_MESSAGE);
            sleep_briefly();
            continue;
        }
        return child_pid;
    }
}

fn supervise_probe_with_wait4() -> ! {
    loop {
        let child_pid = spawn_probe_service();
        write_console(SUPERVISOR_MESSAGE);
        let mut status = 0_i32;
        loop {
            // SAFETY: status points to writable stack storage. wait4 blocks on
            // this child and rusage is not requested.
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
            if waited == child_pid || errno(waited) == Some(ECHILD) {
                break;
            }
            if errno(waited) == Some(EINTR) {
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

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

fn wait_for_signal(signal_fd: i32) -> u32 {
    loop {
        let mut poll_fd = PollFd {
            fd: signal_fd,
            events: POLLIN,
            revents: 0,
        };
        // SAFETY: poll_fd is writable stack storage for one pollfd. A timeout
        // of -1 blocks until a signal record is available on signalfd.
        let ready = unsafe {
            syscall6(
                SYS_POLL,
                (&mut poll_fd as *mut PollFd) as u64,
                1,
                u64::MAX,
                0,
                0,
                0,
            )
        };
        if errno(ready) == Some(EINTR) {
            continue;
        }
        if errno(ready).is_some() {
            write_console(WAIT_FAILURE_MESSAGE);
            sleep_briefly();
            continue;
        }
        if ready == 0 || poll_fd.revents & POLLIN == 0 {
            continue;
        }

        let mut info = MaybeUninit::<[u8; SIGNAL_INFO_SIZE]>::uninit();
        // SAFETY: signalfd writes complete fixed-size records into this valid
        // writable buffer. We read only the first u32 after at least four bytes
        // have been reported as written.
        let count = unsafe {
            syscall6(
                ochre_linux_abi::SYS_READ,
                signal_fd as u64,
                info.as_mut_ptr() as u64,
                SIGNAL_INFO_SIZE as u64,
                0,
                0,
                0,
            )
        };
        if count >= 4 {
            // SAFETY: a successful signalfd read wrote at least these four
            // bytes; the signal number is the first field in signalfd_siginfo.
            return unsafe { info.as_ptr().cast::<u32>().read_unaligned() };
        }
        if errno(count) != Some(11) && errno(count) != Some(EINTR) {
            write_console(WAIT_FAILURE_MESSAGE);
            sleep_briefly();
        }
    }
}

fn reap_if_exited(child_pid: i64) -> bool {
    let mut status = 0_i32;
    // SAFETY: status is writable stack storage. WNOHANG ensures PID 1 does not
    // block when receiving a coalesced or stale SIGCHLD notification.
    let waited = unsafe {
        syscall6(
            SYS_WAIT4,
            child_pid as u64,
            (&mut status as *mut i32) as u64,
            WNOHANG,
            0,
            0,
            0,
        )
    };
    if waited == child_pid || errno(waited) == Some(ECHILD) {
        true
    } else if waited == 0 || errno(waited) == Some(EINTR) {
        false
    } else {
        write_console(WAIT_FAILURE_MESSAGE);
        false
    }
}

fn shutdown(child_pid: i64) -> ! {
    write_console(SHUTDOWN_MESSAGE);
    // SAFETY: kill targets the supervised child and sends SIGTERM. The child
    // unblocked the supervisor signal set before execve.
    let killed = unsafe { syscall6(SYS_KILL, child_pid as u64, SIGTERM as u64, 0, 0, 0, 0) };
    if errno(killed).is_some() && errno(killed) != Some(3) {
        write_console(WAIT_FAILURE_MESSAGE);
    }

    let mut status = 0_i32;
    loop {
        // SAFETY: status is writable stack memory; PID 1 waits for its one
        // managed child before requesting a kernel poweroff.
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
        if waited == child_pid || errno(waited) == Some(ECHILD) {
            break;
        }
        if errno(waited) == Some(EINTR) {
            continue;
        }
        if errno(waited).is_some() {
            write_console(WAIT_FAILURE_MESSAGE);
            break;
        }
    }

    // SAFETY: Linux documents these magic values and command for reboot(2).
    // PID 1 has CAP_SYS_BOOT in the initial user namespace.
    unsafe {
        syscall6(
            SYS_REBOOT,
            REBOOT_MAGIC1,
            REBOOT_MAGIC2,
            REBOOT_CMD_POWER_OFF,
            0,
            0,
            0,
        );
    }
    write_console(POWEROFF_FAILURE_MESSAGE);
    loop {
        // SAFETY: if poweroff is denied, keep PID 1 alive rather than return.
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

fn exec_probe_service() -> ! {
    // The parent blocks these signals to consume them with signalfd. Restore
    // normal child behavior before exec so SIGTERM terminates the service.
    // SAFETY: SIGNAL_SET points to a valid eight-byte kernel sigset_t.
    let unblocked = unsafe {
        syscall6(
            SYS_RT_SIGPROCMASK,
            SIG_UNBLOCK,
            (&SIGNAL_SET as *const u64) as u64,
            0,
            KERNEL_SIGSET_SIZE,
            0,
            0,
        )
    };
    if errno(unblocked).is_some() {
        write_console(b"OchreOS: failed to unblock service signals\n");
        exit(127);
    }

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
