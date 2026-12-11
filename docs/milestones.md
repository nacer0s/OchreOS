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

## 5. Forma visual foundations

1. Implement HCT conversion with reference-vector tests and numerically bounded inputs.
2. Generate tonal palettes from the Ochre seed `#C66B27`, wallpaper colors, and explicit themes; test light/dark roles and contrast metrics.
3. Implement a catalog of 35+ named shapes and geometry/path tests.
4. Implement morph interpolation with topology-safe fallback and spring integration with stability tests over stiffness, damping, mass, and timestep.
5. Integrate variable-font axes and Material Symbols through an audited Rust font/rendering stack and documented asset licensing.

**Acceptance:** deterministic preview/test output for color, shape transitions, spring trajectories, and font/icon fixtures.

## 6. Forma shell and apps

1. Add compositor-owned shell surfaces and keyboard/pointer navigation.
2. Deliver status bar and app launcher, then quick settings, notifications, lock screen, and power flow.
3. Add the Rust terminal emulator, file manager, and settings app behind stable app/shell interfaces.
4. Test focus, accessibility-relevant navigation, animation interruption, display resize, and app failure handling.

**Acceptance:** a QEMU user can navigate the shell and exercise the foundational apps without relying on X11 or external desktop services.

## 7. Images, release, and hardware

1. Define partition/filesystem/bootloader layout and threat/recovery model.
2. Extend the Rust image packager and validate image contents and deterministic metadata.
3. Test direct boot and UEFI under QEMU, then bare-metal systems; record hardware, firmware, kernel config, and results.
4. Resolve the Intel UHD acceleration gate explicitly; do not bundle non-Rust driver dependencies without documented approval.
5. Publish reproducible build instructions, release artifacts, checksums, and known limitations.

**Acceptance:** a clean build produces documented bootable artifacts, QEMU checks pass, and hardware limitations are stated honestly.

## Definition of done for every change

- Formatting and workspace tests pass.
- New unsafe code has a narrow API, safety contract, and tests where practical.
- Runtime dependencies are checked against the Rust-only policy.
- Documentation gives exact commands and distinguishes verified behavior from planned behavior.
- Generated artifacts and secrets are not committed.
