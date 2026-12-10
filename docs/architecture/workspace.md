# Workspace architecture

## Repository model

The repository root is a Cargo workspace for all first-party Rust code. Linux is not a Cargo package: `kernel/` is the upstream Linux 7.3.8 checkout, pinned by the parent repository as a submodule at commit `5c986616994475d0e5f56f22dfddd2fadcd2c07b` (tag `v7.3.8`). Keeping it as a submodule preserves upstream history and avoids rewriting its existing Git metadata. Clone with `--recurse-submodules` to populate it.

The Rust build tool will invoke Kbuild with an out-of-tree output directory (planned: `out/kernel/`) so generated kernel files do not pollute the pinned source checkout. The installed system must not need Cargo, Git, Kbuild, shell scripts, or host packaging utilities at runtime.

## Initial workspace crates

- `crates/linux-abi` (`ochre-linux-abi`): `no_std` x86_64 Linux syscall ABI primitives. Unsafe operations are isolated and documented. It is not a general libc or POSIX implementation.
- `crates/probe-service` (`ochre-probe`): minimal static `no_std` service used to validate external process launch.
- `tools/ochre-build` (`ochre-build`): host-side Rust CLI for prerequisite checks and build orchestration. It is a build tool, not installed userland.

Planned Cargo members will be added when their interfaces and tests are ready: init/service supervision, device management, Rust utilities, graphics/input, Wayland compositor and shell, Forma theme/motion/rendering, native apps, and image tooling.

## Boot and runtime direction

1. Build the upstream kernel with an explicit OchreOS config and out-of-tree output.
2. Package Rust binaries and initial filesystem content into a deterministic initramfs.
3. Boot the kernel using QEMU direct-kernel or UEFI paths.
4. Start a Rust PID 1 that establishes `/dev`, `/proc`, and `/sys`, then supervises services.
5. Add device management, input, graphics, compositor, shell, and applications in testable layers.

The first image target is an initramfs and serial-console boot. A disk image is later work; its filesystem layout and bootloader path must be documented before implementation.

## Rust-only userland boundary

First-party processes and installed utilities are to be written in Rust, and must not require GNU coreutils, BusyBox, systemd, X11, or project shell scripts at runtime. Direct Linux syscalls and kernel interfaces are preferred. Rust crates and their transitive dependencies must be audited for native code and runtime shared-library requirements before inclusion in the base image.

The kernel is explicitly outside this userland rule. Build-time host tools (including GCC/Make for upstream Kbuild) are also distinct from installed runtime dependencies.

## Graphics boundary

Initial graphics bring-up is direct DRM/KMS modesetting plus evdev input, with a Rust software renderer and a Rust Wayland-compatible compositor. This provides a way to validate display/input without claiming GPU acceleration.

Intel UHD acceleration is a separate engineering gate. A Vulkan API binding or `wgpu` frontend is not itself a Vulkan driver; typical Linux Intel acceleration depends on Mesa userspace drivers, which are not Rust. Before selecting an accelerated backend, document its runtime binaries/libraries and decide whether that exception is permitted. If the purity rule remains absolute, acceleration requires a suitable Rust userspace driver path and must not be implied by merely linking Rust bindings.
