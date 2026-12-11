# Display and input foundation

## Status

Verified in QEMU on 2026-12-11 with Linux 7.3.8, QEMU 10.x, and the static
`ochre-display-runtime` binary.

The display service now:

1. Enumerates `/sys/class/drm`, `/sys/class/input`, and `/dev/dri`.
2. Opens the first available DRM card node and issues `DRM_IOCTL_MODE_GETRESOURCES`.
3. Queries the connected connector, preferred mode, encoder, and CRTC.
4. Creates and maps a dumb buffer, registers an XRGB8888 framebuffer, and calls
   `DRM_IOCTL_MODE_SETCRTC`.
5. Draws a deterministic Material-style diagnostic scene with the Rust software
   renderer and flushes it with `DRM_IOCTL_MODE_DIRTYFB`.
6. Opens every available `/dev/input/event*` node and reads Linux `input_event`
   records. Key events update a visible indicator bar on the scanned-out surface.

Observed QEMU result: a 1280x800 modeset with one CRTC, one connector, and one
encoder. Injected `a` and Enter keys produced key codes 30 and 28, and a QEMU
screendump captured the expected palette.

This is a display/input foundation, not a compositor, Wayland server, or Forma
shell yet.

## Build and package

From the repository root:

```text
cargo build -p ochre-display-runtime
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
```

The runtime must remain a static x86_64 executable. Verify:

```text
file target/debug/ochre-display-runtime
readelf -d target/debug/ochre-display-runtime
```

Expected `readelf` output: `There is no dynamic section in this file.` The
runtime is `no_std` and does not link libc. It supplies its own `memset`,
`memcpy`, `memmove`, and `memcmp` implementations because the static
`-nostdlib` link does not otherwise provide them.

The kernel must include `CONFIG_DRM_VIRTIO_GPU=y`, `CONFIG_DRM_FBDEV_EMULATION=y`,
`CONFIG_DRM_I915=y`, `CONFIG_DRM_XE=y`, and `CONFIG_DRM_SIMPLEDRM=y`. The
checked-in fragment provides these; rebuild the kernel after changing it:

```text
cargo run -p ochre-build -- kernel-config
cargo run -p ochre-build -- kernel-build
```

## Serial smoke test

```text
cargo run -p ochre-build -- qemu-smoke
```

The host CLI boots QEMU with Q35, 2 GiB RAM, two CPUs, a virtio GPU, a serial
console, and the initramfs. Because the display has no physical monitor in the
smoke path, QEMU still creates the virtio display device and the kernel exposes
`/dev/dri/card0`.

Expected markers:

```text
OchreOS: starting service display
OchreOS: display runtime starting
OchreOS: DRM GETRESOURCES crtcs=1 connectors=1 encoders=1 size=32x32..8192x8192
OchreOS: KMS connector id=41 status=1
OchreOS: KMS mode 1280x800 refresh=75
OchreOS: KMS modeset complete 1280x800 pitch=5120
OchreOS: KMS modeset ready
OchreOS: display discovery complete
OchreOS: input runtime ready fds=3
```

The object IDs and mode are device-dependent. The important checks are a
connected connector, a non-zero mode, a successful `SETCRTC`, and a non-zero
pitch. The smoke validator waits for both the probe service and display
discovery markers before stopping QEMU.

## Input and visual verification

```text
cargo run -p ochre-build -- qemu-input-smoke
```

This test starts QEMU with a monitor socket, waits for the input runtime, injects
`a` and Enter through the QEMU monitor, verifies that evdev key records were
read, and requests a screendump.

Expected additional markers:

```text
OchreOS: input event node opened 0
OchreOS: input runtime ready fds=3
OchreOS: input key code=30 value=1
OchreOS: input key code=30 value=0
OchreOS: input key code=28 value=1
OchreOS: input key code=28 value=0
```

Generated artifacts:

- `out/qemu-input-smoke-serial.log`: full serial capture.
- `out/forma-screenshot.ppm`: 1280x800 P6 screendump from the virtio scanout.

The captured frame contains these exact colors, which confirms the test scene
was rendered into the scanned-out framebuffer:

- `#18120e` background
- `#2a211b` card surface
- `#d08a4a` accent and key indicator
- `#f2c18c`, `#759a6a`, `#6b8fa8` component samples

For an interactive window on a host with a working QEMU display backend:

```text
OCHRE_QEMU_DISPLAY=gtk cargo run -p ochre-build -- qemu
```

`OCHRE_QEMU_DISPLAY` is passed directly to QEMU's `-display` option. Use `none`
for headless serial runs, or a supported backend such as `gtk`, `sdl`, or
`vnc=:0`. The serial console remains attached to the terminal.

## Fallback behavior

If no card node is available, or if `GETRESOURCES`/`SETCRTC` fails, the runtime
still prints `OchreOS: display discovery complete` and
`OchreOS: KMS modeset unavailable`, then remains alive for supervision. Every
KMS failure includes the failing step and Linux errno, for example:

```text
OchreOS: KMS SETCRTC failed errno=13
```

This makes missing devices and permission/master failures diagnosable without
preventing the rest of the service table from starting.

## Troubleshooting

- **No `/dev/dri` directory**: confirm the QEMU command includes
  `-device virtio-gpu-pci` and the kernel config includes the virtio GPU
  driver. Rebuild the kernel if the config changed.
- **`DRM GETRESOURCES failed`**: check that the node is a KMS card node
  (`card0`, not a render node) and that the process is running as PID 1/root.
- **`SETCRTC failed errno=13`**: `SETCRTC` requires DRM master. Close other
  userspace DRM clients before starting the display service.
- **No key events**: the input test uses QEMU's monitor `sendkey`. Confirm the
  monitor socket exists and that the kernel created evdev nodes. The display
  service opens `event0` through `event9`; devices outside that range are not
  read yet.
- **Static link errors about `memset`/`memcpy`**: keep the runtime's explicit
  memory intrinsics. Adding libc would violate the runtime boundary.

## Hardware scope and limitations

- **Verified:** QEMU `virtio-gpu-pci` KMS modesetting and PS/2 keyboard input.
- **Built into the kernel, not yet verified:** Intel i915 and Xe display
  drivers. The host probe recognizes i915 hardware, but no bare-metal modeset
  test has run.
- **Not implemented:** GPU acceleration, cursor planes, atomic modesetting,
  page flipping, multi-monitor selection, compositor surfaces, Wayland
  protocol, pointer motion rendering, and Forma shell.

Rendering is software-only and writes XRGB8888 pixels into a dumb buffer. This
is intentional: acceleration on Intel UHD would currently require non-Rust
Mesa userspace drivers, which is a separate policy gate. Do not label this
milestone as accelerated graphics.
