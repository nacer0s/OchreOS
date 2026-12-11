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
/// Linux x86_64 syscall number for `fsync`.
pub const SYS_FSYNC: usize = 74;
/// Linux x86_64 syscall number for `clock_gettime`.
pub const SYS_CLOCK_GETTIME: usize = 228;

/// Linux x86_64 syscall number for `exit_group`.
pub const SYS_EXIT_GROUP: usize = 231;

/// `LINUX_REBOOT_MAGIC1`.
pub const LINUX_REBOOT_MAGIC1: u64 = 0xfee1_dead;
/// `LINUX_REBOOT_MAGIC2`.
pub const LINUX_REBOOT_MAGIC2: u64 = 672_274_793;
/// `LINUX_REBOOT_CMD_RESTART`.
pub const LINUX_REBOOT_CMD_RESTART: u64 = 0x0123_4567;
/// `LINUX_REBOOT_CMD_POWER_OFF`.
pub const LINUX_REBOOT_CMD_POWER_OFF: u64 = 0x4321_fedc;

/// Linux DRM mode-card resources request layout.
///
/// This mirrors `struct drm_mode_card_res` from Linux UAPI:
/// four 64-bit output pointers followed by eight 32-bit counts/dimensions.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeCardRes {
    pub fb_id_ptr: u64,
    pub crtc_id_ptr: u64,
    pub connector_id_ptr: u64,
    pub encoder_id_ptr: u64,
    pub count_fbs: u32,
    pub count_crtcs: u32,
    pub count_connectors: u32,
    pub count_encoders: u32,
    pub min_width: u32,
    pub max_width: u32,
    pub min_height: u32,
    pub max_height: u32,
}

/// Linux DRM mode information request layout.
///
/// This mirrors `struct drm_mode_modeinfo` from Linux UAPI. The kernel fills
/// display timings and a fixed 32-byte mode name.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeModeInfo {
    pub clock: u32,
    pub hdisplay: u16,
    pub hsync_start: u16,
    pub hsync_end: u16,
    pub htotal: u16,
    pub hskew: u16,
    pub vdisplay: u16,
    pub vsync_start: u16,
    pub vsync_end: u16,
    pub vtotal: u16,
    pub vscan: u16,
    pub vrefresh: u32,
    pub flags: u32,
    pub kind: u32,
    pub name: [u8; 32],
}

/// Linux DRM CRTC request layout.
///
/// This mirrors `struct drm_mode_crtc` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeCrtc {
    pub set_connectors_ptr: u64,
    pub count_connectors: u32,
    pub crtc_id: u32,
    pub fb_id: u32,
    pub x: u32,
    pub y: u32,
    pub gamma_size: u32,
    pub mode_valid: u32,
    pub mode: DrmModeModeInfo,
}

/// Linux DRM encoder request layout.
///
/// This mirrors `struct drm_mode_get_encoder` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeGetEncoder {
    pub encoder_id: u32,
    pub encoder_type: u32,
    pub crtc_id: u32,
    pub possible_crtcs: u32,
    pub possible_clones: u32,
}

/// Linux DRM connector request layout.
///
/// This mirrors `struct drm_mode_get_connector` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeGetConnector {
    pub encoders_ptr: u64,
    pub modes_ptr: u64,
    pub props_ptr: u64,
    pub prop_values_ptr: u64,
    pub count_modes: u32,
    pub count_props: u32,
    pub count_encoders: u32,
    pub encoder_id: u32,
    pub connector_id: u32,
    pub connector_type: u32,
    pub connector_type_id: u32,
    pub connection: u32,
    pub mm_width: u32,
    pub mm_height: u32,
    pub subpixel: u32,
    pub pad: u32,
}

/// Linux DRM dumb-buffer creation request layout.
///
/// This mirrors `struct drm_mode_create_dumb` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeCreateDumb {
    pub height: u32,
    pub width: u32,
    pub bpp: u32,
    pub flags: u32,
    pub handle: u32,
    pub pitch: u32,
    pub size: u64,
}

/// Linux DRM dumb-buffer mapping request layout.
///
/// This mirrors `struct drm_mode_map_dumb` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeMapDumb {
    pub handle: u32,
    pub pad: u32,
    pub offset: u64,
}

/// Linux DRM framebuffer creation request layout.
///
/// This mirrors `struct drm_mode_fb_cmd2` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeFbCmd2 {
    pub fb_id: u32,
    pub width: u32,
    pub height: u32,
    pub pixel_format: u32,
    pub flags: u32,
    pub handles: [u32; 4],
    pub pitches: [u32; 4],
    pub offsets: [u32; 4],
    pub modifier: [u64; 4],
}

/// Linux DRM framebuffer dirty request layout.
///
/// This mirrors `struct drm_mode_fb_dirty_cmd` from Linux UAPI.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DrmModeFbDirtyCmd {
    pub fb_id: u32,
    pub flags: u32,
    pub color: u32,
    pub num_clips: u32,
    pub clips_ptr: u64,
}

/// `DRM_FORMAT_XRGB8888` fourcc, matching little-endian X:R:G:B pixels.
pub const DRM_FORMAT_XRGB8888: u32 = 0x3432_5258;

/// Encode a Linux `_IOWR` ioctl request with the DRM base byte.
pub const fn drm_iowr(nr: u64, size: u64) -> u64 {
    const DRM_IOCTL_BASE: u64 = b'd' as u64;
    (3 << 30) | (size << 16) | (DRM_IOCTL_BASE << 8) | nr
}

