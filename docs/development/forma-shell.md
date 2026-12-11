# Forma shell and compositor prototype

## Status

Verified in QEMU on 2026-12-11 with Linux 7.3.8, a 1280x800 virtio-gpu
scanout, and PS/2 keyboard/mouse input.

The display service now runs a Forma desktop shell instead of the earlier
diagnostic test scene. It has:

1. A Forma theme crate (`ochre-forma`) with HCT color, tonal palettes,
   normalized M3 Expressive shapes, spring motion, and a built-in bitmap font.
2. A host-testable shell state crate (`ochre-forma-shell`) with app, focus,
   overlay, terminal, file-browser, notification, and power state.
3. A software compositor in `ochre-display-runtime` that draws compositor-owned
   surfaces into the DRM dumb buffer: wallpaper, status bar, app window, dock,
   launcher, quick settings, notifications, lock screen, power menu, and pointer.
4. Keyboard navigation and a relative pointer cursor. Clicks are translated
   into the same state-machine actions as keyboard navigation.
5. An end-to-end QEMU test that drives the shell through every overlay and
   captures a PPM screendump of each state.

This is a single-process compositor prototype. External Wayland-style clients,
IPC surface submission, and GPU acceleration are not implemented yet.

## Architecture

| Crate | Role |
| --- | --- |
| `crates/forma` | `no_std` Forma foundations: HCT/CAM16 color, tonal palettes, 36 shapes, spring physics, 5x7 glyphs. Host tests cover reference colors, contrast, shape outlines, and spring stability. |
| `crates/forma-shell` | `no_std` shell state machine. Fixed-size buffers only; no allocator. Unit tests drive launcher, terminal, files, settings, notifications, lock, power, and pointer clamping. |
| `crates/display-runtime` | Linux service: DRM/KMS modeset, evdev polling, software canvas, Forma view, and compositor-owned surfaces. |
| `crates/linux-abi` | Raw syscall/UAPI definitions, including DRM, evdev, `clock_gettime`, and `reboot`. |

The shell view draws directly into the mapped XRGB8888 dumb buffer, then calls
`DRM_IOCTL_MODE_DIRTYFB`. There is no X11, Wayland, GTK, Qt, Mesa, or external
desktop service in the runtime.

## Build and test

From the repository root:

```text
cargo test --workspace
cargo build -p ochre-display-runtime
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
```

The runtime remains a static, `no_std` executable. Verify with:

```text
file target/debug/ochre-display-runtime
readelf -d target/debug/ochre-display-runtime
```

Expected: `statically linked` and `There is no dynamic section in this file.`

### Boot smoke

```text
cargo run -p ochre-build -- qemu-smoke
```

Expected markers:

```text
OchreOS: KMS modeset complete 1280x800 pitch=5120
OchreOS: KMS modeset ready
OchreOS: forma shell ready 1280x800
OchreOS: input runtime ready fds=3
```

### Shell navigation and screenshot smoke

```text
cargo run -p ochre-build -- qemu-input-smoke
```

This test injects keys through the QEMU monitor and moves the pointer with
`mouse_move`/`mouse_button`. It validates these serial markers:

```text
OchreOS: shell overlay=launcher
OchreOS: shell app=Terminal
OchreOS: shell command=help
OchreOS: shell overlay=quick-settings
OchreOS: shell overlay=notifications
OchreOS: shell overlay=lock
OchreOS: shell overlay=power
OchreOS: shell app=Home
OchreOS: input pointer online
OchreOS: shell app=Files
```

It also writes eight screendumps into `out/`:

- `forma-home.ppm`: Home app with the welcome cards and dock.
- `forma-screenshot.ppm`: Terminal after running `help`.
- `forma-launcher.ppm`: Launcher overlay.
- `forma-quick-settings.ppm`: Quick settings surface.
- `forma-notifications.ppm`: Notification stack.
- `forma-lock.ppm`: Lock screen.
- `forma-power.ppm`: Power menu.
- `forma-pointer.ppm`: Files app opened by clicking the dock with the pointer.

