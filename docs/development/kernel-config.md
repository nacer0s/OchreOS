# Kernel configuration

## Goal and scope

Generate a reproducible x86_64 Linux configuration without writing generated files into the `kernel/` submodule. The Rust host tool starts from upstream `x86_64_defconfig`, applies the reviewed project fragment, then asks Kconfig to resolve dependencies.

This step only configures the kernel; it does not compile a bootable image.

## Inputs and outputs

- Kernel source: `kernel/`, pinned at commit `5c986616994475d0e5f56f22dfddd2fadcd2c07b` (`v7.3.8`).
- Project choices: `configs/x86_64.fragment`.
- Generated output: `out/kernel/.config`.
- Orchestrator: `tools/ochre-build`, which invokes `make` with argument arrays (no shell command construction).

The fragment enables early initramfs filesystems, EFI stub and serial console, QEMU virtio/input/display support, and Intel i915/Xe kernel drivers. It deliberately disables automatic devtmpfs mounting: PID 1 mounts devtmpfs only after Linux has opened `/dev/console` from the initramfs. Kconfig dependencies are resolved before the tool checks every requested option. If Kconfig silently drops a requested option, configuration exits unsuccessfully.

## Generate and verify

From the repository root:

```text
cargo run -p ochre-build -- kernel-config
```

Expected final lines include `configuration written to .config` and `Kernel config ready: .../out/kernel/.config`. Inspect the requested values:

```text
grep -E '^(CONFIG_(BLK_DEV_INITRD|DEVTMPFS|PROC_FS|SYSFS|TMPFS|EFI_STUB|SERIAL_8250_CONSOLE|VIRTIO_BLK|VIRTIO_INPUT|DRM_VIRTIO_GPU|DRM_I915|DRM_XE))=' out/kernel/.config
grep '^# CONFIG_DEVTMPFS_MOUNT is not set' out/kernel/.config
git -C kernel status --short --branch
```

Expected: all requested options are enabled and the kernel submodule remains clean. `out/` is ignored by the parent repository.

The config tool uses `x86_64_defconfig` from the exact pinned kernel source before applying the fragment, so changing the submodule revision can change the resolved configuration. Record the kernel commit and compiler/tool versions with any image build.

## Current host status

Configuration was generated successfully with the current toolchain. The missing `bc` host package has now been installed with authorization, and `ochre-build doctor` passes. `pahole` is absent, but optional unless selected kernel options require it. The doctor command reports missing required build tools and optional tools separately; it never installs packages automatically.
