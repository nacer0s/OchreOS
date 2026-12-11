# OchreOS documentation

This documentation is developed alongside the implementation. Each phase should record commands that were actually run, their expected outputs, tests, known limitations, and recovery steps. Do not treat future milestone instructions as verified until marked complete.

## Start here

- [Workspace architecture and boundaries](architecture/workspace.md)
- [Host setup and toolchain verification](development/host-setup.md)
- [PID 1 bootstrap prototype](development/pid1.md)
- [Service-supervision prototype](development/service-supervision.md)
- [External Rust service execution](development/external-service.md)
- [Kernel configuration](development/kernel-config.md)
- [Rust initramfs packaging](development/initramfs.md)
- [First QEMU boot](development/booting.md)
- [Display and input foundation](development/display-input.md)
- [Forma shell and compositor prototype](development/forma-shell.md)
- [End-to-end milestone plan](milestones.md)

## Documentation policy

For each implementation milestone, add or update a focused page covering:

1. Goal and explicit non-goals.
2. Prerequisites and versions.
3. Repository paths and generated artifacts.
4. Exact commands, run from a stated working directory.
5. Expected output and pass/fail criteria.
6. Troubleshooting and safe cleanup/retry instructions.
7. Security, compatibility, and remaining limitations.

Mark commands as **verified** only after running them in this repository. Clearly label hardware-dependent steps and distinguish build-host dependencies from runtime dependencies.

## Planned guides

- Kernel configuration and reproducible out-of-tree build.
- Rust initramfs generation and QEMU/UEFI boot.
- PID 1, mounts, service lifecycle, and shutdown.
- Compositor protocol, surface lifecycle, and Forma renderer.
- Forma color science, shape system, motion, typography, and icons.
- Native applications, image format, bare-metal testing, and releases.
