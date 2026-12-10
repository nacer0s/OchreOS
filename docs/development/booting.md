# First direct-kernel QEMU boot

## Status

The Rust kernel-config generator and initramfs packager have been run and checked. The missing `bc` host package is now installed, and `ochre-build doctor` passes. The kernel compile and QEMU boot steps below are implemented in `ochre-build` but are not yet verified end-to-end.

## Build inputs

From the repository root:

```text
cargo run -p ochre-build -- doctor
cargo run -p ochre-build -- kernel-build
cargo build -p ochre-init
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --output out/ochre-initramfs.cpio
```

`kernel-build` first regenerates `out/kernel/.config` using `configs/x86_64.fragment`, then invokes Kbuild for `bzImage` with two parallel jobs. The source checkout remains at `kernel/`; generated files stay under root `out/kernel/`. Two jobs are a conservative setting for the current host's observed 7.4 GiB RAM and approximately 2.8 GiB available at inspection. Change the build policy only with a documented memory-safe override.

Expected kernel artifact: `out/kernel/arch/x86/boot/bzImage`.
Expected initramfs artifact: `out/ochre-initramfs.cpio`.

## Boot

Automated serial smoke test (stops QEMU after PID 1's ready marker or after 60 seconds):

```text
cargo run -p ochre-build -- qemu-smoke
```

The serial capture is written to `out/qemu-smoke-serial.log`. For interactive inspection, run:

```text
cargo run -p ochre-build -- qemu
```

The Rust host CLI starts `qemu-system-x86_64` with Q35, 2 GiB RAM, two virtual CPUs, direct Linux kernel boot, serial output on the terminal, and the initramfs above. It passes `console=ttyS0,115200 rdinit=/init panic=1`. Press Ctrl-C to stop the interactive VM.

Expected success markers from PID 1:

```text
OchreOS: Rust PID 1 starting
OchreOS: early mounts attempted; PID 1 idling
```

Mount failures are printed individually. If only one mount fails, inspect the kernel config and ensure its mountpoint exists in the archive. If there is no PID 1 output, inspect the preceding kernel log for `No working init found`, initramfs parsing errors, or serial-console configuration errors. The test boot has no desktop, network service, shell, or service supervisor yet.

## EFI/UEFI follow-up

This command uses QEMU's direct Linux boot path, not OVMF. The host currently has OVMF images under `/usr/share/edk2/x64/`; an EFI boot guide and command will be added after direct boot is stable. Bare-metal boot and disk-image packaging are later milestones.
