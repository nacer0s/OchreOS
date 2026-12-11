# Rust initramfs packaging

## Scope

`ochre-image` writes an uncompressed `newc` CPIO archive directly in Rust, without invoking `cpio` or a shell. The bootstrap archive contains `/init`, `/sbin/ochre-probe`, mountpoints `/proc` and `/sys`, `/dev`, and `/dev/console` (character device major 5, minor 1), plus directory and trailer entries. IDs and timestamps are fixed to zero for reproducibility.

The archive boots under QEMU. PID 1 mounts the early filesystems, forks, and execs the separate probe service at `/sbin/ochre-probe`, then reaps/restarts it if it exits. This remains a minimal test image, not a complete usable OS or general service manager.

## Build and package

From the repository root:

```text
cargo build -p ochre-init -p ochre-probe-service -p ochre-coreutils
cargo run -p ochre-image -- initramfs --init target/debug/ochre-init --service target/debug/ochre-probe --uname target/debug/uname --cat target/debug/cat --display-runtime target/debug/ochre-display-runtime --output out/ochre-initramfs.cpio
```

Expected: `out/ochre-initramfs.cpio` is created and the tool reports both binary sizes and output path. `cargo test -p ochre-image` validates CPIO headers, executable modes, the console device number, entry ordering, embedded service bytes, and deterministic output.

For host-side inspection only, if `cpio` is installed:

```text
cpio -it < out/ochre-initramfs.cpio
```

Expected listed names: `.`, `dev`, `dev/console`, `init`, `proc`, `sbin`, `sbin/ochre-probe`, and `sys`; CPIO readers commonly omit the required `TRAILER!!!` record from listings. The `cpio` program is not used by the packager and is not an OchreOS runtime dependency.

## Format details

Each newc record uses the 110-byte `070701` header and 13 eight-hex-digit fields. Names include the terminating NUL. Header/name and file-data records are padded to four-byte boundaries. CPIO stores permissions and device numbers in the archive; this tool does not call `mknod` or require root privileges on the host.

The initial API has a fixed trusted path list. When manifests and arbitrary files are added, validate path components, duplicate names, symlink targets, entry count, size limits, and mode bits before writing. Output replacement is currently direct rather than atomic; do not interrupt a package command if preserving a previous output file is important.
