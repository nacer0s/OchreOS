# External Rust service execution

## Scope

PID 1 now launches the probe as a distinct static Rust executable at `/sbin/ochre-probe`. The executable, name, dependencies, and restart policy come from a structured `ServiceDefinition` table; the initial table has one probe entry. It is not yet a file-backed service manifest or multi-service supervisor.

## Build and package

From the repository root:

```text
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils
readelf -d target/debug/ochre-init
readelf -d target/debug/ochre-probe
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
cargo run -p ochre-build -- qemu-smoke
```

Expected: both ELF files have no dynamic section and are static x86_64 executables. `readelf -d` saying `There is no dynamic section in this file.` is expected. The image packager installs the probe under `sbin/ochre-probe` with mode 0755. QEMU should show PID 1's supervisor marker and the separate service's online marker.

## Runtime sequence

PID 1 first blocks SIGINT, SIGTERM, and SIGCHLD, installs minimal handlers so Linux permits those signals to PID 1, and creates a `signalfd`. It then forks. In the child, it unblocks the lifecycle signals and calls `execve` with a NUL-terminated absolute path, an argv vector containing argv[0], and an empty environment vector. The child inherits PID 1's stdout so service logs reach the kernel console. If `execve` fails, the child emits a diagnostic and exits with status 127. PID 1 polls `signalfd`, reaps the child on SIGCHLD, delays 250 ms, and retries. On SIGTERM/SIGINT it terminates and reaps the managed child, then requests kernel poweroff.

## Limitations

The service table is compiled into PID 1 and validated for missing dependencies and cycles. A file-backed manifest, credentials/sandbox policy, readiness handshake, and general multi-service ordering remain future work. The bounded restart budget and signal-fd shutdown path are implemented; automated QEMU signal-injection coverage remains future work. The probe intentionally remains in `pause`. Do not treat this as a production service supervisor.
