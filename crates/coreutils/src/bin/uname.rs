#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use ochre_linux_abi::{SYS_EXIT_GROUP, SYS_UNAME, SYS_WRITE, errno, syscall6};

#[repr(C)]
struct UtsName {
    sysname: [u8; 65],
    nodename: [u8; 65],
    release: [u8; 65],
    version: [u8; 65],
    machine: [u8; 65],
    domainname: [u8; 65],
}

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "call ochre_uname_main",
    "ud2",
    ".size _start, .-_start",
);

#[unsafe(no_mangle)]
pub extern "C" fn ochre_uname_main() -> ! {
    let mut uts = MaybeUninit::<UtsName>::uninit();

    // SAFETY: uts is writable kernel utsname storage for the duration of uname.
    let result = unsafe { syscall6(SYS_UNAME, uts.as_mut_ptr() as u64, 0, 0, 0, 0, 0) };
    if errno(result).is_some() {
        write(b"uname: uname failed\n");
        exit(1);
    }

    // SAFETY: uname returned success, so the kernel initialized utsname fields.
    let uts = unsafe { uts.assume_init_ref() };
    write_c_string(&uts.sysname);
    write(b" ");
    write_c_string(&uts.nodename);
    write(b" ");
    write_c_string(&uts.release);
    write(b" ");
    write_c_string(&uts.version);
    write(b" ");
    write_c_string(&uts.machine);
    write(b"\n");
    exit(0)
}

fn write_c_string(bytes: &[u8]) {
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    write(&bytes[..length]);
}

fn write(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        // SAFETY: fd 1 is the standard output inherited from PID 1 or a caller.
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
    unsafe {
        syscall6(SYS_EXIT_GROUP, status, 0, 0, 0, 0, 0);
    }
    loop {
        core::hint::spin_loop();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write(b"uname: panic\n");
    exit(127)
}
