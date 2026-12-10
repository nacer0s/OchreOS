# OchreOS

OchreOS is an x86_64 Linux distribution and Rust-first operating system project, paired with the Forma desktop environment. The repository is organized as a Cargo workspace; the upstream Linux kernel source is pinned as a Git submodule and is built with its own Kbuild system.

## Project status

This is the initial boot-foundation milestone. The repository currently contains:

- `ochre-linux-abi`: a `no_std` crate for direct Linux x86_64 syscall entry.
- `ochre-build`: a Rust host-side build and environment inspection CLI.
- `ochre-init`: a minimal `no_std` PID 1 prototype with no C runtime dependency.
- `ochre-probe`: a separate static Rust service used to verify `fork`/`execve`/`wait4`.
- `ochre-image`: a Rust `newc` initramfs packager.
- A pinned Linux 7.3.8 source checkout at `kernel/`.
- Design, host setup, and staged implementation documentation under `docs/`.

A minimal serial-console QEMU boot now reaches Rust PID 1, mounts procfs, sysfs, and devtmpfs, initializes signal-fd-based lifecycle handling, then forks, execs, and supervises a separate static Rust probe service. SIGTERM/SIGINT trigger child shutdown followed by a kernel poweroff request; a test-only probe has verified this flow end-to-end in QEMU, though that shutdown scenario is not yet automated in CI. This is a boot-validation baseline, not a usable operating system: configurable service management, interactive shell, desktop, and disk image are not implemented yet. See [the verified boot guide](docs/development/booting.md).

## Quick start

From the repository root:

```text
cargo run -p ochre-build -- doctor
cargo run -p ochre-build -- kernel-version
cargo run -p ochre-build -- kernel-config
cargo fmt --all -- --check
cargo test --workspace
```

See [docs/README.md](docs/README.md) for the documentation index, [host setup](docs/development/host-setup.md), and the detailed [milestone plan](docs/milestones.md).

## Rust-only userland boundary

OchreOS first-party userland components are implemented in Rust. The Linux kernel is the kernel, not a userland component; its upstream source remains C and is built using Kbuild. Build-time host tools are not runtime dependencies of the installed OS. The first graphics milestone uses Rust software rendering. Intel UHD accelerated graphics remains gated on a solution consistent with the Rust-only userspace requirement; see [the architecture notes](docs/architecture/workspace.md#graphics-boundary).