### Power flow smoke

```text
cargo run -p ochre-build -- qemu-power-smoke
```

The test opens the power menu, selects **Power off**, and confirms that QEMU
exits. The serial log contains `OchreOS: shell power off requested` and the
kernel power-down messages. This validates the Rust shell's power path without
a shell script or external init system.

## Controls

| Input | Action |
| --- | --- |
| `F1` | Toggle the app launcher. |
| `F2` | Toggle quick settings. |
| `F3` | Toggle notifications. |
| `F4` | Lock the session. |
| `F5` | Toggle the power menu. |
| `Esc` | Close an overlay, or return to Home from an app. |
| `Tab` | Move focus between the app window and dock. |
| Arrow keys | Select Home cards, dock items, launcher tiles, files, settings rows, notifications, or power options. |
| `Enter` | Open the selection, toggle a setting, dismiss a notification, unlock, or confirm power. |
| Printable keys | Type in the terminal; `Backspace` edits; `Enter` runs the command. |
| Pointer motion | Relative mouse movement moves the Forma cursor. |
| Pointer click | Status bar opens quick settings; dock opens apps; cards, rows, tiles, notifications, and power options use the same actions as keyboard navigation. |

In the terminal, `help`, `about`, `uname`, `date`, `clear`, `echo <text>`,
`theme`, `files`, `lock`, `poweroff`, and `reboot` are implemented shell
built-ins. They are not executed through a process API yet.

## Typography and icons

The shell uses a project-authored 5x7 bitmap glyph set in `crates/forma/src/font.rs`.
Uppercase and lowercase map to the same glyphs. No third-party font files are
bundled; this keeps the static runtime license-auditable. Material Symbols and
variable-font axis integration remain future work and are tracked in the
milestone plan rather than claimed as complete.

Small icons (terminal, files, settings, home, Wi-Fi, battery, lock, power,
restart, close) are drawn procedurally with the same canvas primitives. They
are not a Material Symbols font integration.

## Limitations

- **Compositor scope:** surfaces are compositor-owned; there is no client IPC,
  Wayland protocol, buffer sharing, or per-app process isolation.
- **Apps:** Terminal, Files, and Settings are built into the shell. Terminal
  commands are built-ins, Files shows static demo entries, and Settings changes
  shell state only.
- **Animation:** spring physics and shape morph primitives are tested in
  `ochre-forma`, but shell surface transitions are currently immediate. Spring
  integration with animation interruption is not wired into the compositor yet.
- **Text:** the bitmap font is compact and uppercase-oriented. There is no
  variable-font axis rendering or Material Symbols font yet.
- **Accessibility:** focus is visible and deterministic, but there is no
  accessibility tree, screen reader, or high-contrast mode yet.
- **Clock:** the status bar uses boot-relative monotonic time starting at
  09:41, not a wall-clock RTC source.
- **Brightness:** the Settings slider changes UI state only; it does not program
  a backlight.
- **Pointer:** relative evdev motion is supported; absolute touch/tablet axes,
  pointer acceleration, and hover states are not.
- **Display:** one connected connector and one CRTC are selected; hotplug,
  multi-monitor, cursor planes, page flipping, and atomic modesetting are not
  implemented.
- **GPU:** rendering is software-only. Intel i915/Xe support remains a kernel
  configuration and future hardware gate; it is not accelerated graphics.

## Next steps

1. Add a Rust client surface protocol and a second process that submits a
   surface, then route focus and input between clients.
2. Connect terminal and file-manager app data to real Rust services instead of
   built-in demo state.
3. Wire spring-driven panel/window transitions with interruption handling.
4. Add an accessibility tree/focus API and variable-font/Material Symbols
   rendering.
5. Re-run the shell smoke on Intel UHD hardware once a bare-metal image path
   exists.
