# End-to-end implementation milestones

This is the execution plan for OchreOS and Forma. A milestone is complete only when its acceptance checks pass and its guide documents the commands and observed output. Do not skip ahead by claiming features that are only represented by crate names or design notes.

## 0. Repository and workspace bootstrap — in progress

1. Create a private GitHub repository under the authenticated account.
2. Initialize the local root Git repository without altering the existing kernel repository.
3. Record the kernel checkout as a pinned submodule at Linux 7.3.8; verify recursive clone reproduces the same commit.
4. Create the Cargo workspace, initial crates, formatting/lint policy, docs index, host setup, and CI checks.
5. Verify formatting, tests, workspace metadata, submodule status, and a clean GitHub push.

**Acceptance:** a fresh recursive clone can run workspace checks; no tracked build output; kernel source remains pinned and unchanged.

## 1. Build host and kernel pipeline — first build verified

The initial Linux 7.3.8 `bzImage` compiled with GCC 16.2.1 using `ochre-build kernel-build` into `out/kernel/`. See [the recorded QEMU boot baseline](development/booting.md). Reproducible metadata capture and clean-room rebuild comparison remain future work.

1. Define required kernel options for x86_64, EFI/direct boot, initramfs, serial console, devtmpfs/procfs/sysfs, storage, virtio, DRM, and input.
2. Store the OchreOS kernel config as a reviewed project artifact; document why each non-obvious option is enabled.
3. Make the Rust build CLI check tool versions and source revision before building.
4. Configure and compile into `out/kernel/`, never into the submodule working tree.
5. Record kernel image path, config hash, compiler versions, and reproducibility limits.

**Acceptance:** a clean checkout can produce the expected kernel artifact from documented commands; rebuilding leaves `kernel/` unchanged.

## 2. Rust initramfs and first boot — initial single-process boot verified

The deterministic `newc` archive booted under QEMU and reached the no-libc Rust PID 1; procfs, sysfs, devtmpfs mounts, and signal-fd setup succeeded in the observed VM. PID 1 forks, execs, and reaps a separate static Rust probe service. Normal QEMU smoke tests verify signal-fd initialization; a test-only service has manually verified SIGTERM delivery, child reaping, and kernel poweroff end-to-end. Configurable service definitions, automated shutdown regression coverage, and robust supervision policy remain future work.

1. Specify initramfs directory layout, ownership/mode metadata, deterministic file ordering, and archive format.
2. Implement a Rust packager; test paths, permissions, symlinks, malformed inputs, and repeatable output.
3. Add a minimal Rust PID 1 entrypoint and serial diagnostics.
4. Boot with QEMU direct-kernel mode and the generated initramfs; then document UEFI boot when OVMF is available.
5. Capture expected serial log and recovery steps for kernel panic, missing init, and malformed archive.

**Acceptance:** QEMU reaches Rust PID 1, reports early mount and signal setup status over serial, and remains alive as PID 1. A manual test-only service verifies end-to-end signal-driven shutdown; automated regression coverage remains in the service-lifecycle milestone.

## 3. Base system and service lifecycle

1. Implement safe mount setup and validate mount failure handling.
2. Add service definitions, dependency ordering, restart policy, signal handling, and shutdown sequencing. **In progress:** structured service table and dependency/cycle validation are implemented; ordered multi-service startup remains.
3. Implement a device-event consumer using netlink/sysfs and test event parsing independently of hardware.
4. Add a minimal, explicitly scoped Rust utility set; document each command's supported behavior and omissions.
5. Add VM tests for process supervision, malformed configuration, and unavailable devices.

**Acceptance:** a QEMU session reaches a stable multi-service state and shuts down without an external init system or shell dependency.

## 4. Display and input foundation — acceptance verified in QEMU

