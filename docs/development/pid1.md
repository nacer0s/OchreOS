# PID 1 bootstrap prototype

## Scope

`crates/init` is the first runtime executable. It is `no_std`/`no_main`, uses the `ochre-linux-abi` raw syscall boundary, writes to file descriptor 1, attempts to mount procfs, sysfs, and devtmpfs, then remains alive in `pause`. It does not yet spawn or supervise services, reap children, implement signal policy, or provide a shell.

The linker is configured to omit C startup objects and default system libraries. An inert local `rust_eh_personality` anchor satisfies unwind metadata retained by the host `core` archive; the binary is built with `panic=abort` and no unwinder. This is a prototype boundary check, not yet a full custom target.

## Build and inspect

From the repository root:

```text
cargo build -p ochre-init
file target/debug/ochre-init
readelf -l target/debug/ochre-init
readelf -d target/debug/ochre-init
```

Expected: the build succeeds; the output is an x86_64 ELF executable with `_start` as its entry point; the dynamic section has no shared-library dependencies. `readelf -d` may report that there is no dynamic section, which is the desired result. `ldd` should say `not a dynamic executable` (some `ldd` versions return a nonzero status for that expected result). These inspection programs are host development tools and are not runtime dependencies of OchreOS.

## Current limitations

- It assumes the kernel provides standard output for init; the Rust initramfs packager now adds `/dev/console` (major 5, minor 1).
- Mount failures are logged but do not prevent PID 1 from idling. The kernel config disables automatic devtmpfs mounting so PID 1 can mount it after the kernel opens the initramfs console node.
- The current `pause` loop does not yet reap children or implement signal/shutdown policy. It is suitable only for the first single-process boot check, not as a complete init system.
- No libc or dynamic shared library should be linked. Verify this after linker/toolchain changes.
