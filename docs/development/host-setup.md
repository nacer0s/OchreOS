# Host setup and toolchain verification

This guide describes the development host, not packages installed into OchreOS. Host package installation is intentionally not automated by the build tool.

## Host observed during bootstrap

The workspace is being developed on Arch Linux x86_64 with Rust 1.100.1, Cargo 1.100.1, GCC 16.2.1, GNU Make 4.4.1, LLD 23.1.5, QEMU 11.1.4, and `bc` 1.08.2. A compatible OVMF image is available under `/usr/share/edk2/x64/`. GitHub CLI authentication was available. `rustup` is not installed. These observations can change; run the checks below instead of relying on this snapshot.

## Required tools by task

- Workspace development: `rustc`, `cargo`, `rustfmt`, and Git.
- Kernel build: GNU Make, GCC (or another explicitly tested kernel compiler), `flex`, `bison`, `bc`, OpenSSL, Perl, Python 3, and the kernel's documented host dependencies. `pahole` is optional unless enabled kernel features require it.
- Boot testing: `qemu-system-x86_64`; UEFI tests additionally need a compatible OVMF firmware image.
- GitHub publishing: `gh` authenticated to the intended account. This is not required for local builds.

The Rust target list printed by `rustc --print target-list` is not proof that a target's standard library is installed. Check the installed sysroot. The current bootstrap toolchain has the host GNU target; `rustup` is unavailable, so adding a target/component requires installing or changing the host Rust package/toolchain deliberately.

## Verify the workspace

Run from the repository root:

```text
rustc --version
cargo --version
rustfmt --version
git --version
cargo run -p ochre-build -- doctor
```

Expected: version commands succeed and `ochre-build doctor` reports required tools as present or clearly marks missing tools. A missing QEMU binary blocks boot testing, not compilation of the Rust workspace.

To verify GitHub access (optional):

```text
gh auth status
gh repo view nacer0s/OchreOS
```

Never paste authentication tokens into logs or documentation.

## Safe build-output policy

Kernel builds must use an output directory under `out/`, not write generated configuration or object files into `kernel/`. Cargo artifacts go to `target/`. Both paths are ignored by Git. Before any kernel build is added to `ochre-build`, its dry-run/configuration behavior and exact output paths must be documented and tested.

## Host installation notes

If a prerequisite is absent, consult the distribution's current package names and install it explicitly. Do not install host packages as a side effect of running `cargo run` or a build command. Record the package and version in this guide only after verification.
