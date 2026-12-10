# PID 1 service-supervision prototype

## Scope

The current `ochre-init` prototype demonstrates Linux process creation, external Rust process launch, and child reaping with raw syscalls. It forks and execs one separate static executable, `/sbin/ochre-probe`; this is intentionally a small proof of lifecycle behavior, not yet the final service manager.

## Process flow

1. PID 1 writes its startup marker and mounts procfs, sysfs, and devtmpfs.
2. PID 1 calls the x86_64 `fork` syscall (`57`).
3. The child calls `execve` (`59`) on `/sbin/ochre-probe`; the service writes `OchreOS: probe service online` and waits in `pause` (`34`).
4. The parent records that it is supervising and blocks in `wait4` (`61`) for that child.
5. If `wait4` returns `EINTR` (`4`), the parent retries. When the child exits, PID 1 writes a restart marker, sleeps for 250 ms with `nanosleep` (`35`), and forks again.
6. If `fork` or `wait4` fails, PID 1 reports the error and avoids a tight retry loop.

Raw negative syscall returns are checked using the Linux reserved error range `-1..=-4095` in `ochre-linux-abi`. The child status is placed in stack memory that remains writable during the syscall. This prototype is single-threaded, which is an important assumption for using `fork` directly.

## Verify

From the repository root:

```text
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p ochre-init -p ochre-probe-service
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --output out/ochre-initramfs.cpio
cargo run -p ochre-build -- qemu-smoke
```

Expected serial markers (the parent/child messages may race because they write to the same console):

```text
OchreOS: Rust PID 1 starting
OchreOS: early mounts complete
OchreOS: PID 1 supervising probe service
OchreOS: probe service online
```

The smoke checker also verifies the pinned kernel banner, kernel `/init` launch marker, and absence of mount failure messages. It preserves the serial capture at `out/qemu-smoke-serial.log`.

## Known limitations and next work

- The single hard-coded service path is `/sbin/ochre-probe`; there is no service manifest, ordering, configurable environment, restart limit, or health/readiness protocol.
- PID 1 has no signal mask or handler, so it has no orderly shutdown path. A service that repeatedly exits is restarted after a fixed delay without rate limiting.
- No child process is started before the basic mounts finish, but there is no general dependency or failure policy.
- Before adding production services, implement robust signal handling, stop/restart semantics, exit-status decoding, configurable service definitions, and bounded backoff; test each behavior in QEMU.
