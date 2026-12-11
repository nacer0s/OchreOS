#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use ochre_linux_abi::{
    SYS_CLOSE, SYS_EXIT_GROUP, SYS_OPENAT, SYS_READ, SYS_WRITE, errno, syscall6,
};

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "mov rdi, rsp",
    "call ochre_cat_main",
    "ud2",
    ".size _start, .-_start",
);

/// Initial Rust entrypoint for the static cat executable.
///
/// # Safety
/// `initial_stack` must point at the Linux initial process stack containing
/// argc followed by a valid argv pointer array and NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ochre_cat_main(initial_stack: *const u64) -> ! {
    // SAFETY: Linux places argc followed by argv pointers at the initial stack.
    let argc = unsafe { initial_stack.read() } as usize;
    if argc <= 1 {
        write(b"cat: no paths supplied\n");
        exit(1);
    }

    let mut status = 0_u64;
    let mut argument = 1_usize;
    while argument < argc {
        // SAFETY: argv[argument] is a kernel-provided pointer that remains
        // readable for the lifetime of this process.
        let path = unsafe { initial_stack.add(argument + 1).read() } as *const u8;
        if path.is_null() || !cat_path(path) {
            write(b"cat: cannot open path\n");
            status = 1;
        }
        argument += 1;
    }
    exit(status)
}

fn write(mut bytes: &[u8]) {
    while !bytes.is_empty() {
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

fn cat_path(path: *const u8) -> bool {
    const AT_FDCWD: u64 = -100_i64 as u64;

    // SAFETY: Linux argv strings are NUL-terminated. This scans only to the
    // first NUL to produce the openat path buffer without allocation.
    let mut length = 0_usize;
    unsafe {
        while path.add(length).read() != 0 {
            length += 1;
        }
    }
    let path_slice = unsafe { core::slice::from_raw_parts(path, length + 1) };

    // SAFETY: path_slice remains valid for the openat call and includes NUL.
    let fd = unsafe { syscall6(SYS_OPENAT, AT_FDCWD, path_slice.as_ptr() as u64, 0, 0, 0, 0) };
    if errno(fd).is_some() {
        return false;
    }

    let mut buffer = MaybeUninit::<[u8; 4096]>::uninit();
    loop {
        // SAFETY: buffer storage is writable and remains valid for the read call.
        let count = unsafe {
            syscall6(
                SYS_READ,
                fd as u64,
                buffer.as_mut_ptr() as u64,
                4096,
                0,
                0,
                0,
            )
        };
        if count == 0 {
            break;
        }
        if errno(count).is_some() {
            unsafe {
                syscall6(SYS_CLOSE, fd as u64, 0, 0, 0, 0, 0);
            }
            return false;
        }
        // SAFETY: read succeeded and initialized exactly count bytes.
        let bytes =
            unsafe { core::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), count as usize) };
        write(bytes);
    }

    // SAFETY: fd is the descriptor returned by openat.
    unsafe {
        syscall6(SYS_CLOSE, fd as u64, 0, 0, 0, 0, 0);
    }
    true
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
    write(b"cat: panic\n");
    exit(127)
}
