#![no_std]
#![no_main]

use core::ffi::c_void;
use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use ochre_forma_shell::{ShellEvent, ShellState};
use ochre_linux_abi::{
    DRM_FORMAT_XRGB8888, DrmModeCardRes, DrmModeCreateDumb, DrmModeCrtc, DrmModeFbCmd2,
    DrmModeFbDirtyCmd, DrmModeGetConnector, DrmModeGetEncoder, DrmModeMapDumb, DrmModeModeInfo,
    LINUX_REBOOT_CMD_POWER_OFF, LINUX_REBOOT_CMD_RESTART, LINUX_REBOOT_MAGIC1, LINUX_REBOOT_MAGIC2,
    SYS_CLOCK_GETTIME, SYS_CLOSE, SYS_EXIT_GROUP, SYS_GETDENTS64, SYS_IOCTL, SYS_MMAP, SYS_OPENAT,
    SYS_PAUSE, SYS_POLL, SYS_READ, SYS_REBOOT, SYS_WRITE, drm_mode_addfb2_ioctl,
    drm_mode_create_dumb_ioctl, drm_mode_dirtyfb_ioctl, drm_mode_getconnector_ioctl,
    drm_mode_getencoder_ioctl, drm_mode_getresources_ioctl, drm_mode_map_dumb_ioctl,
    drm_mode_setcrtc_ioctl, errno, syscall6,
};

mod canvas;
mod shell_view;

const AT_FDCWD: u64 = -100_i64 as u64;
const O_RDONLY: u64 = 0;
const O_RDWR: u64 = 2;
const O_NONBLOCK: u64 = 2048;
const PROT_READ_WRITE: u64 = 3;
const MAP_SHARED: u64 = 1;
const DRM_MODE_CONNECTED: u32 = 1;
const DRM_MODE_TYPE_PREFERRED: u32 = 1 << 3;
const MAX_RESOURCE_IDS: usize = 8;
const MAX_CONNECTOR_MODES: usize = 32;
const MAX_INPUT_FDS: usize = 10;
const POLLIN: i16 = 1;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const BTN_LEFT: u16 = 272;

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
    write_console(b"OchreOS: DRM directory scan complete\n");
    probe_directory(b"/sys/class/input\0", b"OchreOS: input ");
    write_console(b"OchreOS: input directory scan complete\n");
    probe_directory(b"/dev/dri\0", b"OchreOS: DRM node ");
    write_console(b"OchreOS: DRM node scan complete\n");
    let card0_ready = probe_drm_card(b"/dev/dri/card0\0");
    let card1_ready = !card0_ready && probe_drm_card(b"/dev/dri/card1\0");
    if !card0_ready && !card1_ready {
        probe_drm_card(b"/dev/dri/renderD128\0");
    }
    write_console(b"OchreOS: DRM resource probes complete\n");
    if card0_ready || card1_ready {
        write_console(b"OchreOS: DRM KMS resources ready\n");
    } else {
        write_console(b"OchreOS: DRM KMS resources unavailable\n");
    }

    let surface = if card0_ready {
        setup_kms(b"/dev/dri/card0\0")
    } else if card1_ready {
        setup_kms(b"/dev/dri/card1\0")
    } else {
        None
    };
    if surface.is_some() {
        write_console(b"OchreOS: KMS modeset ready\n");
    } else {
        write_console(b"OchreOS: KMS modeset unavailable\n");
    }
    write_console(b"OchreOS: display discovery complete\n");

    if let Some(surface) = surface {
        input_loop(&surface);
    }
    loop {
        unsafe {
            syscall6(SYS_PAUSE, 0, 0, 0, 0, 0, 0);
        }
    }
}