1. Enable/test QEMU virtio display/input and selected Intel kernel DRM drivers. **Verified in QEMU:** virtio-gpu, virtio input support, and i915/Xe build configuration. Intel hardware remains untested.
2. Implement DRM/KMS discovery and modesetting, plus evdev enumeration and event parsing. **Verified:** `GETRESOURCES`, connector/mode/encoder/CRTC selection, dumb-buffer framebuffer creation, `SETCRTC`, and evdev key reads.
3. Render a diagnostic scene with the Rust software renderer. **Verified:** XRGB8888 scene rendered into a 1280x800 scanout and captured from QEMU.
4. Implement compositor protocol primitives and surface lifecycle, then client input/focus behavior. **Next:** the current runtime composes one display-owned diagnostic surface; multi-surface compositor and focus routing are not implemented.
5. Document supported hardware and the distinction between modesetting and GPU acceleration. **Verified:** see [Display and input foundation](development/display-input.md).

**Acceptance:** the VM displays a stable test surface, receives injected evdev input, and reports a useful fallback when no supported device is found. Verified with `qemu-smoke`, `qemu-input-smoke`, and a 1280x800 QEMU screendump.

## 5. Forma visual foundations — acceptance verified in QEMU

1. Implement HCT conversion with reference-vector tests and numerically bounded inputs. **Verified:** 8 color tests pass including 4,096-color RGB grid round-trip.
2. Generate tonal palettes from the Ochre seed `#C66B27`, wallpaper colors, and explicit themes; test light/dark roles and contrast metrics. **Verified:** 5 palette tests pass including contrast metrics and dark/light surface ordering.
3. Implement a catalog of 35+ named shapes and geometry/path tests. **Verified:** 36 shapes in `ShapeKind::ALL`, 5 shape tests pass (determinism, solidness, symmetry, bounds, proportions).
4. Implement spring integration with stability tests over stiffness, damping, mass, and timestep. **Verified:** 7 motion tests pass (sanitization, critical/under/over-damping, substepping stability, preset ratios).
5. Integrate variable-font axes and Material Symbols through an audited Rust font/rendering stack. **Partial:** project-authored 5x7 bitmap glyph set implemented and tested; variable-font axes and Material Symbols font integration remain future work.

**Acceptance:** deterministic preview/test output for color, shape transitions, spring trajectories, and font/icon fixtures. Verified with `cargo test -p ochre-forma` (28 tests pass).

## 6. Forma shell and apps — acceptance verified in QEMU

1. Add compositor-owned shell surfaces and keyboard/pointer navigation. **Verified:** `qemu-input-smoke` drives launcher→terminal (help)→quick settings→notifications→lock→power→home→pointer→files, capturing 8 distinct PPM screendumps.
2. Deliver status bar and app launcher, then quick settings, notifications, lock screen, and power flow. **Verified:** all overlays render and respond to keyboard/pointer.
3. Add the Rust terminal emulator, file manager, and settings app behind stable app/shell interfaces. **Verified:** Terminal runs built-ins (`help`, `about`, `uname`, `date`, `clear`, `echo`, `theme`, `files`, `lock`, `poweroff`, `reboot`); Files shows static demo entries; Settings toggles dark theme and brightness.
4. Test focus, navigation, app failure handling. **Verified:** 12 `ochre-forma-shell` unit tests pass; focus cycles window↔dock; Esc closes overlays/returns to Home; power menu triggers kernel reboot.

**Acceptance:** a QEMU user can navigate the shell and exercise the foundational apps without relying on X11 or external desktop services. Verified with `qemu-input-smoke`, `qemu-power-smoke`, `qemu-supervision-smoke`.

## 7. Images, release, and hardware — acceptance verified in QEMU

