# PID 1 bootstrap prototype

## Scope

`crates/init` is the first runtime executable. It is `no_std`/`no_main`, uses the `ochre-linux-abi` raw syscall boundary, mounts procfs, sysfs, and devtmpfs, validates its compiled `ServiceDefinition` table, and blocks SIGINT/SIGTERM/SIGCHLD through `signalfd`. It forks and execs `/sbin/ochre-probe`, reaps/restarts the child with bounded backoff, and on SIGTERM/SIGINT stops the child before requesting kernel poweroff. QEMU smoke coverage verifies successful signal setup and normal service boot. A test-only probe has also manually verified injected SIGTERM handling through child reaping and kernel poweroff; this is not yet automated in CI. This remains a single-service prototype without manifests or a shell.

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
- The probe is the first entry in a structured in-PID-1 service table, not yet a file-backed manifest or multi-service runner. Dependency and cycle validation is active; general startup ordering and readiness are future work.
- The probe sleeps in `pause` and is reaped/restarted after exit. Signal setup failure falls back to `wait4` supervision without signal-driven shutdown.
- No libc or dynamic shared library should be linked. Verify this after linker/toolchain changes.