/// Linux x86_64 ioctl number for DRM_MODE_GETRESOURCES.
pub const fn drm_mode_getresources_ioctl() -> u64 {
    drm_iowr(0xA0, 64)
}

/// Linux x86_64 ioctl number for DRM_MODE_GETCRTC.
pub const fn drm_mode_getcrtc_ioctl() -> u64 {
    drm_iowr(0xA1, 104)
}

/// Linux x86_64 ioctl number for DRM_MODE_SETCRTC.
pub const fn drm_mode_setcrtc_ioctl() -> u64 {
    drm_iowr(0xA2, 104)
}

/// Linux x86_64 ioctl number for DRM_MODE_GETENCODER.
pub const fn drm_mode_getencoder_ioctl() -> u64 {
    drm_iowr(0xA6, 20)
}

/// Linux x86_64 ioctl number for DRM_MODE_GETCONNECTOR.
pub const fn drm_mode_getconnector_ioctl() -> u64 {
    drm_iowr(0xA7, 80)
}

/// Linux x86_64 ioctl number for DRM_MODE_DIRTYFB.
pub const fn drm_mode_dirtyfb_ioctl() -> u64 {
    drm_iowr(0xB1, 24)
}

/// Linux x86_64 ioctl number for DRM_MODE_CREATE_DUMB.
pub const fn drm_mode_create_dumb_ioctl() -> u64 {
    drm_iowr(0xB2, 32)
}

/// Linux x86_64 ioctl number for DRM_MODE_MAP_DUMB.
pub const fn drm_mode_map_dumb_ioctl() -> u64 {
    drm_iowr(0xB3, 16)
}

/// Linux x86_64 ioctl number for DRM_MODE_ADDFB2.
pub const fn drm_mode_addfb2_ioctl() -> u64 {
    drm_iowr(0xB8, 104)
}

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
    use super::{
        DRM_FORMAT_XRGB8888, DrmModeCardRes, DrmModeCreateDumb, DrmModeCrtc, DrmModeFbCmd2,
        DrmModeFbDirtyCmd, DrmModeGetConnector, DrmModeGetEncoder, DrmModeMapDumb, DrmModeModeInfo,
        drm_mode_addfb2_ioctl, drm_mode_create_dumb_ioctl, drm_mode_dirtyfb_ioctl,
        drm_mode_getconnector_ioctl, drm_mode_getcrtc_ioctl, drm_mode_getencoder_ioctl,
        drm_mode_getresources_ioctl, drm_mode_map_dumb_ioctl, drm_mode_setcrtc_ioctl, errno,
        is_error,
    };

    #[test]
    fn identifies_the_linux_error_range() {
        assert!(!is_error(0));
        assert!(!is_error(4096));
        assert!(is_error(-1));
        assert!(is_error(-4095));
        assert!(!is_error(-4096));
    }

    #[test]
    fn drm_mode_card_res_matches_linux_layout() {
        assert_eq!(core::mem::size_of::<DrmModeCardRes>(), 64);
        assert_eq!(core::mem::align_of::<DrmModeCardRes>(), 8);
    }

    #[test]
    fn drm_uapi_struct_sizes_match_linux() {
        assert_eq!(core::mem::size_of::<DrmModeModeInfo>(), 68);
        assert_eq!(core::mem::align_of::<DrmModeModeInfo>(), 4);
        assert_eq!(core::mem::size_of::<DrmModeCrtc>(), 104);
        assert_eq!(core::mem::align_of::<DrmModeCrtc>(), 8);
        assert_eq!(core::mem::size_of::<DrmModeGetEncoder>(), 20);
        assert_eq!(core::mem::size_of::<DrmModeGetConnector>(), 80);
        assert_eq!(core::mem::size_of::<DrmModeCreateDumb>(), 32);
        assert_eq!(core::mem::size_of::<DrmModeMapDumb>(), 16);
        assert_eq!(core::mem::size_of::<DrmModeFbCmd2>(), 104);
        assert_eq!(core::mem::size_of::<DrmModeFbDirtyCmd>(), 24);
    }

    #[test]
    fn drm_ioctl_numbers_match_linux_encoding() {
        assert_eq!(drm_mode_getresources_ioctl(), 0xc04064a0);
        assert_eq!(drm_mode_getcrtc_ioctl(), 0xc06864a1);
        assert_eq!(drm_mode_setcrtc_ioctl(), 0xc06864a2);
        assert_eq!(drm_mode_getencoder_ioctl(), 0xc01464a6);
        assert_eq!(drm_mode_getconnector_ioctl(), 0xc05064a7);
        assert_eq!(drm_mode_dirtyfb_ioctl(), 0xc01864b1);
        assert_eq!(drm_mode_create_dumb_ioctl(), 0xc02064b2);
        assert_eq!(drm_mode_map_dumb_ioctl(), 0xc01064b3);
        assert_eq!(drm_mode_addfb2_ioctl(), 0xc06864b8);
    }

    #[test]
    fn drm_xrgb8888_fourcc_matches_linux() {
        assert_eq!(DRM_FORMAT_XRGB8888, fourcc(b'X', b'R', b'2', b'4'));
    }

    const fn fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
        (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
    }

    #[test]
    fn converts_raw_errno_values() {
        assert_eq!(errno(-2), Some(2));
        assert_eq!(errno(-4095), Some(4095));
        assert_eq!(errno(0), None);
        assert_eq!(errno(-4096), None);
    }
}