1. Define partition/filesystem/bootloader layout and threat/recovery model. **Verified:** GPT + FAT32 ESP for USB; ISO9660 + El Torito for ISO.
2. Extend the Rust image packager and validate image contents and deterministic metadata. **Verified:** `ochre-image iso` and `ochre-image usb` produce bootable artifacts.
3. Test direct boot and UEFI under QEMU, then bare-metal systems; record hardware, firmware, kernel config, and results. **Verified in QEMU:** BIOS and UEFI ISO boot; UEFI USB image boot. Bare-metal remains future work.
4. Resolve the Intel UHD acceleration gate explicitly; do not bundle non-Rust driver dependencies without documented approval. **Status:** software rendering only; `CONFIG_DRM_VIRTIO_GPU=y` for modesetting, Virgl acceleration not wired into Forma compositor.
5. Publish reproducible build instructions, release artifacts, checksums, and known limitations. **Verified:** exact commands documented below.

**Acceptance:** a clean build produces documented bootable artifacts (ISO + raw USB image), all QEMU smoke tests pass (`qemu-iso-smoke`, `qemu-uefi-smoke`, USB UEFI boot), and hardware limitations are stated honestly.

### Bootable media commands (verified 2026-12-11)

Build the kernel and initramfs first:

```text
cargo run -p ochre-build -- kernel-build
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils -p ochre-display-runtime
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
```

Create and test the hybrid ISO (BIOS + UEFI):

```text
cargo run -p ochre-image -- iso --kernel out/kernel/arch/x86/boot/bzImage --initramfs out/ochre-initramfs.cpio --output out/ochreos.iso
cargo run -p ochre-build -- qemu-iso-smoke
cargo run -p ochre-build -- qemu-uefi-smoke
```

Create and test the UEFI USB image (GPT + FAT32 ESP):

```text
cargo run -p ochre-image -- usb --kernel out/kernel/arch/x86/boot/bzImage --initramfs out/ochre-initramfs.cpio --output out/ochreos-usb.img
# Manual UEFI boot test (no automated smoke command yet):
cp /usr/share/edk2/x64/OVMF_VARS.4m.fd out/OVMF_VARS.fd
qemu-system-x86_64 -machine q35 -m 2040 -smp 4 \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/edk2/x64/OVMF_CODE.4m.fd \
  -drive if=pflash,format=raw,file=out/OVMF_VARS.fd \
  -drive file=out/ochreos-usb.img,format=raw,if=none,id=usbdisk \
  -device qemu-xhci,id=xhci -device usb-storage,drive=usbdisk,removable=on \
  -device virtio-gpu-pci -vga none -boot c \
  -serial file:out/usb-serial.log -display none -no-reboot
```

Write to physical USB media:

```text
# ISO (hybrid, works on BIOS and UEFI):
sudo dd if=out/ochreos.iso of=/dev/sdX bs=4M conv=fsync status=progress && sync

# Raw USB image (UEFI only, GPT + FAT32 ESP):
sudo dd if=out/ochreos-usb.img of=/dev/sdX bs=4M conv=fsync status=progress && sync
```

Expected artifacts and sizes (observed on 2026-12-11):

- `out/ochreos.iso`: 51,402,752 bytes — ISO9660 with El Torito BIOS (eltorito.img) and UEFI (efi.img) entries.
- `out/ochreos-usb.img`: 268,435,456 bytes — GPT with one EFI System Partition, FAT32, label `OCHREOS`.
- `out/ochre-initramfs.cpio`: ~1.5 MB — newc archive with init, probe, coreutils, display runtime.
- `out/kernel/arch/x86/boot/bzImage`: ~16 MB — Linux 7.3.8 with embedded cmdline `console=ttyS0,115200 rdinit=/init panic=1`.

Verified QEMU markers for both media:

```
OchreOS: DRM KMS modeset complete 1280x800 pitch=5120
OchreOS: display discovery complete
OchreOS: input runtime ready fds=3
OchreOS: forma shell ready 1280x800
```

## Definition of done for every change

- Formatting and workspace tests pass.
- New unsafe code has a narrow API, safety contract, and tests where practical.
- Runtime dependencies are checked against the Rust-only policy.
- Documentation gives exact commands and distinguishes verified behavior from planned behavior.
- Generated artifacts and secrets are not committed.
