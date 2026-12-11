# First direct-kernel QEMU boot

## Status and verified baseline

The direct-kernel QEMU boot was reverified on 2026-12-11. The Linux 7.3.8 kernel was built with GCC 16.2.1 using the checked-in config fragment, and the static Rust PID 1 was loaded from the Rust-generated initramfs. PID 1 mounted early filesystems, initialized signal-fd lifecycle handling, and launched its separate static Rust probe service. A test-only probe also verified SIGTERM-driven child reaping and kernel poweroff in QEMU. The kernel source submodule remained clean.

Observed inputs/artifacts: kernel submodule commit `5c986616994475d0e5f56f22dfddd2fadcd2c07b`; generated `.config` SHA-256 `8786bc44b107c3ba97b3fb85a278262361a612aaa406246762a9b4b3dde38535`; `out/kernel/arch/x86/boot/bzImage` (16,065,536 bytes; SHA-256 `0f25af095b9b92fef1709f8d99eee92696cf4b62877570689cfe3decbd483ac3`); and `out/ochre-initramfs.cpio` (66,100 bytes; SHA-256 `1d0d87f48972189cba26d2a3ea07357bfdda62a0fe7eba8a88dcd5e16e4a785f`). These are host-local generated outputs, not checked into Git. Kernel builds embed local build metadata, so this observation is not a claim of bit-for-bit reproducibility.

## Build inputs

From the repository root:

```text
cargo run -p ochre-build -- doctor
cargo run -p ochre-build -- kernel-build
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
```

`kernel-build` first regenerates `out/kernel/.config` using `configs/x86_64.fragment`, then invokes Kbuild for `bzImage` with two parallel jobs. The source checkout remains at `kernel/`; generated files stay under root `out/kernel/`. Two jobs are a conservative setting for the current host's observed 7.4 GiB RAM and approximately 2.8 GiB available at inspection. Change the build policy only with a documented memory-safe override.

Expected kernel artifact: `out/kernel/arch/x86/boot/bzImage`.
Expected initramfs artifact: `out/ochre-initramfs.cpio`.

## Boot

Automated serial smoke test (stops QEMU after the supervised probe service marker or after 60 seconds):

```text
cargo run -p ochre-build -- qemu-smoke
```

The serial capture is written to `out/qemu-smoke-serial.log`. For interactive inspection, run:

```text
cargo run -p ochre-build -- qemu
```

The Rust host CLI starts `qemu-system-x86_64` with Q35, 2 GiB RAM, two virtual CPUs, direct Linux kernel boot, serial output on the terminal, and the initramfs above. It passes `console=ttyS0,115200 rdinit=/init panic=1`. Press Ctrl-C to stop the interactive VM.

Verified success markers from PID 1 and its child:

```text
Run /init as init process
OchreOS: Rust PID 1 starting
OchreOS: early mounts complete
OchreOS: lifecycle signal handling ready
OchreOS: PID 1 supervising probe service
OchreOS: probe service online
```

No `init: mount ... failed` messages appeared in the captured QEMU log, so procfs, sysfs, and devtmpfs mount syscalls succeeded in this VM. Mount failures are printed individually on other configurations. If only one mount fails, inspect the kernel config and ensure its mountpoint exists in the archive. If there is no PID 1 output, inspect the preceding kernel log for `No working init found`, initramfs parsing errors, or serial-console configuration errors. The test boot has one hard-coded external probe service, not a configurable service manager. PID 1 initializes a signalfd and includes a SIGTERM/SIGINT child-stop/poweroff path; normal smoke tests check setup, while a test-only probe separately exercises injected shutdown. There is no shell or desktop yet.

## EFI/UEFI follow-up

This command uses QEMU's direct Linux boot path, not OVMF. The host currently has OVMF images under `/usr/share/edk2/x64/`; an EFI boot guide and command will be added after direct boot is stable. Bare-metal boot and disk-image packaging are later milestones.
