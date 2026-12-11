# PID 1 service-supervision prototype

## Scope

The current `ochre-init` prototype demonstrates Linux process creation, external Rust process launch, signal-fd-based lifecycle events, child reaping, and a controlled poweroff path using raw syscalls. It forks and execs one separate static executable, `/sbin/ochre-probe`; this is intentionally a small proof of lifecycle behavior, not yet the final service manager.

## Process flow

1. PID 1 writes its startup marker and mounts procfs, sysfs, and devtmpfs.
2. It blocks SIGINT, SIGTERM, and SIGCHLD, installs minimal handlers (required for Linux to permit those signals to PID 1), and creates a nonblocking close-on-exec `signalfd`.
3. PID 1 calls the x86_64 `fork` syscall (`57`). The child unblocks the lifecycle signals and calls `execve` (`59`) on `/sbin/ochre-probe`.
4. The service writes `OchreOS: probe service online` and waits in `pause` (`34`). The parent polls `signalfd` and uses nonblocking `wait4` (`61`) to reap on SIGCHLD, then delays 250 ms before restarting.
5. On SIGTERM or SIGINT, PID 1 sends SIGTERM to the managed child, waits for it to exit, then requests kernel poweroff with `reboot` (`169`). If poweroff fails, PID 1 remains alive.
6. If signal setup fails, PID 1 reports the error and falls back to blocking `wait4` supervision; signal-driven shutdown is unavailable in that fallback mode. Fork and wait errors are reported without tight retry loops.

Raw negative syscall returns are checked using the Linux reserved error range `-1..=-4095` in `ochre-linux-abi`. The child status is placed in stack memory that remains writable during the syscall. This prototype is single-threaded, which is an important assumption for using `fork` directly.

## Verify

From the repository root:

```text
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
cargo run -p ochre-build -- qemu-smoke
```

Expected serial markers (the parent/child messages may race because they write to the same console):

```text
OchreOS: Rust PID 1 starting
OchreOS: early mounts complete
OchreOS: lifecycle signal handling ready
OchreOS: PID 1 supervising probe service
OchreOS: probe service online
```

The smoke checker also verifies the pinned kernel banner, kernel `/init` launch marker, successful lifecycle signal setup, and absence of mount failure messages. It truncates and refreshes the serial capture at `out/qemu-smoke-serial.log` before each run.

To manually exercise orderly shutdown, build the test-only probe (it sends SIGTERM to PID 1 after startup) and boot interactively. This intentionally powers off the VM:

```text
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils
cargo build -p ochre-probe-service --features ochre-probe-service/shutdown-test
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
cargo run -p ochre-build -- qemu-supervision-smoke
```

Expected final markers include `OchreOS: requesting PID 1 shutdown for test`, `OchreOS: shutdown requested`, and the kernel's `reboot: Power down`. Restore the normal probe image afterward by rebuilding without the feature, repackaging, and running `cargo run -p ochre-build -- qemu-smoke`.

## Known limitations and next work

- The probe is the first entry in a structured in-PID-1 service table; there is no file-backed manifest or general multi-service runner yet.
- Service dependencies and cycles are validated, but startup ordering and readiness are not yet generalized across multiple services.
- The normal smoke test confirms signal-fd setup. A test-only probe feature has verified SIGTERM delivery, child termination/reaping, and QEMU poweroff end-to-end; this is manual, not automated CI coverage.
- Restart delays are bounded at 250 ms to 4 seconds with an eight-attempt budget. Runtime exit-status-aware policy remains to be generalized across service definitions.
- Before production services, add file-backed definitions, configurable stop/restart policy, dependency execution, exit-status decoding, and automated QEMU signal-injection coverage.