fn probe_directory(path: &'static [u8], prefix: &'static [u8]) {
    write_console(prefix);
    write_console(b"opening\n");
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
                let name = &bytes[name_start..name_end];
                let name_end = name
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(name.len());
                let name = &name[..name_end];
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

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

fn input_loop(surface: &DisplaySurface) -> ! {
    let mut poll_fds = [PollFd {
        fd: 0,
        events: 0,
        revents: 0,
    }; MAX_INPUT_FDS];
    let mut input_fds = [0_i64; MAX_INPUT_FDS];
    let mut count = 0_usize;
    let mut index = 0_u8;
    while index < MAX_INPUT_FDS as u8 {
        let mut path: [u8; 18] = *b"/dev/input/event0\0";
        path[16] = b'0' + index;
        // SAFETY: path is a NUL-terminated static-sized buffer.
        let fd = unsafe {
            syscall6(
                SYS_OPENAT,
                AT_FDCWD,
                path.as_ptr() as u64,
                O_RDONLY | O_NONBLOCK,
                0,
                0,
                0,
            )
        };
        if errno(fd).is_none() {
            input_fds[count] = fd;
            poll_fds[count] = PollFd {
                fd: fd as i32,
                events: POLLIN,
                revents: 0,
            };
            write_console(b"OchreOS: input event node opened ");
            write_decimal(index as u32);
            write_console(b"\n");
            count += 1;
        }
        index += 1;
    }

    let mut shell = ShellState::new();
    let mut uptime = uptime_seconds();
    let mut frame = 0_u64;
    shell.tick(uptime);
    redraw(surface, &mut shell, frame);
    frame += 1;
    write_console(b"OchreOS: forma shell ready ");
    write_decimal(surface.width);
    write_console(b"x");
    write_decimal(surface.height);
    write_console(b"\n");

    write_console(b"OchreOS: input runtime ready fds=");
    write_decimal(count as u32);
    write_console(b"\n");
    loop {
        // Wake periodically so the shell clock can advance and future spring
        // animations can step without a separate timer service.
        // SAFETY: poll_fds is a valid writable array of poll descriptors with
        // count entries; a 250 ms timeout keeps the UI clock responsive.
        let ready = unsafe {
            syscall6(
                SYS_POLL,
                poll_fds.as_mut_ptr() as u64,
                count as u64,
                250,
                0,
                0,
                0,
            )
        };
        if let Some(code) = errno(ready) {
            write_kms_failure(b"poll", code);
            sleep_milliseconds(100);
            continue;
        }
        let mut slot = 0_usize;
        while slot < count {
            if poll_fds[slot].revents & POLLIN != 0 {
                read_input_events(surface, input_fds[slot], &mut shell);
                poll_fds[slot].revents = 0;
            }
            slot += 1;
        }
        uptime = uptime_seconds();
        if shell.tick(uptime) {
            shell.dirty = true;
        }
        if shell.dirty {
            redraw(surface, &mut shell, frame);
            frame += 1;
        }
    }
}

fn redraw(surface: &DisplaySurface, shell: &mut ShellState, frame: u64) {
    // SAFETY: the dumb buffer was mapped with pitch * height bytes and stays
    // valid while the display service owns the DRM descriptor.
    let mut canvas = unsafe {
        canvas::Canvas::new(surface.buffer, surface.pitch, surface.width, surface.height)
    };
    write_console(b"OchreOS: shell draw overlay=");
    write_console(shell.overlay.name().as_bytes());
    write_console(b" app=");
    write_console(shell.app.title().as_bytes());
    write_console(b"\n");
    shell_view::draw(&mut canvas, shell);
    // Re-commit the scanout after every software frame. Legacy SETCRTC is the
    // portable way to guarantee the display backend observes the updated dumb
    // buffer; atomic page flips and damage clips are future optimizations.
    commit_modeset(surface);
    shell.dirty = false;
    write_console(b"OchreOS: shell frame=");
    write_decimal(frame as u32);
    write_console(b"\n");
}

fn read_input_events(surface: &DisplaySurface, fd: i64, shell: &mut ShellState) {
    let mut bytes = MaybeUninit::<[u8; 24 * 16]>::uninit();
    // SAFETY: bytes is writable storage for up to 16 Linux input_event records.
    let result = unsafe {
        syscall6(
            SYS_READ,
            fd as u64,
            bytes.as_mut_ptr() as u64,
            24 * 16,
            0,
            0,
            0,
        )
    };
    if let Some(code) = errno(result) {
        if code != 11 {
            write_kms_failure(b"read input", code);
        }
        return;
    }
    if result <= 0 {
        return;
    }
    let bytes =
        unsafe { core::slice::from_raw_parts(bytes.as_ptr().cast::<u8>(), result as usize) };
    let mut offset = 0_usize;
    while offset + 24 <= bytes.len() {
        let kind = u16::from_ne_bytes([bytes[offset + 16], bytes[offset + 17]]);
        let code = u16::from_ne_bytes([bytes[offset + 18], bytes[offset + 19]]);
        let value = i32::from_ne_bytes([
            bytes[offset + 20],
            bytes[offset + 21],
            bytes[offset + 22],
            bytes[offset + 23],
        ]);
        if kind == EV_KEY {
            if code == BTN_LEFT {
                write_console(b"OchreOS: input pointer button=");
                write_decimal(value as u32);
                write_console(b"\n");
                if value == 1 {
                    let event = shell_view::pointer_click(shell, surface.width, surface.height);
                    log_shell_event(surface, shell, event);
                }
            } else {
                write_console(b"OchreOS: input key code=");
                write_decimal(code as u32);
                write_console(b" value=");
                write_decimal(value as u32);
                write_console(b"\n");
                let event = shell.handle_key(code, value);
                log_shell_event(surface, shell, event);
            }
        } else if kind == EV_REL {
            let was_visible = shell.pointer_visible;
            let (dx, dy) = match code {
                REL_X => (value, 0),
                REL_Y => (0, value),
                _ => (0, 0),
            };
            shell.move_pointer(dx, dy, surface.width, surface.height);
            if !was_visible {
                write_console(b"OchreOS: input pointer online\n");
            }
        }
        offset += 24;
    }
}

fn log_shell_event(surface: &DisplaySurface, shell: &ShellState, event: ShellEvent) {
    match event {
        ShellEvent::App(app) => {
            write_console(b"OchreOS: shell app=");
            write_console(app.title().as_bytes());
            write_console(b"\n");
        }
        ShellEvent::Overlay(overlay) => {
            write_console(b"OchreOS: shell overlay=");
            write_console(overlay.name().as_bytes());
            write_console(b"\n");
        }
        ShellEvent::Command => {
            write_console(b"OchreOS: shell command=");
            write_console(shell.last_command.as_str().as_bytes());
            write_console(b"\n");
        }
        ShellEvent::PowerOff => {
            write_console(b"OchreOS: shell power off requested\n");
            let _ = surface;
            reboot(LINUX_REBOOT_CMD_POWER_OFF, b"power off");
        }
        ShellEvent::Restart => {
            write_console(b"OchreOS: shell restart requested\n");
            let _ = surface;
            reboot(LINUX_REBOOT_CMD_RESTART, b"restart");
        }
        ShellEvent::None | ShellEvent::Redraw => {}
    }
}

fn reboot(command: u64, label: &[u8]) {
    // SAFETY: the reboot syscall takes scalar flags only; the service runs as
    // root in the initramfs, so the kernel either reboots or returns an errno.
    let result = unsafe {
        syscall6(
            SYS_REBOOT,
            LINUX_REBOOT_MAGIC1,
            LINUX_REBOOT_MAGIC2,
            command,
            0,
            0,
            0,
        )
    };
    if let Some(code) = errno(result) {
        write_kms_failure(label, code);
    }
}

fn uptime_seconds() -> u64 {
    #[repr(C)]
    struct KernelTimespec {
        seconds: i64,
        nanoseconds: i64,
    }
    let mut now = KernelTimespec {
        seconds: 0,
        nanoseconds: 0,
    };
    // CLOCK_MONOTONIC is 1 on Linux.
    // SAFETY: now is a writable timespec valid for the duration of the call.
    let result = unsafe {
        syscall6(
            SYS_CLOCK_GETTIME,
            1,
            (&mut now as *mut KernelTimespec) as u64,
            0,
            0,
            0,
            0,
        )
    };
    if errno(result).is_some() || now.seconds < 0 {
        0
    } else {
        now.seconds as u64
    }
}

fn sleep_milliseconds(milliseconds: u64) {
    #[repr(C)]
    struct KernelTimespec {
        seconds: i64,
        nanoseconds: i64,
    }
    let delay = KernelTimespec {
        seconds: (milliseconds / 1000) as i64,
        nanoseconds: ((milliseconds % 1000) * 1_000_000) as i64,
    };
    // SAFETY: delay is a valid Linux timespec for the duration of the call.
    unsafe {
        syscall6(
            ochre_linux_abi::SYS_NANOSLEEP,
            (&delay as *const KernelTimespec) as u64,
            0,
            0,
            0,
            0,
            0,
        );
    }
}

fn setup_kms(path: &'static [u8]) -> Option<DisplaySurface> {
    write_console(b"OchreOS: KMS opening card\n");
    // SAFETY: path is NUL-terminated static storage. O_RDWR is required for
    // modeset ioctls; the descriptor stays open for the lifetime of the mode.
    let fd = unsafe { syscall6(SYS_OPENAT, AT_FDCWD, path.as_ptr() as u64, O_RDWR, 0, 0, 0) };
    if let Some(code) = errno(fd) {
        write_kms_failure(b"open", code);
        return None;
    }

    let mut resources = DrmModeCardRes::default();
    if !drm_ioctl(
        fd,
        drm_mode_getresources_ioctl(),
        (&mut resources as *mut DrmModeCardRes).cast(),
        b"GETRESOURCES count",
    ) {
        return None;
    }
    if resources.count_crtcs == 0
        || resources.count_connectors == 0
        || resources.count_encoders == 0
    {
        write_console(b"OchreOS: KMS has no display resources\n");
        return None;
    }
    if resources.count_crtcs as usize > MAX_RESOURCE_IDS
        || resources.count_connectors as usize > MAX_RESOURCE_IDS
        || resources.count_encoders as usize > MAX_RESOURCE_IDS
    {
        write_console(b"OchreOS: KMS resource count exceeds local capacity\n");
        return None;
    }

    let mut crtc_ids = [0_u32; MAX_RESOURCE_IDS];
    let mut connector_ids = [0_u32; MAX_RESOURCE_IDS];
    let mut encoder_ids = [0_u32; MAX_RESOURCE_IDS];
    resources.count_fbs = 0;
    resources.count_crtcs = MAX_RESOURCE_IDS as u32;
    resources.crtc_id_ptr = crtc_ids.as_mut_ptr() as u64;
    resources.count_connectors = MAX_RESOURCE_IDS as u32;
    resources.connector_id_ptr = connector_ids.as_mut_ptr() as u64;
    resources.count_encoders = MAX_RESOURCE_IDS as u32;
    resources.encoder_id_ptr = encoder_ids.as_mut_ptr() as u64;
    if !drm_ioctl(
        fd,
        drm_mode_getresources_ioctl(),
        (&mut resources as *mut DrmModeCardRes).cast(),
        b"GETRESOURCES ids",
    ) {
        return None;
    }

    let mut selected_connector = DrmModeGetConnector::default();
    let mut connector_found = false;
    let mut connector_index = 0_usize;
    while connector_index < resources.count_connectors as usize {
        let mut candidate = DrmModeGetConnector {
            connector_id: connector_ids[connector_index],
            ..Default::default()
        };
        if drm_ioctl(
            fd,
            drm_mode_getconnector_ioctl(),
            (&mut candidate as *mut DrmModeGetConnector).cast(),
            b"GETCONNECTOR probe",
        ) {
            write_console(b"OchreOS: KMS connector id=");
            write_decimal(candidate.connector_id);
            write_console(b" status=");
            write_decimal(candidate.connection);
            write_console(b"\n");
            if candidate.connection == DRM_MODE_CONNECTED {
                selected_connector = candidate;
                connector_found = true;
                break;
            }
        }
        connector_index += 1;
    }
    if !connector_found {
        write_console(b"OchreOS: KMS no connected connector\n");
        return None;
    }

    let mut modes = [DrmModeModeInfo::default(); MAX_CONNECTOR_MODES];
    let mut connector_encoders = [0_u32; MAX_RESOURCE_IDS];
    selected_connector.modes_ptr = modes.as_mut_ptr() as u64;
    selected_connector.count_modes = MAX_CONNECTOR_MODES as u32;
    selected_connector.encoders_ptr = connector_encoders.as_mut_ptr() as u64;
    selected_connector.count_encoders = MAX_RESOURCE_IDS as u32;
    selected_connector.count_props = 0;
    selected_connector.props_ptr = 0;
    selected_connector.prop_values_ptr = 0;
    if !drm_ioctl(
        fd,
        drm_mode_getconnector_ioctl(),
        (&mut selected_connector as *mut DrmModeGetConnector).cast(),
        b"GETCONNECTOR modes",
    ) {
        return None;
    }
    if selected_connector.count_modes == 0
        || selected_connector.count_modes as usize > MAX_CONNECTOR_MODES
    {
        write_console(b"OchreOS: KMS no usable connector modes\n");
        return None;
    }

    let mut mode_index = 0_usize;
    let mut mode = modes[0];
    while mode_index < selected_connector.count_modes as usize {
        if modes[mode_index].kind & DRM_MODE_TYPE_PREFERRED != 0 {
            mode = modes[mode_index];
            break;
        }
        mode_index += 1;
    }
    if mode.hdisplay == 0 || mode.vdisplay == 0 {
        write_console(b"OchreOS: KMS selected mode is empty\n");
        return None;
    }
    write_console(b"OchreOS: KMS mode ");
    write_decimal(mode.hdisplay as u32);
    write_console(b"x");
    write_decimal(mode.vdisplay as u32);
    write_console(b" refresh=");
    write_decimal(mode.vrefresh);
    write_console(b"\n");

    let mut encoder_id = selected_connector.encoder_id;
    if encoder_id == 0 && selected_connector.count_encoders != 0 {
        encoder_id = connector_encoders[0];
    }
    if encoder_id == 0 {
        write_console(b"OchreOS: KMS connector has no encoder\n");
        return None;
    }
    let mut encoder = DrmModeGetEncoder {
        encoder_id,
        ..Default::default()
    };
    if !drm_ioctl(
        fd,
        drm_mode_getencoder_ioctl(),
        (&mut encoder as *mut DrmModeGetEncoder).cast(),
        b"GETENCODER",
    ) {
        return None;
    }

    let mut crtc_id = encoder.crtc_id;
    if crtc_id == 0 {
        let mut bit = 0_usize;
        while bit < resources.count_crtcs as usize {
            if encoder.possible_crtcs & (1 << bit) != 0 {
                crtc_id = crtc_ids[bit];
                break;
            }
            bit += 1;
        }
    }
    if crtc_id == 0 {
        crtc_id = crtc_ids[0];
    }
    write_console(b"OchreOS: KMS crtc=");
    write_decimal(crtc_id);
    write_console(b" encoder=");
    write_decimal(encoder_id);
    write_console(b"\n");

    let mut dumb = DrmModeCreateDumb {
        width: mode.hdisplay as u32,
        height: mode.vdisplay as u32,
        bpp: 32,
        ..Default::default()
    };
    if !drm_ioctl(
        fd,
        drm_mode_create_dumb_ioctl(),
        (&mut dumb as *mut DrmModeCreateDumb).cast(),
        b"CREATE_DUMB",
    ) {
        return None;
    }
    if dumb.size == 0 || dumb.pitch == 0 {
        write_console(b"OchreOS: KMS dumb buffer is empty\n");
        return None;
    }

    let mut mapping = DrmModeMapDumb {
        handle: dumb.handle,
        ..Default::default()
    };
    if !drm_ioctl(
        fd,
        drm_mode_map_dumb_ioctl(),
        (&mut mapping as *mut DrmModeMapDumb).cast(),
        b"MAP_DUMB",
    ) {
        return None;
    }
    // SAFETY: the DRM dumb-buffer offset and kernel-reported size describe a
    // valid shared mapping. The mapping remains live because fd stays open.
    let mapped = unsafe {
        syscall6(
            SYS_MMAP,
            0,
            dumb.size,
            PROT_READ_WRITE,
            MAP_SHARED,
            fd as u64,
            mapping.offset,
        )
    };
    if let Some(code) = errno(mapped) {
        write_kms_failure(b"mmap", code);
        return None;
    }
    let buffer = mapped as *mut u8;

    let mut framebuffer = DrmModeFbCmd2 {
        width: dumb.width,
        height: dumb.height,
        pixel_format: DRM_FORMAT_XRGB8888,
        ..Default::default()
    };
    framebuffer.handles[0] = dumb.handle;
    framebuffer.pitches[0] = dumb.pitch;
    if !drm_ioctl(
        fd,
        drm_mode_addfb2_ioctl(),
        (&mut framebuffer as *mut DrmModeFbCmd2).cast(),
        b"ADDFB2",
    ) {
        return None;
    }

    let mut crtc = DrmModeCrtc {
        crtc_id,
        fb_id: framebuffer.fb_id,
        mode_valid: 1,
        mode,
        count_connectors: 1,
        set_connectors_ptr: (&selected_connector.connector_id as *const u32) as u64,
        ..Default::default()
    };
    if !drm_ioctl(
        fd,
        drm_mode_setcrtc_ioctl(),
        (&mut crtc as *mut DrmModeCrtc).cast(),
        b"SETCRTC",
    ) {
        return None;
    }

    dirty_framebuffer(fd, framebuffer.fb_id);
    let surface = DisplaySurface {
        fd,
        buffer,
        pitch: dumb.pitch,
        width: dumb.width,
        height: dumb.height,
        framebuffer_id: framebuffer.fb_id,
        crtc_id,
        connector_id: selected_connector.connector_id,
        mode,
    };
    write_console(b"OchreOS: KMS modeset complete ");
    write_decimal(dumb.width);
    write_console(b"x");
    write_decimal(dumb.height);
    write_console(b" pitch=");
    write_decimal(dumb.pitch);
    write_console(b"\n");
    Some(surface)
}

struct DisplaySurface {
    fd: i64,
    buffer: *mut u8,
    pitch: u32,
    width: u32,
    height: u32,
    framebuffer_id: u32,
    crtc_id: u32,
    connector_id: u32,
    mode: DrmModeModeInfo,
}

fn commit_modeset(surface: &DisplaySurface) {
    let mut crtc = DrmModeCrtc {
        crtc_id: surface.crtc_id,
        fb_id: surface.framebuffer_id,
        mode_valid: 1,
        mode: surface.mode,
        count_connectors: 1,
        set_connectors_ptr: (&surface.connector_id as *const u32) as u64,
        ..Default::default()
    };
    let _ = drm_ioctl(
        surface.fd,
        drm_mode_setcrtc_ioctl(),
        (&mut crtc as *mut DrmModeCrtc).cast(),
        b"SETCRTC",
    );
}

fn dirty_framebuffer(fd: i64, framebuffer_id: u32) {
    let mut dirty = DrmModeFbDirtyCmd {
        fb_id: framebuffer_id,
        ..Default::default()
    };
    // The dirty request is advisory; a failure must not stop the display
    // service, but it is logged so missing updates are diagnosable.
    let _ = drm_ioctl(
        fd,
        drm_mode_dirtyfb_ioctl(),
        (&mut dirty as *mut DrmModeFbDirtyCmd).cast(),
        b"DIRTYFB",
    );
}

fn drm_ioctl(fd: i64, request: u64, argument: *mut c_void, step: &[u8]) -> bool {
    // SAFETY: fd is an open DRM descriptor, request is a fixed UAPI ioctl
    // number, and argument points to the matching request structure for the
    // duration of the call.
    let result = unsafe { syscall6(SYS_IOCTL, fd as u64, request, argument as u64, 0, 0, 0) };
    if let Some(code) = errno(result) {
        write_kms_failure(step, code);
        return false;
    }
    true
}

fn write_kms_failure(step: &[u8], code: i32) {
    write_console(b"OchreOS: KMS ");
    write_console(step);
    write_console(b" failed errno=");
    write_decimal(code as u32);
    write_console(b"\n");
}

fn probe_drm_card(path: &'static [u8]) -> bool {
    write_console(b"OchreOS: DRM card try\n");
    // SAFETY: path is NUL-terminated static storage and openat only opens the
    // DRM node with read-only access.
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
        return false;
    }

    write_console(b"OchreOS: DRM node opened\n");
    let mut resources = DrmModeCardRes::default();
    // SAFETY: resources is writable storage of the exact Linux UAPI size and
    // remains valid for the duration of the DRM_IOCTL_MODE_GETRESOURCES call.
    let result = unsafe {
        syscall6(
            SYS_IOCTL,
            fd as u64,
            drm_mode_getresources_ioctl(),
            (&mut resources as *mut DrmModeCardRes) as u64,
            0,
            0,
            0,
        )
    };
    if errno(result).is_some() {
        write_console(b"OchreOS: DRM GETRESOURCES failed\n");
        // SAFETY: fd was opened successfully above and has not been closed.
        unsafe {
            syscall6(SYS_CLOSE, fd as u64, 0, 0, 0, 0, 0);
        }
        return false;
    }

    write_console(b"OchreOS: DRM GETRESOURCES crtcs=");
    write_decimal(resources.count_crtcs);
    write_console(b" connectors=");
    write_decimal(resources.count_connectors);
    write_console(b" encoders=");
    write_decimal(resources.count_encoders);
    write_console(b" size=");
    write_decimal(resources.min_width);
    write_console(b"x");
    write_decimal(resources.min_height);
    write_console(b"..");
    write_decimal(resources.max_width);
    write_console(b"x");
    write_decimal(resources.max_height);
    write_console(b"\n");

    // SAFETY: fd was opened successfully above and is closed exactly once.
    unsafe {
        syscall6(SYS_CLOSE, fd as u64, 0, 0, 0, 0, 0);
    }
    true
}

