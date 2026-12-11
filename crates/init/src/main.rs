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
const BACKOFF_LIMIT_MESSAGE: &[u8] = b"OchreOS: probe service restart limit reached\n";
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
const INITIAL_RESTART_DELAY_MS: u64 = 250;
const MAX_RESTART_DELAY_MS: u64 = 4_000;
const MAX_RESTART_ATTEMPTS: u32 = 8;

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
    if !service_dependencies_are_valid() {
        write_console(b"OchreOS: invalid service dependency table\n");
        loop {
            unsafe {
                syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
            }
        }
    }
    if service_table_has_cycle() {
        write_console(b"OchreOS: cyclic service dependency table\n");
        loop {
            unsafe {
                syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
            }
        }
    }

    let service_count = SERVICE_TABLE.len();
    if service_count == 0 {
        write_console(b"OchreOS: service table is empty\n");
        loop {
            unsafe {
                syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
            }
        }
    }

    let service = &SERVICE_TABLE[0];
    write_service_name(service);

    let signal_fd = setup_signal_fd();
    if errno(signal_fd).is_some() {
        write_console(SIGNAL_SETUP_FAILURE_MESSAGE);
        supervise_services_with_wait4();
    }

    write_console(SIGNAL_READY_MESSAGE);
    write_console(b"OchreOS: service table validated; starting probe\n");
    let mut probe_pid = spawn_probe_service(service);
    let display_service = &SERVICE_TABLE[1];
    write_service_name(display_service);
    let mut display_pid = spawn_probe_service(display_service);
    let mut probe_restart = RestartState::initial();
    let mut display_restart = RestartState::initial();
    write_console(SUPERVISOR_MESSAGE);
    loop {
        match wait_for_signal(signal_fd as i32) {
            SIGCHLD => {
                let probe_status = reap_if_exited_status(probe_pid);
                if let Some(status) = probe_status {
                    if restart_policy_allows(service.restart, status) && probe_restart.has_budget()
                    {
                        write_console(RESTART_MESSAGE);
                        probe_restart = probe_restart.record_failure();
                        sleep_for_ms(probe_restart.next_delay_ms());
                        probe_pid = spawn_probe_service(service);
                    } else {
                        write_console(BACKOFF_LIMIT_MESSAGE);
                        shutdown(probe_pid);
                    }
                }

                let display_status = reap_if_exited_status(display_pid);
                if let Some(status) = display_status {
                    if restart_policy_allows(display_service.restart, status)
                        && display_restart.has_budget()
                    {
                        write_console(b"OchreOS: display service exited; restarting\n");
                        display_restart = display_restart.record_failure();
                        sleep_for_ms(display_restart.next_delay_ms());
                        display_pid = spawn_probe_service(display_service);
                    } else {
                        write_console(b"OchreOS: display restart limit reached\n");
                    }
                }
            }
            SIGTERM | SIGINT => shutdown_two_services(probe_pid, display_pid),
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum RestartPolicy {
    Always,
}

#[derive(Clone, Copy)]
struct ServiceDefinition {
    name: &'static [u8],
    executable: &'static [u8],
    restart: RestartPolicy,
    dependencies: &'static [&'static [u8]],
}

const PROBE_SERVICE: ServiceDefinition = ServiceDefinition {
    name: b"probe",
    executable: b"/sbin/ochre-probe\0",
    restart: RestartPolicy::Always,
    dependencies: &[],
};

const DISPLAY_SERVICE: ServiceDefinition = ServiceDefinition {
    name: b"display",
    executable: b"/sbin/ochre-display-runtime\0",
    restart: RestartPolicy::Always,
    dependencies: &[b"probe"],
};

const SERVICE_TABLE: &[ServiceDefinition] = &[PROBE_SERVICE, DISPLAY_SERVICE];

#[derive(Clone, Copy)]
struct RestartState {
    consecutive_failures: u32,
}

impl RestartState {
    const fn initial() -> Self {
        Self {
            consecutive_failures: 0,
        }
    }

    const fn next_delay_ms(self) -> u64 {
        let shift = if self.consecutive_failures > 4 {
            4
        } else {
            self.consecutive_failures
        };
        let delay = INITIAL_RESTART_DELAY_MS << shift;
        if delay > MAX_RESTART_DELAY_MS {
            MAX_RESTART_DELAY_MS
        } else {
            delay
        }
    }

    const fn record_failure(mut self) -> Self {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self
    }

    const fn has_budget(self) -> bool {
        self.consecutive_failures < MAX_RESTART_ATTEMPTS
    }
}

const fn service_has_dependency(service: &ServiceDefinition, dependency: &[u8]) -> bool {
    let dependencies = service.dependencies;
    let mut index = 0;
    while index < dependencies.len() {
        let candidate = dependencies[index];
        if candidate.len() == dependency.len() {
            let mut byte = 0;
            let mut equal = true;
            while byte < candidate.len() {
                if candidate[byte] != dependency[byte] {
                    equal = false;
                    break;
                }
                byte += 1;
            }
            if equal {
                return true;
            }
        }
        index += 1;
    }
    false
}

fn service_table_has_cycle() -> bool {
    let mut service_index = 0;
    while service_index < SERVICE_TABLE.len() {
        let service = &SERVICE_TABLE[service_index];
        let mut dependency_index = 0;
        while dependency_index < service.dependencies.len() {
            let dependency = service.dependencies[dependency_index];
            let mut candidate_index = 0;
            while candidate_index < SERVICE_TABLE.len() {
                let candidate = &SERVICE_TABLE[candidate_index];
                if candidate.name.len() == dependency.len()
                    && service_has_dependency(candidate, service.name)
                    && service_has_dependency(service, candidate.name)
                {
                    return true;
                }
                candidate_index += 1;
            }
            dependency_index += 1;
        }
        service_index += 1;
    }
    false
}

fn service_dependencies_are_valid() -> bool {
    let mut service_index = 0;
    while service_index < SERVICE_TABLE.len() {
        let service = &SERVICE_TABLE[service_index];
        let mut dependency_index = 0;
        while dependency_index < service.dependencies.len() {
            let dependency = service.dependencies[dependency_index];
            let mut found = false;
            let mut candidate_index = 0;
            while candidate_index < SERVICE_TABLE.len() {
                if SERVICE_TABLE[candidate_index].name.len() == dependency.len() {
                    let mut byte = 0;
                    let mut equal = true;
                    while byte < dependency.len() {
                        if SERVICE_TABLE[candidate_index].name[byte] != dependency[byte] {
                            equal = false;
                            break;
                        }
                        byte += 1;
                    }
                    if equal {
                        found = true;
                        break;
                    }
                }
                candidate_index += 1;
            }
            if !found {
                return false;
            }
            dependency_index += 1;
        }
        service_index += 1;
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChildExitKind {
    Exited(i32),
    Signaled(u32),
    Unknown,
}

const fn decode_wait_status(status: i32) -> ChildExitKind {
    let signal = status & 0x7f;
    if signal == 0 {
        ChildExitKind::Exited((status >> 8) & 0xff)
    } else if signal == 0x7f {
        ChildExitKind::Unknown
    } else {
        ChildExitKind::Signaled(signal as u32)
    }
}

const fn wait_exit_status(status: i32) -> Option<i32> {
    match decode_wait_status(status) {
        ChildExitKind::Exited(code) => Some(code),
        ChildExitKind::Signaled(_) | ChildExitKind::Unknown => None,
    }
}

fn write_service_name(service: &ServiceDefinition) {
    write_console(b"OchreOS: starting service ");
    write_console(service.name);
    write_console(b"\n");
}

fn spawn_probe_service(service: &ServiceDefinition) -> i64 {
    loop {
        // SAFETY: fork takes no arguments. PID 1 is single-threaded; the child
        // immediately unblocks signals and execs the service image.
        let child_pid = unsafe { syscall6(SYS_FORK, 0, 0, 0, 0, 0, 0) };
        if child_pid == 0 {
            exec_service(service);
        }
        if errno(child_pid).is_some() {
            write_console(FORK_FAILURE_MESSAGE);
            sleep_for_ms(INITIAL_RESTART_DELAY_MS);
            continue;
        }
        return child_pid;
    }
}

fn supervise_services_with_wait4() -> ! {
    let probe_service = &SERVICE_TABLE[0];
    let display_service = &SERVICE_TABLE[1];
    let mut probe_restart = RestartState::initial();
    let mut display_restart = RestartState::initial();
    loop {
        let probe_pid = spawn_probe_service(probe_service);
        let display_pid = spawn_probe_service(display_service);
        write_console(SUPERVISOR_MESSAGE);

        let mut probe_status = 0_i32;
        let probe_waited = unsafe {
            syscall6(
                SYS_WAIT4,
                probe_pid as u64,
                (&mut probe_status as *mut i32) as u64,
                0,
                0,
                0,
                0,
            )
        };
        if probe_waited == probe_pid || errno(probe_waited) == Some(ECHILD) {
            if probe_restart.has_budget() {
                write_console(RESTART_MESSAGE);
                probe_restart = probe_restart.record_failure();
                sleep_for_ms(probe_restart.next_delay_ms());
                continue;
            }
            write_console(BACKOFF_LIMIT_MESSAGE);
            shutdown_two_services(probe_pid, display_pid);
        }

        if display_restart.has_budget() {
            display_restart = display_restart.record_failure();
            sleep_for_ms(display_restart.next_delay_ms());
        } else {
            write_console(b"OchreOS: display restart limit reached\n");
        }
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
            sleep_for_ms(INITIAL_RESTART_DELAY_MS);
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
            sleep_for_ms(INITIAL_RESTART_DELAY_MS);
        }
    }
}

fn restart_policy_allows(policy: RestartPolicy, exit_status: Option<i32>) -> bool {
    let _ = exit_status;
    match policy {
        RestartPolicy::Always => true,
    }
}

fn reap_if_exited_status(child_pid: i64) -> Option<Option<i32>> {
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
        Some(wait_exit_status(status))
    } else if waited == 0 || errno(waited) == Some(EINTR) {
        None
    } else {
        write_console(WAIT_FAILURE_MESSAGE);
        None
    }
}

fn shutdown_two_services(probe_pid: i64, display_pid: i64) -> ! {
    write_console(SHUTDOWN_MESSAGE);
    for child_pid in [probe_pid, display_pid] {
        let killed = unsafe { syscall6(SYS_KILL, child_pid as u64, SIGTERM as u64, 0, 0, 0, 0) };
        if errno(killed).is_some() && errno(killed) != Some(3) {
            write_console(WAIT_FAILURE_MESSAGE);
        }

        let mut status = 0_i32;
        loop {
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
    }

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
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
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

fn exec_service(service: &ServiceDefinition) -> ! {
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

    let path = service.executable;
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

fn sleep_for_ms(milliseconds: u64) {
    let seconds = milliseconds / 1_000;
    let nanoseconds = ((milliseconds % 1_000) * 1_000_000) as i64;
    let delay = KernelTimespec {
        seconds: seconds as i64,
        nanoseconds,
    };
    // SAFETY: delay points to a valid kernel timespec for the duration of the
    // nanosleep call; the remainder pointer is null and may be ignored.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_table_keeps_probe_first() {
        assert_eq!(SERVICE_TABLE.len(), 2);
        assert_eq!(SERVICE_TABLE[0].name, b"probe");
        assert_eq!(SERVICE_TABLE[0].executable, b"/sbin/ochre-probe\0");
        assert!(SERVICE_TABLE[0].dependencies.is_empty());
        assert_eq!(SERVICE_TABLE[1].name, b"display");
        assert_eq!(
            SERVICE_TABLE[1].executable,
            b"/sbin/ochre-display-runtime\0"
        );
        assert_eq!(SERVICE_TABLE[1].dependencies, &[b"probe" as &[u8]]);
    }

    #[test]
    fn probe_service_dependencies_are_valid_and_cycle_free() {
        assert!(service_dependencies_are_valid());
        assert!(!service_table_has_cycle());
        assert!(!service_has_dependency(&SERVICE_TABLE[0], b"missing"));
    }

    #[test]
    fn restart_backoff_is_bounded_and_bounded_by_attempt_budget() {
        let mut state = RestartState::initial();
        assert_eq!(state.next_delay_ms(), 250);
        state = state.record_failure();
        assert_eq!(state.next_delay_ms(), 500);
        for _ in 0..20 {
            state = state.record_failure();
        }
        assert_eq!(state.next_delay_ms(), 4_000);
        assert!(!state.has_budget());
    }

    #[test]
    fn wait_status_distinguishes_exit_and_signal() {
        assert_eq!(decode_wait_status(0), ChildExitKind::Exited(0));
        assert_eq!(decode_wait_status(7 << 8), ChildExitKind::Exited(7));
        assert_eq!(decode_wait_status(9), ChildExitKind::Signaled(9));
        assert_eq!(decode_wait_status(0xffff), ChildExitKind::Unknown);
        assert_eq!(wait_exit_status(0), Some(0));
        assert_eq!(wait_exit_status(7 << 8), Some(7));
        assert_eq!(wait_exit_status(9), None);
    }

    #[test]
    fn restart_policy_handles_normal_and_failed_exits() {
        assert!(restart_policy_allows(RestartPolicy::Always, Some(0)));
        assert!(restart_policy_allows(RestartPolicy::Always, Some(1)));
        assert!(restart_policy_allows(RestartPolicy::Always, None));
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write_console(PANIC_MESSAGE);
    exit(127)
}
