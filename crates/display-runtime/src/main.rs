#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use ochre_linux_abi::{
    SYS_CLOSE, SYS_EXIT_GROUP, SYS_GETDENTS64, SYS_OPENAT, SYS_PAUSE, SYS_WRITE, errno, syscall6,
};

const AT_FDCWD: u64 = -100_i64 as u64;
const O_RDONLY: u64 = 0;

core::arch::global_asm!(
    ".global _start",
    ".type _start, @function",
    "_start:",
    "and rsp, -16",
    "call ochre_display_runtime_main",
    "ud2",
    ".size _start, .-_start",
);

#[unsafe(no_mangle)]
pub extern "C" fn ochre_display_runtime_main() -> ! {
    write_console(b"OchreOS: display runtime starting\n");
    probe_directory(b"/sys/class/drm\0", b"OchreOS: DRM ");
    probe_directory(b"/sys/class/input\0", b"OchreOS: input ");
    write_console(b"OchreOS: display discovery complete\n");

    loop {
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

fn probe_directory(path: &'static [u8], prefix: &'static [u8]) {
    // SAFETY: path is NUL-terminated static storage; AT_FDCWD makes openat
    // relative to the process's current directory when path is absolute.
    let fd = unsafe {
        syscall6(
            SYS_OPENAT,
            AT_FDCWD,
            path.as_ptr() as u64,
            O_RDONLY,
            0,
            0,
            0,
        )
    };
    if errno(fd).is_some() {
        write_console(b"OchreOS: display discovery directory unavailable\n");
        write_console(prefix);
        write_console(b"open failed\n");
        return;
    }
    write_console(prefix);
    write_console(b"directory opened\n");

    let mut buffer = MaybeUninit::<[u8; 4096]>::uninit();
    loop {
        // SAFETY: buffer is writable for getdents64 and remains valid for read.
        let count = unsafe {
            syscall6(
                SYS_GETDENTS64,
                fd as u64,
                buffer.as_mut_ptr() as u64,
                4096,
                0,
                0,
                0,
            )
        };
        if count < 0 {
            write_console(prefix);
            write_console(b"getdents failed\n");
            break;
        }
        if count == 0 {
            break;
        }

        let bytes =
            unsafe { core::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), count as usize) };
        let mut offset = 0_usize;
        while offset + 19 <= bytes.len() {
            let reclen = u16::from_ne_bytes([bytes[offset + 16], bytes[offset + 17]]) as usize;
            if reclen == 0 || offset + reclen > bytes.len() {
                break;
            }
            let name_start = offset + 19;
            let name_end = offset + reclen;
            if name_start < name_end {
                let mut name = &bytes[name_start..name_end];
                while let Some(last) = name.last() {
                    if *last == 0 {
                        name = &name[..name.len() - 1];
                    } else {
                        break;
                    }
                }
                if !name.is_empty() && name != b"." && name != b".." {
                    write_console(prefix);
                    write_console(name);
                    write_console(b"\n");
                }
            }
            offset += reclen;
        }
    }

    unsafe {
        syscall6(SYS_CLOSE, fd as u64, 0, 0, 0, 0, 0);
    }
}

fn write_console(mut bytes: &[u8]) {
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

#[unsafe(no_mangle)]
pub extern "C" fn rust_eh_personality() {}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    write_console(b"OchreOS: display runtime panic\n");
    unsafe {
        syscall6(SYS_EXIT_GROUP, 127, 0, 0, 0, 0, 0);
    }
    loop {
        core::hint::spin_loop();
    }
}