fn write_decimal(value: u32) {
    if value == 0 {
        write_console(b"0");
        return;
    }
    write_decimal_inner(value);
}

fn write_decimal_inner(value: u32) {
    if value == 0 {
        return;
    }
    write_decimal_inner(value / 10);
    let digit = [b'0' + (value % 10) as u8];
    write_console(&digit);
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

// `-nostdlib` links do not provide the compiler's memory intrinsics. These
// conservative byte-at-a-time implementations keep initialization and copies
// available without pulling in a C library; volatile accesses prevent the
// compiler from recognizing and recursing into the same intrinsic.
/// # Safety
///
/// `destination` must be valid for writes of `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memset(destination: *mut c_void, value: i32, count: usize) -> *mut c_void {
    let destination = destination.cast::<u8>();
    let mut index = 0;
    while index < count {
        unsafe {
            core::ptr::write_volatile(destination.add(index), value as u8);
        }
        index += 1;
    }
    destination.cast()
}

/// # Safety
///
/// `destination` must be valid for writes and `source` for reads of `count`
/// bytes; the regions must not overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcpy(
    destination: *mut c_void,
    source: *const c_void,
    count: usize,
) -> *mut c_void {
    let destination = destination.cast::<u8>();
    let source = source.cast::<u8>();
    let mut index = 0;
    while index < count {
        unsafe {
            core::ptr::write_volatile(
                destination.add(index),
                core::ptr::read_volatile(source.add(index)),
            );
        }
        index += 1;
    }
    destination.cast()
}

/// # Safety
///
/// `destination` must be valid for writes and `source` for reads of `count`
/// bytes; the regions may overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memmove(
    destination: *mut c_void,
    source: *const c_void,
    count: usize,
) -> *mut c_void {
    if (destination as usize) < (source as usize) {
        unsafe { memcpy(destination, source, count) }
    } else {
        let destination = destination.cast::<u8>();
        let source = source.cast::<u8>();
        let mut index = count;
        while index > 0 {
            index -= 1;
            unsafe {
                core::ptr::write_volatile(
                    destination.add(index),
                    core::ptr::read_volatile(source.add(index)),
                );
            }
        }
        destination.cast()
    }
}

/// # Safety
///
/// `left` and `right` must be valid for reads of `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, count: usize) -> i32 {
    let left = left.cast::<u8>();
    let right = right.cast::<u8>();
    let mut index = 0;
    while index < count {
        let left_byte = unsafe { core::ptr::read_volatile(left.add(index)) };
        let right_byte = unsafe { core::ptr::read_volatile(right.add(index)) };
        if left_byte != right_byte {
            return left_byte as i32 - right_byte as i32;
        }
        index += 1;
    }
    0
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
